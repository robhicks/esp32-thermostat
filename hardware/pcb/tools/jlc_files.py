"""Turn KiCad's position file and lcsc.csv into JLCPCB's BOM and CPL files (plain python3).

  python3 tools/jlc_files.py fab/pos.csv lcsc.csv fab/

Parts with no row in lcsc.csv are left out: the UWP pins (P*) are hand-soldered and the
mounting holes aren't parts. DNP parts are already missing from the position file.
"""

import csv
import pathlib
import sys

pos_path, map_path, out = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), pathlib.Path(sys.argv[3])

lcsc = {}
for row in csv.DictReader(map_path.open()):
    for ref in row["Refs"].split():
        lcsc[ref] = row["LCSC"]

parts = list(csv.DictReader(pos_path.open()))
placed = [p for p in parts if p["Ref"] in lcsc]
skipped = sorted(p["Ref"] for p in parts if p["Ref"] not in lcsc)

with (out / "cpl-jlcpcb.csv").open("w", newline="") as f:
    w = csv.writer(f)
    w.writerow(["Designator", "Mid X", "Mid Y", "Layer", "Rotation"])
    for p in placed:
        w.writerow([p["Ref"], f"{float(p['PosX']):.4f}mm", f"{float(p['PosY']):.4f}mm",
                    "Top" if p["Side"] == "top" else "Bottom", f"{float(p['Rot']):.1f}"])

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
