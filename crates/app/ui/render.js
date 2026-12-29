// Baut die Karte aus den fertigen Texten von view.rs. Nur textContent: Itemnamen sind fremder Text.
import { t } from "./i18n.js";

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
  return el("section", { className: "asks" }, el("h3", { textContent: t("listedNow") }),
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
  const parts = [view.offers ? t("fromOffers", { n: view.offers }) : "", view.price?.rough ? t("roughShort") : ""].filter(Boolean);
  if (!parts.length && !view.url) return null;
  const open = view.url && el("button", { className: "offers", type: "button", textContent: t("seeOffers") });
  if (open) goes(open, () => window.__TAURI__.core.invoke("open_trade", { url: view.url }).then(() => onClose?.()));
  return el("footer", {}, el("p", { textContent: parts.join(" · ") }), open || null);
}

export function card(view, onClose) {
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

  const now = asks(view.asks);
  if (now) body.append(now);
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
