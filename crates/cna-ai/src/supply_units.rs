//! The abstract supply units (32.x) go where the stacks are that have
//! none to draw on. A unit with no ammunition in range does not fight at
//! all, and surrenders if it is assaulted (32.21).

use crate::intel::Intel;
use crate::map::flood_from;
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::piece::{Piece, PieceId, PieceKind};
use cna_game::reach::Purpose;
use cna_game::state::GameState;
use std::collections::HashMap;

/// Hexes within which a supply unit is counted on to serve a stack: half
/// the CPA of a man on foot (32.17).
const SERVES: u16 = 4;
/// How much more a stack near the enemy needs serving, and how near.
const AT_THE_FRONT: f32 = 4.0;
const FRONT: u16 = 8;
/// What a stack served already is still worth serving again.
const AGAIN: f32 = 0.15;
/// What each hex gone takes from the worth of going there, as a share.
const FARTHER: f32 = 0.04;
/// Hexes tried against the engine for one supply unit.
const TRIES: usize = 6;

fn loaded(p: &Piece) -> bool {
    p.load.is_none_or(|l| l.ammo > 0)
}

/// A stack that wants supply: where, and how much it matters.
struct Stack {
    hex: HexId,
    matters: f32,
}

impl Ai {
    fn stacks(&mut self, data: &Data, state: &GameState, intel: &Intel) -> Vec<Stack> {
        let enemies: Vec<HexId> = intel.enemy.keys().cloned().collect();
        let front = flood_from(data, &enemies, FRONT + 1);
        self.bodies(data, state)
            .into_iter()
            .map(|b| Stack {
                matters: b.offence.max(b.defence).max(1.0)
                    * if front.contains_key(&b.hex) {
                        AT_THE_FRONT
                    } else {
                        1.0
                    },
                hex: b.hex,
            })
            .collect()
    }

    /// The good a supply unit does in `hex`, the others being `others`.
    fn service(&mut self, data: &Data, stacks: &[Stack], others: &[HexId], hex: &HexId) -> f32 {
        let mut good = 0.0;
        for s in stacks {
            if self.distances.get(data, hex, &s.hex) > SERVES {
                continue;
            }
            let have = others
                .iter()
                .any(|o| self.distances.get(data, o, &s.hex) <= SERVES);
            good += s.matters * if have { AGAIN } else { 1.0 };
        }
        good
    }

    /// Where among `hexes` a supply unit still to be set up does most
    /// good, best first.
    pub(crate) fn supply_places(
        &mut self,
        data: &Data,
        state: &GameState,
        intel: &Intel,
        hexes: Vec<HexId>,
    ) -> Vec<(f32, HexId)> {
        let stacks = self.stacks(data, state, intel);
        let others = self.others(state, None);
        hexes
            .into_iter()
            .map(|h| {
                let near = stacks.iter().map(|s| self.distances.get(data, &h, &s.hex));
                let near = f32::from(near.min().unwrap_or(0));
                let safe = if intel.threat(data, &h) > 0.0 {
                    1000.0
                } else {
                    0.0
                };
                (self.service(data, &stacks, &others, &h) - near - safe, h)
            })
            .collect()
    }

    fn others(&self, state: &GameState, but: Option<&PieceId>) -> Vec<HexId> {
        state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.kind == PieceKind::SupplyUnit && loaded(p))
            .filter(|p| Some(&p.id) != but)
            .filter_map(|p| p.hex().cloned())
            .collect()
    }

    /// Phase H: each supply unit goes where it does most good within a
    /// stage's drive, or towards the stack that wants it most, and keeps
    /// clear of the enemy.
    pub(crate) fn convoy(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.segment != Some((state.clock, state.cycle)) {
            self.segment = Some((state.clock, state.cycle));
            self.driven.clear();
        }
        let supply: Vec<(PieceId, HexId)> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.kind == PieceKind::SupplyUnit)
            .filter(|p| p.motorised > 0 && p.load.is_none_or(|l| l.ammo + l.fuel > 0))
            .filter(|p| !self.driven.contains(&p.id))
            .filter_map(|p| Some((p.id.clone(), p.hex()?.clone())))
            .collect();
        if supply.is_empty() {
            return None;
        }
        let intel = Intel::gather(data, state, self.side);
        let stacks = self.stacks(data, state, &intel);
        for (piece, at) in supply {
            self.driven.insert(piece.clone());
            let others = self.others(state, Some(&piece));
            // The stack it would serve if it were there already.
            let mut goal: Option<(f32, HexId)> = None;
            for s in &stacks {
                let d = f32::from(self.distances.get(data, &at, &s.hex));
                let good = self.service(data, &stacks, &others, &s.hex) / (1.0 + d * FARTHER);
                if goal.as_ref().is_none_or(|(g, _)| good > *g) {
                    goal = Some((good, s.hex.clone()));
                }
            }
            let Some((_, goal)) = goal else { continue };
            let pieces = vec![piece.clone()];
            let Ok(reaches) = state.reachable(data, self.side, &pieces, Purpose::Move) else {
                continue;
            };
            let here = self.service(data, &stacks, &others, &at);
            let now = self.distances.get(data, &at, &goal);
            let guarded: HashMap<&HexId, ()> = stacks.iter().map(|s| (&s.hex, ())).collect();
            let mut scored = Vec::new();
            for r in reaches {
                if r.dp != 0 || intel.threat(data, &r.hex) > 0.0 {
                    continue;
                }
                let good = self.service(data, &stacks, &others, &r.hex);
                let d = self.distances.get(data, &r.hex, &goal);
                if good <= here * 1.2 && d >= now {
                    continue;
                }
                if good < here * 0.5 {
                    continue;
                }
                // In company it is safer from being overrun.
                let company = guarded.contains_key(&r.hex);
                scored.push((good + if company { 5.0 } else { 0.0 }, d, r));
            }
            scored.sort_by(|a, b| {
                b.0.total_cmp(&a.0)
                    .then_with(|| a.1.cmp(&b.1))
                    .then_with(|| a.2.cp.cmp(&b.2.cp))
            });
            for (_, _, r) in scored.into_iter().take(TRIES) {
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
