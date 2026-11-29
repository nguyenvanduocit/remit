//! The replica of the Assistant (`assistant.ts`): its record, the conversations the owner holds with it (each a card and
//! where it stands: the snapshot's `AssistantView`), his unsent words in each, the stream of each conversation he has
//! opened, and its feed, sent whole each time it moves. The view lives as long as the connection; a conversation's
//! stream is asked for when the owner first opens that conversation, and again after a reconnect once it has been.

use std::collections::HashMap;

use link::Failure;
use serde_json::Value;
use wire::app::{Activity, AssistantView, EventPage, Push, client};

use crate::calls::{Calls, Purpose};
use crate::events::{self, EventFacts};
use crate::held::shown_fields;
use crate::index::{Index, newer};
use crate::models::Patch;
use crate::records::{Out, read, take, take_list};
use crate::shell::{Key, Model};

const ONE: &str = "";

/// The stream of one conversation, asked for once the owner opened it.
#[derive(Debug)]
struct Stream {
    loaded: bool,
    loading: bool,
    seq: u64,
    /// It is to be read once the server pushes the Assistant's home to this session (`homes_shown`).
    unread: bool,
    early: Vec<(Push, Value)>,
    events: Index<EventFacts>,
}

impl Stream {
    fn new(card: &str) -> Self {
        Self {
            loaded: false,
            loading: false,
            seq: 0,
            unread: false,
            early: Vec::new(),
            events: Index::new(Model::AssistantEvents(card.to_owned())),
        }
    }

    /// A push about the stream: applied once it is held, waiting for it while it is asked for.
    fn on_push(&mut self, push: &Push, record: Value, out: &mut Out, apply: impl FnOnce(&mut Self, &mut Out, Value)) {
        if self.loading {
            self.early.push((push.clone(), record));
        } else if self.loaded {
            apply(self, out, record);
        }
    }
}

#[derive(Debug)]
pub(crate) struct Assistant {
    /// The Assistant's id: the home of its records.
    home: Option<Key>,
    view: Index<()>,
    /// The open conversations' cards and where each stands, by card id, the main one first.
    cards: Index<i64>,
    agents: Index<i64>,
    drafts: Index<i64>,
    /// The conversations whose stream the owner asked for, by card id.
    streams: HashMap<Key, Stream>,
    feed: Index<()>,
}

impl Default for Assistant {
    fn default() -> Self {
        Self {
            home: None,
            view: Index::new(Model::Assistant),
            cards: Index::new(Model::AssistantCards),
            agents: Index::new(Model::AssistantAgents),
            drafts: Index::new(Model::AssistantDrafts),
            streams: HashMap::new(),
            feed: Index::new(Model::AssistantFeed),
        }
    }
}

impl Assistant {
    /// The Assistant's id: the home of what is its own.
    pub(crate) fn home(&self) -> Option<&str> {
        self.home.as_deref()
    }

    /// The conversations whose stream is held.
    pub(crate) fn loaded(&self) -> Vec<Key> {
        let mut held: Vec<Key> = self
            .streams
            .iter()
            .filter(|(_, s)| s.loaded)
            .map(|(k, _)| k.clone())
            .collect();
        held.sort();
        held
    }

    /// Whether a conversation's stream is being read.
    pub(crate) fn loading(&self) -> bool {
        self.streams.values().any(|s| s.loading)
    }

    /// The Assistant as the snapshot has it: its conversations and drafts replace what was held, and the stream of a
    /// conversation no longer open is let go.
    pub(crate) fn set(&mut self, view: &AssistantView, mut json: Value, out: &mut Out) {
        self.home = Some(view.assistant.id.clone());
        let mut conversations = take_list(&mut json, "conversations");
        let (mut cards, mut agents) = (Vec::new(), Vec::new());
        for (c, v) in view.conversations.iter().zip(conversations.iter_mut()) {
            cards.push((c.card.id.clone(), c.card.rev, take(v, "card")));
            agents.push((c.card.id.clone(), c.agent.rev, take(v, "agent")));
        }
        let p = &mut out.patches;
        self.view
            .reset(vec![(ONE.to_owned(), (), take(&mut json, "assistant"))], p);
        self.cards.reset(cards, p);
        self.agents.reset(agents, p);
        let drafts = view
            .drafts
            .iter()
            .zip(take_list(&mut json, "drafts"))
            .map(|(d, v)| (d.id.clone(), d.rev, v))
            .collect();
        self.drafts.reset(drafts, p);
        let gone: Vec<Key> = self.streams.keys().filter(|k| !self.cards.has(k)).cloned().collect();
        for card in gone {
            self.let_go(&card, out);
        }
    }

    /// No Assistant in the snapshot (a mentor's session): nothing of one is held.
    pub(crate) fn forget(&mut self, out: &mut Out) {
        self.home = None;
        let p = &mut out.patches;
        self.view.reset(Vec::new(), p);
        self.cards.reset(Vec::new(), p);
        self.agents.reset(Vec::new(), p);
        self.drafts.reset(Vec::new(), p);
        let held: Vec<Key> = self.streams.keys().cloned().collect();
        for card in held {
            self.let_go(&card, out);
        }
    }

    /// Lets go of the stream of conversation card, which is no longer open.
    fn let_go(&mut self, card: &str, out: &mut Out) {
        if let Some(s) = self.streams.remove(card) {
            out.patches.push(Patch::Forget {
                slot: s.events.slot().clone(),
            });
        }
    }

    /// The feed as the server last sent it, whole.
    pub(crate) fn set_feed(&mut self, json: Value, out: &mut Out) {
        self.feed.reset(vec![(ONE.to_owned(), (), json)], &mut out.patches);
    }

    /// Wants the stream of conversation card: it is read (`read`) once the server pushes the Assistant's home to this
    /// session, and what is pushed for it meanwhile waits for the answer and is applied over it. Whether it is wanted
    /// (not for a card that is no open conversation of the Assistant held).
    pub(crate) fn load(&mut self, card: &str) -> bool {
        if self.home.is_none() || !self.cards.has(card) {
            return false;
        }
        let s = self.streams.entry(card.to_owned()).or_insert_with(|| Stream::new(card));
        s.seq = s.seq.wrapping_add(1);
        s.loading = true;
        s.unread = true;
        s.early.clear();
        true
    }

    /// Reads the streams asked for, once the server pushes the Assistant's home to this session.
    pub(crate) fn read(&mut self, calls: &mut Calls) {
        for (card, s) in &mut self.streams {
            if !s.unread {
                continue;
            }
            s.unread = false;
            calls.ask(
                client::card_events(card.clone(), 0),
                Purpose::AssistantStream {
                    card: card.clone(),
                    seq: s.seq,
                },
            );
        }
    }

    /// After a reconnect, once the snapshot is in, or after the home's reset: each stream held is asked for again. The
    /// conversations asked for.
    pub(crate) fn reload(&mut self) -> Vec<Key> {
        let held: Vec<Key> = self.streams.keys().cloned().collect();
        held.into_iter().filter(|card| self.load(card)).collect()
    }

    /// The answer for conversation card's stream; none for one a newer ask replaced.
    pub(crate) fn answered(
        &mut self,
        card: &str,
        seq: u64,
        result: Result<Value, Failure>,
        out: &mut Out,
    ) -> Option<Result<(), Failure>> {
        let s = self.streams.get_mut(card).filter(|s| s.seq == seq)?;
        s.loading = false;
        let early = std::mem::take(&mut s.early);
        let page = result.and_then(|mut json| {
            let page: EventPage = read(&json)?;
            Ok((page, take_list(&mut json, "events")))
        });
        let (page, json) = match page {
            Ok(read) => read,
            Err(failure) => return Some(Err(failure)),
        };
        events::reset(
            &mut s.events,
            page.events.into_iter().zip(json).collect(),
            &mut out.patches,
        );
        s.loaded = true;
        for (push, record) in early {
            self.on_push(&push, &record, out);
        }
        Some(Ok(()))
    }

    fn ours(&self, home: &str) -> bool {
        self.home() == Some(home)
    }

    /// A push for the Assistant's home; pushes for any other home are not its own. A card of its home that is no
    /// conversation (a child an agent spawned) is not held.
    pub(crate) fn on_push(&mut self, push: &Push, json: &Value, out: &mut Out) {
        if !push.home().is_some_and(|home| self.ours(home)) {
            return;
        }
        let record = json.clone();
        match push {
            Push::card_updated { card } if card.open_conversation() => {
                if newer(self.cards.get(&card.id).copied(), card.rev) {
                    self.cards
                        .put(card.id.clone(), card.rev, record, None, &mut out.patches);
                }
            }
            Push::card_updated { card } if self.cards.has(&card.id) => {
                // closed: it is shown no longer
                self.cards.remove(&card.id, &mut out.patches);
                self.agents.remove(&card.id, &mut out.patches);
                self.let_go(&card.id, out);
            }
            Push::card_shown { shown } if self.cards.get(&shown.id).is_some_and(|rev| *rev <= shown.rev) => {
                out.patches.push(Patch::Merge {
                    slot: self.cards.slot().clone(),
                    id: shown.id.clone(),
                    fields: shown_fields(shown),
                });
            }
            Push::agent_standing_updated { agent } if self.cards.has(&agent.card_id) => {
                if newer(self.agents.get(&agent.card_id).copied(), agent.rev) {
                    self.agents
                        .put(agent.card_id.clone(), agent.rev, record, None, &mut out.patches);
                }
            }
            Push::draft_updated { draft } => {
                if newer(self.drafts.get(&draft.id).copied(), draft.rev) {
                    self.drafts
                        .put(draft.id.clone(), draft.rev, record, None, &mut out.patches);
                }
            }
            Push::draft_deleted { gone } => {
                self.drafts.remove(&gone.id, &mut out.patches);
            }
            Push::event_added { event } | Push::event_updated { event } => {
                let Some(s) = self.streams.get_mut(&event.event.card_id) else {
                    return;
                };
                s.on_push(push, record, out, |s, out, record| {
                    // A Start over begins the conversation anew: the server's page of it begins at the newest one.
                    if event.activity == Some(Activity::StartedOver) {
                        events::reset(&mut s.events, vec![(event.clone(), record)], &mut out.patches);
                    } else {
                        events::put(&mut s.events, event, record, &mut out.patches);
                    }
                });
            }
            Push::event_deleted { gone } => {
                let Some(s) = self.streams.get_mut(&gone.card_id) else {
                    return;
                };
                s.on_push(push, record, out, |s, out, _| {
                    s.events.remove(&events::key(gone.id), &mut out.patches);
                });
            }
            Push::event_delta { delta } => {
                let Some(s) = self.streams.get_mut(&delta.card_id) else {
                    return;
                };
                s.on_push(push, record, out, |s, out, _| {
                    events::grow(&mut s.events, delta, &mut out.patches);
                });
            }
            _ => {}
        }
    }

    /// A draft the owner's own save answered, applied as its push would be.
    pub(crate) fn put_draft(&mut self, home: &str, id: Key, rev: i64, record: Value, out: &mut Out) {
        if self.ours(home) && newer(self.drafts.get(&id).copied(), rev) {
            self.drafts.put(id, rev, record, None, &mut out.patches);
        }
    }

    /// The revision of the server's copy of draft id held here.
    pub(crate) fn draft_rev(&self, id: &str) -> Option<i64> {
        self.drafts.get(id).copied()
    }

    pub(crate) fn drop_draft(&mut self, id: &str, out: &mut Out) {
        self.drafts.remove(id, &mut out.patches);
    }
}

#[cfg(test)]
mod tests;
