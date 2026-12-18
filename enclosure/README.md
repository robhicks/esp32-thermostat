# Enclosure

`thermostat.scad` is a parametric OpenSCAD model of an enclosure that mounts on the existing
**Honeywell/Resideo UWP16** wall plates. Pins in our back plate plug into the UWP's contact
sockets where the Honeywell's pins went, so the wall wiring stays as it is. Switching back to
the Honeywell is just unclipping ours.

Parts:

| Part | Print orientation | Notes |
|---|---|---|
| `shell_pcb` | front face down | Shell for the custom PCB (`hardware/pcb`): 85 × 109 × 26 mm, with a sensor chamber over the board's slotted island, a USB-C opening in the left wall and an LED window. The board is the back plate. |
| `collar` | base down | PCB build: frame between the wall and the board. Four snap fingers hook the UWP's top and bottom grooves; its posts take the shell's 4 × M2.5×12 screws. |
| `fit_test` | flat | 2 mm plate cut to the UWP outline with all 16 pin holes. Fits on the UWP and in the Honeywell's pocket. ~10 min. |
| `snap_test` | base down | The middle of `collar` without the posts, to try the snap fingers on the UWP, with a deck that guides a pin into each used socket. Checks the top offset. ~25 min. |
| `backplate` | rear face down | Carries the pins, module pockets and standoffs. Electronics are assembled on it. |
| `shell` | front face down | Module build: covers everything down to the wall; 4 × M2.5 heat-set inserts take the screws. |
| `collar_module` | base down | Module build: the same snap collar, sized to `shell`. Its posts take 4 × M2.5×12 screws through the back plate into the shell's inserts. |

Every part is already in print orientation, and none need supports. `snap_test`'s deck is a 61 mm bridge: enable your
slicer's bridging settings. Its holes sit near the walls, where sag is smallest. Use PETG or ASA.

```sh
openscad -D 'part="fit_test"'  -o fit_test.stl  thermostat.scad
openscad -D 'part="snap_test"' -o snap_test.stl thermostat.scad
openscad -D 'part="collar"'    -o collar.stl    thermostat.scad
openscad -D 'part="collar_module"' -o collar_module.stl thermostat.scad
openscad -D 'part="backplate"' -o backplate.stl thermostat.scad
openscad -D 'part="shell"'     -o shell.stl     thermostat.scad
```

Open `thermostat.scad` in the OpenSCAD GUI to see the assembly over a ghost UWP
(Customizer panel: all parameters, grouped).

Exported parts are in `stl/`, made from the current parameters. They aren't kept in version control:
after changing a parameter, re-export with
`for p in fit_test snap_test collar collar_module shell backplate shell_pcb; do openscad -D "part=\"$p\"" -o stl/$p.stl thermostat.scad; done`.

## Status: UWP measurements

Measured (calipers):

| Parameter | Value | Measured on |
|---|---|---|
| `uwp_body_w` × `uwp_body_h` | 55.8 × 55 mm | UWP16 plate |
| `sock_dx` | 44.4 mm | thermostat pins, 45.4 outside-to-outside minus one pin, measured in the pocket (rough; the plate's holes measure 45) |
| `uwp_ear_w` | 57.9 mm | width across the bottom mounting ears |
| `uwp_ear_top_from_top` | 42.2 mm | top of the terminal body to the top of the bottom ears |
| `uwp_tab_w` | 26.5 mm | top screw tab |
| `uwp_face_z` | 10.5 mm | front face above the wall, at the corners by the pins (the access door bulges slightly higher) |
| `uwp_groove_z0`, `uwp_groove_z1`, `uwp_groove_d` | 8.7, 10.5, 1.0 mm | groove in the top and bottom edges, with a lip in front of it. Top: full width. Bottom: three 17.4 mm segments split by 2.85 mm ribs |
| `sock_pitch` | 5.0 mm | thermostat pins: 8 per column, 36.0 outside top to bottom minus one pin = 35.0 (rough; the plate's holes span 35.8) |
| `sock_top_from_top` | 5.3 mm | top socket's center down to the top edge of the terminal body (not the screw tab), on the plate. The earlier 6.7 estimate put `snap_test`'s pins 1.4 mm low |

The model copies the **thermostat's pins** rather than the plate's holes, because the pins are known to
fit. The top socket's position comes from the plate itself, and step 5 of the fit test confirms it.

**Verified on the plate (2026-12-18):** a PLA `snap_test` at `sock_top_from_top` = 5.3 mm passed steps 4–6. All four
fingers clicked and held, loose pins seated in all five sockets, and each pin had continuity to its terminal screw.
Snap force still has to be judged on a PETG or ASA `collar`; PLA is stiffer, so don't tune `snap_angle` or `snap_t` from it.

Still estimated from the photos:

| Parameter | What to measure |
|---|---|
| `sock_d` | Socket hole diameter at the face |
| `uwp_tab_h` | Top screw tab height (now 11) |

### Pins and mounting height (measured on a TH4110U)

The thermostat's back stands about **1 mm off the wall**, with a **10 mm deep pocket** around the UWP plate. Tabs
at the top and bottom of the pocket hook the plate's top and bottom grooves. Its 16 contact pins are **round, 1.0 mm
in diameter, and stand 6.9 mm** out of the pocket floor, so their tips end about 4.1 mm from the wall.

The model copies this: `mount_z = 11` puts the back of our back plate or PCB 11 mm off the wall, 0.5 mm in front of
the plate's face, and `pin_reach = 6.9`. The pins then go into the sockets exactly as far as the thermostat's do.
The shell's skirt rests on the wall.

Retention (both builds): the `collar` (`collar_module` for the module build) sits between the wall and the board or back plate, its base 1 mm off the wall. Four flexible
fingers hook the lip in front of the grooves: two either side of the screw tab (`snap_top_x`) and two on the bottom
groove's side segments (`snap_bot_x`). Its window around the plate has small corner radii (`collar_window_r`) so it seats.
The hooks' holding faces slope at `snap_angle` (40°), so a firm pull releases them. There's no release tab to press,
because the shell covers the fingers. The side edges carry the terminals' release levers, so nothing grips there.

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
2. **On the UWP:** lay `fit_test` on the plate's front face, countersunk side toward the wall. The outline should sit
   just inside the plate's edges, and all 16 holes should sit centered over the sockets.
3. **In the Honeywell:** drop `fit_test` into the thermostat's pocket, countersunk side facing out. All 16 of its pins should come
   through the holes without bending. This checks the pin positions against the real pins.
   Steps 2 and 3 check the spacing (`sock_dx`, `sock_pitch`), not the top offset: nothing in them ties the holes to
   the plate's edges.
4. Print `snap_test`. Hold it with the flat base toward the wall and the deck facing you, then push it
   straight over the UWP until the fingers click. All four should click into the grooves,
   hold against a light pull and come off with a firm one. Too hard to push on or pull off: raise `snap_angle`
   or thin `snap_t`. Too easy: lower `snap_angle`. Hooks not catching: check the groove heights (`uwp_groove_z0`, `uwp_groove_z1`).
5. **Top offset:** with `snap_test` clipped on, push a loose 1.0 mm pin (or 18 AWG solid wire), at least 20 mm long, through each of the
   deck's five holes. The collar locates the deck the way it will locate the board, so each pin lands where the
   board's would. Each should drop straight into its socket and seat with the same feel as the Honeywell's pins.
   If a hole is too tight for the pin, open it with a 1.0-1.1 mm drill by hand; don't force the pin.
   A pin that stops on the plate's face, or only goes in while it drags the test piece up or down, means
   `sock_top_from_top` is off. Pins that all miss in the same direction confirm it: measure the offset with calipers
   (plate's top edge to the top socket's center), update it, and reprint. The socket entries forgive about 0.3 mm,
   so this proves the board will seat, but calipers give the number.
6. With the breaker still off and the pins still in, use a meter to check continuity from each pin to the screw of the matching UWP terminal.

## Assembly (PCB build)

1. Solder the pins with 6.9 mm projecting (spacer block), and melt the four M2.5 heat-set inserts into the `shell_pcb` bosses.
2. Lay the board face down in the shell, set the `collar` on its back, and drive 4 × M2.5×12 screws through the collar's posts
   and the board into the inserts.
3. On the wall (breaker off, wire hole sealed): line the pins up with the sockets and press straight on until all four fingers click.
   Pull straight off to remove.

## Assembly (module build)

1. Press the pins into the back plate from the rear, set to `pin_reach` behind it, and solder a short lead to each tail.
2. Mount the modules in their pockets: relay board and rectifier strip on the 5 mm standoffs (the pin tails run under them),
   buck and XIAO in the top row (XIAO antenna toward the top edge), SHT45 in the bottom chamber.
   Run the STEMMA cable through the gap under the partition, and plug the gap around it with a scrap of foam.
3. Melt the four heat-set inserts into the shell bosses.
4. Lay the back plate face down in the shell, set `collar_module` on its back, and drive 4 × M2.5×12 screws through the
   collar's posts and the back plate into the inserts.
5. Bench-test per `docs/hardware.md` **before** the first install.
6. On the wall: breaker off, **seal the wire hole in the wall** (putty or foam behind the UWP), line the pins up with the
   sockets and press straight on until all four fingers click. Pull straight off to remove.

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
