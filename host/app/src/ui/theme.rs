//! Tema: koyu/açık Material 3 renkleri ve rozetlerin yüksek kontrastlı renkleri.

use crate::model::settings::ColorSource;
use kompoz::prelude::*;

fn light() -> ColorScheme {
    named_args!(light_color_scheme(
        primary = Color(0xFF00629D_i64),
        secondary = Color(0xFF50606F_i64)
    ))
}

fn dark() -> ColorScheme {
    named_args!(dark_color_scheme(
        primary = Color(0xFF9BCBFF_i64),
        secondary = Color(0xFFB8C8DA_i64)
    ))
}

/// İstenen renk kaynağı bu masaüstünde yoksa uygulamanın kendi rengi.
pub fn pick_scheme(source: ColorSource, wallpaper_ok: bool, dynamic_ok: bool) -> ColorSource {
    match source {
        ColorSource::Wallpaper if wallpaper_ok => ColorSource::Wallpaper,
        ColorSource::System if dynamic_ok => ColorSource::System,
        _ => ColorSource::App,
    }
}

/// Uygulamanın teması: `dark_theme` ise koyu renkler; renkler `source`'tan (palet yoksa
/// uygulama rengi).
#[kompozable]
pub fn AppTheme(dark_theme: bool, source: ColorSource, content: impl Fn() + 'static) {
    let scheme = match pick_scheme(
        source,
        is_wallpaper_color_available(),
        is_dynamic_color_available(),
    ) {
        ColorSource::Wallpaper if dark_theme => wallpaper_dark_color_scheme(),
        ColorSource::Wallpaper => wallpaper_light_color_scheme(),
        ColorSource::System if dark_theme => dynamic_dark_color_scheme(),
        ColorSource::System => dynamic_light_color_scheme(),
        ColorSource::App if dark_theme => dark(),
        ColorSource::App => light(),
    };
    MaterialTheme(color_scheme = scheme, content = content);
}

/// Rozet ve bant renkleri: zemin ve üstündeki yazı, temadan bağımsız (her ikisinde de
/// en az 7:1 kontrast).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    pub bg: Color,
    pub fg: Color,
}

/// İyi durum: koyu yeşil zemin, beyaz yazı.
pub fn ok() -> Tone {
    Tone {
        bg: Color(0xFF1B5E20_i64),
        fg: Color::White,
    }
}

/// Dikkat isteyen durum: koyu kırmızı zemin, beyaz yazı.
pub fn alarm() -> Tone {
    Tone {
        bg: Color(0xFF8E0000_i64),
        fg: Color::White,
    }
}

/// Uyarı (ayar modu, kaydedilmemiş): turuncu zemin, siyah yazı.
pub fn warn() -> Tone {
    Tone {
        bg: Color(0xFFFF9800_i64),
        fg: Color::Black,
    }
}

/// Nötr bilgi: koyu gri zemin, beyaz yazı.
pub fn neutral() -> Tone {
    Tone {
        bg: Color(0xFF37474F_i64),
        fg: Color::White,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palet_yoksa_uygulama_rengi() {
        use ColorSource::*;
        assert_eq!(pick_scheme(Wallpaper, true, true), Wallpaper);
        assert_eq!(pick_scheme(Wallpaper, false, true), App);
        assert_eq!(pick_scheme(System, true, false), App);
        assert_eq!(pick_scheme(System, false, true), System);
        assert_eq!(pick_scheme(App, true, true), App);
    }
}
