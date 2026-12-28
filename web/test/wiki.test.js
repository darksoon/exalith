import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";
import { GROUPS, dictionary, load, pages, parse } from "../tools/wiki.mjs";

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
