# Task 29 report

Built: shell-owned spaces (Spaces, SpaceAction, SpaceBackend, group_by_app, validate_groups), the timeline, and the window-sorting client with a WlCommand backend.

Files: desktop/syscore/src/{spaces.rs,timeline.rs,lib.rs}, desktop/syscore/Cargo.toml (adds pikko-ipc, uuid), desktop/shell/src/services/{overview.rs,mod.rs}, desktop/shell/Cargo.toml (adds pikko-syscore), desktop/Cargo.lock.

Left out (ruling P36): all tests, t_spaces.sh rig script, test runs. `cargo check -p pikko-syscore` passes; pikko-shell is Linux-only and was not compiled.

Concerns:
- Brief says timeline is "today only" yet "older days labelled with the date". I show today's items only (older dropped); label_for can print a date if older days are wanted later.
- validate_groups (extra, in syscore): any id not sent or named twice makes the reply garbage and gives the by-app fallback with the note; windows the model leaves out go to an "Other" group.
- WlCommand ids are u32, window ids u64; ids over u32 are skipped in WlBackend.
- Only title/app cleaned to 80/40 chars are sent to agentd, and only when sorting is on and local_model is listed.
- overview.rs is not yet wired to the host or UI.
