//! Köşe LED düzenleyicisi: araç çizimi (canlı önizleme), köşe seçimi, seçili köşenin
//! `led.count.<köşe>` kaydırıcısı ve LED başına rol seçici (`led.role.<köşe>.<i>`).

use super::car_view::CarView;
use super::settings_page::SettingsUi;
use super::widgets::{field_spec, FieldSpec, ParamField};
use crate::conn::ManagerHandle;
use crate::model::card::CardParams;
use crate::model::catalog::Widget;
use crate::model::lights::Corner;
use crate::Res;
use kompoz::prelude::*;
use picolink::{LinkState, Status};
use std::sync::Arc;

/// Köşe başına en çok LED (firmware `CORNER_MAX_LEDS`).
const MAX_LEDS: i32 = 8;

/// Önizleme için STATUS gelmediyse: alıcı bağlı, farlar açık.
fn preview_status(st: Option<Status>) -> Status {
    st.unwrap_or(Status {
        uptime_ms: 0,
        link: LinkState::Ok,
        flags: 4,
        turn: 0,
        ch: [992; 16],
        steer_us: 1500,
        throttle_us: 1500,
        gimbal_us: [1500, 0],
        loop_max_us: 0,
        rx_crc_errors: 0,
    })
}

/// Seçili köşenin gösterilecek rol parametrelerinin adları: LED sayısı kadar.
pub fn role_names(c: Corner, count: i32) -> Vec<String> {
    (0..count.clamp(0, MAX_LEDS))
        .map(|i| format!("led.role.{}.{i}", c.key()))
        .collect()
}

#[kompozable]
fn CornerChip(corner: Corner, selected: bool, on_select: impl Fn() + 'static) {
    let label = match corner {
        Corner::FL => string_resource(Res::string::kose_fl()),
        Corner::FR => string_resource(Res::string::kose_fr()),
        Corner::RL => string_resource(Res::string::kose_rl()),
        Corner::RR => string_resource(Res::string::kose_rr()),
    };
    FilterChip(
        selected = selected,
        on_click = on_select,
        label = { Text(label.clone()) },
        modifier = Modifier.test_tag(format!("kose-{}", corner.key())),
    );
}

/// `card`: gösterilen (yerel düzenlemeler işlenmiş) değerler.
#[kompozable]
pub fn LedEditor(
    card: CardParams,
    status: Option<Status>,
    ui: SettingsUi,
    handle: Arc<ManagerHandle>,
    read_only: bool,
) {
    let mut corner = remember(mutable_state_of(Corner::FL));
    let st = preview_status(status.clone());
    Column(
        modifier = Modifier.fill_max_width(),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            Row(
                horizontal_arrangement = Arrangement::spaced_by(16.dp()),
                vertical_alignment = Alignment::CenterVertically,
                content = {
                    Column(
                        vertical_arrangement = Arrangement::spaced_by(220.dp()),
                        content = {
                            CornerChip(Corner::FL, corner == Corner::FL, move || {
                                corner = Corner::FL
                            });
                            CornerChip(Corner::RL, corner == Corner::RL, move || {
                                corner = Corner::RL
                            });
                        },
                    );
                    CarView(st.clone(), card.clone());
                    Column(
                        vertical_arrangement = Arrangement::spaced_by(220.dp()),
                        content = {
                            CornerChip(Corner::FR, corner == Corner::FR, move || {
                                corner = Corner::FR
                            });
                            CornerChip(Corner::RR, corner == Corner::RR, move || {
                                corner = Corner::RR
                            });
                        },
                    );
                },
            );
            let count_name = format!("led.count.{}", corner.key());
            let count = card.by_name(&count_name).map(|(_, v)| v);
            if let Some((d, v)) = card.by_name(&count_name) {
                // Katalogda sayı kutusu; burada kaydırıcı + kutu.
                let spec = FieldSpec {
                    widget: Widget::Slider,
                    ..field_spec(d)
                };
                ParamField(d.clone(), v, spec, ui.clone(), handle.clone(), read_only);
            }
            let names = role_names(corner, count.unwrap_or(0));
            if count == Some(0) {
                Text(
                    string_resource(Res::string::kose_bos()),
                    style = MaterialTheme::typography().body_small,
                );
            }
            for name in names {
                if let Some((d, v)) = card.by_name(&name) {
                    ParamField(
                        d.clone(),
                        v,
                        field_spec(d),
                        ui.clone(),
                        handle.clone(),
                        read_only,
                    );
                }
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kose_rol_adlari() {
        assert_eq!(
            role_names(Corner::RL, 3),
            ["led.role.rl.0", "led.role.rl.1", "led.role.rl.2"]
        );
        assert!(role_names(Corner::FL, 0).is_empty());
        assert_eq!(role_names(Corner::FR, 99).len(), 8);
    }
}
