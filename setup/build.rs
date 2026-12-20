//! Packs both sticks from `..\dist` into the program, and gives it its icon, its version and its
//! manifest (the one that makes Windows ask "Allow this app to make changes?").

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

#[path = "resources.rs"]
mod resources;

const GAMES: &str = "Scorpions-Rebar-Games.exe";
/// The files a stick must hold: the plain one, then the one for Secure Boot.
/// The window for the games comes first: if it is open, nothing is replaced.
const PLAIN: &[&str] = &[GAMES, "EFI/BOOT/BOOTX64.EFI", "READ ME FIRST.txt", "LICENSE.md"];
const SECURE: &[&str] = &[
    GAMES,
    "EFI/BOOT/BOOTX64.EFI",
    "EFI/BOOT/grubx64.efi",
    "EFI/BOOT/mmx64.efi",
    "scorpions-rebar.cer",
    "READ ME FIRST.txt",
    "SHIM LICENCES.txt",
    "LICENSE.md",
];

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let dist = here.parent().unwrap().join("dist");

    let program = fs::read_to_string(here.parent().unwrap().join("Cargo.toml")).unwrap();
    assert!(
        program.contains(&format!("version = \"{version}\"")),
        "setup/Cargo.toml says {version}, but the program's Cargo.toml has another version"
    );
    println!("cargo:rerun-if-changed=../Cargo.toml");

    let mut code = String::new();
    for (name, folder, files) in [("PLAIN", "stick", PLAIN), ("SECURE", "stick-secure-boot", SECURE)] {
        let folder = dist.join(folder);
        println!("cargo:rerun-if-changed={}", folder.display());
        check(&folder, files, &version);
        writeln!(code, "pub static {name}: &[File] = &[").unwrap();
        for f in files {
            let path = folder.join(f);
            println!("cargo:rerun-if-changed={}", path.display());
            let data = format!("{name}-{}", f.replace(['/', ' '], "_"));
            fs::copy(&path, out.join(&data)).unwrap();
            writeln!(
                code,
                "    File {{ path: {:?}, data: include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{data}\")) }},",
                f.replace('/', "\\")
            )
            .unwrap();
        }
        code.push_str("];\n");
    }
    fs::write(out.join("packages.rs"), code).unwrap();

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rerun-if-changed=app.manifest");
        println!("cargo:rerun-if-changed=scorpion.ico");
        println!("cargo:rerun-if-changed=resources.rs");
        let res = out.join("setup.res");
        let data = resources::make(&here, &here.join("scorpion.ico"), &version, "Scorpion's Rebar Setup", "scorpions-rebar-setup");
        fs::write(&res, data).unwrap();
        println!("cargo:rustc-link-arg-bins={}", res.display());
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
        // Only Windows' own copies of its DLLs, never one that lies beside this program.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo:rustc-link-arg-bins=/DEBUG:NONE");
    }
}

/// The folder holds exactly these files, and its text names this version.
fn check(folder: &Path, files: &[&str], version: &str) {
    let mut found = Vec::new();
    walk(folder, folder, &mut found);
    found.sort();
    let mut wanted: Vec<String> = files.iter().map(|f| f.to_string()).collect();
    wanted.sort();
    assert!(
        found == wanted,
        "{} must hold {wanted:?}, and holds {found:?}: build both sticks first: secure-boot\\make-stick.ps1",
        folder.display()
    );
    let text = fs::read_to_string(folder.join("READ ME FIRST.txt")).unwrap();
    assert!(
        text.starts_with(&format!("SCORPION'S REBAR {version}")),
        "{} is not version {version}",
        folder.display()
    );
    let (games, title) = (fs::read(folder.join(GAMES)).unwrap(), format!("Rebar Games {version}"));
    assert!(games.windows(title.len()).any(|w| w == title.as_bytes()), "{GAMES} is not version {version}");
}

fn walk(top: &Path, folder: &Path, found: &mut Vec<String>) {
    let Ok(list) = fs::read_dir(folder) else { return };
    for e in list {
        let path = e.unwrap().path();
        if path.is_dir() {
            walk(top, &path, found);
        } else {
            found.push(path.strip_prefix(top).unwrap().to_str().unwrap().replace('\\', "/"));
        }
    }
}
