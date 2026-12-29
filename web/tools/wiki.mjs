// Baut das Wiki: web/wiki/*.md -> site/wiki/ und site/en/wiki/. wrangler ruft das vor jedem Start auf.
//
// Aufbau eines Artikels: Kopf mit `group`, `order`, `de: Titel | Beschreibung`, `en: …`, `sources: Adressen`,
// danach `=== de` und `=== en` mit dem Text. Erlaubt sind ## und ###, "- ", "1. ", "> " (Merkkasten), Tabellen mit |,
// **fett**, [[artikel]] oder [[artikel|Text]] und {English Name}: Der offizielle Name in der Sprache der Seite.
// Gebeugt schreibt man ihn als {English Name|dem gebeugten Namen}; der Stamm muss zum offiziellen Namen passen.
// Unbekannte Namen und Artikel brechen den Bau ab, damit nie ein erfundener Name online geht.
import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { layout, raw, html } from "../pages.js";
import { className, t } from "../text.js";
import { ACTS } from "../../site/acts.js";

const root = new URL("../../", import.meta.url);
const json = (path) => JSON.parse(readFileSync(new URL(path, root), "utf8"));
export const GROUPS = ["start", "classes", "level", "build", "gear", "atlas", "mechanics", "tricks"];

export function dictionary() {
  const names = new Map();
  const add = (en, de) => en && de && !names.has(en) && names.set(en, de);
  for (const [en, de] of Object.entries(json("web/wiki/names.json"))) add(en, de);
  const { classes, ascendancies } = json("site/data/tree.json");
  for (const en of [...Object.keys(classes), ...ascendancies.map((one) => one.n)]) add(en, className(en, "de"));
  const [gemsDe, gemsEn] = ["de", "en"].map((code) => json(`site/data/gems-${code}.json`));
  for (const [en, id] of Object.entries(gemsEn.names)) add(en, gemsDe.gems[id]?.n);
  for (const [en, de] of Object.entries(json("site/data/de.json").names)) add(en, de);
  const [atlasDe, atlasEn] = ["de", "en"].map((code) => json(`site/data/atlas-${code}.json`));
  atlasEn.forEach((tree, i) => tree.nodes.forEach((node, k) => add(node[4], atlasDe[i].nodes[k][4])));
  const [wordsDe, wordsEn] = ["de", "en"].map((code) => json(`site/data/words-${code}.json`));
  for (const [id, [en]] of Object.entries(wordsEn)) add(en, wordsDe[id]?.[0]);
  return names;
}

export function parse(slug, text) {
  const [, head, de, en] = /^---\n([\s\S]+?)\n---\n+=== de\n([\s\S]+?)\n=== en\n([\s\S]+)$/.exec(text) ?? [];
  if (!en) throw new Error(`${slug}: Aufbau stimmt nicht`);
  const meta = Object.fromEntries(head.split("\n").map((line) => [line.slice(0, line.indexOf(":")), line.slice(line.indexOf(":") + 1).trim()]));
  const [titles, leads] = [0, 1].map((i) => ["de", "en"].map((lang) => meta[lang]?.split(" | ")[i]?.trim()));
  if (!GROUPS.includes(meta.group) || [...titles, ...leads].some((one) => !one)) throw new Error(`${slug}: Kopf unvollständig`);
  return { slug, group: meta.group, order: Number(meta.order), title: { de: titles[0], en: titles[1] }, lead: { de: leads[0], en: leads[1] }, sources: (meta.sources ?? "").split(/\s+/).filter(Boolean), body: { de, en } };
}

// Tabellen aus den Spieldaten: `@acts` (dauerhafte Belohnungen der Kampagne) und `@glossary` (offizielle Begriffe).
const GLOSSARY = ["Accuracy", "Ailments", "AilmentThreshold", "Armour", "ArmourBreak", "Attributes", "Augment", "Aura", "Bleeding", "Blind", "Block", "Chain", "Channelling", "Charm", "Chill", "Combo", "Conversion", "Corrupted", "Critical", "CullingStrike", "Curse", "Deflect", "Electrocute", "EnergyShield", "ESRecharge", "Evasion", "Exposure", "Flammability", "Flask", "Fork", "Freeze", "Guard", "HeavyStun", "Herald", "Hit", "Ignite", "Leech", "LineageSupports", "LowLife", "Mark", "MaximumResistances", "Meta", "Minion", "Overkill", "Penetration", "Persistent", "Pierce", "Pinned", "Poison", "Presence", "Quality", "Rage", "Recently", "Recoup", "Remnant", "Reservation", "Resistances", "Rune", "Shock", "Slow", "Spirit", "Sprint", "StunThreshold", "SupportGem", "Thorns", "Totem", "Trigger", "Ward", "WeaponSets", "Withered"];
const plain = (text) => text.replace(/\[([^\]|]+)(?:\|([^\]]+))?\]/g, (_, id, shown) => shown ?? id);
const STAGES = json("web/wiki/stages.json");
const fail = (what) => { throw new Error(what); };
const TABLES = {
  acts(lang) {
    const i = lang === "en" ? 1 : 0;
    const head = [["Akt", "Act"], ["Wo", "Where"], ["Von", "From"], ["Belohnung", "Reward"]].map((one) => one[i]);
    return [head, ACTS.map((one) => [String(one.act), one.area[i], one.source[i], one.choices ? `${one.reward[i]}: ${one.choices.map((choice) => choice.text[i]).join(i ? " or " : " oder ")}` : one.reward[i]])];
  },
  // Etappen einer Klasse; die Zahlen schreibt web/tools/stages.mjs.
  stages(lang, slug, names) {
    const [en, base] = lang === "en" ? [true, "/en"] : [false, ""];
    const name = (one) => (en ? one : names.get(one)) ?? null;
    const number = (value) => value.toLocaleString(en ? "en" : "de");
    const list = STAGES[slug];
    if (!list) return null;
    return [en ? ["Level", "Skill", "Supports", "Boss damage per second", "EHP", "Tree"] : ["Stufe", "Fertigkeit", "Unterstützungen", "Schaden am Boss pro Sekunde", "EHP", "Baum"], list.map((one) => {
      const [skill, ...supports] = one.gems.map((gem) => name(gem) ?? fail(`${slug}: Gemme unbekannt: ${gem}`));
      return [String(one.level), skill, supports.join(", "), number(one.boss), number(one.ehp), html`<a href="${base}/planner/#${one.plan}">${en ? "View tree" : "Baum ansehen"}</a>`];
    })];
  },
  glossary(lang) {
    const [own, other] = [lang, lang === "en" ? "de" : "en"].map((code) => json(`site/data/words-${code}.json`));
    const head = lang === "en" ? ["Term", "German", "Meaning"] : ["Begriff", "Englisch", "Bedeutung"];
    return [head, GLOSSARY.map((id) => [own[id][0], other[id][0], plain(own[id][1].split("\n\n")[0].replace(/\n/g, " "))]).sort((a, b) => a[0].localeCompare(b[0], lang))];
  },
};
// Ab drei Spalten steht auf dem Handy jede Zeile als Block; `data-label` ersetzt dort die Kopfzeile.
const table = (head, rows) => {
  const labels = head.map((cell) => [cell].flat().map(String).join("").replace(/<[^>]+>/g, ""));
  return html`<div class="scroll${head.length > 2 ? " stack" : ""}" tabindex="0" role="region" aria-label="${labels.filter(Boolean).join(", ")}"><table><thead><tr>${head.map((cell) => html`<th scope="col">${cell}</th>`)}</tr></thead><tbody>${rows.map((row) => html`<tr>${row.map((cell, i) => (i ? html`<td data-label="${labels[i]}">${cell}</td>` : html`<th scope="row">${cell}</th>`))}</tr>`)}</tbody></table></div>`;
};

export const anchor = (text) => text.toLowerCase().replace(/ä/g, "ae").replace(/ö/g, "oe").replace(/ü/g, "ue").replace(/ß/g, "ss").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

export function render(article, lang, articles, names) {
  const base = lang === "en" ? "/en/wiki/" : "/wiki/";
  const problem = (what) => { throw new Error(`${article.slug} (${lang}): ${what}`); };
  const named = (text) => text.replace(/\{([^{}|\n]+)(?:\|([^{}|\n]+))?\}/g, (_, en, bent) => {
    const de = names.get(en) ?? problem(`Name unbekannt: ${en}`);
    const stems = de.split(/[ -]/).filter((word) => /^[A-ZÄÖÜ]/.test(word) && !/^(Der|Die|Das)$/.test(word)).map((word) => word.slice(0, 5));
    if (bent && !stems.every((stem) => bent.includes(stem))) problem(`Beugung passt nicht zu ${de}: ${bent}`);
    return lang === "de" ? bent ?? de : en;
  }).replace(/(\d) %/g, "$1\u00a0%");
  const inline = (text) => {
    const out = [];
    let at = 0;
    const full = named(text);
    for (const found of full.matchAll(/\*\*([^*]+)\*\*|\[\[([a-z0-9-]+|\/[a-z/]+\/)(?:\|([^\]]+))?\]\]/g)) {
      out.push(full.slice(at, found.index));
      const page = found[2]?.startsWith("/");
      const target = found[2] && !page && (articles.find((one) => one.slug === found[2]) ?? problem(`Artikel fehlt: ${found[2]}`));
      out.push(page ? html`<a href="${lang === "en" ? "/en" : ""}${found[2]}">${found[3] ?? problem(`Linktext fehlt: ${found[2]}`)}</a>` : target ? html`<a href="${base}${target.slug}/">${found[3] ?? target.title[lang]}</a>` : html`<strong>${found[1]}</strong>`);
      at = found.index + found[0].length;
    }
    out.push(full.slice(at));
    if (/\*\*|\[\[|\]\]|[{}]/.test(out.filter((one) => typeof one === "string").join(""))) problem(`Auszeichnung kaputt: ${text.slice(0, 80)}`);
    return out;
  };
  const headings = [];
  const parts = article.body[lang].trim().split(/\n{2,}/).map((block) => {
    const lines = block.split("\n");
    const heading = /^(##|###) (.+)$/.exec(lines[0]);
    if (heading) {
      if (lines.length > 1) problem(`Leerzeile nach Überschrift fehlt: ${lines[0]}`);
      const text = named(heading[2]);
      const id = anchor(text);
      if (heading[1] === "##") headings.push([id, text]);
      return heading[1] === "##" ? html`<h2 id="${id}">${text}</h2>` : html`<h3>${text}</h3>`;
    }
    if (lines.every((line) => line.startsWith("- "))) return html`<ul>${lines.map((line) => html`<li>${inline(line.slice(2))}</li>`)}</ul>`;
    if (lines.every((line) => /^\d+\. /.test(line))) return html`<ol>${lines.map((line) => html`<li>${inline(line.replace(/^\d+\. /, ""))}</li>`)}</ol>`;
    if (lines.every((line) => line.startsWith("> "))) return html`<aside>${lines.map((line) => html`<p>${inline(line.slice(2))}</p>`)}</aside>`;
    if (lines.every((line) => line.startsWith("|"))) {
      const [head, ...rows] = lines.filter((line) => !/^[|\s-]+$/.test(line)).map((line) => line.replace(/^\||\|$/g, "").split(/\|(?![^[\]]*\]\]|[^{}]*\})/).map((cell) => cell.trim()));
      if (rows.some((row) => row.length !== head.length)) problem(`Tabelle ungleich: ${lines[0]}`);
      return table(head.map(inline), rows.map((row) => row.map(inline)));
    }
    if (/^@\w+$/.test(block)) return table(...(TABLES[block.slice(1)]?.(lang, article.slug, names) ?? problem(`Tabelle unbekannt: ${block}`)));
    if (lines.some((line) => /^(- |> |\||#|\d+\. )/.test(line))) problem(`gemischter Block: ${lines[0].slice(0, 60)}`);
    return html`<p>${inline(lines.join(" "))}</p>`;
  });
  return { parts, headings };
}

const host = (url) => new URL(url).hostname.replace(/^www\./, "");

export function pages(articles, names) {
  const sorted = [...articles].sort((a, b) => GROUPS.indexOf(a.group) - GROUPS.indexOf(b.group) || a.order - b.order);
  const out = [];
  for (const lang of ["de", "en"]) {
    const base = lang === "en" ? "/en/wiki/" : "/wiki/";
    const grouped = GROUPS.map((group) => [group, sorted.filter((one) => one.group === group)]).filter(([, list]) => list.length);
    const menu = (here) => html`<nav class="menu" aria-label="${t("wiki", lang)}"><details${here ? "" : raw(" open")}><summary>${t("wikiAll", lang)}</summary>${grouped.map(([group, list]) => html`<h2>${t(`wiki_${group}`, lang)}</h2><ul>${list.map((one) => html`<li><a href="${base}${one.slug}/"${one.slug === here ? raw(' aria-current="page"') : ""}>${one.title[lang]}</a></li>`)}</ul>`)}</details></nav>`;
    const rendered = new Map(sorted.map((one) => [one.slug, render(one, lang, sorted, names)]));
    out.push([`${lang === "en" ? "en/" : ""}wiki/index.html`, layout({
      lang, path: "/wiki/", title: t("wikiTitle", lang), desc: t("wikiLead", lang), index: true, scripts: ["/wiki.js"], page: "wiki start",
      body: html`<section class="in head"><h1>${t("wikiTitle", lang)}</h1><p>${t("wikiLead", lang)}</p>
<label class="find"><span>${t("wikiFind", lang)}</span><input type="search" id="find" autocomplete="off" placeholder="${t("wikiHint", lang)}"></label><p class="status" id="found" role="status"></p></section>
${grouped.map(([group, list]) => html`<section class="in topic"><h2>${t(`wiki_${group}`, lang)}</h2><ul>${list.map((one) => html`<li data-words="${[one.title.de, one.title.en, one.lead[lang], ...rendered.get(one.slug).headings.map(([, text]) => text)].join(" ").toLowerCase()}"><a href="${base}${one.slug}/">${one.title[lang]}</a><p>${one.lead[lang]}</p></li>`)}</ul></section>`)}`,
    })]);
    sorted.forEach((one, i) => {
      const { parts, headings } = rendered.get(one.slug);
      const [before, after] = [sorted[i - 1], sorted[i + 1]];
      out.push([`${lang === "en" ? "en/" : ""}wiki/${one.slug}/index.html`, layout({
        lang, path: `/wiki/${one.slug}/`, title: one.title[lang], desc: one.lead[lang], index: true, scripts: ["/wiki.js"], page: "wiki",
        body: html`<div class="in wikigrid">${menu(one.slug)}<article><p class="crumb"><a href="${base}">${t("wiki", lang)}</a> › ${t(`wiki_${one.group}`, lang)}</p><h1>${one.title[lang]}</h1><p class="intro">${one.lead[lang]}</p>
${headings.length > 2 ? html`<nav class="toc" aria-label="${t("wikiToc", lang)}"><ul>${headings.map(([id, text]) => html`<li><a href="#${id}">${text}</a></li>`)}</ul></nav>` : ""}
${parts}
<footer><p class="small">${t("wikiState", lang)}</p>${one.sources.length ? html`<p class="small">${t("wikiSources", lang)} ${one.sources.map((url, k) => html`${k ? ", " : ""}<a href="${url}" rel="noopener noreferrer" target="_blank">${host(url)}</a>`)}</p>` : ""}
<p class="turn">${before ? html`<a href="${base}${before.slug}/" rel="prev"><small>${t("wikiBefore", lang)}</small>${before.title[lang]}</a>` : raw("<span></span>")}${after ? html`<a href="${base}${after.slug}/" rel="next"><small>${t("wikiAfter", lang)}</small>${after.title[lang]}</a>` : ""}</p></footer></article></div>`,
      })]);
    });
  }
  return out;
}

export const load = () => readdirSync(new URL("web/wiki/", root)).filter((name) => name.endsWith(".md")).map((name) => parse(name.slice(0, -3), readFileSync(new URL(`web/wiki/${name}`, root), "utf8")));

if (process.argv[1] && import.meta.url === new URL(`file://${process.argv[1]}`).href) {
  const built = pages(load(), dictionary());
  for (const dir of ["site/wiki/", "site/en/wiki/"]) rmSync(new URL(dir, root), { recursive: true, force: true });
  for (const [path, text] of built) {
    mkdirSync(new URL(`site/${path}`, root).pathname.replace(/[^/]+$/, ""), { recursive: true });
    writeFileSync(new URL(`site/${path}`, root), text);
  }
  console.log(`Wiki: ${built.length} Seiten`);
}
