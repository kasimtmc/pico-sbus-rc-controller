//! Kullanıcıya gösterilen hata ve durum metinleri.

use super::profile::DiffItem;
use crate::i18n::{tr, tr_fmt};
use crate::Res;
use picolink::{Error, FlashStep, LinkState, NackCode};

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
    use picolink::NackCode;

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
