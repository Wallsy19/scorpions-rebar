![Scorpion's Rebar: from 256 MB to the full window, for NVIDIA and AMD cards](logo/banner.png)

[![Support me on Ko-fi](https://img.shields.io/badge/Support_me_on-Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white)](https://ko-fi.com/wallsy24) [![Donate crypto](https://img.shields.io/badge/Donate-Crypto-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white)](#donate) [![Donation wall](https://img.shields.io/badge/Donation-Wall-2E9E4F?style=for-the-badge&logo=githubsponsors&logoColor=white)](#donation-wall) [![Release (Stable)](https://img.shields.io/badge/Release-Stable-555555?style=for-the-badge)](../../releases/latest) [![Licence: GPL 3.0](https://img.shields.io/badge/Licence-GPL_3.0-B51512?style=for-the-badge)](#licence)

[![English](https://img.shields.io/badge/English-E0211E?style=for-the-badge)](README.md) [![简体中文](https://img.shields.io/badge/%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-555555?style=for-the-badge)](languages/README.zh-CN.md) [![Español](https://img.shields.io/badge/Espa%C3%B1ol-555555?style=for-the-badge)](languages/README.es.md) [![Português (Brasil)](https://img.shields.io/badge/Portugu%C3%AAs_%28Brasil%29-555555?style=for-the-badge)](languages/README.pt-BR.md) [![Русский](https://img.shields.io/badge/%D0%A0%D1%83%D1%81%D1%81%D0%BA%D0%B8%D0%B9-555555?style=for-the-badge)](languages/README.ru.md) [![Türkçe](https://img.shields.io/badge/T%C3%BCrk%C3%A7e-555555?style=for-the-badge)](languages/README.tr.md) [![Français](https://img.shields.io/badge/Fran%C3%A7ais-555555?style=for-the-badge)](languages/README.fr.md) [![日本語](https://img.shields.io/badge/%E6%97%A5%E6%9C%AC%E8%AA%9E-555555?style=for-the-badge)](languages/README.ja.md) [![Magyar](https://img.shields.io/badge/Magyar-555555?style=for-the-badge)](languages/README.hu.md)

> [!IMPORTANT]
> **I'm moving.** I won't be active for the next 5 to 6 days, until about January 7. I may still reply to
> issues now and then, but it can take longer than usual. Thanks for your patience! ❤️

> ### 🎆 Happy New Year!
>
> I hope everyone had a great Christmas, and I wish you all a Happy New Year!
>
> Thank you to all the testers and users of my tool. Without you I wouldn't be where I am now. ❤️
>
> Wallsy

>[!NOTE]
> ### About CUDA core unlocking
>
> Scorpion's Rebar **does not unlock CUDA cores**. It only opens the BAR
> window. A separate program — [Scorpions CUDA](https://github.com/Wallsy19/scorpions-cuda) —
> is being written to chainload from Rebar and go after the shader
> multiprocessors the factory disabled.
>
> **It is not finished and has not been tested on real hardware. Do not
> build or run it yet.** I'll post the go-ahead on its own README when it
> is ready. If you want to try CUDA core unlocking today, look at the
> upstream Rust version
> [physicsdolphin/nv-uefi-unlocker](https://github.com/physicsdolphin/nv-uefi-unlocker)
> that Scorpions CUDA is a Zig rewrite of.
>
> **Rebar itself is unaffected.** It does not touch the card's protected
> firmware, and nothing it changes survives a restart.

# Scorpion's Rebar: Resizable BAR for NVIDIA, AMD and Intel Arc cards

One USB stick gives **NVIDIA** and **AMD** cards Resizable BAR where the BIOS cannot, **with nothing
flashed**: no modified BIOS, no change to the card. **Intel Arc** is in there too, but nobody has tried it on a
real card yet. A small program on the stick opens the window, then starts Windows or Linux.

> [!NOTE]
> **I'm a solo developer.** I work on this and other things up to 18 hours a day, but I'm still only one person. So
> sometimes it can take up to 14 hours until I answer. Thanks for your patience!

> [!TIP]
> **New: no Above 4G Decoding in your BIOS? You don't need it anymore.** Since [version 1.9.3](https://github.com/Wallsy19/scorpions-rebar/releases/tag/v1.9.3), the program
> makes the room for the big window itself, still with nothing flashed. An RTX 3060 got its full 16 GB like that, on an old
> Gigabyte Z97M-DS3H that doesn't have the setting at all ([issue #12](../../issues/12)). It works with Windows, and from [1.9.5](https://github.com/Wallsy19/scorpions-rebar/releases/tag/v1.9.5) on with Linux too. Laptops need [1.9.7](../../releases/tag/v1.9.7) or newer. It fits
> most boards we checked, but not all: [read this first](#boards-without-above-4g-decoding).
>
> **Also new: the first six cards of the GTX 10 generation work.** A GTX 1080 Ti and a Titan Xp run Windows 11 with the full 16 GB
> ([issue #27](../../issues/27), [issue #43](../../issues/43)), and a GTX 1080, a GTX 1070
> and a GTX 1060 6 GB run Windows with 8 GB ([issue #64](../../issues/64), [issue #44](../../issues/44), [issue #41](../../issues/41)). A GTX 1050 Ti runs Windows 10 with its 4 GB ([issue #68](../../issues/68)). That's in there since 1.9.3 as well. [More about GTX 10](#gtx-10-and-titan-v).

**Want to reach me privately?** Write to [Wallsy24@proton.me](mailto:Wallsy24@proton.me). If something does
not work, an [issue](../../issues/new/choose) is still the best place: others with the same card can find it.

**In the news:** [Wccftech](https://wccftech.com/enable-resizable-bar-rtx-20-gtx-16-without-bios-flash/),
[Pro-Gamer](https://pro-gamer.gg/scorpions-rebar-rtx-20-gtx-16-usb/),
[Hardware Premium](https://www.hardwarepremium.com/noticias/101237/scorpion-s-rebar-resizable-bar-scorpions-rtx-20-gtx-16-usb/) (Spanish)
and 24 more.

<details>
<summary><b>The other 24 articles</b></summary>

[PC Central](https://pccentral.net/scorpions-rebar-resizable-bar-nvidia-turing-usb-tool/),
[BlogSpan](https://www.blogspan.net/resizable-bar-usb-stick-rtx-20-gtx-16/) (German),
[Bytepoint](https://www.bytepoint.hu/scorpions-rebar-rtx-20-gtx-16-bios-flash-nelkul-usb/) (Hungarian),
[Cibersistemas](https://cibersistemas.pt/hardware/scorpions-rebar-ativa-resizable-bar-por-pen-drive-sem-flashar-bios/) (Portuguese),
[Adrenaline](https://www.adrenaline.com.br/nvidia/como-ativar-resizable-bar-rtx-20-gtx-16-sem-modificar-bios/) (Portuguese),
[ANTI/HYPE](https://antihype.com.br/c/hardware/resizable-bar-rtx-20-gtx-16-scorpions-rebar-sem-bios/) (Portuguese),
[TudoCelular](https://www.tudocelular.com/tech/noticias/n270503/nvidia-rtx-20-resizable-bar-gratis.html) (Portuguese),
[Mobile Bit](https://www.mobilebit.com.br/tecnologia/2026/12/29/resizable-bar-rtx-pendrive/) (Portuguese),
[MW Consultoria](https://www.mwconsultoria.net/post/resizable-bar-rtx-20-gtx-16-pendrive) (Portuguese),
[HD Tecnología](https://www.hd-tecnologia.com/resizable-bar-rtx-2060-gtx-1650-pendrive/) (Spanish),
[Fanáticos del Hardware](https://fanaticosdelhardware.com/scorpions-rebar-activa-resizable-bar-en-las-nvidia-rtx-20-y-gtx-16-sin-modificar-la-bios/) (Spanish),
[XanxoGaming](https://xanxogaming.com/noticias/scorpion-s-rebar-activa-resizable-bar-rtx-20/) (Spanish),
[Pro-Gamer.fr](https://pro-gamer.fr/scorpions-rebar-resizable-bar-rtx-20-usb/) (French),
[Pause Hardware](https://pausehardware.com/resizable-bar-rtx-20-gtx-16/) (French),
[FPSNews](https://www.fpsnews.net/hardware/scorpion-s-rebar-le-resizable-bar-sur-rtx-20-et-gtx-16/) (French),
[OMGPU](https://www.omgpu.com/scorpions-rebar-loutil-gratuit-dope-les-performances-dun-rtx-2070-de-17-via-sa-cle-usb/) (French),
[ShiftDelete.Net](https://shiftdelete.net/nvidia-rtx-20-gtx-16-resizable-bar-bios-yazmadan-scorpions-rebar) (Turkish),
[Ajans04](https://www.ajans04.net/eski-nvidia-kartlara-resizable-bar-destegi-geldi) (Turkish),
[PlayGround.ru](https://www.playground.ru/misc/news/novaya_besplatnaya_utilita_pozvolyaet_vklyuchit_resizable_bar_na_geforce_rtx_20_i_gtx_16_bez_pereproshivki_bios-1904401) (Russian),
[Overclockers.ru](https://overclockers.ru/blog/breaking-news/show/270073/Neoficial-naya-utilita-aktiviruet-Resizable-BAR-na-staryh-videokartah-dlya-rosta-fps-bez-pereproshivki) (Russian),
[Techora](https://techora.ru/news/scorpion-s-rebar-vklyuchaet-rebar-na-2026-12-29) (Russian),
[MyDrivers](https://news.mydrivers.com/1/1176/1176943.htm) (Chinese),
[Digital Focus](https://www.digitalfocus.news/news/articleView.html?idxno=27049) (Korean),
[Joho Todai](https://joho-todai.com/rtx-20-gtx-16-resizable-bar-scorpions-rebar/) (Japanese)

</details>

<details>
<summary><b>About the languages</b></summary>

The pages in other languages are short versions. A user has read and corrected the Chinese one, drd4-q the Russian one
and the Russian texts of the programs, and AnarchyzR, a native speaker, the French one and all French texts of the
programs. **Nobody who speaks them well has checked the others yet**, so we cannot be sure that everything in them is
right. Do you speak one of these languages? If you like, [help us correct it](../../issues/new?template=translation.yml): no code needed.

From version 1.8.0 on, the Setup and the Games program speak these languages too, and the same goes for them.
French, Japanese and Hungarian came with 1.9.3, and the corrected French with 1.9.4. The corrected Russian comes with the next version.
They follow the language of Windows; the list at the top right takes another one. The stick's own screen and
the reports stay in English.

</details>

- **NVIDIA:** RTX 20 and GTX 16 on boards that have UEFI (most since about 2012), and RTX 30, 40 and 50 on boards
  whose BIOS has no Resizable BAR setting. Windows installed the old way
  (*Legacy*) [works too](#windows-installed-the-old-way).
- **AMD:** RX 400 to RX 9000, RX Vega and Radeon VII on boards whose BIOS has no Resizable BAR
  setting. It works on six real cards so far: an RX 6750 GRE ([issue #4](../../issues/4)), an RX 560 and an RX 6600M
  ([issue #10](../../issues/10)), an RX 6600 ([issue #28](../../issues/28)), an RX 470 ([issue #38](../../issues/38))
  and an RX 5500 XT ([issue #40](../../issues/40)). **The others are not tried yet**: press
  **R** first for a report that changes nothing, and [send it to us](../../issues/new/choose).
- **GTX 10 and Titan V:** new in 1.9.3.
  **It works on a GTX 1080 Ti and a Titan Xp,** in Windows 11 with 16 GB ([issue #27](../../issues/27), [issue #43](../../issues/43)), **and on a GTX 1080, a GTX 1070 and a GTX 1060 6 GB**
  with 8 GB ([issue #64](../../issues/64), [issue #44](../../issues/44), [issue #41](../../issues/41)), **and on a GTX 1050 Ti** with 4 GB ([issue #68](../../issues/68)). The others are not
  confirmed yet: [read this first](#gtx-10-and-titan-v).
- **No Above 4G Decoding in your BIOS?** On a desktop PC it works without: with Windows from 1.9.3 on, with Linux from 1.9.5 on.
  It works on 15 real PCs so far, eleven with Intel processors from the 3rd to the 9th generation and
  four with a Ryzen: please read
  [Boards without Above 4G Decoding](#boards-without-above-4g-decoding) first.
- **Intel Arc:** new in 1.9.1, for the A310 to A770, B570 and B580.
  **Nobody has tried it on a real Arc card yet:** please read [Intel Arc cards](#intel-arc-cards) first.

What you get:

- **For every game and program.** The window is opened on the card itself before Windows or Linux
  starts. It stays open for everything until you restart.
- **You don't need the boot menu every time.** Leave the stick in, or let the setup put the program on a
  small partition of your drive. Every start can then open the big window by itself: from 1.9.1 on, the setup
  has a button for it. [How that works](#start-with-it-every-time).
- **Easy to use in Windows.** With an NVIDIA card, NVIDIA's driver uses the window for the games on
  its own list. The stick brings [a window for your games](#choose-your-games) that turns it on for
  all of them with one click, and finds the best setting for a game. With an AMD card, that window says
  whether AMD's driver uses it, and measures [what your games gain](#with-an-amd-card). Older AMD cards
  need [a setting](#amd-cards) that the setup turns on.
- **More frames in some games.** Up to 17% so far, nothing in others, and one game got slower with the wrong
  setting: [what people measured](#what-people-measured).
- **Little to undo.** Restart without the stick and the PC is as before. Only the settings of the
  graphics driver that you changed stay: NVIDIA's until you click *Undo everything* in that window,
  AMD's until you click *Turn it off* in the setup or in that window. If you had the setup make every start
  automatic, that stays until you click *Take it out* there. With the Secure Boot stick, the key
  you approved stays on the PC as well, until you [take it out](#with-secure-boot-on).
- **Careful.** It only touches a card whose registers it knows, checks that the card really answers
  before it starts Windows or Linux, and puts everything back if anything is off.
- **Secure Boot off or on.** The plain stick needs Secure Boot off; a second stick starts through
  Linux's Microsoft-signed *shim* and keeps it on ([see below](#with-secure-boot-on)): it works on
  our own test PC and on three others.

Download it from [Releases](../../releases).

> [!NOTE]
> Nothing is flashed, so there's no bad flash that can kill your board. I use it on my own PC, and nobody
> has reported any damage so far. If a start goes wrong, hold the power button, take the stick out and start
> the PC as always. If the screen then stays black, without even the BIOS picture, pull the power cable for
> 30 seconds. Save your work first, and if you use BitLocker, have your recovery key ready. Please read
> [Before you start](#before-you-start).

## How it works

![How Scorpion's Rebar works, with the values from an RTX 2080 Super. Before: the BIOS gives the card's BAR1 256 MB, as the card lists no bigger size, so the processor sees 1/32 of the VRAM at a time. After: the stick finds free addresses above 4 GB, marks a pixel, makes the card list its big sizes, sets BAR1 to 8 GB, moves it there with the slot's window, and reads the mark back. Only if it is right does Windows or Linux start with the full window; otherwise every register is put back.](logo/how-it-works.png)

The same in more detail: [What it does](#what-it-does).

**Can't the registry or NVIDIA Profile Inspector do this alone?** Not on RTX 20 and GTX 16 cards. They only
tell NVIDIA's driver to use a big window, and the card doesn't have one until this program opens it.

## Does it work on my card?

**It works on real PCs with these so far:** RTX 2060 (6 and 12 GB, and 6 GB in a laptop), RTX 2060 Super, RTX 2070 (also in a
laptop), RTX 2070 Super, RTX 2080 Super, RTX 2080 Ti, RTX 3060 12 GB, GTX 1650 (also in a laptop), GTX 1660 Super, GTX 1660 Ti (in a
laptop with Linux too), RTX 5060 Ti 16 GB, and AMD's RX 6750 GRE, RX 7600, RX 6600, RX 6600M, RX Vega 56, RX 580, RX 560, RX 470 and, with Linux, RX 5500 XT, in Windows 10 and 11. The others from RTX 20, GTX 16 and RX 400 on are
not confirmed yet, and neither are [Intel's Arc cards](#intel-arc-cards).
**New in 1.9.3:** [GTX 10 and the Titan V](#gtx-10-and-titan-v). A GTX 1080 Ti, a Titan Xp, a GTX 1080, a GTX 1070, a GTX 1060 6 GB and a GTX 1050 Ti work, the others are not confirmed yet.
**Not supported:** GTX 900 and older, and AMD's R9, R7 and older.

<details>
<summary><b>NVIDIA cards, one by one</b></summary>

| Card | Window | Status |
|---|---|---|
| RTX 2060 6 GB with the TU104 chip (`10de:1e89`) | 8 GB | ✅ Works in Windows 10 and Windows 11, tested by us |
| GTX 1650 (TU117, `10de:1f82`) | 4 GB | ✅ Works in Windows 11 on an Intel board (ASUS Prime B660, Core i5-12600KF), [reported in issue #1](../../issues/1) |
| RTX 2060 12 GB (TU106, `10de:1f03`) | 16 GB | ✅ Works in Windows 11 on the same Intel board, also with Secure Boot on: 16 GB, seen in HWiNFO64, [reported in issue #1](../../issues/1) |
| RTX 2060 6 GB in a laptop (TU106, `10de:1f15`) | 8 GB | ✅ Works from 1.9.1 on, in Windows 11 on a Razer Blade 15 Base (Early 2020, Core i7-10750H) with Secure Boot on: 8192 MB, seen in `nvidia-smi`, with the card [kept awake](#laptops), [reported in issue #6](../../issues/6) |
| RTX 2060 6 GB in a laptop (TU106, `10de:1f11`) | 8 GB | ✅ Works in Windows 11 on an MSI GS65 Stealth 9SE with Secure Boot on: 8192 MB, seen in `nvidia-smi`. Its owner first had to turn on *Above 4GB MMIO BIOS assignment*, which only an unlocked BIOS setup shows on that laptop, [reported in issue #18](../../issues/18). A laptop [needs more care](#laptops) |
| RTX 2070 (TU106) | 8 GB | ✅ Works in Windows 11 on an Intel board (ASUS Prime H510M-K R2.0, Core i5-10400F) with the Secure Boot version, from an SSD: 8192 MB, seen in `nvidia-smi` and GPU-Z, [reported in issue #2](../../issues/2). On an ASUS Z97-K it needs [1.9.3](#boards-without-above-4g-decoding): 8192 MB, seen in GPU-Z, [reported in issue #24](../../issues/24). A second one works in Windows 11 on an AMD board (MSI MAG B850 TOMAHAWK WIFI) with Secure Boot on, from a small partition, and starts by itself with the 8 GB window, as its owner says, [reported in #36](../../pull/36). A third one works in Windows 11 on an ASUS TUF B550M PLUS (Ryzen 5 5600X) with Secure Boot on, [reported in issue #49](../../issues/49). A fourth one works in Windows 11 on an MSI Z390 PRO (Core i5-9600KF) with Secure Boot off: 8192 MB, seen in `nvidia-smi`, [reported in issue #66](../../issues/66) |
| GTX 1650 (TU106, `10de:1f0a`) | 4 GB | ✅ Works from 1.9.1 on, on an AMD board (MSI B450M-A PRO MAX, Ryzen 5 2600) with Secure Boot on: seen in GPU-Z after a *Restart*, not after *Shut down*, [reported in issue #7](../../issues/7). The same register works on Linux, [reported to geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/5) |
| Quadro RTX 4000 (TU104) | 8 GB | 🟡 The same register works on Linux, [reported to geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/7); not tried with this program |
| RTX 2070 in a laptop (TU106, `10de:1f10`) | 8 GB | ✅ Works in Windows 11 on a Clevo-based laptop (Core i5-8500) with Secure Boot on, with 1.9.4: 8 GB, [reported in issue #29](../../issues/29). Version 1.9.2 still said *the card's window is not where the slot's window is* there. A laptop [needs more care](#laptops) |
| RTX 2070 in a laptop (TU106, `10de:1f14`) | 8 GB | ✅ Works in Windows 11 on an HP OMEN 17-cb1004ur with Secure Boot off: 8 GB in the report, and Resizable BAR shows as on in GPU-Z, [reported in discussion #8](../../discussions/8). Works in Windows 10 too, on a Clevo N960SC with 1.9.6 and Secure Boot off, [reported in issue #46](../../issues/46), and in Windows 11 on an MSI GE75 Raider (Core i7-10750H) with 1.9.5 and Secure Boot on: 8 GB in the report, [reported in issue #58](../../issues/58). That laptop's BIOS hides Above 4G Decoding in a menu of its own, and it is on there. A laptop [needs more care](#laptops) |
| RTX 2080 Super (TU104, `10de:1e81`) | 8 GB | ✅ Works in Windows 10 on an Intel board (Gigabyte H110, Core i7-7700) with Secure Boot on: 8 GB, seen in GPU-Z, [reported in issue #3](../../issues/3). A second one works in Windows 11 on an ASUS PRIME B460M-A (Core i7-10700): 8 GB, as Windows shows it, [reported in issue #22](../../issues/22). A third one works in Windows 10 on a Gigabyte B860M EAGLE V2 (Core Ultra 5 245KF) with Secure Boot on and the test version 1.9.8-test.1: 8 GB, and GPU-Z shows it as on, [reported in issue #80](../../issues/80). It is the first Arrow Lake board; 1.9.7 does not work there |
| RTX 2070 Super (TU104) | 8 GB | ✅ Works in Windows 11 on an Intel board (MSI PRO H610M-E DDR4), as its owner says, and on an AMD board (MSI B850 GAMING PLUS WIFI, Ryzen 7 9700X) with Secure Boot on: 8192 MB, seen in GPU-Z, [both reported in issue #9](../../issues/9). On an ASUS Z97-P (Core i7-4790K) it needs [1.9.3](#boards-without-above-4g-decoding) and works with that in Windows 11, as its owner says, [reported in issue #14](../../issues/14). On a Gigabyte X570 AORUS MASTER (Ryzen 9 3900X) with Secure Boot off it works with a start from the BIOS's *Boot Override*: 8192 MB, seen in `nvidia-smi`, [reported in issue #13](../../issues/13). On an ASUS TUF Gaming B550-PLUS (Ryzen 5 3600XT) it works in Windows 11 with Secure Boot on, [reported in issue #30](../../issues/30) |
| RTX 2060 6 GB with the TU106 chip (`10de:1f08`) | 8 GB | ✅ Works on Linux (Void, NVIDIA driver 595.112.07) on an AMD board (MSI PRO B550-P GEN3, Ryzen 7 5700X): 8 GB, seen in `lspci`, [reported in issue #31](../../issues/31). Not reported from Windows yet |
| RTX 2080 (TU104) | 8 GB | 🟢 Expected to work: the same chip works on the cards above, and people got 8 GB on this card [with a flashed BIOS](https://github.com/terminatorul/NvStrapsReBar/issues/1). Not reported with this program yet, so please [tell us](../../issues/new/choose) |
| RTX 2060 Super (TU106, `10de:1f06`) | 8 GB | ✅ Works in Windows 11 on a Gigabyte GA-B250M-D3H (Core i5-9500) with Secure Boot on: 8192 MB, seen in `nvidia-smi`, [reported in issue #21](../../issues/21). That board's BIOS hides its setting for Above 4G Decoding, and 1.9.3 works there with it off. CachyOS has the 8 GB there too, with it on or off, from [1.9.5](../../releases/tag/v1.9.5) on. Don't turn on hidden settings with a tool: a wrong one can leave a PC that [no longer starts](https://github.com/terminatorul/NvStrapsReBar/issues/79). On another one, in a Ryzen 5 2600 PC, version 1.9.0 found no free place ([issue #7](../../issues/7)). 1.9.1 has the fix, but has not been tried there yet. A third one works in Windows 11 on an ASUS PRIME A520M-K (Ryzen 5 5600G), [reported in issue #55](../../issues/55) |
| RTX 2080 Ti (TU102, `10de:1e04`) | 16 GB | ✅ Works in Windows 11 on an Intel board (MSI MAG Z390 TOMAHAWK, Core i9-9900KF) with Secure Boot on: 16384 MB, seen in `nvidia-smi`, [reported in issue #5](../../issues/5). A second one (MSI Sea Hawk) works on an ASUS TUF Gaming Z790, with about 10 FPS more in one game, as its owner says in the same issue. One that was rebuilt with 22 GB has a window of 32 GB in Ubuntu 26.04 on an MSI X299 SLI PLUS with Secure Boot on. Linux needed `pci=realloc` there with 1.9.6, and no longer does with [1.9.7](../../releases/tag/v1.9.7), [reported in issue #50](../../issues/50) |
| Titan RTX (TU102) | 32 GB | 🟡 Same chip as the RTX 2080 Ti above, not tried yet |
| GTX 1650 Super (TU116) | 4 GB | 🟡 The same register works on Linux, [reported in NvStrapsReBar #34](https://github.com/terminatorul/NvStrapsReBar/issues/34#issuecomment-7652711760); not tried with this program |
| GTX 1660 Ti in a laptop (TU116, `10de:2191`) | 8 GB | ✅ Works on Linux (Nobara 44), on a Lenovo Legion 5 15ARH05H with Secure Boot off: Resizable BAR shows as on, as its owner says, [reported in issue #11](../../issues/11). Not tried in Windows yet, where a laptop [needs more care](#laptops) |
| GTX 1660 Super (TU116, `10de:21c4`) | 8 GB | ✅ Works in Windows 11 with Secure Boot off: 8192 MB, seen in `nvidia-smi`. It is a desktop card on an adapter in the M.2 slot of a laptop, an MSI GP65 Leopard 10SFK (Core i7-10750H), [reported in issue #15](../../issues/15). Another one works in a desktop PC with Windows 11 and Secure Boot off (Gigabyte B460M DS3H V2, Core i5-10400F): 8 GB, [reported in issue #32](../../issues/32). A third one works on an AMD board (ASRock B450M Pro4 R2.0, Ryzen 5 3600) with 1.9.2: 8192 MB, as its owner says, [reported in discussion #35](../../discussions/35). A fourth one gets its 8 GB too (ASRock B550M Pro4, Ryzen 7 5700X), but the processor stays at 3400 MHz there after a start with the stick, and we don't know why yet, [reported in issue #48](../../issues/48). A fifth one works on a Gigabyte AB350N-Gaming WIFI (Ryzen 5 1600 AF), whose BIOS put nothing above 4 GB, with the test version of 1.9.7: 8192 MB, seen in GPU-Z, [reported in issue #54](../../issues/54). A sixth one works on an X79 board (PlexHD X79T, Xeon E5-1620) in Windows 10, with the same version: 8192 MB, seen in `nvidia-smi`, [reported in issue #61](../../issues/61) |
| GTX 1660 Ti (TU116, `10de:2182`) | 8 GB | ✅ Works in Windows 11 on an AMD board (ASRock B450M-HDV R4.0, Ryzen 5 1600 AF) with Secure Boot off: 8 GB in the report, and Resizable BAR shows as on, as its owner says, [reported in issue #17](../../issues/17) |
| GTX 1660 (TU116) | 8 GB | 🟢 Expected to work: same chip as the three above. Not reported yet, so please [tell us](../../issues/new/choose) |
| GTX 1650 in a laptop (TU117, `10de:1f91`) | 4 GB | ✅ Works in Windows 10 on a laptop with an Intel Core i5-9300H, with Secure Boot off: 4 GB in the report, [reported in issue #26](../../issues/26). A laptop [needs more care](#laptops) |
| GTX 1650 in a laptop (TU117, `10de:1f99`) | 4 GB | ✅ Works in Windows 11 on an HP 15-ec2021ax (Ryzen 5 4600H) without Above 4G Decoding, with a test version of 1.9.7 and Secure Boot off: 4096 MB, seen in GPU-Z, [reported in issue #51](../../issues/51). Works in Windows 10 too, on an MSI GF63 Thin 9SCXR with 1.9.6 and Secure Boot off: 4 GB in the report, and Resizable BAR shows as on, as its owner says, [reported in issue #63](../../issues/63). A laptop [needs more care](#laptops) |
| GTX 1630 (TU117) | 4 GB | 🟡 Same chip as the GTX 1650 above, not tried yet |
| RTX 3060 12 GB (`10de:2504`) | 16 GB | ✅ Works in Windows on an AMD board (Gigabyte B450 AORUS ELITE, Ryzen 5 2600X) with 1.9.1 and 1.9.2: 16384 MB, seen in GPU-Z, [reported in discussion #8](../../discussions/8). Works in Windows 11 too on an Intel board whose BIOS has no Above 4G Decoding at all, as its owner says (Gigabyte Z97M-DS3H, Core i5-4690K), from 1.9.3 on: 16384 MB, seen in GPU-Z, [reported in issue #12](../../issues/12). The first RTX 30 card with this program |
| RTX 5060 Ti 16 GB | 16 GB | ✅ Works in Windows 10 on an ASUS H81M-D that has no Above 4G Decoding, as its owner says. An RTX 5070 Ti is in the same PC, on an adapter in a small slot, and has 4 GB. The report shows both windows, [reported in issue #53](../../issues/53) |
| RTX 30, 40 and 50, on a board **without** a Resizable BAR setting | As big as the card's memory (RTX 3080 10 GB: 16 GB) | 🟡 The card offers these sizes itself; the program asks for them as such a BIOS would. Works on the RTX 3060 and the RTX 5060 Ti above; the others are not tried yet, so please [tell us](../../issues/new/choose) |
| RTX 30, 40 and 50, on a board **with** a Resizable BAR setting | | Use the BIOS setting: it is the board maker's own way, and needs no stick |
| RTX 3060 Ti, 3070, 3080, 3090 whose own firmware has no Resizable BAR (some early ones) | | 🟡 Only in the test version [1.9.8-test.1](../../releases/tag/v1.9.8-test.1) so far: the program asks for the big window through the same register as on RTX 20 cards, if the card has it. That works in Linux on two RTX 3080 with 20 GB ([geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize)); nobody has tried it in Windows yet. All other versions, 1.9.7 too, change nothing on these cards |
| GTX 1080 Ti (GP102, `10de:1b06`) | 16 GB | ✅ Works in Windows 11 from 1.9.3 on, on an AMD board (Gigabyte A520M K V2, Ryzen 5 5500) with Secure Boot on: 16384 MB, seen in `nvidia-smi`, and NVIDIA's driver uses nearly all of it, [reported in issue #27](../../issues/27). *GPU-Z* says *Enabled* and *Unsupported GPU* there. On Linux [Carl-Llewellyn](https://github.com/Carl-Llewellyn/1080ti-resizableBAR) did it first. [Read this first](#gtx-10-and-titan-v) |
| GTX 1080 (GP104, `10de:1b80`) | 8 GB | ✅ Works in Windows 11 on an ASRock B850M Pro-A (Ryzen 5 9600X) with 1.9.6 and Secure Boot on: 8 GB, seen in Device Manager, [reported in issue #64](../../issues/64). [Read this first](#gtx-10-and-titan-v) |
| GTX 1070 (GP104, `10de:1b81`) | 8 GB | ✅ Works in Windows 10 on an ASUS ROG Maximus V Gene (Core i7-3770K) without Above 4G Decoding, with 1.9.6 and Secure Boot on: 8192 MB, seen in `nvidia-smi`, and NVIDIA's driver uses nearly all of it, [reported in issue #44](../../issues/44). [Read this first](#gtx-10-and-titan-v) |
| GTX 1060 6 GB (GP106, `10de:1c03`) | 8 GB | ✅ Works in Windows 10 on an ASUS D820MT (Core i5-6500) that has no setting for Above 4G Decoding, with 1.9.5 and Secure Boot on: 8192 MB, seen in `nvidia-smi`, and NVIDIA's driver uses nearly all of it, [reported in issue #41](../../issues/41). Works in Windows 11 too, on an Acer Predator PO3-600 (Core i7-8700) without that setting, with 1.9.6 and Secure Boot off: 8192 MB, seen in `nvidia-smi`, [reported in issue #62](../../issues/62). On another one (Gigabyte B650 EAGLE AX) a test version of 1.9.3 stopped before Windows, [reported in issue #19](../../issues/19). The check that stopped it is less strict now, but that PC has not tried it again yet. [Read this first](#gtx-10-and-titan-v) |
| GTX 1080 in a laptop (GP104, `10de:1be0`) | 8 GB | ✅ Works in Windows 10 IoT Enterprise LTSC 2021 on an HP laptop (board 83A5, Core i7-7820HK) with 1.9.7 and NVIDIA's driver 512.78: GPU-Z says *Enabled*, [reported in issue #69](../../issues/69). With a modified Windows 10 (X-Lite) the same laptop restarted soon after the start. [Read this first](#gtx-10-and-titan-v) |
| GTX 1050 Ti (GP107, `10de:1c82`) | 4 GB | ✅ Works in Windows 10 on an Intel board (Gigabyte H610M K DDR4, Core i5-12400F) with 1.9.6 and Secure Boot on: 4096 MB, seen in `nvidia-smi`, and NVIDIA's driver uses nearly all of it, [reported in issue #68](../../issues/68). [Read this first](#gtx-10-and-titan-v) |
| Titan Xp (GP102, `10de:1b02`) | 16 GB | ✅ Works in Windows 11 on an AMD board (ASRock X570 Phantom Gaming-ITX/TB3, Ryzen 7 5700G) with 1.9.5 and Secure Boot on: 16384 MB, seen in `nvidia-smi`, and NVIDIA's driver uses nearly all of it, [reported in issue #43](../../issues/43). [Read this first](#gtx-10-and-titan-v) |
| The other GTX 10, GT 1030, Titan X (Pascal), Titan V | As big as the card's memory | 🟠 From 1.9.3 on. As far as we know nobody has tried these anywhere yet |
| GTX 900 and older | | ❌ Not supported: nobody has found a way yet, as far as we know |

The RTX 2060 6 GB was made with two different chips. *GPU-Z* shows yours next to *GPU*: TU104 or TU106.

All RTX 20 and GTX 16 cards above have been given a big window before by *flashing* a modified BIOS
([list](https://github.com/terminatorul/NvStrapsReBar/issues/1)), so the chips can do it. RTX 30 and
newer have Resizable BAR from NVIDIA; only the BIOS of older boards does not ask for it. AMD's cards
have it from AMD in the same way. Whether each card takes it *this* way is what we want to find out:
press **R** for a report that changes nothing, and [tell us how it went](../../issues/new/choose).

</details>

<details>
<summary><b>AMD cards, one by one</b></summary>

| Card | Window | Status |
|---|---|---|
| RX 6750 GRE 12 GB (Navi 22, `1002:73df`) | 16 GB | ✅ Works in Windows 10 on an Intel board (ASUS B760M-PRO GAMING D4, Core i5-12600KF) with Secure Boot off: a 16 GB window, and AMD's driver uses it, [reported in issue #4](../../issues/4). That board turned out to have a Resizable BAR setting too, so it does not need the stick |
| RX 560 4 GB (Polaris 11, `1002:67ff`) | 2 GB | ✅ The window opens on an Intel board (Gigabyte GA-H110M-DS2V, Pentium G4400) with Secure Boot off: 2 GB instead of 256 MB in GPU-Z, [reported in issue #10](../../issues/10). It gets 2 GB on purpose, [see below](#amd-cards). From 1.9.3 on also on a Gigabyte GA-B75M-D3H (Core i3-3220) without Above 4G Decoding, but there AMD's setting did not stay on after a restart, and we don't know yet why. No game has been tried with it yet |
| RX 6600 8 GB (Navi 23, `1002:73ff`) | 8 GB | ✅ Works in Windows 10 on an Intel board without Above 4G Decoding (HP 805F, Core i7-6700) with Secure Boot off, from 1.9.3 on: *Smart Access Memory* is on, [reported in issue #28](../../issues/28) |
| RX 6600M 8 GB (Navi 23, `1002:73ff`) | 8 GB | ✅ Works on an Intel board without Above 4G Decoding (Gigabyte GA-B75M-D3H, Core i3-3220), from 1.9.3 on: 8192 MB, [reported in issue #10](../../issues/10) |
| RX 470 4 GB (Polaris 10, `1002:67df`) | 2 GB | ✅ Works in Windows 11 on an Intel board without Above 4G Decoding (MSI Z97 Gaming 5) with Secure Boot off, with 1.9.4, [reported in issue #38](../../issues/38). It gets 2 GB on purpose, [see below](#amd-cards). Its owner has the modified driver R.ID, measured more fps in one game and prefers it on, and there were short freezes now and then that only came with the big window. They were gone after its owner changed a setting in R.ID and changed it back, and we don't know why |
| RX 5500 XT 8 GB (Navi 14, `1002:7340`) | 8 GB | ✅ Works in CachyOS on an AMD board without Above 4G Decoding (Medion P2A4-EM, Ryzen 5 1600) with Secure Boot off, from 1.9.6 on: 8 GB in `lspci`. In its owner's game about 25 to 30 fps at 1280x720, where it was 8 to 10 at 640x360 before, [reported in issue #40](../../issues/40). Not tried with Windows yet |
| RX 580 8 GB (Polaris 10, `1002:67df`) | 8 GB | ✅ Works in Windows 10 on an AMD board (ASRock A320M Pro4 R2.0, Ryzen 5 3350G) with Secure Boot off, with 1.9.6 and AMD's driver 24.3.1, [reported in issue #56](../../issues/56). No game has been tried with it yet |
| RX 7600 8 GB (Navi 33) | 8 GB | ✅ Works in Windows 11 and CachyOS on an AMD board without Above 4G Decoding (HP 870E, Ryzen 5 5600G), with a test version of 1.9.7. Its owner played for several hours without trouble, [reported in issue #45](../../issues/45) |
| RX 480, 570, 590, 460, 550, the RX 470 with 8 GB and the RX 560 with 2 GB | As big as the card's memory; 2 GB on a 4 GB card | 🟡 Not confirmed on a real card yet. [ReBarLab](https://github.com/eduhd2412/ReBarLab) gave an RX 570 its window from a USB stick in a similar way. Windows needs [a setting](#amd-cards) |
| RX Vega 56, 64, Radeon VII | As big as the card's memory | ✅ An RX Vega 56 has its 8 GB in Windows 11 on a Gigabyte B450 AORUS ELITE V2, seen in GPU-Z, and *Smart Access Memory* is on with the modified driver R.ID 25.3.1, [reported in issue #42](../../issues/42). AMD's driver needs [a setting](#amd-cards) for it, and with 26.12.1 that setting gave a black screen there. The RX Vega 64 and the Radeon VII are not tried yet |
| The other RX 5000, 6000, 7000 and 9000, on a board **without** a Resizable BAR setting | As big as the card's memory | 🟡 New. Only the RX 6750 GRE, RX 7600, RX 6600, RX 6600M and RX 5500 XT above have been tried yet |
| R9, R7 and older, graphics inside a processor | | ❌ Not known to this program |

</details>

<details>
<summary><b>Intel Arc cards, one by one</b></summary>

| Card | Window | Status |
|---|---|---|
| Arc A770 | 16 GB (8 GB on the 8 GB card) | 🟡 New in 1.9.1, not tried on a real card yet |
| Arc A750, A580, A380 | 8 GB | 🟡 The same |
| Arc A310 | 4 GB | 🟡 The same |
| Arc B580, B570 | 16 GB | 🟡 The same |
| Arc in laptops, Arc Pro | | ❌ Not known to this program yet. A report (press **R**) from one helps |

What to know first is in [Intel Arc cards](#intel-arc-cards).

</details>

<details>
<summary><b>Windows, Linux and Secure Boot</b></summary>

| System | Status |
|---|---|
| Windows 11 | ✅ Works: on our RTX 2060 6 GB the window is 8192 MB (256 without it), 8160 MB of it open to programs |
| Windows 10 | ✅ Works, with the same numbers |
| Linux that starts through UEFI (shim, GRUB, systemd-boot, Limine and others), installed or from a live stick | ✅ Works on a laptop with Nobara 44 and a GTX 1660 Ti ([issue #11](../../issues/11)), and on a desktop PC with Void Linux and an RTX 2060, also from a Ventoy stick ([issue #31](../../issues/31)). CachyOS runs with an RTX 2060 Super ([issue #21](../../issues/21)) and an RX 6600 ([issue #28](../../issues/28)). With Limine as the start menu you need [1.9.5](../../releases/tag/v1.9.5) or newer. For boards without Above 4G Decoding, [read this first](#boards-without-above-4g-decoding). It starts the same way as Windows, with the window already open. On other RTX 20 and GTX 16 cards, the register this program uses works under Linux too ([GTX 1650](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/5), [Quadro RTX 4000](https://github.com/noon-at-cgn/geforce-bar1-resize/issues/7)) |
| Windows with Secure Boot on, through the [Secure Boot stick](#with-secure-boot-on) | ✅ Works on our own test PC, and on Intel PCs with an RTX 2070 ([issue #2](../../issues/2), the window 8192 MB), an RTX 2080 Super ([issue #3](../../issues/3), 8 GB) and an RTX 2080 Ti ([issue #5](../../issues/5), 16384 MB). Also on an AMD PC (AM5) with an RTX 2070 Super ([issue #9](../../issues/9), 8192 MB) |
| Linux with Secure Boot on, through the Secure Boot stick | ✅ Works on one PC so far: CachyOS with Limine and an RTX 2060 Super, 8 GB ([issue #21](../../issues/21)) |
| macOS on a PC, through OpenCore | ❌ Small window only, to be safe: [OpenCore's manual](https://github.com/acidanthera/OpenCorePkg/blob/master/Docs/Configuration.tex) says that macOS works reliably with the smallest one only. From 1.9.5 on the program leaves it small there. For the big window in Windows, pick Windows in this program's menu, not in OpenCore's |
| Windows installed the old way ("Legacy", MBR disk), on a board that also has UEFI | ✅ Started the new way, after one Windows command, without installing Windows again: see [Windows installed the old way](#windows-installed-the-old-way). Our own test PC starts like this, also with Secure Boot on |
| A board without UEFI (roughly before 2011), or Linux installed the old way | ❌ Not possible: the program needs UEFI, and so does the system it starts |

</details>

<details>
<summary><b>The boards it has been tried on</b></summary>

Our test PC: Ryzen 5 5600X, Gigabyte B450M DS3H, NVIDIA driver 610.47, Windows installed the old
way. It works with CSM on and Secure Boot off (the plain stick), and with CSM off and Secure Boot on
(the Secure Boot stick). Six Intel boards work as well, as their owners reported: four with Secure
Boot on ([issue #2](../../issues/2), [issue #3](../../issues/3), [issue #5](../../issues/5), and
[issue #1](../../issues/1) with a key of its owner's, [see below](#with-secure-boot-on)), one with it off and an AMD card
([issue #4](../../issues/4)), and an ASUS TUF Gaming Z790 whose owner did not say which stick it was
([issue #5](../../issues/5)). On two AMD boards with a Ryzen 5 2600, 1.9.0 does not work
([issue #7](../../issues/7)). 1.9.1 has a fix, and with it one of
them works, an MSI B450M-A PRO MAX with Secure Boot on. The other has not tried it yet. A Gigabyte B450 AORUS ELITE with a
Ryzen 5 2600X works since 1.9.1 too ([discussion #8](../../discussions/8)). A newer AMD board works, an MSI B850 GAMING PLUS WIFI
with a Ryzen 7 9700X and Secure Boot on ([issue #9](../../issues/9)), and so does a Gigabyte X570 AORUS MASTER with a
Ryzen 9 3900X, started from the BIOS setup ([issue #13](../../issues/13)). A first laptop
works too, a Razer Blade 15 with Secure Boot on ([issue #6](../../issues/6)), and a second one with Linux, a Lenovo
Legion 5 15ARH05H with Secure Boot off ([issue #11](../../issues/11)). So do an HP OMEN 17
([discussion #8](../../discussions/8)) and an MSI GP65 with a desktop card in its M.2 slot
([issue #15](../../issues/15)), both in Windows 11, and an ASUS PRIME B460M-A with a Core i7-10700, also in Windows 11
([issue #22](../../issues/22)), an ASUS TUF Gaming B550-PLUS with a Ryzen 5 3600XT ([issue #30](../../issues/30)), a Gigabyte B460M DS3H V2
with a Core i5-10400F ([issue #32](../../issues/32)) and, with Linux, an MSI PRO B550-P GEN3 with a Ryzen 7 5700X
([issue #31](../../issues/31)). From 1.9.3 on, a Gigabyte A520M K V2 with a GTX 1080 Ti works ([issue #27](../../issues/27)), an ASRock X570 Phantom Gaming-ITX/TB3
with a Ryzen 7 5700G and a Titan Xp ([issue #43](../../issues/43)), a Clevo-based laptop
with a Core i5-8500 ([issue #29](../../issues/29)), and
without the help of Above 4G Decoding an ASUS Z97-P ([issue #14](../../issues/14)), an ASUS Z97-K ([issue #24](../../issues/24)), a
Gigabyte Z97M-DS3H ([issue #12](../../issues/12)), a Gigabyte GA-B250M-D3H ([issue #21](../../issues/21)), a Gigabyte GA-B75M-D3H
([issue #10](../../issues/10)), an MSI Z97 Gaming 5 ([issue #38](../../issues/38)), an ASUS ROG Maximus V Gene ([issue #44](../../issues/44)) and an HP 805F ([issue #28](../../issues/28)). From 1.9.6 on also
a first AMD board without that help, a Medion P2A4-EM with a Ryzen 5 1600, in CachyOS ([issue #40](../../issues/40)).
A first X79 board, a PlexHD X79T with a Xeon E5-1620, works from [1.9.7](../../releases/tag/v1.9.7) on. Above 4G Decoding
is on there, and the BIOS setting *MMIOH Size* is at 128G ([issue #61](../../issues/61)).
A first PC with two cards works too ([issue #53](../../issues/53)).
Other Intel and AMD boards, the other RTX 30 and newer cards, and the other AMD cards
have only been tried in simulation, so a report from such a PC helps the most.

</details>

## Before you start

You need:

- an RTX 20 or GTX 16 card, or an RTX 30, 40 or 50 or an AMD RX 400 to RX 9000 card on a board
  without a Resizable BAR setting, in the slot that is wired to the processor (the top one). With
  two or more such cards, each in a slot of its own that is wired to the processor, every one gets
  its window (up to four); a card that cannot have one is left alone, and the screen says why;
- Windows or Linux that starts through UEFI (Windows: `msinfo32` says *BIOS Mode: UEFI*; Linux: the
  folder `/sys/firmware/efi` exists). *BIOS Mode: Legacy* works too on most boards: see
  [Windows installed the old way](#windows-installed-the-old-way);
- in the BIOS setup: **Above 4G Decoding on**, if you have it. No such setting? On a desktop PC
  it [works without](#boards-without-above-4g-decoding): with Windows from 1.9.3 on, with Linux from 1.9.5 on.
  Secure Boot **off** with the plain stick, or **on** with the [Secure Boot stick](#with-secure-boot-on);
- a USB stick. The [setup](#the-easy-way-the-setup) prepares it for you; by hand, format it as FAT32.

Know this first:

- **BitLocker or device encryption:** Windows may ask for your **recovery key** when Secure Boot is
  turned off or the PC starts another way. Have the key, or suspend BitLocker first.
- **Restart, don't shut down:** click *Restart* before you start from the stick, or hold **Shift** while you click
  *Shut down*. Without Shift, Windows' *Fast Startup*, which is on by default, puts a part of Windows into
  hibernation and wakes it at the next start, with the small window it had before. That happened to an owner
  in [issue #7](../../issues/7).
- **Sleep:** the card forgets the big window then, and the screen can stay black until you switch the PC off. From
  1.9.1 on there is a fix for RTX 20 and GTX 16 cards, but so far only our own PC has tried it. Before you know
  that yours can sleep, set sleep to *Never* in Windows' power settings, as many PCs go to sleep by themselves. The
  screen can still turn off. [More about sleep](#sleep).
- **Laptops:** it works on the first ones, but Windows can end in a blue screen there. See [Laptops](#laptops)
  first.

<details>
<summary><b>Online games with anti-cheat, and Linux</b></summary>

- **Online games and anti-cheat:** the program never touches a game. It reads and writes no game's
  files or memory, installs no driver, and nothing of it is left running once Windows has started.
  We looked for reports in December 2026 and found nobody who was banned because of a tool like this one,
  but nobody can promise that it never happens.
  [Scorpion's Rebar Games](#choose-your-games) is a separate Windows program that runs only while you
  have it open. It changes NVIDIA's own settings, and does not touch the games either.
  Some anti-cheat programs want Secure Boot on: for those games, use the
  [Secure Boot stick](#with-secure-boot-on). Not every game has been tried yet:
  [tell us](../../issues/new/choose) if one does not start.
- **Some anti-cheat programs also check what was started before Windows,** with the PC's TPM. FACEIT says that
  [a self-signed boot program makes this check fail](https://support.faceit.com/hc/en-us/articles/20669555338268-TPM-attestation-failed),
  and our stick is signed with our own key. So we expect that it doesn't let you play after a start from the
  stick, not even from the Secure Boot one. On their page that is an error message, not a ban. A few new shooters
  check the start in a similar way. For such a game, start without the stick: pick *Windows Boot Manager* in the boot menu.
- **Linux** starts through its own shim and GRUB, as always. Secure Boot can stay on with the
  [Secure Boot stick](#with-secure-boot-on), for Linux that starts through shim, as most do; with
  the plain stick it has to be off. A Linux live stick works as well: plug it in beside this
  program's stick, and pick Linux from the list. The screen may stay dark until Linux's own graphics
  driver has started.

</details>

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
   [the setting AMD's driver needs](#amd-cards). Click **Yes**. On a laptop with an NVIDIA card it asks,
   from 1.9.1 on, whether to [keep the card awake](#laptops).

**A USB stick is erased completely.** The setup shows what is on it, and asks once more before that.

<details>
<summary><b>Where it can go: a USB stick, or a partition of your drive</b></summary>

| You can pick | What happens to it |
|---|---|
| A USB stick | **Everything on it is erased.** It shows the stick's name, its size and what is on it, and asks once more |
| A partition that is empty | Used as it is, or formatted as FAT32 first |
| *Make a new partition* | 512 MB from unused space, or from a drive's free space: that drive keeps its files |
| A stick or partition this program is on already | Only the program's files are replaced |

It never offers a partition with files on it, the one Windows runs from, or a USB hard drive. Not
every BIOS can start from a partition, so a stick is the surest way. Before a new partition is made,
have a copy of the files you cannot lose, as before any change to a drive.

</details>

> **The setup is new:** the first person to tell us made a new partition on an SSD with it, then a stick,
> and [both worked](../../issues/3). Please [tell us](../../issues/new/choose) how it went on yours, also if
> it worked.

Then go on with step 2 of [Use it](#use-it). The window for your games is on the stick as well.

### On Linux

The setup is a Windows program, so on Linux you make the stick by hand. It takes a few minutes:

1. Format a USB stick as FAT32, for example with GNOME Disks or KDE Partition Manager. **That erases everything on it.**
2. Download `Scorpions-Rebar-<version>.zip` from [Releases](../../releases), or the `-Secure-Boot` zip if Secure Boot
   is on, and unpack it onto the stick. The folder `EFI` has to be at the top of the stick, not inside another folder.
3. Go on with step 2 of [Use it](#use-it).

For a newer version, copy the new files over the old ones.

- **Where it works so far:** a laptop with Nobara and a GTX 1660 Ti ([issue #11](../../issues/11)), and a desktop PC with
  Void Linux and an RTX 2060 ([issue #31](../../issues/31)). CachyOS runs with an RTX 2060 Super, with Secure Boot on
  ([issue #21](../../issues/21)), with an RX 6600 ([issue #28](../../issues/28)) and with an RX 5500 XT
  ([issue #40](../../issues/40)).
- **Is your Linux not in the list?** The program shows every system that the BIOS has an entry for. Some boards forget
  their entries. Then it looks for the start files itself: those of shim, GRUB and systemd-boot, and from
  [1.9.5](../../releases/tag/v1.9.5) on also those of Limine (CachyOS, Omarchy), SteamOS, rEFInd and ZFSBootMenu.
- **Without Above 4G Decoding,** Linux gets the big window from 1.9.5 on, with AMD and NVIDIA
  cards: [see here](#boards-without-above-4g-decoding).
- **Windows beside Linux:** pick Windows in this program's menu, not in the one of GRUB or Limine. Otherwise Windows
  starts without our fix for sleep.
- **No sleep** in Linux with the big window: our fix for that is for Windows only.

### Newer versions

From version 1.9.0 on, the setup and the Games program look for a newer version when you open them. If
there is one, they ask. **Yes** gets it, puts it in the old one's place and opens it. After a **No**, an
*Update* button stays in the window. Versions up to 1.8.0 cannot do this: get the new one here once.

<details>
<summary><b>What it does with your stick, and what goes out</b></summary>

- **Your stick:** a newer setup brings the newest start program (the UEFI files) with it. Open it with
  the stick plugged in: if an older version is on the stick, the setup offers to put the newer files on
  it. Nothing is erased.
- **Only what this project signed:** a new version is taken only if its list is signed with the
  project's key and the file is exactly the one in that list. Anything else is refused, and the old
  program stays.
- **What goes out:** they fetch a small list from this page, as a browser would. GitHub sees your
  internet address, as with every download; nothing about you, your PC or your games is sent. If you do
  not want that, put an empty file named `no-updates.txt` into `C:\ProgramData\Scorpions Rebar`.

</details>

## Use it

1. Made the stick with [the setup](#the-easy-way-the-setup)? Go on with step 2. By hand: download
   `Scorpions-Rebar-<version>.zip` from [Releases](../../releases) and unpack it onto
   an empty USB stick, so that the stick holds `EFI\BOOT\BOOTX64.EFI`. (Secure Boot on? Take the
   `-Secure-Boot` zip instead: see [With Secure Boot on](#with-secure-boot-on).)
2. Restart, and open the one-time boot menu (F12 on Gigabyte, F8 on ASUS, F11 on MSI and ASRock;
   laptops differ: ASUS laptops use Esc). Pick the stick's `UEFI:` entry.
3. Press a key:

   | Key | What it does |
   |---|---|
   | **Enter** (or wait 10 seconds; on a laptop it waits for your key from 1.9.1 on) | Windows or Linux with the big window |
   | **N** | Windows or Linux as always |
   | **R** | Only a report about your PC; changes nothing |

   With more than one system on the PC (Windows and Linux, say), it asks next which one: press its
   number. Without a key, the first after 15 seconds: usually the one your PC starts by itself.
4. The screen can stay dark for a minute or two. If nothing comes after 5 minutes, hold the power
   button, take the stick out and start the PC as always.
5. In Windows, open `Scorpions-Rebar-Games.exe` on the stick. With an NVIDIA card, click **Turn on for
   all my games**: NVIDIA's driver leaves most games out otherwise. See
   [Choose your games](#choose-your-games). With an AMD card, it says whether AMD's driver uses the
   window: see [With an AMD card](#with-an-amd-card).

Is it on? On Windows, `nvidia-smi -q -d MEMORY` in a command window shows under *BAR1 Memory Usage*
a *Total* as big as the card's memory or bigger (256 MiB without it). On Linux, the check that counts
is `lspci -vv -d 10de: | grep "Region 1"` in a terminal: it shows the card's window as *size=4G*,
*size=8G* or more (*size=256M* without it). There, `nvidia-smi` can show the size the card offers
rather than the one it has.

### Start with it every time

Has it worked a few times from the boot menu? Then you don't have to see it any more. There are two ways:

- **With the setup** (new in 1.9.1; so far it has worked on two PCs, our own and [one without Above 4G Decoding](../../issues/12)): start with the big window, open the
  setup in Windows and click **Try it**. Restart, and the next start goes through the program by itself, once, with
  its menu and the 10 seconds. Did it work? Then open the setup again and click **Every time**. From then on the PC
  goes straight to Windows with the big window: no menu, no waiting. **Take it out** ends it again. Is the program on
  more than one stick or partition? Up to 1.9.2, *Try it* only works with one. From
  1.9.3 on, it uses the one you pick in the list.
- **In the BIOS setup:** put the stick's or the partition's `UEFI:` line first in the boot order. The menu then comes
  at every start and goes on after 10 seconds. **Enter** skips the wait.

On an MSI Z97 Gaming 5, the BIOS moves Windows back to the top at every start, so *Every time* doesn't last there
([issue #38](../../issues/38)). If that happens on your PC, put the stick's `UEFI:` line first in the BIOS setup instead.

With *Every time*, you can still choose. Hold a key while the PC starts:

| Key | What it does |
|---|---|
| **N** | Windows as always |
| the space bar, or any other key | The menu |

And you hear what came of it, if your PC has a speaker on its board (many don't: a small one for the board's
*SPEAKER* pins is enough). The try beeps too:

| Beep | What it means |
|---|---|
| **One** | The big window is open, and Windows starts |
| **Two short** | It did not open. Windows starts as always, or the PC restarts first |

In Windows, `Scorpions-Rebar-Games.exe` says it too: if the window is not open, it shows what came of the last start
and why. The whole report is `scorpions-rebar.txt` on the stick or partition.

Not every BIOS can start from a partition: then use a stick and leave it in. On a laptop, read [Laptops](#laptops)
first: from 1.9.1 on, the program waits for your key there. *Try it* and *Every time* are there on laptops too
from 1.9.3 on.

<details>
<summary><b>What the setup changes, and what keeps it from going wrong</b></summary>

Your board keeps a list of what it can start. Windows and Linux add themselves to it when you install them, and
the setup adds Scorpion's Rebar in the same way. That is one entry (`Boot####`), its place in the order
(`BootOrder`), and for the try a note for the next start alone (`BootNext`). The BIOS itself is not touched. Unlike
the big window, this stays after a restart, until you take it out, and it is only there if you ask for it.

- **First one try.** The board forgets that note as soon as it starts. If Windows does not come up, hold the power
  button and switch the PC on again: it starts as always. *Every time* is only there after a try that worked. Did
  you restart before you clicked it? Then the setup offers another try, without the boot menu.
- **Only where it can work.** For the first try, the big window has to be open right now, and the stick has to have
  the setup's own files, in the version that fits your Secure Boot. Windows' *Fast Startup* has to be off, as nobody
  has tried that with the big window yet. The setup says what is missing, and how to turn *Fast Startup* off.
- **Nobody else's entry is changed or removed.** Windows stays right behind. The setup reads back everything it
  writes, and puts the old list back if anything is off.
- **A start that hangs does not come again and again.** Did Windows not come up? Switch the PC off and on again. If
  that is less than 10 minutes after the last start with the big window, the menu comes back for once: press **N**
  there. Without a key it tries the big window once more, as it may only have been a quick restart. After that, the
  program starts Windows as always by itself. During the try it does so right away. It also does that after a start
  where the window could not be opened, until you press a key there.
- **The menu comes back where it is needed:** with two systems on the PC, and when there is something to tell you.
- **Windows' own list stays.** If you have to pick between two Windows at every start, that still comes, as it is
  Windows' own. Is one of them long gone? Then take it off the list: `msconfig`, *Boot*.
- **Without the stick,** the PC starts Windows directly.
- **Something else is first again,** as after a big update of Windows? Open the setup: it says so, and puts it
  first again if you want. Some BIOSes drop the entry while the stick is out: then begin with *Try it* again.
- **BitLocker:** have your recovery key ready, Windows may ask for it.
- **On a laptop** there is [more to it](#laptops).
- **Windows installed the old way:** the setup can only do this while Windows was started through the stick.

If you put it first in the BIOS setup yourself, the program cannot know that the PC started by itself. If it can't
open the window, it waits for your key at the next start. If Windows itself doesn't come up, press **N** next time.

</details>

### Sleep

In sleep the card has no power and forgets the size of its window, but Windows still counts on the big one. Our own
PC woke up with a black screen, and only switching it off helped. What you can do depends on your card:

- **RTX 20 and GTX 16:** from 1.9.1 on, Windows can set the card up again when the PC wakes. **It has
  worked on our own PC,** three times out of three. The longest sleep was about two minutes.
- **Does it fit your board?** Of the desktop boards we could look up, it fits nearly all for Intel's processors and
  most for AMD's. Most of Intel's and some of AMD's need another way than our own PC, as the board has an entry of its
  own for the card. **Two PCs have slept and woken up that way so far.** An ASUS PRIME
  B460M-A with an RTX 2080 Super did it with 1.9.4 just as it is, and still had its 8 GB after that. Later it woke up
  after about an hour too ([issue #22](../../issues/22)). The other one, twice, the longer time for four minutes, is a Gigabyte
  B460M DS3H V2 with a GTX 1660 Super ([issue #32](../../issues/32)). Its owner had to change our program for it, as it was too
  careful with that board. From 1.9.3 on, there is a fix of our own for that. With it, the same PC slept for a
  whole night, almost 11 hours, and still had its 8 GB. The setup still asks you first on such a board, and with **No** all stays as it was. If you
  click **Yes**, you would be one of the first, and we would love to hear from you.
- **What about yours?** Put the files on the stick with the setup, on the PC that has the card in it: the setup notes
  what your board calls the slot. A stick made by hand does not have that note. Start with the big window and open
  `Scorpions-Rebar-Games.exe`. It says *The PC can sleep*, *Sleep should work, but nobody has tried it with a board
  like this*, or *Do not let the PC sleep now*. If it says nothing about sleep, don't. Save everything before the first
  time, and please [tell us](../../issues/new/choose) how it went.
- **RTX 30 and RX 6000:** they mostly wake up fine, as
  [ReBarUEFI's users report](https://github.com/xCuri0/ReBarUEFI/issues/11) who got the big window with a modified
  BIOS. Nobody has tried it with this program, so save everything before the first time. The same goes for all other
  cards, of which we know less.
- **Laptops:** [no sleep](#laptops) with the big window.
- **Hibernation** has not been tried yet.

<details>
<summary><b>How the fix works, and how to leave it out</b></summary>

Before it starts Windows, the program hands it a small table of about 330 bytes, in the PC's memory alone, in the
way a BIOS does (ACPI). A restart forgets it. Windows runs it when the card gets its power back: it waits until the
card answers, looks at the size of its window, and sets it again if it is wrong. That comes before Windows gives the
card its addresses back and before NVIDIA's driver uses it.

A table with a wrong name in it could keep Windows from starting. So there is only one where everything fits: the
setup's note (`scorpions-rebar-sleep.txt`, beside the program) has to be for this card in this slot, and the board's own
tables have to know the slot by that name. Where the board has an entry of its own for the card, the table adds to
that one, but only if the board does nothing about the card's power there itself. (From 1.9.3 on, what a board does for a
card in another slot does not count.) If anything is in doubt, the start goes on without the table. The report says why, under *Sleep*.

**To leave it out,** delete `scorpions-rebar-sleep.txt` from the stick or partition. The setup writes it again when it
puts files there.

</details>

## AMD cards

> **Works on six real cards so far: an RX 6750 GRE 12 GB** ([issue #4](../../issues/4)), **an RX 560 4 GB and an RX 6600M**
> ([issue #10](../../issues/10)), **an RX 6600** ([issue #28](../../issues/28)), **an RX 470 4 GB** ([issue #38](../../issues/38)) **and an RX 5500 XT 8 GB** ([issue #40](../../issues/40)). The others are not tried yet: press **R**
> first, that report changes nothing.
> Please [send it to us](../../issues/new/choose), and tell us how it went.

<details>
<summary><b>What to know about each series, and how to see that it is on</b></summary>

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
- **A window smaller than the card's memory** can make games slower instead of faster: an owner of an RX 470
  [measured that](https://github.com/xCuri0/ReBarUEFI/issues/260) with 1 GB. From 1.9.1 on, the program says so
  when it happens. Compare, and press **N** if your games run slower.
- **Linux:** AMD's own driver can open the window by itself on many boards. Look before you use this.
- **Scorpion's Rebar Games** knows AMD's cards from 1.7.0 on: see [With an AMD card](#with-an-amd-card).

Is it on? *GPU-Z* shows the window's size under *Advanced*, *Resizable BAR*. That size is what counts:
on the older cards *GPU-Z* or *AMD Software* may call it off or not supported all the same. On Linux,
`lspci -vv -d 1002: | grep "Region 0"` shows *size=8G* or so (*size=256M* without it). Do not expect
much on the older cards: ReBarLab measured 1.5 to 2.6% on its RX 570, too little to be sure of.

</details>

### AMD's setting

The setup sets three values to 1 for your card in Windows' registry, the ones
[ReBarUEFI's users found](https://github.com/xCuri0/ReBarUEFI/wiki/Common-issues-(and-fixes)#how-do-i-enable-resizable-bar-on-unsupported-amd-gpus-):
`KMD_RebarControlMode`, `KMD_RebarControlSupport` and `KMD_EnableReBarForLegacyASIC`. No file is changed,
and nothing in the BIOS or on the card.

<details>
<summary><b>How it finds the card, how to undo it, and what if there is trouble</b></summary>

- **It finds the right place itself.** Windows has a numbered key for every graphics card, also for one
  that is long gone, so the often copied `0000` can be the wrong one. The setup asks Windows which key is
  your card's, and checks that it is.
- **Off again:** start the setup and click **Turn it off**. It noted what was there before, and puts
  that back. The window for the games has the same switch from 1.7.0 on.
- **After a new AMD driver,** look in either of them whether it is still on.
- **Trouble in Windows afterwards?** Start without the stick, then click **Turn it off**. If the screen
  stays dark even so, do it in Windows' safe mode.
- AMD does not support this on these cards, and it has not been tried on a real one with this setup yet:
  please [tell us](../../issues/new/choose) how it went.

</details>

## GTX 10 and Titan V

> **This is new in 1.9.3. It works on six kinds of cards so far. On a
> GTX 1080 Ti,** in Windows 11 with NVIDIA's driver 582.78: 16 GB instead of 256 MB, and the driver uses nearly all of it
> ([issue #27](../../issues/27)). As far as we know, it is the first GTX 10 that runs Windows with the big window.
> **On a Titan Xp,** in Windows 11 with the same driver: 16 GB too, and nearly all of it in use ([issue #43](../../issues/43)).
> **On a GTX 1080,** in Windows 11 with driver 582.53: 8 GB ([issue #64](../../issues/64)).
> **On a GTX 1070,** in Windows 10 with driver 582.78: 8 GB ([issue #44](../../issues/44)).
> **On a GTX 1060 6 GB,** in Windows 10 with driver 576.80 and in Windows 11 with 582.78: 8 GB
> ([issue #41](../../issues/41), [issue #62](../../issues/62)).
> **On a GTX 1050 Ti,** in Windows 10 with driver 581.80: 4 GB ([issue #68](../../issues/68)). The other
> cards are not confirmed yet, so please [tell us](../../issues/new/choose) how it went, also if it stops. If Windows crashes
> or stays dark, hold the power button, take the stick out and start again: then all is as before.

<details>
<summary><b>What to know before you try it</b></summary>

- **Why it works now.** These cards have no Resizable BAR. The registers people changed before only made the card
  *say* it had a big window. It still answered 256 MB of it, and NVIDIA's Windows driver crashed. In December 2026
  [Carl-Llewellyn](https://github.com/Carl-Llewellyn/1080ti-resizableBAR) found the register that sets the real
  size, and opened 16 GB on a GTX 1080 Ti on Linux, with NVIDIA's normal driver.
- **What this program does.** It sets that register too, and then checks that the card really answers far behind the
  first 256 MB. If it doesn't, everything is put back, and the screen says so. It also looks first if the
  register says what it should on your card. If not, it changes nothing.
- **Errors in the report are normal.** On the 1080 Ti from 4 GB on, on the Titan Xp from 8 GB on, and on the 1080, the 1070 and the 1060 from 512 MB on, the card answers with an error of its own memory
  (`0xbad0ac...`) as long as NVIDIA's driver isn't running. Windows works there all the same.
- **Which cards.** These are known to do it: GTX 1080 Ti, Titan Xp, GTX 1080, GTX 1070, GTX 1060 6 GB and GTX 1050 Ti in Windows, and Carl-Llewellyn's
  GTX 1080 Ti on Linux. That the other GTX 10 cards and the Titan V have it is our guess.
- **It waits for a key.** On these cards the big window never comes by itself from the stick: you read a warning and
  press Enter.
- **No sleep.** The card forgets the window in sleep, and there is no fix for these cards yet. Set sleep to *Never* in
  Windows' power settings before you try it.
- **Faster games?** On the 1080 Ti in one of three, yes: 80 fps instead of 70. The other two had 190 instead of 183, and 52
  instead of 53. That's one run each, so the small differences can be luck. On the Titan Xp the average
  stayed the same in four games, but one of them had fewer dips: its slowest 1% went from 61 to about 70 fps, measured once. *GPU-Z* says *Unsupported GPU* on these cards,
  also when the window is open: its size is what counts.

</details>

## Boards without Above 4G Decoding

> **This is new in 1.9.3 for Windows, and in [1.9.5](../../releases/tag/v1.9.5) for Linux too.** It works on
> 15 real PCs so far, eleven with Intel processors and four with a Ryzen, one of them a laptop (the box below lists them). The first was a Gigabyte Z97M-DS3H that has no
> such setting at all: its RTX 3060 got the full 16 GB ([issue #12](../../issues/12)). **With Linux it works on four of them so far,** with
> an RX 6600 ([issue #28](../../issues/28)), an RTX 2060 Super ([issue #21](../../issues/21)), an RX 5500 XT ([issue #40](../../issues/40)) and an RX 7600 ([issue #45](../../issues/45)). 1.9.3 and 1.9.4 start Linux
> with the small window there, as always. If Windows crashes or restarts by itself, hold the power
> button, take the stick out and start again: then all is as before. Please
> [tell us](../../issues/new/choose) how it went, also if it didn't work.

<details>
<summary><b>What to know before you try it</b></summary>

- **Look in the BIOS setup first.** If there is a setting named *Above 4G Decoding*, turn it on: that is the better
  way, and mostly none of this is needed then. On some boards it only shows with CSM off. Is it on, and the program
  still says *nothing lies above 4 GB*? Then this is for you too.
- **Why it is needed.** The big window only fits above 4 GB. Windows gives a card a place there only if the board's
  own tables (ACPI) offer one, and without that setting they offer nothing.
- **What this program does.** Before Windows starts, it changes one name of four letters in the board's table, in the
  PC's memory alone, and adds a small table that offers the place of the window too. Nothing is flashed, and a restart
  forgets both. [Xelafic did this by hand](https://github.com/xCuri0/ReBarUEFI/discussions/118) on an Intel X99 board
  in 2024, and Windows showed the big window.
- **Where it works so far:**

  | Board | Processor | Card | Window |
  |---|---|---|---|
  | Gigabyte Z97M-DS3H | Core i5-4690K | RTX 3060 12 GB | 16 GB ([issue #12](../../issues/12)) |
  | ASUS Z97-P, setting on | Core i7-4790K | RTX 2070 Super | 8 GB ([issue #14](../../issues/14)) |
  | ASUS Z97-K, setting on | not told | RTX 2070 | 8 GB ([issue #24](../../issues/24)) |
  | Gigabyte GA-B250M-D3H | Core i5-9500 | RTX 2060 Super | 8 GB ([issue #21](../../issues/21)) |
  | Gigabyte GA-B75M-D3H | Core i3-3220 | RX 560, RX 6600M | 2 GB, 8 GB ([issue #10](../../issues/10)) |
  | HP 805F | Core i7-6700 | RX 6600 | 8 GB ([issue #28](../../issues/28)) |
  | ASUS D820MT | Core i5-6500 | GTX 1060 6 GB | 8 GB ([issue #41](../../issues/41)) |
  | ASUS ROG Maximus V Gene | Core i7-3770K | GTX 1070 | 8 GB ([issue #44](../../issues/44)) |
  | MSI Z97 Gaming 5 | not told | RX 470 4 GB | 2 GB ([issue #38](../../issues/38)) |
  | Medion P2A4-EM, from 1.9.6 on | Ryzen 5 1600 | RX 5500 XT | 8 GB, in Linux ([issue #40](../../issues/40)) |
  | HP 870E, from 1.9.7 on | Ryzen 5 5600G | RX 7600 | 8 GB ([issue #45](../../issues/45)) |
  | ASUS H81M-D | not told | RTX 5060 Ti 16 GB | 16 GB ([issue #53](../../issues/53)) |
  | Acer Predator PO3-600 | Core i7-8700 | GTX 1060 6 GB | 8 GB ([issue #62](../../issues/62)) |
  | Gigabyte AB350N-Gaming WIFI, from 1.9.7 on | Ryzen 5 1600 AF | GTX 1660 Super | 8 GB ([issue #54](../../issues/54)) |
  | HP 15-ec2021ax, a laptop, from 1.9.7 on | Ryzen 5 4600H | GTX 1650 | 4 GB ([issue #51](../../issues/51)) |

  On the two ASUS boards the setting is on, but the BIOS puts nothing above 4 GB all the same.
- **Linux:** on the HP 805F with its RX 6600, CachyOS runs with the 8 GB and has been stable so far, as its owner says. GRUB's
  menu was there, but could not be seen, so they picked CachyOS blind. From 1.9.5 on it shows up. On the GA-B250M-D3H with its RTX 2060 Super the window
  opened, but then the screen froze, also with the board's hidden setting on. It was the start menu, Limine: from
  12.4 on it asks the BIOS to start every USB controller that nobody uses, and the one on the card had just moved.
  [1.9.5](../../releases/tag/v1.9.5) keeps that from happening: Limine's menu comes
  up there now, and CachyOS runs with the 8 GB, with the hidden setting on or off ([issue #21](../../issues/21)). It also
  opens the window for Linux with AMD and NVIDIA cards, and draws GRUB's menu
  where the card's memory is now, so that it can be seen. With Intel Arc,
  and in 1.9.3 and 1.9.4 with every card, the program opens no window there when you pick Linux, and says so.
  On boards that have room above 4 GB, Linux gets the window as before.
- **Some boards count everything up there as cached.** Then the processor could answer from its own cache instead of the
  card, and the program could not tell if the card is really there. The first one we saw is the
  GA-B250M-D3H. So the program asks the BIOS to keep the cache out, with the same call the BIOS makes
  for a card up there when Above 4G Decoding is on. That sets registers in every core of the processor, which stay so while
  Windows runs, until the next restart. The program checks them all, and if they are not right, it stops before the window
  and puts everything back. It works on that board, on the HP 805F, on the ASUS D820MT and on the Acer PO3-600.
- **Which boards.** We looked at the tables of 74 real desktop boards, and it fits 65 of them. Laptops can try it from
  [1.9.7](../../releases/tag/v1.9.7) on: it fits 184 of 190 we looked at. It works on the first real one, an HP 15-ec2021ax with a
  GTX 1650 and a Ryzen 5 4600H ([issue #51](../../issues/51)). It does not
  fit most boards for Intel's X processors (X99, X299) and AMD's Threadripper. On an AMD board the processor also has
  to pass these addresses on to the card without the setting. The program reads that from the processor. On the first
  such board it works from 1.9.6 on, with a Ryzen 5 1600 and Linux ([issue #40](../../issues/40)). The second one, a Ryzen 5 5600G, runs Windows 11 and Linux
  from 1.9.7 on, which can also use a place that the BIOS left out of its own list ([issue #45](../../issues/45)). The same
  works on a third one, a Ryzen 5 1600 AF, in Windows 11 ([issue #54](../../issues/54)).
  1.9.6 can also read it from Zen 4 and Zen 5 (AM5), but that has only been tried in simulation. Where something does not fit, the
  program changes nothing and says why: either *its processor passes nothing above 4 GB on to the card*, or
  *this program does not know this board well enough yet*. Then please send the report: it has what we need to teach it.
- **It waits for a key.** From the stick the big window never comes by itself on such a PC: you read a warning and
  press Enter. Has it worked a few times? [Start with it every time](#start-with-it-every-time) is there on such a PC
  too, and it works on the first one, the Z97M-DS3H above: straight to Windows with 16 GB, without a key.
- **Online games.** We looked for reports about changed tables in December 2026. We found nobody who was banned for
  one, but also nobody who says that it works, and no maker of an anti-cheat program who says anything about it. If you
  play such games and don't want to be the first to find out, leave this alone. Some check what was started before
  Windows too: [see here](#before-you-start).
- **No sleep.** Nobody has tried that here either. Set sleep to *Never* in Windows' power settings before you try it.

</details>

## Intel Arc cards

> **Nobody has tried it on a real one yet.** From 1.9.1 on, the program knows the Arc A310, A380, A580, A750, A770,
> B570 and B580. We have no Arc card, so it has only been tried on a simulated one. Press **R** first: that report
> changes nothing. Please [send it to us](../../issues/new/choose), and tell us how it went.

<details>
<summary><b>What to know before you try it</b></summary>

- **It should be worth it more than on other cards.** Intel says that Resizable BAR
  [must be on for the best speed](https://www.intel.com/content/www/us/en/support/articles/000091128.html) with Arc
  cards. Many owners got it on old boards [with a modified BIOS](https://github.com/xCuri0/ReBarUEFI/issues/275),
  so the cards and Intel's Windows driver can do it.
- **All or nothing.** A window smaller than the card's memory is no good here: Intel's driver
  [left it unused on an A380](https://github.com/xCuri0/ReBarUEFI/issues/11#issuecomment-1381224672), and with 1 GB
  on an A750 some games [showed a garbled picture](https://github.com/xCuri0/ReBarUEFI/issues/11#issuecomment-1560088931).
  So if the board has no room for all of it, the program says so and changes nothing. That can happen with the
  16 GB of an A770, B570 or B580 on old boards whose processor reaches only 64 GB of addresses.
- **Nothing to turn on in Windows.** Is it on? *GPU-Z* shows the window's size under *Advanced*, *Resizable BAR*,
  and the window for your games shows it too.
- **One server kept restarting.** A Dell T430 with an A750 switched itself off and on under heavy load, with the
  window opened by [another tool, on Linux](https://github.com/RodBurlamaqui/Intel-ARC-Rebar/issues/28). Nobody
  found out why. So save your work first, and try it with something you can lose.
- **No picture, or Windows doesn't see the card?** Some boards need *Primary Graphics Adapter* (or *Primary
  Display*) set to *PCI Express* in the BIOS setup.
- On **Linux**, look at [arc-rebar](https://github.com/RodBurlamaqui/Intel-ARC-Rebar) too: it does this from
  inside Linux, and has been used on real Arc cards.

</details>

## Laptops

> **It works on a first real laptop,** a Razer Blade 15 with an RTX 2060 ([issue #6](../../issues/6)): 8 GB instead
> of 256 MB, and still there after three and a half hours, with the charger plugged in. Only a few laptops have tried it so far, so press
> **R** first on yours: that report changes nothing. Please [send it to us](../../issues/new/choose). What the
> program does below is new in 1.9.1: 1.9.0 does not have it. On a second laptop, a Lenovo Legion 5 with a GTX 1660 Ti,
> it works with Linux ([issue #11](../../issues/11)). *Keep it awake* is for Windows only. A third one, an HP OMEN 17
> with an RTX 2070, has its 8 GB in Windows 11 too ([discussion #8](../../discussions/8)), and so has a fourth, an MSI
> GS65 Stealth with an RTX 2060 ([issue #18](../../issues/18)), and a fifth, with a GTX 1650, has its 4 GB in
> Windows 10 ([issue #26](../../issues/26)). Two more with a GTX 1650 work too, an HP 15-ec2021ax
> ([issue #51](../../issues/51)) and an MSI GF63 Thin ([issue #63](../../issues/63)).

The big window itself works on several laptops with RTX 20 and GTX 16 cards, among them one with an RTX 2060:
people [opened it there](https://github.com/terminatorul/NvStrapsReBar/issues/1) with a modified BIOS. But some
of them got **blue screens** (*video memory management internal*, *video scheduler internal error*). To save
power, Windows switches a laptop's graphics card off when nothing uses it, and it seems that the card then
forgets the big window while Windows still counts on it.

<details>
<summary><b>The way around it: keep the card awake</b></summary>

**The way around it** is to keep the card awake. Windows only switches the card off when all of its parts
sleep, and NVIDIA's sound driver lets the card's sound part sleep after 4 seconds. Without that time it stays
awake, and the card with it. [Three](https://github.com/terminatorul/NvStrapsReBar/issues/82)
[people](https://github.com/terminatorul/NvStrapsReBar/issues/69) say that this ended their blue screens.

- **From 1.9.1 on, the setup does it for you:** on a laptop with an NVIDIA card it asks, or click
  **Keep it awake**. It sets `ConservationIdleTime` and `PerformanceIdleTime` of NVIDIA's sound driver in
  Windows' registry, and nothing else: to 0, which is never, or to a week with version 1.4.6 of that driver and
  newer, as those [are said to ignore the 0](https://github.com/Pieloth/Asus-G713PV-fix-media-powersettings/releases/tag/v1.17.0).
  It counts from the next restart. On the Razer above, with version 1.4.6.6, the week kept the card awake.
- **Open the setup again after that restart, before you use the big window:** it asks Windows whether the
  card's sound part is really awake, and says so if your driver lets it sleep all the same. For that first
  time, press **N** on the stick.
- **Off again:** click **Let it sleep**. The setup noted what was there before, and puts that back.
- **It costs battery:** one user saw the card take up to 15 watts.
- **After a new NVIDIA driver,** look in the setup whether it is still on.
- **NVIDIA's sound driver is not installed?** It can be left out when NVIDIA's driver is installed, and Windows
  uses one of its own for the card's sound part then. 1.9.1 does not offer *Keep it awake* there. From 1.9.2 on, the
  setup sets the same two values of Windows' own driver to 0, which
  [turns the timer off](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/audio-device-class-inactivity-timer-implementation).
  **Nobody has tried that on a real laptop yet.** If the setup says after the restart that the card sleeps all the
  same: start NVIDIA's installer, choose *Custom*, tick *HD Audio Driver*, and click **Keep it awake** again.
- **No *Keep it awake* there at all?** Some laptops hide the card's sound part. Then a blue screen stays possible,
  and it is better to press **N**. The owner of an MSI GF63 Thin had a blue screen (*VIDEO_TDR_FAILURE*) 10 seconds
  after the desktop came up. They changed *Primary Display* from *SG* to *PEG* in the BIOS setup, and it stopped
  ([issue #63](../../issues/63)). Only do that if your BIOS setup shows this setting by itself, and remember how it was.

</details>

**Do not let the laptop sleep** while the window is open, and leave the lid open. Shut it down instead, with
**Shift** held while you click *Shut down*. The switch does not help there, as sleep turns every part off.

<details>
<summary><b>Start with it every time, on a laptop too</b></summary>

> **It works on the first real laptop,** an HP 15-ec2021ax with a GTX 1650, from a small partition and without a stick
> ([issue #51](../../issues/51)). Its screen is broken and an external monitor is connected all the time, so we do not
> know yet how it goes on a laptop without one.

It works [as on a desktop PC](#start-with-it-every-time): no menu, straight to Windows with the big window, and **N**
held for Windows as always. But then nobody is there to read a warning, so the setup only offers it when all of this
is true, and says what is missing:

- **The card stays awake.** Windows has to say so right now, with the big window open. So it is not for laptops with an
  AMD card, or where there is no *Keep it awake*.
- **Sleep is off:** by itself after a while, when you close the lid, and with the power or sleep button. The setup
  only looks at Windows' settings, and tells you where to change them. Pick *Shut down* for the lid if you carry the
  laptop around: with *Do nothing* it stays on in the bag and gets hot.
- ***Fast Startup* is off,** as on every PC.

**If Windows crashes** and the laptop starts again less than 10 minutes after the last start, it goes to Windows
as always by itself. That also happens after a quick restart where nothing was wrong: press **Enter** in the menu
then. A crash later than that is not noticed, so hold **N** at the next start. After a new NVIDIA driver, look in the
setup whether the card still stays awake.

</details>

**No Above 4G Decoding in the BIOS setup?** Many laptops do not have it. Press **R** then: the report says
whether the big window is possible. 1.9.6 always says no to a laptop where *nothing lies above 4 GB*. From
[1.9.7](../../releases/tag/v1.9.7) on, it uses the
[way for boards without the setting](#boards-without-above-4g-decoding) there too. By the tables of 190 real laptops it fits nearly
all of them. **It works on the first real one,** an HP 15-ec2021ax with a GTX 1650: 4 GB in Windows 11
([issue #51](../../issues/51)). Please do
not use tools that change hidden BIOS settings: one owner's laptop [no longer works](https://github.com/terminatorul/NvStrapsReBar/issues/79) after a wrong one.

**Laptops with an AMD card** have not been tried at all. Windows switches those cards off too, *Keep it awake*
is only for NVIDIA's, and we do not know yet whether an AMD card keeps the big window then. Some have it from
the maker already: then the program says *Resizable BAR is on already*, and you do not need it.

A blue screen loses what you have not saved, so save your work often. A restart without the stick ends it: the
window is gone then, and the PC is as before.

## Windows installed the old way

If `msinfo32` says *BIOS Mode: Legacy*, Windows was installed the old way (on an MBR disk). Most
boards from about 2012 on can still start it the new way, through UEFI: their BIOS setup has a
*CSM* setting, or a choice of *UEFI and Legacy*. Windows only needs its new-way start files, and
those can go on the stick. Our own test PC starts like this, from a small FAT32 partition on its
drive instead of a stick.

[The setup](#the-easy-way-the-setup) does steps 1 to 3 for you. By hand:

<details>
<summary><b>The four steps</b></summary>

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

</details>

With BitLocker on, Windows will most likely ask for the recovery key the first time it starts this
way. If you move or resize Windows' partition later, run the command again. Without the stick the
PC starts the old way, as before.

<details>
<summary><b>The old way with Secure Boot on</b></summary>

The same works with the [Secure Boot stick](#with-secure-boot-on), and
Windows still does not have to be installed again. Run the command, unpack the Secure Boot zip
instead, then in the BIOS setup turn *CSM* off and *Secure Boot* on. If the Secure Boot page then
says *Not Active* or *Setup*, its keys are missing: pick *Restore Factory Keys* (or *Install default
keys*). With CSM off the PC can no longer start Windows the old way, only through the stick: to go
back, turn Secure Boot off and CSM on again. Our own test PC starts like this.

</details>

## With Secure Boot on

For PCs that keep **Secure Boot on** there is a second zip,
`Scorpions-Rebar-<version>-Secure-Boot.zip`. It starts through *shim*, the loader Linux uses, which
Microsoft has signed: Fedora's, unchanged. shim starts only programs whose key you have approved, so
the first time you approve this project's key, once.

> **Works on our own test PC** (Gigabyte B450M DS3H, RTX 2060 6 GB, Windows installed the old way):
> with Secure Boot on, the window was 8192 MB in Windows. The same was
> reported from three Intel PCs, with an RTX 2070 ([issue #2](../../issues/2)), an RTX 2080 Super
> ([issue #3](../../issues/3)) and an RTX 2080 Ti ([issue #5](../../issues/5)). Linux with Secure
> Boot on has not been tried yet: please tell us how it went in an [issue](../../issues), with
> `scorpions-rebar.txt` from the stick.

<details>
<summary><b>The first time: approve the key, step by step</b></summary>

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

</details>

<details>
<summary><b>More about Linux, the key in shim's list, and BitLocker</b></summary>

- **Linux with Secure Boot on** goes the same way: the program starts Linux's own shim, which
  Microsoft signed too, and that starts GRUB and Linux as always. So it works only with Linux that
  starts through shim: Ubuntu, Fedora, Debian, openSUSE, Linux Mint and most others. Not with
  systemd-boot, Limine or GRUB alone (Arch, Pop!_OS), unless you signed them with your own key. CachyOS with
  Limine started like this on one PC, with Secure Boot on ([issue #21](../../issues/21)).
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

</details>

## Which games use it

The window is there for every program, until you restart. What a game makes of it differs:

- Games that use it themselves can do so at once: through Vulkan, or in Windows 11 through
  DirectX 12's *GPU upload heaps* (Windows 10 does not have those).
- For all other games on Windows **NVIDIA's driver decides, game by game**, from a list made by
  NVIDIA: driver 610.47 has it on for 58 games. [Scorpion's Rebar Games](#choose-your-games) turns it
  on for any other.

Do not expect wonders: some games gain, some do nothing, and some get slower.

### What people measured

**From about +17% to nothing:** the Dead Space remake gained the most, on an RTX 2070 and in a laptop. In two games the wrong setting cost
about 10%, on two RTX 2080 Super.

<details>
<summary><b>All the numbers so far</b></summary>

| Card | Game | Without | With | Result |
|---|---|---|---|---|
| RTX 2070 | Dead Space remake | 86 fps | 101 fps (1.5 GB) | **+17%** ([issue #2](../../issues/2)) |
| RTX 2060 6 GB, ours | Dead Space remake | 65 fps | 71 fps (Full), 69 (1.5 GB), 67 to 68 (On) | **+9%** with Full |
| RTX 2060 6 GB in a laptop | Dead Space remake | about 52 fps | 60 to 63 fps | about **+15 to 20%**, a quick look, not measured at one spot ([issue #18](../../issues/18)) |
| RTX 2070 | a port of one game that needs Resizable BAR | does not start | starts | it works now, as its owner says ([issue #66](../../issues/66)) |
| RTX 2070 in a laptop | Dead Space remake | about 2 fps for a moment at every door | 75 fps in the slowest 1% | the stops at the doors are gone, as its owner says ([issue #46](../../issues/46)) |
| GTX 1660 Super, on 4 lanes only | one game, 4 rounds | 99 to 125 fps | 115 to 126 fps (1.5 GB) | perhaps a few percent with 1.5 GB (once +16%, twice about +6%, once -5%), nothing with On and Full; the rounds differ as much on their own ([issue #15](../../issues/15)) |
| GTX 1660 Super, on 4 lanes only | another game | 72.6 fps | 73.5 fps (Full), 73.4 (1.5 GB), 71.1 (On) | nothing; an earlier round had On and 1.5 GB 16 to 17% slower, which did not come back ([issue #15](../../issues/15)) |
| RTX 2060 12 GB | some games | not told | not told | about **+8%** ([issue #1](../../issues/1)) |
| RTX 2080 Ti | one game, before DLSS | not told | not told | about **+10 fps** on average ([issue #5](../../issues/5)) |
| RTX 2060 6 GB, ours | Data Center Tycoon | 51.8 fps | 52.9 fps (On) | +2%, too close to call |
| RTX 2080 Super | one game | 47.9 fps | 48.5 fps (On) | +1%, too close to call ([issue #3](../../issues/3)) |
| RTX 2080 Super | another game | 60.0 fps | 59.8 fps (On), 53.7 (Full) | nothing with On, **11% slower** with Full ([issue #3](../../issues/3)) |
| RTX 2080 Super, the second one | one game | 81 fps (three runs) | 89.5 fps (On), 88.3 (Full), 87.2 (1.5 GB) | **+10%** with On, +9% with Full, +7% with 1.5 GB ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | another game | 59 fps (two runs) | 62 fps with all three | about +5%, and the slowest 1% went from about 33 to about 40 fps ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | a third game, 2 rounds | 59.5 and 69.0 fps | 59.3 and 69.1 fps (On), 69.6 (Full), 67.8 (1.5 GB) | nothing ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | a fourth game | 76.0 fps | 75.8 fps (On), 78.0 (Full), 78.1 (1.5 GB) | about the same on average, but the slowest 1% went from 46 to between 55 and 58 fps, measured once ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | a fifth game | 93.2 fps | 93.3 fps (On), 96.3 (Full), 98.0 (1.5 GB) | perhaps +5% with 1.5 GB, measured once ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | a sixth game | 129.3 fps | 130.3 fps (On), 128.3 (Full), 121.1 (1.5 GB) | nothing with On and Full, perhaps 6% slower with 1.5 GB, measured once ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | a seventh game, 2 rounds | 72 fps (three runs) | 74 fps (1.5 GB), 71.7 (Full), 64.7 and 69.5 (On) | perhaps +3% with 1.5 GB, nothing with Full, slower with On; NVIDIA has it off for this game ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | an eighth game | 138 fps (two runs) | 132 fps (Full), 125 (On), 124 (1.5 GB) | **5 to 10% slower**, and the slowest 1% went from 122 to about 86 fps with all three ([issue #22](../../issues/22)) |
| RTX 2080 Super, the second one | a ninth game | 445.6 fps | 456.7 fps (Full), 445.9 (1.5 GB), 439.6 (On) | perhaps +2.5% with Full, measured once ([issue #22](../../issues/22)) |
| RTX 2070 Super | one game | 62.0 fps | 69.7 fps (On), 67.8 (Full), 67.6 (1.5 GB) | **+12%** with On, +9% with the other two ([issue #30](../../issues/30)) |
| RTX 2060 Super | one game | 62.4 fps | 70.5 fps (On), 68.8 (Full), 68.7 (1.5 GB) | **+13%** with On, +10% with the other two; the slowest 1% went from 48.9 to 56.7 fps with On ([issue #21](../../issues/21)) |
| RTX 2060 Super, the third one | one game, online | 88.2 fps | 87.5 fps (On), 89.0 (1.5 GB), 90.7 and 86.5 (Full) | nothing; the day before it was 71 fps without and 80.8 with On, which did not come back. In later matches the slowest 1% got better with Full, as its owner says ([issue #55](../../issues/55)) |
| RTX 2060 6 GB, on Linux | one game, two places | 65 to 75 and about 90 fps | 75 to 85 and about 105 fps | about **+15%**, as its owner says ([issue #31](../../issues/31)) |
| RX 470 4 GB | one game, in its heavy moments | about 90 fps | about 103 fps (2 GB) | about **+14%**, as its owner says, with short freezes at first, which are gone now ([issue #38](../../issues/38)) |
| RX 470 4 GB | another game | not told | mostly 54 to 63 fps (2 GB) | about the same, sometimes a little better or worse ([issue #38](../../issues/38)) |
| RX Vega 56 | one game's own benchmark, 2 runs each | 75 fps | 76 fps, and 77 with the driver R.ID 25.3.1 | 1 to 3%, hardly more than chance ([issue #42](../../issues/42)) |
| RX 6600, on Linux | one game | below 5 fps | about 20 fps | from unplayable to playable, as its owner says ([issue #28](../../issues/28)) |
| RTX 2070 in a laptop | one game with path tracing | 26.9 fps | 26.7 fps (On), 27.0 (1.5 GB), 27.2 (Full) | nothing ([issue #33](../../issues/33)) |
| RTX 2070 in a laptop | the same game without path tracing | 71.4 fps | 73.3 fps (On), 75.0 (1.5 GB), 73.7 (Full) | perhaps +3 to 5%, measured once ([issue #33](../../issues/33)) |
| RTX 2060 Super, the third one | another game | not measured | 53.7 fps (Off), 52.5 (On), 50.6 (1.5 GB), 53.5 (Full) | no gain from NVIDIA's setting, measured once at a quiet spot ([issue #65](../../issues/65)) |
| GTX 1650 in a laptop | one game, online | 150.2 fps | 150.1 and 159.5 fps (Off), 148.3 and 156.3 (On) | not sure yet: the same in one round, about +6% in the other. The slowest 1% went from 69 to 77 and 88 fps, but without the big window it was measured only once ([issue #51](../../issues/51)) |
| GTX 1080 | one game in 4K | 75 fps | 80 fps (1.5 GB) | about **+7%**, as its owner says ([issue #64](../../issues/64)) |
| GTX 1050 Ti | one game | not measured | 28.0 fps (Off), 29.6 (On), 29.9 (1.5 GB), 30.1 (Full) | about **+6 to 8%** from NVIDIA's setting, and the slowest 1% up to 4.5% better, measured once ([issue #68](../../issues/68)) |
| GTX 1080 Ti | one game | 70 fps | 80 fps | **+14%** ([issue #27](../../issues/27)) |
| GTX 1080 Ti | two other games | 183 and 53 fps | 190 and 52.4 fps | +4% and -1%, too close to call ([issue #27](../../issues/27)) |
| Titan Xp | one game | 104.9 fps | 104.3 fps (On), 104.0 (1.5 GB), 103.8 (Full) | the same on average, but the slowest 1% went from 61 to between 69 and 71 fps, measured once. The game's own benchmark says 106 fps before and 108 after ([issue #43](../../issues/43)) |
| Titan Xp | three other games and two benchmarks | 98 to 177 fps | within 2% of that with all three | nothing ([issue #43](../../issues/43)) |
| RTX 2060 6 GB, ours | an emulator | 42.5 fps | 41.4 fps (1.5 GB), 37.4 (Full), 36.5 (On) | no gain, perhaps slower |
| RTX 2070 | Resident Evil 4 and 9 | not told | not told | no higher peak, averages not measured ([issue #2](../../issues/2)) |

*On*, *1.5 GB* and *Full* are the choices in [Scorpion's Rebar Games](#choose-your-games). These are a few
people's numbers, mostly one run each at one spot of a game, so take them as a hint. The Dead Space remake is
known as a game that gains a lot: ours ran at 1440p, High, DLSS Balanced. On the RTX 2070 the 86 fps were with
the window open, and the 101 came once NVIDIA's *rBAR* settings were changed as well: on for every program,
*Options* 1 and a size limit of 1.5 GB. That game is on NVIDIA's list already (in driver 610.47), so the list
alone may not be enough. On the RTX 2060 12 GB the setting was made in NVIDIA Profile Inspector.

</details>

**What does your game do?** Let [Find the best](#choose-your-games) measure it, and please
[send us your numbers](../../issues/new/choose), also if nothing changed.

## Choose your games

`Scorpions-Rebar-Games.exe` is on the stick; [Releases](../../releases) has it by itself too, as
`Scorpions-Rebar-<version>-Games.exe`. It is a small window for Windows 10 and 11. Nothing to install:
start it, and Windows asks whether it may make changes, because NVIDIA's driver takes a changed setting
only from an administrator. What follows is for NVIDIA cards; [AMD's are below](#with-an-amd-card).

**Turn on for all my games** does it with one click. **Find the best** measures which setting is the fastest in a game.
**Undo everything** puts NVIDIA's settings back as they were.

<details>
<summary><b>Everything it does: the four choices, Find the best, undo</b></summary>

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
  twice. From 1.9.7 on it first counts down from 5 in a corner over the game; in exclusive
  full screen you only hear the beeps. Then start the game again for the next one, at the same spot. Turn VSync and any frame limit
  off first: they hide the difference. A setting wins if it is at least 3% faster, or as fast and
  clearly smoother: its slowest 1% of frames (the "1% lows") at least 10% higher. Otherwise the game
  goes back to what it had.
- **After an NVIDIA driver update**, open the program once and check your games. The settings usually stay,
  but a clean installation resets them, and some people had to set theirs again after a normal update too.
- **Undo everything** puts NVIDIA's settings back as they were before the first change. Do that before
  you delete the program, if you want them back.
- **Results to send...** shows what you measured, to copy or save. Please
  [send it to us](../../issues/new/choose): that is how we find out which games gain on which card.
  It holds your card, processor, board, Windows and driver version, what came of the last start through this
  program, and the games you measured: no names, no folders, no other games. The program itself never sends anything.

It uses the interface NVIDIA publishes for such settings, and Windows' own frame reports to measure.
It puts nothing into a game and does not read its memory. It keeps its notes, and a copy of all NVIDIA
settings from before the first change, in `C:\ProgramData\Scorpions Rebar`.

> **This window is new.** Switching and undoing were checked on our RTX 2060 6 GB with driver 610.47 in
> Windows 10: afterwards every NVIDIA setting was as before. Its frame rates were the same as PresentMon's.
> Not tried yet: Windows 11. Drivers from 616.56 on have a second, newer switch that it sets as well: up to
> 1.6.0 every change failed there. Since 1.6.1 it works: on an RTX 2080 Super with driver 621.47, all four
> choices were set and measured in two games ([issue #3](../../issues/3)).
>
> What we and others measured with it is [in the table above](#what-people-measured). A game's first starts
> after installing can stutter while it builds its shader cache: play it a while before you measure.

</details>

### With an AMD card

> **New in 1.7.0.** On a first real card, an RX 6750 GRE, it showed the window's size and that *Smart Access
> Memory* was on ([issue #4](../../issues/4)). Measuring games and the setting for older cards have not been
> tried on a real AMD card yet: we have none. Please [send us your results](../../issues/new/choose).

<details>
<summary><b>What is different with an AMD card</b></summary>

AMD's driver has no switch for each game, as NVIDIA's has, but one for all of them. So the window looks
a little different:

- **RX 5000 and newer:** the switch is *Smart Access Memory*. The window shows whether it is on, but it
  cannot turn it: AMD lets only *AMD Software* do that, under *Performance*, *Tuning*. **Open AMD Software**
  takes you there.
- **Find the best** measures a game twice, with *Smart Access Memory* as it is and then the other way
  round. It tells you when to turn the switch, checks that you did, and says which was better for that game.
- **RX 400, RX 500, RX Vega and Radeon VII:** the button turns [AMD's setting](#amds-setting) on or off for
  all games, as the setup does. It counts from the next restart, so measure a game with **Ctrl+Alt+B**, turn
  the setting, restart the PC, and measure it again at the same spot: the list then says which was better.
- With AMD's graphics inside the processor and an NVIDIA card, it is about the NVIDIA card.
- **With an Intel Arc card** (from 1.9.1 on) there is nothing to switch. Measure a game with **Ctrl+Alt+B**, start
  the PC without the big window (**N**), and measure it again at the same spot: the list says which was better.
- On Windows 10, a new AMD driver can turn *Smart Access Memory* off by itself: AMD lists that as a known
  problem of its driver 26.9.2. The window shows it.

</details>

## If it does not work

The program says why on the screen and saves a report as `scorpions-rebar.txt`, in the main folder of
the stick or partition it was started from.

**No report there?** Some BIOSes can read an NTFS drive but not write to it: use a stick or partition
formatted as FAT32. A partition without a drive letter does not show in
Windows' Explorer, and neither does the report on it.

<details>
<summary><b>What you see, and what to do</b></summary>

| What you see | What to do |
|---|---|
| *turn on Above 4G Decoding* | Turn it on in the BIOS setup; on some boards CSM has to be off too. If your BIOS has no such setting, or it is on already, the program [does it another way](#boards-without-above-4g-decoding), for Windows from 1.9.3 on and for Linux from 1.9.5 on, and on laptops from 1.9.7 on. If it says *this program does not know this board well enough yet*, please [send us the report](../../issues/new/choose): it has what we need to teach it. If it says *its processor passes nothing above 4 GB on to the card*, it can't help there |
| *no free place above 4 GB*, on a PC with an AMD processor | Is Above 4G Decoding on? Then it can be a mistake in 1.9.0 and older, which look for a place too high up on some Ryzen PCs ([issue #7](../../issues/7)). Version 1.9.1 has the fix. No such setting, or still the same? Please send the report |
| *No Windows or Linux that starts through UEFI* | Windows installed the old way: see [Windows installed the old way](#windows-installed-the-old-way). Linux installed the old way cannot be used here |
| *the card's window is not where the slot's window is* | Seen on a laptop whose BIOS opens room above 4 GB, but leaves the card below ([issue #29](../../issues/29)). From 1.9.3 on, the program can handle that, and it works on that laptop now. Without Above 4G Decoding, two laptops with an RTX 2060 still get this message from 1.9.7 ([#74](../../issues/74), [#77](../../issues/77)). The test version [1.9.8-test.1](../../releases/tag/v1.9.8-test.1) has a way for them that no real PC has tried yet |
| *behind a second bridge* | Put the card in the top slot, without a riser that has a switch |
| *the card's registers could not be read*, *no Resizable BAR entry* | Please send the report: it says whether the BIOS hides them |
| *the card does not have the size register* | This card cannot do it this way. Please send the report |
| *the card itself offers no window bigger than 256 MB* | This card's own firmware has no Resizable BAR. On an RTX 30, try the test version [1.9.8-test.1](../../releases/tag/v1.9.8-test.1), which knows another way. If that one says it too, it cannot help here |
| The program opened the window, but in Windows it is still 256 MB, or *GPU-Z* says *Disabled* | Did you shut the PC down before? With *Fast Startup* on, Windows then only wakes up, with the old window. Click *Restart* in Windows and start from the stick again. Still small? Please [send us the report](../../issues/new/choose) |
| The screen is black from the start, without even the BIOS picture | Switch the PC off, pull the power cable for 30 seconds, and start again without the stick. Our own PC needed that once, after its reset button was pressed instead of *Restart* in Windows. We don't know yet why, so better use *Restart* |
| The screen stays black after sleep | Hold the power button until the PC is off, and switch it on again. Then set sleep to *Never*, and please tell us: [Sleep](#sleep) |
| Windows Defender calls the setup or the Games program *Wacatac* or *Wacapew* | A false alarm. The *!ml* at the end of such a name means that Defender's machine learning guessed: the programs are new and not signed yet. We know it from both programs of 1.9.0 and from the setup of 1.9.2 ([issue #9](../../issues/9)), and are reporting them to Microsoft. To check that you have our file, run `Get-FileHash` with its name in PowerShell: the release page shows the same SHA-256 beside the file. If yours is another one, delete it |
| Windows stops before it starts, with the error *0xC000009A* | Windows' own start program has room for 1024 entries in the BIOS's list of the PC's memory, and some boards come close to that, mostly Gigabyte's for AMD's AM4 processors as far as we know. The boot menu key can make the list a lot longer. So go into the BIOS setup instead, and pick the stick there under *Save & Exit*, *Boot Override*. With that, Windows started on the first board that had this error, and the list had 625 entries ([issue #13](../../issues/13)). From 1.9.3 on, the program also makes a long list shorter before Windows starts, but no real PC has needed that yet. Please send the report if you see this error |
| Windows stops with a blue screen that says *ACPI*, only when it starts with the big window | It may be the table for sleep: start with **N**, delete `scorpions-rebar-sleep.txt` from the stick or partition, and please send the report |
| *Resizable BAR is on already* | Nothing to do: the BIOS gave the card its window |
| *Card: ...: left alone, ...* | With more than one card: that card keeps its small window, the others get theirs. What follows *left alone* says why, as in the lines above |
| Older AMD card: the window is there, but AMD's driver does not use it | Start the setup and look beside your card's name: is AMD's setting on? See [AMD cards](#amd-cards) |
| The *NVIDIA app* says *Resizable BAR: No*, *GPU-Z* says *Enabled* | Normal on GTX 16 and RTX 20 cards: NVIDIA does not support it there, and its app says that whatever the window's size. The size is what counts: *BAR1* in *GPU-Z* under *Advanced*, *Resizable BAR*, or *BAR1*, *Total* from `nvidia-smi -q -d MEMORY` |
| The program's partition shows up as a drive in Windows | You can hide it: *Disk Management*, right-click it, *Change Drive Letter and Paths...*, *Remove*. The PC still starts from it. Give it a letter again before you update it |
| The Games program, AMD card: *does not say whether Smart Access Memory is on* | AMD's driver is missing or too old to tell: install a newer one |
| The Games program: *NVAPI_SETTING_NOT_FOUND (-160)* | A mistake in 1.6.0 and older with NVIDIA drivers from 616.56 on. Get 1.6.1 or newer |
| The Games program: *NVAPI_NOT_SUPPORTED (-104)*, setting `0x000f00ff` | A mistake up to 1.9.2, seen with NVIDIA driver 596.49: *1.5 GB* and *Full* need a driver from 610 on there. 1.9.3 fixes it: *Full* works now on the PC where we first saw it ([issue #12](../../issues/12)). Or leave the game on *On*, or install a newer NVIDIA driver |
| The card shows *Code 12* or *Code 43* in Device Manager, or `nvidia-smi` finds no card on Linux | Restart without the stick, and please send the report |

</details>

If the program could not open the window, it waits for a key the next time, so a forgotten stick does no harm.
It cannot know that Windows itself did not come up: press **N** then, or take the stick out.

The report holds your PC's device numbers and addresses, its BIOS name, whether Secure Boot was on,
and the systems it found: their names in the boot menu, their start files, and the size and name of
their partitions. No serial numbers and none of your files. The report stays on the stick: only you can send it.

## What it does

<details>
<summary><b>Step by step</b></summary>

1. Reads the PC's PCI devices, the card's memory size and its registers, and the systems the PC can
   start: the firmware's own list (*BootOrder*) first, then Windows' and Linux's start programs on
   the PC's EFI partitions, and Linux live sticks.
   On some laptops the BIOS leaves the card's memory access off. From 1.9.1 on, the program switches it on
   to read the memory size, and off again. If the card does not answer then, it is left alone.
2. Looks for free addresses above 4 GB: on AMD processors from their routing registers, where it can read
   them, and otherwise beside what the firmware uses there already. Where the firmware has nothing there, the test
   version takes the first free place above the PC's memory, and [tells Windows about it](#boards-without-above-4g-decoding).
3. On RTX 20 and GTX 16: sets the size bits in the card's register `0x610`, so that its own
   Resizable BAR capability offers the bigger sizes. RTX 30 and newer and AMD's cards offer them
   already. Either way it takes the first size that holds all of the card's memory (2 GB for older
   AMD cards with 4). Intel's Arc cards offer them too (from 1.9.1 on). GTX 10 cards and the Titan V have no such
   capability: there the program sets (from 1.9.3 on) the size in the card's register `0x1708`.
4. Moves the card's windows there and makes the slot's window wide enough for them (and that of the
   two bridges AMD's cards carry themselves from Vega on, as Intel's do), puts a mark into
   the card's memory and reads it back at the new address. With more than one card it does this for
   each, one after the other, each window in a place of its own; if any card fails, all of them are
   put back. If the BIOS's list of the PC's memory is too long for Windows, the program first takes (from 1.9.3 on) the tiny
   free gaps in it, so that the BIOS lists them and what is beside them as one. Windows gets that memory back.
   Only if every mark is right does it start the
   system's own start program (Windows Boot Manager, or Linux's shim, GRUB, systemd-boot or Limine), just as
   the firmware would. It tells the firmware's screen where the card's memory is now, also when the
   start program changes the screen's mode (GRUB may), so that Windows and Linux draw their start
   screen on the card.

</details>

All it changes are working registers and the firmware's working memory, where it can leave Windows a small table
[for sleep](#sleep). On [boards without Above 4G Decoding](#boards-without-above-4g-decoding) it adds one
more there, and changes four letters in the board's own. Where such a board counts the window's place as cached, it also
has the BIOS set the processor's registers for that, as it does itself for cards up there; they stay so while the system runs.
All of it forgets everything at a restart.
The program on the stick writes to no flash chip, no BIOS setting, no firmware variable and no file of Windows or
Linux. It writes only its own report on the stick, and a note there if a start failed. The setup for Windows can add
the program to your board's boot list, only if you ask for it ([see above](#start-with-it-every-time)). On the Secure Boot stick, shim
keeps the key you approved in a list of its own ([see above](#with-secure-boot-on)).

<details>
<summary><b>How it is tested</b></summary>

[`src/tests.rs`](src/tests.rs) runs the whole program on a simulated PC: 81 kinds of card on 7 kinds
of board, PCs with two cards (also a Turing card beside a newer one), Windows and Linux on one disk or
two, Linux live sticks, a start program that changes the
screen's mode, a start through shim, the firmware's own list of systems, and every failure we could
think of. That proves its logic, not your hardware.

The table for sleep also ran in the interpreter of [ACPICA](https://github.com/open-acpica/acpica), with our own PC's
tables and those of a real Intel board (Gigabyte Z390 UD), and a made-up card that wakes up late, never answers, or
forgets its size again. Which boards it fits comes from the tables that
[linux-hardware.org's users](https://github.com/linuxhw/ACPI) shared. The table for boards without Above 4G Decoding
ran there too, with the tables of 65 of those boards and of 184 laptops, and Windows' question for the addresses got the right answer
on each. The calls that have the BIOS keep the cache out of a place also ran in [QEMU](https://www.qemu.org/), a virtual
PC, with real UEFI firmware (EDK II) and one core. With more cores QEMU's lose those registers when they are woken, so there
it only showed that the program notices and changes nothing.

The setup's tests ([`setup/src/tests`](setup/src/tests)) do the same for the boot list, on made-up boards: every
write there fails in four ways, one after the other, and the list has to be as it was before.

</details>

## Build

Everything here can be built from the source, without our releases and without our key. The source can be a
little ahead of the last release.

**On your PC** (Windows 10 or 11): install [Git](https://git-scm.com/download/win),
[Rust](https://rustup.rs) and Microsoft's
[C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with *Desktop development with
C++*. Then, in PowerShell:

```powershell
git clone https://github.com/Wallsy19/scorpions-rebar
cd scorpions-rebar
powershell -ExecutionPolicy Bypass -File build.ps1
```

It runs all the tests, builds everything, and puts the setup, the Games program and both sticks into
`dist\own-build`.

**On GitHub, with nothing installed:** fork this repository, open *Actions* in your fork and allow them, pick
*build*, then *Run workflow*. The finished run has the same files to download.

**Your build gets a key of its own.** The project's private key is not in here, and only the maintainer has it.
So [`build.ps1`](build.ps1) makes a key for you and signs your Secure Boot stick with it. You approve it at the
first start, [as with ours](#with-secure-boot-on), but with the fingerprint your setup shows. Keep
`own-key\scorpions-rebar.key` to yourself: once you have approved your key, your PC starts whatever is signed
with it. On GitHub every run makes a new key and throws the private half away.

Your setup and Games program still tell you about our newer versions. [How to turn that off](#newer-versions).

**Our own releases** come from GitHub too, every version after 1.9.3-test.4. When a version gets its tag,
[`release.yml`](.github/workflows/release.yml) runs all the tests and builds the files from the source, where
everybody can watch. GitHub then signs a note for each file, saying which source it came from. To check a file you
downloaded, with GitHub's own [`gh`](https://cli.github.com):

```powershell
gh attestation verify Scorpions-Rebar-<version>-Setup.exe --repo Wallsy19/scorpions-rebar
```

The project's key is not on GitHub. The start program comes out the same on every PC, byte by byte, so it is signed
where the key is, and only the signature goes into the source:
[`secure-boot/signature.txt`](secure-boot/signature.txt). GitHub builds the program again and puts that signature
behind it. If a single byte were different, the build would stop.

<details>
<summary><b>Piece by piece, and what each part is</b></summary>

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
has the private half; [`scorpions-rebar.cer`](secure-boot/scorpions-rebar.cer) is the public one) or, with
`-OwnKey`, with one of your own. Without a key it takes the project's signature from `signature.txt`, which fits
only the unchanged source of that version. It
puts it all into `dist\stick-secure-boot`. It makes the plain stick as well, in `dist\stick`, and
puts the window for the games on both.

The setup is a project of its own in [`setup`](setup). It packs both of those sticks, so they have to
be there first:

```powershell
cd setup
cargo test
cargo build --release
```

The result is `setup\target\release\scorpions-rebar-setup.exe`. `cargo test` tries its rules on
made-up drives, and the settings for AMD's cards and for laptops on made-up cards in a registry file of its
own.
[`setup/examples/virtual_disk.rs`](setup/examples/virtual_disk.rs) does the real work on a virtual disk,
as administrator. Its icon is made by [`logo/icon.py`](logo/icon.py).

The window for the games is a project of its own in [`games`](games), and needs nothing built first:

```powershell
cd games
cargo test
cargo build --release
```

The result is `games\target\release\scorpions-rebar-games.exe`. `cargo test` tries its rules on a
made-up driver and made-up cards. A test build shows the window as with an AMD card: `cargo run -- --amd`,
`--amd-old` or `--amd-closed`. [`games/examples/amd_driver.rs`](games/examples/amd_driver.rs) shows what AMD's
driver says about a card. [`games/examples/real_settings.rs`](games/examples/real_settings.rs) switches real
NVIDIA settings to all four choices as administrator, and checks that every one of them is as before.
[`games/examples/newer_driver.rs`](games/examples/newer_driver.rs) does it as on a driver from 616.56 on,
in memory alone.

A release needs one thing more, so that the programs people have can update themselves:
[`secure-boot\make-update.ps1`](secure-boot/make-update.ps1) signs a list of the two finished programs with
the project's key. The list, `Scorpions-Rebar-Update.txt`, goes into the release beside them. What reads it is
[`setup/src/update.rs`](setup/src/update.rs).

</details>

## Code signing policy

The setup and the Games program are **not signed yet**, so Windows says *Unknown publisher*. We are applying to
SignPath Foundation, who sign open source programs for free. If they take the project, this counts from the first
signed version on:

> Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by
> [SignPath Foundation](https://signpath.org)

- **What gets signed:** the setup and the Games program, only as [GitHub built them](#build) from the source in
  this repository. Windows then shows *SignPath Foundation* as the publisher.
- **Who decides:** Committer, reviewer and approver is [Wallsy19](https://github.com/Wallsy19), who makes this project.
  Changes from others come as a pull request, and are read and approved before they go in. Every release is approved
  by hand before it is signed.
- **Something wrong with a signed file?** Please [open an issue](../../issues/new/choose).

### Privacy

The programs send nothing about you, your PC or your games to anybody. A report goes out only if you post it
yourself.

There is one connection they make on their own: from 1.9.0 on, the setup and the Games program ask GitHub for a newer
version when you open them. GitHub sees your internet address then, as with every visit
([GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)).
[How to turn that off](#newer-versions). The program on the stick has no network at all.

### How to remove it

Nothing gets installed in Windows. What you turned on goes away in the same place:

| What | How it goes away |
|---|---|
| The big window | Start the PC without the stick |
| *Every time* (the start without a menu) | **Take it out** in the setup |
| AMD's setting for the older cards | **Turn it off** in the setup |
| *Keep it awake* on a laptop | **Let it sleep** in the setup |
| NVIDIA's settings for your games | **Undo everything** in the Games program |
| The key you approved for Secure Boot | [Take it out again](#with-secure-boot-on), at the end of that part |

Do these first, then delete the setup and empty the stick, or delete the partition in Windows' *Disk Management*. What
you measured is in `C:\ProgramData\Scorpions Rebar`: delete that folder too.

## Credits

This stands on what others found out. No code of theirs is used in the program.

<details>
<summary><b>Who found what: noon-at-cgn, terminatorul, gosjpa, joaopbmarins, guamlauncher-commits, gajiujiu and more</b></summary>

- [arc-rebar](https://github.com/RodBurlamaqui/Intel-ARC-Rebar) by RodBurlamaqui opens the window of Intel's Arc
  cards from inside Linux. It showed that 8 MB of registers of the card's own bridge are in the way, and
  have to move too. Its users' reports, and Intel's own Linux driver, show how these cards are laid out.
- [geforce-bar1-resize](https://github.com/noon-at-cgn/geforce-bar1-resize) by noon-at-cgn (MIT)
  found that register `0x610` does this without flashing, and uses it on Linux.
- [Carl-Llewellyn](https://github.com/Carl-Llewellyn/1080ti-resizableBAR) found the register that opens a real big
  window on a GTX 1080 Ti (`0x1708`), and tried it on Linux. Without that there would be no test for GTX 10 cards here.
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
- AMD's [ADLX](https://github.com/GPUOpen-LibrariesAndSDKs/ADLX) headers (MIT) describe how to ask AMD's
  driver about *Smart Access Memory*.
- [NVIDIA Profile Inspector](https://github.com/Orbmu2k/nvidiaProfileInspector) (MIT) lists the
  numbers of NVIDIA's Resizable BAR settings, which the window for the games switches, and showed which of
  the driver's functions take them all. NVIDIA's own
  [NVAPI](https://github.com/NVIDIA/nvapi) headers (MIT) describe how.
- [PresentMon](https://github.com/GameTechDev/PresentMon) (MIT) showed which of Windows' reports mean
  a frame, and checked our frame rates.
- [nouveau](https://nouveau.freedesktop.org/) documents where the cards say how much memory they
  have.
- [guamlauncher-commits](https://github.com/guamlauncher-commits) found why the program refused the
  RTX 2060 in a Razer Blade 15: the BIOS leaves the card's memory access off there. The fix, to switch
  it on, read the card and put it back, was their idea too ([issue #6](../../issues/6)). They were also the first
  to open the big window on a laptop, and found that the setup did not see the card's sound part there without
  NVIDIA's own sound driver. The start without a menu is there for laptops because they wanted it.
- [physicsdolphin](https://github.com/physicsdolphin) found why Windows can stop with *0xC000009A* on some boards: its
  start program has room for 1024 entries in the list of the PC's memory
  ([where they explain it](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/146)). The report of
  [ivancentuoro-debug](https://github.com/ivancentuoro-debug) showed that it can happen with this program too
  ([issue #13](../../issues/13)).
- [gosjpa](https://github.com/gosjpa) found why the program saw no free place on a Ryzen 5 2600 PC: it looked
  far above the addresses the processor has. They sent the exact numbers and said how to fix it, and the
  simulated PC has their board now ([issue #7](../../issues/7)).
- [joaopbmarins](https://github.com/joaopbmarins) tried that fix on the first real PC, and their test showed that
  Windows' *Fast Startup* brings the small window back ([issue #7](../../issues/7)).
- NvStrapsReBar's users reported that RTX 20 cards do not survive sleep with the big window, xCuri0 saw that the
  card has to be set up again on waking, and terminatorul built that in there
  ([NvStrapsReBar's issue #7](https://github.com/terminatorul/NvStrapsReBar/issues/7)). Linux's nouveau driver
  shows that such a card can answer before it is through with its own start.
- Xelafic showed on an X99 board that Windows takes a big window without Above 4G Decoding, if the board's table is
  changed in memory first ([ReBarUEFI's discussion #118](https://github.com/xCuri0/ReBarUEFI/discussions/118)).
- [AnonDevGus](https://github.com/AnonDevGus) sent the report of a board that counts every place up there as cached, and
  had the idea to keep the cache out of the window's place alone. Their photo and reports also led to the freeze with
  Limine, and they were the first to start Linux with the fix, and
  the first with an NVIDIA card on Linux without Above 4G Decoding ([issue #21](../../issues/21)).
- [bludik28](https://github.com/bludik28) sent the two reports of a GTX 1080 Ti that show what such a card answers at each
  place in the big window ([issue #20](../../issues/20), [issue #23](../../issues/23)), and then was the first to run Windows with
  it on such a card ([issue #27](../../issues/27)).
- [SILKROAD666](https://github.com/SILKROAD666) found why the program left out the fix for sleep on a board that uses the same name
  for the cards in two slots, changed it, and was the first to wake a PC up with the board's own entry for the card.
  The fix in 1.9.3 is our own, but the idea is theirs, and they were the first to try it on a real PC ([issue #32](../../issues/32)).
- [AnarchyzR](https://github.com/AnarchyzR) went through all 370 French texts of the Setup and the Games program and the
  French page, as a native speaker, and rewrote most of them ([#36](https://github.com/Wallsy19/scorpions-rebar/pull/36)).
  They also wrote the countdown that the Games program shows over a game
  ([#39](https://github.com/Wallsy19/scorpions-rebar/pull/39), [#52](https://github.com/Wallsy19/scorpions-rebar/pull/52)).
- [iCassius](https://github.com/iCassius) found out why Linux took a small window of the card away on a board with several root
  bridges, and where the program has to put it ([issue #50](../../issues/50)).
- [flow711](https://github.com/flow711) found out why the program stopped on a Clevo laptop with a Ryzen, and why Windows crashed
  there with the card at the very start of the addresses at 1 TB ([issue #73](../../issues/73)).
- [mvildosolae](https://github.com/mvildosolae) found that a laptop's blue screens stop when the card's
  sound part never sleeps, and [RoastedHobnai1](https://github.com/RoastedHobnai1) saw why: the card is not
  switched off then ([NvStrapsReBar's issue #69](https://github.com/terminatorul/NvStrapsReBar/issues/69)).
  [Pieloth](https://github.com/Pieloth) found that NVIDIA's newer sound drivers need a long time instead of a 0
  ([their tool for Asus laptops](https://github.com/Pieloth/Asus-G713PV-fix-media-powersettings)).
- [samonfishler](https://github.com/samonfishler) found a BIOS setting that ended the blue screens on a laptop that hides the
  card's sound part ([issue #63](../../issues/63)).
- [gajiujiu](https://github.com/gajiujiu) sent the first report from an AMD card, and read and corrected
  the Chinese texts ([issue #4](../../issues/4)).
- [drd4-q](https://github.com/drd4-q) read and corrected the Russian page and the Russian texts of the programs ([issue #37](../../issues/37)).
- [Deployt](https://github.com/Deployt) told us about an odd word in the Spanish texts of the programs ([issue #70](../../issues/70)).
- The [PCI ID Repository](https://pci-ids.ucw.cz/) lists which device numbers belong to which chip.
- [shim](https://github.com/rhboot/shim), in [Fedora](https://fedoraproject.org/)'s build that
  Microsoft signed, starts the Secure Boot stick. It is on that stick unchanged, under its own
  licence (`SHIM LICENCES.txt` there).

</details>

New here, and as far as we know not done before: a loader that does it before **Windows** or
**Linux** starts, with nothing flashed.

Made for [Scorpion EMU](https://github.com/Wallsy19/scorpion-emu), but it does not need it.

## Donate

Scorpion's Rebar is free. If it helped you and you would like to give something back, there is
[Ko-fi](https://ko-fi.com/wallsy24), or crypto. Thank you! 💚

Dollar coins (USDC and USDT) are welcome too: they use the Ethereum or the Solana address.

Pick a coin below, then scan the code with your phone's wallet or copy the address. **Mind the network:** what is
sent on another one can be lost.

<details>
<summary><b>Bitcoin (BTC)</b></summary>

Only send tokens to this address on **Bitcoin Mainnet**.

```
bc1qms7dde8gnqutxn5858rnvemw87g2q30alsmez3
```

<img src="logo/donate-btc.png" width="220" alt="QR code with the Bitcoin address above">

</details>

<details>
<summary><b>Ethereum (ETH), USDC, USDT, and cheaper networks</b></summary>

This address works on **Ethereum Mainnet**, **Base**, **Polygon**, **BNB Smart Chain** and **Optimism**, for the network's own
coin, USDC and USDT. For a small amount, the last four usually cost much less to send than Ethereum.

```
0x7618812fE713a6DDDDaa8E35D4b194ebf74b9A01
```

<img src="logo/donate-eth.png" width="220" alt="QR code with the Ethereum address above">

</details>

<details>
<summary><b>Solana (SOL), USDC, USDT and other SPL tokens</b></summary>

Only send tokens to this address on **Solana Mainnet Beta**. That is the name of Solana's real network, not a test.

```
DivyqegqgA3qt4zBmid8b9o7LyPcCURoU7FQW76FApJF
```

<img src="logo/donate-sol.png" width="220" alt="QR code with the Solana address above">

</details>

<details>
<summary><b>Zcash (ZEC)</b></summary>

Only send ZEC to this address, on **Zcash Mainnet**. It is a normal (transparent) address, so the payment can be seen by
everyone, like with Bitcoin.

```
t1eXxj4uXQxkeKD9Hb36wEkmAfpyYZTVQZH
```

<img src="logo/donate-zec.png" width="220" alt="QR code with the Zcash address above">

</details>

<details>
<summary><b>Polkadot (DOT)</b></summary>

Only send DOT to this address, on **Polkadot Asset Hub** or **Polkadot Mainnet**. It's the same address on both. If you can
choose, take Asset Hub: on Mainnet, less than 1 DOT may not arrive.

```
16S467HLsccaEgzqpJYXLGyEi1Fz1DPmgoTAqb3kMTeA7J4E
```

<img src="logo/donate-dot.png" width="220" alt="QR code with the Polkadot address above">

</details>

<details>
<summary><b>Filecoin (FIL)</b></summary>

Only send FIL to this address, on **Filecoin Mainnet**.

```
f1hxud54a7cfsyiofqt5dbuzjn5zvlgn6z6yvudgq
```

<img src="logo/donate-fil.png" width="220" alt="QR code with the Filecoin address above">

</details>

### Donation wall

Everyone here helped to keep this going. Thank you, it really means a lot to me! ❤️

| | Who | Amount | When |
|---|---|---|---|
| 🥇 | **[lucassan570-maker](https://github.com/lucassan570-maker)**, the very first donation ever | £2 | January 2027 |

**Want to be on it?** Any amount counts. After you donated, send a mail to
[Wallsy24@proton.me](mailto:Wallsy24@proton.me?subject=Donation%20wall) with:

- a screenshot of your donation. Please cover your address, card number and anything else that's private
- the name you want on the wall. A nickname is fine

If you'd rather stay anonymous, you don't have to do anything.

[![Donate on Ko-fi](https://img.shields.io/badge/Donate_on-Ko--fi-FF5E5B?style=for-the-badge&logo=kofi&logoColor=white)](https://ko-fi.com/wallsy24) [![Get on the wall](https://img.shields.io/badge/Get_on_the_wall-Send_a_mail-2E9E4F?style=for-the-badge&logo=protonmail&logoColor=white)](mailto:Wallsy24@proton.me?subject=Donation%20wall)

## Licence

Copyright (C) 2026 Wallsy. **Open source under the [GNU General Public License, version 3](LICENSE.md),
and the credit has to stay.** In short (the licence texts count):

<details>
<summary><b>What you may do, and what you have to</b></summary>

| You may | You have to |
|---|---|
| ✅ use it for free, for anything | keep [the credit](CREDIT.md) in every copy and every changed version |
| ✅ copy, share and upload it | pass it on under the same licence, with the licence text |
| ✅ change it, and share your own version | say that it is changed, and share its source code too |
| ✅ use its code in another project under this licence | not offer it as your own work |
| ✅ [send in a change](CONTRIBUTING.md#sending-in-a-change) to this project | ask first |

</details>

**The credit** is this line. [CREDIT.md](CREDIT.md) has the exact terms:

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

The name *Scorpion's Rebar* and the scorpion logo stay this project's: please give a changed version a
name of its own. The licence goes for every earlier release too, whatever the older licence text in its
zip says. shim, on the Secure Boot stick, keeps its own licence. The only official downloads are on this
repository's Releases page.

Not made, supported or approved by NVIDIA, AMD or Intel. NVIDIA, GeForce, RTX and GTX are trademarks of
NVIDIA Corporation; AMD and Radeon are trademarks of Advanced Micro Devices, Inc.; Intel and Arc are
trademarks of Intel Corporation.
