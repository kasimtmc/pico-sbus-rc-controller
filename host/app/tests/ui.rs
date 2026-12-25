//! Arayüz testleri: başsız `KompozTestRule`, sahte `DeviceSource` + `FakeDevice` üzerinde
//! gerçek bağlantı yöneticisiyle. Kompozisyon tek iş parçacıklıdır: `harness = false`,
//! testler `main` içinde sırayla, `set_ui_thread()` önce.

use kompoz::prelude::*;
use kompoz::runtime::set_ui_thread;
use kompoz::test::{self, has_test_tag, has_text_exactly, KompozTestRule};
use pico_rc_app::conn::{DeviceSource, Manager, ManagerHandle};
use pico_rc_app::ui::{AppConfig, AppContent};
use picolink::fake::FakeDevice;
use picolink::{Link, LinkState, ParamDesc, ParamType, Request, Status};
use std::path::PathBuf;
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
        (desc(30, ParamType::Bool, 0, 1, 1, "gimbal1.enabled"), 1),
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

fn main() {
    set_ui_thread();
    let tests: &[(&str, fn())] = &[
        ("serit_kart_yokken", serit_kart_yokken),
        ("serit_bagliyken_surum", serit_bagliyken_surum),
        ("rozet_armed_degisir", rozet_armed_degisir),
        ("ayar_bandi_config_bayraginda", ayar_bandi_config_bayraginda),
        (
            "uyumsuz_kartta_yalniz_firmware",
            uyumsuz_kartta_yalniz_firmware,
        ),
        ("tema_secimi_hatirlanir", tema_secimi_hatirlanir),
        (
            "cihaz_sayfasi_onayla_yeniden_baslatir",
            cihaz_sayfasi_onayla_yeniden_baslatir,
        ),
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
