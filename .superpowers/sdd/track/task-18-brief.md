### Task 18: agentd: spending cap and the "make the text bigger" tool

Closes the agentd gaps behind 9.1.4 (ruling R8). The on-device model is later and in no plan (founder, 30 Nov), so no model request is added. **Runs in:** macOS and Docker rig (`cargo test --manifest-path core/Cargo.toml --workspace`). **Needs:** SP1 Task 5 merged first (locked mode and `SetCloudKey`; both edit the same agentd files).

**Files:**
- Modify: `core/pikko-ipc/src/lib.rs`, `core/pikko-agent/src/{model.rs,service.rs,router.rs,tier.rs}`, `core/pikko-agent/src/tools/{mod.rs,display.rs}`, `core/agentd/src/{main.rs,fake.rs}`.
- Test: `core/pikko-ipc/tests/compat.rs`, `core/pikko-agent/tests/{cap.rs,tools_display.rs,router.rs,lock.rs}`.

**Interfaces:**
- **Consumes:** SP1 Task 2's `Request`, `Response`, `StatusInfo`; SP1 Task 5's locked mode (deny by default) and `SetCloudKey`.
- **Produces** (all additive; `PROTOCOL_VERSION` stays 2; an older agentd answers `Error`, which the UI shows as "Pikko's assistant needs an update."):
  - `Request::SetCloudCap { usd_per_month: u32 }` (1 to 1000, else `Refused { "That limit isn't allowed." }`); `StatusInfo` gains `cap_usd_per_month: Option<f64>`.
  - `SpendTracker::set_cap(&self, usd: f64)` (the cap becomes runtime-settable); the cap persists in `<data>/cap_usd` and overrides the `PIKKO_MONTHLY_CAP_USD` default (5) at start.
  - Locked mode: SP1 Task 5 already refuses every request outside its short allow-list, so `SetCloudCap` gets "I can do that after you unlock." with no new rule; this task only pins it with a test.
  - Tool `display.adjust_text_scale` (JustDoesIt, undoable, no cloud): steps `org.gnome.desktop.interface text-scaling-factor` by 0.1 within 1.0 to 2.0 through fixed argv `gsettings set …`; router pattern (case-insensitive) `^(?:please\s+)?make\s+the\s+text\s+(bigger|larger|smaller)$`; replies "Text is bigger." / "Text is smaller." (or "Text is already as big as it goes.").
- [ ] **Step 1: Failing tests:**
  - `compat.rs`: `old_client_lines_still_parse_with_new_variants_present`; `new_requests_round_trip`; `v030_status_decodes_without_cap_field`.
  - `cap.rs`: `set_cap_persists_and_applies_to_the_next_reserve`; `cap_out_of_range_refused`; `cap_file_overrides_env_default`.
  - `lock.rs`: `locked_refuses_set_cloud_cap`.
  - `tools_display.rs` and `router.rs`: `text_scale_steps_clamps_and_undoes`; `router_text_bigger_and_smaller`; `router_does_not_match_make_the_text_in_the_slides_bigger`.
- [ ] **Step 2:** Run `cargo test --manifest-path core/Cargo.toml --workspace`. Expected: FAIL.
- [ ] **Step 3:** Implement. `cargo clippy … -D warnings`.
- [ ] **Step 4:** Rerun in the rig too (`rig-run.sh cargo test --manifest-path core/Cargo.toml --workspace`) and the existing agentd idle-memory gate. Expected: PASS, and idle memory still under 60 MB.
- [ ] **Step 5: Commit** `agentd: a settable spending cap and a text-size tool for first-run`.

