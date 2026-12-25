//! The Air Game, played simply: all the maintenance there is; in the
//! mission step a few bombing raids on enemy units its aircraft can
//! reach, each with fighters as escort, and one offensive patrol; its
//! patrols' first open interception and one scramble; and a fight wherever
//! it is flying. It flies legally, not well: no transfers forward, no
//! land reconnaissance, strafing, night or transport missions, no aborts
//! and no choice of target beyond the first the engine accepts.
//!
//! In the strategic air war the Commonwealth holds its Malta bombers and
//! whatever can reconnoitre a convoy lane, looks over the lanes, and
//! sends every bomber that reaches at each convoy it finds. The Axis holds
//! and flies its Mediterranean fighters over its richest convoy. Where it
//! has bombers in Italy or Sicily it raids Malta at the highest level the
//! scenario still allows, each squadron against the field standing
//! highest, fighters as cover; where a scenario allows raids, the
//! Commonwealth keeps Malta's fighters over the island.

use crate::{Ai, Move, attempt};
use cna_data::air::Allowed;
use cna_data::scenario::Side;
use cna_game::air::{
    AirOrder, AirStep, BombTarget, Condition, Intercept, Mission, Scramble, Site, Sortie,
};
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::piece::PieceKind;
use cna_game::state::GameState;
use std::collections::{BTreeMap, BTreeSet};

/// Raids committed in one mission step at most.
const RAIDS: usize = 3;

/// The bases off Africa (41.63).
const MEDITERRANEAN: [&str; 4] = ["malta", "sicily", "italy", "crete"];

/// Ammunition its guns leave in each supply unit for barrages and
/// assaults rather than fire at aircraft (47.21).
const FLAK_RESERVE: u32 = 20;

/// Orders tried on a copy at most, so a turn stays quick.
const TRIES: usize = 40;

impl Ai {
    /// A ground crew for each squadron standing without one where crews
    /// arrive (34.82); it comes in the next arrival phase.
    fn call_crews(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let air = state.air.as_ref()?;
        let crewed: BTreeSet<&str> = air
            .sgsus
            .values()
            .filter_map(|g| g.squadron.as_deref())
            .collect();
        let mut waiting: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for a in air.aircraft.values() {
            if a.condition == Condition::Active
                && air.squadrons[&a.squadron].side == self.side
                && !crewed.contains(a.squadron.as_str())
            {
                waiting.entry(&a.facility).or_default().insert(&a.squadron);
            }
        }
        let wanted: Vec<String> = waiting
            .into_iter()
            .filter(|(facility, squadrons)| {
                let called = air
                    .called
                    .iter()
                    .filter(|(s, f)| *s == self.side && f == facility)
                    .count();
                called < squadrons.len()
            })
            .map(|(facility, _)| facility.to_owned())
            .collect();
        wanted.into_iter().find_map(|facility| {
            let order = Order::Air(AirOrder::CallSgsu { facility });
            attempt(data, state, self.side, order)
        })
    }

    pub(crate) fn air(
        &mut self,
        data: &Data,
        state: &mut GameState,
        step: AirStep,
    ) -> Option<Move> {
        // A standing order, given once; the step goes on.
        if state
            .air
            .as_ref()
            .is_some_and(|a| !a.flak_reserve.contains_key(&self.side))
        {
            let order = Order::Air(AirOrder::FlakReserve { ammo: FLAK_RESERVE });
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        if let Some(m) = self.call_crews(data, state) {
            return Some(m);
        }
        match step {
            AirStep::Strategic => {
                let order = self.strategic_plan(data, state);
                attempt(data, state, self.side, Order::Air(order))
            }
            AirStep::Convoy => {
                let sorties = self.convoy_flights(data, state);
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
            AirStep::Maintenance => self.maintain(data, state),
            AirStep::Missions => {
                let mut sorties = Vec::new();
                self.abandon_fields(data, state, &mut sorties);
                self.raids(data, state, &mut sorties);
                self.patrols(data, state, &mut sorties);
                self.tripoli_raid(data, state, &mut sorties);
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

    /// The side's planes standing ready or not, by squadron and facility,
    /// with their type's id.
    fn squadrons_at(&self, state: &GameState) -> BTreeMap<(String, String), (String, u32)> {
        let mut out: BTreeMap<(String, String), (String, u32)> = BTreeMap::new();
        let Some(air) = &state.air else {
            return out;
        };
        for a in air.aircraft.values() {
            if air.squadrons[&a.squadron].side == self.side && a.condition == Condition::Active {
                out.entry((a.squadron.clone(), a.facility.clone()))
                    .or_insert((a.type_id.clone(), 0))
                    .1 += 1;
            }
        }
        out
    }

    /// Adds to `out` the most planes of one squadron the engine will take
    /// on `mission`; `order` makes the whole order to try.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn add_most(
        &self,
        data: &Data,
        state: &GameState,
        out: &mut Vec<Sortie>,
        (squadron, from): (&str, &str),
        count: u32,
        mission: Mission,
        order: &dyn Fn(&[Sortie]) -> AirOrder,
    ) -> bool {
        // The ready complement, then fewer where the engine will not.
        for count in [count.min(12), count.min(9), count.min(6), count.min(3), 1] {
            out.push(Sortie {
                squadron: squadron.to_owned(),
                from: from.to_owned(),
                count,
                mission: mission.clone(),
                night: false,
            });
            if state
                .clone()
                .apply(data, self.side, Order::Air(order(out)))
                .is_ok()
            {
                return true;
            }
            out.pop();
        }
        false
    }

    fn strategic_plan(&self, data: &Data, state: &GameState) -> AirOrder {
        let mut squadrons = BTreeSet::new();
        let mut recon = Vec::new();
        let lanes: Vec<u8> = data.convoy_lanes.lanes.iter().map(|l| l.lane).collect();
        let off_africa = |facility: &str| {
            state.air.as_ref().is_some_and(|air| {
                matches!(&air.facilities[facility].at, Site::Away(a) if MEDITERRANEAN.contains(&a.as_str()))
            })
        };
        let mut scouts = 0;
        let raids_allowed = data.air.malta.commitment(&data.scenario.id, 1) != Allowed::Times(0);
        let mut raiding = false;
        for ((squadron, from), (type_id, count)) in self.squadrons_at(state) {
            let t = &data.air.types[&type_id];
            if self.side == Side::Axis {
                if off_africa(&from) && (t.can.cap || t.can.bomb) {
                    raiding |= t.can.bomb;
                    squadrons.insert(squadron);
                }
                continue;
            }
            // Malta's fighters, where the Axis may raid it.
            if raids_allowed && off_africa(&from) && t.can.cap {
                squadrons.insert(squadron.clone());
            }
            // Malta's bombers have nothing else to do.
            if off_africa(&from) && (t.can.bomb || t.torpedo > 0) {
                squadrons.insert(squadron.clone());
            }
            if !t.can.recon || t.can.cap {
                continue;
            }
            // Each scout squadron starts on the next lane.
            for i in 0..lanes.len() {
                let lane = lanes[(scouts + i) % lanes.len()];
                let mut held = squadrons.clone();
                held.insert(squadron.clone());
                let order = |r: &[Sortie]| AirOrder::Plan {
                    squadrons: held.clone(),
                    recon: r.to_vec(),
                    raid: None,
                };
                if self.add_most(
                    data,
                    state,
                    &mut recon,
                    (&squadron, &from),
                    count,
                    Mission::ConvoyRecon { lane },
                    &order,
                ) {
                    squadrons = held;
                    scouts += 1;
                    break;
                }
            }
        }
        // The highest level the engine still takes.
        let raid = raiding
            .then(|| {
                (1..=4).rev().find(|level| {
                    let order = Order::Air(AirOrder::Plan {
                        squadrons: squadrons.clone(),
                        recon: Vec::new(),
                        raid: Some(*level),
                    });
                    state.clone().apply(data, self.side, order).is_ok()
                })
            })
            .flatten();
        AirOrder::Plan {
            squadrons,
            recon,
            raid,
        }
    }

    fn convoy_flights(&self, data: &Data, state: &GameState) -> Vec<Sortie> {
        let mut out = Vec::new();
        let Some(air) = &state.air else {
            return out;
        };
        let order = |s: &[Sortie]| AirOrder::Fly {
            sorties: s.to_vec(),
        };
        // Its own cargo (the Axis), or what reconnaissance found.
        let mut lanes: Vec<u8> = if self.side == Side::Axis && state.air_joint() {
            // The Logistics convoys are the only ones at sea.
            state.air_lanes_at_sea().into_iter().collect()
        } else if self.side == Side::Axis {
            let mut own: Vec<_> = air
                .convoys
                .iter()
                .map(|c| (c.supply + c.depots, c.motorisation, c.lane))
                .collect();
            own.sort_by(|a, b| b.cmp(a));
            own.into_iter().map(|c| c.2).collect()
        } else {
            air.found.iter().copied().collect()
        };
        lanes.dedup();
        // The field on Malta standing highest.
        let field = air
            .facilities
            .iter()
            .filter(|(_, f)| matches!(&f.at, Site::Away(a) if a == "malta") && f.level > 0)
            .max_by_key(|(id, f)| (f.level, std::cmp::Reverse(id.as_str())))
            .map(|(id, _)| id.clone());
        let raids_allowed = data.air.malta.commitment(&data.scenario.id, 1) != Allowed::Times(0);
        for ((squadron, from), (type_id, count)) in self.squadrons_at(state) {
            if !air.strategic.contains(&squadron) {
                continue;
            }
            let t = &data.air.types[&type_id];
            let on_malta = matches!(&air.facilities[&from].at, Site::Away(a) if a == "malta");
            if self.side == Side::Cw && on_malta && t.can.cap {
                if raids_allowed {
                    self.add_most(
                        data,
                        state,
                        &mut out,
                        (&squadron, &from),
                        count,
                        Mission::MaltaCap,
                        &order,
                    );
                }
                continue;
            }
            // The raid: bombers on the field, fighters over them.
            if self.side == Side::Axis
                && air.raid.is_some()
                && let Some(field) = &field
            {
                let mission = if t.can.bomb {
                    Mission::Bomb {
                        target: BombTarget::Facility {
                            facility: field.clone(),
                        },
                    }
                } else {
                    Mission::MaltaCap
                };
                if self.add_most(
                    data,
                    state,
                    &mut out,
                    (&squadron, &from),
                    count,
                    mission,
                    &order,
                ) {
                    continue;
                }
            }
            for &lane in &lanes {
                let missions = if self.side == Side::Axis {
                    vec![Mission::ConvoyCap { lane }]
                } else {
                    [true, false]
                        .into_iter()
                        .filter(|torpedoes| {
                            if *torpedoes {
                                t.torpedo > 0
                            } else {
                                t.can.bomb
                            }
                        })
                        .map(|torpedoes| Mission::ConvoyBomb { lane, torpedoes })
                        .collect()
                };
                if missions.into_iter().any(|m| {
                    self.add_most(data, state, &mut out, (&squadron, &from), count, m, &order)
                }) {
                    break;
                }
            }
        }
        out
    }

    fn raids(&self, data: &Data, state: &GameState, out: &mut Vec<Sortie>) {
        let Some(air) = &state.air else {
            return;
        };
        let before = out.len();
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
            // Those held for strategic missions fly no land support.
            let own = air.squadrons[&a.squadron].side == self.side
                && !air.strategic.contains(&a.squadron);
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
        let mut tries = 0;
        for ((squadron, from), count) in ready {
            if out.len() >= before + RAIDS || tries >= TRIES {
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
    }

    /// Fighters ready to fly, by squadron and facility.
    fn fighters(&self, data: &Data, state: &GameState) -> Vec<(String, String, u32)> {
        let Some(air) = &state.air else {
            return Vec::new();
        };
        let mut ready: BTreeMap<(&str, &str), u32> = BTreeMap::new();
        for a in air.aircraft.values() {
            if air.squadrons[&a.squadron].side == self.side
                && !air.strategic.contains(&a.squadron)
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
                    night: false,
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
