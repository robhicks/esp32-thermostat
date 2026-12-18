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
| Schematic: 65 parts, ERC clean, KiCad's netlist checked against `tools/design.py` net by net | Review the routing in KiCad before ordering (see *Routing* below) |
| PCB: footprints placed and linked to the schematic, outline, sensor-island slot, mounting holes, GND pours, antenna keep-out | |
| **Routed**: buck and sensor island by hand, the rest by Freerouting, GND by pours and 132 stitching vias. UWP pins at the measured 5.3 mm top offset, 44.4 mm columns, 5.0 mm pitch: the fit test passed on a real UWP plate on 2026-12-18 (`snap_test` pins seated in all five sockets, continuity to each terminal screw) | |
| DRC: 0 errors, 0 unconnected, schematic parity 0, ERC clean. Datasheet check done (see below), no silkscreen warnings. One expected notice: U2 differs from the library copy (its outline is trimmed back from the board edge) | Glance over JLCPCB's placement preview when ordering; the rotations are already corrected (see *Ordering*) |
| Net classes and custom rules for the 24VAC nets | |
| **Fab outputs** in `fab/`: Gerbers + drill zip, JLCPCB BOM and CPL, LCSC parts chosen in `lcsc.csv` | |

Renders: `render-top.png`, `render-bottom.png` (the bottom view is mirrored).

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

## Datasheet check (2026-12-15)

Every part that could break the board was checked against the datasheet of the part being ordered
(see `lcsc.csv`). No pinout, polarity or footprint errors:

| Part | Checked | Result |
|---|---|---|
| U1 LMR36510 | pinout, VFB, divider, L, CBOOT, CVCC, CIN, limits | matches TI's 3.3 V / 400 kHz design (Table 8-1). VIN abs max 70 V |
| U2 ESP32-C6-MINI-1 | all 53 pins | relays IO0–IO3 (pins 12, 13, 5, 6), I2C IO6/7, USB IO12/13, LED IO23, straps IO8/IO9 |
| U3 USBLC6-2SC6 | pinout | I/O1 on 1/6, I/O2 on 3/4, GND 2, VBUS 5 |
| U4 SHT45-AD1B | pinout, address, copper under the part | 1 SDA, 2 SCL, 3 VDD, 4 VSS; 0x44 (the firmware's address); no copper under the body except the pads |
| K1–K4 TLP3546A(TP1) | pinout, LF1 gull-wing vs `SMDIP-6_W9.53mm` | 1 A, 2 K, 4/6 D, 5 S; the pads cover the feet (toes at ±5.0 mm) |
| D2 ABS10 | pinout | + on pad 1 (VIN), − on pad 2 (GND), ~ on 3/4 |
| D1, D5–D8 SMAJ40CA | VRWM 40 V, VBR 44.4 V, VC 64.5 V | the clamp stays below U1's 70 V and the relays' 100 V |
| F1 BSMD1812-030-60V | ratings | 0.30 A hold, 0.60 A trip, 60 V |
| L1 MNR4018T220MT | land pattern, current | its recommended pads (1.1 × 3.7 mm, 1.9 mm gap) fall inside the footprint's; peak ≈ 0.57 A vs 0.80 A Isat |
| J1 USB4105-GF-A-060 | variant, layout, pinout | -060 only shortens the shell stakes; same recommended layout; D+ A6/B6, D− A7/B7, CC A5/B5 |
| D3, D4 | polarity | cathode is pad 1 on both |

Changed as a result:
- **C3 is now 220 nF 100 V X7R** (was 100 nF). TI requires a small 220 nF, 100 V X7R input cap
  right at VIN and PGND, in addition to the 2.2 µF.
- **R12–R15 are now 180 Ω** (were 270 Ω). This drives the relay LEDs at about 9 mA instead of about 6 mA.
  Toshiba recommends 5–25 mA (10 mA typical); the 3 mA trigger current is a guaranteed minimum,
  not a design point.

Left as is:
- **Output capacitance** is 2 × 22 µF, TI's minimum ("size-constrained") option. TI's nominal is
  3 × 22 µF. U2's own 10 µF adds to it. Check the 3V3 rail during WiFi bursts on the bench, and add a
  third 22 µF in rev B if it dips.
- **C1 (63 V)** sees about 63.5 V for the length of a surge clamp. That's within an electrolytic's surge rating.

## Ordering (JLCPCB)

`tools/fab_export.sh` writes everything into `fab/`. It refills the pours, runs DRC, and measures every
file from the board's bottom-left corner:

- `thermostat-gerbers.zip`: upload this as the PCB (2 layers, 1.6 mm, 80 × 104 mm).
- `bom-jlcpcb.csv` and `cpl-jlcpcb.csv`: upload these for PCBA, top side.

`lcsc.csv` maps each part to an LCSC number. Stock and basic/extended status were checked on
2026-12-15. The schematic keeps the design MPNs, and `lcsc.csv` records these substitutions:

| Part | Design MPN | Ordered as | Why |
|---|---|---|---|
| L1 | SRN4018-220M | MNR4018T220MT (C18222010) | out of stock; same 22 µH, 350 mΩ, 0.88/0.95 A, 4 × 4 mm |
| F1 | MF-MSMF030/60-2 | BSMD1812-030-60V (C2798025) | out of stock; same 0.3 A hold, 60 V, 1812 |
| D3 | B160-E3 | B160-13-F (C24784) | out of stock; same 60 V 1 A SMA Schottky |
| SW1, SW2 | TL3342F160QG | TL3342F260QG (C2886894) | 2 in stock; same switch, 2.6 N instead of 1.6 N |
| J1 | USB4105-GF-A | USB4105-GF-A-060 (C3025063) | 10 in stock; 0.60 mm shell stakes instead of 0.95 mm |
| C4, C10 | 1 µF 16 V X7R | 1 µF 50 V X5R (C15849) | basic part, no setup fee |
| C6, C7, C8 | 22 / 10 µF 10 V X5R | 25 V X5R (C45783, C15850) | basic parts |

**Rotations (checked 2026-12-18).** JLCPCB places each part with the EasyEDA footprint of its LCSC
part, and some of those are turned, numbered or centered differently from KiCad's. Each KiCad
footprint's pads were compared with the EasyEDA footprint's. Where they differ, the `JLC rot` and
`JLC offset` columns of `lcsc.csv` correct the CPL, and `tools/jlc_files.py` applies them:

| Part | Correction | Why |
|---|---|---|
| K1–K4 (TLP3546A) | −90° | EasyEDA's SMD-6 has its pins along the top and bottom edges, KiCad's along the sides |
| U1 (LMR36510) | −90° | same for the 8-pin SOP |
| U3 (USBLC6) | −90° | same for SOT-23-6 |
| D2 (ABS10) | 180° | EasyEDA numbers the bridge 1/2 = AC, 3 = +, 4 = −; KiCad's footprint numbers it 1 = +, 2 = −, 3/4 = AC. Uncorrected, + and − would be swapped |
| J1 (USB4105) | origin 1.32 mm toward the pins | EasyEDA's origin is the body center, KiCad's is not |

With the corrections, every EasyEDA pad lands within 0.3 mm of its board pad. The exceptions are
U2's central ground pads, which are tiled differently, and an exposed pad under U4 that EasyEDA's
footprint has and the KiCad footprint doesn't. The diodes, the LED and C1 match polarity by
symbol pin name (K = pin 1, + = pin 1), and the switches are symmetric. The chip resistors and
capacitors other than C2 weren't compared (EasyEDA rate-limited the lookups), but they're unpolarized
two-pad parts. Still glance over JLCPCB's placement preview: pin 1 and polarity marks should sit on
the silkscreen's.

When ordering:
- **U1 (LMR36510) had only 46 in stock.** Order soon, or pre-order it through JLCPCB's parts
  library.
- **P1–P7 (UWP pins) are not assembled.** They're through-hole pins you solder in yourself.
  R20/R21 and P6/P7 are DNP.
- **D4's brightness:** the KT-0603G needs about 2.7–3.1 V, so with R7 = 1 k from 3.3 V it runs at
  well under 1 mA. That's dim but visible through the shell's window. Use 270 Ω for R7 if you want it brighter.

## Routing

`tools/autoroute.sh` routed the board, starting from the placed board that `gen_pcb.py` writes:

1. `tools/route_buck.py` moves the buck parts into a tight layout and hand-routes them (locked).
   C3 and C2 straddle VIN and GND (pins 2 and 1) with GND tied to the exposed pad. C5 sits
   between BOOT and SW, L1 is beside pin 8, C4 is beside VCC, and R2/R3 are beside FB, below
   the SW node, sensing the output at C7.
2. Freerouting 2.6 routes everything except GND (`tools/dsn_prep.py` gives GND its own class so
   `-inc` can skip it, and drops the sensor-island keep-out that KiCad's export adds).
3. `tools/route_sensor.py` replaces Freerouting's attempt at the sensor island. U4 is turned 90°
   so SDA, GND, 3V3 and SCL cross the neck in that order without crossings, as 0.25 mm traces.
   C11 sits in the GND/3V3 lanes at the top of the island.
4. `tools/stitch_gnd.py` ties the F.Cu and B.Cu GND pours together with vias: every cut-off
   F.Cu island first (the bridge's D2-2 and USB-C's GND were on islands), then current-carrying
   GND pads, then a 7 mm grid. Each via sits inside both fills with margin.
5. `tools/tidy_silk.py` moves reference labels clear of pads, other silk, other parts'
   courtyards and the board edge, and trims U2's outline, which the library footprint draws past the
   board edge. KiCad will say U2 doesn't match the library because of that: *Update Footprint from
   Library* would only put the overhanging lines back.

Freerouting is multi-threaded, so a re-run gives a different board. **From here, the
`.kicad_pcb` is the source of truth**: edit it in KiCad, don't re-run the scripts over it.

Known compromises, worth a look in KiCad before ordering:
- **USB D+/D−** run about 10 cm from J1 to the module, mostly on opposite layers, not as a
  pair. At full speed (12 Mbit/s, all the C6 uses) this is normally fine. Re-route them as a
  pair if you want margin.
- One short UWP_R segment is 0.45 mm where Freerouting necked down into a pad. That's plenty
  for contactor coil current, but the HVAC class asks for 0.6 mm.
- I2C runs about 8 cm from the module to the sensor island. At 100–400 kHz that's fine.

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
