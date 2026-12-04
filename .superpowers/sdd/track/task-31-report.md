# Task 31 report: add-on signing step

Base: bef52ac. Branch: sp7-track.

## Built
- desktop/browser/sign.sh: packs both add-ons into OUT_DIR (default out/xpi); with WEB_EXT_API_KEY and WEB_EXT_API_SECRET it runs `web-ext sign --channel=unlisted` per add-on. No secrets or a failed signing: unsigned xpi plus an UNSIGNED line; always exits 0; the web-ext log is never printed.
- .github/workflows/sign-addons.yml: runs on v* tags, maps AMO_JWT_ISSUER / AMO_JWT_SECRET to the web-ext variables, writes UNSIGNED to the job summary when applicable, uploads the xpis.
- desktop/browser/SIGNING.txt: secret names only.
- desktop/browser/build-deb.sh: optional PIKKO_XPI_DIR ships sign.sh's xpis instead of zipping unsigned ones.

## Left out
- test_install_layout.py, Docker run, RED/GREEN steps: founder ruling P36. sign.sh was not run.
- No dock change (SP1 pins already cover Firefox), per the brief.

## Concerns
- The workflow only uploads an artifact; the release/package job must download it and set PIKKO_XPI_DIR (Task 28's CI wiring, not run here).
- Unlisted signing needs a new add-on version per release; a reused version fails and falls back to UNSIGNED.
- Snap Firefox note from the brief: policies/shield work, page summary shows Task 17's plain message.
