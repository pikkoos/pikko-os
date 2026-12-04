### Task 15: Browser native host

The Firefox extension reaches agentd through a native-messaging host. It is a narrow door: two message types, size caps, no tools.

**Files:**
- Create: `core/pikko-browser-host/{Cargo.toml,src/lib.rs,src/main.rs}` (binary `pikko-browser-host`); add the member.
- Test: `core/pikko-browser-host/tests/host.rs`.

**Interfaces:**
- **Consumes:** `pikko_ipc::{Request, Response}` including `Request::SummarisePage` (added by Task 8, which is why this task waits for it); agentd's socket.
- **Produces:**
  - Native-messaging framing: 4-byte native-endian length, then JSON, on stdin and stdout. `pub fn read_frame(r: &mut impl Read, max: usize) -> Result<Vec<u8>, HostError>`; `pub fn write_frame(w: &mut impl Write, v: &serde_json::Value) -> io::Result<()>`.
  - Incoming messages (`deny_unknown_fields`): `{"type":"status"}` and `{"type":"summarise","title":String,"text":String}`. Title ≤ 300 chars; text is truncated at **200 KB** on a character boundary. Anything else gets `{"type":"error","message":"That isn't supported."}`.
  - `summarise` maps to `Request::SummarisePage { title, text }`. The reply is `{"type":"summary","text":…,"where":"device"}`. A `Refused` reply from agentd (for example "Page summaries need the on-device assistant, which arrives in an update.") is passed on as `{"type":"error","message":<that text, at most 300 chars>}`. If agentd is missing: `{"type":"error","message":"Pikko's assistant isn't running."}`. `status` maps to `Request::Status` and reports only `{ "assistant": "on"|"off" }`.
  - The host never forwards any other `Request` and holds no state.
- [ ] **Step 1: Failing tests:** `oversized_frame_refused_before_allocating` (length prefix 4 GB); `unknown_type_and_extra_fields_refused`; `text_truncated_at_char_boundary` (Tamil text cut mid-cluster stays valid UTF-8); `only_summarise_and_status_reach_agentd` (a fake socket records requests); `agentd_missing_gives_plain_message`; `agentd_refusal_text_is_passed_on_as_an_error`; `host_exits_on_eof`.
- [ ] **Step 2:** Run `cargo test --manifest-path core/Cargo.toml -p pikko-browser-host`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Rerun. Expected: PASS (macOS).
- [ ] **Step 5: Commit** `core: native-messaging host for the Firefox add-on, two message types only`.

