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
