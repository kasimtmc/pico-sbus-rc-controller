//! Kabuk: üstte bağlantı şeridi ve ayar bandı, solda gezinme, sağda seçili sayfa.

use super::device_page::{DevicePage, DeviceUi};
use super::firmware_page::{FirmwarePage, FlashUi};
use super::profiles_page::{ProfilesPage, ProfilesUi};
use super::settings_page::{needs_leave_question, Leave, LeaveDialog, SettingsPage, SettingsUi};
use super::status_page::StatusPage;
use super::theme::{self, Tone};
use super::{AppConfig, CloseRequest};
use crate::conn::{Command, ConnState, Event, ManagerHandle, Page};
use crate::i18n::LocalLang;
use crate::model::settings::ColorSource;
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
    color: ColorSource,
    on_color_change: impl Fn(ColorSource) + 'static,
    close: Option<CloseRequest>,
) {
    let state = handle.state.collect_as_state();
    let status = handle.status.collect_as_state();
    let selected = remember(mutable_state_of(Page::Status));
    let ui = remember(SettingsUi::new());
    let flash = remember(FlashUi::new());
    let profiles = remember(ProfilesUi::new());
    let device = remember(DeviceUi::new());
    let conn = state.get();
    let shown = shown_page(&conn, selected.get());
    let st = status.get();
    let config_mode = st.as_ref().is_some_and(|s| s.config_mode());
    let connected = matches!(conn, ConnState::Connected(_));
    let in_config = matches!(&conn, ConnState::Connected(c) if c.in_config);
    // Onayı bekleyen yerel değer de sayılır: onay gelince kartta kaydedilmemiş olur.
    let dirty = needs_leave_question(&conn, st.as_ref(), !ui.local.is_empty());

    // Çıkış sorusu bitince gidilecek yer: sayfa ya da pencereyi kapatmak.
    let go: Rc<dyn Fn(Leave)> = {
        let exit = close.as_ref().map(|c| c.exit.clone());
        let selected = selected.clone();
        Rc::new(move |t: Leave| match t {
            Leave::Page(p) => selected.set(p),
            Leave::Quit => {
                if let Some(e) = &exit {
                    e();
                }
            }
        })
    };

    // Sayfa değişince (ilk açılışta da) yöneticiye söylenir: Durum 20 Hz, diğerleri 10 Hz.
    // Ayarlar'a girerken o sayfanın geçici durumu (uyarı, mesaj, hata) temizlenir.
    let (h, u) = (handle.clone(), ui.clone());
    LaunchedEffect(shown, {
        h.send(Command::TelemetryFor(shown));
        if shown == Page::Settings {
            u.on_left();
        }
    });

    // Yöneticinin olayları: tek döngü, her sayfanın durumuna dağıtılır (sayfa seçili olmasa
    // da: güncelleme ve profil sonucu sayfadan çıkılınca da gelir).
    {
        let (u, f, p, d, h, go, events) = (
            ui.clone(),
            flash.clone(),
            profiles.clone(),
            device.clone(),
            handle.clone(),
            go.clone(),
            handle.events.clone(),
        );
        LaunchedEffect((), {
            while let Some(e) = events.receive().await {
                // Ayarlar'ın tuttuğu durum sayfaya girerken sıfırlanır (başka sayfadaki
                // işlerin uyarısı orada kalmasın).
                u.on_event(&e);
                f.on_event(&e);
                p.on_event(&e, &h);
                d.on_event(&e);
                if matches!(e, Event::Saved) {
                    if let Some(t) = u.pending_leave.get() {
                        u.pending_leave.set(None);
                        h.send(Command::LeaveSettings);
                        u.on_left();
                        go(t);
                    }
                }
            }
        });
    }

    // Bağlantı koptuysa yarım düzenlemeler bırakılır (kart yeniden okununca ondan gelir).
    {
        let (u, p, d) = (ui.clone(), profiles.clone(), device.clone());
        LaunchedEffect(connected, {
            if !connected {
                u.clear_edits();
                u.pending_leave.set(None);
                p.on_lost();
                d.on_lost();
            }
        });
    }

    // Pencere kapatılmak istendi: firmware güncellemesi sürüyorsa sorulur (kopyalama kesilirse
    // kart BOOTSEL'de yarım kalır); Ayarlar'da (ya da ayar modunda) kaydedilmemiş değişiklik
    // varsa sorulur; yoksa kapanır (yönetici kapanırken CONFIG_EXIT gider).
    let flashing = flash.running.get() || handle.is_flashing();
    if let Some(cr) = close.clone() {
        let asked = cr.asked.get();
        let (u, f) = (ui.clone(), flash.clone());
        LaunchedEffect(asked, {
            if asked {
                cr.asked.set(false);
                if flashing {
                    f.close_ask.set(true);
                } else if dirty && (shown == Page::Settings || in_config) {
                    if shown != Page::Settings {
                        selected.set(Page::Settings);
                    }
                    u.leave.set(Some(Leave::Quit));
                } else {
                    (cr.exit)();
                }
            }
        });
    }

    // Dil değişince görünen kısım yeniden kurulur (koddan okunan metinler de yeni dilde gelsin);
    // sayfa seçimi, sayfaların durumu ve olay döngüsü yukarıda kalır, korunur.
    let lang = LocalLang.current().lang;
    key(&lang.code(), || Column(
        modifier = Modifier.fill_max_size(),
        content = {
            ConnStrip(conn.clone(), flash.current());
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
                                let (h, u) = (handle.clone(), ui.clone());
                                NavigationRailItem(
                                    selected = shown == page,
                                    on_click = {
                                        if shown == Page::Settings && page != Page::Settings {
                                            if dirty {
                                                // Önce sorulur: Kaydet / Değişiklikleri at / Vazgeç.
                                                u.leave.set(Some(Leave::Page(page)));
                                                return;
                                            }
                                            h.send(Command::LeaveSettings);
                                            u.on_left();
                                        }
                                        selected.set(page);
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
                                Page::Settings => {
                                    SettingsPage(
                                        handle.clone(),
                                        conn.clone(),
                                        status.get(),
                                        ui.clone(),
                                    );
                                }
                                Page::Device => {
                                    DevicePage(
                                        handle.clone(),
                                        conn.clone(),
                                        status.get(),
                                        dark,
                                        on_dark_change.clone(),
                                        color,
                                        on_color_change.clone(),
                                        device.clone(),
                                    );
                                }
                                Page::Profiles => {
                                    ProfilesPage(
                                        handle.clone(),
                                        conn.clone(),
                                        config.profile_dir.clone(),
                                        profiles.clone(),
                                    );
                                }
                                Page::Firmware => {
                                    FirmwarePage(
                                        handle.clone(),
                                        conn.clone(),
                                        status.get(),
                                        flash.clone(),
                                    );
                                }
                            }
                        },
                    );
                },
            );
        },
    ));

    if let Some(target) = ui.leave.get() {
        // Kayıtlı değerler bilinmiyorsa "Değişiklikleri at" kartı yeniden başlatır.
        let reboots = matches!(&conn, ConnState::Connected(c) if !c.saved_known);
        LeaveDialog(target, ui.clone(), handle.clone(), go.clone(), reboots);
    }

    if flash.close_ask.get() {
        let exit = close.as_ref().map(|c| c.exit.clone());
        FlashCloseDialog(flash.clone(), exit);
    }
}

/// Güncelleme sürerken pencere kapatılmak istendi: "Bekle" / "Yine de kapat". Kapatılırsa
/// pencere kapanır, süreç güncellemenin bitmesini bekler (`wait_for_shutdown`).
#[kompozable]
fn FlashCloseDialog(flash: FlashUi, exit: Option<Rc<dyn Fn()>>) {
    let title = string_resource(Res::string::kapat_guncelleme_soru());
    let text = string_resource(Res::string::kapat_guncelleme_aciklama());
    let wait = string_resource(Res::string::kapat_bekle());
    let quit = string_resource(Res::string::kapat_yine_de());
    let (f1, f2, f3) = (flash.clone(), flash.clone(), flash.clone());
    AlertDialog(
        on_dismiss_request = { f1.close_ask.set(false) },
        confirm_button = {
            let f = f2.clone();
            TextButton(
                on_click = { f.close_ask.set(false) },
                modifier = Modifier.test_tag("kapat-bekle"),
                content = { Text(wait.clone()) },
            );
        },
        dismiss_button = Some(Rc::new(move || {
            let (f, exit, quit) = (f3.clone(), exit.clone(), quit.clone());
            TextButton(
                on_click = {
                    f.close_ask.set(false);
                    if let Some(e) = &exit {
                        e();
                    }
                },
                modifier = Modifier.test_tag("kapat-yine-de"),
                content = { Text(quit.clone()) },
            );
        })),
        title = Some(Rc::new(move || Text(title.clone()))),
        text = Some(Rc::new(move || Text(text.clone()))),
    );
}

/// Şeridin simgesi.
fn strip_icon(state: &ConnState) -> ImageVector {
    match state {
        ConnState::Connected(_) => Icons::Filled::CheckCircle(),
        ConnState::NotFound => Icons::Filled::UsbOff(),
        ConnState::Connecting(_) => Icons::Filled::Sync(),
        ConnState::NoPermission(_) => Icons::Filled::Block(),
        ConnState::Incompatible { .. } => Icons::Filled::Warning(),
    }
}

/// Simgenin yuvarlak zemin rengi.
fn strip_tone(state: &ConnState) -> Tone {
    match state {
        ConnState::Connected(_) => theme::ok(),
        ConnState::NotFound | ConnState::Connecting(_) => theme::neutral(),
        ConnState::NoPermission(_) | ConnState::Incompatible { .. } => theme::alarm(),
    }
}

/// Üstteki bağlantı şeridi (etiket `baglanti-seridi`): `surface_container` zemin, solda durum
/// simgesi. Durum rengi yalnız simgenin yuvarlak zemininde (temadan bağımsız ton: zemin–simge
/// kontrastı sabit); yazılar temanın `on_surface` renginde, böylece duvar kâğıdı hangi renkte
/// olursa olsun `surface_container` üzerinde okunur. Güncelleme sürerken (`flashing`: son adım)
/// bağlantı yerine ilerleme gösterilir: yönetici bu sırada bağlantıyı bırakmıştır.
#[kompozable]
fn ConnStrip(state: ConnState, flashing: Option<String>) {
    let (tone, icon) = if flashing.is_some() {
        (theme::warn(), Icons::Filled::SystemUpdateAlt())
    } else {
        (strip_tone(&state), strip_icon(&state))
    };
    Row(
        modifier = Modifier
            .fill_max_width()
            .background(MaterialTheme::color_scheme().surface_container)
            .padding_hv_with(16.dp(), 8.dp())
            .test_tag("baglanti-seridi"),
        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = {
            Box(
                modifier = Modifier
                    .background_with(tone.bg, RoundedCornerShape(16.dp()))
                    .padding(4.dp()),
                content = {
                    VectorIcon(icon.clone(), None, tint = tone.fg);
                },
            );
            if let Some(step) = flashing.clone() {
                StripMain(string_resource_formatted(
                    Res::string::serit_guncelleniyor(),
                    &[&step],
                ));
                StripNote(string_resource(Res::string::serit_guncelleniyor_ipucu()));
            } else {
                StripState(state.clone());
            }
        },
    );
}

/// Şeridin bağlantı durumu metinleri.
#[kompozable]
fn StripState(state: ConnState) {
    Row(
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = {
            match state.clone() {
                ConnState::NotFound => {
                    StripMain(string_resource(Res::string::serit_yok()));
                    StripNote(string_resource(Res::string::serit_yok_ipucu()));
                }
                ConnState::Connecting(port) => {
                    StripMain(string_resource(Res::string::serit_baglaniyor()));
                    StripNote(port);
                }
                ConnState::Connected(c) => {
                    StripMain(string_resource_formatted(
                        Res::string::serit_bagli(),
                        &[&c.info.fw_version],
                    ));
                    StripNote(string_resource_formatted(
                        Res::string::serit_port(),
                        &[&c.port],
                    ));
                    if c.others > 0 {
                        let n = c.others as i64;
                        StripNote(string_resource_formatted(Res::string::serit_diger(), &[&n]));
                    }
                }
                ConnState::NoPermission(port) => {
                    StripMain(string_resource(Res::string::serit_izin_yok()));
                    StripNote(format!("{port}: {}", permission_hint()));
                }
                ConnState::Incompatible { reason, .. } => {
                    StripMain(string_resource_formatted(
                        Res::string::serit_uyumsuz(),
                        &[&reason],
                    ));
                    StripNote(string_resource(Res::string::serit_uyumsuz_ipucu()));
                }
            }
        },
    );
}

#[kompozable]
fn StripMain(text: String) {
    Text(
        text,
        color = MaterialTheme::color_scheme().on_surface,
        style = MaterialTheme::typography().title_medium,
    );
}

#[kompozable]
fn StripNote(text: String) {
    Text(
        text,
        color = MaterialTheme::color_scheme().on_surface_variant,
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
