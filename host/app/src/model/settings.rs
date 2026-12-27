//! Uygulamanın kendi ayarları (kart ayarları değil): tema, renk kaynağı ve dil.
//! Dosya: `dirs::config_dir()/pico-rc/ayarlar.json`, biçim
//! `{"tema": "koyu"|"acik", "renk": "duvar"|"sistem"|"uygulama", "dil": "tr"|"en"}`.

use crate::i18n::Lang;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
struct AppSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    renk: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dil: Option<String>,
}

/// Renklerin nereden geldiği.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ColorSource {
    /// Masaüstü duvar kağıdının paleti.
    #[default]
    Wallpaper,
    /// Sistemin vurgu rengi.
    System,
    /// Uygulamanın kendi mavisi.
    App,
}

const WALLPAPER: &str = "duvar";
const SYSTEM: &str = "sistem";
const APP: &str = "uygulama";

const DARK: &str = "koyu";
const LIGHT: &str = "acik";

/// `dirs::config_dir()/pico-rc/ayarlar.json`.
pub fn default_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pico-rc")
        .join("ayarlar.json")
}

/// Kayıtlı tema: `Some(true)` koyu, `Some(false)` açık; dosya yoksa ya da bozuksa `None`
/// (sistem teması kullanılır).
pub fn load_dark(path: &Path) -> Option<bool> {
    match read(path).tema.as_deref() {
        Some(DARK) => Some(true),
        Some(LIGHT) => Some(false),
        _ => None,
    }
}

/// Dosyadaki ayarlar; yoksa ya da bozuksa boş. Alanlar tek tek okunur: yanlış tipli bir alan
/// ötekini düşürmez (sonraki kayıtta `tema` kaybolmasın).
fn read(path: &Path) -> AppSettings {
    let value: serde_json::Value = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let field = |k: &str| value.get(k).and_then(|v| v.as_str()).map(str::to_string);
    AppSettings {
        tema: field("tema"),
        renk: field("renk"),
        dil: field("dil"),
    }
}

/// Kayıtlı renk kaynağı; alan yoksa, bilinmiyorsa ya da dosya bozuksa duvar kağıdı.
pub fn load_color(path: &Path) -> ColorSource {
    match read(path).renk.as_deref() {
        Some(SYSTEM) => ColorSource::System,
        Some(APP) => ColorSource::App,
        _ => ColorSource::Wallpaper,
    }
}

/// Renk kaynağını yazar; `tema`'yı korur.
pub fn save_color(path: &Path, c: ColorSource) -> std::io::Result<()> {
    let mut s = read(path);
    s.renk = Some(
        match c {
            ColorSource::Wallpaper => WALLPAPER,
            ColorSource::System => SYSTEM,
            ColorSource::App => APP,
        }
        .to_string(),
    );
    write(path, &s)
}

/// Tema seçimini yazar (klasörü gerekirse oluşturur); `renk`'i korur.
pub fn save_dark(path: &Path, dark: bool) -> std::io::Result<()> {
    let mut s = read(path);
    s.tema = Some(if dark { DARK } else { LIGHT }.to_string());
    write(path, &s)
}

/// Kayıtlı dil; yoksa ya da bilinmiyorsa `None` (sistem dili kullanılır).
pub fn load_lang(path: &Path) -> Option<Lang> {
    read(path).dil.as_deref().and_then(Lang::from_code)
}

/// Dil seçimini yazar; öteki alanları korur.
pub fn save_lang(path: &Path, lang: Lang) -> std::io::Result<()> {
    let mut s = read(path);
    s.dil = Some(lang.code().to_string());
    write(path, &s)
}

fn write(path: &Path, s: &AppSettings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(s).map_err(std::io::Error::other)?;
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pico-rc-ayar-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d.join("alt").join("ayarlar.json")
    }

    #[test]
    fn tema_gidip_gelir() {
        let p = temp("gidip");
        save_dark(&p, true).unwrap();
        assert_eq!(load_dark(&p), Some(true));
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"koyu\""));
        save_dark(&p, false).unwrap();
        assert_eq!(load_dark(&p), Some(false));
        assert!(std::fs::read_to_string(&p).unwrap().contains("\"acik\""));
    }

    #[test]
    fn dosya_yoksa_sistem() {
        assert_eq!(load_dark(&temp("yok")), None);
    }

    #[test]
    fn bozuk_dosya_sistem() {
        let p = temp("bozuk");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{tema: ").unwrap();
        assert_eq!(load_dark(&p), None);
        std::fs::write(&p, r#"{"tema": "mor"}"#).unwrap();
        assert_eq!(load_dark(&p), None);
    }

    #[test]
    fn renk_yoksa_duvar() {
        let p = temp("renk-yok");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, r#"{"tema":"koyu"}"#).unwrap();
        assert_eq!(load_color(&p), ColorSource::Wallpaper);
        assert_eq!(load_dark(&p), Some(true));
    }

    #[test]
    fn renk_gidip_gelir_tema_korunur() {
        let p = temp("renk-gg");
        save_dark(&p, true).unwrap();
        save_color(&p, ColorSource::System).unwrap();
        assert_eq!(load_color(&p), ColorSource::System);
        assert_eq!(load_dark(&p), Some(true));
        save_dark(&p, false).unwrap();
        assert_eq!(load_color(&p), ColorSource::System);
        save_color(&p, ColorSource::App).unwrap();
        assert_eq!(load_color(&p), ColorSource::App);
        assert_eq!(load_dark(&p), Some(false));
    }

    #[test]
    fn bozuk_dosyada_duvar() {
        let p = temp("renk-bozuk");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{{bozuk").unwrap();
        assert_eq!(load_color(&p), ColorSource::Wallpaper);
    }

    #[test]
    fn yanlis_tipli_alan_ote_alani_bozmaz() {
        let p = temp("tip");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, r#"{"tema":"koyu","renk":1}"#).unwrap();
        assert_eq!(load_dark(&p), Some(true));
        assert_eq!(load_color(&p), ColorSource::Wallpaper);
        save_color(&p, ColorSource::App).unwrap();
        assert_eq!(load_dark(&p), Some(true));
        assert_eq!(load_color(&p), ColorSource::App);
        std::fs::write(&p, r#"{"tema":true,"renk":"sistem"}"#).unwrap();
        assert_eq!(load_color(&p), ColorSource::System);
        assert_eq!(load_dark(&p), None);
    }

    #[test]
    fn dil_gidip_gelir_oteki_alanlar_korunur() {
        use crate::i18n::Lang;
        let p = temp("dil");
        assert_eq!(load_lang(&p), None);
        save_dark(&p, true).unwrap();
        save_lang(&p, Lang::En).unwrap();
        assert_eq!(load_lang(&p), Some(Lang::En));
        assert_eq!(load_dark(&p), Some(true));
        save_color(&p, ColorSource::App).unwrap();
        assert_eq!(load_lang(&p), Some(Lang::En));
        save_lang(&p, Lang::Tr).unwrap();
        assert_eq!(load_lang(&p), Some(Lang::Tr));
        assert_eq!(load_color(&p), ColorSource::App);
        std::fs::write(&p, r#"{"dil":"de"}"#).unwrap();
        assert_eq!(load_lang(&p), None);
    }

    #[test]
    fn varsayilan_yol() {
        assert!(default_path().ends_with("pico-rc/ayarlar.json"));
    }
}
