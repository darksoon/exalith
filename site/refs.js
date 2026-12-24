// Verweise in Guide-Texten: "[[Fireball]]" steht für eine Gemme, einen Punkt im Baum oder ein Item. Gespeichert wird der englische Name.
import { allGems, allNames, el, gem, gemInfo, name, plain, rich } from "./words.js";

let points = new Map();
export function useTree(data) {
  points = new Map(data.english.map(([title], i) => [title, data.texts[i]]).reverse());
}

export const local = (en) => gem(undefined, en)?.n ?? points.get(en)?.[0] ?? name(en);

// Titel und Inhalt für das Kästchen.
export function reference(en) {
  const found = gem(undefined, en);
  if (found) return [found.n, gemInfo(found, 20)];
  const point = points.get(en);
  return point ? [point[0], point[1].map((part) => el("span", { class: "stat" }, plain(part)))] : null;
}

export function mark(root) {
  for (const node of root.querySelectorAll("[data-ref]")) {
    const en = node.dataset.ref;
    node.textContent = local(en);
    if (!gem(undefined, en) && !points.has(en)) continue;
    node.classList.add("known");
    node.tabIndex = 0;
  }
}

// Alles, worauf man verweisen kann: [gezeigter Name, englischer Name].
export function everything() {
  const names = new Set([...Object.keys(allGems()?.names ?? {}), ...points.keys(), ...allNames().keys()]);
  return [...names].filter((en) => en.length <= 60 && !/[[\]\n{}#]/.test(en)).map((en) => [local(en), en]);
}
