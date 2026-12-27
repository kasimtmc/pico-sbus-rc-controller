//! Link against the in-memory fake device: same frame/CRC path as the real
//! serial port, no hardware needed.
use picolink::fake::FakeDevice;
use picolink::{ConfigSession, Error, Link, LinkState, NackCode, ParamDesc, ParamType, Request, Response, Status};
use std::sync::Arc;
use std::time::{Duration, Instant};

const T: Duration = Duration::from_secs(1);

fn desc(id: u16, ty: ParamType, min: i32, max: i32, default: i32, name: &str) -> ParamDesc {
    ParamDesc { id, ty, min, max, default, name: name.into() }
}

fn table() -> Vec<(ParamDesc, i32)> {
    vec![
        (desc(10, ParamType::I16, -500, 500, 0, "steer.trim"), 0),
        (desc(24, ParamType::U8, 0, 100, 100, "thr.fwd_pct"), 80),
        (desc(40, ParamType::Bool, 0, 1, 1, "light.auto"), 1),
    ]
}

fn link(dev: &FakeDevice) -> Link {
    Link::with_transport(dev.transport()).expect("with_transport")
}

#[test]
fn hello_sahte_cihazla() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    let info = l.hello(T).unwrap();
    assert_eq!(info.fw_version, "0.2.1");
    assert_eq!(info.board, "pico2");
    assert_eq!((info.proto_major, info.proto_minor), (1, 0));
    assert_eq!(info.param_count, 3);
    assert_eq!(info.reset_reason, 0);
    assert_eq!(dev.requests(), vec![Request::Hello]);
}

#[test]
fn param_set_ayar_modu_disinda_reddedilir() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    assert_eq!(l.request(Request::ParamSet(24, 50), T).unwrap(), Response::Nack(NackCode::NotInConfig));
    assert_eq!(dev.values()[&24], 80);
}

#[test]
fn armed_iken_config_enter_reddedilir() {
    let dev = FakeDevice::new(table());
    dev.set_armed(true);
    let l = link(&dev);
    assert_eq!(l.request(Request::ConfigEnter, T).unwrap(), Response::Nack(NackCode::Armed));
    dev.set_armed(false);
    assert_eq!(l.request(Request::ConfigEnter, T).unwrap(), Response::Ack);
}

#[test]
fn status_aboneye_ulasir() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    let rx = l.status_rx();
    let s = Status {
        uptime_ms: 123_456,
        link: LinkState::Ok,
        flags: 0b100011,
        turn: -1,
        ch: core::array::from_fn(|i| 1000 + i as u16),
        steer_us: 1500,
        throttle_us: 1600,
        gimbal_us: [1700, 1800],
        loop_max_us: 321,
        rx_crc_errors: 7,
        sbus: None,
        rx: None,
    };
    dev.send_status(&s);
    assert_eq!(rx.recv_timeout(T).unwrap(), s);
}

#[test]
fn kopunca_istek_disconnected() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    l.hello(T).unwrap();
    dev.disconnect();
    let t0 = Instant::now();
    let r = l.request(Request::Ping, T);
    assert!(matches!(r, Err(Error::Disconnected)), "got {r:?}");
    assert!(t0.elapsed() < T);
}

#[test]
fn ayar_modunda_param_set_kaydet_ve_varsayilanlar() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    let rx = l.request(Request::ConfigEnter, T).unwrap();
    assert_eq!(rx, Response::Ack);
    assert_eq!(l.request(Request::ParamSet(24, 50), T).unwrap(), Response::ParamValue { id: 24, value: 50 });
    assert!(dev.unsaved());
    assert_eq!(l.request(Request::ParamSet(24, 101), T).unwrap(), Response::Nack(NackCode::OutOfRange));
    assert_eq!(l.request(Request::ParamSet(99, 1), T).unwrap(), Response::Nack(NackCode::BadId));
    assert_eq!(l.request(Request::ParamGet(24), T).unwrap(), Response::ParamValue { id: 24, value: 50 });
    assert_eq!(l.request(Request::ParamGet(99), T).unwrap(), Response::Nack(NackCode::BadId));
    assert_eq!(l.request(Request::Save, T).unwrap(), Response::Ack);
    assert!(!dev.unsaved());
    assert_eq!(l.request(Request::ResetDefaults, T).unwrap(), Response::Ack);
    assert!(dev.unsaved());
    assert_eq!(dev.values()[&24], 100);
    assert_eq!(dev.values()[&10], 0);
    assert_eq!(l.request(Request::ConfigExit, T).unwrap(), Response::Ack);
    assert!(!dev.config_mode());
    assert_eq!(l.request(Request::Save, T).unwrap(), Response::Nack(NackCode::NotInConfig));
}

#[test]
fn param_desc_sirayla_ve_digerleri() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    assert_eq!(l.request(Request::ParamDescGet(1), T).unwrap(), Response::ParamDesc(table()[1].0.clone()));
    assert_eq!(l.request(Request::ParamDescGet(3), T).unwrap(), Response::Nack(NackCode::BadId));
    assert_eq!(l.request(Request::Ping, T).unwrap(), Response::Ack);
    assert_eq!(l.request(Request::TelemetryRate(20), T).unwrap(), Response::Ack);
    assert_eq!(l.request(Request::TelemetryRate(51), T).unwrap(), Response::Nack(NackCode::OutOfRange));
    assert_eq!(l.request(Request::Reboot, T).unwrap(), Response::Nack(NackCode::NotInConfig));
    l.request_ok(Request::ConfigEnter, T).unwrap();
    assert_eq!(l.request(Request::Reboot, T).unwrap(), Response::Ack);
    assert_eq!(l.request(Request::RebootBootsel, T).unwrap(), Response::Ack);
}

#[test]
fn proto_major_farkli_ise_hello_reddedilir() {
    let dev = FakeDevice::new(table());
    dev.set_proto_major(2);
    let l = link(&dev);
    assert!(matches!(l.hello(T), Err(Error::ProtoMismatch { device: 2, host: 1 })));
}

#[test]
fn yeni_transport_yeniden_takmak_gibi() {
    let dev = FakeDevice::new(table());
    let l = link(&dev);
    l.request_ok(Request::ConfigEnter, T).unwrap();
    dev.disconnect();
    assert!(!dev.config_mode(), "USB kopunca ayar modu biter");
    drop(l);
    let l2 = link(&dev);
    assert_eq!(l2.hello(T).unwrap().param_count, 3);
}

#[test]
fn fake_device_send_sync_clone() {
    fn assert<T: Send + Sync + Clone>() {}
    assert::<FakeDevice>();
}

fn count(dev: &FakeDevice, r: Request) -> usize {
    dev.requests().iter().filter(|x| **x == r).count()
}

#[test]
fn session_ping_atar() {
    let dev = FakeDevice::new(table());
    let s = ConfigSession::enter(Arc::new(link(&dev))).unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    let reqs = dev.requests();
    let at = reqs.iter().position(|r| *r == Request::ConfigEnter).unwrap();
    let pings = reqs[at..].iter().filter(|r| **r == Request::Ping).count();
    assert!(pings >= 2, "pings: {pings}");
    s.exit().unwrap();
    assert!(!dev.config_mode());
}

#[test]
fn session_drop_config_exit_gonderir() {
    let dev = FakeDevice::new(table());
    let s = ConfigSession::enter(Arc::new(link(&dev))).unwrap();
    assert!(dev.config_mode());
    drop(s);
    assert_eq!(dev.requests().last(), Some(&Request::ConfigExit));
    assert!(!dev.config_mode());
}

#[test]
fn session_armed_iken_acilmaz() {
    let dev = FakeDevice::new(table());
    dev.set_armed(true);
    match ConfigSession::enter(Arc::new(link(&dev))) {
        Err(Error::Nack(NackCode::Armed)) => {}
        other => panic!("expected Nack(Armed), got {:?}", other.map(|_| ())),
    }
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(count(&dev, Request::Ping), 0);
}

#[test]
fn session_kopuk_baglantida_drop_takilmaz() {
    let dev = FakeDevice::new(table());
    let s = ConfigSession::enter(Arc::new(link(&dev))).unwrap();
    dev.disconnect();
    let t0 = Instant::now();
    drop(s);
    assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
}
