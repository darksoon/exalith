// Die App bringt den Atlas der Website als Kopie mit. Ändert sich das Original, muss die Kopie mit.
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("the app ships the same atlas as the website", () => {
  for (const file of ["atlasplan.js", "atlasmap.js", "atlasmap.css"]) assert.equal(read(`crates/app/ui/${file}`), read(`site/${file}`), file);
  const folder = (path) => new URL(`../../${path}/`, import.meta.url);
  const pictures = readdirSync(folder("site/atlas")).sort();
  assert.deepEqual(readdirSync(folder("crates/app/ui/atlas")).sort(), pictures);
  for (const name of pictures) assert.ok(readFileSync(new URL(name, folder("crates/app/ui/atlas"))).equals(readFileSync(new URL(name, folder("site/atlas")))), name);
  for (const code of ["de", "en"]) assert.equal(read(`crates/app/ui/atlas-${code}.json`), read(`site/data/atlas-${code}.json`), code);
});
