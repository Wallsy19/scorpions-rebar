//! What this program remembers, in one text file: how the games were set before, the games added by
//! hand, and what was measured.

use crate::switch::{LEVELS, Level};
use std::fmt::Write as _;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Before {
    Nothing,
    /// NVIDIA's own choice.
    Nvidia(u64),
    /// Set by the person, with another program.
    Own(u64),
}

impl Before {
    pub fn value(self) -> Option<u64> {
        match self {
            Before::Nothing => None,
            Before::Nvidia(v) | Before::Own(v) => Some(v),
        }
    }
}

/// One of NVIDIA's profiles as it was before the first change here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub profile: String,
    /// NVIDIA had no profile for the game; this one was made here.
    pub made: bool,
    pub before: Vec<(u32, Before)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub name: String,
    pub path: String,
}

/// One measurement.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub game: String,
    /// The program's file name, without its folder.
    pub file: String,
    pub level: Level,
    /// The card's window in MB at that time.
    pub window: u64,
    pub fps: f64,
    /// The average of the slowest hundredth of the frames.
    pub low: f64,
    pub seconds: f64,
    pub when: String,
    /// Those of one "Find the best" have the same one; empty for a single measurement.
    pub series: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Store {
    pub changes: Vec<Change>,
    pub added: Vec<Game>,
    pub runs: Vec<Run>,
    /// When a game was last switched (profile or file name, Windows' time): one that has been running
    /// since before that still has the old setting.
    pub switched: Vec<(String, u64)>,
    /// "Find the best" is trying this game, which had this level before: goes back to it if the PC
    /// or this program stops in the middle.
    pub trying: Option<(Game, Level)>,
}

fn word(level: Level) -> String {
    level.name().to_lowercase()
}

fn level_of(text: &str) -> Option<Level> {
    LEVELS.into_iter().find(|l| word(*l) == text)
}

impl Store {
    pub fn text(&self) -> String {
        let mut t = String::from("Scorpion's Rebar Games 1\n");
        let one = |s: &str| s.replace(['\t', '\r', '\n'], " ");
        for c in &self.changes {
            write!(t, "change\t{}\t{}", one(&c.profile), c.made as u8).unwrap();
            for (id, b) in &c.before {
                match b {
                    Before::Nothing => write!(t, "\t{id:x}=-"),
                    Before::Nvidia(v) => write!(t, "\t{id:x}=n{v:x}"),
                    Before::Own(v) => write!(t, "\t{id:x}=o{v:x}"),
                }
                .unwrap();
            }
            t.push('\n');
        }
        for g in &self.added {
            writeln!(t, "game\t{}\t{}", one(&g.name), one(&g.path)).unwrap();
        }
        for r in &self.runs {
            let level = word(r.level);
            writeln!(
                t,
                "run\t{}\t{}\t{level}\t{}\t{:.2}\t{:.2}\t{:.1}\t{}\t{}",
                one(&r.game),
                one(&r.file),
                r.window,
                r.fps,
                r.low,
                r.seconds,
                one(&r.when),
                one(&r.series)
            )
            .unwrap();
        }
        for (p, at) in &self.switched {
            writeln!(t, "switched\t{}\t{at}", one(p)).unwrap();
        }
        if let Some((g, l)) = &self.trying {
            writeln!(t, "trying\t{}\t{}\t{}", one(&g.name), one(&g.path), word(*l)).unwrap();
        }
        t
    }

    /// Lines it does not know are left out; a spoiled line never stops the program.
    pub fn parse(text: &str) -> Store {
        let mut s = Store::default();
        for line in text.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f[..] {
                ["change", profile, made, ..] => {
                    let before = f[3..].iter().filter_map(|b| {
                        let (id, v) = b.split_once('=')?;
                        let hex = |s: &str| u64::from_str_radix(s, 16).ok();
                        let v = match v.get(..1)? {
                            "-" => Before::Nothing,
                            "n" => Before::Nvidia(hex(&v[1..])?),
                            "o" => Before::Own(hex(&v[1..])?),
                            _ => return None,
                        };
                        Some((u32::from_str_radix(id, 16).ok()?, v))
                    });
                    s.changes.push(Change { profile: profile.into(), made: made == "1", before: before.collect() });
                }
                ["game", name, path] => s.added.push(Game { name: name.into(), path: path.into() }),
                // Before "Find the best" there was no series.
                ["run", game, file, level, window, fps, low, seconds, when, ..] if f.len() <= 10 => {
                    let Some(level) = level_of(level) else { continue };
                    let series = f.get(9).copied().unwrap_or_default().into();
                    let n = |t: &str| t.parse::<f64>().ok().filter(|n| n.is_finite());
                    if let (Ok(window), Some(fps), Some(low), Some(seconds)) = (window.parse(), n(fps), n(low), n(seconds)) {
                        let (game, file, when) = (game.into(), file.into(), when.into());
                        s.runs.push(Run { game, file, level, window, fps, low, seconds, when, series });
                    }
                }
                ["switched", profile, at] => {
                    if let Ok(at) = at.parse() {
                        s.switched.push((profile.into(), at));
                    }
                }
                ["trying", name, path, level] => {
                    s.trying = level_of(level).map(|l| (Game { name: name.into(), path: path.into() }, l));
                }
                _ => (),
            }
        }
        s
    }

    pub fn note_switch(&mut self, key: &str, at: u64) {
        self.switched.retain(|s| s.0 != key);
        self.switched.push((key.into(), at));
    }
}
