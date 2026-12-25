//! Moving: each stack is offered once a segment the best hex the engine
//! says it can reach, and stays where it is unless that hex is better.

use crate::intel::Intel;
use crate::supply::{SET_OUT_STORES, base_hexes, trucks_to_spare};
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_data::schedule::Kind;
use cna_data::time::GameTime;
use cna_game::data::Data;
use cna_game::event::Event;
use cna_game::order::Order;
use cna_game::piece::{PieceId, PieceKind};
use cna_game::reach::{Purpose, Reach};
use cna_game::state::GameState;
use std::collections::{BTreeMap, BTreeSet};

/// Candidate hexes tried against the engine before a stack is left alone.
const TRIES: usize = 6;
/// How near an enemy counter keeps a garrison in a victory hex.
const NEAR: u16 = 8;
/// What a move must gain to be worth its fuel and wear.
const WORTH: f32 = 0.25;
/// What each hex nearer the closest thing still to be had is worth to a
/// stack with nothing near enough to draw it.
/// Hexes nearer a march must get a column to be worth ordering.
const MARCH_GAIN: f32 = 2.0;
/// The same for the Axis, which has fewer stores to spare on the road.
const AXIS_MARCH_GAIN: f32 = 5.0;
/// The weight a goal must have to be marched on from afar.
const MARCH_TO: f32 = 5.0;
/// The most counters of a stack that set out together on a march.
const COLUMN: usize = 6;
/// A stack with an enemy counter nearer than this is not marched about:
/// it has a front to keep.
const IDLE: u16 = 2 * NEAR;
/// Hexes from its supplies an army does not march beyond.
const LEASH: u16 = 10;

/// A side's pieces standing together that move as one.
struct Body {
    hex: HexId,
    pieces: Vec<PieceId>,
    /// Their TOE points, attached units included.
    strength: f32,
}

/// Game-Turns ahead of its withdrawal that a unit starts for the base.
const HOMEWARD_AHEAD: u8 = 8;

/// The Commonwealth pieces its schedule takes away soon, with all that
/// are attached to them (20.83).
pub(crate) fn due_to_withdraw(data: &Data, state: &GameState, side: Side) -> BTreeSet<PieceId> {
    let mut due = BTreeSet::new();
    if side != Side::Cw || !state.modules.withdrawals {
        return due;
    }
    let now = GameTime::new(state.clock.game_turn, state.clock.stage);
    let rows = data.schedule.rows().filter(|r| {
        r.side == side
            && r.kind == Kind::Withdraws
            && r.at >= now
            && r.at.game_turn <= now.game_turn + HOMEWARD_AHEAD
    });
    for row in rows {
        for unit in row.units.iter().filter(|u| !row.less.contains(u)) {
            let head = PieceId::from(unit);
            if state.pieces.contains_key(&head) {
                due.extend(party(state, &head));
            }
        }
    }
    due
}

/// The unit and all that are attached to it, which go where it goes.
fn party(state: &GameState, head: &PieceId) -> Vec<PieceId> {
    let mut all = vec![head.clone()];
    let mut next = 0;
    while next < all.len() {
        if let Some(unit) = all[next].unit() {
            let under = state
                .pieces
                .values()
                .filter(|q| q.attached_to.as_ref() == Some(&unit) && q.hex().is_some());
            all.extend(under.map(|q| q.id.clone()).collect::<Vec<_>>());
        }
        next += 1;
    }
    all
}

impl Ai {
    pub(crate) fn movement(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.segment.as_ref() != Some(&state.clock) {
            self.segment = Some(state.clock);
            self.handled.clear();
        }
        let intel = Intel::gather(data, state, self.side);
        loop {
            let body = self
                .bodies(state)
                .into_iter()
                .find(|b| !self.handled.contains(&b.hex))?;
            self.handled.insert(body.hex.clone());
            let mut body = body;
            let due = due_to_withdraw(data, state, self.side);
            if let Some(m) = self.homeward(data, state, &body, &due) {
                return Some(m);
            }
            // Those going home go nowhere else.
            body.pieces.retain(|id| !due.contains(id));
            if body.pieces.is_empty() {
                continue;
            }
            if let Some(m) = self.move_body(data, state, &intel, &body) {
                return Some(m);
            }
            if let Some(m) = self.march(data, state, &intel, &body) {
                return Some(m);
            }
        }
    }

    fn bodies(&self, state: &GameState) -> Vec<Body> {
        let mut by_hex: BTreeMap<HexId, Body> = BTreeMap::new();
        for p in state.pieces.values() {
            if p.side != self.side || !matches!(p.kind, PieceKind::Combat | PieceKind::Hq) {
                continue;
            }
            let Some(hex) = p.hex() else { continue };
            let body = by_hex.entry(hex.clone()).or_insert_with(|| Body {
                hex: hex.clone(),
                pieces: vec![],
                strength: 0.0,
            });
            if p.kind == PieceKind::Combat {
                body.strength += p.toe as f32;
            }
            // An attached unit goes where its parent counter goes.
            if p.attached_to.is_none() {
                body.pieces.push(p.id.clone());
            }
        }
        by_hex
            .into_values()
            .filter(|b| !b.pieces.is_empty())
            .collect()
    }

    fn move_body(
        &mut self,
        data: &Data,
        state: &mut GameState,
        intel: &Intel,
        body: &Body,
    ) -> Option<Move> {
        let mut movers = body.pieces.clone();
        // A victory hex keeps its weakest counter while the enemy could
        // come for it.
        if intel.hold.contains(&body.hex)
            && intel
                .enemy
                .keys()
                .any(|e| self.distances.get(data, &body.hex, e) <= NEAR)
            && let Some(guard) = movers
                .iter()
                .enumerate()
                .min_by_key(|(_, id)| state.pieces.get(*id).map_or(0, |p| p.toe))
                .map(|(i, _)| i)
        {
            movers.remove(guard);
        }
        if movers.is_empty() {
            return None;
        }
        // The whole stack; failing that, each counter on its own, as when
        // one of them may not move at all.
        let mut whole = Some(state.reachable(data, self.side, &movers, Purpose::Move));
        let mut groups = vec![movers.clone()];
        if whole.as_ref().is_some_and(Result::is_err) && movers.len() > 1 {
            groups = movers.iter().map(|p| vec![p.clone()]).collect();
            whole = None;
        }
        for pieces in groups {
            // The stack's own answer is good until an order is taken.
            let found = whole
                .take()
                .unwrap_or_else(|| state.reachable(data, self.side, &pieces, Purpose::Move));
            let Ok(reaches) = found else {
                continue;
            };
            let here = self.value(data, state, intel, body, &body.hex);
            let mut scored: Vec<(f32, Reach)> = reaches
                .into_iter()
                // Spending past the allowance disorganises (6.21).
                .filter(|r| r.dp == 0)
                .map(|r| (self.value(data, state, intel, body, &r.hex), r))
                .filter(|(v, _)| *v > here + WORTH)
                .collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cp.cmp(&b.1.cp)));
            if let Some(m) = self.first_move(data, state, &pieces, scored) {
                return Some(m);
            }
        }
        None
    }

    /// Makes the best of `scored` that the engine takes.
    fn first_move(
        &mut self,
        data: &Data,
        state: &mut GameState,
        pieces: &[PieceId],
        scored: Vec<(f32, Reach)>,
    ) -> Option<Move> {
        for (_, reach) in scored.into_iter().take(TRIES) {
            let order = Order::Move {
                pieces: pieces.to_vec(),
                path: reach.path,
                assault: false,
                fuel_from: None,
            };
            // A stack over its hex's ceiling would hold up the end
            // of the segment (9.14).
            let mut trial = state.clone();
            let Ok(events) = trial.apply(data, self.side, order.clone()) else {
                continue;
            };
            // Where the move stopped, from its events: the counter
            // ordered may itself be gone (broken down on the way)
            // while those attached to it arrived.
            let end = events.iter().rev().find_map(|e| match e {
                Event::Moved { to, .. } => Some(to.clone()),
                _ => None,
            });
            if end.is_some_and(|h| trial.over_ceiling_at(data, &h).is_some()) {
                continue;
            }
            // The trial is what applying it would give: keep it.
            *state = trial;
            // It has had its turn, wherever it ended up.
            if let Some(hex) = state.pieces.get(&pieces[0]).and_then(|p| p.hex()) {
                self.handled.insert(hex.clone());
            }
            return Some(Move { order, events });
        }
        None
    }

    fn enemy_near(&mut self, data: &Data, intel: &Intel, hex: &HexId) -> bool {
        intel
            .enemy
            .keys()
            .any(|e| self.distances.get(data, hex, e) <= NEAR)
    }

    /// A stack with nothing near enough to draw it sets out for the
    /// nearest thing still to be had: a column at a time, a guard left on
    /// an objective already taken, never farther from its supplies than
    /// the leash, and no closer to the enemy than his neighbourhood.
    fn march(
        &mut self,
        data: &Data,
        state: &mut GameState,
        intel: &Intel,
        body: &Body,
    ) -> Option<Move> {
        let hungry = body
            .pieces
            .iter()
            .any(|p| state.logistics.rations.unfed.contains_key(p));
        let front = intel
            .enemy
            .keys()
            .any(|e| self.distances.get(data, &body.hex, e) <= IDLE);
        if !state.modules.logistics_game || hungry || front {
            return None;
        }
        let mut goals = Vec::new();
        for (goal, weight) in &intel.goals {
            let spare = !intel.taken.contains(goal) || self.enemy_near(data, intel, goal);
            if *weight >= MARCH_TO && spare {
                goals.push(goal.clone());
            }
        }
        let to_go = |ai: &mut Ai, hex: &HexId| {
            goals
                .iter()
                .map(|g| ai.roads.get(data, hex, g))
                .min()
                .unwrap_or(0)
                .saturating_sub(NEAR)
        };
        let now = to_go(self, &body.hex);
        if now == 0 {
            return None;
        }
        let mut movers = body.pieces.clone();
        // Away from its dump a unit eats off its own trucks or not at all.
        // The Commonwealth, walking from Cairo, takes a unit only when all
        // that go with it have stores; the Axis asks it of the unit alone.
        let walking = trucks_to_spare(state, self.side);
        // From the base a unit sets out only with enough for the walk.
        let turns = if walking && base_hexes(data).contains(&body.hex) {
            SET_OUT_STORES
        } else {
            4
        };
        movers.retain(|id| {
            let with = if walking {
                party(state, id)
            } else {
                vec![id.clone()]
            };
            with.iter().all(|p| {
                let toe = state.pieces.get(p).map_or(0, |p| p.toe);
                // Attached counters without TOE eat nothing to speak of.
                (walking && toe == 0)
                    || state
                        .logistics
                        .lots
                        .get(p)
                        .is_some_and(|l| l.cargo.stores >= toe.max(1) * turns)
            })
        });
        if intel.taken.contains(&body.hex)
            && let Some(guard) = movers
                .iter()
                .enumerate()
                .min_by_key(|(_, id)| state.pieces.get(*id).map_or(0, |p| p.toe))
                .map(|(i, _)| i)
        {
            movers.remove(guard);
        }
        let leash = self.supply_reach(data, state, &body.hex).max(LEASH);
        // A column goes at its slowest's pace, so units of one pace march
        // together: the CPA of the slowest that goes with each.
        let mut paced: Vec<(i32, PieceId)> = movers
            .into_iter()
            .map(|id| {
                let pace = party(state, &id)
                    .iter()
                    .filter_map(|p| {
                        // In its trucks a unit goes at their pace (8.92).
                        if state.carries_men(p) {
                            Some(20)
                        } else {
                            state.pieces.get(p)?.cpa.as_ref()?.value
                        }
                    })
                    .min()
                    .filter(|_| walking);
                (pace.unwrap_or(0), id)
            })
            .collect();
        if walking {
            paced.sort_by(|a, b| b.cmp(a));
        }
        let columns: Vec<Vec<PieceId>> = paced
            .chunk_by(|a, b| a.0 == b.0)
            .flat_map(|same| same.chunks(COLUMN))
            .map(|c| c.iter().map(|(_, id)| id.clone()).collect())
            .collect();
        for column in &columns {
            let Ok(reaches) = state.reachable(data, self.side, column, Purpose::Move) else {
                continue;
            };
            let mut scored = Vec::new();
            for r in reaches {
                if r.dp != 0 || self.supply_reach(data, state, &r.hex) > leash {
                    continue;
                }
                let gain = f32::from(now) - f32::from(to_go(self, &r.hex));
                if gain >= if walking { MARCH_GAIN } else { AXIS_MARCH_GAIN } {
                    scored.push((gain, r));
                }
            }
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cp.cmp(&b.1.cp)));
            if let Some(m) = self.first_move(data, state, column, scored) {
                // What the column left behind may set out after it.
                self.handled.remove(&body.hex);
                return Some(m);
            }
        }
        None
    }

    /// Units about to be withdrawn walk to the base, where they must be
    /// when their turn comes or be lost (20.83).
    fn homeward(
        &mut self,
        data: &Data,
        state: &mut GameState,
        body: &Body,
        due: &BTreeSet<PieceId>,
    ) -> Option<Move> {
        let base = base_hexes(data);
        if base.contains(&body.hex) {
            return None;
        }
        let to_go = |ai: &mut Ai, hex: &HexId| {
            base.iter()
                .map(|b| ai.roads.get(data, hex, b))
                .min()
                .unwrap_or(0)
        };
        let now = to_go(self, &body.hex);
        for piece in body.pieces.iter().filter(|p| due.contains(*p)) {
            let column = std::slice::from_ref(piece);
            let Ok(reaches) = state.reachable(data, self.side, column, Purpose::Move) else {
                continue;
            };
            let mut scored = Vec::new();
            for r in reaches.into_iter().filter(|r| r.dp == 0) {
                let gain = f32::from(now) - f32::from(to_go(self, &r.hex));
                if gain >= 1.0 {
                    scored.push((gain, r));
                }
            }
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cp.cmp(&b.1.cp)));
            if let Some(m) = self.first_move(data, state, column, scored) {
                // The rest of the stack still has its turn.
                self.handled.remove(&body.hex);
                return Some(m);
            }
        }
        None
    }

    /// How good `hex` is for `body`: nearness to what is worth having,
    /// less the danger of ending outmatched beside the enemy.
    fn value(
        &mut self,
        data: &Data,
        state: &GameState,
        intel: &Intel,
        body: &Body,
        hex: &HexId,
    ) -> f32 {
        let mut pull: f32 = 0.0;
        for (goal, weight) in &intel.goals {
            let d = f32::from(self.distances.get(data, hex, goal));
            pull = pull.max(weight / (1.0 + d / 6.0));
        }
        let threat = intel.threat(data, hex);
        if threat > 0.0 {
            let odds = body.strength / threat;
            pull += if odds >= 1.5 {
                3.0
            } else if odds >= 0.8 {
                0.0
            } else {
                -6.0 * (1.0 - odds)
            };
        }
        let hungry = body
            .pieces
            .iter()
            .any(|p| state.logistics.rations.unfed.contains_key(p));
        pull + self.supply_pull_at(data, state, hungry, hex)
    }

    /// Phase H: a supply unit follows the nearest fighting stack, keeping
    /// clear of the enemy.
    pub(crate) fn convoy(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.segment.as_ref() != Some(&state.clock) {
            self.segment = Some(state.clock);
            self.handled.clear();
        }
        let intel = Intel::gather(data, state, self.side);
        let front: Vec<HexId> = self.bodies(state).into_iter().map(|b| b.hex).collect();
        let supply: Vec<(PieceId, HexId)> = state
            .pieces
            .values()
            .filter(|p| p.side == self.side && p.kind == PieceKind::SupplyUnit)
            .filter_map(|p| Some((p.id.clone(), p.hex()?.clone())))
            .collect();
        for (piece, at) in supply {
            // `handled` holds one entry a hex: several supply units in a
            // hex move as the first does, which keeps them together.
            if !self.handled.insert(at.clone()) {
                continue;
            }
            let pieces = vec![piece];
            let Ok(reaches) = state.reachable(data, self.side, &pieces, Purpose::Move) else {
                continue;
            };
            let mut nearest = |h: &HexId| {
                front
                    .iter()
                    .map(|f| self.distances.get(data, h, f))
                    .min()
                    .unwrap_or(0)
            };
            let now = nearest(&at);
            let best = reaches
                .into_iter()
                .filter(|r| intel.threat(data, &r.hex) == 0.0)
                .map(|r| (nearest(&r.hex), r))
                .filter(|(d, _)| *d < now)
                .min_by_key(|(d, r)| (*d, r.cp));
            if let Some((_, r)) = best {
                let order = Order::Move {
                    pieces,
                    path: r.path,
                    assault: false,
                    fuel_from: None,
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Pulls back a stack badly outmatched where it stands (13.2x).
    pub(crate) fn retreat_before_assault(
        &mut self,
        data: &Data,
        state: &mut GameState,
    ) -> Option<Move> {
        let intel = Intel::gather(data, state, self.side);
        for body in self.bodies(state) {
            let threat = intel.threat(data, &body.hex);
            // Objectives are held, whatever the odds.
            if threat < body.strength * 3.0 || intel.goals.get(&body.hex).is_some_and(|w| *w >= 7.0)
            {
                continue;
            }
            let Ok(reaches) =
                state.reachable(data, self.side, &body.pieces, Purpose::RetreatBeforeAssault)
            else {
                continue;
            };
            let best = reaches
                .into_iter()
                .filter(|r| r.dp == 0 && intel.threat(data, &r.hex) < threat)
                .min_by(|a, b| {
                    intel
                        .threat(data, &a.hex)
                        .total_cmp(&intel.threat(data, &b.hex))
                        .then_with(|| a.cp.cmp(&b.cp))
                });
            if let Some(r) = best {
                let order = Order::RetreatBeforeAssault {
                    pieces: body.pieces.clone(),
                    path: r.path,
                    fuel_from: None,
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// A retreat the engine orders (15.82): as far as asked, then away
    /// from the enemy.
    pub(crate) fn forced_retreat(
        &mut self,
        data: &Data,
        state: &mut GameState,
        pieces: &[PieceId],
    ) -> Option<Move> {
        let standing: Vec<PieceId> = pieces
            .iter()
            .filter(|id| state.pieces.get(*id).is_some_and(|p| p.hex().is_some()))
            .cloned()
            .collect();
        let intel = Intel::gather(data, state, self.side);
        let mut reaches = state
            .reachable(data, self.side, &standing, Purpose::ForcedRetreat)
            .ok()?;
        reaches.sort_by(|a, b| {
            a.short.cmp(&b.short).then_with(|| {
                intel
                    .threat(data, &a.hex)
                    .total_cmp(&intel.threat(data, &b.hex))
                    // No further than need be.
                    .then_with(|| a.cp.cmp(&b.cp))
            })
        });
        reaches.into_iter().find_map(|r| {
            attempt(
                data,
                state,
                self.side,
                Order::Retreat {
                    path: r.path,
                    fuel_from: None,
                },
            )
        })
    }
}
