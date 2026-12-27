//! Yöneticinin kendisi: komut kanalı, bağlanma/kopma, ayar oturumu, seyreltilmiş
//! gönderim, profil uygulama ve firmware güncelleme.

use crate::i18n::tr;
use crate::Res;
use super::device::DeviceSource;
use crate::model::card::CardParams;
use crate::model::profile::{apply_order, DiffItem};
use crate::model::text::{error_text, flash_error_text};
use kompoz::coroutines::{BufferOverflow, Channel, MutableStateFlow};
use picolink::{
    flash_firmware, ConfigSession, DeviceInfo, Error, FlashEnv, FlashStep, Link, NackCode,
    ParamDesc, Request, Response, Status,
};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Kart bulunamazken arama aralığı.
const FIND_EVERY: Duration = Duration::from_secs(1);
/// Komut beklerken en uzun bekleyiş; STATUS bu aralıkla boşaltılır.
const TICK: Duration = Duration::from_millis(50);
/// Aynı parametrenin iki gönderimi arası en az süre (en fazla 10/sn).
const SET_GAP: Duration = Duration::from_millis(100);
const HELLO_T: Duration = Duration::from_millis(500);
const REQ_T: Duration = Duration::from_millis(1000);
/// SAVE ve RESET_DEFAULTS flash'a yazar, biraz daha uzun sürebilir.
const SAVE_T: Duration = Duration::from_millis(3000);
/// Olay kanalının tamponu; dolarsa en eski olay düşer.
const EVENT_BUFFER: usize = 256;

/// Profil uygulanırken bağlantı koparsa gelen bilgi.
/// Profil uygulanırken bağlantı koptu: bildirimin metni.
pub fn profile_lost() -> String {
    tr(Res::string::profil_koptu())
}

fn not_connected() -> String {
    tr(Res::string::cihaz_bagli_degil())
}

/// Bağlantının arayüze görünen durumu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnState {
    NotFound,
    Connecting(String),
    /// Port açılamadı: izin yok (port adı).
    NoPermission(String),
    /// Kart bulundu ama konuşmuyor (eski firmware, farklı protokol, HELLO zaman aşımı).
    Incompatible {
        port: String,
        reason: String,
    },
    Connected(Connected),
}

/// Bağlı kartın bilinen hâli.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connected {
    /// Yok sayılan diğer kartların sayısı.
    pub others: usize,
    pub port: String,
    pub info: DeviceInfo,
    pub card: CardParams,
    /// Kartın flash'ında kayıtlı sanılan değerler.
    pub saved: HashMap<u16, i32>,
    /// Bağlanırken kartın `unsaved` bayrağı kapalıydıysa (ya da sonradan kaydedildiyse) true.
    pub saved_known: bool,
    /// Ayar oturumu açık mı.
    pub in_config: bool,
}

/// Arayüzün sayfaları (STATUS hızı için).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    #[default]
    Status,
    Settings,
    Profiles,
    Firmware,
    Device,
}

impl Page {
    /// Bu sayfada istenen STATUS hızı.
    pub fn telemetry_hz(self) -> u8 {
        match self {
            Page::Status => 20,
            _ => 10,
        }
    }
}

/// Arayüzden yöneticiye komutlar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Set { id: u16, value: i32 },
    Save,
    Revert,
    Discard,
    ResetDefaults,
    LeaveSettings,
    TelemetryFor(Page),
    ApplyProfile(Vec<(u16, i32)>),
    Reboot,
    Bootsel,
    Flash(PathBuf),
    Quit,
}

/// Yöneticiden arayüze olaylar.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Kart bir `Set`'i kabul etti: istenen ve kartın bildirdiği değer.
    SetApplied {
        id: u16,
        requested: i32,
        value: i32,
    },
    SetRejected {
        id: u16,
        old: i32,
        reason: String,
    },
    Saved,
    SaveFailed(String),
    ConfigDenied(String),
    ProfileResult {
        applied: usize,
        rejected: Vec<(u16, String)>,
        saved: bool,
    },
    Flash(FlashStep),
    /// Güncelleme bitti: kartın yeni firmware sürümü ya da neden olmadığı.
    FlashDone(Result<String, FlashFail>),
    Info(String),
}

/// Güncelleme neden tamamlanmadı.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlashFail {
    /// Yükleme olmadı ya da olup olmadığı bilinmiyor (metin).
    Failed(String),
    /// Yükleme tamam, kart geri geldi ama başka protokol ana sürümü konuşuyor (metin).
    Mismatch(String),
}

impl FlashFail {
    pub fn text(&self) -> &str {
        match self {
            FlashFail::Failed(t) | FlashFail::Mismatch(t) => t,
        }
    }
}

/// Yöneticiyi başlatan yer.
pub struct Manager;

impl Manager {
    /// Gerçek `FlashEnv` ile başlatır.
    pub fn start(src: impl DeviceSource) -> ManagerHandle {
        Self::start_with_flash_env(src, FlashEnv::real())
    }

    /// Güncelleme dünyası verilerek başlatır (testte sahte).
    pub fn start_with_flash_env(src: impl DeviceSource, flash_env: FlashEnv) -> ManagerHandle {
        let state = MutableStateFlow::new(ConnState::NotFound);
        let status = MutableStateFlow::new(None);
        let events = Channel::new(EVENT_BUFFER, BufferOverflow::DropOldest);
        let (tx, rx) = mpsc::channel();
        let flashing = Arc::new(AtomicUsize::new(0));
        let worker = Worker {
            src,
            flash_env,
            flashing: flashing.clone(),
            state: state.clone(),
            status: status.clone(),
            events: events.clone(),
            rx,
            page: Page::default(),
            last_port: None,
            conn: None,
            next_find: Instant::now(),
        };
        let thread = std::thread::Builder::new()
            .name("pico-rc-conn".into())
            .spawn(move || worker.run())
            .expect("bağlantı yöneticisi iş parçacığı başlatılamadı");
        ManagerHandle {
            state,
            status,
            events,
            tx,
            flashing,
            thread: Some(thread),
        }
    }
}

/// Arayüzün yöneticiye tuttuğu uç. Bırakılınca `Quit` gönderir ve iş parçacığını bekler.
pub struct ManagerHandle {
    pub state: MutableStateFlow<ConnState>,
    pub status: MutableStateFlow<Option<Status>>,
    pub events: Channel<Event>,
    tx: Sender<Command>,
    /// Gönderilmiş ama henüz bitmemiş (kuyrukta ya da süren) `Flash` sayısı.
    flashing: Arc<AtomicUsize>,
    thread: Option<JoinHandle<()>>,
}

impl ManagerHandle {
    /// Komutu kuyruğa koyar; hiç beklemez.
    pub fn send(&self, c: Command) {
        let flash = matches!(c, Command::Flash(_));
        if flash {
            self.flashing.fetch_add(1, Ordering::SeqCst);
        }
        if self.tx.send(c).is_err() && flash {
            self.flashing.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Firmware güncellemesi istendi ve henüz bitmedi (kuyrukta bekliyor ya da sürüyor).
    /// Bu sırada yöneticiyi bırakmak güncellemenin bitmesini (~60 sn'ye kadar) bekler.
    pub fn is_flashing(&self) -> bool {
        self.flashing.load(Ordering::SeqCst) > 0
    }

    /// [`is_flashing`](Self::is_flashing)'in paylaşılan sayacı (kapanışta beklemek için):
    /// sıfırdan büyükse güncelleme sürüyor ya da kuyrukta.
    pub fn flashing_flag(&self) -> Arc<AtomicUsize> {
        self.flashing.clone()
    }
}

impl Drop for ManagerHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Quit);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Açık bir bağlantı.
struct Conn {
    link: Arc<Link>,
    status_rx: Receiver<Status>,
    session: Option<ConfigSession>,
    c: Connected,
    /// İlk STATUS henüz işlenmedi (ve o zamandan beri değer değiştirilmedi).
    first_status_pending: bool,
    /// Gönderilmeyi bekleyen son değerler (seyreltme).
    pending: BTreeMap<u16, i32>,
    last_sent: HashMap<u16, Instant>,
}

/// Bir istek neden olmadı.
enum Fail {
    /// Bağlantı koptu; bağlantı zaten bırakıldı.
    Lost,
    /// Ayar moduna girilemedi; `ConfigDenied` zaten yayınlandı.
    Denied(String),
    /// İstek reddedildi ya da yanıt gelmedi.
    Err(Error),
}

impl Fail {
    fn text(&self) -> String {
        match self {
            Fail::Lost => error_text(&Error::Disconnected),
            Fail::Denied(t) => t.clone(),
            Fail::Err(e) => error_text(e),
        }
    }
}

/// Bağlanma neden olmadı.
enum ConnectFail {
    NoPermission,
    Incompatible(String),
    Other,
}

fn is_lost(e: &Error) -> bool {
    matches!(e, Error::Disconnected | Error::Io(_) | Error::Serial(_))
}

fn is_permission(e: &Error) -> bool {
    let msg = |s: String| {
        let s = s.to_lowercase();
        s.contains("permission") || s.contains("access is denied") || s.contains("izin")
    };
    match e {
        Error::Io(io) => io.kind() == std::io::ErrorKind::PermissionDenied || msg(io.to_string()),
        Error::Serial(s) => msg(s.to_string()),
        _ => false,
    }
}

/// Tüm parametre tanımları; reddedilen indeks atlanır.
fn read_descs(link: &Link, count: u16) -> picolink::Result<Vec<ParamDesc>> {
    let mut descs = Vec::with_capacity(count as usize);
    for i in 0..count {
        match link.request_ok(Request::ParamDescGet(i), REQ_T) {
            Ok(Response::ParamDesc(d)) => descs.push(d),
            Ok(r) => return Err(Error::Unexpected(r)),
            Err(Error::Nack(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(descs)
}

/// Tüm değerler; okunamayan değer haritada yer almaz.
fn read_values(link: &Link, descs: &[ParamDesc]) -> picolink::Result<HashMap<u16, i32>> {
    let mut values = HashMap::with_capacity(descs.len());
    for d in descs {
        match link.request_ok(Request::ParamGet(d.id), REQ_T) {
            Ok(Response::ParamValue { id, value }) if id == d.id => {
                values.insert(id, value);
            }
            Ok(_) | Err(Error::Nack(_)) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(values)
}

struct Worker<S> {
    src: S,
    flash_env: FlashEnv,
    flashing: Arc<AtomicUsize>,
    state: MutableStateFlow<ConnState>,
    status: MutableStateFlow<Option<Status>>,
    events: Channel<Event>,
    rx: Receiver<Command>,
    page: Page,
    last_port: Option<String>,
    conn: Option<Conn>,
    next_find: Instant,
}

impl<S: DeviceSource> Worker<S> {
    fn run(mut self) {
        loop {
            if self.conn.is_none() && Instant::now() >= self.next_find {
                self.try_connect();
                self.next_find = Instant::now() + FIND_EVERY;
            }
            match self.rx.recv_timeout(self.wait_time()) {
                Ok(cmd) => {
                    if !self.handle(cmd) {
                        return;
                    }
                    // Kuyrukta bekleyenler de alınır: aynı id'ye gelen Set'ler birleşir.
                    loop {
                        match self.rx.try_recv() {
                            Ok(cmd) => {
                                if !self.handle(cmd) {
                                    return;
                                }
                            }
                            Err(TryRecvError::Empty) => break,
                            Err(TryRecvError::Disconnected) => break,
                        }
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    self.quit();
                    return;
                }
            }
            self.poll_status();
            self.flush_sets(false);
        }
    }

    /// Bir sonraki işe kadar (en fazla `TICK`) beklenecek süre.
    fn wait_time(&self) -> Duration {
        let now = Instant::now();
        let mut wait = TICK;
        match &self.conn {
            None => wait = wait.min(self.next_find.saturating_duration_since(now)),
            Some(c) => {
                for id in c.pending.keys() {
                    if let Some(t) = c.last_sent.get(id) {
                        wait = wait.min((*t + SET_GAP).saturating_duration_since(now));
                    } else {
                        wait = Duration::ZERO;
                    }
                }
            }
        }
        wait
    }

    fn emit(&self, e: Event) {
        let _ = self.events.try_send(e);
    }

    fn publish(&self) {
        if let Some(c) = &self.conn {
            self.state.set_value(ConnState::Connected(c.c.clone()));
        }
    }

    /// Bağlantıyı bırakır ve aramaya döner. Kopuk bağlantıda `CONFIG_EXIT` hemen başarısız
    /// olur (picolink ölü bağlantıda beklemez).
    fn lose(&mut self) {
        if let Some(mut conn) = self.conn.take() {
            drop(conn.session.take());
        }
        self.status.set_value(None);
        self.state.set_value(ConnState::NotFound);
        self.next_find = Instant::now() + FIND_EVERY;
    }

    // ---- bağlanma

    fn try_connect(&mut self) {
        let ports = self.src.find_all();
        let Some(port) = ports.first().cloned() else {
            self.state.set_value(ConnState::NotFound);
            return;
        };
        self.last_port = Some(port.clone());
        let others = ports.len() - 1;
        // Konuşmayan kart her saniye yeniden denenir; şerit "Bağlanıyor…" ile titremesin.
        let quiet = matches!(
            self.state.value(),
            ConnState::Incompatible { port: ref p, .. } | ConnState::NoPermission(ref p) if *p == port
        );
        if !quiet {
            self.state.set_value(ConnState::Connecting(port.clone()));
        }
        match self.connect(&port, others) {
            Ok(conn) => {
                self.conn = Some(conn);
                self.publish();
            }
            Err(ConnectFail::NoPermission) => self.state.set_value(ConnState::NoPermission(port)),
            Err(ConnectFail::Incompatible(reason)) => {
                self.state.set_value(ConnState::Incompatible { port, reason })
            }
            Err(ConnectFail::Other) => self.state.set_value(ConnState::NotFound),
        }
    }

    fn connect(&mut self, port: &str, others: usize) -> Result<Conn, ConnectFail> {
        let link = self.src.open(port).map_err(|e| {
            if is_permission(&e) {
                ConnectFail::NoPermission
            } else {
                ConnectFail::Other
            }
        })?;
        // HELLO'dan önce abone olunur: ilk STATUS kaçmasın.
        let status_rx = link.status_rx();
        let info = match link.hello(HELLO_T) {
            Ok(i) => i,
            Err(e @ (Error::ProtoMismatch { .. } | Error::Timeout)) => {
                return Err(ConnectFail::Incompatible(error_text(&e)))
            }
            Err(_) => return Err(ConnectFail::Other),
        };
        let descs = read_descs(&link, info.param_count).map_err(|_| ConnectFail::Other)?;
        let values = read_values(&link, &descs).map_err(|_| ConnectFail::Other)?;
        if let Err(e) = link.request(Request::TelemetryRate(self.page.telemetry_hz()), REQ_T) {
            if is_lost(&e) {
                return Err(ConnectFail::Other);
            }
        }
        Ok(Conn {
            link,
            status_rx,
            session: None,
            c: Connected {
                others,
                port: port.to_string(),
                info,
                saved: values.clone(),
                card: CardParams { descs, values },
                saved_known: false,
                in_config: false,
            },
            first_status_pending: true,
            pending: BTreeMap::new(),
            last_sent: HashMap::new(),
        })
    }

    /// STATUS alıcısını boşaltır, sonuncusunu yayınlar; alıcı kapandıysa bağlantı koptu.
    fn poll_status(&mut self) {
        let Some(conn) = &mut self.conn else { return };
        let mut last = None;
        let mut lost = false;
        loop {
            match conn.status_rx.try_recv() {
                Ok(s) => last = Some(s),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    lost = true;
                    break;
                }
            }
        }
        if let Some(s) = last {
            if conn.first_status_pending {
                conn.first_status_pending = false;
                conn.c.saved_known = !s.unsaved_changes();
                self.publish();
            }
            self.status.set_value(Some(s));
        }
        if lost {
            self.lose();
        }
    }

    // ---- komutlar

    /// false: iş parçacığı biter.
    fn handle(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Set { id, value } => {
                if let Some(c) = &mut self.conn {
                    c.pending.insert(id, value);
                }
            }
            Command::Save => self.save(),
            Command::Revert => self.revert(),
            Command::Discard => {
                self.revert();
                self.leave();
            }
            Command::ResetDefaults => self.reset_defaults(),
            Command::LeaveSettings => self.leave(),
            Command::TelemetryFor(p) => {
                self.page = p;
                self.telemetry();
            }
            Command::ApplyProfile(order) => self.apply_profile(order),
            Command::Reboot => self.reboot(Request::Reboot),
            Command::Bootsel => self.reboot(Request::RebootBootsel),
            Command::Flash(path) => self.flash(&path),
            Command::Quit => {
                self.quit();
                return false;
            }
        }
        true
    }

    /// Ayar oturumu yoksa açar.
    fn ensure_session(&mut self) -> Result<(), Fail> {
        let Some(conn) = &mut self.conn else {
            return Err(Fail::Lost);
        };
        if conn.session.is_some() {
            return Ok(());
        }
        match ConfigSession::enter(conn.link.clone()) {
            Ok(s) => {
                conn.session = Some(s);
                conn.c.in_config = true;
                self.publish();
                Ok(())
            }
            Err(e) if is_lost(&e) => {
                self.lose();
                Err(Fail::Lost)
            }
            Err(e) => {
                let t = error_text(&e);
                self.emit(Event::ConfigDenied(t.clone()));
                Err(Fail::Denied(t))
            }
        }
    }

    /// Ayar modu gerektiren istek. Kart `NOT_IN_CONFIG` derse ayar moduna yeniden girip
    /// bir kez tekrar dener.
    fn config_request(&mut self, req: Request, timeout: Duration) -> Result<Response, Fail> {
        self.ensure_session()?;
        let mut retried = false;
        loop {
            let conn = self.conn.as_mut().ok_or(Fail::Lost)?;
            match conn.link.request_ok(req, timeout) {
                Ok(r) => return Ok(r),
                Err(Error::Nack(NackCode::NotInConfig)) if !retried => {
                    retried = true;
                    // Oturum (ve pinger'ı) yerinde kalır; kart yeniden ayar moduna alınır.
                    match conn.link.request_ok(Request::ConfigEnter, REQ_T) {
                        Ok(_) => continue,
                        Err(e) if is_lost(&e) => {
                            self.lose();
                            return Err(Fail::Lost);
                        }
                        Err(e) => {
                            conn.session = None;
                            conn.c.in_config = false;
                            self.publish();
                            let t = error_text(&e);
                            self.emit(Event::ConfigDenied(t.clone()));
                            return Err(Fail::Denied(t));
                        }
                    }
                }
                Err(e) if is_lost(&e) => {
                    self.lose();
                    return Err(Fail::Lost);
                }
                Err(e) => return Err(Fail::Err(e)),
            }
        }
    }

    /// Tek `PARAM_SET`; başarıda kartın bildirdiği değer `card.values`'a yazılır.
    fn set_one(&mut self, id: u16, value: i32) -> Result<i32, Fail> {
        let r = self.config_request(Request::ParamSet(id, value), REQ_T)?;
        let v = match r {
            Response::ParamValue { id: rid, value: v } if rid == id => v,
            _ => value,
        };
        if let Some(conn) = &mut self.conn {
            conn.c.card.values.insert(id, v);
            conn.first_status_pending = false;
        }
        Ok(v)
    }

    fn old_value(&self, id: u16, fallback: i32) -> i32 {
        self.conn
            .as_ref()
            .and_then(|c| c.c.card.values.get(&id).copied())
            .unwrap_or(fallback)
    }

    /// Zamanı gelen (ya da `force` ise bütün) bekleyen `Set`'leri gönderir.
    fn flush_sets(&mut self, force: bool) {
        loop {
            let Some(conn) = &mut self.conn else { return };
            let now = Instant::now();
            let due = conn.pending.iter().find(|(id, _)| {
                force
                    || conn
                        .last_sent
                        .get(id)
                        .is_none_or(|t| now.duration_since(*t) >= SET_GAP)
            });
            let Some((&id, &value)) = due else { return };
            conn.pending.remove(&id);
            conn.last_sent.insert(id, now);
            let old = self.old_value(id, value);
            match self.set_one(id, value) {
                Ok(v) => {
                    self.publish();
                    self.emit(Event::SetApplied {
                        id,
                        requested: value,
                        value: v,
                    });
                }
                Err(Fail::Lost) => return,
                Err(f) => {
                    self.emit(Event::SetRejected {
                        id,
                        old,
                        reason: f.text(),
                    });
                    self.publish();
                }
            }
        }
    }

    fn drop_pending(&mut self) {
        if let Some(c) = &mut self.conn {
            c.pending.clear();
        }
    }

    fn mark_saved(&mut self) {
        if let Some(conn) = &mut self.conn {
            conn.c.saved = conn.c.card.values.clone();
            conn.c.saved_known = true;
            conn.first_status_pending = false;
        }
        self.publish();
    }

    fn save(&mut self) {
        self.flush_sets(true);
        if self.conn.is_none() {
            self.emit(Event::SaveFailed(not_connected()));
            return;
        }
        match self.config_request(Request::Save, SAVE_T) {
            Ok(_) => {
                self.mark_saved();
                self.emit(Event::Saved);
            }
            Err(f) => self.emit(Event::SaveFailed(f.text())),
        }
    }

    /// Kayıtlı değerlere döner: biliniyorsa farklı olanları gönderir, bilinmiyorsa kartı
    /// yeniden başlatır (kart açılışta flash'takileri yükler).
    fn revert(&mut self) {
        self.drop_pending();
        let Some(conn) = &self.conn else { return };
        if !conn.c.saved_known {
            self.reboot(Request::Reboot);
            return;
        }
        let card = &conn.c.card;
        let items: Vec<DiffItem> = card
            .descs
            .iter()
            .filter_map(|d| {
                let cur = *card.values.get(&d.id)?;
                let saved = *conn.c.saved.get(&d.id)?;
                (cur != saved).then(|| DiffItem::Change {
                    name: d.name.clone(),
                    id: d.id,
                    card: cur,
                    profile: saved,
                })
            })
            .collect();
        let order = apply_order(&items, card);
        for (id, v) in order {
            let old = self.old_value(id, v);
            match self.set_one(id, v) {
                Ok(_) => {}
                Err(Fail::Lost) => return,
                Err(f) => self.emit(Event::SetRejected {
                    id,
                    old,
                    reason: f.text(),
                }),
            }
        }
        self.publish();
    }

    /// Ayar oturumundan çıkar (`CONFIG_EXIT`).
    fn leave(&mut self) {
        self.flush_sets(true);
        let Some(conn) = &mut self.conn else { return };
        let Some(s) = conn.session.take() else { return };
        conn.c.in_config = false;
        let r = s.exit();
        self.publish();
        if let Err(e) = r {
            if is_lost(&e) {
                self.lose();
            }
        }
    }

    fn reset_defaults(&mut self) {
        self.drop_pending();
        if self.conn.is_none() {
            return;
        }
        match self.config_request(Request::ResetDefaults, SAVE_T) {
            Ok(_) => {}
            Err(Fail::Err(e)) => {
                self.emit(Event::Info(error_text(&e)));
                return;
            }
            Err(_) => return,
        }
        let Some(conn) = &mut self.conn else { return };
        match read_values(&conn.link, &conn.c.card.descs) {
            Ok(values) => {
                conn.c.card.values = values;
                conn.first_status_pending = false;
                self.publish();
            }
            Err(e) if is_lost(&e) => self.lose(),
            Err(e) => self.emit(Event::Info(error_text(&e))),
        }
    }

    fn telemetry(&mut self) {
        let Some(conn) = &self.conn else { return };
        let hz = self.page.telemetry_hz();
        if let Err(e) = conn.link.request(Request::TelemetryRate(hz), REQ_T) {
            if is_lost(&e) {
                self.lose();
            }
        }
    }

    /// `REBOOT` / `REBOOT_BOOTSEL`. Kart onayladıktan sonra bağlantının düşmesi ya da
    /// yanıtın gelmemesi başarı sayılır; ardından bağlantı bırakılır ve arama sürer.
    fn reboot(&mut self, req: Request) {
        self.drop_pending();
        if self.conn.is_none() {
            return;
        }
        match self.config_request(req, REQ_T) {
            Ok(Response::Ack) | Err(Fail::Lost) | Err(Fail::Err(Error::Timeout)) => {}
            Ok(r) => {
                self.emit(Event::Info(error_text(&Error::Unexpected(r))));
                return;
            }
            Err(Fail::Denied(_)) => return,
            Err(f) => {
                self.emit(Event::Info(f.text()));
                return;
            }
        }
        if self.conn.is_some() {
            self.lose();
        }
    }

    fn apply_profile(&mut self, order: Vec<(u16, i32)>) {
        self.flush_sets(true);
        if self.conn.is_none() {
            self.emit(Event::Info(not_connected()));
            return;
        }
        match self.ensure_session() {
            Ok(()) => {}
            Err(Fail::Lost) => {
                self.emit(Event::Info(profile_lost()));
                return;
            }
            // ConfigDenied yayınlandı; hiçbir şey gönderilmedi.
            Err(_) => return,
        }
        let mut applied = 0;
        let mut rejected = Vec::new();
        for (id, v) in order {
            match self.set_one(id, v) {
                Ok(_) => applied += 1,
                Err(Fail::Lost) => {
                    self.emit(Event::Info(profile_lost()));
                    return;
                }
                Err(f) => rejected.push((id, f.text())),
            }
        }
        self.publish();
        if !rejected.is_empty() {
            self.emit(Event::ProfileResult {
                applied,
                rejected,
                saved: false,
            });
            return;
        }
        match self.config_request(Request::Save, SAVE_T) {
            Ok(_) => {
                self.mark_saved();
                self.emit(Event::ProfileResult {
                    applied,
                    rejected,
                    saved: true,
                });
            }
            Err(Fail::Lost) => self.emit(Event::Info(profile_lost())),
            Err(f) => {
                self.emit(Event::SaveFailed(f.text()));
                self.emit(Event::ProfileResult {
                    applied,
                    rejected,
                    saved: false,
                });
            }
        }
    }

    /// Bağlantı ve oturum bırakılır, güncelleme bu iş parçacığında yürür, sonra arama sürer.
    fn flash(&mut self, path: &Path) {
        self.drop_pending();
        if let Some(mut conn) = self.conn.take() {
            if let Some(s) = conn.session.take() {
                let _ = s.exit();
            }
        }
        self.status.set_value(None);
        self.state.set_value(ConnState::NotFound);
        let events = self.events.clone();
        let port = self.last_port.clone();
        let r = flash_firmware(path, port.as_deref(), &mut self.flash_env, &mut |s| {
            let _ = events.try_send(Event::Flash(s));
        });
        // Sayaç: bu güncelleme bitti; kuyrukta başka `Flash` varsa hâlâ sürüyor sayılır.
        self.flashing.fetch_sub(1, Ordering::SeqCst);
        self.emit(Event::FlashDone(r.map(|d| d.fw_version).map_err(|e| {
            match e {
                Error::ProtoMismatch { .. } => FlashFail::Mismatch(flash_error_text(&e)),
                e => FlashFail::Failed(flash_error_text(&e)),
            }
        })));
        self.next_find = Instant::now();
    }

    /// Bekleyen değerler gönderilir, oturum varsa `CONFIG_EXIT`.
    fn quit(&mut self) {
        self.flush_sets(true);
        if let Some(mut conn) = self.conn.take() {
            if let Some(s) = conn.session.take() {
                let _ = s.exit();
            }
        }
    }
}
