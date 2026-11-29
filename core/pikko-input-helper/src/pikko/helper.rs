use std::time::Instant;

use async_trait::async_trait;
use pikko_agent::computer::{
    BarState, Capture, ComputerAction, Element, HelperError, HelperEvent, InputHelper, Point, Rect,
};

use super::breakflag::BreakFlag;
use super::config::PikkoConfig;

const NOT_WIRED: &str = "Not wired yet.";

fn not_wired<T>() -> Result<T, HelperError> {
    Err(HelperError::Failed(NOT_WIRED.into()))
}

pub struct PikkoHelper {
    config: PikkoConfig,
    #[allow(dead_code)] // tripped by the pause latch (Task 22), read by Tasks 29 and 30
    break_flag: BreakFlag,
    /// A JSON `GuardState` standing in for the shell, re-read on every call.
    #[cfg(feature = "test-hooks")]
    #[allow(dead_code)] // read from Task 22
    fake_guard: Option<std::path::PathBuf>,
    /// Wait between choosing the output and requesting the copy.
    #[cfg(feature = "test-hooks")]
    #[allow(dead_code)] // read from Task 18
    delay_before_copy: Option<std::time::Duration>,
}

impl PikkoHelper {
    pub fn new(config: PikkoConfig) -> Self {
        Self {
            config,
            break_flag: BreakFlag::new(),
            #[cfg(feature = "test-hooks")]
            fake_guard: None,
            #[cfg(feature = "test-hooks")]
            delay_before_copy: std::env::var("PIKKO_HELPER_DELAY_BEFORE_COPY_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .map(std::time::Duration::from_millis),
        }
    }

    #[cfg(feature = "test-hooks")]
    pub fn with_fake_guard(mut self, file: std::path::PathBuf) -> Self {
        self.fake_guard = Some(file);
        self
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
        not_wired()
    }
    async fn capture(&self, _window: Option<&str>) -> Result<Capture, HelperError> {
        not_wired()
    }
    async fn elements(&self) -> Result<Vec<Element>, HelperError> {
        not_wired()
    }
    async fn element_at(&self, _p: Point) -> Result<Option<Element>, HelperError> {
        not_wired()
    }
    async fn focused(&self) -> Result<Option<Element>, HelperError> {
        not_wired()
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
