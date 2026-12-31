import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { CHAOS, DIVINE, EX, calm, convert, parse, row, slug, unitOf } from "../../site/marketmath.js";
import { collect, hour, leagues, prices, roll, slotAt, together } from "../market.js";

const id = (one) => `Metadata/Items/Currency/${one}`;
const market = (league, a, va, b, vb) => ({ league, market_pair: [id(a), id(b)], volume_traded: { [id(a)]: va, [id(b)]: vb } });
const digest = (more = [], divine = 300) => ({ markets: [market("Neu", EX, divine * 10, DIVINE, 10), market("Neu", EX, 2000, CHAOS, 100), market("HC Neu", EX, 1000, DIVINE, 10), market("Standard", EX, 1, DIVINE, 1), ...more] });

// So viel von D1, wie hier gebraucht wird, auf echtem SQLite.
function database() {
  const db = new DatabaseSync(":memory:");
  db.exec(readFileSync(new URL("../migrations/0006_prices.sql", import.meta.url), "utf8"));
  const prepare = (sql) => {
    const bound = (values) => ({ all: async () => ({ results: db.prepare(sql).all(...values) }), first: async () => db.prepare(sql).get(...values) ?? null, run: () => db.prepare(sql).run(...values) });
    return { ...bound([]), bind: (...values) => bound(values) };
  };
  return { prepare, batch: async (list) => list.map((one) => one.run()) };
}

test("die laufende Liga findet sich selbst, private und Dauerligen zählen nicht", () => {
  assert.deepEqual(leagues(digest()), { sc: "Neu", hc: "HC Neu" });
  assert.deepEqual(leagues({ markets: [...Array(9).fill({ league: "Runde (PL123)" }), ...Array(9).fill({ league: "Standard" }), { league: "Neu" }] }), { sc: "Neu", hc: "HC Neu" });
  assert.equal(leagues({ markets: [] }), null);
});

test("ein Kurs ist der des mittleren Stücks, Vertipper und Kleinkram zählen nicht", () => {
  const goods = together([hour(digest([
    market("Neu", EX, 100, "Rune", 50), market("Neu", CHAOS, 5, "Rune", 10), market("Neu", DIVINE, 1, "Rune", 500),
    market("Neu", EX, 5, "Selten", 1), market("Standard", EX, 900, "Fremd", 1),
  ]), "Neu")]);
  // 50 Stück zu 2 Exalted, 10 zu 10 (5 Chaos zu 20), und die eine Göttliche für 500 Runen fällt weg.
  assert.deepEqual(goods, { Rune: [2, 200], [DIVINE]: [300, 3000], [CHAOS]: [20, 2000] });
  assert.equal(hour({ markets: [] }, "Neu"), null);
});

test("die Übersicht läuft mit und beginnt in einer neuen Liga von vorn", () => {
  let data = null;
  for (let at = 0; at < 70; at++) data = roll(data, "Neu", at * 3, at % 2 ? { a: [at, 10] } : { a: [at, 10], b: [1, 1] });
  assert.equal(data.goods.a[0].length, 57);
  assert.deepEqual([data.goods.a[0].at(-1), data.goods.a[1].length, data.goods.b[0].at(-1)], [69, 8, null]);
  assert.deepEqual(roll(data, "Neuer", 300, { a: [1, 2] }).goods, { a: [[1], [2]] });
});

test("sammeln: jeder Punkt genau einmal, Lücken werden nachgeholt", async () => {
  const db = database();
  const asked = [];
  const get = async (start) => {
    asked.push(start);
    if (start === 101) throw new Error("exchange 404");
    return digest([], start);
  };
  const at = (h) => h * 3_600_000 + 5;
  assert.equal(await collect(db, at(103), get), 1);
  assert.deepEqual(asked, [101, 100, 99]);
  assert.equal(await collect(db, at(104), get), 0);
  assert.equal(await collect(db, at(109), get), 2);
  const points = await (await prices(`/api/prices/${DIVINE}`, null, db)).text();
  // Umsatz: zehn Göttliche je geladener Stunde.
  assert.deepEqual(parse(points), [[102, 100, 1990], [105, 104, 3090], [108, 107, 3180]]);
  const view = await (await prices("/api/prices", "sc", db)).json();
  assert.deepEqual([view.league, view.hour, view.goods[DIVINE][0]], ["Neu", 108, [100, 104, 107]]);
  assert.equal((await (await prices("/api/prices", "hc", db)).json()).league, "HC Neu");
  for (const path of ["/api/prices/Nichts", "/api/prices/a'b", "/api/prices/%E0%A4", "/api/pricesx"]) assert.equal(await prices(path, "sc", db), null);
});

test("fehlende Stunden verschieben den Verlauf nicht und halten ihn nicht auf", async () => {
  const db = database();
  const at = (h) => h * 3_600_000;
  const without = (from, to) => async (start) => {
    if (start >= from && start < to) throw new Error("exchange 404");
    return digest([], start);
  };
  await collect(db, at(102), without(0, 0));
  // 102 bis 104 gibt es nie: der Punkt bleibt leer.
  assert.equal(await collect(db, at(108), without(102, 105)), 1);
  let view = await (await prices("/api/prices", "sc", db)).json();
  assert.deepEqual([view.hour, view.goods[DIVINE][0]], [108, [101, null, 107]]);
  assert.equal(view.goods[DIVINE][1][1], 0);
  // Zwei Tage Ausfall am Stück.
  for (let now = 111; now <= 162; now += 3) await collect(db, at(now), without(108, 156)).catch(() => {});
  view = await (await prices("/api/prices", "sc", db)).json();
  assert.deepEqual([view.hour, view.goods[DIVINE][0].length], [162, 21]);
});

test("ohne eine einzige Stunde wird nichts geschrieben", async () => {
  const db = database();
  const none = async () => { throw new Error("exchange 503"); };
  await assert.rejects(slotAt(102, none), /503/);
  await assert.rejects(collect(db, 102 * 3_600_000, none), /503/);
  assert.equal(await prices("/api/prices", "sc", db), null);
});

test("Teures zählt in Göttlichen, auch bei der Veränderung", () => {
  const divines = [...Array(9)].map((_, i) => 100 + i * 25);
  const steady = row("Spiegel", [divines.map((one) => one * 10), [5, 5]], divines);
  assert.deepEqual([steady.unit, steady.now, steady.day, steady.week, steady.volume], [DIVINE, 10, 0, null, 10]);
  assert.equal(row(DIVINE, [divines, []], divines).unit, EX);
  assert.equal(row(DIVINE, [divines, []], divines).day, 2);
  // Später dazugekommen: gleiche Zeit, nicht gleiche Stelle.
  assert.deepEqual(row("Neu", [[600, 900], []], divines).line, [600 / 275, 3]);
  assert.equal(row("Alt", [[5, ...Array(9).fill(null)], []], divines), null);
  assert.equal(unitOf(5, null, "x"), EX);
});

test("ein Mondpreis fällt weg, ein echter Anstieg bleibt", () => {
  assert.deepEqual(calm([1, 1.1, null, 1, 1.2, 300]), [1, 1.1, null, 1, 1.2, null]);
  assert.deepEqual(calm([1, 90, 1, 1, 0.01, 1, 1]), [1, null, 1, 1, null, 1, 1]);
  const rising = [10, 18, 30, 50, 80, 120, 170, 230];
  assert.deepEqual(calm(rising), rising);
  assert.deepEqual(calm([1, 90]), [1, 90]);
});

test("umgerechnet wird mit dem Kurs derselben Zeit", () => {
  assert.deepEqual(convert([[3, 10, 1], [6, 40, 1], [9, 60, 1]], [[6, 20], [9, 30]]), [[6, 2, 1], [9, 2, 1]]);
  assert.equal(slug("Mórrigan's Insight"), "morrigans-insight");
  assert.equal(slug("Uncut Skill Gem (Level 16)"), "uncut-skill-gem-level-16");
});

test("jede Ware hat Namen, Gruppe und ein Bild, das es gibt", () => {
  const goods = JSON.parse(readFileSync(new URL("../../site/data/goods.json", import.meta.url), "utf8"));
  const groups = new Set(["currency", "omen", "essence", "rune", "gem", "emotion", "key"]);
  for (const [one, [en, de, picture, group]] of Object.entries(goods)) {
    assert.ok(/^[\w%-]+$/.test(encodeURIComponent(one)) && en && de && groups.has(group), one);
    if (picture) assert.ok(readFileSync(new URL(`../../site/items/${picture}.webp`, import.meta.url)).length, one);
  }
  assert.deepEqual(goods[DIVINE].slice(0, 2), ["Divine Orb", "Göttliche Sphäre"]);
});
