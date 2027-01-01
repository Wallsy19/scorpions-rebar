# Scorpion's Rebar: NVIDIA, AMD ve Intel Arc ekran kartları için Resizable BAR

[English](../README.md) · [简体中文](README.zh-CN.md) · [Español](README.es.md) · [Português (Brasil)](README.pt-BR.md) · [Русский](README.ru.md) · **Türkçe** · [Français](README.fr.md) · [日本語](README.ja.md) · [Magyar](README.hu.md)

> Bu kısa bir sürümdür. [İngilizce sayfada](../README.md) her şey vardır ve en güncel olan odur. 1.8.0 sürümünden itibaren kurulum programı ve Games programı Windows'un dilini kullanır; sağ üstteki listeden başka bir dil seçebilirsiniz. USB belleğin kendi ekranı İngilizcedir.

**Türkçe biliyor musunuz? Bize yardım edin!** Bu sayfayı henüz ana dili Türkçe olan biri kontrol etmedi, bu yüzden her şeyin doğru olduğundan emin olamıyoruz. İsterseniz [düzeltmemize yardım edin](https://github.com/Wallsy19/scorpions-rebar/issues/new?template=translation.yml): yanlış cümleyi ve sizin önerinizi göndermeniz yeterli. Programlama bilmeniz gerekmez.

Tek bir USB bellek, BIOS'un yapamadığı durumlarda **NVIDIA** ve **AMD** ekran kartlarında Resizable BAR'ı açar. **Hiçbir şey flaşlanmaz**: değiştirilmiş BIOS yok, ekran kartında değişiklik yok. USB bellekteki küçük program büyük pencereyi açar, sonra Windows'u veya Linux'u başlatır.

- **Bütün oyunlar ve programlar için geçerlidir**, bilgisayarı yeniden başlatana kadar. Bilgisayarı her açtığınızda USB bellekten başlatın.
- **Geri alması kolaydır.** USB bellek olmadan yeniden başlatın, büyük pencere kapanır. Yalnızca değiştirdiğiniz ekran kartı sürücüsü ayarları, siz geri alana kadar kalır.
- **Secure Boot (Güvenli Önyükleme) kapalıyken de açıkken de çalışır.**
- **Ücretsizdir.**

**[En son sürümü indirin](https://github.com/Wallsy19/scorpions-rebar/releases/latest)**

> [!NOTE]
> Hiçbir şey flaşlanmaz, bu yüzden hatalı bir flaşlama anakartınızı bozamaz. Kendi bilgisayarımda da kullanıyorum ve şimdiye kadar kimse bir hasar bildirmedi. Bir başlatma ters giderse güç düğmesini basılı tutun, USB belleği çıkarın ve bilgisayarı her zamanki gibi açın. Ekran BIOS görüntüsü bile gelmeden siyah kalırsa güç kablosunu 30 saniye çekin. Önce çalışmalarınızı kaydedin; BitLocker kullanıyorsanız kurtarma anahtarınızı hazır bulundurun. Lütfen [Başlamadan önce](#başlamadan-önce) bölümünü okuyun.

## Benim kartımda çalışır mı?

| Durum | Ekran kartı |
|---|---|
| ✅ Çalışıyor (biz veya kullanıcılar denedi) | GTX 1650, GTX 1660 Super, GTX 1660 Ti, RTX 2060 6 GB, RTX 2060 12 GB, RTX 2060 Super, RTX 2070, RTX 2070 Super, RTX 2080 Super, RTX 2080 Ti, RTX 3060 12 GB, RTX 5060 Ti 16 GB, GTX 1050 Ti, GTX 1060 6 GB, GTX 1070, GTX 1080, GTX 1080 Ti, Titan Xp, AMD RX 6750 GRE 12 GB, AMD RX 7600, AMD RX 6600, AMD RX 6600M, AMD RX 5500 XT, AMD RX 580, AMD RX 560 4 GB, AMD RX 470, AMD RX Vega 56 |
| 🟡 Henüz denenmedi: sonucu lütfen bize yazın | Diğer RTX 20 ve GTX 16 kartları; BIOS'unda Resizable BAR ayarı olmayan anakartlarda RTX 30, 40, 50 ve AMD RX 400 – RX 9000, RX Vega, Radeon VII; diğer GTX 10 kartları ve Titan V, yalnızca 1.9.3 sürümünden itibaren |
| ❌ Mümkün değil | GTX 900 ve daha eskiler; AMD R9, R7 ve daha eskiler; işlemcinin içindeki grafik birimi; UEFI'si olmayan anakartlar |

Kartınız henüz denenmedi mi? İlk seferde **R** tuşuna basın: yalnızca bir rapor oluşturur, hiçbir şeyi değiştirmez. Lütfen raporu [bize gönderin](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose).

RTX 30 veya daha yeni bir kartınız ya da AMD kartınız varsa ve BIOS'unuzda Resizable BAR ayarı bulunuyorsa o ayarı kullanın: USB belleğe gerek yoktur.

## Başlamadan önce

- BIOS ayarlarında **Above 4G Decoding seçeneğini açın**. Böyle bir ayar yok mu? Masaüstü bilgisayarda artık her zaman gerekmiyor: Windows'ta 1.9.3 sürümü onsuz da çalışabilir.
- Bilgisayar UEFI ile başlayabilmelidir. Windows eski yöntemle kurulduysa (`msinfo32` içindeki BIOS modu *UEFI* değilse) çoğu anakartta yine çalışır: kurulum programı eksik başlangıç dosyalarını ekler.
- **BitLocker veya cihaz şifrelemesi:** **kurtarma anahtarınızı** hazır bulundurun, Windows isteyebilir.
- ⚠️ **Kurulum programında bir USB bellek seçerseniz içindeki her şey silinir.**

## Nasıl kullanılır?

1. [Releases](https://github.com/Wallsy19/scorpions-rebar/releases/latest) sayfasından `Scorpions-Rebar-<version>-Setup.exe` dosyasını indirip açın (Windows 10 ve 11). Programın ücretli bir sertifikası olmadığı için Windows *Windows bilgisayarınızı korudu* gibi bir uyarı gösterebilir: *Ek bilgi*, ardından *Yine de çalıştır* seçeneğine tıklayın.
2. USB belleğinizi seçin ve **Oluştur** düğmesine tıklayın. Program, Secure Boot'un açık veya kapalı olmasına göre doğru sürümü kendisi seçer ve sonra ne yapacağınızı söyler. RX 400, RX 500, RX Vega veya Radeon VII kartlarda AMD sürücüsünün ihtiyaç duyduğu ayarı açıp açmayacağını da sorar: *Evet* deyin.
3. Bilgisayarı yeniden başlatın, önyükleme menüsünü açın (Gigabyte'ta F12, ASUS'ta F8, MSI ve ASRock'ta F11) ve USB belleğin `UEFI:` satırını seçin.
4. Bir tuşa basın:

   | Tuş | Ne yapar |
   |---|---|
   | **Enter** (veya 10 saniye bekleyin) | Sistemi büyük pencereyle başlatır |
   | **N** | Sistemi her zamanki gibi başlatır |
   | **R** | Yalnızca bir rapor oluşturur, hiçbir şeyi değiştirmez |

5. Ekran bir iki dakika karanlık kalabilir. 5 dakika sonra hâlâ görüntü yoksa güç düğmesini basılı tutun, USB belleği çıkarın ve bilgisayarı her zamanki gibi açın.
6. Windows'ta USB bellekteki `Scorpions-Rebar-Games.exe` dosyasını açın. NVIDIA kartınız varsa **Bütün oyunlarım için aç** düğmesine tıklayın: yoksa NVIDIA sürücüsü oyunların çoğunda büyük pencereyi kullanmaz. AMD kartınız varsa program, AMD sürücüsünün pencereyi kullanıp kullanmadığını gösterir.

**Açık mı?** *GPU-Z* programında *Advanced* sayfasını açıp *Resizable BAR* seçin ve pencerenin boyutuna bakın. Program olmadan 256 MB'tır. Önemli olan boyuttur: GTX 16 ve RTX 20 kartlarda NVIDIA uygulaması her zaman "hayır" der, bu normaldir.

## Secure Boot açıkken

Yalnızca ilk seferde bu projenin anahtarını onaylamanız gerekir. Mavi ekranlar İngilizcedir:

1. *Security Violation*: Enter'a basın.
2. *Press any key to perform MOK management*: 10 saniye içinde bir tuşa basın.
3. **Enroll key from disk** seçin, sonra USB belleği, sonra `scorpions-rebar.cer` dosyasını seçin.
4. Anahtarı kontrol etmek için **View key 0** seçin. *[Fingerprint]* altında şu yazmalıdır:

   ```
   d6 a7 e5 2c 84 6c a2 80 67 7f
   ed 4c 03 9e 1a f9 ba b5 de 8d
   ```

   Aynı değilse durun: **Continue**, ardından **No** seçin. Aynıysa Enter'a basın, **Continue**, ardından **Yes** seçin.
5. **Reboot** seçin ve yeniden USB bellekten başlatın.

## Ne beklemelisiniz?

Mucize beklemeyin: bazı oyunlar hızlanır, bazıları değişmez, bazıları yavaşlar. Games programındaki **En iyisini bul** düğmesi bir oyunu farklı ayarlarla ölçer ve hangisinin en iyi olduğunu söyler.

USB bellekteki program hiçbir oyunun dosyalarını veya belleğini okumaz ya da değiştirmez ve sürücü kurmaz.

## Çalışmazsa

USB bellek olmadan yeniden başlatın. Sonra USB bellekteki `scorpions-rebar.txt` dosyasıyla birlikte [bize bir rapor gönderin](https://github.com/Wallsy19/scorpions-rebar/issues/new/choose). Türkçe yazabilirsiniz. Çalıştıysa da lütfen haber verin!

Ayrıntılar İngilizce sayfada: [AMD kartları](../README.md#amd-cards), [Secure Boot](../README.md#with-secure-boot-on), [sorunlar ve çözümleri](../README.md#if-it-does-not-work).

## Lisans

[GNU GPL sürüm 3](../LICENSE.md) lisanslı açık kaynaklı bir programdır: ücretsiz kullanabilir, paylaşabilir, değiştirebilir ve kendi sürümünüzü yayımlayabilirsiniz; ancak aynı lisansla ve kaynak koduyla birlikte. [Kaynak gösterme satırı](../CREDIT.md) her kopyada ve her değiştirilmiş sürümde kalmalı, değiştirilmiş bir sürüm de değiştirildiğini belirtmelidir. Geçerli olan İngilizce metinlerdir. Kaynak gösterme satırı şudur:

```
Scorpion's Rebar by Wallsy: https://github.com/Wallsy19/scorpions-rebar
```

Tek resmî indirme yeri bu projenin [Releases](https://github.com/Wallsy19/scorpions-rebar/releases) sayfasıdır. Bu proje NVIDIA veya AMD tarafından yapılmamış, desteklenmemiş ve onaylanmamıştır.
