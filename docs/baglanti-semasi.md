# Bağlantı Şeması

![Bağlantı şeması](baglanti-semasi.svg)

## Pico 2 pinleri

| Pico 2 pini | Fiziksel pin | Bağlantı |
|---|---|---|
| GP5 (UART1 RX) | 7 | DJI O4 SBUS çıkışı |
| GP12 | 16 | Gimbal servo 1 sinyal (CH7) |
| GP13 | 17 | Gimbal servo 2 sinyal (CH8, şimdilik kapalı: darbe üretmez) |
| GP14 | 19 | Direksiyon servosu sinyal |
| GP15 | 20 | ESC sinyal |
| GP16 | 21 | 74AHCT125 1A (2) → 1Y (3) → 330 Ω → Ön sol DIN |
| GP17 | 22 | 74AHCT125 2A (5) → 2Y (6) → 330 Ω → Ön sağ DIN |
| GP18 | 24 | 74AHCT125 3A (9) → 3Y (8) → 330 Ω → Arka sol DIN |
| GP19 | 25 | 74AHCT125 4A (12) → 4Y (11) → 330 Ω → Arka sağ DIN |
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

## Güç

- **Batarya → ESC:** kalın güç kabloları.
- **ESC BEC (5V) → +5V rayı:** Pico VSYS, direksiyon ve gimbal servolarının +, 74AHCT125 VCC ve dört LED zincirinin +5V'u.
- **Ortak GND:** ESC BEC −, Pico GND, tüm servoların −, O4 GND, 74AHCT125 GND ve LED GND'leri hepsi birleşik.
- **DJI O4:** Güç doğrudan bataryadan alınır, BEC'ten değil. Modelin kabul ettiği giriş voltajını O4 etiketinden ya da DJI dokümanından kontrol et. Kablo renkleri ve pin sırası için DJI'ın pin şemasına bak.
- **LED besleme girişi:** +5V ile GND arasına 470–1000 µF elektrolitik kondansatör koy.

## Dikkat

- **VSYS en fazla 5,5V alır.** BEC 6V ya da 7,4V'a ayarlıysa Pico ve LED'ler için ayrı bir 5V regülatör kullan. Servo BEC'ten beslenmeye devam edebilir.
- **Akım bütçesi:** Servolar (direksiyon + gimbal) ani akım çekiminde BEC'i zorlayabilir. LED'ler yazılımda %40 parlaklıkla sınırlı (`LED_BRIGHTNESS_PCT`). Köşe başına LED sayısını artırırsan BEC kapasitesini hesapla. WS2812B tam beyazda LED başına yaklaşık 60 mA çeker.
- **USB ile yükleme:** Pico 2'de VBUS ile VSYS arasında bir diyot var. Bu yüzden BEC bağlıyken USB takmak güvenli, ama ilk denemede tekerlekleri havaya kaldır.
- **Kısa kablo:** Seviye dönüştürücüyü ve 330 Ω dirençleri LED zincirinin girişine olabildiğince yakın koy.
- **SBUS:** Ek devre gerekmez, ters çevirmeyi yazılım yapıyor. RP2350'nin GPIO'ları Pico beslenirken 5V'a toleranslıdır, ama Pico'ya güç gelmeden SBUS hattına sinyal vermemeye dikkat et.
