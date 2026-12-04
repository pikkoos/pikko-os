# Task 7 report

Built: HiddenTracker (shell-core/src/hidden.rs) with HIDE_AFTER 120 s; shell host module (shell/src/host/hidden.rs) calling GAction hidden via org.gtk.Actions.Activate on the four fixed app names only, no bus activation, one timer; PIKKO_HIDE_AFTER_S test hook (test-hooks builds only, added to package-test hook scan); pinned-apps default and DEFAULT_PINNED; TERMINALS tries org.pikkoos.Terminal.desktop first (open-terminal); OpenHome unchanged, pikko-mimeapps.list points inode/directory at Files; labwc windowRule for server-side 40 px bar on org.pikkoos.*; [package.metadata.deb] pikko-apps (pikko-app, pikko-terminal, desktops, mimeapps, terminal data; no maintainer scripts); apps-package Dockerfile/test; changelog-apps; CI jobs (logic crates, app-tests, desktop-apps-package amd64/arm64); rig t_wiring.sh.

Left out (P36): not run: hidden.rs tests, t_wiring, package build, shellcheck. Only cargo check -p pikko-shell-core --tests passed on macOS; shell/app-host are Linux-only and unchecked.

Concerns: windowRule serverDecoration is unverified in the rig; the brief's services/apps.rs and wl/toplevel.rs edits were done in host/mod.rs instead; Viewer and Files apps may not ship yet (assets list their desktop files, so the cargo-deb build fails if any is missing).
