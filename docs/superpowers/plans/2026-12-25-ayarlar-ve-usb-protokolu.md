# Altyapı: Çalışma Anı Ayarları ve USB Protokolü — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ayarları çalışma anına ve flash'a taşımak; USB CDC üzerinden ikili protokol (ayar modu dahil) eklemek; bilgisayar tarafında Rust `picolink` kütüphanesi ve `picoctl` aracını yazmak. Hedef sürüm: v0.2.0.

**Architecture:**
- Firmware'de yeni mantığın tamamı donanımdan bağımsız saf C modüllerinde yazılır ve host'ta gcc ile test edilir:
  - `crc`, `cobs`, `frame`: çerçeve katmanı
  - `settings`, `params`, `store`: ayarlar ve flash kaydı
  - `proto`: mesaj işleyici ve ayar modu
- `control` ve `lights` derleme zamanı sabitleri yerine bir `settings_t` alır.
- İnce donanım katmanı (`hw_usb`, `hw_flash`) ve `main.c` bunları birbirine bağlar.
- Bilgisayar tarafı `host/` altında bir Cargo workspace'i: `picolink` (kütüphane) ve `picoctl` (komut satırı aracı).
- C ve Rust aynı test vektörü dosyasından test edilir.

**Tech Stack:**
- Firmware: C11, Pico SDK 2.2 (`PICO_BOARD=pico2`), `pico_stdio_usb`, `pico_flash`
- Firmware testleri: gcc + ctest (`test/check.h`)
- Bilgisayar tarafı: Rust 1.99 (edition 2021), `serialport`, `clap`

**Spec:** `docs/superpowers/specs/2026-12-25-ayarlar-ve-usb-protokolu-design.md`

## Global Constraints

- Pinler, SBUS sabitleri, `WATCHDOG_MS`, PWM frekansları, `CORNER_MAX_LEDS` (8) ve `LIGHTS_UPDATE_MS` derleme zamanında kalır. Geri kalan ayarlar çalışma anında değiştirilebilir.
- `config.h` değerleri varsayılan olarak kalır. Flash kaydı yoksa ya da bozuksa bunlar kullanılır.
- Ayar modu dışında `PARAM_SET`, `SAVE`, `RESET_DEFAULTS`, `REBOOT`, `REBOOT_BOOTSEL` → `NACK(NOT_IN_CONFIG)`.
- Ayar modunda ESC 1500 µs ve `armed = false`; direksiyon, gimbal ve farlar canlı çalışır, failsafe aynen sürer.
- Ayar modundan çıkış üç yoldan olur:
  - `CONFIG_EXIT`
  - USB bağlantısının kesilmesi
  - 3000 ms boyunca bilgisayardan geçerli çerçeve gelmemesi

  Çıkışta `armed` false kalır.
- `CONFIG_ENTER` iki durumda kabul edilir: araç arm değilse ya da `|throttle_us − 1500| ≤ safety.arm_deadband` ise. Diğer durumda `NACK(ARMED)`.
- Ana döngü hiç beklemez:
  - USB'den döngü turu başına en fazla 256 bayt okunur.
  - Gönderim halka tampondan yapılır; USB'ye bir turda yazma en fazla 2 ms sürebilir.
  - Tampon doluysa `STATUS` atlanır.
- Flash yazması sadece ayar modunda yapılır. Sırası:
  1. çıkışlar nötrlenir
  2. watchdog durdurulur
  3. `flash_safe_execute` çağrılır
  4. watchdog yeniden başlatılır
- Firmware'de `printf`/`puts` yok; USB portu sadece protokole ait. VID/PID 0x2E8A:0x0009 değişmez. 1200 baud ile BOOTSEL'e geçiş ve reset arayüzü (`pico_stdio_usb`) korunur.
- Commit mesajlarında model adı ya da `Co-Authored-By` satırı olmaz (kullanıcının kuralı).
- Masaüstü uygulaması bu planda yok. 4. adımda KompozR (`/mnt/Data/Projects/KompozR`) ile yazılacak ve `picolink`'i doğrudan Rust bağımlılığı olarak kullanacak. Bu yüzden `picolink` API'si senkron olmalı, `Result` döndürmeli, `Send` olmalı ve okumayı arka plan iş parçacığında `mpsc` ile vermeli.
- Kullanıcının isteği: KompozR ile ilgili bir hata ya da eksik bulunursa "KompozR Rust projesi" oturumuna bildirilir ve düzeltmesi istenir. Bu plan KompozR'a dokunmaz; uygulama adımında geçerli olur.

## Wire format (C ve Rust için bağlayıcı)

**Çerçeve:**
- Ham çerçeve: `type:u8 | seq:u8 | payload[0..512] | crc16:u16le`
- CRC16-CCITT-FALSE (poly 0x1021, init 0xFFFF, refin/refout yok, xorout 0), `type`'tan payload sonuna kadar hesaplanır.
- Ham çerçeve COBS ile kodlanır, sonuna `0x00` eklenir.
- Çözülmüş uzunluğu 4'ten küçük ya da 516'dan büyük olan, ya da CRC'si tutmayan çerçeve atılır ve `rx_crc_errors` artar.
- Tüm sayılar little-endian. Metin alanları: `len:u8 | bayt[len]` (UTF-8, sonunda NUL yok).
- Bilgisayar `seq` için 1–255 kullanır; yanıt isteğin `seq`'ini taşır. `STATUS` her zaman `seq = 0`.

**Mesajlar** (B = bilgisayar, C = cihaz):

| Kimlik | Yön | Ad | Payload |
|---|---|---|---|
| 0x01 | B→C | HELLO | — → DEVICE_INFO |
| 0x81 | C→B | DEVICE_INFO | `proto_major:u8=1, proto_minor:u8=0, param_count:u16, features:u32=0, reset_reason:u8 (0 normal, 1 watchdog), fw_version:str, board:str` |
| 0x82 | C→B | STATUS | `uptime_ms:u32, link:u8 (0 NONE, 1 OK, 2 FAILSAFE), flags:u8, turn:i8, ch:u16[16], steer_us:u16, throttle_us:u16, gimbal_us:u16[2], loop_max_us:u16, rx_crc_errors:u16` — toplam 51 bayt |
| 0x10 | B→C | PARAM_DESC_GET | `index:u16` → PARAM_DESC ya da NACK(BAD_ID) |
| 0x90 | C→B | PARAM_DESC | `id:u16, type:u8, min:i32, max:i32, default:i32, name:str` |
| 0x11 | B→C | PARAM_GET | `id:u16` → PARAM_VALUE ya da NACK(BAD_ID) |
| 0x91 | C→B | PARAM_VALUE | `id:u16, value:i32` |
| 0x12 | B→C | PARAM_SET | `id:u16, value:i32` → PARAM_VALUE ya da NACK |
| 0x13 | B→C | SAVE | — → ACK ya da NACK(NOT_IN_CONFIG / FLASH_FAIL) |
| 0x14 | B→C | RESET_DEFAULTS | — → ACK |
| 0x15 | B→C | TELEMETRY_RATE | `hz:u8 (0–50)` → ACK ya da NACK(OUT_OF_RANGE) |
| 0x16 | B→C | CONFIG_ENTER | — → ACK ya da NACK(ARMED) |
| 0x17 | B→C | CONFIG_EXIT | — → ACK |
| 0x18 | B→C | PING | — → ACK |
| 0x20 | B→C | REBOOT | — → ACK, sonra yeniden başlar |
| 0x21 | B→C | REBOOT_BOOTSEL | — → ACK, sonra BOOTSEL |
| 0xF0 | C→B | ACK | — |
| 0xF1 | C→B | NACK | `code:u8`: 1 UNKNOWN_MSG, 2 BAD_LEN, 3 BAD_ID, 4 OUT_OF_RANGE, 5 INVALID_COMBO, 6 ARMED, 7 NOT_IN_CONFIG, 8 FLASH_FAIL |

**STATUS `flags` bitleri:**
- bit0 armed
- bit1 config_mode
- bit2 headlights
- bit3 braking
- bit4 defaults_loaded (geçerli flash kaydı yoktu)
- bit5 unsaved_changes

**Parametre tipleri:** 0 bool, 1 u8, 2 i16, 3 u16, 4 rgb (0xRRGGBB).

**Parametre tablosu (kimlikler sabit, değiştirilmez):**

| Kimlik | Ad | Tip | Min–Max | Varsayılan |
|---|---|---|---|---|
| 1–6 | `ch.steer`, `ch.throttle`, `ch.lights`, `ch.turn`, `ch.gimbal1`, `ch.gimbal2` | u8 | 0–15 | `CH_*` |
| 10–13 | `steer.trim`, `steer.min`, `steer.max`, `steer.reverse` | i16, u16, u16, bool | ±500, 1000–2000, 1000–2000 | `STEER_*` |
| 20–25 | `thr.trim`, `thr.min`, `thr.max`, `thr.reverse`, `thr.fwd_pct`, `thr.rev_pct` | i16, u16, u16, bool, u8, u8 | yüzdeler 0–100 | `THROTTLE_*` |
| 30–34 | `gimbal1.enabled`, `gimbal1.trim`, `gimbal1.min`, `gimbal1.max`, `gimbal1.reverse` | bool, i16, u16, u16, bool | | `GIMBAL1_*` |
| 40–44 | `gimbal2.*` (aynı sıra) | | | `GIMBAL2_*` |
| 50 | `safety.arm_deadband` | u16 | 10–200 | 50 |
| 51 | `safety.failsafe_ms` | u16 | 20–1000 | 100 |
| 52 | `safety.link_frames` | u8 | 1–10 | 3 |
| 60, 61 | `switch.low`, `switch.high` | u16 | 1000–2000 | 1250, 1750 |
| 70 | `led.brightness` | u8 | 0–100 | 40 |
| 71 | `led.blink_ms` | u16 | 100–2000 | 667 |
| 72–75 | `led.color.white`, `.park`, `.brake`, `.amber` | rgb | 0–0xFFFFFF | `COLOR_*` |
| 80–83 | `led.count.fl`, `.fr`, `.rl`, `.rr` | u8 | 0–8 | `CORNER_LED_COUNT` |
| 90 | `fan.duty` | u8 | 0–100 | 100 |
| 95 | `telemetry.rate_hz` | u8 | 0–50 | 10 |
| 100–131 | `led.role.<fl/fr/rl/rr>.<0..7>`; kimlik = 100 + köşe×8 + i | u8 | 0–2 | `CORNER_ROLES` (tanımsızlar 0) |

Toplam 75 parametre. Parametreler arası kurallar (bozulursa `INVALID_COMBO`):
- dört kanalın her birinde `min < max`
- gazda nötr aralığın içinde: `thr.min < 1500 < thr.max`
- `switch.low < switch.high`

**Flash kaydı:**
- Konum: flash'ın son iki 4 KB sektörü, `PICO_FLASH_SIZE_BYTES − 8192` ve `− 4096` ofsetleri.
- Biçim: `magic:u32 = 0x54534352 ("RCST") | format_version:u16 = 1 | length:u16 (çift baytları) | sequence:u32 | (id:u16, value:i32) × N | crc32:u32`
- CRC32 IEEE (yansıtılmış, poly 0xEDB88320, init 0xFFFFFFFF, xorout 0xFFFFFFFF), magic'ten son çiftin sonuna kadar hesaplanır.

## Review Focus

1. **USB kablosu sürüş sırasında takılıp çıkarılır ya da uygulama donar** → kontrol döngüsü ve watchdog etkilenmemeli; ayar modundaysa en geç 3 sn'de çıkmalı. (Task 6: `test_config_timeout_exits`, `test_disconnect_exits_config`)
2. **Bilgisayardan çöp ya da yarım bayt akışı gelir** (başka bir program portu açar) → çerçeve ayrıştırıcı senkronunu kaybetmemeli; geçersiz çerçeve hiçbir komutu tetiklememeli. (Task 1: `test_frame_garbage_then_valid`)
3. **Yazma sırasında elektrik kesilir (yarım kayıt)** → açılışta diğer sektördeki eski kayıt kullanılmalı. (Task 5: `test_load_falls_back_on_torn_record`)
4. **Kumanda açık, araç arm iken `CONFIG_ENTER` gelir** → gaz nötrdeyse mod açılır, ESC 1500'de kalır; mod kapanınca gaz nötre gelmeden araç kalkmamalı. (Task 3: `test_config_exit_requires_neutral_to_rearm`)
5. **MIN ve MAX'ı ters sırada yazmak** (ör. min'i mevcut max'ın üstüne çıkarmak) → `INVALID_COMBO` ile reddedilmeli, RAM'deki ayar değişmemeli. (Task 4: `test_set_rejects_min_above_max`)

---

### Task 1: CRC, COBS ve çerçeve katmanı (C) + ortak test vektörleri

**Files:**
- Create: `src/crc.c`, `src/crc.h`, `src/cobs.c`, `src/cobs.h`, `src/frame.c`, `src/frame.h`
- Create: `test/vectors/frames.txt`, `test/test_frame.c`
- Modify: `test/CMakeLists.txt`

**Interfaces:**
- Produces:
  - `uint16_t crc16_ccitt(const uint8_t *d, size_t n);`
  - `uint32_t crc32_ieee(const uint8_t *d, size_t n);`
  - `size_t cobs_encode(const uint8_t *in, size_t n, uint8_t *out);` (sonlandırıcı `0x00`'ı eklemez; çıktı en fazla `n + n/254 + 1`)
  - `#define FRAME_MAX_PAYLOAD 512`
  - `size_t frame_encode(uint8_t type, uint8_t seq, const uint8_t *payload, size_t len, uint8_t *out, size_t cap);` (COBS ve `0x00` dahil; sığmazsa 0)
  - `typedef struct { uint8_t type, seq; uint16_t len; uint8_t payload[FRAME_MAX_PAYLOAD]; } frame_t;`
  - `typedef struct { ... } frame_rx_t; void frame_rx_init(frame_rx_t *r); bool frame_rx_feed(frame_rx_t *r, uint8_t b, frame_t *out); uint16_t frame_rx_errors(const frame_rx_t *r);`

- [ ] **Step 1: Ortak test vektörlerini yaz** (`test/vectors/frames.txt`)

Her satır `ad | type | seq | payload_hex | encoded_hex` biçiminde olsun (`#` yorum). Aşağıdaki durumları kapsamalı:
- boş payload
- `0x00` içeren payload
- 253, 254 ve 255 baytlık sıfırsız payload (COBS blok sınırları)
- 512 baytlık payload

`encoded_hex` değerleri, bağımsız bir Python COBS + CRC16 ile üretilip dosyaya yazılır. Kullanılan betik dosyanın başına yorum olarak eklenir. Ayrıca CRC kontrol değerleri:
- `crc16_ccitt("123456789") = 0x29B1`
- `crc32_ieee("123456789") = 0xCBF43926`

- [ ] **Step 2: Başarısız testleri yaz** (`test/test_frame.c`)

`test_crc16_check_value`, `test_crc32_check_value`, `test_vectors_encode` (dosyadaki her satır için `frame_encode` == `encoded_hex`), `test_vectors_decode` (kodlanmış baytları `frame_rx_feed`'e tek tek ver → tip, seq, payload eşleşir), `test_frame_split_feed` (iki çerçeve arka arkaya, bayt bayt), `test_frame_bad_crc_dropped` (bir bayt boz → çerçeve yok, `frame_rx_errors` == 1), `test_frame_too_long_dropped` (600 sıfırsız bayt + `0x00` → yok, sonraki geçerli çerçeve okunur), `test_frame_garbage_then_valid` (rastgele 1000 bayt, ardından `0x00` ve geçerli çerçeve → yalnız geçerli olan döner, sabit tohumla), `test_encode_too_small_buffer` (cap yetersiz → 0).

Vektör dosyasının yolu test'e `-DVECTORS="${CMAKE_CURRENT_SOURCE_DIR}/vectors/frames.txt"` ile verilir.

- [ ] **Step 3: Testleri çalıştır, başarısız olduğunu gör**

Run: `./build.sh test`
Expected: `test_frame` derlenmez ya da FAIL (fonksiyonlar yok).

- [ ] **Step 4: `crc.c`, `cobs.c`, `frame.c`'yi yaz**

- `frame_rx` en fazla `516 + 516/254 + 2` baytlık bir kodlu tampon tutar ve her `0x00`'da çözer.
- Taşma durumunda bir sonraki `0x00`'a kadar her şeyi atar.

- [ ] **Step 5: Testleri çalıştır, geçtiğini gör**

Run: `./build.sh test`
Expected: tüm testler PASS (6/6).

- [ ] **Step 6: Commit**

```bash
git add src/crc.* src/cobs.* src/frame.* test/test_frame.c test/vectors/frames.txt test/CMakeLists.txt
git commit -m "Cerceve katmani: CRC16/CRC32, COBS, frame kodlama/cozme ve ortak test vektorleri"
```

### Task 2: `settings_t`, varsayılanlar, doğrulama; `control` ve `lights` ayarları parametre olarak alır

**Files:**
- Create: `src/settings.c`, `src/settings.h`, `test/test_settings.c`
- Modify: `src/control.c`, `src/control.h`, `src/lights.c`, `src/lights.h`, `test/test_control.c`, `test/test_lights.c`, `test/CMakeLists.txt`

**Interfaces:**
- Consumes: `chan_cfg_t` (control.h), `rgb_t`, `led_role_t`, `CORNER_COUNT` (lights.h)
- Produces:
  - `typedef struct { uint8_t steer, throttle, lights, turn, gimbal1, gimbal2; } chan_map_t;`
  - `typedef struct { chan_map_t ch; chan_cfg_t steer, thr, gimbal[2]; bool gimbal_enabled[2]; uint8_t thr_fwd_pct, thr_rev_pct; uint16_t arm_deadband_us, failsafe_ms; uint8_t link_frames; uint16_t switch_low_us, switch_high_us; uint8_t led_brightness; uint16_t blink_ms; rgb_t color_white, color_park, color_brake, color_amber; uint8_t led_count[CORNER_COUNT]; led_role_t led_role[CORNER_COUNT][CORNER_MAX_LEDS]; uint8_t fan_duty; uint8_t telemetry_hz; } settings_t;`
  - `void settings_defaults(settings_t *s);`
  - `bool settings_validate(const settings_t *s);`
  - `void control_on_frame(control_state_t *s, const sbus_frame_t *f, uint32_t now_ms, const settings_t *cfg);`
  - `control_out_t control_update(control_state_t *s, uint32_t now_ms, const settings_t *cfg, bool config_mode);` (`config_mode` Task 3'te anlam kazanır; bu görevde yok sayılır)
  - `rgb_t lights_pixel(corner_t c, led_role_t role, const control_out_t *o, uint32_t now_ms, const settings_t *cfg);`

`rgb_t` ve `led_role_t` tiplerinin `settings.h`'den görülebilmesi için gerekirse `lights.h`'deki tip tanımları `led_types.h`'ye taşınır. Bu karar uygulayıcıya bırakılmıştır; içerme döngüsü olmamalı.

- [ ] **Step 1: Başarısız testleri yaz** (`test/test_settings.c`)

`test_defaults_match_config` (birkaç alan `config.h` makrolarıyla eşit: `ch.steer == CH_STEER`, `steer.max_us == STEER_MAX_US`, `led_brightness == LED_BRIGHTNESS_PCT`, `led_count[0] == 1`), `test_defaults_valid` (`settings_validate` true), `test_validate_rejects` (her biri ayrı kopya üzerinde: `steer.min_us = 2000, max_us = 1000`; `thr.trim_us = 600`; `thr_fwd_pct = 101`; `switch_low_us = 1800` (high 1750); `ch.throttle = 16`; `led_count[2] = 9`; `failsafe_ms = 10`; `link_frames = 0`; `led_role[0][0] = 3` → hepsi false).

`test_control.c` ve `test_lights.c`'deki çağrılar yeni imzaya güncellenir. Her test `settings_t cfg; settings_defaults(&cfg);` ile başlar. Yeni testler:
- `test_runtime_channel_map` (`cfg.ch.steer = 1` iken direksiyon CH2'yi izler)
- `test_runtime_failsafe_ms` (`cfg.failsafe_ms = 300` iken 200 ms boşluk failsafe yapmaz)
- `test_lights_runtime_color` (`cfg.color_brake = {0,0,255}` iken fren rengi mavi)

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `./build.sh test`
Expected: derleme hatası (yeni imzalar yok).

- [ ] **Step 3: Uygula**

- `settings_defaults` değerleri `config.h`'den doldurur.
- Mevcut `_Static_assert`'ler `settings.c`'ye taşınır.
- `control.c` ve `lights.c` artık `config.h` ayar makrolarını kullanmaz. `SBUS_RAW_*`, `US_*` sabitlerini kullanmaya devam eder.
- `streak`, `cfg->link_frames`'te doyar.
- `settings_validate` sınırları wire format tablosundakilerle aynıdır.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `./build.sh test`
Expected: tüm testler PASS. Firmware (`main.c`) bu adımda henüz derlenmeyebilir; Task 7'de bağlanır.

- [ ] **Step 5: Commit**

```bash
git add src/settings.* src/control.* src/lights.* test/
git commit -m "Ayarlar calisma aninda: settings_t, varsayilanlar, dogrulama; control ve lights ayar alir"
```

### Task 3: Ayar modunda kontrol davranışı

**Files:**
- Modify: `src/control.c`, `test/test_control.c`

**Interfaces:**
- Consumes: `control_update(..., bool config_mode)` (Task 2)
- Produces: yukarıdaki imzanın davranışı

- [ ] **Step 1: Başarısız testleri yaz**

- `test_config_mode_holds_esc_neutral`: arm edilmiş, gaz tam ileri, `config_mode = true` → `throttle_us == 1500`, `armed == false`, `braking == false`.
- `test_config_mode_steering_live`: `config_mode = true`, direksiyon ham değeri 1811 → `steer_us == 2000`; `cfg.steer.trim_us = 20` ve ham orta → `steer_us == 1520`.
- `test_config_mode_blocks_arming`: gaz nötr, `config_mode = true` → `armed` false kalır.
- `test_config_exit_requires_neutral_to_rearm`: önce `config_mode = true` ve gaz tam ileri; sonra `config_mode = false`, gaz hâlâ ileri → `throttle_us == 1500`; gaz nötre gelince arm olur ve ileri gaz geçer.
- `test_config_mode_failsafe_still_works`: `config_mode = true`, 200 ms paket yok → `link == LINK_FAILSAFE`.

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `./build.sh test`
Expected: `test_control` FAIL (config_mode yok sayılıyor).

- [ ] **Step 3: Uygula**

`config_mode` true iken arm adımı atlanır, `armed = false` yapılır, gaz 1500'de kalır. Diğer çıkışlar normal hesaplanır.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `./build.sh test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/control.c test/test_control.c
git commit -m "Ayar modu: ESC notr, arm yok, direksiyon/gimbal canli"
```

### Task 4: Parametre tablosu

**Files:**
- Create: `src/params.c`, `src/params.h`, `test/test_params.c`
- Modify: `test/CMakeLists.txt`

**Interfaces:**
- Consumes: `settings_t`, `settings_defaults`, `settings_validate` (Task 2)
- Produces:
  - `typedef enum { PT_BOOL, PT_U8, PT_I16, PT_U16, PT_RGB } param_type_t;`
  - `typedef struct { uint16_t id; param_type_t type; int32_t min, max, def; const char *name; } param_desc_t;`
  - `typedef enum { PARAM_OK = 0, PARAM_BAD_ID = 3, PARAM_OUT_OF_RANGE = 4, PARAM_INVALID_COMBO = 5 } param_err_t;` (sayılar NACK kodlarıyla aynı)
  - `uint16_t param_count(void);`
  - `bool param_desc(uint16_t index, param_desc_t *out);` (`def`, `settings_defaults`'tan hesaplanır)
  - `bool param_get(const settings_t *s, uint16_t id, int32_t *out);`
  - `param_err_t param_set(settings_t *s, uint16_t id, int32_t value);` (başarısızsa `*s` değişmez)

- [ ] **Step 1: Başarısız testleri yaz**

- `test_count_is_75`
- `test_ids_unique_and_names_unique`
- `test_desc_defaults_match_settings`: her parametre için `param_get(defaults)` == `desc.def`.
- `test_get_set_roundtrip`: her parametreye kendi min'ini ve max'ını yazmayı dener. `PARAM_OK` ise `param_get` aynı değeri döner; `INVALID_COMBO` ise ayar değişmemiş olmalı.
- `test_set_out_of_range`: `steer.trim = 501` → `OUT_OF_RANGE`.
- `test_set_unknown_id`: id 7 → `BAD_ID`.
- `test_set_rejects_min_above_max`: `steer.min = 1900` iken `steer.max = 1800` → `INVALID_COMBO`, ayar aynı kalır.
- `test_role_id_mapping`: id 100 + 2×8 + 3 → `led_role[2][3]`.
- `test_rgb_roundtrip`: `led.color.brake = 0x0000FF` → `color_brake == {0,0,255}`.
- `test_bool_rejects_2`.

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `./build.sh test`
Expected: `test_params` derlenmez.

- [ ] **Step 3: Uygula**

- Tablo statik bir dizidir: her girişte id, ad, tip, min, max ve settings içindeki alanın adresini veren erişim bilgisi bulunur (ofset ya da küçük bir switch; seçim uygulayıcıya ait).
- `param_set` önce kopya üzerinde yazar, `settings_validate` geçerse kopyayı uygular.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `./build.sh test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/params.* test/test_params.c test/CMakeLists.txt
git commit -m "Parametre tablosu: 75 parametre, sabit kimlikler, sinir ve kural kontrolu"
```

### Task 5: Flash kayıt biçimi (saf mantık)

**Files:**
- Create: `src/store.c`, `src/store.h`, `test/test_store.c`
- Modify: `test/CMakeLists.txt`

**Interfaces:**
- Consumes: `crc32_ieee` (Task 1), `param_count`, `param_desc`, `param_get`, `param_set` (Task 4), `settings_defaults`, `settings_validate` (Task 2)
- Produces:
  - `#define STORE_SECTOR_SIZE 4096`
  - `typedef enum { STORE_LOADED, STORE_DEFAULTS_EMPTY, STORE_DEFAULTS_INVALID } store_result_t;`
  - `store_result_t store_load(const uint8_t *sec0, const uint8_t *sec1, settings_t *out, uint8_t *active_sector, uint32_t *sequence);`
  - `size_t store_serialize(const settings_t *s, uint32_t sequence, uint8_t *buf, size_t cap);` (dönen uzunluk 256'nın katına 0xFF ile doldurulur, flash programlama birimi)

  Yazma hedefi her zaman `active_sector`'ün tersidir, yeni `sequence = eski + 1`. Hiç kayıt yoksa hedef sektör 0'dır, `sequence` 1'dir.

- [ ] **Step 1: Başarısız testleri yaz**

İki sektör RAM'de `0xFF` dolu dizilerle taklit edilir. Testler:
- `test_load_empty_gives_defaults` → `STORE_DEFAULTS_EMPTY`
- `test_roundtrip`: değişik ayarlar → serialize → yükle, değerler eşit
- `test_picks_higher_sequence`: iki geçerli kayıt varsa yüksek `sequence` kazanır
- `test_sequence_wraps_compare`: `0xFFFFFFFF` ile 0 karşılaştırması seri aritmetikle (`(int32_t)(a - b) > 0`)
- `test_load_falls_back_on_torn_record`: yeni kaydın son 10 baytı `0xFF` (yarım yazılmış) → eski kayıt yüklenir
- `test_bad_crc_ignored`
- `test_unknown_id_skipped`: elle kayda id 999 eklenir, yükleme başarılı
- `test_missing_param_gets_default`: kayıtta sadece `steer.trim` var → diğerleri varsayılan
- `test_unknown_format_version_rejected` → `STORE_DEFAULTS_INVALID`
- `test_invalid_combo_record_rejected`: kayıtta `steer.min = 1900, steer.max = 1800` → varsayılanlar, `STORE_DEFAULTS_INVALID`
- `test_serialize_fits_sector`: 75 parametre × 6 + 16 ≤ 4096

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `./build.sh test`
Expected: `test_store` derlenmez.

- [ ] **Step 3: Uygula**

Yüklemede çiftler `param_set` ile tek tek uygulanır. Kural ihlalleri sıraya bağlı olmasın diye, yükleme önce değerleri ham olarak bir kopyaya yazar, sonra tek seferde `settings_validate` uygular.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `./build.sh test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/store.* test/test_store.c test/CMakeLists.txt
git commit -m "Flash kayit bicimi: iki sektor, sira numarasi, CRC32, yarim kayda karsi geri donus"
```

### Task 6: Protokol işleyici ve ayar modu yönetimi

**Files:**
- Create: `src/proto.c`, `src/proto.h`, `test/test_proto.c`
- Modify: `test/CMakeLists.txt`

**Interfaces:**
- Consumes: `frame_t`, `frame_encode` (Task 1), `settings_t` (Task 2), `param_*` (Task 4), `control_out_t`, `sbus_frame_t`
- Produces:
  - `typedef struct { uint8_t buf[2048]; uint16_t head, tail; } proto_txq_t;` + `size_t proto_txq_pop(proto_txq_t *q, uint8_t *out, size_t max);` (gönderilecek baytlar)
  - `typedef enum { PROTO_ACT_NONE, PROTO_ACT_SAVE, PROTO_ACT_REBOOT, PROTO_ACT_BOOTSEL } proto_action_t;`
  - `typedef struct { settings_t *cfg; const char *fw_version; const char *board; uint8_t reset_reason; bool defaults_loaded; bool unsaved; bool config_mode; uint32_t last_rx_ms; int16_t session_rate_hz; /* -1 = ayardaki değer */ uint32_t next_status_ms; uint8_t pending_seq; proto_action_t pending; proto_txq_t tx; } proto_t;`
  - `void proto_init(proto_t *p, settings_t *cfg, const char *fw_version, const char *board, uint8_t reset_reason, bool defaults_loaded);`
  - `proto_action_t proto_handle(proto_t *p, const frame_t *f, uint32_t now_ms, bool armed, uint16_t throttle_us);`
  - `void proto_action_done(proto_t *p, bool ok);` (SAVE için ACK ya da NACK(FLASH_FAIL), REBOOT/BOOTSEL için ACK; `ok = true` olan SAVE `unsaved`'ı temizler)
  - `void proto_tick(proto_t *p, uint32_t now_ms, bool usb_connected, const proto_status_in_t *st);` (zaman aşımı, bağlantı kesilmesi, `STATUS` yayını)
  - `typedef struct { const sbus_frame_t *frame; const control_out_t *out; bool armed; uint16_t loop_max_us; uint16_t rx_crc_errors; } proto_status_in_t;`

Kurallar:
- `last_rx_ms`, `proto_handle` her çağrıldığında güncellenir.
- Ayar modunda `now − last_rx_ms > 3000` olursa ya da `usb_connected` false olursa `config_mode = false`. Bağlantı kesilmesi `session_rate_hz`'i de −1'e döndürür.
- `STATUS`, bağlı iken ve oran > 0 iken `1000/oran` ms'de bir gönderilir. Kuyrukta 256 bayttan az yer kaldıysa gönderilmez.
- REBOOT/BOOTSEL'de ACK, eylem dönmeden önce kuyruğa yazılır. Ana program kuyruğu boşaltıp ~50 ms bekledikten sonra eylemi yapar ve `proto_action_done` çağırmaz.
- SAVE'de ACK yazılmaz. Yanıtı `proto_action_done` üretir.

- [ ] **Step 1: Başarısız testleri yaz**

Kuyruktaki baytlar `frame_rx` ile geri çözülerek kontrol edilir. Testler:
- `test_hello_returns_device_info`: proto 1.0, `param_count == 75`, fw sürüm metni
- `test_unknown_msg_nack` (tip 0x55 → NACK 1)
- `test_bad_len_nack` (PARAM_GET 1 bayt → NACK 2)
- `test_param_desc_and_get`
- `test_set_outside_config_rejected` → NACK 7
- `test_config_enter_disarmed_ok`
- `test_config_enter_armed_moving_rejected` (armed, throttle 1700 → NACK 6)
- `test_config_enter_armed_neutral_ok` (armed, throttle 1520, deadband 50 → ACK)
- `test_set_in_config_applies_and_marks_unsaved`
- `test_set_invalid_combo_nack5`
- `test_save_returns_action_then_ack`
- `test_save_flash_fail_nack8`
- `test_reset_defaults_in_config`
- `test_config_timeout_exits` (3001 ms sessizlik)
- `test_ping_keeps_config_alive` (2900 ms'de bir PING, 10 sn boyunca mod açık)
- `test_disconnect_exits_config`
- `test_status_rate_and_layout` (10 Hz'te 1 sn'de 10 STATUS, payload 51 bayt, bayraklar doğru)
- `test_telemetry_rate_session_override` (TELEMETRY_RATE 0 → STATUS yok; bağlantı kesilip gelince ayardaki orana döner)
- `test_status_dropped_when_queue_full`
- `test_reboot_requires_config_and_acks`

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `./build.sh test`
Expected: `test_proto` derlenmez.

- [ ] **Step 3: Uygula**

`proto.c` donanım çağrısı yapmaz; tüm çıktılar `tx` kuyruğuna gider.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `./build.sh test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/proto.* test/test_proto.c test/CMakeLists.txt
git commit -m "Protokol isleyici: mesajlar, ayar modu, zaman asimi, STATUS yayini"
```

### Task 7: Firmware entegrasyonu (USB, flash, ana döngü)

**Files:**
- Create: `src/hw_usb.c`, `src/hw_usb.h`, `src/hw_flash.c`, `src/hw_flash.h`
- Modify: `src/main.c`, `src/hw_pwm.c`, `src/hw_pwm.h`, `CMakeLists.txt`, `test/CMakeLists.txt`
- Delete: `src/debug.c`, `src/debug.h`, `test/test_debug.c`

**Interfaces:**
- Consumes: `proto_*` (Task 6), `store_*` (Task 5), `settings_*` (Task 2), `control_*` (Task 3)
- Produces (sadece firmware):
  - `size_t hw_usb_read(uint8_t *buf, size_t max);` (bloklamaz)
  - `size_t hw_usb_write(const uint8_t *buf, size_t n);` (yazabildiği kadar yazar, bloklamaz)
  - `bool hw_usb_connected(void);`
  - `void hw_flash_read_sectors(const uint8_t **sec0, const uint8_t **sec1);` (XIP adresleri)
  - `bool hw_flash_write_sector(uint8_t sector, const uint8_t *buf, size_t len);`
  - `void hw_fan_set(uint8_t duty_pct);`

- [ ] **Step 1: CMake ve kaldırmalar**

- `debug.c`/`test_debug.c` kaldırılır; ilgili testler test CMake'inden çıkar.
- Firmware kaynaklarına yeni dosyalar eklenir; `pico_flash` bağlanır.
- `PICO_STDIO_ENABLE_CRLF_SUPPORT=0`, `FW_VERSION="0.2.0"` tanımları eklenir.
- Derleme sonrası, `rc_controller.bin` boyutunun `PICO_FLASH_SIZE_BYTES − 8192`'yi aşmadığını kontrol eden bir adım eklenir (aşarsa hata).

- [ ] **Step 2: `hw_usb.c`**

- Okuma: `stdio_getchar_timeout_us(0)` döngüsüyle en fazla `max` bayt; `PICO_ERROR_TIMEOUT`'ta durur.
- Yazma: TinyUSB'nin `tud_cdc_write_available()` değeri kadar `tud_cdc_write` ve `tud_cdc_write_flush`.
- `pico_stdio_usb` arka plan görevi ile çakışmayı önlemek için SDK'nın `stdio_usb` kilidi ya da eşdeğeri kullanılmalı. Bu, uygulayıcının SDK kaynağına bakıp vereceği bir ruling'dir; ledger'a yazılır.
- Hiçbir çağrı 2 ms'den uzun beklememeli.

- [ ] **Step 3: `hw_flash.c`**

- Sektör adresi: `XIP_BASE + PICO_FLASH_SIZE_BYTES − 8192 + sektör × 4096`.
- Yazma şu sırayla yapılır:
  1. `flash_safe_execute` içinde `flash_range_erase` + `flash_range_program`
  2. watchdog durdurma ve yeniden başlatma bu çağrının çevresinde
  3. bitince XIP üzerinden okuyup karşılaştırma; eşit değilse false

- [ ] **Step 4: `main.c`**

Açılış sırası:
1. PWM, fan
2. stdio
3. `settings_defaults`
4. `store_load` (XIP sektörleri); `defaults_loaded = sonuç != STORE_LOADED`
5. fan'ı `fan_duty` ile ayarla
6. SBUS, ws2812
7. `proto_init` (`reset_reason = watchdog_caused_reboot() ? 1 : 0`)
8. watchdog

Döngü:
1. `watchdog_update`
2. SBUS oku → `control_on_frame(..., &cfg)`
3. USB'den en fazla 256 bayt oku → `frame_rx_feed` → her çerçeve için `proto_handle`
4. `control_update(..., &cfg, proto.config_mode)`, PWM yaz
5. fan duty değiştiyse `hw_fan_set`
6. ışıklar ayarlardaki sayı, rol ve parlaklıkla
7. `proto_tick`
8. `proto_txq_pop` → `hw_usb_write`
9. eylemler:
   - **SAVE:** PWM'yi nötrle (ESC 1500, direksiyon son değer) → `store_serialize` → hedef sektöre `hw_flash_write_sector` → `proto_action_done(ok)`. Başarılı olursa aktif sektör ve sıra güncellenir.
   - **REBOOT / BOOTSEL:** kuyruğu en fazla 50 ms boşalt → `watchdog_reboot(0, 0, 0)` ya da `rom_reset_usb_boot(0, 0)`.
10. döngü süresinin en büyük değeri `time_us_32` farkıyla izlenir.

- [ ] **Step 5: Derle ve testleri çalıştır**

Run: `./build.sh all`
Expected: tüm host testleri PASS, firmware `-Wall -Wextra` ile uyarısız derlenir, boyut kontrolü geçer.

- [ ] **Step 6: Commit**

```bash
git add -A src CMakeLists.txt test
git commit -m "Firmware entegrasyonu: USB protokolu, flash'ta ayarlar, ayar modu; metin debug kaldirildi (v0.2.0)"
```

### Task 8: Rust `picolink` kütüphanesi

**Files:**
- Create: `host/Cargo.toml` (workspace), `host/picolink/Cargo.toml`, `host/picolink/src/{lib.rs,crc.rs,cobs.rs,frame.rs,msg.rs,link.rs,device.rs,uf2.rs,drive.rs}`, `host/picolink/tests/vectors.rs`
- Modify: `.gitignore` (`host/target/`)

**Interfaces:**
- Consumes: wire format bölümü, `test/vectors/frames.txt` (Task 1)
- Produces:
  - `pub fn crc16_ccitt(&[u8]) -> u16; pub fn crc32_ieee(&[u8]) -> u32;`
  - `pub fn encode_frame(ty: u8, seq: u8, payload: &[u8]) -> Vec<u8>; pub struct FrameDecoder; impl FrameDecoder { pub fn push(&mut self, b: u8) -> Option<Frame>; pub fn errors(&self) -> u32 }`
  - `pub enum Request { Hello, ParamDescGet(u16), ParamGet(u16), ParamSet(u16, i32), Save, ResetDefaults, TelemetryRate(u8), ConfigEnter, ConfigExit, Ping, Reboot, RebootBootsel }`
  - `pub enum Response { DeviceInfo(DeviceInfo), Status(Status), ParamDesc(ParamDesc), ParamValue { id: u16, value: i32 }, Ack, Nack(NackCode) }` (tam alanlar wire format'a göre)
  - `pub struct Link;`
    - `Link::open(port: &str) -> Result<Link>`
    - `Link::request(&self, req: Request, timeout: Duration) -> Result<Response>`
    - `Link::status_rx(&self) -> std::sync::mpsc::Receiver<Status>`

    Arka plan okuyucu iş parçacığı yanıtları `seq` ile eşler, `STATUS`'ları kanala verir. `Link` `Send + Sync`.
  - `pub fn find_ports() -> Vec<String>` (VID 0x2E8A, PID 0x0009)
  - `pub fn uf2_check(bytes: &[u8]) -> Result<()>`: 512 baytlık bloklar, magic'ler; aile kimlikleri sadece 0xE48BFF59 ve 0xE48BFF57 olabilir ve en az bir 0xE48BFF59 bloğu bulunmalı.
  - `pub fn find_boot_drive() -> Option<PathBuf>`
    - Linux: `lsblk -rno PATH,LABEL,MOUNTPOINT` içinde etiketi `RP2350` olan; bağlı değilse `udisksctl mount -b`.
    - Windows: A–Z sürücüler içinde `INFO_UF2.TXT` dosyası "RP2350" içeren.
  - `pub fn trigger_1200_baud(port: &str) -> Result<()>`
  - `pub fn with_config<T>(link: &Link, f: impl FnOnce(&Link) -> Result<T>) -> Result<T>`: önce `ConfigEnter`, ardından `f` çalışırken her 1 sn'de `Ping` gönderen bir yardımcı iş parçacığı, en sonda (hata olsa da) `ConfigExit`.

- [ ] **Step 1: Başarısız testleri yaz**

`tests/vectors.rs` dosyası `../../test/vectors/frames.txt`'yi okur. Testler:
- `crc_check_values`
- `vectors_encode`
- `vectors_decode`
- `decoder_garbage_then_valid`
- `decoder_bad_crc_counts_error`

`msg.rs` içinde birim testleri:
- her `Request`'in bayt düzeni
- `Status` 51 baytlık örnekten çözülür
- `DeviceInfo` metin alanları
- `Nack` kodları

`uf2.rs`:
- `build/` yoksa küçük sentetik bir UF2 ile geçerli/aile yanlış/magic yanlış

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `cd host && cargo test`
Expected: derleme hatası (modüller boş).

- [ ] **Step 3: Uygula**

Bağımlılıklar: `serialport`, `thiserror`. Platforma özel kod `cfg(target_os)` ile ayrılır.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `cd host && cargo test && cargo clippy -- -D warnings`
Expected: PASS, uyarı yok.

- [ ] **Step 5: Commit**

```bash
git add host .gitignore
git commit -m "picolink: Rust protokol kutuphanesi, seri baglanti, cihaz bulma, UF2 yukleme"
```

### Task 9: `picoctl`, `build.sh` ve dokümanlar

**Files:**
- Create: `host/picoctl/Cargo.toml`, `host/picoctl/src/main.rs`
- Modify: `host/Cargo.toml`, `build.sh`, `README.md`, `README.en.md`

**Interfaces:**
- Consumes: `picolink` (Task 8)
- Produces: `picoctl [--port P] info | status | params | get <ad> | set <ad> <değer> | save | defaults | reboot | bootsel | flash <uf2>`
  - `set`, `save`, `defaults`, `reboot`, `bootsel` → `with_config` ile
  - `set` ve `get` adla çalışır; ad → kimlik eşlemesi açılışta `PARAM_DESC` taramasıyla yapılır
  - `rgb` tipi `#RRGGBB` olarak yazılır ve okunur
  - `bool` tipi `true`/`false`

  `flash` akışı:
  1. `uf2_check`
  2. BOOTSEL'e geçiş, sırayla: sürücü zaten varsa → doğrudan; `HELLO` 500 ms'de yanıt verirse → `RebootBootsel` (with_config); vermezse → 1200 baud; yine yoksa "BOOTSEL düğmesine basılı tutarak tak" (30 sn bekle)
  3. sürücüye kopyala, `sync`
  4. port geri gelince `HELLO` ile sürümü yazdır (en fazla 15 sn)

- [ ] **Step 1: Başarısız testi yaz**

`main.rs` içindeki saf yardımcılar için birim testleri:
- `parse_value(type, "#FF0000") == 0xFF0000`
- `parse_value(Bool, "true") == 1`
- `parse_value(I16, "-20") == -20`
- aralık dışı metin → hata
- `format_status_line(&Status)` beklenen metni üretir: alan adları v0.1.1 debug satırıyla aynı (`link=OK arm=1 ch=... steer= thr= g1= g2= lights= turn= brake=`) ve sonuna `cfg=` eklenir

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `cd host && cargo test -p picoctl`
Expected: FAIL.

- [ ] **Step 3: Uygula**

`clap` derive kullanılır. Hata mesajları Türkçe yazılır (projenin dili).

- [ ] **Step 4: `build.sh`**

- `host` komutu: `cargo build --release --manifest-path host/Cargo.toml`.
- `test`: C testlerinden sonra `cargo test --manifest-path host/Cargo.toml`.
- `monitor`: `host/target/release/picoctl status` (yoksa önce derler).
- `flash`: `picoctl flash build/rc_controller.uf2`; picoctl derlenemezse eski bash akışına düşer.
- Yardım metni güncellenir.

- [ ] **Step 5: README'ler**

- Debug bölümü `picoctl status` ile değiştirilir.
- Yeni "Ayarlar (çalışma anında)" bölümü: ayar modu, `picoctl set/save`, parametre adları tablosunun özeti.
- Kurulum bölümüne Rust (`rustup`) ve seri port izni notu eklenir (Arch `uucp`, Debian `dialout`), alternatif olarak bir udev kuralı örneği (`ATTRS{idVendor}=="2e8a", MODE="0666"`).
- İki dilde de aynı içerik.

- [ ] **Step 6: Çalıştır**

Run: `./build.sh all`
Expected: C testleri PASS, `cargo test` PASS, firmware derlenir.

- [ ] **Step 7: Commit**

```bash
git add host build.sh README.md README.en.md
git commit -m "picoctl araci, build.sh entegrasyonu ve README guncellemesi"
```

## Final checks (donanımda, kullanıcıyla)

Bu adımlar kullanıcının kartıyla yapılır. Seri port izni gerekir (kullanıcı `uucp` grubuna eklendi; yeniden oturum açılmış olmalı).

1. `./build.sh flash` → kart v0.2.0 ile açılır. Expected: `picoctl info` → `fw 0.2.0, proto 1.0, 75 parametre`.
2. `picoctl status` → kumanda açıkken `link=OK`, kanallar oynar.
3. `picoctl set steer.trim 20` → direksiyon servosu canlı kayar. `picoctl save`, ardından kartın elektriğini kesip aç → `picoctl get steer.trim` = 20.
4. Araç arm, gaz ileri iken `picoctl set steer.trim 0` → "araç hareket halinde" hatası (NACK ARMED). Tekerlekler havada test edilir.
5. `picoctl status` açıkken USB kablosunu çıkar/tak → araç çalışmaya devam eder; ayar modu kapanmış olur.
6. `picoctl flash build/rc_controller.uf2` → düğmeye basmadan güncellenir.
