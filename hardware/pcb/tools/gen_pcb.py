"""Generate thermostat.kicad_pcb from design.py: placed, netted, unrouted.

Run inside the KiCad flatpak (needs pcbnew):
  flatpak run --command=python3 org.kicad.kicad tools/gen_pcb.py

Footprints are linked to their schematic symbols (same UUIDs as gen_sch.py),
so "Update PCB from Schematic" works normally afterwards.

This is a bootstrap: once you start routing in KiCad, the .kicad_pcb is the
source of truth and this script should not be re-run over it.
"""

import pathlib
import sys

import pcbnew

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import design as D  # noqa: E402
from gen_sch import find_all, lib_symbol, pin_names, uid  # noqa: E402

HERE = pathlib.Path(__file__).resolve().parents[1]
OUT = HERE / "thermostat.kicad_pcb"
STOCK = pathlib.Path("/app/extensions/Library/footprints")
LOCAL = {"thermostat": HERE / "thermostat.pretty"}
ORIGIN = (100.0, 100.0)  # UWP (0,0) lands here on the KiCad canvas


def mm(v):
    return pcbnew.FromMM(v)


def pt(x, y):
    """UWP space (Y up) -> KiCad board coordinates (Y down)."""
    return pcbnew.VECTOR2I(mm(ORIGIN[0] + x), mm(ORIGIN[1] - y))


def load_fp(fpid):
    lib, name = fpid.split(":")
    path = LOCAL.get(lib, STOCK / f"{lib}.pretty")
    fp = pcbnew.FootprintLoad(str(path), name)
    if fp is None:
        raise SystemExit(f"footprint not found: {fpid}")
    fp.SetFPID(pcbnew.LIB_ID(lib, name))
    return fp


def segment(board, a, b, layer=pcbnew.Edge_Cuts, width=0.1):
    s = pcbnew.PCB_SHAPE(board)
    s.SetShape(pcbnew.SHAPE_T_SEGMENT)
    s.SetStart(pt(*a))
    s.SetEnd(pt(*b))
    s.SetLayer(layer)
    s.SetWidth(mm(width))
    board.Add(s)


def arc(board, start, mid, end):
    s = pcbnew.PCB_SHAPE(board)
    s.SetShape(pcbnew.SHAPE_T_ARC)
    s.SetArcGeometry(pt(*start), pt(*mid), pt(*end))
    s.SetLayer(pcbnew.Edge_Cuts)
    s.SetWidth(mm(0.1))
    board.Add(s)


def polygon_edge(board, pts):
    for a, b in zip(pts, pts[1:] + pts[:1]):
        segment(board, a, b)


def outline(board):
    b, r = D.BOARD, D.BOARD["r"]
    x0, x1, y0, y1 = b["x0"], b["x1"], b["y0"], b["y1"]
    k = r * (1 - 0.70710678)
    segment(board, (x0 + r, y1), (x1 - r, y1))
    segment(board, (x1, y1 - r), (x1, y0 + r))
    segment(board, (x1 - r, y0), (x0 + r, y0))
    segment(board, (x0, y0 + r), (x0, y1 - r))
    arc(board, (x1 - r, y1), (x1 - k, y1 - k), (x1, y1 - r))
    arc(board, (x1, y0 + r), (x1 - k, y0 + k), (x1 - r, y0))
    arc(board, (x0 + r, y0), (x0 + k, y0 + k), (x0, y0 + r))
    arc(board, (x0, y1 - r), (x0 + k, y1 - k), (x0 + r, y1))

    # U-shaped slot around the sensor island, open at the top as a narrow neck.
    i = D.ISLAND
    w, s, n = i["half_w"], i["slot"], i["neck_half"]
    yb, yt = i["y_bot"], i["y_top"]
    polygon_edge(board, [(-w - s, yt + s), (-w - s, yb - s), (w + s, yb - s), (w + s, yt + s),
                         (n, yt + s), (n, yt), (w, yt), (w, yb), (-w, yb), (-w, yt), (-n, yt), (-n, yt + s)])
    return x0, x1, y0, y1


def zone(board, layer, pts, net=None, rule_area=False, name=""):
    z = pcbnew.ZONE(board)
    if rule_area:
        z.SetIsRuleArea(True)
        z.SetDoNotAllowZoneFills(True)
        z.SetDoNotAllowTracks(False)
        z.SetDoNotAllowVias(False)
        z.SetDoNotAllowPads(False)
        z.SetDoNotAllowFootprints(False)
        ls = pcbnew.LSET()
        ls.AddLayer(pcbnew.F_Cu)
        ls.AddLayer(pcbnew.B_Cu)
        z.SetLayerSet(ls)
    else:
        z.SetLayer(layer)
        z.SetNet(net)
        z.SetMinThickness(mm(0.25))
        z.SetLocalClearance(mm(0.3))
        z.SetPadConnection(pcbnew.ZONE_CONNECTION_THT_THERMAL)  # solid to SMD pads, spokes on THT
    if name:
        z.SetZoneName(name)
    poly = z.Outline()
    poly.NewOutline()
    for x, y in pts:
        p = pt(x, y)
        poly.Append(p.x, p.y)
    board.Add(z)
    return z


def text(board, s, x, y, size=1.0, layer=pcbnew.F_SilkS):
    t = pcbnew.PCB_TEXT(board)
    t.SetText(s)
    t.SetPosition(pt(x, y))
    t.SetLayer(layer)
    t.SetTextSize(pcbnew.VECTOR2I(mm(size), mm(size)))
    t.SetTextThickness(mm(size * 0.15))
    board.Add(t)


def main():
    board = pcbnew.NewBoard(str(OUT))
    nets = {}
    for name in sorted(D.nets()):
        ni = pcbnew.NETINFO_ITEM(board, name)
        board.Add(ni)
        nets[name] = ni

    for p in D.parts:
        fp = load_fp(p["footprint"])
        fp.SetReference(p["ref"])
        fp.SetValue(p["value"])
        fp.SetPosition(pt(*p["at"]))
        fp.SetOrientationDegrees(p["rot"])
        fp.SetPath(pcbnew.KIID_PATH("/" + uid("sym", p["ref"])))
        fp.SetDNP(bool(p["dnp"]))
        # Keep footprint fields identical to the schematic symbol's (parity check).
        props = {pr[1]: pr[2] for pr in find_all(lib_symbol(p["lib_id"]), "property")}
        for k in ("Description", "Datasheet"):
            if props.get(k):
                fp.SetField(k, props[k])
                fp.GetField(k).SetVisible(False)
        for k in ("mpn", "note"):
            if p[k]:
                fp.SetField(k.upper() if k == "mpn" else "Note", p[k])
                fp.GetField(k.upper() if k == "mpn" else "Note").SetVisible(False)
        names = pin_names(lib_symbol(p["lib_id"]))
        for pad in fp.Pads():
            num = pad.GetNumber()
            if num not in p["pins"]:
                continue  # mechanical pads (e.g. USB-C shell pegs)
            net = p["pins"][num]
            if net is None:
                # Same name eeschema gives a no-connect pin's private net.
                pin = names.get(num, "")
                net = f"unconnected-({p['ref']}-{pin + '-' if pin else ''}Pad{num})"
                if net not in nets:
                    nets[net] = pcbnew.NETINFO_ITEM(board, net)
                    board.Add(nets[net])
            pad.SetNet(nets[net])
        board.Add(fp)

    for i, (x, y) in enumerate(D.MOUNT_HOLES):
        fp = load_fp("MountingHole:MountingHole_2.7mm_M2.5")
        fp.SetReference(f"H{i + 1}")
        fp.SetPosition(pt(x, y))
        fp.SetBoardOnly(True)
        fp.Reference().SetVisible(False)
        fp.Value().SetVisible(False)  # the 20 mm footprint name would run off the board
        board.Add(fp)

    x0, x1, y0, y1 = outline(board)

    # Terminal letters beside each UWP pin, on both sides.
    for p in D.parts:
        if p["footprint"].endswith("UWP16_Pin"):
            label = p["pins"]["1"].removeprefix("UWP_")  # terminal letter, from the net
            x, y = p["at"]
            board.FindFootprintByReference(p["ref"]).Reference().SetVisible(False)  # the letter identifies it
            dx = 3.4 if x > 0 else -3.4  # outside the pin, toward the board edge
            text(board, label, x + dx, y, 1.2)
            text(board, label, x + dx, y, 1.2, layer=pcbnew.B_SilkS)
    for b in board.GetDrawings():
        if isinstance(b, pcbnew.PCB_TEXT) and b.GetLayer() == pcbnew.B_SilkS:
            b.SetMirrored(True)
    text(board, "ESP32-C6 thermostat rev A", -24, -42, 1.0)
    text(board, "24VAC Class 2 only", -24, -44, 0.8)

    # GND pours on both layers, kept off the sensor island and its neck so
    # copper does not conduct board heat to the SHT45.
    i = D.ISLAND
    inset = 0.5
    full = [(x0 + inset, y1 - inset), (x1 - inset, y1 - inset), (x1 - inset, y0 + inset), (x0 + inset, y0 + inset)]
    for layer in (pcbnew.F_Cu, pcbnew.B_Cu):
        zone(board, layer, full, nets["GND"])
    w = i["half_w"] + i["slot"] + 1.0
    zone(board, None, [(-w, i["y_top"] + i["slot"] + 2.5), (w, i["y_top"] + i["slot"] + 2.5),
                       (w, i["y_bot"] - i["slot"] - 0.5), (-w, i["y_bot"] - i["slot"] - 0.5)],
         rule_area=True, name="sensor_isolation")

    ds = board.GetDesignSettings()
    ds.SetCopperLayerCount(2)
    tb = board.GetTitleBlock()
    tb.SetTitle("ESP32-C6 thermostat (UWP16 mount)")
    tb.SetRevision("A")
    tb.SetComment(0, "Generated by hardware/pcb/tools/gen_pcb.py - placement only, route in KiCad")

    # Zones are left unfilled: KiCad fills them with the project's net-class
    # clearances (press B, or run DRC with --refill-zones).
    board.Save(str(OUT))
    print(f"wrote {OUT}: {len(board.GetFootprints())} footprints, {len(nets)} nets")


if __name__ == "__main__":
    main()
