// Hand-written mirrors of the engine's serde JSON (cna-game: state.rs,
// order.rs, event.rs, piece.rs, clock.rs, victory.rs). Kebab-case tags
// as serde writes them. If these drift from the Rust, generating them
// (tsify / ts-rs) is the later option (slice plan, task 3).

import type { LogisticsView, Stock, SupplySource, TruckPoints } from "./logistics.ts";

export type Side = "axis" | "cw";
export type HexId = string;
export type PieceId = string;
export type Nation = "it" | "cw" | "de";

export type Phase =
  | "initiative-declaration"
  | "weather"
  | "organisation"
  | "arrival"
  | "cw-fleet"
  | "reserve-designation"
  | "movement-combat"
  | "truck-convoy"
  | "rail"
  | "repair"
  | "patrol";

export type Half = "A" | "B";

export type Segment =
  | "movement"
  | "breakdown"
  | "position-determination"
  | "barrage"
  | "retreat-before-assault"
  | "force-assignment"
  | "anti-armour"
  | "close-assault"
  | "reserve-release";

export interface Clock {
  game_turn: number;
  stage: number;
  phase: Phase;
  half: Half | null;
  segment: Segment | null;
}

export type Weather =
  | "normal"
  | "hot"
  | { sandstorm: { sheets: string[] } }
  | { rainstorm: { sheets: string[] } };

export type OffMapBox = "tripoli" | "tunisia" | "tripolitania" | "malta" | "italy-sicily" | "crete";
export type OffMapPlace = "tunis" | "gabes" | "tripoli" | "tripolitania" | "nofilia";

export type Country = "libya" | "egypt";

/** A free placement (cna-data `Placement`): one or more locator keys (a hex meets every one), then the narrowing fields. */
export interface Placement {
  hexes?: HexId[];
  place?: string | string[];
  box?: OffMapBox;
  within?: { of: HexId; hexes: number };
  region?: Country;
  sheets?: string[];
  west_of?: HexId;
  air_facility?: boolean;
  /** A hex holding a unit of this kind once the rest is placed (R-135, Rommel). */
  stacked_with?: "german-unit" | "friendly-unit";
  /** A rectangle of one sheet's hex numbers, bounds inclusive; a missing one is open. */
  bounds?: { sheet: string; min_row?: number; max_row?: number; min_col?: number; max_col?: number } | null;
  not_within?: { of: string; hexes: number } | null;
  /** The whole block goes into one hex. */
  together?: boolean;
  /** Prose the engine cannot check; the owner honours it (59.2). */
  constraint?: string | null;
}

export type Location =
  | { hex: HexId }
  | { box: OffMapBox }
  | { transit: { from: OffMapPlace; to: OffMapPlace; done: number } }
  | { pending: Placement }
  /** A warship in port (30.1x). */
  | { port: string }
  | "eliminated";

export type PieceKind = "combat" | "hq" | "commander" | "supply-unit" | "dummy-supply-unit" | "dump" | "dummy-dump" | "convoy" | "raider" | "ship" | "blockship";
export type Equivalent = "brigade" | "battalion" | "company" | "hq" | "by-unit";
export type Reserve = "I" | "II";

/** A piece as a view shows it. An enemy's under limited intelligence (3.61) lacks the optional fields its owner sees (`ENEMY_PIECE_KEEPS` in cna-game's `view/state.rs`). */
export interface Piece {
  id: PieceId;
  side: Side;
  kind: PieceKind;
  nation: Nation | null;
  id_code: string | null;
  parent?: string | null;
  /** The unit this one is merged into (19.1x); absent when it stands alone. */
  attached_to?: string;
  /** A formation too depleted to count whole: it stacks one level smaller (9.26). */
  shell?: true;
  toe?: number;
  weapons?: { weapon: string; points: number }[];
  /** The owner's standing loss order: weapon entries, first lost first (12.45, 14.4x, 15.83). */
  loss_order?: string[];
  /** The characteristics cell as printed, e.g. "10" or "8*". */
  cpa: string | null;
  morale?: number | null;
  status?: "in-training" | "broken-down" | null;
  equivalent: Equivalent | null;
  garrison_of?: HexId;
  /** CPA Rommel lends it this OpStage (31.0, R-137); absent when none. */
  rommel_cpa?: number;
  /** A raider off the map in 27.31's sense: its owner alone sees it (the other side's view drops it). */
  hidden?: true;
  location: Location;
  cp_spent?: number;
  cp_enemy_half?: number;
  cohesion?: { level: number; dp_tally: number };
  contact: boolean;
  engaged: boolean;
  reserve?: Reserve;
  released?: Reserve;
  landed?: boolean;
  /** Breakdown points collected this OpStage, in halves (21.2x); absent for none. */
  breakdown_halves?: number;
  /** Motorisation points attached to a supply unit (32.31); absent for none. */
  motorised?: number;
  /** A supply unit's ammunition and fuel (32.1x); only on the side to act's own. */
  load?: { ammo: number; fuel: number };
  /** Added by `view()`: the characteristics chart's unit type, null off the chart. */
  unit_type: string | null;
  /** Added by `view()`: the OA unit's name and abbreviation, null for supply units. */
  name: string | null;
  abbreviation: string | null;
}

export type SealedStep = "gun-positions" | "barrage" | "assign-forces";
export type RetreatReason = "assault-result" | "withheld" | "must-attack" | "rommel-alone" | "terrain";

export type Pending =
  /** A step of the Land Support Air Phase (`air_game`). */
  | { air: { step: "strategic" | "convoy" | "missions" | "respond" | "engage" | "maintenance"; waiting: Side[] } }
  | { "set-up": { side: Side } }
  /** A side places its arriving units in their area before play goes on. */
  | { "place-arrivals": { side: Side } }
  | { "declare-zoc": { side: Side; hexes: HexId[]; at_start: boolean } }
  | { reaction: { side: Side; eligible: PieceId[] } }
  | { sealed: { step: SealedStep; waiting: Side[] } }
  | { "retreat-before-assault": { side: Side } }
  /** Logistics Game: the Axis's cargo plan for a Game-Turn (56.2). */
  | { "convoy-plan": { side: Side } }
  | { "shift-prisoners": { side: Side; hex: HexId; points: number } }
  | {
      "forced-retreat": {
        side: Side;
        pieces: PieceId[];
        hexes: number;
        from: HexId[];
        reason: RetreatReason;
        raw: number;
        overrun: boolean;
      };
    };

export interface Fire {
  piece: PieceId;
  points: number;
  target: PieceId;
}

export interface Allocation {
  target?: HexId;
  points: number;
}

export interface Assignment {
  piece: PieceId;
  anti_armour?: Allocation[];
  close_assault?: Allocation[];
}

/** Cargo for one lane to land in one OpStage (56.25). */
export interface Shipment {
  stage: number;
  lane: number;
  cargo: Stock;
  /** Truck Points from the Replacement Pool (56.24). */
  trucks?: TruckPoints;
}

type Kind = "fuel" | "ammo" | "stores" | "water";

export type RaidKind = "pipeline" | "airfield" | "convoy";
export type WorkKind = "road" | "railway" | "tear-up-rail" | "pipeline" | "air-strip" | "airfield" | "air-level" | "repair-facility";

export type LandOrder =
  | { kind: "land-commando"; piece: PieceId; ship: PieceId; hex: HexId }
  | { kind: "embark-commando"; piece: PieceId; ship: PieceId }
  | { kind: "raid-airfield"; piece: PieceId; facility: string }
  | { kind: "sea-move"; pieces: PieceId[]; from: string; to: string }
  | { kind: "guns-absorb"; on: boolean }
  | { kind: "patrol-report"; bias: number }
  | { kind: "dummy-report"; on: boolean }
  | { kind: "valletta"; ship: PieceId }
  | { kind: "replace-commando"; piece: PieceId; points: number }
  | { kind: "ship-supply-unit"; piece: PieceId; to: string };

export type LandEvent =
  | { kind: "commando-landed"; piece: PieceId; ship: PieceId; hex: HexId; cp: number }
  | { kind: "commando-embarked"; piece: PieceId; ship: PieceId; hex: HexId }
  | { kind: "airfield-raided"; piece: PieceId; facility: string; die: number; percent: number }
  | { kind: "airfield-losses"; side: Side; facility: string; destroyed: number }
  | { kind: "troops-shipped"; pieces: PieceId[]; from: string; to: string }
  | { kind: "guns-absorb-set"; side: Side; on: boolean }
  | { kind: "patrol-report-set"; side: Side; bias: number }
  | { kind: "dummy-report-set"; side: Side; on: boolean }
  | { kind: "ship-passage"; ship: PieceId; to_valletta: boolean }
  | { kind: "commando-retraining"; piece: PieceId; points: number; stages: number }
  | { kind: "commando-retrained"; piece: PieceId; points: number }
  | { kind: "supply-unit-shipped"; side: Side; piece: PieceId; from: string; to: string };

/** The second-round Land rules' optional orders the viewer may give now (`cna_game::land2`). */
export interface LandOptions {
  landings: { piece: PieceId; ship: PieceId; hexes: HexId[] }[];
  embarks: { piece: PieceId; ship: PieceId }[];
  raids: { piece: PieceId; facility: string }[];
  sea_moves: { from: string; to: string[]; pieces: PieceId[] }[];
  supply_ships: { piece: PieceId; from: string; to: string[] }[];
  guns_absorb: boolean;
  report_bias: number;
  dummy_report: boolean;
  /** Ships that may leave port now; true for those bound for Valletta. */
  valletta: [PieceId, boolean][];
  /** Commandos that may take replacements, each with the most points. */
  replacements: [PieceId, number][];
}

export type Order =
  | { land: LandOrder }
  | { "plan-convoys": { turn: number; shipments: Shipment[] } }
  | { "schedule-trucks": { trucks: TruckPoints } }
  | { "load-ship": { ship: string; supply: Kind; points: number } }
  | { "sail-ship": { ship: string; port: string } }
  | { "unload-ship": { ship: string } }
  | { "ship-supplies": { from: string; to: string; supply: Kind; points: number } }
  | { "block-port": { piece: PieceId } }
  | { "clear-port": { piece: PieceId } }
  | { "rail-supplies": { from: HexId; to: HexId; supply: Kind; points: number } }
  | "rail-water"
  | { air: AirOrder }
  | { place: { piece: PieceId; hex: HexId } }
  | { surrender: { hex: HexId; into: HexId; destroy?: boolean } }
  | { unplace: { piece: PieceId } }
  | { "place-work": { item: WorkItem; hex: HexId } }
  | { "place-motorisation": { hex: HexId; points: number } }
  | { "declare-initiative": { player_a: Side } }
  | { move: { pieces: PieceId[]; path: HexId[]; assault?: boolean; fuel_from?: PieceId } }
  | { react: { pieces: PieceId[]; path: HexId[]; fuel_from?: PieceId } }
  | { "declare-zoc": { exerting: HexId[] } }
  | { "move-off-map": { pieces: PieceId[]; to: OffMapPlace } }
  | { "gun-positions": { forward: PieceId[] } }
  | { barrage: { fires: Fire[] } }
  | { "retreat-before-assault": { pieces: PieceId[]; path: HexId[]; fuel_from?: PieceId } }
  | { "assign-forces": { assignments: Assignment[] } }
  | { assault: { target: HexId } }
  | { retreat: { path: HexId[]; fuel_from?: PieceId } }
  | { "designate-reserve": { pieces: PieceId[] } }
  | { "release-reserve": { pieces: PieceId[] } }
  | "end-segment"
  | { "transfer-supply": { from: SupplySource; to: PieceId; supply: "fuel" | "ammo" | "stores" | "water"; points: number } }
  | { "detach-trucks": { piece: PieceId; trucks: TruckPoints; cargo?: Stock } }
  | { "attach-trucks": { convoy: PieceId; piece: PieceId } }
  | { "carry-infantry": { piece: PieceId; riding: boolean } }
  | { "build-dump": { piece: PieceId; dummy?: boolean } }
  | { "blow-dump": { piece: PieceId; dump: PieceId; extra?: number } }
  | { "destroy-supply": { hex: HexId } }
  | { "load-trucks": { piece: PieceId; cargo: Stock } }
  | { "repair-trucks": { hex: HexId } }
  | { "set-rations": { pieces: PieceId[]; half: boolean } }
  | { "draw-water": { piece: PieceId } }
  | { "poison-well": { piece: PieceId } }
  | { "sweeten-well": { piece: PieceId } }
  | { "recover-trucks": { piece: PieceId; hex: HexId } }
  | { "retreat-and-blow": { pieces: PieceId[]; path: HexId[]; blower: PieceId; dump: PieceId; fuel_from?: PieceId } }
  | { attach: { piece: PieceId; to: PieceId } }
  | { detach: { piece: PieceId } }
  | { reassign: { piece: PieceId } }
  | { "swap-battalions": { piece: PieceId; with: PieceId } }
  | { "shift-parent": { piece: PieceId; to: PieceId | null } }
  | { "attach-motorisation": { piece: PieceId } }
  | { "detach-motorisation": { piece: PieceId } }
  | { "transfer-load": { from: PieceId; to: PieceId; ammo: number; fuel: number } }
  | { rail: { pieces: PieceId[]; path: HexId[]; stops?: { at: HexId; off?: PieceId[]; on?: PieceId[] }[] } }
  | { "air-lift": { piece: PieceId; to: Location; fuel_from?: PieceId } }
  | { "convoy-lanes": { lanes: number[] } }
  | { repair: { hex: HexId; weapon: string; fuel_from?: PieceId; unit?: PieceId } }
  | { "facility-repair": { hex: HexId; weapon: string; fuel_from?: PieceId; unit?: PieceId } }
  | { tow: { hex: HexId; weapon: string; points: number; path: HexId[] } }
  | { "repair-destroyed-tanks": { hex: HexId; weapon: string; points: number; fuel_from?: PieceId } }
  | { "shift-prisoners": { path: HexId[]; points: number } }
  | { "march-prisoners": { from: HexId; path: HexId[]; points: number } }
  | { absorb: { piece: PieceId; weapon: string; points: number } }
  | { "plan-replacements": { nation: string; item: string; points: number; stage: number; port: string } }
  | { "move-replacements": { from: HexId; path: HexId[]; name: string; points: number } }
  | { "move-squadron": { squadron: number; path: HexId[]; tow: { weapon: string; points: number; destroyed: boolean }[] } }
  | { "squadron-reserve": { squadron: number; name: string; points: number; load: boolean } }
  | { "squadron-repair": { squadron: number; weapon: string } }
  | { raid: { piece: PieceId; hex: HexId; target: RaidKind } }
  | { "start-work": { work: WorkKind; hex: HexId; builders: PieceId[] } }
  | { build: { item: BuildItem; hex: HexId; builders: PieceId[] } }
  | { "detail-guards": { piece: PieceId; points: number } }
  | { "release-guards": { piece: PieceId; points: number } }
  | { "raid-rommel": { piece: PieceId } }
  | { "pick-withdrawal": { fills: string; pieces: PieceId[] } }
  | { "withdraw-voluntarily": { piece: PieceId } }
  | { "return-withdrawn": { piece: PieceId } }
  | { "form-raider": { raider: PieceId; from: PieceId } }
  | { "raid-dump": { piece: PieceId; target: PieceId } }
  | { "try-spot": { piece: PieceId } }
  /** The owner's standing loss order for `piece`: weapon entries, first lost first; empty clears it (12.45, 14.4x, 15.83). */
  | { "set-loss-order": { piece: PieceId; weapons: string[] } }
  | { "release-anti-armour": { piece: PieceId; target: HexId; points: number } }
  /** Phase L: a patrol of each source's points against `target` (16.x). */
  | { patrol: { sources: [PieceId, number][]; target: HexId; exclude?: PieceId[] } }
  | { station: { ship: PieceId; hex: HexId } }
  /** Phase C, the Axis: note the chariot raid on Alexandria for the seventh OpStage after (30.41). */
  | "plan-chariot-raid"
  /** Phase C: note a dummy tank formation, secretly, in `hex` (16.4x). */
  | { "place-dummy-tank": { hex: HexId } }
  | "pass";

/** What a construction project builds (24.1x). */
export type BuildItem = "fortification" | "real-minefield" | "dummy-minefield" | "clear-minefield" | "repair-road" | "repair-railway";
/** A set-up work a side places (59.12): any build item but clearing a field. */
export type WorkItem = Exclude<BuildItem, "clear-minefield">;

/** A project under way in a hex (24.1x): its builders and the stages counted so far. */
export interface Project {
  side: Side;
  /** The owner's secret (3.61): absent from the other side's view. */
  item?: BuildItem;
  builders: PieceId[];
  stages?: number;
}

/** Broken-down TOE points of one weapon system in a hex (21.4x). */
/** A repair facility's kind (22.31). */
export type FacilityKind = "temporary" | "major";

/** Phase K: a facility roll the viewer may make, for the points that began the OpStage in the hex (22.3x, `cna_game::facility::FacilityOffer`). */
export interface FacilityOffer {
  hex: HexId;
  weapon: string;
  points: number;
  kind: FacilityKind;
}

/** Phase K: destroyed tanks the viewer may attempt at its facility, up to `points` (22.4x, `cna_game::destroyed::DestroyedTankOffer`). */
export interface DestroyedTankOffer {
  hex: HexId;
  weapon: string;
  points: number;
  kind: FacilityKind;
}

export interface Wreck {
  side: Side;
  nation?: string | null;
  weapon: string;
  points: number;
  /** How many of `points` broke down this OpStage: no facility repairs them until the next (22.31). */
  this_stage?: number;
  /** How many of `points` were towed in this phase K: no roll and no second tow until the next OpStage (21.6x, 22.13). */
  towed?: number;
  /** The unit these points broke down with, which repair returns them to (61.38); none for loose points. */
  unit?: PieceId | null;
}

export type VictoryLevel = string;

export interface Condition {
  side: Side;
  level: VictoryLevel;
  objective: string;
  hexes: HexId[];
  any_hex: boolean;
  held: HexId[];
  unsupplied: PieceId[];
  met: boolean;
}

export interface VictoryReport {
  axis: VictoryLevel | null;
  cw: VictoryLevel | null;
  checked: Condition[];
  unchecked: string[];
  /** A points victory's places (absent for a levels victory). */
  scored?: Scored[];
  points?: { axis: number; cw: number };
  /** An automatic win that ended the game early (64.71, 64.72). */
  automatic?: string;
}

export interface Scored {
  objective: string;
  hexes: HexId[];
  holder: Side | null;
  points: number;
  /** The holder's units there that failed the end-of-game supply test (64.73). */
  unsupplied?: PieceId[];
}

export type BarrageResult = "no-effect" | "pinned" | { lose: number } | "unresolved";

export interface AssaultRoll {
  reading: number;
  pct: number;
  /** Withheld from the other side online (3.61). */
  raw_lost?: number;
  toe_lost?: number;
  engaged: boolean;
  retreat: number;
  captured: boolean;
}

/** The 105 event variants of `cna_game::event::Event`, externally tagged. */
export type Event =
  | { land: LandEvent }
  | { "convoy-allowance": { side: Side; turn: number; die: number; tons: number } }
  | { "convoys-planned": { side: Side; turn: number; shipments: Shipment[] } }
  | { "convoy-cargo-bombed": { lane: number; bomb_points: number; reading: number; percent: number; lost?: Stock; trucks_lost?: TruckPoints } }
  | { "fortification-bombarded": { side: Side; firers?: PieceId[]; hex: HexId; points: number; reading: number; level: number; reduced: boolean } }
  | { "dump-bombarded": { side: Side; firers?: PieceId[]; dump: PieceId; points: number; reading: number; percent: number } }
  | { "dump-burnt": { side: Side; dump: PieceId; lost: Stock; trucks: TruckPoints } }
  | { "ship-shelled": { side: Side; firers?: PieceId[]; ship: PieceId; points: number; reading: number; damage: number; sunk: boolean } }
  | { "trucks-scheduled": { side: Side; turn: number; trucks: TruckPoints } }
  | { "trucks-landed": { side: Side; port: string; convoy?: PieceId; trucks: TruckPoints; lost: TruckPoints } }
  | { "cargo-landed": { side: Side; port: string; dump: PieceId; stock: Stock; fuel_lost: number } }
  | { "truck-points-lost": { side: Side; percent: number; of: number; trucks: TruckPoints } }
  | { "ship-loaded": { side: Side; ship: string; port: string; supply: Kind; points: number } }
  | { "ship-sailed": { side: Side; ship: string; to: string; left: number } }
  | { "ship-unloaded": { side: Side; ship: string; port: string; supply: Kind; points: number } }
  | { "supply-shipped": { side: Side; from: string; to: string; supply: Kind; points: number } }
  | { "port-blocked": { port: string; level: number } }
  | { "port-cleared": { port: string; level: number } }
  | { "supply-railed": { side: Side; from: HexId; to: HexId; supply: Kind; points: number } }
  | { "railway-hauls-water": { side: Side } }
  | { air: AirEvent }
  | { "phase-started": { clock: Clock } }
  | { "phase-skipped": { clock: Clock } }
  | { "die-rolled": { purpose: string; value: number } }
  | { trained: { piece: PieceId; morale: number } }
  | { "initiative-determined": { holder: Side; rolled: boolean } }
  | { "initiative-declared": { player_a: Side } }
  | { "weather-set": { weather: Weather } }
  | { placed: { piece: PieceId; hex: HexId } }
  | { unplaced: { piece: PieceId } }
  | "set-up-complete"
  | "rommel-recalled"
  | { "raider-spotted": { piece: PieceId; hex: HexId; roll: number; eliminated: boolean } }
  /** Enemy combat units entered `hex`, where a raider of the other side stands (27.42); `pieces` may each try to spot it. */
  | { "raider-announced": { hex: HexId; pieces: PieceId[] } }
  /** A spotting try (27.43): one die per raider in `hex`, in id order; a 6 eliminates. */
  | { "spot-tried": { piece: PieceId; hex: HexId; rolls: number[]; eliminated: PieceId[] } }
  | { "rommel-raided": { piece: PieceId; hex: HexId; roll: number; result: RaidResult; lrdg_eliminated: boolean } }
  | { "raider-formed": { piece: PieceId; from: PieceId; hex: HexId } }
  /** A raid on a supply unit as a dump (27.55, R-149); the losses and the guards' strength reach the dump's owner alone. */
  | { "dump-raided": { piece: PieceId; target: PieceId; hex: HexId; guard_roll: number | null; guard_strength?: number | null; roll: number | null; dummy: boolean; ammo_lost?: number; fuel_lost?: number; removed: boolean; raider_eliminated: boolean } }
  /** A patrol's three dice (16.x): public, its descriptions (each unit's stated TOE) included. */
  | { patrolled: PatrolReport }
  | { stationed: { ship: PieceId; hex: HexId } }
  | { "in-port": { ships: PieceId[] } }
  /** The Axis's roll for its strikes on the fleet (32.72): its secret, sent to the Axis alone. */
  | { "fleet-strikes-rolled": { strikes: number } }
  /** An Axis strike on the ships in Alexandria (32.73, 32.74): gun points laid per ship, and those sunk. */
  | { "fleet-struck": { column: number; reading: number; damage: number; hits?: Record<PieceId, number>; sunk?: PieceId[] } }
  /** The Axis noted its chariot raid (30.41): its secret, sent to the Axis alone. */
  | { "chariot-raid-planned": { game_turn: number; stage: number } }
  /** A dummy tank formation noted (16.42), or gone with its formation: the owner's secret, sent to it alone. */
  | { "dummy-tank-placed": { side: Side; hex: HexId } }
  | { "dummy-tank-lost": { side: Side; hex: HexId } }
  /** A dummy tank formation close-assaulted, or left with no real armour under anti-armour fire, dies in the open (16.44, 16.45). */
  | { "dummy-tank-exposed": { side: Side; hex: HexId } }
  /** The chariot raid on Alexandria (30.4x): the table's die, the dice of damage it gave, and the gun points laid per ship. */
  | { "chariot-raid": { roll: number; dice: number; damage: number; hits?: Record<PieceId, number>; sunk?: PieceId[] } }
  /** A damaged ship got a gun point back after six OpStages in Alexandria (30.37). */
  | { "ship-repaired": { ship: PieceId; guns: number } }
  | "bizerta-opened"
  | { "convoy-lanes-set": { lanes: number[] } }
  | { "convoy-cancelled": { lane: number } }
  | { arrived: { pieces: PieceId[]; at: Location } }
  | { "moved-off-map": { piece: PieceId; location: Location } }
  | { moved: { pieces: PieceId[]; from: HexId; to: HexId; cost?: number } }
  | { disorganised: { piece: PieceId; dp: number; level: number } }
  | { "move-interrupted": { pieces: PieceId[]; at: HexId; before: HexId; declare: HexId[] } }
  | { "zoc-declared": { hex: HexId; exerts: boolean } }
  | { "reaction-offered": { pieces: PieceId[]; at: HexId } }
  | { "contact-broken": { piece: PieceId; cost?: number } }
  | { "reserve-designated": { pieces: PieceId[] } }
  | { "reserve-released": { pieces: PieceId[]; from: Reserve } }
  | { "reserve-flipped": { pieces: PieceId[] } }
  | { sealed: { side: Side; step: SealedStep } }
  | { "gun-positions-set": { side: Side; forward: PieceId[] } }
  | { "barrage-plotted": { side: Side; fires?: Fire[] } }
  | {
      barrage: {
        side: Side;
        /** Absent for the enemy's barrage, online (3.61). */
        firers?: PieceId[];
        target: PieceId;
        points: number;
        shift: number;
        reading: number;
        result: BarrageResult;
      };
    }
  | { "retreated-before-assault": { pieces: PieceId[]; to: HexId } }
  | { "anti-armour": { side: Side; target: HexId; points?: number; shift?: number; reading: number; damage: number } }
  | { "anti-armour-released": { side: Side; piece: PieceId; target: HexId; points: number } }
  | {
      assault: {
        target: HexId;
        attackers: PieceId[];
        probe: boolean;
        attacker_raw?: number;
        defender_raw?: number;
        basic: number;
        shifts: number;
        column: string;
        attacker: AssaultRoll;
        defender: AssaultRoll;
      };
    }
  | { prisoners: { side: Side; points?: number } }
  | { surrendered: { pieces: PieceId[] } }
  | { engaged: { pieces: PieceId[] } }
  | { "retreat-ordered": { pieces: PieceId[]; hexes: number; reason: RetreatReason } }
  | { "retreat-bought-out": { pieces: PieceId[]; short: number } }
  | { losses: { piece: PieceId; points: number; toe: number; motorisation?: number } }
  | { "fuel-spent": { piece: PieceId; from: PieceId; fuel: number } }
  | { "ammunition-spent": { piece: PieceId; from: PieceId; ammo: number } }
  | { "ammunition-short": { piece: PieceId } }
  | { "supply-drawn": { piece: PieceId; from: SupplySource; supply: "fuel" | "ammo" | "stores" | "water"; points: number } }
  | { "supply-lost": { piece: PieceId; stock: Stock } }
  | { "trucks-loaded": { piece: PieceId; cargo: Stock } }
  | { "supply-transferred": { from: SupplySource; to: PieceId; supply: "fuel" | "ammo" | "stores" | "water"; points: number } }
  | { "trucks-moved": { from: PieceId; to: PieceId; trucks: TruckPoints; cargo: Stock } }
  | { "carried-in-trucks": { piece: PieceId; riding: boolean } }
  | { "dump-built": { piece: PieceId; hex: HexId } }
  | { "dump-blown": { piece: PieceId; percent: number; lost?: Stock } }
  | { unfed: { piece: PieceId } }
  | { starved: { piece: PieceId; points: number } }
  | { "no-pasta": { piece: PieceId } }
  | { "rations-set": { piece: PieceId; half: boolean } }
  | { "camp-unfed": { side: Side; hex: HexId; short: number } }
  | { evaporated: { side: Side; stock: Stock } }
  | { thirst: { piece: PieceId } }
  | { "well-drawn": { piece: PieceId; hex: HexId; points: number } }
  | { "well-poisoned": { piece: PieceId; hex: HexId; success: boolean } }
  | { "well-sweetened": { piece: PieceId; hex: HexId; success: boolean } }
  | { "trucks-broke-down": { piece: PieceId; reading: number; percent: number; trucks: TruckPoints } }
  | { "trucks-abandoned": { piece: PieceId; hex: HexId; trucks: TruckPoints } }
  | { "trucks-recovered": { piece: PieceId; hex: HexId; trucks: TruckPoints; cargo: Stock } }
  | { "trucks-repaired": { side: Side; hex: HexId; trucks: TruckPoints } }
  | { "trucks-captured": { piece: PieceId; by: PieceId; trucks?: TruckPoints } }
  | { "truck-wrecks-captured": { side: Side; hex: HexId; trucks?: TruckPoints } }
  | { "dump-captured": { piece: PieceId; hex: HexId; lost?: Stock } }
  | { "supply-unit-spent": { piece: PieceId } }
  | { "supply-destroyed": { piece: PieceId } }
  | { attached: { piece: PieceId; to: PieceId } }
  | { detached: { piece: PieceId; from: PieceId } }
  /** Its parent was eliminated: the unit is independent (19.2x). */
  | { unassigned: { piece: PieceId; from: PieceId } }
  /** Assigned to `to` (none: independent), leaving `from` (19.2x). */
  | { reassigned: { piece: PieceId; to: PieceId | null; from: PieceId | null } }
  | { "motorisation-attached": { piece: PieceId; points: number } }
  | { "motorisation-detached": { piece: PieceId; points: number } }
  | { "supply-planned": { side: Side; die: number; units: number; arrives: number } }
  | { "motorisation-lost": { side: Side; percent: number; of: number; points: number } }
  | { "load-transferred": { from: PieceId; to: PieceId; ammo: number; fuel: number } }
  | { railed: { pieces: PieceId[]; from: HexId; to: HexId } }
  | { "air-lifted": { piece: PieceId; from: Location; to: Location; fuel_from?: PieceId } }
  | { "field-repaired": { hex: HexId; weapon: string; attempted: number; die: number; repaired: number; fuel_from?: PieceId } }
  | { "facility-repaired": { hex: HexId; weapon: string; kind: FacilityKind; attempted: number; die: number; repaired: number; fuel_from?: PieceId } }
  | { towed: { side: Side; from: HexId; to: HexId; weapon: string; points: number } }
  | { "wrecks-captured": { by: PieceId; hex: HexId; points: number } }
  | { "tanks-destroyed": { piece: PieceId; hex: HexId; weapon: string; points: number } }
  | { "destroyed-tanks-captured": { by: PieceId; hex: HexId; points: number } }
  | { "destroyed-tanks-repaired": { hex: HexId; weapon: string; kind: FacilityKind; attempted: number; dice: number[]; repaired: number; junked: number; fuel_from?: PieceId } }
  | { "prisoners-taken": { side: Side; hex: HexId; points?: number } }
  | { "equipment-captured": { side: Side; hex: HexId; weapon: string; points?: number } }
  | { "prisoners-marched": { side: Side; path: HexId[]; points?: number; cp?: number } }
  | { "prisoners-gone": { side: Side; hex: HexId; points?: number } }
  | { "prisoners-left-map": { side: Side; points?: number; stages: number } }
  | { "convoy-bombed": { lane: number; bomb_points: number; reading: number; percent: number; units?: number; sunk?: number } }
  | { "construction-begun": { side: Side; item?: BuildItem; hex: HexId; builders: PieceId[] } }
  | { "construction-lost": { side: Side; item?: BuildItem; hex: HexId } }
  | { "fortification-built": { side: Side; hex: HexId; level: number } }
  | { "minefield-laid": { side: Side; hex: HexId } }
  | { "minefield-revealed": { hex: HexId; real: boolean } }
  | { "minefield-removed": { hex: HexId } }
  | { "set-up-work-voided": { side: Side; hex: HexId; minefield: boolean } }
  | { "guards-detailed": { piece: PieceId; hex: HexId; points?: number } }
  | { "guards-released": { piece: PieceId; hex: HexId; points?: number } }
  | { "prisoners-escaped": { side: Side; hex: HexId; rejoined: number; escapees: number } }
  | { "prisoners-freed": { side: Side; hex: HexId; points: number } }
  | { "prisoners-shifted": { side: Side; from: HexId; to: HexId; points: number } }
  | { "escapees-walked": { side: Side; from: HexId; to: HexId; points: number; lost: number; rejoined: boolean } }
  | { absorbed: { piece: PieceId; weapon: string; points: number; cp: number } }
  | { "replacements-planned": { side: Side; name: string; points: number; turn: number; port: string } }
  | { "replacements-arrived": { side: Side; hex: HexId; name: string; points: number; training: number } }
  | { "replacements-trained": { side: Side; hex: HexId; name: string; points: number } }
  | { "replacements-moved": { side: Side; path: HexId[]; name: string; points: number } }
  | { "production-rolled": { side: Side; turn: number; trucks: { light: number; medium: number; heavy: number }; infantry: number } }
  | { "production-trucks": { side: Side; hex: HexId; trucks: { light: number; medium: number; heavy: number } } }
  | { "target-raided": { side: Side; piece: PieceId; hex: HexId; target: RaidKind; roll: number; hit: boolean } }
  | { "work-begun": { side: Side; work: WorkKind; hex: HexId } }
  | { "work-ended": { side: Side; work: WorkKind; hex: HexId; built: boolean } }
  | { "works-supplied": { side: Side; hex: HexId; stock: { fuel?: number; stores?: number } } }
  | { "line-shelled": { side: Side; hex: HexId; rail: boolean; points: number; reading: number; cut: boolean } }
  | { "squadron-moved": { side: Side; squadron: number; path: HexId[]; towed: number } }
  | { "squadron-reserve": { side: Side; squadron: number; name: string; points: number; load: boolean } }
  | { "squadron-repaired": { side: Side; squadron: number; hex: HexId; weapon: string; dice: number[]; repaired: number } }
  | { "squadron-eliminated": { side: Side; squadron: number; hex: HexId; returns: number } }
  | { "loss-order-set": { piece: PieceId; weapons: string[] } }
  | { "broke-down": { piece: PieceId; weapon: string; reading: number; percent: number; points: number } }
  | { eliminated: { piece: PieceId } }
  | { withdrawn: { pieces: PieceId[]; motorisation: number } }
  | { "withdrawal-failed": { pieces: PieceId[]; reason: string } }
  | { "withdrawal-trucks": { trucks: TruckPoints } }
  | { "withdrawal-picked": { fills: string; pieces: PieceId[] } }
  | { "withdrawn-voluntarily": { piece: PieceId } }
  | { "returned-from-withdrawal": { piece: PieceId } }
  | { "forces-assigned": { side: Side; assignments?: Assignment[] } }
  | { "combat-cp": { piece: PieceId; cost: number } }
  | { "combat-cp-refunded": { piece: PieceId; cp: number; dp: number } }
  | { captured: { piece: PieceId; hex: HexId } }
  | { "game-over": { report: VictoryReport } };

/** A row of the Raid on Rommel Table (27.92, `cna_data::raid::RaidResult`). */
export type RaidResult = "axis-initiative-3-temporary" | "lrdg-eliminated" | "none" | "rommel-removed";

export interface Illegal {
  case: string;
  reason: string;
}

export type ApplyResult = { ok: Event[] } | { illegal: Illegal };

/** A preview's answer: `apply`'s, or `hidden` when the order rolls dice (the game's next rolls) or answers a sealed step (it would reveal the other side's answer). */
export type PreviewResult = ApplyResult | { hidden: "dice" | "sealed" };

/** What a legal-move query is for: the order the path will be sent as (`cna_game::reach::Purpose`). */
export type Purpose = "move" | "react" | "retreat-before-assault" | "forced-retreat" | "rail";

/** A hex a stack can end in (`cna_game::reach::Reach`). */
export interface Reach {
  /** The fuel the move owes under abstract supply, the whole stack's (32.22); 0 with the module off. */
  fuel: number;
  hex: HexId;
  /** What the stack pays in all, breaking off included. */
  cp: number;
  /** The hexes entered, cheapest first. */
  path: HexId[];
  /** The most DP any piece in the stack earns on the way. */
  dp: number;
  /** A known enemy ZOC: the move ends there. */
  ends_in_zoc: boolean;
  /** The engine may stop the stack short of it (an undeclared ZOC or a reaction on the way). */
  may_be_interrupted: boolean;
  /** A forced retreat only: hexes short of the order, paid for at 10 % of the raw points each (15.82). */
  short: number;
}

export type ReachResult = { ok: Reach[] } | { illegal: Illegal };

/** A gun-class unit that may take a position (`cna_game::combat::options::Gun`). */
export interface Gun {
  piece: PieceId;
  next_to_enemy: boolean;
}

/** A unit that may barrage, with its TOE and the enemy units it may target (`cna_game::combat::options::Firer`). */
export interface Firer {
  piece: PieceId;
  points: number;
  forward: boolean;
  targets: PieceId[];
  /** Abstract supply: the ammunition it owes (32.21), and whether no supply unit in range can pay it; 0 and false with the module off. */
  ammo: number;
  ammo_short: boolean;
  /** A ship (30.2x): the one point count it fires at each target; absent for a land unit. */
  ship_points?: Record<PieceId, number>;
}

/** A unit that may commit TOE points in step 4 (`cna_game::combat::options::Committer`). */
export interface Committer {
  piece: PieceId;
  points: number;
  anti_armour: boolean;
  anti_armour_targets: HexId[];
  close_assault_targets: HexId[];
  one_assault: boolean;
  /** Abstract supply: the ammunition it owes (32.21), and whether no supply unit in range can pay it; 0 and false with the module off. */
  ammo: number;
  ammo_short: boolean;
}

/** What the side to act may answer the pending sealed step with (`cna_game::combat::options::SealedOptions`). */
export type SealedOptions =
  | { "gun-positions": { guns: Gun[] } }
  | { barrage: { firers: Firer[] } }
  | { "assign-forces": { phasing: boolean; units: Committer[] } };

export type SealedOptionsResult = { ok: SealedOptions } | { illegal: Illegal };

/** `Game.view()`: the state minus `log` and `rng`, plus `to_act` and each piece's labels. */
export interface View {
  scenario: string;
  /** The Air Game, when it is on (`air_game`). */
  air?: AirView;
  rules_commit: string;
  /** The map sheets play is limited to; absent when the whole map is in play. */
  playable_sheets?: string[];
  ruleset: Record<string, number>;
  clock: Clock;
  initiative: Side | null;
  player_a: Side | null;
  weather: Weather;
  pieces: Record<PieceId, Piece>;
  pending: Pending | null;
  cycle: number;
  moved: PieceId[];
  zoc: Record<HexId, boolean>;
  continuing: PieceId[];
  shifted: PieceId[];
  /** `CombatSegment`; its sets serialise as arrays. The other side's sealed answers are redacted while the step is pending. */
  combat: {
    forward?: PieceId[];
    plots?: Partial<Record<Side, Fire[]>>;
    assignments?: Partial<Record<Side, Assignment[]>>;
    pinned?: PieceId[];
    retreated?: PieceId[];
    [k: string]: unknown;
  };
  over: VictoryReport | null;
  /** Abstract supply: motorisation points by hex id (or box), the side to act's own only. */
  motorisation?: Partial<Record<Side, Record<string, number>>>;
  /** The Logistics Game's supplies and trucks, the viewer's own (48.0); absent with the module off. */
  logistics?: LogisticsView;
  /** The Logistics Game, phase C: the side to act's engineers in a port it holds (55.22, 55.26). */
  harbour_engineers?: PieceId[];
  /** Foot units and 0+ guns of the side to act with first-line trucks (8.92). */
  truck_riders?: { piece: PieceId; riding: boolean; why_not: string | null }[];
  /** Logistics Game, the planner's own: a cargo plan to start from (56.2). */
  convoy_suggestion?: Shipment[];
  /** Logistics Game, phase J: the railway's open hexes, railhead first. */
  railway?: HexId[];
  /** Set-up: unattached motorisation points the viewer still places, each quota with the hexes it may go to (61.72, R-160). */
  motorisation_to_place?: Partial<Record<Side, { hexes: HexId[]; points: number }[]>>;
  /** Breakdown: broken-down vehicles by hex (21.4x), both sides', in the open. */
  broken_down?: Record<HexId, Wreck[]>;
  /** Destroyed-tank markers by hex (14.5x): the viewer's own only. */
  destroyed_tanks?: Record<HexId, Wreck[]>;
  /** Prisoner points by captor and hex (28.1x): open to both sides. */
  prisoners?: Partial<Record<Side, Record<HexId, number>>>;
  /** Prisoner points each captor has sent out of play (28.15). */
  prisoners_out?: Partial<Record<Side, number>>;
  /** Fortification levels changed from the map's (25.1x); a major city absent here is at its own. */
  fortifications?: Record<HexId, number>;
  /** Minefields by hex (26.1x); `real` is absent from the other side's until revealed. */
  minefields?: Record<HexId, { side: Side; real?: boolean; revealed?: boolean }>;
  /** Projects under way by hex (24.1x): open. */
  projects?: Record<HexId, Project>;
  /** Guard points by owner and hex (28.21): open. */
  guards?: Partial<Record<Side, Record<HexId, number>>>;
  /** Escapees by their own side and hex (28.25): open. */
  escapees?: Partial<Record<Side, Record<HexId, number>>>;
  /** Prisoner points each side has had back by escape or liberation (28.24). */
  escaped?: Partial<Record<Side, number>>;
  /** The Axis's convoy lanes in the order it fills them (32.63); the Axis's alone. Absent: the Tripoli lane. */
  convoy_lanes?: number[];
  /** Whether the Axis has rolled its 12 for Bizerta (55.17). */
  bizerta_open?: boolean;
  /** Phasing combat units told of an enemy raider in the hex they entered, and that hex (27.42): each may try to spot it there. */
  spot_chances?: Record<PieceId, HexId>;
  /** Units that have tried to spot a raider this OpStage, once each (27.44). */
  spot_tried?: PieceId[];
  /** Hexes prisoners marched into this phase H: they go no further (28.13). */
  marched?: HexId[];
  /** Repaired points by hex and weapon system waiting for a unit there to absorb them (22.5, 20.41), the side to act's own only. */
  repaired?: Partial<Record<Side, Record<HexId, Record<string, number>>>>;
  to_act: Side | null;
  /** The hexes the phasing player still has to assault in the close assault step; empty at any other moment. */
  assaults_to_resolve: HexId[];
  /** Close assault step: anti-armour points the phasing viewer aimed at a hex that held no armour and may move to the assault on it, at most `points` each (14.23). */
  anti_armour_releases?: { piece: PieceId; target: HexId; points: number }[];
  /** Phase C: the viewer's raider counters it may form now, each with a unit that may give the TOE point (27.13). */
  raider_formings?: { raider: PieceId; name: string | null; from: PieceId }[];
  /** Phase C: the viewer's units whose O/A notes date a shift of parent to this month, and the parent each joins (null: independent); the engine judges attachment and slots (19.24). */
  parent_shifts?: { piece: PieceId; to: PieceId | null }[];
  /** Phase C: the Axis viewer may plan its chariot raid now (30.41). */
  chariot_raid_plannable?: boolean;
  /** Phase C: the hexes the viewer may note a dummy tank formation in now (16.4x). */
  dummy_tank_options?: HexId[];
  /** The viewer's own dummy tank formations by side, its secret (16.4): the enemy's never reach it. */
  dummy_tanks?: Partial<Record<Side, HexId[]>>;
  /** The Commonwealth viewer, to act: the withdrawal picks it may make this OpStage (20.82, `cna_game::withdraw::PickOption`). */
  withdrawal_pick_options?: WithdrawalPick[];
  /** The Commonwealth, to act in a campaign game: the units it may withdraw voluntarily, those it may bring back, and its net withdrawal half-points (20.9, 64.75). */
  /** Pieces out of the game by withdrawal, as they left: the Commonwealth's own view (20.8x, 64.75). */
  withdrawn?: Record<PieceId, Piece>;
  squadrons?: { id: number; side: Side; at: Location; reserve?: Record<string, number>; returns?: number }[];
  squadron_moves?: [number, HexId[][]][];
  squadron_tow_moves?: [number, HexId[][]][];
  /** Where prisoners just taken may be moved, each a path (28.12). */
  shift_options?: HexId[][];
  squadron_repairs?: [number, string, number][];
  raid_options?: { piece: PieceId; hex: HexId; target: RaidKind }[];
  building_options?: { work: WorkKind; hex: HexId; builders: PieceId[]; stores: number; fuel: number }[];
  production?: {
    lots?: { side: Side; nation: string; item: string; points: number; turn: number; stage: number; port: string; landed?: boolean }[];
    training?: { side: Side; hex: HexId; name: string; points: number; left: number }[];
  };
  production_options?: { nation: string; item: string; name: string; room: number; turn: number; tonnage: number }[];
  replacement_moves?: { from: HexId; name: string; points: number; to: HexId[][] }[];
  voluntary_options?: { withdrawable: PieceId[]; returnable: PieceId[]; halves: number };
  land2_options?: LandOptions;
  /** The hexes the viewer may surrender now, and the enemy hexes to surrender them into (17.5). */
  surrender_options?: { hex: HexId; into: HexId[] }[];
  /** Phase L: the viewer's units that may patrol now, the points each may send and the hexes it may send them against (16.x). */
  patrol_options?: PatrolSource[];
  /** Phase E: the Commonwealth's ships that may be placed at sea and the hexes open to them (30.1x, `cna_game::fleet::StationOptions`). */
  station_options?: { ships: PieceId[]; hexes: HexId[] };
  /** Set-up: the hexes open to each of the viewer's set-up works, how many required ones are left, and whether a pass ends its set-up (59.12). */
  work_options?: WorkOptions;
  /** The scenario's roads and railroads finished at set-up, which the base map draws unfinished (`roads_built`). */
  built_hexsides?: { roads: [HexId, HexId][]; railroads: [HexId, HexId][] };
  /** Phase K: the facility rolls the phasing viewer may make (22.3x). */
  facility_repairs?: FacilityOffer[];
  /** Phase K: the destroyed tanks the phasing viewer may attempt (22.4x). */
  destroyed_tank_repairs?: DestroyedTankOffer[];
  /** Each warship's port record (30.1x), with the fleet module on. */
  fleet?: Record<PieceId, { at_sea?: number; owed?: number; stationed?: true; fired?: true }>;
}

/** A withdrawal's pick of `count` units of a slot kind (`cna_game::withdraw::PickOption`): `candidates` in the order the engine would take them, `picked` the pick made. */
export type WithdrawalPick = { fills: string; count: number; candidates: PieceId[]; picked?: PieceId[] };

/** One unit the phasing player may patrol with (`cna_game::patrol::PatrolSource`). */
export type PatrolSource = { piece: PieceId; hex: HexId; points: number; targets: HexId[] };

/** One patrol's dice and what came of them (`cna_game::patrol::PatrolReport`). */
export type PatrolReport = {
  side: Side;
  target: HexId;
  sources: [PieceId, number][];
  /** None when the target held no combat unit (16.31). */
  survival_die?: number;
  killed: number;
  captured: number;
  /** None for a patrol wiped out. */
  recon_die?: number;
  described?: { piece: PieceId; toe: number }[];
  objective_die: number;
  objective_killed: number;
  objective_captured: number;
};

/** Where the side setting up may place its set-up works (`cna_game::placed_works`). */
export type WorkOptions = { [K in WorkItem]?: HexId[] } & {
  required_left: number;
  /** Works the side may still place by choice (`up_to` rows and sets, R-161). */
  optional_left: number;
  may_pass: boolean;
};

// The Air Game (`air_game`): `AirOrder`, `AirEvent` and the `air` field of a view.

export interface AirFacility {
  id: string;
  name: string;
  side: Side;
  kind: "airfield" | "landing-strip" | "flying-boat-basin" | "flying-boat-alighting-area";
  hex: HexId | null;
  level: number;
}

export interface AirPlanes {
  type: string;
  name: string;
  class: "fighter" | "bomber";
  range: number;
  transfer_only: boolean;
  bomb: number;
  tac_air: number;
  can: { strafe: boolean; bomb: boolean; recon: boolean };
  facility: string;
  total: number;
  fuelled: number;
  armed: number;
  refitted: number;
}

export interface AirSquadron {
  id: string;
  side: Side;
  nation: string;
  ready: number;
  full: number;
  pilots: Record<string, number>;
  sorties: number;
  planes: AirPlanes[];
  down: number;
  lost: number;
}

export type BombTarget =
  | { troops: { hex: HexId; units?: PieceId[] } }
  | { "box-port": { facility: string } }
  | { trucks: { hex: HexId } }
  | { dump: { hex: HexId } }
  | { facility: { facility: string } }
  | { fortification: { hex: HexId } }
  | { ship: { ship: PieceId } }
  | { port: { hex: HexId } }
  | { mine: { hex: HexId } }
  | { road: { hex: HexId } }
  | { railway: { hex: HexId } }
  | { flak: { hex: HexId } };

export type StrafeTarget = { pipeline: { hex: HexId } } | { infantry: { hex: HexId } } | { trucks: { hex: HexId } } | { dump: { hex: HexId } } | { aircraft: { facility: string } } | { port: { hex: HexId } };

export type Mission = { transfer: { to: string } } | { bomb: { target: BombTarget } } | { strafe: { target: StrafeTarget } } | { recon: { hex: HexId } }
  | { transport: { to: string; unit: PieceId } }
  | { cap: { hex: HexId; offensive?: boolean } }
  | { "flak-suppression": { hex: HexId } }
  | { "convoy-recon": { lane: number } }
  | { "convoy-cap": { lane: number } }
  | { "convoy-bomb": { lane: number; torpedoes?: boolean } }
  | "malta-cap"
  | { "convoy-suppress": { lane: number } }
  | { "box-cap": { facility: string } }
  | { supply: { to: string; load: AirLoad } }
  | { airdrop: { hex: HexId; unit: PieceId } }
  | { "supply-drop": { hex: HexId; load: AirLoad } };

/** Supply points a transport sortie carries (42.3). */
export interface AirLoad {
  fuel: number;
  ammo: number;
  stores: number;
  water: number;
}

/** Orders for Malta outside the missions (44.15, 44.18). */
export type MaltaOrder = { "crew-trucks": { sgsu: string; convoy: PieceId; attach: boolean } } | { "malta-guns": { item: string } } | { "malta-move": { squadron: string; from: string; to: string; count: number } };

export interface Intercept {
  squadron: string;
  target: HexId;
  at: HexId;
}

export interface Scramble {
  squadron: string;
  from: string;
  count: number;
  hex: HexId;
  night?: boolean;
}

export interface Sortie {
  squadron: string;
  from: string;
  count: number;
  mission: Mission;
  night?: boolean;
}

export type AirOrder = MaltaOrder
  | { respond: { intercepts: Intercept[]; scrambles: Scramble[] } }
  | { engage: { fight: HexId[]; abort: { squadron: string; hex: HexId }[] } }
  | { "move-sgsu": { sgsu: string; to: HexId } }
  | { raid: { raider: PieceId; facility: string; planes: boolean } }
  | { base: { squadron: string; facility: string } }
  | { pilots: { from: string; to: string; rating: number; count: number } }
  | { fly: { sorties: Sortie[] } }
  | { plan: { squadrons: string[]; recon: Sortie[]; raid?: number } }
  | { refuel: { squadron: string } }
  | { arm: { squadron: string } }
  | { refit: { squadron: string } }
  | { tactics: AirTactics }
  | { fallback: { sgsu: string; to: Fallback | null } }
  | { "flak-reserve": { ammo: number } }
  | { "arrival-base": { facility: string | null } }
  | { "nominate-withdrawal": { squadrons: string[] } }
  | { "call-sgsu": { facility: string } }
  | "maintain-all";

/** A side's standing choices as attacker in air combat (45.23, 45.33). */
export interface AirTactics {
  surplus: "weakest" | "strongest" | "spread";
  screened: "spread" | "concentrate" | "leave";
}

/** A ground crew's standing order for when the enemy comes (35.12). */
export type Fallback = "hold" | { to: HexId };

/** What an air facility can draw on; null where there is no end of it. */
export type AirStock = Record<"fuel" | "ammo" | "stores" | "water", number | null>;

export interface AirView {
  /** Played with the Logistics Game: §47's supplies are off. */
  joint: boolean;
  /** The later air rules (41.8 and after) are played. */
  later?: boolean;
  /** Waiting anti-aircraft points that may go to Malta, by item (44.18). */
  malta_guns?: [string, number][];
  /** The side's own facilities' stocks (joint only); null for a base that never runs short. */
  stocks: Record<string, AirStock | null>;
  /** The Axis's own convoys at sea and their tonnage (joint only). */
  at_sea: { lane: number; tons: number }[];
  /** The side's ground crews left short this Operations Stage (35.14). */
  unsupplied: string[];
  facilities: AirFacility[];
  squadrons: AirSquadron[];
  sgsus: { id: string; side: Side; facility: string; squadron: string | null; hex: HexId | null; moved: boolean; fallback: Fallback | null }[];
  /** Where the side has its reinforcements land (34.81), if it has chosen. */
  arrival_base?: Partial<Record<Side, string>>;
  /** The Commonwealth's squadrons named to be withdrawn first (34.85). */
  withdraw_named?: string[];
  /** Squadron withdrawals still owed for want of planes in reach (34.85). */
  owed: { role: string; mark?: string; n: number; planes: number }[];
  /** The side's ground crews called and not yet arrived, by facility (34.82). */
  called: string[];
  /** Ammunition the side's guns keep back from flak (47.21), if any. */
  flak_reserve?: Partial<Record<Side, number>>;
  /** The side's own combat tactics, if it has set any. */
  tactics?: Partial<Record<Side, AirTactics>>;
  /** The side's own missions in the air. */
  flights: { side: Side; squadron: string; from: string; hex: HexId | null; mission: Mission; night: boolean; planes: number; fought: boolean }[];
  /** The hexes the enemy's missions are bound for (34.71). */
  /** 34.73: a counter a class of plane; never numbers or types. */
  contacts: { side: Side; hex: HexId; night: boolean; classes: ("fighter" | "bomber" | "transport")[] }[];
  /** 35.11: the enemy's ground crew counters, and nothing about them. */
  enemy_sgsus: { side: Side; hex: HexId }[];
  /** The interceptions open to the side looking (40.27). */
  intercepts: Intercept[];
  ports: Record<HexId, { lost: number; mines: number }>;
  roads_cut?: HexId[];
  rail_cut?: HexId[];
  committed: Partial<Record<Side, Sortie[]>>;
  pinned: PieceId[];
  unconfirmed: Side[];
  /** The side's own squadrons held for strategic missions (41.65). */
  strategic: string[];
  /** The Axis's convoys at sea, its own secret (47.6). */
  convoys: { lane: number; supply: number; depots: number; motorisation: number }[];
  /** Lanes where the Commonwealth has found a convoy (41.64). */
  found: number[];
  /** The side's own depot supply units (47.14). */
  depots: PieceId[];
  /** This Game-Turn's raid on Malta, the Axis's secret (44.24). */
  raid?: { level: number; in_play: number; outside: number } | null;
  /** By Axis type: how many may fly from Italy and Sicily, and join them from outside. */
  raid_allowance?: Record<string, [number, number]>;
}

export type AirEvent =
  | { based: { side: Side; squadron: string; facility: string } }
  | { "set-up-confirmed": { side: Side } }
  | { committed: { side: Side } }
  | { transferred: { side: Side; squadron: string; from: string; to: string; planes: number } }
  | { bombed: { side: Side; hex: HexId | null; target: string; points: number; reading: number; result: string } }
  | { strafed: { side: Side; hex: HexId | null; target: string; points: number; reading: number; result: number } }
  | { reconnoitred: { side: Side; hex: HexId; found: [string, number][] } }
  | { serviced: { side: Side; squadron: string; service: "refuel" | "arm" | "refit"; planes: number; reading: number | null } }
  | { "crash-landed": { side: Side; squadron: string; planes_saved: number; planes_lost: number; pilots_lost: number } }
  | { "emergency-flight": { side: Side; facility: string; escaped: number; caught: number } }
  | { overrun: { side: Side; facility: string } }
  | { repaired: { side: Side; hex: HexId; railway: boolean } }
  | { "sgsu-moved": { side: Side; sgsu: string; to: HexId } }
  | { "sgsu-lost": { side: Side; sgsu: string; planes: number } }
  | { carried: { side: Side; unit: PieceId; to: HexId } }
  | { raided: { side: Side; raider: PieceId; facility: string; die: number; levels: number; planes: number; raider_lost: boolean } }
  | { dogfight: { side: Side; hex: HexId } }
  | { "shot-down": { side: Side; aircraft: string; cause: string } }
  | { intercepted: { side: Side; hex: HexId } }
  | { scrambled: { side: Side; squadron: string; hex: HexId; success: boolean } }
  | { aborted: { side: Side; squadron: string; hex: HexId; allowed: boolean } }
  | { cancelled: { hex: HexId } }
  | { flak: { side: Side; hex: HexId; destroyed: number; aborted: number } }
  | { scouted: { side: Side; lane: number; found: boolean } }
  | { "convoy-sighted": { side: Side; lane: number; supply: number; depots: number; motorisation: number } }
  | { "convoy-struck": { side: Side; lane: number; bomb_points: number; reading: number; percent: number } }
  | { "convoy-lost": { side: Side; lane: number; supply: number; depots: number; motorisation: number } }
  | { drawn: { side: Side; facility: string; stock: { fuel: number; ammo: number; stores: number; water: number } } }
  | { unsupplied: { side: Side; sgsu: string } }
  | { "trucks-destroyed": { side: Side; piece: PieceId; points: number } }
  | { "convoy-weighed": { side: Side; lane: number; tons: number } }
  | { "convoy-cargo-lost": { side: Side; lane: number; stock: { fuel: number; ammo: number; stores: number; water: number }; trucks: { light: number; medium: number; heavy: number } } }
  | { "convoy-flak": { side: Side; lane: number; destroyed: number; aborted: number } }
  | { motorised: { side: Side; points: number; at: string } }
  | { "malta-level": { side: Side; level: number; dice: number; in_play: number; outside: number } }
  | { "malta-raided": { side: Side; facilities: string[] } }
  | { "malta-flak": { side: Side; facility: string; destroyed: number; aborted: number } }
  | { airlifted: { side: Side; from: string; to: string; stock: AirLoad; lost: AirLoad } }
  | { "box-flak": { side: Side; facility: string; destroyed: number; aborted: number } }
  | { "malta-built": { side: Side; facility: string; level: number } }
  | { reinforced: { side: Side; squadron: string; facility: string; planes: number } }
  | { "sgsu-arrived": { side: Side; sgsu: string; facility: string } }
  | { "pilot-arrived": { side: Side; squadron: string; rating: number } }
  | { withdrawn: { side: Side; squadron: string; planes: number; pilots: number } };
