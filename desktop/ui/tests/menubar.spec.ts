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
    network: "wifi",
    battery: { percent: 82, charging: false },
    looking: false,
  },
};

const ABOUT = { name: "Pikko OS preview on Ubuntu 26.04 LTS", version: "0.1.0" };

async function open(page: Page, ...events: Event[]) {
  await mount(page, "menubar", [BAR, indicator("device"), ...events], {
    replies: { shell_open: { ok: ABOUT } },
  });
}

/** The kinds where the bar spells the label out; the rest are a dot alone. */
const SPELLED: IndicatorKind[] = ["working_device", "using_cloud", "thinking"];

const mark = (page: Page) => page.getByRole("button", { name: "Pikko menu" });
const ind = (page: Page) => page.locator('[data-part="indicator"]');
const dot = (page: Page) => page.locator('[data-part="indicator-dot"]');

test("indicator labels follow events", async ({ page }) => {
  await open(page);
  for (const kind of Object.keys(LABELS) as IndicatorKind[]) {
    await emit(page, indicator(kind));
    await expect(ind(page)).toHaveAttribute("aria-label", LABELS[kind]);
    await expect(ind(page)).toHaveText(SPELLED.includes(kind) ? LABELS[kind] : "");
    await expect(ind(page)).toHaveAttribute("title", LABELS[kind]);
    await expect(ind(page)).toHaveAttribute("role", "status");
    await expect(dot(page)).toBeVisible();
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
  const lock = menu.getByRole("menuitem", { name: "Lock" });
  const logOut = menu.getByRole("menuitem", { name: "Log out" });
  const restart = menu.getByRole("menuitem", { name: "Restart" });
  const shutDown = menu.getByRole("menuitem", { name: "Shut down" });
  await expect(about).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(lock).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(logOut).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(restart).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(shutDown).toBeFocused();
  await page.keyboard.press("ArrowDown");
  await expect(about).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(shutDown).toBeFocused();
  await page.keyboard.press("Home");
  await expect(about).toBeFocused();
  await page.keyboard.press("End");
  await expect(shutDown).toBeFocused();

  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  await expect(mark(page)).toBeFocused();
  await expect(mark(page)).toHaveAttribute("aria-expanded", "false");
  // Only these in SP1; Settings and Switch user are hidden.
  await page.keyboard.press("ArrowDown");
  await expect(menu.getByRole("menuitem")).toHaveText(["About", "Lock", "Log out", "Restart", "Shut down"]);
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

test("log out, restart and shut down each ask the host once", async ({ page }) => {
  await open(page);
  for (const [name, action] of [
    ["Log out", "log_out"],
    ["Restart", "restart"],
    ["Shut down", "shut_down"],
  ] as const) {
    await clearCalls(page);
    await mark(page).click();
    await page.getByRole("menuitem", { name }).click();
    await expect(page.getByRole("menu")).toBeHidden();
    const made = await calls(page);
    // Opening the menu also asks for the Switch user item (power_switch_item).
    expect(made.filter((c) => c.call === "power_request")).toEqual([
      { call: "power_request", args: { action } },
    ]);
  }
});

test("lock asks the host to lock", async ({ page }) => {
  await open(page);
  await clearCalls(page);
  await mark(page).click();
  await page.getByRole("menuitem", { name: "Lock" }).click();
  await expect(page.getByRole("menu")).toBeHidden();
  const made = await calls(page);
  expect(made.filter((c) => c.call === "power_request")).toEqual([
    { call: "power_request", args: { action: "lock" } },
  ]);
});

test("a lock the host refuses is said in words", async ({ page }) => {
  await mount(page, "menubar", [BAR, indicator("device")], {
    replies: { power_request: { err: "Pikko couldn't lock the screen. Try again." } },
  });
  await mark(page).click();
  await page.getByRole("menuitem", { name: "Lock" }).click();
  await expect(page.getByRole("alert")).toHaveText("Pikko couldn't lock the screen. Try again.");
});

test("Super+M puts the keyboard on the Pikko menu, and Esc gives it back", async ({ page }) => {
  await open(page);
  await expect(mark(page)).not.toBeFocused();
  await clearCalls(page);
  await emit(page, { event: "keyboard_focus" });
  await expect(mark(page)).toBeFocused();
  // While it holds the keyboard the bar takes every click, so a click on a
  // window can give the keyboard back (the host can't see those clicks).
  await expect(page.locator('[data-part="catcher"]')).toHaveCount(1);
  let rects = (await calls(page)).filter((c) => c.call === "surface_set_input_rects").at(-1);
  expect(rects).toEqual({
    call: "surface_set_input_rects",
    args: { rects: [{ x: 0, y: 0, width: 1440, height: 900 }] },
  });
  // The arrows open the menu as usual; Esc closes it and gives the
  // keyboard back at once.
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("menuitem", { name: "About" })).toBeFocused();
  await clearCalls(page);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toBeHidden();
  let made = await calls(page);
  expect(made.filter((c) => c.call === "surface_release_keyboard")).toHaveLength(1);
  await expect(page.locator('[data-part="catcher"]')).toHaveCount(0);
  await expect(mark(page)).not.toBeFocused();
  rects = made.filter((c) => c.call === "surface_set_input_rects").at(-1);
  expect(rects).toEqual({
    call: "surface_set_input_rects",
    args: { rects: [{ x: 0, y: 0, width: 1440, height: 32 }] },
  });

  // A click outside the bar gives it back too, pressing nothing.
  await emit(page, { event: "keyboard_focus" });
  await expect(mark(page)).toBeFocused();
  await clearCalls(page);
  await page.mouse.click(700, 500);
  made = await calls(page);
  expect(made.filter((c) => !c.call.startsWith("surface_"))).toEqual([]);
  expect(made.filter((c) => c.call === "surface_release_keyboard")).toHaveLength(1);

  // Choosing something gives it back as well (the thing opened takes it).
  await emit(page, { event: "keyboard_focus" });
  await clearCalls(page);
  await page.keyboard.press("ArrowDown");
  await page.getByRole("menuitem", { name: "Lock" }).press("Enter");
  made = await calls(page);
  expect(made.map((c) => c.call).filter((c) => c === "surface_release_keyboard" || c === "power_request")).toEqual([
    "surface_release_keyboard",
    "power_request",
  ]);

  // The host took it back (Esc it saw first, Super+M again): the page lets
  // go without asking, and an open menu goes with it, so the Esc that
  // follows doesn't put focus back on the bar.
  await emit(page, { event: "keyboard_focus" });
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("menu")).toBeVisible();
  await clearCalls(page);
  await emit(page, { event: "keyboard_released" });
  await expect(page.getByRole("menu")).toBeHidden();
  await page.keyboard.press("Escape");
  await expect(mark(page)).not.toBeFocused();
  expect((await calls(page)).filter((c) => c.call === "surface_release_keyboard")).toHaveLength(0);
  await emit(page, { event: "keyboard_focus" });
  await expect(mark(page)).toBeFocused();
  await clearCalls(page);
  await emit(page, { event: "keyboard_released" });
  await expect(mark(page)).not.toBeFocused();
  await expect(page.locator('[data-part="catcher"]')).toHaveCount(0);
  expect((await calls(page)).filter((c) => c.call === "surface_release_keyboard")).toHaveLength(0);
});

test("ask to change does not call agent", async ({ page }) => {
  await open(page);
  await expect(page.locator('[data-part="front-app"]')).toHaveText("Firefox");
  const before = await calls(page);
  await clearCalls(page);
  await page.getByRole("button", { name: /^Ask Pikko/ }).click();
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

test("Ask is an icon button on the right that opens the ask bar", async ({ page }) => {
  await open(page);
  const ask = page.locator('[data-part="ask"]');
  await expect(page.getByRole("button", { name: "Ask to change" })).toHaveCount(0);
  await expect(ask).toHaveAttribute("aria-label", "Ask Pikko (Super)");
  await expect(ask).toHaveAttribute("title", "Ask Pikko (Super)");
  await expect(ask.locator("svg")).toHaveCount(1);
  await expect(ask).toHaveText("");
  // On the right side, not the left.
  expect(await ask.evaluate((el) => el.closest(".side")?.classList.contains("right"))).toBe(true);
  await clearCalls(page);
  await ask.click();
  expect(await calls(page)).toEqual([{ call: "shell_open", args: { target: "ask_bar" } }]);
});

test("the right side runs in a Mac's order, the clock last", async ({ page }) => {
  await open(page, {
    event: "keyboard_layout",
    data: { names: ["us", "in"], labels: ["English", "Tamil"], current: 0 },
  }, { event: "menu_bar", data: { ...(BAR as Extract<Event, { event: "menu_bar" }>).data, looking: true } });
  const order = await page.locator(".side.right").evaluate((side) =>
    [...side.children].map((el) => el.getAttribute("data-part") ?? (el.classList.contains("clock") ? "clock" : (el.getAttribute("aria-label") ?? ""))),
  );
  expect(order).toEqual([
    "looking",
    "indicator",
    "layout",
    "Wi-Fi: Home",
    "battery",
    "ask",
    "Control centre",
    "clock",
  ]);
  // Left edge to right edge, in that order.
  const lefts = await page.locator(".side.right > *").evaluateAll((els) => els.map((e) => e.getBoundingClientRect().left));
  expect([...lefts].sort((a, b) => a - b)).toEqual(lefts);
});

test("battery: percent, a glyph filled to the level, and a bolt while charging", async ({ page }) => {
  const bat = page.locator('[data-part="battery"]');
  const fill = bat.locator(".battery-fill");
  const send = (percent: number, charging: boolean) =>
    emit(page, { event: "menu_bar", data: { ...(BAR as Extract<Event, { event: "menu_bar" }>).data, battery: { percent, charging } } });
  await open(page);
  await expect(bat).toHaveText("82%");
  await expect(bat).toHaveAttribute("aria-label", "Battery 82%");
  await expect(bat.locator(".icon-bolt")).toHaveCount(0);
  const w82 = Number(await fill.getAttribute("width"));
  expect(w82).toBeCloseTo(13 * 0.82, 2);
  await send(30, true);
  await expect(bat).toHaveText("30%");
  await expect(bat).toHaveAttribute("aria-label", "Battery 30%, charging");
  await expect(bat.locator(".icon-bolt")).toHaveCount(1);
  expect(Number(await fill.getAttribute("width"))).toBeCloseTo(13 * 0.3, 2);
  await send(0, false);
  await expect(bat.locator(".battery-fill")).toHaveCount(0);
  await send(100, false);
  expect(Number(await fill.getAttribute("width"))).toBeCloseTo(13, 2);
});

test("the clock and battery use the UI font with tabular figures", async ({ page }) => {
  await open(page);
  for (const sel of ['[data-part="battery"]', ".clock"]) {
    const css = await page.locator(sel).evaluate((el) => {
      const cs = getComputedStyle(el);
      return { family: cs.fontFamily, nums: cs.fontVariantNumeric };
    });
    expect(css.family, sel).not.toMatch(/mono/i);
    expect(css.nums, sel).toContain("tabular-nums");
  }
});

test("the button whose menu is open keeps its highlight", async ({ page }) => {
  await open(page);
  const bg = () => mark(page).evaluate((el) => getComputedStyle(el).backgroundColor);
  const before = await bg();
  await mark(page).click();
  await page.mouse.move(700, 200);
  await expect(mark(page)).toHaveAttribute("aria-expanded", "true");
  expect(await bg()).not.toBe(before);
  expect(await mark(page).evaluate((el) => getComputedStyle(el).borderRadius)).toBe("6px");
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
      network: "wifi",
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
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, network: "offline", battery: null, looking: false },
  });
  await expect(page.locator('[data-part="front-app"]')).toHaveText("Desktop");
  await expect(page.getByRole("button", { name: "Wi-Fi: not connected" })).toBeVisible();
});

test("a cable reads as connected, not as no Wi-Fi", async ({ page }) => {
  await open(page, {
    event: "menu_bar",
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, network: "cable", battery: null, looking: false },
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

test("any other connection reads Connected", async ({ page }) => {
  const bar = (data: Partial<Extract<Event, { event: "menu_bar" }>["data"]>): Event => ({
    event: "menu_bar",
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, network: "offline", battery: null, looking: false, ...data },
  });
  await open(page, bar({ network: "other" }));
  await expect(page.getByRole("button", { name: "Connected", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: /not connected/ })).toHaveCount(0);
  // Wi-Fi whose access point isn't known: connected, not "not connected".
  await emit(page, bar({ network: "wifi", wifi: null }));
  await expect(page.getByRole("button", { name: "Connected", exact: true })).toBeVisible();
  await emit(page, bar({ network: "offline" }));
  await expect(page.getByRole("button", { name: "Wi-Fi: not connected" })).toBeVisible();
});

test("joining a network reads Connecting until it is in use", async ({ page }) => {
  const bar = (data: Partial<Extract<Event, { event: "menu_bar" }>["data"]>): Event => ({
    event: "menu_bar",
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, network: "offline", battery: null, looking: false, ...data },
  });
  await open(page, bar({ network: "connecting", wifi: { ssid: "Office", strength: 70 } }));
  const joining = page.getByRole("button", { name: "Connecting to Office…" });
  await expect(joining).toBeVisible();
  await expect(joining).toHaveClass(/connecting/);
  // Before the access point is known, no name.
  await emit(page, bar({ network: "connecting", wifi: null }));
  await expect(page.getByRole("button", { name: "Connecting…", exact: true })).toBeVisible();
  await emit(page, bar({ network: "wifi", wifi: { ssid: "Office", strength: 70 } }));
  await expect(page.getByRole("button", { name: "Wi-Fi: Office" })).toBeVisible();
  await expect(page.locator(".wifi.connecting")).toHaveCount(0);
});

test("the focus ring stays inside the 32 px bar", async ({ page }) => {
  await open(page);
  const names: string[] = [];
  for (let i = 0; i < 8; i++) {
    await page.keyboard.press("Tab");
    const ring = await page.evaluate(() => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return null;
      const cs = getComputedStyle(el);
      const r = el.getBoundingClientRect();
      const out = Number.parseFloat(cs.outlineOffset) + Number.parseFloat(cs.outlineWidth);
      return {
        name: el.getAttribute("aria-label") ?? el.textContent ?? "",
        style: cs.outlineStyle,
        top: r.top - out,
        bottom: r.bottom + out,
      };
    });
    if (!ring) break;
    names.push(ring.name);
    expect(ring.style, ring.name).not.toBe("none");
    expect(ring.top, ring.name).toBeGreaterThanOrEqual(0);
    expect(ring.bottom, ring.name).toBeLessThanOrEqual(32);
  }
  // Every control in the bar: the mark, Wi-Fi, Ask, control centre, clock.
  expect(names.length).toBe(5);
});

test("the clock is named with what it opens", async ({ page }) => {
  await open(page);
  await expect(page.locator(".clock")).toHaveAttribute("aria-label", "Fri 27 Nov  10:42, notifications");
});

test("a refusal from the host is shown in plain words", async ({ page }) => {
  const words = "That isn't in this preview of Pikko yet.";
  await mount(page, "menubar", [BAR, indicator("device")], {
    replies: { shell_open: { err: words }, power_request: { err: "Pikko couldn't log you out. Try again." } },
  });
  await page.getByRole("button", { name: "Control centre" }).click();
  const notice = page.getByRole("alert");
  await expect(notice).toHaveText(words);
  // It has room below the bar and takes clicks there while it shows.
  const made = await calls(page);
  expect(made.some((c) => c.call === "surface_request_height" && c.args.px > 32)).toBe(true);
  await page.keyboard.press("Escape");
  await expect(notice).toBeHidden();
  await mark(page).click();
  await page.getByRole("menuitem", { name: "Log out" }).click();
  await expect(page.getByRole("alert")).toHaveText("Pikko couldn't log you out. Try again.");
});

test("about keeps the menu open until the reply comes", async ({ page }) => {
  await open(page);
  await mark(page).click();
  await expect(page.getByRole("menu")).toBeVisible();
  await clearCalls(page);
  await page.getByRole("menuitem", { name: "About" }).click();
  await expect(page.getByRole("dialog", { name: "About Pikko OS" })).toBeVisible();
  // Straight from the menu to the card: never shrunk back to the bar.
  const made = await calls(page);
  expect(made).not.toContainEqual({ call: "surface_request_height", args: { px: 32 } });
  expect(made).not.toContainEqual({
    call: "surface_set_input_rects",
    args: { rects: [{ x: 0, y: 0, width: 1440, height: 32 }] },
  });
});

test("an about reply after the menu was dismissed is ignored", async ({ page }) => {
  await mount(page, "menubar", [BAR, indicator("device")], {
    replies: { shell_open: { ok: ABOUT, delayMs: 400 } },
  });
  await mark(page).click();
  await page.getByRole("menuitem", { name: "About" }).click();
  // Still waiting for the host: the menu stays meanwhile.
  await expect(page.getByRole("menu")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toBeHidden();
  await page.waitForTimeout(800);
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("wi-fi with an unknown signal shows a neutral icon", async ({ page }) => {
  await open(page, {
    event: "menu_bar",
    data: { front_app: null, front_detail: null, clock: "Fri 27 Nov  10:42", wifi: null, network: "wifi", battery: null, looking: false },
  });
  const icon = page.getByRole("button", { name: "Connected", exact: true }).locator(".icon-wifi");
  await expect(icon).toHaveAttribute("data-signal", "unknown");
  // Neither full bars nor crossed out.
  await expect(icon.locator(".arc:not(.dim):not(.neutral)")).toHaveCount(0);
  await emit(page, BAR);
  await expect(page.getByRole("button", { name: "Wi-Fi: Home" }).locator(".icon-wifi")).toHaveAttribute("data-signal", "74");
});

test("menubar_shows_the_looking_dot_only_when_looking", async ({ page }) => {
  await open(page);
  await expect(page.locator('[data-part="looking"]')).toHaveCount(0);
  const bar = (looking: boolean): Event => ({
    event: "menu_bar",
    data: { ...(BAR as Extract<Event, { event: "menu_bar" }>).data, looking },
  });
  await emit(page, bar(true));
  const dot = page.getByRole("img", { name: "Pikko is looking at your screen" });
  await expect(dot).toBeVisible();
  await expect(dot).toHaveAttribute("title", "Pikko is looking at your screen");
  await emit(page, bar(false));
  await expect(page.locator('[data-part="looking"]')).toHaveCount(0);
});

// Present (Task 26): offered while two screens extend the desktop; the
// same item turns it off.
const present = (available: boolean, on: boolean): Event => ({ event: "present", data: { available, on } });

test("Present shows only while two screens extend the desktop, and turns into Stop presenting", async ({ page }) => {
  await open(page, present(false, false));
  await mark(page).click();
  await expect(page.getByRole("menu").getByRole("menuitem")).toHaveText([
    "About",
    "Lock",
    "Log out",
    "Restart",
    "Shut down",
  ]);
  await page.keyboard.press("Escape");

  await emit(page, present(true, false));
  await mark(page).click();
  const menu = page.getByRole("menu", { name: "Pikko menu" });
  await expect(menu.getByRole("menuitem")).toHaveText([
    "About",
    "Present",
    "Lock",
    "Log out",
    "Restart",
    "Shut down",
  ]);
  await clearCalls(page);
  await menu.getByRole("menuitem", { name: "Present" }).click();
  await expect(page.getByRole("menu")).toBeHidden();
  expect((await calls(page)).filter((c) => c.call === "present_set")).toEqual([
    { call: "present_set", args: { on: true } },
  ]);

  await emit(page, present(true, true));
  await mark(page).click();
  await expect(menu.getByRole("menuitem")).toHaveText([
    "About",
    "Stop presenting",
    "Lock",
    "Log out",
    "Restart",
    "Shut down",
  ]);
  await clearCalls(page);
  await menu.getByRole("menuitem", { name: "Stop presenting" }).click();
  expect((await calls(page)).filter((c) => c.call === "present_set")).toEqual([
    { call: "present_set", args: { on: false } },
  ]);
});

test("a Present the host refuses is said in words", async ({ page }) => {
  await mount(page, "menubar", [BAR, indicator("device"), present(true, false)], {
    replies: { present_set: { err: "Plug in another screen to present on it." } },
  });
  await mark(page).click();
  await page.getByRole("menuitem", { name: "Present" }).click();
  await expect(page.getByRole("alert")).toHaveText("Plug in another screen to present on it.");
});
