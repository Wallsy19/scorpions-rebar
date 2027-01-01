//! Sleep. The card has no power then and forgets the size of its window, while Windows still counts on the
//! big one: the screen stays black. So Windows gets a small table of ACPI's (an SSDT) that sets the card up
//! again as soon as it has power, before anything uses its memory.
//!
//! The table is in memory alone, handed over through the firmware's own protocol for that, and gone with the
//! next restart. Windows runs a device's `_PS0` when it gets power; the table adds one for the card, below
//! the slot. What the slot is called in ACPI only the system knows: the setup notes it, beside the program.
//!
//! Only the RTX 20 and GTX 16 need it: by what other tools' users report, Windows and the driver give newer
//! cards and AMD's their size back by themselves.
//!
//! A name that is not there could stop Windows at its start. So there is a table only where the note fits
//! this card in this slot, the PC's own tables have every device on the way to the slot and the slot's own
//! under that name.
//!
//! What is in the slot for the card differs. Most boards for AMD's processors have nothing there: the table adds
//! a device. Most for Intel's have one, `PEGP`, that does nothing about power: the table adds to that, unless
//! the board's own tables do anything about power there.

use crate::aml::*;
use crate::card::{Kind, SIZE_OVERRIDE};
use crate::launch::Open;
use crate::pc::{Dev, FOUR_GB, Pc, slot_in_acpi};
use crate::report::Out;
use crate::uefi::SystemTable;
use core::fmt::Write;

/// The setup's note, a line for each card: the slot's path in ACPI, the slot's device and function, the
/// card's bus, device and function, its vendor and device. `\_SB_.PCI0.GPP8 03.1 06:00.0 10de:1e89`
/// Where the board has a name for the card, the path goes on to that, and the line ends with [`THEIRS`]:
/// `\_SB_.PCI0.PEG0.PEGP 01.0 01:00.0 10de:1e89 card`
pub const NOTE: &str = "\\scorpions-rebar-sleep.txt";
pub const THEIRS: &[u8] = b" card";
/// What the board's device for the card must not have: anything about power, and the table's own names.
const TAKEN: [&[u8; 4]; 19] = [
    b"_PS0", b"_PS1", b"_PS2", b"_PS3", b"_PSC", b"_PR0", b"_PR2", b"_PR3", b"_ON_", b"_OFF", b"RCRD", b"RIDS", b"RCMD", b"RCOM",
    b"RSTR", b"ROVR", b"RBAR", b"RSIZ", b"RCTL",
];
/// In the report where the PC had better not sleep: Scorpion's Rebar Games looks for it.
pub const NO_TABLE: &str = "no table for waking: ";
/// How many names a path may have.
const DEEP: usize = 8;

/// Hands the firmware a table for each of the `cards` that the `note` is right about, and says in the report
/// what came of it. Without a table everything else works as before.
///
/// # Safety
/// `st` is the firmware's, each card what it showed.
pub unsafe fn install(st: &SystemTable, out: &mut Out, pc: &Pc, note: &[u8], cards: &[Open], laptop: bool) -> Tables {
    let mut done = Tables::NONE;
    let _ = writeln!(out, "\n== Sleep ==");
    for o in cards {
        if laptop {
            // Its card sleeps by itself too, many times an hour: nobody has tried the table with that.
            let _ = writeln!(out, "{}: {NO_TABLE}this is a laptop", o.card.name);
            continue;
        }
        if o.card.kind == Kind::Fixed {
            let _ = writeln!(out, "{}: {NO_TABLE}there is none for such a card yet, and it forgets its window in sleep", o.card.name);
            continue;
        }
        if o.card.kind == Kind::Early {
            let _ = writeln!(out, "{}: {NO_TABLE}there is none for such an RTX 30 yet, and it may forget its window in sleep", o.card.name);
            continue;
        }
        if o.card.kind != Kind::Strap {
            let _ = writeln!(out, "{}: no table needed, as far as other tools' users report: Windows gives such a card its size back", o.card.name);
            continue;
        }
        let mut t = Aml::NEW;
        // SAFETY: as the caller says.
        let status = unsafe { table(st, pc, note, o, &mut t).and_then(|theirs| done.add(st, &t).map(|s| (s, theirs))) };
        let _ = match status {
            Ok((0, theirs)) => writeln!(out, "{}: a table of {} bytes sets the card up again when the PC wakes{}", o.card.name, t.code().len(), if theirs { ", in the board's own entry for it" } else { "" }),
            Ok((s, _)) => writeln!(out, "{}: {NO_TABLE}the BIOS did not take it, status {s:#x}", o.card.name),
            Err(why) => writeln!(out, "{}: {NO_TABLE}{why}", o.card.name),
        };
    }
    done
}

/// The table for one card, and whether it adds to the board's own device for the card; or why there is none.
///
/// # Safety
/// As for [`install`].
unsafe fn table(st: &SystemTable, pc: &Pc, note: &[u8], o: &Open, t: &mut Aml) -> Result<bool, &'static str> {
    let card = &o.card;
    // With bridges of its own the card is not right below the slot, for which the note is.
    let [slot] = card.ports() else { return Err("the card has bridges of its own") };
    let slot = &slot.dev;
    let (path, theirs) = noted(note, slot, &card.gpu)?;
    let names = path.below_root();
    let (names, own) = match names.split_last() {
        Some((card, names)) if theirs => (names, Some((card, &TAKEN[..]))),
        _ => (names, None),
    };
    // SAFETY: as the caller says.
    if !unsafe { slot_in_acpi(st, names, (slot.dev as u32) << 16 | slot.func as u32, own) } {
        return Err("the PC's own tables do not fit the setup's note");
    }
    let at = pc.far(&card.gpu);
    if at == 0 {
        return Err("the card's registers are not to be found in memory");
    }
    if at >= FOUR_GB {
        return Err("the card's registers are too far up in memory");
    }
    if card.control_at != card.sizes_at + 4 {
        return Err("the card's registers are not where they should be");
    }
    let size = (!crate::card::Card::lists(Some(card.sizes), o.give)).then(|| 1 << 11 | (o.give - 6) << 7);
    write(t, (&path, theirs), at as u32, u32::from(card.gpu.device) << 16 | u32::from(card.gpu.vendor), card.sizes_at, size, o.give);
    if t.full { Err("the table got too long") } else { Ok(theirs) }
}

/// A path in ACPI, from the root: its names.
#[derive(Clone, Copy)]
struct Path {
    names: [[u8; 4]; DEEP],
    n: usize,
}

impl Path {
    /// All but the first, `_SB_`: ACPI itself has that one.
    fn below_root(&self) -> &[[u8; 4]] {
        &self.names[1..self.n]
    }

    /// `\` and names of exactly four letters, as Windows writes them.
    fn read(s: &[u8]) -> Option<Path> {
        let mut p = Path { names: [[0; 4]; DEEP], n: 0 };
        for name in s.strip_prefix(b"\\")?.split(|&b| b == b'.') {
            let name: [u8; 4] = name.try_into().ok()?;
            let good = |(i, b): (usize, &u8)| b.is_ascii_uppercase() || *b == b'_' || i > 0 && b.is_ascii_digit();
            if p.n == DEEP || !name.iter().enumerate().all(good) {
                return None;
            }
            p.names[p.n] = name;
            p.n += 1;
        }
        (p.n >= 2 && p.names[0] == *b"_SB_").then_some(p)
    }
}

/// What the setup noted for this card in this slot, and whether the path ends at the board's device for the card.
fn noted(note: &[u8], slot: &Dev, gpu: &Dev) -> Result<(Path, bool), &'static str> {
    let mut lines = note.split(|&b| b == b'\n').map(<[u8]>::trim_ascii).filter(|l| l.starts_with(b"\\")).peekable();
    if lines.peek().is_none() {
        return Err("no note of the setup");
    }
    let mut buf = [0u8; 48];
    let mut place = Out { buf: buf.as_mut_ptr(), cap: buf.len(), len: 0 };
    let _ = write!(place, "{:02x}.{} {:02x}:{:02x}.{} {:04x}:{:04x}", slot.dev, slot.func, gpu.bus, gpu.dev, gpu.func, gpu.vendor, gpu.device);
    let len = place.len;
    for l in lines {
        let Some(i) = l.iter().position(|&b| b == b' ') else { continue };
        let (rest, theirs) = l[i + 1..].strip_suffix(THEIRS).map_or((&l[i + 1..], false), |r| (r, true));
        if *rest == buf[..len] {
            return Path::read(&l[..i]).map(|p| (p, theirs)).ok_or("the setup's note is not to be understood");
        }
    }
    Err("the setup's note is for another card or slot")
}

/// The table. In ACPI's own language, for an RTX 2060 (`size`: what the card needs before it lists the size,
/// unless it lists it already):
///
/// ```text
/// Scope (\_SB_.PCI0.GPP8) {
///     Device (SRBR) {
///         Name (_ADR, Zero)
///         OperationRegion (RCRD, SystemMemory, 0xF0600000, 4)
///         Field (RCRD, DWordAcc, NoLock, Preserve) { RIDS, 32 }
///         OperationRegion (RCMD, SystemMemory, 0xF0600004, 2)
///         Field (RCMD, WordAcc, NoLock, Preserve) { RCOM, 16 }
///         OperationRegion (RSTR, SystemMemory, 0xF0600610, 4)
///         Field (RSTR, DWordAcc, NoLock, Preserve) { ROVR, 32 }
///         OperationRegion (RBAR, SystemMemory, 0xF0600BBC, 8)
///         Field (RBAR, DWordAcc, NoLock, Preserve) { RSIZ, 32, RCTL, 32 }
///         Method (_PS0, 0, Serialized) {
///             Local0 = 100                                        // a second at most
///             While (Local0 && RIDS != 0x1E8910DE) { Sleep (10); Local0-- }
///             Local0 = 10                                         // and another for the size to stay
///             While (Local0 && RIDS == 0x1E8910DE && (RCTL & 0x3F00) != 0x0D00) {
///                 Sleep (50)
///                 RCOM = RCOM & 0xFFFD                            // the card answers nowhere meanwhile
///                 ROVR = ROVR | 0x0B80
///                 If (RSIZ & 0x00020000) { RCTL = (RCTL & 0xFFFFC0FF) | 0x0D00 }
///                 Sleep (50)
///                 Local0--
///             }
///         }
///         Method (_PS3, 0, Serialized) { }                        // the two belong together
///     }
/// }
/// ```
///
/// With its size right, as after an ordinary start, nothing is written. A card with power again answers
/// before it is through with its own start, which can undo the size: so the table looks again. The addresses
/// of the card and of its slot, and the card's answering, Windows puts back itself after that, as after every
/// sleep.
///
/// Where the board has a device for the card, all but the `Device` and its `_ADR` goes into that instead:
/// `Scope (\_SB_.PCI0.PEG0.PEGP) { ... }`.
fn write(t: &mut Aml, (path, theirs): (&Path, bool), at: u32, id: u32, sizes_at: u32, size: Option<u32>, give: u32) {
    t.head(b"SREBAR  ");
    t.scope(&path.names[..path.n], |t| {
        let inside = |t: &mut Aml| {
            t.registers(b"RCRD", at, 4, 3, &[(b"RIDS", 32)]);
            t.registers(b"RCMD", at + 4, 2, 2, &[(b"RCOM", 16)]);
            if size.is_some() {
                t.registers(b"RSTR", at + SIZE_OVERRIDE, 4, 3, &[(b"ROVR", 32)]);
            }
            t.registers(b"RBAR", at + sizes_at, 8, 3, &[(b"RSIZ", 32), (b"RCTL", 32)]);
            t.block(&[0x14], |t| {
                t.put(b"_PS0").put(&[8]);
                t.put(&[STORE, 0x0a, 100]).put(LOCAL0);
                t.block(&[WHILE], |t| {
                    t.put(&[BOTH]).put(LOCAL0).put(&[NOT, EQUAL]).put(b"RIDS").number(id);
                    t.put(&[0x5b, 0x22, 0x0a, 10]).put(&[DECREMENT]).put(LOCAL0);
                });
                t.put(&[STORE, 0x0a, 10]).put(LOCAL0);
                t.block(&[WHILE], |t| {
                    t.put(&[BOTH]).put(LOCAL0).put(&[BOTH, EQUAL]).put(b"RIDS").number(id);
                    t.put(&[NOT, EQUAL, AND]).put(b"RCTL").number(0x3f00).put(&[0]).number(give << 8);
                    t.put(&[0x5b, 0x22, 0x0a, 50]);
                    t.put(&[AND]).put(b"RCOM").number(0xfffd).put(b"RCOM");
                    if let Some(size) = size {
                        t.put(&[OR]).put(b"ROVR").number(size).put(b"ROVR");
                    }
                    t.block(&[IF], |t| {
                        t.put(&[AND]).put(b"RSIZ").number(1 << (give + 4)).put(&[0]);
                        t.put(&[OR, AND]).put(b"RCTL").number(!0x3f00).put(&[0]).number(give << 8).put(b"RCTL");
                    });
                    t.put(&[0x5b, 0x22, 0x0a, 50]).put(&[DECREMENT]).put(LOCAL0);
                });
            });
            t.block(&[0x14], |t| _ = t.put(b"_PS3").put(&[8]));
        };
        if theirs {
            return inside(t);
        }
        t.block(&[0x5b, 0x82], |t| {
            t.put(b"SRBR").put(&[8]).put(b"_ADR").put(&[0]);
            inside(t);
        });
    });
    t.end();
}
