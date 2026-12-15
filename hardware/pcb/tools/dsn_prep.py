"""Prepare KiCad's Specctra DSN export for Freerouting (plain python3, used by autoroute.sh).

- Drop the sensor_isolation keepouts: that rule area only blocks pours, not tracks.
- Move GND into its own class GNDPOUR, so `-inc GNDPOUR` leaves GND to the pours.
"""
import re, sys
src, dst = sys.argv[1], sys.argv[2]
t = open(src).read()
iso = re.compile(r'\s*\(keepout "" \(polygon [FB]\.Cu 0  90000 -138000  110000 -138000  110000 -152500  90000 -152500\s+90000 -138000\)\)')
t, n = iso.subn('', t)
assert n == 2, n
t, n = re.subn(r'(\(class Power \+3V3 BUCK_SW) GND( VBUS VIN)', r'\1\2', t)
assert n == 1, n
gnd = '''    (class GNDPOUR GND
      (circuit
        (use_via "Via[0-1]_600:300_um")
      )
      (rule
        (width 500)
        (clearance 200)
      )
    )
  )
  (wiring'''
t, n = re.subn(r'  \)\n  \(wiring', gnd, t, count=1)
assert n == 1, n
open(dst, 'w').write(t)
print("ok")
