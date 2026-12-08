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

fn save_reply(
    core: &mut Replica,
    acceptor: link::Conn,
    result: Result<model::Draft, Failure>,
    while_saving: impl FnOnce(&mut Replica),
) -> link::Conn {
    save_with(core, acceptor, |_, _| result, while_saving)
}

fn save_with(
    core: &mut Replica,
    acceptor: link::Conn,
    reply: impl FnOnce(DraftInput, i64) -> Result<model::Draft, Failure>,
    while_saving: impl FnOnce(&mut Replica),
) -> link::Conn {
    core.calls.now = core.calls.now.saturating_add(crate::drafts::PAUSE);
    core.drafts.tick(&mut core.calls, false, &mut core.out);
    let mut pair = link::memory::Pair::new(core.calls.conn.take().unwrap(), acceptor);
    let (incoming, draft, base_rev) = pair
        .acceptor_events
        .iter()
        .find_map(|e| match e {
            Event::Call { id, method, body, .. } if method == "draft_save" => {
                let Call::draft_save { draft, base_rev, .. } = link::decode_call::<Call>(method, body).unwrap() else {
                    panic!("draft save")
                };
                Some((*id, draft, base_rev))
            }
            _ => None,
        })
        .expect("a draft save reaches the server");
    while_saving(core);
    pair.acceptor.reply(
        incoming,
        reply(draft, base_rev).map(|draft| link::Payload::encode(&draft).unwrap()),
    );
    pair.settle();
    let (id, result) = std::mem::take(&mut pair.dialer_events)
        .into_iter()
        .find_map(|e| match e {
            Event::Answer { id, result } => Some((id, result)),
            _ => None,
        })
        .unwrap();
    core.calls.conn = Some(pair.dialer);
    let (Purpose::DraftSave(saving), _, result) = core.calls.settled(id, result).unwrap() else {
        panic!("draft reply")
    };
    core.draft_answered(saving, result);
    pair.acceptor
}

fn remove(core: &mut Replica, box_: &MessageBox, id: &str) {
    core.ask(
        1,
        Ask::RemoveMessageAttachment {
            r#box: box_.clone(),
            id: id.to_owned(),
        },
    );
}

fn add(core: &mut Replica, box_: &MessageBox, id: &str) {
    core.ask(
        1,
        Ask::AddMessageAttachment {
            r#box: box_.clone(),
            attachment: attachment(id),
        },
    );
}

#[test]
fn typed_conflict_preserves_removal_and_concurrent_addition() {
    for home in ["agent", "assistant"] {
        for readd in [false, true] {
            let admitted = link::memory::Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
            let mut core = replica();
            core.calls.conn = Some(admitted.dialer);
            let box_ = MessageBox {
                home: home.to_owned(),
                card_id: "card".to_owned(),
            };
            core.ask(
                1,
                Ask::WriteMessage {
                    r#box: box_.clone(),
                    text: "Fresh words".to_owned(),
                },
            );
            add(&mut core, &box_, "a");
            add(&mut core, &box_, "b");
            remove(&mut core, &box_, "a");
            if readd {
                add(&mut core, &box_, "a");
                remove(&mut core, &box_, "b");
            } else {
                add(&mut core, &box_, "a");
                remove(&mut core, &box_, "a");
            }
            let local = core.message_draft(&box_);
            // Reload retains the explicit delta, rather than interpreting every absent remote ref as a removal.
            let kept = core.drafts.kept(&local.id).unwrap();
            core.drafts.restore(
                core.calls.now,
                serde_json::from_value(json!(kept)).unwrap(),
                &mut core.out,
            );
            let current = model::Draft {
                id: local.id,
                home: home.to_owned(),
                card_id: "card".to_owned(),
                text: "Fresh words".to_owned(),
                attachments: vec![attachment("a"), attachment("b"), attachment("c")],
                rev: 2,
                ..Default::default()
            };
            let failure = Failure::new(ErrorCode::Conflict, "another page edited")
                .with_detail(&model::FailureDetail::DraftConflict { current });
            let _acceptor = save_reply(&mut core, admitted.acceptor, Err(failure), |_| {});
            let actual = core.message_draft(&box_);
            assert_eq!(
                actual.attachments,
                vec![attachment(if readd { "a" } else { "b" }), attachment("c")]
            );
            assert_eq!(actual.text, "Fresh words");
        }
    }
}

#[test]
fn an_old_save_ack_keeps_a_newer_removal_but_releases_its_own_delta() {
    let admitted = link::memory::Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
    let mut core = replica();
    core.calls.conn = Some(admitted.dialer);
    let box_ = composer_box();
    core.ask(
        1,
        Ask::WriteMessage {
            r#box: box_.clone(),
            text: "Words".to_owned(),
        },
    );
    add(&mut core, &box_, "a");
    add(&mut core, &box_, "b");
    remove(&mut core, &box_, "a");
    let local = core.message_draft(&box_);
    let saved = model::Draft {
        id: local.id.clone(),
        home: local.home,
        card_id: local.card_id,
        text: local.text,
        attachments: vec![attachment("b")],
        rev: 1,
        ..Default::default()
    };
    let acceptor = save_reply(&mut core, admitted.acceptor, Ok(saved), |core| {
        add(core, &box_, "a");
        remove(core, &box_, "a");
        remove(core, &box_, "b");
        add(core, &box_, "d");
    });
    let delta = core.drafts.kept(&local.id).unwrap().removed_attachments;
    assert_eq!(delta.len(), 2);
    assert!(delta.contains(&"a".to_owned()) && delta.contains(&"b".to_owned()));
    let saved = model::Draft {
        id: local.id.clone(),
        home: "home".to_owned(),
        card_id: "card".to_owned(),
        text: "Words".to_owned(),
        attachments: vec![attachment("d")],
        rev: 2,
        ..Default::default()
    };
    let _acceptor = save_reply(&mut core, acceptor, Ok(saved), |core| {
        core.ask(
            1,
            Ask::WriteMessage {
                r#box: box_.clone(),
                text: "Newer words".to_owned(),
            },
        );
    });
    assert!(core.drafts.kept(&local.id).unwrap().removed_attachments.is_empty());
    assert_eq!(core.message_draft(&box_).text, "Newer words");
}

#[test]
fn removing_the_last_attachment_still_saves_with_cas_before_rebasing() {
    let admitted = link::memory::Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
    let mut core = replica();
    core.calls.conn = Some(admitted.dialer);
    let box_ = composer_box();
    add(&mut core, &box_, "a");
    remove(&mut core, &box_, "a");
    let local = core.message_draft(&box_);
    let current = model::Draft {
        id: local.id,
        home: local.home,
        card_id: local.card_id,
        attachments: vec![attachment("a"), attachment("c")],
        rev: 2,
        ..Default::default()
    };
    let failure = Failure::new(ErrorCode::Conflict, "another page added C")
        .with_detail(&model::FailureDetail::DraftConflict { current });
    let _acceptor = save_reply(&mut core, admitted.acceptor, Err(failure), |_| {});
    assert_eq!(core.message_draft(&box_).attachments, vec![attachment("c")]);
}

#[test]
fn a_new_attachment_added_while_a_blank_save_ends_the_old_draft_survives() {
    let admitted = link::memory::Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
    let mut core = replica();
    core.calls.conn = Some(admitted.dialer);
    let box_ = composer_box();
    add(&mut core, &box_, "a");
    remove(&mut core, &box_, "a");
    let blank = core.message_draft(&box_);
    let saved = model::Draft {
        id: blank.id.clone(),
        home: blank.home,
        card_id: blank.card_id,
        rev: 1,
        ..Default::default()
    };
    let _acceptor = save_reply(&mut core, admitted.acceptor, Ok(saved), |core| add(core, &box_, "d"));
    let latest = core.message_draft(&box_);
    assert_ne!(latest.id, blank.id);
    assert_eq!(latest.attachments, vec![attachment("d")]);
}

fn dispatch_sends(core: &mut Replica) {
    loop {
        let started = core.outbox.start(core.calls.now, &mut core.out);
        let ready = std::mem::take(&mut core.drafts.ready);
        if started.is_empty() && ready.is_empty() {
            break;
        }
        for (id, ids) in started {
            core.drafts.send(&mut core.calls, id, &ids, &mut core.out);
        }
        for saved in ready {
            core.send_ready(saved);
        }
    }
}

#[test]
fn input_sent_during_a_clear_follows_the_renewed_draft_without_retry() {
    for target in [
        MessageTarget::Card {
            delivery: Delivery::Queue,
        },
        MessageTarget::Assistant {
            r#where: Box::new(model::Where {
                page: "chain".to_owned(),
                chain_id: Some("home".to_owned()),
                card_id: Some("card".to_owned()),
                ..Default::default()
            }),
            delivery: Delivery::Steer,
        },
    ] {
        for text in ["", "Latest words after clearing"] {
            let admitted = link::memory::Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
            let mut core = replica();
            core.calls.conn = Some(admitted.dialer);
            let box_ = composer_box();
            add(&mut core, &box_, "a");
            remove(&mut core, &box_, "a");
            let blank = core.message_draft(&box_);
            let saved = model::Draft {
                id: blank.id.clone(),
                home: blank.home.clone(),
                card_id: blank.card_id.clone(),
                rev: 1,
                ..Default::default()
            };
            let mut request = String::new();
            let acceptor = save_reply(&mut core, admitted.acceptor, Ok(saved), |core| {
                add(core, &box_, "d");
                core.ask(
                    1,
                    Ask::SendMessage {
                        ticket: 77,
                        r#box: box_.clone(),
                        text: text.to_owned(),
                        target: target.clone(),
                    },
                );
                dispatch_sends(core);
                request = core.outbox.kept(&core.drafts).unwrap().sends[0].request.clone();
            });
            let image = core.outbox.kept(&core.drafts).unwrap();
            assert_eq!(image.sends.len(), 1);
            let row = &image.sends[0];
            let renewed: DraftInput = serde_json::from_value(row.typed[0].draft.clone()).unwrap();
            assert_ne!(
                renewed.id, blank.id,
                "clear acknowledgement gives newer input a live id"
            );
            assert_eq!(renewed.attachments, vec![attachment("d")]);
            assert_eq!(renewed.text, text);
            assert!(
                row.typed[0].removed_attachments.is_empty(),
                "the acknowledged removal is complete"
            );
            assert_eq!(row.row.drafts, vec![renewed.id.clone()]);
            assert_eq!(row.request, request);
            let restored = kept(ask(
                &mut replica(),
                Ask::Restore {
                    kept: serde_json::from_value(json!(image)).unwrap(),
                },
            ));
            assert_eq!(restored.sends[0].request, request);
            assert_eq!(restored.sends[0].row.drafts, vec![renewed.id.clone()]);
            assert_eq!(restored.sends[0].call, image.sends[0].call);
            assert_eq!(restored.sends[0].typed, image.sends[0].typed);
            let acceptor = save_with(
                &mut core,
                acceptor,
                |draft, base_rev| {
                    assert_ne!(draft.id, blank.id, "a cleared id must not be saved again");
                    assert_eq!(base_rev, 0);
                    assert_eq!(draft, renewed);
                    Ok(model::Draft {
                        id: draft.id,
                        home: draft.home,
                        card_id: draft.card_id,
                        text: draft.text,
                        attachments: draft.attachments,
                        rev: 1,
                        ..Default::default()
                    })
                },
                |_| {},
            );
            dispatch_sends(&mut core);
            let pair = link::memory::Pair::new(core.calls.conn.take().unwrap(), acceptor);
            let prompts: Vec<Call> = pair
                .acceptor_events
                .iter()
                .filter_map(|event| match event {
                    Event::Call { method, body, .. }
                        if matches!(method.as_str(), "card_prompt" | "assistant_prompt") =>
                    {
                        Some(link::decode_call::<Call>(method, body).unwrap())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(prompts.len(), 1, "the queued input goes once, without an owner Retry");
            match (&target, &prompts[0]) {
                (
                    MessageTarget::Card { delivery: wanted },
                    Call::card_prompt {
                        request: sent,
                        draft_id,
                        delivery,
                    },
                ) => {
                    assert_eq!(draft_id, &renewed.id);
                    assert_eq!(sent.id, request);
                    assert_eq!(delivery, wanted);
                }
                (
                    MessageTarget::Assistant {
                        r#where: wanted_where,
                        delivery: wanted,
                    },
                    Call::assistant_prompt {
                        request: sent,
                        draft_id,
                        r#where,
                        delivery,
                    },
                ) => {
                    assert_eq!(draft_id, &renewed.id);
                    assert_eq!(sent.id, request);
                    assert_eq!(delivery, wanted);
                    assert_eq!(r#where, wanted_where.as_ref());
                }
                _ => panic!("the destination captured at Send must stay the same"),
            }
        }
    }
}

#[test]
fn a_pending_send_follows_the_authoritative_draft_id_after_conflict() {
    let admitted = link::memory::Pair::admitted(link::Config::default(), &[wire::app::CAPABILITY], &[]);
    let mut core = replica();
    core.calls.conn = Some(admitted.dialer);
    let box_ = composer_box();
    core.ask(
        1,
        Ask::WriteMessage {
            r#box: box_.clone(),
            text: "Old plus latest words".to_owned(),
        },
    );
    add(&mut core, &box_, "d");
    core.ask(
        1,
        Ask::SendMessage {
            ticket: 88,
            r#box: box_.clone(),
            text: "Old plus latest words".to_owned(),
            target: MessageTarget::Card {
                delivery: Delivery::Queue,
            },
        },
    );
    dispatch_sends(&mut core);
    let current = model::Draft {
        id: "other-page-draft".to_owned(),
        home: box_.home.clone(),
        card_id: box_.card_id.clone(),
        text: "Old".to_owned(),
        attachments: vec![attachment("c")],
        rev: 1,
        ..Default::default()
    };
    let failure = Failure::new(ErrorCode::Conflict, "another page opened this draft first")
        .with_detail(&model::FailureDetail::DraftConflict { current });
    let acceptor = save_reply(&mut core, admitted.acceptor, Err(failure), |_| {});
    dispatch_sends(&mut core);
    let image = core.outbox.kept(&core.drafts).unwrap();
    let pending = &image.sends[0];
    assert_eq!(pending.row.drafts, vec!["other-page-draft".to_owned()]);
    let request = pending.request.clone();
    core.ask(
        1,
        Ask::Resend {
            id: pending.row.id.clone(),
        },
    );
    dispatch_sends(&mut core);
    let acceptor = save_with(
        &mut core,
        acceptor,
        |draft, base_rev| {
            assert_eq!(draft.id, "other-page-draft");
            assert_eq!(base_rev, 1);
            assert_eq!(draft.text, "Old plus latest words");
            assert_eq!(draft.attachments, vec![attachment("c"), attachment("d")]);
            Ok(model::Draft {
                id: draft.id,
                home: draft.home,
                card_id: draft.card_id,
                text: draft.text,
                attachments: draft.attachments,
                rev: 2,
                ..Default::default()
            })
        },
        |_| {},
    );
    dispatch_sends(&mut core);
    let pair = link::memory::Pair::new(core.calls.conn.take().unwrap(), acceptor);
    let calls: Vec<Call> = pair
        .acceptor_events
        .iter()
        .filter_map(|event| match event {
            Event::Call { method, body, .. } if method == "card_prompt" => {
                Some(link::decode_call::<Call>(method, body).unwrap())
            }
            _ => None,
        })
        .collect();
    assert_eq!(calls.len(), 1);
    let Call::card_prompt {
        request: sent,
        draft_id,
        ..
    } = &calls[0]
    else {
        panic!("card prompt")
    };
    assert_eq!(draft_id, "other-page-draft");
    assert_eq!(sent.id, request);
}
