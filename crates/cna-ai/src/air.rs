//! The Air Game, played simply: all the maintenance there is, and in the
//! mission step a few bombing raids on enemy units its aircraft can
//! reach. It flies legally, not well: no transfers forward, no
//! reconnaissance, no strafing and no choice of target beyond the first
//! the engine accepts.

use crate::{Ai, Move, attempt};
use cna_game::air::{AirOrder, AirStep, BombTarget, Condition, Mission, Sortie};
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::piece::PieceKind;
use cna_game::state::GameState;
use std::collections::{BTreeMap, BTreeSet};

/// Raids committed in one mission step at most.
const RAIDS: usize = 3;

/// Orders tried on a copy at most, so a turn stays quick.
const TRIES: usize = 40;

impl Ai {
    pub(crate) fn air(
        &mut self,
        data: &Data,
        state: &mut GameState,
        step: AirStep,
    ) -> Option<Move> {
        match step {
            AirStep::Maintenance => {
                attempt(data, state, self.side, Order::Air(AirOrder::MaintainAll))
            }
            AirStep::Missions => {
                let sorties = self.raids(data, state);
                if sorties.is_empty() {
                    return None;
                }
                attempt(
                    data,
                    state,
                    self.side,
                    Order::Air(AirOrder::Fly { sorties }),
                )
            }
        }
    }

    fn raids(&self, data: &Data, state: &GameState) -> Vec<Sortie> {
        let Some(air) = &state.air else {
            return Vec::new();
        };
        // What stands on the map for anyone to see (3.61).
        let targets: BTreeSet<_> = state
            .pieces
            .values()
            .filter(|p| p.side != self.side && !p.hidden && p.kind == PieceKind::Combat)
            .filter_map(|p| p.hex().cloned())
            .collect();
        // Bombers ready to fly, by squadron and facility.
        let mut ready: BTreeMap<(&str, &str), u32> = BTreeMap::new();
        for a in air.aircraft.values() {
            let own = air.squadrons[&a.squadron].side == self.side;
            let bombs = data.air.types[&a.type_id].can.bomb;
            if own
                && bombs
                && a.condition == Condition::Active
                && a.fuelled
                && a.refitted
                && a.armed
            {
                *ready.entry((&a.squadron, &a.facility)).or_default() += 1;
            }
        }
        let mut out: Vec<Sortie> = Vec::new();
        let mut tries = 0;
        for ((squadron, from), count) in ready {
            if out.len() >= RAIDS || tries >= TRIES {
                break;
            }
            for hex in targets.iter().take(8) {
                out.push(Sortie {
                    squadron: squadron.to_owned(),
                    from: from.to_owned(),
                    count: count.min(9),
                    mission: Mission::Bomb {
                        target: BombTarget::Troops {
                            hex: hex.clone(),
                            units: Vec::new(),
                        },
                    },
                });
                tries += 1;
                let order = Order::Air(AirOrder::Fly {
                    sorties: out.clone(),
                });
                if state.clone().apply(data, self.side, order).is_ok() {
                    break;
                }
                out.pop();
            }
        }
        out
    }
}
