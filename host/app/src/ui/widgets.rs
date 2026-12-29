//! Ayarlar sayfasının alan bileşenleri: kaydırıcı + sayı kutusu, anahtar, renk, kanal ve rol
//! seçicileri. Her alanın test etiketi `param-<ad>`, hata metninin etiketi `hata-<ad>`.

use crate::model::card::{format_value, parse_value};
use crate::model::catalog::{
    channel_label, entry, fan_mode_label, range_partner, role_label, rx_label, Widget,
};
use crate::model::range::{neutral_for, pair_writes, settle, Scale};
use crate::model::text::nack_text;
use crate::Res;
use kompoz::colorpicker::{remember_color_picker_controller, ColorEnvelope, HsvColorPicker};
use kompoz::foundation::text::{KeyboardAction, KeyboardActionScope};
use kompoz::prelude::*;
use kompoz::ui::focus::FocusState;
use kompoz::Icons;
use picolink::{NackCode, ParamDesc, ParamType};
use std::cell::Cell;
use std::rc::Rc;

/// Alanların değeri nereye yazdığı: Ayarlar'da karta (yönetici), profil düzenlerken profile.
/// `errors`: alanın altındaki hata metinleri (kimliğe göre).
#[derive(Clone)]
pub struct FieldCtx {
    pub errors: SnapshotStateMap<u16, String>,
    on_change: Rc<dyn Fn(u16, i32)>,
}

impl FieldCtx {
    pub fn new(
        errors: SnapshotStateMap<u16, String>,
        on_change: impl Fn(u16, i32) + 'static,
    ) -> Self {
        FieldCtx {
            errors,
            on_change: Rc::new(on_change),
        }
    }

    /// Kullanıcı değeri değiştirdi.
    pub fn change(&self, id: u16, value: i32) {
        (self.on_change)(id, value);
    }
}

/// Bir alanın sunumu: katalogdan ya da (tanınmayan parametrede) karttan gelen tanımdan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldSpec {
    pub label: String,
    pub unit: String,
    pub widget: Widget,
}

/// Tanınmayan parametrenin bileşeni: bool → anahtar, rgb → renk, diğerleri kaydırıcı.
pub fn auto_widget(ty: ParamType) -> Widget {
    match ty {
        ParamType::Bool => Widget::Switch,
        ParamType::Rgb => Widget::Color,
        _ => Widget::Slider,
    }
}

/// Parametrenin alan sunumu.
pub fn field_spec(d: &ParamDesc) -> FieldSpec {
    match entry(&d.name) {
        Some(e) => FieldSpec {
            label: e.label(),
            unit: e.unit.to_string(),
            widget: e.widget,
        },
        None => FieldSpec {
            label: d.name.clone(),
            unit: String::new(),
            widget: auto_widget(d.ty),
        },
    }
}

/// Yazılan metin neden kabul edilmedi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputError {
    OutOfRange,
    NotNumber,
    NotColor,
}

/// Yazılan metnin karşılığı: geçerli ve kartın aralığındaysa değer.
pub fn check_input(d: &ParamDesc, text: &str) -> Result<i32, InputError> {
    match parse_value(d.ty, text) {
        Some(v) if v >= d.min && v <= d.max => Ok(v),
        Some(_) => Err(InputError::OutOfRange),
        None if d.ty == ParamType::Rgb => Err(InputError::NotColor),
        None => Err(InputError::NotNumber),
    }
}

/// Derece ya da yüzde olarak yazılan metnin µs karşılığı: geçerli ve kartın aralığındaysa.
pub fn check_scaled(d: &ParamDesc, scale: Scale, text: &str) -> Result<i32, InputError> {
    match scale.parse(text) {
        Some(v) if v >= d.min && v <= d.max => Ok(v),
        Some(_) => Err(InputError::OutOfRange),
        None => Err(InputError::NotNumber),
    }
}

/// Grup kartının bir satırı: tek parametre ya da aralık kaydırıcısının iki ucu.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldRow {
    Single(ParamDesc),
    Range(ParamDesc, ParamDesc),
}

/// Kartın satırları: `*.min` eşi `*.max` ile aynı gruptaysa ikisi tek aralık satırı olur
/// (alt ucun yerinde); eşi olmayan uç kendi satırında kalır.
pub fn field_rows(descs: &[ParamDesc]) -> Vec<FieldRow> {
    let find = |name: &str| descs.iter().find(|d| d.name == name);
    let start_of = |name: &str| name.strip_suffix(".max").map(|b| format!("{b}.min"));
    descs
        .iter()
        .filter_map(|d| {
            if let Some(hi) = range_partner(&d.name).and_then(|n| find(&n)) {
                return Some(FieldRow::Range(d.clone(), hi.clone()));
            }
            let paired_end = start_of(&d.name)
                .and_then(|lo| find(&lo))
                .is_some_and(|lo| range_partner(&lo.name).as_deref() == Some(d.name.as_str()));
            (!paired_end).then(|| FieldRow::Single(d.clone()))
        })
        .collect()
}

/// Seçicinin seçenekleri (değer, metin), kartın aralığıyla sınırlı.
pub fn choices(widget: Widget, d: &ParamDesc) -> Vec<(i32, String)> {
    let label = |v: i32| match widget {
        Widget::RolePicker => role_label(v),
        Widget::RxPicker => rx_label(v),
        Widget::FanModePicker => fan_mode_label(v),
        _ => Some(channel_label(v)),
    };
    (d.min..=d.max.min(d.min + 63))
        .filter_map(|v| label(v).map(|l| (v, l)))
        .collect()
}

fn rgb_color(v: i32) -> Color {
    Color(0xFF00_0000_u32 | (v as u32 & 0xFF_FFFF))
}

/// Bir parametrenin satırı: etiket, bileşen, varsayılandan farklıysa nokta, "varsayılana dön"
/// düğmesi ve altında (varsa) hata metni.
#[kompozable]
pub fn ParamField(desc: ParamDesc, value: i32, spec: FieldSpec, ctx: FieldCtx, read_only: bool) {
    let name = desc.name.clone();
    let id = desc.id;
    let differs = value != desc.default;
    let error = ctx.errors.get(&id);
    Column(
        modifier = Modifier.fill_max_width(),
        vertical_arrangement = Arrangement::spaced_by(2.dp()),
        content = {
            Row(
                modifier = Modifier.fill_max_width(),
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Text(
                        spec.label.clone(),
                        modifier = Modifier.width(220.dp()),
                        style = MaterialTheme::typography().body_medium,
                    );
                    Box(
                        modifier = Modifier.weight(1.0),
                        content = {
                            FieldInput(desc.clone(), value, spec.clone(), ctx.clone(), read_only);
                        },
                    );
                    // Varsayılandan farklıysa nokta işareti.
                    Box(
                        modifier = Modifier.width(16.dp()),
                        content = {
                            if differs {
                                Text(
                                    "●",
                                    color = MaterialTheme::color_scheme().primary,
                                    modifier = Modifier.test_tag(format!("fark-{name}")),
                                );
                            }
                        },
                    );
                    let (u, d) = (ctx.clone(), desc.default);
                    IconButton(
                        on_click = { u.change(id, d) },
                        enabled = differs && !read_only,
                        modifier = Modifier.test_tag(format!("varsayilan-{name}")),
                        content = {
                            VectorIcon(
                                Icons::Filled::Refresh(),
                                Some(string_resource(Res::string::varsayilana_don())),
                            );
                        },
                    );
                },
            );
            if let Some(e) = error.clone() {
                Text(
                    e,
                    color = MaterialTheme::color_scheme().error,
                    style = MaterialTheme::typography().body_small,
                    modifier = Modifier
                        .padding_hv_with(232.dp(), 0.dp())
                        .test_tag(format!("hata-{name}")),
                );
            }
        },
    );
}

/// Bileşenin kendisi (alan etiketi `param-<ad>`).
// KompozR v0.4.0'da değerli `Slider` kullanımdan kaldırılmış olarak işaretli (rapordaki
// "KompozR issues"e bakın); değer + geri çağrı biçimi burada tam istenen.
#[allow(deprecated)]
#[kompozable]
fn FieldInput(desc: ParamDesc, value: i32, spec: FieldSpec, ctx: FieldCtx, read_only: bool) {
    let tag = format!("param-{}", desc.name);
    match spec.widget {
        Widget::Switch => {
            let (u, id) = (ctx.clone(), desc.id);
            Switch(
                value != 0,
                Some(Rc::new(move |on: bool| u.change(id, i32::from(on)))),
                modifier = Modifier.test_tag(&tag),
                enabled = !read_only,
            );
        }
        Widget::ChannelPicker | Widget::RolePicker | Widget::RxPicker | Widget::FanModePicker => {
            ChoiceInput(
                desc.clone(),
                value,
                choices(spec.widget, &desc),
                ctx.clone(),
                read_only,
            );
        }
        Widget::Color => {
            ColorInput(desc.clone(), value, ctx.clone(), read_only);
        }
        // Aralık uçları normalde `RangeField` satırında; eşi yoksa tek başına sayı kutusu.
        Widget::RangeStart | Widget::RangeEnd => {
            NumberBox(
                desc.clone(),
                value,
                spec.unit.clone(),
                ctx.clone(),
                read_only,
                Some(Scale::for_name(&desc.name)),
            );
        }
        Widget::Number => {
            NumberBox(
                desc.clone(),
                value,
                spec.unit.clone(),
                ctx.clone(),
                read_only,
                None,
            );
        }
        Widget::Slider => {
            Row(
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    let (u, id) = (ctx.clone(), desc.id);
                    Slider(
                        value as f32,
                        move |f: f32| {
                            let v = f.round() as i32;
                            if v != value {
                                u.change(id, v);
                            }
                        },
                        modifier = Modifier
                            .weight(1.0)
                            .test_tag(format!("kaydirici-{}", desc.name)),
                        enabled = !read_only,
                        value_range = (desc.min as f32)..=(desc.max as f32),
                    );
                    NumberBox(
                        desc.clone(),
                        value,
                        spec.unit.clone(),
                        ctx.clone(),
                        read_only,
                        None,
                    );
                },
            );
        }
    }
}

/// Aralık satırı (`*.min` ile `*.max` birlikte): etiket, yuvarlak tutamaçlı aralık kaydırıcısı
/// (`aralik-<taban>`), altında iki ucun sayı kutuları (`param-<ad>`), iki uç birden varsayılandan
/// farklıysa nokta ve "varsayılana dön". Değerler servoda derece, gazda yüzde gösterilir; kart
/// yine µs saklar.
#[kompozable]
pub fn RangeField(lo: ParamDesc, hi: ParamDesc, v_lo: i32, v_hi: i32, ctx: FieldCtx, read_only: bool) {
    let scale = Scale::for_name(&lo.name);
    let base = lo.name.trim_end_matches(".min").to_string();
    let differs = v_lo != lo.default || v_hi != hi.default;
    let label = match scale {
        Scale::Deg => string_resource(Res::string::p_range_angle()),
        Scale::Pct => string_resource(Res::string::p_range_throttle()),
    };
    let errors: Vec<(String, String)> = [(&lo, &lo.name), (&hi, &hi.name)]
        .into_iter()
        .filter_map(|(d, n)| ctx.errors.get(&d.id).map(|e| (n.clone(), e)))
        .collect();
    Column(
        modifier = Modifier.fill_max_width(),
        vertical_arrangement = Arrangement::spaced_by(2.dp()),
        content = {
            Row(
                modifier = Modifier.fill_max_width(),
                horizontal_arrangement = Arrangement::spaced_by(12.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Text(
                        label.clone(),
                        modifier = Modifier.width(220.dp()),
                        style = MaterialTheme::typography().body_medium,
                    );
                    Column(
                        modifier = Modifier.weight(1.0),
                        vertical_arrangement = Arrangement::spaced_by(4.dp()),
                        content = {
                            RangeInput(lo.clone(), hi.clone(), v_lo, v_hi, ctx.clone(), read_only);
                            Row(
                                modifier = Modifier.fill_max_width(),
                                horizontal_arrangement = Arrangement::SpaceBetween,
                                content = {
                                    let unit = scale.unit().to_string();
                                    NumberBox(lo.clone(), v_lo, unit.clone(), ctx.clone(), read_only, Some(scale));
                                    NumberBox(hi.clone(), v_hi, unit.clone(), ctx.clone(), read_only, Some(scale));
                                },
                            );
                        },
                    );
                    Box(
                        modifier = Modifier.width(16.dp()),
                        content = {
                            if differs {
                                Text(
                                    "●",
                                    color = MaterialTheme::color_scheme().primary,
                                    modifier = Modifier.test_tag(format!("fark-{base}")),
                                );
                            }
                        },
                    );
                    let (u, ids, defaults) = (ctx.clone(), (lo.id, hi.id), (lo.default, hi.default));
                    IconButton(
                        on_click = {
                            for (is_hi, v) in pair_writes((v_lo, v_hi), defaults) {
                                u.change(if is_hi { ids.1 } else { ids.0 }, v);
                            }
                        },
                        enabled = differs && !read_only,
                        modifier = Modifier.test_tag(format!("varsayilan-{base}")),
                        content = {
                            VectorIcon(
                                Icons::Filled::Refresh(),
                                Some(string_resource(Res::string::varsayilana_don())),
                            );
                        },
                    );
                },
            );
            for (name, e) in errors.clone() {
                Text(
                    e,
                    color = MaterialTheme::color_scheme().error,
                    style = MaterialTheme::typography().body_small,
                    modifier = Modifier
                        .padding_hv_with(232.dp(), 0.dp())
                        .test_tag(format!("hata-{name}")),
                );
            }
        },
    );
}

/// Aralık kaydırıcısının kendisi: iz gösterilen birimde (servoda 0–180°, gazda −100…+100 %),
/// tutamaçlar tam birime oturur, kartın kuralları (`settle`) dışına çıkmaz.
#[kompozable]
fn RangeInput(lo: ParamDesc, hi: ParamDesc, v_lo: i32, v_hi: i32, ctx: FieldCtx, read_only: bool) {
    let scale = Scale::for_name(&lo.name);
    let neutral = neutral_for(&lo.name);
    let (lo_us, hi_us) = (lo.min, hi.max);
    let track = scale.value(lo_us)..=scale.value(hi_us);
    let state = {
        let (a, b, t) = (scale.value(v_lo), scale.value(v_hi), track.clone());
        remember_keyed((lo_us, hi_us), move || RangeSliderState::new(a, b, 0, t))
    };
    state.set_start_value(scale.value(v_lo));
    state.set_end_value(scale.value(v_hi));
    let from = remember(MutableInteractionSource::new);
    let to = remember(MutableInteractionSource::new);
    let enabled = !read_only;
    let thumb_color = if enabled {
        MaterialTheme::color_scheme().primary
    } else {
        MaterialTheme::color_scheme().on_surface.copy(alpha = 0.38)
    };
    let on_change = {
        let (u, ids, st) = (ctx.clone(), (lo.id, hi.id), state.clone());
        move |r: std::ops::RangeInclusive<f32>| {
            let new = settle((v_lo, v_hi), (*r.start(), *r.end()), scale, lo_us, hi_us, neutral);
            // Tutamaç kuralın dışına çekildiyse oturduğu yerde gösterilir.
            st.set_start_value(scale.value(new.0));
            st.set_end_value(scale.value(new.1));
            for (is_hi, v) in pair_writes((v_lo, v_hi), new) {
                u.change(if is_hi { ids.1 } else { ids.0 }, v);
            }
        }
    };
    let thumb = |src: MutableInteractionSource| -> Option<Rc<dyn Fn(RangeSliderState)>> {
        Some(Rc::new(move |_| RoundThumb(src.clone(), thumb_color)))
    };
    let base = lo.name.trim_end_matches(".min").to_string();
    StateRangeSlider(
        state = state.clone(),
        on_value_change = on_change,
        modifier = Modifier.fill_max_width().test_tag(format!("aralik-{base}")),
        enabled = enabled,
        start_thumb_interaction_source = Some(from.clone()),
        end_thumb_interaction_source = Some(to.clone()),
        start_thumb = thumb(from.clone()),
        end_thumb = thumb(to.clone()),
        track = Some(Rc::new(move |s: RangeSliderState| {
            named_args!(SliderDefaults.RangeTrack(s, enabled = enabled, thumb_track_gap_size = 4.dp()));
        })),
    );
}

/// Yuvarlak tutamaç: 20 dp dolu daire.
#[kompozable]
fn RoundThumb(source: MutableInteractionSource, color: Color) {
    Box(
        modifier = Modifier
            .size(20.dp())
            .hoverable(source.clone())
            .background_with(color, CircleShape),
        content = {},
    );
}

/// Sayı kutusu: Enter'da ya da odak kaybında, geçerli ve aralıktaysa gönderilir.
// `StringOutlinedTextField` v0.4.0'da kullanımdan kaldırılmış olarak işaretli, ama rehberin
// (05-text-and-input) önerdiği değer + geri çağrı biçimi bu (rapordaki "KompozR issues").
#[allow(deprecated)]
#[kompozable]
fn NumberBox(
    desc: ParamDesc,
    value: i32,
    unit: String,
    ctx: FieldCtx,
    read_only: bool,
    scale: Option<Scale>,
) {
    // Kutuda gösterilen metin: kartın değeri ya da (aralık kaydırıcısında) derece/yüzde.
    let ty = desc.ty;
    let shown = move |v: i32| scale.map_or_else(|| format_value(ty, v), |s| s.format(v));
    // Gösterilen değer değişince (kart, ret, kaydırıcı) metin de ona döner.
    let text = remember_keyed(value, move || mutable_state_of(shown(value)));
    // Metinler kompozisyonda çözülür; geri çağrı yalnız seçer.
    let (not_number, not_color) = (
        string_resource(Res::string::gecersiz_sayi()),
        string_resource(Res::string::gecersiz_renk()),
    );
    // Onay (Enter ya da odak kaybı): metin gösterilen değerden farklıysa denetlenir, geçerliyse
    // gönderilir. Yazarken ne gönderilir ne hata gösterilir ("-300" yazılırken -3, -30 gitmez).
    let commit: Rc<dyn Fn()> = {
        let (t, u, d) = (text.clone(), ctx.clone(), desc.clone());
        Rc::new(move || {
            let s = t.get();
            if s == shown(value) {
                return;
            }
            let checked = match scale {
                Some(sc) => check_scaled(&d, sc, &s),
                None => check_input(&d, &s),
            };
            match checked {
                Ok(v) if v == value => {
                    u.errors.remove(&d.id);
                }
                Ok(v) => {
                    // Değer sahibine (kart ya da profil) geçer; kutu yeniden gösterilen değeri
                    // izler. Sahip değeri hemen (ör. yerel düzenleme olarak) gösterirse kutu
                    // yeni değerle yeniden kurulur. Değer bir kompozisyon bile görülmeden geri
                    // dönerse (ret, ayar moduna girilemedi) anahtar değişmez: metin burada
                    // bırakılmasa yazılan sayı kutuda kalır, alan kartın değerini göstermezdi.
                    t.set(shown(value));
                    u.change(d.id, v);
                }
                Err(e) => {
                    let text = match e {
                        InputError::OutOfRange => nack_text(NackCode::OutOfRange),
                        InputError::NotNumber => not_number.clone(),
                        InputError::NotColor => not_color.clone(),
                    };
                    u.errors.put(d.id, text);
                }
            }
        })
    };
    let focused = remember(|| Rc::new(Cell::new(false)));
    let on_focus = {
        let (commit, focused) = (commit.clone(), focused.clone());
        move |st: FocusState| {
            let now = st.has_focus();
            if focused.replace(now) && !now {
                commit();
            }
        }
    };
    let on_done = {
        let commit = commit.clone();
        let action: KeyboardAction = Rc::new(move |_: &dyn KeyboardActionScope| commit());
        KeyboardActions {
            on_done: Some(action),
            ..KeyboardActions::Default
        }
    };
    let suffix: Option<TextFieldSlot> = if unit.is_empty() {
        None
    } else {
        let unit = unit.clone();
        Some(Rc::new(kompozable_lambda!(move || Text(unit.clone()))))
    };
    let t = text.clone();
    StringOutlinedTextField(
        text.get(),
        move |s: String| t.set(s),
        modifier = Modifier
            .width(150.dp())
            .on_focus_changed(on_focus)
            .test_tag(format!("param-{}", desc.name)),
        read_only = read_only,
        single_line = true,
        suffix = suffix,
        keyboard_options = KeyboardOptions {
            ime_action: ImeAction::Done,
            ..KeyboardOptions::Default
        },
        keyboard_actions = on_done,
    );
}

/// Açılır liste (kanal ya da LED rolü).
#[kompozable]
fn ChoiceInput(
    desc: ParamDesc,
    value: i32,
    options: Vec<(i32, String)>,
    ctx: FieldCtx,
    read_only: bool,
) {
    let mut open = remember(mutable_state_of(false));
    let current = options
        .iter()
        .find(|(v, _)| *v == value)
        .map(|(_, l)| l.clone())
        .unwrap_or_else(|| value.to_string());
    let name = desc.name.clone();
    Box(content = {
        OutlinedButton(
            on_click = open = true,
            enabled = !read_only,
            modifier = Modifier.test_tag(format!("param-{name}")),
            content = {
                Text(current.clone());
                VectorIcon(Icons::Filled::ArrowDropDown(), None);
            },
        );
        DropdownMenu(
            expanded = open,
            on_dismiss_request = open = false,
            content = {
                for (v, label) in options.clone() {
                    let (u, id) = (ctx.clone(), desc.id);
                    DropdownMenuItem(
                        text = { Text(label.clone()) },
                        on_click = {
                            open = false;
                            if v != value {
                                u.change(id, v);
                            }
                        },
                        modifier = Modifier.test_tag(format!("secenek-{name}-{v}")),
                    );
                }
            },
        );
    });
}

/// Renk: örnek kutu, `#RRGGBB` kutusu ve renk tekerleği açan düğme.
#[kompozable]
fn ColorInput(desc: ParamDesc, value: i32, ctx: FieldCtx, read_only: bool) {
    let mut picking = remember(mutable_state_of(false));
    Row(
        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = {
            Box(
                modifier = Modifier
                    .width(36.dp())
                    .height(36.dp())
                    .background(rgb_color(value)),
                content = {},
            );
            NumberBox(desc.clone(), value, String::new(), ctx.clone(), read_only, None);
            IconButton(
                on_click = picking = true,
                enabled = !read_only,
                modifier = Modifier.test_tag(format!("renk-sec-{}", desc.name)),
                content = {
                    VectorIcon(
                        Icons::Filled::Edit(),
                        Some(string_resource(Res::string::renk_sec())),
                    );
                },
            );
        },
    );
    if picking {
        ColorDialog(
            desc.clone(),
            value,
            ctx.clone(),
            Rc::new(move || picking = false),
        );
    }
}

/// Renk tekerleği diyaloğu: seçilen renk canlı gönderilir; "Vazgeç" renk değiştiyse açılıştaki
/// rengi geri gönderir, değişmediyse karta hiçbir şey göndermez.
#[kompozable]
fn ColorDialog(desc: ParamDesc, value: i32, ctx: FieldCtx, close: Rc<dyn Fn()>) {
    let original = remember(move || value);
    let controller = remember_color_picker_controller();
    let id = desc.id;
    let u = ctx.clone();
    let on_color: Rc<dyn Fn(&ColorEnvelope)> = Rc::new(move |c: &ColorEnvelope| {
        if c.from_user {
            u.change(id, (c.color.to_argb() & 0xFF_FFFF) as i32);
        }
    });
    let (u2, close2, close3) = (ctx.clone(), close.clone(), close.clone());
    let title = string_resource(Res::string::renk_sec());
    let ok = string_resource(Res::string::tamam());
    let cancel = string_resource(Res::string::vazgec());
    let hex = format_value(ParamType::Rgb, value);
    AlertDialog(
        on_dismiss_request = { close() },
        confirm_button = {
            let c = close2.clone();
            TextButton(
                on_click = { c() },
                modifier = Modifier.test_tag("renk-tamam"),
                content = { Text(ok.clone()) },
            );
        },
        dismiss_button = Some(Rc::new(move || {
            let (u, c, cancel) = (u2.clone(), close3.clone(), cancel.clone());
            TextButton(
                on_click = move || {
                    // Yalnız canlı seçimle değiştiyse açılıştaki renk geri gönderilir.
                    if value != original {
                        u.change(id, original);
                    }
                    c();
                },
                modifier = Modifier.test_tag("renk-vazgec"),
                content = { Text(cancel.clone()) },
            );
        })),
        title = Some(Rc::new(move || Text(title.clone()))),
        text = Some(Rc::new(move || {
            let (controller, on_color, hex) = (controller.clone(), on_color.clone(), hex.clone());
            Column(
                horizontal_alignment = Alignment::CenterHorizontally,
                vertical_arrangement = Arrangement::spaced_by(12.dp()),
                content = {
                    HsvColorPicker(
                        Modifier.width(240.dp()).height(240.dp()),
                        controller.clone(),
                        on_color_changed = Some(on_color.clone()),
                        initial_color = Some(rgb_color(original)),
                    );
                    Text(hex.clone());
                },
            );
        })),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(ty: ParamType, min: i32, max: i32, name: &str) -> ParamDesc {
        ParamDesc {
            id: 1,
            ty,
            min,
            max,
            default: min,
            name: name.into(),
        }
    }

    #[test]
    fn taninmayan_parametre_bileseni() {
        assert_eq!(
            field_spec(&d(ParamType::Bool, 0, 1, "x.on")).widget,
            Widget::Switch
        );
        assert_eq!(
            field_spec(&d(ParamType::Rgb, 0, 0xFFFFFF, "x.c")).widget,
            Widget::Color
        );
        let s = field_spec(&d(ParamType::U8, 1, 10, "gps.rate"));
        assert_eq!((s.widget, s.label.as_str()), (Widget::Slider, "gps.rate"));
        let s = field_spec(&d(ParamType::I16, -500, 500, "steer.trim"));
        assert_eq!((s.widget, s.unit.as_str()), (Widget::Slider, "µs"));
    }

    #[test]
    fn secenekler() {
        let ch = choices(Widget::ChannelPicker, &d(ParamType::U8, 0, 15, "ch.steer"));
        assert_eq!(ch.len(), 16);
        assert_eq!(ch[0], (0, "Kanal 1".to_string()));
        assert_eq!(ch[15], (15, "Kanal 16".to_string()));
        // arm kanalı: 16 = atanmamış
        let arm = choices(Widget::ChannelPicker, &d(ParamType::U8, 0, 16, "ch.arm"));
        assert_eq!(arm.len(), 17);
        assert_eq!(arm[16], (16, "Yok".to_string()));
        let roles = choices(Widget::RolePicker, &d(ParamType::U8, 0, 2, "led.role.fl.0"));
        let names: Vec<&str> = roles.iter().map(|(_, l)| l.as_str()).collect();
        assert_eq!(names, ["Lamba", "Sinyal", "İkisi"]);
    }

    #[test]
    fn yazilan_deger_denetimi() {
        let trim = d(ParamType::I16, -500, 500, "steer.trim");
        assert_eq!(check_input(&trim, "20"), Ok(20));
        assert_eq!(check_input(&trim, " -500 "), Ok(-500));
        assert_eq!(check_input(&trim, "501"), Err(InputError::OutOfRange));
        assert_eq!(check_input(&trim, ""), Err(InputError::NotNumber));
        assert_eq!(check_input(&trim, "-"), Err(InputError::NotNumber));
        let c = d(ParamType::Rgb, 0, 0xFFFFFF, "led.color.white");
        assert_eq!(check_input(&c, "#FF8000"), Ok(0xFF8000));
        assert_eq!(check_input(&c, "FF8000"), Err(InputError::NotColor));
    }

    #[test]
    fn min_max_tek_satirda() {
        let trim = d(ParamType::I16, -500, 500, "steer.trim");
        let min = d(ParamType::U16, 1000, 2000, "steer.min");
        let max = d(ParamType::U16, 1000, 2000, "steer.max");
        let rev = d(ParamType::Bool, 0, 1, "steer.reverse");
        let rows = field_rows(&[trim.clone(), min.clone(), max.clone(), rev.clone()]);
        assert_eq!(
            rows,
            vec![
                FieldRow::Single(trim.clone()),
                FieldRow::Range(min.clone(), max.clone()),
                FieldRow::Single(rev.clone()),
            ]
        );
        // Eşi olmayan uç tek başına kalır.
        assert_eq!(field_rows(&[max.clone()]), vec![FieldRow::Single(max.clone())]);
        assert_eq!(field_rows(&[min.clone(), rev.clone()]), vec![FieldRow::Single(min), FieldRow::Single(rev)]);
    }

    #[test]
    fn derece_ve_yuzde_denetimi() {
        let s = d(ParamType::U16, 1000, 2000, "steer.min");
        assert_eq!(check_scaled(&s, Scale::Deg, "90"), Ok(1500));
        assert_eq!(check_scaled(&s, Scale::Deg, "45°"), Ok(1250));
        assert_eq!(check_scaled(&s, Scale::Deg, "181"), Err(InputError::OutOfRange));
        assert_eq!(check_scaled(&s, Scale::Deg, "-1"), Err(InputError::OutOfRange));
        assert_eq!(check_scaled(&s, Scale::Deg, "x"), Err(InputError::NotNumber));
        let t = d(ParamType::U16, 1000, 2000, "thr.max");
        assert_eq!(check_scaled(&t, Scale::Pct, "-100"), Ok(1000));
        assert_eq!(check_scaled(&t, Scale::Pct, "%37"), Ok(1685));
        assert_eq!(check_scaled(&t, Scale::Pct, "101"), Err(InputError::OutOfRange));
        let f = field_spec(&t);
        assert_eq!((f.widget, f.unit.as_str()), (Widget::RangeEnd, "%"));
    }
}
