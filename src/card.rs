//! The graphics cards: is each one this program knows, how much memory does it have, and are its
//! registers laid out as they must be. Everything here only reads.

use crate::cpu::mapped;
use crate::pc::{Dev, Pc, Range, bars, bridge_window, cfg};
use crate::report::{Hex, Out, Size, mb};
use crate::uefi::*;
use core::fmt::Write;

/// Turing's registers, in the card's configuration space. The route was found by
/// geforce-bar1-resize (noon-at-cgn, MIT): bits 11:7 of `SIZE_OVERRIDE` (an enable bit and a
/// value) make the card's Resizable BAR capability list sizes up to `64 MB << value`; BAR1 is then
/// resized through that capability's own entry.
pub const VENDOR_BLOCK: u32 = 0x600;
pub const VENDOR_HEAD: u32 = 0x604;
/// Bit 11: the override is supported.
pub const SUPPORTED: u32 = 0x60c;
pub const SIZE_OVERRIDE: u32 = 0x610;
/// Turing's Resizable BAR capability, and in it BAR1's entry: the sizes it lists, its control.
pub const REBAR: u32 = 0xbb0;
pub const SIZES: u32 = 0xbbc;
pub const CONTROL: u32 = 0xbc0;
/// The Resizable BAR capability's number in the list of extended capabilities (PCI Express).
const REBAR_ID: u32 = 0x15;

/// Where Turing says how much memory it has, in its BAR0 registers (nouveau,
/// `gp102_fb_vidmem_size`): bits 9:4 shifted left by bits 3:0, in MB; bit 30: error correction
/// takes a sixteenth.
const MEMORY: u64 = 0x10_0ce0;
/// Where RTX 30 and newer say it, in MB (nouveau, `ga102_fb_vidmem_size`, for every GA10x, AD10x
/// and GB20x chip).
const MEMORY_MB: u64 = 0x11_83a4;

/// How a card gets its big window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Turing (RTX 20, GTX 16): its capability lists 256 MB at most until `SIZE_OVERRIDE` is set.
    Strap,
    /// RTX 30 and newer: the capability lists the big sizes itself, where the card's own firmware
    /// has Resizable BAR; a board without the setting just never asks for them.
    Native,
}

/// A family of cards: its chip and the cards made from it, and how it gets its window.
#[derive(Clone, Copy)]
pub struct Family {
    pub name: &'static str,
    pub kind: Kind,
}

/// A BAR that moves along with BAR1.
#[derive(Clone, Copy)]
pub struct Mover {
    pub io: *mut PciIo,
    pub handle: Handle,
    pub off: u32,
    pub lo: u32,
    pub hi: u32,
    pub size: u64,
    pub usb: bool,
    /// Set when it moves: the function's command register, and the BAR's new address.
    pub command: u16,
    pub new: u64,
}

impl Mover {
    pub const NONE: Mover =
        Mover { io: core::ptr::null_mut(), handle: core::ptr::null_mut(), off: 0, lo: 0, hi: 0, size: 0, usb: false, command: 0, new: 0 };

    pub fn home(&self) -> u64 {
        u64::from(self.hi) << 32 | u64::from(self.lo & 0xffff_fff0)
    }
}

#[derive(Clone, Copy)]
pub struct Card {
    pub gpu: Dev,
    pub bridge: Dev,
    pub name: &'static str,
    pub kind: Kind,
    /// `None`: the register made no sense.
    pub memory: Option<u64>,
    /// Where BAR1's entry of the Resizable BAR capability is: the sizes it lists, its control.
    pub sizes_at: u32,
    pub control_at: u32,
    /// `SIZE_OVERRIDE` (Turing alone), BAR1's sizes and resize control, the command register and
    /// BAR1 as the firmware left them.
    pub stock: u32,
    pub sizes: u32,
    pub control: u32,
    pub command: u16,
    pub lo: u32,
    pub hi: u32,
    pub own_size: u64,
    /// The bridge's prefetchable window, as registers and as a range.
    pub pref: [u32; 3],
    pub window: Range,
    /// The card's other BARs in that window, the largest first.
    pub movers: [Mover; 8],
    pub nmovers: usize,
}

impl Card {
    pub const NONE: Card = Card {
        gpu: Dev::NONE,
        bridge: Dev::NONE,
        name: "",
        kind: Kind::Strap,
        memory: None,
        sizes_at: 0,
        control_at: 0,
        stock: 0,
        sizes: 0,
        control: 0,
        command: 0,
        lo: 0,
        hi: 0,
        own_size: 0,
        pref: [0; 3],
        window: Range { base: 0, limit: 0 },
        movers: [Mover::NONE; 8],
        nmovers: 0,
    };

    pub fn home(&self) -> u64 {
        u64::from(self.hi) << 32 | u64::from(self.lo & 0xffff_fff0)
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers[..self.nmovers]
    }

    /// The window to ask for, as a power of two in MB: the first that holds all of the card's
    /// memory; 8 GB where a Turing card did not say how much it has. An RTX 30 or newer card gets
    /// only a size its capability lists: the first of them that holds all of its memory, else the
    /// biggest; the biggest too where it did not say.
    pub fn wanted(&self) -> u32 {
        let w = wanted(self.memory);
        if self.kind == Kind::Strap {
            return w;
        }
        let listed = |g: &u32| Card::lists(Some(self.sizes), *g);
        let top = (0..=16).rev().find(listed).unwrap_or(0);
        if self.memory.is_none() { top } else { (w..=16).find(listed).unwrap_or(top) }
    }

    /// Whether the card can be given that size: Turing every size the override arms, the others
    /// only what they list.
    pub fn takes(&self, give: u32) -> bool {
        self.kind == Kind::Strap || Card::lists(Some(self.sizes), give)
    }

    /// Whether the size is offered, with the override armed for it or without it.
    pub fn lists(sizes: Option<u32>, give: u32) -> bool {
        sizes.is_some_and(|s| give < 28 && s >> (give + 4) & 1 == 1)
    }
}

pub fn wanted(memory: Option<u64>) -> u32 {
    let mb = memory.map_or(8192, mb).max(2048);
    mb.next_power_of_two().trailing_zeros().min(16)
}

/// The family a device id belongs to: Turing, which needs the size register, and the families
/// after it, which list the big sizes themselves. The ranges are the chips' own, as the PCI ID
/// database has them; data-centre chips without a screen (GA100, GH100, GB100) are not in it.
pub fn family(device: u16) -> Option<Family> {
    use Kind::{Native, Strap};
    let (name, kind) = match device {
        0x1e00..=0x1e7f => ("TU102 (RTX 2080 Ti, Titan RTX)", Strap),
        0x1e80..=0x1eff => ("TU104 (RTX 2080, 2070 Super, some 2060)", Strap),
        0x1f00..=0x1f7f => ("TU106 (RTX 2070, 2060 Super, 2060, some GTX 1650)", Strap),
        0x1f80..=0x1fff => ("TU117 (GTX 1650, 1630)", Strap),
        0x2180..=0x21ff => ("TU116 (GTX 1660, 1650 Super)", Strap),
        0x2200..=0x223f => ("GA102 (RTX 3080, 3080 Ti, 3090, 3090 Ti)", Native),
        0x2400..=0x247f => ("GA103 (RTX 3060 Ti, laptop 3080 Ti)", Native),
        0x2480..=0x24ff => ("GA104 (RTX 3070, 3070 Ti, 3060 Ti, some 3060)", Native),
        0x2500..=0x257f => ("GA106 (RTX 3060, some 3050)", Native),
        0x2580..=0x25ff => ("GA107 (RTX 3050)", Native),
        0x2680..=0x26ff => ("AD102 (RTX 4090)", Native),
        0x2700..=0x277f => ("AD103 (RTX 4080, 4070 Ti Super)", Native),
        0x2780..=0x27ff => ("AD104 (RTX 4070, 4070 Super, 4070 Ti)", Native),
        0x2800..=0x287f => ("AD106 (RTX 4060 Ti, some 4060)", Native),
        0x2880..=0x28ff => ("AD107 (RTX 4060, laptop 4050)", Native),
        0x2b80..=0x2bff => ("GB202 (RTX 5090)", Native),
        0x2c00..=0x2c7f => ("GB203 (RTX 5080, 5070 Ti)", Native),
        0x2d00..=0x2d7f => ("GB206 (RTX 5060 Ti, 5060)", Native),
        0x2d80..=0x2dff => ("GB207 (RTX 5050)", Native),
        0x2f00..=0x2f7f => ("GB205 (RTX 5070)", Native),
        _ => return None,
    };
    Some(Family { name, kind })
}

/// Turing's memory from its register, if the number is one such a card can have.
pub fn memory_of(v: u32) -> Option<u64> {
    let bytes = u64::from(v >> 4 & 0x3f) << ((v & 0xf) + 20);
    let bytes = if v >> 30 & 1 == 1 { bytes / 16 * 15 } else { bytes };
    // Error values (0xbad.....) and an unstarted card give nonsense.
    (v >> 20 != 0xbad && (1 << 30..=64 << 30).contains(&bytes)).then_some(bytes)
}

/// The memory of an RTX 30 or newer card from its register, in MB, if the number is one such a
/// card can have (error values, 0xbad....., are far bigger).
pub fn memory_mb_of(v: u32) -> Option<u64> {
    (1024..=131_072).contains(&v).then(|| u64::from(v) << 20)
}

/// Where the extended capability `id` is, following the list from 0x100.
fn capability(io: *mut PciIo, id: u32) -> Option<u32> {
    let mut at = 0x100;
    for _ in 0..64 {
        let head = cfg(io, at)?;
        if head == 0 || head == 0xffff_ffff {
            return None;
        }
        if head & 0xffff == id {
            return Some(at);
        }
        at = head >> 20 & 0xffc;
        if at < 0x100 {
            return None;
        }
    }
    None
}

/// BAR1's entry in the Resizable BAR capability at `rebar`: where its sizes and its control are.
/// The first entry's control says how many entries there are (bits 7:5); each control names its
/// BAR (bits 2:0).
fn bar1_entry(io: *mut PciIo, rebar: u32) -> Option<(u32, u32)> {
    let count = (cfg(io, rebar + 8)? >> 5 & 7).clamp(1, 6);
    (0..count).map(|i| rebar + 4 + 8 * i).find(|&at| cfg(io, at + 4).is_some_and(|c| c & 7 == 1)).map(|at| (at, at + 4))
}

fn bar0(io: *mut PciIo, offset: u64) -> Option<u32> {
    let mut v = 0u32;
    // SAFETY: the card's PCI I/O protocol; one dword of its BAR0 registers into `v`.
    let status = unsafe { ((*io).mem_read)(io, WIDTH_U32, 0, offset, 1, (&raw mut v).cast()) };
    (status == 0).then_some(v)
}

/// What a card says of itself when it is left alone because its capability lists no big size.
pub const SMALL: &str = "the card itself offers no window bigger than 256 MB (its own firmware has no Resizable BAR); this program never changes the card";

/// The most cards that get a window at one start.
pub const MAX: usize = 4;

/// The cards that get a window, and the others with why each is left alone.
pub struct Found {
    cards: [Card; MAX],
    n: usize,
    alone: [Alone; MAX],
    m: usize,
}

/// A card left alone: its family's name, and why.
pub type Alone = (&'static str, &'static str);

impl Found {
    pub const NONE: Found = Found { cards: [Card::NONE; MAX], n: 0, alone: [("", ""); MAX], m: 0 };

    pub fn cards(&self) -> &[Card] {
        &self.cards[..self.n]
    }

    pub fn alone(&self) -> &[Alone] {
        &self.alone[..self.m]
    }

    pub fn leave(&mut self, name: &'static str, why: &'static str) {
        if self.m < MAX {
            self.alone[self.m] = (name, why);
            self.m += 1;
        }
    }
}

/// Every card this program knows, each with its window or why it is left alone; an error only if
/// none of them gets one: then why the first is left alone.
///
/// # Safety
/// `bs` is the firmware's, `pc` what it showed.
pub unsafe fn find(bs: &BootServices, out: &mut Out, pc: &Pc) -> Result<Found, &'static str> {
    let _ = writeln!(out, "\n== Graphics card ==");
    let mut unknown = false;
    for d in pc.functions().iter().filter(|d| d.vendor == 0x10de && d.is_display()) {
        let f = family(d.device);
        let _ = writeln!(out, "NVIDIA {:02x}:{:02x}.{}: {:04x}, {}", d.bus, d.dev, d.func, d.device, f.map_or("not from the GTX 16 or the RTX 20 to 50 series", |f| f.name));
        unknown |= f.is_none();
    }
    let known = || pc.functions().iter().filter(|d| d.vendor == 0x10de && d.is_display()).filter_map(|d| Some((d, family(d.device)?)));
    let total = known().count();
    if total == 0 {
        return Err(if unknown { "the NVIDIA card is not from a series this program knows (GTX 16, RTX 20 to 50)" } else { "no NVIDIA graphics card was found" });
    }
    let mut found = Found::NONE;
    let mut first = None;
    for (k, (gpu, fam)) in known().enumerate() {
        if total > 1 {
            let _ = writeln!(out, "\ncard {} of {total}: {:02x}:{:02x}.{}", k + 1, gpu.bus, gpu.dev, gpu.func);
        }
        let got = if found.n == MAX {
            Err("more cards than this program opens at one start")
        } else {
            // SAFETY: as the caller says.
            unsafe { one(bs, out, pc, gpu, fam) }
        };
        // Two cards under one slot's window cannot both move: the second is left alone.
        let got = got.and_then(|c| if found.cards().iter().any(|o| o.bridge.io == c.bridge.io) { Err("it shares its slot with another card") } else { Ok(c) });
        match got {
            Ok(c) => {
                found.cards[found.n] = c;
                found.n += 1;
            }
            Err(why) => {
                if total > 1 {
                    let _ = writeln!(out, "left alone: {why}");
                }
                first.get_or_insert(why);
                found.leave(fam.name, why);
            }
        }
    }
    match first {
        Some(why) if found.n == 0 => Err(why),
        _ => Ok(found),
    }
}

/// One card, or why it is left alone.
///
/// # Safety
/// As for [`find`]; `gpu` one of its functions, of the family `fam`.
unsafe fn one(bs: &BootServices, out: &mut Out, pc: &Pc, gpu: &Dev, fam: Family) -> Result<Card, &'static str> {
    let g = gpu.io;
    let Some(bridge) = pc.above(gpu) else { return Err("the slot's bridge above the card was not found") };

    // Turing's registers where geforce-bar1-resize found them; the capability of the cards after
    // it wherever their list of capabilities has it.
    let rebar = match fam.kind {
        Kind::Strap => Some(REBAR),
        Kind::Native => capability(g, REBAR_ID),
    };
    let entry = match fam.kind {
        Kind::Strap => Some((SIZES, CONTROL)),
        Kind::Native => rebar.and_then(|r| bar1_entry(g, r)),
    };
    let _ = write!(out, "registers:");
    let mut shown = [0u32; 16];
    let mut n = 0;
    match (fam.kind, rebar) {
        (Kind::Strap, _) => {
            for off in [VENDOR_BLOCK, VENDOR_HEAD, SUPPORTED, SIZE_OVERRIDE, REBAR, SIZES, CONTROL] {
                shown[n] = off;
                n += 1;
            }
        }
        (Kind::Native, Some(r)) => {
            let count = cfg(g, r + 8).map_or(1, |c| (c >> 5 & 7).clamp(1, 6));
            for k in 0..1 + 2 * count {
                shown[n] = r + 4 * k;
                n += 1;
            }
        }
        (Kind::Native, None) => {}
    }
    for off in shown[..n].iter().copied().chain([0x10, 0x14, 0x18, 0x1c, 0x20, 4]) {
        let _ = write!(out, " {off:#x}={}", Hex(cfg(g, off)));
    }
    let raw = bar0(g, if fam.kind == Kind::Strap { MEMORY } else { MEMORY_MB });
    let memory = raw.and_then(if fam.kind == Kind::Strap { memory_of } else { memory_mb_of });
    let _ = writeln!(out, "\nthe card's memory: {} MB (register {})", memory.map_or(0, mb), Hex(raw));
    let pref = [cfg(bridge.io, 0x24), cfg(bridge.io, 0x28), cfg(bridge.io, 0x2c)];
    let _ = writeln!(
        out,
        "the slot: bridge {:02x}:{:02x}.{} ({:04x}:{:04x}), window {} {} {}, control {}",
        bridge.bus,
        bridge.dev,
        bridge.func,
        bridge.vendor,
        bridge.device,
        Hex(pref[0]),
        Hex(pref[1]),
        Hex(pref[2]),
        Hex(cfg(bridge.io, 0x3c))
    );
    if pc.above(bridge).is_some() {
        return Err("the card sits behind a second bridge (a chipset slot, a riser with a switch, an external box); only a slot wired to the processor works so far");
    }

    let Some((sizes_at, control_at)) = entry else {
        return Err("the card has no Resizable BAR entry for its big window");
    };
    let (Some(rebar), Some(sizes), Some(control)) = (rebar.and_then(|r| cfg(g, r)), cfg(g, sizes_at), cfg(g, control_at)) else {
        return Err("the card's registers could not be read");
    };
    let (Some(command), Some(lo), Some(hi)) = (cfg(g, 4), cfg(g, 0x14), cfg(g, 0x18)) else {
        return Err("the card's registers could not be read");
    };
    let [Some(p0), Some(p1), Some(p2)] = pref else { return Err("the slot's window could not be read") };
    let mut stock = 0;
    if fam.kind == Kind::Strap {
        let (Some(vendor), Some(head), Some(supported), Some(s)) = (cfg(g, VENDOR_BLOCK), cfg(g, VENDOR_HEAD), cfg(g, SUPPORTED), cfg(g, SIZE_OVERRIDE)) else {
            return Err("the card's registers could not be read");
        };
        // The structure geforce-bar1-resize checks before it writes, and the same here.
        if rebar & 0xffff != REBAR_ID || control & 7 != 1 {
            return Err("the card has no Resizable BAR entry where this program knows it");
        }
        if vendor & 0xffff != 0xb || head & 0xffff != 1 || supported >> 11 & 1 == 0 {
            return Err("the card does not have the size register this program needs");
        }
        if s >> 7 & 0x1f != 0 {
            return Err("the card's size register is already in use");
        }
        stock = s;
    } else if !(9..28).any(|g| Card::lists(Some(sizes), g)) {
        // Early RTX 30 cards whose firmware came before Resizable BAR: nothing to ask for.
        return Err(SMALL);
    }
    let Some(window) = bridge_window(bridge.io) else { return Err("the slot has no 64-bit memory window") };
    let mut c = Card {
        gpu: *gpu,
        bridge: *bridge,
        name: fam.name,
        kind: fam.kind,
        memory,
        sizes_at,
        control_at,
        stock,
        sizes,
        control,
        command: command as u16,
        lo,
        hi,
        own_size: (1 << 20) << (control >> 8 & 0x3f),
        pref: [p0, p1, p2],
        window,
        movers: [Mover::NONE; 8],
        nmovers: 0,
    };
    let home = Range { base: c.home(), limit: c.home().wrapping_add(c.own_size).wrapping_sub(1) };
    if command & 2 == 0 || lo & 7 != 4 || home.base == 0 || !window.holds(&home) {
        return Err("the card's window is not where the slot's window is");
    }
    if c.own_size >= (1 << 20) << c.wanted() {
        return Err("the card already has a window as big as its memory: Resizable BAR is on already");
    }
    if c.own_size * 4 > (1 << 20) << c.wanted() {
        return Err("the card already has a big window, more than a quarter of its memory: Resizable BAR is on already");
    }
    if !mapped(home.base) {
        return Err("the firmware does not reach the card's window where it is");
    }

    // The other BARs of the card in the slot's window.
    for d in pc.functions().iter().filter(|d| d.seg == gpu.seg && d.bus == gpu.bus) {
        // SAFETY: as the caller says.
        unsafe { others(bs, d, &mut c)? };
    }
    let n = c.nmovers;
    c.movers[..n].sort_unstable_by(|a, b| b.size.cmp(&a.size));
    let _ = writeln!(
        out,
        "BAR1 {} at {:#x} in the slot's window {:#x}-{:#x}; {} other BARs there",
        Size(control >> 8 & 0x3f),
        c.home(),
        window.base,
        window.limit,
        c.nmovers
    );
    for m in c.movers() {
        let _ = writeln!(out, "  {} KB at {:#x}{}", m.size >> 10, m.home(), if m.usb { " (USB)" } else { "" });
    }
    Ok(c)
}

/// The prefetchable BARs of `d` but BAR1 of the card into `c.movers`, with the sizes the firmware
/// knows: nothing is written to find them.
///
/// # Safety
/// `bs` is the firmware's; `d.io` its PCI I/O protocol.
unsafe fn others(bs: &BootServices, d: &Dev, c: &mut Card) -> Result<(), &'static str> {
    const STAYS: &str = "another part of the card lies in the same window and cannot move";
    let mut off = 0x10u32;
    while off <= 0x24 {
        let Some(lo) = cfg(d.io, off) else { return Err("a function of the card could not be read") };
        let wide = lo & 7 == 4;
        let hi = if wide { cfg(d.io, off + 4).unwrap_or(0) } else { 0 };
        let mut m = Mover { io: d.io, handle: d.handle, off, lo, hi, usb: d.is_usb(), ..Mover::NONE };
        let home = m.home();
        let at = Range { base: home, limit: home };
        if lo & 1 == 0 && home != 0 && home != c.home() && c.window.holds(&at) {
            // SAFETY: as the caller says.
            unsafe {
                bars(bs, d.io, |_, w| {
                    if w.min == home {
                        m.size = w.len;
                    }
                });
            }
            if !wide || !m.size.is_power_of_two() || m.size > 64 << 20 || c.nmovers == c.movers.len() || !mapped(home) {
                return Err(STAYS);
            }
            c.movers[c.nmovers] = m;
            c.nmovers += 1;
        }
        off += if wide { 8 } else { 4 };
    }
    Ok(())
}
