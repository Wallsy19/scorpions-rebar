//! The graphics cards: is each one this program knows, how much memory does it have, and are its
//! registers laid out as they must be. Everything here only reads.

use crate::cpu::mapped;
use crate::pc::{Dev, FOUR_GB, Pc, Range, bars, bridge_window, cfg};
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

/// Where AMD's cards say how much memory they have, in MB (Linux's amdgpu, `CONFIG_MEMSIZE`), in the
/// registers behind BAR5: Polaris, and everything after it.
const MEMORY_POLARIS: u64 = 0x5428;
const MEMORY_RADEON: u64 = 0x378c;
/// The BAR of AMD's registers.
const REGISTERS: u32 = 0x24;

/// The two bridges that AMD's cards from Vega on carry themselves, between the slot and the chip:
/// the one at the slot, the one at the chip (device ids; the vendor is AMD, under one of its two
/// numbers). Navi's are the same on all of its cards (Linux, drivers/pci/quirks.c); then Vega 10's
/// and Vega 20's.
const ON_CARD: [(u16, u16); 3] = [(0x1478, 0x1479), (0x1470, 0x1471), (0x14a0, 0x14a1)];

/// How a card gets its big window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Turing (RTX 20, GTX 16): its capability lists 256 MB at most until `SIZE_OVERRIDE` is set.
    Strap,
    /// RTX 30 and newer: the capability lists the big sizes itself, where the card's own firmware
    /// has Resizable BAR; a board without the setting just never asks for them.
    Native,
    /// AMD's RX 400 and 500: the capability lists the big sizes, and the chip sits right in the
    /// slot. AMD's Windows driver uses the window only after a setting of its own.
    Polaris,
    /// AMD's RX Vega and Radeon VII: as Polaris, but behind two bridges on the card.
    Vega,
    /// AMD's RX 5000 and newer: behind two bridges as well; AMD's driver uses the window by itself.
    Navi,
}

impl Kind {
    /// The BAR through which the card's memory is seen: where it is in the configuration space, and
    /// its number. BAR1 on NVIDIA's cards, BAR0 on AMD's.
    pub fn bar(self) -> (u32, u32) {
        match self {
            Kind::Strap | Kind::Native => (0x14, 1),
            Kind::Polaris | Kind::Vega | Kind::Navi => (0x10, 0),
        }
    }

    /// The BAR of the registers where the card says how much memory it has, and where in it.
    fn memory_at(self) -> (u32, u64) {
        match self {
            Kind::Strap => (0x10, MEMORY),
            Kind::Native => (0x10, MEMORY_MB),
            Kind::Polaris => (REGISTERS, MEMORY_POLARIS),
            Kind::Vega | Kind::Navi => (REGISTERS, MEMORY_RADEON),
        }
    }

    /// The memory from what that register says.
    fn memory(self, v: u32) -> Option<u64> {
        match self {
            Kind::Strap => memory_of(v),
            // Some of these cards have garbage in the upper half (amdgpu, `gmc_v8_0_mc_init`).
            Kind::Polaris if v != u32::MAX && v & 0xffff != 0 => memory_mb_of(v & 0xffff),
            _ => memory_mb_of(v),
        }
    }

    /// Whether AMD's Windows driver leaves the window unused until a setting of its own is changed in
    /// Windows.
    pub fn needs_setting(self) -> bool {
        matches!(self, Kind::Polaris | Kind::Vega)
    }

    /// Whether AMD's Windows driver breaks with a window of exactly 4 GB: DirectX then does not
    /// start on the cards it has no Resizable BAR for (ReBarUEFI's users found it); 2 GB works.
    fn not_4_gb(self) -> bool {
        matches!(self, Kind::Polaris | Kind::Vega)
    }
}

/// A family of cards: its chip and the cards made from it, and how it gets its window.
#[derive(Clone, Copy)]
pub struct Family {
    pub name: &'static str,
    pub kind: Kind,
}

/// A bridge above the card: the slot's, or one of the card's own.
#[derive(Clone, Copy)]
pub struct Port {
    pub dev: Dev,
    /// Its prefetchable window as the firmware left it, as registers and as a range.
    pub pref: [u32; 3],
    pub window: Range,
}

impl Port {
    const NONE: Port = Port { dev: Dev::NONE, pref: [0; 3], window: Range { base: 0, limit: 0 } };
}

/// The slot's bridge and the two a card can carry itself.
pub const PORTS: usize = 3;

/// A BAR that moves along with the big window's.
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
    /// The bridges above it, the slot's first.
    ports: [Port; PORTS],
    nports: usize,
    pub name: &'static str,
    pub kind: Kind,
    /// `None`: the register made no sense.
    pub memory: Option<u64>,
    /// Where the big window's entry of the Resizable BAR capability is: the sizes it lists, its
    /// control.
    pub sizes_at: u32,
    pub control_at: u32,
    /// `SIZE_OVERRIDE` (Turing alone), the big window's sizes and resize control, the command
    /// register and the window's BAR as the firmware left them.
    pub stock: u32,
    pub sizes: u32,
    pub control: u32,
    pub command: u16,
    pub lo: u32,
    pub hi: u32,
    pub own_size: u64,
    /// The slot's prefetchable window.
    pub window: Range,
    /// The card's other BARs in that window, the largest first.
    pub movers: [Mover; 8],
    pub nmovers: usize,
}

impl Card {
    pub const NONE: Card = Card {
        gpu: Dev::NONE,
        ports: [Port::NONE; PORTS],
        nports: 0,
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

    pub fn ports(&self) -> &[Port] {
        &self.ports[..self.nports]
    }

    /// Whether `io` is one of the bridges above the card.
    pub fn is_port(&self, io: *mut PciIo) -> bool {
        self.ports().iter().any(|p| p.dev.io == io)
    }

    /// The window to ask for, as a power of two in MB: the first that holds all of the card's
    /// memory; 8 GB where a Turing card did not say how much it has. Every other card gets only a
    /// size its capability lists: the first of them that holds all of its memory, else the
    /// biggest; the biggest too where it did not say. 2 GB instead of 4 where AMD's driver needs it.
    pub fn wanted(&self) -> u32 {
        let w = wanted(self.memory);
        if self.kind == Kind::Strap {
            return w;
        }
        let listed = |g: &u32| Card::lists(Some(self.sizes), *g);
        let top = (0..=16).rev().find(listed).unwrap_or(0);
        let first = if self.memory.is_none() { top } else { (w..=16).find(listed).unwrap_or(top) };
        if first == 12 && self.kind.not_4_gb() { 11 } else { first }
    }

    /// Whether the card can be given that size: Turing every size the override arms, the others
    /// only what they list.
    pub fn takes(&self, give: u32) -> bool {
        self.kind == Kind::Strap || Card::lists(Some(self.sizes), give)
    }

    /// Some RX 5600 XT list 1 GB at most, though they have 6 (Linux, `pci_rebar_get_possible_sizes`).
    /// Linux gives them 8 GB all the same; Windows then does not wake from sleep, and with 1 GB it does
    /// (ReBarUEFI's users found it). So they get what they list, and the screen says why.
    pub fn sleeps_with_1_gb(&self) -> bool {
        (self.gpu.vendor, self.gpu.device) == (AMD, 0x731f) && self.sizes >> 4 == 0x700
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

/// The family a card belongs to, by its vendor and device id.
pub fn family(vendor: u16, device: u16) -> Option<Family> {
    match vendor {
        NVIDIA => geforce(device),
        AMD => radeon(device),
        _ => None,
    }
}

const NVIDIA: u16 = 0x10de;
const AMD: u16 = 0x1002;

/// AMD's cards from the RX 400 series on, which all list the big sizes themselves. The ranges are the
/// chips' own, as the PCI ID database has them; graphics inside a processor is not in it (it has no
/// memory of its own), nor are chips that only a laptop or a Mac had.
fn radeon(device: u16) -> Option<Family> {
    use Kind::{Navi, Polaris, Vega};
    let (name, kind) = match device {
        0x67c0..=0x67df | 0x6fdf => ("Polaris 10 (RX 470, 480, 570, 580, 590)", Polaris),
        0x67e0..=0x67ff => ("Polaris 11 (RX 460, 560, some 550)", Polaris),
        0x6980..=0x699f => ("Polaris 12 (RX 550, 540)", Polaris),
        0x6860..=0x687f => ("Vega 10 (RX Vega 56, 64)", Vega),
        0x66a0..=0x66af => ("Vega 20 (Radeon VII)", Vega),
        0x7310..=0x731f => ("Navi 10 (RX 5700, 5700 XT, 5600 XT)", Navi),
        0x7340..=0x734f => ("Navi 14 (RX 5500, 5500 XT)", Navi),
        0x73a0..=0x73bf => ("Navi 21 (RX 6800, 6800 XT, 6900 XT, 6950 XT)", Navi),
        0x73c0..=0x73df => ("Navi 22 (RX 6700, 6700 XT, 6750 XT)", Navi),
        0x73f0 | 0x7480..=0x749f => ("Navi 33 (RX 7600, 7600 XT)", Navi),
        0x73e0..=0x73ff => ("Navi 23 (RX 6600, 6600 XT, 6650 XT)", Navi),
        0x7420..=0x743f => ("Navi 24 (RX 6400, 6500 XT)", Navi),
        0x7440..=0x745f => ("Navi 31 (RX 7900 XTX, 7900 XT, 7900 GRE)", Navi),
        0x7460..=0x747f => ("Navi 32 (RX 7800 XT, 7700 XT)", Navi),
        0x7550..=0x755f => ("Navi 48 (RX 9070 XT, 9070)", Navi),
        0x7590..=0x759f => ("Navi 44 (RX 9060 XT)", Navi),
        _ => return None,
    };
    Some(Family { name, kind })
}

/// NVIDIA's: Turing, which needs the size register, and the families after it, which list the big
/// sizes themselves. The ranges are the chips' own, as the PCI ID database has them; data-centre
/// chips without a screen (GA100, GH100, GB100) are not in it.
fn geforce(device: u16) -> Option<Family> {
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

/// The memory of any other card from its register, in MB, if the number is one such a card can have
/// (NVIDIA's error values, 0xbad....., are far bigger).
pub fn memory_mb_of(v: u32) -> Option<u64> {
    (1024..=131_072).contains(&v).then(|| u64::from(v) << 20)
}

/// Where the extended capability `id` is, following the list from 0x100.
fn capability(gpu: &Dev, id: u32) -> Option<u32> {
    let mut at = 0x100;
    for _ in 0..64 {
        let head = gpu.read(at)?;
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

/// The entry of the BAR `number` in the Resizable BAR capability at `rebar`: where its sizes and its
/// control are. The first entry's control says how many entries there are (bits 7:5); each control
/// names its BAR (bits 2:0).
fn entry_of(gpu: &Dev, rebar: u32, number: u32) -> Option<(u32, u32)> {
    let count = (gpu.read(rebar + 8)? >> 5 & 7).clamp(1, 6);
    (0..count).map(|i| rebar + 4 + 8 * i).find(|&at| gpu.read(at + 4).is_some_and(|c| c & 7 == number)).map(|at| (at, at + 4))
}

/// A dword of the card's registers: `offset` in the BAR that is at `bar` in the configuration space.
///
/// # Safety
/// `bs` is the firmware's, `io` the card's PCI I/O protocol.
unsafe fn register(bs: &BootServices, io: *mut PciIo, bar: u32, offset: u64) -> Option<u32> {
    // The firmware counts the BARs its own way (a 64-bit one as one or as two): it is found by its
    // address. The first is always the first.
    let mut number = (bar == 0x10).then_some(0);
    if number.is_none() {
        let home = u64::from(cfg(io, bar)? & 0xffff_fff0);
        // SAFETY: as the caller says.
        unsafe {
            bars(bs, io, |n, w| {
                if home != 0 && w.min == home && offset + 4 <= w.len {
                    number = Some(n);
                }
            });
        }
    }
    let mut v = 0u32;
    // SAFETY: the card's PCI I/O protocol; one dword of its registers into `v`.
    let status = unsafe { ((*io).mem_read)(io, WIDTH_U32, number?, offset, 1, (&raw mut v).cast()) };
    (status == 0).then_some(v)
}

const SECOND: &str = "the card sits behind a second bridge (a chipset slot, a riser with a switch, an external box); only a slot wired to the processor works so far";
const ELSEWHERE: &str = "the card's window is not where the slot's window is";
const STAYS: &str = "another part of the card lies in the same window and cannot move";

/// The bridges above the card, the slot's first. AMD's cards from Vega on carry two themselves: they
/// count only if they are the ones known to be on such cards, with nothing else on their buses.
fn above(pc: &Pc, gpu: &Dev, kind: Kind) -> Result<([Dev; PORTS], usize), &'static str> {
    let Some(bridge) = pc.above(gpu) else { return Err("the slot's bridge above the card was not found") };
    let Some(up) = pc.above(bridge) else { return Ok(([*bridge, Dev::NONE, Dev::NONE], 1)) };
    let amd = [up, bridge].iter().all(|d| matches!(d.vendor, AMD | 0x1022));
    let on_card = matches!(kind, Kind::Vega | Kind::Navi) && amd && ON_CARD.contains(&(up.device, bridge.device));
    let alone = |b: &Dev| pc.functions().iter().filter(|d| d.seg == b.seg && d.bus == b.bus).count() == 1;
    match pc.above(up) {
        Some(slot) if on_card && alone(up) && alone(bridge) && pc.above(slot).is_none() => Ok(([*slot, *up, *bridge], 3)),
        _ => Err(SECOND),
    }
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
    let graphics = || pc.functions().iter().filter(|d| matches!(d.vendor, NVIDIA | AMD) && d.is_display());
    for d in graphics() {
        let f = family(d.vendor, d.device);
        let maker = if d.vendor == AMD { "AMD" } else { "NVIDIA" };
        let _ = writeln!(out, "{maker} {:02x}:{:02x}.{}: {:04x}, {}", d.bus, d.dev, d.func, d.device, f.map_or("not from a series this program knows", |f| f.name));
        unknown |= f.is_none();
    }
    let known = || graphics().filter_map(|d| Some((d, family(d.vendor, d.device)?)));
    let total = known().count();
    if total == 0 {
        return Err(if unknown {
            "the graphics card is not from a series this program knows (GTX 16, RTX 20 to 50, RX 400 to 9000)"
        } else {
            "no NVIDIA or AMD graphics card was found"
        });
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
        let got = got.and_then(|c| if found.cards().iter().any(|o| o.ports[0].dev.io == c.ports[0].dev.io) { Err("it shares its slot with another card") } else { Ok(c) });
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
    let bridges = above(pc, gpu, fam.kind);
    let mut gpu = *gpu;
    // Some old firmware does not show the registers from 0x100 on: they are read where the
    // processor has them in memory (ReBarLab found this on an Intel H61 board).
    if gpu.read(0x100).is_none_or(|v| v == u32::MAX) {
        gpu.far = pc.far(&gpu);
        let _ = writeln!(out, "the firmware does not show the card's registers from 0x100 on; read in memory instead: {}", if gpu.far == 0 { "not possible" } else { "yes" });
    }
    let g = &gpu;
    let (bar, number) = fam.kind.bar();

    // Turing's registers where geforce-bar1-resize found them; the capability of every other card
    // wherever its list of capabilities has it.
    let strap = fam.kind == Kind::Strap;
    let rebar = if strap { Some(REBAR) } else { capability(g, REBAR_ID) };
    let entry = if strap { Some((SIZES, CONTROL)) } else { rebar.and_then(|r| entry_of(g, r, number)) };
    let _ = write!(out, "registers:");
    let mut shown = [0u32; 16];
    let mut n = 0;
    if strap {
        for off in [VENDOR_BLOCK, VENDOR_HEAD, SUPPORTED, SIZE_OVERRIDE, REBAR, SIZES, CONTROL] {
            shown[n] = off;
            n += 1;
        }
    } else if let Some(r) = rebar {
        let count = g.read(r + 8).map_or(1, |c| (c >> 5 & 7).clamp(1, 6));
        for k in 0..1 + 2 * count {
            shown[n] = r + 4 * k;
            n += 1;
        }
    }
    for off in shown[..n].iter().copied().chain([0x10, 0x14, 0x18, 0x1c, 0x20, 0x24, 4]) {
        let _ = write!(out, " {off:#x}={}", Hex(g.read(off)));
    }
    let (registers, at) = fam.kind.memory_at();
    // SAFETY: as the caller says.
    let raw = unsafe { register(bs, g.io, registers, at) };
    let memory = raw.and_then(|v| fam.kind.memory(v));
    let _ = writeln!(out, "\nthe card's memory: {} MB (register {})", memory.map_or(0, mb), Hex(raw));
    let (bridges, nports) = bridges?;
    let mut ports = [Port::NONE; PORTS];
    for (k, (p, d)) in ports.iter_mut().zip(&bridges[..nports]).enumerate() {
        let pref = [cfg(d.io, 0x24), cfg(d.io, 0x28), cfg(d.io, 0x2c)];
        let _ = writeln!(
            out,
            "{}: bridge {:02x}:{:02x}.{} ({:04x}:{:04x}), window {} {} {}, control {}",
            if k == 0 { "the slot" } else { "on the card" },
            d.bus,
            d.dev,
            d.func,
            d.vendor,
            d.device,
            Hex(pref[0]),
            Hex(pref[1]),
            Hex(pref[2]),
            Hex(cfg(d.io, 0x3c))
        );
        let [Some(p0), Some(p1), Some(p2)] = pref else { return Err("the slot's window could not be read") };
        *p = Port { dev: *d, pref: [p0, p1, p2], window: Range::default() };
    }

    let Some((sizes_at, control_at)) = entry else {
        return Err("the card has no Resizable BAR entry for its big window");
    };
    let (Some(rebar), Some(sizes), Some(control)) = (rebar.and_then(|r| g.read(r)), g.read(sizes_at), g.read(control_at)) else {
        return Err("the card's registers could not be read");
    };
    let (Some(command), Some(lo), Some(hi)) = (g.read(4), g.read(bar), g.read(bar + 4)) else {
        return Err("the card's registers could not be read");
    };
    let mut stock = 0;
    if strap {
        let (Some(vendor), Some(head), Some(supported), Some(s)) = (g.read(VENDOR_BLOCK), g.read(VENDOR_HEAD), g.read(SUPPORTED), g.read(SIZE_OVERRIDE)) else {
            return Err("the card's registers could not be read");
        };
        // The structure geforce-bar1-resize checks before it writes, and the same here.
        if rebar & 0xffff != REBAR_ID || control & 7 != number {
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
    for p in &mut ports[..nports] {
        p.window = bridge_window(p.dev.io).ok_or("the slot has no 64-bit memory window")?;
    }
    let window = ports[0].window;
    let mut c = Card {
        gpu,
        ports,
        nports,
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
        window,
        movers: [Mover::NONE; 8],
        nmovers: 0,
    };
    let home = Range { base: c.home(), limit: c.home().wrapping_add(c.own_size).wrapping_sub(1) };
    if command & 2 == 0 || lo & 7 != 4 || home.base == 0 || !c.ports().iter().all(|p| p.window.holds(&home)) {
        return Err(ELSEWHERE);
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

    // The bridges on the card have registers of their own, below 4 GB: they stay, so none may lie in
    // the window. Read from their BARs: the firmware's list has a bridge's window among them.
    for p in &c.ports()[1..] {
        let (Some(lo), Some(hi)) = (cfg(p.dev.io, 0x10), cfg(p.dev.io, 0x14)) else {
            return Err("a bridge on the card could not be read");
        };
        let wide = lo & 7 == 4;
        let first = if wide { u64::from(hi) << 32 } else { 0 } | u64::from(lo & 0xffff_fff0);
        let second = if wide { 0 } else { u64::from(hi & 0xffff_fff0) };
        if [first, second].iter().any(|&at| at >= FOUR_GB || at != 0 && window.holds(&Range { base: at, limit: at })) {
            return Err(STAYS);
        }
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
        "BAR{number} {} at {:#x} in the slot's window {:#x}-{:#x}; {} other BARs there",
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

/// The prefetchable BARs of `d` but the card's big window into `c.movers`, with the sizes the firmware
/// knows: nothing is written to find them.
///
/// # Safety
/// `bs` is the firmware's; `d.io` its PCI I/O protocol.
unsafe fn others(bs: &BootServices, d: &Dev, c: &mut Card) -> Result<(), &'static str> {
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
            let inside = c.ports().iter().all(|p| p.window.holds(&at));
            if !wide || !inside || !m.size.is_power_of_two() || m.size > 64 << 20 || c.nmovers == c.movers.len() || !mapped(home) {
                return Err(STAYS);
            }
            c.movers[c.nmovers] = m;
            c.nmovers += 1;
        }
        off += if wide { 8 } else { 4 };
    }
    Ok(())
}
