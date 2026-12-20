//! Scorpion's Rebar Games: Windows shows here whether the card's big window is open, which games
//! NVIDIA's driver lets use it, and what that does to their frame rate. The window itself is in
//! `main.rs`; this is all that is behind it.

pub mod card;
pub mod driver;
pub mod find;
pub mod fps;
pub mod guide;
pub mod report;
pub mod store;
pub mod switch;
pub mod sys;
/// The parts of Windows that the setup calls too.
#[path = "../../setup/src/win.rs"]
pub mod win;

#[cfg(test)]
mod tests;
