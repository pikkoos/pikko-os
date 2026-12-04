# Task 43 report: Camera module and UI

Base: c20b8f1

## Built
- `desktop/apps/camera` (crate `pikko-camera`, binary `pikko-camera`): a native window with a `gtk::Picture` preview above and a 220 px web view of controls below. Exports the `hidden(b)` action: hiding destroys the web view, finishes and keeps any clip being recorded, and lets the camera and microphone go. The page opens the camera (`camera_start`) when it loads, so showing again reopens it. `meter.rs` is the call-check microphone level (listen only, nothing stored).
- Calls: `CameraStart/Stop/Mode/Shutter/ScanAdd/ScanFinish/ScanDiscard`. Photos go to ~/Pictures/Camera, video (WebM) to ~/Videos, scans to ~/Documents as `Scan YYYY-MM-DD HH.MM.pdf` (a number is added if the name is taken). Scan pages are kept in memory, written to a private 0700 runtime folder only while `pikko-scan` runs (removed after), and kept if the scan fails. Lost camera during video: clip kept, card names the file. Plain error cards from `CameraError`.
- Events: `camera_state {kind, text}`, `mic_level {v}`.
- `app-bridge/src/call.rs`: the seven Camera calls, `CamMode`, `ScanEnhance` (bridge cannot depend on camera-core). `camera-core` `Capture::snapshot()` added and `start_video` now returns the clip path.
- UI `desktop/ui/src/apps/camera/{index,Controls,Scan,CallCheck}.tsx`, `types.ts`, `camera.css`; `build.mjs` title; workspace member added.
- Call mode has no link or open button.

## Left out (and why)
- All tests, goldens, rig scripts (founder ruling P36). `camera.spec.ts` and `t_camera_app.sh` not written.
- The rig's test-hooks D-Bus `State` interface: only the `PIKKO_CAMERA_TEST_SOURCE=1` and `PIKKO_SCAN_BIN` env hooks (feature `test-hooks`) exist.
- Task 28 install and `HiddenTracker` wiring, `lib_appmem.sh` (already references `pikko-camera`).

## Concerns
- Not compiled: Linux-only crate (GStreamer/GTK/WebKit); only `cargo check -p pikko-app-bridge` and `tsc --noEmit` ran, both clean. Expect small API fixes on first Linux build (gio::spawn_blocking, bus watch guard type, JpegEncoder).
- Extra event `picture {dark}` carries the "your picture is dark" hint (brief lists only two events).
- Photo JPEG encode and `snapshot()` run on the main thread (up to a 2 s wait for a frame).
- Reopening the camera when switching into or out of Video asks the portal again (microphone is opened for video only).
