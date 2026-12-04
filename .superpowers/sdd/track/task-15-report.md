# Task 15 report: browser native host (pikko-browser-host)

Base b06b117.

## Built
New crate core/pikko-browser-host (lib + binary `pikko-browser-host`), added to the core workspace.
- read_frame (4-byte native-endian length, checked against max before any allocation; clean EOF between frames ends the host), write_frame.
- Incoming enum with deny_unknown_fields: `status` and `summarise{title,text}`. Anything else (unknown type, extra fields, bad JSON) gets `{"type":"error","message":"That isn't supported."}`.
- Title cut to 300 chars; text cut at 200 KB on a char boundary.
- summarise -> Request::SummarisePage; Done -> `{"type":"summary","text","where"}`; Refused (and Error) -> error with message capped at 300 chars; agentd unreachable -> "Pikko's assistant isn't running."
- status -> Request::Status, reports only `{"assistant":"on"|"off"}` (type "status").
- Agent trait (socket impl with 120 s read timeout, 4 MB reply cap) so a fake can stand in. No other Request is ever constructed; no state.
- Socket: PIKKO_SOCKET, else pikko_agent::paths::default_socket.

## Left out
Tests, RED/GREEN steps and the test run (founder ruling P36). Only `cargo check -p pikko-browser-host` was run: passes.

## Concerns
- `where` is "device" unless agentd says cloud, in which case "cloud" is reported (brief says "device"; honest reporting chosen). Task 16 must keep page text on device unless the user asks (P35).
- agentd currently answers SummarisePage with Error "I can't summarise pages yet."; the host passes that text on as an error. Task 16 replaces it.
- Over-long title is truncated rather than refused. An oversized frame (>1 MB) gets one error reply and the host exits, since the stream is out of step.
- Native-messaging manifest and packaging are not part of this brief.
