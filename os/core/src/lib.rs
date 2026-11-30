//! Shared pieces of the Pikko OS tools: the crash-safe conversion journal and
//! the fixed-argv `Runner` / `Target` plumbing.

pub mod journal;
pub mod power;
pub mod preflight;
pub mod tools;

pub use journal::{
    Entry, FsOps, JOURNAL_PATH, Journal, JournalState, Profile, RealFs, SnapshotRef, Step,
    StepStatus,
};
pub use power::{PowerFacts, on_power, power_facts_from, power_ok};
pub use preflight::{
    NEED_FREE_MB, OTHER_DESKTOPS, OTHER_DISPLAY_MANAGERS, Refusal, SystemFacts, facts_from_root,
    preflight,
};
pub use tools::{Recorder, Runner, SystemRunner, Target, TargetError};
