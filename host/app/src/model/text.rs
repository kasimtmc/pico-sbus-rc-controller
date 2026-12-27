//! Kullanıcıya gösterilen hata ve durum metinleri.

use super::profile::DiffItem;
use crate::i18n::{tr, tr_fmt};
use crate::Res;
use picolink::{Error, FlashStep, LinkState, NackCode, RxInfo, RxProto};

/// Kartın reddetme kodunun metni.
pub fn nack_text(c: NackCode) -> String {
    let r = match c {
        NackCode::Armed => Res::string::nack_armed(),
        NackCode::InvalidCombo => Res::string::nack_invalid_combo(),
        NackCode::OutOfRange => Res::string::nack_out_of_range(),
        NackCode::FlashFail => Res::string::nack_flash_fail(),
        NackCode::NotInConfig => Res::string::nack_not_in_config(),
        NackCode::UnknownMsg => Res::string::nack_unknown_msg(),
        NackCode::BadLen => Res::string::nack_bad_len(),
        NackCode::BadId => Res::string::nack_bad_id(),
        NackCode::Other(code) => return tr_fmt(Res::string::nack_other(), &[&i32::from(code)]),
    };
    tr(r)
}

/// Seri port izni için Linux grup ipucu (bağlantı şeridinde de gösterilir).
pub fn permission_hint() -> String {
    tr(Res::string::izin_ipucu())
}

fn is_permission(msg: &str) -> bool {
    let m = msg.to_lowercase();
    m.contains("izin") || m.contains("permission")
}

fn with_hint(base: String, permission: bool) -> String {
    if permission {
        format!("{base}. {}", permission_hint())
    } else {
        base
    }
}

/// picolink hatasının metni. Seri port ya da G/Ç hatası izinle ilgiliyse Linux grup ipucu
/// eklenir.
pub fn error_text(e: &Error) -> String {
    match e {
        Error::Io(err) => {
            let msg = err.to_string();
            let perm = err.kind() == std::io::ErrorKind::PermissionDenied || is_permission(&msg);
            with_hint(tr_fmt(Res::string::hata_gc(), &[&msg]), perm)
        }
        Error::Serial(err) => {
            let msg = err.to_string();
            let perm = is_permission(&msg);
            with_hint(tr_fmt(Res::string::hata_seri(), &[&msg]), perm)
        }
        Error::Timeout => tr(Res::string::hata_zaman_asimi()),
        Error::Disconnected => tr(Res::string::hata_koptu()),
        Error::Nack(c) => nack_text(*c),
        Error::Unexpected(_) => tr(Res::string::hata_beklenmeyen()),
        Error::ProtoMismatch { device, host } => tr_fmt(
            Res::string::hata_protokol(),
            &[&i32::from(*device), &i32::from(*host)],
        ),
        Error::Uf2(msg) => tr_fmt(Res::string::hata_uf2(), &[msg]),
        Error::Other(msg) => msg.clone(),
    }
}

/// Firmware güncellemesinin hata metni. Kart yeni firmware'le geri gelip başka protokol
/// ana sürümü konuşuyorsa yükleme olmuştur: bu söylenir (picoctl'deki gibi).
pub fn flash_error_text(e: &Error) -> String {
    match e {
        Error::ProtoMismatch { device, host } => tr_fmt(
            Res::string::hata_yukleme_protokol(),
            &[&i32::from(*device), &i32::from(*host)],
        ),
        e => error_text(e),
    }
}

/// Alıcı bağlantı durumunun metni.
pub fn link_text(l: LinkState) -> String {
    tr(match l {
        LinkState::None => Res::string::alici_yok(),
        LinkState::Ok => Res::string::alici_bagli(),
        LinkState::Failsafe => Res::string::alici_failsafe(),
        LinkState::Other(_) => Res::string::alici_bilinmeyen(),
    })
}

/// Kartın çözdüğü alıcı protokolü; eski firmware'de "—".
pub fn rx_text(x: Option<RxInfo>) -> String {
    let Some(x) = x else { return tr(Res::string::deger_yok()) };
    tr(match x.proto {
        RxProto::Sbus => Res::string::rx_sbus(),
        RxProto::Ibus => Res::string::rx_ibus(),
        RxProto::None | RxProto::Other(_) => Res::string::rx_araniyor(),
    })
}

/// Ondalık sayı, dilin ayırıcısıyla (`scale`: bölen, ör. 1000 → üç basamak).
fn decimal(v: i32, scale: i32, digits: usize) -> String {
    let sign = if v < 0 { "-" } else { "" };
    let a = v.abs();
    let frac = a % scale * 10i32.pow(digits as u32);
    let frac = (frac + scale / 2) / scale;
    let (int, frac) = if frac >= 10i32.pow(digits as u32) { (a / scale + 1, 0) } else { (a / scale, frac) };
    format!("{sign}{int}{}{frac:0digits$}", tr(Res::string::ondalik_ayirici()))
}

/// Pil voltajı ("7,42 V"); ölçüm kapalıysa "kapalı", eski firmware'de "—".
pub fn batt_text(x: Option<RxInfo>) -> String {
    match x {
        None => tr(Res::string::deger_yok()),
        Some(RxInfo { batt_mv: None, .. }) => tr(Res::string::deger_kapali()),
        Some(RxInfo { batt_mv: Some(mv), .. }) => format!("{} V", decimal(mv as i32, 1000, 2)),
    }
}

/// Kart sıcaklığı ("35,1 °C"); eski firmware'de "—".
pub fn temp_text(x: Option<RxInfo>) -> String {
    match x {
        None => tr(Res::string::deger_yok()),
        Some(x) => format!("{} °C", decimal(x.temp_dc as i32, 10, 1)),
    }
}

/// Firmware güncelleme adımının metni.
pub fn flash_step_text(s: &FlashStep) -> String {
    let r = match s {
        FlashStep::Checking => Res::string::adim_denetleniyor(),
        FlashStep::EnteringBootselProtocol => Res::string::adim_bootsel(),
        FlashStep::EnteringBootsel1200 => Res::string::adim_bootsel_1200(),
        FlashStep::WaitingForButton => Res::string::adim_dugme(),
        FlashStep::WaitingForDrive => Res::string::adim_surucu(),
        FlashStep::Copying(_) => Res::string::adim_kopyalaniyor(),
        FlashStep::WaitingForBoard => Res::string::adim_kart_bekleniyor(),
        FlashStep::Done(d) => return tr_fmt(Res::string::adim_guncellendi(), &[&d.fw_version]),
    };
    tr(r)
}

/// Profil uygulandı ama kaydedilemedi: bildirimdeki neden. Neden gelmediyse boş kalmaz.
pub fn save_failed_reason(why: Option<String>) -> String {
    match why {
        Some(t) if !t.trim().is_empty() => t,
        _ => tr(Res::string::kayit_onaylanmadi()),
    }
}

/// Profil uygulanırken atlanan parametrenin nedeni; `Change` atlanmaz (`None`).
pub fn skipped_text(item: &DiffItem) -> Option<(String, String)> {
    let (name, why) = match item {
        DiffItem::Change { .. } => return None,
        DiffItem::UnknownOnCard(n) => (n, tr(Res::string::atla_kartta_yok())),
        DiffItem::TypeMismatch(n) => (n, tr(Res::string::atla_tip())),
        DiffItem::UnreadOnCard(n) => (n, tr(Res::string::atla_okunamadi())),
        DiffItem::OutOfRange {
            name,
            value,
            min,
            max,
        } => (
            name,
            tr_fmt(Res::string::atla_aralik(), &[value, min, max]),
        ),
    };
    Some((name.clone(), why))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{tr_in, Lang};
    use picolink::NackCode;

    #[test]
    fn alici_ve_pil_metni() {
        use picolink::{RxInfo, RxProto};
        let x = |proto, batt_mv, temp_dc| Some(RxInfo { proto, batt_mv, temp_dc });
        assert_eq!(rx_text(x(RxProto::Ibus, None, 0)), "iBUS");
        assert_eq!(rx_text(x(RxProto::Sbus, None, 0)), "SBUS");
        assert_eq!(rx_text(x(RxProto::None, None, 0)), "Aranıyor");
        assert_eq!(rx_text(None), "—"); // eski firmware
        assert_eq!(batt_text(x(RxProto::Sbus, Some(7420), 0)), "7,42 V");
        assert_eq!(batt_text(x(RxProto::Sbus, Some(12005), 0)), "12,01 V");
        assert_eq!(batt_text(x(RxProto::Sbus, None, 0)), "kapalı");
        assert_eq!(batt_text(None), "—");
        assert_eq!(temp_text(x(RxProto::Sbus, None, 351)), "35,1 °C");
        assert_eq!(temp_text(x(RxProto::Sbus, None, -5)), "-0,5 °C");
        assert_eq!(tr_in(Lang::En, Res::string::ondalik_ayirici()), ".");
    }

    #[test]
    fn guncelleme_adimlari() {
        assert_eq!(
            flash_step_text(&FlashStep::EnteringBootselProtocol),
            "BOOTSEL'e alınıyor"
        );
        assert_eq!(
            flash_step_text(&FlashStep::WaitingForButton),
            "BOOTSEL'e basılı tutarak kartı tak (30 sn)"
        );
        assert_eq!(
            flash_step_text(&FlashStep::Copying("/mnt/RP2350".into())),
            "Kopyalanıyor"
        );
        assert_eq!(
            flash_step_text(&FlashStep::WaitingForBoard),
            "Kart bekleniyor"
        );
        let info = picolink::DeviceInfo {
            proto_major: 1,
            proto_minor: 0,
            fw_version: "0.2.1".into(),
            board: "pico2".into(),
            param_count: 0,
            features: 0,
            reset_reason: 0,
        };
        assert_eq!(
            flash_step_text(&FlashStep::Done(info)),
            "Güncellendi: fw 0.2.1"
        );
    }

    #[test]
    fn atlanan_nedenleri() {
        assert_eq!(
            skipped_text(&DiffItem::UnreadOnCard("a.b".into())),
            Some(("a.b".into(), "kartın değeri okunamadı".into()))
        );
        assert!(skipped_text(&DiffItem::UnknownOnCard("x".into())).is_some());
        assert!(skipped_text(&DiffItem::Change {
            name: "x".into(),
            id: 1,
            card: 0,
            profile: 1
        })
        .is_none());
    }

    #[test]
    fn guncelleme_hatasi_metni() {
        let t = flash_error_text(&Error::ProtoMismatch { device: 2, host: 1 });
        assert!(
            t.starts_with("Yükleme tamam, kart geri geldi ama protokol uyumsuz: "),
            "{t}"
        );
        assert!(t.contains("2.x") && t.contains("1.x"), "{t}");
        assert_eq!(
            flash_error_text(&Error::Timeout),
            error_text(&Error::Timeout)
        );
    }

    #[test]
    fn nack_metinleri() {
        assert_eq!(
            nack_text(NackCode::Armed),
            "Araç hareket halinde: gazı ortala"
        );
    }

    #[test]
    fn diger_metinler() {
        assert_eq!(nack_text(NackCode::OutOfRange), "Değer aralık dışında");
        assert_eq!(nack_text(NackCode::FlashFail), "Flash'a yazılamadı");
        assert_eq!(
            nack_text(NackCode::InvalidCombo),
            "Bu değer diğer ayarlarla çelişiyor (ör. min, max'tan büyük)"
        );
        assert_eq!(nack_text(NackCode::NotInConfig), "Ayar moduna girilemedi");
        let perm = picolink::Error::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert!(error_text(&perm).contains("usermod"));
        let other = picolink::Error::Io(std::io::Error::other("kablo"));
        assert!(!error_text(&other).contains("usermod"));
        assert_eq!(
            error_text(&picolink::Error::Nack(NackCode::Armed)),
            nack_text(NackCode::Armed)
        );
        assert_eq!(link_text(picolink::LinkState::Ok), "Bağlı");
    }
}
