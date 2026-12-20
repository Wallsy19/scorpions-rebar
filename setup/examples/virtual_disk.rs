//! Tries the real work on a virtual disk: a file that Windows shows as a drive. It needs
//! administrator rights, and a folder for the file and the report:
//!
//!     cargo run --example virtual_disk -- <folder>
//!
//! The rules it passes on know only that one virtual disk, so no real drive is ever a target.

use setup::package::Package;
use setup::targets::*;
use setup::win::*;
use setup::{disks, work};
use std::fs;
use std::io::Write;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// The virtual disk's number; none yet.
static MINE: AtomicU32 = AtomicU32::new(u32::MAX);

fn mine(d: &Disk) -> bool {
    d.bus == Bus::Virtual && d.number == MINE.load(Ordering::SeqCst)
}

const STICK: Rules = Rules { stick: mine, drive: |_| false };
const DRIVE: Rules = Rules { stick: |_| false, drive: mine };

struct Test {
    folder: String,
    report: fs::File,
    failed: u32,
}

impl Test {
    fn line(&mut self, t: &str) {
        println!("{t}");
        let _ = writeln!(self.report, "{t}");
        let _ = self.report.flush();
    }

    fn check(&mut self, what: &str, good: bool) {
        self.failed += !good as u32;
        self.line(&format!("  {} {what}", if good { "ok    " } else { "FAILED" }));
    }

    fn diskpart(&mut self, script: &str) -> bool {
        let path = format!("{}\\script.txt", self.folder);
        fs::write(&path, script.replace('\n', "\r\n")).unwrap();
        let out = Command::new(format!("{}\\diskpart.exe", system_folder())).args(["/s", &path]).output().unwrap();
        if !out.status.success() {
            let text = console_text(&out.stdout);
            self.line(&format!("  diskpart ({}): {}", out.status, text.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join(" | ")));
        }
        out.status.success()
    }

    /// A new virtual disk, made by `script` into what the test needs. Its number is the one that
    /// was not there before; anything else than exactly one new virtual disk ends the test.
    fn disk(&mut self, gigabytes: u32, script: &str) -> Option<Disk> {
        let file = self.file();
        let before: Vec<u32> = disks::disks().iter().map(|d| d.number).collect();
        if !self.diskpart(&format!("create vdisk file=\"{file}\" maximum={} type=expandable\nselect vdisk file=\"{file}\"\nattach vdisk\n", gigabytes * 1024)) {
            return None;
        }
        let new: Vec<Disk> = disks::disks().into_iter().filter(|d| !before.contains(&d.number)).collect();
        let [d] = &new[..] else { return None };
        if d.bus != Bus::Virtual || d.size != gigabytes as u64 * GB {
            return None;
        }
        MINE.store(d.number, Ordering::SeqCst);
        // Through the file, not the number: these lines can only reach the virtual disk.
        if !script.is_empty() && !self.diskpart(&format!("select vdisk file=\"{file}\"\n{script}")) {
            return None;
        }
        self.now()
    }

    fn now(&self) -> Option<Disk> {
        disks::disks().into_iter().find(mine)
    }

    fn file(&self) -> String {
        format!("{}\\rebar-setup-test.vhdx", self.folder)
    }

    fn away(&mut self) {
        MINE.store(u32::MAX, Ordering::SeqCst);
        let file = self.file();
        if fs::metadata(&file).is_ok() {
            self.diskpart(&format!("select vdisk file=\"{file}\"\ndetach vdisk\n"));
            let gone = fs::remove_file(&file).is_ok();
            self.check("the virtual disk is gone again", gone);
        }
    }

    fn run(&mut self, t: &Target, package: Package, start_files: bool, rules: &Rules) -> Option<char> {
        let begin = std::time::Instant::now();
        let mut said = Vec::new();
        let r = work::run(t, package, start_files, rules, &mut |s, n| said.push(format!("{n}% {s}")));
        self.line(&format!("  {} -> {r:?} in {:.1} s", said.join(" / "), begin.elapsed().as_secs_f32()));
        self.check("it worked", r.is_ok());
        r.ok()
    }

    fn holds(&mut self, letter: char, package: Package) {
        let good = package.files().iter().all(|f| fs::read(format!("{letter}:\\{}", f.path)).is_ok_and(|d| d == f.data));
        self.check("every file is there and right", good);
        let left = package.leftovers().any(|p| fs::metadata(format!("{letter}:\\{p}")).is_ok());
        self.check("nothing of the other version is left", !left);
    }

    fn show(&mut self) {
        let Some(d) = self.now() else { return };
        self.line(&format!("  disk {}: {:?}, {}", d.number, d.style, size(d.size)));
        // The type byte of each MBR entry, from the disk itself.
        let types = Open::device(&format!(r"\\.\PhysicalDrive{}", d.number), true)
            .and_then(|o| o.read_at(0, 512))
            .map(|b| (0..4).map(|i| format!("{:02x}", b[450 + 16 * i])).collect::<Vec<_>>().join(" "));
        self.line(&format!("  MBR types: {types:?}"));
        for p in &d.parts {
            let v = p.volume.as_ref().map(|v| format!("{}: {} {:?} {:?}", v.letter, v.fs, v.label, v.contents));
            self.line(&format!("    at {} MB, {}, {:?}, {}", p.offset / MB, size(p.size), p.kind, v.unwrap_or("no letter".into())));
        }
    }

    fn files_on(&mut self, letter: char) -> Vec<(String, Vec<u8>)> {
        (0..40u32)
            .map(|i| {
                let data: Vec<u8> = (0..(i * 70_001 + 13)).map(|n| (n.wrapping_mul(2_654_435_761) >> 13) as u8 ^ i as u8).collect();
                let path = format!("{letter}:\\file {i}.bin");
                fs::write(&path, &data).unwrap();
                (path, data)
            })
            .collect()
    }
}

fn firmware_list() -> String {
    let out = Command::new(format!("{}\\bcdedit.exe", system_folder())).args(["/enum", "firmware"]).output().unwrap();
    console_text(&out.stdout)
}

fn main() {
    let folder = std::env::args().nth(1).expect("a folder for the virtual disk and the report");
    let report = fs::File::create(format!("{folder}\\virtual-disk-report.txt")).unwrap();
    let mut t = Test { folder, report, failed: 0 };
    if !elevated() {
        t.line("needs administrator rights");
        return;
    }
    let others = |all: Vec<Disk>| all.into_iter().filter(|d| !mine(d)).map(|d| (d.number, d.serial, d.style, d.parts.iter().map(|p| (p.offset, p.size)).collect::<Vec<_>>())).collect::<Vec<_>>();
    let real = others(disks::disks());
    let firmware = firmware_list();
    t.line("The real drives of this PC, and what the setup would offer on them (nothing is done to them):");
    for d in disks::disks() {
        t.line(&format!("  disk {}: {} {:?} removable {} {:?} {} dynamic {}", d.number, d.name, d.bus, d.removable, d.style, size(d.size), d.dynamic));
        for p in &d.parts {
            t.line(&format!("    {:?}{} at {} MB, {}, {:?}", p.kind, if p.active { " active" } else { "" }, p.offset / MB, size(p.size), p.volume.as_ref().map(|v| (v.letter, &v.fs, v.in_use, v.encrypted, matches!(v.contents, Contents::Files(..))))));
        }
    }
    for x in targets(&disks::disks(), &RULES) {
        t.line(&format!("  offered: {:?} {} / {}", x.action, x.title, x.detail));
    }

    for (name, test) in TESTS {
        t.line(&format!("\n== {name}"));
        if test(&mut t).is_none() {
            t.check("the test could not go on", false);
        }
        t.away();
    }

    t.line("\n== Afterwards");
    t.check("the real drives are as before", others(disks::disks()) == real);
    let same = firmware_list() == firmware;
    t.check("the PC's own list of systems is as before", same);
    let failed = t.failed;
    t.line(&format!("\nEND: {}", if failed == 0 { "everything passed".into() } else { format!("{failed} FAILED") }));
}

type Step = fn(&mut Test) -> Option<()>;

const TESTS: [(&str, Step); 9] = [
    ("An update without room for it: the old one stays whole", |t| {
        t.disk(2, "clean\nconvert mbr\ncreate partition primary size=200\nformat fs=fat32 quick\nassign\n")?;
        let target = targets(&disks::disks(), &DRIVE).into_iter().find(|x| matches!(x.action, Action::Fill { .. }))?;
        let letter = t.run(&target, Package::Plain, false, &DRIVE)?;
        let room = t.now()?.parts[0].volume.as_ref()?.free;
        fs::write(format!("{letter}:\\big.bin"), vec![1u8; (room - 512 * 1024) as usize]).ok()?;
        let target = targets(&disks::disks(), &DRIVE).into_iter().find(|x| matches!(x.action, Action::Update { .. }))?;
        let r = work::run(&target, Package::Secure, false, &DRIVE, &mut |_, _| ());
        t.line(&format!("  {r:?}"));
        t.check("refused", r.is_err());
        t.holds(letter, Package::Plain);
        Some(())
    }),
    ("A used GPT stick with files: erased, plain version, Windows' start files", |t| {
        t.disk(4, "clean\nconvert gpt\ncreate partition primary size=1500\nformat fs=ntfs quick label=OLD\nassign\ncreate partition primary\nformat fs=exfat quick\nassign\n")?;
        let letter = t.now()?.parts.iter().find_map(|p| p.volume.as_ref())?.letter;
        fs::write(format!("{letter}:\\old.txt"), "old").ok()?;
        let target = targets(&disks::disks(), &STICK).into_iter().find(|x| matches!(x.action, Action::Stick { size: 0 }))?;
        t.line(&format!("  {} / {}", target.title, target.detail));
        t.check("the question names what is on it", target.detail.contains("old.txt"));
        let letter = t.run(&target, Package::Plain, true, &STICK)?;
        t.show();
        t.holds(letter, Package::Plain);
        let d = t.now()?;
        t.check("one FAT32 partition on an MBR disk", matches!(d.style, Style::Mbr(_)) && d.parts.len() == 1);
        t.check("Windows' start files are there", work::has_start_files(&format!("{letter}:\\")));
        t.check("a second run offers the update first", matches!(targets(&disks::disks(), &STICK)[0].action, Action::Update { .. }));
        Some(())
    }),
    ("A blank stick of 64 GB, Secure Boot version", |t| {
        t.disk(64, "")?;
        let target = targets(&disks::disks(), &STICK).into_iter().next()?;
        let letter = t.run(&target, Package::Secure, false, &STICK)?;
        t.show();
        t.holds(letter, Package::Secure);
        t.check("no start files where none are needed", !work::has_start_files(&format!("{letter}:\\")));
        Some(())
    }),
    ("A stick that changed after it was picked", |t| {
        t.disk(2, "clean\nconvert mbr\ncreate partition primary\nformat fs=fat32 quick\nassign\n")?;
        let target = targets(&disks::disks(), &STICK).into_iter().next()?;
        let letter = t.now()?.parts[0].volume.as_ref()?.letter;
        fs::write(format!("{letter}:\\thesis.txt"), "thesis").ok()?;
        let r = work::run(&target, Package::Plain, false, &STICK, &mut |_, _| ());
        t.line(&format!("  {r:?}"));
        t.check("refused, and the file is still there", r.is_err() && fs::read(format!("{letter}:\\thesis.txt")).is_ok_and(|d| d == b"thesis"));
        Some(())
    }),
    ("An empty NTFS partition beside one with files (MBR)", |t| {
        t.disk(8, "clean\nconvert mbr\ncreate partition primary size=6000\nformat fs=ntfs quick label=FILES\nassign\ncreate partition primary\nformat fs=ntfs quick label=EMPTY\nassign\n")?;
        let d = t.now()?;
        let files = t.files_on(d.parts[0].volume.as_ref()?.letter);
        let list = targets(&disks::disks(), &DRIVE);
        for x in &list {
            t.line(&format!("  offered: {:?} {}", x.action, x.title));
        }
        // The one with files may only give room for a new partition, never be one to format.
        let empty = d.parts[1].volume.as_ref()?.letter;
        let formats: Vec<_> = list.iter().filter(|x| !matches!(x.action, Action::Create { .. })).map(|x| x.action.clone()).collect();
        t.check("only the empty one is offered to be formatted", formats == [Action::Format { letter: empty }]);
        let letter = t.run(&list[0], Package::Plain, true, &DRIVE)?;
        t.show();
        t.holds(letter, Package::Plain);
        t.check("the other partition's files are right", files.iter().all(|(p, d)| fs::read(p).is_ok_and(|x| x == *d)));
        Some(())
    }),
    ("A new partition from a full MBR disk's free space", |t| {
        t.disk(12, "clean\nconvert mbr\ncreate partition primary\nformat fs=ntfs quick label=FILES\nassign\n")?;
        let before = t.now()?;
        let files = t.files_on(before.parts[0].volume.as_ref()?.letter);
        let target = targets(&disks::disks(), &DRIVE).into_iter().next()?;
        t.line(&format!("  {:?} {} / {}", target.action, target.title, target.detail));
        t.check("by making the other one smaller", matches!(target.action, Action::Create { shrink: Some(_) }));
        let letter = t.run(&target, Package::Secure, true, &DRIVE)?;
        t.show();
        t.holds(letter, Package::Secure);
        let after = t.now()?;
        t.check("two partitions; the first starts where it was", after.parts.len() == 2 && after.parts[0].offset == before.parts[0].offset);
        t.check("it gave 513 MB, no more", before.parts[0].size - after.parts[0].size <= 514 * MB);
        t.check("its files are right", files.iter().all(|(p, d)| fs::read(p).is_ok_and(|x| x == *d)));
        Some(())
    }),
    ("A new partition from a full GPT disk's free space", |t| {
        t.disk(12, "clean\nconvert gpt\ncreate partition primary\nformat fs=ntfs quick label=FILES\nassign\n")?;
        let first = t.now()?.parts.iter().find_map(|p| p.volume.as_ref())?.letter;
        let files = t.files_on(first);
        let target = targets(&disks::disks(), &DRIVE).into_iter().next()?;
        let letter = t.run(&target, Package::Plain, false, &DRIVE)?;
        t.show();
        t.holds(letter, Package::Plain);
        t.check("the files are right", files.iter().all(|(p, d)| fs::read(p).is_ok_and(|x| x == *d)));
        Some(())
    }),
    ("A new partition from unused space", |t| {
        t.disk(12, "clean\nconvert mbr\ncreate partition primary size=9000\nformat fs=ntfs quick label=FILES\nassign\n")?;
        let before = t.now()?;
        let files = t.files_on(before.parts[0].volume.as_ref()?.letter);
        let target = targets(&disks::disks(), &DRIVE).into_iter().next()?;
        t.check("no partition gets smaller", target.action == Action::Create { shrink: None });
        let letter = t.run(&target, Package::Plain, false, &DRIVE)?;
        t.show();
        t.holds(letter, Package::Plain);
        let after = t.now()?;
        t.check("the first one is as before", after.parts[0].offset == before.parts[0].offset && after.parts[0].size == before.parts[0].size);
        t.check("its files are right", files.iter().all(|(p, d)| fs::read(p).is_ok_and(|x| x == *d)));
        Some(())
    }),
    ("An update from the Secure Boot version to the plain one, beside other files", |t| {
        t.disk(2, "clean\nconvert mbr\ncreate partition primary\nformat fs=fat32 quick\nassign\n")?;
        let target = targets(&disks::disks(), &DRIVE).into_iter().next()?;
        t.check("an empty FAT32 partition is only filled", matches!(target.action, Action::Fill { .. }));
        let letter = t.run(&target, Package::Secure, true, &DRIVE)?;
        fs::write(format!("{letter}:\\scorpions-rebar.txt"), "a report").ok()?;
        let target = targets(&disks::disks(), &DRIVE).into_iter().next()?;
        t.check("offered as an update", target.action == Action::Update { letter });
        t.run(&target, Package::Plain, true, &DRIVE)?;
        t.holds(letter, Package::Plain);
        t.check("the report is still there", fs::read(format!("{letter}:\\scorpions-rebar.txt")).is_ok_and(|d| d == b"a report"));
        t.check("Windows' start files are still there", work::has_start_files(&format!("{letter}:\\")));
        Some(())
    }),
];
