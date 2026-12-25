//! Uygulamanın kendi ayarları (kart ayarları değil): şimdilik yalnız tema.
//! Dosya: `dirs::config_dir()/pico-rc/ayarlar.json`, biçim `{"tema": "koyu"|"acik"}`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Serialize, Deserialize)]
struct AppSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tema: Option<String>,
}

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
    let text = std::fs::read_to_string(path).ok()?;
    let s: AppSettings = serde_json::from_str(&text).ok()?;
    match s.tema.as_deref() {
        Some(DARK) => Some(true),
        Some(LIGHT) => Some(false),
        _ => None,
    }
}

/// Tema seçimini yazar (klasörü gerekirse oluşturur).
pub fn save_dark(path: &Path, dark: bool) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let s = AppSettings {
        tema: Some(if dark { DARK } else { LIGHT }.to_string()),
    };
    let text = serde_json::to_string_pretty(&s).map_err(std::io::Error::other)?;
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
    fn varsayilan_yol() {
        assert!(default_path().ends_with("pico-rc/ayarlar.json"));
    }
}
