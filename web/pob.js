// Path-of-Building-Code lesen: entpacken, prüfen, private Teile weglassen und als schlichte Daten zurückgeben.

export class BadBuild extends Error {}

const MAX_CODE = 200_000;
const MAX_XML = 2_000_000;
// Was die Seite anzeigt. Echte Builds mit vielen Phasen liegen weit darunter.
const MAX_DATA = 600_000;
// Nur diese Abschnitte bleiben. Import (Konto, Charakter), Notizen und Gruppe fallen weg.
const KEEP = new Set(["Build", "Tree", "Skills", "Items", "Config"]);
export const STATS = [
  "CombinedDPS", "TotalDPS", "FullDPS", "TotalDotDPS", "AverageHit", "Speed", "CritChance", "CritMultiplier",
  "Life", "EnergyShield", "Mana", "Spirit", "Armour", "Evasion", "TotalEHP",
  "FireResist", "ColdResist", "LightningResist", "ChaosResist",
  "PhysicalMaximumHitTaken", "FireMaximumHitTaken", "ColdMaximumHitTaken", "LightningMaximumHitTaken", "ChaosMaximumHitTaken",
  "EffectiveMovementSpeedMod", "Str", "Dex", "Int",
];

async function pump(bytes, stream, limit) {
  const reader = new Blob([bytes]).stream().pipeThrough(stream).getReader();
  const parts = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > limit) {
      await reader.cancel();
      throw new BadBuild("big");
    }
    parts.push(value);
  }
  const all = new Uint8Array(size);
  let at = 0;
  for (const part of parts) {
    all.set(part, at);
    at += part.length;
  }
  return all;
}

export async function unpack(code) {
  const text = String(code).replace(/\s+/g, "");
  if (text.length > MAX_CODE) throw new BadBuild("big");
  if (!/^[A-Za-z0-9+/_-]{40,}={0,2}$/.test(text)) throw new BadBuild("code");
  let bytes;
  try {
    bytes = Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/").replace(/=+$/, "")), (c) => c.charCodeAt(0));
    bytes = await pump(bytes, new DecompressionStream("deflate"), MAX_XML);
  } catch (error) {
    throw error instanceof BadBuild ? error : new BadBuild("code");
  }
  return new TextDecoder().decode(bytes);
}

export async function pack(xml) {
  const bytes = await pump(new TextEncoder().encode(xml), new CompressionStream("deflate"), MAX_XML);
  let text = "";
  for (let i = 0; i < bytes.length; i += 8192) text += String.fromCharCode(...bytes.subarray(i, i + 8192));
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_");
}

const NAMED = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'" };
const unescape = (text) =>
  text.replace(/&(?:#x([0-9a-f]{1,6})|#(\d{1,7})|(amp|lt|gt|quot|apos));/gi, (all, hex, dec, name) => {
    if (name) return NAMED[name.toLowerCase()];
    const point = hex ? parseInt(hex, 16) : Number(dec);
    return point > 0 && point <= 0x10ffff ? String.fromCodePoint(point) : "";
  });
const escape = (text) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const escapeValue = (text) =>
  escape(text).replace(/"/g, "&quot;").replace(/\n/g, "&#10;").replace(/\r/g, "&#13;").replace(/\t/g, "&#9;");

// Kleiner XML-Leser: Elemente, Attribute, Text. Keine DTD, keine Entitäten außer den fünf eingebauten.
export function parse(xml) {
  if (/<!(?!--)/.test(xml)) throw new BadBuild("code");
  const root = { tag: "", attrs: {}, kids: [] };
  const stack = [root];
  // Klebt an der Stelle: kein Suchen nach vorn, damit auch gebaute Eingaben nur einmal durchlaufen werden.
  const token = /<\/([\w:.-]+)\s*>|<([\w:.-]+)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/y;
  let at = 0;
  let count = 0;
  while (at < xml.length) {
    const top = stack[stack.length - 1];
    const open = xml.indexOf("<", at);
    const text = xml.slice(at, open < 0 ? xml.length : open);
    if (text.trim()) top.kids.push(unescape(text));
    if (open < 0) break;
    const end = xml.startsWith("<!--", open) ? "-->" : xml.startsWith("<?", open) ? "?>" : "";
    if (end) {
      const close = xml.indexOf(end, open + (end === "-->" ? 4 : 2));
      if (close < 0) throw new BadBuild("code");
      at = close + end.length;
      continue;
    }
    token.lastIndex = open;
    const match = token.exec(xml);
    if (!match) throw new BadBuild("code");
    at = token.lastIndex;
    if (match[1]) {
      if (stack.length < 2 || top.tag !== match[1]) throw new BadBuild("code");
      stack.pop();
    } else {
      if (++count > 20_000 || stack.length > 24) throw new BadBuild("big");
      const attrs = Object.create(null);
      for (const [, name, a, b] of match[3].matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) attrs[name] = unescape(a ?? b);
      const node = { tag: match[2], attrs, kids: [] };
      top.kids.push(node);
      if (!match[4]) stack.push(node);
    }
  }
  if (stack.length !== 1) throw new BadBuild("code");
  const top = root.kids.find((kid) => kid.tag);
  if (!top) throw new BadBuild("code");
  return top;
}

// Notizen gibt es in PoB auch an Punkten, Plätzen und Gemmen. Sie gehen niemanden etwas an.
const isNote = (name) => /note/i.test(name);
function write(node) {
  if (typeof node === "string") return escape(node);
  if (isNote(node.tag)) return "";
  const attrs = Object.entries(node.attrs).filter(([name]) => !isNote(name)).map(([name, value]) => ` ${name}="${escapeValue(value)}"`).join("");
  return node.kids.length ? `<${node.tag}${attrs}>${node.kids.map(write).join("")}</${node.tag}>` : `<${node.tag}${attrs}/>`;
}

const kids = (node, tag) => (node ? node.kids.filter((kid) => kid.tag === tag) : []);
const kid = (node, tag) => kids(node, tag)[0];
const cut = (text, length) => String(text ?? "").replace(/\^x[0-9a-f]{6}|\^\d/gi, "").replace(/[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069]+/g, " ").trim().slice(0, length);
const whole = (text, min, max) => {
  const value = Math.trunc(Number(text));
  return Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : min;
};
// PoB verbindet Phasen über "{1}" oder "{1,2}" im Titel.
const heading = (text, index) => {
  const links = /\{([\w,]{1,40})\}/.exec(text ?? "");
  const title = cut(String(text ?? "").replace(links?.[0] ?? "", ""), 50) || `${index + 1}`;
  return links ? { title, links: links[1].split(",").filter(Boolean) } : { title };
};
const ids = (text) => [...new Set(String(text ?? "").split(",").map(Number).filter((id) => Number.isInteger(id) && id > 0 && id < 1e6))].slice(0, 500);

// Reichweite von Juwelen im Baum, schon mit PoBs Faktor 0,84.
const RADII = { Small: 840, Medium: 966, Large: 1092, "Very Large": 1260 };
const RARITIES = { NORMAL: "normal", MAGIC: "magic", RARE: "rare", UNIQUE: "unique", RELIC: "unique" };

// "(100-120)% …" mit {range:0.5} wird zu "110% …".
function roll(line, range) {
  return line.replace(/\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)/g, (all, low, high) => {
    const digits = Math.max(low.split(".")[1]?.length ?? 0, high.split(".")[1]?.length ?? 0);
    return String(Number((Number(low) + range * (Number(high) - Number(low))).toFixed(Math.min(digits, 9))));
  });
}

export function item(text) {
  const lines = text.split("\n").map((line) => line.trim()).filter(Boolean);
  const rarity = RARITIES[/^Rarity: (\w+)/i.exec(lines[0] ?? "")?.[1]?.toUpperCase()];
  if (!rarity) return null;
  const two = rarity === "rare" || rarity === "unique";
  const out = { rarity, name: cut(lines[1], 80), base: two ? cut(lines[2], 80) : "", implicits: [], mods: [], runes: [] };
  // Uniques mit Varianten: PoB schreibt alle Zeilen und merkt sich die Auswahl.
  const chosen = { variant: new Set(), base: "", version: "", group: {} };
  for (const line of lines) {
    const [, key, value] = /^Selected ([\w ]+): (.+)$/.exec(line) ?? [];
    if (!key) continue;
    if (key === "Version") chosen.version = value;
    else if (key === "Base Variant") chosen.base = value;
    else if (key === "Variant Group") {
      const [, group, pick] = /^(\d+)\s*=\s*(\d+)$/.exec(value) ?? [];
      if (group) chosen.group[group] = pick;
    } else if (/^(Alt )?Variant( Two| Three| Four| Five)?$/.test(key)) chosen.variant.add(value);
  }
  const applies = (tags) => {
    const list = (name) => new RegExp(`\\{${name}:([\\d,]+)\\}`).exec(tags)?.[1].split(",");
    const [variant, base, version, group] = [list("variant"), list("base"), list("version"), list("group")];
    if (/\{disabled\}/.test(tags) || (version && chosen.version && !version.includes(chosen.version)) || (base && chosen.base && !base.includes(chosen.base))) return false;
    if (group) return Boolean(variant) && group.some((id) => variant.includes(chosen.group[id]));
    return !variant || !chosen.variant.size || variant.some((id) => chosen.variant.has(id));
  };
  // Fremde Exporte lassen die Zeile manchmal weg. Dann ist alles ohne "Schlüssel:" ein Mod.
  let implicits = lines.some((line) => line.startsWith("Implicits:")) ? -1 : 0;
  for (const line of lines.slice(two ? 3 : 2)) {
    const [, key, value] = /^([A-Z][\w ]*): ?(.*)$/.exec(line) ?? [];
    if (implicits < 0 || (key && /^(Rune|Quality|Item Level|Radius|Sockets|LevelReq|Unique ID|Selected .*|Limited to)$/.test(key))) {
      if (key === "Implicits") implicits = whole(value, 0, 20);
      else if (key === "Rune" && value !== "None") out.runes.push(cut(value, 60));
      else if (key === "Quality") out.quality = whole(value, 0, 100);
      else if (key === "Item Level") out.level = whole(value, 0, 100);
      else if (key === "Radius") out.radius = RADII[/^(Very Large|Large|Medium|Small)/.exec(value)?.[1]];
      continue;
    }
    const tags = /^(?:\{[^}]*\})*/.exec(line)[0];
    const mod = line.slice(tags.length);
    const target = implicits > 0 ? out.implicits : out.mods;
    if (implicits > 0) implicits -= 1;
    if (!applies(tags) || mod === "--------" || /^\([a-z]/i.test(mod)) continue;
    if (mod === "Corrupted" || mod === "Twice Corrupted") out.corrupted = true;
    else if (mod === "Mirrored" || mod === "Sanctified") out[mod.toLowerCase()] = true;
    else if (/^Desecrated (Prefix|Suffix)$/.test(mod)) out.desecrated = true;
    else if (mod && target.length < 24) target.push(cut(roll(mod, Number(/\{range:([\d.]+)\}/.exec(tags)?.[1] ?? 0.5)), 200));
  }
  out.runes = out.runes.slice(0, 6);
  return out;
}

export async function read(code) {
  const root = parse(await unpack(code));
  if (root?.tag !== "PathOfBuilding2") throw new BadBuild(root?.tag === "PathOfBuilding" ? "poe1" : "code");
  const build = kid(root, "Build");
  const tree = kid(root, "Tree");
  if (!build || !tree) throw new BadBuild("code");

  const stats = {};
  for (const { attrs } of kids(build, "PlayerStat")) {
    const value = Number(attrs.value);
    if (STATS.includes(attrs.stat) && Number.isFinite(value)) stats[attrs.stat] = Math.round(value * 100) / 100;
  }

  const items = kid(root, "Items");
  const known = new Map();
  for (const node of kids(items, "Item").slice(0, 300)) {
    const parsed = item(node.kids.filter((part) => typeof part === "string").join("\n"));
    if (parsed) known.set(node.attrs.id, parsed);
  }
  const used = new Map();
  const list = [];
  const place = (id) => {
    if (!known.has(id)) return -1;
    if (!used.has(id)) used.set(id, list.push(known.get(id)) - 1);
    return used.get(id);
  };

  const specs = kids(tree, "Spec").slice(0, 20).map((spec, index) => ({
    ...heading(spec.attrs.title, index),
    version: cut(spec.attrs.treeVersion, 12),
    ascendancy: /^\w{1,24}$/.test(spec.attrs.ascendancyInternalId ?? "") ? spec.attrs.ascendancyInternalId : "",
    nodes: ids(spec.attrs.nodes),
    sets: [ids(kid(spec, "WeaponSet1")?.attrs.nodes), ids(kid(spec, "WeaponSet2")?.attrs.nodes)],
    choices: kids(kid(spec, "Overrides"), "VariantOverride").map(({ attrs }) => [whole(attrs.nodeId, 0, 1e6), whole(attrs.effectId, 0, 1e6)]).slice(0, 20),
    attributes: ["strNodes", "dexNodes", "intNodes"].map((name) => ids(kid(kid(spec, "Overrides"), "AttributeOverride")?.attrs[name])),
    jewels: kids(kid(spec, "Sockets"), "Socket").map(({ attrs }) => [whole(attrs.nodeId, 0, 1e6), place(attrs.itemId)]).filter(([, at]) => at >= 0).slice(0, 40),
  }));
  const gear = kids(items, "ItemSet").slice(0, 20).map((set, index) => ({
    ...heading(set.attrs.title, index),
    slots: kids(set, "Slot").map(({ attrs }) => [cut(attrs.name, 40), place(attrs.itemId)]).filter(([, at]) => at >= 0).slice(0, 40),
  }));
  const groups = (list) => list.map((group) => {
    const off = group.attrs.enabled === "false";
    return kids(group, "Gem").filter((gem) => gem.attrs.nameSpec).slice(0, 12).map(({ attrs }) => ({
      name: cut(attrs.nameSpec, 60),
      id: /^Metadata\/Items\/Gems?\/\w{1,80}$/.test(attrs.gemId ?? "") ? attrs.gemId : "",
      level: whole(attrs.level, 1, 40),
      quality: whole(attrs.quality, 0, 40),
      support: /Support/.test(attrs.skillId ?? "") || /SupportGem/.test(attrs.gemId ?? ""),
      ...((off || attrs.enabled === "false") && { off: true }),
    }));
  });
  const skills = kid(root, "Skills");
  // PoB zählt die Hauptfertigkeit über alle Gruppen, auch leere und abgeschaltete.
  const mainGroup = Math.max(0, whole(build.attrs.mainSocketGroup, 1, 200) - 1);
  const skillSet = (node, index) => {
    const list = groups(kids(node, "Skill").filter((group) => group.attrs.removed !== "true").slice(0, 60));
    const main = list[mainGroup]?.length ? list[mainGroup] : list.find((gems) => gems.some((gem) => !gem.support && !gem.off));
    const shown = list.filter((gems) => gems.length);
    return { ...heading(node.attrs.title, index), groups: shown, main: Math.max(0, shown.indexOf(main)) };
  };
  const setNodes = kids(skills, "SkillSet").slice(0, 20);
  // Ganz alte Codes haben die Gruppen direkt unter <Skills>.
  const sets = setNodes.length ? setNodes.map(skillSet) : kids(skills, "Skill").length ? [skillSet({ attrs: {}, kids: skills.kids }, 0)] : [];

  const active = (node, name, tag) => Math.max(0, kids(node, tag).findIndex((part, index) => (part.attrs.id ?? String(index + 1)) === node?.attrs[name]));
  if (!specs.some((spec) => spec.nodes.length)) throw new BadBuild("empty");
  root.kids = root.kids.filter((part) => KEEP.has(part.tag));
  const made = {
    pob: await pack(`<?xml version="1.0" encoding="UTF-8"?>\n${write(root)}`),
    data: {
      class: cut(build.attrs.className, 30),
      ascendancy: build.attrs.ascendClassName === "None" ? "" : cut(build.attrs.ascendClassName, 40),
      level: whole(build.attrs.level, 1, 100),
      stats,
      specs,
      gear,
      skills: sets,
      items: list,
      active: {
        spec: Math.min(specs.length - 1, whole(tree.attrs.activeSpec, 1, 20) - 1),
        gear: Math.max(0, Math.min(gear.length - 1, active(items, "activeItemSet", "ItemSet"))),
        skills: Math.max(0, Math.min(sets.length - 1, active(skills, "activeSkillSet", "SkillSet"))),
      },
    },
  };
  if (JSON.stringify(made.data).length > MAX_DATA || made.pob.length > MAX_CODE) throw new BadBuild("big");
  return made;
}
