// Settings: the frame and the pages that are ready. Each page of Settings is
// added by its own task; the host already answers `app_ready` (with the page
// asked for on the command line, in `launch`) and sends `open_page` events.
import { startApp } from "../_shell";
import { Ai } from "./pages/Ai";
import { Accessibility } from "./pages/Accessibility";
import { Apps } from "./pages/Apps";
import { Appearance } from "./pages/Appearance";
import { Displays } from "./pages/Displays";
import { Input } from "./pages/Input";
import { Language } from "./pages/Language";
import { Notifications } from "./pages/Notifications";
import { Power } from "./pages/Power";
import { Sound } from "./pages/Sound";
import { Wifi } from "./pages/Wifi";

startApp(() => (
  <div class="settings-page">
    <h1>Settings</h1>
    <Wifi />
    <Displays />
    <Sound />
    <Power />
    <Appearance />
    <Ai />
    <Notifications />
    <Language />
    <Input />
    <Apps />
    <Accessibility />
  </div>
));
