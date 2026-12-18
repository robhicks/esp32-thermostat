"""Turn KiCad's position file and lcsc.csv into JLCPCB's BOM and CPL files (plain python3).

  python3 tools/jlc_files.py fab/pos.csv lcsc.csv fab/

Parts with no row in lcsc.csv are left out: the UWP pins (P*) are hand-soldered and the
mounting holes aren't parts. DNP parts are already missing from the position file.

JLCPCB places each part with its own (EasyEDA) footprint, which for some packages is turned
or has its origin elsewhere than KiCad's. lcsc.csv corrects for that per part:
  JLC rot     degrees counterclockwise added to KiCad's rotation
  JLC offset  "x y" in mm, from KiCad's footprint origin to JLCPCB's, in the footprint's own
              frame (X right, Y up, before rotation)
The values come from comparing each KiCad footprint's pads with the EasyEDA footprint of
its LCSC part (see the PCB README, *Ordering*).
"""

import csv
import math
import pathlib
import sys

pos_path, map_path, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])

lcsc = {}
fix = {}  # ref -> (rotation to add, (dx, dy) in the footprint frame)
for row in csv.DictReader(map_path.open()):
    off = tuple(float(v) for v in row["JLC offset"].split()) or (0.0, 0.0)
    for ref in row["Refs"].split():
        lcsc[ref] = row["LCSC"]
        fix[ref] = (float(row["JLC rot"] or 0), off)


def jlc_place(p):
    """KiCad position-file row -> JLCPCB's x, y (mm) and rotation (degrees, -180 < r <= 180)."""
    rot = float(p["Rot"])
    add, (dx, dy) = fix[p["Ref"]]
    c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
    x, y = float(p["PosX"]) + dx * c - dy * s, float(p["PosY"]) + dx * s + dy * c
    r = (rot + add) % 360
    return x, y, r - 360 if r > 180 else r


parts = list(csv.DictReader(pos_path.open()))
placed = [p for p in parts if p["Ref"] in lcsc]
skipped = sorted(p["Ref"] for p in parts if p["Ref"] not in lcsc)

with (out / "cpl-jlcpcb.csv").open("w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["Designator", "Mid X", "Mid Y", "Layer", "Rotation"])
    for p in placed:
        x, y, r = jlc_place(p)
        w.writerow([p["Ref"], f"{x:.4f}mm", f"{y:.4f}mm", "Top" if p["Side"] == "top" else "Bottom", f"{r:.1f}"])

groups = {}  # one line per LCSC part; the first value text names it
for p in placed:
    key = next((k for k in groups if k[2] == lcsc[p["Ref"]]), (p["Val"], p["Package"], lcsc[p["Ref"]]))
    groups.setdefault(key, []).append(p["Ref"])


def natural(ref):
    head = ref.rstrip("0123456789")
    return head, int(ref[len(head):] or 0)


with (out / "bom-jlcpcb.csv").open("w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["Comment", "Designator", "Footprint", "LCSC Part #"])
    for (val, pkg, code), refs in sorted(groups.items(), key=lambda g: natural(sorted(g[1], key=natural)[0])):
        w.writerow([val, ",".join(sorted(refs, key=natural)), pkg, code])

missing = sorted(set(lcsc) - {p["Ref"] for p in parts})
print(f"{len(placed)} parts in {len(groups)} BOM lines; not assembled: {' '.join(skipped)}; "
      f"DNP or absent: {' '.join(missing) or 'none'}")
