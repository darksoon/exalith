// Die Preisseite: Liste aller Waren der Währungsbörse und der Verlauf einer davon.
import { pick } from "./api.js";
import { lineChart, svg } from "./chart.js";
import { CHAOS, DIVINE, EX, convert, parse, row, slug } from "./marketmath.js";
import { el, german } from "./words.js";

const $ = (id) => document.getElementById(id);
const locale = german ? "de-DE" : "en-US";
const HOUR = 3_600_000;
const PAGE = 60;
const NAMES = { [EX]: ["Erhabene", "Exalted"], [DIVINE]: ["Göttliche", "Divine"], [CHAOS]: ["Chaos", "Chaos"] };
const numbers = new Intl.NumberFormat(locale, { maximumSignificantDigits: 3 });
const whole = new Intl.NumberFormat(locale, { notation: "compact", maximumSignificantDigits: 3 });
const percents = new Intl.NumberFormat(locale, { style: "percent", signDisplay: "exceptZero", maximumFractionDigits: 0 });
// Ab vier Stellen ohne Runden auf drei: 1.234 und nicht 1.230.
const number = (value) => (value >= 1000 ? new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(value) : numbers.format(value));
const money = (value, unit) => `${number(value)} ${pick(...NAMES[unit])}`;
// Billiges versteht man als Stückzahl besser.
const price = (value, unit) => (unit === EX && value < 0.2 ? pick(`${number(1 / value)} für 1 Erhabene`, `${number(1 / value)} for 1 Exalted`) : money(value, unit));
const day = (hour, style = { day: "numeric", month: "short" }) => new Intl.DateTimeFormat(german ? "de-DE" : "en-GB", style).format(hour * HOUR);

let goods = {};
let rows = [];
let divine = 1;
let kind = new URLSearchParams(location.search).get("league") === "hc" ? "hc" : "sc";
let group = "all";
let shown = PAGE;
let range = "all";
let unit = null;
const histories = new Map();

const load = async (path, as) => {
  const answer = await fetch(path);
  if (!answer.ok) throw new Error(`${path} ${answer.status}`);
  return answer[as]();
};
const history = (id) => {
  const key = `${kind} ${id}`;
  if (!histories.has(key)) {
    const got = load(`/api/prices/${encodeURIComponent(id)}${kind === "hc" ? "?league=hc" : ""}`, "text").then(parse);
    got.catch(() => histories.delete(key));
    histories.set(key, got);
  }
  return histories.get(key);
};
const name = (id) => goods[id][german ? 1 : 0];
const picture = (id, lazy = true) => (goods[id][2] ? el("img", { src: `/items/${goods[id][2]}.webp`, alt: "", loading: lazy && "lazy", decoding: "async" }) : null);

function moved(by, none = "–") {
  if (by === null) return el("span", { class: "none" }, none);
  const steady = Math.abs(by) < 0.005;
  return el("span", { class: steady ? "none" : by > 0 ? "up" : "down" }, `${steady ? "" : by > 0 ? "▲ " : "▼ "}${percents.format(Math.abs(by) < 0.005 ? 0 : by)}`);
}

// Die Woche als kleine Linie. Sie zeigt nur die Form, die Zahlen stehen daneben.
function spark(line) {
  const known = line.flatMap((v, i) => (v === null ? [] : [[i, v]]));
  if (known.length < 2) return null;
  const values = known.map(([, v]) => v);
  const [low, high] = [Math.min(...values), Math.max(...values)];
  // Kleine Schwankungen sollen klein aussehen: mindestens 10 % Spanne.
  const span = Math.max(high - low, high * 0.1);
  const base = (low + high - span) / 2;
  const path = known.map(([i, v], n) => `${n ? "L" : "M"}${((i / (line.length - 1)) * 118 + 1).toFixed(1)} ${(33 - ((v - base) / span) * 30).toFixed(1)}`).join("");
  return svg("svg", { class: "spark", viewBox: "0 0 120 36", width: 120, height: 36, "aria-hidden": "true" }, svg("path", { d: path }));
}

const SORTS = {
  volume: (a, b) => b.volume - a.volume,
  price: (a, b) => b.ex - a.ex,
  up: (a, b) => b.day - a.day,
  down: (a, b) => a.day - b.day,
  name: (a, b) => name(a.id).localeCompare(name(b.id), locale),
};

function draw() {
  const words = $("find").value.trim().toLowerCase();
  const sort = $("sort").value;
  let found = rows.filter(({ id }) => (group === "all" || goods[id][3] === group) && (!words || goods[id].slice(0, 2).some((one) => one.toLowerCase().includes(words))));
  // Wo kaum gehandelt wird, springt der Preis bei jedem Kauf: das ist kein Trend.
  if (sort === "up" || sort === "down") found = found.filter((one) => one.day !== null && one.volume >= divine * 100 && (sort === "up" ? one.day > 0 : one.day < 0));
  found.sort(SORTS[sort]);
  $("goods").replaceChildren(...found.slice(0, shown).map((one) => el("tr", { "aria-current": one.id === selected() && "true" },
    el("th", { scope: "row" }, el("a", { href: `#${address(one.id)}` }, el("span", { class: "pic" }, picture(one.id)), el("span", {}, name(one.id)))),
    el("td", { class: "line" }, spark(one.line)),
    el("td", { class: "price" }, price(one.now, one.unit)),
    el("td", { "data-label": pick("24 Stunden", "24 hours") }, moved(one.day)),
    el("td", { "data-label": pick("7 Tage", "7 days") }, moved(one.week)),
    el("td", { class: "volume", "data-label": pick("Umsatz", "Traded") }, `${whole.format(one.volume / divine)} ${pick(...NAMES[DIVINE])}`))));
  $("table-box").hidden = !found.length;
  $("none").hidden = found.length > 0;
  $("more").hidden = found.length <= shown;
  for (const button of $("groups").children) button.setAttribute("aria-pressed", button.value === group);
}

// Adresse der Ware ist ihr englischer Name. Gibt es ihn zweimal, bekommt der weniger gehandelte seine Kennung.
let addresses = new Map();
const address = (id) => addresses.get(id) ?? id;
function nameAll() {
  const taken = new Set();
  addresses = new Map(rows.toSorted(SORTS.volume).map(({ id }) => {
    const made = slug(goods[id][0]);
    const own = taken.has(made) ? id : made;
    taken.add(own);
    return [id, own];
  }));
}
const wanted = () => {
  try {
    return decodeURIComponent(location.hash.slice(1));
  } catch {
    return "";
  }
};
const selected = () => [...addresses].find(([, one]) => one === wanted())?.[0] ?? (rows.some((one) => one.id === DIVINE) ? DIVINE : rows[0]?.id);

let turn = 0;
async function detail() {
  const mine = ++turn;
  const id = selected();
  const one = rows.find((other) => other.id === id);
  if (!one) return;
  $("good").replaceChildren(el("span", { class: "pic" }, picture(id, false)), el("span", {}, name(id)));
  document.title = `${name(id)}: ${pick("Preisverlauf", "price history")} · Exalith`;
  $("now").textContent = price(one.now, one.unit);
  $("since").replaceChildren(el("span", {}, pick("24 Stunden ", "24 hours "), moved(one.day)), el("span", {}, pick("7 Tage ", "7 days "), moved(one.week)), el("span", {}, `${pick("Umsatz am Tag", "Traded per day")} ${whole.format(one.volume / divine)} ${pick(...NAMES[DIVINE])}`));
  const units = [EX, CHAOS, DIVINE].filter((coin) => coin !== id && rows.some((other) => other.id === coin || coin === EX));
  const use = units.includes(unit) ? unit : one.unit;
  $("units").replaceChildren(...units.map((coin) => el("button", { type: "button", value: coin, "aria-pressed": String(coin === use) }, pick(...NAMES[coin]))));
  let points;
  try {
    const [own, coin] = await Promise.all([history(id), use === EX ? null : history(use)]);
    points = convert(own, coin);
  } catch (error) {
    console.error(error);
    if (mine === turn) $("chart").replaceChildren(el("p", { class: "status bad" }, pick("Der Verlauf lädt gerade nicht. Bitte versuch es gleich noch einmal.", "The history isn't loading right now. Please try again in a moment.")));
    return;
  }
  if (mine !== turn) return;
  const end = points.at(-1)?.[0] ?? 0;
  const longest = end - (points[0]?.[0] ?? 0);
  // Nur Zeiträume anbieten, die wirklich kürzer sind als alles.
  for (const button of $("ranges").children) {
    button.hidden = button.value !== "all" && Number(button.value) * 24 >= longest;
    button.setAttribute("aria-pressed", String(button.value === range));
  }
  const seen = range === "all" ? points : points.filter(([at]) => at >= end - Number(range) * 24);
  if (seen.length < 2) {
    $("chart").replaceChildren(el("p", { class: "status" }, pick("Dafür gibt es noch zu wenige Preise.", "There aren't enough prices for this yet.")));
    $("table").replaceChildren();
    return;
  }
  const [first, last] = [seen[0], seen.at(-1)];
  lineChart($("chart"), seen, {
    unit: 24,
    height: 320,
    axis: number,
    value: (v) => money(v, use),
    label: (at) => day(at),
    when: (at) => day(at, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }),
    extra: ([, , volume]) => `${pick("Gehandelt", "Traded")}: ${whole.format(volume)} ${pick(...NAMES[EX])}`,
    summary: pick(`${name(id)} vom ${day(first[0])} bis ${day(last[0])}: von ${money(first[1], use)} auf ${money(last[1], use)}.`, `${name(id)} from ${day(first[0])} to ${day(last[0])}: from ${money(first[1], use)} to ${money(last[1], use)}.`),
  });
  // Je Tag der letzte Preis und die Spanne.
  const days = Map.groupBy(seen, ([at]) => day(at, { dateStyle: "medium" }));
  $("table").replaceChildren(...[...days].toReversed().map(([when, list]) => el("tr", {}, el("td", {}, when), ...[list.at(-1)[1], Math.min(...list.map((p) => p[1])), Math.max(...list.map((p) => p[1]))].map((v) => el("td", {}, number(v))))));
}

async function market() {
  const mine = ++turn;
  $("state").textContent = pick("Die Preise werden geladen.", "Loading prices.");
  $("state").classList.remove("bad");
  try {
    const got = await load(`/api/prices${kind === "hc" ? "?league=hc" : ""}`, "json");
    if (mine !== turn) return;
    const divines = got.goods[DIVINE]?.[0] ?? [];
    rows = Object.entries(got.goods).filter(([id]) => Object.hasOwn(goods, id)).map(([id, data]) => row(id, data, divines)).filter(Boolean);
    divine = rows.find((one) => one.id === DIVINE)?.ex ?? 1;
    nameAll();
    $("state").textContent = `${got.league}, ${pick("Stand", "as of")} ${day(got.hour, { day: "numeric", month: "long", hour: "2-digit", minute: "2-digit" })}`;
    $("market").hidden = false;
    for (const button of $("leagues").children) button.setAttribute("aria-pressed", String(button.value === kind));
    draw();
    await detail();
  } catch (error) {
    console.error(error);
    if (mine !== turn) return;
    $("state").textContent = pick("Die Preise laden gerade nicht. Bitte versuch es später noch einmal.", "Prices aren't loading right now. Please try again later.");
    $("state").classList.add("bad");
  }
}

const press = (box, act) => $(box).addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) act(button.value);
});
press("groups", (value) => { group = value; shown = PAGE; draw(); });
press("ranges", (value) => { range = value; detail(); });
press("units", (value) => { unit = value; detail().then(() => $("units").querySelector(`[value="${value}"]`)?.focus()); });
press("leagues", (value) => {
  if (value === kind) return;
  kind = value;
  window.history.replaceState(null, "", `${location.pathname}${kind === "hc" ? "?league=hc" : ""}${location.hash}`);
  market();
});
$("find").addEventListener("input", () => { shown = PAGE; draw(); });
$("sort").addEventListener("change", () => { shown = PAGE; draw(); });
$("more").addEventListener("click", () => { shown += PAGE; draw(); });
addEventListener("hashchange", () => {
  if (!rows.length) return;
  draw();
  detail();
  $("good").scrollIntoView({ behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth", block: "start" });
  $("good").focus({ preventScroll: true });
});
let width = innerWidth;
addEventListener("resize", () => {
  if (innerWidth === width || !rows.length) return;
  width = innerWidth;
  detail();
});

try {
  goods = await load("/data/goods.json", "json");
  await market();
} catch (error) {
  console.error(error);
  $("state").textContent = pick("Die Preise laden gerade nicht. Bitte lade die Seite neu.", "Prices aren't loading right now. Please reload the page.");
  $("state").classList.add("bad");
}
