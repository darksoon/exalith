// HTML der Build-Seiten. Alles, was von Leuten kommt, geht durch `html` und wird dabei maskiert.
import { BASE_CLASSES, REASONS, RULES, TAGS, className, date, number, reason, t, tag, who } from "./text.js";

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
const html = (parts, ...values) => new Safe(parts.reduce((all, part, i) => all + safe(values[i - 1]) + part));
const raw = (text) => new Safe(text);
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
<link rel="stylesheet" href="/builds.css">
</head>
<body class="${page}">
<header class="top">
  <a class="brand" href="${root(lang)}/"><img src="/logo.png" alt="" width="40" height="40"><img class="word" src="/wortmarke.webp" alt="Exalith" width="135" height="22"></a>
  <nav><a href="${root(lang)}/builds/">${t("builds", lang)}</a><a href="${root(lang)}/planner/">${t("planner", lang)}</a><a href="${root(lang)}/builds/new/">${t("share", lang)}</a><a href="${root(lang)}/account/">${t("account", lang)}</a><a href="${root(other)}${path}" lang="${other}">${t("other", lang)}</a></nav>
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

export function list({ lang, builds, q, chosen, page, more }) {
  const query = (n) => `?${new URLSearchParams({ q, class: chosen, page: n })}`;
  return layout({
    lang, path: "/builds/", title: t("listTitle", lang), desc: t("listLead", lang), index: !q && !chosen && page === 1, scripts: ["/names.js"],
    body: html`<section class="in head"><h1>${t("listTitle", lang)}</h1><p>${t("listLead", lang)}</p>
<form class="filter" method="get" role="search"><input type="search" name="q" maxlength="60" value="${q}" placeholder="${t("search", lang)}" aria-label="${t("search", lang)}">
<select name="class" aria-label="${t("allClasses", lang)}"><option value="">${t("allClasses", lang)}</option>${BASE_CLASSES.map((name) => html`<option value="${name}"${name === chosen ? raw(" selected") : ""}>${className(name, lang)}</option>`)}</select>
<button class="quiet">${t("find", lang)}</button></form></section>
<section class="in">${builds.length ? rows(builds, lang) : html`<p class="empty">${t(q || chosen ? "noneFound" : "none", lang)} <a href="${root(lang)}/builds/new/">${t("share", lang)}</a></p>`}
${more ? html`<p class="actions"><a class="text" href="${query(page + 1)}">${t("next", lang)}</a></p>` : ""}</section>`,
  });
}

const reportDialog = (kind, target, lang) => html`<dialog id="report" data-kind="${kind}" data-target="${target}"><form method="dialog"><h2>${t("reportTitle", lang)}</h2>
${Object.keys(REASONS).map((key, i) => html`<label class="check"><input type="radio" name="reason" value="${key}"${i ? "" : raw(" checked")}> ${reason(key, lang)}</label>`)}
<label>${t("reportNote", lang)}<textarea name="note" maxlength="1000" rows="3"></textarea></label>
<p class="status" role="status"></p><p class="actions"><button class="primary" value="send">${t("reportSend", lang)}</button><button class="quiet" value="cancel" formnovalidate>${t("cancel", lang)}</button></p></form></dialog>`;

export function build({ lang, row, data }) {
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
  const video = row.video && channel(row.video);
  const changes = JSON.parse(row.changes);
  const embed = JSON.stringify({ ...data, id: row.id, title: row.title, author: row.name ?? "", about: row.about.slice(0, 400) }).replace(/</g, "\\u003c");
  return layout({
    lang, path: `/b/${row.id}`, title: row.title, index: row.state === "public", page: "build", scripts: ["/build.js", "/report.js"],
    desc: `${who(row, lang)}, ${row.skill}. ${row.about}`.replace(/\s+/g, " ").slice(0, 180),
    body: html`<section class="in head">
<p class="who">${who(row, lang)}</p><h1>${row.title}</h1>
${row.name ? html`<p class="creator"><span>${t("by", lang)} <a href="${root(lang)}/c/${row.creator}">${row.name}</a></span>${channels(JSON.parse(row.links))}</p>` : ""}
${row.state === "pending" ? html`<p class="notice">${t("waiting", lang)}</p>` : ""}
<p class="actions"><button class="primary" id="download" disabled>${t("download", lang)}</button><button class="quiet" id="copy">${t("copy", lang)}</button><button class="quiet" id="link">${t("link", lang)}</button><button class="quiet" id="save">${t("keep", lang)}</button><a class="quiet" id="edit" href="${root(lang)}/b/${row.id}/edit" hidden>${t("edit", lang)}</a></p>
<details class="howto"><summary>${t("howto", lang)}</summary><p>${t("howtoText", lang)}</p></details>
<p class="status" id="status" role="status"></p></section>
<section class="in"><dl class="values">${values.map(([key, value]) => html`<div><dt>${t(key, lang)}</dt><dd>${value}</dd></div>`)}</dl><p class="small">${t("statsNote", lang)}</p></section>
<noscript><p class="in">${t("needScript", lang)}</p></noscript>
<section class="tree"><div class="in bar"><div><h2>${t("tree", lang)}</h2><p id="points"></p></div><div id="phases" class="phases" role="group"></div><a id="plan" class="quiet">${t("openPlan", lang)}</a></div><div id="stage"></div><p class="in credit">${t("artCredit", lang)}</p></section>
<section class="in cols2"><div><h2>${t("gems", lang)}</h2><div id="gems"></div></div><div><h2>${t("gear", lang)}</h2><div id="gear"></div></div></section>
${row.about || video ? html`<section class="in words" lang="${row.lang}"><h2>${t("about", lang)}</h2>${paragraphs(row.about)}${video ? html`<p>${outside(video.url, `${t("video", lang)} (${video.name})`)}</p>` : ""}</section>` : ""}
${changes.length ? html`<section class="in words"><h2>${t("changes", lang)}</h2><dl class="changes">${changes.map((c) => html`<dt>${date(c.at, lang)}</dt><dd>${c.note}</dd>`)}</dl></section>` : ""}
<section class="in last"><p class="small">${t("updated", lang)}: ${date(row.updated, lang)}</p><button class="plainlink" data-report>${t("report", lang)}</button></section>
${reportDialog("build", row.id, lang)}<script type="application/json" id="data">${raw(embed)}</script>`,
  });
}

export function creator({ lang, row, builds }) {
  return layout({
    lang, path: `/c/${row.handle}`, title: row.name, desc: row.bio.replace(/\s+/g, " ").slice(0, 180), index: row.state === "public", scripts: ["/names.js", "/report.js"],
    body: html`<section class="in head"><h1>${row.name}</h1><p class="creator">${channels(JSON.parse(row.links))}</p>${paragraphs(row.bio)}${row.state === "pending" ? html`<p class="notice">${t("waitingProfile", lang)}</p>` : ""}</section>
<section class="in">${builds.length ? rows(builds, lang) : html`<p class="empty">${t("noBuilds", lang)}</p>`}</section>
<section class="in last"><span></span><button class="plainlink" data-report>${t("report", lang)}</button></section>${reportDialog("creator", row.handle, lang)}`,
  });
}

const TURNSTILE = "https://challenges.cloudflare.com/turnstile/v0/api.js";
const human = (key) => html`<div class="cf-turnstile" data-sitekey="${key}" data-theme="dark" data-size="flexible"></div>`;

export function buildForm({ lang, sitekey, id }) {
  return layout({
    lang, path: id ? `/b/${id}/edit` : "/builds/new/", title: t(id ? "editTitle" : "share", lang), desc: t("newLead", lang), index: !id, scripts: ["/form.js", ...(id ? [] : [TURNSTILE])],
    body: html`<section class="in plain"><h1>${t(id ? "editTitle" : "share", lang)}</h1>${id ? "" : html`<p>${t("newLead", lang)}</p>`}
<form id="build" class="form" data-id="${id ?? ""}" novalidate>
<label>${t(id ? "codeEdit" : "code", lang)}<textarea name="code" rows="4" spellcheck="false" autocomplete="off"${id ? "" : raw(" required")}></textarea><small>${t("codeHint", lang)}</small></label>
<label>${t("title", lang)}<input name="title" maxlength="80" required placeholder="${t("titleHint", lang)}"></label>
<label>${t("aboutLabel", lang)}<textarea name="about" rows="6" maxlength="6000"></textarea></label>
<label>${t("videoLabel", lang)}<input name="video" type="url" maxlength="200" inputmode="url"></label>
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
<section><h2>${t("saved", lang)}</h2><div id="saved"></div></section>
<section><h2>${t("profile", lang)}</h2><div id="profile"></div></section>
<section class="ends"><button class="plainlink" id="logout">${t("logout", lang)}</button><button class="plainlink" id="everywhere">${t("everywhere", lang)}</button><a class="plainlink" href="/api/account/export" download>${t("export", lang)}</a><button class="plainlink" id="delete">${t("deleteAccount", lang)}</button></section></div>`,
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
<div class="plan"><div id="stage"></div><aside class="side"><dl id="count"></dl><p id="much" class="notice" hidden>${t("tooMany", lang)}</p>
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
