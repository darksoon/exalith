// Die Atlas-Bäume: abhaken, was man hat, und sehen, was als Nächstes kommt.
import { atlasMap, badge } from "./atlasmap.js";
import { Atlas, CHOICE, FREE, GOALS, ROOT } from "./atlasplan.js";

const german = document.documentElement.lang === "de";
const say = german
  ? { next: "Als Nächstes", cost: (n) => (n === 1 ? "1 Punkt" : `${n} Punkte`), have: "Hab ich", done: "Dieser Baum ist voll.", doneText: "Mehr geht hier nicht.", choice: "Hier wählst du im Spiel eine von mehreren Wirkungen.", free: "Kostet keinen Punkt.", count: (n, of) => `${n} von ${of} Punkten`, taken: "gesetzt", over: (n) => `Auf dem Weg: ${n}`, failed: "Der Atlas ließ sich nicht laden. Lade die Seite neu.", rest: "Rest auffüllen" }
  : { next: "Up next", cost: (n) => (n === 1 ? "1 point" : `${n} points`), have: "Got it", done: "This tree is full.", doneText: "Nothing left to take here.", choice: "In the game you pick one of several effects here.", free: "Doesn't cost a point.", count: (n, of) => `${n} of ${of} points`, taken: "taken", over: (n) => `On the way: ${n}`, failed: "The atlas could not be loaded. Please reload the page.", rest: "Fill in the rest" };
const KEY = "exalith.atlas";
const art = () => `/atlas/${tree}`;
const $ = (id) => document.getElementById(id);

function make(name, attributes = {}, ...children) {
  const node = document.createElement(name);
  for (const [key, value] of Object.entries(attributes)) key === "onclick" ? (node.onclick = value) : value !== false && node.setAttribute(key, value);
  node.append(...children.filter((child) => child !== false && child !== undefined));
  return node;
}

let saved = {};
try {
  saved = JSON.parse(localStorage.getItem(KEY)) ?? {};
} catch {
  // Dann beginnt alles leer.
}
let [tree, goal] = location.hash.slice(1).split("/");
let trees, atlas, map, have, steps;

const goalOf = () => GOALS.find((one) => one.tree === tree && one.id === goal) ?? GOALS.find((one) => one.tree === tree);
const known = (id, one) => new Set((Array.isArray(saved[id]) ? saved[id] : []).map((hash) => one.index.get(hash)).filter((i) => i !== undefined));

function store() {
  saved[tree] = [...have].map((i) => atlas.nodes[i][0]);
  try {
    localStorage.setItem(KEY, JSON.stringify(saved));
  } catch {
    // Ohne Speicher gilt es nur bis zum Neuladen.
  }
}
const spent = (one, own) => [...own].filter((i) => one.costs(i)).length;
const price = (way) => way.filter((i) => atlas.costs(i)).length;

function toggle(i) {
  if (atlas.nodes[i][3] === ROOT) return;
  if (have.has(i)) have = atlas.without(i, have);
  else for (const step of atlas.path(i, have)) have.add(step);
  store();
  refresh();
}

function effects([, , , kind, , lines]) {
  return [...lines.map((text) => make("p", {}, text)), kind === CHOICE && make("p", { class: "hint" }, say.choice), kind === FREE && make("p", { class: "hint" }, say.free)].filter(Boolean);
}

function refresh() {
  steps = atlas.steps(goalOf().stops, have).filter(({ way }) => price(way));
  map.update(have, steps);
  const advised = steps.filter((step) => step.advised);

  const [first] = steps;
  const others = first?.way.slice(0, -1).map((i) => atlas.nodes[i][4]) ?? [];
  $("next").hidden = false;
  $("next").replaceChildren(...(first
    ? [make("p", { class: "label" }, `${say.next} · ${say.cost(price(first.way))}`), make("div", { class: "title" }, badge(atlas.nodes[first.goal], art()), make("h3", {}, atlas.nodes[first.goal][4])), ...effects(atlas.nodes[first.goal]), others.length && make("p", { class: "hint" }, say.over(others.join(", "))), make("button", { type: "button", class: "primary", onclick: () => toggle(first.goal) }, say.have)].filter(Boolean)
    : [make("h3", {}, say.done), make("p", {}, say.doneText)]));
  let sum = spent(atlas, have) + (first ? price(first.way) : 0);
  const later = advised.filter((step) => step !== first).map(({ goal: i, way }) => {
    sum += price(way);
    return make("li", {}, make("details", {}, make("summary", {}, badge(atlas.nodes[i], art()), make("span", {}, make("b", {}, atlas.nodes[i][4]), make("small", {}, say.count(sum, atlas.total)))), ...effects(atlas.nodes[i])));
  });
  if (steps.some((step) => step !== first && !step.advised)) later.push(make("li", { class: "rest" }, make("b", {}, say.rest), make("small", {}, say.count(atlas.total, atlas.total))));
  $("steps").replaceChildren(...later);
  $("steps").previousElementSibling.hidden = !later.length;
  for (const button of document.querySelectorAll("[data-tree]")) {
    const one = button.dataset.tree === tree ? atlas : new Atlas(trees.find(({ id }) => id === button.dataset.tree));
    button.querySelector("small").textContent = `${spent(one, one === atlas ? have : known(button.dataset.tree, one))}/${one.total}`;
  }
}

function open(id, wish) {
  tree = trees.some((one) => one.id === id) ? id : "Main";
  goal = wish;
  goal = goalOf().id;
  atlas = new Atlas(trees.find((one) => one.id === tree));
  have = known(tree, atlas);
  for (const button of document.querySelectorAll("[data-tree]")) button.setAttribute("aria-pressed", String(button.dataset.tree === tree));
  for (const button of document.querySelectorAll("[data-goal]")) button.setAttribute("aria-pressed", String(button.dataset.goal === goal));
  $("goals").hidden = tree !== "Main";
  map = atlasMap({ atlas, art: art(), say, toggle });
  $("atlas").replaceChildren(map.node);
  refresh();
}
const visit = (id, wish) => {
  open(id, wish);
  history.replaceState(null, "", `#${tree}/${goal}`);
};

try {
  const answer = await fetch(`/data/atlas-${german ? "de" : "en"}.json`);
  if (!answer.ok) throw new Error(String(answer.status));
  trees = await answer.json();
  open(tree, goal);
  for (const button of document.querySelectorAll("[data-tree]")) button.onclick = () => visit(button.dataset.tree);
  for (const button of document.querySelectorAll("[data-goal]")) button.onclick = () => visit("Main", button.dataset.goal);
  addEventListener("hashchange", () => open(...location.hash.slice(1).split("/")));
  $("reset").onclick = () => {
    have = new Set();
    store();
    refresh();
  };
} catch (error) {
  console.error(error);
  $("state") && ($("state").textContent = say.failed);
}
