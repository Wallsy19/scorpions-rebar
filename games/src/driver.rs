//! NVIDIA's own settings, through the interface NVIDIA publishes (NVAPI, `nvapi64.dll`): the one its
//! control panel and NVIDIA Profile Inspector use. The numbers and layouts are from NVIDIA's header
//! (github.com/NVIDIA/nvapi, MIT).

use crate::switch::{Driver, SIZE, Value};
use crate::sys::{GetProcAddress, LoadLibraryExW};
use crate::win::{HANDLE, narrow, wide};
use std::ffi::c_void;
use std::ptr::null_mut;

type Query = unsafe extern "C" fn(u32) -> *const c_void;

// Places in NVIDIA's structures, in steps of four bytes. A text takes 1024 of them.
const TEXT: usize = 1024;
/// version, name, id, type, place, current is NVIDIA's, NVIDIA has one, NVIDIA's value, the value.
const SETTING: usize = 3080;
const S_ID: usize = 1 + TEXT;
/// 0: four bytes; 4: eight of them.
const S_TYPE: usize = S_ID + 1;
const LONG: u32 = 4;
const S_PLACE: usize = S_ID + 2;
const S_NVIDIA: usize = S_ID + 3;
const S_HAS_PRESET: usize = S_ID + 4;
const S_PRESET: usize = S_ID + 5;
const S_NOW: usize = S_PRESET + 1025;
/// version, name, for which cards, NVIDIA's, programs, settings.
const PROFILE: usize = 1029;
const P_SETTINGS: usize = 1028;
/// version, NVIDIA's, program, name, launcher, file beside it, flags, command line.
const PROGRAM: usize = 3 + 5 * TEXT;

const _: () = assert!(S_NOW + 1025 == SETTING);

fn block(words: usize, version: u32) -> Vec<u32> {
    let mut b = vec![0; words];
    b[0] = (words * 4) as u32 | version << 16;
    b
}

fn put(b: &mut [u32], at: usize, text: &str) {
    let mut w: Vec<u16> = text.encode_utf16().take(2047).collect();
    w.resize(w.len() + 2 - w.len() % 2, 0);
    for (i, p) in w.chunks(2).enumerate() {
        b[at + i] = p[0] as u32 | (p[1] as u32) << 16;
    }
}

fn get(b: &[u32], at: usize) -> String {
    let w: Vec<u16> = b[at..at + TEXT].iter().flat_map(|w| [*w as u16, (*w >> 16) as u16]).collect();
    narrow(&w)
}

pub struct Nvidia {
    query: Query,
    session: HANDLE,
}

/// Calls one of NVIDIA's functions by its number.
macro_rules! call {
    ($s:expr, $id:expr $(, $a:expr => $t:ty)*) => {{
        let f = unsafe { ($s.query)($id) };
        if f.is_null() {
            Err("NVIDIA's driver does not know this function.".to_string())
        } else {
            let f: unsafe extern "C" fn($($t),*) -> i32 = unsafe { std::mem::transmute(f) };
            match unsafe { f($($a),*) } {
                0 => Ok(()),
                e => Err($s.meaning(e)),
            }
        }
    }};
}

impl Nvidia {
    /// Reads all settings afresh: another program may have changed some.
    pub fn open() -> Result<Nvidia, String> {
        let none = || "NVIDIA's driver was not found.".to_string();
        let query = unsafe {
            let dll = LoadLibraryExW(wide("nvapi64.dll").as_ptr(), null_mut(), 0x800);
            if dll.is_null() {
                return Err(none());
            }
            let f = GetProcAddress(dll, c"nvapi_QueryInterface".as_ptr().cast());
            if f.is_null() {
                return Err(none());
            }
            std::mem::transmute::<*const c_void, Query>(f)
        };
        let mut n = Nvidia { query, session: null_mut() };
        call!(n, 0x0150_e828)?;
        let mut s: HANDLE = null_mut();
        call!(n, 0x0694_d52e, &mut s => *mut HANDLE)?;
        n.session = s;
        call!(n, 0x375d_bd6b, s => HANDLE)?;
        Ok(n)
    }

    fn meaning(&self, e: i32) -> String {
        let mut text = [0u8; 64];
        let f = unsafe { (self.query)(0x6c2d_048c) };
        if !f.is_null() {
            let f: unsafe extern "C" fn(i32, *mut u8) -> i32 = unsafe { std::mem::transmute(f) };
            unsafe { f(e, text.as_mut_ptr()) };
        }
        let end = text.iter().position(|&c| c == 0).unwrap_or(64);
        match e {
            -137 => "Windows only lets an administrator change NVIDIA's settings.".into(),
            _ => format!("NVIDIA's driver says: {} ({e})", String::from_utf8_lossy(&text[..end])),
        }
    }

    fn profile(&self, name: &str) -> Option<HANDLE> {
        let mut text = vec![0; TEXT];
        put(&mut text, 0, name);
        let mut p: HANDLE = null_mut();
        call!(self, 0x7e4a_9a0b, self.session => HANDLE, text.as_mut_ptr() => *mut u32, &mut p => *mut HANDLE).ok()?;
        Some(p)
    }

    fn must(&self, name: &str) -> Result<HANDLE, String> {
        self.profile(name).ok_or_else(|| format!("NVIDIA's profile \"{name}\" is gone."))
    }

    fn about(&self, p: HANDLE) -> Option<Vec<u32>> {
        let mut b = block(PROFILE, 1);
        call!(self, 0x61cd_6fd6, self.session => HANDLE, p => HANDLE, b.as_mut_ptr() => *mut u32).ok()?;
        Some(b)
    }

    /// Writes all settings to a file, as Profile Inspector's export does.
    pub fn export(&self, path: &str) -> Result<(), String> {
        let mut text = vec![0; TEXT];
        put(&mut text, 0, path);
        call!(self, 0x2be2_5df8, self.session => HANDLE, text.as_mut_ptr() => *mut u32)
    }

    /// Every setting that is set anywhere: for the test that nothing else changes.
    pub fn everything(&self) -> Vec<(String, u32, Vec<u32>)> {
        let mut all = Vec::new();
        for i in 0.. {
            let mut p: HANDLE = null_mut();
            if call!(self, 0xbc37_1ee0, self.session => HANDLE, i => u32, &mut p => *mut HANDLE).is_err() {
                break;
            }
            let Some(about) = self.about(p) else { continue };
            let name = get(&about, 1);
            let mut room: Vec<u32> = (0..64).flat_map(|_| block(SETTING, 1)).collect();
            let mut at = 0;
            while at < about[P_SETTINGS] {
                let mut n = 64u32;
                for s in room.chunks_mut(SETTING) {
                    s[0] = (SETTING * 4) as u32 | 1 << 16;
                }
                let r = call!(self, 0xae30_39da, self.session => HANDLE, p => HANDLE, at => u32, &mut n => *mut u32, room.as_mut_ptr() => *mut u32);
                if r.is_err() || n == 0 {
                    break;
                }
                for s in room.chunks(SETTING).take(n as usize).filter(|s| s[S_PLACE] == 0) {
                    all.push((name.clone(), s[S_ID], [&s[S_NVIDIA..S_NVIDIA + 1], &s[S_NOW..S_NOW + 4]].concat()));
                }
                at += n;
            }
            all.push((name, 0, vec![about[1027]]));
        }
        all
    }
}

impl Driver for Nvidia {
    fn version(&self) -> u32 {
        let (mut v, mut branch) = (0u32, [0u8; 64]);
        let _ = call!(self, 0x2926_aaad, &mut v => *mut u32, branch.as_mut_ptr() => *mut u8);
        v
    }

    fn find(&self, path: &str) -> Option<String> {
        let mut text = vec![0; TEXT];
        put(&mut text, 0, &path.replace('\\', "/").to_lowercase());
        let mut b = block(PROGRAM, 4);
        let mut p: HANDLE = null_mut();
        call!(self, 0xeee5_66b2, self.session => HANDLE, text.as_mut_ptr() => *mut u32, &mut p => *mut HANDLE, b.as_mut_ptr() => *mut u32).ok()?;
        Some(get(&self.about(p)?, 1))
    }

    fn everyone(&self) -> Option<String> {
        let mut p: HANDLE = null_mut();
        call!(self, 0x617b_ff9f, self.session => HANDLE, &mut p => *mut HANDLE).ok()?;
        Some(get(&self.about(p)?, 1))
    }

    fn read(&self, profile: &str, id: u32) -> Option<Value> {
        let p = self.profile(profile)?;
        let mut b = block(SETTING, 1);
        call!(self, 0x73bf_8338, self.session => HANDLE, p => HANDLE, id => u32, b.as_mut_ptr() => *mut u32).ok()?;
        let value = |at: usize| b[at] as u64 | if b[S_TYPE] == LONG { (b[at + 1] as u64) << 32 } else { 0 };
        Some(Value {
            now: value(S_NOW),
            own: b[S_PLACE] == 0,
            nvidia: b[S_NVIDIA] != 0,
            preset: (b[S_HAS_PRESET] != 0).then(|| value(S_PRESET)),
        })
    }

    fn settings(&self, profile: &str) -> Option<usize> {
        Some(self.about(self.profile(profile)?)?[P_SETTINGS] as usize)
    }

    fn write(&mut self, profile: &str, id: u32, value: u64) -> Result<(), String> {
        let p = self.must(profile)?;
        let mut b = block(SETTING, 1);
        b[S_ID] = id;
        b[S_NOW] = value as u32;
        if id == SIZE {
            b[S_TYPE] = LONG;
            b[S_NOW + 1] = (value >> 32) as u32;
        }
        call!(self, 0x577d_d202, self.session => HANDLE, p => HANDLE, b.as_mut_ptr() => *mut u32)
    }

    fn clear(&mut self, profile: &str, id: u32) -> Result<(), String> {
        let p = self.must(profile)?;
        call!(self, 0xe4a2_6362, self.session => HANDLE, p => HANDLE, id => u32)
    }

    fn restore(&mut self, profile: &str, id: u32) -> Result<(), String> {
        let p = self.must(profile)?;
        call!(self, 0x53f0_381e, self.session => HANDLE, p => HANDLE, id => u32)
    }

    fn create(&mut self, profile: &str, path: &str, game: &str) -> Result<(), String> {
        let mut b = block(PROFILE, 1);
        put(&mut b, 1, profile);
        b[1 + TEXT] = 1;
        let mut p: HANDLE = null_mut();
        call!(self, 0xcc17_6068, self.session => HANDLE, b.as_mut_ptr() => *mut u32, &mut p => *mut HANDLE)?;
        let mut a = block(PROGRAM, 4);
        put(&mut a, 2, &crate::switch::file(path).to_lowercase());
        put(&mut a, 2 + TEXT, game);
        call!(self, 0x4347_a9de, self.session => HANDLE, p => HANDLE, a.as_mut_ptr() => *mut u32)
    }

    fn delete(&mut self, profile: &str) -> Result<(), String> {
        let p = self.must(profile)?;
        call!(self, 0x1709_3206, self.session => HANDLE, p => HANDLE)
    }

    fn save(&mut self) -> Result<(), String> {
        call!(self, 0xfcbc_7e14, self.session => HANDLE)
    }
}

impl Drop for Nvidia {
    fn drop(&mut self) {
        if !self.session.is_null() {
            let _ = call!(self, 0xdad9_cff8, self.session => HANDLE);
        }
    }
}
