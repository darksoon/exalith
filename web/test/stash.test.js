import assert from "node:assert/strict";
import { test } from "node:test";
import { clean } from "../stash.js";

const read = (value) => JSON.parse(clean(JSON.stringify(value)));

test("was die App schickt, bleibt erhalten", () => {
  const stash = {
    lang: "en", league: "Conquerors of Wraeclast", rate: 348.1, days: [[20800, 2.4], [20803, 3.5]],
    items: [{ name: "Ember Loop", base: "Ruby Ring", lines: ["+30 to maximum Life"], slot: "Ring 2", when: "", keep: true, low: 1.5, high: 3, rough: false, asking: "You ask 4 Divine", prices: [[20800, 2], [20803, 3]] }],
  };
  assert.deepEqual(read(stash), stash);
});

test("Unsinn und Übergrößen kommen nicht hinein", () => {
  for (const bad of ["{", "null", "[]", '{"items":1}']) assert.throws(() => clean(bad), /input/);
  const { items, days, lang, rate } = read({
    lang: "<b>", rate: "1", days: [[1, 2], [1, 3], [0, 1], ["2", 1], [3, -1], 7],
    items: [null, 5, {}, { name: "A\u202eB\n", extra: 1, keep: "ja", low: 1e99, high: "3", lines: Array(99).fill("x".repeat(999)), prices: {} }, ...Array(400).fill({ name: "n" })],
  });
  assert.deepEqual([lang, rate, days], ["de", null, [[1, 3]]]);
  assert.ok(items.length <= 300);
  assert.deepEqual({ ...items[0], lines: [items[0].lines.length, items[0].lines[0].length] }, { name: "A B", base: "", lines: [24, 300], slot: "", when: "", keep: null, low: null, high: null, rough: false, asking: "", prices: [] });
});
