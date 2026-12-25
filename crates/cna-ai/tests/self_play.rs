//! The AI against itself: it must always have a legal answer, and both
//! sides must actually do something.

use cna_ai::Ai;
use cna_data::scenario::Side;
use cna_game::air::{AirOrder, Mission};
use cna_game::data::Data;
use cna_game::logistics::{Source, Supply};
use cna_game::order::Order;
use cna_game::piece::{PieceId, PieceKind};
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

/// Every scenario the Air Game is built for, three Game-Turns of the
/// computer against itself: no order of its own refused, nothing stuck.
fn air_scenario(slug: &str) {
    let mut modules = Modules::ALL;
    modules.air_game = true;
    let started = std::time::Instant::now();
    let (state, _) = play_with(slug, 11, 9, modules);
    state.air_check().unwrap_or_else(|e| panic!("{slug}: {e}"));
    eprintln!("{slug}: at {} after {:?}", state.clock, started.elapsed());
}

/// Slice 7: every scenario the Logistics Game is built for, both sides
/// the AI, for three Game-Turns: no order is refused, nothing soft-locks
/// and every point of supply is accounted for.
fn logistics_scenario(slug: &str) {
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

/// The Air and Logistics Games together (33.0, 48.0), both sides the AI,
/// for three Game-Turns: no order refused, the books kept, aircraft fly,
/// and no side's ground crews are all left short.
fn joint_scenario(slug: &str) {
    let data = Data::load(slug).unwrap();
    let mut state = GameState::with_modules(&data, 11, joint()).unwrap();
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
                if seen > 9 {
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
        let (short, crews) = crews_short(&state, side);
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

fn joint() -> Modules {
    let mut modules = Modules::LOGISTICS;
    modules.air_game = true;
    modules
}

/// The side's ground crews left short, and all of them.
fn crews_short(state: &GameState, side: Side) -> (usize, usize) {
    let air = state.air.as_ref().unwrap();
    let short = air
        .unsupplied
        .iter()
        .filter(|g| air.sgsus.get(*g).is_some_and(|g| g.side == side))
        .count();
    let crews = air.sgsus.values().filter(|g| g.side == side).count();
    (short, crews)
}

/// One test a scenario, so that they run side by side.
macro_rules! scenarios {
    ($run:ident: $($name:ident $slug:literal),* $(,)?) => {
        mod $run {
            $(
                #[test]
                fn $name() {
                    super::$run($slug);
                }
            )*

            /// The list above is the engine's.
            #[test]
            fn every_scenario_is_listed() {
                for slug in super::listed(stringify!($run)) {
                    assert!([$($slug),*].contains(slug), "{slug} is not tested");
                }
            }
        }
    };
}

fn listed(which: &str) -> &'static [&'static str] {
    if which == "logistics_scenario" {
        &[]
    } else {
        &cna_game::air::SUPPORTED_SCENARIOS
    }
}

scenarios!(air_scenario:
    grazianis "grazianis-offensive",
    italian "italian-campaign",
    rommels_arrival "rommels-arrival",
    desert_fox "desert-fox-campaign",
    short_campaign "short-campaign-game",
    crusader "operation-crusader",
    last_chance "the-last-chance",
    long_retreat "the-long-retreat",
    campaign "campaign-game",
);

scenarios!(logistics_scenario:
    italian "italian-campaign",
    rommels_arrival "rommels-arrival",
    desert_fox "desert-fox-campaign",
    short_campaign "short-campaign-game",
    crusader "operation-crusader",
    last_chance "the-last-chance",
    long_retreat "the-long-retreat",
    campaign "campaign-game",
);

scenarios!(joint_scenario:
    grazianis "grazianis-offensive",
    italian "italian-campaign",
    rommels_arrival "rommels-arrival",
    desert_fox "desert-fox-campaign",
    short_campaign "short-campaign-game",
    crusader "operation-crusader",
    last_chance "the-last-chance",
    long_retreat "the-long-retreat",
    campaign "campaign-game",
);

/// The crews short and the crews on the map of each side, after three
/// Game-Turns of Graziani's offensive with both games on.
fn crews_after(seed: u64) -> [(usize, usize); 2] {
    let data = Data::load("grazianis-offensive").unwrap();
    let mut state = GameState::with_modules(&data, seed, joint()).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    for n in 0.. {
        assert!(n < LIMIT, "stuck at {}", state.clock);
        let Some(side) = state.to_act() else { break };
        if state.clock.game_turn > data.scenario.start.game_turn + 2 {
            break;
        }
        ais[usize::from(side == Side::Cw)]
            .act(&data, &mut state)
            .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock));
    }
    [Side::Axis, Side::Cw].map(|side| crews_short(&state, side))
}

/// With both games on the computer keeps most of its ground crews fed
/// (35.14): it bases its squadrons by its dumps and carries to them. One
/// game says little (0 to 22 of the Axis's 39 crews go short, by the
/// dice), so the bound is on eight together.
#[test]
fn the_computer_keeps_its_ground_crews_supplied() {
    let games: Vec<_> = [1, 2, 3, 4, 5, 6, 7, 11]
        .map(|seed| std::thread::spawn(move || crews_after(seed)))
        .into_iter()
        .map(|game| game.join().unwrap())
        .collect();
    for (i, side) in [Side::Axis, Side::Cw].into_iter().enumerate() {
        let short: usize = games.iter().map(|g| g[i].0).sum();
        let crews: usize = games.iter().map(|g| g[i].1).sum();
        assert!(short * 3 <= crews, "{side}: {short} of {crews} crews short");
    }
}

/// The computer never carries supplies to and fro: at no one moment of the
/// clock does a convoy take from a dump the stores or ammunition that
/// convoys have put into it, or put back what they took. Once it took an
/// airfield's supplies off and brought them back without end. (Later in an
/// OpStage, the units they were put down for having gone, they may rightly
/// be picked up again.)
#[test]
fn the_computer_never_carries_supplies_to_and_fro() {
    for (slug, modules) in [
        ("grazianis-offensive", joint()),
        ("the-last-chance", joint()),
        ("operation-crusader", Modules::LOGISTICS),
    ] {
        let data = Data::load(slug).unwrap();
        let mut state = GameState::with_modules(&data, 11, modules).unwrap();
        let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
        let mut moved = std::collections::BTreeSet::new();
        let mut at = None;
        for n in 0.. {
            assert!(n < LIMIT, "{slug}: stuck at {}", state.clock);
            let Some(side) = state.to_act() else { break };
            if state.clock.game_turn > data.scenario.start.game_turn + 1 {
                break;
            }
            if at != Some(state.clock) {
                at = Some(state.clock);
                moved.clear();
            }
            let m = ais[usize::from(side == Side::Cw)]
                .act(&data, &mut state)
                .unwrap_or_else(|e| panic!("{slug}: {side} at {}: {e:?}", state.clock))
                .expect("the side to act acts");
            let Order::TransferSupply {
                from, to, supply, ..
            } = m.order
            else {
                continue;
            };
            if !matches!(supply, Supply::Stores | Supply::Ammo) {
                continue;
            }
            let hex = |id: &PieceId| state.pieces.get(id).and_then(|p| p.hex()).cloned();
            let convoy = |id: &PieceId| {
                state
                    .pieces
                    .get(id)
                    .is_some_and(|p| p.kind == PieceKind::Convoy)
            };
            // Into a dump (true) or out of one (false), by a convoy.
            let carried = match &from {
                Source::Trucks(c) if convoy(c) && state.logistics.dumps.contains_key(&to) => {
                    hex(&to).map(|h| (h, true))
                }
                Source::Dump(d) if convoy(&to) => hex(d).map(|h| (h, false)),
                _ => None,
            };
            if let Some((h, into)) = carried {
                assert!(
                    !moved.contains(&(h.clone(), supply, !into)),
                    "{slug}: {side} carries {supply:?} to and fro at {h}, {}",
                    state.clock
                );
                moved.insert((h, supply, into));
            }
        }
    }
}

/// However the computer errs, its turn ends: out of patience it gives the
/// answer that does nothing, and the game goes on.
#[test]
fn a_computer_turn_ends_when_patience_runs_out() {
    let data = Data::load("grazianis-offensive").unwrap();
    let mut state = GameState::with_modules(&data, 7, joint()).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let start = data.scenario.start.game_turn;
    let mut at = BTreeMap::new();
    for n in 0.. {
        assert!(n < LIMIT, "stuck at {}", state.clock);
        let Some(side) = state.to_act() else { break };
        if state.clock.game_turn > start {
            break;
        }
        // Set-up is left its patience: its questions cannot be passed.
        if state.pending.is_none() {
            for ai in &mut ais {
                ai.patience = 3;
            }
        }
        if state.pending.is_none() {
            *at.entry((side, state.clock.to_string())).or_insert(0) += 1;
        }
        ais[usize::from(side == Side::Cw)]
            .act(&data, &mut state)
            .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock));
    }
    let most = at.values().copied().max().unwrap_or(0);
    assert!(most <= 4, "{most} orders at one moment");
}

/// A game saved as a Game-Turn opens and taken up by fresh opponents goes
/// on exactly as it would have.
#[test]
fn a_game_taken_up_from_a_save_plays_on_the_same() {
    let data = Data::load("rommels-arrival").unwrap();
    let turn = |state: &mut GameState, ais: &mut [Ai; 2]| {
        let now = state.clock.game_turn;
        while let Some(side) = state.to_act() {
            if state.clock.game_turn != now {
                break;
            }
            ais[usize::from(side == Side::Cw)]
                .act(&data, state)
                .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock));
        }
    };
    let fresh = || [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let mut state = GameState::with_modules(&data, 5, joint()).unwrap();
    let mut ais = fresh();
    turn(&mut state, &mut ais);
    let saved = state.to_json().unwrap();
    turn(&mut state, &mut ais);
    let mut taken_up = GameState::from_json(&saved, &data).unwrap();
    turn(&mut taken_up, &mut fresh());
    assert!(state.to_json().unwrap() == taken_up.to_json().unwrap());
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

/// A ground crew driven off its field stands on a road, at no facility
/// (35.12), and the computer plays on. It once fell over there.
#[test]
fn a_ground_crew_on_the_road_does_not_stop_the_computer() {
    let data = Data::load("grazianis-offensive").unwrap();
    let mut state = GameState::with_modules(&data, 11, joint()).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let mut moved = false;
    for n in 0.. {
        assert!(n < LIMIT, "stuck at {}", state.clock);
        let Some(side) = state.to_act() else { break };
        if state.clock.game_turn > data.scenario.start.game_turn {
            break;
        }
        if !moved && state.pending.is_none() {
            moved = true;
            let air = state.air.as_mut().unwrap();
            for side in [Side::Axis, Side::Cw] {
                let (id, hex) = air
                    .sgsus
                    .iter()
                    .filter(|(_, g)| g.side == side)
                    .find_map(|(id, g)| {
                        let at = air.facilities.get(&g.facility)?.at.hex()?;
                        Some((id.clone(), at.clone()))
                    })
                    .unwrap();
                let g = air.sgsus.get_mut(&id).unwrap();
                g.facility = String::new();
                g.at = Some(hex);
            }
        }
        ais[usize::from(side == Side::Cw)]
            .act(&data, &mut state)
            .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock));
    }
    assert!(moved);
}
