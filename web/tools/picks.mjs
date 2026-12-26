// Macht aus guides/*/ das SQL für die empfohlenen Builds. Aufruf:
//   node web/tools/picks.mjs > /tmp/picks.sql && npx wrangler d1 execute exalith --remote --file /tmp/picks.sql
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { guide } from "../guide.js";
import { read } from "../pob.js";
import { TAGS } from "../text.js";

const home = new URL("../../guides/", import.meta.url);
const quote = (value) => (typeof value === "number" ? String(value) : `'${String(value).replaceAll("'", "''")}'`);

export async function picks() {
  const all = [];
  for (const name of existsSync(home) ? readdirSync(home).sort() : []) {
    const at = new URL(`${name}/`, home);
    if (!existsSync(new URL("guide.json", at))) continue;
    const from = JSON.parse(readFileSync(new URL("guide.json", at), "utf8"));
    const { data, pob } = await read(readFileSync(new URL("build.txt", at), "utf8").trim());
    const text = (lang) => {
      const { title, about, card, ...rest } = from[lang];
      const made = guide({ ...rest, patch: from.patch });
      // Was die Prüfung kürzt oder streicht, soll hier auffallen und nicht still fehlen.
      for (const key of Object.keys(rest)) if (JSON.stringify(made[key]) !== JSON.stringify(rest[key])) throw new Error(`${name}, ${lang}: ${key} passt nicht`);
      return { title, about, guide: JSON.stringify({ ...made, card }) };
    };
    for (const tag of from.tags) if (!Object.hasOwn(TAGS, tag)) throw new Error(`${name}: ${tag}`);
    const de = text("de");
    const at0 = Date.parse(from.updated);
    all.push({ id: from.id, title: de.title, about: de.about, lang: "de", tags: JSON.stringify(from.tags), class: data.class, ascendancy: data.ascendancy, level: data.level, skill: from.skill, data: JSON.stringify(data), pob, key_hash: `exalith-${from.id}`, state: "public", created: at0, updated: at0, guide: de.guide, picked: from.order, other: JSON.stringify(text("en")) });
  }
  return all;
}

if (process.argv[1] === new URL(import.meta.url).pathname) {
  for (const row of await picks()) {
    const keys = Object.keys(row);
    console.log(`INSERT INTO builds (${keys.join(", ")}) VALUES (${keys.map((key) => quote(row[key])).join(", ")}) ON CONFLICT (id) DO UPDATE SET ${keys.filter((key) => !["id", "created"].includes(key)).map((key) => `${key} = excluded.${key}`).join(", ")};`);
  }
}
