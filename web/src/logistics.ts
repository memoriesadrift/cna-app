// The Logistics Game's facts for the panels (48.0): what a unit, its
// trucks or a dump holds. The view carries only the viewer's own, so
// these read what is there.
import type { PieceId, View } from "./types.ts";

export interface Stock {
  fuel?: number;
  ammo?: number;
  stores?: number;
  water?: number;
}

export interface TruckPoints {
  light?: number;
  medium?: number;
  heavy?: number;
}

export interface LogisticsView {
  /** The viewer's own convoys, ships and port work (55, 56). */
  sea?: {
    open?: Record<string, { die: number; tons: number }>;
    /** The Axis's own: truck points planned, by the Game-Turn they sail in (20.63). */
    scheduled?: Record<string, TruckPoints>;
    ships?: Record<string, { at: { port: string } | { sea: { to: string; left: number } }; cargo?: ["fuel" | "ammo" | "stores" | "water", number] }>;
  };
  held?: Record<PieceId, { fuel?: number; ammo?: number }>;
  lots?: Record<PieceId, { trucks: TruckPoints; cargo?: Stock }>;
  dumps?: Record<PieceId, Stock>;
  /** Broken-down and abandoned trucks by hex; an enemy's show only that they are there. */
  wrecks?: Record<string, TruckWreck[]>;
  /** The viewer's own feeding. */
  rations?: {
    half?: PieceId[];
    on_half?: PieceId[];
    unfed?: Record<PieceId, number>;
    no_pasta?: PieceId[];
  };
  /** The viewer's own water: who has drunk, and the wells found out. */
  water?: {
    drunk?: PieceId[];
    wheels?: PieceId[];
    thirst?: Record<PieceId, number>;
    wells?: Record<string, { depleted?: boolean; poisoned?: boolean }>;
  };
}

export interface TruckWreck {
  side: "axis" | "cw";
  trucks: TruckPoints;
  cargo?: Stock;
  tanks?: number;
  abandoned?: boolean;
}

export type SupplySource = "base" | "own" | { dump: PieceId } | { trucks: PieceId };

const KINDS = ["ammo", "fuel", "stores", "water"] as const;

/** "ammo n · fuel n", the kinds held, or "empty". */
export function stockText(s: Stock): string {
  const parts = KINDS.filter((k) => (s[k] ?? 0) > 0).map((k) => `${k} ${s[k]}`);
  return parts.length > 0 ? parts.join(" · ") : "empty";
}

/** "2 medium, 1 light truck points". */
export function truckText(t: TruckPoints): string {
  const parts = (["heavy", "medium", "light"] as const).filter((k) => (t[k] ?? 0) > 0).map((k) => `${t[k]} ${k}`);
  return `${parts.join(", ")} truck points`;
}

/** What `id` holds, one line per holder; empty with the module off or for another's piece. */
export function supplyLines(view: View, id: PieceId): string[] {
  const l = view.logistics;
  if (!l) return [];
  const out: string[] = [];
  const dump = l.dumps?.[id];
  if (dump) out.push(`dump: ${stockText(dump)}`);
  const held = l.held?.[id];
  if (held) out.push(`carried: ammo ${held.ammo ?? 0} · fuel ${held.fuel ?? 0}`);
  if (l.water?.thirst?.[id]) out.push("without water");
  const turns = l.rations?.unfed?.[id];
  if (turns) out.push(`no stores for ${turns} Game-Turn${turns === 1 ? "" : "s"}`);
  if (l.rations?.on_half?.includes(id)) out.push("on half rations");
  if (l.rations?.no_pasta?.includes(id)) out.push("without its pasta");
  const lot = l.lots?.[id];
  if (lot) out.push(`${truckText(lot.trucks)}: ${stockText(lot.cargo ?? {})}`);
  return out;
}

/** "name at hex, fuel n": a dump, or a unit's trucks, offered to pay a move's fuel (49.16). */
export function logisticsSourceLabel(view: View, id: PieceId, name: (id: PieceId) => string): string {
  const p = view.pieces[id];
  const at = p && typeof p.location === "object" && "hex" in p.location ? ` at ${p.location.hex}` : "";
  const l = view.logistics;
  const dump = l?.dumps?.[id];
  if (dump) return `Dump${at}, fuel ${dump.fuel ?? 0}`;
  return `${name(id)}${at}, fuel ${(l?.held?.[id]?.fuel ?? 0) + (l?.lots?.[id]?.cargo?.fuel ?? 0)} in tanks and trucks`;
}

/** "from a dump", for the log. */
export function fromText(from: SupplySource, name: (id: PieceId) => string): string {
  if (from === "base") return "the base";
  if (from === "own") return "what it carries";
  if ("dump" in from) return "a dump";
  return `${name(from.trucks)}'s trucks`;
}
