//! Serial connection with a background reader thread.
use crate::frame::{encode_frame, FrameDecoder};
use crate::msg::{Request, Response, Status};
use crate::{Error, Result};
use std::collections::HashMap;
use std::io::{Read, Write};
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

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// An open connection to the controller. `Send + Sync`; requests may be
/// issued from several threads at once.
pub struct Link {
    writer: Mutex<Box<dyn serialport::SerialPort>>,
    shared: Arc<Shared>,
    seq: Mutex<u8>,
    reader: Option<std::thread::JoinHandle<()>>,
}

impl Link {
    /// Open `port`, assert DTR (the firmware only talks when the host is
    /// "connected") and start the reader thread.
    pub fn open(port: &str) -> Result<Link> {
        let mut p = serialport::new(port, 115_200)
            .timeout(Duration::from_millis(50))
            .open()?;
        p.write_data_terminal_ready(true)?;
        let _ = p.clear(serialport::ClearBuffer::All);
        let rd = p.try_clone()?;
        let shared = Arc::new(Shared {
            pending: Mutex::new(HashMap::new()),
            status_subs: Mutex::new(Vec::new()),
            stop: AtomicBool::new(false),
            dead: AtomicBool::new(false),
        });
        let sh = shared.clone();
        let reader = std::thread::Builder::new()
            .name("picolink-reader".into())
            .spawn(move || reader_loop(rd, sh))
            .map_err(Error::Io)?;
        Ok(Link {
            writer: Mutex::new(p),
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
        if self.shared.dead.load(Ordering::Relaxed) {
            return Err(Error::Disconnected);
        }
        let seq = self.next_seq();
        let (tx, rx) = mpsc::channel();
        lock(&self.shared.pending).insert(seq, tx);
        let (ty, payload) = req.encode();
        let bytes = encode_frame(ty, seq, &payload);
        let sent = {
            let mut w = lock(&self.writer);
            w.write_all(&bytes).and_then(|_| w.flush())
        };
        let res = match sent {
            Err(e) => Err(Error::Io(e)),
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

    /// A new receiver for STATUS frames (each call returns an independent
    /// subscription). The sender side is dropped when the link closes.
    pub fn status_rx(&self) -> Receiver<Status> {
        let (tx, rx) = mpsc::channel();
        lock(&self.shared.status_subs).push(tx);
        rx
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

fn reader_loop(mut port: Box<dyn serialport::SerialPort>, sh: Arc<Shared>) {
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
    sh.dead.store(true, Ordering::Relaxed);
    // Dropping the senders wakes every waiter with Disconnected.
    lock(&sh.pending).clear();
    lock(&sh.status_subs).clear();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_is_send_sync() {
        fn assert<T: Send + Sync>() {}
        assert::<Link>();
    }
}
