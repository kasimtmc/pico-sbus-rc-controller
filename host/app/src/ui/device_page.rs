//! Cihaz sayfası: kart bilgileri, yeniden başlatma / BOOTSEL (onaylı) ve tema anahtarı.

use crate::conn::{Command, ConnState, ManagerHandle};
use crate::Res;
use kompoz::prelude::*;
use picolink::Status;
use std::rc::Rc;
use std::sync::Arc;

/// Açık olan onay sorusu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    None,
    Reboot,
    Bootsel,
}

#[kompozable]
fn InfoRow(label: String, value: String) {
    Row(
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            Text(
                label,
                modifier = Modifier.width(220.dp()),
                style = MaterialTheme::typography().body_medium,
                color = MaterialTheme::color_scheme().on_surface_variant,
            );
            Text(value, style = MaterialTheme::typography().body_medium);
        },
    );
}

#[kompozable]
pub fn DevicePage(
    handle: Arc<ManagerHandle>,
    conn: ConnState,
    status: Option<Status>,
    dark: bool,
    on_dark_change: impl Fn(bool) + 'static,
) {
    let mut ask = remember(mutable_state_of(Ask::None));
    let connected = matches!(conn, ConnState::Connected(_));
    let none = string_resource(Res::string::deger_yok());
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size().vertical_scroll(&scroll),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            match conn.clone() {
                ConnState::Connected(c) => {
                    let reset = match c.info.reset_reason {
                        0 => string_resource(Res::string::acilis_normal()),
                        1 => string_resource(Res::string::acilis_watchdog()),
                        n => string_resource_formatted(
                            Res::string::acilis_bilinmeyen(),
                            &[&(n as i64)],
                        ),
                    };
                    InfoRow(
                        string_resource(Res::string::cihaz_kart()),
                        c.info.board.clone(),
                    );
                    InfoRow(string_resource(Res::string::cihaz_port()), c.port.clone());
                    InfoRow(
                        string_resource(Res::string::cihaz_firmware()),
                        c.info.fw_version.clone(),
                    );
                    InfoRow(
                        string_resource(Res::string::cihaz_protokol()),
                        format!("{}.{}", c.info.proto_major, c.info.proto_minor),
                    );
                    InfoRow(
                        string_resource(Res::string::cihaz_parametre()),
                        c.info.param_count.to_string(),
                    );
                    InfoRow(string_resource(Res::string::cihaz_acilis()), reset);
                    let (crc, lp) = match status.clone() {
                        Some(s) => (
                            s.rx_crc_errors.to_string(),
                            string_resource_formatted(
                                Res::string::mikrosaniye(),
                                &[&(s.loop_max_us as i64)],
                            ),
                        ),
                        None => (none.clone(), none.clone()),
                    };
                    InfoRow(string_resource(Res::string::cihaz_cerceve()), crc);
                    InfoRow(string_resource(Res::string::cihaz_dongu()), lp);
                }
                _ => {
                    Text(string_resource(Res::string::cihaz_bagli_degil()));
                }
            }
            Spacer(Modifier.height(8.dp()));
            Row(
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                content = {
                    OutlinedButton(
                        on_click = ask = Ask::Reboot,
                        enabled = connected,
                        modifier = Modifier.test_tag("yeniden-baslat"),
                        content = { Text(string_resource(Res::string::yeniden_baslat())) },
                    );
                    OutlinedButton(
                        on_click = ask = Ask::Bootsel,
                        enabled = connected,
                        modifier = Modifier.test_tag("bootsel"),
                        content = { Text(string_resource(Res::string::bootsel())) },
                    );
                },
            );
            Spacer(Modifier.height(8.dp()));
            Row(
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Text(string_resource(Res::string::koyu_tema()));
                    Switch(
                        dark,
                        Some(Rc::new({
                            let f = on_dark_change.clone();
                            move |v| f(v)
                        })),
                        modifier = Modifier.test_tag("tema-anahtari"),
                    );
                },
            );
        },
    );

    if ask != Ask::None {
        let (title, text, confirm, cmd) = if ask == Ask::Reboot {
            (
                string_resource(Res::string::yeniden_baslat_soru()),
                string_resource(Res::string::yeniden_baslat_aciklama()),
                string_resource(Res::string::yeniden_baslat()),
                Command::Reboot,
            )
        } else {
            (
                string_resource(Res::string::bootsel_soru()),
                string_resource(Res::string::bootsel_aciklama()),
                string_resource(Res::string::bootsel()),
                Command::Bootsel,
            )
        };
        let cancel = string_resource(Res::string::vazgec());
        let h = handle.clone();
        AlertDialog(
            on_dismiss_request = ask = Ask::None,
            confirm_button = {
                let (h, cmd) = (h.clone(), cmd.clone());
                TextButton(
                    on_click = {
                        h.send(cmd.clone());
                        ask = Ask::None;
                    },
                    modifier = Modifier.test_tag("onayla"),
                    content = { Text(confirm.clone()) },
                );
            },
            dismiss_button = Some(Rc::new(move || {
                let cancel = cancel.clone();
                TextButton(
                    on_click = ask = Ask::None,
                    content = { Text(cancel.clone()) },
                );
            })),
            title = Some(Rc::new(move || Text(title.clone()))),
            text = Some(Rc::new(move || Text(text.clone()))),
        );
    }
}
