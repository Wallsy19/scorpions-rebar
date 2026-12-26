//! The processor: its registers, its page tables, and plain reads and writes of device memory.
//! Under `cargo test` all of it is the simulated PC's (tests.rs).

#[cfg(not(test))]
pub use real::*;
#[cfg(test)]
pub use crate::tests::model::{amd_config, amd_processor, config_peek, config_poke, intel_processor, msr, page_entry_maps as mapped, peek, physical_bits, poke};

#[cfg(not(test))]
mod real {
    use core::arch::asm;

    /// The first letters of the processor's maker.
    fn maker() -> u32 {
        let b: u32;
        // SAFETY: every x86-64 processor has leaf 0; rbx is LLVM's own and is put back.
        unsafe { asm!("push rbx", "cpuid", "mov {0:e}, ebx", "pop rbx", out(reg) b, inout("eax") 0u32 => _, out("ecx") _, out("edx") _) };
        b
    }

    pub fn amd_processor() -> bool {
        maker() == u32::from_le_bytes(*b"Auth")
    }

    pub fn intel_processor() -> bool {
        maker() == u32::from_le_bytes(*b"Genu")
    }

    /// How many address bits the processor has.
    pub fn physical_bits() -> u32 {
        let (most, a): (u32, u32);
        // SAFETY: as in `maker`; leaf 0x80000008 is asked for only if there is one.
        unsafe {
            asm!("push rbx", "cpuid", "pop rbx", inout("eax") 0x8000_0000u32 => most, out("ecx") _, out("edx") _);
            if most < 0x8000_0008 {
                return 36;
            }
            asm!("push rbx", "cpuid", "pop rbx", inout("eax") 0x8000_0008u32 => a, out("ecx") _, out("edx") _);
        }
        a & 0xff
    }

    /// A model-specific register.
    ///
    /// # Safety
    /// The processor has the register.
    pub unsafe fn msr(n: u32) -> u64 {
        let (lo, hi): (u32, u32);
        // SAFETY: as the caller says; boot services run in ring 0.
        unsafe { asm!("rdmsr", in("ecx") n, out("eax") lo, out("edx") hi, options(nomem, nostack, preserves_flags)) };
        (u64::from(hi) << 32) | u64::from(lo)
    }

    const FRAME: u64 = 0x000f_ffff_ffff_f000;

    /// Whether the processor's page tables map `at` to itself, writable. Read only; four levels
    /// alone (five: no).
    pub fn mapped(at: u64) -> bool {
        let (cr3, cr4): (u64, u64);
        // SAFETY: reads of the control registers, in ring 0.
        unsafe {
            asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
            asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
        }
        if cr4 >> 12 & 1 == 1 || at >> 48 != 0 {
            return false;
        }
        let mut table = cr3 & FRAME;
        for shift in [39u32, 30, 21, 12] {
            // SAFETY: the firmware maps memory, its page tables included, to itself.
            let entry = unsafe { core::ptr::read_volatile((table + (at >> shift & 0x1ff) * 8) as *const u64) };
            if entry & 3 != 3 {
                return false;
            }
            if shift == 12 || (shift < 39 && entry >> 7 & 1 == 1) {
                let offset = (1u64 << shift) - 1;
                return entry & FRAME & !offset == at & !offset;
            }
            table = entry & FRAME;
        }
        false
    }

    /// A dword of the configuration space of a function on bus 0, read where an AMD processor maps
    /// it in memory (MSR 0xc0010058: bit 0 on, bits 47:20 the base). The firmware's PCI I/O refuses
    /// offsets from 0x100 on for a function that is not PCI Express, as 00:18.0 is not.
    ///
    /// # Safety
    /// An AMD processor.
    pub unsafe fn amd_config(dev: u32, func: u32, offset: u32) -> Option<u32> {
        // SAFETY: as the caller says.
        let base = unsafe { msr(0xc001_0058) };
        let at = (base & 0x0000_ffff_fff0_0000) + u64::from(dev << 15 | func << 12 | offset);
        if base & 1 == 0 || !mapped(at) {
            return None;
        }
        // SAFETY: mapped, and reads of configuration space change nothing here.
        Some(unsafe { config_peek(at) })
    }

    /// A dword of configuration space where the processor has it in memory. AMD asks for a plain
    /// move through eax.
    ///
    /// # Safety
    /// `at` is mapped, and configuration space.
    pub unsafe fn config_peek(at: u64) -> u32 {
        let v: u32;
        // SAFETY: as the caller says.
        unsafe { asm!("mov eax, dword ptr [{}]", in(reg) at, out("eax") v, options(nostack, readonly, preserves_flags)) };
        v
    }

    /// Writes a dword of configuration space there.
    ///
    /// # Safety
    /// As for [`config_peek`], and the register may be written.
    pub unsafe fn config_poke(at: u64, v: u32) {
        // SAFETY: as the caller says.
        unsafe { asm!("mov dword ptr [{}], eax", "mfence", in(reg) at, in("eax") v, options(nostack, preserves_flags)) };
    }

    /// Reads a dword after every write before it has gone out.
    ///
    /// # Safety
    /// `at` is mapped and answers reads.
    pub unsafe fn peek(at: u64) -> u32 {
        // SAFETY: as the caller says.
        unsafe {
            asm!("mfence", options(nostack, preserves_flags));
            core::ptr::read_volatile(at as *const u32)
        }
    }

    /// Writes a dword and waits for it to go out.
    ///
    /// # Safety
    /// `at` is mapped, and nothing else uses it.
    pub unsafe fn poke(at: u64, v: u32) {
        // SAFETY: as the caller says.
        unsafe {
            core::ptr::write_volatile(at as *mut u32, v);
            asm!("mfence", options(nostack, preserves_flags));
        }
    }
}

/// The memory type the processor's MTRRs give `at` (0 uncached, 1 write-combined, 6 write-back).
/// Read only.
pub fn memory_type(at: u64) -> u8 {
    const FRAME: u64 = 0x000f_ffff_ffff_f000;
    // SAFETY: every x86-64 processor has the MTRR registers.
    unsafe {
        let default = msr(0x2ff);
        if default >> 11 & 1 == 0 {
            return 0;
        }
        let mut kind = None;
        for i in 0..(msr(0xfe) & 0xff) as u32 {
            let (base, mask) = (msr(0x200 + 2 * i), msr(0x201 + 2 * i));
            if mask >> 11 & 1 == 1 && at & mask & FRAME == base & mask & FRAME {
                let t = base as u8;
                // Uncached wins where ranges overlap.
                kind = Some(if kind == Some(0) { 0 } else { t });
            }
        }
        kind.unwrap_or(default as u8)
    }
}
