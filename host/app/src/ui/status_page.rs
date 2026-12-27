//! Durum sayfası: rozetler, giriş çubukları, çıkışlar, araç önizlemesi, 16 kanal grafiği.

use super::car_view::CarView;
use super::channels::{moving_channels, CHANNEL_COLORS, MOVE_DEADBAND, MOVE_WINDOW};
use super::parts::{ArcGauge, SectionCard, StatTile, NARROW_DP};
use super::theme::{self, Tone};
use crate::conn::ConnState;
use crate::model::card::CardParams;
use crate::model::catalog::channel_label;
use crate::model::text::{batt_text, link_text, permission_hint, rx_text};
use crate::Res;
use kompoz::prelude::*;
use kompoz::Icons;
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


/// Durum sayfası: her zaman pano düzeni. Kart bağlı ve durum geldiyse canlı değerler; değilse
/// aynı düzen iskelet olarak (değerler "—", gösterge boş, grafik boş, araçta LED yok) ve üstte
/// sebebi yazan bant. İskelete son durum hiç geçmez: yalnız `None`/boş değerler.
#[kompozable]
pub fn StatusPage(conn: ConnState, status: Option<Status>) {
    let (st, card) = match (&conn, status) {
        (ConnState::Connected(c), Some(st)) => (Some(st), c.card.clone()),
        _ => (None, CardParams::default()),
    };
    let banner = if st.is_some() {
        None
    } else {
        Some(banner_of(&conn))
    };
    Dashboard(st, card, banner);
}

/// Bant metni: ana sebep, varsa not, ve ton. Metinler bağlantı şeridiyle aynı kaynaktan.
pub(super) fn banner_of(conn: &ConnState) -> (String, Option<String>, Tone) {
    match conn {
        ConnState::NotFound => (
            string_resource(Res::string::baglan_bandi_yok()),
            None,
            theme::neutral(),
        ),
        ConnState::Connecting(port) => (
            string_resource(Res::string::serit_baglaniyor()),
            Some(port.clone()),
            theme::neutral(),
        ),
        ConnState::NoPermission(port) => (
            string_resource(Res::string::serit_izin_yok()),
            Some(format!("{port}: {}", permission_hint())),
            theme::alarm(),
        ),
        ConnState::Incompatible { reason, .. } => (
            string_resource_formatted(Res::string::serit_uyumsuz(), &[reason]),
            Some(string_resource(Res::string::serit_uyumsuz_ipucu())),
            theme::alarm(),
        ),
        // Bağlı ama ilk durum çerçevesi henüz gelmedi.
        ConnState::Connected(_) => (
            string_resource(Res::string::durum_veri_bekleniyor()),
            None,
            theme::neutral(),
        ),
    }
}

/// İskelet bandı: etiket `durum-iskelet` (bant), sebep metni `baglan-bandi`.
#[kompozable]
pub(super) fn ConnectBanner(main: String, note: Option<String>, tone: Tone) {
    Row(
        modifier = Modifier
            .fill_max_width()
            .background_with(tone.bg, RoundedCornerShape(12.dp()))
            .padding_hv_with(16.dp(), 10.dp())
            .test_tag("durum-iskelet"),
        horizontal_arrangement = Arrangement::spaced_by(16.dp()),
        vertical_alignment = Alignment::CenterVertically,
        content = {
            Text(
                main.clone(),
                modifier = Modifier.test_tag("baglan-bandi"),
                color = tone.fg,
                style = MaterialTheme::typography().title_medium,
            );
            if let Some(n) = &note {
                Text(
                    n.clone(),
                    color = tone.fg,
                    style = MaterialTheme::typography().body_small,
                );
            }
        },
    );
}

#[kompozable]
fn Dashboard(st: Option<Status>, card: CardParams, banner: Option<(String, Option<String>, Tone)>) {
    let scroll = remember_scroll_state();
    Column(
        modifier = Modifier
            .fill_max_size()
            .vertical_scroll(&scroll)
            .test_tag("durum-panosu"),
        vertical_arrangement = Arrangement::spaced_by(16.dp()),
        content = {
            if let Some((main, note, tone)) = &banner {
                ConnectBanner(main.clone(), note.clone(), *tone);
            }
            Tiles(st.clone());
            let (s, c) = (st.clone(), card.clone());
            BoxWithConstraints(
                modifier = Modifier.fill_max_width(),
                content = move |scope: &BoxWithConstraintsScope| {
                    let (s, c) = (s.clone(), c.clone());
                    if scope.max_width().0 >= NARROW_DP {
                        Row(
                            modifier = Modifier.fill_max_width(),
                            horizontal_arrangement = Arrangement::spaced_by(16.dp()),
                            content = {
                                Column(
                                    modifier = Modifier.weight(1.0),
                                    vertical_arrangement = Arrangement::spaced_by(16.dp()),
                                    content = {
                                        InputsCard(s.clone(), c.clone());
                                        OutputsCard(s.clone());
                                    },
                                );
                                Column(
                                    modifier = Modifier.weight(0.7),
                                    content = {
                                        CarCard(s.clone(), c.clone());
                                    },
                                );
                            },
                        );
                    } else {
                        Column(
                            modifier = Modifier.fill_max_width(),
                            vertical_arrangement = Arrangement::spaced_by(16.dp()),
                            content = {
                                InputsCard(s.clone(), c.clone());
                                OutputsCard(s.clone());
                                CarCard(s.clone(), c.clone());
                            },
                        );
                    }
                },
            );
            let s = st.clone();
            SectionCard(
                string_resource(Res::string::grafik()),
                Icons::Filled::Timeline(),
                "kart-kanallar",
                None,
                move || ChannelChart(s.clone()),
            );
            let counters = match &st {
                Some(s) => string_resource_formatted(
                    Res::string::alt_satir(),
                    &[&(s.loop_max_us as i64), &(s.rx_crc_errors as i64)],
                ),
                None => string_resource(Res::string::parca_bos()),
            };
            Text(counters, style = MaterialTheme::typography().body_small);
        },
    );
}

/// Üst sıra: bugünkü beş rozetin karoları, aynı etiket ve metinlerle; iskelette değersiz.
#[kompozable]
fn Tiles(st: Option<Status>) {
    let link_tone = |s: &Status| match s.link {
        LinkState::Ok => theme::ok(),
        LinkState::Failsafe => theme::alarm(),
        _ => theme::neutral(),
    };
    let on_off = |on: bool, yes: String, no: String, tone: Tone| {
        if on {
            (yes, tone)
        } else {
            (no, theme::neutral())
        }
    };
    let v: Option<[(String, Tone); 7]> = st.as_ref().map(|s| {
        [
            (link_text(s.link).to_string(), link_tone(s)),
            on_off(
                s.armed(),
                string_resource(Res::string::rozet_armed()),
                string_resource(Res::string::rozet_armed_degil()),
                theme::alarm(),
            ),
            on_off(
                s.config_mode(),
                string_resource(Res::string::rozet_ayar()),
                string_resource(Res::string::rozet_ayar_degil()),
                theme::warn(),
            ),
            on_off(
                s.unsaved_changes(),
                string_resource(Res::string::rozet_kaydedilmemis()),
                string_resource(Res::string::rozet_kayitli()),
                theme::warn(),
            ),
            on_off(
                s.defaults_loaded(),
                string_resource(Res::string::rozet_varsayilan()),
                string_resource(Res::string::rozet_ozel()),
                theme::warn(),
            ),
            (rx_text(s.rx), theme::neutral()),
            (batt_text(s.rx), theme::neutral()),
        ]
    });
    let specs = [
        ("rozet-link", Icons::Filled::SettingsInputAntenna(), Res::string::kutu_link()),
        ("rozet-armed", Icons::Filled::Lock(), Res::string::kutu_armed()),
        ("rozet-ayar", Icons::Filled::ToggleOn(), Res::string::kutu_ayar()),
        (
            "rozet-kaydedilmemis",
            Icons::Filled::Save(),
            Res::string::kutu_kayit(),
        ),
        (
            "rozet-varsayilan",
            Icons::Filled::Tune(),
            Res::string::kutu_ayarlar(),
        ),
        ("rozet-alici", Icons::Filled::Router(), Res::string::g_alici()),
        (
            "rozet-pil",
            Icons::Filled::BatteryChargingFull(),
            Res::string::g_pil(),
        ),
    ];
    FlowRow(
        horizontal_arrangement = Arrangement::spaced_by(12.dp()),
        vertical_arrangement = Arrangement::spaced_by(12.dp()),
        content = {
            for (i, (tag, icon, title)) in specs.iter().enumerate() {
                let (value, tone) = match &v {
                    Some(v) => (v[i].0.clone(), Some(v[i].1)),
                    None => (String::new(), None),
                };
                StatTile(tag, icon.clone(), string_resource(title.clone()), value, tone);
            }
        },
    );
}

#[kompozable]
fn InputsCard(st: Option<Status>, card: CardParams) {
    SectionCard(
        string_resource(Res::string::girisler()),
        Icons::Filled::SportsEsports(),
        "kart-girisler",
        None,
        move || Inputs(st.clone(), card.clone()),
    );
}

#[kompozable]
fn OutputsCard(st: Option<Status>) {
    SectionCard(
        string_resource(Res::string::cikislar()),
        Icons::Filled::Output(),
        "kart-cikislar",
        None,
        move || Outputs(st.clone()),
    );
}

/// Araç önizlemesi. İskelette `CarView`'a sıfırlanmış durum ve boş kart ayarı verilir: ayar
/// yoksa köşede LED sayısı 0'dır, yani hiç LED çizilmez (yalnız gövde).
#[kompozable]
fn CarCard(st: Option<Status>, card: CardParams) {
    SectionCard(
        string_resource(Res::string::arac()),
        Icons::Filled::DirectionsCar(),
        "kart-arac",
        None,
        move || {
            let (s, c) = match &st {
                Some(s) => (s.clone(), card.clone()),
                None => (blank_status(), CardParams::default()),
            };
            Column(
                modifier = Modifier.fill_max_width(),
                horizontal_alignment = Alignment::CenterHorizontally,
                content = {
                    CarView(s.clone(), c.clone());
                },
            );
        },
    );
}

/// İskelet için sıfırlanmış durum (hiçbir bayrak, hiçbir kanal).
fn blank_status() -> Status {
    Status {
        uptime_ms: 0,
        link: LinkState::Ok,
        flags: 0,
        turn: 0,
        ch: [0; 16],
        steer_us: 0,
        throttle_us: 0,
        gimbal_us: [0, 0],
        loop_max_us: 0,
        rx_crc_errors: 0,
        sbus: None,
        rx: None,
    }
}

/// Bir giriş çubuğu: başlık, kanal, ham değer ve µs; çubuk ham aralıkta. `raw == None` iskelet.
#[kompozable]
fn InputBar(title: String, channel: usize, raw: Option<u16>) {
    let fraction = raw.map_or(0.0, |r| {
        ((r as i32 - SBUS_RAW_MIN) as f32 / (SBUS_RAW_MAX - SBUS_RAW_MIN) as f32).clamp(0.0, 1.0)
    });
    let label = format!("{title} · {}", channel_label(channel as i32));
    let line = match raw {
        Some(r) => string_resource_formatted(
            Res::string::giris_satiri(),
            &[&label, &(r as i64), &(sbus_to_us(r) as i64)],
        ),
        None => format!("{label}: {}", string_resource(Res::string::parca_bos())),
    };
    Text(line, style = MaterialTheme::typography().body_medium);
    LinearProgressIndicator(move || fraction, modifier = Modifier.fill_max_width());
}

/// Girişler: direksiyon ve gaz göstergeleri, altında kartta tanımlı öteki kanalların çubukları.
#[kompozable]
fn Inputs(st: Option<Status>, card: CardParams) {
    let steer = channel_of(&card, "ch.steer", 0);
    let thr = channel_of(&card, "ch.throttle", 1);
    let us = |ch: usize| st.as_ref().map(|s| sbus_to_us(s.ch[ch]));
    let gauge_label = |title: String, ch: usize| format!("{title} · {}", channel_label(ch as i32));
    Row(
        modifier = Modifier.fill_max_width(),
        horizontal_arrangement = Arrangement::SpaceEvenly,
        content = {
            ArcGauge(
                "gosterge-direksiyon",
                gauge_label(string_resource(Res::string::direksiyon()), steer),
                us(steer),
            );
            ArcGauge(
                "gosterge-gaz",
                gauge_label(string_resource(Res::string::gaz()), thr),
                us(thr),
            );
        },
    );
    for (name, title) in [
        ("ch.gimbal1", string_resource(Res::string::gimbal1())),
        ("ch.gimbal2", string_resource(Res::string::gimbal2())),
    ] {
        if card.by_name(name).is_some() {
            let ch = channel_of(&card, name, 0);
            InputBar(title, ch, st.as_ref().map(|s| s.ch[ch]));
        }
    }
}

#[kompozable]
fn OutputLine(title: String, us: Option<u16>) {
    let value = match us {
        None => string_resource(Res::string::parca_bos()),
        Some(0) => string_resource(Res::string::kapali()),
        Some(us) => string_resource_formatted(Res::string::mikrosaniye(), &[&(us as i64)]),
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
fn Outputs(st: Option<Status>) {
    let us = |f: fn(&Status) -> u16| st.as_ref().map(f);
    OutputLine(string_resource(Res::string::direksiyon()), us(|s| s.steer_us));
    OutputLine(string_resource(Res::string::gaz()), us(|s| s.throttle_us));
    OutputLine(string_resource(Res::string::gimbal1()), us(|s| s.gimbal_us[0]));
    OutputLine(string_resource(Res::string::gimbal2()), us(|s| s.gimbal_us[1]));
}

/// Son 10 sn'nin kanal örnekleri (100 ms'de bir); eksikler `None`.
type History = Rc<RefCell<VecDeque<Option<[u16; 16]>>>>;


/// 16 kanal grafiği: son 10 sn, kanal aç/kapat, animasyonsuz.
#[kompozable]
fn ChannelChart(st: Option<Status>) {
    let latest = remember_updated_state!(st.clone());
    let history: History = remember(Rc::new(RefCell::new(VecDeque::from(vec![None; HISTORY]))));
    let producer = remember(CartesianChartModelProducer::new);
    let mut shown = remember(mutable_state_of([true; 16]));
    let mut moving = remember(mutable_state_of([false; 16]));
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
                // Kart yokken geçmiş silinir: yeniden bağlanınca eski örnekler görünmez.
                match latest.get() {
                    Some(s) => {
                        h.pop_front();
                        h.push_back(Some(s.ch));
                    }
                    None => h.iter_mut().for_each(|x| *x = None),
                }
            }
            fill_chart(&p, &hist.borrow(), &shown);
            let m = moving_channels(&hist.borrow(), MOVE_WINDOW, MOVE_DEADBAND);
            if m != moving {
                moving = m;
            }
            delay(REFRESH_MS).await;
        }
    });

    FlowRow(
        horizontal_arrangement = Arrangement::spaced_by(4.dp()),
        content = {
            for (i, &c) in CHANNEL_COLORS.iter().enumerate() {
                // Oynayan kanal: çip kendi çizgi renginde çerçeve ve nokta ile yanar.
                let lit = moving[i];
                let color = Color(c);
                let dot_tag = format!("kanal-{}-aktif", i + 1);
                let leading: Option<Rc<dyn Fn()>> = lit.then(|| {
                    Rc::new(move || {
                        Box(
                            modifier = Modifier
                                .size(8.dp())
                                .background_with(color, RoundedCornerShape(4.dp()))
                                .test_tag(dot_tag.clone()),
                            content = {},
                        );
                    }) as Rc<dyn Fn()>
                });
                FilterChip(
                    modifier = Modifier.test_tag(format!("kanal-{}", i + 1)),
                    leading_icon = leading,
                    border = lit.then(|| Some(BorderStroke(2.dp(), color))),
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
