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

/// The firmware's console.
pub struct Screen(pub *mut TextOutput);

impl Screen {
    fn send(&self, chunk: &mut [u16; 128], n: &mut usize) {
        chunk[*n] = 0;
        // SAFETY: the firmware's console, a string ended by 0.
        unsafe { ((*self.0).output_string)(self.0, chunk.as_ptr()) };
        *n = 0;
    }
}

impl Write for Screen {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut chunk = [0u16; 128];
        let mut n = 0;
        for c in s.chars() {
            let c = if (c as u32) < 0x80 { c as u16 } else { u16::from(b'?') };
            if n + 2 >= chunk.len() {
                self.send(&mut chunk, &mut n);
            }
            if c == u16::from(b'\n') {
                chunk[n] = u16::from(b'\r');
                n += 1;
            }
            chunk[n] = c;
            n += 1;
        }
        if n > 0 {
            self.send(&mut chunk, &mut n);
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
