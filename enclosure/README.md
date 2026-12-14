# Enclosure

`thermostat.scad` is a parametric OpenSCAD model of an enclosure that mounts on the existing
**Honeywell/Resideo UWP16** wall plates. Pins in our back plate plug into the UWP's contact
sockets where the Honeywell's pins went, so the wall wiring stays as it is. Switching back to
the Honeywell is just unclipping ours.

Parts:

| Part | Print orientation | Notes |
|---|---|---|
| `shell_pcb` | front face down | Shell for the custom PCB (`hardware/pcb`): 85 × 109 × 25 mm, with a sensor chamber over the board's slotted island, a USB-C opening in the left wall and an LED window. The board is the back plate, so there is nothing else to print. |
| `fit_test` | flat | 2 mm plate with every socket hole, the UWP outline and the edge grip ribs. ~15 min. |
| `backplate` | rear face down | Carries the pins, module pockets and standoffs. Electronics are assembled on it. |
| `shell` | front face down | Covers everything down to the wall. Grip ribs hold the UWP edges; 4 × M2.5 screws from behind into heat-set inserts. |

Every part is already in print orientation, and none need supports. Use PETG or ASA.

```sh
openscad -D 'part="fit_test"'  -o fit_test.stl  thermostat.scad
openscad -D 'part="backplate"' -o backplate.stl thermostat.scad
openscad -D 'part="shell"'     -o shell.stl     thermostat.scad
```

Open `thermostat.scad` in the OpenSCAD GUI to see the assembly over a ghost UWP
(Customizer panel: all parameters, grouped).

Exported parts are in `stl/`, made from the current parameters. They aren't kept in version control:
after changing a parameter, re-export with
`for p in fit_test shell backplate shell_pcb; do openscad -D "part=\"$p\"" -o stl/$p.stl thermostat.scad; done`.

## Status: UWP measurements

Measured (calipers):

| Parameter | Value | Measured on |
|---|---|---|
| `uwp_body_w` × `uwp_body_h` | 55.8 × 55 mm | UWP16 plate |
| `sock_dx` | 43.9 mm | thermostat pins, left column to right column (the plate's holes measure 45) |
| `sock_pitch` | 4.957 mm | thermostat pins: 8 per column, 34.7 mm top to bottom (the plate's holes span 35.8) |

The model copies the **thermostat's pins** rather than the plate's holes, because the pins are known to
fit. The pin column is centered on the plate's hole column.

Still estimated from the photos, and checked by the fit test:

| Parameter | What to measure |
|---|---|
| `sock_top_from_top` | Top socket's center down to the top edge of the terminal body (not the screw tab). Now 6.85. |
| `sock_d` | Socket hole diameter at the face |
| `uwp_tab_w`, `uwp_tab_h` | Top screw tab (now 24 × 11) |
| `uwp_face_z` | Height of the contact face above the wall |
| `grip_y` | Y positions (from the body center) of edge sections where the grip ribs can bear, between the latch tabs |

### Pins and mounting height (measured on a TH4110U)

The thermostat's back rests on the wall with a **10 mm deep pocket** around the UWP plate. Friction prongs
in the pocket hold it on the plate. Its 16 contact pins are **round, 1.0 mm in diameter, and stand 6.9 mm**
out of the pocket floor, so their tips end 3.1 mm from the wall.

The model copies this: `mount_z = 10` puts the back of our back plate or PCB 10 mm off the wall, and
`pin_reach = 6.9`. The pins then go into the sockets exactly as far as the thermostat's do, and
the plate's own height (`uwp_face_z`) no longer matters, as long as it's under 10 mm. The shell's skirt rests on
the wall, and the grip ribs hold the plate's side edges in place of the prongs.

Use pins that match the thermostat's: 1.0 mm round, gold-plated brass (machined pins or cut brass rod).
- **Module build:** press 6.9 mm through the printed back plate, plus its 3 mm thickness, plus a few mm for the wire: about 12 mm pins.
- **PCB:** solder them into the 1.1 mm plated holes with 6.9 mm projecting from the back. They're about 9.5 mm long overall.

For both builds, set the projection with a 6.9 mm spacer block, not by eye.

## Pin positions

Only five of the 16 sockets are used. They match the wiring at your plates:

| Column | Socket | Terminal | Wire |
|---|---|---|---|
| left | 3rd from top | Y | yellow |
| left | 5th | G | green |
| left | 6th | C | blue |
| right | 5th | W | white |
| right | 7th | R | red |

Rc stays unused. The UWP's blue slider jumpers R and Rc on these single-transformer systems.
The labels are engraved beside each pin on the back plate's front face.

## Fit-test procedure (breaker off)

1. Enter your measurements and print `fit_test`.
2. Lay it on a UWP: all 16 holes should sit centered over the sockets, and the outline should match the plate.
3. Push a pin through each of the five marked holes. Each should slide into its socket with the
   same feel as the Honeywell's pins.
4. The edge walls should press onto the plate snugly. Adjust `grip_interf` (looser or tighter) and `grip_y` to suit.
5. With the breaker still off, use a meter to check continuity from each pin to the screw of the matching UWP terminal.

## Assembly

1. Press the pins into the back plate from the rear, set to `pin_reach` behind it, and solder a short lead to each tail.
2. Mount the modules in their pockets: relay board and rectifier strip on the 5 mm standoffs (the pin tails run under them),
   buck and XIAO in the top row (XIAO antenna toward the top edge), SHT45 in the bottom chamber.
   Run the STEMMA cable through the gap under the partition, and plug the gap around it with a scrap of foam.
3. Melt the four heat-set inserts into the shell bosses.
4. Bench-test per `docs/hardware.md` **before** the first install.
5. On the wall: breaker off, **seal the wire hole in the wall** (putty or foam behind the UWP), press the back plate onto the UWP,
   slide the shell over it, and screw them together through the back plate.

Sealing the wire hole matters. Air from inside the wall flows out through it, and is the classic cause of a thermostat
that reads too cold or too hot.

## Shared geometry

The numeric parameters at the top of `thermostat.scad` are also read by `hardware/pcb/tools/design.py`:
the UWP socket positions, pin diameter, board outline, mounting holes, and USB and LED positions.
Change them here. Before the board is routed, re-run the PCB generators; after that, move the parts in KiCad to match.

## Size and layout

With the typical module sizes in the model, the enclosure is about 100 × 122 mm and stands 40 mm off the wall.
Most of that comes from the 4-channel relay board (75 × 55 × 19 mm). Once your parts arrive, put their real sizes into the
**Modules** group; the pockets and standoffs follow. A smaller relay board with SMD relays, or later a custom PCB, would
shrink the depth noticeably.
