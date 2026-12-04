# Task 20 report: sticky keys in pikko-labwc (P6)

Base: ae148cf

## Built
- os/pikko-labwc/patches/0009-sticky-keys.patch (appended to patches/series). Written against labwc 0.9.3 source (Ubuntu orig tarball) with 0001-0008 applied; verified it applies cleanly on top of them with `patch --dry-run`.
- Config `<keyboard><stickyKeys>yes|no</stickyKeys>` (default no) in rcxml.
- Latching in keyboard.c handle_key: modifier press+release latches it (Shift, Ctrl, Alt, Super, Level3); the next non-modifier press is sent to the client with the latched modifiers added, then the latch clears. Two modifiers held together clear the latch and the releases do not re-latch. The latch is seat-wide, so physical, virtual and wvkbd keyboards behave the same. The keyboard's own xkb state is never changed: the extra modifiers are sent to the client around that one key and the real ones restored right after.
- keyboard_sticky_reset() is called from reload_config_and_theme, so reconfigure clears the latch.
- `labwc --version` now prints `+stickykeys`.

## Left out
- t_sticky.sh, RED/GREEN and rig runs (founder ruling P36).
- Ordering note: the brief says to append after 0008-orca-keyboard-monitor (Task 20A, not built yet). 0009 is appended after the existing 0008-window-placement-memory; 20A's patch can take any free number and be listed before or after.

## Concerns
- Not compiled (labwc needs wlroots and Linux deps); read carefully only.
- Compositor keybinds do not see the latched modifier (only clients do), e.g. latched Ctrl then Tab will not trigger a Ctrl+Tab keybind.
- A key whose release is missed (device unplugged while held) can leave the held count off by one until the next reconfigure.

## Fix round 1

Added sticky_used to 0009-sticky-keys.patch: set when a non-modifier key is pressed while a modifier is held; the release skips the latch when set; cleared when sticky_held reaches 0 and on reset. Hunk length updated (104 to 111). Base d8e09ac, head 5d9dbfb.
