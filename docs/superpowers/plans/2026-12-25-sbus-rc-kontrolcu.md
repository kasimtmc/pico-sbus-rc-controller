# SBUS RC Araba Kontrolcüsü — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Pico 2 üzerinde DJI O4 SBUS kanallarını okuyup direksiyon servosu, ESC ve dört köşe WS2812B LED'i süren firmware.

**Architecture:** Tüm karar mantığı (SBUS çözme, eşleme, failsafe/kilit, far durumu) donanımdan bağımsız saf C modüllerinde; host üzerinde gcc ile test edilir. İnce bir donanım katmanı (UART, PWM, PIO) ve `main.c` bu modülleri Pico'ya bağlar.

**Tech Stack:** C11, Raspberry Pi Pico SDK 2.x (`PICO_BOARD=pico2`), CMake, host testleri için gcc + ctest (çerçeve yok, `test/check.h` makroları).

**Spec:** `docs/2026-12-25-sbus-rc-kontrolcu-tasarim.md`

## Global Constraints

- Hedef kart Pico 2 (RP2350), C/C++ Pico SDK; Wi-Fi, telemetri, sürüş modu yok.
- Pinler: SBUS GP5 (UART1 RX, ters çevrilmiş), servo GP14, ESC GP15 (PWM7 A/B, 50 Hz), WS2812B ön sol GP16, ön sağ GP17, arka sol GP18, arka sağ GP19 (PIO0 SM0–3), dahili durum LED'i.
- SBUS: 100000 baud, 8E2, 25 bayt, başlık 0x0F, 16 × 11 bit, bayrak baytı bit2 = frame lost, bit3 = failsafe.
- Eşleme 172–1811 → 1000–2000 µs, clamp. Nötr 1500 µs.
- Failsafe: 100 ms geçerli paket yok veya failsafe biti → gaz 1500, direksiyon 1500.
- Açılış kilidi: gaz nötr ±%5 (±50 µs) görülene kadar gaz 1500; sinyal dönüşünde de aynı.
- Kanallar (0 tabanlı indeks): direksiyon 0 (CH1), gaz 2 (CH3), farlar 4 (CH5), sinyal 5 (CH6).
- Sinyal 1,5 Hz; global LED parlaklığı %40; LED güncellemesi ~50 Hz ve kanal aktarımını bloklamaz.
- Öncelik (aynı LED'de): sinyal (yanık faz) > stop > far/park.
- Tüm ayarlar `src/config.h`'de.

## Review Focus

1. **O4 açılırken gelen çöp/yarım baytlar** → çözücü bir sonraki paket boşluğunda (>2 ms) yeniden senkron olmalı, çöpten "geçerli" paket üretmemeli. (Task 1 testi: `test_parser_resyncs_after_garbage`)
2. **Tek tük frame-lost bayraklı paketler** → anında failsafe olmamalı; 100 ms boyunca sadece bunlar gelirse failsafe. (Task 2: `test_frame_lost_frames_do_not_refresh_link`)
3. **Aralık dışı ham değerler (0, 2047)** → çıkış asla 1000–2000 µs dışına çıkmamalı. (Task 2: `test_map_clamps_out_of_range`)
4. **Failsafe sonrası sinyal dönerken gaz çubuğu ileride tutuluyor** → araba kalkmamalı, nötr görülene kadar 1500. (Task 2: `test_rearm_requires_neutral_after_failsafe`)
5. **Arka "ikisi" rollü LED'de fren + sinyal aynı anda** → yanık fazda amber, sönük fazda tam kırmızı. (Task 3: `test_both_role_signal_overrides_brake`)

---

## Dosya yapısı

```
CMakeLists.txt          Pico firmware derlemesi (Task 4)
src/config.h            tüm sabitler (Task 1, sonraki tasklar ekler)
src/sbus.c/.h           paket çözme + bayt akışı ayrıştırıcı (saf)
src/control.c/.h        eşleme, kanal şekillendirme, link/failsafe/kilit, anahtarlar (saf)
src/lights.c/.h         köşe/rol bazlı piksel rengi + durum LED'i (saf)
src/hw_sbus.c/.h        UART1 kurulumu ve bayt okuma (Pico)
src/hw_pwm.c/.h         servo/ESC PWM (Pico)
src/hw_ws2812.c/.h + src/ws2812.pio   4 SM WS2812 sürücüsü (Pico)
src/main.c              ana döngü
test/CMakeLists.txt     host testleri
test/check.h            CHECK / CHECK_EQ makroları
test/test_sbus.c, test/test_control.c, test/test_lights.c
```

Host testleri çalıştırma (her task'ta aynı):
`cmake -S test -B build-host && cmake --build build-host && ctest --test-dir build-host --output-on-failure`

---

### Task 1: İskelet, test düzeni ve SBUS çözücü

**Files:**
- Create: `src/config.h`, `src/sbus.h`, `src/sbus.c`, `test/CMakeLists.txt`, `test/check.h`, `test/test_sbus.c`, `.gitignore` (`build*/`)

**Interfaces:**
- Produces:
  ```c
  #define SBUS_FRAME_LEN 25
  #define SBUS_NUM_CH 16
  typedef struct { uint16_t ch[SBUS_NUM_CH]; bool frame_lost; bool failsafe; } sbus_frame_t;
  bool sbus_decode(const uint8_t buf[SBUS_FRAME_LEN], sbus_frame_t *out);
  typedef struct { uint8_t buf[SBUS_FRAME_LEN]; uint8_t idx; uint32_t last_byte_us; } sbus_parser_t;
  void sbus_parser_init(sbus_parser_t *p);
  bool sbus_parser_feed(sbus_parser_t *p, uint8_t byte, uint32_t now_us, sbus_frame_t *out);
  ```
  `config.h`: `SBUS_GAP_US 2000` (ilerleyen tasklar kendi sabitlerini ekler).

- [ ] **Step 1: Projeyi başlat** — proje kökünde `git init`; `test/check.h` içinde `CHECK(cond)` ve `CHECK_EQ(a,b)` (başarısızlıkta dosya:satır yazdırıp `failures++`), her test dosyasının `main`'i `failures ? 1 : 0` döner. `test/CMakeLists.txt`: `add_executable` + `add_test` her test dosyası için, `../src/*.c` (hw_ ve main hariç) kaynaklarıyla, `-Wall -Wextra -Werror`.

- [ ] **Step 2: Başarısız testleri yaz** (`test/test_sbus.c`; dosya içinde test yardımcısı `static void encode(const uint16_t ch[16], uint8_t flags, uint8_t out[25])` — ters işlemi yapar)
  - `test_decode_all_center`: 16 kanal 992 → decode true, her `ch[i] == 992`, bayraklar false.
  - `test_decode_distinct_values`: `ch[i] = 172 + i*100` → aynen geri.
  - `test_decode_flags`: flags `0x04` → `frame_lost` true; `0x08` → `failsafe` true.
  - `test_decode_rejects_bad_header`: buf[0]=0x0E → false.
  - `test_decode_rejects_bad_footer`: buf[24]=0x55 → false; buf[24]=0x04 ve 0x14 (SBUS2) → true.
  - `test_parser_feeds_full_frame`: 25 bayt, 120 µs arayla → son baytta true, öncekilerde false.
  - `test_parser_resyncs_after_garbage`: önce 10 rastgele bayt (içinde 0x0F olan), 3000 µs boşluk, sonra geçerli paket → yalnızca geçerli paketin son baytında true ve değerler doğru.

- [ ] **Step 3: Çalıştır, başarısız olduğunu gör** — host test komutu; beklenen: derleme hatası (`sbus_decode` tanımsız).

- [ ] **Step 4: `sbus.c`'yi yaz** — `sbus_decode`: başlık 0x0F; bitiş 0x00 ya da `(b & 0x0F) == 0x04`; bayt 1–22'den little-endian bit akışıyla 11 bitlik kanallar; bayt 23 bit2/bit3. `sbus_parser_feed`: `now_us - last_byte_us > SBUS_GAP_US` ise `idx = 0`; `idx == 0` ve bayt ≠ 0x0F ise at; 25 bayt dolunca `sbus_decode` sonucunu döndür ve `idx = 0`.

- [ ] **Step 5: Testleri çalıştır** — beklenen: `100% tests passed`.

- [ ] **Step 6: Commit** — `git add -A && git commit -m "SBUS cozucu ve host test duzeni"`

---

### Task 2: Kontrol mantığı (eşleme, şekillendirme, failsafe, kilit, anahtarlar)

**Files:**
- Create: `src/control.h`, `src/control.c`, `test/test_control.c`
- Modify: `src/config.h`, `test/CMakeLists.txt`

**Interfaces:**
- Consumes: `sbus_frame_t` (Task 1).
- Produces:
  ```c
  typedef struct { int16_t trim_us; uint16_t min_us, max_us; bool reverse; } chan_cfg_t;
  typedef enum { LINK_NONE, LINK_OK, LINK_FAILSAFE } link_t;
  typedef struct { uint16_t steer_us, throttle_us; link_t link; bool braking; bool headlights; int8_t turn; } control_out_t; // turn: -1 sol, 0, +1 sağ
  typedef struct { sbus_frame_t last; bool have_frame; uint32_t last_valid_ms; bool armed; } control_state_t;
  uint16_t sbus_to_us(uint16_t raw);
  uint16_t apply_channel(uint16_t us, const chan_cfg_t *cfg);
  uint16_t apply_throttle_limit(uint16_t us, uint8_t fwd_pct, uint8_t rev_pct);
  void control_init(control_state_t *s);
  void control_on_frame(control_state_t *s, const sbus_frame_t *f, uint32_t now_ms);
  control_out_t control_update(control_state_t *s, uint32_t now_ms);
  ```
  `config.h` ekleri: `SBUS_RAW_MIN 172`, `SBUS_RAW_MAX 1811`, `US_MIN 1000`, `US_MAX 2000`, `US_NEUTRAL 1500`, `ARM_DEADBAND_US 50`, `FAILSAFE_MS 100`, `CH_STEER 0`, `CH_THROTTLE 2`, `CH_LIGHTS 4`, `CH_TURN 5`, `STEER_CFG {0,1000,2000,false}`, `THROTTLE_CFG {0,1000,2000,false}`, `THROTTLE_FWD_PCT 100`, `THROTTLE_REV_PCT 100`, `SWITCH_LOW_US 1250`, `SWITCH_HIGH_US 1750`.

Kurallar (benim kararım, spec'le uyumlu): failsafe/frame_lost bayraklı paket "geçerli" sayılmaz ve `last_valid_ms`'i yenilemez; failsafe biti ise anında FAILSAFE. LINK_NONE = açılıştan beri hiç geçerli paket yok. FAILSAFE veya NONE'da `armed = false`, çıkışlar 1500/1500, `braking = false`, `headlights` ve `turn` kapalı. OK'de: `armed` false ise ve eşlenmiş gaz girişi `|x-1500| <= 50` ise `armed = true`; armed değilse gaz 1500. Gaz hattı: `sbus_to_us` → `apply_channel` → `apply_throttle_limit`. `braking = throttle_us < 1500 - ARM_DEADBAND_US`. Farlar: CH5 > 1500 µs. Sinyal: CH6 < 1250 → -1, > 1750 → +1.

- [ ] **Step 1: Başarısız testleri yaz** (`test/test_control.c`)
  - `test_map_endpoints`: `sbus_to_us(172)==1000`, `(1811)==2000`, `(992)` 1500±1.
  - `test_map_clamps_out_of_range`: `sbus_to_us(0)==1000`, `(2047)==2000`.
  - `test_apply_channel`: reverse: 1600 → 1400; trim +20: 1500 → 1520; min 1100: 1000 → 1100.
  - `test_throttle_limit`: fwd 50: 2000 → 1750; rev 50: 1000 → 1250; 1500 → 1500.
  - `test_link_none_at_boot`: init, update(0) → `LINK_NONE`, 1500/1500.
  - `test_arms_on_neutral`: gaz ham 992 ile frame → update: OK, armed; sonra ham 1811 → throttle 2000.
  - `test_no_arm_when_throttle_held`: ilk frame gaz ham 1811 → throttle 1500; direksiyon ham 1811 → steer 2000 (direksiyon hemen aktarılır).
  - `test_failsafe_timeout`: t=0 geçerli frame; update(99) → OK; update(101) → FAILSAFE, 1500/1500.
  - `test_failsafe_bit_immediate`: failsafe=true frame → update aynı ms'de FAILSAFE.
  - `test_frame_lost_frames_do_not_refresh_link`: t=0 geçerli; t=20,40,…,120 frame_lost frame'leri → update(120) FAILSAFE.
  - `test_rearm_requires_neutral_after_failsafe`: armed → timeout → gaz ham 1811 ile yeni frame → throttle 1500; gaz 992 frame → armed; 1811 → 2000.
  - `test_switches`: CH5 ham 1811 → headlights; CH6 ham 172 → turn -1, 1811 → +1, 992 → 0.
  - `test_braking_flag`: armed, gaz ham 172 → braking true; 992 → false.

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör** — beklenen: derleme hatası.
- [ ] **Step 3: `control.c`'yi yukarıdaki kurallarla yaz.** `sbus_to_us`: `1000 + (raw-172)*1000/1639`, sonra clamp. `apply_channel`: önce reverse (`3000 - us`), sonra trim, sonra `[min,max]` clamp.
- [ ] **Step 4: Testleri çalıştır** — beklenen: tümü geçer.
- [ ] **Step 5: Commit** — `git commit -am "kontrol mantigi: esleme, failsafe, kilit"` (yeni dosyalar `git add` ile).

---

### Task 3: Far mantığı ve durum LED'i

**Files:**
- Create: `src/lights.h`, `src/lights.c`, `test/test_lights.c`
- Modify: `src/config.h`, `test/CMakeLists.txt`

**Interfaces:**
- Consumes: `control_out_t`, `link_t` (Task 2).
- Produces:
  ```c
  typedef struct { uint8_t r, g, b; } rgb_t;
  typedef enum { CORNER_FL, CORNER_FR, CORNER_RL, CORNER_RR, CORNER_COUNT } corner_t;
  typedef enum { ROLE_LAMP, ROLE_SIGNAL, ROLE_BOTH } led_role_t;
  rgb_t lights_pixel(corner_t c, led_role_t role, const control_out_t *o, uint32_t now_ms); // parlaklık uygulanmamış
  rgb_t rgb_scale(rgb_t c, uint8_t pct);
  bool status_led(link_t link, uint32_t now_ms);
  ```
  `config.h` ekleri: `LED_BRIGHTNESS_PCT 40`, `BLINK_PERIOD_MS 667` (yanık faz = ilk yarı, `now_ms % 667 < 333`), `COLOR_WHITE {255,255,255}`, `COLOR_PARK {60,0,0}`, `COLOR_BRAKE {255,0,0}`, `COLOR_AMBER {255,100,0}`, `CORNER_LED_COUNT {1,1,1,1}`, `CORNER_ROLES` (köşe başına rol dizisi, varsayılan `ROLE_BOTH`), `CORNER_MAX_LEDS 8`, `LIGHTS_UPDATE_MS 20`.

Kurallar: lamba durumu — ön köşeler: farlar açıksa beyaz, değilse kapalı; arka köşeler: braking → BRAKE, yoksa farlar açıksa PARK, yoksa kapalı. Sinyal aktif mi — `link == LINK_FAILSAFE` (dörtlü) ya da `turn == -1` ve köşe sol, `turn == +1` ve köşe sağ. ROLE_SIGNAL: aktif ve yanık fazda AMBER, aksi kapalı. ROLE_LAMP: lamba durumu. ROLE_BOTH: aktif ve yanık fazda AMBER, aksi lamba durumu. Durum LED'i: NONE → 1 Hz (`now_ms % 1000 < 500`), OK → sürekli açık, FAILSAFE → 5 Hz (`now_ms % 200 < 100`).

- [ ] **Step 1: Başarısız testleri yaz** (`test/test_lights.c`)
  - `test_headlights_front_white`: headlights, FL LAMP → beyaz; kapalıyken → {0,0,0}.
  - `test_rear_park_and_brake`: headlights → RL LAMP = PARK; braking (farlar kapalı) → BRAKE.
  - `test_left_signal_blinks`: turn -1, FL SIGNAL: t=0 → AMBER, t=400 → kapalı; FR SIGNAL t=0 → kapalı.
  - `test_both_role_signal_overrides_brake`: braking + turn -1, RL BOTH: t=0 → AMBER, t=400 → BRAKE.
  - `test_hazard_on_failsafe`: link FAILSAFE, dört köşe SIGNAL t=0 → AMBER.
  - `test_rgb_scale`: `{255,100,0}` %40 → `{102,40,0}`.
  - `test_status_led`: OK → her zaman true; NONE t=0 true, t=600 false; FAILSAFE t=50 true, t=150 false.

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör.**
- [ ] **Step 3: `lights.c`'yi kurallarla yaz.**
- [ ] **Step 4: Testleri çalıştır** — tümü geçer.
- [ ] **Step 5: Commit** — `"far mantigi ve durum LED'i"`.

---

### Task 4: Donanım katmanı, ana döngü ve firmware derlemesi

**Ön koşul (kullanıcıdan izin alınmalı):** Bu makinede `arm-none-eabi-gcc` ve Pico SDK yok. Kurulum indirme gerektirir: CachyOS/Arch'ta `arm-none-eabi-gcc arm-none-eabi-newlib` paketleri ve `git clone https://github.com/raspberrypi/pico-sdk` (2.x, `git submodule update --init`), `PICO_SDK_PATH` ayarı. İsteğe bağlı `picotool`. İzin yoksa bu task kod olarak yazılır, derleme kullanıcıya bırakılır.

**Files:**
- Create: `CMakeLists.txt`, `pico_sdk_import.cmake` (SDK'dan kopya), `src/hw_sbus.c/.h`, `src/hw_pwm.c/.h`, `src/hw_ws2812.c/.h`, `src/ws2812.pio`, `src/main.c`
- Modify: `src/config.h` (pinler: `PIN_SBUS 5`, `PIN_SERVO 14`, `PIN_ESC 15`, `PIN_LED_CORNER {16,17,18,19}`)

**Interfaces:**
- Consumes: Task 1–3'ün tüm fonksiyonları.
- Produces:
  ```c
  void hw_sbus_init(void);                 // uart1, 100000, 8 veri, çift parite, 2 stop; gpio_set_inover(PIN_SBUS, GPIO_OVERRIDE_INVERT)
  bool hw_sbus_read(uint8_t *byte);        // FIFO'da bayt varsa true
  void hw_pwm_init(void);                  // slice 7, clkdiv = clk_sys/1 MHz, wrap 19999 → 1 tick = 1 µs, 50 Hz; başlangıç 1500
  void hw_pwm_write(uint16_t steer_us, uint16_t throttle_us);
  void hw_ws2812_init(void);               // pio0, SM0–3, 800 kHz, GRB, 24 bit
  void hw_ws2812_show(corner_t c, const rgb_t *px, uint8_t n); // bloklamayan: TX FIFO doluysa bu döngüde atla
  ```

`main.c` döngüsü: başlangıçta `hw_pwm_init` (1500/1500 hemen), sonra diğer init'ler. Sonsuz döngüde: tüm UART baytlarını `sbus_parser_feed`'e ver (`time_us_32()`), paket gelirse `control_on_frame`; her turda `control_update(to_ms_since_boot)` → `hw_pwm_write`; `LIGHTS_UPDATE_MS`'de bir her köşe için `lights_pixel` + `rgb_scale(LED_BRIGHTNESS_PCT)` → `hw_ws2812_show`; durum LED'i `status_led`. `sleep`/bloklayan çağrı yok. `ws2812.pio`: SDK örneğindeki ws2812 programı (T1=3, T2=3, T3=4).

- [ ] **Step 1: Kullanıcıdan araç zinciri kurulumu için izin al** (paket adları ve kaynak yukarıda).
- [ ] **Step 2: Donanım dosyalarını ve `main.c`'yi yaz; `CMakeLists.txt`: `PICO_BOARD pico2`, `pico_generate_pio_header`, `hardware_uart hardware_pwm hardware_pio pico_stdlib`, USB stdio açık (debug için).**
- [ ] **Step 3: Derle** — `cmake -S . -B build -DPICO_BOARD=pico2 && cmake --build build`; beklenen: `build/rc_controller.uf2` oluşur, uyarı yok.
- [ ] **Step 4: Host testlerinin hâlâ geçtiğini doğrula** — host test komutu.
- [ ] **Step 5: Commit** — `"donanim katmani ve ana dongu"`.
- [ ] **Step 6: Tezgâh testi (kullanıcı ile, servo ve ESC takılı, tekerlekler havada):**
  1. Kumanda kapalı açılış → durum LED'i yavaş yanıp söner, ESC nötr, farlar sönük.
  2. Kumanda açık, gaz ileride → araba kalkmaz; gaz nötre gelince kilit açılır.
  3. Direksiyon/gaz uçları servo/ESC'de doğru yön ve tam hareket.
  4. CH5 farlar, CH6 sinyaller, fren yapınca arka kırmızı parlar.
  5. Kumandayı kapat → 100 ms içinde gaz nötr, dörtlü flaşör, durum LED'i hızlı yanıp söner.
