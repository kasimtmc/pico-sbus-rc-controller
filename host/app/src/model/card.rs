//! Karttan okunan parametreler ve değerlerin metin biçimi.

use crate::i18n::{tr, tr_in, Lang};
use crate::Res;
use kompoz::resources::StringResource;
use picolink::{ParamDesc, ParamType};
use std::collections::HashMap;

/// Kartın bildirdiği parametre tanımları ve son bilinen değerleri (kimliğe göre).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardParams {
    pub descs: Vec<ParamDesc>,
    pub values: HashMap<u16, i32>,
}

impl CardParams {
    /// Ada göre tanım ve değer; ad yoksa ya da değeri henüz okunmadıysa `None`.
    pub fn by_name(&self, name: &str) -> Option<(&ParamDesc, i32)> {
        let d = self.descs.iter().find(|d| d.name == name)?;
        let v = *self.values.get(&d.id)?;
        Some((d, v))
    }
}

/// Değerin arayüzdeki metni: bool → açık/kapalı (şu anki dilde), rgb → `#RRGGBB`, diğerleri
/// ondalık.
pub fn format_value(ty: ParamType, v: i32) -> String {
    match ty {
        ParamType::Bool => tr(if v != 0 {
            Res::string::deger_acik()
        } else {
            Res::string::deger_kapali()
        }),
        ParamType::Rgb => format!("#{:06X}", v & 0xFF_FFFF),
        _ => v.to_string(),
    }
}

/// [`format_value`]'nun tersi. Tipin kendi sınırları dışındaki sayı `None`; kartın
/// min/max aralığı burada denetlenmez.
pub fn parse_value(ty: ParamType, s: &str) -> Option<i32> {
    let s = s.trim();
    match ty {
        // İki dilin yazısı da kabul edilir.
        ParamType::Bool => {
            let is = |r: fn() -> StringResource| {
                [Lang::Tr, Lang::En].iter().any(|&l| tr_in(l, r()) == s)
            };
            if s == "1" || is(Res::string::deger_acik) {
                Some(1)
            } else if s == "0" || is(Res::string::deger_kapali) {
                Some(0)
            } else {
                None
            }
        }
        ParamType::Rgb => {
            let hex = s.strip_prefix('#')?;
            if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            i32::from_str_radix(hex, 16).ok()
        }
        ParamType::U8 => s.parse::<u8>().ok().map(i32::from),
        ParamType::I16 => s.parse::<i16>().ok().map(i32::from),
        ParamType::U16 => s.parse::<u16>().ok().map(i32::from),
        ParamType::Other(_) => s.parse::<i32>().ok(),
    }
}

/// Profil dosyasındaki tip adı (`bool|u8|i16|u16|rgb`); bilinmeyen tip için `"other"`.
pub fn type_name(ty: ParamType) -> &'static str {
    match ty {
        ParamType::Bool => "bool",
        ParamType::U8 => "u8",
        ParamType::I16 => "i16",
        ParamType::U16 => "u16",
        ParamType::Rgb => "rgb",
        ParamType::Other(_) => "other",
    }
}

/// [`type_name`]'in tersi; yalnız beş bilinen ad kabul edilir.
pub fn type_from_name(s: &str) -> Option<ParamType> {
    match s {
        "bool" => Some(ParamType::Bool),
        "u8" => Some(ParamType::U8),
        "i16" => Some(ParamType::I16),
        "u16" => Some(ParamType::U16),
        "rgb" => Some(ParamType::Rgb),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use picolink::ParamType;

    #[test]
    fn format_parse_gidis_donus() {
        let cases: &[(ParamType, &[i32])] = &[
            (ParamType::Bool, &[0, 1]),
            (ParamType::U8, &[0, 15, 255]),
            (ParamType::I16, &[-500, 0, 500]),
            (ParamType::U16, &[1000, 1500, 2000]),
            (ParamType::Rgb, &[0, 0xFF8000, 0xFFFFFF]),
        ];
        for (ty, vals) in cases {
            for &v in *vals {
                assert_eq!(
                    parse_value(*ty, &format_value(*ty, v)),
                    Some(v),
                    "{ty:?} {v}"
                );
            }
        }
        assert_eq!(parse_value(ParamType::Rgb, "#ff8000"), Some(0xFF8000));
        assert_eq!(parse_value(ParamType::Rgb, "ff8000"), None);
    }

    #[test]
    fn tip_adlari_ve_sinirlar() {
        for ty in [
            ParamType::Bool,
            ParamType::U8,
            ParamType::I16,
            ParamType::U16,
            ParamType::Rgb,
        ] {
            assert_eq!(type_from_name(type_name(ty)), Some(ty));
        }
        assert_eq!(type_from_name("other"), None);
        assert_eq!(format_value(ParamType::Bool, 1), "açık");
        assert_eq!(format_value(ParamType::Bool, 0), "kapalı");
        assert_eq!(format_value(ParamType::Rgb, 0x0000FF), "#0000FF");
        assert_eq!(parse_value(ParamType::U8, "256"), None);
        assert_eq!(parse_value(ParamType::I16, "-501"), Some(-501));
        assert_eq!(parse_value(ParamType::Rgb, "#12345"), None);
        assert_eq!(parse_value(ParamType::Rgb, "#+12345"), None);
    }

    #[test]
    fn by_name_tanim_ve_deger() {
        let d = picolink::ParamDesc {
            id: 71,
            ty: ParamType::U16,
            min: 100,
            max: 2000,
            default: 500,
            name: "led.blink_ms".into(),
        };
        let mut c = CardParams {
            descs: vec![d],
            values: HashMap::new(),
        };
        assert!(c.by_name("led.blink_ms").is_none(), "değer okunmadan None");
        c.values.insert(71, 600);
        let (desc, v) = c.by_name("led.blink_ms").unwrap();
        assert_eq!((desc.id, v), (71, 600));
        assert!(c.by_name("yok").is_none());
    }
}
