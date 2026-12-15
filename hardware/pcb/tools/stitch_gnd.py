"""Add GND stitching vias between the F.Cu and B.Cu pours.

Run inside the KiCad flatpak, after routing (it refills the zones to find room):
  flatpak run --command=python3 org.kicad.kicad tools/stitch_gnd.py

A via goes only where a 0.6 mm via, plus margin, sits inside the GND fill on both
layers, so it can't come near another net. Three passes:
  1. every F.Cu fill island with no via or plated GND hole gets up to 3 vias,
     the first as close as possible to that island's GND pads;
  2. GND SMD pads that carry current (the bridge, USB-C, buck) get one nearby;
  3. a ~7 mm grid ties the two pours together everywhere else.
Nothing goes in the antenna keep-out or the sensor_isolation area.
"""

import math
import pathlib

import pcbnew

PCB = pathlib.Path(__file__).resolve().parents[1] / "thermostat.kicad_pcb"
ORIGIN = (100.0, 100.0)
VIA_D, VIA_DRILL = 0.6, 0.3
MARGIN = 0.35            # fill edge to via edge
SPACING = 1.5            # minimum via-to-via spacing (center to center)
GRID = 7.0
NO_GO = [(-22.6, 22.6, 43.8, 60.0),   # antenna keep-out (+1 mm)
         (-11.0, 11.0, -60.0, -37.0)]  # sensor island and its neck
KEY_PADS = ["D2-2", "J1-A1", "J1-B12", "C2-2", "C1-2", "U3-2", "C8-2", "C6-2", "C7-2"]


def pt(x, y):
    return pcbnew.VECTOR2I(pcbnew.FromMM(ORIGIN[0] + x), pcbnew.FromMM(ORIGIN[1] - y))


def uwp(v):
    return pcbnew.ToMM(v.x) - ORIGIN[0], ORIGIN[1] - pcbnew.ToMM(v.y)


def main():
    board = pcbnew.LoadBoard(str(PCB))
    gnd = board.GetNetsByName()["GND"]
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())

    fills = {}
    for z in board.Zones():
        if z.GetNetname() == "GND" and not z.GetIsRuleArea():
            for layer in z.GetLayerSet().Seq():
                fills[layer] = z.GetFilledPolysList(layer)
    front, back = fills[pcbnew.F_Cu], fills[pcbnew.B_Cu]

    r = VIA_D / 2 + MARGIN
    ring = [(r * math.cos(a), r * math.sin(a)) for a in [i * math.pi / 8 for i in range(16)]]

    vias = [uwp(t.GetPosition()) for t in board.GetTracks() if t.GetClass() == "PCB_VIA"]
    holes = [uwp(p.GetPosition()) for fp in board.GetFootprints() for p in fp.Pads()
             if p.GetAttribute() in (pcbnew.PAD_ATTRIB_PTH, pcbnew.PAD_ATTRIB_NPTH)]

    def fits(x, y):
        if any(a <= x <= b and c <= y <= d for a, b, c, d in NO_GO):
            return False
        if any(math.hypot(x - vx, y - vy) < SPACING for vx, vy in vias + added):
            return False
        if any(math.hypot(x - hx, y - hy) < 2.0 for hx, hy in holes):
            return False
        return all(front.Contains(pt(x + dx, y + dy)) and back.Contains(pt(x + dx, y + dy))
                   for dx, dy in ring + [(0, 0)])

    def candidates(x0, x1, y0, y1, step=0.25):
        y = y0
        while y <= y1:
            x = x0
            while x <= x1:
                yield x, y
                x += step
            y += step

    def nearest(target, x0, x1, y0, y1, inside=None):
        best = None
        for x, y in candidates(x0, x1, y0, y1):
            if inside is not None and not inside.PointInside(pt(x, y)):
                continue
            d = math.hypot(x - target[0], y - target[1])
            if (best is None or d < best[0]) and fits(x, y):
                best = (d, (x, y))
        return best[1] if best else None

    added = []
    pads = {f"{fp.GetReference()}-{p.GetNumber()}": p for fp in board.GetFootprints() for p in fp.Pads()}

    # 1. islands with nothing tying them to B.Cu
    for i in range(front.OutlineCount()):
        ol = front.Outline(i)
        tied = any(ol.PointInside(pt(*v)) for v in vias + holes)
        if tied:
            continue
        bb = ol.BBox()
        x0, y1 = uwp(pcbnew.VECTOR2I(bb.GetLeft(), bb.GetTop()))
        x1, y0 = uwp(pcbnew.VECTOR2I(bb.GetRight(), bb.GetBottom()))
        mine = [uwp(p.GetPosition()) for p in pads.values()
                if p.GetNetname() == "GND" and p.IsOnLayer(pcbnew.F_Cu) and ol.PointInside(p.GetPosition())]
        targets = mine or [((x0 + x1) / 2, (y0 + y1) / 2)]
        for k in range(3):
            target = targets[k % len(targets)]
            spot = nearest(target, x0, x1, y0, y1, inside=ol)
            if spot:
                added.append(spot)
        print(f"island {i}: {len(mine)} GND pads, now tied by {sum(ol.PointInside(pt(*a)) for a in added)} vias")

    # 2. near the GND pads that carry current
    for name in KEY_PADS:
        x, y = uwp(pads[name].GetPosition())
        if any(math.hypot(x - ax, y - ay) < 3.0 for ax, ay in added + vias):
            continue
        spot = nearest((x, y), x - 3, x + 3, y - 3, y + 3)
        if spot:
            added.append(spot)
        else:
            print(f"no room for a via near {name}")

    # 3. grid
    bx0, bx1, by0, by1 = -39.5, 39.5, -53.5, 49.5
    gy = by0 + GRID / 2
    while gy < by1:
        gx = bx0 + GRID / 2
        while gx < bx1:
            if not any(math.hypot(gx - ax, gy - ay) < GRID / 2 for ax, ay in added + vias):
                spot = nearest((gx, gy), gx - 1.5, gx + 1.5, gy - 1.5, gy + 1.5)
                if spot:
                    added.append(spot)
            gx += GRID
        gy += GRID

    for x, y in added:
        v = pcbnew.PCB_VIA(board)
        v.SetPosition(pt(x, y))
        v.SetWidth(pcbnew.FromMM(VIA_D))
        v.SetDrill(pcbnew.FromMM(VIA_DRILL))
        v.SetNet(gnd)
        v.SetLocked(True)
        board.Add(v)
    for z in board.Zones():
        z.UnFill()  # leave the saved board unfilled, as before; DRC and the fab export refill
    board.Save(str(PCB))
    print(f"added {len(added)} GND stitching vias")


if __name__ == "__main__":
    main()
