//! Kullanıcıya gösterilen hata ve durum metinleri.

use super::profile::DiffItem;
use picolink::{Error, FlashStep, LinkState, NackCode};

/// Kartın reddetme kodunun metni.
pub fn nack_text(c: NackCode) -> String {
    match c {
        NackCode::Armed => "Araç hareket halinde: gazı ortala".to_string(),
        NackCode::InvalidCombo => {
            "Bu değer diğer ayarlarla çelişiyor (ör. min, max'tan büyük)".to_string()
        }
        NackCode::OutOfRange => "Değer aralık dışında".to_string(),
        NackCode::FlashFail => "Flash'a yazılamadı".to_string(),
        NackCode::NotInConfig => "Ayar moduna girilemedi".to_string(),
        NackCode::UnknownMsg => "Kart bu isteği tanımıyor".to_string(),
        NackCode::BadLen => "Kart isteği okuyamadı (uzunluk hatalı)".to_string(),
        NackCode::BadId => "Kart bu parametreyi tanımıyor".to_string(),
        NackCode::Other(code) => format!("Kart isteği reddetti (kod {code})"),
    }
}

const PERMISSION_HINT: &str = "Linux'ta kullanıcınızı seri port grubuna ekleyin \
(Debian/Ubuntu: dialout, Arch: uucp): sudo usermod -aG dialout $USER, sonra oturumu kapatıp açın.";

/// Seri port izni için Linux grup ipucu (bağlantı şeridinde de gösterilir).
pub fn permission_hint() -> &'static str {
    PERMISSION_HINT
}

fn is_permission(msg: &str) -> bool {
    let m = msg.to_lowercase();
    m.contains("izin") || m.contains("permission")
}

fn with_hint(base: String, permission: bool) -> String {
    if permission {
        format!("{base}. {PERMISSION_HINT}")
    } else {
        base
    }
}

/// picolink hatasının Türkçe metni. Seri port ya da G/Ç hatası izinle ilgiliyse
/// Linux grup ipucu eklenir.
pub fn error_text(e: &Error) -> String {
    match e {
        Error::Io(err) => {
            let msg = err.to_string();
            let perm = err.kind() == std::io::ErrorKind::PermissionDenied || is_permission(&msg);
            with_hint(format!("G/Ç hatası: {msg}"), perm)
        }
        Error::Serial(err) => {
            let msg = err.to_string();
            let perm = is_permission(&msg);
            with_hint(format!("Seri port hatası: {msg}"), perm)
        }
        Error::Timeout => "Kart yanıt vermedi (zaman aşımı)".to_string(),
        Error::Disconnected => "Kartla bağlantı koptu".to_string(),
        Error::Nack(c) => nack_text(*c),
        Error::Unexpected(_) => "Karttan beklenmeyen bir yanıt geldi".to_string(),
        Error::ProtoMismatch { device, host } => format!(
            "Kartın protokol sürümü ({device}.x) bu uygulamanınkiyle ({host}.x) uyumsuz: \
             firmware'i ya da uygulamayı güncelleyin"
        ),
        Error::Uf2(msg) => format!("Geçersiz UF2 dosyası: {msg}"),
        Error::Other(msg) => msg.clone(),
    }
}

/// Firmware güncellemesinin hata metni. Kart yeni firmware'le geri gelip başka protokol
/// ana sürümü konuşuyorsa yükleme olmuştur: bu söylenir (picoctl'deki gibi).
pub fn flash_error_text(e: &Error) -> String {
    match e {
        Error::ProtoMismatch { device, host } => format!(
            "Yükleme tamam, kart geri geldi ama protokol uyumsuz: kartın protokolü {device}.x, \
             bu uygulamanınki {host}.x; uygulamayı ya da firmware'i güncelleyin"
        ),
        e => error_text(e),
    }
}

/// Alıcı bağlantı durumunun metni.
pub fn link_text(l: LinkState) -> &'static str {
    match l {
        LinkState::None => "Alıcı sinyali yok",
        LinkState::Ok => "Bağlı",
        LinkState::Failsafe => "Failsafe: sinyal kayboldu",
        LinkState::Other(_) => "Bilinmeyen durum",
    }
}

/// Firmware güncelleme adımının metni.
pub fn flash_step_text(s: &FlashStep) -> String {
    match s {
        FlashStep::Checking => "UF2 denetleniyor".to_string(),
        FlashStep::EnteringBootselProtocol => "BOOTSEL'e alınıyor".to_string(),
        FlashStep::EnteringBootsel1200 => "BOOTSEL'e alınıyor (1200 baud)".to_string(),
        FlashStep::WaitingForButton => "BOOTSEL'e basılı tutarak kartı tak (30 sn)".to_string(),
        FlashStep::WaitingForDrive => "RP2350 sürücüsü bekleniyor".to_string(),
        FlashStep::Copying(_) => "Kopyalanıyor".to_string(),
        FlashStep::WaitingForBoard => "Kart bekleniyor".to_string(),
        FlashStep::Done(d) => format!("Güncellendi: fw {}", d.fw_version),
    }
}

/// Profil uygulandı ama kaydedilemedi: bildirimdeki neden. Neden gelmediyse boş kalmaz.
pub fn save_failed_reason(why: Option<String>) -> String {
    match why {
        Some(t) if !t.trim().is_empty() => t,
        _ => "kart kaydetmeyi onaylamadı".to_string(),
    }
}

/// Profil uygulanırken atlanan parametrenin nedeni; `Change` atlanmaz (`None`).
pub fn skipped_text(item: &DiffItem) -> Option<(String, String)> {
    let (name, why) = match item {
        DiffItem::Change { .. } => return None,
        DiffItem::UnknownOnCard(n) => (n, "kartta yok".to_string()),
        DiffItem::TypeMismatch(n) => (n, "tipi karttakinden farklı ya da değeri bozuk".to_string()),
        DiffItem::UnreadOnCard(n) => (n, "kartın değeri okunamadı".to_string()),
        DiffItem::OutOfRange {
            name,
            value,
            min,
            max,
        } => (
            name,
            format!("{value}, kartın aralığı dışında ({min} … {max})"),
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
