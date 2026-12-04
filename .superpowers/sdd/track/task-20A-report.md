# Task 20A report: Orca KeyboardMonitor in pikko-labwc (P5)

Base 6a5087f.

## Built
- `os/pikko-labwc/patches/0010-orca-keyboard-monitor.patch`, listed last in `series`. Numbered 0010 because 0008 (window placement) and 0009 (sticky keys) are already taken. Verified it applies with zero fuzz on top of the full series (0001-0009) applied to a pristine labwc 0.9.3 tree, and the result matches the tree it was cut from.
- New files in the patch: `src/pikko-keymonitor.c`, `include/pikko-keymonitor.h`. Edits: `src/input/keyboard.c` (hook in `handle_key`, after the sticky-keys step and before compositor keybindings), `src/server.c` (create/destroy), `src/main.c` (`+keymonitor` in `--version`), `meson.build` (`gio-2.0`), `src/meson.build`.
- Service: name `org.freedesktop.a11y.Manager`, path `/org/freedesktop/a11y/Manager`, interface `org.freedesktop.a11y.KeyboardMonitor` with `GrabKeyboard`, `UngrabKeyboard`, `SetKeyGrabs(au, a(uu))`, signal `KeyEvent(b released, u state, u keysym, u unichar, q keycode)`.
- Behaviour: after a grab the owner gets every press and release as a directed signal. Keys in the grab set (a grabbed modifier keysym, or keysym plus modifier mask, where Orca's own modifier is bit 8 while a grabbed modifier is held; Caps/Num Lock bits ignored) are consumed, and so is their release. Other keys pass. The grab ends when the owner's bus name vanishes or the screen-reader-enabled key turns false; the compositor keeps no grab without an owner. One grab owner at a time (a second gets LimitsExceeded).
- Who may use it: every call re-checks that screen-reader-enabled is true and that the peer pid (from the bus daemon) has a `/proc/<pid>/cgroup` path ending `pikko-orca.scope`; otherwise `org.freedesktop.DBus.Error.AccessDenied`. Under `PIKKO_TEST_HOOKS` a peer with comm `fake-orca` is also accepted. A missing schema means everyone is refused.
- GLib main context is driven from labwc's wl_event_loop (prepare/query/check/dispatch, fds and timeout mirrored into wl sources), so there is no extra thread touching compositor state.

## Left out, and why
- `keymon_probe.py`, `t_orca_keymon.sh`, and the RED/GREEN/rig/CI steps: Founder ruling P36 (no tests).
- `build.Dockerfile`: no change. labwc 0.9.3 already links glib-2.0 (and its build-deps already include libglib2.0-dev, which ships gio-2.0), so no new build-dep.
- Upstream offer (spec 6.3): not done here.

## Concerns
- Not compiled: Linux-only crate and this Mac has no wlroots/wayland headers. I only verified the patch applies cleanly. First rig build may need a small compile fix.
- The brief says to pin the member signatures from the installed Orca 50 source in the rig. I could not read it; the signatures follow GNOME's `org.freedesktop.a11y` interface from memory (`SetKeyGrabs` as `au` + `a(uu)`, `KeyEvent` as `buuuq`, keycode = evdev + 8, Orca modifier bit 1<<8). Check these against `/usr/lib/python3/dist-packages/orca/` at Task 21.
- Caps Lock as an Orca modifier: a consumed Caps Lock press still toggles xkb's locked state (wlroots updates it before the key signal), so Caps Lock may still toggle. Needs a look at Task 21.
- While the session is locked, a grabbed Orca still receives keys (needed to read the lock screen, including typed password keys). Only Pikko's own Orca can get them.
