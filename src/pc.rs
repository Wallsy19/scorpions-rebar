//! The PC as the firmware shows it: the root bridges, every PCI function, and what lies above 4 GB.
//! Everything here only reads.

use crate::cpu::{config_peek, config_poke, mapped};
use crate::entries::{Entry, Map};
use crate::report::{Hex, Out, mb};
use crate::uefi::*;
use core::ffi::c_void;
use core::fmt::Write;
use core::ptr::{null_mut, read_unaligned};

pub const FOUR_GB: u64 = 1 << 32;

/// Addresses from `base` to `limit`, both included.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Range {
    pub base: u64,
    pub limit: u64,
}

impl Range {
    pub fn meets(&self, o: &Range) -> bool {
        self.base <= o.limit && o.base <= self.limit
    }

    pub fn holds(&self, o: &Range) -> bool {
        self.base <= o.base && o.limit <= self.limit
    }
}

/// A list of ranges without an allocator. `full`: one did not fit, so the list cannot be trusted.
#[derive(Clone, Copy)]
pub struct Ranges<const N: usize> {
    items: [Range; N],
    n: usize,
    pub full: bool,
}

impl<const N: usize> Ranges<N> {
    pub const NONE: Self = Ranges { items: [Range { base: 0, limit: 0 }; N], n: 0, full: false };

    pub fn push(&mut self, r: Range) {
        if self.n < N {
            self.items[self.n] = r;
            self.n += 1;
        } else {
            self.full = true;
        }
    }

    pub fn list(&self) -> &[Range] {
        &self.items[..self.n]
    }
}

/// An ACPI QWORD address space descriptor, as UEFI hands out windows and BARs.
pub struct Window {
    pub kind: u8,
    pub granularity: u64,
    pub flags: u8,
    pub min: u64,
    pub len: u64,
}

impl Window {
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            0 => "memory",
            1 => "I/O",
            2 => "bus numbers",
            _ => "other",
        }
    }

    pub fn prefetchable(&self) -> bool {
        self.kind == 0 && (self.flags >> 1) & 3 == 3
    }
}

/// The descriptors at `p`, up to the end tag.
///
/// # Safety
/// `p` points to descriptors the firmware made, ended by an end tag.
pub unsafe fn windows(p: *const u8, mut each: impl FnMut(Window)) {
    let mut p = p;
    for _ in 0..64 {
        // SAFETY: inside the firmware's list, which ends with an end tag (0x79).
        unsafe {
            let tag = *p;
            if tag == 0x79 {
                return;
            }
            if tag == 0x8a {
                let len = read_unaligned(p.add(1).cast::<u16>()) as usize;
                each(Window {
                    kind: *p.add(3),
                    flags: *p.add(5),
                    granularity: read_unaligned(p.add(6).cast::<u64>()),
                    min: read_unaligned(p.add(14).cast::<u64>()),
                    len: read_unaligned(p.add(38).cast::<u64>()),
                });
                p = p.add(3 + len);
            } else if tag & 0x80 != 0 {
                let len = read_unaligned(p.add(1).cast::<u16>()) as usize;
                p = p.add(3 + len);
            } else {
                p = p.add(1 + (tag & 7) as usize);
            }
        }
    }
}

/// A PCI function as found.
#[derive(Clone, Copy)]
pub struct Dev {
    pub seg: usize,
    pub bus: usize,
    pub dev: usize,
    pub func: usize,
    pub vendor: u16,
    pub device: u16,
    pub class: u32,
    pub header: u8,
    pub secondary: u8,
    pub subordinate: u8,
    pub io: *mut PciIo,
    pub handle: Handle,
    /// Where its configuration space is in memory, if the firmware does not show the part from
    /// 0x100 on; 0 otherwise.
    pub far: u64,
}

impl Dev {
    pub const NONE: Dev = Dev {
        seg: 0,
        bus: 0,
        dev: 0,
        func: 0,
        vendor: 0,
        device: 0,
        class: 0,
        header: 0,
        secondary: 0,
        subordinate: 0,
        io: null_mut(),
        handle: null_mut(),
        far: 0,
    };

    /// A dword of its configuration space: through the firmware, or from memory where that is known
    /// to be the only way.
    pub fn read(&self, offset: u32) -> Option<u32> {
        if offset < 0x100 || self.far == 0 {
            return cfg(self.io, offset);
        }
        // SAFETY: [`Pc::far`] found the function there; reads change nothing.
        Some(unsafe { config_peek(self.far + u64::from(offset)) })
    }

    /// Writes one, the same way.
    pub fn write(&self, offset: u32, v: u32) -> bool {
        if offset < 0x100 || self.far == 0 {
            return cfg_write(self.io, offset, v);
        }
        // SAFETY: as in `read`; the caller knows the register, as for `cfg_write`.
        unsafe { config_poke(self.far + u64::from(offset), v) };
        true
    }

    pub fn is_bridge(&self) -> bool {
        self.header == 1
    }

    pub fn is_display(&self) -> bool {
        self.class >> 16 == 0x03
    }

    pub fn is_usb(&self) -> bool {
        self.class >> 8 == 0x0c03
    }
}

/// A dword of a function's configuration space, read through the firmware.
pub fn cfg(io: *mut PciIo, offset: u32) -> Option<u32> {
    let mut v = 0u32;
    // SAFETY: a PCI I/O protocol the firmware gave us; one dword into `v`.
    let status = unsafe { ((*io).pci_read)(io, WIDTH_U32, offset, 1, (&raw mut v).cast()) };
    (status == 0).then_some(v)
}

/// For the report: what Intel's X79, X99 and later big processors keep their ranges above 4 GB in, as it is
/// (function 00:05.0, 0x100 to 0x13f; on X99 the range for the slots is at 0x110 and 0x118).
pub fn intel_ranges(out: &mut Out, pc: &Pc) {
    let Some(d) = pc.functions().iter().find(|d| (d.vendor, d.seg, d.bus, d.dev, d.func) == (0x8086, 0, 0, 5, 0)) else { return };
    for at in (0x100..0x140).step_by(16) {
        let [a, b, c, e] = [0, 4, 8, 12].map(|n| Hex(cfg(d.io, at + n)));
        let _ = writeln!(out, "  00:05.0 {at:#x}: {a} {b} {c} {e}");
    }
}

/// Writes a dword of a function's configuration space.
pub fn cfg_write(io: *mut PciIo, offset: u32, mut v: u32) -> bool {
    // SAFETY: as in `cfg`; one dword from `v`.
    unsafe { ((*io).pci_write)(io, WIDTH_U32, offset, 1, (&raw mut v).cast()) == 0 }
}

/// Writes a function's command register alone (16 bits: the status beside it is left as it is).
pub fn command_write(io: *mut PciIo, mut v: u16) -> bool {
    // SAFETY: as in `cfg`; one word from `v`.
    unsafe { ((*io).pci_write)(io, WIDTH_U16, 4, 1, (&raw mut v).cast()) == 0 }
}

/// The power state a function is in, from 0 (on) to 3, as its power management capability says; `None`
/// without one.
pub fn power(d: &Dev) -> Option<u32> {
    d.read(capability(d, 1)? + 4).filter(|&v| v != u32::MAX).map(|v| v & 3)
}

/// The errors a function has noted since they were last cleared, as its PCI Express capability says: bit 3
/// is a request it did not know what to do with. Only read, never cleared here.
pub fn errors(d: &Dev) -> Option<u32> {
    d.read(capability(d, 0x10)? + 8).filter(|&v| v != u32::MAX).map(|v| v >> 16)
}

/// Where the capability `id` is. The list of them starts at 0x34, and has room for 48.
fn capability(d: &Dev, id: u32) -> Option<u32> {
    let mut at = d.read(0x34)? & 0xfc;
    for _ in 0..48 {
        if at < 0x40 {
            return None;
        }
        let head = d.read(at)?;
        if head & 0xff == id {
            return Some(at);
        }
        at = head >> 8 & 0xfc;
    }
    None
}

/// A bridge's prefetchable window, if it is a 64-bit one (empty windows: `None`).
pub fn bridge_window(io: *mut PciIo) -> Option<Range> {
    let (low, base_hi, limit_hi) = (cfg(io, 0x24)?, cfg(io, 0x28)?, cfg(io, 0x2c)?);
    if low & 0x000f_000f != 0x0001_0001 {
        return None;
    }
    let r = Range {
        base: u64::from(base_hi) << 32 | u64::from(low & 0xfff0) << 16,
        limit: u64::from(limit_hi) << 32 | u64::from(low >> 16 & 0xfff0) << 16 | 0xf_ffff,
    };
    (r.base <= r.limit).then_some(r)
}

/// A bridge's other window, the one for memory that is not prefetchable: always below 4 GB.
pub fn low_window(io: *mut PciIo) -> Option<Range> {
    let v = cfg(io, 0x20)?;
    let r = Range { base: u64::from(v & 0xfff0) << 16, limit: u64::from(v & 0xfff0_0000) | 0xf_ffff };
    (r.base != 0 && r.base <= r.limit).then_some(r)
}

/// The memory BARs of a function as the firmware placed them: the address, the size.
///
/// # Safety
/// `bs` is the firmware's, `io` its PCI I/O protocol.
pub unsafe fn bars(bs: &BootServices, io: *mut PciIo, mut each: impl FnMut(u8, &Window)) {
    for bar in 0..6u8 {
        let mut supports = 0u64;
        let mut res: *mut c_void = null_mut();
        // SAFETY: as the caller says; the firmware allocates `res`, freed below.
        unsafe {
            if ((*io).get_bar_attributes)(io, bar, &mut supports, &mut res) != 0 || res.is_null() {
                continue;
            }
            windows(res.cast::<u8>(), |w| {
                if w.kind == 0 && w.len > 0 {
                    each(bar, &w);
                }
            });
            (bs.free_pool)(res);
        }
    }
}

/// What was found.
pub struct Pc {
    pub devs: [Dev; 256],
    pub n: usize,
    /// Memory windows of the root bridges above 4 GB.
    pub roots: Ranges<16>,
    /// How many root bridges there are: one on a usual PC, several on a board for workstations.
    pub bridges: usize,
    /// Memory above 4 GB that the firmware keeps for itself.
    pub kept: Ranges<32>,
    /// The end of the PC's memory, as the firmware's memory map has it.
    pub memory_end: u64,
    /// Where configuration space is in memory, and the first and the last bus of it.
    pub config: Option<(u64, u8, u8)>,
    /// The PC says it is a laptop or a tablet.
    pub mobile: bool,
}

impl Pc {
    pub const NEW: Pc = Pc { devs: [Dev::NONE; 256], n: 0, roots: Ranges::NONE, bridges: 0, kept: Ranges::NONE, memory_end: 0, config: None, mobile: false };

    pub fn functions(&self) -> &[Dev] {
        &self.devs[..self.n]
    }

    /// The bridge whose other side is the bus `d` is on.
    pub fn above(&self, d: &Dev) -> Option<&Dev> {
        self.functions().iter().find(|b| b.is_bridge() && b.seg == d.seg && usize::from(b.secondary) == d.bus && b.bus != d.bus)
    }

    /// Where a function's configuration space is in memory, 0 if that is not certain: what the
    /// firmware shows of it must be there as well, and something from 0x100 on.
    pub fn far(&self, d: &Dev) -> u64 {
        let Some((base, first, last)) = self.config else { return 0 };
        if d.seg != 0 || !(usize::from(first)..=usize::from(last)).contains(&d.bus) {
            return 0;
        }
        let at = base + ((d.bus as u64) << 20 | (d.dev as u64) << 15 | (d.func as u64) << 12);
        if !mapped(at) || !mapped(at + 0xffc) {
            return 0;
        }
        // SAFETY: mapped, and where ACPI says configuration space is; reads change nothing.
        let read = |off: u32| unsafe { config_peek(at + u64::from(off)) };
        let same = [0, 8, 0x10, 0x14, 0x18, 0x24, 0x2c].iter().all(|&off| cfg(d.io, off) == Some(read(off)));
        if same && !matches!(read(0x100), 0 | u32::MAX) { at } else { 0 }
    }
}

/// Whether the processor has all of this. The tables lie in the firmware's memory, not always on even
/// addresses.
fn there(at: u64, len: u64) -> bool {
    at != 0 && mapped(at) && mapped(at + len - 1)
}

/// The length of one of ACPI's tables, if it is the one asked for.
///
/// # Safety
/// Something of the firmware's says that a table is `at`.
pub unsafe fn table(at: u64, name: &[u8; 4]) -> Option<u64> {
    // SAFETY: as the caller says; read only where the page tables have it.
    unsafe {
        if !there(at, 36) || read_unaligned(at as *const [u8; 4]) != *name {
            return None;
        }
        let len = u64::from(read_unaligned((at + 4) as *const u32));
        ((36..1 << 20).contains(&len) && there(at, len)).then_some(len)
    }
}

/// Whether ACPI's tables have the devices of a path: one of each name, and the last of them for the function
/// `adr` (`_ADR`: the device, then the function) of the bus it is on. For the card behind it, function 0, there
/// must be nothing yet; or, where `card` says so, a device of that name with none of those words in it. Not in
/// the first of the tables alone: a board may have the slots in the DSDT or in an SSDT.
///
/// # Safety
/// `st` is the firmware's.
pub unsafe fn slot_in_acpi(st: &SystemTable, path: &[[u8; 4]], adr: u32, card: Option<(&[u8; 4], &[&[u8; 4]])>) -> bool {
    let Some((slot, above)) = path.split_last() else { return false };
    // SAFETY: as the caller says; each table read as far as it says it goes.
    let any = |f: &dyn Fn(&[u8]) -> bool| unsafe {
        let here = |at: u64, len: u64| f(core::slice::from_raw_parts((at + 36) as *const u8, len as usize - 36)).then_some(());
        let main = |at: u64, len: u64| {
            // The DSDT's place, in 64 bits where the FADT is long enough for that.
            let far = if len >= 148 { read_unaligned((at + 140) as *const u64) } else { 0 };
            let dsdt = if far != 0 { far } else { u64::from(read_unaligned((at + 40) as *const u32)) };
            here(dsdt, table(dsdt, b"DSDT")?)
        };
        acpi(st, b"FACP", main).or_else(|| acpi(st, b"SSDT", here)).is_some()
    };
    above.iter().all(|name| any(&|c| device_in(c, name, Like::Any)))
        && match card {
            None => any(&|c| device_in(c, slot, Like::Empty(adr))),
            Some((card, words)) => {
                any(&|c| device_in(c, slot, Like::At(adr))) && any(&|c| card_in(c, slot, card)) && !any(&|c| words_in(c, slot, card, words, &|other| any(&|c| card_in(c, other, card))))
            }
        }
}

/// What a device in ACPI's code is to be like: of any place, at this one (`_ADR`), or there with nothing in it
/// for function 0.
#[derive(Clone, Copy)]
pub enum Like {
    Any,
    At(u32),
    Empty(u32),
}

/// A piece of ACPI's code with a name: a device, or a scope, which adds to one that is there already.
pub struct Block<'a> {
    pub device: bool,
    /// The last part of its name.
    pub name: &'a [u8],
    /// The part before that, where the name has one.
    pub parent: Option<&'a [u8]>,
    /// The name is one part and nothing else, no `\` and no `^`: then the block is in what is around it.
    pub plain: bool,
    pub body: &'a [u8],
    /// Where it starts in the code, and where it ends.
    pub start: usize,
    pub end: usize,
}

/// All of them in the code of one table, also those inside of others. It looks for their bytes: what only looks
/// like one has no name that anybody asks for.
pub fn blocks(code: &[u8]) -> impl Iterator<Item = Block<'_>> {
    (0..code.len()).filter_map(|start| {
        let (device, b) = match &code[start..] {
            [0x5b, 0x82, b @ ..] => (true, b),
            [0x10, b @ ..] => (false, b),
            _ => return None,
        };
        let (len, head) = length(b)?;
        let b = b.get(head..len)?;
        let (names, body) = names(b)?;
        let (before, name) = names.split_at_checked(names.len().checked_sub(4)?)?;
        let parent = before.len().checked_sub(4).map(|i| &before[i..]);
        let end = start + if device { 2 } else { 1 } + len;
        Some(Block { device, name, parent, plain: b.starts_with(name), body, start, end })
    })
}

/// How long a block of code is, itself included, and how many bytes say so: the first alone, or its low four
/// bits and up to three more.
pub fn length(b: &[u8]) -> Option<(usize, usize)> {
    let first = usize::from(*b.first()?);
    let more = first >> 6;
    let len = if more == 0 { first } else { b.get(1..=more)?.iter().rev().fold(0, |v, &b| v << 8 | usize::from(b)) << 4 | first & 0xf };
    Some((len, 1 + more))
}

/// The parts of a name in ACPI's code, four letters each, and what is behind it. Before them can be `\`, some `^`,
/// and how many there are.
fn names(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let b = &b[b.iter().take_while(|b| matches!(b, b'\\' | b'^')).count()..];
    let (n, b) = match *b.first()? {
        0x2e => (2, &b[1..]),
        0x2f => (usize::from(*b.get(1)?), &b[2..]),
        _ => (1, b),
    };
    b.split_at_checked(4 * n)
}

/// Whether the code of one table has a device of that name which is like that. The first `_ADR` in it is its own.
pub fn device_in(code: &[u8], name: &[u8; 4], like: Like) -> bool {
    let number = |b: &[u8]| -> Option<u32> {
        let n = |k: usize| b.get(1..1 + k).map(|b| b.iter().rev().fold(0, |v, &b| v << 8 | u32::from(b)));
        match b.first()? {
            v @ (0 | 1) => Some(u32::from(*v)),
            0x0a => n(1),
            0x0b => n(2),
            0x0c => n(4),
            _ => None,
        }
    };
    blocks(code).filter(|b| b.device && b.name == name).any(|b| {
        let mut all = b.body.windows(5).enumerate().filter(|(_, w)| *w == b"\x08_ADR").map(|(i, _)| number(&b.body[i + 5..]));
        match like {
            Like::Any => true,
            Like::At(adr) => all.next() == Some(Some(adr)),
            Like::Empty(adr) => all.next() == Some(Some(adr)) && all.all(|a| a != Some(0)),
        }
    })
}

/// Whether the code of one table has a device `card` for function 0 in the slot, where it has the slot itself or
/// adds to it.
pub fn card_in(code: &[u8], slot: &[u8; 4], card: &[u8; 4]) -> bool {
    blocks(code).any(|b| b.name == slot && device_in(b.body, card, Like::At(0)))
}

/// Whether one of the words is in anything named `card` in the code of one table, or right behind that name.
///
/// Boards use the same name for the card in every slot, and one can have such words for another slot's alone. So what
/// is surely another slot's does not count: `has_card` has to say that there is a card of that name in the other
/// slot, and the other slot has to be right before the name, or to be the innermost block around a name without any
/// way before it. Without a card of its own there, such a name would mean the next one further out, which can be
/// ours. All that is left counts, to be sure.
pub fn words_in(code: &[u8], slot: &[u8; 4], card: &[u8; 4], words: &[&[u8; 4]], has_card: &dyn Fn(&[u8; 4]) -> bool) -> bool {
    let word = |w: &[u8]| words.iter().any(|x| w == *x);
    let other = |name: &[u8]| name.try_into().is_ok_and(|n: &[u8; 4]| n != slot && has_card(n));
    let around = |b: &Block| blocks(code).filter(|o| o.start < b.start && b.end <= o.end).min_by_key(|o| o.end - o.start).map(|o| o.name);
    let elsewhere = |b: &Block| b.parent.or_else(|| if b.plain { around(b) } else { None }).is_some_and(other);
    blocks(code).any(|b| b.name == card && b.body.windows(4).any(word) && !elsewhere(&b))
        || (0..code.len()).any(|i| {
            let here = code[i..].strip_prefix(card).and_then(|c| c.get(..4)).is_some_and(word);
            here && !i.checked_sub(4).is_some_and(|k| other(&code[k..i]))
        })
}

/// The first of ACPI's tables with this name for which `f` has an answer; `f` gets its place and length.
///
/// # Safety
/// `st` is the firmware's.
pub unsafe fn acpi<T>(st: &SystemTable, name: &[u8; 4], mut f: impl FnMut(u64, u64) -> Option<T>) -> Option<T> {
    // SAFETY: the firmware's tables, each read only where the page tables have it and as far as it
    // says it goes.
    unsafe {
        let list = if st.table.is_null() { &[] } else { core::slice::from_raw_parts(st.table, st.tables.min(256)) };
        let root = list.iter().find(|t| t.guid == ACPI)?.at as u64;
        if !there(root, 36) || read_unaligned(root as *const [u8; 8]) != *b"RSD PTR " {
            return None;
        }
        let xsdt = read_unaligned((root + 24) as *const u64);
        let len = table(xsdt, b"XSDT")?;
        (0..(len - 36) / 8).find_map(|i| {
            let at = read_unaligned((xsdt + 36 + 8 * i) as *const u64);
            f(at, table(at, name)?)
        })
    }
}

/// Where the processor has configuration space in memory: ACPI's MCFG table says it (its entry for
/// segment 0: the base, the first and the last bus).
///
/// # Safety
/// `st` is the firmware's.
unsafe fn config_space(st: &SystemTable) -> Option<(u64, u8, u8)> {
    // SAFETY: as the caller says; read as far as the table goes.
    unsafe {
        acpi(st, b"MCFG", |at, len| {
            (0..len.saturating_sub(44) / 16).map(|k| at + 44 + 16 * k).find_map(|e| {
                let base = read_unaligned(e as *const u64);
                let ours = read_unaligned((e + 8) as *const u16) == 0 && base != 0 && base & 0xf_ffff == 0;
                ours.then(|| (base, read_unaligned((e + 10) as *const u8), read_unaligned((e + 11) as *const u8)))
            })
        })
    }
}

/// Whether the PC says that it runs on a battery: the profile in ACPI's FADT, 2 for a laptop and 8
/// for a tablet.
///
/// # Safety
/// `st` is the firmware's.
pub unsafe fn mobile(st: &SystemTable) -> bool {
    // SAFETY: as the caller says; read only if the table goes that far.
    unsafe { acpi(st, b"FACP", |at, len| (len > 45).then(|| read_unaligned((at + 45) as *const u8))) }.is_some_and(|p| matches!(p, 2 | 8))
}

/// Reads the PC into `pc` and the report.
///
/// # Safety
/// `st` is the firmware's.
pub unsafe fn look(st: &SystemTable, out: &mut Out, pc: &mut Pc) {
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        let bs = &*st.boot;
        let _ = writeln!(out, "\n== Root bridges ==");
        let mut handles: *mut Handle = null_mut();
        let mut count = 0usize;
        if (bs.locate_handle_buffer)(BY_PROTOCOL, &ROOT_BRIDGE_IO, null_mut(), &mut count, &mut handles) == 0 {
            for i in 0..count {
                let mut p: *mut c_void = null_mut();
                if (bs.handle_protocol)(*handles.add(i), &ROOT_BRIDGE_IO, &mut p) != 0 {
                    continue;
                }
                let rb = p.cast::<RootBridgeIo>();
                let _ = writeln!(out, "root bridge {i}, segment {}:", (*rb).segment_number);
                pc.bridges += 1;
                let mut res: *mut c_void = null_mut();
                if ((*rb).configuration)(rb, &mut res) != 0 || res.is_null() {
                    let _ = writeln!(out, "  (no windows reported)");
                    continue;
                }
                windows(res.cast::<u8>(), |w| {
                    if w.len == 0 {
                        return;
                    }
                    let end = w.min.saturating_add(w.len - 1);
                    let _ = writeln!(
                        out,
                        "  {} {}-bit{}: {:#x}-{end:#x} ({} MB)",
                        w.kind_name(),
                        w.granularity,
                        if w.prefetchable() { " prefetchable" } else { "" },
                        w.min,
                        mb(w.len)
                    );
                    if w.kind == 0 && end >= FOUR_GB {
                        pc.roots.push(Range { base: w.min, limit: end });
                    }
                });
            }
            (bs.free_pool)(handles.cast());
        } else {
            let _ = writeln!(out, "(none reported)");
        }

        let _ = writeln!(out, "\n== PCI functions (bus:dev.fn vendor:device class) ==");
        let mut handles: *mut Handle = null_mut();
        let mut count = 0usize;
        if (bs.locate_handle_buffer)(BY_PROTOCOL, &PCI_IO, null_mut(), &mut count, &mut handles) == 0 {
            for i in 0..count {
                let mut p: *mut c_void = null_mut();
                if (bs.handle_protocol)(*handles.add(i), &PCI_IO, &mut p) != 0 || pc.n == pc.devs.len() {
                    continue;
                }
                let io = p.cast::<PciIo>();
                let (mut s, mut b, mut d, mut f) = (0usize, 0usize, 0usize, 0usize);
                ((*io).get_location)(io, &mut s, &mut b, &mut d, &mut f);
                let (Some(id), Some(class), Some(head), Some(buses)) = (cfg(io, 0), cfg(io, 8), cfg(io, 0xc), cfg(io, 0x18)) else {
                    continue;
                };
                let dev = Dev {
                    seg: s,
                    bus: b,
                    dev: d,
                    func: f,
                    vendor: id as u16,
                    device: (id >> 16) as u16,
                    class: class >> 8,
                    header: (head >> 16 & 0x7f) as u8,
                    secondary: (buses >> 8) as u8,
                    subordinate: (buses >> 16) as u8,
                    io,
                    handle: *handles.add(i),
                    far: 0,
                };
                pc.devs[pc.n] = dev;
                pc.n += 1;
                let _ = write!(out, "{b:02x}:{d:02x}.{f} {:04x}:{:04x} {:06x}", dev.vendor, dev.device, dev.class);
                if dev.is_bridge() {
                    let _ = write!(out, " bridge to buses {:02x}-{:02x}", dev.secondary, dev.subordinate);
                }
                let _ = writeln!(out);
            }
            (bs.free_pool)(handles.cast());
        } else {
            let _ = writeln!(out, "(none reported)");
        }
        memory(bs, out, pc);
        pc.config = config_space(st);
        pc.mobile = mobile(st);
        if pc.mobile {
            let _ = writeln!(out, "the PC says it is a laptop or a tablet");
        }
        if let Some((base, first, last)) = pc.config {
            let _ = writeln!(out, "configuration space in memory: {base:#x}, buses {first:02x}-{last:02x}");
        }
    }
}

/// The firmware's memory map: where the PC's memory ends, and what it keeps above 4 GB.
///
/// # Safety
/// `bs` is the firmware's.
unsafe fn memory(bs: &BootServices, out: &mut Out, pc: &mut Pc) {
    // SAFETY: as the caller says; the map lies in the buffer made for it.
    unsafe {
        let mut length = None;
        if let Some(map) = Map::read(bs) {
            for Entry { kind, base, pages, .. } in map.entries() {
                let len = pages << 12;
                let Some(limit) = base.checked_add(len).filter(|&e| len > 0 && e > FOUR_GB).map(|e| e - 1) else { continue };
                match kind {
                    // Reserved, and memory found bad.
                    0 | 8 => pc.kept.push(Range { base, limit }),
                    // Device memory the firmware uses: told, not counted as memory.
                    11 | 12 => {
                        let _ = writeln!(out, "the firmware lists device memory at {base:#x}-{limit:#x}");
                    }
                    _ => pc.memory_end = pc.memory_end.max(limit + 1),
                }
            }
            length = Some(map.count());
            map.free(bs);
        }
        let _ = writeln!(out, "\nthe PC's memory ends at {:#x} (the firmware's memory map)", pc.memory_end.max(FOUR_GB));
        for r in pc.kept.list() {
            let _ = writeln!(out, "kept by the firmware: {:#x}-{:#x}", r.base, r.limit);
        }
        if let Some(n) = length {
            let _ = writeln!(out, "the firmware's list of memory: {n}");
        }
    }
}
