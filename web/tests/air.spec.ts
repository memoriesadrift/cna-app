// The unfinished Air Game (`air_game`): its checkbox on the start screen,
// the air set-up, and a Land Support Air Phase committed by clicks.
import { expect, test } from "@playwright/test";
import { bothSides, openFixture, openStart, throughCurtain } from "./helpers.ts";

test("the Air Game is offered for Graziani's Offensive alone", async ({ page }) => {
  await openStart(page);
  const box = page.getByTestId("air-game");
  await expect(box).toBeEnabled();
  await page.getByTestId("scenario").selectOption("operation-crusader");
  await expect(box).toBeDisabled();
});

test("a new game with it on lays out the air set-up", async ({ page }) => {
  await openStart(page);
  await bothSides(page);
  await page.getByTestId("air-game").check();
  await page.getByTestId("new-game").click();
  const panel = page.getByTestId("air-panel");
  await expect(panel).toContainText("Air Game (unfinished) · Axis");
  await expect(panel.locator("li[data-squadron]").first()).toBeVisible();
  await expect(panel.locator('li[data-squadron^="air:cw:"]')).toHaveCount(0);
});

test("each side commits its missions behind the curtain", async ({ page }) => {
  await openFixture(page, "air-missions");
  const panel = page.getByTestId("air-panel");
  await expect(panel).toContainText("Land Support Air Phase");
  const first = await page.evaluate(() => window.__cna.view().to_act);
  expect(first).toBe("axis");

  // A transfer to Tripoli, far behind the front.
  const planes = page.getByTestId("air-planes");
  const options = await planes.locator("option").evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value).filter(Boolean));
  let sent = false;
  for (const value of options) {
    await planes.selectOption(value);
    await page.getByTestId("air-facility").selectOption("tripoli");
    await page.getByTestId("air-add").click();
    await page.getByTestId("air-commit").click();
    if ((await page.evaluate(() => window.__cna.view().to_act)) === "cw") {
      sent = true;
      break;
    }
    // Out of range from there: take it back and try the next.
    await page.getByTestId("air-sorties").getByRole("button", { name: "Remove" }).click();
  }
  expect(sent).toBe(true);

  await throughCurtain(page, "cw");
  await expect(panel).toContainText("Commonwealth");
  await expect(page.getByTestId("air-sorties").locator("li")).toHaveCount(0);
  await expect(panel.locator('li[data-squadron^="air:axis:"]')).toHaveCount(0);
  await page.getByTestId("air-pass").click();
  await expect(page.getByTestId("log-entries")).toContainText("transfer");
});
