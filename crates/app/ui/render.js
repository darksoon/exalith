// Baut die Karte aus den fertigen Texten von view.rs. Nur textContent: Itemnamen sind fremder Text.
import { language, t } from "./i18n.js";

export function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((c) => c != null));
  return node;
}

export function reasons(list) {
  return el("ul", { className: "reasons" }, ...list.map((r) => el("li", { className: r.good ? "good" : "", textContent: r.text })));
}

/** Beim Merken nur kurz bestätigen: wer seine Truhe durchgeht, drückt die Taste oft hintereinander. */
function tick(view) {
  const better = ["wear", "careful"].includes(view.kind);
  const verdict = view.pending ? t("stashWait") : better ? [view.slot, view.note ?? t(view.kind === "careful" ? "stashNowCareful" : "stashNow")].filter(Boolean).join(" · ") : view.note;
  const node = el("article", { className: "tick" },
    el("div", {}, el("b", { textContent: view.item }), el("p", { textContent: [view.headline, verdict].filter(Boolean).join(" · ") })));
  node.dataset.kind = view.pending ? "" : view.kind;
  return node;
}

/** „12“ und das Symbol der Währung. Der Name steht für Vorleser und beim Zeigen dabei. */
function coins(c, named = false) {
  if (!c.coin) return el("span", { className: "coins", textContent: c.number });
  const name = { divine: "Divine", exalted: "Exalted", chaos: "Chaos" }[c.coin];
  return el("span", { className: "coins", title: name }, c.number, el("img", { src: `icons/${c.coin}.webp`, alt: named ? "" : ` ${name}` }), named ? el("small", { textContent: name }) : null);
}

export function prices(price) {
  if (price.single) return el("dl", { className: "prices" }, el("dt", { textContent: t("valued") }), el("dd", {}, coins(price.quick)));
  return el("dl", { className: "prices" },
    el("dt", { textContent: t("quick") }), el("dt", { textContent: t("patient") }),
    el("dd", {}, coins(price.quick)), el("dd", {}, coins(price.patient)),
    price.rough ? el("div", { className: "rough", textContent: t("rough") }) : null);
}

/** Das Wichtigste zuerst: Bild und Preis. */
function worth(view) {
  const { price } = view;
  if (!price && !view.picture) return null;
  const side = el("div", { className: "sum" });
  if (price) {
    side.append(el("p", { className: "label", textContent: t(price.single ? "valued" : "quick") }), el("p", { className: "big" }, coins(price.quick, true)));
    // Dasselbe in den kleineren Währungen, wie beim Wechseln.
    if (price.smaller?.length) side.append(el("p", { className: "same" }, "= ", ...price.smaller.flatMap((c, i) => (i ? [t("or"), coins(c)] : [coins(c)]))));
    if (!price.single) side.append(el("p", { className: "wait" }, `${t("patient")} `, coins(price.patient, true)));
  } else {
    side.append(el("p", { className: "problem", textContent: t("noPrice") }));
  }
  return el("div", { className: "worth" }, view.picture ? el("div", { className: "picture" }, el("img", { src: view.picture, alt: "" })) : null, side);
}

/** Was andere gerade für Vergleichbares verlangen. */
function asks(list) {
  if (!list?.length) return null;
  return el("section", { className: "asks" },
    el("ul", {}, ...list.map((a) => el("li", {}, coins(a.price, true), el("span", { textContent: a.alike == null ? "" : t("alike", { n: a.alike }) }), el("time", { textContent: a.since })))));
}

/** Ein Knopf, der den Browser öffnet. Geht das nicht, sagt er es. */
export function goes(button, open) {
  button.onclick = async () => {
    const label = button.textContent;
    try {
      await open();
    } catch {
      button.textContent = t("openFailed");
      setTimeout(() => { button.textContent = label; }, 4000);
    }
  };
}

/** Woher der Preis kommt, und der Weg dorthin. */
function source(view, onClose) {
  const parts = [view.offers ? t("fromOffers", { n: view.offers }) : "", view.again ? t("chosenPrice") : "", view.price?.rough ? t("roughShort") : ""].filter(Boolean);
  if (!parts.length && !view.url) return null;
  const open = view.url && el("button", { className: "offers", type: "button", textContent: t("seeOffers") });
  if (open) goes(open, () => window.__TAURI__.core.invoke("open_trade", { url: view.url }).then(() => onClose?.()));
  return el("footer", {}, el("p", { textContent: parts.join(" · ") }), open || null);
}

const SVG = "http://www.w3.org/2000/svg";
function svg(tag, attrs, ...kids) {
  const node = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
  node.append(...kids);
  return node;
}

/** Der Kurs der letzten Tage als Linie. points: [[Stunde, Erhabene], …], das Älteste zuerst. */
function line(points) {
  const [W, H, pad] = [290, 84, 6];
  const values = points.map(([, v]) => v);
  const [low, high] = [Math.min(...values), Math.max(...values)];
  const [first, last] = [points[0][0], points.at(-1)[0]];
  const x = (hour) => pad + ((hour - first) / (last - first || 1)) * (W - 2 * pad);
  const y = (v) => (high > low ? H - pad - ((v - low) / (high - low)) * (H - 2 * pad) : H / 2);
  const number = (v) => `${v.toLocaleString(language(), { maximumSignificantDigits: v >= 1000 ? 6 : 3 })} Exalted`;
  const when = (hour) => new Date(hour * 3600000).toLocaleString(language(), { weekday: "short", day: "numeric", month: "numeric", hour: "2-digit", minute: "2-digit" });
  const days = Math.max(1, Math.round((last - first) / 24));
  const percent = Math.round((values.at(-1) / values[0] - 1) * 100);
  const span = days === 1 ? t("historyDay") : t("historyDays", { n: days });
  const change = `${percent > 0 ? "+" : ""}${(percent / 100).toLocaleString(language(), { style: "percent" })}`;
  const cross = svg("line", { class: "cross", y1: 0, y2: H });
  const dot = svg("circle", { class: "dot", r: 4 });
  const said = el("p", { className: "said" });
  const show = (i, active) => {
    const [hour, v] = points[i];
    for (const end of ["x1", "x2"]) cross.setAttribute(end, x(hour));
    dot.setAttribute("cx", x(hour));
    dot.setAttribute("cy", y(v));
    cross.classList.toggle("on", active);
    said.replaceChildren(el("b", { textContent: number(v) }), ` ${t("historyEach")}, ${active ? when(hour) : t("historyNow")}`);
  };
  const picture = svg("svg", { viewBox: `0 0 ${W} ${H}`, role: "img", "aria-label": `${span}: ${change}, ${number(low)} – ${number(high)}` },
    svg("path", { class: "line", d: points.map(([hour, v], i) => `${i ? "L" : "M"}${x(hour).toFixed(1)} ${y(v).toFixed(1)}`).join("") }), cross, dot);
  const rest = () => show(points.length - 1, false);
  picture.addEventListener("pointermove", (event) => {
    const box = picture.getBoundingClientRect();
    const mouse = ((event.clientX - box.left) / box.width) * W;
    show(points.reduce((best, [hour], i) => (Math.abs(x(hour) - mouse) < Math.abs(x(points[best][0]) - mouse) ? i : best), 0), true);
  });
  picture.addEventListener("pointerleave", rest);
  rest();
  return [said, picture, el("p", { className: "range" }, el("span", { textContent: `${span}: ${change}` }), el("span", { textContent: `${number(low).replace(" Exalted", "")} – ${number(high)}` }))];
}

function history(good) {
  const box = el("section", { className: "history" }, el("p", { className: "waiting", textContent: t("historyLoading") }));
  const fill = (points) => box.replaceChildren(...(points?.length > 2 ? line(points) : [el("p", { className: "problem", textContent: t("historyNone") })]));
  window.__TAURI__.core.invoke("price_history", { good }).then(fill, () => fill(null));
  return box;
}

/** Selbst wählen, was beim Preis zählt. Mit Knöpfen statt Feldern: die Karte im Spiel nimmt keine Tasten an. */
function adjust(view, more) {
  const picks = view.choices.map((one) => ({ ...one }));
  let base = view.this_base;
  const said = el("p", { className: "problem", hidden: true });
  const say = (text) => { said.textContent = text; said.hidden = !text; more.resized?.(); };
  const go = el("button", { className: "primary again", type: "button", textContent: t("searchAgain") });
  const check = () => { go.disabled = !picks.some((one) => one.on); go.title = go.disabled ? t("adjustNone") : ""; };
  const row = (one) => {
    const shown = el("output");
    const write = () => { shown.textContent = t("adjustFrom", { n: one.min.toLocaleString(language(), { maximumFractionDigits: 2 }) }); };
    const turn = (by, sign, name) => {
      const button = el("button", { type: "button", textContent: sign, onclick: () => {
        const next = Math.round((one.min + by * one.step) * 100) / 100;
        one.min = one.min >= 0 ? Math.max(0, next) : next;
        write();
      } });
      button.setAttribute("aria-label", t(name, { what: one.text }));
      return button;
    };
    const steps = one.min == null ? null : el("div", { className: "steps", hidden: !one.on }, turn(-1, "−", "less"), shown, turn(1, "+", "moreOf"));
    if (steps) write();
    const box = el("input", { type: "checkbox", checked: one.on, onchange: () => {
      one.on = box.checked;
      if (steps) steps.hidden = !one.on;
      check();
      more.resized?.();
    } });
    return el("li", {}, el("label", {}, box, el("span", { textContent: one.text })), steps);
  };
  const bases = base == null ? null : el("div", { className: "bases", role: "group" }, ...[[false, t("anyBase")], [true, t("onlyBase", { base: view.base })]].map(([only, text]) => {
    const button = el("button", { type: "button", textContent: text, title: text, onclick: () => {
      base = only;
      for (const other of bases.children) other.setAttribute("aria-pressed", other === button);
    } });
    button.setAttribute("aria-pressed", only === base);
    return button;
  }));
  go.onclick = async () => {
    go.disabled = true;
    go.textContent = t("searchingAgain");
    say("");
    let problem;
    try {
      const nr = await window.__TAURI__.core.invoke("price_again", { nr: view.nr, chosen: { picks: picks.filter((one) => one.on).map(({ id, min }) => ({ id, min })), this_base: base ?? true } });
      if (nr != null) return more.searching?.(nr);
      problem = t("againGone");
    } catch (error) {
      problem = String(error);
    }
    go.textContent = t("searchAgain");
    check();
    say(problem);
  };
  check();
  return el("section", { className: "adjust" }, el("h3", { textContent: t("adjustHint") }), el("ul", {}, ...picks.map(row)), bases, said, go);
}

/** Angebote, Verlauf und Anpassen teilen sich einen Platz, sonst würde die Karte zu lang. */
function tabs(view, more) {
  const all = [
    view.asks?.length && ["tabOffers", () => asks(view.asks)],
    view.good && ["tabHistory", () => history(view.good)],
    !view.pending && view.choices?.length && ["tabAdjust", () => adjust(view, more)],
  ].filter(Boolean);
  if (!all.length) return [];
  const made = new Map();
  const place = el("div", { className: "panel", hidden: true });
  const bar = el("div", { className: "tabs" });
  const open = (name) => {
    for (const button of bar.children) button.setAttribute("aria-expanded", button.dataset.tab === name);
    if (name && !made.has(name)) made.set(name, all.find(([key]) => key === name)[1]());
    place.replaceChildren(...(name ? [made.get(name)] : []));
    place.hidden = !name;
  };
  for (const [name] of all) {
    const button = el("button", { type: "button", textContent: t(name), onclick: () => {
      open(button.getAttribute("aria-expanded") === "true" ? null : name);
      more.resized?.();
    } });
    button.dataset.tab = name;
    bar.append(button);
  }
  const has = (name) => all.some(([key]) => key === name);
  // Nach eigener Suche bleibt die Auswahl offen, um weiter zu probieren.
  open(view.again && has("tabAdjust") ? "tabAdjust" : has("tabOffers") ? "tabOffers" : null);
  return [bar, place];
}

/** more: resized() nach jedem Auf- und Zuklappen, searching(nr), wenn der Preis neu gesucht wird. */
export function card(view, onClose, more = {}) {
  if (view.kept) return tick(view);
  const body = el("div", { className: "body" });
  const top = worth(view);
  if (top) body.append(top);
  if (view.reasons.length) body.append(reasons(view.reasons));
  if (view.note) body.append(el("p", { className: "problem", textContent: view.note }));
  if (view.slot) {
    body.append(el("p", { className: "slot", textContent: view.replaces ? `${view.slot}, ${t("replaces")} ${view.replaces}` : view.slot }));
  }
  if (view.pending) {
    body.append(el("p", { className: "waiting", textContent: t("pricing") }));
  } else if (!top && !view.problems.length) {
    body.append(el("p", { className: "problem", textContent: t("noPrice") }));
  }
  for (const p of view.problems) body.append(el("p", { className: "problem", textContent: p }));

  body.append(...tabs(view, more));
  const from = source(view, onClose);
  if (from) body.append(from);

  const header = el("header", {},
    el("h2", { textContent: view.headline }),
    view.item ? el("p", { className: "item", textContent: view.item }) : null);
  if (onClose) {
    const close = el("button", { className: "close", type: "button", textContent: "×", onclick: onClose });
    close.setAttribute("aria-label", t("close"));
    header.append(close);
  }
  const node = el("article", { className: "card" }, header, body);
  node.dataset.kind = view.kind;
  return node;
}
