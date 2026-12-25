//! Araç önizlemesi: üstten görünen gövde ve dört köşedeki LED'ler, `corner_preview` renkleriyle.
//! 100 ms'de bir yeniden çizilir (sinyal yanıp sönmesi için).

use crate::model::card::CardParams;
use crate::model::lights::{corner_preview, Corner};
use kompoz::prelude::*;
use kompoz::ui::draw::DrawScope;
use picolink::Status;

/// Yeniden çizim aralığı.
const TICK_MS: u64 = 100;

/// Köşelerin piksel renkleri, `now_ms` anında.
pub fn corner_colors(st: &Status, card: &CardParams, now_ms: u32) -> [Vec<[u8; 3]>; 4] {
    [Corner::FL, Corner::FR, Corner::RL, Corner::RR].map(|c| corner_preview(c, st, card, now_ms))
}

fn rgb(c: [u8; 3]) -> Color {
    Color(0xFF00_0000_u32 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
}

#[kompozable]
pub fn CarView(st: Status, card: CardParams) {
    let mut tick = remember(mutable_state_of(0u32));
    LaunchedEffect((), {
        loop {
            delay(TICK_MS).await;
            tick = tick.wrapping_add(1);
        }
    });
    let now_ms = tick.wrapping_mul(TICK_MS as u32);
    let colors = corner_colors(&st, &card, now_ms);
    let body = MaterialTheme::color_scheme().surface_variant;
    let outline = MaterialTheme::color_scheme().outline;
    Canvas(
        Modifier.width(180.dp()).height(300.dp()),
        on_draw = move |d: &mut DrawScope| draw_car(d, &colors, body, outline),
    );
}

/// Gövde ortada; ön üstte. Her köşenin pikselleri gövdenin köşesinde yan yana dizilir.
fn draw_car(d: &mut DrawScope, colors: &[Vec<[u8; 3]>; 4], body: Color, outline: Color) {
    let size = d.size();
    let (w, h) = (size.width, size.height);
    let margin = w * 0.12;
    let corner = CornerRadius::circular(w * 0.15);
    named_args!(d.draw_round_rect(
        body,
        top_left = Offset::new(margin, margin),
        size = Size::new(w - 2.0 * margin, h - 2.0 * margin),
        corner_radius = corner,
    ));
    named_args!(d.draw_round_rect(
        outline,
        top_left = Offset::new(margin, margin),
        size = Size::new(w - 2.0 * margin, h - 2.0 * margin),
        corner_radius = corner,
        style = Stroke(2.0).into(),
    ));
    let r = (w * 0.045).max(3.0);
    let step = r * 2.4;
    // FL, FR, RL, RR: x başlangıcı ve yönü, y.
    let rows = [
        (margin + r, 1.0, margin * 0.5),
        (w - margin - r, -1.0, margin * 0.5),
        (margin + r, 1.0, h - margin * 0.5),
        (w - margin - r, -1.0, h - margin * 0.5),
    ];
    for (pixels, (x0, dir, y)) in colors.iter().zip(rows) {
        for (i, c) in pixels.iter().enumerate() {
            let center = Offset::new(x0 + dir * step * i as f32, y);
            named_args!(d.draw_circle(rgb(*c), radius = r, center = center));
            named_args!(d.draw_circle(
                outline,
                radius = r,
                center = center,
                style = Stroke(1.0).into()
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renk_donusumu() {
        assert_eq!(rgb([0x12, 0x34, 0x56]), Color(0xFF123456_u32));
    }
}
