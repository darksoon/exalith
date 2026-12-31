// Die Kiste, wie sie die App schickt. Übernommen wird nur, was hier steht.
import { Refused, line as short } from "./http.js";

// 300 Stück Ausrüstung, dazu jede Währung einmal: die zählt die App nicht mit.
const MOST_ITEMS = 1600;
const MOST_LINES = 24;
const MOST_DAYS = 240;

const line = (value, max) => (typeof value === "string" ? short(value, max) : "");
const number = (value) => (typeof value === "number" && Number.isFinite(value) && value >= 0 && value < 1e9 ? Number(value.toPrecision(6)) : null);
const list = (value, most) => (Array.isArray(value) ? value.slice(-most) : []);
// [Tag seit 1970, Divine], aufsteigend und jeder Tag einmal.
function history(value, most) {
  const days = new Map();
  for (const entry of list(value, most)) {
    const [day, divine] = Array.isArray(entry) ? entry : [];
    if (Number.isInteger(day) && day > 0 && day < 100_000 && number(divine) !== null) days.set(day, number(divine));
  }
  return [...days].sort(([a], [b]) => a - b);
}

export function clean(text) {
  let value;
  try {
    value = JSON.parse(text);
  } catch {
    throw new Refused("input");
  }
  if (!value || !Array.isArray(value.items)) throw new Refused("input");
  const items = value.items.slice(0, MOST_ITEMS).filter((item) => item && typeof item === "object").map((item) => ({
    name: line(item.name, 120),
    base: line(item.base, 120),
    lines: list(item.lines, MOST_LINES).map((entry) => line(entry, 300)).filter(Boolean),
    slot: line(item.slot, 60),
    when: line(item.when, 60),
    keep: typeof item.keep === "boolean" ? item.keep : null,
    low: number(item.low),
    high: number(item.high),
    rough: item.rough === true,
    asking: line(item.asking, 120),
    amount: Number.isInteger(item.amount) && item.amount > 0 && item.amount < 1e6 ? item.amount : null,
    piece: line(item.piece, 80),
    sell: item.sell && typeof item.sell === "object" ? { value: line(item.sell.value, 60), rest: line(item.sell.rest, 240) } : null,
    prices: history(item.prices, 60),
  })).filter((item) => item.name);
  return JSON.stringify({ lang: value.lang === "en" ? "en" : "de", league: line(value.league, 80), rate: number(value.rate), items, days: history(value.days, MOST_DAYS) });
}
