//! Cihaz sayfası: kart bilgileri, yeniden başlatma / BOOTSEL (onaylı) ve tema anahtarı.
//!
//! Komutların sonucu ([`DeviceUi`]) kabukta tutulur: ret (ör. ARMED) kabuğun tek olay
//! döngüsünden gelir ve bu sayfada gösterilir.

use super::parts::SectionCard;
use crate::conn::{Command, ConnState, Event, ManagerHandle};
use crate::model::settings::ColorSource;
use crate::model::text::{batt_text, rx_text, temp_text};
use crate::Res;
use kompoz::prelude::*;
use kompoz::Icons;
use picolink::Status;
use std::rc::Rc;
use std::sync::Arc;

/// Cihaz sayfasının kabukta tutulan durumu.
#[derive(Clone)]
pub struct DeviceUi {
    /// Bu sayfadan `Reboot`/`Bootsel` gönderildi, sonucu bekleniyor (kart yeniden başlayınca
    /// bağlantı düşer: [`DeviceUi::on_lost`]).
    pending: MutableState<bool>,
    /// Kartın reddi ya da hata metni.
    pub note: MutableState<Option<String>>,
}

impl Default for DeviceUi {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceUi {
    pub fn new() -> Self {
        DeviceUi {
            pending: mutable_state_of(false),
            note: mutable_state_of(None),
        }
    }

    /// Bu sayfanın komutunu gönderir; eski metin silinir.
    pub fn send(&self, h: &ManagerHandle, cmd: Command) {
        self.note.set(None);
        self.pending.set(true);
        h.send(cmd);
    }

    /// Yöneticiden gelen olay: bekleyen komut reddedildiyse (ARMED'de `ConfigDenied`, başka
    /// hatada `Info`) metni tutulur. Başka sayfaların olaylarına dokunmaz.
    pub fn on_event(&self, e: &Event) {
        if let Event::ConfigDenied(t) | Event::Info(t) = e {
            if self.pending.get() {
                self.pending.set(false);
                self.note.set(Some(t.clone()));
            }
        }
    }

    /// Bağlantı düştü (yeniden başlatma başarılıysa da düşer): bekleyen komut kalmaz.
    pub fn on_lost(&self) {
        self.pending.set(false);
    }
}

/// Açık olan onay sorusu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    None,
    Reboot,
    Bootsel,
}

#[kompozable]
fn InfoRow(label: String, value: String) {
    InfoRowTagged(label, value, "");
}

/// `tag` boş değilse değer metnine test etiketi olarak verilir.
#[kompozable]
fn InfoRowTagged(label: String, value: String, tag: &'static str) {
    Row(
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            Text(
                label,
                modifier = Modifier.width(220.dp()),
                style = MaterialTheme::typography().body_medium,
                color = MaterialTheme::color_scheme().on_surface_variant,
            );
            let m = if tag.is_empty() { Modifier } else { Modifier.test_tag(tag) };
            Text(value, modifier = m, style = MaterialTheme::typography().body_medium);
        },
    );
}

/// Kart bilgisi satırları (kart yoksa "bağlı değil").
#[kompozable]
fn InfoRows(conn: ConnState, status: Option<Status>, none: String) {
    match conn {
        ConnState::Connected(c) => {
            let reset = match c.info.reset_reason {
                0 => string_resource(Res::string::acilis_normal()),
                1 => string_resource(Res::string::acilis_watchdog()),
                n => string_resource_formatted(Res::string::acilis_bilinmeyen(), &[&(n as i64)]),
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
            // SBUS tanı: sağlam bayt / hatalı bayt / geçerli paket (eski firmware göndermez)
            let sbus = match status.as_ref().and_then(|s| s.sbus) {
                Some(d) => format!("{} / {} / {}", d.bytes, d.errors, d.frames),
                None => none.clone(),
            };
            let rx = status.as_ref().and_then(|s| s.rx);
            let (crc, lp) = match status {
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
            InfoRowTagged(string_resource(Res::string::cihaz_sbus()), sbus, "sbus-sayac");
            InfoRowTagged(string_resource(Res::string::cihaz_alici()), rx_text(rx), "cihaz-alici");
            InfoRowTagged(string_resource(Res::string::cihaz_pil()), batt_text(rx), "cihaz-pil");
            InfoRowTagged(
                string_resource(Res::string::cihaz_sicaklik()),
                temp_text(rx),
                "cihaz-sicaklik",
            );
        }
        _ => {
            Text(string_resource(Res::string::cihaz_bagli_degil()));
        }
    }
}

#[kompozable]
pub fn DevicePage(
    handle: Arc<ManagerHandle>,
    conn: ConnState,
    status: Option<Status>,
    dark: bool,
    on_dark_change: impl Fn(bool) + 'static,
    color: ColorSource,
    on_color_change: impl Fn(ColorSource) + 'static,
    ui: DeviceUi,
) {
    let note = ui.note.get();
    let ask_state = remember(mutable_state_of(Ask::None));
    let ask = ask_state.get();
    let connected = matches!(conn, ConnState::Connected(_));
    let none = string_resource(Res::string::deger_yok());
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size().vertical_scroll(&scroll),
        vertical_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            let (c1, n1) = (conn.clone(), none.clone());
            let st = status.clone();
            Box(
                modifier = Modifier.fill_max_width().test_tag("kart-bilgi"),
                content = {
                    let (c1, n1, st) = (c1.clone(), n1.clone(), st.clone());
                    SectionCard(
                        string_resource(Res::string::kart_bilgi()),
                        Icons::Filled::DeveloperBoard(),
                        "kart-bilgi-baslik",
                        None,
                        move || InfoRows(c1.clone(), st.clone(), n1.clone()),
                    );
                },
            );
            let (a1, note1) = (ask_state.clone(), note.clone());
            Box(
                modifier = Modifier.fill_max_width().test_tag("kart-eylemler"),
                content = {
                    let (a1, note1) = (a1.clone(), note1.clone());
                    SectionCard(
                        string_resource(Res::string::kart_eylemler()),
                        Icons::Filled::PowerSettingsNew(),
                        "kart-eylemler-baslik",
                        None,
                        move || {
                            Row(
                                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                                content = {
                                    OutlinedButton(
                                        on_click = { a1.set(Ask::Reboot) },
                                        enabled = connected,
                                        modifier = Modifier.test_tag("yeniden-baslat"),
                                        content = {
                                            Text(string_resource(Res::string::yeniden_baslat()))
                                        },
                                    );
                                    OutlinedButton(
                                        on_click = { a1.set(Ask::Bootsel) },
                                        enabled = connected,
                                        modifier = Modifier.test_tag("bootsel"),
                                        content = { Text(string_resource(Res::string::bootsel())) },
                                    );
                                },
                            );
                            if let Some(t) = note1.clone() {
                                Text(
                                    t,
                                    color = MaterialTheme::color_scheme().error,
                                    style = MaterialTheme::typography().body_medium,
                                    modifier = Modifier.test_tag("cihaz-mesaji"),
                                );
                            }
                        },
                    );
                },
            );
            let (d, f, col, g) = (dark, on_dark_change.clone(), color, on_color_change.clone());
            Box(
                modifier = Modifier.fill_max_width().test_tag("kart-gorunum"),
                content = {
                    let (f, g) = (f.clone(), g.clone());
                    SectionCard(
                        string_resource(Res::string::kart_gorunum()),
                        Icons::Filled::Palette(),
                        "kart-gorunum-baslik",
                        None,
                        move || {
                            Row(
                                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                                vertical_alignment = Alignment::CenterVertically,
                                content = {
                                    Text(string_resource(Res::string::koyu_tema()));
                                    Switch(
                                        d,
                                        Some(Rc::new({
                                            let f = f.clone();
                                            move |v| f(v)
                                        })),
                                        modifier = Modifier.test_tag("tema-anahtari"),
                                    );
                                },
                            );
                            ColorSourcePicker(col, g.clone());
                        },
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
        let (h, u) = (handle.clone(), ui.clone());
        AlertDialog(
            on_dismiss_request = { ask_state.set(Ask::None) },
            confirm_button = {
                let (h, u, cmd) = (h.clone(), u.clone(), cmd.clone());
                TextButton(
                    on_click = {
                        u.send(&h, cmd.clone());
                        ask_state.set(Ask::None);
                    },
                    modifier = Modifier.test_tag("onayla"),
                    content = { Text(confirm.clone()) },
                );
            },
            dismiss_button = Some(Rc::new(move || {
                let cancel = cancel.clone();
                TextButton(
                    on_click = { ask_state.set(Ask::None) },
                    content = { Text(cancel.clone()) },
                );
            })),
            title = Some(Rc::new(move || Text(title.clone()))),
            text = Some(Rc::new(move || Text(text.clone()))),
        );
    }
}

/// "Görünüm" grubundaki renk kaynağı seçici: duvar kağıdı, sistem vurgusu, uygulama rengi.
/// Masaüstü paleti vermiyorsa o seçeneğin yanında not görünür (seçim yine de kaydedilir).
#[kompozable]
fn ColorSourcePicker(color: ColorSource, on_change: impl Fn(ColorSource) + 'static) {
    let missing = (
        !is_wallpaper_color_available(),
        !is_dynamic_color_available(),
    );
    let options = [
        (
            ColorSource::Wallpaper,
            Res::string::renk_duvar(),
            "renk-duvar",
        ),
        (
            ColorSource::System,
            Res::string::renk_sistem(),
            "renk-sistem",
        ),
        (
            ColorSource::App,
            Res::string::renk_uygulama(),
            "renk-uygulama",
        ),
    ];
    Text(
        string_resource(Res::string::renk_kaynagi()),
        style = MaterialTheme::typography().body_medium,
    );
    // Satır varsayılanı en küçük içsel genişlik: dar kalıp etiketleri sarar. Genişlik verilir,
    // üç parça eşit bölüşür (Compose'ta da fill_max_width/width verilir).
    SingleChoiceSegmentedButtonRow(
        modifier = Modifier.fill_max_width().width_in(max = 420.dp()),
        content = move |row| {
            for (i, (value, label, tag)) in options.iter().enumerate() {
                let (f, value, label) = (on_change.clone(), *value, label.clone());
                row.SegmentedButton(
                    color == value,
                    move || f(value),
                    named_args!(SegmentedButtonDefaults.item_shape(i as i32, 3)),
                    modifier = Modifier.test_tag(*tag),
                    label = move || Text(string_resource(label.clone())),
                );
            }
        },
    );
    let names: Vec<String> = missing_sources(!missing.0, !missing.1)
        .into_iter()
        .map(|c| {
            let label = match c {
                ColorSource::Wallpaper => Res::string::renk_duvar(),
                _ => Res::string::renk_sistem(),
            };
            string_resource(label)
        })
        .collect();
    if !names.is_empty() {
        Text(
            format!(
                "{}: {}",
                names.join(", "),
                string_resource(Res::string::renk_yok())
            ),
            color = MaterialTheme::color_scheme().on_surface_variant,
            style = MaterialTheme::typography().body_small,
            modifier = Modifier.test_tag("renk-yok"),
        );
    }
}

/// Bu masaüstünde paleti olmayan renk kaynakları (seçimden bağımsız).
fn missing_sources(wallpaper_ok: bool, dynamic_ok: bool) -> Vec<ColorSource> {
    let mut v = Vec::new();
    if !wallpaper_ok {
        v.push(ColorSource::Wallpaper);
    }
    if !dynamic_ok {
        v.push(ColorSource::System);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eksik_renk_kaynaklari() {
        assert!(missing_sources(true, true).is_empty());
        assert_eq!(missing_sources(false, true), vec![ColorSource::Wallpaper]);
        assert_eq!(missing_sources(true, false), vec![ColorSource::System]);
        assert_eq!(
            missing_sources(false, false),
            vec![ColorSource::Wallpaper, ColorSource::System]
        );
    }

    #[test]
    fn yalniz_bekleyen_komutun_reddi_tutulur() {
        let ui = DeviceUi::new();
        // Başka sayfanın reddi buraya düşmez.
        ui.on_event(&Event::ConfigDenied("x".into()));
        assert_eq!(ui.note.get(), None);
        ui.pending.set(true);
        ui.on_event(&Event::ConfigDenied(
            "Araç hareket halinde: gazı ortala".into(),
        ));
        assert_eq!(
            ui.note.get(),
            Some("Araç hareket halinde: gazı ortala".to_string())
        );
        assert!(!ui.pending.get());
        // Kart yeniden başladı: bekleyen kalmaz, sonraki bilgi buraya düşmez.
        ui.note.set(None);
        ui.pending.set(true);
        ui.on_lost();
        ui.on_event(&Event::Info("y".into()));
        assert_eq!(ui.note.get(), None);
    }
}
