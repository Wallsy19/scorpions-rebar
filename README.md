# Scorpion's Rebar

Resizable BAR for NVIDIA **RTX 20** and **GTX 16** cards, **with nothing flashed**: no modified
BIOS, no change to the card. A small program on a USB stick opens the window, then starts Windows.

- **For every game and program.** The window is opened on the card itself before Windows starts. It
  stays open for everything until you restart.
- **Nothing to undo.** Restart without the stick and the PC is exactly as before.
- **Careful.** It only touches a card whose registers it knows, checks that the card really answers
  before it starts Windows, and puts everything back if anything is off.

> [!WARNING]
> This is new. It changes how the graphics card is set up while the PC starts. Use it at your own
> risk, and have your work saved. Please read [Before you start](#before-you-start).

## Does it work on my card?

| Card | Window | Status |
|---|---|---|
| RTX 2060 6 GB (TU104, `10de:1e89`) | 8 GB | ✅ Works in Windows 10 and Windows 11, tested by us |
| GTX 1650 (TU106, `10de:1f0a`), Quadro RTX 4000 (TU104) | 4 GB, 8 GB | 🟡 The same register works on Linux, [reported to geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize/issues); not tried with this program |
| RTX 2060, 2060 Super, 2070 (TU106) and RTX 2070 Super, 2080, 2080 Super (TU104) | 8 GB (12 GB card: 16 GB) | 🟡 Same chips as above, not tried yet |
| RTX 2080 Ti (TU102), Titan RTX | 16 GB, 32 GB | 🟡 Same family, not tried yet |
| GTX 1650 Super (TU116) | 4 GB | 🟡 The same register works on Linux, [reported in NvStrapsReBar #34](https://github.com/terminatorul/NvStrapsReBar/issues/34#issuecomment-7652711760); not tried with this program |
| GTX 1660, 1660 Super, 1660 Ti (TU116) | 8 GB | 🟡 Same chip as the 1650 Super, not tried yet |
| GTX 1650, 1630 (TU117) | 4 GB | 🟡 Same family, not tried yet |
| GTX 10 and older | | ❌ Not possible: NVIDIA's Windows driver does not take it |
| RTX 30 and newer | | ❌ Not for these: use your BIOS's own Resizable BAR setting |

All of these cards have been given a big window before by *flashing* a modified BIOS
([list](https://github.com/terminatorul/NvStrapsReBar/issues/1)), so the chips can do it. Whether
each of them takes it *this* way is what we want to find out: press **R** for a report that changes
nothing, and [tell us how it went](../../issues/new/choose).

| Windows | Status |
|---|---|
| Windows 11 | ✅ Works: the window is 8192 MB (256 without it), 8160 MB of it open to programs |
| Windows 10 | ✅ Works, with the same numbers |
| A Windows that starts the old way (MBR disk, "Legacy") | ❌ Not as it is: it has to start through UEFI first |

Our test PC: Ryzen 5 5600X, Gigabyte B450M DS3H, NVIDIA driver 610.47, with CSM on in the BIOS setup.
Intel boards, other AMD boards and CSM off have only been tried in simulation, so a report from
such a PC helps the most.

## Before you start

You need:

- an RTX 20 or GTX 16 card in the slot that is wired to the processor (the top one);
- a Windows that starts through UEFI (`msinfo32` says *BIOS Mode: UEFI*);
- in the BIOS setup: **Above 4G Decoding on** and **Secure Boot off** (this program is not signed);
- a USB stick formatted as FAT32.

Know this first:

- **BitLocker or device encryption:** Windows may ask for your **recovery key** when Secure Boot is
  turned off or the PC starts another way. Have the key, or suspend BitLocker first.
- **Online games:** some anti-cheat programs want Secure Boot on, and none has been tried with
  this. Do not use it for them if you are not sure.
- **Not tried yet:** sleep and hibernation with the window open. Shut down or restart instead.

## Use it

1. Download the zip from [Releases](../../releases) and unpack it onto the empty USB stick, so that
   the stick holds `EFI\BOOT\BOOTX64.EFI`.
2. Restart, and open the one-time boot menu (F12 on Gigabyte, F8 on ASUS, F11 on MSI and ASRock;
   laptops differ). Pick the stick's `UEFI:` entry.
3. Press a key:

   | Key | What it does |
   |---|---|
   | **Enter** (or wait 10 seconds) | Windows with the big window |
   | **N** | Windows as always |
   | **R** | Only a report about your PC; changes nothing |

4. The screen can stay dark for a minute or two. If nothing comes after 5 minutes, hold the power
   button, take the stick out and start the PC as always.

Is it on? In a command window, `nvidia-smi -q -d MEMORY` shows under *BAR1 Memory Usage* a *Total*
as big as the card's memory or bigger (256 MiB without it).

## Which games use it

The window is there for every program, until you restart. What a game makes of it differs:

- Games that use it themselves can do so at once: through Vulkan, or in Windows 11 through DirectX 12's
  *GPU upload heaps* (Windows 10 does not have those).
- For all other games **NVIDIA's driver decides, game by game**, from a list made by NVIDIA. With
  [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) (only from that
  page: there are fake ones) you can turn it on for any game: the *rBAR* settings of its profile.

Do not expect wonders: some games gain, some do nothing, some lose a little. In our own first test,
with an emulator on an RTX 2060 6 GB, data reached the card faster, but the frame rate did not rise.

## If it does not work

The program says why on the screen and saves a report as `scorpions-rebar.txt` on the stick.

| What you see | What to do |
|---|---|
| *turn on Above 4G Decoding* | Turn it on in the BIOS setup; on some boards CSM has to be off too |
| *No Windows that starts through UEFI* | This Windows starts the old way; it cannot be used here |
| *behind a second bridge* | Put the card in the top slot, without a riser that has a switch |
| *the card does not have the size register* | This card cannot do it this way. Please send the report |
| The card shows *Code 12* or *Code 43* in Device Manager | Restart without the stick, and please send the report |

After a try that ended badly it waits for a key the next time, so a forgotten stick does no harm.

The report holds your PC's device numbers, addresses and BIOS name. No serial numbers, no names, no
files. Nothing is ever sent anywhere.

## What it does

1. Reads the PC's PCI devices, the card's memory size and its registers.
2. Looks for free addresses above 4 GB: on AMD processors from their routing registers, elsewhere
   beside what the firmware uses there already.
3. Sets the size bits in the card's register `0x610`, so that its own Resizable BAR capability
   offers the bigger sizes, and takes the first that holds all of its memory.
4. Moves the card's windows there, puts a mark into the card's memory and reads it back at the new
   address. Only if that is right does it start Windows' own start program.

These are working registers. They forget everything at a restart. No flash chip, no BIOS setting and
no Windows file is written; the only file it writes is its report on the stick.

[`src/tests.rs`](src/tests.rs) runs the whole program on a simulated PC: 26 kinds of card on 6 kinds
of board, and every failure we could think of. That proves its logic, not your hardware.

## Build

```powershell
rustup target add x86_64-unknown-uefi
cargo test --target x86_64-pc-windows-msvc
cargo build --release --target x86_64-unknown-uefi
```

The result is `target\x86_64-unknown-uefi\release\scorpions-rebar.efi`: copy it to the stick as
`EFI\BOOT\BOOTX64.EFI`. No other crates are used.

## Credits

This stands on what others found out. No code of theirs is used.

- [geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize) by noon-at-cgn (MIT)
  found that register `0x610` does this without flashing, and uses it on Linux.
- [NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar) by terminatorul brought Resizable
  BAR to these cards first, with a modified BIOS. It builds on
  [ReBarUEFI](https://github.com/xCuri0/ReBarUEFI) by xCuri0.
- [nouveau](https://nouveau.freedesktop.org/) documents where the card says how much memory it has.

New here, and as far as we know not done before: a loader that does it for **Windows**, before
Windows starts, with nothing flashed.

Made for [Scorpion EMU](https://github.com/Wallsy19/scorpion-emu), but it does not need it.

## Licence

Copyright (C) 2026 Wallsy. **All rights reserved, except what the
[PolyForm Strict License 1.0.0](LICENSE.md) allows.** In short (the licence text counts):

| You may | You may not |
|---|---|
| ✅ use it privately, for free | ❌ share or upload it, changed or unchanged |
| ✅ read the code and learn how it works | ❌ change it, or build something new from its code |
| ✅ build it for yourself | ❌ sell it or use it for anything commercial |
| ✅ link to this page | ❌ put it into another tool, pack, installer or repository |

For anything else, ask first by opening an issue. The name *Scorpion's Rebar* is not part of the
licence: do not use it for anything else. The only official downloads are on this repository's
Releases page.

Not made, supported or approved by NVIDIA. NVIDIA, GeForce, RTX and GTX are trademarks of NVIDIA
Corporation.
