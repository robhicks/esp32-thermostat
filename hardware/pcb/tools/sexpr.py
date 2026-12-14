"""Minimal S-expression reader/writer for KiCad files."""


class Sym(str):
    """An unquoted atom (keyword or number)."""


def parse(text):
    tokens = _tokenize(text)
    pos = 0

    def read():
        nonlocal pos
        tok = tokens[pos]
        pos += 1
        if tok == "(":
            out = []
            while tokens[pos] != ")":
                out.append(read())
            pos += 1
            return out
        return tok

    out = []
    while pos < len(tokens):
        out.append(read())
    return out


def _tokenize(text):
    toks, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if c in "()":
            toks.append(c)
            i += 1
        elif c.isspace():
            i += 1
        elif c == '"':
            j, buf = i + 1, []
            while text[j] != '"':
                if text[j] == "\\":
                    buf.append(text[j + 1])
                    j += 2
                else:
                    buf.append(text[j])
                    j += 1
            toks.append(str(buf and "".join(buf) or ""))
            i = j + 1
        else:
            j = i
            while j < n and not text[j].isspace() and text[j] not in "()":
                j += 1
            toks.append(Sym(text[i:j]))
            i = j
    return toks


def dump(node, indent=0):
    pad = "\t" * indent
    if isinstance(node, list):
        if not node:
            return "()"
        # The head of every KiCad list is a bare keyword.
        node = [Sym(node[0]) if isinstance(node[0], str) else node[0]] + list(node[1:])
        simple = all(not isinstance(x, list) for x in node)
        if simple:
            return "(" + " ".join(_atom(x) for x in node) + ")"
        head = []
        rest = node
        while rest and not isinstance(rest[0], list):
            head.append(_atom(rest[0]))
            rest = rest[1:]
        inner = "\n".join(pad + "\t" + dump(x, indent + 1) for x in rest)
        return "(" + " ".join(head) + "\n" + inner + "\n" + pad + ")"
    return _atom(node)


def _atom(x):
    if isinstance(x, Sym):
        return str(x)
    if isinstance(x, bool):
        return "yes" if x else "no"
    if isinstance(x, (int, float)):
        return fmt(x)
    s = str(x).replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return '"' + s + '"'


def fmt(v):
    s = f"{v:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def find(node, key):
    """First child list whose head is `key`."""
    for x in node:
        if isinstance(x, list) and x and x[0] == key:
            return x
    return None


def find_all(node, key):
    return [x for x in node if isinstance(x, list) and x and x[0] == key]
