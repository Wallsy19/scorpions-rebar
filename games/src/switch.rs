//! Switching a game off, on or to the full size, and back: the rules, without NVIDIA's driver itself, so that the
//! tests can try them on a made-up one.
//!
//! The numbers are the ones NVIDIA Profile Inspector lists; NVIDIA's own header does not name them.

use crate::store::{Before, Change, Store};

/// 1: the driver lets the game use the big window.
pub const ENABLE: u32 = 0x000f_00ba;
/// 2: the way NVIDIA sets it for most games on its own list.
pub const MODE: u32 = 0x00c0_9d09;
/// From driver 616.56: 0 off, 1 NVIDIA's own list, 2 on. The older switch works beside it.
pub const NEWER: u32 = 0x000b_fa21;
pub const NEWER_FROM: u32 = 61656;
/// How many bytes of the window the driver uses for a game. Without it, about 1 GB, says Inspector.
pub const SIZE: u32 = 0x000f_00ff;
/// 1 for two games on NVIDIA's list, Returnal and Red Dead Redemption 2. What it does is not known.
pub const OPTIONS: u32 = 0x000f_00bb;
const USUAL: u64 = 1 << 30;
/// The most NVIDIA gives any game on its list in 610.47.
pub const MORE: u64 = 3 << 29;
const LARGE: u64 = 2 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum Level {
    #[default]
    Off,
    /// The big window, as much of it as NVIDIA uses for the games on its list.
    On,
    /// 1.5 GB of it, and the option of those two games. An RTX 2070 ran the Dead Space remake 17%
    /// faster like this (issue 2), although NVIDIA has that game on already.
    More,
    /// The same with all of the big window.
    Full,
}

pub const LEVELS: [Level; 4] = [Level::Off, Level::On, Level::More, Level::Full];

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Off => "Off",
            Level::On => "On",
            Level::More => "1.5 GB",
            Level::Full => "Full",
        }
    }
}

/// Our own profiles, for games NVIDIA has none for.
pub const OURS: &str = "Scorpion's Rebar: ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub now: u64,
    /// Set in the game's own profile, and not taken over from the settings for all programs.
    pub own: bool,
    /// What is set now is NVIDIA's own choice.
    pub nvidia: bool,
    /// What NVIDIA chose for this game, also where somebody has changed it.
    pub preset: Option<u64>,
}

/// NVIDIA's settings. Nothing lasts before `save`.
pub trait Driver {
    /// 61047 for 610.47.
    fn version(&self) -> u32;
    /// The profile the driver uses for the program at this path.
    fn find(&self, path: &str) -> Option<String>;
    /// The profile with the settings for all programs; what a game's own profile lacks comes from it.
    fn everyone(&self) -> Option<String>;
    fn read(&self, profile: &str, id: u32) -> Option<Value>;
    /// How many settings the profile holds; `None` without such a profile.
    fn settings(&self, profile: &str) -> Option<usize>;
    fn write(&mut self, profile: &str, id: u32, value: u64) -> Result<(), String>;
    /// Takes the setting out of the profile.
    fn clear(&mut self, profile: &str, id: u32) -> Result<(), String>;
    /// Back to NVIDIA's own choice.
    fn restore(&mut self, profile: &str, id: u32) -> Result<(), String>;
    fn create(&mut self, profile: &str, path: &str, game: &str) -> Result<(), String>;
    fn delete(&mut self, profile: &str) -> Result<(), String>;
    fn save(&mut self) -> Result<(), String>;
}

/// The settings a switch touches with this driver.
fn touched(d: &dyn Driver) -> Vec<u32> {
    let mut ids = vec![ENABLE, MODE, SIZE, OPTIONS];
    if d.version() >= NEWER_FROM {
        ids.push(NEWER);
    }
    ids
}

fn is_on(enable: Option<u64>, newer: Option<u64>) -> bool {
    match newer {
        Some(0) => false,
        Some(2) => true,
        _ => enable == Some(1),
    }
}

/// What the values mean together. `of`: a value, and whether it is NVIDIA's own for this game.
fn level(of: impl Fn(u32) -> Option<(u64, bool)>) -> Level {
    let value = |id| of(id).map(|v| v.0);
    if !is_on(value(ENABLE), value(NEWER)) {
        return Level::Off;
    }
    match of(SIZE) {
        Some((s, _)) if s >= LARGE => Level::Full,
        // NVIDIA's own 1.5 GB for a game is still "as NVIDIA does it".
        Some((s, nvidia)) if s >= MORE && (!nvidia || value(OPTIONS) == Some(1)) => Level::More,
        _ => Level::On,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct State {
    pub profile: Option<String>,
    pub level: Level,
    /// NVIDIA's own choice for this game, where it made one.
    pub nvidia: Option<bool>,
}

fn level_in(d: &dyn Driver, profile: &str) -> Level {
    level(|id| d.read(profile, id).map(|v| (v.now, v.own && v.nvidia)))
}

pub fn state(d: &dyn Driver, path: &str) -> State {
    let profile = d.find(path);
    let preset = |id| d.read(profile.as_ref()?, id).filter(|v| v.own)?.preset;
    let (enable, newer) = (preset(ENABLE), preset(NEWER));
    State {
        level: profile.clone().or_else(|| d.everyone()).map_or(Level::Off, |p| level_in(d, &p)),
        nvidia: (enable.is_some() || matches!(newer, Some(0 | 2))).then(|| is_on(enable, newer)),
        profile,
    }
}

/// What the game had before anything was changed here.
fn before(d: &dyn Driver, c: &Change) -> Level {
    let own = |id| c.before.iter().find(|b| b.0 == id).map_or(Before::Nothing, |b| b.1);
    level(|id| match own(id) {
        Before::Nothing => d.read(&d.everyone()?, id).map(|v| (v.now, false)),
        Before::Nvidia(v) => Some((v, true)),
        Before::Own(v) => Some((v, false)),
    })
}

/// Whether "Turn on for all" takes this game. One that NVIDIA keeps off stays off, and so does one
/// that somebody switched off against NVIDIA, or that was measured to be slower with it (`worse`).
pub fn joins(state: &State, worse: bool) -> bool {
    state.level == Level::Off && state.nvidia.is_none() && !worse
}

/// Switches one game; `full`: all of the card's window, in bytes. What was there before is on the
/// disk (`keep`) before anything changes; going back to it leaves no trace.
pub fn set(
    d: &mut dyn Driver,
    store: &mut Store,
    keep: &mut dyn FnMut(&Store) -> Result<(), String>,
    path: &str,
    game: &str,
    to: Level,
    full: u64,
) -> Result<(), String> {
    let found = d.find(path);
    let known = found.as_ref().and_then(|p| store.changes.iter().position(|c| c.profile == *p));
    if let Some(i) = known
        && before(d, &store.changes[i]) == to
    {
        back(d, &store.changes[i])?;
        d.save()?;
        store.changes.remove(i);
        return keep(store);
    }
    let ids = touched(d);
    let profile = found.clone().unwrap_or_else(|| format!("{OURS}{}", file(path)));
    let is = |id: u32| match d.read(&profile, id).filter(|v| v.own && found.is_some()) {
        None => Before::Nothing,
        Some(v) if v.nvidia => Before::Nvidia(v.now),
        Some(v) => Before::Own(v.now),
    };
    if let Some(i) = known {
        // Notes from an older version, or from before a new driver, lack what is touched only now.
        let c = &store.changes[i].before;
        let new: Vec<_> = ids.iter().filter(|id| c.iter().all(|b| b.0 != **id)).map(|&id| (id, is(id))).collect();
        if !new.is_empty() {
            store.changes[i].before.extend(new);
            keep(store)?;
        }
    } else {
        let before = ids.iter().map(|&id| (id, is(id))).collect();
        // One of ours that a new driver threw away starts afresh.
        store.changes.retain(|c| c.profile != profile);
        store.changes.push(Change { profile: profile.clone(), made: found.is_none(), before });
        if let Err(e) = keep(store) {
            store.changes.pop();
            return Err(e);
        }
    }
    let on = to != Level::Off;
    let change = store.changes.iter().find(|c| c.profile == profile);
    let was = |id| change.and_then(|c| c.before.iter().find(|b| b.0 == id)).map_or(Before::Nothing, |b| b.1);
    let mut work = || {
        if found.is_none() {
            d.create(&profile, path, game)?;
        }
        d.write(&profile, ENABLE, on as u64)?;
        if on {
            d.write(&profile, MODE, 2)?;
        }
        if ids.contains(&NEWER) {
            d.write(&profile, NEWER, if on { 2 } else { 0 })?;
        }
        if to >= Level::More {
            d.write(&profile, SIZE, if to == Level::Full { full.max(LARGE) } else { MORE })?;
            // Where the game has options of its own, those stay.
            if was(OPTIONS) == Before::Nothing {
                d.write(&profile, OPTIONS, 1)?;
            }
        } else {
            put_back(d, &profile, SIZE, was(SIZE))?;
            put_back(d, &profile, OPTIONS, was(OPTIONS))?;
            // Somebody set a larger one, for this game or for all programs.
            if on && level_in(d, &profile) != Level::On {
                d.write(&profile, SIZE, USUAL)?;
            }
        }
        d.save()
    };
    let result = work();
    if result.is_err() && known.is_none() {
        // Nothing was saved, so there is nothing to undo either.
        store.changes.pop();
        let _ = keep(store);
    }
    result
}

/// Turns it on for all of these games (path, name, measured to be slower) that `joins` takes. Gives
/// the paths that were switched, also when one fails: the ones after that are left alone.
pub fn set_all(
    d: &mut dyn Driver,
    store: &mut Store,
    keep: &mut dyn FnMut(&Store) -> Result<(), String>,
    games: &[(String, String, bool)],
) -> (Vec<String>, Result<(), String>) {
    let mut done = Vec::new();
    for (path, name, worse) in games {
        // Read anew: two games can share a profile.
        if joins(&state(d, path), *worse) {
            if let Err(e) = set(d, store, keep, path, name, Level::On, 0) {
                return (done, Err(format!("{name}: {e}")));
            }
            done.push(path.clone());
        }
    }
    (done, Ok(()))
}

/// Puts one setting back, without saving.
fn put_back(d: &mut dyn Driver, profile: &str, id: u32, before: Before) -> Result<(), String> {
    match (before, d.read(profile, id).filter(|v| v.own)) {
        (Before::Nothing, Some(_)) => d.clear(profile, id),
        (Before::Nvidia(_), Some(v)) if !v.nvidia => d.restore(profile, id),
        (Before::Own(v), now) if now.map(|n| n.now) != Some(v) => d.write(profile, id, v),
        _ => Ok(()),
    }
}

/// Puts one profile back, without saving.
fn back(d: &mut dyn Driver, c: &Change) -> Result<(), String> {
    // A new driver may have thrown the profile away, and our settings with it.
    let Some(settings) = d.settings(&c.profile) else { return Ok(()) };
    let ours = c.before.iter().filter(|b| d.read(&c.profile, b.0).is_some_and(|v| v.own)).count();
    if c.made && c.profile.starts_with(OURS) && settings <= ours {
        return d.delete(&c.profile);
    }
    c.before.iter().try_for_each(|(id, before)| put_back(d, &c.profile, *id, *before))
}

/// Puts everything back that was changed here. Gives how many games that were.
pub fn undo(d: &mut dyn Driver, store: &mut Store, keep: &mut dyn FnMut(&Store) -> Result<(), String>) -> Result<usize, String> {
    for c in &store.changes {
        back(d, c)?;
    }
    d.save()?;
    let n = store.changes.len();
    store.changes.clear();
    keep(store)?;
    Ok(n)
}

/// The file's name in a path.
pub fn file(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}
