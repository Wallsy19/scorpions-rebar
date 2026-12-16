//! A simulated PC: processor, bridges, cards of every Turing kind, disks, keyboard and screen. The
//! whole program runs on it, from its first line to the start of Windows, and every register access
//! is checked against what real hardware needs. What it cannot show is how a real card or a real
//! firmware answers.

use crate::uefi::*;
use model::*;
use std::collections::{HashMap, VecDeque};

pub mod model {
    use super::*;
    use crate::launch::MARK;
    use crate::pc::{FOUR_GB, Range};
    use core::ffi::c_void;
    use std::cell::RefCell;
    use std::sync::mpsc::Sender;

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Fun {
        pub at: (usize, usize, usize),
        pub cfg: HashMap<u32, u32>,
        /// Register offset, size.
        pub bars: Vec<(u32, u64)>,
    }

    impl Fun {
        pub fn bar(&self, off: u32) -> u64 {
            let lo = self.cfg[&off];
            (if lo & 4 == 4 { u64::from(self.cfg[&(off + 4)]) << 32 } else { 0 }) | u64::from(lo & 0xffff_fff0)
        }
        pub fn window(&self) -> Range {
            let (p, b, l) = (self.cfg[&0x24], self.cfg[&0x28], self.cfg[&0x2c]);
            Range { base: u64::from(b) << 32 | u64::from(p & 0xfff0) << 16, limit: u64::from(l) << 32 | u64::from(p >> 16 & 0xfff0) << 16 | 0xf_ffff }
        }
        pub fn on(&self) -> bool {
            self.cfg[&4] & 2 != 0
        }
    }

    #[derive(Clone, Default)]
    pub struct Part {
        pub files: HashMap<String, Vec<u8>>,
        pub label: &'static str,
        pub mb: u64,
        pub read_only: bool,
    }

    #[derive(Clone, Copy, PartialEq, Debug, Default)]
    pub enum Cpu {
        #[default]
        Amd,
        Intel,
    }

    #[derive(Clone, Default)]
    pub struct M {
        pub cpu: Cpu,
        pub bits: u32,
        pub f: Vec<Fun>,
        pub gpu: usize,
        pub slot: usize,
        pub usb: Option<usize>,
        pub card_mb: u64,
        pub fabric: HashMap<u32, u32>,
        pub roots: Vec<Range>,
        pub memory_end: u64,
        pub kept: Vec<Range>,
        /// Where the firmware's page tables end; a hole in them.
        pub pages_end: u64,
        pub hole: Option<Range>,
        pub cached: bool,
        pub screen_at: Option<u64>,
        pub parts: Vec<Part>,
        /// The partition the program was started from.
        pub own: usize,
        /// Tenths of a second to wait, then the key.
        pub keys: VecDeque<(u32, char)>,
        // Ways to fail.
        pub no_size: bool,
        pub dead: bool,
        pub stuck: bool,
        pub holds_on: bool,
        pub windows_refuses: bool,
        pub register_lies: bool,
        // What happened.
        pub tpl: usize,
        pub memory: HashMap<u64, u32>,
        pub usb_let_go: usize,
        pub text: String,
        pub bad: Vec<String>,
        pub opened: Vec<Range>,
        pub writes: usize,
        pub idle: usize,
        pub started: Option<usize>,
        pub big_when_started: bool,
        pub reset: bool,
        pub waiting: bool,
        pub loaded: Option<usize>,
    }

    thread_local! {
        pub static S: RefCell<Option<M>> = const { RefCell::new(None) };
        pub static DONE: RefCell<Option<Sender<M>>> = const { RefCell::new(None) };
        pub static MODE: std::cell::Cell<*mut GopMode> = const { std::cell::Cell::new(core::ptr::null_mut()) };
        pub static IO: RefCell<Vec<*mut PciIo>> = const { RefCell::new(Vec::new()) };
    }

    pub fn with<R>(f: impl FnOnce(&mut M) -> R) -> R {
        S.with(|s| f(s.borrow_mut().as_mut().expect("a simulated PC")))
    }

    /// The PC is off or Windows has it: the program never goes on.
    pub fn end() -> ! {
        let m = S.with(|s| s.borrow_mut().take().expect("a simulated PC"));
        DONE.with(|d| d.borrow().as_ref().expect("a listener").send(m).expect("a listener"));
        loop {
            std::thread::park();
        }
    }

    impl M {
        pub fn bar1_size(&self) -> u64 {
            (1u64 << 20) << (self.f[self.gpu].cfg[&0xbc0] >> 8 & 0x3f)
        }
        /// The function and the offset in one of its BARs an address reaches, through the slot.
        fn reach(&self, at: u64) -> Option<(usize, u32, u64)> {
            let slot = self.f[self.slot].window();
            if !(slot.base <= at && at <= slot.limit) || (self.dead && at >= FOUR_GB) {
                return None;
            }
            for i in [Some(self.gpu), self.usb].into_iter().flatten() {
                let f = &self.f[i];
                for &(off, size) in &f.bars {
                    let size = if i == self.gpu && off == 0x14 { self.bar1_size() } else { size };
                    let base = f.bar(off);
                    if f.on() && base <= at && at < base + size {
                        return Some((i, off, at - base));
                    }
                }
            }
            None
        }
        fn sizes(&self) -> u32 {
            let v = self.f[self.gpu].cfg[&0x610];
            let top = if v >> 11 & 1 == 1 && !self.no_size { (v >> 7 & 0xf) + 6 } else { 8 };
            (6..=top).fold(0, |s, k| s | 1 << (k + 4))
        }
    }

    // The processor.
    pub fn amd_processor() -> bool {
        with(|m| m.cpu == Cpu::Amd)
    }
    pub fn intel_processor() -> bool {
        with(|m| m.cpu == Cpu::Intel)
    }
    pub fn physical_bits() -> u32 {
        with(|m| m.bits)
    }
    pub unsafe fn msr(n: u32) -> u64 {
        with(|m| match n {
            0xc001_001d if m.cpu == Cpu::Amd => m.memory_end,
            0x2ff => if m.cached { 0xc06 } else { 0xc00 },
            0xfe => 0x508,
            0x200..=0x20f => 0,
            _ => panic!("this processor has no register {n:#x}"),
        })
    }
    pub unsafe fn amd_config(dev: u32, func: u32, off: u32) -> Option<u32> {
        with(|m| {
            assert_eq!((m.cpu, dev, func), (Cpu::Amd, 0x18, 0));
            Some(m.fabric.get(&off).copied().unwrap_or(0))
        })
    }
    pub fn page_entry_maps(at: u64) -> bool {
        with(|m| at < m.pages_end && m.hole.is_none_or(|h| at < h.base || at > h.limit))
    }
    pub unsafe fn peek(at: u64) -> u32 {
        with(|m| {
            if m.tpl != 16 {
                m.bad.push(format!("read {at:#x} with the firmware's timer work going on"));
            }
            match m.reach(at) {
                Some((i, 0x14, o)) if i == m.gpu => if o < 256 << 20 { m.memory.get(&o).copied().unwrap_or(0) } else { 0xbad0_acf0 },
                Some((i, off, o)) => (i as u32) << 24 | off << 16 | o as u32,
                None => {
                    if !m.dead {
                        m.bad.push(format!("read {at:#x}, where nothing answers"));
                    }
                    0xffff_ffff
                }
            }
        })
    }
    pub unsafe fn poke(at: u64, v: u32) {
        with(|m| match m.reach(at) {
            Some((i, 0x14, o)) if i == m.gpu => {
                m.memory.insert(o, v);
            }
            _ => m.bad.push(format!("write {at:#x}, where the card's memory is not")),
        })
    }

    // The PCI functions: `rom_size` holds a function's number.
    fn who(io: *mut PciIo) -> usize {
        unsafe { (*io).rom_size as usize }
    }
    pub unsafe extern "efiapi" fn pci_read(io: *mut PciIo, w: u32, off: u32, n: usize, p: *mut c_void) -> Status {
        assert_eq!((w, n, off % 4), (2, 1, 0));
        let v = with(|m| {
            let i = who(io);
            let f = &m.f[i];
            // AMD's fabric function is not PCI Express: the firmware refuses these.
            if f.at == (0, 0x18, 0) && off >= 0x100 {
                return None;
            }
            let raw = f.cfg.get(&off).copied().unwrap_or(0);
            Some(if i == m.gpu {
                match off {
                    0xbbc => m.sizes(),
                    0x14 | 0x18 => {
                        let both = (u64::from(f.cfg[&0x18]) << 32 | u64::from(f.cfg[&0x14])) & !(m.bar1_size() - 1);
                        if off == 0x14 { both as u32 | 0xc } else { (both >> 32) as u32 }
                    }
                    _ => raw,
                }
            } else {
                raw
            })
        });
        match v {
            Some(v) => unsafe { *p.cast::<u32>() = v },
            None => return 2,
        }
        0
    }
    pub unsafe extern "efiapi" fn pci_write(io: *mut PciIo, w: u32, off: u32, n: usize, p: *mut c_void) -> Status {
        assert_eq!(n, 1);
        let v = if w == 1 { u32::from(unsafe { *p.cast::<u16>() }) } else { unsafe { *p.cast::<u32>() } };
        with(|m| {
            m.writes += 1;
            let i = who(io);
            if m.tpl != 16 && !(i == m.slot && off == 0x3c) {
                m.bad.push(format!("function {i} register {off:#x} written with the timer work going on"));
            }
            let on = m.f[m.gpu].on() || m.usb.is_some_and(|u| m.f[u].on());
            if off == 4 {
                assert_eq!(w, 1, "the status beside the command must not be written");
                let old = m.f[i].cfg[&4] & 0xffff_0000;
                m.f[i].cfg.insert(4, old | v);
                return;
            }
            if on && !(i == m.slot && off == 0x3c) {
                m.bad.push(format!("function {i} register {off:#x} written while the card answers"));
            }
            if i == m.slot {
                match off {
                    0x24 => {
                        m.f[i].cfg.insert(off, v & 0xfff0_fff0 | 0x1_0001);
                    }
                    0x28 | 0x2c | 0x3c => {
                        if off == 0x3c && v & 1 << 22 != 0 {
                            m.bad.push("the slot was reset".into());
                        }
                        m.f[i].cfg.insert(off, v);
                    }
                    _ => m.bad.push(format!("the slot's register {off:#x} written")),
                }
                let r = m.f[i].window();
                if r.base <= r.limit {
                    m.opened.push(r);
                }
            } else if i == m.gpu || Some(i) == m.usb {
                let bar = m.f[i].bars.iter().any(|&(o, _)| o == off || o + 4 == off);
                match off {
                    0x610 if i == m.gpu => {
                        if v & !0xf80 != 0x1001 {
                            m.bad.push(format!("0x610 = {v:#x}: more than its size bits"));
                        }
                        if !(m.stuck && v >> 11 & 1 == 0) {
                            m.f[i].cfg.insert(off, v);
                        }
                    }
                    0xbc0 if i == m.gpu => {
                        let size = v >> 8 & 0x3f;
                        if m.sizes() >> (size + 4) & 1 == 0 {
                            m.bad.push(format!("size {size} asked for, which the card does not list"));
                        }
                        let old = m.f[i].cfg[&off] & !0x3f00;
                        m.f[i].cfg.insert(off, old | v & 0x3f00);
                    }
                    _ if bar => {
                        if Some(i) == m.usb && m.usb_let_go == 0 {
                            m.bad.push("the USB controller moved under its driver".into());
                        }
                        let low = m.f[i].bars.iter().any(|&(o, _)| o == off);
                        m.f[i].cfg.insert(off, if low { v & 0xffff_fff0 | 0xc } else { v });
                    }
                    _ => m.bad.push(format!("the card's register {off:#x} written")),
                }
            } else {
                m.bad.push(format!("another device ({:?}) written", m.f[i].at));
            }
        });
        0
    }
    pub unsafe extern "efiapi" fn mem_read(io: *mut PciIo, _w: u32, bar: u8, off: u64, _n: usize, p: *mut c_void) -> Status {
        let v = with(|m| {
            assert_eq!((who(io), bar, off), (m.gpu, 0, 0x10_0ce0), "only the memory size is read there");
            if m.register_lies {
                return 0xbadf_5040;
            }
            let shift = (0..16).find(|&s| m.card_mb % (1 << s) == 0 && m.card_mb >> s < 64).expect("a size the register can say");
            (m.card_mb >> shift) as u32 * 16 | shift
        });
        unsafe { *p.cast::<u32>() = v };
        0
    }
    pub unsafe extern "efiapi" fn mem_write(_io: *mut PciIo, _w: u32, _b: u8, _o: u64, _n: usize, _p: *mut c_void) -> Status {
        panic!("the card's BAR0 is never written");
    }
    pub unsafe extern "efiapi" fn location(io: *mut PciIo, s: *mut usize, b: *mut usize, d: *mut usize, f: *mut usize) -> Status {
        let at = with(|m| m.f[who(io)].at);
        unsafe { (*s, *b, *d, *f) = (0, at.0, at.1, at.2) };
        0
    }
    fn descriptors(list: &[(u8, u64, u64)]) -> *mut c_void {
        let mut d = Vec::new();
        for &(flags, min, len) in list {
            let mut one = [0u8; 46];
            (one[0], one[1], one[5], one[6]) = (0x8a, 0x2b, flags, 64);
            one[14..22].copy_from_slice(&min.to_le_bytes());
            one[38..46].copy_from_slice(&len.to_le_bytes());
            d.extend(one);
        }
        d.push(0x79);
        Box::leak(d.into_boxed_slice()).as_mut_ptr().cast()
    }
    pub unsafe extern "efiapi" fn bar_attributes(io: *mut PciIo, bar: u8, _s: *mut u64, res: *mut *mut c_void) -> Status {
        let found = with(|m| {
            let i = who(io);
            let f = &m.f[i];
            let (off, size) = *f.bars.get(usize::from(bar))?;
            Some((f.bar(off), size))
        });
        let Some((base, size)) = found else { return 2 };
        unsafe { *res = descriptors(&[(6, base, size)]) };
        0
    }
    pub unsafe extern "efiapi" fn root_windows(_rb: *mut RootBridgeIo, res: *mut *mut c_void) -> Status {
        let mut list = vec![(0, 0xfb00_0000, 23 << 20)];
        list.extend(with(|m| m.roots.iter().map(|r| (6, r.base, r.limit - r.base + 1)).collect::<Vec<_>>()));
        unsafe { *res = descriptors(&list) };
        0
    }

    // Boot services.
    pub unsafe extern "efiapi" fn raise(n: usize) -> usize {
        with(|m| std::mem::replace(&mut m.tpl, n))
    }
    pub unsafe extern "efiapi" fn restore(n: usize) {
        with(|m| m.tpl = n)
    }
    fn calm(what: &str) {
        with(|m| {
            if m.tpl != 4 {
                m.bad.push(format!("{what} with the timer work held"));
            }
        })
    }
    pub unsafe extern "efiapi" fn memory_map(size: *mut usize, map: *mut c_void, _k: *mut usize, step: *mut usize, _v: *mut u32) -> Status {
        let list = with(|m| {
            let mut l = vec![(7u32, 0u64, 0xa0u64), (7, FOUR_GB, (m.memory_end - FOUR_GB) >> 12)];
            l.extend(m.kept.iter().map(|r| (0, r.base, (r.limit - r.base + 1) >> 12)));
            l
        });
        unsafe {
            *step = 48;
            let need = list.len() * 48;
            if *size < need || map.is_null() {
                *size = need;
                return (1 << 63) | 5;
            }
            *size = need;
            for (i, (kind, base, pages)) in list.into_iter().enumerate() {
                let d = map.cast::<u8>().add(i * 48);
                d.cast::<u32>().write_unaligned(kind);
                d.add(8).cast::<u64>().write_unaligned(base);
                d.add(24).cast::<u64>().write_unaligned(pages);
            }
        }
        0
    }
    pub unsafe extern "efiapi" fn allocate(_k: u32, n: usize, p: *mut *mut c_void) -> Status {
        unsafe { *p = Box::leak(vec![0u64; n.div_ceil(8)].into_boxed_slice()).as_mut_ptr().cast() };
        0
    }
    pub unsafe extern "efiapi" fn free(_p: *mut c_void) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn wait(_n: usize, _e: *const *mut c_void, _i: *mut usize) -> Status {
        panic!("not used")
    }
    pub unsafe extern "efiapi" fn stall(_n: usize) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn watchdog(_a: usize, _b: u64, _c: usize, _d: *const u16) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn let_go(h: Handle, _a: Handle, _b: Handle) -> Status {
        calm("a driver asked to let go");
        with(|m| {
            if Some(h as usize) != m.usb.map(|u| FUN + u) {
                m.bad.push("the wrong driver was asked to let go".into());
            }
            if m.holds_on {
                return (1 << 63) | 7;
            }
            m.usb_let_go += 1;
            // What the firmware of the first real PC does: the slot's VGA setting goes with it.
            let v = m.f[m.slot].cfg[&0x3c] & !(1 << 19);
            let slot = m.slot;
            m.f[slot].cfg.insert(0x3c, v);
            0
        })
    }

    pub const FUN: usize = 0x1000;
    pub const ROOT: usize = 0x2000;
    pub const PART: usize = 0x3000;
    pub const GOP: usize = 0x4000;
    pub const IMAGE: usize = 0x5000;
    pub const WINDOWS: usize = 0x6000;

    pub unsafe extern "efiapi" fn locate(_t: u32, g: *const Guid, _k: *mut c_void, n: *mut usize, h: *mut *mut Handle) -> Status {
        let g = unsafe { *g };
        let list: Vec<usize> = with(|m| {
            if g == PCI_IO {
                (0..m.f.len()).map(|i| FUN + i).collect()
            } else if g == ROOT_BRIDGE_IO {
                vec![ROOT]
            } else if g == SIMPLE_FS {
                (0..m.parts.len()).map(|i| PART + i).collect()
            } else if g == GRAPHICS_OUTPUT {
                m.screen_at.iter().map(|_| GOP).collect()
            } else {
                panic!("an unknown protocol")
            }
        });
        if list.is_empty() {
            return NOT_FOUND;
        }
        let list: Vec<Handle> = list.into_iter().map(|h| h as Handle).collect();
        unsafe {
            *n = list.len();
            *h = Box::leak(list.into_boxed_slice()).as_mut_ptr();
        }
        0
    }
    pub unsafe extern "efiapi" fn protocol(h: Handle, g: *const Guid, p: *mut *mut c_void) -> Status {
        let (g, h) = (unsafe { *g }, h as usize);
        let made: *mut c_void = if g == PCI_IO {
            IO.with(|l| l.borrow()[h - FUN]).cast()
        } else if g == ROOT_BRIDGE_IO {
            let b = Box::leak(Box::new([0u64; 32])).as_mut_ptr().cast::<RootBridgeIo>();
            unsafe { (&raw mut (*b).configuration).write(root_windows) };
            b.cast()
        } else if g == GRAPHICS_OUTPUT {
            Box::leak(Box::new(Gop { query_mode: 0, set_mode: 0, blt: 0, mode: MODE.get() })) as *mut Gop as *mut c_void
        } else if g == LOADED_IMAGE {
            assert_eq!(h, IMAGE);
            let own = with(|m| PART + m.own);
            Box::leak(Box::new(LoadedImage { revision: 0, parent_handle: core::ptr::null_mut(), system_table: core::ptr::null_mut(), device_handle: own as Handle })) as *mut LoadedImage as *mut c_void
        } else if g == SIMPLE_FS && h >= PART && h < PART + 0x100 {
            Box::leak(Box::new(Fs { p: SimpleFs { revision: h as u64, open_volume } })) as *mut Fs as *mut c_void
        } else if g == DEVICE_PATH && h >= PART && h < PART + 0x100 {
            // A vendor node that holds the partition's number, then the end.
            Box::leak(Box::new([1u8, 4, 6, 0, (h - PART) as u8, 0, 0x7f, 0xff, 4, 0])).as_mut_ptr().cast()
        } else {
            return (1 << 63) | 3;
        };
        unsafe { *p = made };
        0
    }

    // Files.
    #[repr(C)]
    struct Fs {
        p: SimpleFs,
    }
    #[repr(C)]
    struct Open {
        f: File,
        part: usize,
        name: Option<String>,
    }
    fn file(part: usize, name: Option<String>) -> *mut File {
        let f = File { revision: 0, open, close, delete, read: 0, write, get_position: 0, set_position: 0, get_info, set_info: 0, flush };
        (Box::leak(Box::new(Open { f, part, name })) as *mut Open).cast()
    }
    unsafe extern "efiapi" fn open_volume(fs: *mut SimpleFs, f: *mut *mut File) -> Status {
        calm("a partition opened");
        unsafe { *f = file((*fs).revision as usize - PART, None) };
        0
    }
    unsafe extern "efiapi" fn open(d: *mut File, f: *mut *mut File, name: *const u16, mode: u64, _a: u64) -> Status {
        let mut s = Vec::new();
        let mut p = name;
        unsafe {
            while *p != 0 {
                s.push(*p);
                p = p.add(1);
            }
            let (name, part) = (String::from_utf16(&s).unwrap(), (*d.cast::<Open>()).part);
            let there = with(|m| {
                let part = &mut m.parts[part];
                if mode & 2 != 0 && part.read_only {
                    return false;
                }
                if mode >> 63 == 1 {
                    part.files.entry(name.clone()).or_default();
                }
                part.files.contains_key(&name)
            });
            if !there {
                return NOT_FOUND;
            }
            *f = file(part, Some(name));
        }
        0
    }
    unsafe extern "efiapi" fn close(_f: *mut File) -> Status {
        0
    }
    unsafe extern "efiapi" fn flush(_f: *mut File) -> Status {
        0
    }
    unsafe extern "efiapi" fn delete(f: *mut File) -> Status {
        let o = unsafe { &*f.cast::<Open>() };
        with(|m| m.parts[o.part].files.remove(o.name.as_ref().unwrap()));
        0
    }
    unsafe extern "efiapi" fn write(f: *mut File, n: *mut usize, p: *const c_void) -> Status {
        let o = unsafe { &*f.cast::<Open>() };
        let bytes = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), *n) }.to_vec();
        with(|m| m.parts[o.part].files.insert(o.name.clone().unwrap(), bytes));
        0
    }
    unsafe extern "efiapi" fn get_info(f: *mut File, _g: *const Guid, size: *mut usize, p: *mut c_void) -> Status {
        let (label, mb) = with(|m| {
            let part = &m.parts[unsafe { (*f.cast::<Open>()).part }];
            (part.label, part.mb)
        });
        unsafe {
            assert!(*size >= 36 + 2 * (label.len() + 1));
            p.cast::<u8>().add(16).cast::<u64>().write_unaligned(mb << 20);
            for (i, c) in label.encode_utf16().chain([0]).enumerate() {
                p.cast::<u8>().add(36 + 2 * i).cast::<u16>().write_unaligned(c);
            }
        }
        0
    }

    // Programs.
    pub unsafe extern "efiapi" fn load_image(_b: u8, parent: Handle, path: *const c_void, _s: *const c_void, _n: usize, h: *mut Handle) -> Status {
        assert_eq!(parent as usize, IMAGE);
        let p = path.cast::<u8>();
        unsafe {
            let part = usize::from(*p.add(4));
            assert_eq!((*p.add(6), *p.add(7)), (4, 4), "a file node after the partition's");
            let len = usize::from(*p.add(8)) | usize::from(*p.add(9)) << 8;
            let name: Vec<u16> = (0..(len - 4) / 2).map(|i| p.add(10 + 2 * i).cast::<u16>().read_unaligned()).collect();
            let name = String::from_utf16(&name[..name.len() - 1]).unwrap();
            assert_eq!((*p.add(6 + len), *p.add(7 + len)), (0x7f, 0xff), "the path's end");
            if !with(|m| m.parts[part].files.contains_key(&name)) {
                return NOT_FOUND;
            }
            with(|m| m.loaded = Some(part));
            *h = WINDOWS as Handle;
        }
        0
    }
    pub unsafe extern "efiapi" fn unload_image(_h: Handle) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn start_image(h: Handle, _n: *mut usize, _d: *mut *mut u16) -> Status {
        assert_eq!(h as usize, WINDOWS);
        calm("Windows started");
        let frame = MODE.get();
        with(|m| {
            m.started = m.loaded;
            let f = &m.f[m.gpu];
            m.big_when_started = m.bar1_size() > 256 << 20;
            let (b, s) = (f.bar(0x14), m.bar1_size());
            let slot = m.f[m.slot].window();
            let mut bad = Vec::new();
            // Every window of the card inside the slot's, none over another, all answering.
            let mut spans: Vec<Range> = vec![Range { base: b, limit: b + s - 1 }];
            for i in [Some(m.gpu), m.usb].into_iter().flatten() {
                for &(off, size) in m.f[i].bars.iter().filter(|&&(off, _)| !(i == m.gpu && off == 0x14)) {
                    let at = m.f[i].bar(off);
                    if m.f[i].cfg[&off] & 8 != 0 {
                        spans.push(Range { base: at, limit: at + size - 1 });
                    }
                }
            }
            for (i, r) in spans.iter().enumerate() {
                if !slot.holds(r) || r.base % (r.limit - r.base + 1) != 0 {
                    bad.push(format!("Windows gets {r:x?}, outside the slot's {slot:x?} or crooked"));
                }
                if spans[..i].iter().any(|o| o.meets(r)) {
                    bad.push(format!("Windows gets two windows over each other at {r:x?}"));
                }
            }
            if !f.on() {
                bad.push("Windows gets a card that does not answer".into());
            }
            if m.memory.get(&0) == Some(&MARK) {
                bad.push("the mark is still on the first pixel".into());
            }
            if m.f[m.slot].cfg[&0x3c] & 1 << 19 == 0 && m.f[m.slot].cfg[&0x3000] != 0 {
                bad.push("Windows gets a slot without the old VGA addresses".into());
            }
            if m.big_when_started {
                if slot.base < FOUR_GB || slot.base < m.memory_end {
                    bad.push(format!("the window {slot:x?} lies in memory"));
                }
                for o in m.f.iter().enumerate().filter(|&(i, _)| i != m.gpu && i != m.slot && Some(i) != m.usb).map(|(_, o)| o) {
                    let mut taken: Vec<Range> = o.bars.iter().map(|&(off, z)| Range { base: o.bar(off), limit: o.bar(off) + z - 1 }).collect();
                    if o.cfg.get(&0xc).is_some_and(|h| h >> 16 & 0x7f == 1) && o.cfg[&0x24] & 1 == 1 {
                        taken.push(o.window());
                    }
                    if taken.iter().any(|t| t.base <= t.limit && t.meets(&slot)) {
                        bad.push(format!("the window {slot:x?} lies over another device, {:x?}", o.at));
                    }
                }
                if let Some(home) = m.screen_at {
                    let now = unsafe { (*frame).frame_buffer_base };
                    if m.reach(now).is_none() || now == home && home < FOUR_GB {
                        bad.push(format!("Windows draws its start screen at {now:#x}, where nothing is"));
                    }
                }
                let saved = m.parts[m.own].files.get("\\scorpions-rebar.txt").map(|t| String::from_utf8_lossy(t).into_owned());
                if m.writes > 0 && !m.parts[m.own].read_only && !saved.is_some_and(|t| t.contains("step: Windows is started")) {
                    bad.push("the report was not saved before Windows".into());
                }
            }
            m.bad.extend(bad);
        });
        if with(|m| m.windows_refuses) {
            return 14;
        }
        end()
    }
    pub unsafe extern "efiapi" fn reset(_k: u32, _s: Status, _n: usize, _d: *const c_void) -> ! {
        with(|m| m.reset = true);
        end()
    }

    // Keyboard and screen.
    pub unsafe extern "efiapi" fn text_reset(_t: *mut TextInput, _v: u8) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn read_key(_t: *mut TextInput, k: *mut InputKey) -> Status {
        let got = with(|m| {
            m.idle += 1;
            let first = m.keys.front_mut()?;
            if first.0 > 0 {
                first.0 -= 1;
                return None;
            }
            m.keys.pop_front()
        });
        if let Some((_, c)) = got {
            unsafe { (*k).unicode_char = c as u16 };
            return 0;
        }
        if with(|m| m.idle > 5000) {
            with(|m| m.waiting = true);
            end();
        }
        (1 << 63) | 6
    }
    pub unsafe extern "efiapi" fn out_reset(_t: *mut TextOutput, _v: u8) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn print(_t: *mut TextOutput, s: *const u16) -> Status {
        calm("text printed");
        let mut p = s;
        let mut t = Vec::new();
        unsafe {
            while *p != 0 {
                t.push(*p);
                p = p.add(1);
            }
        }
        with(|m| m.text.push_str(&String::from_utf16_lossy(&t).replace('\r', "")));
        0
    }
}

/// Runs the whole program on `m`, until Windows has the PC, it restarts, or it waits for a key that
/// does not come. The PC before and after.
fn boot(m: M) -> (M, M, u64) {
    let (send, receive) = std::sync::mpsc::channel();
    let before = m.clone();
    let (frame_send, frame_receive) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(4 << 20)
        .spawn(move || {
            let info = Box::leak(Box::new(GopInfo { version: 0, width: 1920, height: 1080, format: 1, masks: [0; 4], per_line: 1920 }));
            let mode = Box::leak(Box::new(GopMode { max_mode: 1, mode: 0, info, size_of_info: 36, frame_buffer_base: m.screen_at.unwrap_or(0), frame_buffer_size: 1920 * 1080 * 4 })) as *mut GopMode;
            frame_send.send(mode as usize).unwrap();
            MODE.set(mode);
            IO.with(|l| {
                *l.borrow_mut() = (0..m.f.len())
                    .map(|i| {
                        let p = Box::leak(Box::new([0u64; 32])).as_mut_ptr().cast::<PciIo>();
                        unsafe {
                            (&raw mut (*p).pci_read).write(pci_read);
                            (&raw mut (*p).pci_write).write(pci_write);
                            (&raw mut (*p).mem_read).write(mem_read);
                            (&raw mut (*p).mem_write).write(mem_write);
                            (&raw mut (*p).get_location).write(location);
                            (&raw mut (*p).get_bar_attributes).write(bar_attributes);
                            (&raw mut (*p).rom_size).write(i as u64);
                        }
                        p
                    })
                    .collect();
            });
            S.with(|s| *s.borrow_mut() = Some(m));
            DONE.with(|d| *d.borrow_mut() = Some(send));
            let head = || TableHeader { signature: 0, revision: 2 << 16 | 70, header_size: 0, crc32: 0, reserved: 0 };
            let boot = Box::leak(Box::new([0u64; 64])).as_mut_ptr().cast::<BootServices>();
            let run = Box::leak(Box::new([0u64; 32])).as_mut_ptr().cast::<RuntimeServices>();
            unsafe {
                (&raw mut (*boot).raise_tpl).write(raise);
                (&raw mut (*boot).restore_tpl).write(restore);
                (&raw mut (*boot).get_memory_map).write(memory_map);
                (&raw mut (*boot).allocate_pool).write(allocate);
                (&raw mut (*boot).free_pool).write(free);
                (&raw mut (*boot).wait_for_event).write(wait);
                (&raw mut (*boot).handle_protocol).write(protocol);
                (&raw mut (*boot).load_image).write(load_image);
                (&raw mut (*boot).start_image).write(start_image);
                (&raw mut (*boot).unload_image).write(unload_image);
                (&raw mut (*boot).stall).write(stall);
                (&raw mut (*boot).set_watchdog_timer).write(watchdog);
                (&raw mut (*boot).disconnect_controller).write(let_go);
                (&raw mut (*boot).locate_handle_buffer).write(locate);
                (&raw mut (*run).get_variable).write(std::mem::transmute::<usize, _>(1));
                (&raw mut (*run).set_variable).write(std::mem::transmute::<usize, _>(1));
                (&raw mut (*run).reset_system).write(reset);
            }
            let vendor: &[u16] = Box::leak("Simulated".encode_utf16().chain([0]).collect::<Vec<_>>().into_boxed_slice());
            let st = SystemTable {
                hdr: head(),
                firmware_vendor: vendor.as_ptr(),
                firmware_revision: 1,
                console_in_handle: std::ptr::null_mut(),
                con_in: Box::leak(Box::new(TextInput { reset: text_reset, read_key_stroke: read_key, wait_for_key: std::ptr::null_mut() })),
                console_out_handle: std::ptr::null_mut(),
                con_out: Box::leak(Box::new(TextOutput { reset: out_reset, output_string: print })),
                std_err_handle: std::ptr::null_mut(),
                std_err: std::ptr::null_mut(),
                runtime: run,
                boot,
            };
            unsafe { crate::run(IMAGE as Handle, &st) };
            unreachable!("the program ends with a restart or with Windows");
        })
        .unwrap();
    let frame = frame_receive.recv().unwrap() as *const GopMode;
    let after = receive.recv_timeout(std::time::Duration::from_secs(60)).expect("the program ended somehow");
    (before, after, unsafe { (*frame).frame_buffer_base })
}

fn bits64(f: &mut Fun, off: u32, at: u64, size: u64) {
    f.cfg.insert(off, at as u32 | 0xc);
    f.cfg.insert(off + 4, (at >> 32) as u32);
    f.bars.push((off, size));
}

fn fun(at: (usize, usize, usize), id: u32, class: u32) -> Fun {
    Fun { at, cfg: HashMap::from([(0, id), (4, 0x0010_0006), (8, class << 8), (0xc, 0), (0x18, 0)]), bars: vec![] }
}

fn bridge(at: (usize, usize, usize), id: u32, to: u32, window: Option<(u64, u64)>) -> Fun {
    let mut f = fun(at, id, 0x060400);
    f.cfg.insert(0xc, 0x0001_0000);
    f.cfg.insert(0x18, to << 16 | to << 8 | at.0 as u32);
    let (b, l) = window.unwrap_or((0xfff0_0000, 0));
    f.cfg.insert(0x24, (b as u32) >> 16 & 0xfff0 | l as u32 & 0xfff0_0000 | 0x1_0001);
    f.cfg.insert(0x28, (b >> 32) as u32);
    f.cfg.insert(0x2c, (l >> 32) as u32);
    f.cfg.insert(0x3c, 0x0008_01ff);
    f
}

/// The boards.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Board {
    /// The first real one: Ryzen 5000, B450, CSM on, the card below 4 GB.
    RyzenLow,
    /// The same with CSM off: the card above 4 GB.
    RyzenHigh,
    /// A later Ryzen, whose routing registers are elsewhere.
    Ryzen7000,
    /// Intel's 9th generation, 39 address bits, with its own graphics.
    Intel,
    /// A laptop with Intel: the card is no VGA card, the screen is on the processor.
    IntelLaptop,
    /// An old Intel with 36 address bits.
    IntelOld,
}
const BOARDS: [Board; 6] = [Board::RyzenLow, Board::RyzenHigh, Board::Ryzen7000, Board::Intel, Board::IntelLaptop, Board::IntelOld];

/// Device id, name, memory in MB, whether it has a USB controller.
const CARDS: [(u32, &str, u64, bool); 26] = [
    (0x1e02, "Titan RTX", 24576, true),
    (0x1e04, "RTX 2080 Ti", 11264, true),
    (0x1e07, "RTX 2080 Ti A", 11264, true),
    (0x1e81, "RTX 2080 Super", 8192, true),
    (0x1e82, "RTX 2080", 8192, true),
    (0x1e84, "RTX 2070 Super", 8192, true),
    (0x1e87, "RTX 2080 A", 8192, true),
    (0x1e89, "RTX 2060 (TU104)", 6144, true),
    (0x1e90, "RTX 2080 laptop", 8192, true),
    (0x1f02, "RTX 2070", 8192, true),
    (0x1f03, "RTX 2060 12 GB", 12288, true),
    (0x1f06, "RTX 2060 Super", 8192, true),
    (0x1f08, "RTX 2060", 6144, true),
    (0x1f10, "RTX 2070 laptop", 8192, true),
    (0x1f15, "RTX 2060 laptop", 6144, true),
    (0x1f0a, "GTX 1650 (TU106)", 4096, false),
    (0x1f82, "GTX 1650", 4096, false),
    (0x1f83, "GTX 1630", 4096, false),
    (0x1f91, "GTX 1650 laptop", 4096, false),
    (0x1f95, "GTX 1650 Ti laptop", 4096, false),
    (0x2182, "GTX 1660 Ti", 6144, false),
    (0x2184, "GTX 1660", 6144, false),
    (0x2187, "GTX 1650 Super", 4096, false),
    (0x2188, "GTX 1650 (TU116)", 4096, false),
    (0x2191, "GTX 1660 Ti laptop", 6144, false),
    (0x21c4, "GTX 1660 Super", 6144, false),
];

const WINDOWS_FILE: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";
const REPORT_FILE: &str = "\\scorpions-rebar.txt";
const FAILED_FILE: &str = "\\scorpions-rebar-failed.txt";

fn pc(board: Board, card: (u32, &str, u64, bool)) -> M {
    let (id, _, mb, usb) = card;
    let intel = matches!(board, Board::Intel | Board::IntelLaptop | Board::IntelOld);
    let b1: u64 = match board {
        Board::RyzenLow => 0xd000_0000,
        Board::RyzenHigh => 0x7f_e000_0000,
        Board::Ryzen7000 => 0xf8_0000_0000,
        Board::Intel | Board::IntelLaptop => 0x60_0000_0000,
        Board::IntelOld => 0xc_0000_0000,
    };
    let end: u64 = if board == Board::IntelOld { 0x4_5e00_0000 } else { 0x8_4000_0000 };
    let (bus, slot_at) = match board {
        Board::RyzenLow | Board::RyzenHigh => (6, (0, 3, 1)),
        Board::Ryzen7000 => (1, (0, 1, 1)),
        _ => (1, (0, 1, 0)),
    };
    let mut gpu = fun((bus, 0, 0), id << 16 | 0x10de, if board == Board::IntelLaptop { 0x030200 } else { 0x030000 });
    gpu.cfg.insert(4, 0x0010_0007);
    gpu.cfg.insert(0x10, 0xfb00_0000);
    gpu.bars.push((0x10, 16 << 20));
    bits64(&mut gpu, 0x14, b1, 256 << 20);
    bits64(&mut gpu, 0x1c, b1 + (256 << 20), 32 << 20);
    for (o, v) in [(0x600, 0x9001_000b), (0x604, 0x0241_0001), (0x60c, 0x1801), (0x610, 0x1001), (0xbb0, 0x1_0015), (0xbc0, 0x801)] {
        gpu.cfg.insert(o, v);
    }
    let mut audio = fun((bus, 0, 1), 0x10f8_10de, 0x040300);
    audio.cfg.insert(0x10, 0xfc08_0000);
    audio.bars.push((0x10, 0x4000));
    let top = b1 + (256 << 20) + (32 << 20);
    let mut f = vec![fun((0, 0, 0), if intel { 0x3e30_8086 } else { 0x1480_1022 }, 0x060000)];
    if intel {
        f[0].cfg.insert(0xa8, end as u32 | 1);
        f[0].cfg.insert(0xac, (end >> 32) as u32);
    } else {
        f.push(fun((0, 0x18, 0), 0x1440_1022, 0x060000));
    }
    let limit = top + (if usb { 2 << 20 } else { 0 }) - 1;
    f.push(bridge(slot_at, if intel { 0x1901_8086 } else { 0x1483_1022 }, bus as u32, Some((b1, limit))));
    let slot = f.len() - 1;
    // The test's own note: the slot passed the old VGA addresses on at first.
    f[slot].cfg.insert(0x3000, 1);
    f.push(gpu);
    let at = f.len() - 1;
    f.push(audio);
    let mut at_usb = None;
    if usb {
        let mut u = fun((bus, 0, 2), 0x1ad8_10de, 0x0c0330);
        bits64(&mut u, 0x10, top, 0x4_0000);
        bits64(&mut u, 0x1c, top + 0x4_0000, 0x1_0000);
        f.push(u);
        at_usb = Some(f.len() - 1);
    }
    let mut roots = vec![];
    // Other devices above 4 GB, close to the card.
    match board {
        Board::RyzenLow | Board::RyzenHigh => {
            f.push(bridge((0, 8, 1), 0x1484_1022, 8, Some((0x7f_fff0_0000, 0x7f_ffff_ffff))));
            let mut d = fun((8, 0, 3), 0x149c_1022, 0x0c0330);
            bits64(&mut d, 0x10, 0x7f_fff0_0000, 1 << 20);
            f.push(d);
            roots.push((if b1 > 1 << 32 { b1 } else { 0x7f_fff0_0000 }, 0x7f_ffff_ffff));
        }
        Board::Ryzen7000 => {
            f.push(bridge((0, 8, 1), 0x14dd_1022, 9, Some((0xf8_2000_0000, 0xf8_301f_ffff))));
            roots.push((b1, 0xf8_301f_ffff));
        }
        _ => {
            let mut own = fun((0, 2, 0), 0x3e98_8086, if board == Board::IntelLaptop { 0x030000 } else { 0x038000 });
            bits64(&mut own, 0x18, b1 - (1 << 30), 256 << 20);
            f.push(own);
            let mut x = fun((0, 0x14, 0), 0xa36d_8086, 0x0c0330);
            bits64(&mut x, 0x10, limit + 1, 0x1_0000);
            f.push(x);
            roots.push((b1 - (1 << 30), limit + 0x1_0000));
        }
    }
    let mut fabric = HashMap::from([(0, 0x1440_1022)]);
    if matches!(board, Board::RyzenLow | Board::RyzenHigh) {
        fabric.extend([(0x200, 0xc000), (0x204, 0xfeff), (0x208, 0x43), (0x210, 0x8_4000), (0x214, 0x7f_ffff), (0x218, 0x43)]);
    }
    M {
        cpu: if intel { Cpu::Intel } else { Cpu::Amd },
        bits: match board {
            Board::IntelOld => 36,
            Board::Intel | Board::IntelLaptop => 39,
            _ => 48,
        },
        f,
        gpu: at,
        slot,
        usb: at_usb,
        card_mb: mb,
        fabric,
        roots: roots.into_iter().map(|(base, limit)| crate::pc::Range { base, limit }).collect(),
        memory_end: end,
        pages_end: 1 << 47,
        screen_at: match board {
            // CSM's old screen lies in BAR3; a screen on the processor in none of the card's BARs.
            Board::RyzenLow => Some(b1 + (256 << 20) + (16 << 20)),
            Board::IntelLaptop => None,
            _ => Some(b1),
        },
        parts: vec![
            Part { label: "SCORPION", mb: 1000, ..Part::default() },
            Part { files: HashMap::from([(WINDOWS_FILE.to_string(), vec![1])]), label: "SYSTEM", mb: 100, ..Part::default() },
        ],
        tpl: 4,
        memory: HashMap::from([(0, 0x0011_2233)]),
        ..M::default()
    }
}

fn mine() -> (u32, &'static str, u64, bool) {
    CARDS[7]
}

/// Everything is as it was: registers, card memory, the screen's address.
fn untouched(before: &M, after: &M, frame: u64) {
    assert_eq!(before.f, after.f, "a register differs");
    assert_eq!(before.memory, after.memory, "card memory differs");
    assert_eq!(frame, before.screen_at.unwrap_or(0), "the screen's address differs");
}

fn clean(m: &M) {
    assert!(m.bad.is_empty(), "{:#?}\n{}", m.bad, m.text);
}

/// The slot's window only ever opened over a part of its old place or its new one.
fn steps_stay_inside(before: &M, after: &M) {
    let (old, new) = (before.f[before.slot].window(), after.f[after.slot].window());
    for r in &after.opened {
        assert!(old.holds(r) || new.holds(r), "a step opened {r:x?}; old {old:x?}, new {new:x?}");
    }
}

#[test]
fn every_card_on_every_board_gets_its_window() {
    for board in BOARDS {
        for card in CARDS {
            let (before, after, _) = boot(pc(board, card));
            let name = format!("{board:?}, {}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
            let got = after.bar1_size() >> 20;
            let want = card.2.next_power_of_two();
            // 36 address bits are 64 GB for everything: there 32 GB have no room.
            if board == Board::IntelOld && want > 8192 {
                assert!(got >= want / 4, "{name}: {got} MB");
            } else {
                assert_eq!(got, want, "{name}\n{}", after.text);
            }
            steps_stay_inside(&before, &after);
        }
    }
}

#[test]
fn the_first_real_pc_gets_what_it_got_there() {
    // Probe 0.17 on the RTX 2060, 2026-12-16: the same places, the same registers.
    let (_, after, frame) = boot(pc(Board::RyzenLow, mine()));
    clean(&after);
    let g = &after.f[after.gpu];
    assert_eq!((g.bar(0x14), g.bar(0x1c), g.cfg[&0x610], g.cfg[&0xbc0]), (0x7c_0000_0000, 0x7e_0000_0000, 0x1b81, 0xd01));
    let u = &after.f[after.usb.unwrap()];
    assert_eq!((u.bar(0x10), u.bar(0x1c)), (0x7e_0200_0000, 0x7e_0204_0000));
    let w = after.f[after.slot].window();
    assert_eq!((w.base, w.limit), (0x7c_0000_0000, 0x7e_020f_ffff));
    assert_eq!(after.f[after.slot].cfg[&0x3c], 0x0008_01ff);
    assert_eq!(frame, 0x7e_0100_0000);
}

#[test]
fn every_failure_puts_everything_back() {
    type Change = fn(&mut M);
    let ways: [(&str, Change, &str); 4] = [
        ("the card lists no bigger size", |m| m.no_size = true, "does not offer that size"),
        ("the new address is dead", |m| m.dead = true, "did not answer at the new address"),
        ("the USB driver holds on", |m| m.holds_on = true, "did not let go"),
        ("Windows comes back", |m| m.windows_refuses = true, "Windows did not start"),
    ];
    for board in BOARDS {
        for (name, change, says) in ways {
            let mut m = pc(board, mine());
            if m.dead && m.screen_at.is_some_and(|s| s >= 1 << 32) {
                continue;
            }
            change(&mut m);
            // With the card above 4 GB already a dead address cannot be told from its own.
            if name == "the new address is dead" && board != Board::RyzenLow {
                continue;
            }
            let (before, after, frame) = boot(m);
            assert!(after.bad.is_empty(), "{board:?}, {name}: {:#?}\n{}", after.bad, after.text);
            assert!(after.text.contains(says), "{board:?}, {name}:\n{}", after.text);
            assert!(after.waiting, "{board:?}, {name}: it waits for a key, so that the text can be read");
            untouched(&before, &after, frame);
            assert!(after.parts[0].files.contains_key(FAILED_FILE), "{board:?}, {name}: the next start must know");
        }
    }
}

#[test]
fn a_register_that_does_not_go_back_restarts_the_pc() {
    let mut m = pc(Board::RyzenLow, mine());
    (m.stuck, m.windows_refuses) = (true, true);
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.reset && after.text.contains("The PC restarts"), "{}", after.text);
}

#[test]
fn after_a_failure_nothing_happens_without_a_key() {
    let mut m = pc(Board::RyzenLow, mine());
    m.parts[0].files.insert(FAILED_FILE.into(), vec![1]);
    let (before, after, frame) = boot(m.clone());
    assert!(after.waiting && after.writes == 0, "{}", after.text);
    untouched(&before, &after, frame);
    m.keys.push_back((3, '\r'));
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started);
    assert!(!after.parts[0].files.contains_key(FAILED_FILE));
}

#[test]
fn normal_windows_and_the_report_change_nothing() {
    for board in BOARDS {
        for key in ['n', 'N', 'r'] {
            let mut m = pc(board, mine());
            m.keys.push_back((3, 'x'));
            m.keys.push_back((2, key));
            let (before, after, frame) = boot(m);
            clean(&after);
            assert_eq!(after.writes, 0, "{board:?} {key}");
            untouched(&before, &after, frame);
            assert_eq!(after.started, (key != 'r').then_some(1));
            assert_eq!(after.parts[0].files.contains_key(REPORT_FILE), key == 'r');
        }
    }
}

#[test]
fn a_pc_it_does_not_know_is_left_alone_and_windows_starts_as_always() {
    type Change = fn(&mut M);
    let ways: [(&str, Change, &str); 13] = [
        ("an RTX 3060", |m| set(m, 0, 0x2503_10de), "not from the RTX 20 or GTX 16 series"),
        ("a GTX 1080", |m| set(m, 0, 0x1b80_10de), "not from the RTX 20 or GTX 16 series"),
        ("an AMD card", |m| set(m, 0, 0x73bf_1002), "no NVIDIA graphics card"),
        ("no size register", |m| set(m, 0x60c, 0x1001), "does not have the size register"),
        ("another vendor block", |m| set(m, 0x604, 0x0241_0002), "does not have the size register"),
        ("no Resizable BAR entry", |m| set(m, 0xbb0, 0), "no Resizable BAR entry"),
        ("the size register in use", |m| set(m, 0x610, 0x1a81), "already in use"),
        ("decoding off", |m| set(m, 4, 0x0010_0004), "not where the slot's window is"),
        ("behind a second bridge", |m| {
            let s = m.slot;
            m.f[s].at = (3, 0, 0);
            m.f.push(bridge((0, 1, 3), 0x43c6_1022, 3, None));
        }, "behind a second bridge"),
        ("nothing above 4 GB", |m| {
            m.cpu = Cpu::Intel;
            m.bits = 39;
            m.roots.clear();
            m.f.retain(|f| f.at.0 != 8 && f.at != (0, 8, 1));
        }, "turn on Above 4G Decoding"),
        ("page tables that end at 4 GB", |m| m.pages_end = 1 << 32, "no free place above 4 GB"),
        ("cached addresses", |m| m.cached = true, "no free place above 4 GB"),
        ("all of it kept by the firmware", |m| m.kept.push(crate::pc::Range { base: 0x8_4000_0000, limit: 0x7f_ffff_ffff }), "no free place above 4 GB"),
    ];
    fn set(m: &mut M, off: u32, v: u32) {
        let g = m.gpu;
        m.f[g].cfg.insert(off, v);
    }
    for (name, change, says) in ways {
        let mut m = pc(Board::RyzenLow, mine());
        change(&mut m);
        let (before, after, frame) = boot(m);
        assert!(after.bad.iter().all(|b| name == "decoding off" && b.contains("does not answer")), "{name}: {:#?}\n{}", after.bad, after.text);
        assert!(after.text.contains(says), "{name}:\n{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)), "{name}:\n{}", after.text);
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_pc_whose_board_gave_the_window_already_is_left_alone() {
    for board in BOARDS {
        // As the board would have set it up: the state this program leaves, its size register stock.
        let (_, mut m, frame) = boot(pc(board, mine()));
        let g = m.gpu;
        m.f[g].cfg.insert(0x610, 0x1001);
        m.screen_at = m.screen_at.map(|_| frame);
        let m = M { tpl: 4, started: None, loaded: None, usb_let_go: 0, writes: 0, text: String::new(), opened: vec![], keys: VecDeque::new(), ..m };
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(after.text.contains("Resizable BAR is on already"), "{board:?}: {}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_hole_in_the_page_tables_moves_the_window() {
    let mut m = pc(Board::RyzenLow, mine());
    m.hole = Some(crate::pc::Range { base: 0x7d_0000_0000, limit: 0x7d_ffff_ffff });
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!(after.f[after.gpu].bar(0x14), 0x7a_0000_0000);
}

#[test]
fn a_card_that_does_not_say_its_memory_gets_8_gb() {
    let mut m = pc(Board::Intel, (0x1f82, "", 4096, false));
    m.register_lies = true;
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!(after.bar1_size(), 8 << 30);
}

#[test]
fn a_stick_that_cannot_be_written_still_works() {
    let mut m = pc(Board::Intel, mine());
    m.parts[0].read_only = true;
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started);
}

#[test]
fn windows_is_found_and_chosen() {
    // None that starts through UEFI.
    let mut m = pc(Board::RyzenLow, mine());
    m.parts[1].files.clear();
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(after.text.contains("No Windows that starts through UEFI") && after.waiting);
    assert_eq!(after.writes, 0);
    untouched(&before, &after, frame);
    // Two: this program's own partition first, the other by its key.
    let mut m = pc(Board::RyzenLow, mine());
    m.parts[0].files.insert(WINDOWS_FILE.into(), vec![1]);
    let (_, after, _) = boot(m.clone());
    clean(&after);
    assert_eq!(after.started, Some(0));
    m.keys.extend([(3, '\r'), (3, '2')]);
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!(after.started, Some(1));
    assert!(after.text.contains("2  100 MB SYSTEM"), "{}", after.text);
}

#[test]
fn the_memory_register_is_read_right() {
    use crate::card::{memory_of, wanted};
    // 48 << 7, 44 << 8, 32 << 7, 48 << 9 MB.
    for (v, mb, give) in [(0x307, 6144, 13), (0x2c8, 11264, 14), (0x207, 4096, 12), (0x309, 24576, 15), (0x308, 12288, 14)] {
        assert_eq!(memory_of(v), Some(mb << 20));
        assert_eq!(wanted(Some(mb << 20)), give);
    }
    for v in [0, 0xffff_ffff, 0xbadf_5040, 0xbad0_0307] {
        assert_eq!(memory_of(v), None, "{v:#x}");
    }
    assert_eq!(wanted(None), 13);
}
