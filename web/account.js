// Freiwilliges Konto: Anmeldung, Sitzung, eigene und gemerkte Builds.
import { Refused, bearer, hash, input, json, reader, secret, slow, text } from "./http.js";
import { steamId, steamUrl } from "./steam.js";

const DAY = 86_400_000;
const IDLE = 30 * DAY;
const LONGEST = 90 * DAY;
const FORGOTTEN = 730 * DAY;
const FRESH = 10 * 60_000;
export const MOST_BUILDS = 100;
const MOST_STASH = 1_500_000;

const cookie = (request, name) => new RegExp(`(?:^|; )__Host-${name}=([\\w-]{32})(?:;|$)`).exec(request.headers.get("cookie") ?? "")?.[1];
const setCookie = (name, value, seconds) => `__Host-${name}=${value}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=${seconds}`;

// Cookies schickt der Browser auch bei Anfragen mit, die eine fremde Seite auslöst. Ändern darf deshalb nur unsere eigene.
function sameOrigin(request) {
  const site = request.headers.get("sec-fetch-site");
  if (request.headers.get("origin") !== new URL(request.url).origin || (site && site !== "same-origin")) throw new Refused("origin", 403);
}

// Angemeldeter Nutzer oder null.
export async function user(request, env) {
  const value = cookie(request, "session");
  if (!value) return null;
  if (request.method !== "GET") sameOrigin(request);
  const now = Date.now();
  const key = await hash(value);
  const row = await env.DB.prepare("SELECT user AS id, created, seen FROM sessions WHERE hash = ? AND seen > ? AND created > ?").bind(key, now - IDLE, now - LONGEST).first();
  if (!row) return null;
  if (now - row.seen > DAY) await env.DB.batch([env.DB.prepare("UPDATE sessions SET seen = ? WHERE hash = ?").bind(now, key), env.DB.prepare("UPDATE users SET seen = ? WHERE id = ?").bind(now, row.id)]);
  return { id: row.id, session: key, fresh: now - row.created < FRESH };
}

async function signedIn(request, env) {
  const me = await user(request, env);
  if (!me) throw new Refused("login", 401);
  return me;
}

async function begin(request, env) {
  sameOrigin(request);
  const { lang } = await input(request);
  const state = secret();
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("DELETE FROM logins WHERE expires < ?").bind(now),
    env.DB.prepare("INSERT INTO logins (hash, lang, expires) VALUES (?, ?, ?)").bind(await hash(state), lang === "en" ? "en" : "de", now + FRESH),
  ]);
  const answer = json({ url: steamUrl(new URL(request.url).origin, state) });
  answer.headers.append("set-cookie", setCookie("login", state, FRESH / 1000));
  return answer;
}

// Rückweg von Steam: Adresse und Cookie müssen dieselbe Anmeldung meinen, und sie gilt genau einmal.
export async function steamReturn(request, env, ask) {
  const url = new URL(request.url);
  const to = (lang, error) => {
    const headers = new Headers({ location: `${lang === "en" ? "/en" : ""}/account/${error ? `?error=${error}` : ""}`, "cache-control": "no-store", "referrer-policy": "no-referrer" });
    headers.append("set-cookie", setCookie("login", "", 0));
    return new Response(null, { status: 303, headers });
  };
  const state = cookie(request, "login");
  if (!state || url.searchParams.getAll("state").join() !== state) return to("de", "expired");
  try {
    await slow(request, env);
  } catch {
    return to(/\bde\b/i.test(request.headers.get("accept-language") ?? "de") ? "de" : "en", "slow");
  }
  const now = Date.now();
  const login = await env.DB.prepare("DELETE FROM logins WHERE hash = ? AND expires > ? RETURNING lang").bind(await hash(state), now).first();
  if (!login) return to("de", "expired");
  if (url.searchParams.get("openid.mode") === "cancel") return to(login.lang, "cancelled");
  let steam;
  try {
    steam = await steamId(url, state, { ask });
  } catch {
    return to(login.lang, "steam");
  }
  if (!steam) return to(login.lang, "steam");

  const session = secret();
  const fresh = secret().slice(0, 16);
  const old = cookie(request, "session");
  // Ein batch() ist eine Transaktion: Auch zwei Klicks gleichzeitig ergeben nur ein Konto.
  await env.DB.batch([
    env.DB.prepare("INSERT INTO users (id, created, seen) SELECT ?1, ?3, ?3 WHERE NOT EXISTS (SELECT 1 FROM identities WHERE provider = 'steam' AND subject = ?2)").bind(fresh, steam, now),
    env.DB.prepare("INSERT INTO identities (provider, subject, user, created) SELECT 'steam', ?2, ?1, ?3 WHERE EXISTS (SELECT 1 FROM users WHERE id = ?1)").bind(fresh, steam, now),
    env.DB.prepare("DELETE FROM sessions WHERE hash = ?").bind(old ? await hash(old) : ""),
    env.DB.prepare("INSERT INTO sessions (hash, user, created, seen) SELECT ?1, user, ?3, ?3 FROM identities WHERE provider = 'steam' AND subject = ?2").bind(await hash(session), steam, now),
    env.DB.prepare("UPDATE users SET seen = ?2 WHERE id = (SELECT user FROM identities WHERE provider = 'steam' AND subject = ?1)").bind(steam, now),
  ]);
  const answer = to(login.lang);
  answer.headers.append("set-cookie", setCookie("session", session, LONGEST / 1000));
  return answer;
}

async function overview(me, env) {
  const [who, builds, creator, saved] = await env.DB.batch([
    env.DB.prepare("SELECT u.created, i.provider, substr(i.subject, -4) AS ends FROM users u JOIN identities i ON i.user = u.id WHERE u.id = ?").bind(me.id),
    env.DB.prepare("SELECT id, title, class, ascendancy, level, state, updated FROM builds WHERE owner = ?1 OR creator = (SELECT handle FROM creators WHERE owner = ?1) ORDER BY updated DESC LIMIT 200").bind(me.id),
    env.DB.prepare("SELECT handle, name, state FROM creators WHERE owner = ?").bind(me.id),
    env.DB.prepare("SELECT b.id, b.title, b.class, b.ascendancy, b.level, b.updated FROM saved s JOIN builds b ON b.id = s.build AND b.state <> 'blocked' WHERE s.user = ? ORDER BY s.created DESC LIMIT 200").bind(me.id),
  ]);
  return json({ ...who.results[0], fresh: me.fresh, builds: builds.results, creator: creator.results[0] ?? null, saved: saved.results });
}

// Wer den geheimen Schlüssel hat, darf den Build ins Konto holen. Der geheime Link gilt weiter.
async function claim(me, request, env) {
  const { keys } = await input(request);
  if (!Array.isArray(keys) || keys.length > 50 || !keys.every((key) => typeof key === "string" && /^[\w-]{16,100}$/.test(key))) throw new Refused("input");
  const hashes = await Promise.all(keys.map(hash));
  const list = JSON.stringify(hashes);
  const [builds, creators, known] = await env.DB.batch([
    env.DB.prepare(`UPDATE builds SET owner = ?1 WHERE id IN (SELECT id FROM builds WHERE owner IS NULL AND key_hash IN (SELECT value FROM json_each(?2)) LIMIT max(0, ${MOST_BUILDS} - (SELECT count(*) FROM builds WHERE owner = ?1)))`).bind(me.id, list),
    env.DB.prepare("UPDATE creators SET owner = ?1 WHERE handle = (SELECT handle FROM creators WHERE owner IS NULL AND key_hash IN (SELECT value FROM json_each(?2)) LIMIT 1) AND NOT EXISTS (SELECT 1 FROM creators WHERE owner = ?1)").bind(me.id, list),
    env.DB.prepare("SELECT key_hash FROM builds WHERE key_hash IN (SELECT value FROM json_each(?1)) UNION SELECT key_hash FROM creators WHERE key_hash IN (SELECT value FROM json_each(?1))").bind(list),
  ]);
  // dead: Schlüssel, zu denen es nichts mehr gibt. Der Browser kann sie vergessen.
  const alive = new Set(known.results.map((row) => row.key_hash));
  return json({ builds: builds.meta.changes, creators: creators.meta.changes, dead: keys.filter((_, i) => !alive.has(hashes[i])) });
}

// Neuer Zufallswert statt des alten Schlüssels: Der geheime Link führt danach ins Leere.
async function rotate(me, request, env) {
  const { id } = await input(request);
  const key = await hash(secret());
  const { meta } = id === "creator"
    ? await env.DB.prepare("UPDATE creators SET key_hash = ? WHERE owner = ?").bind(key, me.id).run()
    : await env.DB.prepare("UPDATE builds SET key_hash = ?1 WHERE id = ?2 AND (owner = ?3 OR creator = (SELECT handle FROM creators WHERE owner = ?3))").bind(key, String(id), me.id).run();
  if (!meta.changes) throw new Refused("missing", 404);
  return json({});
}

async function exported(me, env) {
  const [account, identities, sessions, creators, builds, saved, stashes] = await env.DB.batch([
    env.DB.prepare("SELECT created, seen FROM users WHERE id = ?").bind(me.id),
    env.DB.prepare("SELECT provider, subject, created FROM identities WHERE user = ?").bind(me.id),
    env.DB.prepare("SELECT created, seen FROM sessions WHERE user = ?").bind(me.id),
    env.DB.prepare("SELECT handle, name, bio, links, state, created, updated FROM creators WHERE owner = ?").bind(me.id),
    env.DB.prepare("SELECT id, title, about, guide, lang, video, tags, class, ascendancy, level, skill, pob, changes, creator, state, created, updated FROM builds WHERE owner = ?1 OR creator = (SELECT handle FROM creators WHERE owner = ?1)").bind(me.id),
    env.DB.prepare("SELECT build, created FROM saved WHERE user = ?").bind(me.id),
    env.DB.prepare("SELECT data, updated FROM stashes WHERE user = ?").bind(me.id),
  ]);
  const answer = withStash({ account: account.results[0], identities: identities.results, sessions: sessions.results, creators: creators.results, builds: builds.results, saved: saved.results, stashUpdated: stashes.results[0]?.updated ?? null }, stashes.results[0]?.data);
  answer.headers.set("content-disposition", 'attachment; filename="exalith.json"');
  return answer;
}

// Ein neuer Schlüssel löst den alten ab, die Kiste bleibt.
async function connect(me, env) {
  const key = secret();
  await env.DB.prepare("INSERT INTO stashes (user, key_hash, updated) VALUES (?1, ?2, ?3) ON CONFLICT (user) DO UPDATE SET key_hash = ?2").bind(me.id, await hash(key), Date.now()).run();
  return json({ key }, 201);
}

// Hier spricht die App, ohne Cookie. GET prüft nur den Schlüssel und gibt nichts heraus.
async function fromApp(request, env) {
  const key = await hash(bearer(request));
  const row = await env.DB.prepare("SELECT user FROM stashes WHERE key_hash = ?").bind(key).first();
  if (!row) throw new Refused("key", 403);
  if (request.method === "PUT") {
    const { data, error } = await reader(env).stash(await text(request.body, MOST_STASH));
    if (error) throw new Refused(error);
    const now = Date.now();
    const [{ meta }] = await env.DB.batch([
      env.DB.prepare("UPDATE stashes SET data = ?, updated = ? WHERE key_hash = ?").bind(data, now, key),
      env.DB.prepare("UPDATE users SET seen = ? WHERE id = ?").bind(now, row.user),
    ]);
    // Während des Hochladens gelöscht oder neu verbunden.
    if (!meta.changes) throw new Refused("key", 403);
  }
  return json({});
}

// Die Kiste liegt schon als geprüftes JSON da. Sie zu lesen und neu zu schreiben kostet bei großen zu viel Rechenzeit.
const withStash = (value, data) => new Response(`${JSON.stringify(value).slice(0, -1)},"stash":${data ?? "null"}}`, { headers: { ...Object.fromEntries(json({}).headers) } });

async function stash(me, request, env) {
  if (request.method === "DELETE") {
    await env.DB.prepare("DELETE FROM stashes WHERE user = ?").bind(me.id).run();
    return json({});
  }
  const row = await env.DB.prepare("SELECT data, updated FROM stashes WHERE user = ?").bind(me.id).first();
  return withStash({ connected: Boolean(row), updated: row?.data ? row.updated : null }, row?.data);
}

export async function account(path, request, env) {
  const { method } = request;
  if (path === "/api/login/steam" && method === "POST") return begin(request, env);
  if (path === "/api/stash/app" && ["GET", "PUT"].includes(method)) return fromApp(request, env);
  const me = await signedIn(request, env);
  if (path === "/api/stash" && ["GET", "DELETE"].includes(method)) return stash(me, request, env);
  if (path === "/api/stash/key" && method === "POST") return connect(me, env);
  if (path === "/api/account" && method === "GET") return overview(me, env);
  if (path === "/api/account/export" && method === "GET") return exported(me, env);
  if (path === "/api/account/claim" && method === "POST") return claim(me, request, env);
  if (path === "/api/account/rotate" && method === "POST") return rotate(me, request, env);
  const id = /^\/api\/saved\/(\w{10})$/.exec(path)?.[1];
  if (id && method === "PUT") {
    const { meta } = await env.DB.prepare("INSERT INTO saved (user, build, created) SELECT ?1, id, ?3 FROM builds WHERE id = ?2 AND state <> 'blocked' AND (SELECT count(*) FROM saved WHERE user = ?1) < 200 ON CONFLICT DO NOTHING").bind(me.id, id, Date.now()).run();
    if (!meta.changes) {
      const row = await env.DB.prepare("SELECT EXISTS (SELECT 1 FROM saved WHERE user = ?1 AND build = ?2) AS mine, EXISTS (SELECT 1 FROM builds WHERE id = ?2 AND state <> 'blocked') AS there").bind(me.id, id).first();
      if (!row.there) throw new Refused("missing", 404);
      if (!row.mine) throw new Refused("full", 403);
    }
    return json({});
  }
  if (id && method === "DELETE") {
    await env.DB.prepare("DELETE FROM saved WHERE user = ? AND build = ?").bind(me.id, id).run();
    return json({});
  }
  const leave = (value) => {
    value.headers.append("set-cookie", setCookie("session", "", 0));
    return value;
  };
  if (path === "/api/logout" && method === "POST") {
    const { all } = await input(request);
    await (all === true ? env.DB.prepare("DELETE FROM sessions WHERE user = ?").bind(me.id) : env.DB.prepare("DELETE FROM sessions WHERE hash = ?").bind(me.session)).run();
    return leave(json({}));
  }
  if (path === "/api/account" && method === "DELETE") {
    // Ein offen gelassener Rechner soll dafür nicht reichen.
    if (!me.fresh) throw new Refused("fresh", 403);
    await env.DB.batch([
      ...erase(env, "builds", "owner = ?1 OR creator = (SELECT handle FROM creators WHERE owner = ?1)", me.id),
      ...erase(env, "creators", "owner = ?", me.id),
      env.DB.prepare("DELETE FROM users WHERE id = ?").bind(me.id),
    ]);
    return leave(json({}));
  }
  throw new Refused("missing", 404);
}

// Löscht Builds oder Profile. Von Gesperrtem bleibt nur die leere Adresse, sonst ließe sich eine Sperre durch Löschen und Neuanlegen aufheben.
export function erase(env, table, where, ...values) {
  const empty = table === "builds"
    ? "title = '', about = '', video = '', tags = '[]', class = '', ascendancy = '', level = 0, skill = '', data = '{}', pob = '', changes = '[]', guide = '{}', other = '{}', creator = NULL"
    : "name = '', bio = '', links = '[]'";
  return [
    env.DB.prepare(`UPDATE ${table} SET ${empty}, owner = NULL, key_hash = hex(randomblob(32)) WHERE state = 'blocked' AND (${where})`).bind(...values),
    env.DB.prepare(`DELETE FROM ${table} WHERE state <> 'blocked' AND (${where})`).bind(...values),
  ];
}

// Täglich: Abgelaufenes weg, auch Profile vergessener Konten. Builds vergessener Konten bleiben, sie gehören dann nur noch dem geheimen Link.
export async function sweep(env) {
  const now = Date.now();
  await env.DB.batch([
    env.DB.prepare("DELETE FROM logins WHERE expires < ?").bind(now),
    env.DB.prepare("DELETE FROM sessions WHERE seen < ? OR created < ?").bind(now - IDLE, now - LONGEST),
    ...erase(env, "creators", "owner IN (SELECT id FROM users WHERE seen < ?)", now - FORGOTTEN),
    env.DB.prepare("DELETE FROM users WHERE seen < ?").bind(now - FORGOTTEN),
    env.DB.prepare("DELETE FROM reports WHERE done = 1 AND created < ?").bind(now - 365 * DAY),
    // Das Ziel hat sein Besitzer selbst gelöscht.
    env.DB.prepare("UPDATE reports SET done = 1 WHERE done = 0 AND CASE kind WHEN 'build' THEN NOT EXISTS (SELECT 1 FROM builds WHERE id = target AND pob <> '') ELSE NOT EXISTS (SELECT 1 FROM creators WHERE handle = target AND name <> '') END"),
  ]);
}
