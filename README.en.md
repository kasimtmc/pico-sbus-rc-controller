# Pico 2 SBUS RC Car Controller

[Türkçe](README.md) · **English**

**GitHub:** [kasimtmc/pico-sbus-rc-controller](https://github.com/kasimtmc/pico-sbus-rc-controller)
· **Download:** [latest release](https://github.com/kasimtmc/pico-sbus-rc-controller/releases/latest)
· **License:** [GPL-3.0](LICENSE)

Raspberry Pi Pico 2 (RP2350) firmware that reads the radio channels from a DJI O4 Air Unit's
SBUS output and drives an RC car's steering servo, ESC, camera gimbal, four corner WS2812B
lights and the O4 cooling fan.

![Wiring diagram](docs/baglanti-semasi.svg)

*The diagram labels are in Turkish; the pin table and the numbered notes below cover the same
information in English.*

## Features

- **SBUS input:** 100000 baud, 8E2. The signal is inverted on the pin itself, so no external
  inverter is needed. A frame is only accepted right after an inter-frame gap, so the garbage
  the O4 sends while booting cannot produce bogus frames.
- **Steering and ESC:** 50 Hz, 1000–2000 µs. Per-channel trim, endpoints and reverse;
  separate forward and reverse throttle limits.
- **Gimbal:** two axes (CH7, CH8). The second axis is disabled for now and outputs no pulses.
- **Lights:** four corners, each a WS2812B chain on its own pin. Headlights, tail and brake
  lights, 1.5 Hz turn signals and hazard lights in failsafe.
- **Fan:** 5V fan cooling the O4 Air Unit Lite, driven through a MOSFET with 25 kHz PWM.
- **Debug:** 10 lines per second of channel and output data over USB serial.

## Safety behaviour

| Situation | Behaviour |
|---|---|
| Power-up | Servo and ESC get 1500 µs (neutral) first thing |
| Link | Established after 3 consecutive valid frames |
| Arming lock | The ESC gets 1500 µs until the throttle stick is seen at neutral (±50 µs); the same rule applies when the signal drops and comes back |
| Failsafe | No valid frame for 100 ms, or the failsafe bit set: throttle 1500 µs, steering and gimbal centred, hazard lights on |
| Hang | If the main loop stalls for 100 ms the watchdog resets the board; PWM stops and the ESC falls back to its own failsafe |

Onboard LED: slow blink = no signal, solid = linked, fast blink = failsafe.

## Hardware

- Raspberry Pi Pico 2
- DJI O4 Air Unit Lite + DJI radio (for the SBUS output)
- 2S LiPo, ESC (with 5V BEC), steering servo, gimbal servos
- Power distribution board (PDB): Matek Mini Power Hub V3.1 (distribution only on 2S)
- WS2812B LEDs, 74AHCT125 level shifter, 330 Ω resistors, 470–1000 µF capacitor
- 25–30 mm 5V fan, AO3400 N-MOSFET, 1N5819 diode, 100 Ω and 10 kΩ resistors

### Pins

| Function | Pico 2 pin | Physical pin | Channel |
|---|---|---|---|
| SBUS input | GP5 (UART1 RX) | 7 | — |
| Fan (MOSFET gate) | GP10 | 14 | — |
| Gimbal 1 | GP12 | 16 | CH7 |
| Gimbal 2 (disabled) | GP13 | 17 | CH8 |
| Steering servo | GP14 | 19 | CH1 |
| ESC | GP15 | 20 | CH3 |
| LED front left / front right | GP16 / GP17 | 21 / 22 | — |
| LED rear left / rear right | GP18 / GP19 | 24 / 25 | — |
| Lights (switch) | — | — | CH5 |
| Turn signals (3-position) | — | — | CH6 |

Detailed wiring, power distribution and fan driver (Turkish):
[docs/baglanti-semasi.md](docs/baglanti-semasi.md)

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
11. **SBUS:** Do not drive the SBUS line while the Pico is unpowered.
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

For serial port access (needed for button-free flashing and `monitor`), add your user to the
`uucp` group, then log out and back in:

```bash
sudo usermod -aG uucp $USER
```

On distributions where serial ports belong to the `dialout` group, use that group instead.

## Build and flash

```bash
./build.sh            # build the firmware → build/rc_controller.uf2
./build.sh test       # run the host tests
./build.sh all        # tests + firmware
./build.sh flash      # tests + firmware + flash to the board
./build.sh monitor    # watch the debug output on USB serial (Ctrl+C to quit)
./build.sh clean      # delete the build folders
```

`flash` first tries to put a running board into BOOTSEL mode with a 1200 baud touch. Without
serial port access it waits 30 seconds for you to plug the board in with BOOTSEL held, then
mounts the `RP2350` drive and copies the `.uf2` file.

On first tries and after any setting change, **lift the wheels off the ground** (note 15).

## Settings

All settings are in [src/config.h](src/config.h) (comments are in Turkish):

- **Channels:** `CH_STEER`, `CH_THROTTLE`, `CH_LIGHTS`, `CH_TURN`, `CH_GIMBAL1`, `CH_GIMBAL2`
  (0-based: CH1 = 0)
- **Servo and ESC:** `*_TRIM_US`, `*_MIN_US`, `*_MAX_US`, `*_REVERSE`
- **Throttle limit:** `THROTTLE_FWD_PCT`, `THROTTLE_REV_PCT` (at most 100)
- **Gimbal:** `GIMBAL1_ENABLED`, `GIMBAL2_ENABLED`
- **Lights:** LED count and roles per corner (`CORNER_LED_COUNT`, `CORNER_ROLES`),
  brightness (`LED_BRIGHTNESS_PCT`, default 40 %), colours
- **Fan:** `FAN_DUTY_PCT`
- **Debug:** `DEBUG_PRINT_ENABLED`, `DEBUG_PRINT_MS`

The build stops with an error if an endpoint is outside 1000–2000 µs or a throttle limit exceeds
100 %.

## Debug output

With `./build.sh monitor`, a line like this arrives every 100 ms:

```
link=OK arm=1 ch=992,992,172,992,1811,172,992,992,... steer=1500 thr=1000 g1=1500 g2=0 lights=1 turn=L brake=1
```

- `link`: `NONE` (no link) / `OK` / `FAILSAFE`
- `arm`: whether the arming lock is open
- `ch`: raw SBUS values of all 16 channels (for calibration; typical range 172–1811)
- Then the outputs: `steer` steering, `thr` throttle, `g1`/`g2` gimbal (µs), `lights` headlights,
  `turn` turn signal (`L`/`R`/`-`), `brake` brake

Lines are only written while the serial port is open. A USB write blocks for at most 2 ms, so
the control loop never stalls even if the port is left open and unread.

## Project layout

```
src/
  config.h        all settings
  sbus.c          SBUS frame decoding and sync (hardware-independent)
  control.c       channel mapping, trim/limits, failsafe, arming lock, gimbal (hardware-independent)
  lights.c        light colours and status LED (hardware-independent)
  debug.c         debug line formatting (hardware-independent)
  fan.c           fan PWM level (hardware-independent)
  hw_sbus.c       UART1 setup and byte reading
  hw_pwm.c        servo, ESC, gimbal and fan PWM
  hw_ws2812.c     WS2812B driver on 4 PIO state machines (ws2812.pio)
  main.c          main loop
test/             host tests (gcc + ctest)
docs/             wiring diagram, design document (Turkish)
build.sh          build / test / flash script
```

The hardware-independent modules are tested on the host. The hardware layer is kept thin and
only connects these modules to the Pico.

## License

Copyright (C) 2026 Kasim

This project is licensed under the [GNU General Public License v3.0](LICENSE). You may use,
modify and distribute the code; if you distribute a modified version, you must release its
source under the same license.

`src/ws2812.pio` is based on the example in Raspberry Pi's pico-examples repository and keeps
its original BSD-3-Clause license and copyright notice. The Pico SDK is distributed separately
under its own license (BSD-3-Clause) and is not included in this repository.
