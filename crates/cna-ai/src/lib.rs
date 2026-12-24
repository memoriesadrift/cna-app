//! A heuristic computer opponent. [`Ai::act`] gives the engine one order
//! for its side; a caller repeats it while the AI is the side to act.
//!
//! It plays fair: what it knows of the enemy comes from [`intel`] alone,
//! which reads only what stands visibly on the map (3.61, 3.62). It never
//! looks at dice to come: orders are checked for legality on a copy and
//! the copy's results are thrown away.
//!
//! Legality is the engine's business. A refused order changes nothing, so
//! the AI tries its preferences in turn and always ends on an answer that
//! does nothing.

mod air;
mod combat;
mod freight;
mod intel;
mod map;
mod movement;
mod prisoners;
mod replacements;
mod setup;
mod supply;
mod works;

use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_game::clock::{Clock, Phase, Segment};
use cna_game::data::Data;
use cna_game::event::{Event, Illegal};
use cna_game::order::Order;
use cna_game::piece::{PieceId, PieceKind};
use cna_game::state::{GameState, Pending};
use std::collections::BTreeSet;

pub use intel::Intel;

/// An order the engine accepted and what came of it. The events are
/// unfiltered: pass them through `events_for` before showing the opponent.
#[derive(Debug, Clone)]
pub struct Move {
    pub order: Order,
    pub events: Vec<Event>,
}

/// One side's opponent. Its memory only stops it repeating itself, so a
/// fresh one may take over a loaded game.
#[derive(Debug)]
pub struct Ai {
    pub side: Side,
    /// The movement segment `handled` belongs to.
    segment: Option<Clock>,
    /// Stacks (by hex) already given their chance to move in `segment`.
    handled: BTreeSet<HexId>,
    /// Convoys already given their drive in `segment`.
    driven: BTreeSet<PieceId>,
    distances: map::Distances,
    /// The same, to the longer horizon of a truck's journey.
    roads: map::Distances,
    /// The OpStage whose freight orders `done` records.
    stage: Option<(u8, u8)>,
    /// Freight work already tried this OpStage.
    done: BTreeSet<String>,
}

impl Ai {
    pub fn new(side: Side) -> Ai {
        Ai {
            side,
            segment: None,
            handled: BTreeSet::new(),
            driven: BTreeSet::new(),
            distances: map::Distances::default(),
            roads: map::Distances::up_to(map::ROAD_FAR),
            stage: None,
            done: BTreeSet::new(),
        }
    }

    /// Makes one order if this side is to act; `Ok(None)` otherwise. An
    /// `Err` means the engine refused even the do-nothing answer.
    pub fn act(&mut self, data: &Data, state: &mut GameState) -> Result<Option<Move>, Illegal> {
        if state.to_act() != Some(self.side) {
            return Ok(None);
        }
        let chosen = match state.pending.clone() {
            Some(Pending::SetUp { .. } | Pending::PlaceArrivals { .. }) => self.set_up(data, state),
            Some(Pending::DeclareZoc { hexes, .. }) => attempt(
                data,
                state,
                self.side,
                Order::DeclareZoc { exerting: hexes },
            ),
            Some(Pending::Reaction { .. }) => None,
            Some(Pending::Sealed { .. }) => self.sealed(data, state),
            Some(Pending::RetreatBeforeAssault { .. }) => self.retreat_before_assault(data, state),
            Some(Pending::ForcedRetreat { pieces, .. }) => {
                self.forced_retreat(data, state, &pieces)
            }
            Some(Pending::ConvoyPlan { .. }) => self.plan_convoys(data, state),
            Some(Pending::ShiftPrisoners { hex, .. }) => self.shift_prisoners(data, state, &hex),
            Some(Pending::Air { step, .. }) => self.air(data, state, step),
            None => self.phase(data, state),
        };
        match chosen {
            Some(m) => Ok(Some(m)),
            None => {
                let order = self.idle(state);
                let events = state.apply(data, self.side, order.clone())?;
                Ok(Some(Move { order, events }))
            }
        }
    }

    /// Something worth doing with nothing pending, if there is anything.
    fn phase(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        match state.clock.phase {
            Phase::InitiativeDeclaration => attempt(
                data,
                state,
                self.side,
                Order::DeclareInitiative {
                    player_a: self.side,
                },
            ),
            Phase::Organisation => self
                .handle_supplies(data, state)
                .or_else(|| self.organise_freight(data, state))
                .or_else(|| self.motorise(data, state))
                .or_else(|| self.replacements(data, state))
                .or_else(|| self.build_works(data, state)),
            Phase::MovementCombat => match state.clock.segment {
                Some(Segment::Movement) => self
                    .raid(data, state)
                    .or_else(|| self.movement(data, state)),
                Some(Segment::CloseAssault) => self.assault(data, state),
                _ => None,
            },
            Phase::TruckConvoy if state.modules.logistics_game => self
                .handle_supplies(data, state)
                .or_else(|| self.move_freight(data, state))
                .or_else(|| self.drive_convoys(data, state))
                .or_else(|| self.forward_replacements(data, state))
                .or_else(|| self.move_squadrons(data, state)),
            Phase::Rail if state.modules.logistics_game => self.rail_freight(data, state),
            Phase::Repair => self.squadron_repairs(data, state),
            Phase::TruckConvoy => self
                .convoy(data, state)
                .or_else(|| self.forward_replacements(data, state))
                .or_else(|| self.move_squadrons(data, state)),
            _ => None,
        }
    }

    /// Gives a supply unit still on foot its motorisation (32.31).
    fn motorise(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let waiting: Vec<_> = state
            .pieces
            .values()
            .filter(|p| {
                p.side == self.side
                    && p.kind == PieceKind::SupplyUnit
                    && p.hex().is_some()
                    && p.motorised == 0
            })
            .map(|p| p.id.clone())
            .collect();
        waiting
            .into_iter()
            .find_map(|piece| attempt(data, state, self.side, Order::AttachMotorisation { piece }))
    }

    /// The answer that does nothing, for the step the game is at.
    fn idle(&self, state: &GameState) -> Order {
        use cna_game::combat::SealedStep;
        match &state.pending {
            Some(Pending::Sealed { step, .. }) => match step {
                SealedStep::GunPositions => Order::GunPositions { forward: vec![] },
                SealedStep::Barrage => Order::Barrage { fires: vec![] },
                SealedStep::AssignForces => Order::AssignForces {
                    assignments: vec![],
                },
            },
            Some(Pending::DeclareZoc { .. }) => Order::DeclareZoc { exerting: vec![] },
            Some(_) => Order::Pass,
            None if state.clock.phase == Phase::InitiativeDeclaration => Order::DeclareInitiative {
                player_a: self.side,
            },
            None if state.clock.phase == Phase::MovementCombat
                && state.clock.segment == Some(Segment::Movement) =>
            {
                Order::EndSegment
            }
            None => Order::Pass,
        }
    }
}

/// Applies `order` if the engine takes it.
pub(crate) fn attempt(
    data: &Data,
    state: &mut GameState,
    side: Side,
    order: Order,
) -> Option<Move> {
    let events = state.apply(data, side, order.clone()).ok()?;
    Some(Move { order, events })
}
