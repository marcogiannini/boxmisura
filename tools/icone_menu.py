"""Converte le icone dei menu dell'app Android in tratti per egui: python3 tools/icone_menu.py ../boxmisura-android"""
import math, re, sys

sys.path.insert(0, sys.argv[1] + "/tools")
from icone import I

USED = "close more undo redo camera folder building theme help info mail globe code heart wand share save sheet drawing table gallery move rect poly line plus minus k_facade k_window k_door k_opening k_balcony k_detail".split()
I |= {"plus": "M12,5V19M5,12H19", "minus": "M5,12H19"}


def arc(x0, y0, rx, ry, large, sweep, x, y):
    """Arco SVG con assi paralleli, come punti."""
    dx, dy = (x0 - x) / 2, (y0 - y) / 2
    k = max(1.0, math.sqrt((dx / rx) ** 2 + (dy / ry) ** 2)); rx, ry = rx * k, ry * k
    q = max(0.0, (rx * ry) ** 2 - (rx * dy) ** 2 - (ry * dx) ** 2) / ((rx * dy) ** 2 + (ry * dx) ** 2)
    s = math.sqrt(q) * (-1 if large == sweep else 1); cx, cy = s * rx * dy / ry, -s * ry * dx / rx
    a = math.atan2((dy - cy) / ry, (dx - cx) / rx); b = math.atan2((-dy - cy) / ry, (-dx - cx) / rx); d = b - a
    if sweep and d <= 0: d += 2 * math.pi
    if not sweep and d >= 0: d -= 2 * math.pi
    n = max(4, int(abs(d) * 5)); ox, oy = cx + (x0 + x) / 2, cy + (y0 + y) / 2
    return [(ox + rx * math.cos(a + d * i / n), oy + ry * math.sin(a + d * i / n)) for i in range(1, n + 1)]


def flat(path):
    out, cur, t = [], None, re.findall(r"[A-Za-z]|-?\d*\.?\d+", path); i = 0; c = ""
    def num():
        nonlocal i
        i += 1
        return float(t[i - 1])
    while i < len(t):
        if t[i].isalpha(): c = t[i]; i += 1
        if c == "Z": cur.append(cur[0]); continue
        if c == "M": cur = [(num(), num())]; out.append(cur); c = "L"; continue
        x, y = cur[-1]
        if c == "L": cur.append((num(), num()))
        elif c == "H": cur.append((num(), y))
        elif c == "V": cur.append((x, num()))
        elif c == "C":
            p = [(x, y)] + [(num(), num()) for _ in range(3)]
            for k in range(1, 11):
                u = k / 10; w = ((1 - u) ** 3, 3 * u * (1 - u) ** 2, 3 * u * u * (1 - u), u ** 3)
                cur.append(tuple(sum(a * b[j] for a, b in zip(w, p)) for j in (0, 1)))
        elif c == "A": rx, ry, _, l, s, X, Y = (num() for _ in range(7)); cur += arc(x, y, rx, ry, l, s, X, Y)
        else: raise ValueError(c)
    return out


with open("src/icons.rs", "w") as f:
    f.write("//! Icone dei menu, su griglia 24x24, uguali a quelle dell'app Android. Create da `tools/icone_menu.py`.\n#![allow(clippy::approx_constant)]\n\npub type Icon = &'static [&'static [[f32; 2]]];\n\n")
    f.write("".join(f"#[rustfmt::skip]\npub const {n.upper()}: Icon = &[{', '.join('&[' + ', '.join(f'[{x:.2f}, {y:.2f}]' for x, y in l) + ']' for l in flat(I[n]))}];\n" for n in USED))
