"""Hand-place and hand-route the LMR36510 buck before autorouting the rest.

Run inside the KiCad flatpak, on the placed board, before tools/autoroute.sh:
  flatpak run --command=python3 org.kicad.kicad tools/route_buck.py

Layout follows the datasheet's guidance for the DDA package:
  - C3 (100n) then C2 (2.2u) straddle VIN (pin 2) and GND (pin 1), so the input loop
    is a few mm long, with GND tied straight to the exposed pad.
  - C5 (BOOT) sits between pins 7 and 8; L1 is right beside pin 8, so the SW node is
    one short, wide trace.
  - C4 (VCC) is beside pin 6; the FB divider R2/R3 is beside pin 5, below the SW node,
    and senses the output at C7.
  - GND returns through vias to the B.Cu pour.
Every item it adds is locked, so the autorouter leaves it alone.
Coordinates are UWP space (mm, Y up), as in design.py.
"""

import pathlib

import pcbnew

PCB = pathlib.Path(__file__).resolve().parents[1] / "thermostat.kicad_pcb"
ORIGIN = (100.0, 100.0)

# ref: (x, y, rotation)
PLACE = {
    "C3": (19.8, 36.45, 90),
    "C2": (17.2, 36.45, 90),
    "R1": (19.8, 33.2, 90),
    "C5": (30.0, 36.62, 90),
    "C4": (30.0, 33.62, 270),
    "L1": (33.4, 37.5, 0),
    "C7": (37.75, 36.4, 0),
    "C6": (37.75, 38.6, 0),
    "R3": (31.2, 31.3, 0),
    "R2": (31.2, 29.7, 180),
}

# (net, width, [points]) on F.Cu
TRACKS = [
    # input loop
    ("VIN", 0.5, [(19.8, 35.45), (21.6, 35.635)]),            # C3 -> pin 2
    ("VIN", 0.5, [(17.2, 35.3), (19.8, 35.3)]),               # C2 -> C3
    ("VIN", 0.5, [(19.8, 32.375), (17.2, 32.375), (17.2, 34.975)]),  # R1 -> C2
    ("GND", 0.5, [(19.8, 37.0), (21.6, 36.905), (24.2, 36.905)]),    # C3 -> pin 1 -> EP
    ("GND", 0.5, [(17.2, 37.6), (19.8, 37.6)]),               # C2 -> C3
    ("BUCK_EN", 0.25, [(19.8, 34.025), (20.3, 34.365), (21.6, 34.365)]),
    # right side
    ("BUCK_SW", 0.6, [(28.4, 36.905), (28.9, 37.1), (32.0, 37.1)]),  # pin 8 -> C5 -> L1
    ("BUCK_BOOT", 0.3, [(28.4, 35.635), (29.0, 35.845), (30.0, 35.845)]),
    ("BUCK_VCC", 0.3, [(28.4, 34.365), (30.0, 34.395)]),
    ("BUCK_FB", 0.25, [(28.4, 33.095), (28.65, 32.8), (28.65, 31.3), (30.375, 31.3)]),
    ("BUCK_FB", 0.25, [(30.375, 31.3), (30.375, 29.7)]),
    ("+3V3", 0.5, [(35.0, 37.5), (36.8, 37.5)]),              # L1 -> C7/C6
    ("+3V3", 0.5, [(36.8, 36.4), (36.8, 38.6)]),             # C7 -> C6
    ("+3V3", 0.25, [(36.8, 35.9), (36.8, 29.7), (32.025, 29.7)]),  # sense -> R2
    ("GND", 0.4, [(30.0, 32.845), (31.2, 32.85)]),              # C4 -> via
    ("GND", 0.4, [(32.025, 31.3), (31.2, 32.85)]),              # R3 -> via
    ("GND", 0.5, [(38.7, 36.4), (38.7, 38.6)]),               # C7 -> C6
    ("GND", 0.5, [(38.7, 36.4), (38.7, 35.0)]),               # C7 -> via
    ("GND", 0.5, [(17.2, 37.925), (17.2, 39.4)]),               # C2 -> via
]

GND_VIAS = [(31.2, 32.85), (38.7, 35.0), (17.2, 39.4), (15.4, 37.925)]
TRACKS.append(("GND", 0.5, [(17.2, 37.925), (15.4, 37.925)]))


def pt(x, y):
    return pcbnew.VECTOR2I(pcbnew.FromMM(ORIGIN[0] + x), pcbnew.FromMM(ORIGIN[1] - y))


def main():
    board = pcbnew.LoadBoard(str(PCB))
    nets = board.GetNetsByName()

    for ref, (x, y, rot) in PLACE.items():
        fp = board.FindFootprintByReference(ref)
        fp.SetOrientationDegrees(rot)
        fp.SetPosition(pt(x, y))
        fp.SetLocked(True)
    board.FindFootprintByReference("U1").SetLocked(True)

    for net, width, pts in TRACKS:
        for a, b in zip(pts, pts[1:]):
            t = pcbnew.PCB_TRACK(board)
            t.SetStart(pt(*a))
            t.SetEnd(pt(*b))
            t.SetWidth(pcbnew.FromMM(width))
            t.SetLayer(pcbnew.F_Cu)
            t.SetNet(nets[net])
            t.SetLocked(True)
            board.Add(t)

    for x, y in GND_VIAS:
        v = pcbnew.PCB_VIA(board)
        v.SetPosition(pt(x, y))
        v.SetWidth(pcbnew.FromMM(0.6))
        v.SetDrill(pcbnew.FromMM(0.3))
        v.SetNet(nets["GND"])
        v.SetLocked(True)
        board.Add(v)

    board.Save(str(PCB))
    print(f"buck placed and routed: {len(TRACKS)} tracks, {len(GND_VIAS)} vias")


if __name__ == "__main__":
    main()
