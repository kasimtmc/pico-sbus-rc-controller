# SBUS RC Araba Kontrolcüsü — Tasarım

Tarih: 2026-12-25 · Donanım: Raspberry Pi Pico 2 (RP2350)

## Amaç

DJI O4 hava ünitesinin SBUS çıkışından kumanda kanallarını okuyup bir RC arabanın
direksiyon servosunu ve ESC'sini sürmek; ayrıca WS2812B adresli LED'lerle ön/arka far,
sinyal ve stop lambası yapmak. Kart "düz aktarım" yapar: karışım, sürüş modu, kablosuz
ayar yok.

## Hedefler / Hedef dışı / Başarısızlık sayılacaklar

- **Hedef:** Gecikmesiz kanal aktarımı, güvenli failsafe, kumandadan kontrol edilen farlar.
- **Hedef dışı:** Wi-Fi/telefon ayarı, telemetri, sürüş modları, gyro/stabilizasyon.
- **Başarısızlık (çalışsa bile):** Sinyal kopunca arabanın gitmeye devam etmesi; açılışta
  gaz çubuğu nötr değilken arabanın kalkması; LED efektlerinin kanal aktarımını geciktirmesi.

## Yaklaşımlar

1. **C/C++ Pico SDK, tek ana döngü — SEÇİLEN.** SBUS donanım UART'tan, servo/ESC donanım
   PWM'den, WS2812B PIO'dan sürülür; CPU sadece paket çözer ve değer yazar. Zamanlama
   deterministik, SDK'da UART ters çevirme ve ws2812 PIO örneği hazır.
2. **MicroPython.** Hızlı yazılır ama çöp toplayıcı duraklamaları failsafe/zamanlamayı
   belirsizleştirir; SBUS çözümü Python'da yavaş.
3. **Rust (embassy-rp).** Modern ve güvenli, ama RP2350 desteği daha yeni ve kurulum ağır;
   bu boyutta bir proje için kazancı az.

Seçim kullanıcı tarafından tasarımcıya bırakıldı; 1 numara seçildi.

## Donanım ve pinler

| İşlev | Pin | Not |
|---|---|---|
| SBUS girişi | GP5 (UART1 RX) | `gpio_set_inover` ile ters çevrilir, harici inverter yok |
| Direksiyon servo | GP14 (PWM7 A) | 50 Hz |
| ESC | GP15 (PWM7 B) | 50 Hz |
| Gimbal servo 1 | GP12 (PWM6 A) | 50 Hz |
| Gimbal servo 2 | GP13 (PWM6 B) | 50 Hz, şimdilik kapalı |
| O4 soğutma fanı | GP10 (PWM5 A) | 25 kHz, N-MOSFET üzerinden |
| WS2812B ön sol | GP16 (PIO0 SM0) | her hatta 330 Ω seri direnç |
| WS2812B ön sağ | GP17 (PIO0 SM1) | |
| WS2812B arka sol | GP18 (PIO0 SM2) | |
| WS2812B arka sağ | GP19 (PIO0 SM3) | |
| Durum LED'i | Dahili LED | |

- **Besleme:** ESC BEC 5V → Pico VSYS, servolar, fan ve LED şeridi. O4 Air Unit Lite (3,7–13,2V) 2S bataryadan doğrudan. Şerit girişine 470–1000 µF kondansatör.
- **Seviye:** 3.3V veri 5V WS2812B için sınırda; önerilen tek bir 74AHCT125 — 4 kanalı
  olduğu için dört köşe hattını birden çevirir. Kısa kabloda doğrudan da çoğunlukla çalışır.
- **Akım:** Yazılımda global parlaklık sınırı (varsayılan %40). LED sayısı × parlaklık BEC
  kapasitesini aşmamalı (WS2812B tam beyazda ~60 mA/LED).
- Tüm GND'ler ortak.

## Kanal düzeni (config.h'de değiştirilebilir)

| Kanal | İşlev |
|---|---|
| CH1 | Direksiyon |
| CH3 | Gaz |
| CH5 (2 konum) | Farlar açık/kapalı |
| CH6 (3 konum) | Sinyal: sol / kapalı / sağ |
| CH7 | Gimbal eksen 1 |
| CH8 | Gimbal eksen 2 (şimdilik kapalı) |

SBUS değer aralığı 172–1811 → 1000–2000 µs, sınırlandırılmış (clamp).

## Davranış

**SBUS:** 100000 baud, 8E2, 25 baytlık paket (0x0F başlık, 0x00 bitiş), 16 kanal × 11 bit,
bayrak baytında frame-lost ve failsafe bitleri. Bozuk/eksik paket atılır, yeniden senkron
başlık baytından yapılır.

**Servo/ESC:**
- Trim, uç noktalar, yön ters çevirme kanal başına sabit (config.h).
- Gaz limiti: ileri ve geri için ayrı yüzde (varsayılan %100; "acemi modu" için düşürülür).
- **Açılış kilidi:** Açılışta ESC'ye 1500 µs gönderilir; gaz kanalı nötr ±%5 içinde
  görülene kadar gaz aktarılmaz. Direksiyon hemen aktarılır.
- **Failsafe:** 100 ms geçerli paket yoksa ya da failsafe biti setliyse: gaz 1500 µs,
  direksiyon orta. Sinyal dönünce yeniden açılış kilidi gibi nötr beklenir.

**Gimbal:** İki eksen, kanal başına trim/uç nokta/ters çevirme. Gaz kilidinden bağımsız
aktarılır. Bağlantı yok/failsafe'te orta (1500 µs). Kapalı eksen (`GIMBAL2_ENABLED false`) hiç
darbe üretmez.

**Farlar (WS2812B):** Dört köşenin her biri kendi pininde ayrı bir zincir (ön sol, ön sağ,
arka sol, arka sağ). Dört PIO durum makinesi aynı ws2812 programını paylaşır. Her köşenin
LED sayısı ve her LED'in rolü (far / sinyal / ikisi) config.h'de ayrı tanımlanır; varsayılan
köşe başına 1 LED, rolü "ikisi". Aynı LED'de birden çok iş istendiğinde öncelik:
sinyal (yanık fazı) > stop > far/park.
- Far açık: ön farlar beyaz, arka lambalar kısık kırmızı (park lambası).
- Stop: gaz nötrün altına (fren/geri) indiğinde arka lambalar tam kırmızı — farlar kapalı
  olsa da.
- Sinyal: seçilen taraftaki sinyal LED'leri amber, 1,5 Hz yanıp söner.
- Dörtlü flaşör: failsafe sırasında tüm sinyaller birlikte yanıp söner.
- LED güncellemesi ~50 Hz, PIO ile; kanal aktarımını bloklamaz.

**Durum LED'i:** yavaş yanıp sönme = SBUS yok, sabit = bağlı, hızlı = failsafe.

## Yazılım yapısı

- `sbus.c/h` — UART kurulumu, paket çözme, son geçerli paket zamanı.
- `outputs.c/h` — PWM kurulumu, µs yazma, trim/limit/ters çevirme.
- `lights.c/h` + `ws2812.pio` — LED durum makinesi; köşe başına bir PIO SM ve piksel tamponu.
- `config.h` — pinler, kanallar, trim/uç nokta, gaz limitleri, LED dizilimi, parlaklık.
- `main.c` — döngü: SBUS oku → failsafe/kilit kararı → çıkışlar → farlar.
- SBUS çözücü ve kanal eşleme saf fonksiyonlar; host üzerinde birim testli.

## Builder'a kalanlar

- Köşe başına LED sayısı ve roller aracın gövdesine göre config.h'de ayarlanır.
- Gerçek kumanda uç değerleri farklıysa (ör. 192–1792) eşleme sabitleri kalibre edilir.
- ESC'nin fren/geri mantığı (çift tık geri vs.) karttan bağımsızdır; kart sadece pulse aktarır.
