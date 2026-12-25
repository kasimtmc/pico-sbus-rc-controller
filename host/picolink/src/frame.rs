//! Frame layer: `type | seq | payload | crc16le`, COBS-coded, 0x00 terminated.
use crate::cobs::{cobs_decode, cobs_encode};
use crate::crc::crc16_ccitt;

pub const MAX_PAYLOAD: usize = 512;
const MIN_RAW: usize = 4;
const MAX_RAW: usize = MAX_PAYLOAD + 4;
const MAX_COBS: usize = MAX_RAW + MAX_RAW / 254 + 1;

/// A decoded frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub ty: u8,
    pub seq: u8,
    pub payload: Vec<u8>,
}

/// Encode a frame to wire bytes (including the trailing 0x00).
///
/// Panics if `payload` is longer than [`MAX_PAYLOAD`].
pub fn encode_frame(ty: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
    assert!(payload.len() <= MAX_PAYLOAD, "payload too long");
    let mut raw = Vec::with_capacity(payload.len() + 4);
    raw.push(ty);
    raw.push(seq);
    raw.extend_from_slice(payload);
    let crc = crc16_ccitt(&raw);
    raw.extend_from_slice(&crc.to_le_bytes());
    let mut out = cobs_encode(&raw);
    out.push(0);
    out
}

/// Incremental byte-stream decoder; resynchronises on every 0x00.
#[derive(Debug, Default)]
pub struct FrameDecoder {
    buf: Vec<u8>,
    overflow: bool,
    errors: u32,
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of discarded (malformed / bad CRC) frames so far.
    pub fn errors(&self) -> u32 {
        self.errors
    }

    /// Feed one byte; returns a frame when a valid one completes.
    pub fn push(&mut self, b: u8) -> Option<Frame> {
        if b != 0 {
            if self.buf.len() < MAX_COBS {
                self.buf.push(b);
            } else {
                self.overflow = true;
            }
            return None;
        }
        let overflow = self.overflow;
        let data = std::mem::take(&mut self.buf);
        self.overflow = false;
        if data.is_empty() && !overflow {
            return None;
        }
        let raw = if overflow { None } else { cobs_decode(&data) };
        let raw = match raw {
            Some(r) if r.len() >= MIN_RAW && r.len() <= MAX_RAW => r,
            _ => {
                self.errors += 1;
                return None;
            }
        };
        let n = raw.len();
        let want = u16::from_le_bytes([raw[n - 2], raw[n - 1]]);
        if crc16_ccitt(&raw[..n - 2]) != want {
            self.errors += 1;
            return None;
        }
        Some(Frame { ty: raw[0], seq: raw[1], payload: raw[2..n - 2].to_vec() })
    }
}
