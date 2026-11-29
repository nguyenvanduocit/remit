//! A login whose refresh token Anthropic refused (Claude Code: "Failed to authenticate: OAuth session expired and could not
//! be refreshed") can only be mended by a sign-in, which only the owner can do (ADR-0087): the probe that finds it signed
//! out asks him, in one inbox item, to sign that account in again. The item starts no sign-in by itself; his Sign in does,
//! and one that runs out leaves the item open to start again. It closes once the account answers.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use model::{Account, InboxItem, InboxKind, InboxStatus, by_owner};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use wire::runtime::{Failure, FailureCategory};

use crate::tests::{NOW, Rig, rig_with};

/// What Claude Code 2.1.332 ends a turn with once its stored refresh token is refused (`authentication_failed`).
const EXPIRED: &str = "Failed to authenticate: OAuth session expired and could not be refreshed";

/// Sessions on an account whose every turn fails with what the provider says now, or answers when it says nothing.
#[derive(Default)]
struct Provider(Arc<Mutex<Option<Failure>>>);

impl Provider {
    fn says(&self, f: Option<Failure>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = f;
    }
}

impl agent::Launcher for Provider {
    fn start(
        &self,
        spec: agent::Spec,
        h: Arc<dyn agent::Handler>,
    ) -> agent::BoxFuture<'_, Result<Box<dyn agent::Session>, agent::Error>> {
        let failure = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        Box::pin(async move {
            let s: Box<dyn agent::Session> = Box::new(Turn {
                id: spec.card_id,
                failure,
                h,
            });
            Ok(s)
        })
    }
}

struct Turn {
    id: String,
    failure: Option<Failure>,
    h: Arc<dyn agent::Handler>,
}

impl agent::Session for Turn {
    fn id(&self) -> &str {
        &self.id
    }
    fn prompt(&self, _prompt: model::Prompt) -> agent::BoxFuture<'_, Result<model::StopReason, agent::Error>> {
        Box::pin(async move {
            if let Some(f) = self.failure.clone() {
                return Err(agent::Error::Failure(f));
            }
            self.h.on_update(agent::Update::MessageChunk("ok".to_owned()));
            Ok(model::StopReason::EndTurn)
        })
    }
    fn steer(&self, _prompt: model::Prompt) -> agent::BoxFuture<'_, Result<bool, agent::Error>> {
        Box::pin(async { Ok(false) })
    }
    fn cancel(&self) -> agent::BoxFuture<'_, Result<(), agent::Error>> {
        Box::pin(async { Ok(()) })
    }
    fn close(&self) {}
    fn context_lost(&self) -> bool {
        false
    }
    fn move_to(&self, _account: String) -> agent::BoxFuture<'_, Result<(), agent::Error>> {
        Box::pin(async { Ok(()) })
    }
}

/// Config dirs whose sign-in gives a link and ends, unfinished, when its lifetime is up (ends).
#[derive(Default)]
struct Dirs {
    ends: Arc<Notify>,
    started: Mutex<usize>,
    discarded: Mutex<Vec<String>>,
}

#[async_trait]
impl orch::AccountDirs for Dirs {
    async fn prepare(&self, _id: &str) -> Result<(), agent::Error> {
        Ok(())
    }
    async fn sign_in(&self, _id: &str) -> Result<Arc<dyn orch::Login>, agent::Error> {
        let mut started = self.started.lock().unwrap_or_else(PoisonError::into_inner);
        *started = started.saturating_add(1);
        Ok(Arc::new(RunsOut(Arc::clone(&self.ends))))
    }
    async fn email(&self, _id: &str) -> Result<String, agent::Error> {
        Ok("seat@example.com".to_owned())
    }
    async fn discard(&self, id: &str) -> Result<(), agent::Error> {
        self.discarded
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(id.to_owned());
        Ok(())
    }
}

struct RunsOut(Arc<Notify>);

#[async_trait]
impl orch::Login for RunsOut {
    fn url(&self) -> String {
        "https://claude.ai/oauth/authorize?test".to_owned()
    }
    async fn code(&self, _code: &str) -> Result<(), agent::Error> {
        Ok(())
    }
    fn done(&self) -> agent::BoxFuture<'static, ()> {
        let ends = Arc::clone(&self.0);
        Box::pin(async move { ends.notified().await })
    }
    fn err(&self) -> Option<String> {
        Some("the sign-in stayed open past its lifetime".to_owned())
    }
    fn cancel(&self) {}
}

fn failure(category: FailureCategory, title: &str) -> Option<Failure> {
    Some(Failure {
        category,
        title: title.to_owned(),
        resets_at: None,
    })
}

async fn sign_ins(r: &Rig) -> Vec<InboxItem> {
    let open = r.o.store.read(|s| s.open_inbox()).await.unwrap();
    open.into_iter().filter(|i| i.kind == InboxKind::Login).collect()
}

async fn item(r: &Rig, id: &str) -> InboxItem {
    let id = id.to_owned();
    r.o.store.read(move |s| s.inbox_item(&id)).await.unwrap()
}

#[tokio::test]
async fn a_login_whose_oauth_session_expired_has_one_item_to_sign_it_in_again() {
    let provider = Arc::new(Provider::default());
    let dirs = Arc::new(Dirs::default());
    let r = rig_with(
        |c| c.core.accounts = Some(dirs.clone()),
        provider.clone(),
        Arc::new(|| NOW),
    );
    let core = &r.o.core;
    core.ensure_assistant().await.unwrap();
    for (id, email) in [("a_seat", "seat@example.com"), ("a_org", "org@example.com")] {
        let a = Account {
            id: id.to_owned(),
            email: email.to_owned(),
            created_at: NOW,
            ..Account::default()
        };
        core.remember_account(a).await.unwrap();
    }
    let stop = CancellationToken::new();

    // An organization not allowed is not mended by signing in: nothing is asked.
    provider.says(failure(
        FailureCategory::Access,
        "Your organization does not allow this login",
    ));
    core.probe_account(&stop, "a_org").await;
    assert!(sign_ins(&r).await.is_empty());

    // The login ended: one item asks, and starts no sign-in.
    provider.says(failure(FailureCategory::SignedOut, EXPIRED));
    core.probe_account(&stop, "a_seat").await;
    let health = core.health();
    let seat = health.accounts.iter().find(|a| a.id == "a_seat").unwrap();
    assert!(!seat.ok && seat.error == EXPIRED, "{seat:?}");
    let asks = sign_ins(&r).await;
    assert_eq!(asks.len(), 1, "{asks:?}");
    let ask = asks.first().unwrap().clone();
    assert_eq!(ask.title, "Sign seat@example.com in again");
    assert!(ask.detail.contains(EXPIRED) && ask.link.is_empty(), "{ask:?}");
    assert_eq!(*dirs.started.lock().unwrap(), 0);

    // Probes go on while the owner is away: still that one item.
    core.probe_account(&stop, "a_seat").await;
    core.probe_account(&stop, "a_seat").await;
    assert_eq!(sign_ins(&r).await.len(), 1);

    // He presses Sign in: the item holds the sign-in's link.
    r.o.answer_item(
        &ask.id,
        orch::chains::account_signin::SIGN_IN_OPTION,
        "",
        by_owner("owner", "web"),
    )
    .await
    .unwrap();
    let signing = item(&r, &ask.id).await;
    assert!(
        signing.status == InboxStatus::Open && !signing.link.is_empty() && signing.options.is_empty(),
        "{signing:?}"
    );
    assert_eq!(*dirs.started.lock().unwrap(), 1);

    // The sign-in outlives its lifetime unfinished: the same item waits, Sign in back, nothing withdrawn.
    dirs.ends.notify_one();
    let mut back = signing.clone();
    for _ in 0..250 {
        back = item(&r, &ask.id).await;
        if !back.options.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        back.status == InboxStatus::Open && back.link.is_empty() && back.options.len() == 1,
        "{back:?}"
    );
    assert!(!back.detail.contains("Add account"), "{back:?}");
    assert_eq!(sign_ins(&r).await.len(), 1);

    // The account answers again: the item closes.
    provider.says(None);
    core.probe_account(&stop, "a_seat").await;
    assert!(sign_ins(&r).await.is_empty());
    assert_eq!(item(&r, &ask.id).await.status, InboxStatus::Cancelled);

    // A server that stopped mid sign-in left its item open with a dead link, its sign-in gone with the process: the next
    // probe that finds the login ended gives Sign in back to that item, and asks nothing more.
    provider.says(failure(FailureCategory::SignedOut, EXPIRED));
    let left = left_open(&r, "i_left", "a_seat").await;
    core.probe_account(&stop, "a_seat").await;
    assert_eq!(sign_ins(&r).await.len(), 1);
    let mended = item(&r, &left.id).await;
    assert!(
        mended.status == InboxStatus::Open && mended.link.is_empty() && mended.options.len() == 1,
        "{mended:?}"
    );

    // An Add account item left so is withdrawn at start: no account waits on it. The one to sign in again waits on.
    let added = left_open(&r, "i_added", "a_new").await;
    core.recover().await.unwrap();
    assert_eq!(item(&r, &added.id).await.status, InboxStatus::Cancelled);
    assert_eq!(item(&r, &left.id).await.options.len(), 1);
    let discarded = || dirs.discarded.lock().unwrap().clone();
    assert!(discarded().contains(&"a_new".to_owned()), "{:?}", discarded());

    // What is stored decides, not the accounts in use: with those lost (a store unread at start leaves the default
    // alone), an item of a stored account still gets Sign in, and its login and transcripts stay.
    let kept = left_open(&r, "i_kept", "a_seat").await;
    core.shared().accounts.clear();
    core.repair_sign_ins().await;
    let kept = item(&r, &kept.id).await;
    assert!(kept.status == InboxStatus::Open && kept.options.len() == 1, "{kept:?}");
    assert!(!discarded().contains(&"a_seat".to_owned()), "{:?}", discarded());
}

/// An open sign-in item of account, holding the link of a sign-in no process runs.
async fn left_open(r: &Rig, id: &str, account: &str) -> InboxItem {
    let it = InboxItem {
        id: id.to_owned(),
        home: r.o.core.the_assistant().unwrap().id,
        kind: InboxKind::Login,
        title: "Sign in".to_owned(),
        status: InboxStatus::Open,
        created_at: NOW,
        account: account.to_owned(),
        link: "https://claude.ai/oauth/authorize?gone".to_owned(),
        ..InboxItem::default()
    };
    r.o.store.update(move |tx| tx.put_inbox(it)).await.unwrap()
}
