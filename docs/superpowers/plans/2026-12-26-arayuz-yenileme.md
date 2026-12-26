# pico-rc arayüz yenileme — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** pico-rc'yi duvar kağıdı renkli, kartlı bir panoya çevirmek; kart yokken soluk pano iskeleti göstermek.

**Architecture:** Önce renk kaynağı (ayar + tema seçimi), sonra ortak parçalar (`ui/parts.rs`), sonra sayfalar teker teker bu parçalarla yeniden dizilir. Sayfaların mantığı, metinleri ve `test_tag`'leri yerinde kalır; testler etiketle bulmaya devam eder.

**Tech Stack:** Rust, KompozR v0.4.0 (material3, vico, icons), `host/app` (`pico-rc-app` paketi).

**Spec:** `docs/superpowers/specs/2026-12-26-arayuz-yenileme-design.md`

## Global Constraints

- KompozR etiketi v0.4.0 kalır; yeni KompozR özelliği gerekirse KompozR oturumuna bildirilir, geçici çözüm ledger'a yazılır.
- Kullanıcıya görünen her metin `resources/values/strings.xml`'den (`Res::string::…`); yeni metinler oraya Türkçe eklenir.
- Mevcut bütün `test_tag`'ler korunur (ör. `baglanti-seridi`, `rozet-link`, `rozet-armed`, `rozet-ayar`, `rozet-kaydedilmemis`, `rozet-varsayilan`, `tema-anahtari`, `nav-*`). Hiçbir mevcut test silinmez ya da gevşetilmez.
- Durum tonları (`theme::ok/alarm/warn/neutral`) temadan bağımsız kalır; zemin–yazı kontrastı en az 4,5:1.
- Sayfa mantığı, akışlar ve güvenlik davranışları değişmez (ayar modu, kaydedilmemiş sorusu, arm reddi, güncellemede kapatma sorusu).
- Tek sütuna inme eşiği: içerik genişliği 900 dp.
- Ayar dosyası: `ayarlar.json`, yeni alan `"renk": "duvar" | "sistem" | "uygulama"`; yoksa ya da bilinmiyorsa `duvar`. Mevcut `"tema"` alanı korunur; birini yazmak diğerini silmez.
- Masaüstü palet vermiyorsa kayıtlı seçim değişmez, yalnız çizim uygulama rengine düşer.
- Her görevin test komutu: `cd host && cargo test -p pico-rc-app 2>&1 | tail -30`. Son kontrol: `./build.sh all`.
- Commit mesajlarında model adı ya da Co-Authored-By satırı yok.

## Review Focus

1. Kart bağlanır–kopar–yeniden bağlanırken Durum sayfası iskelet ile pano arasında takılmadan geçmeli; eski değerler iskelette görünmemeli.
2. Duvar kağıdı açık renkliyken de koyu renkliyken de durum kartlarının yazısı okunmalı (tonlar temadan bağımsız).
3. Pencere 900 dp eşiğinin iki yanında yeniden boyutlanınca kartlar üst üste binmemeli, grafik genişliği taşmamalı.
4. `ayarlar.json`'da yalnız `tema` olan eski dosya ve bozuk dosya: uygulama açılmalı, renk `duvar` sayılmalı, tema kaybolmamalı.
5. Uyumsuz kartta (yalnız Firmware açık) ve izin hatasında bant sebebi doğru yazmalı; kilitli sayfalar kilitli kalmalı.

---

### Task 1: Renk kaynağı

**Files:**
- Modify: `host/app/src/model/settings.rs`
- Modify: `host/app/src/ui/theme.rs`, `host/app/src/ui/mod.rs`, `host/app/src/ui/device_page.rs`, `host/app/src/ui/shell.rs` (parametre geçişi)
- Modify: `host/app/resources/values/strings.xml`
- Test: `settings.rs` içindeki testler, `theme.rs` içinde yeni `#[cfg(test)]`, `host/app/tests/ui.rs`

**Interfaces:**
- Produces:
  - `pub enum ColorSource { Wallpaper, System, App }` (`model::settings`, `Copy, PartialEq, Debug`, varsayılan `Wallpaper`)
  - `pub fn load_color(path: &Path) -> ColorSource`, `pub fn save_color(path: &Path, c: ColorSource) -> std::io::Result<()>` (dosyadaki `tema`'yı korur; `save_dark` da `renk`'i korur)
  - `pub fn pick_scheme(source: ColorSource, wallpaper_ok: bool, dynamic_ok: bool) -> ColorSource` (`ui::theme`): istenen kaynak yoksa `App`
  - `AppTheme(dark_theme: bool, source: ColorSource, content)`
  - Cihaz sayfasında seçici: etiketler `renk-duvar`, `renk-sistem`, `renk-uygulama`; kullanılamayan seçeneğin yanında `renk-yok` etiketli not

- [ ] **Step 1: Write the failing tests** (`settings.rs` tests modülüne)

```rust
#[test]
fn renk_yoksa_duvar() {
    let p = temp("renk-yok");
    std::fs::write(&p, r#"{"tema":"koyu"}"#).unwrap();
    assert_eq!(load_color(&p), ColorSource::Wallpaper);
    assert_eq!(load_dark(&p), Some(true));
}
#[test]
fn renk_gidip_gelir_tema_korunur() {
    let p = temp("renk-gg");
    save_dark(&p, true).unwrap();
    save_color(&p, ColorSource::System).unwrap();
    assert_eq!(load_color(&p), ColorSource::System);
    assert_eq!(load_dark(&p), Some(true));
    save_dark(&p, false).unwrap();
    assert_eq!(load_color(&p), ColorSource::System);
}
#[test]
fn bozuk_dosyada_duvar() {
    let p = temp("renk-bozuk");
    std::fs::write(&p, "{{bozuk").unwrap();
    assert_eq!(load_color(&p), ColorSource::Wallpaper);
}
```

`theme.rs`:

```rust
#[test]
fn palet_yoksa_uygulama_rengi() {
    use ColorSource::*;
    assert_eq!(pick_scheme(Wallpaper, true, true), Wallpaper);
    assert_eq!(pick_scheme(Wallpaper, false, true), App);
    assert_eq!(pick_scheme(System, true, false), App);
    assert_eq!(pick_scheme(App, true, true), App);
}
```

`tests/ui.rs` (`tema_secimi_hatirlanir` kalıbıyla): `renk_secimi_hatirlanir` — `nav-cihaz`'a tıkla, `renk-sistem`'e tıkla, `load_color(&path) == ColorSource::System`; yeni açılışta seçimin seçili göründüğünü (`assert_is_selected`) doğrula. Test ortamında palet yoksa `renk-yok` notu görünür; test bunu da kabul eder ama kayıtlı değerin `System` kaldığını doğrular.

- [ ] **Step 2: Run, verify FAIL** — `cd host && cargo test -p pico-rc-app renk 2>&1 | tail -20`. Expected: `load_color`/`ColorSource`/`pick_scheme` tanımsız derleme hatası.

- [ ] **Step 3: Implement**
  - `AppSettings`'e `renk: Option<String>`; `save_*` dosyayı önce okuyup yalnız kendi alanını değiştirir.
  - `AppTheme`: `pick_scheme(source, is_wallpaper_color_available(), is_dynamic_color_available())` sonucuna göre `wallpaper_*_color_scheme()`, `dynamic_*_color_scheme()` ya da bugünkü `light()/dark()`.
  - Renk geçişi isteğe bağlı (`animateColorScheme` benzeri); yapılırsa testleri yavaşlatmamalı.
  - Cihaz sayfasında "Görünüm" grubuna `SingleChoiceSegmentedButtonRow` (Duvar kağıdı / Sistem vurgusu / Uygulama); `mod.rs`'te `remember(mutable_state_of(load_color(..)))`, değişince `save_color`.
  - Yeni metinler: `renk_kaynagi`, `renk_duvar`, `renk_sistem`, `renk_uygulama`, `renk_yok` ("bu masaüstünde yok").

- [ ] **Step 4: Run, verify PASS** — `cd host && cargo test -p pico-rc-app 2>&1 | tail -30`. Expected: bütün testler geçer.

- [ ] **Step 5: Commit** — `git add host/app && git commit -m "Uygulama: renk kaynagi (duvar kagidi, sistem, uygulama)"`

### Task 2: Ortak parçalar

**Files:**
- Create: `host/app/src/ui/parts.rs` (`mod.rs`'e `mod parts;`)
- Test: `parts.rs` içinde `#[cfg(test)]`, `host/app/tests/ui.rs`

**Interfaces:**
- Produces (hepsi `#[kompozable]`, `pub(crate)`):
  - `SectionCard(title: String, icon: ImageVector, tag: &'static str, action: Option<Rc<dyn Fn()>>, content: impl Fn() + 'static)`: `ElevatedCard`, başlık satırı (simge + `title_medium`), 16 dp iç boşluk. `action` varsa başlığın sağında bir düğme yeri; içerik için `trailing: Option<Rc<dyn Fn()>>` da kabul edilebilir (yapımcı seçer, imza ledger'a).
  - `StatTile(tag: &'static str, icon: ImageVector, title: String, value: String, tone: Option<Tone>)`: `tone == None` iskelet (soluk `surface_variant` zemin, değer "—"). `tag` değer metnini taşıyan düğüme konur (bugünkü `rozet-*` testleri `tag_has_text` ile değeri okur).
  - `ArcGauge(tag: &'static str, label: String, us: Option<u16>)`: `Canvas` ile 240° yay, 1500 µs'de orta işaret, `primary` dolgu (1500 altı `tertiary`); altında "1500 µs" metni, `None` ise boş yay ve "—".
  - Saf yardımcılar: `pub fn gauge_fraction(us: u16) -> f32` (1000→0.0, 1500→0.5, 2000→1.0, dışı kırpılır), `pub const NARROW_DP: f32 = 900.0`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn gosterge_orani() {
    assert_eq!(gauge_fraction(1000), 0.0);
    assert_eq!(gauge_fraction(1500), 0.5);
    assert_eq!(gauge_fraction(2000), 1.0);
    assert_eq!(gauge_fraction(800), 0.0);
    assert_eq!(gauge_fraction(2300), 1.0);
}
```

`tests/ui.rs`'e küçük bir kompozisyon testi: `parca_iskelet_ve_deger` — `KompozTestRule` ile bir `StatTile("t1", …, "Bağlı", Some(theme::ok()))` ve bir `StatTile("t2", …, "Bağlı", None)` çiz; `t1` "Bağlı" gösterir, `t2` "—" gösterir. (Parçalar `pub(crate)` ise test, `pico_rc_app::ui` üzerinden açılan bir test kancasıyla ya da birim test olarak `parts.rs` içinde `kompoz` test özelliğiyle yazılır; hangisi derleniyorsa.)

- [ ] **Step 2: Run, verify FAIL** — `cd host && cargo test -p pico-rc-app gosterge parca 2>&1 | tail -20`. Expected: tanımsız sembol.
- [ ] **Step 3: Implement** `parts.rs`.
- [ ] **Step 4: Run, verify PASS** — tam test komutu, hepsi geçer.
- [ ] **Step 5: Commit** — `git commit -am "Uygulama: ortak kart parcalari"` (yeni dosyayı `git add` ile ekle).

### Task 3: Durum panosu ve iskelet

**Files:**
- Modify: `host/app/src/ui/status_page.rs`, `host/app/src/ui/shell.rs` (`StatusPage`'e bağlantı durumu zaten geçiyor), `strings.xml`
- Test: `host/app/tests/ui.rs`

**Interfaces:**
- Consumes: Task 2'nin `SectionCard`, `StatTile`, `ArcGauge`, `NARROW_DP`.
- Produces: `StatusPage(conn: ConnState, status: Option<Status>)` her zaman panoyu çizer; `status == None` ya da `conn` bağlı değilse iskelet. Etiketler: `durum-panosu`, `durum-iskelet` (yalnız iskelette), `baglan-bandi` (yalnız iskelette, sebep metniyle), `kart-girisler`, `kart-cikislar`, `kart-arac`, `kart-kanallar`, `gosterge-direksiyon`, `gosterge-gaz`.

Düzen (spesifikasyon §3):
- Üst sıra `StatTile`'lar, bugünkü beş rozetin karşılığı ve aynı etiketlerle: `rozet-link`, `rozet-armed`, `rozet-ayar`, `rozet-kaydedilmemis`, `rozet-varsayilan`. (Spesifikasyon "dört" diyor; mevcut beş rozet ve testleri korunur — ledger'a ruling.) `FlowRow` ile sarar.
- Orta sıra: `BoxWithConstraints`; genişlik ≥ `NARROW_DP` ise iki sütun (sol: Girişler + Çıkışlar, sağ: Araç), değilse tek sütun.
- Girişler kartı: direksiyon ve gaz `ArcGauge` (kanal eşlemesi bugünkü `channel_of` ile), diğer kanallar bugünkü `InputBar` çubukları.
- Alt: tam genişlikte Kanallar kartı (`ChannelChart`) ve sayaç satırı.
- İskelet: aynı yerleşim, değerler `None`, grafik boş geçmişle, `CarView` LED'leri sönük (`CarView`'a `Option<Status>` ya da boş bir `Status` verilir — yapımcı seçer). Üstte `baglan-bandi`: `NotFound` → "Kartı USB ile bağla", `Connecting` → bugünkü "Bağlanıyor…", izin/uyumsuz/hata → bugünkü şerit metni.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn durum_iskelet_kart_yokken() {
    let (rule, _h) = rule_for(None, "iskelet");
    wait(&rule, "durum-iskelet", || has_tag(&rule, "durum-iskelet"));
    assert!(tag_has_text(&rule, "baglan-bandi", "Kartı USB ile bağla"));
    rule.on_node_with_tag("kart-kanallar").assert_exists();
    rule.on_node_with_tag("gosterge-direksiyon").assert_exists();
}
#[test]
fn durum_panosu_bagliyken() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "pano");
    wait_connected(&rule);
    wait(&rule, "pano", || { dev.send_status(&card_status(&dev)); has_tag(&rule, "durum-panosu") && !has_tag(&rule, "durum-iskelet") });
    for t in ["kart-girisler", "kart-cikislar", "kart-arac", "kart-kanallar", "gosterge-gaz"] {
        rule.on_node_with_tag(t).assert_exists();
    }
}
```

Mevcut `rozet_armed_degisir` değişmeden geçmeli.

- [ ] **Step 2: Run, verify FAIL** — `cd host && cargo test -p pico-rc-app --test ui durum 2>&1 | tail -20`. Expected: `durum-iskelet` beklenirken zaman aşımı.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, verify PASS** — tam test komutu.
- [ ] **Step 5: Commit** — `git commit -am "Uygulama: durum panosu ve kartsiz iskelet"`

### Task 4: Ayarlar sayfası kartları

**Files:**
- Modify: `host/app/src/ui/settings_page.rs` (`GroupCard`), `strings.xml` gerekirse
- Test: `host/app/tests/ui.rs`

**Interfaces:**
- Consumes: `SectionCard`, `NARROW_DP`.
- Produces: her grup `SectionCard`, etiketi `grup-<group_tag(g)>` (bugün `group_tag` ne üretiyorsa onu kullan; mevcut etiket farklıysa korunur, yenisi kartın kendisine eklenir). Başlıkta grup simgesi; grupta kaydedilmemiş değişiklik varsa başlıkta `grup-<tag>-degisti` etiketli nokta. Geniş pencerede iki sütun (sütunlara sırayla dağıt), dar pencerede tek.

- [ ] **Step 1: Write the failing test** — `ayar_gruplari_kartta`: `open_settings`, ardından en az iki grubun `grup-…` kart etiketi var; bir alanı değiştir (`type_value`), o grubun `-degisti` işareti görünür.
- [ ] **Step 2: Run, verify FAIL** — `cd host && cargo test -p pico-rc-app --test ui ayar_gruplari 2>&1 | tail -20`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, verify PASS** — tam test komutu (mevcut ayar testleri dahil).
- [ ] **Step 5: Commit** — `git commit -am "Uygulama: ayarlar kart duzeni"`

### Task 5: Profiller, Firmware ve Cihaz kartları; üst bant

**Files:**
- Modify: `host/app/src/ui/profiles_page.rs`, `firmware_page.rs`, `device_page.rs`, `shell.rs` (`ConnStrip`), `strings.xml`
- Test: `host/app/tests/ui.rs`

**Interfaces:**
- Consumes: `SectionCard`.
- Produces etiketler: `kart-profiller` (liste; her satır kendi yüzeyinde), `kart-surum` ve `kart-guncelleme` (Firmware), `kart-bilgi`, `kart-eylemler`, `kart-gorunum` (Cihaz; `tema-anahtari` ve Task 1'in renk seçicisi `kart-gorunum` içinde). `ConnStrip`: `surface_container` zemin, durum simgesi, `baglanti-seridi` etiketi korunur.

- [ ] **Step 1: Write the failing test** — `sayfa_kartlari`: kart yokken `nav-cihaz` → `kart-bilgi`, `kart-eylemler`, `kart-gorunum` var ve `tema-anahtari` `kart-gorunum`'un torunu (`has_any_ancestor(has_test_tag("kart-gorunum"))`); `nav-firmware` → `kart-surum`, `kart-guncelleme` var. Bağlıyken `nav-profiller` → `kart-profiller` var.
- [ ] **Step 2: Run, verify FAIL** — `cd host && cargo test -p pico-rc-app --test ui sayfa_kartlari 2>&1 | tail -20`.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run, verify PASS** — tam test komutu.
- [ ] **Step 5: Commit** — `git commit -am "Uygulama: profiller, firmware, cihaz kartlari ve ust bant"`

### Task 6: Görsel doğrulama ve belge

**Files:**
- Create: `docs/ekran/` altında PNG'ler (README'de kullanılacak)
- Modify: `README.md`, `README.en.md` (Masaüstü uygulaması bölümü: renk kaynağı satırı, ekran görüntüsü)

- [ ] **Step 1: Ekran görüntüleri** — `./build.sh app`, sonra kart takılı değilken:
  `KOMPOZ_HEADLESS=1 KOMPOZ_SCRIPT="wait 60; shot docs/ekran/durum-iskelet.png; quit" host/target/release/pico-rc`
  Gezinme çubuğundaki Cihaz ve Firmware düğmelerinin koordinatlarını ilk görüntüden okuyup `click x y; wait 30; shot …` ile `cihaz.png`, `firmware.png` al. Expected: dosyalar oluşur; görüntülere bakılır, kartlar ve iskelet görünür. Bağlı panonun görüntüsü donanım gerektirir; kullanıcıyla son kontrollerde alınır.
- [ ] **Step 2: README** — renk kaynağı (Cihaz sayfası, üç seçenek, `ayarlar.json`'da `renk`), Durum'un kartsız iskeleti, `docs/ekran/durum-iskelet.png`.
- [ ] **Step 3: Tam kontrol** — `./build.sh all > /tmp/claude-1000/s/367596757697/scratchpad/arayuz-build.log 2>&1; echo $?`. Expected: `0`.
- [ ] **Step 4: Commit** — `git add docs/ekran README.md README.en.md && git commit -m "Uygulama: ekran goruntuleri ve belge"`

## Son kontroller (kullanıcıyla)

- Uygulamayı aç; duvar kağıdını değiştir, renklerin izlediğini gör.
- Kartı tak: iskeletten panoya geçiş, göstergeler, grafik; kabloyu çek: iskelete dönüş.
- Pencereyi daralt/genişlet: 900 dp eşiğinde düzen değişimi.
