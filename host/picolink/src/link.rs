//! Connection to the controller with a background reader thread, over any
//! [`Transport`] (the serial port, or the in-memory fake in tests).
use crate::frame::{encode_frame, FrameDecoder};
use crate::msg::{DeviceInfo, Request, Response, Status};
use crate::transport::Transport;
use crate::{Error, Result, PROTO_MAJOR};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

struct Shared {
    pending: Mutex<HashMap<u8, Sender<Response>>>,
    status_subs: Mutex<Vec<Sender<Status>>>,
    stop: AtomicBool,
    dead: AtomicBool,
}

impl Shared {
    fn new() -> Shared {
        Shared {
            pending: Mutex::new(HashMap::new()),
            status_subs: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            dead: AtomicBool::new(false),
        }
    }

    /// Register a waiter for `seq`. `dead` is checked while holding the
    /// `pending` lock: `shutdown` sets `dead` before it takes that lock to
    /// clear the map, so either we see `dead` here, or our sender is inserted
    /// before the clear and gets dropped by it. A request can therefore never
    /// sit in `pending` after the reader is gone (it would only time out).
    fn register(&self, seq: u8) -> Result<Receiver<Response>> {
        let mut pending = lock(&self.pending);
        if self.dead.load(Ordering::Acquire) {
            return Err(Error::Disconnected);
        }
        let (tx, rx) = mpsc::channel();
        pending.insert(seq, tx);
        Ok(rx)
    }

    /// Same scheme as `register`: on a dead link the sender is dropped right
    /// away, so `recv()` on the returned receiver fails immediately.
    fn subscribe_status(&self) -> Receiver<Status> {
        let (tx, rx) = mpsc::channel();
        let mut subs = lock(&self.status_subs);
        if !self.dead.load(Ordering::Acquire) {
            subs.push(tx);
        }
        rx
    }

    fn shutdown(&self) {
        self.dead.store(true, Ordering::Release);
        // Dropping the senders wakes every waiter with Disconnected.
        lock(&self.pending).clear();
        lock(&self.status_subs).clear();
    }
}

/// After a failed write, how long to wait for the reader to notice a lost
/// device (it notices within one read timeout).
const WRITE_FAIL_GRACE: Duration = Duration::from_millis(200);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// An open connection to the controller. `Send + Sync`; requests may be
/// issued from several threads at once.
pub struct Link {
    writer: Mutex<Box<dyn Transport>>,
    shared: Arc<Shared>,
    seq: Mutex<u8>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl Link {
    /// Open `port`, assert DTR (the firmware only talks when the host is
    /// "connected") and start the reader thread.
    pub fn open(port: &str) -> Result<Link> {
        let mut p = serialport::new(port, 115_200)
            .timeout(crate::transport::READ_TIMEOUT)
            .open()?;
        p.write_data_terminal_ready(true)?;
        let _ = p.clear(serialport::ClearBuffer::All);
        Link::with_transport(Box::new(p))
    }

    /// Start a link over an already open transport: a second handle from
    /// [`Transport::try_clone_box`] feeds the reader thread.
    pub fn with_transport(t: Box<dyn Transport>) -> Result<Link> {
        let rd = t.try_clone_box()?;
        let shared = Arc::new(Shared::new());
        let sh = shared.clone();
        let reader = std::thread::Builder::new()
            .name("picolink-reader".into())
            .spawn(move || reader_loop(rd, sh))
            .map_err(Error::Io)?;
        Ok(Link {
            writer: Mutex::new(t),
            shared,
            seq: Mutex::new(0),
            reader: Some(reader),
        })
    }

    fn next_seq(&self) -> u8 {
        let mut s = lock(&self.seq);
        *s = if *s == 255 { 1 } else { *s + 1 };
        *s
    }

    /// Send a request and wait for the response carrying the same `seq`.
    /// A device NACK is returned as `Ok(Response::Nack(..))`; use
    /// [`Link::request_ok`] to turn it into an error.
    pub fn request(&self, req: Request, timeout: Duration) -> Result<Response> {
        let seq = self.next_seq();
        let rx = self.shared.register(seq)?;
        let (ty, payload) = req.encode();
        let bytes = encode_frame(ty, seq, &payload);
        let sent = lock(&self.writer).write_all(&bytes);
        let res = match sent {
            // A write fails when the device went away; if the reader confirms
            // that shortly, report it as such rather than as an I/O error.
            Err(e) => match rx.recv_timeout(WRITE_FAIL_GRACE.min(timeout)) {
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::Disconnected),
                _ => Err(Error::Io(e)),
            },
            Ok(()) => rx.recv_timeout(timeout).map_err(|e| match e {
                mpsc::RecvTimeoutError::Timeout => Error::Timeout,
                mpsc::RecvTimeoutError::Disconnected => Error::Disconnected,
            }),
        };
        lock(&self.shared.pending).remove(&seq);
        res
    }

    /// Like [`Link::request`] but a NACK becomes `Err(Error::Nack(..))`.
    pub fn request_ok(&self, req: Request, timeout: Duration) -> Result<Response> {
        match self.request(req, timeout)? {
            Response::Nack(c) => Err(Error::Nack(c)),
            r => Ok(r),
        }
    }

    /// Send HELLO and return the device info, refusing a device whose
    /// protocol major version differs ([`Error::ProtoMismatch`]). Call this
    /// before anything else on a fresh link.
    pub fn hello(&self, timeout: Duration) -> Result<DeviceInfo> {
        match self.request_ok(Request::Hello, timeout)? {
            Response::DeviceInfo(d) => check_proto(&d).map(|_| d),
            r => Err(Error::Unexpected(r)),
        }
    }

    /// A new receiver for STATUS frames (each call returns an independent
    /// subscription). The sender side is dropped when the link closes; on an
    /// already closed link it is dropped at once, so `recv()` fails at once.
    pub fn status_rx(&self) -> Receiver<Status> {
        self.shared.subscribe_status()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.reader.take() {
            let _ = h.join();
        }
    }
}

fn reader_loop(mut port: Box<dyn Transport>, sh: Arc<Shared>) {
    let mut dec = FrameDecoder::new();
    let mut buf = [0u8; 256];
    while !sh.stop.load(Ordering::Relaxed) {
        match port.read(&mut buf) {
            Ok(0) => {}
            Ok(n) => {
                for &b in &buf[..n] {
                    if let Some(f) = dec.push(b) {
                        dispatch(&sh, &f);
                    }
                }
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {}
            Err(_) => break,
        }
    }
    sh.shutdown();
}

fn dispatch(sh: &Shared, f: &crate::frame::Frame) {
    let Some(resp) = Response::decode(f) else { return };
    if let Response::Status(s) = resp {
        lock(&sh.status_subs).retain(|tx| tx.send(s.clone()).is_ok());
        return;
    }
    if f.seq == 0 {
        return;
    }
    if let Some(tx) = lock(&sh.pending).remove(&f.seq) {
        let _ = tx.send(resp);
    }
}

/// Refuse a device whose protocol major version differs from [`PROTO_MAJOR`].
pub fn check_proto(d: &DeviceInfo) -> Result<()> {
    if d.proto_major != PROTO_MAJOR {
        return Err(Error::ProtoMismatch { device: d.proto_major, host: PROTO_MAJOR });
    }
    Ok(())
}

/// Run `f` in config mode: `ConfigEnter`, then `f` while a helper thread
/// pings once per second (the device leaves config mode after 3 s of
/// silence), and finally `ConfigExit` even if `f` failed.
pub fn with_config<T>(link: &Link, f: impl FnOnce(&Link) -> Result<T>) -> Result<T> {
    const T: Duration = Duration::from_millis(1000);
    link.request_ok(Request::ConfigEnter, T)?;
    let (stop_tx, stop_rx) = mpsc::channel::<()>();
    let result = std::thread::scope(|s| {
        s.spawn(move || {
            while let Err(mpsc::RecvTimeoutError::Timeout) =
                stop_rx.recv_timeout(Duration::from_secs(1))
            {
                let _ = link.request(Request::Ping, T);
            }
        });
        let r = f(link);
        let _ = stop_tx.send(());
        r
    });
    let exit = link.request_ok(Request::ConfigExit, T);
    match result {
        Ok(v) => exit.map(|_| v),
        Err(e) => Err(e),
    }
}

/// A long-lived config-mode session: `CONFIG_ENTER` on [`ConfigSession::enter`],
/// a helper thread pinging once per second (the device leaves config mode
/// after 3 s of silence), `CONFIG_EXIT` on [`ConfigSession::exit`] or drop.
pub struct ConfigSession {
    link: Arc<Link>,
    stop: Option<Sender<()>>,
    pinger: Option<std::thread::JoinHandle<()>>,
    exited: bool,
}

impl ConfigSession {
    const T: Duration = Duration::from_millis(1000);

    /// Enter config mode. A NACK (e.g. `ARMED`) is `Err(Error::Nack(..))` and
    /// starts no thread.
    pub fn enter(link: Arc<Link>) -> Result<ConfigSession> {
        link.request_ok(Request::ConfigEnter, Self::T)?;
        let (stop, stop_rx) = mpsc::channel::<()>();
        let l = link.clone();
        let pinger = std::thread::Builder::new()
            .name("picolink-config-ping".into())
            .spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) =
                    stop_rx.recv_timeout(Duration::from_secs(1))
                {
                    let _ = l.request(Request::Ping, Self::T);
                }
            });
        match pinger {
            Ok(h) => Ok(ConfigSession { link, stop: Some(stop), pinger: Some(h), exited: false }),
            Err(e) => {
                let _ = link.request(Request::ConfigExit, Self::T);
                Err(Error::Io(e))
            }
        }
    }

    /// The link this session runs on, for parameter requests.
    pub fn link(&self) -> &Arc<Link> {
        &self.link
    }

    fn stop_pinger(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(h) = self.pinger.take() {
            let _ = h.join();
        }
    }

    /// Stop pinging and send `CONFIG_EXIT`.
    pub fn exit(mut self) -> Result<()> {
        self.stop_pinger();
        self.exited = true;
        self.link.request_ok(Request::ConfigExit, Self::T).map(|_| ())
    }
}

impl Drop for ConfigSession {
    fn drop(&mut self) {
        self.stop_pinger();
        if !self.exited {
            let _ = self.link.request(Request::ConfigExit, Self::T);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status() -> Status {
        Status {
            uptime_ms: 0,
            link: crate::msg::LinkState::None,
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
        }
    }

    #[test]
    fn status_rx_on_dead_link_is_closed() {
        let sh = Shared::new();
        sh.shutdown();
        let rx = sh.subscribe_status();
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_err());
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
    }

    #[test]
    fn status_rx_closes_on_shutdown() {
        let sh = Shared::new();
        let rx = sh.subscribe_status();
        lock(&sh.status_subs)[0].send(status()).unwrap();
        assert!(rx.try_recv().is_ok());
        sh.shutdown();
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
    }

    #[test]
    fn register_on_dead_link_fails_and_leaves_nothing_pending() {
        let sh = Shared::new();
        sh.shutdown();
        assert!(matches!(sh.register(7), Err(Error::Disconnected)));
        assert!(lock(&sh.pending).is_empty());
    }

    #[test]
    fn pending_request_woken_by_shutdown() {
        let sh = Shared::new();
        let rx = sh.register(7).unwrap();
        sh.shutdown();
        assert!(matches!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected)));
    }

    fn info(major: u8, minor: u8) -> crate::msg::DeviceInfo {
        crate::msg::DeviceInfo {
            proto_major: major,
            proto_minor: minor,
            param_count: 75,
            features: 0,
            reset_reason: 0,
            fw_version: "0.2.0".into(),
            board: "pico2".into(),
        }
    }

    #[test]
    fn same_major_any_minor_is_accepted() {
        assert_eq!(crate::PROTO_MAJOR, 1);
        assert!(check_proto(&info(1, 0)).is_ok());
        assert!(check_proto(&info(1, 7)).is_ok());
    }

    #[test]
    fn other_major_is_refused() {
        for major in [0u8, 2, 255] {
            match check_proto(&info(major, 0)) {
                Err(Error::ProtoMismatch { device, host }) => {
                    assert_eq!((device, host), (major, crate::PROTO_MAJOR))
                }
                other => panic!("major {major}: expected ProtoMismatch, got {other:?}"),
            }
        }
    }

    #[test]
    fn link_is_send_sync() {
        fn assert<T: Send + Sync>() {}
        assert::<Link>();
    }
}
