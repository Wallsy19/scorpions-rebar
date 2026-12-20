//! What the setup has to know about the PC. It only reads.

use crate::targets::{Disk, Style};
use crate::win::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pc {
    /// Windows was started the new way, through UEFI. `None`: Windows did not say.
    pub uefi: Option<bool>,
    pub secure_boot: bool,
    /// Windows lies on an old-way (MBR) disk, so the PC has no new-way start files of its own.
    pub old_disk: bool,
    /// BitLocker or device encryption on Windows' drive.
    pub encrypted: bool,
    /// The board's maker, for its boot menu key.
    pub maker: String,
}

impl Pc {
    pub fn read(disks: &[Disk]) -> Pc {
        let mut kind = 0;
        let known = unsafe { GetFirmwareType(&mut kind) } != 0;
        let letter = windows_folder().chars().next().unwrap_or('C');
        let home = disks.iter().find_map(|d| {
            let part = d.parts.iter().find(|p| p.volume.as_ref().is_some_and(|v| v.letter == letter))?;
            Some((d, part.volume.as_ref()?))
        });
        Pc {
            uefi: match kind {
                1 if known => Some(false),
                2 if known => Some(true),
                _ => None,
            },
            secure_boot: registry_number(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State", "UEFISecureBootEnabled") == Some(1),
            old_disk: home.is_some_and(|(d, _)| matches!(d.style, Style::Mbr(_))),
            encrypted: home.is_some_and(|(_, v)| v.encrypted == Some(true)),
            maker: registry_text(r"HARDWARE\DESCRIPTION\System\BIOS", "BaseBoardManufacturer").unwrap_or_default(),
        }
    }

    /// Windows was installed the old way: the stick gets its new-way start files as well. A PC that
    /// starts the new way from an MBR disk does so from such a stick already.
    pub fn old_way(&self) -> bool {
        self.uefi == Some(false) || self.old_disk
    }

    /// The key for the one-time boot menu, where the maker is one whose key is known.
    pub fn menu_key(&self) -> Option<&'static str> {
        let m = self.maker.to_lowercase();
        [
            ("gigabyte", "F12"),
            ("asustek", "F8"),
            ("micro-star", "F11"),
            ("asrock", "F11"),
            ("dell", "F12"),
            ("lenovo", "F12"),
            ("hewlett", "F9"),
            ("hp", "F9"),
            ("acer", "F12"),
            ("biostar", "F9"),
        ]
        .iter()
        .find(|(name, _)| if *name == "hp" { m == "hp" } else { m.contains(name) })
        .map(|(_, key)| *key)
    }
}
