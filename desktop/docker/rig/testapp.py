#!/usr/bin/env python3
"""A plain GTK 4 window for rig tests: app id org.pikkoos.TestApp, the
title from the first argument (taken as it is, any characters), one label.
Closing the window ends the process.

    python3 desktop/docker/rig/testapp.py "Some title"
    python3 desktop/docker/rig/testapp.py --refuse-close "Some title"

With --refuse-close (first), the window refuses every request to close (as
an app with unsaved work would while it shows its own save dialog); kill
the process to end it.

Each run is its own instance (NON_UNIQUE), so a test can open several.
"""

import sys

import gi

gi.require_version("Gtk", "4.0")
from gi.repository import Gio, Gtk  # noqa: E402

APP_ID = "org.pikkoos.TestApp"


def main() -> int:
    args = sys.argv[1:]
    refuse = bool(args) and args[0] == "--refuse-close"
    if refuse:
        args = args[1:]
    title = args[0] if args else "TestApp"
    app = Gtk.Application(application_id=APP_ID, flags=Gio.ApplicationFlags.NON_UNIQUE)

    def activate(app: Gtk.Application) -> None:
        win = Gtk.ApplicationWindow(application=app, title=title)
        win.set_default_size(480, 320)
        win.set_child(Gtk.Label(label="TestApp"))
        if refuse:
            # True: the close request is refused; the window stays.
            win.connect("close-request", lambda _w: True)
        win.present()

    app.connect("activate", activate)
    # GTK must not read the title or any other argument as an option.
    return app.run([sys.argv[0]])


if __name__ == "__main__":
    sys.exit(main())
