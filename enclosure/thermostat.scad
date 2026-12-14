// ESP32 thermostat enclosure: mounts on the existing Honeywell/Resideo UWP16 wall plate.
//
// Two builds share this file:
//   modules - printed back plate with pins + off-the-shelf modules (parts: shell, backplate)
//   pcb     - the custom board in hardware/pcb IS the back plate (part: shell_pcb)
// Either way, contact pins sit where the Honeywell thermostat's pins went, plug
// into the UWP's sockets, and pick up R, C, W, Y, G without touching the wall
// wiring. The shell is fastened from behind (no visible screws).
//
// This file is the single source of truth for the UWP and board geometry:
// hardware/pcb/tools/design.py reads the numeric parameters below.
//
// Coordinates: X right, Y up, Z out of the wall (Z=0 at the wall).
// Origin in X/Y = center of the UWP terminal body (excluding the top screw tab).
//
// Retention: friction ribs inside the shell skirt grip the UWP's side edges,
// and the shell is screwed to the back plate, so the pins only carry current.
//
// Print: PETG or ASA, 0.2 mm layers, no supports (all parts are already in print orientation).
//   shell     - front face down
//   backplate - rear face down; press the pins in from the rear afterwards
//   fit_test  - flat, ~15 min. Print this FIRST to check the UWP measurements.
//   shell_pcb - front face down; shell for the custom PCB
//
// Render a part from the command line:
//   openscad -D 'part="shell"' -o shell.stl thermostat.scad

/* [Part] */
part = "assembly"; // [assembly, shell, backplate, fit_test, assembly_pcb, shell_pcb]

/* [UWP16 interface] */
// Measured: plate 55.8 x 55; plate hole columns 45 apart, thermostat pin columns 43.9; plate holes span 35.8 top-to-bottom center;
// thermostat pins span 34.7 (8 pins, 4.957 pitch). We copy the thermostat's pins, centered on the
// plate's hole column. Photo estimates (verify with the fit test): tab size.
// Plate width across both terminal columns including the release tabs (mm)
uwp_body_w = 55.8;
// From top of the terminal columns to bottom of the screw ears, without the top tab (mm)
uwp_body_h = 55;
// Top screw tab width (mm)
uwp_tab_w = 24;
// Top screw tab height above the terminal body (mm)
uwp_tab_h = 11;
// Height of the plate's front contact face above the wall (mm); estimate, only for previews
uwp_face_z = 8;
// Rear face of our back plate / PCB above the wall. Copied from the Honeywell TH4110U: its
// back rests on the wall with a 10 mm pocket around the plate, and its 1.0 mm pins stand
// 6.9 mm out of the pocket floor. So the pins end 3.1 mm from the wall whatever the plate's
// own height (it only has to be under mount_z). Must stay plain numbers: design.py parses this file.
mount_z = 10;
// Center-to-center distance between the left and right socket columns (mm)
sock_dx = 43.9;  // thermostat pins, left to right (plate holes measure 45)
// Vertical pitch between sockets in a column (mm)
sock_pitch = 4.957;  // 34.7 / 7 (plain numbers only: design.py parses this file)
// Top socket center, measured down from the top of the terminal body (mm)
sock_top_from_top = 6.85;  // pin column centered on the holes: 6.3 + (35.8 - 34.7) / 2
// Socket hole diameter at the plate face (mm)
sock_d = 1.6;
// Diameter of the pins you will use (match a Honeywell thermostat pin) (mm)
pin_d = 1.0;
// Interference allowance for pressing pins into printed holes (mm, + is looser)
pin_hole_extra = 0.1;
// How far pins project behind the back plate into the sockets (mm)
pin_reach = 6.9;  // measured on the thermostat

/* [Retention ribs gripping the UWP side edges] */
// Y centers of the ribs (mm): pick straight edge sections between the release tabs
grip_y = [-12, 14];
grip_w = 6;
// Interference with the UWP edge (mm); raise if loose, lower if it won't go on
grip_interf = 0.25;

/* [Enclosure] */
wall = 2.0;
corner_r = 6;
// Electronics bay depth in front of the back plate (tallest module + standoff + 2 mm)
bay_d = 27;
bp_t = 3.0;
// Interior footprint
in_w = 96;
in_h = 118;
// Interior center relative to the UWP body center (move up to cover the screw tab)
enc_dy = 8;
// Clearance between back plate and shell walls
fit = 0.3;
// Sensor chamber height at the bottom of the interior
sens_h = 24;
part_t = 1.6;

/* [Fasteners: M2.5 heat-set inserts, screws from the back] */
insert_d = 3.6;
insert_l = 5;
boss_d = 7;
screw_d = 2.8;
screw_head_d = 5.0;

/* [Modules: typical listing sizes; replace with measured parts] */
relay_size = [75, 55];     // 4-channel relay module PCB
relay_pos = [-8, -3];      // pocket center (interior coordinates)
relay_standoff = 5;        // room for pin tails + wires under the module
buck_size = [43, 21];      // LM2596HV module
buck_pos = [15, 43];
xiao_size = [21, 17.8];    // XIAO ESP32-C6 (antenna toward the top edge)
xiao_pos = [-24, 44];
rect_size = [12, 42];      // bridge + capacitor strip (perfboard)
rect_pos = [39.8, -3];
sht_size = [25.4, 17.8];   // Adafruit SHT45 STEMMA QT
pocket_wall = 1.2;
pocket_h = 3;
pocket_clear = 0.5;

/* [Custom PCB (hardware/pcb); UWP coordinates, mm] */
pcb_x0 = -40;
pcb_x1 = 40;
pcb_y0 = -54;
pcb_y1 = 50;
pcb_t = 1.6;
pcb_hole_x = 36;          // M2.5 holes at (+-pcb_hole_x, pcb_hole_y_top / pcb_hole_y_bot)
pcb_hole_y_top = 46;
pcb_hole_y_bot = -50;
// Space in front of the board: tallest part is the 7.7 mm electrolytic
pcb_bay_d = 11;
// USB-C receptacle center on the left board edge, and the status LED
pcb_usb_y = -28;
pcb_led_x = -1;
pcb_led_y = 29;
// Sensor chamber walls around the slotted sensor island at the bottom
pcb_sens_half_w = 10.5;
pcb_sens_top = -39;

/* [Hidden] */
$fn = 40;
assert(uwp_face_z < mount_z, "the UWP plate must fit under the back plate");
eps = 0.01;

// UWP sockets, top to bottom (from the plate labels)
left_labels  = ["S", "S", "Y", "Y2", "G", "C", "U", "U"];
right_labels = ["A", "O/B", "W2", "E", "W", "K", "R", "Rc"];
// The five terminals this system uses: [column (-1 left / +1 right), row]
used = [[-1, 2], [-1, 4], [-1, 5], [1, 4], [1, 6]]; // Y, G, C, W, R

enc_w = in_w + 2 * wall;
enc_h = in_h + 2 * wall;
z_bp_back = mount_z;
z_bp_front = mount_z + bp_t;
enc_d = z_bp_front + bay_d + wall;
in_cy = enc_dy;                                // interior center Y (UWP coords)
sens_top = in_cy - in_h / 2 + sens_h;          // underside of the partition

function sock_xy(col, row) = [col * sock_dx / 2, uwp_body_h / 2 - sock_top_from_top - row * sock_pitch];
function to_uwp(p) = [p[0], p[1] + in_cy];     // interior coords -> UWP coords

screw_pos = [for (sx = [-1, 1], sy = [-1, 1])
    [sx * (in_w / 2 - boss_d / 2 - 0.5), in_cy + sy * (in_h / 2 - boss_d / 2 - 0.5)]];

module rrect(w, h, r) {
    offset(r) square([w - 2 * r, h - 2 * r], center = true);
}

module slots(n, len, w, pitch) {
    for (i = [0 : n - 1])
        translate([(i - (n - 1) / 2) * pitch, 0]) rrect(w, len, w / 2 - eps);
}

// ---------------------------------------------------------------- shell
module shell() {
    difference() {
        union() {
            difference() {
                translate([0, in_cy, 0]) linear_extrude(enc_d) rrect(enc_w, enc_h, corner_r);
                translate([0, in_cy, -eps]) linear_extrude(enc_d - wall + eps) rrect(in_w, in_h, corner_r - wall);
            }
            // Partition: sensor chamber below, electronics above. Stops just short of the back plate.
            translate([-in_w / 2, sens_top, z_bp_front + 0.3]) cube([in_w, part_t, enc_d - wall - z_bp_front - 0.3 + eps]);
            // Screw bosses: back plate rests on their ends.
            for (p = screw_pos) translate([p[0], p[1], z_bp_front]) cylinder(d = boss_d, h = enc_d - wall - z_bp_front + eps);
            // Grip ribs: from the skirt wall in to the UWP edge, with a lead-in at the wall end.
            for (sx = [-1, 1], y = grip_y) let (x0 = sx * (uwp_body_w / 2 - grip_interf), x1 = sx * (in_w / 2 + eps))
                hull() {
                    translate([min(x0, x1) + (sx > 0 ? 1 : 0), y - grip_w / 2, 0]) cube([abs(x1 - x0) - 1, grip_w, eps]);
                    translate([min(x0, x1), y - grip_w / 2, 1]) cube([abs(x1 - x0), grip_w, z_bp_back - 1 - 0.3]);
                }
            // Ledge all round so the back plate seats squarely.
            translate([0, in_cy, z_bp_front])
                linear_extrude(1.2) difference() { rrect(in_w + eps, in_h + eps, corner_r - wall); rrect(in_w - 3, in_h - 3, corner_r - wall - 1.5); }
        }
        for (p = screw_pos) translate([p[0], p[1], z_bp_front - eps]) cylinder(d = insert_d, h = insert_l);

        // Sensor chamber: room air in through the bottom, out through the lower front.
        translate([0, in_cy - enc_h / 2 - eps, z_bp_front + bay_d / 2]) rotate([-90, 0, 0])
            linear_extrude(wall + 2 * eps) slots(9, bay_d - 8, 3, 8);
        translate([0, in_cy - in_h / 2 + sens_h / 2, enc_d - wall - eps])
            linear_extrude(wall + 2 * eps) rotate(90) slots(6, 60, 2.4, 3.2 + 0.6);
        // Electronics bay: chimney out through the top.
        translate([0, in_cy + enc_h / 2 - wall - eps, z_bp_front + bay_d / 2]) rotate([-90, 0, 0])
            linear_extrude(wall + 2 * eps) slots(9, bay_d - 8, 3, 8);
    }
}

// ---------------------------------------------------------------- back plate
module pocket(size, pos, h = pocket_h) {
    p = to_uwp(pos);
    translate([p[0], p[1], z_bp_front - eps]) linear_extrude(h + eps) difference() {
        square([size[0] + 2 * (pocket_clear + pocket_wall), size[1] + 2 * (pocket_clear + pocket_wall)], center = true);
        square([size[0] + 2 * pocket_clear, size[1] + 2 * pocket_clear], center = true);
        // Gaps in each side for wires and zip ties
        square([size[0] * 0.4, size[1] + 10], center = true);
        square([size[0] + 10, size[1] * 0.4], center = true);
    }
}

module standoffs(size, pos, h) {
    p = to_uwp(pos);
    for (sx = [-1, 1], sy = [-1, 1])
        translate([p[0] + sx * (size[0] / 2 - 3), p[1] + sy * (size[1] / 2 - 3), z_bp_front - eps])
            cylinder(d = 5, h = h + eps);
}

module pin_holes(all = false) {
    list = all ? [for (c = [-1, 1], r = [0 : 7]) [c, r]] : used;
    for (u = list) let (p = sock_xy(u[0], u[1]))
        translate([p[0], p[1], -50]) cylinder(d = pin_d + pin_hole_extra, h = 100, $fn = 16);
}

module backplate() {
    difference() {
        union() {
            translate([0, in_cy, z_bp_back]) linear_extrude(bp_t) rrect(in_w - 2 * fit, in_h - 2 * fit, corner_r - wall - fit);
            pocket(relay_size, relay_pos);
            standoffs(relay_size, relay_pos, relay_standoff);
            pocket(buck_size, buck_pos);
            standoffs(buck_size, buck_pos, 3);
            standoffs(rect_size, rect_pos, relay_standoff);
            pocket(xiao_size, xiao_pos);
            pocket(rect_size, rect_pos, relay_standoff + 2);
            pocket(sht_size, [0, -in_h / 2 + sens_h / 2]);
            // Raised bosses around the pins so they are held over a longer length
            for (u = used) let (p = sock_xy(u[0], u[1]))
                translate([p[0], p[1], z_bp_front - eps]) cylinder(d = 4, h = 2);
        }
        pin_holes();
        // Countersunk screw holes from the back
        for (p = screw_pos) {
            translate([p[0], p[1], -1]) cylinder(d = screw_d, h = 50);
            translate([p[0], p[1], z_bp_back - eps]) cylinder(d1 = screw_head_d + 0.4, d2 = screw_d, h = (screw_head_d - screw_d) / 2 + 0.2);
        }
        // Terminal labels engraved on the front face next to each pin
        for (u = used) let (p = sock_xy(u[0], u[1]), lbl = u[0] < 0 ? left_labels[u[1]] : right_labels[u[1]])
            translate([p[0] + u[0] * -4.5, p[1], z_bp_front - 0.6])
                linear_extrude(1) text(lbl, size = 3, halign = u[0] < 0 ? "left" : "right", valign = "center");
    }
}

// ---------------------------------------------------------------- fit test
// A 2 mm plate with every socket position as a through hole and the UWP outline.
// Lay it on a UWP (breaker OFF): every hole should sit over a socket, the
// outline should match the plate, and pins pushed through the five marked
// holes should seat. Ribs on the edges test the grip interference.
module fit_test() {
    t = 2;
    difference() {
        union() {
            linear_extrude(t) difference() {
                rrect(uwp_body_w + 4, uwp_body_h, 4);
                square([sock_dx - 12, uwp_body_h - 30], center = true);
            }
            // Edge walls with grip ribs, 5 mm tall
            for (sx = [-1, 1]) {
                translate([sx * (uwp_body_w / 2 + 1) - 1, -uwp_body_h / 2, 0]) cube([2, uwp_body_h, t + 5]);
                for (y = grip_y) translate([sx > 0 ? uwp_body_w / 2 - grip_interf : -uwp_body_w / 2 - eps, y - grip_w / 2, 0])
                    cube([grip_interf + eps, grip_w, t + 5]);
            }
        }
        translate([0, 0, -uwp_face_z]) pin_holes(all = true);
        for (u = used) let (p = sock_xy(u[0], u[1]))
            translate([p[0], p[1], -eps]) cylinder(d1 = pin_d + 2, d2 = pin_d, h = 0.8);
    }
}

// ---------------------------------------------------------------- shell for the custom PCB
pcb_in_x0 = pcb_x0 - 0.5;
pcb_in_x1 = pcb_x1 + 0.5;
pcb_in_y0 = pcb_y0 - 0.5;
// Cover the UWP's top screw tab, which reaches above the board.
pcb_in_y1 = max(pcb_y1 + 0.5, uwp_body_h / 2 + uwp_tab_h + 1);
pcb_in_w = pcb_in_x1 - pcb_in_x0;
pcb_in_h = pcb_in_y1 - pcb_in_y0;
pcb_cy = (pcb_in_y0 + pcb_in_y1) / 2;
z_pcb_top = mount_z + pcb_t;
pcb_enc_d = z_pcb_top + pcb_bay_d + wall;
pcb_holes = [for (sx = [-1, 1]) for (y = [pcb_hole_y_top, pcb_hole_y_bot]) [sx * pcb_hole_x, y]];

module shell_pcb() {
    inner_front = pcb_enc_d - wall;
    difference() {
        union() {
            difference() {
                translate([0, pcb_cy, 0]) linear_extrude(pcb_enc_d) rrect(pcb_in_w + 2 * wall, pcb_in_h + 2 * wall, corner_r);
                translate([0, pcb_cy, -eps]) linear_extrude(inner_front + eps) rrect(pcb_in_w, pcb_in_h, corner_r - wall);
            }
            // Bosses press the board onto the UWP face; screws come from behind the board.
            for (h = pcb_holes) translate([h[0], h[1], z_pcb_top]) cylinder(d = boss_d, h = inner_front - z_pcb_top + eps);
            // Sensor chamber: three walls down to just above the board; the shell bottom closes it.
            translate([0, 0, z_pcb_top + 0.3]) linear_extrude(inner_front - z_pcb_top - 0.3 + eps) {
                for (sx = [-1, 1]) translate([sx * pcb_sens_half_w - part_t / 2, pcb_in_y0 - eps]) square([part_t, pcb_sens_top - pcb_in_y0 + part_t]);
                translate([-pcb_sens_half_w - part_t / 2, pcb_sens_top]) square([2 * pcb_sens_half_w + part_t, part_t]);
            }
            // Grip ribs on the UWP side edges (same as the module shell).
            for (sx = [-1, 1], y = grip_y) let (x0 = sx * (uwp_body_w / 2 - grip_interf), x1 = sx * (pcb_in_w / 2 + eps))
                hull() {
                    translate([min(x0, x1) + (sx > 0 ? 1 : 0), y - grip_w / 2, 0]) cube([abs(x1 - x0) - 1, grip_w, eps]);
                    translate([min(x0, x1), y - grip_w / 2, 1]) cube([abs(x1 - x0), grip_w, z_pcb_top - 1 - 0.3]);
                }
        }
        for (h = pcb_holes) translate([h[0], h[1], z_pcb_top - eps]) cylinder(d = insert_d, h = insert_l);

        // Sensor chamber vents: bottom wall and lower front.
        translate([0, pcb_in_y0 - wall - eps, z_pcb_top + pcb_bay_d / 2]) rotate([-90, 0, 0])
            linear_extrude(wall + 2 * eps) slots(5, pcb_bay_d - 4, 2.4, 3.6);
        translate([0, (pcb_in_y0 + pcb_sens_top) / 2, inner_front - eps])
            linear_extrude(wall + 2 * eps) rotate(90) slots(4, 2 * pcb_sens_half_w - 4, 2.0, 3.0);
        // Electronics bay: inlet slots in the bottom wall outside the chamber, chimney at the top.
        for (sx = [-1, 1]) translate([sx * (pcb_sens_half_w + 15), pcb_in_y0 - wall - eps, z_pcb_top + pcb_bay_d / 2]) rotate([-90, 0, 0])
            linear_extrude(wall + 2 * eps) slots(4, pcb_bay_d - 4, 2.4, 5);
        translate([0, pcb_in_y1 - eps, z_pcb_top + pcb_bay_d / 2]) rotate([-90, 0, 0])
            linear_extrude(wall + 2 * eps) slots(9, pcb_bay_d - 4, 2.4, 7);
        // USB-C opening in the left wall: flash or power on the bench without opening the shell.
        translate([pcb_in_x0 - wall - eps, pcb_usb_y, z_pcb_top + 1.6]) rotate([0, 90, 0])
            linear_extrude(wall + 2 * eps) rrect(7, 12.5, 2);
        // Status LED window
        translate([pcb_led_x, pcb_led_y, inner_front - eps]) cylinder(d = 2.5, h = wall + 2 * eps);
    }
}

module pcb_ghost() {
    color("DarkGreen") translate([0, 0, mount_z]) linear_extrude(pcb_t) difference() {
        translate([(pcb_x0 + pcb_x1) / 2, (pcb_y0 + pcb_y1) / 2]) rrect(pcb_x1 - pcb_x0, pcb_y1 - pcb_y0, 3);
        for (h = pcb_holes) translate(h) circle(d = 2.7);
    }
}

// ---------------------------------------------------------------- reference UWP (preview only)
module uwp_ghost() {
    color("white", 0.5) {
        linear_extrude(uwp_face_z) rrect(uwp_body_w, uwp_body_h, 4);
        translate([0, uwp_body_h / 2 + uwp_tab_h / 2 - 2, 0]) linear_extrude(uwp_face_z / 2) rrect(uwp_tab_w, uwp_tab_h + 4, uwp_tab_w / 2 - eps);
    }
    for (c = [-1, 1], r = [0 : 7]) let (p = sock_xy(c, r))
        color("black") translate([p[0], p[1], uwp_face_z - 0.5]) cylinder(d = sock_d, h = 0.6);
}

if (part == "shell") {
    // Printing orientation: front face on the bed.
    translate([0, 0, enc_d]) rotate([180, 0, 0]) shell();
} else if (part == "backplate") {
    translate([0, 0, -z_bp_back]) backplate();
} else if (part == "shell_pcb") {
    translate([0, 0, pcb_enc_d]) rotate([180, 0, 0]) shell_pcb();
} else if (part == "assembly_pcb") {
    uwp_ghost();
    pcb_ghost();
    for (u = used) let (p = sock_xy(u[0], u[1]))
        color("gold") translate([p[0], p[1], mount_z - pin_reach]) cylinder(d = pin_d, h = pin_reach + pcb_t + 1.5, $fn = 12);
    %shell_pcb();
} else if (part == "fit_test") {
    fit_test(); // wall-side face up: walls and ribs point toward the UWP
} else {
    uwp_ghost();
    color("SteelBlue") backplate();
    for (u = used) let (p = sock_xy(u[0], u[1]))
        color("gold") translate([p[0], p[1], z_bp_back - pin_reach]) cylinder(d = pin_d, h = pin_reach + bp_t + 4, $fn = 12);
    %shell();
}
