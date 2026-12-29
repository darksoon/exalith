// Macht aus gerechneten Skillungen die Etappen der Klassenartikel: web/wiki/stages.json. Aufruf:
//   node web/tools/stages.mjs ARTIKEL=PRUEFUNG.json …
// PRUEFUNG.json kommt aus dem Rechner: je Etappe Datei, Schaden, EHP und gefundene Fehler. Baum und Gemmen werden aus der
// Datei von Path of Building gelesen, nichts wird von Hand abgeschrieben.
import { readFileSync, writeFileSync } from "node:fs";
import { deflateSync } from "node:zlib";
import { read } from "../pob.js";
import { encode } from "../../site/plan.js";

const all = {};
for (const one of process.argv.slice(2)) {
  const [slug, path] = one.split("=");
  all[slug] = [];
  for (const { datei, stufe, haupt, boss, fehler } of JSON.parse(readFileSync(path, "utf8"))) {
    if (Object.keys(fehler).length) throw new Error(`${slug}, Stufe ${stufe}: ${JSON.stringify(fehler)}`);
    const { data } = await read(deflateSync(readFileSync(datei)).toString("base64url"));
    const gems = data.skills[0].groups.find((group) => group[0]?.name === haupt);
    all[slug].push({ level: stufe, boss: Math.round(boss.dps), ehp: Math.round(boss.ehp), ascendancy: data.ascendancy, gems: gems.map((gem) => gem.name), plan: encode({ className: data.class, spec: data.specs[0] }) });
  }
}
writeFileSync(new URL("../wiki/stages.json", import.meta.url), `${JSON.stringify(all, null, 1)}\n`);
