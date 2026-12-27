//! Arayüz dili: Türkçe (`resources/values`) ya da İngilizce (`resources/values-en`).
//!
//! Kompozisyon içindeki `string_resource` kökte sağlanan ortamdan okur ([`environment`]); kod
//! içindeki metinler (hata mesajları, katalog etiketleri) [`tr`] ile şu anki dilden okunur.
//! Dil değişince kök yeniden kurulur, iki yol da yeni dili görür.

use kompoz::resources::{
    get_string_formatted_in, get_string_in, run_blocking, DensityQualifier, LanguageQualifier, RegionQualifier, ResourceEnvironment, StringResource, ThemeQualifier,
};
use kompoz::kt::KtToString;
use kompoz::runtime::KompozitionLocal;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering};

/// Uygulamanın dilleri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Tr,
    En,
}

impl Lang {
    /// Ayar dosyasındaki kodu: `tr` / `en`.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        match code {
            "tr" => Some(Lang::Tr),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    /// Kayıtlı seçim yokken: sistem dili Türkçeyse Türkçe, değilse İngilizce.
    pub fn from_system_locale(locale: &str) -> Lang {
        let l = locale.to_ascii_lowercase();
        if l == "tr" || l.starts_with("tr_") || l.starts_with("tr-") || l.starts_with("tr.") {
            Lang::Tr
        } else {
            Lang::En
        }
    }

    /// Menüde dilin kendi adı (her dilde aynı yazılır: "Türkçe", "English").
    pub fn native_name(self) -> String {
        tr(match self {
            Lang::Tr => crate::Res::string::dil_tr(),
            Lang::En => crate::Res::string::dil_en(),
        })
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Kökün sağladığı dil ve onu değiştiren işlev (dil menüsü kullanır).
#[derive(Clone)]
pub struct LangCtl {
    pub lang: Lang,
    pub set: Rc<dyn Fn(Lang)>,
}

impl PartialEq for LangCtl {
    fn eq(&self, other: &LangCtl) -> bool {
        self.lang == other.lang && Rc::ptr_eq(&self.set, &other.set)
    }
}

/// Kompozisyondaki dil; kök sağlamazsa şu anki dil, değiştirilemez.
#[allow(non_upper_case_globals)] // KompozR yerelleri Compose adlandırmasıyla (LocalX)
pub static LocalLang: KompozitionLocal<LangCtl> = KompozitionLocal::new_static(|| LangCtl {
    lang: current(),
    set: Rc::new(|_| {}),
});

/// Sistemin dili: `LC_ALL`, `LC_MESSAGES`, `LANG` sırasıyla ilk dolu olan; hiçbiri yoksa
/// (Windows'ta olağan durum) işletim sisteminin kullanıcı yereli.
pub fn system_lang() -> Lang {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find(|v| !v.is_empty())
        .or_else(os_locale)
        .unwrap_or_default();
    Lang::from_system_locale(&locale)
}

/// Windows kullanıcı yereli (`tr-TR` gibi).
#[cfg(windows)]
fn os_locale() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    const LEN: usize = 85; // LOCALE_NAME_MAX_LENGTH
    let mut buf = [0u16; LEN];
    // SAFETY: tampon LEN uzunluğunda ve işlev en çok LEN karakter (sonlandırıcı dahil) yazar.
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), LEN as i32) };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

#[cfg(not(windows))]
fn os_locale() -> Option<String> {
    None
}

/// Şu anki dil.
pub fn current() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::En,
        _ => Lang::Tr,
    }
}

/// Dili değiştirir (kökteki durum da değişmeli ki arayüz yeniden kurulsun).
pub fn set_current(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

/// Dilin kaynak ortamı. Türkçe varsayılan klasördür (`values`); metinler tema ve yoğunluktan
/// bağımsız.
pub fn environment(lang: Lang) -> ResourceEnvironment {
    ResourceEnvironment::new(
        LanguageQualifier::new(lang.code()),
        RegionQualifier::new(""),
        ThemeQualifier::select_by_value(false),
        DensityQualifier::select_by_density(1.0),
    )
}

/// Metnin şu anki dildeki hâli; kompozisyon dışında da çalışır.
pub fn tr(res: StringResource) -> String {
    run_blocking(get_string_in(&environment(current()), &res)).unwrap_or_default()
}

/// [`tr`], `%1$s`/`%1$d` yer tutucuları doldurularak.
pub fn tr_fmt(res: StringResource, args: &[&dyn KtToString]) -> String {
    run_blocking(get_string_formatted_in(&environment(current()), &res, args)).unwrap_or_default()
}

/// Metnin verilen dildeki hâli (testler ve dil menüsü için).
pub fn tr_in(lang: Lang, res: StringResource) -> String {
    run_blocking(get_string_in(&environment(lang), &res)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Res;

    #[test]
    fn kodlar_gidip_gelir() {
        for l in [Lang::Tr, Lang::En] {
            assert_eq!(Lang::from_code(l.code()), Some(l));
        }
        assert_eq!(Lang::from_code("de"), None);
    }

    #[test]
    fn sistem_dili() {
        assert_eq!(Lang::from_system_locale("tr_TR.UTF-8"), Lang::Tr);
        assert_eq!(Lang::from_system_locale("tr"), Lang::Tr);
        assert_eq!(Lang::from_system_locale("tr-TR"), Lang::Tr); // Windows biçimi
        assert_eq!(Lang::from_system_locale("en_US.UTF-8"), Lang::En);
        assert_eq!(Lang::from_system_locale("de-DE"), Lang::En);
        assert_eq!(Lang::from_system_locale("tra"), Lang::En);
    }

    #[test]
    fn metin_secilen_dilde() {
        assert_eq!(tr_in(Lang::Tr, Res::string::ayar_kaydet()), "Kaydet");
        assert_eq!(tr_in(Lang::En, Res::string::ayar_kaydet()), "Save");
    }

    /// Arayüz metni koda yazılmaz: `src/` altında (yorumlar, test modülleri ve geliştirici
    /// günlükleri dışında) Türkçe harfli dizgi kalmamalı; hepsi `resources/values*`'ta.
    #[test]
    fn kodda_turkce_metin_yok() {
        fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        walk(&root, &mut files);
        let turkish = |c: char| "çğıöşüÇĞİÖŞÜ".contains(c);
        let dev_only = ["eprintln!", "expect(", "panic!", "unreachable!", "assert"];
        let mut found = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.trim_start().starts_with("#[cfg(test)]") {
                    break; // test modülü dosyanın sonunda
                }
                let code = line.split("//").next().unwrap_or("");
                let log = code.trim_start().starts_with("\"pico-rc:");
                if log || dev_only.iter().any(|d| code.contains(d)) {
                    continue;
                }
                let mut parts = code.split('"');
                parts.next();
                let mut inside = true;
                for part in parts {
                    if inside && part.chars().any(turkish) {
                        found.push(format!("{}:{}: {}", f.display(), n + 1, line.trim()));
                    }
                    inside = !inside;
                }
            }
        }
        assert!(found.is_empty(), "koda yazılmış Türkçe metin:\n{}", found.join("\n"));
    }

    /// `values/strings.xml`'deki her anahtar `values-en/strings.xml`'de de var (ve tersi); yer
    /// tutucular (`%1$s`, `%2$d`) iki dilde aynı.
    #[test]
    fn ceviri_eksiksiz() {
        fn keys(lang_dir: &str) -> std::collections::BTreeMap<String, Vec<String>> {
            let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("resources")
                .join(lang_dir)
                .join("strings.xml");
            let text = std::fs::read_to_string(p).unwrap();
            let mut out = std::collections::BTreeMap::new();
            for line in text.lines() {
                let Some(rest) = line.trim().strip_prefix("<string name=\"") else {
                    continue;
                };
                let (name, body) = rest.split_once("\">").unwrap();
                let mut ph: Vec<String> = body
                    .match_indices('%')
                    .filter_map(|(i, _)| body.get(i..i + 4))
                    .filter(|p| p.as_bytes()[2] == b'$')
                    .map(str::to_string)
                    .collect();
                ph.sort();
                out.insert(name.to_string(), ph);
            }
            out
        }
        let (tr, en) = (keys("values"), keys("values-en"));
        let missing: Vec<&String> = tr.keys().filter(|k| !en.contains_key(*k)).collect();
        let extra: Vec<&String> = en.keys().filter(|k| !tr.contains_key(*k)).collect();
        assert!(missing.is_empty(), "İngilizcesi eksik: {missing:?}");
        assert!(extra.is_empty(), "Türkçesi olmayan: {extra:?}");
        let bad: Vec<&String> = tr.keys().filter(|k| tr[*k] != en[*k]).collect();
        assert!(bad.is_empty(), "yer tutucuları farklı: {bad:?}");
    }
}
