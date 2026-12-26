#!/usr/bin/env python3
"""Baut Namen und Grafiken der Items: site/items/, site/data/items-*.json und crates/core/data/goods.tsv.

Aufruf: python3 web/tools/items.py <base_items.json> <German/base_items.json> <uniques.json> <Ordner für die geladenen Bilder>
Alles kommt von RePoE (repoe-fork.github.io/poe2), dazu ein Stundenstand von GGGs Währungsbörse. Braucht Pillow.
"""
import csv, gzip, json, sys, time, urllib.request
from urllib.parse import quote
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
AGENT = {"User-Agent": "exalith (+https://github.com/darksoon/exalith)"}
SIZE = 112
GEAR = set("""Body Armour,Helmet,Gloves,Boots,TowerShield,Shield,Buckler,Focus,Targe,CrestShield,One Hand Mace,Two Hand Mace,
Warstaff,Crossbow,Two Hand Sword,Spear,Bow,Talisman,One Hand Sword,Amulet,Ring,Dagger,One Hand Axe,Two Hand Axe,Flail,Belt,
Wand,Staff,Sceptre,Claw,Quiver,Jewel,UtilityFlask,LifeFlask,ManaFlask""".replace("\n", "").split(","))
# Gruppe auf der Website je Itemklasse.
GROUPS = {"StackableCurrency": "currency", "Omen": "currency", "IncubatorStackable": "currency", "SoulCore": "rune",
          **dict.fromkeys(["MapFragment", "VaultKey", "PinnacleKeyStackable", "Breachstone", "Expedition2Logbooks", "Map",
                           "UncutSkillGemStackable", "UncutReservationGemStackable", "UncutSupportGemStackable", "TowerAugmentation",
                           "ItemisedSanctum", "UltimatumKey", "BrequelFruit"], "other"),
          **dict.fromkeys(GEAR, "gear")}

bases = json.loads(Path(sys.argv[1]).read_text())
in_german = json.loads(Path(sys.argv[2]).read_text())
uniques = json.loads(Path(sys.argv[3]).read_text())
cache = Path(sys.argv[4])
cache.mkdir(parents=True, exist_ok=True)


def fetch(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=AGENT), timeout=40) as answer:
        return answer.read()


# ---- Was die Währungsbörse handelt: Kennung und englischer Name ----
hour = (int(time.time()) // 3600 - 1) * 3600
digest = json.loads(fetch(f"https://web.poecdn.com/api/currency-exchange/poe2/{hour}"))
traded = {side for market in digest["markets"] for side in market["market_pair"]}
# Selten Gehandeltes fehlt in einer einzelnen Stunde: alles Stapelbare der gehandelten Klassen dazu.
classes = {bases[key]["item_class"] for key in traded if key in bases} - {"Support Skill Gem"}
goods = {key: item["name"] for key, item in bases.items() if item["name"] and (
    key in traded or (item["release_state"] == "released" and item["item_class"] in classes))}
(ROOT / "crates/core/data").mkdir(exist_ok=True)
(ROOT / "crates/core/data/goods.tsv").write_text("".join(
    f"{key}\t{name}\t{in_german.get(key, {}).get('name', '')}\n" for key, name in sorted(goods.items())))
print(len(goods), "Waren")

# ---- Name -> Grafik und Gruppe ----
found = {}
for key, item in bases.items():
    art, group = item["visual_identity"].get("dds_file"), GROUPS.get(item["item_class"])
    # Four…: PoE 2. Der Rest der Ausrüstung stammt noch aus dem ersten Teil.
    if not (item["name"] and art and group and item["release_state"] == "released"):
        continue
    if group == "gear" and "/Four" not in key and item["item_class"] not in ("Jewel", "Talisman"):
        continue
    found.setdefault(item["name"], (art, group))
for item in uniques.values() if isinstance(uniques, dict) else uniques:
    if not item["is_alternate_art"] and item["visual_identity"].get("dds_file"):
        found.setdefault(item["name"], (item["visual_identity"]["dds_file"], "gear"))


def load(art):
    path = cache / art.replace("/", "_").replace(".dds", ".webp")
    if not path.exists():
        try:
            path.write_bytes(fetch("https://repoe-fork.github.io/poe2/" + quote(art.replace(".dds", ".webp"))))
        except Exception as error:
            print("fehlt:", art, error)
            return art, None
    return art, path


out = ROOT / "site/items"
out.mkdir(exist_ok=True)
for old in out.iterdir():
    old.unlink()
files, taken, jobs = {}, set(), []
with ThreadPoolExecutor(6) as pool:
    for art, path in pool.map(load, sorted({art for art, _ in found.values()})):
        if not path:
            continue
        stem = name = Path(art).stem.lower()
        n = 1
        while name in taken:
            n += 1
            name = f"{stem}-{n}"
        taken.add(name)
        files[art] = name
        jobs.append((path, out / f"{name}.webp"))


def shrink(job):
    image = Image.open(job[0]).convert("RGBA")
    image.thumbnail((SIZE, SIZE), Image.LANCZOS)
    image.save(job[1], quality=78, method=4)


# Pillow rechnet ohne Sperre, Threads reichen.
with ThreadPoolExecutor(8) as pool:
    list(pool.map(shrink, jobs))

# Die Übersetzungen der App kennen nicht jedes neue Item, und manches heißt inzwischen anders: beides gilt.
today = {item["name"]: in_german[key]["name"] for key, item in bases.items() if in_german.get(key, {}).get("name")}
german = {}
with gzip.open(ROOT / "vendor/valtrix/crates/valtrix-poe-data/data/l10n/game_text.tsv.gz", "rt", encoding="utf8") as table:
    for row in csv.reader(table, delimiter="\t", quoting=csv.QUOTE_NONE):
        if row[0] == "n" and row[3]:
            german[row[1]] = row[3]
for lang, names_of in {"de": lambda name: {german.get(name, name), today.get(name, name)}, "en": lambda name: {name}}.items():
    table = {called: [files[art], group] for name, (art, group) in sorted(found.items()) if art in files for called in sorted(names_of(name))}
    text = json.dumps(table, ensure_ascii=False, separators=(",", ":"))
    (ROOT / f"site/data/items-{lang}.json").write_text(text)
    print(lang, len(table), "Namen,", len(text) // 1024, "KB, gepackt", len(gzip.compress(text.encode())) // 1024, "KB")
print(len(taken), "Bilder,", sum(f.stat().st_size for f in out.iterdir()) // 1024, "KB")
