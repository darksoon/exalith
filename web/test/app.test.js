// Die App bringt den Atlas der Website als Kopie mit. Ändert sich das Original, muss die Kopie mit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("the app ships the same atlas as the website", () => {
  assert.equal(read("crates/app/ui/atlasplan.js"), read("site/atlasplan.js"));
  for (const code of ["de", "en"]) assert.equal(read(`crates/app/ui/atlas-${code}.json`), read(`site/data/atlas-${code}.json`), code);
});
