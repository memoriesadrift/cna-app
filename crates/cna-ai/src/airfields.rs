//! Keeping aircraft where they can be kept, with both games on. At
//! set-up the squadrons, and with them their ground crews, are gathered
//! onto the fields nearest the dumps; a squadron left on a field with
//! nothing flies to a better one and its crew drives after it; what each
//! field will want is reckoned some Game-Turns ahead; and no plane is
//! fuelled or refitted out of what its crews must eat.
//!
//! It reads its own side's aircraft, crews and supplies, the map, and
//! where the enemy's counters stand.

use crate::intel::Intel;
use crate::supply::standing;
use crate::{Ai, Move, attempt};
use cna_data::map::HexId;
use cna_game::air::{AirOrder, Condition, Mission, Site, Sortie};
use cna_game::data::Data;
use cna_game::logistics::{Stock, Supply};
use cna_game::order::Order;
use cna_game::piece::PieceKind;
use cna_game::state::GameState;
use std::collections::{BTreeMap, BTreeSet};

/// Game-Turns of its crews' needs a field is stocked for.
const AHEAD: u32 = 4;
/// Game-Turns of its crews' needs below which a field is in want now.
const URGENT: u32 = 2;
/// OpStages' fuel a field keeps back from its planes: a Game-Turn's.
const STAGES: u32 = 3;
/// A move must better a field by this much, in hexes of road.
const BETTER: u16 = 3;
/// Within this many hexes of an enemy counter a field is no home.
const DANGER: u16 = 4;
/// What hauling water to a field is reckoned worth, in hexes of road.
const DRY: u16 = 6;
/// What a field holding one squadron only costs in trips, likewise.
const SMALL: u16 = 3;
/// Hexes tried on the way before a crew stays where it is.
const TRIES: usize = 6;
/// A dump worth basing on.
const STOCKED: u32 = 20;

/// One of the side's own facilities on the map.
pub(crate) struct Field {
    pub id: String,
    pub hex: HexId,
    level: u32,
    pub crews: u32,
    squadrons: BTreeSet<String>,
    /// Never short (57.0).
    unlimited: bool,
    water_free: bool,
    /// Hexes of road to the nearest stocked dump.
    depot: u16,
    /// Hexes to the nearest enemy counter.
    front: u16,
}

impl Field {
    /// How ill the field serves as a home: the less the better.
    fn cost(&self) -> u16 {
        let near = if self.front < DANGER { 100 } else { 0 };
        if self.unlimited {
            return near;
        }
        let water = if self.water_free { 0 } else { DRY };
        let small = if self.level < 2 { SMALL } else { 0 };
        near + self.depot + water + small
    }

    /// Whether a squadron at `from` with `range` hexes may make its home
    /// here: no further from the fight than it is, or still in reach of
    /// it, and not thrown in the enemy's way.
    fn suits(&self, from: &Field, range: u16) -> bool {
        self.front <= from.front.max(range) && self.front >= from.front.min(DANGER)
    }
}

/// What a field would have brought to it.
pub(crate) struct Need {
    pub want: Stock,
    /// What it is to have altogether.
    pub keep: Stock,
    /// Its crews will soon go short.
    pub urgent: bool,
}

impl Ai {
    /// The side's facilities on the map, in facility order.
    fn fields(&mut self, data: &Data, state: &GameState) -> Vec<Field> {
        let Some(air) = &state.air else {
            return Vec::new();
        };
        let intel = Intel::gather(data, state, self.side);
        let dumps: Vec<HexId> = standing(state, self.side, PieceKind::Dump)
            .into_iter()
            .filter(|(id, _)| {
                state
                    .logistics
                    .dumps
                    .get(id)
                    .is_some_and(|s| s.stores >= STOCKED || s.fuel >= STOCKED * 5)
            })
            .map(|(_, h)| h)
            .collect();
        let mut out = Vec::new();
        for (id, f) in &air.facilities {
            let (true, Some(hex)) = (f.side == self.side && f.level > 0, f.at.hex()) else {
                continue;
            };
            let crews = air
                .sgsus
                .values()
                .filter(|g| g.side == self.side && g.at.is_none() && g.facility == *id)
                .count() as u32;
            let squadrons: BTreeSet<String> = air
                .aircraft
                .values()
                .filter(|a| a.facility == *id && a.condition != Condition::Destroyed)
                .map(|a| a.squadron.clone())
                .collect();
            let unlimited = state.air_stock(data, self.side, &f.at, Supply::Stores) == u32::MAX;
            let water_free = state.air_stock(data, self.side, &f.at, Supply::Water) == u32::MAX;
            let depot = dumps
                .iter()
                .map(|d| self.roads.get(data, d, hex))
                .min()
                .unwrap_or(crate::map::ROAD_FAR);
            let front = intel
                .enemy
                .keys()
                .map(|e| self.roads.get(data, e, hex))
                .min()
                .unwrap_or(crate::map::ROAD_FAR);
            out.push(Field {
                id: id.clone(),
                hex: hex.clone(),
                level: f.level,
                crews,
                squadrons,
                unlimited,
                water_free,
                depot,
                front,
            });
        }
        out
    }

    /// The shortest range among a squadron's planes, in hexes.
    fn range_of(data: &Data, state: &GameState, squadron: &str) -> u16 {
        state
            .air
            .as_ref()
            .into_iter()
            .flat_map(|a| a.aircraft.values())
            .filter(|a| a.squadron == squadron && a.condition == Condition::Active)
            .map(|a| data.air.types[&a.type_id].range)
            .min()
            .map_or(0, |r| r.min(u32::from(u16::MAX)) as u16)
    }

    /// Set-up: the squadron worst placed takes the best field that will
    /// have it (59.33, 59.35), its crew with it. Each move betters its
    /// home by some way, so the set-up ends.
    pub(crate) fn base_squadrons(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if !state.air_joint()
            || !state
                .air
                .as_ref()
                .is_some_and(|a| a.unconfirmed.contains(&self.side))
        {
            return None;
        }
        let fields = self.fields(data, state);
        let mut homes: Vec<(&Field, &String)> = fields
            .iter()
            .flat_map(|f| f.squadrons.iter().map(move |s| (f, s)))
            .collect();
        homes.sort_by_key(|(f, s)| (std::cmp::Reverse(f.cost()), (*s).clone()));
        for (from, squadron) in homes {
            let range = Self::range_of(data, state, squadron);
            let mut to: Vec<&Field> = fields
                .iter()
                .filter(|f| f.cost() + BETTER <= from.cost() && f.suits(from, range))
                .filter(|f| (f.squadrons.len() as u32) < f.level)
                .collect();
            // Among equals, where others already are: fewer trips.
            to.sort_by_key(|f| (f.cost(), f.crews == 0, f.id.clone()));
            for field in to.into_iter().take(TRIES) {
                let order = Order::Air(AirOrder::Base {
                    squadron: squadron.clone(),
                    facility: field.id.clone(),
                });
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Whether `field` has nothing left for a crew to live on.
    fn starved(&self, data: &Data, state: &GameState, field: &Field) -> bool {
        let Some(air) = &state.air else {
            return false;
        };
        let short = air
            .sgsus
            .iter()
            .any(|(id, g)| g.facility == field.id && air.unsupplied.contains(id));
        let at = Site::Hex(field.hex.clone());
        !field.unlimited
            && short
            && [Supply::Stores, Supply::Fuel]
                .iter()
                .any(|s| state.air_stock(data, self.side, &at, *s) == 0)
    }

    /// Whether `field` can keep another squadron for a while.
    fn stocked(&self, data: &Data, state: &GameState, field: &Field) -> bool {
        let at = Site::Hex(field.hex.clone());
        let of = |s| state.air_stock(data, self.side, &at, s);
        field.unlimited
            || of(Supply::Stores) > (field.crews + 1) * URGENT
                && of(Supply::Fuel) > (field.crews + 1) * STAGES * URGENT
    }

    /// Transfers for squadrons on starved fields to stocked ones (42.1x),
    /// added to `out`. Their crews drive after them.
    pub(crate) fn abandon_fields(&mut self, data: &Data, state: &GameState, out: &mut Vec<Sortie>) {
        if !state.air_joint() {
            return;
        }
        let fields = self.fields(data, state);
        let mut taken: BTreeMap<&str, u32> = BTreeMap::new();
        for from in &fields {
            if from.squadrons.is_empty() || !self.starved(data, state, from) {
                continue;
            }
            for squadron in &from.squadrons {
                let range = Self::range_of(data, state, squadron);
                let count = state.air.as_ref().map_or(0, |a| {
                    a.flyable(squadron, &from.id)
                        .filter(|(_, p)| p.fuelled)
                        .count() as u32
                });
                if count == 0 {
                    continue;
                }
                let mut to: Vec<&Field> = fields
                    .iter()
                    .filter(|f| f.id != from.id && f.suits(from, range))
                    .filter(|f| {
                        let coming = taken.get(f.id.as_str()).copied().unwrap_or(0);
                        f.squadrons.len() as u32 + coming < f.level
                    })
                    .filter(|f| self.stocked(data, state, f))
                    .collect();
                to.sort_by_key(|f| (self.roads.get(data, &from.hex, &f.hex), f.id.clone()));
                let order = |s: &[Sortie]| AirOrder::Fly {
                    sorties: s.to_vec(),
                };
                for field in to.into_iter().take(TRIES) {
                    let mission = Mission::Transfer {
                        to: field.id.clone(),
                    };
                    if self.add_most(
                        data,
                        state,
                        out,
                        (squadron, &from.id),
                        count,
                        mission,
                        &order,
                    ) {
                        *taken.entry(&field.id).or_default() += 1;
                        break;
                    }
                }
            }
        }
    }

    /// Truck convoy phase: a ground crew parted from its squadron drives
    /// after it, and one on a starved field to a stocked one (35.12).
    pub(crate) fn march_crews(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        if !state.air_joint() {
            return None;
        }
        let air = state.air.as_ref()?;
        let crews: Vec<(String, Option<String>, String, Option<HexId>)> = air
            .sgsus
            .iter()
            .filter(|(_, g)| g.side == self.side && !g.moved)
            .map(|(id, g)| {
                (
                    id.clone(),
                    g.squadron.clone(),
                    g.facility.clone(),
                    g.at.clone(),
                )
            })
            .collect();
        let fields = self.fields(data, state);
        let of = |id: &str| fields.iter().find(|f| f.id == id);
        for (sgsu, squadron, facility, road) in crews {
            let here = of(&facility);
            let Some(hex) = road.clone().or_else(|| here.map(|f| f.hex.clone())) else {
                continue;
            };
            // Where its planes are, if it has any.
            let planes: Option<&Field> = squadron
                .as_ref()
                .and_then(|s| fields.iter().find(|f| f.squadrons.contains(s)));
            let goal: Option<HexId> = match planes {
                Some(f) if f.id != facility => (f.front >= DANGER).then(|| f.hex.clone()),
                Some(_) => None,
                None => {
                    let lost = road.is_some() || here.is_some_and(|f| self.starved(data, state, f));
                    let havens: Vec<&Field> = fields
                        .iter()
                        .filter(|f| lost && f.id != facility && f.front >= DANGER)
                        .filter(|f| self.stocked(data, state, f))
                        .collect();
                    havens
                        .into_iter()
                        .min_by_key(|f| (self.roads.get(data, &hex, &f.hex), f.id.clone()))
                        .map(|f| f.hex.clone())
                }
            };
            let Some(goal) = goal.filter(|g| *g != hex) else {
                continue;
            };
            if !self.once(state, format!("march {sgsu}")) {
                continue;
            }
            let now = self.roads.get(data, &hex, &goal);
            // The goal, else the field on the way that gets it nearest.
            let mut steps: Vec<(u16, HexId)> = fields
                .iter()
                .map(|f| (self.roads.get(data, &f.hex, &goal), f.hex.clone()))
                .filter(|(d, _)| *d < now)
                .collect();
            steps.sort();
            steps.dedup();
            for (_, to) in steps.into_iter().take(TRIES) {
                let order = Order::Air(AirOrder::MoveSgsu {
                    sgsu: sgsu.clone(),
                    to,
                });
                if let Some(m) = attempt(data, state, self.side, order) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// What each of the side's manned or occupied fields would have
    /// brought to it, some Game-Turns ahead (35.14, 38.2), by hex.
    pub(crate) fn field_needs(&self, data: &Data, state: &GameState) -> BTreeMap<HexId, Need> {
        let mut out: BTreeMap<HexId, Need> = BTreeMap::new();
        let Some(air) = state.air.as_ref().filter(|_| state.air_joint()) else {
            return out;
        };
        for (id, f) in &air.facilities {
            let (true, Some(hex)) = (f.side == self.side, f.at.hex()) else {
                continue;
            };
            let crews = air.sgsus.values().filter(|g| g.facility == *id).count() as u32;
            if crews == 0 {
                continue;
            }
            let held = |s| state.air_stock(data, self.side, &f.at, s);
            if held(Supply::Stores) == u32::MAX {
                continue;
            }
            let mut fill = 0;
            let mut bombers = 0;
            let mut squadrons = BTreeSet::new();
            for p in air.aircraft.values().filter(|a| a.facility == *id) {
                let t = &data.air.types[&p.type_id];
                fill += t.fuel;
                bombers += u32::from(t.class == cna_data::air::AircraftClass::Bomber);
                squadrons.insert(&p.squadron);
            }
            let squadrons = squadrons.len() as u32;
            let dry = held(Supply::Water) != u32::MAX;
            let want = Stock {
                stores: (crews + 2 * squadrons) * AHEAD,
                fuel: crews * STAGES * AHEAD + fill * URGENT,
                water: if dry { crews * STAGES * AHEAD } else { 0 },
                ammo: (squadrons + bombers) * URGENT,
            };
            let urgent = held(Supply::Stores) < crews * URGENT
                || held(Supply::Fuel) < crews * STAGES * URGENT
                || held(Supply::Water) < crews * STAGES * URGENT;
            let mut short = Stock::default();
            for s in cna_game::logistics::SUPPLIES {
                *short.get_mut(s) = want.get(s).saturating_sub(held(s));
            }
            let need = out.entry(hex.clone()).or_insert(Need {
                want: Stock::default(),
                keep: Stock::default(),
                urgent: false,
            });
            need.want.add(short);
            need.keep.add(want);
            need.urgent |= urgent && short != Stock::default();
        }
        out
    }

    /// The maintenance step with both games on: all of it, unless that
    /// would take from a field what its crews live on; then squadron by
    /// squadron, leaving out those that would.
    pub(crate) fn maintain(&mut self, data: &Data, state: &mut GameState) -> Option<Move> {
        let all = Order::Air(AirOrder::MaintainAll);
        if !state.air_joint() {
            return attempt(data, state, self.side, all);
        }
        let air = state.air.as_ref()?;
        // The squadrons whose refuelling, and whose refit, would eat into
        // a field's keep.
        let mut thirsty: BTreeSet<String> = BTreeSet::new();
        let mut costly: BTreeSet<String> = BTreeSet::new();
        let mut mine: BTreeSet<String> = BTreeSet::new();
        for (id, f) in &air.facilities {
            if f.side != self.side {
                continue;
            }
            let crews = air.sgsus.values().filter(|g| g.facility == *id).count() as u32;
            let here: Vec<_> = air
                .aircraft
                .values()
                .filter(|a| a.facility == *id && a.condition == Condition::Active)
                .collect();
            mine.extend(here.iter().map(|a| a.squadron.clone()));
            let fuel = state.air_stock(data, self.side, &f.at, Supply::Fuel);
            let stores = state.air_stock(data, self.side, &f.at, Supply::Stores);
            for p in &here {
                let fill: u32 = here
                    .iter()
                    .filter(|q| q.squadron == p.squadron && !q.fuelled)
                    .map(|q| data.air.types[&q.type_id].fuel)
                    .sum();
                if fill > 0 && fuel < fill.saturating_add(crews * STAGES) {
                    thirsty.insert(p.squadron.clone());
                }
                if stores <= crews {
                    costly.insert(p.squadron.clone());
                }
            }
        }
        if thirsty.is_empty() && costly.is_empty() {
            return attempt(data, state, self.side, all);
        }
        for squadron in mine {
            let mut orders = Vec::new();
            if !thirsty.contains(&squadron) {
                orders.push(AirOrder::Refuel {
                    squadron: squadron.clone(),
                });
            }
            orders.push(AirOrder::Arm {
                squadron: squadron.clone(),
            });
            if !costly.contains(&squadron) {
                orders.push(AirOrder::Refit { squadron });
            }
            for o in orders {
                if let Some(m) = attempt(data, state, self.side, Order::Air(o)) {
                    return Some(m);
                }
            }
        }
        None
    }
}
