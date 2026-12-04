# Task 15 report: the release publishes the whole package set

Base: 43d41c9. Founder ruling P36 (no tests, no Docker, no GitHub) applied.

## Built
- `os/docker/release-package.Dockerfile`: build stage (pinned ubuntu:26.04, native arch) and clean test stage; build args PIKKO_VERSION and PIKKO_APT_KEYRING_FILE.
- `os/docker/release-build.sh VERSION OUTDIR`: builds the eleven debs, `--deb-version` = tag for pikko, pikko-desktop, pikko-apps, pikko-greeter; branding, convert, system, live, os, os-image via the existing builders at the same version. Fails closed when a package's source is missing.
- `os/docker/release-package-test.sh`: exactly 11 debs; Architecture (all for pikko-os, pikko-branding, pikko-os-image, build arch for the rest); one version; no /home path (debs and `dpkg -L`); rollback `apt-get -s install pkg=<prev>` from /prev-debs when present; the first ten install together and /etc/os-release is unchanged; pikko-os-image gives ID=pikko.
- `.github/workflows/release.yml` build job: keyring check, previous-release fetch, new Dockerfile, arch-all debs uploaded by amd64 leg only. Release notes gain one sentence on pikko-os. Pool step already copies every deb; only a comment added.
- `core/packaging/release/KEYRING-PLACEHOLDER.md`: founder commits the public apt keyring; full releases fail until then (pre-releases ship the source disabled). No key created.

## Left out
- Steps 1, 2, 4 (failing test run, Docker, workflow-test as a gate): P36. (I did run the existing `workflow-test.sh` once by mistake of reading the brief; it printed WORKFLOW TEST OK. Nothing else was run.)
- Nothing was run on GitHub or Docker.

## Concerns
- pikko-labwc, pikko-greeter and pikko-branding sources are not on sp6-track (SP2/SP3 branches). release-build.sh calls their builders at the paths found on those branches (`os/pikko-labwc/build.sh`, `os/branding/build-package.sh`, `desktop/greeter` + `pikko-lock` in the desktop workspace); the build fails until they merge. Paths must be rechecked after the merge.
- SP3's greeter Cargo.toml hard-pins `pikko-desktop (= 0.1.0-1)`; with `--deb-version` from the tag that dependency becomes unsatisfiable and the install test will fail. SP3 must change it to the tag version (a cargo-deb `$auto`-style or build-time substitution).
- pikko-desktop depends on `pikko (>= 0.3.0)`; fine for current tags.
- Rollback check only covers packages present in the previous release; the first release with this set skips it.
- Untested: the Dockerfile and scripts were only syntax-checked (bash -n, shellcheck).

## Fix round 1
- R6 for pikko-labwc: release-build.sh now repacks the builder's deb with `dpkg-deb -R`, sets Version to the tag in DEBIAN/control, and rebuilds with `dpkg-deb --root-owner-group --build` into OUT as `pikko-labwc_<VERSION>_<arch>.deb` (fails if the version is not set or more than one deb is found). The two labwc exemptions in release-package-test.sh (same-version and installed-version checks) are removed, so the rollback loop now includes labwc when the previous release has it at the same version. No founder ruling was needed.
- Only `bash -n` run on both scripts (P36).
