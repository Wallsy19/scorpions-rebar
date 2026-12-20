//! Reads the PC's drives, their partitions and what is on them. Nothing here writes.

use crate::targets::*;
use crate::win::*;

const ASK_DEVICE: u32 = 0x002d_1400;
const ASK_LAYOUT: u32 = 0x0007_0050;
const ASK_GEOMETRY: u32 = 0x0007_00a0;
const ASK_EXTENTS: u32 = 0x0056_0000;

fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap()))
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |x| u64::from_le_bytes(x.try_into().unwrap()))
}

fn guid_at(b: &[u8], at: usize) -> [u8; 16] {
    b.get(at..at + 16).map_or([0; 16], |x| x.try_into().unwrap())
}

/// The text a device descriptor points to.
fn text_at(b: &[u8], pointer: usize) -> String {
    let at = u32_at(b, pointer) as usize;
    if at == 0 || at >= b.len() {
        return String::new();
    }
    let end = b[at..].iter().position(|&c| c == 0).map_or(b.len(), |n| at + n);
    let text: String = b[at..end].iter().map(|&c| if (32..127).contains(&c) { c as char } else { ' ' }).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Microsoft's "basic data" partition, as it lies on the disk.
const GPT_DATA: [u8; 16] = [0xa2, 0xa0, 0xd0, 0xeb, 0xe5, 0xb9, 0x33, 0x44, 0x87, 0xc0, 0x68, 0xb6, 0xb7, 0x26, 0x99, 0xc7];
/// Windows' "dynamic disk" partitions: its data, and its list.
const GPT_DYNAMIC: [[u8; 16]; 2] = [
    [0xa0, 0x60, 0x9b, 0xaf, 0x31, 0x14, 0x62, 0x4f, 0xbc, 0x68, 0x33, 0x11, 0x71, 0x4a, 0x69, 0xad],
    [0xaa, 0xc8, 0x08, 0x58, 0x8f, 0x7e, 0xe0, 0x42, 0x85, 0xd2, 0xe1, 0xe9, 0x04, 0x34, 0xcf, 0xb3],
];

/// The partition table in Windows' answer (DRIVE_LAYOUT_INFORMATION_EX). With it: where partitions
/// may lie, and whether it is a "dynamic" disk.
pub fn layout(b: &[u8], size: u64) -> (Style, Vec<Part>, (u64, u64), bool) {
    let style = match u32_at(b, 0) {
        0 => Style::Mbr(u32_at(b, 8)),
        1 => Style::Gpt(guid_at(b, 8)),
        _ => return (Style::None, Vec::new(), (0, 0), false),
    };
    let mut usable = (MB, size.saturating_sub(MB));
    if let Style::Gpt(_) = style {
        let (from, length) = (u64_at(b, 24), u64_at(b, 32));
        usable = (from.max(MB), from.saturating_add(length));
    }
    let mut parts = Vec::new();
    let mut dynamic = false;
    let mut hybrid = false;
    for i in 0..u32_at(b, 4) as usize {
        let Some(e) = b.get(48 + 144 * i..48 + 144 * (i + 1)) else { break };
        let (offset, length) = (u64_at(e, 8), u64_at(e, 16));
        if length == 0 {
            continue;
        }
        // On an MBR disk the first four entries are the table's own; what follows describes the
        // partitions inside an extended one.
        let mut logical = false;
        let (kind, active) = if let Style::Mbr(_) = style {
            logical = i >= 4;
            let kind = match e[32] {
                0 => continue,
                0x05 | 0x0f | 0x85 if logical => continue,
                0x05 | 0x0f | 0x85 => Kind::Extended,
                0x01 | 0x04 | 0x06 | 0x07 | 0x0b | 0x0c | 0x0e => Kind::Data,
                // This table only stands in for a GPT one, which may have more partitions: what
                // looks unused here can be a Linux partition.
                0xee => {
                    hybrid = true;
                    Kind::Special
                }
                0x42 => {
                    dynamic = true;
                    Kind::Special
                }
                _ => Kind::Special,
            };
            (kind, e[33] != 0)
        } else {
            let guid = guid_at(e, 32);
            dynamic |= GPT_DYNAMIC.contains(&guid);
            // Marked as needed by the PC, or hidden by its maker: not for us.
            let marked = u64_at(e, 64) & (1 | 1 << 62) != 0;
            (if guid == GPT_DATA && !marked { Kind::Data } else { Kind::Special }, false)
        };
        parts.push(Part { offset, size: length, kind, active, logical, volume: None });
    }
    (if hybrid { Style::None } else { style }, parts, usable, dynamic)
}

/// A GPT table lies behind the first sector, for disks of either sector size.
pub fn gpt_behind(start: &[u8]) -> bool {
    [512, 4096].iter().any(|&at| start.get(at..at + 8) == Some(b"EFI PART"))
}

/// A volume that Windows knows: its name, and where it lies, piece by piece.
pub struct Place {
    /// `\\?\Volume{...}\`
    pub name: String,
    pub letter: Option<char>,
    pub pieces: Vec<(u32, u64)>,
}

/// Every volume on a disk.
pub fn places() -> Vec<Place> {
    let mut list = Vec::new();
    let mut name = [0u16; 64];
    unsafe {
        SetErrorMode(1);
        let find = FindFirstVolumeW(name.as_mut_ptr(), 64);
        if find == INVALID_HANDLE {
            return list;
        }
        loop {
            let text = narrow(&name);
            let extents = Open::device(text.trim_end_matches('\\'), false).and_then(|v| v.ask(ASK_EXTENTS, &[], 8 + 24 * 64));
            if let Some(b) = extents {
                let pieces = (0..u32_at(&b, 0) as usize).map(|i| (u32_at(&b, 8 + 24 * i), u64_at(&b, 16 + 24 * i))).collect();
                let mut paths = [0u16; 1024];
                let mut need = 0;
                let ok = GetVolumePathNamesForVolumeNameW(name.as_ptr(), paths.as_mut_ptr(), 1024, &mut need) != 0;
                let letter = ok
                    .then(|| paths.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).find(|p| p.len() == 3))
                    .flatten()
                    .and_then(|p| p.chars().next());
                list.push(Place { name: text, letter, pieces });
            }
            if FindNextVolumeW(find, name.as_mut_ptr(), 64) == 0 {
                break;
            }
        }
        FindVolumeClose(find);
    }
    list
}

/// What lies in the top folder. Anything that cannot be read counts as not readable, never as empty.
pub fn contents(root: &str) -> Contents {
    if is_ours(root) {
        return Contents::Ours;
    }
    let Ok(dir) = std::fs::read_dir(root) else { return Contents::Unreadable };
    let mut names = Vec::new();
    for e in dir {
        let Ok(e) = e else { return Contents::Unreadable };
        let name = e.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case("System Volume Information") {
            continue;
        }
        if name.eq_ignore_ascii_case("$RECYCLE.BIN") {
            match deleted_files(&e.path()) {
                Some(false) => continue,
                Some(true) => names.push("deleted files in the Recycle Bin".into()),
                None => return Contents::Unreadable,
            }
            continue;
        }
        names.push(name);
    }
    if names.is_empty() {
        return Contents::Empty;
    }
    names.sort_by_key(|n| (n.starts_with(['.', '$']), n.to_lowercase()));
    let more = names.len().saturating_sub(5);
    names.truncate(5);
    Contents::Files(names, more)
}

/// Whether the Recycle Bin holds anything but its own settings.
fn deleted_files(bin: &std::path::Path) -> Option<bool> {
    for e in std::fs::read_dir(bin).ok()? {
        let e = e.ok()?;
        if e.file_type().ok()?.is_dir() {
            if deleted_files(&e.path())? {
                return Some(true);
            }
        } else if !e.file_name().eq_ignore_ascii_case("desktop.ini") {
            return Some(true);
        }
    }
    Some(false)
}

/// The most an empty drive uses for itself. More means files that the top folder does not show.
fn empty_at_most(fs: &str) -> u64 {
    if fs == "NTFS" { 300 * MB } else { 20 * MB }
}

/// This program's own text lies there, beside a start program.
fn is_ours(root: &str) -> bool {
    std::fs::read(format!("{root}READ ME FIRST.txt")).is_ok_and(|t| t.starts_with(b"SCORPION'S REBAR"))
        && std::path::Path::new(&format!("{root}EFI\\BOOT\\BOOTX64.EFI")).is_file()
}

/// BitLocker and device encryption leave their mark in the partition's first bytes.
fn encrypted(disk: &Open, offset: u64) -> Option<bool> {
    disk.read_at(offset, 4096).map(|b| &b[3..11] == b"-FVE-FS-")
}

fn volume(letter: char, raw: Option<&Open>, offset: u64, in_use: &[char]) -> Volume {
    let root = format!("{letter}:\\");
    let w = wide(&root);
    let (mut label, mut fs) = ([0u16; 64], [0u16; 64]);
    let null = std::ptr::null_mut::<u32>;
    let (mut free, mut total) = (0, 0);
    let known = unsafe { GetVolumeInformationW(w.as_ptr(), label.as_mut_ptr(), 64, null(), null(), null(), fs.as_mut_ptr(), 64) } != 0;
    if known {
        unsafe { GetDiskFreeSpaceExW(w.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) };
    }
    let mut holds = if known { contents(&root) } else { Contents::Unreadable };
    if holds == Contents::Empty && (total == 0 || total.saturating_sub(free) > empty_at_most(&narrow(&fs))) {
        holds = Contents::Unreadable;
    }
    Volume {
        letter,
        label: narrow(&label),
        fs: narrow(&fs),
        free,
        in_use: in_use.contains(&letter),
        encrypted: raw.and_then(|d| encrypted(d, offset)),
        asleep: !in_use.contains(&letter) && std::path::Path::new(&format!("{root}hiberfil.sys")).exists(),
        contents: holds,
    }
}

/// The drives that must never be touched: the one Windows runs from and the one this program was
/// started from.
fn in_use() -> Vec<char> {
    let program = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    [windows_folder(), program.trim_start_matches(r"\\?\").to_string()]
        .iter()
        .filter_map(|p| p.chars().next())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Every disk of the PC.
pub fn disks() -> Vec<Disk> {
    let places = places();
    let in_use = in_use();
    (0..128).filter_map(|n| disk(n, &places, &in_use)).collect()
}

/// The disk's name for Windows.
fn path(number: u32) -> String {
    format!(r"\\.\PhysicalDrive{number}")
}

/// Keeps the disk's number its own: while this is open, Windows gives the number to no other disk,
/// even if this one is pulled out.
pub fn hold(number: u32) -> Option<Open> {
    Open::device(&path(number), false)
}

fn disk(number: u32, places: &[Place], in_use: &[char]) -> Option<Disk> {
    let path = path(number);
    let open = Open::device(&path, false)?;
    let device = open.ask(ASK_DEVICE, &[0; 12], 2048)?;
    let geometry = open.ask(ASK_GEOMETRY, &[], 256)?;
    let size = u64_at(&geometry, 24);
    if device.len() < 32 || size == 0 {
        return None;
    }
    let raw = Open::device(&path, true);
    let table = open.ask(ASK_LAYOUT, &[], 48 + 144 * 260);
    let (mut style, mut parts, usable, mut dynamic) = table.as_deref().map_or((Style::None, Vec::new(), (0, 0), false), |b| layout(b, size));
    if matches!(style, Style::Mbr(_)) && raw.as_ref().and_then(|r| r.read_at(0, 8192)).is_some_and(|b| gpt_behind(&b)) {
        style = Style::None;
    }
    for p in &mut parts {
        let Some(place) = places.iter().find(|v| v.pieces.contains(&(number, p.offset))) else { continue };
        // A volume over several disks or pieces is not one partition.
        dynamic |= place.pieces.len() != 1;
        p.volume = place.letter.map(|l| volume(l, raw.as_ref(), p.offset, in_use));
    }
    let name = [text_at(&device, 12), text_at(&device, 16)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    Some(Disk {
        number,
        name: if name.is_empty() { format!("disk {number}") } else { name },
        serial: text_at(&device, 24),
        bus: match u32_at(&device, 28) {
            7 => Bus::Usb,
            1 | 3 | 8 | 10 | 11 | 17 => Bus::Internal,
            14 | 15 => Bus::Virtual,
            _ => Bus::Other,
        },
        removable: device[10] != 0,
        size,
        style,
        usable,
        parts,
        dynamic,
    })
}
