// The Bin window (Task 28, design 9.2.2): what is in the Bin, each with
// Restore; "Moved by Pikko", the files Pikko's assistant moved in the last
// 7 days, each with Put back; and Empty Bin, which asks first with the
// exact words, one Delete forever per click, its buttons taking a click
// only a moment after the question shows. Esc is Keep them.
import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import type { BinItem } from "../src/gen/BinItem";
import type { Call } from "../src/gen/Call";
import type { MovedItem } from "../src/gen/MovedItem";
import { calls, clearCalls, emit, mount } from "./harness";

const ITEMS: BinItem[] = [
  { token: "t-plan", name: "plan.txt", place: "~/Documents", deleted: "Binned today", goes_in_days: 30 },
  { token: "t-iso", name: "ubuntu.iso", place: "~/Downloads", deleted: "Binned 12 days ago", goes_in_days: 18 },
  { token: "t-old", name: "old notes", place: "~/Desktop", deleted: "Binned 3 Mar 2026", goes_in_days: null },
];
const CHANGE = "5f0e6a52-8f7b-4d61-9d0c-1b2a3c4d5e6f";
const MOVED: MovedItem[] = [{ change_id: CHANGE, summary: "Moved setup.deb out of Downloads", when: "Today" }];
const COPY = "Delete 3 items forever? Snapshots don't cover the bin, so this can't be undone.";

function bin(items: BinItem[] = ITEMS, moved: MovedItem[] = MOVED) {
  return { event: "bin", data: { items, moved } } as const;
}

async function made(page: Page, name: Call["call"]) {
  return (await calls(page)).filter((c) => c.call === name);
}

async function serious(page: Page) {
  const r = await new AxeBuilder({ page }).analyze();
  return r.violations
    .filter((v) => v.impact === "serious" || v.impact === "critical")
    .map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(" ")).join(", ")}`);
}

const ASKS = { replies: { bin_empty_request: { ok: { count: 3 } } } };

test("empty asks with exact copy", async ({ page }) => {
  await mount(page, "bin", [bin()], ASKS);
  await clearCalls(page);
  await page.getByRole("button", { name: "Empty Bin" }).click();
  const ask = page.getByRole("alertdialog");
  await expect(ask).toBeVisible();
  await expect(ask.getByText(COPY, { exact: true })).toBeVisible();
  await expect(ask).toHaveAccessibleName(COPY);
  await expect(ask.getByRole("button", { name: "Delete forever" })).toBeVisible();
  await expect(ask.getByRole("button", { name: "Keep them" })).toBeVisible();
  expect(await made(page, "bin_empty_request")).toHaveLength(1);
  // Nothing is deleted by asking, and nothing before the buttons arm.
  await ask.getByRole("button", { name: "Delete forever" }).click({ force: true });
  expect(await made(page, "bin_empty_confirm")).toHaveLength(0);
  // The list stays in view behind the question: nothing hidden.
  await expect(page.getByText("ubuntu.iso")).toBeVisible();
  await page.waitForTimeout(700);
  await ask.getByRole("button", { name: "Delete forever" }).dblclick();
  await page.keyboard.press("Enter");
  expect(await made(page, "bin_empty_confirm")).toEqual([{ call: "bin_empty_confirm" }]);
});

test("a click counts only when its press started on the question", async ({ page }) => {
  await mount(page, "bin", [bin()], ASKS);
  await page.getByRole("button", { name: "Empty Bin" }).click();
  const ask = page.getByRole("alertdialog");
  await expect(ask).toBeVisible();
  await page.waitForTimeout(700);
  await clearCalls(page);
  const del = ask.getByRole("button", { name: "Delete forever" });
  // A click whose press began elsewhere (before the question showed).
  await del.dispatchEvent("click", { detail: 1 });
  expect(await made(page, "bin_empty_confirm")).toHaveLength(0);
  // A whole click on the question works, once.
  await del.click();
  expect(await made(page, "bin_empty_confirm")).toEqual([{ call: "bin_empty_confirm" }]);
});

test("the keyboard still answers the question (no press needed)", async ({ page }) => {
  await mount(page, "bin", [bin()], ASKS);
  await page.getByRole("button", { name: "Empty Bin" }).click();
  await page.waitForTimeout(700);
  await clearCalls(page);
  await page.keyboard.press("Shift+Tab");
  await expect(page.getByRole("button", { name: "Delete forever" })).toBeFocused();
  await page.keyboard.press("Enter");
  expect(await made(page, "bin_empty_confirm")).toEqual([{ call: "bin_empty_confirm" }]);
});

test("a put back that asks first is answered on the dock", async ({ page }) => {
  await mount(page, "bin", [bin()], {
    replies: {
      agent_undo: {
        ok: {
          kind: "needs_approval",
          id: "0c6f2f7e-2f7a-4b55-9d2e-6c9a5f1e0b11",
          summary: "Put back setup.deb",
          details: ["Move setup.deb back to Downloads"],
          not_run: [],
          approve_label: "Put back",
          place: "device",
        },
      },
    },
  });
  const moved = page.getByRole("region", { name: "Moved by Pikko: undo works for 7 days" });
  await moved.getByRole("button", { name: "Put back" }).click();
  await expect(page.getByRole("status")).toHaveText("Answer on the dock.");
  // Nothing here approves it.
  await expect(page.getByRole("button", { name: "Put back" })).toHaveCount(1);
});

test("Esc and Keep them keep everything", async ({ page }) => {
  await mount(page, "bin", [bin()], ASKS);
  await page.getByRole("button", { name: "Empty Bin" }).click();
  await expect(page.getByRole("alertdialog")).toBeVisible();
  // Keep them has the keyboard: Enter keeps.
  await expect(page.getByRole("button", { name: "Keep them" })).toBeFocused();
  await clearCalls(page);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  // The host hears the question is over: the Bin is listed again.
  expect(await made(page, "bin_list")).toEqual([{ call: "bin_list" }]);
  // Keep them works at once (only Delete forever waits): Enter on it.
  await page.getByRole("button", { name: "Empty Bin" }).click();
  await expect(page.getByRole("button", { name: "Keep them" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  await page.getByRole("button", { name: "Empty Bin" }).click();
  await page.getByRole("button", { name: "Keep them" }).click();
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
  expect(await made(page, "bin_empty_confirm")).toHaveLength(0);
});

test("a refused empty says why in words", async ({ page }) => {
  await mount(page, "bin", [bin()], {
    replies: { bin_empty_request: { err: "The Bin is already empty." } },
  });
  await page.getByRole("button", { name: "Empty Bin" }).click();
  await expect(page.getByRole("status")).toHaveText("The Bin is already empty.");
  await expect(page.getByRole("alertdialog")).toHaveCount(0);
});

test("opened to empty, it asks at once", async ({ page }) => {
  await mount(page, "bin", [bin()], { ...ASKS, query: "?ask=empty" });
  await expect(page.getByRole("alertdialog")).toBeVisible();
  expect(await made(page, "bin_empty_request")).toHaveLength(1);
  expect(await made(page, "bin_empty_confirm")).toHaveLength(0);
});

test("put back sends its change_id", async ({ page }) => {
  await mount(page, "bin", [bin()], {
    replies: { agent_undo: { ok: { kind: "done", message: "Put back setup.deb", place: "device", change_id: null } } },
  });
  const moved = page.getByRole("region", { name: "Moved by Pikko: undo works for 7 days" });
  await expect(moved.getByText("Moved setup.deb out of Downloads")).toBeVisible();
  await clearCalls(page);
  await moved.getByRole("button", { name: "Put back" }).dblclick();
  expect(await made(page, "agent_undo")).toEqual([{ call: "agent_undo", args: { change_id: CHANGE } }]);
  await expect(page.getByRole("status")).toHaveText("Put back setup.deb");
});

test("restore sends its token, and a refusal is said", async ({ page }) => {
  await mount(page, "bin", [bin()], {
    replies: { bin_restore: { err: "Something with that name is already there." } },
  });
  await clearCalls(page);
  await page.getByRole("listitem").filter({ hasText: "ubuntu.iso" }).getByRole("button", { name: "Restore" }).click();
  expect(await made(page, "bin_restore")).toEqual([{ call: "bin_restore", args: { token: "t-iso" } }]);
  await expect(page.getByRole("status")).toHaveText("Something with that name is already there.");
});

test("names are text, never markup", async ({ page }) => {
  await mount(page, "bin", [
    bin(
      [{ token: "x", name: '<img src="http://example.com/x.png"><b>x</b>', place: "~/<i>y</i>", deleted: "Binned today", goes_in_days: 30 }],
      [{ change_id: CHANGE, summary: "<b>Moved</b> a file", when: "Today" }],
    ),
  ]);
  await expect(page.getByText('<img src="http://example.com/x.png"><b>x</b>')).toBeVisible();
  await expect(page.getByText("<b>Moved</b> a file")).toBeVisible();
  expect(await page.locator("b, i").count()).toBe(0);
  expect(await page.locator('img[src^="http"]').count()).toBe(0);
});

test("an empty Bin says so and offers nothing to empty", async ({ page }) => {
  await mount(page, "bin", [bin([], [])]);
  await expect(page.getByText("The Bin is empty.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Empty Bin" })).toBeDisabled();
  await expect(page.getByRole("region", { name: "Moved by Pikko: undo works for 7 days" })).toHaveCount(0);
});

test("golden: bin", async ({ page }) => {
  await mount(page, "bin", [bin()]);
  await page.setViewportSize({ width: 720, height: 560 });
  await expect(page.getByText("plan.txt")).toBeVisible();
  await page.mouse.move(0, 0);
  await expect(page).toHaveScreenshot("bin.png");
});

test("axe: the Bin window and its question", async ({ page }) => {
  await mount(page, "bin", [bin()], ASKS);
  await expect(page.getByRole("heading", { name: "Bin", level: 1 })).toBeVisible();
  expect(await serious(page)).toEqual([]);
  await page.getByRole("button", { name: "Empty Bin" }).click();
  await expect(page.getByRole("alertdialog")).toBeVisible();
  await page.waitForTimeout(700);
  expect(await serious(page)).toEqual([]);
  await emit(page, bin([], []));
  expect(await serious(page)).toEqual([]);
});
