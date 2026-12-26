// Die Atlas-Bäume: abhaken, was man hat, und sehen, was als Nächstes kommt.
import { Atlas, CHOICE, FREE, GOALS, NOTABLE, ROOT, SMALL } from "./atlasplan.js";

const german = document.documentElement.lang === "de";
const say = german
  ? { next: "Als Nächstes", cost: (n) => (n === 1 ? "1 Punkt" : `${n} Punkte`), have: "Hab ich", done: "Dieser Baum ist voll.", doneText: "Mehr geht hier nicht.", choice: "Hier wählst du im Spiel eine von mehreren Wirkungen.", free: "Kostet keinen Punkt.", count: (n, of) => `${n} von ${of} Punkten`, taken: "gesetzt", over: (n) => `Auf dem Weg: ${n}`, failed: "Der Atlas ließ sich nicht laden. Lade die Seite neu.", rest: "Rest auffüllen" }
  : { next: "Up next", cost: (n) => (n === 1 ? "1 point" : `${n} points`), have: "Got it", done: "This tree is full.", doneText: "Nothing left to take here.", choice: "In the game you pick one of several effects here.", free: "Doesn't cost a point.", count: (n, of) => `${n} of ${of} points`, taken: "taken", over: (n) => `On the way: ${n}`, failed: "The atlas could not be loaded. Please reload the page.", rest: "Fill in the rest" };
const KEY = "exalith.atlas";
const SVG = "http://www.w3.org/2000/svg";
const SIZE = { [SMALL]: 28, [NOTABLE]: 48, [CHOICE]: 54, [ROOT]: 60, [FREE]: 28 };
const PAD = 90;
const $ = (id) => document.getElementById(id);

function make(name, attributes = {}, ...children) {
  const node = name.startsWith("svg:") ? document.createElementNS(SVG, name.slice(4)) : document.createElement(name);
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
let trees, atlas, have, steps, marks;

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

const tip = make("div", { class: "tip", hidden: "" });
function hint(i, target) {
  tip.hidden = i === undefined;
  if (i === undefined) return;
  const node = atlas.nodes[i];
  const way = atlas.path(i, have);
  tip.replaceChildren(make("b", {}, node[4]), ...effects(node), make("small", {}, have.has(i) ? say.taken : say.cost(price(way))));
  const [box, at] = [$("atlas").getBoundingClientRect(), target.getBoundingClientRect()];
  const below = at.bottom - box.top + 10;
  tip.style.left = `${Math.max(8, Math.min(box.width - tip.offsetWidth - 8, at.left + at.width / 2 - box.left - tip.offsetWidth / 2))}px`;
  tip.style.top = `${below + tip.offsetHeight > box.height ? Math.max(8, at.top - box.top - tip.offsetHeight - 10) : below}px`;
}

function shape([, x, y, kind]) {
  const r = SIZE[kind];
  if (kind === CHOICE) return make("svg:path", { class: "body", d: `M${x} ${y - r}L${x + r} ${y}L${x} ${y + r}L${x - r} ${y}Z` });
  return make("svg:circle", { class: "body", cx: x, cy: y, r });
}

function draw() {
  const { nodes, edges } = trees.find((one) => one.id === tree);
  const [right, bottom] = [1, 2].map((axis) => Math.max(...nodes.map((node) => node[axis])));
  marks = { nodes: [], edges: [], numbers: [] };
  const lines = make("svg:g", { class: "edges" });
  for (const [a, b, radius, turn] of edges) {
    const [from, to] = [nodes[a], nodes[b]];
    const line = make("svg:path", { d: `M${from[1]} ${from[2]}${radius ? `A${radius} ${radius} 0 0 ${turn} ` : "L"}${to[1]} ${to[2]}` });
    marks.edges.push([a, b, line]);
    lines.append(line);
  }
  const dots = make("svg:g");
  nodes.forEach((node, i) => {
    const number = make("svg:text", { x: node[1], y: node[2] + 20 });
    const own = node[3] === ROOT ? make("svg:g", { class: "root" }, shape(node)) : make("svg:g", { class: ["small", "notable", "choice", "", "free"][node[3]], tabindex: "0", role: "checkbox", "aria-label": `${node[4]}: ${node[5].join(" ")}` }, shape(node), number);
    if (node[3] !== ROOT) {
      own.addEventListener("click", () => toggle(i));
      own.addEventListener("keydown", (event) => (event.key === "Enter" || event.key === " ") && (event.preventDefault(), toggle(i)));
      for (const kind of ["pointerenter", "focus"]) own.addEventListener(kind, () => (hint(i, own), light(atlas.path(i, have))));
      for (const kind of ["pointerleave", "blur"]) own.addEventListener(kind, () => (hint(), light()));
    }
    marks.nodes.push(own);
    marks.numbers.push(number);
    dots.append(own);
  });
  $("atlas").replaceChildren(make("svg:svg", { viewBox: `${-PAD} ${-PAD} ${right + 2 * PAD} ${bottom + 2 * PAD}`, role: "group" }, lines, dots), tip);
}

// Der Weg, der gerade gemeint ist: unter der Maus oder sonst der nächste Schritt.
function light(way = steps[0]?.way ?? []) {
  const lit = new Set(way);
  marks.nodes.forEach((node, i) => node.classList.toggle("way", lit.has(i)));
  const near = (i) => lit.has(i) || have.has(i) || i === atlas.root;
  for (const [a, b, line] of marks.edges) line.classList.toggle("way", (lit.has(a) || lit.has(b)) && near(a) && near(b));
}

function refresh() {
  steps = atlas.steps(goalOf().stops, have).filter(({ way }) => price(way));
  const on = (i) => i === atlas.root || have.has(i);
  marks.nodes.forEach((node, i) => {
    node.classList.toggle("on", on(i));
    if (i !== atlas.root) node.setAttribute("aria-checked", String(have.has(i)));
    marks.numbers[i].textContent = "";
  });
  const advised = steps.filter((step) => step.advised);
  advised.forEach(({ goal: i }, n) => (marks.numbers[i].textContent = String(n + 1)));
  marks.nodes.forEach((node, i) => node.classList.toggle("goal", marks.numbers[i].textContent !== ""));
  for (const [a, b, line] of marks.edges) line.classList.toggle("on", on(a) && on(b));
  light();

  const [first] = steps;
  const others = first?.way.slice(0, -1).map((i) => atlas.nodes[i][4]) ?? [];
  $("next").hidden = false;
  $("next").replaceChildren(...(first
    ? [make("p", { class: "label" }, `${say.next} · ${say.cost(price(first.way))}`), make("h3", {}, atlas.nodes[first.goal][4]), ...effects(atlas.nodes[first.goal]), others.length && make("p", { class: "hint" }, say.over(others.join(", "))), make("button", { type: "button", class: "primary", onclick: () => toggle(first.goal) }, say.have)].filter(Boolean)
    : [make("h3", {}, say.done), make("p", {}, say.doneText)]));
  let sum = spent(atlas, have) + (first ? price(first.way) : 0);
  const later = advised.filter((step) => step !== first).map(({ goal: i, way }) => {
    sum += price(way);
    return make("li", {}, make("details", {}, make("summary", {}, make("b", {}, atlas.nodes[i][4]), make("small", {}, say.count(sum, atlas.total))), ...effects(atlas.nodes[i])));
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
  hint();
  for (const button of document.querySelectorAll("[data-tree]")) button.setAttribute("aria-pressed", String(button.dataset.tree === tree));
  for (const button of document.querySelectorAll("[data-goal]")) button.setAttribute("aria-pressed", String(button.dataset.goal === goal));
  $("goals").hidden = tree !== "Main";
  draw();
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
