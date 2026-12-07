use super::*;
use crate::shell::{MessageBox, MessageTarget};
use serde_json::json;
use wire::app::{Delivery, DraftInput};

fn replica() -> Replica {
    Replica::new(Options {
        node: Node {
            id: "test".to_owned(),
            public_key: String::new(),
        },
        bundle: None,
        salt: "message".to_owned(),
        config: Config::default(),
        clock: || 0.0,
    })
}

fn ask(core: &mut Replica, ask: Ask) -> Vec<Output> {
    core.handle(1, Input::Ask { tab: 1, ask })
}

fn send_message(ticket: u64, draft: DraftInput, target: MessageTarget) -> Ask {
    Ask::SendMessage {
        ticket,
        r#box: MessageBox {
            home: draft.home,
            card_id: draft.card_id,
        },
        text: draft.text,
        target,
    }
}

fn kept(outputs: Vec<Output>) -> crate::shell::Kept {
    outputs
        .into_iter()
        .find_map(|o| match o {
            Output::Tell {
                told: Told::Keep { kept },
                ..
            } => Some(kept),
            _ => None,
        })
        .expect("the caller is told to keep its pending message")
}

#[test]
fn one_send_captures_input_before_the_shell_receives_its_id_and_keeps_the_request() {
    for target in [
        MessageTarget::Card {
            delivery: Delivery::Interrupt,
        },
        MessageTarget::Assistant {
            r#where: Box::new(model::Where {
                page: "chain".to_owned(),
                chain_id: Some("chain".to_owned()),
                ..Default::default()
            }),
            delivery: Delivery::Queue,
        },
    ] {
        let mut core = replica();
        let input: DraftInput = serde_json::from_value(json!({
            "id":"", "home":"home", "cardId":"card", "text":"Input", "attachments":[]
        }))
        .unwrap();
        // The worker has received the input, but the rendering channel has not read its reply.
        let _unread = ask(&mut core, Ask::Write { draft: json!(input) });
        let mut latest = input;
        latest.text = "Latest words at Enter".to_owned();
        let sent = kept(ask(&mut core, send_message(8, latest, target.clone())));
        assert_eq!(sent.sends.len(), 1);
        let row = &sent.sends[0];
        assert_eq!(row.row.text, "Latest words at Enter");
        assert_eq!(row.row.at, "home:card");
        assert_eq!(row.typed.len(), 1);
        let draft: DraftInput = serde_json::from_value(row.typed[0].draft.clone()).unwrap();
        assert!(!draft.id.is_empty());
        assert_eq!(row.row.drafts, vec![draft.id.clone()]);
        assert_eq!(draft.text, "Latest words at Enter");
        let call = call_of(
            row.call.clone(),
            Some(&Request {
                id: row.request.clone(),
            }),
        )
        .unwrap();
        match (target, call) {
            (
                MessageTarget::Card { delivery },
                Call::card_prompt {
                    draft_id,
                    delivery: sent,
                    ..
                },
            ) => {
                assert_eq!(draft_id, draft.id);
                assert_eq!(sent, delivery);
            }
            (
                MessageTarget::Assistant { r#where, delivery },
                Call::assistant_prompt {
                    draft_id,
                    delivery: sent,
                    r#where: context,
                    ..
                },
            ) => {
                assert_eq!(draft_id, draft.id);
                assert_eq!(sent, delivery);
                assert_eq!(context, *r#where);
            }
            other => panic!("wrong message destination: {other:?}"),
        }
        let mut reloaded = replica();
        let restored = kept(ask(&mut reloaded, Ask::Restore { kept: sent.clone() }));
        assert_eq!(restored.sends[0].request, sent.sends[0].request);
        assert_eq!(restored.sends[0].typed, sent.sends[0].typed);
    }
}

#[test]
fn repeated_enter_keeps_one_pending_message_and_new_input_keeps_the_first_words() {
    let mut core = replica();
    let input: DraftInput = serde_json::from_value(json!({
        "id":"", "home":"home", "cardId":"card", "text":"First", "attachments":[]
    }))
    .unwrap();
    let target = MessageTarget::Card {
        delivery: Delivery::Queue,
    };
    let _unread = ask(&mut core, Ask::Write { draft: json!(input) });
    let first = kept(ask(&mut core, send_message(1, input.clone(), target.clone())));
    let duplicate = ask(&mut core, send_message(2, input.clone(), target.clone()));
    assert!(duplicate.iter().any(|o| matches!(o, Output::Tell { told: Told::Failed { ticket: 2, failure }, .. } if failure.code == ErrorCode::Conflict)));
    assert!(!duplicate.iter().any(|o| matches!(
        o,
        Output::Tell {
            told: Told::Keep { .. },
            ..
        }
    )));
    // A new input can arrive with the stale id while the pending projection is still in flight.
    let mut second = input;
    second.id = first.sends[0].row.drafts[0].clone();
    second.text = "Second".to_owned();
    let _unread = ask(&mut core, Ask::Write { draft: json!(second) });
    let both = kept(ask(&mut core, send_message(3, second, target)));
    assert_eq!(both.sends.len(), 2);
    assert_eq!(both.sends[0].row.text, "First");
    assert_eq!(both.sends[0].typed[0].draft["text"], "First");
    assert_eq!(both.sends[1].row.text, "Second");
    assert_eq!(both.sends[1].typed[0].draft["text"], "Second");
    assert_ne!(both.sends[0].request, both.sends[1].request);
    assert_ne!(both.sends[0].row.drafts, both.sends[1].row.drafts);
}

#[test]
fn an_unread_saved_draft_id_is_reused_instead_of_creating_another_draft() {
    use crate::models::{Owner, Patch, Slot};
    use crate::shell::{Freshness, Row};
    let mut core = replica();
    let stored = model::Draft {
        id: "saved".to_owned(),
        home: "home".to_owned(),
        card_id: "card".to_owned(),
        text: "Saved words".to_owned(),
        rev: 3,
        ..Default::default()
    };
    let _unread = core.models.apply(
        vec![Patch::Reset {
            slot: Slot {
                owner: Owner::Chain("home".to_owned()),
                model: Model::ChainDrafts,
            },
            records: vec![Row {
                id: stored.id.clone(),
                record: json!(stored),
            }],
        }],
        |_, _| Freshness::Live { as_of: 1 },
    );
    let draft = serde_json::from_value(json!({
        "id":"", "home":"home", "cardId":"card", "text":"Saved words", "attachments":[]
    }))
    .unwrap();
    let sent = kept(ask(
        &mut core,
        send_message(
            1,
            draft,
            MessageTarget::Card {
                delivery: Delivery::Queue,
            },
        ),
    ));
    assert_eq!(sent.sends.len(), 1);
    assert_eq!(sent.sends[0].row.drafts, vec!["saved"]);
}

fn composer_box() -> MessageBox {
    MessageBox {
        home: "home".to_owned(),
        card_id: "card".to_owned(),
    }
}
fn attachment(id: &str) -> model::AttachmentRef {
    model::AttachmentRef {
        id: id.to_owned(),
        name: format!("{id}.txt"),
        media_type: "text/plain".to_owned(),
    }
}
fn send_current(core: &mut Replica, ticket: u64, text: &str) -> crate::shell::Kept {
    kept(ask(
        core,
        Ask::SendMessage {
            ticket,
            r#box: composer_box(),
            text: text.to_owned(),
            target: MessageTarget::Card {
                delivery: Delivery::Queue,
            },
        },
    ))
}

#[test]
fn field_edits_keep_removed_attachments_out_of_the_sent_snapshot() {
    let mut core = replica();
    let _ = ask(
        &mut core,
        Ask::PrefillMessage {
            r#box: composer_box(),
            text: "Original".to_owned(),
        },
    );
    let projection = ask(&mut core, Ask::Show { model: Model::Typed });
    assert!(projection.iter().any(|o| matches!(o,
        Output::Tell { told: Told::Model { model: Model::Typed, rows, .. }, .. }
            if rows.iter().any(|row| row.record["text"] == "Original")
    )));
    for id in ["a", "a", "b"] {
        let _ = ask(
            &mut core,
            Ask::AddMessageAttachment {
                r#box: composer_box(),
                attachment: attachment(id),
            },
        );
    }
    let _ = ask(
        &mut core,
        Ask::RemoveMessageAttachment {
            r#box: composer_box(),
            id: "a".to_owned(),
        },
    );
    let _ = ask(
        &mut core,
        Ask::WriteMessage {
            r#box: composer_box(),
            text: "Changed words".to_owned(),
        },
    );
    let _ = ask(
        &mut core,
        Ask::PrefillMessage {
            r#box: composer_box(),
            text: "Template must not replace words".to_owned(),
        },
    );
    let sent = send_current(&mut core, 1, "Changed words");
    assert_eq!(sent.sends.len(), 1);
    let draft: DraftInput = serde_json::from_value(sent.sends[0].typed[0].draft.clone()).unwrap();
    assert_eq!(draft.text, "Changed words");
    assert_eq!(draft.attachments, vec![attachment("b")]);
}

#[test]
fn two_removals_before_any_projection_cannot_restore_each_others_refs() {
    let mut core = replica();
    let _ = ask(
        &mut core,
        Ask::WriteMessage {
            r#box: composer_box(),
            text: "Message".to_owned(),
        },
    );
    for id in ["a", "b"] {
        let _ = ask(
            &mut core,
            Ask::AddMessageAttachment {
                r#box: composer_box(),
                attachment: attachment(id),
            },
        );
    }
    for id in ["a", "b"] {
        let _ = ask(
            &mut core,
            Ask::RemoveMessageAttachment {
                r#box: composer_box(),
                id: id.to_owned(),
            },
        );
    }
    let sent = send_current(&mut core, 1, "After removing both");
    let draft: DraftInput = serde_json::from_value(sent.sends[0].typed[0].draft.clone()).unwrap();
    assert_eq!(draft.text, "After removing both");
    assert!(draft.attachments.is_empty());
}

#[test]
fn new_composer_edits_do_not_change_the_attachments_of_a_pending_send() {
    let mut core = replica();
    let _ = ask(
        &mut core,
        Ask::WriteMessage {
            r#box: composer_box(),
            text: "First".to_owned(),
        },
    );
    let _ = ask(
        &mut core,
        Ask::AddMessageAttachment {
            r#box: composer_box(),
            attachment: attachment("a"),
        },
    );
    let first = send_current(&mut core, 1, "First");
    let _ = ask(
        &mut core,
        Ask::WriteMessage {
            r#box: composer_box(),
            text: "Second".to_owned(),
        },
    );
    let _ = ask(
        &mut core,
        Ask::AddMessageAttachment {
            r#box: composer_box(),
            attachment: attachment("b"),
        },
    );
    let _ = ask(
        &mut core,
        Ask::RemoveMessageAttachment {
            r#box: composer_box(),
            id: "a".to_owned(),
        },
    );
    let both = send_current(&mut core, 2, "Second");
    assert_eq!(both.sends.len(), 2);
    assert_eq!(both.sends[0], first.sends[0]);
    let second: DraftInput = serde_json::from_value(both.sends[1].typed[0].draft.clone()).unwrap();
    assert_eq!(second.text, "Second");
    assert_eq!(second.attachments, vec![attachment("b")]);
}
