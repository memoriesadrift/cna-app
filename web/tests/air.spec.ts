// The unfinished Air Game (`air_game`): its checkbox on the start screen,
// the air set-up, and a Land Support Air Phase committed by clicks.
import { expect, test, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";
import type { View } from "../src/types.ts";
import { tickExactly } from "./drive.ts";
import { bothSides, clickHex, here, openFixture, openStart, throughCurtain } from "./helpers.ts";

test("the Air Game is offered where a scenario has an air set-up", async ({ page }) => {
  await openStart(page);
  const box = page.getByTestId("air-game");
  await expect(box).toBeEnabled();
  await page.getByTestId("scenario").selectOption("operation-brevity");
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

// Real scenarios with German bombers across the sea (43.1).
for (const scenario of ["rommels-arrival", "operation-crusader", "the-last-chance"]) {
  test(`${scenario} opens with the Air Game on`, async ({ page }) => {
    await openStart(page);
    await bothSides(page);
    await page.getByTestId("scenario").selectOption(scenario);
    await page.getByTestId("air-game").check();
    await page.getByTestId("new-game").click();
    const panel = page.getByTestId("air-panel");
    await expect(panel).toContainText("Air Game (unfinished) · Axis");
    await expect(panel.locator("li[data-squadron]").first()).toBeVisible();
    await expect(panel.locator('li[data-squadron^="air:cw:"]')).toHaveCount(0);
  });
}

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
  let turnedBack = false;
  // Interception and scramble, then whether to fight: each side in turn.
  for (const [button, side] of [
    ["air-respond", "axis"],
    ["air-respond", "cw"],
    ["air-engage", "axis"],
    ["air-engage", "cw"],
  ] as const) {
    if ((await page.getByTestId("curtain").count()) > 0) await throughCurtain(page, side);
    await expect(panel).toContainText(side === "cw" ? "Commonwealth" : "Axis");
    if (button === "air-respond" && side === "cw") {
      // A scramble to the raid's hex, squadron by squadron until the
      // engine takes one (range, readiness).
      const up = panel.getByTestId("air-scramble");
      const to = panel.getByLabel("Scramble to");
      const ups = await up.locator("option").evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value).filter(Boolean));
      const hex = (await to.locator("option").nth(1).getAttribute("value"))!;
      let gone = false;
      for (const squadron of ups) {
        await up.selectOption(squadron);
        await to.selectOption(hex);
        await page.getByTestId(button).click();
        if ((await toAct()) !== "cw") {
          gone = true;
          break;
        }
      }
      expect(gone, "a scramble was accepted").toBe(true);
      continue;
    }
    if (button === "air-engage") await expect(page.getByTestId("air-cancel-warning")).toContainText("45.14");
    if (button === "air-engage" && side === "axis") {
      const fight = panel.getByLabel(/^Fight over/);
      if ((await fight.count()) > 0) await fight.first().check();
      const back = panel.getByLabel(/^Turn back/).first();
      if ((await back.count()) > 0) {
        await back.check();
        turnedBack = true;
      }
    }
    await page.getByTestId(button).click();
  }
  // A mission asked to turn back did or was refused; either way it is told.
  if (turnedBack) await expect(page.getByTestId("log-entries")).toContainText(/abort/);
  await expect(page.getByTestId("air-layer")).toBeAttached();
});

// The controls below start from the missions fixture, bent in the page to
// the moment each needs; the engine still judges every order.
type Save = {
  clock: { phase: string; segment: string | null };
  pending: unknown;
  pieces: Record<string, Record<string, unknown> & { side: string; kind: string; toe?: number; location: { hex?: string } }>;
  air: {
    facilities: Record<string, { side: string; name: string; at: { hex?: string }; kind: string; level: number }>;
    aircraft?: Record<string, { type_id: string; squadron: string; facility: string; refitted: boolean; fuelled: boolean; armed: boolean }>;
    roads_cut?: string[];
    rail_cut?: string[];
  };
};

const fixture = () => JSON.parse(readFileSync(here("fixtures/air-missions.json"), "utf8")) as Save;

async function openSave(page: Page, save: Save) {
  await openStart(page);
  await page.evaluate((json) => window.__cna.load(json), JSON.stringify(save));
  await page.locator("[data-stack]").first().waitFor();
}

const view = (page: Page) => page.evaluate(() => window.__cna.view() as unknown as View);

/** An Axis infantry battalion on the map, found by the engine's own id. */
const battalion = (save: Save) =>
  Object.entries(save.pieces).find(([id, p]) => p.side === "axis" && p.kind === "combat" && p.location.hex && /inf|fant|ccnn|bn/i.test(id))!;

test("fighter tactics and a ground crew's orders are given without spending the step", async ({ page }) => {
  await openFixture(page, "air-missions");
  await page.getByTestId("air-tactics").locator("summary").click();
  await page.getByTestId("air-surplus").selectOption("spread");
  await page.getByTestId("air-screened").selectOption("leave");
  expect((await view(page)).air!.tactics!.axis).toEqual({ surplus: "spread", screened: "leave" });
  const crews = page.getByTestId("air-crews");
  await crews.locator("summary").click();
  const crew = crews.locator("li[data-sgsu]").first();
  await crew.getByRole("button", { name: "Hold" }).click();
  await expect(crew).toContainText("holds where it is");
  await page.getByTestId("air-reinforcements").locator("summary").click();
  await page.getByTestId("air-arrival-base").selectOption("tripoli");
  await expect.poll(async () => (await view(page)).air!.arrival_base?.axis).toBe("tripoli");
  await page.getByTestId("air-flak").locator("summary").click();
  await page.getByTestId("air-flak-reserve").fill("15");
  await page.getByTestId("air-flak-reserve").blur();
  await expect.poll(async () => (await view(page)).air!.flak_reserve?.axis).toBe(15);
  expect((await view(page)).to_act).toBe("axis");
});

test("a pilot moves between squadrons", async ({ page }) => {
  await openFixture(page, "air-missions");
  const total = async () => (await view(page)).air!.squadrons.map((s) => [s.id, Object.values(s.pilots).reduce((a, b) => a + b, 0)] as const);
  const before = Object.fromEntries(await total());
  const panel = page.getByTestId("air-pilots");
  await panel.locator("summary").click();
  const ids = await panel.getByLabel("Pilot from").locator("option").evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value).filter(Boolean));
  const from = ids.find((id) => before[id] > 0)!;
  const to = ids.find((id) => id !== from)!;
  await panel.getByLabel("Pilot from").selectOption(from);
  await panel.getByLabel("Pilot to").selectOption(to);
  await panel.getByRole("button", { name: "Move the best pilot" }).click();
  await expect.poll(async () => Object.fromEntries(await total())[from]).toBe(before[from] - 1);
});

test("a ground crew drives in the truck convoy phase", async ({ page }) => {
  const save = fixture();
  save.clock.phase = "truck-convoy";
  save.pending = null;
  await openSave(page, save);
  const ground = page.getByTestId("air-ground");
  const crews = (await view(page)).air!.sgsus.filter((g) => g.side === "axis" && g.hex);
  // A neighbour of each crew's hex, until the engine lets one drive there.
  let moved = false;
  for (const crew of crews.slice(0, 6)) {
    const sheet = crew.hex![0];
    const row = Number(crew.hex!.slice(1, 3));
    const col = Number(crew.hex!.slice(3));
    for (const step of [-1, 1]) {
      const to = `${sheet}${String(row).padStart(2, "0")}${String(col + step).padStart(2, "0")}`;
      await ground.getByLabel("Ground crew").selectOption(crew.id);
      await page.getByLabel("Go to hex").fill(to);
      await page.getByLabel("Go to hex").press("Enter");
      await ground.getByRole("button", { name: `Drive to ${to}` }).click();
      moved = (await view(page)).air!.sgsus.some((g) => g.id === crew.id && g.hex === to);
      if (moved) break;
    }
    if (moved) break;
  }
  expect(moved).toBe(true);
});

test("raiders attack an air facility", async ({ page }) => {
  const save = fixture();
  save.clock.phase = "movement-combat";
  save.clock.segment = "movement";
  save.pending = null;
  // A field no combat unit guards.
  const guarded = new Set(Object.values(save.pieces).flatMap((p) => (p.side === "cw" && p.kind === "combat" ? [p.location.hex] : [])));
  const [id, field] = Object.entries(save.air.facilities).find(([, f]) => f.side === "cw" && f.kind === "airfield" && f.at.hex && !guarded.has(f.at.hex) && !/^E36|^E37/.test(f.at.hex))!;
  const [, like] = battalion(save);
  save.pieces["raider:axis:1"] = { ...like, id: "raider:axis:1", kind: "raider", location: { hex: field.at.hex }, cp_spent: 0, toe: 1 };
  await openSave(page, save);
  const ground = page.getByTestId("air-ground");
  await ground.getByLabel("Raiders").selectOption("raider:axis:1");
  await ground.getByLabel("Facility raided").selectOption(id);
  await ground.getByRole("button", { name: "Raid" }).click();
  await expect(page.getByTestId("log-entries")).toContainText("raiders attack air facility");
});

for (const what of ["road", "railway"] as const) {
  test(`a bombed ${what} is rebuilt`, async ({ page }) => {
    const save = fixture();
    save.clock.phase = "organisation";
    delete (save.clock as { half?: string }).half;
    save.pending = null;
    await openSave(page, save);
    // An engineer for the railway; any strong battalion for the road.
    const builder = await page.evaluate((rail) => {
      const v = window.__cna.view();
      const pieces = Object.entries(v.pieces as Record<string, { side: string; kind: string; toe?: number; location: { hex?: string } }>);
      return pieces
        .filter(([id, p]) => p.side === "axis" && p.location.hex && (rail ? /eng|genio|pioneer/i.test(id) : p.kind === "combat" && (p.toe ?? 0) >= 3))
        .map(([id, p]) => [id, p.location.hex!] as const);
    }, what === "railway");
    let built = false;
    for (const [id, hex] of builder.slice(0, 12)) {
      const bent = fixture();
      bent.clock.phase = "organisation";
      delete (bent.clock as { half?: string }).half;
      bent.pending = null;
      if (what === "road") bent.air.roads_cut = [hex];
      else bent.air.rail_cut = [hex];
      await openSave(page, bent);
      await clickHex(page, hex);
      const tick = page.getByTestId("stack-panel").locator(`li[data-unit="${id}"] input.tick`);
      if ((await tick.count()) === 0) continue;
      await tickExactly(page, [id]);
      await page.locator(`[data-order="repair-${what}"]`).click();
      built = (await page.getByTestId("project").count()) > 0;
      if (built) break;
    }
    expect(built).toBe(true);
  });
}

test("infantry are flown from field to field", async ({ page }) => {
  const save = fixture();
  const fields = Object.entries(save.air.facilities).filter(([, f]) => f.side === "axis" && f.kind === "airfield" && f.at.hex);
  const [unit, piece] = battalion(save);
  piece.toe = 1;
  // At the field the transports take off from, whichever that is.
  await openSave(page, save);
  // Transports at a field on the map, made ready.
  const planes = Object.values(save.air.aircraft!).filter((a) => a.type_id === "aircraft:it:s-m-81-pipistrello" && save.air.facilities[a.facility].at.hex);
  for (const a of planes) a.refitted = a.fuelled = a.armed = true;
  const from = { squadron: planes[0].squadron, type: planes[0].type_id, facility: planes[0].facility };
  const ready = planes.filter((a) => a.squadron === from.squadron && a.facility === from.facility).length;
  piece.location = { hex: save.air.facilities[from.facility].at.hex };
  await openSave(page, save);
  await page.getByTestId("air-planes").selectOption(`${from.squadron}|${from.type}|${from.facility}`);
  await page.getByTestId("air-kind").selectOption("transport");
  await page.getByTestId("air-count").fill(String(Math.min(ready, 9)));
  await page.getByTestId("air-unit").selectOption(unit);
  const to = fields.filter(([id]) => id !== from.facility);
  let sent = false;
  for (const [id] of to) {
    await page.getByTestId("air-facility").selectOption(id);
    await page.getByTestId("air-add").click();
    await page.getByTestId("air-commit").click();
    if ((await view(page)).to_act === "cw") {
      sent = true;
      break;
    }
    await page.getByTestId("air-sorties").getByRole("button", { name: "Remove" }).click();
  }
  expect(sent).toBe(true);
});

test("the new bomb targets can be committed", async ({ page }) => {
  await openFixture(page, "air-missions");
  const bombers = await page.getByTestId("air-planes").locator("option").filter({ hasText: "S.M. 79" }).evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value));
  const kinds = [
    ["bomb-port", "E3613"],
    ["bomb-road", "D3714"],
    ["bomb-railway", "D3714"],
    ["bomb-flak", "D3714"],
    ["bomb-mine", "E3613"],
  ] as const;
  for (const [kind, hex] of kinds) {
    await page.getByTestId("air-planes").selectOption(bombers[0]);
    await page.getByTestId("air-count").fill("6");
    await page.getByTestId("air-kind").selectOption(kind);
    await page.getByTestId("air-hex").fill(hex);
    await page.getByTestId("air-add").click();
  }
  await expect(page.getByTestId("air-sorties").locator("li")).toHaveCount(kinds.length);
  await expect(page.getByTestId("air-sorties")).toContainText("bomb railway at D3714");
});

test("the strategic stage: a squadron held, a lane reconnoitred, the convoy stage answered", async ({ page }) => {
  await openFixture(page, "air-missions");
  const save = await page.evaluate(() => JSON.parse(window.__cna.save()) as Save & { air: { convoys?: unknown[] } });
  save.pending = { air: { step: "strategic", waiting: ["cw", "axis"] } } as never;
  save.air.convoys = [{ lane: 2, supply: 3, depots: 3, motorisation: 0 }];
  await openSave(page, save);
  const panel = page.getByTestId("air-panel");
  await expect(panel).toContainText("Strategic air planning");

  const planes = page.getByTestId("air-planes");
  const sunderlands = await planes.locator("option").filter({ hasText: "Sunderland" }).evaluateAll((os) => os.map((o) => (o as HTMLOptionElement).value));
  let sent = false;
  for (const value of sunderlands) {
    await planes.selectOption(value);
    await page.getByTestId("air-lane").selectOption("2");
    await page.getByTestId("air-add").click();
    await expect(page.getByTestId("air-sorties")).toContainText("reconnoitre convoy lane 2");
    await page.getByTestId("air-plan").click();
    if ((await page.evaluate(() => window.__cna.view().to_act)) === "axis") {
      sent = true;
      break;
    }
    await page.getByTestId("air-sorties").getByRole("button", { name: "Remove" }).click();
  }
  expect(sent, "a reconnaissance was accepted").toBe(true);

  await throughCurtain(page, "axis");
  await expect(panel.locator('[data-testid="air-held"] li').first()).toContainText("Axis squadron");
  await page.getByTestId("air-pass").click();
  // The convoy stage asks the Axis first: no curtain between.
  await expect(page.getByTestId("air-convoys")).toContainText("Sicily to Tripoli");
  await page.getByTestId("air-pass").click();
  await throughCurtain(page, "cw");
  await expect(page.getByTestId("air-convoys")).toContainText("Found:");
  await page.getByTestId("air-pass").click();
  await expect(panel).toBeHidden();
});

// The two unfinished games together (33.0, 48.0).
test("both can be ticked, and air supply comes from the Logistics stocks", async ({ page }) => {
  await openStart(page);
  await bothSides(page);
  const air = page.getByTestId("air-game");
  const logistics = page.getByTestId("logistics");
  await logistics.check();
  await air.check();
  await expect(logistics).toBeChecked();
  await expect(page.getByTestId("start")).toContainText("draw on its dumps and convoys");
  await page.getByTestId("new-game").click();
  const panel = page.getByTestId("air-panel");
  await expect(panel).toContainText("Air Game (unfinished) · Axis");
  const stocks = page.getByTestId("air-stocks");
  await stocks.locator("summary").click();
  await expect(stocks.locator("li[data-stock]").filter({ hasText: /Fuel \d+, Ammunition \d+/ }).first()).toBeVisible();
  const listed = await stocks.locator("li[data-stock]").evaluateAll((ls) => ls.map((l) => l.getAttribute("data-stock")!));
  const found = await page.evaluate((listed) => {
    const view: View = window.__cna.view();
    return {
      theirs: view.air!.facilities.filter((f) => f.side !== "axis" && listed.includes(f.id)).length,
      supplyUnits: Object.values(view.pieces).filter((p) => p.kind === "supply-unit").length,
      depots: view.air!.depots.length,
    };
  }, listed);
  // The panel lists the side's own only (hot-seat views hold both; a
  // seated player's view is filtered by the engine), and §47 is off.
  expect(found.theirs).toBe(0);
  expect(found.supplyUnits).toBe(0);
  expect(found.depots).toBe(0);
});
