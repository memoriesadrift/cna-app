//! Small positions in which the right thing to do is plain: attack the
//! weak, leave the strong alone, never stand next to the enemy doing
//! nothing, and bring the army and its supply to where the war is.

use cna_ai::Ai;
use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_game::clock::{Phase, Segment};
use cna_game::combat::RetreatReason;
use cna_game::data::Data;
use cna_game::event::Event;
use cna_game::order::Order;
use cna_game::piece::{Load, Location, PieceId, PieceKind};
use cna_game::state::{GameState, Modules};

fn hex(id: &str) -> HexId {
    HexId::parse(id).unwrap()
}

fn pid(id: &str) -> PieceId {
    PieceId::from(id.to_string())
}

fn ais() -> [Ai; 2] {
    [Ai::new(Side::Axis), Ai::new(Side::Cw)]
}

/// Plays on until `done`, giving every order and its events to `see`.
fn play(
    data: &Data,
    state: &mut GameState,
    ais: &mut [Ai; 2],
    mut done: impl FnMut(&GameState) -> bool,
    mut see: impl FnMut(Side, &Order, &[Event]),
) {
    for _ in 0..40_000 {
        if done(state) {
            return;
        }
        let Some(side) = state.to_act() else { return };
        let m = ais[usize::from(side == Side::Cw)]
            .act(data, state)
            .unwrap()
            .expect("the side to act acts");
        see(side, &m.order, &m.events);
    }
    panic!("stuck at {}", state.clock);
}

/// Operation Brevity as `side`'s first movement segment opens, with only
/// the units of `at` on the map, and a full supply unit for each side in
/// the hexes of `supply`.
fn position(side: Side, at: &[(&str, &[&str])], supply: [&str; 2]) -> (Data, GameState) {
    let data = Data::load("operation-brevity").unwrap();
    let mut state = GameState::with_modules(&data, 3, Modules::ALL).unwrap();
    let opened = |s: &GameState| {
        s.pending.is_none()
            && s.clock.phase == Phase::MovementCombat
            && s.clock.segment == Some(Segment::Movement)
            && s.to_act() == Some(side)
    };
    // The other side's movement, if it comes first, must not matter.
    let mut players = ais();
    play(&data, &mut state, &mut players, opened, |_, _, _| {});
    let mut spare = [false; 2];
    for p in state.pieces.values_mut() {
        let me = usize::from(p.side == Side::Cw);
        if p.kind == PieceKind::SupplyUnit && !spare[me] {
            spare[me] = true;
            p.location = Location::Hex(hex(supply[me]));
            p.load = Some(Load { ammo: 40, fuel: 60 });
        } else if p.hex().is_some() || p.is_pending() {
            p.location = Location::Eliminated;
        }
    }
    for (h, units) in at {
        for u in *units {
            let p = state
                .pieces
                .get_mut(&pid(u))
                .unwrap_or_else(|| panic!("no {u}"));
            p.location = Location::Hex(hex(h));
            p.attached_to = None;
            p.cp_spent = cna_data::cp::Cp::ZERO;
            p.cohesion.level = 0;
        }
    }
    state.moved.clear();
    state.zoc.clear();
    (data, state)
}

/// Every order of `side`'s own movement and combat phase from here.
fn phase_of(data: &Data, state: &mut GameState, side: Side) -> Vec<(Side, Order, Vec<Event>)> {
    let mut seen = Vec::new();
    let mut players = ais();
    let at = state.clock;
    let over = |s: &GameState| {
        s.clock.stage != at.stage || s.clock.phase != at.phase || s.clock.half != at.half
    };
    play(data, state, &mut players, over, |s, o, e| {
        seen.push((s, o.clone(), e.to_vec()));
    });
    assert!(seen.iter().any(|(s, ..)| *s == side));
    seen
}

fn assaults(seen: &[(Side, Order, Vec<Event>)], on: &str) -> usize {
    seen.iter()
        .flat_map(|(_, _, e)| e)
        .filter(|e| matches!(e, Event::Assault { target, probe: false, .. } if *target == hex(on)))
        .count()
}

fn driven_off(seen: &[(Side, Order, Vec<Event>)]) -> usize {
    seen.iter()
        .flat_map(|(_, _, e)| e)
        .filter(|e| {
            matches!(
                e,
                Event::RetreatOrdered {
                    reason: RetreatReason::MustAttack,
                    ..
                }
            )
        })
        .count()
}

const TANKS: &[&str] = &["unit:cw:2-rtr", "unit:cw:4-rtr", "unit:cw:4-rha"];
const GUARDS: &[&str] = &["unit:cw:2-sctgds", "unit:cw:3-cldgds", "unit:cw:1-dur-lt"];

#[test]
fn takes_a_favourable_assault() {
    let (data, mut state) = position(
        Side::Cw,
        &[
            ("C3821", TANKS),
            ("C3822", GUARDS),
            ("C4020", &["unit:it:ii-20-infantry-bn"]),
        ],
        ["C4220", "C3722"],
    );
    let seen = phase_of(&data, &mut state, Side::Cw);
    assert!(assaults(&seen, "C4020") > 0, "a lone battalion is let be");
}

#[test]
fn does_not_attack_at_hopeless_odds() {
    let (data, mut state) = position(
        Side::Cw,
        &[
            ("C3821", &["unit:cw:1-dur-lt"]),
            (
                "C4020",
                &[
                    "unit:de:ii-5-pz-bn",
                    "unit:de:15-krad-bn",
                    "unit:de:i-75-arty-bn",
                    "unit:de:3-aufkl-bn",
                    "unit:it:ii-20-infantry-bn",
                ],
            ),
        ],
        ["C4220", "C3722"],
    );
    let seen = phase_of(&data, &mut state, Side::Cw);
    assert_eq!(assaults(&seen, "C4020"), 0, "one battalion attacks five");
    assert_eq!(driven_off(&seen), 0, "it stood under their ZOC for nothing");
}

/// Odds too poor for the old rule of thumb, but leaving the ZOC
/// unanswered means being driven off three hexes (10.3x).
#[test]
fn answers_the_zoc_it_stands_in() {
    let (data, mut state) = position(
        Side::Cw,
        &[
            ("C3920", GUARDS),
            (
                "C4020",
                &[
                    "unit:de:ii-5-pz-bn",
                    "unit:de:15-krad-bn",
                    "unit:de:i-75-arty-bn",
                ],
            ),
        ],
        ["C4220", "C3820"],
    );
    // They have marched all they can: they fight or are driven off.
    for u in GUARDS {
        let p = state.pieces.get_mut(&pid(u)).unwrap();
        p.cp_spent = cna_data::cp::Cp::whole(30);
    }
    state.zoc.insert(hex("C4020"), true);
    let seen = phase_of(&data, &mut state, Side::Cw);
    assert_eq!(driven_off(&seen), 0, "a ZOC was left unanswered");
}

/// Rommel's Arrival: the motorisation points go where the supply units
/// are, or not one of them can leave with the army.
#[test]
fn the_axis_advances_from_its_base_with_supply() {
    let data = Data::load("rommels-arrival").unwrap();
    let mut state = GameState::with_modules(&data, 1, Modules::ALL).unwrap();
    let start = data.scenario.start.game_turn;
    let (mut supply, mut units) = (0, 0);
    play(
        &data,
        &mut state,
        &mut ais(),
        |s| s.clock.game_turn > start + 1,
        |side, order, _| {
            if let (Side::Axis, Order::Move { pieces, .. }) = (side, order) {
                if pieces.iter().any(|p| p.as_str().starts_with("supply:")) {
                    supply += 1;
                } else {
                    units += 1;
                }
            }
        },
    );
    assert!(supply > 0, "no supply unit left the base");
    assert!(units > 0, "no unit advanced");
}

/// The campaign: what lands at Tripoli goes on to the front, with stores.
#[test]
fn the_axis_comes_out_of_tripoli() {
    let data = Data::load("campaign-game").unwrap();
    let mut state = GameState::with_modules(&data, 1, Modules::ALL).unwrap();
    let mut out = 0;
    play(
        &data,
        &mut state,
        &mut ais(),
        |s| s.clock.game_turn > 6,
        |side, order, _| {
            if let (Side::Axis, Order::MoveOffMap { pieces, .. }) = (side, order) {
                out += pieces
                    .iter()
                    .filter(|p| p.as_str().starts_with("unit:"))
                    .count();
            }
        },
    );
    assert!(out > 0, "the army stays in Tripoli");
}
