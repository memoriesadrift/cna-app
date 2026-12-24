//! The computer's answer when it takes prisoners (28.12, 28.14): a hex
//! over 40 points is brought down to it; otherwise they stay.

use cna_data::map::HexId;
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::state::GameState;

use crate::{Ai, Move, attempt};

impl Ai {
    pub(crate) fn shift_prisoners(
        &mut self,
        data: &Data,
        state: &mut GameState,
        from: &HexId,
    ) -> Option<Move> {
        let held = |state: &GameState, hex: &HexId| {
            state
                .prisoners
                .get(&self.side)
                .and_then(|m| m.get(hex))
                .copied()
                .unwrap_or(0)
        };
        let excess = held(state, from).checked_sub(40).filter(|n| *n > 0)?;
        state
            .shift_options(data, self.side)
            .into_iter()
            .find_map(|path| {
                let room = 40u32.saturating_sub(held(state, path.last()?));
                let points = excess.min(room);
                attempt(
                    data,
                    state,
                    self.side,
                    Order::ShiftPrisoners { path, points },
                )
            })
    }
}
