//! The window of Scorpion's Rebar Setup: what it found, where it should go, "Make it", and then
//! what to do next.

#![windows_subsystem = "windows"]

use setup::package::Package;
use setup::pc::Pc;
use setup::targets::{Action, RULES, Target, targets};
use setup::win::*;
use setup::{amd, disks, steps, work};
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

const TITLE: &str = concat!("Scorpion's Rebar Setup ", env!("CARGO_PKG_VERSION"));

// Windows' own numbers.
const WM_DESTROY: u32 = 0x2;
const WM_PAINT: u32 = 0xf;
const WM_CLOSE: u32 = 0x10;
const WM_SETFONT: u32 = 0x30;
const WM_DRAWITEM: u32 = 0x2b;
const WM_COMMAND: u32 = 0x111;
const WM_TIMER: u32 = 0x113;
const WM_CTLCOLORBTN: u32 = 0x135;
const WM_CTLCOLORSTATIC: u32 = 0x138;
const WM_DEVICECHANGE: u32 = 0x219;
const WM_DPICHANGED: u32 = 0x2e0;
/// From the helper threads: a new list of drives; how far the work is; its end.
const FOUND: u32 = 0x8001;
const PROGRESS: u32 = 0x8002;
const FINISHED: u32 = 0x8003;

const CHILD: u32 = 0x5000_0000;
const TAB: u32 = 0x1_0000;
const GROUP: u32 = 0x2_0000;

// The controls.
const ABOUT: usize = 10;
const PLAIN: usize = 11;
const SECURE: usize = 12;
const LIST: usize = 13;
const AGAIN: usize = 14;
const HINT: usize = 15;
const BAR: usize = 16;
const STATUS: usize = 17;
const MAKE: usize = 1;
const CLOSE: usize = 2;
const HEAD1: usize = 20;
const HEAD2: usize = 21;
const HEAD3: usize = 22;
const TEXT: usize = 23;
const AMD: usize = 24;
const SWITCH: usize = 25;

const WIDTH: i32 = 620;
const HEIGHT: i32 = 560;
const BAND: i32 = 84;
const ROW: i32 = 46;

const HINT_TEXT: &str = "Plug in a USB stick and it shows up here by itself. Never offered: partitions with files on them, \
    the one Windows runs from, and USB hard drives.";

struct Found {
    pc: Pc,
    targets: Vec<Target>,
    /// The AMD cards that need a setting in Windows.
    amd: Vec<amd::Card>,
}

/// What the work left behind: where, which version, on what.
struct Made {
    letter: char,
    package: Package,
    stick: bool,
}

#[derive(Default)]
struct App {
    window: Cell<isize>,
    controls: RefCell<Vec<(usize, isize)>>,
    fonts: Cell<[isize; 3]>,
    icon: Cell<isize>,
    found: RefCell<Option<Found>>,
    /// The person chose the version; a new look at the drives leaves it.
    chosen: Cell<bool>,
    looking: Cell<bool>,
    look_again: Cell<bool>,
    working: Cell<bool>,
    done: Cell<bool>,
}

thread_local!(static APP: App = App::default());

fn app<R>(f: impl FnOnce(&App) -> R) -> R {
    APP.with(f)
}

fn window() -> HWND {
    app(|a| a.window.get()) as HWND
}

fn control(id: usize) -> HWND {
    app(|a| a.controls.borrow().iter().find(|c| c.0 == id).map_or(0, |c| c.1)) as HWND
}

fn say(id: usize, text: &str) {
    unsafe { SetWindowTextW(control(id), wide(text).as_ptr()) };
}

fn send(id: usize, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { SendMessageW(control(id), message, w, l) }
}

fn enable(id: usize, on: bool) {
    unsafe { EnableWindow(control(id), on as BOOL) };
}

fn show(id: usize, on: bool) {
    unsafe { ShowWindow(control(id), if on { 5 } else { 0 }) };
}

fn ask(text: &str, kind: u32) -> i32 {
    unsafe { MessageBoxW(window(), wide(text).as_ptr(), wide(TITLE).as_ptr(), kind) }
}

fn main() {
    unsafe {
        // Windows' own DLLs only, never one that lies beside this program in Downloads.
        SetDefaultDllDirectories(0x800);
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { size: 8, classes: 0x20 | 0x4000 });
        let instance = GetModuleHandleW(null());
        let class = wide("ScorpionsRebarSetup");
        let icon = |size| LoadImageW(instance, 1 as *const u16, 1, size, size, 0);
        RegisterClassExW(&WNDCLASSEXW {
            size: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            proc_: Some(procedure),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: icon(32),
            cursor: LoadCursorW(null_mut(), 32512 as *const u16),
            background: GetSysColorBrush(5),
            menu: null(),
            class: class.as_ptr(),
            icon_small: icon(16),
        });
        app(|a| a.icon.set(icon(256) as isize));

        // A window of a fixed size, with a title, a close and a minimise button.
        let style = 0x02ca_0000;
        let dpi = GetDpiForSystem() as i32;
        let mut r = RECT { left: 0, top: 0, right: WIDTH * dpi / 96, bottom: HEIGHT * dpi / 96 };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi as u32);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut area = RECT::default();
        SystemParametersInfoW(0x30, 0, (&raw mut area).cast(), 0);
        let (x, y) = (area.left + (area.right - area.left - w) / 2, area.top + ((area.bottom - area.top - h) / 2).max(0));
        let h = CreateWindowExW(0, class.as_ptr(), wide(TITLE).as_ptr(), style, x, y, w, h, null_mut(), null_mut(), instance, null());
        app(|a| a.window.set(h as isize));
        make_controls(instance);
        place_controls();
        ShowWindow(h, 5);
        look();
        // Only in a test build: the last page, without any work before it.
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--last-page") {
            let pc = Pc { uefi: Some(false), secure_boot: false, old_disk: true, encrypted: true, maker: "Gigabyte".into() };
            app(|a| *a.found.borrow_mut() = Some(Found { pc, targets: Vec::new(), amd: cards() }));
            finished(Ok(Made { letter: 'E', package: Package::Secure, stick: true }));
        }

        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(h, &mut m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

unsafe fn make_controls(instance: HANDLE) {
    let list: [(usize, &str, &str, u32, u32); 16] = [
        (HEAD1, "STATIC", "1.  Your PC", 0, 0),
        (ABOUT, "STATIC", "Looking at this PC...", 0x80, 0),
        // Automatic radio buttons, one group.
        (PLAIN, "BUTTON", "Plain version: Secure Boot off", 9 | TAB | GROUP, 0),
        (SECURE, "BUTTON", "Secure Boot version: Secure Boot on", 9, 0),
        // Only with an AMD card that needs a setting in Windows.
        (AMD, "STATIC", "", 0x80 | GROUP, 0),
        (SWITCH, "BUTTON", "Turn it on", TAB, 0),
        (HEAD2, "STATIC", "2.  Where should it go?", GROUP, 0),
        (AGAIN, "BUTTON", "Look again", TAB, 0),
        // Drawn by `draw_row`, with a text for screen readers; scrolls; tells when a row is picked.
        (LIST, "LISTBOX", "", 0x0020_0000 | 0x0001 | 0x0010 | 0x0040 | 0x0100 | TAB | GROUP, 0x200),
        (HINT, "STATIC", HINT_TEXT, 0x80, 0),
        (HEAD3, "STATIC", "3.  Make it", 0, 0),
        (STATUS, "STATIC", "Pick a place above first.", 0x80, 0),
        (BAR, "msctls_progress32", "", 0, 0),
        (TEXT, "EDIT", "", 0x0020_0000 | 0x4 | 0x800 | TAB, 0),
        (MAKE, "BUTTON", "Make it", 1 | TAB | GROUP, 0),
        (CLOSE, "BUTTON", "Close", TAB, 0),
    ];
    for (id, class, text, style, ex) in list {
        let h = unsafe {
            CreateWindowExW(
                ex,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                CHILD | style,
                0,
                0,
                10,
                10,
                window(),
                id as HANDLE,
                instance,
                null(),
            )
        };
        app(|a| a.controls.borrow_mut().push((id, h as isize)));
    }
    show(BAR, false);
    show(TEXT, false);
    enable(MAKE, false);
    for id in [AMD, SWITCH] {
        show(id, false);
    }
    for id in [PLAIN, SECURE] {
        enable(id, false);
    }
}

fn scale() -> impl Fn(i32) -> i32 {
    let dpi = unsafe { GetDpiForWindow(window()) } as i32;
    move |n| n * dpi / 96
}

fn place_controls() {
    let s = scale();
    unsafe {
        let font = |height, weight| CreateFontW(-s(height), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr()) as isize;
        let old = app(|a| a.fonts.replace([font(13, 400), font(15, 600), font(24, 600)]));
        let fonts = app(|a| a.fonts.get());
        let done = app(|a| a.done.get());
        let (left, wide_) = (20, WIDTH - 40);
        // The line about an AMD card takes the place of one row of the list.
        let amd = if app(|a| a.found.borrow().as_ref().is_some_and(|f| !f.amd.is_empty())) { ROW } else { 0 };
        let places: [(usize, i32, i32, i32, i32); 16] = [
            (HEAD1, left, BAND + 12, wide_, 22),
            (ABOUT, left, BAND + 36, wide_, 54),
            (PLAIN, left, BAND + 92, 250, 22),
            (SECURE, left + 260, BAND + 92, 300, 22),
            (AMD, left, BAND + 124, wide_ - 116, 36),
            (SWITCH, WIDTH - 20 - 100, BAND + 126, 100, 26),
            (HEAD2, left, BAND + 126 + amd, 400, 22),
            (AGAIN, WIDTH - 20 - 100, BAND + 122 + amd, 100, 26),
            (LIST, left, BAND + 152 + amd, wide_, 4 * ROW + 4 - amd),
            (HINT, left, BAND + 346, wide_, 36),
            (HEAD3, left, BAND + 390, wide_, 22),
            (STATUS, left, BAND + 414, 350, 52),
            (BAR, left, HEIGHT - 24, 350, 8),
            (TEXT, left, BAND + 42, wide_, HEIGHT - BAND - 42 - 60),
            (MAKE, WIDTH - 20 - 210, HEIGHT - 46, 100, 30),
            (CLOSE, WIDTH - 20 - 100, HEIGHT - 46, 100, 30),
        ];
        for (id, x, y, w, h) in places {
            let heading = [HEAD1, HEAD2, HEAD3].contains(&id);
            send(id, WM_SETFONT, fonts[heading as usize] as usize, 1);
            SetWindowPos(control(id), null_mut(), s(x), s(y), s(w), s(h), 0x14);
        }
        // A row's height.
        send(LIST, 0x1a0, 0, s(ROW) as isize);
        for f in old.into_iter().filter(|&f| f != 0) {
            DeleteObject(f as HANDLE);
        }
        if !done {
            InvalidateRect(control(LIST), null(), 1);
        }
        InvalidateRect(window(), null(), 1);
    }
}

/// Reads the drives beside the window: one that sleeps can take seconds to answer.
fn look() {
    if app(|a| a.working.get() || a.done.get()) {
        return;
    }
    if app(|a| a.looking.replace(true)) {
        app(|a| a.look_again.set(true));
        return;
    }
    let h = window() as isize;
    std::thread::spawn(move || {
        let disks = disks::disks();
        let found = Box::new(Found { pc: Pc::read(&disks), targets: targets(&disks, &RULES), amd: cards() });
        unsafe { PostMessageW(h as HWND, FOUND, 0, Box::into_raw(found) as isize) };
    });
}

fn found(new: Found) {
    app(|a| a.looking.set(false));
    if app(|a| a.look_again.replace(false)) {
        look();
    }
    if app(|a| a.working.get() || a.done.get()) {
        return;
    }
    let picked = picked();
    let same = app(|a| a.found.borrow().as_ref().is_some_and(|f| f.targets == new.targets));
    say(ABOUT, &steps::about(&new.pc));
    if !app(|a| a.chosen.get()) {
        for (id, on) in [(PLAIN, !new.pc.secure_boot), (SECURE, new.pc.secure_boot)] {
            enable(id, true);
            send(id, 0xf1, on as usize, 0);
        }
    }
    let rows: Vec<String> = new.targets.iter().map(|t| format!("{}. {}", t.title, t.detail)).collect();
    let again = picked.and_then(|p| new.targets.iter().position(|t| *t == p));
    let before = app(|a| a.found.borrow_mut().replace(new)).is_some_and(|f| !f.amd.is_empty());
    show_amd(before);
    if !same || rows.is_empty() {
        send(LIST, 0x184, 0, 0);
        for r in &rows {
            send(LIST, 0x180, 0, wide(r).as_ptr() as isize);
        }
        if let Some(i) = again {
            send(LIST, 0x186, i, 0);
        }
    }
    say(HINT, &if rows.is_empty() { format!("Nothing to put it on yet. {HINT_TEXT}") } else { HINT_TEXT.into() });
    selected();
}

/// Where Windows keeps the settings: in a test build with `--amd` a file of its own, with a made-up
/// card in it.
fn registry() -> isize {
    #[cfg(debug_assertions)]
    if std::env::args().any(|a| a.starts_with("--amd")) {
        static OWN: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
        return *OWN.get_or_init(|| private_registry("window"));
    }
    LOCAL_MACHINE
}

fn cards() -> Vec<amd::Card> {
    #[cfg(debug_assertions)]
    if registry() != LOCAL_MACHINE {
        let driver = if std::env::args().any(|a| a == "--amd-no-driver") { r"PCI\CC_0300" } else { r"PCI\VEN_1002&DEV_67DF&REV_E7" };
        return vec![amd::made_up(registry(), "0001", 0x67df, "Radeon RX 580 Series", driver)];
    }
    amd::cards()
}

/// The names of the AMD cards that need the setting, and how it is.
fn amd_now() -> Option<(String, amd::State)> {
    app(|a| a.found.borrow().as_ref().and_then(|f| Some((amd::names(&f.amd), amd::state(&f.amd)?))))
}

/// The line about them; `before`: it was there already.
fn show_amd(before: bool) {
    let now = amd_now();
    if before != now.is_some() {
        place_controls();
    }
    for id in [AMD, SWITCH] {
        show(id, now.is_some());
    }
    if let Some((names, state)) = now {
        let (line, button) = steps::amd(&names, state);
        say(AMD, &line);
        say(SWITCH, button);
        enable(SWITCH, state != amd::State::NoDriver);
    }
}

/// Asks, then turns AMD's setting on or off. The new state is in `found` afterwards.
fn switch_amd(names: &str, on: bool) {
    if registry() == LOCAL_MACHINE && !elevated() {
        ask("Start this setup as administrator: without it, Windows does not let it change AMD's setting.", 0x30);
        return;
    }
    if ask(&steps::amd_question(names, on), 4 | 0x100 | 0x20) != 6 {
        return;
    }
    let cards_now = cards();
    let result = amd::switch(registry(), &cards_now, on);
    app(|a| {
        if let Some(f) = a.found.borrow_mut().as_mut() {
            f.amd = cards();
        }
    });
    match result {
        Ok(()) => ask(steps::amd_done(on), 0x40),
        Err(e) => ask(&format!("It did not work.\n\n{e}"), 0x10),
    };
}

fn picked() -> Option<Target> {
    let i = send(LIST, 0x188, 0, 0);
    app(|a| a.found.borrow().as_ref().and_then(|f| f.targets.get(usize::try_from(i).ok()?).cloned()))
}

fn selected() {
    let t = picked();
    enable(MAKE, t.is_some());
    say(
        STATUS,
        match t.map(|t| t.action) {
            None => "Pick a place above first.",
            Some(Action::Stick { .. }) => "The whole stick gets erased. You are asked once more before that.",
            Some(Action::Create { .. }) => "Not every BIOS can start from a partition. A USB stick is the surest way.",
            Some(Action::Update { .. }) => "Ready. Only the program's own files are replaced.",
            Some(_) => "Ready. Not every BIOS can start from a partition; a USB stick is the surest way.",
        },
    );
}

fn package() -> Package {
    if send(SECURE, 0xf0, 0, 0) == 1 { Package::Secure } else { Package::Plain }
}

fn make() {
    if app(|a| a.working.get() || a.done.get()) {
        return;
    }
    let Some(target) = picked() else { return };
    let Some(pc) = app(|a| a.found.borrow().as_ref().map(|f| f.pc.clone())) else { return };
    if !elevated() {
        ask("Start this setup as administrator: without it, Windows does not let it set up a drive.", 0x30);
        return;
    }
    let (question, risky) = steps::question(&target);
    // "No" is the answer unless the person picks "Yes".
    if ask(&question, 4 | 0x100 | if risky { 0x30 } else { 0x20 }) != 6 {
        return;
    }
    let package = package();
    app(|a| a.working.set(true));
    for id in [MAKE, CLOSE, LIST, AGAIN, PLAIN, SECURE, SWITCH] {
        enable(id, false);
    }
    show(BAR, true);
    let h = window() as isize;
    std::thread::spawn(move || {
        let mut tell = |text: &str, part: u32| {
            let text = Box::into_raw(Box::new(text.to_string()));
            unsafe { PostMessageW(h as HWND, PROGRESS, part as usize, text as isize) };
        };
        let result = work::run(&target, package, pc.old_way(), &RULES, &mut tell);
        let result = Box::new(result.map(|letter| Made { letter, package, stick: target.stick }));
        unsafe { PostMessageW(h as HWND, FINISHED, 0, Box::into_raw(result) as isize) };
    });
}

fn finished(result: Result<Made, String>) {
    app(|a| a.working.set(false));
    show(BAR, false);
    enable(CLOSE, true);
    match result {
        Err(e) => {
            for id in [LIST, AGAIN, PLAIN, SECURE] {
                enable(id, true);
            }
            show_amd(amd_now().is_some());
            say(STATUS, "It did not work.");
            ask(&format!("It did not work.\n\n{e}"), 0x10);
            look();
        }
        Ok(made) => {
            app(|a| a.done.set(true));
            // The other half for these cards: without it, the window would be there for nothing.
            if let Some((names, amd::State::Off)) = amd_now() {
                say(STATUS, "It is ready. One more thing, for your AMD card.");
                switch_amd(&names, true);
            }
            let Some(pc) = app(|a| a.found.borrow().as_ref().map(|f| f.pc.clone())) else { return };
            let text = steps::next(&pc, made.package, made.stick, made.letter, amd_now().map(|n| n.1));
            for id in [ABOUT, PLAIN, SECURE, AMD, SWITCH, HEAD2, AGAIN, LIST, HINT, HEAD3, STATUS, MAKE] {
                show(id, false);
            }
            say(HEAD1, "Done. What to do now:");
            say(TEXT, &text);
            show(TEXT, true);
            unsafe {
                SetFocus(control(CLOSE));
                InvalidateRect(window(), null(), 1);
            }
        }
    }
}

unsafe fn draw_row(d: &DRAWITEMSTRUCT) {
    let s = scale();
    let row = app(|a| a.found.borrow().as_ref().and_then(|f| f.targets.get(d.item_id as usize).cloned()));
    let on = d.state & 1 != 0;
    let off = d.state & 4 != 0;
    unsafe {
        FillRect(d.hdc, &d.rect, GetSysColorBrush(if on { 13 } else { 5 }));
        let Some(t) = row else { return };
        SetBkMode(d.hdc, 1);
        let fonts = app(|a| a.fonts.get());
        let before = SelectObject(d.hdc, fonts[0] as HANDLE);
        let line = |text: &str, top: i32, colour: u32| {
            SetTextColor(d.hdc, colour);
            let mut r = RECT { left: d.rect.left + s(8), top: d.rect.top + s(top), right: d.rect.right - s(6), bottom: d.rect.bottom };
            // One line, cut with "..." where it is too long, "&" as it is.
            DrawTextW(d.hdc, wide(text).as_ptr(), -1, &mut r, 0x20 | 0x8000 | 0x800);
        };
        let plain = GetSysColor(if off { 17 } else if on { 14 } else { 8 });
        let erases = matches!(t.action, Action::Stick { .. });
        line(&t.title, 4, plain);
        line(&t.detail, 23, if on || off { plain } else if erases { 0x00_00_c0 } else { 0x60_60_60 });
        SelectObject(d.hdc, before);
        if d.state & 0x10 != 0 && d.state & 0x200 == 0 {
            DrawFocusRect(d.hdc, &d.rect);
        }
    }
}

unsafe fn paint(h: HWND) {
    let s = scale();
    unsafe {
        let mut p: PAINTSTRUCT = std::mem::zeroed();
        let dc = BeginPaint(h, &mut p);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        r.bottom = s(BAND);
        let black = CreateSolidBrush(0);
        FillRect(dc, &r, black);
        DeleteObject(black);
        DrawIconEx(dc, s(14), s(8), app(|a| a.icon.get()) as HANDLE, s(68), s(68), 0, null_mut(), 3);
        SetBkMode(dc, 1);
        let fonts = app(|a| a.fonts.get());
        let line = |text: &str, top: i32, font: isize, colour: u32| {
            let before = SelectObject(dc, font as HANDLE);
            SetTextColor(dc, colour);
            let mut r = RECT { left: s(98), top: s(top), right: r.right, bottom: s(BAND) };
            DrawTextW(dc, wide(text).as_ptr(), -1, &mut r, 0x20 | 0x800);
            SelectObject(dc, before);
        };
        line("Scorpion's Rebar", 14, fonts[2], 0xff_ff_ff);
        line(concat!("Setup ", env!("CARGO_PKG_VERSION"), "   -   Resizable BAR for NVIDIA and AMD cards, with nothing flashed"), 48, fonts[0], 0xc0_c0_c0);
        EndPaint(h, &p);
    }
}

unsafe extern "system" fn procedure(h: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => paint(h),
            WM_DRAWITEM => {
                draw_row(&*(l as *const DRAWITEMSTRUCT));
                return 1;
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                SetBkMode(w as HANDLE, 1);
                SetTextColor(w as HANDLE, GetSysColor(8));
                return GetSysColorBrush(5) as LRESULT;
            }
            WM_COMMAND => match (w & 0xffff, w >> 16) {
                (MAKE, 0) => make(),
                (CLOSE, 0) => {
                    PostMessageW(h, WM_CLOSE, 0, 0);
                }
                (AGAIN, 0) => look(),
                (SWITCH, 0) => {
                    if let Some((names, state)) = amd_now() {
                        switch_amd(&names, state == amd::State::Off);
                        show_amd(true);
                    }
                }
                (PLAIN | SECURE, 0) => app(|a| a.chosen.set(true)),
                (LIST, 1) => selected(),
                _ => (),
            },
            // Something was plugged in or out: look when it has settled.
            WM_DEVICECHANGE => {
                SetTimer(h, 1, 1200, null());
                return 1;
            }
            WM_TIMER => {
                KillTimer(h, 1);
                look();
            }
            WM_DPICHANGED => {
                let r = &*(l as *const RECT);
                SetWindowPos(h, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, 0x14);
                place_controls();
            }
            FOUND => found(*Box::from_raw(l as *mut Found)),
            PROGRESS => {
                say(STATUS, &Box::from_raw(l as *mut String));
                send(BAR, 0x402, w, 0);
            }
            FINISHED => finished(*Box::from_raw(l as *mut Result<Made, String>)),
            WM_CLOSE => {
                if app(|a| a.working.get()) {
                    ask("It is still working. Please wait until it is done.", 0x40);
                } else {
                    DestroyWindow(h);
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(h, message, w, l),
        }
        0
    }
}
