//! Aralık kaydırıcısının hesapları: µs ↔ gösterilen birim (servoda derece, gazda yüzde), tam
//! birime oturma ve kartın kuralları (en düşük < en yüksek; gazda en düşük < 1500 < en yüksek).

/// Servonun ortası (µs): gazda iki ucun arasında kalmak zorunda.
pub const NEUTRAL_US: i32 = 1500;

/// Değerin gösterildiği birim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// 1000 µs = 0°, 1500 µs = 90°, 2000 µs = 180°.
    Deg,
    /// 1000 µs = −%100, 1500 µs = %0, 2000 µs = +%100.
    Pct,
}

impl Scale {
    /// Parametre adına göre birim: gaz yüzde, diğerleri derece.
    pub fn for_name(name: &str) -> Scale {
        if name.starts_with("thr.") {
            Scale::Pct
        } else {
            Scale::Deg
        }
    }

    /// Birimin işareti ("°" ya da "%").
    pub fn unit(self) -> &'static str {
        match self {
            Scale::Deg => "°",
            Scale::Pct => "%",
        }
    }

    /// µs'nin bu birimdeki değeri (yuvarlanmamış).
    pub fn value(self, us: i32) -> f32 {
        match self {
            Scale::Deg => (us - 1000) as f32 * 0.18,
            Scale::Pct => (us - NEUTRAL_US) as f32 / 5.0,
        }
    }

    /// Bu birimdeki değere en yakın µs.
    pub fn to_us(self, v: f32) -> i32 {
        match self {
            Scale::Deg => (1000.0 + v / 0.18).round() as i32,
            Scale::Pct => (NEUTRAL_US as f32 + v * 5.0).round() as i32,
        }
    }

    /// Bir birimin µs karşılığı, yukarı yuvarlanmış (uçlar arasında kalacak en az boşluk).
    pub fn unit_us(self) -> i32 {
        match self {
            Scale::Deg => 6,
            Scale::Pct => 5,
        }
    }

    /// Değerin bu birimde metni (tam sayı).
    pub fn format(self, us: i32) -> String {
        format!("{}", self.value(us).round() as i32)
    }

    /// Bu birimde yazılan değerin µs karşılığı ("90", "90°", "%25", "45,5"); sayı değilse `None`.
    pub fn parse(self, text: &str) -> Option<i32> {
        let t = text.trim().trim_matches(|c| c == '%' || c == '°').trim().replace(',', ".");
        let v = t.parse::<f32>().ok().filter(|v| v.is_finite())?;
        Some(self.to_us(v))
    }
}

/// İki ucun arasında kalması gereken değer: gazın ortası, diğerlerinde yok.
pub fn neutral_for(name: &str) -> Option<i32> {
    name.starts_with("thr.").then_some(NEUTRAL_US)
}

/// Kaydırıcının bildirdiği yeni uçlar (`new`, gösterilen birimde), eski uçlar (`old`, µs) ve
/// kartın aralığı (`lo..=hi`, µs) için gönderilecek uçlar (µs): yalnız oynatılan tutamaç tam
/// birime oturur, diğeri olduğu gibi kalır; uçlar arasında en az bir birim kalır, `neutral`
/// varsa ikisinin arasında en az birer birim.
pub fn settle(old: (i32, i32), new: (f32, f32), scale: Scale, lo: i32, hi: i32, neutral: Option<i32>) -> (i32, i32) {
    // Kayan nokta artığı (108,00001°) bir birim sayılmasın.
    const EPS: f32 = 1e-3;
    let below = |us: i32| (scale.value(us) - EPS).ceil() as i32 - 1; // us'nin altındaki son birim
    let above = |us: i32| (scale.value(us) + EPS).floor() as i32 + 1; // us'nin üstündeki ilk birim
    let (lo_v, hi_v) = (below(lo) + 1, above(hi) - 1);
    let (mut s, mut e) = old;
    if (new.0 - scale.value(old.0)).abs() > EPS {
        let mut most = below(e);
        if let Some(n) = neutral {
            most = most.min(below(n));
        }
        s = scale.to_us((new.0.round() as i32).min(most).max(lo_v) as f32);
    }
    if (new.1 - scale.value(old.1)).abs() > EPS {
        let mut least = above(s);
        if let Some(n) = neutral {
            least = least.max(above(n));
        }
        e = scale.to_us((new.1.round() as i32).max(least).min(hi_v) as f32);
    }
    (s, e)
}

/// Uçları `old`dan `new`e götüren yazmalar (`(üst uç mu, değer)`), kartın her adımda
/// `alt < üst` görmesi için sıralı: alt uç eski üst ucun üstüne çıkıyorsa önce üst uç yazılır.
pub fn pair_writes(old: (i32, i32), new: (i32, i32)) -> Vec<(bool, i32)> {
    let lo = (new.0 != old.0).then_some((false, new.0));
    let hi = (new.1 != old.1).then_some((true, new.1));
    let order = if new.0 >= old.1 { [hi, lo] } else { [lo, hi] };
    order.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Scale = Scale::Deg;
    const P: Scale = Scale::Pct;

    #[test]
    fn birim_secimi() {
        assert_eq!(Scale::for_name("thr.min"), P);
        assert_eq!(Scale::for_name("steer.max"), D);
        assert_eq!(Scale::for_name("gimbal2.min"), D);
        assert_eq!(D.unit(), "°");
        assert_eq!(P.unit(), "%");
        assert_eq!(D.unit_us(), 6);
        assert_eq!(P.unit_us(), 5);
        assert_eq!(neutral_for("thr.min"), Some(1500));
        assert_eq!(neutral_for("steer.min"), None);
    }

    #[test]
    fn derece_donusumu() {
        assert_eq!(D.value(1000), 0.0);
        assert_eq!(D.value(1500), 90.0);
        assert_eq!(D.value(2000), 180.0);
        assert_eq!(D.to_us(0.0), 1000);
        assert_eq!(D.to_us(90.0), 1500);
        assert_eq!(D.to_us(45.0), 1250);
        assert_eq!(D.to_us(1.0), 1006);
        assert_eq!(D.format(1471), "85"); // 84,78
        assert_eq!(D.parse(" 90° "), Some(1500));
        assert_eq!(D.parse("45,5"), Some(1253));
        assert_eq!(D.parse("-9"), Some(950));
        assert_eq!(D.parse("abc"), None);
        assert_eq!(D.parse(""), None);
        assert_eq!(D.parse("inf"), None);
    }

    #[test]
    fn yuzde_donusumu() {
        assert_eq!(P.value(1000), -100.0);
        assert_eq!(P.value(2000), 100.0);
        assert_eq!(P.to_us(1.0), 1505);
        assert_eq!(P.format(1500), "0");
        assert_eq!(P.format(1552), "10"); // 10,4
        assert_eq!(P.format(1000), "-100");
        assert_eq!(P.parse("-100"), Some(1000));
        assert_eq!(P.parse(" 50 % "), Some(1750));
        assert_eq!(P.parse("%25"), Some(1625));
        assert_eq!(P.parse("x"), None);
    }

    #[test]
    fn oynatilan_uc_tam_dereceye_oturur_digeri_kalir() {
        // Başlangıç 84,78°'den 40,3°'ye: 40° = 1222 µs; bitiş 1555 kalır.
        assert_eq!(settle((1471, 1555), (40.3, D.value(1555)), D, 1000, 2000, None), (1222, 1555));
        assert_eq!(settle((1000, 2000), (0.0, 170.6), D, 1000, 2000, None), (1000, 1950));
        // Aralığın dışına taşmaz.
        assert_eq!(settle((1000, 2000), (0.0, 185.0), D, 1000, 2000, None), (1000, 2000));
        assert_eq!(settle((1200, 2000), (-5.0, 180.0), D, 1000, 2000, None), (1000, 2000));
    }

    #[test]
    fn uclar_arasinda_bir_birim_kalir() {
        // Başlangıç bitişin (1600 = 108°) üstüne çekildi: 107°'de durur.
        assert_eq!(settle((1200, 1600), (108.0, 108.0), D, 1000, 2000, None), (1594, 1600));
        assert_eq!(settle((1200, 1600), (36.0, 36.0), D, 1000, 2000, None), (1200, 1206));
    }

    #[test]
    fn gazda_yuzde_bir_ve_orta_iki_ucun_arasinda() {
        assert_eq!(settle((1000, 2000), (-37.4, 100.0), P, 1000, 2000, Some(1500)), (1315, 2000));
        assert_eq!(settle((1000, 2000), (0.0, 100.0), P, 1000, 2000, Some(1500)), (1495, 2000));
        assert_eq!(settle((1000, 2000), (-100.0, 0.4), P, 1000, 2000, Some(1500)), (1000, 1505));
        assert_eq!(settle((1000, 2000), (-100.0, 63.0), P, 1000, 2000, Some(1500)), (1000, 1815));
    }

    #[test]
    fn oynamayan_kaydirici_degismez() {
        assert_eq!(settle((1471, 1555), (D.value(1471), D.value(1555)), D, 1000, 2000, None), (1471, 1555));
    }

    #[test]
    fn yazma_sirasi() {
        assert_eq!(pair_writes((1000, 2000), (1000, 2000)), vec![]);
        assert_eq!(pair_writes((1000, 2000), (1200, 2000)), vec![(false, 1200)]);
        assert_eq!(pair_writes((1000, 2000), (1000, 1800)), vec![(true, 1800)]);
        // İkisi birden: alt uç eski üst ucun altında kalıyorsa önce alt.
        assert_eq!(pair_writes((1000, 2000), (1100, 1900)), vec![(false, 1100), (true, 1900)]);
        // Varsayılana dönüş (1700–1800 → 1000–2000): alt uç inerken önce alt.
        assert_eq!(pair_writes((1700, 1800), (1000, 2000)), vec![(false, 1000), (true, 2000)]);
        // Alt uç eski üst ucun üstüne çıkıyor: önce üst.
        assert_eq!(pair_writes((1000, 1200), (1500, 2000)), vec![(true, 2000), (false, 1500)]);
    }
}
