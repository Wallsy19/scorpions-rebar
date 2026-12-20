//! Measures a game's frame rate from outside: Windows itself reports every frame a program shows
//! ("event tracing", as PresentMon uses it). Nothing is put into the game and none of its memory is read.

use crate::sys::QueryPerformanceFrequency;
use crate::win::{HANDLE, wide};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fps {
    pub average: f64,
    /// The average of the slowest hundredth of the frames.
    pub low: f64,
    pub frames: usize,
    pub seconds: f64,
}

/// From the times at which the frames were shown.
pub fn rate(times: &[i64], per_second: i64) -> Option<Fps> {
    let mut steps: Vec<f64> = times.windows(2).map(|t| (t[1] - t[0]) as f64 / per_second as f64).collect();
    let seconds: f64 = steps.iter().sum();
    if steps.len() < 20 || seconds <= 0.0 {
        return None;
    }
    steps.sort_by(|a, b| b.total_cmp(a));
    let n = (steps.len() / 100).max(1);
    Some(Fps {
        average: steps.len() as f64 / seconds,
        low: n as f64 / steps[..n].iter().sum::<f64>(),
        frames: steps.len() + 1,
        seconds,
    })
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Guid(u32, u16, u16, [u8; 8]);

/// Who reports frames, best first: DirectX 10 to 12, DirectX 9, and Windows' graphics core for
/// everything else (Vulkan, OpenGL). With the number of the events that mean "a frame", and the group
/// of events they are in.
const SOURCES: [(Guid, &[u16], u64); 3] = [
    (Guid(0xca11c036, 0x0102, 0x4a2d, [0xa6, 0xad, 0xf0, 0x3c, 0xfe, 0xd5, 0xd3, 0xc9]), &[42, 55], 2),
    (Guid(0x783aca0a, 0x790e, 0x4d7f, [0x84, 0x51, 0xaa, 0x85, 0x05, 0x11, 0xc6, 0xb9]), &[1], 2),
    (Guid(0x802ec45a, 0x1e99, 0x4b83, [0x99, 0x20, 0x87, 0xc9, 0x82, 0x77, 0xba, 0x9d]), &[184], 1),
];

#[repr(C)]
struct Properties {
    size: u32,
    provider: u32,
    history: u64,
    time: i64,
    guid: Guid,
    clock: u32,
    flags: u32,
    buffer_kb: u32,
    min_buffers: u32,
    max_buffers: u32,
    max_file: u32,
    mode: u32,
    flush: u32,
    enable: u32,
    age: i32,
    counts: [u32; 6],
    thread: HANDLE,
    file_name: u32,
    name: u32,
    room: [u16; 64],
}

#[repr(C)]
struct Filter {
    data: u64,
    size: u32,
    kind: u32,
}

#[repr(C)]
struct Enable {
    version: u32,
    property: u32,
    control: u32,
    source: Guid,
    filter: *const Filter,
    filters: u32,
}

#[repr(C)]
struct Record {
    size: u16,
    kind: u16,
    flags: u16,
    property: u16,
    thread: u32,
    pid: u32,
    time: i64,
    provider: Guid,
    id: u16,
    _rest_of_header: [u8; 38],
    _buffer: [u8; 4],
    _extended: u16,
    data_len: u16,
    _extended_data: *const c_void,
    data: *const u8,
    context: *mut c_void,
}

#[repr(C)]
struct Logfile {
    file: *const u16,
    logger: *const u16,
    _time: i64,
    _read: u32,
    mode: u32,
    _event_and_header: [u64; 46],
    _buffer_callback: *const c_void,
    _sizes: [u32; 4],
    callback: unsafe extern "system" fn(*const Record),
    _kernel: u64,
    context: *mut c_void,
}

const _: () = assert!(size_of::<Record>() == 112 && size_of::<Logfile>() == 448 && size_of::<Enable>() == 48);
const _: () = assert!(std::mem::offset_of!(Properties, room) == 120);

#[link(name = "advapi32")]
unsafe extern "system" {
    fn StartTraceW(h: *mut u64, name: *const u16, p: *mut Properties) -> u32;
    fn ControlTraceW(h: u64, name: *const u16, p: *mut Properties, what: u32) -> u32;
    fn EnableTraceEx2(h: u64, provider: *const Guid, what: u32, level: u8, any: u64, all: u64, wait: u32, p: *const Enable) -> u32;
    fn OpenTraceW(l: *mut Logfile) -> u64;
    fn ProcessTrace(h: *const u64, n: u32, from: *const u64, to: *const u64) -> u32;
    fn CloseTrace(h: u64) -> u32;
}

struct Collector {
    pid: u32,
    /// The times of the frames, for each source and each of the program's pictures.
    frames: HashMap<(usize, u64), Vec<i64>>,
}

unsafe extern "system" fn event(r: *const Record) {
    let r = unsafe { &*r };
    let c = unsafe { &mut *r.context.cast::<Collector>() };
    let Some(source) = SOURCES.iter().position(|s| s.0 == r.provider && s.1.contains(&r.id)) else { return };
    if r.pid != c.pid || r.data.is_null() {
        return;
    }
    let data = unsafe { std::slice::from_raw_parts(r.data, r.data_len as usize) };
    let wide = if r.flags & 0x20 != 0 { 4 } else { 8 };
    let number = |at: usize, len: usize| data.get(at..at + len).map_or(0, |b| b.iter().rev().fold(0u64, |n, b| n << 8 | *b as u64));
    let picture = match source {
        // Only asking whether a frame could be shown is not a frame.
        0 if number(wide, 4) & 1 != 0 => return,
        0 | 1 => number(0, wide),
        // The graphics core: a context first, then the window.
        _ => number(4, wide),
    };
    c.frames.entry((source, picture)).or_default().push(r.time);
}

const NAME: &str = "ScorpionsRebarGames";

fn properties() -> Box<Properties> {
    let mut p: Box<Properties> = unsafe { Box::new(std::mem::zeroed()) };
    p.size = size_of::<Properties>() as u32;
    p.flags = 0x2_0000;
    p.clock = 1;
    p.mode = 0x100;
    p.buffer_kb = 64;
    p.min_buffers = 16;
    p.max_buffers = 64;
    p.flush = 1;
    p.name = std::mem::offset_of!(Properties, room) as u32;
    p
}

/// Ends the measuring, also one that a crash left running.
pub fn stop() {
    unsafe { ControlTraceW(0, wide(NAME).as_ptr(), &mut *properties(), 1) };
}

/// Watches one program for this long, or until `cancel`.
pub fn measure(pid: u32, time: Duration, cancel: &AtomicBool) -> Result<Fps, String> {
    stop();
    let name = wide(NAME);
    let mut session = 0;
    let r = unsafe { StartTraceW(&mut session, name.as_ptr(), &mut *properties()) };
    if r != 0 {
        return Err(format!("Windows did not let it measure (error {r})."));
    }
    for (guid, ids, group) in SOURCES {
        // Only the events that mean a frame, so that measuring costs the game nothing.
        let mut only = vec![1u8, 0];
        only.extend((ids.len() as u16).to_le_bytes());
        only.extend(ids.iter().flat_map(|i| i.to_le_bytes()));
        let filter = Filter { data: only.as_ptr() as u64, size: only.len() as u32, kind: 0x8000_0200 };
        let how = Enable { version: 2, property: 0, control: 0, source: Guid(0, 0, 0, [0; 8]), filter: &filter, filters: 1 };
        unsafe { EnableTraceEx2(session, &guid, 1, 4, group, 0, 0, &how) };
    }

    let collector = Box::into_raw(Box::new(Collector { pid, frames: HashMap::new() })) as usize;
    let reader = std::thread::spawn(move || unsafe {
        let name = wide(NAME);
        let mut log: Logfile = Logfile {
            file: null_mut(),
            logger: name.as_ptr(),
            _time: 0,
            _read: 0,
            mode: 0x1000_1100,
            _event_and_header: [0; 46],
            _buffer_callback: null_mut(),
            _sizes: [0; 4],
            callback: event,
            _kernel: 0,
            context: collector as *mut c_void,
        };
        let h = OpenTraceW(&mut log);
        if h != u64::MAX {
            ProcessTrace(&h, 1, null_mut(), null_mut());
            CloseTrace(h);
        }
    });
    let begin = Instant::now();
    while begin.elapsed() < time && !cancel.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(50));
    }
    stop();
    let _ = reader.join();
    let c = unsafe { Box::from_raw(collector as *mut Collector) };
    if cancel.load(Ordering::Relaxed) {
        return Err("Stopped.".into());
    }
    let mut per_second = 0;
    unsafe { QueryPerformanceFrequency(&mut per_second) };
    // The best source that saw enough; of its pictures the one with the most frames.
    (0..SOURCES.len())
        .find_map(|s| {
            let most = c.frames.iter().filter(|f| f.0.0 == s).max_by_key(|f| f.1.len())?;
            rate(most.1, per_second)
        })
        .ok_or_else(|| "It saw too few frames. Is the game's picture moving?".into())
}
