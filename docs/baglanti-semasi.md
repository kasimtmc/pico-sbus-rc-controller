# Bağlantı Şeması

![Bağlantı şeması](baglanti-semasi.svg)

## Pico 2 pinleri

| Pico 2 pini | Fiziksel pin | Bağlantı |
|---|---|---|
| GP0 | 1 | Servo kartlı fanın sinyali (yalnız fan servo modunda) |
| GP1 | 2 | FlySky alıcı SENS portu (iBUS sensör hattı, tek kablo; SBUS'ta boş) |
| GP5 (UART1 RX) | 7 | DJI O4 SBUS çıkışı ya da FlySky iBUS servo çıkışı |
| GP10 | 14 | Fan MOSFET gate (100 Ω seri, 10 kΩ gate→GND) |
| GP12 | 16 | Gimbal servo 1 sinyal (CH7) |
| GP13 | 17 | Gimbal servo 2 sinyal (CH8, şimdilik kapalı: darbe üretmez) |
| GP14 | 19 | Direksiyon servosu sinyal |
| GP15 | 20 | ESC sinyal |
| GP16 | 21 | 74AHCT125 1A (2) → 1Y (3) → 330 Ω → Ön sol DIN |
| GP17 | 22 | 74AHCT125 2A (5) → 2Y (6) → 330 Ω → Ön sağ DIN |
| GP18 | 24 | 74AHCT125 3A (9) → 3Y (8) → 330 Ω → Arka sol DIN |
| GP19 | 25 | 74AHCT125 4A (12) → 4Y (11) → 330 Ω → Arka sağ DIN |
| GP26 (ADC0) | 31 | Voltaj sensörü modülü S çıkışı (isteğe bağlı; modülün − ucu GND'ye) |
| VSYS | 39 | +5V rayı (ESC BEC +) |
| GND | 38 (veya herhangi bir GND) | Ortak GND rayı |

## 74AHCT125 (DIP-14)

| Pin | Bağlantı |
|---|---|
| 14 (VCC) | +5V |
| 7 (GND) | GND |
| 1, 4, 10, 13 (1OE–4OE) | GND (aktif-düşük; GND = her kanal açık) |
| 2, 5, 9, 12 (1A–4A) | GP16, GP17, GP18, GP19 |
| 3, 6, 8, 11 (1Y–4Y) | 330 Ω üzerinden ön sol, ön sağ, arka sol, arka sağ DIN |

Çipin VCC–GND pinleri arasına, çipe yakın 100 nF seramik kondansatör koy.

## Fan sürücü (O4 soğutması)

| Parça | Bağlantı |
|---|---|
| AO3400 (N-MOSFET, lojik seviye) Gate | 100 Ω üzerinden GP10; ayrıca 10 kΩ ile GND'ye |
| AO3400 Source | GND |
| AO3400 Drain | Fan − |
| Fan + | +5V rayı |
| 1N5819 Schottky diyot | Fan uçlarına ters: anot fan −, katot fan + |

Fan 25–30 mm, 5V; O4'ün üstüne hava üfleyecek şekilde. Hız `config.h` içinde
`FAN_DUTY_PCT` ile ayarlanır (varsayılan %100, açılışta hemen başlar; PWM 25 kHz).
Firmware çalışmazsa 10 kΩ gate direnci MOSFET'i kapalı tutar.

**Servo modu (`fan.mode` = 1, uygulamada Fan → Sürüş biçimi → Servo sinyali):** MOSFET yerine kartı
yerinde duran bir servo motoru kullanılır (ör. `hardware/sogutucu`'daki SG90). Servonun sinyal kablosu
doğrudan **GP0**'a (1. bacak), artısı +5V rayına, eksisi GND'ye bağlanır. GP0, Arduino Servo kütüphanesi gibi
50 Hz darbe verir: darbe = `fan.stop_us` + %×`fan.span_us`/100, %0'da darbe yok (servo durur). Varsayılan
1471 + 84 µs, `hardware/sogutucu`'daki SG90 için Arduino'da ölçüldü: o servo hızı yalnız `write(85)`
(1472 µs, en yavaş) ile `write(100)` (1555 µs, en hızlı) arasında ayarlıyor. Başka bir servoda bu iki değeri
uygulamadaki Fan kartından ayarla. **Önemli:** SG90'ın bütün dişlileri sökülmeli ve potun dikdörtgen
yuvası motorla 90 derece açı yapmalı; pot başka yerdeyse hız bandı kayar ve motor her değerde aynı hızda döner.
Adımlar: [hardware/sogutucu/README.md](../hardware/sogutucu/README.md#servodan-fan-yapmak). Fan ters yöne üflüyorsa `fan.reverse`'i aç (darbe başlangıçtan aşağı iner).
Servo modunda GP10 (MOSFET) düşük kalır, PWM modunda da GP0.

Fan dönmüyorsa sırayla kontrol et:
- GP10 ile MOSFET gate'i arasındaki 100 Ω direnç
- Fanın artısının 5V rayına bağlı olması
- MOSFET'in source bacağının GND'de olması

## Güç

- **Batarya → PDB → ESC:** kalın güç kabloları. PDB: Matek Mini Power Hub V3.1. Batarya `Batt` pedlerine, ESC bir ESC ped çiftine, O4'ün güç kablosu (+ ve −) başka bir ESC ped çiftine.
  - PDB'nin girişi **9–26V (3S–6S)**. 2S'te (6,0–8,4V) 5V ve 12V BEC'leri regülasyonda kalamaz; bu çıkışlar boşta bırakılır, PDB sadece dağıtım yapar. Her ESC pedi sürekli 20A taşır.
  - 3S'e geçersen PDB'nin 5V çıkışı (5,0V ±0,1V, sürekli 3A) Pico, LED'ler, fan ve 74AHCT125'i besleyebilir; ESC BEC'i sadece servolara kalır. İki 5V kaynağının + uçlarını birleştirme, sadece GND'ler ortak.
  - 4S ve üstünde O4'ü batarya pedinden değil PDB'nin 12V çıkışından (2A) besle.
- **ESC BEC (5V) → +5V rayı:** Pico VSYS, direksiyon ve gimbal servolarının +, fan +, 74AHCT125 VCC ve dört LED zincirinin +5V'u.
- **Ortak GND:** ESC BEC −, Pico GND, tüm servoların −, O4 GND, 74AHCT125 GND ve LED GND'leri hepsi birleşik.
- **DJI O4 Air Unit Lite:** Giriş aralığı **3,7–13,2V**. 2S batarya (6,0–8,4V) bu aralıkta, o yüzden O4 PDB'nin batarya voltajındaki pedinden beslenir, BEC'ten değil. Kablo renkleri ve pin sırası için DJI'ın pin şemasına bak.
  - 3S'e geçersen tam şarjda 12,6V olur: limite yakın ama içinde. 4S ve üstünde mutlaka ayrı bir regülatör (ör. 9V BEC) kullan; 13,2V üstü ünitenin aşırı ısınmasına ve yanmasına yol açar.
  - Uçuş kontrolcülerindeki "DJI" güç padleri çoğu zaman doğrudan batarya voltajı verir; Lite'ı oraya bağlamadan önce voltajı ölç.
- **O4 ısınması:** Ünite pervane rüzgârıyla soğumak üzere tasarlanmış; arabada hava akışı yok. Fanı kullan, mümkünse soğutucu/CNC kasa ekle ve gövdede hava alan bir yere monte et.
- **LED besleme girişi:** +5V ile GND arasına 470–1000 µF elektrolitik kondansatör koy.

## Dikkat

Şemanın altındaki numaralı dipnotlar aynı maddeleri özetler; şemadaki `[n]` işaretleri ilgili parçayı gösterir.

- **VSYS en fazla 5,5V alır.** BEC 6V ya da 7,4V'a ayarlıysa Pico ve LED'ler için ayrı bir 5V regülatör kullan. Servo BEC'ten beslenmeye devam edebilir.
- **Akım bütçesi:** Servolar (direksiyon + gimbal) ani akım çekiminde BEC'i zorlayabilir. LED'ler yazılımda %40 parlaklıkla sınırlı (`LED_BRIGHTNESS_PCT`). Köşe başına LED sayısını artırırsan BEC kapasitesini hesapla. WS2812B tam beyazda LED başına yaklaşık 60 mA çeker.
- **USB ile yükleme:** Pico 2'de VBUS ile VSYS arasında bir diyot var. Bu yüzden BEC bağlıyken USB takmak güvenli, ama ilk denemede tekerlekleri havaya kaldır.
- **Kısa kablo:** Seviye dönüştürücüyü ve 330 Ω dirençleri LED zincirinin girişine olabildiğince yakın koy.
- **iBUS:** FlySky alıcıda iBUS servo çıkışı GP5'e, SENS portu GP1'e gider; ek devre gerekmez (GP1 açık akaçlı sürülür, hattı alıcı yukarı çeker). Alıcının + ve − uçları 5V rayına ve GND'ye.
- **Pil ölçümü:** GP26'ya en fazla 3,3 V gelmeli. 30k/7,5k bölücülü 0–25 V modülü 2S–4S için uygundur (16,8 V → 3,36 V; 4S tam dolu sınırda). Pil voltajını doğrudan GP26'ya bağlama. Ölçümü uygulamadaki Pil kartından aç.
- **SBUS:** Ek devre gerekmez, ters çevirmeyi yazılım yapıyor. RP2350'nin GPIO'ları Pico beslenirken 5V'a toleranslıdır, ama Pico'ya güç gelmeden SBUS hattına sinyal vermemeye dikkat et.
