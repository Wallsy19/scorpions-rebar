//! Files on the partitions the firmware can read: the report, and Windows' own start program.

use crate::report::Out;
use crate::uefi::*;
use core::ffi::c_void;
use core::ptr::{null, null_mut, read_unaligned};

pub const REPORT: &str = "\\scorpions-rebar.txt";
/// There while the last try did not end well: the next start then waits for a key.
pub const FAILED: &str = "\\scorpions-rebar-failed.txt";
const WINDOWS: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";

const READ: u64 = 1;
const WRITE: u64 = 2;
const CREATE: u64 = 1 << 63;

/// `s` in UTF-16, ended by 0 (shorter than `N`).
fn wide<const N: usize>(s: &str) -> [u16; N] {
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

/// `text` as the whole of `name` on `partition`; none: the file goes.
///
/// # Safety
/// As for [`root`].
pub unsafe fn save(bs: &BootServices, partition: Handle, name: &str, text: Option<&Out>) -> Result<(), &'static str> {
    let path = wide::<48>(name);
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        let Some(root) = root(bs, partition) else { return Err("the firmware cannot write to this partition") };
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
        if ((*root).open)(root, &mut file, path.as_ptr(), READ | WRITE | CREATE, 0) != 0 {
            ((*root).close)(root);
            return Err("the file could not be made");
        }
        let mut written = text.len;
        let status = ((*file).write)(file, &mut written, text.buf.cast::<c_void>());
        ((*file).flush)(file);
        ((*file).close)(file);
        ((*root).close)(root);
        if status != 0 || written != text.len {
            return Err("it was not written whole");
        }
    }
    Ok(())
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
        let mut file: *mut File = null_mut();
        let found = ((*root).open)(root, &mut file, path.as_ptr(), READ, 0) == 0;
        if found {
            ((*file).close)(file);
        }
        ((*root).close)(root);
        found
    }
}

/// A partition with Windows' start files on it.
#[derive(Clone, Copy)]
pub struct Windows {
    pub partition: Handle,
    /// The partition's size in MB and its name, to tell two apart.
    pub mb: u64,
    pub label: [u8; 16],
}

impl Windows {
    pub const NONE: Windows = Windows { partition: null_mut(), mb: 0, label: [b' '; 16] };

    pub fn label(&self) -> &str {
        core::str::from_utf8(&self.label).unwrap_or("").trim_end()
    }
}

/// Every partition with Windows' start program, this program's own first. Their number.
///
/// # Safety
/// `bs` is the firmware's; `own` this program's partition.
pub unsafe fn windows(bs: &BootServices, own: Option<Handle>, list: &mut [Windows; 9]) -> usize {
    let mut n = 0;
    let mut handles: *mut Handle = null_mut();
    let mut count = 0usize;
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        if (bs.locate_handle_buffer)(BY_PROTOCOL, &SIMPLE_FS, null_mut(), &mut count, &mut handles) != 0 {
            return 0;
        }
        for pass in [true, false] {
            for i in 0..count {
                let p = *handles.add(i);
                if (Some(p) == own) != pass || n == list.len() || !there(bs, p, WINDOWS) {
                    continue;
                }
                let mut w = Windows { partition: p, ..Windows::NONE };
                if let Some(root) = root(bs, p) {
                    // EFI_FILE_SYSTEM_INFO: the volume's size at 16, its name at 36.
                    let mut info = [0u64; 64];
                    let mut size = size_of_val(&info);
                    if ((*root).get_info)(root, &FS_INFO, &mut size, info.as_mut_ptr().cast()) == 0 {
                        w.mb = info[2] >> 20;
                        let name = info.as_ptr().cast::<u8>().add(36).cast::<u16>();
                        for (k, c) in w.label.iter_mut().enumerate() {
                            match read_unaligned(name.add(k)) {
                                0 => break,
                                v @ 0x20..=0x7e => *c = v as u8,
                                _ => *c = b'?',
                            }
                        }
                    }
                    ((*root).close)(root);
                }
                list[n] = w;
                n += 1;
            }
        }
        (bs.free_pool)(handles.cast());
    }
    n
}

/// Loads Windows' start program from `partition`, without starting it.
///
/// # Safety
/// `bs` is the firmware's; `image` this program's handle; `partition` one [`windows`] found.
pub unsafe fn load(bs: &BootServices, image: Handle, partition: Handle) -> Result<Handle, &'static str> {
    // SAFETY: as the caller says; every pointer comes from the firmware.
    unsafe {
        let mut dp: *mut c_void = null_mut();
        if (bs.handle_protocol)(partition, &DEVICE_PATH, &mut dp) != 0 {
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
        let name = wide::<48>(WINDOWS);
        let node = 4 + (WINDOWS.len() + 1) * 2;
        path[len..len + 4].copy_from_slice(&[4, 4, node as u8, (node >> 8) as u8]);
        for (i, w) in name[..=WINDOWS.len()].iter().enumerate() {
            path[len + 4 + 2 * i..len + 6 + 2 * i].copy_from_slice(&w.to_le_bytes());
        }
        len += node;
        path[len..len + 4].copy_from_slice(&[0x7f, 0xff, 4, 0]);
        let mut h: Handle = null_mut();
        if (bs.load_image)(0, image, path.as_ptr().cast(), null(), 0, &mut h) != 0 || h.is_null() {
            return Err("its start program did not load");
        }
        Ok(h)
    }
}
