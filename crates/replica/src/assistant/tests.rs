//! The Assistant's conversations as the core holds them: each opened conversation's stream takes its own card's events
//! only, and a conversation the owner closed is let go of, its card and its stream.

use model::{Card, Event, Time};
use serde_json::{Value, json};
use wire::app::{AgentStanding, AssistantView, Conversation, EventRead};

use super::*;
use crate::models::Owner;

const HOME: &str = "as_1";

fn card(id: &str) -> Card {
    let mut c = Card::default();
    id.clone_into(&mut c.id);
    HOME.clone_into(&mut c.home);
    c.origin = model::Origin::Assistant;
    c.rev = 1;
    c
}

fn conversation(id: &str) -> Conversation {
    let mut agent = AgentStanding::default();
    id.clone_into(&mut agent.card_id);
    HOME.clone_into(&mut agent.home);
    Conversation { card: card(id), agent }
}

fn event(id: i64, card: &str) -> EventRead {
    let e = Event {
        id,
        home: HOME.to_owned(),
        card_id: card.to_owned(),
        ..Event::default()
    };
    EventRead {
        event: e,
        activity: None,
    }
}

/// The ids the stream of conversation card holds once every patch written so far is applied, and whether it was let go.
fn stream(out: &Out, card: &str) -> (Vec<Key>, bool) {
    let mine = |slot: &crate::models::Slot| {
        slot.owner == Owner::Every && slot.model == Model::AssistantEvents(card.to_owned())
    };
    let (mut ids, mut gone) = (Vec::new(), false);
    for patch in &out.patches {
        match patch {
            Patch::Reset { slot, records } if mine(slot) => ids = records.iter().map(|r| r.id.clone()).collect(),
            Patch::Put { slot, id, .. } if mine(slot) && !ids.contains(id) => ids.push(id.clone()),
            Patch::Forget { slot } if mine(slot) => (ids, gone) = (Vec::new(), true),
            _ => {}
        }
    }
    (ids, gone)
}

/// The Assistant with conversations main and other, each stream asked for and answered empty.
fn held() -> (Assistant, Out) {
    let view = AssistantView {
        assistant: model::Assistant {
            id: HOME.to_owned(),
            card_id: "main".to_owned(),
            created_at: Time::default(),
        },
        conversations: vec![conversation("main"), conversation("other")],
        drafts: Vec::new(),
    };
    let (mut a, mut out) = (Assistant::default(), Out::default());
    a.set(&view, serde_json::to_value(&view).unwrap(), &mut out);
    let mut calls = Calls::new(String::new(), || 0.0);
    for c in ["main", "other"] {
        assert!(a.load(c));
        a.read(&mut calls);
        let seq = a.streams[c].seq;
        let empty = json!({ "events": [], "truncated": false });
        assert!(a.answered(c, seq, Ok(empty), &mut out).is_some_and(|r| r.is_ok()));
    }
    (a, out)
}

fn push(a: &mut Assistant, p: Push, out: &mut Out) {
    let record: Value = match &p {
        Push::event_added { event } => serde_json::to_value(event).unwrap(),
        Push::card_updated { card } => serde_json::to_value(card).unwrap(),
        _ => unreachable!(),
    };
    a.on_push(&p, &record, out);
}

#[test]
fn each_conversation_takes_its_own_events_and_a_closed_one_is_let_go() {
    let (mut a, mut out) = held();
    push(
        &mut a,
        Push::event_added {
            event: event(1, "other"),
        },
        &mut out,
    );
    push(
        &mut a,
        Push::event_added {
            event: event(2, "main"),
        },
        &mut out,
    );
    push(
        &mut a,
        Push::event_added {
            event: event(3, "c_child"),
        },
        &mut out,
    );
    assert_eq!(stream(&out, "main").0, vec![events::key(2)]);
    assert_eq!(stream(&out, "other").0, vec![events::key(1)]);

    let mut closed = card("other");
    closed.archived_at = Some(Time::default());
    closed.rev = 2;
    push(&mut a, Push::card_updated { card: closed }, &mut out);
    assert!(stream(&out, "other").1, "a closed conversation's stream is let go");
    assert!(!a.cards.has("other") && !a.load("other"));
    assert_eq!(stream(&out, "main").0, vec![events::key(2)]);
}
