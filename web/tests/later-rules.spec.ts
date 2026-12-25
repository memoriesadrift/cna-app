// The later Land and Air rules' optional orders by clicks: landing the
// SAS (27.83), the standing choices (15.17, 16.51), a patrol over the
// Tripoli box (41.85) and which new missions each side is offered.
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import type { View } from "../src/types.ts";
import { here, openStart, throughCurtain } from "./helpers.ts";

type Save = {
  modules: Record<string, boolean>;
  air?: { aircraft: Record<string, { squadron: string; facility: string }> };
  pieces: Record<string, Record<string, unknown> & { side: string; kind: string }>;
};

const fixture = (name: string) => {
  const save = JSON.parse(readFileSync(here(`fixtures/${name}.json`), "utf8")) as Save;
  Object.assign(save.modules, { land_rules_2: true, air_rules_2: true });
  return save;
};

async function openSave(page: Page, save: Save) {
  await openStart(page);
  await page.evaluate((json) => window.__cna.load(json), JSON.stringify(save));
  await page.locator("[data-stack]").first().waitFor();
}

const view = (page: Page) => page.evaluate(() => window.__cna.view() as unknown as View);

test("a ship lands the SAS on the coast, and the standing choices hold", async ({ page }) => {
  const save = fixture("raid-rommel");
  const [, like] = Object.entries(save.pieces).find(([, p]) => p.side === "cw" && p.kind === "combat" && (p as { toe?: number }).toe)!;
  save.pieces["unit:cw:sas"] = { ...like, id: "unit:cw:sas", parent: null, attached_to: null, motorised: 0, cp_spent: 0, location: { hex: "E3613" } } as Save["pieces"][string];
  await openSave(page, save);
  const panel = page.getByTestId("land-panel");
  await expect(panel).toContainText("can land");
  const land = panel.locator('[data-order="land-commando"]').first();
  const beach = panel.getByLabel(/^Landing hex for/).first();
  const hex = (await beach.locator("option").first().getAttribute("value"))!;
  await beach.selectOption(hex);
  await land.click();
  await expect.poll(async () => (await view(page)).pieces["unit:cw:sas"].location).toEqual({ hex });
  await expect(page.getByTestId("log-entries")).toContainText(hex);

  await panel.getByTestId("standing-choices").locator("summary").click();
  await panel.getByLabel(/Let guns take/).check();
  await expect.poll(async () => (await view(page)).land2_options?.guns_absorb).toBe(true);
  await panel.getByLabel(/Tell enemy patrols/).selectOption("-2");
  await expect.poll(async () => (await view(page)).land2_options?.report_bias).toBe(-2);
});

test("the Axis patrols over the Tripoli box, and each side sees its own new missions", async ({ page }) => {
  // The front's fighters are far out of range: squadron 1 is based at Tripoli.
  const save = fixture("air-missions");
  for (const plane of Object.values(save.air!.aircraft)) if (plane.squadron === "air:axis:s1") plane.facility = "tripoli";
  await openSave(page, save);
  const kinds = () => page.getByTestId("air-kind").locator("option").evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value));
  expect(await kinds()).toEqual(expect.arrayContaining(["box-cap", "airdrop"]));
  // Without the Logistics Game there are no ports to bomb or points to fly.
  for (const kind of ["bomb-box-port", "supply", "supply-drop", "strafe-pipeline"]) expect(await kinds()).not.toContain(kind);

  const planes = page.getByTestId("air-planes");
  const value = await planes.locator('option[value^="air:axis:s1|"]').first().getAttribute("value");
  await planes.selectOption(value!);
  await page.getByTestId("air-kind").selectOption("box-cap");
  await page.getByTestId("air-box").selectOption("tripoli");
  await page.getByTestId("air-add").click();
  await expect(page.getByTestId("air-sorties")).toContainText("cover over the Tripoli box");
  await page.getByTestId("air-commit").click();
  await throughCurtain(page, "cw");
  expect(await kinds()).not.toContain("box-cap");
});
