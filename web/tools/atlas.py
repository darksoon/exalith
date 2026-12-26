"""Macht aus den Atlas-Bäumen von RePoE site/data/atlas-de.json und atlas-en.json.

Aufruf: python3 web/tools/atlas.py ORDNER
Im Ordner liegen passive_skill_trees_Atlas.json und German_passive_skill_trees_Atlas.json
(https://repoe-fork.github.io/poe2/[German/]passive_skill_trees/Atlas.json).
"""

import json
import math
import re
import sys
from pathlib import Path

SMALL, NOTABLE, CHOICE, ROOT, FREE = range(5)
ORDER = ["Main", "Breach", "Ritual", "Delirium", "Abyss", "Expedition", "Incursion"]
OUT = Path(__file__).parents[2] / "site/data"
source = Path(sys.argv[1])


def plain(text):
    return re.sub(r"\[(?:[^\]|]*\|)?([^\]]*)\]", r"\1", text)


def kind(node):
    if node["is_atlas_root"]:
        return ROOT
    if node["is_free"]:
        return FREE
    return CHOICE if node["is_keystone"] else NOTABLE if node["is_notable"] else SMALL


def build(data):
    nodes = {n["hash"]: n for n in data["passives"].values()}
    trees = {name: {"id": name, "nodes": [], "edges": []} for name in ORDER}
    where, links = {}, []
    for g, group in enumerate(data["groups"]):
        for spot in group["passives"]:
            ring = spot["radius"]
            angle = 2 * math.pi * spot["position_clockwise"] / data["skills_per_orbit"][ring]
            x = group["x"] + data["orbit_radii"][ring] * math.sin(angle)
            y = group["y"] - data["orbit_radii"][ring] * math.cos(angle)
            node = nodes[spot["hash"]]
            tree = trees[(node.get("atlas_subtree") or {}).get("id", "Main")]
            where[spot["hash"]] = (tree, len(tree["nodes"]), g, ring)
            lines = [part for text in node["stat_text"] or [] for part in plain(text).split("\n")]
            tree["nodes"].append([spot["hash"], x, y, kind(node), node["name"], lines])
            links += [(spot["hash"], other) for other in spot["connections"]]
    for one, two in links:
        (tree, a, g, ring), (_, b, h, other) = where[one], where[two]
        # Auf demselben Ring läuft die Verbindung als Bogen.
        bent = [data["orbit_radii"][ring]] if g == h and ring == other and ring else []
        if bent:
            group = data["groups"][g]
            first, second = tree["nodes"][a], tree["nodes"][b]
            cross = (first[1] - group["x"]) * (second[2] - group["y"]) - (first[2] - group["y"]) * (second[1] - group["x"])
            bent.append(1 if cross > 0 else 0)
        tree["edges"].append([a, b, *bent])
    for tree in trees.values():
        left, top = (min(n[i] for n in tree["nodes"]) for i in (1, 2))
        for n in tree["nodes"]:
            n[1], n[2] = round(n[1] - left), round(n[2] - top)
    return list(trees.values())


for name, code in (("German_passive_skill_trees_Atlas.json", "de"), ("passive_skill_trees_Atlas.json", "en")):
    trees = build(json.loads((source / name).read_text()))
    (OUT / f"atlas-{code}.json").write_text(json.dumps(trees, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(code, {t["id"]: sum(n[3] < ROOT for n in t["nodes"]) for t in trees})
