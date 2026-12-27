//! `picoctl`: komut satırından Pico RC kontrolcüsünü okur, ayarlar ve yükler.
use clap::{Parser, Subcommand};
use picolink::{
    find_ports, flash_firmware, reboot_flow, with_config, DeviceInfo, Error, FlashEnv, FlashStep,
    Link, NackCode, ParamDesc, ParamType, Request, Response, Status,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

const T: Duration = Duration::from_millis(1000);

#[derive(Parser)]
#[command(name = "picoctl", version, about = "Pico RC kontrolcüsü komut satırı aracı")]
struct Cli {
    /// Seri port (verilmezse VID/PID ile otomatik bulunur)
    #[arg(long, short)]
    port: Option<String>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Cihaz bilgisini göster
    Info,
    /// Canlı durum satırlarını izle (Ctrl+C ile çık)
    Status,
    /// Tüm parametreleri listele
    Params,
    /// Bir parametreyi oku
    Get { name: String },
    /// Bir parametreyi RAM'de değiştir (kalıcı olması için `save`)
    Set { name: String, value: String },
    /// Ayarları flash'a kaydet
    Save,
    /// Varsayılan ayarları yükle (kalıcı olması için `save`)
    Defaults,
    /// Kartı yeniden başlat
    Reboot,
    /// Kartı BOOTSEL moduna al
    Bootsel,
    /// UF2 dosyasını karta yükle
    Flash { uf2: PathBuf },
}

// ---------------------------------------------------------------- yardımcılar

/// Metni parametre tipine göre sayıya çevirir. `rgb` için `#RRGGBB`,
/// `bool` için `true`/`false`.
fn parse_value(ty: ParamType, s: &str) -> Result<i32, String> {
    let s = s.trim();
    let bad = || format!("geçersiz değer: '{s}'");
    let int = |lo: i64, hi: i64| -> Result<i32, String> {
        let v: i64 = s.parse().map_err(|_| bad())?;
        if v < lo || v > hi {
            return Err(format!("{v} aralık dışı ({lo}..{hi})"));
        }
        Ok(v as i32)
    };
    match ty {
        ParamType::Bool => match s.to_ascii_lowercase().as_str() {
            "true" | "1" => Ok(1),
            "false" | "0" => Ok(0),
            _ => Err(format!("geçersiz değer: '{s}' (true ya da false yaz)")),
        },
        ParamType::U8 => int(0, 255),
        ParamType::I16 => int(-32768, 32767),
        ParamType::U16 => int(0, 65535),
        ParamType::Rgb => {
            let h = s.strip_prefix('#').ok_or_else(|| format!("renk '#RRGGBB' biçiminde olmalı: '{s}'"))?;
            if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!("renk '#RRGGBB' biçiminde olmalı: '{s}'"));
            }
            Ok(i32::from_str_radix(h, 16).unwrap())
        }
        ParamType::Other(t) => Err(format!("bilinmeyen parametre tipi: {t}")),
    }
}

/// Sayıyı parametre tipine göre okunur metne çevirir.
fn format_value(ty: ParamType, v: i32) -> String {
    match ty {
        ParamType::Bool => (if v != 0 { "true" } else { "false" }).to_string(),
        ParamType::Rgb => format!("#{:06X}", v as u32 & 0xFF_FFFF),
        _ => v.to_string(),
    }
}

/// v0.1.1 firmware'inin debug satırıyla alan alan aynı biçim; sonuna `cfg=`
/// (ayar modunda 1) eklenir.
fn format_status_line(s: &Status) -> String {
    use picolink::LinkState;
    let link = match s.link {
        LinkState::Ok => "OK",
        LinkState::Failsafe => "FAILSAFE",
        _ => "NONE",
    };
    let ch: Vec<String> = s.ch.iter().map(|c| c.to_string()).collect();
    let turn = match s.turn {
        t if t < 0 => 'L',
        t if t > 0 => 'R',
        _ => '-',
    };
    let sbus = match s.sbus {
        // sağlam bayt / hatalı bayt / geçerli paket (firmware 0.2.2+)
        Some(d) => format!(" sbus={}/{}/{}", d.bytes, d.errors, d.frames),
        None => String::new(),
    };
    let rx = match s.rx {
        // alıcı protokolü, pil (V), kart sıcaklığı (°C) (firmware 0.3.0+)
        Some(x) => {
            let proto = match x.proto {
                picolink::RxProto::Sbus => "SBUS",
                picolink::RxProto::Ibus => "IBUS",
                _ => "NONE",
            };
            let batt = x.batt_mv.map_or("-".to_string(), |mv| format!("{}.{:02}", mv / 1000, mv % 1000 / 10));
            let t = x.temp_dc as i32;
            let sign = if t < 0 { "-" } else { "" };
            format!(" rx={proto} batt={batt} temp={sign}{}.{}", t.abs() / 10, t.abs() % 10)
        }
        None => String::new(),
    };
    format!(
        "link={} arm={} ch={} steer={} thr={} g1={} g2={} lights={} turn={} brake={} cfg={}{}{}",
        link,
        s.armed() as u8,
        ch.join(","),
        s.steer_us,
        s.throttle_us,
        s.gimbal_us[0],
        s.gimbal_us[1],
        s.headlights() as u8,
        turn,
        s.braking() as u8,
        s.config_mode() as u8,
        sbus,
        rx,
    )
}

fn nack_text(c: NackCode) -> &'static str {
    match c {
        NackCode::UnknownMsg => "bilinmeyen mesaj",
        NackCode::BadLen => "hatalı uzunluk",
        NackCode::BadId => "geçersiz parametre kimliği",
        NackCode::OutOfRange => "değer aralık dışı",
        NackCode::InvalidCombo => "parametreler birbiriyle uyumsuz (ör. min >= max)",
        NackCode::Armed => "araç arm durumda; önce gazı nötre getir",
        NackCode::NotInConfig => "cihaz ayar modunda değil",
        NackCode::FlashFail => "flash yazılamadı",
        NackCode::Other(_) => "bilinmeyen hata",
    }
}

fn err_text(e: &Error) -> String {
    match e {
        Error::Io(e) => format!("G/Ç hatası: {e}"),
        Error::Serial(e) => format!("seri port hatası: {e}"),
        Error::Timeout => "cihaz yanıt vermedi".into(),
        Error::Disconnected => "cihazla bağlantı koptu".into(),
        Error::Nack(c) => format!("cihaz reddetti: {} ({c})", nack_text(*c)),
        Error::Unexpected(r) => format!("beklenmeyen yanıt: {r:?}"),
        Error::ProtoMismatch { device, host } => format!(
            "protokol sürümü uyumsuz: kart {device}.x, picoctl {host}.x konuşuyor \
             (picoctl'ü ya da firmware'i güncelle)"
        ),
        Error::Uf2(m) => format!("geçersiz UF2 dosyası: {m}"),
        Error::Other(m) => m.clone(),
    }
}

// ------------------------------------------------------------------ bağlantı

fn pick_port(cli: &Cli) -> Result<String, String> {
    if let Some(p) = &cli.port {
        return Ok(p.clone());
    }
    find_ports().into_iter().next().ok_or_else(|| {
        "Pico bulunamadı (USB bağlı mı? --port ile elle belirtebilirsin; \
         izin sorunu için README'deki seri port notuna bak)"
            .to_string()
    })
}

/// Portu açar ve HELLO ile protokol ana sürümünü denetler: uyumsuz kartla hiçbir
/// komut (durum okuma dahil) konuşulmaz.
fn connect(cli: &Cli) -> Result<(Link, DeviceInfo), String> {
    let port = pick_port(cli)?;
    let link = Link::open(&port).map_err(|e| format!("{port} açılamadı: {}", err_text(&e)))?;
    let info = link.hello(T).map_err(|e| err_text(&e))?;
    Ok((link, info))
}

/// Açılışta `PARAM_DESC` taraması: ad -> kimlik eşlemesi için.
fn scan_params(link: &Link, count: u16) -> Result<Vec<ParamDesc>, String> {
    (0..count)
        .map(|i| match link.request_ok(Request::ParamDescGet(i), T) {
            Ok(Response::ParamDesc(d)) => Ok(d),
            Ok(r) => Err(err_text(&Error::Unexpected(r))),
            Err(e) => Err(err_text(&e)),
        })
        .collect()
}

fn find_param<'a>(params: &'a [ParamDesc], name: &str) -> Result<&'a ParamDesc, String> {
    params
        .iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("bilinmeyen parametre: '{name}' (liste için: picoctl params)"))
}

fn get_value(link: &Link, id: u16) -> Result<i32, String> {
    match link.request_ok(Request::ParamGet(id), T) {
        Ok(Response::ParamValue { value, .. }) => Ok(value),
        Ok(r) => Err(err_text(&Error::Unexpected(r))),
        Err(e) => Err(err_text(&e)),
    }
}

/// `Reboot`/`RebootBootsel`'i ayar modunda gönderir (akış picolink'te).
fn reboot_in_config(link: &Link, req: Request) -> Result<(), String> {
    reboot_flow(|r| link.request(r, T), req).map_err(|e| err_text(&e))
}

// -------------------------------------------------------------------- komutlar

fn run(cli: &Cli) -> Result<(), String> {
    match &cli.cmd {
        Cmd::Flash { uf2 } => flash(cli, uf2),
        Cmd::Info => {
            let (_link, d) = connect(cli)?;
            println!("Firmware : {}", d.fw_version);
            println!("Kart     : {}", d.board);
            println!("Protokol : {}.{}", d.proto_major, d.proto_minor);
            println!("Parametre: {}", d.param_count);
            println!(
                "Açılış   : {}",
                if d.reset_reason == 1 { "watchdog sıfırlaması" } else { "normal" }
            );
            Ok(())
        }
        Cmd::Status => {
            let (link, _) = connect(cli)?;
            let rx = link.status_rx();
            loop {
                match rx.recv_timeout(Duration::from_secs(3)) {
                    Ok(s) => println!("{}", format_status_line(&s)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                        return Err("durum paketi gelmiyor (telemetri kapalı olabilir)".into())
                    }
                    Err(_) => return Err(err_text(&Error::Disconnected)),
                }
            }
        }
        Cmd::Params => {
            let (link, d) = connect(cli)?;
            for p in scan_params(&link, d.param_count)? {
                let v = get_value(&link, p.id)?;
                println!(
                    "{:<20} = {:<9} (varsayılan {}, aralık {}..{})",
                    p.name,
                    format_value(p.ty, v),
                    format_value(p.ty, p.default),
                    format_value(p.ty, p.min),
                    format_value(p.ty, p.max)
                );
            }
            Ok(())
        }
        Cmd::Get { name } => {
            let (link, d) = connect(cli)?;
            let params = scan_params(&link, d.param_count)?;
            let p = find_param(&params, name)?;
            println!("{}", format_value(p.ty, get_value(&link, p.id)?));
            Ok(())
        }
        Cmd::Set { name, value } => {
            let (link, d) = connect(cli)?;
            let params = scan_params(&link, d.param_count)?;
            let p = find_param(&params, name)?;
            let v = parse_value(p.ty, value)?;
            if v < p.min || v > p.max {
                return Err(format!(
                    "{name}: {} aralık dışı ({}..{})",
                    format_value(p.ty, v),
                    format_value(p.ty, p.min),
                    format_value(p.ty, p.max)
                ));
            }
            let id = p.id;
            let ty = p.ty;
            let got = with_config(&link, |l| match l.request_ok(Request::ParamSet(id, v), T)? {
                Response::ParamValue { value, .. } => Ok(value),
                r => Err(Error::Unexpected(r)),
            })
            .map_err(|e| err_text(&e))?;
            println!("{name} = {} (kaydetmek için: picoctl save)", format_value(ty, got));
            Ok(())
        }
        Cmd::Save => simple_config(cli, Request::Save, "Ayarlar flash'a kaydedildi"),
        Cmd::Defaults => simple_config(
            cli,
            Request::ResetDefaults,
            "Varsayılanlar yüklendi (kalıcı olması için: picoctl save)",
        ),
        Cmd::Reboot => {
            let (link, _) = connect(cli)?;
            reboot_in_config(&link, Request::Reboot)?;
            println!("Kart yeniden başlatılıyor");
            Ok(())
        }
        Cmd::Bootsel => {
            let (link, _) = connect(cli)?;
            reboot_in_config(&link, Request::RebootBootsel)?;
            println!("Kart BOOTSEL moduna geçiyor");
            Ok(())
        }
    }
}

fn simple_config(cli: &Cli, req: Request, msg: &str) -> Result<(), String> {
    let (link, _) = connect(cli)?;
    with_config(&link, |l| match l.request_ok(req, T)? {
        Response::Ack => Ok(()),
        r => Err(Error::Unexpected(r)),
    })
    .map_err(|e| err_text(&e))?;
    println!("{msg}");
    Ok(())
}

// ----------------------------------------------------------------------- flash

fn flash(cli: &Cli, uf2: &Path) -> Result<(), String> {
    let mut env = FlashEnv::real();
    let mut progress = |step: FlashStep| match step {
        FlashStep::Checking => {}
        FlashStep::EnteringBootselProtocol => {
            println!("Kart çalışıyor: protokolle BOOTSEL'e alınıyor")
        }
        FlashStep::EnteringBootsel1200 => println!(
            "Kart protokole yanıt vermedi ya da protokol sürümü uyumsuz: \
             1200 baud ile BOOTSEL'e alınıyor"
        ),
        FlashStep::WaitingForButton => {
            println!("BOOTSEL düğmesine basılı tutarak kartı tak (30 sn bekleniyor)")
        }
        FlashStep::WaitingForDrive => {}
        FlashStep::Copying(drive) => println!("Yükleniyor: {}", drive.display()),
        FlashStep::WaitingForBoard => println!("Yüklendi; kart yeniden başlıyor"),
        FlashStep::Done(d) => println!("Kart geri geldi: firmware {} ({})", d.fw_version, d.board),
    };
    flash_firmware(uf2, cli.port.as_deref(), &mut env, &mut progress).map(|_| ()).map_err(|e| match e {
        Error::ProtoMismatch { .. } => format!("yükleme tamam, kart geri geldi ama {}", err_text(&e)),
        e => err_text(&e),
    })
}

fn main() {
    let cli = Cli::parse();
    if let Err(m) = run(&cli) {
        eprintln!("HATA: {m}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use picolink::LinkState;

    #[test]
    fn proto_mismatch_text() {
        let t = err_text(&Error::ProtoMismatch { device: 2, host: 1 });
        assert!(t.contains('2') && t.contains('1'), "{t}");
    }

    #[test]
    fn parse_rgb_bool_ints() {
        assert_eq!(parse_value(ParamType::Rgb, "#FF0000"), Ok(0xFF0000));
        assert_eq!(parse_value(ParamType::Rgb, "#00ff7f"), Ok(0x00FF7F));
        assert_eq!(parse_value(ParamType::Bool, "true"), Ok(1));
        assert_eq!(parse_value(ParamType::Bool, "false"), Ok(0));
        assert_eq!(parse_value(ParamType::I16, "-20"), Ok(-20));
        assert_eq!(parse_value(ParamType::U16, "1500"), Ok(1500));
        assert_eq!(parse_value(ParamType::U8, "15"), Ok(15));
    }

    #[test]
    fn parse_rejects_bad_input() {
        assert!(parse_value(ParamType::U8, "256").is_err());
        assert!(parse_value(ParamType::U8, "-1").is_err());
        assert!(parse_value(ParamType::I16, "40000").is_err());
        assert!(parse_value(ParamType::U16, "abc").is_err());
        assert!(parse_value(ParamType::Bool, "maybe").is_err());
        assert!(parse_value(ParamType::Rgb, "FF0000").is_err());
        assert!(parse_value(ParamType::Rgb, "#FF00").is_err());
        assert!(parse_value(ParamType::Rgb, "#GG0000").is_err());
        assert!(parse_value(ParamType::Other(9), "1").is_err());
    }

    #[test]
    fn format_values() {
        assert_eq!(format_value(ParamType::Rgb, 0xFF0000), "#FF0000");
        assert_eq!(format_value(ParamType::Rgb, 0x0000AB), "#0000AB");
        assert_eq!(format_value(ParamType::Bool, 1), "true");
        assert_eq!(format_value(ParamType::Bool, 0), "false");
        assert_eq!(format_value(ParamType::I16, -20), "-20");
    }

    fn status(turn: i8, flags: u8, link: LinkState) -> Status {
        let mut ch = [0u16; 16];
        for (i, c) in ch.iter_mut().enumerate() {
            *c = 992 + i as u16;
        }
        Status {
            uptime_ms: 1,
            link,
            flags,
            turn,
            ch,
            steer_us: 1500,
            throttle_us: 1000,
            gimbal_us: [1500, 0],
            loop_max_us: 0,
            rx_crc_errors: 0,
            sbus: None,
            rx: None,
        }
    }

    #[test]
    fn status_line_matches_old_format() {
        // armed + headlights + braking
        let s = status(-1, 0b1101, LinkState::Ok);
        assert_eq!(
            format_status_line(&s),
            "link=OK arm=1 ch=992,993,994,995,996,997,998,999,1000,1001,1002,1003,1004,1005,1006,1007 \
             steer=1500 thr=1000 g1=1500 g2=0 lights=1 turn=L brake=1 cfg=0"
        );
        let s = status(1, 0b10, LinkState::Failsafe);
        let l = format_status_line(&s);
        assert!(l.starts_with("link=FAILSAFE arm=0 "));
        assert!(l.ends_with("lights=0 turn=R brake=0 cfg=1"));
        let l = format_status_line(&status(0, 0, LinkState::None));
        assert!(l.starts_with("link=NONE ") && l.contains(" turn=- "));
    }

    #[test]
    fn status_line_appends_sbus_counters() {
        let mut s = status(0, 0, LinkState::None);
        s.sbus = Some(picolink::SbusDiag { bytes: 250, errors: 12, frames: 10 });
        assert!(format_status_line(&s).ends_with(" cfg=0 sbus=250/12/10"));
    }

    #[test]
    fn status_line_appends_receiver_and_sensors() {
        use picolink::{RxInfo, RxProto};
        let mut s = status(0, 0, LinkState::None);
        s.sbus = Some(picolink::SbusDiag { bytes: 1, errors: 0, frames: 1 });
        s.rx = Some(RxInfo { proto: RxProto::Ibus, batt_mv: Some(7420), temp_dc: 351 });
        assert!(format_status_line(&s).ends_with(" sbus=1/0/1 rx=IBUS batt=7.42 temp=35.1"));
        s.rx = Some(RxInfo { proto: RxProto::None, batt_mv: None, temp_dc: -5 });
        assert!(format_status_line(&s).ends_with(" rx=NONE batt=- temp=-0.5"));
    }
}
