# Scorpion's Rebar：NVIDIA、AMD、Intel ArcのカードでResizable BARを使う

[English](../README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · [Türkçe](README.tr.md) · [Français](README.fr.md) · **日本語** · [Magyar](README.hu.md)

> これは短い版です。すべての情報は[英語のページ](../README.md)にあり、常にそちらが最新です。バージョン1.9.3から、セットアップとGamesプログラムは日本語でも表示されます。Windowsの言語に合わせて表示され、右上のリストで別の言語も選べます。USBメモリ自体の画面は英語です。

**日本語がわかる方、ご協力ください！** このページはまだ日本語話者による確認を受けていないため、すべてが正しいとは言い切れません。よろしければ[修正にご協力ください](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml)。おかしい文と、自然な言い方を送っていただくだけで十分です。プログラミングの知識は不要です。

BIOSで対応できない場合でも、USBメモリ1本で**NVIDIA**と**AMD**のカードのResizable BARを使えるようにします。**書き換えは一切ありません**。BIOSの改造も、カードへの変更もしません。USBメモリの小さなプログラムが大きなウィンドウを開き、その後WindowsまたはLinuxを起動します。

- **すべてのゲームとプログラムが対象**で、再起動するまで有効です。PCの電源を入れるたびに、USBメモリから起動してください。
- **簡単に元に戻せます。** USBメモリなしで再起動すれば、大きなウィンドウはなくなります。残るのは、ご自分で変更したグラフィックドライバーの設定だけで、それも元に戻せます。
- **Secure Boot（セキュア ブート）がオフでもオンでも使えます。**
- **無料です。**

**[最新版をダウンロード](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> 何も書き換えないため、書き換えの失敗でマザーボードが使えなくなることはありません。私自身のPCでも使っており、これまでに故障の報告はありません。起動がうまくいかない場合は、電源ボタンを長押しして電源を切り、USBメモリを抜いて、いつもどおりPCの電源を入れてください。BIOSの画面も出ず真っ黒なままの場合は、電源ケーブルを30秒間抜いてください。先に作業を保存し、BitLockerを使っている場合は回復キーを手元に用意してください。[始める前に](#始める前に)をお読みください。

## 自分のカードで使えますか？

| 状態 | カード |
|---|---|
| ✅ 動作します（私たちまたは利用者が確認済み） | GTX 1650、GTX 1660 Super、GTX 1660 Ti、RTX 2060 6 GB、RTX 2060 12 GB、RTX 2060 Super、RTX 2070、RTX 2070 Super、RTX 2080 Super、RTX 2080 Ti、RTX 3060 12 GB、RTX 5060 Ti 16 GB、GTX 1050 Ti、GTX 1060 6 GB、GTX 1070、GTX 1080、GTX 1080 Ti、Titan Xp、AMD RX 6750 GRE 12 GB、AMD RX 7600、AMD RX 6600、AMD RX 6600M、AMD RX 5500 XT、AMD RX 580、AMD RX 560 4 GB、AMD RX 470、AMD RX Vega 56 |
| 🟡 まだ試されていません。結果をお知らせください | その他のRTX 20とGTX 16。BIOSにResizable BARの項目がないマザーボードでのRTX 30・40・50、AMD RX 400～RX 9000、RX Vega、Radeon VII。その他のGTX 10とTitan Vはバージョン1.9.3以降のみ |
| ❌ 使えません | GTX 900以前、AMD R9・R7以前、CPU内蔵グラフィックス、UEFIのないマザーボード |

まだ試されていないカードの場合は、最初に**R**を押してください。レポートを作るだけで、何も変更しません。よろしければ[レポートを送ってください](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose)。

RTX 30以降またはAMDのカードで、BIOSにResizable BARの項目がある場合は、その項目を使ってください。USBメモリは必要ありません。

## 始める前に

- BIOSの設定で**Above 4G Decodingをオンにしてください**。その項目がなくても、Windowsを使うデスクトップPCなら、バージョン1.9.3で動く場合があります。
- PCがUEFIで起動できる必要があります。Windowsが古い方式でインストールされている場合（`msinfo32`の「BIOS モード」が*UEFI*ではない場合）も、ほとんどのマザーボードで使えます。足りない起動ファイルはセットアップが追加します。
- **BitLockerまたはデバイスの暗号化：** **回復キー**を手元に用意してください。Windowsが入力を求めることがあります。
- ⚠️ **セットアップでUSBメモリを選ぶと、その中身はすべて消去されます。**

## 使い方

1. [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest)から`Scorpions-Rebar-<version>-Setup.exe`をダウンロードして開きます（Windows 10と11）。セットアップには有料の証明書がないため、*WindowsによってPCが保護されました*のような警告が出ることがあります。*詳細情報*、*実行*の順にクリックしてください。
2. USBメモリを選び、**作成**をクリックします。Secure Bootがオンかオフかに応じて、セットアップが合う版を選び、次にすることを案内します。RX 400、RX 500、RX Vega、Radeon VIIの場合は、AMDのドライバーに必要な設定をオンにするかどうかも確認します。*はい*をクリックしてください。
3. 再起動して起動メニューを開き（GigabyteはF12、ASUSはF8、MSIとASRockはF11）、USBメモリの`UEFI:`の行を選びます。
4. キーを押します：

   | キー | 動作 |
   |---|---|
   | **Enter**（または10秒待つ） | 大きなウィンドウでシステムを起動 |
   | **N** | いつもどおりシステムを起動 |
   | **R** | レポートを作るだけで、何も変更しない |

5. 画面が1～2分暗いままになることがあります。5分経っても何も表示されない場合は、電源ボタンを長押しして電源を切り、USBメモリを抜いて、いつもどおりPCの電源を入れてください。
6. Windowsで、USBメモリの`Scorpions-Rebar-Games.exe`を開きます。NVIDIAのカードでは**すべてのゲームでオンにする**をクリックしてください。そうしないと、NVIDIAのドライバーはほとんどのゲームで大きなウィンドウを使いません。AMDのカードでは、AMDのドライバーが使っているかどうかが表示されます。

**オンになっていますか？** *GPU-Z*で*Advanced*を開き、*Resizable BAR*を選んで、ウィンドウのサイズを確認してください。このプログラムなしでは256 MBです。大事なのはサイズです。GTX 16とRTX 20では、NVIDIAのアプリは常に「いいえ」と表示しますが、それで正常です。

## Secure Bootがオンの場合

初回だけ、このプロジェクトの鍵を承認する必要があります。青い画面は英語です：

1. *Security Violation*：Enterを押します。
2. *Press any key to perform MOK management*：10秒以内にキーを押します。
3. **Enroll key from disk**、USBメモリ、`scorpions-rebar.cer`の順に選びます。
4. **View key 0**を選んで鍵を確認します。*[Fingerprint]*の下が次のとおりでなければなりません：

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   違う場合は先に進まず、**Continue**、**No**の順に選んでください。同じ場合は、Enterを押し、**Continue**、**Yes**の順に選びます。
5. **Reboot**を選び、もう一度USBメモリから起動します。

## 期待できること

奇跡は期待しないでください。速くなるゲームも、変わらないゲームも、遅くなるゲームもあります。Gamesプログラムの**最適を探す**は、いくつかの設定でゲームを測定し、どれが最も良いかをお知らせします。

USBメモリのプログラムは、ゲームのファイルやメモリを読み取ったり変更したりせず、ドライバーもインストールしません。

## うまくいかない場合

USBメモリなしで再起動してください。その後、USBメモリの`scorpions-rebar.txt`を付けて[レポートを送ってください](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose)。日本語で書いてかまいません。うまくいった場合もぜひお知らせください！

詳しくは英語のページをご覧ください：[AMDのカード](../README.md#amd-cards)、[Secure Boot](../README.md#with-secure-boot-on)、[問題と解決方法](../README.md#if-it-does-not-work)。

## ライセンス

[GNU GPL バージョン3](../LICENSE.md)のオープンソースです。無料で使用、共有、変更でき、同じライセンスでソースコードを付ければ、ご自分の版を公開することもできます。[クレジット](../CREDIT.md)は、すべてのコピーと変更版に残す必要があり、変更版にはその旨を明記する必要があります。正式なものは英語の文章です。クレジットは次の行です：

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

公式のダウンロードは、このプロジェクトの[Releases](https://github.com/Wallsy19/scorpions-rebar/releases)ページだけです。NVIDIAとAMDは、このプロジェクトの作成、支援、承認に関わっていません。
