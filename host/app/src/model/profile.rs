//! Profil dosyaları: biçim, saklama, karta göre fark ve uygulama sırası.

use super::card::{format_value, parse_value, type_from_name, type_name, CardParams};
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

    fn parse(text: &str) -> Result<Profile, String> {
        let raw: Value = serde_json::from_str(text).map_err(|e| format!("Geçersiz profil: {e}"))?;
        let surum = raw.get("surum").and_then(Value::as_u64);
        if surum != Some(u64::from(SURUM)) {
            return Err(match surum {
                Some(s) => format!("Desteklenmeyen profil sürümü: {s}"),
                None => "Profil sürümü okunamadı".to_string(),
            });
        }
        serde_json::from_value(raw).map_err(|e| format!("Geçersiz profil: {e}"))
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

    fn path_of(&self, ad: &str) -> PathBuf {
        let clean: String = ad
            .chars()
            .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
            .collect();
        self.dir.join(format!("{clean}.json"))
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

    pub fn save(&self, p: &Profile) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        write_file(&self.path_of(&p.ad), p)
    }

    pub fn delete(&self, ad: &str) -> io::Result<()> {
        std::fs::remove_file(self.path_of(ad))
    }

    pub fn rename(&self, eski: &str, yeni: &str) -> io::Result<()> {
        let mut p = read_file(&self.path_of(eski))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        p.ad = yeni.to_string();
        let (old, new) = (self.path_of(eski), self.path_of(yeni));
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
        std::fs::read_to_string(path).map_err(|e| format!("{} okunamadı: {e}", path.display()))?;
    Profile::parse(&text)
}

fn write_file(path: &Path, p: &Profile) -> io::Result<()> {
    let text = serde_json::to_string_pretty(p).map_err(io::Error::other)?;
    std::fs::write(path, text)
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
            Some(&cv) if cv == value => {}
            cv => out.push(DiffItem::Change {
                name: name.clone(),
                id: desc.id,
                card: cv.copied().unwrap_or(desc.default),
                profile: value,
            }),
        }
    }
    out
}

/// `Change`'lerin gönderim sırası: önce aralığı genişleten, sonra diğerleri, en son
/// daraltan min/max yazımları; böylece kartta min > max ara durumu oluşmaz.
pub fn apply_order(changes: &[DiffItem], _card: &CardParams) -> Vec<(u16, i32)> {
    let (mut widen, mut other, mut narrow) = (Vec::new(), Vec::new(), Vec::new());
    for c in changes {
        let DiffItem::Change {
            name,
            id,
            card,
            profile,
        } = c
        else {
            continue;
        };
        let entry = (*id, *profile);
        let is_min = name.ends_with(".min");
        let is_max = name.ends_with(".max");
        if (is_min && profile < card) || (is_max && profile > card) {
            widen.push(entry);
        } else if is_min || is_max {
            narrow.push(entry);
        } else {
            other.push(entry);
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
