import { describe, expect, test } from "vitest";
import { formatEvent } from "./format";

describe("second-round Land rules in the log", () => {
  const name = (id: string) => ({ "unit:cw:sas": "SAS", "ship:cw:valiant": "Valiant" })[id] ?? id;

  test("a landing names the ship and the unit", () => {
    const text = formatEvent({ land: { kind: "commando-landed", piece: "unit:cw:sas", ship: "ship:cw:valiant", hex: "B5925", cp: 8 } }, name);
    expect(text).toContain("Valiant lands SAS at B5925 for 8 CP");
  });

  test("a port is named, not coded", () => {
    const text = formatEvent({ land: { kind: "supply-unit-shipped", side: "cw", piece: "supply:cw:1", from: "alexandria", to: "mersa-matruh" } }, name);
    expect(text).toContain("from Alexandria to Mersa Matruh");
  });

  test("replacements and the passage to Valletta are worded", () => {
    const trained = formatEvent({ land: { kind: "commando-retrained", piece: "unit:cw:sas", points: 1 } }, name);
    expect(trained).toBe("SAS takes back 1 TOE point (27.76, 27.89).");
    const passage = formatEvent({ land: { kind: "ship-passage", ship: "ship:cw:valiant", to_valletta: true } }, name);
    expect(passage).toBe("Valiant sails for Valletta (30.18).");
  });
});
