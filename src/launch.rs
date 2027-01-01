//! The only part that changes anything: each card's window is made big and moved, the card is asked
//! whether it answers there, and the system (Windows or Linux) is started. If any of it fails, all of
//! it is put back.
//! Nothing here outlives a restart: these are working registers, not the BIOS or the card's flash.

use crate::card::{Card, Kind, MAX, Mover, PORTS, SIZE_OVERRIDE, TAKE, WINDOW_BLOCK, WINDOW_SIZE};
use crate::cpu::{mapped, peek, poke};
use crate::entries;
use crate::files::Os;
use crate::pc::{cfg, cfg_write, command_write, errors};
use crate::place::BEHIND;
use crate::report::{Hex, Out, Size, mb};
use crate::uefi::*;
use core::ffi::c_void;
use core::fmt::Write;
use core::ptr::null_mut;

/// What is put on the first pixel for a moment, to know the card's memory when it is read again.
pub const MARK: u32 = 0x005a_a55c;
/// The same far out in a window ([`Card::far`]).
const FAR: u32 = !MARK;
/// Bridge control (the dword at 0x3c): the slot passes the old VGA addresses on; the slot's reset.
const VGA: u32 = 1 << 19;
const RESET: u32 = 1 << 22;

/// How it ended, if the system did not take over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ended {
    /// Nothing was changed.
    Untouched(&'static str),
    /// It was tried, and everything is as it was.
    Back(&'static str),
    /// A register did not go back: the PC has to restart.
    NotBack(&'static str),
}

/// The size of the card's big window as the card asks for it now: all ones written to both halves of
/// its BAR, read back, the address put back. Memory decoding must be off.
fn window_size(card: &Card, lo: u32, hi: u32) -> Option<u64> {
    let (io, bar) = (card.gpu.io, card.kind.bar().0);
    cfg_write(io, bar, 0xffff_ffff);
    cfg_write(io, bar + 4, 0xffff_ffff);
    let (a, b) = (cfg(io, bar), cfg(io, bar + 4));
    cfg_write(io, bar, lo);
    cfg_write(io, bar + 4, hi);
    let mask = u64::from(b?) << 32 | u64::from(a? & 0xffff_fff0);
    (mask != 0).then(|| (!mask).wrapping_add(1))
}

/// Pascal and Volta: `value` into the register that says how much of its window the card answers; what the
/// register says then. The card's memory access is off, and is off again after it. The register is in the
/// card's memory too: so that a window grown at its old place does not lie over it, the window has its new
/// address `at` meanwhile, and keeps it.
///
/// # Safety
/// The bridges above the card pass its registers on; the timer work held.
unsafe fn size_write(card: &Card, at: u64, value: u32) -> Option<u32> {
    let (io, bar) = (card.gpu.io, card.kind.bar().0);
    cfg_write(io, bar, (at as u32) | (card.lo & 0xf));
    cfg_write(io, bar + 4, (at >> 32) as u32);
    command_write(io, card.command | 2);
    let (mut v, mut got) = (value, None);
    // SAFETY: the card's PCI I/O protocol; BAR0 is the first, and has not moved.
    unsafe {
        if ((*io).mem_write)(io, WIDTH_U32, 0, WINDOW_SIZE, 1, (&raw mut v).cast()) == 0 {
            // The write may take a moment to get there.
            for _ in 0..1000 {
                let mut now = 0u32;
                let status = ((*io).mem_read)(io, WIDTH_U32, 0, WINDOW_SIZE, 1, (&raw mut now).cast());
                got = (status == 0).then_some(now);
                if got == Some(value) {
                    break;
                }
            }
        }
    }
    command_write(io, card.command & !2);
    got
}

/// What `WINDOW_SIZE` gets for a window of `1 MB << give`, and what it gets to go back.
fn size_value(give: u32) -> u32 {
    TAKE | (give - 6)
}

/// One place in the window: how far out, what it held, what it says once [`FAR`] was written there, and what
/// the first pixel, which holds the mark, says then.
#[derive(Clone, Copy)]
struct Spot {
    out: u64,
    held: u32,
    says: u32,
    first: u32,
}

/// From the middle of 256 MB up to 16 GB: as many as [`Card::spots`] gives.
const SPOTS: usize = 8;

/// What a card's own memory says to what it does not let through: a GTX 1080 Ti does so from 4 GB on, as long as
/// its driver is not there (issue 23). The card got the request, so the window is as big as it says. That is all
/// Carl-Llewellyn's check asks for too, and there the driver uses the whole window after it.
fn refused(v: u32) -> bool {
    v >> 8 == 0xba_d0ac
}

/// Whether the card's memory answers far out in its window at `at`, each place for itself. Right behind the old
/// window it has to hold a value; further out it may also refuse. What was there is put back. `spots`: what each place said, for the report; nothing is asked behind one that does not answer
/// at all.
///
/// # Safety
/// The window is open at `at`, mapped, decoding on; the first pixel holds the mark.
unsafe fn answers_far(card: &Card, at: u64, size: u64, spots: &mut [Option<Spot>; SPOTS]) -> bool {
    for (s, out) in spots.iter_mut().zip(card.spots(size).filter(|&o| mapped(at + o))) {
        // SAFETY: as the caller says.
        let spot = unsafe {
            let held = peek(at + out);
            poke(at + out, FAR);
            let (says, first) = (peek(at + out), peek(at));
            poke(at + out, held);
            Spot { out, held, says, first }
        };
        *s = Some(spot);
        if spot.says == u32::MAX {
            break;
        }
    }
    let good = |s: &Spot| s.first == MARK && (s.says == FAR || s.out > card.own_size && refused(s.says));
    spots.iter().flatten().all(good) && card.far(size).all(|o| spots.iter().flatten().any(|s| s.out == o))
}

/// Pascal and Volta: the registers of the window's size and of what it shows, as they are now.
///
/// # Safety
/// The card's memory access and the bridges above it are on.
unsafe fn window_now(card: &Card) -> [Option<u32>; 2] {
    let io = card.gpu.io;
    [WINDOW_SIZE, WINDOW_BLOCK].map(|register| {
        let mut v = 0u32;
        // SAFETY: the card's PCI I/O protocol; BAR0 is the first, and has not moved.
        let status = unsafe { ((*io).mem_read)(io, WIDTH_U32, 0, register, 1, (&raw mut v).cast()) };
        (status == 0).then_some(v)
    })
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

/// `at` in a BAR that moves, at that BAR's other place: from the old one to the new one, or back.
/// `spans`: old address, size, new address of every BAR that moves.
fn moved(spans: &[(u64, u64, u64)], at: u64, back: bool) -> u64 {
    for &(home, size, new) in spans {
        let (from, to) = if back { (new, home) } else { (home, new) };
        if from <= at && at - from < size {
            return at - from + to;
        }
    }
    at
}

/// The firmware's screens whose frame buffer lies in a BAR that moves.
struct Screens {
    gops: [*mut Gop; 8],
    n: usize,
}

impl Screens {
    /// Tells the screens' modes where their frame buffers are now: Windows and Linux draw their
    /// start screen there.
    ///
    /// # Safety
    /// The screens are the firmware's, as [`screens`] found them.
    unsafe fn point(&self, spans: &[(u64, u64, u64)], back: bool) {
        for &g in &self.gops[..self.n] {
            // SAFETY: as the caller says.
            unsafe {
                let m = (*g).mode;
                if !m.is_null() {
                    let base = (&raw const (*m).frame_buffer_base).read_volatile();
                    (&raw mut (*m).frame_buffer_base).write_volatile(moved(spans, base, back));
                }
            }
        }
    }

    /// While the system's start program runs, every mode change of the screens ends with the
    /// frame buffer at its new place. The firmware's screen driver still knows the card's old
    /// addresses, and may give them out again when the mode changes, as GRUB and systemd-boot do.
    /// On anything but Windows, drawing is pointed at that new place too. How many screens that is.
    ///
    /// # Safety
    /// As for [`Screens::point`]; [`Screens::unwatch`] follows before anything else changes them.
    unsafe fn watch(&self, spans: &[(u64, u64, u64)], os: Os) -> u32 {
        // SAFETY: as the caller says; nothing else runs while this program does.
        unsafe {
            let w = &mut *watch();
            w.changes = 0;
            w.m = spans.len().min(w.spans.len());
            w.spans[..w.m].copy_from_slice(&spans[..w.m]);
            w.n = 0;
            let mut drawn = 0;
            for &g in &self.gops[..self.n] {
                let own = (&raw const (*g).set_mode).read_volatile();
                if own.is_some() {
                    // Windows draws with its own driver, at the address the mode already has.
                    // Anything else still draws through the firmware, which aims at the old one.
                    let was = (&raw const (*g).blt).read_volatile();
                    let hook = os != Os::Windows && drawable(g);
                    w.gops[w.n] = (g, own, was, hook);
                    w.n += 1;
                    (&raw mut (*g).set_mode).write_volatile(Some(set_mode));
                    if hook {
                        (&raw mut (*g).blt).write_volatile(Some(blt));
                        drawn += 1;
                    }
                }
            }
            drawn
        }
    }

    /// The screens' own mode changes and drawing back; how often the system's start program
    /// changed a mode.
    ///
    /// # Safety
    /// After [`Screens::watch`].
    unsafe fn unwatch(&self) -> u32 {
        // SAFETY: as the caller says.
        unsafe {
            let w = &mut *watch();
            for &(g, own, was, hooked) in &w.gops[..w.n] {
                (&raw mut (*g).set_mode).write_volatile(own);
                if hooked {
                    (&raw mut (*g).blt).write_volatile(was);
                }
            }
            w.n = 0;
            w.changes
        }
    }
}

/// The screens whose mode changes are watched, each with the firmware's own mode change and
/// drawing, whether that drawing was replaced, and the BARs that moved.
struct Watch {
    gops: [(*mut Gop, Option<SetMode>, Option<Blt>, bool); 8],
    n: usize,
    spans: [(u64, u64, u64); 9 * MAX],
    m: usize,
    changes: u32,
}

impl Watch {
    const NONE: Watch = Watch { gops: [(null_mut(), None, None, false); 8], n: 0, spans: [(0, 0, 0); 9 * MAX], m: 0, changes: 0 };
}

/// The one [`Watch`]: the firmware calls [`set_mode`] with nothing but its screen. (The tests run
/// many simulated PCs at once, one on each thread.)
fn watch() -> *mut Watch {
    #[cfg(not(test))]
    {
        static mut WATCH: Watch = Watch::NONE;
        &raw mut WATCH
    }
    #[cfg(test)]
    {
        std::thread_local!(static WATCH: core::cell::UnsafeCell<Watch> = const { core::cell::UnsafeCell::new(Watch::NONE) });
        WATCH.with(core::cell::UnsafeCell::get)
    }
}

/// A screen's mode change while the system's start program runs: the firmware's own, then the
/// frame buffer at the place its BAR has now.
unsafe extern "efiapi" fn set_mode(gop: *mut Gop, number: u32) -> Status {
    // SAFETY: the firmware calls with one of the screens that `Screens::watch` took, and each of
    // them has its own mode change there. The firmware's mode change may change another screen,
    // so nothing of the watch is held while it runs.
    unsafe {
        let own = {
            let w = &*watch();
            w.gops[..w.n].iter().find(|&&(g, _, _, _)| g == gop).and_then(|&(_, own, _, _)| own)
        };
        let Some(own) = own else { return UNSUPPORTED };
        let status = own(gop, number);
        let w = &mut *watch();
        w.changes += 1;
        let m = (*gop).mode;
        if !m.is_null() {
            let base = (&raw const (*m).frame_buffer_base).read_volatile();
            (&raw mut (*m).frame_buffer_base).write_volatile(moved(&w.spans[..w.m], base, false));
        }
        status
    }
}

/// A screen that drawing can use: 32 bits a pixel, a whole line, room for every pixel, and all of it mapped.
fn drawable(gop: *mut Gop) -> bool {
    // SAFETY: `gop` is one of the firmware's screens, or it is null.
    unsafe { view(gop).is_some() }
}

/// Where a screen's pixels are, when [`drawable`] says it can be drawn on.
struct View {
    base: u64,
    width: usize,
    height: usize,
    /// Bytes from one line to the next.
    pitch: u64,
    /// Format 0 stores red and blue the other way round from the caller's pixels.
    swap: bool,
}

/// # Safety
/// `gop` is a firmware screen, or null.
unsafe fn view(gop: *mut Gop) -> Option<View> {
    if gop.is_null() {
        return None;
    }
    // SAFETY: as the caller says. The mode can change under a timer, so every field is read once.
    unsafe {
        let mode = (&raw const (*gop).mode).read_volatile();
        if mode.is_null() {
            return None;
        }
        let info = (&raw const (*mode).info).read_volatile();
        if info.is_null() {
            return None;
        }
        let width = (&raw const (*info).width).read_volatile();
        let height = (&raw const (*info).height).read_volatile();
        let format = (&raw const (*info).format).read_volatile();
        let per_line = (&raw const (*info).per_line).read_volatile();
        let base = (&raw const (*mode).frame_buffer_base).read_volatile();
        let size = (&raw const (*mode).frame_buffer_size).read_volatile();
        if format > 1 || per_line < width || width == 0 || height == 0 || base % 4 != 0 {
            return None;
        }
        let need = u64::from(per_line).checked_mul(u64::from(height))?.checked_mul(4)?;
        if need > size as u64 {
            return None;
        }
        // The firmware maps memory in pages of 2 MB or more, or in smaller ones; drawing where nothing is mapped
        // would hang the PC.
        let last = base.checked_add(need - 1)?;
        if !(base..=last).step_by(2 << 20).all(mapped) || !mapped(last) {
            return None;
        }
        Some(View { base, width: width as usize, height: height as usize, pitch: u64::from(per_line) * 4, swap: format == 0 })
    }
}

/// `base + x * 4 + y * pitch`, or nothing when that sum overflows.
fn pixel(base: u64, pitch: u64, x: usize, y: usize) -> Option<u64> {
    let (x, y) = (u64::try_from(x).ok()?, u64::try_from(y).ok()?);
    base.checked_add(x.checked_mul(4)?)?.checked_add(y.checked_mul(pitch)?)
}

/// The rectangle stays on a screen of `sw` by `sh`. A sum that overflows counts as outside.
fn inside(x: usize, y: usize, w: usize, h: usize, sw: usize, sh: usize) -> bool {
    x.checked_add(w).is_some_and(|x2| x2 <= sw) && y.checked_add(h).is_some_and(|y2| y2 <= sh)
}

/// Every pixel of the rectangle has an address, and the last one has its 4 bytes.
fn covers(origin: u64, pitch: u64, w: usize, h: usize) -> bool {
    if pitch % 4 != 0 {
        return false;
    }
    let Some(cols) = u64::try_from(w).ok().and_then(|n| n.checked_sub(1)).and_then(|n| n.checked_mul(4)) else {
        return false;
    };
    let Some(rows) = u64::try_from(h).ok().and_then(|n| n.checked_sub(1)).and_then(|n| n.checked_mul(pitch)) else {
        return false;
    };
    origin.checked_add(cols).and_then(|at| at.checked_add(rows)).and_then(|at| at.checked_add(3)).is_some()
}

fn swap_red_blue(p: u32) -> u32 {
    (p & 0xff00_ff00) | ((p & 0x00ff_0000) >> 16) | ((p & 0x0000_00ff) << 16)
}

fn swap_two(p: u64) -> u64 {
    u64::from(swap_red_blue(p as u32)) | (u64::from(swap_red_blue((p >> 32) as u32)) << 32)
}

/// # Safety
/// `at` is 4-aligned and points at a pixel the caller may read.
unsafe fn load32(at: u64) -> u32 {
    // SAFETY: as the caller says.
    unsafe { (at as *const u32).read_volatile() }
}

/// # Safety
/// `at` is 8-aligned and points at two pixels the caller may read.
unsafe fn load64(at: u64) -> u64 {
    // SAFETY: as the caller says.
    unsafe { (at as *const u64).read_volatile() }
}

/// # Safety
/// `at` is 4-aligned and points at a pixel the caller may write.
unsafe fn store32(at: u64, v: u32) {
    // SAFETY: as the caller says.
    unsafe { (at as *mut u32).write_volatile(v) }
}

/// # Safety
/// `at` is 8-aligned and points at two pixels the caller may write.
unsafe fn store64(at: u64, v: u64) {
    // SAFETY: as the caller says.
    unsafe { (at as *mut u64).write_volatile(v) }
}

/// Writes one pixel, or two when `wide`, swapping red and blue when asked.
///
/// # Safety
/// The addresses are aligned for the width used, and point at pixels the caller may use.
unsafe fn move_px(src: u64, dst: u64, swap: bool, wide: bool) {
    // SAFETY: as the caller says.
    unsafe {
        if wide {
            let v = load64(src);
            store64(dst, if swap { swap_two(v) } else { v });
        } else {
            let v = load32(src);
            store32(dst, if swap { swap_red_blue(v) } else { v });
        }
    }
}

/// One line. `backward` writes the last pixel first, so a copy onto itself stays whole.
///
/// # Safety
/// `src` and `dst` start `n` pixels the caller may read and write, 4-aligned, and `backward` is
/// set when the two runs overlap with the destination after the source.
unsafe fn copy_run(src: u64, dst: u64, n: usize, swap: bool, backward: bool) {
    // SAFETY: as the caller says. Eight bytes only when both addresses are aligned for them.
    unsafe {
        if backward {
            let mut i = n;
            while i >= 2 {
                let (s, d) = (src.wrapping_add(((i - 2) as u64).wrapping_mul(4)), dst.wrapping_add(((i - 2) as u64).wrapping_mul(4)));
                if s % 8 == 0 && d % 8 == 0 {
                    move_px(s, d, swap, true);
                    i -= 2;
                } else {
                    i -= 1;
                    let (s, d) = (src.wrapping_add((i as u64).wrapping_mul(4)), dst.wrapping_add((i as u64).wrapping_mul(4)));
                    move_px(s, d, swap, false);
                }
            }
            if i == 1 {
                move_px(src, dst, swap, false);
            }
        } else {
            let mut i = 0;
            while i + 1 < n {
                let (s, d) = (src.wrapping_add((i as u64).wrapping_mul(4)), dst.wrapping_add((i as u64).wrapping_mul(4)));
                if s % 8 == 0 && d % 8 == 0 {
                    move_px(s, d, swap, true);
                    i += 2;
                } else {
                    move_px(s, d, swap, false);
                    i += 1;
                }
            }
            if i < n {
                let (s, d) = (src.wrapping_add((i as u64).wrapping_mul(4)), dst.wrapping_add((i as u64).wrapping_mul(4)));
                move_px(s, d, swap, false);
            }
        }
    }
}

/// `w` by `h` pixels. `backward` copies the last line first.
///
/// # Safety
/// Both rectangles were checked: every address stays inside them and is 4-aligned.
unsafe fn blit(src: u64, src_pitch: u64, dst: u64, dst_pitch: u64, w: usize, h: usize, swap: bool, backward: bool) {
    // SAFETY: as the caller says.
    unsafe {
        if backward {
            for row in (0..h).rev() {
                let s = src.wrapping_add((row as u64).wrapping_mul(src_pitch));
                let d = dst.wrapping_add((row as u64).wrapping_mul(dst_pitch));
                copy_run(s, d, w, swap, backward);
            }
        } else {
            for row in 0..h {
                let s = src.wrapping_add((row as u64).wrapping_mul(src_pitch));
                let d = dst.wrapping_add((row as u64).wrapping_mul(dst_pitch));
                copy_run(s, d, w, swap, backward);
            }
        }
    }
}

/// The rectangle filled with the caller's first pixel.
///
/// # Safety
/// `v` is the screen this call is drawing on, and `buffer` is the caller's or null.
unsafe fn fill(v: &View, buffer: *mut u32, x: usize, y: usize, w: usize, h: usize) -> Status {
    let at = buffer as u64;
    if at % 4 != 0 || at.checked_add(3).is_none() {
        return INVALID_PARAMETER;
    }
    let Some(dst) = pixel(v.base, v.pitch, x, y) else { return INVALID_PARAMETER };
    if !covers(dst, v.pitch, w, h) {
        return INVALID_PARAMETER;
    }
    // SAFETY: `at` is 4-aligned and has the one pixel a fill reads. `dst` starts the rectangle.
    unsafe {
        let px = load32(at);
        let px = if v.swap { swap_red_blue(px) } else { px };
        let wide = u64::from(px) | (u64::from(px) << 32);
        for row in 0..h {
            let line = dst.wrapping_add((row as u64).wrapping_mul(v.pitch));
            let mut i = 0;
            while i + 1 < w {
                let d = line.wrapping_add((i as u64).wrapping_mul(4));
                if d % 8 == 0 {
                    store64(d, wide);
                    i += 2;
                } else {
                    store32(d, px);
                    i += 1;
                }
            }
            if i < w {
                store32(line.wrapping_add((i as u64).wrapping_mul(4)), px);
            }
        }
    }
    0
}

/// Between the screen and the caller's pixels. Format 0 swaps red and blue on the way.
///
/// # Safety
/// As for [`fill`].
unsafe fn copy_buffer(v: &View, buffer: *mut u32, op: u32, src_x: usize, src_y: usize, dst_x: usize, dst_y: usize, w: usize, h: usize, delta: usize) -> Status {
    let buf = buffer as u64;
    let stride = if delta == 0 {
        match u64::try_from(w).ok().and_then(|n| n.checked_mul(4)) {
            Some(s) => s,
            None => return INVALID_PARAMETER,
        }
    } else {
        let Some(s) = u64::try_from(delta).ok() else { return INVALID_PARAMETER };
        if s % 4 != 0 {
            return INVALID_PARAMETER;
        }
        s
    };
    let to_screen = op == BUFFER_TO_VIDEO;
    let (bx, by, sx, sy) = if to_screen { (src_x, src_y, dst_x, dst_y) } else { (dst_x, dst_y, src_x, src_y) };
    let Some(b0) = pixel(buf, stride, bx, by) else { return INVALID_PARAMETER };
    let Some(s0) = pixel(v.base, v.pitch, sx, sy) else { return INVALID_PARAMETER };
    if buf % 4 != 0 || !covers(b0, stride, w, h) || !covers(s0, v.pitch, w, h) {
        return INVALID_PARAMETER;
    }
    let (from, from_pitch, to, to_pitch) = if to_screen { (b0, stride, s0, v.pitch) } else { (s0, v.pitch, b0, stride) };
    // SAFETY: both rectangles fit, and every pixel on them is 4-aligned.
    unsafe { blit(from, from_pitch, to, to_pitch, w, h, v.swap, false) };
    0
}

/// One place on the screen to another. Overlap is copied from the end, so neither direction loses
/// pixels. Red and blue stay as they are: both places are the screen.
///
/// # Safety
/// As for [`fill`], apart from the buffer.
unsafe fn copy_screen(v: &View, src_x: usize, src_y: usize, dst_x: usize, dst_y: usize, w: usize, h: usize) -> Status {
    let Some(src) = pixel(v.base, v.pitch, src_x, src_y) else { return INVALID_PARAMETER };
    let Some(dst) = pixel(v.base, v.pitch, dst_x, dst_y) else { return INVALID_PARAMETER };
    if !covers(src, v.pitch, w, h) || !covers(dst, v.pitch, w, h) {
        return INVALID_PARAMETER;
    }
    // SAFETY: both rectangles are on the frame buffer.
    unsafe { blit(src, v.pitch, dst, v.pitch, w, h, false, dst > src) };
    0
}

/// Draws straight into the frame buffer where the mode says it is. The firmware's own drawing
/// still aims at the card's old address. A timer may draw the cursor while this runs, so nothing
/// of the watch is borrowed.
///
/// # Safety
/// `gop` is a screen [`Screens::watch`] hooked.
unsafe extern "efiapi" fn blt(gop: *mut Gop, buffer: *mut u32, op: u32, src_x: usize, src_y: usize, dst_x: usize, dst_y: usize, width: usize, height: usize, delta: usize) -> Status {
    // SAFETY: as the caller says. Nothing is allocated, and a bad argument draws nothing.
    unsafe {
        let Some(v) = view(gop) else { return UNSUPPORTED };
        if op > VIDEO_TO_VIDEO || width == 0 || height == 0 {
            return INVALID_PARAMETER;
        }
        if op != VIDEO_TO_VIDEO && buffer.is_null() {
            return INVALID_PARAMETER;
        }
        let src_on = op == VIDEO_TO_BUFFER || op == VIDEO_TO_VIDEO;
        let dst_on = op != VIDEO_TO_BUFFER;
        if dst_on && !inside(dst_x, dst_y, width, height, v.width, v.height) {
            return INVALID_PARAMETER;
        }
        if src_on && !inside(src_x, src_y, width, height, v.width, v.height) {
            return INVALID_PARAMETER;
        }
        match op {
            VIDEO_FILL => fill(&v, buffer, dst_x, dst_y, width, height),
            VIDEO_TO_BUFFER | BUFFER_TO_VIDEO => copy_buffer(&v, buffer, op, src_x, src_y, dst_x, dst_y, width, height, delta),
            VIDEO_TO_VIDEO => copy_screen(&v, src_x, src_y, dst_x, dst_y, width, height),
            _ => INVALID_PARAMETER,
        }
    }
}

/// The USB controllers among them, each once: one has two BARs here.
fn usb(movers: &[Mover]) -> impl Iterator<Item = Handle> + '_ {
    movers.iter().enumerate().filter(|&(i, m)| m.usb && movers[..i].iter().all(|o| o.handle != m.handle)).map(|(_, m)| m.handle)
}

/// Keeps every driver of the firmware from a controller that moved. The firmware still knows its old address
/// alone, where nothing answers now, and a driver that starts it there may wait for ever. Limine from
/// 12.4 on asks for every USB controller without a driver, before its first word on the screen.
///
/// # Safety
/// `h` is the firmware's handle of a PCI function, `image` this program.
unsafe fn reserve(bs: &BootServices, image: Handle, h: Handle) -> Status {
    let mut io: *mut c_void = null_mut();
    // SAFETY: as the caller says.
    unsafe { (bs.open_protocol)(h, &PCI_IO, &mut io, image, h, BY_DRIVER) }
}

/// `spans`: old address, size, new address of every BAR that moves.
///
/// # Safety
/// `bs` is the firmware's.
unsafe fn screens(bs: &BootServices, out: &mut Out, spans: &[(u64, u64, u64)]) -> Screens {
    let mut s = Screens { gops: [null_mut(); 8], n: 0 };
    let mut modes = [null_mut(); 8];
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
            let gop = p.cast::<Gop>();
            let mode = (*gop).mode;
            if mode.is_null() || (*mode).info.is_null() || modes[..s.n].contains(&mode) || s.n == s.gops.len() {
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
            if span.is_some() {
                (s.gops[s.n], modes[s.n]) = (gop, mode);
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

/// A card that gets its window: the card, where the window goes, its size (`1 MB << give`).
#[derive(Clone, Copy)]
pub struct Open {
    pub card: Card,
    pub at: u64,
    pub give: u32,
}

impl Open {
    pub const NONE: Open = Open { card: Card::NONE, at: 0, give: 0 };

    fn size(&self) -> u64 {
        (1u64 << 20) << self.give
    }
}

/// Every bridge above the card with its control register as the firmware left it. The firmware's
/// USB driver clears the VGA setting when it lets go.
fn control_back(card: &Card, controls: &[u32; PORTS]) {
    for (p, &v) in card.ports().iter().zip(controls) {
        if cfg(p.dev.io, 0x3c) != Some(v) {
            cfg_write(p.dev.io, 0x3c, v);
        }
    }
}

/// Whether they all read so.
fn control_same(card: &Card, controls: &[u32; PORTS]) -> bool {
    card.ports().iter().zip(controls).all(|(p, &v)| cfg(p.dev.io, 0x3c) == Some(v))
}

/// One card on the way: its other BARs with their new places, the end of its slot's new window and of
/// the windows of the bridges on the card (they end before those bridges' own registers), the control
/// register of every bridge above it, and what was read and done.
#[derive(Clone, Copy)]
struct Moving {
    movers: [Mover; 8],
    n: usize,
    limit: u64,
    inner: u64,
    controls: [u32; PORTS],
    /// What the USB controller's BARs held before, the first pixel before the mark, the mark read
    /// back at home.
    before: [u32; 8],
    under: u32,
    marked: u32,
    /// The sizes the card lists once its size register is armed; on Pascal and Volta, what that register says.
    listed: Option<u32>,
    offered: bool,
    got: Option<u64>,
    tried: bool,
    moved: bool,
    seen: Option<u32>,
    /// Whether it answers far out too, where that is asked; what it said at each place, its two registers
    /// then, and the errors it had noted before and after.
    far: bool,
    spots: [Option<Spot>; SPOTS],
    now: [Option<u32>; 2],
    errors: [Option<u32>; 2],
    usb: bool,
}

impl Moving {
    const NONE: Moving = Moving {
        movers: [Mover::NONE; 8],
        n: 0,
        limit: 0,
        inner: 0,
        controls: [0; PORTS],
        before: [0; 8],
        under: 0,
        marked: 0,
        listed: None,
        offered: false,
        got: None,
        tried: false,
        moved: false,
        seen: None,
        far: false,
        spots: [None; SPOTS],
        now: [None; 2],
        errors: [None; 2],
        usb: true,
    };

    fn there(&self) -> bool {
        self.seen == Some(MARK) && self.far
    }

    fn why(&self) -> &'static str {
        if self.marked != MARK {
            "the card's memory did not hold a value"
        } else if !self.offered {
            "the card does not offer that size"
        } else if !self.moved {
            "the card did not take that size"
        } else if self.seen == Some(MARK) {
            "the card says it has the big window, but answers only a part of it"
        } else {
            "the card did not answer at the new address"
        }
    }
}

/// "card 2: " before a line of the report, where there is more than one card.
struct Tag(Option<usize>);

impl core::fmt::Display for Tag {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self.0 {
            Some(k) => write!(f, "card {}: ", k + 1),
            None => Ok(()),
        }
    }
}

/// Decoding on or off, on the card and on every function that moves. On also where the firmware left
/// it off: the system gets a card that answers.
fn decode(card: &Card, movers: &[Mover], on: bool) {
    for m in movers.iter().filter(|m| m.io != card.gpu.io) {
        command_write(m.io, if on { m.command | 2 } else { m.command & !2 });
    }
    command_write(card.gpu.io, if on { card.command | 2 } else { card.command & !2 });
}

/// Gives each card its window and calls `start`, which hands over to `os`. In order:
/// 1. the new places of each card's other BARs, right behind its window; the screens in them;
/// 2. the firmware's driver lets go of each card's USB controller (RTX cards have one even without
///    a USB-C port), so that nothing asks for it at its old address. The firmware clears the slot's
///    VGA setting at that, and without it Windows 11 finds no arrangement for the card (Code 12): it
///    is put back as it was;
/// 3. with the firmware's timer work held, one card after the other: the first pixel is marked, the
///    card's decoding goes off, the size register is armed (Turing, Pascal and Volta: all others list the
///    size themselves), the big window gets its size and all BARs their new addresses, the slot's window
///    goes over them (and that of the bridges on the card, where it has some), decoding comes on. A
///    card that does not answer at its new address ends it;
/// 4. only if every mark is read at its new address: the firmware's screen address is set, the
///    report saved, and the system started. Else, and if it comes back, all of it is undone, the last
///    card first, and compared.
///
/// `keep` saves the report, before every step that could stop the PC.
///
/// # Safety
/// `bs` is the firmware's, `image` this program, each card what it showed, each place one [`crate::place::choose`]
/// found, none over another; at most [`MAX`] cards.
pub unsafe fn launch(bs: &BootServices, image: Handle, out: &mut Out, cards: &[Open], os: Os, opened: &dyn core::fmt::Display, keep: &mut dyn FnMut(&Out), start: &mut dyn FnMut() -> Status) -> Ended {
    let many = cards.len() > 1;
    let tag = |k: usize| Tag(many.then_some(k));
    let mut all = [Moving::NONE; MAX];
    let state = &mut all[..cards.len()];
    let mut spans = [(0, 0, 0); 9 * MAX];
    let mut nspans = 0;
    for (k, (o, s)) in cards.iter().zip(state.iter_mut()).enumerate() {
        let (card, at, size) = (&o.card, o.at, o.size());
        let _ = write!(out, "\n== Window of {} at {at:#x}", Size(o.give));
        if many {
            let _ = write!(out, ", card {}: {}", k + 1, card.name);
        }
        let _ = writeln!(out, " ==");
        s.n = card.nmovers;
        s.movers[..s.n].copy_from_slice(card.movers());
        let mut next = at + size;
        s.inner = next - 1;
        for m in &mut s.movers[..s.n] {
            m.new = next.next_multiple_of(m.size);
            next = m.new + m.size;
            // The bridges' own registers are the last.
            if !m.bridge {
                s.inner = next.next_multiple_of(1 << 20) - 1;
            }
            let Some(c) = cfg(m.io, 4) else { return Ended::Untouched("a function of the card could not be read") };
            m.command = c as u16;
        }
        s.limit = next.next_multiple_of(1 << 20) - 1;
        if s.limit >= at + size + BEHIND || !s.movers[..s.n].iter().all(|m| mapped(m.new)) {
            return Ended::Untouched("the card's other windows do not fit behind the big one");
        }
        if !card.far(size).all(|o| mapped(at + o)) {
            return Ended::Untouched("the firmware does not reach all of the big window");
        }
        spans[nspans] = (card.home(), card.own_size, at);
        nspans += 1;
        for m in &s.movers[..s.n] {
            spans[nspans] = (m.home(), m.size, m.new);
            nspans += 1;
        }
    }
    let spans = &spans[..nspans];
    // SAFETY: as the caller says.
    let shown = unsafe { screens(bs, out, spans) };

    for (o, s) in cards.iter().zip(state.iter_mut()) {
        for (p, c) in o.card.ports().iter().zip(&mut s.controls) {
            let Some(v) = cfg(p.dev.io, 0x3c).filter(|v| v & RESET == 0) else {
                return Ended::Untouched("the slot's control register could not be read");
            };
            *c = v;
        }
    }
    let _ = writeln!(out, "step: the USB driver is asked to let go");
    keep(out);
    for (k, s) in state.iter().enumerate() {
        let movers = &s.movers[..s.n];
        for h in usb(movers) {
            // SAFETY: the firmware's handle of that function.
            let status = unsafe { (bs.disconnect_controller)(h, null_mut(), null_mut()) };
            let _ = writeln!(out, "{}the firmware's USB driver let go of the card: status {status:#x}", tag(k));
            if status != 0 && status != NOT_FOUND {
                for (o, s) in cards.iter().zip(state.iter()) {
                    control_back(&o.card, &s.controls);
                }
                return Ended::Untouched("the firmware's USB driver did not let go of the card");
            }
        }
    }
    for (k, (o, s)) in cards.iter().zip(state.iter()).enumerate() {
        let bridge = o.card.ports()[0].dev.io;
        let after = cfg(bridge, 0x3c);
        control_back(&o.card, &s.controls);
        let _ = writeln!(out, "{}old VGA addresses: {} at first, {} after that, {} now", tag(k), vga(Some(s.controls[0])), vga(after), vga(cfg(bridge, 0x3c)));
    }
    // Read again: the USB driver may have turned its function off as it left.
    for s in state.iter_mut() {
        for m in &mut s.movers[..s.n] {
            let Some(c) = cfg(m.io, 4) else { return Ended::Back("a function of the card could not be read") };
            m.command = c as u16;
        }
    }
    // Now, as the USB driver left gaps of its own; and before the window, as it needs nothing of the card.
    // SAFETY: the firmware's boot services.
    if os == Os::Windows && let Some(n) = unsafe { entries::long(bs) } {
        let _ = writeln!(out, "step: the firmware's list of memory is long for Windows, so its small gaps are closed: {n}");
        keep(out);
        // SAFETY: as above.
        let _ = writeln!(out, "{}", unsafe { entries::close_gaps(bs) });
    }
    let _ = writeln!(out, "step: the window is moved");
    keep(out);

    // SAFETY: the firmware's boot services; restored below.
    let level = unsafe { (bs.raise_tpl)(HELD) };
    for (o, s) in cards.iter().zip(state.iter_mut()) {
        // SAFETY: as the caller says; the timer work is held.
        unsafe { open(o, s) };
        if !s.there() {
            break;
        }
    }
    let there = state.iter().all(Moving::there);
    if there {
        // SAFETY: the firmware's own screens, checked in `screens`; the level raised above.
        let drawn = unsafe {
            shown.point(spans, false);
            let n = shown.watch(spans, os);
            (bs.restore_tpl)(level);
            n
        };
        let _ = writeln!(out, "the drawing goes to the new place: {drawn} {}", if drawn == 1 { "screen" } else { "screens" });
    }
    for (k, s) in state.iter().enumerate().filter(|(_, s)| s.tried) {
        let fixed = cards[k].card.kind == Kind::Fixed;
        let _ = writeln!(out, "{}the card {} {} and asks for {} MB", tag(k), if fixed { "has the size register at" } else { "lists" }, Hex(s.listed), s.got.map_or(0, mb));
        if s.moved && fixed {
            let _ = write!(out, "{}far out in the window it answers: {}", tag(k), if s.far { "yes" } else { "NO" });
            let _ = match s.spots.iter().flatten().find(|p| s.far && p.says != FAR) {
                Some(p) => writeln!(out, ", but from {} MB on its memory lets nothing through yet", mb(p.out)),
                None => writeln!(out),
            };
            for p in s.spots.iter().flatten() {
                let _ = writeln!(out, "  at {} MB it held {}, with {} written {}, the first pixel {}", mb(p.out), Hex(Some(p.held)), Hex(Some(FAR)), Hex(Some(p.says)), Hex(Some(p.first)));
            }
            let _ = writeln!(out, "  size register {}, what it shows {}; errors noted before {}, after {}", Hex(s.now[0]), Hex(s.now[1]), Hex(s.errors[0]), Hex(s.errors[1]));
        }
        if s.moved {
            let _ = writeln!(out, "{}the slot's window ends at {:#x}; the mark reads {}; USB controller the same: {}", tag(k), s.limit, Hex(s.seen), s.usb);
            for m in &s.movers[..s.n] {
                let _ = writeln!(out, "  {} KB moved from {:#x} to {:#x}", m.size >> 10, m.home(), m.new);
            }
        }
    }
    let mut why = cards.iter().zip(state.iter()).find(|(_, s)| !s.there()).map_or("the card did not answer at the new address", |(_, s)| s.why());
    if there {
        if os != Os::Windows {
            for (k, s) in state.iter().enumerate() {
                for h in usb(&s.movers[..s.n]) {
                    // SAFETY: the firmware's handle of that function, whose driver let go above.
                    let status = unsafe { reserve(bs, image, h) };
                    let _ = writeln!(out, "{}the card's USB controller is reserved, so that nobody starts it at its old address: status {status:#x}", tag(k));
                }
            }
        }
        let _ = writeln!(out, "step: the system is started with the window in place");
        let _ = writeln!(out, "\n{opened}");
        keep(out);
        let status = start();
        if os != Os::Windows {
            for h in state.iter().flat_map(|s| usb(&s.movers[..s.n])) {
                // SAFETY: as above. One that was not reserved is not found, which changes nothing.
                unsafe { (bs.close_protocol)(h, &PCI_IO, image, h) };
            }
        }
        // SAFETY: watched just before.
        let changes = unsafe { shown.unwatch() };
        let _ = writeln!(out, "{}: status {status:#x}; screen mode changes meanwhile: {changes}", os.not_started());
        why = os.not_started();
        // SAFETY: as above.
        unsafe { (bs.raise_tpl)(HELD) };
    }

    // Undone, in reverse.
    let mut same = true;
    for (o, s) in cards.iter().zip(state.iter()).rev() {
        // SAFETY: the level is raised.
        same &= unsafe { close(o, s) };
    }
    // SAFETY: the modes changed above, the level raised first.
    unsafe {
        if there {
            shown.point(spans, true);
        }
        (bs.restore_tpl)(level);
    }
    let _ = writeln!(out, "{why}; put back: {}", if same { "everything is as it was" } else { "NOT everything" });
    if same { Ended::Back(why) } else { Ended::NotBack(why) }
}

/// Step 3 of [`launch`] for one card: its first pixel marked, its window made big and moved with
/// the BARs behind it, and the mark read at the new place.
///
/// # Safety
/// As for [`launch`]; the timer work held.
unsafe fn open(o: &Open, s: &mut Moving) {
    let (card, at, give, size) = (&o.card, o.at, o.give, o.size());
    let gpu = &card.gpu;
    let movers = s.movers;
    let movers = &movers[..s.n];
    s.tried = true;
    for p in card.ports().iter().filter(|p| p.command & 2 == 0) {
        command_write(p.dev.io, p.command | 2);
    }
    decode(card, movers, true);
    // SAFETY: every BAR at home, decoding on, mapped; nothing draws while the timer work is held.
    unsafe {
        for (b, m) in s.before.iter_mut().zip(movers).filter(|(_, m)| m.usb) {
            *b = peek(m.home());
        }
        s.under = peek(card.home());
        poke(card.home(), MARK);
        s.marked = peek(card.home());
    }
    decode(card, movers, false);
    if card.kind.armed() && !Card::lists(Some(card.sizes), give) {
        gpu.write(SIZE_OVERRIDE, card.stock | 1 << 11 | (give - 6) << 7);
    }
    if card.kind == Kind::Fixed {
        if s.marked == MARK {
            // SAFETY: the bridges are on, the card's memory access is off, the timer work held.
            s.listed = unsafe { size_write(card, at, size_value(give)) };
            s.offered = s.listed == Some(size_value(give));
        }
    } else {
        s.listed = gpu.read(card.sizes_at);
        s.offered = Card::lists(s.listed, give);
        if s.marked == MARK && s.offered {
            gpu.write(card.control_at, (card.control & !(0x3f << 8)) | give << 8);
        }
    }
    if s.marked == MARK && s.offered {
        s.got = window_size(card, (at as u32) | (card.lo & 0xf), (at >> 32) as u32);
    }
    s.moved = s.got == Some(size);
    if s.moved {
        for m in movers {
            cfg_write(m.io, m.off, (m.new as u32) | (m.lo & 0xf));
            cfg_write(m.io, m.off + 4, (m.new >> 32) as u32);
        }
        for (k, p) in card.ports().iter().enumerate().rev() {
            let limit = if k == 0 { s.limit } else { s.inner };
            let low = (at as u32) >> 16 & 0xfff0 | (limit as u32) & 0xfff0_0000;
            window_write(p.dev.io, low, (at >> 32) as u32, (limit >> 32) as u32, at >= p.window.base);
        }
        decode(card, movers, true);
        // SAFETY: every BAR is at its new address, decoding on, the slot's window over them, the
        // firmware's page tables map them.
        unsafe {
            for (b, m) in s.before.iter().zip(movers).filter(|(_, m)| m.usb) {
                s.usb &= peek(m.new) == *b;
            }
            s.seen = Some(peek(at));
            if card.kind == Kind::Fixed {
                s.errors[0] = errors(gpu);
            }
            s.far = s.seen == Some(MARK) && answers_far(card, at, size, &mut s.spots);
            if card.kind == Kind::Fixed {
                (s.now, s.errors[1]) = (window_now(card), errors(gpu));
            }
            if s.there() {
                poke(at, s.under);
            }
        }
    }
}

/// One card put back as the firmware left it (a card never tried: the control registers above it
/// alone); whether all of it reads as it was.
///
/// # Safety
/// As for [`launch`]; the timer work held.
unsafe fn close(o: &Open, s: &Moving) -> bool {
    let card = &o.card;
    let gpu = &card.gpu;
    let bar = card.kind.bar().0;
    let movers = &s.movers[..s.n];
    let fixed = card.kind == Kind::Fixed;
    // The bit that says to take the size stays set: without it the card would not take the old one.
    let back = size_value(card.own_size.trailing_zeros() - 20);
    let armed = fixed && s.marked == MARK;
    let mut sized = !armed;
    if s.tried {
        decode(card, movers, false);
        if armed {
            // SAFETY: as the caller says; the bridges above the card are on since `open`.
            let now = unsafe { size_write(card, o.at, back) };
            // A card that took nothing still says what it said at first.
            sized = now == Some(back) || now == Some(card.stock);
        }
        if s.moved {
            for p in card.ports() {
                window_write(p.dev.io, p.pref[0], p.pref[1], p.pref[2], o.at < p.window.base);
            }
        }
        if !fixed {
            gpu.write(card.control_at, card.control);
        }
    }
    let own = if s.tried { window_size(card, card.lo, card.hi) } else { Some(card.own_size) };
    if s.tried {
        for m in movers {
            cfg_write(m.io, m.off, m.lo);
            cfg_write(m.io, m.off + 4, m.hi);
        }
        if card.kind.armed() {
            gpu.write(SIZE_OVERRIDE, card.stock);
        }
    }
    control_back(card, &s.controls);
    if !s.tried {
        return control_same(card, &s.controls);
    }
    let strap = card.kind.armed();
    let mut same = own == Some(card.own_size)
        && sized
        && card.ports().iter().all(|p| [0x24, 0x28, 0x2c].iter().zip(&p.pref).all(|(&off, &v)| cfg(p.dev.io, off) == Some(v)))
        && control_same(card, &s.controls)
        && (fixed || gpu.read(card.control_at) == Some(card.control))
        && (!strap || gpu.read(SIZE_OVERRIDE) == Some(card.stock))
        && gpu.read(bar) == Some(card.lo)
        && gpu.read(bar + 4) == Some(card.hi);
    for m in movers {
        same &= cfg(m.io, m.off) == Some(m.lo) && cfg(m.io, m.off + 4) == Some(m.hi);
    }
    if same {
        // A bridge that was off stays on until the first pixel is back.
        for m in movers.iter().filter(|m| m.io != gpu.io) {
            command_write(m.io, if m.bridge { m.command | 2 } else { m.command });
        }
        if !s.there() {
            command_write(gpu.io, card.command | 2);
            // SAFETY: the card's memory and the window are at home again, decoding on.
            unsafe { poke(card.home(), s.under) };
        }
        command_write(gpu.io, card.command);
        for p in card.ports().iter().filter(|p| p.command & 2 == 0) {
            command_write(p.dev.io, p.command);
        }
    }
    same
}
