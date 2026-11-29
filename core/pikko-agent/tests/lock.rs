//! Locked mode: while the screen is locked agentd refuses everything except
//! a small safe set, whoever asks. Also storing the cloud key.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use async_trait::async_trait;
use pikko_agent::ipc::{Request, Response, SecretString, Tier, Where};
use pikko_agent::lock::{
    FileLock, LOCKED_SAFE_TOOLS, LockWatch, LockedHintWatch, LogindLock, LogindSource, NeverLocked,
};
use pikko_agent::model::{ChatClient, ModelChooser, ModelError, Msg, OPENROUTER_KEY, Reply, SpendTracker};
use pikko_agent::platform::Platform;
use pikko_agent::secrets::{MemoryStore, SecretError, SecretStore};
use pikko_agent::service::Service;
use pikko_agent::tool::ToolError;
use pikko_agent::tools::media::{self, MediaCmd, MediaControl};
use pikko_agent::undo::{CommandRunner, FakeRunner, FallbackUndo};
use pikko_agent::{Executor, Policy};
use serde_json::Value;
use tokio::sync::broadcast::error::TryRecvError;
use uuid::Uuid;

const UNLOCK: &str = "I can do that after you unlock.";
const CLOUD_ASK: &str = "make 3 slides about my bakery";

/// A lock the test switches by hand.
#[derive(Default)]
struct Switch(AtomicBool);

impl LockWatch for Switch {
    fn locked(&self) -> bool {
        self.0.load(SeqCst)
    }
}

impl Switch {
    fn set(&self, on: bool) {
        self.0.store(on, SeqCst);
    }
}

struct TextModel;

#[async_trait]
impl ChatClient for TextModel {
    async fn chat(&self, _: &[Msg], _: &[Value]) -> Result<Reply, ModelError> {
        Ok(Reply::Text("local answer".into()))
    }
}

struct CannedCloud;

#[async_trait]
impl ChatClient for CannedCloud {
    async fn chat(&self, _: &[Msg], _: &[Value]) -> Result<Reply, ModelError> {
        Ok(Reply::Text("(pretend cloud reply)".into()))
    }
}

/// Plays pretend music and counts what it was asked to do.
#[derive(Default)]
struct FakeMedia(std::sync::Mutex<Vec<MediaCmd>>);

#[async_trait]
impl MediaControl for FakeMedia {
    async fn send(&self, cmd: MediaCmd) -> Result<String, ToolError> {
        self.0.lock().unwrap().push(cmd);
        Ok(match cmd {
            MediaCmd::Play => "Playing.",
            MediaCmd::Pause => "Paused.",
            MediaCmd::Next => "Skipped to the next track.",
        }
        .into())
    }
}

struct Env {
    _tmp: tempfile::TempDir,
    lock: Arc<Switch>,
    media: Arc<FakeMedia>,
    store: Arc<MemoryStore>,
    svc: Service,
}

/// The real tools on a pretend system, a pretend cloud, pretend music and a
/// lock the test controls.
fn env_with(policy: Policy) -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let home = base.join("home");
    let old = home.join("Downloads/old.deb");
    std::fs::create_dir_all(old.parent().unwrap()).unwrap();
    std::fs::write(&old, b"deb-bytes").unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(40 * 86_400))
        .unwrap();
    let staging = base.join("staging");
    let runner: Arc<dyn CommandRunner> = Arc::new(FakeRunner::new("fake,backlight,500,50%,1000"));
    let mut reg = pikko_agent::tools::registry_for(Platform::Linux, runner.clone(), staging.clone(), Some(home.clone()));
    let music = Arc::new(FakeMedia::default());
    media::register(&mut reg, music.clone());
    let undo = FallbackUndo::new(staging)
        .with_platform(Platform::Linux)
        .with_runner(runner)
        .with_file_roots(pikko_agent::tools::storage::cleanup_roots_for(Platform::Linux, &home));
    let store = Arc::new(MemoryStore::default());
    let chooser = ModelChooser::new(
        Arc::new(TextModel),
        "http://127.0.0.1:1/v1".into(),
        "m".into(),
        store.clone(),
        Arc::new(SpendTracker::new(0.0)),
    )
    .with_cloud_client(Arc::new(CannedCloud));
    let lock = Arc::new(Switch::default());
    let svc = Service { lock: lock.clone(), ..Service::new(Executor::new(policy, reg, Box::new(undo)), chooser) };
    Env { _tmp: tmp, lock, media: music, store, svc }
}

fn env() -> Env {
    env_with(Policy::defaults())
}

fn ask(text: &str) -> Request {
    Request::Ask { text: text.into(), stream: false }
}

fn assert_unlock_refusal(resp: &Response) {
    match resp {
        Response::Refused { message, .. } => assert_eq!(message, UNLOCK),
        other => panic!("expected the plain-words refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn locked_refuses_cleanup_with_plain_words() {
    let e = env();
    e.lock.set(true);
    let resp = e.svc.handle(ask("clean up my computer")).await;
    assert_unlock_refusal(&resp);
    assert_eq!(e.svc.executor.pending_count(), 0, "no approval card is waiting");
    // Unlocked, the same words ask first as usual.
    e.lock.set(false);
    assert!(matches!(e.svc.handle(ask("clean up my computer")).await, Response::NeedsApproval { .. }));
}

#[tokio::test]
async fn locked_allows_play_music() {
    let e = env();
    e.lock.set(true);
    for (text, cmd, said) in [
        ("play music", MediaCmd::Play, "Playing."),
        ("pause the music", MediaCmd::Pause, "Paused."),
        ("next song", MediaCmd::Next, "Skipped to the next track."),
    ] {
        match e.svc.handle(ask(text)).await {
            Response::Done { message, place, .. } => {
                assert_eq!(message, said);
                assert_eq!(place, Some(Where::Device));
            }
            other => panic!("{text}: {other:?}"),
        }
        assert_eq!(e.media.0.lock().unwrap().last(), Some(&cmd));
    }
    assert_eq!(LOCKED_SAFE_TOOLS, ["media.play", "media.pause", "media.next"]);
}

/// Says every change can be put back, so asks-first actions get approval
/// cards. Never actually used here.
struct AnyUndo;

#[async_trait]
impl pikko_agent::UndoStore for AnyUndo {
    fn can_undo(&self, _: &str) -> bool {
        true
    }
    async fn before(&self, _: &pikko_agent::ActionPlan) -> Result<pikko_agent::Snapshot, pikko_agent::undo::UndoError> {
        Err(pikko_agent::undo::UndoError::Unrecoverable("not in this test".into()))
    }
    async fn restore(&self, _: &pikko_agent::Snapshot) -> Result<(), pikko_agent::undo::UndoError> {
        Err(pikko_agent::undo::UndoError::Unrecoverable("not in this test".into()))
    }
}

#[tokio::test]
async fn locked_music_that_would_ask_first_is_refused_and_leaves_nothing_waiting() {
    let mut policy = Policy::defaults();
    policy.set("media.play", Tier::AsksFirst).unwrap();
    let mut reg = pikko_agent::Registry::new();
    let music = Arc::new(FakeMedia::default());
    media::register(&mut reg, music.clone());
    let lock = Arc::new(Switch::default());
    let svc = Service {
        lock: lock.clone(),
        ..Service::new(
            Executor::new(policy, reg, Box::new(AnyUndo)),
            ModelChooser::new(
                Arc::new(TextModel),
                "http://127.0.0.1:1/v1".into(),
                "m".into(),
                Arc::new(MemoryStore::default()),
                Arc::new(SpendTracker::new(0.0)),
            ),
        )
    };
    // Unlocked, it would show an approval card.
    let Response::NeedsApproval { id, .. } = svc.handle(ask("play music")).await else { panic!("asks first") };
    svc.handle(Request::Decline { id }).await;
    lock.set(true);
    assert_unlock_refusal(&svc.handle(ask("play music")).await);
    assert_eq!(svc.executor.pending_count(), 0, "no card is left waiting for after the unlock");
    assert!(music.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn locked_refuses_other_direct_actions() {
    let e = env();
    e.lock.set(true);
    for text in ["brightness up", "mute", "set volume to 40%"] {
        assert_unlock_refusal(&e.svc.handle(ask(text)).await);
    }
    assert!(e.svc.executor.history().is_empty(), "nothing was changed");
}

#[tokio::test]
async fn locked_never_uses_cloud() {
    let e = env();
    let mut rx = e.svc.events.subscribe();
    e.lock.set(true);
    let resp = e.svc.handle(Request::Ask { text: CLOUD_ASK.into(), stream: true }).await;
    assert_unlock_refusal(&resp);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)), "no CloudUse event");
    // A plain question that would go to the model on this device is refused too.
    assert_unlock_refusal(&e.svc.handle(ask("why is my laptop slow")).await);
    // Unlocked, the same ask does use the (pretend) cloud.
    e.lock.set(false);
    let resp = e.svc.handle(ask(CLOUD_ASK)).await;
    assert!(matches!(resp, Response::Done { place: Some(Where::Cloud), .. }), "{resp:?}");
    assert_eq!(rx.try_recv().unwrap(), Response::CloudUse { active: true });
}

#[tokio::test]
async fn locked_refuses_approve_of_earlier_pending() {
    let e = env();
    let Response::NeedsApproval { id, .. } = e.svc.handle(ask("clean up my computer")).await else {
        panic!("cleanup asks first");
    };
    e.lock.set(true);
    assert_unlock_refusal(&e.svc.handle(Request::Approve { id }).await);
    assert!(e.svc.executor.history().is_empty(), "nothing ran");
    // It is still waiting for an answer once unlocked.
    e.lock.set(false);
    let resp = e.svc.handle(Request::Approve { id }).await;
    assert!(matches!(resp, Response::Done { .. }), "{resp:?}");
}

#[tokio::test]
async fn locked_refuses_undo() {
    let e = env();
    let Response::Done { change_id: Some(change_id), .. } = e.svc.handle(ask("brightness up")).await else {
        panic!("brightness up can be put back");
    };
    e.lock.set(true);
    assert_unlock_refusal(&e.svc.handle(Request::Undo { change_id: Some(change_id) }).await);
    assert_unlock_refusal(&e.svc.handle(Request::Undo { change_id: None }).await);
    e.lock.set(false);
    assert!(matches!(e.svc.handle(Request::Undo { change_id: Some(change_id) }).await, Response::Done { .. }));
}

/// Every request type, sorted into what locked mode allows. The match has no
/// wildcard: a request type added later doesn't compile here until it is
/// placed, and the service refuses it while locked whatever is decided here,
/// because its gate is an allow-list.
fn allowed_while_locked(req: &Request) -> bool {
    match req {
        Request::Status | Request::Tiers | Request::Subscribe => true,
        // Only the safe music tools; see the tests above.
        Request::Ask { .. } => false,
        Request::Approve { .. }
        | Request::Decline { .. }
        | Request::Undo { .. }
        | Request::History
        | Request::SetTier { .. }
        | Request::ClearSafeMode
        | Request::EmptyStaging
        | Request::SetDeviceOnly { .. }
        | Request::SetCloudKey { .. } => false,
    }
}

fn every_request() -> Vec<Request> {
    vec![
        ask("why is my laptop slow"),
        Request::Approve { id: Uuid::new_v4() },
        Request::Decline { id: Uuid::new_v4() },
        Request::Undo { change_id: None },
        Request::Undo { change_id: Some(Uuid::new_v4()) },
        Request::History,
        Request::Tiers,
        Request::SetTier { action: "display.brightness".into(), tier: Tier::AsksFirst },
        Request::ClearSafeMode,
        Request::EmptyStaging,
        Request::SetDeviceOnly { on: false },
        Request::Status,
        Request::Subscribe,
        Request::SetCloudKey { key: SecretString::new("sk-or-v1-abcdef") },
    ]
}

#[tokio::test]
async fn locked_mode_is_an_allow_list() {
    let e = env();
    e.lock.set(true);
    for req in every_request() {
        let allowed = allowed_while_locked(&req);
        let resp = e.svc.handle(req.clone()).await;
        if allowed {
            assert!(matches!(resp, Response::Status(_) | Response::Tiers(_)), "{req:?}: {resp:?}");
        } else {
            assert_unlock_refusal(&resp);
        }
    }
    // Nothing locked mode refused had any effect.
    assert!(!e.svc.chooser.is_device_only());
    assert!(e.store.get(OPENROUTER_KEY).is_none());
    assert_eq!(e.svc.executor.tiers().iter().find(|(a, _)| a == "display.brightness").map(|t| t.1), None);
}

#[tokio::test]
async fn status_reports_the_lock() {
    let e = env();
    let Response::Status(s) = e.svc.handle(Request::Status).await else { panic!() };
    assert!(!s.locked);
    e.lock.set(true);
    let Response::Status(s) = e.svc.handle(Request::Status).await else { panic!() };
    assert!(s.locked);
}

// ------------------------------------------------------------- lock sources

#[test]
fn a_file_lock_holds_while_the_file_exists() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake-locked");
    let lock = FileLock::new(path.clone());
    assert!(!lock.locked());
    std::fs::write(&path, "1").unwrap();
    assert!(lock.locked());
    std::fs::remove_file(&path).unwrap();
    assert!(!lock.locked());
    assert!(!NeverLocked.locked());
}

/// A pretend logind: the session's LockedHint values come from a channel; a
/// closed channel is a read error.
type Hints = tokio::sync::mpsc::UnboundedReceiver<Result<bool, String>>;

struct FakeLogind {
    session: std::sync::Mutex<Option<Result<Option<Hints>, String>>>,
}

struct FakeWatch(Hints);

#[async_trait]
impl LockedHintWatch for FakeWatch {
    async fn next(&mut self) -> Result<bool, String> {
        self.0.recv().await.unwrap_or_else(|| Err("the session went away".into()))
    }
}

#[async_trait]
impl LogindSource for FakeLogind {
    async fn display_session(&self) -> Result<Option<Box<dyn LockedHintWatch>>, String> {
        // Answers once; afterwards the session can't be found again for now.
        match self.session.lock().unwrap().take() {
            Some(Ok(Some(rx))) => Ok(Some(Box::new(FakeWatch(rx)))),
            Some(Ok(None)) => Ok(None),
            Some(Err(e)) => Err(e),
            None => Err("logind isn't answering".into()),
        }
    }
}

async fn wait_until(what: &str, f: impl Fn() -> bool) {
    let end = tokio::time::Instant::now() + Duration::from_secs(5);
    while !f() {
        assert!(tokio::time::Instant::now() < end, "timed out waiting until {what}");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn logind_read_error_counts_as_locked() {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let source = Arc::new(FakeLogind { session: std::sync::Mutex::new(Some(Ok(Some(rx)))) });
    let lock = LogindLock::spawn_with(source, Duration::from_millis(10));
    assert!(lock.locked(), "locked until the first read");
    tx.send(Ok(false)).unwrap();
    wait_until("unlocked", || !lock.locked()).await;
    tx.send(Ok(true)).unwrap();
    wait_until("locked", || lock.locked()).await;
    tx.send(Ok(false)).unwrap();
    wait_until("unlocked again", || !lock.locked()).await;
    // A read error once the session was found: locked, and it stays locked
    // while the session can't be found again.
    tx.send(Err("org.freedesktop.DBus.Error.Timeout".into())).unwrap();
    wait_until("locked after the error", || lock.locked()).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(lock.locked());
}

#[tokio::test]
async fn logind_watch_ending_counts_as_locked() {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let source = Arc::new(FakeLogind { session: std::sync::Mutex::new(Some(Ok(Some(rx)))) });
    let lock = LogindLock::spawn_with(source, Duration::from_millis(10));
    tx.send(Ok(false)).unwrap();
    wait_until("unlocked", || !lock.locked()).await;
    drop(tx);
    wait_until("locked", || lock.locked()).await;
}

#[tokio::test]
async fn no_display_session_is_unlocked() {
    let source = Arc::new(FakeLogind { session: std::sync::Mutex::new(Some(Ok(None))) });
    let lock = LogindLock::spawn_with(source, Duration::from_secs(60));
    wait_until("unlocked", || !lock.locked()).await;
}

// ------------------------------------------------------------- the cloud key

/// A keyring that can't save.
struct FailingStore;

impl SecretStore for FailingStore {
    fn get(&self, _: &str) -> Option<String> {
        None
    }
    fn set(&self, _: &str, value: &str) -> Result<(), SecretError> {
        // Even an error that (wrongly) carries the value must not reach the reply.
        Err(SecretError(format!("could not store {value}")))
    }
}

fn reply_text(resp: &Response) -> String {
    serde_json::to_string(resp).unwrap()
}

#[tokio::test]
async fn set_cloud_key_stores_and_never_echoes() {
    let e = env();
    let key = "sk-or-v1-0123456789abcdef0123456789abcdef";
    let resp = e.svc.handle(Request::SetCloudKey { key: SecretString::new(format!("  {key}\n")) }).await;
    match &resp {
        Response::Done { message, .. } => assert_eq!(message, "Saved your OpenRouter key."),
        other => panic!("{other:?}"),
    }
    assert_eq!(e.store.get(OPENROUTER_KEY).as_deref(), Some(key), "stored without the stray spaces");
    let text = reply_text(&resp);
    for part in [key, "sk-or", "0123456789", "abcdef"] {
        assert!(!text.contains(part), "the reply holds part of the key: {text}");
    }
    let Response::Status(s) = e.svc.handle(Request::Status).await else { panic!() };
    assert!(s.cloud_configured);
}

#[tokio::test]
async fn set_cloud_key_failure_never_echoes() {
    let chooser = ModelChooser::new(
        Arc::new(TextModel),
        "http://127.0.0.1:1/v1".into(),
        "m".into(),
        Arc::new(FailingStore),
        Arc::new(SpendTracker::new(0.0)),
    );
    let svc = Service::new(
        Executor::new(Policy::defaults(), pikko_agent::Registry::new(), Box::new(FallbackUndo::new("/tmp/pikko-lock-test".into()))),
        chooser,
    );
    let resp = svc.handle(Request::SetCloudKey { key: SecretString::new("sk-or-v1-secretvalue") }).await;
    assert!(matches!(resp, Response::Error { .. }), "{resp:?}");
    let text = reply_text(&resp);
    assert!(!text.contains("secretvalue") && !text.contains("sk-or"), "{text}");
}

#[tokio::test]
async fn set_cloud_key_empty_refused() {
    let e = env();
    for blank in ["", "   ", "\n\t"] {
        match e.svc.handle(Request::SetCloudKey { key: SecretString::new(blank) }).await {
            Response::Refused { message, .. } => assert_eq!(message, "That key is empty."),
            other => panic!("{other:?}"),
        }
    }
    assert!(e.store.get(OPENROUTER_KEY).is_none());
}

#[tokio::test]
async fn set_cloud_key_refused_while_locked() {
    let e = env();
    e.lock.set(true);
    assert_unlock_refusal(&e.svc.handle(Request::SetCloudKey { key: SecretString::new("sk-or-v1-x") }).await);
    assert!(e.store.get(OPENROUTER_KEY).is_none());
}

#[test]
fn a_cloud_key_request_never_shows_the_key_in_debug_output() {
    let req = Request::SetCloudKey { key: SecretString::new("sk-or-v1-visible") };
    assert!(!format!("{req:?}").contains("visible"));
}

/// A model that is still thinking when the screen locks, then picks an action.
struct LocksWhileThinking(Arc<Switch>);

#[async_trait]
impl ChatClient for LocksWhileThinking {
    async fn chat(&self, _: &[Msg], _: &[Value]) -> Result<Reply, ModelError> {
        self.0.set(true);
        Ok(Reply::ToolCalls(vec![pikko_agent::ToolCall {
            tool: "audio.set_volume".into(),
            args: serde_json::json!({"percent": 90}),
        }]))
    }
}

#[tokio::test]
async fn actions_chosen_after_the_screen_locked_do_not_run() {
    let e = env();
    let svc = Service {
        lock: e.lock.clone(),
        ..Service::new(
            Executor::new(
                Policy::defaults(),
                pikko_agent::tools::registry_for(
                    Platform::Linux,
                    Arc::new(FakeRunner::new("Volume: 0.50")),
                    e._tmp.path().join("staging2"),
                    None,
                ),
                Box::new(FallbackUndo::new(e._tmp.path().join("staging2"))),
            ),
            ModelChooser::new(
                Arc::new(LocksWhileThinking(e.lock.clone())),
                "http://127.0.0.1:1/v1".into(),
                "m".into(),
                Arc::new(MemoryStore::default()),
                Arc::new(SpendTracker::new(0.0)),
            ),
        )
    };
    assert_unlock_refusal(&svc.handle(ask("why is my laptop slow")).await);
    assert!(svc.executor.history().is_empty(), "nothing ran");
}
