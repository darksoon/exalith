// Verweise in Guide-Texten: "[[Fireball]]" steht für eine Gemme, einen Punkt im Baum oder ein Item. Gespeichert wird der englische Name.
import { allGems, allNames, allUniques, el, gem, gemInfo, german, name, picture, plain, unique } from "./words.js";

let points = new Map();
export function useTree(data) {
  points = new Map(data.english.map(([title], i) => [title, data.texts[i]]).reverse());
}

export const local = (en) => gem(undefined, en)?.n ?? points.get(en)?.[0] ?? name(en);

// Titel und Inhalt für das Kästchen.
// `levels` nennt die Stufe, die eine Gemme im Build hat.
export function reference(en, levels = () => undefined) {
  const found = gem(undefined, en);
  if (found) {
    const level = levels(en) ?? 20;
    return [found.n, [el("small", {}, `${german ? "Stufe" : "Level"} ${level}`), ...gemInfo(found, level)]];
  }
  const item = unique(en);
  if (item) {
    const row = (text) => el("p", { class: "stat" }, text);
    return [name(en), [picture(en), el("small", {}, [name(item.base), item.level > 1 && `${german ? "ab Stufe" : "from level"} ${item.level}`].filter(Boolean).join(", ")),
      ...item.implicits.map(row), item.implicits.length > 0 && el("hr"), ...item.mods.map(row)].filter(Boolean)];
  }
  const point = points.get(en);
  return point ? [point[0], point[1].map((part) => el("span", { class: "stat" }, plain(part)))] : null;
}

export function mark(root) {
  for (const node of root.querySelectorAll("[data-ref]")) {
    const en = node.dataset.ref;
    node.textContent = local(en);
    if (!gem(undefined, en) && !points.has(en) && !unique(en)) continue;
    node.classList.add("known");
    node.tabIndex = 0;
  }
}

// Alles, worauf man verweisen kann: [gezeigter Name, englischer Name].
export function everything() {
  const names = new Set([...Object.keys(allGems()?.names ?? {}), ...points.keys(), ...allNames().keys(), ...Object.keys(allUniques())]);
  return [...names].filter((en) => en.length <= 60 && !/[[\]\n{}#]/.test(en)).map((en) => [local(en), en]);
}
