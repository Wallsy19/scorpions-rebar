//! The small speaker on the board, for starts that show nothing on the screen: one long beep when the
//! big window is open, two short ones when it is not. Many PCs have none: then it is silent.

use crate::cpu::{port_in, port_out};
use crate::uefi::BootServices;

/// The timer's channel for the speaker, its control, and the switches between the two.
const COUNT: u16 = 0x42;
const CONTROL: u16 = 0x43;
const GATE: u16 = 0x61;
/// The timer's 1193182 Hz over the 1000 Hz to hear.
const DIVISOR: [u8; 2] = 1193u16.to_le_bytes();

/// # Safety
/// `bs` is the firmware's.
pub unsafe fn good(bs: &BootServices) {
    // SAFETY: as the caller says.
    unsafe { tone(bs, 400) };
}

/// # Safety
/// `bs` is the firmware's.
pub unsafe fn bad(bs: &BootServices) {
    // SAFETY: as the caller says.
    unsafe {
        tone(bs, 150);
        (bs.stall)(150_000);
        tone(bs, 150);
    }
}

unsafe fn tone(bs: &BootServices, ms: usize) {
    // SAFETY: the speaker's ports, the same on every PC. Bits 2 and 3 of the gate are other switches, and
    // stay; the upper ones only tell something, and are written as 0.
    unsafe {
        let before = port_in(GATE);
        if before == 0xff {
            return;
        }
        let rest = before & 0x0c;
        // Channel 2, both bytes, a square wave.
        port_out(CONTROL, 0xb6);
        port_out(COUNT, DIVISOR[0]);
        port_out(COUNT, DIVISOR[1]);
        port_out(GATE, rest | 3);
        (bs.stall)(ms * 1000);
        port_out(GATE, rest);
    }
}
