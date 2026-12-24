// Path-of-Building-Code lesen: entpacken, prüfen, private Teile weglassen und als schlichte Daten zurückgeben.

export class BadBuild extends Error {}

const MAX_CODE = 200_000;
const MAX_XML = 2_000_000;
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
  const token = /<!--[\s\S]*?-->|<\?[\s\S]*?\?>|<\/([\w:.-]+)\s*>|<([\w:.-]+)((?:\s+[\w:.-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/g;
  let last = 0;
  let count = 0;
  for (let match; (match = token.exec(xml)); ) {
    const top = stack[stack.length - 1];
    if (match.index > last) {
      const text = xml.slice(last, match.index);
      if (text.includes("<")) throw new BadBuild("code");
      if (text.trim()) top.kids.push(unescape(text));
    }
    last = token.lastIndex;
    if (match[1]) {
      if (stack.length < 2 || top.tag !== match[1]) throw new BadBuild("code");
      stack.pop();
    } else if (match[2]) {
      if (++count > 20_000 || stack.length > 24) throw new BadBuild("big");
      const attrs = Object.create(null);
      for (const [, name, a, b] of match[3].matchAll(/([\w:.-]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g)) attrs[name] = unescape(a ?? b);
      const node = { tag: match[2], attrs, kids: [] };
      top.kids.push(node);
      if (!match[4]) stack.push(node);
    }
  }
  if (stack.length !== 1) throw new BadBuild("code");
  return root.kids.find((kid) => kid.tag);
}

function write(node) {
  if (typeof node === "string") return escape(node);
  const attrs = Object.entries(node.attrs).map(([name, value]) => ` ${name}="${escapeValue(value)}"`).join("");
  return node.kids.length ? `<${node.tag}${attrs}>${node.kids.map(write).join("")}</${node.tag}>` : `<${node.tag}${attrs}/>`;
}

const kids = (node, tag) => (node ? node.kids.filter((kid) => kid.tag === tag) : []);
const kid = (node, tag) => kids(node, tag)[0];
const cut = (text, length) => String(text ?? "").replace(/\^x[0-9a-f]{6}|\^\d/gi, "").replace(/[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069]+/g, " ").trim().slice(0, length);
const whole = (text, min, max) => {
  const value = Math.trunc(Number(text));
  return Number.isFinite(value) ? Math.min(max, Math.max(min, value)) : min;
};
const ids = (text) => [...new Set(String(text ?? "").split(",").map(Number).filter((id) => Number.isInteger(id) && id > 0 && id < 1e6))].slice(0, 500);

const RARITIES = { NORMAL: "normal", MAGIC: "magic", RARE: "rare", UNIQUE: "unique", RELIC: "unique" };

// "(100-120)% …" mit {range:0.5} wird zu "110% …".
function roll(line, range) {
  return line.replace(/\((-?\d+(?:\.\d+)?)-(-?\d+(?:\.\d+)?)\)/g, (all, low, high) => {
    const digits = Math.max(low.split(".")[1]?.length ?? 0, high.split(".")[1]?.length ?? 0);
    return String(Number((Number(low) + range * (Number(high) - Number(low))).toFixed(digits)));
  });
}

export function item(text) {
  const lines = text.split("\n").map((line) => line.trim()).filter(Boolean);
  const rarity = RARITIES[/^Rarity: (\w+)/i.exec(lines[0] ?? "")?.[1]?.toUpperCase()];
  if (!rarity) return null;
  const two = rarity === "rare" || rarity === "unique";
  const out = { rarity, name: cut(lines[1], 80), base: two ? cut(lines[2], 80) : "", implicits: [], mods: [], runes: [] };
  const variant = /^Selected Variant: (\d+)/m.exec(text.replace(/^[ \t]+/gm, ""))?.[1];
  let implicits = -1;
  for (const line of lines.slice(two ? 3 : 2)) {
    if (implicits < 0) {
      const [, key, value] = /^([A-Z][\w ]*): ?(.*)$/.exec(line) ?? [];
      if (key === "Implicits") implicits = whole(value, 0, 20);
      else if (key === "Rune" && value !== "None") out.runes.push(cut(value, 60));
      else if (key === "Quality") out.quality = whole(value, 0, 100);
      else if (key === "Item Level") out.level = whole(value, 0, 100);
      continue;
    }
    const tags = /^(?:\{[^}]*\})*/.exec(line)[0];
    const mod = line.slice(tags.length);
    const target = implicits > 0 ? out.implicits : out.mods;
    if (implicits > 0) implicits -= 1;
    const only = /\{variant:([\d,]+)\}/.exec(tags)?.[1];
    if (only && variant && !only.split(",").includes(variant)) continue;
    if (mod === "Corrupted" || mod === "Mirrored") out[mod.toLowerCase()] = true;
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
    title: cut(spec.attrs.title, 50) || `${index + 1}`,
    version: cut(spec.attrs.treeVersion, 12),
    ascendancy: /^\w{1,24}$/.test(spec.attrs.ascendancyInternalId ?? "") ? spec.attrs.ascendancyInternalId : "",
    nodes: ids(spec.attrs.nodes),
    sets: [ids(kid(spec, "WeaponSet1")?.attrs.nodes), ids(kid(spec, "WeaponSet2")?.attrs.nodes)],
    attributes: ["strNodes", "dexNodes", "intNodes"].map((name) => ids(kid(kid(spec, "Overrides"), "AttributeOverride")?.attrs[name])),
    jewels: kids(kid(spec, "Sockets"), "Socket").map(({ attrs }) => [whole(attrs.nodeId, 0, 1e6), place(attrs.itemId)]).filter(([, at]) => at >= 0).slice(0, 40),
  }));
  const gear = kids(items, "ItemSet").slice(0, 20).map((set, index) => ({
    title: cut(set.attrs.title, 50) || `${index + 1}`,
    slots: kids(set, "Slot").map(({ attrs }) => [cut(attrs.name, 40), place(attrs.itemId)]).filter(([, at]) => at >= 0).slice(0, 40),
  }));
  const groups = (node) => kids(node, "Skill").filter((group) => group.attrs.enabled !== "false").slice(0, 40).map((group) =>
    kids(group, "Gem").filter((gem) => gem.attrs.enabled !== "false" && gem.attrs.nameSpec).slice(0, 12).map(({ attrs }) => ({
      name: cut(attrs.nameSpec, 60),
      id: /^Metadata\/Items\/Gems?\/\w{1,80}$/.test(attrs.gemId ?? "") ? attrs.gemId : "",
      level: whole(attrs.level, 1, 40),
      quality: whole(attrs.quality, 0, 40),
      support: /Support/.test(attrs.skillId ?? "") || /SupportGem/.test(attrs.gemId ?? ""),
    }))).filter((gems) => gems.length);
  const skills = kid(root, "Skills");
  const sets = kids(skills, "SkillSet").slice(0, 20).map((set, index) => ({ title: cut(set.attrs.title, 50) || `${index + 1}`, groups: groups(set) }));

  const active = (node, name, tag) => Math.max(0, kids(node, tag).findIndex((part, index) => (part.attrs.id ?? String(index + 1)) === node?.attrs[name]));
  if (!specs.some((spec) => spec.nodes.length)) throw new BadBuild("empty");
  root.kids = root.kids.filter((part) => KEEP.has(part.tag));
  return {
    pob: await pack(`<?xml version="1.0" encoding="UTF-8"?>\n${write(root)}`),
    data: {
      class: cut(build.attrs.className, 30),
      ascendancy: build.attrs.ascendClassName === "None" ? "" : cut(build.attrs.ascendClassName, 40),
      level: whole(build.attrs.level, 1, 100),
      main: Math.max(0, whole(build.attrs.mainSocketGroup, 1, 40) - 1),
      stats,
      specs,
      gear,
      skills: sets,
      items: list,
      active: {
        spec: Math.min(specs.length - 1, whole(tree.attrs.activeSpec, 1, 20) - 1),
        gear: active(items, "activeItemSet", "ItemSet"),
        skills: active(skills, "activeSkillSet", "SkillSet"),
      },
    },
  };
}
