//! Consistent Overhead Byte Stuffing.

/// Encode `data` (no trailing delimiter is added).
pub fn cobs_encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 254 + 2);
    let mut blk: Vec<u8> = Vec::with_capacity(254);
    for &b in data {
        if b == 0 {
            out.push(blk.len() as u8 + 1);
            out.append(&mut blk);
        } else {
            blk.push(b);
            if blk.len() == 254 {
                out.push(255);
                out.append(&mut blk);
            }
        }
    }
    out.push(blk.len() as u8 + 1);
    out.append(&mut blk);
    out
}

/// Decode a COBS block (without the 0x00 delimiter). `None` if malformed.
pub fn cobs_decode(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let code = data[i] as usize;
        i += 1;
        if code == 0 {
            return None;
        }
        let run = code - 1;
        if i + run > data.len() {
            return None;
        }
        out.extend_from_slice(&data[i..i + run]);
        i += run;
        if code != 0xFF && i < data.len() {
            out.push(0);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        for n in [0usize, 1, 253, 254, 255, 600] {
            let d: Vec<u8> = (0..n).map(|i| (i % 3) as u8).collect();
            assert_eq!(cobs_decode(&cobs_encode(&d)).unwrap(), d);
        }
    }

    #[test]
    fn rejects_truncated() {
        assert!(cobs_decode(&[5, 1, 2]).is_none());
        assert!(cobs_decode(&[0]).is_none());
    }
}
