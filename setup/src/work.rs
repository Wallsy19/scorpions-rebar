//! Does it: makes the partition, adds Windows' start files where they are needed, copies the
//! program and reads it back. Partitions are made by Windows' own tool, `diskpart`.

use crate::disks;
use crate::package::{File, Package};
use crate::targets::*;
use crate::win::*;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Duration;
use std::{fs, thread};

pub const LABEL: &str = "REBAR";

/// Tells the window how far it is: a text, and parts of a hundred.
pub type Tell<'a> = &'a mut dyn FnMut(&str, u32);

/// The drive letter the program is on now, or why it is not, with what has changed by then.
pub fn run(target: &Target, package: Package, start_files: bool, rules: &Rules, tell: Tell) -> Result<char, String> {
    tell("Checking the drive once more...", 5);
    // From here to the end the number means this disk and no other.
    let _held = disks::hold(target.disk).ok_or("The drive is gone. Nothing was done.")?;
    same(target, rules)?;

    let letter = match target.action {
        Action::Update { letter } => letter,
        Action::Fill { letter } => letter,
        Action::Format { letter } => {
            tell("Formatting the empty partition...", 20);
            format_empty(target, letter, rules)?;
            letter
        }
        Action::Stick { size } => stick(target, size, rules, tell)?,
        Action::Create { shrink } => create(target, shrink, tell)?,
    };

    let update = matches!(target.action, Action::Update { .. });
    fill(target.disk, letter, package, start_files, update, tell).map_err(|e| {
        let now = match target.action {
            Action::Update { .. } => return e,
            Action::Fill { .. } => format!("{letter}: is still empty."),
            Action::Format { .. } => format!("{letter}: is formatted now, and empty."),
            Action::Stick { .. } => "The stick is erased by now.".to_string(),
            Action::Create { .. } => format!("The new partition is there now: {letter}:, and empty. Pick that one to try again."),
        };
        format!("{e}\n\n{now}")
    })?;
    tell("Done.", 100);
    Ok(letter)
}

/// Formats the empty partition. Windows refuses while another program has it open, as a search
/// index or a folder window may for as long as it is there. Then, if it is still empty, so that
/// nobody can lose a file, the second try makes them let go of it (`override`).
fn format_empty(target: &Target, letter: char, rules: &Rules) -> Result<(), String> {
    let format = |how: &str| diskpart(&format!("select volume {letter}\nformat fs=fat32 quick label={LABEL}{how}\n"));
    let Err(first) = format("") else { return Ok(()) };
    let unsure = format!("{letter}: held no files, but it may need to be formatted again now.");
    if same(target, rules).is_err() {
        return Err(format!("{first}\n\n{unsure}"));
    }
    format(" override").map_err(|e| match same(target, rules) {
        Ok(()) => format!("{e}\n\nNothing was changed. Close every window and program that shows {letter}:, then try again."),
        Err(_) => format!("{e}\n\n{unsure}"),
    })
}

/// Erases the stick and makes its one partition.
fn stick(target: &Target, size: u64, rules: &Rules, tell: Tell) -> Result<char, String> {
    tell("Erasing the stick and making its partition...", 15);
    let size = if size == 0 { String::new() } else { format!(" size={}", size / MB) };
    let script = format!(
        "select disk {}\nclean\nconvert mbr noerr\ncreate partition primary{size}\nformat fs=fat32 quick label={LABEL}\n",
        target.disk
    );
    let work = || -> Result<char, String> {
        // A window that shows the stick can be in the way the first time.
        if let Err(first) = diskpart(&script) {
            thread::sleep(Duration::from_secs(3));
            if !disks::disks().iter().any(|d| d.number == target.disk && target.identity.same_disk(d) && (rules.stick)(d)) {
                return Err(format!("The stick is gone. {first}"));
            }
            diskpart(&script)?;
        }
        lettered(target.disk, &[])
    };
    work().map_err(|e| match same(target, rules) {
        Ok(()) => format!("{e}\n\nThe stick is as it was: nothing was erased."),
        Err(_) => format!("{e}\n\nThe stick is probably erased by now."),
    })
}

/// Makes the new partition, from unused space or from a drive's free space.
fn create(target: &Target, shrink: Option<char>, tell: Tell) -> Result<char, String> {
    let before = offsets(target.disk);
    let megabytes = NEW / MB;
    if let Some(l) = shrink {
        tell(&format!("Taking {megabytes} MB from {l}:'s free space. This can take a few minutes..."), 10);
        // One more for the partition to start on a whole megabyte.
        diskpart(&format!("select volume {l}\nshrink desired={0} minimum={0}\n", megabytes + 1))
            .map_err(|e| format!("{e}\n\nNo partition was made, and your files are untouched."))?;
    }
    tell("Making the new partition...", 40);
    let script = format!("select disk {}\ncreate partition primary size={megabytes}\nformat fs=fat32 quick label={LABEL}\n", target.disk);
    if let Err(e) = diskpart(&script) {
        if offsets(target.disk) != before {
            return Err(format!(
                "{e}\n\nYour files are untouched. The drive now has a new {megabytes} MB partition that is not formatted: Windows' Disk Management can format or delete it."
            ));
        }
        // Nothing was made of it: give the space back.
        let note = match shrink {
            None => "The drive is as it was before.".into(),
            Some(l) if diskpart(&format!("select volume {l}\nextend size={}\n", megabytes + 1)).is_ok() => "The drive is as it was before.".into(),
            Some(l) => format!("Your files are untouched, but {l}: is {megabytes} MB smaller now, and that space is unused."),
        };
        return Err(format!("{e}\n\n{note}"));
    }
    lettered(target.disk, &before).map_err(|e| format!("{e}\n\nYour files are untouched."))
}

/// Puts everything on the drive, which must be what it should be by now. If that fails on a drive
/// that was empty, it is empty again.
fn fill(disk: u32, letter: char, package: Package, start_files: bool, update: bool, tell: Tell) -> Result<(), String> {
    let root = format!("{letter}:\\");
    let now = disks::disks();
    let volume = now
        .iter()
        .find(|d| d.number == disk)
        .and_then(|d| d.parts.iter().find_map(|p| p.volume.as_ref().filter(|v| v.letter == letter)))
        .ok_or("The drive is gone.")?;
    if volume.fs != "FAT32" || volume.contents != if update { Contents::Ours } else { Contents::Empty } {
        return Err(format!("{letter}: is not the FAT32 drive it should be now. Nothing was copied."));
    }
    let mut all = || -> Result<(), String> {
        // Windows' files first: they may bring a start program of their own, which ours replaces.
        if start_files && !has_start_files(&root) {
            tell("Adding Windows' start files...", 60);
            bcdboot(letter)?;
            if !has_start_files(&root) {
                return Err("Windows' tool bcdboot made no start files.".into());
            }
        }
        tell("Copying Scorpion's Rebar...", 80);
        copy(&root, package)
    };
    let result = all();
    if result.is_err() && !update {
        // It was empty a moment ago, so all of this is ours.
        let _ = fs::remove_dir_all(format!("{root}EFI"));
        for f in package.files() {
            let _ = fs::remove_file(format!("{root}{}", f.path));
        }
    }
    result
}

/// The same target is still there, with the same things on it.
fn same(target: &Target, rules: &Rules) -> Result<(), String> {
    match targets(&disks::disks(), rules).contains(target) {
        true => Ok(()),
        false => Err("This drive has changed since the list was made. Nothing was done: please pick it again.".into()),
    }
}

fn offsets(disk: u32) -> Vec<u64> {
    disks::disks().iter().filter(|d| d.number == disk).flat_map(|d| d.parts.iter().map(|p| p.offset)).collect()
}

pub fn has_start_files(root: &str) -> bool {
    ["bootmgfw.efi", "BCD"].iter().all(|f| fs::metadata(format!("{root}EFI\\Microsoft\\Boot\\{f}")).is_ok_and(|m| m.len() > 0))
}

/// The mark of the Secure Boot version: no other system's stick has this file.
const MARK: &str = "scorpions-rebar.cer";

/// Copies the program beside what is there, reads it back, and only then puts it in the place of
/// an older one: a PC may start through this drive alone, so it must never be left half done.
pub fn copy(root: &str, package: Package) -> Result<(), String> {
    let there = |p: &str| fs::metadata(format!("{root}{p}")).is_ok();
    let secure_before = there(MARK);
    // A Linux stick has files of these names too, and needs them.
    if package == Package::Secure && !secure_before {
        if let Some(f) = Package::Plain.leftovers().find(|p| there(p)) {
            return Err(format!("{f} is there already and belongs to another system, so nothing was copied. Please use another stick."));
        }
    }
    let need = package.files().iter().map(|f| f.data.len() as u64 + 64 * 1024).sum::<u64>() + MB;
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(wide(root).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    if free < need {
        return Err(format!("{root} needs {} MB of free space. Nothing on it was changed.", need.div_ceil(MB)));
    }

    let new = |f: &File| format!("{root}{}.new", f.path);
    let written = package.files().iter().try_for_each(|f| {
        let path = new(f);
        let good = || -> std::io::Result<bool> {
            fs::create_dir_all(std::path::Path::new(&path).parent().unwrap())?;
            let mut file = fs::File::create(&path)?;
            file.write_all(f.data)?;
            file.sync_all()?;
            drop(file);
            Ok(fs::read(&path)? == f.data)
        };
        match good() {
            Ok(true) => Ok(()),
            Ok(false) => Err(format!("{path} reads back wrong: the drive may be broken.")),
            Err(e) => Err(format!("{path}: {e}")),
        }
    });
    if let Err(e) = written {
        package.files().iter().for_each(|f| drop(fs::remove_file(new(f))));
        return Err(format!("{e} What was there before is still there."));
    }
    // The one the PC starts comes last, when all it needs is there.
    let first = |f: &&File| !f.path.ends_with("BOOTX64.EFI");
    let files = package.files();
    for (i, f) in files.iter().filter(first).chain(files.iter().filter(|f| !first(f))).enumerate() {
        if let Err(e) = fs::rename(new(f), format!("{root}{}", f.path)) {
            if i == 0 {
                files.iter().for_each(|f| drop(fs::remove_file(new(f))));
                return Err(format!("{}: {e}. Is it open? Close it and try again. Nothing was changed.", f.path));
            }
            return Err(format!("{}: {e}. It may not start now: please run this setup again before you restart.", f.path));
        }
    }
    if secure_before {
        for p in package.leftovers() {
            let _ = fs::remove_file(format!("{root}{p}"));
        }
    }
    // Everything out to the drive, also the names.
    if let Ok(volume) = fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\{}", root.trim_end_matches('\\'))) {
        let _ = volume.sync_all();
    }
    Ok(())
}

/// The new partition's drive letter; gives it one if Windows has not.
fn lettered(disk: u32, before: &[u64]) -> Result<char, String> {
    for _ in 0..20 {
        let mut new = disks::places();
        new.retain(|p| p.pieces.len() == 1 && p.pieces[0].0 == disk && !before.contains(&p.pieces[0].1));
        if let [place] = &new[..] {
            if let Some(l) = place.letter {
                return Ok(l);
            }
            let used = unsafe { GetLogicalDrives() };
            if let Some(l) = ('D'..='Z').find(|&l| used & 1 << (l as u32 - 'A' as u32) == 0) {
                unsafe { SetVolumeMountPointW(wide(&format!("{l}:\\")).as_ptr(), wide(&place.name).as_ptr()) };
            }
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err("The new partition is there, but Windows gave it no drive letter.".into())
}

/// Windows' own tool puts its new-way start files there. With `/s` it leaves the PC's own list of
/// systems alone.
fn bcdboot(letter: char) -> Result<(), String> {
    let out = Command::new(format!("{}\\bcdboot.exe", system_folder()))
        .args([&windows_folder(), "/s", &format!("{letter}:"), "/f", "UEFI"])
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("bcdboot: {e}"))?;
    match out.status.success() {
        true => Ok(()),
        false => Err(format!("Windows' tool bcdboot said: {}", last_lines(&console_text(&out.stdout)))),
    }
}

const NO_WINDOW: u32 = 0x0800_0000;

/// Runs Windows' `diskpart`. It stops at the first line that fails.
fn diskpart(script: &str) -> Result<(), String> {
    // Windows' own temporary folder, a new file, and held so that nobody can change it meanwhile:
    // diskpart runs as administrator and does what the file says.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let path = format!("{}\\Temp\\scorpions-rebar-{}-{stamp}.txt", windows_folder(), std::process::id());
    let fail = |e: std::io::Error| format!("{path}: {e}");
    let mut file = fs::OpenOptions::new().write(true).create_new(true).share_mode(0).open(&path).map_err(fail)?;
    file.write_all(script.replace('\n', "\r\n").as_bytes()).map_err(fail)?;
    drop(file);
    let held = fs::OpenOptions::new().read(true).share_mode(1).open(&path).map_err(fail)?;
    let intact = fs::read_to_string(&path).is_ok_and(|t| t == script.replace('\n', "\r\n"));
    let out = intact.then(|| {
        Command::new(format!("{}\\diskpart.exe", system_folder())).args(["/s", &path]).creation_flags(NO_WINDOW).stdin(Stdio::null()).output()
    });
    drop(held);
    let _ = fs::remove_file(&path);
    let out = out.ok_or("The script for diskpart was changed by something else.")?.map_err(|e| format!("diskpart: {e}"))?;
    match out.status.success() {
        true => Ok(()),
        false => Err(format!("Windows' tool diskpart said: {}", last_lines(&console_text(&out.stdout)))),
    }
}

/// The end of what a tool printed, which is where it says what went wrong.
fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines[lines.len().saturating_sub(3)..].join(" ")
}
