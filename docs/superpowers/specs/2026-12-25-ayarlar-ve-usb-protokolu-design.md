# Altyapı: Çalışma Anı Ayarları ve USB Protokolü — Tasarım

Tarih: 2026-12-25 · Proje: pico-sbus-rc-controller · Hedef sürüm: v0.2.0

## Bağlam ve amaç

Bu belge, beş adımlık genişleme planının ilk adımını kapsıyor. Adımlar şunlar:

1. **Altyapı** (bu belge)
2. GPS (NMEA + u-blox UBX)
3. SD kart ve kara kutu
4. Masaüstü uygulaması (KompozR ile, saf Rust, Linux/Windows)
5. RTH (kumandadaki anahtarla başlar)

Şu an bütün ayarlar `config.h` içinde, yani derleme zamanında sabit. USB'den sadece metin
debug satırı çıkıyor. Sonraki adımların hepsi aynı temele dayanıyor: bir bilgisayardan
ayarları okuyup değiştirebilmek, kalıcı olarak kaydedebilmek, canlı durumu izleyebilmek
ve firmware'i BOOTSEL düğmesine basmadan güncelleyebilmek. Bu adım o temeli kuruyor.

## Hedefler / Hedef dışı / Başarısızlık sayılacaklar

**Hedefler:**
- Kullanıcıya açık ayarlar çalışma anında RAM'de tutulur, flash'a kaydedilir ve açılışta
  oradan yüklenir.
- USB CDC üzerinden kendi ikili protokolümüz çalışır. Protokolün sağladıkları:
  - cihaz bilgisi
  - canlı durum
  - parametre listeleme, okuma ve yazma
  - kaydetme, varsayılana dönme
  - yeniden başlatma ve BOOTSEL'e geçme
- `host/` altında bir Rust çekirdeği (crate) ve küçük bir komut satırı aracı (`picoctl`).
  Protokolü uçtan uca test etmeye yarar, metin debug'ın yerini alır, 4. adımda uygulamanın
  çekirdeği olur.
- Firmware güncelleme komut satırından tek komutla yapılır: `picoctl flash dosya.uf2`.

**Hedef dışı:**
- GPS, SD, RTH ve grafik arayüz (sonraki adımlar).
- Pinlerin çalışma anında değiştirilmesi.
- Kablosuz bağlantı.
- MAVLink veya başka bir yer istasyonu uyumluluğu.

**Başarısızlık sayılacaklar (çalışsa bile):**
- Araç sürülürken bir ayar değişikliğinin ya da flash yazmasının çıkışları etkilemesi.
  Ayar değişikliği sadece ayar modunda yapılır; ayar modunda araç arm olamaz.
- Bozuk ya da yarım bir flash kaydının aracı tanımsız ayarlarla çalıştırması.
- USB tarafındaki bir sorunun ana döngüyü bekletmesi. Kablo takılıp çıkarılsa, uygulama
  donsa ya da çöp veri gelse bile kontrol döngüsü aksamamalı.
- Geçersiz bir ayarın (ör. MIN ≥ MAX) kabul edilmesi.

## Yaklaşımlar

**USB protokolü:**
1. **Kendi ikili protokolümüz — SEÇİLEN (kullanıcı seçti).** COBS ile çerçeveleme, CRC
   ile koruma, mesaj kimlikleri ve protokol sürümü. Firmware'de küçük, Rust'ta yazması
   kolay; dosya indirme ve güncelleme için de uygun.
2. **MAVLink.** Hazır yer istasyonlarıyla konuşur, ama araba için ağır. Ayar ve dosya
   mesajları bu projeye uymuyor.
3. **Metin komut satırı (Betaflight CLI gibi).** Elle kullanılabilir, ama uygulama
   tarafında ayrıştırması kırılgan ve kara kutu indirmek için yavaş.

**Ayar aktarımı (tasarımcının kararı):**
1. **Parametre tablosu — SEÇİLEN.** Firmware her parametreyi kimliği, adı, tipi, sınırları
   ve varsayılanıyla kendisi tanıtır. Uygulama arayüzü bu tablodan kurar. Firmware'e yeni
   bir ayar eklendiğinde uygulamayı güncellemek gerekmez.
2. **Tüm ayarları tek blok olarak aktarma.** Daha az kod gerektirir, ama uygulamanın her
   firmware sürümündeki C yapısının bayt düzenini birebir bilmesi gerekir; sürümler
   arasında kırılır.

## Ayarlar

### Çalışma anına taşınanlar

`config.h`'deki varsayılanlar korunur. Bunlar flash'ta kayıt yoksa ya da "varsayılana dön"
komutu gelirse kullanılır.

| Grup | Parametreler |
|---|---|
| Kanal eşleme | `ch.steer`, `ch.throttle`, `ch.lights`, `ch.turn`, `ch.gimbal1`, `ch.gimbal2` (0–15) |
| Direksiyon | `steer.trim`, `steer.min`, `steer.max`, `steer.reverse` |
| Gaz | `thr.trim`, `thr.min`, `thr.max`, `thr.reverse`, `thr.fwd_pct`, `thr.rev_pct` |
| Gimbal 1/2 | `gimbalN.enabled`, `gimbalN.trim`, `gimbalN.min`, `gimbalN.max`, `gimbalN.reverse` |
| Güvenlik | `safety.arm_deadband`, `safety.failsafe_ms`, `safety.link_frames` |
| Anahtarlar | `switch.low`, `switch.high` |
| Farlar | `led.brightness`, `led.blink_ms`, `led.color.{white,park,brake,amber}` (RGB), `led.count[4]`, `led.role[4][8]` |
| Fan | `fan.duty` |
| Durum yayını | `telemetry.rate_hz` (0 = kapalı) |

### Derleme zamanında kalanlar

Pinler, SBUS sabitleri, `WATCHDOG_MS`, PWM frekansları, `CORNER_MAX_LEDS` (8) ve
`LIGHTS_UPDATE_MS`. Bunlar donanıma bağlı. Yanlış değer kartı kullanılamaz hale
getirebilir, o yüzden çalışma anında değiştirilmeleri istenmiyor.

### Doğrulama

`settings_validate()` şu anki `_Static_assert` kurallarının çalışma anı karşılığıdır.
Kontrol ettikleri:
- MIN < MAX, ikisi de 1000–2000 µs aralığında
- trim ±500 µs içinde
- yüzdeler en fazla 100
- `switch.low` < `switch.high`
- kanal numaraları 0–15
- `led.count` en fazla 8
- `failsafe_ms` 20–1000 arasında
- `link_frames` 1–10 arasında

Kurallar:
- Her parametrenin kendi min/max'ı tabloda bulunur.
- Parametreler arası kurallar (MIN < MAX gibi) yazma sırasında kontrol edilir. Kuralı
  bozan yazma reddedilir; uygulama MIN ve MAX'ı uygun sırayla yazmalı.
- `config.h` varsayılanları `_Static_assert` ile derleme zamanında da kontrol edilmeye
  devam eder.

### Parametre kimlikleri

Her parametrenin `uint16` bir kimliği vardır. Kimlikler bir kez verildikten sonra hiç
değişmez ve yeniden kullanılmaz; yeni parametre yeni kimlik alır. Tiplerin hepsi tamsayıdır:
- `bool`
- `u8`
- `i16`
- `u16`
- `rgb` (u32 içinde 0xRRGGBB)

Tamsayı tipleri tek bir `i32` değer alanında taşınır.

## Flash'ta saklama

Ayrıntılar:
- **Yer:** Flash'ın son iki 4 KB sektörü. Dönüşümlü kullanılır: her kayıt, eskisi
  olmayan sektöre yazılır. Firmware imajı bu bölgeye taşarsa derleme hata vermeli
  (linker sembolü ile kontrol).
- **Kayıt biçimi:**
  - Başlık: `magic` (u32), `format_version` (u16), `length` (u16), `sequence` (u32)
  - `format_version` sadece kaydın kendi biçimini (başlık, çift yapısı) gösterir. Bilinmeyen
    bir `format_version` görülürse kayıt reddedilir ve varsayılanlar kullanılır
    (tasarımcının kararı).
  - Bir parametrenin anlamı ya da birimi asla aynı kimlikle değiştirilmez; değişirse yeni
    kimlik alır, eskisi kullanımdan kalkar. Bu yüzden sürümler arası dönüştürme
    (migration) gerekmez (tasarımcının kararı).
  - Ardından (kimlik, değer) çiftleri
  - En sonda CRC32
- **Yükleme:**
  - İki sektörden CRC'si geçerli ve `sequence`'ı büyük olan seçilir.
  - Hiçbiri geçerli değilse `config.h` varsayılanları kullanılır.
  - Bilinmeyen kimlikler atlanır. Kayıtta olmayan parametreler varsayılanını alır. Böylece
    yeni firmware eski kaydı, eski firmware yeni kaydı sorunsuz okur.
  - Yüklenen ayarlar `settings_validate()`'ten geçmezse varsayılanlar kullanılır ve durum
    mesajında bayrak kalkar.
- **Yazma:**
  - Sadece ayar modunda yapılır, aksi halde `NOT_IN_CONFIG` döner. Ayar modunda ESC
    zaten nötrde ve araç arm olamaz.
  - Sektör silme 400 ms'ye kadar sürebilir; bu süre boyunca programın kendisi flash'tan
    çalışamaz. Bu yüzden yazmadan önce çıkışlar nötre/güvenli konuma alınır ve watchdog
    durdurulur. Yazma bitince watchdog yeniden başlatılır.
  - SDK'nın `flash_safe_execute` fonksiyonu kullanılır. Bu, ileride ikinci çekirdek
    devreye girdiğinde (kara kutu) o çekirdeği de güvenle durdurur.
  - Yazma sırasında gelen SBUS paketleri kaybolur; ayrıştırıcı sonradan yeniden senkron
    olur. Araç ayar modunda olduğu için bunun etkisi yok. Yazmadan sonra bağlantı yeniden
    doğrulanır (art arda 3 geçerli paket), araç ayar modunda kaldığı için yine arm olmaz.
  - Yazma sırasında elektrik kesilirse diğer sektördeki eski kayıt sağlam kalır.

## USB protokolü

### Taşıma ve çerçeve

- **Taşıma:** USB CDC (sanal seri port). Mevcut `pico_stdio_usb` korunur, çünkü SDK'nın
  reset arayüzünü ve 1200 baud ile BOOTSEL'e geçişi de sağlıyor; protokol bozulsa bile
  `picotool reboot -u` ve 1200 baud yolu çalışmaya devam eder. VID/PID değişmez
  (0x2E8A:0x0009). CRLF çevirisi kapatılır (`PICO_STDIO_ENABLE_CRLF_SUPPORT=0`), baytlar
  ham okunup yazılır. Firmware'de başka hiçbir yer `printf` kullanmaz (tasarımcının
  kararı).
- **Çerçeve:** `COBS( type:u8 | seq:u8 | payload | crc16:u16le ) 0x00`
  - CRC16-CCITT-FALSE, `type`'tan payload sonuna kadar hesaplanır.
  - Payload en fazla 512 bayt.
  - CRC'si tutmayan ya da çok uzun çerçeve sessizce atılır, sayacı artırılır.
- **İstek/yanıt:** Bilgisayar her isteğe bir `seq` koyar. Cihaz yanıtı aynı `seq` ile
  döner. Her komut ya kendi yanıtını ya da `ACK`/`NACK(hata kodu)` döndürür.
- **Yayın:** Cihazın kendiliğinden gönderdiği mesajlar (`STATUS`) `seq = 0` taşır.
- **Bayt sırası:** Tüm çok baytlı alanlar little-endian.

### Ayar modu (kullanıcının kararı)

Şu anki kodda araç, kumanda açıkken ve gaz nötrdeyken kendiliğinden arm oluyor. Ayarların
kumandayı kapatmadan yapılabilmesi için ayrı bir **ayar modu** var:

- **Giriş:** Bilgisayar `CONFIG_ENTER` gönderir.
  - Araç arm değilse ya da gaz çıkışı nötr bandı içindeyse (`safety.arm_deadband`)
    kabul edilir.
  - Araç arm iken gaz bandın dışındaysa, yani araç gidiyorsa, `NACK(ARMED)` döner.
- **Mod boyunca:**
  - ESC nötrde (1500 µs) tutulur ve `armed` false kalır.
  - Arm koşulu sağlansa bile araç arm olmaz.
  - Direksiyon, gimbal ve farlar kumandayı izlemeye devam eder. RAM'deki güncel ayarlar
    kullanılır, böylece trim, uç nokta ve ters çevirme değişiklikleri canlı görülür.
  - Failsafe mantığı aynen çalışır.
- **Çıkış:** Şunlardan biri gerçekleşince mod biter:
  - bilgisayar `CONFIG_EXIT` gönderir;
  - USB bağlantısı kesilir;
  - bilgisayardan 3 sn boyunca hiç geçerli çerçeve gelmez. Bilgisayar, ayar modundayken
    en az saniyede bir `PING` gönderir.

  Çıkışta `armed` false kalır ve normal kural geçerli olur: araç ancak gaz nötr bandına
  geldiğinde yeniden arm olur. Nötr bandı, ESC'ye gidecek hesaplanmış gaz çıkışına
  (trim, min/max, ters çevirme ve limitler uygulandıktan sonra) bakılarak denetlenir; bu
  yüzden `thr.min < 1500 < thr.max` kuralı da `INVALID_COMBO` ile korunur.
- **Ayar modu gerektiren komutlar:** `PARAM_SET`, `SAVE`, `RESET_DEFAULTS`, `REBOOT`,
  `REBOOT_BOOTSEL`. Mod dışında `NACK(NOT_IN_CONFIG)` döner. Okuma komutları
  (`HELLO`, `PARAM_DESC_GET`, `PARAM_GET`, `TELEMETRY_RATE`, `PING`) her zaman çalışır.
- **Saf mantıkta:** `control_update` bir `config_mode` girdisi alır ve yukarıdaki
  davranışı orada uygular; host testleriyle doğrulanır.

### Mesajlar

| Kimlik | Yön | Mesaj | İçerik |
|---|---|---|---|
| 0x01 | B→C | `HELLO` | — |
| 0x81 | C→B | `DEVICE_INFO` | protokol sürümü (u16), firmware sürümü (metin), kart adı, parametre sayısı, özellik bayrakları (gps/sd: şimdilik 0), son yeniden başlama nedeni (normal/watchdog) |
| 0x82 | C→B | `STATUS` | çalışma süresi (ms), bağlantı (OK/FAILSAFE/NONE), armed, 16 kanal ham değeri, çıkışlar (direksiyon, gaz, gimbal1/2 µs), farlar, sinyal, fren, döngü süresinin en büyük değeri (µs), CRC hata sayacı, ayar modu, ayar durumu bayrakları (varsayılanlar/kaydedilmemiş değişiklik var) |
| 0x10 | B→C | `PARAM_DESC_GET(index)` | — |
| 0x90 | C→B | `PARAM_DESC` | kimlik, tip, min, max, varsayılan, ad (metin) |
| 0x11 | B→C | `PARAM_GET(id)` | — |
| 0x91 | C→B | `PARAM_VALUE` | kimlik, değer |
| 0x12 | B→C | `PARAM_SET(id, değer)` | yanıt: `PARAM_VALUE` (uygulanan değer) ya da `NACK` |
| 0x13 | B→C | `SAVE` | yanıt: `ACK` / `NACK` |
| 0x14 | B→C | `RESET_DEFAULTS` | RAM'deki ayarları varsayılana döndürür, kaydetmez |
| 0x15 | B→C | `TELEMETRY_RATE(hz)` | bu oturum için `STATUS` hızı; kaydedilmez |
| 0x16 | B→C | `CONFIG_ENTER` | yanıt: `ACK` / `NACK(ARMED)` |
| 0x17 | B→C | `CONFIG_EXIT` | yanıt: `ACK` |
| 0x18 | B→C | `PING` | yanıt: `ACK`; ayar modunun zaman aşımını sıfırlar |
| 0x20 | B→C | `REBOOT` | `ACK` sonrası yeniden başlar |
| 0x21 | B→C | `REBOOT_BOOTSEL` | `ACK` sonrası USB önyükleyiciye geçer |
| 0xF0 | C→B | `ACK` | — |
| 0xF1 | C→B | `NACK` | hata kodu: `UNKNOWN_MSG`, `BAD_LEN`, `BAD_ID`, `OUT_OF_RANGE`, `INVALID_COMBO`, `ARMED`, `NOT_IN_CONFIG`, `FLASH_FAIL` |

### Kurallar

- `PARAM_SET` kabul edilen değeri RAM'de hemen uygular; kalıcı olması için `SAVE`
  gerekir. Kaydedilmeden ayar modundan çıkılırsa değişiklikler RAM'de kalır, `STATUS`'ta
  "kaydedilmemiş değişiklik" bayrağı kalkar, yeniden başlatınca kaybolur.
- **Ana döngü hiç beklemez:**
  - Gelen baytlar her döngü turunda sınırlı bir bütçeyle (ör. en fazla 256 bayt) işlenir.
  - Çıkan mesajlar bir halka tampona yazılır, USB hazır oldukça gönderilir.
  - Tampon doluysa `STATUS` mesajı atlanır. Yanıtlar için yer ayrılır.
- **Protokol sürümü:** Bilgisayar `DEVICE_INFO`'daki protokol sürümünü kontrol eder. Ana
  sürüm farklıysa bağlanmayı reddeder.
- **İleriye uyumluluk:** Aynı ana sürüm içinde mesajlar sadece sona alan eklenerek büyür.
  Bilgisayar, cihazdan gelen mesajlarda bilinen uzunluktan uzun yükü kabul eder ve fazlasını
  yok sayar (kısa yük reddedilir); cihaz, bilgisayardan gelen mesajlarda tam uzunluk ister.

## Firmware güncelleme

1. `picoctl flash dosya.uf2` önce `.uf2` dosyasının RP2350 için olduğunu kontrol eder
   (aile kimliği).
2. Kartı BOOTSEL'e geçirir. Sırasıyla dener:
   - kart zaten BOOTSEL'deyse (sürücü görünüyorsa) doğrudan 3. adıma geçer;
   - protokol yanıt veriyorsa `REBOOT_BOOTSEL` gönderir;
   - yanıt yoksa (ör. v0.1 firmware) portu 1200 baud ile açıp kapatır;
   - hiçbiri işe yaramazsa kullanıcıdan BOOTSEL düğmesine basmasını ister.
3. `RP2350` etiketli sürücünün belirmesini bekler (en fazla 10 sn). Linux'ta sürücü
   gerekirse `udisksctl` ile bağlanır; Windows'ta sürücü harfi bulunur.
4. Dosyayı sürücüye kopyalar.
5. Kartın normal modda geri gelmesini bekler ve `DEVICE_INFO`'daki sürümü yazdırır.

PICOBOOT (libusb ile doğrudan USB) bu adımda kullanılmıyor; Windows'ta sürücü kurulumu
gerektirebilir. Uygulama adımında yeniden değerlendirilebilir.

## Bilgisayar tarafı: `host/`

- `host/picolink/`: Rust kütüphanesi. İçerdikleri:
  - COBS ve CRC16
  - çerçeve kodlama/çözme
  - mesaj tipleri
  - seri port bağlantısı (`serialport` crate'i)
  - cihaz bulma (USB VID/PID: Raspberry Pi 0x2E8A ile)
  - `.uf2` yükleme
- `host/picoctl/`: komut satırı aracı. Komutlar:
  - `info`
  - `status` (canlı, satır satır)
  - `params`
  - `get <ad>`, `set <ad> <değer>`
  - `save`, `defaults`
  - `set`/`save`/`defaults`/`reboot`/`bootsel` kendiliğinden ayar moduna girer, işi bitince
    çıkar
  - `reboot`, `bootsel`
  - `flash <uf2>`
- Uygulama adımında KompozR (`/mnt/Data/Projects/KompozR`) ile yazılacak arayüz
  `picolink`'i doğrudan bir Rust bağımlılığı olarak kullanacak; dil köprüsü gerekmiyor.
  Kütüphanenin API'si buna uygun tasarlanır: senkron, `Result` döner, `Send` tipler, okuma
  işini arka plandaki bir iş parçacığında yapıp gelen mesajları bir kanaldan (`mpsc`)
  verebilir, böylece arayüz iş parçacığı hiç bloklanmaz.
- `build.sh`:
  - `monitor` komutu `picoctl status` ile değiştirilir.
  - `host` komutu eklenir (`cargo build --release`).
  - `test` komutu Rust testlerini de çalıştırır.

## Testler

**Firmware host testleri (gcc + ctest, mevcut düzen):**
- COBS kodlama/çözme
- CRC16 ve CRC32
- çerçeve ayrıştırıcı: bölünmüş baytlar, bozuk CRC, aşırı uzun çerçeve, arka arkaya
  çerçeveler
- parametre tablosu: get/set, sınır dışı değer, kural ihlali, ayar modu dışında red
- ayar modu: giriş kuralı (gidiyorken red), modda ESC nötr ve arm yok, direksiyon canlı,
  çıkışta yeniden arm için gaz nötr şartı, 3 sn zaman aşımı
- `settings_validate`
- flash kayıt biçimi: RAM'de taklit edilen iki sektörle
  - sıra seçimi
  - bozuk CRC
  - yarım kayıt
  - bilinmeyen kimlik
  - eksik parametre
  - bilinmeyen `format_version` (reddedilir, varsayılanlar)
- mesaj işleyici: her mesaj için doğru yanıt ya da `NACK`

**Rust testleri:**
- COBS, CRC ve çerçeve için aynı test vektörleri. Vektörler bir dosyada ortak tutulur;
  C ve Rust ikisi de aynı dosyadan test edilir, böylece iki taraf arasında uyumsuzluk
  çıkamaz.
- mesaj kodlama/çözme

**Donanımda:**
- `picoctl info`, `status`, `set` + `save` + yeniden başlatma sonrası değerin korunması
- `flash` ile güncelleme
- ayar modunda direksiyon trim'inin canlı değişmesi, araç gidiyorken `CONFIG_ENTER`
  reddi, mod dışında `set`/`save` reddi

## Riskler ve notlar

- **Linux'ta seri port izni.** Kullanıcının `uucp` (Arch) ya da `dialout` (Debian/Ubuntu)
  grubunda olması gerekiyor. README'ye eklenir. Alternatif olarak bir udev kuralı örneği
  verilir.
- **`printf` artık kullanılmıyor.** USB portu protokole ayrıldı, metin debug kaldırılıyor.
  `debug.c` kaldırılır; gerekirse ileride protokolde ayrı bir `LOG` mesajı eklenir.
- **Kod boyutu.** TinyUSB CDC zaten stdio_usb ile birlikte geliyordu, fark küçük olmalı.
  Flash'ın son 8 KB'ı ayarlara ayrılıyor; 4 MB'lık Pico 2'de sorun değil.
- **Watchdog yeniden başlatma nedeni** `DEVICE_INFO`'da raporlanır. Sahada beklenmedik
  bir sıfırlama olursa görünür olur.

## Uygulayıcıya bırakılanlar

- Modül ve dosya bölünmesi; projenin mevcut düzenine uyulmalı (saf mantık ayrı dosyalarda
  ve test edilir, donanım `hw_*` dosyalarında).
- Parametre kimliklerinin sayısal ataması ve adların tam yazımı. Bunlar bir kez verildikten
  sonra değişmez.
- Halka tampon boyutları ve döngü başına bayt bütçesi.
- `picoctl` çıktı biçimi.
