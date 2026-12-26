# Scorpion's Rebar: Resizable BAR for NVIDIA and AMD cards

One USB stick gives **NVIDIA** and **AMD** cards Resizable BAR where the BIOS cannot, **with nothing
flashed**: no modified BIOS, no change to the card. A small program on the stick opens the window,
then starts Windows or Linux.

- **NVIDIA:** RTX 20 and GTX 16 on any board, and RTX 30, 40 and 50 on boards whose BIOS has no
  Resizable BAR setting.
- **AMD:** RX 400 to RX 9000, RX Vega and Radeon VII on boards whose BIOS has no Resizable BAR
  setting. New in 1.5.0 and **not tried on a real card yet**: press **R** first for a report that
  changes nothing, and [send it to us](../../issues/new/choose).

What you get:

- **For every game and program.** The window is opened on the card itself before Windows or Linux
  starts. It stays open for everything until you restart.
- **Easy to use in Windows.** With an NVIDIA card, NVIDIA's driver uses the window for the games on
  its own list. The stick brings [a window for your games](#choose-your-games) that turns it on for
  all of them with one click, and finds the best setting for a game. With an older AMD card, the
  setup turns on [the setting AMD's driver needs](#amd-cards).
- **Little to undo.** Restart without the stick and the PC is as before. Only the settings of the
  graphics driver that you changed stay: NVIDIA's until you click *Undo everything* in that window,
  AMD's until you click *Turn it off* in the setup.
- **Careful.** It only touches a card whose registers it knows, checks that the card really answers
  before it starts Windows or Linux, and puts everything back if anything is off.
- **Secure Boot off or on.** The plain stick needs Secure Boot off; a second stick starts through
  Linux's Microsoft-signed *shim* and keeps it on ([see below](#with-secure-boot-on)): it works on
  our own test PC and on one other.

Download it from [Releases](../../releases).

> [!WARNING]
> This is new. It changes how the graphics card is set up while the PC starts. Use it at your own
> risk, and have your work saved. Please read [Before you start](#before-you-start).

## Does it work on my card?

| Card | Window | Status |
|---|---|---|
| RTX 2060 6 GB (TU104, `10de:1e89`) | 8 GB | ✅ Works in Windows 10 and Windows 11, tested by us |
| GTX 1650 (TU117, `10de:1f82`) | 4 GB | ✅ Works in Windows 11 on an Intel board (ASUS Prime B660, Core i5-12600KF), [reported in issue #1](../../issues/1) |
| RTX 2060 12 GB (TU106, `10de:1f03`) | 16 GB | ✅ Works in Windows 11 on the same Intel board, also with Secure Boot on: 16 GB, seen in HWiNFO64, [reported in issue #1](../../issues/1) |
| RTX 2070 (TU106) | 8 GB | ✅ Works in Windows 11 on an Intel board (ASUS Prime H510M-K R2.0, Core i5-10400F) with the Secure Boot version, from an SSD: 8192 MB, seen in `nvidia-smi` and GPU-Z, [reported in issue #2](../../issues/2) |
| GTX 1650 (TU106, `10de:1f0a`), Quadro RTX 4000 (TU104) | 4 GB, 8 GB | 🟡 The same register works on Linux, reported to geforce-bar1-resize ([GTX 1650](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/5), [Quadro RTX 4000](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/7)); not tried with this program |
| RTX 2060 6 GB, 2060 Super (TU106) and RTX 2070 Super, 2080, 2080 Super (TU104) | 8 GB | 🟡 Same chips as above, not tried yet |
| RTX 2080 Ti (TU102), Titan RTX | 16 GB, 32 GB | 🟡 Same family, not tried yet |
| GTX 1650 Super (TU116) | 4 GB | 🟡 The same register works on Linux, [reported in NvStrapsReBar #34](https://github.com/terminatorul/NvStrapsReBar/issues/34#issuecomment-7652711760); not tried with this program |
| GTX 1660, 1660 Super, 1660 Ti (TU116) | 8 GB | 🟡 Same chip as the 1650 Super, not tried yet |
| GTX 1630, and GTX 1650 in laptops (TU117) | 4 GB | 🟡 Same chip as the GTX 1650 above, not tried yet |
| RTX 30, 40 and 50, on a board **without** a Resizable BAR setting | As big as the card's memory (RTX 3080 10 GB: 16 GB) | 🟡 The card offers these sizes itself; the program asks for them as such a BIOS would. Not tried yet |
| RTX 30, 40 and 50, on a board **with** a Resizable BAR setting | | Use the BIOS setting: it is the board maker's own way, and needs no stick |
| RTX 3060 Ti, 3070, 3080, 3090 whose own firmware has no Resizable BAR (some early ones) | | ❌ The card offers no big window. The program says so and changes nothing |
| GTX 10 and older | | ❌ Not possible: NVIDIA's Windows driver does not take it |
| **AMD** RX 470, 480, 570, 580, 590, 460, 560, 550 | As big as the card's memory; 2 GB on a 4 GB card | 🟡 New, not tried with this program yet. [ReBarLab](https://github.com/eduhd2412/ReBarLab) gave an RX 570 its window from a USB stick in a similar way. Windows needs [a setting](#amd-cards) |
| **AMD** RX Vega 56, 64, Radeon VII | As big as the card's memory | 🟡 New, not tried yet. Windows needs [a setting](#amd-cards) |
| **AMD** RX 5000, 6000, 7000 and 9000, on a board **without** a Resizable BAR setting | As big as the card's memory | 🟡 New, not tried yet |
| **AMD** R9, R7 and older, graphics inside a processor | | ❌ Not known to this program |

All RTX 20 and GTX 16 cards above have been given a big window before by *flashing* a modified BIOS
([list](https://github.com/terminatorul/NvStrapsReBar/issues/1)), so the chips can do it. RTX 30 and
newer have Resizable BAR from NVIDIA; only the BIOS of older boards does not ask for it. AMD's cards
have it from AMD in the same way. Whether each card takes it *this* way is what we want to find out:
press **R** for a report that changes nothing, and [tell us how it went](../../issues/new/choose).

| System | Status |
|---|---|
| Windows 11 | ✅ Works: on our RTX 2060 6 GB the window is 8192 MB (256 without it), 8160 MB of it open to programs |
| Windows 10 | ✅ Works, with the same numbers |
| Linux that starts through UEFI (shim, GRUB or systemd-boot), installed or from a live stick | 🟡 Started the same way, with the window already open; not tried yet. On RTX 20 and GTX 16 cards, the register this program uses works under Linux ([GTX 1650](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/5), [Quadro RTX 4000](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/7)) |
| Windows with Secure Boot on, through the [Secure Boot stick](#with-secure-boot-on) | ✅ Works on our own test PC, and on an Intel PC with an RTX 2070 ([issue #2](../../issues/2)): Secure Boot on, the window 8192 MB |
| Linux with Secure Boot on, through the Secure Boot stick | 🟡 Started the same way; not tried yet |
| Windows installed the old way ("Legacy", MBR disk), on a board that also has UEFI | ✅ Started the new way, after one Windows command, without installing Windows again: see [Windows installed the old way](#windows-installed-the-old-way). Our own test PC starts like this, also with Secure Boot on |
| A board without UEFI (roughly before 2011), or Linux installed the old way | ❌ Not possible: the program needs UEFI, and so does the system it starts |

Our test PC: Ryzen 5 5600X, Gigabyte B450M DS3H, NVIDIA driver 610.47, Windows installed the old
way. It works with CSM on and Secure Boot off (the plain stick), and with CSM off and Secure Boot on
(the Secure Boot stick). Two Intel boards work as well, both with Secure Boot on: one with the Secure
Boot stick ([issue #2](../../issues/2)), the other with a key of its owner's
([issue #1](../../issues/1), [see below](#with-secure-boot-on)). Other Intel and AMD boards, Linux,
RTX 30 or newer cards, every AMD card, and PCs with two or more cards have only been tried in
simulation, so a report from such a PC helps the most.

## Before you start

You need:

- an RTX 20 or GTX 16 card, or an RTX 30, 40 or 50 or an AMD RX 400 to RX 9000 card on a board
  without a Resizable BAR setting, in the slot that is wired to the processor (the top one). With
  two or more such cards, each in a slot of its own that is wired to the processor, every one gets
  its window (up to four); a card that cannot have one is left alone, and the screen says why;
- Windows or Linux that starts through UEFI (Windows: `msinfo32` says *BIOS Mode: UEFI*; Linux: the
  folder `/sys/firmware/efi` exists). *BIOS Mode: Legacy* works too on most boards: see
  [Windows installed the old way](#windows-installed-the-old-way);
- in the BIOS setup: **Above 4G Decoding on**. Secure Boot **off** with the plain stick, or **on**
  with the [Secure Boot stick](#with-secure-boot-on);
- a USB stick. The [setup](#the-easy-way-the-setup) prepares it for you; by hand, format it as FAT32.

Know this first:

- **BitLocker or device encryption:** Windows may ask for your **recovery key** when Secure Boot is
  turned off or the PC starts another way. Have the key, or suspend BitLocker first.
- **Online games and anti-cheat:** the program never touches a game. It reads and writes no game's
  files or memory, installs no driver, and nothing of it is left running once Windows has started:
  anti-cheat sees an ordinary PC with Resizable BAR on, as on a board whose BIOS has the setting.
  [Scorpion's Rebar Games](#choose-your-games) is a separate Windows program that runs only while you
  have it open. It changes NVIDIA's own settings, and does not touch the games either.
  Some anti-cheat programs want Secure Boot on: for those games, use the
  [Secure Boot stick](#with-secure-boot-on). Not every game has been tried yet:
  [tell us](../../issues/new/choose) if one does not start.
- **Linux** starts through its own shim and GRUB, as always. Secure Boot can stay on with the
  [Secure Boot stick](#with-secure-boot-on), for Linux that starts through shim, as most do; with
  the plain stick it has to be off. A Linux live stick works as well: plug it in beside this
  program's stick, and pick Linux from the list. The screen may stay dark until Linux's own graphics
  driver has started.
- **Not tried yet:** sleep and hibernation with the window open. Shut down or restart instead.

## The easy way: the setup

`Scorpions-Rebar-<version>-Setup.exe` from [Releases](../../releases) makes the stick for you, on
Windows 10 and 11. Nothing to format, unpack or type:

1. Plug in a USB stick and start the setup. Windows asks whether it may make changes: it needs that
   to set up a drive. It may first say *Windows protected your PC*, because the setup has no paid
   certificate: *More info*, then *Run anyway*.
2. It looks at your PC and picks the right version: with Secure Boot on, or off. If Windows was
   installed [the old way](#windows-installed-the-old-way), it adds Windows' start files as well.
3. Pick where it should go and press **Make it**. It then says what to do next on your PC.
4. With an RX 400, RX 500, RX Vega or Radeon VII it asks one thing more: whether to turn on
   [the setting AMD's driver needs](#amd-cards). Click **Yes**.

| You can pick | What happens to it |
|---|---|
| A USB stick | **Everything on it is erased.** It shows the stick's name, its size and what is on it, and asks once more |
| A partition that is empty | Used as it is, or formatted as FAT32 first |
| *Make a new partition* | 512 MB from unused space, or from a drive's free space: that drive keeps its files |
| A stick or partition this program is on already | Only the program's files are replaced |

It never offers a partition with files on it, the one Windows runs from, or a USB hard drive. Not
every BIOS can start from a partition, so a stick is the surest way. Before a new partition is made,
have a copy of the files you cannot lose, as before any change to a drive.

> **The setup is new:** it has only been tried on virtual drives so far, not on a real stick yet.
> Please [tell us](../../issues/new/choose) how it went on yours, also if it worked.

Then go on with step 2 of [Use it](#use-it). The window for your games is on the stick as well.

## Use it

1. Made the stick with [the setup](#the-easy-way-the-setup)? Go on with step 2. By hand: download
   `Scorpions-Rebar-<version>.zip` from [Releases](../../releases) and unpack it onto
   an empty USB stick, so that the stick holds `EFI\BOOT\BOOTX64.EFI`. (Secure Boot on? Take the
   `-Secure-Boot` zip instead: see [With Secure Boot on](#with-secure-boot-on).)
2. Restart, and open the one-time boot menu (F12 on Gigabyte, F8 on ASUS, F11 on MSI and ASRock;
   laptops differ). Pick the stick's `UEFI:` entry.
3. Press a key:

   | Key | What it does |
   |---|---|
   | **Enter** (or wait 10 seconds) | Windows or Linux with the big window |
   | **N** | Windows or Linux as always |
   | **R** | Only a report about your PC; changes nothing |

   With more than one system on the PC (Windows and Linux, say), it asks next which one: press its
   number. Without a key, the first after 15 seconds: usually the one your PC starts by itself.
4. The screen can stay dark for a minute or two. If nothing comes after 5 minutes, hold the power
   button, take the stick out and start the PC as always.
5. With an AMD card: see [AMD cards](#amd-cards). With an NVIDIA card, in Windows, open
   `Scorpions-Rebar-Games.exe` on the stick and click **Turn on for all my games**:
   NVIDIA's driver leaves most games out otherwise. See [Choose your games](#choose-your-games).

Is it on? On Windows, `nvidia-smi -q -d MEMORY` in a command window shows under *BAR1 Memory Usage*
a *Total* as big as the card's memory or bigger (256 MiB without it). On Linux, the check that counts
is `lspci -vv -d 10de: | grep "Region 1"` in a terminal: it shows the card's window as *size=4G*,
*size=8G* or more (*size=256M* without it). There, `nvidia-smi` can show the size the card offers
rather than the one it has.

## AMD cards

> **New in 1.5.0, and not tried on a real card yet.** Press **R** first: that report changes nothing. Please
> [send it to us](../../issues/new/choose), and tell us how it went.

- **RX 5000 and newer:** AMD's Windows driver should use the window by itself. *AMD Software* calls it
  *Smart Access Memory*.
- **RX 400, RX 500, RX Vega and Radeon VII:** AMD's Windows driver leaves the window unused on these
  until a setting is changed. From 1.6.0 on, [the setup](#the-easy-way-the-setup) does it for you:
  it asks after **Make it**, and has a button for it beside your card's name. Have AMD's driver
  installed first, and restart afterwards. [What it changes](#amds-setting) is below.
- **4 GB cards of these older series get 2 GB:** with 4, DirectX does not start with AMD's driver. Some
  games can have trouble on them even so: then click *Turn it off*.
- **Some RX 5600 XT** say they take 1 GB at most, though they have 6. They get that 1 GB on purpose:
  with more, Windows does not wake from sleep on them, as
  [ReBarUEFI's users found](https://github.com/xCuri0/ReBarUEFI/wiki/Common-issues-(and-fixes)#rx-5600-xt-doesnt-resume-from-sleep-on-windows).
  Linux's own driver may still give them 8 GB.
- **Linux:** AMD's own driver can open the window by itself on many boards. Look before you use this.
- **Scorpion's Rebar Games** is for NVIDIA cards alone.

Is it on? *GPU-Z* shows the window's size under *Advanced*, *Resizable BAR*. That size is what counts:
on the older cards *GPU-Z* or *AMD Software* may call it off or not supported all the same. On Linux,
`lspci -vv -d 1002: | grep "Region 0"` shows *size=8G* or so (*size=256M* without it). Do not expect
much on the older cards: ReBarLab measured 1.5 to 2.6% on its RX 570, too little to be sure of.

### AMD's setting

The setup sets three values to 1 for your card in Windows' registry, the ones
[ReBarUEFI's users found](https://github.com/xCuri0/ReBarUEFI/wiki/Common-issues-(and-fixes)#how-do-i-enable-resizable-bar-on-unsupported-amd-gpus-):
`KMD_RebarControlMode`, `KMD_RebarControlSupport` and `KMD_EnableReBarForLegacyASIC`. No file is changed,
and nothing in the BIOS or on the card.

- **It finds the right place itself.** Windows has a numbered key for every graphics card, also for one
  that is long gone, so the often copied `0000` can be the wrong one. The setup asks Windows which key is
  your card's, and checks that it is.
- **Off again:** start the setup and click **Turn it off**. It noted what was there before, and puts
  that back.
- **After a new AMD driver,** look in the setup whether it is still on.
- **Trouble in Windows afterwards?** Start without the stick, then click **Turn it off**. If the screen
  stays dark even so, do it in Windows' safe mode.
- AMD does not support this on these cards, and it has not been tried on a real one with this setup yet:
  please [tell us](../../issues/new/choose) how it went.

## Windows installed the old way

If `msinfo32` says *BIOS Mode: Legacy*, Windows was installed the old way (on an MBR disk). Most
boards from about 2012 on can still start it the new way, through UEFI: their BIOS setup has a
*CSM* setting, or a choice of *UEFI and Legacy*. Windows only needs its new-way start files, and
those can go on the stick. Our own test PC starts like this, from a small FAT32 partition on its
drive instead of a stick.

[The setup](#the-easy-way-the-setup) does steps 1 to 3 for you. By hand:

1. Plug in the stick (FAT32) and note its drive letter: `E:` here.
2. Open *Command Prompt* as administrator and type:

   ```
   bcdboot C:\Windows /s E: /f UEFI
   ```

   This is Windows' own tool. It copies Windows' new-way start files onto the stick; the Windows
   drive stays as it is.
3. Then unpack the zip onto the stick, replacing `EFI\BOOT\BOOTX64.EFI` if asked: the command may
   have put a copy of Windows' start program there.
4. Leave CSM as it is, and start from the stick's `UEFI:` entry as in [Use it](#use-it). The
   program finds Windows' start files on the stick and starts Windows the new way.

With BitLocker on, Windows will most likely ask for the recovery key the first time it starts this
way. If you move or resize Windows' partition later, run the command again. Without the stick the
PC starts the old way, as before.

**With Secure Boot on:** the same works with the [Secure Boot stick](#with-secure-boot-on), and
Windows still does not have to be installed again. Run the command, unpack the Secure Boot zip
instead, then in the BIOS setup turn *CSM* off and *Secure Boot* on. If the Secure Boot page then
says *Not Active* or *Setup*, its keys are missing: pick *Restore Factory Keys* (or *Install default
keys*). With CSM off the PC can no longer start Windows the old way, only through the stick: to go
back, turn Secure Boot off and CSM on again. Our own test PC starts like this.

## With Secure Boot on

For PCs that keep **Secure Boot on** there is a second zip,
`Scorpions-Rebar-<version>-Secure-Boot.zip`. It starts through *shim*, the loader Linux uses, which
Microsoft has signed: Fedora's, unchanged. shim starts only programs whose key you have approved, so
the first time you approve this project's key, once.

> **Works on our own test PC** (Gigabyte B450M DS3H, RTX 2060 6 GB, Windows installed the old way):
> with Secure Boot on, the window was 8192 MB in Windows. The same was
> [reported](../../issues/2) from an Intel PC (ASUS Prime H510M-K R2.0, RTX 2070). Linux with Secure
> Boot on has not been tried yet: please tell us how it went in an [issue](../../issues), with
> `scorpions-rebar.txt` from the stick.

1. Unpack the zip onto an empty USB stick (FAT32), so that the stick holds `EFI\BOOT\BOOTX64.EFI`.
   Above 4G Decoding still has to be on. Start from the stick as above.
2. *Verification failed: (0x1A) Security Violation*: press Enter.
3. *Press any key to perform MOK management*: press a key within 10 seconds.
4. Pick **Enroll key from disk**, then the stick, then `scorpions-rebar.cer`.
5. To check the key, pick **View key 0**: under *[Fingerprint]* it must say
   `d6 a7 e5 2c 84 6c a2 80 67 7f` / `ed 4c 03 9e 1a f9 ba b5 de 8d`. If it does not, stop: pick
   **Continue**, then **No**. If it does: press Enter, pick **Continue**, then **Yes**.
6. Pick **Reboot**, and start from the stick again. From now on the program's own screen comes up at
   once, as above, with Secure Boot on.

Know this too:

- **Linux with Secure Boot on** goes the same way: the program starts Linux's own shim, which
  Microsoft signed too, and that starts GRUB and Linux as always. So it works only with Linux that
  starts through shim: Ubuntu, Fedora, Debian, openSUSE, Linux Mint and most others. Not with
  systemd-boot or GRUB alone (Arch, Pop!_OS), unless you signed them with your own key. Not tried
  yet.
- The key stays in shim's own list on that PC (*MokList*). shim starts programs signed with it, and
  on some Linux systems (Ubuntu, for one) the Linux kernel also accepts drivers signed with keys in
  that list. The BIOS's own Secure Boot keys are not touched. To take it out again: in Linux,
  `sudo mokutil --delete scorpions-rebar.cer`, then restart and confirm in the same blue screen.
- **BitLocker or device encryption:** Windows will most likely ask for the recovery key when it
  starts through shim. Have it ready.
- shim, like every current Linux, may update the PC's list of blocked old Linux start programs
  (*SBAT*). Windows is not affected.
- **Another way**, if your BIOS setup lets you add your own Secure Boot keys: sign the program
  (`EFI\BOOT\BOOTX64.EFI` from the plain stick) with a key of your own, and add its certificate to
  the BIOS's own list (*db*). That works with Secure Boot on: [reported in issue #1](../../issues/1).
  It changes the BIOS's keys, so do it only if you know how, have the BitLocker recovery key ready,
  and sign each new version again.

## Which games use it

The window is there for every program, until you restart. What a game makes of it differs:

- Games that use it themselves can do so at once: through Vulkan, or in Windows 11 through
  DirectX 12's *GPU upload heaps* (Windows 10 does not have those).
- For all other games on Windows **NVIDIA's driver decides, game by game**, from a list made by
  NVIDIA: driver 610.47 has it on for 58 games. [Scorpion's Rebar Games](#choose-your-games) turns it
  on for any other.

Do not expect wonders: some games gain, some do nothing, some lose a little. In our own first test,
with an emulator on an RTX 2060 6 GB, data reached the card faster, but the frame rate did not rise.
On an RTX 2060 12 GB, with the same setting made in NVIDIA Profile Inspector, about 8% more frames in
some games were [reported](../../issues/1). On an RTX 2070, the Dead Space remake was
[reported](../../issues/2) at 86 fps with the window alone, and 101 (+17%) once NVIDIA's *rBAR*
settings were changed as well, in one spot of the game: on for every program, *Options* 1 and a size
limit of 1.5 GB. That game is on NVIDIA's list already (in driver 610.47), so the list alone may not be
enough. Resident Evil 4 and 9 showed no higher peak.

## Choose your games

`Scorpions-Rebar-Games.exe` is on the stick; [Releases](../../releases) has it by itself too, as
`Scorpions-Rebar-<version>-Games.exe`. It is a small window for Windows 10 and 11. Nothing to install:
start it, and Windows asks whether it may make changes, because NVIDIA's driver takes a changed setting
only from an administrator.

- **Is the big window open?** It shows the size Windows really gave the card.
- **Turn on for all my games** does it with one click. Games that NVIDIA keeps off on purpose stay off
  (15 in driver 610.47, GTA V and Hogwarts Legacy among them), and so do those you measured to be slower
  with it. It tells you which, and asks before it changes anything.
- **Four choices for each game.** It finds the games from Steam, Epic, GOG, Ubisoft, EA, Rockstar and
  the Xbox app; *Add a game...* takes any other. A change counts from the game's next start.

  | Choice | What NVIDIA's driver does |
  |---|---|
  | **Off** | It does not use the big window for this game |
  | **On** | It uses a part of it, as for the games on NVIDIA's own list: about 1 GB, says NVIDIA Profile Inspector, or what NVIDIA chose for that game |
  | **1.5 GB** | It uses more of it: the settings that made Dead Space 17% faster [on an RTX 2070](../../issues/2), for this one game |
  | **Full** | The same with all of it. What others report differs: some games gain more from that, some get slower |

- **Find the best** measures a game with Off, On, 1.5 GB and Full, one game start each. Then it leaves
  the game at the best one. Pick the game, click the button and do what it says: start the game, stand
  still at a busy spot, press **Ctrl+Alt+B**. It beeps, measures the frame rate for a minute, and beeps
  twice. Then start the game again for the next one, at the same spot. Turn VSync and any frame limit
  off first: they hide the difference. A setting wins if it is at least 3% faster, or as fast and
  clearly smoother: its slowest 1% of frames (the "1% lows") at least 10% higher. Otherwise the game
  goes back to what it had.
- **Undo everything** puts NVIDIA's settings back as they were before the first change. Do that before
  you delete the program, if you want them back.
- **Results to send...** shows what you measured, to copy or save. Please
  [send it to us](../../issues/new/choose): that is how we find out which games gain on which card.
  It holds your card, processor, board, Windows and driver version, and the games you measured: no
  names, no folders, no other games. The program itself never sends anything.

It uses the interface NVIDIA publishes for such settings, and Windows' own frame reports to measure.
It puts nothing into a game and does not read its memory. It keeps its notes, and a copy of all NVIDIA
settings from before the first change, in `C:\ProgramData\Scorpions Rebar`.

> **This window is new.** Switching and undoing were checked on our RTX 2060 6 GB with driver 610.47 in
> Windows 10: afterwards every NVIDIA setting was as before. Its frame rates were the same as PresentMon's.
> Not tried yet: Windows 11, and drivers from 616.56 on, where NVIDIA has a second, newer switch that it
> sets as well. What we measured on that card, a minute at one spot each: Data Center Tycoon 52.9 fps on
> and 51.8 off, too close to call. The Dead Space remake (1440p, High, DLSS Balanced): Off 65 fps, On 67
> to 68, 1.5 GB 69 and Full 71, so Full about 5% faster than On, as smooth, and no crash. A game's first
> starts after installing can stutter while it builds its shader cache: play it a while before you
> measure.

## If it does not work

The program says why on the screen and saves a report as `scorpions-rebar.txt`, in the main folder of
the stick or partition it was started from.

**No report there?** Some BIOSes can read an NTFS drive but not write to it: use a stick or partition
formatted as FAT32. A partition without a drive letter does not show in
Windows' Explorer, and neither does the report on it.

| What you see | What to do |
|---|---|
| *turn on Above 4G Decoding* | Turn it on in the BIOS setup; on some boards CSM has to be off too |
| *No Windows or Linux that starts through UEFI* | Windows installed the old way: see [Windows installed the old way](#windows-installed-the-old-way). Linux installed the old way cannot be used here |
| *behind a second bridge* | Put the card in the top slot, without a riser that has a switch |
| *the card's registers could not be read*, *no Resizable BAR entry* | Please send the report: it says whether the BIOS hides them |
| *the card does not have the size register* | This card cannot do it this way. Please send the report |
| *the card itself offers no window bigger than 256 MB* | This card's own firmware has no Resizable BAR. The program never changes the card, so it cannot help here |
| *Resizable BAR is on already* | Nothing to do: the BIOS gave the card its window |
| *Card: ...: left alone, ...* | With more than one card: that card keeps its small window, the others get theirs. What follows *left alone* says why, as in the lines above |
| Older AMD card: the window is there, but AMD's driver does not use it | Start the setup and look beside your card's name: is AMD's setting on? See [AMD cards](#amd-cards) |
| The card shows *Code 12* or *Code 43* in Device Manager, or `nvidia-smi` finds no card on Linux | Restart without the stick, and please send the report |

After a try that ended badly it waits for a key the next time, so a forgotten stick does no harm.

The report holds your PC's device numbers and addresses, its BIOS name, whether Secure Boot was on,
and the systems it found: their names in the boot menu, their start files, and the size and name of
their partitions. No serial numbers and none of your files. Nothing is ever sent anywhere.

## What it does

1. Reads the PC's PCI devices, the card's memory size and its registers, and the systems the PC can
   start: the firmware's own list (*BootOrder*) first, then Windows' and Linux's start programs on
   the PC's EFI partitions, and Linux live sticks.
2. Looks for free addresses above 4 GB: on AMD processors from their routing registers, elsewhere
   beside what the firmware uses there already.
3. On RTX 20 and GTX 16: sets the size bits in the card's register `0x610`, so that its own
   Resizable BAR capability offers the bigger sizes. RTX 30 and newer and AMD's cards offer them
   already. Either way it takes the first size that holds all of the card's memory (2 GB for older
   AMD cards with 4).
4. Moves the card's windows there and makes the slot's window wide enough for them (and that of the
   two bridges AMD's cards carry themselves from Vega on), puts a mark into
   the card's memory and reads it back at the new address. With more than one card it does this for
   each, one after the other, each window in a place of its own; if any card fails, all of them are
   put back. Only if every mark is right does it start the
   system's own start program (Windows Boot Manager, or Linux's shim, GRUB or systemd-boot), just as
   the firmware would. It tells the firmware's screen where the card's memory is now, also when the
   start program changes the screen's mode (GRUB may), so that Windows and Linux draw their start
   screen on the card.

These are working registers and the firmware's working memory. They forget everything at a restart.
No flash chip, no BIOS setting, no firmware variable and no file of Windows or Linux is written; the
only file it writes is its report on the stick.

[`src/tests.rs`](src/tests.rs) runs the whole program on a simulated PC: 73 kinds of card on 6 kinds
of board, PCs with two cards (also a Turing card beside a newer one), Windows and Linux on one disk or
two, Linux live sticks, a start program that changes the
screen's mode, a start through shim, the firmware's own list of systems, and every failure we could
think of. That proves its logic, not your hardware.

## Build

```powershell
rustup target add x86_64-unknown-uefi
cargo test --target x86_64-pc-windows-msvc
cargo build --release --target x86_64-unknown-uefi
```

The result is `target\x86_64-unknown-uefi\release\scorpions-rebar.efi`: copy it to the stick as
`EFI\BOOT\BOOTX64.EFI`. No other crates are used.

The scorpion on its screen is [`logo/scorpion.webp`](logo/scorpion.webp), packed into
`src\logo.bin` by [`logo/pack.py`](logo/pack.py): 1440 x 1440 pixels in 64 colours, run-length
coded. Only a new logo needs that script, and Pillow for it; the build does not.

The sticks are made by [`secure-boot\make-stick.ps1`](secure-boot/make-stick.ps1): it
fetches Fedora's shim and checks it, signs the program with the project's key (only the maintainer
has the private half; [`scorpions-rebar.cer`](secure-boot/scorpions-rebar.cer) is the public one),
and puts it all into `dist\stick-secure-boot`. It makes the plain stick as well, in `dist\stick`, and
puts the window for the games on both.

The setup is a project of its own in [`setup`](setup). It packs both of those sticks, so they have to
be there first:

```powershell
cd setup
cargo test
cargo build --release
```

The result is `setup\target\release\scorpions-rebar-setup.exe`. `cargo test` tries its rules on
made-up drives, and AMD's setting on a made-up card in a registry file of its own.
[`setup/examples/virtual_disk.rs`](setup/examples/virtual_disk.rs) does the real work on a virtual disk,
as administrator. Its icon is made by [`logo/icon.py`](logo/icon.py).

The window for the games is a project of its own in [`games`](games), and needs nothing built first:

```powershell
cd games
cargo test
cargo build --release
```

The result is `games\target\release\scorpions-rebar-games.exe`. `cargo test` tries its rules on a
made-up driver. [`games/examples/real_settings.rs`](games/examples/real_settings.rs) switches real
NVIDIA settings to all four choices as administrator, and checks that every one of them is as before.

## Credits

This stands on what others found out. No code of theirs is used in the program.

- [geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize) by noon-at-cgn (MIT)
  found that register `0x610` does this without flashing, and uses it on Linux.
- [NvStrapsReBar](https://github.com/terminatorul/NvStrapsReBar) by terminatorul brought Resizable
  BAR to RTX 20 and GTX 16 cards first, with a modified BIOS. It builds on
  [ReBarUEFI](https://github.com/xCuri0/ReBarUEFI) by xCuri0.
- [ReBarLab](https://github.com/eduhd2412/ReBarLab) by eduhd2412 (MIT) showed on an RX 570 that an AMD
  card takes its window from a USB stick, that some old BIOSes hide the card's registers, and which
  addresses Windows takes on such a board.
- ReBarUEFI's users found what AMD's Windows driver needs on RX 400, RX 500 and Vega, and why some
  RX 5600 XT should keep to 1 GB.
- Linux's [amdgpu](https://docs.kernel.org/gpu/amdgpu/index.html) driver shows where AMD's cards say how
  much memory they have.
- [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) (MIT) lists the
  numbers of NVIDIA's Resizable BAR settings, which the window for the games switches. NVIDIA's own
  [NVAPI](https://github.com/NVIDIA/nvapi) headers (MIT) describe how.
- [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT) showed which of Windows' reports mean
  a frame, and checked our frame rates.
- [nouveau](https://nouveau.freedesktop.org/) documents where the cards say how much memory they
  have.
- The [PCI ID Repository](https://pci-ids.ucw.cz/) lists which device numbers belong to which chip.
- [shim](https://github.com/rhboot/shim), in [Fedora](https://fedoraproject.org/)'s build that
  Microsoft signed, starts the Secure Boot stick. It is on that stick unchanged, under its own
  licence (`SHIM LICENCES.txt` there).

New here, and as far as we know not done before: a loader that does it before **Windows** or
**Linux** starts, with nothing flashed.

Made for [Scorpion EMU](https://github.com/Wallsy19/scorpion-emu), but it does not need it.

If it helps you, you can [support it on Ko-fi](https://ko-fi.com/wallsy24). It stays free either way.

## Licence

Copyright (C) 2026 Wallsy. **Free to use, and free to share as it is: unchanged, under its own name
and with the credit.** The [licence](LICENSE.md) is the PolyForm Strict License 1.0.0 plus the right
to share exact copies and to send in changes. In short (the licence text counts):

| You may | You may not |
|---|---|
| ✅ use it privately, for free | ❌ give it another name, or offer it as your own |
| ✅ copy, share and upload it, unchanged and with the credit | ❌ take the credit off |
| ✅ read the code, learn how it works and build it for yourself | ❌ share a changed version of your own, or put its code into something else |
| ✅ link to this page | ❌ sell it or use it for anything commercial |
| ✅ [send in a change](CONTRIBUTING.md#sending-in-a-change), approved beforehand | |

**The credit** goes with every copy, together with the licence text or a link to it:

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

This goes for every earlier release too, whatever the older licence text in its zip says. shim, on
the Secure Boot stick, keeps its own licence. For anything else, ask first by opening an issue. The
only official downloads are on this repository's Releases page.

Not made, supported or approved by NVIDIA or AMD. NVIDIA, GeForce, RTX and GTX are trademarks of
NVIDIA Corporation; AMD and Radeon are trademarks of Advanced Micro Devices, Inc.
