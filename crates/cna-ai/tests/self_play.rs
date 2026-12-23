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
