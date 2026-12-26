// Die Kiste im Konto: was sie wert ist, wie sich das entwickelt und was davon weg kann.
import { account, call, pick } from "./api.js";
import { el, german } from "./words.js";

const $ = (id) => document.getElementById(id);
const DAY = 86_400_000;
const status = $("status");
const say = (text, bad = false) => {
  status.textContent = text;
  status.classList.toggle("bad", bad);
};
const locale = german ? "de-DE" : "en-GB";
const number = (value) => new Intl.NumberFormat(german ? "de-DE" : "en-US", { maximumSignificantDigits: 2 }).format(value);
const day = (n, style) => new Intl.DateTimeFormat(locale, { timeZone: "UTC", ...(style ?? { day: "numeric", month: "short" }) }).format(n * DAY);
// Zwei signifikante Stellen reichen, das sind Angebotspreise.
// Unter 1 Exalted bietet niemand ein Item an, nur die Währungsbörse rechnet kleiner.
const money = (divine, rate, least = 1) => (divine >= 1 || !rate ? `${number(divine)} Divine` : `${number(Math.max(least, divine * rate))} Exalted`);

function range(low, high, rate) {
  const [from, to] = [money(low, rate), money(high, rate)];
  if (from === to) return to;
  const unit = to.slice(to.indexOf(" "));
  return `${from.endsWith(unit) ? from.slice(0, -unit.length) : from} – ${to}`;
}

// Eine grobe Schätzung, die so weit auseinanderliegt, hat keine brauchbare Obergrenze.
const guessed = (item) => item.rough && item.high > item.low * 5;
const likely = (item) => (item.high === null ? -1 : item.rough ? item.low : item.high);
let items = [];
let show = "all";
let sort = "worth";

// Letzter gegen vorigen Tagespreis. Kleine Schwankungen sind Rauschen.
function change(item) {
  const [before, last] = item.prices.slice(-2);
  if (!last || item.high === null || item.rough || !before[1]) return null;
  const by = last[1] / before[1] - 1;
  return Math.abs(by) >= 0.1 ? { by, days: last[0] - before[0] } : null;
}
const KINDS = {
  all: [["Alles", "Everything"], () => true],
  keep: [["Für deinen Build", "For your build"], (item) => item.keep === true],
  sell: [["Verkaufen", "Sell"], (item) => (item.sell ? true : item.keep === false && item.high !== null && !item.amount && known(item)[1] === "gear")],
  up: [["Steigt", "Rising"], (item) => change(item)?.by > 0],
  down: [["Fällt", "Falling"], (item) => change(item)?.by < 0],
};

// Grafik und Bereich stehen nach Namen in einer Liste, in der Sprache, in der die App geschickt hat.
let art = {};
const known = (item) => art[item.name] ?? art[item.base] ?? [null, item.lines.length || item.base ? "gear" : "other"];
const AREAS = [["gear", ["Ausrüstung", "Gear"]], ["currency", ["Währung", "Currency"]], ["rune", ["Runen und Seelenkerne", "Runes and soul cores"]], ["other", ["Sonstiges", "Everything else"]]];

function card(item) {
  const moved = change(item);
  const percent = moved && new Intl.NumberFormat(german ? "de-DE" : "en-US", { style: "percent", signDisplay: "always", maximumFractionDigits: 0 }).format(moved.by);
  const [file, area] = known(item);
  const picture = file && el("img", { src: `/items/${file}.webp`, alt: "", loading: "lazy", decoding: "async" });
  return el("li", { class: item.keep === true ? "good" : "" },
    el("div", { class: "art" }, picture, item.amount > 1 && el("span", { class: "amount" }, new Intl.NumberFormat(locale).format(item.amount))),
    el("div", { class: "what" }, el("h4", {}, item.name), item.base && el("p", {}, item.base),
      item.high === null ? el("p", {}, pick("Kein Preis", "No price")) : el("b", { class: "price" }, item.amount ? money(item.high, item.rate, 0) : guessed(item) ? pick(`ab ${money(item.low, item.rate)}`, `from ${money(item.low, item.rate)}`) : range(item.low, item.high, item.rate)),
      item.amount > 1 && item.piece && el("p", {}, item.piece),
      item.rough && el("p", {}, pick("Grob geschätzt", "Rough estimate")),
      moved && el("p", { class: moved.by > 0 ? "up" : "down" }, moved.days === 1 ? pick(`${percent} seit gestern`, `${percent} since yesterday`) : pick(`${percent} in ${moved.days} Tagen`, `${percent} in ${moved.days} days`))),
    (item.keep === true || item.sell || item.asking) && el("div", { class: "tips" },
      item.keep === true && el("p", { class: "up" }, [item.slot, item.when || pick("bringt dir jetzt etwas", "helps you now")].filter(Boolean).join(": ")),
      item.sell ? el("p", {}, el("b", {}, pick(`Verkaufen für ${item.sell.value}. `, `Sell for ${item.sell.value}. `)), item.sell.rest) : item.asking && el("p", {}, item.asking)),
    area === "gear" && item.lines.length > 0 && el("details", {}, el("summary", {}, pick("Eigenschaften", "Modifiers")), el("ul", {}, ...item.lines.map((line) => el("li", {}, line)))));
}

function draw() {
  const words = $("find").value.trim().toLowerCase();
  const found = items.filter(KINDS[show][1]).filter((item) => !words || [item.name, item.base, ...item.lines].join("\n").toLowerCase().includes(words));
  if (sort === "worth") found.sort((a, b) => likely(b) - likely(a));
  else if (sort === "name") found.sort((a, b) => a.name.localeCompare(b.name, locale));
  $("items").replaceChildren(...AREAS.map(([key, name]) => [name, found.filter((item) => known(item)[1] === key)]).filter(([, list]) => list.length).map(([name, list]) =>
    el("section", {}, el("h3", {}, `${pick(...name)} `, el("span", {}, String(list.length))), el("ol", { class: "cards" }, ...list.map(card)))));
  $("none").hidden = found.length > 0;
  for (const button of $("kinds").children) button.setAttribute("aria-pressed", button.value === show);
}

const SVG = "http://www.w3.org/2000/svg";
function svg(tag, attrs, ...kids) {
  const node = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
  node.append(...kids);
  return node;
}

// Gesamtwert je Tag. Lücken bleiben als gerade Strecke stehen, die Punkte sind echte Messungen.
function chart(days) {
  const box = $("chart");
  $("history").hidden = days.length < 2;
  if (days.length < 2) return;
  const [W, H, left, right, top, bottom] = [Math.max(300, box.clientWidth), 240, 44, 16, 14, 28];
  const first = days[0][0];
  const span = days.at(-1)[0] - first;
  const most = Math.max(...days.map(([, v]) => v)) || 1;
  const unit = 10 ** Math.floor(Math.log10(most / 3));
  const step = [1, 2, 5, 10].map((n) => n * unit).find((n) => most / n <= 4);
  const peak = Math.ceil(most / step - 1e-9) * step;
  const x = (d) => left + ((d - first) / span) * (W - left - right);
  const y = (v) => H - bottom - (v / peak) * (H - top - bottom);
  const grid = [];
  for (let i = 0; i * step <= peak * 1.001; i++) {
    const label = svg("text", { x: left - 9, y: y(i * step) + 5, "text-anchor": "end" });
    label.textContent = number(i * step);
    grid.push(svg("line", { class: "grid", x1: left, x2: W - right, y1: y(i * step), y2: y(i * step) }), label);
  }
  const ticks = Math.min(span, W < 500 ? 2 : 5);
  for (let i = 0; i <= ticks; i++) {
    const at = first + Math.round((span * i) / ticks);
    const label = svg("text", { x: x(at), y: H - 6, "text-anchor": i === 0 ? "start" : i === ticks ? "end" : "middle" });
    label.textContent = day(at);
    grid.push(label);
  }
  const path = days.map(([d, v], i) => `${i ? "L" : "M"}${x(d).toFixed(1)} ${y(v).toFixed(1)}`).join("");
  const cross = svg("line", { class: "cross", y1: top, y2: H - bottom, x1: 0, x2: 0 });
  const dot = svg("circle", { class: "dot", r: 5 });
  const tip = el("div", { class: "tip", hidden: true });
  const summary = pick(`Gesamtwert vom ${day(first)} bis ${day(days.at(-1)[0])}: von ${number(days[0][1])} auf ${number(days.at(-1)[1])} Divine.`, `Total value from ${day(first)} to ${day(days.at(-1)[0])}: from ${number(days[0][1])} to ${number(days.at(-1)[1])} Divine.`);
  const picture = svg("svg", { viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: "img", tabindex: 0, "aria-label": summary },
    ...grid, svg("path", { class: "area", d: `${path}L${x(days.at(-1)[0])} ${y(0)}L${x(first)} ${y(0)}Z` }), svg("path", { class: "line", d: path }), cross, dot);
  let at = days.length - 1;
  const point = (i, active) => {
    at = i;
    const [d, v] = days[i];
    for (const end of ["x1", "x2"]) cross.setAttribute(end, x(d));
    dot.setAttribute("cx", x(d));
    dot.setAttribute("cy", y(v));
    cross.classList.toggle("on", active);
    tip.hidden = !active;
    if (!active) return;
    tip.replaceChildren(el("b", {}, `${number(v)} Divine`), el("span", {}, day(d, { weekday: "short", day: "numeric", month: "short" })));
    tip.style.left = `${Math.max(0, Math.min(W - tip.offsetWidth, x(d) - tip.offsetWidth / 2))}px`;
    tip.style.top = `${Math.max(0, y(v) - tip.offsetHeight - 14)}px`;
  };
  const rest = () => point(days.length - 1, false);
  picture.addEventListener("pointermove", (event) => {
    const mouse = event.clientX - picture.getBoundingClientRect().left;
    point(days.reduce((best, [d], i) => (Math.abs(x(d) - mouse) < Math.abs(x(days[best][0]) - mouse) ? i : best), 0), true);
  });
  picture.addEventListener("pointerleave", rest);
  picture.addEventListener("blur", rest);
  picture.addEventListener("keydown", (event) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    point(Math.max(0, Math.min(days.length - 1, at + by)), true);
  });
  box.replaceChildren(picture, tip);
  rest();
  $("table").replaceChildren(...days.toReversed().map(([d, v]) => el("tr", {}, el("td", {}, day(d, { dateStyle: "medium" })), el("td", {}, number(v)))));
}

function connection({ connected, updated }) {
  $("connect-title").textContent = connected ? pick("Verbindung zur App", "Connection to the app") : pick("App verbinden", "Connect the app");
  $("steps").hidden = connected && Boolean(updated);
  $("make-key").textContent = connected ? pick("Neuen Schlüssel erstellen", "Create a new key") : pick("Schlüssel erstellen", "Create key");
  $("make-key").className = updated ? "plainlink" : "primary";
  $("drop").hidden = !connected;
}

function view(got) {
  $("signin").hidden = true;
  $("connection").hidden = false;
  connection(got);
  $("full").hidden = !got.stash;
  if (!got.stash) return;
  const { stash } = got;
  items = stash.items.map((item) => ({ ...item, rate: stash.rate }));
  const priced = items.filter((item) => item.high !== null);
  // Grobe Schätzungen zählen wie in der App nur mit dem schnellen Preis.
  const low = priced.reduce((sum, item) => sum + item.low, 0);
  const high = priced.reduce((sum, item) => sum + likely(item), 0);
  $("total").textContent = priced.length ? range(low, high, stash.rate) : pick("Noch keine Preise", "No prices yet");
  const when = new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(got.updated);
  $("facts").textContent = pick(`${priced.length} von ${items.length} Items haben einen Preis. Liga ${stash.league}, Stand ${when}. Das sind Angebotspreise, keine sicheren Verkäufe.`,
    `${priced.length} of ${items.length} items have a price. ${stash.league} league, as of ${when}. These are asking prices, not guaranteed sales.`);
  $("kinds").replaceChildren(...Object.entries(KINDS).map(([key, [name, fits]]) => [key, name, items.filter(fits).length]).filter(([key, , n]) => key === "all" || n).map(([key, name, n]) =>
    el("button", { type: "button", value: key, onclick: () => { show = key; draw(); } }, `${pick(...name)} `, el("span", {}, String(n)))));
  if (![...$("kinds").children].some((button) => button.value === show)) show = "all";
  draw();
  chart(stash.days);
  let width = innerWidth;
  onresize = () => {
    if (width === innerWidth) return;
    width = innerWidth;
    chart(stash.days);
  };
}

async function load() {
  try {
    const got = await call("GET", "/api/stash");
    // Ohne Bilder geht es auch.
    if (got.stash) art = await fetch(`/data/items-${got.stash.lang}.json`).then((answer) => (answer.ok ? answer.json() : {})).catch(() => ({}));
    view(got);
    account.remember();
  } catch (error) {
    if (error.code === "login") {
      account.forget();
      $("signin").hidden = false;
      for (const id of ["full", "connection"]) $(id).hidden = true;
    } else say(error.message, true);
  }
}

async function run(button, work) {
  button.disabled = true;
  try {
    say((await work()) ?? "");
  } catch (error) {
    say(error.message, true);
    if (error.code === "login") await load();
  }
  button.disabled = false;
}

$("find").addEventListener("input", draw);
$("sort").addEventListener("change", (event) => {
  sort = event.target.value;
  draw();
});
$("make-key").addEventListener("click", () => run($("make-key"), async () => {
  if (!$("drop").hidden && !confirm(pick("Der bisherige Schlüssel gilt danach nicht mehr. Weiter?", "Your current key will stop working. Continue?"))) return;
  const { key } = await call("POST", "/api/stash/key");
  $("key").value = key;
  $("key-box").hidden = false;
  $("key").select();
  $("drop").hidden = false;
}));
$("copy").addEventListener("click", async () => {
  $("key").select();
  try {
    await navigator.clipboard.writeText($("key").value);
    $("copy").textContent = pick("Kopiert", "Copied");
  } catch {
    // Der Schlüssel ist markiert, Strg+C geht immer.
  }
});
$("drop").addEventListener("click", () => run($("drop"), async () => {
  if (!confirm(pick("Kiste aus deinem Konto löschen und die App trennen? In der App bleibt alles.", "Delete the stash from your account and disconnect the app? Everything stays in the app."))) return;
  await call("DELETE", "/api/stash");
  $("key-box").hidden = true;
  await load();
  return pick("Gelöscht.", "Deleted.");
}));
$("reload").addEventListener("click", () => run($("reload"), load));
await load();
