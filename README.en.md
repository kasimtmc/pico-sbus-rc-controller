# Pico 2 SBUS RC Car Controller

[Türkçe](README.md) · **English**

**GitHub:** [kasimtmc/pico-sbus-rc-controller](https://github.com/kasimtmc/pico-sbus-rc-controller)
· **Download:** [latest release](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/latest)
· **License:** [GPL-3.0](LICENSE)

Raspberry Pi Pico 2 (RP2350) firmware that reads the radio channels from aSBUS/iBUS output 
and drives an RC car's steering servo, ESC, camera gimbal, four corner WS2812B
lights and a cooling fan.

![Wiring diagram](docs/baglanti-semasi.svg)

*The diagram labels are in Turkish; the pin table and the numbered notes below cover the same
information in English.*

## Features

- **SBUS input:** 100000 baud, 8E2. The signal is inverted on the pin itself, so no external
  inverter is needed. A frame is only accepted right after an inter-frame gap, so the garbage
  the O4 sends while booting cannot produce bogus frames.
- **iBUS input:** 115200 baud iBUS (14 channels) for FlySky receivers, on the same GP5 pin.
  The protocol is detected automatically: the board listens to SBUS and iBUS in turn in
  half-second windows, stays on the one that delivers valid frames, and searches again after
  2 seconds without signal. The `rx.protocol` setting can pin it to SBUS or iBUS.
- **iBUS sensor telemetry:** battery voltage and board temperature are sent to the receiver's
  SENS port (GP1, single wire); the values show up on the transmitter's screen.
- **Battery voltage:** measured through a voltage divider on GP26 (`batt.enabled`,
  `batt.ratio`); shown on the Status page, the Device page and the `picoctl status` line.
- **Steering and ESC:** 50 Hz, 1000–2000 µs. Per-channel trim, endpoints and reverse;
  separate forward and reverse throttle limits.
- **Gimbal:** two axes (CH7, CH8). The second axis is disabled for now and outputs no pulses.
- **Lights:** four corners, each a WS2812B chain on its own pin. Headlights, tail and brake
  lights, 1.5 Hz turn signals and hazard lights in failsafe.
- **Fan:** 5V fan cooling the O4 Air Unit Lite, driven through a MOSFET with 25 kHz PWM. In servo mode GP0 outputs a 50 Hz servo signal instead, like the Arduino Servo library, to drive a servo motor that keeps its board (e.g. the [SG90 cooler](hardware/sogutucu)) directly.
- **USB protocol and settings:** binary protocol over USB serial. Settings are changed at
  run time and saved to flash; the `picoctl` tool also shows live status.

## Safety behaviour

| Situation | Behaviour |
|---|---|
| Power-up | Servo and ESC get 1500 µs (neutral) first thing |
| Link | Established after 3 consecutive valid frames |
| Arming lock | The ESC gets 1500 µs until the throttle stick is seen at neutral (±50 µs); the same rule applies when the signal drops and comes back. Optional arm switch (`ch.arm`): when assigned, the lock opens only while the switch is in its upper position and closes at once when it drops |
| Failsafe | No valid frame for 100 ms, or the failsafe bit set: throttle 1500 µs, steering and gimbal centred, hazard lights on. iBUS has no failsafe bit: set the transmitter's failsafe to "no output" or to neutral throttle |
| Hang | If the main loop stalls for 100 ms the watchdog resets the board; PWM stops and the ESC falls back to its own failsafe |

Onboard LED: slow blink = no signal, solid = linked, fast blink = failsafe.

## Hardware

- Raspberry Pi Pico 2
- DJI O4 Air Unit Lite + DJI radio (for the SBUS output), or a FlySky receiver with iBUS output
- Optional: 0–25 V voltage sensor module (30k/7.5k divider) for battery measurement
- 2S LiPo, ESC (with 5V BEC), steering servo, gimbal servos
- Power distribution board (PDB): Matek Mini Power Hub V3.1 (distribution only on 2S)
- WS2812B LEDs, 74AHCT125 level shifter, 330 Ω resistors, 470–1000 µF capacitor
- 25–30 mm 5V fan, AO3400 N-MOSFET, 1N5819 diode, 100 Ω and 10 kΩ resistors

### Pins

| Function | Pico 2 pin | Physical pin | Channel |
|---|---|---|---|
| iBUS sensor line (SENS) | GP1 (PIO1) | 2 | — |
| SBUS / iBUS input | GP5 (UART1 RX) | 7 | — |
| Fan (MOSFET gate) | GP10 | 14 | — |
| Fan (servo board signal, servo mode) | GP0 | 1 | — |
| Gimbal 1 | GP12 | 16 | CH7 |
| Gimbal 2 (disabled) | GP13 | 17 | CH8 |
| Steering servo | GP14 | 19 | CH1 |
| ESC | GP15 | 20 | CH3 |
| LED front left / front right | GP16 / GP17 | 21 / 22 | — |
| LED rear left / rear right | GP18 / GP19 | 24 / 25 | — |
| Battery voltage (divider output) | GP26 (ADC0) | 31 | — |
| Lights (switch) | — | — | CH5 |
| Turn signals (3-position) | — | — | CH6 |

Detailed wiring, power distribution and fan driver (Turkish):
[docs/baglanti-semasi.md](docs/baglanti-semasi.md)

3D-printed enclosure for the PDB and Pico, with socket slots (Turkish): [hardware/kutu](hardware/kutu/README.md)

### Things to watch out for

The numbers match the red `[n]` markers in the diagram.

1. **Fan:** Put a 100 Ω series resistor between GP10 and the MOSFET gate, and 10 kΩ from gate to GND.
2. **Fan:** Fan + goes to the 5V rail, fan − to the MOSFET drain.
3. **Fan:** The MOSFET source goes to GND. If the fan does not spin, check 1–3 first.
4. **Fan:** The 1N5819 diode goes across the fan, reverse-biased: cathode to fan +, anode to fan −.
5. **O4 Air Unit Lite:** Input range is 3.7–13.2V. Power it straight from a 2S battery; 4S and
   above need a separate regulator. Measure the voltage on a flight controller's "DJI" pad
   before connecting.
6. **Pico VSYS:** Takes at most 5.5V. If the ESC's BEC is above 5V, use a separate 5V regulator
   for the Pico and the LEDs.
7. **Common GND:** The grounds of the ESC, Pico, servos, O4, 74AHCT125, LEDs and fan must all be
   tied together.
8. **Capacitors:** 470–1000 µF at the LED power input; 100 nF across the 74AHCT125's VCC–GND pins.
9. **74AHCT125:** The OE pins (1, 4, 10, 13) must go to GND, never left floating.
10. **LED data line:** Keep the 330 Ω resistors and the level shifter close to the LED input, and
    the data wire short.
11. **SBUS / iBUS:** Do not drive the receiver line while the Pico is unpowered. On a FlySky
    receiver, connect the **iBUS servo** output to GP5 and the SENS port to GP1 (don't mix them up).
12. **Current budget:** Servos, LEDs (40 % brightness) and fan together must stay within the BEC's
    capacity.
13. **O4 heating:** The unit overheats without propeller airflow. Use the fan and a heatsink, and
    mount it where the body gets airflow.
14. **Battery negative:** Inside the ESC, battery − and BEC − are common; the O4's power negative
    goes to the PDB − pad.
15. **Testing:** On first power-up and after any setting change, test with the wheels off the ground.
16. **PDB (Matek Mini Power Hub V3.1):** Input range is 9–26V (3S–6S). On 2S its 5V/12V BECs can't
    regulate, so use it only for pad distribution: battery → `Batt`, ESC and O4 → ESC pads; the
    5V rail stays on the ESC's BEC. On 3S the PDB's 5V output (3A) can power the Pico, LEDs and fan;
    the ESC's BEC stays on the servos, and the + leads of the two 5V sources are never joined.
    On 4S and above, power the O4 from the PDB's 12V output.

## Prebuilt firmware

To use it without building, download the latest release from the
[Releases](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/latest) page. v0.1.1 files:

| File | Purpose |
|---|---|
| [`pico-sbus-rc-controller-v0.1.1-pico2.uf2`](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/download/v0.1.1/pico-sbus-rc-controller-v0.1.1-pico2.uf2) | Flashing: drag and drop in BOOTSEL mode |
| `…-pico2.elf` | Debugging (debug probe, GDB) and `picotool load` |
| `…-pico2.bin` / `…-pico2.hex` | Raw image, for other flashing tools |
| `…-pico2.elf.map` | Memory layout (for inspecting memory use) |
| `SHA256SUMS.txt` | SHA-256 checksums of the files |

**Flashing:** Hold the BOOTSEL button while plugging in the Pico 2, then copy the `.uf2` file to
the `RP2350` drive that appears. The files are for **Pico 2 only** and are built with the default
settings (see the pin and channel table above). If you need different settings, build it yourself
using the steps below.

## Setup

```bash
sudo pacman -S --needed arm-none-eabi-gcc arm-none-eabi-newlib cmake
git clone --depth 1 --branch 2.2.0 https://github.com/raspberrypi/pico-sdk.git ~/pico-sdk
git -C ~/pico-sdk submodule update --init --depth 1
```

The commands above are for Arch-based distributions; install the same tools with your own
package manager on other systems. If `PICO_SDK_PATH` is not set, `build.sh` uses `~/pico-sdk`.

The host tool `picoctl` (and the tests) need Rust: install it with [rustup](https://rustup.rs)
(`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`).

For serial port access (needed by `picoctl`, button-free flashing and `monitor`), add your user
to the `uucp` group, then log out and back in:

```bash
sudo usermod -aG uucp $USER
```

On distributions where serial ports belong to the `dialout` group (Debian, Ubuntu), use that
group instead. Alternatively add a udev rule (`/etc/udev/rules.d/99-pico-rc.rules`, then
`sudo udevadm control --reload && sudo udevadm trigger`):

```
SUBSYSTEM=="tty", ATTRS{idVendor}=="2e8a", MODE="0666"
```

## Build and flash

```bash
./build.sh            # build the firmware → build/rc_controller.uf2
./build.sh host       # build picoctl → host/target/release/picoctl
./build.sh app        # build the desktop app → host/target/release/pico-rc
./build.sh test       # run the host tests (C + cargo test)
./build.sh all        # tests + firmware
./build.sh flash      # tests + firmware + flash to the board (picoctl flash)
./build.sh monitor    # watch the live status (picoctl status; Ctrl+C to quit)
./build.sh clean      # delete the build folders
```

`flash` uses `picoctl flash`: it first puts a running board into BOOTSEL mode through the
protocol, or with a 1200 baud touch if that fails. Otherwise it waits 30 seconds for you to plug
the board in with BOOTSEL held, mounts the `RP2350` drive, copies the `.uf2` file and prints the
version once the board is back. If `picoctl` cannot be built it falls back to the old bash flow.

On first tries and after any setting change, **lift the wheels off the ground** (note 15).

## Settings (at run time)

Settings are changed with `picoctl`, without rebuilding the firmware.
[src/config.h](src/config.h) now only holds the **defaults**: they are used when flash has no
valid record or the record is corrupt. Pins, SBUS constants, the watchdog time and PWM
frequencies stay compile-time.

```bash
host/target/release/picoctl params          # all parameters and values
host/target/release/picoctl get steer.trim
host/target/release/picoctl set steer.trim -20
host/target/release/picoctl set led.color.white '#FFFFFF'
host/target/release/picoctl save            # save to flash
host/target/release/picoctl defaults        # load the defaults (then save)
```

(Put `picoctl` on your PATH to just type `picoctl ...`. The port is found automatically; use
`--port /dev/ttyACM0` if needed.)

**Config mode:** `set`, `save`, `defaults`, `reboot` and `bootsel` briefly put the board into
config mode and leave it when done. In this mode the ESC is held at 1500 µs and the car is not
armed; steering, gimbal and lights stay live and failsafe works as usual. The board only enters
config mode when the car is not armed or the throttle is neutral. If the application freezes or
USB is unplugged, the mode ends by itself after 3 seconds; afterwards the car will not move
until the throttle returns to neutral. `set` changes RAM only; `save` is needed to make it
permanent (flash is only written in config mode).

Parameter names:

| Name | What |
|---|---|
| `ch.steer`, `ch.throttle`, `ch.lights`, `ch.turn`, `ch.gimbal1`, `ch.gimbal2` | Channel assignments (0–15, CH1 = 0) |
| `ch.arm` | Arm switch channel (0–15; 16 = none, the default). When assigned, arming needs the value above `switch.high` |
| `steer.*`, `thr.*` | `trim`, `min`, `max`, `reverse`; throttle also `fwd_pct`, `rev_pct` (0–100) |
| `gimbal1.*`, `gimbal2.*` | `enabled`, `trim`, `min`, `max`, `reverse` |
| `safety.arm_deadband`, `safety.failsafe_ms`, `safety.link_frames` | Arming deadband, failsafe time, frames needed for link |
| `switch.low`, `switch.high` | 3-position switch thresholds (µs) |
| `led.brightness`, `led.blink_ms` | Brightness (%) and turn-signal period |
| `led.color.white`, `.park`, `.brake`, `.amber` | Colours, written as `#RRGGBB` |
| `led.count.fl`, `.fr`, `.rl`, `.rr` | LEDs per corner (0–8) |
| `led.role.<fl/fr/rl/rr>.<0..7>` | LED roles (0–2) |
| `fan.duty` | Fan PWM (%) |
| `telemetry.rate_hz` | Status packet rate (0–50) |
| `rx.protocol` | Receiver protocol: 0 automatic (default), 1 SBUS, 2 iBUS |
| `batt.enabled` | Battery measurement on GP26 (off by default: a floating pin reads nonsense) |
| `batt.ratio` | Divider ratio ×100 (100–2000, default 500 = 30k/7.5k module). Adjust it to match a multimeter reading |

79 parameters in total; run `picoctl params` for the full list, ranges and defaults. If you try
to write `min >= max` on a channel, a throttle range that excludes 1500 (`thr.min < 1500 < thr.max`
must hold) or `switch.low >= switch.high`, the device refuses with
`INVALID_COMBO`. Bool values are written `true`/`false`.

## Live status (debug)

With `./build.sh monitor` (or `picoctl status`) 10 lines per second arrive by default
(`telemetry.rate_hz`):

```
link=OK arm=1 ch=992,992,172,992,1811,172,992,992,... steer=1500 thr=1000 g1=1500 g2=0 lights=1 turn=L brake=1 cfg=0 sbus=2500/0/100 rx=SBUS batt=7.42 temp=35.1
```

- `link`: `NONE` (no link) / `OK` / `FAILSAFE`
- `arm`: whether the arming lock is open
- `ch`: raw SBUS values of all 16 channels (for calibration; typical range 172–1811)
- Then the outputs: `steer` steering, `thr` throttle, `g1`/`g2` gimbal (µs), `lights` headlights,
  `turn` turn signal (`L`/`R`/`-`), `brake` brake
- `cfg`: whether the board is in config mode
- `sbus`: good bytes / bad bytes / valid frames on the receiver UART (the name is historical; it counts iBUS too)
- `rx`: protocol being decoded (`SBUS` / `IBUS` / `NONE`: no signal or searching)
- `batt`: battery voltage (V; `-` when measurement is off), `temp`: board temperature (°C)

The USB port now belongs to the binary protocol only; there is no plain-text output, so `cat` or
a serial terminal shows nothing useful. Sending goes through a ring buffer and the main loop
never waits, so the control loop never stalls even if the port is left open and unread.

## Desktop app

`pico-rc` offers what `picoctl` does through a windowed interface (Linux and Windows; the UI is
written with [KompozR](https://github.com/kasimtmc/KompozR), and the connection is USB only).
It has five pages, in Turkish or English (chosen from the menu at the top right of the Settings
page; on first start the system language is used):

- **Status:** live status, shown as cards. With no board attached the dashboard is a
  dimmed skeleton, with a "Connect the board via USB" banner on top.
- **Settings:** parameters are changed on grouped screens; **Save** writes to flash. With no
  board attached the page shows the same cards as a skeleton.
- **Profiles:** creates a profile from the board's settings ("Create from board");
  import/export, edit, rename, delete and "Apply to board" (shows the diff first).
- **Firmware:** button-free update: pick a `.uf2` file and press "Update".
- **Device:** the board's version, port and details; reboot, BOOTSEL, dark theme and colour source.

![Status page with no board](docs/ekran/durum-iskelet.png)

![Firmware page](docs/ekran/firmware.png)

```bash
./build.sh app                   # build
host/target/release/pico-rc      # run
```

On Linux, serial port access needs your user in the `uucp` (Arch) or `dialout` (Debian,
Ubuntu) group; see Setup above. On Windows build it with `cargo build --release -p pico-rc-app`
(not tried on this machine).

- **Profiles** are kept in `~/.config/pico-rc/profiller/<name>.json` (on Windows, under the
  platform's config folder in `pico-rc\profiller`). The theme choice is in
  `~/.config/pico-rc/ayarlar.json`.
- **Colour source:** on the Cihaz page, under Görünüm, there are three choices: Duvar kağıdı
  (wallpaper), Sistem vurgusu (system accent), Uygulama (app colour). The choice is saved as
  `renk` in `ayarlar.json` (`duvar`, `sistem`, `uygulama`); if missing it counts as `duvar`.
  If the desktop gives no palette, the saved choice is not changed; only the app's own colour
  is used.
- **The board is the source of truth:** the app never sends settings on its own when it
  connects. A profile is applied only when you press "Karta uygula"; parameters the
  board does not have, with a different type or out of range are skipped and listed.
- **Config mode:** the board is put into config mode on the first change on the Settings page
  or when a profile is applied (the safety rules above apply; if the car is armed it is
  refused and a warning is shown). Config mode ends when you leave the Settings page, close the
  window or unplug the cable; if there are unsaved changes you are asked first.
- Closing the window during a firmware update asks first.

## Project layout

```
src/
  config.h        all settings
  sbus.c          SBUS frame decoding and sync (hardware-independent)
  ibus.c          iBUS servo frame decoding, mapped to the SBUS scale
  ibus_sensor.c   replies to iBUS sensor queries (discover, type, measurement)
  rxsel.c         receiver protocol selection and auto-detection
  sensors.c       battery voltage and temperature from the ADC, battery filter
  control.c       channel mapping, trim/limits, failsafe, arming lock, gimbal (hardware-independent)
  lights.c        light colours and status LED (hardware-independent)
  settings.c, params.c, store.c   run-time settings, parameter table, flash record
  crc.c, cobs.c, frame.c, proto.c USB framing and message handler (hardware-independent)
  fan.c           fan PWM level (hardware-independent)
  hw_rx.c         UART1 setup (SBUS/iBUS) and byte reading
  hw_ibus_sens.c  iBUS sensor line on PIO1 with an interrupt (ibus_sens.pio)
  hw_adc.c        GP26 and internal temperature sensor reading
  hw_usb.c, hw_flash.c  USB CDC and flash access
  hw_pwm.c        servo, ESC, gimbal and fan PWM
  hw_ws2812.c     WS2812B driver on 4 PIO state machines (ws2812.pio)
  main.c          main loop
test/             host tests (gcc + ctest)
host/             host side (Rust): picolink (library), picoctl (command line)
  app/            desktop app pico-rc (KompozR, Material 3)
docs/             wiring diagram, design document (Turkish)
hardware/kutu/    3D-printed enclosure for the PDB + Pico (Sculta source and STLs)
build.sh          build / test / flash script
```

The hardware-independent modules are tested on the host. The hardware layer is kept thin and
only connects these modules to the Pico.

## License

Copyright (C) 2026 Kasim

This project is licensed under the [GNU General Public License v3.0](LICENSE). You may use,
modify and distribute the code; if you distribute a modified version, you must release its
source under the same license.

`src/ws2812.pio` and `src/ibus_sens.pio` are based on examples in Raspberry Pi's pico-examples
repository and keep their original BSD-3-Clause license and copyright notice. The Pico SDK is distributed separately
under its own license (BSD-3-Clause) and is not included in this repository.
