//! KompozR arayüzü: kabuk (gezinme, bağlantı şeridi, ayar bandı), Durum ve Cihaz sayfaları.
//!
//! Kabuk metinleri `resources/values/strings.xml`'dedir (`Res::string::…`); kartla ilgili
//! hata ve durum metinleri `model::text` ve `model::catalog`'dadır.

mod car_view;
mod device_page;
mod led_editor;
mod settings_page;
mod shell;
mod status_page;
mod theme;
mod widgets;

pub use car_view::CarView;
pub use status_page::sbus_to_us;

use crate::conn::{Command, Manager, ManagerHandle, SerialDevices};
use crate::model::profile::ProfileStore;
use crate::model::settings;
use crate::Res;
use kompoz::prelude::*;
use shell::Shell;
use std::path::PathBuf;
use std::rc::Rc;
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
/// kabuk gerekiyorsa sorar, sonra `exit` ile uygulamayı bitirir.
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
pub fn AppWindowContent(handle: Arc<ManagerHandle>, config: AppConfig, close: Option<CloseRequest>) {
    // Tema seçimi ayar dosyasından; yoksa (ya da bozuksa) sistemin teması.
    let system_dark = is_system_in_dark_theme();
    let saved = {
        let path = config.settings_path.clone();
        remember(settings::load_dark(&path))
    };
    let dark = remember(mutable_state_of(saved.unwrap_or(system_dark)));
    AppTheme(dark.get(), move || {
        Surface(
            modifier = Modifier.fill_max_size(),
            content = {
                let (d, path) = (dark.clone(), config.settings_path.clone());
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
/// modundaysa `CONFIG_EXIT` gidebilsin.
struct OffUiThreadDrop {
    handle: Option<Arc<ManagerHandle>>,
}

static SHUTDOWN: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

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
    h.send(Command::Quit);
    let spawned = std::thread::Builder::new()
        .name("pico-rc-shutdown".into())
        .spawn(move || {
            eprintln!("pico-rc: bağlantı yöneticisi kapatılıyor");
            drop(h);
            eprintln!("pico-rc: bağlantı yöneticisi kapandı");
        });
    if let Ok(t) = spawned {
        *SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(t);
    }
}

/// Pencere kapandıktan sonra yöneticinin kapanmasını en çok `limit` kadar bekler.
/// Yönetici kapandıysa true. Süre dolarsa süreç yine de çıkabilir: kart ping kesilince
/// ayar modundan kendisi çıkar.
pub fn wait_for_shutdown(limit: Duration) -> bool {
    let t = SHUTDOWN.lock().unwrap_or_else(|e| e.into_inner()).take();
    let Some(t) = t else {
        return true;
    };
    let end = Instant::now() + limit;
    while !t.is_finished() {
        if Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = t.join();
    true
}
