//! Profiller sayfası: profil listesi (karta göre fark etiketiyle), karttan oluşturma, karta
//! uygulama (fark diyaloğu → onay → `ApplyProfile` → sonuç), profil düzenleme (kartsız da,
//! profilin kendi tanımlarıyla), yeniden adlandırma, silme, dışa ve içe aktarma.
//!
//! Uygulamanın durumu ([`ProfilesUi`]) kabukta tutulur: sonuç olayları kabuğun tek olay
//! döngüsünden gelir.

use super::parts::SectionCard;
use super::settings_page::{grouped, GroupCard};
use super::theme;
use super::widgets::FieldCtx;
use crate::conn::{Command, ConnState, Event, ManagerHandle, PROFILE_LOST};
use crate::model::card::{format_value, CardParams};
use crate::model::catalog::{entry, group_title};
use crate::model::profile::{apply_order, diff, now_rfc3339, DiffItem, Profile, ProfileStore};
use crate::model::text::{error_text, save_failed_reason, skipped_text};
use crate::Res;
use kompoz::filekit::{
    remember_file_picker_launcher, remember_file_saver_launcher, FileKitType, PlatformFile,
};
use kompoz::prelude::*;
use kompoz::Icons;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

/// Sayfanın üstündeki bildirim (metni kompozisyonda kaynaklardan).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// Uygulandı ve kaydedildi (değer sayısı).
    Applied(usize),
    /// Uygulandı ama kaydedilemedi (neden).
    SaveFailed(String),
    /// Ret sorusundan sonra kaydedildi.
    Saved,
    /// Ret sorusunda "Kaydetme" seçildi.
    NotSaved,
    Imported(String),
    Exported(String),
    /// Bu adla profil zaten var.
    Exists(String),
    Err(String),
}

impl Note {
    fn is_error(&self) -> bool {
        matches!(self, Note::SaveFailed(_) | Note::Exists(_) | Note::Err(_))
    }
}

/// Notun metni.
#[kompozable]
fn note_text(n: Note) -> String {
    match n {
        Note::Applied(k) => {
            let k = k as i64;
            string_resource_formatted(Res::string::profil_uygulandi(), &[&k])
        }
        Note::SaveFailed(why) => {
            string_resource_formatted(Res::string::profil_kaydedilemedi(), &[&why])
        }
        Note::Saved => string_resource(Res::string::profil_kaydedildi()),
        Note::NotSaved => string_resource(Res::string::profil_ret_kaydedilmedi()),
        Note::Imported(ad) => string_resource_formatted(Res::string::profil_iceri_alindi(), &[&ad]),
        Note::Exported(path) => {
            string_resource_formatted(Res::string::profil_disari_verildi(), &[&path])
        }
        Note::Exists(ad) => string_resource_formatted(Res::string::profil_ad_var(), &[&ad]),
        Note::Err(t) => t,
    }
}

/// Profil uygulamanın kabukta tutulan durumu.
#[derive(Clone)]
pub struct ProfilesUi {
    /// `ApplyProfile` gönderildi, sonucu bekleniyor.
    pub applying: MutableState<bool>,
    /// Bildirim (uygulandı, kaydedilemedi, reddedildi, …).
    pub note: MutableState<Option<Note>>,
    /// Kart bazı değerleri reddetti: "Kaydedilsin mi?" sorusu (kimlik, neden).
    pub ask_save: MutableState<Option<Vec<(u16, String)>>>,
    /// Sorudan sonra `Save` gönderildi; sonucu bekleniyor.
    save_after: MutableState<bool>,
    /// Uygulama sırasında gelen kaydetme hatası (sonuç olayında gösterilir).
    save_error: MutableState<Option<String>>,
}

impl Default for ProfilesUi {
    fn default() -> Self {
        Self::new()
    }
}

impl ProfilesUi {
    pub fn new() -> Self {
        ProfilesUi {
            applying: mutable_state_of(false),
            note: mutable_state_of(None),
            ask_save: mutable_state_of(None),
            save_after: mutable_state_of(false),
            save_error: mutable_state_of(None),
        }
    }

    /// Profili karta uygular (onaylanmış fark listesinden). Bir uygulama sürüyorsa bir şey
    /// yapmaz.
    pub fn apply(&self, h: &ManagerHandle, items: &[DiffItem], card: &CardParams) {
        if self.applying.get() {
            return;
        }
        self.note.set(None);
        self.save_error.set(None);
        self.applying.set(true);
        h.send(Command::ApplyProfile(apply_order(items, card)));
    }

    /// "Kaydedilsin mi?" sorusunun yanıtı. Her iki durumda da ayar modundan çıkılır
    /// (kaydedince `Saved`/`SaveFailed` gelince).
    pub fn answer_save(&self, h: &ManagerHandle, save: bool) {
        self.ask_save.set(None);
        if save {
            self.save_after.set(true);
            h.send(Command::Save);
        } else {
            h.send(Command::LeaveSettings);
            self.note.set(Some(Note::NotSaved));
        }
    }

    /// Bağlantı koptu: bekleyen iş kalmaz. Yönetici `NotFound`'u `Info(PROFILE_LOST)`'tan
    /// önce yayınlar; kabuk bunu önce işlerse bildirim burada yazılır (sonraki `Info` artık
    /// bekleyen iş olmadığı için yok sayılır).
    pub fn on_lost(&self) {
        if self.applying.get() || self.save_after.get() {
            self.note.set(Some(Note::Err(PROFILE_LOST.into())));
        }
        self.applying.set(false);
        self.ask_save.set(None);
        self.save_after.set(false);
    }

    /// Yöneticiden gelen olay. Bu sayfanın işi değilse bir şey yapmaz. Profil uygulandıktan
    /// sonra ayar modundan çıkılır (`LeaveSettings`): gaz kilidi Profiller'de kalmasın.
    pub fn on_event(&self, e: &Event, h: &ManagerHandle) {
        match e {
            Event::ProfileResult {
                applied,
                rejected,
                saved,
            } => {
                self.applying.set(false);
                if *saved {
                    self.note.set(Some(Note::Applied(*applied)));
                    h.send(Command::LeaveSettings);
                } else if !rejected.is_empty() {
                    self.ask_save.set(Some(rejected.clone()));
                } else {
                    let why = save_failed_reason(self.save_error.get());
                    self.note.set(Some(Note::SaveFailed(why)));
                    h.send(Command::LeaveSettings);
                }
            }
            Event::SaveFailed(t) => {
                if self.applying.get() {
                    self.save_error.set(Some(t.clone()));
                } else if self.save_after.get() {
                    self.save_after.set(false);
                    self.note.set(Some(Note::Err(t.clone())));
                    h.send(Command::LeaveSettings);
                }
            }
            Event::Saved => {
                if self.save_after.get() {
                    self.save_after.set(false);
                    self.note.set(Some(Note::Saved));
                    h.send(Command::LeaveSettings);
                }
            }
            // ARMED'de ApplyProfile yalnız ConfigDenied yayınlar (ProfileResult gelmez).
            // Kaydetmede yeniden giriş reddedilirse ardından ProfileResult da gelir: neden
            // onda gösterilsin diye saklanır.
            Event::ConfigDenied(t) | Event::Info(t)
                if self.applying.get() || self.save_after.get() =>
            {
                if self.applying.get() && matches!(e, Event::ConfigDenied(_)) {
                    self.save_error.set(Some(t.clone()));
                }
                self.applying.set(false);
                self.save_after.set(false);
                self.note.set(Some(Note::Err(t.clone())));
            }
            _ => {}
        }
    }
}

/// Fark özeti: (değişecek, atlanacak) sayıları.
pub fn diff_counts(items: &[DiffItem]) -> (usize, usize) {
    let changes = items
        .iter()
        .filter(|i| matches!(i, DiffItem::Change { .. }))
        .count();
    (changes, items.len() - changes)
}

/// Parametrenin arayüz etiketi: katalogdan grup adıyla ("Gaz · Orta ayarı (trim)"); listede
/// grup kartı yok, aynı etiket birkaç grupta geçiyor. Katalogda yoksa adı.
fn label_of(name: &str) -> String {
    entry(name).map_or_else(
        || name.to_string(),
        |e| format!("{} · {}", group_title(e.group), e.label),
    )
}

/// `2026-12-25T10:00:00Z` → `2026-12-25 10:00`.
pub fn short_time(rfc3339: &str) -> String {
    match rfc3339.get(..16) {
        Some(s) if s.as_bytes().get(10) == Some(&b'T') => s.replacen('T', " ", 1),
        _ => rfc3339.to_string(),
    }
}

/// Açık ad sorusu.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NameAsk {
    Create,
    Rename(String),
}

#[kompozable]
pub fn ProfilesPage(
    handle: Arc<ManagerHandle>,
    conn: ConnState,
    profile_dir: PathBuf,
    ui: ProfilesUi,
) {
    let store = ProfileStore::new(profile_dir.clone());
    // Liste dosyalardan; yalnız bir şey değişince yeniden okunur.
    let version = remember(mutable_state_of(0u32));
    let list = {
        let store = store.clone();
        remember_keyed((version.get(), profile_dir.clone()), move || store.list())
    };
    let reload: Rc<dyn Fn()> = {
        let v = version.clone();
        Rc::new(move || v.set(v.get().wrapping_add(1)))
    };
    let name_ask = remember(mutable_state_of(None::<NameAsk>));
    let delete_ask = remember(mutable_state_of(None::<String>));
    let apply_ask = remember(mutable_state_of(None::<String>));
    let editing = remember(mutable_state_of(None::<Profile>));
    let export_target = remember(mutable_state_of(None::<Profile>));
    let card = match &conn {
        ConnState::Connected(c) => Some((c.card.clone(), c.info.fw_version.clone())),
        _ => None,
    };
    let applying = ui.applying.get();

    let importer = {
        let (store, ui, reload) = (store.clone(), ui.clone(), reload.clone());
        remember_file_picker_launcher(
            r#type = FileKitType::File(["json"]),
            on_result = move |f: Option<PlatformFile>| {
                let Some(f) = f else { return };
                let note = match store.import(&PathBuf::from(f.path())) {
                    Err(e) => Note::Err(e),
                    Ok(p) if store.exists(&p.ad) => Note::Exists(p.ad),
                    Ok(p) => match store.save(&p) {
                        Ok(()) => {
                            reload();
                            Note::Imported(p.ad)
                        }
                        Err(e) => Note::Err(e.to_string()),
                    },
                };
                ui.note.set(Some(note));
            },
        )
    };
    let exporter = {
        let (store, ui, target) = (store.clone(), ui.clone(), export_target.clone());
        remember_file_saver_launcher(
            on_result = move |f: Option<PlatformFile>| {
                let (Some(f), Some(p)) = (f, target.get()) else {
                    return;
                };
                target.set(None);
                let path = PathBuf::from(f.path());
                let note = match store.export(&p, &path) {
                    Ok(()) => Note::Exported(path.display().to_string()),
                    Err(e) => Note::Err(e.to_string()),
                };
                ui.note.set(Some(note));
            },
        )
    };

    if let Some(p) = editing.get() {
        let (store, ui2, reload2, e) = (store.clone(), ui.clone(), reload.clone(), editing.clone());
        ProfileEditor(
            p,
            Rc::new(move |saved: Option<Profile>| {
                if let Some(p) = saved {
                    match store.save(&p) {
                        Ok(()) => reload2(),
                        Err(err) => {
                            ui2.note.set(Some(Note::Err(err.to_string())));
                            return;
                        }
                    }
                }
                e.set(None);
            }),
        );
        return;
    }

    let scroll = remember_scroll_state();
    let trailing: Rc<dyn Fn()> = {
        let (name_ask, importer, can_create) = (name_ask.clone(), importer.clone(), card.is_some());
        Rc::new(move || {
            Row(
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    let n = name_ask.clone();
                    Button(
                        on_click = { n.set(Some(NameAsk::Create)) },
                        enabled = can_create,
                        modifier = Modifier.test_tag("karttan-olustur"),
                        content = { Text(string_resource(Res::string::profil_karttan_olustur())) },
                    );
                    let imp = importer.clone();
                    OutlinedButton(
                        on_click = { imp.launch() },
                        modifier = Modifier.test_tag("ice-aktar"),
                        content = { Text(string_resource(Res::string::profil_ice_aktar())) },
                    );
                    if applying {
                        Text(
                            string_resource(Res::string::profil_uygulaniyor()),
                            style = MaterialTheme::typography().body_medium,
                        );
                    }
                },
            );
        })
    };
    let rows = {
        let (list, card, name_ask, delete_ask, apply_ask, editing, export_target, exporter) = (
            list.clone(),
            card.clone(),
            name_ask.clone(),
            delete_ask.clone(),
            apply_ask.clone(),
            editing.clone(),
            export_target.clone(),
            exporter.clone(),
        );
        move || {
            if list.is_empty() {
                Text(
                    string_resource(Res::string::profil_bos()),
                    style = MaterialTheme::typography().body_medium,
                );
            }
            for item in list.clone() {
                match item {
                    Err(e) => {
                        Text(
                            e,
                            color = MaterialTheme::color_scheme().error,
                            style = MaterialTheme::typography().body_medium,
                            modifier = Modifier.test_tag("profil-hatasi"),
                        );
                    }
                    Ok(p) => {
                        let counts = card.as_ref().map(|(c, _)| diff_counts(&diff(&p, c)));
                        let actions = RowActions {
                            apply: {
                                let (a, ad) = (apply_ask.clone(), p.ad.clone());
                                Rc::new(move || a.set(Some(ad.clone())))
                            },
                            edit: {
                                let (e, p) = (editing.clone(), p.clone());
                                Rc::new(move || e.set(Some(p.clone())))
                            },
                            rename: {
                                let (n, ad) = (name_ask.clone(), p.ad.clone());
                                Rc::new(move || n.set(Some(NameAsk::Rename(ad.clone()))))
                            },
                            export: {
                                let (t, x, p) =
                                    (export_target.clone(), exporter.clone(), p.clone());
                                Rc::new(move || {
                                    t.set(Some(p.clone()));
                                    x.launch(
                                        p.ad.clone(),
                                        Some("json".into()),
                                        vec!["json".into()],
                                        None,
                                    );
                                })
                            },
                            delete: {
                                let (d, ad) = (delete_ask.clone(), p.ad.clone());
                                Rc::new(move || d.set(Some(ad.clone())))
                            },
                        };
                        ProfileRow(p.clone(), counts, card.is_some() && !applying, actions);
                    }
                }
            }
        }
    };
    Column(
        modifier = Modifier.fill_max_size(),
        vertical_arrangement = Arrangement::spaced_by(12.dp()),
        content = {
            if let Some(n) = ui.note.get() {
                let tone = if n.is_error() {
                    theme::alarm()
                } else {
                    theme::ok()
                };
                let text = note_text(n);
                Text(
                    text,
                    color = tone.fg,
                    style = MaterialTheme::typography().body_medium,
                    modifier = Modifier
                        .fill_max_width()
                        .background(tone.bg)
                        .padding_hv_with(16.dp(), 6.dp())
                        .test_tag("profil-mesaji"),
                );
            }
            Column(
                modifier = Modifier
                    .fill_max_width()
                    .weight(1.0)
                    .vertical_scroll(&scroll),
                content = {
                    Box(
                        modifier = Modifier.fill_max_width().test_tag("kart-profiller"),
                        content = {
                            SectionCard(
                                string_resource(Res::string::kart_profiller()),
                                Icons::Filled::Folder(),
                                "kart-profiller-baslik",
                                Some(trailing.clone()),
                                rows.clone(),
                            );
                        },
                    );
                },
            );
        },
    );

    // Karttan oluştur / yeniden adlandır.
    if let Some(ask) = name_ask.get() {
        let (store, n, reload, card) = (
            store.clone(),
            name_ask.clone(),
            reload.clone(),
            card.clone(),
        );
        let initial = match &ask {
            NameAsk::Create => String::new(),
            NameAsk::Rename(old) => old.clone(),
        };
        NameDialog(
            initial,
            Rc::new(move |name: String| -> Result<(), Note> {
                let name = name.trim().to_string();
                let r = match &ask {
                    NameAsk::Create => {
                        if store.exists(&name) {
                            return Err(Note::Exists(name));
                        }
                        let Some((c, fw)) = &card else {
                            return Err(Note::Err(error_text(&picolink::Error::Disconnected)));
                        };
                        store.save(&Profile::from_card(&name, fw, c, &now_rfc3339()))
                    }
                    NameAsk::Rename(old) => {
                        if *old == name {
                            Ok(())
                        } else {
                            store.rename(old, &name)
                        }
                    }
                };
                r.map_err(|e| match e.kind() {
                    std::io::ErrorKind::AlreadyExists => Note::Exists(name.clone()),
                    _ => Note::Err(e.to_string()),
                })?;
                n.set(None);
                reload();
                Ok(())
            }),
            {
                let n = name_ask.clone();
                Rc::new(move || n.set(None))
            },
        );
    }

    // Silme onayı.
    if let Some(ad) = delete_ask.get() {
        let title = string_resource_formatted(Res::string::profil_sil_soru(), &[&ad]);
        let text = string_resource(Res::string::profil_sil_aciklama());
        let ok = string_resource(Res::string::profil_sil());
        let cancel = string_resource(Res::string::vazgec());
        let (d1, d2, d3) = (delete_ask.clone(), delete_ask.clone(), delete_ask.clone());
        let (store, ui, reload) = (store.clone(), ui.clone(), reload.clone());
        AlertDialog(
            on_dismiss_request = { d1.set(None) },
            confirm_button = {
                let (d, store, ui, reload, ad) = (
                    d2.clone(),
                    store.clone(),
                    ui.clone(),
                    reload.clone(),
                    ad.clone(),
                );
                TextButton(
                    on_click = {
                        d.set(None);
                        match store.delete(&ad) {
                            Ok(()) => reload(),
                            Err(e) => ui.note.set(Some(Note::Err(e.to_string()))),
                        }
                    },
                    modifier = Modifier.test_tag("sil-onayla"),
                    content = { Text(ok.clone()) },
                );
            },
            dismiss_button = Some(Rc::new(move || {
                let (d, cancel) = (d3.clone(), cancel.clone());
                TextButton(
                    on_click = { d.set(None) },
                    content = { Text(cancel.clone()) },
                );
            })),
            title = Some(Rc::new(move || Text(title.clone()))),
            text = Some(Rc::new(move || Text(text.clone()))),
        );
    }

    // Fark diyaloğu.
    if let (Some(ad), Some((c, _))) = (apply_ask.get(), card.clone()) {
        let profile = list
            .iter()
            .filter_map(|r| r.as_ref().ok())
            .find(|p| p.ad == ad)
            .cloned();
        // Profil listeden kalktıysa (diyalog açıkken olmaz) gösterilecek bir şey yok.
        if let Some(p) = profile {
            let items = diff(&p, &c);
            let (a, h, ui) = (apply_ask.clone(), handle.clone(), ui.clone());
            DiffDialog(
                ad.clone(),
                items.clone(),
                c.clone(),
                Rc::new(move |go: bool| {
                    a.set(None);
                    if go {
                        ui.apply(&h, &items, &c);
                    }
                }),
            );
        }
    }

    // Kart bazı değerleri reddetti: kaydedilsin mi?
    if let Some(rejected) = ui.ask_save.get() {
        let names: Vec<(String, String)> = rejected
            .iter()
            .map(|(id, why)| {
                let name = card
                    .as_ref()
                    .and_then(|(c, _)| c.descs.iter().find(|d| d.id == *id))
                    .map_or_else(|| format!("#{id}"), |d| label_of(&d.name));
                (name, why.clone())
            })
            .collect();
        let title = string_resource(Res::string::profil_ret_baslik());
        let text = string_resource(Res::string::profil_ret_soru());
        let save = string_resource(Res::string::profil_ret_kaydet());
        let no = string_resource(Res::string::profil_ret_kaydetme());
        let (u1, u2, h1, h2) = (ui.clone(), ui.clone(), handle.clone(), handle.clone());
        AlertDialog(
            // Soru yanıtsız kapatılamaz: ayar modu açık kalmasın.
            on_dismiss_request = {},
            confirm_button = {
                let (u, h) = (u1.clone(), h1.clone());
                TextButton(
                    on_click = { u.answer_save(&h, true) },
                    modifier = Modifier.test_tag("ret-kaydet"),
                    content = { Text(save.clone()) },
                );
            },
            dismiss_button = Some(Rc::new(move || {
                let (u, h, no) = (u2.clone(), h2.clone(), no.clone());
                TextButton(
                    on_click = { u.answer_save(&h, false) },
                    modifier = Modifier.test_tag("ret-kaydetme"),
                    content = { Text(no.clone()) },
                );
            })),
            title = Some(Rc::new(move || Text(title.clone()))),
            text = Some(Rc::new(move || {
                let (text, names) = (text.clone(), names.clone());
                Column(
                    vertical_arrangement = Arrangement::spaced_by(6.dp()),
                    content = {
                        for (n, why) in names.clone() {
                            Text(
                                format!("{n}: {why}"),
                                color = MaterialTheme::color_scheme().error,
                            );
                        }
                        Text(text.clone());
                    },
                );
            })),
        );
    }
}

/// Bir profil satırının düğme eylemleri.
#[derive(Clone)]
struct RowActions {
    apply: Rc<dyn Fn()>,
    edit: Rc<dyn Fn()>,
    rename: Rc<dyn Fn()>,
    export: Rc<dyn Fn()>,
    delete: Rc<dyn Fn()>,
}

/// Listede bir profil (etiket `profil-<ad>`): ad, oluşturma, fark etiketi ve düğmeler.
#[kompozable]
fn ProfileRow(p: Profile, counts: Option<(usize, usize)>, can_apply: bool, actions: RowActions) {
    let ad = p.ad.clone();
    Card(
        modifier = Modifier.fill_max_width().test_tag(format!("profil-{ad}")),
        content = {
            Row(
                modifier = Modifier.fill_max_width().padding(12.dp()),
                horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Column(
                        modifier = Modifier.weight(1.0),
                        vertical_arrangement = Arrangement::spaced_by(2.dp()),
                        content = {
                            Text(
                                p.ad.clone(),
                                style = MaterialTheme::typography().title_medium,
                            );
                            Text(
                                string_resource_formatted(
                                    Res::string::profil_satir(),
                                    &[&short_time(&p.olusturma), &p.firmware],
                                ),
                                style = MaterialTheme::typography().body_small,
                                color = MaterialTheme::color_scheme().on_surface_variant,
                            );
                            if let Some((changes, skipped)) = counts {
                                let mut label = if changes == 0 && skipped == 0 {
                                    string_resource(Res::string::profil_ayni())
                                } else {
                                    let n = changes as i64;
                                    string_resource_formatted(Res::string::profil_fark(), &[&n])
                                };
                                if skipped > 0 {
                                    let n = skipped as i64;
                                    label = format!(
                                        "{label} · {}",
                                        string_resource_formatted(
                                            Res::string::profil_atlanir(),
                                            &[&n]
                                        )
                                    );
                                }
                                Text(
                                    label,
                                    style = MaterialTheme::typography().label_large,
                                    color = MaterialTheme::color_scheme().primary,
                                    modifier = Modifier.test_tag(format!("fark-etiketi-{ad}")),
                                );
                            }
                        },
                    );
                    let a = actions.clone();
                    Button(
                        on_click = { (a.apply)() },
                        enabled = can_apply,
                        modifier = Modifier.test_tag(format!("uygula-{ad}")),
                        content = { Text(string_resource(Res::string::profil_uygula())) },
                    );
                    let a = actions.clone();
                    TextButton(
                        on_click = { (a.edit)() },
                        modifier = Modifier.test_tag(format!("duzenle-{ad}")),
                        content = { Text(string_resource(Res::string::profil_duzenle())) },
                    );
                    let a = actions.clone();
                    TextButton(
                        on_click = { (a.rename)() },
                        modifier = Modifier.test_tag(format!("adlandir-{ad}")),
                        content = { Text(string_resource(Res::string::profil_adlandir())) },
                    );
                    let a = actions.clone();
                    TextButton(
                        on_click = { (a.export)() },
                        modifier = Modifier.test_tag(format!("disa-aktar-{ad}")),
                        content = { Text(string_resource(Res::string::profil_disa_aktar())) },
                    );
                    let a = actions.clone();
                    TextButton(
                        on_click = { (a.delete)() },
                        modifier = Modifier.test_tag(format!("sil-{ad}")),
                        content = { Text(string_resource(Res::string::profil_sil())) },
                    );
                },
            );
        },
    );
}

/// Ad sorusu: `submit` hata verirse diyalog açık kalır ve hata gösterilir.
// `StringOutlinedTextField` v0.4.0'da kullanımdan kaldırılmış olarak işaretli (rapordaki
// "KompozR issues"e bakın); değer + geri çağrı biçimi burada tam istenen.
#[allow(deprecated)]
#[kompozable]
fn NameDialog(
    initial: String,
    submit: Rc<dyn Fn(String) -> Result<(), Note>>,
    cancel: Rc<dyn Fn()>,
) {
    let text = remember(mutable_state_of(initial));
    let error = remember(mutable_state_of(None::<Note>));
    let title = string_resource(Res::string::profil_ad_soru());
    let ok = string_resource(Res::string::tamam());
    let cancel_text = string_resource(Res::string::vazgec());
    let (t1, e1, s1) = (text.clone(), error.clone(), submit.clone());
    let (c1, c2) = (cancel.clone(), cancel.clone());
    let (t2, e2) = (text.clone(), error.clone());
    AlertDialog(
        on_dismiss_request = { c1() },
        confirm_button = {
            let (t, e, s) = (t1.clone(), e1.clone(), s1.clone());
            TextButton(
                on_click = {
                    if let Err(msg) = s(t.get()) {
                        e.set(Some(msg));
                    }
                },
                modifier = Modifier.test_tag("ad-onayla"),
                content = { Text(ok.clone()) },
            );
        },
        dismiss_button = Some(Rc::new(move || {
            let (c, cancel_text) = (c2.clone(), cancel_text.clone());
            TextButton(on_click = { c() }, content = { Text(cancel_text.clone()) });
        })),
        title = Some(Rc::new(move || Text(title.clone()))),
        text = Some(Rc::new(move || {
            let (t, e) = (t2.clone(), e2.clone());
            Column(
                vertical_arrangement = Arrangement::spaced_by(6.dp()),
                content = {
                    let (t, e) = (t.clone(), e.clone());
                    let t3 = t.clone();
                    StringOutlinedTextField(
                        t.get(),
                        move |s: String| {
                            t3.set(s);
                            e.set(None);
                        },
                        modifier = Modifier.width(280.dp()).test_tag("profil-adi"),
                        single_line = true,
                    );
                    if let Some(n) = e.get() {
                        Text(
                            note_text(n),
                            color = MaterialTheme::color_scheme().error,
                            style = MaterialTheme::typography().body_small,
                            modifier = Modifier.test_tag("ad-hatasi"),
                        );
                    }
                },
            );
        })),
    );
}

/// Fark diyaloğu: değişecek alanlar (alan, karttaki → profildeki) ve atlananlar.
/// `done(true)`: onaylandı.
#[kompozable]
fn DiffDialog(ad: String, items: Vec<DiffItem>, card: CardParams, done: Rc<dyn Fn(bool)>) {
    let (changes, _) = diff_counts(&items);
    let title = string_resource_formatted(Res::string::profil_fark_baslik(), &[&ad]);
    let ok = string_resource(Res::string::profil_uygula());
    let cancel = string_resource(Res::string::vazgec());
    let (d1, d2, d3) = (done.clone(), done.clone(), done.clone());
    let heading = (
        string_resource(Res::string::profil_fark_alan()),
        string_resource(Res::string::profil_fark_degerler()),
    );
    let none_text = string_resource(Res::string::profil_fark_yok());
    let skipped_title = string_resource(Res::string::profil_atlananlar());
    let note = string_resource(Res::string::profil_fark_aciklama());
    AlertDialog(
        on_dismiss_request = { d1(false) },
        confirm_button = {
            let d = d2.clone();
            TextButton(
                on_click = { d(true) },
                enabled = changes > 0,
                modifier = Modifier.test_tag("uygula-onayla"),
                content = { Text(ok.clone()) },
            );
        },
        dismiss_button = Some(Rc::new(move || {
            let (d, cancel) = (d3.clone(), cancel.clone());
            TextButton(
                on_click = { d(false) },
                modifier = Modifier.test_tag("uygula-vazgec"),
                content = { Text(cancel.clone()) },
            );
        })),
        title = Some(Rc::new(move || Text(title.clone()))),
        text = Some(Rc::new(move || {
            let (items, card, heading) = (items.clone(), card.clone(), heading.clone());
            let (none_text, skipped_title, note) =
                (none_text.clone(), skipped_title.clone(), note.clone());
            let scroll = remember_scroll_state();
            Column(
                modifier = Modifier
                    .height_in(0.dp(), 420.dp())
                    .vertical_scroll(&scroll),
                vertical_arrangement = Arrangement::spaced_by(6.dp()),
                content = {
                    if changes == 0 {
                        Text(none_text.clone());
                    } else {
                        DiffRow(heading.0.clone(), heading.1.clone(), String::new(), true);
                        for it in &items {
                            if let DiffItem::Change {
                                name,
                                id,
                                card: cv,
                                profile,
                            } = it
                            {
                                let ty = card.descs.iter().find(|d| d.id == *id).map(|d| d.ty);
                                let fmt = |v: i32| {
                                    ty.map_or_else(|| v.to_string(), |t| format_value(t, v))
                                };
                                DiffRow(
                                    label_of(name),
                                    format!("{} → {}", fmt(*cv), fmt(*profile)),
                                    name.clone(),
                                    false,
                                );
                            }
                        }
                    }
                    let skipped: Vec<(String, String)> =
                        items.iter().filter_map(skipped_text).collect();
                    if !skipped.is_empty() {
                        Text(
                            skipped_title.clone(),
                            style = MaterialTheme::typography().title_small,
                            modifier = Modifier.padding_hv_with(0.dp(), 6.dp()),
                        );
                        for (name, why) in skipped {
                            Text(
                                format!("{name}: {why}"),
                                style = MaterialTheme::typography().body_small,
                                color = MaterialTheme::color_scheme().on_surface_variant,
                                modifier = Modifier.test_tag(format!("atlanan-{name}")),
                            );
                        }
                    }
                    if changes > 0 {
                        Text(note.clone(), style = MaterialTheme::typography().body_small);
                    }
                },
            );
        })),
    );
}

/// Fark tablosunun bir satırı (etiket `fark-satiri-<ad>`; başlıkta etiket yok).
#[kompozable]
fn DiffRow(label: String, values: String, name: String, heading: bool) {
    let style = if heading {
        MaterialTheme::typography().label_large
    } else {
        MaterialTheme::typography().body_medium
    };
    let modifier = if heading {
        Modifier.fill_max_width()
    } else {
        Modifier
            .fill_max_width()
            .test_tag(format!("fark-satiri-{name}"))
    };
    Row(
        modifier = modifier,
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            Text(
                label.clone(),
                style = style.clone(),
                modifier = Modifier.width(220.dp()),
            );
            Text(values.clone(), style = style.clone());
        },
    );
}

/// Profil düzenleyicisi: Ayarlar'ın bileşenleri, profilin kendi tanımları ve değerleriyle;
/// karta hiçbir şey gönderilmez. `done(Some(p))`: kaydet, `done(None)`: vazgeç.
#[kompozable]
fn ProfileEditor(profile: Profile, done: Rc<dyn Fn(Option<Profile>)>) {
    let edited = remember(mutable_state_of(profile.clone()));
    let errors = remember(mutable_state_map_of([]));
    let p = edited.get();
    let card = p.as_card();
    let ctx = {
        let (e, descs) = (edited.clone(), card.descs.clone());
        FieldCtx::new(errors.clone(), move |id: u16, v: i32| {
            let Some(d) = descs.iter().find(|d| d.id == id) else {
                return;
            };
            let mut p = e.get();
            if p.set_value(&d.name, v) {
                e.set(p);
            }
        })
    };
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size(),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            Row(
                modifier = Modifier.fill_max_width(),
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Text(
                        string_resource_formatted(Res::string::profil_duzenleniyor(), &[&p.ad]),
                        style = MaterialTheme::typography().title_medium,
                        modifier = Modifier.weight(1.0),
                    );
                    let (d, e) = (done.clone(), edited.clone());
                    Button(
                        on_click = { d(Some(e.get())) },
                        modifier = Modifier.test_tag("profil-kaydet"),
                        content = { Text(string_resource(Res::string::profil_kaydet())) },
                    );
                    let d = done.clone();
                    OutlinedButton(
                        on_click = { d(None) },
                        modifier = Modifier.test_tag("profil-vazgec"),
                        content = { Text(string_resource(Res::string::vazgec())) },
                    );
                },
            );
            Text(
                string_resource(Res::string::profil_duzenle_aciklama()),
                style = MaterialTheme::typography().body_small,
                color = MaterialTheme::color_scheme().on_surface_variant,
            );
            Column(
                modifier = Modifier
                    .fill_max_width()
                    .weight(1.0)
                    .vertical_scroll(&scroll),
                vertical_arrangement = Arrangement::spaced_by(12.dp()),
                content = {
                    let groups = grouped(&card);
                    if groups.is_empty() {
                        Text(string_resource(Res::string::profil_degeri_yok()));
                    }
                    for (g, descs) in groups {
                        GroupCard(g, descs, card.clone(), None, ctx.clone(), false, false);
                    }
                },
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fark_etiketi_grubu_soyler() {
        assert_eq!(label_of("ch.steer"), "Direksiyon · Kanal");
        assert_eq!(label_of("thr.trim"), "Gaz · Orta ayarı (trim)");
        assert_eq!(label_of("bilinmeyen.x"), "bilinmeyen.x");
    }

    #[test]
    fn kisa_zaman() {
        assert_eq!(short_time("2026-12-25T10:00:00Z"), "2026-12-25 10:00");
        assert_eq!(short_time("dün"), "dün");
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

    #[test]
    fn sonuc_olaylari() {
        kompoz::runtime::set_ui_thread();
        let h = crate::conn::Manager::start(NoDevice);
        let ui = ProfilesUi::new();
        // ARMED: yalnız ConfigDenied gelir; "uygulanıyor" kalkar.
        ui.applying.set(true);
        ui.on_event(&Event::ConfigDenied("armed".into()), &h);
        assert!(!ui.applying.get());
        assert_eq!(ui.note.get(), Some(Note::Err("armed".into())));
        // Ret: "Kaydedilsin mi?" sorusu.
        ui.applying.set(true);
        let rejected = vec![(12, "Değer aralık dışında".to_string())];
        ui.on_event(
            &Event::ProfileResult {
                applied: 2,
                rejected: rejected.clone(),
                saved: false,
            },
            &h,
        );
        assert!(!ui.applying.get());
        assert_eq!(ui.ask_save.get(), Some(rejected));
        ui.answer_save(&h, true);
        assert_eq!(ui.ask_save.get(), None);
        ui.on_event(&Event::Saved, &h);
        assert_eq!(ui.note.get(), Some(Note::Saved));
        // Başka sayfanın kaydı bu sayfaya bildirim düşürmez.
        ui.note.set(None);
        ui.on_event(&Event::Saved, &h);
        ui.on_event(&Event::Info("x".into()), &h);
        assert_eq!(ui.note.get(), None);
        // Uygulandı ama kaydedilemedi: neden SaveFailed'dan.
        ui.applying.set(true);
        ui.on_event(&Event::SaveFailed("flash".into()), &h);
        ui.on_event(
            &Event::ProfileResult {
                applied: 1,
                rejected: vec![],
                saved: false,
            },
            &h,
        );
        assert_eq!(ui.note.get(), Some(Note::SaveFailed("flash".into())));
        ui.applying.set(true);
        ui.on_event(
            &Event::ProfileResult {
                applied: 3,
                rejected: vec![],
                saved: true,
            },
            &h,
        );
        assert_eq!(ui.note.get(), Some(Note::Applied(3)));
    }

    /// Kopma: `NotFound` (kabukta `on_lost`) `Info(PROFILE_LOST)`'tan önce işlense de
    /// bildirim kaybolmaz; sonradan gelen `Info` zararsızdır.
    #[test]
    fn kopunca_profil_yarim_kaldi_bildirimi() {
        let h = crate::conn::Manager::start(NoDevice);
        let lost = Some(Note::Err(crate::conn::PROFILE_LOST.into()));
        let ui = ProfilesUi::new();
        ui.applying.set(true);
        ui.on_lost();
        assert!(!ui.applying.get());
        assert_eq!(ui.note.get(), lost);
        ui.on_event(&Event::Info(crate::conn::PROFILE_LOST.into()), &h);
        assert_eq!(ui.note.get(), lost);
        // Sorudan sonra kaydedilirken kopma.
        let ui = ProfilesUi::new();
        ui.save_after.set(true);
        ui.on_lost();
        assert!(!ui.save_after.get());
        assert_eq!(ui.note.get(), lost);
        // Bekleyen iş yokken kopma bildirim düşürmez.
        let ui = ProfilesUi::new();
        ui.on_lost();
        assert_eq!(ui.note.get(), None);
    }

    /// Kaydetmede ayar moduna yeniden girilemezse `ConfigDenied` "uygulanıyor"u kaldırır;
    /// ardından gelen sonuçta neden boş kalmaz.
    #[test]
    fn kaydetme_reddinde_neden_bos_kalmaz() {
        let h = crate::conn::Manager::start(NoDevice);
        let ui = ProfilesUi::new();
        ui.applying.set(true);
        ui.on_event(&Event::ConfigDenied("Ayar moduna girilemedi".into()), &h);
        ui.on_event(&Event::SaveFailed("Ayar moduna girilemedi".into()), &h);
        ui.on_event(
            &Event::ProfileResult {
                applied: 1,
                rejected: vec![],
                saved: false,
            },
            &h,
        );
        assert_eq!(
            ui.note.get(),
            Some(Note::SaveFailed("Ayar moduna girilemedi".into()))
        );
        // Neden hiç gelmediyse de boş değil.
        let ui = ProfilesUi::new();
        ui.applying.set(true);
        ui.on_event(
            &Event::ProfileResult {
                applied: 1,
                rejected: vec![],
                saved: false,
            },
            &h,
        );
        match ui.note.get() {
            Some(Note::SaveFailed(why)) => assert!(!why.is_empty()),
            n => panic!("{n:?}"),
        }
    }

    /// Uygulama sürerken ikinci "Uygula" yeni komut göndermez.
    #[test]
    fn uygulanirken_ikinci_uygula_gonderilmez() {
        let h = crate::conn::Manager::start(NoDevice);
        let ui = ProfilesUi::new();
        ui.applying.set(true);
        ui.note.set(Some(Note::Saved));
        let card = CardParams {
            descs: vec![],
            values: Default::default(),
        };
        ui.apply(&h, &[], &card);
        // Yeniden başlatılsaydı bildirim silinirdi.
        assert_eq!(ui.note.get(), Some(Note::Saved));
        // "Kart bağlı değil" bilgisi de gelmez (komut gönderilmedi).
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(h.events.try_receive().get_or_null().is_none());
        assert!(ui.applying.get());
    }

    #[test]
    fn fark_sayilari() {
        let items = vec![
            DiffItem::Change {
                name: "a".into(),
                id: 1,
                card: 0,
                profile: 1,
            },
            DiffItem::UnreadOnCard("b".into()),
            DiffItem::UnknownOnCard("c".into()),
        ];
        assert_eq!(diff_counts(&items), (1, 2));
    }
}
