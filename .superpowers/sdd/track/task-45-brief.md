### Task 45: Recovery menu and boot entry

**Files:**
- Create: `os/recovery/{Cargo.toml,src/lib.rs,src/menu.rs,src/main.rs}`, `os/recovery/data/{pikko-recovery.target,pikko-recovery.service}`, `os/docker/recovery-tests/t_menu.sh`.

**Interfaces:**
- **Consumes:** Tasks 28 (GRUB entry), 40 (`rollback`), 9 (`undo`), R7.
- **Produces:** boot entry "Pikko recovery" starts `systemd.unit=pikko-recovery.target`, running `pikko-recovery` on tty1: a plain numbered menu, each choice asking for `y` before acting: 1 **Go back to yesterday** (lists snapshots with plain dates; hidden on non-btrfs machines; runs `pikko-snapup rollback <id>` and sets the entry), 2 **Repair packages** (`dpkg --configure -a` then `apt-get -f install`, fixed argv), 3 **Reset Pikko's settings** (moves each chosen user's `~/.config/pikko` aside to `~/.config/pikko.reset-<date>` and resets `org.pikkoos.*` dconf keys; files kept), 4 **Go back to the Ubuntu desktop** (converted machines only; runs Task 9's undo), 5 **Open a terminal** (`login` for a chosen existing user; the console asks the password; no root shell). `pub fn menu(facts: &MachineFacts) -> Vec<Choice>` is pure.
- [ ] **Step 1: Failing tests:** `menu_hides_snapshots_on_ext4_and_ubuntu_undo_on_image`; `reset_settings_moves_not_deletes` (the moved directory has identical sha256 tree; `~` other files untouched); `open_terminal_never_runs_a_root_shell` (argv is `login <user>` only); `every_choice_asks_before_acting`; QEMU `t_menu.sh`: pick "Repair packages" after breaking a package; the machine boots normally afterwards.
- [ ] **Step 2-4:** `cargo test … -p pikko-recovery`; `os/docker/os-run.sh --privileged --both os/docker/recovery-tests/t_menu.sh`. FAIL then PASS.
- [ ] **Step 5: Commit** `os: recovery menu on the boot entry`.

