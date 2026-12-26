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

export function card(view, onClose) {
  const body = el("div", { className: "body" });
  if (view.reasons.length) body.append(reasons(view.reasons));
  if (view.note) body.append(el("p", { className: "problem", textContent: view.note }));
  if (view.slot) {
    body.append(el("p", { className: "slot", textContent: view.replaces ? `${view.slot}, ${t("replaces")} ${view.replaces}` : view.slot }));
  }
  if (view.price) {
    body.append(el("dl", { className: "prices" },
      el("dt", { textContent: t("quick") }), el("dt", { textContent: t("patient") }),
      el("dd", { textContent: view.price.quick }), el("dd", { textContent: view.price.patient }),
      view.price.rough ? el("div", { className: "rough", textContent: t("rough") }) : null));
  } else if (view.pending) {
    body.append(el("p", { className: "waiting", textContent: t(view.kept ? "stashWait" : "pricing") }));
  } else if (!view.problems.length && !view.kept) {
    body.append(el("p", { className: "problem", textContent: t("noPrice") }));
  }
  for (const p of view.problems) body.append(el("p", { className: "problem", textContent: p }));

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
