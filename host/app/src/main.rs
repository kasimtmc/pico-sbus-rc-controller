//! `pico-rc`: Pico RC kumanda kartının masaüstü ayar ve durum uygulaması.

// Windows'ta yanında konsol penceresi açılmasın.
#![cfg_attr(windows, windows_subsystem = "windows")]

use kompoz::prelude::*;
use pico_rc_app::ui;
use std::process::ExitCode;
use std::time::Duration;

/// Pencere kapandıktan sonra bağlantı yöneticisinin kapanması (ayar modundaysa `CONFIG_EXIT`)
/// için en çok bu kadar beklenir; pencere bu sırada çoktan kapanmıştır.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

fn main() -> ExitCode {
    // `application`: pencerenin kapatma isteği uygulamaya gelir (kaydedilmemiş değişiklik sorusu).
    let code = App::new("Pico RC")
        .application(kompozable_lambda!(|app: &ApplicationScope| ui::App(app.clone())));
    ui::wait_for_shutdown(SHUTDOWN_WAIT);
    code
}
