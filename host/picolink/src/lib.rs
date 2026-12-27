//! Host-side library for the Pico RC controller USB protocol.
//!
//! The API is synchronous, returns [`Result`], and delivers STATUS frames
//! through a `std::sync::mpsc` channel fed by a background reader thread, so
//! a UI thread never has to block on the device.
pub mod cobs;
pub mod crc;
pub mod device;
pub mod drive;
pub mod flash;
pub mod frame;
pub mod link;
pub mod msg;
pub mod transport;
pub mod uf2;

pub use crc::{crc16_ccitt, crc32_ieee};
pub use device::{find_ports, trigger_1200_baud, PICO_PID, PICO_VID};
pub use drive::{copy_uf2, find_boot_drive, wait_for_boot_drive};
pub use flash::{flash_firmware, reboot_flow, FlashEnv, FlashStep};
pub use frame::{encode_frame, Frame, FrameDecoder};
pub use link::{check_proto, with_config, ConfigSession, Link};
pub use msg::{
    DeviceInfo, LinkState, NackCode, ParamDesc, ParamType, Request, Response, RxInfo, RxProto, SbusDiag, Status,
};
pub use transport::{fake, Transport};
pub use uf2::uf2_check;

/// Protocol major version this host speaks. A device reporting another
/// major version in DEVICE_INFO is refused ([`Error::ProtoMismatch`]);
/// minor versions only append fields and are accepted.
pub const PROTO_MAJOR: u8 = 1;

/// Errors returned by this crate.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serial port error: {0}")]
    Serial(#[from] serialport::Error),
    #[error("timed out waiting for the device")]
    Timeout,
    #[error("connection to the device was lost")]
    Disconnected,
    #[error("device refused the request: {0}")]
    Nack(NackCode),
    #[error("unexpected response: {0:?}")]
    Unexpected(Response),
    #[error("device speaks protocol {device}.x, this host speaks {host}.x")]
    ProtoMismatch { device: u8, host: u8 },
    #[error("invalid UF2 image: {0}")]
    Uf2(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;
