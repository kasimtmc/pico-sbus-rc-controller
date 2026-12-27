//! Byte transport under [`crate::Link`]: the real serial port, or the
//! in-memory [`fake::FakeDevice`] used by tests.
use std::io;
use std::time::Duration;

/// A bidirectional byte stream to the controller.
pub trait Transport: Send + 'static {
    /// Read some bytes. Blocks for about 50 ms at most, then fails with
    /// [`io::ErrorKind::TimedOut`]; any other error means the link is gone.
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize>;
    /// Write (and flush) all of `data`.
    fn write_all(&mut self, data: &[u8]) -> io::Result<()>;
    /// A second handle to the same stream (for the reader thread).
    fn try_clone_box(&self) -> io::Result<Box<dyn Transport>>;
}

/// Read timeout used by the serial port and the fake.
pub const READ_TIMEOUT: Duration = Duration::from_millis(50);

impl Transport for Box<dyn serialport::SerialPort> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        io::Read::read(self, buf)
    }

    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        io::Write::write_all(self, data)?;
        io::Write::flush(self)
    }

    fn try_clone_box(&self) -> io::Result<Box<dyn Transport>> {
        let p = self.try_clone().map_err(io::Error::from)?;
        Ok(Box::new(p))
    }
}

/// In-memory imitation of the controller firmware, for tests (this crate's
/// and the desktop app's). Requests are answered synchronously with the same
/// frame encoding and CRC as the real device and with the NACK rules of
/// `src/proto.c`.
pub mod fake {
    use super::{Transport, READ_TIMEOUT};
    use crate::frame::{encode_frame, Frame, FrameDecoder};
    use crate::msg::*;
    use std::collections::{HashMap, VecDeque};
    use std::io;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
    use std::time::Instant;

    const FW_VERSION: &str = "0.2.1";
    const BOARD: &str = "pico2";

    fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
        m.lock().unwrap_or_else(|e| e.into_inner())
    }

    struct Dev {
        params: Vec<ParamDesc>,
        values: HashMap<u16, i32>,
        config_mode: bool,
        armed: bool,
        unsaved: bool,
        proto_major: u8,
        requests: Vec<Request>,
    }

    #[derive(Default)]
    struct ConnState {
        out: VecDeque<u8>,
        dead: bool,
    }

    /// One USB "plug-in": the host side's handles share it.
    #[derive(Default)]
    struct Conn {
        st: Mutex<ConnState>,
        cv: Condvar,
        dec: Mutex<FrameDecoder>,
    }

    impl Conn {
        fn push(&self, bytes: &[u8]) {
            let mut st = lock(&self.st);
            if !st.dead {
                st.out.extend(bytes);
                self.cv.notify_all();
            }
        }
    }

    struct Inner {
        dev: Mutex<Dev>,
        /// Weak: a connection lives as long as its transports do.
        conns: Mutex<Vec<Weak<Conn>>>,
    }

    /// Cloneable handle to a fake controller; clones share the same device.
    #[derive(Clone)]
    pub struct FakeDevice {
        inner: Arc<Inner>,
    }

    impl FakeDevice {
        /// A device with the given parameter table (in PARAM_DESC index
        /// order) and current values. Defaults come from each `ParamDesc`.
        pub fn new(params: Vec<(ParamDesc, i32)>) -> FakeDevice {
            let values = params.iter().map(|(d, v)| (d.id, *v)).collect();
            let params = params.into_iter().map(|(d, _)| d).collect();
            FakeDevice {
                inner: Arc::new(Inner {
                    dev: Mutex::new(Dev {
                        params,
                        values,
                        config_mode: false,
                        armed: false,
                        unsaved: false,
                        proto_major: crate::PROTO_MAJOR,
                        requests: Vec::new(),
                    }),
                    conns: Mutex::new(Vec::new()),
                }),
            }
        }

        /// A new connection to the device, like plugging the cable in. After
        /// [`FakeDevice::disconnect`] a fresh call gives a working one again.
        pub fn transport(&self) -> Box<dyn Transport> {
            let conn = Arc::new(Conn::default());
            let mut conns = lock(&self.inner.conns);
            conns.retain(|w| w.strong_count() > 0);
            conns.push(Arc::downgrade(&conn));
            drop(conns);
            Box::new(FakeTransport { inner: self.inner.clone(), conn })
        }

        /// Send a STATUS frame (seq 0) on every open connection, as given.
        pub fn send_status(&self, s: &Status) {
            let bytes = encode_frame(T_STATUS, 0, &encode_status(s));
            let mut conns = lock(&self.inner.conns);
            conns.retain(|w| w.strong_count() > 0);
            for c in conns.iter().filter_map(Weak::upgrade) {
                c.push(&bytes);
            }
        }

        /// Pull the cable: every open connection fails from now on (reads
        /// give `BrokenPipe`, writes fail) and config mode ends, as in the
        /// firmware when USB goes away.
        pub fn disconnect(&self) {
            for c in lock(&self.inner.conns).drain(..).filter_map(|w| w.upgrade()) {
                let mut st = lock(&c.st);
                st.dead = true;
                st.out.clear();
                c.cv.notify_all();
            }
            lock(&self.inner.dev).config_mode = false;
        }

        /// While armed, CONFIG_ENTER is refused with NACK ARMED.
        pub fn set_armed(&self, armed: bool) {
            lock(&self.inner.dev).armed = armed;
        }

        /// Protocol major version reported in DEVICE_INFO (default 1).
        pub fn set_proto_major(&self, major: u8) {
            lock(&self.inner.dev).proto_major = major;
        }

        /// Every well-formed request received so far, in order.
        pub fn requests(&self) -> Vec<Request> {
            lock(&self.inner.dev).requests.clone()
        }

        /// Current parameter values by id.
        pub fn values(&self) -> HashMap<u16, i32> {
            lock(&self.inner.dev).values.clone()
        }

        /// Whether the device is in config mode.
        pub fn config_mode(&self) -> bool {
            lock(&self.inner.dev).config_mode
        }

        /// Whether there are changes not yet written by SAVE.
        pub fn unsaved(&self) -> bool {
            lock(&self.inner.dev).unsaved
        }
    }

    struct FakeTransport {
        inner: Arc<Inner>,
        conn: Arc<Conn>,
    }

    impl Transport for FakeTransport {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let deadline = Instant::now() + READ_TIMEOUT;
            let mut st = lock(&self.conn.st);
            loop {
                if st.dead {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                if !st.out.is_empty() {
                    let n = buf.len().min(st.out.len());
                    for (b, v) in buf.iter_mut().zip(st.out.drain(..n)) {
                        *b = v;
                    }
                    return Ok(n);
                }
                let now = Instant::now();
                if now >= deadline {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                st = self
                    .conn
                    .cv
                    .wait_timeout(st, deadline - now)
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
        }

        fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            if lock(&self.conn.st).dead {
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            let frames: Vec<Frame> = {
                let mut dec = lock(&self.conn.dec);
                data.iter().filter_map(|&b| dec.push(b)).collect()
            };
            for f in frames {
                let (ty, payload) = lock(&self.inner.dev).handle(&f);
                self.conn.push(&encode_frame(ty, f.seq, &payload));
            }
            Ok(())
        }

        fn try_clone_box(&self) -> io::Result<Box<dyn Transport>> {
            Ok(Box::new(FakeTransport { inner: self.inner.clone(), conn: self.conn.clone() }))
        }
    }

    fn nack(c: NackCode) -> (u8, Vec<u8>) {
        (T_NACK, vec![c.as_u8()])
    }

    fn ack() -> (u8, Vec<u8>) {
        (T_ACK, vec![])
    }

    fn put_str(b: &mut Vec<u8>, s: &str) {
        let s = &s.as_bytes()[..s.len().min(100)];
        b.push(s.len() as u8);
        b.extend_from_slice(s);
    }

    impl Dev {
        fn param_value(&self, id: u16) -> (u8, Vec<u8>) {
            match self.values.get(&id) {
                None => nack(NackCode::BadId),
                Some(v) => {
                    let mut b = id.to_le_bytes().to_vec();
                    b.extend_from_slice(&v.to_le_bytes());
                    (T_PARAM_VALUE, b)
                }
            }
        }

        /// One request frame in, one response (type, payload) out; mirrors
        /// `proto_handle` in `src/proto.c`.
        fn handle(&mut self, f: &Frame) -> (u8, Vec<u8>) {
            let Some(req) = Request::decode(f.ty, &f.payload) else {
                let known = matches!(
                    f.ty,
                    T_HELLO
                        | T_PARAM_DESC_GET
                        | T_PARAM_GET
                        | T_PARAM_SET
                        | T_SAVE
                        | T_RESET_DEFAULTS
                        | T_TELEMETRY_RATE
                        | T_CONFIG_ENTER
                        | T_CONFIG_EXIT
                        | T_PING
                        | T_REBOOT
                        | T_REBOOT_BOOTSEL
                );
                return nack(if known { NackCode::BadLen } else { NackCode::UnknownMsg });
            };
            self.requests.push(req);
            let needs_config = matches!(
                req,
                Request::ParamSet(..)
                    | Request::Save
                    | Request::ResetDefaults
                    | Request::Reboot
                    | Request::RebootBootsel
            );
            if needs_config && !self.config_mode {
                return nack(NackCode::NotInConfig);
            }
            match req {
                Request::Hello => {
                    let mut b = vec![self.proto_major, 0];
                    b.extend_from_slice(&(self.params.len() as u16).to_le_bytes());
                    b.extend_from_slice(&0u32.to_le_bytes());
                    b.push(0);
                    put_str(&mut b, FW_VERSION);
                    put_str(&mut b, BOARD);
                    (T_DEVICE_INFO, b)
                }
                Request::Ping => ack(),
                Request::ParamDescGet(i) => match self.params.get(i as usize) {
                    None => nack(NackCode::BadId),
                    Some(d) => {
                        let mut b = d.id.to_le_bytes().to_vec();
                        b.push(param_type_u8(d.ty));
                        for v in [d.min, d.max, d.default] {
                            b.extend_from_slice(&v.to_le_bytes());
                        }
                        put_str(&mut b, &d.name);
                        (T_PARAM_DESC, b)
                    }
                },
                Request::ParamGet(id) => self.param_value(id),
                Request::TelemetryRate(hz) if hz > 50 => nack(NackCode::OutOfRange),
                Request::TelemetryRate(_) => ack(),
                Request::ConfigEnter if self.armed => nack(NackCode::Armed),
                Request::ConfigEnter => {
                    self.config_mode = true;
                    ack()
                }
                Request::ConfigExit => {
                    self.config_mode = false;
                    ack()
                }
                Request::ParamSet(id, v) => {
                    let Some(d) = self.params.iter().find(|d| d.id == id) else {
                        return nack(NackCode::BadId);
                    };
                    if v < d.min || v > d.max {
                        return nack(NackCode::OutOfRange);
                    }
                    self.values.insert(id, v);
                    self.unsaved = true;
                    self.param_value(id)
                }
                Request::Save => {
                    self.unsaved = false;
                    ack()
                }
                Request::ResetDefaults => {
                    for d in &self.params {
                        self.values.insert(d.id, d.default);
                    }
                    self.unsaved = true;
                    ack()
                }
                Request::Reboot | Request::RebootBootsel => ack(),
            }
        }
    }

    fn param_type_u8(t: ParamType) -> u8 {
        match t {
            ParamType::Bool => 0,
            ParamType::U8 => 1,
            ParamType::I16 => 2,
            ParamType::U16 => 3,
            ParamType::Rgb => 4,
            ParamType::Other(o) => o,
        }
    }

    fn encode_status(s: &Status) -> Vec<u8> {
        let mut b = Vec::with_capacity(STATUS_LEN);
        b.extend_from_slice(&s.uptime_ms.to_le_bytes());
        b.push(match s.link {
            LinkState::None => 0,
            LinkState::Ok => 1,
            LinkState::Failsafe => 2,
            LinkState::Other(o) => o,
        });
        b.push(s.flags);
        b.push(s.turn as u8);
        for c in s.ch {
            b.extend_from_slice(&c.to_le_bytes());
        }
        for v in [s.steer_us, s.throttle_us, s.gimbal_us[0], s.gimbal_us[1], s.loop_max_us, s.rx_crc_errors] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        if let Some(d) = s.sbus {
            for v in [d.bytes, d.errors, d.frames] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            if let Some(x) = s.rx {
                b.push(match x.proto {
                    RxProto::None => 0,
                    RxProto::Sbus => 1,
                    RxProto::Ibus => 2,
                    RxProto::Other(o) => o,
                });
                b.extend_from_slice(&x.batt_mv.unwrap_or(0).to_le_bytes());
                b.extend_from_slice(&x.temp_dc.to_le_bytes());
            }
        }
        b
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn dropped_connections_are_pruned() {
            let d = FakeDevice::new(vec![]);
            let t1 = d.transport();
            let t2 = d.transport();
            assert_eq!(lock(&d.inner.conns).len(), 2);
            drop(t1);
            d.send_status(&Status {
                uptime_ms: 0,
                link: LinkState::None,
                flags: 0,
                turn: 0,
                ch: [0; 16],
                steer_us: 0,
                throttle_us: 0,
                gimbal_us: [0; 2],
                loop_max_us: 0,
                rx_crc_errors: 0,
                sbus: None,
                rx: None,
            });
            assert_eq!(lock(&d.inner.conns).len(), 1);
            drop(t2);
            let _t3 = d.transport();
            assert_eq!(lock(&d.inner.conns).len(), 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::FakeDevice;
    use super::*;
    use crate::frame::{encode_frame, FrameDecoder};
    use crate::msg::{ParamDesc, ParamType, Request, Response};
    use std::time::Instant;

    fn dev() -> FakeDevice {
        let d = ParamDesc { id: 5, ty: ParamType::U8, min: 0, max: 10, default: 3, name: "x".into() };
        FakeDevice::new(vec![(d, 4)])
    }

    fn read_response(t: &mut dyn Transport) -> (u8, Response) {
        let mut dec = FrameDecoder::new();
        let mut buf = [0u8; 64];
        loop {
            let n = t.read(&mut buf).expect("read");
            for &b in &buf[..n] {
                if let Some(f) = dec.push(b) {
                    return (f.seq, Response::decode(&f).expect("decode"));
                }
            }
        }
    }

    #[test]
    fn idle_read_times_out_after_about_50ms() {
        let d = dev();
        let mut t = d.transport();
        let t0 = Instant::now();
        let e = t.read(&mut [0u8; 8]).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        let dt = t0.elapsed();
        assert!(dt >= Duration::from_millis(45) && dt < Duration::from_millis(500), "{dt:?}");
    }

    #[test]
    fn response_carries_request_seq_and_reaches_clone() {
        let d = dev();
        let mut w = d.transport();
        let mut r = w.try_clone_box().unwrap();
        let (ty, p) = Request::ParamGet(5).encode();
        w.write_all(&encode_frame(ty, 42, &p)).unwrap();
        assert_eq!(read_response(r.as_mut()), (42, Response::ParamValue { id: 5, value: 4 }));
    }

    #[test]
    fn bad_length_and_unknown_type_are_nacked() {
        let d = dev();
        let mut t = d.transport();
        t.write_all(&encode_frame(crate::msg::T_PING, 1, &[0])).unwrap();
        assert_eq!(read_response(t.as_mut()), (1, Response::Nack(crate::NackCode::BadLen)));
        t.write_all(&encode_frame(0x55, 2, &[])).unwrap();
        assert_eq!(read_response(t.as_mut()), (2, Response::Nack(crate::NackCode::UnknownMsg)));
        assert!(d.requests().is_empty());
    }

    #[test]
    fn after_disconnect_reads_break_and_writes_fail() {
        let d = dev();
        let mut t = d.transport();
        let mut r = t.try_clone_box().unwrap();
        d.disconnect();
        assert_eq!(r.read(&mut [0u8; 8]).unwrap_err().kind(), io::ErrorKind::BrokenPipe);
        assert!(t.write_all(&encode_frame(crate::msg::T_PING, 1, &[])).is_err());
    }

    #[test]
    fn disconnect_wakes_a_blocked_reader() {
        let d = dev();
        let mut r = d.transport();
        let h = std::thread::spawn(move || {
            let t0 = Instant::now();
            loop {
                match r.read(&mut [0u8; 8]) {
                    Err(e) if e.kind() == io::ErrorKind::TimedOut => continue,
                    other => return (other.map_err(|e| e.kind()), t0.elapsed()),
                }
            }
        });
        std::thread::sleep(Duration::from_millis(20));
        d.disconnect();
        let (res, _) = h.join().unwrap();
        assert_eq!(res, Err(io::ErrorKind::BrokenPipe));
    }
}
