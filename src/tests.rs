//! A simulated PC: processor, bridges, cards of every Turing kind and of the families after it,
//! disks with Windows and Linux on them, the firmware's boot entries, keyboard and screen. The whole
//! program runs on it, from its first line to the start of the system, and every register access is
//! checked against what real hardware needs. What it cannot show is how a real card or a real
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
        /// What the firmware answers to a write, or to what should put it on the drive.
        pub write_fails: Status,
        pub flush_fails: Status,
        /// The firmware says yes to a new file and keeps nothing.
        pub forgets: bool,
    }

    #[derive(Clone, Copy, PartialEq, Debug, Default)]
    pub enum Cpu {
        #[default]
        Amd,
        Intel,
    }

    /// A card: its graphics function, its slot, its USB controller, its memory in MB, its family
    /// (`native` as in [`M`]), and ways for it alone to fail.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Gpu {
        pub gpu: usize,
        pub slot: usize,
        pub usb: Option<usize>,
        pub card_mb: u64,
        pub native: Option<u32>,
        pub rebar_at: u32,
        pub no_size: bool,
        pub dead: bool,
        pub radeon: Option<Radeon>,
    }

    /// What an AMD card has besides: the bridges it carries itself (at the slot, at the chip), and
    /// where its registers say how much memory it has.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Radeon {
        pub up: Option<usize>,
        pub down: Option<usize>,
        pub memory_at: u64,
        /// What it says there instead.
        pub says: Option<u32>,
    }

    impl Gpu {
        /// Where the big window's entry of the card's Resizable BAR capability lists its sizes, and
        /// its control: BAR0's, the first, on AMD's cards; BAR1's, the second, on NVIDIA's.
        pub fn sizes_at(&self) -> u32 {
            match (self.radeon, self.native) {
                (Some(_), _) => self.rebar_at + 4,
                (None, Some(_)) => self.rebar_at + 0xc,
                (None, None) => 0xbbc,
            }
        }
        pub fn control_at(&self) -> u32 {
            self.sizes_at() + 4
        }
        /// Where the big window's BAR is.
        pub fn bar(&self) -> u32 {
            if self.radeon.is_some() { 0x10 } else { 0x14 }
        }
        /// The bridges above it, the slot's first.
        pub fn ports(&self) -> Vec<usize> {
            let r = self.radeon.unwrap_or_default();
            [Some(self.slot), r.up, r.down].into_iter().flatten().collect()
        }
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
        /// The partition the program was started from, and its file there.
        pub own: usize,
        pub own_file: String,
        /// The firmware's variables: `BootOrder`, `Boot####`.
        pub vars: HashMap<String, Vec<u8>>,
        /// RTX 30 and newer: the biggest size the card lists, `1 MB << top`, and where its Resizable
        /// BAR capability is. `None`: a Turing card.
        pub native: Option<u32>,
        pub rebar_at: u32,
        /// An AMD card.
        pub radeon: Option<Radeon>,
        /// The cards after the first, whose are the fields above.
        pub more: Vec<Gpu>,
        /// Where configuration space is in memory, if ACPI says so; and whether the firmware refuses
        /// everything from 0x100 on, or shows ones there.
        pub config: Option<u64>,
        pub refuses_far: bool,
        pub ones_far: bool,
        /// ACPI is wrong by one bus.
        pub config_off: bool,
        /// Tenths of a second to wait, then the key.
        pub keys: VecDeque<(u32, char)>,
        // Ways to fail.
        pub no_size: bool,
        pub dead: bool,
        pub stuck: bool,
        pub holds_on: bool,
        pub comes_back: bool,
        pub register_lies: bool,
        /// The system's start program changes the screen's mode, as GRUB may.
        pub changes_mode: bool,
        // What happened.
        pub tpl: usize,
        pub memory: HashMap<u64, u32>,
        pub usb_let_go: usize,
        /// The USB controllers whose driver let go.
        pub gone: Vec<usize>,
        pub text: String,
        pub bad: Vec<String>,
        /// Each window a slot opened: the slot, the window.
        pub opened: Vec<(usize, Range)>,
        pub writes: usize,
        pub idle: usize,
        /// The partition, the file and the options of what was started.
        pub started: Option<usize>,
        pub started_file: Option<String>,
        pub started_options: Vec<u8>,
        pub big_when_started: bool,
        pub reset: bool,
        pub waiting: bool,
        pub loaded: Option<(usize, String)>,
        /// Whether the screen's mode change was the firmware's own again when it all ended.
        pub own_mode_change: bool,
        /// Whether the screen can be drawn on (it takes long in tests).
        pub logo: bool,
        /// Lines of pixels drawn on the screen: the logo's.
        pub drawn: usize,
    }

    thread_local! {
        pub static S: RefCell<Option<M>> = const { RefCell::new(None) };
        pub static DONE: RefCell<Option<Sender<M>>> = const { RefCell::new(None) };
        pub static MODE: std::cell::Cell<*mut GopMode> = const { std::cell::Cell::new(core::ptr::null_mut()) };
        /// The firmware's one screen, and the address its driver was given for the frame buffer.
        pub static SCREEN: std::cell::Cell<*mut Gop> = const { std::cell::Cell::new(core::ptr::null_mut()) };
        pub static DRIVER_FRAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        pub static IO: RefCell<Vec<*mut PciIo>> = const { RefCell::new(Vec::new()) };
        pub static PROGRAM_IMAGE: std::cell::Cell<*mut LoadedImage> = const { std::cell::Cell::new(core::ptr::null_mut()) };
    }

    pub fn with<R>(f: impl FnOnce(&mut M) -> R) -> R {
        S.with(|s| f(s.borrow_mut().as_mut().expect("a simulated PC")))
    }

    /// The PC is off or Windows has it: the program never goes on.
    pub fn end() -> ! {
        let screen = SCREEN.get();
        let own = !screen.is_null() && unsafe { (*screen).set_mode }.map(|f| f as usize) == Some(screen_set_mode as SetMode as usize);
        with(|m| m.own_mode_change = own);
        let m = S.with(|s| s.borrow_mut().take().expect("a simulated PC"));
        DONE.with(|d| d.borrow().as_ref().expect("a listener").send(m).expect("a listener"));
        loop {
            std::thread::park();
        }
    }

    impl M {
        /// Every card: the first, whose are the fields of `M`, then the others.
        pub fn gpus(&self) -> Vec<Gpu> {
            let first = Gpu {
                gpu: self.gpu,
                slot: self.slot,
                usb: self.usb,
                card_mb: self.card_mb,
                native: self.native,
                rebar_at: self.rebar_at,
                no_size: self.no_size,
                dead: self.dead,
                radeon: self.radeon,
            };
            std::iter::once(first).chain(self.more.iter().copied()).collect()
        }
        /// The card whose graphics function, USB controller or bridge function `i` is, and its
        /// number.
        pub fn card_of(&self, i: usize) -> Option<(usize, Gpu)> {
            self.gpus().into_iter().enumerate().find(|(_, g)| g.gpu == i || g.ports().contains(&i) || g.usb == Some(i))
        }
        /// The number of the card whose graphics function `i` is.
        fn gpu_number(&self, i: usize) -> Option<usize> {
            self.card_of(i).filter(|(_, g)| g.gpu == i).map(|(k, _)| k)
        }
        /// Where card `k`'s memory at `o` is kept in `memory`: the first card's at `o` itself.
        pub fn key(k: usize, o: u64) -> u64 {
            (k as u64) << 40 | o
        }
        pub fn sizes_at(&self) -> u32 {
            self.gpus()[0].sizes_at()
        }
        pub fn control_at(&self) -> u32 {
            self.gpus()[0].control_at()
        }
        pub fn bar1_size(&self) -> u64 {
            self.bar1_size_of(&self.gpus()[0])
        }
        pub fn bar1_size_of(&self, g: &Gpu) -> u64 {
            (1u64 << 20) << (self.f[g.gpu].cfg[&g.control_at()] >> 8 & 0x3f)
        }
        /// The function and the offset in one of its BARs an address reaches, through a slot.
        fn reach(&self, at: u64) -> Option<(usize, u32, u64)> {
            for g in self.gpus() {
                // Through every bridge above it.
                let passed = g.ports().iter().all(|&p| self.f[p].window().holds(&Range { base: at, limit: at }));
                if !passed || (g.dead && at >= FOUR_GB) {
                    continue;
                }
                for i in [Some(g.gpu), g.usb].into_iter().flatten() {
                    let f = &self.f[i];
                    for &(off, size) in &f.bars {
                        let size = if i == g.gpu && off == g.bar() { self.bar1_size_of(&g) } else { size };
                        let base = f.bar(off);
                        if f.on() && base <= at && at < base + size {
                            return Some((i, off, at - base));
                        }
                    }
                }
            }
            None
        }
        fn sizes(&self, g: &Gpu) -> u32 {
            let top = match g.native {
                Some(top) => top,
                None => {
                    let v = self.f[g.gpu].cfg[&0x610];
                    if v >> 11 & 1 == 1 && !g.no_size { (v >> 7 & 0xf) + 6 } else { 8 }
                }
            };
            let least = if g.radeon.is_some() { 8 } else { 6 };
            (least..=top).fold(0, |s, k| s | 1 << (k + 4))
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
    /// The function configuration space has at an address in memory, and the offset in it.
    fn in_config(m: &M, at: u64) -> (Option<usize>, u32) {
        let o = at.checked_sub(m.config.expect("configuration space in memory")).expect("an address in it");
        assert!(o < 256 << 20 && o % 4 == 0, "{at:#x} is not in configuration space");
        let place = ((o >> 20) as usize + usize::from(m.config_off), (o >> 15 & 31) as usize, (o >> 12 & 7) as usize);
        (m.f.iter().position(|f| f.at == place), (o & 0xfff) as u32)
    }
    pub unsafe fn config_peek(at: u64) -> u32 {
        with(|m| match in_config(m, at) {
            (Some(i), off) => shows(m, i, off),
            (None, _) => u32::MAX,
        })
    }
    pub unsafe fn config_poke(at: u64, v: u32) {
        with(|m| {
            let (i, off) = in_config(m, at);
            assert!(off >= 0x100, "the firmware shows {off:#x} itself");
            takes(m, i.expect("a function there"), 2, off, v);
        });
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
                Some((i, off, o)) if m.gpu_number(i).is_some_and(|k| m.gpus()[k].bar() == off) => {
                    let k = m.gpu_number(i).unwrap();
                    if o < 256 << 20 { m.memory.get(&M::key(k, o)).copied().unwrap_or(0) } else { 0xbad0_acf0 }
                }
                Some((i, off, o)) => (i as u32) << 24 | off << 16 | o as u32,
                None => {
                    if !m.gpus().iter().any(|g| g.dead) {
                        m.bad.push(format!("read {at:#x}, where nothing answers"));
                    }
                    0xffff_ffff
                }
            }
        })
    }
    pub unsafe fn poke(at: u64, v: u32) {
        with(|m| match m.reach(at) {
            Some((i, off, o)) if m.gpu_number(i).is_some_and(|k| m.gpus()[k].bar() == off) => {
                let k = m.gpu_number(i).unwrap();
                m.memory.insert(M::key(k, o), v);
            }
            _ => m.bad.push(format!("write {at:#x}, where the card's memory is not")),
        })
    }

    /// What function `i` has at `off` in its configuration space.
    fn shows(m: &M, i: usize, off: u32) -> u32 {
        let f = &m.f[i];
        let raw = f.cfg.get(&off).copied().unwrap_or(0);
        let Some(g) = m.gpu_number(i).map(|k| m.gpus()[k]) else { return raw };
        let bar = g.bar();
        if off == g.sizes_at() {
            m.sizes(&g)
        } else if off == bar || off == bar + 4 {
            let both = (u64::from(f.cfg[&(bar + 4)]) << 32 | u64::from(f.cfg[&bar])) & !(m.bar1_size_of(&g) - 1);
            if off == bar { both as u32 | 0xc } else { (both >> 32) as u32 }
        } else {
            raw
        }
    }

    // The PCI functions: `rom_size` holds a function's number.
    fn who(io: *mut PciIo) -> usize {
        unsafe { (*io).rom_size as usize }
    }
    pub unsafe extern "efiapi" fn pci_read(io: *mut PciIo, w: u32, off: u32, n: usize, p: *mut c_void) -> Status {
        assert_eq!((w, n, off % 4), (2, 1, 0));
        let v = with(|m| {
            let i = who(io);
            // AMD's fabric function is not PCI Express: the firmware refuses these.
            if off >= 0x100 && (m.f[i].at == (0, 0x18, 0) || m.refuses_far) {
                return None;
            }
            Some(if off >= 0x100 && m.ones_far { u32::MAX } else { shows(m, i, off) })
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
            if off >= 0x100 && (m.refuses_far || m.ones_far) {
                m.bad.push(format!("register {off:#x} written the way the firmware refuses"));
            }
            takes(m, who(io), w, off, v);
        });
        0
    }
    /// `v` into function `i`'s configuration space at `off`.
    fn takes(m: &mut M, i: usize, w: u32, off: u32, v: u32) {
        m.writes += 1;
        let card = m.card_of(i).map(|(_, g)| g);
        let slot_control = card.is_some_and(|g| g.ports().contains(&i)) && off == 0x3c;
        if m.tpl != 16 && !slot_control {
            m.bad.push(format!("function {i} register {off:#x} written with the timer work going on"));
        }
        let on = card.is_some_and(|g| m.f[g.gpu].on() || g.usb.is_some_and(|u| m.f[u].on()));
        if off == 4 {
            assert_eq!(w, 1, "the status beside the command must not be written");
            let old = m.f[i].cfg[&4] & 0xffff_0000;
            m.f[i].cfg.insert(4, old | v);
            return;
        }
        if on && !slot_control {
            m.bad.push(format!("function {i} register {off:#x} written while the card answers"));
        }
        let Some(g) = card else {
            m.bad.push(format!("another device ({:?}) written", m.f[i].at));
            return;
        };
        if g.ports().contains(&i) {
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
                m.opened.push((i, r));
            }
        } else {
            let bar = m.f[i].bars.iter().any(|&(o, _)| o == off || o + 4 == off);
            match off {
                0x610 if i == g.gpu && g.native.is_none() => {
                    if v & !0xf80 != 0x1001 {
                        m.bad.push(format!("0x610 = {v:#x}: more than its size bits"));
                    }
                    if !(m.stuck && v >> 11 & 1 == 0) {
                        m.f[i].cfg.insert(off, v);
                    }
                }
                o if i == g.gpu && o == g.control_at() => {
                    let size = v >> 8 & 0x3f;
                    if m.sizes(&g) >> (size + 4) & 1 == 0 {
                        m.bad.push(format!("size {size} asked for, which the card does not list"));
                    }
                    let old = m.f[i].cfg[&off] & !0x3f00;
                    m.f[i].cfg.insert(off, old | v & 0x3f00);
                }
                _ if bar => {
                    if Some(i) == g.usb && !m.gone.contains(&i) {
                        m.bad.push("the USB controller moved under its driver".into());
                    }
                    let low = m.f[i].bars.iter().any(|&(o, _)| o == off);
                    m.f[i].cfg.insert(off, if low { v & 0xffff_fff0 | 0xc } else { v });
                }
                _ => m.bad.push(format!("the card's register {off:#x} written")),
            }
        }
    }
    pub unsafe extern "efiapi" fn mem_read(io: *mut PciIo, _w: u32, bar: u8, off: u64, _n: usize, p: *mut c_void) -> Status {
        let v = with(|m| {
            let g = m.gpu_number(who(io)).map(|k| m.gpus()[k]).expect("only a card's BAR0 is read");
            if let Some(r) = g.radeon {
                // The firmware counts AMD's BARs from the card's own: BAR5 is the fourth here.
                let f = &m.f[g.gpu];
                assert_eq!((f.bars[usize::from(bar)].0, off), (0x24, r.memory_at), "only the memory size is read there");
                assert!(f.on(), "the card's registers read while it does not answer");
                return if m.register_lies { u32::MAX } else { r.says.unwrap_or(g.card_mb as u32) };
            }
            let at = if g.native.is_some() { 0x11_83a4 } else { 0x10_0ce0 };
            assert_eq!((bar, off), (0, at), "only the memory size is read there");
            if m.register_lies {
                return 0xbadf_5040;
            }
            if g.native.is_some() {
                return g.card_mb as u32;
            }
            let shift = (0..16).find(|&s| g.card_mb % (1 << s) == 0 && g.card_mb >> s < 64).expect("a size the register can say");
            (g.card_mb >> shift) as u32 * 16 | shift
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
            // Real firmware (EDK2) also hands out a bridge's prefetchable window this way, as a fifth
            // BAR, where it lies below 4 GB.
            if bar == 4 && f.cfg[&0xc] >> 16 & 0x7f == 1 {
                let w = f.window();
                return (w.base <= w.limit && w.limit < FOUR_GB).then(|| (w.base, w.limit - w.base + 1, 0));
            }
            let (off, size) = *f.bars.get(usize::from(bar))?;
            Some((f.bar(off), size, f.cfg[&off] & 1))
        });
        let Some((base, size, port)) = found else { return 2 };
        unsafe {
            *res = descriptors(&[(6, base, size)]);
            // Memory, or I/O ports.
            *(*res).cast::<u8>().add(3) = port as u8;
        }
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
            let Some(g) = m.gpus().into_iter().find(|g| g.usb.map(|u| FUN + u) == Some(h as usize)) else {
                m.bad.push("the wrong driver was asked to let go".into());
                return 0;
            };
            if m.holds_on {
                return (1 << 63) | 7;
            }
            m.usb_let_go += 1;
            m.gone.extend(g.usb);
            // What the firmware of the first real PC does: the slot's VGA setting goes with it. (Here
            // that of every bridge above the card.)
            for p in g.ports() {
                let v = m.f[p].cfg[&0x3c] & !(1 << 19);
                m.f[p].cfg.insert(0x3c, v);
            }
            0
        })
    }

    pub const FUN: usize = 0x1000;
    pub const ROOT: usize = 0x2000;
    pub const PART: usize = 0x3000;
    pub const GOP: usize = 0x4000;
    pub const IMAGE: usize = 0x5000;
    /// The system's start program, once loaded.
    pub const PROGRAM: usize = 0x6000;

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
            SCREEN.get().cast()
        } else if g == LOADED_IMAGE && h == IMAGE {
            let (own, file) = with(|m| (PART + m.own, m.own_file.clone()));
            let path: Vec<u8> = [file_node(&file), end_node()].concat();
            let file_path = Box::leak(path.into_boxed_slice()).as_ptr();
            Box::leak(Box::new(image_of(own as Handle, file_path))) as *mut LoadedImage as *mut c_void
        } else if g == LOADED_IMAGE && h == PROGRAM {
            PROGRAM_IMAGE.get().cast()
        } else if g == SIMPLE_FS && h >= PART && h < PART + 0x100 {
            Box::leak(Box::new(Fs { p: SimpleFs { revision: h as u64, open_volume } })) as *mut Fs as *mut c_void
        } else if g == DEVICE_PATH && h >= PART && h < PART + 0x100 {
            // The disk's controller, the partition, the end.
            Box::leak([vec![1u8, 1, 6, 0, 0, 0x1d], hd_node(h - PART), end_node()].concat().into_boxed_slice()).as_mut_ptr().cast()
        } else {
            return (1 << 63) | 3;
        };
        unsafe { *p = made };
        0
    }

    fn image_of(device: Handle, file_path: *const u8) -> LoadedImage {
        LoadedImage {
            revision: 0,
            parent_handle: core::ptr::null_mut(),
            system_table: core::ptr::null_mut(),
            device_handle: device,
            file_path,
            reserved: core::ptr::null_mut(),
            load_options_size: 0,
            load_options: core::ptr::null(),
        }
    }

    // Device paths.
    /// A hard-drive node: GPT, the partition's number, a signature that names it.
    pub fn hd_node(part: usize) -> Vec<u8> {
        let mut n = vec![0u8; 42];
        n[..4].copy_from_slice(&[4, 1, 42, 0]);
        n[4..8].copy_from_slice(&(part as u32 + 1).to_le_bytes());
        (n[24], n[25]) = (0x5c, part as u8);
        (n[40], n[41]) = (2, 2);
        n
    }
    pub fn file_node(path: &str) -> Vec<u8> {
        let text: Vec<u8> = path.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        let len = 4 + text.len();
        [vec![4, 4, len as u8, (len >> 8) as u8], text].concat()
    }
    pub fn end_node() -> Vec<u8> {
        vec![0x7f, 0xff, 4, 0]
    }

    // The firmware's variables.
    pub unsafe extern "efiapi" fn get_variable(name: *const u16, g: *const Guid, _a: *mut u32, size: *mut usize, data: *mut c_void) -> Status {
        assert!(unsafe { *g } == GLOBAL_VARIABLE, "only the firmware's own variables are read");
        let name = unsafe { text_at(name) };
        let Some(v) = with(|m| m.vars.get(&name).cloned()) else { return NOT_FOUND };
        unsafe {
            if *size < v.len() {
                *size = v.len();
                return (1 << 63) | 5;
            }
            *size = v.len();
            std::ptr::copy_nonoverlapping(v.as_ptr(), data.cast::<u8>(), v.len());
        }
        0
    }
    pub unsafe extern "efiapi" fn set_variable(_n: *const u16, _g: *const Guid, _a: u32, _s: usize, _d: *const c_void) -> Status {
        with(|m| m.bad.push("a firmware variable was written".into()));
        (1 << 63) | 8
    }
    unsafe fn text_at(p: *const u16) -> String {
        let mut t = Vec::new();
        let mut p = p;
        unsafe {
            while *p != 0 {
                t.push(*p);
                p = p.add(1);
            }
        }
        String::from_utf16(&t).unwrap()
    }

    // Files: FAT does not tell capitals from small letters.
    #[repr(C)]
    struct Fs {
        p: SimpleFs,
    }
    #[repr(C)]
    struct Open {
        f: File,
        part: usize,
        name: Option<String>,
        /// A folder's next entry.
        next: usize,
    }
    fn file(part: usize, name: Option<String>) -> *mut File {
        let f = File { revision: 0, open, close, delete, read, write, get_position: 0, set_position: 0, get_info, set_info: 0, flush };
        (Box::leak(Box::new(Open { f, part, name, next: 0 })) as *mut Open).cast()
    }
    fn key_of(part: &Part, name: &str) -> Option<String> {
        part.files.keys().find(|k| k.eq_ignore_ascii_case(name)).cloned()
    }
    /// What a folder holds: its names, and whether each is a folder.
    fn children(part: &Part, dir: &str) -> Vec<(String, bool)> {
        let prefix = format!("{}\\", dir.to_ascii_lowercase());
        let mut list: Vec<(String, bool)> = vec![(".".into(), true), ("..".into(), true)];
        let mut keys: Vec<&String> = part.files.keys().collect();
        keys.sort();
        for k in keys {
            let Some(rest) = k.to_ascii_lowercase().starts_with(&prefix).then(|| &k[prefix.len()..]) else { continue };
            let (name, deeper) = match rest.find('\\') {
                Some(i) => (&rest[..i], true),
                None => (rest, false),
            };
            if !list.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
                list.push((name.to_string(), deeper));
            }
        }
        list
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
                    return Err(WRITE_PROTECTED);
                }
                if mode >> 63 == 1 && part.forgets {
                    return Ok(name.clone());
                }
                if mode >> 63 == 1 && key_of(part, &name).is_none() {
                    part.files.insert(name.clone(), vec![]);
                }
                key_of(part, &name).or_else(|| (children(part, &name).len() > 2).then(|| name.clone())).ok_or(NOT_FOUND)
            });
            let name = match there {
                Ok(name) => name,
                Err(status) => return status,
            };
            *f = file(part, Some(name));
        }
        0
    }
    unsafe extern "efiapi" fn close(_f: *mut File) -> Status {
        0
    }
    unsafe extern "efiapi" fn flush(f: *mut File) -> Status {
        let part = unsafe { (*f.cast::<Open>()).part };
        with(|m| m.parts[part].flush_fails)
    }
    unsafe extern "efiapi" fn delete(f: *mut File) -> Status {
        let o = unsafe { &*f.cast::<Open>() };
        with(|m| m.parts[o.part].files.remove(o.name.as_ref().unwrap()));
        0
    }
    unsafe extern "efiapi" fn read(f: *mut File, n: *mut usize, p: *mut c_void) -> Status {
        let o = unsafe { &mut *f.cast::<Open>() };
        let list = with(|m| children(&m.parts[o.part], o.name.as_ref().expect("a folder")));
        let Some((name, folder)) = list.get(o.next) else {
            unsafe { *n = 0 };
            return 0;
        };
        let text: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let need = 80 + 2 * text.len();
        unsafe {
            if *n < need {
                *n = need;
                return (1 << 63) | 5;
            }
            *n = need;
            let b = p.cast::<u8>();
            std::ptr::write_bytes(b, 0, need);
            b.cast::<u64>().write_unaligned(need as u64);
            b.add(72).cast::<u64>().write_unaligned(if *folder { 0x10 } else { 0x20 });
            for (i, c) in text.iter().enumerate() {
                b.add(80 + 2 * i).cast::<u16>().write_unaligned(*c);
            }
        }
        o.next += 1;
        0
    }
    unsafe extern "efiapi" fn write(f: *mut File, n: *mut usize, p: *const c_void) -> Status {
        let o = unsafe { &*f.cast::<Open>() };
        let fails = with(|m| m.parts[o.part].write_fails);
        if fails != 0 {
            unsafe { *n = 0 };
            return fails;
        }
        if with(|m| m.parts[o.part].forgets) {
            return 0;
        }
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
        let mut p = path.cast::<u8>();
        let (mut part, mut name) = (None, Vec::new());
        unsafe {
            // The partition's own path, the file, the end.
            loop {
                let (kind, sub) = (*p, *p.add(1));
                let len = usize::from(p.add(2).cast::<u16>().read_unaligned());
                match (kind, sub) {
                    (0x7f, 0xff) => break,
                    (4, 1) => {
                        assert_eq!(*p.add(24), 0x5c, "a partition of this PC");
                        part = Some(usize::from(*p.add(25)));
                    }
                    (4, 4) => {
                        assert!(part.is_some(), "the file after its partition");
                        name.extend((0..(len - 4) / 2).map(|i| p.add(4 + 2 * i).cast::<u16>().read_unaligned()).take_while(|&c| c != 0));
                    }
                    (1, 1) => {}
                    _ => panic!("a device path node {kind}/{sub}"),
                }
                p = p.add(len);
            }
        }
        let (part, name) = (part.expect("a partition"), String::from_utf16(&name).unwrap());
        let found = with(|m| key_of(&m.parts[part], &name).map(|k| m.parts[part].files[&k].clone()));
        match found {
            None => return NOT_FOUND,
            Some(bytes) if bytes == b"bad" => return (1 << 63) | 1,
            Some(_) => {}
        }
        with(|m| m.loaded = Some((part, name)));
        PROGRAM_IMAGE.set(Box::leak(Box::new(image_of((PART + part) as Handle, core::ptr::null()))));
        unsafe { *h = PROGRAM as Handle };
        0
    }
    /// As a firmware's screen driver: the mode, and the frame buffer where the PCI bus driver
    /// put the card's BAR at the start, which is all it knows.
    pub unsafe extern "efiapi" fn screen_set_mode(gop: *mut Gop, number: u32) -> Status {
        unsafe {
            let m = (*gop).mode;
            (*m).mode = number;
            (*m).frame_buffer_base = DRIVER_FRAME.get();
        }
        0
    }
    pub unsafe extern "efiapi" fn unload_image(_h: Handle) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn start_image(h: Handle, _n: *mut usize, _d: *mut *mut u16) -> Status {
        assert_eq!(h as usize, PROGRAM);
        calm("a system started");
        if with(|m| m.changes_mode) {
            let screen = SCREEN.get();
            assert_eq!(unsafe { ((*screen).set_mode.expect("a mode change"))(screen, 0) }, 0);
        }
        let frame = MODE.get();
        let image = unsafe { &*PROGRAM_IMAGE.get() };
        let options = if image.load_options.is_null() {
            vec![]
        } else {
            unsafe { std::slice::from_raw_parts(image.load_options.cast::<u8>(), image.load_options_size as usize) }.to_vec()
        };
        with(|m| {
            m.started = m.loaded.as_ref().map(|l| l.0);
            m.started_file = m.loaded.as_ref().map(|l| l.1.clone());
            m.started_options = options;
            m.big_when_started = m.bar1_size() > 256 << 20;
            let mut bad = Vec::new();
            let mut any_big = false;
            for (k, g) in m.gpus().iter().enumerate() {
                let f = &m.f[g.gpu];
                let big = m.bar1_size_of(g) > 256 << 20;
                any_big |= big;
                let (b, s) = (f.bar(g.bar()), m.bar1_size_of(g));
                let slot = m.f[g.slot].window();
                for &p in &g.ports()[1..] {
                    if big && m.f[p].window() != slot {
                        bad.push(format!("a bridge on the card passes {:x?} on, the slot {slot:x?}", m.f[p].window()));
                    }
                }
                // Every window of the card inside the slot's, none over another, all answering.
                let mut spans: Vec<Range> = vec![Range { base: b, limit: b + s - 1 }];
                for i in [Some(g.gpu), g.usb].into_iter().flatten() {
                    for &(off, size) in m.f[i].bars.iter().filter(|&&(off, _)| !(i == g.gpu && off == g.bar())) {
                        let at = m.f[i].bar(off);
                        if m.f[i].cfg[&off] & 8 != 0 {
                            spans.push(Range { base: at, limit: at + size - 1 });
                        }
                    }
                }
                for (i, r) in spans.iter().enumerate() {
                    if !slot.holds(r) || r.base % (r.limit - r.base + 1) != 0 {
                        bad.push(format!("the system gets {r:x?}, outside the slot's {slot:x?} or crooked"));
                    }
                    if spans[..i].iter().any(|o| o.meets(r)) {
                        bad.push(format!("the system gets two windows over each other at {r:x?}"));
                    }
                }
                if !f.on() {
                    bad.push("the system gets a card that does not answer".into());
                }
                if m.memory.get(&M::key(k, 0)) == Some(&MARK) {
                    bad.push("the mark is still on the first pixel".into());
                }
                if m.f[g.slot].cfg[&0x3c] & 1 << 19 == 0 && m.f[g.slot].cfg.get(&0x3000).is_some_and(|&v| v != 0) {
                    bad.push("the system gets a slot without the old VGA addresses".into());
                }
                if big {
                    if slot.base < FOUR_GB || slot.base < m.memory_end {
                        bad.push(format!("the window {slot:x?} lies in memory"));
                    }
                    for o in m.f.iter().enumerate().filter(|&(i, _)| i != g.gpu && !g.ports().contains(&i) && Some(i) != g.usb).map(|(_, o)| o) {
                        let mut taken: Vec<Range> = o.bars.iter().map(|&(off, z)| Range { base: o.bar(off), limit: o.bar(off) + z - 1 }).collect();
                        if o.cfg.get(&0xc).is_some_and(|h| h >> 16 & 0x7f == 1) && o.cfg[&0x24] & 1 == 1 {
                            taken.push(o.window());
                        }
                        if taken.iter().any(|t| t.base <= t.limit && t.meets(&slot)) {
                            bad.push(format!("the window {slot:x?} lies over another device, {:x?}", o.at));
                        }
                    }
                }
            }
            if any_big {
                if let Some(home) = m.screen_at {
                    let now = unsafe { (*frame).frame_buffer_base };
                    // A screen below 4 GB lies on the first card, which must take it along when it moves.
                    if m.reach(now).is_none() || now == home && home < FOUR_GB && m.big_when_started {
                        bad.push(format!("the system draws its start screen at {now:#x}, where nothing is"));
                    }
                }
                let saved = m.parts[m.own].files.get("\\scorpions-rebar.txt").map(|t| String::from_utf8_lossy(t).into_owned());
                if m.writes > 0 && !m.parts[m.own].read_only && m.parts[m.own].write_fails == 0 && !m.parts[m.own].forgets && !saved.is_some_and(|t| t.contains("step: the system is started")) {
                    bad.push("the report was not saved before the system started".into());
                }
            }
            m.bad.extend(bad);
        });
        if with(|m| m.comes_back) {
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
    pub unsafe extern "efiapi" fn text_test(_t: *mut TextOutput, _s: *const u16) -> Status {
        0
    }
    /// Text mode 0: 240 columns and 56 rows, as on a 1920 x 1080 screen.
    pub unsafe extern "efiapi" fn text_mode(_t: *mut TextOutput, mode: usize, cols: *mut usize, rows: *mut usize) -> Status {
        if mode != 0 {
            return UNSUPPORTED;
        }
        unsafe { (*cols, *rows) = (240, 56) };
        0
    }
    pub unsafe extern "efiapi" fn colour(_t: *mut TextOutput, _a: usize) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn clear(_t: *mut TextOutput) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn cursor(_t: *mut TextOutput, _on: u8) -> Status {
        0
    }
    pub unsafe extern "efiapi" fn cursor_at(_t: *mut TextOutput, col: usize, row: usize) -> Status {
        if col >= 240 || row >= 56 {
            with(|m| m.bad.push(format!("the cursor put outside the screen: {col}, {row}")));
        }
        0
    }
    #[allow(clippy::too_many_arguments)]
    pub unsafe extern "efiapi" fn screen_draw(_g: *mut Gop, _p: *mut u32, op: u32, _sx: usize, _sy: usize, x: usize, y: usize, w: usize, h: usize, _d: usize) -> Status {
        calm("drawn");
        with(|m| {
            if op != BUFFER_TO_VIDEO || x + w > 1920 || y + h > 1080 {
                m.bad.push(format!("drawn outside the screen: {x}, {y}, {w} x {h}"));
            }
            m.drawn += h;
        });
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

/// ACPI's tables, saying that configuration space is at `config` in memory: the firmware's list has
/// another table first, and so has ACPI's.
fn acpi(config: u64) -> &'static [ConfigurationTable] {
    fn keep(b: Vec<u8>) -> u64 {
        Box::leak(b.into_boxed_slice()).as_ptr() as u64
    }
    fn table(name: &[u8; 4], rest: &[u8]) -> u64 {
        let mut b = name.to_vec();
        b.extend((36 + rest.len() as u32).to_le_bytes());
        b.resize(36, 0);
        b.extend(rest);
        keep(b)
    }
    let mut mcfg = vec![0u8; 8];
    // Segment 1 first, which is not ours.
    for (base, segment) in [(0x9000_0000u64, 1u16), (config, 0)] {
        mcfg.extend(base.to_le_bytes());
        mcfg.extend(segment.to_le_bytes());
        mcfg.extend([0, 0xff, 0, 0, 0, 0]);
    }
    let list: Vec<u8> = [table(b"FACP", &[0; 40]), table(b"MCFG", &mcfg)].iter().flat_map(|a| a.to_le_bytes()).collect();
    let mut root = b"RSD PTR ".to_vec();
    root.resize(24, 0);
    root.extend(table(b"XSDT", &list).to_le_bytes());
    root.resize(36, 0);
    let entries = [(SIMPLE_FS, 0), (ACPI, keep(root))].map(|(guid, at)| ConfigurationTable { guid, at: at as *const _ });
    Box::leak(Box::new(entries))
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
            DRIVER_FRAME.set(m.screen_at.unwrap_or(0));
            SCREEN.set(Box::leak(Box::new(Gop { query_mode: 0, set_mode: Some(screen_set_mode), blt: m.logo.then_some(screen_draw as Blt), mode })));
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
                (&raw mut (*run).get_variable).write(get_variable);
                (&raw mut (*run).set_variable).write(set_variable);
                (&raw mut (*run).reset_system).write(reset);
            }
            let tables = with(|m| m.config.map_or(&[][..], acpi));
            let vendor: &[u16] = Box::leak("Simulated".encode_utf16().chain([0]).collect::<Vec<_>>().into_boxed_slice());
            let st = SystemTable {
                hdr: head(),
                firmware_vendor: vendor.as_ptr(),
                firmware_revision: 1,
                console_in_handle: std::ptr::null_mut(),
                con_in: Box::leak(Box::new(TextInput { reset: text_reset, read_key_stroke: read_key, wait_for_key: std::ptr::null_mut() })),
                console_out_handle: std::ptr::null_mut(),
                con_out: Box::leak(Box::new(TextOutput {
                    reset: out_reset,
                    output_string: print,
                    test_string: text_test,
                    query_mode: text_mode,
                    set_mode: 0,
                    set_attribute: colour,
                    clear_screen: clear,
                    set_cursor_position: cursor_at,
                    enable_cursor: cursor,
                    mode: Box::leak(Box::new(TextMode { max_mode: 1, mode: 0, attribute: 7, cursor_column: 0, cursor_row: 0, cursor_visible: 1 })),
                })),
                std_err_handle: std::ptr::null_mut(),
                std_err: std::ptr::null_mut(),
                runtime: run,
                boot,
                tables: tables.len(),
                table: tables.as_ptr(),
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

/// RTX 30 and newer: device id, name, memory in MB, the biggest size its capability lists
/// (`1 MB << top`), where that capability is. Where it is differs between chips; the program follows
/// the list of capabilities, so the place does not matter, and the simulated cards have two.
const NATIVE: [(u32, &str, u64, u32, u32); 25] = [
    (0x2204, "RTX 3090", 24576, 15, 0xbb0),
    (0x2206, "RTX 3080", 10240, 14, 0xbb0),
    (0x2208, "RTX 3080 Ti", 12288, 14, 0xbb0),
    (0x2230, "RTX A6000", 49152, 16, 0xbb0),
    (0x2414, "RTX 3060 Ti (GA103)", 8192, 13, 0xbb0),
    (0x2484, "RTX 3070", 8192, 13, 0xbb0),
    (0x2486, "RTX 3060 Ti", 8192, 13, 0xbb0),
    (0x2503, "RTX 3060", 12288, 14, 0xbb0),
    (0x2507, "RTX 3050", 8192, 13, 0xbb0),
    (0x2582, "RTX 3050 (GA107)", 8192, 13, 0xbb0),
    (0x2684, "RTX 4090", 24576, 15, 0xbb0),
    (0x2704, "RTX 4080", 16384, 14, 0xbb0),
    (0x2782, "RTX 4070 Ti", 12288, 14, 0xbb0),
    (0x2786, "RTX 4070", 12288, 14, 0xbb0),
    (0x2803, "RTX 4060 Ti", 8192, 13, 0xbb0),
    (0x2805, "RTX 4060 Ti 16 GB", 16384, 14, 0xbb0),
    (0x2882, "RTX 4060", 8192, 13, 0xbb0),
    (0x28a0, "RTX 4060 laptop", 8192, 13, 0xbb0),
    (0x2b85, "RTX 5090", 32768, 15, 0x134),
    (0x2c02, "RTX 5080", 16384, 14, 0x134),
    (0x2c05, "RTX 5070 Ti", 16384, 14, 0x134),
    (0x2d04, "RTX 5060 Ti", 16384, 14, 0x134),
    (0x2d05, "RTX 5060", 8192, 13, 0x134),
    (0x2d83, "RTX 5050", 8192, 13, 0x134),
    (0x2f04, "RTX 5070", 12288, 14, 0x134),
];

const WINDOWS_FILE: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";
const OWN_FILE: &str = "\\EFI\\BOOT\\BOOTX64.EFI";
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
    for (o, v) in [(0x100, 0x1_0002), (0x600, 0x9001_000b), (0x604, 0x0241_0001), (0x60c, 0x1801), (0x610, 0x1001), (0xbb0, 0x1_0015), (0xbc0, 0x801)] {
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
            Part { files: HashMap::from([(OWN_FILE.to_string(), vec![1])]), label: "SCORPION", mb: 1000, ..Part::default() },
            Part { files: HashMap::from([(WINDOWS_FILE.to_string(), vec![1])]), label: "SYSTEM", mb: 100, ..Part::default() },
        ],
        own_file: OWN_FILE.into(),
        tpl: 4,
        memory: HashMap::from([(0, 0x0011_2233)]),
        ..M::default()
    }
}

fn mine() -> (u32, &'static str, u64, bool) {
    CARDS[7]
}

/// The same PC with an RTX 30 or newer card: no USB controller, no size register, its capability
/// in a list of three.
fn native_pc(board: Board, card: (u32, &str, u64, u32, u32)) -> M {
    let (id, name, mb, top, at) = card;
    let mut m = pc(board, (id, name, mb, false));
    let g = m.gpu;
    newer(&mut m.f[g], at);
    (m.native, m.rebar_at) = (Some(top), at);
    m
}

/// A Turing card's registers made those of a newer card: no size register, its capability at `at`
/// in a list of three.
fn newer(f: &mut Fun, at: u32) {
    for o in [0x600, 0x604, 0x60c, 0x610, 0xbb0, 0xbc0] {
        f.cfg.remove(&o);
    }
    let mid = 0x250;
    f.cfg.insert(0x100, mid << 20 | 0x1_0002);
    f.cfg.insert(mid, at << 20 | 0x1_0004);
    f.cfg.insert(at, 0x1_0015);
    // Entries for BAR0 (16 MB; three entries), BAR1 (256 MB; its sizes are the model's), BAR3 (32 MB).
    f.cfg.insert(at + 4, 1 << 8);
    f.cfg.insert(at + 8, 4 << 8 | 3 << 5);
    f.cfg.insert(at + 0x10, 8 << 8 | 1);
    f.cfg.insert(at + 0x14, 1 << 9);
    f.cfg.insert(at + 0x18, 5 << 8 | 3);
}

fn rtx_3080() -> (u32, &'static str, u64, u32, u32) {
    NATIVE[1]
}

/// AMD's cards: device id, name, memory in MB, the biggest size its capability lists
/// (`1 MB << top`), the size it gets in MB: 2 GB where AMD's Windows driver breaks with 4.
type Amd = (u32, &'static str, u64, u32, u64);
const AMD: [Amd; 22] = [
    (0x67df, "RX 580", 8192, 13, 8192),
    (0x67df, "RX 570 4 GB", 4096, 12, 2048),
    (0x67df, "RX 580 3 GB", 3072, 12, 2048),
    (0x6fdf, "RX 580 2048SP", 8192, 13, 8192),
    (0x67ef, "RX 460", 2048, 11, 2048),
    (0x67ff, "RX 560", 4096, 12, 2048),
    (0x699f, "RX 550", 2048, 11, 2048),
    (0x687f, "RX Vega 56", 8192, 13, 8192),
    (0x66af, "Radeon VII", 16384, 14, 16384),
    (0x731f, "RX 5700 XT", 8192, 13, 8192),
    (0x731f, "RX 5600 XT", 6144, 13, 8192),
    (0x7340, "RX 5500 XT", 4096, 12, 4096),
    (0x73bf, "RX 6800 XT", 16384, 14, 16384),
    (0x73df, "RX 6700 XT", 12288, 14, 16384),
    (0x73ff, "RX 6600", 8192, 13, 8192),
    (0x743f, "RX 6400", 4096, 12, 4096),
    (0x744c, "RX 7900 XTX", 24576, 15, 32768),
    (0x747e, "RX 7800 XT", 16384, 14, 16384),
    (0x7480, "RX 7600", 8192, 13, 8192),
    (0x73f0, "RX 7600M XT", 8192, 13, 8192),
    (0x7550, "RX 9070 XT", 16384, 14, 16384),
    (0x7590, "RX 9060 XT", 8192, 13, 8192),
];

/// The card at function `gpu` (its sound right behind it) in the slot `slot` made an AMD card, with
/// its own two bridges from Vega on: then the card's buses are `bus` to `bus + 2`.
fn amd(m: &mut M, gpu: usize, slot: usize, card: Amd, bus: usize) -> Radeon {
    let (id, ..) = card;
    let polaris = (0x6700..0x6860).contains(&id) || id == 0x6fdf || id == 0x699f;
    let (at, class) = (m.f[gpu].at, m.f[gpu].cfg[&8] >> 8);
    let home = m.f[gpu].bar(0x14);
    let limit = home + (258 << 20) - 1;
    // Its registers lie where the NVIDIA card's were.
    let registers = m.f[gpu].cfg[&0x10];
    let on = if polaris { at } else { (bus + 2, 0, 0) };
    let mut g = fun(on, id << 16 | 0x1002, class);
    g.cfg.insert(4, 0x0010_0007);
    bits64(&mut g, 0x10, home, 256 << 20);
    bits64(&mut g, 0x18, home + (256 << 20), 2 << 20);
    g.cfg.insert(0x20, 0xe001);
    g.bars.push((0x20, 0x100));
    g.cfg.insert(0x24, registers);
    g.bars.push((0x24, 0x4_0000));
    // Its capability third in the list; one entry on Polaris, two on the others (BAR0, BAR2).
    let entries = if polaris { 1 } else { 2 };
    for (o, v) in [(0x100, 0x1501_000b), (0x150, 0x2002_0001), (0x200, 0x2701_0015), (0x208, 8 << 8 | entries << 5), (0x270, 0x1_0019)] {
        g.cfg.insert(o, v);
    }
    if entries == 2 {
        g.cfg.insert(0x20c, 0x1ff << 5);
        g.cfg.insert(0x210, 1 << 8 | 2);
    }
    m.f[gpu] = g;
    let sound = m.f[gpu + 1].cfg[&0x10];
    m.f[gpu + 1] = fun((on.0, 0, 1), 0xaaf0_1002, 0x040300);
    m.f[gpu + 1].cfg.insert(0x10, sound | 4);
    m.f[gpu + 1].cfg.insert(0x14, 0);
    m.f[gpu + 1].bars.push((0x10, 0x4000));
    let window = |f: &mut Fun| {
        let w = bridge(f.at, f.cfg[&0], 0, Some((home, limit)));
        for o in [0x24, 0x28, 0x2c] {
            f.cfg.insert(o, w.cfg[&o]);
        }
    };
    window(&mut m.f[slot]);
    let mut r = Radeon { memory_at: if polaris { 0x5428 } else { 0x378c }, ..Radeon::default() };
    if !polaris {
        let ids = match id {
            0x687f => (0x1470_1022, 0x1471_1022),
            0x66af => (0x14a0_1002, 0x14a1_1002),
            _ => (0x1478_1002, 0x1479_1002),
        };
        m.f[slot].cfg.insert(0x18, (bus as u32 + 2) << 16 | (bus as u32) << 8);
        let vga = m.f[slot].cfg[&0x3c];
        let mut up = bridge((bus, 0, 0), ids.0, bus as u32 + 1, Some((home, limit)));
        up.cfg.insert(0x18, (bus as u32 + 2) << 16 | (bus as u32 + 1) << 8 | bus as u32);
        // Registers of its own, below 4 GB.
        up.cfg.insert(0x10, registers + (8 << 20));
        up.bars.push((0x10, 0x4000));
        let mut down = bridge((bus + 1, 0, 0), ids.1, bus as u32 + 2, Some((home, limit)));
        for b in [&mut up, &mut down] {
            b.cfg.insert(0x3c, vga);
        }
        m.f.extend([up, down]);
        (r.up, r.down) = (Some(m.f.len() - 2), Some(m.f.len() - 1));
        // From Navi 21 on, a USB controller: its window is below 4 GB and stays.
        if id >= 0x73a0 {
            let mut u = fun((on.0, 0, 2), 0x73a4_1002, 0x0c0330);
            u.cfg.insert(0x10, registers + (9 << 20) + 4);
            u.cfg.insert(0x14, 0);
            u.bars.push((0x10, 1 << 20));
            m.f.push(u);
        }
    }
    r
}

/// The same PC with an AMD card.
fn amd_pc(board: Board, card: Amd) -> M {
    let (id, name, mb, top, _) = card;
    let mut m = pc(board, (id, name, mb, false));
    let (g, s) = (m.gpu, m.slot);
    (m.radeon, m.native, m.rebar_at) = (Some(amd(&mut m, g, s, card, 0x10)), Some(top), 0x200);
    // No old CSM screen in another BAR here.
    if board == Board::RyzenLow {
        m.screen_at = Some(m.f[g].bar(0x10));
    }
    m
}

/// The Intel H61 board (Core i7-3770, 36 address bits, 16 GB) on which ReBarLab gave an RX 570 its
/// window, with the addresses of its published report. The firmware does not show registers from 0x100
/// on. There Windows takes 0x41f000000-0x81effffff alone.
fn h61() -> M {
    let mut m = amd_pc(Board::IntelOld, AMD[1]);
    let (home, end) = (0x8_0000_0000u64, 0x4_1f00_0000u64);
    let mut host = fun((0, 0, 0), 0x0150_8086, 0x060000);
    host.cfg.insert(0xa8, end as u32 | 1);
    host.cfg.insert(0xac, (end >> 32) as u32);
    let mut gpu = m.f[m.gpu].clone();
    gpu.bars.clear();
    bits64(&mut gpu, 0x10, home, 256 << 20);
    bits64(&mut gpu, 0x18, home + (256 << 20), 2 << 20);
    gpu.bars.extend([(0x20, 0x100), (0x24, 0x4_0000)]);
    let sound = m.f[m.gpu + 1].clone();
    let with = |at, id, class, bar: u64, size| {
        let mut f = fun(at, id, class);
        bits64(&mut f, 0x10, bar, size);
        f
    };
    m.f = vec![
        host,
        bridge((0, 1, 0), 0x0151_8086, 1, Some((home, 0x8_101f_ffff))),
        gpu,
        sound,
        with((0, 0x1b, 0), 0x1c20_8086, 0x040300, 0x8_1ef0_0000, 0x4000),
        bridge((0, 0x1c, 3), 0x1c16_8086, 3, Some((0x8_1040_0000, 0x8_104f_ffff))),
        with((3, 0, 0), 0x8168_10ec, 0x020000, 0x8_1040_0000, 0x4000),
        bridge((0, 0x1c, 5), 0x1c1a_8086, 4, Some((0x8_1030_0000, 0x8_103f_ffff))),
        with((4, 0, 0), 0x8136_10ec, 0x020000, 0x8_1030_0000, 0x4000),
        with((0, 0x1f, 3), 0x1c22_8086, 0x0c0500, 0x8_1ef0_5000, 0x1000),
    ];
    (m.slot, m.gpu) = (1, 2);
    m.roots = [(home, 0x8_104f_ffff), (0x8_1ef0_0000, 0x8_1ef0_5fff)].map(|(base, limit)| crate::pc::Range { base, limit }).to_vec();
    m.memory_end = end;
    m.screen_at = Some(home);
    (m.refuses_far, m.config) = (true, Some(0xf800_0000));
    m
}

/// The same PC with a second card in a second slot wired to the processor, as boards with two x8
/// slots have it, the firmware's windows over both; only the first card's slot passes the old VGA
/// addresses on.
fn two_pc(board: Board, first: (u32, &str, u64, bool), second: (u32, &str, u64, bool)) -> M {
    let mut m = pc(board, first);
    let (id, _, mb, usb) = second;
    let b2: u64 = match board {
        Board::RyzenLow => 0xb000_0000,
        Board::RyzenHigh => 0x7f_c000_0000,
        Board::Ryzen7000 => 0xf8_4000_0000,
        Board::Intel | Board::IntelLaptop => 0x60_4000_0000,
        Board::IntelOld => 0xc_4000_0000,
    };
    let bus = m.f[m.gpu].at.0 + 1;
    let (b, d, f) = m.f[m.slot].at;
    let class = m.f[m.gpu].cfg[&8] >> 8;
    let mut gpu = fun((bus, 0, 0), id << 16 | 0x10de, class);
    gpu.cfg.insert(4, 0x0010_0007);
    gpu.cfg.insert(0x10, 0xfa00_0000);
    gpu.bars.push((0x10, 16 << 20));
    bits64(&mut gpu, 0x14, b2, 256 << 20);
    bits64(&mut gpu, 0x1c, b2 + (256 << 20), 32 << 20);
    for (o, v) in [(0x100, 0x1_0002), (0x600, 0x9001_000b), (0x604, 0x0241_0001), (0x60c, 0x1801), (0x610, 0x1001), (0xbb0, 0x1_0015), (0xbc0, 0x801)] {
        gpu.cfg.insert(o, v);
    }
    let mut audio = fun((bus, 0, 1), 0x10f8_10de, 0x040300);
    audio.cfg.insert(0x10, 0xfc0c_0000);
    audio.bars.push((0x10, 0x4000));
    let top = b2 + (256 << 20) + (32 << 20);
    let limit = top + (if usb { 2 << 20 } else { 0 }) - 1;
    let mut slot = bridge((b, d, f + 1), m.f[m.slot].cfg[&0] + (1 << 16), bus as u32, Some((b2, limit)));
    slot.cfg.insert(0x3c, 0x0000_01ff);
    m.f.extend([slot, gpu, audio]);
    let n = m.f.len();
    let mut at_usb = None;
    if usb {
        let mut u = fun((bus, 0, 2), 0x1ad8_10de, 0x0c0330);
        bits64(&mut u, 0x10, top, 0x4_0000);
        bits64(&mut u, 0x1c, top + 0x4_0000, 0x1_0000);
        m.f.push(u);
        at_usb = Some(n);
    }
    m.more.push(Gpu { gpu: n - 2, slot: n - 3, usb: at_usb, card_mb: mb, ..Gpu::default() });
    m.memory.insert(M::key(1, 0), 0x0044_5566);
    if b2 >= 1 << 32 {
        let r = &mut m.roots[0];
        (r.base, r.limit) = (r.base.min(b2), r.limit.max(limit));
    } else {
        // AMD's routing below 4 GB starts at the second card.
        m.fabric.insert(0x200, 0xb000);
    }
    m
}

/// A family's name, as the screen shows it.
fn family(id: u32) -> &'static str {
    crate::card::family(0x10de, id as u16).unwrap().name
}

/// The report the program saved on its stick.
fn report(m: &M) -> String {
    String::from_utf8_lossy(&m.parts[0].files[REPORT_FILE]).into_owned()
}

/// Linux's start files, as a distribution puts them in its folder.
fn linux(m: &mut M, part: usize, folder: &str, files: &[&str]) {
    for f in files {
        m.parts[part].files.insert(format!("\\EFI\\{folder}\\{f}"), vec![1]);
    }
}

/// An EFI_LOAD_OPTION: on or off, its name, its device path, what the firmware hands on.
fn load_option(on: bool, name: &str, path: &[Vec<u8>], data: &[u8]) -> Vec<u8> {
    let path: Vec<u8> = path.concat();
    let mut v = vec![];
    v.extend(u32::from(on).to_le_bytes());
    v.extend((path.len() as u16).to_le_bytes());
    v.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    v.extend(path);
    v.extend(data);
    v
}

/// The firmware's entries, in its order.
fn entries(m: &mut M, list: &[(u16, Vec<u8>)]) {
    m.vars.insert("BootOrder".into(), list.iter().flat_map(|(n, _)| n.to_le_bytes()).collect());
    for (n, v) in list {
        if !v.is_empty() {
            m.vars.insert(format!("Boot{n:04X}"), v.clone());
        }
    }
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Everything is as it was: registers, card memory, the screen's address.
fn untouched(before: &M, after: &M, frame: u64) {
    assert_eq!(before.f, after.f, "a register differs");
    assert_eq!(before.memory, after.memory, "card memory differs");
    assert_eq!(frame, before.screen_at.unwrap_or(0), "the screen's address differs");
}

/// The screen's text on one line: the program breaks lines between words, 50 columns wide.
fn shown(m: &M) -> String {
    m.text.replace(" \n", " ").replace('\n', " ")
}

fn clean(m: &M) {
    assert!(m.bad.is_empty(), "{:#?}\n{}", m.bad, m.text);
}

/// Each slot's window only ever opened over a part of its old place or its new one.
fn steps_stay_inside(before: &M, after: &M) {
    for &(slot, r) in &after.opened {
        let (old, new) = (before.f[slot].window(), after.f[slot].window());
        assert!(old.holds(&r) || new.holds(&r), "a step opened {r:x?}; old {old:x?}, new {new:x?}");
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
            assert_eq!(after.f[after.gpu].cfg[&0xbc0] >> 8 & 0x3f, after.bar1_size().trailing_zeros() - 20);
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
        ("Windows comes back", |m| m.comes_back = true, "Windows did not start"),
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
            assert!(shown(&after).contains(says), "{board:?}, {name}:\n{}", after.text);
            assert!(after.waiting, "{board:?}, {name}: it waits for a key, so that the text can be read");
            untouched(&before, &after, frame);
            assert!(after.parts[0].files.contains_key(FAILED_FILE), "{board:?}, {name}: the next start must know");
        }
    }
}

#[test]
fn a_register_that_does_not_go_back_restarts_the_pc() {
    let mut m = pc(Board::RyzenLow, mine());
    (m.stuck, m.comes_back) = (true, true);
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.reset && shown(&after).contains("The PC restarts"), "{}", after.text);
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
    let ways: [(&str, Change, &str); 15] = [
        ("a GTX 1080", |m| set(m, 0, 0x1b80_10de), "not from a series this program knows"),
        ("an H100 without a screen", |m| set(m, 0, 0x2331_10de), "not from a series this program knows"),
        ("AMD graphics inside the processor", |m| set(m, 0, 0x1638_1002), "not from a series this program knows"),
        ("an R9 380", |m| set(m, 0, 0x6939_1002), "not from a series this program knows"),
        ("an Intel card", |m| set(m, 0, 0x56a0_8086), "no NVIDIA or AMD graphics card"),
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
        assert!(shown(&after).contains(says), "{name}:\n{}", after.text);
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
        let m = M { tpl: 4, started: None, loaded: None, usb_let_go: 0, gone: vec![], writes: 0, text: String::new(), opened: vec![], keys: VecDeque::new(), ..m };
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains("Resizable BAR is on already"), "{board:?}: {}", after.text);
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
fn a_stick_that_cannot_be_written_still_works_and_the_screen_says_so() {
    type Change = fn(&mut Part);
    let ways: [(Change, &str); 7] = [
        (|p| p.forgets = true, "NOT saved: the BIOS said it was saved, but the file is not there."),
        (|p| p.read_only = true, "NOT saved: the BIOS can only read this drive, not write to it (status 0x8000000000000008)"),
        (|p| p.write_fails = ACCESS_DENIED, "NOT saved: the BIOS can only read this drive"),
        (|p| p.write_fails = VOLUME_FULL, "NOT saved: the drive is full"),
        (|p| p.write_fails = DEVICE_ERROR, "NOT saved: the drive has an error"),
        (|p| p.write_fails = (1 << 63) | 9, "NOT saved: the file was not written whole (status 0x8000000000000009)"),
        (|p| p.flush_fails = (1 << 63) | 9, "NOT saved: the file did not reach the drive (status 0x8000000000000009)"),
    ];
    for (change, says) in ways {
        for key in [None, Some('r'), Some('n')] {
            let mut m = pc(Board::Intel, mine());
            change(&mut m.parts[0]);
            m.keys.extend(key.map(|k| (3, k)));
            let (_, after, _) = boot(m);
            clean(&after);
            let text = shown(&after);
            assert_eq!(text.contains(says), key != Some('n'), "{key:?}, {says}:\n{}", after.text);
            assert!(!text.contains("The report is \\scorpions-rebar.txt"), "{key:?}, {says}:\n{}", after.text);
            assert_eq!(text.contains("formatted as FAT32"), key != Some('n'));
            assert_eq!(text.contains("in 5 seconds"), key.is_none());
            assert_eq!((after.big_when_started, after.waiting), (key.is_none(), key == Some('r')), "{key:?}, {says}");
        }
    }
}

#[test]
fn a_failed_start_that_cannot_be_noted_is_said_on_the_screen() {
    for read_only in [false, true] {
        let mut m = pc(Board::RyzenLow, mine());
        m.comes_back = true;
        m.parts[0].read_only = read_only;
        let (before, after, frame) = boot(m);
        clean(&after);
        untouched(&before, &after, frame);
        let text = shown(&after);
        assert!(text.contains("Windows did not start") && after.waiting, "{}", after.text);
        assert_eq!(text.contains("The report was NOT saved"), read_only, "{}", after.text);
        assert_eq!(text.contains("take the stick out first"), read_only, "{}", after.text);
        assert_eq!(text.contains("The report is \\scorpions-rebar.txt"), !read_only, "{}", after.text);
    }
}

#[test]
fn the_report_says_which_drive_it_is_on() {
    let mut m = pc(Board::RyzenLow, mine());
    m.keys.push_back((3, 'r'));
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("The report is \\scorpions-rebar.txt on the drive this program was started from (1000 MB SCORPION)."), "{}", after.text);
    assert!(after.parts[0].files.contains_key(REPORT_FILE));
}

#[test]
fn windows_is_found_and_chosen() {
    // None that starts through UEFI.
    let mut m = pc(Board::RyzenLow, mine());
    m.parts[1].files.clear();
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("No Windows or Linux that starts through UEFI") && after.waiting);
    assert!(shown(&after).contains("see \"Windows installed the old way\""));
    assert_eq!(after.writes, 0);
    untouched(&before, &after, frame);
    // Windows installed the old way, with its UEFI start files put on this program's stick.
    let mut m = pc(Board::RyzenLow, mine());
    m.parts[1].files.clear();
    m.parts[0].files.insert(WINDOWS_FILE.into(), vec![1]);
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!(after.started, Some(0));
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
    assert!(shown(&after).contains("2  Windows, 100 MB SYSTEM"), "{}", after.text);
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

// RTX 30 and newer.

#[test]
fn every_newer_card_on_every_board_gets_its_window() {
    for board in BOARDS {
        for card in NATIVE {
            let (before, after, _) = boot(native_pc(board, card));
            let name = format!("{board:?}, {}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
            // 36 address bits are 64 GB for everything: a 48 GB card's 16 GB at least have no room.
            if board == Board::IntelOld && card.2 > 32768 {
                assert!(shown(&after).contains("no free place") && after.writes == 0, "{name}\n{}", after.text);
                continue;
            }
            assert!(shown(&after).contains(&format!("Card: {}", family(card.0))), "{name}\n{}", after.text);
            let got = after.bar1_size() >> 20;
            let want = card.2.next_power_of_two();
            if board == Board::IntelOld && want > 8192 {
                assert!(got >= want / 4, "{name}: {got} MB");
            } else {
                assert_eq!(got, want, "{name}\n{}", after.text);
            }
            // Nothing of Turing's: no size register, no USB controller let go of.
            assert!(!after.f[after.gpu].cfg.contains_key(&0x610) && after.usb_let_go == 0, "{name}");
            steps_stay_inside(&before, &after);
        }
    }
}

#[test]
fn a_newer_card_gets_only_a_size_it_lists() {
    // 12 GB, but the card lists 8 GB at most: 8 GB.
    let (_, after, _) = boot(native_pc(Board::RyzenLow, (0x2503, "RTX 3060", 12288, 13, 0xbb0)));
    clean(&after);
    assert_eq!(after.bar1_size(), 8 << 30, "{}", after.text);
    // 8 GB, and it lists up to 64 GB: 8 GB, the first that holds all of it.
    let (_, after, _) = boot(native_pc(Board::RyzenLow, (0x2882, "RTX 4060", 8192, 16, 0xbb0)));
    clean(&after);
    assert_eq!(after.bar1_size(), 8 << 30, "{}", after.text);
    // The memory register makes no sense: the biggest it lists.
    let mut m = native_pc(Board::Intel, (0x2b85, "RTX 5090", 32768, 15, 0x134));
    m.register_lies = true;
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!(after.bar1_size(), 32 << 30, "{}", after.text);
}

#[test]
fn a_newer_card_without_big_sizes_is_left_alone() {
    // An early RTX 3080 whose firmware came before Resizable BAR: 256 MB at most.
    for board in BOARDS {
        let (before, after, frame) = boot(native_pc(board, (0x2206, "RTX 3080", 10240, 8, 0xbb0)));
        assert!(after.bad.is_empty(), "{board:?}: {:#?}", after.bad);
        assert!(shown(&after).contains(crate::card::SMALL), "{board:?}:\n{}", after.text);
        assert!(after.parts[0].files[REPORT_FILE].windows(crate::card::SMALL.len()).any(|w| w == crate::card::SMALL.as_bytes()));
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_newer_card_without_the_capability_is_left_alone() {
    let mut m = native_pc(Board::RyzenHigh, rtx_3080());
    let g = m.gpu;
    m.f[g].cfg.insert(0x250, 0x1_0004);
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("no Resizable BAR entry for its big window"), "{}", after.text);
    assert_eq!((after.writes, after.started), (0, Some(1)));
    untouched(&before, &after, frame);
}

#[test]
fn a_newer_card_whose_board_gave_the_window_already_is_left_alone() {
    for board in BOARDS {
        let (_, m, frame) = boot(native_pc(board, rtx_3080()));
        let mut m = M { tpl: 4, started: None, loaded: None, writes: 0, text: String::new(), opened: vec![], keys: VecDeque::new(), ..m };
        m.screen_at = m.screen_at.map(|_| frame);
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains("Resizable BAR is on already"), "{board:?}: {}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_newer_card_that_fails_puts_everything_back() {
    for board in BOARDS {
        for dead in [false, true] {
            // With the card above 4 GB already a dead address cannot be told from its own.
            if dead && board != Board::RyzenLow {
                continue;
            }
            let mut m = native_pc(board, NATIVE[18]);
            (m.dead, m.comes_back) = (dead, !dead);
            let (before, after, frame) = boot(m);
            assert!(after.bad.is_empty(), "{board:?}: {:#?}\n{}", after.bad, after.text);
            let says = if dead { "did not answer at the new address" } else { "Windows did not start" };
            assert!(shown(&after).contains(says) && shown(&after).contains("Everything was put back"), "{board:?}:\n{}", after.text);
            untouched(&before, &after, frame);
            assert!(after.parts[0].files.contains_key(FAILED_FILE));
        }
    }
}

#[test]
fn a_newer_card_changes_nothing_for_normal_and_the_report() {
    for key in ['n', 'r'] {
        let (before, after, frame) = boot(M { keys: VecDeque::from([(3, key)]), ..native_pc(Board::Intel, NATIVE[10]) });
        clean(&after);
        assert_eq!(after.writes, 0);
        untouched(&before, &after, frame);
        assert_eq!(after.started, (key == 'n').then_some(1));
    }
}

// Windows and Linux.

#[test]
fn linux_alone_starts_with_the_window() {
    for (folder, files, title) in [
        ("ubuntu", &["shimx64.efi", "grubx64.efi", "grub.cfg"][..], "ubuntu"),
        ("arch", &["grubx64.efi"][..], "arch"),
        ("systemd", &["systemd-bootx64.efi"][..], "systemd-boot"),
    ] {
        for native in [false, true] {
            let mut m = if native { native_pc(Board::RyzenHigh, rtx_3080()) } else { pc(Board::RyzenHigh, mine()) };
            m.parts[1].files.clear();
            m.parts[1].label = "";
            linux(&mut m, 1, folder, files);
            let (_, after, _) = boot(m);
            clean(&after);
            assert!(after.big_when_started, "{folder}:\n{}", after.text);
            assert_eq!(after.started_file.as_deref(), Some(format!("\\EFI\\{folder}\\{}", files[0]).as_str()));
            assert!(shown(&after).contains(&format!("ENTER  {title} with the big window")), "{}", after.text);
            assert!(shown(&after).contains(&format!("Starting {title} with the window")), "{}", after.text);
            let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
            assert!(report.contains(&format!("found: \\EFI\\{folder}\\{}", files[0])) && report.contains("(Linux)"), "{report}");
        }
    }
}

#[test]
fn windows_and_linux_side_by_side_ask_which_one() {
    for apart in [false, true] {
        let mut m = pc(Board::Intel, mine());
        if apart {
            m.parts.push(Part { label: "", mb: 512, ..Part::default() });
        }
        let at = m.parts.len() - 1;
        linux(&mut m, at, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
        // No key: the first, Windows, after both waits.
        let (_, after, _) = boot(m.clone());
        clean(&after);
        assert!(shown(&after).contains("This PC can start: Windows, ubuntu.") && shown(&after).contains("Which one?"), "{}", after.text);
        assert_eq!((after.started, after.big_when_started), (Some(1), true));
        // ENTER, then 2: ubuntu with the window.
        let (_, after, _) = boot(M { keys: VecDeque::from([(3, '\r'), (3, '2')]), ..m.clone() });
        clean(&after);
        assert_eq!((after.started, after.started_file.as_deref(), after.big_when_started), (Some(at), Some("\\EFI\\ubuntu\\shimx64.efi"), true));
        // N, then 2: ubuntu as always.
        let (before, after, frame) = boot(M { keys: VecDeque::from([(3, 'n'), (3, '2')]), ..m.clone() });
        clean(&after);
        assert_eq!((after.started, after.writes), (Some(at), 0));
        assert!(shown(&after).contains("Starting ubuntu as always"), "{}", after.text);
        untouched(&before, &after, frame);
        // R: both in the report, nothing started.
        let (before, after, frame) = boot(M { keys: VecDeque::from([(3, 'r')]), ..m });
        clean(&after);
        untouched(&before, &after, frame);
        let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
        assert!(report.contains("systems to start: 2") && report.contains("bootmgfw.efi") && report.contains("shimx64.efi"), "{report}");
        assert_eq!(after.started, None);
    }
}

#[test]
fn the_firmwares_own_boot_order_is_followed() {
    let mut m = pc(Board::RyzenLow, mine());
    m.parts[1].label = "ESP";
    linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
    m.parts[1].files.insert(OWN_FILE.into(), vec![1]);
    m.parts.push(Part { label: "BOOT", mb: 1024, ..Part::default() });
    m.parts[2].files.insert("\\vmlinuz-linux".into(), vec![1]);
    let windows_data = b"WINDOWS\0\x01\0\0\0\x88\0\0\0x".to_vec();
    let arch_data = utf16("root=UUID=0a1b rw initrd=\\initramfs-linux.img");
    let file = |part: usize, path: &str| vec![hd_node(part), file_node(path), end_node()];
    entries(&mut m, &[
        // The stick's own entry, as some firmwares make one: no file named.
        (0x0005, load_option(true, "UEFI: USB stick", &[vec![1, 1, 6, 0, 0, 0x14], hd_node(0), end_node()], &[])),
        (0x0003, load_option(true, "ubuntu", &file(1, "\\EFI\\ubuntu\\shimx64.efi"), &[])),
        (0x0000, load_option(true, "Scorpion's Rebar", &file(0, OWN_FILE), &[])),
        (0x0001, load_option(true, "Windows Boot Manager", &file(1, WINDOWS_FILE), &windows_data)),
        (0x0004, load_option(false, "old fedora", &file(1, "\\EFI\\fedora\\shimx64.efi"), &[])),
        (0x0006, load_option(true, "debian", &file(1, "\\EFI\\debian\\shimx64.efi"), &[])),
        (0x0007, load_option(true, "Arch Linux", &file(2, "\\vmlinuz-linux"), &arch_data)),
        (0x0002, load_option(true, "elsewhere", &file(7, "\\EFI\\x\\grubx64.efi"), &[])),
        (0x0009, load_option(true, "UEFI OS", &file(1, "\\EFI\\BOOT\\BOOTX64.EFI"), &[])),
        (0x000a, load_option(true, "UEFI Shell", &[vec![4, 7, 20, 0], vec![0; 16], end_node()], &[])),
        (0x0008, vec![]),
    ]);
    // No key: the firmware's first, ubuntu, with nothing handed on.
    let (_, after, _) = boot(m.clone());
    clean(&after);
    assert_eq!((after.started_file.as_deref(), after.big_when_started), (Some("\\EFI\\ubuntu\\shimx64.efi"), true), "{}", after.text);
    assert!(after.started_options.is_empty());
    assert!(shown(&after).contains("This PC can start: ubuntu, Windows, Arch Linux."), "{}", after.text);
    let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
    for line in [
        "BootOrder: 0005 0003 0000 0001 0004 0006 0007 0002 0009 000A 0008",
        "Boot0005 \"UEFI: USB stick\": names no file",
        "Boot0003 \"ubuntu\" \\EFI\\ubuntu\\shimx64.efi: taken",
        "Boot0000 \"Scorpion's Rebar\" \\EFI\\BOOT\\BOOTX64.EFI: this program itself",
        "Boot0001 \"Windows Boot Manager\" \\EFI\\Microsoft\\Boot\\bootmgfw.efi: taken",
        "Boot0004 \"old fedora\" \\EFI\\fedora\\shimx64.efi: turned off",
        "Boot0006 \"debian\" \\EFI\\debian\\shimx64.efi: its file is not there",
        "Boot0007 \"Arch Linux\" \\vmlinuz-linux: taken",
        "Boot0002 \"elsewhere\" \\EFI\\x\\grubx64.efi: on a disk the firmware does not show",
        "Boot0009 \"UEFI OS\" \\EFI\\BOOT\\BOOTX64.EFI: taken",
        "Boot000A \"UEFI Shell\": names no file",
        "left out: \"UEFI OS\" \\EFI\\BOOT\\BOOTX64.EFI, a copy of the system beside it",
        "Boot0008: not readable",
        "systems to start: 3",
        "  1  ubuntu (Linux): \\EFI\\ubuntu\\shimx64.efi, 100 MB ESP, Boot0003\r\n",
        "  2  Windows Boot Manager (Windows): \\EFI\\Microsoft\\Boot\\bootmgfw.efi, 100 MB ESP, Boot0001, 17 bytes of options",
        "  3  Arch Linux (Linux): \\vmlinuz-linux, 1024 MB BOOT, Boot0007, 92 bytes of options",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    // ENTER, 3: Arch, with the kernel's command line from its entry.
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, '\r'), (3, '3')]), ..m.clone() });
    clean(&after);
    assert_eq!((after.started, after.started_file.as_deref(), after.big_when_started), (Some(2), Some("\\vmlinuz-linux"), true));
    assert_eq!(after.started_options, arch_data);
    // N, 2: Windows as always, with what the firmware hands it.
    let (before, after, frame) = boot(M { keys: VecDeque::from([(3, 'N'), (3, '2')]), ..m });
    clean(&after);
    assert_eq!((after.started_file.as_deref(), after.writes), (Some(WINDOWS_FILE), 0));
    assert_eq!(after.started_options, windows_data);
    untouched(&before, &after, frame);
}

#[test]
fn a_disks_own_fallback_program_stands_only_where_nothing_else_does() {
    let mut m = pc(Board::Intel, mine());
    m.parts[1].files.insert(OWN_FILE.into(), vec![1]);
    m.parts.push(Part { label: "OTHER", mb: 300, ..Part::default() });
    m.parts[2].files.insert(OWN_FILE.into(), vec![1]);
    let file = |part: usize| vec![hd_node(part), file_node("\\EFI\\Boot\\bootx64.efi"), end_node()];
    entries(&mut m, &[(1, load_option(true, "UEFI OS", &file(1), &[])), (2, load_option(true, "UEFI OS 2", &file(2), &[]))]);
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, 'r')]), ..m });
    clean(&after);
    let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
    assert!(report.contains("systems to start: 2") && report.contains("1  UEFI OS 2 (Other)") && report.contains("2  Windows (Windows)"), "{report}");
    assert!(shown(&after).contains("This PC can start: UEFI OS 2, Windows."), "{}", after.text);
}

#[test]
fn a_linux_that_fails_leaves_everything_as_it_was() {
    // Its start program does not load: nothing is changed.
    let mut m = native_pc(Board::RyzenHigh, rtx_3080());
    m.parts[1].files.clear();
    linux(&mut m, 1, "fedora", &["shimx64.efi"]);
    m.parts[1].files.insert("\\EFI\\fedora\\shimx64.efi".into(), b"bad".to_vec());
    let (before, after, frame) = boot(m.clone());
    clean(&after);
    assert!(shown(&after).contains("fedora was not started: its start program did not load. Nothing was changed."), "{}", after.text);
    assert!(after.waiting);
    assert_eq!(after.writes, 0);
    untouched(&before, &after, frame);
    // It comes back: all of it is put back, and the next start waits for a key.
    m.parts[1].files.insert("\\EFI\\fedora\\shimx64.efi".into(), vec![1]);
    m.comes_back = true;
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("It did not work: Linux did not start. Everything was put back."), "{}", after.text);
    untouched(&before, &after, frame);
    assert!(after.parts[0].files.contains_key(FAILED_FILE));
}

#[test]
fn neither_windows_nor_linux_changes_nothing() {
    for key in ['\r', 'n', 'r'] {
        let mut m = native_pc(Board::Intel, rtx_3080());
        m.parts[1].files.clear();
        m.parts[1].files.insert("\\EFI\\tools\\memtest.efi".into(), vec![1]);
        m.keys.push_back((3, key));
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains("No Windows or Linux that starts through UEFI was found on this PC."), "{}", after.text);
        assert_eq!((after.writes, after.started), (0, None));
        assert!(after.waiting || key == 'r' && shown(&after).contains("Nothing was changed"), "{key:?}:\n{}", after.text);
        untouched(&before, &after, frame);
    }
}

// RTX 20 and GTX 16 with Linux.

#[test]
fn every_rtx_20_and_gtx_16_card_on_every_board_starts_linux_with_the_window() {
    for board in BOARDS {
        for card in CARDS {
            let mut m = pc(board, card);
            m.parts[1].files.clear();
            linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
            // GRUB sets its own screen mode before it starts Linux.
            m.changes_mode = true;
            let (before, after, frame) = boot(m);
            let name = format!("{board:?}, {}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started_file.as_deref(), Some("\\EFI\\ubuntu\\shimx64.efi"), "{name}\n{}", after.text);
            assert!(after.big_when_started, "{name}\n{}", after.text);
            assert_eq!(after.f[after.gpu].cfg[&0x610] >> 11 & 1, 1, "{name}: the size register is not armed");
            let (got, want) = (after.bar1_size() >> 20, card.2.next_power_of_two());
            assert!(got == want || board == Board::IntelOld && want > 8192 && got >= want / 4, "{name}: {got} MB");
            // A screen on the processor (the laptop's) does not move, and is not watched.
            if let Some(home) = before.screen_at {
                assert_ne!(frame, home, "{name}: Linux would draw at the card's old address");
                assert!(!after.own_mode_change, "{name}: the screen's mode change was not watched");
            }
            assert!(shown(&after).contains("Starting ubuntu with the window"), "{name}\n{}", after.text);
        }
    }
}

#[test]
fn a_mode_change_by_the_start_program_keeps_the_screen_on_the_card() {
    for board in [Board::RyzenLow, Board::Intel] {
        // Without a mode change and with one, the start program finds the screen at the same place.
        let (_, after, plain) = boot(pc(board, mine()));
        clean(&after);
        let (before, after, frame) = boot(M { changes_mode: true, ..pc(board, mine()) });
        clean(&after);
        assert_eq!(frame, plain, "{board:?}");
        assert_ne!(frame, before.screen_at.unwrap(), "{board:?}");
        // It comes back: the screen is at home again, and its mode change is the firmware's own.
        let mut m = pc(board, mine());
        m.parts[1].files.clear();
        linux(&mut m, 1, "fedora", &["shimx64.efi", "grubx64.efi"]);
        (m.changes_mode, m.comes_back) = (true, true);
        let (before, after, frame) = boot(m);
        clean(&after);
        untouched(&before, &after, frame);
        assert!(after.own_mode_change, "{board:?}");
        let failed = String::from_utf8_lossy(&after.parts[0].files[FAILED_FILE]).into_owned();
        assert!(failed.contains("Linux did not start: status 0xe; screen mode changes meanwhile: 1"), "{failed}");
    }
}

/// A Linux live stick, as the firmware sees it: its fallback program, which is shim or systemd-boot,
/// and what lies beside it.
fn live_stick(m: &mut M, label: &'static str, beside: &str) -> usize {
    m.parts.push(Part { label, mb: 5, ..Part::default() });
    let at = m.parts.len() - 1;
    for f in [OWN_FILE, beside] {
        m.parts[at].files.insert(f.into(), vec![1]);
    }
    at
}

#[test]
fn a_linux_live_stick_beside_windows_starts_with_the_window() {
    // Ubuntu's and Fedora's (shim, then GRUB), Arch's (systemd-boot).
    for (label, beside) in [("", "\\EFI\\BOOT\\grubx64.efi"), ("FEDORA", "\\EFI\\BOOT\\grub.cfg"), ("ARCH_202612", "\\loader\\loader.conf")] {
        let mut m = pc(Board::RyzenLow, mine());
        let at = live_stick(&mut m, label, beside);
        // The firmware's entries: Windows, and the stick with no file named, as many firmwares make it.
        entries(&mut m, &[
            (0, load_option(true, "Windows Boot Manager", &[hd_node(1), file_node(WINDOWS_FILE), end_node()], &[])),
            (3, load_option(true, "UEFI: USB stick, Partition 2", &[vec![1, 1, 6, 0, 0, 0x14], hd_node(at), end_node()], &[])),
        ]);
        // ENTER, then 2: Linux from the stick, with the window; GRUB changes the screen's mode.
        let (before, after, frame) = boot(M { keys: VecDeque::from([(3, '\r'), (3, '2')]), changes_mode: true, ..m.clone() });
        clean(&after);
        assert!(shown(&after).contains("This PC can start: Windows, Linux."), "{}", after.text);
        assert_eq!((after.started, after.started_file.as_deref(), after.big_when_started), (Some(at), Some(OWN_FILE), true), "{}", after.text);
        assert_ne!(frame, before.screen_at.unwrap());
        let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
        let place = if label.is_empty() { "5 MB".to_string() } else { format!("5 MB {label}") };
        for line in ["Boot0003 \"UEFI: USB stick, Partition 2\": names no file", "found: \\EFI\\BOOT\\BOOTX64.EFI", &format!("  2  Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI, {place}\r\n")] {
            assert!(report.contains(line), "{line}\n{report}");
        }
        // No key: Windows, the firmware's first.
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!((after.started_file.as_deref(), after.big_when_started), (Some(WINDOWS_FILE), true));
    }
}

#[test]
fn a_linux_live_stick_alone_starts_with_the_window() {
    let mut m = pc(Board::Intel, mine());
    m.parts[1].files.clear();
    let at = live_stick(&mut m, "", "\\EFI\\BOOT\\mmx64.efi");
    let (_, after, _) = boot(M { changes_mode: true, ..m });
    clean(&after);
    assert!(shown(&after).contains("ENTER  Linux with the big window"), "{}", after.text);
    assert_eq!((after.started, after.started_file.as_deref(), after.big_when_started), (Some(at), Some(OWN_FILE), true));
}

#[test]
fn a_fallback_program_counts_as_linux_only_with_linux_beside_it() {
    let mut m = pc(Board::Intel, mine());
    // A Windows setup stick: its fallback program and Windows' files, no Linux. Left out.
    m.parts.push(Part { label: "CCCOMA_X64FRE", mb: 6000, ..Part::default() });
    m.parts[2].files.insert(OWN_FILE.into(), vec![1]);
    m.parts[2].files.insert("\\EFI\\Microsoft\\Boot\\BCD".into(), vec![1]);
    // A Linux stick that the firmware's entry names with its file: Linux, by what lies beside it.
    let at = live_stick(&mut m, "", "\\EFI\\BOOT\\mmx64.efi");
    entries(&mut m, &[(1, load_option(true, "UEFI: Stick", &[hd_node(at), file_node(OWN_FILE), end_node()], &[]))]);
    let (before, after, frame) = boot(M { keys: VecDeque::from([(3, 'r')]), ..m });
    clean(&after);
    untouched(&before, &after, frame);
    let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
    for line in [
        "Boot0001 \"UEFI: Stick\" \\EFI\\BOOT\\BOOTX64.EFI: taken",
        "left out: \\EFI\\BOOT\\BOOTX64.EFI, neither Windows' nor Linux's",
        "systems to start: 2",
        "  1  UEFI: Stick (Linux): \\EFI\\BOOT\\BOOTX64.EFI, 5 MB, Boot0001\r\n",
        "  2  Windows (Windows): \\EFI\\Microsoft\\Boot\\bootmgfw.efi, 100 MB SYSTEM\r\n",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    assert!(shown(&after).contains("This PC can start: UEFI: Stick, Windows."), "{}", after.text);
}

// Secure Boot: started through shim.

/// The stick as it is for Secure Boot: shim as its fallback program, shim's key manager beside it,
/// this program as `grubx64.efi`. shim hands this program its own LoadedImage, with this program's
/// path in it.
fn shim_stick(m: &mut M) {
    m.own_file = "\\EFI\\BOOT\\grubx64.efi".into();
    for f in [OWN_FILE, "\\EFI\\BOOT\\grubx64.efi", "\\EFI\\BOOT\\mmx64.efi"] {
        m.parts[m.own].files.insert(f.into(), vec![1]);
    }
}

#[test]
fn started_through_shim_its_own_stick_is_not_taken_for_linux() {
    let mut m = pc(Board::RyzenLow, mine());
    shim_stick(&mut m);
    m.vars.insert("SecureBoot".into(), vec![1]);
    entries(&mut m, &[
        (0, load_option(true, "UEFI: USB stick", &[hd_node(0), file_node(OWN_FILE), end_node()], &[])),
        (1, load_option(true, "Windows Boot Manager", &[hd_node(1), file_node(WINDOWS_FILE), end_node()], &[])),
    ]);
    let (_, after, _) = boot(m.clone());
    clean(&after);
    assert!(shown(&after).contains("ENTER  Windows with the big window"), "{}", after.text);
    assert_eq!((after.started_file.as_deref(), after.big_when_started), (Some(WINDOWS_FILE), true));
    let report = String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).into_owned();
    for line in ["Secure Boot: on", "this program: \\EFI\\BOOT\\grubx64.efi", "Boot0000 \"UEFI: USB stick\" \\EFI\\BOOT\\BOOTX64.EFI: this program itself", "systems to start: 1"] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    // A Linux live stick beside it is found; this program's stick still is not.
    let at = live_stick(&mut m, "", "\\EFI\\BOOT\\grubx64.efi");
    m.vars.insert("SecureBoot".into(), vec![0]);
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, '\r'), (3, '2')]), ..m.clone() });
    clean(&after);
    assert!(shown(&after).contains("This PC can start: Windows, Linux."), "{}", after.text);
    assert_eq!((after.started, after.started_file.as_deref(), after.big_when_started), (Some(at), Some(OWN_FILE), true));
    assert!(String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).contains("Secure Boot: off"));
    m.vars.remove("SecureBoot");
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, 'r')]), ..m });
    assert!(String::from_utf8_lossy(&after.parts[0].files[REPORT_FILE]).contains("Secure Boot: not reported"));
}

#[test]
fn the_program_says_what_shim_asks_of_it() {
    let rows: Vec<Vec<&str>> = crate::SBAT_TEXT.lines().map(|l| l.split(',').collect()).collect();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.len() == 6), "{rows:?}");
    assert_eq!(rows[0][..2], ["sbat", "1"]);
    assert_eq!(rows[1][..2], ["scorpions-rebar", "1"]);
    assert_eq!(rows[1][4], env!("CARGO_PKG_VERSION"));
    assert!(crate::SBAT_TEXT.is_ascii() && crate::SBAT_TEXT.ends_with('\n'));
    assert_eq!(crate::bytes::<4>("sbat,"), *b"sbat");
}

#[test]
fn the_newer_families_are_known_and_others_are_not() {
    use crate::card::Kind;
    let family = |id| crate::card::family(0x10de, id);
    for (id, kind) in [(0x1e89, Kind::Strap), (0x2187, Kind::Strap), (0x2204, Kind::Native), (0x2460, Kind::Native), (0x25ac, Kind::Native), (0x2685, Kind::Native), (0x28e1, Kind::Native), (0x2bb1, Kind::Native), (0x2c59, Kind::Native), (0x2d98, Kind::Native), (0x2f58, Kind::Native)] {
        assert_eq!(family(id).map(|f| f.kind), Some(kind), "{id:#x}");
    }
    // Pascal, data-centre chips, sound functions, Rubin.
    for id in [0x1b80, 0x20b0, 0x2331, 0x228b, 0x22e8, 0x2901, 0x2e12, 0x2f80, 0x3040] {
        assert!(family(id).is_none(), "{id:#x}");
    }
    use crate::card::memory_mb_of;
    assert_eq!(memory_mb_of(10240), Some(10 << 30));
    for v in [0, 512, 0xbadf_5040, 0xffff_ffff] {
        assert_eq!(memory_mb_of(v), None, "{v:#x}");
    }
}

#[test]
fn the_logo_goes_top_left_and_the_text_in_the_middle() {
    use crate::logo::{Layout, layout};
    let l = |logo, link, text| Layout { logo, link, text };
    // A third of the screen high, the page under it; the text 50 columns wide, a third down.
    assert_eq!(layout(Some((1920, 1080)), 240, 56), l(Some((24, 24, 360)), (8, 21), (95, 18, 50)));
    assert_eq!(layout(Some((2560, 1440)), 320, 75), l(Some((24, 24, 480)), (16, 27), (135, 25, 50)));
    assert_eq!(layout(Some((3840, 2160)), 480, 113), l(Some((24, 24, 720)), (31, 40), (215, 37, 50)));
    assert_eq!(layout(Some((1024, 768)), 128, 40), l(Some((24, 24, 256)), (2, 15), (39, 13, 50)));
    // 80 x 25 characters in the middle of 1920 x 1080: the logo is outside them, the page is not.
    assert_eq!(layout(Some((1920, 1080)), 80, 25), l(Some((24, 24, 360)), (0, 0), (15, 2, 50)));
    // No logo: too few rows where the characters cover it; no screen to draw on; too narrow.
    assert_eq!(layout(Some((1920, 1080)), 240, 25), l(None, (0, 0), (95, 2, 50)));
    assert_eq!(layout(None, 240, 56), l(None, (0, 0), (95, 18, 50)));
    assert_eq!(layout(Some((800, 600)), 100, 31), l(None, (0, 0), (25, 10, 50)));
    assert_eq!(layout(Some((640, 480)), 40, 25), l(None, (0, 0), (0, 2, 39)));
}

#[test]
fn the_logo_unpacks_and_scales() {
    use crate::logo::{row, unpack};
    let logo = include_bytes!("logo.bin");
    let (w, h, n) = (usize::from(u16::from_le_bytes([logo[0], logo[1]])), usize::from(u16::from_le_bytes([logo[2], logo[3]])), usize::from(logo[4]));
    assert_eq!((w, h), (1440, 1440));
    let mut colours = [0u32; 256];
    for (c, [r, g, b]) in colours.iter_mut().zip(logo[5..5 + 3 * n].as_chunks::<3>().0) {
        *c = (u32::from(*r) << 16) | (u32::from(*g) << 8) | u32::from(*b);
    }
    let mut pixels = vec![0u8; w * h];
    assert!(unpack(&logo[5 + 3 * n..], &mut pixels));
    assert!(!unpack(&logo[5 + 3 * n..logo.len() - 1], &mut pixels), "cut short");
    assert!(!unpack(&logo[5 + 3 * n..], &mut pixels[1..]), "too long");
    // The corners are black exactly, so that no square shows on the black screen; the middle is not.
    for size in [480, 1080, 1440, 2160] {
        let mut out = vec![1u32; size];
        for y in [0, size / 2, size - 1] {
            row(&pixels, w, h, &colours, size, y, &mut out);
            assert_eq!((out[0], out[size - 1]), (0, 0), "{size}, row {y}");
            if y == size / 2 {
                assert!(out.iter().any(|&p| p >> 16 & 0xff > 0x80), "{size}: no red in the middle");
            }
        }
    }
    // At its own size the pixels are its colours.
    let mut out = vec![0u32; w];
    row(&pixels, w, h, &colours, w, 700, &mut out);
    assert!(out.iter().zip(&pixels[700 * w..701 * w]).all(|(&p, &i)| p == colours[usize::from(i)]));
}

#[test]
fn the_logo_is_drawn_and_windows_starts_as_before() {
    let mut m = pc(Board::RyzenLow, mine());
    m.logo = true;
    let (before, after, _) = boot(m);
    clean(&after);
    assert_eq!(after.drawn, 360);
    assert_eq!(after.started, Some(1));
    assert!(after.text.starts_with("github.com/Wallsy19/scorpions-rebar\n"), "{}", after.text);
    // The text keeps to its 50 columns (the countdown writes over its own line).
    for line in after.text.lines().filter(|l| !l.contains("Without a key")) {
        assert!(line.chars().count() <= 50, "{line:?}");
    }
    steps_stay_inside(&before, &after);
}

#[test]
fn two_cards_on_every_board_both_get_their_window() {
    // An RTX 2060 twice; an RTX 2070 beside a GTX 1660; an RTX 2080 Ti beside a GTX 1650 without a
    // USB controller.
    let pairs = [(mine(), mine()), (CARDS[9], CARDS[21]), (CARDS[1], CARDS[16])];
    for board in BOARDS {
        for (a, b) in pairs {
            let (before, after, _) = boot(two_pc(board, a, b));
            let name = format!("{board:?}, {} and {}", a.1, b.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
            for (g, card) in after.gpus().iter().zip([a, b]) {
                let got = after.bar1_size_of(g) >> 20;
                let want = card.2.next_power_of_two();
                // 36 address bits are 64 GB for everything: two windows there may be smaller.
                if board == Board::IntelOld {
                    assert!(got >= want / 4 && got > 256, "{name}: {} gets {got} MB\n{}", card.1, report(&after));
                } else {
                    assert_eq!(got, want, "{name}: {}\n{}", card.1, report(&after));
                }
            }
            let (one, two) = (after.f[after.slot].window(), after.f[after.more[0].slot].window());
            assert!(!one.meets(&two), "{name}: {one:x?} and {two:x?}");
            steps_stay_inside(&before, &after);
            assert!(shown(&after).contains(&format!("Card: {}", family(a.0))) && shown(&after).contains(&format!("Card: {}", family(b.0))), "{name}\n{}", after.text);
        }
    }
}

#[test]
fn a_turing_card_and_a_newer_one_both_get_their_window() {
    let (id, name, mb, top, at) = rtx_3080();
    for board in BOARDS {
        let mut m = two_pc(board, mine(), (id, name, mb, false));
        let g = m.more[0].gpu;
        newer(&mut m.f[g], at);
        (m.more[0].native, m.more[0].rebar_at) = (Some(top), at);
        let (before, after, _) = boot(m);
        assert!(after.bad.is_empty(), "{board:?}: {:#?}\n{}", after.bad, after.text);
        assert_eq!(after.started, Some(1), "{board:?}\n{}", after.text);
        let sizes: Vec<u64> = after.gpus().iter().map(|g| after.bar1_size_of(g) >> 30).collect();
        if board == Board::IntelOld {
            assert!(sizes[0] >= 2 && sizes[1] >= 4, "{board:?}: {sizes:?}");
        } else {
            assert_eq!(sizes, [8, 16], "{board:?}\n{}", report(&after));
        }
        assert!(!after.f[g].cfg.contains_key(&0x610));
        steps_stay_inside(&before, &after);
    }
}

#[test]
fn when_the_second_card_fails_both_are_put_back() {
    type Change = fn(&mut M);
    let ways: [(&str, Change, &str); 4] = [
        ("the second card lists no bigger size", |m| m.more[0].no_size = true, "does not offer that size"),
        ("the second card's new address is dead", |m| m.more[0].dead = true, "did not answer at the new address"),
        ("a USB driver holds on", |m| m.holds_on = true, "did not let go"),
        ("Windows comes back", |m| m.comes_back = true, "Windows did not start"),
    ];
    for board in BOARDS {
        for (name, change, says) in ways {
            // With the card above 4 GB already a dead address cannot be told from its own.
            if name.contains("dead") && board != Board::RyzenLow {
                continue;
            }
            let mut m = two_pc(board, mine(), mine());
            change(&mut m);
            let (before, after, frame) = boot(m);
            assert!(after.bad.is_empty(), "{board:?}, {name}: {:#?}\n{}", after.bad, after.text);
            assert!(shown(&after).contains(says), "{board:?}, {name}:\n{}", after.text);
            assert!(after.waiting, "{board:?}, {name}: it waits for a key");
            untouched(&before, &after, frame);
            assert!(after.parts[0].files.contains_key(FAILED_FILE), "{board:?}, {name}");
            if name.starts_with("the second") {
                // The first card had its window when the second failed.
                assert!(report(&after).contains("card 1: the slot's window ends at"), "{board:?}, {name}\n{}", report(&after));
            }
        }
    }
}

#[test]
fn a_card_that_cannot_get_a_window_is_left_alone_and_the_other_gets_its_own() {
    for board in BOARDS {
        for which in [0, 1] {
            let mut m = two_pc(board, mine(), mine());
            let g = m.gpus()[which].gpu;
            // Its size register in use, as another tool may leave it.
            m.f[g].cfg.insert(0x610, 0x1a81);
            let (before, after, _) = boot(m);
            assert!(after.bad.is_empty(), "{board:?}, {which}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{board:?}, {which}\n{}", after.text);
            let (alone, other) = (after.gpus()[which], after.gpus()[1 - which]);
            for i in [Some(alone.gpu), Some(alone.slot), alone.usb].into_iter().flatten() {
                assert_eq!(before.f[i], after.f[i], "{board:?}, {which}: the card left alone was changed");
            }
            assert_eq!(after.bar1_size_of(&other) >> 20, 8192, "{board:?}, {which}");
            assert!(shown(&after).contains("left alone, the card's size register is already in use"), "{board:?}, {which}\n{}", after.text);
        }
    }
}

#[test]
fn a_screen_on_the_second_card_moves_with_it() {
    for board in [Board::RyzenHigh, Board::Ryzen7000, Board::Intel, Board::IntelOld] {
        let mut m = two_pc(board, mine(), mine());
        let g = m.more[0].gpu;
        m.screen_at = Some(m.f[g].bar(0x14));
        let (_, after, frame) = boot(m);
        assert!(after.bad.is_empty(), "{board:?}: {:#?}\n{}", after.bad, after.text);
        assert_eq!(after.started, Some(1));
        assert_eq!(frame, after.f[g].bar(0x14), "{board:?}");
    }
}

// AMD.

fn amd_name(id: u32) -> &'static str {
    crate::card::family(0x1002, id as u16).unwrap().name
}

#[test]
fn every_amd_card_on_every_board_gets_its_window() {
    for board in BOARDS {
        for card in AMD {
            let (before, after, frame) = boot(amd_pc(board, card));
            let name = format!("{board:?}, {}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
            assert!(shown(&after).contains(&format!("Card: {}, {} MB", amd_name(card.0), card.2)), "{name}\n{}", after.text);
            let (got, want) = (after.bar1_size() >> 20, card.4);
            // 36 address bits are 64 GB for everything.
            if board == Board::IntelOld && want > 8192 {
                assert!(got >= want / 4, "{name}: {got} MB\n{}", report(&after));
            } else {
                assert_eq!(got, want, "{name}\n{}", report(&after));
            }
            assert!(!after.f[after.gpu].cfg.contains_key(&0x610) && after.usb_let_go == 0, "{name}");
            if board != Board::IntelLaptop {
                assert_eq!(frame, after.f[after.gpu].bar(0x10), "{name}: the screen's address");
            }
            // Only the older ones need a setting in Windows, and the screen says so.
            assert_eq!(shown(&after).contains("only after a setting in Windows"), card.0 < 0x7000, "{name}\n{}", after.text);
            steps_stay_inside(&before, &after);
        }
    }
}

#[test]
fn an_amd_card_gets_only_a_size_it_lists() {
    // Some RX 5600 XT list 1 GB at most, though they have 6: 1 GB on every board, as with more they do
    // not wake from sleep; also when it does not say its memory. The screen and the report say why.
    let why = "does not wake from sleep";
    for board in BOARDS {
        for lies in [false, true] {
            let mut m = amd_pc(board, (0x731f, "RX 5600 XT", 6144, 10, 0));
            m.register_lies = lies;
            let (_, after, _) = boot(m);
            clean(&after);
            assert_eq!(after.bar1_size(), 1 << 30, "{board:?}: {}", after.text);
            assert!(shown(&after).contains(why) && report(&after).contains(why), "{board:?}: {}", after.text);
        }
    }
    // One that lists all of its sizes gets them, and so does its sister, the RX 5700 XT.
    for card in [AMD[9], AMD[10]] {
        let (_, after, _) = boot(amd_pc(Board::RyzenHigh, card));
        clean(&after);
        assert!(after.bar1_size() == 8 << 30 && !shown(&after).contains(why), "{}: {}", card.1, after.text);
    }
    // It does not say its memory: the biggest it lists, but not 4 GB on an RX 500.
    for (card, gb) in [(AMD[0], 8), (AMD[1], 2), (AMD[11], 4), (AMD[16], 32)] {
        let mut m = amd_pc(Board::Intel, card);
        m.register_lies = true;
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!(after.bar1_size(), gb << 30, "{}: {}", card.1, after.text);
    }
    // Garbage in the upper half of an RX 500's register, as Linux knows it.
    let mut m = amd_pc(Board::Intel, AMD[0]);
    m.radeon.as_mut().unwrap().says = Some(0x1f03_2000);
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("8192 MB of memory") && after.bar1_size() == 8 << 30, "{}", after.text);
    // No size above 256 MB, or no capability: left alone.
    let mut m = amd_pc(Board::Intel, AMD[14]);
    m.native = Some(8);
    let mut none = amd_pc(Board::Intel, AMD[14]);
    let g = none.gpu;
    none.f[g].cfg.insert(0x150, 0x2_0001);
    for (m, says) in [(m, crate::card::SMALL), (none, "no Resizable BAR entry for its big window")] {
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains(says), "{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
}

#[test]
fn an_amd_card_that_fails_puts_everything_back() {
    // An RX 580 right in the slot, an RX 6800 XT behind its own two bridges.
    for board in BOARDS {
        for card in [AMD[0], AMD[12]] {
            for dead in [false, true] {
                // With the card above 4 GB already a dead address cannot be told from its own.
                if dead && board != Board::RyzenLow {
                    continue;
                }
                let mut m = amd_pc(board, card);
                (m.dead, m.comes_back) = (dead, !dead);
                let (before, after, frame) = boot(m);
                let name = format!("{board:?}, {}", card.1);
                assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
                let says = if dead { "did not answer at the new address" } else { "Windows did not start" };
                assert!(shown(&after).contains(says) && shown(&after).contains("Everything was put back"), "{name}:\n{}", after.text);
                assert!(!after.opened.is_empty(), "{name}: nothing was tried");
                untouched(&before, &after, frame);
                assert!(after.parts[0].files.contains_key(FAILED_FILE));
            }
        }
    }
}

#[test]
fn an_amd_cards_usb_controller_in_the_window_moves_with_it() {
    // Its driver is asked to let go first; the VGA setting of all three bridges stays as it was.
    for board in BOARDS {
        for fails in [false, true] {
            let mut m = amd_pc(board, AMD[12]);
            let at = m.f[m.gpu].bar(0x18) + (2 << 20);
            let usb = m.f.iter().position(|f| f.cfg[&0] == 0x73a4_1002).unwrap();
            m.f[usb].bars.clear();
            bits64(&mut m.f[usb], 0x10, at, 1 << 20);
            let limit = at + (1 << 20) - 1;
            let ports = m.gpus()[0].ports();
            for &p in &ports {
                let v = m.f[p].cfg[&0x24] & 0xffff | limit as u32 & 0xfff0_0000 | 0x1_0000;
                m.f[p].cfg.insert(0x24, v);
            }
            (m.usb, m.comes_back) = (Some(usb), fails);
            let (before, after, frame) = boot(m);
            assert!(after.bad.is_empty(), "{board:?}: {:#?}\n{}", after.bad, after.text);
            assert_eq!((after.usb_let_go, after.started), (1, Some(1)), "{board:?}\n{}", after.text);
            for &p in &ports {
                assert_eq!(after.f[p].cfg[&0x3c], before.f[p].cfg[&0x3c], "{board:?}: a bridge's control register");
            }
            if fails {
                untouched(&before, &after, frame);
            } else {
                assert!(after.big_when_started && after.f[usb].bar(0x10) != at, "{board:?}\n{}", after.text);
            }
        }
    }
}

#[test]
fn an_amd_card_changes_nothing_for_normal_and_the_report() {
    for card in [AMD[1], AMD[14]] {
        for key in ['n', 'r'] {
            let (before, after, frame) = boot(M { keys: VecDeque::from([(3, key)]), ..amd_pc(Board::RyzenHigh, card) });
            clean(&after);
            assert_eq!(after.writes, 0);
            untouched(&before, &after, frame);
            assert_eq!(after.started, (key == 'n').then_some(1));
        }
    }
}

#[test]
fn an_amd_card_whose_board_gave_the_window_already_is_left_alone() {
    for board in BOARDS {
        for card in [AMD[0], AMD[1], AMD[13]] {
            let (_, m, frame) = boot(amd_pc(board, card));
            let mut m = M { tpl: 4, started: None, loaded: None, writes: 0, text: String::new(), opened: vec![], keys: VecDeque::new(), ..m };
            m.screen_at = m.screen_at.map(|_| frame);
            let (before, after, frame) = boot(m);
            clean(&after);
            assert!(shown(&after).contains("Resizable BAR is on already"), "{board:?}, {}: {}", card.1, after.text);
            assert_eq!((after.writes, after.started), (0, Some(1)));
            untouched(&before, &after, frame);
        }
    }
}

#[test]
fn only_the_bridges_known_to_be_on_the_card_count() {
    type Change = fn(&mut M);
    let ways: [(&str, Change, &str); 7] = [
        ("a bridge on the card with its window elsewhere", |m| {
            let down = m.radeon.unwrap().down.unwrap();
            let (at, id) = (m.f[down].at, m.f[down].cfg[&0]);
            m.f[down] = bridge(at, id, at.0 as u32 + 1, Some((0x7f_d000_0000, 0x7f_d01f_ffff)));
        }, "not where the slot's window is"),
        ("a riser with a switch", |m| ids(m, 0x8747_10b5, 0x8747_10b5), "behind a second bridge"),
        ("a pair that does not belong together", |m| ids(m, 0x1478_1002, 0x1471_1022), "behind a second bridge"),
        ("the same numbers from another maker", |m| ids(m, 0x1478_10b5, 0x1479_10b5), "behind a second bridge"),
        ("something else beside the card's bridge", |m| m.f.push(fun((0x11, 1, 0), 0x8168_10ec, 0x020000)), "behind a second bridge"),
        ("a chipset slot", |m| {
            let s = m.slot;
            m.f[s].at = (3, 0, 0);
            m.f.push(bridge((0, 1, 3), 0x43c6_1022, 3, None));
        }, "behind a second bridge"),
        ("a bridge's own registers in the window", |m| {
            let (g, up) = (m.gpu, m.radeon.unwrap().up.unwrap());
            let at = m.f[g].bar(0x18) + (1 << 20);
            m.f[up].bars.clear();
            bits64(&mut m.f[up], 0x10, at, 0x4000);
        }, "cannot move"),
    ];
    fn ids(m: &mut M, up: u32, down: u32) {
        let r = m.radeon.unwrap();
        m.f[r.up.unwrap()].cfg.insert(0, up);
        m.f[r.down.unwrap()].cfg.insert(0, down);
    }
    for (name, change, says) in ways {
        let mut m = amd_pc(Board::RyzenHigh, AMD[14]);
        change(&mut m);
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains(says), "{name}:\n{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)), "{name}");
        untouched(&before, &after, frame);
    }
    // An NVIDIA card or an RX 500 behind the same two bridges is not one of those cards.
    let mut m = amd_pc(Board::RyzenHigh, AMD[14]);
    let g = m.gpu;
    m.f[g].cfg.insert(0, 0x67df_1002);
    m.radeon.as_mut().unwrap().memory_at = 0x5428;
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("behind a second bridge"), "{}", after.text);
    untouched(&before, &after, frame);
}

#[test]
fn the_board_rebarlab_used_gets_what_it_got_there() {
    // An RX 570 4 GB: 2 GB at the address where Windows took it.
    let (before, after, frame) = boot(h61());
    clean(&after);
    assert_eq!(after.started, Some(1), "{}", after.text);
    let g = &after.f[after.gpu];
    assert_eq!((after.bar1_size(), g.bar(0x10), frame), (2 << 30, 0x7_8000_0000, 0x7_8000_0000), "{}", report(&after));
    let w = after.f[after.slot].window();
    assert!(w.base >= 0x4_1f00_0000 && w.limit <= 0x8_1eff_ffff, "Windows does not take {w:x?}");
    steps_stay_inside(&before, &after);
    // 8 GB of memory: 8 GB, there as well.
    let mut m = h61();
    (m.card_mb, m.native) = (8192, Some(13));
    let (_, after, _) = boot(m);
    clean(&after);
    let w = after.f[after.slot].window();
    assert!(after.bar1_size() == 8 << 30 && w.base >= 0x4_1f00_0000 && w.limit <= 0x8_1eff_ffff, "{w:x?}\n{}", report(&after));
    // It fails: everything back, the same way.
    let (before, after, frame) = boot(M { comes_back: true, ..h61() });
    clean(&after);
    assert!(shown(&after).contains("Everything was put back"), "{}", after.text);
    untouched(&before, &after, frame);
}

#[test]
fn registers_the_firmware_hides_are_reached_in_memory_or_left_alone() {
    // AMD's and NVIDIA's, whether the firmware says no or shows ones.
    let make: [fn() -> M; 4] = [
        || amd_pc(Board::RyzenHigh, AMD[14]),
        || amd_pc(Board::Intel, AMD[0]),
        || pc(Board::Intel, mine()),
        || native_pc(Board::RyzenLow, rtx_3080()),
    ];
    for (k, make) in make.into_iter().enumerate() {
        for ones in [false, true] {
            let hidden = || M { refuses_far: !ones, ones_far: ones, ..make() };
            let (_, after, _) = boot(M { config: Some(0xf000_0000), ..hidden() });
            clean(&after);
            assert!(after.big_when_started && after.started == Some(1), "{k}: {}", report(&after));
            // ACPI does not say where they are, or says it wrong: nothing is written.
            // What ACPI points at is another device, with registers of its own there.
            let mut other = hidden();
            let bus = other.f[other.gpu].at.0 + 1;
            let mut f = fun((bus, 0, 0), 0x8168_10ec, 0x020000);
            f.cfg.insert(0x100, 0x1_0001);
            other.f.push(f);
            let hole = Some(crate::pc::Range { base: 0xf000_0000, limit: 0xffff_ffff });
            for m in [hidden(), M { config: Some(0xf000_0000), hole, ..hidden() }, M { config: Some(0xf000_0000), config_off: true, ..other }] {
                let (before, after, frame) = boot(m);
                clean(&after);
                assert!(report(&after).contains("read in memory instead: not possible"), "{k}: {}", report(&after));
                assert_eq!((after.writes, after.started), (0, Some(1)), "{k}: {}", after.text);
                untouched(&before, &after, frame);
            }
        }
    }
}

#[test]
fn an_amd_card_beside_another_card_both_get_their_window() {
    // Beside an RTX 2060: an RX 580, then an RX 6600 with its own bridges.
    for board in BOARDS {
        for card in [AMD[0], AMD[14]] {
            for fails in [false, true] {
                let mut m = two_pc(board, mine(), (card.0, card.1, card.2, false));
                let (g, s) = (m.more[0].gpu, m.more[0].slot);
                let r = amd(&mut m, g, s, card, 0x20);
                (m.more[0].radeon, m.more[0].native, m.more[0].rebar_at) = (Some(r), Some(card.3), 0x200);
                m.comes_back = fails;
                let (before, after, frame) = boot(m);
                let name = format!("{board:?}, {}", card.1);
                assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
                assert_eq!(after.started, Some(1), "{name}\n{}", after.text);
                if fails {
                    untouched(&before, &after, frame);
                    continue;
                }
                let sizes: Vec<u64> = after.gpus().iter().map(|g| after.bar1_size_of(g) >> 30).collect();
                if board == Board::IntelOld {
                    assert!(sizes.iter().all(|&s| s >= 2), "{name}: {sizes:?}\n{}", report(&after));
                } else {
                    assert_eq!(sizes, [8, 8], "{name}\n{}", report(&after));
                }
                steps_stay_inside(&before, &after);
            }
        }
    }
}

#[test]
fn amds_families_are_known_and_others_are_not() {
    use crate::card::{Kind, family};
    for (id, kind) in [(0x67df, Kind::Polaris), (0x67ef, Kind::Polaris), (0x699f, Kind::Polaris), (0x6fdf, Kind::Polaris), (0x687f, Kind::Vega), (0x66af, Kind::Vega), (0x731f, Kind::Navi), (0x743f, Kind::Navi), (0x744c, Kind::Navi), (0x7590, Kind::Navi)] {
        assert_eq!(family(0x1002, id).map(|f| f.kind), Some(kind), "{id:#x}");
    }
    assert!(amd_name(0x73f0).contains("RX 7600") && amd_name(0x73ff).contains("RX 6600"));
    // R9 380, R9 Fury, HD 7970, graphics inside processors, the cards' own bridges and sound.
    for id in [0x6939, 0x7300, 0x6798, 0x15d8, 0x1638, 0x164e, 0x1478, 0xaaf0] {
        assert!(family(0x1002, id).is_none(), "{id:#x}");
    }
    // A number means a card only with its maker's.
    assert!(family(0x10de, 0x67df).is_none() && family(0x1002, 0x1e89).is_none() && family(0x8086, 0x1e89).is_none());
}
