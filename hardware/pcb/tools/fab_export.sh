#!/bin/sh
# Write the JLCPCB order files into fab/: Gerbers + drill (zipped), BOM and CPL.
#
# Run from hardware/pcb:
#   tools/fab_export.sh
#
# Settings follow JLCPCB's KiCad guide: Protel extensions, soldermask subtracted from
# silkscreen, no X2 attributes, Excellon drill in mm with PTH and NPTH in separate files.
# The zones are refilled and saved first, so the Gerbers carry the current pours, and every
# file is measured from the drill origin, set to the board's bottom-left corner.
set -eu

KI="flatpak run --command=python3 org.kicad.kicad"
CLI="flatpak run --command=kicad-cli org.kicad.kicad"
OUT=fab
rm -rf "$OUT/gerbers" "$OUT"/*.csv "$OUT"/*.zip "$OUT/drc.rpt" && mkdir -p "$OUT/gerbers"  # keep fab/.gitignore

$KI -c "
import pcbnew
b = pcbnew.LoadBoard('thermostat.kicad_pcb')
pcbnew.ZONE_FILLER(b).Fill(b.Zones())
bb = b.GetBoardEdgesBoundingBox()
b.GetDesignSettings().SetAuxOrigin(pcbnew.VECTOR2I(bb.GetLeft(), bb.GetBottom()))  # bottom-left corner
b.Save('thermostat.kicad_pcb')"

$CLI pcb drc --schematic-parity -o "$OUT/drc.rpt" thermostat.kicad_pcb > /dev/null
grep -E "^\*\* Found" "$OUT/drc.rpt"

$CLI pcb export gerbers -o "$OUT/gerbers" \
  --layers F.Cu,B.Cu,F.Paste,B.Paste,F.Silkscreen,B.Silkscreen,F.Mask,B.Mask,Edge.Cuts \
  --subtract-soldermask --no-x2 --use-drill-file-origin thermostat.kicad_pcb > /dev/null
$CLI pcb export drill -o "$OUT/gerbers/" --format excellon --excellon-units mm \
  --excellon-separate-th --excellon-oval-format alternate --drill-origin plot thermostat.kicad_pcb > /dev/null
(cd "$OUT/gerbers" && zip -q ../thermostat-gerbers.zip ./*.g?? ./*.drl)

$CLI pcb export pos -o "$OUT/pos.csv" --format csv --units mm --side both --exclude-dnp --use-drill-file-origin \
  thermostat.kicad_pcb > /dev/null
python3 tools/jlc_files.py "$OUT/pos.csv" lcsc.csv "$OUT"
rm "$OUT/pos.csv"
ls -1 "$OUT"
