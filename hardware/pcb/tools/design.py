"""Single source of truth for the thermostat PCB: parts, nets, and placement.

Both generators read this file:
  gen_sch.py -> thermostat.kicad_sch (label-connected schematic)
  gen_pcb.py -> thermostat.kicad_pcb (placed footprints, outline, zones; unrouted)

Coordinates for placement are in "UWP space": millimeters, origin at the center
of the UWP16 terminal body, X right, Y up (the same frame as
enclosure/thermostat.scad). The UWP socket geometry is read from that .scad file,
so the board and the enclosure always agree.
"""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[3]
SCAD = ROOT / "enclosure" / "thermostat.scad"


def scad_params():
    text = SCAD.read_text()
    out = {}
    for name, val in re.findall(r"^(\w+)\s*=\s*([-\d.]+)\s*;", text, re.M):
        out[name] = float(val)
    return out


P = scad_params()


def socket(col, row):
    """UWP socket center. col: -1 left / +1 right; row 0 = top."""
    return (col * P["sock_dx"] / 2, P["uwp_body_h"] / 2 - P["sock_top_from_top"] - row * P["sock_pitch"])


# Board outline (UWP space), from the pcb_* parameters in the .scad.
BOARD = dict(x0=P["pcb_x0"], x1=P["pcb_x1"], y0=P["pcb_y0"], y1=P["pcb_y1"], r=3.0)
# Sensor island: U-shaped slot (1.5 mm wide) around it, 6 mm neck toward the board.
ISLAND = dict(half_w=7.5, y_bot=-50.5, y_top=-42.0, slot=1.5, neck_half=3.0)
MOUNT_HOLES = [(sx * P["pcb_hole_x"], y) for sx in (-1, 1) for y in (P["pcb_hole_y_top"], P["pcb_hole_y_bot"])]

# Footprint shorthands
R0603 = "Resistor_SMD:R_0603_1608Metric"
C0603 = "Capacitor_SMD:C_0603_1608Metric"
C0805 = "Capacitor_SMD:C_0805_2012Metric"
C1210 = "Capacitor_SMD:C_1210_3225Metric"
SMA = "Diode_SMD:D_SMA"
TP = "TestPoint:TestPoint_Pad_D1.5mm"
UWP_PIN = "thermostat:UWP16_Pin"

parts = []


def part(ref, lib_id, value, fp, pins, at, rot=0, mpn="", dnp=False, note=""):
    parts.append(dict(ref=ref, lib_id=lib_id, value=value, footprint=fp, pins=pins,
                      at=at, rot=rot, mpn=mpn, dnp=dnp, note=note))


def R(ref, value, a, b, at, rot=0, mpn="generic thick film, 1%, 0603"):
    part(ref, "Device:R_Small", value, R0603, {"1": a, "2": b}, at, rot, mpn)


def C(ref, value, a, b, at, rot=0, fp=C0603, mpn=""):
    # Value carries capacitance, voltage and dielectric, so the BOM is enough to buy from.
    size = fp.split("_")[-2] if fp.startswith("Capacitor_SMD:C_") else ""
    part(ref, "Device:C_Small", value, fp, {"1": a, "2": b}, at, rot, mpn or f"generic MLCC {size}")


# ------------------------------------------------------------------ UWP16 contact pins
# Plated holes at the UWP socket positions; pins are soldered in and project
# out of the back of the board into the wall plate's sockets.
for ref, net, col, row, dnp in [
    ("P1", "UWP_R", 1, 6, False),
    ("P2", "UWP_C", -1, 5, False),
    ("P3", "UWP_W", 1, 4, False),
    ("P4", "UWP_Y", -1, 2, False),
    ("P5", "UWP_G", -1, 4, False),
    ("P6", "UWP_W2", 1, 2, True),
    ("P7", "UWP_Y2", -1, 3, True),
]:
    # One Value for all pins so the BOM groups them; the board's silk letter comes from the net.
    part(ref, "Connector_Generic:Conn_01x01", "UWP pin", UWP_PIN, {"1": net},
         socket(col, row), dnp=dnp, mpn="1.0 mm round pin, gold-plated brass, ~9.5 mm: 6.9 mm out of the back (see enclosure/README.md)",
         note="fit pin only if that stage is used" if dnp else "")

# ------------------------------------------------------------------ 24VAC input -> VIN
part("F1", "Device:Polyfuse_Small", "0.3A hold 60V", "Fuse:Fuse_1812_4532Metric",
     {"1": "UWP_R", "2": "AC_R"}, (25, -14), mpn="MF-MSMF030/60-2")
part("D1", "Diode:SMAJ40CA", "SMAJ40CA", SMA, {"1": "AC_R", "2": "UWP_C"}, (14, -13), mpn="SMAJ40CA")
part("D2", "Diode_Bridge:ABS10", "ABS10", "Diode_SMD:Diode_Bridge_Diotec_ABS",
     {"1": "VIN", "2": "GND", "3": "AC_R", "4": "UWP_C"}, (3, -13), mpn="ABS10")
part("C1", "Device:C_Polarized_Small", "47u 63V", "Capacitor_SMD:CP_Elec_6.3x7.7",
     {"1": "VIN", "2": "GND"}, (9, 26), mpn="aluminium electrolytic, 6.3x7.7 SMD, 63V, 105C, low ESR")
part("D3", "Diode:B160-E3", "B160", SMA, {"1": "VIN", "2": "VBUS"}, (-20, -28), rot=90, mpn="B160-E3")

# ------------------------------------------------------------------ 3.3V buck (LMR36510: 4.2-65V in, 1A, FB = 1.0V)
part("U1", "Regulator_Switching:LMR36510ADDA", "LMR36510ADDA",
     "Package_SO:Texas_HTSOP-8-1EP_3.9x4.9mm_P1.27mm_EP2.95x4.9mm_Mask2.4x3.1mm_ThermalVias",
     {"1": "GND", "2": "VIN", "3": "BUCK_EN", "4": None, "5": "BUCK_FB", "6": "BUCK_VCC",
      "7": "BUCK_BOOT", "8": "BUCK_SW", "9": "GND"}, (25, 35), mpn="LMR36510ADDAR")
C("C2", "2.2u 100V X7R", "VIN", "GND", (25, 29), fp=C1210, mpn="generic MLCC 1210 (X7R or X7S)")
C("C3", "220n 100V X7R", "VIN", "GND", (19.5, 31.5), rot=90, fp=C0805)
R("R1", "100k", "VIN", "BUCK_EN", (19.5, 35), rot=90)
C("C4", "1u 16V X7R", "BUCK_VCC", "GND", (19.5, 38.5), rot=90)
C("C5", "100n 16V X7R", "BUCK_BOOT", "BUCK_SW", (30.5, 40.5))
part("L1", "Device:L_Small", "22u", "Inductor_SMD:L_Bourns-SRN4018",
     {"1": "BUCK_SW", "2": "+3V3"}, (33, 32), rot=90, mpn="SRN4018-220M")
R("R2", "100k 1%", "+3V3", "BUCK_FB", (24, 41.5))
R("R3", "43.2k 1%", "BUCK_FB", "GND", (24, 43.5))
C("C6", "22u 10V X5R", "+3V3", "GND", (37, 32), rot=90, fp=C0805)
C("C7", "22u 10V X5R", "+3V3", "GND", (37, 37), rot=90, fp=C0805)

# ------------------------------------------------------------------ ESP32-C6-MINI-1
esp_pins: dict[str, str | None] = {n: "GND" for n in ["1", "2", "11", "14"] + [str(i) for i in range(36, 54)]}
esp_pins.update({
    "3": "+3V3", "8": "EN",
    "12": "RLY_W", "13": "RLY_Y", "5": "RLY_G", "6": "RLY_AUX",   # IO0, IO1, IO2, IO3
    "15": "I2C_SDA", "16": "I2C_SCL",                              # IO6, IO7
    "17": "USB_DN", "18": "USB_DP",                                # IO12, IO13 (USB-Serial-JTAG)
    "22": "IO8_STRAP", "23": "BOOT",                               # IO8, IO9 (strapping)
    "29": "LED",                                                   # IO23
    "30": "RXD0", "31": "TXD0",
})
for n in ["4", "7", "9", "10", "19", "20", "21", "24", "25", "26", "27", "28", "32", "33", "34", "35"]:
    esp_pins[n] = None
part("U2", "RF_Module:ESP32-C6-MINI-1", "ESP32-C6-MINI-1", "RF_Module:ESP32-C6-MINI-1",
     esp_pins, (0, 39.25), mpn="ESP32-C6-MINI-1-N4")
C("C8", "10u 10V X5R", "+3V3", "GND", (-9, 42.4), rot=90, fp=C0805)
C("C9", "100n 16V X7R", "+3V3", "GND", (-9, 38.6), rot=90)
R("R4", "10k", "+3V3", "EN", (-11.5, 35.5), rot=90)
C("C10", "1u 16V X7R", "EN", "GND", (-9, 35.5), rot=90)
part("SW1", "Switch:SW_Push", "RESET", "Button_Switch_SMD:SW_SPST_TL3342",
     {"1": "EN", "2": "GND"}, (-17, 39), mpn="TL3342F160QG")
R("R5", "10k", "+3V3", "BOOT", (-11.5, 31.5), rot=90)
part("SW2", "Switch:SW_Push", "BOOT", "Button_Switch_SMD:SW_SPST_TL3342",
     {"1": "BOOT", "2": "GND"}, (-27, 39), mpn="TL3342F160QG")
R("R6", "10k", "+3V3", "IO8_STRAP", (-9, 31.5), rot=90)
LED_AT = (P["pcb_led_x"], P["pcb_led_y"])  # under the shell's LED window
R("R7", "1k", "LED", "LED_A", (LED_AT[0] - 3, LED_AT[1]))
part("D4", "Device:LED_Small", "green", "LED_SMD:LED_0603_1608Metric",
     {"1": "GND", "2": "LED_A"}, LED_AT, rot=180, mpn="generic 0603 green LED")

# ------------------------------------------------------------------ USB-C (power + flashing)
usb: dict[str, str | None] = {p: "GND" for p in ["A1", "A12", "B1", "B12", "SH"]}
usb.update({p: "VBUS" for p in ["A4", "A9", "B4", "B9"]})
usb.update({"A5": "CC1", "B5": "CC2", "A6": "USB_DP", "B6": "USB_DP", "A7": "USB_DN", "B7": "USB_DN",
            "A8": None, "B8": None})
part("J1", "Connector:USB_C_Receptacle_USB2.0_16P", "USB-C",
     "Connector_USB:USB_C_Receptacle_GCT_USB4105-xx-A_16P_TopMnt_Horizontal", usb,
     (BOARD["x0"] + 3.1, P["pcb_usb_y"]), rot=270, mpn="USB4105-GF-A")  # behind the shell's USB opening
R("R8", "5.1k", "CC1", "GND", (-29, -21.5), rot=90)
R("R9", "5.1k", "CC2", "GND", (-29, -34.5), rot=90)
part("U3", "Power_Protection:USBLC6-2SC6", "USBLC6-2SC6", "Package_TO_SOT_SMD:SOT-23-6",
     {"1": "USB_DP", "6": "USB_DP", "3": "USB_DN", "4": "USB_DN", "2": "GND", "5": "VBUS"},
     (-26, -28), rot=90, mpn="USBLC6-2SC6")

# ------------------------------------------------------------------ Outputs: photo-MOSFET relays
# TLP3546A: 100V off-state, 2A, LED IFT max 3 mA, 5-25 mA recommended. Drive ~9 mA: (3.3 - ~1.6 V) / 180R.
# Connection A (AC): load between pins 4 and 6; pin 5 (common source) unused.
# Each output has a bidirectional TVS across the switch for contactor-coil kickback,
# and a 100k pull-down so the relay stays off while the GPIO floats during reset.
# Relays sit between the two UWP pin columns, outputs (pins 4-6) facing their own
# column: right side W and AUX(W2), left side Y and G. The TVS goes on the output side,
# and the LED resistors go in a row above each relay, toward the board's center line.
RELAY_X = 10.0      # relay center, |x|
RELAY_ROWS = (14.0, 2.0)  # y of the upper and lower relay rows
relays = [
    ("K1", "W", "UWP_W", (RELAY_X, RELAY_ROWS[1]), 0),
    ("K2", "Y", "UWP_Y", (-RELAY_X, RELAY_ROWS[0]), 180),
    ("K3", "G", "UWP_G", (-RELAY_X, RELAY_ROWS[1]), 180),
    ("K4", "AUX", "AUX_OUT", (RELAY_X, RELAY_ROWS[0]), 0),
]
for i, (ref, name, out, (x, y), rot) in enumerate(relays):
    s = 1 if rot == 0 else -1  # +1: outputs face right
    part(ref, "Relay_SolidState:TLP3546", "TLP3546A", "Package_DIP:SMDIP-6_W9.53mm",
         {"1": f"RLY_{name}_A", "2": "GND", "3": None, "4": "UWP_R", "5": None, "6": out},
         (x, y), rot, mpn="TLP3546A(TP1,F)")
    R(f"R{12 + i}", "180", f"RLY_{name}", f"RLY_{name}_A", (x - s * 5.0, y + 5.3))
    R(f"R{16 + i}", "100k", f"RLY_{name}", "GND", (x - s * 1.6, y + 5.3))
    part(f"D{5 + i}", "Diode:SMAJ40CA", "SMAJ40CA", SMA, {"1": out, "2": "UWP_R"},
         (x + s * 8.2, y), rot=90, mpn="SMAJ40CA")

# Relay 4 goes to W2 or Y2 through a 0R link: fit one (both DNP by default).
# 0805 links instead of a solder jumper: a jumper's gap can't meet the 0.4 mm HVAC clearance.
part("R20", "Device:R_Small", "0R", "Resistor_SMD:R_0805_2012Metric", {"1": "AUX_OUT", "2": "UWP_W2"},
     (RELAY_X + 8.2, RELAY_ROWS[0] + 5.6), dnp=True, mpn="generic 0R jumper 0805", note="fit for 2nd-stage heat (W2)")
part("R21", "Device:R_Small", "0R", "Resistor_SMD:R_0805_2012Metric", {"1": "AUX_OUT", "2": "UWP_Y2"},
     (-RELAY_X - 8.2, RELAY_ROWS[0] + 5.6), dnp=True, mpn="generic 0R jumper 0805", note="fit for 2nd-stage cool (Y2)")

# ------------------------------------------------------------------ Sensor on the isolated island
part("U4", "Sensor_Humidity:SHT4x", "SHT45", "Sensor_Humidity:Sensirion_DFN-4_1.5x1.5mm_P0.8mm_SHT4x_NoCentralPad",
     {"1": "I2C_SDA", "2": "I2C_SCL", "3": "+3V3", "4": "GND"}, (0, -46.5), mpn="SHT45-AD1B")
C("C11", "100n 16V X7R", "+3V3", "GND", (3.5, -46.5), rot=90)
R("R10", "4.7k", "+3V3", "I2C_SDA", (-3, -37))
R("R11", "4.7k", "+3V3", "I2C_SCL", (3, -37))

# ------------------------------------------------------------------ Test points
for i, (net, at) in enumerate([("+3V3", (-12, -31)), ("GND", (-8, -31)), ("VIN", (-4, -31)),
                               ("TXD0", (-12, -35)), ("RXD0", (-8, -35))]):
    part(f"TP{i + 1}", "Connector:TestPoint", net, TP, {"1": net}, at)

# ------------------------------------------------------------------ Power flags (schematic only)
POWER_FLAGS = ["VIN", "GND", "+3V3"]

# Net classes: pattern -> class
NETCLASSES = {
    "HVAC": dict(track=0.6, clearance=0.4, patterns=["UWP_*", "AC_R", "AUX_OUT"]),
    "Power": dict(track=0.5, clearance=0.2, patterns=["VIN", "+3V3", "BUCK_SW", "VBUS", "GND"]),
}


def nets():
    out = {}
    for p in parts:
        for pin, net in p["pins"].items():
            if net:
                out.setdefault(net, []).append((p["ref"], pin))
    return out
