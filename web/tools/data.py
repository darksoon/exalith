#!/usr/bin/env python3
"""Baut site/data/ und site/tree/ für die Build-Seiten: Passivbaum, Gemmen, Begriffe, deutsche Spieltexte.

Aufruf: python3 web/tools/data.py <poe2-skilltree-export> <RePoE-Ordner>
Der Baum mit Bildern kommt von GGG (github.com/grindinggear/poe2-skilltree-export), Texte je Sprache
von RePoE (repoe-fork.github.io/poe2, geholt mit web/tools/repoe.sh). Braucht Pillow.
"""
import csv, gzip, json, math, re, shutil, sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
GGG, REPOE = Path(sys.argv[1]), Path(sys.argv[2])
OUT, ART = ROOT / "site/data", ROOT / "site/tree"
shutil.rmtree(OUT, ignore_errors=True)
shutil.rmtree(ART, ignore_errors=True)
OUT.mkdir()
ART.mkdir()


def load(name, lang=""):
    return json.loads((REPOE / lang / f"{name}.json").read_text())


def save(name, value):
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    (OUT / name).write_text(text)
    print(f"{name}: {len(text) // 1024} KB, gepackt {len(gzip.compress(text.encode())) // 1024} KB")


MARK = re.compile(r"\[(?:([^|\]]*)\|)?([^\]]*)\]")
NUMBER = re.compile(r"[+-]?(?:\d+(?:\.\d+)?|#)")
plain = lambda text: MARK.sub(r"\2", text)
tidy = lambda text: re.sub(r"<[^<>]*>\{([^{}]*)\}", r"\1", text.replace("\r\n", "\n")).strip()
form = lambda text: NUMBER.sub("#", text)

# ---- Übersetzung: englische Zeile -> deutsche Zeile, Zahlen werden übernommen ----
names, lines = {}, {}


def learn(en, de, keep=False):
    """en und de mit {0}, {1} … Die deutsche Fassung verweist auf die n-te Zahl der englischen."""
    en, de = tidy(en), tidy(de)
    flat = re.sub(r"\{(\d+)[^{}]*\}", lambda m: f"\0{m[1]}\0", plain(en))
    key, at = "", 0
    for found in re.finditer(r"[+-]?(?:\0(\d+)\0|\d+(?:\.\d+)?)", flat):
        key += flat[at:found.start()] + (re.sub(r"\0\d+\0", "#", found[0]))
        at = found.end()
    key += flat[at:]
    # Stelle der Platzhalter unter allen Zahlen der Zeile
    places = [m[1] for m in re.finditer(r"[+-]?(?:\0(\d+)\0|\d+(?:\.\d+)?)", flat)]
    def put(match):
        return "{%d}" % places.index(match[1]) if match[1] in places else match[0]
    target = re.sub(r"\{(\d+)[^{}]*\}", put, de)
    lines.setdefault(form(key), {}).setdefault(key, (target, keep))


for part in ("passive_skill_stat_descriptions", "stat_descriptions"):
    for en, de in zip(load(f"st/{part}"), load(f"st/{part}", "German")):
        assert en["ids"] == de["ids"]
        for a, b in zip(en["English"], de["German"]):
            if a["string"] and b["string"] and a["string"] != b["string"]:
                learn(a["string"], b["string"], bool(en.get("trade_stats")))

en_bases, de_bases = load("base_items"), load("base_items", "German")
for key, item in en_bases.items():
    if key in de_bases and item["name"] and de_bases[key]["name"] != item["name"]:
        names.setdefault(item["name"], de_bases[key]["name"])
with gzip.open(ROOT / "vendor/valtrix/crates/valtrix-poe-data/data/l10n/game_text.tsv.gz", "rt") as file:
    for kind, en, _ru, de, *_ in csv.reader(file, delimiter="\t", quoting=csv.QUOTE_NONE):
        if not de or de == en:
            continue
        if kind in "np":
            names.setdefault(en, de)
        elif kind == "s":
            en, de = en.replace("\\n", "\n"), de.replace("\\n", "\n")
            for key, (target, _) in lines.get(form(en), {}).items():
                lines[form(en)][key] = (target, True)  # kommt auf Items vor
            if form(en) not in lines:
                spots = [m[0] for m in NUMBER.finditer(en)]
                free = iter([i for i, spot in enumerate(spots) if "#" in spot])
                lines[form(en)] = {en.replace("+#", "#").replace("-#", "#"): (re.sub("#", lambda _: "{%d}" % next(free, 0), de), True)}


def translate(text):
    """Deutsche Fassung oder None."""
    found = lines.get(form(plain(text)))
    values = NUMBER.findall(plain(text))
    for key, (target, _) in (found or {}).items():
        want = NUMBER.findall(key)
        if all("#" in w or w == v for w, v in zip(want, values)):
            def put(match):
                value = values[int(match[2])] if int(match[2]) < len(values) else match[0]
                return value if value[:1] in "+-" else match[1] + value
            return re.sub(r"([+-]?)\{(\d+)\}", put, target)
    if "\n" in text:
        parts = [translate(part) for part in text.split("\n")]
        return "\n".join(parts) if all(parts) else None
    return None


# ---- Gemmen und Fertigkeiten, fertig beschrieben je Stufe ----
used = set()


def mark(text):
    text = tidy(text)
    used.update(m[1] or m[2] for m in MARK.finditer(text))
    return text


def by_level(texts):
    """{Stufe: Text} -> ein Text, oder [Vorlage mit {0}, [Werte …], …], oder Liste der Texte ab Stufe 1."""
    if len(set(texts.values())) == 1:
        return mark(next(iter(texts.values())))
    levels = [texts.get(str(n)) for n in range(1, 41)]
    levels = [mark(t) if t else None for t in levels]
    shapes = {re.sub(r"\d+(?:\.\d+)?", "#", t) for t in levels if t}
    if len(shapes) > 1:
        return {"levels": levels}
    count = iter(range(99))
    values = [re.findall(r"\d+(?:\.\d+)?", t) if t else None for t in levels]
    template = re.sub("#", lambda _: "{%d}" % next(count), shapes.pop())
    return [template, *[" ".join(v[i] if v else "" for v in values).rstrip() for i in range(len(next(filter(None, values))))]]


def skill(data):
    out = {"d": mark(data.get("active_skill", {}).get("description", ""))} if data.get("active_skill") else {}
    if data.get("cast_time") and data.get("active_skill"):
        out["cast"] = data["cast_time"]
    for key in ("cooldown", "attack_speed_multiplier"):
        if data["static"].get(key):
            out[key.split("_")[0]] = data["static"][key]
    if data["static"].get("cost_multiplier", 100) != 100:
        out["cost"] = data["static"]["cost_multiplier"]
    costs = {}
    for level, values in {**data["per_level"]}.items():
        for kind, value in (values.get("costs") or {}).items():
            costs.setdefault(kind, {})[level] = value
    for kind, value in (data["static"].get("costs") or {}).items():
        costs[kind] = {str(n): value for n in range(1, 41)}
    if costs:
        out["costs"] = {k: " ".join(str(v.get(str(n), "")) for n in range(1, 41)).rstrip() for k, v in costs.items()}
    sets = []
    for part in data["stat_sets"]:
        fixed = part["static"].get("stat_text") or {}
        grown = {}
        for level, values in part["per_level"].items():
            for key, text in (values.get("stat_text") or {}).items():
                grown.setdefault(key, {})[level] = text
        order = part["static"].get("tooltip_order") or []
        keys = sorted({**fixed, **grown}, key=lambda k: order.index(k) if k in order else 999)
        entry = {"s": [by_level(grown[k]) if k in grown else mark(fixed[k]) for k in keys if grown.get(k) or fixed.get(k)]}
        label = part.get("label")
        if label and label[0]:
            entry["l"] = label[0] if label[0] == label[1] or not GERMAN else label[1]
        crit = part["static"].get("crit_chance")
        if crit:
            entry["crit"] = crit / 100
        quality = [[mark(re.sub(r"\{[^{}]*\}", "{0}", q["stat"])), list(q["stats"].values())[0] / 1000] for q in part["static"].get("quality_stats") or [] if len(q["stats"]) == 1]
        if quality:
            entry["q"] = quality
        if entry["s"] or quality:
            sets.append(entry)
    # Gleiche Zeilen stehen nur einmal da.
    seen = set()
    for entry in sets:
        entry["s"] = [s for s in entry["s"] if json.dumps(s) not in seen and not seen.add(json.dumps(s))]
        if "q" in entry:
            entry["q"] = [q for q in entry["q"] if str(q) not in seen and not seen.add(str(q))] or entry.pop("q") and []
    out["sets"] = [e for e in sets if e["s"] or e.get("q")]
    return out


tree = json.loads((GGG / "data.json").read_text())
nodes = {int(k): v for k, v in tree["nodes"].items() if k != "root"}
other = {int(k): v for k, v in tree["skillOverrides"].items()}
passives = {lang: {p["hash"]: p for p in load("Default", lang)["passives"].values()} for lang in ("", "German")}
granted = sorted({p["granted_skill"] for p in passives[""].values() if p.get("granted_skill")}, key=str)
gem_names = {}
for lang, code in (("", "en"), ("German", "de")):
    GERMAN = bool(lang)
    gems, skills, tags = load("skill_gems", lang), load("skills", lang), load("gem_tags", lang)
    out = {}
    for path, gem in gems.items():
        name = gem["base_item"]["display_name"]
        if not name or name.startswith("[") or gem["base_item"]["release_state"] == "unreleased":
            continue
        key = path.rsplit("/", 1)[1]
        entry = {"n": name, "c": gem.get("color") or "w", "a": gem["gem_type"] != "support"}
        if gem.get("support_text"):
            entry["d"] = mark(gem["support_text"])
        shown = [tags.get(tag) for tag in gem.get("tags", [])]
        entry["t"] = ", ".join(dict.fromkeys(plain(t) for t in shown if t))
        weights = gem.get("requirement_weights") or {}
        entry["r"] = [weights.get(k, 0) for k in ("strength", "dexterity", "intelligence")]
        parts = [skill(skills[s]) for s in gem.get("grants_skills", []) if s in skills]
        for part in parts:
            entry = {**part, **entry, "sets": entry.get("sets", []) + part["sets"]}
        out[key] = {k: v for k, v in entry.items() if v not in ("", [], None)}
        if code == "en":
            gem_names.setdefault(name, key)
        elif names.get(gems_en[path]["base_item"]["display_name"]) is None:
            names[gems_en[path]["base_item"]["display_name"]] = name
    gems_en = gems if code == "en" else gems_en
    for name in granted:
        ident = name if isinstance(name, str) else name.get("id")
        if ident in skills and skills[ident].get("active_skill"):
            out[ident.rsplit("/", 1)[-1]] = {"n": skills[ident]["active_skill"]["display_name"], "c": "w", "a": True, **skill(skills[ident])}
    save(f"gems-{code}.json", {"names": gem_names, "gems": out})
    if code == "en":
        skills_en = skills
    else:
        for ident, value in skills_en.items():
            a, b = value.get("active_skill"), skills.get(ident, {}).get("active_skill")
            if a and b and a["display_name"] and a["display_name"] != b["display_name"]:
                names.setdefault(a["display_name"], b["display_name"])

# ---- Baum ----
SMALL, NOTABLE, KEYSTONE, JEWEL, START, ASCENDANCY_START, ATTRIBUTE, MASTERY = range(8)


def kind(node):
    for key, value in (("classStartIndex", START), ("isAscendancyStart", ASCENDANCY_START), ("isMastery", MASTERY), ("isKeystone", KEYSTONE), ("isJewelSocket", JEWEL), ("isNotable", NOTABLE), ("isGenericAttribute", ATTRIBUTE)):
        if key in node:
            return value
    return SMALL


def frames(name):
    return {k.split(":", 1)[1]: [v["frame"][c] for c in "xywh"] for k, v in json.loads((GGG / f"assets/{name}.json").read_text())["frames"].items()}


def both(name):
    """Bildausschnitte nach Art getrennt: aktiv und inaktiv liegen verschieden."""
    raw = json.loads((GGG / f"assets/{name}.json").read_text())["frames"]
    return {tuple(k.replace("Inactive", "").replace("Active", "").split(":", 1)): [v["frame"][c] for c in "xywh"] for k, v in raw.items()}


active, quiet = both("skills"), both("skills-disabled")
masteries = (frames("mastery-effect-active"), frames("mastery-effect-disabled"))
icons, icon_at = [], {}


def icon(node):
    k = kind(node)
    if k == MASTERY:
        pick = [m.get(node["activeEffectImage"]) for m in masteries]
    else:
        order = {KEYSTONE: ("keystone", "notable", "normal"), NOTABLE: ("notable", "normal")}.get(k, ("normal", "notable"))
        size = next((s for s in order if (s, node["icon"]) in active), None)
        pick = [active.get((size, node["icon"])), quiet.get((size, node["icon"]))]
    if not pick[0]:
        return -1
    key = str(pick)
    if key not in icon_at:
        icon_at[key] = len(icons)
        icons.append(pick[0] + (pick[1] or pick[0]))
    return icon_at[key]


liquid = {re.sub(r"[^A-Za-z]", "", item["name"]): item["name"] for key, item in en_bases.items() if "Liquid" in item["name"] or "DistilledEmotion" in key}
texts, texts_de, text_at, missing = [], [], {}, set()
# Diese paar Zeilen fehlen in RePoE.
for en, de in (
    ("{0} Passive Skill Points become Weapon Set Skill Points", "{0} passive Fertigkeitspunkte werden zu Waffensatz-Fertigkeitspunkten"),
    ("Grants {0} Passive Skill Point", "Gewährt {0} passiven Fertigkeitspunkt"),
    ("Grants {0} Passive Skill Points", "Gewährt {0} passive Fertigkeitspunkte"),
):
    learn(en, de)
GRANTS = re.compile(r"^Grants Skill: (Level \d+ )?(.+)$")


def german(stat):
    found = GRANTS.match(plain(stat))
    if found:
        return f"Gewährt Fertigkeit: {(found[1] or '').replace('Level', 'Stufe')}{names.get(found[2], found[2])}"
    out = translate(stat)
    # RePoE hat im Deutschen vereinzelt andere Werte als das Spiel. Dann lieber Englisch.
    if out and sorted(re.findall(r"\d+", plain(out))) != sorted(re.findall(r"\d+", plain(stat))):
        print("Zahlen verschieden:", plain(stat), "|", plain(out))
        out = None
    if out is None:
        missing.add(plain(stat))
    return out or stat


def text(node):
    ident = node["skill"]
    en, de = (passives[lang].get(ident, {}) for lang in ("", "German"))
    title = plain(node["name"])
    stats = [mark(s) for s in node["stats"]]
    extra = {}
    if en.get("flavour_text"):
        extra["f"] = tidy(en["flavour_text"])
    grant = en.get("granted_skill")
    if grant:
        extra["g"] = (grant if isinstance(grant, str) else grant["id"]).rsplit("/", 1)[-1]
    if node.get("recipe"):
        extra["r"] = [liquid.get(r, r) for r in node["recipe"]]
    if node.get("grantedPassivePoints"):
        extra["p"] = node["grantedPassivePoints"]
    key = json.dumps([title, stats, extra])
    if key not in text_at:
        text_at[key] = len(texts)
        texts.append([title, stats, extra] if extra else [title, stats])
        more = {**extra, **({"f": tidy(de["flavour_text"])} if extra.get("f") and de.get("flavour_text") else {}), **({"r": [names.get(r, r) for r in extra["r"]]} if "r" in extra else {})}
        shown = [plain(de.get("name") or names.get(title, title)), [mark(german(s)) for s in stats]]
        texts_de.append([*shown, more] if more else shown)
        if title and shown[0] != title:
            names.setdefault(title, shown[0])
    return text_at[key]


choices, variants = {}, {}
for ident, node in nodes.items():
    for one in node.get("variantEffects", []):
        variants.setdefault(ident, []).append(one["effect"])
        choices[one["effect"]] = [text({**node, "stats": one["stats"]}), icon(node)]
ascendancies, shift = [], {}
for cls in tree["classes"]:
    for n, a in enumerate(cls["ascendancies"], 1):
        start = next((x for x in nodes.values() if x.get("ascendancyId") == a["id"] and x.get("isAscendancyStart")), None)
        if a["name"]:
            # Abyssal Lich teilt sich die Punkte mit dem Lich.
            base = a["id"] if start else a["id"].rstrip("abc")
            ascendancies.append({"id": a["id"], "n": a["name"], "c": cls["name"], "base": base, "art": f"{cls['name'].lower()}-{n}", "f": tidy(a["flavourText"]), "o": {int(k): v for k, v in (a["overridePairs"] or {}).items()}})
        if start and a["name"]:
            shift[a["id"]] = (start["x"] + a["offsetX"], start["y"] + a["offsetY"])
where = {a["id"]: i + 1 for i, a in enumerate(ascendancies)}


def at(node):
    dx, dy = shift.get(node.get("ascendancyId"), (0, 0))
    return round(node["x"] - dx), round(node["y"] - dy)


rows, index = [], {}
for ident, node in nodes.items():
    if node.get("ascendancyId") and node["ascendancyId"] not in shift:
        continue  # noch nicht im Spiel
    linked = node["in"] or node["out"]
    look = 1 if node.get("isBlighted") else 2 if node.get("isMultipleChoice") or node.get("isMultipleChoiceOption") else 3 if node.get("unlockConstraint") and not node.get("ascendancyId") else 0
    index[ident] = len(rows)
    row = [ident, *at(node), kind(node), text(node), where.get(node.get("ascendancyId"), 0), node["id"], icon(node), look, node.get("unlockConstraint", {}).get("nodes", [0])[0] if linked or node.get("unlockConstraint") else -1]
    while row[-1] == 0:
        row.pop()
    rows.append(row)

edges = []
for a, node in nodes.items():
    curves = {int(c["to"]): c for c in node.get("connections", [])}
    for b in map(int, node["out"]):
        if a not in index or b not in index or node.get("hideConnection") or nodes[b].get("hideConnection"):
            continue
        end = nodes[b]
        if node.get("ascendancyId") != end.get("ascendancyId") or MASTERY in (kind(node), kind(end)):
            continue
        curve, center = curves.get(b, {}), None
        if curve.get("orbitX") is not None:
            center = curve["orbitX"], curve["orbitY"]
        elif not curve and node["group"] == end["group"] and node["orbit"] == end["orbit"] and node["orbit"]:
            group = tree["groups"][str(node["group"])]
            center = group["x"], group["y"]
        edge = [index[a], index[b]]
        if center:
            dx, dy = shift.get(node.get("ascendancyId"), (0, 0))
            edge += [round(center[0] - dx), round(center[1] - dy)]
        edges.append(edge)

# Das Muster in der Mitte leuchtet, sobald ein wichtiger Punkt seiner Gruppe gesetzt ist.
lit = {}
for ident, node in nodes.items():
    if node.get("isMastery") and ident in index:
        lit[index[ident]] = [index[int(n)] for n in tree["groups"][str(node["group"])]["nodes"] if int(n) in index and nodes[int(n)].get("isNotable")]

save("tree.json", {
    "version": "1.0.1",
    # Kennung, x, y, Art, Text, Aszendenz (0 = keine), Name im .build-Format, Bild, Rahmen, sichtbar erst mit Punkt (-1 = nur wenn gesetzt)
    "nodes": rows, "edges": edges, "lit": lit, "texts": texts, "icons": icons,
    "frames": frames("frame"), "jewels": frames("jewel"),
    "other": {k: [text(v), icon(v), v["id"]] for k, v in other.items()},
    "choices": choices,
    "variants": variants,
    # Knoten ohne Kosten, Knoten mit zusätzlichen Punkten, Knoten mit zusätzlichen Waffensatz-Punkten
    "free": [i for i in index if nodes[i].get("isFree") or nodes[i].get("isMultipleChoiceOption")],
    "extra": {i: nodes[i]["grantedPassivePoints"] for i in index if nodes[i].get("grantedPassivePoints")},
    "extraSet": {i: nodes[i]["weaponPassivePointsGranted"] for i in index if nodes[i].get("weaponPassivePointsGranted")},
    "ascendancies": ascendancies,
    "classes": {c["name"]: {"start": next(index[i] for i, x in nodes.items() if n in x.get("classStartIndex", [])), "o": {int(k): v for k, v in (c.get("overridePairs") or {}).items()}} for n, c in enumerate(tree["classes"]) if c["ascendancies"]},
})
save("tree-de.json", texts_de)

stats = {}
for shape in lines.values():
    for key, (target, keep) in shape.items():
        if keep:
            stats[key] = plain(target)
english, german = load("characters"), load("characters", "German")
for key, one in english.items() if isinstance(english, dict) else enumerate(english):
    names[one["name"]] = german[key]["name"]
save("de.json", {"names": {k: v for k, v in names.items() if k and k != v}, "stats": stats})

# Begriffe, die in den Texten vorkommen, und die Begriffe in deren Erklärung.
raw = {lang: load("keywords", lang) for lang in ("", "German")}
for _ in range(3):
    for key in [k for k in used if k in raw[""]]:
        mark(raw[""][key]["definition"])
for lang, code in (("", "en"), ("German", "de")):
    save(f"words-{code}.json", {k: [plain(v["term"]), tidy(v["definition"])] for k, v in raw[lang].items() if k in used and v["definition"]})

# ---- Bilder ----
for name in ("skills", "skills-disabled", "frame", "jewel", "mastery-effect-active", "mastery-effect-disabled"):
    shutil.copy(GGG / f"assets/{name}.webp", ART / f"{name}.webp")
jobs = []


def picture(image, size, name):
    image.resize((size, size), Image.LANCZOS).save(ART / f"{name}.webp", quality=80, method=5)


ring = Image.open(GGG / "assets/group-background.webp").convert("RGBA")
jobs.append((ring.crop((2000, 0, 4000, 2000)), 1400, "ring"))
for cls in {a["c"] for a in ascendancies}:
    sheet = Image.open(GGG / f"assets/background-{cls.lower()}.webp").convert("RGBA")
    for n, (x, y, w, h) in enumerate(frames(f"background-{cls.lower()}").values()):
        if n == 0 or any(a["art"] == f"{cls.lower()}-{n}" for a in ascendancies):
            jobs.append((sheet.crop((x, y, x + w, y + h)), 1100, f"{cls.lower()}-{n}"))
with ThreadPoolExecutor(6) as pool:
    list(pool.map(lambda job: picture(*job), jobs))
print("Bilder:", sum(f.stat().st_size for f in ART.iterdir()) // 1024, "KB in", len(list(ART.iterdir())))
print("Punkte", len(rows), "Kanten", len(edges), "ohne Bild", sum(len(r) > 7 and r[7] < 0 for r in rows), "ohne deutschen Text", len(missing))
print(*sorted(missing)[:40], sep="\n")
