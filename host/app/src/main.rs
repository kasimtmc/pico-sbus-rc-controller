//! `pico-rc`: Pico RC kumanda kartının masaüstü ayar ve durum uygulaması.

use kompoz::prelude::*;
use pico_rc_app::ui;
use std::process::ExitCode;
use std::time::Duration;

/// Pencere kapandıktan sonra bağlantı yöneticisinin kapanması (ayar modundaysa `CONFIG_EXIT`)
/// için en çok bu kadar beklenir; pencere bu sırada çoktan kapanmıştır.
const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

fn main() -> ExitCode {
    let code = App::new("Pico RC").size(1100.dp(), 760.dp()).run(ui::App);
    ui::wait_for_shutdown(SHUTDOWN_WAIT);
    code
}
