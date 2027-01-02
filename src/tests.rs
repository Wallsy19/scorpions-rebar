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
        /// A bridge's other window, below 4 GB, where the PC has one.
        pub fn low(&self) -> Option<Range> {
            self.cfg.get(&0x20).map(|v| Range { base: u64::from(v & 0xfff0) << 16, limit: u64::from(v & 0xfff0_0000) | 0xf_ffff })
        }
        pub fn on(&self) -> bool {
            self.cfg[&4] & 2 != 0
        }
        pub fn switch_off(&mut self) {
            *self.cfg.get_mut(&4).unwrap() &= !7;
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

    /// How the firmware's calls for its map of all addresses go, where the processor caches everything.
    #[derive(Clone, Copy, PartialEq, Debug, Default)]
    pub enum Bios {
        #[default]
        Works,
        /// It keeps the cache out, and adds nothing to its page tables, which it says (EDK II).
        Maps,
        /// It does not show them; its table is none; it lets no core be asked; it knows only the low addresses.
        Hidden,
        Garbage,
        NoCores,
        Low,
        /// Something is there already, or behind a while.
        Taken,
        TakenBehind,
        /// The processor caches it in another way than memory.
        Through,
        /// It does not take the place; has no registers left; says yes and does nothing, or half of it.
        AddFails,
        Full,
        Lies,
        Half,
        /// The cores do not say the same at first. One is forgotten; one does not come back; it does not say how
        /// many there are.
        Apart,
        Forgets,
        Hangs,
        /// One core never answers, from the first question on.
        Mute,
        Uncounted,
        /// It keeps a register that it should have cleared; does not take the place out again.
        Keeps,
        Stays,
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
        pub pascal: Option<Pascal>,
    }

    /// What a Pascal or Volta card has besides: the register that says how much of its window it answers
    /// (offset 0x1708), what the window shows (0x1704), and ways to fail.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Pascal {
        pub size: u32,
        pub block: u32,
        pub how: How,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum How {
        /// As Carl-Llewellyn's GTX 1080 Ti.
        Works,
        /// The register takes nothing.
        Deaf,
        /// It takes a big size, but not the old one again.
        Stuck,
        /// The register holds what is written, but the window stays as it was.
        Ignores,
        /// The window gets big, but nothing answers behind the first 256 MB; the other way, the first 256 MB
        /// answer again and again.
        Hollow,
        Wraps,
        /// Behind the first 256 MB it answers with an error value.
        Refuses,
        /// It answers up to 4 GB. From there on it says that it lets nothing through, as the GTX 1080 Ti of issue 23.
        Half,
        Guards,
    }

    /// What an AMD card has besides: the bridges it carries itself (at the slot, at the chip), and
    /// where its registers say how much memory it has. The same for Intel's Arc.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Radeon {
        pub up: Option<usize>,
        pub down: Option<usize>,
        /// It is one of Intel's: its window is BAR2, and the bridge at the slot has 8 MB of its own.
        pub arc: bool,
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
            match self.radeon {
                Some(r) if r.arc => 0x18,
                Some(_) => 0x10,
                None => 0x14,
            }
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
        /// Root bridges beside the first.
        pub more_bridges: usize,
        pub memory_end: u64,
        pub kept: Vec<Range>,
        /// More entries of the firmware's list of memory: what it is, where, how many pages. Whether the
        /// firmware gives nothing of it away; what it gave: as what, where, how many pages.
        pub list: Vec<(u32, u64, u64)>,
        pub gives_nothing: bool,
        pub given: Vec<(u32, u64, u64)>,
        /// How long all of the list was when a system started.
        pub list_when_started: usize,
        /// Where the firmware's page tables end; a hole in them.
        pub pages_end: u64,
        pub hole: Option<Range>,
        /// Everything above the memory counts as cached.
        pub cached: bool,
        /// How the firmware's calls go that can change that; what it was told is there; the pairs of registers it
        /// wrote for it, and how often it was asked to. `reached`: the firmware maps that place after it was asked.
        pub bios: Bios,
        pub space: Option<Range>,
        pub reached: Option<Range>,
        /// This program added it to the page tables. Whether it cannot, or the processor does not take it.
        pub own_table: bool,
        pub no_table: bool,
        pub tables_fail: bool,
        pub pairs: Vec<(u64, u64)>,
        pub asked: usize,
        /// A core did not come back when it was asked.
        pub silent: bool,
        /// The processor's other cores, and which one runs now (0: the first).
        pub cores: usize,
        pub core: usize,
        /// What the cache holds: where a card's memory was written through it.
        pub cache: HashMap<u64, u32>,
        pub screen_at: Option<u64>,
        pub parts: Vec<Part>,
        /// The partition the program was started from, and its file there.
        pub own: usize,
        pub own_file: String,
        /// The firmware's variables: `BootOrder`, `Boot####`.
        pub vars: HashMap<String, Vec<u8>>,
        /// What the firmware's clock says; `None`: that it has an error.
        pub clock: Option<crate::clock::Clock>,
        /// RTX 30 and newer: the biggest size the card lists, `1 MB << top`, and where its Resizable
        /// BAR capability is. `None`: a Turing card.
        pub native: Option<u32>,
        pub rebar_at: u32,
        /// An AMD card.
        pub radeon: Option<Radeon>,
        pub pascal: Option<Pascal>,
        /// The cards after the first, whose are the fields above.
        pub more: Vec<Gpu>,
        /// Where configuration space is in memory, if ACPI says so; and whether the firmware refuses
        /// everything from 0x100 on, or shows ones there.
        pub config: Option<u64>,
        /// The profile in ACPI's FADT: 2 is a laptop.
        pub profile: u8,
        pub refuses_far: bool,
        pub ones_far: bool,
        /// The card's registers were read while it, or a bridge above it, was off.
        pub read_while_off: bool,
        /// ACPI is wrong by one bus.
        pub config_off: bool,
        /// The code in ACPI's DSDT, and in an SSDT.
        pub dsdt: Vec<u8>,
        pub ssdt: Vec<u8>,
        /// The board gives another place for the DSDT in 32 bits. The page tables lock its code.
        pub two_dsdts: bool,
        pub locked: bool,
        /// Where the DSDTs are, and what they were when a system started.
        pub dsdts: Vec<u64>,
        pub dsdts_when_started: Vec<Vec<u8>>,
        /// The firmware has nothing that takes a table, or does not take this one.
        pub no_tables: bool,
        pub table_fails: Status,
        /// The tables that the system finds besides the firmware's own; how many there were at its start.
        pub tables: Vec<Vec<u8>>,
        pub tables_when_started: usize,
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
        /// Pixel format, bytes of a line, and the frame buffer's size, when not the ordinary screen.
        pub format: Option<u32>,
        pub per_line: Option<u32>,
        pub frame_bytes: Option<usize>,
        /// 1: the firmware's drawing must still be installed. 2: drawing is tried at the new place.
        pub blt_check: u8,
        // What happened.
        pub tpl: usize,
        pub memory: HashMap<u64, u32>,
        pub usb_let_go: usize,
        /// The USB controllers whose driver let go.
        pub gone: Vec<usize>,
        /// The USB controllers that this program holds.
        pub held: Vec<usize>,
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
        /// Whether drawing was the firmware's own again when it all ended.
        pub own_blt: bool,
        /// Whether the screen can be drawn on (it takes long in tests).
        pub logo: bool,
        /// Lines of pixels drawn on the screen: the logo's.
        pub drawn: usize,
        /// How often the screen was cleared: 0 is a start with nothing to see.
        pub cleared: usize,
        /// Microseconds that the program waited.
        pub stalled: usize,
        /// The speaker: its switches, what its timer was told, and each beep's length in milliseconds.
        pub no_speaker: bool,
        pub gate: u8,
        pub timer: Vec<u8>,
        pub beeps: Vec<usize>,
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
        let own_blt = screen.is_null() || unsafe { (*screen).blt }.is_none_or(|f| f as usize == screen_draw as *const () as usize);
        with(|m| {
            m.own_mode_change = own;
            m.own_blt = own_blt;
        });
        let m = S.with(|s| s.borrow_mut().take().expect("a simulated PC"));
        DONE.with(|d| d.borrow().as_ref().expect("a listener").send(m).expect("a listener"));
        loop {
            std::thread::park();
        }
    }

    impl Pascal {
        /// Where in the card's memory the window's offset `o` ends up.
        fn answers(&self, o: u64) -> Option<u64> {
            let small = 256 << 20;
            match self.how {
                How::Hollow | How::Refuses => (o < small).then_some(o),
                How::Wraps => Some(o % small),
                How::Half | How::Guards => (o < 4 << 30).then_some(o),
                _ => Some(o),
            }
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
                pascal: self.pascal,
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
            if let Some(p) = g.pascal {
                return (64 << 20) << if p.how == How::Ignores { 2 } else { p.size & 0xf };
            }
            (1u64 << 20) << (self.f[g.gpu].cfg[&g.control_at()] >> 8 & 0x3f)
        }
        /// The function and the offset in one of its BARs an address reaches, through a slot.
        fn reach(&self, at: u64) -> Option<(usize, u32, u64)> {
            for g in self.gpus() {
                // Through every bridge above it.
                let here = Range { base: at, limit: at };
                let passed = g.ports().iter().all(|&p| self.f[p].on() && (self.f[p].window().holds(&here) || self.f[p].low().is_some_and(|w| w.holds(&here))));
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
                // An early RTX 30 with Turing's size register.
                Some(8) if self.f[g.gpu].cfg.get(&0x610).is_some_and(|v| v >> 11 & 1 == 1) && !g.no_size => (self.f[g.gpu].cfg[&0x610] >> 7 & 0xf) + 6,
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
            0x2ff => if !m.cached { 0xc00 } else if m.bios == Bios::Through { 0xc04 } else { 0xc06 },
            0xfe => 0x508,
            0x200..=0x20f => {
                let i = (n - 0x200) as usize;
                let (base, mask) = pairs(m).get(i / 2).copied().unwrap_or((0x1234_5000, 0));
                if i % 2 == 0 { base } else { mask }
            }
            _ => panic!("this processor has no register {n:#x}"),
        })
    }
    pub unsafe fn amd_config(dev: u32, func: u32, off: u32) -> Option<u32> {
        with(|m| {
            assert!(m.cpu == Cpu::Amd && dev == 0x18 && func < 2 && off < 0x1000 && off % 4 == 0);
            Some(m.fabric.get(&(func << 12 | off)).copied().unwrap_or(0))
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
        with(|m| page_maps(m, at))
    }
    fn page_maps(m: &M, at: u64) -> bool {
        let far = m.reached.is_some_and(|r| r.base <= at && at <= r.limit);
        far || at < m.pages_end && m.hole.is_none_or(|h| at < h.base || at > h.limit)
    }
    /// As the real one counts: two tables, and one for each GB where the processor has no pages of 1 GB.
    pub fn tables_for(room: Range) -> Option<usize> {
        (!with(|m| m.no_table)).then_some(2 + ((room.limit >> 30) - (room.base >> 30) + 1) as usize)
    }
    pub unsafe fn map(room: Range, new: *mut u64) -> Added {
        calm("a place added to the page tables");
        // SAFETY: the tables are the program's.
        assert!(new as u64 % 4096 == 0 && (0..512 * tables_for(room).unwrap()).all(|i| unsafe { new.add(i).read() } == 0));
        with(|m| {
            let last = m.parts[m.own].files.get("\\scorpions-rebar.txt").and_then(|t| String::from_utf8_lossy(t).lines().last().map(str::to_owned));
            if !last.as_deref().is_some_and(|l| l.ends_with("is added to the page tables")) {
                m.bad.push(format!("the page tables changed, and the report ends with {last:?}"));
            }
            if !m.tables_fail {
                (m.reached, m.own_table) = (Some(room), true);
            }
        });
        Added
    }
    pub struct Added;
    impl Added {
        pub unsafe fn take_out(&self) {
            calm("a place taken out of the page tables");
            with(|m| (m.reached, m.own_table) = (None, false));
        }
    }
    /// The pairs of registers of the core that runs now: what is below 4 GB and not memory, then what was added.
    fn pairs(m: &M) -> Vec<(u64, u64)> {
        let low = [(0x8000_0000, pair(m, 0x8000_0000, 2 << 30).1), (0xdead_0000, 0x7f_ff00_0000)];
        let forgotten = m.bios == Bios::Forgets && m.core == 2;
        let apart = m.bios == Bios::Apart && m.core == 2;
        low[..if m.cached && !apart { 2 } else { 0 }].iter().chain(m.pairs.iter().filter(|_| !forgotten)).copied().collect()
    }
    fn pair(m: &M, at: u64, size: u64) -> (u64, u64) {
        (at, !(size - 1) & ((1 << m.bits) - 1) | 0x800)
    }
    /// Whether the cache stands between the processor and `at`.
    fn through_cache(m: &M, at: u64) -> bool {
        m.cached && at >= FOUR_GB && at >= m.memory_end && !m.pairs.iter().any(|(base, mask)| at & mask >> 12 << 12 == *base)
    }

    // The firmware's calls for its map of all addresses, and for the processor's cores.
    pub fn dxe(m: &M) -> DxeServices {
        let hdr = TableHeader { signature: if m.bios == Bios::Garbage { 0 } else { 0x5652_4553_5f45_5844 }, revision: 0, header_size: 0, crc32: 0, reserved: 0 };
        DxeServices { hdr, add: space_add, allocate: 0, free: 0, remove: space_remove, describe: space_describe, set: space_set }
    }
    unsafe extern "efiapi" fn space_describe(at: u64, d: *mut Space) -> Status {
        calm("the map of all addresses read");
        with(|m| {
            let null = core::ptr::null_mut();
            let behind = m.memory_end + (2 << 30);
            let (base, end, kind) = match (m.space, m.bios) {
                _ if at < m.memory_end => (0, m.memory_end, 2),
                (_, Bios::Low) => return NOT_FOUND,
                (Some(r), _) if r.base <= at && at <= r.limit => (r.base, r.limit + 1, 3),
                (_, Bios::Taken) => (m.memory_end, 1 << m.bits, 1),
                (_, Bios::TakenBehind) if at < behind + (4 << 30) => (m.memory_end, behind + (4 << 30), 0),
                (_, Bios::TakenBehind) => (behind + (4 << 30), 1 << m.bits, 3),
                _ => (m.memory_end, 1 << m.bits, 0),
            };
            unsafe { *d = Space { base, len: end - base, can: 0, is: 0, kind, image: null, device: null } };
            0
        })
    }
    unsafe extern "efiapi" fn space_add(kind: u32, base: u64, len: u64, can: u64) -> Status {
        calm("a place added to the map of all addresses");
        with(|m| {
            if (kind, can, m.space) != (3, 9, None) || base < m.memory_end || base < FOUR_GB {
                m.bad.push(format!("{base:#x} added as {kind}, {can:#x}, after {:x?}", m.space));
            }
            if m.bios == Bios::AddFails {
                return ACCESS_DENIED;
            }
            m.space = Some(Range { base, limit: base + len - 1 });
            0
        })
    }
    unsafe extern "efiapi" fn space_remove(base: u64, len: u64) -> Status {
        calm("a place taken out of the map of all addresses");
        with(|m| {
            if m.space != Some(Range { base, limit: base + len - 1 }) {
                m.bad.push(format!("{base:#x} taken out of {:x?}", m.space));
            }
            if m.bios == Bios::Stays {
                return ACCESS_DENIED;
            }
            m.space = None;
            m.reached = None;
            0
        })
    }
    unsafe extern "efiapi" fn space_set(base: u64, len: u64, how: u64) -> Status {
        calm("the cache changed");
        with(|m| {
            m.asked += 1;
            if m.space != Some(Range { base, limit: base + len - 1 }) {
                m.bad.push(format!("the cache of {base:#x} changed, where only {:x?} is", m.space));
            }
            if m.gpus().iter().any(|g| m.f[g.gpu].bar(g.bar()) & !0xf >= FOUR_GB && m.f[g.gpu].on()) {
                m.bad.push("the cache was changed below a window that is open".into());
            }
            if how == 8 {
                m.pairs.truncate(usize::from(m.bios == Bios::Keeps));
                return 0;
            }
            assert_eq!(how, 1);
            let (mut at, mut left, mut new) = (base, len, vec![]);
            while left != 0 {
                let size = (1 << at.trailing_zeros()).min(1 << left.ilog2());
                new.push(pair(m, at, size));
                (at, left) = (at + size, left - size);
            }
            match m.bios {
                Bios::Full => return (1 << 63) | 9,
                Bios::Lies => return 0,
                Bios::Half => _ = new.pop(),
                _ => {}
            }
            assert!(new.len() <= 6);
            m.pairs = new;
            if m.bios == Bios::Maps {
                return (1 << 63) | 3;
            }
            if m.reached.is_none() && !page_maps(m, base) {
                m.reached = m.space;
            }
            0
        })
    }
    pub fn mp() -> MpServices {
        MpServices { count: cores_count, about: 0, start_all: cores_start }
    }
    unsafe extern "efiapi" fn cores_count(_t: *mut MpServices, all: *mut usize, on: *mut usize) -> Status {
        calm("the cores counted");
        let n = with(|m| 1 + m.cores);
        // One is switched off.
        unsafe { (*all, *on) = (n + 1, n) };
        if with(|m| m.bios == Bios::Uncounted) { DEVICE_ERROR } else { 0 }
    }
    unsafe extern "efiapi" fn cores_start(_t: *mut MpServices, run: unsafe extern "efiapi" fn(*mut c_void), alone: u8, event: Handle, time: usize, what: *mut c_void, failed: *mut *mut usize) -> Status {
        calm("the cores started");
        assert!(alone == 0 && event.is_null() && time != 0 && failed.is_null());
        let (n, hangs) = with(|m| {
            // What the owner has in hand if a core never comes back.
            let last = m.parts[m.own].files.get("\\scorpions-rebar.txt").and_then(|t| String::from_utf8_lossy(t).lines().last().map(str::to_owned));
            let step = ["the processor's other cores are asked", "the BIOS is asked to keep", "the cache is let in again", "the BIOS is asked to reach", "the firmware is asked to leave"];
            if !last.as_deref().and_then(|l| l.strip_prefix("step: ")).is_some_and(|l| l.ends_with("is added to the page tables") || step.iter().any(|s| l.starts_with(s))) {
                m.bad.push(format!("the cores were asked, and the report ends with {last:?}"));
            }
            if m.silent {
                m.bad.push("the cores were asked again after one did not come back".into());
            }
            let hangs = m.bios == Bios::Mute || m.bios == Bios::Hangs && m.asked != 0;
            m.silent = hangs;
            (m.cores, hangs)
        });
        assert!(n != 0, "there are no others");
        for i in 1..=n {
            with(|m| m.core = i);
            if !(hangs && i == n) {
                unsafe { run(what) };
            }
        }
        with(|m| m.core = 0);
        if hangs { (1 << 63) | 18 } else { 0 }
    }
    pub unsafe fn peek(at: u64) -> u32 {
        with(|m| {
            if through_cache(m, at) {
                m.bad.push(format!("read {at:#x} through the cache"));
                if let Some(&v) = m.cache.get(&at) {
                    return v;
                }
            }
            if m.tpl != 16 {
                m.bad.push(format!("read {at:#x} with the firmware's timer work going on"));
            }
            match m.reach(at) {
                Some((i, off, o)) if m.gpu_number(i).is_some_and(|k| m.gpus()[k].bar() == off) => {
                    let k = m.gpu_number(i).unwrap();
                    if let Some(p) = m.gpus()[k].pascal {
                        let Some(o) = p.answers(o) else { return match p.how { How::Refuses => 0xbad0_acf0, How::Guards => 0xbad0_ac12, _ => u32::MAX } };
                        return if o < m.gpus()[k].card_mb << 20 { m.memory.get(&M::key(k, o)).copied().unwrap_or(0) } else { 0xbad0_acf0 };
                    }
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
        if with(|m| through_cache(m, at)) {
            return with(|m| {
                m.bad.push(format!("write {at:#x} through the cache"));
                m.cache.insert(at, v);
            });
        }
        with(|m| match m.reach(at) {
            Some((i, off, o)) if m.gpu_number(i).is_some_and(|k| m.gpus()[k].bar() == off) => {
                let k = m.gpu_number(i).unwrap();
                let Some(o) = m.gpus()[k].pascal.map_or(Some(o), |p| p.answers(o)) else { return };
                if m.gpus()[k].pascal.is_some() && o >= m.gpus()[k].card_mb << 20 {
                    m.bad.push(format!("write {o:#x} in the window, where the card has no memory"));
                }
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
        if off == g.sizes_at() && g.pascal.is_none() {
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
                0x10 | 0x14 if g.radeon.is_some_and(|r| r.arc && r.up == Some(i)) => {
                    m.f[i].cfg.insert(off, if off == 0x10 { v & 0xffff_fff0 | 0xc } else { v });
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
                0x610 if i == g.gpu && (g.native.is_none() || g.native == Some(8) && m.f[i].cfg.contains_key(&0x610)) && g.pascal.is_none() => {
                    if v & !0xf80 != m.f[i].cfg[&off] & !0xf80 {
                        m.bad.push(format!("0x610 = {v:#x}: more than its size bits"));
                    }
                    if !(m.stuck && v >> 11 & 1 == 0) {
                        m.f[i].cfg.insert(off, v);
                    }
                }
                o if i == g.gpu && o == g.control_at() && g.pascal.is_none() => {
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
            // Nothing answers with the card or a bridge above it off.
            if !m.f[g.gpu].on() || !g.ports().iter().all(|&p| m.f[p].on()) {
                m.read_while_off = true;
                return u32::MAX;
            }
            if let Some(r) = g.radeon.filter(|r| r.arc) {
                assert_eq!((bar, off), (0, r.memory_at), "only the memory size is read there");
                return if m.register_lies { u32::MAX } else { r.says.unwrap_or((g.card_mb as u32 >> 10) << 8 | 1) };
            }
            if let Some(r) = g.radeon {
                // The firmware counts AMD's BARs from the card's own: BAR5 is the fourth here.
                let f = &m.f[g.gpu];
                assert_eq!((f.bars[usize::from(bar)].0, off), (0x24, r.memory_at), "only the memory size is read there");
                return if m.register_lies { u32::MAX } else { r.says.unwrap_or(g.card_mb as u32) };
            }
            if let Some(p) = g.pascal.filter(|_| off == 0x1704 || off == 0x1708) {
                assert_eq!(bar, 0);
                return if off == 0x1704 { p.block } else { p.size };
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
    /// The card's BAR0: only a Pascal or Volta card's is ever written, and only the size of its window.
    pub unsafe extern "efiapi" fn mem_write(io: *mut PciIo, w: u32, bar: u8, off: u64, n: usize, p: *mut c_void) -> Status {
        let v = unsafe { *p.cast::<u32>() };
        with(|m| {
            let k = m.gpu_number(who(io)).expect("only a card's BAR0 is written");
            let g = m.gpus()[k];
            let mut p = g.pascal.expect("only a Pascal or Volta card's BAR0 is written");
            assert_eq!((w, bar, off, n), (2, 0, 0x1708, 1), "only the size of the window is written there");
            m.writes += 1;
            if m.tpl != 16 {
                m.bad.push("the size of the window written with the timer work going on".into());
            }
            if !m.f[g.gpu].on() || !g.ports().iter().all(|&p| m.f[p].on()) {
                m.bad.push("the size of the window written while the card was off".into());
                return;
            }
            if v & !0x8000_000f != 0 || v >> 31 == 0 || !(2..=9).contains(&(v & 0xf)) {
                m.bad.push(format!("the size of the window: {v:#x}"));
                return;
            }
            if p.how == How::Deaf || p.how == How::Stuck && v & 0xf == 2 {
                return;
            }
            p.size = v;
            if k == 0 { m.pascal = Some(p) } else { m.more[k - 1].pascal = Some(p) }
            // Its registers are reached through BAR0: the window must never lie over them.
            let f = &m.f[g.gpu];
            let (size, own) = (m.bar1_size_of(&g).max((64 << 20) << (v & 0xf)), f.bar(0x10));
            let base = f.bar(0x14) & !(size - 1);
            if base <= own && own < base + size {
                m.bad.push(format!("the window at {base:#x} grew over the card's registers"));
            }
        });
        0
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
            l.extend(&m.list);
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
    /// As the firmware does it: only what is free, and beside others of the same kind it becomes one with them.
    pub unsafe extern "efiapi" fn allocate_pages(how: u32, kind: u32, pages: usize, at: *mut u64) -> Status {
        calm("memory taken");
        let (at, pages) = (unsafe { *at }, pages as u64);
        with(|m| {
            if how != 2 || !matches!(kind, 3 | 4) || at < 1 << 20 || pages > 256 {
                m.bad.push(format!("{pages} pages taken at {at:#x}: how {how}, as {kind}"));
            }
            let Some(i) = m.list.iter().position(|&e| e == (7, at, pages)).filter(|_| !m.gives_nothing) else { return (1 << 63) | 14 };
            m.given.push((kind, at, pages));
            let mut one = (kind, at, pages);
            m.list.swap_remove(i);
            m.list.retain(|&(k, b, n)| {
                let before = b + (n << 12) == one.1;
                let same = k == kind && (before || one.1 + (one.2 << 12) == b);
                if same {
                    one = (kind, if before { b } else { one.1 }, one.2 + n);
                }
                !same
            });
            m.list.push(one);
            0
        })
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
    pub unsafe extern "efiapi" fn stall(n: usize) -> Status {
        with(|m| {
            m.stalled += n;
            if m.gate & 3 == 3 {
                *m.beeps.last_mut().unwrap() += n / 1000;
            }
        });
        0
    }
    /// The speaker's ports; the gate's upper bits only tell something, and two others are not ours.
    pub unsafe fn port_in(port: u16) -> u8 {
        assert_eq!(port, 0x61);
        with(|m| if m.no_speaker { 0xff } else { m.gate | 0x34 })
    }
    pub unsafe fn port_out(port: u16, v: u8) {
        calm("the speaker used");
        with(|m| match port {
            0x42 | 0x43 if m.gate & 3 == 0 => m.timer.push(v),
            0x61 if v & 0xfc == 0x04 && !m.no_speaker => {
                if v & 3 == 3 {
                    assert!(m.timer.ends_with(&[0xb6, 0xa9, 0x04]));
                    m.beeps.push(0);
                }
                m.gate = v;
            }
            _ => m.bad.push(format!("port {port:#x} written: {v:#x}")),
        });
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

    pub unsafe extern "efiapi" fn hold(h: Handle, g: *const Guid, io: *mut *mut c_void, by: Handle, of: Handle, how: u32) -> Status {
        calm("a controller reserved");
        with(|m| {
            let i = (h as usize).wrapping_sub(FUN);
            if unsafe { *g } != PCI_IO || by as usize != IMAGE || of != h || how != BY_DRIVER || !m.gone.contains(&i) || m.held.contains(&i) {
                m.bad.push(format!("a wrong controller reserved: {h:?}, {how:#x}"));
            }
            m.held.push(i);
        });
        unsafe { io.write(core::ptr::null_mut()) };
        0
    }
    pub unsafe extern "efiapi" fn release(h: Handle, g: *const Guid, by: Handle, of: Handle) -> Status {
        calm("a controller given back");
        with(|m| {
            let at = m.held.iter().position(|&i| i + FUN == h as usize);
            match at {
                Some(at) if unsafe { *g } == PCI_IO && by as usize == IMAGE && of == h => drop(m.held.remove(at)),
                _ => m.bad.push(format!("a controller given back that was not reserved: {h:?}")),
            }
        });
        0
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
                vec![ROOT; 1 + m.more_bridges]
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
    pub unsafe extern "efiapi" fn the_one(g: *const Guid, _k: *mut c_void, p: *mut *mut c_void) -> Status {
        if unsafe { *g } == MP_SERVICES {
            if with(|m| m.bios == Bios::NoCores) {
                return NOT_FOUND;
            }
            unsafe { *p = Box::leak(Box::new(mp())) as *mut MpServices as *mut c_void };
            return 0;
        }
        assert!(unsafe { *g } == ACPI_TABLE);
        if with(|m| m.no_tables) {
            return NOT_FOUND;
        }
        unsafe { *p = Box::leak(Box::new(AcpiTable { install, uninstall })) as *mut AcpiTable as *mut c_void };
        0
    }
    unsafe extern "efiapi" fn install(_t: *mut AcpiTable, at: *const c_void, len: usize, key: *mut usize) -> Status {
        calm("a table handed over");
        let t = unsafe { std::slice::from_raw_parts(at.cast::<u8>(), len) }.to_vec();
        // As EDK2 checks it; the sum it would set itself.
        assert_eq!(t[4..8], (len as u32).to_le_bytes());
        assert_eq!(t.iter().fold(0u8, |s, &b| s.wrapping_add(b)), 0);
        with(|m| {
            if m.table_fails != 0 {
                return m.table_fails;
            }
            m.tables.push(t);
            unsafe { *key = 0x70 + m.tables.len() };
            0
        })
    }
    unsafe extern "efiapi" fn uninstall(_t: *mut AcpiTable, key: usize) -> Status {
        with(|m| m.tables[key - 0x71].clear());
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
    pub unsafe extern "efiapi" fn get_time(t: *mut Time, _c: *mut c_void) -> Status {
        let Some(c) = with(|m| m.clock) else { return DEVICE_ERROR };
        unsafe { *t = Time { year: c.year, month: c.month, day: c.day, hour: c.hour, minute: c.minute, second: 59, zone: 2047, ..Time::default() } };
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
        // A file: its bytes, from the beginning.
        if let Some(b) = with(|m| m.parts[o.part].files.get(o.name.as_ref().unwrap()).cloned()) {
            unsafe {
                *n = b.len().min(*n);
                std::ptr::copy_nonoverlapping(b.as_ptr(), p.cast::<u8>(), *n);
            }
            return 0;
        }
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
        let check = with(|m| m.blt_check);
        if check != 0 {
            let screen = SCREEN.get();
            let ours = unsafe { (*screen).blt }.is_some_and(|f| f as usize != screen_draw as *const () as usize);
            if check == 1 && ours {
                with(|m| m.bad.push("the firmware's drawing was replaced".into()));
            } else if check == 2 && !ours {
                with(|m| m.bad.push("drawing was not pointed at the new place".into()));
            } else if check == 2 {
                exercise_blt(screen);
            }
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
            m.dsdts_when_started = m.dsdts.iter().map(|&at| super::table_at(at)).collect();
            m.list_when_started = 2 + m.kept.len() + m.list.len();
            m.tables_when_started = m.tables.iter().filter(|t| !t.is_empty()).count();
            m.started_file = m.loaded.as_ref().map(|l| l.1.clone());
            m.started_options = options;
            m.big_when_started = m.bar1_size() > 256 << 20;
            let mut bad = Vec::new();
            if m.bios == Bios::Forgets && !m.pairs.is_empty() {
                bad.push("the system gets cores that do not agree".into());
            }
            // Limine asks for every USB controller without a driver; Windows' start stays as it was.
            let windows = m.loaded.as_ref().is_some_and(|l| l.1 == super::WINDOWS_FILE);
            let (mut gone, mut held) = (m.gone.clone(), m.held.clone());
            (gone.sort_unstable(), held.sort_unstable());
            if held != if windows { vec![] } else { gone } {
                bad.push(format!("reserved at the start: {:?}, let go: {:?}", m.held, m.gone));
            }
            let mut any_big = false;
            for (k, g) in m.gpus().iter().enumerate() {
                let f = &m.f[g.gpu];
                let big = m.bar1_size_of(g) > 256 << 20;
                any_big |= big;
                let (b, s) = (f.bar(g.bar()), m.bar1_size_of(g));
                let slot = m.f[g.slot].window();
                let arc = g.radeon.is_some_and(|r| r.arc);
                for &p in &g.ports()[1..] {
                    // Intel's end before the registers of the bridge at the slot.
                    let w = m.f[p].window();
                    let same = if arc { w.base == slot.base && w.limit == b + s - 1 } else { w == slot };
                    if big && !same {
                        bad.push(format!("a bridge on the card passes {:x?} on, the slot {slot:x?}", m.f[p].window()));
                    }
                }
                // Every window of the card inside the slot's, none over another, all answering.
                let mut spans: Vec<Range> = vec![Range { base: b, limit: b + s - 1 }];
                for i in [Some(g.gpu), g.usb, g.radeon.and_then(|r| r.up).filter(|_| arc)].into_iter().flatten() {
                    for &(off, size) in m.f[i].bars.iter().filter(|&&(off, _)| !(i == g.gpu && off == g.bar())) {
                        let at = m.f[i].bar(off);
                        if m.f[i].cfg[&off] & 8 != 0 {
                            spans.push(Range { base: at, limit: at + size - 1 });
                        }
                    }
                }
                for (i, r) in spans.iter().enumerate() {
                    // All but the big window can stay in the slot's other window, where the BIOS put them.
                    let stays = (i > 0 || !big) && m.f[g.slot].low().is_some_and(|w| w.holds(r));
                    if !(slot.holds(r) || stays) || r.base % (r.limit - r.base + 1) != 0 {
                        bad.push(format!("the system gets {r:x?}, outside the slot's {slot:x?} or crooked"));
                    }
                    if spans[..i].iter().any(|o| o.meets(r)) {
                        bad.push(format!("the system gets two windows over each other at {r:x?}"));
                    }
                }
                // One left alone stays as the firmware left it.
                if big && !f.on() {
                    bad.push("the system gets a card that does not answer".into());
                }
                if m.memory.get(&M::key(k, 0)) == Some(&MARK) {
                    bad.push("the mark is still on the first pixel".into());
                }
                if m.f[g.slot].cfg[&0x3c] & 1 << 19 == 0 && m.f[g.slot].cfg.get(&0x3000).is_some_and(|&v| v != 0) {
                    bad.push("the system gets a slot without the old VGA addresses".into());
                }
                if big {
                    if through_cache(m, b) || through_cache(m, b + s - 1) {
                        bad.push("the cache is still between the screen and the card".into());
                    }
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
        with(|m| {
            m.reset = true;
            if !m.held.is_empty() {
                m.bad.push("a controller stays reserved".into());
            }
        });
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
        with(|m| m.cleared += 1);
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

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualAlloc(at: *const core::ffi::c_void, size: usize, kind: u32, protect: u32) -> *mut u8;
        fn VirtualFree(at: *mut core::ffi::c_void, size: usize, kind: u32) -> i32;
    }

    /// Memory where a frame buffer is, given back at the end: the next simulated PC has its own there.
    struct Frame(u64);

    impl Drop for Frame {
        fn drop(&mut self) {
            assert_ne!(unsafe { VirtualFree(self.0 as *mut _, 0, 0x8000) }, 0);
        }
    }

    /// Reserves `size` bytes at `base` so a drawing test can read and write the frame buffer there.
    fn map_frame(base: u64, size: usize) -> Option<Frame> {
        let page = 0x1_0000u64;
        let start = base & !(page - 1);
        let end = base.checked_add(size as u64)?;
        let end = end.saturating_add(page - 1) & !(page - 1);
        if end <= start {
            return None;
        }
        let got = unsafe { VirtualAlloc(start as *const _, (end - start) as usize, 0x3000, 4) };
        (!got.is_null() && got as u64 == start).then_some(Frame(start))
    }

    fn raw_px(base: u64, per_line: u32, x: usize, y: usize) -> u32 {
        let at = base + y as u64 * u64::from(per_line) * 4 + x as u64 * 4;
        unsafe { (at as *const u32).read_volatile() }
    }

    fn red_blue(p: u32) -> u32 {
        (p & 0xff00_ff00) | ((p & 0x00ff_0000) >> 16) | ((p & 0x0000_00ff) << 16)
    }

    /// One pixel as the caller's buffer would see it, and as the frame buffer stores it.
    fn see(screen: *mut Gop, blt: Blt, base: u64, per_line: u32, x: usize, y: usize, bad: &mut Vec<String>, what: &str) -> (u32, u32) {
        let mut buf = [0u32];
        let status = unsafe { blt(screen, buf.as_mut_ptr(), VIDEO_TO_BUFFER, x, y, 0, 0, 1, 1, 0) };
        if status != 0 {
            bad.push(format!("{what}: reading a pixel returned {status:#x}"));
        }
        (buf[0], raw_px(base, per_line, x, y))
    }

    /// All four operations, both ways of overlapping, and bad arguments, for the format in place.
    fn prove_drawing(screen: *mut Gop, blt: Blt, base: u64, per_line: u32, format: u32, bad: &mut Vec<String>) {
        let stored = |c: u32| if format == 0 { red_blue(c) } else { c };
        macro_rules! note {
            ($what:expr, $got:expr, $want:expr) => {{
                let got = $got;
                let want = $want;
                if got != want {
                    bad.push(format!("{}: {got:#x}, wanted {want:#x}", $what));
                }
            }};
        }
        let paint = |colour: u32, x, y, w, h| {
            let px = [colour];
            unsafe { blt(screen, px.as_ptr() as *mut u32, VIDEO_FILL, 0, 0, x, y, w, h, 0) }
        };
        let status = paint(0xa0b0_c0d0, 100, 100, 1, 1);
        if status != 0 {
            bad.push(format!("filling a pixel returned {status:#x}"));
        }
        let (logical, raw) = see(screen, blt, base, per_line, 100, 100, bad, "the filled pixel");
        note!("a fill comes back as the same pixel", logical, 0xa0b0_c0d0);
        note!("format 0 swaps red and blue on the screen", raw, stored(0xa0b0_c0d0));
        let mark = raw;
        // A wide run uses 8 bytes at a time, then the pixel that is left over. The next one stays.
        let _ = paint(0x55, 3, 20, 1, 1);
        let mut row = [0x11u32, 0x22, 0x33];
        let status = unsafe { blt(screen, row.as_mut_ptr(), BUFFER_TO_VIDEO, 0, 0, 0, 20, 3, 1, 0) };
        if status != 0 {
            bad.push(format!("pixels onto the screen returned {status:#x}"));
        }
        for (i, &c) in row.iter().enumerate() {
            let (logical, raw) = see(screen, blt, base, per_line, i, 20, bad, "a pixel of the row");
            note!("a row of pixels", logical, c);
            note!("a row of pixels on the screen", raw, stored(c));
        }
        note!("the pixel after a short row", see(screen, blt, base, per_line, 3, 20, bad, "the next pixel").0, 0x55);
        // One pixel, not on an 8-byte boundary.
        let _ = paint(0x0102_0304, 1, 21, 1, 1);
        note!("one pixel off a boundary", see(screen, blt, base, per_line, 1, 21, bad, "off a boundary").0, 0x0102_0304);
        // A line of the buffer is longer than the rectangle, and it does not start at the corner.
        let mut wide = [0xau32, 0xb, 0xc, 0xd, 0xe, 0, 0, 0];
        let status = unsafe { blt(screen, wide.as_mut_ptr(), BUFFER_TO_VIDEO, 1, 0, 4, 5, 2, 1, 16) };
        if status != 0 {
            bad.push(format!("pixels with a stride returned {status:#x}"));
        }
        note!("a stride skips to the asked pixel", see(screen, blt, base, per_line, 4, 5, bad, "stride").0, 0xb);
        note!("a stride keeps the next pixel", see(screen, blt, base, per_line, 5, 5, bad, "stride").0, 0xc);
        let mut out = [0x1111u32, 0, 0, 0];
        let status = unsafe { blt(screen, out.as_mut_ptr(), VIDEO_TO_BUFFER, 4, 5, 1, 0, 2, 1, 16) };
        if status != 0 {
            bad.push(format!("the screen into pixels returned {status:#x}"));
        }
        if out != [0x1111, 0xb, 0xc, 0] {
            bad.push(format!("reading into a stride landed on {out:?}"));
        }
        // Screen to screen, overlapping. Copying the wrong way repeats the first pixels.
        let mut across = [1u32, 2, 3, 4, 5, 6, 7, 8];
        let _ = unsafe { blt(screen, across.as_mut_ptr(), BUFFER_TO_VIDEO, 0, 0, 0, 10, 8, 1, 0) };
        let status = unsafe { blt(screen, core::ptr::null_mut(), VIDEO_TO_VIDEO, 0, 10, 2, 10, 4, 1, 0) };
        if status != 0 {
            bad.push(format!("a copy to the right returned {status:#x}"));
        }
        let mut got = [0u32; 8];
        let status = unsafe { blt(screen, got.as_mut_ptr(), VIDEO_TO_BUFFER, 0, 10, 0, 0, 8, 1, 0) };
        if status != 0 || got != [1, 2, 1, 2, 3, 4, 7, 8] {
            bad.push(format!("a copy to the right became {got:?}, status {status:#x}"));
        }
        note!("a copy keeps the screen's bytes", raw_px(base, per_line, 2, 10), raw_px(base, per_line, 0, 10));
        across = [1, 2, 3, 4, 5, 6, 7, 8];
        let _ = unsafe { blt(screen, across.as_mut_ptr(), BUFFER_TO_VIDEO, 0, 0, 0, 11, 8, 1, 0) };
        let status = unsafe { blt(screen, core::ptr::null_mut(), VIDEO_TO_VIDEO, 2, 11, 0, 11, 4, 1, 0) };
        let status2 = unsafe { blt(screen, got.as_mut_ptr(), VIDEO_TO_BUFFER, 0, 11, 0, 0, 8, 1, 0) };
        if status != 0 || status2 != 0 || got != [3, 4, 5, 6, 5, 6, 7, 8] {
            bad.push(format!("a copy to the left became {got:?}"));
        }
        let down = |y, px: [u32; 2]| {
            let mut px = px;
            unsafe { blt(screen, px.as_mut_ptr(), BUFFER_TO_VIDEO, 0, 0, 0, y, 2, 1, 0) }
        };
        let _ = down(12, [1, 2]);
        let _ = down(13, [3, 4]);
        let _ = down(14, [5, 6]);
        let status = unsafe { blt(screen, core::ptr::null_mut(), VIDEO_TO_VIDEO, 0, 12, 0, 13, 2, 2, 0) };
        let mut lines = [0u32; 6];
        let status2 = unsafe { blt(screen, lines.as_mut_ptr(), VIDEO_TO_BUFFER, 0, 12, 0, 0, 2, 3, 0) };
        if status != 0 || status2 != 0 || lines != [1, 2, 1, 2, 3, 4] {
            bad.push(format!("a copy downwards became {lines:?}"));
        }
        let _ = down(12, [1, 2]);
        let _ = down(13, [3, 4]);
        let _ = down(14, [5, 6]);
        let status = unsafe { blt(screen, core::ptr::null_mut(), VIDEO_TO_VIDEO, 0, 13, 0, 12, 2, 2, 0) };
        let status2 = unsafe { blt(screen, lines.as_mut_ptr(), VIDEO_TO_BUFFER, 0, 12, 0, 0, 2, 3, 0) };
        if status != 0 || status2 != 0 || lines != [3, 4, 5, 6, 5, 6] {
            bad.push(format!("a copy upwards became {lines:?}"));
        }
        // A null buffer is allowed when the copy stays on the screen, and nowhere else.
        let status = unsafe { blt(screen, core::ptr::null_mut(), VIDEO_TO_VIDEO, 0, 0, 0, 0, 1, 1, 0) };
        if status != 0 {
            bad.push(format!("a copy with no pixel buffer returned {status:#x}"));
        }
        {
            let mut refuse = |op, buf: *mut u32, sx, sy, dx, dy, w, h, delta, what: &str| {
                let status = unsafe { blt(screen, buf, op, sx, sy, dx, dy, w, h, delta) };
                if status != INVALID_PARAMETER {
                    bad.push(format!("{what}: status {status:#x}"));
                }
            };
            let px = [0u32];
            let buf = px.as_ptr() as *mut u32;
            refuse(VIDEO_FILL, buf, 0, 0, 0, 0, 0, 1, 0, "no width");
            refuse(VIDEO_FILL, buf, 0, 0, 0, 0, 1, 0, 0, "no height");
            refuse(4, buf, 0, 0, 0, 0, 1, 1, 0, "an unknown operation");
            refuse(u32::MAX, buf, 0, 0, 0, 0, 1, 1, 0, "an unknown operation");
            refuse(VIDEO_FILL, core::ptr::null_mut(), 0, 0, 0, 0, 1, 1, 0, "a fill without a pixel");
            refuse(VIDEO_TO_BUFFER, core::ptr::null_mut(), 0, 0, 0, 0, 1, 1, 0, "a read without a buffer");
            refuse(BUFFER_TO_VIDEO, core::ptr::null_mut(), 0, 0, 0, 0, 1, 1, 0, "a write without a buffer");
            refuse(VIDEO_FILL, buf, 0, 0, 1920, 0, 1, 1, 0, "past the right of the screen");
            refuse(VIDEO_TO_BUFFER, buf, 1920, 0, 0, 0, 1, 1, 0, "from past the right of the screen");
            refuse(VIDEO_TO_VIDEO, buf, 1920, 0, 0, 0, 1, 1, 0, "a copy from past the screen");
            refuse(VIDEO_FILL, buf, 0, 0, usize::MAX, 0, 1, 1, 0, "a destination that overflows");
            refuse(VIDEO_FILL, buf, 0, 0, 0, usize::MAX, 1, 1, 0, "a destination that overflows");
            refuse(BUFFER_TO_VIDEO, buf, 0, 0, 0, 0, 1, 1, 2, "a stride that is not a whole pixel");
        }
        if raw_px(base, per_line, 100, 100) != mark {
            bad.push("a refused drawing changed a pixel".into());
        }
    }

    /// Draws with the hooked call: the new address, every operation, a mode change, and a screen
    /// that no longer fits.
    fn exercise_blt(screen: *mut Gop) {
        let mut bad = Vec::new();
        let Some(blt) = (unsafe { (*screen).blt }) else {
            bad.push("no drawing".into());
            with(|m| m.bad.extend(bad));
            return;
        };
        let (mode, info, base, size, per_line) = unsafe {
            let mode = (*screen).mode;
            let info = (*mode).info as *mut GopInfo;
            (mode, info, (*mode).frame_buffer_base, (*mode).frame_buffer_size, (*info).per_line)
        };
        let home = DRIVER_FRAME.get();
        if base == 0 || base == home {
            bad.push(format!("drawing still aims at {base:#x}"));
            with(|m| m.bad.extend(bad));
            return;
        }
        let (Some(_new), Some(_old)) = (map_frame(base, size), map_frame(home, size)) else {
            bad.push(format!("the frame buffer at {base:#x} or {home:#x} could not be mapped"));
            with(|m| m.bad.extend(bad));
            return;
        };
        unsafe { (home as *mut u32).write_volatile(0x1111_1111) };
        prove_drawing(screen, blt, base, per_line, 1, &mut bad);
        let set = unsafe { (*screen).set_mode };
        let Some(set) = set else {
            bad.push("the screen has no mode change".into());
            with(|m| m.bad.extend(bad));
            return;
        };
        let status = unsafe { set(screen, 0) };
        let now = unsafe { (*mode).frame_buffer_base };
        if status != 0 || now != base {
            bad.push(format!("after a mode change the frame buffer is {now:#x}, was {base:#x}"));
        }
        let px = [0x4567_89abu32];
        let status = unsafe { blt(screen, px.as_ptr() as *mut u32, VIDEO_FILL, 0, 0, 50, 50, 1, 1, 0) };
        let (back, _) = see(screen, blt, base, per_line, 50, 50, &mut bad, "after a mode change");
        if status != 0 || back != px[0] {
            bad.push(format!("after a mode change a pixel read back as {back:#x}"));
        }
        unsafe { (*info).format = 0 };
        prove_drawing(screen, blt, base, per_line, 0, &mut bad);
        unsafe { (*info).format = 2 };
        let status = unsafe { blt(screen, px.as_ptr() as *mut u32, VIDEO_FILL, 0, 0, 0, 0, 1, 1, 0) };
        if status != UNSUPPORTED {
            bad.push(format!("a screen with no frame buffer returned {status:#x}"));
        }
        unsafe {
            (*info).format = 1;
            (*info).per_line = 10;
        }
        let status = unsafe { blt(screen, px.as_ptr() as *mut u32, VIDEO_FILL, 0, 0, 0, 0, 1, 1, 0) };
        if status != UNSUPPORTED {
            bad.push(format!("a short line returned {status:#x}"));
        }
        unsafe {
            (*info).per_line = per_line;
            (*mode).frame_buffer_size = 4;
        }
        let status = unsafe { blt(screen, px.as_ptr() as *mut u32, VIDEO_FILL, 0, 0, 0, 0, 1, 1, 0) };
        if status != UNSUPPORTED {
            bad.push(format!("a frame buffer that is too small returned {status:#x}"));
        }
        if unsafe { (home as *const u32).read_volatile() } != 0x1111_1111 {
            bad.push("a pixel was drawn at the old address".into());
        }
        with(|m| m.bad.extend(bad));
    }
}

/// ACPI's tables, saying that configuration space is at `config` in memory: the firmware's list has
/// another table first, and so has ACPI's. And where its DSDTs are.
fn acpi(m: &M) -> (&'static [ConfigurationTable], Vec<u64>) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualAlloc(at: *const std::ffi::c_void, size: usize, kind: u32, protect: u32) -> *mut u8;
    }
    let (config, profile, dsdt, ssdt) = (m.config.unwrap_or(0), m.profile, &m.dsdt, &m.ssdt);
    fn keep(b: Vec<u8>) -> u64 {
        Box::leak(b.into_boxed_slice()).as_mut_ptr() as u64
    }
    fn table(name: &[u8; 4], rest: &[u8]) -> u64 {
        let mut b = name.to_vec();
        b.extend((36 + rest.len() as u32).to_le_bytes());
        b.resize(36, 0);
        b.extend(rest);
        keep(b)
    }
    let mut fadt = [0; 112];
    fadt[9] = profile;
    let mut dsdts = vec![table(b"DSDT", dsdt)];
    fadt[104..].copy_from_slice(&dsdts[0].to_le_bytes());
    if m.two_dsdts {
        let same = table_at(dsdts[0]);
        // Somewhere below 4 GB; reserved and committed, readable and writable.
        let low = (0x2000_0000..0x7000_0000usize).step_by(0x10_0000).map(|at| unsafe { VirtualAlloc(at as *const _, same.len(), 0x3000, 4) }).find(|p| !p.is_null()).unwrap();
        unsafe { low.copy_from(same.as_ptr(), same.len()) };
        dsdts.push(low as u64);
        fadt[4..8].copy_from_slice(&(low as u32).to_le_bytes());
    }
    let mut mcfg = vec![0u8; 8];
    // Segment 1 first, which is not ours.
    for (base, segment) in [(0x9000_0000u64, 1u16), (config, 0)] {
        mcfg.extend(base.to_le_bytes());
        mcfg.extend(segment.to_le_bytes());
        mcfg.extend([0, 0xff, 0, 0, 0, 0]);
    }
    let list: Vec<u8> = [table(b"FACP", &fadt), table(b"SSDT", &[]), table(b"SSDT", ssdt), table(b"MCFG", &mcfg)].iter().flat_map(|a| a.to_le_bytes()).collect();
    let mut root = b"RSD PTR ".to_vec();
    root.resize(24, 0);
    root.extend(table(b"XSDT", &list).to_le_bytes());
    root.resize(36, 0);
    let dxe = Box::leak(Box::new(model::dxe(m))) as *const DxeServices as u64;
    let entries = [(SIMPLE_FS, 0), (if m.bios == Bios::Hidden { SIMPLE_FS } else { DXE_SERVICES }, dxe), (ACPI, keep(root))].map(|(guid, at)| ConfigurationTable { guid, at: at as *const _ });
    (Box::leak(Box::new(entries)), dsdts)
}

/// One of ACPI's tables, as long as it says it is.
fn table_at(at: u64) -> Vec<u8> {
    unsafe { std::slice::from_raw_parts(at as *const u8, (at as *const u32).add(1).read_unaligned() as usize) }.to_vec()
}

/// Runs the whole program on `m`, until Windows has the PC, it restarts, or it waits for a key that
/// does not come. The PC before and after.
fn boot(m: M) -> (M, M, u64) {
    let trial = TRIAL.get();
    let (send, receive) = std::sync::mpsc::channel();
    let before = m.clone();
    let (frame_send, frame_receive) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .stack_size(4 << 20)
        .spawn(move || {
            TRIAL.set(trial);
            let format = m.format.unwrap_or(1);
            let per_line = m.per_line.unwrap_or(1920);
            let bytes = m.frame_bytes.unwrap_or(1920 * 1080 * 4);
            let info = Box::leak(Box::new(GopInfo { version: 0, width: 1920, height: 1080, format, masks: [0; 4], per_line }));
            let mode = Box::leak(Box::new(GopMode { max_mode: 1, mode: 0, info, size_of_info: 36, frame_buffer_base: m.screen_at.unwrap_or(0), frame_buffer_size: bytes })) as *mut GopMode;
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
                (&raw mut (*boot).allocate_pages).write(allocate_pages);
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
                (&raw mut (*boot).open_protocol).write(hold);
                (&raw mut (*boot).close_protocol).write(release);
                (&raw mut (*boot).locate_handle_buffer).write(locate);
                (&raw mut (*boot).locate_protocol).write(the_one);
                (&raw mut (*run).get_time).write(get_time);
                (&raw mut (*run).get_variable).write(get_variable);
                (&raw mut (*run).set_variable).write(set_variable);
                (&raw mut (*run).reset_system).write(reset);
            }
            let tables = with(|m| {
                if m.config.is_none() && m.profile == 0 {
                    return &[][..];
                }
                let (tables, dsdts) = acpi(m);
                if m.locked {
                    m.hole = Some(crate::pc::Range { base: dsdts[0] + 36, limit: dsdts[0] + 38 + m.dsdt.len() as u64 - 10 });
                }
                m.dsdts = dsdts;
                tables
            });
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
    /// A Ryzen 5 2600 on a B450 board (issue #7): the card right below 1 TB, but the routing goes on
    /// to 256 TB.
    RyzenFar,
    /// A later Ryzen, whose routing registers are elsewhere.
    Ryzen7000,
    /// Intel's 9th generation, 39 address bits, with its own graphics.
    Intel,
    /// A laptop with Intel: the card is no VGA card, the screen is on the processor.
    IntelLaptop,
    /// An old Intel with 36 address bits.
    IntelOld,
}
const BOARDS: [Board; 7] = [Board::RyzenLow, Board::RyzenHigh, Board::RyzenFar, Board::Ryzen7000, Board::Intel, Board::IntelLaptop, Board::IntelOld];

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
        Board::RyzenFar => 0xff_e000_0000,
        Board::Ryzen7000 => 0xf8_0000_0000,
        Board::Intel | Board::IntelLaptop => 0x60_0000_0000,
        Board::IntelOld => 0xc_0000_0000,
    };
    let end: u64 = if board == Board::IntelOld { 0x4_5e00_0000 } else { 0x8_4000_0000 };
    let (bus, slot_at) = match board {
        Board::RyzenLow | Board::RyzenHigh | Board::RyzenFar => (6, (0, 3, 1)),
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
        Board::RyzenLow | Board::RyzenHigh | Board::RyzenFar => {
            let end = if board == Board::RyzenFar { 0xff_ffff_ffff } else { 0x7f_ffff_ffff };
            let at = end - 0xf_ffff;
            f.push(bridge((0, 8, 1), 0x1484_1022, 8, Some((at, end))));
            let mut d = fun((8, 0, 3), 0x149c_1022, 0x0c0330);
            bits64(&mut d, 0x10, at, 1 << 20);
            f.push(d);
            roots.push((if b1 > 1 << 32 { b1 } else { at }, end));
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
    if matches!(board, Board::RyzenLow | Board::RyzenHigh | Board::RyzenFar) {
        let last = if board == Board::RyzenFar { 0xffff_ffff } else { 0x7f_ffff };
        fabric.extend([(0x200, 0xc000), (0x204, 0xfeff), (0x208, 0x43), (0x210, 0x8_4000), (0x214, last), (0x218, 0x43)]);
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
        more_bridges: 0,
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

/// GTX 10 and the Titan V: device id, name, memory in MB.
type Old = (u32, &'static str, u64);
const PASCAL: [Old; 17] = [
    (0x1b02, "Titan Xp", 12288),
    (0x1b06, "GTX 1080 Ti", 11264),
    (0x1b80, "GTX 1080", 8192),
    (0x1b81, "GTX 1070", 8192),
    (0x1b82, "GTX 1070 Ti", 8192),
    (0x1b83, "GTX 1060 (GP104)", 6144),
    (0x1be0, "GTX 1080 laptop", 8192),
    (0x1c02, "GTX 1060 3 GB", 3072),
    (0x1c03, "GTX 1060", 6144),
    (0x1c04, "GTX 1060 5 GB", 5120),
    (0x1c20, "GTX 1060 laptop", 6144),
    (0x1c81, "GTX 1050", 2048),
    (0x1c82, "GTX 1050 Ti", 4096),
    (0x1c83, "GTX 1050 3 GB", 3072),
    (0x1c8c, "GTX 1050 Ti laptop", 4096),
    (0x1d01, "GT 1030", 2048),
    (0x1d81, "Titan V", 12288),
];

/// The same PC with a GTX 10 or a Titan V: no USB controller, no Resizable BAR capability, the size of the
/// window in a register of its own.
fn pascal_pc(board: Board, card: Old) -> M {
    let (id, name, mb) = card;
    let mut m = pc(board, (id, name, mb, false));
    let g = m.gpu;
    m.pascal = Some(pascal(&mut m, g, 0, mb));
    // At the menu, and below the warning.
    m.keys = yes();
    m
}

/// ENTER, and ENTER again.
fn yes() -> VecDeque<(u32, char)> {
    [(3, '\r'), (3, '\r')].into()
}

/// The registers of the card number `k` at function `gpu` made those of a GTX 1080 Ti, and something in its
/// memory at every place where the program may look.
fn pascal(m: &mut M, gpu: usize, k: usize, mb: u64) -> Pascal {
    for o in [0xbb0, 0xbc0] {
        m.f[gpu].cfg.remove(&o);
    }
    for bit in 27..(mb << 20).next_power_of_two().ilog2() {
        m.memory.insert(M::key(k, 1 << bit), 0x7700_0000 | bit);
    }
    Pascal { size: 2, block: 0, how: How::Works }
}

fn gtx_1080_ti() -> Old {
    PASCAL[1]
}

/// Everything is as it was but for the bit that has the card take a size.
fn untouched_pascal(before: &M, after: &M, frame: u64) {
    untouched(before, after, frame);
    for (b, a) in before.gpus().iter().zip(after.gpus()) {
        let (Some(b), Some(a)) = (b.pascal, a.pascal) else { continue };
        assert_eq!((a.size & 0xf, a.block), (b.size & 0xf, b.block));
    }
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

/// Intel's Arc cards: device id, name, memory in MB, the biggest size its capability lists.
type Arc = (u32, &'static str, u64, u32);
const ARC: [Arc; 8] = [
    (0x56a0, "Arc A770", 16384, 14),
    (0x56a0, "Arc A770 8 GB", 8192, 13),
    (0x56a1, "Arc A750", 8192, 13),
    (0x56a2, "Arc A580", 8192, 13),
    (0x56a5, "Arc A380", 6144, 13),
    (0x56a6, "Arc A310", 4096, 12),
    (0xe20b, "Arc B580", 12288, 14),
    (0xe20c, "Arc B570", 10240, 14),
];

/// The card at function `gpu` in the slot `slot` made an Arc, laid out as owners of an A750 and a B580
/// showed theirs: buses `bus` to `bus + 3`, two bridges above the card and one above its sound, 8 MB of
/// registers of the first bridge right behind the card's window.
fn arc(m: &mut M, gpu: usize, slot: usize, card: Arc, bus: usize) -> Radeon {
    let (id, ..) = card;
    let class = m.f[gpu].cfg[&8] >> 8;
    let (home, registers, sound) = (m.f[gpu].bar(0x14), m.f[gpu].cfg[&0x10], m.f[gpu + 1].cfg[&0x10]);
    let mut g = fun((bus + 2, 0, 0), id << 16 | 0x8086, class);
    g.cfg.insert(4, 0x0010_0007);
    g.cfg.extend([(0x10, registers | 4), (0x14, 0)]);
    g.bars.push((0x10, 16 << 20));
    bits64(&mut g, 0x18, home, 256 << 20);
    for (o, v) in [(0x100, 0x4201_000e), (0x420, 0x4001_0015), (0x428, 8 << 8 | 1 << 5 | 2), (0x400, 0x1_0018)] {
        g.cfg.insert(o, v);
    }
    m.f[gpu] = g;
    m.f[gpu + 1] = fun((bus + 3, 0, 0), 0x4f90_8086, 0x040300);
    m.f[gpu + 1].cfg.extend([(0x10, sound | 4), (0x14, 0)]);
    m.f[gpu + 1].bars.push((0x10, 0x4000));
    let (own, end) = (home + (256 << 20), home + (264 << 20) - 1);
    let w = bridge(m.f[slot].at, 0, 0, Some((home, end)));
    for o in [0x24, 0x28, 0x2c] {
        m.f[slot].cfg.insert(o, w.cfg[&o]);
    }
    m.f[slot].cfg.insert(0x18, (bus as u32 + 3) << 16 | (bus as u32) << 8);
    let vga = m.f[slot].cfg[&0x3c];
    let ids = match id {
        0xe20b | 0xe20c => [0xe2ff_8086, 0xe2f0_8086, 0xe2f1_8086],
        0x56a5 | 0x56a6 => [0x4fa1_8086, 0x4fa4_8086, 0x4fa4_8086],
        _ => [0x4fa0_8086, 0x4fa4_8086, 0x4fa4_8086],
    };
    let mut up = bridge((bus, 0, 0), ids[0], bus as u32 + 1, Some((home, own - 1)));
    up.cfg.insert(0x18, (bus as u32 + 3) << 16 | (bus as u32 + 1) << 8 | bus as u32);
    bits64(&mut up, 0x10, own, 8 << 20);
    let mut down = bridge((bus + 1, 1, 0), ids[1], bus as u32 + 2, Some((home, own - 1)));
    for b in [&mut up, &mut down] {
        b.cfg.insert(0x3c, vga);
    }
    m.f.extend([up, down, bridge((bus + 1, if ids[2] == 0xe2f1_8086 { 2 } else { 4 }, 0), ids[2], bus as u32 + 3, None)]);
    let n = m.f.len();
    Radeon { up: Some(n - 3), down: Some(n - 2), arc: true, memory_at: 0x10_83a0, says: None }
}

/// The same PC with an Arc card.
fn arc_pc(board: Board, card: Arc) -> M {
    let (id, name, mb, top) = card;
    let mut m = pc(board, (id, name, mb, false));
    let (g, s) = (m.gpu, m.slot);
    (m.radeon, m.native, m.rebar_at) = (Some(arc(&mut m, g, s, card, 0x10)), Some(top), 0x420);
    if board == Board::RyzenLow {
        m.screen_at = Some(m.f[g].bar(0x18));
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
        Board::RyzenFar => 0xff_c000_0000,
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
            assert!(after.beeps.is_empty(), "{board:?}, {name}: somebody is looking at the screen");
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

/// A PC whose boot list starts the program by itself, for the one try of the setup: Windows goes first.
fn once(board: Board) -> M {
    let mut m = pc(board, mine());
    let file = |part: usize, path: &str| vec![hd_node(part), file_node(path), end_node()];
    entries(&mut m, &[
        (0, load_option(true, "Windows Boot Manager", &file(1, WINDOWS_FILE), b"WINDOWS")),
        (7, load_option(true, crate::files::OWN_ENTRY, &file(0, OWN_FILE), &[])),
    ]);
    m.vars.insert("BootCurrent".into(), vec![7, 0]);
    m.clock = Some(at(5));
    m
}

/// The same after "Every time" in the setup: its entry goes first.
fn every(board: Board) -> M {
    let mut m = once(board);
    m.vars.insert("BootOrder".into(), vec![7, 0, 0, 0]);
    m.logo = true;
    m
}

/// Some minutes after three o'clock on New Year's Eve; or before.
fn at(minutes: i32) -> crate::clock::Clock {
    let m = 15 * 60 + minutes;
    crate::clock::Clock { year: 2026, month: 12, day: 31, hour: (m / 60) as u8, minute: (m % 60) as u8 }
}

#[test]
fn started_by_the_pc_itself_it_opens_the_window_and_notes_the_time() {
    let (_, after, _) = boot(once(Board::RyzenHigh));
    clean(&after);
    assert!(after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE), "{}", after.text);
    assert_eq!(after.started_options, b"WINDOWS");
    assert!(shown(&after).contains("Without a key, the big window in 10 seconds."), "{}", after.text);
    assert!(report(&after).contains("big window, by the PC's clock: 2026-12-31 15:05"), "{}", report(&after));
    assert!(report(&after).contains("RESULT: 2026-12-31 15:05, the big window is open"), "{}", report(&after));
    // Whoever tries it hears what a good start sounds like; whoever chose the stick needs no beep.
    assert_eq!(after.beeps, [400]);
    assert!(after.cleared == 1 && boot(pc(Board::RyzenHigh, mine())).1.beeps.is_empty());
}

#[test]
fn a_start_soon_after_the_last_one_goes_to_windows_as_always() {
    let first = boot(once(Board::RyzenHigh)).1;
    let again = |m: i32, keys: &[(u32, char)]| {
        let mut m = M { clock: Some(at(m)), keys: keys.iter().copied().collect(), ..once(Board::RyzenHigh) };
        m.parts = first.parts.clone();
        m
    };
    // Windows hung, and somebody held the power button: also with a clock that begins anew each time.
    for minutes in [5, 6, 14, -4] {
        let (before, after, frame) = boot(again(minutes, &[]));
        clean(&after);
        assert_eq!((after.started_file.as_deref(), after.writes, after.big_when_started), (Some(WINDOWS_FILE), 0, false), "{minutes}: {}", after.text);
        assert!(shown(&after).contains("less than 10 minutes ago") && shown(&after).contains("Without a key, Windows as always in 10 seconds."), "{}", after.text);
        untouched(&before, &after, frame);
        // The report of the start that hung is still there, with why this one went as always below it.
        let text = report(&after);
        let below = text.strip_prefix(report(&first).as_str()).unwrap();
        assert!(below.starts_with("\r\nRESULT: ") && below.ends_with(", no big window: the start before was less than 10 minutes ago and may have hung\r\n"), "{below}");
    }
    // It did not hang: Enter opens the window, and the time is noted anew.
    let (_, after, _) = boot(again(9, &[(3, '\r')]));
    clean(&after);
    assert!(after.big_when_started && report(&after).contains("15:09"), "{}", after.text);
    // Later it comes by itself again.
    for minutes in [15, 200, -5] {
        let (_, after, _) = boot(again(minutes, &[]));
        clean(&after);
        assert!(after.big_when_started && !shown(&after).contains("minutes ago"), "{minutes}: {}", after.text);
    }
    // Through the boot menu there is a person: nothing is different for them.
    let mut m = again(6, &[]);
    m.vars.insert("BootCurrent".into(), vec![0, 0]);
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && !shown(&after).contains("minutes ago"), "{}", after.text);
}

#[test]
fn a_report_or_an_ordinary_start_is_no_start_with_the_window() {
    // R: the report has no time in it, so the next start is not careful.
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, 'r')]), ..once(Board::Intel) });
    clean(&after);
    assert!(!report(&after).contains("by the PC's clock"), "{}", report(&after));
    let mut m = M { clock: Some(at(6)), ..once(Board::Intel) };
    m.parts = after.parts;
    assert!(boot(m).1.big_when_started);
}

#[test]
fn by_itself_it_never_waits_for_a_key_after_a_failure() {
    // The window fails: everything back, and the PC restarts without a key.
    let (before, after, frame) = boot(M { comes_back: true, ..once(Board::RyzenLow) });
    clean(&after);
    assert!(after.reset && !after.waiting && shown(&after).contains("Without a key, the restart in 30 seconds."), "{}", after.text);
    untouched(&before, &after, frame);
    // The next starts, however late, go to Windows as always, until somebody has pressed a key.
    let mut parts = after.parts;
    for minutes in [6, 40] {
        let mut m = M { clock: Some(at(minutes)), ..once(Board::RyzenLow) };
        m.parts = parts;
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!((after.started_file.as_deref(), after.writes), (Some(WINDOWS_FILE), 0), "{}", after.text);
        assert!(shown(&after).contains("did not work") && shown(&after).contains("Without a key, Windows as always in 10 seconds."), "{}", after.text);
        assert!(after.parts[0].files.contains_key(FAILED_FILE));
        parts = after.parts;
    }
    for (key, big) in [('\r', true), ('n', false)] {
        let mut m = M { clock: Some(at(60)), keys: VecDeque::from([(3, key)]), ..once(Board::RyzenLow) };
        m.parts = parts.clone();
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!((after.started, after.big_when_started), (Some(1), big));
        assert!(!after.parts[0].files.contains_key(FAILED_FILE));
    }
}

#[test]
fn by_itself_without_a_clock_or_a_note_there_is_no_window() {
    // No clock, or one that says nonsense.
    let odd = crate::clock::Clock { month: 13, ..at(0) };
    for clock in [None, Some(odd)] {
        let (before, after, frame) = boot(M { clock, ..once(Board::Intel) });
        clean(&after);
        assert_eq!((after.started_file.as_deref(), after.writes), (Some(WINDOWS_FILE), 0), "{}", after.text);
        assert!(shown(&after).contains("does not tell the time"), "{}", after.text);
        untouched(&before, &after, frame);
        // With a key it is there.
        assert!(boot(M { clock, keys: VecDeque::from([(3, '\r')]), ..once(Board::Intel) }).1.big_when_started);
        // And without the entry it is as before.
        let mut m = M { clock, ..once(Board::Intel) };
        m.vars.remove("BootCurrent");
        assert!(boot(m).1.big_when_started);
    }
    // The report cannot be saved: a start that hangs would come again and again.
    let make = |keys: &[(u32, char)]| {
        let mut m = M { keys: keys.iter().copied().collect(), ..once(Board::Intel) };
        m.parts[0].read_only = true;
        m
    };
    let (before, after, frame) = boot(make(&[]));
    clean(&after);
    assert_eq!((after.started_file.as_deref(), after.writes), (Some(WINDOWS_FILE), 0), "{}", after.text);
    assert!(shown(&after).contains("a start that hangs would not be noticed"), "{}", after.text);
    untouched(&before, &after, frame);
    assert!(boot(make(&[(3, '\r')])).1.big_when_started);
}

/// A laptop whose boot list starts the program by itself: the setup only does that where the card stays awake.
fn on_a_laptop(m: M) -> M {
    M { profile: 2, ..m }
}

#[test]
fn a_laptop_waits_for_a_key_unless_the_setups_entry_started_it() {
    // Somebody chose the stick, put its line first in the BIOS setup, or Windows' own entry started it.
    let mut alone = on_a_laptop(every(Board::IntelLaptop));
    alone.vars.insert("Boot0007".into(), load_option(true, "UEFI: USB stick", &[hd_node(0), end_node()], &[]));
    let mut windows = on_a_laptop(every(Board::IntelLaptop));
    windows.vars.insert("BootCurrent".into(), vec![0, 0]);
    for m in [on_a_laptop(pc(Board::IntelLaptop, mine())), alone, windows] {
        let (_, after, _) = boot(m);
        assert!(after.waiting && after.writes == 0 && shown(&after).contains("save your work often.") && !shown(&after).contains("Without a key"), "{}", after.text);
    }
    // The setup's try: the warning, 10 seconds, and the big window.
    let (_, after, _) = boot(on_a_laptop(once(Board::IntelLaptop)));
    clean(&after);
    assert!(after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE) && after.beeps == [400], "{}", after.text);
    assert!(shown(&after).contains("save your work often.") && shown(&after).contains("Without a key, the big window in 10 seconds."), "{}", after.text);
    // Every time: nothing to see, and N is there as on every PC.
    let (_, after, _) = boot(on_a_laptop(every(Board::IntelLaptop)));
    clean(&after);
    assert!(after.big_when_started && silent(&after) && after.beeps == [400], "{}", after.text);
    let (before, after, frame) = boot(M { keys: VecDeque::from([(3, 'n')]), ..on_a_laptop(every(Board::IntelLaptop)) });
    clean(&after);
    assert!(after.writes == 0 && after.started_file.as_deref() == Some(WINDOWS_FILE) && silent(&after), "{}", after.text);
    untouched(&before, &after, frame);
}

/// A blue screen soon after the start: the next one goes to Windows as always, without a key.
#[test]
fn on_a_laptop_one_bad_start_is_enough() {
    for make in [once as fn(Board) -> M, every] {
        let first = boot(on_a_laptop(make(Board::IntelLaptop))).1;
        assert!(first.big_when_started);
        let next = |minutes: i32, keys: &[(u32, char)]| {
            let mut m = M { clock: Some(at(minutes)), keys: keys.iter().copied().collect(), ..on_a_laptop(make(Board::IntelLaptop)) };
            m.parts = first.parts.clone();
            m
        };
        for minutes in [5, 9, 14, -3] {
            let (before, after, frame) = boot(next(minutes, &[]));
            clean(&after);
            assert_eq!((after.writes, after.started_file.as_deref(), &after.beeps[..]), (0, Some(WINDOWS_FILE), &[150, 150][..]), "{}", after.text);
            assert!(shown(&after).contains("just wait: this time the PC starts as always") && shown(&after).contains("Without a key, Windows as always in 10 seconds."), "{}", after.text);
            untouched(&before, &after, frame);
        }
        // All was well: Enter. And later it comes by itself again.
        assert!(boot(next(9, &[(20, '\r')])).1.big_when_started && boot(next(20, &[])).1.big_when_started);
        // The setup saw Windows with the big window.
        let mut m = next(9, &[]);
        m.parts[0].files.get_mut(REPORT_FILE).unwrap().extend(b"\r\nWindows came up with the big window.\r\n");
        assert!(boot(m).1.big_when_started);
    }
    // Windows does not start: everything back, a restart by itself, and from then on Windows as always.
    let (before, after, frame) = boot(M { comes_back: true, ..on_a_laptop(every(Board::IntelLaptop)) });
    clean(&after);
    assert!(after.reset && !after.waiting && after.parts[0].files.contains_key(FAILED_FILE), "{}", after.text);
    untouched(&before, &after, frame);
    let mut m = M { clock: Some(at(60)), ..on_a_laptop(every(Board::IntelLaptop)) };
    m.parts = after.parts;
    let (_, after, _) = boot(m);
    assert!(after.writes == 0 && !after.waiting && after.started_file.as_deref() == Some(WINDOWS_FILE), "{}", after.text);
    // No clock: a hang would not be noticed.
    let (_, after, _) = boot(M { clock: None, ..on_a_laptop(every(Board::IntelLaptop)) });
    assert!(after.writes == 0 && !after.waiting && shown(&after).contains("does not tell the time"), "{}", after.text);
}

/// Nothing was shown, and the screen is as the firmware left it.
fn silent(m: &M) -> bool {
    (m.text.as_str(), m.cleared, m.drawn) == ("", 0, 0)
}

#[test]
fn every_time_there_is_nothing_to_see_and_one_long_beep() {
    for board in BOARDS {
        let (_, after, _) = boot(every(board));
        clean(&after);
        assert!(after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE), "{board:?}: {}", after.text);
        assert_eq!(after.started_options, b"WINDOWS");
        assert!(silent(&after), "{board:?}: {}", after.text);
        assert_eq!(after.beeps, [400]);
        // A second for a key, and the beep.
        assert!(after.stalled < 2_500_000, "{board:?}: {}", after.stalled);
        for part in ["big window, by the PC's clock: 2026-12-31 15:05\r\n", "RESULT: 2026-12-31 15:05, the big window is open\r\n"] {
            assert!(report(&after).contains(part), "{}", report(&after));
        }
    }
    // A PC without a speaker is only silent.
    let (_, after, _) = boot(M { no_speaker: true, ..every(Board::Intel) });
    clean(&after);
    assert!(after.big_when_started && after.beeps.is_empty() && after.timer.is_empty());
}

#[test]
fn a_held_key_ends_the_silence() {
    // N: as always, and as quiet.
    for tenths in [0, 9] {
        let (before, after, frame) = boot(M { keys: VecDeque::from([(tenths, 'n')]), ..every(Board::RyzenHigh) });
        clean(&after);
        assert_eq!((after.started_file.as_deref(), after.writes, after.beeps.len()), (Some(WINDOWS_FILE), 0, 0));
        assert!(silent(&after), "{}", after.text);
        untouched(&before, &after, frame);
    }
    // Another one, also one without a letter: the menu, with its 10 seconds.
    for key in [' ', '\r', '\0', '\u{20ac}'] {
        let (_, after, _) = boot(M { keys: VecDeque::from([(3, key)]), ..every(Board::RyzenHigh) });
        clean(&after);
        assert!(after.big_when_started && shown(&after).contains("Without a key, the big window in 10 seconds."), "{key:?}: {}", after.text);
        assert!(after.drawn > 0 && after.cleared == 1);
    }
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, ' '), (20, 'n')]), ..every(Board::RyzenHigh) });
    assert_eq!((after.writes, after.big_when_started, after.beeps.len()), (0, false, 0));
    let (_, after, _) = boot(M { keys: VecDeque::from([(3, ' '), (20, 'r')]), ..every(Board::RyzenHigh) });
    assert!(after.waiting && after.writes == 0 && after.beeps.is_empty());
}

#[test]
fn the_menu_stays_where_there_is_something_to_choose() {
    // Two systems.
    let mut m = every(Board::RyzenHigh);
    linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(shown(&after).contains("Without a key, the big window in 10 seconds.") && after.big_when_started, "{}", after.text);
    // Alone in the list, twice in it, or behind Windows: nobody asked for every time.
    for (order, quiet) in [(&[7u8, 0][..], false), (&[7, 0, 7, 0], false), (&[0, 0, 7, 0], false), (&[7, 0, 0, 0], true), (&[7, 0, 9, 0, 0, 0], true), (&[], false)] {
        let mut m = every(Board::RyzenHigh);
        m.vars.insert("BootOrder".into(), order.into());
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!(silent(&after), quiet, "{order:?}: {}", after.text);
        assert!(after.big_when_started);
    }
    // Somebody chose the stick itself, or Windows' entry started it.
    for current in [None, Some(vec![0, 0]), Some(vec![9, 0])] {
        let mut m = every(Board::RyzenHigh);
        m.vars.remove("BootCurrent");
        m.vars.extend(current.map(|c| ("BootCurrent".into(), c)));
        let (_, after, _) = boot(m);
        assert!(!silent(&after) && after.beeps.is_empty() && after.big_when_started);
    }
}

#[test]
fn every_time_the_second_quick_restart_in_a_row_goes_to_windows_as_always() {
    let next = |parts: &Vec<Part>, minutes: i32, keys: &[(u32, char)]| {
        let mut m = M { clock: Some(at(minutes)), keys: keys.iter().copied().collect(), ..every(Board::RyzenHigh) };
        m.parts = parts.clone();
        let (_, after, _) = boot(m);
        clean(&after);
        after
    };
    let first = boot(every(Board::RyzenHigh)).1;
    // A restart after an update, or a hang: it shows itself, and N is there.
    let second = next(&first.parts, 9, &[]);
    assert!(second.big_when_started && shown(&second).contains("less than 10 minutes ago. If it did not work, press N now."), "{}", second.text);
    assert!(shown(&second).contains("Without a key, the big window in 10 seconds.") && second.beeps == [400]);
    assert!(report(&second).contains("15:09, soon after the one before\r\n"), "{}", report(&second));
    let with_n = next(&first.parts, 9, &[(20, 'n')]);
    assert_eq!((with_n.writes, with_n.started_file.as_deref(), with_n.beeps.len()), (0, Some(WINDOWS_FILE), 0));
    // Once more: as always by itself, and two short beeps.
    let third = next(&second.parts, 15, &[]);
    assert_eq!((third.writes, third.started_file.as_deref()), (0, Some(WINDOWS_FILE)), "{}", third.text);
    assert!(shown(&third).contains("Without a key, Windows as always in 10 seconds.") && third.beeps == [150, 150], "{}", third.text);
    // What came of it stands below the report of the start before, which stays whole.
    let lines = |m: &M| report(m).lines().filter(|l| l.starts_with("RESULT: ")).map(String::from).collect::<Vec<_>>();
    assert!(report(&third).starts_with(report(&second).as_str()));
    assert_eq!(lines(&third)[1..], ["RESULT: 2026-12-31 15:15, no big window: the start before was less than 10 minutes ago and may have hung"]);
    // Somebody said that all is well: the count begins anew.
    let told = next(&second.parts, 15, &[(20, '\r')]);
    assert!(told.big_when_started && report(&told).contains("15:15\r\n"), "{}", report(&told));
    assert!(next(&told.parts, 20, &[]).big_when_started);
    // Later, or once the setup has seen Windows with the window, there is nothing to see again.
    assert!(silent(&next(&second.parts, 19, &[])) && silent(&next(&third.parts, 30, &[])));
    let mut parts = second.parts.clone();
    parts[0].files.get_mut(REPORT_FILE).unwrap().extend(b"\r\nWindows came up with the big window.\r\n");
    let after = next(&parts, 10, &[]);
    assert!(silent(&after) && after.big_when_started && !report(&after).contains("came up"));
}

/// The setup's try comes minutes after a start from the boot menu: it is not taken for one after a hang.
#[test]
fn the_try_may_come_soon_after_the_setup_saw_windows() {
    let first = boot(M { clock: Some(at(1)), ..pc(Board::Intel, mine()) }).1;
    assert!(report(&first).contains("15:01"));
    for (seen, big) in [(false, false), (true, true)] {
        let mut m = once(Board::Intel);
        m.parts = first.parts.clone();
        if seen {
            m.parts[0].files.get_mut(REPORT_FILE).unwrap().extend(b"\r\nWindows came up with the big window.\r\n");
        }
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!((after.big_when_started, after.beeps), (big, if big { vec![400] } else { vec![150, 150] }), "{}", after.text);
    }
}

#[test]
fn every_time_a_failure_is_seen_and_heard() {
    type Change = fn(&mut M);
    // It was tried: everything back, a restart by itself, and then Windows as always.
    let ways: [(Change, &str, &[usize]); 4] = [
        (|m| m.no_size = true, "does not offer that size", &[150, 150]),
        (|m| m.dead = true, "did not answer at the new address", &[150, 150]),
        (|m| m.holds_on = true, "did not let go", &[150, 150]),
        (|m| m.comes_back = true, "Windows did not start", &[400, 150, 150]),
    ];
    for (change, why, beeps) in ways {
        let mut m = every(Board::RyzenLow);
        change(&mut m);
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).starts_with("github.com") && shown(&after).contains(why) && shown(&after).contains("the restart in 30 seconds"), "{}", after.text);
        assert!(after.reset && !after.waiting && after.beeps == beeps, "{why}: {:?}", after.beeps);
        untouched(&before, &after, frame);
        let last = report(&after).lines().rfind(|l| l.starts_with("RESULT: ")).unwrap().to_string();
        assert!(last.starts_with("RESULT: 2026-12-31 15:05, no big window: ") && last.contains(why), "{last}");
        let mut m = M { clock: Some(at(60)), ..every(Board::RyzenLow) };
        m.parts = after.parts;
        let (_, after, _) = boot(m);
        assert_eq!((after.writes, after.started_file.as_deref(), &after.beeps[..]), (0, Some(WINDOWS_FILE), &[150, 150][..]));
        assert!(shown(&after).contains("did not work"), "{}", after.text);
    }
    // A register that does not go back: nothing is written to a screen that may be gone.
    let (_, after, _) = boot(M { stuck: true, comes_back: true, ..every(Board::RyzenLow) });
    clean(&after);
    assert!(after.reset && silent(&after) && after.parts[0].files.contains_key(FAILED_FILE), "{}", after.text);
    // It cannot be tried: why is there for 5 seconds, then Windows as always.
    let ways: [(Change, &str, bool); 2] = [
        (|m| m.parts[0].read_only = true, "a start that hangs would not be noticed", false),
        (|m| m.f[m.gpu].cfg.insert(0, 0x17c8_10de).map_or((), |_| ()), "No big window on this PC", true),
    ];
    for (change, why, saved) in ways {
        let mut m = every(Board::RyzenLow);
        change(&mut m);
        let (before, after, frame) = boot(m);
        clean(&after);
        assert_eq!((after.writes, after.started_file.as_deref(), &after.beeps[..]), (0, Some(WINDOWS_FILE), &[150, 150][..]), "{}", after.text);
        assert!(shown(&after).contains(why) && after.stalled > 6_000_000, "{}: {}", after.stalled, after.text);
        assert!(!saved || report(&after).contains("RESULT: 2026-12-31 15:05, no big window: "));
        untouched(&before, &after, frame);
    }
}

#[test]
fn the_clock_counts_over_every_border() {
    let c = |text: &str| crate::clock::Clock::in_report(format!("x\r\nbig window, by the PC's clock: {text}\r\ny").as_bytes()).map(|(c, _)| c);
    for (a, b) in [
        ("2026-12-31 23:55", "2027-01-01 00:04"),
        ("2028-02-28 23:59", "2028-02-29 00:00"),
        ("2028-02-29 23:59", "2028-03-01 00:08"),
        ("2027-02-28 23:59", "2027-03-01 00:08"),
        ("2100-02-28 23:59", "2100-03-01 00:08"),
        ("2026-04-30 23:59", "2026-05-01 00:08"),
    ] {
        let (a, b) = (c(a).unwrap(), c(b).unwrap());
        assert!(b.soon_after(a) && a.soon_after(b), "{a} {b}");
        assert_eq!(format!("{a}").len(), 16);
    }
    for (a, b) in [("2026-12-31 15:00", "2026-12-31 15:10"), ("2026-12-31 15:00", "2027-01-01 15:00"), ("2026-12-01 15:00", "2027-01-01 15:00"), ("2025-12-31 15:00", "2026-12-31 15:00")] {
        assert!(!c(b).unwrap().soon_after(c(a).unwrap()), "{a} {b}");
    }
    for bad in ["", "2026-12-31", "2026-13-31 15:00", "2026-00-31 15:00", "2026-12-32 15:00", "2026-12-31 24:00", "2026-12-31 15:60", "2026/12/31 15:00", "2026-12-31 1x:00", "0000-12-31 15:00"] {
        assert_eq!(c(bad), None, "{bad}");
    }
    assert_eq!(crate::clock::Clock::in_report(b"Scorpion's Rebar 1.5.0"), None);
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
    let ways: [(&str, Change, &str); 18] = [
        ("a GTX 980 Ti", |m| set(m, 0, 0x17c8_10de), "not from a series this program knows"),
        ("a Tesla P100", |m| set(m, 0, 0x15f8_10de), "not from a series this program knows"),
        ("an H100 without a screen", |m| set(m, 0, 0x2331_10de), "not from a series this program knows"),
        ("AMD graphics inside the processor", |m| set(m, 0, 0x1638_1002), "not from a series this program knows"),
        ("an R9 380", |m| set(m, 0, 0x6939_1002), "not from a series this program knows"),
        ("an Arc Pro B50", |m| set(m, 0, 0xe212_8086), "not from a series this program knows"),
        ("Intel graphics inside the processor", |m| {
            let g = m.gpu;
            m.f[g].at = (0, 2, 0);
            set(m, 0, 0x3e98_8086);
        }, "no NVIDIA, AMD or Intel Arc graphics card"),
        ("no size register", |m| set(m, 0x60c, 0x1001), "does not have the size register"),
        ("another vendor block", |m| set(m, 0x604, 0x0241_0002), "does not have the size register"),
        ("no Resizable BAR entry", |m| set(m, 0xbb0, 0), "no Resizable BAR entry"),
        ("the size register in use", |m| set(m, 0x610, 0x1a81), "already in use"),
        ("the card's window outside the slot's", |m| {
            let s = m.slot;
            m.f[s].cfg.insert(0x28, 1);
            m.f[s].cfg.insert(0x2c, 1);
        }, "not where the slot's window is"),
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
        ("nothing above 4 GB on a Ryzen", |m| {
            m.roots.clear();
            m.fabric.retain(|&at, _| at < 0x210);
            m.f.retain(|f| f.at.0 != 8 && f.at != (0, 8, 1));
        }, "turn on Above 4G Decoding"),
        ("page tables that end at 4 GB, and cannot be added to", |m| (m.pages_end, m.no_table) = (1 << 32, true), "no free place above 4 GB"),
        ("cached addresses, and a BIOS that cannot be asked", |m| (m.cached, m.bios) = (true, Bios::Hidden), "no free place above 4 GB"),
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
        assert!(after.bad.iter().all(|b| name.starts_with("the card's window outside") && b.contains("outside the slot's")), "{name}: {:#?}\n{}", after.bad, after.text);
        assert!(shown(&after).contains(says), "{name}:\n{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)), "{name}:\n{}", after.text);
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_board_with_something_above_4_gb_gets_its_window_past_short_page_tables_too() {
    for board in BOARDS {
        for end in [32, 36, 37, 38, 39] {
            let m = M { pages_end: 1 << end, ..pc(board, mine()) };
            // The firmware reaches what it gave the card itself.
            if m.f[m.gpu].bar(0x14) & !0xf >= 1 << end {
                continue;
            }
            let (_, plain, _) = boot(pc(board, mine()));
            let (_, after, _) = boot(m);
            clean(&after);
            assert!(after.big_when_started, "{board:?} {end}: {}", report(&after));
            // Only where no place is in the tables already.
            if end == 32 {
                assert!(after.own_table, "{board:?}: {}", report(&after));
                assert_eq!(after.f[after.gpu].cfg, plain.f[plain.gpu].cfg, "{board:?}: another place than with whole tables");
            }
        }
    }
}

// GTX 10 and the Titan V.

#[test]
fn every_gtx_10_and_the_titan_v_on_every_board_get_their_window() {
    for board in BOARDS {
        for (card, how) in PASCAL.into_iter().map(|c| (c, How::Works)).chain([(gtx_1080_ti(), How::Guards), (PASCAL[16], How::Guards)]) {
            let mut m = pascal_pc(board, card);
            m.pascal.as_mut().unwrap().how = how;
            let (before, after, _) = boot(m);
            let name = format!("{board:?}, {}, {how:?}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
            assert!(shown(&after).contains(&format!("Card: {}", family(card.0))), "{name}\n{}", after.text);
            let (got, want) = (after.bar1_size() >> 20, card.2.next_power_of_two());
            if board == Board::IntelOld && want > 8192 {
                assert!(got >= want / 4, "{name}: {got} MB");
            } else {
                assert_eq!(got, want, "{name}\n{}", after.text);
            }
            assert_eq!(after.pascal.unwrap().size, 0x8000_0000 | (got / 64).ilog2(), "{name}");
            // Nothing of Turing's is written, and the card's memory is as it was.
            assert_eq!(after.f[after.gpu].cfg[&0x610], 0x1001, "{name}");
            assert_eq!(before.memory, after.memory, "{name}");
            let r = report(&after);
            assert!(r.contains("its window: size register 0x00000002, what it shows 0x00000000") && r.contains("far out in the window it answers: yes"), "{name}:\n{r}");
            assert!(after.tables.is_empty(), "{name}");
            steps_stay_inside(&before, &after);
        }
    }
}

#[test]
fn a_gtx_10_that_fails_puts_everything_back() {
    type Change = fn(&mut M);
    fn how(m: &mut M, how: How) {
        m.pascal.as_mut().unwrap().how = how;
    }
    let part = "answers only a part of it";
    let ways: [(&str, Change, &str); 8] = [
        ("the register takes nothing", |m| how(m, How::Deaf), "does not offer that size"),
        ("the window stays small", |m| how(m, How::Ignores), "did not take that size"),
        ("nothing behind 256 MB", |m| how(m, How::Hollow), part),
        ("the first 256 MB again and again", |m| how(m, How::Wraps), part),
        ("an error value behind 256 MB", |m| how(m, How::Refuses), part),
        ("only 4 GB answer", |m| how(m, How::Half), part),
        ("the new address is dead", |m| m.dead = true, "did not answer at the new address"),
        ("Windows comes back", |m| m.comes_back = true, "Windows did not start"),
    ];
    for board in BOARDS {
        for (name, change, says) in ways {
            // With the card above 4 GB already a dead address cannot be told from its own; and 36 address
            // bits may have no room for more than the 4 GB that answer.
            if name == "the new address is dead" && board != Board::RyzenLow || name == "only 4 GB answer" && board == Board::IntelOld {
                continue;
            }
            // The one with 6 GB is asked at 4 GB last.
            for card in [gtx_1080_ti(), PASCAL[16], PASCAL.into_iter().find(|c| c.2 == 6144).unwrap()] {
                let mut m = pascal_pc(board, card);
                change(&mut m);
                let (before, after, frame) = boot(m);
                assert!(after.bad.is_empty(), "{board:?}, {name}: {:#?}\n{}", after.bad, after.text);
                assert!(shown(&after).contains(says), "{board:?}, {name}:\n{}", after.text);
                assert!(after.waiting && !after.reset, "{board:?}, {name}:\n{}", after.text);
                assert_eq!(after.bar1_size(), 256 << 20, "{board:?}, {name}");
                untouched_pascal(&before, &after, frame);
                assert!(after.parts[0].files.contains_key(FAILED_FILE), "{board:?}, {name}: the next start must know");
            }
        }
    }
}

#[test]
fn the_report_says_what_a_gtx_10_answered_at_each_place() {
    use crate::launch::MARK;
    let far = &format!("{:#010x}", !MARK);
    let line = |mb: u64, held: &str, says: &str, first: &str| format!("  at {mb} MB it held {held}, with {far} written {says}, the first pixel {first}\n");
    let mark = "MARK";
    let yet = "yes, but from 4096 MB on its memory lets nothing through yet";
    let ways = [
        (How::Guards, yet, vec![line(2048, "0x7700001f", far, mark), line(4096, "0xbad0ac12", "0xbad0ac12", mark), line(8192, "0xbad0ac12", "0xbad0ac12", mark)]),
        (How::Works, "yes", vec![line(128, "0x7700001b", far, mark), line(256, "0x7700001c", far, mark), line(4096, "0x77000020", far, mark), line(8192, "0x77000021", far, mark)]),
        (How::Hollow, "NO", vec![line(128, "0x7700001b", far, mark), line(256, "0xffffffff", "0xffffffff", mark)]),
        (How::Wraps, "NO", vec![line(128, "0x7700001b", far, mark), line(256, mark, far, far), line(8192, mark, far, far)]),
        (How::Refuses, "NO", vec![line(128, "0x7700001b", far, mark), line(256, "0xbad0acf0", "0xbad0acf0", mark), line(8192, "0xbad0acf0", "0xbad0acf0", mark)]),
        (How::Half, "NO", vec![line(2048, "0x7700001f", far, mark), line(4096, "0xffffffff", "0xffffffff", mark)]),
    ];
    for board in BOARDS.into_iter().filter(|b| *b != Board::IntelOld) {
        for (how, says, lines) in &ways {
            let mut m = pascal_pc(board, gtx_1080_ti());
            m.pascal.as_mut().unwrap().how = *how;
            let g = m.gpu;
            // Its list of capabilities: power first, then PCI Express, with one error noted long ago.
            m.f[g].cfg.extend([(0x34, 0x60), (0x60, 0x7801), (0x64, 0x8), (0x78, 0x2_0010), (0x80, 0x9_2810)]);
            let (_, after, _) = boot(m);
            assert!(after.bad.is_empty(), "{board:?}, {how:?}: {:#?}", after.bad);
            let r = report(&after).replace("\r\n", "\n");
            assert!(r.contains(&format!("far out in the window it answers: {says}\n")), "{board:?}, {how:?}:\n{r}");
            for l in lines {
                assert!(r.contains(&l.replace(mark, &format!("{MARK:#010x}"))), "{board:?}, {how:?}: {l}{r}");
            }
            // Behind a place that does not answer nothing is asked.
            let asked = r.matches(&format!("with {far} written")).count();
            assert_eq!(asked, match how { How::Hollow => 2, How::Half => 6, _ => 7 }, "{board:?}, {how:?}:\n{r}");
            assert!(r.contains("  size register 0x80000008, what it shows 0x00000000; errors noted before 0x00000009, after 0x00000009\n"), "{board:?}, {how:?}:\n{r}");
        }
    }
    // Without that list it says so, and any other card is not asked at all.
    let (_, after, _) = boot(pascal_pc(Board::RyzenLow, gtx_1080_ti()));
    assert!(report(&after).contains("errors noted before -, after -"), "{}", after.text);
    let (_, after, _) = boot(pc(Board::RyzenLow, CARDS[0]));
    assert!(!report(&after).contains("errors noted") && !report(&after).contains("MB it held"), "{}", after.text);
}

#[test]
fn a_gtx_10_whose_size_does_not_go_back_restarts_the_pc() {
    let mut m = pascal_pc(Board::RyzenLow, gtx_1080_ti());
    m.pascal.as_mut().unwrap().how = How::Stuck;
    m.comes_back = true;
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.reset && shown(&after).contains("The PC restarts"), "{}", after.text);
}

#[test]
fn a_gtx_10_that_is_not_as_known_is_left_alone() {
    type Change = fn(&mut M);
    fn set(m: &mut M, size: u32, block: u32) {
        *m.pascal.as_mut().unwrap() = Pascal { size, block, how: How::Ignores };
    }
    let other = "does not say the size its window has";
    let ways: [(&str, Change, &str); 9] = [
        ("another size", |m| set(m, 1, 0), other),
        ("no size at all", |m| set(m, 0, 0), other),
        ("something else in it", |m| set(m, 0x102, 0), other),
        ("an error code", |m| set(m, 0xbadf_1002, 0), other),
        ("nothing answers", |m| set(m, u32::MAX, u32::MAX), other),
        ("a table of the BIOS", |m| set(m, 2, 0x8000_1234), "through a table of its own"),
        ("the other register in use", |m| {
            let g = m.gpu;
            m.f[g].cfg.insert(0x610, 0x1a01);
        }, "already in use"),
        ("no memory size", |m| m.register_lies = true, "did not say how much memory it has"),
        ("no address", |m| {
            let (g, s) = (m.gpu, m.slot);
            m.f[g].cfg.extend([(0x14, 0xc), (0x18, 0)]);
            m.f[s].cfg.extend([(0x24, 0x1_fff1), (0x28, 0), (0x2c, 0)]);
        }, "gave the card's window no address"),
    ];
    for board in [Board::RyzenLow, Board::Intel] {
        for (name, change, says) in ways {
            let mut m = pascal_pc(board, gtx_1080_ti());
            change(&mut m);
            let (before, after, frame) = boot(m);
            assert!(shown(&after).contains(says), "{board:?}, {name}:\n{}", after.text);
            assert_eq!((after.writes, after.started), (0, Some(1)), "{board:?}, {name}:\n{}", after.text);
            untouched(&before, &after, frame);
            assert_eq!(before.pascal, after.pascal);
        }
    }
}

#[test]
fn a_gtx_10_changes_nothing_for_normal_and_the_report() {
    for board in BOARDS {
        for key in ['n', 'r'] {
            let mut m = pascal_pc(board, gtx_1080_ti());
            m.keys = [(3, key)].into();
            let (before, after, frame) = boot(m);
            clean(&after);
            assert_eq!((after.writes, before.pascal), (0, after.pascal), "{board:?} {key}");
            untouched(&before, &after, frame);
        }
    }
}

#[test]
fn a_gtx_10_waits_for_a_key_below_a_warning() {
    for card in [gtx_1080_ti(), PASCAL[16]] {
        // Nobody is there, or presses Enter only once: it waits, for as long as it takes.
        for keys in [&[][..], &[(3, '\r')], &[(3, '\r'), (9000, 'x')]] {
            let mut m = pascal_pc(Board::RyzenHigh, card);
            m.keys = keys.iter().copied().collect();
            let (before, after, frame) = boot(m);
            clean(&after);
            assert!(after.waiting && after.writes == 0 && after.started.is_none(), "{}", after.text);
            assert!(shown(&after).contains("only five kinds of these cards have run Windows with the big window so far"), "{}", after.text);
            untouched(&before, &after, frame);
        }
        // N there: Windows as always, and the report says why.
        for first in ['\r', 'r'] {
            let mut m = pascal_pc(Board::RyzenHigh, card);
            m.keys = [(3, first), (3, 'n')].into();
            let (before, after, frame) = boot(m);
            clean(&after);
            assert_eq!((after.writes, after.started), (0, (first == '\r').then_some(1)), "{}", after.text);
            assert_eq!(report(&after).contains("no big window: it was not wanted this time"), first == '\r');
            untouched(&before, &after, frame);
        }
    }
    // Every other card goes on without a key.
    let (_, after, _) = boot(pc(Board::RyzenHigh, mine()));
    assert!(after.big_when_started && !shown(&after).contains("This is new"), "{}", after.text);
    // Started by the PC itself, where it worked before: nothing to see, and no key.
    let mut m = every(Board::RyzenHigh);
    let g = m.gpu;
    m.f[g].cfg.insert(0, 0x1b80_10de);
    m.card_mb = 8192;
    m.pascal = Some(pascal(&mut m, g, 0, 8192));
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && silent(&after), "{}", after.text);
}

#[test]
fn a_card_with_nvidias_own_big_window_is_left_alone() {
    // As a Tesla P40 has it: 32 GB, the bit set.
    for board in [Board::RyzenHigh, Board::Ryzen7000, Board::Intel] {
        let (_, mut m, frame) = boot(pascal_pc(board, (0x1b30, "Quadro P6000", 24576)));
        assert_eq!(m.pascal.unwrap().size, 0x8000_0009);
        m.screen_at = m.screen_at.map(|_| frame);
        let g = m.gpu;
        m.f[g].bars.iter_mut().find(|b| b.0 == 0x14).unwrap().1 = 32 << 30;
        let m = M { tpl: 4, started: None, loaded: None, writes: 0, text: String::new(), opened: vec![], keys: VecDeque::new(), ..m };
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains("Resizable BAR is on already"), "{board:?}: {}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_gtx_10_beside_another_card_both_get_their_window() {
    for board in BOARDS {
        for old in [0, 1] {
            let (a, b) = if old == 0 { ((0x1b80, "", 8192, false), mine()) } else { (mine(), (0x1b80, "", 8192, false)) };
            let mut m = two_pc(board, a, b);
            let g = m.gpus()[old].gpu;
            let p = pascal(&mut m, g, old, 8192);
            if old == 0 { m.pascal = Some(p) } else { m.more[0].pascal = Some(p) }
            m.keys = yes();
            for fails in [false, true] {
                let mut m = m.clone();
                m.comes_back = fails;
                let (before, after, frame) = boot(m);
                assert!(after.bad.is_empty(), "{board:?}, {old}: {:#?}\n{}", after.bad, after.text);
                if fails {
                    untouched_pascal(&before, &after, frame);
                    continue;
                }
                for g in after.gpus() {
                    // 36 address bits have less room for two.
                    let least = if board == Board::IntelOld { 2048 } else { 8192 };
                    assert!(after.bar1_size_of(&g) >> 20 >= least, "{board:?}, {old}:\n{}", after.text);
                }
                assert_eq!(before.memory, after.memory);
            }
        }
    }
}

/// The PCs of issue #6: the screen runs on the processor's graphics, and the firmware left the card
/// off; `slot` as well as the card.
fn left_off(slot: bool) -> Vec<(String, M)> {
    let mut all = vec![];
    for board in BOARDS {
        let pcs = [
            ("RTX 2060 laptop", pc(board, CARDS[14])),
            ("GTX 1650 laptop", pc(board, CARDS[18])),
            ("RTX 4060 laptop", native_pc(board, NATIVE[17])),
            ("GTX 1050 Ti laptop", pascal_pc(board, PASCAL[14])),
            ("GTX 1080 laptop", pascal_pc(board, PASCAL[6])),
            ("RX 6750 GRE", amd_pc(board, *AMD.iter().find(|c| c.0 == 0x73df).unwrap())),
            ("Arc A750", arc_pc(board, ARC[2])),
        ];
        for (name, mut m) in pcs {
            m.screen_at = None;
            let g = m.gpus()[0];
            m.f[g.gpu].switch_off();
            for p in g.ports().into_iter().filter(|_| slot) {
                m.f[p].switch_off();
            }
            all.push((format!("{board:?}, {name}, slot off: {slot}"), m));
        }
    }
    all
}

#[test]
fn a_card_the_firmware_left_off_gets_its_window() {
    for (name, m) in [false, true].into_iter().flat_map(left_off) {
        let (before, after, _) = boot(m);
        assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
        assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
        assert!(after.big_when_started && !after.read_while_off, "{name}\n{}", after.text);
        // 36 address bits have no room for 16 GB beside everything else.
        let least = after.card_mb.next_power_of_two() / if name.starts_with("IntelOld") { 4 } else { 1 };
        assert!(after.bar1_size() >> 20 >= least, "{name}\n{}", after.text);
        let g = after.gpus()[0];
        assert!(after.f[g.gpu].on() && g.ports().iter().all(|&p| after.f[p].on()), "{name}: Windows gets it switched off");
        let r = report(&after);
        assert!(r.contains(": off, command 0x0000, power state not said") && r.contains("and off again: as it was"), "{name}:\n{r}");
        steps_stay_inside(&before, &after);
    }
}

#[test]
fn the_laptop_of_issue_6_gets_its_window() {
    // Its size register reads 0, where every other card's says 0x1001: only the size bits change.
    let mut m = pc(Board::IntelLaptop, CARDS[14]);
    m.profile = 2;
    m.keys.push_back((3, '\r'));
    let (g, s) = (m.gpu, m.slot);
    m.f[g].switch_off();
    m.f[g].cfg.insert(0x610, 0);
    // Both say that they are on, in the second of their capabilities.
    for i in [g, s] {
        m.f[i].cfg.extend([(0x34, 0x60), (0x60, 0x6805), (0x68, 0x1), (0x6c, 0x8)]);
    }
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!((after.f[g].cfg[&0x610], after.bar1_size() >> 20), (0xb80, 8192), "{}", after.text);
    let r = report(&after);
    assert!(r.contains("memory access of 00:01.0: on, command 0x0006, power state D0"), "{r}");
    assert!(r.contains("memory access of 01:00.0: off, command 0x0000, power state D0"), "{r}");
}

/// Issue 50, an X299 board: the big window ended where the card's root bridge does, and the small ones behind it
/// were in the next one's part. Linux took them away, and NVIDIA's driver did not start.
#[test]
fn with_several_root_bridges_all_of_it_stays_below_the_cards_own_end() {
    // These windows begin at a 64 GB step, where a test version goes another way: see issue 80's test.
    TRIAL.set(false);
    for (n, m) in [pc(Board::Intel, CARDS[0]), pc(Board::Intel, CARDS[13]), native_pc(Board::Intel, NATIVE[0]), amd_pc(Board::Intel, AMD[0])].into_iter().enumerate() {
        let end = m.f[m.slot].window().limit;
        for more in [0, 1, 3] {
            let mut m = m.clone();
            m.more_bridges = more;
            let (_, after, _) = boot(m);
            clean(&after);
            assert!(after.big_when_started, "{n}, {more}:\n{}", report(&after));
            let new = after.f[after.slot].window();
            assert_eq!(new.limit <= end, more > 0, "{n}, {more}: {:#x}-{:#x}, before up to {end:#x}", new.base, new.limit);
        }
    }
}

/// The laptop of issue 29: the BIOS opened the slot's 64-bit window for the card's USB controller alone, and
/// left the big window below 4 GB, in the slot's other window.
fn issue_29(card: M) -> M {
    let mut m = card;
    let (g, s) = (m.gpu, m.slot);
    m.f[s].cfg.extend([(0x20, 0x53f0_4000), (0x24, 0x0101_0101), (0x28, 0x60), (0x2c, 0x60)]);
    m.f[g].cfg.extend([(0x10, 0x5300_0000), (0x14, 0x4000_000c), (0x18, 0), (0x1c, 0x5000_000c), (0x20, 0)]);
    if let Some(usb) = m.usb {
        m.f[usb].cfg.extend([(0x10, 0x0100_000c), (0x14, 0x60), (0x1c, 0x0104_000c), (0x20, 0x60)]);
    }
    m.screen_at = m.screen_at.map(|_| 0x4000_0000);
    m.roots = [(0x4000_0000, 0x543f_ffff), (0x60_0000_0000, 0x60_012f_ffff)].map(|(base, limit)| crate::pc::Range { base, limit }).to_vec();
    m
}

#[test]
fn a_card_in_the_slots_other_window_gets_its_window() {
    for (board, screen) in [(Board::IntelLaptop, false), (Board::Intel, true)] {
        for (name, card) in [("RTX 2070 laptop", pc(board, CARDS[13])), ("RTX 4060 laptop", native_pc(board, NATIVE[17]))] {
            let (before, after, frame) = boot(issue_29(card));
            clean(&after);
            assert!(after.big_when_started, "{board:?}, {name}:\n{}\n{}", after.text, report(&after));
            assert_eq!(after.bar1_size(), 8 << 30);
            let r = report(&after);
            let movers = if after.usb.is_some() { 2 } else { 0 };
            assert!(r.contains(&format!("in the slot's other window 0x40000000-0x53ffffff; {movers} other BARs in its 64-bit window")), "{r}");
            assert!(r.contains("the slot's 64-bit window: 0x6001000000-0x60010fffff"), "{r}");
            // The big window and the USB controller's go up; the registers, the other BAR and the slot's other window stay.
            let (b, a) = (&before.f[before.gpu], &after.f[after.gpu]);
            assert!(a.bar(0x14) >= 1 << 32 && after.usb.is_none_or(|u| after.f[u].bar(0x10) > a.bar(0x14)));
            assert_eq!((a.bar(0x10), a.bar(0x1c)), (b.bar(0x10), b.bar(0x1c)));
            assert_eq!(before.f[before.slot].cfg[&0x20], after.f[after.slot].cfg[&0x20]);
            if screen {
                assert_eq!(frame, a.bar(0x14), "{name}");
            }
        }
        // Put back where it was if the card does not answer, or Windows comes back.
        for what in [0, 1] {
            let mut m = issue_29(pc(board, CARDS[13]));
            m.dead = what == 0;
            m.comes_back = what == 1;
            let (before, after, frame) = boot(m);
            clean(&after);
            assert_eq!(after.big_when_started, what == 1, "{}", report(&after));
            untouched(&before, &after, frame);
        }
        // Not there either: left alone, as before.
        let mut m = issue_29(pc(board, CARDS[13]));
        let s = m.slot;
        m.f[s].cfg.insert(0x20, 0x4ff0_4400);
        let (before, after, frame) = boot(m);
        assert!(shown(&after).contains("not where the slot's window is"), "{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
}

/// The two laptops of issues 74 and 77: as issue 29's, but without Above 4G Decoding all of it is below 4 GB.
fn issue_74() -> M {
    let mut m = no_4g(true);
    let (g, s, u) = (m.gpu, m.slot, m.usb.unwrap());
    m.f[s].cfg.extend([(0x20, 0xb3f0_a000), (0x24, 0xb411_b411), (0x28, 0), (0x2c, 0)]);
    m.f[g].cfg.extend([(0x10, 0xb300_0000), (0x14, 0xa000_000c), (0x18, 0), (0x1c, 0xb000_000c), (0x20, 0)]);
    m.f[u].cfg.extend([(0x10, 0xb410_000c), (0x14, 0), (0x1c, 0xb414_000c), (0x20, 0)]);
    m.screen_at = None;
    m.profile = 2;
    m
}

#[test]
fn a_card_in_the_slots_other_window_gets_its_window_without_above_4g_decoding_too() {
    let (before, after, _) = boot(issue_74());
    clean(&after);
    let r = report(&after);
    assert!(after.big_when_started && after.bar1_size() == 8 << 30, "{}\n{r}", after.text);
    assert!(r.contains("in the slot's other window 0xa0000000-0xb3ffffff; 2 other BARs in its 64-bit window"), "{r}");
    assert!(r.contains("the slot's 64-bit window: 0xb4100000-0xb41fffff"), "{r}");
    // The registers, the other BAR and the slot's other window stay.
    let (b, a) = (&before.f[before.gpu], &after.f[after.gpu]);
    assert!(a.bar(0x14) >= 1 << 32 && after.f[after.usb.unwrap()].bar(0x10) > a.bar(0x14));
    assert_eq!((a.bar(0x10), a.bar(0x1c)), (b.bar(0x10), b.bar(0x1c)));
    assert_eq!(before.f[before.slot].cfg[&0x20], after.f[after.slot].cfg[&0x20]);
    // Put back where it was if the card does not answer, or Windows comes back.
    for dead in [true, false] {
        let (before, after, frame) = boot(M { dead, comes_back: !dead, ..issue_74() });
        clean(&after);
        assert_eq!(after.big_when_started, !dead, "{}", report(&after));
        untouched(&before, &after, frame);
    }
    // Nobody has tried it: only in a test version.
    TRIAL.set(false);
    let (before, after, frame) = boot(issue_74());
    assert!(shown(&after).contains("not where the slot's window is") && after.writes == 0, "{}", after.text);
    untouched(&before, &after, frame);
}

/// Issue 73, a Clevo laptop: the DSDT is a short one without a PCI bus, and an SSDT has it.
#[test]
fn a_pci_bus_that_only_an_ssdt_has_can_be_told_of_the_place() {
    let stub = || acpi_block(0x10, b"\\_SB_", &acpi_device(b"PWRB", 0, b"\x08_CRS\x11\x05\x0a\x02\x79\x00"));
    let clevo = || {
        let mut m = no_4g(true);
        m.ssdt = std::mem::replace(&mut m.dsdt, stub());
        m
    };
    let (_, after, _) = boot(clevo());
    clean(&after);
    let r = report(&after);
    assert!(after.big_when_started && r.contains("for PCI0"), "{r}");
    assert!(after.dsdts_when_started[0][36..] == after.dsdt, "the DSDT stays");
    let (before, after, frame) = boot(M { comes_back: true, ..clevo() });
    clean(&after);
    assert!(report(&after).contains("the name in memory is as it was: true"), "{}", report(&after));
    untouched(&before, &after, frame);
    // A second bus beside it, in the SSDT or hidden in the DSDT, or a version that is no test: nothing is done.
    let second = |name: &[u8; 4]| acpi_device(name, 0, b"\x08_HID\x0c\x41\xd0\x0a\x08");
    let more = |m: &mut M| m.ssdt.extend(second(b"PC01"));
    let hidden = |m: &mut M| m.dsdt.extend(acpi_block(0x10, b"\\_SB_", &acpi_device(b"BOX0", 0, &second(b"PC01"))));
    let ways: [(&str, &dyn Fn(&mut M), bool); 3] = [("two", &more, true), ("hidden", &hidden, true), ("stable", &|_| {}, false)];
    for (name, change, trial) in ways {
        TRIAL.set(trial);
        let mut m = clevo();
        change(&mut m);
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(after.writes == 0 && !after.big_when_started, "{name}: {}", report(&after));
        untouched(&before, &after, frame);
    }
}

/// On the laptop of issue 73 nothing worked right where AMD's range begins, at 1 TB; 8 GB further on it did.
#[test]
fn a_laptop_does_not_get_the_very_start_of_amds_range_at_1_tb() {
    for (profile, trial, at) in [(2, true, "0x600200000000"), (1, true, "0x600000000000"), (2, false, "0x600000000000")] {
        TRIAL.set(trial);
        let (_, after, _) = boot(M { profile, ..hp() });
        clean(&after);
        assert!(after.big_when_started && report(&after).contains(&format!("8 GB fits at {at}")), "{profile}, {trial}: {}", report(&after));
    }
}

/// The X299 board of issue 50 with its own addresses: the BIOS hands out each root bridge's part from its end on. The
/// place is the one where it worked, far outside what the BIOS says of that root bridge.
#[test]
fn the_x299_board_of_issue_50_gets_the_place_that_worked() {
    for trial in [true, false] {
        TRIAL.set(trial);
        let mut m = pc(Board::Intel, (0x1e04, "RTX 2080 Ti 22 GB", 22528, true));
        let (g, s, u) = (m.gpu, m.slot, m.usb.unwrap());
        m.f[s].cfg.extend([(0x24, 0xf201_e001), (0x28, 0x387f), (0x2c, 0x387f)]);
        m.f[g].cfg.extend([(0x14, 0xe000_000c), (0x18, 0x387f), (0x1c, 0xf000_000c), (0x20, 0x387f)]);
        m.f[u].cfg.extend([(0x10, 0xf200_000c), (0x14, 0x387f), (0x1c, 0xf204_000c), (0x20, 0x387f)]);
        m.screen_at = Some(0x387f_e000_0000);
        m.roots = [(0x383f_fff0_0000, 0x383f_fff4_6fff), (0x387f_e000_0000, 0x387f_f20f_ffff)].map(|(base, limit)| crate::pc::Range { base, limit }).to_vec();
        (m.bits, m.more_bridges) = (46, 3);
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started && report(&after).contains("32 GB fits at 0x387000000000"), "{trial}: {}", report(&after));
    }
}

/// Issue 80, an Arrow Lake board: the card's root bridge has the addresses from 0xa000000000 on, the other one those
/// from 0x8000000000 on. Right before the card's own window, in the other one's part, the card did not answer.
#[test]
fn a_card_at_the_start_of_its_root_bridges_part_stays_in_it() {
    let arrow_lake = || {
        let mut m = pc(Board::Intel, CARDS[7]);
        let (g, s, u) = (m.gpu, m.slot, m.usb.unwrap());
        m.f[s].cfg.extend([(0x24, 0x1201_0001), (0x28, 0xa0), (0x2c, 0xa0)]);
        m.f[g].cfg.extend([(0x14, 0xc), (0x18, 0xa0), (0x1c, 0x1000_000c), (0x20, 0xa0)]);
        m.f[u].cfg.extend([(0x10, 0x1200_000c), (0x14, 0xa0), (0x1c, 0x1204_000c), (0x20, 0xa0)]);
        m.screen_at = Some(0xa0_0000_0000);
        m.roots = [(0xa0_1800_0000, 0xa0_2006_6fff), (0xa0_0000_0000, 0xa0_120f_ffff), (0x80_0000_0000, 0x80_0021_dfff)].map(|(base, limit)| crate::pc::Range { base, limit }).to_vec();
        (m.bits, m.more_bridges) = (42, 1);
        m
    };
    let (_, after, _) = boot(arrow_lake());
    clean(&after);
    assert!(after.big_when_started && report(&after).contains("8 GB fits at 0xa200000000"), "{}", report(&after));
    // As it was there, and is in a version that is no test.
    TRIAL.set(false);
    let (_, after, _) = boot(arrow_lake());
    assert!(report(&after).contains("8 GB fits at 0x9e00000000"), "{}", report(&after));
}

#[test]
fn a_laptop_gets_a_warning_and_a_desktop_does_not() {
    // Unspecified, desktop, laptop, workstation, tablet; with and without configuration space.
    for (profile, warned) in [(0, false), (1, false), (2, true), (3, false), (8, true)] {
        for config in [None, Some(0xf000_0000)] {
            let mut m = pc(Board::Intel, mine());
            (m.profile, m.config) = (profile, config);
            let (_, after, _) = boot(m.clone());
            // The warning is there before anything can happen, and there it waits for a key.
            let text = shown(&after);
            assert_eq!(text.contains("save your work often."), warned, "{profile}: {}", after.text);
            assert_eq!(text.contains("Without a key"), !warned, "{profile}: {}", after.text);
            assert_eq!(after.started.is_none(), warned, "{profile}: {}", after.text);
            if warned {
                assert!(text.find("save your work often.") < text.find("ENTER"), "{}", after.text);
                assert_eq!(after.writes, 0, "{}", after.text);
                let (_, normal, _) = boot(M { keys: VecDeque::from([(3, 'n')]), ..m.clone() });
                assert!(normal.started.is_some() && !normal.big_when_started, "{}", normal.text);
            }
            m.keys.push_back((3, '\r'));
            let (_, after, _) = boot(m);
            clean(&after);
            assert!(after.big_when_started, "{profile}: {}", after.text);
            assert_eq!(report(&after).contains("the PC says it is a laptop"), warned, "{profile}");
        }
    }
}

/// Real laptops are laid out as the desktop boards are there, and their own tables too (190 of them were looked at).
#[test]
fn a_laptop_without_above_4g_decoding_gets_its_window_and_a_word_more() {
    for intel in [true, false] {
        for profile in [1, 2, 8] {
            let (before, after, _) = boot(M { profile, ..no_4g(intel) });
            clean(&after);
            let name = format!("intel {intel}, profile {profile}: {}", after.text);
            assert!(after.big_when_started && after.started == Some(1), "{name}");
            assert_eq!((after.f[after.gpu].bar(0x14), after.bar1_size() >> 30), (0xa_0000_0000, 8), "{name}");
            steps_stay_inside(&before, &after);
            assert_eq!(shown(&after).contains("Only one laptop has tried this so far"), profile != 1, "{name}");
        }
    }
}


#[test]
fn the_ryzen_of_issue_7_gets_its_window() {
    let card = CARDS.into_iter().find(|c| c.0 == 0x1f06).unwrap();
    // Where the board's own Resizable BAR would put it: right below what is in use.
    let (_, after, _) = boot(pc(Board::RyzenFar, card));
    clean(&after);
    assert_eq!((after.bar1_size() >> 20, after.f[after.gpu].bar(0x14)), (8192, 0xfc_0000_0000), "{}", report(&after));
    // The firmware's pages end at 1 TB, or have nothing else below it: then the last addresses there are.
    for (end, hole, want) in [(1 << 40, None, 0xfc_0000_0000u64), (1 << 47, Some((0x8_4000_0000, 0xff_dfff_ffff)), 0x7ffc_0000_0000)] {
        let mut m = pc(Board::RyzenFar, card);
        (m.pages_end, m.hole) = (end, hole.map(|(base, limit)| crate::pc::Range { base, limit }));
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!(after.f[after.gpu].bar(0x14), want, "{}", report(&after));
    }
}

#[test]
fn a_card_without_an_address_is_left_alone() {
    for (name, mut m) in [false, true].into_iter().flat_map(left_off) {
        // Neither its big window nor its registers got one.
        let g = m.gpu;
        // The low halves keep what kind they are.
        let low: &[u32] = if m.radeon.is_some() { &[0x10, 0x18, 0x20, 0x24] } else { &[0x10, 0x14, 0x1c, 0x24] };
        for off in (0x10..=0x24).step_by(4) {
            if let Some(v) = m.f[g].cfg.get_mut(&off) {
                *v &= if low.contains(&off) { 0xf } else { 0 };
            }
        }
        let (before, after, frame) = boot(m);
        assert!(shown(&after).contains("the BIOS gave the card's window no address"), "{name}:\n{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)), "{name}:\n{}", after.text);
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_card_left_off_that_fails_is_off_again() {
    type Change = fn(&mut M);
    let ways: [(&str, Change); 2] = [("the card lists no bigger size", |m| m.no_size = true), ("Windows comes back", |m| m.comes_back = true)];
    for (name, m) in [false, true].into_iter().flat_map(left_off) {
        for (way, change) in ways {
            let mut m = m.clone();
            change(&mut m);
            if m.no_size && (m.native.is_some() || m.radeon.is_some()) {
                continue;
            }
            if let Some(p) = m.pascal.as_mut().filter(|_| m.no_size) {
                p.how = How::Deaf;
            }
            let (before, after, frame) = boot(m);
            assert!(after.bad.is_empty(), "{name}, {way}: {:#?}\n{}", after.bad, after.text);
            assert!(shown(&after).contains("Everything was put back"), "{name}, {way}:\n{}", after.text);
            untouched(&before, &after, frame);
        }
    }
}

#[test]
fn a_card_left_off_that_does_not_wake_is_left_alone() {
    type Change = fn(&mut M);
    let ways: [(&str, Change, &str, bool); 3] = [
        ("its memory does not answer", |m| m.register_lies = true, "its memory does not answer either", true),
        ("the card sleeps", |m| {
            let g = m.gpu;
            m.f[g].cfg.extend([(0x34, 0x60), (0x60, 0x1), (0x64, 0xb)]);
        }, "power-saving state", false),
        ("the slot sleeps", |m| {
            let s = m.slot;
            m.f[s].cfg.extend([(0x34, 0x80), (0x80, 0x1), (0x84, 0x3)]);
        }, "power-saving state", false),
    ];
    for (name, m) in [false, true].into_iter().flat_map(left_off) {
        for (way, change, says, tried) in ways {
            let mut m = m.clone();
            change(&mut m);
            let (before, after, frame) = boot(m);
            assert!(after.bad.is_empty(), "{name}, {way}: {:#?}\n{}", after.bad, after.text);
            assert!(shown(&after).contains(says), "{name}, {way}:\n{}", after.text);
            assert_eq!((after.writes > 0, after.started), (tried, Some(1)), "{name}, {way}:\n{}", after.text);
            untouched(&before, &after, frame);
        }
    }
}

#[test]
fn the_report_leaves_a_card_off_that_was_off() {
    for (name, mut m) in [false, true].into_iter().flat_map(left_off) {
        m.keys = [(2, 'r')].into();
        let (before, after, frame) = boot(m);
        clean(&after);
        untouched(&before, &after, frame);
        assert_eq!(after.started, None, "{name}");
        assert!(report(&after).contains("A window of"), "{name}:\n{}", report(&after));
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
        let m = M { tpl: 4, started: None, loaded: None, usb_let_go: 0, gone: vec![], held: vec![], writes: 0, text: String::new(), opened: vec![], keys: VecDeque::new(), ..m };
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

/// The registers of the two RTX 3080 20 GB that geforce-bar1-resize was tried on, and of issue 60's.
fn early(board: Board, card: (u32, &str, u64)) -> M {
    let mut m = native_pc(board, (card.0, card.1, card.2, 8, 0xbb0));
    let g = m.gpu;
    m.f[g].cfg.extend([(0x600, 0x9001_000b), (0x604, 0x0241_0001), (0x60c, 0x1801), (0x610, 0x1001)]);
    m.keys = yes();
    m
}

#[test]
fn an_early_rtx_30_gets_its_window_through_turings_register() {
    for board in BOARDS {
        for card in [(0x2206, "RTX 3080 20 GB", 20480), (0x2206, "RTX 3080", 10240), (0x2484, "RTX 3070", 8192), (0x2486, "RTX 3060 Ti", 8192), (0x2204, "RTX 3090", 24576)] {
            let (before, after, _) = boot(early(board, card));
            let name = format!("{board:?}, {}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}:\n{}", after.text);
            if board == Board::IntelOld && card.2 > 8192 {
                // 36 address bits: as much as there is room for.
                assert!(after.bar1_size() >= 256 << 20, "{name}");
                continue;
            }
            assert_eq!(after.bar1_size() >> 20, card.2.next_power_of_two(), "{name}\n{}", report(&after));
            let g = &after.f[after.gpu].cfg;
            assert_eq!(g[&0x610], 0x1801 | (after.bar1_size().trailing_zeros() - 26) << 7, "{name}");
            assert!(shown(&after).contains("nobody has tried it in Windows yet"), "{name}");
            assert!(report(&after).contains("there is none for such an RTX 30 yet"), "{name}");
            steps_stay_inside(&before, &after);
            // N, a card that stays dead and a register that takes nothing: all as before.
            for what in 0..3 {
                // With the card above 4 GB already a dead address cannot be told from its own.
                if what == 1 && board != Board::RyzenLow {
                    continue;
                }
                let mut m = early(board, card);
                match what {
                    0 => m.keys = [(3, '\r'), (3, 'n')].into(),
                    1 => m.dead = true,
                    _ => m.no_size = true,
                }
                let (before, after, frame) = boot(m);
                assert!(after.bad.is_empty() && !after.big_when_started && (what > 0 || after.started == Some(1)), "{name}, {what}: {:#?}\n{}", after.bad, after.text);
                untouched(&before, &after, frame);
            }
        }
    }
}

thread_local! {
    /// Is the program a test version?
    pub static TRIAL: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

#[test]
fn what_nobody_tried_yet_runs_in_test_versions_only() {
    assert!(crate::is_trial("1.9.8-test.1") && !crate::is_trial("1.9.7"));
    TRIAL.set(false);
    for board in BOARDS {
        let (before, after, frame) = boot(early(board, (0x2206, "RTX 3080 20 GB", 20480)));
        assert!(after.bad.is_empty(), "{board:?}: {:#?}", after.bad);
        assert!(shown(&after).contains(crate::card::SMALL) && report(&after).contains("its size register: "), "{board:?}:\n{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)));
        untouched(&before, &after, frame);
    }
    TRIAL.set(true);
}

#[test]
fn an_early_rtx_30_that_looks_different_is_left_alone() {
    fn set(m: &mut M, off: u32, v: u32) {
        let g = m.gpu;
        m.f[g].cfg.insert(off, v);
    }
    let changes: [(&str, fn(&mut M)); 6] = [
        ("no such block", |m| set(m, 0x600, 0x9001_0001)),
        ("another one", |m| set(m, 0x604, 0x0241_0002)),
        ("another length", |m| set(m, 0x604, 0x0281_0001)),
        ("not supported", |m| set(m, 0x60c, 0x1001)),
        ("in use", |m| set(m, 0x610, 0x1081)),
        ("its memory is not known", |m| m.register_lies = true),
    ];
    for (name, change) in changes {
        let mut m = early(Board::Intel, (0x2206, "RTX 3080 20 GB", 20480));
        change(&mut m);
        let (before, after, frame) = boot(m);
        assert!(after.bad.is_empty(), "{name}: {:#?}", after.bad);
        assert_eq!((after.writes, after.started), (0, Some(1)), "{name}:\n{}", after.text);
        untouched(&before, &after, frame);
    }
}

/// Issue 61, an X79 board: its BIOS hands out the end of the range that the processor passes on.
#[test]
fn on_a_server_board_the_window_goes_before_the_cards_own() {
    for host in [0x3c00_8086, 0x3e30_8086] {
        let mut m = pc(Board::Intel, CARDS[7]);
        m.bits = 46;
        m.f[0].cfg.insert(0, host);
        let (g, s) = (m.gpu, m.slot);
        // All that lies above 4 GB goes up to where it is on that board.
        let up = 0x381f_e000_0000 - m.f[s].window().base;
        let w = m.f[s].window();
        let (b, l) = (w.base + up, w.limit + up);
        m.f[s].cfg.extend([(0x24, (b as u32) >> 16 & 0xfff0 | l as u32 & 0xfff0_0000 | 0x1_0001), (0x28, (b >> 32) as u32), (0x2c, (l >> 32) as u32)]);
        for i in [Some(g), m.usb].into_iter().flatten() {
            for (off, _) in m.f[i].bars.clone() {
                let at = m.f[i].bar(off);
                if w.holds(&crate::pc::Range { base: at, limit: at }) {
                    let low = m.f[i].cfg[&off] & 0xf;
                    m.f[i].cfg.extend([(off, (at + up) as u32 | low), (off + 4, ((at + up) >> 32) as u32)]);
                }
            }
        }
        m.screen_at = None;
        m.roots = vec![crate::pc::Range { base: b, limit: 0x381f_ffff_ffff }];
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started, "{}", report(&after));
        assert_eq!(after.f[after.slot].window().limit < b, host == 0x3c00_8086, "{}", report(&after));
    }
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
    for (id, name) in [(0x1b06, "GTX 1080 Ti"), (0x1b80, "GTX 1080,"), (0x1b83, "some 1060"), (0x1c03, "GTX 1060"), (0x1c82, "GTX 1050 Ti"), (0x1d01, "GT 1030"), (0x1d81, "Titan V")] {
        let f = family(id).unwrap();
        assert!(f.kind == Kind::Fixed && f.name.contains(name), "{id:#x}: {}", f.name);
    }
    // Maxwell, the P100, data-centre chips, sound functions, Rubin.
    for id in [0x13c2, 0x17c8, 0x15f8, 0x1aff, 0x20b0, 0x2331, 0x228b, 0x22e8, 0x2901, 0x2e12, 0x2f80, 0x3040] {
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
    let why = "do not wake from sleep";
    let slow = "smaller than the card's memory";
    for board in BOARDS {
        for lies in [false, true] {
            let mut m = amd_pc(board, (0x731f, "RX 5600 XT", 6144, 10, 0));
            m.register_lies = lies;
            let (_, after, _) = boot(m);
            clean(&after);
            assert_eq!(after.bar1_size(), 1 << 30, "{board:?}: {}", after.text);
            assert!(shown(&after).contains(why) && report(&after).contains(why), "{board:?}: {}", after.text);
            // It is smaller than the memory; that is only said when the card tells how much it has.
            assert!(shown(&after).contains(slow) || lies, "{board:?}: {}", after.text);
        }
    }
    // One that lists all of its sizes gets them, and so does its sister, the RX 5700 XT.
    for card in [AMD[9], AMD[10]] {
        let (_, after, _) = boot(amd_pc(Board::RyzenHigh, card));
        clean(&after);
        assert!(after.bar1_size() == 8 << 30 && !shown(&after).contains(why) && !shown(&after).contains(slow), "{}: {}", card.1, after.text);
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
    let make: [fn() -> M; 5] = [
        || arc_pc(Board::Intel, ARC[6]),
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

// Intel.

#[test]
fn every_arc_card_on_every_board_gets_its_window() {
    for board in BOARDS {
        for card in ARC {
            let (before, after, frame) = boot(arc_pc(board, card));
            let name = format!("{board:?}, {}", card.1);
            assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
            assert_eq!(after.started, Some(1), "{name}: Windows did not start\n{}", after.text);
            // 36 address bits are 64 GB for everything, and Intel's driver takes all or nothing.
            if board == Board::IntelOld && card.2 > 8192 {
                assert!(shown(&after).contains("Intel's driver uses no smaller one"), "{name}\n{}", after.text);
                assert_eq!(after.writes, 0, "{name}");
                untouched(&before, &after, frame);
                continue;
            }
            let family = crate::card::family(0x8086, card.0 as u16).unwrap().name;
            assert!(shown(&after).contains(&format!("Card: {family}, {} MB", card.2)), "{name}\n{}", after.text);
            assert_eq!(after.bar1_size() >> 20, card.2.next_power_of_two(), "{name}\n{}", report(&after));
            // The bridge's own registers right behind the window: in the slot's, not in the bridge's own.
            let (g, up) = (&after.f[after.gpu], &after.f[after.radeon.unwrap().up.unwrap()]);
            assert_eq!(up.bar(0x10), g.bar(0x18) + after.bar1_size(), "{name}");
            assert!(up.window().limit < up.bar(0x10) && after.f[after.slot].window().limit == up.bar(0x10) + (8 << 20) - 1, "{name}");
            // The chip's registers and the sound stay.
            assert_eq!((g.bar(0x10), &after.f[after.gpu + 1]), (before.f[before.gpu].bar(0x10), &before.f[before.gpu + 1]), "{name}");
            if board != Board::IntelLaptop {
                assert_eq!(frame, g.bar(0x18), "{name}: the screen's address");
            }
            assert!(!shown(&after).contains("only after a setting in Windows"), "{name}\n{}", after.text);
            steps_stay_inside(&before, &after);
        }
    }
}

#[test]
fn an_arc_card_that_fails_puts_everything_back() {
    for board in BOARDS {
        for card in [ARC[2], ARC[4], ARC[6]] {
            for dead in [false, true] {
                // With the card above 4 GB already a dead address cannot be told from its own.
                if dead && board != Board::RyzenLow || board == Board::IntelOld && card.2 > 8192 {
                    continue;
                }
                let mut m = arc_pc(board, card);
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
fn a_card_left_off_that_does_not_answer_there_gets_its_first_pixel_back() {
    // The bridge whose registers move has to stay on until then.
    for (name, m) in left_off(true).into_iter().filter(|(n, _)| n.starts_with("RyzenLow")) {
        let (before, after, frame) = boot(M { dead: true, ..m });
        assert!(after.bad.is_empty(), "{name}: {:#?}\n{}", after.bad, after.text);
        assert!(shown(&after).contains("did not answer at the new address"), "{name}:\n{}", after.text);
        untouched(&before, &after, frame);
    }
}

#[test]
fn an_arc_cards_screen_stays_right_when_the_system_changes_its_mode() {
    for board in [Board::RyzenLow, Board::RyzenHigh, Board::Intel] {
        for comes_back in [false, true] {
            let (before, after, frame) = boot(M { changes_mode: true, comes_back, ..arc_pc(board, ARC[6]) });
            clean(&after);
            if comes_back {
                assert!(after.own_mode_change, "{board:?}");
                untouched(&before, &after, frame);
            } else {
                assert_eq!(frame, after.f[after.gpu].bar(0x18), "{board:?}");
            }
        }
    }
}

#[test]
fn an_arc_card_changes_nothing_for_normal_and_the_report() {
    for card in [ARC[0], ARC[7]] {
        for key in ['n', 'r'] {
            let (before, after, frame) = boot(M { keys: VecDeque::from([(3, key)]), ..arc_pc(Board::RyzenHigh, card) });
            clean(&after);
            assert_eq!(after.writes, 0);
            untouched(&before, &after, frame);
            assert_eq!(after.started, (key == 'n').then_some(1));
        }
    }
}

#[test]
fn an_arc_card_whose_board_gave_the_window_already_is_left_alone() {
    for board in BOARDS {
        for card in [ARC[2], ARC[5]] {
            let (_, m, frame) = boot(arc_pc(board, card));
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
fn an_arc_cards_memory_and_sizes() {
    // It does not say its memory, or says none: the biggest it lists.
    for (says, lies) in [(None, true), (Some(0), false), (Some(u32::MAX), false)] {
        let mut m = arc_pc(Board::Intel, ARC[4]);
        m.register_lies = lies;
        m.radeon.as_mut().unwrap().says = says;
        let (_, after, _) = boot(m);
        clean(&after);
        assert_eq!(after.bar1_size(), 8 << 30, "{says:?}: {}", after.text);
    }
    // No size above 256 MB: left alone.
    let mut m = arc_pc(Board::Intel, ARC[4]);
    m.native = Some(8);
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(shown(&after).contains(crate::card::SMALL), "{}", after.text);
    untouched(&before, &after, frame);
}

#[test]
fn the_bridges_registers_move_from_wherever_they_are() {
    // Before the card's window, as on an Ivy Bridge server board; below 4 GB they stay.
    for (low, fails) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut m = arc_pc(Board::RyzenHigh, ARC[2]);
        let (s, r) = (m.slot, m.radeon.unwrap());
        let (up, home) = (r.up.unwrap(), m.f[m.gpu].bar(0x18));
        let at = if low { 0xfb80_0000 } else { home - (8 << 20) };
        m.f[up].bars.clear();
        bits64(&mut m.f[up], 0x10, at, 8 << 20);
        let w = bridge((0, 0, 0), 0, 0, Some((if low { home } else { at }, home + (256 << 20) - 1)));
        for o in [0x24, 0x28, 0x2c] {
            m.f[s].cfg.insert(o, w.cfg[&o]);
        }
        if low {
            // Not in the slot's window at all: the model's own check wants it there.
            m.f[up].cfg.insert(0x10, at as u32 | 4);
        }
        m.comes_back = fails;
        let (before, after, frame) = boot(m);
        assert!(after.bad.is_empty(), "{low} {fails}: {:#?}\n{}", after.bad, report(&after));
        if fails {
            untouched(&before, &after, frame);
        } else {
            assert!(after.big_when_started, "{}", after.text);
            assert_eq!(after.f[up].bar(0x10) == at, low, "{}", report(&after));
        }
    }
}

#[test]
fn an_arc_card_laid_out_differently_is_left_alone() {
    type Change = fn(&mut M);
    fn ids(m: &mut M, up: u32, down: u32) {
        let r = m.radeon.unwrap();
        m.f[r.up.unwrap()].cfg.insert(0, up);
        m.f[r.down.unwrap()].cfg.insert(0, down);
    }
    let ways: [(&str, Change, &str); 8] = [
        ("a riser with a switch", |m| ids(m, 0x8747_10b5, 0x8747_10b5), "behind a second bridge"),
        ("a pair that does not belong together", |m| ids(m, 0x4fa0_8086, 0xe2f0_8086), "behind a second bridge"),
        ("the same numbers from another maker", |m| ids(m, 0x4fa0_10b5, 0x4fa4_10b5), "behind a second bridge"),
        ("something else beside the card's bridges", |m| m.f.push(fun((0x11, 5, 0), 0x8168_10ec, 0x020000)), "behind a second bridge"),
        ("a chipset slot", |m| {
            let s = m.slot;
            m.f[s].at = (3, 0, 0);
            m.f.push(bridge((0, 1, 3), 0x43c6_1022, 3, None));
        }, "behind a second bridge"),
        ("the chip's registers in the window, as on a Pro B50", |m| {
            let (g, s, r) = (m.gpu, m.slot, m.radeon.unwrap());
            let at = m.f[g].bar(0x18) + (256 << 20);
            m.f[g].bars.clear();
            bits64(&mut m.f[g], 0x10, at, 16 << 20);
            m.f[g].bars.push((0x18, 256 << 20));
            let up = r.up.unwrap();
            m.f[up].bars.clear();
            bits64(&mut m.f[up], 0x10, at + (16 << 20), 8 << 20);
            for (p, end) in [(s, at + (24 << 20) - 1), (up, at + (16 << 20) - 1), (r.down.unwrap(), at + (16 << 20) - 1)] {
                let w = bridge((0, 0, 0), 0, 0, Some((at - (256 << 20), end)));
                m.f[p].cfg.insert(0x24, w.cfg[&0x24]);
            }
        }, "the firmware's screen needs them"),
        ("the sound's bridge with a window there", |m| {
            let i = m.f.len() - 1;
            let at = m.f[m.gpu].bar(0x18) + (240 << 20);
            let f = &m.f[i];
            m.f[i] = bridge(f.at, f.cfg[&0], f.at.0 as u32 + 2, Some((at, at + (1 << 20) - 1)));
        }, "cannot move"),
        ("the sound's own registers there", |m| {
            let at = m.f[m.gpu].bar(0x18) + (240 << 20);
            let i = m.gpu + 1;
            m.f[i].bars.clear();
            bits64(&mut m.f[i], 0x10, at, 0x4000);
        }, "cannot move"),
    ];
    for (name, change, says) in ways {
        let mut m = arc_pc(Board::RyzenHigh, ARC[2]);
        change(&mut m);
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(shown(&after).contains(says), "{name}:\n{}", after.text);
        assert_eq!((after.writes, after.started), (0, Some(1)), "{name}");
        untouched(&before, &after, frame);
    }
}

#[test]
fn an_arc_card_beside_another_card_both_get_their_window() {
    for board in BOARDS.into_iter().filter(|&b| b != Board::IntelOld) {
        for card in [ARC[2], ARC[4]] {
            for fails in [false, true] {
                let mut m = two_pc(board, mine(), (card.0, card.1, card.2, false));
                let (g, s) = (m.more[0].gpu, m.more[0].slot);
                let r = arc(&mut m, g, s, card, 0x20);
                (m.more[0].radeon, m.more[0].native, m.more[0].rebar_at) = (Some(r), Some(card.3), 0x420);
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
                assert_eq!(sizes, [8, 8], "{name}\n{}", report(&after));
                steps_stay_inside(&before, &after);
            }
        }
    }
}

#[test]
fn intels_arc_cards_are_known_and_others_are_not() {
    use crate::card::{Kind, family};
    for card in ARC {
        assert_eq!(family(0x8086, card.0 as u16).map(|f| f.kind), Some(Kind::Arc), "{}", card.1);
    }
    // Laptops', the Pro cards, graphics inside processors, the cards' own bridges and sound.
    for id in [0x5690, 0x5693, 0x56b1, 0xe211, 0xe212, 0x3e98, 0xa780, 0x64a0, 0x4fa0, 0xe2ff, 0x4f90] {
        assert!(family(0x8086, id).is_none(), "{id:#x}");
    }
}

/// A device of ACPI's, as a board has them for its slots.
fn acpi_device(name: &[u8; 4], adr: u32, inside: &[u8]) -> Vec<u8> {
    let body = [&name[..], b"\x08_ADR\x0c", &adr.to_le_bytes(), inside].concat();
    let len = body.len() + 2;
    [&[0x5b, 0x82, 0x40 | (len & 0xf) as u8, (len >> 4) as u8][..], &body].concat()
}

/// What the setup notes for the card of [`mine`] in the slot of [`Board::RyzenHigh`].
const SLEEP_NOTE: &str = "\\_SB_.PCI0.GPP8 03.1 06:00.0 10de:1e89\r\n";

/// The table for that, byte for byte as ACPICA's own interpreter ran it (acpiexec 20261217, with the tables of
/// the first real PC and a model of the card): it waited for the card, then wrote 4, 0x610 and 0xbc0.
const SLEEP_TABLE: &str = concat!(
    "535344544b010000026f57414c4c5359535245424152202001000000574c5359010000001046125c2f035f53425f50434930",
    "475050385b82431153524252085f414452005b8052435244000c000060f00a045b810b524352440352494453205b8052434d",
    "44000c040060f00a025b810b52434d440252434f4d105b8052535452000c100660f00a045b810b5253545203524f5652205b",
    "8052424152000cbc0b60f00a085b811052424152035253495a205243544c20144e085f50533008700a6460a2149060929352",
    "4944530cde10891e5b220a0a7660700a0a60a2490690609093524944530cde10891e92937b5243544c0c003f0000000c000d",
    "00005b220a327b52434f4d0cfdff000052434f4d7d524f56520c800b0000524f5652a0217b5253495a0c00000200007d7b52",
    "43544c0cffc0ffff000c000d00005243544c5b220a32766014065f50533308",
);

/// A PC whose Windows can be told how to wake the card.
fn sleeper() -> M {
    let mut m = pc(Board::RyzenHigh, mine());
    m.config = Some(0xf000_0000);
    m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"GPP7", 0x3_0000, &[]), acpi_device(b"GPP8", 0x3_0001, b"\x5b\x82\x0cD012\x08_ADR\x0a\xff")].concat();
    let id = m.f[m.gpu].cfg[&0] >> 16;
    m.parts[0].files.insert(crate::wake::NOTE.into(), SLEEP_NOTE.replace("1e89", &format!("{id:04x}")).into_bytes());
    m
}

#[test]
fn windows_gets_a_table_that_sets_the_card_up_again() {
    let (_, after, _) = boot(sleeper());
    clean(&after);
    assert!(after.big_when_started && after.tables_when_started == 1, "{}", report(&after));
    assert!(report(&after).contains("sets the card up again when the PC wakes"), "{}", report(&after));
    let t = &after.tables[0];
    assert_eq!(t.iter().map(|b| format!("{b:02x}")).collect::<String>(), SLEEP_TABLE);
    // A slot in one of the board's other tables, and the shorter path.
    let mut m = sleeper();
    m.ssdt = std::mem::take(&mut m.dsdt);
    assert_eq!(boot(m).1.tables_when_started, 1);
    // It is there before the one long beep and the start; where Windows comes back, it is taken back.
    let (before, after, frame) = boot(M { comes_back: true, ..sleeper() });
    assert!(after.bad.is_empty() && after.tables_when_started == 1 && after.tables == [vec![]], "{:?}", after.bad);
    untouched(&before, &after, frame);
}

#[test]
fn without_certainty_there_is_no_table_and_all_else_is_as_before() {
    type Change = fn(&mut M);
    let note = |m: &mut M, text: &str| _ = m.parts[0].files.insert(crate::wake::NOTE.into(), text.into());
    let id = |m: &M| format!("{:04x}", m.f[m.gpu].cfg[&0] >> 16);
    let ways: [(&str, Change); 10] = [
        ("no note of the setup", |m| _ = m.parts[0].files.remove(crate::wake::NOTE)),
        ("do not fit the setup's note", |m| m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"GPP8", 0x3_0000, &[])].concat()),
        ("do not fit the setup's note", |m| m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG0", 0x3_0001, &[])].concat()),
        // The slot is there, but not what it is in: the note of another PC.
        ("do not fit the setup's note", |m| m.dsdt = [acpi_device(b"PC00", 0, &[]), acpi_device(b"GPP8", 0x3_0001, &[])].concat()),
        // A device for the card already.
        ("do not fit the setup's note", |m| m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"GPP8", 0x3_0001, &acpi_device(b"PEGP", 0, &[]))].concat()),
        ("do not fit the setup's note", |m| m.dsdt = [&acpi_device(b"PCI0", 0, &[])[..], &acpi_device(b"GPP8", 0x3_0001, &[])[..12]].concat()),
        ("this BIOS takes no table", |m| m.no_tables = true),
        ("the BIOS did not take it", |m| m.table_fails = 9),
        ("not to be found in memory", |m| m.config_off = true),
        ("not to be found in memory", |m| m.hole = Some(crate::pc::Range { base: 0xf060_0000, limit: 0xf060_0fff })),
    ];
    let notes: [(&str, &str); 8] = [
        ("for another card or slot", "\\_SB_.PCI0.GPP8 03.1 07:00.0 10de:ID"),
        ("for another card or slot", "\\_SB_.PCI0.GPP8 01.1 06:00.0 10de:ID"),
        ("for another card or slot", "\\_SB_.PCI0.GPP8 03.1 06:00.0 10de:2489"),
        ("for another card or slot", "\\_SB_.PCI0.GPP8"),
        ("not to be understood", "\\_SB_.PCI0.GPP 03.1 06:00.0 10de:ID"),
        ("not to be understood", "\\_SB_.PCI0.gpp8 03.1 06:00.0 10de:ID"),
        ("not to be understood", "\\_GPE.PCI0.GPP8 03.1 06:00.0 10de:ID"),
        ("no note of the setup", "_SB_.PCI0.GPP8 03.1 06:00.0 10de:ID"),
    ];
    let mut all: Vec<(&str, M)> = ways.iter().map(|(says, change)| {
        let mut m = sleeper();
        change(&mut m);
        (*says, m)
    }).collect();
    all.extend(notes.iter().map(|(says, text)| {
        let mut m = sleeper();
        let id = id(&m);
        note(&mut m, &text.replace("ID", &id));
        (*says, m)
    }));
    for (says, m) in all {
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started && after.tables.is_empty(), "{says}: {}", report(&after));
        assert!(report(&after).contains(says), "{says}: {}", report(&after));
    }
    // Nothing of it without the big window, and none on a laptop.
    let mut m = sleeper();
    m.keys.push_back((3, 'N'));
    let (_, after, _) = boot(m);
    assert!(after.started == Some(1) && after.tables.is_empty());
    let mut m = sleeper();
    m.profile = 2;
    m.keys.push_back((3, '\r'));
    let (_, after, _) = boot(m);
    assert!(after.big_when_started && after.tables.is_empty() && report(&after).contains("no table for waking: this is a laptop"));
}

/// The same for a board with a device `PEGP` for the card: put together by another program out of the table above,
/// and run by ACPICA's interpreter with the tables of a real Intel board.
const TABLE_IN_THEIRS: &str = concat!(
    "5353445441010000020257414c4c5359535245424152202001000000574c535901000000104c115c2f045f53425f50434930",
    "50454730504547505b8052435244000c000060f00a045b810b524352440352494453205b8052434d44000c040060f00a025b",
    "810b52434d440252434f4d105b8052535452000c100660f00a045b810b5253545203524f5652205b8052424152000cbc0b60",
    "f00a085b811052424152035253495a205243544c20144e085f50533008700a6460a21490609293524944530cde10891e5b22",
    "0a0a7660700a0a60a2490690609093524944530cde10891e92937b5243544c0c003f0000000c000d00005b220a327b52434f",
    "4d0cfdff000052434f4d7d524f56520c800b0000524f5652a0217b5253495a0c00000200007d7b5243544c0cffc0ffff000c",
    "000d00005243544c5b220a32766014065f50533308",
);

/// A PC whose board has a device for the card in its slot, with that in it.
fn theirs(inside: &[u8]) -> M {
    let mut m = sleeper();
    let id = m.f[m.gpu].cfg[&0] >> 16;
    let note = format!("\\_SB_.PCI0.PEG0.PEGP 03.1 06:00.0 10de:{id:04x} card\r\n");
    m.parts[0].files.insert(crate::wake::NOTE.into(), note.into_bytes());
    let card = acpi_device(b"PEGP", 0, inside);
    m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG1", 0x1_0001, &acpi_device(b"PEGP", 0, &[])), acpi_device(b"PEG0", 0x3_0001, &card)].concat();
    m
}

/// `Scope`, or a method, or anything else with a length and a name.
fn acpi_block(op: u8, name: &[u8], inside: &[u8]) -> Vec<u8> {
    let len = name.len() + inside.len() + 2;
    [&[op, 0x40 | (len & 0xf) as u8, (len >> 4) as u8][..], name, inside].concat()
}

#[test]
fn a_boards_own_device_for_the_card_gets_what_it_lacks() {
    // What such boards have there: a wake event, a slot number, a device on the card.
    let plain = [&b"\x08_SUN\x01"[..], &acpi_block(0x14, b"_PRW", &[0, 0xa4, 0]), &acpi_device(b"HDAU", 1, &[])].concat();
    for inside in [&[][..], &plain] {
        let (_, after, _) = boot(theirs(inside));
        clean(&after);
        assert!(after.big_when_started && after.tables_when_started == 1, "{}", report(&after));
        assert!(report(&after).contains("when the PC wakes, in the board's own entry for it"));
        assert_eq!(after.tables[0].iter().map(|b| format!("{b:02x}")).collect::<String>(), TABLE_IN_THEIRS);
    }
    // The slot in one table, and the card added to it in another.
    let mut m = theirs(&[]);
    m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG0", 0x3_0001, &[])].concat();
    m.ssdt = acpi_block(0x10, b"\\/\x03_SB_PCI0PEG0", &acpi_device(b"PEGP", 0, &[]));
    assert_eq!(boot(m).1.tables_when_started, 1);
}

#[test]
fn power_for_the_card_in_another_slot_is_not_ours() {
    // As on the board of issue 32: every slot's card is a PEGP, and only one the card is not in does something
    // about power. In the four ways to write that.
    let power = acpi_block(0x14, b"_PS0", &[0]);
    let ways: [(&str, Vec<u8>); 5] = [
        ("a scope in the slot's", acpi_block(0x10, b"\\/\x03_SB_PCI0PEG1", &acpi_block(0x10, b"PEGP", &power))),
        ("a scope in the slot's, in the bus's", acpi_block(0x10, b"\\._SB_PCI0", &acpi_block(0x10, b"PEG1", &acpi_block(0x10, b"PEGP", &power)))),
        ("the way in the name", acpi_block(0x10, b"\\/\x04_SB_PCI0PEG1PEGP", &power)),
        ("a short way in the name", acpi_block(0x10, b"\\._SB_PCI0", &acpi_block(0x10, b".PEG1PEGP", &power))),
        ("all in the method's name", acpi_block(0x14, b"\\/\x05_SB_PCI0PEG1PEGP_PS0", &[0])),
    ];
    for (what, ssdt) in ways {
        let mut m = theirs(&[]);
        m.ssdt = ssdt;
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started && after.tables_when_started == 1, "{what}: {}", report(&after));
    }
    // In the slot's own device, too.
    let mut m = theirs(&[]);
    m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG1", 0x1_0001, &acpi_device(b"PEGP", 0, &power)), acpi_device(b"PEG0", 0x3_0001, &acpi_device(b"PEGP", 0, &[]))].concat();
    assert_eq!(boot(m).1.tables_when_started, 1);
}

#[test]
fn a_boards_own_device_that_does_more_is_left_alone() {
    type Change = fn(&mut M);
    fn add(m: &mut M, way: &[u8], inside: &[u8]) {
        m.ssdt = acpi_block(0x10, way, inside);
    }
    let ways: [(&str, Change); 18] = [
        ("power, in a scope of the slot's", |m| add(m, b"\\/\x03_SB_PCI0PEG0", &acpi_block(0x10, b"PEGP", &acpi_block(0x14, b"_PS0", &[0])))),
        ("power, in ours inside of another slot's", |m| {
            add(m, b"\\/\x03_SB_PCI0PEG1", &acpi_block(0x10, b"\\/\x04_SB_PCI0PEG0PEGP", &acpi_block(0x14, b"_PS0", &[0])));
        }),
        ("power, in our slot's inside of another's", |m| {
            add(m, b"\\/\x03_SB_PCI0PEG1", &acpi_block(0x10, b"\\/\x03_SB_PCI0PEG0", &acpi_block(0x10, b"PEGP", &acpi_block(0x14, b"_PS0", &[0]))));
        }),
        ("power, one up from another slot", |m| add(m, b"\\/\x03_SB_PCI0PEG1", &acpi_block(0x10, b"^PEGP", &acpi_block(0x14, b"_PS0", &[0])))),
        ("power, in nothing", |m| add(m, b"PEGP", &acpi_block(0x14, b"_PS0", &[0]))),
        // No PEGP of its own in there: the name means the one outside, which is ours.
        ("power, from a device beside the card", |m| {
            let hdau = acpi_device(b"HDAU", 1, &acpi_block(0x10, b"PEGP", &acpi_block(0x14, b"_PS0", &[0])));
            m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG0", 0x3_0001, &[acpi_device(b"PEGP", 0, &[]), hdau].concat())].concat();
        }),
        ("power, for a slot without a card", |m| {
            m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG2", 0x1_0002, &[]), acpi_device(b"PEG0", 0x3_0001, &acpi_device(b"PEGP", 0, &[]))].concat();
            add(m, b"\\/\x04_SB_PCI0PEG2PEGP", &acpi_block(0x14, b"_PS0", &[0]));
        }),
        ("a method for power", |m| *m = theirs(&acpi_block(0x14, b"_PS0", &[0]))),
        ("a method for sleep alone", |m| *m = theirs(&acpi_block(0x14, b"_PS3", &[0]))),
        ("switches for power", |m| *m = theirs(b"\x08_PR3\x12\x02\x00")),
        ("a name that the table has too", |m| *m = theirs(b"\x08RCTL\x00")),
        ("power, added in another table", |m| m.ssdt = acpi_block(0x10, b"\\/\x04_SB_PCI0PEG0PEGP", &acpi_block(0x14, b"_PS0", &[0]))),
        ("power, with the whole path in the name", |m| m.ssdt = acpi_block(0x14, b"\\/\x05_SB_PCI0PEG0PEGP_PS3", &[0])),
        ("no device for the card in this slot", |m| {
            m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG0", 0x3_0001, &[]), acpi_device(b"PEG1", 0x1_0001, &acpi_device(b"PEGP", 0, &[]))].concat();
        }),
        ("a device for another function", |m| m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG0", 0x3_0001, &acpi_device(b"PEGP", 1, &[]))].concat()),
        ("the slot is another", |m| m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"PEG0", 0x3_0000, &acpi_device(b"PEGP", 0, &[]))].concat()),
        ("nothing above the slot", |m| m.dsdt = acpi_device(b"PEG0", 0x3_0001, &acpi_device(b"PEGP", 0, &[]))),
        // The note says there is nothing for the card, but there is.
        ("an old note", |m| {
            let id = m.f[m.gpu].cfg[&0] >> 16;
            m.parts[0].files.insert(crate::wake::NOTE.into(), format!("\\_SB_.PCI0.PEG0 03.1 06:00.0 10de:{id:04x}").into_bytes());
        }),
    ];
    for (what, change) in ways {
        let mut m = theirs(&[]);
        change(&mut m);
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started && after.tables.is_empty(), "{what}: {}", report(&after));
        assert!(report(&after).contains("no table for waking: the PC's own tables do not fit the setup's note"), "{what}: {}", report(&after));
    }
}

#[test]
fn a_newer_card_gets_no_table_as_it_needs_none() {
    let mut m = native_pc(Board::RyzenHigh, rtx_3080());
    let id = m.f[m.gpu].cfg[&0] >> 16;
    m.config = Some(0xf000_0000);
    m.dsdt = [acpi_device(b"PCI0", 0, &[]), acpi_device(b"GPP8", 0x3_0001, &[])].concat();
    m.parts[0].files.insert(crate::wake::NOTE.into(), format!("Some words\n\\_SB_.PCI0.GPP8 03.1 06:00.0 10de:{id:04x}").into_bytes());
    let (_, after, _) = boot(m);
    clean(&after);
    // Not a word that Scorpion's Rebar Games would warn of.
    assert!(after.big_when_started && after.tables.is_empty());
    assert!(report(&after).contains("no table needed") && !report(&after).contains(crate::wake::NO_TABLE), "{}", report(&after));
}

#[test]
fn a_gtx_10_gets_no_table_and_the_report_says_so() {
    let mut m = sleeper();
    let g = m.gpu;
    m.f[g].cfg.insert(0, 0x1b06_10de);
    m.card_mb = 11264;
    m.pascal = Some(pascal(&mut m, g, 0, 11264));
    m.keys = yes();
    let (_, after, _) = boot(m);
    assert!(after.big_when_started && after.tables.is_empty(), "{}", after.text);
    assert!(report(&after).contains("no table for waking: there is none for such a card yet"), "{}", report(&after));
}

#[test]
fn a_slot_is_found_in_acpis_code_only_as_a_whole() {
    let slot = acpi_device(b"GPP8", 0x3_0001, &[]);
    let has = |code: &[u8]| crate::pc::device_in(code, b"GPP8", crate::pc::Like::Empty(0x3_0001));
    assert!(has(&slot) && has(&[b"\x5b\x82".as_slice(), &slot, b"\x5b"].concat()));
    // Its own address comes first; every other length and number.
    assert!(has(b"\x5b\x82\x0fGPP8\x08_ADR\x0c\x01\x00\x03\x00"));
    assert!(crate::pc::device_in(b"\x5b\x82\x0bGPP8\x08_ADR\x01", b"GPP8", crate::pc::Like::Empty(1)));
    // Its name with the way to it, and a name alone.
    let long: [&[u8]; 4] = [b"\\.PCI0GPP8", b"^GPP8", b"\\/\x03_SB_PCI0GPP8", b"\\^^GPP8"];
    for name in long {
        let code = [&[0x5b, 0x82, (name.len() + 11) as u8][..], name, b"\x08_ADR\x0c\x01\x00\x03\x00"].concat();
        assert!(has(&code) && crate::pc::device_in(&code, b"GPP8", crate::pc::Like::Any) && !crate::pc::device_in(&code, b"PCI0", crate::pc::Like::Any), "{name:?}");
    }
    for name in [&b"/"[..], b"/\x00GPP8", b"/\x09GPP8", b".GPP8", b"\\"] {
        assert!(!crate::pc::device_in(&[&[0x5b, 0x82, (name.len() + 1) as u8][..], name].concat(), b"GPP8", crate::pc::Like::Any), "{name:?}");
    }
    assert!(!has(b"") && !has(b"\x5b\x82") && !has(b"\x5b\x82\xff\xff\xff\xffGPP8"));
    for n in 0..slot.len() {
        assert!(!has(&slot[..n]), "{n}");
    }
}

// Boards without Above 4G Decoding, or with it off.

/// How a board's own tables list the addresses for its cards.
fn crs() -> Vec<u8> {
    acpi_block(0x14, b"_CRS", b"\x08\xa4BUF0")
}

/// A DSDT's code as boards have it: names, a region with its fields, a method, then `\_SB` with the PCI bus and
/// what is `inside` it, and `after` that.
fn board_code(inside: &[&[u8]], after: &[&[u8]]) -> Vec<u8> {
    let bus = |inside: &[u8]| {
        let body = [&b"PCI0\x08_HID\x0c\x41\xd0\x0a\x08\x08_CID\x0c\x41\xd0\x0a\x03\x08BUF0\x11\x05\x0a\x02\x79\x00"[..], inside].concat();
        let len = body.len() + 2;
        [&[0x5b, 0x82, 0x40 | (len & 0xf) as u8, (len >> 4) as u8][..], &body].concat()
    };
    let sb = acpi_block(0x10, b"\\_SB_", &[&b"\x08PR00\x12\x04\x01\x0a\x05"[..], &acpi_device(b"PWRB", 0, b"\x08_CRS\x11\x05\x0a\x02\x79\x00"), &bus(&inside.concat())].concat());
    [&b"\x08SS1_\x00\x15\x5c\x2f\x03_SB_PCI0PEG0\x06\x00\x5b\x80GNVS\x00\x0c\x00\x00\x00\x80\x0b\x00\x01\x5b\x81\x10GNVS\x03OSYS\x10OSYT\x08"[..], &acpi_block(0x14, b"_PTS", b"\x01\xa3"), &sb, &after.concat()].concat()
}

/// A PC whose BIOS has nothing above 4 GB, with the card of [`mine`]: Intel, or a Ryzen that passes the
/// addresses above the memory on to the card all the same. The keys: at the menu, and below the warning.
fn no_4g(intel: bool) -> M {
    let mut m = pc(Board::RyzenLow, mine());
    m.roots.clear();
    m.f.retain(|f| f.at.0 != 8 && f.at != (0, 8, 1));
    if intel {
        (m.cpu, m.bits) = (Cpu::Intel, 39);
        m.f[0] = fun((0, 0, 0), 0x3e30_8086, 0x060000);
        m.f[0].cfg.extend([(0xa8, 0x4000_0001), (0xac, 8)]);
    }
    (m.profile, m.keys, m.cores) = (1, yes(), 3);
    m.dsdt = board_code(&[&crs()], &[]);
    m
}

/// Limine, with an entry of the firmware's.
fn limine(m: &mut M) {
    m.parts[1].files.insert("\\EFI\\LIMINE\\LIMINE_X64.EFI".into(), vec![1]);
    let path = [hd_node(1), file_node("\\EFI\\LIMINE\\LIMINE_X64.EFI"), end_node()];
    entries(m, &[(1, load_option(true, "Limine", &path, &[]))]);
}

/// Starts what is not Windows on `m`, which has both or that alone.
fn start_the_other(mut m: M, big: char) -> (M, M, u64) {
    let list = shown(&boot(M { keys: [(3, 'n')].into(), ..m.clone() }).1);
    // Its number in the list, where there is one.
    let place = if list.contains("This PC can start: Windows") { '2' } else { '1' };
    m.keys = [(3, big), (3, big), (3, place)].into();
    let (before, after, frame) = boot(m);
    clean(&after);
    assert_ne!(after.started_file.as_deref(), Some(WINDOWS_FILE), "{}", after.text);
    (before, after, frame)
}

#[test]
fn without_above_4g_decoding_an_nvidia_card_starts_linux_with_the_window() {
    let other: [fn(&mut M); 2] = [|m| linux(m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]), limine];
    for add in other {
        for alone in [true, false] {
            let mut m = no_4g(true);
            add(&mut m);
            if alone {
                m.parts[1].files.remove(WINDOWS_FILE);
            }
            let (_, after, _) = start_the_other(m, '\r');
            let text = shown(&after);
            assert!(after.started.is_some() && after.big_when_started, "{alone}: {text}");
            assert!(text.contains("It works with Windows and Linux on about 15 PCs so far, four of them with an AMD processor."), "{text}");
        }
    }
    // Windows beside it still gets the window.
    let mut m = no_4g(true);
    other[0](&mut m);
    let list = shown(&boot(M { keys: [(3, 'n')].into(), ..m.clone() }).1);
    let place = if list.contains("This PC can start: Windows") { '1' } else { '2' };
    m.keys = [(3, '\r'), (3, '\r'), (3, place)].into();
    let (_, after, _) = boot(m);
    assert!(after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE), "{}", after.text);
}

#[test]
fn without_above_4g_decoding_an_arc_card_starts_linux_as_always() {
    let mut m = without_room(arc_pc(Board::RyzenLow, ARC[0]));
    // Windows gets the window there, so that it is Linux that makes the difference.
    let (_, after, _) = boot(m.clone());
    assert!(after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE), "{}", after.text);
    limine(&mut m);
    let (before, after, frame) = start_the_other(m, '\r');
    let text = shown(&after);
    assert!(after.started.is_some() && !after.big_when_started && after.writes == 0 && after.tables.is_empty(), "{text}");
    assert!(text.contains("there it works with Windows only so far on this card") && text.contains("as always."), "{text}");
    assert!(report(&after).contains("no big window: nothing lies above 4 GB on this PC, and there it works with Windows only so far on this card"), "{}", report(&after));
    untouched(&before, &after, frame);
}

#[test]
fn macos_through_opencore_starts_with_the_small_window() {
    let oc = "\\EFI\\OC\\OpenCore.efi";
    // Named by an entry; as the disk's fallback program, also with GRUB beside it; its own starter.
    for (file, more) in [(oc, None), ("\\EFI\\BOOT\\BOOTX64.EFI", None), ("\\EFI\\BOOT\\BOOTX64.EFI", Some("\\EFI\\BOOT\\grub.cfg")), ("\\EFI\\OC\\Bootstrap\\Bootstrap.efi", None)] {
        for has_room in [true, false] {
            let mut m = if has_room { amd_pc(Board::RyzenLow, AMD[0]) } else { amd_no_4g(AMD[0]) };
            m.parts[1].files.remove(WINDOWS_FILE);
            for f in [Some(oc), Some(file), more].into_iter().flatten() {
                m.parts[1].files.insert(f.into(), vec![1]);
            }
            entries(&mut m, &[(1, load_option(true, "OpenCore", &[hd_node(1), file_node(file), end_node()], &[]))]);
            let (before, after, frame) = start_the_other(m, '\r');
            let text = shown(&after);
            assert!(after.started.is_some() && !after.big_when_started && after.writes == 0 && after.tables.is_empty(), "{file} {has_room}: {text}");
            assert!(text.contains("this starts macOS, which works for sure with the small window only"), "{text}");
            assert!(report(&after).contains("OpenCore (Mac)") && report(&after).contains("no big window: OpenCore starts macOS"), "{}", report(&after));
            untouched(&before, &after, frame);
        }
    }
    // Windows on the same disk gets its window.
    let mut m = pc(Board::Intel, mine());
    m.parts[1].files.insert(oc.into(), vec![1]);
    m.parts[1].files.insert("\\EFI\\BOOT\\BOOTX64.EFI".into(), vec![1]);
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE), "{}", after.text);
}

#[test]
fn systems_that_no_entry_names_are_found_by_their_files() {
    let own = "\\EFI\\BOOT\\BOOTX64.EFI";
    let there: &[(&[&str], &str)] = &[
        (&["\\EFI\\limine\\limine_x64.efi", own, "\\limine.conf"], "limine (Linux): \\EFI\\limine\\limine_x64.efi"),
        (&["\\EFI\\steamos\\steamcl.efi", own], "steamos (Linux): \\EFI\\steamos\\steamcl.efi"),
        (&["\\EFI\\refind\\refind_x64.efi"], "refind (Linux): \\EFI\\refind\\refind_x64.efi"),
        (&["\\EFI\\zbm\\VMLINUZ.EFI"], "zbm (Linux): \\EFI\\zbm\\vmlinuz.efi"),
        (&[own, "\\grub\\grub.cfg"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
        (&[own, "\\EFI\\BOOT\\limine.conf"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
        (&[own, "\\boot\\limine\\limine.conf"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
        (&[own, "\\boot\\limine.conf"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
        (&[own, "\\limine\\limine.conf"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
        (&[own, "\\limine.conf"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
        (&[own, "\\EFI\\BOOT\\refind.conf"], "Linux (Linux): \\EFI\\BOOT\\BOOTX64.EFI"),
    ];
    for (files, line) in there {
        let mut m = pc(Board::Intel, mine());
        m.parts[1].files.clear();
        for f in *files {
            m.parts[1].files.insert((*f).into(), vec![1]);
        }
        entries(&mut m, &[]);
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(report(&after).contains("systems to start: 1") && report(&after).contains(line), "{line}\n{}", report(&after));
        assert!(after.big_when_started && after.started == Some(1), "{line}\n{}", after.text);
    }
    // Windows stays the first beside them.
    let mut m = pc(Board::Intel, mine());
    m.parts[1].files.insert("\\EFI\\limine\\limine_x64.efi".into(), vec![1]);
    entries(&mut m, &[]);
    let (_, after, _) = boot(m);
    clean(&after);
    assert_eq!((after.started_file.as_deref(), after.big_when_started), (Some(WINDOWS_FILE), true), "{}", after.text);
}

/// An AMD card on a board with nothing above 4 GB, laid out as [`no_4g`].
fn amd_no_4g(card: Amd) -> M {
    without_room(amd_pc(Board::RyzenLow, card))
}

/// The PC `m`, a [`Board::RyzenLow`] with a card that has bridges of its own or none, with nothing above 4 GB.
fn without_room(mut m: M) -> M {
    let other = no_4g(true);
    let stays = |f: &Fun| f.at.0 != 8 && f.at != (0, 8, 1);
    // The card's own bridges are known by their place in the list.
    let moved = |i: usize| m.f[..i].iter().filter(|f| stays(f)).count();
    let radeon = m.radeon.clone().map(|r| Radeon { up: r.up.map(moved), down: r.down.map(moved), ..r });
    (m.gpu, m.slot) = (moved(m.gpu), moved(m.slot));
    m.radeon = radeon;
    m.f.retain(stays);
    m.roots.clear();
    m.f[0] = other.f[0].clone();
    (m.cpu, m.bits, m.profile, m.dsdt, m.keys, m.cores) = (Cpu::Intel, 39, 1, other.dsdt, yes(), 3);
    m
}

/// An RX 580 beside an RTX 2060, on that same board.
fn amd_beside_nvidia() -> M {
    let card = AMD[0];
    let mut m = two_pc(Board::RyzenLow, mine(), (card.0, card.1, card.2, false));
    let (g, s) = (m.more[0].gpu, m.more[0].slot);
    let r = amd(&mut m, g, s, card, 0x20);
    (m.more[0].radeon, m.more[0].native, m.more[0].rebar_at) = (Some(r), Some(card.3), 0x200);
    let other = no_4g(true);
    let gone = [m.f.iter().position(|f| f.at == (0, 8, 1)).unwrap(), m.f.iter().position(|f| f.at == (8, 0, 3)).unwrap()];
    m.f[gone[0]] = bridge((0, 8, 1), 0x1484_1022, 8, None);
    m.f[gone[1]] = fun((8, 0, 3), 0x149c_1022, 0x0c0330);
    m.f[0] = other.f[0].clone();
    m.roots.clear();
    (m.cpu, m.bits, m.profile, m.dsdt, m.keys, m.cores) = (Cpu::Intel, 39, 1, other.dsdt, yes(), 3);
    m
}

#[test]
fn without_above_4g_decoding_an_amd_card_starts_linux_with_the_window() {
    let start = |m: M, file: &str| {
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started, "{file}: {}", after.text);
        assert_eq!(after.started_file.as_deref(), Some(file), "{}", after.text);
        let text = shown(&after);
        assert!(text.contains("It works with Windows and Linux on about 15 PCs so far, four of them with an AMD processor."), "{text}");
        assert!(text.contains("with the window"), "{text}");
    };
    for card in AMD {
        let mut m = amd_no_4g(card);
        m.parts[1].files.remove(WINDOWS_FILE);
        linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
        start(m, "\\EFI\\ubuntu\\shimx64.efi");
    }
    let mut m = amd_no_4g(AMD[0]);
    m.parts[1].files.remove(WINDOWS_FILE);
    limine(&mut m);
    start(m, "\\EFI\\LIMINE\\LIMINE_X64.EFI");
    // Windows opens both, and Linux does.
    let (_, after, _) = boot(amd_beside_nvidia());
    clean(&after);
    assert!(after.big_when_started && after.gpus().iter().all(|g| after.bar1_size_of(g) > 256 << 20), "{}", report(&after));
    let mut m = amd_beside_nvidia();
    linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
    let (_, after, _) = start_the_other(m, '\r');
    assert!(after.big_when_started && after.gpus().iter().all(|g| after.bar1_size_of(g) > 256 << 20), "{}", report(&after));
}

#[test]
fn while_a_system_runs_drawing_goes_to_the_new_place() {
    let machine = || {
        let mut m = pc(Board::Intel, mine());
        m.parts[1].files.clear();
        linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi"]);
        m
    };
    let mut m = machine();
    m.blt_check = 2;
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && !after.own_blt, "{}", after.text);
    assert!(report(&after).contains("the drawing goes to the new place: 1 screen"), "{}", report(&after));
    let mut m = machine();
    (m.blt_check, m.comes_back) = (2, true);
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(after.own_blt, "{}", after.text);
    let text = shown(&after);
    assert!(text.contains("Linux did not start") && text.contains("Everything was put back"), "{text}");
    untouched(&before, &after, frame);
    let mut m = pc(Board::Intel, mine());
    m.blt_check = 1;
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.own_blt && after.big_when_started && after.started_file.as_deref() == Some(WINDOWS_FILE), "{}", after.text);
    assert!(report(&after).contains("the drawing goes to the new place: 0 screens"), "{}", report(&after));
    for name in ["format", "line", "size", "hole"] {
        let mut m = machine();
        match name {
            "format" => m.format = Some(2),
            "line" => m.per_line = Some(10),
            // In the middle of the screen's new place, behind everything else that is looked at there.
            "hole" => m.hole = Some(crate::pc::Range { base: 0x62_0040_0000, limit: 0x62_005f_ffff }),
            _ => m.frame_bytes = Some(4),
        }
        m.blt_check = 1;
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.own_blt, "{name}: {}", after.text);
        assert!(report(&after).contains("the drawing goes to the new place: 0 screens"), "{name}: {}", report(&after));
    }
}

/// The table for that, byte for byte as ACPICA's own interpreter ran it (acpiexec 20261217) with the tables of 65
/// real boards, from Intel's H61 to its Z790 and AMD's 970 to its X670E: the answer of the board's own `_CRS`, and
/// in it this place, in the entry that was empty, or as one more.
const PLACE_TABLE: &str = concat!(
    "535344544401000002af57414c4c5359535257494e444f5701000000574c535901000000104f115c2e5f53425f5043493008",
    "5352574e11330a308a2b00000c030000000000000000000000000a000000ffffff030c000000000000000000000000000004",
    "020000007900141e53524f520b700060706a61a20f6176617d60838868726961000060a460144a0b5f435253087053524352",
    "60700061a2410a9561876070838860610062a00693620a79a5a04f077b620a8000a048059093620a8a909383886072610a01",
    "00000a2b9383886072610a03000000a038919253524f526072610a26000a0853524f526072610a12000a04700063a2179563",
    "0a2e7083885352574e6300886072616300007563a4607261720a037d83886072610a0100007983886072610a0200000a0800",
    "000061a10c726172017b620a07000061a484605352574e00",
);

const OLD_NAME: &[u8] = b"_CRS\x08\xa4BUF0";
const NEW_NAME: &[u8] = b"SRCR\x08\xa4BUF0";

fn sum(b: &[u8]) -> u8 {
    b.iter().fold(0, |s, &b| s.wrapping_add(b))
}

fn has(b: &[u8], what: &[u8]) -> usize {
    b.windows(what.len()).filter(|w| *w == what).count()
}

#[test]
fn a_board_with_nothing_above_4_gb_gets_its_window_and_the_system_hears_of_the_place() {
    for (intel, two) in [(true, false), (false, false), (true, true)] {
        let (before, after, _) = boot(M { two_dsdts: two, ..no_4g(intel) });
        clean(&after);
        let name = format!("intel {intel}, two {two}");
        assert!(after.big_when_started && after.started == Some(1), "{name}: {}", after.text);
        assert_eq!((after.f[after.gpu].bar(0x14), after.bar1_size() >> 30), (0xa_0000_0000, 8), "{name}: {}", report(&after));
        steps_stay_inside(&before, &after);
        let text = shown(&after);
        assert!(text.contains("Nothing lies above 4 GB on this PC") && text.contains("Above 4G Decoding and it is off, turn that on instead"), "{name}: {text}");
        assert!(report(&after).contains("the system is told that 0xa00000000-0xc03ffffff is for cards on PCI0"), "{name}: {}", report(&after));
        // The new table, and in the board's own one name, with the sum right again: in each place there is.
        assert_eq!(after.tables[0].iter().map(|b| format!("{b:02x}")).collect::<String>(), PLACE_TABLE, "{name}");
        assert_eq!((after.tables_when_started, after.dsdts_when_started.len()), (1, 1 + usize::from(two)), "{name}");
        for t in &after.dsdts_when_started {
            assert_eq!((has(t, NEW_NAME), has(t, OLD_NAME), has(t, b"_CRS"), t.len()), (1, 0, 1, 36 + after.dsdt.len()), "{name}");
            let own = [&t[..9], &[0], &t[10..36], &after.dsdt].concat();
            assert_eq!(sum(t), sum(&own), "{name}: the sum");
            assert_eq!(t[..9], own[..9], "{name}");
        }
    }
}

#[test]
fn a_board_with_nothing_above_4_gb_gets_everything_back_where_the_system_comes_back() {
    type Change = fn(&mut M);
    // What fails; what the screen says; whether the window was opened at all.
    let ways: [(&str, Change, &str, bool); 7] = [
        ("Windows comes back", |m| m.comes_back = true, "Windows did not start", true),
        ("Windows comes back, two tables", |m| (m.comes_back, m.two_dsdts) = (true, true), "Windows did not start", true),
        ("the new address is dead", |m| m.dead = true, "did not answer at the new address", true),
        ("the BIOS takes no table", |m| m.no_tables = true, "this BIOS takes no table", false),
        ("the BIOS does not want this one", |m| m.table_fails = 0x8000_0000_0000_0009, "did not take the table with the place", false),
        ("the board's table is locked", |m| m.locked = true, "could not be changed in memory", false),
        ("the first of two is locked", |m| (m.locked, m.two_dsdts) = (true, true), "could not be changed in memory", false),
    ];
    for intel in [true, false] {
        for (name, change, says, opened) in ways {
            let mut m = no_4g(intel);
            change(&mut m);
            let (before, after, frame) = boot(m);
            clean(&after);
            assert!(shown(&after).contains(says) && shown(&after).contains("Everything was put back"), "{name}: {}", after.text);
            assert_eq!((after.writes != 0, after.waiting), (opened, true), "{name}: {}", after.text);
            untouched(&before, &after, frame);
            assert!(after.tables.iter().all(Vec::is_empty), "{name}");
            for &at in &after.dsdts {
                let t = table_at(at);
                assert!(t[36..] == after.dsdt && t[9] == 0, "{name}: the board's table");
            }
            assert!(after.parts[0].files.contains_key(FAILED_FILE), "{name}: the next start must know");
        }
    }
}

#[test]
fn a_board_that_caches_everything_there_gets_its_window_with_the_cache_kept_out() {
    // Issue 21: an Intel board of 2017 with a newer processor; the same on a Ryzen, with two cards, and with one core.
    for (name, m) in [("intel", no_4g(true)), ("ryzen", no_4g(false)), ("two cards", two_cards_no_4g()), ("one core", M { cores: 0, ..no_4g(true) })] {
        let plain = boot(m.clone()).1;
        clean(&plain);
        assert!((plain.asked, plain.space, plain.pairs.len()) == (0, None, 0) && !report(&plain).contains("cache"), "{name}: {}", report(&plain));
        let (before, after, _) = boot(M { cached: true, ..m });
        clean(&after);
        assert!(after.big_when_started && after.started == Some(1), "{name}: {}", after.text);
        // The same places as on a board without that, and the cache kept out of all the system is told of, and
        // of nothing else.
        assert_eq!((&after.f, after.asked), (&plain.f, 1), "{name}");
        let r = after.space.expect("the firmware was told");
        let size = |mask: u64| 1u64 << (mask >> 12 << 12).trailing_zeros();
        assert_eq!((after.pairs[0].0, after.pairs.iter().map(|p| size(p.1)).sum()), (r.base, r.limit - r.base + 1), "{name}");
        for t in [
            format!("the system is told that {:#x}-{:#x} is for cards", r.base, r.limit),
            format!("step: the BIOS is asked to keep the cache out of {:#x}-{:#x}", r.base, r.limit),
            "the processor's memory types: 6, 0x80000000-0xffffffff 0; 1 of 8 pairs in use".into(),
            format!("; {} of 8 pairs in use", 1 + after.pairs.len()),
            format!(", {:#x}-", r.base),
            format!("all {} cores say so", 1 + after.cores),
        ] {
            assert!(report(&after).contains(&t), "{name}, {t}: {}", report(&after));
        }
        assert!(shown(&after).contains("It works with Windows and Linux on about 15 PCs so far, four of them with an AMD processor."), "{name}: {}", after.text);
        steps_stay_inside(&before, &after);
    }
}

#[test]
fn a_board_that_caches_everything_there_gets_everything_back() {
    type Change = fn(&mut M);
    // What fails; what the screen says; whether the window was opened; how often the cache was changed; whether
    // the PC has to restart for it.
    let ways: [(&str, Change, &str, bool, usize, bool); 12] = [
        ("Windows comes back", |m| m.comes_back = true, "Windows did not start", true, 2, false),
        ("the new address is dead", |m| m.dead = true, "did not answer at the new address", true, 2, false),
        ("the board's table is locked", |m| m.locked = true, "could not be changed in memory", false, 0, false),
        ("the place is not taken", |m| m.bios = Bios::AddFails, "did not take the window's place as one for cards", false, 0, false),
        ("no registers left", |m| m.bios = Bios::Full, "could not keep the processor's cache out", false, 2, false),
        ("nothing happens", |m| m.bios = Bios::Lies, "cache is still in the window's place", false, 2, false),
        ("half of it happens", |m| m.bios = Bios::Half, "cache is still in the window's place", false, 2, false),
        ("one core is forgotten", |m| m.bios = Bios::Forgets, "not all of the processor's cores say the same", false, 2, false),
        ("one core does not come back", |m| m.bios = Bios::Hangs, "other cores did not answer", false, 1, true),
        ("a register is kept", |m| (m.bios, m.comes_back) = (Bios::Keeps, true), "Windows did not start", true, 2, true),
        ("the place stays", |m| (m.bios, m.comes_back) = (Bios::Stays, true), "Windows did not start", true, 2, true),
        ("the place stays, no window", |m| (m.bios, m.dead) = (Bios::Stays, true), "did not answer at the new address", true, 2, true),
    ];
    for intel in [true, false] {
        for (name, change, says, opened, n, restarts) in ways {
            let mut m = M { cached: true, ..no_4g(intel) };
            change(&mut m);
            let (before, after, frame) = boot(m);
            clean(&after);
            let end = if restarts { "The PC restarts, which puts everything back" } else { "Everything was put back" };
            assert!(shown(&after).contains(says) && shown(&after).contains(end), "{name}: {}", after.text);
            assert_eq!((after.opened.iter().any(|(_, r)| r.base >= 4 << 30), after.waiting, after.reset, after.asked), (opened, !restarts, restarts, n), "{name}: {}", after.text);
            assert!(restarts || (after.space, after.pairs.len()) == (None, 0), "{name}");
            untouched(&before, &after, frame);
            assert!(after.tables.iter().all(Vec::is_empty), "{name}");
        }
    }
    // The card keeps its size: the PC restarts, and the BIOS is asked for nothing more before that.
    let (_, after, _) = boot(M { cached: true, stuck: true, comes_back: true, ..no_4g(true) });
    assert!(after.reset && shown(&after).contains("The PC restarts, which puts everything back"), "{}", after.text);
    assert_eq!((after.asked, report(&after).contains("the cache is let in again")), (1, false), "{}", report(&after));
    assert!(after.parts[0].files.contains_key(FAILED_FILE));
    // A board with something above 4 GB already: the BIOS is not asked there.
    let (before, after, frame) = boot(M { cached: true, profile: 1, cores: 3, keys: yes(), ..pc(Board::RyzenHigh, mine()) });
    clean(&after);
    assert_eq!((after.writes, after.asked, after.space, after.started), (0, 0, None, Some(1)), "{}", after.text);
    assert!(report(&after).contains("free, but cached"), "{}", report(&after));
    untouched(&before, &after, frame);
    // Where the BIOS cannot be asked for it: nothing is tried, and Windows starts as always.
    for (bios, says) in [
        (Bios::Hidden, "does not show its calls for that"),
        (Bios::Garbage, "does not show its calls for that"),
        (Bios::NoCores, "does not let the other cores be asked"),
        (Bios::Uncounted, "does not say how many cores"),
        (Bios::Apart, "not all of the processor's cores say the same"),
        (Bios::Mute, "other cores did not answer"),
        (Bios::Low, "does not know such high addresses"),
        (Bios::Taken, "has something there already"),
        (Bios::TakenBehind, "has something there already"),
        (Bios::Through, "does not cache it in the usual way"),
    ] {
        let (before, after, frame) = boot(M { cached: true, bios, card_mb: if bios == Bios::TakenBehind { 16384 } else { 8192 }, ..no_4g(true) });
        clean(&after);
        assert_eq!((after.writes, after.asked, after.space, after.started, after.tables.len()), (0, 0, None, Some(1), 0), "{bios:?}: {}", after.text);
        assert!(report(&after).contains(says) && shown(&after).contains("no free place above 4 GB"), "{bios:?}: {}", report(&after));
        untouched(&before, &after, frame);
    }
}

#[test]
fn a_board_whose_tables_are_not_as_known_is_left_alone() {
    let cid = b"\x08_CRS\x11\x05\x0a\x02\x79\x00";
    let second = acpi_block(0x10, b"_SB_", &acpi_device(b"UNC0", 0, b"\x08_HID\x0c\x41\xd0\x0a\x03"));
    let more = acpi_block(0x10, b"\\\x2e_SB_PCI0", &crs());
    let wants = acpi_block(0x14, b"_CRS", b"\x01\xa4BUF0");
    let hidden = [&[0xa0, crs().len() as u8 + 2, 1][..], &crs()].concat();
    let ways: [(&str, Vec<u8>, &str); 11] = [
        ("no code", vec![], "do not have the PCI bus"),
        ("two buses", board_code(&[&crs()], &[&second]), "more than one PCI bus"),
        ("no list", board_code(&[], &[]), "do not list the addresses"),
        ("a list of a device in it", board_code(&[&acpi_device(b"LPCB", 0x1f_0000, &crs())], &[]), "do not list the addresses"),
        ("a list in a scope in it", board_code(&[&acpi_block(0x10, b"LPCB", &crs())], &[]), "do not list the addresses"),
        ("a list that is there only sometimes", board_code(&[&hidden], &[]), "do not list the addresses"),
        ("a list that wants something", board_code(&[&wants], &[]), "do not list the addresses"),
        ("two lists", board_code(&[&crs()], &[&more]), "twice"),
        ("something new in the bus", board_code(&[&[0x5b, 0x2a], &crs()], &[]), "does not know"),
        ("something new at the end", board_code(&[&crs()], &[&[0x5b, 0x2a]]), "does not know"),
        ("our name", board_code(&[&crs(), b"\x08SRWN\x00"], &[]), "names already"),
    ];
    for (name, code, says) in ways {
        let (before, after, frame) = boot(M { dsdt: code, ..no_4g(true) });
        clean(&after);
        assert!(shown(&after).contains("turn on Above 4G Decoding in the BIOS setup. If it is on already, or not there: this program does not know this board well enough yet. Please send the report"), "{name}: {}", after.text);
        assert!(report(&after).contains(says), "{name}: {}", report(&after));
        // The report says what it met: each bus, and where the unknown begins.
        assert_eq!(report(&after).contains("PCI bus UNC0, without a list"), name == "two buses", "{name}: {}", report(&after));
        assert_eq!(report(&after).contains("PCI bus PCI0"), name != "no code", "{name}: {}", report(&after));
        assert_eq!(report(&after).contains("not known at 0x"), name.starts_with("something new"), "{name}: {}", report(&after));
        assert_eq!((after.writes, after.started, after.tables.len()), (0, Some(1), 0), "{name}: {}", after.text);
        untouched(&before, &after, frame);
        assert!(after.dsdts_when_started[0][36..] == after.dsdt, "{name}");
    }
    // Where it is as known: in the bus's own device or in a scope for it, a name or a method, with things around it.
    for code in [board_code(&[cid], &[]), board_code(&[], &[&more]), board_code(&[&acpi_device(b"LPCB", 0x1f_0000, cid), &[0, 0, 0, 0xa3], &crs(), &hidden], &[&hidden])] {
        let (_, after, _) = boot(M { dsdt: code, ..no_4g(true) });
        clean(&after);
        assert!(after.big_when_started && has(&after.dsdts_when_started[0], b"SRCR") == 1, "{}", report(&after));
    }
    // In another table: this program's names, or nothing that matters.
    for (code, big) in [(&b"\x08SROR\x00"[..], false), (b"\x08SRXX\x00", true)] {
        assert_eq!(boot(M { ssdt: code.to_vec(), ..no_4g(true) }).1.big_when_started, big);
    }
}

#[test]
fn a_ryzen_with_nothing_above_4_gb_needs_the_routing_there() {
    // The range above the memory goes to something else; it is not on; there is none.
    for (at, v) in [(0x218, Some(0x53)), (0x218, Some(0x40)), (0x210, None)] {
        let mut m = no_4g(false);
        match v {
            Some(v) => _ = m.fabric.insert(at, v),
            None => m.fabric.retain(|&k, _| k < at),
        }
        let (before, after, frame) = boot(m);
        clean(&after);
        assert!(after.writes == 0 && report(&after).contains("no range above 4 GB that goes to the card") && shown(&after).contains("its processor passes nothing above 4 GB on to the card"), "{}", report(&after));
        untouched(&before, &after, frame);
        assert!(has(&after.dsdts_when_started[0], b"SRCR") == 0);
    }
}

#[test]
fn the_ryzen_of_issue_40_gets_its_window_in_the_lower_of_two_ranges() {
    // Two ranges go to the card: the first in the list is the higher one, where the firmware's page tables do not
    // go. (On the real PC it begins at 1 TB; here this process has its own memory there.)
    let mut m = no_4g(false);
    m.memory_end = 0x8_1f38_0000;
    m.hole = Some(crate::pc::Range { base: 0x6000_0000_0000, limit: 0x6fff_ffff_ffff });
    m.fabric.extend([(0x210, 0x6000_0000), (0x214, 0x6fff_ffff), (0x218, 0x43), (0x230, 0x8_2000), (0x234, 0xfc_ffff), (0x238, 0x43)]);
    limine(&mut m);
    m.parts[1].files.remove(WINDOWS_FILE);
    let (_, after, _) = boot(m.clone());
    clean(&after);
    assert!(after.big_when_started && report(&after).contains("8 GB fits at 0xa00000000"), "{}", report(&after));
    // The lower one is full or too small: the other one, where the page tables go that far.
    m.fabric.insert(0x234, 0x8_ffff);
    (m.hole, m.keys) = (None, yes());
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && report(&after).contains("8 GB fits at 0x600000000000"), "{}", report(&after));
}

/// A PC like issue 45's: one range above 4 GB, and it begins at 1 TB, where the firmware's page tables do not go.
/// (Here at another place: this process has its own memory there.)
fn hp() -> M {
    let mut m = no_4g(false);
    m.memory_end = 0x4_5000_0000;
    m.hole = Some(crate::pc::Range { base: 0x6000_0000_0000, limit: 0x6fff_ffff_ffff });
    m.fabric = HashMap::from([(0, 0x1440_1022), (0x200, 0xb000), (0x204, 0xfeff), (0x208, 0xa3), (0x210, 0x6000_0000), (0x214, 0x6fff_ffff), (0x218, 0xa3)]);
    m
}

#[test]
fn the_hp_of_issue_45_gets_its_window_where_the_page_tables_have_nothing() {
    // The processor does not cache it: the BIOS is not even asked, so it may do what it likes.
    for bios in [Bios::Works, Bios::Hidden, Bios::AddFails, Bios::Mute] {
        let (_, after, _) = boot(M { bios, ..hp() });
        clean(&after);
        assert!(after.big_when_started && after.started == Some(1) && after.own_table && after.asked == 0, "{}", after.text);
        assert!(report(&after).contains("8 GB fits at 0x600000000000") && report(&after).contains("the processor reaches it now"), "{}", report(&after));
    }
    // It cannot be added: no window, and Windows starts as always.
    let (before, after, frame) = boot(M { no_table: true, ..hp() });
    clean(&after);
    assert_eq!((after.writes, after.started, after.own_table), (0, Some(1), false), "{}", after.text);
    assert!(shown(&after).contains("no free place above 4 GB") && report(&after).contains("and it cannot be added to them"), "{}", report(&after));
    untouched(&before, &after, frame);
    // It is added, and the processor still does not reach it: all is as it was.
    let (before, after, frame) = boot(M { tables_fail: true, ..hp() });
    clean(&after);
    assert_eq!((after.writes, after.own_table, after.reached), (0, false, None), "{}", after.text);
    assert!(shown(&after).contains("could not be added to the firmware's page tables"), "{}", after.text);
    untouched(&before, &after, frame);
}

#[test]
fn a_cached_place_that_the_page_tables_do_not_have_either() {
    // The BIOS does both when asked; or only the cache, as EDK II does, and this program the rest.
    for (bios, own) in [(Bios::Works, false), (Bios::Maps, true)] {
        let (_, after, _) = boot(M { bios, cached: true, ..hp() });
        clean(&after);
        assert!(after.big_when_started && after.own_table == own && after.space.is_some(), "{bios:?}: {}", report(&after));
        assert!(report(&after).contains(if own { "with this program's page tables" } else { "by itself" }), "{}", report(&after));
    }
    // The cache stays in it, or a core says something else, or the processor does not take the tables: all is
    // put back.
    for (bios, fails, why) in [
        (Bios::Lies, false, "the processor's cache is in the window's place"),
        (Bios::Forgets, false, "not all of the processor's cores say the same"),
        (Bios::Maps, true, "the firmware still does not reach the window's place"),
    ] {
        let (before, after, frame) = boot(M { bios, cached: true, tables_fail: fails, ..hp() });
        clean(&after);
        assert!(!after.big_when_started && !after.own_table && after.reached.is_none() && after.pairs.is_empty(), "{bios:?}: {}", report(&after));
        assert!(report(&after).contains(why), "{bios:?}: {}", report(&after));
        untouched(&before, &after, frame);
    }
    // The BIOS cannot be asked: no window.
    let (before, after, frame) = boot(M { bios: Bios::Hidden, cached: true, ..hp() });
    clean(&after);
    assert_eq!((after.writes, after.started, after.space), (0, Some(1), None), "{}", after.text);
    untouched(&before, &after, frame);
}

/// `m` with the ranges of a Zen 4 or Zen 5 processor: 8 sets at 0xd80, the goal from bit 16 on.
fn zen_4(mut m: M, sets: &[(u32, u32, u32)]) -> M {
    m.fabric = HashMap::from([(0, 0x14e0_1022)]);
    for (i, &(b, l, c)) in sets.iter().enumerate() {
        let at = 0xd80 + 0x10 * i as u32;
        m.fabric.extend([(at, b), (at + 4, l), (at + 8, c)]);
    }
    m.f.iter_mut().find(|f| f.at == (0, 0x18, 0)).unwrap().cfg.insert(0, 0x14e0_1022);
    m
}

#[test]
fn a_newer_ryzen_with_nothing_above_4_gb_has_its_ranges_elsewhere() {
    let low = (0xc000, 0xfeff, 0x13_0003);
    let high = (0x8_4000, 0xfc_ffff, 0x13_0003);
    // Something else has the first range above the memory; the card's is after it.
    for sets in [vec![low, high], vec![(0x8_4000, 0x8_ffff, 0x14_0003), high, low]] {
        let (_, after, _) = boot(zen_4(no_4g(false), &sets));
        clean(&after);
        assert!(after.big_when_started && report(&after).contains("at 0xd80: 0x840000000-0xfcffffffff"), "{}", report(&after));
    }
    // Nothing up there goes to the card: read, so this board cannot.
    for c in [0x14_0003, 0x13_0000, 0x13_0001] {
        let (before, after, frame) = boot(zen_4(no_4g(false), &[low, (high.0, high.1, c)]));
        clean(&after);
        assert!(after.writes == 0 && shown(&after).contains("its processor passes nothing above 4 GB on to the card"), "{}", report(&after));
        untouched(&before, &after, frame);
    }
    // The card's own window is in no range: not read right, so nothing is done with it, and the report has the registers.
    let (before, after, frame) = boot(zen_4(no_4g(false), &[(0xfd00, 0xfeff, 0x13_0003), high]));
    clean(&after);
    let text = report(&after);
    assert!(after.writes == 0 && shown(&after).contains("does not know this board well enough yet"), "{text}");
    assert!(text.contains("  00:18.0 0xd90: 0x00084000 0x00fcffff 0x00130003 0x00000000"), "{text}");
    untouched(&before, &after, frame);
}

#[test]
fn a_newer_ryzen_with_room_above_4_gb_gets_its_window_as_before() {
    // The place is the one it was before the ranges there could be read.
    let place = |m: M| {
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started, "{}", report(&after));
        report(&after).lines().find(|l| l.contains(" fits at ")).unwrap().to_string()
    };
    for board in [Board::RyzenLow, Board::RyzenHigh] {
        let all = [(0xc000, 0xfeff, 0x13_0003), (0x8_4000, 0x7f_ffff, 0x13_0003)];
        assert_eq!(place(zen_4(pc(board, mine()), &all)), place(zen_4(pc(board, mine()), &[])), "{board:?}");
    }
}

#[test]
fn a_board_with_an_intel_x_processor_sends_its_registers() {
    let second = acpi_block(0x10, b"_SB_", &acpi_device(b"UNC0", 0, b"\x08_HID\x0c\x41\xd0\x0a\x03"));
    let mut m = no_4g(true);
    m.dsdt = board_code(&[&crs()], &[&second]);
    let mut five = fun((0, 5, 0), 0x2f28_8086, 0x088000);
    five.cfg.extend([(0x110, 0x3800_0000), (0x118, 0x3bff_0000)]);
    m.f.push(five);
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(after.writes == 0 && report(&after).contains("  00:05.0 0x110: 0x38000000 0x00000000 0x3bff0000 0x00000000"), "{}", report(&after));
    untouched(&before, &after, frame);
}

#[test]
fn an_fx_board_sends_its_registers() {
    let mut m = no_4g(false);
    m.fabric = HashMap::from([(0, 0x1600_1022), (0x1080, 0x00c0_0003), (0x1084, 0x00fe_ff00)]);
    m.f.iter_mut().find(|f| f.at == (0, 0x18, 0)).unwrap().cfg.insert(0, 0x1600_1022);
    let (before, after, frame) = boot(m);
    clean(&after);
    assert!(after.writes == 0 && report(&after).contains("  00:18.1 0x80: 0x00c00003 0x00feff00 0x00000000 0x00000000"), "{}", report(&after));
    untouched(&before, &after, frame);
}

#[test]
fn a_board_with_nothing_above_4_gb_waits_for_a_key_below_a_warning() {
    // No key; N; then ENTER, which opens it (the tests above).
    let (before, after, frame) = boot(M { keys: [(3, '\r')].into(), ..no_4g(true) });
    assert!(after.waiting && after.started.is_none() && after.writes == 0, "{}", after.text);
    untouched(&before, &after, frame);
    let (before, after, frame) = boot(M { keys: [(3, '\r'), (3, 'n')].into(), ..no_4g(true) });
    assert_eq!((after.started, after.writes, after.tables.len()), (Some(1), 0, 0), "{}", after.text);
    assert!(report(&after).contains("it was not wanted this time"));
    untouched(&before, &after, frame);
    assert!(has(&after.dsdts_when_started[0], b"SRCR") == 0);
    // A GTX 10 there: both warnings, one key.
    let mut m = no_4g(true);
    let card = gtx_1080_ti();
    let g = m.gpu;
    m.f[g].cfg.insert(0, card.0 << 16 | 0x10de);
    m.card_mb = card.2;
    m.pascal = Some(pascal(&mut m, g, 0, card.2));
    let (_, after, _) = boot(m);
    let text = shown(&after);
    assert!(after.big_when_started && text.contains("only five kinds of these cards have run Windows") && text.contains("Above 4G Decoding and it is off, turn that on instead"), "{text}");
}

#[test]
fn the_old_intel_board_of_issue_10_and_two_cards_get_their_windows_there() {
    // An i3 with 36 address bits, 8 GB, an RX 560, and nothing above 4 GB.
    let mut m = amd_pc(Board::RyzenLow, AMD.into_iter().find(|c| c.0 == 0x67ff).unwrap());
    let other = no_4g(true);
    m.f.retain(|f| f.at.0 != 8 && f.at != (0, 8, 1));
    m.f[0] = other.f[0].clone();
    m.f[0].cfg.extend([(0xa8, 0x2e60_0001), (0xac, 2)]);
    m.roots.clear();
    (m.cpu, m.bits, m.memory_end, m.profile, m.dsdt, m.keys) = (Cpu::Intel, 36, 0x2_2e60_0000, 1, other.dsdt, yes());
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && report(&after).contains("told that 0x280000000-0x303ffffff is for cards"), "{}", report(&after));
    // Two cards: one place that holds both windows.
    let (_, after, _) = boot(two_cards_no_4g());
    clean(&after);
    assert!(after.gpus().iter().all(|g| after.bar1_size_of(g) == 8 << 30), "{}", report(&after));
    assert!(report(&after).contains("told that 0xa00000000-0x1003ffffff is for cards"), "{}", report(&after));
}

/// Two cards on an Intel board with nothing above 4 GB.
fn two_cards_no_4g() -> M {
    let mut m = two_pc(Board::RyzenLow, mine(), mine());
    let other = no_4g(true);
    let gone = [m.f.iter().position(|f| f.at == (0, 8, 1)).unwrap(), m.f.iter().position(|f| f.at == (8, 0, 3)).unwrap()];
    // Off, and with nothing above 4 GB.
    m.f[gone[0]] = bridge((0, 8, 1), 0x1484_1022, 8, None);
    m.f[gone[1]] = fun((8, 0, 3), 0x149c_1022, 0x0c0330);
    m.f[0] = other.f[0].clone();
    m.roots.clear();
    (m.cpu, m.bits, m.profile, m.dsdt, m.keys, m.cores) = (Cpu::Intel, 39, 1, other.dsdt, yes(), 3);
    m
}

#[test]
fn where_the_bios_has_something_above_4_gb_the_boards_tables_stay_as_they_are() {
    for board in BOARDS {
        let mut m = pc(board, mine());
        (m.profile, m.dsdt) = (1, board_code(&[&crs()], &[]));
        let (_, after, _) = boot(m);
        clean(&after);
        assert!(after.big_when_started && after.tables.is_empty() && !shown(&after).contains("Nothing lies above 4 GB"), "{board:?}: {}", after.text);
        assert!(after.dsdts_when_started[0][36..] == after.dsdt, "{board:?}");
    }
}

#[test]
fn a_damaged_table_never_stops_the_program() {
    let code = board_code(&[&acpi_device(b"LPCB", 0x1f_0000, &crs()), &crs()], &[&acpi_block(0x10, b"\\\x2e_SB_PCI0", b"\x08SUN_\x01")]);
    assert_eq!(crate::root::bus(&code).unwrap().0, *b"PCI0");
    let mut found = 0;
    let mut see = |b: &[u8]| {
        if let Ok((_, at)) = crate::root::bus(b) {
            assert_eq!(&b[at..at + 4], b"_CRS");
            found += 1;
        }
    };
    for i in 0..code.len() {
        see(&code[..i]);
        see(&code[i..]);
        for v in 0..=255 {
            let mut b = code.clone();
            b[i] = v;
            see(&b);
            // Two at once, the second further on.
            let j = (i * 7 + usize::from(v) * 13) % b.len();
            b[j] = v.rotate_left(3) ^ 0x5b;
            see(&b);
        }
    }
    assert!(found > 1000);
}

// A long list of memory.

/// A list of `n` entries as a Gigabyte B550 has it after its boot menu: what the firmware took, code here and
/// there, with tiny free gaps between, and one big free piece. In no order, as firmware may list it.
fn crowded(n: usize) -> Vec<(u32, u64, u64)> {
    let mut l = vec![(7, 0x100_0000, 0x9_0000)];
    let mut at = 0xa000_0000u64;
    for i in l.len()..n {
        let (kind, pages) = match i % 8 {
            1 | 5 => (7, 1 + i as u64 % 16),
            3 if i % 24 == 3 => (7, 40),
            3 => (7, 2),
            7 => (0, 1),
            _ if i % 5 == 0 => (3, 3),
            _ => (4, 2 + i as u64 % 7),
        };
        l.push((kind, at, pages));
        at += pages << 12;
    }
    let len = l.len() as u64;
    l.sort_by_key(|e| (e.1 >> 12) * 7919 % (len * 31 + 1));
    l
}

fn pages_in(m: &M) -> u64 {
    m.list.iter().map(|e| e.2).sum()
}

#[test]
fn a_long_list_of_memory_is_made_short_for_windows() {
    for (board, n) in [(Board::RyzenLow, 1013), (Board::RyzenLow, 1100), (Board::Intel, 1500), (Board::RyzenLow, 899)] {
        // With the big window, and started as always.
        for keys in [yes(), [(3, 'n')].into()] {
            let big = keys == yes();
            let (before, after, _) = boot(M { list: crowded(n), keys, ..pc(board, mine()) });
            clean(&after);
            let name = format!("{n}, big {big}: {} at the start, {} gaps", after.list_when_started, after.given.len());
            assert_eq!((after.started, after.big_when_started), (Some(1), big), "{name}");
            assert!(after.list_when_started <= 900, "{name}");
            // Nothing is lost, and the big free piece is as it was.
            assert_eq!(pages_in(&before), pages_in(&after), "{name}");
            assert!(after.list.contains(&(7, 0x100_0000, 0x9_0000)), "{name}");
            if big {
                let all = before.list.len() + 2 + before.kept.len();
                assert!(report(&after).contains(&format!("the firmware's list of memory: {all} entries, ")), "{}", report(&after));
                assert!(report(&after).contains(&format!("gaps closed, {} KB in all; the list now: {} entries, ", after.given.iter().map(|g| g.2 * 4).sum::<u64>(), after.list_when_started)), "{name}\n{}", report(&after));
            }
        }
    }
}

#[test]
fn a_list_of_memory_that_is_short_enough_is_left_alone() {
    // Short enough; Linux, which has no such end; only a report.
    for (n, os, key) in [(300, "windows", '\r'), (890, "windows", '\r'), (1100, "linux", '\r'), (1100, "linux", 'n'), (1100, "windows", 'r')] {
        let mut m = M { list: crowded(n), keys: [(3, key), (3, '\r')].into(), ..pc(Board::RyzenLow, mine()) };
        if os == "linux" {
            m.parts[1].files.clear();
            m.parts[1].label = "";
            linux(&mut m, 1, "ubuntu", &["shimx64.efi", "grubx64.efi", "grub.cfg"]);
        }
        let (before, after, _) = boot(m);
        clean(&after);
        assert!(after.given.is_empty() && after.list == before.list, "{n}, {os}, {key}");
        assert_eq!(after.started.is_some(), key != 'r', "{n}, {os}, {key}: {}", after.text);
        if key != 'n' {
            assert!(report(&after).contains(&format!("the firmware's list of memory: {} entries, ", n + 2 + before.kept.len())), "{}", report(&after));
            assert!(!report(&after).contains("gaps closed"));
        }
    }
}

#[test]
fn a_firmware_that_gives_no_memory_still_starts_windows() {
    let (before, after, _) = boot(M { list: crowded(1100), gives_nothing: true, ..pc(Board::RyzenLow, mine()) });
    clean(&after);
    assert!(after.big_when_started && after.list == before.list, "{}", after.text);
    assert!(report(&after).contains("0 gaps closed, 0 KB in all") && report(&after).contains("still long: Windows may stop with 0xC000009A"), "{}", report(&after));
}

#[test]
fn only_the_right_gaps_in_the_list_of_memory_are_closed() {
    // Bigger gaps come second: here there are no small ones.
    let list: Vec<_> = crowded(1100).into_iter().map(|(k, b, n)| if k == 7 && n < 256 { (7, 0x10_0000_0000 + b * 64, n + 20) } else { (k, b, n) }).collect();
    let mut m = pc(Board::RyzenLow, mine());
    m.list = list.iter().flat_map(|&(k, b, n)| if k == 7 && n < 256 { vec![(k, b, n), (4, b - 0x1000, 1)] } else { vec![(k, b, n)] }).collect();
    let (_, after, _) = boot(m);
    clean(&after);
    assert!(after.big_when_started && after.given.len() > 200 && after.given.iter().all(|g| g.2 > 16), "{}", report(&after));

    // Each at an address of its own: what is before the gap, the gap, what is after it; what the gap becomes.
    let cases = [
        (0x9000_0000u64, Some(3), Some(3), Some(3)),
        (0x9010_0000, Some(4), Some(4), Some(4)),
        (0x9020_0000, Some(3), Some(4), Some(4)),
        (0x9030_0000, Some(4), Some(3), Some(4)),
        (0x9040_0000, Some(3), None, Some(3)),
        (0x9050_0000, None, Some(4), Some(4)),
        (0x9060_0000, Some(0), Some(2), None),
        (0x9070_0000, None, None, None),
        // The lowest memory.
        (0xc_0000, Some(4), Some(4), None),
    ];
    let mut m = pc(Board::RyzenLow, mine());
    m.list = crowded(1000);
    for (at, before, behind, _) in cases {
        m.list.push((7, at, 2));
        m.list.extend(before.map(|k| (k, at - 0x1000, 1)));
        m.list.extend(behind.map(|k| (k, at + 0x2000, 1)));
    }
    let (_, after, _) = boot(m);
    clean(&after);
    for (at, before, behind, becomes) in cases {
        let given = after.given.iter().find(|g| g.1 == at).map(|g| g.0);
        assert_eq!(given, becomes, "{at:#x}: {before:?}, {behind:?}");
    }
}
