### Task 23: agentd `music.play_mix`

**Files:**
- Create: `core/pikko-agent/src/tools/music.rs`. Modify: `tools/mod.rs`, `tier.rs` (`music.play_mix` is `JustDoesIt`), `core/pikko-agent/src/router.rs` (direct-route phrases below).
- Test: `core/pikko-agent/tests/music.rs`.

**Interfaces:**
- **Consumes:** Task 8 (`Tool`, `ToolContext`; **`music.play_mix` is deliberately not in `INVOCABLE`**: only the ask router reaches it, and the Music app never calls it); Task 22's committed interface file `desktop/apps/music-core/data/org.pikkoos.Music1.xml` (read by a test, so the two workspaces cannot drift); Task 21's seven `Mix` names.
- **Produces:**
  - Tool `music.play_mix { mix: "recently_added"|"on_repeat"|"focus"|"evening"|"workout"|"tamil"|"hindi" }`. It calls `org.pikkoos.Music1.PlayMix(s)` on the session bus (D-Bus activation file `org.pikkoos.Music1.service` starts the Music app; fixed name, no free text reaches D-Bus). Reply: "Playing your {name} mix." with `place: Some(Device)`.
  - **Direct route, so it works with no model** (v1 has no on-device model): `router.rs` maps phrases like "play my focus mix", "play focus music" and "play the workout mix" (the seven names, with or without "my", "the", "mix", "music") straight to the tool, like "brightness up" today. For looser asks ("play something calm"), whichever model answers (the cloud one, with its usual consent) must map to a `mix` value or the tool refuses; it sees only the user's words, so **no track names or tags ever reach any model**.
- [ ] **Step 1: Failing tests (fake bus client):** `only_enum_values_reach_dbus` (`mix: "focus; rm"` refused at plan); `calls_play_mix_with_the_name`; `music_not_installed_says_so_in_plain_words`; `tool_args_schema_has_no_free_text_field`; `dbus_names_and_method_match_the_interface_file` (reads Task 22's XML); `play_my_focus_mix_routes_direct_without_a_model`; `music_play_mix_is_not_invocable_by_apps`.
- [ ] **Step 2:** Run `cargo test --manifest-path core/Cargo.toml -p pikko-agent --test music`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Rerun workspace tests and clippy. Expected: PASS (macOS).
- [ ] **Step 5: Commit** `agentd: play a mix by asking, with no track data going to any model`.

