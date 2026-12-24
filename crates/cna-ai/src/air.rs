//! The Air Game, played simply: all the maintenance there is; in the
//! mission step a few bombing raids on enemy units its aircraft can
//! reach, each with fighters as escort, and one offensive patrol; its
//! patrols' first open interception and one scramble; and a fight wherever
//! it is flying. It flies legally, not well: no transfers forward, no
//! reconnaissance, strafing, night or transport missions, no aborts and no
//! choice of target beyond the first the engine accepts.

use crate::{Ai, Move, attempt};
use cna_game::air::{
    AirOrder, AirStep, BombTarget, Condition, Intercept, Mission, Scramble, Sortie,
};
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
                let mut sorties = self.raids(data, state);
                self.patrols(data, state, &mut sorties);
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
            AirStep::Respond => {
                let order = self.response(data, state);
                attempt(data, state, self.side, Order::Air(order))
            }
            AirStep::Engage => {
                // Its own counters: it asks to fight where it flies.
                let fight: BTreeSet<_> = state
                    .air_bound(self.side)
                    .into_iter()
                    .map(|(hex, _)| hex)
                    .collect();
                let fight = fight.into_iter().collect();
                let order = AirOrder::Engage {
                    fight,
                    abort: Vec::new(),
                };
                attempt(data, state, self.side, Order::Air(order))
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
                    night: false,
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

    /// Fighters ready to fly, by squadron and facility.
    fn fighters(&self, data: &Data, state: &GameState) -> Vec<(String, String, u32)> {
        let Some(air) = &state.air else {
            return Vec::new();
        };
        let mut ready: BTreeMap<(&str, &str), u32> = BTreeMap::new();
        for a in air.aircraft.values() {
            if air.squadrons[&a.squadron].side == self.side
                && data.air.types[&a.type_id].can.cap
                && a.condition == Condition::Active
                && a.fuelled
                && a.refitted
                && a.armed
            {
                *ready.entry((&a.squadron, &a.facility)).or_default() += 1;
            }
        }
        ready
            .into_iter()
            .map(|((s, f), n)| (s.to_owned(), f.to_owned(), n))
            .collect()
    }

    /// An escort over each raid, and one patrol on the offensive over the
    /// first of them.
    fn patrols(&self, data: &Data, state: &GameState, out: &mut Vec<Sortie>) {
        let mut wanted: Vec<_> = out
            .iter()
            .filter_map(|s| match &s.mission {
                Mission::Bomb {
                    target: BombTarget::Troops { hex, .. },
                } => Some((hex.clone(), false)),
                _ => None,
            })
            .collect();
        if let Some((hex, _)) = wanted.first().cloned() {
            wanted.push((hex, true));
        }
        let mut fighters = self.fighters(data, state).into_iter();
        let mut tries = 0;
        for (hex, offensive) in wanted {
            for (squadron, from, count) in fighters.by_ref() {
                out.push(Sortie {
                    squadron,
                    from,
                    count: count.min(6),
                    mission: Mission::Cap {
                        hex: hex.clone(),
                        offensive,
                    },
                    night: false,
                });
                tries += 1;
                let order = Order::Air(AirOrder::Fly {
                    sorties: out.clone(),
                });
                if state.clone().apply(data, self.side, order).is_ok() {
                    break;
                }
                out.pop();
                if tries >= TRIES {
                    return;
                }
            }
        }
    }

    fn response(&self, data: &Data, state: &GameState) -> AirOrder {
        let mut seen = BTreeSet::new();
        let intercepts: Vec<Intercept> = state
            .air_intercepts(data, self.side)
            .into_iter()
            .filter(|i| seen.insert(i.squadron.clone()))
            .collect();
        // Where the enemy's counters are (34.71).
        let contacts: BTreeSet<_> = state
            .air_bound(self.side.other())
            .into_iter()
            .filter(|(_, night)| !night)
            .map(|(hex, _)| hex)
            .collect();
        let mut scrambles = Vec::new();
        let mut tries = 0;
        'up: for (squadron, from, count) in self.fighters(data, state) {
            for hex in &contacts {
                if tries >= TRIES {
                    break 'up;
                }
                tries += 1;
                let up = vec![Scramble {
                    squadron: squadron.clone(),
                    from: from.clone(),
                    count: count.min(6),
                    hex: hex.clone(),
                }];
                let order = Order::Air(AirOrder::Respond {
                    intercepts: intercepts.clone(),
                    scrambles: up.clone(),
                });
                if state.clone().apply(data, self.side, order).is_ok() {
                    scrambles = up;
                    break 'up;
                }
            }
        }
        AirOrder::Respond {
            intercepts,
            scrambles,
        }
    }
}
