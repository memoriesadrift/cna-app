//! What the page loads: the engine's `Game` bindings, re-exported, and an
//! [`Opponent`] that plays the seat the player does not hold. Both live in
//! one module so they share the game state and the embedded data.

use anyhow::{Result, anyhow};
use cna_ai::Ai;
use cna_web::api;
use serde_json::Value;
use wasm_bindgen::prelude::*;

pub use cna_web::Game;

/// The computer's side of one game.
#[wasm_bindgen]
pub struct Opponent(Ai);

#[wasm_bindgen]
impl Opponent {
    /// The opponent of a player seated as `human` (`axis` / `cw`).
    #[wasm_bindgen(constructor)]
    pub fn new(human: &str) -> Result<Opponent, JsError> {
        match human {
            "axis" => Ok(Opponent(Ai::new(serde_json::from_str("\"cw\"")?))),
            "cw" => Ok(Opponent(Ai::new(serde_json::from_str("\"axis\"")?))),
            _ => Err(JsError::new(&format!("side {human:?}"))),
        }
    }

    /// One order, if it is the opponent's turn in `game` (see
    /// `api::Game::play_other`): `{"ok": [Event]}` JSON, or `null`.
    pub fn step(&mut self, game: &mut Game) -> Result<String, JsError> {
        let v = step(&mut self.0, game.api_mut()).map_err(|e| JsError::new(&format!("{e:#}")))?;
        Ok(serde_json::to_string(&v)?)
    }
}

/// [`Opponent::step`] over the plain API, for native tests.
fn step(ai: &mut Ai, game: &mut api::Game) -> Result<Value> {
    game.play_other(|data, state, side| {
        debug_assert_eq!(side, ai.side);
        ai.act(data, state)
            .map(|m| m.map(|m| m.events))
            .map_err(|e| anyhow!("the computer has no legal order ({}: {})", e.case, e.reason))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opponent_sets_up_and_hands_over_to_the_player() {
        let mut game = api::Game::new("grazianis-offensive", 7).unwrap();
        game.seat("cw", 99).unwrap();
        let mut ai = Ai::new(serde_json::from_str("\"axis\"").unwrap());
        let mut orders = 0;
        while !step(&mut ai, &mut game).unwrap().is_null() {
            orders += 1;
            assert!(orders < 500, "the opponent never hands over");
        }
        assert!(orders > 0);
        assert_eq!(game.view().unwrap()["to_act"], "cw");
    }
}
