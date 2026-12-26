import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Atlas, GOALS } from "../../site/atlasplan.js";

const [de, en] = ["de", "en"].map((code) => JSON.parse(readFileSync(new URL(`../../site/data/atlas-${code}.json`, import.meta.url), "utf8")));
const tree = (id) => new Atlas(en.find((one) => one.id === id));

test("jeder Baum hat so viele Punkte wie im Spiel", () => {
  assert.deepEqual(Object.fromEntries(en.map((one) => [one.id, new Atlas(one).total])), { Main: 75, Breach: 32, Ritual: 36, Delirium: 31, Abyss: 35, Expedition: 24, Incursion: 36 });
});

test("beide Sprachen haben denselben Baum", () => {
  const shape = (trees) => trees.map(({ id, nodes, edges }) => [id, nodes.map(([hash, x, y, kind, , lines]) => [hash, x, y, kind, lines.length > 0]), edges]);
  assert.deepEqual(shape(de), shape(en));
  assert.ok(de.every(({ nodes }) => nodes.every(([, , , kind, name, lines]) => kind === 3 || (name && lines.length))));
  for (const { nodes } of [...de, ...en]) for (const node of nodes) assert.ok(![node[4], ...node[5]].some((text) => /[[\]|]/.test(text)), String(node[0]));
});

test("jede Empfehlung ist begehbar und endet beim vollen Baum", () => {
  for (const { id, tree: name, stops } of GOALS) {
    const atlas = tree(name);
    for (const stop of stops) assert.ok(atlas.index.has(stop), `${id}: ${stop}`);
    const own = new Set([atlas.root]);
    for (const { goal, way } of atlas.steps(stops)) {
      assert.equal(way.at(-1), goal);
      for (const i of way) {
        assert.ok(!own.has(i) && atlas.near[i].some((n) => own.has(n)), `${id}: ${i}`);
        own.add(i);
      }
    }
    assert.equal([...own].filter((i) => atlas.costs(i)).length, atlas.total, id);
  }
});

test("wer schon Punkte hat, bekommt sie nicht noch einmal", () => {
  const atlas = tree("Main");
  const [first, ...rest] = atlas.steps(GOALS[0].stops);
  assert.deepEqual(atlas.steps(GOALS[0].stops, new Set(first.way)), rest);
});

test("ohne einen Punkt fällt auch weg, was nur über ihn hing", () => {
  const atlas = tree("Main");
  const way = atlas.path(atlas.index.get(23851), new Set());
  assert.equal(way.length, 3);
  assert.deepEqual([...atlas.without(way[1], new Set(way))], [way[0]]);
});
