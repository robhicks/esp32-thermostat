# ESP32 thermostat

A headless Wi-Fi thermostat for Home Assistant, replacing three Honeywell ProSeries zone thermostats.
They are wired to an Aprilaire 6203 three-zone panel, which drives one condensing gas furnace with central AC. It plugs into the Honeywells' existing UWP16 wall plates, so no rewiring is needed. The firmware is Rust on ESP-IDF and runs on a
Seeed XIAO ESP32-C6. It talks to Home Assistant over MQTT using discovery: each unit shows
up as a `climate` entity with heat, cool, heat/cool (auto) and fan-only modes, plus
temperature, humidity, sensor-fault, Wi-Fi and calibration-offset entities.

Control runs entirely on the device. If Wi-Fi, the broker or Home Assistant goes down, the unit keeps
regulating to its last settings, which are kept in flash across reboots.

## Layout

| Path | What |
|---|---|
| `thermostat-core/` | All logic: control state machine, SHT4x decoding, HA MQTT protocol. Plain Rust, tested on the host. |
| `firmware/` | ESP32-C6 app: GPIO, I2C, NVS, Wi-Fi, MQTT, firmware updates. No decisions, only I/O. |
| `docs/hardware.md` | BOM, power supply, pinout, bench tests, installation. |
| `enclosure/` | OpenSCAD model that plugs into the existing Honeywell UWP16 wall plates, plus the measurement checklist and fit test. Also the single source for UWP and board geometry. |
| `hardware/pcb/` | KiCad 10 project for the custom board (rev A): schematic and placement done, routing left. See its README. |

There are two hardware builds, and both run the same firmware:

| Build | Enclosure | Firmware feature |
|---|---|---|
| XIAO ESP32-C6 + off-the-shelf modules (`docs/hardware.md`) | 100 × 122 × 42 mm | `board-xiao` (default) |
| Custom PCB (`hardware/pcb/`) | 85 × 109 × 25 mm | `--no-default-features --features board-pcb` |

## Safety behavior

Enforced in `thermostat-core` and covered by tests, including a randomized soak test:

- W (heat) and Y (cool) are never energized together, and switching between heating and
  cooling waits 5 minutes. The relay driver also refuses W+Y independently.
- Minimum run and off times: heat runs at least 3 minutes with 3 minutes off between runs;
  the compressor gets 5 and 5. A reboot counts as "just stopped", so reboot loops can't short-cycle it.
- Turning a mode off mid-cycle still lets the minimum run time finish.
- If the sensor is stale for 5 minutes or gives implausible readings, the unit raises **Sensor fault**
  and switches the mode to Off. The fault clears when readings come back, but the mode stays Off until you turn it on again.
- A hung control loop trips the hardware watchdog (30 s). The reset releases every relay.
- A new firmware image that never reaches the MQTT broker is rolled back by the bootloader.

## Building

Host tests (no hardware or ESP toolchain needed):

```sh
cd thermostat-core && cargo test
```

Firmware:

```sh
cargo install ldproxy espflash
cd firmware
cp cfg.toml.example cfg.toml   # Wi-Fi + MQTT credentials (gitignored)
cargo build --release          # first build downloads ESP-IDF (~1 GB, several minutes)
cargo run --release            # flash over USB and open the serial monitor
# custom PCB: cargo run --release --no-default-features --features board-pcb
```

`rust-toolchain.toml` pins `nightly-2026-09-15` with `rust-src`. Newer nightlies don't
build std for ESP-IDF: libc 0.2.191 renamed the espidf `stat` fields, and 2026-10-15
also crashes rustc on esp-idf-svc. The file explains this so the pin can move once upstream
is fixed. Std is built for `riscv32imac-esp-espidf`, so you don't need the Xtensa toolchain (`espup`).

The current image is about 1.52 MB of flash in a 1.7 MB OTA slot.

One image serves all three units. Each one derives its MQTT id (`thermostat_xxxxxx`)
from its MAC address. Rename the devices in Home Assistant.

## Home Assistant setup

1. Install the **Mosquitto broker** add-on and the **MQTT** integration.
2. Create a Home Assistant user for the thermostats, and put its credentials in `firmware/cfg.toml`.
3. Power a unit. It appears under Settings → Devices → MQTT within a few seconds.
4. After a 2-hour burn-in, compare against a reference thermometer and set **Temperature offset**.

Temperatures are °C on the wire; Home Assistant converts them to your unit system.

## Firmware updates over Wi-Fi

Serve `target/riscv32imac-esp-espidf/release/thermostat` converted to an app image
(`espflash save-image --chip esp32c6 ...`) from any LAN web server, then:

```sh
mosquitto_pub -t thermostat/thermostat_xxxxxx/ota/set -m http://nas.lan/thermostat.bin
```

The unit refuses while a heat or cool cycle is running (retry when idle); otherwise it opens all relays, downloads the image, reboots, and keeps the new image only if it reaches the broker.
Anyone with publish rights on the broker can reflash the units, so keep broker credentials restricted.

## MQTT topics

| Topic | Direction | Payload |
|---|---|---|
| `thermostat/<id>/status` | device → | `online` / `offline` (retained, LWT) |
| `thermostat/<id>/state` | device → | JSON: mode, fan_mode, action, temperatures, setpoints, fault, rssi |
| `thermostat/<id>/{mode,fan_mode,target_temp,target_temp_low,target_temp_high,temp_offset,ota}/set` | → device | plain value |
| `homeassistant/+/<id>/+/config` | device → | discovery (retained) |
