//! The AI against itself: it must always have a legal answer, and both
//! sides must actually do something.

use cna_ai::Ai;
use cna_data::scenario::Side;
use cna_game::air::{AirOrder, Mission};
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::state::{GameState, Modules};
use std::collections::BTreeMap;

/// Orders far beyond what `stages` OpStages take: a loop, if reached.
const LIMIT: usize = 20_000;

fn play(slug: &str, seed: u64, stages: usize) -> (GameState, BTreeMap<&'static str, usize>) {
    let data = Data::load(slug).unwrap();
    let mut state = GameState::with_modules(&data, seed, Modules::ALL).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let mut tally = BTreeMap::new();
    let mut seen = 0;
    let mut at = None;
    for n in 0.. {
        assert!(n < LIMIT, "{slug}: stuck at {}", state.clock);
        let Some(side) = state.to_act() else { break };
        if state.pending.is_none() {
            let now = (state.clock.game_turn, state.clock.stage);
            if at != Some(now) {
                at = Some(now);
                seen += 1;
                if seen > stages {
                    break;
                }
            }
        }
        let ai = &mut ais[usize::from(side == Side::Cw)];
        let m = ai
            .act(&data, &mut state)
            .unwrap_or_else(|e| panic!("{slug}: {side} at {}: {e:?}", state.clock))
            .expect("the side to act acts");
        let kind = match m.order {
            Order::Place { .. } => "place",
            Order::Move { .. } => "move",
            Order::Barrage { ref fires } if !fires.is_empty() => "barrage",
            Order::AssignForces { ref assignments } if !assignments.is_empty() => "assign",
            Order::Assault { .. } => "assault",
            _ => "other",
        };
        *tally.entry(kind).or_default() += 1;
    }
    (state, tally)
}

#[test]
fn grazianis_offensive_plays_out() {
    let (state, tally) = play("grazianis-offensive", 7, usize::MAX);
    eprintln!("{tally:?} at {}", state.clock);
    assert!(state.is_over());
    assert!(tally.get("move").is_some_and(|&n| n > 0), "{tally:?}");
    assert!(tally.get("assault").is_some_and(|&n| n > 0), "{tally:?}");
}

#[test]
fn every_scenario_takes_the_ai_for_two_opstages() {
    let dir = cna_data::repo_root().join("vendor/cna/data/scenarios");
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let slug = name.strip_suffix(".json").unwrap();
        let (state, tally) = play(slug, 11, 2);
        eprintln!("{slug}: {tally:?} at {}", state.clock);
    }
}

/// Operation Brevity, both sides the AI, thirty seeds: every game reaches
/// its end. The spread of results is printed as a balance check; it is
/// no proof of balance.
#[test]
fn operation_brevity_plays_out_thirty_times() {
    let mut spread: BTreeMap<String, usize> = BTreeMap::new();
    let mut held: BTreeMap<i32, usize> = BTreeMap::new();
    let mut assaults = 0;
    for seed in 1..=30 {
        let (state, tally) = play("operation-brevity", seed, usize::MAX);
        let report = state.over.as_ref().unwrap_or_else(|| {
            panic!("seed {seed}: not over at {}", state.clock);
        });
        let result = match (report.axis, report.cw) {
            (Some(l), None) => format!("Axis {l:?}"),
            (None, Some(l)) => format!("Commonwealth {l:?}"),
            other => panic!("seed {seed}: one side wins: {other:?}"),
        };
        *spread.entry(result).or_default() += 1;
        *held.entry(report.points.unwrap().cw).or_default() += 1;
        assaults += tally.get("assign").copied().unwrap_or(0);
    }
    eprintln!(
        "spread {spread:?}; hexes the Commonwealth held {held:?}; {assaults} force assignments"
    );
    assert_eq!(spread.values().sum::<usize>(), 30);
    assert!(assaults > 0, "nobody ever attacked");
}

/// With the Air Game on, both sides the AI: the game reaches its end and
/// aircraft fly.
#[test]
fn grazianis_offensive_plays_out_with_the_air_game() {
    let data = Data::load("grazianis-offensive").unwrap();
    let mut modules = Modules::ALL;
    modules.air_game = true;
    let (mut scouting, mut strikes) = (0, 0);
    for seed in [7, 8] {
        let mut state = GameState::with_modules(&data, seed, modules).unwrap();
        let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
        let (mut raids, mut maintained) = (0, 0);
        let (mut patrols, mut answers) = (0, 0);
        for n in 0.. {
            assert!(n < LIMIT, "stuck at {}", state.clock);
            let Some(side) = state.to_act() else { break };
            let ai = &mut ais[usize::from(side == Side::Cw)];
            let m = ai
                .act(&data, &mut state)
                .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock))
                .expect("the side to act acts");
            match m.order {
                Order::Air(AirOrder::Fly { ref sorties }) => {
                    for s in sorties {
                        match s.mission {
                            Mission::ConvoyBomb { .. } => strikes += 1,
                            Mission::Cap { .. } => patrols += 1,
                            _ => raids += 1,
                        }
                    }
                }
                Order::Air(AirOrder::Respond { .. } | AirOrder::Engage { .. }) => answers += 1,
                Order::Air(AirOrder::Plan { ref recon, .. }) => scouting += recon.len(),
                Order::Air(AirOrder::MaintainAll) => maintained += 1,
                _ => {}
            }
        }
        eprintln!(
            "seed {seed}: {raids} raids, {patrols} patrols, {answers} answers, \
             {maintained} maintenance orders"
        );
        assert!(state.is_over());
        state.air_check().unwrap();
        assert!(raids > 0 && patrols > 0 && answers > 0 && maintained > 0);
    }
    eprintln!("{scouting} convoy reconnaissance flights, {strikes} convoy strikes");
    assert!(scouting > 0 && strikes > 0);
}

/// Prints what an AI game costs per OpStage, with and without the Air
/// Game, and where the time goes. Not a check: run it with
/// `cargo test -p cna-ai --test self_play -- --ignored --nocapture timing`.
#[test]
#[ignore = "a measurement, not a check"]
fn timing_per_opstage_with_and_without_the_air_game() {
    use std::time::{Duration, Instant};
    let data = Data::load("grazianis-offensive").unwrap();
    for air_game in [false, true] {
        let mut modules = Modules::ALL;
        modules.air_game = air_game;
        let mut state = GameState::with_modules(&data, 7, modules).unwrap();
        let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
        let mut stages = std::collections::BTreeSet::new();
        let mut by: BTreeMap<String, (Duration, u32)> = BTreeMap::new();
        let start = Instant::now();
        while let Some(side) = state.to_act() {
            stages.insert((state.clock.game_turn, state.clock.stage));
            let what = match &state.pending {
                Some(cna_game::state::Pending::Air { step, .. }) => format!("air {step:?}"),
                Some(_) => "other pending".into(),
                None => format!("{:?}", state.clock.phase),
            };
            let t = Instant::now();
            ais[usize::from(side == Side::Cw)]
                .act(&data, &mut state)
                .unwrap();
            let e = by.entry(what).or_default();
            e.0 += t.elapsed();
            e.1 += 1;
        }
        let total = start.elapsed();
        eprintln!(
            "air_game {air_game}: {total:?} for {} OpStages, {:?} each",
            stages.len(),
            total / stages.len() as u32
        );
        let mut by: Vec<_> = by.into_iter().collect();
        by.sort_by_key(|(_, (d, _))| std::cmp::Reverse(*d));
        for (what, (d, n)) in by.into_iter().take(10) {
            eprintln!("  {what}: {d:?} over {n}");
        }
    }
}

/// Graziani's gives the Axis nothing to raid Malta with, so a squadron is
/// moved to Sicily by hand: the AI picks a level and, where the dice let
/// anything fly, sends it at a Maltese field.
#[test]
fn the_axis_ai_raids_malta_from_sicily() {
    use cna_game::air::{AirStep, BombTarget, Facility, Site};
    use cna_game::state::Pending;
    let data = Data::load("grazianis-offensive").unwrap();
    let mut modules = Modules::ALL;
    modules.air_game = true;
    let mut raided = false;
    for seed in 0..12 {
        let mut state = GameState::with_modules(&data, seed, modules).unwrap();
        let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
        for n in 0.. {
            assert!(n < LIMIT, "stuck at {}", state.clock);
            if matches!(
                state.pending,
                Some(Pending::Air {
                    step: AirStep::Strategic,
                    ..
                })
            ) {
                break;
            }
            let side = state.to_act().unwrap();
            ais[usize::from(side == Side::Cw)]
                .act(&data, &mut state)
                .unwrap();
        }
        let air = state.air.as_mut().unwrap();
        air.facilities.insert(
            "sicily".into(),
            Facility {
                side: Side::Axis,
                name: "Sicily".into(),
                kind: cna_data::air::FacilityType::Airfield,
                at: Site::Away("sicily".into()),
                level: 12,
                busy: Default::default(),
            },
        );
        for a in air.aircraft.values_mut() {
            if a.type_id == "aircraft:it:s-m-79-sparviero" {
                a.facility = "sicily".into();
                a.refitted = true;
                a.fuelled = true;
                a.armed = true;
            }
        }
        while matches!(
            state.pending,
            Some(Pending::Air {
                step: AirStep::Strategic | AirStep::Convoy,
                ..
            })
        ) {
            let side = state.to_act().unwrap();
            let m = ais[usize::from(side == Side::Cw)]
                .act(&data, &mut state)
                .unwrap()
                .unwrap();
            match m.order {
                Order::Air(AirOrder::Plan { raid, .. }) if side == Side::Axis => {
                    assert_eq!(raid, Some(1), "Graziani's allows level I only");
                }
                Order::Air(AirOrder::Fly { sorties }) if side == Side::Axis => {
                    raided |= sorties.iter().any(|s| {
                        matches!(
                            s.mission,
                            Mission::Bomb {
                                target: BombTarget::Facility { .. }
                            }
                        )
                    });
                }
                _ => {}
            }
        }
        state.air_check().unwrap();
    }
    assert!(raided);
}
