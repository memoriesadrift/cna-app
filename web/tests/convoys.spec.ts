import { expect, test } from "@playwright/test";
import { openFixture } from "./helpers.ts";

// The Logistics Game's cargo plan (56.2): a new game of seed 7, set up by
// the computer and saved where the Axis is first asked for it.
test("the Axis plans its convoys from the staff's suggestion (56.2)", async ({ page }) => {
  await openFixture(page, "logistics-convoys");
  const plan = page.getByTestId("convoy-plan");
  await expect(page.getByTestId("convoy-tons")).toHaveText(/^\d+$/);
  await expect(plan.locator("[data-shipment]").first()).toBeVisible();
  await plan.locator('[data-order="plan-convoys"]').click();
  await expect(page.getByTestId("log-entries").locator("li.event").filter({ hasText: /has planned its Game-Turn \d+ convoys/ })).toHaveCount(1);
});

// Rommel's Arrival of seed 7, saved as the Axis is first asked to plan.
test("the Axis orders trucks two Game-Turns ahead (20.6)", async ({ page }) => {
  await openFixture(page, "logistics-trucks");
  await page.getByLabel("order medium trucks").fill("6");
  await page.getByLabel("order medium trucks").blur();
  await page.locator('[data-order="schedule-trucks"]').click();
  await expect(page.getByTestId("log-entries").locator("li.event").filter({ hasText: /orders 6 medium truck points to sail in Game-Turn 28|orders .*6.* to sail in Game-Turn 28/ })).toHaveCount(1);
  // Game-Turn 27 sails first; then the plan for 28 carries them.
  await page.locator('[data-order="plan-convoys"]').click();
  await expect(page.getByTestId("trucks-due")).toContainText("6 medium");
  await page.locator('[data-order="plan-convoys"]').click();
  await expect(page.getByTestId("log-entries").locator("li.event").filter({ hasText: /has planned its Game-Turn 28 convoys/ })).toHaveCount(1);
});
