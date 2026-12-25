# Masaüstü Ayar ve Durum Uygulaması — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Linux ve Windows'ta çalışan, KompozR ile yazılmış bir masaüstü uygulaması. Kartın durumunu canlı gösterir, ayarları gruplu ekranlarda değiştirir, profilleri saklayıp karta uygular ve firmware'i düğmesiz günceller. Bağlantı yalnız USB üzerindendir.

**Architecture:**
- picolink'e üç parça eklenir:
  - `Transport` soyutlaması (testler için bellek içi sahte taşıyıcıyla),
  - uzun ömürlü `ConfigSession`,
  - picoctl'den taşınan `flash_firmware` akışı.
- Uygulama (`host/app`) üç katmandır:
  1. **saf model:** parametre tablosu, profil, ışık hesabı, metinler;
  2. **bağlantı yöneticisi:** kendi `std::thread`'inde çalışır, komut kanalı alır, durumunu `MutableStateFlow` ile yayınlar, `DeviceIo` trait'i üzerinden sahteyle test edilir;
  3. **KompozR arayüzü:** Rust söz dizimi, Material 3; başsız UI testleri.
- Firmware'de tek değişiklik: yeniden başlatma `rom_reboot` ile yapılır (v0.2.1).

**Tech Stack:** Rust 1.99 (host çalışma alanı edition 2021). KompozR v0.4.0 (git). picolink, serialport, serde/serde_json, dirs. C11 / Pico SDK 2.2 (yalnız Task 1).

**Spec:** `docs/superpowers/specs/2026-12-25-masaustu-uygulamasi-design.md` (önceki adım: `docs/superpowers/specs/2026-12-25-ayarlar-ve-usb-protokolu-design.md`).

## Global Constraints

- **KompozR bağımlılığı:** `kompoz = { git = "https://github.com/kasimtmc/KompozR", tag = "v0.4.0", features = ["material3", "icons", "vico", "colorpicker", "filekit", "resources"] }`; dev-dependencies'te aynı kaynak, `features = ["test"]`. Yerel yol bağımlılığı yok. Ayrı `kompoz-*` crate'leri doğrudan eklenmez.
- **Crate:** `host/app`, paket adı `pico-rc-app`, ikili adı `pico-rc`, `host/Cargo.toml` çalışma alanı üyesi. Arayüz Rust söz dizimiyle (`#[kompozable]`).
- **Protokol değişmez.** Uygulama yalnız mevcut mesajları kullanır. Firmware'de tek değişiklik Task 1.
- **UI iş parçacığı hiç beklemez.** Seri port işleri bağlantı yöneticisinin `std::thread`'inde ya da picolink'in okuyucu iş parçacığında yürür. `with_background` havuzu sonsuz döngüler için kullanılmaz.
- **Ayar modu:**
  - Yalnız Ayarlar sayfasındaki ilk değişiklikte ya da profil uygularken girilir.
  - Ayarlar sayfasından çıkınca, pencere kapanınca ve bağlantı kopunca `CONFIG_EXIT` gönderilir.
  - Ayar modundayken saniyede en az bir `PING` gider.
- **Flash'a yazma** yalnız "Kaydet" ve "Profili karta uygula" ile yapılır.
- **Kart esastır.** Bağlanınca kendiliğinden ayar gönderilmez, "etkin profil" yoktur.
- **STATUS hızı:** Durum sayfası görünürken `TELEMETRY_RATE(20)`, diğer sayfalarda `TELEMETRY_RATE(10)`, her bağlantıda ve sayfa değişiminde yeniden.
- **Kaydırıcı gönderimi:** parametre başına en fazla 10/sn, son değer kazanır, son değer mutlaka gönderilir.
- **Profil dosyası:**
  - Yer: `dirs::config_dir()/pico-rc/profiller/<ad>.json`.
  - Biçim: `{"surum": 1, "ad", "olusturma" (RFC 3339), "firmware", "parametreler": {"<ad>": {"deger", "tip", "min", "max", "varsayilan"}}}`.
  - `tip` ∈ `bool|u8|i16|u16|rgb`. rgb değerleri `"#RRGGBB"` metni, diğerleri sayı.
  - `surum` ≠ 1 olan dosya okunmaz ve hata gösterilir.
- **Uygulamanın parametre tablosu** yalnız sunum tutar (grup, Türkçe etiket, birim, bileşen). Tip ve aralık her zaman karttan ya da profilden gelir.
- **Arayüz metinleri Türkçe**, `kompoz` resources ile tek yerde.
- **NACK metinleri:**
  - `ARMED` → "Araç hareket halinde: gazı ortala"
  - `INVALID_COMBO` → "Bu değer diğer ayarlarla çelişiyor (ör. min, max'tan büyük)"
  - `OUT_OF_RANGE` → "Değer aralık dışında"
  - `FLASH_FAIL` → "Flash'a yazılamadı"
  - `NOT_IN_CONFIG` → uygulama ayar moduna yeniden girip bir kez tekrar dener; yine olursa "Ayar moduna girilemedi"
- **Commit mesajlarında model adı ve Co-Authored-By satırı yok.**
- `./build.sh all` her görevin sonunda geçer. Rust uyarısız, `cargo clippy --all-targets -- -D warnings` temiz.

## Review Focus

1. **Ayar değiştirirken ya da profil uygularken kablo çekilir.** Uygulama donmaz, "Kart bulunamadı"ya döner, yarım işlem "başarılı" görünmez. Tekrar takınca kart değerleri yeniden okunur. (Task 7: `kablo_cekilince_kart_bulunamadi`, `profil_uygularken_kopma_hata_doner`)
2. **Ayar moduna giriş `ARMED` ile reddedilir.** Uyarı çıkar, değer gönderilmez, ekran eski değeri gösterir. (Task 7: `config_enter_armed_degeri_geri_alir`; Task 9: `armed_iken_alan_eski_degerde`)
3. **Profilde kartta olmayan, tipi farklı ya da aralık dışı parametre var.** Atlanır ve listelenir; geri kalanı uygulanır. (Task 6: `fark_bilinmeyen_ve_aralik_disi_atlanir`)
4. **Profil, min'i kartın mevcut max'ının üstüne çıkarıyor.** Gönderim sırası `INVALID_COMBO`'ya düşmez: önce genişleten, sonra daraltan değerler. (Task 6: `uygulama_sirasi_min_max_cakismaz`)
5. **Uygulama ayar modundayken kapatılır ya da Ayarlar sayfasından çıkılır.** `CONFIG_EXIT` gider. Kaydedilmemiş değişiklik varsa önce sorulur; "Değişiklikleri at" kayıtlı değerleri geri gönderir. (Task 3: `session_drop_config_exit_gonderir`; Task 7: `discard_kayitli_degerleri_gonderir`; Task 9: `cikista_kaydedilmemis_soru`)

---

### Task 1: Firmware — yeniden başlatma `rom_reboot` ile (v0.2.1)

**Files:**
- Modify: `src/main.c` (`reboot()`, yaklaşık satır 90–103)
- Modify: `CMakeLists.txt` (`FW_VERSION="0.2.1"`)

**Interfaces:**
- Consumes: `rom_reboot(uint32_t flags, uint32_t delay_ms, uint32_t p0, uint32_t p1)` (`pico/bootrom.h`), `REBOOT2_FLAG_REBOOT_TYPE_NORMAL`, `REBOOT2_FLAG_NO_RETURN_ON_SUCCESS` (`boot/picoboot_constants.h`).
- Produces: REBOOT komutu RP2350'de açıkça normal açılış ister.

- [ ] **Step 1:** `reboot()` içinde `PROTO_ACT_REBOOT` için `watchdog_reboot(0, 0, 0)` yerine `rom_reboot(REBOOT2_FLAG_REBOOT_TYPE_NORMAL | REBOOT2_FLAG_NO_RETURN_ON_SUCCESS, 10, 0, 0)` çağrılır.
  - `PICO_RP2350` dışında (RP2040) `watchdog_reboot(0, 0, 0)` kalır.
  - `rom_reboot` hata döndürürse yine `watchdog_reboot(0, 0, 0)` ile devam edilir.
  - Kısa bir yorum yazılır: neden (donanım testinde bir kez BOOTSEL'de kaldı; ROM çağrısı açılış türünü açıkça normal yapar).
- [ ] **Step 2:** `CMakeLists.txt`'te `FW_VERSION="0.2.1"`.
- [ ] **Step 3:** Run `./build.sh all`. Expected: C testleri 9/9, cargo testleri geçer, firmware uyarısız derlenir, `==> Hazır: …/build/rc_controller.uf2`.
- [ ] **Step 4:** Commit: `git commit -m "Firmware: yeniden baslatma rom_reboot ile normal acilis (v0.2.1)"`

Donanım doğrulaması (kullanıcıyla, son kontrollerde): `picoctl reboot` beş kez üst üste, her seferinde kart `2e8a:0009` olarak geri gelir.

---

### Task 2: picolink — `Transport` soyutlaması ve sahte taşıyıcı

**Files:**
- Create: `host/picolink/src/transport.rs`
- Modify: `host/picolink/src/link.rs`, `host/picolink/src/lib.rs`
- Test: `host/picolink/src/transport.rs` (birim), `host/picolink/tests/fake_device.rs` (bütünleşik)

**Interfaces:**
- Produces:
  - `pub trait Transport: Send + 'static`:
    - `fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize>` (50 ms civarı zaman aşımında `ErrorKind::TimedOut`),
    - `fn write_all(&mut self, data: &[u8]) -> std::io::Result<()>`,
    - `fn try_clone_box(&self) -> std::io::Result<Box<dyn Transport>>` (okuyucu için ikinci tutamak).
  - `impl Transport for Box<dyn serialport::SerialPort>`.
  - `Link::open(port: &str) -> Result<Link>`: imza aynı; içeride seri portu açıp `Link::with_transport`'u çağırır.
  - `Link::with_transport(t: Box<dyn Transport>) -> Result<Link>`.
  - `pub mod fake` (cfg yok, herkese açık; uygulamanın testleri de kullanır):
    - `pub struct FakeDevice` — bellek içi kart taklidi:
      - parametre tablosu,
      - `config_mode`, `armed`, `unsaved` bayrakları,
      - `HELLO`, `PARAM_DESC_GET`, `PARAM_GET`, `PARAM_SET` (aralık denetimi, ayar modu şartı, `armed` iken `CONFIG_ENTER` → `NACK ARMED`), `SAVE`, `RESET_DEFAULTS`, `TELEMETRY_RATE`, `CONFIG_ENTER/EXIT`, `PING`, `REBOOT*` (ACK).
    - `FakeDevice::new(params: Vec<(ParamDesc, i32)>) -> FakeDevice`.
    - `FakeDevice::transport(&self) -> Box<dyn Transport>`.
    - `FakeDevice::send_status(&self, s: &Status)`.
    - `FakeDevice::disconnect(&self)` → sonraki okumalar `BrokenPipe`.
    - `FakeDevice::set_armed(&self, bool)`.
    - `FakeDevice::requests(&self) -> Vec<Request>` (alınan istekler, sırayla).
    - `FakeDevice::values(&self) -> HashMap<u16, i32>`.
  - `Request::decode(ty: u8, payload: &[u8]) -> Option<Request>` (sahte cihazın istekleri çözmesi için; `Request::encode`'un tersi).
  - Sahte cihaz yanıtları `encode_frame` ile kodlar; çerçeve ve CRC yolu gerçeğiyle aynıdır.

- [ ] **Step 1: Failing tests** in `host/picolink/tests/fake_device.rs`:
  - `hello_sahte_cihazla`: `Link::with_transport(dev.transport())` → `hello()` → `fw_version == "0.2.1"`, `param_count` = tablo boyu.
  - `param_set_ayar_modu_disinda_reddedilir`: `request(ParamSet(..))` → `Response::Nack(NackCode::NotInConfig)`.
  - `armed_iken_config_enter_reddedilir`: `set_armed(true)` → `request(ConfigEnter)` → `Nack(Armed)`.
  - `status_aboneye_ulasir`: `send_status` → `status_rx().recv_timeout(1s)` aynı değeri verir.
  - `kopunca_istek_disconnected`: `disconnect()` → sonraki `request` → `Err(Error::Disconnected)` (1 sn içinde).
- [ ] **Step 2:** Run `cd host && cargo test -p picolink --test fake_device`. Expected: FAIL, `with_transport` / `fake` tanımsız.
- [ ] **Step 3:** `transport.rs` ve `fake` modülü yazılır; `Link`'in yazıcısı ve okuyucusu `Box<dyn Transport>`'a çevrilir. Okuyucu döngüsünün davranışı aynı kalır (`TimedOut`/`Interrupted` yok sayılır, diğer hatada `shutdown`).
- [ ] **Step 4:** Run `cd host && cargo test -p picolink && cargo clippy --all-targets -- -D warnings`. Expected: tüm testler (eskiler dahil) PASS, clippy temiz.
- [ ] **Step 5:** Commit: `git commit -m "picolink: Transport soyutlamasi ve sahte cihaz"`

---

### Task 3: picolink — `ConfigSession`

**Files:**
- Modify: `host/picolink/src/link.rs`, `host/picolink/src/lib.rs`
- Test: `host/picolink/tests/fake_device.rs`

**Interfaces:**
- Consumes: `Link`, `FakeDevice` (Task 2).
- Produces:
  - `pub struct ConfigSession` (`Send`; `Link`'i `Arc<Link>` olarak tutar).
  - `ConfigSession::enter(link: Arc<Link>) -> Result<ConfigSession>`: `CONFIG_ENTER` gönderir (NACK → `Err(Error::Nack(..))`), sonra her 1000 ms'de `PING` atan bir iş parçacığı başlatır.
  - `ConfigSession::exit(self) -> Result<()>`: ping'i durdurur, `CONFIG_EXIT` gönderir.
  - `impl Drop`: `exit` çağrılmadıysa aynısını yapar, hatayı yutar.
  - `with_config` olduğu gibi kalır (picoctl kullanıyor).

- [ ] **Step 1: Failing tests:**
  - `session_ping_atar`: oturum aç, 2,5 sn bekle → `requests()` içinde `ConfigEnter`'dan sonra en az 2 `Ping`.
  - `session_drop_config_exit_gonderir`: oturumu `drop` et → son istek `ConfigExit`; cihazın `config_mode`'u false.
  - `session_armed_iken_acilmaz`: `set_armed(true)` → `enter` → `Err(Error::Nack(NackCode::Armed))`, ping iş parçacığı yok (1,5 sn sonra `Ping` sayısı 0).
  - `session_kopuk_baglantida_drop_takilmaz`: `disconnect()` sonra `drop` 2 sn içinde döner.
- [ ] **Step 2:** Run `cd host && cargo test -p picolink --test fake_device session_`. Expected: FAIL (tanımsız).
- [ ] **Step 3:** Uygula. Ping iş parçacığı bir `mpsc` durdurma kanalıyla `recv_timeout(1s)` bekler; `exit`/`Drop` önce kanala yazar ve iş parçacığını `join` eder.
- [ ] **Step 4:** Run `cd host && cargo test -p picolink && cargo clippy --all-targets -- -D warnings`. Expected: PASS, temiz.
- [ ] **Step 5:** Commit: `git commit -m "picolink: uzun omurlu ConfigSession"`

---

### Task 4: picolink — `flash_firmware` (picoctl'den taşınır)

**Files:**
- Create: `host/picolink/src/flash.rs`
- Modify: `host/picolink/src/lib.rs`, `host/picoctl/src/main.rs` (`flash`, `enter_bootsel`, `reboot_flow` → picolink'e taşınır)
- Test: `host/picolink/src/flash.rs` (birim), `host/picoctl/src/main.rs` (mevcut `reboot_flow` testleri picolink'e taşınır)

**Interfaces:**
- Produces:
  - `pub enum FlashStep { Checking, EnteringBootselProtocol, EnteringBootsel1200, WaitingForButton, WaitingForDrive, Copying(PathBuf), WaitingForBoard, Done(DeviceInfo) }`.
  - `pub struct FlashEnv` — dış dünya kancaları; testler sahtesini verir. Alanlar `Box<dyn FnMut…>`:
    - `find_boot_drive`,
    - `wait_for_boot_drive(Duration)`,
    - `find_ports`,
    - `open_link(&str) -> Result<Link>`,
    - `trigger_1200_baud(&str)`,
    - `copy_uf2(&Path, &Path)`,
    - `sync()`,
    - `sleep(Duration)`.
  - `FlashEnv::real() -> FlashEnv`.
  - `pub fn flash_firmware(uf2: &Path, port_hint: Option<&str>, env: &mut FlashEnv, progress: &mut dyn FnMut(FlashStep)) -> Result<DeviceInfo>`. Sıra picoctl'deki akışın aynısıdır:
    1. `uf2_check`;
    2. sürücü varsa doğrudan kopyala;
    3. yoksa port + `hello(500 ms)` başarılıysa `reboot_flow(RebootBootsel)` ve sürücü 15 sn;
    4. değilse 1200 baud ve 15 sn;
    5. olmazsa `WaitingForButton` ve 30 sn;
    6. kopyala, `sync`;
    7. 15 sn içinde kart dönene kadar `hello`.
  - Hatalar: sürücü yok → `Error::Other("RP2350 sürücüsü bulunamadı")`; kart dönmedi → `Error::Other("kart 15 sn içinde geri gelmedi (yükleme yine de tamamlanmış olabilir)")`; dönen kartın ana sürümü farklı → `ProtoMismatch`.
  - `pub fn reboot_flow(send: impl FnMut(Request) -> Result<Response>, req: Request) -> std::result::Result<(), Error>`: picoctl'deki davranışın aynısı.
  - picoctl `flash` komutu `flash_firmware(.., FlashEnv::real(), ..)` çağırır ve her `FlashStep`'i bugünkü Türkçe satırlarla yazdırır.

- [ ] **Step 1: Failing tests** (`flash.rs`, sahte `FlashEnv` ile):
  - `surucu_varsa_dogrudan_kopyalar`: adımlar `[Checking, Copying(_), WaitingForBoard, Done(_)]`.
  - `protokol_yolu_basarisizsa_1200_baud`: `open_link` hata → `EnteringBootsel1200` adımı görülür, `trigger_1200_baud` bir kez çağrılır.
  - `surucu_hic_gelmezse_dugme_istenir_ve_hata`: `WaitingForButton` görülür, sonuç `Err` ve metin "RP2350 sürücüsü bulunamadı".
  - `gecersiz_uf2_kopyalanmaz`: `copy_uf2` hiç çağrılmaz, sonuç `Err(Error::Uf2(_))`.
  - picoctl'deki `reboot_config_enter_errors_are_reported` ve `reboot_lost_link_after_ack_is_success` testleri `flash.rs`'e taşınır.
- [ ] **Step 2:** Run `cd host && cargo test -p picolink flash`. Expected: FAIL.
- [ ] **Step 3:** Uygula. picoctl'den kopyalanan akış silinir; picoctl yalnız ilerleme yazdırır.
  - Bilinen kusur düzeltilir: 1200 baud yolunda port kaybolunca gelen "seri port hatası" uyarısı ve gereksiz düğme yönergesi. `trigger_1200_baud` hata verse bile önce 15 sn sürücü beklenir; ancak sürücü gelmezse `WaitingForButton`.
  - Test: `1200_hata_verse_de_surucu_beklenir`.
- [ ] **Step 4:** Run `./build.sh all && (cd host && cargo clippy --all-targets -- -D warnings)`. Expected: PASS.
- [ ] **Step 5:** Commit: `git commit -m "picolink: flash_firmware akisi picoctl'den tasindi"`

---

### Task 5: Uygulama iskeleti ve saf model (kart, metinler, ışıklar)

**Files:**
- Create:
  - `host/app/Cargo.toml`, `host/app/src/main.rs`, `host/app/src/lib.rs`
  - `host/app/src/model/mod.rs`, `host/app/src/model/card.rs`, `host/app/src/model/catalog.rs`, `host/app/src/model/lights.rs`, `host/app/src/model/text.rs`
- Modify: `host/Cargo.toml` (members'a `app`)
- Test: her modülün içinde `#[cfg(test)]`

**Interfaces:**
- Consumes: picolink `ParamDesc`, `ParamType`, `Status`, `NackCode`, `LinkState`.
- Produces:
  - **`card.rs`:**
    - `pub struct CardParams { pub descs: Vec<ParamDesc>, pub values: HashMap<u16, i32> }`.
    - `CardParams::by_name(&self, name: &str) -> Option<(&ParamDesc, i32)>`.
    - `pub fn format_value(ty: ParamType, v: i32) -> String`: bool → "açık"/"kapalı", rgb → `#RRGGBB`, diğerleri ondalık.
    - `pub fn parse_value(ty: ParamType, s: &str) -> Option<i32>`.
    - `pub fn type_name(ty: ParamType) -> &'static str` (`bool|u8|i16|u16|rgb`).
    - `pub fn type_from_name(s: &str) -> Option<ParamType>`.
  - **`catalog.rs`** (sunum tablosu):
    - `pub enum Group { Kanallar, Direksiyon, Gaz, Gimbal1, Gimbal2, Guvenlik, Anahtarlar, Isiklar, KoseLed, Fan, Telemetri, Diger }`.
    - `pub enum Widget { Slider, Switch, Color, ChannelPicker, RolePicker, Number }`.
    - `pub struct Entry { pub group: Group, pub label: &'static str, pub unit: &'static str, pub widget: Widget }`.
    - `pub fn entry(name: &str) -> Option<Entry>`: bilinen her ad için (firmware'deki 75 adın hepsi). Tanınmayan ad → `None`, arayüz bunu "Diğer"e koyar.
    - `pub fn group_title(g: Group) -> &'static str`.
    - Kanal seçici 0–15'i "Kanal 1".."Kanal 16" gösterir. Rol seçici 0/1/2'yi "Lamba"/"Sinyal"/"İkisi" gösterir.
  - **`lights.rs`** (firmware `src/lights.c`'nin karşılığı):
    - `pub enum Corner { FL, FR, RL, RR }`.
    - `pub fn pixel(c: Corner, role: u8, st: &Status, cfg: &CardParams, now_ms: u32) -> [u8; 3]`.
    - Kurallar:
      - ön köşe lamba = far açıksa `led.color.white`, değilse kapalı;
      - arka köşe lamba = fren ise `led.color.brake`, değilse far açıksa `led.color.park`, değilse kapalı;
      - sinyal etkin = link failsafe ya da (turn −1 ve sol köşe) ya da (turn +1 ve sağ köşe); `now_ms % blink_ms < blink_ms/2` iken `led.color.amber`;
      - rol 0 lamba, 1 sinyal, 2 ikisi (sinyal yanarken amber, değilse lamba).
    - `pub fn corner_preview(c: Corner, st: &Status, cfg: &CardParams, now_ms: u32) -> Vec<[u8; 3]>`: köşedeki `led.count.*` kadar piksel.
  - **`text.rs`:**
    - `pub fn nack_text(c: NackCode) -> String` (Global Constraints'teki metinler).
    - `pub fn error_text(e: &picolink::Error) -> String`: Türkçe; `Serial`/`Io` "izin" içeriyorsa Linux grubu ipucu eklenir.
    - `pub fn link_text(l: LinkState) -> &'static str`.
  - **`main.rs`:** `App::new("Pico RC").size(1100.dp(), 760.dp()).run(ui::App)`. Bu görevde `ui::App` yalnız "Pico RC" yazan boş bir yüzeydir; Task 8 doldurur.

- [ ] **Step 1: Failing tests:**
  - `format_parse_gidis_donus`: her tip için `parse_value(format_value(v)) == Some(v)`; `parse_value(Rgb, "#ff8000") == Some(0xFF8000)`; `parse_value(Rgb, "ff8000") == None`.
  - `katalog_tum_firmware_adlarini_tanir`: firmware'deki 75 adın listesi (bkz. `test/test_params.c` altın tablosu) teste literal olarak yazılır, her biri için `entry(name).is_some()`; `entry("gps.foo") == None`.
  - `isik_on_kose_far`: far bayrağı açık → FL rol 0 → white rengi; kapalı → `[0,0,0]`.
  - `isik_arka_fren_onceliklidir`: fren ve far açık → RL rol 0 → brake rengi.
  - `isik_sinyal_failsafe_ve_yon`: link failsafe, `now_ms = 0`, blink 500 → dört köşede rol 1 amber; `now_ms = 300` → kapalı. turn −1 → yalnız FL/RL.
  - `nack_metinleri`: `nack_text(Armed)` == "Araç hareket halinde: gazı ortala".
- [ ] **Step 2:** Run `cd host && cargo test -p pico-rc-app`. Expected: FAIL (modüller boş / tanımsız).
- [ ] **Step 3:** Uygula. `Cargo.toml` bağımlılıkları: `picolink` (path), `kompoz` (Global Constraints), `serde` (derive), `serde_json`, `dirs`.
- [ ] **Step 4:** Run `cd host && cargo build -p pico-rc-app && cargo test -p pico-rc-app && cargo clippy --all-targets -- -D warnings`. Expected: PASS. (İlk derleme KompozR'u indirir ve uzun sürer.)
- [ ] **Step 5:** Commit: `git commit -m "Uygulama: iskelet ve saf model (parametre katalogu, isik hesabi, metinler)"`

---

### Task 6: Uygulama modeli — profiller

**Files:**
- Create: `host/app/src/model/profile.rs`
- Test: aynı dosyada `#[cfg(test)]`

**Interfaces:**
- Consumes: `CardParams`, `type_name`/`type_from_name`, `format_value`/`parse_value` (Task 5).
- Produces:
  - `#[derive(Serialize, Deserialize)] pub struct Profile { pub surum: u32, pub ad: String, pub olusturma: String, pub firmware: String, pub parametreler: BTreeMap<String, ProfileParam> }`.
  - `pub struct ProfileParam { pub deger: serde_json::Value, pub tip: String, pub min: i32, pub max: i32, pub varsayilan: i32 }`. rgb için `deger` `"#RRGGBB"` metni, diğerleri sayı.
  - `Profile::from_card(ad: &str, fw: &str, card: &CardParams, now_rfc3339: &str) -> Profile`.
  - `Profile::value_of(&self, name: &str) -> Option<i32>`.
  - `pub struct ProfileStore { dir: PathBuf }`:
    - `ProfileStore::default_dir() -> PathBuf` (`dirs::config_dir()/pico-rc/profiller`),
    - `new(dir)`, `list() -> Vec<Result<Profile, String>>`, `save(&Profile) -> io::Result<()>`, `delete(ad)`, `rename(eski, yeni)`, `import(path) -> Result<Profile, String>`, `export(&Profile, path)`.
    - Dosya adı: `ad`'dan `/ \ : * ? " < > |` çıkarılarak, `.json`.
  - `pub enum DiffItem { Change { name: String, id: u16, card: i32, profile: i32 }, UnknownOnCard(String), TypeMismatch(String), OutOfRange { name: String, value: i32, min: i32, max: i32 } }`.
  - `pub fn diff(p: &Profile, card: &CardParams) -> Vec<DiffItem>`:
    - aralık kartın tanımına göre denetlenir;
    - kartta olup profilde olmayan parametreler listelenmez (karttaki kalır).
  - `pub fn apply_order(changes: &[DiffItem], card: &CardParams) -> Vec<(u16, i32)>`: yalnız `Change`'ler.
    - Sıra: önce "aralığı genişleten" yazımlar (adı `.min` ile biten ve değer azalan, `.max` ile biten ve değer artan), sonra diğerleri, en son "daraltan" min/max yazımları.
    - Böylece min > max ara durumu oluşmaz.

- [ ] **Step 1: Failing tests:**
  - `profil_json_gidis_donus`: `from_card` → `serde_json::to_string` → geri okuma → eşit; rgb alanı JSON'da `"#FF8000"` metni.
  - `surum_1_disi_okunmaz`: `{"surum":2,…}` içeren dosya için `import` → `Err` ve metinde "sürüm".
  - `fark_bilinmeyen_ve_aralik_disi_atlanir`: profilde `gps.rate` (kartta yok) ve `steer.trim = 900` (kart aralığı −500..500) → `UnknownOnCard("gps.rate")`, `OutOfRange{..}`; geçerli `thr.fwd_pct` değişikliği `Change`.
  - `ayni_profil_fark_vermez`: `diff(from_card(card), card)` boş.
  - `uygulama_sirasi_min_max_cakismaz`: karttaki `steer.min=1000, steer.max=1400`, profilde `steer.min=1600, steer.max=2000` → sıra `[steer.max=2000, steer.min=1600]`. Ters durum (`min=1000→900`, `max=2000→1100`) → `[steer.min=900, steer.max=1100]`.
  - `store_kaydet_listele_sil` (`std::env::temp_dir()` altında benzersiz klasör): kaydet → listede → yeniden adlandır → sil → boş.
- [ ] **Step 2:** Run `cd host && cargo test -p pico-rc-app profile`. Expected: FAIL.
- [ ] **Step 3:** Uygula.
- [ ] **Step 4:** Run `cd host && cargo test -p pico-rc-app && cargo clippy --all-targets -- -D warnings`. Expected: PASS.
- [ ] **Step 5:** Commit: `git commit -m "Uygulama: profiller (dosya bicimi, fark, uygulama sirasi)"`

---

### Task 7: Uygulama — bağlantı yöneticisi

**Files:**
- Create: `host/app/src/conn/mod.rs`, `host/app/src/conn/manager.rs`, `host/app/src/conn/device.rs`
- Test: `host/app/tests/manager.rs` (picolink `FakeDevice` ile)

**Interfaces:**
- Consumes: picolink `Link`, `ConfigSession`, `flash_firmware`, `FlashStep`, `FakeDevice` (Task 2–4); `CardParams`, `apply_order`, `nack_text` (Task 5–6).
- Produces:
  - `pub trait DeviceSource: Send + 'static { fn find(&mut self) -> Option<String>; fn open(&mut self, port: &str) -> picolink::Result<Arc<Link>>; }`:
    - gerçeği `find_ports` + `Link::open`;
    - testte `FakeDevice::transport` ile `Link::with_transport`.
  - `pub enum ConnState { NotFound, Connecting(String), NoPermission(String), Incompatible { port: String, reason: String }, Connected(Connected) }`.
  - `pub struct Connected { pub others: usize, pub port: String, pub info: DeviceInfo, pub card: CardParams, pub saved: HashMap<u16, i32>, pub saved_known: bool, pub in_config: bool }`:
    - `saved` = kayıtlı sanılan değerler;
    - `saved_known` = bağlanırken kartın `unsaved` bayrağı kapalıydıysa true.
  - `pub enum Command`:
    - `Set { id: u16, value: i32 }`, `Save`, `Revert`, `Discard`, `ResetDefaults`, `LeaveSettings`,
    - `TelemetryFor(Page)`,
    - `ApplyProfile(Vec<(u16, i32)>)`,
    - `Reboot`, `Bootsel`,
    - `Flash(PathBuf)`,
    - `Quit`.
  - `pub enum Page { Status, Settings, Profiles, Firmware, Device }`.
  - `pub enum Event`:
    - `SetRejected { id: u16, old: i32, reason: String }`,
    - `Saved`, `SaveFailed(String)`,
    - `ConfigDenied(String)`,
    - `ProfileResult { applied: usize, rejected: Vec<(u16, String)>, saved: bool }`,
    - `Flash(FlashStep)`, `FlashDone(Result<String, String>)`,
    - `Info(String)`.
  - `pub struct Manager` — `Manager::start(src: impl DeviceSource) -> ManagerHandle`. Kendi `std::thread`'ini başlatır.
  - `pub struct ManagerHandle`:
    - `state: kompoz MutableStateFlow<ConnState>`,
    - `status: MutableStateFlow<Option<Status>>`,
    - `events: kompoz Channel<Event>` (`try_send`),
    - `fn send(&self, c: Command)`,
    - `Drop`: `Quit` gönderir, iş parçacığını `join` eder.
    - Not: `MutableStateFlow` ve `Channel` KompozR'un `kompoz::coroutines` (ya da prelude) içindeki tipleridir; her iş parçacığından yazılabilir.
  - **Davranış** (spec "Bağlantı yöneticisi" ve "Ayarlar sayfası"):
    - **Bağlanma:**
      - `NotFound` iken her 1 sn `find`. Birden çok kart takılıysa ilki alınır ve `Connected` içinde `others: usize` sayısı tutulur; şerit "(başka N kart yok sayıldı)" ekler;
      - açılınca `hello(500 ms)`:
        - hata `ProtoMismatch`/`Timeout` → `Incompatible`;
        - `Serial` izin hatası → `NoPermission`;
      - sonra tüm `ParamDescGet` + `ParamGet`;
      - ilk STATUS'un `unsaved` bayrağına göre `saved_known`.
    - **Kopma:** `status_rx` kapanınca ya da istek `Disconnected` verince `ConfigSession` bırakılır, `NotFound`'a dönülür. Bu kopuk bağlantıda `CONFIG_EXIT` bekleyip takılmaz.
    - **`Set`:**
      1. ayar oturumu yoksa `ConfigSession::enter`;
      2. `ARMED` → `ConfigDenied(nack_text)` + `SetRejected{old}`;
      3. `ParamSet`;
      4. NACK → `SetRejected { old, reason }` ve `card.values` eski değerde kalır;
      5. `NotInConfig` → oturum yeniden açılır, bir kez tekrar denenir.
    - **Seyreltme:** aynı `id` için bekleyen `Set`'lerden yalnız sonuncusu gönderilir, iki gönderim arası en az 100 ms.
    - **`Save`:** `Save` → ACK'te `saved = card.values.clone()`, `saved_known = true`, `Saved`; NACK → `SaveFailed`.
    - **`Revert`:**
      - `saved_known` ise `saved`'dan farklı değerleri `apply_order` sırasıyla gönderir;
      - değilse `Reboot` gönderir, kart dönünce yeniden okur.
    - **`Discard`:** `Revert` + `LeaveSettings`.
    - **`LeaveSettings`:** oturumu `exit` eder.
    - **`ResetDefaults`:** oturumda `ResetDefaults`, sonra tüm değerleri yeniden okur.
    - **`TelemetryFor(page)`:** `TelemetryRate(20)` (Status) ya da `TelemetryRate(10)`. Her bağlanışta son sayfanınki yeniden gönderilir.
    - **`ApplyProfile(order)`:**
      1. oturum, sırayla `ParamSet`, reddedilenler toplanır;
      2. hiç ret yoksa `Save`;
      3. ret varsa kaydetmez ve `ProfileResult { saved: false }`. Arayüz kullanıcıya sorar, onayda ayrı `Save` gönderir.
      4. Kopma → `ProfileResult` yerine `Info("Bağlantı koptu: profil yarım kaldı, kaydedilmedi")`.
    - **`Flash(path)`:**
      - bağlantı ve oturum bırakılır;
      - `flash_firmware(path, son_port, FlashEnv::real(), ilerleme)`, her adım `Event::Flash`;
      - bitince `FlashDone`, ardından normal arama.
      - Testte `FlashEnv` sahtesi `Manager::start_with_flash_env` ile verilir.
    - **`Quit`:** oturum varsa `exit`, iş parçacığı biter.

- [ ] **Step 1: Failing tests** (`tests/manager.rs`; KompozR akışları UI iş parçacığı gerektirmiyorsa normal test, gerektiriyorsa her test gövdesi `kompoz_test::on_the_ui_thread` içinde):
  - `baglaninca_parametreleri_okur`: `Connected.card.descs.len()` = sahte tablo boyu.
  - `kablo_cekilince_kart_bulunamadi`: `disconnect()` → 2 sn içinde `NotFound`.
  - `set_ayar_moduna_girer_ve_gonderir`: `Set` → cihaz istekleri `[.., ConfigEnter, ParamSet(id, v)]`, cihaz değeri v.
  - `config_enter_armed_degeri_geri_alir`: `set_armed(true)` → `Set` → `ConfigDenied` ve `SetRejected{old}` olayları, cihaz değeri değişmez.
  - `seyreltme_son_deger_kazanir`: 50 ms içinde aynı id'ye 10 `Set` → cihaza en fazla 2 `ParamSet`, son değer cihazda.
  - `discard_kayitli_degerleri_gonderir`: bağlan, `Set`, `Discard` → cihaz değeri bağlantıdaki değer, son istek `ConfigExit`.
  - `unsaved_baglantida_revert_yeniden_baslatir`: sahte cihaz `unsaved` bayrağıyla STATUS gönderir → `saved_known == false` → `Revert` → istekler içinde `Reboot`.
  - `profil_uygularken_kopma_hata_doner`: `ApplyProfile` sırasında `disconnect()` → `Info("Bağlantı koptu…")`, `ProfileResult` yok.
  - `durum_sayfasi_20hz`: `TelemetryFor(Status)` → `TelemetryRate(20)`; `TelemetryFor(Settings)` → `TelemetryRate(10)`.
  - `quit_config_exit_gonderir`: oturum açıkken handle `drop` → son istek `ConfigExit`.
- [ ] **Step 2:** Run `cd host && cargo test -p pico-rc-app --test manager`. Expected: FAIL.
- [ ] **Step 3:** Uygula. Yönetici döngüsü bir `mpsc` komut kanalını 50 ms zaman aşımıyla bekler, her turda STATUS alıcısını boşaltır ve son STATUS'u yayınlar, seyreltilmiş `Set`'leri zamanı gelince gönderir.
- [ ] **Step 4:** Run `cd host && cargo test -p pico-rc-app && cargo clippy --all-targets -- -D warnings`. Expected: PASS.
- [ ] **Step 5:** Commit: `git commit -m "Uygulama: baglanti yoneticisi (ayar oturumu, seyreltme, profil uygulama, guncelleme)"`

---

### Task 8: Arayüz — kabuk, Durum ve Cihaz sayfaları

**Files:**
- Create:
  - `host/app/src/ui/mod.rs` (`App`), `host/app/src/ui/shell.rs`, `host/app/src/ui/theme.rs`
  - `host/app/src/ui/status_page.rs`, `host/app/src/ui/device_page.rs`, `host/app/src/ui/car_view.rs`
  - `host/app/resources/` (Türkçe metinler)
- Test: `host/app/tests/ui.rs` (`harness = false`, `main` içinde `set_ui_thread()` ve testler sırayla), `host/app/Cargo.toml`'da `[[test]] name = "ui" harness = false`

**Interfaces:**
- Consumes: `ManagerHandle`, `ConnState`, `Command`, `Page` (Task 7); `lights::corner_preview`, `link_text`, `catalog` (Task 5).
- Produces:
  - `#[kompozable] pub fn App()`: `Manager::start(RealSource)` → `AppContent(handle, AppConfig::default())`.
  - `pub struct AppConfig { pub profile_dir: PathBuf }`; `AppConfig::default()` profil klasörü olarak `ProfileStore::default_dir()` kullanır.
  - `#[kompozable] pub fn AppContent(handle: Arc<ManagerHandle>, config: AppConfig)`: testler sahte kaynak ve geçici profil klasörüyle bunu kurar.
  - **Kabuk:**
    - solda `NavigationRail` (Durum, Ayarlar, Profiller, Firmware, Cihaz), seçili sayfa `remember`;
    - sayfa değişince `Command::TelemetryFor(page)`;
    - Ayarlar'dan çıkış Task 9'daki soruya bağlanır;
    - üstte bağlantı şeridi (test etiketi `"baglanti-seridi"`). Metinler:
      - `NotFound` → "Kart bulunamadı",
      - `Connecting` → "Bağlanıyor…",
      - `Connected` → "Bağlı: fw {sürüm}",
      - `NoPermission` → "Seri porta izin yok" + ipucu,
      - `Incompatible` → "Kart bulundu ama konuşmuyor: {neden}". Bu durumda yalnız Firmware sayfası etkin.
    - Ayar modunda (`Status.config_mode()`) turuncu bant (etiket `"ayar-bandi"`): "Ayar modu: gaz kilitli".
  - **Tema:** koyu/açık, `remember_saveable` ile hatırlanır. Rozetlerde yüksek kontrast renkler.
  - **Durum sayfası:**
    - rozetler (etiketler `"rozet-link"`, `"rozet-armed"`, `"rozet-ayar"`, `"rozet-kaydedilmemis"`, `"rozet-varsayilan"`), metinleri `link_text` ve bayraklardan;
    - direksiyon ve gaz giriş çubukları (ham kanal ve µs);
    - çıkışlar (µs; gimbal kapalıysa "kapalı");
    - `CarView`: dört köşe, `corner_preview` renkleri, 100 ms'de bir yeniden çizim;
    - 16 kanal grafiği (`kompoz-vico`, `animationSpec` kapalı, son 10 sn, kanal aç/kapat);
    - alt satır `loop_max_us` ve `rx_crc_errors`.
  - **Cihaz sayfası:**
    - kart, firmware, protokol, parametre sayısı, açılış nedeni (0 normal, 1 watchdog), çerçeve hatası, döngü süresi;
    - "Yeniden başlat" ve "BOOTSEL'e al" düğmeleri (onay diyaloğu → `Command::Reboot`/`Bootsel`);
    - tema anahtarı.

- [ ] **Step 1: Failing tests** (`tests/ui.rs`; sahte `DeviceSource` + `FakeDevice`; `KompozTestRule::new(|| AppContent(handle))`):
  - `serit_kart_yokken`: kaynak hiçbir port bulmaz → `on_node_with_text("Kart bulunamadı").assert_exists()`.
  - `serit_bagliyken_surum`: sahte cihaz → "Bağlı: fw 0.2.1".
  - `rozet_armed_degisir`: armed bayraklı STATUS → `"rozet-armed"` metni "ARMED"; bayraksız → "Armed değil".
  - `ayar_bandi_config_bayraginda`: config_mode bayraklı STATUS → `"ayar-bandi"` var; bayraksız → yok.
  - `uyumsuz_kartta_yalniz_firmware`: `hello` ana sürümü 2 dönen sahte → şerit "Kart bulundu ama konuşmuyor", Ayarlar gezinme öğesi devre dışı.
- [ ] **Step 2:** Run `cd host && cargo test -p pico-rc-app --test ui`. Expected: FAIL.
- [ ] **Step 3:** Uygula.
- [ ] **Step 4:** Run `cd host && cargo test -p pico-rc-app && cargo clippy --all-targets -- -D warnings`. Then `cd host && KOMPOZ_HEADLESS=1 KOMPOZ_SCRIPT="wait 30; shot /tmp/claude-1000/s/367596757697/scratchpad/durum.png; quit" cargo run -p pico-rc-app`. Expected: testler PASS; PNG'de gezinme çubuğu, şerit ve "Kart bulunamadı" görünür (görsel olarak kontrol edilir).
- [ ] **Step 5:** Commit: `git commit -m "Uygulama: kabuk, durum ve cihaz sayfalari"`

---

### Task 9: Arayüz — Ayarlar sayfası

**Files:**
- Create: `host/app/src/ui/settings_page.rs`, `host/app/src/ui/widgets.rs`, `host/app/src/ui/led_editor.rs`
- Modify: `host/app/src/ui/shell.rs` (sayfadan çıkış sorusu)
- Test: `host/app/tests/ui.rs`

**Interfaces:**
- Consumes: `catalog::{entry, Group, Widget}`, `CardParams`, `format_value`, `Command::{Set, Save, Revert, Discard, ResetDefaults, LeaveSettings}`, `Event::{SetRejected, ConfigDenied, Saved, SaveFailed}`.
- Produces:
  - Gruplar `catalog` sırasıyla kart (Material `Card`) olarak dizilir. Tanınmayan parametreler "Diğer" kartında, karttan gelen tanımla otomatik bileşen alır (bool → `Switch`, rgb → renk, diğer → `Slider` + sayı kutusu).
  - **Bileşenler:**
    - `Slider` (min..max, tam sayı adım, birim etiketi);
    - `Switch`;
    - renk: `HsvColorPicker` açılır diyalogda + `#RRGGBB` kutusu;
    - `ChannelPicker` (açılır liste "Kanal 1..16");
    - her alanda "varsayılana dön" düğmesi ve varsayılandan farklıysa nokta işareti.
  - Her alanın test etiketi `"param-<ad>"`, hata metninin etiketi `"hata-<ad>"`.
  - **Köşe LED düzenleyicisi:** araba çizimi, köşe seçince o köşenin `led.count.*` kaydırıcısı ve LED başına rol seçici (Lamba/Sinyal/İkisi). Altta `led.role.<köşe>.<i>` parametrelerine yazar.
  - **Canlı değişiklik:**
    - değer değişince `Command::Set`;
    - `SetRejected` gelince alan `old`'a döner ve altında `reason` yazar (3 sn sonra silinmez, yeni geçerli değişiklikte silinir);
    - `ConfigDenied` → sayfanın üstünde uyarı bandı, alanlar salt okunur, "Tekrar dene" düğmesi.
  - **Üst çubuk:**
    - "Kaydet" (`Save`), "Geri al" (`Revert`);
    - `saved_known == false` ise onay metni "Kart yeniden başlatılacak, flash'taki ayarlar yüklenecek";
    - "Varsayılanlar" (onaylı, `ResetDefaults`);
    - kartta kaydedilmemiş değişiklik bayrağı açıksa "Kartta kaydedilmemiş değişiklik var" uyarısı.
    - `telemetry.rate_hz` alanının altında not: "Uygulama bağlıyken uygulama kendi hızını kullanır."
  - **Sayfadan çıkış:**
    - kaydedilmemiş değişiklik varsa diyalog: "Kaydet" / "Değişiklikleri at" / "Vazgeç" → `Save` sonra `LeaveSettings`, `Discard`, kal;
    - yoksa doğrudan `LeaveSettings`.
    - Pencere kapanırken de aynı soru (KompozR pencere kapatma isteği; yoksa `ManagerHandle` Drop'u `CONFIG_EXIT` gönderir ve soru atlanır — rapor edilir).

- [ ] **Step 1: Failing tests:**
  - `gruplar_ve_diger`: sahte tabloya `gps.rate` eklenir → "Diğer" kartı ve `"param-gps.rate"` var; `"param-steer.trim"` "Direksiyon" kartında.
  - `kaydirici_set_gonderir`: `"param-steer.trim"` alanına 20 yazılır → cihaz değeri 20.
  - `armed_iken_alan_eski_degerde`: `set_armed(true)` → alan 20'ye çekilir → alan eski değeri gösterir, "Araç hareket halinde: gazı ortala" metni görünür.
  - `cikista_kaydedilmemis_soru`: değişiklikten sonra Durum'a tıklanır → "Değişiklikleri at" düğmesi görünür; tıklanınca cihaz değeri eski değere döner ve cihazın `config_mode`'u false.
  - `kaydet_bayragi_temizler`: değişiklik + "Kaydet" → cihazın `unsaved`'ı false; "kaydedilmemiş" rozeti kalkar.
- [ ] **Step 2:** Run `cd host && cargo test -p pico-rc-app --test ui`. Expected: yeni testler FAIL.
- [ ] **Step 3:** Uygula.
- [ ] **Step 4:** Run `cd host && cargo test -p pico-rc-app && cargo clippy --all-targets -- -D warnings`. Expected: PASS.
- [ ] **Step 5:** Commit: `git commit -m "Uygulama: ayarlar sayfasi (gruplar, kose LED duzenleyicisi, canli degisiklik)"`

---

### Task 10: Arayüz — Profiller ve Firmware sayfaları

**Files:**
- Create: `host/app/src/ui/profiles_page.rs`, `host/app/src/ui/firmware_page.rs`
- Test: `host/app/tests/ui.rs`

**Interfaces:**
- Consumes:
  - `ProfileStore`, `Profile::from_card`, `diff`, `apply_order` (Task 6);
  - `Command::{ApplyProfile, Save, Flash}`, `Event::{ProfileResult, Flash, FlashDone}` (Task 7);
  - `kompoz-filekit` açma/kaydetme başlatıcıları;
  - `picolink::uf2_check`.
- Produces:
  - **Profiller:**
    - liste (ad, oluşturma, "karttakiyle aynı" / "N fark" etiketi);
    - "Karttan oluştur" (ad diyaloğu);
    - "Karta uygula" → fark diyaloğu (tablo: alan, karttaki, profildeki; ayrıca atlananlar listesi) → onay → `ApplyProfile(apply_order(..))` → `ProfileResult`'a göre bildirim (ret varsa "Kaydedilsin mi?" sorusu → `Save`);
    - "Düzenle" (profilin kendi tanımlarıyla, kartsız da: Task 9 bileşenleri profil değerleri üzerinde);
    - "Yeniden adlandır", "Sil" (onaylı), "Dışa aktar", "İçe aktar".
    - Test etiketleri `"profil-<ad>"`, `"fark-satiri-<ad>"`.
    - `ProfileStore` testte geçici klasörle verilir (`AppConfig.profile_dir`, Task 8).
  - **Firmware:**
    - karttaki sürüm, "UF2 seç", seçilen dosya için `uf2_check` sonucu;
    - "Güncelle" → onay diyaloğu "Kart yeniden başlayacak. Tekerlekler havada olsun." (armed ise ek satır "Araç armed!") → `Flash(path)`;
    - ilerleme listesi `FlashStep`'lerden Türkçe:
      - `EnteringBootselProtocol` → "BOOTSEL'e alınıyor",
      - `WaitingForButton` → "BOOTSEL'e basılı tutarak kartı tak (30 sn)",
      - `Copying` → "Kopyalanıyor",
      - `WaitingForBoard` → "Kart bekleniyor",
      - `Done` → "Güncellendi: fw X";
    - hata metni `error_text`.
    - Sayfa `Incompatible` durumda da çalışır.

- [ ] **Step 1: Failing tests:**
  - `karttan_profil_olustur`: "Karttan oluştur", ad "Saha" → geçici klasörde `Saha.json`, listede `"profil-Saha"`.
  - `profil_farki_gosterilir`: profilde `steer.trim = 30`, kartta 0 → "Karta uygula" → `"fark-satiri-steer.trim"` "0 → 30".
  - `profil_uygula_kaydeder`: onay → cihaz değeri 30, cihazın `unsaved`'ı false.
  - `gecersiz_uf2_reddedilir`: dosya diyaloğu (test `rule.host()` ile sahte) bozuk dosya verir → "Güncelle" devre dışı, hata metni görünür.
  - `guncelleme_ilerlemesi`: sahte `FlashEnv` adımları → listede "Kopyalanıyor" ve "Güncellendi: fw 0.2.1".
- [ ] **Step 2:** Run `cd host && cargo test -p pico-rc-app --test ui`. Expected: yeni testler FAIL.
- [ ] **Step 3:** Uygula.
- [ ] **Step 4:** Run `cd host && cargo test -p pico-rc-app && cargo clippy --all-targets -- -D warnings`. Expected: PASS.
- [ ] **Step 5:** Commit: `git commit -m "Uygulama: profiller ve firmware sayfalari"`

---

### Task 11: build.sh ve README'ler

**Files:**
- Modify: `build.sh`, `README.md`, `README.en.md`

**Interfaces:**
- Consumes: `pico-rc-app` crate'i.
- Produces:
  - `./build.sh app`: `cargo build --release -p pico-rc-app` ve ikilinin yolunu yazar.
  - `./build.sh test` Rust testlerine `pico-rc-app`'i de katar (zaten çalışma alanı genelinde ise değişmez).
  - `cargo` yoksa mevcut atlama kuralı geçerli.
  - Yardım metni güncellenir.
- READMEs (Türkçe ve İngilizce aynı içerik):
  - "Masaüstü uygulaması" bölümü: ne yapar (dört sayfa ve Cihaz), nasıl çalıştırılır (`./build.sh app`, `host/target/release/pico-rc`), Linux seri port izni (mevcut not), Windows'ta derleme (`cargo build --release -p pico-rc-app`, bu makinede denenmedi notu), profil klasörünün yeri, ayar modunun güvenlik davranışı.
  - Klasör düzeni tablosuna `host/app`.

- [ ] **Step 1:** `build.sh`'e `app` komutu eklenir.
- [ ] **Step 2:** Run `bash -n build.sh && ./build.sh app`. Expected: sözdizimi temiz, `==> Hazır: …/host/target/release/pico-rc`.
- [ ] **Step 3:** README'ler güncellenir.
- [ ] **Step 4:** Run `./build.sh all`. Expected: C 9/9, tüm Rust testleri PASS, firmware hazır.
- [ ] **Step 5:** Commit: `git commit -m "build.sh app komutu ve README'de masaustu uygulamasi"`

---

## Final checks (donanımda, kullanıcıyla)

Seri port izni gerekir (kullanıcı `uucp` grubunda; uygulama yeniden açılmış olmalı).

1. `./build.sh flash` → `picoctl info` → `Firmware: 0.2.1`. `picoctl reboot` beş kez → her seferinde kart `2e8a:0009` olarak döner.
2. `host/target/release/pico-rc` açılır → şerit "Bağlı: fw 0.2.1", Durum rozetleri; kumanda açıkken link OK ve kanal grafiği oynar.
3. Ayarlar → `steer.trim` kaydırılır → servo canlı kayar, turuncu bant görünür. "Değişiklikleri at" → servo eski yerine döner, bant kalkar.
4. Araç armed ve gaz verilmişken (tekerlekler havada) bir ayar değiştirilir → "Araç hareket halinde: gazı ortala", değer değişmez.
5. Profil: karttan oluştur → bir değeri değiştir → karta uygula → kart kapatılıp açılır → değer kalıcı.
6. Ayarlar sayfasındayken USB kablosu çekilir → uygulama "Kart bulunamadı"; araç çalışmaya devam eder. Kablo takılınca yeniden bağlanır.
7. Firmware sayfasından `build/rc_controller.uf2` → düğmesiz güncellenir, "Güncellendi: fw 0.2.1".
8. Önceki adımdan kalan donanım kontrolleri: kumandayla `link=OK`, armed iken ret, kablo çekme, gerçek güç kesme.
