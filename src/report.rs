//! The report file's text, and the firmware's screen.

use crate::uefi::TextOutput;
use core::fmt::{self, Write};

/// The report file's text: `\n` becomes `\r\n`.
pub struct Out {
    pub buf: *mut u8,
    pub cap: usize,
    pub len: usize,
}

impl Out {
    fn push(&mut self, b: u8) {
        if self.len < self.cap {
            // SAFETY: within the `cap` bytes allocated for it.
            unsafe { self.buf.add(self.len).write(b) };
            self.len += 1;
        }
    }
}

impl Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() {
            if b == b'\n' {
                self.push(b'\r');
            }
            self.push(b);
        }
        Ok(())
    }
}

/// Colours of the text, on black.
pub const PLAIN: usize = 0x07;
pub const WHITE: usize = 0x0f;
pub const RED: usize = 0x04;
pub const LIGHT_RED: usize = 0x0c;
pub const YELLOW: usize = 0x0e;
pub const GREEN: usize = 0x0a;

/// The text's width where the screen's size is not known.
pub const TEXT: usize = 100;

/// The firmware's console. Lines start at [`Screen::margin`] and are broken between words before
/// [`Screen::width`] columns past it.
pub struct Screen {
    out: *mut TextOutput,
    /// The column the next character goes to, past the margin.
    col: usize,
    pub margin: usize,
    pub width: usize,
    /// The word being written, shown once it is whole, on this line or the next.
    word: [u16; 64],
    n: usize,
}

impl Screen {
    pub fn new(out: *mut TextOutput) -> Screen {
        Screen { out, col: 0, margin: 0, width: TEXT, word: [0; 64], n: 0 }
    }

    /// An empty screen in plain colours, without the blinking cursor. Its columns and rows, if the
    /// firmware says, and if it can put text anywhere on it.
    pub fn start(&mut self) -> Option<(usize, usize)> {
        let o = self.out;
        // SAFETY: the firmware's console.
        unsafe {
            ((*o).set_attribute)(o, PLAIN);
            ((*o).clear_screen)(o);
            ((*o).enable_cursor)(o, 0);
            let (mut cols, mut rows) = (0, 0);
            let mode = (*o).mode;
            let known = !mode.is_null()
                && ((*o).query_mode)(o, (*mode).mode as usize, &mut cols, &mut rows) == 0
                && cols > 1
                && rows > 1
                && ((*o).set_cursor_position)(o, 0, 0) == 0;
            self.col = 0;
            known.then(|| {
                self.width = TEXT.min(cols - 1);
                (cols, rows)
            })
        }
    }

    /// What is written next starts at `col` and `row`, and so do the lines after it, from `margin`.
    pub fn at(&mut self, col: usize, row: usize, margin: usize) {
        self.flush();
        // SAFETY: the firmware's console.
        unsafe { ((*self.out).set_cursor_position)(self.out, col, row) };
        (self.col, self.margin) = (0, margin);
    }

    /// The next line, at the margin.
    fn next_line(&mut self) {
        self.send(&[13, 10]);
        self.back_to_margin();
    }

    /// The margin of the line the cursor is on.
    fn back_to_margin(&mut self) {
        self.col = 0;
        let o = self.out;
        // SAFETY: the firmware's console.
        unsafe {
            if self.margin > 0 && !(*o).mode.is_null() {
                ((*o).set_cursor_position)(o, self.margin, (*(*o).mode).cursor_row as usize);
            } else if self.margin == 0 {
                self.send(&[13]);
            }
        }
    }

    /// What is written next comes in `colour`.
    pub fn paint(&mut self, colour: usize) {
        self.flush();
        // SAFETY: the firmware's console.
        unsafe { ((*self.out).set_attribute)(self.out, colour) };
    }

    /// A line across the text, and the next line.
    pub fn rule(&mut self, len: usize) {
        self.flush();
        let mut line = [0x2500u16; 64];
        let len = len.min(self.width).min(line.len() - 3);
        line[len] = 0;
        // SAFETY: the firmware's console, strings ended by 0.
        unsafe {
            if ((*self.out).test_string)(self.out, line.as_ptr()) != 0 {
                line[..len].fill(u16::from(b'-'));
            }
            ((*self.out).output_string)(self.out, line.as_ptr());
        }
        self.next_line();
    }

    /// Shows the word written last.
    pub fn flush(&mut self) {
        if self.n == 0 {
            return;
        }
        if self.col > 0 && self.col + self.n > self.width {
            self.next_line();
        }
        let (word, n) = (self.word, self.n);
        self.send(&word[..n]);
        self.col += n;
        self.n = 0;
    }

    fn send(&self, s: &[u16]) {
        let mut chunk = [0u16; 128];
        for part in s.chunks(chunk.len() - 1) {
            chunk[..part.len()].copy_from_slice(part);
            chunk[part.len()] = 0;
            // SAFETY: the firmware's console, a string ended by 0.
            unsafe { ((*self.out).output_string)(self.out, chunk.as_ptr()) };
        }
    }
}

impl Write for Screen {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            match c {
                '\n' => {
                    self.flush();
                    self.next_line();
                }
                '\r' => {
                    self.flush();
                    self.back_to_margin();
                }
                ' ' => {
                    self.flush();
                    if self.col < self.width {
                        self.send(&[32]);
                        self.col += 1;
                    }
                }
                _ => {
                    if self.n == self.word.len() {
                        self.flush();
                    }
                    self.word[self.n] = if (c as u32) < 0x80 { c as u16 } else { u16::from(b'?') };
                    self.n += 1;
                }
            }
        }
        Ok(())
    }
}

/// Writes to the report and the screen at once.
pub struct Both<'a>(pub &'a mut Out, pub &'a mut Screen);

impl Write for Both<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.0.write_str(s)?;
        self.1.write_str(s)
    }
}

/// A value read, or `-` when the read failed.
pub struct Hex(pub Option<u32>);

impl fmt::Display for Hex {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(v) => write!(f, "{v:#010x}"),
            None => f.write_str("-"),
        }
    }
}

/// `1 MB << n` as text.
pub struct Size(pub u32);

impl fmt::Display for Size {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            b @ 0..=9 => write!(f, "{} MB", 1u64 << b),
            b @ 10..=19 => write!(f, "{} GB", 1u64 << (b - 10)),
            b => write!(f, "2^{b} MB"),
        }
    }
}

pub fn mb(bytes: u64) -> u64 {
    bytes >> 20
}
