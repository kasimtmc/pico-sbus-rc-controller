//! Firmware sayfası: karttaki sürüm, UF2 seçimi ve denetimi, onaylı güncelleme, ilerleme
//! listesi ve hata metni. Kart konuşmasa da (`Incompatible`) çalışır.
//!
//! Güncellemenin durumu ([`FlashUi`]) kabukta tutulur: olaylar kabuğun tek olay döngüsünden
//! gelir, şerit ve pencere kapatma sorusu da onu okur.

use super::parts::SectionCard;
use super::theme;
use crate::conn::{Command, ConnState, Event, FlashFail, ManagerHandle};
use crate::model::text::{error_text, flash_step_text};
use crate::i18n::tr_fmt;
use crate::Res;
use kompoz::filekit::{remember_file_picker_launcher, FileKitType, PlatformFile};
use kompoz::prelude::*;
use kompoz::Icons;
use picolink::{FlashStep, Status};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Seçilen UF2 dosyası ve denetiminin sonucu (boyut KB ya da hata metni).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedUf2 {
    pub path: PathBuf,
    pub check: Result<u64, String>,
}

impl SelectedUf2 {
    /// Dosyayı okur ve `uf2_check` ile denetler.
    pub fn check(path: PathBuf) -> SelectedUf2 {
        let check = match std::fs::read(&path) {
            Ok(bytes) => picolink::uf2_check(&bytes)
                .map(|()| (bytes.len() as u64).div_ceil(1024))
                .map_err(|e| error_text(&e)),
            Err(e) => Err(tr_fmt(
                Res::string::dosya_okunamadi(),
                &[&path.display().to_string(), &e.to_string()],
            )),
        };
        SelectedUf2 { path, check }
    }
}

/// Güncellemenin kabukta tutulan durumu.
#[derive(Clone)]
pub struct FlashUi {
    /// `Flash` gönderildi, `FlashDone` henüz gelmedi.
    pub running: MutableState<bool>,
    /// Gelen adımların metinleri, sırayla.
    pub steps: MutableState<Vec<String>>,
    /// Son güncellemenin hatası (ya da "yüklendi ama protokol uyumsuz").
    pub error: MutableState<Option<FlashFail>>,
    pub file: MutableState<Option<SelectedUf2>>,
    /// Güncelleme sürerken pencere kapatılmak istendi: soru açık.
    pub close_ask: MutableState<bool>,
}

impl Default for FlashUi {
    fn default() -> Self {
        Self::new()
    }
}

impl FlashUi {
    pub fn new() -> Self {
        FlashUi {
            running: mutable_state_of(false),
            steps: mutable_state_of(Vec::new()),
            error: mutable_state_of(None),
            file: mutable_state_of(None),
            close_ask: mutable_state_of(false),
        }
    }

    /// Güncellemeyi başlatır. Biri sürüyorsa bir şey yapmaz (onaya iki kez basılması).
    pub fn start(&self, h: &ManagerHandle, path: PathBuf) {
        if self.running.get() {
            return;
        }
        self.steps.set(Vec::new());
        self.error.set(None);
        self.running.set(true);
        h.send(Command::Flash(path));
    }

    /// Şeritte gösterilecek son adım (güncelleme sürüyorsa).
    pub fn current(&self) -> Option<String> {
        if !self.running.get() {
            return None;
        }
        // İlk adım gelmeden (komut kuyrukta) "denetleniyor" gösterilir.
        let last = self.steps.get().last().cloned();
        Some(last.unwrap_or_else(|| flash_step_text(&FlashStep::Checking)))
    }

    /// Yöneticiden gelen olay.
    pub fn on_event(&self, e: &Event) {
        match e {
            Event::Flash(s) => {
                let mut v = self.steps.get();
                v.push(flash_step_text(s));
                self.steps.set(v);
            }
            Event::FlashDone(r) => {
                self.running.set(false);
                self.error.set(r.as_ref().err().cloned());
            }
            _ => {}
        }
    }
}

#[kompozable]
pub fn FirmwarePage(
    handle: Arc<ManagerHandle>,
    conn: ConnState,
    status: Option<Status>,
    ui: FlashUi,
) {
    let ask_state = remember(mutable_state_of(false));
    let ask = ask_state.get();
    let running = ui.running.get();
    let file = ui.file.get();
    let steps = ui.steps.get();
    let error = ui.error.get();
    let armed = status.as_ref().is_some_and(|s| s.armed());
    let valid = file.as_ref().is_some_and(|f| f.check.is_ok());
    let picker = {
        let u = ui.clone();
        remember_file_picker_launcher(
            r#type = FileKitType::File(["uf2"]),
            on_result = move |f: Option<PlatformFile>| {
                if let Some(f) = f {
                    u.file
                        .set(Some(SelectedUf2::check(PathBuf::from(f.path()))));
                }
            },
        )
    };
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size().vertical_scroll(&scroll),
        vertical_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            let version = match conn.clone() {
                ConnState::Connected(c) => {
                    string_resource_formatted(Res::string::fw_karttaki(), &[&c.info.fw_version])
                }
                ConnState::Incompatible { reason, .. } => {
                    string_resource_formatted(Res::string::fw_konusmuyor(), &[&reason])
                }
                _ => string_resource(Res::string::fw_kart_yok()),
            };
            Box(
                modifier = Modifier.fill_max_width().test_tag("kart-surum"),
                content = {
                    let version = version.clone();
                    SectionCard(
                        string_resource(Res::string::kart_surum()),
                        Icons::Filled::Memory(),
                        "kart-surum-baslik",
                        None,
                        move || {
                            Text(
                                version.clone(),
                                style = MaterialTheme::typography().body_large,
                                modifier = Modifier.test_tag("karttaki-surum"),
                            );
                        },
                    );
                },
            );
            Box(
                modifier = Modifier.fill_max_width().test_tag("kart-guncelleme"),
                content = {
                    let (picker, ask_state) = (picker.clone(), ask_state.clone());
                    let (file, steps, error) = (file.clone(), steps.clone(), error.clone());
                    SectionCard(
                        string_resource(Res::string::kart_guncelleme()),
                        Icons::Filled::SystemUpdateAlt(),
                        "kart-guncelleme-baslik",
                        None,
                        move || {
                            Row(
                                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                                vertical_alignment = Alignment::CenterVertically,
                                content = {
                                    let p = picker.clone();
                                    OutlinedButton(
                                        on_click = { p.launch() },
                                        enabled = !running,
                                        modifier = Modifier.test_tag("uf2-sec"),
                                        content =
                                            { Text(string_resource(Res::string::fw_uf2_sec())) },
                                    );
                                    let a = ask_state.clone();
                                    Button(
                                        on_click = { a.set(true) },
                                        enabled = valid && !running,
                                        modifier = Modifier.test_tag("guncelle"),
                                        content =
                                            { Text(string_resource(Res::string::fw_guncelle())) },
                                    );
                                },
                            );
                            match file.clone() {
                                None => {
                                    Text(
                                        string_resource(Res::string::fw_secilmedi()),
                                        style = MaterialTheme::typography().body_medium,
                                    );
                                }
                                Some(f) => {
                                    Text(
                                        f.path.display().to_string(),
                                        style = MaterialTheme::typography().body_medium,
                                    );
                                    match f.check.clone() {
                                        Ok(kb) => {
                                            let kb = kb as i64;
                                            Text(
                                                string_resource_formatted(
                                                    Res::string::fw_gecerli(),
                                                    &[&kb],
                                                ),
                                                color = MaterialTheme::color_scheme().primary,
                                                style = MaterialTheme::typography().body_medium,
                                                modifier = Modifier.test_tag("uf2-gecerli"),
                                            );
                                        }
                                        Err(e) => {
                                            Text(
                                                e,
                                                color = MaterialTheme::color_scheme().error,
                                                style = MaterialTheme::typography().body_medium,
                                                modifier = Modifier.test_tag("uf2-hata"),
                                            );
                                        }
                                    }
                                }
                            }
                            if let Some(e) = error.clone() {
                                ErrorBand(e);
                            }
                            if !steps.is_empty() {
                                Text(
                                    string_resource(Res::string::fw_ilerleme()),
                                    style = MaterialTheme::typography().title_small,
                                );
                                let last = steps.len() - 1;
                                for (i, s) in steps.iter().enumerate() {
                                    // Süren adım öne çıkar.
                                    let style = if running && i == last {
                                        MaterialTheme::typography().title_small
                                    } else {
                                        MaterialTheme::typography().body_medium
                                    };
                                    Text(
                                        s.clone(),
                                        style = style,
                                        modifier = Modifier.test_tag(format!("adim-{i}")),
                                    );
                                }
                                if running {
                                    IndeterminateLinearProgressIndicator(
                                        modifier = Modifier.width(320.dp()),
                                    );
                                }
                            }
                        },
                    );
                },
            );
        },
    );

    if ask {
        let path = file.as_ref().map(|f| f.path.clone());
        let title = string_resource(Res::string::fw_onay_baslik());
        let text = string_resource(Res::string::fw_onay_metni());
        let armed_text = string_resource(Res::string::fw_armed());
        let ok = string_resource(Res::string::fw_guncelle());
        let cancel = string_resource(Res::string::vazgec());
        let (h, u) = (handle.clone(), ui.clone());
        AlertDialog(
            on_dismiss_request = { ask_state.set(false) },
            confirm_button = {
                let (h, u, path) = (h.clone(), u.clone(), path.clone());
                TextButton(
                    on_click = {
                        ask_state.set(false);
                        if let Some(p) = path.clone() {
                            u.start(&h, p);
                        }
                    },
                    modifier = Modifier.test_tag("guncelle-onayla"),
                    content = { Text(ok.clone()) },
                );
            },
            dismiss_button = Some(Rc::new(move || {
                let cancel = cancel.clone();
                TextButton(
                    on_click = { ask_state.set(false) },
                    modifier = Modifier.test_tag("guncelle-vazgec"),
                    content = { Text(cancel.clone()) },
                );
            })),
            title = Some(Rc::new(move || Text(title.clone()))),
            text = Some(Rc::new(move || {
                let (text, armed_text) = (text.clone(), armed_text.clone());
                Column(
                    vertical_arrangement = Arrangement::spaced_by(8.dp()),
                    content = {
                        Text(text.clone());
                        if armed {
                            Text(
                                armed_text.clone(),
                                color = MaterialTheme::color_scheme().error,
                                style = MaterialTheme::typography().title_small,
                                modifier = Modifier.test_tag("armed-uyari"),
                            );
                        }
                    },
                );
            })),
        );
    }
}

/// Güncelleme hatası: kırmızı bant (kartın reddi de burada, ör. ARMED). Yükleme olup kart
/// başka protokolle döndüyse başlık "yapılamadı" demez.
#[kompozable]
fn ErrorBand(fail: FlashFail) {
    let title = match &fail {
        FlashFail::Failed(_) => string_resource(Res::string::fw_basarisiz()),
        FlashFail::Mismatch(_) => string_resource(Res::string::fw_yuklendi_uyumsuz()),
    };
    let text = fail.text().to_string();
    let tone = theme::alarm();
    Column(
        modifier = Modifier
            .fill_max_width()
            .background(tone.bg)
            .padding_hv_with(16.dp(), 8.dp())
            .test_tag("guncelleme-hatasi"),
        vertical_arrangement = Arrangement::spaced_by(4.dp()),
        content = {
            Text(
                title.clone(),
                color = tone.fg,
                style = MaterialTheme::typography().title_small,
            );
            Text(
                text.clone(),
                color = tone.fg,
                style = MaterialTheme::typography().body_medium,
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn olaylar_adim_ve_hata() {
        let ui = FlashUi::new();
        ui.running.set(true);
        assert_eq!(ui.current(), Some("UF2 denetleniyor".to_string()));
        ui.on_event(&Event::Flash(FlashStep::WaitingForBoard));
        assert_eq!(ui.current(), Some("Kart bekleniyor".to_string()));
        ui.on_event(&Event::FlashDone(Err(FlashFail::Failed("x".into()))));
        assert!(!ui.running.get());
        assert_eq!(ui.error.get(), Some(FlashFail::Failed("x".into())));
        // Yüklendi ama protokol uyumsuz: ayrı tutulur (başlık "yapılamadı" demez).
        ui.running.set(true);
        ui.on_event(&Event::FlashDone(Err(FlashFail::Mismatch("y".into()))));
        assert!(!ui.running.get());
        assert_eq!(ui.error.get(), Some(FlashFail::Mismatch("y".into())));
        assert_eq!(ui.current(), None);
    }

    struct NoDevice;

    impl crate::conn::DeviceSource for NoDevice {
        fn find(&mut self) -> Option<String> {
            None
        }
        fn open(&mut self, _: &str) -> picolink::Result<Arc<picolink::Link>> {
            Err(picolink::Error::Disconnected)
        }
    }

    /// Onaya iki kez basılırsa ikinci `Flash` gönderilmez.
    #[test]
    fn surerken_ikinci_baslatma_gonderilmez() {
        let h = crate::conn::Manager::start(NoDevice);
        let ui = FlashUi::new();
        ui.running.set(true);
        ui.steps.set(vec!["Kopyalanıyor".into()]);
        ui.start(&h, PathBuf::from("/yok/fw.uf2"));
        assert!(!h.is_flashing(), "ikinci Flash kuyruğa kondu");
        assert_eq!(ui.steps.get(), vec!["Kopyalanıyor".to_string()]);
    }

    #[test]
    fn bozuk_dosya_denetimi() {
        let p = std::env::temp_dir().join(format!("pico-rc-fw-{}.uf2", std::process::id()));
        std::fs::write(&p, b"degil").unwrap();
        let s = SelectedUf2::check(p.clone());
        let _ = std::fs::remove_file(&p);
        assert!(s.check.unwrap_err().starts_with("Geçersiz UF2 dosyası"));
        let missing = SelectedUf2::check(p);
        assert!(missing.check.unwrap_err().contains("okunamadı"));
    }
}
