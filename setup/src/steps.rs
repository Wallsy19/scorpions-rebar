//! What people read: the question before the work, and what to do after it.

use crate::amd::State;
use crate::package::Package;
use crate::pc::Pc;
use crate::targets::*;

/// The lines about this PC at the top of the window.
pub fn about(pc: &Pc) -> String {
    let mut t = String::new();
    t += if pc.secure_boot { "Secure Boot is on, so the Secure Boot version fits." } else { "Secure Boot is off, so the plain version fits." };
    if pc.old_way() {
        t += " Windows was installed the old way: its new-way start files are added for you.";
    }
    if pc.encrypted {
        t += " Windows' drive is encrypted (BitLocker or device encryption): have your recovery key ready before you restart.";
    }
    t
}

/// The last question before anything is changed.
pub fn question(t: &Target) -> (String, bool) {
    match &t.action {
        Action::Stick { .. } => (
            format!(
                "ERASE this USB stick?\n\n{}\n{}\n\nEverything on it will be gone and cannot be brought back. Only click Yes if it is the right stick and you need nothing on it.",
                t.title,
                t.detail.trim_start_matches("The whole stick is ERASED. ")
            ),
            true,
        ),
        Action::Format { letter } => (
            format!(
                "Format this partition?\n\n{}\n\nIt is empty now. After this, {letter}: is for Scorpion's Rebar. No other partition is changed.",
                t.title
            ),
            true,
        ),
        Action::Create { shrink: Some(l) } => (
            format!(
                "Make a new partition?\n\n{}\n\n{l}: keeps all its files and gets {} smaller. As before any change to a drive: have a copy of the files you cannot lose, and do not switch the PC off while it works.",
                t.title,
                size(NEW)
            ),
            true,
        ),
        Action::Create { shrink: None } => {
            (format!("Make a new partition?\n\n{}\n\nIt uses free space that no partition has. Your other partitions stay as they are.", t.title), false)
        }
        Action::Fill { .. } => (format!("Put Scorpion's Rebar here?\n\n{}\n\nNothing is erased.", t.title), false),
        Action::Update { .. } => {
            (format!("Replace Scorpion's Rebar here?\n\n{}\n\nOnly its own files are replaced. Nothing else is changed.", t.title), false)
        }
    }
}

/// The line about an AMD card that needs a setting in Windows, and what the button beside it says.
pub fn amd(names: &str, state: State) -> (String, &'static str) {
    match state {
        State::Off => (format!("{names}: AMD's Windows driver leaves the big window unused until a setting is changed."), "Turn it on"),
        State::On => (format!("{names}: AMD's setting for the big window is on. A new driver can undo it: then look here again."), "Turn it off"),
        State::NoDriver => (format!("{names}: AMD's driver is not installed. Install it first, then start this setup again."), "Turn it on"),
    }
}

/// The question before the setting is changed.
pub fn amd_question(names: &str, on: bool) -> String {
    if on {
        format!(
            "Turn on AMD's setting for the big window?\n\n{names}\n\nAMD's Windows driver does not use the big window on this card by itself. \
             This sets three values for this card in Windows' registry, so that it does. What was there is noted, and \"Turn it off\" in this setup \
             puts it back.\n\nAMD does not support this on this card, and we have not tried it on a real one yet. It counts from the next restart."
        )
    } else {
        format!(
            "Turn off AMD's setting for the big window?\n\n{names}\n\nThe three values in Windows' registry go back to what they were before. \
             It counts from the next restart."
        )
    }
}

/// When it is done.
pub fn amd_done(on: bool) -> &'static str {
    if on {
        "AMD's setting is on. It counts from the next restart.\n\nIf Windows has trouble after that: start it without the stick, open this setup again and click \"Turn it off\"."
    } else {
        "AMD's setting is off again. It counts from the next restart."
    }
}

/// What to do now, for this PC, this version and this place. `amd`: there is an AMD card that needs a
/// setting in Windows, and how that is.
pub fn next(pc: &Pc, package: Package, stick: bool, letter: char, amd: Option<State>) -> String {
    let mut steps: Vec<String> = Vec::new();
    if pc.encrypted {
        steps.push(
            "Windows' drive is encrypted. Have your BitLocker recovery key ready first (account.microsoft.com/devices/recoverykey): Windows may ask for it."
                .into(),
        );
    }
    let mut bios = String::from("In the BIOS setup, turn Above 4G Decoding ON.");
    match package {
        Package::Plain if pc.secure_boot => bios += " Turn Secure Boot OFF: this version needs that.",
        Package::Plain => bios += " Secure Boot stays off.",
        Package::Secure if pc.secure_boot => bios += " Secure Boot stays on.",
        Package::Secure if pc.old_way() => {
            bios += " Turn CSM OFF and Secure Boot ON. With CSM off, Windows starts only through this, until you turn Secure Boot off and CSM on again."
        }
        Package::Secure => bios += " Turn Secure Boot ON.",
    }
    if pc.old_way() && package == Package::Plain {
        bios += " Leave CSM as it is.";
    }
    steps.push(bios);

    let key = match pc.menu_key() {
        Some(k) => format!("press {k} again and again while the PC starts"),
        None => "press your board's boot menu key while the PC starts (often F12, F11, F8 or F9)".into(),
    };
    let place = if stick { "Leave the stick in. Restart" } else { "Restart" };
    let pick = if stick { "pick the stick's \"UEFI:\" line" } else { "pick the \"UEFI:\" line with this drive's name" };
    steps.push(format!("{place} and {key}. In the menu, {pick}."));
    if !stick {
        steps.push("No such line? Not every BIOS lists a partition there. Then use a USB stick instead: start this setup again.".into());
    }
    if package == Package::Secure {
        steps.push(
            "The first time only, in the blue screens: at \"Security Violation\" press Enter. At \"Press any key\" press a key within 10 seconds. \
             Pick \"Enroll key from disk\", then the drive, then scorpions-rebar.cer. Under \"View key 0\" the fingerprint must be\r\n\
             \x20       d6 a7 e5 2c 84 6c a2 80 67 7f\r\n\
             \x20       ed 4c 03 9e 1a f9 ba b5 de 8d\r\n\
             \x20   If it is not, pick \"Continue\", then \"No\". If it is: Enter, \"Continue\", \"Yes\", \"Reboot\". Then open the boot menu again."
                .into(),
        );
    }
    steps.push("Press Enter for Windows with the big window, N for Windows as always, or R for a report that changes nothing.".into());

    let games = format!(
        "With an AMD card: see \"AMD cards\" on the project's page. With an NVIDIA card, then, in Windows, open Scorpions-Rebar-Games.exe on {}. NVIDIA's driver uses the big window only for the games on its own list: \
         there you turn it on for all your games with one click, and \"Find the best\" measures a game and leaves it at the best setting: faster, or as fast and smoother.",
        if stick { "the stick".into() } else { format!("{letter}:") }
    );
    let look = "Is the window open? GPU-Z shows its size, on the Advanced page under Resizable BAR: that size is what counts.";
    steps.push(match amd {
        None => games,
        Some(State::On) => format!(
            "AMD's setting in Windows is on for your card: there is nothing more to do. {look} \
             After you install a new AMD driver, start this setup again and see if the setting is still on."
        ),
        Some(State::Off) => "AMD's setting in Windows is still off, so AMD's driver leaves the big window unused. Start this setup again and click \"Turn it on\".".into(),
        Some(State::NoDriver) => {
            "Install AMD's driver, start this setup again and click \"Turn it on\", then restart as in the steps above: AMD's driver leaves the big window unused without that setting.".into()
        }
    });

    let mut text = String::from("Take a photo of this page with your phone: you cannot see it while the PC restarts.\r\n\r\n");
    for (i, s) in steps.iter().enumerate() {
        text += &format!("{}.  {s}\r\n\r\n", i + 1);
    }
    let back = if stick { "without the stick" } else { "without the boot menu" };
    let end = if pc.old_way() && package == Package::Secure { "" } else { &format!("Restart {back} and the PC is as before. ") };
    let setting = if amd == Some(State::On) { "AMD's setting stays on until you click \"Turn it off\" in this setup. " } else { "" };
    text += &format!("The window stays until you restart. {end}{setting}These steps are also on {letter}: in READ ME FIRST.txt.");
    text
}
