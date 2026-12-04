# Task 28 report: packaging, CI, per-app memory helper

Base: 840ecb0. No tests, Docker or cargo run (P36); diff read by hand, shell scripts `bash -n` checked, ci.yml parsed as YAML.

## Built
- `core/agentd/Cargo.toml`: package `pikko` ships `/usr/libexec/pikko/{pikko-export,pikko-appsrc-helper}`, depends on `libflatpak0`, recommends `packagekit` and `appstream`.
- `desktop/app-host/Cargo.toml` (`pikko-apps`): the extra dependencies from the brief verbatim (`pikko (>= 0.1.0)` as the matching version), `pikko-scan` to `/usr/libexec/pikko/`, `places.bin` and `NOTICE`, the two icons; description updated. The 12 existing `.desktop` files and `pikko-mime.xml` were already assets.
- `desktop/browser/debian/{control,changelog,copyright,README}` and `desktop/browser/build-deb.sh`: builds `pikko-browser` with dpkg-deb (xpis zipped from the extension and theme folders, policies.json as a conffile, native-messaging manifest, host binary). `Recommends: firefox`, no Depends on it, no maintainer scripts.
- `desktop/browser/policies.json`: install_url file names changed to `pikko-browser.xpi` and `pikko-theme.xpi` to match the brief's shipped names (Firefox reads the add-on id from the manifest, not the file name).
- `desktop/docker/session-tests/lib_appmem.sh`: `appmem_open`, `appmem_gate`.
- Dockerfiles (`apps-package`, `package`, `core/docker/package`): build the new core binaries and `pikko-camera-core` (for `pikko-scan`), add `libflatpak-dev`; apps-package also builds `pikko-browser-host` and runs `build-deb.sh`.
- `.github/workflows/ci.yml`: new jobs `core-office`, `core-appsrc`, `desktop-firefox`; `libflatpak-dev` added to the `test` job (the workspace now links libflatpak); `desktop-apps-package` comment now covers pikko-browser.
- `desktop/docker/apps-package-test.sh`: only the old "no flatpak dependency" assertion relaxed (snapd still forbidden), since it would contradict the brief. No new test steps (P36).

## Left out
- Step 1-4 test extensions to `package-test.sh` (P36).
- `org.pikkoos.Music1.service`: Task 41 has not created it; add the asset when it lands.
- `pikko-pdf-print`: only if Task 7 took the WebKit fallback; no such binary exists on this branch.
- `org.pikkoos.Camera.desktop` is not packaged: its `pikko-camera` binary does not exist yet, so the entry would be broken. Add the asset and binary with the camera app task.
- The brief's `desktop-package` job: pikko-apps and pikko-browser are built by the existing `desktop-apps-package` job (it already builds pikko-apps for both architectures), not `desktop-package`.

## Concerns
- `desktop/docker/firefox.Dockerfile` (Task 17) is not on this branch; `desktop-firefox` will fail until it exists.
- `libheif-plugin-aomdec` and `pikko (>= 0.1.0)` are unverified against the 26.04 archive; the first CI run will show.
- `build-deb.sh` and cargo-deb asset paths (`../apps/photos-core/data/...`) were not exercised.
- `core-office` runs the runner-built pikko-export inside the 26.04 image (runner glibc is older, so it should run).
