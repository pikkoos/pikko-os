import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import type { Event } from "../src/gen/Event";
import type { IndicatorKind } from "../src/gen/IndicatorKind";
import { calls, clearCalls, emit, mount } from "./harness";

const ID = "6f1c2b9e-3d4a-4f5b-8c7d-9e0f1a2b3c4d";
const CHANGE = "0b7a3e21-5c4d-4e6f-9a8b-1c2d3e4f5a6b";

const DOCK: Event = {
  event: "dock",
  data: {
    pinned: [
      {
        desktop_id: "firefox_firefox.desktop",
        name: "Firefox",
        detail: "firefox_firefox · Pikko OS",
        windows: [3],
        active_window: 3,
      },
      { desktop_id: "org.gnome.Nautilus.desktop", name: "Files", detail: null, windows: [], active_window: null },
      { desktop_id: "org.gnome.Ptyxis.desktop", name: "Terminal", detail: null, windows: [], active_window: null },
    ],
    running: [
      {
        desktop_id: "org.gnome.TextEditor.desktop",
        name: "Text Editor",
        detail: "org.gnome.TextEditor · notes.txt",
        windows: [5, 8],
        active_window: null,
      },
    ],
  },
};

const APPROVAL: Event = {
  event: "agent_card",
  data: {
    kind: "needs_approval",
    id: ID,
    summary: "I'll free up 22 GB. This is exactly what goes.",
    details: [
      "Old installers in Downloads (14 files), 11.8 GB",
      "Browser cache, 6.1 GB",
      "Leftovers from old updates, 3.4 GB",
      "Empty the bin, 0.9 GB",
    ],
    not_run: ["Move old photos to the external drive"],
    approve_label: "Free up 22 GB",
    place: "device",
  },
};

const DONE: Event = {
  event: "agent_card",
  data: { kind: "done", message: "Done. 22 GB is free.", place: "device", change_id: CHANGE },
};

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

async function open(page: Page, events: Event[] = [], replies = {}) {
  await mount(page, "dock", [DOCK, indicator("device"), ...events], { replies });
}

const askBar = (page: Page) => page.getByRole("textbox", { name: "Ask the computer" });
const card = (page: Page) => page.locator('[data-part="card"]');
const approve = (page: Page) => page.getByRole("button", { name: "Free up 22 GB" });

async function named(page: Page, call: string) {
  return (await calls(page)).filter((c) => c.call === call);
}

test("approve_double_click_sends_one_request", async ({ page }) => {
  await open(page, [APPROVAL], { agent_approve: { delayMs: 400 } });
  await approve(page).dblclick();
  await approve(page).click({ force: true });
  await page.waitForTimeout(600);
  expect(await named(page, "agent_approve")).toEqual([{ call: "agent_approve", args: { id: ID } }]);
  // Not now after Approve is the same question: nothing more is sent.
  await page.getByRole("button", { name: "Not now" }).click({ force: true });
  expect(await named(page, "agent_decline")).toEqual([]);

  // Enter pressed twice on the approve button: one request.
  const second = { ...APPROVAL, data: { ...APPROVAL.data, id: CHANGE } } as Event;
  await emit(page, second);
  await clearCalls(page);
  await approve(page).focus();
  await page.keyboard.press("Enter");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(600);
  expect(await named(page, "agent_approve")).toEqual([{ call: "agent_approve", args: { id: CHANGE } }]);
});

test("approve after the request expired gives plain words, once", async ({ page }) => {
  const expired = "That request ran out of time, so nothing was changed. Please ask again.";
  await open(page, [APPROVAL], { agent_approve: { delayMs: 100 } });
  await approve(page).click();
  // The host answers with agentd's card for the stale approval.
  await emit(page, { event: "agent_card", data: { kind: "error", message: expired } });
  await expect(card(page)).toContainText(expired);
  expect(await named(page, "agent_approve")).toHaveLength(1);
  // A refusal of the call itself (answered already) is shown in words too.
  await emit(page, APPROVAL);
  await page.evaluate(() => {
    window.__mockBridge!.replies.agent_approve = { err: "You already answered this." };
  });
  await approve(page).click();
  await expect(card(page)).toContainText("You already answered this.");
});

test("undo hidden without change_id", async ({ page }) => {
  await open(page, [{ event: "agent_card", data: { kind: "done", message: "Paused.", place: "device", change_id: null } }]);
  await expect(card(page)).toContainText("Paused.");
  await expect(card(page).getByRole("button", { name: "Undo" })).toHaveCount(0);
  await expect(card(page).getByRole("button", { name: "Close" })).toBeVisible();
});

test("undo sends its own change_id", async ({ page }) => {
  await open(page, [DONE], { agent_undo: { delayMs: 300 } });
  await expect(card(page)).toContainText("on this device");
  const undo = card(page).getByRole("button", { name: "Undo" });
  await undo.dblclick();
  await page.waitForTimeout(500);
  expect(await named(page, "agent_undo")).toEqual([{ call: "agent_undo", args: { change_id: CHANGE } }]);
  // Put back: agentd's own words, no Undo of the undo.
  await emit(page, {
    event: "agent_card",
    data: { kind: "done", message: "Put back: Free up 22 GB", place: null, change_id: null },
  });
  await expect(card(page)).toContainText("Put back");
  await expect(card(page).getByRole("button", { name: "Undo" })).toHaveCount(0);
});

test('approval shows exact details and label "Free up 22 GB"', async ({ page }) => {
  await open(page, [APPROVAL]);
  const data = APPROVAL.data as { details: string[]; not_run: string[] };
  await expect(card(page).locator('[data-part="details"] li')).toHaveText(data.details);
  await expect(card(page).locator('[data-part="not-run"] li')).toHaveText(data.not_run);
  await expect(card(page)).toContainText("Not run yet");
  await expect(approve(page)).toBeVisible();
  await expect(card(page)).toContainText("on this device");
  // No "always allow" anywhere.
  await expect(page.getByText(/always/i)).toHaveCount(0);
  await page.getByRole("button", { name: "Not now" }).click();
  expect(await named(page, "agent_decline")).toEqual([{ call: "agent_decline", args: { id: ID } }]);
  expect(await named(page, "agent_approve")).toEqual([]);
});

test("approval lists stay text", async ({ page }) => {
  const hostile = '<img src="http://example.invalid/x.png" onerror="window.__pwned=1"><b>bold</b>';
  await open(page, [
    {
      event: "agent_card",
      data: { ...APPROVAL.data, summary: hostile, details: [hostile], not_run: [], approve_label: "Go ahead" },
    } as Event,
  ]);
  await expect(card(page).locator('[data-part="details"] li')).toHaveText([hostile]);
  await expect(card(page).locator("img")).toHaveCount(0);
  await expect(card(page).locator("b")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBeUndefined();
  await expect(card(page).locator('[data-part="not-run"]')).toHaveCount(0);
});

test("assistant off card offers Start it", async ({ page }) => {
  await open(page, [indicator("off"), { event: "agent_card", data: { kind: "assistant_off", safe_mode: null } }]);
  await expect(card(page)).toContainText("Pikko's assistant isn't running");
  await card(page).getByRole("button", { name: "Start it" }).click();
  expect(await named(page, "agent_start_assistant")).toEqual([{ call: "agent_start_assistant" }]);
  // Back by itself: the card goes when agentd reports in.
  await emit(page, indicator("device"));
  await expect(card(page)).toHaveCount(0);
});

test("safe mode card offers Check my settings", async ({ page }) => {
  const msg = "I found a problem with your settings, so I'm asking before everything until you check them.";
  await open(page, [{ event: "agent_card", data: { kind: "assistant_off", safe_mode: msg } }]);
  await expect(card(page)).toContainText(msg);
  await expect(card(page).getByRole("button", { name: "Start it" })).toHaveCount(0);
  await card(page).getByRole("button", { name: "Check my settings" }).click();
  expect(await named(page, "shell_open")).toEqual([{ call: "shell_open", args: { target: "control_centre" } }]);
});

test('too old card says "Pikko\'s assistant needs an update."', async ({ page }) => {
  await open(page, [{ event: "agent_card", data: { kind: "assistant_too_old" } }]);
  await expect(card(page)).toContainText("Pikko's assistant needs an update.");
});

test("reply card is a polite live region", async ({ page }) => {
  await open(page);
  const live = page.locator('[aria-live="polite"]');
  await expect(live).toHaveCount(1);
  await emit(page, { event: "agent_card", data: { kind: "working", place: null } });
  await expect(live).toContainText("Thinking…");
  await emit(page, { event: "agent_card", data: { kind: "working", place: "device" } });
  await expect(live).toContainText("Working on this device…");
  await emit(page, { event: "agent_card", data: { kind: "working", place: "cloud" } });
  await expect(live).toContainText("Working in the cloud…");
  await emit(page, DONE);
  await expect(live).toContainText("Done. 22 GB is free.");
  // One card at a time, one root element.
  await expect(live.locator('[data-part="card"]')).toHaveCount(1);
  await emit(page, { event: "agent_card", data: { kind: "refused", message: "I can't change that." } });
  await expect(live).toContainText("I can't change that.");
  await expect(card(page).getByRole("button", { name: "Try again" })).toHaveCount(0);
});

test("errors offer Try again with the same words", async ({ page }) => {
  await open(page);
  await askBar(page).fill("make the text bigger");
  await askBar(page).press("Enter");
  expect(await named(page, "agent_ask")).toEqual([{ call: "agent_ask", args: { text: "make the text bigger" } }]);
  await expect(askBar(page)).toHaveValue("");
  await emit(page, { event: "agent_card", data: { kind: "error", message: "Something went wrong." } });
  await clearCalls(page);
  await card(page).getByRole("button", { name: "Try again" }).click();
  expect(await named(page, "agent_ask")).toEqual([{ call: "agent_ask", args: { text: "make the text bigger" } }]);
});

test("Esc closes card and focus returns to ask bar", async ({ page }) => {
  await open(page, [DONE]);
  await card(page).getByRole("button", { name: "Close" }).focus();
  await page.keyboard.press("Escape");
  await expect(card(page)).toHaveCount(0);
  await expect(askBar(page)).toBeFocused();
  // An approval card closed with Esc is a "Not now".
  await emit(page, APPROVAL);
  await approve(page).focus();
  await page.keyboard.press("Escape");
  await expect(card(page)).toHaveCount(0);
  expect(await named(page, "agent_decline")).toEqual([{ call: "agent_decline", args: { id: ID } }]);
  await expect(askBar(page)).toBeFocused();
});

test("Super and Ask to change put the keyboard in the ask bar", async ({ page }) => {
  await open(page);
  await expect(askBar(page)).not.toBeFocused();
  await emit(page, { event: "ask_bar_focus", data: { placeholder: "Ask to change Firefox" } });
  await expect(askBar(page)).toBeFocused();
  await expect(askBar(page)).toHaveAttribute("placeholder", "Ask to change Firefox");
  // The app's name stays in the shell: the ask is only what was typed.
  await page.keyboard.type("make it dark");
  await page.keyboard.press("Enter");
  expect(await named(page, "agent_ask")).toEqual([{ call: "agent_ask", args: { text: "make it dark" } }]);
});

test("the keyboard the host gave is given back on Esc or a click outside", async ({ page }) => {
  await open(page);
  await emit(page, { event: "ask_bar_focus", data: { placeholder: "Ask your computer anything" } });
  await expect(askBar(page)).toBeFocused();
  // While it holds the keyboard the dock takes every click, so a click
  // anywhere else can give it back (the host can't see clicks on windows).
  const rects = (await named(page, "surface_set_input_rects")).at(-1);
  expect(rects).toEqual({
    call: "surface_set_input_rects",
    args: { rects: [{ x: 0, y: 0, width: 1440, height: 900 }] },
  });
  await clearCalls(page);
  await page.mouse.click(200, 200);
  expect(await named(page, "surface_release_keyboard")).toHaveLength(1);
  await expect(askBar(page)).not.toBeFocused();
  // Nothing behind the click was pressed.
  expect((await calls(page)).filter((c) => c.call !== "surface_release_keyboard" && !c.call.startsWith("surface_"))).toEqual([]);
  const after = (await named(page, "surface_set_input_rects")).at(-1);
  expect(after?.call === "surface_set_input_rects" && after.args.rects.length).toBe(1);

  // Esc with no card gives it back too; with a card it closes the card first.
  await emit(page, { event: "ask_bar_focus", data: { placeholder: "Ask your computer anything" } });
  await emit(page, DONE);
  await clearCalls(page);
  await page.keyboard.press("Escape");
  await expect(card(page)).toHaveCount(0);
  expect(await named(page, "surface_release_keyboard")).toHaveLength(0);
  await page.keyboard.press("Escape");
  expect(await named(page, "surface_release_keyboard")).toHaveLength(1);
});

test("chips fill the ask bar; nothing is sent until Enter", async ({ page }) => {
  await open(page);
  await askBar(page).focus();
  const chip = page.getByRole("button", { name: "Free up space" });
  await expect(chip).toBeVisible();
  await clearCalls(page);
  await chip.click();
  await expect(askBar(page)).toHaveValue("Free up space");
  await expect(askBar(page)).toBeFocused();
  expect(await named(page, "agent_ask")).toEqual([]);
});

test("the microphone says voice is coming soon", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Speak instead" }).click();
  await expect(page.getByRole("status").filter({ hasText: "Voice is coming soon" })).toBeVisible();
  expect((await calls(page)).filter((c) => c.call.startsWith("agent_"))).toEqual([]);
});

test("apps open, raise and minimise", async ({ page }) => {
  await open(page);
  const apps = page.locator('[data-part="app"]');
  await expect(apps).toHaveCount(4);
  await expect(apps.nth(0)).toHaveAttribute("title", "firefox_firefox · Pikko OS");
  await expect(apps.nth(3)).toHaveAttribute("title", "org.gnome.TextEditor · notes.txt");
  await expect(page.locator('[data-part="app"][data-running="true"]')).toHaveCount(2);
  await clearCalls(page);
  // Files isn't running: open it from its .desktop entry.
  await page.getByRole("button", { name: "Files", exact: true }).click();
  // Firefox has the keyboard: a click minimises it.
  await page.getByRole("button", { name: "Firefox, open" }).click();
  // Text Editor is open but not in front: a click raises it.
  await page.getByRole("button", { name: "Text Editor, open" }).click();
  expect(await calls(page)).toEqual([
    { call: "apps_launch", args: { desktop_id: "org.gnome.Nautilus.desktop" } },
    { call: "windows_act", args: { id: 3, action: "minimise" } },
    { call: "windows_act", args: { id: 5, action: "activate" } },
  ]);
});

test("a launch the host refuses is said in words", async ({ page }) => {
  await open(page, [], { apps_launch: { err: "That app isn't installed." } });
  await page.getByRole("button", { name: "Files", exact: true }).click();
  await expect(page.getByRole("status").filter({ hasText: "That app isn't installed." })).toBeVisible();
});

test("app names and details stay text", async ({ page }) => {
  const hostile = '<img src=x onerror="window.__pwned=1">';
  await open(page, [
    {
      event: "dock",
      data: {
        pinned: [],
        running: [{ desktop_id: null, name: hostile, detail: hostile, windows: [1], active_window: null }],
      },
    },
  ]);
  await expect(page.locator('[data-part="app"]')).toHaveAttribute("title", hostile);
  await expect(page.locator(".dock img")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBeUndefined();
});

test("a card grows the surface and takes clicks only where it is", async ({ page }) => {
  await open(page);
  await clearCalls(page);
  await emit(page, APPROVAL);
  await expect(card(page)).toBeVisible();
  await expect
    .poll(async () => (await named(page, "surface_request_height")).at(-1))
    .toMatchObject({ args: { px: expect.any(Number) } });
  const grow = (await named(page, "surface_request_height")).at(-1);
  expect(grow?.call === "surface_request_height" && grow.args.px > 96).toBe(true);
  const rects = (await named(page, "surface_set_input_rects")).at(-1);
  expect(rects?.call === "surface_set_input_rects" && rects.args.rects.length).toBe(2);

  await clearCalls(page);
  await page.keyboard.press("Escape");
  await expect(card(page)).toHaveCount(0);
  await expect
    .poll(async () => (await named(page, "surface_request_height")).at(-1))
    .toEqual({ call: "surface_request_height", args: { px: 96 } });
  const after = (await named(page, "surface_set_input_rects")).at(-1);
  expect(after?.call === "surface_set_input_rects" && after.args.rects.length).toBe(1);
});

test("dock-idle golden", async ({ page }) => {
  await open(page);
  await expect(page).toHaveScreenshot("dock-idle.png");
});

test("dock-approval golden", async ({ page }) => {
  await open(page, [APPROVAL]);
  await expect(page).toHaveScreenshot("dock-approval.png");
});

test("dock-done golden", async ({ page }) => {
  await open(page, [DONE]);
  await expect(page).toHaveScreenshot("dock-done.png");
});

test("dock-working golden", async ({ page }) => {
  await open(page, [{ event: "agent_card", data: { kind: "working", place: "device" } }]);
  await expect(page).toHaveScreenshot("dock-working.png");
});

test("axe: no serious or critical violations", async ({ page }) => {
  for (const events of [[], [APPROVAL], [DONE], [{ event: "agent_card", data: { kind: "assistant_off", safe_mode: null } }]] as Event[][]) {
    await open(page, events);
    await askBar(page).focus();
    const r = await new AxeBuilder({ page }).analyze();
    const bad = r.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
    expect(bad, JSON.stringify(bad, null, 2)).toEqual([]);
  }
});
