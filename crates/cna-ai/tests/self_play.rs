//! The AI against itself: it must always have a legal answer, and both
//! sides must actually do something.

use cna_ai::Ai;
use cna_data::scenario::Side;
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
