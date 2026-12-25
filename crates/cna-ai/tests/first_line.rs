//! The computer gives the units standing at its base trucks of their own
//! and stores to march on (53.11) and sends them forward, and walks
//! those about to be withdrawn back to it (20.83).

use cna_ai::Ai;
use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_data::schedule::Kind;
use cna_game::data::Data;
use cna_game::piece::{PieceId, PieceKind};
use cna_game::state::{GameState, Modules};

fn base(data: &Data) -> Vec<HexId> {
    ["cairo", "alexandria-east", "alexandria-west"]
        .iter()
        .filter_map(|p| data.map.place(p))
        .map(|p| p.hex.clone())
        .collect()
}

/// Plays until `turn` begins, both sides set up.
fn play_to(data: &Data, state: &mut GameState, ais: &mut [Ai; 2], turn: u8) {
    for _ in 0..40_000 {
        if state.pending.is_none() && state.clock.game_turn >= turn {
            return;
        }
        let Some(side) = state.to_act() else { return };
        ais[usize::from(side == Side::Cw)]
            .act(data, state)
            .unwrap()
            .expect("the side to act acts");
    }
    panic!("Game-Turn {turn} not reached");
}

fn of(state: &GameState, side: Side, kind: PieceKind) -> Vec<PieceId> {
    state
        .pieces
        .values()
        .filter(|p| p.side == side && p.kind == kind && p.hex().is_some())
        .map(|p| p.id.clone())
        .collect()
}

#[test]
fn units_at_the_base_are_given_trucks_and_march_53_11() {
    let data = Data::load("campaign-game").unwrap();
    let mut state = GameState::with_modules(&data, 11, Modules::LOGISTICS).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    play_to(&data, &mut state, &mut ais, 1);
    let base = base(&data);
    let at_base =
        |state: &GameState, id: &PieceId| state.pieces[id].hex().is_some_and(|h| base.contains(h));
    let truckless: Vec<PieceId> = of(&state, Side::Cw, PieceKind::Combat)
        .into_iter()
        .filter(|id| at_base(&state, id) && state.truck_points(id).total() == 0)
        .collect();
    assert!(!truckless.is_empty());
    // Trucks to spare in every convoy standing at the base.
    for id in of(&state, Side::Cw, PieceKind::Convoy) {
        if at_base(&state, &id) {
            state.logistics.lots.entry(id).or_default().trucks.medium += 300;
        }
    }
    play_to(&data, &mut state, &mut ais, 3);
    let given: Vec<&PieceId> = truckless
        .iter()
        .filter(|id| state.truck_points(id).total() > 0)
        .collect();
    assert!(!given.is_empty(), "none of {} has trucks", truckless.len());
    let marched = given
        .iter()
        .filter(|id| state.pieces[**id].hex().is_some() && !at_base(&state, id))
        .count();
    assert!(marched > 0, "none of the {} has left the base", given.len());
    // Foot battalions are put in those trucks and go at their pace (8.92).
    assert!(
        given.iter().any(|id| state.carries_men(id)),
        "none of the {} rides",
        given.len()
    );
}

#[test]
fn a_unit_about_to_be_withdrawn_walks_to_the_base_20_83() {
    let data = Data::load("campaign-game").unwrap();
    let mut state = GameState::with_modules(&data, 11, Modules::LOGISTICS).unwrap();
    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    play_to(&data, &mut state, &mut ais, 1);
    let base = base(&data);
    let cairo = &base[0];
    // A unit the schedule takes later, put out on the road as its turn
    // comes near.
    let (row, unit) = data
        .schedule
        .rows()
        .filter(|r| r.side == Side::Cw && r.kind == Kind::Withdraws && r.at.game_turn > 8)
        .flat_map(|r| r.units.iter().map(move |u| (r, PieceId::from(u))))
        .find(|(_, id)| {
            state.pieces.get(id).is_some_and(|p| {
                p.hex().is_some()
                    && p.cpa
                        .as_ref()
                        .and_then(|c| c.value)
                        .is_some_and(|v| v <= 10)
            })
        })
        .expect("a unit to be withdrawn");
    state.clock.game_turn = row.at.game_turn - 5;
    let out: HexId = data
        .map
        .distance_field(std::slice::from_ref(cairo), 12)
        .into_iter()
        .find(|(h, d)| *d == 12 && data.map.hex(h).is_some())
        .expect("a hex twelve from Cairo")
        .0;
    let location = cna_game::piece::Location::Hex(out.clone());
    for p in state.pieces.values_mut() {
        if p.id == unit || p.attached_to.as_ref() == unit.unit().as_ref() {
            p.location = location.clone();
        }
        if p.id == unit {
            // It stands alone, a counter of its own.
            p.attached_to = None;
        }
    }
    let far = |state: &GameState| {
        let h = state.pieces[&unit].hex().expect("on the map").clone();
        base.iter()
            .filter_map(|b| data.map.distance(&h, b, 40))
            .min()
            .expect("near the base")
    };
    let before = far(&state);
    play_to(&data, &mut state, &mut ais, row.at.game_turn - 4);
    assert!(
        far(&state) < before,
        "{unit}, due at {:?}, is {} from the base, was {before}",
        row.at,
        far(&state)
    );
}
