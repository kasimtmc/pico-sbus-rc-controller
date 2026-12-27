//! LED önizlemesi: firmware `src/lights.c` (`lights_pixel`) hesabının karşılığı.

use super::card::CardParams;
use picolink::{LinkState, Status};

/// Aracın dört köşesi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Corner {
    FL,
    FR,
    RL,
    RR,
}

impl Corner {
    /// Parametre adlarındaki kısaltma (`fl`, `fr`, `rl`, `rr`).
    pub fn key(self) -> &'static str {
        match self {
            Corner::FL => "fl",
            Corner::FR => "fr",
            Corner::RL => "rl",
            Corner::RR => "rr",
        }
    }

    fn is_front(self) -> bool {
        matches!(self, Corner::FL | Corner::FR)
    }

    fn is_left(self) -> bool {
        matches!(self, Corner::FL | Corner::RL)
    }
}

const OFF: [u8; 3] = [0, 0, 0];

fn value(cfg: &CardParams, name: &str) -> Option<i32> {
    cfg.by_name(name).map(|(_, v)| v)
}

fn color(cfg: &CardParams, name: &str) -> [u8; 3] {
    value(cfg, name).map_or(OFF, |v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

fn lamp_color(c: Corner, st: &Status, cfg: &CardParams) -> [u8; 3] {
    if c.is_front() {
        return if st.headlights() {
            color(cfg, "led.color.white")
        } else {
            OFF
        };
    }
    if st.braking() {
        color(cfg, "led.color.brake")
    } else if st.headlights() {
        color(cfg, "led.color.park")
    } else {
        OFF
    }
}

/// Sinyal etkin mi ve şu an yanıyor mu. `led.blink_ms` 0 ya da bilinmiyorsa yanıp
/// sönme yoktur: etkin sinyal sürekli yanar (sıfıra bölme yok).
fn signal_on(c: Corner, st: &Status, cfg: &CardParams, now_ms: u32) -> bool {
    let active = st.link == LinkState::Failsafe
        || (st.turn == -1 && c.is_left())
        || (st.turn == 1 && !c.is_left());
    if !active {
        return false;
    }
    let blink = value(cfg, "led.blink_ms").map_or(0, |v| u32::try_from(v).unwrap_or(0));
    blink == 0 || now_ms % blink < blink / 2
}

/// Köşedeki bir pikselin rengi. Rol 0 lamba, 1 sinyal, 2 (ve tanınmayan) ikisi.
pub fn pixel(c: Corner, role: u8, st: &Status, cfg: &CardParams, now_ms: u32) -> [u8; 3] {
    match role {
        0 => lamp_color(c, st, cfg),
        1 => {
            if signal_on(c, st, cfg, now_ms) {
                color(cfg, "led.color.amber")
            } else {
                OFF
            }
        }
        _ => {
            if signal_on(c, st, cfg, now_ms) {
                color(cfg, "led.color.amber")
            } else {
                lamp_color(c, st, cfg)
            }
        }
    }
}

/// Köşedeki `led.count.*` kadar pikselin renkleri (en çok 8), her biri kendi
/// `led.role.<köşe>.<i>` rolüyle. Bilinmeyen rol lamba sayılır.
pub fn corner_preview(c: Corner, st: &Status, cfg: &CardParams, now_ms: u32) -> Vec<[u8; 3]> {
    let count = value(cfg, &format!("led.count.{}", c.key()))
        .unwrap_or(0)
        .clamp(0, 8);
    (0..count)
        .map(|i| {
            let role = value(cfg, &format!("led.role.{}.{i}", c.key()))
                .and_then(|r| u8::try_from(r).ok())
                .unwrap_or(0);
            pixel(c, role, st, cfg, now_ms)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::card::CardParams;
    use picolink::{LinkState, ParamDesc, ParamType, Status};
    use std::collections::HashMap;

    const WHITE: i32 = 0xFFFFF0;
    const PARK: i32 = 0x400000;
    const BRAKE: i32 = 0xFF0000;
    const AMBER: i32 = 0xFF8000;

    fn cfg(blink_ms: i32) -> CardParams {
        let params: [(u16, ParamType, &str, i32); 9] = [
            (71, ParamType::U16, "led.blink_ms", blink_ms),
            (72, ParamType::Rgb, "led.color.white", WHITE),
            (73, ParamType::Rgb, "led.color.park", PARK),
            (74, ParamType::Rgb, "led.color.brake", BRAKE),
            (75, ParamType::Rgb, "led.color.amber", AMBER),
            (80, ParamType::U8, "led.count.fl", 2),
            (81, ParamType::U8, "led.count.fr", 2),
            (82, ParamType::U8, "led.count.rl", 2),
            (83, ParamType::U8, "led.count.rr", 2),
        ];
        let mut descs = Vec::new();
        let mut values = HashMap::new();
        for (id, ty, name, v) in params {
            descs.push(ParamDesc {
                id,
                ty,
                min: 0,
                max: 0xFFFFFF,
                default: v,
                name: name.into(),
            });
            values.insert(id, v);
        }
        CardParams { descs, values }
    }

    fn status(flags: u8, turn: i8, link: LinkState) -> Status {
        Status {
            uptime_ms: 0,
            link,
            flags,
            turn,
            ch: [1500; 16],
            steer_us: 1500,
            throttle_us: 1500,
            gimbal_us: [1500; 2],
            loop_max_us: 0,
            rx_crc_errors: 0,
            sbus: None,
            rx: None,
        }
    }

    fn rgb(v: i32) -> [u8; 3] {
        [(v >> 16) as u8, (v >> 8) as u8, v as u8]
    }

    const HEADLIGHTS: u8 = 4;
    const BRAKING: u8 = 8;
    const ALL: [Corner; 4] = [Corner::FL, Corner::FR, Corner::RL, Corner::RR];

    #[test]
    fn isik_on_kose_far() {
        let c = cfg(500);
        let on = status(HEADLIGHTS, 0, LinkState::Ok);
        assert_eq!(pixel(Corner::FL, 0, &on, &c, 0), rgb(WHITE));
        let off = status(0, 0, LinkState::Ok);
        assert_eq!(pixel(Corner::FL, 0, &off, &c, 0), [0, 0, 0]);
    }

    #[test]
    fn isik_arka_fren_onceliklidir() {
        let c = cfg(500);
        let st = status(HEADLIGHTS | BRAKING, 0, LinkState::Ok);
        assert_eq!(pixel(Corner::RL, 0, &st, &c, 0), rgb(BRAKE));
        let park = status(HEADLIGHTS, 0, LinkState::Ok);
        assert_eq!(pixel(Corner::RR, 0, &park, &c, 0), rgb(PARK));
    }

    #[test]
    fn isik_sinyal_failsafe_ve_yon() {
        let c = cfg(500);
        let fs = status(0, 0, LinkState::Failsafe);
        for k in ALL {
            assert_eq!(pixel(k, 1, &fs, &c, 0), rgb(AMBER), "{k:?}");
            assert_eq!(pixel(k, 1, &fs, &c, 300), [0, 0, 0], "{k:?}");
        }
        let left = status(0, -1, LinkState::Ok);
        assert_eq!(pixel(Corner::FL, 1, &left, &c, 0), rgb(AMBER));
        assert_eq!(pixel(Corner::RL, 1, &left, &c, 0), rgb(AMBER));
        assert_eq!(pixel(Corner::FR, 1, &left, &c, 0), [0, 0, 0]);
        assert_eq!(pixel(Corner::RR, 1, &left, &c, 0), [0, 0, 0]);
    }

    #[test]
    fn isik_blink_sifir_surekli_yanar() {
        let c = cfg(0);
        let st = status(0, 1, LinkState::Ok);
        for now in [0, 1, 299, 12345] {
            assert_eq!(pixel(Corner::FR, 1, &st, &c, now), rgb(AMBER));
        }
        assert_eq!(pixel(Corner::FL, 1, &st, &c, 0), [0, 0, 0]);
    }

    #[test]
    fn isik_rol_ikisi_ve_onizleme() {
        let mut c = cfg(500);
        let st = status(HEADLIGHTS, -1, LinkState::Ok);
        assert_eq!(pixel(Corner::FL, 2, &st, &c, 0), rgb(AMBER));
        assert_eq!(pixel(Corner::FL, 2, &st, &c, 300), rgb(WHITE));
        // FL: 2 piksel, ikincisi sinyal rolünde.
        c.descs.push(ParamDesc {
            id: 101,
            ty: ParamType::U8,
            min: 0,
            max: 2,
            default: 0,
            name: "led.role.fl.1".into(),
        });
        c.values.insert(101, 1);
        assert_eq!(
            corner_preview(Corner::FL, &st, &c, 300),
            vec![rgb(WHITE), [0, 0, 0]]
        );
        assert_eq!(
            corner_preview(Corner::FL, &st, &c, 0),
            vec![rgb(WHITE), rgb(AMBER)]
        );
        assert_eq!(corner_preview(Corner::RR, &st, &c, 0), vec![rgb(PARK); 2]);
        assert!(corner_preview(Corner::RR, &st, &CardParams::default(), 0).is_empty());
    }
}
