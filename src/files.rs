//! Files on the partitions the firmware can read: the report, and the start programs of the
//! systems on the PC: Windows' boot manager, and Linux's shim, GRUB or systemd-boot. The firmware's
//! own list of them (`BootOrder` and its `Boot####` entries) comes first; it is only read.

use crate::report::Out;
use crate::uefi::*;
use core::ffi::c_void;
use core::fmt::{self, Write};
use core::ptr::{null, null_mut, read_unaligned};

pub const REPORT: &str = "\\scorpions-rebar.txt";
/// There while the last try did not end well: the next start then waits for a key.
pub const FAILED: &str = "\\scorpions-rebar-failed.txt";
const WINDOWS: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";
/// What a firmware starts from a disk that no entry names; on this program's stick, this program.
const FALLBACK: &str = "\\EFI\\BOOT\\BOOTX64.EFI";
/// Linux's start programs, in the folder a distribution keeps under `\EFI`: shim, which starts the
/// GRUB beside it; GRUB alone; systemd-boot.
const LINUX: [&str; 3] = ["shimx64.efi", "grubx64.efi", "systemd-bootx64.efi"];
/// What lies beside a fallback program that is Linux's, as on Linux's live sticks: GRUB and shim's
/// key manager, GRUB's settings, or systemd-boot's.
const LINUX_BESIDE: [&str; 5] = [
    "\\EFI\\BOOT\\grubx64.efi",
    "\\EFI\\BOOT\\mmx64.efi",
    "\\EFI\\BOOT\\grub.cfg",
    "\\boot\\grub\\grub.cfg",
    "\\loader\\loader.conf",
];
/// EFI_FILE_INFO's attribute of a folder.
const DIRECTORY: u64 = 0x10;

const READ: u64 = 1;
const WRITE: u64 = 2;
const CREATE: u64 = 1 << 63;

/// `s` in UTF-16, ended by 0 (shorter than `N`).
pub fn wide<const N: usize>(s: &str) -> [u16; N] {
    let mut w = [0u16; N];
    for (o, c) in w.iter_mut().zip(s.bytes()).take(N - 1) {
        *o = c.into();
    }
    w
}

/// The partition this program was started from.
///
/// # Safety
/// `bs` is the firmware's; `image` this program's handle.
pub unsafe fn own_partition(bs: &BootServices, image: Handle) -> Option<Handle> {
    let mut li: *mut c_void = null_mut();
    // SAFETY: as the caller says.
    unsafe { ((bs.handle_protocol)(image, &LOADED_IMAGE, &mut li) == 0).then(|| (*li.cast::<LoadedImage>()).device_handle) }
}

/// # Safety
/// `bs` is the firmware's; `partition` a handle of it.
unsafe fn root(bs: &BootServices, partition: Handle) -> Option<*mut File> {
    let mut fs: *mut c_void = null_mut();
    let mut root: *mut File = null_mut();
    // SAFETY: as the caller says.
    unsafe {
        if (bs.handle_protocol)(partition, &SIMPLE_FS, &mut fs) != 0 {
            return None;
        }
        let fs = fs.cast::<SimpleFs>();
        (((*fs).open_volume)(fs, &mut root) == 0 && !root.is_null()).then_some(root)
    }
}

/// Why a file was not saved: the step that failed, and the firmware's answer (0: it gave none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotSaved(pub &'static str, pub Status);

impl fmt::Display for NotSaved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.1 {
            UNSUPPORTED | WRITE_PROTECTED | ACCESS_DENIED => "the BIOS can only read this drive, not write to it",
            VOLUME_FULL => "the drive is full",
            DEVICE_ERROR | VOLUME_CORRUPTED => "the drive has an error",
            _ => self.0,
        })?;
        if self.1 != 0 {
            write!(f, " (status {:#x})", self.1)?;
        }
        Ok(())
    }
}

/// `text` as the whole of `name` on `partition`; none: the file goes.
///
/// # Safety
/// As for [`root`].
pub unsafe fn save(bs: &BootServices, partition: Option<Handle>, name: &str, text: Option<&Out>) -> Result<(), NotSaved> {
    let path = wide::<48>(name);
    let Some(partition) = partition else { return Err(NotSaved("the BIOS does not say which drive this program is on", 0)) };
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        let Some(root) = root(bs, partition) else { return Err(NotSaved("the BIOS cannot open this drive", 0)) };
        let mut file: *mut File = null_mut();
        // An older one goes first, so that none of it is left at the end.
        if ((*root).open)(root, &mut file, path.as_ptr(), READ | WRITE, 0) == 0 {
            ((*file).delete)(file);
        }
        let Some(text) = text else {
            ((*root).close)(root);
            return Ok(());
        };
        let mut file: *mut File = null_mut();
        let status = ((*root).open)(root, &mut file, path.as_ptr(), READ | WRITE | CREATE, 0);
        if status != 0 {
            ((*root).close)(root);
            return Err(NotSaved("the file could not be made", status));
        }
        let mut written = text.len;
        let status = ((*file).write)(file, &mut written, text.buf.cast::<c_void>());
        let flushed = ((*file).flush)(file);
        ((*file).close)(file);
        // Looked for again: a firmware may say yes to all of it and write nothing.
        let found = exists(root, &path);
        ((*root).close)(root);
        if status != 0 || written != text.len {
            return Err(NotSaved("the file was not written whole", status));
        }
        if flushed != 0 {
            return Err(NotSaved("the file did not reach the drive", flushed));
        }
        if !found {
            return Err(NotSaved("the BIOS said it was saved, but the file is not there", 0));
        }
    }
    Ok(())
}

/// `partition` with its size and name, for [`System::place`].
///
/// # Safety
/// As for [`root`].
pub unsafe fn drive(bs: &BootServices, partition: Option<Handle>) -> System {
    let mut s = System { partition: partition.unwrap_or(null_mut()), ..System::NONE };
    if partition.is_some() {
        // SAFETY: as the caller says.
        unsafe { volume(bs, &mut s) };
    }
    s
}

/// Whether `name` is on `partition`.
///
/// # Safety
/// As for [`root`].
pub unsafe fn there(bs: &BootServices, partition: Handle, name: &str) -> bool {
    let path = wide::<48>(name);
    // SAFETY: as for `save`.
    unsafe {
        let Some(root) = root(bs, partition) else { return false };
        let found = exists(root, &path);
        ((*root).close)(root);
        found
    }
}

/// Whether the file `path` (ended by 0) is under `root`.
///
/// # Safety
/// `root` is an open folder of the firmware's.
unsafe fn exists(root: *mut File, path: &[u16]) -> bool {
    let mut file: *mut File = null_mut();
    // SAFETY: as the caller says.
    unsafe {
        let found = ((*root).open)(root, &mut file, path.as_ptr(), READ, 0) == 0;
        if found {
            ((*file).close)(file);
        }
        found
    }
}

/// Whether the fallback program under `root` is Linux's: [`LINUX_BESIDE`].
///
/// # Safety
/// `root` is an open folder of the firmware's.
unsafe fn linux_beside(root: *mut File) -> bool {
    // SAFETY: as the caller says.
    LINUX_BESIDE.iter().any(|p| unsafe { exists(root, &wide::<32>(p)) })
}

/// A path on a partition, in UTF-16 as the firmware has it, ended by 0.
pub type Path = [u16; 96];

fn length(p: &[u16]) -> usize {
    p.iter().position(|&c| c == 0).unwrap_or(p.len())
}

/// FAT does not tell capitals from small letters, nor do firmwares `/` from `\`.
fn fold(c: u16) -> u16 {
    match c {
        0x41..=0x5a => c + 0x20,
        0x2f => 0x5c,
        _ => c,
    }
}

/// Whether two paths or names are the same, as FAT sees them.
pub fn same(a: &[u16], b: &[u16]) -> bool {
    let (n, m) = (length(a), length(b));
    n == m && a[..n].iter().zip(&b[..m]).all(|(&x, &y)| fold(x) == fold(y))
}

fn same_str(a: &[u16], b: &str) -> bool {
    let n = length(a);
    n == b.len() && a[..n].iter().zip(b.bytes()).all(|(&x, y)| fold(x) == fold(y.into()))
}

/// The folder a path is in: all of it before its last `\`.
fn folder(p: &[u16]) -> &[u16] {
    let n = length(p);
    &p[..p[..n].iter().rposition(|&c| c == 0x5c).unwrap_or(0)]
}

/// The file's own name, after its folder.
fn file_name(p: &[u16]) -> &[u16] {
    let n = length(p);
    &p[(folder(p).len() + 1).min(n)..n]
}

/// Text in UTF-16, up to its 0; what is not ASCII shows as `?`.
pub struct Text<'a>(pub &'a [u16]);

impl fmt::Display for Text<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &c in &self.0[..length(self.0)] {
            f.write_char(if (0x20..0x7f).contains(&c) { c as u8 as char } else { '?' })?;
        }
        Ok(())
    }
}

/// Which system a start program belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Windows,
    Linux,
    Other,
}

impl Os {
    pub fn not_started(self) -> &'static str {
        match self {
            Os::Windows => "Windows did not start",
            Os::Linux => "Linux did not start",
            Os::Other => "the system did not start",
        }
    }

    /// By the program's name; by the entry's name too, for a Linux started without a boot manager.
    fn of(path: &[u16], name: &[u8]) -> Os {
        let file = file_name(path);
        let linux = name.windows(5).any(|w| w.eq_ignore_ascii_case(b"linux"));
        if same_str(file, "bootmgfw.efi") {
            Os::Windows
        } else if LINUX.iter().any(|l| same_str(file, l)) || same_str(folder(path), "\\EFI\\Linux") || file.len() >= 7 && same_str(&file[..7], "vmlinuz") || linux {
            Os::Linux
        } else {
            Os::Other
        }
    }
}

/// A system's start program on a partition.
#[derive(Clone, Copy)]
pub struct System {
    pub partition: Handle,
    pub os: Os,
    pub path: Path,
    /// The firmware's name for it (its entry's description), or the folder it is in.
    pub name: [u8; 32],
    /// The firmware's entry it came from, `Boot####`.
    pub entry: Option<u16>,
    /// The entry's optional data, which the firmware hands the program when it starts it.
    pub options: *const u8,
    pub options_len: usize,
    /// The partition's size in MB and its name, to tell two apart.
    pub mb: u64,
    pub label: [u8; 16],
}

impl System {
    pub const NONE: System = System {
        partition: null_mut(),
        os: Os::Other,
        path: [0; 96],
        name: [b' '; 32],
        entry: None,
        options: null(),
        options_len: 0,
        mb: 0,
        label: [b' '; 16],
    };

    pub fn label(&self) -> &str {
        core::str::from_utf8(&self.label).unwrap_or("").trim_end()
    }

    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name).unwrap_or("").trim_end()
    }

    /// Where it is: the partition's size and name.
    pub fn place(&self) -> Place<'_> {
        Place(self)
    }

    /// What the screen calls it.
    pub fn title(&self) -> &str {
        match self.os {
            Os::Windows => "Windows",
            _ if !self.name().is_empty() => self.name(),
            _ => "the system",
        }
    }

    fn named(&mut self, name: impl IntoIterator<Item = u16>) {
        for (o, c) in self.name.iter_mut().zip(name.into_iter().take_while(|&c| c != 0)) {
            *o = if (0x20..0x7f).contains(&c) { c as u8 } else { b'?' };
        }
    }
}

/// A system's partition as text: `100 MB SYSTEM`.
pub struct Place<'a>(&'a System);

impl fmt::Display for Place<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} MB", self.0.mb)?;
        if !self.0.label().is_empty() {
            write!(f, " {}", self.0.label())?;
        }
        Ok(())
    }
}

/// A partition the firmware reads, and its place on its disk.
#[derive(Clone, Copy)]
struct Part {
    handle: Handle,
    hd: Option<Hd>,
}

/// A device path's hard-drive node: the partition's number and its disk's signature (GPT: the
/// partition's own GUID).
#[derive(Clone, Copy, PartialEq, Eq)]
struct Hd {
    number: u32,
    signature: [u8; 16],
    kind: u8,
}

impl Hd {
    fn of(node: &[u8]) -> Option<Hd> {
        (node.len() >= 42).then(|| {
            let mut signature = [0; 16];
            signature.copy_from_slice(&node[24..40]);
            Hd { number: u32::from_le_bytes([node[4], node[5], node[6], node[7]]), signature, kind: node[41] }
        })
    }
}

/// The nodes of the device path at `p`, no further than `limit` bytes: its type, its subtype, all
/// of it. Whether its end was found.
///
/// # Safety
/// `p` holds a device path, or `limit` bytes.
unsafe fn nodes(p: *const u8, limit: usize, mut each: impl FnMut(u8, u8, &[u8])) -> bool {
    let mut at = 0;
    while at + 4 <= limit {
        // SAFETY: as the caller says; each node is checked to lie within.
        unsafe {
            let (kind, sub) = (*p.add(at), *p.add(at + 1));
            if kind == 0x7f && sub == 0xff {
                return true;
            }
            let len = usize::from(read_unaligned(p.add(at + 2).cast::<u16>()));
            if len < 4 || at + len > limit {
                return false;
            }
            each(kind, sub, core::slice::from_raw_parts(p.add(at), len));
            at += len;
        }
    }
    false
}

/// A file-path node's text added to `path`; false where it does not fit.
fn append(path: &mut Path, node: &[u8]) -> bool {
    let n = length(path);
    let text = node[4..].as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).take_while(|&c| c != 0);
    for (i, c) in text.enumerate() {
        if n + i + 1 >= path.len() {
            return false;
        }
        path[n + i] = c;
    }
    true
}

/// The hard-drive node and the file of a device path.
///
/// # Safety
/// As for [`nodes`].
unsafe fn place(p: *const u8, limit: usize) -> (Option<Hd>, Path) {
    let (mut hd, mut path, mut fits) = (None, [0u16; 96], true);
    // SAFETY: as the caller says.
    let ended = unsafe {
        nodes(p, limit, |kind, sub, node| match (kind, sub) {
            (4, 1) => hd = Hd::of(node),
            (4, 4) => fits &= append(&mut path, node),
            _ => {}
        })
    };
    if !ended || !fits {
        path = [0; 96];
    }
    (hd, path)
}

/// This program's partition and its own path there.
///
/// # Safety
/// `bs` is the firmware's; `image` this program's handle.
unsafe fn own(bs: &BootServices, image: Handle) -> (Option<Handle>, Path) {
    let mut li: *mut c_void = null_mut();
    // SAFETY: as the caller says.
    unsafe {
        if (bs.handle_protocol)(image, &LOADED_IMAGE, &mut li) != 0 || li.is_null() {
            return (None, [0; 96]);
        }
        let li = &*li.cast::<LoadedImage>();
        let path = if li.file_path.is_null() { [0; 96] } else { place(li.file_path, 4096).1 };
        (Some(li.device_handle), path)
    }
}

/// The partitions the firmware reads, with where each lies.
///
/// # Safety
/// `bs` is the firmware's.
unsafe fn partitions(bs: &BootServices, list: &mut [Part; 32]) -> usize {
    let mut handles: *mut Handle = null_mut();
    let mut count = 0usize;
    let mut n = 0;
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        if (bs.locate_handle_buffer)(BY_PROTOCOL, &SIMPLE_FS, null_mut(), &mut count, &mut handles) != 0 {
            return 0;
        }
        for i in 0..count.min(list.len()) {
            let handle = *handles.add(i);
            let mut dp: *mut c_void = null_mut();
            let hd = if (bs.handle_protocol)(handle, &DEVICE_PATH, &mut dp) == 0 && !dp.is_null() { place(dp.cast(), 4096).0 } else { None };
            list[n] = Part { handle, hd };
            n += 1;
        }
        (bs.free_pool)(handles.cast());
    }
    n
}

/// The firmware's entry `Boot####` as a start program on one of `parts`, or why it is not one.
///
/// # Safety
/// `bs` and `rt` are the firmware's.
unsafe fn entry(bs: &BootServices, rt: &RuntimeServices, out: &mut Out, number: u16, parts: &[Part]) -> Result<System, &'static str> {
    let mut name = [0u16; 9];
    for (o, c) in name.iter_mut().zip(b"Boot".iter().copied().chain((0..4).rev().map(|k| b"0123456789ABCDEF"[usize::from(number >> (4 * k) & 0xf)]))) {
        *o = c.into();
    }
    let mut buf = [0u64; 512];
    let mut size = size_of_val(&buf);
    // SAFETY: as the caller says; the variable is read into `buf`.
    let status = unsafe { (rt.get_variable)(name.as_ptr(), &GLOBAL_VARIABLE, null_mut(), &mut size, buf.as_mut_ptr().cast()) };
    let _ = write!(out, "{}", Text(&name));
    if status != 0 || size > size_of_val(&buf) {
        return Err("not readable");
    }
    // SAFETY: `size` bytes of `buf` hold the entry.
    let b = unsafe { core::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), size) };
    // EFI_LOAD_OPTION: attributes, the device path's length, the name, the device path, the rest.
    if b.len() < 8 {
        return Err("too short");
    }
    let attributes = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    let path_len = usize::from(u16::from_le_bytes([b[4], b[5]]));
    let text = b[6..].as_chunks::<2>().0;
    let chars = text.iter().position(|&c| c == [0, 0]).ok_or("no name")?;
    let mut s = System { entry: Some(number), ..System::NONE };
    s.named(text[..chars].iter().map(|&c| u16::from_le_bytes(c)));
    let _ = write!(out, " \"{}\"", s.name());
    let at = 6 + 2 * (chars + 1);
    if at + path_len > b.len() {
        return Err("does not fit together");
    }
    // SAFETY: the device path lies within `b`, and is no longer than `path_len`.
    let (hd, path) = unsafe { place(b.as_ptr().add(at), path_len) };
    s.path = path;
    if length(&s.path) > 0 {
        let _ = write!(out, " {}", Text(&s.path));
    }
    if attributes & 1 == 0 {
        return Err("turned off");
    }
    if attributes >> 8 & 0x1f != 0 {
        return Err("a program, not a system");
    }
    if length(&s.path) == 0 {
        return Err("names no file");
    }
    let Some(hd) = hd else { return Err("names no partition") };
    let Some(part) = parts.iter().find(|p| p.hd == Some(hd)) else { return Err("on a disk the firmware does not show") };
    s.partition = part.handle;
    // SAFETY: as the caller says.
    unsafe {
        let Some(root) = root(bs, part.handle) else { return Err("on a partition the firmware cannot read") };
        let found = exists(root, &s.path);
        s.os = Os::of(&s.path, &s.name);
        if found && s.os == Os::Other && same_str(&s.path, FALLBACK) && linux_beside(root) {
            s.os = Os::Linux;
        }
        ((*root).close)(root);
        if !found {
            return Err("its file is not there");
        }
    }
    // What follows the device path is the firmware's to hand on as it is.
    let rest = &b[at + path_len..];
    if !rest.is_empty() {
        let mut copy: *mut c_void = null_mut();
        // SAFETY: the firmware's pool; the copy is kept for the start.
        unsafe {
            if (bs.allocate_pool)(LOADER_DATA, rest.len(), &mut copy) != 0 {
                return Err("no memory for its options");
            }
            core::ptr::copy_nonoverlapping(rest.as_ptr(), copy.cast::<u8>(), rest.len());
        }
        (s.options, s.options_len) = (copy.cast_const().cast(), rest.len());
    }
    Ok(s)
}

/// The folders in `\EFI` under `root`, as many as fit.
///
/// # Safety
/// `root` is an open folder of the firmware's.
unsafe fn folders(root: *mut File, list: &mut [[u16; 32]; 16]) -> usize {
    let efi = wide::<8>("\\EFI");
    let mut dir: *mut File = null_mut();
    let mut n = 0;
    // SAFETY: as the caller says; each entry is read into `info`.
    unsafe {
        if ((*root).open)(root, &mut dir, efi.as_ptr(), READ, 0) != 0 || dir.is_null() {
            return 0;
        }
        let mut info = [0u64; 128];
        for _ in 0..64 {
            let mut size = size_of_val(&info);
            if ((*dir).read)(dir, &mut size, info.as_mut_ptr().cast()) != 0 || size <= 80 || size > size_of_val(&info) {
                break;
            }
            // EFI_FILE_INFO: the attribute at 72, the name from 80.
            if info[9] & DIRECTORY == 0 || n == list.len() {
                continue;
            }
            let name = info.as_ptr().cast::<u8>().add(80).cast::<u16>();
            let mut f = [0u16; 32];
            let mut k = 0;
            while k < f.len() && 80 + 2 * k + 2 <= size {
                let c = read_unaligned(name.add(k));
                if c == 0 {
                    break;
                }
                f[k] = c;
                k += 1;
            }
            if k == 0 || k == f.len() || same_str(&f, ".") || same_str(&f, "..") {
                continue;
            }
            list[n] = f;
            n += 1;
        }
        ((*dir).close)(dir);
    }
    n
}

/// The start programs on `p` that `list` does not hold yet: Windows', then one in each folder of
/// `\EFI` that holds one of Linux's; where there is none of them and `list` has nothing on `p`, a
/// fallback program that is Linux's. `own`: this program's path, on its own partition.
///
/// # Safety
/// `bs` is the firmware's; `p` a partition of it.
unsafe fn scan(bs: &BootServices, out: &mut Out, p: Handle, own: Option<&Path>, list: &mut [System; 9], n: &mut usize) {
    // SAFETY: as the caller says.
    unsafe {
        let Some(root) = root(bs, p) else { return };
        let mut found = [System::NONE; 17];
        let mut k = 0;
        let windows = wide::<96>(WINDOWS);
        if exists(root, &windows) {
            found[0] = System { partition: p, os: Os::Windows, path: windows, ..System::NONE };
            found[0].named("Windows".encode_utf16());
            k += 1;
        }
        let mut names = [[0u16; 32]; 16];
        let count = folders(root, &mut names);
        for d in &names[..count] {
            if same_str(d, "BOOT") || same_str(d, "Microsoft") {
                continue;
            }
            for file in LINUX {
                let mut path = [0u16; 96];
                let full = b"\\EFI\\".iter().map(|&c| u16::from(c)).chain(d[..length(d)].iter().copied()).chain(core::iter::once(0x5c)).chain(file.encode_utf16());
                for (o, c) in path.iter_mut().zip(full).take(95) {
                    *o = c;
                }
                if exists(root, &path) {
                    found[k] = System { partition: p, os: Os::Linux, path, ..System::NONE };
                    if same_str(d, "systemd") {
                        found[k].named("systemd-boot".encode_utf16());
                    } else {
                        found[k].named(d.iter().copied());
                    }
                    k += 1;
                    break;
                }
            }
        }
        // A stick's or disk's fallback program, where nothing else is: Linux's live sticks start
        // this way. Only Linux's: what else starts from there (Windows' setup, tools) is left alone.
        // Never on this program's own stick: started through shim for Secure Boot, the stick holds
        // shim as its fallback program, with this program as `grubx64.efi` beside it.
        let fallback = wide::<96>(FALLBACK);
        let alone = k == 0 && own.is_none() && !list[..*n].iter().any(|o| o.partition == p);
        if alone && exists(root, &fallback) {
            if linux_beside(root) {
                found[0] = System { partition: p, os: Os::Linux, path: fallback, ..System::NONE };
                found[0].named("Linux".encode_utf16());
                k = 1;
            } else {
                let _ = writeln!(out, "left out: {}, neither Windows' nor Linux's", Text(&fallback));
            }
        }
        for s in &found[..k] {
            // An entry names it already, or another program of the same folder.
            let taken = list[..*n].iter().any(|o| o.partition == p && same(folder(&o.path), folder(&s.path)));
            if *n == list.len() || taken || own.is_some_and(|o| same(&s.path, o)) {
                continue;
            }
            let _ = writeln!(out, "found: {}", Text(&s.path));
            list[*n] = *s;
            *n += 1;
        }
        ((*root).close)(root);
    }
}

/// The partition's size in MB and its name.
///
/// # Safety
/// `bs` is the firmware's; `p` a partition of it.
unsafe fn volume(bs: &BootServices, s: &mut System) {
    // SAFETY: as the caller says.
    unsafe {
        let Some(root) = root(bs, s.partition) else { return };
        // EFI_FILE_SYSTEM_INFO: the volume's size at 16, its name at 36.
        let mut info = [0u64; 64];
        let mut size = size_of_val(&info);
        if ((*root).get_info)(root, &FS_INFO, &mut size, info.as_mut_ptr().cast()) == 0 {
            s.mb = info[2] >> 20;
            let name = info.as_ptr().cast::<u8>().add(36).cast::<u16>();
            for (k, c) in s.label.iter_mut().enumerate() {
                match read_unaligned(name.add(k)) {
                    0 => break,
                    v @ 0x20..=0x7e => *c = v as u8,
                    _ => *c = b'?',
                }
            }
        }
        ((*root).close)(root);
    }
}

/// The systems this PC can start, the firmware's own order first: every active entry of its
/// `BootOrder` whose file is on a partition the firmware reads, but this program itself; then what
/// lies on the partitions that no entry names, this program's own partition first. Their number.
///
/// # Safety
/// `bs` and `rt` are the firmware's; `image` this program's handle.
pub unsafe fn systems(bs: &BootServices, rt: &RuntimeServices, image: Handle, out: &mut Out, list: &mut [System; 9]) -> usize {
    let _ = writeln!(out, "\n== Systems ==");
    let mut parts = [Part { handle: null_mut(), hd: None }; 32];
    let mut n = 0;
    // SAFETY: as the caller says.
    unsafe {
        let (own_part, own_path) = own(bs, image);
        let _ = writeln!(out, "this program: {}", Text(&own_path));
        let count = partitions(bs, &mut parts);
        let parts = &parts[..count];
        let mut order = [0u16; 64];
        let mut size = size_of_val(&order);
        let name = wide::<10>("BootOrder");
        let status = (rt.get_variable)(name.as_ptr(), &GLOBAL_VARIABLE, null_mut(), &mut size, order.as_mut_ptr().cast());
        if status == 0 && size <= size_of_val(&order) {
            let _ = write!(out, "BootOrder:");
            for o in &order[..size / 2] {
                let _ = write!(out, " {o:04X}");
            }
            let _ = writeln!(out);
            for &number in &order[..size / 2] {
                let why = match entry(bs, rt, out, number, parts) {
                    Err(why) => why,
                    Ok(s) if Some(s.partition) == own_part && (same(&s.path, &own_path) || same_str(&s.path, FALLBACK)) => "this program itself",
                    Ok(s) if list[..n].iter().any(|o| o.partition == s.partition && same(&o.path, &s.path)) => "named twice",
                    Ok(_) if n == list.len() => "one too many",
                    Ok(s) => {
                        list[n] = s;
                        n += 1;
                        "taken"
                    }
                };
                let _ = writeln!(out, ": {why}");
            }
        } else if status == NOT_FOUND {
            let _ = writeln!(out, "BootOrder: none");
        } else {
            let _ = writeln!(out, "BootOrder: not readable ({status:#x})");
        }
        for pass in [true, false] {
            for p in parts.iter().filter(|p| (Some(p.handle) == own_part) == pass) {
                scan(bs, out, p.handle, pass.then_some(&own_path), list, &mut n);
            }
        }
        // A disk's fallback program is left out where its partition has a system of its own listed:
        // it is mostly a copy of that one.
        let mut kept = 0;
        for i in 0..n {
            let s = list[i];
            let copy = same_str(&s.path, FALLBACK) && list[..n].iter().any(|o| o.partition == s.partition && !same_str(&o.path, FALLBACK));
            if copy {
                let _ = writeln!(out, "left out: \"{}\" {}, a copy of the system beside it", s.name(), Text(&s.path));
            } else {
                list[kept] = s;
                kept += 1;
            }
        }
        n = kept;
        let _ = writeln!(out, "systems to start: {n}");
        for (i, s) in list[..n].iter_mut().enumerate() {
            volume(bs, s);
            let _ = write!(out, "  {}  {} ({:?}): {}, {}", i + 1, s.name(), s.os, Text(&s.path), s.place());
            if let Some(e) = s.entry {
                let _ = write!(out, ", Boot{e:04X}");
            }
            if s.options_len > 0 {
                let _ = write!(out, ", {} bytes of options", s.options_len);
            }
            let _ = writeln!(out);
        }
    }
    n
}

/// Loads a system's start program, without starting it, and hands it its entry's options as the
/// firmware would.
///
/// # Safety
/// `bs` is the firmware's; `image` this program's handle; `s` one [`systems`] found.
pub unsafe fn load(bs: &BootServices, image: Handle, s: &System) -> Result<Handle, &'static str> {
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        let mut dp: *mut c_void = null_mut();
        if (bs.handle_protocol)(s.partition, &DEVICE_PATH, &mut dp) != 0 {
            return Err("its partition has no device path");
        }
        // The partition's device path, then the file, then the end.
        let mut path = [0u8; 1024];
        let mut len = 0usize;
        let mut p = dp.cast::<u8>();
        while !(*p == 0x7f && *p.add(1) == 0xff) {
            let node = usize::from(read_unaligned(p.add(2).cast::<u16>()));
            if node < 4 || len + node > 800 {
                return Err("its partition's device path is not understood");
            }
            core::ptr::copy_nonoverlapping(p, path.as_mut_ptr().add(len), node);
            len += node;
            p = p.add(node);
        }
        let chars = length(&s.path);
        let node = 4 + (chars + 1) * 2;
        path[len..len + 4].copy_from_slice(&[4, 4, node as u8, (node >> 8) as u8]);
        for (i, w) in s.path[..chars].iter().chain(&[0]).enumerate() {
            path[len + 4 + 2 * i..len + 6 + 2 * i].copy_from_slice(&w.to_le_bytes());
        }
        len += node;
        path[len..len + 4].copy_from_slice(&[0x7f, 0xff, 4, 0]);
        let mut h: Handle = null_mut();
        if (bs.load_image)(0, image, path.as_ptr().cast(), null(), 0, &mut h) != 0 || h.is_null() {
            return Err("its start program did not load");
        }
        if s.options_len > 0 {
            let mut li: *mut c_void = null_mut();
            if (bs.handle_protocol)(h, &LOADED_IMAGE, &mut li) == 0 && !li.is_null() {
                let li = li.cast::<LoadedImage>();
                (*li).load_options = s.options.cast();
                (*li).load_options_size = s.options_len as u32;
            }
        }
        Ok(h)
    }
}
