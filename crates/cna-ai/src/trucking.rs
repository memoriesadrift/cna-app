//! Foot units ride in their first-line trucks whenever these can take
//! them (8.92), and get out when there is no fuel to ride on (49.4).

use crate::{Ai, Move, attempt};
use cna_game::clock::Phase;
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::state::GameState;

impl Ai {
    /// Phase C, where getting in and out is free.
    pub(crate) fn ride(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if state.clock.phase != Phase::Organisation {
            return None;
        }
        for r in state.truck_riders(data, self.side) {
            // Aboard with no fuel: out. On foot and able to ride: in.
            let change = if r.riding {
                r.why_not.is_some()
            } else {
                r.why_not.is_none()
            };
            // A gun aboard has stacking points: not where it has no room.
            let change = change && (r.riding || !state.boarding_overfills(data, &r.piece));
            if !change || !self.once(state, format!("ride {}", r.piece)) {
                continue;
            }
            let order = Order::CarryInfantry {
                piece: r.piece,
                riding: !r.riding,
            };
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        None
    }
}
