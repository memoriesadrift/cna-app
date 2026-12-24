// The engine's interrupts, one by one (spec, *Interrupts*): what each
// `Pending` variant asks, in words, and the exhaustive switch the
// panels hang off. A new variant in `types.ts` fails `tsc` at the
// `never`, so the panel for it cannot be forgotten.
import { sideName } from "./clock";
import type { Pending, SealedStep, Side } from "./types";

export type PendingKind = "set-up" | "place-arrivals" | "declare-zoc" | "reaction" | "sealed" | "retreat-before-assault" | "forced-retreat" | "convoy-plan" | "shift-prisoners" | "air";

export function pendingKind(p: Pending): PendingKind {
  if ("air" in p) return "air";
  if ("set-up" in p) return "set-up";
  if ("place-arrivals" in p) return "place-arrivals";
  if ("declare-zoc" in p) return "declare-zoc";
  if ("reaction" in p) return "reaction";
  if ("sealed" in p) return "sealed";
  if ("retreat-before-assault" in p) return "retreat-before-assault";
  if ("forced-retreat" in p) return "forced-retreat";
  if ("convoy-plan" in p) return "convoy-plan";
  if ("shift-prisoners" in p) return "shift-prisoners";
  return unreachable(p);
}

const STEP: Record<SealedStep, string> = { "gun-positions": "gun positions", barrage: "barrage", "assign-forces": "force assignment" };

/** The panel's heading for a pending. */
export function pendingTitle(p: Pending): string {
  if ("air" in p) return `Air ${p.air.step} · ${sideName(p.air.waiting[0] ?? null)}`;
  if ("set-up" in p) return `Set-up · ${sideName(p["set-up"].side)}`;
  if ("place-arrivals" in p) return `Reinforcements · ${sideName(p["place-arrivals"].side)}`;
  if ("declare-zoc" in p) return `ZOC declaration · ${sideName(p["declare-zoc"].side)}`;
  if ("reaction" in p) return `Reaction · ${sideName(p.reaction.side)}`;
  if ("sealed" in p) return `Sealed ${STEP[p.sealed.step]} · ${sideName(p.sealed.waiting[0] ?? null)}`;
  if ("retreat-before-assault" in p) return `Retreat before assault · ${sideName(p["retreat-before-assault"].side)}`;
  if ("forced-retreat" in p) return `Forced retreat · ${sideName(p["forced-retreat"].side)}`;
  if ("convoy-plan" in p) return `Convoys · ${sideName(p["convoy-plan"].side)}`;
  if ("shift-prisoners" in p) return `Prisoners · ${sideName(p["shift-prisoners"].side)}`;
  return unreachable(p);
}

/** The ZOC question, in words. */
export function zocQuestion(p: { hexes: string[]; at_start: boolean }): string {
  const n = p.hexes.length;
  const these = n === 1 ? "this hex of yours exerts" : `which of these ${n} hexes of yours exert`;
  return p.at_start
    ? `The movement segment opens with enemy units next to you: say whether ${these} a zone of control (10.16).`
    : `An enemy stack is about to move next to you: say whether ${these} a zone of control (10.16).`;
}

/** The side placing pieces on the map, at set-up or as they arrive. */
export function placingSide(p: Pending | null | undefined): Side | null {
  if (!p) return null;
  if ("set-up" in p) return p["set-up"].side;
  if ("place-arrivals" in p) return p["place-arrivals"].side;
  return null;
}

function unreachable(p: never): never {
  throw new Error(`unknown pending ${JSON.stringify(p)}`);
}
