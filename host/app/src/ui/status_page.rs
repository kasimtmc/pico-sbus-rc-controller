//! Durum sayfası: rozetler, giriş çubukları, çıkışlar, araç önizlemesi, 16 kanal grafiği.

use super::car_view::CarView;
use super::theme::{self, Tone};
use crate::conn::ConnState;
use crate::model::card::CardParams;
use crate::model::catalog::channel_label;
use crate::model::text::link_text;
use crate::Res;
use kompoz::prelude::*;
use picolink::{LinkState, Status};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Ham SBUS değerinin alt ve üst sınırı (firmware `config.h`).
const SBUS_RAW_MIN: i32 = 172;
const SBUS_RAW_MAX: i32 = 1811;
/// Grafikte tutulan örnek sayısı: 100 ms'de bir, 10 sn.
const HISTORY: usize = 100;
/// Grafik ve araç önizlemesi bu aralıkla yenilenir.
const REFRESH_MS: u64 = 100;

/// Firmware `sbus_to_us` karşılığı: ham kanal değeri → 1000..2000 µs.
pub fn sbus_to_us(raw: u16) -> u16 {
    let us = 1000 + (raw as i32 - SBUS_RAW_MIN) * 1000 / (SBUS_RAW_MAX - SBUS_RAW_MIN);
    us.clamp(1000, 2000) as u16
}

/// Kanal seçici parametresinin değeri (0–15); okunmadıysa `default`.
fn channel_of(card: &CardParams, name: &str, default: usize) -> usize {
    card.by_name(name)
        .and_then(|(_, v)| usize::try_from(v).ok())
        .filter(|v| *v < 16)
        .unwrap_or(default)
}

/// Kanalların grafikteki renkleri (koyu ve açık zeminde seçilebilir).
const CHANNEL_COLORS: [u32; 16] = [
    0xFFE53935, 0xFF1E88E5, 0xFF43A047, 0xFFFB8C00, 0xFF8E24AA, 0xFF00ACC1, 0xFFFDD835, 0xFF6D4C41,
    0xFFD81B60, 0xFF3949AB, 0xFF7CB342, 0xFFF4511E, 0xFF5E35B1, 0xFF00897B, 0xFFC0CA33, 0xFF757575,
];

#[kompozable]
pub fn StatusPage(conn: ConnState, status: Option<Status>) {
    let Some(st) = status else {
        Text(string_resource(Res::string::durum_veri_bekleniyor()));
        return;
    };
    let card = match &conn {
        ConnState::Connected(c) => c.card.clone(),
        _ => CardParams::default(),
    };
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier.fill_max_size().vertical_scroll(&scroll),
        vertical_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            Badges(st.clone());
            Row(
                modifier = Modifier.fill_max_width(),
                horizontal_arrangement = Arrangement::spaced_by(16.dp()),
                content = {
                    Column(
                        modifier = Modifier.weight(1.0),
                        vertical_arrangement = Arrangement::spaced_by(8.dp()),
                        content = {
                            Inputs(st.clone(), card.clone());
                            Outputs(st.clone());
                        },
                    );
                    Column(
                        vertical_arrangement = Arrangement::spaced_by(8.dp()),
                        content = {
                            Text(
                                string_resource(Res::string::arac()),
                                style = MaterialTheme::typography().title_medium,
                            );
                            CarView(st.clone(), card.clone());
                        },
                    );
                },
            );
            ChannelChart(st.clone());
            Text(
                string_resource_formatted(
                    Res::string::alt_satir(),
                    &[&(st.loop_max_us as i64), &(st.rx_crc_errors as i64)],
                ),
                style = MaterialTheme::typography().body_small,
            );
        },
    );
}

#[kompozable]
fn Badge(tag: &'static str, text: String, tone: Tone) {
    Text(
        text,
        modifier = Modifier
            .background_with(tone.bg, RoundedCornerShape(8.dp()))
            .padding_hv_with(10.dp(), 4.dp())
            .test_tag(tag),
        color = tone.fg,
        style = MaterialTheme::typography().label_large,
    );
}

#[kompozable]
fn Badges(st: Status) {
    let link_tone = match st.link {
        LinkState::Ok => theme::ok(),
        LinkState::Failsafe => theme::alarm(),
        _ => theme::neutral(),
    };
    FlowRow(
        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
        vertical_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            Badge("rozet-link", link_text(st.link).to_string(), link_tone);
            if st.armed() {
                Badge(
                    "rozet-armed",
                    string_resource(Res::string::rozet_armed()),
                    theme::alarm(),
                );
            } else {
                Badge(
                    "rozet-armed",
                    string_resource(Res::string::rozet_armed_degil()),
                    theme::neutral(),
                );
            }
            if st.config_mode() {
                Badge(
                    "rozet-ayar",
                    string_resource(Res::string::rozet_ayar()),
                    theme::warn(),
                );
            } else {
                Badge(
                    "rozet-ayar",
                    string_resource(Res::string::rozet_ayar_degil()),
                    theme::neutral(),
                );
            }
            if st.unsaved_changes() {
                Badge(
                    "rozet-kaydedilmemis",
                    string_resource(Res::string::rozet_kaydedilmemis()),
                    theme::warn(),
                );
            } else {
                Badge(
                    "rozet-kaydedilmemis",
                    string_resource(Res::string::rozet_kayitli()),
                    theme::neutral(),
                );
            }
            if st.defaults_loaded() {
                Badge(
                    "rozet-varsayilan",
                    string_resource(Res::string::rozet_varsayilan()),
                    theme::warn(),
                );
            } else {
                Badge(
                    "rozet-varsayilan",
                    string_resource(Res::string::rozet_ozel()),
                    theme::neutral(),
                );
            }
        },
    );
}

/// Bir giriş çubuğu: başlık, kanal, ham değer ve µs; çubuk ham aralıkta.
#[kompozable]
fn InputBar(title: String, channel: usize, raw: u16) {
    let fraction =
        ((raw as i32 - SBUS_RAW_MIN) as f32 / (SBUS_RAW_MAX - SBUS_RAW_MIN) as f32).clamp(0.0, 1.0);
    let label = format!("{title} · {}", channel_label(channel as i32));
    Text(
        string_resource_formatted(
            Res::string::giris_satiri(),
            &[&label, &(raw as i64), &(sbus_to_us(raw) as i64)],
        ),
        style = MaterialTheme::typography().body_medium,
    );
    LinearProgressIndicator(move || fraction, modifier = Modifier.fill_max_width());
}

#[kompozable]
fn Inputs(st: Status, card: CardParams) {
    let steer = channel_of(&card, "ch.steer", 0);
    let thr = channel_of(&card, "ch.throttle", 1);
    Text(
        string_resource(Res::string::girisler()),
        style = MaterialTheme::typography().title_medium,
    );
    InputBar(
        string_resource(Res::string::direksiyon()),
        steer,
        st.ch[steer],
    );
    InputBar(string_resource(Res::string::gaz()), thr, st.ch[thr]);
}

#[kompozable]
fn OutputLine(title: String, us: u16) {
    let value = if us == 0 {
        string_resource(Res::string::kapali())
    } else {
        string_resource_formatted(Res::string::mikrosaniye(), &[&(us as i64)])
    };
    Row(
        horizontal_arrangement = Arrangement::spaced_by(8.dp()),
        content = {
            Text(title, modifier = Modifier.width(120.dp()));
            Text(value);
        },
    );
}

#[kompozable]
fn Outputs(st: Status) {
    Text(
        string_resource(Res::string::cikislar()),
        style = MaterialTheme::typography().title_medium,
    );
    OutputLine(string_resource(Res::string::direksiyon()), st.steer_us);
    OutputLine(string_resource(Res::string::gaz()), st.throttle_us);
    OutputLine(string_resource(Res::string::gimbal1()), st.gimbal_us[0]);
    OutputLine(string_resource(Res::string::gimbal2()), st.gimbal_us[1]);
}

/// Son 10 sn'nin kanal örnekleri (100 ms'de bir); eksikler `None`.
type History = Rc<RefCell<VecDeque<Option<[u16; 16]>>>>;

/// 16 kanal grafiği: son 10 sn, kanal aç/kapat, animasyonsuz.
#[kompozable]
fn ChannelChart(st: Status) {
    let latest = remember_updated_state!(st.clone());
    let history: History = remember(Rc::new(RefCell::new(VecDeque::from(vec![None; HISTORY]))));
    let producer = remember(CartesianChartModelProducer::new);
    let mut shown = remember(mutable_state_of([true; 16]));
    let lines = remember({
        CHANNEL_COLORS
            .iter()
            .map(|c| named_args!(LineCartesianLayerLine(single_line_fill(Color(*c)))))
            .collect::<Vec<_>>()
    });

    let (p, hist) = (producer.clone(), history.clone());
    LaunchedEffect(shown, {
        loop {
            {
                let mut h = hist.borrow_mut();
                h.pop_front();
                h.push_back(Some(latest.get().ch));
            }
            fill_chart(&p, &hist.borrow(), &shown);
            delay(REFRESH_MS).await;
        }
    });

    Text(
        string_resource(Res::string::grafik()),
        style = MaterialTheme::typography().title_medium,
    );
    FlowRow(
        horizontal_arrangement = Arrangement::spaced_by(4.dp()),
        content = {
            for i in 0..16 {
                FilterChip(
                    selected = shown[i],
                    on_click = {
                        let mut s = shown;
                        s[i] = !s[i];
                        shown = s;
                    },
                    label = {
                        Text(string_resource_formatted(
                            Res::string::grafik_kanal(),
                            &[&(i as i64 + 1)],
                        ))
                    },
                );
            }
        },
    );
    let enabled: Vec<_> = (0..16)
        .filter(|i| shown[*i])
        .map(|i| lines[i].clone())
        .collect();
    let unit = string_resource(Res::string::saniye_birim());
    if enabled.is_empty() {
        Text(string_resource(Res::string::grafik_bos()));
    } else {
        CartesianChartHost(
            remember_cartesian_chart(
                vec![remember_line_cartesian_layer(
                    line_provider = series_line_provider(enabled),
                    range_provider = named_args!(fixed_range_provider(
                        min_y = Some(SBUS_RAW_MIN as f64),
                        max_y = Some(SBUS_RAW_MAX as f64)
                    )),
                )],
                start_axis = Some(remember_start_axis()),
                bottom_axis = Some(remember_bottom_axis(
                    value_formatter = Rc::new(
                        move |_: &CartesianMeasuringContext,
                              x: f64,
                              _: Option<AxisPositionVertical>| {
                            seconds_label(x, &unit)
                        },
                    ),
                )),
            ),
            producer,
            modifier = Modifier.fill_max_width(),
            scroll_state = remember_vico_scroll_state(scroll_enabled = false),
            animation_spec = None,
            initial_animation_spec = None,
        );
    }
}

/// Alt eksen: örnek sırası → "-10 sn" … "0 sn" (yuvarlanınca "-0" yazılmaz).
pub fn seconds_label(x: f64, unit: &str) -> String {
    let s = ((x - (HISTORY - 1) as f64) / 10.0).round();
    let s = if s == 0.0 { 0.0 } else { s };
    format!("{s:.0} {unit}")
}

/// Grafiğin verisini geçmişten yeniden kurar: açık kanalların her biri bir seri; eksik
/// örnek boşluk (NaN).
fn fill_chart(
    p: &CartesianChartModelProducer,
    hist: &VecDeque<Option<[u16; 16]>>,
    shown: &[bool; 16],
) {
    if !shown.iter().any(|s| *s) {
        return;
    }
    p.transact(|t| {
        t.line_series(|s| {
            for ch in (0..16).filter(|i| shown[*i]) {
                s.series(
                    hist.iter()
                        .map(|smp| smp.map_or(f64::NAN, |c| c[ch] as f64)),
                );
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sbus_us_donusumu() {
        assert_eq!(sbus_to_us(172), 1000);
        assert_eq!(sbus_to_us(1811), 2000);
        assert_eq!(sbus_to_us(0), 1000);
        assert_eq!(sbus_to_us(2047), 2000);
        assert_eq!(sbus_to_us(992), 1500);
    }

    #[test]
    fn eksen_saniyesi() {
        assert_eq!(seconds_label(99.0, "sn"), "0 sn");
        assert_eq!(seconds_label(98.6, "sn"), "0 sn");
        assert_eq!(seconds_label(0.0, "sn"), "-10 sn");
        assert_eq!(seconds_label(49.0, "sn"), "-5 sn");
    }
}
