import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import type { Event } from "../src/gen/Event";
import type { IndicatorKind } from "../src/gen/IndicatorKind";
import { calls, clearCalls, emit, mount, tokenRgb } from "./harness";

const LABELS: Record<IndicatorKind, string> = {
  device: "AI on device",
  device_and_cloud: "AI: device + cloud",
  working_device: "Working on this device",
  using_cloud: "Using the cloud",
  thinking: "Thinking…",
  off: "Assistant off",
};

function indicator(kind: IndicatorKind): Event {
  return { event: "indicator", data: { state: { kind, label: LABELS[kind] } } };
}

const BAR: Event = {
  event: "menu_bar",
  data: {
    front_app: "Firefox",
    front_detail: "firefox_firefox · Pikko OS",
    clock: "Fri 27 Nov  10:42",
    wifi: { ssid: "Home", strength: 74 },
    wired: false,
    battery: { percent: 82, charging: false },
  },
};

const ABOUT = { name: "Pikko OS preview on Ubuntu 26.04 LTS", version: "0.1.0" };

async function open(page: Page, ...events: Event[]) {
  await mount(page, "menubar", [BAR, indicator("device"), ...events], {
    replies: { shell_open: { ok: ABOUT } },
  });
}

const mark = (page: Page) => page.getByRole("button", { name: "Pikko menu" });
const ind = (page: Page) => page.locator('[data-part="indicator"]');
const dot = (page: Page) => page.locator('[data-part="indicator-dot"]');

test("indicator labels follow events", async ({ page }) => {
  await open(page);
  for (const kind of Object.keys(LABELS) as IndicatorKind[]) {
    await emit(page, indicator(kind));
    await expect(ind(page)).toHaveAttribute("aria-label", LABELS[kind]);
    await expect(ind(page)).toHaveText(LABELS[kind]);
    await expect(ind(page)).toHaveAttribute("data-kind", kind);
  }
});

test("thinking is grey, cloud is coral", async ({ page }) => {
  await open(page);
  const bg = () => dot(page).evaluate((el) => getComputedStyle(el).backgroundColor);
  await emit(page, indicator("thinking"));
  expect(await bg()).toBe(tokenRgb("grey"));
  await emit(page, indicator("using_cloud"));
  expect(await bg()).toBe(tokenRgb("coral"));
  await emit(page, indicator("working_device"));
  expect(await bg()).toBe(tokenRgb("sky"));
  // Off is hollow: no fill at all.
  await emit(page, indicator("off"));
  expect(await bg()).toBe("rgba(0, 0, 0, 0)");
});

test("pikko menu is keyboard reachable", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Tab");
  await expect(mark(page)).toBeFocused();
  await expect(mark(page)).toHaveAttribute("aria-expanded", "false");

  await page.keyboard.press("Enter");
  const menu = page.getByRole("menu", { name: "Pikko menu" });
  await expect(menu).toBeVisible();
  await expect(mark(page)).toHaveAttribute("aria-expanded", "true");
  const about = menu.getByRole("menuitem", { name: "About" });
  const logOut = menu.getByRole("menuitem", { name: "Log out" });
  await expect(about).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(logOut).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(about).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(logOut).toBeFocused();
  await page.keyboard.press("Home");
  await expect(about).toBeFocused();
  await page.keyboard.press("End");
  await expect(logOut).toBeFocused();

  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await expect(mark(page)).toBeFocused();
  await expect(mark(page)).toHaveAttribute("aria-expanded", "false");
  // Only the two M1 items; Settings and Switch user are hidden in SP1.
  await page.keyboard.press("ArrowDown");
  await expect(menu.getByRole("menuitem")).toHaveText(["About", "Log out"]);
});

test("the menu grows the surface while open and gives clicks back after", async ({ page }) => {
  await open(page);
  await clearCalls(page);
  await mark(page).click();
  await expect(page.getByRole("menu")).toBeVisible();
  let made = await calls(page);
  const grow = made.find((c) => c.call === "surface_request_height");
  expect(grow && grow.call === "surface_request_height" && grow.args.px > 32).toBe(true);
  const rects = made.filter((c) => c.call === "surface_set_input_rects").at(-1);
  expect(rects?.call === "surface_set_input_rects" && rects.args.rects.length).toBe(2);

  await clearCalls(page);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toBeHidden();
  made = await calls(page);
  expect(made).toContainEqual({ call: "surface_request_height", args: { px: 32 } });
  expect(made).toContainEqual({
    call: "surface_set_input_rects",
    args: { rects: [{ x: 0, y: 0, width: 1440, height: 32 }] },
  });
});

test("about shows the preview card with the version", async ({ page }) => {
  await open(page);
  await clearCalls(page);
  await mark(page).click();
  await page.getByRole("menuitem", { name: "About" }).click();
  const card = page.getByRole("dialog", { name: "About Pikko OS" });
  await expect(card).toBeVisible();
  await expect(card).toContainText("Pikko OS preview on Ubuntu 26.04 LTS");
  await expect(card).toContainText("Version 0.1.0");
  expect(await calls(page)).toContainEqual({ call: "shell_open", args: { target: "about" } });
  await page.keyboard.press("Escape");
  await expect(card).toBeHidden();
  await expect(mark(page)).toBeFocused();
});

test("log out asks the host to log out", async ({ page }) => {
  await open(page);
  await clearCalls(page);
  await mark(page).click();
  await page.getByRole("menuitem", { name: "Log out" }).click();
  const made = await calls(page);
  expect(made.filter((c) => c.call.startsWith("power_"))).toEqual([
    { call: "power_request", args: { action: "log_out" } },
  ]);
});

test("ask to change does not call agent", async ({ page }) => {
  await open(page);
  await expect(page.locator('[data-part="front-app"]')).toHaveText("Firefox");
  const before = await calls(page);
  await clearCalls(page);
  await page.getByRole("button", { name: "Ask to change" }).click();
  // Only shell_open: the app's name stays in the shell (the dock's
  // placeholder) and is never sent anywhere from here.
  expect(await calls(page)).toEqual([{ call: "shell_open", args: { target: "ask_bar" } }]);
  const all = JSON.stringify([...before, ...(await calls(page))]);
  expect(all).not.toContain("agent_");
  expect(all).not.toContain("Firefox");
});

test("status items open their panels", async ({ page }) => {
  await open(page);
  await clearCalls(page);
  await page.getByRole("button", { name: "Control centre" }).click();
  await page.getByRole("button", { name: /^Wi-Fi: Home/ }).click();
  await page.getByRole("button", { name: /10:42/ }).click();
  expect(await calls(page)).toEqual([
    { call: "shell_open", args: { target: "control_centre" } },
    { call: "shell_open", args: { target: "control_centre" } },
    { call: "shell_open", args: { target: "notifications" } },
  ]);
  await expect(page.locator('[data-part="battery"]')).toHaveText("82%");
  await expect(page.locator('[data-part="battery"]')).toHaveAttribute("aria-label", "Battery 82%");
});

test("outside text stays text", async ({ page }) => {
  const hostile = '<img src="http://10.0.2.2/x.png" onerror="window.pwned=1"><b>Tax</b>';
  await open(page, {
    event: "menu_bar",
    data: {
      front_app: hostile,
      front_detail: `org.evil · ${hostile}`,
      clock: "Fri 27 Nov  10:42",
      wifi: { ssid: "<b>Home</b>", strength: 10 },
      wired: false,
      battery: null,
    },
  });
  const front = page.locator('[data-part="front-app"]');
  await expect(front).toHaveText(hostile);
  await expect(front).toHaveAttribute("title", `org.evil · ${hostile}`);
  await expect(page.getByRole("button", { name: /^Wi-Fi: <b>Home<\/b>/ })).toBeVisible();
  expect(await page.locator("img:not([aria-hidden]), b").count()).toBe(0);
  expect(await page.evaluate(() => (window as { pwned?: number }).pwned)).toBeUndefined();
  // No battery: nothing is shown for it.
  await expect(page.locator('[data-part="battery"]')).toHaveCount(0);
});

test("nothing in front shows Desktop and a quiet Wi-Fi", async ({ page }) => {
  await open(page, {
    event: "menu_bar",
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, wired: false, battery: null },
  });
  await expect(page.locator('[data-part="front-app"]')).toHaveText("Desktop");
  await expect(page.getByRole("button", { name: "Wi-Fi: not connected" })).toBeVisible();
});

test("a cable reads as connected, not as no Wi-Fi", async ({ page }) => {
  await open(page, {
    event: "menu_bar",
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, wired: true, battery: null },
  });
  await expect(page.getByRole("button", { name: "Connected by cable" })).toBeVisible();
  await expect(page.getByRole("button", { name: /Wi-Fi/ })).toHaveCount(0);
  await clearCalls(page);
  await page.getByRole("button", { name: "Connected by cable" }).click();
  expect(await calls(page)).toEqual([{ call: "shell_open", args: { target: "control_centre" } }]);
});

test("the glass reloads when the wallpaper changes", async ({ page }) => {
  await mount(page, "menubar", [BAR], { query: "?output=HEADLESS-1" });
  const glass = page.locator(".bar .glass");
  const url = () => glass.evaluate((el) => (el as HTMLElement).style.backgroundImage);
  expect(await url()).toContain("../glass/HEADLESS-1/menubar.png");
  const first = await url();
  await emit(page, { event: "glass", data: { version: 7 } });
  await expect.poll(url).toContain("menubar.png?v=7");
  expect(await url()).not.toBe(first);
});

test("golden menubar", async ({ page }) => {
  await open(page);
  await expect(page).toHaveScreenshot("menubar.png");
});

test("axe: no serious or critical violations", async ({ page }) => {
  await open(page);
  const serious = async () => {
    const r = await new AxeBuilder({ page }).analyze();
    return r.violations
      .filter((v) => v.impact === "serious" || v.impact === "critical")
      .map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
  };
  expect(await serious()).toEqual([]);
  await mark(page).click();
  await expect(page.getByRole("menu")).toBeVisible();
  expect(await serious()).toEqual([]);
});
