//! Terminal rules: danger warnings, "# ask" lines, shell integration events, prompt marks,
//! profiles and the fixed spawn table. Pure logic; nothing here runs a command.

pub mod ask;
pub mod blocks;
pub mod danger;
pub mod events;
pub mod fixhint;
pub mod marks;
pub mod profiles;
pub mod spawn;
