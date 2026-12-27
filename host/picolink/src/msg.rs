//! Typed messages and their payload encodings.
use crate::frame::Frame;
use std::fmt;

pub const T_HELLO: u8 = 0x01;
pub const T_PARAM_DESC_GET: u8 = 0x10;
pub const T_PARAM_GET: u8 = 0x11;
pub const T_PARAM_SET: u8 = 0x12;
pub const T_SAVE: u8 = 0x13;
pub const T_RESET_DEFAULTS: u8 = 0x14;
pub const T_TELEMETRY_RATE: u8 = 0x15;
pub const T_CONFIG_ENTER: u8 = 0x16;
pub const T_CONFIG_EXIT: u8 = 0x17;
pub const T_PING: u8 = 0x18;
pub const T_REBOOT: u8 = 0x20;
pub const T_REBOOT_BOOTSEL: u8 = 0x21;
pub const T_DEVICE_INFO: u8 = 0x81;
pub const T_STATUS: u8 = 0x82;
pub const T_PARAM_DESC: u8 = 0x90;
pub const T_PARAM_VALUE: u8 = 0x91;
pub const T_ACK: u8 = 0xF0;
pub const T_NACK: u8 = 0xF1;

/// Length of the STATUS payload this host knows (protocol 1.0). Later minor
/// versions may send a longer payload; the extra bytes are ignored.
pub const STATUS_LEN: usize = 51;

/// Host to device requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Hello,
    ParamDescGet(u16),
    ParamGet(u16),
    ParamSet(u16, i32),
    Save,
    ResetDefaults,
    TelemetryRate(u8),
    ConfigEnter,
    ConfigExit,
    Ping,
    Reboot,
    RebootBootsel,
}

impl Request {
    /// Message type id and payload bytes.
    pub fn encode(&self) -> (u8, Vec<u8>) {
        match *self {
            Request::Hello => (T_HELLO, vec![]),
            Request::ParamDescGet(i) => (T_PARAM_DESC_GET, i.to_le_bytes().to_vec()),
            Request::ParamGet(i) => (T_PARAM_GET, i.to_le_bytes().to_vec()),
            Request::ParamSet(i, v) => {
                let mut p = i.to_le_bytes().to_vec();
                p.extend_from_slice(&v.to_le_bytes());
                (T_PARAM_SET, p)
            }
            Request::Save => (T_SAVE, vec![]),
            Request::ResetDefaults => (T_RESET_DEFAULTS, vec![]),
            Request::TelemetryRate(hz) => (T_TELEMETRY_RATE, vec![hz]),
            Request::ConfigEnter => (T_CONFIG_ENTER, vec![]),
            Request::ConfigExit => (T_CONFIG_EXIT, vec![]),
            Request::Ping => (T_PING, vec![]),
            Request::Reboot => (T_REBOOT, vec![]),
            Request::RebootBootsel => (T_REBOOT_BOOTSEL, vec![]),
        }
    }

    /// Inverse of [`Request::encode`]. Like the firmware (`proto.c`), the
    /// payload length must match exactly; `None` for a wrong length or a type
    /// that is not a request.
    pub fn decode(ty: u8, payload: &[u8]) -> Option<Request> {
        let u16_at = |i: usize| u16::from_le_bytes([payload[i], payload[i + 1]]);
        let empty = |r: Request| payload.is_empty().then_some(r);
        match ty {
            T_HELLO => empty(Request::Hello),
            T_PARAM_DESC_GET if payload.len() == 2 => Some(Request::ParamDescGet(u16_at(0))),
            T_PARAM_GET if payload.len() == 2 => Some(Request::ParamGet(u16_at(0))),
            T_PARAM_SET if payload.len() == 6 => Some(Request::ParamSet(
                u16_at(0),
                i32::from_le_bytes(payload[2..6].try_into().ok()?),
            )),
            T_SAVE => empty(Request::Save),
            T_RESET_DEFAULTS => empty(Request::ResetDefaults),
            T_TELEMETRY_RATE if payload.len() == 1 => Some(Request::TelemetryRate(payload[0])),
            T_CONFIG_ENTER => empty(Request::ConfigEnter),
            T_CONFIG_EXIT => empty(Request::ConfigExit),
            T_PING => empty(Request::Ping),
            T_REBOOT => empty(Request::Reboot),
            T_REBOOT_BOOTSEL => empty(Request::RebootBootsel),
            _ => None,
        }
    }
}

/// NACK reason codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NackCode {
    UnknownMsg,
    BadLen,
    BadId,
    OutOfRange,
    InvalidCombo,
    Armed,
    NotInConfig,
    FlashFail,
    Other(u8),
}

impl NackCode {
    pub fn from_u8(c: u8) -> Self {
        match c {
            1 => Self::UnknownMsg,
            2 => Self::BadLen,
            3 => Self::BadId,
            4 => Self::OutOfRange,
            5 => Self::InvalidCombo,
            6 => Self::Armed,
            7 => Self::NotInConfig,
            8 => Self::FlashFail,
            o => Self::Other(o),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::UnknownMsg => 1,
            Self::BadLen => 2,
            Self::BadId => 3,
            Self::OutOfRange => 4,
            Self::InvalidCombo => 5,
            Self::Armed => 6,
            Self::NotInConfig => 7,
            Self::FlashFail => 8,
            Self::Other(o) => o,
        }
    }
}

impl fmt::Display for NackCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownMsg => f.write_str("UNKNOWN_MSG"),
            Self::BadLen => f.write_str("BAD_LEN"),
            Self::BadId => f.write_str("BAD_ID"),
            Self::OutOfRange => f.write_str("OUT_OF_RANGE"),
            Self::InvalidCombo => f.write_str("INVALID_COMBO"),
            Self::Armed => f.write_str("ARMED"),
            Self::NotInConfig => f.write_str("NOT_IN_CONFIG"),
            Self::FlashFail => f.write_str("FLASH_FAIL"),
            Self::Other(c) => write!(f, "code {c}"),
        }
    }
}

/// Parameter value types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamType {
    Bool,
    U8,
    I16,
    U16,
    Rgb,
    Other(u8),
}

impl ParamType {
    pub fn from_u8(t: u8) -> Self {
        match t {
            0 => Self::Bool,
            1 => Self::U8,
            2 => Self::I16,
            3 => Self::U16,
            4 => Self::Rgb,
            o => Self::Other(o),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub proto_major: u8,
    pub proto_minor: u8,
    pub param_count: u16,
    pub features: u32,
    /// 0 normal, 1 watchdog.
    pub reset_reason: u8,
    pub fw_version: String,
    pub board: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDesc {
    pub id: u16,
    pub ty: ParamType,
    pub min: i32,
    pub max: i32,
    pub default: i32,
    pub name: String,
}

/// Link state reported in STATUS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    None,
    Ok,
    Failsafe,
    Other(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub uptime_ms: u32,
    pub link: LinkState,
    /// Raw flags byte; see the accessor methods.
    pub flags: u8,
    pub turn: i8,
    pub ch: [u16; 16],
    pub steer_us: u16,
    pub throttle_us: u16,
    pub gimbal_us: [u16; 2],
    pub loop_max_us: u16,
    pub rx_crc_errors: u16,
    /// SBUS receive counters; firmware 0.2.2 and later append them.
    pub sbus: Option<SbusDiag>,
    /// Receiver protocol, battery and board temperature; firmware 0.3.0 and later append them.
    pub rx: Option<RxInfo>,
}

/// Receiver protocol currently being decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RxProto {
    /// No valid frames recently (searching in automatic mode).
    None,
    Sbus,
    Ibus,
    Other(u8),
}

/// Receiver and sensor readings from STATUS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RxInfo {
    pub proto: RxProto,
    /// Battery voltage in millivolts; `None` when measurement is off.
    pub batt_mv: Option<u16>,
    /// Board temperature in tenths of a degree Celsius.
    pub temp_dc: i16,
}

/// SBUS receive counters since boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SbusDiag {
    /// Bytes read without a UART error.
    pub bytes: u32,
    /// Bytes dropped for a parity, framing, break or overrun error.
    pub errors: u32,
    /// Valid SBUS frames parsed.
    pub frames: u32,
}

impl Status {
    pub fn armed(&self) -> bool {
        self.flags & 1 != 0
    }
    pub fn config_mode(&self) -> bool {
        self.flags & 2 != 0
    }
    pub fn headlights(&self) -> bool {
        self.flags & 4 != 0
    }
    pub fn braking(&self) -> bool {
        self.flags & 8 != 0
    }
    pub fn defaults_loaded(&self) -> bool {
        self.flags & 16 != 0
    }
    pub fn unsaved_changes(&self) -> bool {
        self.flags & 32 != 0
    }
}

/// Device to host messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Response {
    DeviceInfo(DeviceInfo),
    Status(Status),
    ParamDesc(ParamDesc),
    ParamValue { id: u16, value: i32 },
    Ack,
    Nack(NackCode),
}

struct Rd<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i + n)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(self.u32()? as i32)
    }
    fn str(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

impl Response {
    /// Decode a frame from the device; `None` if the type is unknown or the
    /// payload is shorter than the known layout.
    ///
    /// Forward compatibility: within a major version, messages only grow by
    /// appending fields. So a payload longer than the known layout is accepted
    /// and the tail is ignored; a shorter one is rejected. (The device, in the
    /// other direction, still requires exact lengths.)
    pub fn decode(f: &Frame) -> Option<Response> {
        let mut r = Rd { b: &f.payload, i: 0 };
        let resp = match f.ty {
            T_DEVICE_INFO => Response::DeviceInfo(DeviceInfo {
                proto_major: r.u8()?,
                proto_minor: r.u8()?,
                param_count: r.u16()?,
                features: r.u32()?,
                reset_reason: r.u8()?,
                fw_version: r.str()?,
                board: r.str()?,
            }),
            T_STATUS => {
                if f.payload.len() < STATUS_LEN {
                    return None;
                }
                let uptime_ms = r.u32()?;
                let link = match r.u8()? {
                    0 => LinkState::None,
                    1 => LinkState::Ok,
                    2 => LinkState::Failsafe,
                    o => LinkState::Other(o),
                };
                let flags = r.u8()?;
                let turn = r.u8()? as i8;
                let mut ch = [0u16; 16];
                for c in ch.iter_mut() {
                    *c = r.u16()?;
                }
                Response::Status(Status {
                    uptime_ms,
                    link,
                    flags,
                    turn,
                    ch,
                    steer_us: r.u16()?,
                    throttle_us: r.u16()?,
                    gimbal_us: [r.u16()?, r.u16()?],
                    loop_max_us: r.u16()?,
                    rx_crc_errors: r.u16()?,
                    sbus: (|| Some(SbusDiag { bytes: r.u32()?, errors: r.u32()?, frames: r.u32()? }))(),
                    rx: (|| {
                        let proto = match r.u8()? {
                            0 => RxProto::None,
                            1 => RxProto::Sbus,
                            2 => RxProto::Ibus,
                            o => RxProto::Other(o),
                        };
                        let mv = r.u16()?;
                        Some(RxInfo { proto, batt_mv: (mv != 0).then_some(mv), temp_dc: r.u16()? as i16 })
                    })(),
                })
            }
            T_PARAM_DESC => Response::ParamDesc(ParamDesc {
                id: r.u16()?,
                ty: ParamType::from_u8(r.u8()?),
                min: r.i32()?,
                max: r.i32()?,
                default: r.i32()?,
                name: r.str()?,
            }),
            T_PARAM_VALUE => Response::ParamValue { id: r.u16()?, value: r.i32()? },
            T_ACK => Response::Ack,
            T_NACK => Response::Nack(NackCode::from_u8(r.u8()?)),
            _ => return None,
        };
        Some(resp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fr(ty: u8, payload: Vec<u8>) -> Frame {
        Frame { ty, seq: 0, payload }
    }

    #[test]
    fn request_layouts() {
        assert_eq!(Request::Hello.encode(), (0x01, vec![]));
        assert_eq!(Request::ParamDescGet(0x0102).encode(), (0x10, vec![2, 1]));
        assert_eq!(Request::ParamGet(75).encode(), (0x11, vec![75, 0]));
        assert_eq!(
            Request::ParamSet(0x0102, -2).encode(),
            (0x12, vec![2, 1, 0xFE, 0xFF, 0xFF, 0xFF])
        );
        assert_eq!(Request::Save.encode(), (0x13, vec![]));
        assert_eq!(Request::ResetDefaults.encode(), (0x14, vec![]));
        assert_eq!(Request::TelemetryRate(50).encode(), (0x15, vec![50]));
        assert_eq!(Request::ConfigEnter.encode(), (0x16, vec![]));
        assert_eq!(Request::ConfigExit.encode(), (0x17, vec![]));
        assert_eq!(Request::Ping.encode(), (0x18, vec![]));
        assert_eq!(Request::Reboot.encode(), (0x20, vec![]));
        assert_eq!(Request::RebootBootsel.encode(), (0x21, vec![]));
    }

    #[test]
    fn request_decode_inverts_encode() {
        let all = [
            Request::Hello,
            Request::ParamDescGet(0x0102),
            Request::ParamGet(75),
            Request::ParamSet(0x0102, -2),
            Request::ParamSet(7, i32::MAX),
            Request::Save,
            Request::ResetDefaults,
            Request::TelemetryRate(50),
            Request::ConfigEnter,
            Request::ConfigExit,
            Request::Ping,
            Request::Reboot,
            Request::RebootBootsel,
        ];
        for r in all {
            let (ty, p) = r.encode();
            assert_eq!(Request::decode(ty, &p), Some(r));
            // the device requires exact lengths
            let mut longer = p.clone();
            longer.push(0);
            assert_eq!(Request::decode(ty, &longer), None, "{r:?} + 1 byte");
            if !p.is_empty() {
                assert_eq!(Request::decode(ty, &p[..p.len() - 1]), None, "{r:?} - 1 byte");
            }
        }
        assert_eq!(Request::decode(0x55, &[]), None);
        assert_eq!(Request::decode(T_ACK, &[]), None);
    }

    #[test]
    fn status_sbus_diag_is_optional() {
        let mut p = vec![0u8; STATUS_LEN];
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p.clone())) else {
            panic!("not status")
        };
        assert_eq!(s.sbus, None);
        for v in [0x0102_0304u32, 77, 9] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p.clone())) else {
            panic!("not status")
        };
        assert_eq!(s.sbus, Some(SbusDiag { bytes: 0x0102_0304, errors: 77, frames: 9 }));
        // a truncated diagnostic block is ignored, the rest still decodes
        p.truncate(STATUS_LEN + 5);
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p)) else {
            panic!("not status")
        };
        assert_eq!(s.sbus, None);
    }

    #[test]
    fn status_rx_info_is_optional() {
        let mut p = vec![0u8; STATUS_LEN + 12];
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p.clone())) else {
            panic!("not status")
        };
        assert_eq!(s.rx, None);
        p.push(2);
        p.extend_from_slice(&7420u16.to_le_bytes());
        p.extend_from_slice(&(-15i16).to_le_bytes());
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p.clone())) else {
            panic!("not status")
        };
        assert_eq!(s.rx, Some(RxInfo { proto: RxProto::Ibus, batt_mv: Some(7420), temp_dc: -15 }));
        let n = p.len();
        p[n - 5] = 0;
        p[n - 4] = 0;
        p[n - 3] = 0;
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p)) else {
            panic!("not status")
        };
        assert_eq!(s.rx, Some(RxInfo { proto: RxProto::None, batt_mv: None, temp_dc: -15 }));
    }

    #[test]
    fn status_decodes_51_bytes() {
        let mut p = Vec::new();
        p.extend_from_slice(&123456u32.to_le_bytes());
        p.push(1); // link ok
        p.push(0b100011); // armed, config, unsaved
        p.push(0xFF); // turn -1
        for c in 0..16u16 {
            p.extend_from_slice(&(1000 + c).to_le_bytes());
        }
        for v in [1500u16, 1600, 1700, 1800, 321, 7] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(p.len(), STATUS_LEN);
        let Some(Response::Status(s)) = Response::decode(&fr(T_STATUS, p.clone())) else {
            panic!("not status")
        };
        assert_eq!(s.uptime_ms, 123456);
        assert_eq!(s.link, LinkState::Ok);
        assert!(s.armed() && s.config_mode() && s.unsaved_changes());
        assert!(!s.headlights() && !s.braking() && !s.defaults_loaded());
        assert_eq!(s.turn, -1);
        assert_eq!(s.ch[0], 1000);
        assert_eq!(s.ch[15], 1015);
        assert_eq!((s.steer_us, s.throttle_us), (1500, 1600));
        assert_eq!(s.gimbal_us, [1700, 1800]);
        assert_eq!((s.loop_max_us, s.rx_crc_errors), (321, 7));
        p.pop();
        assert!(Response::decode(&fr(T_STATUS, p)).is_none());
    }

    #[test]
    fn device_info_strings() {
        let mut p = vec![1, 0, 75, 0, 0, 0, 0, 0, 1];
        p.push(5);
        p.extend_from_slice(b"0.2.0");
        p.push(4);
        p.extend_from_slice(b"pico");
        let Some(Response::DeviceInfo(d)) = Response::decode(&fr(T_DEVICE_INFO, p)) else {
            panic!()
        };
        assert_eq!((d.proto_major, d.proto_minor, d.param_count), (1, 0, 75));
        assert_eq!((d.features, d.reset_reason), (0, 1));
        assert_eq!(d.fw_version, "0.2.0");
        assert_eq!(d.board, "pico");
        // truncated string
        assert!(Response::decode(&fr(T_DEVICE_INFO, vec![1, 0, 75, 0, 0, 0, 0, 0, 0, 9, b'x'])).is_none());
    }

    #[test]
    fn param_desc_and_value() {
        let mut p = vec![10, 0, 2];
        for v in [-500i32, 500, 0] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        p.push(10);
        p.extend_from_slice(b"steer.trim");
        let Some(Response::ParamDesc(d)) = Response::decode(&fr(T_PARAM_DESC, p)) else {
            panic!()
        };
        assert_eq!(d.id, 10);
        assert_eq!(d.ty, ParamType::I16);
        assert_eq!((d.min, d.max, d.default), (-500, 500, 0));
        assert_eq!(d.name, "steer.trim");

        let mut v = vec![10, 0];
        v.extend_from_slice(&(-7i32).to_le_bytes());
        assert_eq!(
            Response::decode(&fr(T_PARAM_VALUE, v)),
            Some(Response::ParamValue { id: 10, value: -7 })
        );
    }

    fn status_payload() -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&42u32.to_le_bytes());
        p.extend_from_slice(&[2, 0b10000, 1]);
        for c in 0..16u16 {
            p.extend_from_slice(&(1100 + c).to_le_bytes());
        }
        for v in [1400u16, 1500, 1501, 1502, 99, 3] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        p
    }

    #[test]
    fn status_with_appended_fields_decodes_known_prefix() {
        let base = status_payload();
        let Some(Response::Status(want)) = Response::decode(&fr(T_STATUS, base.clone())) else {
            panic!("base status")
        };
        let mut p = base;
        p.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(p.len(), 55);
        let Some(Response::Status(got)) = Response::decode(&fr(T_STATUS, p)) else {
            panic!("55-byte status rejected")
        };
        assert_eq!(got, want);
        assert_eq!(got.link, LinkState::Failsafe);
        assert!(got.defaults_loaded());
        assert_eq!(got.ch[15], 1115);
        assert_eq!(got.rx_crc_errors, 3);
    }

    #[test]
    fn status_shorter_than_known_is_rejected() {
        let mut p = status_payload();
        p.pop();
        assert_eq!(p.len(), 50);
        assert!(Response::decode(&fr(T_STATUS, p)).is_none());
    }

    #[test]
    fn device_info_param_desc_value_accept_trailing_bytes() {
        let mut p = vec![1, 3, 75, 0, 0, 0, 0, 0, 0];
        p.push(5);
        p.extend_from_slice(b"0.3.0");
        p.push(4);
        p.extend_from_slice(b"pico");
        p.extend_from_slice(&[7, 7, 7]);
        let Some(Response::DeviceInfo(d)) = Response::decode(&fr(T_DEVICE_INFO, p)) else {
            panic!("device info with tail rejected")
        };
        assert_eq!((d.proto_major, d.proto_minor, d.param_count), (1, 3, 75));
        assert_eq!((d.fw_version.as_str(), d.board.as_str()), ("0.3.0", "pico"));

        let mut p = vec![24, 0, 1];
        for v in [0i32, 100, 100] {
            p.extend_from_slice(&v.to_le_bytes());
        }
        p.push(11);
        p.extend_from_slice(b"thr.fwd_pct");
        p.extend_from_slice(&[1, 2]);
        let Some(Response::ParamDesc(d)) = Response::decode(&fr(T_PARAM_DESC, p)) else {
            panic!("param desc with tail rejected")
        };
        assert_eq!((d.id, d.ty, d.max, d.name.as_str()), (24, ParamType::U8, 100, "thr.fwd_pct"));

        let mut v = vec![24, 0];
        v.extend_from_slice(&50i32.to_le_bytes());
        v.push(0xFF);
        assert_eq!(
            Response::decode(&fr(T_PARAM_VALUE, v)),
            Some(Response::ParamValue { id: 24, value: 50 })
        );
    }

    #[test]
    fn nack_codes() {
        let names = [
            (1, NackCode::UnknownMsg),
            (2, NackCode::BadLen),
            (3, NackCode::BadId),
            (4, NackCode::OutOfRange),
            (5, NackCode::InvalidCombo),
            (6, NackCode::Armed),
            (7, NackCode::NotInConfig),
            (8, NackCode::FlashFail),
        ];
        for (c, n) in names {
            assert_eq!(Response::decode(&fr(T_NACK, vec![c])), Some(Response::Nack(n)));
            assert_eq!(n.as_u8(), c);
        }
        assert_eq!(NackCode::from_u8(99), NackCode::Other(99));
        assert_eq!(Response::decode(&fr(T_ACK, vec![])), Some(Response::Ack));
        // longer than known: a later minor version appended fields
        assert_eq!(Response::decode(&fr(T_ACK, vec![1])), Some(Response::Ack));
        assert_eq!(Response::decode(&fr(T_NACK, vec![6, 0xAA])), Some(Response::Nack(NackCode::Armed)));
        assert!(Response::decode(&fr(T_NACK, vec![])).is_none());
        assert!(Response::decode(&fr(0x55, vec![])).is_none());
    }
}
