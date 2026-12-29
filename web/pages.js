// HTML der Build-Seiten. Alles, was von Leuten kommt, geht durch `html` und wird dabei maskiert.
import { ACTS, CHOICES } from "../site/acts.js";
import { bare, blocks } from "../site/markup.js";
import { video } from "../site/video.js";
import { MOST } from "./guide.js";
import { BASE_CLASSES, PATCH, REASONS, RULES, TAGS, className, date, number, pick, reason, t, tag, who } from "./text.js";

export const SITE = "https://exalith.sven-neurath.de";
const ENTITIES = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };

class Safe {
  constructor(text) {
    this.text = text;
  }
}
const safe = (value) =>
  value instanceof Safe ? value.text
  : Array.isArray(value) ? value.map(safe).join("")
  : value === false || value == null ? ""
  : String(value).replace(/[&<>"']/g, (c) => ENTITIES[c]);
export const html = (parts, ...values) => new Safe(parts.reduce((all, part, i) => all + safe(values[i - 1]) + part));
export const raw = (text) => new Safe(text);
const root = (lang) => (lang === "en" ? "/en" : "");

const CHANNELS = [
  ["YouTube", /(^|\.)youtube\.com$|^youtu\.be$/], ["Twitch", /(^|\.)twitch\.tv$/], ["Discord", /^discord\.(gg|com)$/], ["X", /^(www\.)?(x|twitter)\.com$/],
  ["Bluesky", /^bsky\.app$/], ["TikTok", /(^|\.)tiktok\.com$/], ["Instagram", /(^|\.)instagram\.com$/], ["Reddit", /(^|\.)reddit\.com$/],
  ["Patreon", /(^|\.)patreon\.com$/], ["Ko-fi", /^ko-fi\.com$/], ["GitHub", /^github\.com$/],
];
// Nur https zu bekannten Kanälen, sonst null.
export function channel(text) {
  let url;
  try {
    url = new URL(text);
  } catch {
    return null;
  }
  if (url.protocol !== "https:" || url.username || url.password || url.port || url.href.length > 200) return null;
  const found = CHANNELS.find(([, host]) => host.test(url.hostname));
  return found ? { name: found[0], url: url.href } : null;
}

const outside = (url, text) => html`<a href="${url}" rel="nofollow ugc noopener noreferrer" target="_blank">${text}</a>`;
const channels = (links) => links.map(channel).filter(Boolean).map((link) => outside(link.url, link.name));
const paragraphs = (text) => text.split(/\n{2,}/).filter((part) => part.trim()).map((part) => html`<p>${part.split("\n").map((line, i) => html`${i ? raw("<br>") : ""}${line}`)}</p>`);

// Text mit Überschriften, Listen und Verweisen. `level` ist die Ebene seiner Überschriften.
const parts = (list) => list.map((one) => (one.bold !== undefined ? html`<strong>${one.bold}</strong>` : one.ref !== undefined ? html`<span class="ref" data-ref="${one.ref}">${one.ref}</span>` : one.text));
const rich = (text, level = 3) => blocks(text ?? "").map((block) =>
  block.kind === "heading" ? html`${raw(`<h${level}>`)}${parts(block.parts)}${raw(`</h${level}>`)}`
  : block.kind === "list" ? html`<ul>${block.lines.map((line) => html`<li>${parts(line)}</li>`)}</ul>`
  : html`<p>${block.lines.map((line, i) => html`${i ? raw("<br>") : ""}${parts(line)}`)}</p>`);

// Ein Link, aus dem film.js beim Klick den Player macht.
const film = ({ url, title }, lang) => {
  const found = video(url);
  return found && html`<div class="film"><a href="${found.url}" data-film rel="nofollow ugc noopener noreferrer" target="_blank"><b>${title || (found.kind === "channel" ? `${found.name}: ${t("stream", lang)}` : t("watch", lang))}</b><small>${t("watchNote", lang)} ${found.site}.</small></a></div>`;
};

const both = (pair, lang) => pick(pair, lang);
const place = (one, lang) => html`${both(one.source, lang)}${both(one.source, lang) === both(one.area, lang) ? "" : html`, <span class="area">${both(one.area, lang)}</span>`}`;

export function acts(lang) {
  const tick = (one, text) => html`<label class="tick"><input type="checkbox" value="${one.id}"><span><b>${text}</b><small>${place(one, lang)}</small></span></label>`;
  return layout({
    lang, path: "/acts/", title: t("actsTitle", lang), desc: t("actsLead", lang), index: true, scripts: ["/checklist.js"], page: "acts",
    body: html`<section class="in head"><h1>${t("actsTitle", lang)}</h1><p>${t("actsLead", lang)}</p></section>
<section class="in"><ol class="road" id="road">${[1, 2, 3, 4, 5, 6].map((act) => html`<li><h2>${t("act", lang)} ${act}</h2>${ACTS.filter((one) => one.act === act).map((one) =>
      html`<div class="k-${one.kind}">${tick(one, both(one.reward, lang))}${one.choices ? html`<div class="pick"><p>${t("choose", lang)}:</p><ul>${one.choices.map((choice) => html`<li>${both(choice.text, lang)}</li>`)}</ul></div>` : ""}</div>`)}</li>`)}</ol>
<p class="small">${t("actsNote", lang)}</p><p><button class="plainlink" id="reset">${t("actsReset", lang)}</button></p></section>`,
  });
}

const ATLAS = [["Main", "atlasMain"], ["Breach", "atlasBreach"], ["Ritual", "atlasRitual"], ["Delirium", "atlasDelirium"], ["Abyss", "atlasAbyss"], ["Expedition", "atlasExpedition"], ["Incursion", "atlasIncursion"]];

export function atlas(lang) {
  return layout({
    lang, path: "/atlas/", title: t("atlasTitle", lang), desc: t("atlasLead", lang), index: true, scripts: ["/atlas.js"], page: "atlas",
    body: html`<section class="in head"><h1>${t("atlasTitle", lang)}</h1><p>${t("atlasLead", lang)}</p></section>
<section class="in"><div id="trees" class="phases" role="group" aria-label="${t("atlasTrees", lang)}">${ATLAS.map(([id, key]) => html`<button type="button" data-tree="${id}" aria-pressed="${id === "Main" ? "true" : "false"}">${t(key, lang)} <small></small></button>`)}</div>
<div id="goals" class="goals" role="group" aria-label="${t("atlasGoal", lang)}" hidden><span>${t("atlasGoal", lang)}</span>${["maps", "bosses", "chests"].map((id) => html`<button type="button" data-goal="${id}" aria-pressed="${id === "maps" ? "true" : "false"}">${t(`atlas_${id}`, lang)}</button>`)}</div></section>
<section class="in atlasgrid"><div id="atlas"><p class="status" id="state" role="status">${t("atlasLoading", lang)}</p></div>
<div class="atlasside"><article id="next" aria-live="polite" hidden></article><h2>${t("atlasThen", lang)}</h2><ol id="steps"></ol></div></section>
<section class="in"><p class="small">${t("atlasNote", lang)}</p><p><button class="plainlink" id="reset">${t("atlasReset", lang)}</button></p></section>`,
  });
}

const GROUPS = ["all", "currency", "omen", "essence", "rune", "gem", "emotion", "key"];
export function prices(lang) {
  const button = (value, text, pressed) => html`<button type="button" value="${value}" aria-pressed="${pressed ? "true" : "false"}">${text}</button>`;
  return layout({
    lang, path: "/prices/", title: t("pricesTitle", lang), desc: t("pricesLead", lang), index: true, scripts: ["/prices.js"], page: "market",
    body: html`<section class="in head"><h1>${t("pricesTitle", lang)}</h1><p>${t("pricesLead", lang)}</p><p id="state" role="status"></p>
<div id="leagues" class="phases" role="group" aria-label="${t("pricesLeague", lang)}">${button("sc", "Softcore", true)}${button("hc", "Hardcore")}</div></section>
<div id="market" hidden><section class="in"><div id="detail"><h2 id="good" tabindex="-1"></h2><p id="now"></p><p id="since"></p>
<div class="switches"><div id="ranges" class="phases" role="group" aria-label="${t("pricesRange", lang)}">${[7, 30].map((days) => button(days, html`${days} ${t("pricesDays", lang)}`))}${button("all", t("pricesAll", lang), true)}</div><div id="units" class="phases" role="group" aria-label="${t("pricesUnit", lang)}"></div></div>
<div id="chart"></div><div id="history"><details><summary>${t("stashTable", lang)}</summary><table><thead><tr><th>${t("stashDay", lang)}</th><th>${t("pricesLast", lang)}</th><th>${t("pricesLow", lang)}</th><th>${t("pricesHigh", lang)}</th></tr></thead><tbody id="table"></tbody></table></details></div></div></section>
<section class="in" id="list"><h2>${t("pricesList", lang)}</h2>
<div class="pickers"><input id="find" type="search" placeholder="${t("pricesFind", lang)}" aria-label="${t("pricesFind", lang)}" autocomplete="off"><select id="sort" aria-label="${t("stashSort", lang)}">${[["volume", "pricesByVolume"], ["price", "pricesByPrice"], ["up", "pricesUp"], ["down", "pricesDown"], ["name", "stashByName"]].map(([value, key]) => html`<option value="${value}">${t(key, lang)}</option>`)}</select></div>
<div id="groups" class="phases" role="group" aria-label="${t("pricesGroup", lang)}">${GROUPS.map((id) => button(id, t(`prices_${id}`, lang), id === "all"))}</div>
<div id="table-box"><table><thead><tr>${["pricesName", "pricesWeek", "pricesNow", "prices24", "prices7", "pricesVolume"].map((key) => html`<th scope="col">${t(key, lang)}</th>`)}</tr></thead><tbody id="goods"></tbody></table></div>
<p id="none" hidden>${t("stashNone", lang)}</p><p><button class="plainlink" id="more" hidden>${t("pricesMore", lang)}</button></p><p class="small">${t("pricesNote", lang)}</p></section></div>`,
  });
}

// Was der Autor je Akt rät, dazu die festen Belohnungen.
const campaign = (guide, lang) => html`<ol class="road">${[1, 2, 3, 4, 5, 6].map((act) => {
  const here = ACTS.filter((one) => one.act === act && ["bonus", "points"].includes(one.kind));
  return html`<li><h3>${t("act", lang)} ${act}</h3>${guide.acts?.[act] ? html`<div class="own">${rich(guide.acts[act], 4)}</div>` : ""}
${CHOICES.filter((one) => one.act === act && guide.picks?.[one.id]).map((one) => {
    const { pick: chosen, why } = guide.picks[one.id];
    return html`<div class="pick"><p>${place(one, lang)}</p><ul>${one.choices.map((choice) => html`<li${choice.id === chosen ? raw(' class="chosen"') : ""}>${both(choice.text, lang)}</li>`)}</ul>${why ? html`<p class="why">${why}</p>` : ""}</div>`;
  })}
<details class="rest"><summary>${t("dontMiss", lang)}</summary><ul>${here.filter((one) => !guide.picks?.[one.id]).map((one) => html`<li>${both(one.reward, lang)} <small>${place(one, lang)}</small></li>`)}</ul></details></li>`;
})}</ol>`;

const older = (patch) => {
  const [a, b] = [patch, PATCH].map((text) => text.split(".").map((part) => parseInt(part, 10)));
  return a[0] < b[0] || (a[0] === b[0] && a[1] < b[1]);
};

export function layout({ lang, title, desc = "", path, body, index = false, scripts = [], page = "" }) {
  const other = lang === "de" ? "en" : "de";
  return `<!doctype html>\n${html`<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title} · Exalith</title>
<meta name="description" content="${desc}">
${index ? "" : raw('<meta name="robots" content="noindex">')}
<link rel="canonical" href="${SITE}${root(lang)}${path}">
<link rel="alternate" hreflang="de" href="${SITE}${path}">
<link rel="alternate" hreflang="en" href="${SITE}/en${path}">
<meta property="og:title" content="${title}">
<meta property="og:description" content="${desc}">
<meta property="og:image" content="${SITE}/teilen-${lang}.jpg">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#0c0908">
<link rel="icon" href="/favicon.png">
<link rel="preload" href="/fonts/cinzel-latin-700-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/base.css">
<link rel="stylesheet" href="/site.css">
<link rel="stylesheet" href="/builds.css">${page === "try" ? raw('\n<link rel="stylesheet" href="/try.css">') : page === "market" ? raw('\n<link rel="stylesheet" href="/prices.css">') : page === "atlas" ? raw('\n<link rel="stylesheet" href="/atlasmap.css">') : page.startsWith("wiki") ? raw('\n<link rel="stylesheet" href="/wiki.css">') : ""}
</head>
<body class="${page}">
<header class="top">
  <a class="brand" href="${root(lang)}/"><img src="/logo.png" alt="" width="40" height="40"><img class="word" src="/wortmarke.webp" alt="Exalith" width="135" height="22"></a>
  <nav><a href="${root(lang)}/try/">${t("try", lang)}</a><a href="${root(lang)}/builds/">${t("builds", lang)}</a><a href="${root(lang)}/planner/">${t("planner", lang)}</a><a href="${root(lang)}/acts/">${t("acts", lang)}</a><a href="${root(lang)}/atlas/">${t("atlas", lang)}</a><a href="${root(lang)}/prices/">${t("prices", lang)}</a><a href="${root(lang)}/wiki/">${t("wiki", lang)}</a><a href="${root(lang)}/builds/new/">${t("share", lang)}</a><a href="${root(lang)}/account/">${t("account", lang)}</a><a href="${root(other)}${path}" lang="${other}">${t("other", lang)}</a></nav>
</header>
<main>${body}</main>
<footer><div class="in"><p>This product isn't affiliated with or endorsed by Grinding Gear Games in any way.</p>
<p><a href="${root(lang)}/rules/">${t("rules", lang)}</a><a href="https://sven-neurath.de/impressum/">${t("imprint", lang)}</a></p></div></footer>
${scripts.map((src) => (src.startsWith("https:") ? html`<script src="${src}" async defer></script>` : html`<script type="module" src="${src}"></script>`))}
</body>
</html>`.text}`;
}

export function message(lang, path, kind) {
  return layout({ lang, path, title: t(kind, lang), body: html`<section class="in plain"><h1>${t(kind, lang)}</h1><p>${t(`${kind}Text`, lang)}</p><p class="actions"><a class="primary" href="${root(lang)}/builds/">${t("toBuilds", lang)}</a></p></section>` });
}

const rows = (builds, lang) => html`<ol class="list">${builds.map((b) => html`<li>
  <h2><a href="${root(lang)}/b/${b.id}">${b.title}</a></h2>
  <p class="who">${who(b, lang)}${b.name ? html`, ${t("by", lang)} <a href="${root(lang)}/c/${b.creator}">${b.name}</a>` : ""}</p>
  <p class="skill" data-name="${b.skill}">${b.skill}</p>
  <p class="tags">${JSON.parse(b.tags).filter((key) => TAGS[key]).map((key) => tag(key, lang)).join(", ")}</p>
  <time datetime="${new Date(b.updated).toISOString()}">${date(b.updated, lang)}</time>
</li>`)}</ol>`;

const shortNumber = (n, lang) => new Intl.NumberFormat(lang, { maximumSignificantDigits: 3 }).format(n);
const picks = (builds, lang) => html`<section class="in"><h2>${t("picked", lang)}</h2><p class="small">${t("pickedLead", lang)}</p><ol class="picks">${builds.map((b) => {
  const { card = {} } = JSON.parse(b.guide);
  return html`<li><p class="who">${who(b, lang)}</p><h3><a href="${root(lang)}/b/${b.id}">${b.title}</a></h3><p>${card.text ?? ""}</p>
<dl>${(card.facts ?? []).map(([key, value]) => html`<div><dt>${key}</dt><dd>${typeof value === "number" ? shortNumber(value, lang) : value}</dd></div>`)}</dl></li>`;
})}</ol></section>`;

export function list({ lang, picked = [], builds, q, chosen, page, more }) {
  const query = (n) => `?${new URLSearchParams({ q, class: chosen, page: n })}`;
  return layout({
    lang, path: "/builds/", title: t("listTitle", lang), desc: t("listLead", lang), index: !q && !chosen && page === 1, scripts: ["/names.js"],
    body: html`<section class="in head"><h1>${t("listTitle", lang)}</h1><p>${t("listLead", lang)}</p>
<form class="filter" method="get" role="search"><input type="search" name="q" maxlength="60" value="${q}" placeholder="${t("search", lang)}" aria-label="${t("search", lang)}">
<select name="class" aria-label="${t("allClasses", lang)}"><option value="">${t("allClasses", lang)}</option>${BASE_CLASSES.map((name) => html`<option value="${name}"${name === chosen ? raw(" selected") : ""}>${className(name, lang)}</option>`)}</select>
<button class="quiet">${t("find", lang)}</button></form></section>
${picked.length ? picks(picked, lang) : ""}
<section class="in">${picked.length ? html`<h2>${t("fromPlayers", lang)}</h2>` : ""}${builds.length ? rows(builds, lang) : html`<p class="empty">${t(q || chosen || page > 1 ? "noneFound" : "none", lang)} <a href="${root(lang)}/builds/new/">${t("share", lang)}</a></p>`}
${more || page > 1 ? html`<p class="actions">${page > 1 ? html`<a class="text" href="${query(page - 1)}">${t("previous", lang)}</a>` : ""}${more ? html`<a class="text" href="${query(page + 1)}">${t("next", lang)}</a>` : ""}</p>` : ""}</section>`,
  });
}

const reportDialog = (kind, target, lang) => html`<dialog id="report" data-kind="${kind}" data-target="${target}"><form method="dialog"><h2>${t("reportTitle", lang)}</h2>
${Object.keys(REASONS).map((key, i) => html`<label class="check"><input type="radio" name="reason" value="${key}"${i ? "" : raw(" checked")}> ${reason(key, lang)}</label>`)}
<label>${t("reportNote", lang)}<textarea name="note" maxlength="1000" rows="3"></textarea></label>
<p class="status" role="status"></p><p class="actions"><button class="primary" value="send">${t("reportSend", lang)}</button><button class="quiet" value="cancel" formnovalidate>${t("cancel", lang)}</button></p></form></dialog>`;

// Unsere Guides haben deutsche Etappen: „Stufe 40“ heißt auf Englisch „Level 40“.
const stageName = (title, lang) => (lang === "en" ? title.replace(/^Stufe (\d+)$/, "Level $1") : title);

export function build({ lang, row, data }) {
  if (row.picked) for (const one of [...data.specs, ...data.skills, ...data.gear]) one.title = stageName(one.title ?? "", lang);
  const { stats } = data;
  const dps = stats.FullDPS || stats.CombinedDPS || stats.TotalDPS;
  const has = (value) => value !== undefined;
  const values = [
    dps && ["damage", number(dps, lang)],
    has(stats.Life) && ["life", number(stats.Life, lang)],
    stats.EnergyShield && ["shield", number(stats.EnergyShield, lang)],
    has(stats.FireResist) && ["resists", [stats.FireResist, stats.ColdResist, stats.LightningResist].map((n) => Math.round(n ?? 0)).join(" / ") + " %"],
    has(stats.ChaosResist) && ["chaos", `${Math.round(stats.ChaosResist)} %`],
  ].filter(Boolean);
  const guide = JSON.parse(row.guide);
  const overview = row.about || guide.pros || guide.cons || guide.videos || guide.patch;
  const contents = [overview && "overview", guide.play && "play", "tree", "gems", guide.gear && "gearText", guide.stages && "stages", (guide.acts || guide.picks) && "campaign", guide.more && "more"].filter(Boolean);
  const words = (key, level) => (guide[key] ? rich(guide[key], level) : "");
  const points = (key) => (guide[key] ? html`<div class="${key}"><h3>${t(key, lang)}</h3><ul>${guide[key].map((one) => html`<li>${one}</li>`)}</ul></div>` : "");
  const changes = JSON.parse(row.changes);
  const embed = JSON.stringify({ ...data, id: row.id, title: row.title, author: row.name ?? "", about: bare(row.about).slice(0, 400) }).replace(/</g, "\\u003c");
  return layout({
    lang, path: `/b/${row.id}`, title: row.title, index: row.state === "public", page: "build", scripts: ["/build.js", "/report.js", ...(guide.videos ? ["/film.js"] : [])],
    desc: `${who(row, lang)}, ${row.skill}. ${bare(row.about)}`.replace(/\s+/g, " ").slice(0, 180),
    body: html`<section class="in head">
<p class="who">${who(row, lang)}</p><h1>${row.title}</h1>
${row.name ? html`<p class="creator"><span>${t("by", lang)} <a href="${root(lang)}/c/${row.creator}">${row.name}</a></span>${channels(JSON.parse(row.links))}</p>` : ""}
${row.picked ? html`<p class="small">${t("pickedNote", lang)}</p>` : ""}${row.state === "pending" ? html`<p class="notice">${t("waiting", lang)}</p>` : ""}
<p class="actions"><button class="primary" id="download" disabled>${t("download", lang)}</button><button class="quiet" id="copy">${t("copy", lang)}</button><button class="quiet" id="link">${t("link", lang)}</button><button class="quiet" id="save">${t("keep", lang)}</button><a class="quiet" id="edit" href="${root(lang)}/b/${row.id}/edit" hidden>${t("edit", lang)}</a></p>
<details class="howto"><summary>${t("howto", lang)}</summary><p>${t("howtoText", lang)}</p></details>
<p class="status" id="status" role="status"></p></section>
<section class="in"><dl class="values">${values.map(([key, value]) => html`<div><dt>${t(key, lang)}</dt><dd>${value}</dd></div>`)}</dl><p class="small">${t("statsNote", lang)}</p></section>
${contents.length > 3 ? html`<nav class="in contents" aria-label="${t("contents", lang)}">${contents.map((key) => html`<a href="#${key === "gems" ? "skills" : key}">${t(key, lang)}</a>`)}</nav>` : ""}
${overview ? html`<section class="in words" id="overview" lang="${row.picked ? lang : row.lang}"><h2>${t("overview", lang)}</h2>${guide.patch ? html`<p class="small">${t("forVersion", lang)} ${guide.patch}${older(guide.patch) ? html`. <span class="notice">${t("oldVersion", lang)}</span>` : ""}</p>` : ""}${rich(row.about)}
${guide.pros || guide.cons ? html`<div class="sides">${points("pros")}${points("cons")}</div>` : ""}${guide.videos ? html`<div class="films">${guide.videos.map((one) => film(one, lang))}</div>` : ""}</section>` : ""}
${guide.play ? html`<section class="in words" id="play" lang="${row.picked ? lang : row.lang}"><h2>${t("play", lang)}</h2>${words("play")}</section>` : ""}
<noscript><p class="in">${t("needScript", lang)}</p></noscript>
<section class="tree" id="tree"><div class="in bar"><div><h2>${t("tree", lang)}</h2><p id="points"></p></div><div id="phases" class="phases" role="group"></div><a id="plan" class="quiet" hidden>${t("openPlan", lang)}</a></div><div id="stage"></div><p class="in credit">${t("artCredit", lang)}</p></section>
<section class="in cols2" id="skills"><div><h2>${t("gems", lang)}</h2><div id="gems"></div></div><div><h2>${t("gear", lang)}</h2><div id="gear"></div></div></section>
${guide.gear ? html`<section class="in words" id="gearText" lang="${row.picked ? lang : row.lang}"><h2>${t("gearText", lang)}</h2>${words("gear")}</section>` : ""}
${guide.stages ? html`<section class="in words" id="stages" lang="${row.picked ? lang : row.lang}"><h2>${t("stages", lang)}</h2>${guide.stages.map((from) => {
      const stage = row.picked ? { ...from, title: stageName(from.title, lang) } : from;
      const spec = data.specs.findIndex((one) => one.title?.toLowerCase() === stage.title.toLowerCase());
      return html`<article class="stage"><header><h3>${stage.title}</h3>${spec >= 0 ? html`<a class="plainlink" href="#tree" data-spec="${spec}">${t("showStage", lang)}</a>` : ""}</header><div>${rich(stage.text, 4)}</div></article>`;
    })}</section>` : ""}
${guide.acts || guide.picks ? html`<section class="in words" id="campaign"><h2>${t("campaign", lang)}</h2>${campaign(guide, lang)}</section>` : ""}
${guide.more ? html`<section class="in words" id="more" lang="${row.picked ? lang : row.lang}"><h2>${t("more", lang)}</h2>${words("more")}</section>` : ""}
${changes.length ? html`<section class="in words"><h2>${t("changes", lang)}</h2><dl class="changes">${changes.map((c) => html`<dt>${date(c.at, lang)}</dt><dd>${c.note}</dd>`)}</dl></section>` : ""}
<section class="in last"><p class="small">${t("updated", lang)}: ${date(row.updated, lang)}</p><button class="plainlink" data-report>${t("report", lang)}</button></section>
${reportDialog("build", row.id, lang)}<script type="application/json" id="data">${raw(embed)}</script>`,
  });
}

export function creator({ lang, row, builds }) {
  const streams = JSON.parse(row.links).filter((url) => video(url)?.kind === "channel").slice(0, 2);
  return layout({
    lang, path: `/c/${row.handle}`, title: row.name, desc: row.bio.replace(/\s+/g, " ").slice(0, 180), index: row.state === "public", scripts: ["/names.js", "/report.js", "/film.js"],
    body: html`<section class="in head"><h1>${row.name}</h1><p class="creator">${channels(JSON.parse(row.links))}</p>${paragraphs(row.bio)}${row.state === "pending" ? html`<p class="notice">${t("waitingProfile", lang)}</p>` : ""}</section>
${streams.length ? html`<section class="in films">${streams.map((url) => film({ url }, lang))}</section>` : ""}
<section class="in">${builds.length ? rows(builds, lang) : html`<p class="empty">${t("noBuilds", lang)}</p>`}</section>
<section class="in last"><span></span><button class="plainlink" data-report>${t("report", lang)}</button></section>${reportDialog("creator", row.handle, lang)}`,
  });
}

const TURNSTILE = "https://challenges.cloudflare.com/turnstile/v0/api.js";
const human = (key) => html`<div class="cf-turnstile" data-sitekey="${key}" data-theme="dark" data-size="flexible"></div>`;

const area = (key, field, rows, most, lang, hint) => html`<label>${t(key, lang)}<textarea data-field="${field}" rows="${rows}" maxlength="${most}" data-rich></textarea>${hint ? html`<small>${t(hint, lang)}</small>` : ""}</label>`;
const guideFields = (lang) => html`<details class="guide" id="guide"><summary><b>${t("guide", lang)}</b><small>${t("guideHint", lang)}</small></summary><div class="fields">
<label class="short">${t("patch", lang)}<input data-field="patch" maxlength="12" placeholder="${PATCH}" value="${PATCH}"></label>
<div class="pair"><label>${t("pros", lang)}<textarea data-field="pros" rows="4"></textarea><small>${t("perLine", lang)}</small></label><label>${t("cons", lang)}<textarea data-field="cons" rows="4"></textarea><small>${t("perLine", lang)}</small></label></div>
${area("playLabel", "play", 8, MOST.play, lang)}${area("gearLabel", "gear", 6, MOST.gear, lang)}
<section class="part" id="videos"><h2>${t("videos", lang)}</h2><p class="small">${t("videosHint", lang)}</p><div data-rows></div>
<template><div class="entry pair"><label>${t("videoLink", lang)}<input data-url type="url" maxlength="300" inputmode="url"></label><label>${t("videoTitle", lang)}<input data-title maxlength="80"></label><button type="button" class="plainlink" data-away>${t("takeAway", lang)}</button></div></template>
<button type="button" class="quiet" data-add>${t("addVideo", lang)}</button></section>
<section class="part" id="stages"><h2>${t("stagesLabel", lang)}</h2><p class="small">${t("stagesHint", lang)}</p><div data-rows></div>
<template><div class="entry"><label>${t("stageTitle", lang)}<input data-title maxlength="60"></label><label>${t("stageText", lang)}<textarea data-text rows="5" maxlength="${MOST.stage}" data-rich></textarea></label><button type="button" class="plainlink" data-away>${t("takeAway", lang)}</button></div></template>
<button type="button" class="quiet" data-add>${t("addStage", lang)}</button> <button type="button" class="quiet" id="take" hidden>${t("takeStages", lang)}</button></section>
<section class="part"><h2>${t("campaignLabel", lang)}</h2><p class="small">${t("campaignHint", lang)}</p>${[1, 2, 3, 4, 5, 6].map((act) => {
  const here = CHOICES.filter((one) => one.act === act);
  return html`<details class="act"><summary>${t("act", lang)} ${act}${here.length ? html` <small>${here.map((one) => both(one.reward, lang)).join(", ")}</small>` : ""}</summary><div class="fields">${here.map((one) => html`<fieldset class="options" data-choice="${one.id}"><legend>${both(one.reward, lang)} <small>${place(one, lang)}</small></legend>
${[...one.choices, { id: "", text: [t("noPick", lang), t("noPick", lang)] }].map((choice) => html`<label class="check"><input type="radio" name="${one.id}" value="${choice.id}"${choice.id ? "" : raw(" checked")}> ${both(choice.text, lang)}</label>`)}
<input data-why maxlength="${MOST.why}" placeholder="${t("why", lang)}" aria-label="${t("why", lang)}"></fieldset>`)}${area("actText", `act${act}`, 3, MOST.act, lang)}</div></details>`;
})}</section>
${area("moreLabel", "more", 5, MOST.more, lang)}</div></details>`;

export function buildForm({ lang, sitekey, id }) {
  return layout({
    lang, path: id ? `/b/${id}/edit` : "/builds/new/", title: t(id ? "editTitle" : "share", lang), desc: t("newLead", lang), index: !id, scripts: ["/form.js", ...(id ? [] : [TURNSTILE])],
    body: html`<section class="in plain"><h1>${t(id ? "editTitle" : "share", lang)}</h1>${id ? "" : html`<p>${t("newLead", lang)}</p>`}
<form id="build" class="form" data-id="${id ?? ""}" novalidate>
<label>${t(id ? "codeEdit" : "code", lang)}<textarea name="code" rows="4" spellcheck="false" autocomplete="off"${id ? "" : raw(" required")}></textarea><small>${t("codeHint", lang)}</small></label>
<label>${t("title", lang)}<input name="title" maxlength="80" required placeholder="${t("titleHint", lang)}"></label>
<label>${t("aboutLabel", lang)}<textarea name="about" rows="5" maxlength="6000" data-rich></textarea></label>
${guideFields(lang)}
<fieldset><legend>${t("tags", lang)}</legend>${Object.keys(TAGS).map((key) => html`<label class="check"><input type="checkbox" name="tags" value="${key}"> ${tag(key, lang)}</label>`)}</fieldset>
${id ? html`<label>${t("note", lang)}<input name="note" maxlength="200"></label>` : html`<div id="as" hidden><label class="check"><input type="checkbox" name="creator" checked> ${t("asCreator", lang)}</label></div><p id="noone" class="small">${t("noCreator", lang)} <a href="${root(lang)}/creator/">${t("makeCreator", lang)}</a></p>`}
<label class="check"><input type="checkbox" name="public"> ${t("public", lang)}</label>
${id ? "" : human(sitekey)}
<p class="status" role="status"></p>
<p class="actions"><button class="primary">${t(id ? "save" : "send", lang)}</button>${id ? html`<button type="button" class="plainlink" data-delete>${t("remove", lang)}</button>` : ""}</p>
${id ? "" : html`<p class="small">${t("agree", lang)} <a href="${root(lang)}/rules/">${t("rules", lang)}</a></p>`}
</form><div id="done" hidden></div></section>`,
  });
}

export function creatorForm({ lang, sitekey }) {
  return layout({
    lang, path: "/creator/", title: t("creatorTitle", lang), desc: t("creatorLead", lang), index: true, scripts: ["/form.js", TURNSTILE],
    body: html`<section class="in plain"><h1>${t("creatorTitle", lang)}</h1><p>${t("creatorLead", lang)}</p>
<form id="creator" class="form" novalidate>
<label>${t("name", lang)}<input name="name" maxlength="40" required autocomplete="off"></label>
<label>${t("handle", lang)}<span class="prefix"><span>exalith.sven-neurath.de/c/</span><input name="handle" maxlength="24" required autocapitalize="none" autocomplete="off" spellcheck="false"></span><small>${t("handleHint", lang)}</small></label>
<label>${t("links", lang)}<textarea name="links" rows="4" spellcheck="false" placeholder="https://www.youtube.com/@…"></textarea><small>${t("linksHint", lang)}</small></label>
<label>${t("bio", lang)}<textarea name="bio" rows="3" maxlength="600"></textarea></label>
<div data-new>${human(sitekey)}</div>
<p class="status" role="status"></p>
<p class="actions"><button class="primary" data-create="${t("create", lang)}" data-save="${t("save", lang)}">${t("create", lang)}</button><button type="button" class="plainlink" data-delete hidden>${t("remove", lang)}</button></p>
<p class="small" data-new>${t("agree", lang)} <a href="${root(lang)}/rules/">${t("rules", lang)}</a></p>
</form><div id="done" hidden></div></section>`,
  });
}

export const rules = (lang) => layout({ lang, path: "/rules/", title: t("rules", lang), index: true, body: html`<section class="in plain prose"><h1>${t("rules", lang)}</h1>${raw(RULES[lang])}</section>` });

export const accountPage = (lang) => layout({
  lang, path: "/account/", title: t("accountTitle", lang), desc: t("accountLead", lang), scripts: ["/account.js"], page: "account",
  body: html`<section class="in head"><h1>${t("accountTitle", lang)}</h1>
<div id="signin" hidden><p>${t("accountLead", lang)}</p>
<p class="actions"><button id="steam" class="steam"><img src="/steam.png" width="180" height="35" alt="${t("steam", lang)}"></button></p>
<p class="small">${t("steamNote", lang)} <a href="${root(lang)}/rules/#data">${t("rules", lang)}</a></p></div>
<p id="status" class="status" role="status"></p>
<noscript><p>${t("accountScript", lang)}</p></noscript></section>
<div id="mine" class="in" hidden><p id="who" class="small"></p><div id="claim" class="claim" hidden></div>
<section><h2>${t("mine", lang)}</h2><div id="builds"></div><p class="actions"><a class="quiet" href="${root(lang)}/builds/new/">${t("share", lang)}</a></p></section>
<section><h2>${t("stashTitle", lang)}</h2><p class="small">${t("stashLead", lang)}</p><p class="actions"><a class="quiet" href="${root(lang)}/stash/">${t("stashOpen", lang)}</a></p></section>
<section><h2>${t("saved", lang)}</h2><div id="saved"></div></section>
<section><h2>${t("profile", lang)}</h2><div id="profile"></div></section>
<section class="ends"><button class="plainlink" id="logout">${t("logout", lang)}</button><button class="plainlink" id="everywhere">${t("everywhere", lang)}</button><a class="plainlink" href="/api/account/export" download>${t("export", lang)}</a><button class="plainlink" id="delete">${t("deleteAccount", lang)}</button></section></div>`,
});

export const stashPage = (lang) => layout({
  lang, path: "/stash/", title: t("stashTitle", lang), desc: t("stashLead", lang), scripts: ["/stash.js"], page: "stash",
  body: html`<section class="in head"><h1>${t("stashTitle", lang)}</h1>
<div id="signin" hidden><p>${t("stashLead", lang)}</p><p class="actions"><a class="primary" href="${root(lang)}/account/">${t("stashSignin", lang)}</a></p></div>
<p id="status" class="status" role="status"></p>
<noscript><p>${t("accountScript", lang)}</p></noscript></section>
<div id="full" class="in" hidden><p id="total"></p><p id="facts" class="small"></p>
<section id="history"><h2>${t("stashHistory", lang)}</h2><div id="chart"></div>
<details><summary>${t("stashTable", lang)}</summary><table><thead><tr><th>${t("stashDay", lang)}</th><th>Divine</th></tr></thead><tbody id="table"></tbody></table></details></section>
<section><h2>Items</h2><div class="pickers"><div id="kinds" role="group" aria-label="${t("stashShow", lang)}"></div>
<input id="find" type="search" maxlength="60" placeholder="${t("stashFind", lang)}" aria-label="${t("stashFind", lang)}">
<select id="sort" aria-label="${t("stashSort", lang)}"><option value="worth">${t("stashByWorth", lang)}</option><option value="use">${t("stashByUse", lang)}</option><option value="name">${t("stashByName", lang)}</option></select></div>
<div id="items"></div><p id="none" class="small" hidden>${t("stashNone", lang)}</p></section></div>
<section id="connection" class="in" hidden><h2 id="connect-title"></h2>
<div id="steps"><p>${t("stashLead", lang)}</p><ol><li>${t("stashStep1", lang)}</li><li>${t("stashStep2", lang)}</li><li>${t("stashStep3", lang)}</li></ol></div>
<div id="key-box" hidden><p>${t("stashKeyNote", lang)}</p><div class="secret"><input id="key" readonly aria-label="${t("stashKey", lang)}"><button class="quiet" id="copy" type="button">${t("stashCopy", lang)}</button></div></div>
<p class="actions"><button id="make-key" type="button"></button><button class="plainlink" id="reload" type="button">${t("stashReload", lang)}</button><button class="plainlink" id="drop" type="button" hidden>${t("stashDrop", lang)}</button></p>
<p class="small">${t("stashPrivate", lang)}</p></section>`,
});

export const tryOut = (lang) => layout({
  lang, path: "/try/", title: t("tryTitle", lang), desc: t("tryLead", lang), index: true, scripts: ["/try.js"], page: "try",
  body: html`<div class="intro"><h1>${t("tryTitle", lang)}</h1><p>${t("tryLead", lang)}</p></div>
<noscript><p>${t("tryScript", lang)}</p></noscript>
<div class="booth"><ol id="scenes"></ol><div class="screen"><div id="scene"></div><p id="toast" role="status" hidden></p></div>
<aside class="coach"><h2 id="heading"></h2><ol id="steps" aria-live="polite"></ol><p id="end" aria-live="polite"></p><button class="primary" id="next" disabled>${t("tryNext", lang)}</button></aside></div>
<p class="small source">${t("trySource", lang)}</p>
<nav class="also" aria-labelledby="also"><h2 id="also">${t("tryAlso", lang)}</h2>${[["planner", "tryPlanner"], ["acts", "tryActs"], ["builds/new", "tryGuide"]].map(([path, key]) => html`<a href="${root(lang)}/${path}/"><b>${t(key, lang)}</b><span>${t(`${key}Text`, lang)}</span></a>`)}</nav>`,
});

const chooseSet = (lang) => ["both", "set1", "set2"].map((key, i) => html`<label><input type="radio" name="set" value="${i}"${i ? "" : raw(" checked")}><span>${t(key, lang)}</span></label>`);
export const planner = (lang) => layout({
  lang, path: "/planner/", title: t("plannerTitle", lang), desc: t("plannerLead", lang), index: true, scripts: ["/planner.js"], page: "planner",
  body: html`<h1 class="unseen">${t("plannerTitle", lang)}</h1>
<div class="planbar"><select id="class" aria-label="${t("class", lang)}"></select><select id="ascendancy" aria-label="${t("ascendancy", lang)}"></select>
<fieldset class="switch"><legend class="unseen">${t("weaponSets", lang)}</legend>${chooseSet(lang)}</fieldset>
<label class="attr">${t("attributes", lang)} <select id="attribute"><option value="0">${t("str", lang)}</option><option value="1">${t("dex", lang)}</option><option value="2">${t("int", lang)}</option></select></label>
<span class="steps"><button id="undo" disabled>${t("undo", lang)}</button><button id="redo" disabled>${t("redo", lang)}</button><button id="clear">${t("clear", lang)}</button></span></div>
<noscript><p class="in">${t("needScript", lang)}</p></noscript>
<div class="plan"><div id="stage"></div><aside class="side"><dl id="count"></dl><p id="much" class="notice" role="status" hidden></p>
<p class="actions"><button class="primary" id="link">${t("link", lang)}</button><button class="quiet" id="share">${t("asBuild", lang)}</button></p>
<p class="more"><button class="plainlink" id="code">${t("copyPob", lang)}</button><button class="plainlink" id="file">${t("download", lang)}</button></p>
<p class="status" id="status" role="status"></p>
<h2>${t("sum", lang)}</h2><ul id="sum" class="sums"></ul>
<div id="keybox" hidden><h2>${t("keyPoints", lang)}</h2><ul id="keys" class="keys"></ul></div>
<p class="credit">${t("artCredit", lang)}</p></aside></div>`,
});

export const review = (lang) => layout({
  lang, path: "/review/", title: t("review", lang), scripts: ["/review.js"],
  body: html`<section class="in plain wide"><h1>${t("review", lang)}</h1><form id="login" class="form"><label>${t("reviewKey", lang)}<input name="key" type="password" autocomplete="current-password" required></label><p class="actions"><button class="primary">${t("open", lang)}</button></p></form><p class="status" role="status"></p><div id="queue"></div></section>`,
});
