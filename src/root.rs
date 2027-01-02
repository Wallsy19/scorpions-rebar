//! Boards without Above 4G Decoding, or with it off. The processor passes the addresses above the PC's memory
//! on to the slot all the same, but the system is not told of them, and gives a card there none (Code 12). It
//! asks the board's own tables: `_CRS` of the PCI bus lists the addresses for its devices. With Above 4G
//! Decoding off, the entry above 4 GB there is empty, or older boards have none.
//!
//! So before the system starts, that `_CRS` gets another name in the DSDT, four letters in memory and the
//! table's sum, and a small table of this program's adds a new `_CRS`: it asks the old one, and puts the place
//! of the big window into the answer. Both are gone with the next restart, and put back if the system comes back.
//!
//! What is not as known is left alone, and there is no big window then: more than one PCI bus of the board's own
//! (Intel's X79 and X99, AMD's Threadripper), its `_CRS` in neither the DSDT nor the one
//! SSDT that has the bus, or this program's names in use.
//!
//! That Windows takes such a change was shown by Xelafic in 2024, by hand from the UEFI shell:
//! <https://github.com/xCuri0/ReBarUEFI/discussions/118>

use crate::aml::*;
use crate::cpu::mapped;
use crate::pc::{Range, acpi, length, table};
use crate::report::Out;
use crate::uefi::SystemTable;
use core::fmt::Write;
use core::ptr::{read_unaligned, read_volatile, write_volatile};

const CRS: &[u8; 4] = b"_CRS";
/// The board's own `_CRS` under its new name; the place of the window; a small method. No table may have them.
const OLD: &[u8; 4] = b"SRCR";
const WINDOW: &[u8; 4] = b"SRWN";
const ANY: &[u8; 4] = b"SROR";

/// What was changed, to put it back.
pub struct Told {
    tables: Tables,
    renamed: bool,
}

/// The name of the PCI bus in the code of a table, and where in it the name of its `_CRS` is.
pub fn bus(code: &[u8]) -> Result<([u8; 4], usize), &'static str> {
    let place = |b: &[u8]| b.as_ptr() as usize - code.as_ptr() as usize;
    let mut found: Option<([u8; 4], &[u8])> = None;
    let mut several = false;
    inside_sb(code, &mut |device, name, body| {
        if device && Terms(body).any(|t| t.is_some_and(|t| is_bus(t.0))) {
            several |= found.replace((name, body)).is_some();
        }
    })?;
    if several {
        return Err(SEVERAL);
    }
    let (bus, own) = found.ok_or(NO_BUS)?;
    // In the device itself, or in a scope that adds to it.
    let (mut list, mut twice) = (None, false);
    let mut look = |body: &[u8]| {
        for t in Terms(body) {
            let t = t.ok_or(LOST)?;
            if let Some(at) = t.crs() {
                twice |= list.replace(place(t.0) + at).is_some();
            }
        }
        Ok(())
    };
    look(own)?;
    let mut lost = Ok(());
    inside_sb(code, &mut |device, name, body| {
        if !device && name == bus && lost.is_ok() {
            lost = look(body);
        }
    })?;
    lost?;
    if twice {
        return Err("this PC's own tables list the addresses for its cards twice");
    }
    Ok((bus, list.ok_or("this PC's own tables do not list the addresses for its cards where they are known to be")?))
}

const SB: [u8; 4] = *b"_SB_";
const NO_BUS: &str = "this PC's own tables do not have the PCI bus where it is known to be";
const SEVERAL: &str = "this PC has more than one PCI bus of its own";
const LOST: &str = "this PC's own tables have something this program does not know";

/// Every device right in `\_SB`, and every scope that adds to one: whether it is a device, its name, what is in it.
fn inside_sb<'a>(code: &'a [u8], f: &mut impl FnMut(bool, [u8; 4], &'a [u8])) -> Result<(), &'static str> {
    for t in Terms(code) {
        match t.ok_or(LOST)?.block() {
            Some(Block { device: false, path: &[SB], body }) => {
                for t in Terms(body) {
                    match t.ok_or(LOST)?.block() {
                        Some(Block { device, path: &([name] | [SB, name]), body }) => f(device, name, body),
                        _ => continue,
                    }
                }
            }
            Some(Block { device, path: &[SB, name], body }) => f(device, name, body),
            _ => continue,
        }
    }
    Ok(())
}

/// `Name (_HID, EisaId ("PNP0A08"))`, or `PNP0A03`: a PCI bus.
fn is_bus(c: &[u8]) -> bool {
    [8, 3].iter().any(|&n| c == [8, b'_', b'H', b'I', b'D', 0x0c, 0x41, 0xd0, 0x0a, n])
}

/// One thing that a device or a scope has: a name with what it stands for, a method, a device in it.
struct Term<'a>(&'a [u8]);

/// A device or a scope: which of the two, the names of its path, what is in it.
struct Block<'a> {
    device: bool,
    path: &'a [[u8; 4]],
    body: &'a [u8],
}

impl<'a> Term<'a> {
    fn block(&self) -> Option<Block<'a>> {
        let (device, b) = match self.0 {
            [0x5b, 0x82, b @ ..] => (true, b),
            [0x10, b @ ..] => (false, b),
            _ => return None,
        };
        let b = b.get(length(b)?.1..)?;
        let (path, n) = path(b)?;
        Some(Block { device, path, body: &b[n..] })
    }

    /// Where the name is, if this is `Name (_CRS, ...)` or `Method (_CRS, 0, ...)`.
    fn crs(&self) -> Option<usize> {
        let at = match *self.0.first()? {
            8 => 1,
            METHOD => 1 + length(&self.0[1..])?.1,
            _ => return None,
        };
        // A method's flags say how much it wants to be given: nothing.
        (self.0.get(at..at + 4)? == CRS && (at == 1 || self.0.get(at + 4)? & 7 == 0)).then_some(at)
    }
}

/// The things in a block, one after the other. What is inside an `If` stays unseen. `None`, and then the end,
/// where the code goes on with something that is not known here: from there on nothing would be sure.
struct Terms<'a>(&'a [u8]);

impl<'a> Iterator for Terms<'a> {
    type Item = Option<Term<'a>>;
    fn next(&mut self) -> Option<Option<Term<'a>>> {
        if self.0.is_empty() {
            return None;
        }
        let one = term(self.0).and_then(|n| self.0.split_at_checked(n));
        self.0 = one.map_or(&[], |o| o.1);
        Some(one.map(|o| Term(o.0)))
    }
}

/// How long the thing is that the code goes on with.
fn term(b: &[u8]) -> Option<usize> {
    let sized = |head: usize| Some(head + length(b.get(head..)?)?.0);
    let after = |n: usize, f: fn(&[u8]) -> Option<usize>| Some(n + f(b.get(n..)?)?);
    match (*b.first()?, b.get(1)) {
        // Room that some boards leave; a lone number, as in Lenovo's ThinkPads.
        (0 | 1 | 0xa3, _) => Some(1),
        // Name; Alias; External.
        (0x08, _) => after(after(1, name)?, value),
        (0x06, _) => after(after(1, name)?, name),
        (0x15, _) => Some(after(1, name)? + 2),
        // Scope, Method; If, Else, While.
        (0x10 | METHOD | IF | 0xa1 | WHILE, _) => sized(1),
        // Mutex, Event; OperationRegion.
        (0x5b, Some(1)) => Some(after(2, name)? + 1),
        (0x5b, Some(2)) => after(2, name),
        (0x5b, Some(0x80)) => after(after(after(2, name)? + 1, value)?, value),
        // Field, Device, Processor, PowerResource, ThermalZone, IndexField, BankField.
        (0x5b, Some(0x81..=0x87)) => sized(2),
        // Store, a value into something, or into the debugger.
        (STORE, _) => {
            let to = after(1, value)?;
            if b.get(to..to + 2) == Some(&[0x5b, 0x31]) { Some(to + 2) } else { after(to, name) }
        }
        // CreateField, as in laptops of ASUS; CreateDWordField and the like.
        (0x5b, Some(0x13)) => after(after(after(after(2, value)?, value)?, value)?, name),
        (0x8a..=0x8d | 0x8f, _) => after(after(after(1, value)?, value)?, name),
        _ => None,
    }
}

/// How long the value is that the code goes on with.
fn value(b: &[u8]) -> Option<usize> {
    let after = |n: usize, f: fn(&[u8]) -> Option<usize>| Some(n + f(b.get(n..)?)?);
    match *b.first()? {
        0 | 1 | 0xff => Some(1),
        0x0a => Some(2),
        0x0b => Some(3),
        0x0c => Some(5),
        0x0e => Some(9),
        0x0d => Some(b.iter().position(|&c| c == 0)? + 1),
        // Buffer, Package.
        0x11..=0x13 => Some(1 + length(&b[1..])?.0),
        // Add, Subtract, ShiftLeft, ShiftRight, And, Or: two values, and where it goes.
        0x72 | 0x74 | 0x79 | 0x7a | AND | OR => after(after(after(1, value)?, value)?, value),
        _ => name(b),
    }
}

/// How long the name is that the code goes on with.
fn name(b: &[u8]) -> Option<usize> {
    Some(path(b)?.1)
}

/// The names of the path that the code goes on with, and how long it is.
fn path(b: &[u8]) -> Option<(&[[u8; 4]], usize)> {
    let up = b.iter().take_while(|b| matches!(b, b'\\' | b'^')).count();
    let (head, n) = match *b.get(up)? {
        0 => (1, 0),
        0x2e => (1, 2),
        0x2f => (2, usize::from(*b.get(up + 1)?)),
        _ => (0, 1),
    };
    let end = up + head + 4 * n;
    let (names, _) = b.get(up + head..end)?.as_chunks::<4>();
    let fits = |n: &[u8; 4]| !n[0].is_ascii_digit() && n.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_');
    names.iter().all(fits).then_some((names, end))
}

/// The DSDT the system reads, and where the board gives another place for it in 32 bits, that too.
///
/// # Safety
/// `st` is the firmware's.
unsafe fn main_tables(st: &SystemTable) -> [Option<(u64, u64)>; 2] {
    // SAFETY: as the caller says; read as far as the table goes.
    let (far, near) = unsafe {
        acpi(st, b"FACP", |at, len| {
            let far = if len >= 148 { read_unaligned((at + 140) as *const u64) } else { 0 };
            Some((far, u64::from(read_unaligned((at + 40) as *const u32))))
        })
    }
    .unwrap_or((0, 0));
    let (first, second) = if far != 0 { (far, near) } else { (near, 0) };
    // SAFETY: the firmware says that a DSDT is there.
    [first, if second == first { 0 } else { second }].map(|at| unsafe { table(at, b"DSDT") }.map(|len| (at, len)))
}

/// How many PCI buses a table names, wherever they are in it.
fn buses(code: &[u8]) -> usize {
    code.windows(10).filter(|c| is_bus(c)).count()
}

/// The tables with the PCI bus: the DSDT, in both places; or where that has none at all, the one SSDT that has it
/// (issue 73: a Clevo laptop, whose DSDT has 953 bytes). Also once its `_CRS` has the other name.
///
/// # Safety
/// `st` is the firmware's.
unsafe fn homes(st: &SystemTable) -> Result<[Option<(u64, u64)>; 2], &'static str> {
    // SAFETY: as the caller says.
    unsafe {
        let main = main_tables(st);
        let Some((at, len)) = main[0] else { return Err("this PC's own tables are not to be found") };
        // Only the owner of that laptop has tried it, with a program of their own.
        if !crate::trial() || buses(code(at, len)) > 0 || bus(code(at, len)) != Err(NO_BUS) {
            return Ok(main);
        }
        let (mut found, mut n) = (None, 0);
        acpi(st, b"SSDT", |at, len| {
            let more = buses(code(at, len));
            if more > 0 {
                (found, n) = (Some((at, len)), n + more);
            }
            None::<()>
        });
        match n {
            0 => Err(NO_BUS),
            1 => Ok([found, None]),
            _ => Err(SEVERAL),
        }
    }
}

/// # Safety
/// A table is `at`, `len` long.
unsafe fn code<'a>(at: u64, len: u64) -> &'a [u8] {
    // SAFETY: as the caller says.
    unsafe { core::slice::from_raw_parts((at + 36) as *const u8, len as usize - 36) }
}

/// The name of the PCI bus, if the system can be told of a place for its cards. Only reads.
///
/// # Safety
/// `st` is the firmware's.
pub unsafe fn ready(st: &SystemTable) -> Result<[u8; 4], &'static str> {
    // SAFETY: as the caller says.
    unsafe {
        let [Some((at, len)), _] = homes(st)? else { return Err(NO_BUS) };
        let (name, _) = bus(code(at, len))?;
        let used = |c: &[u8]| c.windows(4).any(|w| [OLD, WINDOW, ANY].iter().any(|n| w == *n));
        if main_tables(st).iter().flatten().any(|&(at, len)| used(code(at, len))) || acpi(st, b"SSDT", |at, len| used(code(at, len)).then_some(())).is_some() {
            return Err("this PC's own tables have this program's names already");
        }
        Ok(name)
    }
}

/// For the report, where [`ready`] says no: every PCI bus in the DSDT and the SSDTs, and where their code goes on with something
/// that is not known here. Only reads.
///
/// # Safety
/// `st` is the firmware's.
pub unsafe fn describe(st: &SystemTable, out: &mut Out) {
    // SAFETY: as the caller says.
    let Some(all) = (unsafe { main_tables(st)[0].map(|(at, len)| code(at, len)) }) else { return };
    let _ = writeln!(out, "  the DSDT has {} bytes", all.len() + 36);
    inside(out, all);
    // SAFETY: as the caller says.
    unsafe {
        acpi(st, b"SSDT", |at, len| {
            let all = code(at, len);
            if buses(all) > 0 {
                let _ = writeln!(out, "  an SSDT with a PCI bus has {len} bytes");
                inside(out, all);
            }
            None::<()>
        });
    }
}

/// The same for one table's code.
fn inside(out: &mut Out, all: &[u8]) {
    unknown(out, all, all);
    for t in Terms(all).flatten() {
        if let Some(Block { device: false, path: &[SB], body }) = t.block() {
            unknown(out, all, body);
        }
    }
    let _ = inside_sb(all, &mut |device, name, body| {
        if device && Terms(body).flatten().any(|t| is_bus(t.0)) {
            let list = Terms(body).flatten().any(|t| t.crs().is_some());
            let _ = writeln!(out, "  PCI bus {}, {} a list of addresses in it", name.escape_ascii(), if list { "with" } else { "without" });
            unknown(out, all, body);
        }
    });
}

/// Where the things in `body`, a part of `all`, go on with something unknown: the place, and the first bytes.
fn unknown(out: &mut Out, all: &[u8], body: &[u8]) {
    let mut b = body;
    while let Some(n) = term(b).filter(|&n| n <= b.len()) {
        b = &b[n..];
    }
    if !b.is_empty() {
        let at = b.as_ptr() as usize - all.as_ptr() as usize + 36;
        let _ = writeln!(out, "  not known at {at:#x}: {:02x?}", &b[..b.len().min(16)]);
    }
}

/// Tells the system that `room` is for its cards.
///
/// # Safety
/// `st` is the firmware's; nothing uses `room`, and it reaches the PCI bus.
pub unsafe fn tell(st: &SystemTable, out: &mut Out, room: Range) -> Result<Told, &'static str> {
    let _ = writeln!(out, "\n== The place above 4 GB ==");
    // SAFETY: as the caller says.
    unsafe {
        let name = ready(st)?;
        let mut t = Aml::NEW;
        write(&mut t, name, room);
        if t.full {
            return Err("the table got too long");
        }
        let mut told = Told { tables: Tables::NONE, renamed: false };
        let status = told.tables.add(st, &t)?;
        if status != 0 {
            let _ = writeln!(out, "the BIOS did not take the table: status {status:#x}");
            return Err("this BIOS did not take the table with the place above 4 GB");
        }
        // After that: with a new table the firmware may put its own together again.
        told.renamed = homes(st).is_ok_and(|t| rename(t, CRS, OLD));
        if !told.renamed {
            told.take_back(st, out);
            return Err("this PC's own tables could not be changed in memory");
        }
        let _ = writeln!(out, "the system is told that {:#x}-{:#x} is for cards on {}: a table of {} bytes, and one name changed in memory", room.base, room.limit, name.escape_ascii(), t.code().len());
        Ok(told)
    }
}

impl Told {
    /// # Safety
    /// The firmware still has the PC.
    pub unsafe fn take_back(&self, st: &SystemTable, out: &mut Out) {
        // SAFETY: as the caller says.
        unsafe {
            self.tables.take_back(out, "the place above 4 GB");
            if self.renamed {
                let same = homes(st).is_ok_and(|t| rename(t, OLD, CRS));
                let _ = writeln!(out, "the place above 4 GB: the name in memory is as it was: {same}");
            }
        }
    }
}

/// The bus's `_CRS` gets another name in `tables`, from [`homes`], and the table's sum is right again; whether it reads so.
///
/// # Safety
/// As for [`tell`].
unsafe fn rename(tables: [Option<(u64, u64)>; 2], from: &[u8; 4], to: &[u8; 4]) -> bool {
    // SAFETY: as the caller says; written only where the page tables allow it.
    unsafe {
        let mut done = false;
        for (k, (at, len)) in tables.into_iter().enumerate().filter_map(|(k, t)| Some((k, t?))) {
            // Back again it is the only one of that name.
            let i = if from == CRS { bus(code(at, len)).ok().map(|b| b.1) } else { code(at, len).windows(4).position(|w| w == from) };
            let place = i.map(|i| (at + 36 + i as u64, at + 9)).filter(|&(name, sum)| mapped(name) && mapped(name + 3) && mapped(sum));
            // Without the first, which the system reads, the other stays as it is too.
            let Some((name, sum)) = place else {
                if k == 0 {
                    return false;
                }
                continue;
            };
            let mut s = read_volatile(sum as *const u8);
            for (j, (&a, &b)) in from.iter().zip(to).enumerate() {
                write_volatile((name + j as u64) as *mut u8, b);
                s = s.wrapping_add(a).wrapping_sub(b);
            }
            write_volatile(sum as *mut u8, s);
            done |= k == 0 && read_volatile(name as *const [u8; 4]) == *to && read_volatile(sum as *const u8) == s;
        }
        done
    }
}

/// The table. In ACPI's own language:
///
/// ```text
/// Scope (\_SB_.PCI0) {
///     Name (SRWN, ResourceTemplate () {                       // the place of the big window
///         QWordMemory (ResourceProducer, PosDecode, MinFixed, MaxFixed, Cacheable, ReadWrite, 0, base, limit, 0, length)
///     })
///     Method (SROR, 3, Serialized) {                          // Arg2 bytes of Arg0 from Arg1 on: any but 0?
///         Local0 = 0
///         Local1 = Arg2
///         While (Local1) { Local1--; Local0 |= DerefOf (Arg0 [Arg1 + Local1]) }
///         Return (Local0)
///     }
///     Method (_CRS, 0, Serialized) {
///         Local0 = SRCR                                       // what the board's own says
///         Local1 = 0
///         While (Local1 < SizeOf (Local0)) {                  // one entry after the other
///             Local2 = DerefOf (Local0 [Local1])
///             If (Local2 == 0x79) { Break }
///             If (Local2 & 0x80) {
///                 // Memory in 64 bits: empty, or from above 4 GB on.
///                 If (Local2 == 0x8A && DerefOf (Local0 [Local1 + 1]) == 0x2B && DerefOf (Local0 [Local1 + 3]) == 0) {
///                     If (!SROR (Local0, Local1 + 38, 8) || SROR (Local0, Local1 + 18, 4)) {
///                         Local3 = 0
///                         While (Local3 < 46) { Local0 [Local1 + Local3] = DerefOf (SRWN [Local3]); Local3++ }
///                         Return (Local0)
///                     }
///                 }
///                 Local1 += (DerefOf (Local0 [Local1 + 1]) | DerefOf (Local0 [Local1 + 2]) << 8) + 3
///             } Else {
///                 Local1 += (Local2 & 7) + 1
///             }
///         }
///         Return (ConcatenateResTemplate (Local0, SRWN))
///     }
/// }
/// ```
///
/// It works byte by byte: in a DSDT of ACPI 1.0 numbers have 32 bits. Nothing else is above 4 GB on such a PC, so
/// an entry of the board's own there is not needed, and two that lie over each other would stop Windows.
fn write(t: &mut Aml, bus: [u8; 4], room: Range) {
    const LOCAL1: &[u8] = &[0x61];
    const LOCAL2: &[u8] = &[0x62];
    const LOCAL3: &[u8] = &[0x63];
    const ADD: u8 = 0x72;
    const INCREMENT: u8 = 0x75;
    const RETURN: u8 = 0xa4;
    /// `Add (Local1, n)`
    fn from_here(t: &mut Aml, n: u8) {
        t.put(&[ADD]).put(LOCAL1).put(&[0x0a, n, 0]);
    }
    /// `DerefOf (Index (Local0, ...))`
    fn byte(t: &mut Aml, at: impl FnOnce(&mut Aml)) {
        t.put(&[0x83, 0x88]).put(LOCAL0);
        at(t);
        t.put(&[0]);
    }
    t.head(b"SRWINDOW");
    t.scope(&[SB, bus], |t| {
        t.put(&[8]).put(WINDOW);
        t.block(&[0x11], |t| {
            t.put(&[0x0a, 48, 0x8a, 0x2b, 0, 0, 0x0c, 3]);
            for v in [0, room.base, room.limit, 0, room.limit - room.base + 1] {
                t.put(&v.to_le_bytes());
            }
            t.put(&[0x79, 0]);
        });
        t.block(&[METHOD], |t| {
            t.put(ANY).put(&[0x0b, STORE, 0]).put(LOCAL0).put(&[STORE, 0x6a]).put(LOCAL1);
            t.block(&[WHILE], |t| {
                t.put(LOCAL1).put(&[DECREMENT]).put(LOCAL1);
                t.put(&[OR]).put(LOCAL0).put(&[0x83, 0x88, 0x68, ADD, 0x69]).put(LOCAL1).put(&[0, 0]).put(LOCAL0);
            });
            t.put(&[RETURN]).put(LOCAL0);
        });
        t.block(&[METHOD], |t| {
            t.put(CRS).put(&[8, STORE]).put(OLD).put(LOCAL0).put(&[STORE, 0]).put(LOCAL1);
            t.block(&[WHILE], |t| {
                t.put(&[0x95]).put(LOCAL1).put(&[0x87]).put(LOCAL0).put(&[STORE]);
                byte(t, |t| _ = t.put(LOCAL1));
                t.put(LOCAL2);
                t.block(&[IF], |t| _ = t.put(&[EQUAL]).put(LOCAL2).put(&[0x0a, 0x79, 0xa5]));
                t.block(&[IF], |t| {
                    t.put(&[AND]).put(LOCAL2).put(&[0x0a, 0x80, 0]);
                    t.block(&[IF], |t| {
                        t.put(&[BOTH, EQUAL]).put(LOCAL2).put(&[0x0a, 0x8a, BOTH, EQUAL]);
                        byte(t, |t| from_here(t, 1));
                        t.put(&[0x0a, 0x2b, EQUAL]);
                        byte(t, |t| from_here(t, 3));
                        t.put(&[0]);
                        t.block(&[IF], |t| {
                            t.put(&[0x91, NOT]).put(ANY).put(LOCAL0);
                            from_here(t, 38);
                            t.put(&[0x0a, 8]).put(ANY).put(LOCAL0);
                            from_here(t, 18);
                            t.put(&[0x0a, 4, STORE, 0]).put(LOCAL3);
                            t.block(&[WHILE], |t| {
                                t.put(&[0x95]).put(LOCAL3).put(&[0x0a, 46]);
                                t.put(&[STORE, 0x83, 0x88]).put(WINDOW).put(LOCAL3).put(&[0]);
                                t.put(&[0x88]).put(LOCAL0).put(&[ADD]).put(LOCAL1).put(LOCAL3).put(&[0, 0]);
                                t.put(&[INCREMENT]).put(LOCAL3);
                            });
                            t.put(&[RETURN]).put(LOCAL0);
                        });
                    });
                    t.put(&[ADD]).put(LOCAL1).put(&[ADD, 0x0a, 3, OR]);
                    byte(t, |t| from_here(t, 1));
                    t.put(&[0x79]);
                    byte(t, |t| from_here(t, 2));
                    t.put(&[0x0a, 8, 0, 0, 0]).put(LOCAL1);
                });
                t.block(&[0xa1], |t| {
                    t.put(&[ADD]).put(LOCAL1).put(&[ADD, 1, AND]).put(LOCAL2).put(&[0x0a, 7, 0, 0]).put(LOCAL1);
                });
            });
            t.put(&[RETURN, 0x84]).put(LOCAL0).put(WINDOW).put(&[0]);
        });
    });
    t.end();
}
