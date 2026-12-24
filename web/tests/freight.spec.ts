import { expect, test, type Page } from "@playwright/test";
import { clickHex, openFixture } from "./helpers.ts";
import type { View } from "../src/types.ts";

// The Logistics Game's long haul (54.3x, 55.2x, 56.3x): coastal ships,
// shipping between ports, harbour work and the railway, each used by
// clicks. The fixtures are saves of a computer-played game of seed 7,
// taken where each panel is first offered.

const log = (page: Page) => page.getByTestId("log-entries").locator("li.event");
const panel = (page: Page) => page.getByTestId("freight-panel");

test("a coastal ship loads, unloads, loads again and sails (56.34)", async ({ page }) => {
  await openFixture(page, "logistics-ships");
  const ship = panel(page).locator('[data-ship="a"]');
  await expect(ship).toContainText("in tripoli, empty");
  await ship.locator('[data-order="load-ship"]').click();
  await expect(ship).toContainText("stores 100");
  await ship.locator('[data-order="unload-ship"]').click();
  await expect(ship).toContainText("empty");
  await ship.locator('[data-order="load-ship"]').click();
  await panel(page).getByTestId("ship-port").selectOption("benghazi");
  await ship.locator('[data-order="sail-ship"]').click();
  await expect(ship).toContainText("hexes short of benghazi");
  await expect(log(page).filter({ hasText: /Coastal ship A/ })).toHaveCount(4);
});

test("the Commonwealth ships supplies from port to port (55.14)", async ({ page }) => {
  await openFixture(page, "logistics-shipping");
  await panel(page).getByTestId("ship-from").selectOption("alexandria");
  await panel(page).getByTestId("ship-to").selectOption("mersa-matruh");
  await panel(page).locator('[data-order="ship-supplies"]').click();
  await expect(log(page).filter({ hasText: "100 stores shipped from alexandria to mersa-matruh" })).toHaveCount(1);
});

test("in a logistics game the abstract-supply controls are not offered", async ({ page }) => {
  await openFixture(page, "logistics-harbour");
  await expect(page.getByTestId("phase-controls")).toBeVisible();
  await expect(page.getByTestId("convoy-lanes")).toHaveCount(0);
  await expect(page.locator('[data-order="attach-motorisation"]')).toHaveCount(0);
  await expect(page.getByTestId("organise-hint")).toHaveCount(0);
});

test("engineers clear a level of a blocked harbour and block it again (55.22, 55.26)", async ({ page }) => {
  await openFixture(page, "logistics-harbour");
  await clickHex(page, "C4807");
  const harbour = page.getByTestId("harbour");
  const engineers = await page.evaluate(() => (window.__cna.view() as View).harbour_engineers ?? []);
  // Only engineers are offered, not every unit in the hex.
  const options = await harbour.locator("option").evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value));
  expect(options.length).toBeGreaterThan(0);
  for (const id of options) expect(engineers).toContain(id);
  await harbour.locator('[data-order="clear-port"]').click();
  await expect(log(page).filter({ hasText: /tobruk/i })).toHaveCount(1);
  await harbour.locator('[data-order="block-port"]').click();
  await expect(log(page).filter({ hasText: /tobruk/i })).toHaveCount(2);
});

test("supplies go by rail (54.32)", async ({ page }) => {
  await openFixture(page, "logistics-rail");
  // The base to the railhead is the default; the railhead's dump is full
  // at this moment, so the run goes the other way.
  const from = panel(page).getByTestId("rail-from");
  const to = panel(page).getByTestId("rail-to");
  const railhead = await to.inputValue();
  const base = await from.inputValue();
  await from.selectOption(railhead);
  await to.selectOption(base);
  await panel(page).locator('[data-order="rail-supplies"]').click();
  await expect(log(page).filter({ hasText: /rail/i })).not.toHaveCount(0);
});

test("the month's water run is named for this OpStage (54.34)", async ({ page }) => {
  await openFixture(page, "logistics-rail");
  await panel(page).locator('[data-order="rail-water"]').click();
  await expect(log(page).filter({ hasText: /water/i })).not.toHaveCount(0);
});
