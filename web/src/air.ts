// The Air Game's words for its orders and events (types in `types.ts`).
import { sideName } from "./clock";
import type { AirEvent, HexId, Mission, PieceId, Side } from "./types";

/** "Axis squadron 3" for `air:axis:s3`. */
export function squadronName(id: string): string {
  const [, side, n] = id.split(":");
  return `${sideName(side as Side)} squadron ${n.slice(1)}`;
}

const planes = (n: number) => `${n} ${n === 1 ? "plane" : "planes"}`;

export function missionWords(m: Mission): string {
  if ("transfer" in m) return `transfer to ${m.transfer.to}`;
  if ("recon" in m) return `reconnoitre ${m.recon.hex}`;
  if ("transport" in m) return `fly ${m.transport.unit} to ${m.transport.to}`;
  if ("cap" in m) return `${m.cap.offensive ? "offensive" : "defensive"} patrol over ${m.cap.hex}`;
  if ("flak-suppression" in m) return `flak suppression at ${m["flak-suppression"].hex}`;
  const [verb, t] = "bomb" in m ? (["bomb", m.bomb.target] as const) : (["strafe", m.strafe.target] as const);
  const [kind, body] = Object.entries(t)[0] as [string, { hex?: HexId; facility?: string; ship?: PieceId }];
  return `${verb} ${kind} at ${body.hex ?? body.facility ?? body.ship}`;
}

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
  if ("cancelled" in e) return `Neither side will fight over ${e.cancelled.hex}: the missions there go home (45.14).`;
  if ("flak" in e) {
    const d = e.flak;
    return `${sideName(d.side)} flak at ${d.hex}: ${d.destroyed} down, ${d.aborted} turned back (46.0).`;
  }
  const d = e.overrun;
  return `${sideName(d.side)} air facility ${d.facility} is overrun (36.15).`;
}
