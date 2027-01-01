//! Scorpion's Rebar: starts Windows or Linux with a window into the graphics card's memory as big
//! as that memory (Resizable BAR), where the BIOS does not offer it: on NVIDIA's Turing family (RTX
//! 20, GTX 16) and, as a first try, on Pascal and Volta (GTX 10, Titan V) through a register of the card,
//! on RTX 30 and newer, on AMD's cards from the RX 400
//! series on and on Intel's Arc with the sizes the card lists itself. Started from a USB stick or a small partition, through the PC's one-time boot menu. It
//! flashes nothing and installs nothing; a restart without it is a normal start.
//!
//! Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
//! Copyright (C) 2026 Wallsy. GNU General Public License, version 3 (LICENSE.md), with additional
//! terms under its section 7 (CREDIT.md): the line above stays in every copy and changed version.
//!
//! uefi.rs: the firmware's interface; pc.rs: the PC as the firmware shows it; card.rs: the card and
//! its registers; place.rs: where the window can go; launch.rs: the only part that changes
//! anything; files.rs: the report and the systems' start programs; report.rs: the report's text and
//! the screen's; logo.rs: the scorpion and where things go on the screen; wake.rs: what
//! Windows needs to wake the PC from sleep; tests.rs: a simulated PC.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(test), no_main)]
#![cfg_attr(test, allow(dead_code))]

mod aml;
mod beep;
mod cache;
mod card;
mod clock;
mod cpu;
mod entries;
mod files;
mod launch;
mod logo;
mod pc;
mod place;
mod report;
mod root;
#[cfg(test)]
mod tests;
mod uefi;
mod wake;

use clock::{AGAIN, Clock, STARTED, When};
use core::ffi::c_void;
use core::fmt::Write;
use core::ptr::{null, null_mut};
use files::{FAILED, NotSaved, REPORT, Start, System};
use launch::Ended;
use report::{Both, GREEN, LIGHT_RED, NONE, Out, PLAIN, RED, RESULT, Screen, Size, WHITE, YELLOW, mb};
use uefi::*;

/// What the owner of a PC with nothing above 4 GB reads before the first big window.
const UNTOLD: &str = "This is new. It works with Windows and Linux on about 15 PCs so far, four of them with an AMD processor. If the BIOS setup has a setting named Above 4G Decoding and it is off, turn that on instead: it is the better way. Is it on already, or not there? Then go on here: this program changes a small piece of the board's own tables in memory, which a restart forgets. If the PC crashes, restarts by itself or stays dark for 5 minutes, hold the power button, take the stick out and start again: then all is as before. Save your work often, and do not let the PC sleep. Nobody knows yet whether programs against cheating in online games mind it.";

/// What the owner of a laptop reads there too.
const UNTOLD_LAPTOP: &str = "Only one laptop has tried this so far, and it works there. If it works on yours, or if it does not, please send the report.";

/// What the owner of a GTX 10 or a Titan V reads before the first big window.
const UNTRIED: &str = "This is new: as far as we know, only five kinds of these cards have run Windows with the big window so far: GTX 1060 6 GB, GTX 1070, GTX 1080, GTX 1080 Ti and Titan Xp. If Windows crashes or the screen stays dark for 5 minutes, hold the power button, take the stick out and start again: then all is as before. With the big window, save your work often and do not let the PC sleep.";

/// What the owner of an RTX 30 without Resizable BAR in its own firmware reads there.
const UNTRIED_30: &str = "This is new: this card's own firmware offers no big window, so the program asks for it another way. That works in Linux on two RTX 3080 with 20 GB, and nobody has tried it in Windows yet. If Windows crashes or the screen stays dark for 5 minutes, hold the power button, take the stick out and start again: then all is as before. With the big window, save your work often and do not let the PC sleep.";

/// Why another system than Windows gets no big window there on this card: nobody has started one with an Arc there.
const WINDOWS_ONLY: &str = "nothing lies above 4 GB on this PC, and there it works with Windows only so far on this card";

/// Why OpenCore gets none.
const MAC: &str = "OpenCore starts macOS, which works for sure with the small window only";

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Is this a test version, such as 1.9.8-test.1? What nobody has tried on a real PC yet runs in those only.
#[cfg(not(test))]
fn trial() -> bool {
    const TRIAL: bool = is_trial(VERSION);
    TRIAL
}
#[cfg(test)]
fn trial() -> bool {
    tests::TRIAL.get()
}

const fn is_trial(version: &str) -> bool {
    let (v, mut i) = (version.as_bytes(), 0);
    while i < v.len() {
        if v[i] == b'-' {
            return true;
        }
        i += 1;
    }
    false
}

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
        // Started by the PC itself, through the entry that the setup made in its boot list: then nobody
        // may be there to press a key, and a start that hangs must not come again and again.
        let start = files::by_own_entry(&*st.runtime);
        let by_itself = start != Start::Chosen;
        // Where it worked and is wanted every time, there is nothing to see, unless there is something
        // to say or somebody holds a key.
        let mut screen = Screen::new(st.con_out);
        screen.quiet = start == Start::Every;
        if !screen.quiet {
            open(st, &mut screen);
        }
        let own = files::own_partition(bs, image);

        // The report from the start: the systems found go into it first.
        let mut buf: *mut c_void = null_mut();
        let cap = 256 * 1024;
        let room = (bs.allocate_pool)(LOADER_DATA, cap, &mut buf) == 0 && !buf.is_null();
        // When the last start with the big window was: the report of it is still there.
        let last = match own {
            Some(p) if room => {
                let len = files::read(bs, p, REPORT, buf.cast(), cap);
                Clock::in_report(core::slice::from_raw_parts(buf.cast::<u8>(), len))
            }
            _ => None,
        };
        let mut out = Out { buf: buf.cast(), cap: if room { cap } else { 0 }, len: 0 };
        header(st, &mut out);
        let mut list = [System::NONE; 9];
        let found = files::systems(bs, &*st.runtime, image, &mut out, &mut list);
        let list = &list[..found];

        // After a try that ended badly nothing happens by itself, so that a stick left in the PC
        // cannot go round in circles.
        let failed = own.is_some_and(|p| files::there(bs, p, FAILED));
        let clock = Clock::now(&*st.runtime);
        let when = When(clock);
        // A laptop waits for a key when somebody chose the stick, as the warning has to be read first. The
        // setup makes its entry there only where Windows says that the card stays awake.
        let laptop = pc::mobile(st);
        let soon = by_itself && !failed && clock.zip(last).is_some_and(|(now, (last, _))| now.soon_after(last));
        // After a start by itself that failed or may have hung, the system starts as always by itself.
        // Where it worked before, Windows' own quick restarts are more likely than a hang: there the
        // second one in a row counts, and the first one shows itself and leaves time for N. On a laptop a
        // blue screen is more likely than that, and the first one counts.
        let again = last.is_some_and(|(_, again)| again);
        let careful = by_itself && (failed || clock.is_none() || soon && (start == Start::Once || again || laptop));
        if screen.quiet {
            let talk = failed || careful || soon || !room || own.is_none() || list.len() != 1;
            match if talk { Some(0) } else { held(st) } {
                None => {}
                Some(b'N') => return plain(image, st, &mut screen, list, ""),
                Some(_) => open(st, &mut screen),
            }
        }
        if failed {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "The last start with the big window did not work (the report is in {REPORT}).\n");
            screen.paint(PLAIN);
        }
        if soon && careful {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "The last start with the big window was less than 10 minutes ago. If it did not work, just wait: this time the PC starts as always. If all was well, press Enter.\n");
            screen.paint(PLAIN);
        } else if careful && !failed {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "This BIOS does not tell the time, so a start that hangs would not be noticed. That is why the big window does not come by itself here.\n");
            screen.paint(PLAIN);
        } else if soon {
            screen.paint(YELLOW);
            let _ = writeln!(screen, "The last start with the big window was less than 10 minutes ago. If it did not work, press N now. Or switch the PC off and on once more: then it starts as always by itself.\n");
            screen.paint(PLAIN);
        }
        if laptop {
            // Reported with NvStrapsReBar on a Razer Blade of 2019 (its issue #69).
            screen.paint(YELLOW);
            let _ = writeln!(screen, "A laptop: Windows can switch the graphics card off to save power. The big window can get lost then, and a blue screen is possible. With the big window, save your work often.\n");
            screen.paint(PLAIN);
        }
        if !screen.quiet {
            menu(&mut screen, list);
        }
        let key = if screen.quiet {
            None
        } else if laptop && !by_itself || failed && !careful {
            let _ = writeln!(screen, "Press one of these keys.");
            ask(st, &mut screen, None, format_args!(""))
        } else if careful {
            ask(st, &mut screen, Some(10), format_args!("{} as always", list.first().map_or("the system", System::title)))
        } else {
            ask(st, &mut screen, Some(10), format_args!("the big window"))
        };
        let choice = key.unwrap_or(if careful { Choice::Normal } else { Choice::Big });
        // Until somebody has seen it, the note stays.
        if failed && key.is_some() {
            let _ = files::save(bs, own, FAILED, None);
        }
        // Nobody may be looking: a start by itself is heard. Not where somebody chose the ordinary one.
        let fail = || {
            if by_itself {
                beep::bad(bs);
            }
        };
        if choice == Choice::Normal {
            if key.is_none() {
                fail();
                // Below the last report, which may be that of a hang. After a failure it says why already.
                if !failed && room && let Some(p) = own {
                    out.len = files::read(bs, p, REPORT, out.buf, out.cap);
                    let why = if soon { "the start before was less than 10 minutes ago and may have hung" } else { "this BIOS does not tell the time" };
                    let _ = writeln!(out, "\n{RESULT}{when}{NONE}{why}");
                    let _ = files::save(bs, own, REPORT, Some(&out));
                }
            }
            return plain(image, st, &mut screen, list, "");
        }
        if !room {
            fail();
            screen.paint(LIGHT_RED);
            let _ = writeln!(screen, "No memory for the report.");
            screen.paint(PLAIN);
            return plain(image, st, &mut screen, list, "");
        }

        if choice == Choice::Big && let Some(now) = clock {
            let _ = writeln!(out, "\n{STARTED}{now}{}", if soon && key.is_none() { AGAIN } else { "" });
        }
        let mut pc = pc::Pc::NEW;
        pc::look(st, &mut out, &mut pc);
        // A drive that cannot be written to is named below.
        let mut keep = |o: &Out| {
            let _ = files::save(bs, own, REPORT, Some(o));
        };
        let plan = plan(st, &mut out, &pc, &mut keep);
        // What ends a quiet start is there to be read.
        let quiet = screen.quiet;
        if quiet && plan.is_err() {
            open(st, &mut screen);
        }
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
                        let _ = writeln!(Both(&mut out, &mut screen), "It says it takes 1 GB at most, and gets no more: with more, some of these cards do not wake from sleep in Windows.");
                    }
                    if o.card.may_slow_down(o.give) {
                        let _ = writeln!(Both(&mut out, &mut screen), "The window is smaller than the card's memory. On an AMD card some games run slower with that: compare, and press N next time if yours do.");
                    }
                }
                if p.room.is_some() {
                    let _ = writeln!(Both(&mut out, &mut screen), "Nothing lies above 4 GB on this PC, so the system has to be told of that place in another way.");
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
                let _ = writeln!(out, "\n{RESULT}{when}{NONE}{why}");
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
        if saved.is_err() && by_itself && key.is_none() {
            if screen.quiet {
                open(st, &mut screen);
            }
            fail();
            where_it_is(&mut screen, saved, &drive);
            return plain_after(image, st, &mut screen, list, "Without it, a start that hangs would not be noticed, so the big window does not come by itself. Nothing was changed. ", quiet);
        }
        if saved.is_err() {
            where_it_is(&mut screen, saved, &drive);
            let _ = writeln!(screen, "It goes on without a report in 5 seconds.\n");
            (bs.stall)(5_000_000);
        }
        let plan = match plan {
            Ok(p) => p,
            Err(_) => {
                fail();
                return plain_after(image, st, &mut screen, list, "Nothing was changed. ", quiet);
            }
        };
        // On a GTX 10 or a Titan V, and with nothing above 4 GB, it is a first try. A stick in a PC that Windows restarts after a crash must
        // not go round in circles, and the warning has to be read first. (A start by itself has its own ways
        // to notice that.)
        let of = |kind| plan.cards().iter().any(|o| o.card.kind == kind);
        let (old, early) = (of(card::Kind::Fixed), of(card::Kind::Early));
        if start == Start::Chosen && (plan.cards().iter().any(|o| o.card.kind.untried()) || plan.room.is_some()) {
            screen.paint(YELLOW);
            let untold = plan.room.is_some();
            for (text, _) in [(UNTRIED, old), (UNTRIED_30, early), (UNTOLD, untold), (UNTOLD_LAPTOP, untold && laptop)].iter().filter(|t| t.1) {
                let _ = writeln!(screen, "\n{text}");
            }
            screen.paint(PLAIN);
            let _ = writeln!(screen);
            let _ = writeln!(screen, "Press ENTER for the big window, or N to start as always.");
            if ask(st, &mut screen, None, format_args!("")) != Some(Choice::Big) {
                let _ = writeln!(out, "\n{RESULT}{when}{NONE}it was not wanted this time");
                let _ = files::save(bs, own, REPORT, Some(&out));
                return plain(image, st, &mut screen, list, "Nothing was changed. ");
            }
        }
        // The system first: without it nothing is changed.
        let Some(target) = pick(st, &mut screen, list) else {
            return plain(image, st, &mut screen, &[], "Nothing was changed. ");
        };
        // Intel's Arc waits for its first report from such a PC. OpenCore's own manual says of macOS that only the
        // smallest window works for sure.
        let arc = plan.cards().iter().any(|o| o.card.kind == card::Kind::Arc);
        let small = match target.os {
            files::Os::Mac => Some((MAC, "No big window this time: this starts macOS, which works for sure with the small window only. Nothing was changed. ")),
            files::Os::Linux | files::Os::Other if plan.room.is_some() && arc => {
                Some((WINDOWS_ONLY, "No big window this time: this BIOS puts nothing above 4 GB, and there it works with Windows only so far on this card. Nothing was changed. "))
            }
            _ => None,
        };
        if let Some((why, before)) = small {
            fail();
            let _ = writeln!(out, "\n{RESULT}{when}{NONE}{why}");
            let _ = files::save(bs, own, REPORT, Some(&out));
            return plain_after(image, st, &mut screen, core::slice::from_ref(&target), before, quiet);
        }
        let program = match files::load(bs, image, &target) {
            Ok(h) => h,
            Err(why) => {
                if screen.quiet {
                    open(st, &mut screen);
                }
                fail();
                let _ = writeln!(out, "\n{RESULT}{when}{NONE}{why}");
                let _ = files::save(bs, own, REPORT, Some(&out));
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
        let mut start = || {
            if by_itself {
                beep::good(bs);
            }
            (bs.start_image)(program, null_mut(), null_mut())
        };
        // The note has Windows' names, and nobody has tried it with Linux.
        let mut note = [0; 1024];
        let tables = (target.os == files::Os::Windows).then(|| {
            let len = own.map_or(0, |p| files::read(bs, p, wake::NOTE, note.as_mut_ptr(), note.len()));
            wake::install(st, &mut out, &pc, &note[..len], plan.cards(), laptop)
        });
        // Last of the tables, and before the window: where the system cannot be told, nothing is opened.
        let told = plan.room.map(|r| root::tell(st, &mut out, r));
        // The firmware's own calls for that, so before the launch holds its timer work.
        let added = plan.far.filter(|_| !matches!(told, Some(Err(_)))).map(|r| {
            let _ = writeln!(out, "\n== The firmware's page tables ==");
            cache::add_to_tables(st.boot, &mut out, r, &mut keep).ok_or(Ended::Untouched("the window's place could not be added to the firmware's page tables"))
        });
        let reached = plan.both.filter(|_| !matches!(told, Some(Err(_))) && !matches!(added, Some(Err(_)))).map(|r| {
            let _ = writeln!(out, "\n== The firmware's page tables and the processor's cache ==");
            cache::Bios::find(st, &mut out, &mut keep).map_err(Ended::Untouched)?.reach(&mut out, r, &mut keep)
        });
        let kept = plan.cached.filter(|_| !matches!(told, Some(Err(_))) && !matches!(added, Some(Err(_))) && !matches!(reached, Some(Err(_)))).map(|r| {
            let _ = writeln!(out, "\n== The processor's cache ==");
            cache::Bios::find(st, &mut out, &mut keep).map_err(Ended::Untouched)?.keep_out(&mut out, r, &mut keep)
        });
        let mut ended = match (&told, &added, &reached, &kept) {
            (Some(Err(why)), ..) => Ended::Untouched(why),
            (_, Some(Err(e)), ..) | (_, _, Some(Err(e)), _) | (.., Some(Err(e))) => *e,
            _ => launch::launch(bs, image, &mut out, plan.cards(), target.os, &format_args!("{RESULT}{when}the big window is open"), &mut keep, &mut start),
        };
        // Not where the PC restarts anyway: that lets the cache in too, and takes the mapping with it.
        if let Some(Ok(k)) = &kept
            && let Ended::Untouched(why) | Ended::Back(why) = ended
            && !k.let_in(&mut out, &mut keep)
        {
            ended = Ended::NotBack(why);
        }
        if let Some(Ok(k)) = &reached
            && let Ended::Untouched(why) | Ended::Back(why) = ended
            && !k.unmap(&mut out, &mut keep)
        {
            ended = Ended::NotBack(why);
        }
        if let Some(Ok(a)) = &added
            && let Ended::Untouched(_) | Ended::Back(_) = ended
        {
            a.take_out();
            let _ = writeln!(out, "the page tables are as they were");
        }
        if let Some(Ok(t)) = &told {
            t.take_back(st, &mut out);
        }
        if let Some(t) = &tables {
            t.take_back(&mut out, "sleep");
        }
        let _ = writeln!(out, "\nended: {ended:?}");
        let (Ended::Untouched(why) | Ended::Back(why) | Ended::NotBack(why)) = ended;
        let _ = writeln!(out, "\n{RESULT}{when}{NONE}{why}");
        let saved = files::save(bs, own, REPORT, Some(&out));
        let noted = files::save(bs, own, FAILED, Some(&out));
        fail();
        // Only text now, and none where the screen may be gone.
        if screen.quiet && !matches!(ended, Ended::NotBack(_)) {
            screen.start();
            title(&mut screen, None);
        }
        screen.paint(LIGHT_RED);
        match ended {
            Ended::Untouched(why) | Ended::Back(why) => {
                let _ = writeln!(screen, "\nIt did not work: {why}. Everything was put back.");
                screen.paint(PLAIN);
                where_it_is(&mut screen, saved, &drive);
                next_time(&mut screen, noted);
                // The next start is a careful one, and gets to the system without a key.
                restart_in(st, &mut screen, (by_itself && key.is_none()).then_some(30))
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

/// The screen with the logo and the name.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn open(st: &SystemTable, screen: &mut Screen) {
    // SAFETY: as the caller says.
    unsafe {
        let layout = screen.start().map(|(cols, rows)| logo::layout(logo::pixels(st), cols, rows));
        if let Some(at) = layout.and_then(|l| l.logo) {
            logo::draw(st, at);
        }
        title(screen, layout);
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
    /// Where the BIOS has nothing above 4 GB: the place of all windows, which the system has to be told.
    room: Option<pc::Range>,
    /// The place of the windows where the processor caches it: before one goes there, the cache has to be kept
    /// out.
    cached: Option<pc::Range>,
    /// The same where the firmware's page tables do not have it: before, it is added to them.
    far: Option<pc::Range>,
    /// The same where both is so.
    both: Option<pc::Range>,
}

impl Plan {
    fn cards(&self) -> &[launch::Open] {
        &self.open[..self.n]
    }

    fn alone(&self) -> &[card::Alone] {
        self.alone.alone()
    }
}

const NO_PLACE_FOR_ALL: &str = "no free place above 4 GB for a window as big as the card's memory, and Intel's driver uses no smaller one; is Above 4G Decoding on in the BIOS setup? If it is, or is not there, please send the report, scorpions-rebar.txt";
const NO_PLACE: &str = "no free place above 4 GB that the firmware reaches; is Above 4G Decoding on in the BIOS setup? If it is, or is not there, please send the report, scorpions-rebar.txt";

/// Every card with the place and the size of its window, or why none gets one (then why the first
/// card does not). Only reads (but see [`card::find`] for a card the firmware left off). `keep` saves the
/// report.
///
/// # Safety
/// `st` is the firmware's, `pc` what it showed.
unsafe fn plan(st: &SystemTable, out: &mut Out, pc: &pc::Pc, keep: &mut dyn FnMut(&Out)) -> Result<Plan, &'static str> {
    // SAFETY: as the caller says.
    let found = unsafe { card::find(&*st.boot, out, pc)? };
    let many = found.cards().len() > 1;
    let mut p = Plan { open: [launch::Open::NONE; card::MAX], n: 0, alone: card::Found::NONE, room: None, cached: None, far: None, both: None };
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
        match unsafe { place(st, out, pc, card, &taken[..p.n], keep) } {
            Ok((at, give, untold, cached, far)) => {
                let room = pc::Range { base: at, limit: at + ((1u64 << 20) << give) + place::BEHIND - 1 };
                taken[p.n] = room;
                let with = |all: &mut Option<pc::Range>| {
                    let a = all.unwrap_or(room);
                    *all = Some(pc::Range { base: a.base.min(room.base), limit: a.limit.max(room.limit) });
                };
                if untold {
                    with(&mut p.room);
                }
                match (cached, far) {
                    (true, true) => with(&mut p.both),
                    (true, false) => with(&mut p.cached),
                    (false, true) => with(&mut p.far),
                    (false, false) => {}
                }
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
    if let (Some(why), 0) = (first, p.n) {
        return Err(why);
    }
    if p.room.is_some() {
        // SAFETY: as the caller says.
        match unsafe { root::ready(st) } {
            Ok(name) => _ = writeln!(out, "the board's own tables: the system can be told of the place, for {}", name.escape_ascii()),
            Err(why) => {
                let _ = writeln!(out, "the board's own tables: {why}");
                // SAFETY: as the caller says.
                unsafe { root::describe(st, out) };
                pc::intel_ranges(out, pc);
                return Err(place::UNKNOWN);
            }
        }
    }
    Ok(p)
}

/// The place and the size of one card's window, away from what is `taken`, whether the system has to be told
/// of the place, whether the processor caches it, and whether the firmware's page tables do not reach it.
///
/// # Safety
/// As for [`plan`].
unsafe fn place(
    st: &SystemTable,
    out: &mut Out,
    pc: &pc::Pc,
    card: &card::Card,
    taken: &[pc::Range],
    keep: &mut dyn FnMut(&Out),
) -> Result<(u64, u32, bool, bool, bool), &'static str> {
    // SAFETY: as the caller says.
    let map = unsafe { place::map(&*st.boot, out, pc, card, taken)? };
    // A window smaller than the card's memory still helps; at least four times its own, and one
    // the card can take. A smaller one where Windows takes it goes before a bigger one elsewhere.
    // With Intel's driver a smaller one does not help.
    let want = card.wanted();
    let least = if card.kind.all_or_nothing() { want } else { want.saturating_sub(2).max(10) };
    // A place that the firmware's page tables do not have, and a cached one, only where there is no other. A cached
    // one only where the system is told of the place too: nothing else has been seen on a real PC.
    for (cached, far) in [(false, false), (false, true), (true, false), (true, true)].into_iter().filter(|&(c, _)| !c || map.untold) {
        let bios = if cached {
            cache::tell(out);
            // SAFETY: as the caller says.
            match unsafe { cache::Bios::find(st, out, keep) } {
                Ok(b) => Some(b),
                Err(why) => {
                    let _ = writeln!(out, "the cache cannot be kept out of a place there: {why}");
                    break;
                }
            }
        } else {
            None
        };
        let can = |room| bios.map_or(Ok(()), |b| b.can(room));
        let reach = |room| bios.map_or(Ok(()), |b| b.can_reach(room));
        for &within in map.parts() {
            for give in (least..=want).rev() {
                if card.takes(give) && (1u64 << 20) << give >= card.own_size * 4 && let Some(at) = place::choose(out, &map, card, give, within, cached.then_some(&can), far.then_some(&reach)) {
                    return Ok((at, give, map.untold, cached, far));
                }
            }
        }
    }
    Err(if card.kind.all_or_nothing() { NO_PLACE_FOR_ALL } else { NO_PLACE })
}

/// As [`plain`], after a quiet start with time to read why.
///
/// # Safety
/// As for [`run`].
unsafe fn plain_after(image: Handle, st: &SystemTable, screen: &mut Screen, list: &[System], before: &str, quiet: bool) -> Status {
    // SAFETY: as the caller says.
    unsafe {
        if quiet {
            let _ = writeln!(screen, "{before}");
            ((*st.boot).stall)(5_000_000);
        }
        plain(image, st, screen, list, if quiet { "" } else { before })
    }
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
                // As before a start with the window.
                if target.os == files::Os::Windows && entries::long(bs).is_some() {
                    entries::close_gaps(bs);
                }
                let status = (bs.start_image)(h, null_mut(), null_mut());
                if screen.quiet {
                    open(st, screen);
                }
                screen.paint(LIGHT_RED);
                let _ = writeln!(screen, "{} did not start: status {status:#x}.", target.title());
            }
            Err(why) => {
                if screen.quiet {
                    open(st, screen);
                }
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
    let key = unsafe { key(st, Some(15), |c| (b'1'..b'1' + list.len() as u8).contains(&c), |left| countdown(screen, format_args!("number 1"), left)) };
    let _ = writeln!(screen);
    Some(list[key.map_or(0, |c| usize::from(c - b'1'))])
}

/// The choice at the start; `None` without a key within `seconds`. `what`: what comes then.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn ask(st: &SystemTable, screen: &mut Screen, seconds: Option<u32>, what: core::fmt::Arguments<'_>) -> Option<Choice> {
    // SAFETY: as the caller says.
    let key = unsafe { key(st, seconds, |c| matches!(c, b'\r' | b'N' | b'R'), |left| countdown(screen, what, left)) };
    if seconds.is_some() {
        let _ = writeln!(screen);
    }
    key.map(|k| match k {
        b'N' => Choice::Normal,
        b'R' => Choice::Report,
        _ => Choice::Big,
    })
}

/// What comes without a key, and in how many seconds, over the line's last count.
fn countdown(screen: &mut Screen, what: core::fmt::Arguments<'_>, left: u32) {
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

/// The key that somebody holds while the PC starts, or has pressed just before, in upper case; 0 for one
/// without a letter. It takes a second to be sure that there is none: a held key repeats only after half
/// of one.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn held(st: &SystemTable) -> Option<u8> {
    for _ in 0..10 {
        let mut key = InputKey { scan_code: 0, unicode_char: 0 };
        // SAFETY: as the caller says.
        unsafe {
            if ((*st.con_in).read_key_stroke)(st.con_in, &mut key) == 0 {
                return Some(if key.unicode_char < 0x80 { (key.unicode_char as u8).to_ascii_uppercase() } else { 0 });
            }
            ((*st.boot).stall)(100_000);
        }
    }
    None
}

/// Waits for a key, then restarts the PC.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn restart(st: &SystemTable, screen: &mut Screen) -> Status {
    // SAFETY: as the caller says.
    unsafe { restart_in(st, screen, None) }
}

/// The same, but no longer than `seconds`.
///
/// # Safety
/// `st` is the firmware's system table.
unsafe fn restart_in(st: &SystemTable, screen: &mut Screen, seconds: Option<u32>) -> Status {
    screen.paint(WHITE);
    let _ = writeln!(screen, "Press any key to restart the PC.");
    screen.paint(PLAIN);
    // SAFETY: as the caller says.
    unsafe {
        key(st, seconds, |_| true, |left| countdown(screen, format_args!("the restart"), left));
        reset(st)
    }
}

/// # Safety
/// `st` is the firmware's system table.
unsafe fn reset(st: &SystemTable) -> ! {
    // SAFETY: as the caller says.
    unsafe { ((*st.runtime).reset_system)(RESET_COLD, 0, 0, null()) }
}
