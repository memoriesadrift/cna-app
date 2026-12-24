//! Replacement points (20.4x, 20.6, 20.7), played simply: absorb what
//! waits beside a unit short of strength, plan what such units could
//! use, and walk waiting points toward the nearest of them.

use crate::{Ai, Move, attempt};
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::state::GameState;

impl Ai {
    /// Phase C: absorb, then plan.
    pub(crate) fn replacements(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if !state.modules.production {
            return None;
        }
        let waiting: Vec<_> = state
            .repaired
            .get(&self.side)
            .into_iter()
            .flatten()
            .flat_map(|(hex, held)| held.iter().map(|(n, p)| (hex.clone(), n.clone(), *p)))
            .collect();
        for (hex, name, points) in waiting {
            for (piece, at, room) in state.replacement_wants(data, self.side, &name) {
                if at != hex {
                    continue;
                }
                let order = Order::Absorb {
                    piece,
                    weapon: name.clone(),
                    points: points.min(room),
                };
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        for option in state.production_options(data, self.side) {
            let wanted: u32 = state
                .replacement_wants(data, self.side, &option.name)
                .iter()
                .map(|(_, _, n)| n)
                .sum();
            let short = wanted.saturating_sub(state.replacements_coming(data, self.side, &option.name));
            let points = short.min(option.room);
            if points == 0 {
                continue;
            }
            let port = match self.side {
                cna_data::scenario::Side::Axis => "benghazi",
                cna_data::scenario::Side::Cw => "cairo",
            };
            let order = Order::PlanReplacements {
                nation: option.nation,
                item: option.item,
                points,
                stage: 1,
                port: port.into(),
            };
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        None
    }

    /// Truck convoy phase: walk waiting points toward a unit they rebuild.
    pub(crate) fn forward_replacements(
        &mut self,
        data: &Data,
        state: &mut GameState,
    ) -> Option<Move> {
        for option in state.replacement_moves(data, self.side) {
            let wants = state.replacement_wants(data, self.side, &option.name);
            let sources: Vec<_> = wants.iter().map(|(_, at, _)| at.clone()).collect();
            let field = data.map.distance_field(&sources, 200);
            let near = |hex: &cna_data::map::HexId| field.get(hex).copied();
            let Some(here) = near(&option.from) else {
                continue;
            };
            let Some(path) = option
                .to
                .iter()
                .filter_map(|p| Some((near(p.last()?)?, p)))
                .filter(|(d, _)| *d < here)
                .min_by_key(|(d, _)| *d)
                .map(|(_, p)| p.clone())
            else {
                continue;
            };
            let order = Order::MoveReplacements {
                from: option.from,
                path,
                name: option.name,
                points: option.points,
            };
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        None
    }
}

impl Ai {
    /// Truck convoy phase: a repair squadron goes to the most broken-down
    /// and destroyed tanks it can reach (22.6, 22.7). It tows nothing.
    pub(crate) fn move_squadrons(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        for (squadron, paths) in state.squadron_moves(data, self.side) {
            let worth = |hex: &cna_data::map::HexId| -> u32 {
                [&state.broken_down, &state.destroyed_tanks]
                    .iter()
                    .flat_map(|m| m.get(hex))
                    .flatten()
                    .filter(|w| w.side == self.side)
                    .map(|w| w.points)
                    .sum()
            };
            let here = state
                .squadrons
                .iter()
                .find(|s| s.id == squadron)
                .and_then(|s| s.hex())
                .map_or(0, &worth);
            let Some(path) = paths
                .into_iter()
                .filter_map(|p| Some((worth(p.last()?), p)))
                .filter(|(w, _)| *w > here)
                .max_by_key(|(w, _)| *w)
                .map(|(_, p)| p)
            else {
                continue;
            };
            let order = Order::MoveSquadron {
                squadron,
                path,
                tow: Vec::new(),
            };
            if let Some(m) = attempt(data, state, self.side, order) {
                return Some(m);
            }
        }
        None
    }

    /// Repair phase: the squadrons try their destroyed tanks (22.62).
    pub(crate) fn squadron_repairs(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let (squadron, weapon, _) = state
            .squadron_repairs(data, self.side)
            .into_iter()
            .next()?;
        let order = Order::SquadronRepair { squadron, weapon };
        attempt(data, state, self.side, order)
    }
}
