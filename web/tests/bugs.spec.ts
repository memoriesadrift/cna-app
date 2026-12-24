// Faults found while playing Operation Brevity through for a tutorial,
// against the computer: the fixture is its save just before the assault on
// Halfaya (seed 7, the Commonwealth).
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import type { View } from "../src/types.ts";
import { clickHex, here, openStart } from "./helpers.ts";

const view = (page: Page): Promise<View> => page.evaluate(() => window.__cna.view());
const fixture = () => readFileSync(here("fixtures/brevity-before-assault.json"), "utf8");
const panel = (page: Page) => page.getByTestId("sealed-panel");

async function seal(page: Page, order: string) {
  const before = await page.evaluate(() => window.__cna.orders());
  await page.locator(`[data-order="${order}"]`).click();
  await expect.poll(() => page.evaluate(() => window.__cna.orders())).toBeGreaterThan(before);
}

test("after an assault the defender stands, nothing of the enemy's stays ticked", async ({ page }) => {
  await openStart(page);
  // The player's side travels with a save; the fixture predates that.
  await page.evaluate((json) => window.__cna.load(json), fixture().replace("{", '{"ui_human":"cw",'));
  await page.locator("[data-stack]").first().waitFor();
  await seal(page, "end-segment");
  await panel(page).locator('[data-gun="unit:cw:8-fld"]').check();
  await seal(page, "gun-positions");
  await panel(page).locator('[data-add-fire="unit:cw:8-fld"]').click();
  await seal(page, "barrage");
  for (const unit of ["2-rtr", "4-rtr", "1-dur-lt", "2-sctgds", "3-cldgds", "2-rflbde"]) await panel(page).locator(`[data-add-role="unit:cw:${unit}:close-assault"]`).click();
  // Units with nothing to fight are folded away, not listed among the rest.
  await expect(panel(page).locator(".unit:not(:has(button))")).toHaveCount(0);
  await seal(page, "assign-forces");
  await expect(page.getByTestId("assault-panel")).toBeVisible();
  await clickHex(page, "C3922");
  await expect(page.getByTestId("log-entries")).toContainText("short of the ordered retreat");
  await seal(page, "end-segment");
  // Brevity has no reserves: nothing to release, only the segment to end.
  await expect.poll(async () => (await view(page)).clock.segment).toBe("reserve-release");
  await expect(page.locator('[data-order="release-reserve"]')).toHaveCount(0);
  await seal(page, "end-segment");
  await expect.poll(async () => (await view(page)).clock.segment).toBe("movement");
  await expect(page.getByTestId("move-panel")).not.toContainText("is not cw's");
  const enemy = await page.locator('[data-testid="move-panel"] h2 .n').textContent();
  expect(enemy).not.toBe("3 pieces ticked");
  // The engine's refusals name units, not ids.
  await page.locator('[data-order="pass"]').first().click();
  await expect(page.getByTestId("log-entries").locator("li").last()).toContainText("Illegal");
  await expect(page.getByTestId("log-entries")).not.toContainText("unit:");
});

test("a save keeps the side played against the computer", async ({ page }) => {
  await openStart(page);
  await page.getByTestId("scenario").selectOption("operation-brevity");
  await page.getByTestId("opponent").selectOption("cw");
  await page.getByTestId("seed").fill("7");
  await page.getByTestId("new-game").click();
  await page.locator("[data-stack]").first().waitFor();
  const download = page.waitForEvent("download");
  await page.getByTestId("save").click();
  const file = await (await download).path();
  expect(JSON.parse(readFileSync(file, "utf8")).ui_human).toBe("cw");

  // From the first screen the computer is seated again: no Axis secrets, no curtain.
  await openStart(page);
  await page.getByLabel("Load a save").setInputFiles(file);
  await page.locator("[data-stack]").first().waitFor();
  await expect(page.getByTestId("curtain")).toHaveCount(0);
  const view_ = await view(page);
  expect(view_.to_act).toBe("cw");
});

test("Brevity's map opens on the pieces, close enough to read", async ({ page }) => {
  await openStart(page);
  await page.getByTestId("scenario").selectOption("operation-brevity");
  await page.getByTestId("seed").fill("7");
  await page.getByTestId("new-game").click();
  await page.locator("[data-stack]").first().waitFor();
  await expect.poll(async () => Number(await page.locator("[data-scale]").getAttribute("data-scale"))).toBeGreaterThan(1.2);
});
