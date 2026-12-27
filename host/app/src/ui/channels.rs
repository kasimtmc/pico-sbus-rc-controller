//! Kanal etkinliği: hangi kanalın oynadığı ve ne yöne oynadığı. Durum sayfasındaki grafik
//! çipleri ile Ayarlar sayfasının üstündeki kanal kartları bunu kullanır.

use crate::Res;
use kompoz::prelude::*;
use picolink::Status;
use std::collections::VecDeque;

/// Kanalların renkleri (grafik çizgileri, çipler, kanal kartları; koyu ve açık zeminde seçilebilir).
pub const CHANNEL_COLORS: [u32; 16] = [
    0xFFE53935, 0xFF1E88E5, 0xFF43A047, 0xFFFB8C00, 0xFF8E24AA, 0xFF00ACC1, 0xFFFDD835, 0xFF6D4C41,
    0xFFD81B60, 0xFF3949AB, 0xFF7CB342, 0xFFF4511E, 0xFF5E35B1, 0xFF00897B, 0xFFC0CA33, 0xFF757575,
];

/// Bir kanalın "oynuyor" sayılması için pencerede gereken en az ham değişim (durgun çubuk
/// titreşimi ±4 civarı).
pub const MOVE_DEADBAND: u16 = 20;
/// Yanma penceresi: son 1 sn'deki örnekler (100 ms'de bir).
pub const MOVE_WINDOW: usize = 10;
/// Örnekleme aralığı.
pub const SAMPLE_MS: u64 = 100;
/// SBUS orta değeri: üstü "yukarı", altı "aşağı".
pub const SBUS_MID: u16 = 992;

/// Son `window` örnekte değeri `deadband`'den fazla değişen kanallar.
pub fn moving_channels(
    hist: &VecDeque<Option<[u16; 16]>>,
    window: usize,
    deadband: u16,
) -> [bool; 16] {
    let mut out = [false; 16];
    let recent: Vec<&[u16; 16]> = hist.iter().rev().take(window).flatten().collect();
    for (c, o) in out.iter_mut().enumerate() {
        let (lo, hi) = recent
            .iter()
            .fold((u16::MAX, 0), |(lo, hi), s| (lo.min(s[c]), hi.max(s[c])));
        *o = !recent.is_empty() && hi - lo > deadband;
    }
    out
}

/// Bir kanal kartının hangi yarısı yanar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lamp {
    Off,
    /// Oynuyor, son değer ortanın üstünde.
    Up,
    /// Oynuyor, son değer ortanın altında.
    Down,
}

/// Oynayan kanallar için son değerin ortaya göre yönü; oynamayan ya da tam ortadaki kanal sönük.
pub fn channel_lamps(hist: &VecDeque<Option<[u16; 16]>>, window: usize, deadband: u16) -> [Lamp; 16] {
    let moving = moving_channels(hist, window, deadband);
    let last = hist.iter().rev().flatten().next();
    let mut out = [Lamp::Off; 16];
    if let Some(last) = last {
        for (c, o) in out.iter_mut().enumerate() {
            *o = match (moving[c], last[c]) {
                (false, _) => Lamp::Off,
                (true, v) if v > SBUS_MID => Lamp::Up,
                (true, v) if v < SBUS_MID => Lamp::Down,
                _ => Lamp::Off,
            };
        }
    }
    out
}

/// Ayarlar sayfasının üstündeki kanal şeridi: 16 küçük numaralı kart; oynayan kanalın kartı,
/// sinyalin yönüne göre üst ya da alt yarısında kendi renginde yanar.
#[kompozable]
pub fn ChannelStrip(st: Option<Status>) {
    let latest = remember_updated_state!(st.clone());
    let mut lamps = remember(mutable_state_of([Lamp::Off; 16]));
    LaunchedEffect((), {
        let mut hist: VecDeque<Option<[u16; 16]>> = VecDeque::from(vec![None; MOVE_WINDOW]);
        loop {
            hist.pop_front();
            hist.push_back(latest.get().map(|s| s.ch));
            let l = channel_lamps(&hist, MOVE_WINDOW, MOVE_DEADBAND);
            if l != lamps {
                lamps = l;
            }
            delay(SAMPLE_MS).await;
        }
    });
    FlowRow(
        modifier = Modifier.fill_max_width().test_tag("kanal-seridi"),
        horizontal_arrangement = Arrangement::spaced_by(6.dp()),
        vertical_arrangement = Arrangement::spaced_by(6.dp()),
        content = {
            for (i, &c) in CHANNEL_COLORS.iter().enumerate() {
                ChannelCard(i + 1, Color(c), lamps[i]);
            }
        },
    );
}

#[kompozable]
fn ChannelCard(n: usize, color: Color, lamp: Lamp) {
    let lit = color.copy(alpha = 0.6);
    Box(
        modifier = Modifier
            .size_wh(40.dp(), 40.dp())
            .clip(RoundedCornerShape(8.dp()))
            .background(MaterialTheme::color_scheme().surface_container_high)
            .test_tag(format!("kanal-karti-{n}")),
        content_alignment = Alignment::Center,
        content = {
            // Yanan yarı yalnız yanarken çizilir (sönükken düğüm yok).
            let side = match lamp {
                Lamp::Up => Some((Alignment::TopCenter, "ust")),
                Lamp::Down => Some((Alignment::BottomCenter, "alt")),
                Lamp::Off => None,
            };
            if let Some((align, name)) = side {
                Box(
                    modifier = Modifier
                        .align(align)
                        .fill_max_width()
                        .height(20.dp())
                        .background(lit)
                        .test_tag(format!("kanal-karti-{n}-{name}")),
                    content = {},
                );
            }
            Text(
                string_resource_formatted(Res::string::kanal_karti(), &[&(n as i64)]),
                style = MaterialTheme::typography().label_large,
                color = MaterialTheme::color_scheme().on_surface,
            );
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hist(samples: &[[u16; 16]]) -> VecDeque<Option<[u16; 16]>> {
        let mut h: VecDeque<_> = std::iter::repeat_n(None, 5).collect();
        h.extend(samples.iter().map(|s| Some(*s)));
        h
    }

    #[test]
    fn hareket_eden_kanal_yanar() {
        let mut a = [992u16; 16];
        let mut b = a;
        b[2] = 1400; // K3 oynadı
        b[0] = 995; // K1 titreşim: eşik altında
        a[9] = 192;
        b[9] = 192; // K10 sabit
        let m = moving_channels(&hist(&[a, b]), 10, MOVE_DEADBAND);
        assert!(m[2]);
        assert!(!m[0] && !m[9]);
        // pencere dışındaki eski hareket söner
        let mut many = vec![a, b];
        many.extend(std::iter::repeat_n(b, 10));
        assert!(!moving_channels(&hist(&many), 10, MOVE_DEADBAND)[2]);
        // boş geçmiş: hiçbiri yanmaz
        assert_eq!(moving_channels(&VecDeque::from(vec![None; 4]), 10, MOVE_DEADBAND), [false; 16]);
    }

    #[test]
    fn yon_ust_ya_da_alt_yari() {
        let a = [992u16; 16];
        let mut up = a;
        up[1] = 1600; // K2 yukarı
        up[3] = 400; // K4 aşağı
        up[6] = 1792; // K7 sabit yüksek: oynamıyor, sönük
        let mut b = a;
        b[6] = 1792;
        let l = channel_lamps(&hist(&[b, up]), 10, MOVE_DEADBAND);
        assert_eq!(l[1], Lamp::Up);
        assert_eq!(l[3], Lamp::Down);
        assert_eq!(l[6], Lamp::Off);
        assert_eq!(l[0], Lamp::Off);
        // oynadı ama tam ortaya döndü: sönük
        let l = channel_lamps(&hist(&[up, a]), 10, MOVE_DEADBAND);
        assert_eq!(l[1], Lamp::Off);
        assert_eq!(channel_lamps(&VecDeque::from(vec![None; 3]), 10, MOVE_DEADBAND), [Lamp::Off; 16]);
    }
}
