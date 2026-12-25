// The Air Game's words for its orders and events (types in `types.ts`).
import { sideName } from "./clock";
import type { AirEvent, AirLoad, HexId, Mission, PieceId, Side } from "./types";

/** "Axis squadron 3" for `air:axis:s3`. */
export function squadronName(id: string): string {
  const [, side, n] = id.split(":");
  return `${sideName(side as Side)} squadron ${n.slice(1)}`;
}

const planes = (n: number) => `${n} ${n === 1 ? "plane" : "planes"}`;

const LANES: Record<number, string> = {
  1: "Sicily to Bizerta",
  2: "Sicily to Tripoli",
  3: "Italy to Benghazi",
  4: "Greece to Benghazi",
  5: "Greece to Tobruk",
  6: "Italy to Tobruk",
};

/** "lane 2 (Sicily to Tripoli)". */
export const laneName = (lane: number) => `lane ${lane} (${LANES[lane] ?? "?"})`;

export const LANE_NUMBERS = Object.keys(LANES).map(Number);

const cargo = (c: { supply: number; depots: number; motorisation: number }) => `${c.supply} supply units, ${c.depots} depots, ${c.motorisation} motorisation points`;

export function missionWords(m: Mission): string {
  if (typeof m === "object" && "airdrop" in m) return `airdrop a unit at ${m.airdrop.hex}`;
  if (typeof m === "object" && "supply-drop" in m) return `airdrop ${loadWords(m["supply-drop"].load)} at ${m["supply-drop"].hex}`;
  if (typeof m === "object" && "supply" in m) return `fly ${loadWords(m.supply.load)} to ${m.supply.to}`;
  if (typeof m === "object" && "box-cap" in m) return `cover over the ${boxName(m["box-cap"].facility)} box`;
  if (typeof m === "object" && "bomb" in m && "box-port" in m.bomb.target) return `bomb the port in the ${boxName(m.bomb.target["box-port"].facility)} box`;
  if (m === "malta-cap") return "cover over Malta";
  if ("convoy-suppress" in m) return `suppress the flak of convoy ${laneName(m["convoy-suppress"].lane)}`;
  if ("convoy-recon" in m) return `reconnoitre convoy ${laneName(m["convoy-recon"].lane)}`;
  if ("convoy-cap" in m) return `cover convoy ${laneName(m["convoy-cap"].lane)}`;
  if ("convoy-bomb" in m) return `${m["convoy-bomb"].torpedoes ? "torpedo" : "bomb"} convoy ${laneName(m["convoy-bomb"].lane)}`;
  if ("transfer" in m) return `transfer to ${m.transfer.to}`;
  if ("recon" in m) return `reconnoitre ${m.recon.hex}`;
  if ("transport" in m) return `fly ${m.transport.unit} to ${m.transport.to}`;
  if ("cap" in m) return `${m.cap.offensive ? "offensive" : "defensive"} patrol over ${m.cap.hex}`;
  if ("flak-suppression" in m) return `flak suppression at ${m["flak-suppression"].hex}`;
  const [verb, t] = "bomb" in m ? (["bomb", m.bomb.target] as const) : (["strafe", m.strafe.target] as const);
  const [kind, body] = Object.entries(t)[0] as [string, { hex?: HexId; facility?: string; ship?: PieceId }];
  return `${verb} ${kind} at ${body.hex ?? body.facility ?? body.ship}`;
}

/** "12 Fuel and 3 Ammunition Points", leaving out what is nil. */
export function supplies(s: { fuel: number; ammo: number; stores: number; water: number }): string {
  const parts = [
    [s.fuel, "Fuel"],
    [s.ammo, "Ammunition"],
    [s.stores, "Stores"],
    [s.water, "Water"],
  ]
    .filter(([n]) => n)
    .map(([n, name]) => `${n} ${name}`);
  return parts.length ? `${parts.join(", ")} Points` : "nothing";
}

/** Supply points in words, the empty kinds left out. */
export const loadWords = (l: AirLoad): string =>
  (
    [
      ["Fuel", l.fuel],
      ["Ammunition", l.ammo],
      ["Stores", l.stores],
      ["Water", l.water],
    ] as const
  )
    .filter(([, n]) => n > 0)
    .map(([what, n]) => `${n} ${what}`)
    .join(", ");

/** A Tripoli or Tunisia box (8.81). */
export const boxName = (id: string): string => ({ tripoli: "Tripoli", tripolitania: "Tripolitania", gabes: "Gabes", tunis: "Tunis" })[id] ?? id;

export function formatAirEvent(e: AirEvent): string {
  if ("based" in e) return `${squadronName(e.based.squadron)} is based at ${e.based.facility}.`;
  if ("set-up-confirmed" in e) return `${sideName(e["set-up-confirmed"].side)} air set-up is complete.`;
  if ("committed" in e) return `${sideName(e.committed.side)} has committed its air missions.`;
  if ("transferred" in e) {
    const d = e.transferred;
    return `${squadronName(d.squadron)}: ${planes(d.planes)} transfer from ${d.from} to ${d.to} (42.1).`;
  }
  if ("bombed" in e) {
    const d = e.bombed;
    return `${sideName(d.side)} bombs ${d.target}${d.hex ? ` at ${d.hex}` : ""}: ${d.points} bomb points, dice ${d.reading}, result ${d.result} (41.5).`;
  }
  if ("strafed" in e) {
    const d = e.strafed;
    return `${sideName(d.side)} strafes ${d.target}${d.hex ? ` at ${d.hex}` : ""}: ${d.points} TacAir points, dice ${d.reading}, result ${d.result} (40.8).`;
  }
  if ("reconnoitred" in e) {
    const d = e.reconnoitred;
    const found = d.found.map(([type, toe]) => `${type} (TOE ${toe})`).join(", ");
    return `Reconnaissance over ${d.hex}: ${found || "nothing learned"} (42.2).`;
  }
  if ("serviced" in e) {
    const d = e.serviced;
    const done = { refuel: "refuelled", arm: "armed", refit: "refitted" }[d.service];
    return `${squadronName(d.squadron)}: ${planes(d.planes)} ${done}${d.reading === null ? "" : `, die ${d.reading}`} (38.0).`;
  }
  if ("crash-landed" in e) {
    const d = e["crash-landed"];
    return `${squadronName(d.squadron)} crash-lands: ${planes(d.planes_saved)} repairable, ${d.planes_lost} lost, ${d.pilots_lost} pilots lost (37.23).`;
  }
  if ("emergency-flight" in e) {
    const d = e["emergency-flight"];
    return `Emergency flight from ${d.facility}: ${planes(d.escaped)} away, ${d.caught} still there (37.3).`;
  }
  if ("repaired" in e) {
    const d = e.repaired;
    return `${sideName(d.side)} rebuilds the ${d.railway ? "railway" : "road"} at ${d.hex} (24.5).`;
  }
  if ("sgsu-moved" in e) return `${sideName(e["sgsu-moved"].side)} ground crew moves to ${e["sgsu-moved"].to} (35.12).`;
  if ("sgsu-lost" in e) {
    const d = e["sgsu-lost"];
    return `${sideName(d.side)} ground crew is caught; ${planes(d.planes)} captured (35.27).`;
  }
  if ("carried" in e) return `${e.carried.unit} is flown to ${e.carried.to} (42.3).`;
  if ("raided" in e) {
    const d = e.raided;
    return `${sideName(d.side)} raiders attack air facility ${d.facility}, die ${d.die}: ${d.levels} levels, ${planes(d.planes)} destroyed${d.raider_lost ? ", raiders lost" : ""} (27.5).`;
  }
  if ("dogfight" in e) return `Air combat over ${e.dogfight.hex}; ${sideName(e.dogfight.side)} attacks (45.16).`;
  if ("shot-down" in e) {
    const d = e["shot-down"];
    return `${sideName(d.side)} ${d.aircraft.split(":").pop()} brought down by ${d.cause}.`;
  }
  if ("intercepted" in e) return `${sideName(e.intercepted.side)} patrol intercepts at ${e.intercepted.hex} (40.27).`;
  if ("scrambled" in e) {
    const d = e.scrambled;
    return `${squadronName(d.squadron)} scrambles to ${d.hex}: ${d.success ? "contact" : "no contact"} (40.3).`;
  }
  if ("aborted" in e) {
    const d = e.aborted;
    return `${squadronName(d.squadron)} ${d.allowed ? "aborts" : "cannot abort"} at ${d.hex} (39.3).`;
  }
  if ("scouted" in e) return `Convoy reconnaissance over ${laneName(e.scouted.lane)}: ${e.scouted.found ? "a convoy" : "no convoy"} (42.5).`;
  if ("convoy-sighted" in e) return `The convoy in ${laneName(e["convoy-sighted"].lane)} carries ${cargo(e["convoy-sighted"])} (47.63).`;
  if ("convoy-struck" in e) {
    const d = e["convoy-struck"];
    return `${sideName(d.side)} bombs the convoy in ${laneName(d.lane)}: ${d.bomb_points} bomb points, dice ${d.reading}, ${d.percent}% (41.66).`;
  }
  if ("convoy-lost" in e) return `The convoy in ${laneName(e["convoy-lost"].lane)} loses ${cargo(e["convoy-lost"])} (47.65).`;
  if ("drawn" in e) return `${e.drawn.facility} draws ${supplies(e.drawn.stock)} (38.0).`;
  if ("unsupplied" in e) return `A ground crew goes short and can refit nothing this Operations Stage (35.14).`;
  if ("trucks-destroyed" in e) return `${e["trucks-destroyed"].points} truck points destroyed from the air (41.32).`;
  if ("convoy-weighed" in e) return `The convoy in ${laneName(e["convoy-weighed"].lane)} is about ${e["convoy-weighed"].tons} tons (42.53).`;
  if ("convoy-cargo-lost" in e) {
    const d = e["convoy-cargo-lost"];
    const trucks = d.trucks.light + d.trucks.medium + d.trucks.heavy;
    return `The convoy in ${laneName(d.lane)} loses ${supplies(d.stock)}${trucks ? ` and ${trucks} truck points` : ""} (41.67).`;
  }
  if ("convoy-flak" in e) {
    const d = e["convoy-flak"];
    return `The ships' flak in ${laneName(d.lane)}: ${d.destroyed} down, ${d.aborted} turned back (56.16).`;
  }
  if ("motorised" in e) return `${e.motorised.points} motorisation points land at ${e.motorised.at} (47.53).`;
  if ("malta-level" in e) {
    const d = e["malta-level"];
    return `Malta raid at level ${d.level}, dice ${d.dice}: ${d.in_play}% of the force in Italy and Sicily, ${d.outside}% more from outside the game (44.25).`;
  }
  if ("malta-raided" in e) return `The Axis raids Malta: ${e["malta-raided"].facilities.join(", ") || "fighters only"} (44.0).`;
  if ("malta-flak" in e) {
    const d = e["malta-flak"];
    return `Malta's flak over ${d.facility}: ${d.destroyed} down, ${d.aborted} turned back (44.18).`;
  }
  if ("airlifted" in e) {
    const d = e.airlifted;
    const gone = loadWords(d.lost);
    return `${sideName(d.side)} flies ${loadWords(d.stock) || "nothing"} from ${d.from} to ${d.to}${gone ? `; ${gone} lost on the way` : ""} (42.3).`;
  }
  if ("box-flak" in e) {
    const d = e["box-flak"];
    return `The guns of the ${boxName(d.facility)} box: ${d.destroyed} down, ${d.aborted} turned back (41.85).`;
  }
  if ("malta-built" in e) return `${e["malta-built"].facility} on Malta is built up to level ${e["malta-built"].level} (44.13).`;
  if ("reinforced" in e) {
    const d = e.reinforced;
    return `${d.planes} aircraft join ${squadronName(d.squadron)} at ${d.facility} (34.84).`;
  }
  if ("sgsu-arrived" in e) return `A ground crew arrives at ${e["sgsu-arrived"].facility} (34.82).`;
  if ("pilot-arrived" in e) return `A pilot rated ${e["pilot-arrived"].rating} joins ${squadronName(e["pilot-arrived"].squadron)} (34.83).`;
  if ("withdrawn" in e) {
    const d = e.withdrawn;
    return `${d.planes} aircraft${d.pilots ? ` and ${d.pilots} pilots` : ""} of ${squadronName(d.squadron)} are withdrawn (34.85).`;
  }
  if ("cancelled" in e) return `Neither side will fight over ${e.cancelled.hex}: the missions there go home (45.14).`;
  if ("flak" in e) {
    const d = e.flak;
    return `${sideName(d.side)} flak at ${d.hex}: ${d.destroyed} down, ${d.aborted} turned back (46.0).`;
  }
  const d = e.overrun;
  return `${sideName(d.side)} air facility ${d.facility} is overrun (36.15).`;
}
