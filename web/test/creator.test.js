import assert from "node:assert/strict";
import { test } from "node:test";
import { line, prose } from "../http.js";
import { creator, list } from "../pages.js";

const row = { handle: "anna", name: "Anna <b>", bio: "Hallo", links: "[]", state: "public" };

test("Creator-Profil lässt sich in beiden Sprachen anzeigen", () => {
  for (const lang of ["de", "en"]) {
    const page = String(creator({ lang, row, builds: [] }));
    assert.match(page, /Anna &lt;b&gt;/);
  }
});

test("hinter der letzten Seite der Liste geht es zurück", () => {
  const page = String(list({ lang: "de", builds: [], q: "", chosen: "", page: 3, more: false }));
  assert.match(page, /page=2/);
  assert.doesNotMatch(page, /page=4/);
});

test("nur Text und Zahlen werden gespeichert", () => {
  for (const value of [{}, { toString: 1 }, ["a"], null, undefined, true]) {
    assert.equal(line(value, 10), "");
    assert.equal(prose(value, 10), "");
  }
  assert.equal(line(5, 10), "5");
});
