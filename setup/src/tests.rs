//! The rules that keep people's files safe, each one on made-up drives.

use crate::disks::{gpt_behind, layout};
use crate::package::Package;
use crate::pc::Pc;
use crate::steps;
use crate::targets::*;

fn volume(letter: char, fs: &str, contents: Contents) -> Volume {
    Volume { letter, label: String::new(), fs: fs.into(), free: 100 * GB, in_use: false, encrypted: Some(false), asleep: false, contents }
}

fn part(offset: u64, size: u64, volume: Option<Volume>) -> Part {
    Part { offset, size, kind: Kind::Data, active: false, logical: false, volume }
}

fn files() -> Contents {
    Contents::Files(vec!["Photos".into()], 3)
}

/// A drive in the PC, full to the end with Windows on C:.
fn inside(number: u32) -> Disk {
    let mut c = volume('C', "NTFS", files());
    c.in_use = true;
    Disk {
        number,
        name: "Drive".into(),
        serial: "1".into(),
        bus: Bus::Internal,
        removable: false,
        size: 500 * GB,
        style: Style::Gpt([1; 16]),
        usable: (MB, 500 * GB - MB),
        parts: vec![part(MB, 500 * GB - 2 * MB, Some(c))],
        dynamic: false,
    }
}

fn stick(number: u32, contents: Contents) -> Disk {
    Disk {
        number,
        name: "Stick".into(),
        serial: "2".into(),
        bus: Bus::Usb,
        removable: true,
        size: 29 * GB,
        style: Style::Mbr(7),
        usable: (MB, 29 * GB - MB),
        parts: vec![part(MB, 28 * GB, Some(volume('E', "FAT32", contents)))],
        dynamic: false,
    }
}

fn actions(disks: &[Disk]) -> Vec<Action> {
    targets(disks, &RULES).into_iter().map(|t| t.action).collect()
}

/// A second partition behind a Windows drive that is too full to give room: only it can be offered.
fn second(mut v: Volume, size: u64) -> Disk {
    v.free = v.free.min(GB);
    let mut d = inside(0);
    d.parts[0].size = 300 * GB;
    d.parts[0].volume.as_mut().unwrap().free = GB;
    d.parts.push(part(d.parts[0].offset + 300 * GB, size, Some(v)));
    d.usable.1 = d.parts[1].offset + size;
    d
}

#[test]
fn only_real_sticks_are_erased() {
    assert_eq!(actions(&[stick(3, files())]), [Action::Stick { size: 0 }]);
    let changes: [fn(&mut Disk); 8] = [
        // A USB hard drive, or a stick that says it is one.
        |d| d.removable = false,
        |d| d.bus = Bus::Other,
        |d| d.bus = Bus::Virtual,
        // A drive in the PC in a bay that can be opened.
        |d| d.bus = Bus::Internal,
        |d| d.dynamic = true,
        // Windows runs from it, or this setup was started from it.
        |d| d.parts[0].volume.as_mut().unwrap().in_use = true,
        |d| d.size = SMALLEST - 1,
        |d| {
            d.bus = Bus::Internal;
            d.removable = false;
            d.parts[0].volume.as_mut().unwrap().free = 0;
            d.parts[0].size = d.usable.1 - MB;
        },
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut d = stick(3, files());
        change(&mut d);
        assert_eq!(actions(&[d]), [], "change {i}");
    }
}

#[test]
fn the_question_says_what_a_stick_holds() {
    let t = &targets(&[stick(3, files())], &RULES)[0];
    assert!(t.title.contains("E:") && t.title.contains("Stick") && t.title.contains("29 GB"));
    let (text, risky) = steps::question(t);
    assert!(risky && text.starts_with("ERASE") && text.contains("Photos and 3 more") && text.contains("Stick"));

    let mut blank = stick(3, Contents::Empty);
    blank.parts.clear();
    assert!(targets(&[blank], &RULES)[0].detail.contains("cannot read"), "nothing seen is not empty");
    let mut unknown = stick(3, Contents::Empty);
    unknown.parts[0].volume = None;
    assert!(targets(&[unknown], &RULES)[0].detail.contains("cannot read"), "never called empty");
    assert!(targets(&[stick(3, Contents::Unreadable)], &RULES)[0].detail.contains("cannot read"));
    assert!(targets(&[stick(3, Contents::Empty)], &RULES)[0].detail.contains("empty now"));
}

#[test]
fn big_sticks_get_a_partition_windows_can_format() {
    let mut d = stick(3, files());
    d.size = 256 * GB;
    let [Action::Stick { size }] = actions(&[d])[..] else { panic!() };
    assert!(size > 0 && size < FAT32_MAX);
}

#[test]
fn a_partition_with_anything_on_it_is_never_offered() {
    let offered = |v: Volume| actions(&[second(v, 10 * GB)]);
    assert_eq!(offered(volume('D', "FAT32", Contents::Empty)), [Action::Fill { letter: 'D' }]);
    assert_eq!(offered(volume('D', "NTFS", Contents::Empty)), [Action::Format { letter: 'D' }]);
    for fs in ["FAT32", "NTFS", "exFAT", ""] {
        for contents in [files(), Contents::Unreadable] {
            assert_eq!(offered(volume('D', fs, contents)), [], "{fs}");
        }
    }
    // Unformatted to Windows: may be Linux, VeraCrypt or a locked drive.
    assert_eq!(offered(volume('D', "", Contents::Empty)), []);
    let mut v = volume('D', "NTFS", Contents::Empty);
    v.encrypted = Some(true);
    assert_eq!(offered(v.clone()), []);
    v.encrypted = Some(false);
    v.in_use = true;
    assert_eq!(offered(v), []);
}

#[test]
fn partitions_that_are_not_for_files_are_never_offered() {
    let changes: [fn(&mut Part); 4] =
        [|p| p.kind = Kind::Special, |p| p.kind = Kind::Extended, |p| p.active = true, |p| p.volume = None];
    for (i, change) in changes.iter().enumerate() {
        let mut d = second(volume('D', "FAT32", Contents::Empty), 10 * GB);
        change(&mut d.parts[1]);
        assert_eq!(actions(&[d]), [], "change {i}");
    }
    // Too small; and too big for Windows to format, but fine if it is FAT32 already.
    assert_eq!(actions(&[second(volume('D', "FAT32", Contents::Empty), SMALLEST - 1)]), []);
    assert_eq!(actions(&[second(volume('D', "NTFS", Contents::Empty), FAT32_MAX + 1)]), []);
    assert_eq!(actions(&[second(volume('D', "FAT32", Contents::Empty), FAT32_MAX + 1)]), [Action::Fill { letter: 'D' }]);
}

#[test]
fn an_old_copy_is_updated_without_erasing() {
    assert_eq!(actions(&[second(volume('D', "FAT32", Contents::Ours), GB)]), [Action::Update { letter: 'D' }]);
    assert_eq!(actions(&[second(volume('D', "NTFS", Contents::Ours), GB)]), []);
    assert_eq!(actions(&[stick(3, Contents::Ours)]), [Action::Update { letter: 'E' }, Action::Stick { size: 0 }]);
}

#[test]
fn room_for_a_new_partition() {
    let c = Action::Create { shrink: Some('C') };
    assert_eq!(actions(&[inside(0)]), [c.clone()]);
    let changes: [fn(&mut Disk); 9] = [
        // Another Windows sleeps there; a disk without partitions may be in use whole.
        |d| d.parts[0].volume.as_mut().unwrap().asleep = true,
        |d| d.parts.clear(),
        |d| d.parts[0].volume.as_mut().unwrap().free = NEW + KEEP_FREE - 1,
        |d| d.parts[0].volume.as_mut().unwrap().encrypted = Some(true),
        |d| d.parts[0].volume.as_mut().unwrap().encrypted = None,
        |d| d.parts[0].volume.as_mut().unwrap().fs = "ReFS".into(),
        |d| d.parts[0].logical = true,
        |d| d.style = Style::None,
        |d| d.dynamic = true,
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut d = inside(0);
        change(&mut d);
        // A logical partition does not count as used space of its own; its box does.
        if d.parts.first().is_some_and(|p| p.logical) {
            d.parts.push(Part { kind: Kind::Extended, logical: false, volume: None, ..d.parts[0].clone() });
        }
        assert_eq!(actions(&[d]), [], "change {i}");
    }
    // Unused space is taken first, and no drive gets smaller.
    let mut d = inside(0);
    d.parts[0].size -= GB;
    assert_eq!(actions(&[d]), [Action::Create { shrink: None }]);
}

#[test]
fn an_mbr_disk_has_four_entries() {
    let mut d = inside(0);
    d.style = Style::Mbr(1);
    d.parts[0].size = 100 * GB;
    for i in 1..3 {
        let mut p = part(MB + 100 * GB * i, 100 * GB, None);
        p.kind = Kind::Special;
        d.parts.push(p);
    }
    assert_eq!(actions(&[d.clone()]), [Action::Create { shrink: None }]);
    let mut fourth = part(MB + 300 * GB, 10 * GB, None);
    fourth.kind = Kind::Special;
    d.parts.push(fourth);
    assert_eq!(actions(&[d]), []);

    // Unused space past 2 TB is out of an MBR disk's reach.
    let mut d = inside(0);
    d.style = Style::Mbr(1);
    d.parts[0].size = 2048 * GB - 2 * MB;
    d.parts[0].volume.as_mut().unwrap().free = 0;
    d.usable.1 = 4000 * GB;
    assert_eq!(actions(&[d.clone()]), []);
    d.style = Style::Gpt([0; 16]);
    assert_eq!(actions(&[d]), [Action::Create { shrink: None }]);
}

/// What was picked must still be there, unchanged, when the work starts.
#[test]
fn another_drive_is_another_target() {
    let picked = targets(&[stick(3, files())], &RULES).remove(0);
    assert!(targets(&[inside(0), stick(3, files())], &RULES).contains(&picked));
    let changes: [fn(&mut Disk); 7] = [
        |d| d.number = 4,
        |d| d.serial = "3".into(),
        |d| d.name = "Other".into(),
        |d| d.size += 1,
        |d| d.style = Style::Mbr(8),
        |d| d.parts[0].size -= 1,
        |d| d.parts[0].volume.as_mut().unwrap().contents = Contents::Files(vec!["Thesis".into()], 0),
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut d = stick(3, files());
        change(&mut d);
        assert!(!targets(&[d], &RULES).contains(&picked), "change {i}");
    }
    // Windows' own folder may change meanwhile; where its partition lies may not.
    let picked = targets(&[inside(0)], &RULES).remove(0);
    let mut d = inside(0);
    d.parts[0].volume.as_mut().unwrap().contents = Contents::Files(vec!["new.txt".into()], 9);
    assert!(targets(&[d.clone()], &RULES).contains(&picked));
    d.parts[0].size -= MB;
    assert!(!targets(&[d], &RULES).contains(&picked));
}

/// Windows' answer about a disk, as it lies in memory.
fn answer(style: u32, entries: &[(u64, u64, u8, u8, [u8; 16], u64)]) -> Vec<u8> {
    let mut b = vec![0u8; 48 + 144 * entries.len()];
    b[0..4].copy_from_slice(&style.to_le_bytes());
    b[4..8].copy_from_slice(&(entries.len() as u32).to_le_bytes());
    b[8..12].copy_from_slice(&0x1234u32.to_le_bytes());
    if style == 1 {
        b[24..32].copy_from_slice(&17408u64.to_le_bytes());
        b[32..40].copy_from_slice(&(100 * GB).to_le_bytes());
    }
    for (i, (offset, size, kind, active, guid, marks)) in entries.iter().enumerate() {
        let e = &mut b[48 + 144 * i..][..144];
        e[8..16].copy_from_slice(&offset.to_le_bytes());
        e[16..24].copy_from_slice(&size.to_le_bytes());
        if style == 0 {
            (e[32], e[33]) = (*kind, *active);
        } else {
            e[32..48].copy_from_slice(guid);
            e[64..72].copy_from_slice(&marks.to_le_bytes());
        }
    }
    b
}

#[test]
fn partition_tables() {
    let no = [0; 16];
    let b = answer(
        0,
        &[
            (MB, GB, 0x07, 1, no, 0),
            (2 * GB, GB, 0x27, 0, no, 0),
            (4 * GB, 9 * GB, 0x0f, 0, no, 0),
            (0, 0, 0, 0, no, 0),
            (5 * GB, GB, 0x0c, 0, no, 0),
            (6 * GB, 3 * GB, 0x05, 0, no, 0),
        ],
    );
    let (style, parts, _, dynamic) = layout(&b, 100 * GB);
    assert_eq!((style, dynamic), (Style::Mbr(0x1234), false));
    let seen: Vec<_> = parts.iter().map(|p| (p.kind, p.active, p.logical)).collect();
    assert_eq!(seen, [(Kind::Data, true, false), (Kind::Special, false, false), (Kind::Extended, false, false), (Kind::Data, false, true)]);
    for linux in [0x82, 0x83, 0x8e, 0xee, 0xef, 0x17, 0x1c] {
        let (_, parts, ..) = layout(&answer(0, &[(MB, GB, linux, 0, no, 0)]), 100 * GB);
        assert_eq!(parts[0].kind, Kind::Special, "{linux:#x}");
    }
    // A hybrid table: its gaps may be a Linux partition that only the GPT one lists.
    let (style, parts, ..) = layout(&answer(0, &[(512, MB, 0xee, 0, no, 0), (MB, GB, 0x07, 0, no, 0)]), 100 * GB);
    assert_eq!((style, parts.len()), (Style::None, 2));
    let mut d = inside(0);
    d.parts[0].size = 100 * GB;
    d.style = style;
    assert_eq!(actions(&[d]), []);
    for at in [512, 4096] {
        let mut start = vec![0; 8192];
        assert!(!gpt_behind(&start));
        start[at..at + 8].copy_from_slice(b"EFI PART");
        assert!(gpt_behind(&start));
    }
    assert!(layout(&answer(0, &[(MB, GB, 0x42, 0, no, 0)]), 100 * GB).3, "a dynamic disk");

    // EBD0A0A2-B9E5-4433-87C0-68B6B72699C7
    let data = [0xa2, 0xa0, 0xd0, 0xeb, 0xe5, 0xb9, 0x33, 0x44, 0x87, 0xc0, 0x68, 0xb6, 0xb7, 0x26, 0x99, 0xc7];
    let b = answer(1, &[(MB, GB, 0, 0, data, 0), (2 * GB, GB, 0, 0, data, 1), (3 * GB, GB, 0, 0, data, 1 << 62), (4 * GB, GB, 0, 0, [9; 16], 0)]);
    let (style, parts, usable, dynamic) = layout(&b, 100 * GB);
    assert!(matches!(style, Style::Gpt(_)) && !dynamic);
    assert_eq!(usable, (MB, 17408 + 100 * GB));
    assert_eq!(parts.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Data, Kind::Special, Kind::Special, Kind::Special]);

    // Cut short, or no table at all: no partitions made up.
    assert!(layout(&b[..100], 100 * GB).1.is_empty());
    assert_eq!(layout(&answer(2, &[]), 100 * GB).0, Style::None);
    assert_eq!(layout(&[], 100 * GB).1, []);
}

#[test]
fn both_versions_are_packed() {
    let names = |p: Package| p.files().iter().map(|f| f.path).collect::<Vec<_>>();
    for p in [Package::Plain, Package::Secure] {
        assert!(names(p).contains(&r"EFI\BOOT\BOOTX64.EFI"));
        assert_eq!(names(p)[0], "Scorpions-Rebar-Games.exe");
        assert!(p.files().iter().all(|f| !f.data.is_empty()));
    }
    // The plain one is the program itself; the other starts with shim and carries the key.
    let find = |p: Package, n: &str| p.files().iter().find(|f| f.path == n).unwrap().data;
    let text = |d: &[u8], t: &str| {
        let wide: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect();
        d.windows(wide.len()).any(|w| w == wide) || d.windows(t.len()).any(|w| w == t.as_bytes())
    };
    assert!(text(find(Package::Plain, r"EFI\BOOT\BOOTX64.EFI"), "Scorpion"));
    assert!(text(find(Package::Secure, r"EFI\BOOT\grubx64.efi"), "Scorpion"));
    assert!(text(find(Package::Secure, r"EFI\BOOT\BOOTX64.EFI"), "shim"));
    let mut left: Vec<_> = Package::Plain.leftovers().collect();
    left.sort();
    assert_eq!(left, [r"EFI\BOOT\grubx64.efi", r"EFI\BOOT\mmx64.efi", "SHIM LICENCES.txt", "scorpions-rebar.cer"]);
    assert_eq!(Package::Secure.leftovers().count(), 0);
}

#[test]
fn copying_changes_only_our_files() {
    let dir = std::env::temp_dir().join(format!("rebar-setup-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let root = format!("{}\\", dir.display());
    assert_eq!(crate::disks::contents(&root), Contents::Empty);
    std::fs::write(dir.join("mine.txt"), "mine").unwrap();
    assert_eq!(crate::disks::contents(&root), Contents::Files(vec!["mine.txt".into()], 0));
    crate::work::copy(&root, Package::Secure).unwrap();
    assert_eq!(crate::disks::contents(&root), Contents::Ours);
    crate::work::copy(&root, Package::Plain).unwrap();
    assert!(!dir.join(r"EFI\BOOT\grubx64.efi").exists() && !dir.join("scorpions-rebar.cer").exists());
    for f in Package::Plain.files() {
        assert_eq!(std::fs::read(dir.join(f.path)).unwrap(), f.data);
    }
    assert_eq!(std::fs::read_to_string(dir.join("mine.txt")).unwrap(), "mine");
    let mut all: Vec<_> = std::fs::read_dir(dir.join(r"EFI\BOOT")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(all, ["BOOTX64.EFI"], "no .new file is left");

    // A Linux stick with the plain version on it: Linux's own files of the same names stay.
    std::fs::write(dir.join(r"EFI\BOOT\grubx64.efi"), "linux").unwrap();
    crate::work::copy(&root, Package::Plain).unwrap();
    assert!(crate::work::copy(&root, Package::Secure).unwrap_err().contains("another system"));
    assert_eq!(std::fs::read(dir.join(r"EFI\BOOT\grubx64.efi")).unwrap(), b"linux");
    assert_eq!(std::fs::read(dir.join(r"EFI\BOOT\BOOTX64.EFI")).unwrap(), Package::Plain.files()[1].data);
    all.clear();

    // The window for the games is open: nothing is replaced, and nothing is left beside it.
    std::fs::remove_file(dir.join(r"EFI\BOOT\grubx64.efi")).unwrap();
    let boot = dir.join(r"EFI\BOOT\BOOTX64.EFI");
    std::fs::write(&boot, "older").unwrap();
    let open = std::os::windows::fs::OpenOptionsExt::share_mode(std::fs::OpenOptions::new().read(true), 1)
        .open(dir.join("Scorpions-Rebar-Games.exe"))
        .unwrap();
    assert!(crate::work::copy(&root, Package::Secure).unwrap_err().contains("Is it open?"));
    assert_eq!(std::fs::read(&boot).unwrap(), b"older");
    assert!(std::fs::read_dir(&dir).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".new")));
    drop(open);
    crate::work::copy(&root, Package::Secure).unwrap();
    assert!(dir.join("scorpions-rebar.cer").exists());

    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(crate::disks::contents(&root), Contents::Unreadable, "gone is not empty");
}

#[test]
fn the_next_steps_fit_the_pc() {
    let pc = |uefi, secure_boot, old_disk, encrypted, maker: &str| Pc { uefi: Some(uefi), secure_boot, old_disk, encrypted, maker: maker.into() };
    let new = pc(true, false, false, false, "ASUSTeK COMPUTER INC.");
    let t = steps::next(&new, Package::Plain, true, 'E');
    assert!(t.contains("Scorpions-Rebar-Games.exe on the stick"));
    assert!(t.contains("press F8") && t.contains("Secure Boot stays off") && !t.contains("CSM") && !t.contains("Enroll"));
    let t = steps::next(&new, Package::Secure, true, 'E');
    assert!(t.contains("Turn Secure Boot ON") && t.contains("Enroll key from disk") && t.contains("d6 a7 e5 2c"));
    let old = pc(false, false, true, true, "Gigabyte Technology Co., Ltd.");
    assert!(old.old_way() && !new.old_way());
    assert!(pc(true, true, true, false, "").old_way(), "started through such a stick already");
    let t = steps::next(&old, Package::Plain, false, 'D');
    assert!(t.contains("Scorpions-Rebar-Games.exe on D:."));
    assert!(t.contains("F12") && t.contains("Leave CSM as it is") && t.contains("recovery key") && t.contains("Not every BIOS"));
    let t = steps::next(&old, Package::Secure, true, 'D');
    assert!(t.contains("Turn CSM OFF") && !t.contains("the PC is as before"), "with CSM off it is not");
    assert_eq!(pc(true, false, false, false, "HP").menu_key(), Some("F9"));
    assert_eq!(pc(true, false, false, false, "Someone").menu_key(), None);
}
