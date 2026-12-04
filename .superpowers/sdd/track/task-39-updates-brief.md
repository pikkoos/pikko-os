### Task 39: Updates & recovery page (UI against a port)

Runs in the UI image and the rig.

**Files:** Create `desktop/apps/settings/src/backend/updates.rs`, `desktop/ui/src/apps/settings/pages/Updates.tsx`; Modify `app-bridge`, `pages.ts`; Test `desktop/apps/settings/tests/updates.rs`, `desktop/ui/tests/settings-updates.spec.ts`, `desktop/docker/settings-tests/t_updates_page.sh`.

**Interfaces:**
- **Produces:**
  - `trait UpdatesPort { fn state(&self) -> UpdatesState; fn set_mode(&self, m: UpdateMode) -> Result<(), String>; fn set_window(&self, from: NaiveTime, to: NaiveTime) -> Result<(), String>; fn history(&self) -> Vec<UpdateRecord>; fn rollback(&self, id: &str) -> Result<(), String>; }` (SP6 implements it); `enum UpdateMode { Automatic, TellMe, Manual }`. `UnavailablePort` (SP4's real impl): `state()` = `Unavailable { words: "Pikko's updater arrives with Pikko OS 1.0. Until then Ubuntu updates this computer." }`.
  - The page follows the Updates board when the port reports `Available`: mode choice, overnight window (default 1–5 AM, steppers), update list with sizes and "What's new", history with **Go back to before this update** (confirm in-page: "Your files and apps stay as they are. Only the system goes back. You will restart once."), "Why updates are safe here" steps, major upgrade card. **Go back to the Ubuntu desktop** is hidden (SP6). The page says which kind of safety this machine has (snapshot or package history) from the port.
- [ ] **Step 1: Failing tests:** Playwright with a mock port: `unavailable_shows_the_plain_sentence_only`; `rollback_asks_first_and_sends_one_request`; `window_steppers_keep_start_before_end_by_at_least_1_hour`; golden `settings-updates` (available) and `settings-updates-unavailable`; axe clean. `updates.rs`: `unavailable_port_refuses_writes_in_plain_words`. `t_updates_page.sh`: the real page under `UnavailablePort` shows exactly the sentence.
- [ ] **Step 2:** Run the three. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: Settings Updates & recovery page against an updater port`.

