// Small faults found while playing Operation Brevity through for a tutorial.
import { describe, expect, it } from "vitest";
import { withNames } from "./counters";
import { formatEvent } from "./format";
import { canReleaseReserve, forcedRetreatTicks } from "./moves";
import { sideIn, withSide } from "./saves";
import { canCommit } from "./sealed";
import { openingBounds } from "./map";
import type { Committer, Piece, View } from "./types";

const piece = (id: string, side: "axis" | "cw", hex: string, more: Partial<Piece> = {}) =>
  ({ id, side, kind: "combat", location: { hex }, ...more }) as unknown as Piece;
const view = (pieces: Piece[], more: Partial<View> = {}) =>
  ({ pieces: Object.fromEntries(pieces.map((p) => [p.id, p])), to_act: "cw", pending: null, ...more }) as unknown as View;

describe("a forced retreat ticks only the player's own stack", () => {
  const retreat = view([piece("a", "axis", "C3922"), piece("g", "axis", "C3922")], { pending: { "forced-retreat": { side: "axis", pieces: ["a", "g"] } } as unknown as View["pending"] });
  it("leaves the computer's stack alone", () => expect(forcedRetreatTicks(retreat, "cw")).toBeNull());
  it("ticks the retreating stack for its player", () => expect(forcedRetreatTicks(retreat, "axis")).toEqual(["a", "g"]));
  it("ticks it at one screen", () => expect(forcedRetreatTicks(retreat, null)).toEqual(["a", "g"]));
});

describe("Release reserve", () => {
  it("is not offered with nothing in reserve", () => expect(canReleaseReserve(view([piece("u", "cw", "C3821")]))).toBe(false));
  it("is not offered for the other side's reserve", () => expect(canReleaseReserve(view([piece("u", "axis", "C3821", { reserve: "I" })]))).toBe(false));
  it("is offered with a unit in reserve", () => expect(canReleaseReserve(view([piece("u", "cw", "C3821", { reserve: "I" })]))).toBe(true));
});

describe("a save keeps the side played against the computer", () => {
  it("adds it to the file and reads it back", () => expect(sideIn(withSide('{"clock":1}', "cw"))).toBe("cw"));
  it("leaves a two-player save as the engine wrote it", () => expect(withSide('{"clock":1}', null)).toBe('{"clock":1}'));
  it("finds none in an older file or in junk", () => {
    expect(sideIn('{"clock":1}')).toBeNull();
    expect(sideIn("not a save")).toBeNull();
  });
});

describe("ids in the engine's text", () => {
  const pieces = view([piece("unit:cw:1-dur-lt", "cw", "C3821", { name: "1st Durham Light Infantry" } as Partial<Piece>)]).pieces;
  it("become names, whole ids only", () => {
    const out = withNames("unit:cw:1-dur-lt is not cw's; unit:cw:1-dur-lt: x, unit:cw:1-dur stays", pieces);
    expect(out).not.toContain("unit:cw:1-dur-lt");
    expect(out).toContain("unit:cw:1-dur stays");
  });
});

describe("a die roll's line", () => {
  const name = (id: string) => ({ "unit:cw:1-dur-lt": "1st Durham Light Inf", "blind:C3922:gun:1": "Gun no. 1 in C3922" })[id] ?? id;
  it("names what it was rolled for", () => {
    expect(formatEvent({ "die-rolled": { purpose: "morale of unit:cw:1-dur-lt", value: 44 } }, name)).toBe("Die for morale of 1st Durham Light Inf: 44.");
    expect(formatEvent({ "die-rolled": { purpose: "barrage at blind:C3922:gun:1", value: 41 } }, name)).toBe("Die for barrage at Gun no. 1 in C3922: 41.");
  });
});

describe("the force assignment panel", () => {
  const u = (more: Partial<Committer>) => ({ piece: "u", points: 4, anti_armour: false, anti_armour_targets: [], close_assault_targets: [], ...more }) as Committer;
  it("counts a unit that can do nothing as out of the fight", () => {
    expect(canCommit(u({}), true)).toBe(false);
    expect(canCommit(u({ anti_armour: true }), true)).toBe(false);
    expect(canCommit(u({ close_assault_targets: ["C3922"] }), true)).toBe(true);
    expect(canCommit(u({ anti_armour: true, anti_armour_targets: ["C3922"] }), true)).toBe(true);
    // The defender's points stand in their own hex.
    expect(canCommit(u({}), false)).toBe(true);
  });
});

describe("the map's opening view", () => {
  it("is left alone where the scenario does not limit play", () => expect(openingBounds(view([piece("u", "cw", "C3821")]))).toBeNull());
  it("comes in on the pieces where it does", () => {
    const b = openingBounds(view([piece("u", "cw", "C3521"), piece("v", "axis", "C4321")], { playable_sheets: ["C"] } as Partial<View>))!;
    const whole = openingBounds(view([], { playable_sheets: ["C"] } as Partial<View>))!;
    expect(b.width).toBeLessThan(whole.width);
  });
});
