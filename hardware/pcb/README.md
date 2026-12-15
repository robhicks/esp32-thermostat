# Custom PCB (rev A)

A 2-layer, 80 × 104 mm board that replaces every module in the first build. It plugs
straight into the Honeywell/Resideo UWP16 wall plate: contact pins soldered into the board
go into the plate's sockets. The board is the back plate, and the shell (`shell_pcb` in
`enclosure/thermostat.scad`) covers it at **85 × 109 × 25 mm**. The module build is
100 × 122 × 42 mm.

Open `thermostat.kicad_pro` in KiCad 10.

## Status

| Done | Left to do |
|---|---|
| Schematic: 65 parts, ERC clean, KiCad's netlist checked against `tools/design.py` net by net | **Routing** (95 connections). Placement is done, and the GND pours and rules are set up. |
| PCB: footprints placed and linked to the schematic, outline, sensor-island slot, mounting holes, GND pours, antenna keep-out | Silkscreen tidy-up (17 cosmetic DRC warnings: reference text overlaps) |
| DRC: 0 errors, schematic parity 0 | Confirm the pin position with the printed `fit_test` (pitch and column spacing are measured; top offset and pin diameter are not) |
| Net classes and custom rules for the 24VAC nets | Fab outputs (Gerbers, BOM and position file for JLCPCB) once routed |

## What changed from the module build, and why

| Function | Modules | PCB | Why |
|---|---|---|---|
| Switching | 4-ch mechanical relay board | 4 × **TLP3546A** photo-MOSFET relays (100 V, 2 A), each with an SMAJ40CA TVS across the switch | Silent, small, negligible off-state leakage (triac SSRs can false-trigger furnace boards), 2.5× voltage margin over a 40 V peak, and the TVS absorbs contactor-coil kickback |
| Power | Bridge + LM2596HV module (5 V) | ABS10 bridge → **LMR36510** synchronous buck straight to 3.3 V | 4.2–65 V input (40 V worst-case peak), 1 A, no 5 V rail needed without relay coils |
| USB | XIAO's USB, never at the same time as 24VAC | USB-C → **B160 diode-OR** into VIN, USBLC6 ESD | USB and 24VAC can be connected together, so you can flash a unit on the wall through the shell's USB opening |
| MCU | XIAO ESP32-C6 | **ESP32-C6-MINI-1-N4** module, antenna at the board's top edge with Espressif's keep-out | Same chip, so the firmware is shared. Saves height and cost. |
| Sensor | SHT45 breakout on a cable | **SHT45 on a slotted island** at the bottom edge, no copper pour across the neck | Board heat can't conduct to the sensor. The island sits below the UWP, away from wall-cavity air. |
| UWP contacts | Pins pressed into a printed plate | Pins **soldered into fab-drilled plated holes** | Position accuracy ±0.1 mm instead of printer tolerance |
| Reset safety | Relay module input pull-downs (if any) | 100 k pull-down on every relay drive line | Outputs stay open while GPIOs float during reset or flashing |

GPIO map (`--features board-pcb` in the firmware):
- IO0–IO3: relays W, Y, G, AUX
- IO6/IO7: I2C SDA/SCL
- IO12/IO13: USB
- IO23: status LED (active high)
- IO8: strapped high
- IO9: BOOT button

Relay 4 (AUX) reaches the plate's W2 or Y2 socket through **R20 or R21** (0 Ω, both DNP). Fit one
for a 2-stage system, along with pin P6 or P7.

## Verify before ordering

These come from datasheets or distributor listings, and need a check against the current datasheet:

1. **TLP3546A in SMD lead form**: confirm the gull-wing variant's land pattern matches `SMDIP-6_W9.53mm`.
2. **LMR36510**: FB = 1.0 V (R2/R3 = 100k/43.2k → 3.31 V) and the 22 µH inductor at 400 kHz were checked against
   [TI's datasheet](https://www.ti.com/lit/gpn/LMR36510). Re-check the layout section when routing:
   a tight VIN–C2–PGND loop and a small SW node.
3. **F1**: a ≥ 60 V-rated 1812 PTC (e.g. Bourns MF-MSMF030/60-2). Many 1812 PTCs are rated only 6–16 V.
4. **JLCPCB part numbers**: `bom.csv` lists MPNs. Match them to LCSC parts when you order.

## Routing notes

- **HVAC nets** (`UWP_*`, `AC_R`, `AUX_OUT`): net class HVAC, 0.6 mm track, 0.4 mm clearance
  (also enforced in `thermostat.kicad_dru`). Keep them away from the antenna and the I2C lines.
- **Buck**: keep the C2/C3–U1 VIN–PGND loop as short as possible, and the SW node (U1 pin 8 → L1, C5) small.
  Stitch U1's thermal pad to the B.Cu GND pour; the footprint already has thermal vias.
- **Antenna**: nothing in the footprint's keep-out band at the top edge. The pours already respect it.
- **Sensor island**: route SDA, SCL, 3V3 and GND across the 6 mm neck as thin (0.2 mm) traces. The
  `sensor_isolation` rule area blocks copper pours there. Don't add a pour.
- **USB**: route D+ and D− as a pair, short, through U3 (USBLC6) on the way to the module.
- The board's back face sits 0.5 mm in front of the UWP's face, on the snap collar's four posts (`enclosure/`).
  Keep B.Cu free of anything taller than copper, and remember the pins protrude `pin_reach` mm out of it.

## How the files were made

`tools/` holds the generators that created this project from one description, `tools/design.py`:

```sh
flatpak run --command=python3 org.kicad.kicad tools/gen_fp.py   # UWP16_Pin footprint (drill from pin_d)
flatpak run --command=python3 org.kicad.kicad tools/gen_sch.py  # schematic (global label at every pin)
flatpak run --command=python3 org.kicad.kicad tools/gen_pcb.py  # placed, netted, unrouted board
```

They're a bootstrap. **Once you start routing, the KiCad files are the source of truth**: make
schematic changes in Eeschema and use *Update PCB from Schematic*. Don't re-run `gen_pcb.py` over a
routed board. The UWP geometry still comes from `enclosure/thermostat.scad`. If your caliper
measurements move the pins before you've routed, edit the `.scad` and re-run all three scripts.

Parts list (`bom.csv`: one row per part to buy; rows marked DNP are not fitted by default):

```sh
flatpak run --command=kicad-cli org.kicad.kicad sch export bom \
  --fields 'Reference,${QUANTITY},Value,MPN,Footprint,${DNP},Note' \
  --labels 'Refs,Qty,Value,MPN / spec,Footprint,DNP,Note' \
  --group-by 'Value,Footprint,MPN,${DNP}' --sort-field Reference --ref-range-delimiter '' \
  -o bom.csv thermostat.kicad_sch
```

Checks used during generation:

```sh
flatpak run --command=kicad-cli org.kicad.kicad sch erc thermostat.kicad_sch
flatpak run --command=kicad-cli org.kicad.kicad pcb drc --refill-zones --schematic-parity thermostat.kicad_pcb
```
