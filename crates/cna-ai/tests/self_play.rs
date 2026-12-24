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
    play_with(slug, seed, stages, Modules::ALL)
}

fn play_with(
    slug: &str,
    seed: u64,
    stages: usize,
    modules: Modules,
) -> (GameState, BTreeMap<&'static str, usize>) {
    let data = Data::load(slug).unwrap();
    let mut state = GameState::with_modules(&data, seed, modules).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let mut tally = BTreeMap::new();
    let mut seen = 0;
    let mut recent = Vec::new();
    let mut at = None;
    for n in 0.. {
        if n == LIMIT - 8 {
            eprintln!("last orders: {tally:?} {recent:?}");
        }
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
        if n >= LIMIT - 20 {
            recent.push(format!("{:?}", m.order));
        }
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

/// Every scenario the Air Game is built for, three Game-Turns of the
/// computer against itself: no order of its own refused, nothing stuck.
#[test]
fn every_air_scenario_takes_the_ai_for_three_game_turns() {
    let mut modules = Modules::ALL;
    modules.air_game = true;
    for slug in cna_game::air::SUPPORTED_SCENARIOS {
        let started = std::time::Instant::now();
        let (state, _) = play_with(slug, 11, 9, modules);
        state.air_check().unwrap_or_else(|e| panic!("{slug}: {e}"));
        eprintln!("{slug}: at {} after {:?}", state.clock, started.elapsed());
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

/// The Logistics Game, both sides the AI: it keeps its army supplied as
/// far as its convoys reach, it always has a legal order, and the game
/// reaches its end with every point of supply accounted for. What it
/// cannot keep from starving is printed. `CNA_SEEDS=1,2` measures others.
#[test]
fn the_logistics_game_plays_out() {
    let seeds = std::env::var("CNA_SEEDS").unwrap_or_else(|_| "7".into());
    for seed in seeds.split(',') {
        logistics_game(seed.parse().unwrap());
    }
}

fn logistics_game(seed: u64) {
    eprintln!("== seed {seed}");
    let data = Data::load("grazianis-offensive").unwrap();
    let started = std::time::Instant::now();
    let (state, tally) = play_with("grazianis-offensive", seed, usize::MAX, Modules::LOGISTICS);
    let stages = f64::from(state.clock.game_turn) * 3.0;
    eprintln!(
        "{tally:?} at {}; {:.1} ms a stage",
        state.clock,
        started.elapsed().as_secs_f64() * 1000.0 / stages
    );
    for side in [Side::Axis, Side::Cw] {
        eprintln!("{side}: {:?}", state.logistics.ledger.get(&side));
        let units = state
            .pieces
            .values()
            .filter(|p| p.side == side && p.toe > 0 && p.hex().is_some());
        let (mut all, mut unfed, mut thirsty, mut dry_tanks) = (0, 0, 0, 0);
        for p in units {
            all += 1;
            unfed += u32::from(state.logistics.rations.unfed.contains_key(&p.id));
            thirsty += u32::from(state.logistics.water.thirst.contains_key(&p.id));
            dry_tanks += u32::from(state.logistics.held.get(&p.id).is_some_and(|h| h.fuel == 0));
        }
        eprintln!(
            "{side}: {all} units, {unfed} unfed, {thirsty} thirsty, {dry_tanks} with empty tanks"
        );
    }
    assert!(state.is_over());
    assert!(tally.get("move").is_some_and(|&n| n > 0), "{tally:?}");
    state.check_invariants(&data).unwrap();
}

/// Slice 7: every scenario the Logistics Game is built for, both sides
/// the AI, for three Game-Turns: no order is refused, nothing soft-locks
/// and every point of supply is accounted for.
#[test]
fn every_logistics_scenario_takes_the_ai_for_three_game_turns() {
    let only = std::env::var("CNA_SCENARIOS").ok();
    for slug in [
        "italian-campaign",
        "rommels-arrival",
        "desert-fox-campaign",
        "short-campaign-game",
        "operation-crusader",
        "the-last-chance",
        "the-long-retreat",
        "campaign-game",
    ] {
        if only
            .as_ref()
            .is_some_and(|o| !o.split(',').any(|o| o == slug))
        {
            continue;
        }
        let started = std::time::Instant::now();
        let data = Data::load(slug).unwrap();
        let (state, tally) = play_with(slug, 7, 9, Modules::LOGISTICS);
        eprintln!(
            "{slug}: {} at {} in {:.0} s; {:?}",
            tally.values().sum::<usize>(),
            state.clock,
            started.elapsed().as_secs_f64(),
            tally
        );
        state.check_invariants(&data).unwrap();
        state.check_logistics(&data).unwrap();
    }
}

/// The Air and Logistics Games together (33.0, 48.0), both sides the AI:
/// no order refused, the books kept, aircraft fly, and no side's ground
/// crews are all left short. `CNA_JOINT` names one scenario; `CNA_STAGES`
/// sets how far.
#[test]
fn every_air_scenario_takes_the_ai_with_both_games() {
    let mut modules = Modules::LOGISTICS;
    modules.air_game = true;
    let only = std::env::var("CNA_JOINT").ok();
    let stages: usize = std::env::var("CNA_STAGES").map_or(9, |s| s.parse().unwrap());
    for slug in cna_game::air::SUPPORTED_SCENARIOS {
        if only.as_ref().is_some_and(|o| o != slug) {
            continue;
        }
        let data = Data::load(slug).unwrap();
        let mut state = GameState::with_modules(&data, 11, modules).unwrap();
        let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
        let started = std::time::Instant::now();
        let (mut at, mut seen) = (None, 0);
        let mut flown = [0usize; 2];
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
                    state.check_logistics(&data).unwrap();
                }
            }
            let who = usize::from(side == Side::Cw);
            let m = ais[who]
                .act(&data, &mut state)
                .unwrap_or_else(|e| panic!("{slug}: {side} at {}: {e:?}", state.clock))
                .expect("the side to act acts");
            if let Order::Air(AirOrder::Fly { ref sorties }) = m.order {
                flown[who] += sorties.len();
            }
            if std::env::var("CNA_TRACE").is_ok() && n % 100 == 0 {
                eprintln!("{n} {side} {:?} {} {:.300}", started.elapsed(), state.clock, format!("{:?}", m.order));
            }
        }
        state.check_logistics(&data).unwrap();
        state.check_invariants(&data).unwrap();
        state.air_check().unwrap();
        let air = state.air.as_ref().unwrap();
        for side in [Side::Axis, Side::Cw] {
            let ready = air
                .aircraft
                .values()
                .filter(|a| air.squadrons[&a.squadron].side == side && a.fuelled)
                .count();
            let short = air
                .unsupplied
                .iter()
                .filter(|g| air.sgsus.get(*g).is_some_and(|g| g.side == side))
                .count();
            let crews = air.sgsus.values().filter(|g| g.side == side).count();
            eprintln!(
                "{slug} {side}: {ready} planes fuelled, {short} of {crews} crews short, \
                 spent {:?}",
                state.logistics.ledger.get(&side).map(|l| l.spent)
            );
            assert!(ready > 0, "{slug}: {side} has no plane fuelled");
            assert!(short < crews.max(1), "{slug}: every {side} crew goes short");
        }
        eprintln!(
            "{slug}: {flown:?} sorties, at {} after {:?}",
            state.clock,
            started.elapsed()
        );
        assert!(flown.iter().sum::<usize>() > 0, "{slug}: nothing flew");
    }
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

/// Rommel's Arrival stands German bombers in Sicily (61.42, 43.1): the
/// Axis computer raids Malta with them from its first strategic stages.
#[test]
fn the_axis_ai_raids_malta_from_sicily() {
    use cna_game::air::BombTarget;
    let data = Data::load("rommels-arrival").unwrap();
    let mut modules = Modules::ALL;
    modules.air_game = true;
    let mut raided = false;
    for seed in 0..6 {
        let mut state = GameState::with_modules(&data, seed, modules).unwrap();
        let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
        for n in 0.. {
            assert!(n < LIMIT, "stuck at {}", state.clock);
            if raided || state.clock.game_turn > data.scenario.start.game_turn + 1 {
                break;
            }
            let Some(side) = state.to_act() else { break };
            let m = ais[usize::from(side == Side::Cw)]
                .act(&data, &mut state)
                .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock))
                .expect("the side to act acts");
            if let Order::Air(AirOrder::Fly { sorties }) = m.order
                && side == Side::Axis
            {
                raided |= sorties.iter().any(|s| {
                    s.from == "sicily"
                        && matches!(
                            s.mission,
                            Mission::Bomb {
                                target: BombTarget::Facility { .. }
                            }
                        )
                });
            }
        }
        state.air_check().unwrap();
        if raided {
            break;
        }
    }
    assert!(raided);
}
