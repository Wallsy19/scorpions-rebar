//! The rules, on a made-up NVIDIA driver and with the folders of real games.

use crate::card::Card;
use crate::find::{attribute, choose, gaming_root, is_helper, tidy, values};
use crate::fps::rate;
use crate::guide::Guide;
use crate::report::{about, best, detail, gain, log, measured, slower, verdict};
use crate::store::{Before, Change, Game, Run, Store};
use crate::switch::*;
use std::collections::BTreeMap;

/// The settings as they are on the disk, and the session's own copy until `save`.
#[derive(Clone, Default, Debug, PartialEq)]
struct Profiles {
    /// Profile: its programs, and its settings (value now, NVIDIA's own value).
    list: BTreeMap<String, (Vec<String>, BTreeMap<u32, (u64, Option<u64>)>)>,
}

struct Made {
    version: u32,
    now: Profiles,
    disk: Profiles,
    /// Fails at this call to `write`, `create` or `save`.
    fail: Option<&'static str>,
}

impl Made {
    fn new(version: u32) -> Made {
        let mut p = Profiles::default();
        let mut add = |name: &str, file: &str, set: &[(u32, u64)]| {
            let set = set.iter().map(|&(id, v)| (id, (v, Some(v)))).collect();
            p.list.insert(name.into(), (vec![file.into()], set));
        };
        add("Cyberpunk 2077", "cyberpunk2077.exe", &[(ENABLE, 1), (MODE, 2), (0x1234, 7)]);
        add("Grand Theft Auto V", "gta5.exe", &[(ENABLE, 0), (MODE, 2)]);
        add("RUST", "rustclient.exe", &[(0x1234, 5)]);
        add("Deathloop", "deathloop.exe", &[(ENABLE, 1), (MODE, 0), (SIZE, MORE)]);
        add("Red Dead Redemption 2", "rdr2.exe", &[(ENABLE, 1), (MODE, 2), (SIZE, 1 << 30), (OPTIONS, 1)]);
        add("War Thunder", "aces.exe", &[(MODE, 2), (OPTIONS, 0x80)]);
        add(ALL, "", &[(0x1234, 1)]);
        Made { version, now: p.clone(), disk: p, fail: None }
    }
    fn fails(&self, at: &str) -> Result<(), String> {
        if self.fail == Some(at) { Err(format!("{at} failed")) } else { Ok(()) }
    }
    /// A new session: what was not saved is gone.
    fn again(&mut self) {
        self.now = self.disk.clone();
        self.fail = None;
    }
}

impl Driver for Made {
    fn version(&self) -> u32 {
        self.version
    }
    fn find(&self, path: &str) -> Option<String> {
        let f = file(path).to_lowercase();
        self.now.list.iter().find(|p| p.1.0.contains(&f)).map(|p| p.0.clone())
    }
    fn everyone(&self) -> Option<String> {
        Some(ALL.into())
    }
    fn read(&self, profile: &str, id: u32) -> Option<Value> {
        let own = self.now.list.get(profile)?.1.get(&id);
        let &(now, preset) = own.or_else(|| self.now.list[ALL].1.get(&id))?;
        Some(Value { now, own: own.is_some(), nvidia: preset == Some(now), preset })
    }
    fn settings(&self, profile: &str) -> Option<usize> {
        Some(self.now.list.get(profile)?.1.len())
    }
    fn write(&mut self, profile: &str, id: u32, value: u64) -> Result<(), String> {
        self.fails("write")?;
        let s = &mut self.now.list.get_mut(profile).ok_or("gone")?.1;
        s.entry(id).or_insert((0, None)).0 = value;
        Ok(())
    }
    fn clear(&mut self, profile: &str, id: u32) -> Result<(), String> {
        self.now.list.get_mut(profile).ok_or("gone")?.1.remove(&id).map(|_| ()).ok_or("nothing there".into())
    }
    fn restore(&mut self, profile: &str, id: u32) -> Result<(), String> {
        let v = self.now.list.get_mut(profile).ok_or("gone")?.1.get_mut(&id).ok_or("nothing there")?;
        v.0 = v.1.ok_or("NVIDIA has none")?;
        Ok(())
    }
    fn create(&mut self, profile: &str, path: &str, _: &str) -> Result<(), String> {
        self.fails("create")?;
        let new = (vec![file(path).to_lowercase()], BTreeMap::new());
        if self.now.list.insert(profile.into(), new).is_some() { Err("there already".into()) } else { Ok(()) }
    }
    fn delete(&mut self, profile: &str) -> Result<(), String> {
        self.now.list.remove(profile).map(|_| ()).ok_or("gone".into())
    }
    fn save(&mut self) -> Result<(), String> {
        self.fails("save")?;
        self.disk = self.now.clone();
        Ok(())
    }
}

const ALL: &str = "Base Profile";
const GAMES: [&str; 7] = [
    r"E:\a\Cyberpunk2077.exe",
    r"E:\b\GTA5.exe",
    r"E:\c\RustClient.exe",
    r"E:\d\New Game.exe",
    r"E:\e\Deathloop.exe",
    r"E:\f\RDR2.exe",
    r"E:\g\aces.exe",
];
const DRIVERS: [u32; 2] = [61047, 61656];
const WHOLE: u64 = 8 << 30;

fn switch_it(d: &mut Made, s: &mut Store, path: &str, to: Level) -> Result<(), String> {
    d.again();
    set(d, s, &mut |_| Ok(()), path, "A game", to, WHOLE)
}

#[test]
fn switching_there_and_back_leaves_no_trace() {
    for version in DRIVERS {
        for path in GAMES {
            let mut d = Made::new(version);
            let (first, mut s) = (d.disk.clone(), Store::default());
            let was = state(&d, path).level;
            let others: Vec<Level> = LEVELS.into_iter().filter(|l| *l != was).collect();
            let (a, b, c) = (others[0], others[1], others[2]);
            for way in [vec![a], vec![b], vec![c], vec![a, b, c], vec![c, b, a], vec![b, a, c, a], vec![c, a, b, c]] {
                for to in way {
                    switch_it(&mut d, &mut s, path, to).unwrap();
                    assert_eq!(state(&d, path).level, to, "{path} {version}");
                    assert_eq!(s.changes.len(), 1);
                }
                switch_it(&mut d, &mut s, path, was).unwrap();
                assert_eq!(d.disk, first, "{path} {version}");
                assert!(s.changes.is_empty());
            }
        }
    }
}

#[test]
fn undo_puts_every_game_back_also_after_a_restart() {
    for version in DRIVERS {
        for to in LEVELS {
            let mut d = Made::new(version);
            // Settings the person made with another program stay theirs.
            d.disk.list.get_mut("RUST").unwrap().1.extend([(MODE, (1, None)), (SIZE, (12 << 30, None)), (OPTIONS, (4, None))]);
            let (first, mut s) = (d.disk.clone(), Store::default());
            for path in GAMES {
                switch_it(&mut d, &mut s, path, to).unwrap();
                assert_eq!(state(&d, path).level, to, "{path} {version}");
            }
            let mut s = Store::parse(&s.text());
            d.again();
            assert!(undo(&mut d, &mut s, &mut |_| Ok(())).unwrap() >= 3);
            assert_eq!(d.disk, first);
            assert!(s.changes.is_empty());
        }
    }
}

#[test]
fn the_size_is_all_of_the_window_or_as_it_was() {
    let mut d = Made::new(61047);
    let mut s = Store::default();
    let size = |d: &Made, p: &str| d.read(p, SIZE).map(|v| v.now);
    switch_it(&mut d, &mut s, GAMES[0], Level::Full).unwrap();
    assert_eq!(size(&d, "Cyberpunk 2077"), Some(WHOLE));
    switch_it(&mut d, &mut s, GAMES[2], Level::Full).unwrap();
    switch_it(&mut d, &mut s, GAMES[2], Level::On).unwrap();
    assert_eq!(size(&d, "RUST"), None);
    // NVIDIA's own size for a game comes back, and is "On", not "1.5 GB".
    switch_it(&mut d, &mut s, GAMES[4], Level::Full).unwrap();
    switch_it(&mut d, &mut s, GAMES[4], Level::Off).unwrap();
    assert_eq!(size(&d, "Deathloop"), Some(MORE));
    // Somebody's large one, in the game's profile: "On" is not "Full".
    d.disk.list.get_mut("RUST").unwrap().1.insert(SIZE, (16 << 30, None));
    s.changes.clear();
    switch_it(&mut d, &mut s, GAMES[2], Level::On).unwrap();
    assert_eq!((state(&d, GAMES[2]).level, size(&d, "RUST")), (Level::On, Some(1 << 30)));
    // 1.5 GB brings the option, where the game has none of its own.
    let (mut d, mut s) = (Made::new(61047), Store::default());
    let options = |d: &Made, p: &str| d.read(p, OPTIONS).map(|v| v.now);
    switch_it(&mut d, &mut s, GAMES[2], Level::More).unwrap();
    switch_it(&mut d, &mut s, GAMES[2], Level::On).unwrap();
    assert_eq!((size(&d, "RUST"), options(&d, "RUST")), (None, None));
    for (path, name, option) in [(GAMES[0], "Cyberpunk 2077", 1), (GAMES[4], "Deathloop", 1), (GAMES[6], "War Thunder", 0x80)] {
        switch_it(&mut d, &mut s, path, Level::More).unwrap();
        assert_eq!((size(&d, name), options(&d, name)), (Some(MORE), Some(option)));
        switch_it(&mut d, &mut s, path, Level::On).unwrap();
        assert_eq!(options(&d, name), Some(option).filter(|o| *o != 1));
    }
}

#[test]
fn what_the_tester_set_by_hand_is_seen() {
    // Issue 2: Profile Inspector, "Global Driver Profile", driver 621.47.
    let mut d = Made::new(62147);
    let set = [(ENABLE, 1), (NEWER, 2), (OPTIONS, 1), (SIZE, 0x6000_0000)];
    d.now.list.get_mut(ALL).unwrap().1.extend(set.map(|(id, v)| (id, (v, None))));
    assert_eq!([GAMES[0], GAMES[3]].map(|p| state(&d, p).level), [Level::More; 2]);
    // The same for one game, with this program.
    let (mut one, mut s) = (Made::new(62147), Store::default());
    switch_it(&mut one, &mut s, GAMES[0], Level::More).unwrap();
    for (id, v) in set.into_iter().chain([(MODE, 2)]) {
        assert_eq!(one.read("Cyberpunk 2077", id).map(|v| v.now), Some(v));
    }
}

#[test]
fn settings_for_all_programs_are_seen_and_stay() {
    // As somebody did it with Profile Inspector: on for everything, with a large size.
    for version in DRIVERS {
        let mut d = Made::new(version);
        d.disk.list.get_mut(ALL).unwrap().1.extend([(ENABLE, (1, None)), (MODE, (2, None)), (SIZE, (WHOLE, None))]);
        d.again();
        let (first, mut s) = (d.disk.clone(), Store::default());
        let level = |d: &Made| GAMES.map(|p| state(d, p).level);
        // GTA V has NVIDIA's own "off", Deathloop and Red Dead Redemption 2 NVIDIA's own size.
        assert_eq!(level(&d), [Level::Full, Level::Off, Level::Full, Level::Full, Level::On, Level::On, Level::Full]);
        for to in [Level::Off, Level::On] {
            for path in GAMES {
                switch_it(&mut d, &mut s, path, to).unwrap();
            }
            assert_eq!(level(&d), [to; 7], "{version}");
            assert_eq!(d.disk.list[ALL], first.list[ALL]);
        }
        switch_it(&mut d, &mut s, GAMES[2], Level::Full).unwrap();
        d.again();
        undo(&mut d, &mut s, &mut |_| Ok(())).unwrap();
        assert_eq!(d.disk, first);
    }
}

#[test]
fn notes_from_before_the_size_still_lead_back() {
    let mut d = Made::new(61047);
    let mut s = Store::default();
    let first = d.disk.clone();
    switch_it(&mut d, &mut s, GAMES[2], Level::On).unwrap();
    s.changes[0].before.retain(|b| b.0 != SIZE);
    switch_it(&mut d, &mut s, GAMES[2], Level::Full).unwrap();
    switch_it(&mut d, &mut s, GAMES[2], Level::Off).unwrap();
    assert_eq!((&d.disk, s.changes.len()), (&first, 0));
}

#[test]
fn all_at_once_takes_only_the_games_it_may() {
    let mut d = Made::new(61047);
    let (first, mut s) = (d.disk.clone(), Store::default());
    // Switched off against NVIDIA's own choice, and one that was slower with it.
    switch_it(&mut d, &mut s, GAMES[4], Level::Off).unwrap();
    d.again();
    let slow = r"E:\f\Slow.exe";
    let all: Vec<_> = GAMES.iter().chain([&slow]).map(|p| (p.to_string(), file(p).to_string(), *p == slow)).collect();
    assert_eq!(set_all(&mut d, &mut s, &mut |_| Ok(()), &all), (vec![GAMES[2].into(), GAMES[3].into(), GAMES[6].into()], Ok(())));
    let level = |d: &Made| GAMES.map(|p| state(d, p).level);
    assert_eq!(level(&d), [Level::On, Level::Off, Level::On, Level::On, Level::Off, Level::On, Level::On]);
    assert!(d.find(slow).is_none());
    d.again();
    undo(&mut d, &mut s, &mut |_| Ok(())).unwrap();
    assert_eq!(d.disk, first);
    // One fails: those before it are on and noted, nothing else is.
    d.again();
    d.fail = Some("create");
    let (done, r) = set_all(&mut d, &mut s, &mut |_| Ok(()), &all);
    assert_eq!((done, r), (vec![GAMES[2].to_string()], Err("New Game.exe: create failed".into())));
    assert_eq!(s.changes.len(), 1);
}

#[test]
fn newer_drivers_get_the_newer_switch_too() {
    for (version, newer) in [(61655, None), (61656, Some(2))] {
        let mut d = Made::new(version);
        switch_it(&mut d, &mut Store::default(), GAMES[2], Level::On).unwrap();
        assert_eq!(d.read("RUST", NEWER).map(|v| v.now), newer);
        assert_eq!(d.read("RUST", ENABLE).map(|v| v.now), Some(1));
        assert_eq!(d.read("RUST", MODE).map(|v| v.now), Some(2));
        assert_eq!(d.read("RUST", 0x1234).map(|v| v.now), Some(5));
    }
}

#[test]
fn what_was_there_is_on_the_disk_before_anything_changes() {
    let mut d = Made::new(61047);
    let (first, mut s) = (d.disk.clone(), Store::default());
    // Its notes cannot be written: nothing is changed at all.
    let r = set(&mut d, &mut s, &mut |_| Err("disk full".into()), GAMES[3], "A game", Level::On, WHOLE);
    assert_eq!((r, s.changes.len(), &d.now), (Err("disk full".into()), 0, &first));
    for step in ["create", "write", "save"] {
        d.again();
        d.fail = Some(step);
        let mut notes = Vec::new();
        let r = set(&mut d, &mut s, &mut |s| { notes.push(s.changes.len()); Ok(()) }, GAMES[3], "A game", Level::On, WHOLE);
        assert_eq!(r, Err(format!("{step} failed")));
        assert_eq!((notes, s.changes.len(), &d.disk), (vec![1, 0], 0, &first));
    }
}

#[test]
fn undo_copes_with_a_new_driver_and_with_other_programs() {
    let mut d = Made::new(61047);
    let mut s = Store::default();
    for path in [GAMES[2], GAMES[3]] {
        switch_it(&mut d, &mut s, path, Level::On).unwrap();
    }
    let ours = format!("{OURS}New Game.exe");
    assert!(d.disk.list.contains_key(&ours));
    // Somebody put a setting of their own into our profile: it stays, only ours go.
    d.disk.list.get_mut(&ours).unwrap().1.insert(0x77, (3, None));
    // And a new driver came without the other profile.
    d.disk.list.remove("RUST");
    d.again();
    assert_eq!(undo(&mut d, &mut s, &mut |_| Ok(())), Ok(2));
    assert_eq!(d.disk.list[&ours].1, BTreeMap::from([(0x77, (3, None))]));

    // A profile of ours that is gone is made again, with one note about it.
    switch_it(&mut d, &mut s, r"E:\e\Other.exe", Level::On).unwrap();
    d.disk.list.remove(&format!("{OURS}Other.exe"));
    switch_it(&mut d, &mut s, r"E:\e\Other.exe", Level::On).unwrap();
    assert_eq!(s.changes.len(), 1);
}

#[test]
fn nvidias_own_choice_is_told() {
    let mut d = Made::new(61047);
    let mut s = Store::default();
    let told = |d: &Made| GAMES.map(|p| (state(d, p).level, state(d, p).nvidia));
    let nvidia = [Some(true), Some(false), None, None, Some(true), Some(true), None];
    let levels = [Level::On, Level::Off, Level::Off, Level::Off, Level::On, Level::On, Level::Off];
    assert_eq!(told(&d), std::array::from_fn(|i| (levels[i], nvidia[i])));
    for path in GAMES {
        switch_it(&mut d, &mut s, path, Level::Full).unwrap();
    }
    assert_eq!(told(&d), nvidia.map(|n| (Level::Full, n)));
}

fn run(file: &str, level: Level, window: u64, fps: f64) -> Run {
    Run { game: "A\tgame".into(), file: file.into(), level, window, fps, low: fps / 2.0, seconds: 60.0, when: "2026-12-20 05:10".into(), series: "".into() }
}

#[test]
fn the_notes_survive_and_a_spoiled_line_does_no_harm() {
    let s = Store {
        changes: vec![Change { profile: "RUST".into(), made: false, before: vec![(ENABLE, Before::Nothing), (MODE, Before::Nvidia(2)), (SIZE, Before::Own(8 << 30)), (NEWER, Before::Own(0))] }],
        added: vec![Game { name: "Ünï".into(), path: r"E:\x\y.exe".into() }],
        runs: vec![Run { game: "A game".into(), ..run("y.exe", Level::Full, 8192, 61.5) }, Run { game: "B".into(), series: "77".into(), ..run("z.exe", Level::More, 8192, 9.0) }],
        switched: vec![("y.exe".into(), 133_000_000_000_000_000)],
        trying: Some((Game { name: "T".into(), path: r"E:\t.exe".into() }, Level::On)),
    };
    assert_eq!(Store::parse(&s.text()), s);
    let spoiled = format!("{}change\trun\ngame\t\nrun\ta\tb\tmaybe\t1\t1\t1\t1\t1\nrun\ta\tb\ton\tx\ty\tz\t1\t2\nswitched\ta\tb\nchange\tX\t1\tzz\tf=é\tf=\n\u{0}\u{1}", s.text());
    let p = Store::parse(&spoiled);
    assert_eq!((p.runs, p.added, p.switched), (s.runs, s.added, s.switched));
    // As the first version of this program wrote it.
    let old = "run\tData Center Tycoon\tAITycoon-Win64-Shipping.exe\ton\t8192\t52.94\t49.12\t60.0\t2026-12-20 16:20\n";
    let p = Store::parse(old);
    assert_eq!((p.runs.len(), p.runs[0].level, p.runs[0].fps, p.runs[0].series.as_str()), (1, Level::On, 52.94, ""));
}

#[test]
fn the_games_program_is_found() {
    let of = |name: &str, home: &str, files: &[(&str, u64)], folders: &[&str]| {
        let files: Vec<(String, u64)> = files.iter().map(|f| (f.0.to_string(), f.1)).collect();
        let folders: Vec<String> = folders.iter().map(|f| f.to_string()).collect();
        choose(name, home, &files, &folders).map(|i| files[i].0.clone()).unwrap_or_default()
    };
    // Sizes and names as they are in the real games' folders.
    let rust = [("Rust.exe", 3_800_000), ("RustClient.exe", 650_000), ("UnityCrashHandler64.exe", 1_100_000)];
    assert_eq!(of("Rust", "Rust", &rust, &["RustClient_Data"]), "RustClient.exe");
    let tycoon = [("AITycoon.exe", 200_000), (r"AITycoon\Binaries\Win64\AITycoon-Win64-Shipping.exe", 170_000_000)];
    assert_eq!(of("Data Center Tycoon", "DataCenter Tycoon", &tycoon, &["AITycoon"]), tycoon[1].0);
    let se2 = [
        (r"Game2\SpaceEngineers2.exe", 265_560),
        (r"Game2\fmodcli\QtWebEngineProcess.exe", 677_720),
        (r"Game2\VRage.ContentPipeline.Builder.exe", 166_744),
        (r"redist\dotnet-runtime-9.0-latest.exe", 60_732_976),
    ];
    assert_eq!(of("Space Engineers 2", "SpaceEngineers2", &se2, &["Game2"]), se2[0].0);
    let gta = [
        ("GTA5.exe", 47_467_128),
        ("GTA5_BE.exe", 1_473_144),
        ("GTAVLauncher.exe", 572_536),
        ("PlayGTAV.exe", 572_536),
        (r"BattlEye\BEService_x64.exe", 17_800_000),
        ("uninstall.exe", 1_023_608),
    ];
    assert_eq!(of("Grand Theft Auto V", "Grand Theft Auto V Legacy", &gta, &["BattlEye"]), "GTA5.exe");
    assert_eq!(of("Tool only", "x", &[("setup.exe", 5_000_000)], &[]), "");
    assert!(is_helper(r"Engine\Extras\Redist\en-us\UEPrereqSetup_x64.exe") && !is_helper(r"bin\x64\Cyberpunk2077.exe"));
}

#[test]
fn the_stores_lists_are_read() {
    let vdf = "\"libraryfolders\"\n{\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\SteamLibrary\"\n\t\t\"pathology\"\t\t\"no\"\n";
    assert_eq!(values(vdf, "path"), [r"E:\SteamLibrary"]);
    let epic = "{\n\t\"DisplayName\": \"Fort\\\"nite\",\n\t\"LaunchExecutable\": \"\",\n\t\"bIsApplication\": true\n}";
    assert_eq!(values(epic, "DisplayName"), ["Fort\"nite"]);
    assert_eq!(values(epic, "LaunchExecutable"), [""]);
    assert!(values(epic, "bIsApplication").is_empty());
    let root: Vec<u8> = b"RGBX\x01\0\0\0".iter().copied().chain("XboxGames\0".encode_utf16().flat_map(u16::to_le_bytes)).collect();
    assert_eq!(gaming_root(&root).as_deref(), Some("XboxGames"));
    assert_eq!((gaming_root(b"RGBX"), gaming_root(b"MZ")), (None, None));
    let xml = "<Game><ExecutableList>\n<Executable Id=\"Game\" Name=\"Clover Pit.exe\" /></ExecutableList></Game>";
    assert_eq!(attribute(xml, "Executable", "Name").as_deref(), Some("Clover Pit.exe"));
    assert_eq!(attribute("<Game/>", "Executable", "Name"), None);
    let g = |n: &str, p: &str| Game { name: n.into(), path: p.into() };
    let all = tidy(vec![g("b", "E:/x/B.exe"), g("a", r"E:\a.exe"), g("B again", r"e:\X\b.exe"), g(" ", "c")]);
    assert_eq!(all, [g("a", r"E:\a.exe"), g("b", r"E:\x\B.exe")]);
}

#[test]
fn the_frame_rate_is_right() {
    // 100 frames a second for 10 s, and ten frames that took 100 ms.
    let mut t = vec![0i64];
    for i in 0..1000 {
        t.push(t[i] + if i % 100 == 50 { 100_000 } else { 10_000 });
    }
    let r = rate(&t, 1_000_000).unwrap();
    assert!((r.average - 1000.0 / 10.9).abs() < 0.01 && (r.low - 10.0).abs() < 0.001 && r.frames == 1001);
    assert_eq!(rate(&t[..15], 1_000_000), None);
    assert_eq!(rate(&[5; 100], 1_000_000), None);
    assert_eq!(rate(&[], 1_000_000), None);
}

#[test]
fn the_best_is_found() {
    use Level::{Full, More, Off, On};
    let of = |start: Level, runs: &[(f64, f64)]| {
        let mut g = Guide::new(Game { name: "A game".into(), path: "a.exe".into() }, start, "1".into());
        for (l, r) in LEVELS.into_iter().zip(runs) {
            assert_eq!(g.next(), Some(l));
            let step = format!("Step {} of 4, {}.", l as usize + 1, l.name());
            assert!(g.text().contains(&step), "{}", g.text());
            g.note(l, r.0, r.1);
        }
        assert_eq!(g.next(), None);
        (g.best(), g.text())
    };
    let (best, text) = of(Off, &[(52.0, 40.0), (57.2, 44.0), (60.1, 45.0), (64.0, 47.0)]);
    let wanted = "A game: Off 52, On 57, 1.5 GB 60, Full 64 fps. Best: Full, +23%, 1% lows +18%. It is now set to Full, from its next start.";
    assert_eq!((best, text.as_str()), (Full, wanted));
    // As the tester had it: on already, faster with 1.5 GB, and no faster with all of it.
    assert_eq!(of(On, &[(80.0, 60.0), (86.0, 60.0), (101.0, 70.0), (101.5, 70.0)]).0, More);
    assert_eq!(of(On, &[(80.0, 60.0), (86.0, 60.0), (101.0, 70.0), (90.0, 70.0)]).0, More);
    // Our first Dead Space remake round, RTX 2060 6 GB, 1440p High, DLSS Balanced: as fast, and much
    // smoother. (A second round showed that was the game warming up, not the setting.)
    let dead_space = [(66.20, 29.91), (67.46, 29.27), (67.82, 54.65)];
    let (best, text) = of(On, &[dead_space[0], dead_space[1], dead_space[2], (67.9, 30.0)]);
    assert_eq!(best, More);
    assert!(text.contains("Off 66, On 67, 1.5 GB 68, Full 68 fps. Best: 1.5 GB, 1% lows +83%. It is now set to 1.5 GB"), "{text}");
    assert_eq!(of(On, &[dead_space[0], dead_space[1], dead_space[2], (71.5, 54.0)]).0, Full);
    // Smoother, but clearly slower, does not count; a little slower and much smoother does.
    assert_eq!(of(On, &[(60.0, 30.0), (60.0, 30.0), (57.0, 50.0), (57.0, 30.0)]).0, On);
    assert_eq!(of(On, &[(60.0, 30.0), (60.0, 30.0), (58.5, 50.0), (58.0, 31.0)]).0, More);
    // Our second Dead Space round, and Full measured after it: 1.5 GB no faster than On, Full 4% faster
    // (and On measured once more after Full, 67.0: so it was not the game settling).
    let (best, text) = of(On, &[(64.92, 54.68), (68.08, 56.40), (68.76, 56.21), (70.79, 55.31)]);
    assert_eq!((best, text.as_str()), (Full, "A game: Off 65, On 68, 1.5 GB 69, Full 71 fps. Best: Full, +9%. It is now set to Full, from its next start."));
    // Where the game had Full and nothing is clearly better, it keeps it.
    assert_eq!(of(Full, &[(80.0, 60.0), (86.0, 60.0), (86.0, 60.0), (86.0, 60.0)]).0, Full);
    // No clear difference: it stays as it was. Two that are as fast: the smaller change.
    let (best, text) = of(On, &[(52.0, 40.0), (52.5, 41.0), (51.8, 39.0), (52.2, 40.0)]);
    assert_eq!((best, text.as_str()), (On, "A game: Off 52, On 52, 1.5 GB 52, Full 52 fps. About the same. It goes back to On, from its next start."));
    assert_eq!(of(Off, &[(52.0, 40.0), (57.2, 44.0), (57.5, 44.0), (57.0, 44.0)]).0, On);
    // Slower with it, though NVIDIA has it on.
    let (best, text) = of(On, &[(60.0, 50.0), (55.0, 45.0), (50.0, 45.0), (50.0, 45.0)]);
    assert!(best == Off && text.contains("Best: Off. It is now set to Off"), "{text}");
    // Faster, but it stutters.
    assert_eq!(of(Off, &[(60.0, 50.0), (66.0, 30.0), (63.0, 50.0), (62.0, 50.0)]).0, More);
    assert_eq!(of(Off, &[(60.0, 50.0), (66.0, 30.0), (50.0, 50.0), (50.0, 50.0)]).0, Off);
}

#[test]
fn only_measurements_of_one_spot_are_compared() {
    let s = |series: &str, level, fps| Run { series: series.into(), ..run("y.exe", level, 8192, fps) };
    let fps = |runs: &[Run]| measured(runs, "Y.EXE", 8192).map(|a| a.map(|a| a.fps));
    let mut runs = vec![s("", Level::Off, 50.0), s("", Level::On, 60.0), s("1", Level::Off, 100.0)];
    // One that was stopped after its first measurement compares nothing.
    assert_eq!(fps(&runs), [Some(50.0), Some(60.0), None, None]);
    assert!(!slower(&runs, "y.exe", 8192));
    runs.extend([s("1", Level::On, 90.0), s("1", Level::Full, 80.0), run("y.exe", Level::On, 256, 1.0), run("z.exe", Level::On, 8192, 1.0)]);
    assert_eq!(fps(&runs), [Some(100.0), Some(90.0), None, Some(80.0)]);
    assert!(slower(&runs, "y.exe", 8192));
    // A single one, later, at the old spot.
    runs.push(s("", Level::Off, 52.0));
    assert_eq!(fps(&runs), [Some(51.0), Some(60.0), None, None]);
    assert_eq!(fps(&[]), [None; 4]);
}

#[test]
fn the_results_say_what_was_measured_and_nothing_private() {
    use Level::{Full, Off, On};
    let runs = vec![run("y.exe", Off, 8192, 50.0), run("Y.exe", Off, 8192, 54.0), run("y.exe", On, 8192, 57.2), run("y.exe", On, 256, 10.0)];
    let m = measured(&runs, "y.exe", 8192);
    let (off, on) = (m[0].unwrap(), m[1].unwrap());
    assert_eq!((off.fps, off.runs, on.fps, m[2]), (52.0, 2, 57.2, None));
    assert!((gain(off, on) - 10.0).abs() < 1e-9);
    assert_eq!((best(&m, Off), best(&m, On), best(&m, Full)), (On, On, Full));

    let s = State { profile: Some("X".into()), level: On, nvidia: None };
    for level in LEVELS {
        assert_eq!(verdict(&m, level), "Off 52, On 57 fps. Best: On, +10%, 1% lows +10%.");
    }
    assert_eq!(detail(&s, &runs, r"E:\secret\y.exe", 8192), "Off 52, On 57 fps. Best: On, +10%, 1% lows +10%.");
    assert_eq!(detail(&s, &[], r"E:\secret\y.exe", 8192), "On. Not measured yet.");
    assert_eq!(detail(&s, &runs[..1], "y.exe", 8192), "Off 50 fps. \"Find the best\" measures the others too.");
    let card = Card { name: "NVIDIA GeForce RTX 2060".into(), id: "10de:1e89".into(), memory: 6144, window: 8192, driver: 61047 };
    assert_eq!((card.all(), Card { window: 256, ..card.clone() }.all()), (WHOLE, WHOLE));
    let mut runs = runs;
    runs.extend([Off, On, Full].map(|l| Run { series: "1".into(), ..run("y.exe", l, 8192, 40.0 + 4.0 * (l != Off) as u8 as f64 + 4.0 * (l == Full) as u8 as f64) }));
    let store = Store { runs, ..Store::default() };
    let t = log("1.2.0", Some(&card), &[("CPU", "Some CPU".into())], &store, &[("My game".into(), r"E:\secret\y.exe".into(), s.clone()), ("Library".into(), r"E:\w.exe".into(), s)]);
    for part in [
        "(10de:1e89), 6 GB of memory",
        "Window:  8 GB, open",
        "Driver:  610.47",
        "My game (y.exe)",
        "Now on.",
        "  FULL      48.0 fps",
        "On against Off with the 8 GB window: +10.0% fps, +10.0% in the slowest 1% (1 and 2 runs)",
        "Switched, but not measured: 1\n",
        "Full against Off with the 8 GB window: +20.0% fps",
    ] {
        assert!(t.contains(part), "{part} is not in:\n{t}");
    }
    assert!(!t.contains("secret") && !t.contains("Library") && !t.contains(r"E:\"));
    assert!(about(Some(&card)).contains("open, 8 GB"));
    assert!(about(Some(&Card { window: 256, ..card })).contains("NOT open"));
    assert!(about(None).contains("No NVIDIA card"));
}
