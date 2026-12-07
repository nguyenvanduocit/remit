//! The channel's New work draft survives reopening and is consumed once by Start.
use super::tests::{owner, rig};
use model::NewWorkDraft;

#[tokio::test(flavor = "multi_thread")]
async fn new_work_start_consumes_saved_words_once_and_rejects_a_late_save() {
    let r = rig();
    assert!(r.o.start_new_work(owner("empty-start"), 0).await.is_err());
    let saved =
        r.o.core
            .save_new_work(
                owner("save"),
                NewWorkDraft {
                    intent: "Find the reason and report the result".to_owned(),
                    ..NewWorkDraft::default()
                },
            )
            .await
            .unwrap();
    assert!(!saved.id.is_empty());
    let reopened = r.o.store.read(|s| s.new_work_draft()).await.unwrap();
    assert_eq!(reopened, saved);
    let (first, other) = tokio::join!(
        r.o.start_new_work(owner("start"), saved.rev),
        r.o.start_new_work(owner("other-tab"), saved.rev),
    );
    assert_ne!(first.is_ok(), other.is_ok());
    let (request, made) = match first {
        Ok(chain) => ("start", chain),
        Err(_) => ("other-tab", other.unwrap()),
    };
    assert_eq!(made.goal, saved.intent);
    let retry = r.o.start_new_work(owner(request), saved.rev).await.unwrap();
    assert_eq!(retry.id, made.id);
    let empty = r.o.store.read(|s| s.new_work_draft()).await.unwrap();
    assert!(empty.intent.is_empty());
    assert!(empty.id.is_empty());
    assert!(empty.rev > saved.rev);
    assert!(r.o.core.save_new_work(owner("late-save"), saved).await.is_err());
    assert_eq!(r.o.store.read(|s| s.chains()).await.unwrap().len(), 1);
    let deadline = tokio_util::sync::CancellationToken::new();
    deadline.cancel();
    r.o.shutdown(&deadline).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn new_work_keeps_project_and_refuses_an_unseen_revision() {
    let r = rig();
    r.o.store
        .update(|tx| {
            tx.put_project(model::Project {
                id: "p".to_owned(),
                name: "Product".to_owned(),
                ..model::Project::default()
            })
        })
        .await
        .unwrap();
    let initial = NewWorkDraft {
        intent: "Build the report".to_owned(),
        project: Some("p".to_owned()),
        ..NewWorkDraft::default()
    };
    let saved = r.o.core.save_new_work(owner("save"), initial.clone()).await.unwrap();
    let repeated = r.o.core.save_new_work(owner("save"), initial.clone()).await.unwrap();
    assert_eq!(saved, repeated);
    assert!(r.o.core.save_new_work(owner("stale-tab"), initial).await.is_err());
    let made = r.o.start_new_work(owner("start"), saved.rev).await.unwrap();
    let project =
        r.o.store
            .read(move |s| chains::project::project_of(s, &made))
            .await
            .unwrap();
    assert_eq!(project.as_deref(), Some("p"));
    let deadline = tokio_util::sync::CancellationToken::new();
    deadline.cancel();
    r.o.shutdown(&deadline).await;
}
