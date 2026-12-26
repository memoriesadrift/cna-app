//! Plays the computer against itself for a set number of Game-Turns and
//! prints, for each game, one line a side of what its army did: moved,
//! closed, fought, lost, starved and held. Tab-separated, with a header,
//! so that runs can be summed up and compared.
//!
//! ```text
//! cargo run --release -p cna-ai --example measure -- operation-crusader \
//!     --modules standard --seeds 1,2,3,4 --turns 4
//! ```
//!
//! Options: `--modules standard|logistics|air|joint` (default `standard`),
//! `--seeds A,B,..` (default 1), `--turns N` to stop after N Game-Turns
//! (default: to the end), `--save FILE` to go on from a saved game in
//! place of a new one, and `--axis NAME`, `--cw NAME` for who plays (here
//! only `new`; a harness that holds another player may offer more).

use cna_ai::Ai;
use cna_data::map::HexId;
use cna_data::scenario::Side;
use cna_game::clock::Phase;
use cna_game::combat::RetreatReason;
use cna_game::data::Data;
use cna_game::event::Event;
use cna_game::order::Order;
use cna_game::piece::{Piece, PieceId, PieceKind};
use cna_game::state::{GameState, Modules};
use cna_game::victory::{evaluate, objective_hexes};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// Whoever gives a side's orders: one order a call.
pub type Player = Box<dyn FnMut(&Data, &mut GameState) -> (Order, Vec<Event>)>;

/// Orders no honest Game-Turn comes near.
const LOOP: usize = 40_000;
/// Hexes beyond which a distance is not told apart.
const FAR: u32 = 200;

pub fn new_ai(side: Side) -> Player {
    let mut ai = Ai::new(side);
    Box::new(move |data, state| {
        let m = ai
            .act(data, state)
            .unwrap_or_else(|e| panic!("{side} at {}: {e:?}", state.clock))
            .expect("the side to act acts");
        (m.order, m.events)
    })
}

#[derive(Default)]
struct Tally {
    moved: BTreeSet<PieceId>,
    /// Unit-OpStages next to an enemy combat unit as the stage ends.
    adjacent: usize,
    barrages: usize,
    anti_armour: usize,
    assaults: usize,
    won: usize,
    probes: usize,
    must_attack: usize,
    withdrew: usize,
    /// Moves an enemy's ZOC broke off, and those of them not taken up.
    broken_off: usize,
    halted: BTreeSet<PieceId>,
    abandoned: usize,
    lost_fighting: u32,
    lost_otherwise: u32,
    /// Sums over Game-Turns, of units as each ends.
    unfed: usize,
    unfuelled: usize,
    time: Duration,
}

fn fights(p: &Piece) -> bool {
    p.kind == PieceKind::Combat && p.toe > 0 && p.hex().is_some()
}

fn hexes(state: &GameState, side: Side) -> BTreeSet<HexId> {
    state
        .pieces
        .values()
        .filter(|p| p.side == side && fights(p))
        .filter_map(|p| p.hex().cloned())
        .collect()
}

fn toe(state: &GameState, side: Side) -> u32 {
    let all = state.pieces.values().filter(|p| p.side == side);
    all.filter(|p| fights(p)).map(|p| p.toe).sum()
}

/// What the victory conditions name.
fn objectives(data: &Data) -> BTreeSet<HexId> {
    let Some(v) = &data.scenario.victory else {
        return BTreeSet::new();
    };
    let levels = v
        .levels
        .iter()
        .flat_map(|l| l.all_of.iter().chain(&l.any_of));
    let points = v.points.iter().flat_map(|o| {
        let place = o.place.iter().filter_map(|id| data.map.place(id));
        place
            .flat_map(|p| p.hexes.iter().cloned())
            .chain(o.hexes.iter().cloned())
    });
    let control = v.control.iter().flat_map(|c| c.hexes.iter().cloned());
    levels
        .flat_map(|o| objective_hexes(data, o).1)
        .chain(points)
        .chain(control)
        .collect()
}

/// The mean distance of a side's units, by TOE, to the nearest of `to`.
fn mean_distance(data: &Data, state: &GameState, side: Side, to: &BTreeSet<HexId>) -> f64 {
    let to: Vec<HexId> = to.iter().cloned().collect();
    let field = data.map.distance_field(&to, FAR);
    let (mut sum, mut n) = (0.0, 0.0);
    for p in state
        .pieces
        .values()
        .filter(|p| p.side == side && fights(p))
    {
        let d = p.hex().and_then(|h| field.get(h)).copied().unwrap_or(FAR);
        sum += f64::from(d) * f64::from(p.toe);
        n += f64::from(p.toe);
    }
    if n > 0.0 { sum / n } else { 0.0 }
}

fn count(tallies: &mut [Tally; 2], state: &GameState, side: Side, order: &Order, events: &[Event]) {
    let me = usize::from(side == Side::Cw);
    let whose = |id: &PieceId| usize::from(state.pieces.get(id).map(|p| p.side) == Some(Side::Cw));
    for e in events {
        match e {
            Event::Moved { pieces, .. } => tallies[me].moved.extend(
                pieces
                    .iter()
                    .filter(|p| {
                        let p = state.pieces.get(*p);
                        p.is_some_and(|p| p.kind == PieceKind::Combat)
                    })
                    .cloned(),
            ),
            Event::Barrage { side, .. } => {
                tallies[usize::from(*side == Side::Cw)].barrages += 1;
            }
            Event::AntiArmour { side, .. } => {
                tallies[usize::from(*side == Side::Cw)].anti_armour += 1;
            }
            Event::Losses { piece, points, .. } => {
                let t = &mut tallies[whose(piece)];
                if state.clock.phase == Phase::MovementCombat {
                    t.lost_fighting += points;
                } else {
                    t.lost_otherwise += points;
                }
            }
            Event::RetreatOrdered {
                pieces,
                reason: RetreatReason::MustAttack,
                ..
            } => tallies[whose(&pieces[0])].must_attack += 1,
            Event::RetreatedBeforeAssault { pieces, .. } => {
                tallies[whose(&pieces[0])].withdrew += 1;
            }
            _ => {}
        }
    }
    let t = &mut tallies[me];
    if let Order::Move { pieces, .. } = order {
        t.halted.remove(&pieces[0]);
    }
    for e in events {
        if let Event::MoveInterrupted { pieces, .. } = e {
            t.broken_off += 1;
            t.halted.insert(pieces[0].clone());
        }
    }
    if matches!(order, Order::EndSegment) {
        t.abandoned += std::mem::take(&mut t.halted).len();
    }
    if let Order::Assault { target } = order {
        let probe = events
            .iter()
            .any(|e| matches!(e, Event::Assault { probe: true, .. }));
        let gone = !hexes(state, side.other()).contains(target);
        let driven = events
            .iter()
            .any(|e| matches!(e, Event::RetreatOrdered { .. }));
        let t = &mut tallies[me];
        if probe {
            t.probes += 1;
        } else {
            t.assaults += 1;
            t.won += usize::from(gone || driven);
        }
    }
}

struct Options {
    scenario: String,
    modules: String,
    seeds: Vec<u64>,
    turns: Option<u32>,
    save: Option<String>,
    who: [String; 2],
}

fn options() -> Result<Options, String> {
    let mut args = std::env::args().skip(1);
    let mut o = Options {
        scenario: args.next().ok_or("name a scenario")?,
        modules: "standard".into(),
        seeds: vec![1],
        turns: None,
        save: None,
        who: ["new".into(), "new".into()],
    };
    while let Some(a) = args.next() {
        let v = args.next().ok_or(format!("{a} wants a value"))?;
        match a.as_str() {
            "--modules" => o.modules = v,
            "--seeds" => {
                let seeds: Result<_, _> = v.split(',').map(str::parse).collect();
                o.seeds = seeds.map_err(|e| format!("--seeds: {e}"))?;
            }
            "--turns" => o.turns = Some(v.parse().map_err(|e| format!("--turns: {e}"))?),
            "--save" => o.save = Some(v),
            "--axis" => o.who[0] = v,
            "--cw" => o.who[1] = v,
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    Ok(o)
}

fn modules(name: &str) -> Option<Modules> {
    let (base, air_game) = match name {
        "standard" => (Modules::ALL, false),
        "logistics" => (Modules::LOGISTICS, false),
        "air" => (Modules::ALL, true),
        "joint" => (Modules::LOGISTICS, true),
        _ => return None,
    };
    Some(Modules { air_game, ..base })
}

fn game(o: &Options, seed: u64, make: &dyn Fn(&str, Side) -> Player) {
    let data = Data::load(&o.scenario).unwrap();
    let mut state = match &o.save {
        Some(path) => {
            let text = std::fs::read_to_string(path).unwrap();
            GameState::from_json(&text, &data).unwrap()
        }
        None => GameState::with_modules(&data, seed, modules(&o.modules).unwrap()).unwrap(),
    };
    let mut players = [make(&o.who[0], Side::Axis), make(&o.who[1], Side::Cw)];
    let goals = objectives(&data);
    let mut tallies = [Tally::default(), Tally::default()];
    let sides = [Side::Axis, Side::Cw];
    let mut begun = None;
    let mut at = (state.clock.game_turn, state.clock.stage);
    let (mut turns, mut orders) = (0, 0);
    loop {
        let to_act = state.to_act();
        let setting_up = state.pending.is_some() && begun.is_none();
        if begun.is_none() && !setting_up {
            begun = Some(sides.map(|s| {
                (
                    toe(&state, s),
                    mean_distance(&data, &state, s, &hexes(&state, s.other())),
                    mean_distance(&data, &state, s, &goals),
                )
            }));
        }
        let now = (state.clock.game_turn, state.clock.stage);
        if now != at || to_act.is_none() {
            for s in sides {
                let enemy = hexes(&state, s.other());
                let next_to = |h: &HexId| data.map.neighbours(h).iter().any(|n| enemy.contains(n));
                let t = &mut tallies[usize::from(s == Side::Cw)];
                let units = state.pieces.values().filter(|p| p.side == s && fights(p));
                for p in units {
                    t.adjacent += usize::from(p.hex().is_some_and(next_to));
                    if now.0 != at.0 || to_act.is_none() {
                        let l = &state.logistics;
                        t.unfed += usize::from(l.rations.unfed.contains_key(&p.id));
                        t.unfuelled += usize::from(l.held.get(&p.id).is_some_and(|h| h.fuel == 0));
                    }
                }
            }
            if now.0 != at.0 || to_act.is_none() {
                turns += 1;
                orders = 0;
            }
            at = now;
        }
        let Some(side) = to_act else { break };
        if o.turns.is_some_and(|n| turns >= n) {
            break;
        }
        orders += 1;
        assert!(orders < LOOP, "stuck at {}", state.clock);
        let me = usize::from(side == Side::Cw);
        let started = Instant::now();
        let (order, events) = players[me](&data, &mut state);
        tallies[me].time += started.elapsed();
        count(&mut tallies, &state, side, &order, &events);
    }
    state.check_invariants(&data).unwrap();
    if state.modules.logistics_game {
        state.check_logistics(&data).unwrap();
    }
    let report = match &state.over {
        Some(r) => r.clone(),
        None => evaluate(&data, &state),
    };
    let begun = begun.expect("the game began");
    for s in sides {
        let me = usize::from(s == Side::Cw);
        let t = &tallies[me];
        let (toe0, enemy0, goal0) = begun[me];
        let points = report.points.map_or(0, |p| [p.axis, p.cw][me]);
        let level = report.level(s).map_or("-".into(), |l| format!("{l:?}"));
        let held = hexes(&state, s).intersection(&goals).count();
        let per_turn = |n: usize| n as f64 / f64::from(turns.max(1));
        println!(
            "{}\t{}\t{seed}\t{s}\t{}\t{turns}\t{}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{toe0}\t{}\t{}\t{}\t{:.1}\t{:.1}\t{held}\t{level}\t{points}\t{:.2}\t{}\t{}",
            o.scenario,
            o.modules,
            o.who[me],
            t.moved.len(),
            enemy0,
            mean_distance(&data, &state, s, &hexes(&state, s.other())),
            goal0,
            mean_distance(&data, &state, s, &goals),
            t.adjacent,
            t.barrages,
            t.anti_armour,
            t.assaults,
            t.won,
            t.probes,
            t.must_attack,
            t.withdrew,
            toe(&state, s),
            t.lost_fighting,
            t.lost_otherwise,
            per_turn(t.unfed),
            per_turn(t.unfuelled),
            t.time.as_secs_f64() / f64::from(turns.max(1)),
            t.broken_off,
            t.abandoned,
        );
    }
}

/// Reads the command line and plays the games, `make` naming the players.
pub fn measure(make: &dyn Fn(&str, Side) -> Player) {
    let o = options().unwrap_or_else(|e| {
        eprintln!("measure: {e}");
        std::process::exit(1)
    });
    println!(
        "scenario\tmodules\tseed\tside\tplayer\tturns\tmoved\tenemy0\tenemy1\tgoal0\tgoal1\tadjacent\tbarrages\tanti_armour\tassaults\twon\tprobes\tmust_attack\twithdrew\ttoe0\ttoe1\tlost_fighting\tlost_otherwise\tunfed\tunfuelled\theld\tlevel\tpoints\tseconds\tbroken_off\tabandoned"
    );
    for &seed in &o.seeds {
        game(&o, seed, make);
    }
}

#[allow(dead_code)]
fn main() {
    measure(&|name, side| match name {
        "new" => new_ai(side),
        _ => panic!("no player is named {name}"),
    });
}
