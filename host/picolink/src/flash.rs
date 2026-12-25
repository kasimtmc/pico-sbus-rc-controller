//! Firmware update flow: get the board into BOOTSEL, copy the UF2, wait for
//! the board to come back. All external effects go through [`FlashEnv`] so
//! tests (and a GUI worker thread) can fake or own them.
use crate::{Error, Link, Request, Response, Result};
use crate::DeviceInfo;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Progress reported by [`flash_firmware`].
#[derive(Debug, Clone, PartialEq)]
pub enum FlashStep {
    Checking,
    EnteringBootselProtocol,
    EnteringBootsel1200,
    WaitingForButton,
    WaitingForDrive,
    Copying(PathBuf),
    WaitingForBoard,
    Done(DeviceInfo),
}

type OpenLinkFn = Box<dyn FnMut(&str) -> Result<Link> + Send>;
type TriggerFn = Box<dyn FnMut(&str) -> Result<()> + Send>;
type CopyFn = Box<dyn FnMut(&Path, &Path) -> Result<()> + Send>;

/// The outside world, as boxed hooks. `Send` so it can move to a worker thread.
pub struct FlashEnv {
    pub find_boot_drive: Box<dyn FnMut() -> Option<PathBuf> + Send>,
    pub wait_for_boot_drive: Box<dyn FnMut(Duration) -> Option<PathBuf> + Send>,
    pub find_ports: Box<dyn FnMut() -> Vec<String> + Send>,
    pub open_link: OpenLinkFn,
    pub trigger_1200_baud: TriggerFn,
    pub copy_uf2: CopyFn,
    pub sync: Box<dyn FnMut() + Send>,
    pub sleep: Box<dyn FnMut(Duration) + Send>,
}

impl FlashEnv {
    /// Hooks wired to the real system.
    pub fn real() -> FlashEnv {
        FlashEnv {
            find_boot_drive: Box::new(crate::find_boot_drive),
            wait_for_boot_drive: Box::new(crate::wait_for_boot_drive),
            find_ports: Box::new(crate::find_ports),
            open_link: Box::new(Link::open),
            trigger_1200_baud: Box::new(crate::trigger_1200_baud),
            copy_uf2: Box::new(crate::copy_uf2),
            sync: Box::new(|| {
                let _ = std::process::Command::new("sync").status();
            }),
            sleep: Box::new(std::thread::sleep),
        }
    }
}

/// Sends `req` (`Reboot`/`RebootBootsel`) in config mode.
///
/// `ConfigEnter` errors are reported as they are. After a `ConfigEnter` ACK the
/// board may drop the link while rebooting, so for the reboot request itself
/// Timeout/Disconnected/Io count as success. If the board refuses the request,
/// config mode is left again and the refusal is returned.
pub fn reboot_flow(
    mut send: impl FnMut(Request) -> Result<Response>,
    req: Request,
) -> std::result::Result<(), Error> {
    expect_ack(send(Request::ConfigEnter))?;
    match send(req) {
        Ok(Response::Ack) | Err(Error::Timeout) | Err(Error::Disconnected) | Err(Error::Io(_)) => Ok(()),
        other => {
            let _ = send(Request::ConfigExit);
            expect_ack(other)
        }
    }
}

fn expect_ack(r: Result<Response>) -> Result<()> {
    match r {
        Ok(Response::Ack) => Ok(()),
        Ok(Response::Nack(c)) => Err(Error::Nack(c)),
        Ok(r) => Err(Error::Unexpected(r)),
        Err(e) => Err(e),
    }
}

const DRIVE_WAIT: Duration = Duration::from_secs(15);
const BUTTON_WAIT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(500);
const BOARD_WAIT: Duration = Duration::from_secs(15);
const HELLO_T: Duration = Duration::from_millis(500);

/// Updates the firmware: check the UF2, get the board into BOOTSEL (copying
/// directly when the drive is already there), copy, then wait up to 15 s for
/// the board to answer HELLO again. Progress goes to `progress`.
pub fn flash_firmware(
    uf2: &Path,
    port_hint: Option<&str>,
    env: &mut FlashEnv,
    progress: &mut dyn FnMut(FlashStep),
) -> Result<DeviceInfo> {
    progress(FlashStep::Checking);
    let bytes = std::fs::read(uf2)
        .map_err(|e| Error::Other(format!("{} okunamadı: {e}", uf2.display())))?;
    crate::uf2_check(&bytes)?;

    let drive = match (env.find_boot_drive)() {
        Some(d) => d,
        None => enter_bootsel(port_hint, env, progress)?,
    };
    progress(FlashStep::Copying(drive.clone()));
    (env.copy_uf2)(uf2, &drive)?;
    (env.sync)();
    progress(FlashStep::WaitingForBoard);

    // Budget counted through the env so the total stays about 15 s: every
    // poll costs the sleep, plus the hello timeout when a hello failed.
    let mut elapsed = Duration::ZERO;
    while elapsed < BOARD_WAIT {
        (env.sleep)(POLL);
        elapsed += POLL;
        let Some(port) = (env.find_ports)().into_iter().next() else { continue };
        let Ok(link) = (env.open_link)(&port) else { continue };
        match link.hello(HELLO_T) {
            Ok(d) => {
                progress(FlashStep::Done(d.clone()));
                return Ok(d);
            }
            Err(e @ Error::ProtoMismatch { .. }) => return Err(e),
            Err(_) => elapsed += HELLO_T,
        }
    }
    Err(Error::Other(
        "kart 15 sn içinde geri gelmedi (yükleme yine de tamamlanmış olabilir)".into(),
    ))
}

/// Puts the board into BOOTSEL and returns the drive path.
fn enter_bootsel(
    port_hint: Option<&str>,
    env: &mut FlashEnv,
    progress: &mut dyn FnMut(FlashStep),
) -> Result<PathBuf> {
    let port = port_hint.map(str::to_string).or_else(|| (env.find_ports)().into_iter().next());
    if let Some(port) = port {
        // A board of another major version (or a v0.1 board without the protocol)
        // gets no protocol command; the 1200 baud path works with any firmware.
        let link = (env.open_link)(&port)
            .ok()
            .filter(|l| l.hello(Duration::from_millis(500)).is_ok());
        match link {
            Some(l) => {
                progress(FlashStep::EnteringBootselProtocol);
                match reboot_flow(|r| l.request(r, Duration::from_millis(1000)), Request::RebootBootsel) {
                    Ok(()) => {
                        progress(FlashStep::WaitingForDrive);
                        if let Some(d) = (env.wait_for_boot_drive)(DRIVE_WAIT) {
                            return Ok(d);
                        }
                    }
                    // The board refused (e.g. ARMED): report it, no 1200 baud / button prompt.
                    Err(e @ Error::Nack(_)) => return Err(e),
                    // Other errors: fall through to the button prompt.
                    Err(_) => {}
                }
            }
            None => {
                progress(FlashStep::EnteringBootsel1200);
                // The port vanishing while the board reboots makes this "fail" even
                // though it worked, so the drive is awaited regardless.
                let _ = (env.trigger_1200_baud)(&port);
                progress(FlashStep::WaitingForDrive);
                if let Some(d) = (env.wait_for_boot_drive)(DRIVE_WAIT) {
                    return Ok(d);
                }
            }
        }
    }
    progress(FlashStep::WaitingForButton);
    (env.wait_for_boot_drive)(BUTTON_WAIT)
        .ok_or_else(|| Error::Other("RP2350 sürücüsü bulunamadı".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::FakeDevice;
    use crate::{NackCode, ParamDesc, ParamType};
    use std::sync::{Arc, Mutex};

    // ---- reboot_flow (moved from picoctl)

    fn fake(
        replies: Vec<Result<Response>>,
    ) -> (impl FnMut(Request) -> Result<Response>, std::rc::Rc<std::cell::RefCell<Vec<Request>>>) {
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = sent.clone();
        let mut it = replies.into_iter();
        let f = move |r: Request| {
            log.borrow_mut().push(r);
            it.next().unwrap_or(Err(Error::Timeout))
        };
        (f, sent)
    }

    #[test]
    fn reboot_config_enter_errors_are_reported() {
        let cases: Vec<Result<Response>> = vec![
            Err(Error::Timeout),
            Err(Error::Disconnected),
            Err(Error::Io(std::io::Error::other("x"))),
            Ok(Response::Nack(NackCode::Armed)),
        ];
        for enter in cases {
            let label = format!("{enter:?}");
            let (send, sent) = fake(vec![enter]);
            assert!(reboot_flow(send, Request::Reboot).is_err(), "ConfigEnter {label} yutuldu");
            assert_eq!(*sent.borrow(), vec![Request::ConfigEnter], "{label}");
        }
    }

    #[test]
    fn reboot_lost_link_after_ack_is_success() {
        for reply in [
            Ok(Response::Ack),
            Err(Error::Timeout),
            Err(Error::Disconnected),
            Err(Error::Io(std::io::Error::other("x"))),
        ] {
            let label = format!("{reply:?}");
            let (send, sent) = fake(vec![Ok(Response::Ack), reply]);
            assert!(reboot_flow(send, Request::RebootBootsel).is_ok(), "{label}");
            assert_eq!(sent.borrow()[..2], [Request::ConfigEnter, Request::RebootBootsel]);
        }
    }

    #[test]
    fn reboot_refused_is_error_and_leaves_config() {
        let (send, sent) =
            fake(vec![Ok(Response::Ack), Ok(Response::Nack(NackCode::NotInConfig)), Ok(Response::Ack)]);
        assert!(matches!(reboot_flow(send, Request::Reboot), Err(Error::Nack(NackCode::NotInConfig))));
        assert_eq!(*sent.borrow(), vec![Request::ConfigEnter, Request::Reboot, Request::ConfigExit]);
    }

    // ---- flash_firmware

    #[derive(Default)]
    struct Calls {
        copies: Vec<(PathBuf, PathBuf)>,
        triggers: Vec<String>,
        waits: Vec<Duration>,
        syncs: usize,
        sleeps: usize,
    }

    /// One valid RP2350 UF2 block in a unique temp file.
    fn temp_uf2(valid: bool) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("picolink-flash-test-{}-{n}.uf2", std::process::id()));
        let mut b = vec![0u8; 512];
        if valid {
            b[0..4].copy_from_slice(&0x0A32_4655u32.to_le_bytes());
            b[4..8].copy_from_slice(&0x9E5D_5157u32.to_le_bytes());
            b[8..12].copy_from_slice(&0x0000_2000u32.to_le_bytes());
            b[28..32].copy_from_slice(&0xE48B_FF59u32.to_le_bytes());
            b[508..512].copy_from_slice(&0x0AB1_6F30u32.to_le_bytes());
        }
        std::fs::write(&p, b).unwrap();
        p
    }

    fn dev() -> FakeDevice {
        FakeDevice::new(vec![(
            ParamDesc {
                id: 0,
                ty: ParamType::U8,
                name: "x".into(),
                min: 0,
                max: 10,
                default: 1,
            },
            1,
        )])
    }

    /// Env with a board that answers once `copy_uf2` ran. `drive_now`: the
    /// drive is already there. `drive_after_wait`: `wait_for_boot_drive` finds it.
    fn env(
        calls: &Arc<Mutex<Calls>>,
        drive_now: bool,
        drive_after_wait: bool,
        link_ok: bool,
        trigger_err: bool,
    ) -> FlashEnv {
        env_with(calls, drive_now, drive_after_wait, link_ok, trigger_err, dev())
    }

    fn env_with(
        calls: &Arc<Mutex<Calls>>,
        drive_now: bool,
        drive_after_wait: bool,
        link_ok: bool,
        trigger_err: bool,
        device: FakeDevice,
    ) -> FlashEnv {
        let drive = PathBuf::from("/mnt/RP2350");
        let c = calls.clone();
        let (d1, d2) = (drive.clone(), drive);
        let (c1, c2, c3, c4, c5) = (c.clone(), c.clone(), c.clone(), c.clone(), c);
        let copied = Arc::new(Mutex::new(false));
        let (cp1, cp2, cp3) = (copied.clone(), copied.clone(), copied);
        FlashEnv {
            find_boot_drive: Box::new(move || drive_now.then(|| d1.clone())),
            wait_for_boot_drive: Box::new(move |t| {
                c1.lock().unwrap().waits.push(t);
                drive_after_wait.then(|| d2.clone())
            }),
            find_ports: Box::new(move || {
                // The port is gone while the board is rebooting after the copy.
                if *cp1.lock().unwrap() || link_ok {
                    vec!["/dev/ttyACM0".into()]
                } else {
                    vec![]
                }
            }),
            open_link: Box::new(move |_| {
                if !link_ok && !*cp2.lock().unwrap() {
                    return Err(Error::Other("açılamadı".into()));
                }
                Link::with_transport(device.transport())
            }),
            trigger_1200_baud: Box::new(move |p| {
                c2.lock().unwrap().triggers.push(p.to_string());
                if trigger_err {
                    Err(Error::Other("port kayboldu".into()))
                } else {
                    Ok(())
                }
            }),
            copy_uf2: Box::new(move |f, d| {
                c3.lock().unwrap().copies.push((f.to_path_buf(), d.to_path_buf()));
                *cp3.lock().unwrap() = true;
                Ok(())
            }),
            sync: Box::new(move || c4.lock().unwrap().syncs += 1),
            sleep: Box::new(move |_| c5.lock().unwrap().sleeps += 1),
        }
    }

    fn run(
        env: &mut FlashEnv,
        uf2: &Path,
        hint: Option<&str>,
    ) -> (Result<DeviceInfo>, Vec<FlashStep>) {
        let mut steps = Vec::new();
        let r = flash_firmware(uf2, hint, env, &mut |s| steps.push(s));
        (r, steps)
    }

    fn kinds(steps: &[FlashStep]) -> Vec<&'static str> {
        steps
            .iter()
            .map(|s| match s {
                FlashStep::Checking => "Checking",
                FlashStep::EnteringBootselProtocol => "Protocol",
                FlashStep::EnteringBootsel1200 => "1200",
                FlashStep::WaitingForButton => "Button",
                FlashStep::WaitingForDrive => "Drive",
                FlashStep::Copying(_) => "Copying",
                FlashStep::WaitingForBoard => "Board",
                FlashStep::Done(_) => "Done",
            })
            .collect()
    }

    #[test]
    fn surucu_varsa_dogrudan_kopyalar() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, true, false, false, false);
        let f = temp_uf2(true);
        let (r, steps) = run(&mut e, &f, None);
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(kinds(&steps), ["Checking", "Copying", "Board", "Done"]);
        assert_eq!(calls.lock().unwrap().copies.len(), 1);
        assert_eq!(calls.lock().unwrap().syncs, 1);
    }

    #[test]
    fn protokol_yolu_basarisizsa_1200_baud() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, false, true, false, false);
        let f = temp_uf2(true);
        let (r, steps) = run(&mut e, &f, Some("/dev/ttyACM0"));
        assert!(r.is_ok(), "{r:?}");
        assert!(kinds(&steps).contains(&"1200"), "{steps:?}");
        assert!(!kinds(&steps).contains(&"Button"), "{steps:?}");
        assert_eq!(calls.lock().unwrap().triggers, ["/dev/ttyACM0"]);
    }

    #[test]
    fn hata_1200_verse_de_surucu_beklenir() {
        // Brief name "1200_hata_verse_de_surucu_beklenir" (Rust ids cannot start with a digit).
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, false, true, false, true);
        let f = temp_uf2(true);
        let (r, steps) = run(&mut e, &f, Some("/dev/ttyACM0"));
        assert!(r.is_ok(), "{r:?}");
        let k = kinds(&steps);
        assert!(k.contains(&"1200"), "{steps:?}");
        assert!(!k.contains(&"Button"), "düğme istenmemeli: {steps:?}");
        assert_eq!(calls.lock().unwrap().waits, [Duration::from_secs(15)]);
    }

    #[test]
    fn surucu_hic_gelmezse_dugme_istenir_ve_hata() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, false, false, false, true);
        let f = temp_uf2(true);
        let (r, steps) = run(&mut e, &f, Some("/dev/ttyACM0"));
        assert!(kinds(&steps).contains(&"Button"), "{steps:?}");
        let msg = r.unwrap_err().to_string();
        assert!(msg.contains("RP2350 sürücüsü bulunamadı"), "{msg}");
        assert_eq!(
            calls.lock().unwrap().waits,
            [Duration::from_secs(15), Duration::from_secs(30)]
        );
        assert!(calls.lock().unwrap().copies.is_empty());
    }

    #[test]
    fn gecersiz_uf2_kopyalanmaz() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, true, true, true, false);
        let f = temp_uf2(false);
        let (r, _) = run(&mut e, &f, None);
        assert!(matches!(r, Err(Error::Uf2(_))), "{r:?}");
        assert!(calls.lock().unwrap().copies.is_empty());
    }

    #[test]
    fn kart_donmezse_hata() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, true, false, false, false);
        e.find_ports = Box::new(Vec::new);
        let f = temp_uf2(true);
        let (r, _) = run(&mut e, &f, None);
        let msg = r.unwrap_err().to_string();
        assert!(msg.contains("kart 15 sn içinde geri gelmedi"), "{msg}");
    }

    #[test]
    fn protokol_yolu_calisirsa_1200_baud_kullanilmaz() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, false, true, true, false);
        let f = temp_uf2(true);
        let (r, steps) = run(&mut e, &f, Some("/dev/ttyACM0"));
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(
            kinds(&steps),
            ["Checking", "Protocol", "Drive", "Copying", "Board", "Done"]
        );
        let c = calls.lock().unwrap();
        assert!(c.triggers.is_empty());
        assert_eq!(c.waits, [Duration::from_secs(15)]);
    }

    #[test]
    fn armed_kart_nack_doner_ve_devam_etmez() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let device = dev();
        device.set_armed(true);
        let mut e = env_with(&calls, false, true, true, false, device);
        let f = temp_uf2(true);
        let (r, steps) = run(&mut e, &f, Some("/dev/ttyACM0"));
        assert!(matches!(r, Err(Error::Nack(NackCode::Armed))), "{r:?}");
        let k = kinds(&steps);
        assert!(!k.contains(&"Button") && !k.contains(&"1200"), "{steps:?}");
        let c = calls.lock().unwrap();
        assert!(c.triggers.is_empty() && c.copies.is_empty() && c.waits.is_empty());
    }

    #[test]
    fn kart_bekleme_15_sn_ile_sinirli() {
        let calls = Arc::new(Mutex::new(Calls::default()));
        let mut e = env(&calls, true, false, false, false);
        e.find_ports = Box::new(|| vec!["/dev/ttyACM0".into()]);
        e.open_link = Box::new(|_| {
            // Board present but silent: hello times out every poll.
            let d = FakeDevice::new(vec![]);
            let t = d.transport();
            d.disconnect();
            Link::with_transport(t)
        });
        let f = temp_uf2(true);
        let (r, _) = run(&mut e, &f, None);
        assert!(r.is_err());
        let n = calls.lock().unwrap().sleeps;
        assert!(n <= 15, "{n} uyku: 15 sn'yi aşmamalı");
    }
}
