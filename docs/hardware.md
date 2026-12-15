# Hardware: module build

This is the first build: a XIAO ESP32-C6 plus off-the-shelf modules. The custom board in
`hardware/pcb/` replaces all of it with a 25 mm-deep unit, and it can take USB and 24VAC at the same time.
Build one module unit first to prove the firmware, the UWP pin contact and the sensor placement.

Target system: conventional single-stage gas/oil furnace with central AC, 24VAC
controls, C wire present at all three locations. The build is headless: off-the-shelf
modules in a 3D-printed wall enclosure, controlled from Home Assistant over MQTT.

The existing wall plates are Resideo/Honeywell **UWP16**, wired R (red), C (blue), W (white),
Y (yellow), G (green), with Rc jumpered to R by the plate's slider. The enclosure
(`enclosure/`) plugs into the UWP's contact sockets, so the wall wiring isn't touched.

## Bill of materials (per unit, buy at least one spare of each)

| Part | Notes |
|---|---|
| Seeed XIAO ESP32-C6 | RISC-V, Wi-Fi 6, 4 MB flash, U.FL connector if signal is weak |
| 4-channel relay module, 5V coil, optocoupled, **high-level trigger**, 3.3V-logic compatible | Contacts rated ≥1A at 30VAC; the common SRD-05VDC 10A relays are fine. Avoid AC SSR modules (G3MB-202P etc.): they're specified for 100–240VAC and won't reliably switch 24VAC. |
| Bridge rectifier, ≥100V 1A (DB107, MB10S, or a small rectifier board) | |
| 470µF 63V electrolytic capacitor | Bulk after the bridge |
| **LM2596HV** or XL4015/XL7015 buck module, 60V+ input | Set to 5.05V **before** connecting the XIAO. A standard LM2596 (40V max) has no margin: an unloaded "24VAC" transformer can rectify to 38–40V. MP1584 modules (28V) will fail. |
| 0.5A resettable polyfuse (PTC) | In series with R, feeding the PSU only |
| P6KE56CA bidirectional TVS | Across R–C at the input, clamps transformer spikes |
| Adafruit SHT45 STEMMA QT breakout (#5665) + 100 mm STEMMA QT/Qwiic cable | ±0.1 °C; sits in its own vented chamber |
| 5 contact pins matching the Honeywell thermostat's back pins | Plug into the UWP16 sockets (see `enclosure/README.md`); brass rod or gold-plated machined pins |
| 4 × M2.5 heat-set inserts + 4 × M2.5×12 pan- or socket-head screws (head ≤ 5 mm) | Enclosure: through the snap collar and back plate into the shell |

## Power

```
R ──┬───────────────────────────────► relay COM (all four, jumpered)
    │
    └─[PTC 0.5A]──┬──► bridge AC~ ──┐
                 TVS                 ├─ bridge +/− ─[470µF]─► LM2596HV in ─► 5.05V out ─► XIAO 5V + relay VCC
C ────────────────┴──► bridge AC~ ──┘                                        GND ───────► XIAO GND + relay GND
```

- Load: about 0.6 W for the ESP32-C6 plus 0.4 W per energized relay, under 2 W total.
  A typical 40VA furnace transformer has plenty of headroom.
- The DC ground is the bridge's negative output. **Do not tie it to C.**
  The relay contacts are isolated from the coil side, so the furnace's R/C circuit and the
  logic supply share nothing except the bridge.
- **Never connect USB and 24VAC at the same time on this build.** The XIAO's 5V pin connects straight to
  USB VBUS. (The custom PCB diode-ORs USB into its supply, so it doesn't have this limitation.) On the bench, flash over USB with 24VAC disconnected, or cut a
  USB cable's VBUS wire.

## Signals (XIAO ESP32-C6)

| XIAO pin | GPIO | Connects to | Purpose |
|---|---|---|---|
| D0 | 0 | relay IN1 | W (heat) |
| D1 | 1 | relay IN2 | Y (compressor) |
| D2 | 2 | relay IN3 | G (fan) |
| D3 | 21 | relay IN4 | spare: W2/Y2 if a unit turns out to be 2-stage |
| D4 | 22 | SHT45 SDA | I2C |
| D5 | 23 | SHT45 SCL | I2C |
| 3V3 | – | SHT45 VIN | |
| – | 15 | onboard LED | lit = sensor fault |
| – | 3, 14 | onboard RF switch | driven by firmware (antenna select) |

Relay contacts: R goes to every COM, and each NO goes to W / Y / G / spare. Leave NC unconnected.

**Rc/Rh:** if a location has separate Rc and Rh wires with no jumper between them,
connect Rh to relay 1's COM and Rc to the COMs of relays 2 and 3, and break the
COM jumper between relays 1 and 2. On a single-transformer system Rc and Rh are
jumpered and one R feeds everything.

## Enclosure notes (X1-Carbon)

See `enclosure/README.md` for the model, measurement checklist, fit test and assembly. Design points:

- PETG or ASA. PLA is fine thermally (the buck runs under 45 °C) but creeps over the years on a warm wall.
- **Two chambers:** the SHT45 sits at the bottom in its own vented chamber, walled off from
  the XIAO, buck and relays above, which vent out the top. Self-heating of the electronics is the
  main cause of high readings in DIY thermostats. After a 2-hour burn-in, compare against a reference
  thermometer and enter the difference as **Temperature offset** in Home Assistant.
- The XIAO antenna sits at the top edge, away from the relay coils and the metal junction box.
- **Seal the wall's wire hole** behind the UWP. Air coming out of the wall skews the reading.

## Bench bring-up (before anything goes on the wall)

1. Buck alone on a bench 24VAC transformer: set 5.05V and check ripple under a 0.5A dummy load.
2. **Boot-state test:** power-cycle the full assembly 20 times while watching the relay LEDs.
   No relay may click during boot or reset. If one does, that module isn't a true
   high-level-trigger type: replace it, or add 10kΩ pull-downs on IN1–IN4.
3. Flash (USB only, 24VAC disconnected), then run on 24VAC and confirm in HA:
   - Heat call: continuity R→W only. Cool call: R→Y and R→G. Fan On: R→G.
   - Unplug the SHT45: within 5 min **Sensor fault** turns on, mode goes Off, and the LED lights.
   - Stop the broker: the thermostat keeps regulating. Start it again: the state resyncs.
4. Firmware update over Wi-Fi: publish an image URL to `thermostat/<id>/ota/set` and confirm the unit reboots into it and stays there.

## Installation

1. Turn the HVAC breaker **off** (not just the thermostat). Pull the Honeywell off its UWP16 plate.
   The wiring stays in the plate.
2. Seal the wall's wire hole, then press the new unit onto the plate (see `enclosure/README.md`).
3. Restore power. Within a minute the unit should show up in Home Assistant with a temperature reading.
4. Do one location first, and keep the Honeywell (it clips straight back on) until all modes have
   been checked over a few days of real heating and cooling.
5. On a heat call, confirm at the furnace board that the inducer, ignition and blower sequence normally.
   On a cool call, confirm that the condenser starts and the indoor blower runs.
