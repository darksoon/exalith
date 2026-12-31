// Preisverlauf aus GGGs öffentlicher Währungsbörse (stündliche Zusammenfassung). Gerechnet wird wie in crates/core/src/rates.rs.
const URL = "https://web.poecdn.com/api/currency-exchange/poe2";
const ITEM = "Metadata/Items/Currency/";
const [EX, DIVINE, CHAOS] = ["CurrencyAddModToRare", "CurrencyModValues", "CurrencyRerollRare"].map((id) => ITEM + id);
// Unter diesem Gegenwert ist ein Kurs Zufall, und ein, zwei teure Sphären für viele billige Stücke sind oft vertippt.
const MIN_VOLUME = 20;
const MIN_COINS = 3;
// Drei Stunden zusammen ergeben einen Punkt: mehr Waren haben einen Kurs, einzelne Käufe zählen weniger.
export const STEP = 3;
// Eine Woche und ein Punkt davor, ein Tag Umsatz.
const WEEK = (7 * 24) / STEP + 1;
const DAY = 24 / STEP;
const MOST_SLOTS = 4;
// Fehlende Abschnitte kosten kaum Zeit, aber Anfragen: höchstens 50 darf ein Aufruf stellen.
const MOST_TRIES = 12;

export const short = (id) => id.slice(id.lastIndexOf("/") + 1);
const round = (n) => Number(n.toPrecision(4));

// Die laufende Liga ist die mit den meisten Märkten. Private Ligen tragen ihre Nummer im Namen.
export function leagues(digest) {
  const count = new Map();
  for (const { league } of digest.markets) if (!/^HC |\(PL\d+\)|^(Standard|Hardcore|Early Access)$/.test(league)) count.set(league, (count.get(league) ?? 0) + 1);
  const [main] = [...count].sort((a, b) => b[1] - a[1])[0] ?? [];
  return main ? { sc: main, hc: `HC ${main}` } : null;
}

// Eine Stunde einer Liga: was gegen welche Münze gehandelt wurde, als [Gegenwert in Exalted, Stück].
export function hour(digest, league) {
  const traded = new Map([[EX, new Map()], [DIVINE, new Map()], [CHAOS, new Map()]]);
  for (const market of digest.markets) {
    if (market.league !== league) continue;
    const [a, b] = market.market_pair;
    const [va, vb] = [market.volume_traded[a], market.volume_traded[b]];
    if (!(va > 0 && vb > 0)) continue;
    traded.get(a)?.set(b, [va, vb]);
    traded.get(b)?.set(a, [vb, va]);
  }
  const worth = (coin) => {
    const [ex, pieces] = traded.get(EX).get(coin) ?? [0, 1];
    return ex >= MIN_VOLUME ? ex / pieces : null;
  };
  const divine = worth(DIVINE);
  if (!divine) return null;
  const goods = new Map();
  for (const [coin, each] of [[EX, 1], [DIVINE, divine], [CHAOS, worth(CHAOS)]]) {
    if (!each) continue;
    for (const [good, [coins, pieces]] of traded.get(coin)) {
      if (coins < MIN_COINS && pieces > coins) continue;
      if (!goods.has(good)) goods.set(good, []);
      goods.get(good).push([coins * each, pieces]);
    }
  }
  return { divine, goods };
}

// Der Kurs, zu dem das mittlere Stück den Besitzer wechselte.
function middle(markets) {
  if (markets.reduce((sum, [ex]) => sum + ex, 0) < MIN_VOLUME) return null;
  markets.sort((a, b) => a[0] / a[1] - b[0] / b[1]);
  const half = markets.reduce((sum, [, pieces]) => sum + pieces, 0) / 2;
  let seen = 0;
  for (const [ex, pieces] of markets) if ((seen += pieces) >= half) return ex / pieces;
  return null;
}

// Mehrere Stunden, die jüngste zuerst: { Ware: [Exalted je Stück, gehandelt in Exalted] }.
export function together(hours) {
  const all = new Map();
  for (const { goods } of hours) for (const [good, markets] of goods) all.set(good, [...(all.get(good) ?? []), ...markets]);
  all.delete(EX);
  const out = {};
  for (const [good, markets] of all) {
    const each = good === DIVINE ? hours[0].divine : middle(markets);
    if (each) out[short(good)] = [round(each), Math.round(markets.reduce((sum, [ex]) => sum + ex, 0))];
  }
  return out;
}

// Die Übersicht um einen Punkt weiterschieben. Lücken sind null, der letzte Eintrag ist immer der jüngste.
export function roll(before, league, at, slot) {
  const same = before?.league === league;
  const old = same ? before.goods : {};
  // So viele Punkte fehlen seit dem letzten Mal.
  const gap = same ? Math.min(WEEK, Math.max(0, Math.round((at - before.hour) / STEP) - 1)) : 0;
  const goods = {};
  for (const id of new Set([...Object.keys(old), ...Object.keys(slot)])) {
    const [prices, volumes] = old[id] ?? [[], []];
    const [each, volume] = slot[id] ?? [null, 0];
    const next = [...prices, ...Array(gap).fill(null), each].slice(-WEEK);
    if (next.some((one) => one !== null)) goods[id] = [next, [...volumes, ...Array(gap).fill(0), volume].slice(-DAY)];
  }
  return { league, hour: at, goods };
}

export async function load(start) {
  const answer = await fetch(`${URL}/${start * 3600}`, { headers: { "user-agent": "exalith (+https://github.com/darksoon/exalith)" }, signal: AbortSignal.timeout(25_000) });
  if (!answer.ok) {
    await answer.body?.cancel();
    throw new Error(`exchange ${answer.status}`);
  }
  return answer.json();
}

// Ein Punkt für beide Liga-Arten. `at` ist sein Ende. Eine fehlende Stunde ist zu verschmerzen, drei nicht.
export async function slotAt(at, get = load) {
  const hours = { sc: [], hc: [] };
  let names;
  let failed;
  for (let start = at - 1; start >= at - STEP; start--) {
    try {
      const digest = await get(start);
      names ??= leagues(digest);
      for (const kind of Object.keys(hours)) {
        const one = names && hour(digest, names[kind]);
        if (one) hours[kind].push(one);
      }
    } catch (error) {
      failed = error;
    }
  }
  if (!hours.sc.length) throw failed ?? new Error("exchange empty");
  return Object.entries(hours).filter(([, list]) => list.length).map(([kind, list]) => ({ kind, league: names[kind], slot: together(list) }));
}

// Holt alles nach, was seit dem letzten Mal dazugekommen ist, höchstens einen halben Tag je Aufruf.
export async function collect(db, now, get = load) {
  const last = Math.floor(now / 3_600_000 / STEP) * STEP;
  const { results } = await db.prepare("SELECT kind, hour, data FROM market").all();
  const known = new Map(results.map((row) => [row.kind, JSON.parse(row.data)]));
  const from = results.length ? Math.max(...results.map((row) => row.hour)) + STEP : last;
  let done = 0;
  let tries = 0;
  for (let at = from; at <= last && done < MOST_SLOTS && tries <= MOST_TRIES; at += STEP) {
    // Fehlt so viel am Stück, geht es mit dem jüngsten weiter. Sonst hinge der Verlauf hier für immer fest.
    if (tries++ === MOST_TRIES && !done) at = last;
    let slots;
    try {
      slots = await slotAt(at, get);
    } catch (error) {
      // Die jüngste Stunde kommt manchmal später: nächstes Mal. Ein altes Loch bleibt ein Loch.
      if (at === last) throw error;
      continue;
    }
    await db.batch(slots.flatMap(({ kind, league, slot }) => {
      known.set(kind, roll(known.get(kind), league, at, slot));
      return [
        db.prepare("INSERT INTO market (kind, league, hour, data) VALUES (?, ?, ?, ?) ON CONFLICT (kind) DO UPDATE SET league = excluded.league, hour = excluded.hour, data = excluded.data").bind(kind, league, at, JSON.stringify(known.get(kind))),
        db.prepare("INSERT INTO prices (league, good, hour, points) SELECT ?1, key, ?2, CAST(?2 AS INTEGER) || ',' || (value ->> 0) || ',' || (value ->> 1) || ';' FROM json_each(?3) WHERE true ON CONFLICT (league, good) DO UPDATE SET points = points || excluded.points, hour = excluded.hour WHERE hour < excluded.hour").bind(league, at, JSON.stringify(slot)),
      ];
    }));
    done++;
  }
  return done;
}

const send = (body, type) => new Response(body, { headers: { "content-type": type, "cache-control": "public, max-age=300", "x-content-type-options": "nosniff", "cross-origin-resource-policy": "same-origin" } });

// Beides liegt fertig in der Datenbank. null: gibt es nicht.
export async function prices(path, kind, db) {
  const league = kind === "hc" ? "hc" : "sc";
  if (path === "/api/prices") {
    const row = await db.prepare("SELECT data FROM market WHERE kind = ?").bind(league).first();
    return row && send(row.data, "application/json");
  }
  // Kennungen haben auch Umlaute und Bindestriche: RuneOlrothsLegacyMjölner.
  const asked = /^\/api\/prices\/([\w%-]{1,120})$/.exec(path)?.[1];
  let good;
  try {
    good = asked && decodeURIComponent(asked);
  } catch {
    return null;
  }
  const row = good && (await db.prepare("SELECT p.points FROM market m JOIN prices p ON p.league = m.league AND p.good = ?2 WHERE m.kind = ?1").bind(league, good).first());
  return row ? send(row.points, "text/plain; charset=utf-8") : null;
}
