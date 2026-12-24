//! The computer's building (24.5-24.8): it takes what is cheap to decide,
//! a damaged field, the next hex of railway or an unfinished road, and
//! never tears anything up.

use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::state::GameState;
use cna_game::works::Work;

use crate::{Ai, Move, attempt};

impl Ai {
    /// The first raid on offer (27.91).
    pub(crate) fn raid(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let (piece, hex, target) = state.raid_options(data, self.side).into_iter().next()?;
        attempt(data, state, self.side, Order::Raid { piece, hex, target })
    }

    pub(crate) fn build_works(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let mut offers = state.building_options(data, self.side);
        let rank = |w: Work| match w {
            Work::AirLevel => Some(0),
            Work::Railway => Some(1),
            Work::Road => Some(2),
            _ => None,
        };
        offers.retain(|o| rank(o.work).is_some());
        offers.sort_by_key(|o| rank(o.work));
        offers.into_iter().find_map(|o| {
            attempt(
                data,
                state,
                self.side,
                Order::StartWork {
                    work: o.work,
                    hex: o.hex,
                    builders: o.builders,
                },
            )
        })
    }
}
