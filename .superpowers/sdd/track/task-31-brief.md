### Task 31: `pikko-browser` integration and the default dock pin

**Files:**
- Create: `desktop/browser/sign.sh`, `.github/workflows/sign-addons.yml`, `desktop/browser/SIGNING.txt` (names of the signing secrets; no values).
- Test: `desktop/docker/firefox-tests/test_install_layout.py`.
- SP1's default `pinned-apps` already lists `firefox_firefox.desktop` and `firefox.desktop`, so no dock change is needed.

**Interfaces:**
- **Consumes:** Task 17's add-ons and policy file; Task 28's `pikko-browser` package.
- **Produces:**
  - `sign.sh`: `web-ext sign --channel=unlisted` for each add-on with `WEB_EXT_API_KEY` and `WEB_EXT_API_SECRET` taken from the environment, writing the signed `.xpi` files that Task 28's package ships. **If the secrets are absent the workflow produces unsigned xpis and prints "UNSIGNED" in the job summary; it never fails the build and never prints a secret.**
  - Workflow `sign-addons.yml`: runs on release tags only, uses GitHub secrets `AMO_JWT_ISSUER` and `AMO_JWT_SECRET` (a **founder chore**, listed under "Decisions applied"; not stored in the repo, and no task blocks on it: without them the xpis are unsigned and Task 32 loads them as temporary add-ons).
  - Snap Firefox note (my call): on converted machines that still have the snap, the policy file and the shield work; page summary shows the plain message from Task 17.
- [ ] **Step 1: Failing test:** `test_install_layout.py`: in the Docker Firefox image with `pikko-browser` installed, assert the native-messaging manifest is valid JSON with `allowed_extensions == ["browser@pikkoos.org"]`, the host path is executable, `policies.json` names both xpi paths and both xpis exist, and **`sign.sh` with no secrets exits 0 and prints UNSIGNED**.
- [ ] **Step 2:** Run it in `pikko-firefox` after installing the built `pikko-browser` deb. Expected: FAIL. **Step 3:** Implement. **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: signing step for the Firefox add-ons and an install-layout test`.

