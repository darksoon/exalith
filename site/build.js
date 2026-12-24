import { createTree } from "./tree.js";
import { el, gemText, gemTexts, german, line, magic, name, ready, tree } from "./words.js";

const $ = (id) => document.getElementById(id);
const data = JSON.parse($("data").textContent);
const say = german
  ? { points: (n) => `${n} Punkte`, all: "Wichtige Punkte als Liste", level: "Stufe", quality: "Qualität", copied: "Code kopiert.", linked: "Link kopiert.", failed: "Das hat nicht geklappt. Bitte lade die Seite neu.", saved: "Datei geladen.", corrupted: "Verderbt", runes: "Runen", none: "Nichts eingetragen.",
      slots: { "Weapon 1": "Waffe", "Weapon 2": "Nebenhand", "Weapon 1 Swap": "Waffe, Satz 2", "Weapon 2 Swap": "Nebenhand, Satz 2", Helmet: "Helm", "Body Armour": "Rüstung", Gloves: "Handschuhe", Boots: "Stiefel", Amulet: "Amulett", Belt: "Gürtel", Ring: "Ring", Charm: "Talisman", Flask: "Fläschchen" } }
  : { points: (n) => `${n} points`, all: "Key points as a list", level: "Level", quality: "quality", copied: "Code copied.", linked: "Link copied.", failed: "That didn't work. Please reload the page.", saved: "File downloaded.", corrupted: "Corrupted", runes: "Runes", none: "Nothing set.",
      slots: { "Weapon 1": "Weapon", "Weapon 2": "Off hand", "Weapon 1 Swap": "Weapon, set 2", "Weapon 2 Swap": "Off hand, set 2" } };
const slot = (text) => say.slots[text] ?? text.replace(/^(Ring|Charm|Flask) /, (_, kind) => `${say.slots[kind] ?? kind} `);
const status = (text) => ($("status").textContent = text);

let view;
let texts = {};
let current = data.active.spec;
let gearAt = data.active.gear;
let skillsAt = data.active.skills;

// Phasen kommen aus Path of Building. Baum, Gemmen und Ausrüstung gehören über den Namen zusammen, sonst über die Reihenfolge.
function match(list, index, before) {
  const same = list.findIndex((part) => part.title === data.specs[index].title);
  return same >= 0 ? same : list.length === data.specs.length ? index : before;
}

function gems() {
  const groups = data.skills[skillsAt]?.groups ?? [];
  const main = groups[data.main];
  const sorted = main ? [main, ...groups.filter((group) => group !== main)] : groups;
  $("gems").replaceChildren(...(sorted.length ? sorted : [[]]).map((group) => {
    if (!group.length) return el("p", { class: "small" }, say.none);
    return el("ul", { class: "group" }, ...[...group].sort((a, b) => a.support - b.support).map((gem) => {
      const detail = [gem.support ? "" : `${say.level} ${gem.level}`, gem.quality ? `${gem.quality} % ${say.quality}` : ""].filter(Boolean).join(", ");
      const label = [el("span", {}, name(gem.name)), detail && el("small", {}, detail)];
      const about = texts[gem.name];
      return el("li", { class: gem.support ? "support" : "skill" }, about ? el("details", {}, el("summary", {}, ...label), el("p", {}, gemText(about))) : el("div", {}, ...label));
    }));
  }));
}

function gear() {
  const slots = (data.gear[gearAt]?.slots ?? []).filter(([, at]) => data.items[at]);
  if (!slots.length) return $("gear").replaceChildren(el("p", { class: "small" }, say.none));
  $("gear").replaceChildren(...slots.map(([where, at], i) => {
    const item = data.items[at];
    const base = item.base ? name(item.base) : "";
    const title = item.rarity === "unique" ? name(item.name) : item.rarity === "rare" ? base : item.rarity === "magic" ? magic(item.name) : name(item.name);
    const lines = (list, kind) => list.length > 0 && el("ul", { class: kind }, ...list.map((mod) => el("li", {}, line(mod))));
    return el("details", { class: `item ${item.rarity}`, open: i === 0 },
      el("summary", {}, el("small", {}, slot(where)), el("span", {}, title)),
      item.rarity === "unique" && base && el("p", { class: "base" }, base),
      lines(item.implicits, "implicits"), lines(item.mods, "mods"),
      item.runes.length > 0 && el("p", { class: "base" }, `${say.runes}: ${item.runes.map(name).join(", ")}`),
      item.corrupted && el("p", { class: "corrupted" }, say.corrupted));
  }));
}

function show(index) {
  current = index;
  gearAt = match(data.gear, index, gearAt);
  skillsAt = match(data.skills, index, skillsAt);
  for (const button of $("phases").children) button.setAttribute("aria-pressed", String(Number(button.dataset.i) === index));
  gems();
  gear();
  if (!view) return;
  $("points").textContent = say.points(view.show(data.specs[index], data.items));
  const open = $("list")?.open;
  $("list")?.remove();
  $("stage").after(el("details", { id: "list", class: "in points", open }, el("summary", {}, say.all),
    el("ul", {}, ...view.points().map((point) => el("li", {}, el("b", {}, point.title), ` ${point.lines.join(". ")}`)))));
}

// GGGs eigenes Format: Punkte und Gemmen der gezeigten Phase.
function gameFile() {
  const spec = data.specs[current];
  const names = view.names();
  const set = (id) => (spec.sets[0].includes(id) === spec.sets[1].includes(id) ? undefined : spec.sets[0].includes(id) ? 1 : 2);
  return {
    name: data.title, author: data.author || undefined, link: `${location.origin}/b/${data.id}`, description: data.about || undefined, ascendancy: spec.ascendancy || undefined,
    passives: [...names].map(([id, text]) => ({ id: text, weapon_set: set(id) })),
    skills: (data.skills[skillsAt]?.groups ?? []).flatMap((group) => {
      const support = group.filter((gem) => gem.support && gem.id).map((gem) => ({ id: gem.id }));
      return group.filter((gem) => !gem.support && gem.id).map((gem) => ({ id: gem.id, support_skills: support.length ? support : undefined }));
    }),
  };
}

$("download").addEventListener("click", () => {
  const url = URL.createObjectURL(new Blob([JSON.stringify(gameFile(), null, 2)], { type: "application/json" }));
  const file = `${data.title.replace(/[^\p{L}\p{N} -]+/gu, "").trim().slice(0, 60) || "build"}.build`;
  el("a", { href: url, download: file }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
  status(say.saved);
  document.querySelector(".howto").open = true;
});
$("copy").addEventListener("click", async () => {
  try {
    const code = fetch(`/b/${data.id}/pob`).then((answer) => (answer.ok ? answer.text() : Promise.reject(new Error(answer.status))));
    await navigator.clipboard.writeText(await code);
    status(say.copied);
  } catch {
    status(say.failed);
  }
});
$("link").addEventListener("click", () => navigator.clipboard.writeText(`${location.origin}/b/${data.id}`).then(() => status(say.linked), () => status(say.failed)));
try {
  const keys = JSON.parse(localStorage.getItem("exalith.keys") ?? "{}");
  if (keys[data.id]) $("edit").hidden = false;
} catch {
  // Ohne Speicher gibt es den geheimen Link.
}

if (data.specs.length > 1) $("phases").append(...data.specs.map((spec, i) => el("button", { type: "button", "data-i": i, onclick: () => show(i) }, spec.title)));
try {
  const [shape, about] = await Promise.all([tree(), gemTexts(), ready()]);
  texts = about;
  view = createTree($("stage"), shape);
  $("download").disabled = false;
} catch {
  status(say.failed);
}
show(current);
