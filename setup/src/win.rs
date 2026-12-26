//! The parts of Windows this program calls, declared by hand: no other crates are used.

#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

use std::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type BOOL = i32;

pub const INVALID_HANDLE: HANDLE = -1isize as HANDLE;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
    pub time: u32,
    pub pt: [i32; 2],
}

#[repr(C)]
pub struct WNDCLASSEXW {
    pub size: u32,
    pub style: u32,
    pub proc_: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    pub cls_extra: i32,
    pub wnd_extra: i32,
    pub instance: HANDLE,
    pub icon: HANDLE,
    pub cursor: HANDLE,
    pub background: HANDLE,
    pub menu: *const u16,
    pub class: *const u16,
    pub icon_small: HANDLE,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HANDLE,
    pub erase: BOOL,
    pub paint: RECT,
    pub restore: BOOL,
    pub update: BOOL,
    pub reserved: [u8; 32],
}

#[repr(C)]
pub struct DRAWITEMSTRUCT {
    pub ctl_type: u32,
    pub ctl_id: u32,
    pub item_id: u32,
    pub action: u32,
    pub state: u32,
    pub hwnd: HWND,
    pub hdc: HANDLE,
    pub rect: RECT,
    pub data: usize,
}

#[repr(C)]
pub struct INITCOMMONCONTROLSEX {
    pub size: u32,
    pub classes: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *const c_void, how: u32, flags: u32, template: HANDLE) -> HANDLE;
    pub fn CloseHandle(h: HANDLE) -> BOOL;
    pub fn DeviceIoControl(h: HANDLE, code: u32, inp: *const c_void, in_len: u32, out: *mut c_void, out_len: u32, done: *mut u32, ov: *mut c_void) -> BOOL;
    pub fn ReadFile(h: HANDLE, buf: *mut c_void, len: u32, done: *mut u32, ov: *mut c_void) -> BOOL;
    pub fn SetFilePointerEx(h: HANDLE, to: i64, new: *mut i64, how: u32) -> BOOL;
    pub fn FindFirstVolumeW(name: *mut u16, len: u32) -> HANDLE;
    pub fn FindNextVolumeW(h: HANDLE, name: *mut u16, len: u32) -> BOOL;
    pub fn FindVolumeClose(h: HANDLE) -> BOOL;
    pub fn GetVolumePathNamesForVolumeNameW(volume: *const u16, paths: *mut u16, len: u32, need: *mut u32) -> BOOL;
    pub fn GetVolumeInformationW(root: *const u16, label: *mut u16, label_len: u32, serial: *mut u32, max: *mut u32, flags: *mut u32, fs: *mut u16, fs_len: u32) -> BOOL;
    pub fn GetDiskFreeSpaceExW(root: *const u16, avail: *mut u64, total: *mut u64, free: *mut u64) -> BOOL;
    pub fn SetVolumeMountPointW(path: *const u16, volume: *const u16) -> BOOL;
    pub fn GetLogicalDrives() -> u32;
    pub fn GetSystemDirectoryW(buf: *mut u16, len: u32) -> u32;
    pub fn GetSystemWindowsDirectoryW(buf: *mut u16, len: u32) -> u32;
    pub fn GetFirmwareType(kind: *mut u32) -> BOOL;
    pub fn SetErrorMode(mode: u32) -> u32;
    pub fn SetDefaultDllDirectories(flags: u32) -> BOOL;
    pub fn GetModuleHandleW(name: *const u16) -> HANDLE;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn MultiByteToWideChar(cp: u32, flags: u32, s: *const u8, len: i32, out: *mut u16, out_len: i32) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
    fn RegOpenKeyExW(key: isize, sub: *const u16, options: u32, access: u32, out: *mut isize) -> i32;
    fn RegCreateKeyExW(key: isize, sub: *const u16, zero: u32, class: *const u16, options: u32, access: u32, sa: *const c_void, out: *mut isize, what: *mut u32) -> i32;
    fn RegQueryValueExW(key: isize, name: *const u16, zero: *const u32, kind: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegSetValueExW(key: isize, name: *const u16, zero: u32, kind: u32, data: *const u8, len: u32) -> i32;
    fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
    fn RegDeleteKeyExW(key: isize, sub: *const u16, access: u32, zero: u32) -> i32;
    fn RegQueryInfoKeyW(
        key: isize, class: *mut u16, class_len: *mut u32, zero: *const u32, keys: *mut u32, longest_key: *mut u32, longest_class: *mut u32,
        values: *mut u32, longest_name: *mut u32, longest_value: *mut u32, security: *mut u32, time: *mut u64,
    ) -> i32;
    fn RegFlushKey(key: isize) -> i32;
    fn RegCloseKey(key: isize) -> i32;
    pub fn OpenProcessToken(p: HANDLE, access: u32, token: *mut HANDLE) -> BOOL;
    pub fn GetTokenInformation(token: HANDLE, class: u32, out: *mut c_void, len: u32, need: *mut u32) -> BOOL;
}

#[link(name = "user32")]
unsafe extern "system" {
    pub fn RegisterClassExW(c: *const WNDCLASSEXW) -> u16;
    pub fn CreateWindowExW(ex: u32, class: *const u16, title: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: HWND, menu: HANDLE, inst: HANDLE, p: *const c_void) -> HWND;
    pub fn DefWindowProcW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn DestroyWindow(h: HWND) -> BOOL;
    pub fn ShowWindow(h: HWND, how: i32) -> BOOL;
    pub fn GetMessageW(m: *mut MSG, h: HWND, a: u32, b: u32) -> BOOL;
    pub fn TranslateMessage(m: *const MSG) -> BOOL;
    pub fn DispatchMessageW(m: *const MSG) -> LRESULT;
    pub fn IsDialogMessageW(h: HWND, m: *mut MSG) -> BOOL;
    pub fn PostMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> BOOL;
    pub fn SendMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn PostQuitMessage(code: i32);
    pub fn MessageBoxW(h: HWND, text: *const u16, title: *const u16, kind: u32) -> i32;
    pub fn SetWindowTextW(h: HWND, text: *const u16) -> BOOL;
    pub fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, w: i32, hh: i32, flags: u32) -> BOOL;
    pub fn GetClientRect(h: HWND, r: *mut RECT) -> BOOL;
    pub fn GetWindowRect(h: HWND, r: *mut RECT) -> BOOL;
    pub fn InvalidateRect(h: HWND, r: *const RECT, erase: BOOL) -> BOOL;
    pub fn EnableWindow(h: HWND, on: BOOL) -> BOOL;
    pub fn SetFocus(h: HWND) -> HWND;
    pub fn SetTimer(h: HWND, id: usize, ms: u32, f: *const c_void) -> usize;
    pub fn KillTimer(h: HWND, id: usize) -> BOOL;
    pub fn BeginPaint(h: HWND, p: *mut PAINTSTRUCT) -> HANDLE;
    pub fn EndPaint(h: HWND, p: *const PAINTSTRUCT) -> BOOL;
    pub fn FillRect(dc: HANDLE, r: *const RECT, brush: HANDLE) -> i32;
    pub fn DrawTextW(dc: HANDLE, s: *const u16, n: i32, r: *mut RECT, f: u32) -> i32;
    pub fn DrawFocusRect(dc: HANDLE, r: *const RECT) -> BOOL;
    pub fn DrawIconEx(dc: HANDLE, x: i32, y: i32, icon: HANDLE, w: i32, h: i32, step: u32, brush: HANDLE, flags: u32) -> BOOL;
    pub fn LoadImageW(inst: HANDLE, name: *const u16, kind: u32, w: i32, h: i32, flags: u32) -> HANDLE;
    pub fn LoadCursorW(inst: HANDLE, name: *const u16) -> HANDLE;
    pub fn GetDpiForWindow(h: HWND) -> u32;
    pub fn GetDpiForSystem() -> u32;
    pub fn AdjustWindowRectExForDpi(r: *mut RECT, style: u32, menu: BOOL, ex: u32, dpi: u32) -> BOOL;
    pub fn GetSysColor(i: i32) -> u32;
    pub fn GetSysColorBrush(i: i32) -> HANDLE;
    pub fn SystemParametersInfoW(what: u32, n: u32, p: *mut c_void, f: u32) -> BOOL;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, italic: u32, under: u32, strike: u32, charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> HANDLE;
    pub fn CreateSolidBrush(c: u32) -> HANDLE;
    pub fn DeleteObject(o: HANDLE) -> BOOL;
    pub fn SelectObject(dc: HANDLE, o: HANDLE) -> HANDLE;
    pub fn SetTextColor(dc: HANDLE, c: u32) -> u32;
    pub fn SetBkMode(dc: HANDLE, m: i32) -> i32;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    pub fn InitCommonControlsEx(c: *const INITCOMMONCONTROLSEX) -> BOOL;
}

/// A text as Windows takes it.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A text as Windows gives it, up to its end mark.
pub fn narrow(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(s.len())])
}

/// An open file or device, closed at the end.
pub struct Open(pub HANDLE);

impl Open {
    /// `read`: for its data, which needs administrator rights on a disk. Otherwise only to ask
    /// about it, which does not.
    pub fn device(path: &str, read: bool) -> Option<Open> {
        let access = if read { 0x8000_0000 } else { 0 };
        let h = unsafe { CreateFileW(wide(path).as_ptr(), access, 3, std::ptr::null(), 3, 0, std::ptr::null_mut()) };
        (h != INVALID_HANDLE).then_some(Open(h))
    }

    /// Asks the device; the answer, as long as it is.
    pub fn ask(&self, code: u32, question: &[u8], room: usize) -> Option<Vec<u8>> {
        let mut out = vec![0u8; room];
        let mut done = 0;
        let ok = unsafe {
            DeviceIoControl(
                self.0,
                code,
                question.as_ptr().cast(),
                question.len() as u32,
                out.as_mut_ptr().cast(),
                room as u32,
                &mut done,
                std::ptr::null_mut(),
            )
        };
        out.truncate(done as usize);
        (ok != 0).then_some(out)
    }

    pub fn read_at(&self, at: u64, len: usize) -> Option<Vec<u8>> {
        let mut out = vec![0u8; len];
        let mut done = 0;
        unsafe {
            if SetFilePointerEx(self.0, at as i64, std::ptr::null_mut(), 0) == 0
                || ReadFile(self.0, out.as_mut_ptr().cast(), len as u32, &mut done, std::ptr::null_mut()) == 0
            {
                return None;
            }
        }
        (done as usize == len).then_some(out)
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub const LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;

pub fn registry_number(key: &str, value: &str) -> Option<u32> {
    let (mut data, mut len) = (0u32, 4u32);
    let r = unsafe {
        RegGetValueW(LOCAL_MACHINE, wide(key).as_ptr(), wide(value).as_ptr(), 0x10, std::ptr::null_mut(), (&raw mut data).cast(), &mut len)
    };
    (r == 0).then_some(data)
}

pub fn registry_text(key: &str, value: &str) -> Option<String> {
    let mut data = [0u16; 256];
    let mut len = 512u32;
    let r = unsafe {
        RegGetValueW(LOCAL_MACHINE, wide(key).as_ptr(), wide(value).as_ptr(), 0x2, std::ptr::null_mut(), data.as_mut_ptr().cast(), &mut len)
    };
    (r == 0).then(|| narrow(&data))
}

/// A registry value as it is: its kind and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Value {
    pub kind: u32,
    pub data: Vec<u8>,
}

impl Value {
    pub fn number(n: u32) -> Value {
        Value { kind: 4, data: n.to_le_bytes().into() }
    }

    /// A text value's text; nothing for another kind.
    pub fn text(&self) -> String {
        let w: Vec<u16> = self.data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        if self.kind == 1 { narrow(&w) } else { String::new() }
    }
}

/// An open registry key, closed at the end. The errors are Windows' numbers.
pub struct Key(isize);

const GONE: i32 = 2;

impl Key {
    /// A key that is there already.
    pub fn open(root: isize, path: &str, write: bool) -> Result<Key, i32> {
        let mut k = 0;
        let access = if write { 0x2_0019 | 2 } else { 0x2_0019 };
        let r = unsafe { RegOpenKeyExW(root, wide(path).as_ptr(), 0, access, &mut k) };
        if r == 0 { Ok(Key(k)) } else { Err(r) }
    }

    /// Makes the key if it is not there.
    pub fn create(root: isize, path: &str) -> Result<Key, i32> {
        let mut k = 0;
        let none = std::ptr::null();
        let r = unsafe { RegCreateKeyExW(root, wide(path).as_ptr(), 0, none, 0, 0x2_0019 | 2, none.cast(), &mut k, std::ptr::null_mut()) };
        if r == 0 { Ok(Key(k)) } else { Err(r) }
    }

    pub fn get(&self, name: &str) -> Result<Option<Value>, i32> {
        let name = wide(name);
        let (mut kind, mut data, mut len) = (0, vec![0u8; 1024], 1024);
        loop {
            match unsafe { RegQueryValueExW(self.0, name.as_ptr(), std::ptr::null(), &mut kind, data.as_mut_ptr(), &mut len) } {
                0 => {
                    data.truncate(len as usize);
                    return Ok(Some(Value { kind, data }));
                }
                GONE => return Ok(None),
                // Longer than that.
                234 => data.resize(len as usize, 0),
                e => return Err(e),
            }
        }
    }

    pub fn set(&self, name: &str, v: &Value) -> Result<(), i32> {
        works()?;
        done(unsafe { RegSetValueExW(self.0, wide(name).as_ptr(), 0, v.kind, v.data.as_ptr(), v.data.len() as u32) })
    }

    /// Fine as well if there is no such value.
    pub fn remove(&self, name: &str) -> Result<(), i32> {
        works()?;
        match unsafe { RegDeleteValueW(self.0, wide(name).as_ptr()) } {
            GONE => Ok(()),
            r => done(r),
        }
    }

    /// Onto the drive now, and not some seconds later.
    pub fn flush(&self) -> Result<(), i32> {
        works()?;
        done(unsafe { RegFlushKey(self.0) })
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

/// In the tests, one write can fail.
#[cfg(not(test))]
fn works() -> Result<(), i32> {
    Ok(())
}

#[cfg(test)]
thread_local!(static FAILS: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) });

#[cfg(test)]
fn works() -> Result<(), i32> {
    match FAILS.get() {
        Some(0) => {
            FAILS.set(None);
            Err(5)
        }
        n => {
            FAILS.set(n.map(|n| n - 1));
            Ok(())
        }
    }
}

/// The write after `n` others fails, once. Says whether the one set before has not come to it.
#[cfg(test)]
pub fn failing_write(n: Option<u32>) -> bool {
    FAILS.replace(n).is_some()
}

fn done(r: i32) -> Result<(), i32> {
    if r == 0 { Ok(()) } else { Err(r) }
}

/// A registry in a file of its own, for tests: Windows' own is not touched.
#[cfg(any(test, debug_assertions))]
pub fn private_registry(name: &str) -> isize {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegLoadAppKeyW(file: *const u16, out: *mut isize, access: u32, options: u32, zero: u32) -> i32;
    }
    let folder = std::env::temp_dir().join("scorpions-rebar-test-registry").join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("registry.hiv");
    let mut k = 0;
    let r = unsafe { RegLoadAppKeyW(wide(file.to_str().unwrap()).as_ptr(), &mut k, 0xf_003f, 0, 0) };
    assert_eq!(r, 0, "{}", file.display());
    k
}

/// Removes a key with its values. Windows refuses if there are keys below it.
pub fn remove_key(root: isize, path: &str) {
    unsafe { RegDeleteKeyExW(root, wide(path).as_ptr(), 0, 0) };
}

/// Removes a key if nothing is in it.
pub fn remove_empty_key(root: isize, path: &str) {
    let Ok(k) = Key::open(root, path, false) else { return };
    let (mut keys, mut values) = (1, 1);
    let no: *mut u32 = std::ptr::null_mut();
    let r = unsafe { RegQueryInfoKeyW(k.0, no.cast(), no, no, &mut keys, no, no, &mut values, no, no, no, no.cast()) };
    drop(k);
    if (r, keys, values) == (0, 0, 0) {
        remove_key(root, path);
    }
}

/// `C:\Windows\System32`, from Windows itself and not from a variable anyone can set.
pub fn system_folder() -> String {
    let mut b = [0u16; 300];
    unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300) };
    narrow(&b)
}

/// `C:\Windows`.
pub fn windows_folder() -> String {
    let mut b = [0u16; 300];
    unsafe { GetSystemWindowsDirectoryW(b.as_mut_ptr(), 300) };
    narrow(&b)
}

/// Started as administrator.
pub fn elevated() -> bool {
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), 8, &mut token) == 0 {
            return false;
        }
        let token = Open(token);
        let (mut on, mut need) = (0u32, 0u32);
        GetTokenInformation(token.0, 20, (&raw mut on).cast(), 4, &mut need) != 0 && on != 0
    }
}

/// What a command-line tool of Windows printed.
pub fn console_text(b: &[u8]) -> String {
    if b.is_empty() {
        return String::new();
    }
    unsafe {
        let n = MultiByteToWideChar(1, 0, b.as_ptr(), b.len() as i32, std::ptr::null_mut(), 0);
        let mut w = vec![0u16; n.max(0) as usize];
        MultiByteToWideChar(1, 0, b.as_ptr(), b.len() as i32, w.as_mut_ptr(), n);
        String::from_utf16_lossy(&w)
    }
}
