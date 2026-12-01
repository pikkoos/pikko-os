//! agentd's side of computer control: `look` with consent, redaction and the
//! helper's life (started on use, dropped 30 s after the last use).
//!
//! Screenshots never touch disk: a capture lives in memory from the helper's
//! answer until it has been redacted and sent, and is then dropped.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use async_trait::async_trait;
use uuid::Uuid;

use super::consent::{PendingStore, QUESTION_TTL, ScreenAccess};
use super::helper::{BarState, HelperError, InputHelper, Permission};
use super::redact::redact;
use super::remote::{ChildLauncher, RemoteHelper, trusted_launcher};
use super::rules::NeverShow;
use super::session::{CANT_HIDE, Clock, outline};
use crate::events::EventHub;
use crate::ipc::{PendingQuestion, Response, Where};
use crate::lock::{LOCKED_REFUSAL, LockWatch};
use crate::model::{VisionHandle, VisionRoute, VisionSetupError};

/// The sentence every look asks with (R11).
pub const CLOUD_LOOK_SENTENCE: &str = "This uses a cloud model. It will see your screen (with passwords hidden).";
/// The reply with "This device only" on (R11).
pub const DEVICE_ONLY_WORDS: &str = "This computer is set to keep everything on the device, and the on-device model arrives in an update. Turn off \"This device only\" to let me use a cloud model for this.";
const NO_TRUSTED_DISPLAY: &str = "I can't reach the screen yet because the desktop isn't ready. Try again in a moment.";
const SPENT_WORDS: &str = "You've reached your monthly limit for cloud AI.";
/// The helper is dropped this long after its last use (R13).
pub const DEFAULT_IDLE_CLOSE: Duration = Duration::from_secs(30);

/// Where the screen-reading model comes from.
#[async_trait]
pub trait VisionSource: Send + Sync {
    fn device_only(&self) -> bool;
    /// The cloud model with its spending check.
    async fn cloud_route(&self) -> Result<VisionRoute, VisionSetupError>;
}

/// The real source: the chooser and its `models.toml`.
pub struct ChooserVision(pub VisionHandle);

#[async_trait]
impl VisionSource for ChooserVision {
    fn device_only(&self) -> bool {
        self.0.is_device_only()
    }
    async fn cloud_route(&self) -> Result<VisionRoute, VisionSetupError> {
        self.0.route(false).await
    }
}

/// Starts a helper. Errors are plain words.
pub trait HelperFactory: Send + Sync {
    fn start(&self) -> Result<Arc<dyn InputHelper>, String>;
}

/// Starts the real helper with the trusted display from the runtime folder.
pub struct RemoteHelperFactory {
    base: ChildLauncher,
    runtime_dir: PathBuf,
}

impl RemoteHelperFactory {
    pub fn new(base: ChildLauncher, runtime_dir: PathBuf) -> Self {
        Self { base, runtime_dir }
    }
}

impl HelperFactory for RemoteHelperFactory {
    fn start(&self) -> Result<Arc<dyn InputHelper>, String> {
        let launcher = trusted_launcher(self.base.clone(), &self.runtime_dir).map_err(|_| NO_TRUSTED_DISPLAY.to_string())?;
        Ok(Arc::new(RemoteHelper::new(Box::new(launcher))))
    }
}

enum Question {
    Look { window: Option<String>, route: VisionRoute },
}

#[derive(Default)]
struct Slot {
    helper: Option<Arc<dyn InputHelper>>,
    /// Bumped on every use; an idle timer only closes the helper if no use came after it.
    uses: u64,
}

pub struct ComputerService {
    me: Weak<ComputerService>,
    access: Arc<dyn ScreenAccess>,
    lock: Arc<dyn LockWatch>,
    events: Arc<EventHub>,
    vision: Arc<dyn VisionSource>,
    factory: Arc<dyn HelperFactory>,
    clock: Arc<dyn Clock>,
    never_show: NeverShow,
    idle_close: Duration,
    questions: PendingStore<Question>,
    slot: Mutex<Slot>,
    /// One look at a time.
    busy: tokio::sync::Mutex<()>,
}

impl ComputerService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        access: Arc<dyn ScreenAccess>,
        lock: Arc<dyn LockWatch>,
        events: Arc<EventHub>,
        vision: Arc<dyn VisionSource>,
        factory: Arc<dyn HelperFactory>,
        clock: Arc<dyn Clock>,
        idle_close: Duration,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| ComputerService {
            me: me.clone(),
            access,
            lock,
            events,
            vision,
            factory,
            clock,
            never_show: NeverShow::default(),
            idle_close,
            questions: PendingStore::new(QUESTION_TTL),
            slot: Mutex::new(Slot::default()),
            busy: tokio::sync::Mutex::new(()),
        })
    }

    /// True while a helper process exists.
    pub fn helper_running(&self) -> bool {
        self.slot.lock().unwrap_or_else(|e| e.into_inner()).helper.is_some()
    }

    /// The questions waiting for an answer.
    pub fn pending(&self) -> Vec<PendingQuestion> {
        self.questions.list(self.clock.now())
    }

    fn refused(message: impl Into<String>) -> Response {
        Response::Refused { message: message.into(), place: None }
    }

    /// The refusals every look goes through, in order, before anything starts.
    fn gate(&self) -> Option<Response> {
        if !self.access.allowed() {
            return Some(Self::refused(Permission::PikkoScreenAccess.how_to_turn_on()));
        }
        if self.lock.locked() {
            return Some(Self::refused(LOCKED_REFUSAL));
        }
        None
    }

    pub async fn look(&self, window: Option<String>) -> Response {
        if let Some(refusal) = self.gate() {
            return refusal;
        }
        if self.vision.device_only() {
            return Self::refused(DEVICE_ONLY_WORDS);
        }
        let route = match self.vision.cloud_route().await {
            Ok(r) => r,
            Err(e) => return Self::refused(e.to_string()),
        };
        // Cloud only (R11): every look asks first.
        let id = Uuid::new_v4();
        let question = PendingQuestion {
            id,
            summary: "Look at your screen".into(),
            details: vec![CLOUD_LOOK_SENTENCE.into()],
            approve_label: Some("Look".into()),
            place: Some(Where::Cloud),
        };
        self.questions.add(question.clone(), Question::Look { window, route }, self.clock.now());
        self.events.publish(Self::needs_approval(&question));
        Self::needs_approval(&question)
    }

    fn needs_approval(q: &PendingQuestion) -> Response {
        Response::NeedsApproval {
            id: q.id,
            summary: q.summary.clone(),
            details: q.details.clone(),
            not_run: Vec::new(),
            approve_label: q.approve_label.clone(),
            place: q.place,
        }
    }

    /// A yes to one of this service's questions. `None` when the id is not
    /// one of ours (unknown, answered already, or expired).
    pub async fn approve(&self, id: Uuid) -> Option<Response> {
        let (_, what) = self.questions.take(id, self.clock.now())?;
        // The switch, the lock and "This device only" are read again: they may have changed while it waited.
        if let Some(refusal) = self.gate() {
            return Some(refusal);
        }
        // "This device only" may have been switched on while it waited (R11).
        if self.vision.device_only() {
            return Some(Self::refused(DEVICE_ONLY_WORDS));
        }
        Some(match what {
            Question::Look { window, route } => self.do_look(window, route).await,
        })
    }

    pub fn decline(&self, id: Uuid) -> Option<Response> {
        self.questions.take(id, self.clock.now())?;
        Some(Response::Done { message: "Okay, I won't do that.".into(), place: None, change_id: None })
    }

    fn helper(&self) -> Result<Arc<dyn InputHelper>, String> {
        let mut slot = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        if slot.helper.is_none() {
            slot.helper = Some(self.factory.start()?);
        }
        slot.uses += 1;
        Ok(slot.helper.clone().expect("just set"))
    }

    /// Drops the helper `idle_close` after this use unless it is used again.
    fn schedule_idle_close(&self) {
        let uses = self.slot.lock().unwrap_or_else(|e| e.into_inner()).uses;
        let (me, wait) = (self.me.clone(), self.idle_close);
        tokio::spawn(async move {
            tokio::time::sleep(wait).await;
            if let Some(me) = me.upgrade() {
                let mut slot = me.slot.lock().unwrap_or_else(|e| e.into_inner());
                if slot.uses == uses {
                    slot.helper = None;
                }
            }
        });
    }

    async fn do_look(&self, window: Option<String>, route: VisionRoute) -> Response {
        let _one = self.busy.lock().await;
        let helper = match self.helper() {
            Ok(h) => h,
            Err(words) => return Self::refused(words),
        };
        let result = self.look_with(&*helper, window.as_deref(), &route).await;
        // The dot goes away on every path.
        let _ = helper.bar(BarState::Hidden).await;
        drop(helper);
        self.slot.lock().unwrap_or_else(|e| e.into_inner()).uses += 1;
        self.schedule_idle_close();
        result
    }

    async fn look_with(&self, helper: &dyn InputHelper, window: Option<&str>, route: &VisionRoute) -> Response {
        if let Err(e) = helper.bar(BarState::Looking).await {
            return helper_failure(e);
        }
        let capture = match helper.capture(window).await {
            Ok(c) => c,
            Err(e) => return helper_failure(e),
        };
        let elements = match helper.elements().await {
            Ok(e) => e,
            Err(e) => return helper_failure(e),
        };
        let png = redact(&capture, &elements, &self.never_show);
        drop(capture);
        if png.is_empty() {
            return Self::refused(CANT_HIDE);
        }
        let outline = outline(&elements, &self.never_show);
        let Some(_hold) = route.budget.hold_step(png.len()) else {
            return Self::refused(SPENT_WORDS);
        };
        let _cloud = self.events.cloud_use();
        match route.model.describe(&png, &outline).await {
            Ok(description) => Response::Looked { description, place: Some(Where::Cloud) },
            Err(e) => Response::Error { message: e.to_string() },
        }
    }
}

fn helper_failure(e: HelperError) -> Response {
    match e {
        HelperError::PermissionMissing { which } => ComputerService::refused(which.how_to_turn_on()),
        other => Response::Error { message: other.to_string() },
    }
}
