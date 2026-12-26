//! The Logistics Game's long haul: units stock their own trucks at dumps,
//! supplies go by coastal ship, tactical shipping and rail, trucks come
//! out of the off-map boxes and engineers clear harbours. As elsewhere,
//! it reads only its own side's supplies and judges by trying.

use crate::supply::{SET_OUT_STORES, SPLIT_ABOVE, base_hexes, standing, trucks_to_spare};
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_data::off_map::OffMapPlace;
use cna_data::scenario::{OffMapBox, Side};
use cna_game::clock::Phase;
use cna_game::data::Data;
use cna_game::logistics::{ShipAt, Source, Stock, Supply};
use cna_game::order::Order;
use cna_game::piece::{Location, PieceId, PieceKind};
use cna_game::state::GameState;

/// Ports the Axis's coasters may serve the army from, front first.
const AXIS_FRONT: [&str; 4] = ["sollum", "bardia", "tobruk", "derna"];
const AXIS_REAR: [&str; 3] = ["tripoli", "benghazi", "tobruk"];
/// Ports the Commonwealth ships forward to.
const CW_FRONT: [&str; 3] = ["sollum", "tobruk", "mersa-matruh"];
/// Fuel a front port is to hold for the trucks.
const FRONT_FUEL: u32 = 500;
/// How near a unit must be for a port to count as serving it.
const SERVES: u16 = 8;

fn port_at(data: &Data, port: &str) -> Option<Location> {
    if port == "tripoli" {
        return Some(Location::Box(OffMapBox::Tripoli));
    }
    let name = if port == "alexandria" {
        "alexandria-west"
    } else {
        port
    };
    Some(Location::Hex(data.map.place(name)?.hex.clone()))
}

fn dump_stock(state: &GameState, side: Side, at: &Location) -> Stock {
    state
        .pieces
        .values()
        .filter(|p| p.side == side && p.location == *at)
        .filter_map(|p| state.logistics.dumps.get(&p.id))
        .fold(Stock::default(), |mut a, s| {
            a.add(*s);
            a
        })
}

/// Tries `order(points)` with fewer points until the engine takes it.
pub(crate) fn attempt_up_to(
    data: &Data,
    state: &mut GameState,
    side: Side,
    mut points: u32,
    order: impl Fn(u32) -> Order,
) -> Option<Move> {
    while points > 0 {
        if let Some(m) = attempt(data, state, side, order(points)) {
            return Some(m);
        }
        points = points * 2 / 3;
    }
    None
}

impl Ai {
    /// Whether `key` has had its turn this OpStage; it has now.
    pub(crate) fn once(&mut self, state: &GameState, key: String) -> bool {
        let stage = (state.clock.game_turn, state.clock.stage);
        if self.stage != Some(stage) {
            self.stage = Some(stage);
            self.done.clear();
        }
        self.done.insert(key)
    }

    /// The stores, ammunition and fuel wanted by the units within reach
    /// of `at` and not yet there.
    fn wanted_near(&mut self, data: &Data, state: &GameState, at: &HexId) -> Stock {
        let mut hexes: Vec<HexId> = [PieceKind::Combat, PieceKind::Hq]
            .into_iter()
            .flat_map(|k| standing(state, self.side, k))
            .map(|(_, h)| h)
            .filter(|h| self.roads.get(data, h, at) <= SERVES)
            .collect();
        hexes.sort();
        hexes.dedup();
        hexes.into_iter().fold(Stock::default(), |mut a, h| {
            a.add(state.supply_wants(data, self.side, &h));
            a
        })
    }

    /// Phase C: stock the units' own trucks, ship supplies forward and
    /// clear harbours.
    pub(crate) fn organise_freight(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if !state.modules.logistics_game || state.clock.phase != Phase::Organisation {
            return None;
        }
        self.recover_wrecks(data, state)
            .or_else(|| self.restock(data, state))
            .or_else(|| self.fit_out(data, state))
            .or_else(|| self.tactical_shipping(data, state))
            .or_else(|| self.clear_harbours(data, state))
    }

    /// Broken trucks by the roadside are taken in hand again.
    fn recover_wrecks(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let wrecked: Vec<HexId> = state.logistics.wrecks.keys().cloned().collect();
        for kind in [PieceKind::Convoy, PieceKind::Combat, PieceKind::Hq] {
            for (piece, hex) in standing(state, self.side, kind) {
                if wrecked.contains(&hex)
                    && self.once(state, format!("recover {piece}"))
                    && let Some(m) =
                        attempt(data, state, self.side, Order::RecoverTrucks { piece, hex })
                {
                    return Some(m);
                }
            }
        }
        None
    }

    /// A unit at a dump takes two turns' stores onto its own trucks, so
    /// that it may march and still eat. At the base its trucks are
    /// filled with the water and fuel they will march on as well.
    fn restock(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let mut units = standing(state, self.side, PieceKind::Combat);
        units.extend(standing(state, self.side, PieceKind::Hq));
        for (unit, hex) in units {
            if !state.logistics.lots.contains_key(&unit) {
                continue;
            }
            // Cairo and Alexandria give without a dump (57.0).
            let base = self.side == Side::Cw && base_hexes(data).contains(&hex);
            let toe = state.pieces[&unit].toe;
            // Those that are to walk from the base are filled for it.
            let full = base && trucks_to_spare(state, self.side);
            let points = state.truck_points(&unit).total();
            let cargo = state.logistics.lots[&unit].cargo;
            let tanks = state.logistics.held.get(&unit).map_or(0, |h| h.fuel);
            let wants = [
                (
                    Supply::Stores,
                    (toe * if full { SET_OUT_STORES } else { 8 }).saturating_sub(cargo.stores),
                ),
                (
                    Supply::Water,
                    (points * 8 + toe * 4).saturating_sub(cargo.water),
                ),
                (
                    Supply::Fuel,
                    (points * 16).saturating_sub(tanks + cargo.fuel),
                ),
            ];
            for (supply, want) in wants {
                let haul = supply == Supply::Stores || (full && points > 0);
                if !haul || !self.once(state, format!("stock {unit} {supply:?}")) {
                    continue;
                }
                let dump = standing(state, self.side, PieceKind::Dump)
                    .into_iter()
                    .find(|(d, h)| {
                        *h == hex
                            && state
                                .logistics
                                .dumps
                                .get(d)
                                .is_some_and(|s| s.get(supply) > 0)
                    })
                    .map(|(d, _)| d);
                let (from, held) = match dump {
                    Some(d) if !full => {
                        let held = state.logistics.dumps[&d].get(supply);
                        (Source::Dump(d), held)
                    }
                    _ if base => (Source::Base, u32::MAX),
                    _ => continue,
                };
                // What is pumped fills the tanks before it is cargo.
                let most = if supply == Supply::Fuel {
                    want.min(held)
                } else {
                    state.cargo_room(data, &unit, supply, want).min(held)
                };
                let order = |points| Order::TransferSupply {
                    from: from.clone(),
                    to: unit.clone(),
                    supply,
                    points,
                };
                if let Some(m) = attempt_up_to(data, state, self.side, most, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    fn tactical_shipping(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.side != Side::Cw {
            return None;
        }
        for port in CW_FRONT {
            let Some(Location::Hex(hex)) = port_at(data, port) else {
                continue;
            };
            if state.port_holder(port) != Side::Cw || !self.once(state, format!("ship {port}")) {
                continue;
            }
            let wanted = self.wanted_near(data, state, &hex);
            let dumped = dump_stock(state, self.side, &Location::Hex(hex));
            let (supply, short) = [Supply::Stores, Supply::Fuel, Supply::Ammo]
                .map(|s| (s, (wanted.get(s) * 2).saturating_sub(dumped.get(s))))
                .into_iter()
                .max_by_key(|(_, n)| *n)?;
            let order = |points| Order::ShipSupplies {
                from: "alexandria".into(),
                to: port.into(),
                supply,
                points,
            };
            if let Some(m) = attempt_up_to(data, state, self.side, short.min(3000), order) {
                return Some(m);
            }
        }
        None
    }

    fn clear_harbours(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let mut units = standing(state, self.side, PieceKind::Combat);
        units.extend(standing(state, self.side, PieceKind::Hq));
        for (piece, _) in units {
            if self.once(state, format!("clear {piece}"))
                && let Some(m) = attempt(data, state, self.side, Order::ClearPort { piece })
            {
                return Some(m);
            }
        }
        None
    }

    /// The truck convoy phase: trucks come out of the boxes and the
    /// coasters work the ports.
    pub(crate) fn move_freight(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.side != Side::Axis || state.clock.phase != Phase::TruckConvoy {
            return None;
        }
        self.leave_boxes(data, state)
            .or_else(|| self.work_ships(data, state))
    }

    /// Convoys in the off-map boxes or on the road from them go on to the
    /// map; one stays behind for the garrison.
    fn leave_boxes(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let mut away: Vec<PieceId> = state
            .pieces
            .values()
            .filter(|p| {
                p.side == self.side
                    && p.kind == PieceKind::Convoy
                    && matches!(p.location, Location::Box(_) | Location::Transit { .. })
            })
            .map(|p| p.id.clone())
            .collect();
        // The smallest is the one that stays; a big convoy by itself is
        // not left there for want of a second.
        away.sort_by_key(|id| (state.truck_points(id).total(), id.clone()));
        let stays = usize::from(
            away.first()
                .is_some_and(|id| away.len() > 1 || state.truck_points(id).total() <= SPLIT_ABOVE),
        );
        for convoy in away.into_iter().skip(stays) {
            if let Some(m) = self.fill_in_box(data, state, &convoy) {
                return Some(m);
            }
            if !self.once(state, format!("leave {convoy}")) {
                continue;
            }
            for to in [OffMapPlace::Nofilia, OffMapPlace::Tripolitania] {
                let order = Order::MoveOffMap {
                    pieces: vec![convoy.clone()],
                    to,
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Before it sets out from a box a convoy takes fuel for the road,
    /// without which it is stranded on the way, and what stores there are.
    fn fill_in_box(
        &mut self,
        data: &Data,
        state: &mut GameState,
        convoy: &PieceId,
    ) -> Option<Move> {
        let at = state.pieces.get(convoy)?.location.clone();
        if !matches!(at, Location::Box(_)) {
            return None;
        }
        for supply in [Supply::Fuel, Supply::Stores] {
            if !self.once(state, format!("fill {convoy} {supply:?}")) {
                continue;
            }
            let Some((dump, held)) = state
                .pieces
                .values()
                .filter(|p| p.side == self.side && p.location == at)
                .filter_map(|p| Some((&p.id, state.logistics.dumps.get(&p.id)?.get(supply))))
                .max_by_key(|(_, n)| *n)
                .map(|(id, n)| (id.clone(), n))
            else {
                continue;
            };
            let aboard = state
                .logistics
                .lots
                .get(convoy)
                .map_or(0, |l| l.cargo.get(supply));
            // A quarter of the load in fuel; stores in what room is left.
            let most = match supply {
                Supply::Fuel => state.cargo_capacity(data, convoy, supply) / 4,
                _ => u32::MAX,
            };
            let want = most.saturating_sub(aboard).min(held);
            let room = state.cargo_room(data, convoy, supply, want.min(100_000));
            let order = |points| Order::TransferSupply {
                from: Source::Dump(dump.clone()),
                to: convoy.clone(),
                supply,
                points,
            };
            if let Some(m) = attempt_up_to(data, state, self.side, room, order) {
                return Some(m);
            }
        }
        None
    }

    /// Each coaster carries stores from the best-stocked port in the rear
    /// to the front port that wants them.
    fn work_ships(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let ships: Vec<(String, ShipAt, Option<Supply>)> = state
            .logistics
            .sea
            .ships
            .iter()
            .map(|(id, s)| (id.clone(), s.at.clone(), s.cargo.map(|c| c.0)))
            .collect();
        let side = self.side;
        let ours = move |state: &GameState, port: &str| state.port_holder(port) == side;
        // What each front port is shortest of, of stores and fuel: fuel
        // weighs less a point, so four of it are reckoned one.
        let mut wants = Vec::new();
        for p in AXIS_FRONT {
            if !ours(state, p) {
                continue;
            }
            let Some(Location::Hex(hex)) = port_at(data, p) else {
                continue;
            };
            let wanted = self.wanted_near(data, state, &hex);
            let dumped = dump_stock(state, self.side, &Location::Hex(hex));
            // The convoys that work from the port must fill their tanks
            // there, so a stock is kept beyond what the units lack.
            for (supply, per, spare) in [(Supply::Stores, 1, 0), (Supply::Fuel, 4, FRONT_FUEL)] {
                let short = (wanted.get(supply) + spare).saturating_sub(dumped.get(supply));
                if short > 0 {
                    wants.push((short / per, supply, p));
                }
            }
        }
        wants.sort_by_key(|(n, s, p)| (std::cmp::Reverse(*n), *s != Supply::Stores, *p));
        let &(_, supply, target) = wants.first()?;
        let source_of = |target: &str, supply: Supply| {
            AXIS_REAR
                .into_iter()
                .filter(|p| *p != target && ours(state, p))
                .filter_map(|p| {
                    let at = port_at(data, p)?;
                    Some((dump_stock(state, side, &at).get(supply), p))
                })
                .max()
                .map(|(_, p)| p)
        };
        let source = source_of(target, supply)?;
        for (ship, at, cargo) in ships {
            let ShipAt::Port(port) = at else { continue };
            let sail = |to: &str| Order::SailShip {
                ship: ship.clone(),
                port: to.into(),
            };
            if let Some(carried) = cargo {
                // To where its own cargo is wanted most.
                let to = wants
                    .iter()
                    .find(|w| w.1 == carried)
                    .map_or(target, |w| w.2);
                let order = if port == to {
                    Order::UnloadShip { ship: ship.clone() }
                } else {
                    sail(to)
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            } else if port == source {
                let held = dump_stock(state, self.side, &port_at(data, source)?).get(supply);
                let most = state.ship_capacity(data, &ship, supply).min(held / 2);
                let order = |points| Order::LoadShip {
                    ship: ship.clone(),
                    supply,
                    points,
                };
                if let Some(m) = attempt_up_to(data, state, self.side, most, order) {
                    return Some(m);
                }
            } else if let Some(m) = attempt(data, state, self.side, sail(source)) {
                return Some(m);
            }
        }
        None
    }

    /// Phase J: the Commonwealth rails what its army is shortest of to
    /// the head of the line.
    pub(crate) fn rail_freight(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.side != Side::Cw || !self.once(state, "rail".into()) {
            return None;
        }
        let line = state.railhead_hexes(data);
        let (head, base) = (line.first()?.clone(), line.last()?.clone());
        let mut hexes: Vec<HexId> = [PieceKind::Combat, PieceKind::Hq]
            .into_iter()
            .flat_map(|k| standing(state, self.side, k))
            .map(|(_, h)| h)
            .collect();
        hexes.sort();
        hexes.dedup();
        let wanted = hexes.into_iter().fold(Stock::default(), |mut a, h| {
            a.add(state.supply_wants(data, self.side, &h));
            a
        });
        let dumped = dump_stock(state, self.side, &Location::Hex(head.clone()));
        let (supply, short) = [Supply::Stores, Supply::Fuel, Supply::Ammo]
            .map(|s| (s, (wanted.get(s) * 2).saturating_sub(dumped.get(s))))
            .into_iter()
            .max_by_key(|(_, n)| *n)?;
        let order = |points| Order::RailSupplies {
            from: base.clone(),
            to: head.clone(),
            supply,
            points,
        };
        attempt_up_to(data, state, self.side, short.min(12_000), order)
    }

    /// Hexes of road from `hex` to the nearest place an army can eat
    /// at: a stocked dump of ours, or a base.
    pub(crate) fn supply_reach(&mut self, data: &Data, state: &GameState, hex: &HexId) -> u16 {
        let dumps = standing(state, self.side, PieceKind::Dump)
            .into_iter()
            .filter(|(dump, _)| {
                state
                    .logistics
                    .dumps
                    .get(dump)
                    .is_some_and(|s| s.stores >= 50)
            })
            .map(|(_, h)| h);
        let bases = if self.side == Side::Cw {
            base_hexes(data)
        } else {
            Vec::new()
        };
        dumps
            .chain(bases)
            .map(|at| self.roads.get(data, hex, &at))
            .min()
            .unwrap_or(u16::MAX)
    }

    /// What supply adds to the worth of `hex` for units at `from`: a
    /// hungry stack is drawn to stocked dumps, and any stack is held back
    /// from going far beyond them.
    pub(crate) fn supply_pull_at(
        &mut self,
        data: &Data,
        state: &GameState,
        hungry: bool,
        hex: &HexId,
    ) -> f32 {
        if !state.modules.logistics_game {
            return 0.0;
        }
        let mut nearest = u16::MAX;
        for (dump, at) in standing(state, self.side, PieceKind::Dump) {
            if state
                .logistics
                .dumps
                .get(&dump)
                .is_some_and(|s| s.stores >= 50)
            {
                nearest = nearest.min(self.roads.get(data, hex, &at));
            }
        }
        if hungry {
            8.0 / (1.0 + f32::from(nearest.min(100)) / 4.0)
        } else {
            -f32::from(nearest.saturating_sub(6).min(20)) / 4.0
        }
    }
}
