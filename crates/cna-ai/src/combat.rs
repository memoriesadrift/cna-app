//! The combat steps. Fire is concentrated, and an assault is made only
//! on a hex where the odds look good.
//!
//! A plot is built up entry by entry, each kept only if the engine takes
//! the plot with it, so ammunition and rule limits need no modelling here.

use crate::intel::{GUESS, Intel};
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_game::combat::options::{Committer, Firer, SealedOptions};
use cna_game::data::Data;
use cna_game::order::{Allocation, Assignment, Fire, Order};
use cna_game::state::GameState;
use std::collections::BTreeMap;

/// How much the attacker wants in hand over the guessed defender.
const ODDS: f32 = 1.5;
/// How much more a hex is worth attacking when its defenders may well
/// surrender (17.25).
const WAVERING: f32 = 1.5;

impl Ai {
    pub(crate) fn sealed(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let order = match state.sealed_options(data, self.side).ok()? {
            // Guns stay back, where they are safest (12.1x).
            SealedOptions::GunPositions { .. } => return None,
            SealedOptions::Barrage { firers } => self.barrage(data, state, firers),
            SealedOptions::AssignForces { phasing, units } => {
                self.assign(data, state, phasing, units)
            }
        };
        attempt(data, state, self.side, order)
    }

    fn accepted(&self, data: &Data, state: &GameState, order: &Order) -> bool {
        state.would_seal(data, self.side, order).is_ok()
    }

    /// Every gun on as few targets as it can.
    fn barrage(&self, data: &Data, state: &GameState, firers: Vec<Firer>) -> Order {
        let mut reach: BTreeMap<_, usize> = BTreeMap::new();
        for f in &firers {
            for t in &f.targets {
                *reach.entry(t.clone()).or_default() += 1;
            }
        }
        let mut fires: Vec<Fire> = Vec::new();
        for f in firers {
            if f.ammo_short || f.points == 0 {
                continue;
            }
            let mut targets = f.targets.clone();
            // Roads and railways are left alone: the guns are for troops.
            targets.retain(|t| !["road:", "rail:"].iter().any(|p| t.as_str().starts_with(p)));
            // An air field is shelled when there are no troops to shell.
            targets.sort_by_key(|t| {
                (
                    t.as_str().starts_with("facility:"),
                    std::cmp::Reverse(reach[t]),
                )
            });
            for target in targets {
                let points = f.ship_points.get(&target).copied().unwrap_or(f.points);
                fires.push(Fire {
                    piece: f.piece.clone(),
                    points,
                    target,
                });
                if self.accepted(
                    data,
                    state,
                    &Order::Barrage {
                        fires: fires.clone(),
                    },
                ) {
                    break;
                }
                fires.pop();
            }
        }
        Order::Barrage { fires }
    }

    fn assign(
        &self,
        data: &Data,
        state: &GameState,
        phasing: bool,
        units: Vec<Committer>,
    ) -> Order {
        let intel = Intel::gather(data, state, self.side);
        let armour = |h: &HexId| intel.enemy_armour.contains(h);
        let mut plan: Vec<Assignment> = Vec::new();

        if phasing {
            // The strength that could fall on each hex, best odds first.
            let mut could: BTreeMap<HexId, f32> = BTreeMap::new();
            for u in &units {
                for t in &u.close_assault_targets {
                    *could.entry(t.clone()).or_default() += u.points as f32;
                }
            }
            let odds = |h: &HexId, s: f32| s / intel.strength(h).max(GUESS);
            let worth = |h: &HexId, s: f32| {
                let surrenders = state.modules.land_combat && intel.wavering.contains(h);
                odds(h, s) * if surrenders { WAVERING } else { 1.0 }
            };
            let mut targets: Vec<(HexId, f32)> = could.into_iter().collect();
            targets.sort_by(|a, b| worth(&b.0, b.1).total_cmp(&worth(&a.0, a.1)));
            targets.retain(|(h, s)| odds(h, *s) >= ODDS);

            for u in units.iter().filter(|u| u.points > 0 && !u.ammo_short) {
                let Some((target, _)) = targets
                    .iter()
                    .find(|(h, _)| u.close_assault_targets.contains(h))
                else {
                    continue;
                };
                let mut a = Assignment {
                    piece: u.piece.clone(),
                    anti_armour: vec![],
                    close_assault: vec![],
                };
                let against_armour = if u.anti_armour_targets.contains(target) && armour(target) {
                    u.points / 2
                } else {
                    0
                };
                if against_armour > 0 {
                    a.anti_armour.push(Allocation {
                        target: Some(target.clone()),
                        points: against_armour,
                    });
                }
                a.close_assault.push(Allocation {
                    target: Some(target.clone()),
                    points: u.points - against_armour,
                });
                self.keep(data, state, &mut plan, a);
            }
        } else {
            for u in units.iter().filter(|u| u.points > 0) {
                let tanks_about = !intel.enemy_armour.is_empty();
                let against_armour = if u.anti_armour && tanks_about {
                    u.points / 2
                } else {
                    0
                };
                let mut a = Assignment {
                    piece: u.piece.clone(),
                    anti_armour: vec![],
                    close_assault: vec![Allocation {
                        target: None,
                        points: u.points - against_armour,
                    }],
                };
                if against_armour > 0 {
                    a.anti_armour.push(Allocation {
                        target: None,
                        points: against_armour,
                    });
                }
                self.keep(data, state, &mut plan, a);
            }
        }
        Order::AssignForces { assignments: plan }
    }

    fn keep(&self, data: &Data, state: &GameState, plan: &mut Vec<Assignment>, a: Assignment) {
        plan.push(a);
        let order = Order::AssignForces {
            assignments: plan.clone(),
        };
        if !self.accepted(data, state, &order) {
            plan.pop();
        }
    }

    /// Resolves the next assault, first turning idle anti-armour fire
    /// into it (14.23).
    pub(crate) fn assault(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        for (piece, target, points) in state.anti_armour_releases(data) {
            let order = Order::ReleaseAntiArmour {
                piece,
                target,
                points,
            };
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        state
            .assaults_to_resolve()
            .into_iter()
            .find_map(|target| attempt(data, state, self.side, Order::Assault { target }))
    }
}
