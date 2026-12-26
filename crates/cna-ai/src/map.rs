//! Hex distances over land, worked out once per starting hex.

use cna_data::map::HexId;
use cna_game::data::Data;
use std::collections::{HashMap, VecDeque};

/// Farther than this counts as this far.
pub const FAR: u16 = 80;

/// The horizon for trucks, whose journeys run the length of the map.
pub const ROAD_FAR: u16 = 400;

#[derive(Debug)]
pub struct Distances {
    far: u16,
    seen: HashMap<HexId, HashMap<HexId, u16>>,
}

impl Default for Distances {
    fn default() -> Distances {
        Distances::up_to(FAR)
    }
}

impl Distances {
    pub fn up_to(far: u16) -> Distances {
        Distances {
            far,
            seen: HashMap::new(),
        }
    }

    /// Steps from `from` to `to` without crossing sea, up to the horizon.
    pub fn get(&mut self, data: &Data, from: &HexId, to: &HexId) -> u16 {
        let far = self.far;
        self.seen
            .entry(to.clone())
            .or_insert_with(|| flood(data, to, far))
            .get(from)
            .copied()
            .unwrap_or(far)
    }
}

fn flood(data: &Data, start: &HexId, far: u16) -> HashMap<HexId, u16> {
    flood_from(data, std::slice::from_ref(start), far)
}

/// Steps over land to the nearest of `starts` from every hex nearer than
/// `far`.
pub fn flood_from(data: &Data, starts: &[HexId], far: u16) -> HashMap<HexId, u16> {
    let mut seen: HashMap<HexId, u16> = starts.iter().map(|h| (h.clone(), 0)).collect();
    let mut queue: VecDeque<HexId> = starts.iter().cloned().collect();
    while let Some(at) = queue.pop_front() {
        let steps = seen[&at] + 1;
        if steps >= far {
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
