//! What building and raid offers cost the computer (24.5, 27.91): the same
//! games with `works_in_play` on and off. Not a check: run it with
//! `cargo test --release -p cna-ai --test timing_works -- --ignored --nocapture`.

use cna_ai::Ai;
use cna_data::scenario::Side;
use cna_game::data::Data;
use cna_game::state::{GameState, Modules};
use std::time::{Duration, Instant};

#[test]
#[ignore = "a measurement, not a check"]
fn timing_with_and_without_works_in_play() {
    for slug in ["grazianis-offensive", "campaign-game"] {
        let data = Data::load(slug).unwrap();
        for works in [false, true] {
            let mut modules = Modules::LOGISTICS;
            modules.works_in_play = works;
            let mut state = GameState::with_modules(&data, 7, modules).unwrap();
            let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
            let first = state.clock.game_turn;
            let (mut offers, mut asked) = (Duration::ZERO, 0);
            let mut orders = 0;
            let start = Instant::now();
            while let Some(side) = state.to_act() {
                if state.clock.game_turn >= first + 3 {
                    break;
                }
                let t = Instant::now();
                std::hint::black_box(state.building_options(&data, side));
                std::hint::black_box(state.raid_options(&data, side));
                offers += t.elapsed();
                asked += 1;
                ais[usize::from(side == Side::Cw)]
                    .act(&data, &mut state)
                    .unwrap();
                orders += 1;
            }
            let total = start.elapsed() - offers;
            eprintln!(
                "{slug} works_in_play {works}: {total:?} for {orders} orders to GT{}; one offer query after every order {offers:?} over {asked}",
                state.clock.game_turn
            );
        }
    }
}
