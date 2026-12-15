"""Move reference labels off pads and other silkscreen, and keep silk inside the board.

Run inside the KiCad flatpak, after routing:
  flatpak run --command=python3 org.kicad.kicad tools/tidy_silk.py [REF ...]

With no refs, it moves every visible F.Silkscreen reference that touches a pad's mask
opening, other silkscreen, or the board edge. For each it tries spots around the part's
courtyard, nearest first, clear of other parts' courtyards, upright or turned 90 degrees, then at 80 % size, and keeps
the first that is clear.
It also trims U2's outline, which the module footprint draws up to (and past) the board
edge where the antenna overhangs.
"""

import sys
import pathlib

import pcbnew

PCB = pathlib.Path(__file__).resolve().parents[1] / "thermostat.kicad_pcb"
MM = pcbnew.FromMM
MASK_GAP = MM(0.1)    # silk to pad mask opening
SILK_GAP = MM(0.15)   # silk to silk
EDGE_GAP = MM(0.5)    # silk to board edge
MAX_ERR = MM(0.005)


def rect_poly(bb, grow=0):
    p = pcbnew.SHAPE_POLY_SET()
    p.NewOutline()
    x0, y0, x1, y1 = bb.GetLeft() - grow, bb.GetTop() - grow, bb.GetRight() + grow, bb.GetBottom() + grow
    for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
        p.Append(x, y)
    return p


def overlaps(a, b):
    c = pcbnew.SHAPE_POLY_SET(a)
    c.BooleanIntersection(b)
    return c.OutlineCount() > 0 and c.Area() > 0


def obstacles(board, skip):
    """Everything a label must stay clear of, already grown by the right gap."""
    obs = pcbnew.SHAPE_POLY_SET()
    for fp in board.GetFootprints():
        for pad in fp.Pads():
            if pad.IsOnLayer(pcbnew.F_Mask) or pad.IsOnLayer(pcbnew.F_Cu):
                pad.TransformShapeToPolygon(obs, pcbnew.F_Mask if pad.IsOnLayer(pcbnew.F_Mask) else pcbnew.F_Cu,
                                            MASK_GAP, MAX_ERR, pcbnew.ERROR_OUTSIDE)
        for item in fp.GraphicalItems():
            if item.GetLayer() == pcbnew.F_SilkS:
                item.TransformShapeToPolygon(obs, pcbnew.F_SilkS, SILK_GAP, MAX_ERR, pcbnew.ERROR_OUTSIDE)
        for f in (fp.Reference(), fp.Value()):
            if f is not skip and f.IsVisible() and f.GetLayer() == pcbnew.F_SilkS:
                obs.Append(rect_poly(f.GetBoundingBox(), SILK_GAP))
        # Another part's body would hide the label (relay outlines have gaps in their silk).
        if fp.Reference() is not skip and fp.GetSide() == pcbnew.F_Cu:
            cy = fp.GetCourtyard(pcbnew.F_CrtYd)
            if cy.OutlineCount():
                obs.Append(cy)
    for d in board.GetDrawings():
        if d.GetLayer() == pcbnew.F_SilkS:
            if isinstance(d, pcbnew.PCB_TEXT):
                obs.Append(rect_poly(d.GetBoundingBox(), SILK_GAP))
            else:
                d.TransformShapeToPolygon(obs, pcbnew.F_SilkS, SILK_GAP, MAX_ERR, pcbnew.ERROR_OUTSIDE)
    obs.Simplify()
    return obs


def board_area(board):
    outline = pcbnew.SHAPE_POLY_SET()
    board.GetBoardPolygonOutlines(outline, False)
    outline.Deflate(EDGE_GAP, pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, MAX_ERR)
    return outline


def fits(field, obs, area):
    box = rect_poly(field.GetBoundingBox())
    if overlaps(box, obs):
        return False
    outside = pcbnew.SHAPE_POLY_SET(box)
    outside.BooleanSubtract(area)
    return outside.OutlineCount() == 0 or outside.Area() == 0


def place(board, fp, area):
    f = fp.Reference()
    obs = obstacles(board, f)
    old = (f.GetPosition(), f.GetTextAngleDegrees(), f.GetTextSize())
    cy = fp.GetCourtyard(pcbnew.F_CrtYd).BBox() if fp.GetCourtyard(pcbnew.F_CrtYd).OutlineCount() else fp.GetBoundingBox(False)
    c = cy.GetCenter()
    size0 = old[2]
    for scale in (1.0, 0.8):
        f.SetTextSize(pcbnew.VECTOR2I(int(size0.x * scale), int(size0.y * scale)))
        f.SetTextThickness(int(size0.x * scale * 0.15))
        tries = []
        for angle in (0, 90):
            f.SetTextAngleDegrees(angle)
            f.SetPosition(c)
            bb = f.GetBoundingBox()
            hw, hh = bb.GetWidth() // 2, bb.GetHeight() // 2
            for gap in (MM(0.15), MM(0.5), MM(1.0), MM(1.6)):
                for slide in (0, MM(-1), MM(1), MM(-2), MM(2), MM(-3), MM(3)):
                    tries += [
                        (angle, c.x + slide, cy.GetTop() - hh - gap),
                        (angle, c.x + slide, cy.GetBottom() + hh + gap),
                        (angle, cy.GetLeft() - hw - gap, c.y + slide),
                        (angle, cy.GetRight() + hw + gap, c.y + slide),
                    ]
        tries.sort(key=lambda t: (t[1] - c.x) ** 2 + (t[2] - c.y) ** 2)
        for angle, x, y in tries:
            f.SetTextAngleDegrees(angle)
            f.SetPosition(pcbnew.VECTOR2I(int(x), int(y)))
            if fits(f, obs, area):
                return f"{'' if scale == 1 else '80 % size, '}{angle}°"
    f.SetPosition(old[0])
    f.SetTextAngleDegrees(old[1])
    f.SetTextSize(old[2])
    f.SetTextThickness(int(old[2].x * 0.15))
    return None


def trim_module_outline(board):
    """U2's silk runs to y = board top and beyond; stop it EDGE_GAP inside."""
    top = board.GetBoardEdgesBoundingBox().GetTop() + EDGE_GAP
    fp = board.FindFootprintByReference("U2")
    n = 0
    for item in list(fp.GraphicalItems()):
        if item.GetLayer() != pcbnew.F_SilkS or not isinstance(item, pcbnew.PCB_SHAPE):
            continue
        if item.GetShape() != pcbnew.SHAPE_T_SEGMENT:
            continue
        s, e = item.GetStart(), item.GetEnd()
        if s.y < top and e.y < top:
            item.SetLayer(pcbnew.F_Fab)  # off the silkscreen (removing it from python crashes pcbnew)
            n += 1
        elif s.y < top or e.y < top:
            if s.x != e.x:
                continue
            if s.y < top:
                item.SetStart(pcbnew.VECTOR2I(s.x, top))
            else:
                item.SetEnd(pcbnew.VECTOR2I(e.x, top))
            n += 1
    return n


def main():
    board = pcbnew.LoadBoard(str(PCB))
    print(f"U2 outline: {trim_module_outline(board)} segments trimmed")
    area = board_area(board)
    refs = sys.argv[1:]
    if not refs:
        for fp in board.GetFootprints():
            f = fp.Reference()
            if f.IsVisible() and f.GetLayer() == pcbnew.F_SilkS and not fits(f, obstacles(board, f), area):
                refs.append(fp.GetReference())
    failed = []
    for ref in refs:
        how = place(board, board.FindFootprintByReference(ref), area)
        print(f"{ref}: {how or 'NO ROOM, left as is'}")
        if not how:
            failed.append(ref)
    board.Save(str(PCB))
    if failed:
        print("still overlapping:", " ".join(failed))


if __name__ == "__main__":
    main()
