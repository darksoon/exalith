// Der Atlas in der App: abhaken, was man hat, und sehen, was als Nächstes kommt.
// `atlasplan.js`, `atlasmap.*`, `atlas-*.json` und `atlas/` sind Kopien aus `site/`, ein Test vergleicht sie.
import { atlasMap, badge } from "./atlasmap.js";
import { Atlas, CHOICE, FREE, GOALS } from "./atlasplan.js";
import { language, t } from "./i18n.js";
import { el } from "./render.js";

const KEY = "exalith.atlas";
const TREES = ["Main", "Breach", "Ritual", "Delirium", "Abyss", "Expedition", "Incursion"];
/** Mehr Schritte im Voraus helfen niemandem. */
const AHEAD = 5;
const data = {};
let drawn;
// Zum Zurücknehmen, solange die App läuft.
const before = [];

function read() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch {
    return {};
  }
}

async function load(code) {
  data[code] ??= fetch(`atlas-${code}.json`).then((answer) => answer.json()).then((trees) => new Map(trees.map((one) => [one.id, new Atlas(one)])));
  try {
    return await data[code];
  } catch (error) {
    delete data[code];
    throw error;
  }
}

const price = (atlas, way) => way.filter((i) => atlas.costs(i)).length;
const points = (n) => t(n === 1 ? "atlasPoint" : "atlasPoints", { n });

function effects([, , , kind, , lines]) {
  const hint = { [CHOICE]: "atlasChoice", [FREE]: "atlasFree" }[kind];
  return [...lines.map((text) => el("p", { textContent: text })), hint ? el("p", { className: "sub", textContent: t(hint) }) : null];
}

function chips(label, list) {
  const group = el("div", { className: "chips" }, ...list.map(({ text, on, count, pick }) => {
    const chip = el("button", { type: "button", onclick: pick }, el("span", { textContent: text }), count ? el("small", { textContent: count }) : null);
    chip.setAttribute("aria-pressed", String(on));
    return chip;
  }));
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", label);
  return group;
}

/** Alles zum gewählten Baum. `redraw` läuft nach jeder Änderung, `map` zeigt daneben den ganzen Baum. */
export async function atlasPanel(redraw, map = false) {
  const all = await load(language());
  const saved = read();
  const tree = TREES.includes(saved.tree) ? saved.tree : "Main";
  const goals = GOALS.filter((one) => one.tree === tree);
  const goal = goals.find((one) => one.id === saved.goal) ?? goals[0];
  const atlas = all.get(tree);
  const art = `atlas/${tree}`;
  const own = (id) => {
    const { index } = all.get(id);
    return new Set((Array.isArray(saved[id]) ? saved[id] : []).map((hash) => index.get(hash)).filter((i) => i !== undefined));
  };
  const have = own(tree);

  const write = (changes) => {
    localStorage.setItem(KEY, JSON.stringify({ ...read(), ...changes }));
    redraw();
  };
  const change = (next) => {
    before.push({ [tree]: saved[tree] ?? [] });
    write({ [tree]: [...next].map((i) => atlas.nodes[i][0]) });
  };

  const steps = atlas.steps(goal.stops, have).filter(({ way }) => price(atlas, way));
  const taken = (id) => `${price(all.get(id), [...own(id)])}/${all.get(id).total}`;
  const upTo = (n) => () => change(new Set([...have, ...steps.slice(0, n + 1).flatMap(({ way }) => way)]));
  const [first, ...later] = steps;

  // Die Karte bleibt stehen und ändert nur ihre Punkte, sonst verlöre man beim Klicken den Platz.
  const toggle = (i) => change(have.has(i) ? atlas.without(i, have) : new Set([...have, ...atlas.path(i, have)]));
  if (map) {
    if (drawn?.atlas !== atlas) {
      drawn = { atlas, ...atlasMap({ atlas, art, toggle: (i) => drawn.toggle(i), say: { choice: t("atlasChoice"), free: t("atlasFree"), taken: t("atlasTaken"), cost: points } }) };
    }
    drawn.toggle = toggle;
    drawn.update(have, steps);
  }

  let sum = price(atlas, [...have]) + (first ? price(atlas, first.way) : 0);
  const next = first
    ? el("article", { className: "next" },
      el("p", { className: "sub", textContent: `${t("atlasNext")} · ${points(price(atlas, first.way))}` }),
      el("div", { className: "title" }, badge(atlas.nodes[first.goal], art), el("h3", { textContent: atlas.nodes[first.goal][4] })),
      ...effects(atlas.nodes[first.goal]),
      first.way.length > 1 ? el("p", { className: "sub", textContent: t("atlasOver", { names: first.way.slice(0, -1).map((i) => atlas.nodes[i][4]).join(", ") }) }) : null,
      el("button", { className: "act", type: "button", textContent: t("atlasHave"), onclick: upTo(0) }))
    : el("p", { className: "next", textContent: t("atlasDone") });
  const rows = later.slice(0, AHEAD).map(({ goal: i, way }, n) => {
    sum += price(atlas, way);
    // Zwei Wirkungen reichen zum Wiedererkennen, alle stehen da, sobald der Punkt dran ist.
    return el("li", {},
      badge(atlas.nodes[i], art),
      el("span", { textContent: atlas.nodes[i][4] }),
      el("button", { className: "act", type: "button", textContent: t("atlasUpTo"), title: t("atlasUpToHint"), onclick: upTo(n + 1) }),
      el("small", { textContent: `${t("atlasCount", { n: sum, of: atlas.total })} · ${atlas.nodes[i][5].slice(0, 2).join(" · ")}` }));
  });
  const head = [
    chips(t("atlasTree"), TREES.map((id) => ({ text: t(`atlas${id}`), count: taken(id), on: id === tree, pick: () => write({ tree: id }) }))),
    goals.length > 1 ? chips(t("atlasGoal"), goals.map(({ id }) => ({ text: t(`atlas_${id}`), on: id === goal.id, pick: () => write({ goal: id }) }))) : null,
  ].filter(Boolean);
  const list = [
    next,
    rows.length ? el("section", { className: "facts" }, el("h2", { textContent: t("atlasThen") }), el("p", { className: "sub", textContent: t("atlasThenHint") }), el("ul", { className: "steps" }, ...rows)) : null,
    el("div", { className: "undo" },
      before.length ? el("button", { className: "act", type: "button", textContent: t("atlasUndo"), onclick: () => write(before.pop()) }) : null,
      have.size ? el("button", { className: "act", type: "button", textContent: t("atlasReset"), onclick: () => change(new Set()) }) : null),
    el("p", { className: "note", textContent: t("atlasNote") }),
  ].filter(Boolean);
  return map ? [...head, el("div", { className: "atlasgrid" }, drawn.node, el("div", { className: "atlasside" }, ...list))] : [...head, ...list];
}

/** Meldet Haken, die im anderen Fenster gesetzt wurden. */
export function onAtlas(changed) {
  addEventListener("storage", (e) => { if (e.key === KEY) changed(); });
}
