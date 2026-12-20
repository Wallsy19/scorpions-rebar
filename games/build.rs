//! Gives the program its icon, its version and its manifest (the one that makes Windows ask "Allow
//! this app to make changes?": NVIDIA's driver takes a changed setting only from an administrator).

use std::path::PathBuf;
use std::{env, fs};

#[path = "../setup/resources.rs"]
mod resources;

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let top = here.parent().unwrap();
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let program = fs::read_to_string(top.join("Cargo.toml")).unwrap();
    assert!(
        program.contains(&format!("version = \"{version}\"")),
        "games/Cargo.toml says {version}, but the program's Cargo.toml has another version"
    );
    for f in ["../Cargo.toml", "../setup/resources.rs", "../setup/scorpion.ico", "app.manifest", "build.rs"] {
        println!("cargo:rerun-if-changed={f}");
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let res = PathBuf::from(env::var("OUT_DIR").unwrap()).join("games.res");
        let icon = top.join("setup").join("scorpion.ico");
        fs::write(&res, resources::make(&here, &icon, &version, "Scorpion's Rebar Games", "scorpions-rebar-games")).unwrap();
        println!("cargo:rustc-link-arg-bins={}", res.display());
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
        // Only Windows' own copies of its DLLs, never one that lies beside this program.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        println!("cargo:rustc-link-arg-bins=/DEBUG:NONE");
    }
}
