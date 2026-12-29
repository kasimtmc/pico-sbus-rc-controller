//! Sunum tablosu: her parametrenin grubu, Türkçe etiketi, birimi ve bileşeni.
//! Tip ve aralık burada tutulmaz; her zaman karttan ya da profilden gelir. Etiketler
//! `resources/values*` içinde.

use crate::i18n::{tr, tr_fmt};
use crate::Res;
use kompoz::resources::StringResource;

/// Ayarlar sayfasındaki gruplar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Direksiyon,
    Gaz,
    Gimbal1,
    Gimbal2,
    Guvenlik,
    Alici,
    Anahtarlar,
    Isiklar,
    KoseLed,
    Fan,
    Pil,
    Telemetri,
    Diger,
}

/// Parametrenin düzenleme bileşeni.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Widget {
    Slider,
    Switch,
    Color,
    ChannelPicker,
    RolePicker,
    RxPicker,
    FanModePicker,
    Number,
    /// Aralık kaydırıcısının alt ucu: satırı üst ucuyla ([`range_partner`]) birlikte çizer.
    RangeStart,
    /// Aralık kaydırıcısının üst ucu: kendi satırı yok, alt ucun satırında.
    RangeEnd,
}

/// Etiketin kaynağı: metin kaynağı ya da köşe LED rolü (köşe, piksel).
#[derive(Debug, Clone, Copy)]
enum Label {
    Res(fn() -> StringResource),
    Role(usize, usize),
}

/// Bir parametrenin sunumu.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub group: Group,
    label: Label,
    pub unit: &'static str,
    pub widget: Widget,
}

impl Entry {
    /// Etiketin şu anki dildeki metni.
    pub fn label(&self) -> String {
        match self.label {
            Label::Res(r) => tr(r()),
            Label::Role(c, i) => {
                let corner = tr(CORNER_NAMES[c]());
                tr_fmt(Res::string::led_rol_etiket(), &[&corner, &((i + 1) as i32)])
            }
        }
    }
}

const fn e(group: Group, label: fn() -> StringResource, unit: &'static str, widget: Widget) -> Entry {
    Entry {
        group,
        label: Label::Res(label),
        unit,
        widget,
    }
}

/// Köşe adları, köşe sırası fl, fr, rl, rr (rol etiketi: "<köşe> LED <n>").
const CORNER_NAMES: [fn() -> StringResource; 4] = [
    Res::string::kose_fl,
    Res::string::kose_fr,
    Res::string::kose_rl,
    Res::string::kose_rr,
];

fn role_entry(name: &str) -> Option<Entry> {
    let rest = name.strip_prefix("led.role.")?;
    let (corner, idx) = rest.split_once('.')?;
    let c = match corner {
        "fl" => 0,
        "fr" => 1,
        "rl" => 2,
        "rr" => 3,
        _ => return None,
    };
    let i = match idx.as_bytes() {
        [d @ b'0'..=b'7'] => usize::from(d - b'0'),
        _ => return None,
    };
    Some(Entry {
        group: Group::KoseLed,
        label: Label::Role(c, i),
        unit: "",
        widget: Widget::RolePicker,
    })
}

/// Sıralı çiftin hangi ucu: firmware `alt < üst` ister (`src/settings.c`, `settings_validate`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Low,
    High,
}

/// Firmware'in `alt < üst` istediği parametre çiftleri: (alt, üst) adı ya da `*` ile ad
/// kalıbı (`*.min` / `*.max`: steer, thr, gimbal1, gimbal2 kanalları). Kartta ara durumda
/// `alt >= üst` oluşursa kart `INVALID_COMBO` ile reddeder.
pub const ORDERED_PAIRS: &[(&str, &str)] = &[("*.min", "*.max"), ("switch.low", "switch.high")];

fn matches_pattern(pattern: &str, name: &str) -> bool {
    match pattern.strip_prefix('*') {
        Some(suffix) => name.len() > suffix.len() && name.ends_with(suffix),
        None => pattern == name,
    }
}

/// Parametre bir sıralı çiftin ucu mu ([`ORDERED_PAIRS`]).
pub fn bound_of(name: &str) -> Option<Bound> {
    ORDERED_PAIRS.iter().find_map(|(lo, hi)| {
        if matches_pattern(lo, name) {
            Some(Bound::Low)
        } else if matches_pattern(hi, name) {
            Some(Bound::High)
        } else {
            None
        }
    })
}

/// Aralık kaydırıcısının alt ucunun (`*.min`) üst ucu (`*.max`).
pub fn range_partner(name: &str) -> Option<String> {
    let base = name.strip_suffix(".min")?;
    (entry(name)?.widget == Widget::RangeStart).then(|| format!("{base}.max"))
}

/// Bilinen parametrenin sunumu; tanınmayan ad için `None` (arayüz onu "Diğer"e koyar).
pub fn entry(name: &str) -> Option<Entry> {
    use Group::*;
    use Widget::*;
    let en = match name {
        // Kanal seçicileri kendi işlevinin kartında (kartta ilk sırada: firmware sırası).
        "ch.steer" => e(Direksiyon, Res::string::p_channel, "", ChannelPicker),
        "ch.throttle" => e(Gaz, Res::string::p_channel, "", ChannelPicker),
        "ch.lights" => e(Isiklar, Res::string::p_lights_channel, "", ChannelPicker),
        "ch.turn" => e(Isiklar, Res::string::p_turn_channel, "", ChannelPicker),
        "ch.gimbal1" => e(Gimbal1, Res::string::p_channel, "", ChannelPicker),
        "ch.gimbal2" => e(Gimbal2, Res::string::p_channel, "", ChannelPicker),
        "ch.arm" => e(Guvenlik, Res::string::p_arm_channel, "", ChannelPicker),

        "steer.trim" => e(Direksiyon, Res::string::p_trim, "µs", Slider),
        "steer.min" => e(Direksiyon, Res::string::p_min, "°", RangeStart),
        "steer.max" => e(Direksiyon, Res::string::p_max, "°", RangeEnd),
        "steer.reverse" => e(Direksiyon, Res::string::p_reverse, "", Switch),

        "thr.trim" => e(Gaz, Res::string::p_trim, "µs", Slider),
        "thr.min" => e(Gaz, Res::string::p_min, "%", RangeStart),
        "thr.max" => e(Gaz, Res::string::p_max, "%", RangeEnd),
        "thr.reverse" => e(Gaz, Res::string::p_reverse, "", Switch),
        "thr.fwd_pct" => e(Gaz, Res::string::p_fwd_pct, "%", Slider),
        "thr.rev_pct" => e(Gaz, Res::string::p_rev_pct, "%", Slider),

        "gimbal1.enabled" => e(Gimbal1, Res::string::p_enabled, "", Switch),
        "gimbal1.trim" => e(Gimbal1, Res::string::p_trim, "µs", Slider),
        "gimbal1.min" => e(Gimbal1, Res::string::p_min, "°", RangeStart),
        "gimbal1.max" => e(Gimbal1, Res::string::p_max, "°", RangeEnd),
        "gimbal1.reverse" => e(Gimbal1, Res::string::p_reverse, "", Switch),

        "gimbal2.enabled" => e(Gimbal2, Res::string::p_enabled, "", Switch),
        "gimbal2.trim" => e(Gimbal2, Res::string::p_trim, "µs", Slider),
        "gimbal2.min" => e(Gimbal2, Res::string::p_min, "°", RangeStart),
        "gimbal2.max" => e(Gimbal2, Res::string::p_max, "°", RangeEnd),
        "gimbal2.reverse" => e(Gimbal2, Res::string::p_reverse, "", Switch),

        "safety.arm_deadband" => e(Guvenlik, Res::string::p_arm_deadband, "µs", Slider),
        "safety.failsafe_ms" => e(Guvenlik, Res::string::p_failsafe_ms, "ms", Slider),
        "safety.link_frames" => e(Guvenlik, Res::string::p_link_frames, "", Number),

        "switch.low" => e(Anahtarlar, Res::string::p_switch_low, "µs", Slider),
        "switch.high" => e(Anahtarlar, Res::string::p_switch_high, "µs", Slider),

        "led.brightness" => e(Isiklar, Res::string::p_brightness, "%", Slider),
        "led.blink_ms" => e(Isiklar, Res::string::p_blink_ms, "ms", Slider),
        "led.color.white" => e(Isiklar, Res::string::p_color_white, "", Color),
        "led.color.park" => e(Isiklar, Res::string::p_color_park, "", Color),
        "led.color.brake" => e(Isiklar, Res::string::p_color_brake, "", Color),
        "led.color.amber" => e(Isiklar, Res::string::p_color_amber, "", Color),

        "led.count.fl" => e(KoseLed, Res::string::p_count_fl, "", Number),
        "led.count.fr" => e(KoseLed, Res::string::p_count_fr, "", Number),
        "led.count.rl" => e(KoseLed, Res::string::p_count_rl, "", Number),
        "led.count.rr" => e(KoseLed, Res::string::p_count_rr, "", Number),

        "fan.duty" => e(Fan, Res::string::p_fan_duty, "%", Slider),
        "fan.mode" => e(Fan, Res::string::p_fan_mode, "", FanModePicker),
        "fan.reverse" => e(Fan, Res::string::p_fan_reverse, "", Switch),
        "fan.stop_us" => e(Fan, Res::string::p_fan_stop, "µs", Number),
        "fan.span_us" => e(Fan, Res::string::p_fan_span, "µs", Number),
        "telemetry.rate_hz" => e(Telemetri, Res::string::p_telemetry_rate, "Hz", Number),
        "rx.protocol" => e(Alici, Res::string::p_rx_protocol, "", RxPicker),
        "batt.enabled" => e(Pil, Res::string::p_batt_enabled, "", Switch),
        "batt.ratio" => e(Pil, Res::string::p_batt_ratio, "", Number),

        _ => return role_entry(name),
    };
    Some(en)
}

/// Alıcı protokolü seçeneğinin adı (firmware rx.protocol: 0 otomatik, 1 SBUS, 2 iBUS).
pub fn rx_label(v: i32) -> Option<String> {
    Some(tr(match v {
        0 => Res::string::rx_otomatik(),
        1 => Res::string::rx_sbus(),
        2 => Res::string::rx_ibus(),
        _ => return None,
    }))
}

/// Fan sürüş biçiminin adı (firmware fan.mode: 0 MOSFET PWM, 1 servo darbesi).
pub fn fan_mode_label(v: i32) -> Option<String> {
    Some(tr(match v {
        0 => Res::string::fan_pwm(),
        1 => Res::string::fan_servo(),
        _ => return None,
    }))
}

/// Grubun başlığı.
pub fn group_title(g: Group) -> String {
    tr(match g {
        Group::Direksiyon => Res::string::g_direksiyon(),
        Group::Gaz => Res::string::g_gaz(),
        Group::Gimbal1 => Res::string::g_gimbal1(),
        Group::Gimbal2 => Res::string::g_gimbal2(),
        Group::Guvenlik => Res::string::g_guvenlik(),
        Group::Alici => Res::string::g_alici(),
        Group::Anahtarlar => Res::string::g_anahtarlar(),
        Group::Isiklar => Res::string::g_isiklar(),
        Group::KoseLed => Res::string::g_koseled(),
        Group::Fan => Res::string::g_fan(),
        Group::Pil => Res::string::g_pil(),
        Group::Telemetri => Res::string::g_telemetri(),
        Group::Diger => Res::string::g_diger(),
    })
}

/// Kanal seçicinin metni: 0–15 → "Kanal 1".."Kanal 16", 16 → "Yok".
pub fn channel_label(v: i32) -> String {
    match v {
        16 => tr(Res::string::kanal_yok()), // firmware CH_NONE: atanmamış (ch.arm)
        _ => tr_fmt(Res::string::kanal_n(), &[&(v + 1)]),
    }
}

/// Rol seçicinin metni: 0 "Lamba", 1 "Sinyal", 2 "İkisi"; başka değer `None`.
pub fn role_label(v: i32) -> Option<String> {
    let r = match v {
        0 => Res::string::rol_lamba(),
        1 => Res::string::rol_sinyal(),
        2 => Res::string::rol_ikisi(),
        _ => return None,
    };
    Some(tr(r))
}

/// Firmware'deki 83 ad (test/test_params.c altın tablosu), literal. Kart bağlı değilken Ayarlar
/// iskeleti bunlardan çizilir.
pub const FIRMWARE_NAMES: [&str; 83] = [
    "ch.steer",
    "ch.throttle",
    "ch.lights",
    "ch.turn",
    "ch.gimbal1",
    "ch.gimbal2",
    "ch.arm",
    "steer.trim",
    "steer.min",
    "steer.max",
    "steer.reverse",
    "thr.trim",
    "thr.min",
    "thr.max",
    "thr.reverse",
    "thr.fwd_pct",
    "thr.rev_pct",
    "gimbal1.enabled",
    "gimbal1.trim",
    "gimbal1.min",
    "gimbal1.max",
    "gimbal1.reverse",
    "gimbal2.enabled",
    "gimbal2.trim",
    "gimbal2.min",
    "gimbal2.max",
    "gimbal2.reverse",
    "safety.arm_deadband",
    "safety.failsafe_ms",
    "safety.link_frames",
    "switch.low",
    "switch.high",
    "led.brightness",
    "led.blink_ms",
    "led.color.white",
    "led.color.park",
    "led.color.brake",
    "led.color.amber",
    "led.count.fl",
    "led.count.fr",
    "led.count.rl",
    "led.count.rr",
    "fan.duty",
    "fan.mode",
    "fan.reverse",
    "fan.stop_us",
    "fan.span_us",
    "telemetry.rate_hz",
    "rx.protocol",
    "batt.enabled",
    "batt.ratio",
    "led.role.fl.0",
    "led.role.fl.1",
    "led.role.fl.2",
    "led.role.fl.3",
    "led.role.fl.4",
    "led.role.fl.5",
    "led.role.fl.6",
    "led.role.fl.7",
    "led.role.fr.0",
    "led.role.fr.1",
    "led.role.fr.2",
    "led.role.fr.3",
    "led.role.fr.4",
    "led.role.fr.5",
    "led.role.fr.6",
    "led.role.fr.7",
    "led.role.rl.0",
    "led.role.rl.1",
    "led.role.rl.2",
    "led.role.rl.3",
    "led.role.rl.4",
    "led.role.rl.5",
    "led.role.rl.6",
    "led.role.rl.7",
    "led.role.rr.0",
    "led.role.rr.1",
    "led.role.rr.2",
    "led.role.rr.3",
    "led.role.rr.4",
    "led.role.rr.5",
    "led.role.rr.6",
    "led.role.rr.7",
];

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn min_max_aralik_kaydiricisinda() {
        for (lo, hi, unit) in [
            ("steer.min", "steer.max", "°"),
            ("thr.min", "thr.max", "%"),
            ("gimbal1.min", "gimbal1.max", "°"),
            ("gimbal2.min", "gimbal2.max", "°"),
        ] {
            let (a, b) = (entry(lo).unwrap(), entry(hi).unwrap());
            assert_eq!((a.widget, a.unit), (Widget::RangeStart, unit), "{lo}");
            assert_eq!((b.widget, b.unit), (Widget::RangeEnd, unit), "{hi}");
        }
        assert_eq!(range_partner("steer.min").as_deref(), Some("steer.max"));
        assert_eq!(range_partner("gimbal2.min").as_deref(), Some("gimbal2.max"));
        assert_eq!(range_partner("steer.trim"), None);
        // Trim µs kaydırıcısı olarak kalır.
        assert_eq!(entry("steer.trim").unwrap().widget, Widget::Slider);
    }

    #[test]
    fn katalog_tum_firmware_adlarini_tanir() {
        for name in FIRMWARE_NAMES {
            assert!(entry(name).is_some(), "{name} katalogda yok");
        }
        assert!(entry("gps.foo").is_none());
    }

    #[test]
    fn secici_metinleri_ve_gruplar() {
        assert_eq!(channel_label(0), "Kanal 1");
        assert_eq!(channel_label(15), "Kanal 16");
        assert_eq!(role_label(0).as_deref(), Some("Lamba"));
        assert_eq!(role_label(1).as_deref(), Some("Sinyal"));
        assert_eq!(role_label(2).as_deref(), Some("İkisi"));
        assert_eq!(role_label(3), None);
        let r = entry("led.role.rr.7").unwrap();
        assert_eq!(
            (r.group, r.widget, r.label().as_str()),
            (Group::KoseLed, Widget::RolePicker, "Sağ arka LED 8")
        );
        assert!(entry("led.role.rr.8").is_none());
        assert_eq!(entry("ch.steer").unwrap().widget, Widget::ChannelPicker);
        // Kanal seçicileri kendi işlevinin kartında.
        for (n, g) in [
            ("ch.steer", Group::Direksiyon),
            ("ch.throttle", Group::Gaz),
            ("ch.gimbal1", Group::Gimbal1),
            ("ch.gimbal2", Group::Gimbal2),
            ("ch.lights", Group::Isiklar),
            ("ch.turn", Group::Isiklar),
            ("ch.arm", Group::Guvenlik),
            ("rx.protocol", Group::Alici),
            ("batt.enabled", Group::Pil),
            ("batt.ratio", Group::Pil),
        ] {
            assert_eq!(entry(n).unwrap().group, g, "{n}");
        }
        assert_eq!(entry("rx.protocol").unwrap().widget, Widget::RxPicker);
        assert_eq!(rx_label(0).as_deref(), Some("Otomatik"));
        assert_eq!(rx_label(2).as_deref(), Some("iBUS"));
        assert_eq!(rx_label(3), None);
        assert_eq!(group_title(Group::Alici), "Alıcı");
        // Fan sürüş biçimi: MOSFET'li fan ya da servo devresi.
        assert_eq!(entry("fan.mode").unwrap().group, Group::Fan);
        assert_eq!(entry("fan.mode").unwrap().widget, Widget::FanModePicker);
        assert_eq!(entry("fan.reverse").unwrap().widget, Widget::Switch);
        assert_eq!(fan_mode_label(0).as_deref(), Some("PWM (MOSFET)"));
        assert_eq!(fan_mode_label(1).as_deref(), Some("Servo sinyali"));
        assert_eq!(fan_mode_label(2), None);
        let stop = entry("fan.stop_us").unwrap();
        assert_eq!((stop.group, stop.widget, stop.label().as_str()), (Group::Fan, Widget::Number, "Başlangıç darbesi (servo)"));
        assert_eq!(entry("fan.span_us").unwrap().widget, Widget::Number);
        assert_eq!(group_title(Group::Guvenlik), "Güvenlik");
    }
}
