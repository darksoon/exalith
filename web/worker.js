// Build-Seiten und ihre Schnittstelle. Alles andere liefert Cloudflare direkt aus site/.
import { DurableObject } from "cloudflare:workers";
import { MOST_BUILDS, account, erase, steamReturn, sweep, user } from "./account.js";
import { guide } from "./guide.js";
import { Refused, bearer, hash, input, json, line, prose, reader, secret, slow, text } from "./http.js";
import { accountPage, acts, atlas, build, buildForm, channel, creator, creatorForm, list, message, planner, prices as pricesPage, review, rules, stashPage, tryOut } from "./pages.js";
import { collect, prices } from "./market.js";
import { BadBuild, read } from "./pob.js";
import { clean } from "./stash.js";
import { BASE_CLASSES, REASONS, TAGS } from "./text.js";

const AGENT = "exalith (+https://github.com/darksoon/exalith)";
// Wie in wrangler.jsonc: alle drei Stunden, wenn die letzte volle Stunde sicher da ist.
const PRICES = "20 */3 * * *";
const MAX_BODY = 300_000;
const PAGE = 24;
const PATIENCE = 8000;
// Ohne Konto, alle zusammen, in 24 Stunden. Sonst könnte ein einzelner Störer die Datenbank füllen.
const MOST_LOOSE = 300;
const RESERVED = new Set(["exalith", "admin", "ggg", "official", "offiziell", "support", "moderator", "path-of-exile", "pathofexile", "grindinggeargames"]);

// Große Builds brauchen mehr als die 10 ms Rechenzeit, die ein Aufruf im freien Tarif hat. Hier sind es 30 Sekunden.
export class Reader extends DurableObject {
  async read(code) {
    try {
      return await read(code);
    } catch (error) {
      if (error instanceof BadBuild) return { error: error.message };
      throw error;
    }
  }

  // Drei Stunden der Währungsbörse sind rund 12 MB: zu viel für einen gewöhnlichen Aufruf.
  market(now) {
    return collect(this.env.DB, now);
  }

  stash(text) {
    try {
      return { data: clean(text) };
    } catch (error) {
      if (error instanceof Refused) return { error: error.message };
      throw error;
    }
  }
}

// Fremde Player nur dort erlauben, wo Videos stehen können.
const PLAYERS = " https://www.youtube-nocookie.com https://player.twitch.tv https://clips.twitch.tv";
function page(body, status = 200, players = "") {
  return new Response(body, {
    status,
    headers: {
      "content-type": "text/html; charset=utf-8",
      "cache-control": "private, no-cache",
      "content-security-policy":
        `default-src 'none'; script-src 'self' https://challenges.cloudflare.com; frame-src https://challenges.cloudflare.com${players}; style-src 'self'; font-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'`,
      "x-content-type-options": "nosniff",
      "strict-transport-security": "max-age=31536000",
      "referrer-policy": "strict-origin-when-cross-origin",
      "permissions-policy": "camera=(), microphone=(), geolocation=()",
    },
  });
}

// Ohne leicht verwechselbare Zeichen.
const newId = () => [...crypto.getRandomValues(new Uint8Array(10))].map((b) => "23456789abcdefghjkmnpqrstuvwxyzz"[b & 31]).join("");

async function human(token, env) {
  if (typeof token !== "string" || !token || token.length > 2048) throw new Refused("human", 403);
  const answer = await fetch("https://challenges.cloudflare.com/turnstile/v0/siteverify", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ secret: env.TURNSTILE_SECRET, response: token }),
    signal: AbortSignal.timeout(PATIENCE),
  }).catch(() => null);
  const verdict = await answer?.json().catch(() => null);
  if (!verdict) throw new Refused("broken", 503);
  if (!verdict.success) throw new Refused("human", 403);
}

async function pobCode(value) {
  const code = (typeof value === "string" ? value : "").trim();
  const id = /^(?:https?:\/\/)?pobb\.in\/((?:u\/[\w-]{1,40}\/)?[\w-]{4,40})\/?$/.exec(code)?.[1];
  if (!id) return code;
  const answer = await fetch(`https://pobb.in/${id}/raw`, { headers: { "user-agent": AGENT }, redirect: "manual", signal: AbortSignal.timeout(PATIENCE) }).catch(() => null);
  if (!answer?.ok) {
    await answer?.body?.cancel();
    throw new Refused("link");
  }
  return text(answer.body, MAX_BODY);
}

async function readBuild(value, env) {
  const code = await pobCode(value);
  const made = await reader(env).read(code);
  if (made.error) throw new Refused(made.error);
  return made;
}

function fields(value) {
  const title = line(value.title, 80);
  if (title.length < 4) throw new Refused("title");
  const tags = Object.keys(TAGS).filter((key) => Array.isArray(value.tags) && value.tags.includes(key));
  const made = guide(value.guide);
  return { title, about: prose(value.about, 6000), guide: value.guide === undefined ? null : JSON.stringify(made), video: made.videos?.[0].url ?? "", tags: JSON.stringify(tags), wish: value.public === true ? "pending" : "link" };
}

function facts(made) {
  const { data } = made;
  const set = data.skills[data.active.skills];
  const gems = set?.groups[set.main] ?? [];
  return [data.class, data.ascendancy, data.level, (gems.find((gem) => !gem.support) ?? gems[0])?.name ?? "", JSON.stringify(data), made.pob];
}

// Wer handelt hier? Ein geheimer Schlüssel oder ein angemeldetes Konto. Was fehlt, ist null und passt in SQL auf nichts.
async function actor(request, env) {
  if (request.headers.has("authorization")) return [await hash(bearer(request)), null];
  const me = await user(request, env);
  if (!me) throw new Refused("key", 401);
  return [null, me.id];
}

// Der Build gehört dem, der seinen Schlüssel oder den seines Creators hat, oder deren Konto.
async function owned(id, request, env) {
  const [key, owner] = await actor(request, env);
  const row = await env.DB.prepare(
    "SELECT b.id, b.title, b.about, b.guide, b.tags, b.state, b.changes FROM builds b LEFT JOIN creators c ON c.handle = b.creator WHERE b.id = ?1 AND (b.key_hash = ?2 OR c.key_hash = ?2 OR b.owner = ?3 OR c.owner = ?3)",
  ).bind(id, key, owner).first();
  if (!row) throw new Refused("key", 403);
  return row;
}

async function createBuild(request, env) {
  const value = await input(request);
  const f = fields(value);
  const me = await user(request, env);
  if (me && (await env.DB.prepare("SELECT count(*) AS n FROM builds WHERE owner = ?").bind(me.id).first()).n >= MOST_BUILDS) throw new Refused("many", 403);
  await human(value.token, env);
  const made = await readBuild(value.code, env);
  let handle = null;
  if (value.creator) {
    // true: das Profil aus dem Konto. Sonst dessen geheimer Schlüssel.
    const found = value.creator === true
      ? me && (await env.DB.prepare("SELECT handle, state FROM creators WHERE owner = ?").bind(me.id).first())
      : await env.DB.prepare("SELECT handle, state FROM creators WHERE key_hash = ?").bind(await hash(line(value.creator, 100))).first();
    if (!found || found.state === "blocked") throw new Refused("creator", 403);
    handle = found.handle;
  }
  const id = newId();
  const key = secret();
  const now = Date.now();
  const { meta } = await env.DB.prepare(
    "INSERT INTO builds (id, title, about, lang, video, tags, class, ascendancy, level, skill, data, pob, creator, key_hash, state, created, updated, owner, guide) SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19 WHERE iif(?18 IS NULL, (SELECT count(*) FROM builds WHERE owner IS NULL AND created > ?16 - 86400000) < ?21, (SELECT count(*) FROM builds WHERE owner = ?18) < ?20)",
  ).bind(id, f.title, f.about, value.lang === "en" ? "en" : "de", f.video, f.tags, ...facts(made), handle, await hash(key), f.wish, now, now, me?.id ?? null, f.guide ?? "{}", MOST_BUILDS, MOST_LOOSE).run();
  // Gleichzeitig hochgeladen: Erst das Einfügen zählt verbindlich.
  if (!meta.changes) throw me ? new Refused("many", 403) : new Refused("crowded", 429);
  return json({ id, key }, 201);
}

async function changeBuild(id, request, env) {
  const row = await owned(id, request, env);
  if (row.state === "blocked") throw new Refused("blocked", 403);
  const value = await input(request);
  const f = fields(value);
  const now = Date.now();
  const note = line(value.note, 200);
  const changes = JSON.stringify([...(note ? [{ at: now, note }] : []), ...JSON.parse(row.changes)].slice(0, 30));
  const steps = [env.DB.prepare("UPDATE builds SET title = ?1, about = ?2, video = iif(?3 IS NULL, video, ?4), guide = ifnull(?3, guide), tags = ?5, state = ?6, changes = ?7, updated = ?8 WHERE id = ?9 AND state <> 'blocked'").bind(f.title, f.about, f.guide, f.video, f.tags, f.wish, changes, now, id)];
  if (line(value.code, 10)) {
    const made = await readBuild(value.code, env);
    steps.push(env.DB.prepare("UPDATE builds SET class = ?, ascendancy = ?, level = ?, skill = ?, data = ?, pob = ? WHERE id = ? AND state <> 'blocked'").bind(...facts(made), id));
  }
  // Bis hier kann Zeit vergangen sein: Gilt der Schlüssel noch?
  await owned(id, request, env);
  await env.DB.batch(steps);
  return json({ id });
}

function profile(value) {
  const name = line(value.name, 40);
  if (name.length < 2) throw new Refused("name");
  const links = (Array.isArray(value.links) ? value.links : []).map((link) => line(link, 200)).filter(Boolean);
  if (links.length > 8 || !links.every(channel)) throw new Refused("links");
  return [name, prose(value.bio, 600), JSON.stringify(links.map((link) => channel(link).url))];
}

async function creators(request, env) {
  const now = Date.now();
  if (request.method === "POST") {
    const value = await input(request);
    const handle = line(value.handle, 30).toLowerCase();
    if (!/^[a-z0-9][a-z0-9_-]{2,23}$/.test(handle) || RESERVED.has(handle)) throw new Refused("handle");
    const values = profile(value);
    const me = await user(request, env);
    if (me && (await env.DB.prepare("SELECT 1 FROM creators WHERE owner = ?").bind(me.id).first())) throw new Refused("one", 409);
    await human(value.token, env);
    const key = secret();
    const { meta } = await env.DB.prepare("INSERT INTO creators (handle, name, bio, links, key_hash, created, updated, owner) VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING")
      .bind(handle, ...values, await hash(key), now, now, me?.id ?? null).run();
    if (!meta.changes) throw new Refused("taken", 409);
    return json({ handle, key }, 201);
  }
  const row = await env.DB.prepare("SELECT handle, name, bio, links, state FROM creators WHERE key_hash = ?1 OR owner = ?2").bind(...(await actor(request, env))).first();
  if (!row) throw new Refused("key", 403);
  if (request.method === "GET") return json({ ...row, links: JSON.parse(row.links) });
  if (request.method === "DELETE") {
    await env.DB.batch([...erase(env, "builds", "creator = ?", row.handle), ...erase(env, "creators", "handle = ?", row.handle)]);
    return json({});
  }
  if (request.method !== "PUT") throw new Refused("method", 405);
  if (row.state === "blocked") throw new Refused("blocked", 403);
  await env.DB.prepare("UPDATE creators SET name = ?, bio = ?, links = ?, state = 'pending', updated = ? WHERE handle = ? AND state <> 'blocked'").bind(...profile(await input(request)), now, row.handle).run();
  return json({ handle: row.handle });
}

async function report(request, env) {
  const value = await input(request);
  const table = new Map([["build", ["builds", "id"]], ["creator", ["creators", "handle"]]]).get(value.kind);
  if (!table || typeof value.reason !== "string" || !Object.hasOwn(REASONS, value.reason)) throw new Refused("input");
  const target = line(value.target, 30);
  // Zehn offene Meldungen zum selben Ziel reichen, um es anzusehen.
  const { open } = await env.DB.prepare("SELECT count(*) AS open FROM reports WHERE done = 0 AND kind = ? AND target = ?").bind(value.kind, target).first();
  if (open >= 10) return json({}, 201);
  if (!(await env.DB.prepare(`SELECT 1 FROM ${table[0]} WHERE ${table[1]} = ?`).bind(target).first())) throw new Refused("missing", 404);
  // Die Obergrenze schützt nur die Datenbank. Die Prüfliste zeigt ohnehin jedes Ziel einmal, bevor eines zum zweiten Mal kommt.
  const { meta } = await env.DB.prepare("INSERT INTO reports (kind, target, reason, note, created) SELECT ?, ?, ?, ?, ? WHERE (SELECT count(*) FROM reports WHERE done = 0) < 5000")
    .bind(value.kind, target, value.reason, prose(value.note, 1000), Date.now()).run();
  if (!meta.changes) throw new Refused("slow", 429);
  return json({}, 201);
}

async function admin(request, env) {
  if (!env.ADMIN_KEY || (await hash(bearer(request))) !== (await hash(env.ADMIN_KEY))) throw new Refused("key", 403);
  if (request.method === "GET") {
    const [builds, people, reports, blocked] = await env.DB.batch([
      env.DB.prepare("SELECT id, title, about, guide, changes, class, ascendancy, level, skill, creator, updated, (SELECT json_group_array(DISTINCT atom) FROM json_tree(builds.data) WHERE type = 'text' AND key IN ('title', 'name')) AS names FROM builds WHERE state = 'pending' ORDER BY updated LIMIT 50"),
      env.DB.prepare("SELECT handle, name, bio, links, updated FROM creators WHERE state = 'pending' ORDER BY updated LIMIT 50"),
      env.DB.prepare("SELECT id, kind, target, reason, note, created FROM reports WHERE done = 0 ORDER BY row_number() OVER (PARTITION BY kind, target ORDER BY created), created LIMIT 100"),
      // Was sein Besitzer gelöscht hat, ist leer und bleibt gesperrt.
      env.DB.prepare("SELECT 'build' AS kind, id AS target, title AS name, updated FROM builds WHERE state = 'blocked' AND pob <> '' UNION ALL SELECT 'creator', handle, name, updated FROM creators WHERE state = 'blocked' AND name <> '' ORDER BY updated DESC LIMIT 100"),
    ]);
    return json({ builds: builds.results, creators: people.results, reports: reports.results, blocked: blocked.results });
  }
  const value = await input(request);
  const target = line(value.target, 30);
  if (value.kind === "report") await env.DB.prepare("UPDATE reports SET done = 1 WHERE id = ?").bind(Number(target) || 0).run();
  else if (value.kind === "build" && ["public", "link", "blocked"].includes(value.state)) {
    // Nur freigeben, was auch angesehen wurde: `updated` muss noch stimmen.
    const { meta } = await env.DB.prepare("UPDATE builds SET state = ?1 WHERE id = ?2 AND pob <> '' AND (?1 <> 'public' OR (state = 'pending' AND updated = ?3))").bind(value.state, target, Number(value.updated) || 0).run();
    if (!meta.changes) throw new Refused("changed", 409);
  } else if (value.kind === "creator" && ["public", "pending", "blocked"].includes(value.state)) {
    // pending: entsperren. Öffentlich wird das Profil erst wieder nach einem neuen Blick.
    const { meta } = await env.DB.prepare("UPDATE creators SET state = ?1 WHERE handle = ?2 AND name <> '' AND (?1 = 'blocked' OR (?1 = 'pending' AND state = 'blocked') OR (?1 = 'public' AND state = 'pending' AND updated = ?3))").bind(value.state, target, Number(value.updated) || 0).run();
    if (!meta.changes) throw new Refused("changed", 409);
    if (value.state === "blocked" && value.builds === true) await env.DB.prepare("UPDATE builds SET state = 'blocked' WHERE creator = ?").bind(target).run();
  } else throw new Refused("input");
  return json({});
}

async function api(path, request, env) {
  const reads = ["GET", "HEAD"].includes(request.method);
  if (!reads || ["/api/admin", "/api/stash/app"].includes(path)) await slow(request, env);
  if (path.startsWith("/api/prices") && reads) {
    const found = await prices(path, new URL(request.url).searchParams.get("league"), env.DB);
    if (found) return found;
  }
  if (path === "/api/creators") return creators(request, env);
  if (path === "/api/admin" && ["GET", "POST"].includes(request.method)) return admin(request, env);
  if (path === "/api/reports" && request.method === "POST") return report(request, env);
  if (path === "/api/builds" && request.method === "POST") return createBuild(request, env);
  if (/^\/api\/(login|logout|account|saved|stash)(\/|$)/.test(path)) return account(path, request, env);
  const id = /^\/api\/builds\/(\w{10})$/.exec(path)?.[1];
  if (id && request.method === "PUT") return changeBuild(id, request, env);
  if (id && request.method === "GET") {
    const row = await owned(id, request, env);
    const { data } = await env.DB.prepare("SELECT data FROM builds WHERE id = ?").bind(id).first();
    return json({ ...row, tags: JSON.parse(row.tags), guide: JSON.parse(row.guide), stages: JSON.parse(data).specs.map((spec) => spec.title), changes: undefined });
  }
  if (id && request.method === "DELETE") {
    await owned(id, request, env);
    await env.DB.batch(erase(env, "builds", "id = ?", id));
    return json({});
  }
  throw new Refused("missing", 404);
}

// Namen erscheinen öffentlich erst nach Freigabe, auch wenn ein Creator ihn später ändert.
const LISTED = "SELECT b.id, b.title, b.class, b.ascendancy, b.level, b.skill, b.tags, b.updated, b.lang, b.other, b.picked, c.handle AS creator, c.name FROM builds b LEFT JOIN creators c ON c.handle = b.creator AND c.state = 'public' WHERE b.state = 'public'";
// Unsere eigenen Guides gibt es in beiden Sprachen. `other` hält Titel, Text und Guide der zweiten.
const inLanguage = (row, lang) => ({ ...row, ...(row.lang === lang ? {} : JSON.parse(row.other)) });

async function show(path, lang, url, env) {
  if (path === "/builds/") {
    const q = line(url.searchParams.get("q"), 60);
    // lower() in SQLite kennt keine Umlaute.
    const small = "lower(replace(replace(replace(b.title || ' ' || ifnull(b.other ->> 'title', '') || ' ' || b.skill || ' ' || b.ascendancy, 'Ä', 'ä'), 'Ö', 'ö'), 'Ü', 'ü'))";
    const chosen = BASE_CLASSES.find((name) => name === url.searchParams.get("class")) ?? "";
    const number = Math.min(200, Math.max(1, Math.trunc(Number(url.searchParams.get("page"))) || 1));
    const start = !q && !chosen && number === 1;
    const [{ results }, picked] = await env.DB.batch([
      env.DB.prepare(`${LISTED} AND (?1 = '' OR b.class = ?1) AND (?2 = '' OR instr(${small}, ?2)) AND (?5 = 0 OR b.picked = 0) ORDER BY b.updated DESC LIMIT ?3 OFFSET ?4`).bind(chosen, q.toLowerCase(), PAGE + 1, (number - 1) * PAGE, q || chosen ? 0 : 1),
      env.DB.prepare(`${LISTED.replace("b.other,", "b.other, b.guide,")} AND b.picked > 0 AND ? ORDER BY b.picked`).bind(start ? 1 : 0),
    ]);
    return page(list({ lang, picked: picked.results.map((row) => inLanguage(row, lang)), builds: results.slice(0, PAGE).map((row) => inLanguage(row, lang)), q, chosen, page: number, more: results.length > PAGE }));
  }
  if (path === "/builds/new/") return page(buildForm({ lang, sitekey: env.TURNSTILE_SITEKEY }));
  if (path === "/creator/") return page(creatorForm({ lang, sitekey: env.TURNSTILE_SITEKEY }));
  if (path === "/try/") return page(tryOut(lang), 200, " 'self'");
  if (path === "/acts/") return page(acts(lang));
  if (path === "/atlas/") return page(atlas(lang));
  if (path === "/prices/") return page(pricesPage(lang));
  if (path === "/planner/") return page(planner(lang));
  if (path === "/account/") return page(accountPage(lang));
  if (path === "/stash/") return page(stashPage(lang));
  if (path === "/rules/") return page(rules(lang));
  if (path === "/review/") return page(review(lang));

  const [, id, rest] = /^\/b\/(\w{10})(\/edit|\/pob)?$/.exec(path) ?? [];
  if (id) {
    const row = await env.DB.prepare(
      "SELECT b.id, b.title, b.about, b.lang, b.guide, b.class, b.ascendancy, b.level, b.skill, b.data, b.pob, b.changes, b.state, b.updated, b.other, b.picked, c.handle AS creator, c.name, c.links FROM builds b LEFT JOIN creators c ON c.handle = b.creator AND (c.state = 'public' OR (c.state = 'pending' AND b.state <> 'public')) WHERE b.id = ?",
    ).bind(id).first();
    if (row?.state === "blocked") return page(message(lang, path, "blocked"), 410);
    if (row && rest === "/pob") return new Response(row.pob, { headers: { "content-type": "text/plain; charset=utf-8", "x-content-type-options": "nosniff", "x-robots-tag": "noindex", "cache-control": "no-cache" } });
    if (row && rest === "/edit") return page(buildForm({ lang, id }));
    if (row) return page(build({ lang, row: inLanguage(row, lang), data: JSON.parse(row.data) }), 200, PLAYERS);
  }
  const handle = /^\/c\/([a-z0-9_-]{3,24})$/.exec(path)?.[1];
  if (handle) {
    const row = await env.DB.prepare("SELECT handle, name, bio, links, state FROM creators WHERE handle = ?").bind(handle).first();
    if (row?.state === "blocked") return page(message(lang, path, "blocked"), 410);
    if (row) {
      const { results } = await env.DB.prepare(`${LISTED} AND b.creator = ? ORDER BY b.updated DESC LIMIT 100`).bind(handle).all();
      return page(creator({ lang, row, builds: results.map((one) => inLanguage(one, lang)) }), 200, PLAYERS);
    }
  }
  return page(message(lang, path, "missing"), 404);
}

// Geteilte Links zeigen Deutsch. Wer kein Deutsch eingestellt hat, landet bei Englisch, außer er hat selbst umgeschaltet.
function wantsEnglish(path, request) {
  const languages = request.headers.get("accept-language");
  return /^\/[bc]\/[\w-]+$/.test(path) && languages && !/\bde\b/i.test(languages) && !request.headers.get("referer")?.startsWith(`${new URL(request.url).origin}/`);
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const english = url.pathname === "/en" || url.pathname.startsWith("/en/");
    const lang = english ? "en" : "de";
    const path = english ? url.pathname.slice(3) || "/" : url.pathname;
    const isApi = url.pathname.startsWith("/api/");
    try {
      if (isApi) return await api(url.pathname, request, env);
      if (url.pathname === "/auth/steam" && request.method === "GET") return await steamReturn(request, env);
      if (!["GET", "HEAD"].includes(request.method)) return new Response(null, { status: 405, headers: { allow: "GET, HEAD" } });
      if (["/builds", "/builds/new", "/creator", "/rules", "/review", "/account", "/stash", "/planner", "/acts", "/atlas", "/prices", "/try", "/wiki"].includes(path)) return Response.redirect(`${url.origin}${url.pathname}/${url.search}`, 301);
      if (path === "/impressum" || path === "/impressum/") return Response.redirect("https://sven-neurath.de/impressum/", 302);
      if (path === "/datenschutz" || path === "/datenschutz/" || path === "/privacy" || path === "/privacy/") return Response.redirect(`${url.origin}${english ? "/en" : ""}/rules/#data`, 302);
      if (/^\/(b\/\w{10}(\/edit)?|c\/[a-z0-9_-]{3,24})\/$/.test(path)) return Response.redirect(`${url.origin}${url.pathname.slice(0, -1)}${url.search}`, 301);
      if (!english && wantsEnglish(path, request)) return new Response(null, { status: 302, headers: { location: `/en${path}`, vary: "accept-language, referer", "cache-control": "no-store" } });
      return await show(path, lang, url, env);
    } catch (error) {
      if (isApi && error instanceof Refused) return json({ error: error.message }, error.status);
      // Ohne Adresse und Inhalt: der Pfad kann private Links enthalten.
      console.error(JSON.stringify({ message: "request failed", method: request.method, api: isApi, error: error instanceof Error ? error.message : String(error) }));
      return isApi ? json({ error: "broken" }, 500) : page(message(lang, path, "broken"), 500);
    }
  },
  async scheduled(event, env) {
    if (event.cron === PRICES) await reader(env).market(event.scheduledTime);
    else await sweep(env);
  },
};
