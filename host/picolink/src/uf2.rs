//! UF2 sanity check for RP2350 firmware images.
use crate::{Error, Result};

const MAGIC0: u32 = 0x0A32_4655;
const MAGIC1: u32 = 0x9E5D_5157;
const MAGIC_END: u32 = 0x0AB1_6F30;
const FLAG_FAMILY: u32 = 0x0000_2000;
/// RP2350 ARM secure.
pub const FAMILY_RP2350_ARM_S: u32 = 0xE48B_FF59;
/// Absolute (flash-erase helper) block family used in RP2350 images.
pub const FAMILY_ABSOLUTE: u32 = 0xE48B_FF57;

fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes(b[off..off + 4].try_into().unwrap())
}

/// Validate a UF2 image: 512-byte blocks with correct magics, only the two
/// allowed family ids, and at least one RP2350 (0xE48BFF59) block.
pub fn uf2_check(bytes: &[u8]) -> Result<()> {
    let bad = |m: String| Err(Error::Uf2(m));
    if bytes.is_empty() || !bytes.len().is_multiple_of(512) {
        return bad(format!("size {} is not a multiple of 512", bytes.len()));
    }
    let mut main = 0usize;
    for (n, blk) in bytes.as_chunks::<512>().0.iter().enumerate() {
        if rd32(blk, 0) != MAGIC0 || rd32(blk, 4) != MAGIC1 || rd32(blk, 508) != MAGIC_END {
            return bad(format!("block {n}: bad magic"));
        }
        if rd32(blk, 8) & FLAG_FAMILY == 0 {
            return bad(format!("block {n}: no family id"));
        }
        match rd32(blk, 28) {
            FAMILY_RP2350_ARM_S => main += 1,
            FAMILY_ABSOLUTE => {}
            f => return bad(format!("block {n}: wrong family 0x{f:08X}")),
        }
    }
    if main == 0 {
        return bad("no RP2350 (0xE48BFF59) blocks".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(family: u32) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        b[0..4].copy_from_slice(&MAGIC0.to_le_bytes());
        b[4..8].copy_from_slice(&MAGIC1.to_le_bytes());
        b[8..12].copy_from_slice(&FLAG_FAMILY.to_le_bytes());
        b[28..32].copy_from_slice(&family.to_le_bytes());
        b[508..512].copy_from_slice(&MAGIC_END.to_le_bytes());
        b
    }

    #[test]
    fn valid_images() {
        assert!(uf2_check(&block(FAMILY_RP2350_ARM_S)).is_ok());
        let mut v = block(FAMILY_ABSOLUTE);
        v.extend(block(FAMILY_RP2350_ARM_S));
        assert!(uf2_check(&v).is_ok());
    }

    #[test]
    fn wrong_family() {
        assert!(uf2_check(&block(0xE48B_FF56)).is_err()); // RP2040
        let mut v = block(FAMILY_RP2350_ARM_S);
        v.extend(block(0xE48B_FF5A));
        assert!(uf2_check(&v).is_err());
    }

    #[test]
    fn absolute_only_rejected() {
        assert!(uf2_check(&block(FAMILY_ABSOLUTE)).is_err());
    }

    #[test]
    fn bad_magic_and_size() {
        let mut b = block(FAMILY_RP2350_ARM_S);
        b[508] ^= 1;
        assert!(uf2_check(&b).is_err());
        let mut b = block(FAMILY_RP2350_ARM_S);
        b[0] ^= 1;
        assert!(uf2_check(&b).is_err());
        let b = block(FAMILY_RP2350_ARM_S);
        assert!(uf2_check(&b[..500]).is_err());
        assert!(uf2_check(&[]).is_err());
    }

    #[test]
    fn built_firmware_if_present() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../build");
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if e.path().extension().is_some_and(|x| x == "uf2") {
                    let bytes = std::fs::read(e.path()).unwrap();
                    uf2_check(&bytes).unwrap();
                }
            }
        }
    }
}
