# Scorpion's Rebar: Resizable BAR NVIDIA, AMD és Intel Arc kártyákhoz

[English](../README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Türkçe](README.tr.md) · [Français](README.fr.md) · [日本語](README.ja.md) · **Magyar**

> Ez egy rövid változat. Az [angol oldalon](../README.md) minden megvan, és mindig az a legfrissebb. Az 1.9.3-as verziótól a telepítő és a Games program is tud magyarul: a Windows nyelvét követik, és a jobb felső listában másikat is választhat. Magának a pendrive-nak a képernyője angol.

**Beszél magyarul? Segítsen nekünk!** Ezt az oldalt magyar anyanyelvű még nem ellenőrizte, ezért nem tudjuk biztosan, hogy minden jó-e benne. Ha van kedve, [segítsen kijavítani](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml): elég elküldenie a hibás mondatot, és azt, hogy Ön hogyan mondaná. Programozni nem kell tudni hozzá.

Egy pendrive Resizable BAR-t ad az **NVIDIA** és **AMD** kártyáknak ott, ahol a BIOS nem tudja, **flashelés nélkül**: a BIOS nem módosul, és a kártyán sem változik semmi. A pendrive-on lévő kis program megnyitja a nagy ablakot, aztán elindítja a Windowst vagy a Linuxot.

- **Minden játékhoz és programhoz**, az újraindításig. Valahányszor bekapcsolja a PC-t, indítsa a pendrive-ról.
- **Könnyen visszavonható.** Indítsa újra a pendrive nélkül, és a nagy ablak eltűnik. Csak a videodriver Ön által átállított beállításai maradnak meg, amíg vissza nem vonja őket.
- **Kikapcsolt és bekapcsolt Secure Boot (biztonságos rendszerindítás) mellett is.**
- **Ingyenes.**

**[A legújabb verzió letöltése](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> Semmi sem lesz flashelve, így elrontott flashelés sem teheti tönkre az alaplapját. A saját PC-men is ezt használom, és eddig senki sem jelentett kárt. Ha egy indítás rosszul sikerül, tartsa lenyomva a bekapcsológombot, húzza ki a pendrive-ot, és kapcsolja be a PC-t a szokásos módon. Ha a képernyő fekete marad, és még a BIOS képe sem jelenik meg, húzza ki a tápkábelt 30 másodpercre. Előtte mentse el a munkáját, és ha BitLockert használ, legyen kéznél a helyreállítási kulcsa. Olvassa el ezt: [Mielőtt elkezdi](#mielőtt-elkezdi).

## Működik az én kártyámmal?

| Állapot | Kártya |
|---|---|
| ✅ Működik (mi vagy a felhasználók kipróbálták) | GTX 1650, GTX 1660 Super, GTX 1660 Ti, RTX 2060 6 GB, RTX 2060 12 GB, RTX 2060 Super, RTX 2070, RTX 2070 Super, RTX 2080 Super, RTX 2080 Ti, RTX 3060 12 GB, RTX 5060 Ti 16 GB, GTX 1050 Ti, GTX 1060 6 GB, GTX 1070, GTX 1080, GTX 1080 Ti, Titan Xp, AMD RX 6750 GRE 12 GB, AMD RX 7600, AMD RX 6600, AMD RX 6600M, AMD RX 5500 XT, AMD RX 580, AMD RX 560 4 GB, AMD RX 470, AMD RX Vega 56 |
| 🟡 Még nem próbálták: írja meg, hogy ment | A többi RTX 20 és GTX 16; olyan alaplapon, amelynek BIOS-ában nincs Resizable BAR beállítás, az RTX 30, 40 és 50, valamint az AMD RX 400-tól RX 9000-ig, az RX Vega és a Radeon VII; a többi GTX 10 és a Titan V, csak az 1.9.3-as verziótól |
| ❌ Nem lehetséges | GTX 900 és régebbiek; AMD R9, R7 és régebbiek; a processzorba épített videochipek; UEFI nélküli alaplapok |

Az Ön kártyáját még nem próbálták? Első alkalommal nyomjon **R**-t: ez csak egy jelentést készít, és semmit sem változtat. Kérjük, [küldje el nekünk](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose).

RTX 30-as vagy újabb kártyája van, vagy AMD, és a BIOS-ában van Resizable BAR beállítás? Használja azt: nincs szüksége a pendrive-ra.

## Mielőtt elkezdi

- A BIOS beállításaiban **kapcsolja be az Above 4G Decoding lehetőséget**. Nincs ilyen beállítás? Asztali PC-n már nem mindig kell: Windowszal az 1.9.3-as verzió enélkül is működhet.
- A PC-nek tudnia kell UEFI módban indulni. Ha a Windows a régi módon lett telepítve (az `msinfo32` ablakában a BIOS mód nem *UEFI*), a legtöbb alaplapon az is működik: a telepítő hozzáadja a hiányzó indítófájlokat.
- **BitLocker vagy eszköztitkosítás:** legyen kéznél a **helyreállítási kulcsa**, a Windows kérheti.
- ⚠️ **Ha a telepítőben pendrive-ot választ, minden törlődik róla.**

## Hogyan használja

1. Töltse le a `Scorpions-Rebar-<version>-Setup.exe` fájlt a [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest) oldalról, és nyissa meg (Windows 10 és 11). A telepítőnek nincs fizetős tanúsítványa, ezért a Windows figyelmeztethet, hogy megvédte a számítógépet (*Windows protected your PC*): kattintson a *További információ* (More info), majd a *Futtatás mindenképpen* (Run anyway) lehetőségre.
2. Válassza ki a pendrive-ját, és kattintson az **Elkészítés** gombra. A telepítő aszerint választja a megfelelő változatot, hogy a Secure Boot be van-e kapcsolva, és megmondja a következő lépéseket. RX 400, RX 500, RX Vega vagy Radeon VII kártyánál azt is megkérdezi, hogy bekapcsolja-e azt a beállítást, amelyre az AMD driverének szüksége van: kattintson az *Igen* gombra.
3. Indítsa újra a PC-t, nyissa meg a boot menüt (Gigabyte: F12, ASUS: F8, MSI és ASRock: F11), és válassza a pendrive `UEFI:` sorát.
4. Nyomjon meg egy billentyűt:

   | Billentyű | Mit csinál |
   |---|---|
   | **Enter** (vagy várjon 10 másodpercet) | A nagy ablakkal indítja a rendszert |
   | **N** | A szokásos módon indítja a rendszert |
   | **R** | Csak jelentést készít; semmit sem változtat |

5. A képernyő egy-két percig fekete maradhat. Ha 5 perc után sem jelenik meg semmi, tartsa lenyomva a bekapcsológombot, húzza ki a pendrive-ot, és kapcsolja be a PC-t a szokásos módon.
6. A Windowsban nyissa meg a pendrive-on a `Scorpions-Rebar-Games.exe` programot. NVIDIA-kártyával kattintson erre: **Bekapcsolás minden játékomnál**. Enélkül az NVIDIA drivere a legtöbb játékban nem használja a nagy ablakot. AMD-kártyával megmutatja, hogy az AMD drivere használja-e.

**Be van kapcsolva?** A *GPU-Z* programban nyissa meg az *Advanced* oldalt, és válassza a *Resizable BAR* pontot: nézze meg az ablak méretét. A program nélkül 256 MB. A méret számít: GTX 16 és RTX 20 kártyáknál az NVIDIA alkalmazása mindig nemet mond, és ez így rendben van.

## Bekapcsolt Secure Boottal

Csak első alkalommal jóvá kell hagynia ennek a projektnek a kulcsát. A kék képernyők angolul vannak:

1. *Security Violation*: nyomjon Entert.
2. *Press any key to perform MOK management*: nyomjon meg egy billentyűt 10 másodpercen belül.
3. Válassza az **Enroll key from disk** pontot, aztán a pendrive-ot, aztán a `scorpions-rebar.cer` fájlt.
4. A kulcs ellenőrzéséhez válassza a **View key 0** pontot. A *[Fingerprint]* alatt ennek kell állnia:

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   Ha nem ez az, ne menjen tovább: válassza a **Continue**, majd a **No** pontot. Ha ez az: nyomjon Entert, válassza a **Continue**, majd a **Yes** pontot.
5. Válassza a **Reboot** pontot, és indítsa újra a pendrive-ról.

## Mire számítson

Ne várjon csodát: van játék, amely gyorsabb lesz, van, amely ugyanolyan marad, és van, amely lassul. A Games programban **A legjobb keresése** többféle beállítással megméri a játékot, és megmondja, melyik a legjobb.

A pendrive-on lévő program egyik játék fájljait és memóriáját sem olvassa vagy módosítja, és drivert sem telepít.

## Ha nem működik

Indítsa újra a pendrive nélkül. Aztán [küldjön nekünk egy jelentést](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose) a pendrive-on lévő `scorpions-rebar.txt` fájllal. Írhat magyarul is. Azt is írja meg, ha működött!

További részletek az angol oldalon: [AMD-kártyák](../README.md#amd-cards), [Secure Boot](../README.md#with-secure-boot-on), [problémák és megoldások](../README.md#if-it-does-not-work).

## Licenc

A kód nyílt, a [GNU GPL 3-as verziója](../LICENSE.md) alatt: ingyen használhatja, megoszthatja, módosíthatja, és saját változatot is közzétehet, mindig ugyanezzel a licenccel és a forráskóddal együtt. A [szerző megnevezésének](../CREDIT.md) minden másolatban és minden módosított változatban benne kell maradnia, és a módosított változatnak jeleznie kell, hogy módosított. Az angol szövegek az irányadók. A megnevezés ez a sor:

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

Hivatalos letöltés csak ennek a projektnek a [Releases](https://github.com/Wallsy19/scorpions-rebar/releases) oldalán van. Ezt a projektet nem az NVIDIA vagy az AMD készítette, nem támogatják és nem hagyták jóvá.
