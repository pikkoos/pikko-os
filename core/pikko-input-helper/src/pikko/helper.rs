use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use pikko_agent::computer::{
    BarState, Capture, ComputerAction, Element, HelperError, HelperEvent, InputHelper, Point, Rect,
};

use super::a11y_switch::{A11ySwitch, ZbusA11yStatus};
use super::atspi::{AtspiTree, ZbusAtspi};
use super::breakflag::BreakFlag;
use super::capture::WindowSource;
use super::config::PikkoConfig;
use super::elements::{self, NoShellGuard, Seen, ShellGuard};
use super::layout::RgbaFrame;
use super::toplevels::LiveSource;
use super::windows::proc_scope_app_id;
use super::wl::WlHandle;

const NOT_WIRED: &str = "Not wired yet.";

fn not_wired<T>() -> Result<T, HelperError> {
    Err(HelperError::Failed(NOT_WIRED.into()))
}

pub struct PikkoHelper {
    pub(super) config: PikkoConfig,
    #[allow(dead_code)] // tripped by the pause latch (Task 22), read by Tasks 29 and 30
    break_flag: BreakFlag,
    /// The shell's guard (R5). Until the D-Bus client exists (Task 22) there
    /// is none, so every read is refused; `--fake-guard` stands one in.
    guard: Arc<dyn ShellGuard>,
    /// The AT-SPI reader, connected on first use.
    atspi: Arc<std::sync::Mutex<Option<AtspiTree<ZbusAtspi>>>>,
    /// Wait between choosing the output and requesting the copy.
    #[cfg(feature = "test-hooks")]
    pub(super) delay_before_copy: Option<std::time::Duration>,
    /// The connection thread to the trusted display, started on first use.
    pub(super) wl: tokio::sync::Mutex<Option<Arc<WlHandle>>>,
    /// The latest screen picture, in memory only and overwritten by the next.
    #[allow(dead_code)] // read by the look pipeline (Tasks 20 and 23)
    pub(super) latest: tokio::sync::Mutex<Option<RgbaFrame>>,
    /// The live window list `capture` and `elements` follow.
    pub(super) windows: Arc<dyn WindowSource>,
}

impl PikkoHelper {
    pub fn new(config: PikkoConfig) -> Self {
        let windows: Arc<dyn WindowSource> = Arc::new(LiveSource::new(config.display.clone()));
        Self {
            config,
            wl: tokio::sync::Mutex::new(None),
            latest: tokio::sync::Mutex::new(None),
            windows,
            break_flag: BreakFlag::new(),
            guard: Arc::new(NoShellGuard),
            atspi: Arc::new(std::sync::Mutex::new(None)),
            #[cfg(feature = "test-hooks")]
            delay_before_copy: std::env::var("PIKKO_HELPER_DELAY_BEFORE_COPY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .map(std::time::Duration::from_millis),
        }
    }

    #[cfg(feature = "test-hooks")]
    pub fn with_fake_guard(mut self, file: std::path::PathBuf) -> Self {
        self.guard = Arc::new(elements::FileGuard(file));
        self
    }

    /// Uses `guard` to reach the shell.
    #[allow(dead_code)] // the D-Bus client sets it (Task 22)
    pub fn with_guard(mut self, guard: Arc<dyn ShellGuard>) -> Self {
        self.guard = guard;
        self
    }

    /// Reads the windows and the accessibility tree once, on a blocking
    /// thread. The accessibility switch is on for the length of the read and
    /// put back after (R16).
    async fn read_seen(&self, screens: Vec<Rect>, want_focus: bool) -> Result<Seen, HelperError> {
        let windows = self.windows.clone();
        let atspi = self.atspi.clone();
        let never_show = self.config.never_show.clone();
        tokio::task::spawn_blocking(move || {
            let list = windows.windows().map_err(|_| HelperError::Failed("I can't list the windows right now.".into()))?;
            let status = ZbusA11yStatus::connect();
            let _switch = status.as_ref().ok().map(|s| A11ySwitch::on(s));
            let mut slot = atspi.lock().unwrap_or_else(|e| e.into_inner());
            if slot.is_none() {
                // A bus that can't be reached reads nothing: every window is hidden whole.
                *slot = ZbusAtspi::connect().ok().map(|r| AtspiTree::new(r, Vec::new()));
            }
            Ok(elements::collect(slot.as_mut(), &list, &never_show, &screens, &proc_scope_app_id, want_focus))
        })
        .await
        .map_err(|_| HelperError::Failed("I couldn't read the screen.".into()))?
    }

    pub fn config(&self) -> &PikkoConfig {
        &self.config
    }

    /// Whether the trusted display accepts a connection. Nothing is sent.
    pub fn display_reachable(&self) -> bool {
        std::os::unix::net::UnixStream::connect(&self.config.display).is_ok()
    }
}

#[async_trait]
impl InputHelper for PikkoHelper {
    async fn screens(&self) -> Result<Vec<Rect>, HelperError> {
        if !self.display_reachable() {
            return Err(HelperError::Unreachable);
        }
        self.screens_now().await
    }
    async fn capture(&self, window: Option<&str>) -> Result<Capture, HelperError> {
        if !self.display_reachable() {
            return Err(HelperError::Unreachable);
        }
        self.capture_now(window).await
    }
    async fn elements(&self) -> Result<Vec<Element>, HelperError> {
        if !self.display_reachable() {
            return Err(HelperError::Unreachable);
        }
        // The shell is asked first (R5), before anything is read.
        let state = elements::check(&*self.guard).await?;
        let screens = self.screens_now().await?;
        elements::elements_after_guard(&state, &screens, &self.config.never_show, self.read_seen(screens.clone(), false)).await
    }
    async fn element_at(&self, p: Point) -> Result<Option<Element>, HelperError> {
        if !self.display_reachable() {
            return Err(HelperError::Unreachable);
        }
        let state = elements::check(&*self.guard).await?;
        let screens = self.screens_now().await?;
        elements::element_at_after_guard(&state, &screens, p, self.read_seen(screens.clone(), false)).await
    }
    async fn focused(&self) -> Result<Option<Element>, HelperError> {
        if !self.display_reachable() {
            return Err(HelperError::Unreachable);
        }
        let state = elements::check(&*self.guard).await?;
        let screens = self.screens_now().await?;
        elements::focused_after_guard(&state, &screens, self.read_seen(screens.clone(), true)).await
    }
    async fn perform(&self, _a: &ComputerAction) -> Result<(), HelperError> {
        not_wired()
    }
    async fn user_active_since(&self, _t: Instant) -> Result<bool, HelperError> {
        not_wired()
    }
    async fn bar(&self, _state: BarState) -> Result<(), HelperError> {
        not_wired()
    }
    async fn events(&self) -> Result<Vec<HelperEvent>, HelperError> {
        not_wired()
    }
}
