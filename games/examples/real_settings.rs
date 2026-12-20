//! Switches real NVIDIA profiles off, on, to 1.5 GB, to the full size and back, and checks that not one of all the settings is
//! left changed. As administrator: `real_settings <folder for the report>`.

use games::card;
use games::driver::Nvidia;
use games::store::Store;
use games::switch::{Driver, LEVELS, OPTIONS, SIZE, set, state, undo};
use std::collections::HashSet;
use std::fmt::Write as _;

/// NVIDIA has it on, has it off, has a profile without it, has no profile, has a size and options
/// of its own, and has a size of 1.5 GB.
const GAMES: [&str; 6] =
    [r"C:\x\Cyberpunk2077.exe", r"C:\x\GTA5.exe", r"C:\x\RustClient.exe", r"C:\x\scorpions-rebar-no-such-game.exe", r"C:\x\RDR2.exe", r"C:\x\Deathloop.exe"];
const WHOLE: u64 = 8 << 30;

fn main() {
    let folder = std::env::args().nth(1).expect("a folder");
    let mut report = String::new();
    let result = run(&mut report);
    writeln!(report, "{}\nEND", result.map_or_else(|e| format!("FAILED: {e}"), |_| "everything passed".into())).unwrap();
    std::fs::write(format!("{folder}\\real-settings.txt"), report).unwrap();
}

fn run(report: &mut String) -> Result<(), String> {
    let open = Nvidia::open;
    let all = || open().map(|d| d.everything());
    let first = all()?;
    let known: HashSet<_> = first.iter().collect();
    let mut say = |t: String| writeln!(report, "{t}").unwrap();
    say(format!("driver {}, {} settings and profiles, {:?}", open()?.version(), first.len(), card::read(0)));
    let mut s = Store::default();
    let mut result = Ok(());
    'games: for path in GAMES {
        let was = state(&open()?, path);
        let others = LEVELS.into_iter().filter(|l| *l != was.level);
        for to in others.chain([was.level]) {
            if let Err(e) = set(&mut open()?, &mut s, &mut |_| Ok(()), path, "Test", to, WHOLE) {
                result = Err(format!("{path}: {e}"));
                break 'games;
            }
            let now = state(&open()?, path);
            let after = all()?;
            let changed = after.iter().filter(|a| !known.contains(a)).count();
            let d = open()?;
            let value = |id| now.profile.as_ref().and_then(|p| d.read(p, id)).map(|v| v.now);
            say(format!("{path}: asked {to:?}, now {now:?}, size {:x?}, options {:x?}, {changed} entries differ", value(SIZE), value(OPTIONS)));
            if now.level != to || (to == was.level && after != first) || (to != was.level && changed == 0) {
                result = Err(format!("{path} is not as it should be"));
                break 'games;
            }
        }
    }
    // All at once, undone at once; also what a failure above left.
    if result.is_ok() {
        for path in GAMES {
            set(&mut open()?, &mut s, &mut |_| Ok(()), path, "Test", LEVELS[3], WHOLE)?;
        }
        say(format!("{} profiles changed at once", s.changes.len()));
        // The notes as they come back from the disk.
        s = Store::parse(&s.text());
    }
    let n = undo(&mut open()?, &mut s, &mut |_| Ok(()))?;
    let same = all()? == first;
    say(format!("undone: {n}; every setting as before: {same}"));
    result.and(if same { Ok(()) } else { Err("something was left changed".into()) })
}
