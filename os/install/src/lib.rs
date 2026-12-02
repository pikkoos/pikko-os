//! The installer: what the disk looks like, what we would do to it, the
//! plain-words reasons we refuse, and the stage engine that does it with a
//! journal on the ESP so a stopped install can carry on.

pub mod checks;
pub mod journal;
pub mod plan;
pub mod progress;
pub mod refusal;
pub mod secrets;
pub mod stages;

pub use checks::{CheckContext, CheckReport, ReadOnly, checks, is_read_only, probe_disks};
pub use journal::{
    Answers, ESP_JOURNAL, InstallJournal, JOURNAL_VERSION, LAYOUT_VERSION, OriginalFacts,
    plan_hash, resume_detect,
};
pub use plan::{
    BOOT_MB, DiskFacts, DiskOp, ESP_MB, Encrypted, FreeExtent, Layout, MIN_LINUX_MB, Mode,
    PartFacts, PartKind, PartitionPlan, Role, SUBVOLS, Table, plan,
};
pub use progress::Progress;
pub use refusal::Refusal;
pub use secrets::{SecretKind, Secrets};
pub use stages::{Ctx, Engine, PauseReason, Resume, Stage, StageError, StageId, resume_verdict};
