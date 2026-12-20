//! Finds the games on this PC, from the lists that Steam, Epic, GOG, Ubisoft, EA, Rockstar and the
//! Xbox app keep. It only reads. Games from elsewhere are added by hand, or by measuring them.

use crate::store::Game;
use crate::sys::{GetDriveTypeW, SHARED, folder, registry_keys};
use crate::win::{GetLogicalDrives, registry_text, wide};
use std::fs;
use std::path::{Path, PathBuf};

/// All of them, by name, each program once.
pub fn games(added: &[Game]) -> Vec<Game> {
    let mut all: Vec<Game> = added.iter().filter(|g| Path::new(&g.path).is_file()).cloned().collect();
    for found in [steam(), epic(), gog(), folders(), xbox()] {
        all.extend(found);
    }
    tidy(all)
}

pub fn tidy(all: Vec<Game>) -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    for mut g in all {
        g.path = g.path.replace('/', "\\");
        // Minecraft's launcher stands beside the game itself.
        if !g.name.trim().is_empty() && !g.name.ends_with(" Launcher") && !out.iter().any(|o| o.path.eq_ignore_ascii_case(&g.path)) {
            out.push(g);
        }
    }
    out.sort_by_key(|g| g.name.to_lowercase());
    out
}

fn game(name: &str, top: &Path) -> Option<Game> {
    let path = program(name, top)?;
    Some(Game { name: name.trim().into(), path: path.to_str()?.into() })
}

/// Parts of Steam itself, and tools that are no games.
const NO_GAMES: &[&str] = &["228980", "250820", "993090", "431960", "1070560", "1391110", "1628350"];

fn steam() -> Vec<Game> {
    let Some(home) = registry_text(r"SOFTWARE\WOW6432Node\Valve\Steam", "InstallPath") else { return Vec::new() };
    let libraries = fs::read_to_string(Path::new(&home).join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let mut places = values(&libraries, "path");
    places.push(home);
    places.sort_by_key(|p| p.to_lowercase());
    places.dedup_by_key(|p| p.to_lowercase());
    let mut out = Vec::new();
    for apps in places.iter().map(|p| Path::new(p).join("steamapps")) {
        for e in fs::read_dir(&apps).into_iter().flatten().flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            if !file.starts_with("appmanifest_") || !file.ends_with(".acf") {
                continue;
            }
            let text = fs::read_to_string(e.path()).unwrap_or_default();
            let one = |key| values(&text, key).into_iter().next().unwrap_or_default();
            if NO_GAMES.contains(&one("appid").as_str()) || one("name").starts_with("Proton ") || one("installdir").is_empty() {
                continue;
            }
            out.extend(game(&one("name"), &apps.join("common").join(one("installdir"))));
        }
    }
    out
}

/// What stands behind a key in Steam's files (`"key"  "value"`) and in Epic's (`"key": "value"`).
pub fn values(text: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim_start().strip_prefix('"').and_then(|l| l.strip_prefix(key)).and_then(|l| l.strip_prefix('"')) else {
            continue;
        };
        let Some(rest) = rest.trim_start().trim_start_matches(':').trim_start().strip_prefix('"') else { continue };
        let (mut v, mut letters) = (String::new(), rest.chars());
        while let Some(c) = letters.next() {
            match c {
                '"' => break,
                '\\' => v.extend(letters.next()),
                c => v.push(c),
            }
        }
        out.push(v);
    }
    out
}

fn epic() -> Vec<Game> {
    let Some(home) = folder(SHARED) else { return Vec::new() };
    let list = fs::read_dir(Path::new(&home).join(r"Epic\EpicGamesLauncher\Data\Manifests"));
    list.into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| {
            let text = fs::read_to_string(e.path()).ok()?;
            let one = |key| values(&text, key).into_iter().next().filter(|v| !v.is_empty());
            // Without a program of its own it is only a part of another game.
            one("LaunchExecutable")?;
            game(&one("DisplayName")?, Path::new(&one("InstallLocation")?))
        })
        .collect()
}

fn gog() -> Vec<Game> {
    let key = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    registry_keys(key)
        .iter()
        .filter_map(|k| {
            let k = format!("{key}\\{k}");
            let (name, path) = (registry_text(&k, "gameName")?, registry_text(&k, "exe")?);
            Path::new(&path).is_file().then_some(Game { name, path })
        })
        .collect()
}

/// The stores that only tell the game's folder.
fn folders() -> Vec<Game> {
    let mut out = Vec::new();
    for (key, values) in [
        (r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs", &["InstallDir"][..]),
        (r"SOFTWARE\WOW6432Node\EA Games", &["Install Dir"]),
        (r"SOFTWARE\WOW6432Node\Electronic Arts", &["Install Dir"]),
        (r"SOFTWARE\WOW6432Node\Rockstar Games", &["InstallFolder", "InstallFolderEpic", "InstallFolderXboxPc"]),
    ] {
        for k in registry_keys(key) {
            if ["Launcher", "Rockstar Games Social Club"].contains(&k.as_str()) {
                continue;
            }
            for top in values.iter().filter_map(|v| registry_text(&format!("{key}\\{k}"), v)) {
                let top = Path::new(top.trim_end_matches(['\\', '/'])).to_path_buf();
                // Ubisoft's keys are numbers: there the folder has the name.
                let name = if k.bytes().all(|c| c.is_ascii_digit()) { top.file_name().and_then(|n| n.to_str()).unwrap_or("") } else { &k };
                out.extend(game(name, &top));
            }
        }
    }
    out
}

/// Every drive with Xbox games has a `.GamingRoot` that names their folder.
fn xbox() -> Vec<Game> {
    let mut out = Vec::new();
    let drives = unsafe { GetLogicalDrives() };
    for letter in (0..26).filter(|i| drives >> i & 1 != 0).map(|i| (b'A' + i) as char) {
        let root = format!("{letter}:\\");
        if unsafe { GetDriveTypeW(wide(&root).as_ptr()) } != 3 {
            continue;
        }
        let Some(place) = fs::read(format!("{root}.GamingRoot")).ok().and_then(|b| gaming_root(&b)) else { continue };
        for e in fs::read_dir(Path::new(&root).join(place)).into_iter().flatten().flatten() {
            let content = e.path().join("Content");
            let Ok(config) = fs::read_to_string(content.join("MicrosoftGame.config")) else { continue };
            let folder_name = e.file_name().to_string_lossy().into_owned();
            // Its own name can be a reference into another file; the folder has the plain one.
            let path = attribute(&config, "Executable", "Name").map(|f| content.join(f)).filter(|p| p.is_file());
            match path.as_ref().filter(|p| !is_helper(&p.to_string_lossy())).and_then(|p| p.to_str()) {
                Some(path) => out.push(Game { name: folder_name, path: path.into() }),
                None => out.extend(game(&folder_name, &content)),
            }
        }
    }
    out
}

pub fn gaming_root(b: &[u8]) -> Option<String> {
    let text: Vec<u16> = b.strip_prefix(b"RGBX")?.get(4..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(crate::win::narrow(&text)).filter(|t| !t.is_empty())
}

/// `<element ... name="value"`
pub fn attribute(xml: &str, element: &str, name: &str) -> Option<String> {
    let inside = xml.split(&format!("<{element} ")).nth(1)?.split('>').next()?;
    let v = format!(" {inside}").split(&format!(" {name}=\"")).nth(1)?.split('"').next()?.to_string();
    Some(v).filter(|v| !v.is_empty())
}

/// The game's own program in its folder.
fn program(name: &str, top: &Path) -> Option<PathBuf> {
    let (mut found, mut folders, mut seen) = (Vec::new(), Vec::new(), 0);
    walk(top, top, 0, &mut seen, &mut found, &mut folders);
    let home = top.file_name()?.to_str()?;
    choose(name, home, &found, &folders).map(|i| top.join(&found[i].0))
}

fn walk(top: &Path, at: &Path, deep: u32, seen: &mut u32, found: &mut Vec<(String, u64)>, folders: &mut Vec<String>) {
    for e in fs::read_dir(at).into_iter().flatten().flatten() {
        *seen += 1;
        // Enough: no game hides its program behind this many files.
        if *seen > 30_000 {
            return;
        }
        let (Ok(kind), path) = (e.file_type(), e.path()) else { continue };
        let Some(short) = path.strip_prefix(top).ok().and_then(|p| p.to_str()).map(String::from) else { continue };
        if kind.is_dir() {
            folders.push(short);
            if deep < 5 {
                walk(top, &path, deep + 1, seen, found, folders);
            }
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
            found.push((short, e.metadata().map(|m| m.len()).unwrap_or(0)));
        }
    }
}

/// Programs beside a game that are not the game.
pub fn is_helper(path: &str) -> bool {
    let path = path.to_lowercase();
    [
        "unins", "crash", "redist", "setup", "install", "helper", "report", "anticheat", "anti-cheat", "battleye", "beservice", "_be.exe",
        "dotnet", "qtwebengine", "createdump", "ffmpeg", "cefprocess", "subprocess", "overlay", "updater", "dxwebsetup", "fmodcli",
        "shaderbuilder", "contentpipeline", "touchup", "cleanup", "activation",
    ]
    .iter()
    .any(|w| path.contains(w))
}

/// Which of a folder's programs (path and size) is the game.
pub fn choose(name: &str, home: &str, files: &[(String, u64)], folders: &[String]) -> Option<usize> {
    let plain = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let names = [plain(name), plain(home)];
    let score = |path: &str, size: u64| {
        let stem = path.strip_suffix(".exe").or(path.strip_suffix(".EXE")).unwrap_or(path);
        let short = plain(crate::switch::file(stem));
        let mut n = size.max(1).ilog2() as i32 * 5;
        let low = path.to_lowercase();
        // Unreal's and Unity's games say so themselves.
        if low.ends_with("-shipping.exe") {
            n += 400;
        }
        if folders.iter().any(|f| f.eq_ignore_ascii_case(&format!("{stem}_Data"))) {
            n += 300;
        }
        if short.len() >= 3 && names.iter().any(|w| w.len() >= 3 && (w.contains(&short) || short.contains(w.as_str()))) {
            n += 200;
        }
        for (word, less) in [("launcher", 150), ("server", 150), ("editor", 100), ("tool", 100), ("bench", 100)] {
            if low.contains(word) && !names[0].contains(word) {
                n -= less;
            }
        }
        n
    };
    (0..files.len())
        .filter(|&i| !is_helper(&files[i].0))
        .max_by_key(|&i| (score(&files[i].0, files[i].1), std::cmp::Reverse(i)))
}
