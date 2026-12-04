# Task 18 report: image CI, signing, release attachment

Base: a765575. Nothing was run (P36 no tests, no GitHub, no Docker); files were read back and syntax-checked (`sh -n`, `bash -n`, YAML parse) only.

## Built
- `.github/workflows/image.yml`: on pull requests touching `os/image/**` (and the image tests, qemu.sh, pikko-os-image), runs `os/docker/os-run.sh --privileged --both os/docker/image-tests/t_boot.sh`. Uploads and signs nothing.
- `os/docker/image-tests/t_boot.sh`: build phase builds the `--stub-pikko` floor ISO (or takes an ISO argument or the one run.sh left); run phase boots it in QEMU UEFI with Secure Boot (ISO as snapshot USB stick) and waits for `PIKKO LIVE READY` on serial.
- `os/image/sign.sh`: `sign.sh ISO_DIR` signs `SHA256SUMS` with minisign from env `PIKKO_IMAGE_SIGNING_KEY` (private temp file, mode 600, removed on exit, never printed); `sign.sh --verify PUBKEY DIR` checks signature and checksums.
- `os/image/sign-test.sh`: throwaway key pairs; flipped ISO byte, wrong key, missing secret, rewritten SHA256SUMS all fail. (Written, not run.)
- `os/image/boot-screenshot.sh`: boots the ISO's default entry with Secure Boot and saves screenshots (`greeter.png` = last).
- `.github/workflows/release.yml`: job `publish-image` (`needs: [version, build, publish]`, full releases only, `vars.PIKKO_IMAGE_PUBLISH == 'true'`; `publish` does not need it). Downloads this run's `deb-amd64` artifact, builds with `--local-debs` and trim 1..4 (first that is under 2,000,000,000 bytes; fails after 4), boots to a screenshot artifact, signs, verifies against `os/keys/pikko-image.pub`, `gh release upload` of ISO, SHA256SUMS, SHA256SUMS.minisig. `sign-test.sh` also added to the `test-linux` release-script step (installs minisign).
- `core/packaging/release/workflow-test.sh`: section 8 (needs, no reverse need, deb-amd64, --local-debs, no Pages fetch, gate, attachments, image.yml shape).
- `os/keys/PIKKO-IMAGE-KEY-PLACEHOLDER.md`: founder's key chores. No key or fake `.pub` created.

## Left out
- Tests RED/GREEN runs, rig run of t_boot, any CI run (P36, GitHub off limits).
- `os/keys/pikko-image.pub`: founder's chore; the release job fails with a clear error if it is missing while the variable is true.

## Concerns
- `--version` gets the version (X.Y.Z), not the tag: build-iso.sh rejects versions starting with `v`.
- Trim starts at step 1 (squashfs tuning, removes nothing), not 0.
- t_boot drives GRUB with key presses (hold the menu with `up` for 90 s, then Down x3, Enter, Enter to the serial-console entry): timing is untested under TCG Secure Boot and may need `T_BOOT_GRUB_WAIT` tuned.
- boot-screenshot only captures screenshots; it does not assert the greeter, which depends on Task 19 Part B.
- Hosted runners lack KVM, so the TCG boots are slow; job timeouts are 120 and 240 minutes.
- The throwaway-key test assumes `minisign -G -W` and an unencrypted secret key; the real key must be generated the same way (documented in the placeholder).
