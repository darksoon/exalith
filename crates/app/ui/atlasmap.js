// Die Karte eines Atlas-Baums: Website und App zeichnen damit dasselbe.
import { CHOICE, FREE, NOTABLE, ROOT, SMALL } from "./atlasplan.js";

const SVG = "http://www.w3.org/2000/svg";
const [X, Y, KIND, NAME, LINES, ART] = [1, 2, 3, 4, 5, 6];
const SIZE = { [SMALL]: 46, [NOTABLE]: 72, [CHOICE]: 88, [ROOT]: 130, [FREE]: 46 };
const PAD = 130;
// Aufteilung von BAUM-points.webp, siehe web/tools/atlas.py: je Bild frei, gemeint, gesetzt.
const [CELL, COLUMNS] = [96, 24];
const [QUIET, MEANT, TAKEN] = [0, 1, 2];

function make(name, attributes = {}, ...children) {
  const node = document.createElementNS(SVG, name);
  for (const [key, value] of Object.entries(attributes)) node.setAttribute(key, value);
  node.append(...children);
  return node;
}
const box = (art, state) => `${((3 * art + state) % COLUMNS) * CELL} ${Math.floor((3 * art + state) / COLUMNS) * CELL} ${CELL} ${CELL}`;

/** Das Bild eines Punkts, für Listen neben der Karte. `art` ist Ordner und Baum, etwa `/atlas/Main`. */
export function badge(node, art) {
  return make("svg", { class: "atlasicon", viewBox: box(node[ART], MEANT), "aria-hidden": "true" }, make("image", { href: `${art}-points.webp` }));
}

/**
 * `say`: choice, free, taken, cost(n). `toggle(i)` läuft beim Klick.
 * Zurück kommt `{ node, update(have, steps) }`.
 */
export function atlasMap({ atlas, art, say, toggle }) {
  const { nodes, edges } = atlas;
  let have = new Set();
  let steps = [];
  const [right, bottom] = [X, Y].map((axis) => Math.max(...nodes.map((node) => node[axis])));
  const [width, height] = [right + 2 * PAD, bottom + 2 * PAD];
  const wheel = Math.max(width, height) * 1.04;
  const root = nodes[atlas.root];

  const tip = Object.assign(document.createElement("div"), { className: "tip", hidden: true });
  const map = Object.assign(document.createElement("div"), { className: "atlasmap" });
  const line = (tag, text, className = "") => Object.assign(document.createElement(tag), { textContent: text, className });
  let shown;
  function hint(i) {
    shown = i;
    tip.hidden = i === undefined;
    if (tip.hidden) return;
    const node = nodes[i];
    const price = atlas.path(i, have).filter((step) => atlas.costs(step)).length;
    tip.replaceChildren(line("b", node[NAME]), ...node[LINES].map((text) => line("p", text)),
      ...(node[KIND] === CHOICE ? [line("p", say.choice, "hint")] : node[KIND] === FREE ? [line("p", say.free, "hint")] : []),
      line("small", have.has(i) ? say.taken : say.cost(price)));
    const [frame, at] = [map.getBoundingClientRect(), dots[i].firstChild.getBoundingClientRect()];
    tip.style.left = `${Math.max(8, Math.min(frame.width - tip.offsetWidth - 8, at.left + at.width / 2 - frame.left - tip.offsetWidth / 2))}px`;
    // Darüber nur, wenn unten kein Platz ist und oben schon. Sonst läge das Feld auf dem Punkt.
    const [below, above] = [at.bottom - frame.top + 10, at.top - frame.top - tip.offsetHeight - 10];
    const fits = below + tip.offsetHeight <= Math.min(frame.height, innerHeight - frame.top);
    tip.style.top = `${fits || above < 0 ? below : above}px`;
  }

  const ways = edges.map(([a, b, radius, turn]) => make("path", { d: `M${nodes[a][X]} ${nodes[a][Y]}${radius ? `A${radius} ${radius} 0 0 ${turn} ` : "L"}${nodes[b][X]} ${nodes[b][Y]}` }));
  const pictures = [], numbers = [];
  const dots = nodes.map((node, i) => {
    const r = SIZE[node[KIND]];
    const place = { x: node[X] - r, y: node[Y] - r, width: 2 * r, height: 2 * r };
    if (node[KIND] === ROOT) return make("g", { class: "root" }, make("image", { ...place, href: `${art}.webp` }));
    pictures[i] = make("svg", place, make("image", { href: `${art}-points.webp` }));
    const at = 0.72 * r;
    numbers[i] = make("g", { class: "number", transform: `translate(${node[X] + at} ${node[Y] + at})` }, make("circle", { r: 34 }), make("text", { y: 16 }));
    const own = make("g", { class: node[KIND] === FREE ? "free" : "point", tabindex: "0", role: "checkbox", "aria-label": `${node[NAME]}: ${node[LINES].join(" ")}` },
      make("circle", { class: "glow", cx: node[X], cy: node[Y], r: r * 0.94 }), pictures[i], numbers[i]);
    own.addEventListener("click", () => toggle(i));
    own.addEventListener("keydown", (event) => (event.key === "Enter" || event.key === " ") && (event.preventDefault(), toggle(i)));
    for (const kind of ["pointerenter", "focus"]) own.addEventListener(kind, () => (hint(i), light(atlas.path(i, have))));
    for (const kind of ["pointerleave", "blur"]) own.addEventListener(kind, () => (hint(), light()));
    return own;
  });
  map.append(make("svg", { viewBox: `${-PAD} ${-PAD} ${width} ${height}`, role: "group" },
    make("image", { class: "wheel", href: art.replace(/[^/]*$/, "wheel.webp"), x: root[X] - wheel, y: root[Y] - wheel, width: 2 * wheel, height: 2 * wheel }),
    make("g", { class: "edges" }, ...ways), make("g", {}, ...dots)), tip);

  // Der Weg, der gerade gemeint ist: unter der Maus oder sonst der nächste Schritt.
  function light(way = steps[0]?.way ?? []) {
    const lit = new Set(way);
    const near = (i) => lit.has(i) || have.has(i) || i === atlas.root;
    pictures.forEach((picture, i) => {
      picture.setAttribute("viewBox", box(nodes[i][ART], have.has(i) ? TAKEN : lit.has(i) || dots[i].classList.contains("goal") ? MEANT : QUIET));
      dots[i].classList.toggle("way", lit.has(i));
    });
    edges.forEach(([a, b], n) => ways[n].classList.toggle("way", (lit.has(a) || lit.has(b)) && near(a) && near(b)));
  }

  function update(now, next) {
    [have, steps] = [now, next];
    const on = (i) => i === atlas.root || have.has(i);
    const order = new Map(steps.filter((step) => step.advised).map(({ goal }, n) => [goal, String(n + 1)]));
    numbers.forEach((number, i) => {
      dots[i].setAttribute("aria-checked", String(have.has(i)));
      dots[i].classList.toggle("on", have.has(i));
      dots[i].classList.toggle("goal", order.has(i));
      number.lastChild.textContent = order.get(i) ?? "";
    });
    edges.forEach(([a, b], n) => ways[n].classList.toggle("on", on(a) && on(b)));
    hint(shown);
    light();
  }
  return { node: map, update };
}
