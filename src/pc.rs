//! The PC as the firmware shows it: the root bridges, every PCI function, and what lies above 4 GB.
//! Everything here only reads.

use crate::cpu::{config_peek, config_poke, mapped};
use crate::report::{Out, mb};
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
    /// Memory above 4 GB that the firmware keeps for itself.
    pub kept: Ranges<32>,
    /// The end of the PC's memory, as the firmware's memory map has it.
    pub memory_end: u64,
    /// Where configuration space is in memory, and the first and the last bus of it.
    pub config: Option<(u64, u8, u8)>,
}

impl Pc {
    pub const NEW: Pc = Pc { devs: [Dev::NONE; 256], n: 0, roots: Ranges::NONE, kept: Ranges::NONE, memory_end: 0, config: None };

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

/// Where the processor has configuration space in memory: ACPI's MCFG table says it (its entry for
/// segment 0: the base, the first and the last bus).
///
/// # Safety
/// `st` is the firmware's.
unsafe fn config_space(st: &SystemTable) -> Option<(u64, u8, u8)> {
    // The tables lie in the firmware's memory, not always on even addresses.
    let there = |at: u64, len: u64| at != 0 && mapped(at) && mapped(at + len - 1);
    // SAFETY: the firmware's tables, each read only where the page tables have it and as far as it
    // says it goes.
    unsafe {
        let list = if st.table.is_null() { &[] } else { core::slice::from_raw_parts(st.table, st.tables.min(256)) };
        let root = list.iter().find(|t| t.guid == ACPI)?.at as u64;
        if !there(root, 36) || read_unaligned(root as *const [u8; 8]) != *b"RSD PTR " {
            return None;
        }
        // A table's length, if it is the one asked for.
        let table = |at: u64, name: &[u8; 4]| -> Option<u64> {
            if !there(at, 36) || read_unaligned(at as *const [u8; 4]) != *name {
                return None;
            }
            let len = u64::from(read_unaligned((at + 4) as *const u32));
            ((36..1 << 20).contains(&len) && there(at, len)).then_some(len)
        };
        let xsdt = read_unaligned((root + 24) as *const u64);
        let len = table(xsdt, b"XSDT")?;
        for i in 0..(len - 36) / 8 {
            let at = read_unaligned((xsdt + 36 + 8 * i) as *const u64);
            let Some(len) = table(at, b"MCFG") else { continue };
            for k in 0..len.saturating_sub(44) / 16 {
                let e = at + 44 + 16 * k;
                let base = read_unaligned(e as *const u64);
                if read_unaligned((e + 8) as *const u16) == 0 && base != 0 && base & 0xf_ffff == 0 {
                    return Some((base, read_unaligned((e + 10) as *const u8), read_unaligned((e + 11) as *const u8)));
                }
            }
        }
    }
    None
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
        let (mut size, mut key, mut step, mut version) = (0usize, 0usize, 0usize, 0u32);
        (bs.get_memory_map)(&mut size, null_mut(), &mut key, &mut step, &mut version);
        size += 8192;
        let mut map: *mut c_void = null_mut();
        if (bs.allocate_pool)(LOADER_DATA, size, &mut map) != 0 {
            return;
        }
        if (bs.get_memory_map)(&mut size, map, &mut key, &mut step, &mut version) == 0 && step >= 40 {
            for i in 0..size / step {
                let d = map.cast::<u8>().add(i * step);
                let kind = read_unaligned(d.cast::<u32>());
                let base = read_unaligned(d.add(8).cast::<u64>());
                let len = read_unaligned(d.add(24).cast::<u64>()) << 12;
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
        }
        (bs.free_pool)(map);
        let _ = writeln!(out, "\nthe PC's memory ends at {:#x} (the firmware's memory map)", pc.memory_end.max(FOUR_GB));
        for r in pc.kept.list() {
            let _ = writeln!(out, "kept by the firmware: {:#x}-{:#x}", r.base, r.limit);
        }
    }
}
