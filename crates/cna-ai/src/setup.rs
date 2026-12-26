//! Set-up: fighting units forward toward what matters, supply and
//! headquarters with them.

use crate::intel::Intel;
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_game::construction::Item;
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::piece::PieceKind;
use cna_game::state::GameState;

/// Motorisation points that carry a real supply unit (32.31).
const A_SUPPLY_UNIT: u32 = 30;

impl Ai {
    pub(crate) fn set_up(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let intel = Intel::gather(data, state, self.side);
        let waiting: Vec<_> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.is_pending())
            .map(|p| (p.id.clone(), p.kind))
            .collect();
        // Fighting units first, so the rest can follow them.
        let mut ordered = waiting;
        ordered.sort_by_key(|(_, kind)| *kind != PieceKind::Combat);
        let own: Vec<HexId> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.kind == PieceKind::Combat)
            .filter_map(|p| p.hex().cloned())
            .collect();
        for (piece, kind) in ordered {
            let mut hexes = state.placements(data, &piece);
            let mut score: Vec<(f32, HexId)> = hexes
                .drain(..)
                .map(|h| {
                    let mut s: f32 = 0.0;
                    for (goal, weight) in &intel.goals {
                        let d = f32::from(self.distances.get(data, &h, goal));
                        s = s.max(weight / (1.0 + d / 6.0));
                    }
                    if kind != PieceKind::Combat && !own.is_empty() {
                        let near = own
                            .iter()
                            .map(|o| self.distances.get(data, &h, o))
                            .min()
                            .unwrap_or(0);
                        s = -f32::from(near);
                    }
                    // Not in the enemy's face before play starts.
                    s -= intel.threat(data, &h).min(10.0);
                    // The hexes the set-up must hold come first.
                    if data.scenario.side(self.side).must_occupy.contains(&h) && !own.contains(&h) {
                        s += 100.0;
                    }
                    // Spread out a little, one hex per few units.
                    s -= 0.3 * own.iter().filter(|o| **o == h).count() as f32;
                    (s, h)
                })
                .collect();
            if kind == PieceKind::SupplyUnit && state.modules.abstract_supply {
                let hexes = score.into_iter().map(|(_, h)| h).collect();
                score = self.supply_places(data, state, &intel, hexes);
            }
            score.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            for (_, hex) in score {
                let order = Order::Place {
                    piece: piece.clone(),
                    hex,
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        if let Some(q) = state
            .motorisation_to_place
            .get(&self.side)
            .and_then(|qs| qs.first())
        {
            // Where a supply unit stands that has none to move by yet.
            let lacking = |hex: &HexId| {
                let units = state.pieces.values().filter(|p| {
                    p.side == self.side
                        && p.kind == PieceKind::SupplyUnit
                        && p.motorised == 0
                        && p.hex() == Some(hex)
                });
                let there = state.motorisation.get(&self.side);
                let there = there.and_then(|m| m.get(hex.as_str())).copied();
                (units.count() as u32 * A_SUPPLY_UNIT).saturating_sub(there.unwrap_or(0))
            };
            let most = q.hexes.iter().map(lacking).enumerate();
            let (at, need) = most
                .max_by_key(|(i, n)| (*n, std::cmp::Reverse(*i)))
                .unwrap_or((0, 0));
            let order = Order::PlaceMotorisation {
                hex: q.hexes[at].clone(),
                points: if need > 0 {
                    q.points.min(need)
                } else {
                    q.points
                },
            };
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        for item in [
            Item::Fortification,
            Item::RealMinefield,
            Item::DummyMinefield,
        ] {
            let mut hexes = state.work_placements(data, self.side, item);
            // By what matters first.
            hexes.sort_by_key(|h| {
                intel
                    .goals
                    .keys()
                    .map(|g| self.distances.get(data, h, g))
                    .min()
                    .unwrap_or(0)
            });
            for hex in hexes {
                if let Some(m) = attempt(data, state, self.side, Order::PlaceWork { item, hex }) {
                    return Some(m);
                }
            }
        }
        // With the dumps down, the squadrons can be based by them.
        self.base_squadrons(data, state)
    }
}
