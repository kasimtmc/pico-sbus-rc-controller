//! `pico-rc`: Pico RC kumanda kartının masaüstü ayar ve durum uygulaması.

use kompoz::prelude::*;
use pico_rc_app::ui;
use std::process::ExitCode;

fn main() -> ExitCode {
    App::new("Pico RC").size(1100.dp(), 760.dp()).run(ui::App)
}
