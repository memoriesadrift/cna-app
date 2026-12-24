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
