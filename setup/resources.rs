//! The icon, the version and the manifest of a Windows program, without `rc.exe`. Used by the build
//! scripts of the setup and of the games window.

use std::fs;
use std::path::Path;

/// A compiled resource file (.res), as `rc.exe` would make it.
/// `here` holds `app.manifest`.
pub fn make(here: &Path, icon: &Path, version: &str, title: &str, name: &str) -> Vec<u8> {
    let mut res = Vec::new();
    entry(&mut res, 0, 0, 0, &[]);

    // The icon: its pictures one by one, then the list of them.
    let ico = fs::read(icon).unwrap();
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
    entry(&mut res, 16, 1, 0x409, &version_info(version, title, name));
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
fn version_info(version: &str, title: &str, name: &str) -> Vec<u8> {
    // Windows knows numbers only: 1.5.0-test.1 is 1.5.0 there, and the texts below say the rest.
    let n: Vec<u32> = version.split('-').next().unwrap().split('.').map(|p| p.parse().unwrap()).collect();
    let (high, low) = (n[0] << 16 | n[1], n[2] << 16);
    let mut fixed = Vec::new();
    for v in [0xfeef04bd, 0x10000, high, low, high, low, 0x3f, 0, 0x40004, 1, 0, 0, 0u32] {
        fixed.extend(v.to_le_bytes());
    }
    let strings: Vec<u8> = [
        ("CompanyName", "Wallsy"),
        ("FileDescription", title),
        ("FileVersion", version),
        ("InternalName", name),
        ("LegalCopyright", "Copyright (C) 2026 Wallsy"),
        ("OriginalFilename", &format!("{name}.exe")),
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
