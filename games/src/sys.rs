//! More parts of Windows, declared by hand: only this program needs them.

#![allow(non_snake_case, clippy::upper_case_acronyms)]

use crate::win::{BOOL, HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM, narrow, wide};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

#[repr(C)]
pub struct OPENFILENAMEW {
    pub size: u32,
    pub owner: HWND,
    pub instance: HANDLE,
    pub filter: *const u16,
    pub custom: *mut u16,
    pub custom_len: u32,
    pub filter_index: u32,
    pub file: *mut u16,
    pub file_len: u32,
    pub title_out: *mut u16,
    pub title_len: u32,
    pub folder: *const u16,
    pub title: *const u16,
    pub flags: u32,
    pub file_offset: u16,
    pub extension: u16,
    pub default_ext: *const u16,
    pub data: LPARAM,
    pub hook: *const c_void,
    pub template: *const u16,
    pub reserved: *mut c_void,
    pub reserved2: u32,
    pub flags_ex: u32,
}

pub type Subclass = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn LoadLibraryExW(name: *const u16, file: HANDLE, flags: u32) -> HANDLE;
    pub fn GetProcAddress(dll: HANDLE, name: *const u8) -> *const c_void;
    pub fn GetDriveTypeW(root: *const u16) -> u32;
    pub fn OpenProcess(access: u32, inherit: BOOL, pid: u32) -> HANDLE;
    pub fn QueryFullProcessImageNameW(p: HANDLE, flags: u32, name: *mut u16, len: *mut u32) -> BOOL;
    pub fn GetProcessTimes(p: HANDLE, created: *mut u64, ended: *mut u64, kernel: *mut u64, user: *mut u64) -> BOOL;
    pub fn GetSystemTimeAsFileTime(t: *mut u64);
    pub fn GetLocalTime(t: *mut [u16; 8]);
    pub fn QueryPerformanceFrequency(f: *mut i64) -> BOOL;
    pub fn Beep(hertz: u32, ms: u32) -> BOOL;
    pub fn GlobalAlloc(flags: u32, len: usize) -> HANDLE;
    pub fn GlobalLock(h: HANDLE) -> *mut c_void;
    pub fn GlobalUnlock(h: HANDLE) -> BOOL;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterHotKey(h: HWND, id: i32, modifiers: u32, key: u32) -> BOOL;
    pub fn GetForegroundWindow() -> HWND;
    pub fn GetWindowThreadProcessId(h: HWND, pid: *mut u32) -> u32;
    pub fn OpenClipboard(h: HWND) -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(format: u32, data: HANDLE) -> HANDLE;
    pub fn CloseClipboard() -> BOOL;
    pub fn GetDC(h: HWND) -> HANDLE;
    pub fn ReleaseDC(h: HWND, dc: HANDLE) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateCompatibleDC(dc: HANDLE) -> HANDLE;
    pub fn CreateCompatibleBitmap(dc: HANDLE, w: i32, h: i32) -> HANDLE;
    pub fn DeleteDC(dc: HANDLE) -> BOOL;
    pub fn GetStockObject(i: i32) -> HANDLE;
    pub fn RoundRect(dc: HANDLE, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> BOOL;
    pub fn SetStretchBltMode(dc: HANDLE, mode: i32) -> i32;
    pub fn SetBrushOrgEx(dc: HANDLE, x: i32, y: i32, old: *mut c_void) -> BOOL;
    pub fn StretchBlt(to: HANDLE, x: i32, y: i32, w: i32, h: i32, from: HANDLE, fx: i32, fy: i32, fw: i32, fh: i32, how: u32) -> BOOL;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    pub fn SetWindowSubclass(h: HWND, f: Subclass, id: usize, data: usize) -> BOOL;
    pub fn DefSubclassProc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    pub fn GetOpenFileNameW(o: *mut OPENFILENAMEW) -> BOOL;
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetFolderPathW(h: HWND, folder: i32, token: HANDLE, flags: u32, path: *mut u16) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(key: isize, sub: *const u16, options: u32, access: u32, out: *mut isize) -> i32;
    fn RegEnumKeyExW(key: isize, i: u32, name: *mut u16, len: *mut u32, reserved: *mut u32, class: *mut u16, class_len: *mut u32, time: *mut u64) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

/// `C:\ProgramData`, the same for everybody on the PC, as NVIDIA's settings are.
pub const SHARED: i32 = 0x23;
pub const DESKTOP: i32 = 0x10;

pub fn folder(which: i32) -> Option<String> {
    let mut b = [0u16; 260];
    let r = unsafe { SHGetFolderPathW(null_mut(), which, null_mut(), 0, b.as_mut_ptr()) };
    (r == 0).then(|| narrow(&b)).filter(|p| !p.is_empty())
}

/// The names of the keys below this one, in `HKEY_LOCAL_MACHINE`.
pub fn registry_keys(key: &str) -> Vec<String> {
    let mut names = Vec::new();
    unsafe {
        let mut k = 0;
        if RegOpenKeyExW(0x8000_0002u32 as i32 as isize, wide(key).as_ptr(), 0, 0x20019, &mut k) != 0 {
            return names;
        }
        loop {
            let mut b = [0u16; 256];
            let mut len = 256;
            if RegEnumKeyExW(k, names.len() as u32, b.as_mut_ptr(), &mut len, null_mut(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            names.push(narrow(&b));
        }
        RegCloseKey(k);
    }
    names
}

/// Windows' clock, as a program's start time is given.
pub fn now() -> u64 {
    let mut t = 0;
    unsafe { GetSystemTimeAsFileTime(&mut t) };
    t
}

/// `2026-12-20 05:10`
pub fn clock() -> String {
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(&mut t) };
    format!("{}-{:02}-{:02} {:02}:{:02}", t[0], t[1], t[3], t[4], t[5])
}

/// A running program: only what Windows tells everybody, nothing of its memory.
pub struct Running {
    pub pid: u32,
    pub path: String,
    pub started: u64,
}

/// The program whose window is in front.
pub fn in_front() -> Option<Running> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        running(pid)
    }
}

pub fn running(pid: u32) -> Option<Running> {
    unsafe {
        let p = OpenProcess(0x1000, 0, pid);
        if pid == 0 || p.is_null() {
            return None;
        }
        let p = crate::win::Open(p);
        let mut name = [0u16; 1024];
        let mut len = 1024;
        let (mut started, mut other) = (0, [0u64; 3]);
        let [a, b, c] = &mut other;
        if QueryFullProcessImageNameW(p.0, 0, name.as_mut_ptr(), &mut len) == 0 || GetProcessTimes(p.0, &mut started, a, b, c) == 0 {
            return None;
        }
        Some(Running { pid, path: narrow(&name), started })
    }
}

/// Puts a text on the clipboard.
pub fn copy(h: HWND, text: &str) -> bool {
    let text = wide(text);
    unsafe {
        if OpenClipboard(h) == 0 {
            return false;
        }
        EmptyClipboard();
        let m = GlobalAlloc(2, text.len() * 2);
        let to = GlobalLock(m);
        let mut ok = false;
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(text.as_ptr(), to.cast(), text.len());
            GlobalUnlock(m);
            ok = !SetClipboardData(13, m).is_null();
        }
        CloseClipboard();
        ok
    }
}

/// Asks the person for a program.
pub fn pick_program(owner: HWND) -> Option<String> {
    let mut name = [0u16; 1024];
    let (filter, title) = (wide("Programs (*.exe)\0*.exe\0"), wide("Pick the game's program"));
    let mut o = OPENFILENAMEW {
        size: size_of::<OPENFILENAMEW>() as u32,
        owner,
        instance: null_mut(),
        filter: filter.as_ptr(),
        custom: null_mut(),
        custom_len: 0,
        filter_index: 1,
        file: name.as_mut_ptr(),
        file_len: name.len() as u32,
        title_out: null_mut(),
        title_len: 0,
        folder: null(),
        title: title.as_ptr(),
        // An existing file, no "read-only" box, and this program's folder stays as it is.
        flags: 0x8_0000 | 0x1000 | 0x800 | 0x8 | 0x4,
        file_offset: 0,
        extension: 0,
        default_ext: null(),
        data: 0,
        hook: null(),
        template: null(),
        reserved: null_mut(),
        reserved2: 0,
        flags_ex: 0,
    };
    (unsafe { GetOpenFileNameW(&mut o) } != 0).then(|| narrow(&name))
}

/// Draws the body of a switch with several places, the chosen one filled: four times as large, then
/// shrunk, which makes its edges smooth. The texts come on top.
pub unsafe fn draw_choice(dc: HANDLE, r: RECT, chosen: i32, places: i32, back: HANDLE) {
    use crate::win::{CreateSolidBrush, DeleteObject, FillRect, SelectObject};
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let (bw, bh) = (w * 4, h * 4);
    unsafe {
        let m = CreateCompatibleDC(dc);
        let bits = CreateCompatibleBitmap(dc, bw, bh);
        let old_bits = SelectObject(m, bits);
        FillRect(m, &RECT { left: 0, top: 0, right: bw, bottom: bh }, back);
        let old_pen = SelectObject(m, GetStockObject(8));
        let track = CreateSolidBrush(0xe4_e4_e4);
        let old_brush = SelectObject(m, track);
        RoundRect(m, 0, 0, bw, bh, bh, bh);
        let knob = CreateSolidBrush(if chosen == 0 { 0x80_80_80 } else { 0x2c8016 });
        SelectObject(m, knob);
        RoundRect(m, bw * chosen / places, 0, bw * (chosen + 1) / places, bh, bh, bh);
        SetStretchBltMode(dc, 4);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        StretchBlt(dc, r.left, r.top, w, h, m, 0, 0, bw, bh, 0xcc_0020);
        SelectObject(m, old_brush);
        SelectObject(m, old_pen);
        SelectObject(m, old_bits);
        DeleteObject(track);
        DeleteObject(knob);
        DeleteObject(bits);
        DeleteDC(m);
    }
}
