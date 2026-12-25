use picolink::crc::{crc16_ccitt, crc32_ieee};
use picolink::frame::{encode_frame, FrameDecoder};

struct Vector {
    name: String,
    ty: u8,
    seq: u8,
    payload: Vec<u8>,
    encoded: Vec<u8>,
}

fn unhex(s: &str) -> Vec<u8> {
    let s = s.trim();
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn vectors() -> Vec<Vector> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../test/vectors/frames.txt");
    let text = std::fs::read_to_string(path).expect("frames.txt");
    let mut v = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        assert_eq!(f.len(), 5, "bad line: {line}");
        v.push(Vector {
            name: f[0].trim().to_string(),
            ty: f[1].trim().parse().unwrap(),
            seq: f[2].trim().parse().unwrap(),
            payload: unhex(f[3]),
            encoded: unhex(f[4]),
        });
    }
    assert!(v.len() >= 9);
    v
}

#[test]
fn crc_check_values() {
    assert_eq!(crc16_ccitt(b"123456789"), 0x29B1);
    assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
}

#[test]
fn vectors_encode() {
    for v in vectors() {
        assert_eq!(encode_frame(v.ty, v.seq, &v.payload), v.encoded, "{}", v.name);
    }
}

#[test]
fn vectors_decode() {
    for v in vectors() {
        let mut d = FrameDecoder::new();
        let mut got = Vec::new();
        for &b in &v.encoded {
            if let Some(f) = d.push(b) {
                got.push(f);
            }
        }
        assert_eq!(got.len(), 1, "{}", v.name);
        assert_eq!(got[0].ty, v.ty, "{}", v.name);
        assert_eq!(got[0].seq, v.seq, "{}", v.name);
        assert_eq!(got[0].payload, v.payload, "{}", v.name);
        assert_eq!(d.errors(), 0, "{}", v.name);
    }
}

#[test]
fn decoder_garbage_then_valid() {
    let good = encode_frame(0x18, 9, &[]);
    let mut d = FrameDecoder::new();
    let mut frames = Vec::new();
    let garbage: Vec<u8> = (1..=200u32).map(|i| (i * 37 % 255 + 1) as u8).collect();
    for &b in garbage.iter().chain(&[0u8, 5, 5, 5, 0, 0xFF, 0]).chain(&good) {
        if let Some(f) = d.push(b) {
            frames.push(f);
        }
    }
    assert_eq!(frames.len(), 1);
    assert_eq!((frames[0].ty, frames[0].seq), (0x18, 9));
}

#[test]
fn decoder_bad_crc_counts_error() {
    let mut bad = encode_frame(0x01, 1, &[]);
    bad[2] ^= 0x10;
    let mut d = FrameDecoder::new();
    for &b in &bad {
        assert!(d.push(b).is_none());
    }
    assert_eq!(d.errors(), 1);
    // still in sync afterwards
    let good = encode_frame(0x01, 2, &[]);
    let n = good.iter().filter_map(|&b| d.push(b)).count();
    assert_eq!(n, 1);
}
