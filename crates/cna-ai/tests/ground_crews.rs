//! The computer calls a ground crew for a squadron that stands at a
//! receiving base without one (34.82).

use cna_ai::Ai;
use cna_data::scenario::Side;
use cna_game::data::Data;
use cna_game::state::{GameState, Modules};

#[test]
fn the_computer_calls_a_crew_for_a_squadron_without_one_34_82() {
    let data = Data::load("grazianis-offensive").unwrap();
    let mut modules = Modules::ALL;
    modules.air_game = true;
    let mut state = GameState::with_modules(&data, 5, modules).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    // Alexandria's west hex, a receiving place with squadrons at it.
    let base = "E3613";
    // One of the squadrons standing there as play begins.
    let mut taken: Option<String> = None;
    for _ in 0..20_000 {
        let Some(side) = state.to_act() else { break };
        if state.pending.is_none() {
            if (state.clock.game_turn, state.clock.stage) > (2, 2) {
                break;
            }
            if taken.is_none() {
                let air = state.air.as_mut().unwrap();
                // Its crews are lost, and others elsewhere, to leave room.
                let gone: Vec<String> = air
                    .sgsus
                    .iter()
                    .filter(|(_, g)| g.side == Side::Cw)
                    .filter(|(_, g)| g.facility == base || g.facility.starts_with('D'))
                    .map(|(id, _)| id.clone())
                    .collect();
                taken = air
                    .sgsus
                    .values()
                    .filter(|g| g.facility == base)
                    .find_map(|g| g.squadron.clone());
                for id in gone {
                    air.sgsus.remove(&id);
                }
            }
        }
        ais[usize::from(side == Side::Cw)]
            .act(&data, &mut state)
            .unwrap()
            .expect("the side to act acts");
    }
    let squadron = taken.expect("a crewed squadron at the base");
    let air = state.air.as_ref().unwrap();
    assert!(
        air.sgsus
            .values()
            .any(|g| g.squadron.as_ref() == Some(&squadron)),
        "{squadron} has a crew again"
    );
}
