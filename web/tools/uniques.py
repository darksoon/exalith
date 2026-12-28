#!/usr/bin/env python3
"""Baut site/data/uniques.json aus den Item-Listen von Path of Building (PoE 2).

Aufruf: python3 web/tools/uniques.py <PathOfBuilding-PoE2/src/Data>
Je Name: [Basis, Stufe, Zeilen der Basis, Eigenschaften], nur in der heutigen Fassung.
"""
import json, re, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DATA = Path(sys.argv[1])
HEAD = re.compile(r"^(League|Source|Variant|Version|Requires|LevelReq|Limited to|Radius|Sockets|Quality|Selected|Has Alt|Upgrade|Implicits|Item Level|Unreleased|Corrupted|Rune|Charm Slots|Spirit|Unique ID|Base Type Id)\b(?=.*:|\s+Level)|^Requires ")

levels = {}
for path in sorted((DATA / "Bases").glob("*.lua")):
    for part in path.read_text().split('\tname = "')[1:]:
        found = re.search(r"\breq = \{[^}]*level = (\d+)", part)
        levels[part.split('"')[0]] = int(found[1]) if found else 0

out = {}
for path in sorted((DATA / "Uniques").glob("*.lua")):
    for block in re.findall(r"\[\[\n(.*?)\]\]", path.read_text(), re.S):
        rows = [row.strip() for row in block.strip().split("\n") if row.strip()]
        current = {kind: str(len([row for row in rows if row.startswith(f"{kind.title()}:")])) for kind in ("variant", "version")}
        def keep(row):
            return all(current[kind] in ids.split(",") for kind, ids in re.findall(r"\{(variant|version):([\d,]+)\}", row))
        kept = [re.sub(r"\{[a-z]+(?::[^}]*)?\}", "", row) for row in rows if keep(row)]
        name, base, rest = kept[0], kept[1], kept[2:]
        start = next((i for i, row in enumerate(rest) if row.startswith("Implicits:")), None)
        level = next((int(m[1]) for row in rest if (m := re.search(r"(?:Requires Level|LevelReq:) (\d+)", row))), levels.get(base, 0))
        body = [row for row in (rest[start + 1:] if start is not None else rest) if not HEAD.match(row)]
        # Die Zahl hinter "Implicits" zählt auch die Zeilen alter Fassungen.
        raw = next((i for i, row in enumerate(rows) if row.startswith("Implicits:")), None)
        count = sum(keep(row) for row in rows[raw + 1:raw + 1 + int(rows[raw].split(":")[1])]) if raw is not None else 0
        out[name] = [base, level, body[:count], body[count:]]
(ROOT / "site/data/uniques.json").write_text(json.dumps(out, ensure_ascii=False, separators=(",", ":")))
print(len(out), "Uniques")
