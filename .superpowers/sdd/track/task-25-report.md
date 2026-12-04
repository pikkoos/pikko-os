# Task 25 report: camera capture pipelines and portal

Base: c715f8b. Branch sp7-track.

## Built
- `desktop/apps/camera-core/Cargo.toml`: feature `capture` (gstreamer, gstreamer-app, gtk4, ashpd 0.14.3, async-channel, async-trait, chrono), all optional so the GTK-free default build is unchanged.
- `src/pipeline.rs`: `CameraSource`, `Capture` (open, preview_paintable via gtk4paintablesink, photo as JPEG `Photo YYYY-MM-DD HH.MM.SS.jpg`, start_video/stop_video as WebM VP8+Opus, events), `CaptureEvent`. Recording is a bin added to a tee; stop or source loss sends EOS so the muxer finishes the file. Files are written via `.part` and renamed (photo), never overwritten (a " (2)" suffix). Dropping a Capture finishes any clip in progress.
- `src/portal.rs`: `CameraError` with the plain-word messages, `CameraPortal` trait, `request_camera`, `request_camera_via`, `map_portal_error`, real portal via ashpd.
- `src/lib.rs`: re-exports behind the feature.

## Left out (P36)
Tests (`capture.rs`, `t_camera.sh`) and all rig runs.

## Concerns
- Not compiled: Linux-only, and adding optional deps needs a Cargo.lock refresh with network, which I did not run. ashpd 0.14 API names (Camera::new, is_present, request_access, open_pipe_wire_remote, PortalError::NotAllowed) are from memory and may need small fixes.
- Camera node id is found through the pipewiredeviceprovider on the portal fd (object.serial first); pipewiresrc gets it as target-object (fallback path). Unverified on hardware.
- Missing mic: `open` succeeds and `mic_problem()` returns `Some(NoMic)`; video records silent. The brief's `no_mic` test would use this.
- `simulate_unplug()` (doc-hidden) added so the unplug case can be exercised.
- Recording bin is added to a live pipeline, so muxer timestamps start at the pipeline running time; players should cope, unchecked.

## Fix round 1
- Ghost pad on the recording bin is now built with `GhostPad::builder_with_target(&sink_pad)?.name("sink").build()`, so it really is called "sink".
- `finish_recording` now takes the pad to unlink and send EOS on from `rec.tee_pad.peer()` (falling back to `bin.static_pad("sink")`), so the video branch gets EOS on stop_video, unplug and Drop, the muxer finalises the WebM, and the `done` probe fires instead of timing out after 5 s.
- Not compiled (Linux-only, gstreamer 0.25 API: `builder_with_target` returns Result, `build()` returns the pad). No tests run, per P36.
