//! The installer's planner: what the disk looks like, what we would do to it,
//! and the plain-words reasons we refuse. Pure functions, no disk access.

pub mod plan;
pub mod refusal;

pub use plan::{
    BOOT_MB, DiskFacts, DiskOp, ESP_MB, Encrypted, FreeExtent, Layout, MIN_LINUX_MB, Mode,
    PartFacts, PartKind, PartitionPlan, Role, SUBVOLS, Table, plan,
};
pub use refusal::Refusal;
