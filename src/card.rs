//! The graphics card: is it one this program knows, how much memory does it have, and are its
//! registers laid out as they must be. Everything here only reads.

use crate::cpu::mapped;
use crate::pc::{Dev, Pc, Range, bars, bridge_window, cfg};
use crate::report::{Hex, Out, Size, mb};
use crate::uefi::*;
use core::fmt::Write;

/// The registers, in the card's configuration space. The route was found by geforce-bar1-resize
/// (noon-at-cgn, MIT): bits 11:7 of `SIZE_OVERRIDE` (an enable bit and a value) make the card's
/// Resizable BAR capability list sizes up to `64 MB << value`; BAR1 is then resized through that
/// capability's own entry.
pub const VENDOR_BLOCK: u32 = 0x600;
pub const VENDOR_HEAD: u32 = 0x604;
/// Bit 11: the override is supported.
pub const SUPPORTED: u32 = 0x60c;
pub const SIZE_OVERRIDE: u32 = 0x610;
/// The Resizable BAR capability, and in it BAR1's entry: the sizes it lists, its control.
pub const REBAR: u32 = 0xbb0;
pub const SIZES: u32 = 0xbbc;
pub const CONTROL: u32 = 0xbc0;

/// Where the card says how much memory it has, in its BAR0 registers (nouveau,
/// `gp102_fb_vidmem_size`): bits 9:4 shifted left by bits 3:0, in MB; bit 30: error correction
/// takes a sixteenth.
const MEMORY: u64 = 0x10_0ce0;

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
    /// `None`: the register made no sense.
    pub memory: Option<u64>,
    /// `SIZE_OVERRIDE`, BAR1's resize control, the command register and BAR1 as the firmware left
    /// them.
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
    pub fn home(&self) -> u64 {
        u64::from(self.hi) << 32 | u64::from(self.lo & 0xffff_fff0)
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers[..self.nmovers]
    }

    /// The window to ask for, as a power of two in MB: the first that holds all of the card's
    /// memory; 8 GB where the card did not say how much it has.
    pub fn wanted(&self) -> u32 {
        wanted(self.memory)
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

/// The family a device id belongs to. All of them are Turing.
pub fn chip(device: u16) -> Option<&'static str> {
    Some(match device {
        0x1e00..=0x1e7f => "TU102 (RTX 2080 Ti, Titan RTX)",
        0x1e80..=0x1eff => "TU104 (RTX 2080, 2070 Super, some 2060)",
        0x1f00..=0x1f7f => "TU106 (RTX 2070, 2060 Super, 2060, some GTX 1650)",
        0x1f80..=0x1fff => "TU117 (GTX 1650, 1630)",
        0x2180..=0x21ff => "TU116 (GTX 1660, 1650 Super)",
        _ => return None,
    })
}

/// The card's memory from its register, if the number is one such a card can have.
pub fn memory_of(v: u32) -> Option<u64> {
    let bytes = u64::from(v >> 4 & 0x3f) << ((v & 0xf) + 20);
    let bytes = if v >> 30 & 1 == 1 { bytes / 16 * 15 } else { bytes };
    // Error values (0xbad.....) and an unstarted card give nonsense.
    (v >> 20 != 0xbad && (1 << 30..=64 << 30).contains(&bytes)).then_some(bytes)
}

fn bar0(io: *mut PciIo, offset: u64) -> Option<u32> {
    let mut v = 0u32;
    // SAFETY: the card's PCI I/O protocol; one dword of its BAR0 registers into `v`.
    let status = unsafe { ((*io).mem_read)(io, WIDTH_U32, 0, offset, 1, (&raw mut v).cast()) };
    (status == 0).then_some(v)
}

/// The card, or why it is left alone.
///
/// # Safety
/// `bs` is the firmware's, `pc` what it showed.
pub unsafe fn find(bs: &BootServices, out: &mut Out, pc: &Pc) -> Result<Card, &'static str> {
    let _ = writeln!(out, "\n== Graphics card ==");
    let mut other = false;
    for d in pc.functions().iter().filter(|d| d.vendor == 0x10de && d.is_display()) {
        let _ = writeln!(out, "NVIDIA {:02x}:{:02x}.{}: {:04x}, {}", d.bus, d.dev, d.func, d.device, chip(d.device).unwrap_or("not an RTX 20 or GTX 16 card"));
        other |= chip(d.device).is_none();
    }
    let mut cards = pc.functions().iter().filter(|d| d.vendor == 0x10de && d.is_display() && chip(d.device).is_some());
    let Some(gpu) = cards.next() else {
        return Err(if other { "the NVIDIA card is not from the RTX 20 or GTX 16 series" } else { "no NVIDIA graphics card was found" });
    };
    if cards.next().is_some() {
        let _ = writeln!(out, "more than one such card: the first is used");
    }
    let g = gpu.io;
    let Some(bridge) = pc.above(gpu) else { return Err("the slot's bridge above the card was not found") };

    let _ = write!(out, "registers:");
    for off in [VENDOR_BLOCK, VENDOR_HEAD, SUPPORTED, SIZE_OVERRIDE, REBAR, SIZES, CONTROL, 0x10, 0x14, 0x18, 0x1c, 0x20, 4] {
        let _ = write!(out, " {off:#x}={}", Hex(cfg(g, off)));
    }
    let raw = bar0(g, MEMORY);
    let memory = raw.and_then(memory_of);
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

    let (Some(vendor), Some(head), Some(supported), Some(stock), Some(rebar), Some(sizes), Some(control)) = (
        cfg(g, VENDOR_BLOCK),
        cfg(g, VENDOR_HEAD),
        cfg(g, SUPPORTED),
        cfg(g, SIZE_OVERRIDE),
        cfg(g, REBAR),
        cfg(g, SIZES),
        cfg(g, CONTROL),
    ) else {
        return Err("the card's registers could not be read");
    };
    let (Some(command), Some(lo), Some(hi)) = (cfg(g, 4), cfg(g, 0x14), cfg(g, 0x18)) else {
        return Err("the card's registers could not be read");
    };
    let [Some(p0), Some(p1), Some(p2)] = pref else { return Err("the slot's window could not be read") };
    // The structure geforce-bar1-resize checks before it writes, and the same here.
    if rebar & 0xffff != 0x15 || control & 7 != 1 {
        return Err("the card has no Resizable BAR entry where this program knows it");
    }
    if vendor & 0xffff != 0xb || head & 0xffff != 1 || supported >> 11 & 1 == 0 {
        return Err("the card does not have the size register this program needs");
    }
    if stock >> 7 & 0x1f != 0 {
        return Err("the card's size register is already in use");
    }
    let Some(window) = bridge_window(bridge.io) else { return Err("the slot has no 64-bit memory window") };
    let mut c = Card {
        gpu: *gpu,
        bridge: *bridge,
        memory,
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
