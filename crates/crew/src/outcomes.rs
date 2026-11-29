//! The Outcomes page reads how well the agents do (crates/outcomes) and where the analyst is, both computed here, so a
//! channel shows them without deriving any of it and the analyst reads the same report.

use std::collections::{HashMap, HashSet};

use model::{Chain, ChainStatus, Decision, DecisionKind, OutcomeRange, OutcomeReport, OutcomeWindow, Time};
use outcomes::Span;

use crate::Crew;
use crate::analyst::is_analyst;
use chains::wait::wakes_by;
use chains::{Error, Result};
use wire::app::{CheckBack, OutcomeAnalyst, Outcomes};

/// The decisions the report counts.
const COUNTED_KINDS: [DecisionKind; 4] = [
    DecisionKind::Accept,
    DecisionKind::Rework,
    DecisionKind::GoalFailed,
    DecisionKind::Stall,
];
/// The decisions that begin an analyst's run.
const RUN_KINDS: [DecisionKind; 2] = [DecisionKind::Seed, DecisionKind::Wake];

impl Crew {
    /// The Outcomes page as of now, over the range the owner reads, split by the window he compares.
    pub async fn outcomes(&self, range: OutcomeRange, window: OutcomeWindow) -> Result<Outcomes> {
        let span = Span::new(range, window).map_err(|e| Error::refused(e.to_string()))?;
        let rec = self
            .store
            .record(COUNTED_KINDS.into_iter().chain(RUN_KINDS).collect())
            .await?;
        let all = rec.chains.clone();
        let focused = self
            .store
            .read(move |r| -> store::Result<Option<HashSet<String>>> {
                let Some(project) = r.settings()?.focus.project else {
                    return Ok(None);
                };
                let mut keep = HashSet::new();
                for c in &all {
                    if chains::project::project_of(r, c)?.as_deref() == Some(project.as_str()) {
                        keep.insert(c.id.clone());
                    }
                }
                Ok(Some(keep))
            })
            .await?;
        Ok(outcomes_of(rec, self.now(), &span, focused.as_ref()))
    }

    /// How well the agents do, as of now, over the default span: what the analyst reads.
    pub async fn outcome_report(&self) -> Result<OutcomeReport> {
        let rec = self.store.record(COUNTED_KINDS.to_vec()).await?;
        Ok(outcomes::compute(&input_of(&rec, self.now()), &Span::default()))
    }
}

/// The report's input from the record, at at.
pub(crate) fn input_of(rec: &store::Record, at: Time) -> outcomes::Input<'_> {
    outcomes::Input {
        now: at,
        chains: &rec.chains,
        cards: &rec.cards,
        approvals: &rec.approvals,
        decisions: &rec.decisions,
        landings: &rec.landings,
        tool_calls: &rec.tool_calls,
        seeded: &rec.seeded,
    }
}

/// The Outcomes page from the record and the time, over span: the report of the chains focused names (the project in
/// focus's, ADR-0144; none: every chain), and where the analyst is, which works on no project.
fn outcomes_of(rec: store::Record, at: Time, span: &Span, focused: Option<&HashSet<String>>) -> Outcomes {
    let analyst = analyst_of(&rec.chains, &wakes_by(rec.waits.clone()), &rec.decisions);
    let rec = match focused {
        Some(keep) => of_chains(rec, keep),
        None => rec,
    };
    let report = outcomes::compute(&input_of(&rec, at), span);
    Outcomes { report, analyst }
}

/// What of rec is the work of the chains keep names: those chains, their cards and the tool calls of those, their
/// approvals, decisions and landings, and the faults planted in them. Pure.
fn of_chains(mut rec: store::Record, keep: &HashSet<String>) -> store::Record {
    rec.chains.retain(|c| keep.contains(&c.id));
    rec.cards.retain(|c| keep.contains(&c.home));
    let cards: HashSet<String> = rec.cards.iter().map(|c| c.id.clone()).collect();
    rec.tool_calls.retain(|t| cards.contains(&t.card_id));
    rec.approvals.retain(|a| keep.contains(&a.chain_id));
    rec.decisions.retain(|d| keep.contains(&d.chain_id));
    rec.landings.retain(|l| keep.contains(&l.chain_id));
    rec.seeded.retain(|s| keep.contains(&s.chain_id));
    rec
}

/// The analyst's status: the open analyst chain, else the newest one; None when there is none. chains are newest first,
/// wakes what each waits for; decisions hold every chain's run kinds.
fn analyst_of(chains: &[Chain], wakes: &HashMap<String, CheckBack>, decisions: &[Decision]) -> Option<OutcomeAnalyst> {
    let mut pick: Option<&Chain> = None;
    for c in chains.iter().filter(|c| is_analyst(c)) {
        let done = |c: &Chain| *c.status() == ChainStatus::Done;
        if pick.is_none_or(|p| done(p) && !done(c)) {
            pick = Some(c);
        }
    }
    let pick = pick?;
    let last_run_at = decisions
        .iter()
        .filter(|d| d.chain_id == pick.id && RUN_KINDS.contains(&d.kind))
        .map(|d| d.created_at)
        .max();
    let next_run_at = wakes
        .get(&pick.id)
        .filter(|_| *pick.status() == ChainStatus::Waiting)
        .map(|w| w.at);
    Some(OutcomeAnalyst {
        chain_id: pick.id.clone(),
        status: *pick.status(),
        last_run_at,
        next_run_at,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use model::{Card, Chain, Decision, Landing, ToolTally};

    use super::of_chains;

    // The report of the project in focus counts only its chains' work: their cards and those cards' tool calls, their
    // decisions and landings; another project's go.
    #[test]
    fn the_focused_record_holds_only_its_chains_work() {
        let chain = |id: &str| {
            let mut c = Chain::default();
            c.id = id.to_owned();
            c
        };
        let card = |id: &str, home: &str| {
            let mut c = Card::default();
            c.id = id.to_owned();
            c.home = home.to_owned();
            c
        };
        let rec = store::Record {
            chains: vec![chain("shop"), chain("games")],
            cards: vec![card("c_shop", "shop"), card("c_games", "games")],
            decisions: ["shop", "games"]
                .map(|c| Decision {
                    chain_id: c.to_owned(),
                    ..Decision::default()
                })
                .to_vec(),
            landings: ["shop", "games"]
                .map(|c| Landing {
                    chain_id: c.to_owned(),
                    ..Landing::default()
                })
                .to_vec(),
            tool_calls: ["c_shop", "c_games"]
                .map(|c| ToolTally {
                    name: "Read".to_owned(),
                    title: String::new(),
                    card_id: c.to_owned(),
                    calls: 1,
                    failed: 0,
                })
                .to_vec(),
            ..store::Record::default()
        };
        let keep = HashSet::from(["shop".to_owned()]);
        let rec = of_chains(rec, &keep);
        assert_eq!(rec.chains.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["shop"]);
        assert_eq!(rec.cards.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["c_shop"]);
        assert_eq!(
            rec.tool_calls.iter().map(|t| t.card_id.as_str()).collect::<Vec<_>>(),
            ["c_shop"]
        );
        assert!(rec.decisions.iter().all(|d| d.chain_id == "shop") && rec.decisions.len() == 1);
        assert!(rec.landings.iter().all(|l| l.chain_id == "shop") && rec.landings.len() == 1);
    }
}
