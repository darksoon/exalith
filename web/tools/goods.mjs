// Schreibt site/data/goods.json: Kennung der Währungsbörse -> [englisch, deutsch, Bild, Gruppe].
// Aufruf nach items.py: node web/tools/goods.mjs
import { readFileSync, writeFileSync } from "node:fs";

const file = (path) => new URL(`../../${path}`, import.meta.url);
const art = JSON.parse(readFileSync(file("site/data/items-en.json"), "utf8"));

function group(id, name) {
  const [area, ...rest] = id.split("/").slice(2);
  const last = rest.at(-1);
  if (/^Gems?$/.test(area)) return "gem";
  if (area === "SoulCores") return "rune";
  if (/^Omen/.test(last)) return "omen";
  if (/\bEssence\b/.test(name)) return "essence";
  if (/Distilled/.test(last)) return "emotion";
  if (area !== "Currency" || rest.length > 1 || /Key$/.test(last)) return "key";
  return "currency";
}

const goods = {};
for (const line of readFileSync(file("crates/core/data/goods.tsv"), "utf8").split("\n").filter(Boolean)) {
  const [id, en, de] = line.split("\t");
  if (en.startsWith("[DNT]") || id.includes("/AtlasExiles/")) continue;
  goods[id.split("/").at(-1)] = [en, de || en, art[en]?.[0] ?? "", group(id, en)];
}
writeFileSync(file("site/data/goods.json"), JSON.stringify(goods));
console.log(Object.keys(goods).length, "Waren", Object.entries(Object.groupBy(Object.values(goods), (one) => one[3])).map(([name, list]) => `${name} ${list.length}`).join(", "));
