//! Bağlantı yöneticisi testleri: picolink `FakeDevice` üzerinde, gerçek iş parçacığıyla.
//! Bekleyişler durum akışını / olay kanalını zaman aşımıyla yoklar; uzun uyku yok.

use pico_rc_app::conn::{
    Command, ConnState, Connected, DeviceSource, Event, FlashFail, Manager, ManagerHandle, Page,
};
use pico_rc_app::model::text::nack_text;
use picolink::fake::FakeDevice;
use picolink::{
    FlashEnv, FlashStep, Link, LinkState, NackCode, ParamDesc, ParamType, Request, Status,
    Transport,
};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PORT: &str = "/dev/fake-pico";

fn desc(id: u16, ty: ParamType, min: i32, max: i32, def: i32, name: &str) -> ParamDesc {
    ParamDesc {
        id,
        ty,
        min,
        max,
        default: def,
        name: name.into(),
    }
}

fn device() -> FakeDevice {
    FakeDevice::new(vec![
        (desc(10, ParamType::U16, 500, 2500, 1000, "steer.min"), 1000),
        (desc(11, ParamType::U16, 500, 2500, 2000, "steer.max"), 2000),
        (desc(20, ParamType::I16, -500, 500, 0, "steer.trim"), 0),
        (desc(30, ParamType::Bool, 0, 1, 1, "led.on"), 1),
        (desc(40, ParamType::Rgb, 0, 0xFF_FFFF, 0, "led.color"), 0xFF8000),
    ])
}

/// Yazımları sayan taşıyıcı: `trip` N'e kurulursa N'inci yazımda kablo çekilir.
struct Tripping {
    inner: Box<dyn Transport>,
    dev: FakeDevice,
    trip: Arc<AtomicI32>,
}

impl Transport for Tripping {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        if self.trip.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.dev.disconnect();
        }
        self.inner.write_all(data)
    }
    fn try_clone_box(&self) -> io::Result<Box<dyn Transport>> {
        Ok(Box::new(Tripping {
            inner: self.inner.try_clone_box()?,
            dev: self.dev.clone(),
            trip: self.trip.clone(),
        }))
    }
}

struct FakeSource {
    dev: FakeDevice,
    present: Arc<AtomicBool>,
    trip: Arc<AtomicI32>,
}

impl DeviceSource for FakeSource {
    fn find(&mut self) -> Option<String> {
        self.present.load(Ordering::SeqCst).then(|| PORT.to_string())
    }
    fn open(&mut self, _port: &str) -> picolink::Result<Arc<Link>> {
        let t = Tripping {
            inner: self.dev.transport(),
            dev: self.dev.clone(),
            trip: self.trip.clone(),
        };
        Ok(Arc::new(Link::with_transport(Box::new(t))?))
    }
}

struct H {
    dev: FakeDevice,
    present: Arc<AtomicBool>,
    trip: Arc<AtomicI32>,
    h: Option<ManagerHandle>,
}

impl H {
    fn new(dev: FakeDevice) -> (FakeSource, H) {
        let present = Arc::new(AtomicBool::new(true));
        let trip = Arc::new(AtomicI32::new(0));
        let src = FakeSource {
            dev: dev.clone(),
            present: present.clone(),
            trip: trip.clone(),
        };
        (
            src,
            H {
                dev,
                present,
                trip,
                h: None,
            },
        )
    }

    fn start() -> H {
        let (src, mut h) = H::new(device());
        h.h = Some(Manager::start(src));
        h
    }

    fn handle(&self) -> &ManagerHandle {
        self.h.as_ref().unwrap()
    }

    fn send(&self, c: Command) {
        self.handle().send(c);
    }

    fn wait_state(&self, what: &str, pred: impl Fn(&ConnState) -> bool) -> ConnState {
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            let s = self.handle().state.value();
            if pred(&s) {
                return s;
            }
            assert!(Instant::now() < end, "{what} beklenirken zaman aşımı: {s:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn connected_where(&self, what: &str, pred: impl Fn(&Connected) -> bool) -> Connected {
        match self.wait_state(what, |s| matches!(s, ConnState::Connected(c) if pred(c))) {
            ConnState::Connected(c) => c,
            _ => unreachable!(),
        }
    }

    fn connected(&self) -> Connected {
        self.connected_where("Connected", |_| true)
    }

    /// `pred` tutana kadar gelen bütün olaylar (sonuncusu tutan).
    fn events_until(&self, what: &str, pred: impl Fn(&Event) -> bool) -> Vec<Event> {
        let end = Instant::now() + Duration::from_secs(3);
        let mut seen = Vec::new();
        loop {
            if let Some(e) = self.handle().events.try_receive().get_or_null() {
                let hit = pred(&e);
                seen.push(e);
                if hit {
                    return seen;
                }
                continue;
            }
            assert!(
                Instant::now() < end,
                "{what} olayı beklenirken zaman aşımı; gelenler: {seen:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Kısa süre içinde gelen olaylar.
    fn events_for(&self, d: Duration) -> Vec<Event> {
        let end = Instant::now() + d;
        let mut seen = Vec::new();
        while Instant::now() < end {
            match self.handle().events.try_receive().get_or_null() {
                Some(e) => seen.push(e),
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        seen
    }

    fn wait_dev(&self, what: &str, pred: impl Fn(&FakeDevice) -> bool) {
        let end = Instant::now() + Duration::from_secs(3);
        while !pred(&self.dev) {
            assert!(
                Instant::now() < end,
                "{what} beklenirken zaman aşımı; istekler: {:?}",
                self.dev.requests()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn value(&self, id: u16) -> i32 {
        self.dev.values()[&id]
    }

    /// Ping'ler hariç istekler.
    fn requests(&self) -> Vec<Request> {
        self.dev
            .requests()
            .into_iter()
            .filter(|r| *r != Request::Ping)
            .collect()
    }

    /// Kart "unsaved" bayrağını taşıyan (ya da taşımayan) bir STATUS gönderir ve
    /// yöneticinin onu işlediğini bekler.
    fn status(&self, unsaved: bool) {
        let s = status(if unsaved { 32 } else { 0 });
        self.dev.send_status(&s);
        let end = Instant::now() + Duration::from_secs(3);
        while self.handle().status.value() != Some(s.clone()) {
            assert!(Instant::now() < end, "STATUS yayınlanmadı");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn status(flags: u8) -> Status {
    Status {
        uptime_ms: 1234,
        link: LinkState::Ok,
        flags,
        turn: 0,
        ch: [992; 16],
        steer_us: 1500,
        throttle_us: 1500,
        gimbal_us: [1500, 1500],
        loop_max_us: 40,
        rx_crc_errors: 0,
        sbus: None,
        rx: None,
    }
}

/// Kartın değerini yöneticiden bağımsız, ayrı bir bağlantıyla değiştirir (ör. picoctl).
fn set_from_outside(dev: &FakeDevice, id: u16, v: i32) {
    let l = Link::with_transport(dev.transport()).unwrap();
    let t = Duration::from_millis(500);
    l.request_ok(Request::ConfigEnter, t).unwrap();
    l.request_ok(Request::ParamSet(id, v), t).unwrap();
    l.request_ok(Request::ConfigExit, t).unwrap();
}

#[test]
fn baglaninca_parametreleri_okur() {
    let h = H::start();
    let c = h.connected();
    assert_eq!(c.card.descs.len(), 5);
    assert_eq!(c.card.values.len(), 5);
    assert_eq!(c.card.values[&40], 0xFF8000);
    assert_eq!(c.port, PORT);
    assert_eq!(c.others, 0);
    assert_eq!(c.info.fw_version, "0.2.1");
    assert!(!c.in_config);
    assert_eq!(c.saved, c.card.values);
    // Bağlanınca kendiliğinden ayar gönderilmez, ayar moduna girilmez.
    let reqs = h.requests();
    assert!(!reqs.iter().any(|r| matches!(
        r,
        Request::ConfigEnter | Request::ParamSet(..) | Request::Save
    )));
    // Başlangıç sayfası Durum: TELEMETRY_RATE(20).
    h.wait_dev("TelemetryRate", |d| {
        d.requests().contains(&Request::TelemetryRate(20))
    });
}

#[test]
fn ilk_status_unsaved_degilse_kayitli_degerler_bilinir() {
    let h = H::start();
    assert!(!h.connected().saved_known, "STATUS gelmeden bilinmez");
    h.status(false);
    assert!(h.connected().saved_known);
}

#[test]
fn uyumsuz_protokol_incompatible() {
    let (src, mut h) = H::new(device());
    h.dev.set_proto_major(2);
    h.h = Some(Manager::start(src));
    let s = h.wait_state("Incompatible", |s| {
        matches!(s, ConnState::Incompatible { .. })
    });
    let ConnState::Incompatible { port, reason } = s else {
        unreachable!()
    };
    assert_eq!(port, PORT);
    assert!(reason.contains("protokol"), "{reason}");
}

#[test]
fn kablo_cekilince_kart_bulunamadi() {
    let h = H::start();
    h.connected();
    h.status(false);
    h.present.store(false, Ordering::SeqCst);
    h.dev.disconnect();
    let t0 = Instant::now();
    h.wait_state("NotFound", |s| *s == ConnState::NotFound);
    assert!(t0.elapsed() < Duration::from_secs(2));
    assert_eq!(h.handle().status.value(), None);

    // Kart takılı değilken değeri başka yoldan değişir; tekrar takınca yeniden okunur.
    set_from_outside(&h.dev, 20, 77);
    h.present.store(true, Ordering::SeqCst);
    let c = h.connected_where("yeniden okunmuş değer", |c| c.card.values.get(&20) == Some(&77));
    assert!(!c.in_config);
}

#[test]
fn set_ayar_moduna_girer_ve_gonderir() {
    let h = H::start();
    h.connected();
    h.send(Command::Set { id: 20, value: 50 });
    h.wait_dev("değer 50", |d| d.values()[&20] == 50);
    let reqs = h.requests();
    assert_eq!(
        reqs[reqs.len() - 2..],
        [Request::ConfigEnter, Request::ParamSet(20, 50)]
    );
    let c = h.connected_where("in_config ve değer", |c| {
        c.in_config && c.card.values[&20] == 50
    });
    assert_eq!(c.saved[&20], 0, "kayıtlı değer değişmez");
    assert!(h.dev.config_mode());
}

/// Kabul edilen her gönderim için istenen ve kartın bildirdiği değer olay olarak gelir.
#[test]
fn set_onayi_olay_olarak_gelir() {
    let h = H::start();
    h.connected();
    h.send(Command::Set { id: 20, value: 50 });
    let ev = h.events_until("SetApplied", |e| matches!(e, Event::SetApplied { .. }));
    assert_eq!(
        ev.last().unwrap(),
        &Event::SetApplied {
            id: 20,
            requested: 50,
            value: 50
        }
    );
}

#[test]
fn config_enter_armed_degeri_geri_alir() {
    let h = H::start();
    h.connected();
    h.dev.set_armed(true);
    h.send(Command::Set { id: 20, value: 50 });
    let ev = h.events_until("SetRejected", |e| matches!(e, Event::SetRejected { .. }));
    let armed = nack_text(NackCode::Armed);
    assert!(ev.contains(&Event::ConfigDenied(armed.clone())), "{ev:?}");
    assert_eq!(
        ev.last().unwrap(),
        &Event::SetRejected {
            id: 20,
            old: 0,
            reason: armed
        }
    );
    assert_eq!(h.value(20), 0);
    assert!(!h.requests().iter().any(|r| matches!(r, Request::ParamSet(..))));
    let c = h.connected();
    assert_eq!(c.card.values[&20], 0);
    assert!(!c.in_config);
}

#[test]
fn reddedilen_set_eski_degerde_kalir() {
    let h = H::start();
    h.connected();
    h.send(Command::Set { id: 20, value: 900 }); // aralık -500..500
    let ev = h.events_until("SetRejected", |e| matches!(e, Event::SetRejected { .. }));
    assert_eq!(
        ev.last().unwrap(),
        &Event::SetRejected {
            id: 20,
            old: 0,
            reason: nack_text(NackCode::OutOfRange)
        }
    );
    assert_eq!(h.connected().card.values[&20], 0);
}

#[test]
fn not_in_config_yeniden_girer() {
    let h = H::start();
    h.connected();
    h.send(Command::Set { id: 20, value: 10 });
    h.wait_dev("değer 10", |d| d.values()[&20] == 10);
    // Kart ayar modundan kendiliğinden çıktı (ör. 3 sn zaman aşımı).
    let l = Link::with_transport(h.dev.transport()).unwrap();
    l.request_ok(Request::ConfigExit, Duration::from_millis(500))
        .unwrap();
    assert!(!h.dev.config_mode());
    h.send(Command::Set { id: 20, value: 20 });
    h.wait_dev("değer 20", |d| d.values()[&20] == 20);
    let reqs = h.requests();
    assert_eq!(
        reqs[reqs.len() - 3..],
        [
            Request::ParamSet(20, 20),
            Request::ConfigEnter,
            Request::ParamSet(20, 20)
        ]
    );
}

#[test]
fn seyreltme_son_deger_kazanir() {
    let h = H::start();
    h.connected();
    let t0 = Instant::now();
    for i in 1..=10 {
        h.send(Command::Set { id: 20, value: i * 10 });
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(t0.elapsed() < Duration::from_millis(100));
    h.wait_dev("son değer 100", |d| d.values()[&20] == 100);
    let sets = h
        .requests()
        .into_iter()
        .filter(|r| matches!(r, Request::ParamSet(20, _)))
        .count();
    assert!(sets <= 2, "{sets} ParamSet gönderildi");
    h.connected_where("son değer yayınlandı", |c| c.card.values[&20] == 100);
}

#[test]
fn save_kaydeder() {
    let h = H::start();
    h.connected();
    h.send(Command::Set { id: 20, value: 30 });
    h.send(Command::Save);
    h.events_until("Saved", |e| *e == Event::Saved);
    assert!(!h.dev.unsaved());
    assert_eq!(h.value(20), 30);
    let c = h.connected();
    assert!(c.saved_known);
    assert_eq!(c.saved[&20], 30);
}

#[test]
fn discard_kayitli_degerleri_gonderir() {
    let h = H::start();
    h.connected();
    h.status(false);
    assert!(h.connected().saved_known);
    h.send(Command::Set { id: 20, value: 50 });
    h.send(Command::Set { id: 10, value: 800 });
    h.wait_dev("değerler", |d| {
        d.values()[&20] == 50 && d.values()[&10] == 800
    });
    h.send(Command::Discard);
    h.wait_dev("kayıtlı değerlere dönüş ve çıkış", |d| {
        d.values()[&20] == 0 && d.values()[&10] == 1000 && !d.config_mode()
    });
    assert_eq!(h.requests().last(), Some(&Request::ConfigExit));
    let c = h.connected_where("in_config kapalı", |c| !c.in_config);
    assert_eq!(c.card.values[&20], 0);
    assert_eq!(c.card.values[&10], 1000);
    assert!(!h.requests().contains(&Request::Reboot));
}

#[test]
fn unsaved_baglantida_revert_yeniden_baslatir() {
    let h = H::start();
    h.connected();
    h.status(true);
    assert!(!h.connected().saved_known);
    h.send(Command::Revert);
    h.wait_dev("Reboot", |d| d.requests().contains(&Request::Reboot));
    // Kart dönünce değerler yeniden okunur (ikinci HELLO).
    h.wait_dev("ikinci HELLO", |d| {
        d.requests().iter().filter(|r| **r == Request::Hello).count() >= 2
    });
    h.connected();
}

#[test]
fn profil_uygular_ve_kaydeder() {
    let h = H::start();
    h.connected();
    h.send(Command::ApplyProfile(vec![(11, 2400), (10, 600), (20, 15)]));
    let ev = h.events_until("ProfileResult", |e| matches!(e, Event::ProfileResult { .. }));
    assert_eq!(
        ev.last().unwrap(),
        &Event::ProfileResult {
            applied: 3,
            rejected: vec![],
            saved: true
        }
    );
    assert!(h.requests().contains(&Request::Save));
    assert!(!h.dev.unsaved());
    assert_eq!((h.value(10), h.value(11), h.value(20)), (600, 2400, 15));
    let c = h.connected();
    assert!(c.saved_known);
    assert_eq!(c.saved, c.card.values);
}

#[test]
fn profil_ret_varsa_kaydetmez() {
    let h = H::start();
    h.connected();
    h.send(Command::ApplyProfile(vec![(20, 900), (30, 0)]));
    let ev = h.events_until("ProfileResult", |e| matches!(e, Event::ProfileResult { .. }));
    assert_eq!(
        ev.last().unwrap(),
        &Event::ProfileResult {
            applied: 1,
            rejected: vec![(20, nack_text(NackCode::OutOfRange))],
            saved: false
        }
    );
    assert!(!h.requests().contains(&Request::Save));
    assert_eq!(h.value(30), 0);
}

#[test]
fn profil_uygularken_kopma_hata_doner() {
    let h = H::start();
    h.connected();
    // 1: CONFIG_ENTER, 2: ilk PARAM_SET, 3: ikinci PARAM_SET'te kablo çekilir.
    h.trip.store(3, Ordering::SeqCst);
    h.send(Command::ApplyProfile(vec![
        (20, 10),
        (10, 900),
        (11, 2100),
        (30, 0),
    ]));
    let mut ev = h.events_until("Info", |e| matches!(e, Event::Info(_)));
    assert_eq!(
        ev.last().unwrap(),
        &Event::Info("Bağlantı koptu: profil yarım kaldı, kaydedilmedi".into())
    );
    ev.extend(h.events_for(Duration::from_millis(200)));
    assert!(
        !ev.iter().any(|e| matches!(e, Event::ProfileResult { .. })),
        "{ev:?}"
    );
    assert!(!h.requests().contains(&Request::Save));
}

#[test]
fn durum_sayfasi_20hz() {
    let h = H::start();
    h.connected();
    h.send(Command::TelemetryFor(Page::Settings));
    h.wait_dev("TelemetryRate(10)", |d| {
        d.requests().last() == Some(&Request::TelemetryRate(10))
    });
    h.send(Command::TelemetryFor(Page::Status));
    h.wait_dev("TelemetryRate(20)", |d| {
        d.requests().last() == Some(&Request::TelemetryRate(20))
    });
    // Yeniden bağlanınca son sayfanınki tekrar gönderilir.
    h.send(Command::TelemetryFor(Page::Profiles));
    h.wait_dev("TelemetryRate(10)", |d| {
        d.requests().last() == Some(&Request::TelemetryRate(10))
    });
    h.dev.disconnect();
    h.wait_dev("ikinci HELLO", |d| {
        d.requests().iter().filter(|r| **r == Request::Hello).count() >= 2
    });
    h.connected();
    let reqs = h.requests();
    let hello = reqs.iter().rposition(|r| *r == Request::Hello).unwrap();
    assert!(reqs[hello..].contains(&Request::TelemetryRate(10)), "{reqs:?}");
}

#[test]
fn quit_config_exit_gonderir() {
    let mut h = H::start();
    h.connected();
    h.send(Command::Set { id: 20, value: 40 });
    h.wait_dev("değer 40", |d| d.values()[&20] == 40);
    drop(h.h.take());
    assert_eq!(h.dev.requests().last(), Some(&Request::ConfigExit));
    assert!(!h.dev.config_mode());
}

fn temp_uf2() -> PathBuf {
    temp_uf2_named("fw")
}

fn temp_uf2_named(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "pico-rc-app-manager-{}-{name}.uf2",
        std::process::id()
    ));
    let mut b = vec![0u8; 512];
    b[0..4].copy_from_slice(&0x0A32_4655u32.to_le_bytes());
    b[4..8].copy_from_slice(&0x9E5D_5157u32.to_le_bytes());
    b[8..12].copy_from_slice(&0x0000_2000u32.to_le_bytes());
    b[28..32].copy_from_slice(&0xE48B_FF59u32.to_le_bytes());
    b[508..512].copy_from_slice(&0x0AB1_6F30u32.to_le_bytes());
    std::fs::write(&p, b).unwrap();
    p
}

#[test]
fn flash_adimlari_ve_yeniden_baglanma() {
    let (src, mut h) = H::new(device());
    let d = h.dev.clone();
    let copied = Arc::new(AtomicBool::new(false));
    let c2 = copied.clone();
    let gate = Arc::new(AtomicBool::new(false));
    let g2 = gate.clone();
    let env = FlashEnv {
        find_boot_drive: Box::new(|| Some(PathBuf::from("/mnt/RP2350"))),
        wait_for_boot_drive: Box::new(|_| None),
        find_ports: Box::new(|| vec![PORT.to_string()]),
        open_link: Box::new(move |_| Link::with_transport(d.transport())),
        trigger_1200_baud: Box::new(|_| Ok(())),
        copy_uf2: Box::new(move |_, _| {
            // Test bırakana kadar kopyalama sürer.
            while !g2.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            c2.store(true, Ordering::SeqCst);
            Ok(())
        }),
        sync: Box::new(|| {}),
        sleep: Box::new(|_| {}),
    };
    h.h = Some(Manager::start_with_flash_env(src, env));
    h.connected();
    let uf2 = temp_uf2();
    assert!(!h.handle().is_flashing());
    h.send(Command::Flash(uf2.clone()));
    // Kopyalama sürerken güncelleme sürüyor sayılır (kapanış bunu bekler).
    assert!(h.handle().is_flashing());
    std::thread::sleep(Duration::from_millis(100));
    assert!(h.handle().is_flashing());
    gate.store(true, Ordering::SeqCst);
    let ev = h.events_until("FlashDone", |e| matches!(e, Event::FlashDone(_)));
    assert!(!h.handle().is_flashing());
    let _ = std::fs::remove_file(&uf2);
    assert!(copied.load(Ordering::SeqCst));
    assert_eq!(ev.last().unwrap(), &Event::FlashDone(Ok("0.2.1".into())));
    assert!(ev.contains(&Event::Flash(FlashStep::Checking)), "{ev:?}");
    assert!(ev.contains(&Event::Flash(FlashStep::WaitingForBoard)), "{ev:?}");
    h.connected();
}

/// Arka arkaya iki `Flash`: ilki bitince ikincisi sürerken güncelleme sürüyor sayılır
/// (kapanış ve pencere kapatma sorusu buna bakar).
#[test]
fn iki_flash_ilki_bitince_hala_suruyor() {
    let (src, mut h) = H::new(device());
    let d = h.dev.clone();
    let gate = Arc::new(AtomicBool::new(false));
    let g2 = gate.clone();
    let copies = Arc::new(AtomicI32::new(0));
    let c2 = copies.clone();
    let env = FlashEnv {
        find_boot_drive: Box::new(|| Some(PathBuf::from("/mnt/RP2350"))),
        wait_for_boot_drive: Box::new(|_| None),
        find_ports: Box::new(|| vec![PORT.to_string()]),
        open_link: Box::new(move |_| Link::with_transport(d.transport())),
        trigger_1200_baud: Box::new(|_| Ok(())),
        copy_uf2: Box::new(move |_, _| {
            // İlk kopyalama hemen biter, ikincisi test bırakana kadar sürer.
            if c2.fetch_add(1, Ordering::SeqCst) >= 1 {
                while !g2.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
            Ok(())
        }),
        sync: Box::new(|| {}),
        sleep: Box::new(|_| {}),
    };
    /// Test düşse de kapı açılır: yönetici bırakılırken güncelleme bitsin.
    struct Open(Arc<AtomicBool>);
    impl Drop for Open {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }
    h.h = Some(Manager::start_with_flash_env(src, env));
    let _open = Open(gate.clone());
    h.connected();
    let uf2 = temp_uf2_named("iki");
    h.send(Command::Flash(uf2.clone()));
    h.send(Command::Flash(uf2.clone()));
    h.events_until("ilk FlashDone", |e| matches!(e, Event::FlashDone(_)));
    assert!(
        h.handle().is_flashing(),
        "ikinci güncelleme sürerken bitti sanıldı"
    );
    gate.store(true, Ordering::SeqCst);
    h.events_until("ikinci FlashDone", |e| matches!(e, Event::FlashDone(_)));
    assert!(!h.handle().is_flashing());
    assert_eq!(copies.load(Ordering::SeqCst), 2);
    let _ = std::fs::remove_file(&uf2);
}

/// Yükleme tamam ama kart başka protokol ana sürümüyle döndü: başarısızlık değil, "yüklendi
/// ama uyumsuz" olarak bildirilir.
#[test]
fn flash_sonrasi_protokol_uyumsuz() {
    let (src, mut h) = H::new(device());
    let d = h.dev.clone();
    let d2 = h.dev.clone();
    let env = FlashEnv {
        find_boot_drive: Box::new(|| Some(PathBuf::from("/mnt/RP2350"))),
        wait_for_boot_drive: Box::new(|_| None),
        find_ports: Box::new(|| vec![PORT.to_string()]),
        open_link: Box::new(move |_| Link::with_transport(d.transport())),
        trigger_1200_baud: Box::new(|_| Ok(())),
        copy_uf2: Box::new(move |_, _| {
            // Yeni firmware başka protokol ana sürümü konuşur.
            d2.set_proto_major(2);
            Ok(())
        }),
        sync: Box::new(|| {}),
        sleep: Box::new(|_| {}),
    };
    h.h = Some(Manager::start_with_flash_env(src, env));
    h.connected();
    let uf2 = temp_uf2_named("uyumsuz");
    h.send(Command::Flash(uf2.clone()));
    let ev = h.events_until("FlashDone", |e| matches!(e, Event::FlashDone(_)));
    let _ = std::fs::remove_file(&uf2);
    match ev.last().unwrap() {
        Event::FlashDone(Err(FlashFail::Mismatch(t))) => {
            assert!(
                t.starts_with("Yükleme tamam, kart geri geldi ama protokol uyumsuz"),
                "{t}"
            );
        }
        e => panic!("{e:?}"),
    }
}
