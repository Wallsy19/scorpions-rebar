//! The only part that changes anything: the card's window is made big and moved, the card is asked
//! whether it answers there, and Windows is started. If any of it fails, all of it is put back.
//! Nothing here outlives a restart: these are working registers, not the BIOS or the card's flash.

use crate::card::{CONTROL, Card, Mover, SIZE_OVERRIDE, SIZES};
use crate::cpu::{mapped, peek, poke};
use crate::pc::{cfg, cfg_write, command_write};
use crate::place::BEHIND;
use crate::report::{Hex, Out, Size, mb};
use crate::uefi::*;
use core::ffi::c_void;
use core::fmt::Write;
use core::ptr::null_mut;

/// What is put on the first pixel for a moment, to know the card's memory when it is read again.
pub const MARK: u32 = 0x005a_a55c;
/// The task priority that holds the firmware's timer work.
const HELD: usize = 16;
/// Bridge control (the dword at 0x3c): the slot passes the old VGA addresses on; the slot's reset.
const VGA: u32 = 1 << 19;
const RESET: u32 = 1 << 22;

/// How it ended, if Windows did not take over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ended {
    /// Nothing was changed.
    Untouched(&'static str),
    /// It was tried, and everything is as it was.
    Back(&'static str),
    /// A register did not go back: the PC has to restart.
    NotBack(&'static str),
}

/// BAR1's size as the card asks for it now: all ones written to both halves, read back, the address
/// put back. Memory decoding must be off.
fn bar1_size(io: *mut PciIo, lo: u32, hi: u32) -> Option<u64> {
    cfg_write(io, 0x14, 0xffff_ffff);
    cfg_write(io, 0x18, 0xffff_ffff);
    let (a, b) = (cfg(io, 0x14), cfg(io, 0x18));
    cfg_write(io, 0x14, lo);
    cfg_write(io, 0x18, hi);
    let mask = u64::from(b?) << 32 | u64::from(a? & 0xffff_fff0);
    (mask != 0).then(|| (!mask).wrapping_add(1))
}

/// Sets a bridge's 64-bit prefetchable window (`low`: the dword at 0x24). It is closed first, and
/// the upper halves go in the order in which no step opens more than a part of the old or the new
/// window: going up the base first, going down the limit first.
fn window_write(bridge: *mut PciIo, low: u32, base_hi: u32, limit_hi: u32, up: bool) {
    cfg_write(bridge, 0x24, 0x0000_fff0);
    if up {
        cfg_write(bridge, 0x28, base_hi);
        cfg_write(bridge, 0x2c, limit_hi);
    } else {
        cfg_write(bridge, 0x2c, limit_hi);
        cfg_write(bridge, 0x28, base_hi);
    }
    cfg_write(bridge, 0x24, low);
}

/// The firmware's screens whose frame buffer lies in a BAR that moves.
struct Screens {
    modes: [*mut GopMode; 8],
    home: [u64; 8],
    new: [u64; 8],
    n: usize,
}

impl Screens {
    /// Tells the firmware's modes where their frame buffers are: Windows draws its start screen
    /// there.
    ///
    /// # Safety
    /// The modes are the firmware's, as [`screens`] found them.
    unsafe fn point(&self, to: &[u64; 8]) {
        for (&m, &base) in self.modes[..self.n].iter().zip(to) {
            // SAFETY: as the caller says.
            unsafe { (&raw mut (*m).frame_buffer_base).write_volatile(base) };
        }
    }
}

/// `spans`: old address, size, new address of every BAR that moves.
///
/// # Safety
/// `bs` is the firmware's.
unsafe fn screens(bs: &BootServices, out: &mut Out, spans: &[(u64, u64, u64)]) -> Screens {
    let mut s = Screens { modes: [null_mut(); 8], home: [0; 8], new: [0; 8], n: 0 };
    let mut handles: *mut Handle = null_mut();
    let mut count = 0usize;
    // SAFETY: the firmware's handles and protocols.
    unsafe {
        if (bs.locate_handle_buffer)(BY_PROTOCOL, &GRAPHICS_OUTPUT, null_mut(), &mut count, &mut handles) != 0 {
            let _ = writeln!(out, "the firmware has no screen");
            return s;
        }
        for i in 0..count {
            let mut p: *mut c_void = null_mut();
            if (bs.handle_protocol)(*handles.add(i), &GRAPHICS_OUTPUT, &mut p) != 0 || p.is_null() {
                continue;
            }
            let mode = (*p.cast::<Gop>()).mode;
            if mode.is_null() || (*mode).info.is_null() || s.modes[..s.n].contains(&mode) || s.n == s.modes.len() {
                continue;
            }
            let base = (*mode).frame_buffer_base;
            let info = &*(*mode).info;
            let span = spans.iter().find(|&&(home, size, _)| home <= base && base < home + size);
            let _ = writeln!(
                out,
                "screen {i}: {}x{}, format {}, frame buffer {base:#x}{}",
                info.width,
                info.height,
                info.format,
                if span.is_some() { " (moves)" } else { "" }
            );
            if let Some(&(home, _, new)) = span {
                s.modes[s.n] = mode;
                s.home[s.n] = base;
                s.new[s.n] = base - home + new;
                s.n += 1;
            }
        }
        (bs.free_pool)(handles.cast());
    }
    s
}

fn vga(v: Option<u32>) -> &'static str {
    match v {
        Some(v) if v & VGA != 0 => "yes",
        Some(_) => "no",
        None => "not readable",
    }
}

/// Gives the card a window of `1 MB << give` at `at` and calls `start`, which hands over to Windows.
/// In order:
/// 1. the new places of the card's other BARs, right behind the window; the screens in them;
/// 2. the firmware's driver lets go of the card's USB controller (RTX cards have one even without a
///    USB-C port), so that nothing asks for it at its old address. The firmware clears the slot's
///    VGA setting at that, and without it Windows 11 finds no arrangement for the card (Code 12): it
///    is put back as it was;
/// 3. with the firmware's timer work held: the first pixel is marked, the card's decoding goes off,
///    the size register is armed, BAR1 gets its size and all BARs their new addresses, the slot's
///    window goes over them, decoding comes on;
/// 4. only if the mark is read at the new address: the firmware's screen address is set, the report
///    saved, and Windows started. Else, and if Windows comes back, all of it is undone and compared.
///
/// `keep` saves the report, before every step that could stop the PC.
///
/// # Safety
/// `bs` is the firmware's, `card` what it showed, `at` a place [`crate::place::choose`] found.
pub unsafe fn launch(
    bs: &BootServices,
    out: &mut Out,
    card: &Card,
    at: u64,
    give: u32,
    keep: &mut dyn FnMut(&Out),
    start: &mut dyn FnMut() -> Status,
) -> Ended {
    let (gpu, bridge) = (card.gpu.io, card.bridge.io);
    let size = (1u64 << 20) << give;
    let _ = writeln!(out, "\n== Window of {} at {at:#x} ==", Size(give));

    let mut moving = [Mover::NONE; 8];
    let n = card.nmovers;
    moving[..n].copy_from_slice(card.movers());
    let mut next = at + size;
    for m in &mut moving[..n] {
        m.new = next.next_multiple_of(m.size);
        next = m.new + m.size;
        let Some(c) = cfg(m.io, 4) else { return Ended::Untouched("a function of the card could not be read") };
        m.command = c as u16;
    }
    let limit = next.next_multiple_of(1 << 20) - 1;
    if limit >= at + size + BEHIND || !moving[..n].iter().all(|m| mapped(m.new)) {
        return Ended::Untouched("the card's other windows do not fit behind the big one");
    }
    let mut spans = [(0, 0, 0); 9];
    spans[0] = (card.home(), card.own_size, at);
    for (s, m) in spans[1..].iter_mut().zip(&moving[..n]) {
        *s = (m.home(), m.size, m.new);
    }
    // SAFETY: as the caller says.
    let shown = unsafe { screens(bs, out, &spans[..=n]) };

    let Some(slot) = cfg(bridge, 0x3c).filter(|v| v & RESET == 0) else {
        return Ended::Untouched("the slot's control register could not be read");
    };
    let _ = writeln!(out, "step: the USB driver is asked to let go");
    keep(out);
    // Once for each function: the USB controller has two BARs here.
    for i in (0..n).filter(|&i| moving[i].usb && moving[..i].iter().all(|o| o.handle != moving[i].handle)) {
        // SAFETY: the firmware's handle of that function.
        let status = unsafe { (bs.disconnect_controller)(moving[i].handle, null_mut(), null_mut()) };
        let _ = writeln!(out, "the firmware's USB driver let go of the card: status {status:#x}");
        if status != 0 && status != NOT_FOUND {
            if cfg(bridge, 0x3c) != Some(slot) {
                cfg_write(bridge, 0x3c, slot);
            }
            return Ended::Untouched("the firmware's USB driver did not let go of the card");
        }
    }
    let after = cfg(bridge, 0x3c);
    if after != Some(slot) {
        cfg_write(bridge, 0x3c, slot);
    }
    let _ = writeln!(out, "old VGA addresses: {} at first, {} after that, {} now", vga(Some(slot)), vga(after), vga(cfg(bridge, 0x3c)));
    // Read again: the USB driver may have turned its function off as it left.
    for m in &mut moving[..n] {
        let Some(c) = cfg(m.io, 4) else { return Ended::Back("a function of the card could not be read") };
        m.command = c as u16;
    }
    let moving = &moving[..n];
    let _ = writeln!(out, "step: the window is moved");
    keep(out);

    // Decoding on or off, on the card and on every function that moves.
    let decode = |on: bool| {
        for m in moving.iter().filter(|m| m.io != gpu) {
            command_write(m.io, if on { m.command | 2 } else { m.command & !2 });
        }
        command_write(gpu, if on { card.command } else { card.command & !2 });
    };
    // SAFETY: the firmware's boot services; restored below.
    let level = unsafe { (bs.raise_tpl)(HELD) };
    decode(true);
    let mut before = [0u32; 8];
    // SAFETY: every BAR at home, decoding on, mapped; nothing draws while the timer work is held.
    let (under, marked) = unsafe {
        for (b, m) in before.iter_mut().zip(moving).filter(|(_, m)| m.usb) {
            *b = peek(m.home());
        }
        let under = peek(card.home());
        poke(card.home(), MARK);
        (under, peek(card.home()))
    };
    decode(false);
    if !Card::lists(Some(card.sizes), give) {
        cfg_write(gpu, SIZE_OVERRIDE, card.stock | 1 << 11 | (give - 6) << 7);
    }
    let listed = cfg(gpu, SIZES);
    let mut got = None;
    if marked == MARK && Card::lists(listed, give) {
        cfg_write(gpu, CONTROL, (card.control & !(0x3f << 8)) | give << 8);
        got = bar1_size(gpu, (at as u32) | (card.lo & 0xf), (at >> 32) as u32);
    }
    let up = at >= card.window.base;
    let moved = got == Some(size);
    let mut seen = None;
    let mut usb = true;
    if moved {
        for m in moving {
            cfg_write(m.io, m.off, (m.new as u32) | (m.lo & 0xf));
            cfg_write(m.io, m.off + 4, (m.new >> 32) as u32);
        }
        let low = (at as u32) >> 16 & 0xfff0 | (limit as u32) & 0xfff0_0000;
        window_write(bridge, low, (at >> 32) as u32, (limit >> 32) as u32, up);
        decode(true);
        // SAFETY: every BAR is at its new address, decoding on, the slot's window over them, the
        // firmware's page tables map them.
        unsafe {
            for (b, m) in before.iter().zip(moving).filter(|(_, m)| m.usb) {
                usb &= peek(m.new) == *b;
            }
            seen = Some(peek(at));
            if seen == Some(MARK) {
                poke(at, under);
            }
        }
    }
    let there = seen == Some(MARK);
    if there {
        // SAFETY: the firmware's own mode tables, checked in `screens`; the level raised above.
        unsafe {
            shown.point(&shown.new);
            (bs.restore_tpl)(level);
        }
    }
    let _ = writeln!(out, "the card lists {} and asks for {} MB", Hex(listed), got.map_or(0, mb));
    if moved {
        let _ = writeln!(out, "the slot's window ends at {limit:#x}; the mark reads {}; USB controller the same: {usb}", Hex(seen));
        for m in moving {
            let _ = writeln!(out, "  {} KB moved from {:#x} to {:#x}", m.size >> 10, m.home(), m.new);
        }
    }
    let mut why = if marked != MARK {
        "the card's memory did not hold a value"
    } else if !Card::lists(listed, give) {
        "the card does not offer that size"
    } else if !moved {
        "the card did not take that size"
    } else {
        "the card did not answer at the new address"
    };
    if there {
        let _ = writeln!(out, "step: Windows is started with the window in place");
        keep(out);
        let status = start();
        let _ = writeln!(out, "Windows did not start: status {status:#x}");
        why = "Windows did not start";
        // SAFETY: as above.
        unsafe { (bs.raise_tpl)(HELD) };
    }

    // Undone, in reverse.
    decode(false);
    if moved {
        window_write(bridge, card.pref[0], card.pref[1], card.pref[2], !up);
    }
    cfg_write(gpu, CONTROL, card.control);
    let own = bar1_size(gpu, card.lo, card.hi);
    for m in moving {
        cfg_write(m.io, m.off, m.lo);
        cfg_write(m.io, m.off + 4, m.hi);
    }
    cfg_write(gpu, SIZE_OVERRIDE, card.stock);
    if cfg(bridge, 0x3c) != Some(slot) {
        cfg_write(bridge, 0x3c, slot);
    }
    let mut same = own == Some(card.own_size)
        && [0x24, 0x28, 0x2c].iter().zip(&card.pref).all(|(&off, &v)| cfg(bridge, off) == Some(v))
        && cfg(bridge, 0x3c) == Some(slot)
        && cfg(gpu, CONTROL) == Some(card.control)
        && cfg(gpu, SIZE_OVERRIDE) == Some(card.stock)
        && cfg(gpu, 0x14) == Some(card.lo)
        && cfg(gpu, 0x18) == Some(card.hi);
    for m in moving {
        same &= cfg(m.io, m.off) == Some(m.lo) && cfg(m.io, m.off + 4) == Some(m.hi);
    }
    if same {
        for m in moving.iter().filter(|m| m.io != gpu) {
            command_write(m.io, m.command);
        }
        command_write(gpu, card.command);
        if !there {
            // SAFETY: BAR1 and the window are at home again.
            unsafe { poke(card.home(), under) };
        }
    }
    // SAFETY: the modes changed above, the level raised first.
    unsafe {
        if there {
            shown.point(&shown.home);
        }
        (bs.restore_tpl)(level);
    }
    let _ = writeln!(out, "{why}; put back: {}", if same { "everything is as it was" } else { "NOT everything" });
    if same { Ended::Back(why) } else { Ended::NotBack(why) }
}
