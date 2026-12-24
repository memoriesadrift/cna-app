import { expect, test, type Page } from "@playwright/test";
import { openFixture, shoot } from "./helpers.ts";

// The panels for replacements (20.x), the repair squadrons (22.6, 22.7),
// building (24.5-24.8) and the desert raids (27.91), each used by clicks.
// The fixtures come from cna-game's `panel_fixtures`.

const log = (page: Page) => page.getByTestId("log-entries").locator("li.event");
const shot = async (page: Page, name: string) => {
  if (process.env.CNA_SHOTS) await shoot(page, process.env.CNA_SHOTS, `${name}.png`);
};

/** No log line shows a raw id, a kebab-case name or a JavaScript value. */
async function plain(page: Page) {
  for (const line of await log(page).allInnerTexts()) expect(line).not.toMatch(/undefined|NaN|\[object|\{|unit:|[a-z]+-[a-z]+-[a-z]+:/);
}

test("replacement points are planned from the production charts (20.6)", async ({ page }) => {
  await openFixture(page, "panel-production");
  const panel = page.getByTestId("production-panel");
  await expect(panel).toContainText("Plan for Game-Turn");
  await shot(page, "production-before");
  const row = panel.locator("li").filter({ has: page.locator('[data-order="plan-replacements"]') }).first();
  await row.locator('[data-order="plan-replacements"]').click();
  await expect(log(page).filter({ hasText: /replacement points planned/ })).toHaveCount(1);
  await expect(panel).toContainText("Coming:");
  await expect(panel).toContainText("Commonwealth armoured recce at Cairo, Game-Turn 14");
  await expect(log(page)).toContainText(["planned for Cairo"]);
  await shot(page, "production-after");
  await plain(page);
});

test("a repair squadron moves, towing broken tanks (22.63, 22.65)", async ({ page }) => {
  await openFixture(page, "panel-squadron-move");
  const panel = page.getByTestId("squadron-panel");
  await shot(page, "squadron-before");
  await panel.getByLabel(/tow Pz III H/).fill("2");
  await panel.locator('[data-order="move-squadron"]').click();
  await expect(log(page).filter({ hasText: /moves to .*towing 2 tank points/ })).toHaveCount(1);
  await shot(page, "squadron-after");
  await plain(page);
});

test("a repair squadron tries destroyed tanks (22.62)", async ({ page }) => {
  await openFixture(page, "panel-squadron-repair");
  await page.getByTestId("squadron-panel").locator('[data-order="squadron-repair"]').click();
  await expect(log(page).filter({ hasText: /repairs \d+ of \d+ destroyed Pz III H/ })).toHaveCount(1);
  await shot(page, "squadron-repair");
  await plain(page);
});

test("engineers begin a road and pay its stores (24.5x)", async ({ page }) => {
  await openFixture(page, "panel-works");
  const panel = page.getByTestId("works-panel");
  await shot(page, "works-before");
  const offer = panel.locator('[data-order="start-work"]').filter({ hasText: "Build a road" }).first();
  const text = await offer.innerText();
  await offer.click();
  await expect(panel.locator('[data-order="start-work"]').filter({ hasText: text })).toHaveCount(0);
  await expect(log(page).filter({ hasText: /road/i })).not.toHaveCount(0);
  await expect(log(page).filter({ hasText: /spends stores \d+ on works/ })).toHaveCount(1);
  await shot(page, "works-after");
  await plain(page);
});

test("a raider raids a convoy beside it (27.91)", async ({ page }) => {
  await openFixture(page, "panel-raid");
  const panel = page.getByTestId("raid-panel");
  await shot(page, "raid-before");
  await panel.locator('[data-order="raid"]').first().click();
  await expect(log(page).filter({ hasText: /raiders strike at the convoy/ })).toHaveCount(1);
  await shot(page, "raid-after");
  await plain(page);
});

test("prisoners just taken are moved on until forty are left (28.12, 28.14)", async ({ page }) => {
  await openFixture(page, "panel-shift");
  const panel = page.getByTestId("shift-panel");
  await expect(panel).toContainText("55 prisoner points taken in C3511");
  await panel.locator('[data-order="pass"]').click();
  await expect(panel).toContainText("55 prisoner points");
  await panel.getByLabel("Prisoner points to move").fill("15");
  await panel.locator('[data-order="shift-prisoners"]').click();
  await expect(log(page).filter({ hasText: /moves 15 prisoner points taken in C3511 to / })).toHaveCount(1);
  await shot(page, "shift-after");
  await panel.locator('[data-order="pass"]').click();
  await expect(panel).toHaveCount(0);
  await plain(page);
});
