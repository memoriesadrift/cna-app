//! What an assault is worth: the close assault table read as averages
//! over all its dice, for strengths known on our side and guessed on the
//! enemy's. Nothing here looks at the state of the game.

use cna_data::close_assault::Side as Half;
use cna_game::data::Data;
use cna_rules::close_assault::{column_for, outcome, shift};
use cna_rules::strength::assault_actual;

/// What driving the enemy back a hex is worth, as a share of his
/// strength: the 3 DP and the ground.
const DRIVEN_BACK: f32 = 0.08;
/// Barrage points that give a counter an even chance of being pinned
/// (12.6), and the most of a hex that fire is counted on to pin.
const PINNING: f32 = 8.0;
const PINNED_AT_MOST: f32 = 0.6;

/// One assault in the making. Strengths are raw points (15.2x).
#[derive(Debug, Clone, Copy, Default)]
pub struct Assault {
    pub offence: f32,
    /// The attackers' tank and infantry TOE points (15.4).
    pub tanks: f32,
    pub infantry: f32,
    /// Raw barrage points that will be fired at the hex first.
    pub barrage: f32,
    pub defence: f32,
    /// Enemy counters in the hex.
    pub counters: f32,
    /// Columns for terrain and morale, for the attacker when positive.
    pub shifts: i32,
}

/// What each column of the table comes to on average.
#[derive(Debug, Clone)]
pub struct Odds {
    /// Attacker's and defender's losses, and hexes the defender gives
    /// up, by column.
    columns: Vec<(f32, f32, f32)>,
}

impl Odds {
    pub fn new(data: &Data) -> Odds {
        let t = &data.close_assault;
        let columns = t
            .columns
            .iter()
            .map(|c| {
                let ours = outcome(t, Half::Attacker, &c.id);
                let theirs = outcome(t, Half::Defender, &c.id);
                (
                    ours.expected_pct as f32 / 100.0,
                    theirs.expected_pct as f32 / 100.0,
                    theirs.expected_retreat_hexes as f32,
                )
            })
            .collect();
        Odds { columns }
    }

    /// The defence left once the barrage has pinned what it may.
    fn unpinned(a: &Assault) -> f32 {
        let pinned = 0.5 * (a.barrage / 10.0) / (PINNING * a.counters.max(1.0));
        a.defence * (1.0 - pinned.min(PINNED_AT_MOST))
    }

    /// The column the assault is likely to be read on.
    pub fn column(data: &Data, a: &Assault) -> usize {
        let defence = Self::unpinned(a);
        let (ours, theirs) = assault_actual(a.offence as u32, defence.round() as u32);
        let unsupported = ((a.tanks - a.infantry).max(0.0) / 3.0).ceil().min(4.0) as i32;
        let basic = (ours as i32 - unsupported).max(0) - theirs as i32;
        let ratio = if defence > 0.0 && a.offence >= 2.0 * defence {
            2
        } else if a.offence > 0.0 && defence >= 2.0 * a.offence {
            -2
        } else {
            0
        };
        let t = &data.close_assault;
        let id = shift(t, column_for(t, basic), a.shifts + ratio);
        t.column_index(&id).unwrap_or(0)
    }

    /// What the attacker stands to gain by it, in raw points: the
    /// enemy's losses and `ground` for the hex, less his own losses.
    pub fn gain(&self, data: &Data, a: &Assault, ground: f32) -> f32 {
        let (ours, theirs, hexes) = self.columns[Self::column(data, a)];
        let worth = a.defence.max(4.0);
        worth * theirs + hexes.min(1.5) * (worth * DRIVEN_BACK + ground) - a.offence * ours
    }
}
