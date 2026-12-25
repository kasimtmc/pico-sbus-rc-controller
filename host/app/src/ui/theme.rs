//! Tema: koyu/açık Material 3 renkleri ve rozetlerin yüksek kontrastlı renkleri.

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

/// Uygulamanın teması: `dark` ise koyu renkler.
#[kompozable]
pub fn AppTheme(dark_theme: bool, content: impl Fn() + 'static) {
    MaterialTheme(
        color_scheme = if dark_theme { dark() } else { light() },
        content = content,
    );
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
