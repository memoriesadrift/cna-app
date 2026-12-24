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
  // The long-ranged bombers reach the front from anywhere.
  const bombers = await planes.locator("option").filter({ hasText: "S.M. 79" }).evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value));
  options.splice(0, options.length, ...bombers);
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

test("a raid in the air is answered by both sides before it lands", async ({ page }) => {
  test.setTimeout(180_000);
  await openFixture(page, "air-missions");
  const panel = page.getByTestId("air-panel");
  const toAct = () => page.evaluate(() => window.__cna.view().to_act);
  // Raids on Commonwealth hexes, plane by plane, until one can fly.
  const targets = await page.evaluate(() =>
    [...new Set(Object.values(window.__cna.view().pieces as Record<string, { side: string; kind: string; location: Record<string, unknown> }>).flatMap((p) => (p.side === "cw" && p.kind === "combat" && "hex" in p.location ? [String(p.location.hex)] : [])))].slice(0, 8),
  );
  const planes = page.getByTestId("air-planes");
  const options = await planes.locator("option").evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value).filter(Boolean));
  let sent = false;
  search: for (const value of options) {
    await planes.selectOption(value);
    await page.getByTestId("air-kind").selectOption("bomb-troops");
    for (const hex of targets) {
      await page.getByTestId("air-hex").fill(hex);
      await page.getByTestId("air-add").click();
      await page.getByTestId("air-commit").click();
      if ((await toAct()) === "cw") {
        sent = true;
        break search;
      }
      await page.getByTestId("air-sorties").getByRole("button", { name: "Remove" }).click();
    }
  }
  expect(sent).toBe(true);

  await throughCurtain(page, "cw");
  await page.getByTestId("air-pass").click();
  // Interception and scramble, then whether to fight: each side in turn.
  for (const [button, side] of [
    ["air-respond", "axis"],
    ["air-respond", "cw"],
    ["air-engage", "axis"],
    ["air-engage", "cw"],
  ] as const) {
    if ((await page.getByTestId("curtain").count()) > 0) await throughCurtain(page, side);
    await expect(panel).toContainText(side === "cw" ? "Commonwealth" : "Axis");
    await page.getByTestId(button).click();
  }
  await expect(page.getByTestId("log-entries")).toContainText("bombs troops");
  await expect(page.getByTestId("air-layer")).toBeAttached();
});
