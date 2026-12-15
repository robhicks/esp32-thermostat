"""Import a Freerouting session into the board (KiCad flatpak python, used by autoroute.sh)."""

import sys

import pcbnew

pcb, ses = sys.argv[1], sys.argv[2]
b = pcbnew.LoadBoard(pcb)
ok = pcbnew.ImportSpecctraSES(b, ses)
print("import", ok)
b.Save(pcb)
tracks = [t for t in b.GetTracks()]
print("tracks", sum(1 for t in tracks if t.GetClass() == "PCB_TRACK"),
      "vias", sum(1 for t in tracks if t.GetClass() == "PCB_VIA"))
