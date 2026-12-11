// Settings' Wi-Fi and Displays pages, with src/lib/mock-appbridge.ts in
// place of the app host (the real backend is Rust: pikko-settings' net and
// displays modules, tested there and in the rig). The pages work nothing out:
// every list comes from the host, and every change is one call.
import { expect, test, type Page } from "@playwright/test";
import type { DisplayHeadView } from "../src/gen/apps/DisplayHeadView";
import type { DisplaysReply } from "../src/gen/apps/DisplaysReply";
import type { WifiListReply } from "../src/gen/apps/WifiListReply";
import { appCalls, mountApp, setReply } from "./harness";

const WIFI: WifiListReply = {
  has_wifi: true,
  enabled: true,
  switched_off: false,
  networks: [
    { token: "n1", ssid: "Home", strength: 80, secure: true, active: true, saved: true, metered: false },
    { token: "n2", ssid: "Café", strength: 40, secure: false, active: false, saved: false, metered: false },
  ],
  saved: [
    { token: "s1", name: "Office", on: false, metered: false },
    { token: "s2", name: "Airport Free", on: false, metered: true },
  ],
  hotspot_on: false,
};

const BASE = {
  net_wired_list: [],
  net_vpn_list: [],
  net_proxy_get: { kind: "none" },
};

const wifiSection = (page: Page) => page.getByRole("list", { name: "Wi-Fi networks" });
const savedList = (page: Page) => page.getByRole("list", { name: "Saved networks" });

async function calls(page: Page, name: string) {
  return (await appCalls(page)).filter((c) => c.call === name);
}

test("saved networks out of range are listed and can be forgotten", async ({ page }) => {
  await mountApp(page, "settings", { replies: { ...BASE, net_wifi_list: WIFI } });
  await expect(wifiSection(page).getByRole("button", { name: "Home", exact: true })).toBeVisible();
  await expect(savedList(page).getByRole("listitem")).toHaveCount(2);
  await expect(savedList(page)).toContainText("Office");

  // The host forgets it; the next list no longer has it.
  await setReply(page, "net_wifi_list", { ...WIFI, saved: WIFI.saved.slice(1) });
  await savedList(page).getByRole("button", { name: "Forget Office" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Forgot Office." })).toBeVisible();
  await expect(savedList(page).getByRole("listitem")).toHaveCount(1);
  expect(await calls(page, "net_wifi_forget")).toEqual([{ call: "net_wifi_forget", args: { token: "s1" } }]);
});

test("no saved-networks list when every saved network is in range", async ({ page }) => {
  await mountApp(page, "settings", { replies: { ...BASE, net_wifi_list: { ...WIFI, saved: [] } } });
  await expect(wifiSection(page).getByRole("button", { name: "Home", exact: true })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Saved networks" })).toHaveCount(0);
});

test("saved networks stay listed while Wi-Fi is off", async ({ page }) => {
  await mountApp(page, "settings", {
    replies: { ...BASE, net_wifi_list: { ...WIFI, enabled: false, networks: [] } },
  });
  await expect(page.getByText("Wi-Fi is off.")).toBeVisible();
  await expect(savedList(page).getByRole("listitem")).toHaveCount(2);
});

test("a network in range that was joined before can be forgotten", async ({ page }) => {
  await mountApp(page, "settings", { replies: { ...BASE, net_wifi_list: WIFI } });
  await wifiSection(page).getByRole("button", { name: "Forget Home" }).click();
  await expect.poll(() => calls(page, "net_wifi_forget")).toEqual([{ call: "net_wifi_forget", args: { token: "n1" } }]);
  // A network never joined has nothing to forget.
  await expect(wifiSection(page).getByRole("button", { name: "Forget Café" })).toHaveCount(0);
});

test("the host's refusal is shown in its own words", async ({ page }) => {
  await mountApp(page, "settings", {
    replies: { ...BASE, net_wifi_list: WIFI, net_wifi_forget: { err: "That network isn't in the list any more. Look again." } },
  });
  await savedList(page).getByRole("button", { name: "Forget Office" }).click();
  await expect(page.getByRole("alert").first()).toHaveText("That network isn't in the list any more. Look again.");
});

const MODE = { id: "1920x1080@60000", width: 1920, height: 1080, refresh_mhz: 60000, current: true, preferred: true };

function head(name: string, over: Partial<DisplayHeadView> = {}): DisplayHeadView {
  return {
    name,
    label: name === "eDP-1" ? "Built-in display" : "Dell U2720Q",
    internal: name === "eDP-1",
    enabled: true,
    main: false,
    mirroring: false,
    x: 0,
    y: 0,
    width: 1920,
    height: 1080,
    scale_milli: 1000,
    suggested_scale_milli: 1000,
    mode_id: MODE.id,
    modes: [MODE],
    ...over,
  };
}

const TWO: DisplaysReply = {
  heads: [head("eDP-1", { main: true }), head("HDMI-A-1", { x: 1920 })],
  main: "eDP-1",
  arrangeable: true,
};

const useAs = (page: Page, label: string) => page.getByRole("region", { name: label }).getByLabel("Use as");

test("each screen can be set to extend, mirror or be the only one", async ({ page }) => {
  await mountApp(page, "settings", { replies: { ...BASE, displays_list: TWO, displays_set_use: TWO } });
  await expect(useAs(page, "Dell U2720Q")).toHaveValue("extend");
  await useAs(page, "Dell U2720Q").selectOption("mirror");
  await expect
    .poll(() => calls(page, "displays_set_use"))
    .toEqual([{ call: "displays_set_use", args: { head: "HDMI-A-1", choice: "mirror" } }]);
  await useAs(page, "Built-in display").selectOption("only_monitor");
  await expect
    .poll(async () => (await calls(page, "displays_set_use")).at(-1))
    .toEqual({ call: "displays_set_use", args: { head: "eDP-1", choice: "only_monitor" } });
});

test("the main display can't mirror itself", async ({ page }) => {
  await mountApp(page, "settings", { replies: { ...BASE, displays_list: TWO } });
  const mirror = useAs(page, "Built-in display").locator('option[value="mirror"]');
  await expect(mirror).toBeDisabled();
  await expect(mirror).toHaveText("Mirror (choose this on the other screen)");
  await expect(useAs(page, "Dell U2720Q").locator('option[value="mirror"]')).toBeEnabled();
});

test("a mirroring screen says so and shows Mirror as its use", async ({ page }) => {
  const mirrored: DisplaysReply = {
    ...TWO,
    heads: [TWO.heads[0]!, head("HDMI-A-1", { mirroring: true })],
  };
  await mountApp(page, "settings", { replies: { ...BASE, displays_list: mirrored } });
  const ext = page.getByRole("region", { name: "Dell U2720Q" });
  await expect(ext.getByText("This screen shows a copy of the main display.")).toBeVisible();
  await expect(useAs(page, "Dell U2720Q")).toHaveValue("mirror");
});

test("one screen alone has no Use as choice", async ({ page }) => {
  await mountApp(page, "settings", {
    replies: { ...BASE, displays_list: { heads: [head("eDP-1", { main: true })], main: "eDP-1", arrangeable: false } },
  });
  await expect(page.getByRole("region", { name: "Built-in display" })).toBeVisible();
  await expect(page.getByLabel("Use as")).toHaveCount(0);
});

test("Appearance has the switch for the dock hiding itself, and writes only that setting", async ({ page }) => {
  // The mock answers every prefs_get alike: the dock hides itself (the default).
  await mountApp(page, "settings", { replies: { ...BASE, prefs_get: { bool: true }, prefs_set: null } });
  const sw = page.getByRole("switch", { name: "Automatically hide and show the dock" });
  await expect(sw).toBeChecked();
  // Appearance sits far down the long page, out of the test viewport.
  await sw.dispatchEvent("click");
  await expect(sw).not.toBeChecked();
  await expect.poll(() => calls(page, "prefs_set")).toContainEqual({
    call: "prefs_set",
    args: { pref: "dock_autohide", value: { bool: false } },
  });
  const sets = await calls(page, "prefs_set");
  expect(sets.filter((c) => c.call === "prefs_set" && c.args.pref === "dock_autohide")).toHaveLength(1);
});
