//! The texts: what stands beside a game, and the results people can send.

use crate::card::Card;
use crate::store::{Run, Store};
use crate::switch::{LEVELS, Level, State, file};
use std::fmt::Write as _;

pub const ISSUES: &str = "github.com/Wallsy19/scorpions-rebar/issues";

/// A card without the big window has 256 MB.
pub const SMALL: u64 = 256;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Average {
    pub fps: f64,
    pub low: f64,
    pub runs: usize,
}

/// One for each of `LEVELS`, where it was measured.
pub type Each = [Option<Average>; 4];

/// Less than this, in percent, is nothing: two runs of one scene differ by as much on their own.
pub const NOTHING: f64 = 3.0;

/// The measurements that belong together, with the window as it was then: each "Find the best" by
/// itself, since the next one may be at another spot, and all single ones. The newest is last.
fn together(runs: &[Run], file: &str, window: u64) -> Vec<Each> {
    let of: Vec<&Run> = runs.iter().filter(|r| r.file.eq_ignore_ascii_case(file) && r.window == window).collect();
    let mut series: Vec<&str> = Vec::new();
    for r in &of {
        series.retain(|s| *s != r.series);
        series.push(&r.series);
    }
    let average = |s: &str, level: Level| {
        let these: Vec<&&Run> = of.iter().filter(|r| r.series == s && r.level == level).collect();
        let n = these.len() as f64;
        (!these.is_empty()).then(|| Average {
            fps: these.iter().map(|r| r.fps).sum::<f64>() / n,
            low: these.iter().map(|r| r.low).sum::<f64>() / n,
            runs: these.len(),
        })
    };
    series.into_iter().map(|s| LEVELS.map(|l| average(s, l))).collect()
}

fn count(m: &Each) -> usize {
    m.iter().flatten().count()
}

/// What counts for a game: the newest measurements that compare anything.
pub fn measured(runs: &[Run], file: &str, window: u64) -> Each {
    let all = together(runs, file, window);
    all.iter().rev().find(|m| count(m) > 1).or(all.last()).copied().unwrap_or_default()
}

/// How much faster the second is, in percent.
pub fn gain(a: Average, b: Average) -> f64 {
    (b.fps / a.fps - 1.0) * 100.0
}

/// Whether the game was measured to be slower with it on.
pub fn slower(runs: &[Run], file: &str, window: u64) -> bool {
    let m = measured(runs, file, window);
    matches!((m[0], m[1]), (Some(off), Some(on)) if gain(off, on) <= -NOTHING)
}

/// More than this, in percent, in the slowest 1% is clearly smoother. A single hitch moves that
/// number far more than it moves the average.
pub const SMOOTHER: f64 = 10.0;

fn low_gain(a: Average, b: Average) -> f64 {
    (b.low / a.low - 1.0) * 100.0
}

/// Whether `b` is clearly better than `a`: faster, and its slowest frames no slower; or as fast,
/// and clearly smoother.
pub fn beats(a: Average, b: Average) -> bool {
    let (fps, low) = (gain(a, b), low_gain(a, b));
    (fps >= NOTHING && low >= -5.0) || (fps > -NOTHING && low >= SMOOTHER)
}

/// What stays when each one has to beat the best so far, from Off up: `now` unless another is clearly
/// better; of two that are as good, the smaller change.
pub fn best(m: &Each, now: Level) -> Level {
    let Some(mut is) = m[now as usize] else { return now };
    let mut best = now;
    for l in LEVELS {
        if let Some(a) = m[l as usize].filter(|a| beats(is, *a)) {
            (best, is) = (l, a);
        }
    }
    best
}

/// The numbers, and what follows from them.
pub fn verdict(m: &Each, now: Level) -> String {
    let each: Vec<String> =
        LEVELS.into_iter().filter_map(|l| m[l as usize].map(|a| format!("{} {:.0}", l.name(), a.fps))).collect();
    let numbers = format!("{} fps.", each.join(", "));
    if count(m) < 2 {
        return format!("{numbers} \"Find the best\" measures the others too.");
    }
    // Where it stands now was perhaps not measured.
    let now = if m[now as usize].is_some() { now } else { LEVELS.into_iter().find(|l| m[*l as usize].is_some()).unwrap() };
    let best = best(m, now);
    let is = m[best as usize].unwrap();
    if m.iter().flatten().all(|a| gain(is, *a).abs() < NOTHING && low_gain(is, *a).abs() < SMOOTHER) {
        return format!("{numbers} About the same.");
    }
    let mut over = Vec::new();
    if let Some(off) = m[0].filter(|_| best != Level::Off) {
        if gain(off, is) >= NOTHING {
            over.push(format!("{:+.0}%", gain(off, is)));
        }
        if low_gain(off, is) >= SMOOTHER {
            over.push(format!("1% lows {:+.0}%", low_gain(off, is)));
        }
    }
    let over: String = over.iter().map(|o| format!(", {o}")).collect();
    format!("{numbers} Best: {}{over}.", best.name())
}

/// The second line of a game in the list.
pub fn detail(state: &State, runs: &[Run], path: &str, window: u64) -> String {
    let m = measured(runs, file(path), window);
    if count(&m) > 0 {
        return verdict(&m, state.level);
    }
    match (state.nvidia, state.level != Level::Off) {
        (Some(true), true) => "NVIDIA has it on for this game.",
        (Some(true), false) => "Off, although NVIDIA has it on for this game.",
        (Some(false), true) => "NVIDIA keeps it off for this game: it may run worse.",
        (Some(false), false) => "NVIDIA keeps it off for this game.",
        (None, true) => "On. Not measured yet.",
        (None, false) => "Off. NVIDIA has no setting for this game.",
    }
    .into()
}

pub fn size(mb: u64) -> String {
    if mb >= 1024 && mb.is_multiple_of(1024) { format!("{} GB", mb / 1024) } else { format!("{mb} MB") }
}

/// The first lines of the window.
pub fn about(card: Option<&Card>) -> String {
    let Some(c) = card else {
        return "No NVIDIA card was found, or its driver does not answer. Nothing can be switched here.".into();
    };
    if c.window > SMALL {
        format!("{}: the big window is open, {} (256 MB without it).", c.name, size(c.window))
    } else {
        format!(
            "{}: the big window is NOT open, it is {}. Start the PC through Scorpion's Rebar first: until then the switches do nothing.",
            c.name,
            size(c.window)
        )
    }
}

/// What people can send. Only games that were measured are named; no folders, no names of people.
pub fn log(version: &str, card: Option<&Card>, pc: &[(&str, String)], store: &Store, switched: &[(String, String, State)]) -> String {
    let mut t = format!("SCORPION'S REBAR GAMES {version}: RESULTS\n\n");
    match card {
        Some(c) => {
            writeln!(t, "Card:    {} ({}), {} of memory", c.name, c.id, size(c.memory)).unwrap();
            let open = if c.window > SMALL { "open" } else { "NOT open" };
            writeln!(t, "Window:  {}, {open}", size(c.window)).unwrap();
            writeln!(t, "Driver:  {}.{:02}", c.driver / 100, c.driver % 100).unwrap();
        }
        None => t.push_str("Card:    no NVIDIA card found\n"),
    }
    for (what, text) in pc {
        writeln!(t, "{:<9}{text}", format!("{what}:")).unwrap();
    }

    let was_measured = |exe: &str| store.runs.iter().any(|r| r.file.eq_ignore_ascii_case(exe));
    let mut games: Vec<(&str, &str)> = Vec::new();
    for (name, path, _) in switched.iter().filter(|s| was_measured(file(&s.1))) {
        games.push((name, file(path)));
    }
    let rest = switched.len() - games.len();
    for r in &store.runs {
        if !games.iter().any(|g| g.1.eq_ignore_ascii_case(&r.file)) {
            games.push((&r.game, &r.file));
        }
    }
    if games.is_empty() {
        t.push_str("\nNo game has been measured yet.\n");
    }
    for (name, exe) in games {
        writeln!(t, "\n{name} ({exe})").unwrap();
        if let Some((_, _, s)) = switched.iter().find(|s| file(&s.1).eq_ignore_ascii_case(exe)) {
            let nvidia = match s.nvidia {
                Some(true) => "on",
                Some(false) => "off",
                None => "no setting",
            };
            writeln!(t, "  Now {}. NVIDIA's own choice: {nvidia}.", s.level.name().to_lowercase()).unwrap();
        }
        let runs: Vec<&Run> = store.runs.iter().filter(|r| r.file.eq_ignore_ascii_case(exe)).collect();
        for r in &runs {
            let level = r.level.name().to_uppercase();
            writeln!(
                t,
                "  {}  {level:<6}  {:6.1} fps   slowest 1%: {:6.1} fps   {:.0} s, window {}",
                r.when,
                r.fps,
                r.low,
                r.seconds,
                size(r.window)
            )
            .unwrap();
        }
        let mut windows: Vec<u64> = runs.iter().map(|r| r.window).collect();
        windows.sort();
        windows.dedup();
        for w in windows {
            for m in together(&store.runs, exe, w) {
                let Some((from, a)) = LEVELS.into_iter().find_map(|l| m[l as usize].map(|a| (l, a))) else { continue };
                for l in LEVELS.into_iter().filter(|l| *l > from) {
                    let Some(b) = m[l as usize] else { continue };
                    writeln!(
                        t,
                        "  {} against {} with the {} window: {:+.1}% fps, {:+.1}% in the slowest 1% ({} and {} runs)",
                        l.name(),
                        from.name(),
                        size(w),
                        gain(a, b),
                        (b.low / a.low - 1.0) * 100.0,
                        b.runs,
                        a.runs
                    )
                    .unwrap();
                }
            }
        }
    }
    if rest > 0 {
        writeln!(t, "\nSwitched, but not measured: {rest}").unwrap();
    }
    write!(
        t,
        "\nThis is everything in it: no names, no folders, no other programs.\nSend it here, in a new issue: {ISSUES}\n"
    )
    .unwrap();
    t
}
