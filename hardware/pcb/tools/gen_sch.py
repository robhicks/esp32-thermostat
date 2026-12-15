"""Generate thermostat.kicad_sch from design.py.

Run inside the KiCad flatpak so the stock libraries are visible:
  flatpak run --command=python3 org.kicad.kicad tools/gen_sch.py

Connectivity is by global label at every pin tip (no wires), so what you see in
the schematic is exactly design.py. Unconnected pins get no-connect flags.
"""

import pathlib
import sys
import uuid

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import design as D  # noqa: E402
from sexpr import Sym, dump, find, find_all, parse  # noqa: E402

LIB_DIR = pathlib.Path("/app/extensions/Library/symbols")
OUT = pathlib.Path(__file__).resolve().parents[1] / "thermostat.kicad_sch"
NS = uuid.UUID("6f0c8f7e-7d1b-4b9e-9a51-3c2f6b2d7a10")
ROOT_UUID = str(uuid.uuid5(NS, "root"))
GRID = 1.27


def uid(*parts):
    return str(uuid.uuid5(NS, "/".join(parts)))


def snap(v):
    return round(round(v / GRID) * GRID, 4)


_libs = {}


def lib_symbol(lib_id):
    lib, name = lib_id.split(":")
    if lib not in _libs:
        tree = parse((LIB_DIR / f"{lib}.kicad_sym").read_text())[0]
        _libs[lib] = {s[1]: s for s in find_all(tree, "symbol")}
    syms = _libs[lib]
    sym = syms[name]
    ext = find(sym, "extends")
    if ext:
        parent = syms[ext[1]]
        props = find_all(sym, "property")
        body = [x for x in parent[2:] if not (isinstance(x, list) and x[0] == "property")]
        head = [x for x in body if not (isinstance(x, list) and x[0] == "symbol")]
        subs = []
        for s in find_all(parent, "symbol"):
            s = list(s)
            s[1] = s[1].replace(ext[1] + "_", name + "_", 1)
            subs.append(s)
        sym = ["symbol", name] + head + props + subs
    out = list(sym)
    out[1] = lib_id
    return out


def pins_of(sym):
    """[(number, x, y, angle)] in library coordinates (Y up), unit 1 / body style 1."""
    name = sym[1].split(":")[1]
    out = []
    for sub in find_all(sym, "symbol"):
        suffix = sub[1][len(name) + 1:]
        unit, style = suffix.split("_")
        if unit not in ("0", "1") or style not in ("0", "1"):
            continue
        for p in find_all(sub, "pin"):
            at = find(p, "at")
            num = find(p, "number")[1]
            out.append((num, float(at[1]), float(at[2]), int(float(at[3]))))
    return out


def pin_names(sym):
    """{number: name} for unit 1 / body style 1 ('~' and empty names -> '')."""
    name = sym[1].split(":")[1]
    out = {}
    for sub in find_all(sym, "symbol"):
        unit, style = sub[1][len(name) + 1:].split("_")
        if unit in ("0", "1") and style in ("0", "1"):
            for p in find_all(sub, "pin"):
                n = find(p, "name")[1]
                out[find(p, "number")[1]] = "" if n == "~" else n
    return out


def font(size=1.27, hide=False, justify=None, bold=False):
    f = ["font", ["size", size, size]]
    if bold:
        f.append(["bold", Sym("yes")])
    e = ["effects", f]
    if justify:
        e.append(["justify"] + [Sym(j) for j in justify])
    if hide:
        e.append(["hide", Sym("yes")])
    return e


def label(net, x, y, angle, key):
    # Global labels keep net names identical to design.py ("VIN", not "/VIN"),
    # which the PCB and the net-class patterns rely on.
    just = ["left"] if angle in (0, 90) else ["right"]
    return ["global_label", net, ["shape", Sym("passive")], ["at", x, y, angle], ["fields_autoplaced", Sym("yes")],
            font(justify=just), ["uuid", uid("label", key)],
            ["property", "Intersheetrefs", "${INTERSHEET_REFS}", ["at", x, y, 0], font(hide=True)]]


def symbol_instance(p, sym, x, y, ref, value, footprint, extra_props, in_bom=True, on_board=True):
    props = {pr[1]: pr for pr in find_all(sym, "property")}
    out = ["symbol", ["lib_id", sym[1]], ["at", x, y, 0], ["unit", 1],
           ["exclude_from_sim", Sym("no")], ["in_bom", Sym("yes" if in_bom else "no")],
           ["on_board", Sym("yes" if on_board else "no")], ["dnp", Sym("yes" if p.get("dnp") else "no")],
           ["uuid", uid("sym", ref)]]
    values = {"Reference": ref, "Value": value, "Footprint": footprint,
              "Datasheet": props.get("Datasheet", [None, None, ""])[2],
              "Description": props.get("Description", [None, None, ""])[2]}
    values.update(extra_props)
    for k, v in values.items():
        lp = props.get(k)
        if lp is not None:
            at = find(lp, "at")
            px, py, pa = float(at[1]), float(at[2]), float(at[3]) if len(at) > 3 else 0
            eff = find(lp, "effects")
            hidden = any(isinstance(e, list) and e[0] == "hide" for e in (eff or [])) or k not in ("Reference", "Value")
        else:
            px, py, pa, hidden = 0, 0, 0, True
        out.append(["property", k, v, ["at", snap(x + px), snap(y - py), pa], font(hide=hidden)])
    for num, *_ in pins_of(sym):
        out.append(["pin", num, ["uuid", uid("pin", ref, num)]])
    out.append(["instances", ["project", "thermostat", ["path", "/" + ROOT_UUID, ["reference", ref], ["unit", 1]]]])
    return out


def bbox(pins, nets):
    xs = [p[1] for p in pins] or [0]
    ys = [-p[2] for p in pins] or [0]
    lab = max([len(n or "") for n in nets] + [0]) * 1.1 + 4
    return min(xs) - lab, max(xs) + lab, min(ys) - 4, max(ys) + 4


BLOCKS = [
    ("UWP16 contacts and 24VAC input", ["P1", "P2", "P3", "P4", "P5", "P6", "P7", "F1", "D1", "D2", "C1", "D3"],
     "Pins plug into the wall plate's sockets (R C W Y G; W2/Y2 fitted only if used).\n"
     "24VAC -> PTC -> TVS -> bridge -> VIN (34-40 V peak). USB VBUS joins VIN via D3."),
    ("3.3V buck", ["U1", "C2", "C3", "R1", "C4", "C5", "L1", "R2", "R3", "C6", "C7"],
     "LMR36510: 4.2-65 V in, 1 A. Vout = 1.0 V x (1 + R2/R3) = 3.31 V. 400 kHz, L = 22 uH."),
    ("ESP32-C6", ["U2", "C8", "C9", "R4", "C10", "SW1", "R5", "SW2", "R6", "R7", "D4",
                  "TP1", "TP2", "TP3", "TP4", "TP5"],
     "IO0-3 relays, IO6/7 I2C, IO12/13 USB, IO23 LED. IO8 strapped high, IO9 = BOOT."),
    ("USB-C (flash + bench power)", ["J1", "R8", "R9", "U3"], "Device-only USB 2.0; 5.1k CC pull-downs."),
    ("Outputs", ["K1", "R12", "R16", "D5", "K2", "R13", "R17", "D6", "K3", "R14", "R18", "D7",
                 "K4", "R15", "R19", "D8", "R20", "R21"],
     "TLP3546A photo-MOSFET relays, AC connection (4-6). LED ~9 mA (IFT max 3 mA, 5-25 mA recommended).\n"
     "100k pull-downs keep outputs off during reset. TVS across each switch.\n"
     "Relay 4 -> W2 or Y2: fit R20 or R21."),
    ("Temperature / humidity (isolated island)", ["U4", "C11", "R10", "R11"],
     "SHT45 on a slotted island at the bottom edge, away from the buck and relays."),
]


def main():
    by_ref = {p["ref"]: p for p in D.parts}
    lib_syms, items = {}, []

    def ensure(lib_id):
        if lib_id not in lib_syms:
            lib_syms[lib_id] = lib_symbol(lib_id)
        return lib_syms[lib_id]

    col_w, row_h = 135, 135
    for bi, (title, refs, note) in enumerate(BLOCKS):
        bx = 15 + (bi % 3) * col_w
        by = 20 + (bi // 3) * row_h
        items.append(["text", title, ["exclude_from_sim", Sym("no")], ["at", bx, by, 0],
                      font(2.0, justify=["left", "bottom"], bold=True), ["uuid", uid("title", title)]])
        items.append(["text", note, ["exclude_from_sim", Sym("no")], ["at", bx, by + 4, 0],
                      font(1.27, justify=["left", "top"]), ["uuid", uid("note", title)]])
        cx, cy, row_max = bx, by + 16, 0
        for ref in refs:
            p = by_ref[ref]
            sym = ensure(p["lib_id"])
            pins = pins_of(sym)
            pin_nums = {n for n, *_ in pins}
            missing = pin_nums - set(p["pins"])
            extra = set(p["pins"]) - pin_nums
            if missing or extra:
                raise SystemExit(f"{ref}: pins missing from design {sorted(missing)}, unknown {sorted(extra)}")
            x0, x1, y0, y1 = bbox(pins, p["pins"].values())
            w, h = x1 - x0, y1 - y0
            if cx + w > bx + col_w - 5 and cx > bx:
                cx, cy, row_max = bx, cy + row_max + 4, 0
            x, y = snap(cx - x0), snap(cy - y0)
            extra_props = {"MPN": p["mpn"]} if p["mpn"] else {}
            if p["note"]:
                extra_props["Note"] = p["note"]
            items.append(symbol_instance(p, sym, x, y, ref, p["value"], p["footprint"], extra_props,
                                         in_bom=not p["footprint"].startswith("TestPoint:")))  # bare pads
            for num, px, py, ang in pins:
                net = p["pins"][num]
                sx, sy = snap(x + px), snap(y - py)
                if net is None:
                    items.append(["no_connect", ["at", sx, sy], ["uuid", uid("nc", ref, num)]])
                else:
                    items.append(label(net, sx, sy, (ang + 180) % 360, f"{ref}.{num}"))
            cx += w + 4
            row_max = max(row_max, h)

    # Power flags along the bottom margin
    flag = ensure("power:PWR_FLAG")
    for i, net in enumerate(D.POWER_FLAGS):
        x, y = snap(20 + i * 25), snap(285)
        ref = f"#FLG{i + 1:02d}"
        items.append(symbol_instance({}, flag, x, y, ref, "PWR_FLAG", "", {}, in_bom=False, on_board=False))
        for num, px, py, ang in pins_of(flag):
            items.append(label(net, snap(x + px), snap(y - py), (ang + 180) % 360, f"{ref}.{num}"))

    sch = ["kicad_sch", ["version", Sym("20250114")], ["generator", "eeschema"], ["generator_version", "9.0"],
           ["uuid", ROOT_UUID], ["paper", "A3"],
           ["title_block", ["title", "ESP32-C6 thermostat (UWP16 mount)"], ["rev", "A"],
            ["comment", 1, "Generated by hardware/pcb/tools/gen_sch.py from design.py"]],
           ["lib_symbols"] + list(lib_syms.values())] + items + [
           ["sheet_instances", ["path", "/", ["page", "1"]]]]
    OUT.write_text(dump(sch) + "\n")
    print(f"wrote {OUT} ({len(D.parts)} parts)")


if __name__ == "__main__":
    main()
