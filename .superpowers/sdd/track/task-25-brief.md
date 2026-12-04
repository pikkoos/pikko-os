### Task 25: Camera capture pipelines and portal access

**Files:**
- Create: `desktop/apps/camera-core/src/{pipeline.rs,portal.rs}`, feature `capture` in `camera-core/Cargo.toml` (in the crate Task 24 creates, which is why this task waits for Task 24).
- **`rig.Dockerfile` is not touched here;** Task 0 added `gstreamer1.0-gtk4`, `gstreamer1.0-plugins-good` and `v4l-utils`.
- Test: `desktop/apps/camera-core/tests/capture.rs`, `desktop/docker/session-tests/t_camera.sh`.

**Interfaces:**
- **Consumes:** `gstreamer` 0.25.x, `ashpd` 0.14.3.
- **Produces:**
  - `pub enum CameraSource { Portal { fd: OwnedFd, node: u32 }, Test /*videotestsrc, tests only*/ }`.
  - `pub struct Capture`; `Capture::open(src: CameraSource, mic: bool) -> Result<Capture, CameraError>`; `fn preview_paintable(&self) -> gdk::Paintable` (`gtk4paintablesink`; the preview is a **native widget**, never in the web view); `fn photo(&self, dir: &Path) -> Result<PathBuf>` (JPEG `Photo YYYY-MM-DD HH.MM.SS.jpg`); `fn start_video(&self, dir: &Path) -> Result<()>`, `fn stop_video(&self) -> Result<PathBuf>`; `fn events(&self) -> async_channel::Receiver<CaptureEvent>` with `pub enum CaptureEvent { Recording(u32 /*seconds*/), Lost, MicLevel(f32) }`.
  - **Video is WebM (VP8 + Opus)** from `gstreamer1.0-plugins-good` only (my call: no codec from universe or patent-encumbered; MP4 is a later export). On loss of the source, the muxer is sent EOS so the file stays playable.
  - `pub async fn request_camera() -> Result<Portal, CameraError>` (ashpd's Camera portal: `request_access`, then `open_pipe_wire_remote`) behind `trait CameraPortal`; `pub enum CameraError { NoCamera, Denied, Busy, NoMic, Other(String) }`, each with plain words ("There's no camera on this computer.", "Another app is using the camera.", "No microphone was found, so this will be silent.").
- [ ] **Step 1: Failing tests:**
  - `capture.rs` (rig, `Test` source): `photo_is_a_valid_jpeg_with_timestamp_name`; `video_records_webm_that_discoverer_accepts` (`gst-discoverer-1.0` reports VP8 and, with mic, Opus); `unplug_mid_recording_keeps_the_clip` (the test source is stopped abruptly after 2 s: the file plays for about 2 s, a `Lost` event fires, no panic); `no_mic_records_silent_video_and_says_so`; `portal_denied_maps_to_denied` and `no_camera_maps_to_no_camera` (fake `CameraPortal`); `busy_maps_to_busy`.
  - `t_camera.sh`: with `gst-launch-1.0 videotestsrc ! pipewiresink` not available in the rig, assert only that the test pipeline builds and the PipeWire elements exist (`gst-inspect-1.0 pipewiresrc`, `gtk4paintablesink`).
- [ ] **Step 2:** Run `desktop/docker/rig-run.sh cargo test -p pikko-camera-core --features capture` and `desktop/docker/rig-run.sh desktop/docker/session-tests/run.sh t_camera`. Expected: FAIL. **Step 3:** Implement. **Step 4:** Rerun. Expected: PASS.
- [ ] **Step 5: Commit** `desktop: camera capture pipelines (JPEG, WebM) and the camera portal`.

---

# Part B: into the shell and the app host

## Group 5 · Shared groundwork

