//! Profil dosyaları: biçim, saklama, karta göre fark ve uygulama sırası.

use super::card::{format_value, parse_value, type_from_name, type_name, CardParams};
use super::catalog::{bound_of, Bound};
use crate::i18n::{tr, tr_fmt};
use crate::Res;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// Desteklenen tek dosya sürümü.
const SURUM: u32 = 1;

/// Diskte saklanan profil (`surum` 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub surum: u32,
    pub ad: String,
    /// RFC 3339 oluşturma zamanı.
    pub olusturma: String,
    pub firmware: String,
    pub parametreler: BTreeMap<String, ProfileParam>,
}

/// Bir parametrenin profildeki kaydı. rgb için `deger` `"#RRGGBB"` metni, diğerleri sayı.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileParam {
    pub deger: Value,
    pub tip: String,
    pub min: i32,
    pub max: i32,
    pub varsayilan: i32,
}

impl ProfileParam {
    fn value(&self) -> Option<i32> {
        let ty = type_from_name(&self.tip)?;
        match &self.deger {
            Value::Number(n) => n.as_i64().and_then(|v| i32::try_from(v).ok()),
            Value::String(s) => parse_value(ty, s),
            _ => None,
        }
        // rgb yalnız metin, diğer tipler yalnız sayı olabilir.
        .filter(|_| matches!(self.deger, Value::String(_)) == (self.tip == "rgb"))
    }
}

impl Profile {
    /// Kartın tanımlı ve değeri okunmuş tüm parametrelerinden profil üretir.
    pub fn from_card(ad: &str, fw: &str, card: &CardParams, now_rfc3339: &str) -> Profile {
        let mut parametreler = BTreeMap::new();
        for d in &card.descs {
            let Some(&v) = card.values.get(&d.id) else {
                continue;
            };
            let tip = type_name(d.ty);
            let deger = if tip == "rgb" {
                Value::String(format_value(d.ty, v))
            } else {
                Value::from(v)
            };
            parametreler.insert(
                d.name.clone(),
                ProfileParam {
                    deger,
                    tip: tip.to_string(),
                    min: d.min,
                    max: d.max,
                    varsayilan: d.default,
                },
            );
        }
        Profile {
            surum: SURUM,
            ad: ad.to_string(),
            olusturma: now_rfc3339.to_string(),
            firmware: fw.to_string(),
            parametreler,
        }
    }

    /// Parametrenin sayısal değeri; yoksa ya da değeri/tipi bozuksa `None`.
    pub fn value_of(&self, name: &str) -> Option<i32> {
        self.parametreler.get(name)?.value()
    }

    /// Profilin kendi tanımlarıyla kart görünümü (kartsız düzenleme için). Kimlik, parametrenin
    /// profildeki sırasıdır; tipi ya da değeri bozuk kayıt atlanır.
    pub fn as_card(&self) -> CardParams {
        let mut card = CardParams::default();
        for (i, (name, pp)) in self.parametreler.iter().enumerate() {
            let (Some(ty), Some(v)) = (type_from_name(&pp.tip), pp.value()) else {
                continue;
            };
            let id = i as u16;
            card.descs.push(picolink::ParamDesc {
                id,
                ty,
                min: pp.min,
                max: pp.max,
                default: pp.varsayilan,
                name: name.clone(),
            });
            card.values.insert(id, v);
        }
        card
    }

    /// Parametrenin değerini profilin kendi tipine göre yazar; parametre yoksa ya da tipi
    /// bilinmiyorsa false.
    pub fn set_value(&mut self, name: &str, v: i32) -> bool {
        let Some(pp) = self.parametreler.get_mut(name) else {
            return false;
        };
        let Some(ty) = type_from_name(&pp.tip) else {
            return false;
        };
        pp.deger = if pp.tip == "rgb" {
            Value::String(format_value(ty, v))
        } else {
            Value::from(v)
        };
        true
    }

    fn parse(text: &str) -> Result<Profile, String> {
        let raw: Value = serde_json::from_str(text).map_err(|e| tr_fmt(Res::string::profil_gecersiz(), &[&e.to_string()]))?;
        let surum = raw.get("surum").and_then(Value::as_u64);
        if surum != Some(u64::from(SURUM)) {
            return Err(match surum {
                Some(s) => tr_fmt(Res::string::profil_surum_desteklenmiyor(), &[&s.to_string()]),
                None => tr(Res::string::profil_surum_okunamadi()),
            });
        }
        serde_json::from_value(raw).map_err(|e| tr_fmt(Res::string::profil_gecersiz(), &[&e.to_string()]))
    }
}

/// Profil klasörü.
#[derive(Debug, Clone)]
pub struct ProfileStore {
    dir: PathBuf,
}

impl ProfileStore {
    /// `dirs::config_dir()/pico-rc/profiller`.
    pub fn default_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("pico-rc")
            .join("profiller")
    }

    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path_of(&self, ad: &str) -> io::Result<PathBuf> {
        let clean: String = ad
            .chars()
            .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect();
        if clean.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                tr(Res::string::profil_ad_bos()),
            ));
        }
        Ok(self.dir.join(format!("{clean}.json")))
    }

    /// Klasördeki tüm profiller (dosya adına göre sıralı); okunamayanlar `Err` olarak.
    pub fn list(&self) -> Vec<Result<Profile, String>> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut paths: Vec<PathBuf> = rd
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        paths.sort();
        paths.iter().map(|p| read_file(p)).collect()
    }

    /// Bu adla (temizlenmiş dosya adıyla) bir profil var mı.
    pub fn exists(&self, ad: &str) -> bool {
        self.path_of(ad).is_ok_and(|p| p.exists())
    }

    pub fn save(&self, p: &Profile) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        write_file(&self.path_of(&p.ad)?, p)
    }

    pub fn delete(&self, ad: &str) -> io::Result<()> {
        std::fs::remove_file(self.path_of(ad)?)
    }

    pub fn rename(&self, eski: &str, yeni: &str) -> io::Result<()> {
        let (old, new) = (self.path_of(eski)?, self.path_of(yeni)?);
        if old != new && new.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                tr_fmt(Res::string::profil_ad_var(), &[&yeni]),
            ));
        }
        let mut p = read_file(&old).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        p.ad = yeni.to_string();
        self.save(&p)?;
        if old != new {
            std::fs::remove_file(old)?;
        }
        Ok(())
    }

    /// Dışarıdan bir profil dosyası okur (kaydetmez).
    pub fn import(&self, path: &Path) -> Result<Profile, String> {
        read_file(path)
    }

    pub fn export(&self, p: &Profile, path: &Path) -> io::Result<()> {
        write_file(path, p)
    }
}

fn read_file(path: &Path) -> Result<Profile, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| tr_fmt(Res::string::dosya_okunamadi(), &[&path.display().to_string(), &e.to_string()]))?;
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Profile::parse(&text).map_err(|e| format!("{name}: {e}"))
}

fn write_file(path: &Path, p: &Profile) -> io::Result<()> {
    let text = serde_json::to_string_pretty(p).map_err(io::Error::other)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Unix zamanından (sn) RFC 3339 UTC metni: `YYYY-MM-DDTHH:MM:SSZ`.
pub fn rfc3339_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant'ın civil_from_days algoritması.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// Şimdiki zamanın RFC 3339 UTC metni.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    rfc3339_utc(secs)
}

/// Profili karta uygularken bir parametrenin akıbeti.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffItem {
    Change {
        name: String,
        id: u16,
        card: i32,
        profile: i32,
    },
    UnknownOnCard(String),
    TypeMismatch(String),
    /// Kartın bu parametrenin değeri henüz okunmadı; atlanır.
    UnreadOnCard(String),
    OutOfRange {
        name: String,
        value: i32,
        min: i32,
        max: i32,
    },
}

/// Profilin karttan farkı. Aralık kartın tanımına göre denetlenir; kartta olup profilde
/// olmayan parametreler listelenmez.
pub fn diff(p: &Profile, card: &CardParams) -> Vec<DiffItem> {
    let mut out = Vec::new();
    for (name, pp) in &p.parametreler {
        let Some(desc) = card.descs.iter().find(|d| &d.name == name) else {
            out.push(DiffItem::UnknownOnCard(name.clone()));
            continue;
        };
        let value = match pp.value() {
            Some(v) if type_from_name(&pp.tip) == Some(desc.ty) => v,
            _ => {
                out.push(DiffItem::TypeMismatch(name.clone()));
                continue;
            }
        };
        if value < desc.min || value > desc.max {
            out.push(DiffItem::OutOfRange {
                name: name.clone(),
                value,
                min: desc.min,
                max: desc.max,
            });
            continue;
        }
        match card.values.get(&desc.id) {
            None => out.push(DiffItem::UnreadOnCard(name.clone())),
            Some(&cv) if cv == value => {}
            Some(&cv) => out.push(DiffItem::Change {
                name: name.clone(),
                id: desc.id,
                card: cv,
                profile: value,
            }),
        }
    }
    out
}

/// `Change`'lerin gönderim sırası: önce aralığı genişleten, sonra diğerleri, en son
/// daraltan sıralı çift yazımları ([`ORDERED_PAIRS`](super::catalog::ORDERED_PAIRS):
/// `*.min`/`*.max`, `switch.low`/`switch.high`); böylece kartta alt >= üst ara durumu oluşmaz.
pub fn apply_order(changes: &[DiffItem], card: &CardParams) -> Vec<(u16, i32)> {
    let (mut widen, mut other, mut narrow) = (Vec::new(), Vec::new(), Vec::new());
    for c in changes {
        let DiffItem::Change {
            name,
            id,
            card: seen,
            profile,
        } = c
        else {
            continue;
        };
        let current = card.values.get(id).copied().unwrap_or(*seen);
        let entry = (*id, *profile);
        match bound_of(name) {
            Some(Bound::Low) if *profile < current => widen.push(entry),
            Some(Bound::High) if *profile > current => widen.push(entry),
            Some(_) => narrow.push(entry),
            None => other.push(entry),
        }
    }
    widen.extend(other);
    widen.extend(narrow);
    widen
}

#[cfg(test)]
mod tests {
    use super::*;
    use picolink::{ParamDesc, ParamType};
    use std::sync::atomic::{AtomicU32, Ordering};

    fn desc(id: u16, ty: ParamType, min: i32, max: i32, def: i32, name: &str) -> ParamDesc {
        ParamDesc {
            id,
            ty,
            min,
            max,
            default: def,
            name: name.into(),
        }
    }

    fn card() -> CardParams {
        let descs = vec![
            desc(1, ParamType::U16, 500, 2500, 1000, "steer.min"),
            desc(2, ParamType::U16, 500, 2500, 2000, "steer.max"),
            desc(3, ParamType::I16, -500, 500, 0, "steer.trim"),
            desc(4, ParamType::U8, 0, 100, 50, "thr.fwd_pct"),
            desc(5, ParamType::Rgb, 0, 0xFFFFFF, 0, "led.color"),
            desc(6, ParamType::Bool, 0, 1, 1, "led.on"),
        ];
        let values = [(1, 1000), (2, 1400), (3, 0), (4, 50), (5, 0xFF8000), (6, 1)]
            .into_iter()
            .collect();
        CardParams { descs, values }
    }

    fn tmp_dir() -> PathBuf {
        static N: AtomicU32 = AtomicU32::new(0);
        std::env::temp_dir().join(format!(
            "pico-rc-profil-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ))
    }

    #[test]
    fn rfc3339_utc_bicimi() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        // 2026-12-26 14:03:05 UTC
        assert_eq!(rfc3339_utc(1_798_293_785), "2026-12-26T14:03:05Z");
        // Artık yıl: 2024-02-29 12:00:00
        assert_eq!(rfc3339_utc(1_709_208_000), "2024-02-29T12:00:00Z");
    }

    #[test]
    fn profil_kendi_tanimlariyla_duzenlenir() {
        let mut p = Profile::from_card("a", "0.2.1", &card(), "t");
        let pc = p.as_card();
        assert_eq!(pc.descs.len(), 6);
        let (d, v) = pc.by_name("led.color").unwrap();
        assert_eq!(
            (d.ty, d.min, d.max, v),
            (ParamType::Rgb, 0, 0xFFFFFF, 0xFF8000)
        );
        assert!(p.set_value("led.color", 0x00FF00));
        assert_eq!(
            p.parametreler["led.color"].deger,
            Value::String("#00FF00".into())
        );
        assert!(p.set_value("steer.trim", -20));
        assert_eq!(p.value_of("steer.trim"), Some(-20));
        assert!(!p.set_value("yok", 1));
        // Tipi bozuk kayıt düzenlenemez.
        p.parametreler.get_mut("led.on").unwrap().tip = "f32".into();
        assert!(p.as_card().by_name("led.on").is_none());
    }

    #[test]
    fn store_var_mi() {
        let dir = tmp_dir();
        let store = ProfileStore::new(dir.clone());
        assert!(!store.exists("Saha"));
        store
            .save(&Profile::from_card("Saha", "0.2.1", &card(), "t"))
            .unwrap();
        assert!(store.exists("Saha"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn profil_json_gidis_donus() {
        let p = Profile::from_card("Yaris", "0.2.1", &card(), "2026-12-25T10:00:00+03:00");
        let s = serde_json::to_string(&p).unwrap();
        let back: Profile = serde_json::from_str(&s).unwrap();
        assert_eq!(back, p);
        assert!(s.contains("\"#FF8000\""), "{s}");
        assert_eq!(p.value_of("led.color"), Some(0xFF8000));
        assert_eq!(p.value_of("steer.max"), Some(1400));
        assert_eq!(p.value_of("yok"), None);
    }

    #[test]
    fn surum_1_disi_okunmaz() {
        let dir = tmp_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.json");
        std::fs::write(
            &f,
            r#"{"surum":2,"ad":"a","olusturma":"","firmware":"","parametreler":{}}"#,
        )
        .unwrap();
        let err = ProfileStore::new(dir.clone()).import(&f).unwrap_err();
        assert!(err.contains("sürüm"), "{err}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fark_bilinmeyen_ve_aralik_disi_atlanir() {
        let c = card();
        let mut p = Profile::from_card("p", "0.2.1", &c, "t");
        let tmpl = p.parametreler["steer.trim"].clone();
        p.parametreler.insert(
            "gps.rate".into(),
            ProfileParam {
                deger: Value::from(5),
                tip: "u8".into(),
                min: 0,
                max: 9,
                varsayilan: 1,
            },
        );
        p.parametreler.insert(
            "steer.trim".into(),
            ProfileParam {
                deger: Value::from(900),
                ..tmpl
            },
        );
        p.parametreler.get_mut("thr.fwd_pct").unwrap().deger = Value::from(80);
        p.parametreler.get_mut("led.on").unwrap().tip = "u8".into();
        let d = diff(&p, &c);
        assert!(d.contains(&DiffItem::UnknownOnCard("gps.rate".into())));
        assert!(d.contains(&DiffItem::OutOfRange {
            name: "steer.trim".into(),
            value: 900,
            min: -500,
            max: 500
        }));
        assert!(d.contains(&DiffItem::TypeMismatch("led.on".into())));
        assert!(d.contains(&DiffItem::Change {
            name: "thr.fwd_pct".into(),
            id: 4,
            card: 50,
            profile: 80
        }));
        assert_eq!(d.len(), 4);
    }

    #[test]
    fn ayni_profil_fark_vermez() {
        let c = card();
        assert!(diff(&Profile::from_card("p", "f", &c, "t"), &c).is_empty());
    }

    fn order_for(card_min: i32, card_max: i32, p_min: i32, p_max: i32) -> Vec<(u16, i32)> {
        let mut c = card();
        c.values.insert(1, card_min);
        c.values.insert(2, card_max);
        let mut p = Profile::from_card("p", "f", &c, "t");
        p.parametreler.get_mut("steer.min").unwrap().deger = Value::from(p_min);
        p.parametreler.get_mut("steer.max").unwrap().deger = Value::from(p_max);
        apply_order(&diff(&p, &c), &c)
    }

    #[test]
    fn uygulama_sirasi_min_max_cakismaz() {
        assert_eq!(
            order_for(1000, 1400, 1600, 2000),
            vec![(2, 2000), (1, 1600)]
        );
        assert_eq!(order_for(1000, 2000, 900, 1100), vec![(1, 900), (2, 1100)]);
        // ikisi de eski min'in altına iner
        assert_eq!(order_for(1000, 2000, 600, 800), vec![(1, 600), (2, 800)]);
        // yalnız bir sınır oynar
        assert_eq!(order_for(1000, 2000, 1000, 1500), vec![(2, 1500)]);
        assert_eq!(order_for(1000, 2000, 1200, 2000), vec![(1, 1200)]);
    }

    /// switch.low / switch.high (kimlik 60/61): kart `low < high` ister.
    fn switch_order(card_low: i32, card_high: i32, p_low: i32, p_high: i32) -> Vec<(u16, i32)> {
        let descs = vec![
            desc(60, ParamType::U16, 1000, 2000, 1300, "switch.low"),
            desc(61, ParamType::U16, 1000, 2000, 1700, "switch.high"),
            desc(3, ParamType::I16, -500, 500, 0, "steer.trim"),
        ];
        let values = [(60, card_low), (61, card_high), (3, 0)]
            .into_iter()
            .collect();
        let c = CardParams { descs, values };
        let mut p = Profile::from_card("p", "f", &c, "t");
        p.parametreler.get_mut("switch.low").unwrap().deger = Value::from(p_low);
        p.parametreler.get_mut("switch.high").unwrap().deger = Value::from(p_high);
        p.parametreler.get_mut("steer.trim").unwrap().deger = Value::from(5);
        apply_order(&diff(&p, &c), &c)
    }

    #[test]
    fn uygulama_sirasi_switch_low_high_cakismaz() {
        // ikisi de eski high'ın üstüne çıkar: önce high
        assert_eq!(
            switch_order(1300, 1500, 1600, 1900),
            vec![(61, 1900), (3, 5), (60, 1600)]
        );
        // ikisi de eski low'un altına iner: önce low
        assert_eq!(
            switch_order(1500, 1700, 1100, 1400),
            vec![(60, 1100), (3, 5), (61, 1400)]
        );
        // yalnız biri oynar
        assert_eq!(
            switch_order(1300, 1700, 1300, 1800),
            vec![(61, 1800), (3, 5)]
        );
        assert_eq!(
            switch_order(1300, 1700, 1400, 1700),
            vec![(3, 5), (60, 1400)]
        );
    }

    #[test]
    fn sirali_ciftler_tablosu() {
        use crate::model::catalog::{bound_of, Bound};
        assert_eq!(bound_of("steer.min"), Some(Bound::Low));
        assert_eq!(bound_of("gimbal2.max"), Some(Bound::High));
        assert_eq!(bound_of("switch.low"), Some(Bound::Low));
        assert_eq!(bound_of("switch.high"), Some(Bound::High));
        assert_eq!(bound_of("steer.trim"), None);
        assert_eq!(bound_of("led.low"), None);
    }

    #[test]
    fn okunmamis_deger_atlanir_ve_sira_karttan_gelir() {
        let mut c = card();
        let mut p = Profile::from_card("p", "f", &c, "t");
        p.parametreler.get_mut("thr.fwd_pct").unwrap().deger = Value::from(80);
        c.values.remove(&4);
        assert_eq!(
            diff(&p, &c),
            vec![DiffItem::UnreadOnCard("thr.fwd_pct".into())]
        );
        // Change.card yanlış olsa da sınıflama card.values'a göre yapılır
        let mut c2 = card();
        c2.values.insert(2, 1400);
        let ch = [
            DiffItem::Change {
                name: "steer.min".into(),
                id: 1,
                card: 0,
                profile: 1200,
            },
            DiffItem::Change {
                name: "steer.max".into(),
                id: 2,
                card: 9999,
                profile: 1500,
            },
        ];
        // max 1400->1500 genişletir, min 1000->1200 daraltır
        assert_eq!(apply_order(&ch, &c2), vec![(2, 1500), (1, 1200)]);
    }

    #[test]
    fn rename_cakisma_ve_bos_ad() {
        let dir = tmp_dir();
        let st = ProfileStore::new(dir.clone());
        st.save(&Profile::from_card("ab", "f", &card(), "t"))
            .unwrap();
        st.save(&Profile::from_card("x", "f", &card(), "t"))
            .unwrap();
        let e = st.rename("x", "a/b").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert!(dir.join("x.json").exists());
        let e = st
            .save(&Profile::from_card("/:*", "f", &card(), "t"))
            .unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        let e = st.rename("x", "?").unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        std::fs::write(dir.join("bozuk.json"), "{").unwrap();
        let errs: Vec<String> = st.list().into_iter().filter_map(Result::err).collect();
        assert_eq!(errs.len(), 1);
        assert!(errs[0].contains("bozuk.json"), "{}", errs[0]);
        assert!(!dir.join("x.json.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn store_kaydet_listele_sil() {
        let dir = tmp_dir();
        let st = ProfileStore::new(dir.clone());
        assert!(st.list().is_empty());
        st.save(&Profile::from_card("a/b:c", "f", &card(), "t"))
            .unwrap();
        let l = st.list();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].as_ref().unwrap().ad, "a/b:c");
        assert!(dir.join("abc.json").exists());
        st.rename("a/b:c", "Yeni").unwrap();
        let l = st.list();
        assert_eq!((l.len(), l[0].as_ref().unwrap().ad.as_str()), (1, "Yeni"));
        st.delete("Yeni").unwrap();
        assert!(st.list().is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
