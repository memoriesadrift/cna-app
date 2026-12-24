//! The Logistics Game's housekeeping: draw wells for the thirsty, drive
//! the convoys to whoever is short, unload them there (into a dump, built
//! if need be) and fill them again at a dump or the base.
//!
//! It reads only its own side's supplies, and judges by trying: a refused
//! order changes nothing.

use crate::intel::Intel;
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_game::clock::Phase;
use cna_game::data::Data;
use cna_game::logistics::{SUPPLIES, Source, Stock, Supply, TruckPoints};
use cna_game::order::Order;
use cna_game::piece::{PieceId, PieceKind};
use cna_game::reach::Purpose;
use cna_game::state::GameState;
use std::collections::BTreeMap;

/// Water first: its want bites soonest.
const BY_NEED: [Supply; 4] = [Supply::Water, Supply::Stores, Supply::Fuel, Supply::Ammo];
/// A load worth driving somewhere.
const WORTH_CARRYING: u32 = 20;
/// The convoys an army would rather run: more of them reach more hexes.
const CONVOYS: usize = 12;
/// A convoy of fewer truck points than this is not worth splitting.
const SPLIT_ABOVE: u32 = 30;
/// Stores a dump costs to lay out (R-018).
const DUMP_STORES: u32 = 10;

fn total(s: Stock) -> u32 {
    SUPPLIES.iter().map(|k| s.get(*k)).sum()
}

/// Where each of `side`'s pieces of one kind stands.
fn standing(
    state: &GameState,
    side: cna_data::scenario::Side,
    kind: PieceKind,
) -> Vec<(PieceId, HexId)> {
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
        self.split_convoys(data, state)
            .or_else(|| self.draw_wells(data, state))
            .or_else(|| self.unload(data, state))
            .or_else(|| self.load(data, state))
    }

    /// Phase C: the biggest convoy gives half its trucks to a new one
    /// while there are too few.
    fn split_convoys(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let convoys = standing(state, self.side, PieceKind::Convoy);
        if state.clock.phase != Phase::Organisation || convoys.len() >= CONVOYS {
            return None;
        }
        let (piece, _) = convoys
            .into_iter()
            .max_by_key(|(id, _)| (state.truck_points(id).total(), id.clone()))?;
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

    fn draw_wells(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let pieces: Vec<PieceId> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && state.may_draw_here(data, &p.id))
            .map(|p| p.id.clone())
            .collect();
        for piece in pieces {
            let p = &state.pieces[&piece];
            let Some(hex) = p.hex() else { continue };
            // A convoy with room fills it; others draw only when short.
            let short = state.supply_wants(data, self.side, hex).water > 0;
            let room = p.kind == PieceKind::Convoy
                && state.cargo_room(data, &piece, Supply::Water, 100) >= 50;
            if (short || room)
                && let Some(m) = attempt(data, state, self.side, Order::DrawWater { piece })
            {
                return Some(m);
            }
        }
        None
    }

    /// A convoy gives the hex it stands in what the hex is short of.
    fn unload(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        for (convoy, hex) in standing(state, self.side, PieceKind::Convoy) {
            let want = state.supply_wants(data, self.side, &hex);
            let cargo = state.logistics.lots.get(&convoy).map(|l| l.cargo)?;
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
        let needed = short.values().fold(Stock::default(), |mut a, b| {
            a.add(*b);
            a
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
            for supply in BY_NEED {
                if needed.get(supply) <= here.get(supply) {
                    continue;
                }
                let have = state.logistics.lots.get(&convoy)?.cargo.get(supply);
                // A quarter of the room to each kind, so none crowds out.
                let share = state.cargo_capacity(data, &convoy, supply) / 4;
                let want = share.saturating_sub(have);
                let room = state.cargo_room(data, &convoy, supply, want);
                if room < WORTH_CARRYING.min(share).max(1) {
                    continue;
                }
                let mut froms: Vec<(Source, u32)> = dumps
                    .iter()
                    .map(|d| {
                        let n = state.logistics.dumps.get(d).map_or(0, |s| s.get(supply));
                        (Source::Dump(d.clone()), n.min(spare.get(supply)))
                    })
                    .collect();
                froms.push((Source::Base, u32::MAX));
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
            .collect()
    }

    /// Phase H: each convoy with something somebody wants drives toward
    /// the neediest hex within reach of its load; an empty one toward the
    /// nearest dump with stock.
    pub(crate) fn drive_convoys(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.segment.as_ref() != Some(&state.clock) {
            self.segment = Some(state.clock);
            self.handled.clear();
            self.driven.clear();
        }
        let intel = Intel::gather(data, state, self.side);
        let mut short = self.shortages(data, state);
        for (convoy, at) in standing(state, self.side, PieceKind::Convoy) {
            if !self.driven.insert(convoy.clone()) {
                continue;
            }
            let cargo = state
                .logistics
                .lots
                .get(&convoy)
                .map_or_else(Stock::default, |l| l.cargo);
            let useful = |want: &Stock| -> u32 {
                SUPPLIES
                    .iter()
                    .map(|s| want.get(*s).min(cargo.get(*s)))
                    .sum()
            };
            // Where its load is wanted: much of it, and near.
            let goal = short
                .iter()
                .filter(|(_, w)| useful(w) >= WORTH_CARRYING)
                .filter(|(h, _)| intel.threat(data, h) == 0.0)
                .map(|(h, w)| {
                    let d = self.distances.get(data, &at, h);
                    (useful(w) / (8 + u32::from(d)), d, h.clone())
                })
                .max_by_key(|(score, d, h)| (*score, std::cmp::Reverse(*d), h.clone()))
                .map(|(_, _, h)| h)
                // Nothing to deliver: go and fill up.
                .or_else(|| {
                    standing(state, self.side, PieceKind::Dump)
                        .into_iter()
                        .filter(|(d, _)| {
                            state
                                .logistics
                                .dumps
                                .get(d)
                                .is_some_and(|s| total(*s) >= 100)
                        })
                        .map(|(_, h)| (self.distances.get(data, &at, &h), h))
                        .min()
                        .map(|(_, h)| h)
                });
            let Some(goal) = goal else { continue };
            // One convoy to a shortage is enough for this stage.
            if let Some(want) = short.get_mut(&goal) {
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
            let now = self.distances.get(data, &at, &goal);
            let mut best: Vec<_> = reaches
                .into_iter()
                .filter(|r| r.dp == 0 && intel.threat(data, &r.hex) == 0.0)
                .map(|r| (self.distances.get(data, &r.hex, &goal), r))
                .filter(|(d, _)| *d < now)
                .collect();
            best.sort_by_key(|(d, r)| (*d, r.cp));
            // The farthest may cost more fuel or water than is to be had.
            for (_, r) in best.into_iter().step_by(3).take(4) {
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
