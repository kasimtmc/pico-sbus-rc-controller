//! Ayarlar sayfası: katalog sırasıyla grup kartları, tanınmayanlar için "Diğer", köşe LED
//! düzenleyicisi, canlı gönderim, Kaydet / Geri al / Varsayılanlar ve sayfadan çıkış sorusu.
//!
//! UI iş parçacığı yalnız `ManagerHandle::send` çağırır; sonuçlar olay kanalından
//! [`SettingsUi::on_event`] ile gelir.

use super::channels::ChannelStrip;
use super::led_editor::LedEditor;
use super::parts::{SectionCard, NARROW_DP};
use super::status_page::{banner_of, ConnectBanner};
use super::theme;
use super::widgets::{field_rows, field_spec, FieldCtx, FieldRow, ParamField, RangeField};
use crate::conn::{Command, ConnState, Event, ManagerHandle, Page};
use crate::i18n::{Lang, LocalLang};
use crate::model::card::CardParams;
use crate::model::catalog::{entry, group_title, Group, Widget, FIRMWARE_NAMES};
use crate::Res;
use kompoz::prelude::*;
use kompoz::Icons;
use picolink::{ParamDesc, Status};
use std::rc::Rc;
use std::sync::Arc;

/// Katalogdaki grup sırası.
pub const GROUP_ORDER: [Group; 13] = [
    Group::Direksiyon,
    Group::Gaz,
    Group::Gimbal1,
    Group::Gimbal2,
    Group::Guvenlik,
    Group::Alici,
    Group::Anahtarlar,
    Group::Isiklar,
    Group::KoseLed,
    Group::Fan,
    Group::Pil,
    Group::Telemetri,
    Group::Diger,
];

/// Parametrenin grubu; katalogda yoksa "Diğer".
pub fn group_of(name: &str) -> Group {
    entry(name).map_or(Group::Diger, |e| e.group)
}

/// Grup kartının test etiketi: `grup-<ascii küçük harf>` (ör. `grup-diger`).
pub fn group_tag(g: Group) -> String {
    format!("grup-{}", format!("{g:?}").to_ascii_lowercase())
}

/// Değeri okunmuş parametreler, grup sırasıyla; boş gruplar yok. Grup içinde kanal seçicisi
/// başta, gerisi kartın sırası.
pub fn grouped(card: &CardParams) -> Vec<(Group, Vec<ParamDesc>)> {
    GROUP_ORDER
        .iter()
        .filter_map(|&g| {
            let mut ds: Vec<ParamDesc> = card
                .descs
                .iter()
                .filter(|d| card.values.contains_key(&d.id) && group_of(&d.name) == g)
                .cloned()
                .collect();
            // Kanal seçicisi kartın başında; gerisi kartın sırasıyla (kararlı sıralama).
            ds.sort_by_key(|d| entry(&d.name).map(|e| e.widget) != Some(Widget::ChannelPicker));
            (!ds.is_empty()).then_some((g, ds))
        })
        .collect()
}

/// Kart bağlı değilken çizilen iskeletin grupları: firmware adları katalog grup sırasıyla, kanal
/// seçicisi başta; köşe LED rolleri (LED düzenleyicisinin işi) ve boş gruplar yok.
pub fn skeleton_groups() -> Vec<(Group, Vec<&'static str>)> {
    GROUP_ORDER
        .iter()
        .filter_map(|&g| {
            let mut ns: Vec<&'static str> = FIRMWARE_NAMES
                .iter()
                .copied()
                .filter(|n| !n.starts_with("led.role.") && group_of(n) == g)
                .collect();
            ns.sort_by_key(|n| entry(n).map(|e| e.widget) != Some(Widget::ChannelPicker));
            (!ns.is_empty()).then_some((g, ns))
        })
        .collect()
}

/// Kartta kaydedilmemiş değişiklik var mı: STATUS bayrağı ya da bu oturumda kayıtlı
/// değerlerden farklı değer.
pub fn has_unsaved(conn: &ConnState, status: Option<&Status>) -> bool {
    match conn {
        ConnState::Connected(c) => {
            status.is_some_and(|s| s.unsaved_changes()) || c.card.values != c.saved
        }
        _ => false,
    }
}

/// Çıkışta sorulmalı mı: kartta kaydedilmemiş değişiklik var ya da gönderilmiş ama kartın
/// henüz onaylamadığı değer (`pending_local`) var (onay gelince o da kaydedilmemiş olur).
pub fn needs_leave_question(
    conn: &ConnState,
    status: Option<&Status>,
    pending_local: bool,
) -> bool {
    matches!(conn, ConnState::Connected(_)) && (pending_local || has_unsaved(conn, status))
}

/// Sayfadan çıkış sorusu nereye gidiyordu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    Page(Page),
    /// Pencere kapatılıyor.
    Quit,
}

/// Sayfanın üstündeki bilgi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    Saved,
    Text(String),
}

/// Ayarlar sayfasının kabukta tutulan durumu (olaylar kabuktan gelir).
#[derive(Clone)]
pub struct SettingsUi {
    /// Gönderilmiş ama kartın henüz onaylamadığı değerler (alan bunları gösterir).
    pub local: SnapshotStateMap<u16, i32>,
    /// Alanın altındaki hata metni; yeni geçerli değişiklikte silinir.
    pub errors: SnapshotStateMap<u16, String>,
    /// Ayar moduna girilemedi (araç hareket halinde): uyarı bandı, alanlar salt okunur.
    pub denied: MutableState<Option<String>>,
    /// Ret yüzünden gönderilemeyen değerler: "Tekrar dene" bunları yeniden gönderir.
    retry: SnapshotStateMap<u16, i32>,
    /// Sayfanın üstündeki bilgi (kaydedildi, kaydedilemedi, …).
    pub message: MutableState<Option<Msg>>,
    /// Açık çıkış sorusu.
    pub leave: MutableState<Option<Leave>>,
    /// "Kaydet" seçildi; `Saved` gelince çıkılır.
    pub pending_leave: MutableState<Option<Leave>>,
}

impl Default for SettingsUi {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsUi {
    pub fn new() -> Self {
        SettingsUi {
            local: mutable_state_map_of([]),
            errors: mutable_state_map_of([]),
            denied: mutable_state_of(None),
            retry: mutable_state_map_of([]),
            message: mutable_state_of(None),
            leave: mutable_state_of(None),
            pending_leave: mutable_state_of(None),
        }
    }

    /// Kullanıcı değeri değiştirdi: hemen gösterilir ve gönderilir (yönetici seyreltir).
    pub fn change(&self, h: &ManagerHandle, id: u16, value: i32) {
        self.local.put(id, value);
        self.errors.remove(&id);
        h.send(Command::Set { id, value });
    }

    /// Alanların karta yazan bağlamı.
    pub fn field_ctx(&self, h: Arc<ManagerHandle>) -> FieldCtx {
        let u = self.clone();
        FieldCtx::new(self.errors.clone(), move |id, v| u.change(&h, id, v))
    }

    /// Yerel düzenlemeleri bırakır (geri al, varsayılanlar, çıkış).
    pub fn clear_edits(&self) {
        self.local.clear();
        self.retry.clear();
        self.denied.set(None);
    }

    /// Sayfadan çıkılınca geçici durum silinir.
    pub fn on_left(&self) {
        self.clear_edits();
        self.errors.clear();
        self.message.set(None);
    }

    /// "Tekrar dene": uyarı kalkar, reddedilen değerler yeniden gönderilir.
    pub fn retry(&self, h: &ManagerHandle) {
        self.denied.set(None);
        let values = self.retry.to_map();
        self.retry.clear();
        for (id, v) in values {
            self.change(h, id, v);
        }
    }

    /// Kartın değerleri güncellendi: kartın yetiştiği yerel değerler bırakılır.
    pub fn prune(&self, card: &CardParams) {
        let done: Vec<u16> = self.local.with(|m| {
            m.iter()
                .filter(|(id, v)| card.values.get(id) == Some(v))
                .map(|(id, _)| *id)
                .collect()
        });
        for id in done {
            self.local.remove(&id);
        }
    }

    /// Yöneticiden gelen olay.
    pub fn on_event(&self, e: &Event) {
        match e {
            Event::SetApplied { id, requested, .. } => {
                // Kart esas: istenen değer onaylandıysa (kırpılmış olsa da) alan kartın değerini
                // gösterir. Sonradan istenmiş bir değer bekliyorsa yerel değer kalır.
                if self.local.get(id) == Some(*requested) {
                    self.local.remove(id);
                }
            }
            Event::SetRejected { id, reason, .. } => {
                // Alan kartın (eski) değerine döner.
                self.local.remove(id);
                self.errors.put(*id, reason.clone());
            }
            Event::ConfigDenied(text) => {
                let pending = self.local.to_map();
                self.retry.put_all(pending);
                self.local.clear();
                self.pending_leave.set(None);
                self.denied.set(Some(text.clone()));
            }
            Event::Saved => self.message.set(Some(Msg::Saved)),
            Event::SaveFailed(t) => {
                self.pending_leave.set(None);
                self.message.set(Some(Msg::Text(t.clone())));
            }
            Event::Info(t) => self.message.set(Some(Msg::Text(t.clone()))),
            _ => {}
        }
    }
}

/// Açık onay sorusu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    None,
    Revert,
    Defaults,
}

#[kompozable]
pub fn SettingsPage(
    handle: Arc<ManagerHandle>,
    conn: ConnState,
    status: Option<Status>,
    ui: SettingsUi,
) {
    let ConnState::Connected(c) = conn.clone() else {
        SettingsSkeleton(conn.clone());
        return;
    };
    let mut ask = remember(mutable_state_of(Ask::None));
    let dirty = has_unsaved(&conn, status.as_ref());
    let denied = ui.denied.get();
    let read_only = denied.is_some();
    let message = ui.message.get();
    // Kart yetişince yerel değerler bırakılır.
    {
        let (u, card) = (ui.clone(), c.card.clone());
        LaunchedEffect(c.card.values.clone(), {
            u.prune(&card);
        });
    }
    // Gösterilen değerler: kart + yerel düzenlemeler (önizleme de bunu kullanır).
    let mut shown = c.card.clone();
    ui.local.with(|m| {
        for (id, v) in m {
            if shown.values.contains_key(id) {
                shown.values.insert(*id, *v);
            }
        }
    });
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size(),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            // Kanal şeridi: hangi kumanda kontrolünün hangi kanala, ne yöne gittiği.
            ChannelStrip(status.clone());
            // Üst çubuk.
            Row(
                modifier = Modifier.fill_max_width(),
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    let h = handle.clone();
                    Button(
                        on_click = { h.send(Command::Save) },
                        enabled = !read_only,
                        modifier = Modifier.test_tag("kaydet"),
                        content = { Text(string_resource(Res::string::ayar_kaydet())) },
                    );
                    OutlinedButton(
                        on_click = ask = Ask::Revert,
                        enabled = !read_only,
                        modifier = Modifier.test_tag("geri-al"),
                        content = { Text(string_resource(Res::string::ayar_geri_al())) },
                    );
                    OutlinedButton(
                        on_click = ask = Ask::Defaults,
                        enabled = !read_only,
                        modifier = Modifier.test_tag("varsayilanlar"),
                        content = { Text(string_resource(Res::string::ayar_varsayilanlar())) },
                    );
                    if dirty {
                        let tone = theme::warn();
                        Text(
                            string_resource(Res::string::ayar_kaydedilmemis()),
                            color = tone.fg,
                            style = MaterialTheme::typography().label_large,
                            modifier = Modifier
                                .background(tone.bg)
                                .padding_hv_with(12.dp(), 6.dp())
                                .test_tag("kaydedilmemis-uyari"),
                        );
                    }
                    Spacer(modifier = Modifier.weight(1.0));
                    LanguageMenu();
                },
            );
            if let Some(m) = message.clone() {
                let text = match m {
                    Msg::Saved => string_resource(Res::string::ayar_kaydedildi()),
                    Msg::Text(t) => t,
                };
                Text(
                    text,
                    style = MaterialTheme::typography().body_medium,
                    modifier = Modifier.test_tag("ayar-mesaji"),
                );
            }
            if let Some(t) = denied.clone() {
                DeniedBand(t, ui.clone(), handle.clone());
            }
            let ctx = ui.field_ctx(handle.clone());
            // Kartta kaydedilmiş değerden farklı (yerel düzenleme dahil) alanı olan gruplar.
            let groups: Vec<(Group, Vec<ParamDesc>, bool)> = grouped(&shown)
                .into_iter()
                .map(|(g, ds)| {
                    let changed = ds
                        .iter()
                        .any(|d| shown.values.get(&d.id) != c.saved.get(&d.id));
                    (g, ds, changed)
                })
                .collect();
            let wide: Vec<bool> = groups.iter().map(|(g, ds, _)| is_wide(*g, ds)).collect();
            let (shown, status) = (shown.clone(), status.clone());
            BoxWithConstraints(
                modifier = Modifier.fill_max_width().weight(1.0),
                content = move |scope: &BoxWithConstraintsScope| {
                    let runs = column_runs(&wide, scope.max_width().0 >= NARROW_DP);
                    let (groups, shown, status, ctx) =
                        (groups.clone(), shown.clone(), status.clone(), ctx.clone());
                    Column(
                        modifier = Modifier.fill_max_size().vertical_scroll(&scroll),
                        vertical_arrangement = Arrangement::spaced_by(16.dp()),
                        content = {
                            for run in runs.clone() {
                                Row(
                                    modifier = Modifier.fill_max_width(),
                                    horizontal_arrangement = Arrangement::spaced_by(16.dp()),
                                    content = {
                                        for col in run.clone() {
                                            Column(
                                                modifier = Modifier.weight(1.0),
                                                vertical_arrangement =
                                                    Arrangement::spaced_by(16.dp()),
                                                content = {
                                                    for i in col.clone() {
                                                        let (g, descs, changed) = groups[i].clone();
                                                        GroupCard(
                                                            g,
                                                            descs,
                                                            shown.clone(),
                                                            status.clone(),
                                                            ctx.clone(),
                                                            read_only,
                                                            changed,
                                                        );
                                                    }
                                                },
                                            );
                                        }
                                    },
                                );
                            }
                        },
                    );
                },
            );
        },
    );

    if ask != Ask::None {
        let (title, text, confirm, cmd) = if ask == Ask::Revert {
            let text = if c.saved_known {
                string_resource(Res::string::geri_al_aciklama())
            } else {
                string_resource(Res::string::geri_al_yeniden_baslat())
            };
            (
                string_resource(Res::string::geri_al_soru()),
                text,
                string_resource(Res::string::ayar_geri_al()),
                Command::Revert,
            )
        } else {
            (
                string_resource(Res::string::varsayilan_soru()),
                string_resource(Res::string::varsayilan_aciklama()),
                string_resource(Res::string::ayar_varsayilanlar()),
                Command::ResetDefaults,
            )
        };
        let cancel = string_resource(Res::string::vazgec());
        let (h, u) = (handle.clone(), ui.clone());
        AlertDialog(
            on_dismiss_request = ask = Ask::None,
            confirm_button = {
                let (h, u, cmd) = (h.clone(), u.clone(), cmd.clone());
                TextButton(
                    on_click = {
                        u.clear_edits();
                        u.errors.clear();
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

/// Kart bağlı değilken Durum gibi iskelet: sebep bandı, kanal şeridi, kapalı düğmeler ve grup
/// kartlarında yalnız alan adları (değer "—"; alan etiketi `iskelet-<ad>`). Değer gösterilmez.
#[kompozable]
fn SettingsSkeleton(conn: ConnState) {
    let groups = skeleton_groups();
    let wide: Vec<bool> = groups
        .iter()
        .map(|(g, ns)| {
            *g == Group::KoseLed
                || ns.iter().any(|n| entry(n).is_some_and(|e| e.widget == Widget::Color))
        })
        .collect();
    let (main, note, tone) = banner_of(&conn);
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size(),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            ChannelStrip(None);
            ConnectBanner(main.clone(), note.clone(), tone);
            Row(
                modifier = Modifier.fill_max_width(),
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Button(
                        on_click = {},
                        enabled = false,
                        modifier = Modifier.test_tag("kaydet"),
                        content = { Text(string_resource(Res::string::ayar_kaydet())) },
                    );
                    OutlinedButton(
                        on_click = {},
                        enabled = false,
                        modifier = Modifier.test_tag("geri-al"),
                        content = { Text(string_resource(Res::string::ayar_geri_al())) },
                    );
                    OutlinedButton(
                        on_click = {},
                        enabled = false,
                        modifier = Modifier.test_tag("varsayilanlar"),
                        content = { Text(string_resource(Res::string::ayar_varsayilanlar())) },
                    );
                    Spacer(modifier = Modifier.weight(1.0));
                    LanguageMenu();
                },
            );
            let (groups, wide) = (groups.clone(), wide.clone());
            BoxWithConstraints(
                modifier = Modifier.fill_max_width().weight(1.0),
                content = move |scope: &BoxWithConstraintsScope| {
                    let runs = column_runs(&wide, scope.max_width().0 >= NARROW_DP);
                    let groups = groups.clone();
                    Column(
                        modifier = Modifier.fill_max_size().vertical_scroll(&scroll),
                        vertical_arrangement = Arrangement::spaced_by(16.dp()),
                        content = {
                            for run in runs.clone() {
                                Row(
                                    modifier = Modifier.fill_max_width(),
                                    horizontal_arrangement = Arrangement::spaced_by(16.dp()),
                                    content = {
                                        for col in run.clone() {
                                            Column(
                                                modifier = Modifier.weight(1.0),
                                                vertical_arrangement =
                                                    Arrangement::spaced_by(16.dp()),
                                                content = {
                                                    for i in col.clone() {
                                                        let (g, ns) = groups[i].clone();
                                                        SkeletonCard(g, ns);
                                                    }
                                                },
                                            );
                                        }
                                    },
                                );
                            }
                        },
                    );
                },
            );
        },
    );
}

/// Sağ üstteki dil menüsü: dil simgesi ve şu anki dilin adı; açılınca Türkçe / English
/// (etiketler `dil-menusu`, `dil-tr`, `dil-en`). Seçim hemen uygulanır ve kaydedilir.
#[kompozable]
fn LanguageMenu() {
    let ctl = LocalLang.current();
    let mut open = remember(mutable_state_of(false));
    Box(content = {
        TextButton(
            on_click = open = true,
            modifier = Modifier.test_tag("dil-menusu"),
            content = {
                VectorIcon(
                    Icons::Filled::Language(),
                    Some(string_resource(Res::string::dil())),
                );
                Spacer(modifier = Modifier.width(6.dp()));
                Text(ctl.lang.native_name());
                VectorIcon(Icons::Filled::ArrowDropDown(), None);
            },
        );
        DropdownMenu(
            expanded = open,
            on_dismiss_request = open = false,
            content = {
                for l in [Lang::Tr, Lang::En] {
                    let set = ctl.set.clone();
                    let current = ctl.lang;
                    DropdownMenuItem(
                        text = { Text(l.native_name()) },
                        on_click = {
                            open = false;
                            if l != current {
                                set(l);
                            }
                        },
                        modifier = Modifier.test_tag(format!("dil-{}", l.code())),
                    );
                }
            },
        );
    });
}

/// İskelet grup kartı: başlık ve alan adları, değer yerine "—".
#[kompozable]
fn SkeletonCard(group: Group, names: Vec<&'static str>) {
    Box(
        modifier = Modifier.fill_max_width().test_tag(group_tag(group)),
        content = {
            SectionCard(
                group_title(group).to_string(),
                group_icon(group),
                "grup-baslik",
                None,
                {
                    let names = names.clone();
                    move || {
                        for n in names.clone() {
                            let label = entry(n).map_or_else(|| n.to_string(), |e| e.label());
                            Row(
                                modifier = Modifier.fill_max_width().height(40.dp()),
                                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                                vertical_alignment = Alignment::CenterVertically,
                                content = {
                                    Text(
                                        label,
                                        modifier = Modifier.width(220.dp()),
                                        style = MaterialTheme::typography().body_medium,
                                    );
                                    Text(
                                        "—",
                                        color = MaterialTheme::color_scheme().on_surface_variant,
                                        modifier = Modifier.test_tag(format!("iskelet-{n}")),
                                    );
                                },
                            );
                        }
                    }
                },
            );
        },
    );
}

/// Ayar moduna girilemedi: sayfanın üstünde kırmızı bant ve "Tekrar dene".
#[kompozable]
fn DeniedBand(text: String, ui: SettingsUi, handle: Arc<ManagerHandle>) {
    let tone = theme::alarm();
    Row(
        modifier = Modifier
            .fill_max_width()
            .background(tone.bg)
            .padding_hv_with(16.dp(), 6.dp())
            .test_tag("armed-bandi"),
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = {
            Text(
                text.clone(),
                color = tone.fg,
                style = MaterialTheme::typography().title_small,
                modifier = Modifier.weight(1.0),
            );
            let (u, h) = (ui.clone(), handle.clone());
            Button(
                on_click = { u.retry(&h) },
                modifier = Modifier.test_tag("tekrar-dene"),
                content = { Text(string_resource(Res::string::tekrar_dene())) },
            );
        },
    );
}

/// Renk alanı ya da köşe LED düzenleyicisi olan grup yarım sütuna sığmaz (satırlar ~600 dp ister):
/// iki sütunlu düzende tam genişlikte çizilir.
fn is_wide(g: Group, descs: &[ParamDesc]) -> bool {
    g == Group::KoseLed || descs.iter().any(|d| field_spec(d).widget == Widget::Color)
}

/// Grupların yerleşimi: parçalar (satır) üst üste; her parça yan yana sütunlar; her sütun grup
/// sırası listesi. Dar düzende tek parça, tek sütun. Geniş düzende gruplar sırayla iki sütuna
/// dağılır; `wide` grup kendi parçasında tek sütunda tam genişlikte durur.
fn column_runs(wide: &[bool], two_columns: bool) -> Vec<Vec<Vec<usize>>> {
    if !two_columns {
        return vec![vec![(0..wide.len()).collect()]];
    }
    let mut runs: Vec<Vec<Vec<usize>>> = Vec::new();
    let mut pending: Vec<usize> = Vec::new();
    let flush = |pending: &mut Vec<usize>, runs: &mut Vec<Vec<Vec<usize>>>| {
        if !pending.is_empty() {
            let left = pending.iter().copied().step_by(2).collect();
            let right = pending.iter().copied().skip(1).step_by(2).collect();
            runs.push(vec![left, right]);
            pending.clear();
        }
    };
    for (i, &w) in wide.iter().enumerate() {
        if w {
            flush(&mut pending, &mut runs);
            runs.push(vec![vec![i]]);
        } else {
            pending.push(i);
        }
    }
    flush(&mut pending, &mut runs);
    runs
}

/// Grup simgesi.
fn group_icon(g: Group) -> ImageVector {
    match g {
        Group::Direksiyon => Icons::Filled::DirectionsCar(),
        Group::Gaz => Icons::Filled::Speed(),
        Group::Gimbal1 | Group::Gimbal2 => Icons::Filled::Videocam(),
        Group::Guvenlik => Icons::Filled::Security(),
        Group::Alici => Icons::Filled::SettingsInputAntenna(),
        Group::Anahtarlar => Icons::Filled::ToggleOn(),
        Group::Isiklar => Icons::Filled::Lightbulb(),
        Group::KoseLed => Icons::Filled::Palette(),
        Group::Fan => Icons::Filled::Air(),
        Group::Pil => Icons::Filled::BatteryChargingFull(),
        Group::Telemetri => Icons::Filled::Sensors(),
        Group::Diger => Icons::Filled::MoreHoriz(),
    }
}

/// Bir grubun kartı (Ayarlar'da kartın, profil düzenlerken profilin değerleriyle). `changed`:
/// gruptaki bir alan kaydedilmiş değerden farklı; başlığın yanında `<grup etiketi>-degisti`
/// noktası çıkar. Kartın etiketi `group_tag(group)` (alanlar onun altında).
#[kompozable]
pub fn GroupCard(
    group: Group,
    descs: Vec<ParamDesc>,
    card: CardParams,
    status: Option<Status>,
    ctx: FieldCtx,
    read_only: bool,
    changed: bool,
) {
    let tag = group_tag(group);
    let dot_tag = format!("{tag}-degisti");
    let trailing: Option<Rc<dyn Fn()>> = changed.then(|| {
        let dot_tag = dot_tag.clone();
        Rc::new(move || {
            Box(
                modifier = Modifier
                    .size(10.dp())
                    .background_with(theme::warn().bg, RoundedCornerShape(5.dp()))
                    .border(1.dp(), theme::warn().fg, std::sync::Arc::new(RoundedCornerShape(5.dp())))
                    .test_tag(dot_tag.clone()),
                content = {},
            );
        }) as Rc<dyn Fn()>
    });
    Box(
        modifier = Modifier.fill_max_width().test_tag(tag),
        content = {
            SectionCard(
                group_title(group).to_string(),
                group_icon(group),
                "grup-baslik",
                trailing.clone(),
                {
                    let (descs, card, status, ctx) =
                        (descs.clone(), card.clone(), status.clone(), ctx.clone());
                    move || {
                        if group == Group::KoseLed {
                            LedEditor(card.clone(), status.clone(), ctx.clone(), read_only);
                        } else {
                            let value_of = |d: &ParamDesc| card.values.get(&d.id).copied().unwrap_or(d.default);
                            for row in field_rows(&descs) {
                                let d = match row {
                                    FieldRow::Range(lo, hi) => {
                                        let (vl, vh) = (value_of(&lo), value_of(&hi));
                                        RangeField(lo, hi, vl, vh, ctx.clone(), read_only);
                                        continue;
                                    }
                                    FieldRow::Single(d) => d,
                                };
                                let v = value_of(&d);
                                let telemetry = d.name == "telemetry.rate_hz";
                                ParamField(d.clone(), v, field_spec(&d), ctx.clone(), read_only);
                                if telemetry {
                                    Text(
                                        string_resource(Res::string::telemetri_notu()),
                                        style = MaterialTheme::typography().body_small,
                                        color = MaterialTheme::color_scheme().on_surface_variant,
                                    );
                                }
                            }
                        }
                    }
                },
            );
        },
    );
}

/// Kaydedilmemiş değişiklik sorusu: "Kaydet" / "Değişiklikleri at" / "Vazgeç".
/// `go`: soru bitince gidilecek yer (sayfa ya da pencereyi kapat). `reboots`: kayıtlı
/// değerler bilinmiyor, "Değişiklikleri at" kartı yeniden başlatır (metin bunu söyler).
#[kompozable]
pub fn LeaveDialog(
    target: Leave,
    ui: SettingsUi,
    handle: Arc<ManagerHandle>,
    go: Rc<dyn Fn(Leave)>,
    reboots: bool,
) {
    let title = string_resource(Res::string::cikis_soru());
    let text = if reboots {
        string_resource(Res::string::cikis_aciklama_yeniden_baslat())
    } else {
        string_resource(Res::string::cikis_aciklama())
    };
    let save = string_resource(Res::string::cikis_kaydet());
    let discard = string_resource(Res::string::cikis_at());
    let cancel = string_resource(Res::string::vazgec());
    let (u1, u2, u3) = (ui.clone(), ui.clone(), ui.clone());
    let (h1, h2) = (handle.clone(), handle.clone());
    AlertDialog(
        on_dismiss_request = { u1.leave.set(None) },
        confirm_button = {
            let (u, h) = (u2.clone(), h1.clone());
            TextButton(
                on_click = {
                    // Çıkış `Saved` gelince (kabukta); olmazsa sayfada kalınır.
                    u.leave.set(None);
                    u.pending_leave.set(Some(target));
                    h.send(Command::Save);
                },
                modifier = Modifier.test_tag("cikis-kaydet"),
                content = { Text(save.clone()) },
            );
        },
        dismiss_button = Some(Rc::new(move || {
            let (u, h, go, discard, cancel) = (
                u3.clone(),
                h2.clone(),
                go.clone(),
                discard.clone(),
                cancel.clone(),
            );
            Row(
                horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                content = {
                    let (u, h, go) = (u.clone(), h.clone(), go.clone());
                    TextButton(
                        on_click = {
                            // Discard = kayıtlı değerler + CONFIG_EXIT.
                            u.leave.set(None);
                            h.send(Command::Discard);
                            u.on_left();
                            go(target);
                        },
                        modifier = Modifier.test_tag("cikis-at"),
                        content = { Text(discard.clone()) },
                    );
                    let u2 = u.clone();
                    TextButton(
                        on_click = { u2.leave.set(None) },
                        modifier = Modifier.test_tag("cikis-vazgec"),
                        content = { Text(cancel.clone()) },
                    );
                },
            );
        })),
        title = Some(Rc::new(move || Text(title.clone()))),
        text = Some(Rc::new(move || {
            Text(text.clone(), modifier = Modifier.test_tag("cikis-metni"))
        })),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use picolink::ParamType;
    use std::collections::HashMap;

    fn d(id: u16, name: &str) -> ParamDesc {
        ParamDesc {
            id,
            ty: ParamType::U8,
            min: 0,
            max: 10,
            default: 0,
            name: name.into(),
        }
    }

    #[test]
    fn onay_gelince_yerel_deger_birakilir() {
        let ui = SettingsUi::new();
        ui.local.put(12, 30);
        // Eski bir isteğin onayı: sonraki değer bekliyor, yerel değer kalır.
        ui.on_event(&Event::SetApplied {
            id: 12,
            requested: 20,
            value: 20,
        });
        assert_eq!(ui.local.get(&12), Some(30));
        // Son isteğin onayı, kart kırpmış olsa da: alan kartın değerine döner.
        ui.on_event(&Event::SetApplied {
            id: 12,
            requested: 30,
            value: 25,
        });
        assert_eq!(ui.local.get(&12), None);
    }

    #[test]
    fn sutun_yerlesimi() {
        // Dar: tek sütun.
        assert_eq!(column_runs(&[false, true, false], false), vec![vec![vec![0, 1, 2]]]);
        // Geniş: sırayla iki sütun; geniş grup kendi satırında.
        assert_eq!(
            column_runs(&[false, false, false, true, false], true),
            vec![
                vec![vec![0, 2], vec![1]],
                vec![vec![3]],
                vec![vec![4], vec![]],
            ]
        );
    }

    #[test]
    fn onaysiz_deger_varken_soru() {
        assert!(!needs_leave_question(&ConnState::NotFound, None, true));
    }

    #[test]
    fn iskelet_gruplari() {
        let g = skeleton_groups();
        let order: Vec<Group> = g.iter().map(|(g, _)| *g).collect();
        assert_eq!(order, GROUP_ORDER[..GROUP_ORDER.len() - 1]); // Diğer boş
        let of = |grp: Group| g.iter().find(|(x, _)| *x == grp).unwrap().1.clone();
        assert_eq!(of(Group::Guvenlik)[0], "ch.arm");
        assert_eq!(of(Group::Isiklar)[..2], ["ch.lights", "ch.turn"]);
        assert_eq!(of(Group::KoseLed).len(), 4); // yalnız LED sayıları
    }

    #[test]
    fn gruplar_katalog_sirasinda_diger_sonda() {
        let descs = vec![
            d(200, "gps.rate"),
            d(12, "steer.trim"),
            d(1, "ch.steer"),
            d(95, "telemetry.rate_hz"),
            d(50, "okunmadi.x"),
        ];
        let values: HashMap<u16, i32> = [(200, 1), (12, 0), (1, 0), (95, 10)].into();
        let g = grouped(&CardParams { descs, values });
        let order: Vec<Group> = g.iter().map(|(g, _)| *g).collect();
        assert_eq!(
            order,
            [Group::Direksiyon, Group::Telemetri, Group::Diger]
        );
        // kanal seçicisi kartın başında
        let names: Vec<&str> = g[0].1.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["ch.steer", "steer.trim"]);
        assert_eq!(g[2].1[0].name, "gps.rate");
        assert_eq!(group_tag(Group::Diger), "grup-diger");
        assert_eq!(group_tag(Group::KoseLed), "grup-koseled");
    }
}
