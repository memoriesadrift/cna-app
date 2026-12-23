//! Hex distances over land, worked out once per starting hex.

use cna_data::map::HexId;
use cna_game::data::Data;
use std::collections::{HashMap, VecDeque};

/// Farther than this counts as this far.
pub const FAR: u16 = 80;

#[derive(Debug, Default)]
pub struct Distances(HashMap<HexId, HashMap<HexId, u16>>);

impl Distances {
    /// Steps from `from` to `to` without crossing sea, up to [`FAR`].
    pub fn get(&mut self, data: &Data, from: &HexId, to: &HexId) -> u16 {
        self.0
            .entry(to.clone())
            .or_insert_with(|| flood(data, to))
            .get(from)
            .copied()
            .unwrap_or(FAR)
    }
}

fn flood(data: &Data, start: &HexId) -> HashMap<HexId, u16> {
    let mut seen = HashMap::from([(start.clone(), 0)]);
    let mut queue = VecDeque::from([start.clone()]);
    while let Some(at) = queue.pop_front() {
        let steps = seen[&at] + 1;
        if steps >= FAR {
            continue;
        }
        for next in data.map.neighbours(&at) {
            if seen.contains_key(&next)
                || data
                    .map
                    .hex(&next)
                    .is_none_or(|h| h.terrain.name() == "sea")
            {
                continue;
            }
            seen.insert(next.clone(), steps);
            queue.push_back(next);
        }
    }
    seen
}
