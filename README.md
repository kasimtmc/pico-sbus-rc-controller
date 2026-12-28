# Pico 2 SBUS RC Araba Kontrolcüsü

**Türkçe** · [English](README.en.md)

**GitHub:** [kasimtmc/pico-sbus-rc-controller](https://github.com/kasimtmc/pico-sbus-rc-controller)
· **İndir:** [son sürüm](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/latest)
· **Lisans:** [GPL-3.0](LICENSE)

SBUS/iBUS çıkışından kumanda kanallarını okuyan, RC arabanın direksiyon
servosunu, ESC'sini, kamera gimbalını, dört köşe WS2812B farlarını ve bir soğutma fanını
süren Raspberry Pi Pico 2 (RP2350) firmware'i.

![Bağlantı şeması](docs/baglanti-semasi.svg)

## Özellikler

- **SBUS okuma:** 100000 baud, 8E2. Sinyal ters çevirme pinin kendisinde yapılır, harici
  inverter gerekmez. Paketler sadece paket arası boşluktan sonra kabul edilir; böylece O4
  açılırken gelen çöp veriden sahte paket çıkmaz.
- **iBUS okuma:** FlySky alıcılar için 115200 baud iBUS (14 kanal), aynı GP5 pininden.
  Protokol kendiliğinden algılanır: kart SBUS ve iBUS'u yarım saniyelik pencerelerle sırayla
  dinler, geçerli paket gelen protokolde kalır, 2 saniye sinyal kesilirse yeniden arar.
  `rx.protocol` ayarıyla SBUS ya da iBUS'a sabitlenebilir.
- **iBUS sensör telemetrisi:** Alıcının SENS portuna (GP1, tek kablo) pil voltajı ve kart
  sıcaklığı gönderilir; değerler vericinin ekranında görünür.
- **Pil voltajı:** GP26'ya bağlanan voltaj bölücüyle ölçülür (`batt.enabled`, `batt.ratio`);
  Durum sayfasında, Cihaz sayfasında ve `picoctl status` satırında görünür.
- **Direksiyon ve ESC:** 50 Hz, 1000–2000 µs. Kanal başına trim, uç nokta ve ters çevirme;
  ileri ve geri için ayrı gaz limiti.
- **Gimbal:** iki eksen (CH7, CH8). İkinci eksen şimdilik kapalıdır ve hiç darbe üretmez.
- **Farlar:** dört köşe, her köşe ayrı pinde WS2812B zinciri. Ön farlar, park ve stop
  lambaları, 1,5 Hz sinyaller ve failsafe'te dörtlü flaşör.
- **Fan:** O4 Air Unit Lite'ı soğutan 5V fan, MOSFET üzerinden 25 kHz PWM ile sürülür. Ya da servo modunda GP0 Arduino Servo kütüphanesi gibi 50 Hz servo sinyali verir; kartı yerinde duran bir servo motoru (ör. [SG90'lı soğutucu](hardware/sogutucu)) doğrudan sürülür.
- **USB protokolü ve ayarlar:** USB seri port üzerinden ikili protokol. Ayarlar çalışma anında
  değiştirilir ve flash'a kaydedilir; `picoctl` aracı canlı durumu da gösterir.

## Güvenlik davranışı

| Durum | Davranış |
|---|---|
| Açılış | Servo ve ESC ilk iş olarak 1500 µs (nötr) alır |
| Bağlantı | Art arda 3 geçerli paket gelince kurulur |
| Gaz kilidi | Gaz çubuğu nötr (±50 µs) görülene kadar ESC'ye 1500 µs gider; sinyal kopup geri gelince de aynı kural geçerlidir. İsteğe bağlı arm anahtarı (`ch.arm`): atanırsa kilit yalnız anahtar üst konumdayken açılır, inince hemen kapanır |
| Failsafe | 100 ms geçerli paket gelmezse ya da failsafe biti gelirse gaz 1500 µs, direksiyon ve gimbal ortaya alınır, dörtlü flaşör yanar. iBUS'ta failsafe biti yoktur: vericide failsafe'i "gönderme yok" ya da gaz nötr olarak ayarla |
| Takılma | Ana döngü 100 ms takılırsa watchdog kartı sıfırlar; PWM durur, ESC kendi failsafe'ine geçer |

Karttaki LED: yavaş yanıp sönme = sinyal yok, sabit = bağlı, hızlı yanıp sönme = failsafe.

## Donanım

- Raspberry Pi Pico 2
- DJI O4 Air Unit Lite + DJI kumanda (SBUS çıkışı için) ya da iBUS çıkışlı bir FlySky alıcı
- İsteğe bağlı: 0–25 V voltaj sensörü modülü (30k/7,5k bölücü) pil ölçümü için
- 2S LiPo, ESC (5V BEC'li), direksiyon servosu, gimbal servoları
- Güç dağıtım kartı (PDB): Matek Mini Power Hub V3.1 (2S'te sadece dağıtım için)
- WS2812B LED'ler, 74AHCT125 seviye dönüştürücü, 330 Ω dirençler, 470–1000 µF kondansatör
- 25–30 mm 5V fan, AO3400 N-MOSFET, 1N5819 diyot, 100 Ω ve 10 kΩ dirençler

### Pinler

| İşlev | Pico 2 pini | Fiziksel pin | Kanal |
|---|---|---|---|
| iBUS sensör hattı (SENS) | GP1 (PIO1) | 2 | — |
| SBUS / iBUS girişi | GP5 (UART1 RX) | 7 | — |
| Fan (MOSFET gate) | GP10 | 14 | — |
| Fan (servo kartı sinyali, servo modu) | GP0 | 1 | — |
| Gimbal 1 | GP12 | 16 | CH7 |
| Gimbal 2 (kapalı) | GP13 | 17 | CH8 |
| Direksiyon servosu | GP14 | 19 | CH1 |
| ESC | GP15 | 20 | CH3 |
| LED ön sol / ön sağ | GP16 / GP17 | 21 / 22 | — |
| LED arka sol / arka sağ | GP18 / GP19 | 24 / 25 | — |
| Pil voltajı (bölücü çıkışı) | GP26 (ADC0) | 31 | — |
| Farlar (anahtar) | — | — | CH5 |
| Sinyaller (3 konum) | — | — | CH6 |

Ayrıntılı bağlantılar, güç dağıtımı ve fan sürücüsü: [docs/baglanti-semasi.md](docs/baglanti-semasi.md)

PDB ve Pico için soket yuvalı 3D baskı kutu: [hardware/kutu](hardware/kutu/README.md)

### Dikkat edilmesi gerekenler

Numaralar şemadaki kırmızı `[n]` işaretleriyle eşleşir.

1. **Fan:** GP10 ile MOSFET gate'i arasına 100 Ω seri direnç koy; gate ile GND arasına 10 kΩ.
2. **Fan:** Fanın artısı 5V rayına, eksisi MOSFET'in drain bacağına bağlanır.
3. **Fan:** MOSFET'in source bacağı GND'ye bağlanır. Fan dönmezse önce 1–3'ü kontrol et.
4. **Fan:** 1N5819 diyot fan uçlarına ters bağlanır: katot fan +, anot fan −.
5. **O4 Air Unit Lite:** Giriş aralığı 3,7–13,2V'tur. 2S bataryadan doğrudan beslenir; 4S ve
   üstünde ayrı regülatör şarttır. Uçuş kontrolcüsünün "DJI" padine bağlamadan önce voltajı ölç.
6. **Pico VSYS:** En fazla 5,5V alır. ESC'nin BEC'i 5V'tan yüksekse Pico ve LED'ler için ayrı
   bir 5V regülatör kullan.
7. **Ortak GND:** ESC, Pico, servolar, O4, 74AHCT125, LED'ler ve fanın GND'leri birleşik olmalı.
8. **Kondansatörler:** LED besleme girişine 470–1000 µF; 74AHCT125'in VCC–GND pinleri arasına
   100 nF.
9. **74AHCT125:** OE pinleri (1, 4, 10, 13) GND'ye bağlanmalı, boşta bırakılmamalı.
10. **LED veri hattı:** 330 Ω dirençleri ve seviye dönüştürücüyü LED girişine yakın koy; veri
    kablosu kısa olsun.
11. **SBUS / iBUS:** Pico'ya güç gelmeden alıcı hattına sinyal verme. FlySky alıcıda GP5'e
    **iBUS servo** çıkışı bağlanır; SENS portu GP1'e gider (ikisi karıştırılmamalı).
12. **Akım bütçesi:** Servolar, LED'ler (%40 parlaklık) ve fan birlikte BEC kapasitesini aşmamalı.
13. **O4 ısınması:** Ünite pervane rüzgârı olmadan ısınır. Fan ve soğutucu kullan, gövdede hava
    alan bir yere monte et.
14. **Batarya eksisi:** ESC içinde batarya − ile BEC − ortaktır; O4'ün güç eksisi PDB − pedine
    bağlanır.
15. **Test:** İlk açılışta ve ayar değişikliklerinden sonra tekerlekler havadayken test et.
16. **PDB (Matek Mini Power Hub V3.1):** Girişi 9–26V'tur (3S–6S). 2S'te 5V/12V BEC'leri regüle
    edemez, o yüzden sadece ped dağıtımı için kullan: batarya → `Batt`, ESC ve O4 → ESC pedleri;
    5V rayı ESC BEC'inden beslenir. 3S'e geçersen PDB'nin 5V çıkışı (3A) Pico, LED'ler ve fanı
    besleyebilir; ESC BEC'i servolarda kalır ve iki 5V kaynağının + uçları birleştirilmez.
    4S ve üstünde O4'ü PDB'nin 12V çıkışından besle.

## Hazır firmware

Derlemeden kullanmak için [Releases](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/latest)
sayfasından son sürümü indir. v0.1.1 dosyaları:

| Dosya | Ne için |
|---|---|
| [`pico-sbus-rc-controller-v0.1.1-pico2.uf2`](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/download/v0.1.1/pico-sbus-rc-controller-v0.1.1-pico2.uf2) | Karta yükleme: BOOTSEL ile sürükle-bırak |
| `…-pico2.elf` | Hata ayıklama (debug probe, GDB) ve `picotool load` |
| `…-pico2.bin` / `…-pico2.hex` | Ham imaj, başka yükleme araçları için |
| `…-pico2.elf.map` | Bellek yerleşimi (bellek kullanımını incelemek için) |
| `SHA256SUMS.txt` | Dosyaların SHA-256 özetleri |

**Yükleme:** BOOTSEL düğmesine basılı tutarak Pico 2'yi tak, açılan `RP2350` sürücüsüne `.uf2`
dosyasını kopyala. Dosyalar sadece **Pico 2** içindir ve varsayılan ayarlarla derlenmiştir (pin ve
kanal tablosu yukarıda). Farklı ayar gerekiyorsa aşağıdaki adımlarla kendin derle.

## Kurulum

```bash
sudo pacman -S --needed arm-none-eabi-gcc arm-none-eabi-newlib cmake
git clone --depth 1 --branch 2.2.0 https://github.com/raspberrypi/pico-sdk.git ~/pico-sdk
git -C ~/pico-sdk submodule update --init --depth 1
```

Yukarıdaki komutlar Arch tabanlı dağıtımlar içindir; diğer sistemlerde aynı araçları kendi paket
yöneticinle kur. `PICO_SDK_PATH` ayarlı değilse `build.sh` `~/pico-sdk` klasörünü kullanır.

Bilgisayar aracı `picoctl` (ve testler) için Rust gerekir: [rustup](https://rustup.rs) ile kur
(`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`).

Seri porta erişim için (`picoctl`, düğmesiz yükleme ve `monitor` bunu ister) kullanıcını `uucp`
grubuna ekle, sonra oturumu kapatıp yeniden aç:

```bash
sudo usermod -aG uucp $USER
```

Seri portların `dialout` grubuna ait olduğu dağıtımlarda (Debian, Ubuntu) bunun yerine o grubu
kullan. Alternatif olarak bir udev kuralı ekleyebilirsin
(`/etc/udev/rules.d/99-pico-rc.rules`, sonra `sudo udevadm control --reload && sudo udevadm trigger`):

```
SUBSYSTEM=="tty", ATTRS{idVendor}=="2e8a", MODE="0666"
```

## Derleme ve yükleme

```bash
./build.sh            # firmware'i derle → build/rc_controller.uf2
./build.sh host       # picoctl'u derle → host/target/release/picoctl
./build.sh app        # masaüstü uygulamasını derle → host/target/release/pico-rc
./build.sh test       # host testlerini çalıştır (C + cargo test)
./build.sh all        # testler + firmware
./build.sh flash      # testler + firmware + karta yükle (picoctl flash)
./build.sh monitor    # canlı durumu izle (picoctl status; Ctrl+C ile çık)
./build.sh clean      # build klasörlerini sil
```

`flash` `picoctl flash` kullanır: çalışan kartı önce protokolle, olmazsa 1200 baud ile BOOTSEL
moduna alır. Olmazsa BOOTSEL düğmesine basılı tutarak kartı takmanı 30 saniye bekler,
`RP2350` sürücüsünü bağlar, `.uf2` dosyasını kopyalar ve kart geri gelince sürümü yazar.
`picoctl` derlenemezse eski bash akışına düşer.

İlk denemelerde ve ayar değişikliklerinden sonra **tekerlekleri havaya kaldır** (dipnot 15).

## Ayarlar (çalışma anında)

Ayarlar firmware'i yeniden derlemeden `picoctl` ile değiştirilir. [src/config.h](src/config.h)
artık sadece **varsayılanları** tutar: flash'ta geçerli bir kayıt yoksa ya da bozuksa bunlar
kullanılır. Pinler, SBUS sabitleri, watchdog süresi ve PWM frekansları derleme zamanında kalır.

```bash
host/target/release/picoctl params          # tüm parametreler ve değerleri
host/target/release/picoctl get steer.trim
host/target/release/picoctl set steer.trim -20
host/target/release/picoctl set led.color.white '#FFFFFF'
host/target/release/picoctl save            # flash'a kaydet
host/target/release/picoctl defaults        # varsayılanları yükle (sonra save)
```

(`picoctl`'u PATH'e koyarsan yalnızca `picoctl ...` yazman yeterli. Port otomatik bulunur;
gerekirse `--port /dev/ttyACM0`.)

**Ayar modu:** `set`, `save`, `defaults`, `reboot` ve `bootsel` komutları kartı kısa süre ayar
moduna alır ve iş bitince çıkar. Bu modda ESC 1500 µs'de sabit ve araç arm değildir; direksiyon,
gimbal ve farlar canlı çalışır, failsafe aynen sürer. Kart ayar moduna sadece araç arm değilse
ya da gaz nötrdeyse girer. Uygulama donarsa ya da USB çıkarılırsa 3 saniyede mod kendiliğinden
kapanır; sonra gaz nötre gelmeden araç kalkmaz. `set` değişikliği RAM'de yapar; kalıcı olması
için `save` gerekir (flash yazması sadece ayar modunda yapılır).

Parametre adları:

| Ad | Ne |
|---|---|
| `ch.steer`, `ch.throttle`, `ch.lights`, `ch.turn`, `ch.gimbal1`, `ch.gimbal2` | Kanal atamaları (0–15, CH1 = 0) |
| `ch.arm` | Arm anahtarı kanalı (0–15; 16 = yok, varsayılan). Atanırsa değer `switch.high` üstündeyken arm olunur |
| `steer.*`, `thr.*` | `trim`, `min`, `max`, `reverse`; gazda ayrıca `fwd_pct`, `rev_pct` (0–100) |
| `gimbal1.*`, `gimbal2.*` | `enabled`, `trim`, `min`, `max`, `reverse` |
| `safety.arm_deadband`, `safety.failsafe_ms`, `safety.link_frames` | Gaz kilidi aralığı, failsafe süresi, bağlantı için paket sayısı |
| `switch.low`, `switch.high` | 3 konumlu anahtar eşikleri (µs) |
| `led.brightness`, `led.blink_ms` | Parlaklık (%) ve sinyal periyodu |
| `led.color.white`, `.park`, `.brake`, `.amber` | Renkler, `#RRGGBB` olarak |
| `led.count.fl`, `.fr`, `.rl`, `.rr` | Köşe başına LED sayısı (0–8) |
| `led.role.<fl/fr/rl/rr>.<0..7>` | LED rolleri (0–2) |
| `fan.duty` | Fan PWM'i (%) |
| `telemetry.rate_hz` | Durum paketi sıklığı (0–50) |
| `rx.protocol` | Alıcı protokolü: 0 otomatik (varsayılan), 1 SBUS, 2 iBUS |
| `batt.enabled` | GP26'da pil ölçümü (varsayılan kapalı: boşta kalan pin anlamsız değer okur) |
| `batt.ratio` | Bölücü oranı ×100 (100–2000, varsayılan 500 = 30k/7,5k modülü). Multimetreyle ölçtüğün voltaja göre ayarla |

Toplam 79 parametre; tam liste, aralıklar ve varsayılanlar için `picoctl params`. Bir kanalda
`min >= max`, gazda 1500'ü dışarıda bırakan bir aralık (`thr.min < 1500 < thr.max` olmalı) ya da
`switch.low >= switch.high` yazmaya çalışırsan cihaz `INVALID_COMBO` ile
reddeder. Bool değerler `true`/`false` yazılır.

## Canlı durum (debug)

`./build.sh monitor` (ya da `picoctl status`) ile varsayılan olarak saniyede 10 satır gelir
(`telemetry.rate_hz`):

```
link=OK arm=1 ch=992,992,172,992,1811,172,992,992,... steer=1500 thr=1000 g1=1500 g2=0 lights=1 turn=L brake=1 cfg=0 sbus=2500/0/100 rx=SBUS batt=7.42 temp=35.1
```

- `link`: `NONE` (sinyal yok) / `OK` / `FAILSAFE`
- `arm`: gaz kilidi açık mı
- `ch`: 16 kanalın ham SBUS değerleri (kalibrasyon için; tipik aralık 172–1811)
- Sonrası çıkışlar: `steer` direksiyon, `thr` gaz, `g1`/`g2` gimbal (µs), `lights` farlar,
  `turn` sinyal (`L`/`R`/`-`), `brake` fren
- `cfg`: kart ayar modunda mı
- `sbus`: alıcı UART'ının sağlam bayt / hatalı bayt / geçerli paket sayıları (adı eski; iBUS'ta da sayar)
- `rx`: çözülen protokol (`SBUS` / `IBUS` / `NONE`: sinyal yok ya da aranıyor)
- `batt`: pil voltajı (V; ölçüm kapalıysa `-`), `temp`: kart sıcaklığı (°C)

USB portu artık sadece ikili protokole aittir; düz metin çıktı yoktur, bu yüzden `cat` ya da
seri terminal anlamlı bir şey göstermez. Gönderim halka tampondan yapılır ve ana döngü hiç
beklemez; port açık bırakılıp okunmasa bile kontrol döngüsü takılmaz.

## Masaüstü uygulaması

`pico-rc`, `picoctl`'un yaptıklarını pencereli arayüzle sunar (Linux ve Windows; arayüz
[KompozR](https://github.com/kasimtmc/KompozR) ile yazıldı, bağlantı yalnız USB üzerindendir).
Beş sayfası var:

- **Durum:** canlı durum, kartlar halinde. Kart takılı değilken pano soluk bir iskelet olarak
  görünür ve üstte "Kartı USB ile bağla" bandı çıkar.
- **Ayarlar:** parametreler gruplu ekranlarda değiştirilir; **Kaydet** flash'a yazar.
- **Profiller:** kartın ayarlarından profil oluşturur ("Karttan oluştur"); içe/dışa aktarma,
  düzenleme, yeniden adlandırma, silme ve "Karta uygula" (önce farkı gösterir) vardır.
- **Firmware:** düğmesiz güncelleme: `.uf2` dosyasını seç, "Güncelle".
- **Cihaz:** kartın sürümü, portu ve bilgileri; yeniden başlatma, BOOTSEL'e alma, koyu tema ve renk kaynağı.

![Kart yokken Durum sayfası](docs/ekran/durum-iskelet.png)

![Firmware sayfası](docs/ekran/firmware.png)

```bash
./build.sh app                   # derle
host/target/release/pico-rc      # çalıştır
```

Linux'ta seri porta erişim için kullanıcının `uucp` (Arch) ya da `dialout` (Debian, Ubuntu)
grubunda olması gerekir; ayrıntı yukarıdaki Kurulum bölümünde. Windows'ta
`cargo build --release -p pico-rc-app` ile derlenir (bu makinede denenmedi).

- **Profiller** `~/.config/pico-rc/profiller/<ad>.json` dosyalarında tutulur (Windows'ta
  platformun yapılandırma klasörü altında `pico-rc\profiller`). Tema seçimi
  `~/.config/pico-rc/ayarlar.json` dosyasındadır.
- **Renk kaynağı:** Cihaz sayfasında Görünüm altında üç seçenek var: Duvar kağıdı, Sistem
  vurgusu, Uygulama. Seçim `ayarlar.json` içinde `renk` olarak (`duvar`, `sistem`, `uygulama`)
  saklanır; yoksa `duvar` sayılır. Masaüstü palet vermiyorsa kayıtlı seçim değişmez, yalnız
  uygulamanın kendi rengi kullanılır.
- **Kart esastır:** bağlanınca uygulama karta kendiliğinden ayar göndermez. Profil yalnız sen
  "Karta uygula" dediğinde uygulanır; kartta olmayan, tipi farklı ya da aralık dışı
  parametreler atlanır ve listelenir.
- **Ayar modu:** Ayarlar sayfasında ilk değişiklikte ya da profil uygularken kart ayar moduna
  alınır (yukarıdaki güvenlik kuralları geçerlidir; araç arm ise reddedilir ve uyarı çıkar).
  Ayarlar sayfasından çıkınca, pencere kapanınca ya da kablo çekilince moddan çıkılır;
  kaydedilmemiş değişiklik varsa önce sorulur.
- Firmware güncellenirken pencere kapatılmak istenirse önce sorulur.

## Proje yapısı

```
src/
  config.h        tüm ayarlar
  sbus.c          SBUS paket çözme ve senkron (donanımdan bağımsız)
  ibus.c          iBUS servo paketi çözme, SBUS ölçeğine çevirme
  ibus_sensor.c   iBUS sensör sorgularına cevap (bul, tip, ölçüm)
  rxsel.c         Alıcı protokolü seçimi ve otomatik algılama
  sensors.c       ADC'den pil voltajı ve sıcaklık, pil filtresi
  control.c       kanal eşleme, trim/limit, failsafe, gaz kilidi, gimbal (donanımdan bağımsız)
  lights.c        far renkleri ve durum LED'i (donanımdan bağımsız)
  settings.c, params.c, store.c   çalışma anı ayarları, parametre tablosu, flash kaydı
  crc.c, cobs.c, frame.c, proto.c USB çerçeveleme ve mesaj işleyici (donanımdan bağımsız)
  fan.c           fan PWM seviyesi (donanımdan bağımsız)
  hw_rx.c         UART1 kurulumu (SBUS/iBUS) ve bayt okuma
  hw_ibus_sens.c  iBUS sensör hattı, PIO1 ve kesme (ibus_sens.pio)
  hw_adc.c        GP26 ve iç sıcaklık sensörü okuma
  hw_usb.c, hw_flash.c  USB CDC ve flash erişimi
  hw_pwm.c        servo, ESC, gimbal ve fan PWM'i
  hw_ws2812.c     4 PIO hattıyla WS2812B sürücüsü (ws2812.pio)
  main.c          ana döngü
test/             host testleri (gcc + ctest)
host/             bilgisayar tarafı (Rust): picolink (kütüphane), picoctl (komut satırı)
  app/            masaüstü uygulaması pico-rc (KompozR, Material 3)
docs/             bağlantı şeması, tasarım belgesi
hardware/kutu/    PDB + Pico için 3D baskı kutu (Sculta kaynağı ve STL'ler)
build.sh          derleme / test / yükleme betiği
```

Donanımdan bağımsız modüller bilgisayarda test edilir. Donanım katmanı ince tutuldu ve
sadece bu modülleri Pico'ya bağlar.

## Lisans

Copyright (C) 2026 Kasim

Bu proje [GNU General Public License v3.0](LICENSE) ile lisanslanmıştır. Kodu kullanabilir,
değiştirebilir ve dağıtabilirsin; değiştirilmiş hâlini dağıtırsan kaynak kodunu da aynı
lisansla açman gerekir.

`src/ws2812.pio` ve `src/ibus_sens.pio`, Raspberry Pi'nin pico-examples deposundaki örneklere dayanır ve orijinal
BSD-3-Clause lisansı ile telif notunu korur. Pico SDK kendi lisansıyla (BSD-3-Clause) ayrıca
dağıtılır ve bu depoya dahil değildir.
