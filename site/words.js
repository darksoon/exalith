// Spieltexte auf Deutsch. Auf den englischen Seiten bleibt alles, wie es ist.
export const german = document.documentElement.lang === "de";
const load = async (path) => {
  const answer = await fetch(path);
  if (!answer.ok) throw new Error(`${path}: ${answer.status}`);
  return answer.json();
};
export const tree = () => load("/data/tree.json");
export const gemTexts = () => load("/data/gems.json");

let words;
const shapes = new Map();
const TOKEN = /[+-]?(?:\d+(?:\.\d+)?|#)/g;

export async function ready() {
  if (!german || words) return;
  words = await load("/data/de.json");
  for (const [en, de] of Object.entries(words.stats)) {
    const key = en.replace(TOKEN, "#");
    if (!shapes.has(key)) shapes.set(key, []);
    shapes.get(key).push([en.match(TOKEN) ?? [], de]);
  }
}

export const name = (en) => words?.names[en] ?? en;
// Magische Items heißen "<Vorsilbe> Basis of <Nachsilbe>". Übersetzt wird die Basis.
export function magic(en) {
  if (!words) return en;
  const parts = en.replace(/ of .*$/, "").split(" ");
  for (let i = 0; i < parts.length; i++) {
    const base = words.names[parts.slice(i).join(" ")];
    if (base) return base;
  }
  return en;
}
export const gemText = (en) => words?.gems[en] ?? en;

// Eine Zeile mit Zahlen: gleiche Form suchen, eigene Zahlen einsetzen.
export function line(en) {
  if (!words) return en;
  const skill = /^Grants Skill: (Level \d+ )?(.+)$/.exec(en);
  if (skill) return `Gewährt Fertigkeit: ${skill[1] ? skill[1].replace("Level", "Stufe") : ""}${name(skill[2])}`;
  const values = en.match(TOKEN) ?? [];
  const found = shapes.get(en.replace(TOKEN, "#"));
  const hit = found?.find(([tokens]) => tokens.every((token, i) => token.includes("#") || token === values[i]));
  if (!hit) return en.includes("\n") ? en.split("\n").map(line).join("\n") : en;
  const own = values.filter((_, i) => hit[0][i].includes("#"));
  return hit[1].replace(/([+-]?)#/g, (_, sign) => {
    const value = own.shift() ?? "";
    return /^[+-]/.test(value) ? value : sign + value;
  }).replace(/(\d)\.(\d)/g, "$1,$2");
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
