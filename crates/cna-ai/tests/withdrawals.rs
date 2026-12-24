//! The computer keeps in Cairo and Alexandria the trucks a coming
//! Commonwealth withdrawal must take with it (R-157).

use cna_ai::Ai;
use cna_data::scenario::Side;
use cna_data::time::GameTime;
use cna_game::data::Data;
use cna_game::piece::PieceKind;
use cna_game::state::{GameState, Modules};

/// Truck value, in half points, of the Commonwealth's convoys in Cairo
/// and Alexandria.
fn at_base(data: &Data, state: &GameState) -> u32 {
    let places: Vec<_> = ["cairo", "alexandria-east", "alexandria-west"]
        .iter()
        .filter_map(|p| data.map.place(p))
        .map(|p| p.hex.clone())
        .collect();
    state
        .pieces
        .values()
        .filter(|p| p.side == Side::Cw && p.kind == PieceKind::Convoy)
        .filter(|p| p.hex().is_some_and(|h| places.contains(h)))
        .map(|p| state.truck_points(&p.id))
        .map(|t| t.light + 2 * t.medium + 4 * t.heavy)
        .sum()
}

#[test]
fn the_computer_keeps_the_trucks_a_coming_withdrawal_needs_r_157() {
    let data = Data::load("campaign-game").unwrap();
    let mut state = GameState::with_modules(&data, 11, Modules::LOGISTICS).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let mut stages = Vec::new();
    for _ in 0..20_000 {
        let Some(side) = state.to_act() else { break };
        if state.pending.is_none() {
            let now = (state.clock.game_turn, state.clock.stage);
            // Once set up, on to the month of the first withdrawal.
            if stages.is_empty() {
                state.clock.game_turn = 12;
            }
            let now = if stages.is_empty() { (12, now.1) } else { now };
            if !stages.contains(&now) {
                stages.push(now);
                if stages.len() > 3 {
                    break;
                }
            }
        }
        ais[usize::from(side == Side::Cw)]
            .act(&data, &mut state)
            .unwrap()
            .expect("the side to act acts");
    }
    let due: u32 = data
        .schedule
        .withdrawals(Side::Cw, GameTime::new(13, 3))
        .filter_map(|r| r.transport)
        .map(|t| 2 * t.truck_value)
        .sum();
    assert!(due > 0);
    assert!(
        at_base(&data, &state) >= due,
        "{} of {due} half points left at the base",
        at_base(&data, &state)
    );
}
