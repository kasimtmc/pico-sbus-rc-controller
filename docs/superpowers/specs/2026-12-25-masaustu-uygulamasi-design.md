# Masaüstü Ayar ve Durum Uygulaması — Tasarım

Tarih: 2026-12-25
Durum: onay bekliyor
Önceki adım: [Ayarlar ve USB protokolü](2026-12-25-ayarlar-ve-usb-protokolu-design.md) (main'de, v0.2.0)

## Amaç ve neden

Kullanıcı, `picoctl`'ün terminalde yaptığını bir pencereden yapmak istiyor:

- arabanın ne yaptığını canlı görmek,
- ayarları parametre adı ezberlemeden değiştirmek,
- profil saklayıp karta göndermek,
- firmware'i güncellemek.

Uygulama hem masada (ayar yapma, güncelleme) hem sahada (koşu öncesi kontrol, küçük düzeltme) eşit ölçüde kullanılacak. Sahada araba çalışır durumdadır, ekrana bir bakışta bakılır ve güneş altında olunabilir. Bu yüzden önemli bilgiler bir bakışta okunmalı.

Bu adım, kararlaştırılan üç adımlık sıranın ilkidir:

1. **Bu adım:** masaüstü uygulaması (Linux ve Windows), yalnız USB.
2. Pico 2 W için kablosuz bağlantı (Bluetooth ya da Wi-Fi) ve uygulamanın Android sürümü.
3. (İsteğe bağlı) Kablosuz firmware güncellemesi (OTA).

Düz Pico 2'de bağlantı her zaman yalnız USB ile, yalnız bilgisayardan olur.

## Hedefler

1. Kablo takılınca kartı kendiliğinden bulup bağlanmak; kablo çekilince "bağlantı yok" durumuna dönmek. Bağlan düğmesi olmayacak.
2. **Durum sayfası** (açılış sayfası):
   - koşu öncesi özet rozetleri,
   - çubuklar ve çıkışlar,
   - dört köşe LED'iyle arabanın üstten görünüşü,
   - 16 kanalın canlı grafiği.
3. **Ayarlar sayfası**:
   - bilinen gruplar elle tasarlanmış ekranlarda,
   - tanınmayan parametreler otomatik "Diğer" bölümünde,
   - değişiklik karta anında gider; "Kaydet" flash'a yazar, "Geri al" kayıtlı değerlere döner.
4. **Profiller**:
   - uygulamada saklanan adlandırılmış ayar setleri,
   - karta gönderme, karttan profil oluşturma,
   - dosya olarak dışa ve içe aktarma.
5. **Firmware sayfası**: UF2 seçip düğmesiz güncelleme (`picoctl flash` akışı), onay adımı ve ilerleme göstergesiyle.
6. **Cihaz sayfası**: kart, firmware ve protokol sürümü, açılış nedeni, tanı sayaçları.
7. Koyu ve açık tema (yüksek kontrast, büyük rakamlar); seçim hatırlanır.
8. Pencere hiçbir zaman donmaz: tüm USB işleri arka planda.

## Hedef dışı

- Kablosuz bağlantı, Android, iOS, OTA (sonraki adımlar).
- Profillerin cihazlar arasında eşitlenmesi. Taşıma dosyayla yapılır.
- GPS haritası, karakutu görüntüleyici, RTH ayar ekranı (kendi adımlarında yeni sayfa olarak eklenecek).
- Firmware'de profil yuvaları. Kart her zaman tek ayar seti tutar.
- macOS ve web desteği. KompozR destekliyor ama bu adımda denenmeyecek ve paketlenmeyecek.

## Asla olmaması gerekenler

- Uygulama yüzünden araba beklenmedik şekilde hareket etmemeli. Ayar değiştirilirken kart ayar modundadır ve ESC nötrde tutulur.
- Kart ayar modunda unutulmamalı:
  - pencere kapanınca, kablo çekilince ya da kullanıcı Ayarlar sayfasından çıkınca uygulama `CONFIG_EXIT` gönderir;
  - uygulama çökerse kart 3 sn sessizlikten sonra moddan kendisi çıkar.
- Kullanıcının bir eylemi olmadan flash'a yazılmamalı. Yalnız "Kaydet" ve "Profili karta uygula" flash'a yazar.
- Kartın reddettiği bir değer ekranda kabul edilmiş gibi görünmemeli.

## Kısıtlar

- **Dil ve çatı:** Rust, KompozR (Rust söz dizimi, `#[kompozable]`), Material 3.
- **KompozR bağımlılığı:** git bağımlılığı, `https://github.com/kasimtmc/KompozR` etiketi `v0.4.0`. Yerel yol kullanılmaz, çünkü depo herkese açık.
- **Yer:** `host/app` (crate adı `pico-rc-app`, ikili adı `pico-rc`), `host/` Cargo çalışma alanının üyesi.
- **Protokol:** picolink'i doğrudan kullanır. Protokol ve firmware bu adımda değişmez; tek istisna aşağıdaki "Bilinen sorun" bölümünde.
- **Eşzamanlılık:** USB işleri KompozR'un `with_background` veya ayrı iş parçacığı + kanal köprüsü üzerinden yürür. UI iş parçacığı hiçbir zaman beklemez.
- **Arayüz dili:** Türkçe. Metinler tek bir yerde (KompozR resources) toplanır ki ileride İngilizce eklenebilsin.
- **Çizimler:** grafik `kompoz-vico`, renk seçici `kompoz-colorpicker`, dosya diyalogları `kompoz-filekit`. Bunlar ayrı crate olarak değil, `kompoz` crate'inin özellikleriyle (features) eklenir: `material3`, `vico`, `colorpicker`, `filekit`, `resources`; testlerde `test`.
- **Arka plan:** bağlantı yöneticisi kendi `std::thread`'inde çalışır ve UI durumunu Send+Sync durumlar ya da kanal üzerinden günceller. `with_background` havuzu (2–4 işçi) sonsuz döngüler için kullanılmaz.
- **Canlı grafik:** `kompoz-vico`'nun 500 ms'lik değişim animasyonu kapatılır.

## Yaklaşımlar (seçilen: C)

| Yaklaşım | Artı | Eksi |
|---|---|---|
| A. Tamamen otomatik (karttan gelen `PARAM_DESC` listesinden ekran) | Yeni parametreler uygulama değişmeden görünür | Kuru ekran; 32 `led.role` satırı, açıklamasız kanal numaraları |
| B. Tamamen elle tasarlanmış | En anlaşılır ekran | Her yeni firmware parametresi uygulama güncellemesi ister; eski uygulama yeniyi göstermez |
| **C. Karma** | Bilinen gruplar güzel, bilinmeyenler otomatik "Diğer"de | İki yol birlikte bakılır |

Kullanıcı C'yi seçti. Nedeni: sahada anlaşılır ekran gerekiyor, ama GPS, SD ve RTH yeni parametreler getirecek.

## Kullanıcının karar verdikleri

- Masada ve sahada eşit kullanım.
- Profiller ve ayarlar uygulamada durur; değişen ayar karta gönderilir.
- Ayar ekranları karma yaklaşımla kurulur (C).
- Sıra: önce bu masaüstü ve USB adımı.
- Rust söz dizimi (kullanıcı "kompozr ve rust ile" dedi).
- Kart esastır: uygulama bağlanınca karttaki ayarları gösterir, profil yalnız kullanıcı "Karta uygula" deyince gider. Bağlanınca kendiliğinden gönderme ve "etkin profil" kavramı yok; profil karttakinden farklıysa Profiller sayfası bunu gösterir.

## Tasarım

### Pencere ve gezinme

- Solda dar bir gezinme çubuğu: **Durum**, **Ayarlar**, **Profiller**, **Firmware**, **Cihaz**.
- Üstte her sayfada görünen bağlantı şeridi:
  - "Kart bulunamadı",
  - "Bağlanıyor…",
  - "Bağlı: fw 0.2.0",
  - "İzin yok" (Linux'ta seri port grubu ipucuyla),
  - "Kart bulundu ama konuşmuyor" (eski firmware, farklı protokol ana sürümü ya da HELLO zaman aşımı). Bu durumda yalnız Firmware sayfası kullanılabilir; güncelleme 1200 baud yoluyla yapılır (*benim kararım*).
- Ayar modu açıkken şeridin altında turuncu bir bant durur: "Ayar modu: gaz kilitli".

### Bağlantı yöneticisi

- Arka plan iş parçacığı her saniye `find_ports()` ile bakar.
- Kart bulunca sırayla:
  1. `Link::open`,
  2. `Link::hello` (protokol ana sürüm denetimi),
  3. tüm `PARAM_DESC` ve `PARAM_VALUE` okuma,
  4. STATUS aboneliği.
- Kablo çekilince ya da bağlantı ölünce durum "Kart bulunamadı"ya döner ve arama sürer.
- Uygulama tek kart varsayar. Birden çok kart takılıysa ilkini alır ve bunu şeritte söyler.
- Uygulama STATUS hızını her sayfada kendisi ister, çünkü ayar modu bandı, armed uyarısı ve kaydedilmemiş rozetleri her sayfada STATUS'a bakar (*benim kararım*):
  - Durum sayfası görünürken `TELEMETRY_RATE(20)`,
  - diğer sayfalarda `TELEMETRY_RATE(10)`.
  - `telemetry.rate_hz` 0 olsa bile uygulama böylece STATUS alır. Bu parametre uygulama bağlıyken değil, uygulama bağlı değilken geçerlidir; Ayarlar sayfasında bunu söyleyen bir not durur.
  - Firmware değişmez (oturum içi hız isteği zaten var, kablo çekilince sıfırlanıyor).

### Durum sayfası

- **Koşu öncesi özet** (büyük renkli rozetler, iki metreden okunur):
  - bağlantı: OK / failsafe / yok,
  - armed / değil,
  - ayar modu,
  - "kaydedilmemiş ayar var",
  - "varsayılanlarla çalışıyor".
- **Girişler:** direksiyon ve gaz çubuğu yatay çubuk olarak (ham kanal değeri ve µs).
- **Çıkışlar:** direksiyon, ESC, gimbal 1 ve 2 (µs); kapalı gimbal "kapalı" yazar.
- **Araba görünüşü:** üstten basit çizim. Dört köşede ışık durumu: far, fren, sinyal yönü.
  - Renkler kartın ayarlarından (`led.color.*`) ve STATUS bayraklarından hesaplanır.
  - Bu bir yaklaşıktır: gerçek piksel verisi protokolde yok. Sinyal yanıp sönmesi `led.blink_ms` ile taklit edilir.
- **Kanal grafiği:** 16 kanalın son 10 saniyesi, kanal açılıp kapatılabilir.
- **Alt satır:** döngü süresi (`loop_max_us`), USB hata sayacı.

### Ayarlar sayfası

- **Gruplar** (elle tasarlanmış kartlar):
  - Kanallar: "Direksiyon: Kanal 1" gibi, 1–16 gösterilir, 0–15 gönderilir.
  - Direksiyon, Gaz, Gimbal 1, Gimbal 2, Güvenlik, Anahtarlar, Fan, Telemetri.
  - Işıklar: parlaklık, yanıp sönme, dört renk.
  - Köşe LED düzenleyicisi: dört köşe, her köşede LED sayısı ve her LED'in rolü araba çizimi üzerinde seçilir.
- **"Diğer"**: uygulamanın tablosunda olmayan her parametre, karttan gelen ad, tip, aralık ve varsayılanla otomatik çizilir.
  - Kaydırıcı (sayılar), anahtar (bool), renk seçici (rgb).
- Her alanın yanında varsayılana dön düğmesi ve varsayılandan farklıysa küçük bir işaret.
- **Canlı değişiklik:**
  1. İlk değişiklikte uygulama ayar moduna girer.
  2. Kaydırıcılarda en fazla ~10 gönderim/sn olacak şekilde son değer gönderilir.
  3. Kart reddederse alan eski değerine döner ve altında nedeni yazar:
     - `ARMED` → "Araç hareket halinde: gazı ortala",
     - `INVALID_COMBO` → "Min, max'tan büyük olamaz" gibi,
     - `NOT_IN_CONFIG` → yeniden dener.
  4. Ayar moduna giriş `ARMED` ile reddedilirse sayfanın üstünde aynı uyarı çıkar, alanlar salt okunur kalır.
- **"Kaydedilmemiş" ne demek** (*benim kararım*): kartın STATUS'taki `unsaved_changes` bayrağı esas alınır. Uygulama açıldığında kartta zaten kaydedilmemiş değişiklik varsa (ör. `picoctl set` sonrası) sayfanın üstünde "Kartta kaydedilmemiş değişiklik var" uyarısı çıkar.
- **Kaydet** → `SAVE`. Başarıda "kaydedilmemiş" işareti kalkar; `FLASH_FAIL`'de hata gösterilir.
- **Geri al** → flash'taki değerlere dönmek demektir (*benim kararım*):
  - Uygulama, bağlandığında kartta kaydedilmemiş değişiklik yoksa okuduğu değerleri (ya da son başarılı kaydı) "kayıtlı değerler" olarak hatırlar ve farklı olanları geri gönderir.
  - Bağlandığında kart zaten kaydedilmemiş değişiklik taşıyorsa uygulama flash'taki değerleri bilemez (firmware'de "flash'tan oku" mesajı yok). Bu durumda Geri al, onaydan sonra kartı yeniden başlatır: kart açılışta flash'taki ayarları yükler.
- **Varsayılanlar** → onaydan sonra `RESET_DEFAULTS`, ardından değerler yeniden okunur.
- **Sayfadan çıkış:**
  - Ayarlar sayfasından ayrılınca ya da pencere kapanınca `CONFIG_EXIT` gönderilir.
  - Kaydedilmemiş değişiklik varsa önce sorulur: **Kaydet** / **Değişiklikleri at** / **Vazgeç**.
  - "Değişiklikleri at", yukarıdaki Geri al ile aynı işi yapar, sonra ayar modundan çıkar. Böylece araba, kullanıcının attığını sandığı değerlerle sürmez (*benim kararım*).

### Profiller sayfası

- **Profil**: adı ve parametre adı → değer eşlemesi olan bir dosya.
  - Kayıt yeri: kullanıcının yapılandırma klasörü, `pico-rc/profiller/<ad>.json` (Linux `~/.config/…`, Windows `%APPDATA%\…`).
  - Dosya alanları: `surum` (dosya biçimi, 1), `ad`, `olusturma` (tarih), `firmware` (oluşturulduğu sürüm), `parametreler`.
  - `parametreler` her parametre için ad, değer ve karttan gelen tanımı taşır: tip, min, max, varsayılan (*benim kararım*). Örnek: `"steer.trim": {"deger": 20, "tip": "i16", "min": -500, "max": 500, "varsayilan": 0}`. Renkler `"#RRGGBB"` metniyle yazılır.
  - Anahtarlar parametre adıdır (id değil), dosya okunaklı kalsın diye.
  - Böylece profil kartsız düzenlenirken aralıklar dosyanın kendisinden gelir.
- **Liste:** profiller, her biri için "karttakiyle aynı / N fark" etiketi.
- **Eylemler:**
  - **Karttan oluştur**: karttaki değerlerin tamamını yeni profile yazar.
  - **Karta uygula**:
    1. Farkları gösterir (alan, karttaki, profildeki) ve onay ister.
    2. Ayar modunda farklı olanları sırayla gönderir.
    3. `SAVE` ile kaydeder.
    4. Reddedilen olursa listeler ve kaydetmeden önce sorar.
  - **Yeniden adlandır**, **Sil** (onaylı), **Dışa aktar** / **İçe aktar** (dosya diyaloğu).
  - **Düzenle**: profil kartsız da açılabilir; aralıklar ve tipler profildeki tanımlardan gelir.
- **Uygulamanın kendi parametre tablosu** yalnız sunum bilgisi tutar: hangi grupta, Türkçe etiket, birim, hangi bileşen (*benim kararım*). Tip ve aralık her zaman karttan ya da profilden gelir; firmware'deki aralıklar uygulamada tekrar yazılmaz.
- **Uyumsuzluk:**
  - Profilde kartta olmayan bir ad → atlanır, uyarılır.
  - Kartta olup profilde olmayan → karttaki değer kalır.
  - Aralık dışı değer → gönderilmez, listelenir.

### Firmware sayfası

- Karttaki sürüm, "UF2 seç" (dosya diyaloğu), dosya denetimi (`uf2_check`).
- **Onay penceresi:** "Kart yeniden başlayacak. Tekerlekler havada olsun." Kart armed ise ayrıca "araç armed" uyarısı.
- **İlerleme adımları:**
  1. BOOTSEL'e alınıyor,
  2. sürücü bekleniyor,
  3. kopyalanıyor,
  4. kart bekleniyor,
  5. "Güncellendi: fw X".
- **Düğmeli yol:** protokol ve 1200 baud başarısızsa "BOOTSEL'e basılı tutarak tak" yönergesi çıkar (30 sn).
- **Paylaşılan akış:** bu akış şu an `picoctl`'ün içinde. Uygulama da kullanacağı için picolink'e taşınır: `flash_firmware(uf2, ilerleme_geri_çağrısı)`. `picoctl` de onu kullanır.

### Cihaz sayfası

- Kart, firmware, protokol, parametre sayısı, açılış nedeni (normal / watchdog), USB çerçeve hatası, döngü süresi.
- Kart yeniden başlat ve BOOTSEL'e al düğmeleri (onaylı).
- Tema seçimi.

### picolink'e eklenecekler

- **`ConfigSession`**: uzun ömürlü ayar modu oturumu.
  - Açılırken `CONFIG_ENTER` gönderir, arka planda saniyede bir `PING` atar, `Drop` olunca `CONFIG_EXIT` gönderir.
  - Mevcut `with_config` closure'a bağlı ve uygulama için kısa kalıyor.
- **`flash_firmware`** ve ilerleme olayları (yukarıda).
- **Bağlantı katmanı soyutlaması**: `Link` ham baytları bir `Transport` özelliği (trait) üzerinden okuyup yazar.
  - Bu adımda tek gerçekleme seri porttur.
  - Testler için bellek içi sahte bir taşıyıcı eklenir.
  - 2. adımdaki kablosuz bağlantı buraya takılır.

## Bilinen sorun (bu adımdan önce ya da içinde)

- Donanım testinde bir kez `picoctl reboot` kartı normal açmak yerine BOOTSEL'de bıraktı. 4 denemede tekrarlanmadı.
- Firmware `watchdog_reboot(0,0,0)` kullanıyor. RP2350'de ROM'un `rom_reboot(REBOOT2_FLAG_REBOOT_TYPE_NORMAL, …)` çağrısı normal açılışı açıkça ister.
- Uygulamada da "yeniden başlat" düğmesi olacağı için bu değişiklik bu adımın ilk işi olarak yapılır ve donanım testinde doğrulanır.

## Kurucuya bırakılanlar

- KompozR içinde sayfa yapısı (navigation veya basit durum değişkeni), ViewModel düzeni, bileşen ayrıntıları, ikon seçimi.
- Kanal grafiğinin örnek tamponu ve çizim hızı.
- Profil JSON'unun okunması için crate seçimi (`serde_json` uygun).
- Yapılandırma klasörünü bulma (`dirs` gibi).
- Paketleme: Linux için tek ikili, Windows için `.exe`. `kompoz package` kullanılabilir. Windows yapısı bu makinede denenemez; kurulum belgesi ve derleme komutu README'ye yazılır.

## Test

- **picolink:** `ConfigSession` (giriş, ping, Drop'ta çıkış), sahte taşıyıcıyla istek ve yanıt eşleşmesi, `flash_firmware`'in saf adımları.
- **Uygulama mantığı:** profil farkı, profil okuma ve yazma, uyumsuz profil, NACK nedenlerinin metne dönüşmesi, değer biçimlendirme.
  - Bunlar UI'dan ayrı, saf fonksiyonlar olarak yazılır ve birim testlerle sınanır.
- **Arayüz:** KompozR'un UI test API'siyle (başsız) en az şunlar:
  - bağlantı yokken şerit,
  - durum rozetlerinin STATUS bayraklarına göre değişmesi,
  - reddedilen ayarın eski değerine dönmesi,
  - kaydedilmemiş değişiklikle sayfadan çıkışta soru.
- **Donanım:** kullanıcıyla. Canlı ayar, kaydet / geri al, profil uygulama, firmware güncelleme, kablo çekme.
- `./build.sh all` uygulamayı da derler ve testlerini çalıştırır. KompozR'un derleme için Linux'ta sistem kütüphanesi gereksinimi yok; cargo yoksa Rust tarafı mevcut kuralla atlanır.
