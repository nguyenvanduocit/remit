use super::*;
use crate::models::Patch;
use link::memory::Pair;
use link::{Conn, Event};
use wire::app::Call;

fn failed_start() -> (NewWork, Calls, Conn, Out) {
    let pair = Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
    let mut calls = Calls::new("test".to_owned(), || 0.0);
    calls.conn = Some(pair.dialer);
    let mut work = NewWork::default();
    let mut out = Out::default();
    work.arrived(
        NewWorkDraft {
            id: "nw_1".to_owned(),
            intent: "Original request".to_owned(),
            rev: 2,
            ..NewWorkDraft::default()
        },
        &mut out,
    );
    work.open(1, None, &mut out);
    work.start(1, &mut calls, &mut out);
    assert!(
        work.deadline().is_some_and(|at| at <= calls.now),
        "Starting saved words must wake immediately"
    );
    work.tick(&mut calls, &mut out);
    let mut pair = Pair::new(calls.conn.take().unwrap(), pair.acceptor);
    let incoming = pair
        .acceptor_events
        .iter()
        .find_map(|event| match event {
            Event::Call { id, method, .. } if method == "new_work_start" => Some(*id),
            _ => None,
        })
        .unwrap();
    let failure = Failure::new(ErrorCode::Failed, "Start failed");
    pair.acceptor.reply(incoming, Err(failure.clone()));
    pair.settle();
    calls.conn = Some(pair.dialer);
    work.started(Err(failure), &mut calls, &mut out);
    (work, calls, pair.acceptor, out)
}

fn sent(calls: &mut Calls, peer: Conn) -> (Conn, Vec<Call>) {
    let pair = Pair::new(calls.conn.take().unwrap(), peer);
    let sent = pair
        .acceptor_events
        .iter()
        .filter_map(|event| match event {
            Event::Call { method, body, .. } => Some(link::decode_call(method, body).unwrap()),
            _ => None,
        })
        .collect();
    calls.conn = Some(pair.dialer);
    (pair.acceptor, sent)
}

#[test]
fn retrying_an_edited_failed_start_saves_the_new_words_before_starting() {
    let (mut work, mut calls, peer, mut out) = failed_start();
    work.write("Revised request".to_owned(), &mut calls, &mut out);
    work.retry(1, &mut calls, &mut out);
    work.tick(&mut calls, &mut out);
    let (peer, requests) = sent(&mut calls, peer);
    let saved = requests
        .into_iter()
        .find_map(|call| match call {
            Call::new_work_save { draft, .. } => Some(draft),
            _ => None,
        })
        .expect("Retry saves the edited draft before issuing Start");
    assert_eq!(saved.intent, "Revised request");
    work.saved(Ok(json!(NewWorkDraft { rev: 3, ..saved })), &mut calls, &mut out);
    assert!(
        work.deadline().is_some_and(|at| at <= calls.now),
        "A saved Start must wake immediately"
    );
    work.tick(&mut calls, &mut out);
    let (_, sent) = sent(&mut calls, peer);
    assert!(
        sent.iter()
            .any(|call| matches!(call, Call::new_work_start { base_rev: 3, .. }))
    );
}

#[test]
fn retrying_without_edits_keeps_the_failed_revision_despite_another_tabs_push() {
    let (mut work, mut calls, peer, mut out) = failed_start();
    work.arrived(
        NewWorkDraft {
            id: "nw_1".to_owned(),
            intent: "Another channel's request".to_owned(),
            rev: 3,
            ..NewWorkDraft::default()
        },
        &mut out,
    );
    work.retry(1, &mut calls, &mut out);
    assert!(
        work.deadline().is_some_and(|at| at <= calls.now),
        "An unchanged retry must wake immediately"
    );
    work.tick(&mut calls, &mut out);
    let (_, sent) = sent(&mut calls, peer);
    assert!(
        sent.iter()
            .any(|call| matches!(call, Call::new_work_start { base_rev: 2, .. }))
    );
}

#[test]
fn an_edited_blank_request_cannot_retry_a_failed_start() {
    let (mut work, mut calls, peer, mut out) = failed_start();
    work.write("  ".to_owned(), &mut calls, &mut out);
    let composer = out
        .patches
        .iter()
        .rev()
        .find_map(|patch| match patch {
            Patch::Reset { slot, records } if slot.model == Model::NewWorkDraft => {
                Some(serde_json::from_value::<NewWorkComposer>(records.first().unwrap().record.clone()).unwrap())
            }
            _ => None,
        })
        .unwrap();
    assert!(!composer.can_retry);
    work.retry(1, &mut calls, &mut out);
    work.tick(&mut calls, &mut out);
    let (_, sent) = sent(&mut calls, peer);
    assert!(sent.is_empty());
}

#[test]
fn start_enforces_the_reading_and_unacknowledged_result_guards_shown_to_its_tab() {
    for reading in [true, false] {
        let mut work = NewWork::default();
        let mut calls = Calls::new("start-guards".to_owned(), || 0.0);
        let mut out = Out::default();
        work.arrived(
            NewWorkDraft {
                id: "nw_1".to_owned(),
                intent: "Start me".to_owned(),
                rev: 1,
                ..Default::default()
            },
            &mut out,
        );
        work.open(1, None, &mut out);
        if reading {
            work.reading = Some(0);
        } else {
            work.results.insert(1, "previous-chain".to_owned());
        }
        work.show(&mut out);
        let shown: NewWorkComposer = out
            .patches
            .iter()
            .rev()
            .find_map(|patch| match patch {
                Patch::Reset { slot, records } if slot.model == Model::NewWorkDraft => {
                    Some(serde_json::from_value(records[0].record.clone()).unwrap())
                }
                _ => None,
            })
            .unwrap();
        assert!(!shown.can_start);
        work.start(1, &mut calls, &mut out);
        assert!(
            work.starting.is_none(),
            "Start must enforce the same guard as its projection"
        );
        work.reading = None;
        if !reading {
            work.seen(1, "previous-chain", &mut out);
        }
        work.start(1, &mut calls, &mut out);
        assert!(matches!(work.starting, Some(Starting::Saving { tab: 1, .. })));
    }
}

#[test]
fn typing_after_clearing_the_project_keeps_the_choice_even_before_a_projection() {
    let pair = Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
    let mut calls = Calls::new("project-edits".to_owned(), || 0.0);
    calls.conn = Some(pair.dialer);
    let mut work = NewWork::default();
    let mut out = Out::default();
    work.arrived(
        NewWorkDraft {
            id: "nw_1".to_owned(),
            intent: "Original".to_owned(),
            project: Some("storefront".to_owned()),
            rev: 1,
        },
        &mut out,
    );
    work.open(1, None, &mut out);
    work.write("Typing keeps the project".to_owned(), &mut calls, &mut out);
    assert_eq!(work.typed.as_ref().unwrap().project.as_deref(), Some("storefront"));
    work.clear_project(&mut calls, &mut out);
    work.write("Latest words after clear".to_owned(), &mut calls, &mut out);
    work.start(1, &mut calls, &mut out);
    work.tick(&mut calls, &mut out);
    let (_, requests) = sent(&mut calls, pair.acceptor);
    let saved = requests
        .into_iter()
        .find_map(|call| match call {
            Call::new_work_save { draft, .. } => Some(draft),
            _ => None,
        })
        .expect("Start first saves the current draft");
    assert_eq!(saved.intent, "Latest words after clear");
    assert_eq!(saved.project, None);
}
