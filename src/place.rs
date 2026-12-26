//! Where a big window can go: an address above the PC's memory that the processor passes on to the
//! slot, that nothing else uses, and that the firmware's page tables reach. Everything here only
//! reads. Whether the card really answers there is tried before Windows starts (launch.rs).

use crate::card::Card;
use crate::cpu::{amd_config, amd_processor, intel_processor, mapped, memory_type, msr, physical_bits};
use crate::pc::{Dev, FOUR_GB, Pc, Range, Ranges, bars, bridge_window, cfg};
use crate::report::{Hex, Out, Size};
use crate::uefi::BootServices;
use core::fmt::Write;

/// Room behind the window for the card's other BARs.
pub const BEHIND: u64 = 64 << 20;

/// What cannot be used, and what is known to reach the PCI bus.
pub struct Map {
    used: Ranges<96>,
    /// Ranges above 4 GB in use now, so known to be passed on: the likely places are beside them.
    known: Ranges<48>,
    floor: u64,
    ceiling: u64,
    /// The range an AMD processor passes on, read from its routing registers.
    amd: Option<Range>,
    /// Where to look, the best part first, and how many parts there are.
    parts: [Range; 2],
    nparts: usize,
}

impl Map {
    pub fn parts(&self) -> &[Range] {
        &self.parts[..self.nparts]
    }
}

const ALL: Range = Range { base: 0, limit: u64::MAX };

/// `taken`: the places other cards' windows get at this start.
///
/// # Safety
/// `bs` is the firmware's, `pc` and `card` what it showed.
pub unsafe fn map(bs: &BootServices, out: &mut Out, pc: &Pc, card: &Card, taken: &[Range]) -> Result<Map, &'static str> {
    let _ = writeln!(out, "\n== Addresses above 4 GB ==");
    let mut m = Map { used: Ranges::NONE, known: Ranges::NONE, floor: pc.memory_end.max(FOUR_GB), ceiling: 0, amd: None, parts: [ALL; 2], nparts: 1 };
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
    }
    if amd_processor() {
        // SAFETY: an AMD processor: TOP_MEM2, the end of memory above 4 GB.
        m.floor = m.floor.max(unsafe { msr(0xc001_001d) } & 0x0000_ffff_ff80_0000);
        m.amd = amd_range(out, pc, card);
    } else if intel_processor() {
        // TOUUD, the end of memory above 4 GB, of Intel's desktop and laptop processors; on others
        // the register is something else, so it counts only if it can be one.
        let host = pc.functions().iter().find(|d| d.vendor == 0x8086 && d.seg == 0 && d.bus == 0 && d.dev == 0 && d.func == 0);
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
    if m.amd.is_none() && m.known.list().is_empty() {
        return Err("nothing lies above 4 GB on this PC: turn on Above 4G Decoding in the BIOS setup");
    }
    Ok(m)
}

/// AMD's data fabric (function 00:18.0) keeps its MMIO ranges at 0x200 + 0x10 * n: base and limit
/// hold address bits 47:16, the control's bits 0 and 1 say reads and writes go there. Returned: the
/// range that holds something in use above 4 GB already, and only if the ranges hold the card's
/// own window too (so they are read right: later processors keep them elsewhere).
fn amd_range(out: &mut Out, pc: &Pc, card: &Card) -> Option<Range> {
    let fabric = pc.functions().iter().find(|d| d.vendor == 0x1022 && d.seg == 0 && d.bus == 0 && d.dev == 0x18 && d.func == 0)?;
    let id = cfg(fabric.io, 0);
    // SAFETY: an AMD processor.
    let read = |off: u32| unsafe { amd_config(0x18, 0, off) };
    if id.is_none() || read(0) != id {
        let _ = writeln!(out, "AMD routing: not readable ({} and {})", Hex(id), Hex(read(0)));
        return None;
    }
    let mut ranges: Ranges<16> = Ranges::NONE;
    for i in 0..16u32 {
        let at = 0x200 + 0x10 * i;
        let (Some(b), Some(l), Some(c)) = (read(at), read(at + 4), read(at + 8)) else { break };
        let r = Range { base: u64::from(b) << 16, limit: u64::from(l) << 16 | 0xffff };
        if c & 3 == 3 && r.base < r.limit {
            let _ = writeln!(out, "AMD routing {i}: {:#x}-{:#x}", r.base, r.limit);
            ranges.push(r);
        }
    }
    let home = Range { base: card.home(), limit: card.home() + card.own_size - 1 };
    if !ranges.list().iter().any(|r| r.holds(&home)) {
        let _ = writeln!(out, "AMD routing: the card's own window is not in it, so it is not used");
        return None;
    }
    let high = |r: &&Range| {
        r.limit >= FOUR_GB && (pc.roots.list().iter().any(|o| r.holds(o)) || (home.base >= FOUR_GB && r.holds(&home)))
    };
    let found = ranges.list().iter().find(high).copied();
    if found.is_none() {
        let _ = writeln!(out, "AMD routing: no range above 4 GB that is in use");
    }
    found
}

/// The best free place for a window of `1 MB << give` with [`BEHIND`] after it, inside `part` (one of
/// [`Map::parts`]).
pub fn choose(out: &mut Out, m: &Map, card: &Card, give: u32, part: Range) -> Option<u64> {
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
        if !(reach && plain) && told < 4 {
            told += 1;
            let _ = writeln!(out, "{} at {at:#x}: free, but {}", Size(give), if reach { "cached" } else { "not in the firmware's page tables" });
        }
        reach && plain
    };
    let mut found = None;
    if let Some(r) = m.amd {
        // From the top down, away from what the firmware hands out next.
        let mut at = (r.limit + 1).checked_sub(size + BEHIND).map_or(0, |a| a & !(size - 1));
        for _ in 0..256 {
            if good(at, r) {
                found = Some(at);
                break;
            }
            let Some(next) = at.checked_sub(size).filter(|&n| n >= r.base) else { break };
            at = next;
        }
    } else {
        // Beside what is in use already, the card's own place first: the addresses there are passed
        // on, and the firmware told Windows about them.
        let own = (card.window.base >= FOUR_GB).then_some(card.window);
        'all: for r in own.iter().chain(m.known.list()) {
            let start = r.base & !(size - 1);
            for step in 0..=8u64 {
                for at in [start.checked_add(step * size), start.checked_sub(step * size)].into_iter().flatten() {
                    if good(at, part) {
                        found = Some(at);
                        break 'all;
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
