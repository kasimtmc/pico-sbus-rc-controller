# Pico 2 SBUS RC Araba Kontrolcüsü

**Türkçe** · [English](README.en.md)

**GitHub:** [kasimtmc/pico-sbus-rc-controller](https://github.com/kasimtmc/pico-sbus-rc-controller)
· **İndir:** [son sürüm](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/latest)
· **Lisans:** [GPL-3.0](LICENSE)

DJI O4 Air Unit'in SBUS çıkışından kumanda kanallarını okuyan, RC arabanın direksiyon
servosunu, ESC'sini, kamera gimbalını, dört köşe WS2812B farlarını ve O4 soğutma fanını
süren Raspberry Pi Pico 2 (RP2350) firmware'i.

![Bağlantı şeması](docs/baglanti-semasi.svg)

## Özellikler

- **SBUS okuma:** 100000 baud, 8E2. Sinyal ters çevirme pinin kendisinde yapılır, harici
  inverter gerekmez. Paketler sadece paket arası boşluktan sonra kabul edilir; böylece O4
  açılırken gelen çöp veriden sahte paket çıkmaz.
- **Direksiyon ve ESC:** 50 Hz, 1000–2000 µs. Kanal başına trim, uç nokta ve ters çevirme;
  ileri ve geri için ayrı gaz limiti.
- **Gimbal:** iki eksen (CH7, CH8). İkinci eksen şimdilik kapalıdır ve hiç darbe üretmez.
- **Farlar:** dört köşe, her köşe ayrı pinde WS2812B zinciri. Ön farlar, park ve stop
  lambaları, 1,5 Hz sinyaller ve failsafe'te dörtlü flaşör.
- **Fan:** O4 Air Unit Lite'ı soğutan 5V fan, MOSFET üzerinden 25 kHz PWM ile sürülür.
- **Debug:** USB seri porttan saniyede 10 satır kanal ve çıkış bilgisi.

## Güvenlik davranışı

| Durum | Davranış |
|---|---|
| Açılış | Servo ve ESC ilk iş olarak 1500 µs (nötr) alır |
| Bağlantı | Art arda 3 geçerli paket gelince kurulur |
| Gaz kilidi | Gaz çubuğu nötr (±50 µs) görülene kadar ESC'ye 1500 µs gider; sinyal kopup geri gelince de aynı kural geçerlidir |
| Failsafe | 100 ms geçerli paket gelmezse ya da failsafe biti gelirse gaz 1500 µs, direksiyon ve gimbal ortaya alınır, dörtlü flaşör yanar |
| Takılma | Ana döngü 100 ms takılırsa watchdog kartı sıfırlar; PWM durur, ESC kendi failsafe'ine geçer |

Karttaki LED: yavaş yanıp sönme = sinyal yok, sabit = bağlı, hızlı yanıp sönme = failsafe.

## Donanım

- Raspberry Pi Pico 2
- DJI O4 Air Unit Lite + DJI kumanda (SBUS çıkışı için)
- 2S LiPo, ESC (5V BEC'li), direksiyon servosu, gimbal servoları
- Güç dağıtım kartı (PDB): Matek Mini Power Hub V3.1 (2S'te sadece dağıtım için)
- WS2812B LED'ler, 74AHCT125 seviye dönüştürücü, 330 Ω dirençler, 470–1000 µF kondansatör
- 25–30 mm 5V fan, AO3400 N-MOSFET, 1N5819 diyot, 100 Ω ve 10 kΩ dirençler

### Pinler

| İşlev | Pico 2 pini | Fiziksel pin | Kanal |
|---|---|---|---|
| SBUS girişi | GP5 (UART1 RX) | 7 | — |
| Fan (MOSFET gate) | GP10 | 14 | — |
| Gimbal 1 | GP12 | 16 | CH7 |
| Gimbal 2 (kapalı) | GP13 | 17 | CH8 |
| Direksiyon servosu | GP14 | 19 | CH1 |
| ESC | GP15 | 20 | CH3 |
| LED ön sol / ön sağ | GP16 / GP17 | 21 / 22 | — |
| LED arka sol / arka sağ | GP18 / GP19 | 24 / 25 | — |
| Farlar (anahtar) | — | — | CH5 |
| Sinyaller (3 konum) | — | — | CH6 |

Ayrıntılı bağlantılar, güç dağıtımı ve fan sürücüsü: [docs/baglanti-semasi.md](docs/baglanti-semasi.md)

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
11. **SBUS:** Pico'ya güç gelmeden SBUS hattına sinyal verme.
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

Seri porta erişim için (karta düğmesiz yükleme ve `monitor` bunu ister) kullanıcını `uucp`
grubuna ekle, sonra oturumu kapatıp yeniden aç:

```bash
sudo usermod -aG uucp $USER
```

Seri portların `dialout` grubuna ait olduğu dağıtımlarda bunun yerine o grubu kullan.

## Derleme ve yükleme

```bash
./build.sh            # firmware'i derle → build/rc_controller.uf2
./build.sh test       # host testlerini çalıştır
./build.sh all        # testler + firmware
./build.sh flash      # testler + firmware + karta yükle
./build.sh monitor    # USB seri porttan debug çıktısını izle (Ctrl+C ile çık)
./build.sh clean      # build klasörlerini sil
```

`flash` önce çalışan kartı 1200 baud ile BOOTSEL moduna almayı dener. Seri porta erişim
yoksa BOOTSEL düğmesine basılı tutarak kartı takmanı 30 saniye bekler, `RP2350` sürücüsünü
bağlar ve `.uf2` dosyasını kopyalar.

İlk denemelerde ve ayar değişikliklerinden sonra **tekerlekleri havaya kaldır** (dipnot 15).

## Ayarlar

Tüm ayarlar [src/config.h](src/config.h) içindedir:

- **Kanallar:** `CH_STEER`, `CH_THROTTLE`, `CH_LIGHTS`, `CH_TURN`, `CH_GIMBAL1`, `CH_GIMBAL2`
  (0 tabanlı: CH1 = 0)
- **Servo ve ESC:** `*_TRIM_US`, `*_MIN_US`, `*_MAX_US`, `*_REVERSE`
- **Gaz limiti:** `THROTTLE_FWD_PCT`, `THROTTLE_REV_PCT` (en fazla 100)
- **Gimbal:** `GIMBAL1_ENABLED`, `GIMBAL2_ENABLED`
- **Farlar:** köşe başına LED sayısı ve rolleri (`CORNER_LED_COUNT`, `CORNER_ROLES`),
  parlaklık (`LED_BRIGHTNESS_PCT`, varsayılan %40), renkler
- **Fan:** `FAN_DUTY_PCT`
- **Debug:** `DEBUG_PRINT_ENABLED`, `DEBUG_PRINT_MS`

Uç noktalar 1000–2000 µs dışındaysa ya da gaz limiti %100'ü aşıyorsa derleme hata vererek
durur.

## Debug çıktısı

`./build.sh monitor` ile her 100 ms'de bir şu satır gelir:

```
link=OK arm=1 ch=992,992,172,992,1811,172,992,992,... steer=1500 thr=1000 g1=1500 g2=0 lights=1 turn=L brake=1
```

- `link`: `NONE` (sinyal yok) / `OK` / `FAILSAFE`
- `arm`: gaz kilidi açık mı
- `ch`: 16 kanalın ham SBUS değerleri (kalibrasyon için; tipik aralık 172–1811)
- Sonrası çıkışlar: `steer` direksiyon, `thr` gaz, `g1`/`g2` gimbal (µs), `lights` farlar,
  `turn` sinyal (`L`/`R`/`-`), `brake` fren

Satırlar sadece seri port açıkken yazılır. USB yazımı en fazla 2 ms bekler, böylece port
açık bırakılıp okunmasa bile kontrol döngüsü takılmaz.

## Proje yapısı

```
src/
  config.h        tüm ayarlar
  sbus.c          SBUS paket çözme ve senkron (donanımdan bağımsız)
  control.c       kanal eşleme, trim/limit, failsafe, gaz kilidi, gimbal (donanımdan bağımsız)
  lights.c        far renkleri ve durum LED'i (donanımdan bağımsız)
  debug.c         debug satırı biçimleme (donanımdan bağımsız)
  fan.c           fan PWM seviyesi (donanımdan bağımsız)
  hw_sbus.c       UART1 kurulumu ve bayt okuma
  hw_pwm.c        servo, ESC, gimbal ve fan PWM'i
  hw_ws2812.c     4 PIO hattıyla WS2812B sürücüsü (ws2812.pio)
  main.c          ana döngü
test/             host testleri (gcc + ctest)
docs/             bağlantı şeması, tasarım belgesi
build.sh          derleme / test / yükleme betiği
```

Donanımdan bağımsız modüller bilgisayarda test edilir. Donanım katmanı ince tutuldu ve
sadece bu modülleri Pico'ya bağlar.

## Lisans

Copyright (C) 2026 Kasim

Bu proje [GNU General Public License v3.0](LICENSE) ile lisanslanmıştır. Kodu kullanabilir,
değiştirebilir ve dağıtabilirsin; değiştirilmiş hâlini dağıtırsan kaynak kodunu da aynı
lisansla açman gerekir.

`src/ws2812.pio`, Raspberry Pi'nin pico-examples deposundaki örneğe dayanır ve orijinal
BSD-3-Clause lisansı ile telif notunu korur. Pico SDK kendi lisansıyla (BSD-3-Clause) ayrıca
dağıtılır ve bu depoya dahil değildir.
