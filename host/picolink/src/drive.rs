//! Finding the RP2350 BOOTSEL mass-storage drive and copying a UF2 to it.
use crate::uf2::uf2_check;
use crate::{Error, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Label of the BOOTSEL drive.
pub const BOOT_LABEL: &str = "RP2350";

/// One parsed line of `lsblk -rno PATH,LABEL,MOUNTPOINT`.
#[derive(Debug, PartialEq, Eq)]
pub struct BlockDev {
    pub path: String,
    pub label: String,
    pub mountpoint: Option<String>,
}

/// lsblk `-r` escapes unusual characters as `\xNN`.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 4 <= b.len() && b[i + 1] == b'x' {
            if let Ok(v) = u8::from_str_radix(&s[i + 2..i + 4], 16) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse `lsblk -rno PATH,LABEL,MOUNTPOINT` output (fields separated by single
/// spaces; empty fields leave consecutive spaces).
pub fn parse_lsblk(out: &str) -> Vec<BlockDev> {
    out.lines()
        .filter_map(|l| {
            let mut it = l.split(' ');
            let path = it.next().filter(|p| !p.is_empty())?;
            let label = unescape(it.next().unwrap_or(""));
            let mp = unescape(it.next().unwrap_or(""));
            Some(BlockDev {
                path: unescape(path),
                label,
                mountpoint: (!mp.is_empty()).then_some(mp),
            })
        })
        .collect()
}

/// True if `root` contains an `INFO_UF2.TXT` mentioning RP2350.
pub fn is_boot_drive(root: &Path) -> bool {
    std::fs::read_to_string(root.join("INFO_UF2.TXT"))
        .map(|t| t.contains(BOOT_LABEL))
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn find_boot_drive_impl() -> Option<PathBuf> {
    use std::process::Command;
    let out = Command::new("lsblk")
        .args(["-rno", "PATH,LABEL,MOUNTPOINT"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let dev = parse_lsblk(&text).into_iter().find(|d| d.label == BOOT_LABEL)?;
    if let Some(mp) = dev.mountpoint {
        return Some(PathBuf::from(mp));
    }
    let m = Command::new("udisksctl")
        .args(["mount", "-b", &dev.path])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&m.stdout);
    // "Mounted /dev/sdb1 at /run/media/user/RP2350."
    let at = s.split(" at ").nth(1)?;
    Some(PathBuf::from(at.trim().trim_end_matches('.')))
}

#[cfg(target_os = "windows")]
fn find_boot_drive_impl() -> Option<PathBuf> {
    ('A'..='Z')
        .map(|c| PathBuf::from(format!("{c}:\\")))
        .find(|p| is_boot_drive(p))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn find_boot_drive_impl() -> Option<PathBuf> {
    let p = PathBuf::from("/Volumes").join(BOOT_LABEL);
    is_boot_drive(&p).then_some(p)
}

/// Find (mounting if necessary on Linux) the RP2350 BOOTSEL drive.
pub fn find_boot_drive() -> Option<PathBuf> {
    find_boot_drive_impl()
}

/// Poll [`find_boot_drive`] until it appears or `timeout` elapses.
pub fn wait_for_boot_drive(timeout: Duration) -> Option<PathBuf> {
    let end = Instant::now() + timeout;
    loop {
        if let Some(p) = find_boot_drive() {
            return Some(p);
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Validate a UF2 file and copy it onto the boot drive. The device reboots
/// by itself once the copy completes (the drive may vanish mid-copy, which
/// is not treated as an error after the write finished).
pub fn copy_uf2(uf2: &Path, drive: &Path) -> Result<()> {
    let bytes = std::fs::read(uf2)?;
    uf2_check(&bytes)?;
    let name = uf2
        .file_name()
        .ok_or_else(|| Error::Other("UF2 path has no file name".into()))?;
    std::fs::write(drive.join(name), &bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsblk_parsing() {
        let t = "/dev/sda \n/dev/sda1 RP2350 /run/media/u/RP2350\n/dev/sdb1 RP2350 \n/dev/sdc1 My\\x20Disk /mnt/a\\x20b\n";
        let v = parse_lsblk(t);
        assert_eq!(v.len(), 4);
        assert_eq!(v[0].label, "");
        assert_eq!(v[1].mountpoint.as_deref(), Some("/run/media/u/RP2350"));
        assert_eq!(v[2].label, "RP2350");
        assert_eq!(v[2].mountpoint, None);
        assert_eq!(v[3].label, "My Disk");
        assert_eq!(v[3].mountpoint.as_deref(), Some("/mnt/a b"));
    }

    #[test]
    fn boot_drive_marker() {
        let d = std::env::temp_dir().join(format!("picolink-drv-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(!is_boot_drive(&d));
        std::fs::write(d.join("INFO_UF2.TXT"), "Model: Raspberry Pi RP2350\n").unwrap();
        assert!(is_boot_drive(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
