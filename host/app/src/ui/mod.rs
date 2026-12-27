//! KompozR arayüzü: kabuk (gezinme, bağlantı şeridi, ayar bandı), Durum ve Cihaz sayfaları.
//!
//! Kabuk metinleri `resources/values/strings.xml`'dedir (`Res::string::…`); kartla ilgili
//! hata ve durum metinleri `model::text` ve `model::catalog`'dadır.

mod car_view;
mod channels;
mod device_page;
mod firmware_page;
mod led_editor;
mod parts;
mod profiles_page;
mod settings_page;
mod shell;
mod status_page;
mod theme;
mod widgets;

pub use car_view::CarView;
pub use parts::PartsProbe;
#[doc(hidden)]
pub use status_page::StatusPage;
pub use status_page::sbus_to_us;

use crate::conn::{Command, Manager, ManagerHandle, SerialDevices};
use crate::i18n::{self, Lang, LangCtl, LocalLang};
use crate::model::profile::ProfileStore;
use crate::model::settings;
use crate::model::settings::ColorSource;
use crate::Res;
use kompoz::prelude::*;
use shell::Shell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use theme::AppTheme;

/// Uygulamanın dış ayarları.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    /// Profil dosyalarının klasörü.
    pub profile_dir: PathBuf,
    /// Uygulama ayarları (tema) dosyası.
    pub settings_path: PathBuf,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            profile_dir: ProfileStore::default_dir(),
            settings_path: settings::default_path(),
        }
    }
}

/// Pencerenin kapatılma isteği: `asked` kullanıcı pencereyi kapatmak isteyince true olur;
/// kabuk gerekiyorsa sorar (kaydedilmemiş değişiklik, süren firmware güncellemesi), sonra
/// `exit` ile uygulamayı bitirir.
#[derive(Clone)]
pub struct CloseRequest {
    pub asked: MutableState<bool>,
    pub exit: Rc<dyn Fn()>,
}

/// Uygulamanın kök bileşeni: gerçek seri portlarla bağlantı yöneticisini başlatır ve
/// pencereyi açar. Pencere kapatılmak istenince kabuk kaydedilmemiş değişikliği sorar.
#[kompozable]
pub fn App(app: ApplicationScope) {
    let owner = remember(Rc::new(OffUiThreadDrop::new(Manager::start(SerialDevices))));
    let asked = remember(mutable_state_of(false));
    let window = remember_window_state(size = DpSize(1100.dp(), 760.dp()));
    let close = CloseRequest {
        asked: asked.clone(),
        exit: Rc::new(move || app.exit_application()),
    };
    Window(
        on_close_request = { asked.set(true) },
        state = window,
        title = string_resource(Res::string::app_name()),
        content = move |_: &FrameWindowScope| {
            AppWindowContent(owner.handle(), AppConfig::default(), Some(close.clone()));
        },
    );
}

/// Yöneticinin verildiği gövde: testler sahte kaynak ve geçici profil klasörüyle kurar.
/// Pencere kapatma isteği yoktur.
#[kompozable]
pub fn AppContent(handle: Arc<ManagerHandle>, config: AppConfig) {
    AppWindowContent(handle, config, None);
}

/// [`AppContent`], pencerenin kapatma isteğiyle.
#[kompozable]
pub fn AppWindowContent(
    handle: Arc<ManagerHandle>,
    config: AppConfig,
    close: Option<CloseRequest>,
) {
    // Tema seçimi ayar dosyasından; yoksa (ya da bozuksa) sistemin teması.
    let system_dark = is_system_in_dark_theme();
    let saved = {
        let path = config.settings_path.clone();
        remember(settings::load_dark(&path))
    };
    let dark = remember(mutable_state_of(saved.unwrap_or(system_dark)));
    // Renk kaynağı da ayar dosyasından; yoksa duvar kağıdı.
    let source = {
        let path = config.settings_path.clone();
        remember(mutable_state_of(settings::load_color(&path)))
    };
    // Dil de ayar dosyasından; yoksa sistemin dili. Kaynak ortamı bu dille sağlanır.
    let lang = {
        let path = config.settings_path.clone();
        remember(mutable_state_of(
            settings::load_lang(&path).unwrap_or_else(i18n::system_lang),
        ))
    };
    let current = lang.get();
    i18n::set_current(current);
    let env = remember_keyed(current, move || {
        KompozEnvironment::new(move || {
            let mut e = kompoz::resources::default_remember_environment();
            e.language = LanguageQualifier::new(current.code());
            e.region = RegionQualifier::new("");
            e
        })
    });
    let set_lang: Rc<dyn Fn(Lang)> = {
        let (l, path) = (lang.clone(), config.settings_path.clone());
        remember(move || {
            Rc::new(move |v: Lang| {
                i18n::set_current(v);
                l.set(v);
                if let Err(e) = settings::save_lang(&path, v) {
                    eprintln!("pico-rc: dil kaydedilemedi ({}): {e}", path.display());
                }
            }) as Rc<dyn Fn(Lang)>
        })
    };
    let ctl = LangCtl { lang: current, set: set_lang };
    KompozitionLocalProvider(
        &[LocalKompozEnvironment.provides(env), LocalLang.provides(ctl)],
        move || AppThemed(handle.clone(), config.clone(), close.clone(), dark.clone(), source.clone()),
    );
}

/// Temalı pencere içeriği: kabuk, tema ve renk seçimleriyle.
#[kompozable]
fn AppThemed(
    handle: Arc<ManagerHandle>,
    config: AppConfig,
    close: Option<CloseRequest>,
    dark: MutableState<bool>,
    source: MutableState<ColorSource>,
) {
    AppTheme(dark.get(), source.get(), move || {
        Surface(
            modifier = Modifier.fill_max_size(),
            content = {
                let (d, path) = (dark.clone(), config.settings_path.clone());
                let (src, src_path) = (source.clone(), config.settings_path.clone());
                Shell(
                    handle.clone(),
                    config.clone(),
                    dark.get(),
                    move |v: bool| {
                        d.set(v);
                        // Küçük bir dosya; yazılamazsa seçim yalnız bu oturumda kalır.
                        if let Err(e) = settings::save_dark(&path, v) {
                            eprintln!("pico-rc: tema kaydedilemedi ({}): {e}", path.display());
                        }
                    },
                    source.get(),
                    move |c: ColorSource| {
                        src.set(c);
                        if let Err(e) = settings::save_color(&src_path, c) {
                            eprintln!(
                                "pico-rc: renk kaynağı kaydedilemedi ({}): {e}",
                                src_path.display()
                            );
                        }
                    },
                    close.clone(),
                );
            },
        );
    });
}

/// Yöneticiyi UI iş parçacığında beklemeden bırakan sahip.
///
/// `ManagerHandle`'ın `Drop`'u iş parçacığını bekler (asılı bağlantıda 2–3 sn, güncelleme
/// sürerken ~60 sn). Pencere kapanınca kompozisyon bunu UI iş parçacığında bırakır: burada
/// yalnız `Quit` gönderilir, son `Arc` yardımcı bir `std::thread`'e taşınıp orada bırakılır.
/// `main` pencere kapandıktan sonra [`wait_for_shutdown`] ile bir süre bekler ki ayar
/// modundaysa `CONFIG_EXIT` gidebilsin; güncelleme sürüyorsa onun bitmesini bekler.
struct OffUiThreadDrop {
    handle: Option<Arc<ManagerHandle>>,
}

/// Kapanan yöneticinin iş parçacığı ve "güncelleme sürüyor" sayacı.
static SHUTDOWN: Mutex<Option<(JoinHandle<()>, Arc<AtomicUsize>)>> = Mutex::new(None);

/// Güncelleme sürerken kapanışta en çok bu kadar beklenir. `flash_firmware`'in kendi süre
/// sınırları (sürücü 15 sn, düğme 30 sn, kart 15 sn, artı kopyalama) bunun içinde kalır;
/// kopyalama yarıda kesilirse kart BOOTSEL'de yarım yazılmış kalır.
pub const FLASH_SHUTDOWN_WAIT: Duration = Duration::from_secs(120);

impl OffUiThreadDrop {
    fn new(h: ManagerHandle) -> Self {
        OffUiThreadDrop {
            handle: Some(Arc::new(h)),
        }
    }

    fn handle(&self) -> Arc<ManagerHandle> {
        self.handle.clone().expect("yönetici bırakılmış")
    }
}

impl Drop for OffUiThreadDrop {
    fn drop(&mut self) {
        if let Some(h) = self.handle.take() {
            release_off_thread(h);
        }
    }
}

/// `Quit`'i hemen gönderir, `h`'yi yardımcı iş parçacığında bırakır.
fn release_off_thread(h: Arc<ManagerHandle>) {
    let flashing = h.flashing_flag();
    h.send(Command::Quit);
    let spawned = std::thread::Builder::new()
        .name("pico-rc-shutdown".into())
        .spawn(move || {
            eprintln!("pico-rc: bağlantı yöneticisi kapatılıyor");
            drop(h);
            eprintln!("pico-rc: bağlantı yöneticisi kapandı");
        });
    if let Ok(t) = spawned {
        *SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some((t, flashing));
    }
}

/// Pencere kapandıktan sonra yöneticinin kapanmasını bekler: normalde en çok `limit`,
/// firmware güncellemesi sürüyorsa onun bitmesini (en çok [`FLASH_SHUTDOWN_WAIT`]) ve sonra
/// yine `limit`. Yönetici kapandıysa true. Süre dolarsa süreç yine de çıkabilir: kart ping
/// kesilince ayar modundan kendisi çıkar.
pub fn wait_for_shutdown(limit: Duration) -> bool {
    let t = SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some((t, flashing)) = t else {
        return true;
    };
    wait_thread(&t, &flashing, limit, FLASH_SHUTDOWN_WAIT) && {
        let _ = t.join();
        true
    }
}

/// `t` bitene kadar bekler: `limit` kadar, `flashing` açık kaldıkça (en çok `flash_cap`
/// toplam) süre uzar. Bittiyse true.
fn wait_thread(
    t: &JoinHandle<()>,
    flashing: &AtomicUsize,
    limit: Duration,
    flash_cap: Duration,
) -> bool {
    let start = Instant::now();
    let mut end = start + limit;
    let mut told = false;
    while !t.is_finished() {
        let now = Instant::now();
        if flashing.load(Ordering::SeqCst) > 0 {
            if !told {
                told = true;
                eprintln!("pico-rc: firmware güncellemesinin bitmesi bekleniyor");
            }
            end = end.max(now + limit);
        }
        if now >= end || now.duration_since(start) >= flash_cap {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kapatma sorusunun söylediği süre kapanışın beklediği üst sınırla aynı.
    #[test]
    fn kapatma_metni_bekleme_suresiyle_uyumlu() {
        let xml = include_str!("../../resources/values/strings.xml");
        let line = xml
            .lines()
            .find(|l| l.contains("name=\"kapat_guncelleme_aciklama\""))
            .unwrap();
        assert_eq!(FLASH_SHUTDOWN_WAIT, Duration::from_secs(120));
        assert!(line.contains("en çok iki dakika"), "{line}");
    }

    #[test]
    fn guncelleme_surerken_kapanis_bekler() {
        let flashing = Arc::new(AtomicUsize::new(1));
        let f = flashing.clone();
        // Güncelleme 300 ms sürer, iş parçacığı ondan 50 ms sonra biter.
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            f.store(0, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(50));
        });
        let limit = Duration::from_millis(100);
        assert!(wait_thread(&t, &flashing, limit, Duration::from_secs(5)));
        // Güncelleme yokken `limit` dolunca bırakılır.
        let idle = Arc::new(AtomicUsize::new(0));
        let slow = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(500)));
        assert!(!wait_thread(&slow, &idle, limit, Duration::from_secs(5)));
        // Güncelleme bitmese de üst sınırda bırakılır.
        let stuck = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(500)));
        let cap = Duration::from_millis(200);
        assert!(!wait_thread(&stuck, &AtomicUsize::new(1), limit, cap));
        let _ = (t.join(), slow.join(), stuck.join());
    }
}
