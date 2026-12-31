#!/usr/bin/env python3
"""Ergänzt deutsche Itemnamen in vendor/valtrix und meldet, was gegenüber der Handelsseite noch fehlt.

Aufruf: python3 web/tools/names.py <items-en.json> <items-de.json>
Die Listen: https://www.pathofexile.com/api/trade2/data/items und https://de.pathofexile.com/api/trade2/data/items
Endet mit Fehler, wenn ein deutscher Name der Handelsseite unbekannt ist: dann unten ein Paar ergänzen.
"""
import gzip, json, sys
from pathlib import Path

DATA = Path(__file__).resolve().parents[2] / "vendor/valtrix/crates/valtrix-poe-data/data/l10n"
COLS, DE = 9, 1
# Englisch: Deutsch. Ersetzt den alten deutschen Namen; der bleibt lesbar (Zeilen „a“).
NEW = {
    "Molten Tenet": "Geschmolzene Lehre", "Eshtera's Path": "Eshteras Weg", "Safrin's Resolve": "Safrins Entschlossenheit",
    "Zaida's Longevity": "Zaidas Langlebigkeit", "Pledge of Absolution": "Gelübde der Absolution",
    "Horns of Brynden": "Hörner von Brynden", "Reverie": "Träumerei", "The Biting Gale": "Der beißende Sturm",
    "Vow of Naoma": "Naomas Gelübde", "Anoint in Blood": "Mit Blut gesalbt", "Gatecrasher": "Pfortenbrecher",
    "Goldshaper": "Goldformer", "Zalatl's Ire": "Zalatls Zorn", "Briarpatch": "Dornenhecke",
    "Runemastered Deified Crest Shield": "Runenveredelter Vergötterter Wappenschild",
    "Bloodbound Essence": "Blutgebundene Essenz", "Essence of the Sanguar": "Essenz der Sanguar", "Bat Idol": "Fledermaus-Götze",
    "Lesser Charging Rune": "Kleine Laderune", "Scattered Fragments": "Verstreute Fragmente", "Toxic Residue": "Giftige Rückstände",
    "Multitrap": "Mehrfachfalle", "Sanguar Thread": "Sanguarfaden", "Sanguar Oil": "Sanguaröl", "Sanguar Resin": "Sanguarharz",
}
# GGG hat den englischen Namen geändert.
RENAMED = {"Brynabas": "Byrnabas", "The Immortan": "The Road Warrior", "Splinter of Loratta": "Splinter of Lorrata"}
CLASSES = {"Runemastered Deified Crest Shield": "CrestShield"}


def read(name):
    with gzip.open(DATA / name, "rt", encoding="utf8", newline="") as file:
        return file.read().rstrip("\n").split("\n")


def write(name, lines):
    (DATA / name).write_bytes(gzip.compress(("\n".join(lines) + "\n").encode(), 9, mtime=0))


lines, todo = [], dict(NEW)
have = set(read("game_text.tsv.gz"))
for line in read("game_text.tsv.gz"):
    cells = line.split("\t")
    if cells[0] == "n":
        cells[1] = RENAMED.get(cells[1], cells[1])
        german = todo.pop(cells[1], None)
        if german:
            old = cells[2 + DE]
            alias = "\t".join(["a", cells[1], "", old] + [""] * (COLS - 2))
            if old and old != german and alias not in have:
                lines.append(alias)
            cells[2 + DE] = german
        line = "\t".join(cells)
    lines.append(line)
lines += ["\t".join(["n", en, "", de] + [""] * (COLS - 2)) for en, de in todo.items()]
write("game_text.tsv.gz", lines)

client = read("client_text.tsv.gz")
known = {tuple(line.split("\t")[:2]) for line in client}
write("client_text.tsv.gz", client + [f"c\t{base}\t{kind}" for base, kind in CLASSES.items() if ("c", base) not in known])

names = {}
for line in lines:
    cells = line.split("\t")
    if cells[0] == "n":
        names.setdefault(cells[2 + DE] or cells[1], cells[1])
for line in lines:
    if line.startswith("a\t"):
        names.setdefault(line.split("\t")[2 + DE], line.split("\t")[1])


def trade(path):
    entries = [entry for group in json.loads(Path(path).read_text())["result"] for entry in group["entries"]]
    return {entry[key] for entry in entries for key in ("name", "type") if entry.get(key)}


english, german = trade(sys.argv[1]), trade(sys.argv[2])
# Gleich geschriebene Namen brauchen keine Übersetzung.
missing = sorted(name for name in german - english if name not in names)
stale = sorted(f"{name} -> {names[name]}" for name in german if name in names and names[name] not in english)
print(len(german), "deutsche Namen, unbekannt:", missing, "führt zu altem Namen:", stale)
sys.exit(bool(missing or stale))
