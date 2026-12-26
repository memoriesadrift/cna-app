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
mod air_rules;
mod airfields;
mod arrivals;
mod combat;
mod freight;
mod intel;
mod map;
mod movement;
mod odds;
mod prisoners;
mod replacements;
mod setup;
mod supply;
mod supply_units;
mod trucking;
mod works;

use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_game::clock::{Clock, Phase, Segment};
use cna_game::data::Data;
use cna_game::event::{Event, Illegal};
use cna_game::logistics::Supply;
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

/// Orders an opponent gives at one moment of the clock before it stops
/// looking for more to do. The busiest moments of the biggest scenarios
/// take some hundreds.
const PATIENCE: u32 = 5_000;

/// One side's opponent. Its memory only stops it repeating itself, so a
/// fresh one may take over a loaded game.
#[derive(Debug)]
pub struct Ai {
    pub side: Side,
    /// The movement segment the rest is about, by the clock and the cycle.
    segment: Option<(Clock, u8)>,
    /// Convoys already given their drive in `segment`.
    driven: BTreeSet<PieceId>,
    distances: map::Distances,
    /// The same, to the longer horizon of a truck's journey.
    roads: map::Distances,
    /// The OpStage whose freight orders `done` records.
    stage: Option<(u8, u8)>,
    /// Freight work already tried this OpStage.
    done: BTreeSet<String>,
    /// Orders after which, at one moment of the clock, it gives only the
    /// answer that does nothing to whatever can be answered so: however
    /// it errs, its turn ends.
    pub patience: u32,
    /// The clock `given` counts the orders of.
    now: Option<Clock>,
    given: u32,
    /// Hexes whose dump a convoy has put supplies into at `now`: they are
    /// not picked up again at once.
    unloaded: BTreeSet<(HexId, Supply)>,
    /// A convoy split off to size and the unit it is to join.
    fitting: Option<(PieceId, PieceId)>,
    /// The close assault table in averages, once read.
    table: Option<odds::Odds>,
    /// Counters that have had their turn in `segment`.
    settled: BTreeSet<PieceId>,
}

impl Ai {
    pub fn new(side: Side) -> Ai {
        Ai {
            side,
            segment: None,
            driven: BTreeSet::new(),
            distances: map::Distances::default(),
            roads: map::Distances::up_to(map::ROAD_FAR),
            stage: None,
            done: BTreeSet::new(),
            patience: PATIENCE,
            now: None,
            given: 0,
            unloaded: BTreeSet::new(),
            fitting: None,
            table: None,
            settled: BTreeSet::new(),
        }
    }

    /// Makes one order if this side is to act; `Ok(None)` otherwise. An
    /// `Err` means the engine refused even the do-nothing answer.
    pub fn act(&mut self, data: &Data, state: &mut GameState) -> Result<Option<Move>, Illegal> {
        if state.to_act() != Some(self.side) {
            return Ok(None);
        }
        if self.now != Some(state.clock) {
            self.now = Some(state.clock);
            self.given = 0;
            self.unloaded.clear();
        }
        self.given = self.given.saturating_add(1);
        // The orders are tried on copies, and the log, which no rule
        // reads and which grows with the game, need not be in them.
        let past = std::mem::take(&mut state.log);
        let aside = Aside { past, state };
        self.decide(data, aside.state).map(Some)
    }

    /// The order [`Ai::act`] makes, its side being the one to act.
    fn decide(&mut self, data: &Data, state: &mut GameState) -> Result<Move, Illegal> {
        // Nothing pending, or an air step, may always be let go.
        let spent =
            self.given > self.patience && matches!(state.pending, None | Some(Pending::Air { .. }));
        let chosen = match state.pending.clone() {
            _ if spent => None,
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
            Some(m) => Ok(m),
            None => {
                let order = self.idle(state);
                let events = state.apply(data, self.side, order.clone())?;
                Ok(Move { order, events })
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
                .first_line(data, state)
                .or_else(|| self.ride(data, state))
                .or_else(|| self.handle_supplies(data, state))
                .or_else(|| self.organise_freight(data, state))
                .or_else(|| self.motorise(data, state))
                .or_else(|| self.replacements(data, state))
                .or_else(|| self.build_works(data, state)),
            Phase::MovementCombat => match state.clock.segment {
                Some(Segment::Movement) => self
                    .raid(data, state)
                    .or_else(|| self.movement(data, state))
                    .or_else(|| self.leave_base(data, state)),
                Some(Segment::CloseAssault) => self.assault(data, state),
                _ => None,
            },
            Phase::TruckConvoy if state.modules.logistics_game => self
                .handle_supplies(data, state)
                .or_else(|| self.march_crews(data, state))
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

/// A game's log, set aside while an order is found, and put back with
/// whatever was added to it: by a panic too, so that the state can still
/// be saved whole.
struct Aside<'a> {
    past: Vec<cna_game::order::LoggedOrder>,
    state: &'a mut GameState,
}

impl Drop for Aside<'_> {
    fn drop(&mut self) {
        self.past.append(&mut self.state.log);
        self.state.log = std::mem::take(&mut self.past);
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
