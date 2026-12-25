//! The Logistics Game's housekeeping: draw wells for the thirsty, drive
//! the convoys to whoever is short, unload them there (into a dump, built
//! if need be) and fill them again at a dump or the base.
//!
//! It reads only its own side's supplies, and judges by trying: a refused
//! order changes nothing.

use crate::intel::Intel;
use crate::movement::due_to_withdraw;
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_data::schedule::Kind;
use cna_data::time::GameTime;
use cna_game::clock::Phase;
use cna_game::data::Data;
use cna_game::event::Event;
use cna_game::logistics::{SUPPLIES, Source, Stock, Supply, TruckPoints};
use cna_game::order::Order;
use cna_game::piece::{Location, PieceId, PieceKind};
use cna_game::reach::Purpose;
use cna_game::state::GameState;
use std::collections::{BTreeMap, BTreeSet};

/// Stores first: an army starves where they are not, and water is mostly
/// drawn on the spot.
const BY_NEED: [Supply; 4] = [Supply::Stores, Supply::Water, Supply::Fuel, Supply::Ammo];
/// A load worth driving somewhere.
const WORTH_CARRYING: u32 = 20;
/// The convoys an army would rather run: more of them reach more hexes.
const CONVOYS: usize = 20;
/// A convoy of fewer truck points than this is not worth splitting.
pub(crate) const SPLIT_ABOVE: u32 = 20;
/// A convoy of fewer truck points than this carries nothing worth the
/// journey: it joins another, and is not counted among the convoys.
const HUSK: u32 = 5;
/// Units left without trucks in each base hex, to hold it.
const GARRISON: usize = 4;
/// Truck points the convoys keep however many units want trucks.
const KEPT_IN_CONVOY: u32 = 150;
/// Stores a TOE point sets out from the base with: four Game-Turns of
/// rations (51.11), for the walk to the front.
pub(crate) const SET_OUT_STORES: u32 = 16;
/// Truck points in all from which the Commonwealth has some to spare.
const TRUCKS_TO_SPARE: u32 = 700;
/// Store Points a medium truck point carries (54.2).
const STORES_PER_POINT: u32 = 15;
/// Stores a dump costs to lay out (R-018).
const DUMP_STORES: u32 = 10;
/// Water a truck point's convoy keeps back for its own wheels (52.4x):
/// several stages' worth.
const WATER_PER_TRUCK: u32 = 8;

/// Game-Turns ahead for which truck points are held at the base for a
/// Commonwealth withdrawal: long enough to drive them back.
const WITHDRAWAL_AHEAD: u8 = 4;

/// Truck value in half points (R-157): light a half, medium 1, heavy 2.
fn halves(t: TruckPoints) -> u32 {
    t.light + 2 * t.medium + 4 * t.heavy
}

/// Cairo and Alexandria, where a withdrawal leaves from (20.83).
pub(crate) fn base_hexes(data: &Data) -> Vec<HexId> {
    ["cairo", "alexandria-east", "alexandria-west"]
        .iter()
        .filter_map(|p| data.map.place(p))
        .map(|p| p.hex.clone())
        .collect()
}

pub(crate) fn total(s: Stock) -> u32 {
    SUPPLIES.iter().map(|k| s.get(*k)).sum()
}

/// What a convoy will not give away: enough to go on moving.
fn reserve(data: &Data, state: &GameState, convoy: &PieceId) -> Stock {
    Stock {
        water: state.truck_points(convoy).total() * WATER_PER_TRUCK,
        fuel: state.cargo_capacity(data, convoy, Supply::Fuel) / 8,
        ..Stock::default()
    }
}

/// The truck points a unit sets out with: room for its stores and, where
/// trucks carry infantry, for itself (54.2) and a little fuel and water.
fn wanted(state: &GameState, unit: &PieceId) -> u32 {
    let stores = (state.pieces[unit].toe * SET_OUT_STORES).div_ceil(STORES_PER_POINT) + 1;
    match state.truck_points_to_carry(unit) {
        0 => stores,
        men => stores + men + 2,
    }
}

/// About `points` truck points out of `have`, medium ones first.
fn portion(have: TruckPoints, points: u32) -> TruckPoints {
    let medium = have.medium.min(points);
    let heavy = have.heavy.min((points - medium).div_ceil(2));
    let light = have
        .light
        .min(points.saturating_sub(medium + 2 * heavy) * 3);
    TruckPoints {
        light,
        medium,
        heavy,
    }
}

/// Whether the Commonwealth has truck points enough to walk its army
/// from the base on its own trucks as well as supply it. With fewer, the
/// march measured worse than staying: more units went hungry.
pub(crate) fn trucks_to_spare(state: &GameState, side: Side) -> bool {
    side == Side::Cw
        && state
            .pieces
            .values()
            .filter(|p| p.side == side && !matches!(p.location, Location::Eliminated))
            .map(|p| state.truck_points(&p.id).total())
            .sum::<u32>()
            >= TRUCKS_TO_SPARE
}

/// `side`'s pieces of one kind not lost, wherever they are.
fn standing_anywhere(
    state: &GameState,
    side: Side,
    kind: PieceKind,
) -> impl Iterator<Item = &PieceId> {
    state
        .pieces
        .values()
        .filter(move |p| p.side == side && p.kind == kind)
        .filter(|p| !matches!(p.location, Location::Eliminated))
        .map(|p| &p.id)
}

/// Where each of `side`'s pieces of one kind stands.
pub(crate) fn standing(state: &GameState, side: Side, kind: PieceKind) -> Vec<(PieceId, HexId)> {
    state
        .pieces
        .values()
        .filter(|p| p.side == side && p.kind == kind)
        .filter_map(|p| Some((p.id.clone(), p.hex()?.clone())))
        .collect()
}

impl Ai {
    /// One piece of supply work where things stand, if there is any.
    pub(crate) fn handle_supplies(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if !state.modules.logistics_game {
            return None;
        }
        self.gather_husks(data, state)
            .or_else(|| self.split_convoys(data, state))
            .or_else(|| self.set_trucks_aside(data, state))
            .or_else(|| self.draw_wells(data, state))
            .or_else(|| self.unload(data, state))
            .or_else(|| self.load(data, state))
    }

    /// The month's cargo, as the engine suggests it from the army's needs
    /// and each port's room (56.2).
    pub(crate) fn plan_convoys(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let &turn = state.logistics.sea.open.keys().next()?;
        let shipments = state.suggested_convoys(data, turn);
        attempt(
            data,
            state,
            self.side,
            Order::PlanConvoys { turn, shipments },
        )
    }

    /// Phase C: what breakdown has left of a convoy joins the biggest
    /// convoy standing with it (53.11).
    fn gather_husks(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if state.clock.phase != Phase::Organisation {
            return None;
        }
        let mut convoys: Vec<(u32, PieceId, Location)> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.kind == PieceKind::Convoy)
            .filter(|p| matches!(p.location, Location::Hex(_) | Location::Box(_)))
            .map(|p| {
                (
                    state.truck_points(&p.id).total(),
                    p.id.clone(),
                    p.location.clone(),
                )
            })
            .collect();
        // What a withdrawal has left at the base stays as it was split.
        if self.withdrawal_need(data, state) > 0 {
            let base = base_hexes(data);
            convoys.retain(|(.., l)| !matches!(l, Location::Hex(h) if base.contains(h)));
        }
        convoys.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (points, husk, at) in convoys.iter().rev() {
            if *points >= HUSK {
                break;
            }
            for (_, to, _) in convoys.iter().filter(|(_, to, l)| to != husk && l == at) {
                let order = Order::AttachTrucks {
                    convoy: husk.clone(),
                    piece: to.clone(),
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Phase C: the biggest convoy gives half its trucks to a new one
    /// while there are too few.
    fn split_convoys(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let convoys: Vec<PieceId> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.kind == PieceKind::Convoy)
            .filter(|p| !matches!(p.location, Location::Eliminated))
            .map(|p| p.id.clone())
            .collect();
        // Those lost, and the husks, are no convoys to speak of.
        let working = convoys
            .iter()
            .filter(|id| state.truck_points(id).total() >= HUSK)
            .count();
        if state.clock.phase != Phase::Organisation || working >= CONVOYS {
            return None;
        }
        let piece = convoys
            .into_iter()
            .max_by_key(|id| (state.truck_points(id).total(), id.clone()))?;
        let have = state.truck_points(&piece);
        if have.total() <= SPLIT_ABOVE {
            return None;
        }
        let trucks = TruckPoints {
            light: have.light / 2,
            medium: have.medium / 2,
            heavy: have.heavy / 2,
        };
        attempt(
            data,
            state,
            self.side,
            Order::DetachTrucks {
                piece,
                trucks,
                cargo: Stock::default(),
            },
        )
    }

    /// The truck value the coming withdrawals on its own schedule take,
    /// in half points (R-157).
    fn withdrawal_need(&self, data: &Data, state: &GameState) -> u32 {
        let m = &state.modules;
        if self.side != Side::Cw || !(m.withdrawals && m.logistics_game && m.withdrawal_trucks) {
            return 0;
        }
        let now = GameTime::new(state.clock.game_turn, state.clock.stage);
        data.schedule
            .rows()
            .filter(|r| r.side == Side::Cw && r.kind == Kind::Withdraws)
            .filter(|r| r.at >= now && r.at.game_turn <= now.game_turn + WITHDRAWAL_AHEAD)
            .filter_map(|r| r.transport)
            .map(|t| 2 * t.truck_value)
            .sum()
    }

    /// The convoys at the base that stay there to cover `need`, the
    /// smallest first, and what they are worth.
    fn held_back(&self, data: &Data, state: &GameState, need: u32) -> (BTreeSet<PieceId>, u32) {
        let base = base_hexes(data);
        let mut here: Vec<(u32, PieceId)> = standing(state, self.side, PieceKind::Convoy)
            .into_iter()
            .filter(|(_, h)| base.contains(h))
            .map(|(id, _)| (halves(state.truck_points(&id)), id))
            .collect();
        here.sort();
        let (mut held, mut worth) = (BTreeSet::new(), 0);
        for (value, id) in here {
            if worth >= need {
                break;
            }
            worth += value;
            held.insert(id);
        }
        (held, worth)
    }

    /// Phase C: a convoy far bigger than a withdrawal needs leaves only
    /// that much waiting.
    fn set_trucks_aside(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let need = self.withdrawal_need(data, state);
        if state.clock.phase != Phase::Organisation || need == 0 {
            return None;
        }
        let (held, worth) = self.held_back(data, state, need);
        if worth <= need + need / 2 + 8 {
            return None;
        }
        let piece = held
            .into_iter()
            .max_by_key(|id| (halves(state.truck_points(id)), id.clone()))?;
        let have = state.truck_points(&piece);
        let light = have.light.min(need);
        let medium = have.medium.min((need - light).div_ceil(2));
        let heavy = have
            .heavy
            .min(need.saturating_sub(light + 2 * medium).div_ceil(4));
        attempt(
            data,
            state,
            self.side,
            Order::DetachTrucks {
                piece,
                trucks: TruckPoints {
                    light,
                    medium,
                    heavy,
                },
                cargo: Stock::default(),
            },
        )
    }

    /// Phase C: units standing truckless at the base are given trucks of
    /// their own, to carry the stores they march on (53.11),
    /// a parent's units together. Some are left as they are, to hold the
    /// base, and the convoys keep enough to go on supplying the front.
    pub(crate) fn first_line(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if !state.modules.logistics_game || state.clock.phase != Phase::Organisation {
            return None;
        }
        if let Some((convoy, to)) = self.fitting.take()
            && let Some(m) = attempt(
                data,
                state,
                self.side,
                Order::AttachTrucks { convoy, piece: to },
            )
        {
            return Some(m);
        }
        if !trucks_to_spare(state, self.side) {
            return None;
        }
        let convoys: u32 = standing_anywhere(state, self.side, PieceKind::Convoy)
            .map(|id| state.truck_points(id).total())
            .sum();
        let owed = self.withdrawal_need(data, state).div_ceil(2);
        let leaving = due_to_withdraw(data, state, self.side);
        for hex in base_hexes(data) {
            let mut units = standing(state, self.side, PieceKind::Combat);
            units.extend(standing(state, self.side, PieceKind::Hq));
            units.retain(|(id, h)| {
                *h == hex
                    && !leaving.contains(id)
                    && state.truck_points(id).total() < wanted(state, id)
                    && state.pieces[id].toe > 0
            });
            units.sort_by_key(|(id, _)| (state.pieces[id].attached_to.clone(), id.clone()));
            let spare = units.len().saturating_sub(GARRISON);
            for (unit, _) in units.into_iter().take(spare) {
                let need = wanted(state, &unit) - state.truck_points(&unit).total();
                if convoys < need + owed + KEPT_IN_CONVOY {
                    return None;
                }
                let convoy = standing(state, self.side, PieceKind::Convoy)
                    .into_iter()
                    .filter(|(id, h)| *h == hex && state.truck_points(id).total() >= need)
                    .map(|(id, _)| (state.truck_points(&id).total(), id))
                    .min();
                let Some((total, convoy)) = convoy else {
                    break;
                };
                if !self.once(state, format!("fit {unit}")) {
                    continue;
                }
                if total < need + HUSK {
                    let order = Order::AttachTrucks {
                        convoy,
                        piece: unit,
                    };
                    if let Some(m) = attempt(data, state, self.side, order) {
                        return Some(m);
                    }
                    continue;
                }
                let order = Order::DetachTrucks {
                    trucks: portion(state.truck_points(&convoy), need),
                    piece: convoy,
                    cargo: Stock::default(),
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    self.fitting = m.events.iter().find_map(|e| match e {
                        Event::TrucksMoved { to, .. } => Some((to.clone(), unit.clone())),
                        _ => None,
                    });
                    return Some(m);
                }
            }
        }
        None
    }

    fn draw_wells(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let pieces: Vec<PieceId> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && state.may_draw_here(data, &p.id))
            .map(|p| p.id.clone())
            .collect();
        // Asked once a hex: a refused order changes nothing.
        let mut wants: BTreeMap<HexId, bool> = BTreeMap::new();
        for piece in pieces {
            let p = &state.pieces[&piece];
            let Some(hex) = p.hex() else { continue };
            // A convoy low on its own water fills up, and no other: a
            // well's water, gathered turn after turn, would leave no room
            // for stores. Others draw only when short.
            let short = *wants
                .entry(hex.clone())
                .or_insert_with(|| state.supply_wants(data, self.side, hex).water > 0);
            let room = p.kind == PieceKind::Convoy
                && state
                    .logistics
                    .lots
                    .get(&piece)
                    .map_or(0, |l| l.cargo.water)
                    < reserve(data, state, &piece).water;
            if (short || room)
                && let Some(m) = attempt(data, state, self.side, Order::DrawWater { piece })
            {
                return Some(m);
            }
        }
        None
    }

    /// Convoys with not a drop of fuel, which only another can set going
    /// again where there is no dump, and what each could do with.
    fn stranded(&self, data: &Data, state: &GameState) -> Vec<(PieceId, HexId, u32)> {
        standing(state, self.side, PieceKind::Convoy)
            .into_iter()
            .filter(|(id, _)| {
                state.logistics.held.get(id).is_none_or(|h| h.fuel == 0)
                    && state
                        .logistics
                        .lots
                        .get(id)
                        .is_some_and(|l| l.cargo.fuel == 0)
            })
            .map(|(id, h)| {
                let want = state.cargo_capacity(data, &id, Supply::Fuel) / 8;
                (id, h, want)
            })
            .filter(|(.., want)| *want > 0)
            .collect()
    }

    /// A convoy gives the hex it stands in what the hex is short of.
    fn unload(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        // Good until an order is taken, and then this is left.
        let fields = self.field_needs(data, state);
        let stranded = self.stranded(data, state);
        for (convoy, hex) in standing(state, self.side, PieceKind::Convoy) {
            let mut want = state.supply_wants(data, self.side, &hex);
            let dry: Vec<&PieceId> = stranded
                .iter()
                .filter(|(id, h, _)| *h == hex && *id != convoy)
                .map(|(id, ..)| id)
                .collect();
            want.fuel += stranded
                .iter()
                .filter(|(id, h, _)| *h == hex && *id != convoy)
                .map(|(.., fuel)| *fuel)
                .sum::<u32>();
            // An air facility's needs are met through its dump (38.2).
            if let Some(air) = fields.get(&hex) {
                want.add(air.want);
            }
            let mut cargo = state.logistics.lots.get(&convoy).map(|l| l.cargo)?;
            let keep = reserve(data, state, &convoy);
            // Water beyond anything it might be asked for is put down, to
            // make room.
            let most = keep
                .water
                .saturating_add(state.cargo_capacity(data, &convoy, Supply::Water) / 4);
            if cargo.water > most
                && let Some((dump, _)) = standing(state, self.side, PieceKind::Dump)
                    .into_iter()
                    .find(|(_, h)| *h == hex)
                && let Some(m) = attempt(
                    data,
                    state,
                    self.side,
                    Order::TransferSupply {
                        from: Source::Trucks(convoy.clone()),
                        to: dump,
                        supply: Supply::Water,
                        points: cargo.water - most,
                    },
                )
            {
                return Some(m);
            }
            for s in SUPPLIES {
                *cargo.get_mut(s) = cargo.get(s).saturating_sub(keep.get(s));
            }
            if !SUPPLIES.iter().any(|s| want.get(*s).min(cargo.get(*s)) > 0) {
                continue;
            }
            let dump = standing(state, self.side, PieceKind::Dump)
                .into_iter()
                .find(|(_, h)| *h == hex)
                .map(|(id, _)| id);
            if dump.is_none()
                && cargo.stores >= DUMP_STORES
                && let Some(m) = attempt(
                    data,
                    state,
                    self.side,
                    Order::BuildDump {
                        piece: convoy.clone(),
                        dummy: false,
                    },
                )
            {
                return Some(m);
            }
            let mut targets: Vec<PieceId> = dump.into_iter().collect();
            // Without a dump, the units' own tanks, pouches and trucks.
            targets.extend(
                state
                    .pieces
                    .values()
                    .filter(|p| {
                        p.side == self.side
                            && matches!(p.kind, PieceKind::Combat | PieceKind::Hq)
                            && p.hex() == Some(&hex)
                    })
                    .map(|p| p.id.clone()),
            );
            targets.extend(dry.into_iter().cloned());
            for supply in BY_NEED {
                let most = want.get(supply).min(cargo.get(supply));
                if most == 0 {
                    continue;
                }
                for to in &targets {
                    // All of it, or what will fit.
                    let mut points = most;
                    while points > 0 {
                        let order = Order::TransferSupply {
                            from: Source::Trucks(convoy.clone()),
                            to: to.clone(),
                            supply,
                            points,
                        };
                        if let Some(m) = attempt(data, state, self.side, order) {
                            self.unloaded.insert((hex.clone(), supply));
                            return Some(m);
                        }
                        points /= 4;
                    }
                }
            }
        }
        None
    }

    /// An empty convoy by a stocked dump, or at the base, takes a load for
    /// whoever is short elsewhere.
    fn load(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let short = self.shortages(data, state);
        let needs = self.field_needs(data, state);
        let air: Vec<Stock> = needs.values().map(|n| n.want).collect();
        let needed = short.values().fold(Stock::default(), |mut a, b| {
            a.add(*b);
            a
        });
        // What has been carried to a manned air facility stays there:
        // only a convoy's own reserve is drawn from its dump.
        let fields: BTreeSet<HexId> = state.air.as_ref().map_or_else(BTreeSet::new, |a| {
            a.sgsus
                .values()
                .filter(|g| g.side == self.side && state.air_joint())
                .filter_map(|g| {
                    let at = a.facilities.get(&g.facility).and_then(|f| f.at.hex());
                    g.at.as_ref().or(at).cloned()
                })
                .collect()
        });
        for (convoy, hex) in standing(state, self.side, PieceKind::Convoy) {
            let spare = state.supply_surplus(data, self.side, &hex);
            // What is wanted here is not to be carried off again.
            let here = short.get(&hex).copied().unwrap_or_default();
            let dumps: Vec<PieceId> = standing(state, self.side, PieceKind::Dump)
                .into_iter()
                .filter(|(_, h)| *h == hex)
                .map(|(id, _)| id)
                .collect();
            let keep = reserve(data, state, &convoy);
            let cargo = state.logistics.lots.get(&convoy)?.cargo;
            // Its own water and fuel first, then all the stores there is
            // room for, and the rest as it is wanted.
            let loads = [
                (
                    Supply::Water,
                    keep.water.saturating_add(
                        air.iter()
                            .map(|w| w.water)
                            .sum::<u32>()
                            .min(state.cargo_capacity(data, &convoy, Supply::Water) / 4),
                    ),
                ),
                (
                    Supply::Fuel,
                    // Its own, and what the airfields are waiting for.
                    keep.fuel.saturating_add(
                        air.iter()
                            .map(|w| w.fuel)
                            .sum::<u32>()
                            .min(state.cargo_capacity(data, &convoy, Supply::Fuel) / 4),
                    ),
                ),
                (Supply::Stores, u32::MAX),
                (
                    Supply::Ammo,
                    needed
                        .ammo
                        .min(state.cargo_capacity(data, &convoy, Supply::Ammo) / 8),
                ),
            ];
            for (supply, most) in loads {
                let own = matches!(supply, Supply::Water | Supply::Fuel);
                if !own
                    && (needed.get(supply) <= here.get(supply)
                        || self.unloaded.contains(&(hex.clone(), supply)))
                {
                    continue;
                }
                let want = most.saturating_sub(cargo.get(supply));
                let room = state.cargo_room(data, &convoy, supply, want.min(100_000));
                if room == 0 || room < WORTH_CARRYING.min(if own { want / 2 } else { u32::MAX }) {
                    continue;
                }
                let carried = fields.contains(&hex);
                // Of its stores and ammunition, only what is well over
                // its keep, or it would be carried straight back.
                let over = (carried && !own).then(|| {
                    let keeps = needs.get(&hex).map_or(0, |n| n.keep.get(supply));
                    let held: u32 = dumps
                        .iter()
                        .filter_map(|d| state.logistics.dumps.get(d))
                        .map(|s| s.get(supply))
                        .sum();
                    held.saturating_sub(keeps.saturating_mul(2))
                });
                if carried && !own && over.is_none() {
                    continue;
                }
                let room = if let Some(over) = over {
                    room.min(over)
                } else if carried {
                    let keeps = if supply == Supply::Water {
                        keep.water
                    } else {
                        keep.fuel
                    };
                    room.min(keeps.saturating_sub(cargo.get(supply)))
                } else {
                    room
                };
                let mut froms: Vec<(Source, u32)> = dumps
                    .iter()
                    .map(|d| {
                        let n = state.logistics.dumps.get(d).map_or(0, |s| s.get(supply));
                        (Source::Dump(d.clone()), n.min(spare.get(supply)))
                    })
                    .collect();
                if over.is_none() {
                    froms.push((Source::Base, u32::MAX));
                }
                for (from, held) in froms {
                    let points = room.min(held);
                    if points == 0 {
                        continue;
                    }
                    let order = Order::TransferSupply {
                        from,
                        to: convoy.clone(),
                        supply,
                        points,
                    };
                    if let Some(m) = attempt(data, state, self.side, order) {
                        return Some(m);
                    }
                }
            }
        }
        None
    }

    /// What each hex with units of ours is short of.
    fn shortages(&self, data: &Data, state: &GameState) -> BTreeMap<HexId, Stock> {
        let mut hexes: Vec<HexId> = [PieceKind::Combat, PieceKind::Hq]
            .into_iter()
            .flat_map(|k| standing(state, self.side, k))
            .map(|(_, h)| h)
            .collect();
        hexes.sort();
        hexes.dedup();
        hexes
            .into_iter()
            .map(|h| {
                let s = state.supply_wants(data, self.side, &h);
                (h, s)
            })
            .filter(|(_, s)| total(*s) > 0)
            .fold(state.air_wants(data, self.side), |mut all, (h, s)| {
                all.entry(h).or_default().add(s);
                all
            })
    }

    /// Phase H: a convoy with stores drives to where they are wanted
    /// most for the distance; an empty one goes back to fill up.
    pub(crate) fn drive_convoys(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.segment.as_ref() != Some(&state.clock) {
            self.segment = Some(state.clock);
            self.handled.clear();
            self.driven.clear();
        }
        let intel = Intel::gather(data, state, self.side);
        let mut short = self.shortages(data, state);
        let hungry: BTreeMap<HexId, u32> = state
            .logistics
            .rations
            .unfed
            .keys()
            .filter_map(|id| state.pieces.get(id))
            .filter(|p| p.side == self.side)
            .filter_map(|p| p.hex().cloned())
            .fold(BTreeMap::new(), |mut m, h| {
                *m.entry(h).or_default() += 1;
                m
            });
        let mut airfields = self.field_needs(data, state);
        airfields.retain(|_, n| n.urgent);
        // The army eats too: only so many convoys serve the airfields.
        let mut diverted = 0;
        // Trucks a coming withdrawal needs wait at the base, and the
        // nearest others go back for what is lacking.
        let need = self.withdrawal_need(data, state);
        let (held, mut worth) = self.held_back(data, state, need);
        let base = base_hexes(data);
        let mut convoys = standing(state, self.side, PieceKind::Convoy);
        let mut recalled = BTreeMap::new();
        if worth < need
            && let Some(home) = base.first()
        {
            let mut away: Vec<_> = convoys
                .iter()
                .filter(|(_, h)| !base.contains(h))
                .map(|(id, h)| (self.roads.get(data, h, home), id.clone()))
                .collect();
            away.sort();
            for (_, id) in away {
                if worth >= need {
                    break;
                }
                worth += halves(state.truck_points(&id));
                recalled.insert(id, home.clone());
            }
        }
        convoys.retain(|(id, _)| !held.contains(id));
        for (convoy, at) in convoys {
            if !self.driven.insert(convoy.clone()) {
                continue;
            }
            let cargo = state
                .logistics
                .lots
                .get(&convoy)
                .map_or_else(Stock::default, |l| l.cargo);
            let full = state.cargo_capacity(data, &convoy, Supply::Stores);
            let loaded = cargo.stores >= WORTH_CARRYING.max(full / 8);
            let home = recalled.get(&convoy);
            let delivery = (loaded && home.is_none())
                .then(|| {
                    short
                        .iter()
                        .filter(|(_, w)| w.stores > 0)
                        .map(|(h, w)| {
                            let d = self.roads.get(data, &at, h);
                            let worth = w.stores.min(cargo.stores)
                                * (1 + hungry.get(h).copied().unwrap_or(0));
                            (worth * 100 / (8 + u32::from(d)), d, h.clone())
                        })
                        .max_by_key(|(score, d, h)| (*score, std::cmp::Reverse(*d), h.clone()))
                        .map(|(_, _, h)| h)
                })
                .flatten();
            // Whatever an airfield waits for and this one can spare.
            let kept = reserve(data, state, &convoy);
            let airfield = airfields
                .iter()
                .filter(|_| diverted < CONVOYS / 4 && home.is_none())
                .map(|(h, n)| {
                    let worth: u32 = SUPPLIES
                        .iter()
                        .map(|s| {
                            n.want
                                .get(*s)
                                .min(cargo.get(*s).saturating_sub(kept.get(*s)))
                        })
                        .sum();
                    (worth, self.roads.get(data, &at, h), h.clone())
                })
                // A crew's keep is small, and worth a journey.
                .filter(|(worth, ..)| *worth >= WORTH_CARRYING / 4)
                .max_by_key(|(worth, d, h)| (worth * 100 / (8 + u32::from(*d)), h.clone()))
                .map(|(_, _, h)| h);
            if let Some(h) = &airfield {
                airfields.remove(h);
                diverted += 1;
            }
            let delivery = airfield.or(delivery);
            // Nothing to deliver: go and fill up.
            let goal = home.cloned().or(delivery.clone()).or_else(|| {
                standing(state, self.side, PieceKind::Dump)
                    .into_iter()
                    .filter_map(|(_, h)| {
                        let spare = state.supply_surplus(data, self.side, &h).stores;
                        (spare >= 100).then(|| {
                            let d = self.roads.get(data, &at, &h);
                            (spare.min(full) * 100 / (8 + u32::from(d)), d, h)
                        })
                    })
                    .max_by_key(|(score, d, h)| (*score, std::cmp::Reverse(*d), h.clone()))
                    .map(|(_, _, h)| h)
            });
            let Some(goal) = goal else { continue };
            // What this one brings, the next need not.
            if delivery.is_some()
                && let Some(want) = short.get_mut(&goal)
            {
                for s in SUPPLIES {
                    *want.get_mut(s) = want.get(s).saturating_sub(cargo.get(s));
                }
            }
            if goal == at {
                continue;
            }
            let pieces = vec![convoy.clone()];
            let Ok(reaches) = state.reachable(data, self.side, &pieces, Purpose::Move) else {
                continue;
            };
            let now = self.roads.get(data, &at, &goal);
            let mut best: Vec<_> = reaches
                .into_iter()
                .filter(|r| r.dp == 0 && (r.hex == goal || intel.threat(data, &r.hex) == 0.0))
                .map(|r| (self.roads.get(data, &r.hex, &goal), r))
                .filter(|(d, _)| *d < now)
                .collect();
            best.sort_by_key(|(d, r)| (*d, r.cp));
            // The farthest may cost more fuel or water than is to be had.
            for (_, r) in best.into_iter().step_by(4).take(6) {
                let order = Order::Move {
                    pieces: pieces.clone(),
                    path: r.path,
                    assault: false,
                    fuel_from: None,
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }
}
