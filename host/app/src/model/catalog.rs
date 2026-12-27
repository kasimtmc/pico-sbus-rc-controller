//! Sunum tablosu: her parametrenin grubu, Türkçe etiketi, birimi ve bileşeni.
//! Tip ve aralık burada tutulmaz; her zaman karttan ya da profilden gelir.

/// Ayarlar sayfasındaki gruplar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Direksiyon,
    Gaz,
    Gimbal1,
    Gimbal2,
    Guvenlik,
    Anahtarlar,
    Isiklar,
    KoseLed,
    Fan,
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
    Number,
}

/// Bir parametrenin sunumu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub group: Group,
    pub label: &'static str,
    pub unit: &'static str,
    pub widget: Widget,
}

const fn e(group: Group, label: &'static str, unit: &'static str, widget: Widget) -> Entry {
    Entry {
        group,
        label,
        unit,
        widget,
    }
}

/// Köşe LED rol etiketleri: [köşe][piksel], köşe sırası fl, fr, rl, rr.
const ROLE_LABELS: [[&str; 8]; 4] = [
    [
        "Sol ön LED 1",
        "Sol ön LED 2",
        "Sol ön LED 3",
        "Sol ön LED 4",
        "Sol ön LED 5",
        "Sol ön LED 6",
        "Sol ön LED 7",
        "Sol ön LED 8",
    ],
    [
        "Sağ ön LED 1",
        "Sağ ön LED 2",
        "Sağ ön LED 3",
        "Sağ ön LED 4",
        "Sağ ön LED 5",
        "Sağ ön LED 6",
        "Sağ ön LED 7",
        "Sağ ön LED 8",
    ],
    [
        "Sol arka LED 1",
        "Sol arka LED 2",
        "Sol arka LED 3",
        "Sol arka LED 4",
        "Sol arka LED 5",
        "Sol arka LED 6",
        "Sol arka LED 7",
        "Sol arka LED 8",
    ],
    [
        "Sağ arka LED 1",
        "Sağ arka LED 2",
        "Sağ arka LED 3",
        "Sağ arka LED 4",
        "Sağ arka LED 5",
        "Sağ arka LED 6",
        "Sağ arka LED 7",
        "Sağ arka LED 8",
    ],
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
    Some(e(Group::KoseLed, ROLE_LABELS[c][i], "", Widget::RolePicker))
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

/// Bilinen parametrenin sunumu; tanınmayan ad için `None` (arayüz onu "Diğer"e koyar).
pub fn entry(name: &str) -> Option<Entry> {
    use Group::*;
    use Widget::*;
    let en = match name {
        // Kanal seçicileri kendi işlevinin kartında (kartta ilk sırada: firmware sırası).
        "ch.steer" => e(Direksiyon, "Kanal", "", ChannelPicker),
        "ch.throttle" => e(Gaz, "Kanal", "", ChannelPicker),
        "ch.lights" => e(Isiklar, "Far kanalı", "", ChannelPicker),
        "ch.turn" => e(Isiklar, "Sinyal kanalı", "", ChannelPicker),
        "ch.gimbal1" => e(Gimbal1, "Kanal", "", ChannelPicker),
        "ch.gimbal2" => e(Gimbal2, "Kanal", "", ChannelPicker),

        "steer.trim" => e(Direksiyon, "Orta ayarı (trim)", "µs", Slider),
        "steer.min" => e(Direksiyon, "En kısa darbe", "µs", Slider),
        "steer.max" => e(Direksiyon, "En uzun darbe", "µs", Slider),
        "steer.reverse" => e(Direksiyon, "Ters yön", "", Switch),

        "thr.trim" => e(Gaz, "Orta ayarı (trim)", "µs", Slider),
        "thr.min" => e(Gaz, "En kısa darbe", "µs", Slider),
        "thr.max" => e(Gaz, "En uzun darbe", "µs", Slider),
        "thr.reverse" => e(Gaz, "Ters yön", "", Switch),
        "thr.fwd_pct" => e(Gaz, "İleri gaz sınırı", "%", Slider),
        "thr.rev_pct" => e(Gaz, "Geri gaz sınırı", "%", Slider),

        "gimbal1.enabled" => e(Gimbal1, "Etkin", "", Switch),
        "gimbal1.trim" => e(Gimbal1, "Orta ayarı (trim)", "µs", Slider),
        "gimbal1.min" => e(Gimbal1, "En kısa darbe", "µs", Slider),
        "gimbal1.max" => e(Gimbal1, "En uzun darbe", "µs", Slider),
        "gimbal1.reverse" => e(Gimbal1, "Ters yön", "", Switch),

        "gimbal2.enabled" => e(Gimbal2, "Etkin", "", Switch),
        "gimbal2.trim" => e(Gimbal2, "Orta ayarı (trim)", "µs", Slider),
        "gimbal2.min" => e(Gimbal2, "En kısa darbe", "µs", Slider),
        "gimbal2.max" => e(Gimbal2, "En uzun darbe", "µs", Slider),
        "gimbal2.reverse" => e(Gimbal2, "Ters yön", "", Switch),

        "safety.arm_deadband" => e(Guvenlik, "Kurma ölü bölgesi", "µs", Slider),
        "safety.failsafe_ms" => e(Guvenlik, "Failsafe gecikmesi", "ms", Slider),
        "safety.link_frames" => e(Guvenlik, "Bağlantı için gereken çerçeve", "", Number),

        "switch.low" => e(Anahtarlar, "Alt eşik", "µs", Slider),
        "switch.high" => e(Anahtarlar, "Üst eşik", "µs", Slider),

        "led.brightness" => e(Isiklar, "Parlaklık", "%", Slider),
        "led.blink_ms" => e(Isiklar, "Sinyal yanıp sönme süresi", "ms", Slider),
        "led.color.white" => e(Isiklar, "Far rengi", "", Color),
        "led.color.park" => e(Isiklar, "Park lambası rengi", "", Color),
        "led.color.brake" => e(Isiklar, "Fren lambası rengi", "", Color),
        "led.color.amber" => e(Isiklar, "Sinyal rengi", "", Color),

        "led.count.fl" => e(KoseLed, "Sol ön LED sayısı", "", Number),
        "led.count.fr" => e(KoseLed, "Sağ ön LED sayısı", "", Number),
        "led.count.rl" => e(KoseLed, "Sol arka LED sayısı", "", Number),
        "led.count.rr" => e(KoseLed, "Sağ arka LED sayısı", "", Number),

        "fan.duty" => e(Fan, "Fan gücü", "%", Slider),
        "telemetry.rate_hz" => e(Telemetri, "Durum gönderme hızı", "Hz", Number),

        _ => return role_entry(name),
    };
    Some(en)
}

/// Grubun başlığı.
pub fn group_title(g: Group) -> &'static str {
    match g {
        Group::Direksiyon => "Direksiyon",
        Group::Gaz => "Gaz",
        Group::Gimbal1 => "Gimbal 1",
        Group::Gimbal2 => "Gimbal 2",
        Group::Guvenlik => "Güvenlik",
        Group::Anahtarlar => "Anahtarlar",
        Group::Isiklar => "Işıklar",
        Group::KoseLed => "Köşe LED'leri",
        Group::Fan => "Fan",
        Group::Telemetri => "Telemetri",
        Group::Diger => "Diğer",
    }
}

/// Kanal seçicinin metni: 0–15 → "Kanal 1".."Kanal 16".
pub fn channel_label(v: i32) -> String {
    format!("Kanal {}", v + 1)
}

/// Rol seçicinin metni: 0 "Lamba", 1 "Sinyal", 2 "İkisi"; başka değer `None`.
pub fn role_label(v: i32) -> Option<&'static str> {
    match v {
        0 => Some("Lamba"),
        1 => Some("Sinyal"),
        2 => Some("İkisi"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Firmware'deki 75 ad (test/test_params.c altın tablosu), literal.
    const FIRMWARE_NAMES: [&str; 75] = [
        "ch.steer",
        "ch.throttle",
        "ch.lights",
        "ch.turn",
        "ch.gimbal1",
        "ch.gimbal2",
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
        "telemetry.rate_hz",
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

    #[test]
    fn katalog_tum_firmware_adlarini_tanir() {
        for name in FIRMWARE_NAMES {
            assert!(entry(name).is_some(), "{name} katalogda yok");
        }
        assert_eq!(entry("gps.foo"), None);
    }

    #[test]
    fn secici_metinleri_ve_gruplar() {
        assert_eq!(channel_label(0), "Kanal 1");
        assert_eq!(channel_label(15), "Kanal 16");
        assert_eq!(role_label(0), Some("Lamba"));
        assert_eq!(role_label(1), Some("Sinyal"));
        assert_eq!(role_label(2), Some("İkisi"));
        assert_eq!(role_label(3), None);
        let r = entry("led.role.rr.7").unwrap();
        assert_eq!(
            (r.group, r.widget, r.label),
            (Group::KoseLed, Widget::RolePicker, "Sağ arka LED 8")
        );
        assert_eq!(entry("led.role.rr.8"), None);
        assert_eq!(entry("ch.steer").unwrap().widget, Widget::ChannelPicker);
        // Kanal seçicileri kendi işlevinin kartında.
        for (n, g) in [
            ("ch.steer", Group::Direksiyon),
            ("ch.throttle", Group::Gaz),
            ("ch.gimbal1", Group::Gimbal1),
            ("ch.gimbal2", Group::Gimbal2),
            ("ch.lights", Group::Isiklar),
            ("ch.turn", Group::Isiklar),
        ] {
            assert_eq!(entry(n).unwrap().group, g, "{n}");
        }
        assert_eq!(group_title(Group::Guvenlik), "Güvenlik");
    }
}
