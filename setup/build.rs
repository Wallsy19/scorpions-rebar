//! Packs both sticks from `..\dist` into the program, and gives it its icon, its version and its
//! manifest (the one that makes Windows ask "Allow this app to make changes?").

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

/// The files a stick must hold: the plain one, then the one for Secure Boot.
const PLAIN: &[&str] = &["EFI/BOOT/BOOTX64.EFI", "READ ME FIRST.txt", "LICENSE.md"];
const SECURE: &[&str] = &[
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
        let res = out.join("setup.res");
        fs::write(&res, resources(&here, &version)).unwrap();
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
        "{} must hold {wanted:?}, and holds {found:?}: build both sticks first (see README, Build)",
        folder.display()
    );
    let text = fs::read_to_string(folder.join("READ ME FIRST.txt")).unwrap();
    assert!(
        text.starts_with(&format!("SCORPION'S REBAR {version}")),
        "{} is not version {version}",
        folder.display()
    );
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

/// A compiled resource file (.res), as `rc.exe` would make it.
fn resources(here: &Path, version: &str) -> Vec<u8> {
    let mut res = Vec::new();
    entry(&mut res, 0, 0, 0, &[]);

    // The icon: its pictures one by one, then the list of them.
    let ico = fs::read(here.join("scorpion.ico")).unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut group = ico[..6].to_vec();
    for i in 0..count {
        let e = &ico[6 + 16 * i as usize..][..16];
        let size = u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize;
        let at = u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize;
        entry(&mut res, 3, i + 1, 0x409, &ico[at..at + size]);
        group.extend(&e[..12]);
        group.extend((i + 1).to_le_bytes());
    }
    entry(&mut res, 14, 1, 0x409, &group);
    entry(&mut res, 16, 1, 0x409, &version_info(version));
    entry(&mut res, 24, 1, 0x409, &fs::read(here.join("app.manifest")).unwrap());
    res
}

fn entry(res: &mut Vec<u8>, kind: u16, name: u16, language: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    for id in [kind, name] {
        res.extend(0xffffu16.to_le_bytes());
        res.extend(id.to_le_bytes());
    }
    res.extend(0u32.to_le_bytes());
    res.extend(if kind == 0 { 0u16 } else { 0x1030 }.to_le_bytes());
    res.extend(language.to_le_bytes());
    res.extend([0; 8]);
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

/// What Windows shows under Properties, Details, and in its question before the program starts.
fn version_info(version: &str) -> Vec<u8> {
    let n: Vec<u32> = version.split('.').map(|p| p.parse().unwrap()).collect();
    let (high, low) = (n[0] << 16 | n[1], n[2] << 16);
    let mut fixed = Vec::new();
    for v in [0xfeef04bd, 0x10000, high, low, high, low, 0x3f, 0, 0x40004, 1, 0, 0, 0u32] {
        fixed.extend(v.to_le_bytes());
    }
    let strings: Vec<u8> = [
        ("CompanyName", "Wallsy"),
        ("FileDescription", "Scorpion's Rebar Setup"),
        ("FileVersion", version),
        ("InternalName", "scorpions-rebar-setup"),
        ("LegalCopyright", "Copyright (C) 2026 Wallsy"),
        ("OriginalFilename", "scorpions-rebar-setup.exe"),
        ("ProductName", "Scorpion's Rebar"),
        ("ProductVersion", version),
    ]
    .iter()
    .fold(Vec::new(), |mut all, (k, v)| {
        let text: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        all.resize(all.len().next_multiple_of(4), 0);
        all.extend(block(k, 1, text.len() / 2, &text, &[]));
        all
    });
    let table = block("040904B0", 1, 0, &[], &strings);
    let info = block("StringFileInfo", 1, 0, &[], &table);
    let translation = block("Translation", 0, 4, &[0x09, 0x04, 0xb0, 0x04], &[]);
    let vars = block("VarFileInfo", 1, 0, &[], &translation);
    let mut children = info;
    children.resize(children.len().next_multiple_of(4), 0);
    children.extend(vars);
    block("VS_VERSION_INFO", 0, fixed.len(), &fixed, &children)
}

fn block(key: &str, text: u16, value_len: usize, value: &[u8], children: &[u8]) -> Vec<u8> {
    let mut b = vec![0; 2];
    b.extend((value_len as u16).to_le_bytes());
    b.extend(text.to_le_bytes());
    b.extend(key.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    b.resize(b.len().next_multiple_of(4), 0);
    b.extend(value);
    if !children.is_empty() {
        b.resize(b.len().next_multiple_of(4), 0);
        b.extend(children);
    }
    let len = b.len() as u16;
    b[..2].copy_from_slice(&len.to_le_bytes());
    b
}
