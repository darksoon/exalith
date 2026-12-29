import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { GROUPS, dictionary, load, pages, parse } from "../tools/wiki.mjs";
import { Plan, decode } from "../../site/plan.js";

const articles = load();
const built = new Map(pages(articles, dictionary()));
const site = (path) => new URL(`../../site/${path}`, import.meta.url);

test("jeder Artikel baut in beiden Sprachen und hat dieselbe Gliederung", () => {
  assert.equal(built.size, 2 * (articles.length + 1));
  const shape = (text) => ["<h2", "<h3", "<li", "<tr", "<aside"].map((tag) => text.split("<article>")[1].split("<footer>")[0].split(tag).length);
  for (const { slug } of articles) assert.deepEqual(shape(built.get(`wiki/${slug}/index.html`)), shape(built.get(`en/wiki/${slug}/index.html`)), slug);
  for (const group of GROUPS) assert.ok(articles.some((one) => one.group === group), group);
});

test("keine Platzhalter, keine doppelten Reihenfolgen, Ziele auf unserer Seite gibt es", () => {
  assert.equal(new Set(articles.map((one) => `${one.group} ${one.order}`)).size, articles.length);
  for (const [path, text] of built) {
    assert.doesNotMatch(text, /<td[^>]*>-+<|undefined|\[object|\?\?|\{[A-Z]/, path);
    for (const [, id] of text.matchAll(/href="#([^"]+)"/g)) assert.ok(text.includes(`id="${id}"`), `${path}: #${id}`);
    for (const [, slug] of text.matchAll(/href="(?:\/en)?\/wiki\/([a-z-]+)\/"/g)) assert.ok(built.has(`wiki/${slug}/index.html`), `${path}: ${slug}`);
  }
});

test("Kampagne und Wörterbuch kommen aus den Spieldaten", () => {
  assert.match(built.get("wiki/campaign/index.html"), /\+30 zu Wille/);
  assert.match(built.get("en/wiki/glossary/index.html"), /Energieschild/);
});

test("Fehler im Artikel brechen den Bau ab", () => {
  const broken = (text) => pages([parse("x", `---\ngroup: start\norder: 1\nde: A | B\nen: A | B\n---\n\n=== de\n${text}\n=== en\nok\n`)], dictionary());
  assert.throws(() => broken("{Gibt Es Nicht}"), /Name unbekannt/);
  assert.throws(() => broken("[[fehlt]]"), /Artikel fehlt/);
  assert.throws(() => broken("| a | b |\n| c |"), /Tabelle ungleich/);
  assert.throws(() => broken("{The Arbiter of Ash|dem Unsinn}"), /Beugung passt nicht/);
  assert.match(broken("{The Arbiter of Ash|dem Richter der Asche}")[1][1], /dem Richter der Asche/);
  assert.match(broken("<script>")[1][1], /&lt;script&gt;/);
});

test("Sitemap kennt jede Wiki-Seite", () => {
  const map = readFileSync(site("sitemap.xml"), "utf8");
  for (const path of built.keys()) assert.ok(map.includes(`<loc>https://exalith.sven-neurath.de/${path.replace("index.html", "")}</loc>`), path);
  assert.ok(existsSync(site("wiki.css")) && existsSync(site("wiki.js")));
});

test("Skillungen der Klassen sind im Planer gültig und bezahlbar", () => {
  const read = (path) => JSON.parse(readFileSync(new URL(`../../${path}`, import.meta.url), "utf8"));
  const tree = read("site/data/tree.json");
  // Punkte aus Stufen und Kampagne, dazu die Aszendenzpunkte.
  const budget = { 20: [23, 0], 40: [47, 4], 65: [88, 6], 85: [108, 8] };
  for (const [slug, list] of Object.entries(read("web/wiki/stages.json"))) {
    for (const stage of list) {
      const from = decode(stage.plan);
      assert.ok(from, `${slug} ${stage.level}: Link kaputt`);
      const plan = new Plan(tree);
      plan.load(from);
      const sum = plan.count();
      const where = `${slug} ${stage.level}: ${sum.points} Punkte, ${sum.ascendancy} Aszendenz`;
      assert.equal(`class-${plan.className.toLowerCase()}`, slug);
      assert.ok(sum.points > 15 && sum.points <= budget[stage.level][0], where);
      assert.ok(sum.ascendancy <= budget[stage.level][1], where);
      assert.equal([...plan.taken.keys()].filter((i) => !plan.reach().has(i) && !plan.free.has(tree.nodes[i][0])).length, 0, `${where}, nicht verbunden`);
      assert.equal(stage.gems.length - 1 <= 5 && new Set(stage.gems).size, stage.gems.length, where);
    }
  }
});
