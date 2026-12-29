// Rechnen mit den Preisen, ohne Seite: so lässt es sich prüfen.
export const [EX, DIVINE, CHAOS] = ["CurrencyAddModToRare", "CurrencyModValues", "CurrencyRerollRare"];
export const slug = (english) => english.normalize("NFD").replace(/[\u0300-\u036f']/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

// "Stunde,Exalted,gehandelt;…"
export function parse(text) {
  const points = text.split(";").filter(Boolean).map((one) => one.split(",").map(Number));
  const prices = calm(points.map(([, price]) => price));
  return points.filter((_, i) => prices[i] !== null);
}

// Ein einzelner Kauf zum Mondpreis ist kein Kurs: weg, was mehr als dreimal so hoch oder tief liegt wie alle seine Nachbarn.
export function calm(prices) {
  const known = prices.flatMap((price, i) => (price == null ? [] : [i]));
  const out = [...prices];
  known.forEach((i, n) => {
    const from = Math.max(0, Math.min(n - 2, known.length - 5));
    const near = known.slice(from, from + 5).filter((other) => other !== i).map((other) => prices[other]);
    if (near.length < 3) return;
    if (prices[i] > Math.max(...near) * 3 || prices[i] < Math.min(...near) / 3) out[i] = null;
  });
  return out;
}

// Der jüngste Kurs bis zu dieser Stelle, höchstens `back` Punkte alt.
export function upTo(prices, i, back = 8) {
  for (let at = i; at >= 0 && at >= i - back; at--) if (prices[at] != null) return prices[at];
  return null;
}

// Teures zählt in Göttlichen, sonst zeigt die Veränderung vor allem, wie der Kurs der Göttlichen schwankt.
export const unitOf = (ex, divine, id) => (id !== DIVINE && divine && ex >= divine ? DIVINE : EX);

// Aus der Übersicht eine Zeile: Preis, Veränderung in einem Tag und einer Woche, Umsatz eines Tages. null ohne frischen Preis.
export function row(id, [raw, volumes], divines) {
  const prices = calm(raw);
  const last = prices.length - 1;
  const ex = upTo(prices, last);
  if (ex === null) return null;
  // Die Reihen enden gemeinsam, fangen aber verschieden an.
  const shift = divines.length - prices.length;
  const unit = unitOf(ex, upTo(divines, divines.length - 1), id);
  const value = (i) => {
    const price = i < 0 ? null : upTo(prices, i, 2);
    const by = unit === DIVINE ? upTo(divines, i + shift, 2) : 1;
    return price && by ? price / by : null;
  };
  const now = unit === DIVINE ? ex / upTo(divines, divines.length - 1) : ex;
  const since = (steps) => {
    const before = value(last - steps);
    return before ? now / before - 1 : null;
  };
  return { id, ex, unit, now, day: since(8), week: since(56), volume: volumes.reduce((sum, one) => sum + one, 0), line: prices.map((_, i) => value(i)) };
}

// Ein Verlauf in Exalted, umgerechnet mit dem Kurs der Münze zur selben Zeit.
export function convert(points, coin) {
  if (!coin) return points;
  let i = 0;
  let rate = null;
  return points.flatMap(([at, ex, volume]) => {
    while (i < coin.length && coin[i][0] <= at) rate = coin[i++][1];
    return rate ? [[at, ex / rate, volume]] : [];
  });
}
