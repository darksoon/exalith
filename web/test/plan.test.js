import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Plan, decode, encode, pobCode } from "../../site/plan.js";
import { read } from "../pob.js";

const data = JSON.parse(readFileSync(new URL("../../site/data/tree.json", import.meta.url), "utf8"));
const at = (plan, kind, home = 0, from = 0) => data.nodes.findIndex((node, i) => i >= from && node[3] === kind && (node[5] ?? 0) === home && plan.open(i));
const far = (plan) => data.nodes.map((node, i) => [Math.hypot(node[1], node[2]), i]).filter(([, i]) => data.nodes[i][3] === 1 && !data.nodes[i][5] && plan.path(i)).sort((a, b) => b[0] - a[0])[0][1];

test("setzt den kürzesten Weg und nimmt ihn wieder weg", () => {
  const plan = new Plan(data);
  const goal = far(plan);
  const way = plan.path(goal);
  assert.equal(plan.add(goal, 0, 2), "");
  assert.equal(plan.count().points, way.length);
  way.forEach((i, step) => assert.ok(plan.near[i].includes(step ? way[step - 1] : plan.roots[0])));
  assert.equal(plan.path(goal), null);
  plan.remove(way[1]);
  assert.equal(plan.count().points, 1);
  assert.equal([...plan.attributes.keys()].filter((i) => !plan.taken.has(i)).length, 0);
});

test("jede Klasse und Aszendenz: alles Erreichbare gehört dazu", () => {
  const plan = new Plan(data);
  for (const { id, c } of data.ascendancies) {
    plan.clear(c, id);
    assert.ok(plan.home && plan.roots[1] >= 0, id);
    const own = data.nodes.map((node, i) => i).filter((i) => data.nodes[i][5] === plan.home && plan.path(i));
    assert.ok(own.length >= 10, `${id}: ${own.length}`);
    const foreign = data.nodes.findIndex((node) => node[5] && node[5] !== plan.home);
    assert.equal(plan.path(foreign), null);
    assert.equal(plan.path(plan.roots[0]), null);
  }
});

test("Waffensätze hängen am gemeinsamen Baum, nicht aneinander", () => {
  const plan = new Plan(data);
  const first = plan.near[plan.roots[0]][0];
  plan.add(first, 1);
  const next = plan.near[first].find((i) => plan.open(i) && !plan.roots.includes(i));
  assert.ok(!(plan.path(next, 2) ?? []).includes(first));
  plan.add(next, 1);
  assert.deepEqual(plan.count().sets, [2, 0]);
  assert.equal(plan.count().points, 2);
  plan.remove(first);
  assert.deepEqual(plan.count().sets, [0, 0]);
});

test("von mehreren Wahlpunkten bleibt nur einer", () => {
  const plan = new Plan(data);
  const groups = data.nodes.map((node, i) => i).filter((i) => data.nodes[i][8] === 2 && plan.near[i].filter((n) => data.nodes[n][8] === 2).length > 1);
  assert.ok(groups.length);
  for (const parent of groups) {
    const person = data.ascendancies[data.nodes[parent][5] - 1];
    plan.clear(person.c, person.id);
    const options = plan.near[parent].filter((n) => data.nodes[n][8] === 2);
    for (const one of options) plan.add(one);
    assert.equal(options.filter((n) => plan.taken.has(n)).length, 1, person.n);
  }
});

test("mehr Punkte, als eine Figur bekommt, gehen nicht", () => {
  const plan = new Plan(data);
  const id = (i) => data.nodes[i][0];
  const fill = (keep, set = 0) => {
    for (let more = true; more; ) {
      more = false;
      for (const i of new Set([...plan.roots, ...plan.taken.keys()].flatMap((at) => plan.near[at]))) if (keep(data.nodes[i]) && !plan.taken.has(i) && !plan.add(i, set)) more = true;
    }
  };
  for (const { id: person, c } of data.ascendancies) {
    plan.clear(c, person);
    fill((node) => node[5]);
    const { ascendancy, over } = plan.count();
    assert.ok(ascendancy <= 8 && ascendancy >= 7 && !over.ascendancy, `${person}: ${ascendancy}`);
  }
  plan.clear("Druid", "Druid1");
  fill((node) => !node[5], 1);
  assert.deepEqual(plan.count().sets, [24, 0]);
  plan.clear("Druid", "Druid1");
  const gift = plan.index.get(11335);
  assert.equal(plan.add(gift), "");
  fill((node) => !node[5]);
  assert.deepEqual([plan.count().points, plan.count().limit], [124, 124]);
  const full = JSON.stringify(plan.spec());
  const next = data.nodes.findIndex((node, i) => !node[5] && plan.path(i)?.length === 1);
  assert.equal(plan.check(next), "points");
  assert.equal(plan.add(next), "points");
  assert.equal(plan.remove(gift), "points");
  assert.equal(JSON.stringify(plan.spec()), full);
  // Ein Link mit zu vielen Punkten lässt sich öffnen und verkleinern, aber nicht weiter füllen.
  const wide = plan.spec();
  wide.nodes.push(id(next));
  plan.load({ className: "Druid", spec: wide });
  assert.equal(plan.count().over.points, 1);
  assert.equal(plan.remove(next), "");
  assert.equal(plan.count().over.points, 0);
});

test("geschenkte Knoten kosten nichts", () => {
  const plan = new Plan(data);
  plan.clear("Witch", "Witch2");
  const free = plan.index.get(8415);
  assert.equal(plan.cost(plan.path(free)), 0);
  assert.equal(plan.add(free), "");
  assert.equal(plan.count().ascendancy, 0);
});

test("Link und Path-of-Building-Code ergeben denselben Baum", async () => {
  const plan = new Plan(data);
  plan.clear("Witch", "Witch1");
  plan.add(far(plan), 0, 1);
  plan.add(at(plan, 1, plan.home));
  plan.add(plan.near[plan.roots[0]].find((i) => !plan.taken.has(i)), 2, 0);
  const now = { className: plan.className, spec: plan.spec() };
  const link = encode(now);
  assert.ok(link.length < 400, String(link.length));
  const other = new Plan(data);
  other.load(decode(link));
  assert.deepEqual(other.spec(), now.spec);
  const made = await read(await pobCode(now, 90, "Infernalist"));
  assert.deepEqual([made.data.class, made.data.ascendancy, made.data.level], ["Witch", "Infernalist", 90]);
  const [spec] = made.data.specs;
  assert.deepEqual([spec.ascendancy, spec.nodes, spec.sets, spec.attributes], [now.spec.ascendancy, now.spec.nodes, now.spec.sets, now.spec.attributes]);
});

test("kaputte Links machen nichts kaputt", () => {
  for (const text of ["", "x", "<script>", "A".repeat(7000), "AQD_____________", btoa(String.fromCharCode(1, 0, 0, 255, 255, 255, 127))]) assert.equal(decode(text), null);
  const plan = new Plan(data);
  let seed = 7;
  for (let round = 0; round < 500; round++) {
    const bytes = Array.from({ length: 40 }, () => (seed = (seed * 48271) % 2147483647) & 255);
    const made = decode(btoa(String.fromCharCode(1, bytes[0] % 10, 0, ...bytes)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""));
    if (made) plan.load(made);
  }
});
