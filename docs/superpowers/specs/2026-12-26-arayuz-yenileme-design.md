# pico-rc arayüz yenileme — tasarım

## Amaç ve neden

`pico-rc` masaüstü uygulaması işini yapıyor ama görünüşü düz. Kullanıcının itirazı dört madde:

- ekran düzeni yok,
- renk paleti yok,
- KompozR'ın duvar kağıdı rengi kullanılmıyor,
- grafik yok.

Bugünkü durum:

- **Renkler:** `ui/theme.rs` elle seçilmiş iki mavi ton veriyor. Duvar kağıdı ve sistem vurgu rengi okunmuyor.
- **Sayfa düzeni:** sayfalar gezinme çubuğunun (`NavigationRail`) yanında düz `Column` satırları. Kart, panel ve başlık
  yok. Yalnız Ayarlar'daki gruplar (`GroupCard`) kart biçiminde.
- **Durum sayfası:** 16 kanallı canlı çizgi grafiği (`ChannelChart`, vico) ve araç çizimi (`CarView`) var, ama
  yalnız kart bağlıyken görünüyor. Kart yokken sayfada tek satır var: "veri bekleniyor". Kullanıcı
  uygulamayı ilk açtığında bunu gördü.

Hedef: uygulama açıldığı andan itibaren dolu, düzenli ve masaüstünün renklerine uyan bir pano gibi görünsün.
Bütün sayfalar aynı görsel dili konuşsun.

## Hedefler

1. **Renk kaynağı.**
   - Tema renkleri varsayılan olarak duvar kağıdından gelir (KompozR: `wallpaper_light_color_scheme`,
     `wallpaper_dark_color_scheme`).
   - Cihaz sayfasında üç seçenek olur: **Duvar kağıdı**, **Sistem vurgusu** (`dynamic_*_color_scheme`) ve
     **Uygulama** (bugünkü mavi).
   - Seçim `ayarlar.json`'a yazılır, koyu/açık seçiminin yanına.
   - Masaüstü palet vermiyorsa (`is_wallpaper_color_available` ya da `is_dynamic_color_available` false), tema
     uygulamanın kendi rengine düşer ve seçeneğin yanında "bu masaüstünde yok" yazar.
   - (Yapımcının kararı) Kayıtlı seçim değişmez, yalnız çizim geri düşer. Palet veren bir masaüstüne
     geçilince seçim kendiliğinden çalışır.
2. **Ortak parçalar** (`ui/widgets.rs` ya da yeni `ui/parts.rs`); her sayfa bunlarla dizilir:
   - `SectionCard`: başlık, simge, isteğe bağlı sağ üst eylem ve içerik.
   - `StatTile`: büyük durum kartı. Simge, başlık, değer ve tona göre (iyi / uyarı / alarm / nötr / boş) renkli zemin.
   - `ArcGauge`: yay biçimli gösterge. 1000–2000 µs aralığı, orta nokta işaretli; altında sayısal değer.
   - İskelet görünümü: bir parçayı soluk ve içi boş çizen bayrak. Kart yokken kullanılır.
3. **Durum sayfası pano olur.**
   - Üst sıra: dört `StatTile` (Bağlantı, Arm, Failsafe, Ayar modu). Bugünkü rozetlerin yerini alır.
   - Orta sıra, iki sütun:
     - Sol: "Girişler" kartı. Direksiyon ve gaz için `ArcGauge`; diğer kanallar ince çubuk olarak kalır.
     - Altında "Çıkışlar" kartı (servo, ESC, gimbal, fan µs).
     - Sağ: "Araç" kartı (`CarView`).
   - Alt: tam genişlikte "Kanallar" kartı (`ChannelChart`) ve sayaç satırı.
   - Pencere daraldığında (≈900 dp altı) orta sıra tek sütuna iner.
4. **Kart yokken iskelet.**
   - Durum sayfası aynı panoyu soluk gösterir: göstergeler boş, grafik boş eksenli, araç LED'leri sönük.
   - Üstte belirgin bir bant çıkar: "Kartı USB ile bağla". Bağlanıyorsa "Bağlanıyor…", hata varsa hatanın metni.
   - (Yapımcının kararı) Bu, `Connected` dışındaki her durum için geçerli: kart bulunamadı, bağlanıyor, izin yok,
     uyumsuz, bağlantı koptu. Bantta o durumun sebebi yazar. Hangi sayfaların kilitli olduğu bugünkü gibi kalır;
     uyumsuz kartta yalnız Firmware açıktır.
5. **Diğer sayfalar kart düzenine geçer.**
   - **Ayarlar:** her grup bir `SectionCard`. Başlıkta grup simgesi olur, kaydedilmemiş değişiklik varsa başlıkta işaret.
     Geniş pencerede kartlar iki sütuna dizilir.
   - **Profiller:** liste bir kartta; her profil satırı kendi yüzeyinde, adı, zamanı ve eylemleriyle. Üstte
     "Karttan oluştur / İçe aktar" eylemleri.
   - **Firmware:** iki kart.
     - "Karttaki sürüm" kartı.
     - "Güncelleme" kartı: dosya seçimi, ilerleme ve sonuç.
   - **Cihaz:** üç kart.
     - "Kart bilgisi": sürüm, port, kimlik.
     - "Eylemler": yeniden başlat, BOOTSEL.
     - "Görünüm": koyu tema ve renk kaynağı.
6. **Üst bant.** Bugünkü bağlantı şeridi (`ConnStrip`) kalır, ama temanın `surface_container` renginde, simgeli ve
   daha belirgin olur.

## Hedef dışı

- Sayfaların yaptığı iş, metinleri, akışları ve güvenlik davranışları değişmez:
  - ayar modu,
  - kaydedilmemiş değişikliği sorma,
  - arm iken reddetme,
  - güncellemede kapatmayı sorma.
- `picolink`, `picoctl` ve firmware'e dokunulmaz.
- Yeni özellik eklenmez; yalnız görünüm ve düzen değişir. Tek yeni ayar renk kaynağı seçimidir.
- Gezinme yapısı (sol çubuk, beş sayfa) aynı kalır. Uyarlanabilir gezinme kütüphanesine (B yolu) geçilmez.

## İstenmeyenler (iş görse de başarısızlık sayılır)

- Durum renklerinin (rozet / `StatTile`) temayla birlikte kayıp kontrastını yitirmesi. İyi / alarm / uyarı tonları
  duvar kağıdından bağımsız kalır ve en az 4,5:1 kontrastı korur.
- Mevcut UI testlerinin (`tests/ui.rs`) silinerek "geçirilmesi". Test etiketleri (`test_tag`) korunur; düzen
  değiştikçe testler etiketle bulmaya devam eder.
- Kart yokken boş, beyaz bir sayfa.

## Kısıtlar

- KompozR v0.4.0. Bütün parçalar hazır: material3, vico, simgeler, `Canvas`. Yeni KompozR özelliği gerekirse
  KompozR oturumuna bildirilir.
- Türkçe metinler `Res::string` kaynaklarından gelir; yeni metinler de oraya eklenir.
- Linux birincil hedef. Windows'ta da derlenmeli; denenmesi gerekmez.
- `./build.sh all` her adımda yeşil kalır.

## Yollar

- **A. Ortak kart parçaları, bütün sayfalar sırayla — SEÇİLEN.** Önce renk kaynağı ve ortak parçalar yapılır, sonra
  sayfalar teker teker yeniden dizilir. Sayfaların mantığı ve testleri yerinde kalır. Her adımda uygulama çalışır.
- **B. KompozR'ın uyarlanabilir düzen kütüphanesiyle baştan kurmak.** Pencere genişliğine göre değişen gezinme ve
  iki bölmeli yapı. Gezinme ve sayfa geçişi yeniden yazılacağı için sorma ve ayar modu davranışları kırılabilirdi.
  Masaüstünde kazancı az. Elendi.
- **C. Yalnız renk ve Durum sayfası.** En hızlısı, ama Ayarlar ve Profiller düz kalırdı ve "ekran düzeni yok"
  itirazının yarısı karşılanmazdı. Elendi.

## Kullanıcının verdiği kararlar

- Yol A.
- Kart bağlı değilken Durum sayfası soluk bir pano iskeleti gösterir.
- Renk varsayılan olarak duvar kağıdından gelir.

## Yapımcıya bırakılanlar

- Simge seçimleri (KompozR'ın material simgeleri arasından).
- Kartlar arası boşluklar ve yuvarlaklıklar, Material 3'ün ölçeğinde.
- `ArcGauge` çizimi:
  - Yay açısı (önerilen 240°).
  - Çizgi kalınlığı.
  - Renk temanın `primary` rengi; ters yönde `tertiary`.
- Tek sütuna inme eşiğinin kesin değeri.
- Renk değişiminde geçiş animasyonu: KompozR örneğindeki `animateColorScheme` gibi. İsteğe bağlı.
- Görsel doğrulama: KompozR'ın test altyapısıyla ekran görüntüsü alınabiliyorsa, her sayfanın kartlı ve kartsız
  görüntüsü üretilir ve kullanıcıya gösterilir.
