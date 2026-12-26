//! The parts of the UEFI interface this program calls, in the specification's order.

use core::ffi::c_void;

pub type Handle = *mut c_void;
pub type Status = usize;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Guid(pub u32, u16, u16, [u8; 8]);

pub const PCI_IO: Guid = Guid(0x4cf5_b200, 0x68b8, 0x4ca5, [0x9e, 0xec, 0xb2, 0x3e, 0x3f, 0x50, 0x02, 0x9a]);
pub const ROOT_BRIDGE_IO: Guid = Guid(0x2f70_7ebb, 0x4a1a, 0x11d4, [0x9a, 0x38, 0x00, 0x90, 0x27, 0x3f, 0xc1, 0x4d]);
pub const LOADED_IMAGE: Guid = Guid(0x5b1b_31a1, 0x9562, 0x11d2, [0x8e, 0x3f, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b]);
/// What a file system says of itself (EFI_FILE_SYSTEM_INFO).
pub const FS_INFO: Guid = Guid(0x0957_6e93, 0x6d3f, 0x11d2, [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b]);
pub const SIMPLE_FS: Guid = Guid(0x964e_5b22, 0x6459, 0x11d2, [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b]);
pub const DEVICE_PATH: Guid = Guid(0x0957_6e91, 0x6d3f, 0x11d2, [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b]);
pub const GRAPHICS_OUTPUT: Guid = Guid(0x9042_a9de, 0x23dc, 0x4a38, [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a]);
/// Where ACPI's tables are (from ACPI 2.0 on), in the firmware's list of tables.
pub const ACPI: Guid = Guid(0x8868_e871, 0xe4f1, 0x11d3, [0xbc, 0x22, 0x00, 0x80, 0xc7, 0x3c, 0x88, 0x81]);
/// The firmware's own variables, `BootOrder` and `Boot####` among them. Only read.
pub const GLOBAL_VARIABLE: Guid = Guid(0x8be4_df61, 0x93ca, 0x11d2, [0xaa, 0x0d, 0x00, 0xe0, 0x98, 0x03, 0x2b, 0x8c]);

#[repr(C)]
pub struct TableHeader {
    pub signature: u64,
    pub revision: u32,
    pub header_size: u32,
    pub crc32: u32,
    pub reserved: u32,
}

#[repr(C)]
pub struct SystemTable {
    pub hdr: TableHeader,
    pub firmware_vendor: *const u16,
    pub firmware_revision: u32,
    pub console_in_handle: Handle,
    pub con_in: *mut TextInput,
    pub console_out_handle: Handle,
    pub con_out: *mut TextOutput,
    pub std_err_handle: Handle,
    pub std_err: *mut TextOutput,
    pub runtime: *mut RuntimeServices,
    pub boot: *mut BootServices,
    pub tables: usize,
    pub table: *const ConfigurationTable,
}

/// One table in the firmware's list.
#[repr(C)]
pub struct ConfigurationTable {
    pub guid: Guid,
    pub at: *const c_void,
}

#[repr(C)]
pub struct InputKey {
    pub scan_code: u16,
    pub unicode_char: u16,
}

#[repr(C)]
pub struct TextInput {
    pub reset: unsafe extern "efiapi" fn(*mut TextInput, u8) -> Status,
    pub read_key_stroke: unsafe extern "efiapi" fn(*mut TextInput, *mut InputKey) -> Status,
    pub wait_for_key: *mut c_void,
}

#[repr(C)]
pub struct TextOutput {
    pub reset: unsafe extern "efiapi" fn(*mut TextOutput, u8) -> Status,
    pub output_string: unsafe extern "efiapi" fn(*mut TextOutput, *const u16) -> Status,
    /// 0 when the console can show every character of the string.
    pub test_string: unsafe extern "efiapi" fn(*mut TextOutput, *const u16) -> Status,
    /// The columns and rows of a text mode.
    pub query_mode: unsafe extern "efiapi" fn(*mut TextOutput, usize, *mut usize, *mut usize) -> Status,
    pub set_mode: usize,
    /// The colours of what is written next: the text's in bits 3:0, the background's in 6:4.
    pub set_attribute: unsafe extern "efiapi" fn(*mut TextOutput, usize) -> Status,
    pub clear_screen: unsafe extern "efiapi" fn(*mut TextOutput) -> Status,
    /// To a column and a row.
    pub set_cursor_position: unsafe extern "efiapi" fn(*mut TextOutput, usize, usize) -> Status,
    pub enable_cursor: unsafe extern "efiapi" fn(*mut TextOutput, u8) -> Status,
    pub mode: *mut TextMode,
}

#[repr(C)]
pub struct TextMode {
    pub max_mode: i32,
    pub mode: i32,
    pub attribute: i32,
    pub cursor_column: i32,
    pub cursor_row: i32,
    pub cursor_visible: u8,
}

/// Boot services in the specification's order; the ones not called are placeholders.
#[repr(C)]
pub struct BootServices {
    pub hdr: TableHeader,
    pub raise_tpl: unsafe extern "efiapi" fn(usize) -> usize,
    pub restore_tpl: unsafe extern "efiapi" fn(usize),
    pub allocate_pages: usize,
    pub free_pages: usize,
    pub get_memory_map: unsafe extern "efiapi" fn(*mut usize, *mut c_void, *mut usize, *mut usize, *mut u32) -> Status,
    pub allocate_pool: unsafe extern "efiapi" fn(u32, usize, *mut *mut c_void) -> Status,
    pub free_pool: unsafe extern "efiapi" fn(*mut c_void) -> Status,
    pub create_event: usize,
    pub set_timer: usize,
    pub wait_for_event: unsafe extern "efiapi" fn(usize, *const *mut c_void, *mut usize) -> Status,
    pub signal_event: usize,
    pub close_event: usize,
    pub check_event: usize,
    pub install_protocol_interface: usize,
    pub reinstall_protocol_interface: usize,
    pub uninstall_protocol_interface: usize,
    pub handle_protocol: unsafe extern "efiapi" fn(Handle, *const Guid, *mut *mut c_void) -> Status,
    pub reserved: usize,
    pub register_protocol_notify: usize,
    pub locate_handle: usize,
    pub locate_device_path: usize,
    pub install_configuration_table: usize,
    pub load_image: unsafe extern "efiapi" fn(u8, Handle, *const c_void, *const c_void, usize, *mut Handle) -> Status,
    pub start_image: unsafe extern "efiapi" fn(Handle, *mut usize, *mut *mut u16) -> Status,
    pub exit: usize,
    pub unload_image: unsafe extern "efiapi" fn(Handle) -> Status,
    pub exit_boot_services: usize,
    pub get_next_monotonic_count: usize,
    pub stall: unsafe extern "efiapi" fn(usize) -> Status,
    pub set_watchdog_timer: unsafe extern "efiapi" fn(usize, u64, usize, *const u16) -> Status,
    pub connect_controller: usize,
    pub disconnect_controller: unsafe extern "efiapi" fn(Handle, Handle, Handle) -> Status,
    pub open_protocol: usize,
    pub close_protocol: usize,
    pub open_protocol_information: usize,
    pub protocols_per_handle: usize,
    pub locate_handle_buffer: unsafe extern "efiapi" fn(u32, *const Guid, *mut c_void, *mut usize, *mut *mut Handle) -> Status,
}

#[repr(C)]
pub struct RuntimeServices {
    pub hdr: TableHeader,
    pub get_time: usize,
    pub set_time: usize,
    pub get_wakeup_time: usize,
    pub set_wakeup_time: usize,
    pub set_virtual_address_map: usize,
    pub convert_pointer: usize,
    pub get_variable: unsafe extern "efiapi" fn(*const u16, *const Guid, *mut u32, *mut usize, *mut c_void) -> Status,
    pub get_next_variable_name: usize,
    pub set_variable: unsafe extern "efiapi" fn(*const u16, *const Guid, u32, usize, *const c_void) -> Status,
    pub get_next_high_monotonic_count: usize,
    pub reset_system: unsafe extern "efiapi" fn(u32, Status, usize, *const c_void) -> !,
}

/// EFI_PCI_IO_PROTOCOL. The writes are called by the tests alone.
#[repr(C)]
pub struct PciIo {
    pub poll_mem: usize,
    pub poll_io: usize,
    pub mem_read: unsafe extern "efiapi" fn(*mut PciIo, u32, u8, u64, usize, *mut c_void) -> Status,
    pub mem_write: unsafe extern "efiapi" fn(*mut PciIo, u32, u8, u64, usize, *mut c_void) -> Status,
    pub io_read: usize,
    pub io_write: usize,
    pub pci_read: unsafe extern "efiapi" fn(*mut PciIo, u32, u32, usize, *mut c_void) -> Status,
    pub pci_write: unsafe extern "efiapi" fn(*mut PciIo, u32, u32, usize, *mut c_void) -> Status,
    pub copy_mem: usize,
    pub map: usize,
    pub unmap: usize,
    pub allocate_buffer: usize,
    pub free_buffer: usize,
    pub flush: usize,
    pub get_location: unsafe extern "efiapi" fn(*mut PciIo, *mut usize, *mut usize, *mut usize, *mut usize) -> Status,
    pub attributes: usize,
    pub get_bar_attributes: unsafe extern "efiapi" fn(*mut PciIo, u8, *mut u64, *mut *mut c_void) -> Status,
    pub set_bar_attributes: usize,
    pub rom_size: u64,
    pub rom_image: *mut c_void,
}

/// EFI_PCI_ROOT_BRIDGE_IO_PROTOCOL, for its address windows only.
#[repr(C)]
pub struct RootBridgeIo {
    pub parent_handle: Handle,
    pub poll_mem: usize,
    pub poll_io: usize,
    pub mem_read: usize,
    pub mem_write: usize,
    pub io_read: usize,
    pub io_write: usize,
    pub pci_read: usize,
    pub pci_write: usize,
    pub copy_mem: usize,
    pub map: usize,
    pub unmap: usize,
    pub allocate_buffer: usize,
    pub free_buffer: usize,
    pub flush: usize,
    pub get_attributes: usize,
    pub set_attributes: usize,
    pub configuration: unsafe extern "efiapi" fn(*mut RootBridgeIo, *mut *mut c_void) -> Status,
    pub segment_number: u32,
}

#[repr(C)]
pub struct LoadedImage {
    pub revision: u32,
    pub parent_handle: Handle,
    pub system_table: *mut SystemTable,
    pub device_handle: Handle,
    /// The program's file on that device, as a device path.
    pub file_path: *const u8,
    pub reserved: *mut c_void,
    /// What the firmware hands the program when it starts it: a boot entry's optional data.
    pub load_options_size: u32,
    pub load_options: *const c_void,
}

#[repr(C)]
pub struct SimpleFs {
    pub revision: u64,
    pub open_volume: unsafe extern "efiapi" fn(*mut SimpleFs, *mut *mut File) -> Status,
}

#[repr(C)]
pub struct File {
    pub revision: u64,
    pub open: unsafe extern "efiapi" fn(*mut File, *mut *mut File, *const u16, u64, u64) -> Status,
    pub close: unsafe extern "efiapi" fn(*mut File) -> Status,
    pub delete: unsafe extern "efiapi" fn(*mut File) -> Status,
    /// On a folder: its next entry, as EFI_FILE_INFO.
    pub read: unsafe extern "efiapi" fn(*mut File, *mut usize, *mut c_void) -> Status,
    pub write: unsafe extern "efiapi" fn(*mut File, *mut usize, *const c_void) -> Status,
    pub get_position: usize,
    pub set_position: usize,
    pub get_info: unsafe extern "efiapi" fn(*mut File, *const Guid, *mut usize, *mut c_void) -> Status,
    pub set_info: usize,
    pub flush: unsafe extern "efiapi" fn(*mut File) -> Status,
}

pub const BY_PROTOCOL: u32 = 2;
pub const LOADER_DATA: u32 = 2;
pub const WIDTH_U32: u32 = 2;
pub const RESET_COLD: u32 = 0;


/// EFI_GRAPHICS_OUTPUT_PROTOCOL, for its mode, its mode change, and drawing.
#[repr(C)]
pub struct Gop {
    pub query_mode: usize,
    pub set_mode: Option<SetMode>,
    pub blt: Option<Blt>,
    pub mode: *mut GopMode,
}

pub type SetMode = unsafe extern "efiapi" fn(*mut Gop, u32) -> Status;
/// Pixels (blue, green, red, unused: one `u32` each), what to do with them, from where in them,
/// to where on the screen, width, height, and the bytes of a line of them.
pub type Blt = unsafe extern "efiapi" fn(*mut Gop, *mut u32, u32, usize, usize, usize, usize, usize, usize, usize) -> Status;
/// [`Blt`]: from the pixels to the screen.
pub const BUFFER_TO_VIDEO: u32 = 2;

#[repr(C)]
pub struct GopMode {
    pub max_mode: u32,
    pub mode: u32,
    pub info: *const GopInfo,
    pub size_of_info: usize,
    pub frame_buffer_base: u64,
    pub frame_buffer_size: usize,
}

#[repr(C)]
pub struct GopInfo {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    /// 0 and 1: 32 bits a pixel, green in bits 15:8; 3: no frame buffer.
    pub format: u32,
    pub masks: [u32; 4],
    pub per_line: u32,
}

pub const WIDTH_U16: u32 = 1;
pub const NOT_FOUND: Status = (1 << 63) | 14;
pub const UNSUPPORTED: Status = (1 << 63) | 3;
pub const DEVICE_ERROR: Status = (1 << 63) | 7;
pub const WRITE_PROTECTED: Status = (1 << 63) | 8;
pub const VOLUME_CORRUPTED: Status = (1 << 63) | 10;
pub const VOLUME_FULL: Status = (1 << 63) | 11;
pub const ACCESS_DENIED: Status = (1 << 63) | 15;
