import assert from "node:assert/strict";
import { test } from "node:test";
import { network } from "../http.js";
import { clean } from "../stash.js";

const read = (value) => JSON.parse(clean(JSON.stringify(value)));

test("was die App schickt, bleibt erhalten", () => {
  const stash = {
    lang: "en", league: "Conquerors of Wraeclast", rate: 348.1, days: [[20800, 2.4], [20803, 3.5]],
    items: [{ name: "Ember Loop", base: "Ruby Ring", lines: ["+30 to maximum Life"], slot: "Ring 2", when: "", keep: true, low: 1.5, high: 3, rough: false, asking: "You ask 4 Divine", amount: 3, piece: "3 at 1 Divine each", sell: { value: "3 Divine", rest: "Lower your price." }, prices: [[20800, 2], [20803, 3]] }],
  };
  assert.deepEqual(read(stash), stash);
});

test("Unsinn und Übergrößen kommen nicht hinein", () => {
  for (const bad of ["{", "null", "[]", '{"items":1}']) assert.throws(() => clean(bad), /input/);
  const { items, days, lang, rate } = read({
    lang: "<b>", rate: "1", days: [[1, 2], [1, 3], [0, 1], ["2", 1], [3, -1], 7],
    items: [null, 5, {}, { name: { toString: 1 } }, { name: "A\u202eB\n", extra: 1, keep: "ja", low: 1e99, high: "3", amount: 1.5, sell: "x", lines: Array(99).fill("x".repeat(999)), prices: {} }, ...Array(4000).fill({ name: "n" })],
  });
  assert.deepEqual([lang, rate, days], ["de", null, [[1, 3]]]);
  assert.ok(items.length > 1500 && items.length <= 1600);
  assert.deepEqual({ ...items[0], lines: [items[0].lines.length, items[0].lines[0].length] }, { name: "A B", base: "", lines: [24, 300], slot: "", when: "", keep: null, low: null, high: null, rough: false, asking: "", amount: null, piece: "", sell: null, prices: [] });
});

test("IPv6 zählt je Anschluss, egal wie die Adresse geschrieben ist", () => {
  assert.equal(network("203.0.113.7"), "203.0.113.7");
  for (const ip of ["2001:db8::1", "2001:db8::ffff:2", "2001:0DB8:0:0:5:6:7:8"]) assert.equal(network(ip), "2001:db8:0:0", ip);
  assert.notEqual(network("2001:db8:0:1::1"), network("2001:db8::1"));
});
