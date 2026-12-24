import { expect, test, type Page } from "@playwright/test";
import { clickHex, openStart } from "./helpers.ts";

// Operation Brevity, the one-page training scenario: set-up, a move, the
// reinforcements and the victory report, by clicks alone.

const AXIS: [string, string][] = [
  ["unit:de:ii-5-pz-bn", "C4020"],
  ["unit:de:3-aufkl-bn", "C4020"],
  ["unit:de:33-aufkl-bn", "C4021"],
  ["unit:it:57th-artillery-regt", "C4021"],
  ["unit:de:15-krad-bn", "C3922"],
  ["unit:de:i-75-arty-bn", "C3922"],
  ["unit:it:ii-20-infantry-bn", "C3922"],
  ["unit:it:i-62-bn", "C4321"],
];

const view = (page: Page) => page.evaluate(() => window.__cna.view());

async function start(page: Page, opponent: "both" | "cw") {
  await openStart(page);
  await page.getByTestId("scenario").selectOption({ label: "Operation Brevity" });
  await page.getByTestId("opponent").selectOption(opponent);
  await page.getByTestId("seed").fill("7");
  await page.getByTestId("new-game").click();
  await page.locator("[data-stack]").first().waitFor();
}

async function dropCurtain(page: Page) {
  const curtain = page.getByTestId("curtain");
  if ((await curtain.count()) > 0) await curtain.click();
}

async function place(page: Page, side: "axis" | "cw", piece: string, hex: string) {
  const button = page.locator(`[data-where="tray-${side}"] [data-unit="${piece}"]`);
  if ((await button.getAttribute("aria-pressed")) !== "true") await button.click();
  await expect(page.locator(`polygon.placement[data-hex="${hex}"]`)).toBeAttached();
  await clickHex(page, hex);
  await expect.poll(async () => (await view(page)).pieces[piece].location).toEqual({ hex });
}

/** Ends the segment or passes until `done` says so. */
async function passUntil(page: Page, done: (v: Awaited<ReturnType<typeof view>>) => boolean) {
  for (let i = 0; i < 80; i++) {
    await dropCurtain(page);
    if (done(await view(page))) return;
    // Pass ends the phasing side's movement and combat altogether.
    const pass = page.locator('[data-order="pass"]').first();
    const button = (await pass.count()) > 0 ? pass : page.locator('[data-order="end-segment"]');
    const before = await page.evaluate(() => window.__cna.orders());
    await button.click();
    await expect.poll(() => page.evaluate(() => window.__cna.orders())).toBeGreaterThan(before);
  }
  throw new Error("the game did not get there");
}

test("Brevity, hot-seat: set-up, a move, the reinforcements and the result", async ({ page }) => {
  test.setTimeout(240_000);
  await start(page, "both");
  await expect(page.locator("header.topbar .title")).toHaveText("Operation Brevity");
  await expect(page.getByTestId("setup")).toContainText("Set-up · Axis 8 to place");
  for (const [piece, hex] of AXIS) await place(page, "axis", piece, hex);
  await dropCurtain(page);
  await place(page, "cw", "unit:cw:2-3-aus-at", "C3824");
  await dropCurtain(page);
  await expect(page.getByTestId("to-act")).toHaveText("Commonwealth to act");
  await page.screenshot({ path: test.info().outputPath("set-up.png") });

  // One move by clicks: a stack of the brigade one hex north.
  await clickHex(page, "C3521");
  await clickHex(page, "C3621");
  await expect.poll(async () => (await view(page)).pieces["unit:cw:11-hus"].location).toEqual({ hex: "C3621" });
  await page.screenshot({ path: test.info().outputPath("moved.png") });

  await passUntil(page, (v) => !!v.pending && "place-arrivals" in v.pending);
  await expect(page.getByTestId("setup")).toContainText("Reinforcements · Axis 2 to place");
  await page.screenshot({ path: test.info().outputPath("arrivals.png") });
  await place(page, "axis", "unit:de:i-8-pz-bn", "C3714");
  await place(page, "axis", "unit:de:33-pzjg-bn", "C3814");

  await passUntil(page, (v) => v.over !== null);
  const dialog = page.getByTestId("end-dialog");
  await expect(dialog).toBeVisible();
  await expect(dialog.locator('[data-level="axis"]')).toContainText("Victory");
  await expect(dialog.getByTestId("scored").locator("tbody tr")).toHaveCount(4);
  await page.screenshot({ path: test.info().outputPath("result.png") });
});

test("Brevity against the computer: it sets the Axis up and the game begins", async ({ page }) => {
  await start(page, "cw");
  await expect(page.getByTestId("setup")).toContainText("Commonwealth 1 to place");
  await place(page, "cw", "unit:cw:2-3-aus-at", "C3824");
  await expect(page.getByTestId("to-act")).toHaveText("Commonwealth to act");
  const v = await view(page);
  expect(v.pending).toBeNull();
});
