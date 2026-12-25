//! Kabuk: üstte bağlantı şeridi ve ayar bandı, solda gezinme, sağda seçili sayfa.

use super::device_page::DevicePage;
use super::status_page::StatusPage;
use super::theme::{self, Tone};
use super::AppConfig;
use crate::conn::{Command, ConnState, ManagerHandle, Page};
use crate::model::text::permission_hint;
use crate::Res;
use kompoz::prelude::*;
use kompoz::Icons;
use std::rc::Rc;
use std::sync::Arc;

/// Gezinme öğeleri: sayfa, test etiketi, simge.
const PAGES: [(Page, &str); 5] = [
    (Page::Status, "nav-durum"),
    (Page::Settings, "nav-ayarlar"),
    (Page::Profiles, "nav-profiller"),
    (Page::Firmware, "nav-firmware"),
    (Page::Device, "nav-cihaz"),
];

/// Bağlantı durumunda bu sayfa açılabilir mi. Kart konuşmuyorsa yalnız Firmware.
pub fn page_enabled(state: &ConnState, page: Page) -> bool {
    !matches!(state, ConnState::Incompatible { .. }) || page == Page::Firmware
}

/// Gösterilecek sayfa: seçili sayfa açılamıyorsa Firmware.
pub fn shown_page(state: &ConnState, selected: Page) -> Page {
    if page_enabled(state, selected) {
        selected
    } else {
        Page::Firmware
    }
}

#[kompozable]
fn PageLabel(page: Page) {
    let text = match page {
        Page::Status => string_resource(Res::string::nav_durum()),
        Page::Settings => string_resource(Res::string::nav_ayarlar()),
        Page::Profiles => string_resource(Res::string::nav_profiller()),
        Page::Firmware => string_resource(Res::string::nav_firmware()),
        Page::Device => string_resource(Res::string::nav_cihaz()),
    };
    Text(text);
}

#[kompozable]
fn PageIcon(page: Page) {
    let icon = match page {
        Page::Status => Icons::Filled::Home(),
        Page::Settings => Icons::Filled::Settings(),
        Page::Profiles => Icons::Filled::Star(),
        Page::Firmware => Icons::Filled::Build(),
        Page::Device => Icons::Filled::Info(),
    };
    VectorIcon(icon, None);
}

#[kompozable]
pub fn Shell(
    handle: Arc<ManagerHandle>,
    config: AppConfig,
    dark: bool,
    on_dark_change: impl Fn(bool) + 'static,
) {
    let _ = &config;
    let state = handle.state.collect_as_state();
    let status = handle.status.collect_as_state();
    let mut selected = remember(mutable_state_of(Page::Status));
    let conn = state.get();
    let shown = shown_page(&conn, selected);
    let config_mode = status.get().is_some_and(|s| s.config_mode());

    // Sayfa değişince (ilk açılışta da) yöneticiye söylenir: Durum 20 Hz, diğerleri 10 Hz.
    let h = handle.clone();
    LaunchedEffect(shown, {
        h.send(Command::TelemetryFor(shown));
    });

    Column(
        modifier = Modifier.fill_max_size(),
        content = {
            ConnStrip(conn.clone());
            if config_mode {
                ConfigBand();
            }
            Row(
                modifier = Modifier.fill_max_width().weight(1.0),
                content = {
                    NavigationRail(
                        content = {
                            for (page, tag) in PAGES {
                                let enabled = page_enabled(&conn, page);
                                let h = handle.clone();
                                NavigationRailItem(
                                    selected = shown == page,
                                    on_click = {
                                        if shown == Page::Settings && page != Page::Settings {
                                            // Task 9: kaydedilmemiş değişiklik varsa önce sorulacak.
                                            h.send(Command::LeaveSettings);
                                        }
                                        selected = page;
                                    },
                                    icon = { PageIcon(page) },
                                    modifier = Modifier.test_tag(tag),
                                    enabled = enabled,
                                    label = Some(Rc::new(move || PageLabel(page))),
                                );
                            }
                        },
                    );
                    Box(
                        modifier = Modifier.weight(1.0).fill_max_height().padding(16.dp()),
                        content = {
                            match shown {
                                Page::Status => {
                                    StatusPage(conn.clone(), status.get());
                                }
                                Page::Device => {
                                    DevicePage(
                                        handle.clone(),
                                        conn.clone(),
                                        status.get(),
                                        dark,
                                        on_dark_change.clone(),
                                    );
                                }
                                _ => {
                                    Text(string_resource(Res::string::sayfa_hazir_degil()));
                                }
                            }
                        },
                    );
                },
            );
        },
    );
}

/// Şeridin rengi.
fn strip_tone(state: &ConnState) -> Tone {
    match state {
        ConnState::Connected(_) => theme::ok(),
        ConnState::NotFound | ConnState::Connecting(_) => theme::neutral(),
        ConnState::NoPermission(_) | ConnState::Incompatible { .. } => theme::alarm(),
    }
}

/// Üstteki bağlantı şeridi (etiket `baglanti-seridi`).
#[kompozable]
fn ConnStrip(state: ConnState) {
    let tone = strip_tone(&state);
    Row(
        modifier = Modifier
            .fill_max_width()
            .background(tone.bg)
            .padding_hv_with(16.dp(), 8.dp())
            .test_tag("baglanti-seridi"),
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = {
            match state.clone() {
                ConnState::NotFound => {
                    StripMain(string_resource(Res::string::serit_yok()), tone);
                    StripNote(string_resource(Res::string::serit_yok_ipucu()), tone);
                }
                ConnState::Connecting(port) => {
                    StripMain(string_resource(Res::string::serit_baglaniyor()), tone);
                    StripNote(port, tone);
                }
                ConnState::Connected(c) => {
                    StripMain(
                        string_resource_formatted(
                            Res::string::serit_bagli(),
                            &[&c.info.fw_version],
                        ),
                        tone,
                    );
                    StripNote(
                        string_resource_formatted(Res::string::serit_port(), &[&c.port]),
                        tone,
                    );
                    if c.others > 0 {
                        let n = c.others as i64;
                        StripNote(
                            string_resource_formatted(Res::string::serit_diger(), &[&n]),
                            tone,
                        );
                    }
                }
                ConnState::NoPermission(port) => {
                    StripMain(string_resource(Res::string::serit_izin_yok()), tone);
                    StripNote(format!("{port}: {}", permission_hint()), tone);
                }
                ConnState::Incompatible { reason, .. } => {
                    StripMain(
                        string_resource_formatted(Res::string::serit_uyumsuz(), &[&reason]),
                        tone,
                    );
                    StripNote(string_resource(Res::string::serit_uyumsuz_ipucu()), tone);
                }
            }
        },
    );
}

#[kompozable]
fn StripMain(text: String, tone: Tone) {
    Text(
        text,
        color = tone.fg,
        style = MaterialTheme::typography().title_medium,
    );
}

#[kompozable]
fn StripNote(text: String, tone: Tone) {
    Text(
        text,
        color = tone.fg,
        style = MaterialTheme::typography().body_small,
    );
}

/// Ayar modunda turuncu bant (etiket `ayar-bandi`).
#[kompozable]
fn ConfigBand() {
    let tone = theme::warn();
    Box(
        modifier = Modifier
            .fill_max_width()
            .background(tone.bg)
            .padding_hv_with(16.dp(), 6.dp())
            .test_tag("ayar-bandi"),
        content = {
            Text(
                string_resource(Res::string::ayar_bandi()),
                color = tone.fg,
                style = MaterialTheme::typography().title_small,
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uyumsuzda_yalniz_firmware() {
        let inc = ConnState::Incompatible {
            port: "p".into(),
            reason: "r".into(),
        };
        assert!(page_enabled(&inc, Page::Firmware));
        assert!(!page_enabled(&inc, Page::Settings));
        assert_eq!(shown_page(&inc, Page::Status), Page::Firmware);
        assert_eq!(shown_page(&ConnState::NotFound, Page::Device), Page::Device);
    }
}
