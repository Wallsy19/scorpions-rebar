//! AMD's Windows driver leaves the big window unused on RX 400, RX 500, RX Vega and Radeon VII until
//! three values are set for the card in Windows' registry (ReBarUEFI's users found them). This sets
//! them for the right card, remembers what was there, and puts that back.

use crate::win::*;
use std::ffi::c_void;
use std::ptr::null_mut;

/// Each of them is the number 1 when the setting is on.
pub const NAMES: [&str; 3] = ["KMD_RebarControlMode", "KMD_RebarControlSupport", "KMD_EnableReBarForLegacyASIC"];

/// Windows' list of display drivers. Each card has a numbered key of its own in it: often 0000, but not
/// on a PC that had another card before, or has two.
const DRIVERS: &str = r"SYSTEM\CurrentControlSet\Control\Class";
const DISPLAY: &str = "{4d36e968-e325-11ce-bfc1-08002be10318}";
/// What was there before, one key for each card. Only an administrator can write there.
const SAVED: &str = r"SOFTWARE\Scorpions Rebar\AMD";
/// Behind a value's name in it: there was no such value.
const ABSENT: &str = " was not there";

/// An AMD card that needs the setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    /// `PCI\VEN_1002&DEV_67DF&SUBSYS_...`: this card in this slot.
    pub id: String,
    /// Its driver's key: `{4d36e968-...}\0001`.
    pub key: String,
    pub state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    On,
    Off,
    /// AMD's driver is not installed yet: there is nothing to set.
    NoDriver,
}

/// The cards that need it, by their device number: the ones the program on the stick knows as Polaris
/// and Vega. A test compares the two lists.
pub fn needs(device: u16) -> bool {
    matches!(device, 0x67c0..=0x67ff | 0x6fdf | 0x6980..=0x699f | 0x6860..=0x687f | 0x66a0..=0x66af)
}

/// The device number in `PCI\VEN_1002&DEV_67DF&...`, if it is a card of AMD's.
pub fn device_of(id: &str) -> Option<u16> {
    let rest = id.to_uppercase();
    u16::from_str_radix(rest.strip_prefix("PCI\\VEN_1002&DEV_")?.get(..4)?, 16).ok()
}

/// The cards in this PC that need the setting. It only reads.
pub fn cards() -> Vec<Card> {
    present()
        .into_iter()
        .filter(|id| device_of(id).is_some_and(needs))
        .filter_map(|id| {
            let mut dev = 0;
            if unsafe { CM_Locate_DevNodeW(&mut dev, wide(&id).as_ptr(), 0) } != 0 {
                return None;
            }
            Some(card(LOCAL_MACHINE, &property(dev, 1), &id, &property(dev, 0xa)))
        })
        .collect()
}

/// A card as Windows tells of it: its name, its place, its driver's key.
pub fn card(root: isize, name: &str, id: &str, key: &str) -> Card {
    let mut c = Card { name: name.trim().into(), id: id.into(), key: key.into(), state: State::NoDriver };
    c.state = match drivers_key(root, &c, false) {
        Err(_) => State::NoDriver,
        Ok(k) if is_on(&k) => State::On,
        Ok(_) => State::Off,
    };
    if c.state == State::NoDriver || c.name.is_empty() {
        c.name = "AMD card (RX 400, RX 500, RX Vega or Radeon VII)".into();
    }
    c
}

/// Several cards as one: what is left to do counts first.
pub fn state(cards: &[Card]) -> Option<State> {
    [State::Off, State::NoDriver, State::On].into_iter().find(|s| cards.iter().any(|c| c.state == *s))
}

/// `Radeon RX 580 Series`, or two of them.
pub fn names(cards: &[Card]) -> String {
    let mut names: Vec<&str> = cards.iter().map(|c| c.name.as_str()).collect();
    names.dedup();
    names.join(" and ")
}

/// The driver's key of exactly this card. Never another one's: Windows notes in each key which device
/// it is for, and it has to be this one. With Windows' own stand-in driver it is not.
fn drivers_key(root: isize, card: &Card, write: bool) -> Result<Key, String> {
    let number = card.key.to_lowercase().strip_prefix(DISPLAY).and_then(|n| n.strip_prefix('\\')).map(str::to_string);
    if !number.is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit())) {
        return Err("Windows has no driver key for this card.".into());
    }
    let key = Key::open(root, &format!("{DRIVERS}\\{}", card.key), write).map_err(|e| failed("The driver's key could not be opened", e))?;
    let wanted = device_of(&card.id).map(|d| format!("pci\\ven_1002&dev_{d:04x}"));
    let its = key.get("MatchingDeviceId").ok().flatten().map(|v| v.text().to_lowercase()).unwrap_or_default();
    if !wanted.is_some_and(|w| its.starts_with(&w)) {
        return Err("AMD's driver is not installed for this card.".into());
    }
    Ok(key)
}

fn is_on(key: &Key) -> bool {
    NAMES.iter().all(|n| key.get(n).ok().flatten() == Some(Value::number(1)))
}

fn saved_path(card: &Card) -> String {
    format!("{SAVED}\\{}", card.id.replace('\\', "#"))
}

fn failed(what: &str, code: i32) -> String {
    format!("{what} (Windows' error {code}).")
}

type Three = [Option<Value>; 3];

fn read(key: &Key) -> Result<Three, String> {
    let mut all = [None, None, None];
    for (v, n) in all.iter_mut().zip(NAMES) {
        *v = key.get(n).map_err(|e| failed("The driver's values could not be read", e))?;
    }
    Ok(all)
}

/// Writes all three (`None`: no such value) and reads them again. If that goes wrong, all three are
/// put back as they were.
fn write(key: &Key, new: &Three, before: &Three) -> Result<(), String> {
    let put = |all: &Three| -> Result<(), i32> {
        for (v, n) in all.iter().zip(NAMES) {
            match v {
                Some(v) => key.set(n, v)?,
                None => key.remove(n)?,
            }
        }
        key.flush()
    };
    let result = put(new).map_err(|e| failed("The driver's values could not be changed", e)).and_then(|()| {
        if read(key)? == *new { Ok(()) } else { Err("Windows did not keep the driver's values.".into()) }
    });
    result.map_err(|e| match put(before) {
        Ok(()) => format!("{e} Everything is as it was."),
        Err(_) => format!("{e} Putting the old values back failed as well."),
    })
}

/// Turns the setting on for this card, from the next restart on.
pub fn turn_on(root: isize, card: &Card) -> Result<(), String> {
    let key = drivers_key(root, card, true)?;
    let before = read(&key)?;
    let on = Some(Value::number(1));
    if before.iter().all(|v| *v == on) {
        return Ok(());
    }
    // First what was there. A 1 that was noted as something else before is this program's own, from a
    // try that was cut short.
    let saved = Key::create(root, &saved_path(card)).map_err(|e| failed("What was there before could not be noted, so nothing was changed", e))?;
    let note = || -> Result<(), i32> {
        for (v, n) in before.iter().zip(NAMES) {
            let absent = format!("{n}{ABSENT}");
            let noted = saved.get(n)?.is_some() || saved.get(&absent)?.is_some();
            if *v == on && noted {
                continue;
            }
            match v {
                Some(v) => {
                    saved.set(n, v)?;
                    saved.remove(&absent)?;
                }
                None => {
                    saved.set(&absent, &Value::number(1))?;
                    saved.remove(n)?;
                }
            }
        }
        saved.flush()
    };
    note().map_err(|e| failed("What was there before could not be noted, so nothing was changed", e))?;
    write(&key, &[on.clone(), on.clone(), on], &before)
}

/// Puts back what was there before. Without a note of it (somebody set the values by hand), the three
/// values go: that is how AMD's driver comes.
pub fn turn_off(root: isize, card: &Card) -> Result<(), String> {
    let key = drivers_key(root, card, true)?;
    let before = read(&key)?;
    let mut old: Three = [None, None, None];
    if let Ok(saved) = Key::open(root, &saved_path(card), false) {
        for (v, n) in old.iter_mut().zip(NAMES) {
            *v = saved.get(n).map_err(|e| failed("The note of what was there before could not be read", e))?;
        }
    }
    write(&key, &old, &before)?;
    // The note is used up. Where it stays, it does no harm: the next one takes its place.
    remove_key(root, &saved_path(card));
    remove_empty_key(root, SAVED);
    remove_empty_key(root, SAVED.rsplit_once('\\').unwrap().0);
    Ok(())
}

/// Turns it on or off for all of them, and says what went wrong with which.
pub fn switch(root: isize, cards: &[Card], on: bool) -> Result<(), String> {
    let wrong: Vec<String> = cards
        .iter()
        .filter(|c| c.state == if on { State::Off } else { State::On })
        .filter_map(|c| if on { turn_on(root, c) } else { turn_off(root, c) }.err().map(|e| format!("{}: {e}", c.name)))
        .collect();
    if wrong.is_empty() { Ok(()) } else { Err(wrong.join("\n\n")) }
}

/// A made-up AMD card in a registry of its own, as Windows has them.
#[cfg(any(test, debug_assertions))]
pub fn made_up(root: isize, number: &str, device: u16, name: &str, matching: &str) -> Card {
    let id = format!("PCI\\VEN_1002&DEV_{device:04X}&SUBSYS_E3661DA2&REV_E7\\4&2283F625&0&00{number}");
    let key = format!("{DISPLAY}\\{number}");
    let k = Key::create(root, &format!("{DRIVERS}\\{key}")).unwrap();
    let text = matching.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    k.set("MatchingDeviceId", &Value { kind: 1, data: text }).unwrap();
    card(root, name, &id, &key)
}

/// The display cards that are in the PC now.
fn present() -> Vec<String> {
    let filter = wide(DISPLAY);
    let mut len = 0;
    unsafe {
        if CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), 0x300) != 0 {
            return Vec::new();
        }
        let mut list = vec![0u16; len as usize];
        if CM_Get_Device_ID_ListW(filter.as_ptr(), list.as_mut_ptr(), len, 0x300) != 0 {
            return Vec::new();
        }
        list.split(|&c| c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// 1: the name its driver gave it. 0xa: its driver's key.
fn property(dev: u32, what: u32) -> String {
    let mut b = [0u16; 300];
    let mut len = 600;
    unsafe { CM_Get_DevNode_Registry_PropertyW(dev, what, null_mut(), b.as_mut_ptr().cast(), &mut len, 0) };
    narrow(&b)
}

#[link(name = "cfgmgr32")]
unsafe extern "system" {
    fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, list: *mut u16, len: u32, flags: u32) -> u32;
    fn CM_Locate_DevNodeW(dev: *mut u32, id: *const u16, flags: u32) -> u32;
    fn CM_Get_DevNode_Registry_PropertyW(dev: u32, what: u32, kind: *mut u32, data: *mut c_void, len: *mut u32, flags: u32) -> u32;
}
