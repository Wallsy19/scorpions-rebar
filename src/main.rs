//! Scorpion's Rebar: starts Windows or Linux with a window into the graphics card's memory as big
//! as that memory (Resizable BAR), where the BIOS does not offer it: on NVIDIA's Turing family (RTX
//! 20, GTX 16) through a register of the card, on RTX 30 and newer and on AMD's cards from the RX 400
//! series on with the sizes the card lists itself. Started from a USB stick or a small partition, through the PC's one-time boot menu. It
//! flashes nothing and installs nothing; a restart without it is a normal start.
//!
//! Copyright (C) 2026 Wallsy. PolyForm Strict License 1.0.0 plus the right to share exact copies
//! (LICENSE.md): under this name, with the credit, no sale. Changes only through this repository.
//!
//! uefi.rs: the firmware's interface; pc.rs: the PC as the firmware shows it; card.rs: the card and
//! its registers; place.rs: where the window can go; launch.rs: the only part that changes
//! anything; files.rs: the report and the systems' start programs; report.rs: the report's text and
//! the screen's; logo.rs: the scorpion and where things go on the screen; tests.rs: a simulated PC.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(test, allow(dead_code))]

mod card;
mod cpu;
mod files;
mod launch;
mod logo;
mod pc;
mod place;
mod report;
#[cfg(test)]
mod tests;
mod uefi;

use core::ffi::c_void;
use core::fmt::Write;
use core::ptr::{null, null_mut};
use files::{FAILED, NotSaved, REPORT, System};
use launch::Ended;
use report::{Both, GREEN, LIGHT_RED, Out, PLAIN, RED, Screen, Size, WHITE, YELLOW, mb};
use uefi::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What shim asks of every program it starts with Secure Boot on (SBAT, its "Secure Boot Advanced
/// Targeting"): the format's line, then this program's own, with its generation. A generation is
/// raised only if an older version must never start again under shim.
const SBAT_TEXT: &str = concat!(
    "sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md\n",
    "scorpions-rebar,1,Scorpion's Rebar,scorpions-rebar,",
    env!("CARGO_PKG_VERSION"),
    ",https://github.com/Wallsy19/scorpions-rebar\n",
);

const fn bytes<const N: usize>(s: &str) -> [u8; N] {
    let (mut a, b) = ([0; N], s.as_bytes());
    let mut i = 0;
    while i < N {
        a[i] = b[i];
        i += 1;
    }
    a
}

/// [`SBAT_TEXT`] in the program file's own `.sbat` section, where shim looks for it.
#[cfg(not(test))]
#[used]
#[unsafe(link_section = ".sbat")]
static SBAT: [u8; SBAT_TEXT.len()] = bytes(SBAT_TEXT);

#[cfg(not(test))]
#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: Handle, st: *mut SystemTable) -> Status {
    // SAFETY: the firmware passes its system table; boot services stay valid because this program
    // never exits them.
    unsafe { run(image, &*st) }
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {
        core::hint::spin_loop();
    }
}

/// What the person at the PC wants.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Choice {
    Big,
    Normal,
    Report,
}

/// # Safety
/// `st` is the firmware's system table, before ExitBootServices.
unsafe fn run(image: Handle, st: &SystemTable) -> Status {
    // SAFETY: as the caller says.
    unsafe {
        let bs = &*st.boot;
        // The firmware restarts a boot option that runs 5 minutes; this one may wait for a key.
        (bs.set_watchdog_timer)(0, 0, 0, null());
        let mut screen = Screen::new(st.con_out);
        let layout = screen.start().map(|(cols, rows)| logo::layout(logo::pixels(st), cols, rows));
        if let Some(at) = layout.and_then(|l| l.logo) {
            logo::draw(st, at);
        }
        title(&mut screen, layout);
        let own = files::own_partition(bs, image);

        // The report from the start: the systems found go into it first.
        let mut buf: *mut c_void = null_mut();
        let cap = 256 * 1024;
        let room = (bs.allocate_pool)(LOADER_DATA, cap, &mut buf) == 0 && !buf.is_null();
        let mut out = Out { buf: buf.cast(), cap: if room { cap } else { 0 }, len: 0 };
        header(st, &mut out);
        let mut list = [System::NONE; 9];
        let found = files::systems(bs, &*st.runtime, image, &mut out, &mut list);
        let list = &list[..found];

        // After a try that ended badly nothing happens by itself, so that a stick left in the PC
        // cannot go round in circles.
        let failed = own.is_some_and(|p| files::there(bs, p, FAILED));
        if failed {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "The last start with the big window did not work (the report is in {REPORT}).\n");
            screen.paint(PLAIN);
        }
        menu(&mut screen, list);
        let choice = if failed {
            let _ = writeln!(screen, "Press one of these keys.");
            ask(st, &mut screen, None)
        } else {
            ask(st, &mut screen, Some(10))
        };
        if failed {
            let _ = files::save(bs, own, FAILED, None);
        }
        if choice == Choice::Normal {
            return plain(image, st, &mut screen, list, "");
        }
        if !room {
            screen.paint(LIGHT_RED);
            let _ = writeln!(screen, "No memory for the report.");
            screen.paint(PLAIN);
            return plain(image, st, &mut screen, list, "");
        }

        let mut pc = pc::Pc::NEW;
        pc::look(st, &mut out, &mut pc);
        let plan = plan(bs, &mut out, &pc);
        let _ = writeln!(Both(&mut out, &mut screen));
        match &plan {
            Ok(p) => {
                screen.paint(GREEN);
                for o in p.cards() {
                    let _ = writeln!(
                        Both(&mut out, &mut screen),
                        "Card: {}, {} MB of memory. A window of {} fits at {:#x}.",
                        o.card.name,
                        o.card.memory.map_or(0, mb),
                        Size(o.give),
                        o.at
                    );
                    if o.card.sleeps_with_1_gb() {
                        let _ = writeln!(Both(&mut out, &mut screen), "It says it takes 1 GB at most, and gets no more: with more, such an RX 5600 XT does not wake from sleep in Windows.");
                    }
                }
                if p.cards().iter().any(|o| o.card.kind.needs_setting()) {
                    let _ = writeln!(Both(&mut out, &mut screen), "AMD's Windows driver uses it on this card only after a setting in Windows: Scorpion's Rebar Setup turns it on.");
                }
                screen.paint(YELLOW);
                for (name, why) in p.alone() {
                    let _ = writeln!(Both(&mut out, &mut screen), "Card: {name}: left alone, {why}.");
                }
            }
            Err(why) => {
                screen.paint(LIGHT_RED);
                let _ = writeln!(Both(&mut out, &mut screen), "No big window on this PC: {why}.");
            }
        }
        screen.paint(PLAIN);
        let drive = files::drive(bs, own);
        let saved = files::save(bs, own, REPORT, Some(&out));
        if choice == Choice::Report {
            let _ = writeln!(screen, "\nNothing was changed.");
            where_it_is(&mut screen, saved, &drive);
            return restart(st, &mut screen);
        }
        if saved.is_err() {
            where_it_is(&mut screen, saved, &drive);
            let _ = writeln!(screen, "It goes on without a report in 5 seconds.\n");
            (bs.stall)(5_000_000);
        }
        let plan = match plan {
            Ok(p) => p,
            Err(_) => return plain(image, st, &mut screen, list, "Nothing was changed. "),
        };
        // The system first: without it nothing is changed.
        let Some(target) = pick(st, &mut screen, list) else {
            return plain(image, st, &mut screen, &[], "Nothing was changed. ");
        };
        let program = match files::load(bs, image, &target) {
            Ok(h) => h,
            Err(why) => {
                screen.paint(LIGHT_RED);
                let _ = writeln!(screen, "{} was not started: {why}. Nothing was changed.", target.title());
                screen.paint(PLAIN);
                return restart(st, &mut screen);
            }
        };
        screen.paint(GREEN);
        let _ = writeln!(screen, "Starting {} with the window. The screen can stay dark for a minute or two.", target.title());
        screen.paint(PLAIN);
        let _ = writeln!(screen, "If nothing comes after 5 minutes: hold the power button, then start normally.");
        // A drive that cannot be written to was named above already.
        let mut keep = |o: &Out| {
            let _ = files::save(bs, own, REPORT, Some(o));
        };
        let mut start = || (bs.start_image)(program, null_mut(), null_mut());
        let ended = launch::launch(bs, &mut out, plan.cards(), target.os, &mut keep, &mut start);
        let _ = writeln!(out, "\nended: {ended:?}");
        let saved = files::save(bs, own, REPORT, Some(&out));
        let noted = files::save(bs, own, FAILED, Some(&out));
        screen.paint(LIGHT_RED);
        match ended {
            Ended::Untouched(why) | Ended::Back(why) => {
                let _ = writeln!(screen, "\nIt did not work: {why}. Everything was put back.");
                screen.paint(PLAIN);
                where_it_is(&mut screen, saved, &drive);
                next_time(&mut screen, noted);
                restart(st, &mut screen)
            }
            Ended::NotBack(why) => {
                // The screen may show nothing any more: it restarts by itself.
                let _ = writeln!(screen, "\nIt did not work: {why}. The PC restarts, which puts everything back.");
                screen.paint(PLAIN);
                where_it_is(&mut screen, saved, &drive);
                next_time(&mut screen, noted);
                (bs.stall)(5_000_000);
                reset(st)
            }
        }
    }
}

/// Where the report is, or why there is none and what to do about it.
fn where_it_is(screen: &mut Screen, saved: Result<(), NotSaved>, drive: &System) {
    match saved {
        Ok(()) => {
            let _ = writeln!(
                screen,
                "The report is {REPORT} on the drive this program was started from ({}). If Windows does not show that drive, it has no drive letter.",
                drive.place()
            );
        }
        Err(why) => {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "The report was NOT saved: {why}. For a report, put this program on a USB stick or partition formatted as FAT32.");
            screen.paint(PLAIN);
        }
    }
}

/// Without the note of a failed start, the next one goes on by itself again.
fn next_time(screen: &mut Screen, noted: Result<(), NotSaved>) {
    if noted.is_err() {
        screen.paint(YELLOW);
        let _ = writeln!(screen, "The next start cannot know about this either: take the stick out first, or press N there.");
        screen.paint(PLAIN);
    }
}

/// The project's page under the logo, then, in the middle, the name and what it does.
fn title(screen: &mut Screen, layout: Option<logo::Layout>) {
    if let Some(l) = layout {
        screen.at(l.link.0, l.link.1, 0);
    }
    let _ = writeln!(screen, "{}", logo::LINK);
    match layout {
        Some(l) => {
            screen.at(l.text.0, l.text.1, l.text.0);
            screen.width = l.text.2;
        }
        None => {
            let _ = writeln!(screen);
        }
    }
    screen.paint(LIGHT_RED);
    let _ = write!(screen, "SCORPION'S REBAR ");
    screen.paint(WHITE);
    let _ = writeln!(screen, "{VERSION}");
    screen.paint(PLAIN);
    let _ = writeln!(screen, "Resizable BAR, with nothing flashed");
    screen.paint(RED);
    screen.rule(35);
    screen.paint(PLAIN);
    let _ = writeln!(screen);
}

/// A key in yellow, then what it does.
fn key_line(screen: &mut Screen, key: impl core::fmt::Display, what: core::fmt::Arguments<'_>) {
    let _ = write!(screen, "  ");
    screen.paint(YELLOW);
    let _ = write!(screen, "{key}");
    screen.paint(WHITE);
    let _ = writeln!(screen, "{what}");
    screen.paint(PLAIN);
}

/// The keys, and what they start.
fn menu(screen: &mut Screen, list: &[System]) {
    if let [one] = list {
        key_line(screen, "ENTER", format_args!("  {} with the big window", one.title()));
        key_line(screen, "N", format_args!("      {} as always", one.title()));
    } else {
        if list.is_empty() {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "No Windows or Linux that starts through UEFI was found on this PC.\n");
            screen.paint(PLAIN);
        } else {
            let _ = write!(screen, "This PC can start");
            for (i, s) in list.iter().enumerate() {
                let _ = write!(screen, "{} {}", if i == 0 { ":" } else { "," }, s.title());
            }
            let _ = writeln!(screen, ". You choose which one after this.\n");
        }
        key_line(screen, "ENTER", format_args!("  start with the big window"));
        key_line(screen, "N", format_args!("      start as always"));
    }
    key_line(screen, "R", format_args!("      only a report; nothing is changed"));
    let _ = writeln!(screen);
}

/// # Safety
/// `st` is the firmware's system table.
unsafe fn header(st: &SystemTable, out: &mut Out) {
    let _ = write!(out, "Scorpion's Rebar {VERSION}\nFirmware: ");
    // SAFETY: the firmware's own string.
    unsafe {
        let mut v = st.firmware_vendor;
        for _ in 0..80 {
            if v.is_null() || *v == 0 {
                break;
            }
            let c = *v;
            let _ = out.write_char(if (0x20..0x7f).contains(&c) { c as u8 as char } else { '?' });
            v = v.add(1);
        }
    }
    let _ = writeln!(out, ", revision {:#x}, UEFI {}.{}", st.firmware_revision, st.hdr.revision >> 16, (st.hdr.revision & 0xffff) / 10);
    // Only read: with it on, this program was started through shim, from the Secure Boot stick.
    let (mut on, mut size) = (0u8, 1usize);
    let name = files::wide::<11>("SecureBoot");
    // SAFETY: the firmware's own variable, read into `on`.
    let status = unsafe { ((*st.runtime).get_variable)(name.as_ptr(), &GLOBAL_VARIABLE, null_mut(), &mut size, (&raw mut on).cast()) };
    let _ = writeln!(out, "Secure Boot: {}", match (status, on) {
        (0, 1) => "on",
        (0, _) => "off",
        _ => "not reported",
    });
}

/// The cards that get a window, each with its place and size, and the others with why each is left
/// alone.
struct Plan {
    open: [launch::Open; card::MAX],
    n: usize,
    alone: card::Found,
}

impl Plan {
    fn cards(&self) -> &[launch::Open] {
        &self.open[..self.n]
    }

    fn alone(&self) -> &[card::Alone] {
        self.alone.alone()
    }
}

const NO_PLACE: &str = "no free place above 4 GB that the firmware reaches; is Above 4G Decoding on in the BIOS setup?";

/// Every card with the place and the size of its window, or why none gets one (then why the first
/// card does not). Only reads.
///
/// # Safety
/// `bs` is the firmware's, `pc` what it showed.
unsafe fn plan(bs: &BootServices, out: &mut Out, pc: &pc::Pc) -> Result<Plan, &'static str> {
    // SAFETY: as the caller says.
    let found = unsafe { card::find(bs, out, pc)? };
    let many = found.cards().len() > 1;
    let mut p = Plan { open: [launch::Open::NONE; card::MAX], n: 0, alone: card::Found::NONE };
    for &(name, why) in found.alone() {
        p.alone.leave(name, why);
    }
    // Each window with the room behind it, kept out of the places of the next.
    let mut taken = [pc::Range::default(); card::MAX];
    let mut first = None;
    for (k, card) in found.cards().iter().enumerate() {
        if many {
            let _ = writeln!(out, "\n-- card {}: {} --", k + 1, card.name);
        }
        // SAFETY: as the caller says.
        match unsafe { place(bs, out, pc, card, &taken[..p.n]) } {
            Ok((at, give)) => {
                taken[p.n] = pc::Range { base: at, limit: at + ((1u64 << 20) << give) + place::BEHIND - 1 };
                p.open[p.n] = launch::Open { card: *card, at, give };
                p.n += 1;
            }
            Err(why) => {
                if many {
                    let _ = writeln!(out, "left alone: {why}");
                }
                first.get_or_insert(why);
                p.alone.leave(card.name, why);
            }
        }
    }
    match first {
        Some(why) if p.n == 0 => Err(why),
        _ => Ok(p),
    }
}

/// The place and the size of one card's window, away from what is `taken`.
///
/// # Safety
/// As for [`plan`].
unsafe fn place(bs: &BootServices, out: &mut Out, pc: &pc::Pc, card: &card::Card, taken: &[pc::Range]) -> Result<(u64, u32), &'static str> {
    // SAFETY: as the caller says.
    let map = unsafe { place::map(bs, out, pc, card, taken)? };
    // A window smaller than the card's memory still helps; at least four times its own, and one
    // the card can take. A smaller one where Windows takes it goes before a bigger one elsewhere.
    let want = card.wanted();
    for &within in map.parts() {
        for give in (want.saturating_sub(2).max(10)..=want).rev() {
            if card.takes(give) && (1u64 << 20) << give >= card.own_size * 4 && let Some(at) = place::choose(out, &map, card, give, within) {
                return Ok((at, give));
            }
        }
    }
    Err(NO_PLACE)
}

/// Starts a system with nothing changed.
///
/// # Safety
/// As for [`run`].
unsafe fn plain(image: Handle, st: &SystemTable, screen: &mut Screen, list: &[System], before: &str) -> Status {
    // SAFETY: as the caller says.
    unsafe {
        let Some(target) = pick(st, screen, list) else {
            screen.paint(YELLOW);
            let _ = writeln!(
                screen,
                "{before}No Windows or Linux that starts through UEFI was found on this PC. Windows installed the old way (Legacy) can be started from here too: see \"Windows installed the old way\" at github.com/Wallsy19/scorpions-rebar"
            );
            screen.paint(PLAIN);
            return restart(st, screen);
        };
        let bs = &*st.boot;
        screen.paint(WHITE);
        let _ = writeln!(screen, "{before}Starting {} as always.", target.title());
        screen.paint(PLAIN);
        match files::load(bs, image, &target) {
            Ok(h) => {
                let status = (bs.start_image)(h, null_mut(), null_mut());
                screen.paint(LIGHT_RED);
                let _ = writeln!(screen, "{} did not start: status {status:#x}.", target.title());
            }
            Err(why) => {
                screen.paint(LIGHT_RED);
                let _ = writeln!(screen, "{} was not started: {why}.", target.title());
            }
        }
        screen.paint(PLAIN);
        restart(st, screen)
    }
}

/// Which system, if there is more than one; the first after 15 seconds.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn pick(st: &SystemTable, screen: &mut Screen, list: &[System]) -> Option<System> {
    if list.len() < 2 {
        return list.first().copied();
    }
    let _ = writeln!(screen, "\nWhich one?");
    for (i, s) in list.iter().enumerate() {
        key_line(screen, i + 1, format_args!("  {}, {}", s.title(), s.place()));
    }
    // SAFETY: as the caller says.
    let key = unsafe { key(st, Some(15), |c| (b'1'..b'1' + list.len() as u8).contains(&c), |left| countdown(screen, "number 1", left)) };
    let _ = writeln!(screen);
    Some(list[key.map_or(0, |c| usize::from(c - b'1'))])
}

/// The choice at the start; no key within `seconds`: the big window.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn ask(st: &SystemTable, screen: &mut Screen, seconds: Option<u32>) -> Choice {
    // SAFETY: as the caller says.
    let key = unsafe { key(st, seconds, |c| matches!(c, b'\r' | b'N' | b'R'), |left| countdown(screen, "the big window", left)) };
    if seconds.is_some() {
        let _ = writeln!(screen);
    }
    match key {
        Some(b'N') => Choice::Normal,
        Some(b'R') => Choice::Report,
        _ => Choice::Big,
    }
}

/// What comes without a key, and in how many seconds, over the line's last count.
fn countdown(screen: &mut Screen, what: &str, left: u32) {
    let _ = write!(screen, "\rWithout a key, {what} in ");
    screen.paint(YELLOW);
    let _ = write!(screen, "{left}");
    screen.paint(PLAIN);
    let _ = write!(screen, " seconds.  ");
    screen.flush();
}

/// The first key that `wanted` takes, in upper case; `None` after `seconds`. Keys pressed before
/// (the boot menu's own) do not count. `tick` hears the seconds left, at the start and after each.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn key(st: &SystemTable, seconds: Option<u32>, wanted: impl Fn(u8) -> bool, mut tick: impl FnMut(u32)) -> Option<u8> {
    // SAFETY: as the caller says.
    unsafe {
        let (bs, input) = (&*st.boot, st.con_in);
        (bs.stall)(300_000);
        for _ in 0..64 {
            let mut key = InputKey { scan_code: 0, unicode_char: 0 };
            if ((*input).read_key_stroke)(input, &mut key) != 0 {
                break;
            }
        }
        let mut tenths = 0;
        if let Some(s) = seconds {
            tick(s);
        }
        while seconds.is_none_or(|s| tenths < s * 10) {
            let mut key = InputKey { scan_code: 0, unicode_char: 0 };
            if ((*input).read_key_stroke)(input, &mut key) == 0 {
                let c = (key.unicode_char as u8).to_ascii_uppercase();
                if key.unicode_char < 0x80 && wanted(c) {
                    return Some(c);
                }
            } else {
                (bs.stall)(100_000);
                tenths += 1;
                if let Some(s) = seconds
                    && tenths % 10 == 0
                    && tenths < s * 10
                {
                    tick(s - tenths / 10);
                }
            }
        }
    }
    None
}

/// Waits for a key, then restarts the PC.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn restart(st: &SystemTable, screen: &mut Screen) -> Status {
    screen.paint(WHITE);
    let _ = writeln!(screen, "Press any key to restart the PC.");
    screen.paint(PLAIN);
    // SAFETY: as the caller says.
    unsafe {
        key(st, None, |_| true, |_| {});
        reset(st)
    }
}

/// # Safety
/// `st` is the firmware's system table.
unsafe fn reset(st: &SystemTable) -> ! {
    // SAFETY: as the caller says.
    unsafe { ((*st.runtime).reset_system)(RESET_COLD, 0, 0, null()) }
}
