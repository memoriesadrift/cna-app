//! All the AI knows of the board and of what it is fighting for. Enemy
//! pieces are read here and nowhere else, and only as far as a player
//! looking at the map would see them: where a counter stands and what
//! its face says. Strengths are guessed, never read.

use cna_data::map::HexId;
use cna_data::oa::Nation;
use cna_data::scenario::{Side, VictoryKind};
use cna_game::data::Data;
use cna_game::piece::{Piece, PieceKind};
use cna_game::state::GameState;
use cna_game::victory::objective_hexes;
use std::collections::{BTreeMap, BTreeSet};

/// The TOE points a counter is taken to have, on the average of all that
/// can be seen; whether one is attached to another cannot be.
pub const GUESS: f32 = 3.5;
/// The points of a counter that has no row on the chart.
const UNREAD: f32 = 5.0;
/// The part of its chart's full strength a counter is taken to have left.
const LEFT: f32 = 0.85;
/// The assault points of a tank point, whatever the tank: its counter
/// does not show it.
const TANK: f32 = 3.0;

#[derive(Debug, Default)]
pub struct Intel {
    /// Enemy combat counters by hex.
    pub enemy: BTreeMap<HexId, u32>,
    /// What those counters look good for, by their types on the
    /// characteristics chart at nearly full strength: raw close assault
    /// points in defence.
    pub defence: BTreeMap<HexId, f32>,
    /// Enemy hexes held by Italian counters alone, whose troops are the
    /// likeliest to surrender. Their morale itself is not on the face.
    pub wavering: BTreeSet<HexId>,
    /// Enemy hexes with a tank counter.
    pub enemy_armour: Vec<HexId>,
    /// Hexes worth moving to, with their weight.
    pub goals: BTreeMap<HexId, f32>,
    /// Victory hexes a counter should stay in while the enemy is about.
    pub hold: BTreeSet<HexId>,
    /// Hexes of `goals` our own counters stand in: taken already.
    pub taken: BTreeSet<HexId>,
}

impl Intel {
    pub fn gather(data: &Data, state: &GameState, side: Side) -> Intel {
        let mut intel = Intel::default();
        for p in state.pieces.values() {
            if p.side == side || p.hidden || p.kind != PieceKind::Combat {
                continue;
            }
            let Some(hex) = p.hex() else { continue };
            let italian = p.nation == Some(Nation::It);
            if italian && !intel.enemy.contains_key(hex) {
                intel.wavering.insert(hex.clone());
            } else if !italian {
                intel.wavering.remove(hex);
            }
            *intel.enemy.entry(hex.clone()).or_default() += 1;
            if is_tank(data, p) {
                intel.enemy_armour.push(hex.clone());
            }
            *intel.defence.entry(hex.clone()).or_default() += looks(data, p);
        }

        // Our own objectives to take, then the enemy's to deny.
        if let Some(victory) = &data.scenario.victory {
            let mut goal = |hexes: Vec<HexId>, weight: f32| {
                for h in hexes {
                    let w = intel.goals.entry(h).or_default();
                    *w = w.max(weight);
                }
            };
            match victory.kind {
                VictoryKind::Levels => {
                    for level in &victory.levels {
                        let weight = if level.side == side { 10.0 } else { 7.0 };
                        for o in level.all_of.iter().chain(&level.any_of) {
                            goal(objective_hexes(data, o).1, weight);
                        }
                    }
                }
                VictoryKind::Control => {
                    if let Some(c) = &victory.control {
                        for h in &c.hexes {
                            let holder = state.control.get(h).copied().unwrap_or(c.initial);
                            let weight = if holder != side {
                                10.0
                            } else if side == c.counted {
                                // Taken: a garrison stays, the rest go on.
                                3.0
                            } else {
                                8.0
                            };
                            goal(vec![h.clone()], weight);
                            intel.hold.insert(h.clone());
                        }
                    }
                }
                VictoryKind::Points => {
                    for o in &victory.points {
                        let hexes = o
                            .place
                            .iter()
                            .filter_map(|id| data.map.place(id))
                            .flat_map(|p| p.hexes.iter().cloned())
                            .chain(o.hexes.iter().cloned())
                            .collect();
                        goal(hexes, 10.0);
                    }
                }
            }
        }
        intel.taken = state
            .pieces
            .values()
            .filter(|p| p.side == side && p.kind == PieceKind::Combat && p.toe > 0)
            .filter_map(|p| p.hex())
            .filter(|h| intel.goals.contains_key(h) && !intel.enemy.contains_key(h))
            .cloned()
            .collect();
        // Seek the enemy's army too: in some scenarios it is the objective.
        let enemies: Vec<HexId> = intel.enemy.keys().cloned().collect();
        for h in enemies {
            intel.goals.entry(h).or_insert(5.0);
        }
        intel
    }

    /// The guessed strength of the enemy standing in `hex`.
    pub fn strength(&self, hex: &HexId) -> f32 {
        self.enemy.get(hex).map_or(0.0, |&n| n as f32 * GUESS)
    }

    /// Whether the counters in `hex` look enough to exert a ZOC (10.1x).
    pub fn exerts(&self, hex: &HexId) -> bool {
        self.enemy.get(hex).is_some_and(|n| *n > 1)
            && self.defence.get(hex).is_some_and(|d| *d >= 10.0)
    }

    /// The guessed strength of all enemies next to `hex`.
    pub fn threat(&self, data: &Data, hex: &HexId) -> f32 {
        data.map
            .neighbours(hex)
            .iter()
            .map(|n| self.strength(n))
            .sum()
    }
}

/// The raw close assault points in defence that a counter of its type has
/// when nearly full.
pub fn looks(data: &Data, p: &Piece) -> f32 {
    let row = p
        .nation
        .zip(p.id_code.as_deref())
        .and_then(|(nation, code)| data.chars.row(nation, code));
    let Some(row) = row else {
        return UNREAD;
    };
    let of = |r: &Option<cna_data::characteristics::Rating>| {
        r.as_ref().and_then(|r| r.value).unwrap_or(0) as f32
    };
    let toe = of(&row.max_toe).max(1.0) * LEFT;
    let kind = row.unit_type.to_lowercase();
    if kind.contains("tank bn") {
        toe * TANK
    } else if kind.contains("anti-tank") || kind.contains("artillery") {
        // By weapons its face does not show: about a point each.
        toe * 0.7
    } else {
        toe * of(&row.close_assault_defence)
    }
}

/// Whether the counter's face shows a tank unit.
pub fn is_tank(data: &Data, p: &Piece) -> bool {
    p.nation
        .zip(p.id_code.as_deref())
        .and_then(|(nation, code)| data.chars.row(nation, code))
        .is_some_and(|row| row.unit_type.to_lowercase().contains("tank"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cna_game::state::Modules;

    /// Which counter is attached to which is not on the counters' faces
    /// (3.61), so it must make no difference to what the enemy sees.
    #[test]
    fn attachments_of_the_enemy_are_not_known() {
        let data = Data::load("operation-crusader").unwrap();
        let mut state = GameState::with_modules(&data, 1, Modules::ALL).unwrap();
        let seen = |s: &GameState| Intel::gather(&data, s, Side::Axis).enemy;
        let before = seen(&state);
        assert!(!before.is_empty());
        let under = state.pieces.values().filter(|p| p.side == Side::Cw);
        assert!(under.clone().any(|p| p.attached_to.is_some()));
        for p in state.pieces.values_mut() {
            p.attached_to = None;
        }
        assert_eq!(seen(&state), before);
    }
}
