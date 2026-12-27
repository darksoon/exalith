"""Macht aus den Atlas-Bäumen von RePoE site/data/atlas-de.json und atlas-en.json, dazu die Bilder in site/atlas/.

Aufruf: python3 web/tools/atlas.py ORDNER ATLASTREE-EXPORT SKILLTREE-EXPORT
Im Ordner liegen passive_skill_trees_Atlas.json und German_passive_skill_trees_Atlas.json
(https://repoe-fork.github.io/poe2/[German/]passive_skill_trees/Atlas.json).
Die Bilder sind von GGG: github.com/grindinggear/atlastree-export und github.com/grindinggear/poe2-skilltree-export.
Danach alles in die App kopieren (web/test/app.test.js nennt die Dateien). Braucht Pillow.
"""

import json
import math
import re
import sys
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageEnhance

SMALL, NOTABLE, CHOICE, ROOT, FREE = range(5)
ORDER = ["Main", "Breach", "Ritual", "Delirium", "Abyss", "Expedition", "Incursion"]
OUT = Path(__file__).parents[2] / "site/data"
source, ATLAS, SKILLS = map(Path, sys.argv[1:4])
ART = OUT.parent / "atlas"

# GGG veröffentlicht die Symbole von Path of Exile 2 nur zum Teil. Für den Rest steht das nächstliegende.
STAND_IN = {
    "AtlassAbyssalNode": "AbyssNode1", "AbyssNotable1": "AbyssNode1", "AbyssTo4": "AbyssCrack",
    "BreachNode2": "NewBreachNode", "BreachNodeChaos": "NewBreachNotable5", "BreachNotable8": "LegionNotable2",
    "MapsAdditionalBreaches": "RuptureMeter", "RareBreachMonsterBlessing": "NewBreachNotable2",
    "BreachBossClaspedHands": "NewBreachNotable4", "WheelofDisablingBreach": "NewBreachNotable6",
    **{f"BreachNotable{n}": f"NewBreachNotable{n}" for n in range(1, 8)},
    "DeliriumNotable2": "DeliriumNotable1", "DeliriumNotable3": "WheelofDisablingDelirium", "DeliriumNotable5": "DeliriumNotable4",
    "DeliriumNotable6": "DeliriumNotable1", "DeliriumNotable7": "DeliriumNotable4", "DeliriumNotable8": "WheelofDisablingDelirium",
    "ExpeditionNotable4": "KalguurNotable8", "ExpeditionNotable5": "KalguurNotable7", "ExpeditionDannig": "KalguurNotable1",
    "RitualNotable3": "RitualNotable", "RitualNotable4": "RitualNotable1", "WheelofDisablingRitual": "WheelofDisablingUltimatum",
    "DisablingMasterAlva": "AlvaNotable2", "KiracNotable4": "ConquerorNode1", "MapDuplication": "Mapnode",
    "StoneCircles": "KalguurNode", "AzmeriSpiritsNode": "MorePrimalWisps", "EssenceNode1": "EssenceNode2",
    "BossNotableDropMoreItems": "AtlasUniquemonsters1", "BossNotableGrantMoreExperience": "AtlasUniquemonsters2",
    "GrassBiome": "HarvestNotable1", "ForestBiome": "AzmeriForestNotable1", "SwampBiome": "BlightNotable6", "WaterBiome": "TheTangle4",
    "DesertBiome": "MirageNotable1", "MountainBiome": "EssenceNotable2", "CityBiome": "JunNotable4",
}
CELL, COLUMNS = 96, 24
FRAMES = {
    SMALL: ("PSSkillFrame", "PSSkillFrameHighlighted", "PSSkillFrameActive"),
    NOTABLE: ("NotableFrameUnallocated", "NotableFrameCanAllocate", "NotableFrameAllocated"),
    CHOICE: ("KeystoneFrameUnallocated", "KeystoneFrameCanAllocate", "KeystoneFrameAllocated"),
}
# Wie weit das Symbol unter den Rahmen reicht, als Anteil am Bild.
INNER = {SMALL: 0.74, NOTABLE: 0.66, CHOICE: 0.66}
SIGNS = {"Breach": "Breach", "Ritual": "Ritual", "Delirium": "Delirium", "Abyss": "Abyss", "Expedition": "Expedition", "Incursion": "Alva"}
art = {}


def picture(node):
    """Nummer des Bilds zu einem Punkt, je Baum gezählt. Gleiche Symbole mit gleichem Rahmen teilen sich eins."""
    own = art.setdefault((node.get("atlas_subtree") or {}).get("id", "Main"), {})
    shape = SMALL if kind(node) == FREE else kind(node)
    return own.setdefault((Path(node["icon"]).stem, shape), len(own))


def sheets():
    """Alle Symbole beider Exporte: Name -> (gesetzt, frei), das größte gewinnt."""
    found, files = {}, {}

    def cut(file, box):
        image = files.setdefault(file, None) or files.__setitem__(file, Image.open(file).convert("RGBA")) or files[file]
        return image.crop((box["x"], box["y"], box["x"] + box["w"], box["y"] + box["h"]))

    old = json.loads((ATLAS / "data.json").read_text())["sprites"]
    sheet = lambda name: ATLAS / "assets" / old[name]["0.5"]["filename"].split("/")[-1].split("?")[0]
    for size in ("normal", "notable", "keystone"):
        for path, box in old[f"{size}Active"]["0.5"]["coords"].items():
            off = old[f"{size}Inactive"]["0.5"]["coords"][path]
            found[Path(path).stem] = (cut(sheet(f"{size}Active"), box), cut(sheet(f"{size}Inactive"), off))
    new, dark = (json.loads((SKILLS / f"assets/{name}.json").read_text())["frames"] for name in ("skills", "skills-disabled"))
    for name in {name for own in art.values() for name, _ in own}:
        for key in new:
            if name not in found and key.startswith("notableActive:") and Path(key).stem == name:
                off = dark[key.replace("Active", "Inactive")]["frame"]
                found[name] = (cut(SKILLS / "assets/skills.webp", new[key]["frame"]), cut(SKILLS / "assets/skills-disabled.webp", off))
    part = lambda group, name: cut(sheet(group), old[group]["0.5"]["coords"][name])
    return found, part


def paint():
    found, part = sheets()
    ART.mkdir(exist_ok=True)
    for tree, own in art.items():
        whole = Image.new("RGBA", (COLUMNS * CELL, math.ceil(3 * len(own) / COLUMNS) * CELL))
        for (name, shape), n in own.items():
            bright, dull = found[name if name in found else STAND_IN[name]]
            for state, frame in enumerate(FRAMES[shape]):
                inner = round(CELL * INNER[shape])
                icon = (dull if state == 0 else bright).resize((inner, inner), Image.LANCZOS)
                mask = Image.new("L", (4 * inner, 4 * inner))
                ImageDraw.Draw(mask).ellipse((0, 0, 4 * inner - 1, 4 * inner - 1), fill=255)
                cell = Image.new("RGBA", (CELL, CELL))
                cell.paste(icon, ((CELL - inner) // 2,) * 2, ImageChops.multiply(mask.resize(icon.size, Image.LANCZOS), icon.getchannel("A")))
                cell.alpha_composite(part("frame", frame).resize((CELL, CELL), Image.LANCZOS))
                whole.paste(cell, ((3 * n + state) % COLUMNS * CELL, (3 * n + state) // COLUMNS * CELL))
        whole.save(ART / f"{tree}-points.webp", quality=72, alpha_quality=40, method=4)
    signs = {tree: part("mastery", f"Art/2DArt/SkillIcons/passives/AtlasTrees/AtlasPassiveMastery{sign}.png") for tree, sign in SIGNS.items()}
    signs["Main"] = part("startNode", "AtlasPassiveSkillScreenStart")
    for tree, image in signs.items():
        image.resize((220, 220), Image.LANCZOS).save(ART / f"{tree}.webp", quality=85, method=6)
    wheel = Image.open(ATLAS / "assets/atlas-background-4.webp").convert("RGB").resize((1400, 1400), Image.LANCZOS)
    ImageEnhance.Brightness(wheel).enhance(1.25).save(ART / "wheel.webp", quality=72, method=6)
    pairs = [name for own in art.values() for name, _ in own]
    print("Bilder", len(pairs), "KB", {f.name: f.stat().st_size // 1024 for f in sorted(ART.iterdir())}, "Ersatz", sum(name not in found for name in pairs))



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
            tree["nodes"].append([spot["hash"], x, y, kind(node), node["name"], lines, *([] if node["is_atlas_root"] else [picture(node)])])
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
paint()
