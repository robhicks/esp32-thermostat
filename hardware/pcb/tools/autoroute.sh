#!/bin/sh
# Autoroute the board with Freerouting, hand-route the sensor island, stitch GND, tidy the silkscreen.
#
# Run from hardware/pcb on a placed, unrouted board (tools/gen_pcb.py output):
#   tools/autoroute.sh
#
# Needs Java 21+ and the Freerouting jar; FREEROUTING points at it
# (default ~/.local/share/freerouting/freerouting-2.6.0.jar).
# Freerouting is multi-threaded, so two runs don't give identical boards.
set -eu

KI="flatpak run --command=python3 org.kicad.kicad"
JAR=${FREEROUTING:-$HOME/.local/share/freerouting/freerouting-2.6.0.jar}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

$KI tools/route_buck.py
$KI -c "import pcbnew; b = pcbnew.LoadBoard('thermostat.kicad_pcb'); assert pcbnew.ExportSpecctraDSN(b, '$WORK/export.dsn')"
python3 tools/dsn_prep.py "$WORK/export.dsn" "$WORK/in.dsn"
java -Djava.awt.headless=true -jar "$JAR" --gui.enabled=false \
  -de "$WORK/in.dsn" -do "$WORK/out.ses" -mp 100 -inc GNDPOUR > "$WORK/freerouting.log" 2>&1 \
  || { tail -40 "$WORK/freerouting.log"; exit 1; }
grep -E "Auto-routing stage completed|Optimization stage completed" "$WORK/freerouting.log" || true
$KI tools/ses_import.py thermostat.kicad_pcb "$WORK/out.ses"
$KI tools/route_sensor.py
$KI tools/stitch_gnd.py
$KI tools/tidy_silk.py

flatpak run --command=kicad-cli org.kicad.kicad pcb drc --refill-zones --schematic-parity \
  -o "$WORK/drc.rpt" thermostat.kicad_pcb
grep -E "^\*\* Found" "$WORK/drc.rpt"
