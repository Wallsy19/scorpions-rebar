//! Scorpion's Rebar Setup: puts the program on a USB stick or an empty partition, so that nobody
//! has to format, unpack or type anything. The window is in `main.rs`; this is all that is behind it.

pub mod amd;
pub mod disks;
pub mod package;
pub mod pc;
pub mod steps;
pub mod targets;
pub mod win;
pub mod work;

#[cfg(test)]
mod tests;
