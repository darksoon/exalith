import assert from "node:assert/strict";
import { test } from "node:test";
import { inline } from "../../site/markup.js";
import { picks } from "../tools/picks.mjs";

test("empfohlene Builds: beide Sprachen, gleiche Etappen wie im Baum", async () => {
  const all = await picks();
  assert.ok(all.length >= 3);
  assert.equal(new Set(all.map((one) => one.id)).size, all.length);
  for (const one of all) {
    assert.match(one.id, /^\w{10}$/);
    const data = JSON.parse(one.data);
    const de = JSON.parse(one.guide);
    const other = JSON.parse(one.other);
    const en = JSON.parse(other.guide);
    const stages = data.specs.map((spec) => spec.title);
    for (const made of [de, en]) {
      assert.deepEqual(made.stages.map((stage) => stage.title), stages);
      assert.equal(made.card.facts.length, 4);
    }
    // In Fettschrift wird ein Verweis nicht erkannt.
    for (const made of [de, en]) for (const text of [made.play, made.gear, made.more, ...made.stages.map((stage) => stage.text)]) assert.ok(text.split("\n").every((row) => inline(row).every((part) => !part.bold?.includes("[["))));
    assert.ok(other.title && other.about);
  }
});
