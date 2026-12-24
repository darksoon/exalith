#!/usr/bin/env python3
"""Baut site/data/ für die Build-Seiten: Passivbaum, Gemmentexte, deutsche Spieltexte.

Aufruf: python3 web/tools/data.py <Ordner von Path of Building 2>
Aus Path of Building kommen nur Gruppe und Umlaufbahn der Knoten, für die Bögen im Baum.
"""
import csv, gzip, json, math, re, sys
from pathlib import Path

root = Path(__file__).resolve().parents[2]
data = root / "vendor/valtrix/crates"
tree = json.loads((data / "valtrix-build/data/tree.json").read_text())
lua = (Path(sys.argv[1]) / f"src/TreeData/{tree['version']}/tree.lua").read_text()
out = root / "site/data"
out.mkdir(exist_ok=True)


def blocks(text):
    return re.finditer(r"\n\t\t\[(\d+)\]=\{(.*?)\n\t\t\}", text, re.S)


def number(block, key):
    found = re.search(rf"\n\t\t\t{key}=(-?[\d.e-]+)", block)
    return float(found[1]) if found else 0.0


middle = lua.index("\n\tnodes={")
groups = {int(m[1]): (number(m[2], "x"), number(m[2], "y")) for m in blocks(lua[lua.index("\n\tgroups={"):middle])}
orbits = {int(m[1]): (int(number(m[2], "group")), int(number(m[2], "orbit"))) for m in blocks(lua[middle:])}

index = {node[0]: i for i, node in enumerate(tree["nodes"])}


def edge(a, b, orbit):
    """[a, b] für eine Gerade, [a, b, x, y] für einen Bogen um diesen Punkt."""
    (ax, ay), (bx, by) = (tree["nodes"][index[n]][1:3] for n in (a, b))
    size = math.dist((ax, ay), (bx, by))
    if orbit and abs(orbit) < len(tree["radii"]):
        radius = tree["radii"][abs(orbit)]
        if 0 < size < 2 * radius:
            side = math.copysign(math.sqrt(radius**2 - size**2 / 4), orbit)
            return [index[a], index[b], round((ax + bx) / 2 + side * (by - ay) / size), round((ay + by) / 2 - side * (bx - ax) / size)]
    elif orbit == 0 and a in orbits and orbits[a] == orbits.get(b) and orbits[a][1]:
        x, y = groups[orbits[a][0]]
        return [index[a], index[b], round(x), round(y)]
    return [index[a], index[b]]


def save(name, value):
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    (out / name).write_text(text)
    print(f"{name}: {len(text) // 1024} KB, gepackt {len(gzip.compress(text.encode())) // 1024} KB")


save("tree.json", {
    "version": tree["version"],
    # id, x, y, Art, Text, Aszendenz (0 = keine), Name im .build-Format
    "nodes": [node[:7] for node in tree["nodes"]],
    "edges": [edge(*e) for e in tree["edges"]],
    "texts": tree["texts"],
    "ascendancies": tree["ascendancies"],
    "classes": {a["i"]: a["n"] for c in tree["classes"] for a in c["a"]},
})

gems = json.loads((data / "valtrix-build/data/gems.json").read_text())["gems"]
save("gems.json", {gem["n"]: gem["d"] for gem in gems if gem.get("d")})

names, stats, about = {}, {}, {}
with gzip.open(data / "valtrix-poe-data/data/l10n/game_text.tsv.gz", "rt") as file:
    for kind, en, _ru, de, *_ in csv.reader(file, delimiter="\t", quoting=csv.QUOTE_NONE):
        if not de or de == en:
            continue
        if kind in "np":
            names.setdefault(en, de)
        elif kind in "sd":
            (stats if kind == "s" else about).setdefault(en.replace("\\n", "\n"), de.replace("\\n", "\n"))
save("de.json", {"names": names, "stats": stats, "gems": about})
