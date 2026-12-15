"""Hand-route the SHT45 island after autorouting.

Run inside the KiCad flatpak, after the Freerouting session is imported:
  flatpak run --command=python3 org.kicad.kicad tools/route_sensor.py

Freerouting can't fan four nets through the island's 6 mm neck with the 0.5 mm
edge clearance, so this removes whatever it left in the sensor_isolation area
and lays the four lines across the neck as thin 0.25 mm traces, left to right:
SDA, GND, 3V3, SCL. U4 is turned 90 degrees so that order needs no crossings,
and C11 sits in the GND/3V3 lanes right at the top of the island.
R10 pad 1 and R11 pad 1 (both +3V3) are joined on B.Cu under the lanes.
Coordinates are UWP space (mm, Y up), as in design.py.
"""

import pathlib

import pcbnew

PCB = pathlib.Path(__file__).resolve().parents[1] / "thermostat.kicad_pcb"
ORIGIN = (100.0, 100.0)
AREA = (-10.0, 10.0, -52.5, -37.9)  # x0, x1, y0, y1: the sensor_isolation rule area plus the lane tops
W = 0.25

PLACE = {"U4": (0.0, -46.5, 90), "C11": (0.0, -43.8, 180)}

TRACKS = [
    ("I2C_SDA", pcbnew.F_Cu, [(-2.17, -37.0), (-2.17, -38.6), (-1.8, -38.97), (-1.8, -48.0), (-0.4, -48.0), (-0.4, -47.2)]),
    ("I2C_SCL", pcbnew.F_Cu, [(3.83, -37.0), (3.83, -38.6), (1.8, -40.63), (1.8, -48.0), (0.4, -48.0), (0.4, -47.2)]),
    ("GND", pcbnew.F_Cu, [(-0.5, -37.6), (-0.5, -43.5), (-0.775, -43.8)]),
    ("GND", pcbnew.F_Cu, [(-0.775, -43.8), (-0.4, -44.4), (-0.4, -45.8)]),
    ("+3V3", pcbnew.F_Cu, [(2.17, -37.0), (2.17, -38.3)]),
    ("+3V3", pcbnew.F_Cu, [(2.17, -38.3), (0.5, -39.97), (0.5, -43.5), (0.775, -43.8)]),
    ("+3V3", pcbnew.F_Cu, [(0.775, -43.8), (0.4, -44.4), (0.4, -45.8)]),
    ("+3V3", pcbnew.F_Cu, [(-3.83, -37.0), (-3.83, -38.3)]),
    ("+3V3", pcbnew.B_Cu, [(-3.83, -38.3), (2.17, -38.3)]),
]
VIAS = [("GND", (-0.5, -37.6)), ("+3V3", (-3.83, -38.3)), ("+3V3", (2.17, -38.3))]


def pt(x, y):
    return pcbnew.VECTOR2I(pcbnew.FromMM(ORIGIN[0] + x), pcbnew.FromMM(ORIGIN[1] - y))


def uwp(v):
    return pcbnew.ToMM(v.x) - ORIGIN[0], ORIGIN[1] - pcbnew.ToMM(v.y)


def in_area(v):
    x, y = uwp(v)
    return AREA[0] <= x <= AREA[1] and AREA[2] <= y <= AREA[3]


def main():
    board = pcbnew.LoadBoard(str(PCB))
    nets = board.GetNetsByName()

    # Clear the autorouter's attempts in the island area, and the +3V3 link that ran
    # across the lane tops (R10 pad 1 -> R11 pad 1); it's replaced on B.Cu below.
    doomed = []
    for t in board.GetTracks():
        ends = [t.GetPosition()] if t.GetClass() == "PCB_VIA" else [t.GetStart(), t.GetEnd()]
        if t.GetNetname() in ("+3V3", "I2C_SDA", "I2C_SCL", "GND") and any(in_area(e) for e in ends):
            doomed.append(t)
        elif t.GetClass() == "PCB_TRACK" and t.GetNetname() == "+3V3":
            if all(-4.0 <= x <= 2.5 and -38.0 <= y <= -36.9 for x, y in map(uwp, ends)):
                doomed.append(t)
    for t in doomed:
        board.Remove(t)
    gone = len(doomed)

    for ref, (x, y, rot) in PLACE.items():
        fp = board.FindFootprintByReference(ref)
        fp.SetOrientationDegrees(rot)
        fp.SetPosition(pt(x, y))

    for net, layer, pts in TRACKS:
        for a, b in zip(pts, pts[1:]):
            t = pcbnew.PCB_TRACK(board)
            t.SetStart(pt(*a))
            t.SetEnd(pt(*b))
            t.SetWidth(pcbnew.FromMM(W))
            t.SetLayer(layer)
            t.SetNet(nets[net])
            t.SetLocked(True)
            board.Add(t)
    for net, (x, y) in VIAS:
        v = pcbnew.PCB_VIA(board)
        v.SetPosition(pt(x, y))
        v.SetWidth(pcbnew.FromMM(0.6))
        v.SetDrill(pcbnew.FromMM(0.3))
        v.SetNet(nets[net])
        v.SetLocked(True)
        board.Add(v)

    board.Save(str(PCB))
    print(f"sensor island: removed {gone} items, added {len(TRACKS)} paths and {len(VIAS)} vias")


if __name__ == "__main__":
    main()
