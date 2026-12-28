//! Ayarlar sayfasının alan bileşenleri: kaydırıcı + sayı kutusu, anahtar, renk, kanal ve rol
//! seçicileri. Her alanın test etiketi `param-<ad>`, hata metninin etiketi `hata-<ad>`.

use crate::model::card::{format_value, parse_value};
use crate::model::catalog::{channel_label, entry, fan_mode_label, role_label, rx_label, Widget};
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
        Widget::Number => {
            NumberBox(
                desc.clone(),
                value,
                spec.unit.clone(),
                ctx.clone(),
                read_only,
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
                    );
                },
            );
        }
    }
}

/// Sayı kutusu: Enter'da ya da odak kaybında, geçerli ve aralıktaysa gönderilir.
// `StringOutlinedTextField` v0.4.0'da kullanımdan kaldırılmış olarak işaretli, ama rehberin
// (05-text-and-input) önerdiği değer + geri çağrı biçimi bu (rapordaki "KompozR issues").
#[allow(deprecated)]
#[kompozable]
fn NumberBox(desc: ParamDesc, value: i32, unit: String, ctx: FieldCtx, read_only: bool) {
    // Gösterilen değer değişince (kart, ret, kaydırıcı) metin de ona döner.
    let text = remember_keyed(value, move || {
        mutable_state_of(format_value(desc.ty, value))
    });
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
            if s == format_value(d.ty, value) {
                return;
            }
            match check_input(&d, &s) {
                Ok(v) if v == value => {
                    u.errors.remove(&d.id);
                }
                Ok(v) => {
                    // Değer sahibine (kart ya da profil) geçer; kutu yeniden gösterilen değeri
                    // izler. Sahip değeri hemen (ör. yerel düzenleme olarak) gösterirse kutu
                    // yeni değerle yeniden kurulur. Değer bir kompozisyon bile görülmeden geri
                    // dönerse (ret, ayar moduna girilemedi) anahtar değişmez: metin burada
                    // bırakılmasa yazılan sayı kutuda kalır, alan kartın değerini göstermezdi.
                    t.set(format_value(d.ty, value));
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
            NumberBox(desc.clone(), value, String::new(), ctx.clone(), read_only);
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
}
