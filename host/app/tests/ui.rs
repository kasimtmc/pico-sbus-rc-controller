//! Arayüz testleri: başsız `KompozTestRule`, sahte `DeviceSource` + `FakeDevice` üzerinde
//! gerçek bağlantı yöneticisiyle. Kompozisyon tek iş parçacıklıdır: `harness = false`,
//! testler `main` içinde sırayla, `set_ui_thread()` önce.

use kompoz::filekit::file_dialog::{FileDialogDone, FileDialogRequest, FileDialogResult};
use kompoz::filekit::{set_file_dialogs, FileDialogs};
use kompoz::prelude::*;
use kompoz::runtime::set_ui_thread;
use kompoz::test::{
    self, has_any_ancestor, has_any_descendant, has_test_tag, has_text_exactly, KompozTestRule,
};
use kompoz::ui::platform::PlatformCallbacks;
use pico_rc_app::conn::{ConnState, DeviceSource, Manager, ManagerHandle};
use pico_rc_app::ui::{
    AppConfig, AppContent, AppWindowContent, CloseRequest, PartsProbe, StatusPage,
};
use picolink::fake::FakeDevice;
use picolink::{FlashEnv, Link, LinkState, ParamDesc, ParamType, Request, Status, Transport};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const PORT: &str = "/dev/fake-pico";
/// Gerçek zamanlı bekleyiş sınırı (ms): yönetici kendi iş parçacığında çalışır.
const WAIT_MS: i64 = 5000;

fn desc(id: u16, ty: ParamType, min: i32, max: i32, def: i32, name: &str) -> ParamDesc {
    ParamDesc {
        id,
        ty,
        min,
        max,
        default: def,
        name: name.into(),
    }
}

fn device() -> FakeDevice {
    FakeDevice::new(vec![
        (desc(1, ParamType::U8, 0, 15, 0, "ch.steer"), 0),
        (desc(2, ParamType::U8, 0, 15, 1, "ch.throttle"), 1),
        (desc(10, ParamType::U16, 500, 2500, 1000, "steer.min"), 1000),
        (desc(11, ParamType::U16, 500, 2500, 2000, "steer.max"), 2000),
        (desc(12, ParamType::I16, -500, 500, 0, "steer.trim"), 0),
        (desc(30, ParamType::Bool, 0, 1, 1, "gimbal1.enabled"), 1),
        (
            desc(72, ParamType::Rgb, 0, 0xFFFFFF, 0xFFFFFF, "led.color.white"),
            0xFFFFFF,
        ),
        // Katalogda olmayan bir parametre: "Diğer" kartına düşer.
        (desc(200, ParamType::U8, 1, 10, 5, "gps.rate"), 5),
    ])
}

/// Kartı her zaman bulan (ya da `dev` yoksa hiç bulmayan) kaynak.
struct FakeSource {
    dev: Option<FakeDevice>,
}

impl DeviceSource for FakeSource {
    fn find(&mut self) -> Option<String> {
        self.dev.as_ref().map(|_| PORT.to_string())
    }
    fn open(&mut self, _port: &str) -> picolink::Result<Arc<Link>> {
        let dev = self.dev.as_ref().expect("kart yok");
        Ok(Arc::new(Link::with_transport(dev.transport())?))
    }
}

/// Yazmaları `slow` açıkken geciktiren taşıyıcı: kartın onayı gecikmiş gibi.
struct SlowTransport {
    inner: Box<dyn Transport>,
    slow: Arc<AtomicBool>,
}

impl Transport for SlowTransport {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.inner.read(buf)
    }
    fn write_all(&mut self, data: &[u8]) -> std::io::Result<()> {
        if self.slow.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
        self.inner.write_all(data)
    }
    fn try_clone_box(&self) -> std::io::Result<Box<dyn Transport>> {
        Ok(Box::new(SlowTransport {
            inner: self.inner.try_clone_box()?,
            slow: self.slow.clone(),
        }))
    }
}

struct SlowSource {
    dev: FakeDevice,
    slow: Arc<AtomicBool>,
}

impl DeviceSource for SlowSource {
    fn find(&mut self) -> Option<String> {
        Some(PORT.to_string())
    }
    fn open(&mut self, _port: &str) -> picolink::Result<Arc<Link>> {
        let t = SlowTransport {
            inner: self.dev.transport(),
            slow: self.slow.clone(),
        };
        Ok(Arc::new(Link::with_transport(Box::new(t))?))
    }
}

fn temp_dir_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("pico-rc-ui-{}-{name}", std::process::id()))
}

fn temp_dir(name: &str) -> PathBuf {
    let d = temp_dir_path(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn rule_for(dev: Option<FakeDevice>, name: &str) -> (KompozTestRule, Arc<ManagerHandle>) {
    let handle = Arc::new(Manager::start(FakeSource { dev }));
    let dir = temp_dir(name);
    let config = AppConfig {
        profile_dir: dir.join("profiller"),
        settings_path: dir.join("ayarlar.json"),
    };
    // Testler sistem dilinden bağımsız: Türkçe başlar.
    std::fs::write(&config.settings_path, r#"{"dil":"tr"}"#).unwrap();
    let h = handle.clone();
    let rule = KompozTestRule::with_viewport(
        kompozable_lambda!(move || AppContent(h.clone(), config.clone())),
        IntSize::new(1100, 800),
    );
    (rule, handle)
}

fn status(flags: u8) -> Status {
    Status {
        uptime_ms: 1000,
        link: LinkState::Ok,
        flags,
        turn: 0,
        ch: [992; 16],
        steer_us: 1500,
        throttle_us: 1500,
        gimbal_us: [1500, 0],
        loop_max_us: 120,
        rx_crc_errors: 3,
        sbus: None,
        rx: None,
    }
}

fn has_text(rule: &KompozTestRule, text: &str, substring: bool) -> bool {
    !rule
        .on_all_nodes_with(test::has_text(text, substring, false), false)
        .fetch_semantics_nodes()
        .is_empty()
}

fn has_tag(rule: &KompozTestRule, tag: &str) -> bool {
    !rule
        .on_all_nodes_with(has_test_tag(tag), false)
        .fetch_semantics_nodes()
        .is_empty()
}

/// `tag` etiketli düğümün metni tam olarak `text` mi.
fn tag_has_text(rule: &KompozTestRule, tag: &str, text: &str) -> bool {
    !rule
        .on_all_nodes_with(
            has_test_tag(tag).and(has_text_exactly(&[text], false)),
            false,
        )
        .fetch_semantics_nodes()
        .is_empty()
}

/// `cond` tutana kadar kareleri ilerletir; `WAIT_MS` gerçek zaman sonra düşer.
fn wait(rule: &KompozTestRule, what: &str, cond: impl Fn() -> bool) {
    named_args!(rule.wait_until(
        condition_description = Some(what),
        timeout_millis = WAIT_MS,
        condition = cond
    ));
}

/// Bağlı duruma gelene kadar bekler.
fn wait_connected(rule: &KompozTestRule) {
    wait(rule, "Bağlı: fw", || has_text(rule, "Bağlı: fw", true));
}

fn serit_kart_yokken() {
    let (rule, _h) = rule_for(None, "yok");
    wait(&rule, "Kart bulunamadı", || {
        has_text(&rule, "Kart bulunamadı", false)
    });
    rule.on_node_with_text("Kart bulunamadı").assert_exists();
    rule.on_node_with_tag("baglanti-seridi").assert_exists();
}

fn serit_bagliyken_surum() {
    let (rule, _h) = rule_for(Some(device()), "bagli");
    wait(&rule, "Bağlı: fw 0.2.1", || {
        has_text(&rule, "Bağlı: fw 0.2.1", false)
    });
    rule.on_node_with_text("Bağlı: fw 0.2.1").assert_exists();
}

fn rozet_armed_degisir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "armed");
    wait_connected(&rule);
    wait(&rule, "rozet-armed ARMED", || {
        dev.send_status(&status(1));
        tag_has_text(&rule, "rozet-armed", "ARMED")
    });
    wait(&rule, "rozet-armed Armed değil", || {
        dev.send_status(&status(0));
        tag_has_text(&rule, "rozet-armed", "Armed değil")
    });
}

fn ayar_bandi_config_bayraginda() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "bant");
    wait_connected(&rule);
    rule.on_node_with_tag("ayar-bandi").assert_does_not_exist();
    wait(&rule, "ayar-bandi var", || {
        dev.send_status(&status(2));
        has_tag(&rule, "ayar-bandi")
    });
    rule.on_node_with_text("Ayar modu: gaz kilitli")
        .assert_exists();
    wait(&rule, "ayar-bandi yok", || {
        dev.send_status(&status(0));
        !has_tag(&rule, "ayar-bandi")
    });
}

fn uyumsuz_kartta_yalniz_firmware() {
    let dev = device();
    dev.set_proto_major(2);
    let (rule, _h) = rule_for(Some(dev), "uyumsuz");
    wait(&rule, "Kart bulundu ama konuşmuyor", || {
        has_text(&rule, "Kart bulundu ama konuşmuyor", true)
    });
    rule.on_node_with_tag("nav-ayarlar").assert_is_not_enabled();
    rule.on_node_with_tag("nav-durum").assert_is_not_enabled();
    rule.on_node_with_tag("nav-firmware").assert_is_enabled();
}

fn cihaz_sayfasi_onayla_yeniden_baslatir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "cihaz");
    wait_connected(&rule);
    rule.on_node_with_tag("nav-cihaz").perform_click();
    wait(&rule, "Cihaz sayfasında 10 Hz", || {
        dev.requests().last() == Some(&Request::TelemetryRate(10))
    });
    rule.on_node_with_text("pico2").assert_exists();
    rule.on_node_with_tag("yeniden-baslat").perform_click();
    rule.on_node_with_text("Kart yeniden başlatılsın mı?")
        .assert_exists();
    assert!(
        !dev.requests().contains(&Request::Reboot),
        "onaysız gönderildi"
    );
    rule.on_node_with_tag("onayla").perform_click();
    wait(&rule, "REBOOT gönderildi", || {
        dev.requests().contains(&Request::Reboot)
    });
    rule.on_node_with_tag("nav-durum").perform_click();
    wait(&rule, "Durum sayfasında 20 Hz", || {
        dev.requests().last() == Some(&Request::TelemetryRate(20))
    });
}

/// SBUS tanı sayaçları Cihaz sayfasında görünür; eski firmware (sayaçsız) "—" gösterir.
fn cihaz_sayfasi_sbus_sayaclari() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "cihaz-sbus");
    wait_connected(&rule);
    rule.on_node_with_tag("nav-cihaz").perform_click();
    wait(&rule, "Cihaz sayfasında 10 Hz", || {
        dev.requests().last() == Some(&Request::TelemetryRate(10))
    });
    dev.send_status(&status(0));
    wait(&rule, "sayaçsız satır", || field_shows(&rule, "sbus-sayac", "—"));
    let mut s = status(0);
    s.sbus = Some(picolink::SbusDiag { bytes: 2500, errors: 12, frames: 100 });
    dev.send_status(&s);
    wait(&rule, "sayaçlar görünür", || field_shows(&rule, "sbus-sayac", "2500 / 12 / 100"));
}

/// Alıcı protokolü, pil ve kart sıcaklığı Durum karolarında ve Cihaz sayfasında görünür; eski
/// firmware (alansız) "—" gösterir.
fn alici_ve_pil_gorunur() {
    use picolink::{RxInfo, RxProto};
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "alici-pil");
    wait_connected(&rule);
    wait(&rule, "eski firmware: alıcı —", || {
        dev.send_status(&card_status(&dev));
        field_shows(&rule, "rozet-alici", "—")
    });
    let mut s = card_status(&dev);
    s.sbus = Some(picolink::SbusDiag { bytes: 0, errors: 0, frames: 0 });
    s.rx = Some(RxInfo { proto: RxProto::Ibus, batt_mv: Some(7420), temp_dc: 351 });
    wait(&rule, "iBUS ve pil karoda", || {
        dev.send_status(&s);
        field_shows(&rule, "rozet-alici", "iBUS") && field_shows(&rule, "rozet-pil", "7,42 V")
    });
    rule.on_node_with_tag("nav-cihaz").perform_click();
    wait(&rule, "Cihaz sayfasında satırlar", || {
        dev.send_status(&s);
        field_shows(&rule, "cihaz-alici", "iBUS")
            && field_shows(&rule, "cihaz-pil", "7,42 V")
            && field_shows(&rule, "cihaz-sicaklik", "35,1 °C")
    });
}

/// Araç armed iken yeniden başlatma reddedilir: ret Cihaz sayfasında görünür.
fn cihaz_sayfasi_armed_reddi_gorunur() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "cihaz-armed");
    wait_connected(&rule);
    rule.on_node_with_tag("nav-cihaz").perform_click();
    wait(&rule, "yeniden başlat açık", || {
        exists(
            &rule,
            has_test_tag("yeniden-baslat").and(test::is_enabled()),
        )
    });
    dev.set_armed(true);
    rule.on_node_with_tag("yeniden-baslat").perform_click();
    rule.on_node_with_tag("onayla").perform_click();
    wait(&rule, "ret metni Cihaz sayfasında", || {
        exists(
            &rule,
            has_test_tag("cihaz-mesaji").and(has_text_exactly(
                &["Araç hareket halinde: gazı ortala"],
                false,
            )),
        )
    });
    assert!(!dev.requests().contains(&Request::Reboot));
    // BOOTSEL de aynı; yeni istekte eski metin silinip yenisi gelir.
    rule.on_node_with_tag("bootsel").perform_click();
    rule.on_node_with_tag("onayla").perform_click();
    wait(&rule, "BOOTSEL reddi", || has_tag(&rule, "cihaz-mesaji"));
    assert!(!dev.requests().contains(&Request::RebootBootsel));
}

/// Tema seçimi `ayarlar.json`'a yazılır ve sonraki açılışta okunur.
fn tema_secimi_hatirlanir() {
    let path = {
        let (rule, _h) = rule_for(None, "tema");
        let path = temp_dir_path("tema").join("ayarlar.json");
        rule.on_node_with_tag("nav-cihaz").perform_click();
        rule.on_node_with_tag("tema-anahtari").assert_is_off();
        rule.on_node_with_tag("tema-anahtari").perform_click();
        rule.on_node_with_tag("tema-anahtari").assert_is_on();
        assert_eq!(pico_rc_app::model::settings::load_dark(&path), Some(true));
        path
    };
    // Yeni açılış, aynı ayar dosyasıyla: koyu başlar.
    let handle = Arc::new(Manager::start(FakeSource { dev: None }));
    let dir = path.parent().unwrap().to_path_buf();
    let config = AppConfig {
        profile_dir: dir.join("profiller"),
        settings_path: path.clone(),
    };
    let h = handle.clone();
    let rule = KompozTestRule::with_viewport(
        kompozable_lambda!(move || AppContent(h.clone(), config.clone())),
        IntSize::new(1100, 800),
    );
    rule.on_node_with_tag("nav-cihaz").perform_click();
    rule.on_node_with_tag("tema-anahtari").assert_is_on();
    rule.on_node_with_tag("tema-anahtari").perform_click();
    assert_eq!(pico_rc_app::model::settings::load_dark(&path), Some(false));
}

/// Renk kaynağı seçimi `ayarlar.json`'a yazılır ve sonraki açılışta seçili görünür.
fn renk_secimi_hatirlanir() {
    use pico_rc_app::model::settings::{load_color, ColorSource};
    let path = {
        let (rule, _h) = rule_for(None, "renk");
        let path = temp_dir_path("renk").join("ayarlar.json");
        rule.on_node_with_tag("nav-cihaz").perform_click();
        rule.on_node_with_tag("renk-duvar").assert_is_selected();
        rule.on_node_with_tag("renk-sistem").perform_click();
        rule.on_node_with_tag("renk-sistem").assert_is_selected();
        assert_eq!(load_color(&path), ColorSource::System);
        path
    };
    let handle = Arc::new(Manager::start(FakeSource { dev: None }));
    let dir = path.parent().unwrap().to_path_buf();
    let config = AppConfig {
        profile_dir: dir.join("profiller"),
        settings_path: path.clone(),
    };
    let h = handle.clone();
    let rule = KompozTestRule::with_viewport(
        kompozable_lambda!(move || AppContent(h.clone(), config.clone())),
        IntSize::new(1100, 800),
    );
    rule.on_node_with_tag("nav-cihaz").perform_click();
    rule.on_node_with_tag("renk-sistem").assert_is_selected();
    assert_eq!(load_color(&path), ColorSource::System);
}

/// `renk-yok` notu seçimden bağımsız: palet eksikse uygulama rengi seçiliyken de görünür.
fn renk_yok_notu_secimden_bagimsiz() {
    let (rule, _h) = rule_for(None, "renk-yok");
    rule.on_node_with_tag("nav-cihaz").perform_click();
    rule.on_node_with_tag("renk-uygulama").perform_click();
    rule.on_node_with_tag("renk-uygulama").assert_is_selected();
    let missing = !is_wallpaper_color_available() || !is_dynamic_color_available();
    assert_eq!(exists(&rule, has_test_tag("renk-yok")), missing);
}

/// Kartın o anki ayar modu ve kaydedilmemiş değişiklik bayraklarıyla STATUS.
fn card_status(dev: &FakeDevice) -> Status {
    let mut flags = 0;
    if dev.config_mode() {
        flags |= 2;
    }
    if dev.unsaved() {
        flags |= 32;
    }
    status(flags)
}

/// `matcher`'a uyan düğüm var mı.
fn exists(rule: &KompozTestRule, matcher: test::SemanticsMatcher) -> bool {
    !rule
        .on_all_nodes_with(matcher, false)
        .fetch_semantics_nodes()
        .is_empty()
}

/// `tag` etiketli alan `value` gösteriyor mu (düzenlenebilir metin ya da metin).
fn field_shows(rule: &KompozTestRule, tag: &str, value: &str) -> bool {
    exists(
        rule,
        has_test_tag(tag).and(test::has_text(value, false, false)),
    )
}

const TRIM_ID: u16 = 12;

/// Sayı kutusuna yazar ve Enter ile onaylar.
fn type_value(rule: &KompozTestRule, tag: &str, text: &str) {
    rule.on_node_with_tag(tag)
        .perform_text_replacement(text)
        .perform_ime_action();
}

/// Bağlanır, ilk STATUS'u işletir (kayıtlı değerler bilinsin), Ayarlar'a geçer.
fn open_settings(rule: &KompozTestRule, dev: &FakeDevice) {
    wait_connected(rule);
    wait(rule, "ilk STATUS işlendi", || {
        dev.send_status(&status(0));
        tag_has_text(rule, "rozet-armed", "Armed değil")
    });
    rule.on_node_with_tag("nav-ayarlar").perform_click();
    wait(rule, "param-steer.trim", || {
        has_tag(rule, "param-steer.trim")
    });
}

/// Ayarların üstündeki kanal kartı, sinyalin yönüne göre üst ya da alt yarısında yanar.
fn ayarlarda_kanal_karti_yonle_yanar() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "kanal-karti");
    open_settings(&rule, &dev);
    rule.on_node_with_tag("kanal-karti-16").assert_exists();
    let half = |n: usize, side: &str| {
        !rule
            .on_all_nodes_with(has_test_tag(&format!("kanal-karti-{n}-{side}")), true)
            .fetch_semantics_nodes()
            .is_empty()
    };
    let flip = std::cell::Cell::new(false);
    let send = |a: u16, b: u16| {
        flip.set(!flip.get());
        let mut s = status(0);
        s.ch[1] = if flip.get() { a } else { b };
        dev.send_status(&s);
    };
    wait(&rule, "K2 üst yarı", || {
        send(1500, 1700);
        half(2, "ust")
    });
    assert!(!half(2, "alt"), "iki yarı birden yandı");
    assert!(!half(10, "ust") && !half(10, "alt"), "sabit kanal yandı");
    wait(&rule, "K2 alt yarı", || {
        send(300, 500);
        half(2, "alt") && !half(2, "ust")
    });
}

fn gruplar_ve_diger() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "gruplar");
    open_settings(&rule, &dev);
    assert!(has_tag(&rule, "param-gps.rate"), "Diğer'deki alan yok");
    assert!(
        exists(
            &rule,
            has_test_tag("param-gps.rate").and(has_any_ancestor(has_test_tag("grup-diger")))
        ),
        "gps.rate Diğer kartında değil"
    );
    assert!(
        exists(
            &rule,
            has_test_tag("param-steer.trim").and(has_any_ancestor(has_test_tag("grup-direksiyon")))
        ),
        "steer.trim Direksiyon kartında değil"
    );
    rule.on_node_with_text("Diğer").assert_exists();
    rule.on_node_with_text("Direksiyon").assert_exists();
}

fn kaydirici_set_gonderir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "set");
    open_settings(&rule, &dev);
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "cihazda steer.trim = 20", || {
        dev.values().get(&TRIM_ID) == Some(&20)
    });
    assert!(field_shows(&rule, "param-steer.trim", "20"));
}

/// Her grup kartı `grup-…` etiketli; bir alan değişince yalnız o grubun "değişti" noktası çıkar.
fn ayar_gruplari_kartta() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "grup-kart");
    open_settings(&rule, &dev);
    assert!(has_tag(&rule, "grup-direksiyon"), "Direksiyon kartı yok");
    assert!(has_tag(&rule, "grup-diger"), "Diğer kartı yok");
    // 1100 px pencere: içerik 900 dp üstünde, kartlar sırayla iki sütunda.
    let (dx, _, _) = title_bounds(&rule, "grup-direksiyon");
    let (gx, _, _) = title_bounds(&rule, "grup-gaz");
    assert!(gx > dx + 300.0, "geniş: Gaz sağ sütunda");
    assert!(!has_tag(&rule, "grup-kanallar"), "ayrı Kanallar kartı kalmamalı");
    // kanal seçicisi işlevin kartında
    assert!(exists(
        &rule,
        has_test_tag("param-ch.steer").and(has_any_ancestor(has_test_tag("grup-direksiyon")))
    ));
    assert!(!has_tag(&rule, "grup-direksiyon-degisti"));
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "Direksiyon değişti işareti", || {
        has_tag(&rule, "grup-direksiyon-degisti")
    });
    assert!(
        !has_tag(&rule, "grup-diger-degisti"),
        "başka grup işaretlendi"
    );
}

fn armed_iken_alan_eski_degerde() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "armed-alan");
    open_settings(&rule, &dev);
    dev.set_armed(true);
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "ARMED uyarısı", || {
        has_text(&rule, "Araç hareket halinde: gazı ortala", false)
    });
    wait(&rule, "alan eski değerde", || {
        field_shows(&rule, "param-steer.trim", "0")
    });
    assert!(has_tag(&rule, "hata-steer.trim"), "alanın altında hata yok");
    assert!(has_tag(&rule, "tekrar-dene"), "Tekrar dene düğmesi yok");
    assert_eq!(dev.values().get(&TRIM_ID), Some(&0));
    assert!(!dev.requests().contains(&Request::ParamSet(TRIM_ID, 20)));
}

fn cikista_kaydedilmemis_soru() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "cikis");
    open_settings(&rule, &dev);
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "cihazda 20", || {
        dev.values().get(&TRIM_ID) == Some(&20)
    });
    rule.on_node_with_tag("nav-durum").perform_click();
    wait(&rule, "Değişiklikleri at düğmesi", || {
        has_text(&rule, "Değişiklikleri at", false)
    });
    assert!(dev.config_mode(), "sorudan önce ayar modundan çıkıldı");
    assert!(!has_text(&rule, "yeniden başlatılır", true));
    rule.on_node_with_tag("cikis-at").perform_click();
    wait(&rule, "kayıtlı değer geri ve ayar modu kapalı", || {
        dev.values().get(&TRIM_ID) == Some(&0) && !dev.config_mode()
    });
    wait(&rule, "Durum sayfası", || {
        dev.send_status(&card_status(&dev));
        has_tag(&rule, "rozet-armed")
    });
}

/// Kayıtlı değerler bilinmiyorsa (ilk STATUS'ta kaydedilmemiş bayrağı vardı) "Değişiklikleri
/// at" kartı yeniden başlatır: çıkış sorusu bunu söyler.
fn cikista_kayitli_bilinmiyorsa_yeniden_baslatma_soylenir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "cikis-bilinmiyor");
    wait_connected(&rule);
    wait(&rule, "ilk STATUS (kaydedilmemiş) işlendi", || {
        dev.send_status(&status(32));
        tag_has_text(&rule, "rozet-armed", "Armed değil")
    });
    rule.on_node_with_tag("nav-ayarlar").perform_click();
    wait(&rule, "param-steer.trim", || {
        has_tag(&rule, "param-steer.trim")
    });
    rule.on_node_with_tag("nav-durum").perform_click();
    wait(&rule, "çıkış sorusu", || has_tag(&rule, "cikis-at"));
    assert!(
        exists(
            &rule,
            has_test_tag("cikis-metni").and(test::has_text("yeniden başlatılır", true, false))
        ),
        "çıkış sorusu yeniden başlatmayı söylemiyor"
    );
    rule.on_node_with_tag("cikis-vazgec").perform_click();
}

fn kaydet_bayragi_temizler() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "kaydet");
    open_settings(&rule, &dev);
    type_value(&rule, "param-steer.trim", "20");
    // Ayar bandı da görünene kadar: bant çıkınca sayfa kayar, tıklama ıskalamasın.
    wait(&rule, "kaydedilmemiş uyarısı ve ayar bandı", || {
        dev.send_status(&card_status(&dev));
        dev.unsaved() && has_tag(&rule, "kaydedilmemis-uyari") && has_tag(&rule, "ayar-bandi")
    });
    rule.on_node_with_tag("kaydet").perform_click();
    wait(&rule, "kartta kaydedildi", || !dev.unsaved());
    wait(&rule, "uyarı kalktı", || {
        dev.send_status(&card_status(&dev));
        !has_tag(&rule, "kaydedilmemis-uyari")
    });
    assert_eq!(dev.values().get(&TRIM_ID), Some(&20));
}

/// Çıkış sorusunda "Vazgeç" sayfada bırakır; "Kaydet" kaydeder, ayar modundan çıkar ve gider.
fn cikista_vazgec_ve_kaydet() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "cikis-kaydet");
    open_settings(&rule, &dev);
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "cihazda 20", || {
        dev.values().get(&TRIM_ID) == Some(&20)
    });
    rule.on_node_with_tag("nav-durum").perform_click();
    wait(&rule, "soru", || has_tag(&rule, "cikis-vazgec"));
    rule.on_node_with_tag("cikis-vazgec").perform_click();
    wait(&rule, "soru kapandı", || !has_tag(&rule, "cikis-vazgec"));
    assert!(
        has_tag(&rule, "param-steer.trim"),
        "Vazgeç sayfadan çıkardı"
    );
    assert!(dev.config_mode());
    rule.on_node_with_tag("nav-durum").perform_click();
    wait(&rule, "soru yine", || has_tag(&rule, "cikis-kaydet"));
    rule.on_node_with_tag("cikis-kaydet").perform_click();
    wait(&rule, "kaydedildi ve ayar modu kapalı", || {
        !dev.unsaved() && !dev.config_mode()
    });
    wait(&rule, "Durum sayfası", || {
        dev.send_status(&card_status(&dev));
        has_tag(&rule, "rozet-armed")
    });
    assert_eq!(dev.values().get(&TRIM_ID), Some(&20));
}

/// ARMED ile reddedilen değer, araç durunca "Tekrar dene" ile gönderilir.
fn tekrar_dene_gonderir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "tekrar");
    open_settings(&rule, &dev);
    dev.set_armed(true);
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "uyarı bandı", || has_tag(&rule, "armed-bandi"));
    dev.set_armed(false);
    rule.on_node_with_tag("tekrar-dene").perform_click();
    wait(&rule, "cihazda 20", || {
        dev.values().get(&TRIM_ID) == Some(&20)
    });
    wait(&rule, "bant kalktı", || !has_tag(&rule, "armed-bandi"));
    wait(&rule, "alan hatası silindi", || {
        !has_tag(&rule, "hata-steer.trim")
    });
}

/// Renk seçici açılıp "Vazgeç"le kapanınca karta hiçbir şey gitmez.
fn renk_vazgec_gondermez() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "renk-vazgec");
    open_settings(&rule, &dev);
    let before = dev.requests().len();
    rule.on_node_with_tag("renk-sec-led.color.white")
        .perform_scroll_to()
        .perform_click();
    wait(&rule, "renk diyaloğu", || has_tag(&rule, "renk-vazgec"));
    rule.on_node_with_tag("renk-vazgec").perform_click();
    wait(&rule, "diyalog kapandı", || !has_tag(&rule, "renk-vazgec"));
    std::thread::sleep(std::time::Duration::from_millis(300));
    rule.wait_for_idle();
    let after = dev.requests()[before..].to_vec();
    assert!(
        !after
            .iter()
            .any(|r| matches!(r, Request::ParamSet(72, _) | Request::ConfigEnter)),
        "{after:?}"
    );
    assert!(!dev.unsaved());
    assert!(!has_tag(&rule, "kaydedilmemis-uyari"));
}

/// Onayı henüz gelmemiş değişiklik varken çıkış da sorulur.
fn onaysiz_degisiklikte_soru() {
    let dev = device();
    let slow = Arc::new(AtomicBool::new(false));
    let handle = Arc::new(Manager::start(SlowSource {
        dev: dev.clone(),
        slow: slow.clone(),
    }));
    let dir = temp_dir("onaysiz");
    let config = AppConfig {
        profile_dir: dir.join("profiller"),
        settings_path: dir.join("ayarlar.json"),
    };
    let h = handle.clone();
    let rule = KompozTestRule::with_viewport(
        kompozable_lambda!(move || AppContent(h.clone(), config.clone())),
        IntSize::new(1100, 800),
    );
    open_settings(&rule, &dev);
    slow.store(true, Ordering::SeqCst);
    type_value(&rule, "param-steer.trim", "20");
    rule.on_node_with_tag("nav-durum").perform_click();
    let asked = has_tag(&rule, "cikis-vazgec");
    slow.store(false, Ordering::SeqCst);
    assert!(asked, "onay gelmeden çıkışta soru sorulmadı");
    wait(&rule, "cihazda 20", || {
        dev.values().get(&TRIM_ID) == Some(&20)
    });
}

/// Yazarken ara değerler gönderilmez ve hata gösterilmez; Enter'da son değer gider.
fn sayi_kutusu_onayda_gonderir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "onayda");
    open_settings(&rule, &dev);
    for t in ["-", "-3", "-30", "-300"] {
        rule.on_node_with_tag("param-steer.trim")
            .perform_text_replacement(t);
        assert!(!has_tag(&rule, "hata-steer.trim"), "yazarken hata: {t}");
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    rule.wait_for_idle();
    assert!(
        !dev.requests()
            .iter()
            .any(|r| matches!(r, Request::ParamSet(TRIM_ID, _))),
        "onaysız gönderildi: {:?}",
        dev.requests()
    );
    rule.on_node_with_tag("param-steer.trim")
        .perform_ime_action();
    wait(&rule, "cihazda -300", || {
        dev.values().get(&TRIM_ID) == Some(&-300)
    });
    let sets: Vec<Request> = dev
        .requests()
        .into_iter()
        .filter(|r| matches!(r, Request::ParamSet(TRIM_ID, _)))
        .collect();
    assert_eq!(sets, [Request::ParamSet(TRIM_ID, -300)]);
    // Geçersiz metin onayda hata verir, gönderilmez.
    type_value(&rule, "param-steer.trim", "abc");
    wait(&rule, "hata", || has_tag(&rule, "hata-steer.trim"));
}

/// Başka alana geçince (odak kaybı) yazılan değer gönderilir.
fn odak_kaybinda_gonderir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "odak");
    open_settings(&rule, &dev);
    rule.on_node_with_tag("param-steer.trim").perform_click();
    rule.on_node_with_tag("param-steer.trim")
        .perform_text_replacement("15");
    assert_eq!(dev.values().get(&TRIM_ID), Some(&0));
    rule.on_node_with_tag("param-steer.min").perform_click();
    wait(&rule, "cihazda 15", || {
        dev.values().get(&TRIM_ID) == Some(&15)
    });
}

/// ARMED bandı varken üst çubuğun düğmeleri kapalı.
fn armed_iken_ust_dugmeler_kapali() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "armed-dugme");
    open_settings(&rule, &dev);
    rule.on_node_with_tag("kaydet").assert_is_enabled();
    dev.set_armed(true);
    type_value(&rule, "param-steer.trim", "20");
    wait(&rule, "uyarı bandı", || has_tag(&rule, "armed-bandi"));
    for tag in ["kaydet", "geri-al", "varsayilanlar"] {
        rule.on_node_with_tag(tag).assert_is_not_enabled();
    }
}

// ---- Profiller ve Firmware

/// Dosya diyaloğunu hep `path` ile yanıtlayan sahte (KompozR v0.4.0: `set_file_dialogs`).
struct ChosenFile {
    path: String,
    asked: RefCell<Vec<FileDialogRequest>>,
}

impl FileDialogs for ChosenFile {
    fn show(&self, _: &dyn PlatformCallbacks, request: &FileDialogRequest, done: FileDialogDone) {
        self.asked.borrow_mut().push(request.clone());
        done(FileDialogResult::chosen(vec![self.path.clone()]));
    }
}

/// Bu iş parçacığının dosya diyaloğu `path`'i seçer; dönen değer bırakılınca diyalog kalkar.
struct DialogGuard;

impl Drop for DialogGuard {
    fn drop(&mut self) {
        set_file_dialogs(None);
    }
}

fn choose_file(path: &Path) -> DialogGuard {
    set_file_dialogs(Some(Rc::new(ChosenFile {
        path: path.to_string_lossy().into_owned(),
        asked: RefCell::default(),
    })));
    DialogGuard
}

/// Geçerli bir tek bloklu UF2.
fn write_uf2(path: &Path) {
    let mut b = vec![0u8; 512];
    b[0..4].copy_from_slice(&0x0A32_4655u32.to_le_bytes());
    b[4..8].copy_from_slice(&0x9E5D_5157u32.to_le_bytes());
    b[8..12].copy_from_slice(&0x0000_2000u32.to_le_bytes());
    b[28..32].copy_from_slice(&0xE48B_FF59u32.to_le_bytes());
    b[508..512].copy_from_slice(&0x0AB1_6F30u32.to_le_bytes());
    std::fs::write(path, b).unwrap();
}

/// Sürücü hazır, kopyalama `gate` açılana kadar bekler, kart sonra geri gelir.
fn fake_flash_env(dev: &FakeDevice, gate: Arc<AtomicBool>) -> FlashEnv {
    let d = dev.clone();
    FlashEnv {
        find_boot_drive: Box::new(|| Some(PathBuf::from("/mnt/RP2350"))),
        wait_for_boot_drive: Box::new(|_| None),
        find_ports: Box::new(|| vec![PORT.to_string()]),
        open_link: Box::new(move |_| Link::with_transport(d.transport())),
        trigger_1200_baud: Box::new(|_| Ok(())),
        copy_uf2: Box::new(move |_, _| {
            while !gate.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Ok(())
        }),
        sync: Box::new(|| {}),
        sleep: Box::new(|_| {}),
    }
}

/// Sürücü yok: BOOTSEL karta protokolle istenir (armed ise kart reddeder).
fn protocol_flash_env(dev: &FakeDevice) -> FlashEnv {
    let d = dev.clone();
    FlashEnv {
        find_boot_drive: Box::new(|| None),
        wait_for_boot_drive: Box::new(|_| None),
        find_ports: Box::new(|| vec![PORT.to_string()]),
        open_link: Box::new(move |_| Link::with_transport(d.transport())),
        trigger_1200_baud: Box::new(|_| Ok(())),
        copy_uf2: Box::new(|_, _| Ok(())),
        sync: Box::new(|| {}),
        sleep: Box::new(|_| {}),
    }
}

/// `rule_for`, güncelleme dünyası ve (verilirse) pencere kapatma isteğiyle.
fn rule_with_flash(
    dev: FakeDevice,
    name: &str,
    env: FlashEnv,
    close: Option<CloseRequest>,
) -> (KompozTestRule, Arc<ManagerHandle>, PathBuf) {
    let handle = Arc::new(Manager::start_with_flash_env(
        FakeSource { dev: Some(dev) },
        env,
    ));
    let dir = temp_dir(name);
    let config = AppConfig {
        profile_dir: dir.join("profiller"),
        settings_path: dir.join("ayarlar.json"),
    };
    let h = handle.clone();
    let rule = KompozTestRule::with_viewport(
        kompozable_lambda!(move || AppWindowContent(h.clone(), config.clone(), close.clone())),
        IntSize::new(1100, 800),
    );
    (rule, handle, dir)
}

/// Profil klasörüne `steer.trim = 30` olan "Test" profili yazar.
fn write_test_profile(name: &str) {
    let dir = temp_dir_path(name).join("profiller");
    std::fs::create_dir_all(&dir).unwrap();
    let json = r##"{
  "surum": 1,
  "ad": "Test",
  "olusturma": "2026-12-25T10:00:00Z",
  "firmware": "0.2.1",
  "parametreler": {
    "steer.trim": {"deger": 30, "tip": "i16", "min": -500, "max": 500, "varsayilan": 0}
  }
}"##;
    std::fs::write(dir.join("Test.json"), json).unwrap();
}

fn open_profiles(rule: &KompozTestRule) {
    wait_connected(rule);
    rule.on_node_with_tag("nav-profiller").perform_click();
}

fn karttan_profil_olustur() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev), "profil-olustur");
    open_profiles(&rule);
    rule.on_node_with_text("Karttan oluştur").perform_click();
    wait(&rule, "ad diyaloğu", || has_tag(&rule, "profil-adi"));
    rule.on_node_with_tag("profil-adi")
        .perform_text_replacement("Saha");
    rule.on_node_with_tag("ad-onayla").perform_click();
    let file = temp_dir_path("profil-olustur")
        .join("profiller")
        .join("Saha.json");
    wait(&rule, "Saha.json ve listede profil-Saha", || {
        file.exists() && has_tag(&rule, "profil-Saha")
    });
    let p: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(p["ad"], "Saha");
    assert_eq!(p["parametreler"]["steer.trim"]["deger"], 0);
    // Kartla aynı.
    assert!(has_text(&rule, "karttakiyle aynı", true));
}

fn profil_farki_gosterilir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "profil-fark");
    // `rule_for` klasörü boşaltır; sayfa açılınca okunur.
    write_test_profile("profil-fark");
    open_profiles(&rule);
    wait(&rule, "profil-Test", || has_tag(&rule, "profil-Test"));
    wait(&rule, "1 fark", || has_text(&rule, "1 fark", true));
    rule.on_node_with_tag("uygula-Test").perform_click();
    wait(&rule, "fark satırı 0 → 30", || {
        exists(
            &rule,
            has_test_tag("fark-satiri-steer.trim")
                .and(has_any_descendant(has_text_exactly(&["0 → 30"], false))),
        )
    });
    assert_eq!(dev.values().get(&TRIM_ID), Some(&0), "onaysız uygulandı");
}

fn profil_uygula_kaydeder() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "profil-uygula");
    // `rule_for` klasörü boşaltır; sayfa açılınca okunur.
    write_test_profile("profil-uygula");
    open_profiles(&rule);
    wait(&rule, "profil-Test", || has_tag(&rule, "profil-Test"));
    rule.on_node_with_tag("uygula-Test").perform_click();
    wait(&rule, "fark diyaloğu", || has_tag(&rule, "uygula-onayla"));
    rule.on_node_with_tag("uygula-onayla").perform_click();
    wait(&rule, "cihazda 30, kayıtlı, ayar modu kapalı", || {
        dev.values().get(&TRIM_ID) == Some(&30) && !dev.unsaved() && !dev.config_mode()
    });
    wait(&rule, "bildirim", || has_tag(&rule, "profil-mesaji"));
    wait(&rule, "artık karttakiyle aynı", || {
        has_text(&rule, "karttakiyle aynı", true)
    });
}

/// Kartta olmayan parametre atlananlar listesinde, ARMED'de uygulama durumu temizlenir.
fn profil_atlananlar_ve_armed() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "profil-armed");
    let dir = temp_dir_path("profil-armed").join("profiller");
    std::fs::create_dir_all(&dir).unwrap();
    let json = r##"{"surum": 1, "ad": "Test", "olusturma": "2026-12-25T10:00:00Z",
      "firmware": "0.2.1", "parametreler": {
        "steer.trim": {"deger": 30, "tip": "i16", "min": -500, "max": 500, "varsayilan": 0},
        "yok.boyle": {"deger": 1, "tip": "u8", "min": 0, "max": 5, "varsayilan": 0}}}"##;
    std::fs::write(dir.join("Test.json"), json).unwrap();
    open_profiles(&rule);
    wait(&rule, "profil-Test", || has_tag(&rule, "profil-Test"));
    dev.set_armed(true);
    rule.on_node_with_tag("uygula-Test").perform_click();
    wait(&rule, "atlanan satırı", || {
        has_tag(&rule, "atlanan-yok.boyle")
    });
    rule.on_node_with_tag("uygula-onayla").perform_click();
    wait(&rule, "ARMED bildirimi", || {
        has_text(&rule, "Araç hareket halinde: gazı ortala", true)
    });
    // "Uygulanıyor" kalmadı: düğme yeniden açık.
    wait(&rule, "uygula düğmesi açık", || {
        exists(&rule, has_test_tag("uygula-Test").and(test::is_enabled()))
    });
    assert_eq!(dev.values().get(&TRIM_ID), Some(&0));
}

/// Uygulama sürerken kablo çekilir: "profil yarım kaldı" bildirimi kaybolmaz (yönetici
/// `NotFound`'u bildirimden önce yayınlar; kabuk kopmayı önce işleyebilir).
fn profil_uygularken_kopma_bildirimi() {
    let dev = device();
    let slow = Arc::new(AtomicBool::new(false));
    let handle = Arc::new(Manager::start(SlowSource {
        dev: dev.clone(),
        slow: slow.clone(),
    }));
    let dir = temp_dir("profil-kopma");
    write_test_profile("profil-kopma");
    let config = AppConfig {
        profile_dir: dir.join("profiller"),
        settings_path: dir.join("ayarlar.json"),
    };
    let h = handle.clone();
    let rule = KompozTestRule::with_viewport(
        kompozable_lambda!(move || AppContent(h.clone(), config.clone())),
        IntSize::new(1100, 800),
    );
    open_profiles(&rule);
    wait(&rule, "profil-Test", || has_tag(&rule, "profil-Test"));
    rule.on_node_with_tag("uygula-Test").perform_click();
    wait(&rule, "fark diyaloğu", || has_tag(&rule, "uygula-onayla"));
    // CONFIG_ENTER yazımı gecikir; bu sırada kablo çekilir.
    slow.store(true, Ordering::SeqCst);
    rule.on_node_with_tag("uygula-onayla").perform_click();
    dev.disconnect();
    wait(&rule, "kopma bildirimi", || {
        exists(
            &rule,
            has_test_tag("profil-mesaji").and(test::has_text(
                &pico_rc_app::conn::profile_lost(),
                false,
                false,
            )),
        )
    });
    slow.store(false, Ordering::SeqCst);
    assert_eq!(dev.values().get(&TRIM_ID), Some(&0));
}

fn gecersiz_uf2_reddedilir() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev), "uf2-bozuk");
    let bad = temp_dir_path("uf2-bozuk").join("bozuk.uf2");
    std::fs::write(&bad, b"bu bir uf2 degil").unwrap();
    let _g = choose_file(&bad);
    wait_connected(&rule);
    rule.on_node_with_tag("nav-firmware").perform_click();
    rule.on_node_with_tag("uf2-sec").perform_click();
    wait(&rule, "UF2 hatası", || has_tag(&rule, "uf2-hata"));
    assert!(has_text(&rule, "Geçersiz UF2 dosyası", true));
    rule.on_node_with_tag("guncelle").assert_is_not_enabled();
}

fn guncelleme_ilerlemesi() {
    let dev = device();
    let gate = Arc::new(AtomicBool::new(true));
    let (rule, _h, dir) =
        rule_with_flash(dev.clone(), "guncelle", fake_flash_env(&dev, gate), None);
    let uf2 = dir.join("fw.uf2");
    write_uf2(&uf2);
    let _g = choose_file(&uf2);
    wait_connected(&rule);
    // Karttaki sürüm.
    rule.on_node_with_tag("nav-firmware").perform_click();
    wait(&rule, "karttaki sürüm", || {
        has_tag(&rule, "karttaki-surum")
    });
    rule.on_node_with_tag("uf2-sec").perform_click();
    wait(&rule, "güncelle açık", || {
        exists(&rule, has_test_tag("guncelle").and(test::is_enabled()))
    });
    rule.on_node_with_tag("guncelle").perform_click();
    wait(&rule, "onay diyaloğu", || {
        has_text(
            &rule,
            "Kart yeniden başlayacak. Tekerlekler havada olsun.",
            false,
        )
    });
    assert!(!has_text(&rule, "Araç armed!", false));
    rule.on_node_with_tag("guncelle-onayla").perform_click();
    wait(&rule, "Kopyalanıyor ve Güncellendi: fw 0.2.1", || {
        has_text(&rule, "Kopyalanıyor", false) && has_text(&rule, "Güncellendi: fw 0.2.1", false)
    });
    wait_connected(&rule);
}

/// Güncelleme sürerken şerit ilerlemeyi gösterir; pencere kapatma sorulur.
fn guncellemede_serit_ve_kapatma() {
    let dev = device();
    let gate = Arc::new(AtomicBool::new(false));
    let exited = Rc::new(Cell::new(false));
    let asked = mutable_state_of(false);
    let close = CloseRequest {
        asked: asked.clone(),
        exit: {
            let e = exited.clone();
            Rc::new(move || e.set(true))
        },
    };
    let (rule, _h, dir) = rule_with_flash(
        dev.clone(),
        "guncelle-kapat",
        fake_flash_env(&dev, gate.clone()),
        Some(close),
    );
    let uf2 = dir.join("fw.uf2");
    write_uf2(&uf2);
    let _g = choose_file(&uf2);
    wait_connected(&rule);
    rule.on_node_with_tag("nav-firmware").perform_click();
    rule.on_node_with_tag("uf2-sec").perform_click();
    wait(&rule, "güncelle açık", || {
        exists(&rule, has_test_tag("guncelle").and(test::is_enabled()))
    });
    rule.on_node_with_tag("guncelle").perform_click();
    wait(&rule, "onay", || has_tag(&rule, "guncelle-onayla"));
    rule.on_node_with_tag("guncelle-onayla").perform_click();
    wait(&rule, "şeritte güncelleme", || {
        has_text(&rule, "Firmware güncelleniyor", true) && has_text(&rule, "Kopyalanıyor", true)
    });
    assert!(!has_text(&rule, "Kart bulunamadı", false));
    // Pencere kapatılmak istenir: sorulur, kapanmaz.
    asked.set(true);
    wait(&rule, "kapatma sorusu", || has_tag(&rule, "kapat-bekle"));
    assert!(!exited.get(), "güncelleme sürerken soru sorulmadan kapandı");
    rule.on_node_with_tag("kapat-bekle").perform_click();
    wait(&rule, "soru kapandı", || !has_tag(&rule, "kapat-bekle"));
    assert!(!exited.get());
    asked.set(true);
    wait(&rule, "kapatma sorusu yine", || {
        has_tag(&rule, "kapat-yine-de")
    });
    rule.on_node_with_tag("kapat-yine-de").perform_click();
    wait(&rule, "kapandı", || exited.get());
    gate.store(true, Ordering::SeqCst);
    wait(&rule, "Güncellendi", || {
        has_text(&rule, "Güncellendi: fw 0.2.1", false)
    });
}

/// Kart BOOTSEL'i ARMED ile reddeder: Firmware sayfasında hata metni.
fn guncelleme_armed_reddi() {
    let dev = device();
    let (rule, _h, dir) = rule_with_flash(
        dev.clone(),
        "guncelle-armed",
        protocol_flash_env(&dev),
        None,
    );
    let uf2 = dir.join("fw.uf2");
    write_uf2(&uf2);
    let _g = choose_file(&uf2);
    wait_connected(&rule);
    rule.on_node_with_tag("nav-firmware").perform_click();
    rule.on_node_with_tag("uf2-sec").perform_click();
    wait(&rule, "güncelle açık", || {
        exists(&rule, has_test_tag("guncelle").and(test::is_enabled()))
    });
    dev.set_armed(true);
    wait(&rule, "armed rozeti işlendi", || {
        dev.send_status(&status(1));
        rule.on_node_with_tag("guncelle").perform_click();
        let shown = has_text(&rule, "Araç armed!", false);
        if !shown && has_tag(&rule, "guncelle-vazgec") {
            rule.on_node_with_tag("guncelle-vazgec").perform_click();
        }
        shown
    });
    rule.on_node_with_tag("guncelle-onayla").perform_click();
    wait(&rule, "ret metni", || {
        exists(
            &rule,
            has_test_tag("guncelleme-hatasi").and(has_any_descendant(test::has_text(
                "Araç hareket halinde: gazı ortala",
                true,
                false,
            ))),
        )
    });
}

/// Kartsız düzenleme, yeniden adlandırma ve silme.
fn profil_duzenle_adlandir_sil() {
    let (rule, _h) = rule_for(None, "profil-duzenle");
    write_test_profile("profil-duzenle");
    let dir = temp_dir_path("profil-duzenle").join("profiller");
    rule.on_node_with_tag("nav-profiller").perform_click();
    wait(&rule, "profil-Test", || has_tag(&rule, "profil-Test"));
    rule.on_node_with_tag("uygula-Test").assert_is_not_enabled();
    rule.on_node_with_tag("duzenle-Test").perform_click();
    wait(&rule, "düzenleyici", || has_tag(&rule, "param-steer.trim"));
    type_value(&rule, "param-steer.trim", "45");
    rule.on_node_with_tag("profil-kaydet").perform_click();
    wait(&rule, "listeye dönüldü", || {
        has_tag(&rule, "profil-Test")
    });
    let p: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("Test.json")).unwrap()).unwrap();
    assert_eq!(p["parametreler"]["steer.trim"]["deger"], 45);
    rule.on_node_with_tag("adlandir-Test").perform_click();
    wait(&rule, "ad diyaloğu", || has_tag(&rule, "profil-adi"));
    rule.on_node_with_tag("profil-adi")
        .perform_text_replacement("Yeni");
    rule.on_node_with_tag("ad-onayla").perform_click();
    wait(&rule, "profil-Yeni", || has_tag(&rule, "profil-Yeni"));
    assert!(dir.join("Yeni.json").exists() && !dir.join("Test.json").exists());
    rule.on_node_with_tag("sil-Yeni").perform_click();
    wait(&rule, "silme onayı", || has_tag(&rule, "sil-onayla"));
    assert!(dir.join("Yeni.json").exists(), "onaysız silindi");
    rule.on_node_with_tag("sil-onayla").perform_click();
    wait(&rule, "silindi", || !has_tag(&rule, "profil-Yeni"));
    assert!(!dir.join("Yeni.json").exists());
}

/// Dışa aktarılan profil silinip içe aktarılınca geri gelir; aynı adla ikinci kez alınmaz.
fn profil_disa_ice_aktar() {
    let (rule, _h) = rule_for(None, "profil-aktar");
    write_test_profile("profil-aktar");
    let out = temp_dir_path("profil-aktar").join("disari.json");
    let _g = choose_file(&out);
    rule.on_node_with_tag("nav-profiller").perform_click();
    wait(&rule, "profil-Test", || has_tag(&rule, "profil-Test"));
    rule.on_node_with_tag("disa-aktar-Test").perform_click();
    wait(&rule, "dışa aktarıldı", || out.exists());
    rule.on_node_with_tag("ice-aktar").perform_click();
    wait(&rule, "aynı ad reddedildi", || {
        has_text(&rule, "\"Test\" adlı profil zaten var", true)
    });
    rule.on_node_with_tag("sil-Test").perform_click();
    wait(&rule, "silme onayı", || has_tag(&rule, "sil-onayla"));
    rule.on_node_with_tag("sil-onayla").perform_click();
    wait(&rule, "silindi", || !has_tag(&rule, "profil-Test"));
    rule.on_node_with_tag("ice-aktar").perform_click();
    wait(&rule, "içe aktarıldı", || has_tag(&rule, "profil-Test"));
}

/// Ortak parçalar: renkli karo değeri, iskelet karo "—", gösterge µs metni ya da "—".
fn parca_iskelet_ve_deger() {
    let rule = KompozTestRule::new(PartsProbe);
    assert!(tag_has_text(&rule, "t1", "OK"));
    assert!(tag_has_text(&rule, "t2", "—"));
    assert!(tag_has_text(&rule, "g1", "1500 µs"));
    assert!(tag_has_text(&rule, "g2", "—"));
}

fn durum_iskelet_kart_yokken() {
    let (rule, _h) = rule_for(None, "iskelet");
    wait(&rule, "durum-iskelet", || has_tag(&rule, "durum-iskelet"));
    assert!(tag_has_text(&rule, "baglan-bandi", "Kartı USB ile bağla"));
    rule.on_node_with_tag("kart-kanallar").assert_exists();
    rule.on_node_with_tag("gosterge-direksiyon").assert_exists();
}

fn durum_panosu_bagliyken() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "pano");
    wait_connected(&rule);
    wait(&rule, "pano", || {
        dev.send_status(&card_status(&dev));
        has_tag(&rule, "durum-panosu") && !has_tag(&rule, "durum-iskelet")
    });
    for t in [
        "kart-girisler",
        "kart-cikislar",
        "kart-arac",
        "kart-kanallar",
        "gosterge-gaz",
    ] {
        rule.on_node_with_tag(t).assert_exists();
    }
}

/// Çipin içindeki nokta birleştirilmiş ağaçta görünmez: birleştirilmemiş ağaçta aranır.
fn lit(rule: &KompozTestRule, ch: usize) -> bool {
    !rule
        .on_all_nodes_with(has_test_tag(&format!("kanal-{ch}-aktif")), true)
        .fetch_semantics_nodes()
        .is_empty()
}

/// Ayarlar'ın sağ üstündeki dil menüsü: İngilizce seçilince arayüz hemen İngilizce olur, seçim
/// ayar dosyasına yazılır, sayfa Ayarlar'da kalır; Türkçe'ye dönülebilir.
fn dil_menusu_ingilizce() {
    let (rule, _h) = rule_for(None, "dil");
    let path = temp_dir_path("dil").join("ayarlar.json");
    rule.on_node_with_tag("nav-ayarlar").perform_click();
    wait(&rule, "dil menüsü", || has_tag(&rule, "dil-menusu"));
    rule.on_node_with_tag("dil-menusu").perform_click();
    wait(&rule, "English seçeneği", || has_tag(&rule, "dil-en"));
    rule.on_node_with_tag("dil-en").perform_click();
    wait(&rule, "İngilizce gezinme", || has_text(&rule, "Settings", false));
    assert!(has_text(&rule, "Steering", false), "grup başlığı İngilizce değil");
    assert!(has_text(&rule, "Connect the board via USB", false), "bant İngilizce değil");
    assert!(has_tag(&rule, "grup-direksiyon"), "Ayarlar sayfasında kalmalı");
    assert_eq!(
        pico_rc_app::model::settings::load_lang(&path),
        Some(pico_rc_app::i18n::Lang::En)
    );
    rule.on_node_with_tag("dil-menusu").perform_click();
    wait(&rule, "Türkçe seçeneği", || has_tag(&rule, "dil-tr"));
    rule.on_node_with_tag("dil-tr").perform_click();
    wait(&rule, "Türkçe gezinme", || has_text(&rule, "Ayarlar", false));
    assert_eq!(
        pico_rc_app::model::settings::load_lang(&path),
        Some(pico_rc_app::i18n::Lang::Tr)
    );
}

/// Kart bağlı değilken Ayarlar, Durum gibi iskelet gösterir: bant, kanal şeridi, gruplar ve
/// alan adları; değer yok, düğmeler kapalı. Kart bağlanınca gerçek alanlar gelir.
fn ayarlar_cihaz_yokken_iskelet() {
    let (rule, _h) = rule_for(None, "ayar-iskelet");
    rule.on_node_with_tag("nav-ayarlar").perform_click();
    wait(&rule, "iskelet bandı", || has_tag(&rule, "baglan-bandi"));
    for t in ["kanal-karti-16", "grup-direksiyon", "grup-guvenlik", "grup-isiklar", "grup-koseled"] {
        assert!(has_tag(&rule, t), "{t} yok");
    }
    assert!(exists(
        &rule,
        has_test_tag("iskelet-ch.arm").and(has_any_ancestor(has_test_tag("grup-guvenlik")))
    ));
    assert!(!has_tag(&rule, "param-steer.trim"), "iskelette düzenlenebilir alan olmamalı");
    rule.on_node_with_tag("kaydet").assert_is_not_enabled();
}

/// Bağlanınca iskelet yerini kartın ayarlarına bırakır.
fn ayarlar_iskelet_baglaninca_gercek() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "ayar-iskelet-bag");
    open_settings(&rule, &dev);
    wait(&rule, "gerçek alan", || has_tag(&rule, "param-steer.trim"));
    assert!(!has_tag(&rule, "iskelet-steer.trim"));
    assert!(!has_tag(&rule, "baglan-bandi"));
}

/// Kanallar kartında değeri oynayan kanalın çipi yanar; sabit kanal yanmaz.
fn durum_oynayan_kanal_yanar() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "kanal-yanar");
    wait_connected(&rule);
    let base = card_status(&dev);
    let up = std::cell::Cell::new(false);
    wait(&rule, "K3 çipi yanar", || {
        up.set(!up.get());
        let mut s = base.clone();
        s.ch[2] = if up.get() { 1600 } else { 400 };
        dev.send_status(&s);
        lit(&rule, 3)
    });
    rule.on_node_with_tag("kanal-3").assert_exists();
    assert!(!lit(&rule, 10), "sabit kanal yandı");
}

/// Kart kopunca pano iskelete döner; gösterge eski değeri göstermez.
fn durum_kopmada_iskelete_doner() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "pano-kopma");
    wait_connected(&rule);
    wait(&rule, "gösterge değeri", || {
        dev.send_status(&card_status(&dev));
        tag_has_text(&rule, "gosterge-direksiyon", "1500 µs") && !has_tag(&rule, "durum-iskelet")
    });
    dev.disconnect();
    wait(&rule, "iskelet geri geldi", || {
        has_tag(&rule, "durum-iskelet") && tag_has_text(&rule, "gosterge-direksiyon", "—")
    });
    // Kart yeniden takılınca (kaynak her zaman bulur) pano yeni değerlerle döner.
    wait_connected(&rule);
    wait(&rule, "yeni değerli pano", || {
        let mut st = card_status(&dev);
        st.ch[0] = 1811;
        dev.send_status(&st);
        tag_has_text(&rule, "gosterge-direksiyon", "2000 µs")
            && !has_tag(&rule, "durum-iskelet")
            && !tag_has_text(&rule, "gosterge-direksiyon", "—")
    });
}

/// Durum rozetlerinden biri "Ayarlar" adını taşımaz: o ad gezinme öğesinindir.
fn durum_rozet_adi_gezinmeyle_cakismaz() {
    let dev = device();
    let (rule, _h) = rule_for(Some(dev.clone()), "rozet-ad");
    wait_connected(&rule);
    wait(&rule, "rozetler", || {
        dev.send_status(&card_status(&dev));
        has_tag(&rule, "rozet-varsayilan")
    });
    let n = rule
        .on_all_nodes_with(test::has_text("Ayarlar", false, false), false)
        .fetch_semantics_nodes()
        .len();
    assert!(n <= 1, "\"Ayarlar\" {n} düğümde (yalnız gezinme öğesi olmalı)");
}

/// Sol üst köşe (x, y) ve sağ kenar: başlık düğümünün sınırları.
fn title_bounds(rule: &KompozTestRule, tag: &str) -> (f32, f32, f32) {
    let r = rule
        .on_node_with_tag(tag)
        .fetch_semantics_node()
        .bounds_in_root();
    (r.left, r.top, r.right)
}

/// 900 dp altında orta sıra tek sütun: Araç, Çıkışlar'ın altında ve aynı soldan; üstüste binmez.
/// Geniş pencerede Araç sağ sütunda.
fn durum_dar_ve_genis_yerlesim() {
    let narrow = KompozTestRule::with_viewport(
        kompozable_lambda!(|| StatusPage(ConnState::NotFound, None)),
        IntSize::new(800, 800),
    );
    let (cx, cy, _) = title_bounds(&narrow, "kart-cikislar");
    let (ax, ay, ar) = title_bounds(&narrow, "kart-arac");
    assert!(ay > cy, "dar: Araç Çıkışlar'ın altında");
    assert!((ax - cx).abs() < 1.0, "dar: aynı sütun");
    assert!(ar <= 800.0, "dar: taşma yok");
    let wide = KompozTestRule::with_viewport(
        kompozable_lambda!(|| StatusPage(ConnState::NotFound, None)),
        IntSize::new(1100, 800),
    );
    let (gx, _, _) = title_bounds(&wide, "kart-girisler");
    let (ax, _, _) = title_bounds(&wide, "kart-arac");
    assert!(ax > gx + 300.0, "geniş: Araç sağ sütunda");
}

/// Profiller, Firmware ve Cihaz sayfaları kartlarla dizilir; Görünüm kartı anahtar ve renk
/// seçiciyi içerir.
fn sayfa_kartlari() {
    let (rule, _h) = rule_for(None, "sayfa-kartlari");
    rule.on_node_with_tag("nav-cihaz").perform_click();
    for t in ["kart-bilgi", "kart-eylemler", "kart-gorunum"] {
        wait(&rule, t, || has_tag(&rule, t));
    }
    for t in [
        "tema-anahtari",
        "renk-duvar",
        "renk-sistem",
        "renk-uygulama",
    ] {
        assert!(
            exists(
                &rule,
                has_test_tag(t).and(has_any_ancestor(has_test_tag("kart-gorunum")))
            ),
            "{t} kart-gorunum içinde değil"
        );
    }
    rule.on_node_with_tag("nav-firmware").perform_click();
    for t in ["kart-surum", "kart-guncelleme"] {
        wait(&rule, t, || has_tag(&rule, t));
    }
    for t in ["uf2-sec", "guncelle"] {
        assert!(
            exists(
                &rule,
                has_test_tag(t).and(has_any_ancestor(has_test_tag("kart-guncelleme")))
            ),
            "{t} kart-guncelleme içinde değil"
        );
    }
    assert!(exists(
        &rule,
        has_test_tag("karttaki-surum").and(has_any_ancestor(has_test_tag("kart-surum")))
    ));

    let dev = device();
    let (rule, _h) = rule_for(Some(dev), "sayfa-kartlari-profil");
    open_profiles(&rule);
    wait(&rule, "kart-profiller", || has_tag(&rule, "kart-profiller"));
    assert!(exists(
        &rule,
        has_test_tag("karttan-olustur").and(has_any_ancestor(has_test_tag("kart-profiller")))
    ));
}

fn main() {
    set_ui_thread();
    let tests: &[(&str, fn())] = &[
        ("sayfa_kartlari", sayfa_kartlari),
        ("parca_iskelet_ve_deger", parca_iskelet_ve_deger),
        ("durum_iskelet_kart_yokken", durum_iskelet_kart_yokken),
        ("durum_panosu_bagliyken", durum_panosu_bagliyken),
        ("durum_kopmada_iskelete_doner", durum_kopmada_iskelete_doner),
        ("durum_dar_ve_genis_yerlesim", durum_dar_ve_genis_yerlesim),
        ("durum_oynayan_kanal_yanar", durum_oynayan_kanal_yanar),
        (
            "durum_rozet_adi_gezinmeyle_cakismaz",
            durum_rozet_adi_gezinmeyle_cakismaz,
        ),
        ("serit_kart_yokken", serit_kart_yokken),
        ("serit_bagliyken_surum", serit_bagliyken_surum),
        ("rozet_armed_degisir", rozet_armed_degisir),
        ("ayar_bandi_config_bayraginda", ayar_bandi_config_bayraginda),
        (
            "uyumsuz_kartta_yalniz_firmware",
            uyumsuz_kartta_yalniz_firmware,
        ),
        ("tema_secimi_hatirlanir", tema_secimi_hatirlanir),
        ("renk_secimi_hatirlanir", renk_secimi_hatirlanir),
        (
            "renk_yok_notu_secimden_bagimsiz",
            renk_yok_notu_secimden_bagimsiz,
        ),
        (
            "cihaz_sayfasi_onayla_yeniden_baslatir",
            cihaz_sayfasi_onayla_yeniden_baslatir,
        ),
        ("cihaz_sayfasi_sbus_sayaclari", cihaz_sayfasi_sbus_sayaclari),
        ("alici_ve_pil_gorunur", alici_ve_pil_gorunur),
        (
            "cihaz_sayfasi_armed_reddi_gorunur",
            cihaz_sayfasi_armed_reddi_gorunur,
        ),
        ("gruplar_ve_diger", gruplar_ve_diger),
        ("ayar_gruplari_kartta", ayar_gruplari_kartta),
        ("kaydirici_set_gonderir", kaydirici_set_gonderir),
        ("armed_iken_alan_eski_degerde", armed_iken_alan_eski_degerde),
        ("ayarlarda_kanal_karti_yonle_yanar", ayarlarda_kanal_karti_yonle_yanar),
        ("ayarlar_cihaz_yokken_iskelet", ayarlar_cihaz_yokken_iskelet),
        ("dil_menusu_ingilizce", dil_menusu_ingilizce),
        ("ayarlar_iskelet_baglaninca_gercek", ayarlar_iskelet_baglaninca_gercek),
        ("cikista_kaydedilmemis_soru", cikista_kaydedilmemis_soru),
        (
            "cikista_kayitli_bilinmiyorsa_yeniden_baslatma_soylenir",
            cikista_kayitli_bilinmiyorsa_yeniden_baslatma_soylenir,
        ),
        ("kaydet_bayragi_temizler", kaydet_bayragi_temizler),
        ("cikista_vazgec_ve_kaydet", cikista_vazgec_ve_kaydet),
        ("tekrar_dene_gonderir", tekrar_dene_gonderir),
        ("renk_vazgec_gondermez", renk_vazgec_gondermez),
        ("onaysiz_degisiklikte_soru", onaysiz_degisiklikte_soru),
        ("sayi_kutusu_onayda_gonderir", sayi_kutusu_onayda_gonderir),
        ("odak_kaybinda_gonderir", odak_kaybinda_gonderir),
        (
            "armed_iken_ust_dugmeler_kapali",
            armed_iken_ust_dugmeler_kapali,
        ),
        ("karttan_profil_olustur", karttan_profil_olustur),
        ("profil_farki_gosterilir", profil_farki_gosterilir),
        ("profil_uygula_kaydeder", profil_uygula_kaydeder),
        ("profil_atlananlar_ve_armed", profil_atlananlar_ve_armed),
        (
            "profil_uygularken_kopma_bildirimi",
            profil_uygularken_kopma_bildirimi,
        ),
        ("gecersiz_uf2_reddedilir", gecersiz_uf2_reddedilir),
        ("guncelleme_ilerlemesi", guncelleme_ilerlemesi),
        (
            "guncellemede_serit_ve_kapatma",
            guncellemede_serit_ve_kapatma,
        ),
        ("guncelleme_armed_reddi", guncelleme_armed_reddi),
        ("profil_duzenle_adlandir_sil", profil_duzenle_adlandir_sil),
        ("profil_disa_ice_aktar", profil_disa_ice_aktar),
    ];
    let filters: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .collect();
    let mut failed = Vec::new();
    let mut ran = 0;
    for (name, test) in tests {
        if !filters.is_empty() && !filters.iter().any(|f| name.contains(f.as_str())) {
            continue;
        }
        ran += 1;
        if std::panic::catch_unwind(test).is_err() {
            println!("test {name} ... FAILED");
            failed.push(*name);
        } else {
            println!("test {name} ... ok");
        }
    }
    println!(
        "\ntest result: {}. {} passed; {} failed",
        if failed.is_empty() { "ok" } else { "FAILED" },
        ran - failed.len(),
        failed.len()
    );
    if !failed.is_empty() {
        std::process::exit(1);
    }
}
