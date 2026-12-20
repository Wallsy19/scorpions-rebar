//! The scorpion in the top left corner of the screen, with the project's page under it: drawn once
//! at the start. The text goes in the middle. Only pixels on the screen change.

use crate::uefi::*;
use core::ffi::c_void;
use core::ptr::null_mut;

/// 1440 x 1440 pixels in 64 colours, made by `logo/pack.py`: width, height, the number of colours,
/// their red, green and blue, then the pixels as runs of colour numbers. Drawn smaller.
static LOGO: &[u8] = include_bytes!("logo.bin");

/// The project's page, under the logo.
pub const LINK: &str = "github.com/Wallsy19/scorpions-rebar";
/// A character on the firmware's screen, in pixels: the size UEFI's own font has.
const GLYPH: (usize, usize) = (8, 19);
/// The logo's distance from the screen's edges, in pixels.
const PAD: usize = 24;
/// The text's width, in columns.
const BLOCK: usize = 50;

/// Where things go on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// The logo's left and top edge and its size, in pixels, if it is drawn.
    pub logo: Option<(usize, usize, usize)>,
    /// The project's page: column and row.
    pub link: (usize, usize),
    /// The text's first column and row, and its width in columns.
    pub text: (usize, usize, usize),
}

/// The layout for a console of `cols` x `rows` characters on a screen of `pixels`, if known: the
/// text in the middle, a third of the way down; the logo, a third of the screen high, in the top
/// left corner, with the page under it. The firmware puts the characters in the middle of the
/// screen. Where they cover the logo, text that scrolls would take it along: that needs 40 rows.
/// The logo is left out where the text would cover it.
pub fn layout(pixels: Option<(usize, usize)>, cols: usize, rows: usize) -> Layout {
    let (gw, gh) = GLYPH;
    let width = BLOCK.min(cols.saturating_sub(1));
    let margin = (cols - width.min(cols)) / 2;
    let first = if rows >= 30 { rows / 3 } else { 2.min(rows.saturating_sub(1)) };
    let mut l = Layout { logo: None, link: (0, 0), text: (margin, first, width) };
    let Some((w, h)) = pixels else { return l };
    if cols * gw > w || rows * gh > h {
        return l;
    }
    let (left, top) = ((w - cols * gw) / 2, (h - rows * gh) / 2);
    let size = h / 3;
    let end = PAD + size;
    let covered = PAD < left + cols * gw && PAD < top + rows * gh && end > left && end > top;
    if size < 160 || left + margin * gw < end + 2 * gw || (covered && rows < 40) {
        return l;
    }
    l.logo = Some((PAD, PAD, size));
    let (x, y) = ((PAD + size / 2).saturating_sub(LINK.len() * gw / 2), end + gh / 2);
    if x >= left && y >= top {
        let (col, row) = ((x - left).div_ceil(gw), (y - top).div_ceil(gh));
        if row < rows && col + LINK.len() < margin {
            l.link = (col, row);
        }
    }
    l
}

/// The logo's width, height, colours (as `u32`: red in bits 23:16, green 15:8, blue 7:0) and runs.
fn parts() -> Option<(usize, usize, [u32; 256], &'static [u8])> {
    let w = usize::from(u16::from_le_bytes([*LOGO.first()?, *LOGO.get(1)?]));
    let h = usize::from(u16::from_le_bytes([*LOGO.get(2)?, *LOGO.get(3)?]));
    let n = usize::from(*LOGO.get(4)?);
    let palette = LOGO.get(5..5 + 3 * n)?;
    let mut colours = [0u32; 256];
    for (c, [r, g, b]) in colours.iter_mut().zip(palette.as_chunks::<3>().0) {
        *c = (u32::from(*r) << 16) | (u32::from(*g) << 8) | u32::from(*b);
    }
    Some((w, h, colours, LOGO.get(5 + 3 * n..)?))
}

/// The runs into `out`: a byte b below 128 is the next byte b + 1 times, one of 128 or more the next
/// b - 127 bytes as they are. Whether they fill `out` exactly.
pub fn unpack(runs: &[u8], out: &mut [u8]) -> bool {
    let (mut i, mut o) = (0, 0);
    while i < runs.len() {
        let b = usize::from(runs[i]);
        let (len, from) = if b < 128 { (b + 1, None) } else { (b - 127, Some(i + 1)) };
        let Some(to) = out.get_mut(o..o + len) else { return false };
        match from {
            None => {
                let Some(&v) = runs.get(i + 1) else { return false };
                to.fill(v);
                i += 2;
            }
            Some(f) => {
                let Some(src) = runs.get(f..f + len) else { return false };
                to.copy_from_slice(src);
                i = f + len;
            }
        }
        o += len;
    }
    o == out.len()
}

/// Row `y` of the logo at `size` x `size` pixels, from its `w` x `h` colour numbers: averaged over
/// the pixels each one covers when smaller, between the four nearest when bigger.
pub fn row(pixels: &[u8], w: usize, h: usize, colours: &[u32; 256], size: usize, y: usize, out: &mut [u32]) {
    let channel = |c: u32, s: u32| (c >> s) & 0xff;
    if size <= w {
        let (y0, y1) = (y * h / size, ((y + 1) * h / size).max(y * h / size + 1).min(h));
        for (x, px) in out.iter_mut().enumerate().take(size) {
            let (x0, x1) = (x * w / size, ((x + 1) * w / size).max(x * w / size + 1).min(w));
            let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
            for sy in y0..y1 {
                for &i in &pixels[sy * w + x0..sy * w + x1] {
                    let c = colours[usize::from(i)];
                    (r, g, b) = (r + channel(c, 16), g + channel(c, 8), b + channel(c, 0));
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            *px = ((r / n) << 16) | ((g / n) << 8) | (b / n);
        }
    } else {
        // In 1/65536 of a source pixel: the centre of the target pixel, on the source.
        let at = |t: usize, src: usize| ((2 * t + 1) * src * 0x8000 / size).saturating_sub(0x8000);
        let fy = at(y, h);
        let (y0, wy) = ((fy >> 16).min(h - 1), (fy & 0xffff) as u32);
        let y1 = (y0 + 1).min(h - 1);
        for (x, px) in out.iter_mut().enumerate().take(size) {
            let fx = at(x, w);
            let (x0, wx) = ((fx >> 16).min(w - 1), (fx & 0xffff) as u32);
            let x1 = (x0 + 1).min(w - 1);
            let c = |sx: usize, sy: usize| colours[usize::from(pixels[sy * w + sx])];
            let (a, b, c2, d) = (c(x0, y0), c(x1, y0), c(x0, y1), c(x1, y1));
            let mut v = 0;
            for s in [16, 8, 0] {
                let top = channel(a, s) * (0x10000 - wx) + channel(b, s) * wx;
                let bottom = channel(c2, s) * (0x10000 - wx) + channel(d, s) * wx;
                let mixed = ((u64::from(top) * u64::from(0x10000 - wy) + u64::from(bottom) * u64::from(wy)) >> 32) as u32;
                v |= mixed << s;
            }
            *px = v;
        }
    }
}

/// The screen the text goes to: the console's own, which draws on every screen, or else the
/// firmware's first.
///
/// # Safety
/// `bs` is the firmware's, `console` its console's handle.
unsafe fn screen(bs: &BootServices, console: Handle) -> *mut Gop {
    // SAFETY: as the caller says; the list of handles is the firmware's, freed again.
    unsafe {
        let mut p: *mut c_void = null_mut();
        if (bs.handle_protocol)(console, &GRAPHICS_OUTPUT, &mut p) == 0 && !p.is_null() {
            return p.cast();
        }
        let (mut handles, mut count): (*mut Handle, usize) = (null_mut(), 0);
        if (bs.locate_handle_buffer)(BY_PROTOCOL, &GRAPHICS_OUTPUT, null_mut(), &mut count, &mut handles) != 0 || handles.is_null() {
            return null_mut();
        }
        if count == 0 || (bs.handle_protocol)(*handles, &GRAPHICS_OUTPUT, &mut p) != 0 {
            p = null_mut();
        }
        (bs.free_pool)(handles.cast());
        p.cast()
    }
}

/// The screen's width and height in pixels, if the logo can be drawn on it.
///
/// # Safety
/// `st` is the firmware's system table, before ExitBootServices.
pub unsafe fn pixels(st: &SystemTable) -> Option<(usize, usize)> {
    // SAFETY: as the caller says.
    unsafe {
        let gop = screen(&*st.boot, st.console_out_handle);
        if gop.is_null() || (*gop).blt.is_none() || (*gop).mode.is_null() || (*(*gop).mode).info.is_null() {
            return None;
        }
        let info = &*(*(*gop).mode).info;
        Some((info.width as usize, info.height as usize))
    }
}

/// Draws the logo at `x`, `y`, `size` x `size` pixels, on the screen the text goes to. Whether it
/// was drawn.
///
/// # Safety
/// `st` is the firmware's system table, before ExitBootServices.
pub unsafe fn draw(st: &SystemTable, (x0, y0, size): (usize, usize, usize)) -> bool {
    // SAFETY: as the caller says; the buffers are the firmware's, freed again.
    unsafe {
        let bs = &*st.boot;
        let gop = screen(bs, st.console_out_handle);
        let Some(blt) = gop.as_ref().and_then(|g| g.blt) else { return false };
        let Some((w, h, colours, runs)) = parts() else { return false };
        let (mut pixels, mut line): (*mut c_void, *mut c_void) = (null_mut(), null_mut());
        if (bs.allocate_pool)(LOADER_DATA, w * h, &mut pixels) != 0 || pixels.is_null() {
            return false;
        }
        let drawn = (bs.allocate_pool)(LOADER_DATA, size * 4, &mut line) == 0 && !line.is_null() && {
            let pixels = core::slice::from_raw_parts_mut(pixels.cast::<u8>(), w * h);
            let out = core::slice::from_raw_parts_mut(line.cast::<u32>(), size);
            unpack(runs, pixels) && {
                for y in 0..size {
                    row(pixels, w, h, &colours, size, y, out);
                    blt(gop, out.as_mut_ptr(), BUFFER_TO_VIDEO, 0, 0, x0, y0 + y, size, 1, 0);
                }
                true
            }
        };
        if !line.is_null() {
            (bs.free_pool)(line);
        }
        (bs.free_pool)(pixels);
        drawn
    }
}
