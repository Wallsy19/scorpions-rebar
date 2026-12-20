//! The card and its window, as Windows has set them up. The size is the one Windows gave the card's
//! memory window, not the one `nvidia-smi` shows: that can be the size the card merely offers.

use crate::win::{narrow, registry_text, wide};
use std::ffi::c_void;
use std::ptr::null_mut;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub name: String,
    /// `10de:1e89`
    pub id: String,
    /// MB of memory on the card.
    pub memory: u64,
    /// MB of it the processor reaches at once: BAR1.
    pub window: u64,
    /// 61047 for 610.47.
    pub driver: u32,
}

impl Card {
    /// All of the window, in bytes; while it is not open, the one the card will get.
    pub fn all(&self) -> u64 {
        (if self.window > crate::report::SMALL { self.window } else { self.memory.next_power_of_two() }) << 20
    }
}

#[link(name = "cfgmgr32")]
unsafe extern "system" {
    fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, list: *mut u16, len: u32, flags: u32) -> u32;
    fn CM_Locate_DevNodeW(dev: *mut u32, id: *const u16, flags: u32) -> u32;
    fn CM_Get_DevNode_Registry_PropertyW(dev: u32, what: u32, kind: *mut u32, data: *mut c_void, len: *mut u32, flags: u32) -> u32;
    fn CM_Get_First_Log_Conf(conf: *mut usize, dev: u32, flags: u32) -> u32;
    fn CM_Get_Next_Res_Des(next: *mut usize, at: usize, kind: u32, found: *mut u32, flags: u32) -> u32;
    fn CM_Get_Res_Des_Data_Size(len: *mut u32, at: usize, flags: u32) -> u32;
    fn CM_Get_Res_Des_Data(at: usize, data: *mut c_void, len: u32, flags: u32) -> u32;
    fn CM_Free_Res_Des_Handle(at: usize) -> u32;
    fn CM_Free_Log_Conf_Handle(conf: usize) -> u32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(key: isize, sub: *const u16, value: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, len: *mut u32) -> i32;
}

/// The NVIDIA card with the most memory. `driver`: what NVIDIA's interface calls its version.
pub fn read(driver: u32) -> Option<Card> {
    let filter = wide("{4d36e968-e325-11ce-bfc1-08002be10318}");
    let mut list;
    unsafe {
        // The display cards that are there now.
        let mut len = 0;
        if CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), 0x300) != 0 {
            return None;
        }
        list = vec![0u16; len as usize];
        if CM_Get_Device_ID_ListW(filter.as_ptr(), list.as_mut_ptr(), len, 0x300) != 0 {
            return None;
        }
    }
    list.split(|&c| c == 0)
        .map(String::from_utf16_lossy)
        .filter(|id| id.to_uppercase().starts_with("PCI\\VEN_10DE&DEV_"))
        .filter_map(|id| {
            let mut dev = 0;
            if unsafe { CM_Locate_DevNodeW(&mut dev, wide(&id).as_ptr(), 0) } != 0 {
                return None;
            }
            let key = format!(r"SYSTEM\CurrentControlSet\Control\Class\{}", property(dev, 0xa));
            Some(Card {
                name: property(dev, 1),
                id: format!("10de:{}", id.get(17..21)?.to_lowercase()),
                memory: number(&key, "HardwareInformation.qwMemorySize") >> 20,
                window: windows(dev).into_iter().max().unwrap_or(0) >> 20,
                driver,
            })
        })
        .max_by_key(|c| c.memory)
}

fn property(dev: u32, what: u32) -> String {
    let mut b = [0u16; 300];
    let mut len = 600;
    unsafe { CM_Get_DevNode_Registry_PropertyW(dev, what, null_mut(), b.as_mut_ptr().cast(), &mut len, 0) };
    narrow(&b)
}

fn number(key: &str, value: &str) -> u64 {
    let (mut data, mut len) = (0u64, 8u32);
    let local_machine = 0x8000_0002u32 as i32 as isize;
    unsafe { RegGetValueW(local_machine, wide(key).as_ptr(), wide(value).as_ptr(), 0x48, null_mut(), (&raw mut data).cast(), &mut len) };
    data
}

/// The sizes of the card's memory windows in bytes: the ordinary ones and the large ones.
fn windows(dev: u32) -> Vec<u64> {
    let mut sizes = Vec::new();
    unsafe {
        let mut conf = 0;
        if CM_Get_First_Log_Conf(&mut conf, dev, 2) != 0 {
            return sizes;
        }
        for kind in [1, 7] {
            let mut at = conf;
            loop {
                let mut next = 0;
                let r = CM_Get_Next_Res_Des(&mut next, at, kind, null_mut(), 0);
                if at != conf {
                    CM_Free_Res_Des_Handle(at);
                }
                if r != 0 {
                    break;
                }
                let mut len = 0;
                CM_Get_Res_Des_Data_Size(&mut len, next, 0);
                let mut b = vec![0u8; len as usize];
                if CM_Get_Res_Des_Data(next, b.as_mut_ptr().cast(), len, 0) == 0 && b.len() >= 24 {
                    let n = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
                    sizes.push(n(16).saturating_sub(n(8)).saturating_add(1));
                }
                at = next;
            }
        }
        CM_Free_Log_Conf_Handle(conf);
    }
    sizes
}

/// The rest of the PC, for the results: what decides how much a game can gain.
pub fn pc() -> Vec<(&'static str, String)> {
    let text = |key: &str, value: &str| registry_text(key, value).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = text(nt, "CurrentBuildNumber").unwrap_or_default();
    let windows = if build.parse::<u32>().unwrap_or(0) >= 22000 { "11" } else { "10" };
    let board = [text(bios, "BaseBoardManufacturer"), text(bios, "BaseBoardProduct")].into_iter().flatten().collect::<Vec<_>>();
    vec![
        ("CPU", text(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").unwrap_or_default()),
        ("Board", board.join(" ")),
        ("Windows", format!("{windows} (build {build})")),
    ]
}

