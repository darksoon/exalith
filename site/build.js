import { account, call } from "./api.js";
import { gameFile, saveFile } from "./gamefile.js";
import { encode } from "./plan.js";
import { mark, reference, useTree } from "./refs.js";
import { createTree } from "./tree.js";
import { el, explainTerms, gem, gemInfo, german, line, loadGems, loadItems, magic, name, picture, plain, ready, tree as loadTree } from "./words.js";

const $ = (id) => document.getElementById(id);
const data = JSON.parse($("data").textContent);
const say = german
  ? { points: ({ points, ascendancy, sets, lost }) => [`${points} Punkte`, sets.some(Boolean) && `davon je Waffensatz ${sets.join(" und ")}`, ascendancy && `${ascendancy} Aszendenz`, lost && `${lost} gibt es im heutigen Baum nicht mehr`].filter(Boolean).join(", "), all: "Wichtige Punkte als Liste", totals: "Was der Baum zusammen bringt", level: "Stufe", quality: "Qualität", copied: "Code kopiert.", linked: "Link kopiert.", failed: "Das hat nicht geklappt. Bitte lade die Seite neu.", kept: "Gemerkt. Du findest ihn in deinem Konto.", unkept: "Nicht mehr gemerkt.", forget: "Nicht mehr merken", saved: "Datei geladen.", corrupted: "Verderbt", sanctified: "Geheiligt", mirrored: "Gespiegelt", desecrated: "Entweiht", off: "abgeschaltet", set: "Zusammenstellung", runes: "Runen", none: "Nichts eingetragen.",
      slots: { "Weapon 1": "Waffe", "Weapon 2": "Nebenhand", "Weapon 1 Swap": "Waffe, Satz 2", "Weapon 2 Swap": "Nebenhand, Satz 2", Helmet: "Helm", "Body Armour": "Rüstung", Gloves: "Handschuhe", Boots: "Stiefel", Amulet: "Amulett", Belt: "Gürtel", Ring: "Ring", Charm: "Phiole", Flask: "Fläschchen" } }
  : { points: ({ points, ascendancy, sets, lost }) => [`${points} points`, sets.some(Boolean) && `${sets.join(" and ")} of them per weapon set`, ascendancy && `${ascendancy} ascendancy`, lost && `${lost} no longer exist in today's tree`].filter(Boolean).join(", "), all: "Key points as a list", totals: "What the tree adds up to", level: "Level", quality: "quality", copied: "Code copied.", linked: "Link copied.", failed: "That didn't work. Please reload the page.", kept: "Saved. You'll find it in your account.", unkept: "No longer saved.", forget: "Remove from saved", saved: "File downloaded.", corrupted: "Corrupted", sanctified: "Sanctified", mirrored: "Mirrored", desecrated: "Desecrated", off: "disabled", set: "Set", runes: "Runes", none: "Nothing set.",
      slots: { "Weapon 1": "Weapon", "Weapon 2": "Off hand", "Weapon 1 Swap": "Weapon, set 2", "Weapon 2 Swap": "Off hand, set 2" } };
const slot = (text) => say.slots[text] ?? text.replace(/^(Ring|Charm|Flask) /, (_, kind) => `${say.slots[kind] ?? kind} `);
const status = (text) => ($("status").textContent = text);

let view;
let current = data.active.spec;
let gearAt = data.active.gear;
let skillsAt = data.active.skills;

// Phasen kommen aus Path of Building. Baum, Gemmen und Ausrüstung gehören über den Namen zusammen, sonst über die Reihenfolge.
function match(list, index, before) {
  const { title, links = [] } = data.specs[index];
  const linked = list.findIndex((part) => part.links?.some((link) => links.includes(link)));
  if (linked >= 0) return linked;
  const same = list.findIndex((part) => part.title === title);
  return same >= 0 ? same : list.length === data.specs.length ? index : before;
}

// Passt keine Phase, wählt man Gemmen und Ausrüstung selbst.
function sets() {
  for (const [id, list, at, change] of [["gems", data.skills, skillsAt, (i) => ((skillsAt = i), gems())], ["gear", data.gear, gearAt, (i) => ((gearAt = i), gear(), tree())]]) {
    document.querySelector(`[data-sets=${id}]`)?.remove();
    if (list.length < 2) continue;
    const pick = el("select", { "data-sets": id, "aria-label": say.set, onchange: (event) => change(Number(event.target.value)) }, ...list.map((part, i) => el("option", { value: i, selected: i === at }, part.title)));
    $(id).before(pick);
  }
}

function gems() {
  const { groups = [], main: first } = data.skills[skillsAt] ?? {};
  const main = groups[first ?? data.main];
  const sorted = main ? [main, ...groups.filter((group) => group !== main)] : groups;
  $("gems").replaceChildren(...(sorted.length ? sorted : [[]]).map((group) => {
    if (!group.length) return el("p", { class: "small" }, say.none);
    return el("ul", { class: "group" }, ...[...group].sort((a, b) => a.support - b.support).map((one) => {
      const info = gem(one.id, one.name);
      const detail = [one.off && say.off, one.support ? "" : `${say.level} ${one.level}`, one.quality ? `${one.quality} % ${say.quality}` : ""].filter(Boolean).join(", ");
      const label = [el("i", { class: `dot ${info?.c ?? "w"}` }), el("span", {}, info?.n ?? name(one.name)), detail && el("small", {}, detail)];
      return el("li", { class: `${one.support ? "support" : "skill"}${one.off ? " off" : ""}` }, info ? el("details", {}, el("summary", {}, ...label), el("div", { class: "gem" }, ...gemInfo(info, one.level, one.quality))) : el("div", {}, ...label));
    }));
  }));
}

const ORDER = ["Weapon", "", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring", "Belt", "Flask", "Charm"].map((start) => start || "\0");
function gear() {
  // Vom Kopf bis zu den Fläschchen, egal wie PoB sie abgelegt hat.
  const order = (where) => ORDER.findIndex((start) => where.startsWith(start)) + (where.includes("Swap") ? 1.5 : 0) + Number(/\d/.exec(where)?.[0] ?? 0) / 10;
  const slots = (data.gear[gearAt]?.slots ?? []).filter(([, at]) => data.items[at]).sort(([a], [b]) => order(a) - order(b));
  if (!slots.length) return $("gear").replaceChildren(el("p", { class: "small" }, say.none));
  $("gear").replaceChildren(...slots.map(([where, at], i) => {
    const item = data.items[at];
    const base = item.base ? name(item.base) : "";
    const title = item.rarity === "unique" ? name(item.name) : item.rarity === "rare" ? base : item.rarity === "magic" ? magic(item.name) : name(item.name);
    const lines = (list, kind) => list.length > 0 && el("ul", { class: kind }, ...translated(list).map((mod) => el("li", {}, mod)));
    return el("details", { class: `item ${item.rarity}`, open: i === 0 },
      el("summary", {}, el("small", {}, slot(where)), el("i", { class: "art" }, picture(item.name, item.base)), el("span", {}, title)),
      item.rarity === "unique" && base && el("p", { class: "base" }, base),
      lines(item.implicits, "implicits"), lines(item.mods, "mods"),
      item.runes.length > 0 && el("p", { class: "base" }, `${say.runes}: ${item.runes.map(name).join(", ")}`),
      item.quality > 0 && el("p", { class: "base" }, `${say.quality[0].toUpperCase()}${say.quality.slice(1)}: ${item.quality} %`),
      ["corrupted", "sanctified", "mirrored", "desecrated"].filter((key) => item[key]).map((key) => el("p", { class: "corrupted" }, say[key]))[0]);
  }));
}

// Zeilen übersetzen. PoB bricht lange Mods um, dann gehören zwei Zeilen zusammen.
function translated(list) {
  const out = [];
  for (let i = 0; i < list.length; i++) {
    const one = line(list[i]);
    const both = one === list[i] && i + 1 < list.length ? [`${list[i]}\n${list[i + 1]}`, `${list[i]} ${list[i + 1]}`].find((text) => line(text) !== text && line(list[i + 1]) === list[i + 1]) : undefined;
    out.push(both ? line(both) : one);
    if (both) i++;
  }
  return out;
}

function show(index, first = false) {
  current = index;
  // Beim Öffnen gilt, was in PoB eingestellt war.
  if (!first) {
    gearAt = match(data.gear, index, gearAt);
    skillsAt = match(data.skills, index, skillsAt);
  }
  sets();
  for (const button of $("phases").children) button.setAttribute("aria-pressed", String(Number(button.dataset.i) === index));
  gems();
  gear();
  tree();
}

function tree() {
  if (!view) return;
  const worn = (data.gear[gearAt]?.slots ?? []).map(([, at]) => at).filter((at) => data.items[at]);
  $("points").textContent = say.points(view.show(data.specs[current], data.items, { className: data.class, gear: worn }));
  $("plan").hidden = false;
  $("plan").href = `${german ? "" : "/en"}/planner/#${encode({ className: view.className(), spec: data.specs[current] })}`;
  const open = $("list")?.open;
  const openTotals = $("totals")?.open;
  $("list")?.remove();
  $("totals")?.remove();
  $("stage").after(el("details", { id: "list", class: "in points", open }, el("summary", {}, say.all),
    el("ul", {}, ...view.points().map((point) => el("li", {}, el("b", {}, point.title), ` ${point.lines.map(plain).join(". ")}`)))),
    el("details", { id: "totals", class: "in points", open: openTotals }, el("summary", {}, say.totals),
      el("ul", {}, ...view.totals().map(({ text, times }) => el("li", {}, plain(text), times > 1 && el("small", {}, ` ×${times}`))))));
}

$("download").addEventListener("click", () => {
  const about = { name: data.specs.length > 1 ? `${data.specs[current].title}: ${data.title}` : data.title, author: data.author, link: `${location.origin}/b/${data.id}`, description: data.about };
  saveFile(gameFile(about, data.specs[current], view.names(), data.skills[skillsAt]?.groups));
  status(say.saved);
  document.querySelector(".howto").open = true;
});
const save = $("save");
const keepLabel = save.textContent;
function marked(on) {
  save.setAttribute("aria-pressed", String(on));
  save.textContent = on ? say.forget : keepLabel;
}
save.addEventListener("click", async () => {
  if (!localStorage.getItem("exalith.account")) {
    // Nach der Anmeldung geht es hierher zurück.
    sessionStorage.setItem("exalith.back", location.pathname);
    return location.assign(`${german ? "" : "/en"}/account/`);
  }
  save.disabled = true;
  try {
    const kept = save.getAttribute("aria-pressed") === "true";
    await call(kept ? "DELETE" : "PUT", `/api/saved/${data.id}`);
    marked(!kept);
    $("status").textContent = kept ? say.unkept : say.kept;
  } catch (error) {
    $("status").textContent = error.message;
  }
  save.disabled = false;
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
  account.get().then((me) => {
    if (!me) return;
    // Auf einem anderen Gerät weiß es das Konto.
    if (me.builds.some((build) => build.id === data.id)) $("edit").hidden = false;
    marked(me.saved.some((build) => build.id === data.id));
  });
} catch {
  // Ohne Speicher gibt es den geheimen Link.
}

for (const link of document.querySelectorAll("[data-spec]")) link.addEventListener("click", () => show(Number(link.dataset.spec)));
if (data.specs.length > 1) $("phases").append(...data.specs.map((spec, i) => el("button", { type: "button", "data-i": i, onclick: () => show(i) }, spec.title)));
try {
  const [shape] = await Promise.all([loadTree(), loadGems(), ready(), loadItems()]);
  useTree(shape);
  explainTerms((en) => reference(en, (gemName) => {
    const all = (skillsAt >= 0 ? [data.skills[skillsAt], ...data.skills] : data.skills).flatMap((part) => part?.groups.flat() ?? []);
    return all.find((one) => one.name === gemName && !one.support)?.level;
  }));
  mark(document);
  view = createTree($("stage"), shape);
  $("download").disabled = false;
} catch {
  status(say.failed);
}
show(current, true);
