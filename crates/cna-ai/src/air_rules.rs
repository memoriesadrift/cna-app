//! What the computer does with the later air rules: the Commonwealth
//! bombs the port of Tripoli with bombers it has no other use for. It
//! declines the rest (air supply, night scrambles, Malta's guns).

use crate::Ai;
use cna_data::scenario::Side;
use cna_game::air::{AirOrder, BombTarget, Mission, Sortie};
use cna_game::data::Data;
use cna_game::state::GameState;

impl Ai {
    /// Adds a raid on Tripoli by each squadron in reach that `out` does
    /// not use. The engine refuses what cannot go.
    pub(crate) fn tripoli_raid(&self, data: &Data, state: &GameState, out: &mut Vec<Sortie>) {
        if self.side != Side::Cw {
            return;
        }
        let Some(air) = &state.air else {
            return;
        };
        let target = Mission::Bomb {
            target: BombTarget::BoxPort {
                facility: "tripoli".into(),
            },
        };
        let mut seen = std::collections::BTreeSet::new();
        for a in air.aircraft.values() {
            let t = &data.air.types[&a.type_id];
            // Only types that could reach at all are worth asking about.
            if !t.can.bomb
                || t.range < 60
                || air.squadrons[&a.squadron].side != self.side
                || !seen.insert((a.squadron.clone(), a.facility.clone()))
                || out.iter().any(|s| s.squadron == a.squadron)
            {
                continue;
            }
            let order = |sorties: &[Sortie]| AirOrder::Fly {
                sorties: sorties.to_vec(),
            };
            self.add_most(
                data,
                state,
                out,
                (&a.squadron, &a.facility),
                9,
                target.clone(),
                &order,
            );
        }
    }
}
