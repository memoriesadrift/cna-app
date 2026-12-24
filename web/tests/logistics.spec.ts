import { expect, test } from "@playwright/test";
import { bothSides, clickHex, openFixture, openStart } from "./helpers.ts";
import type { View } from "../src/types.ts";

// The Logistics Game (48.0), unfinished: the start screen's option, the
// supplies in the stack panel, and fuel paid from the hex (49.13-49.16).

test("the Air Game and the Logistics Game cannot both be ticked", async ({ page }) => {
  await openStart(page);
  const air = page.getByTestId("air-game");
  const logistics = page.getByTestId("logistics");
  await logistics.check();
  await expect(air).toBeDisabled();
  await expect(page.getByTestId("start")).toContainText("Not yet playable with the Logistics Game.");
  await logistics.uncheck();
  await air.check();
  await expect(logistics).toBeDisabled();
  await expect(page.getByTestId("start")).toContainText("Not yet playable with the Air Game.");
});

test("the start screen offers the Logistics Game, labelled unfinished, wherever it can be played", async ({ page }) => {
  await openStart(page);
  await bothSides(page);
  await expect(page.getByTestId("logistics")).not.toBeChecked();
  await page.getByTestId("scenario").selectOption("operation-crusader");
  await expect(page.getByTestId("logistics")).toHaveCount(1);
  // The training scenario has its own sequence of play and no logistics set-up.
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

test("phase C: trucks leave a unit as a convoy, and a dummy dump is laid out (53.11, 54.11)", async ({ page }) => {
  await openFixture(page, "logistics-organisation");
  // A unit of the side to act with a truck point to spare, and no dump with it.
  const found = await page.evaluate(() => {
    const view: View = window.__cna.view();
    const dumpHexes = new Set(Object.values(view.pieces).flatMap((p) => ((p.kind === "dump" || p.kind === "dummy-dump") && typeof p.location === "object" && "hex" in p.location ? [p.location.hex] : [])));
    for (const [id, lot] of Object.entries(view.logistics?.lots ?? {})) {
      const p = view.pieces[id];
      if (p?.side === view.to_act && p.kind === "combat" && typeof p.location === "object" && "hex" in p.location && !dumpHexes.has(p.location.hex)) {
        const k = (["light", "medium", "heavy"] as const).find((k) => (lot.trucks[k] ?? 0) > 0);
        if (k) return { id, hex: p.location.hex, k };
      }
    }
    return null;
  });
  expect(found).not.toBeNull();
  await clickHex(page, found!.hex);
  const panel = page.getByTestId("logistics-panel");
  await panel.getByTestId("detach-from").selectOption(found!.id);
  await panel.getByTestId(`detach-${found!.k}`).fill("1");
  await panel.locator('[data-order="detach-trucks"]').click();
  const log = page.getByTestId("log-entries").locator("li.event");
  await expect(log.filter({ hasText: /truck points pass from / })).toHaveCount(1);
  await expect(panel.getByTestId("attach-convoy")).toBeVisible();
  await panel.getByTestId("build-dummy").check();
  await panel.locator('[data-order="build-dump"]').click();
  await expect(log.filter({ hasText: `A dump is laid out in ${found!.hex}.` })).toHaveCount(1);
});

test("set-up: the starting load of a unit's trucks may be chosen (59.45)", async ({ page }) => {
  await openStart(page);
  await bothSides(page);
  await page.getByTestId("scenario").selectOption("grazianis-offensive");
  await page.getByTestId("logistics").check();
  await page.getByTestId("new-game").click();
  await page.locator("[data-stack]").first().waitFor();
  const hex = await page.evaluate(() => {
    const view: View = window.__cna.view();
    for (const id of Object.keys(view.logistics?.lots ?? {})) {
      const p = view.pieces[id];
      if (p?.side === view.to_act && p.kind === "combat" && typeof p.location === "object" && "hex" in p.location) return p.location.hex;
    }
    return null;
  });
  expect(hex).not.toBeNull();
  await clickHex(page, hex!);
  const panel = page.getByTestId("logistics-panel");
  for (const kind of ["fuel", "ammo", "stores", "water"]) await panel.getByTestId(`load-${kind}`).fill(kind === "water" ? "5" : "0");
  await panel.locator('[data-order="load-trucks"]').click();
  await expect(page.getByTestId("log-entries").locator("li.event").filter({ hasText: /trucks are loaded: water 5/ })).toHaveCount(1);
});

test("phase C: units may be allowed half rations (51.23)", async ({ page }) => {
  await openFixture(page, "logistics-organisation");
  const hex = await page.evaluate(() => {
    const view: View = window.__cna.view();
    const p = Object.values(view.pieces).find((p) => p.side === view.to_act && p.kind === "combat" && typeof p.location === "object" && "hex" in p.location);
    return p && typeof p.location === "object" && "hex" in p.location ? p.location.hex : null;
  });
  expect(hex).not.toBeNull();
  await clickHex(page, hex!);
  await page.getByTestId("logistics-panel").locator('[data-order="set-rations"]').click();
  await expect(page.getByTestId("log-entries").locator("li.event").filter({ hasText: /takes half rations when short/ }).first()).toBeVisible();
});

test("another scenario starts a logistics game with its own dumps (59.5)", async ({ page }) => {
  await openStart(page);
  await bothSides(page);
  await page.getByTestId("scenario").selectOption("operation-crusader");
  await page.getByTestId("logistics").check();
  await page.getByTestId("new-game").click();
  await page.locator("[data-stack]").first().waitFor();
  const dumps = await page.evaluate(() => Object.keys((window.__cna.view() as View).logistics?.dumps ?? {}).length);
  expect(dumps).toBeGreaterThan(0);
});
