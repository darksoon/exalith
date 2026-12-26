// Planer: Punkte setzen, Werte sehen, teilen.
import { gameFile, saveFile } from "./gamefile.js";
import { LIMITS, Plan, decode, encode, pobCode } from "./plan.js";
import { createTree } from "./tree.js";
import { el, german, name, plain, ready, tree as loadTree } from "./words.js";

const $ = (id) => document.getElementById(id);
const base = german ? "" : "/en";
const say = german
  ? { either: ["Stärke", "Geschick", "Intelligenz"], offline: "Der Baum ließ sich nicht laden. Bitte lade die Seite neu.", take: "Punkt setzen", remove: "Punkt entfernen", none: "Keine Aszendenz", points: "Punkte", ascendancy: "Aszendenz", sets: "Waffensätze", empty: "Klick einen Punkt an. Der Planer nimmt den kürzesten Weg dorthin.", linked: "Link kopiert.", copied: "Code kopiert.", failed: "Das hat nicht geklappt. Bitte versuch es noch einmal.", broken: "Dieser Link ist unvollständig. Du startest mit einem leeren Baum.", saved: "Datei geladen.", title: "Mein Plan", clear: "Alle Punkte entfernen?", way: (n) => (n === 1 ? "1 Punkt" : `${n} Punkte`), free: "kostet keinen Punkt", short: { way: "Von hier aus nicht erreichbar", points: "Dafür reichen deine Punkte nicht.", sets: "Dafür reichen die Punkte dieses Waffensatzes nicht.", ascendancy: "Dafür reichen deine Aszendenzpunkte nicht." }, keep: "Dieser Punkt schenkt dir weitere. Nimm erst andere weg.", much: (n) => `${n === 1 ? "1 Punkt" : `${n} Punkte`} zu viel. So viele bekommt keine Figur, nimm welche weg.` }
  : { either: ["Strength", "Dexterity", "Intelligence"], offline: "The tree could not be loaded. Please reload the page.", take: "Take this point", remove: "Remove this point", none: "No ascendancy", points: "Points", ascendancy: "Ascendancy", sets: "Weapon sets", empty: "Click a point. The planner takes the shortest way there.", linked: "Link copied.", copied: "Code copied.", failed: "That didn't work. Please try again.", broken: "This link is incomplete. You're starting with an empty tree.", saved: "File downloaded.", title: "My plan", clear: "Remove all points?", way: (n) => (n === 1 ? "1 point" : `${n} points`), free: "costs no point", short: { way: "Can't be reached from here", points: "You don't have enough points for this.", sets: "This weapon set doesn't have enough points for this.", ascendancy: "You don't have enough ascendancy points for this." }, keep: "This point grants you others. Remove some of those first.", much: (n) => `${n === 1 ? "1 point" : `${n} points`} too many. No character gets that many, so remove some.` };
const status = (text = "") => ($("status").textContent = text);

const [data] = await Promise.all([loadTree(), ready()]).catch((error) => {
  status(say.offline);
  throw error;
});
const plan = new Plan(data);
const view = createTree($("stage"), data, { pick, act, wheel: true, preview: (i) => (blocked(i) ? null : plan.path(i, set())), note });
const back = [];
const forth = [];
const now = () => ({ className: plan.className, spec: plan.spec() });
let last = "";
const set = () => Number(document.querySelector("[name=set]:checked").value);

// Warum sich ein freier Punkt nicht setzen lässt, sonst "".
function blocked(i) {
  return plan.taken.has(i) || !plan.open(i) ? "" : plan.check(i, set());
}

function note(i, way) {
  if (!way) return say.short[blocked(i)] ?? "";
  const cost = plan.cost(way);
  return cost ? say.way(cost) : say.free;
}

function drop(i) {
  if (plan.remove(i)) return view.card(i, el("p", { class: "cost" }, say.keep));
  view.card();
  show();
}

function pick(i) {
  if (plan.taken.has(i)) {
    // Punkte mit Auswahl erst zeigen, alle anderen gleich wegnehmen.
    if (options(i).length) return view.card(i, chooser(i)), true;
    drop(i);
    return true;
  }
  if (!plan.open(i)) return false;
  const short = plan.add(i, set(), Number($("attribute").value));
  if (short) return view.card(i, el("p", { class: "cost" }, say.short[short])), true;
  view.card();
  show();
  if (plan.variants(i).length) view.card(i, chooser(i));
  return true;
}

// Dasselbe wie ein Klick auf den Punkt, als Knopf in der Karte: für Tastatur und Vorleser.
function act(i) {
  if (plan.taken.has(i)) return options(i).length ? chooser(i) : el("button", { type: "button", class: "quiet", onclick: () => drop(i) }, say.remove);
  if (!plan.open(i)) return null;
  const short = blocked(i);
  if (short) return el("p", { class: "cost" }, say.short[short]);
  return el("button", { type: "button", class: "quiet", onclick: () => pick(i) }, `${say.take} (${note(i, plan.path(i, set()))})`);
}

function options(i) {
  if (plan.attributes.has(i)) return say.either.map((text, value) => ({ text, on: plan.attributes.get(i) === value, set: () => plan.attributes.set(i, value) }));
  return plan.variants(i).map((effect) => {
    const [title, lines] = data.texts[data.choices[effect][0]];
    return { text: title, more: lines.map(plain).join("\n"), on: plan.choices.get(i) === effect, set: () => plan.choices.set(i, effect) };
  });
}

function chooser(i) {
  return el("div", { class: "choose" }, ...options(i).map((one) => el("button", {
    type: "button", "aria-pressed": String(one.on),
    onclick: () => {
      one.set();
      show();
      view.card(i, chooser(i));
    },
  }, one.text, one.more && el("small", {}, one.more))), el("button", { type: "button", class: "plainlink", onclick: () => drop(i) }, say.remove));
}

function show({ keep = true, remember = true } = {}) {
  const link = encode(now());
  if (remember && last && link !== last) {
    back.push(last);
    if (back.length > 200) back.shift();
    forth.length = 0;
  }
  last = link;
  history.replaceState(null, "", `#${link}`);
  $("undo").disabled = !back.length;
  $("redo").disabled = !forth.length;
  view.show(plan.spec(), [], { className: plan.className, keep });
  $("class").value = plan.className;
  const own = data.ascendancies.filter((one) => one.c === plan.className);
  $("ascendancy").replaceChildren(el("option", { value: "" }, say.none), ...own.map((one) => el("option", { value: one.id }, name(one.n))));
  $("ascendancy").value = plan.ascendancy;

  const sum = plan.count();
  const line = (label, value, most) => el("div", { class: value > most ? "over" : "" }, el("dt", {}, label), el("dd", {}, String(value), el("small", {}, ` / ${most}`)));
  $("count").replaceChildren(line(say.points, sum.points, sum.limit), line(say.ascendancy, sum.ascendancy, LIMITS.ascendancy), ...(sum.sets.some(Boolean) ? sum.sets.map((n, i) => line(`${say.sets.replace(/s(ä)tze$/, "satz").replace(/sets$/, "set")} ${i + 1}`, n, sum.setLimit)) : []));
  // Kommt nur noch bei fremden Links oder nach einem Wechsel der Aszendenz vor.
  const much = Math.max(sum.over.points, sum.over.sets) + sum.over.ascendancy;
  $("much").hidden = !much;
  $("much").textContent = much ? say.much(much) : "";
  const totals = view.totals();
  $("sum").replaceChildren(...(totals.length ? totals.map(({ text, times }) => el("li", {}, plain(text), times > 1 && el("small", {}, ` ×${times}`))) : [el("li", { class: "small" }, say.empty)]));
  const keys = view.points();
  $("keys").replaceChildren(...keys.map((point) => el("li", {}, el("b", {}, point.title), el("span", {}, point.lines.map(plain).join("\n")))));
  $("keybox").hidden = !keys.length;
}

function travel(from, to) {
  if (!from.length) return;
  to.push(last);
  plan.load(decode(from.pop()));
  view.card();
  show({ remember: false });
}
$("undo").addEventListener("click", () => travel(back, forth));
$("redo").addEventListener("click", () => travel(forth, back));
addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.target.matches("input, textarea")) return;
  const act = event.key === "z" && !event.shiftKey ? [back, forth] : event.key === "y" || event.key.toLowerCase() === "z" ? [forth, back] : null;
  if (!act) return;
  event.preventDefault();
  travel(...act);
});

$("class").replaceChildren(...Object.keys(data.classes).map((one) => el("option", { value: one }, name(one))));
$("class").addEventListener("change", (event) => {
  plan.clear(event.target.value, data.ascendancies.find((one) => one.c === event.target.value)?.id);
  show({ keep: false });
});
$("ascendancy").addEventListener("change", (event) => {
  plan.ascend(event.target.value);
  show();
});
$("clear").addEventListener("click", () => {
  if (!plan.taken.size || !confirm(say.clear)) return;
  plan.clear(plan.className, plan.ascendancy);
  show();
});

const level = () => {
  const { points, limit } = plan.count();
  return Math.min(100, Math.max(1, points - limit + 100));
};
const code = () => pobCode(now(), level(), data.ascendancies.find((one) => one.id === plan.ascendancy)?.n);
const copy = async (work, text) => {
  try {
    await navigator.clipboard.writeText(await work());
    status(text);
  } catch {
    status(say.failed);
  }
};
$("link").addEventListener("click", () => copy(() => location.href, say.linked));
$("code").addEventListener("click", () => copy(code, say.copied));
$("file").addEventListener("click", () => {
  saveFile(gameFile({ name: say.title, link: location.href }, plan.spec(), view.names()));
  status(say.saved);
});
$("share").addEventListener("click", async () => {
  sessionStorage.setItem("exalith.code", await code());
  location.href = `${base}/builds/new/`;
});

function open() {
  const made = decode(location.hash.slice(1));
  if (made) plan.load(made);
  else {
    plan.clear("Witch", "Witch1");
    if (location.hash) status(say.broken);
  }
  show({ keep: false });
}
addEventListener("hashchange", open);
open();
