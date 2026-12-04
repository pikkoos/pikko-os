# Task 26 report (accessibility and package audit, by reading)

Base: 07a6b15

## Built
- desktop/ui/src/apps/_shell/app.css (shared by all five app UIs): a reduced-motion rule (no animation, transition or smooth scroll) and a forced-colors rule (focus ring, selected, current and pressed keep a system-colour edge).
- desktop/docker/apps-package-test.sh: PIKKO_TEST_APPS_DIR added to the hook pattern; pikko-mimeapps.list parse check; every /usr/share/pikko/terminal file owned by the package; no snapd/snap/flatpak or URL in Pre-Depends/Depends/Recommends/Suggests; every non-pikko dependency must come from Ubuntu's archive.

## A11y read-through (no gaps needing code)
Every button, input, select and textarea in calculator, files, notes, viewer has an accessible name (aria-label, label or visible text); Files rows are role=option in a labelled listbox; notes checklist boxes sit in labels; global :focus-visible ring in lib/base.css. The Terminal is Rust (VTE) and was not audited. The innerHTML ban already covers src/apps/* via eslint.config.js and lint-check fixtures.

## Left out (P36 / founder run)
t_a11y.sh, t_apps_memory.sh, Playwright axe runs, rig/ui runs, memory measurement: no tests, no rig. Package test additions are unrun (bash -n and shellcheck only; the archive-origin check assumes archive.ubuntu.com style sources and may need adjusting on first Docker run).

## Concerns
- Package test additions unverified in Docker.
- Tab order and AT-SPI exposure were not checked live.
