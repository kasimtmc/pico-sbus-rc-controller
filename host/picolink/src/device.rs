//! Locating the controller and kicking it into BOOTSEL.
use crate::Result;
use serialport::SerialPortType;
use std::time::Duration;

pub const PICO_VID: u16 = 0x2E8A;
pub const PICO_PID: u16 = 0x0009;

/// Serial ports whose USB ids match the controller (VID 0x2E8A, PID 0x0009).
pub fn find_ports() -> Vec<String> {
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            matches!(&p.port_type,
                SerialPortType::UsbPort(u) if u.vid == PICO_VID && u.pid == PICO_PID)
        })
        .map(|p| p.port_name)
        .collect()
}

/// Open the port at 1200 baud and close it again; pico_stdio_usb answers by
/// rebooting into BOOTSEL.
pub fn trigger_1200_baud(port: &str) -> Result<()> {
    let mut p = serialport::new(port, 1200)
        .timeout(Duration::from_millis(100))
        .open()?;
    let _ = p.write_data_terminal_ready(true);
    std::thread::sleep(Duration::from_millis(50));
    let _ = p.write_data_terminal_ready(false);
    std::thread::sleep(Duration::from_millis(50));
    drop(p);
    Ok(())
}
