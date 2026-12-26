//! Sayfaların ortak parçaları: başlıklı kart, değer karosu (iskelet halli) ve yay gösterge.
//! Durum, Ayarlar ve öteki sayfalar bunlarla dizilir.

use super::theme::Tone;
use crate::Res;
use kompoz::prelude::*;
use kompoz::ui::draw::DrawScope;
use kompoz::Icons;
use std::rc::Rc;

/// Tek sütuna inme eşiği: içerik genişliği (dp).
pub const NARROW_DP: f32 = 900.0;

/// Gösterge aralığı (µs): alt, orta (nötr) ve üst uç.
const US_MIN: u16 = 1000;
const US_MID: u16 = 1500;
const US_MAX: u16 = 2000;

/// Yayın başlangıç açısı ve süpürme açısı (derece; 0 = saat 3, saat yönünde artar).
const ARC_START: f32 = 150.0;
const ARC_SWEEP: f32 = 240.0;

/// `us` darbe genişliğinin göstergedeki yeri: 1000 -> 0.0, 1500 -> 0.5, 2000 -> 1.0; dışı kırpılır.
pub fn gauge_fraction(us: u16) -> f32 {
    let us = us.clamp(US_MIN, US_MAX);
    (us - US_MIN) as f32 / (US_MAX - US_MIN) as f32
}

/// Başlıklı kart: `ElevatedCard`, üstte simge + başlık satırı, 16 dp iç boşluk.
/// `tag` başlık metnine konur. `trailing` verilirse başlığın sağında (düğme, anahtar vb. için)
/// çizilir.
#[kompozable]
pub fn SectionCard(
    title: String,
    icon: ImageVector,
    tag: &'static str,
    trailing: Option<Rc<dyn Fn()>>,
    content: impl Fn() + 'static,
) {
    ElevatedCard(
        modifier = Modifier.fill_max_width(),
        content = {
            Column(
                modifier = Modifier.fill_max_width().padding(16.dp()),
                vertical_arrangement = Arrangement::spaced_by(12.dp()),
                content = {
                    Row(
                        modifier = Modifier.fill_max_width(),
                        vertical_alignment = Alignment::CenterVertically,
                        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
                        content = {
                            VectorIcon(icon.clone(), None);
                            Text(
                                title.clone(),
                                modifier = Modifier.weight(1.0).test_tag(tag),
                                style = MaterialTheme::typography().title_medium,
                            );
                            if let Some(t) = &trailing {
                                t();
                            }
                        },
                    );
                    content();
                },
            );
        },
    );
}

/// Değer karosu: simge + başlık, altında büyük değer. `tone` verilirse durum renkleri (temadan
/// bağımsız); `None` iskelet: soluk `surface_variant` zemin, değer "—". `tag` değer metnindedir.
#[kompozable]
pub fn StatTile(
    tag: &'static str,
    icon: ImageVector,
    title: String,
    value: String,
    tone: Option<Tone>,
) {
    let scheme = MaterialTheme::color_scheme();
    let (bg, fg, shown) = match tone {
        Some(t) => (t.bg, t.fg, value.clone()),
        None => (
            scheme.surface_variant,
            scheme.on_surface_variant,
            string_resource(Res::string::parca_bos()),
        ),
    };
    Column(
        modifier = Modifier
            .background_with(bg, RoundedCornerShape(12.dp()))
            .padding(12.dp()),
        vertical_arrangement = Arrangement::spaced_by(4.dp()),
        content = {
            Row(
                vertical_alignment = Alignment::CenterVertically,
                horizontal_arrangement = Arrangement::spaced_by(6.dp()),
                content = {
                    VectorIcon(icon.clone(), None, tint = fg);
                    Text(
                        title.clone(),
                        color = fg,
                        style = MaterialTheme::typography().label_medium,
                    );
                },
            );
            Text(
                shown.clone(),
                modifier = Modifier.test_tag(tag),
                color = fg,
                style = MaterialTheme::typography().headline_small,
            );
        },
    );
}

/// 240 derecelik yay gösterge (1000..2000 µs), 1500'de orta işaret; 1500 altı `tertiary`, üstü
/// `primary` dolgu. `us == None` boş yay ve "—". `tag` değer metnindedir ("1500 µs" ya da "—"),
/// `label` yayın altındaki ad.
#[kompozable]
pub fn ArcGauge(tag: &'static str, label: String, us: Option<u16>) {
    let scheme = MaterialTheme::color_scheme();
    let track = scheme.surface_variant;
    let mark = scheme.outline;
    let fill = match us {
        Some(u) if u < US_MID => scheme.tertiary,
        _ => scheme.primary,
    };
    let fraction = us.map(gauge_fraction);
    let value = match us {
        Some(u) => string_resource_formatted(Res::string::gosterge_us(), &[&(u as i64)]),
        None => string_resource(Res::string::parca_bos()),
    };
    Column(
        horizontal_alignment = Alignment::CenterHorizontally,
        content = {
            Canvas(
                Modifier.width(140.dp()).height(110.dp()),
                on_draw = move |d: &mut DrawScope| draw_gauge(d, track, mark, fill, fraction),
            );
            Text(
                value.clone(),
                modifier = Modifier.test_tag(tag),
                style = MaterialTheme::typography().title_medium,
            );
            Text(
                label.clone(),
                color = scheme.on_surface_variant,
                style = MaterialTheme::typography().label_medium,
            );
        },
    );
}

/// Değer yayı: ortadan (tepe) başlar, `f` 0.5'in altında negatif (saat yönü tersi) süpürür.
fn gauge_arc(f: f32) -> (f32, f32) {
    (ARC_START + ARC_SWEEP / 2.0, ARC_SWEEP * (f - 0.5))
}

fn draw_gauge(d: &mut DrawScope, track: Color, mark: Color, fill: Color, fraction: Option<f32>) {
    let size = d.size();
    let stroke_w = (size.width * 0.09).max(4.0);
    let side = size.width.min(size.height * 1.25) - stroke_w;
    let top_left = Offset::new((size.width - side) / 2.0, stroke_w / 2.0);
    let oval = Size::new(side, side);
    named_args!(d.draw_arc(
        track,
        ARC_START,
        ARC_SWEEP,
        false,
        top_left = top_left,
        size = oval,
        style = Stroke(stroke_w).into(),
    ));
    if let Some(f) = fraction.filter(|f| (*f - 0.5).abs() > f32::EPSILON) {
        let (start, sweep) = gauge_arc(f);
        named_args!(d.draw_arc(
            fill,
            start,
            sweep,
            false,
            top_left = top_left,
            size = oval,
            style = Stroke(stroke_w).into(),
        ));
    }
    // Orta işaret: yayın tepesinde, halkanın içinden dışına kısa çizgi.
    let cx = size.width / 2.0;
    let r = side / 2.0;
    let cy = top_left.y + r;
    named_args!(d.draw_line(
        mark,
        Offset::new(cx, cy - r - stroke_w * 0.7),
        Offset::new(cx, cy - r + stroke_w * 0.7),
        stroke_width = 2.0,
    ));
}

/// Test kancası: parçaları kıyas için çizer (`tests/ui.rs`).
#[doc(hidden)]
#[kompozable]
pub fn PartsProbe() {
    let icon = Icons::Filled::Refresh();
    StatTile(
        "t1",
        icon.clone(),
        "Link".to_string(),
        "Bağlı".to_string(),
        Some(super::theme::ok()),
    );
    StatTile(
        "t2",
        icon.clone(),
        "Link".to_string(),
        "Bağlı".to_string(),
        None,
    );
    ArcGauge("g1", "Direksiyon".to_string(), Some(1500));
    ArcGauge("g2", "Gaz".to_string(), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gosterge_orani() {
        assert_eq!(gauge_fraction(1000), 0.0);
        assert_eq!(gauge_fraction(1500), 0.5);
        assert_eq!(gauge_fraction(2000), 1.0);
        assert_eq!(gauge_fraction(800), 0.0);
        assert_eq!(gauge_fraction(2300), 1.0);
    }

    #[test]
    fn yay_ortadan_dolar() {
        let top = ARC_START + ARC_SWEEP / 2.0;
        assert_eq!(gauge_arc(gauge_fraction(1500)), (top, 0.0));
        assert_eq!(gauge_arc(gauge_fraction(2000)), (top, 120.0));
        assert_eq!(gauge_arc(gauge_fraction(1000)), (top, -120.0));
    }
}
