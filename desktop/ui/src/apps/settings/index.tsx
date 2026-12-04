// Settings: the frame and a heading. Each page of Settings is added by its
// own task; the host already answers `app_ready` (with the page asked for on
// the command line, in `launch`) and sends `open_page` events.
import { startApp } from "../_shell";

startApp(() => <h1>Settings</h1>);
