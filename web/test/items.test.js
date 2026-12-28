import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

globalThis.document ??= { documentElement: { lang: "de" }, querySelector: () => null, getElementById: () => null };
globalThis.fetch = async (path) => ({ ok: true, json: async () => JSON.parse(readFileSync(new URL(`../../site${path}`, import.meta.url), "utf8")) });
const { loadItems, ready, unique } = await import("../../site/words.js");

test("einzigartige Items: Spannen bleiben stehen, der Text ist deutsch", async () => {
  await Promise.all([ready(), loadItems()]);
  const sword = unique("Shiversting");
  assert.equal(sword.base, "Bastard Sword");
  assert.equal(sword.level, 5);
  assert.match(sword.implicits[0], /Arktischer Wirbelsturm/);
  assert.match(sword.mods[0], /60–90 ?% .*physischer Schaden/);
  assert.equal(unique("constructor"), undefined);
  assert.ok(Object.keys(JSON.parse(readFileSync(new URL("../../site/data/uniques.json", import.meta.url), "utf8"))).every((name) => ![...unique(name).implicits, ...unique(name).mods].some((row) => /7\d{4}|\{/.test(row))));
});
