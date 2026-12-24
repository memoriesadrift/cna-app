import { describe, expect, it } from "vitest";
import { formatAirEvent, missionWords, squadronName } from "./air";

describe("the Air Game's words", () => {
  it("names a squadron by side and number", () => {
    expect(squadronName("air:axis:s12")).toBe("Axis squadron 12");
  });
  it("words a mission by its target", () => {
    expect(missionWords({ bomb: { target: { facility: { facility: "B5504" } } } })).toBe("bomb facility at B5504");
    expect(missionWords({ recon: { hex: "C4021" } })).toBe("reconnoitre C4021");
  });
  it("says what a raid did", () => {
    const line = formatAirEvent({ bombed: { side: "cw", hex: "C4021", target: "troops", points: 40, reading: 34, result: "2" } });
    expect(line).toContain("troops at C4021");
    expect(line).toContain("dice 34");
  });
});

describe("the Air Game's later orders and events", () => {
  it("words the new missions", () => {
    expect(missionWords({ cap: { hex: "C4807", offensive: true } })).toBe("offensive patrol over C4807");
    expect(missionWords({ "flak-suppression": { hex: "C4807" } })).toBe("flak suppression at C4807");
    expect(missionWords({ bomb: { target: { port: { hex: "C4807" } } } })).toBe("bomb port at C4807");
  });

  it("words air combat and flak without telling the guns' strength", () => {
    expect(formatAirEvent({ flak: { side: "cw", hex: "C4807", destroyed: 1, aborted: 2 } })).toBe("Commonwealth flak at C4807: 1 down, 2 turned back (46.0).");
    expect(formatAirEvent({ "shot-down": { side: "axis", aircraft: "aircraft:it:c-r-32", cause: "flak" } })).toBe("Axis c-r-32 brought down by flak.");
  });
});

describe("the two games together", () => {
  it("words what was drawn and what a convoy lost, nil supplies left out", () => {
    const stock = { fuel: 12, ammo: 3, stores: 0, water: 0 };
    expect(formatAirEvent({ drawn: { side: "axis", facility: "A4829", stock } })).toBe("A4829 draws 12 Fuel, 3 Ammunition Points (38.0).");
    expect(formatAirEvent({ "convoy-cargo-lost": { side: "axis", lane: 2, stock, trucks: { light: 1, medium: 1, heavy: 0 } } })).toContain("and 2 truck points (41.67).");
  });
});
