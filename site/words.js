// Spieltexte auf Deutsch. Auf den englischen Seiten bleibt alles, wie es ist.
export const german = document.documentElement.lang === "de";
const code = german ? "de" : "en";
const load = async (path) => {
  const answer = await fetch(path);
  if (!answer.ok) {
    console.error(path, answer.status);
    throw new Error(german ? "Die Spieldaten laden gerade nicht. Bitte lade die Seite neu." : "The game data isn't loading right now. Please reload the page.");
  }
  return answer.json();
};

export async function tree() {
  const [data, texts] = await Promise.all([load("/data/tree.json"), german ? load("/data/tree-de.json") : null]);
  data.english = data.texts;
  data.texts = texts ?? data.texts;
  return data;
}

let gems;
export async function loadGems() {
  gems ??= await load(`/data/gems-${code}.json`);
}
// Eine Gemme über ihre Kennung oder den englischen Namen.
export function gem(id, name) {
  const key = id?.split("/").pop();
  if (gems && key && Object.hasOwn(gems.gems, key)) return gems.gems[key];
  return gems && name && Object.hasOwn(gems.names, name) ? gems.gems[gems.names[name]] : undefined;
}

// Einzigartige Items und Bilder. Fehlen sie, geht die Seite trotzdem.
let uniques = {};
let art = {};
export async function loadItems() {
  [uniques, art] = await Promise.all([load("/data/uniques.json"), load("/data/items-en.json")].map((one) => one.catch(() => ({}))));
}
export const allUniques = () => uniques;
export function picture(...names) {
  const file = names.map((en) => Object.hasOwn(art, en) && art[en][0]).find(Boolean);
  return file && el("img", { src: `/items/${file}.webp`, alt: "", decoding: "async" });
}
export function unique(en) {
  if (!Object.hasOwn(uniques, en)) return undefined;
  const [base, level, implicits, mods] = uniques[en];
  return { base, level, implicits: implicits.map(span), mods: mods.map(span) };
}

let words;
const shapes = new Map();
const TOKEN = /[+-]?(?:\d+(?:\.\d+)?|#)/g;

export async function ready() {
  if (!german || words) return;
  const { names, stats } = await load("/data/de.json");
  words = new Map(Object.entries(names));
  for (const [en, de] of Object.entries(stats)) {
    const key = en.replace(TOKEN, "#");
    if (!shapes.has(key)) shapes.set(key, []);
    shapes.get(key).push([en.match(TOKEN) ?? [], de]);
  }
}

export const allNames = () => words ?? new Map();
export const allGems = () => gems;
export const name = (en) => words?.get(en) ?? en;
// Magische Items heißen "<Vorsilbe> Basis of <Nachsilbe>". Übersetzt wird die Basis.
export function magic(en) {
  if (!words) return en;
  const parts = en.replace(/ of .*$/, "").split(" ");
  for (let i = 0; i < parts.length; i++) {
    const base = words.get(parts.slice(i).join(" "));
    if (base) return base;
  }
  return en;
}

const comma = (text) => (german ? text.replace(/(\d)\.(\d)/g, "$1,$2") : text);

// Eine Zeile mit Zahlen: gleiche Form suchen, eigene Zahlen einsetzen.
export function line(en) {
  if (!words) return en;
  const skill = /^Grants Skill: (Level \d+ )?(.+)$/.exec(en);
  if (skill) return `Gewährt Fertigkeit: ${skill[1] ? skill[1].replace("Level", "Stufe") : ""}${name(skill[2])}`;
  const notable = /^Allocates (.+)$/.exec(en);
  if (notable) return `Weist ${name(notable[1])} zu`;
  const values = en.match(TOKEN) ?? [];
  const hit = shapes.get(en.replace(TOKEN, "#"))?.find(([tokens]) => tokens.every((token, i) => token.includes("#") || token === values[i]));
  if (!hit) return en.includes("\n") ? en.split("\n").map(line).join("\n") : en;
  return comma(hit[1].replace(/([+-]?)\{(\d+)\}/g, (_, sign, i) => (/^[+-]/.test(values[i]) ? values[i] : sign + (values[i] ?? ""))));
}

// Mit Spannen wie "(60-90)%": Die Übersetzung kennt nur einzelne Zahlen, darum steht so lange ein Platzhalter da.
function span(en) {
  const spans = [];
  const text = line(en.replace(/\((\d+(?:\.\d+)?)-(\d+(?:\.\d+)?)\)/g, (_, from, to) => String(70000 + spans.push(comma(`${from}–${to}`)))));
  return text.replace(/7\d{4}/g, (found) => spans[found - 70001] ?? found);
}

// "[Fire|Feuer]ball": der Begriff Fire, gezeigt als "Feuer".
const MARK = /\[(?:([^|\]]*)\|)?([^\]]*)\]/g;
export const plain = (text) => comma(text.replace(MARK, "$2"));
let terms;
const loadTerms = () => (terms ??= load(`/data/words-${code}.json`).catch(() => ({})));

export function rich(text) {
  const out = [];
  let at = 0;
  for (const found of text.matchAll(MARK)) {
    out.push(comma(text.slice(at, found.index)), el("span", { class: "term", tabindex: "0", "data-term": found[1] ?? found[2] }, found[2]));
    at = found.index + found[0].length;
  }
  out.push(comma(text.slice(at)));
  return out;
}

// Ein Kästchen für alle Begriffe der Seite.
// `more(target)` liefert Titel und Inhalt für andere Verweise.
export function explainTerms(more = () => null) {
  const box = el("div", { class: "tip terms", id: "term", role: "tooltip", hidden: true });
  document.body.append(box);
  let current;
  const hide = () => {
    current?.removeAttribute("aria-describedby");
    current = undefined;
    box.hidden = true;
  };
  const show = async (event) => {
    const target = event.target.closest?.(".term, .ref.known");
    if (target === current) return;
    if (!target) return hide();
    current = target;
    let content = target.dataset.ref !== undefined && more(target.dataset.ref);
    if (!content) {
      const all = await loadTerms();
      if (current !== target) return;
      const key = target.dataset.term;
      if (!Object.hasOwn(all, key)) return hide();
      content = [all[key][0], plain(all[key][1]).split("\n").filter(Boolean).map((part) => el("span", {}, part))];
    }
    box.replaceChildren(el("b", {}, content[0]), ...content[1]);
    box.hidden = false;
    target.setAttribute("aria-describedby", "term");
    const at = target.getBoundingClientRect();
    const below = at.bottom + box.offsetHeight + 12 < innerHeight;
    box.style.left = `${Math.max(8, Math.min(innerWidth - box.offsetWidth - 8, at.left))}px`;
    box.style.top = `${below ? at.bottom + 6 : Math.max(8, at.top - box.offsetHeight - 6)}px`;
  };
  document.addEventListener("pointerover", show);
  document.addEventListener("focusin", show);
  document.addEventListener("scroll", hide, { passive: true, capture: true });
  document.addEventListener("keydown", (event) => event.key === "Escape" && hide());
}

// Was eine Gemme auf ihrer Stufe macht, so wie im Spiel.
export function gemInfo(info, level = 1, quality = 0) {
  const say = german
    ? { cost: "Kosten", cast: "Wirkzeit", sec: "s", crit: "Chance auf kritische Treffer", cooldown: "Abklingzeit", more: "Kostenfaktor", quality: "Durch Qualität", Mana: "Mana", Life: "Leben", Spirit: "Wille", ManaPerMinute: "Mana pro Minute", ManaPercent: "% Mana", ES: "Energieschild" }
    : { cost: "Cost", cast: "Cast time", sec: "s", crit: "Critical hit chance", cooldown: "Cooldown", more: "Cost multiplier", quality: "From quality", Mana: "Mana", Life: "Life", Spirit: "Spirit", ManaPerMinute: "Mana per minute", ManaPercent: "% Mana", ES: "Energy Shield" };
  const at = Math.min(40, Math.max(1, level)) - 1;
  const pick = (list) => list.split(" ")[at] ?? "";
  const text = (part) => (typeof part === "string" ? part : Array.isArray(part) ? part[0].replace(/\{(\d+)\}/g, (_, i) => pick(part[Number(i) + 1])) : part.levels[at] ?? "");
  const number = (value) => comma(String(Math.round(value * 100) / 100));
  const facts = [
    ...Object.entries(info.costs ?? {}).map(([kind, list]) => pick(list) && `${say.cost}: ${pick(list)} ${say[kind] ?? kind}`),
    info.cast && `${say.cast}: ${number(info.cast / 1000)} ${say.sec}`,
    info.cooldown && `${say.cooldown}: ${number(info.cooldown / 1000)} ${say.sec}`,
    info.cost && `${say.more}: ${info.cost} %`,
  ].filter(Boolean);
  const parts = (info.sets ?? []).map((set) => {
    const lines = [set.crit && `${say.crit}: ${number(set.crit)} %`, ...(set.s ?? []).map(text)].filter(Boolean);
    const extra = quality ? (set.q ?? []).map(([part, value]) => part.replace("{0}", number(value * quality))) : [];
    return [lines.length + extra.length > 0 && info.sets.length > 1 && set.l && el("h4", {}, plain(set.l)), ...lines.map((part) => el("p", { class: "stat" }, ...rich(part))), ...extra.map((part) => el("p", { class: "stat quality", title: say.quality }, ...rich(part)))];
  });
  return [info.t && el("p", { class: "tags" }, info.t), facts.length > 0 && el("p", { class: "facts" }, facts.join(" · ")), info.d && el("p", { class: "about" }, ...rich(info.d)), ...parts.flat()].filter(Boolean);
}

export function el(tag, attrs = {}, ...kids) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else if (value !== undefined && value !== false) node.setAttribute(key, value === true ? "" : value);
  }
  node.append(...kids.filter((kid) => kid != null && kid !== false));
  return node;
}
