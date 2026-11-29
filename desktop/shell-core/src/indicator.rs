//! The AI indicator: where the assistant is working, as agentd reports it.
//!
//! Honesty rules (Global Constraints):
//! - only agentd's reports set the colour: its event stream ([`AgentSignal`])
//!   and the `Working` lines of the shell's own asks;
//! - neutral ("Thinking…") until agentd names the route;
//! - "Assistant off" while agentd is down or too old, and nothing but a fresh
//!   `Up` leaves it, so a late line from a request that died with agentd
//!   never paints the indicator;
//! - "Using the cloud" is held 3 s after the cloud stops being used.

use std::time::{Duration, Instant};

use pikko_ipc::{Response, StatusInfo, Where};

use crate::agent::AgentSignal;

/// The six states and their exact labels. Defined in the bridge, so the UI
/// switches on the very same set; `kind.view()` is the bridge event's value.
pub use pikko_bridge::{IndicatorKind, IndicatorView};

/// How long "Using the cloud" stays after the cloud stops being used.
pub const CLOUD_HOLD: Duration = Duration::from_secs(3);

/// The indicator's state machine. Feed it every [`AgentSignal`], and the
/// `Working` lines and the end of the shell's own asks; read [`state`] and
/// redraw at [`next_change`] (the end of the cloud hold).
///
/// [`state`]: IndicatorModel::state
/// [`next_change`]: IndicatorModel::next_change
#[derive(Debug, Clone, Default)]
pub struct IndicatorModel {
    /// What agentd last said about itself; `None` while it is down, too old,
    /// or not heard from yet.
    up: Option<Base>,
    /// The route of the shell's own ask in flight: `Some(None)` before agentd
    /// names it.
    working: Option<Option<Where>>,
    /// agentd reported the cloud in use (from any client).
    cloud_active: bool,
    /// When the cloud was last seen to stop being used.
    cloud_ended: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
struct Base {
    device_only: bool,
    cloud_configured: bool,
}

impl IndicatorModel {
    /// Starts at "Assistant off": nothing is shown before agentd reports.
    pub fn new() -> Self {
        IndicatorModel::default()
    }

    pub fn on_signal(&mut self, s: &AgentSignal, now: Instant) {
        match s {
            AgentSignal::Up(info) => self.on_up(info, now),
            AgentSignal::Down | AgentSignal::TooOld => {
                // Everything agentd said before is void: the requests died
                // with it. Hollow, never stuck on coral.
                *self = IndicatorModel::new();
            }
            AgentSignal::Event(r) => {
                let Some(base) = self.up.as_mut() else { return };
                match r {
                    Response::CloudUse { active: true } => self.cloud_active = true,
                    Response::CloudUse { active: false } => self.end_cloud(now),
                    Response::DeviceOnly { on } => base.device_only = *on,
                    // Working lines come only on the shell's own ask
                    // connection (see `on_working`), never as broadcasts.
                    _ => {}
                }
            }
        }
    }

    fn on_up(&mut self, info: &StatusInfo, now: Instant) {
        self.up = Some(Base {
            device_only: info.device_only,
            cloud_configured: info.cloud_configured,
        });
        // A client that (re)connects mid-request shows the cloud from the
        // start; a fresh Status saying the cloud is idle ends it.
        if info.cloud_in_use {
            self.cloud_active = true;
        } else {
            self.end_cloud(now);
        }
    }

    fn end_cloud(&mut self, now: Instant) {
        if self.cloud_active {
            self.cloud_active = false;
            self.cloud_ended = Some(now);
        }
    }

    /// A `Working` line on the shell's own ask: `None` while agentd decides,
    /// then the place of each model request. Ignored while agentd is down.
    pub fn on_working(&mut self, w: Option<Where>, _now: Instant) {
        if self.up.is_some() {
            self.working = Some(w);
        }
    }

    /// The shell's own ask ended (a reply, or `AgentDown`).
    pub fn on_reply(&mut self, now: Instant) {
        if self.up.is_none() {
            return;
        }
        if self.working.take() == Some(Some(Where::Cloud)) {
            self.cloud_ended = Some(self.cloud_ended.map_or(now, |e| e.max(now)));
        }
    }

    pub fn state(&self, now: Instant) -> IndicatorKind {
        let Some(base) = self.up else {
            return IndicatorKind::Off;
        };
        if self.cloud_active
            || self.working == Some(Some(Where::Cloud))
            || self.holding(now).is_some()
        {
            return IndicatorKind::UsingCloud;
        }
        match self.working {
            Some(Some(Where::Device)) => IndicatorKind::WorkingDevice,
            Some(None) => IndicatorKind::Thinking,
            Some(Some(Where::Cloud)) => IndicatorKind::UsingCloud,
            None if !base.device_only && base.cloud_configured => IndicatorKind::DeviceAndCloud,
            None => IndicatorKind::Device,
        }
    }

    /// When [`state`](IndicatorModel::state) changes by itself (the end of the
    /// cloud hold); `None` when it only changes on the next report.
    pub fn next_change(&self, now: Instant) -> Option<Instant> {
        if self.up.is_none() || self.cloud_active || self.working == Some(Some(Where::Cloud)) {
            return None;
        }
        self.holding(now)
    }

    /// The end of the cloud hold, if it is still running at `now`.
    fn holding(&self, now: Instant) -> Option<Instant> {
        self.cloud_ended
            .map(|e| e + CLOUD_HOLD)
            .filter(|end| now < *end)
    }
}
