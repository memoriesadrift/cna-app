//! Plays a scenario, computer against computer, keeping a line a
//! Game-Turn and a save at the start of each, so that a long run can be
//! watched, stopped and taken up again.
//!
//! ```text
//! cargo run --release -p cna-ai --example campaign -- campaign-game \
//!     --modules joint --seed 1 --dir runs/campaign-1
//! ```
//!
//! Options: `--modules joint|air|logistics|standard` (default `joint`),
//! `--seed N`, `--dir DIR` (required), `--turns N` to stop after N
//! Game-Turns, `--minutes M` to stop after M minutes, and `--resume` to go
//! on from the newest save in DIR. The same command with `--resume` gives
//! the game an unbroken run would have: the computer's memory does not
//! outlast an OpStage, and saves are made as a Game-Turn opens.
//!
//! DIR holds `turns.log`, the saves `gt-NNN.json` (the last three and
//! every tenth Game-Turn) and, after a stop, `stopped.json`; after a
//! fault, `fault.json` and `fault-orders.txt`.
//!
//! Exit status: 0 the game is over or `--turns` reached; 3 the time limit;
//! 1 a fault (a refused order, a panic or a loop) or a bad command.

use cna_ai::Ai;
use cna_data::scenario::Side;
use cna_game::air::{AirOrder, Condition};
use cna_game::data::Data;
use cna_game::order::Order;
use cna_game::piece::{Location, PieceKind};
use cna_game::state::{GameState, Modules};
use std::collections::VecDeque;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Orders in one Game-Turn no honest turn comes near: the computer is
/// going round.
const LOOP: usize = 40_000;
/// Orders kept to show what led to a fault.
const KEPT: usize = 200;

struct Options {
    scenario: String,
    modules: Modules,
    seed: u64,
    dir: PathBuf,
    turns: Option<u32>,
    limit: Option<Duration>,
    resume: bool,
}

fn options() -> Result<Options, String> {
    let mut args = std::env::args().skip(1);
    let mut scenario = None;
    let mut modules = "joint".to_owned();
    let (mut seed, mut dir, mut turns, mut limit, mut resume) = (1, None, None, None, false);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} wants a value"));
        match a.as_str() {
            "--modules" => modules = value()?,
            "--seed" => seed = value()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--dir" => dir = Some(PathBuf::from(value()?)),
            "--turns" => turns = Some(value()?.parse().map_err(|e| format!("--turns: {e}"))?),
            "--minutes" => {
                let m: f64 = value()?.parse().map_err(|e| format!("--minutes: {e}"))?;
                limit = Some(Duration::from_secs_f64(m * 60.0));
            }
            "--resume" => resume = true,
            s if !s.starts_with('-') && scenario.is_none() => scenario = Some(s.to_owned()),
            s => return Err(format!("unknown argument {s}")),
        }
    }
    let modules = match modules.as_str() {
        "joint" => Modules {
            air_game: true,
            ..Modules::LOGISTICS
        },
        "air" => Modules {
            air_game: true,
            ..Modules::ALL
        },
        "logistics" => Modules::LOGISTICS,
        "standard" => Modules::ALL,
        m => return Err(format!("--modules {m}: joint, air, logistics or standard")),
    };
    Ok(Options {
        scenario: scenario.ok_or("name a scenario")?,
        modules,
        seed,
        dir: dir.ok_or("--dir is required")?,
        turns,
        limit,
        resume,
    })
}

/// The saves in `dir`, oldest Game-Turn first.
fn saves(dir: &Path) -> Vec<(u32, PathBuf)> {
    let mut out: Vec<(u32, PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let turn = name.strip_prefix("gt-")?.strip_suffix(".json")?;
            Some((turn.parse().ok()?, e.path()))
        })
        .collect();
    out.sort();
    out
}

/// Writes by way of a second file, so that a kill leaves no half of one.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

fn save(dir: &Path, state: &GameState) -> anyhow::Result<()> {
    let turn = u32::from(state.clock.game_turn);
    write(&dir.join(format!("gt-{turn:03}.json")), &state.to_json()?)?;
    // The last three, and every tenth.
    let all = saves(dir);
    for (n, path) in all.iter().take(all.len().saturating_sub(3)) {
        if n % 10 != 0 {
            std::fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// What the Game-Turn's line says of the board, side by side (Axis, then
/// Commonwealth).
fn standing(data: &Data, state: &GameState) -> String {
    let both =
        |count: &dyn Fn(Side) -> String| format!("{}/{}", count(Side::Axis), count(Side::Cw));
    let units = |side: Side| {
        state.pieces.values().filter(move |p| {
            p.side == side
                && p.kind == PieceKind::Combat
                && p.toe > 0
                && !matches!(p.location, Location::Eliminated)
        })
    };
    let count = |side: Side, f: &dyn Fn(&cna_game::piece::PieceId) -> bool| {
        units(side)
            .filter(|p| p.hex().is_some() && f(&p.id))
            .count()
            .to_string()
    };
    let l = &state.logistics;
    let mut line = format!(
        "units {} toe {}",
        both(&|s| units(s).count().to_string()),
        both(&|s| units(s).map(|p| p.toe).sum::<u32>().to_string()),
    );
    if state.modules.logistics_game {
        line += &format!(
            " | unfed {} dry {} unfuelled {}",
            both(&|s| count(s, &|id| l.rations.unfed.contains_key(id))),
            both(&|s| count(s, &|id| l.water.thirst.contains_key(id))),
            both(&|s| count(s, &|id| l.held.get(id).is_some_and(|h| h.fuel == 0))),
        );
    }
    if let Some(air) = &state.air {
        line += &format!(
            " | crews short {} planes {}",
            both(&|s| {
                let crews = air.sgsus.iter().filter(|(_, g)| g.side == s);
                let all = crews.clone().count();
                let short = crews.filter(|(id, _)| air.unsupplied.contains(*id)).count();
                format!("{short} of {all}")
            }),
            both(&|s| {
                air.aircraft
                    .values()
                    .filter(|a| {
                        air.squadrons[&a.squadron].side == s && a.condition == Condition::Active
                    })
                    .count()
                    .to_string()
            }),
        );
    }
    let v = match &state.over {
        Some(v) => v.clone(),
        None => cna_game::victory::evaluate(data, state),
    };
    let level = |l: Option<_>| {
        l.map_or("-".to_owned(), |l: cna_data::scenario::VictoryLevel| {
            format!("{l:?}")
        })
    };
    line += &format!(" | victory {}/{}", level(v.axis), level(v.cw));
    if let Some(p) = v.points {
        line += &format!(" points {}/{}", p.axis, p.cw);
    }
    line
}

/// The engine's own account of itself: pieces, supplies and aircraft.
fn check(data: &Data, state: &GameState) -> Result<(), String> {
    state.check_invariants(data).map_err(|e| format!("{e:#}"))?;
    if state.modules.logistics_game {
        state.check_logistics(data)?;
    }
    if state.air.is_some() {
        state.air_check()?;
    }
    Ok(())
}

/// Why the run ended short of the game's end.
enum End {
    Over,
    Turns,
    Time,
    Fault(String),
}

fn run(o: &Options) -> anyhow::Result<End> {
    std::fs::create_dir_all(&o.dir)?;
    let data = Data::load(&o.scenario)?;
    let found = saves(&o.dir);
    let mut state = if o.resume {
        let (_, path) = found
            .last()
            .ok_or_else(|| anyhow::anyhow!("--resume: no save in {}", o.dir.display()))?;
        GameState::from_json(&std::fs::read_to_string(path)?, &data)?
    } else {
        anyhow::ensure!(
            found.is_empty(),
            "{} has saves: give --resume or another --dir",
            o.dir.display()
        );
        GameState::with_modules(&data, o.seed, o.modules)?
    };
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(o.dir.join("turns.log"))?;
    let mut note = |line: String| -> std::io::Result<()> {
        println!("{line}");
        writeln!(log, "{line}")?;
        log.flush()
    };
    // A save keeps its own dice and modules: --seed and --modules are of
    // no account to a game resumed.
    let how = match o.resume {
        true => "resumed".to_owned(),
        false => format!("started with seed {}", o.seed),
    };
    note(format!(
        "# {} {how} at Game-Turn {}",
        o.scenario, state.clock.game_turn
    ))?;
    if !o.resume {
        save(&o.dir, &state)?;
    }

    let mut ais = [Ai::new(Side::Axis), Ai::new(Side::Cw)];
    let started = Instant::now();
    let mut since = Instant::now();
    let mut turn = state.clock.game_turn;
    let mut recent: VecDeque<String> = VecDeque::new();
    let (mut orders, mut done) = (0, 0);
    let mut sorties = [0usize; 2];
    loop {
        let Some(side) = state.to_act() else {
            // The last Game-Turn's line, unless the clock's turning over
            // has written it already.
            if orders > 0 {
                note(format!(
                    "GT {turn} | {:.1} s | orders {orders} | sorties {}/{} | {}",
                    since.elapsed().as_secs_f64(),
                    sorties[0],
                    sorties[1],
                    standing(&data, &state)
                ))?;
            }
            if let Err(e) = check(&data, &state) {
                write(&o.dir.join("fault.json"), &state.to_json()?)?;
                note(format!("# FAULT at {}: {e}", state.clock))?;
                return Ok(End::Fault(e));
            }
            note(format!("# the game is over | {}", standing(&data, &state)))?;
            write(&o.dir.join("final.json"), &state.to_json()?)?;
            return Ok(End::Over);
        };
        if o.limit.is_some_and(|l| started.elapsed() >= l) {
            write(&o.dir.join("stopped.json"), &state.to_json()?)?;
            note(format!(
                "# time limit at {} after {:.0} s; --resume goes on from Game-Turn {turn}'s save",
                state.clock,
                started.elapsed().as_secs_f64()
            ))?;
            return Ok(End::Time);
        }
        let who = usize::from(side == Side::Cw);
        let acted = catch_unwind(AssertUnwindSafe(|| ais[who].act(&data, &mut state)));
        let fault = match acted {
            Ok(Ok(Some(m))) => {
                if let Order::Air(AirOrder::Fly { sorties: s }) = &m.order {
                    sorties[who] += s.len();
                }
                if recent.len() == KEPT {
                    recent.pop_front();
                }
                recent.push_back(format!("{} {side}: {:?}", state.clock, m.order));
                orders += 1;
                (orders >= LOOP).then(|| format!("loop: {LOOP} orders within Game-Turn {turn}"))
            }
            Ok(Ok(None)) => Some(format!("{side} is to act and makes no order")),
            Ok(Err(e)) => Some(format!("refused order, {side}: {e:?}")),
            Err(panic) => Some(format!(
                "panic in {side}'s order: {}",
                panic
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| panic.downcast_ref::<&str>().copied())
                    .unwrap_or("(no message)")
            )),
        };
        if let Some(why) = fault {
            let lines: Vec<_> = recent.into_iter().collect();
            write(&o.dir.join("fault-orders.txt"), &lines.join("\n"))?;
            write(&o.dir.join("fault.json"), &state.to_json()?)?;
            note(format!("# FAULT at {}: {why}", state.clock))?;
            return Ok(End::Fault(why));
        }
        if state.clock.game_turn != turn {
            note(format!(
                "GT {turn} | {:.1} s | orders {orders} | sorties {}/{} | {}",
                since.elapsed().as_secs_f64(),
                sorties[0],
                sorties[1],
                standing(&data, &state)
            ))?;
            turn = state.clock.game_turn;
            since = Instant::now();
            (orders, sorties) = (0, [0, 0]);
            if state.to_act().is_some() {
                // A fault in the books stops the run where it shows.
                if let Err(e) = check(&data, &state) {
                    write(&o.dir.join("fault.json"), &state.to_json()?)?;
                    note(format!("# FAULT at {}: {e}", state.clock))?;
                    return Ok(End::Fault(e));
                }
                save(&o.dir, &state)?;
                done += 1;
                if o.turns == Some(done) {
                    return Ok(End::Turns);
                }
            }
        }
    }
}

fn main() -> ExitCode {
    let o = match options() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("campaign: {e}");
            return ExitCode::FAILURE;
        }
    };
    match run(&o) {
        Ok(End::Over | End::Turns) => ExitCode::SUCCESS,
        Ok(End::Time) => ExitCode::from(3),
        Ok(End::Fault(why)) => {
            eprintln!("campaign: {why}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("campaign: {e:#}");
            ExitCode::FAILURE
        }
    }
}
