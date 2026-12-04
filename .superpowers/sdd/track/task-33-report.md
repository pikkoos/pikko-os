# Task 33 report: screen-share picker and the sharing dot

Base e190858. Built (no tests, per P36; shell crate not compiled on macOS, shell-core checked with cargo check).

Files:
- desktop/shell-core/src/sharing.rs (new): xdpw dmenu parse (`Monitor: <name>` lines only), card words, 60 s timeout, `is_shared`, shared `probe`, dot reason `Shared`.
- desktop/shell-core/src/cc.rs: `share_probe` now calls `sharing::probe`, so SP2's guard and the dot use one implementation. Change in behaviour: nodes whose name or binary starts with `pikko` are never counted.
- desktop/shell/src/bin/pikko-share-picker.rs (new): native GTK4 + layer-shell card, one button per monitor and Cancel; prints the chosen line, exit 1 with empty stdout on no choice (Cancel, Esc, close, 60 s, no monitors). No WebKit.
- desktop/session/data/xdpw/Pikko (new) and desktop/shell/Cargo.toml: config and packaging assets (picker to /usr/libexec/pikko, config to /etc/xdg/xdg-desktop-portal-wlr/Pikko).
- Menu bar dot: surfaces/menubar.rs `set_shared`, host/sharedot.rs (5 s `pw-dump` poll), services/computer_control.rs `screen_shared_now`, main.rs starts it.

Left out: all tests (sharing.rs tests, t_picker.sh) and Step 1's rig read of `man xdg-desktop-portal-wlr`/0.8.1 behaviour (P36). The stdin/stdout format (`Monitor: <name>` in, the chosen line out) is from my knowledge of xdpw 0.8.x and is unverified; check in the VM run (Task 34). No SP1 portal config change was needed.

Concerns: the shell and picker crates need Linux GTK to compile and were only read, not built. The 5 s pw-dump poll runs for the whole session (small constant cost; could be limited to when a portal session exists).
