//! Where a big window can go: an address above the PC's memory that the processor passes on to the
//! slot, that nothing else uses, and that the firmware's page tables reach or can be made to. Everything
//! here only reads. Whether the card really answers there is tried before Windows starts (launch.rs).

use crate::card::Card;
use crate::cpu::{amd_config, amd_processor, intel_processor, mapped, memory_type, msr, physical_bits, tables_for};
use crate::pc::{Dev, FOUR_GB, Pc, Range, Ranges, bars, bridge_window, cfg};
use crate::report::{Hex, Out, Size};
use crate::uefi::BootServices;
use core::fmt::Write;

/// Intel's processors for servers and workstations (X79, X99, X299), by their function 00:00.0. They pass on
/// one range above 4 GB that the BIOS sets up, not all there is, and the BIOS may hand out its end first.
const SERVER: [u16; 5] = [0x3c00, 0x0e00, 0x2f00, 0x6f00, 0x2020];

/// Room behind the window for the card's other BARs.
pub const BEHIND: u64 = 64 << 20;

/// What cannot be used, and what is known to reach the PCI bus.
pub struct Map {
    used: Ranges<96>,
    /// Ranges above 4 GB in use now, so known to be passed on: the likely places are beside them.
    known: Ranges<48>,
    floor: u64,
    ceiling: u64,
    /// The range an AMD processor passes on, read from its routing registers, and a second one where
    /// nothing is above 4 GB.
    amd: [Option<Range>; 2],
    /// Where to look, the best part first, and how many parts there are.
    parts: [Range; 2],
    nparts: usize,
    /// The end of the card's own window, on a PC with several root bridges. Each of them has its own part of
    /// the addresses, and the firmware does not say where it ends: what is past this may go to the next one
    /// (issue #50: an X299 board's, where Linux took the small window behind the big one away).
    own_end: Option<u64>,
    /// On a PC with one of the processors of [`SERVER`] and one root bridge: from the 64 GB step the card's own
    /// window is in, up to that window's end. Past it nothing may reach the card (issue #61: an X79 board's
    /// range ended at 0x381f_ffff_ffff, and the card did not answer right behind that).
    near: Option<Range>,
    /// On a PC with several root bridges where the card's own window begins right at a 64 GB step: from there to the
    /// next step, and nowhere else. The BIOS hands out such a bridge's part from its start on, so what is before it
    /// belongs to another one (issue #80: an Arrow Lake board, and the card did not answer there). Linux shows it on
    /// other boards with these processors: 0xa000000000 to 0x3ffbfffffff for the card's, 0x8000000000 to 0x9fdfffffff
    /// for the other one.
    first: Option<Range>,
    /// The BIOS has nothing above 4 GB, so the system does not know that cards can be there (root.rs).
    pub untold: bool,
}

impl Map {
    pub fn parts(&self) -> &[Range] {
        &self.parts[..self.nparts]
    }
}

/// Nothing above 4 GB, and this board is not one where the program knows how to do it all the same. What it
/// met is in the report.
pub const UNKNOWN: &str = "nothing lies above 4 GB on this PC: turn on Above 4G Decoding in the BIOS setup. If it is on already, or not there: this program does not know this board well enough yet. Please send the report, scorpions-rebar.txt, so that it can learn it";
/// The processor's own list is read, and nothing up there goes to the card.
const NOT_ROUTED: &str = "nothing lies above 4 GB on this PC: turn on Above 4G Decoding in the BIOS setup. If it is on already, or not there, it does not work on this board: its processor passes nothing above 4 GB on to the card";

/// Boards with several root bridges, and servers, give out the addresses above 4 GB in steps of this at least.
const STEP: u64 = 64 << 30;
/// Where the addresses begin that AMD's boards use where there is nothing above 4 GB.
const TB: u64 = 1 << 40;

const ALL: Range = Range { base: 0, limit: u64::MAX };

/// `taken`: the places other cards' windows get at this start.
///
/// # Safety
/// `bs` is the firmware's, `pc` and `card` what it showed.
pub unsafe fn map(bs: &BootServices, out: &mut Out, pc: &Pc, card: &Card, taken: &[Range]) -> Result<Map, &'static str> {
    let _ = writeln!(out, "\n== Addresses above 4 GB ==");
    let mut m = Map { used: Ranges::NONE, known: Ranges::NONE, floor: pc.memory_end.max(FOUR_GB), ceiling: 0, amd: [None; 2], parts: [ALL; 2], nparts: 1, own_end: None, near: None, first: None, untold: false };
    let bits = physical_bits().clamp(36, 47);
    m.ceiling = (1 << bits) - 1;
    for r in pc.kept.list().iter().chain(taken) {
        m.used.push(*r);
    }
    // The windows of the other bridges and the BARs of every function that is not on the card.
    // (The bridges on the card have nothing above 4 GB but their windows: card.rs looked.)
    let own = |d: &Dev| card.ports()[1..].iter().any(|p| p.dev.io == d.io);
    for d in pc.functions().iter().filter(|d| d.seg == card.gpu.seg && d.bus != card.gpu.bus && !own(d)) {
        if d.is_bridge() && !card.is_port(d.io) && let Some(w) = bridge_window(d.io).filter(|w| w.limit >= FOUR_GB) {
            m.used.push(w);
            m.known.push(w);
        }
        // SAFETY: as the caller says.
        unsafe {
            bars(bs, d.io, |_, w| {
                let r = Range { base: w.min, limit: w.min.saturating_add(w.len - 1) };
                if r.limit >= FOUR_GB && r.base != 0 {
                    m.used.push(r);
                    m.known.push(r);
                }
            });
        }
    }
    // A root bridge's window is what the firmware gave out there. The card's own part moves away;
    // where the card is not in it, all of it stays in use.
    for r in pc.roots.list() {
        m.known.push(*r);
        if !r.meets(&card.window) {
            m.used.push(*r);
        }
    }
    if card.window.base >= FOUR_GB {
        m.known.push(card.window);
        m.own_end = (pc.bridges > 1).then_some(card.window.limit);
        // Nobody has tried that on a real PC yet.
        let start = card.window.base;
        m.first = (crate::trial() && pc.bridges > 1 && start.is_multiple_of(STEP)).then_some(Range { base: start, limit: start + STEP - 1 });
    }
    let mut routed = false;
    if amd_processor() {
        // SAFETY: an AMD processor: TOP_MEM2, the end of memory above 4 GB.
        m.floor = m.floor.max(unsafe { msr(0xc001_001d) } & 0x0000_ffff_ff80_0000);
        (m.amd, routed) = amd_range(out, pc, card, m.known.list().is_empty());
    } else if intel_processor() {
        // TOUUD, the end of memory above 4 GB, of Intel's desktop and laptop processors; on others
        // the register is something else, so it counts only if it can be one.
        let host = pc.functions().iter().find(|d| d.vendor == 0x8086 && d.seg == 0 && d.bus == 0 && d.dev == 0 && d.func == 0);
        if pc.bridges <= 1 && card.window.base >= FOUR_GB && host.is_some_and(|h| SERVER.contains(&h.device)) {
            m.near = Some(Range { base: card.window.base & !(STEP - 1), limit: card.window.limit });
        }
        if let Some((lo, hi)) = host.and_then(|h| cfg(h.io, 0xa8).zip(cfg(h.io, 0xac))) {
            let top = (u64::from(hi) << 32 | u64::from(lo)) & 0x7f_fff0_0000;
            let _ = writeln!(out, "Intel's end of memory register: {top:#x}");
            if top > m.floor && top < m.floor + (64 << 30) {
                m.floor = top;
            }
        }
    }
    if intel_processor() && bits == 36 && let Some(last) = m.known.list().iter().map(|r| r.limit).max() {
        // Boards of that time give Windows the addresses from the end of memory to the last one the
        // firmware handed out, and none after it: a card there gets Code 12 (ReBarLab found this on
        // an H61 board). The rest only if nothing fits before.
        m.parts[0] = Range { base: m.floor, limit: last | 0xf_ffff };
        m.nparts = 2;
        let _ = writeln!(out, "an older Intel processor: first between {:#x} and {:#x}", m.parts[0].base, m.parts[0].limit);
    }
    let _ = writeln!(out, "memory ends at {:#x}; the processor has {bits} address bits", m.floor);
    for r in m.used.list() {
        let _ = writeln!(out, "in use: {:#x}-{:#x}", r.base, r.limit);
    }
    if m.used.full || m.known.full || pc.roots.full || pc.kept.full {
        return Err("the PC has more devices above 4 GB than this program can keep in mind");
    }
    if m.known.list().is_empty() {
        // Intel's processors pass on to the slots what is above the memory; AMD's have a list for that.
        // On one laptop the card did not work right at the start of such a range, at 1 TB, as its root bridge's part begins
        // 514 MB after it (issue #73); two desktop PCs work there (issues #45 and #54). Only its owner has tried that.
        let gap = |r: Range| if crate::trial() && pc.mobile && r.base >= TB { 1 << 30 } else { 0 };
        let inside = |r: Range| Range { base: r.base.saturating_add(gap(r)).max(m.floor), limit: r.limit.min(m.ceiling) };
        m.parts[0] = match m.amd[0] {
            Some(r) => inside(r),
            None if intel_processor() => Range { base: m.floor, limit: m.ceiling },
            None => {
                let _ = writeln!(out, "nothing is above 4 GB, and the processor passes nothing on there");
                return Err(if routed { NOT_ROUTED } else { UNKNOWN });
            }
        };
        (m.nparts, m.untold) = (1, true);
        if let Some(r) = m.amd[1] {
            (m.parts[1], m.nparts) = (inside(r), 2);
        }
        for r in m.parts() {
            let _ = writeln!(out, "nothing is above 4 GB, so the system has to be told of the place: between {:#x} and {:#x}", r.base, r.limit);
        }
    }
    Ok(m)
}

/// Where AMD's data fabric keeps its MMIO ranges, how many, and the bit of the control where the number of
/// their goal begins (6 bits of it count). Up to Zen 3, then from Zen 4 on, as coreboot has them for
/// Picasso and Cezanne, and for Phoenix, Strix and Genoa.
const FABRIC: [(u32, u32, u32); 2] = [(0x200, 16, 4), (0xd80, 8, 16)];

/// AMD's data fabric (function 00:18.0) keeps its MMIO ranges in one of the two places of [`FABRIC`], 0x10
/// apart: base and limit hold address bits 47:16, the control's bits 0 and 1 say reads and writes go there.
/// Returned: the range that holds something in use above 4 GB already, and only if the ranges hold the card's
/// own window too (so they are read right). With `nothing` in use there: the two lowest ranges that go where
/// the card's own window goes. The firmware's page tables may end before the higher one (issue #40: one from
/// the memory to 1 TB, one after it). And whether the ranges were read right.
///
/// The later place counts only with `nothing` in use: else a place beside that is known to work there (issue #9).
fn amd_range(out: &mut Out, pc: &Pc, card: &Card, nothing: bool) -> ([Option<Range>; 2], bool) {
    let Some(fabric) = pc.functions().iter().find(|d| d.vendor == 0x1022 && d.seg == 0 && d.bus == 0 && d.dev == 0x18 && d.func == 0) else {
        let _ = writeln!(out, "AMD routing: no function 00:18.0");
        return ([None; 2], false);
    };
    let id = cfg(fabric.io, 0);
    // SAFETY: an AMD processor.
    let read = |off: u32| unsafe { amd_config(0x18, 0, off) };
    if id.is_none() || read(0) != id {
        let _ = writeln!(out, "AMD routing: not readable ({} and {})", Hex(id), Hex(read(0)));
        return ([None; 2], false);
    }
    let home = Range { base: card.home(), limit: card.home() + card.own_size - 1 };
    let (mut ranges, mut ways, mut way, mut later): (Ranges<16>, _, _, _) = (Ranges::NONE, [0; 16], None, false);
    for (first, count, goal) in FABRIC {
        (ranges, ways, later) = (Ranges::NONE, [0; 16], first != FABRIC[0].0);
        for i in 0..count {
            let at = first + 0x10 * i;
            let (Some(b), Some(l), Some(c)) = (read(at), read(at + 4), read(at + 8)) else { break };
            let r = Range { base: u64::from(b) << 16, limit: u64::from(l) << 16 | 0xffff };
            if c & 3 == 3 && r.base < r.limit {
                let _ = writeln!(out, "AMD routing {i}{}: {:#x}-{:#x}, {c:#x}", if later { " at 0xd80" } else { "" }, r.base, r.limit);
                ways[ranges.list().len()] = c >> goal & 0x3f;
                if r.holds(&home) {
                    way = Some(c >> goal & 0x3f);
                }
                ranges.push(r);
            }
        }
        if way.is_some() {
            break;
        }
    }
    if way.is_none() {
        let _ = writeln!(out, "AMD routing: the card's own window is not in it, so it is not used");
        amd_raw(out);
        return ([None; 2], false);
    }
    if later && !nothing {
        let _ = writeln!(out, "AMD routing: something is above 4 GB already, so a place beside that is taken");
        return ([None; 2], true);
    }
    let high = |r: &&Range| {
        r.limit >= FOUR_GB && (pc.roots.list().iter().any(|o| r.holds(o)) || (home.base >= FOUR_GB && r.holds(&home)))
    };
    let same = |&(r, w): &(&Range, u32)| r.base >= FOUR_GB && Some(w) == way;
    let found = if nothing {
        let lowest = |after: u64| ranges.list().iter().zip(ways).filter(same).map(|(r, _)| *r).filter(|r| r.base > after).min_by_key(|r| r.base);
        let first = lowest(0);
        [first, first.and_then(|r| lowest(r.base))]
    } else {
        [ranges.list().iter().find(high).copied(), None]
    };
    if found[0].is_none() {
        let _ = writeln!(out, "AMD routing: no range above 4 GB that {}", if nothing { "goes to the card" } else { "is in use" });
    }
    (found, true)
}

/// What AMD's registers hold where no range was understood, for the report: both places of [`FABRIC`], and
/// where the processors before Zen have them (function 00:18.1, 8 pairs from 0x80 on, and the high bits).
fn amd_raw(out: &mut Out) {
    for (func, from, to) in [(0, 0x200, 0x280), (0, 0xd80, 0xe00), (1, 0x80, 0xc0), (1, 0x180, 0x1d0)] {
        for at in (from..to).step_by(16) {
            // SAFETY: an AMD processor.
            let v = [0, 4, 8, 12].map(|n| unsafe { amd_config(0x18, func, at + n) });
            if v.iter().any(|v| v.is_some_and(|v| v != 0 && v != u32::MAX)) {
                let _ = writeln!(out, "  00:18.{func} {at:#x}: {} {} {} {}", Hex(v[0]), Hex(v[1]), Hex(v[2]), Hex(v[3]));
            }
        }
    }
}

/// The best free place for a window of `1 MB << give` with [`BEHIND`] after it, inside `part` (one of
/// [`Map::parts`]). With `cached`: one that the processor caches, where that says that the cache can be kept out.
/// With `far`: one that the firmware's page tables do not have, which this program can add to them (issue #45:
/// the only range above 4 GB begins at 1 TB). With both: one that is cached and not in the tables, where `far`
/// says that the BIOS can be asked for it.
pub fn choose(out: &mut Out, m: &Map, card: &Card, give: u32, part: Range, cached: Option<&dyn Fn(Range) -> Result<(), &'static str>>, far: Option<&dyn Fn(Range) -> Result<(), &'static str>>) -> Option<u64> {
    let size = (1u64 << 20) << give;
    let mut told = 0;
    let mut good = |at: u64, within: Range| -> bool {
        let room = Range { base: at, limit: at.saturating_add(size + BEHIND - 1) };
        if at < m.floor || room.limit > m.ceiling || !within.holds(&room) || m.used.list().iter().any(|u| u.meets(&room)) {
            return false;
        }
        let spots = [at, at + size / 2, at + size - 4, room.limit - 3];
        let reach = spots.iter().all(|&s| mapped(s));
        let plain = spots.iter().all(|&s| memory_type(s) <= 1);
        let why = match (reach, plain) {
            (true, true) => None,
            (true, false) => cached.map_or(Some("cached"), |can| can(room).err()),
            (false, _) if far.is_none() => Some("not in the firmware's page tables"),
            (false, _) if tables_for(room).is_none() => Some("not in the firmware's page tables, and it cannot be added to them"),
            (false, true) => None,
            (false, false) => cached.and(far).map_or(Some("not in the firmware's page tables, and cached"), |can| can(room).err()),
        };
        if let Some(why) = why && told < 4 {
            told += 1;
            let _ = writeln!(out, "{} at {at:#x}: free, but {why}", Size(give));
        }
        why.is_none()
    };
    let mut found = None;
    if m.untold {
        // Low: some boards tell the system of the first few GB after the memory in any case.
        let start = part.base.next_multiple_of(size);
        found = (0..256).map_while(|k| start.checked_add(k * size)).find(|&at| good(at, part));
    } else if let Some(r) = m.amd[0] {
        // From the top down, away from what the firmware hands out next. The routing can go on far
        // past that, to addresses the processor or the firmware's page tables do not have (gosjpa's
        // Ryzen 5 2600 passes on 256 TB, with the card right below 1 TB: issue #7). So first from the
        // end of what is in use, and only then from the last address there is.
        let used = m.known.list().iter().filter(|k| r.holds(k)).map(|k| k.limit | (size - 1)).max();
        'tops: for top in used.into_iter().chain([u64::MAX]) {
            let top = top.min(r.limit).min(m.ceiling);
            let mut at = (top + 1).checked_sub(size + BEHIND).map_or(0, |a| a & !(size - 1));
            for _ in 0..256 {
                if good(at, r) {
                    found = Some(at);
                    break 'tops;
                }
                let Some(next) = at.checked_sub(size).filter(|&n| n >= r.base) else { break };
                at = next;
            }
        }
    } else {
        // Beside what is in use already, the card's own place first: the addresses there are passed
        // on, and the firmware told Windows about them.
        let own = (card.window.base >= FOUR_GB).then_some(card.window);
        // With several root bridges: first where all of it ends before the card's own window does.
        let before = m.near.or(m.own_end.map(|limit| Range { base: part.base, limit })).map(|r| Range { base: part.base.max(r.base), limit: part.limit.min(r.limit) });
        let (before, part) = (before.filter(|_| m.first.is_none()), m.first.unwrap_or(part));
        'all: for within in before.into_iter().chain([part]) {
            for r in own.iter().chain(m.known.list()) {
                let start = r.base & !(size - 1);
                for step in 0..=8u64 {
                    for at in [start.checked_add(step * size), start.checked_sub(step * size)].into_iter().flatten() {
                        if good(at, within) {
                            found = Some(at);
                            break 'all;
                        }
                    }
                }
            }
        }
    }
    match found {
        Some(at) => {
            let _ = writeln!(out, "{} fits at {at:#x}", Size(give));
        }
        None => {
            let _ = writeln!(out, "{}: no free place", Size(give));
        }
    }
    found
}
