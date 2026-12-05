// Settings: the frame and the pages that are ready. Each page of Settings is
// added by its own task; the host already answers `app_ready` (with the page
// asked for on the command line, in `launch`) and sends `open_page` events.
import { startApp } from "../_shell";
import { Accounts } from "./pages/Accounts";
import { Ai } from "./pages/Ai";
import { About } from "./pages/About";
import { Accessibility } from "./pages/Accessibility";
import { Apps } from "./pages/Apps";
import { Appearance } from "./pages/Appearance";
import { Bluetooth } from "./pages/Bluetooth";
import { Developers } from "./pages/Developers";
import { Displays } from "./pages/Displays";
import { Input } from "./pages/Input";
import { Language } from "./pages/Language";
import { Notifications } from "./pages/Notifications";
import { Power } from "./pages/Power";
import { Printers } from "./pages/Printers";
import { Security } from "./pages/Security";
import { Sound } from "./pages/Sound";
import { Storage } from "./pages/Storage";
import { Time } from "./pages/Time";
import { Updates } from "./pages/Updates";
import { Wifi } from "./pages/Wifi";

startApp(() => (
  <div class="settings-page">
    <h1>Settings</h1>
    <Wifi />
    <Bluetooth />
    <Displays />
    <Sound />
    <Power />
    <Printers />
    <Appearance />
    <Ai />
    <Notifications />
    <Accounts />
    <Language />
    <Input />
    <Apps />
    <Accessibility />
    <Storage />
    <Updates />
    <Security />
    <Time />
    <About />
    <Developers />
  </div>
));
