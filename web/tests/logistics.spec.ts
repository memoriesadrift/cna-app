import { expect, test } from "@playwright/test";
import { bothSides, clickHex, openFixture, openStart } from "./helpers.ts";
import type { View } from "../src/types.ts";

// The Logistics Game (48.0), unfinished: the start screen's option, the
// supplies in the stack panel, and fuel paid from the hex (49.13-49.16).

test("the start screen offers the Logistics Game, labelled unfinished, for Graziani's Offensive alone", async ({ page }) => {
  await openStart(page);
  await bothSides(page);
  await expect(page.getByTestId("logistics")).not.toBeChecked();
  await page.getByTestId("scenario").selectOption("operation-brevity");
  await expect(page.getByTestId("logistics")).toHaveCount(0);
  await page.getByTestId("scenario").selectOption("grazianis-offensive");
  await page.getByTestId("logistics").check();
  await expect(page.getByTestId("logistics-note")).toContainText("not played yet");
  await page.getByTestId("new-game").click();
  await page.locator("[data-stack]").first().waitFor();
  const found = await page.evaluate(() => {
    const view: View = window.__cna.view();
    return {
      dumps: Object.keys(view.logistics?.dumps ?? {}).length,
      supplyUnits: Object.values(view.pieces).filter((p) => p.kind === "supply-unit").length,
      // Only the side to act's own stocks are in its view (3.61).
      enemy: Object.keys(view.logistics?.held ?? {}).filter((id) => view.pieces[id]?.side !== view.to_act).length,
    };
  });
  expect(found.dumps).toBeGreaterThan(0);
  expect(found.supplyUnits).toBe(0);
  expect(found.enemy).toBe(0);
});

test("a unit's supplies show in its stack, and a move quotes and pays its fuel", async ({ page }) => {
  await openFixture(page, "logistics-movement");
  // A stack of the side to act whose move burns fuel.
  const hex = await page.evaluate(() => {
    const view: View = window.__cna.view();
    for (const [id, lot] of Object.entries(view.logistics?.lots ?? {})) {
      const p = view.pieces[id];
      if (p?.side === view.to_act && typeof p.location === "object" && "hex" in p.location && (lot.cargo?.fuel ?? 0) > 0) return p.location.hex;
    }
    return null;
  });
  expect(hex).not.toBeNull();
  await clickHex(page, hex!);
  await expect(page.getByTestId("supplies").first()).toContainText(/carried: ammo \d+ · fuel \d+/);
  await expect(page.getByTestId("fuel-owed")).toContainText("fuel");
  await expect(page.getByTestId("fuel")).toContainText("49.13");
  const target = await page.locator("polygon.reach").first().getAttribute("data-hex");
  await page.locator(`polygon.hex[data-hex="${target}"]`).click();
  await expect(page.getByTestId("log-entries").locator("li.event").filter({ hasText: /draws \d+ fuel from / }).first()).toBeVisible();
});
