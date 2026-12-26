//! The combat steps. Fire is concentrated, and an assault is made only
//! on a hex where the odds look good.
//!
//! A plot is built up entry by entry, each kept only if the engine takes
//! the plot with it, so ammunition and rule limits need no modelling here.

use crate::intel::{Intel, looks};
use crate::odds::{Assault, Odds};
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_game::combat::options::{Committer, Firer, SealedOptions};
use cna_game::combat::strength::Kind;
use cna_game::combat::terrain::hexside_shift;
use cna_game::data::Data;
use cna_game::order::{Allocation, Assignment, Fire, Order};
use cna_game::piece::{Piece, PieceId};
use cna_game::state::GameState;
use std::collections::{BTreeMap, BTreeSet};

/// How much the attacker wants in hand over the guessed defender.
const ODDS: f32 = 1.5;
/// The TOE points a target is taken to have at the least.
const LEAST: f32 = 5.0;
/// How much more a hex is worth attacking when its defenders may well
/// surrender (17.25).
const WAVERING: f32 = 1.5;
/// CP an assault costs the attacker (6.3).
const ASSAULT_CP: f32 = 5.0;
/// The guessed raw defence that needs no strength at all to be held off by
/// a probe, whose basic differential may be -4 (10.3x), less a margin.
const PROBED: f32 = 25.0;
/// What being driven off costs a stack, as a share of its raw offence: the
/// 3 DP and the CP of the rest of the stage.
const DRIVEN_OFF: f32 = 0.05;

/// CP `p` may still spend within its allowance this OpStage.
fn cp_left(state: &GameState, p: &Piece) -> f32 {
    let own = p.cpa.as_ref().and_then(|c| c.value).unwrap_or(0) as f32;
    let cpa = if state.carries_men(&p.id) || p.motorised > 0 {
        own.max(20.0)
    } else {
        own
    };
    cpa + p.rommel_cpa as f32 - p.cp_spent.in_halves() as f32 / 2.0
}

fn side_shift(data: &Data, target: &HexId, from: &HexId) -> i32 {
    hexside_shift(data, from, target, Kind::Offence).unwrap_or(0)
}

/// The worst hexside attacked across and the best both count (15.3x).
fn worst_and_best(sides: impl Iterator<Item = i32>) -> i32 {
    let (worst, best) = sides.fold((0, 0), |(w, b), s| (s.min(w), s.max(b)));
    worst + best
}

/// Columns for the terrain an assault on `target` from `from` meets.
fn terrain(data: &Data, state: &GameState, target: &HexId, from: &[&HexId]) -> i32 {
    state
        .in_hex_shift(data, target, Kind::Defence, false)
        .unwrap_or(0)
        + worst_and_best(from.iter().map(|h| side_shift(data, target, h)))
}

/// Columns for morale: ours as it is, the enemy's as his nation's is.
fn morale(state: &GameState, intel: &Intel, target: &HexId, lead: &PieceId) -> i32 {
    let ours = state
        .pieces
        .get(lead)
        .map_or(0, |p| p.morale.unwrap_or(0) + p.cohesion.level.min(0) / 4);
    let theirs = if intel.wavering.contains(target) {
        -1
    } else {
        1
    };
    (ours - theirs).clamp(-3, 3)
}

/// What the assault of `units` on `target` promises, the barrage being
/// over and its pins on the board.
fn assault_worth(
    data: &Data,
    state: &GameState,
    intel: &Intel,
    odds: &Odds,
    target: &HexId,
    units: &[&Committer],
) -> f32 {
    if units.is_empty() {
        return 0.0;
    }
    let mut a = Assault {
        counters: 1.0,
        ..Assault::default()
    };
    let (mut all, mut pinned) = (0.0, 0.0);
    for p in state.pieces.values() {
        if p.side != state.pieces[&units[0].piece].side && !p.hidden && p.hex() == Some(target) {
            let d = looks(data, p);
            all += d;
            if state.combat.pinned.contains(&p.id) {
                pinned += d;
            }
        }
    }
    let armoured = intel.enemy_armour.contains(target);
    let mut from: BTreeSet<&HexId> = BTreeSet::new();
    let mut spent = 0.0;
    for u in units {
        let p = &state.pieces[&u.piece];
        from.extend(p.hex());
        // Half of those that can will fire at the armour first.
        let points = if armoured && u.anti_armour_targets.contains(target) {
            u.points - u.points / 2
        } else {
            u.points
        };
        let share = points as f32 / p.toe.max(1) as f32;
        let raw = state.raw_points(data, p, Kind::Offence, points) as f32;
        a.offence += raw;
        for part in state.parts(data, p) {
            if part.tank {
                a.tanks += part.points as f32 * share;
            } else if !part.gun() {
                a.infantry += part.points as f32 * share;
            }
        }
        spent += (ASSAULT_CP - cp_left(state, p)).clamp(0.0, ASSAULT_CP) * raw * 0.02;
    }
    if a.offence == 0.0 {
        return 0.0;
    }
    a.defence = all - pinned;
    let from: Vec<&HexId> = from.into_iter().collect();
    a.shifts = terrain(data, state, target, &from)
        + morale(state, intel, target, &units[0].piece)
        + if pinned > 0.0 && pinned >= all { 2 } else { 0 };
    let ground = intel.goals.get(target).copied().unwrap_or(0.0);
    let ground = if ground >= 7.0 { ground } else { 0.0 };
    odds.gain(data, &a, ground) - spent
}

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
        &mut self,
        data: &Data,
        state: &GameState,
        phasing: bool,
        units: Vec<Committer>,
    ) -> Order {
        let intel = Intel::gather(data, state, self.side);
        let assignments = if phasing {
            self.assign_attack(data, state, &intel, units)
        } else {
            self.assign_defence(data, state, &intel, units)
        };
        Order::AssignForces { assignments }
    }

    /// Everyone against the hex with the best odds in reach, if they are
    /// good; then whoever is left holds off the enemies not attacked.
    fn assign_attack(
        &mut self,
        data: &Data,
        state: &GameState,
        intel: &Intel,
        units: Vec<Committer>,
    ) -> Vec<Assignment> {
        // The strength that could fall on each hex, best odds first.
        let mut could: BTreeMap<HexId, f32> = BTreeMap::new();
        for u in &units {
            for t in &u.close_assault_targets {
                *could.entry(t.clone()).or_default() += u.points as f32;
            }
        }
        let odds = |h: &HexId, s: f32| s / intel.strength(h).max(LEAST);
        let worth = |h: &HexId, s: f32| {
            let surrenders = state.modules.land_combat && intel.wavering.contains(h);
            odds(h, s) * if surrenders { WAVERING } else { 1.0 }
        };
        let mut targets: Vec<(HexId, f32)> = could.into_iter().collect();
        targets.sort_by(|a, b| worth(&b.0, b.1).total_cmp(&worth(&a.0, a.1)));
        targets.retain(|(h, s)| odds(h, *s) >= ODDS);

        let mut free: Vec<Committer> = units
            .into_iter()
            .filter(|u| u.points > 0 && !u.ammo_short)
            .collect();
        let mut plan: Vec<Assignment> = Vec::new();
        let mut struck: BTreeSet<HexId> = BTreeSet::new();
        for (target, _) in targets {
            if self.strike(data, state, intel, &target, &mut free, &mut plan) {
                struck.insert(target);
            }
        }
        self.hold_off(data, state, intel, free, struck, &mut plan);
        plan
    }

    /// All of `free` that can assault `target` do, some of them firing at
    /// its armour first with half their points.
    fn strike(
        &self,
        data: &Data,
        state: &GameState,
        intel: &Intel,
        target: &HexId,
        free: &mut Vec<Committer>,
        plan: &mut Vec<Assignment>,
    ) -> bool {
        let of = |points| {
            vec![Allocation {
                target: Some(target.clone()),
                points,
            }]
        };
        let armoured = intel.enemy_armour.contains(target);
        let before = free.len();
        free.retain(|u| {
            if !u.close_assault_targets.contains(target) {
                return true;
            }
            let against_armour = if armoured && u.anti_armour_targets.contains(target) {
                u.points / 2
            } else {
                0
            };
            let a = Assignment {
                piece: u.piece.clone(),
                anti_armour: if against_armour > 0 {
                    of(against_armour)
                } else {
                    vec![]
                },
                close_assault: of(u.points - against_armour),
            };
            !self.keep(data, state, plan, a)
        });
        free.len() < before
    }

    /// Whoever else holds a ZOC over our stacks must be held off, or they
    /// retreat, and surrender if they cannot (10.3x): a probe by some of
    /// each unit if that is enough, or an assault that costs less.
    #[allow(clippy::too_many_arguments)]
    fn hold_off(
        &mut self,
        data: &Data,
        state: &GameState,
        intel: &Intel,
        mut free: Vec<Committer>,
        struck: BTreeSet<HexId>,
        plan: &mut Vec<Assignment>,
    ) {
        let odds = self.table.get_or_insert_with(|| Odds::new(data)).clone();
        let mut owed: BTreeMap<HexId, BTreeSet<HexId>> = BTreeMap::new();
        for u in &free {
            let Some(at) = state.pieces[&u.piece].hex() else {
                continue;
            };
            for t in &u.close_assault_targets {
                if !struck.contains(t) && state.zoc.get(t) == Some(&true) {
                    owed.entry(t.clone()).or_default().insert(at.clone());
                }
            }
        }
        for (target, ours) in owed {
            let units = intel.enemy.get(&target).copied().unwrap_or(0);
            if state.combat.barraged.get(&target).copied().unwrap_or(0) >= units {
                continue;
            }
            let mut able: Vec<(f32, u32, PieceId)> = free
                .iter()
                .filter(|u| u.close_assault_targets.contains(&target))
                .filter_map(|u| {
                    // Under half its points: a probe (15.9x).
                    let points = u.points.saturating_sub(1) / 2;
                    let p = &state.pieces[&u.piece];
                    let raw = state.raw_points(data, p, Kind::Offence, points) as f32;
                    (raw > 0.0).then(|| (raw, points, u.piece.clone()))
                })
                .collect();
            able.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
            let defence = intel.defence.get(&target).copied().unwrap_or(0.0);
            let mut lacking = (defence - PROBED).max(1.0);
            let mut probe = Vec::new();
            for (raw, points, piece) in able {
                if lacking <= 0.0 {
                    break;
                }
                lacking -= raw;
                probe.push((piece, points));
            }
            if lacking <= 0.0 {
                for (piece, points) in probe {
                    let a = Assignment {
                        piece: piece.clone(),
                        anti_armour: vec![],
                        close_assault: vec![Allocation {
                            target: Some(target.clone()),
                            points,
                        }],
                    };
                    if self.keep(data, state, plan, a) {
                        free.retain(|u| u.piece != piece);
                    }
                }
                continue;
            }
            // Nowhere to retreat to, it is any assault or surrender.
            let trapped = ours.iter().any(|h| {
                data.map.neighbours(h).iter().all(|n| {
                    intel.enemy.contains_key(n)
                        || data.map.hex(n).is_none_or(|h| h.terrain.name() == "sea")
                        || data.map.neighbours(n).iter().any(|e| intel.exerts(e))
                })
            });
            let able: Vec<&Committer> = free
                .iter()
                .filter(|u| u.close_assault_targets.contains(&target))
                .collect();
            let mut own = 0.0;
            for u in &able {
                own += state.raw_of(data, &state.pieces[&u.piece], Kind::Offence) as f32;
            }
            let gain = assault_worth(data, state, intel, &odds, &target, &able);
            if trapped || gain > -DRIVEN_OFF * own {
                self.strike(data, state, intel, &target, &mut free, plan);
            }
        }
    }

    /// Everyone to the defence, those that can fire on armour splitting
    /// their fire when there is armour beside them.
    fn assign_defence(
        &self,
        data: &Data,
        state: &GameState,
        intel: &Intel,
        units: Vec<Committer>,
    ) -> Vec<Assignment> {
        let mut plan = Vec::new();
        for u in units.iter().filter(|u| u.points > 0) {
            let piece = &state.pieces[&u.piece];
            let tanks_beside = piece.hex().is_some_and(|h| {
                let around = data.map.neighbours(h);
                intel.enemy_armour.iter().any(|t| around.contains(t))
            });
            let against_armour = if u.anti_armour && tanks_beside {
                // Anti-tank guns do little else (4.49).
                if state.is_gun_unit(data, piece) {
                    u.points
                } else {
                    u.points / 2
                }
            } else {
                0
            };
            let of = |points| {
                if points == 0 {
                    return vec![];
                }
                vec![Allocation {
                    target: None,
                    points,
                }]
            };
            let a = Assignment {
                piece: u.piece.clone(),
                anti_armour: of(against_armour),
                close_assault: of(u.points - against_armour),
            };
            self.keep(data, state, &mut plan, a);
        }
        plan
    }

    fn keep(
        &self,
        data: &Data,
        state: &GameState,
        plan: &mut Vec<Assignment>,
        a: Assignment,
    ) -> bool {
        plan.push(a);
        let order = Order::AssignForces {
            assignments: plan.clone(),
        };
        let taken = self.accepted(data, state, &order);
        if !taken {
            plan.pop();
        }
        taken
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
