//! The Axis army comes out of the off-map boxes: what lands at Tripoli
//! drives to Nofilia (8.8x) and from there to the front.

use crate::freight::attempt_up_to;
use crate::{Ai, Move};
use cna_data::off_map::OffMapPlace;
use cna_data::scenario::Side;
use cna_game::data::Data;
use cna_game::event::Event;
use cna_game::logistics::{Source, Supply};
use cna_game::order::Order;
use cna_game::piece::{Location, PieceId, PieceKind};
use cna_game::state::GameState;
use std::collections::BTreeMap;

/// Stacking points that leave a box in one order: they arrive strung
/// along the road, five to the hex (8.8x).
const DRAFT_SP: u32 = 15;
/// Stores a TOE point sets out with when there are trucks to carry them,
/// and what it must have at the least: two Game-Turns' rations (51.11).
const STORES_TO_TAKE: u32 = 20;
const STORES_NEEDED: u32 = 8;
/// The share of a formation's TOE points that must have them.
const FED: f32 = 0.6;

impl Ai {
    /// Phase C, the Logistics Game: the units in a box fill their trucks
    /// from the dump there with what they will march and eat on.
    pub(crate) fn fit_out(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.side != Side::Axis {
            return None;
        }
        // Formation by formation, as long as the stores there last: the
        // rest stay, and need nothing yet.
        let mut left: BTreeMap<String, u32> = BTreeMap::new();
        for (dump, stock) in &state.logistics.dumps {
            let p = &state.pieces[dump];
            if p.side == self.side && matches!(p.location, Location::Box(_)) {
                *left.entry(format!("{:?}", p.location)).or_default() += stock.stores;
            }
        }
        let mut units: Vec<PieceId> = Vec::new();
        for head in state.pieces.values() {
            if head.side != self.side
                || !matches!(head.kind, PieceKind::Combat | PieceKind::Hq)
                || head.attached_to.is_some()
                || !matches!(head.location, Location::Box(_))
            {
                continue;
            }
            let party: Vec<PieceId> = formation(state, &head.id)
                .into_iter()
                .filter(|id| state.truck_points(id).total() > 0)
                .collect();
            let want: u32 = party
                .iter()
                .map(|id| {
                    let aboard = state.logistics.lots.get(id).map_or(0, |l| l.cargo.stores);
                    (state.pieces[id].toe * STORES_TO_TAKE).saturating_sub(aboard)
                })
                .sum();
            let larder = left.entry(format!("{:?}", head.location)).or_default();
            if want <= *larder {
                *larder -= want;
                units.extend(party);
            }
        }
        for unit in units {
            let at = state.pieces[&unit].location.clone();
            let toe = state.pieces[&unit].toe;
            let trucks = state.truck_points(&unit).total();
            let aboard = state.logistics.lots.get(&unit)?.cargo;
            let tanks = state.logistics.held.get(&unit).map_or(0, |h| h.fuel);
            let wants = [
                (
                    Supply::Water,
                    (trucks * 8 + toe * 4).saturating_sub(aboard.water),
                ),
                (
                    Supply::Fuel,
                    (trucks * 16).saturating_sub(tanks + aboard.fuel),
                ),
                (
                    Supply::Stores,
                    (toe * STORES_TO_TAKE).saturating_sub(aboard.stores),
                ),
            ];
            for (supply, want) in wants {
                if want == 0 || !self.once(state, format!("fit out {unit} {supply:?}")) {
                    continue;
                }
                let dump = state
                    .pieces
                    .values()
                    .filter(|p| p.side == self.side && p.location == at)
                    .filter_map(|p| Some((state.logistics.dumps.get(&p.id)?.get(supply), &p.id)))
                    .max()
                    .filter(|(held, _)| *held > 0)
                    .map(|(held, id)| (Source::Dump(id.clone()), held));
                // The boxes have water without end (52.1x).
                let (from, held) = match dump {
                    Some(d) => d,
                    None if supply == Supply::Water => (Source::Base, u32::MAX),
                    None => continue,
                };
                let most = if supply == Supply::Fuel {
                    want.min(held)
                } else {
                    state.cargo_room(data, &unit, supply, want).min(held)
                };
                let order = |points| Order::TransferSupply {
                    from: from.clone(),
                    to: unit.clone(),
                    supply,
                    points,
                };
                if let Some(m) = attempt_up_to(data, state, self.side, most, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Whether a formation has the stores to reach the front on.
    fn provisioned(&self, state: &GameState, unit: &PieceId) -> bool {
        if !state.modules.logistics_game {
            return true;
        }
        let (mut fed, mut all) = (0, 0);
        for id in formation(state, unit) {
            let toe = state.pieces[&id].toe;
            let stores = state.logistics.lots.get(&id).map_or(0, |l| l.cargo.stores);
            all += toe;
            if stores >= toe * STORES_NEEDED {
                fed += toe;
            }
        }
        fed as f32 >= all as f32 * FED
    }

    /// The combat units in the boxes, and those on the road from them, go
    /// on to the map, each at its own pace.
    pub(crate) fn leave_base(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if self.side != Side::Axis {
            return None;
        }
        // In the order of the boxes and of the pieces, so by formation.
        let mut waiting: BTreeMap<(String, i32), Vec<PieceId>> = BTreeMap::new();
        for p in state.pieces.values() {
            if p.side == self.side
                && matches!(
                    p.kind,
                    PieceKind::Combat | PieceKind::Hq | PieceKind::SupplyUnit
                )
                && p.attached_to.is_none()
                && matches!(p.location, Location::Box(_) | Location::Transit { .. })
            {
                let pace = self.pace(state, &p.id);
                let ready = matches!(p.location, Location::Transit { .. })
                    || self.provisioned(state, &p.id);
                if pace > 0 && ready {
                    let from = format!("{:?}", p.location);
                    waiting.entry((from, pace)).or_default().push(p.id.clone());
                }
            }
        }
        for units in waiting.into_values() {
            for draft in drafts(data, state, units) {
                if !self.once(state, format!("leave {}", draft[0])) {
                    continue;
                }
                for to in [OffMapPlace::Nofilia, OffMapPlace::Tripolitania] {
                    let order = Order::MoveOffMap {
                        pieces: draft.clone(),
                        to,
                    };
                    let mut trial = state.clone();
                    let Ok(events) = trial.apply(data, self.side, order.clone()) else {
                        continue;
                    };
                    // One that finds the road full waits its turn (9.14).
                    let full = events.iter().any(|e| {
                        matches!(e, Event::MovedOffMap { location: Location::Hex(h), .. }
                            if trial.over_ceiling_at(data, h).is_some())
                    });
                    if full {
                        break;
                    }
                    *state = trial;
                    return Some(Move { order, events });
                }
            }
        }
        None
    }

    /// The CPA of the slowest of a unit and what is attached to it; none
    /// for one that cannot move at all.
    fn pace(&self, state: &GameState, unit: &PieceId) -> i32 {
        formation(state, unit)
            .iter()
            .filter_map(|id| state.pieces[id].cpa.as_ref()?.value)
            .min()
            .unwrap_or(0)
    }
}

/// A unit and all attached to it that are where it is, on the map or not.
fn formation(state: &GameState, head: &PieceId) -> Vec<PieceId> {
    let at = &state.pieces[head].location;
    let mut all = vec![head.clone()];
    let mut next = 0;
    while next < all.len() {
        if let Some(unit) = all[next].unit() {
            let under = state
                .pieces
                .values()
                .filter(|q| q.attached_to.as_ref() == Some(&unit) && q.location == *at);
            all.extend(under.map(|q| q.id.clone()).collect::<Vec<_>>());
        }
        next += 1;
    }
    all
}

fn drafts(data: &Data, state: &GameState, units: Vec<PieceId>) -> Vec<Vec<PieceId>> {
    let mut out: Vec<Vec<PieceId>> = Vec::new();
    let mut filled = u32::MAX;
    for id in units {
        let sp = cna_rules::stacking::points(&data.stacking, state.pieces[&id].equivalent);
        if filled.saturating_add(sp) > DRAFT_SP {
            out.push(Vec::new());
            filled = 0;
        }
        filled += sp;
        if let Some(last) = out.last_mut() {
            last.push(id);
        }
    }
    out
}
