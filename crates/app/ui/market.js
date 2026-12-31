// Handelssuche: Name, Art, Eigenschaften. Angebote kommen seitenweise, der Gewinn im Build danach.
import { t } from "./i18n.js";
import { el, goes, reasons } from "./render.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
let state;
let item = null; // gewählter Eintrag { label, entry }
let stats = []; // { id, label, min }
let offers = [];
let ratings = new Map();
let shown = null; // die Suche, zu der die Liste gehört
let next = 0;
let run = 0;

/** Eingabefeld mit Vorschlägen, mit Maus und Tastatur bedienbar. */
export function combo(input, suggest, choose) {
  let list = null;
  let choices = [];
  let at = -1;
  let asked = 0;
  const id = `${input.id}-options`;
  input.setAttribute("role", "combobox");
  input.setAttribute("aria-autocomplete", "list");
  input.setAttribute("aria-expanded", "false");
  const close = () => {
    asked++;
    list?.remove();
    list = null;
    choices = [];
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-activedescendant");
  };
  const mark = (index) => {
    at = index;
    [...list.children].forEach((li, i) => li.setAttribute("aria-selected", String(i === at)));
    input.setAttribute("aria-activedescendant", `${id}-${at}`);
  };
  const take = (index) => {
    const choice = choices[index];
    close();
    choose(choice);
  };
  input.addEventListener("input", async () => {
    const ask = ++asked;
    const typed = input.value.trim();
    const found = typed.length < 2 ? [] : await core.invoke(suggest, { typed });
    if (ask !== asked) return;
    close();
    if (!found.length || document.activeElement !== input) return;
    choices = found;
    list = el("ul", { className: "options", id }, ...found.map((c, i) => {
      const li = el("li", { id: `${id}-${i}`, textContent: c.label });
      li.setAttribute("role", "option");
      // mousedown statt click: sonst schließt das Feld die Liste vorher.
      li.onmousedown = (e) => { e.preventDefault(); take(i); };
      return li;
    }));
    list.setAttribute("role", "listbox");
    input.after(list);
    input.setAttribute("aria-controls", id);
    input.setAttribute("aria-expanded", "true");
    mark(0);
  });
  input.addEventListener("keydown", (e) => {
    if (!list) return;
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step) mark((at + step + choices.length) % choices.length);
    else if (e.key === "Enter") take(at);
    else if (e.key === "Escape") close();
    else return;
    e.preventDefault();
  });
  input.addEventListener("blur", close);
}

combo($("market-item"), "suggest_items", (choice) => {
  item = choice;
  $("market-item").value = choice.label;
  drawCategory();
});
$("market-item").addEventListener("input", () => {
  item = null;
  drawCategory();
});
combo($("market-stat"), "suggest_stats", (choice) => {
  $("market-stat").value = "";
  if (!stats.some((s) => s.id === choice.id)) stats.push({ ...choice, min: "" });
  drawStats();
  $("market-stats").lastElementChild?.querySelector("input").focus();
});

function drawStats() {
  $("market-stats").replaceChildren(...stats.map((s) => {
    const min = el("input", { type: "number", step: "any", value: s.min, oninput: (e) => { s.min = e.target.value; } });
    min.setAttribute("aria-label", `${s.label}, ${t("min")}`);
    const remove = el("button", { className: "quiet", type: "button", textContent: "×", onclick: () => {
      stats = stats.filter((x) => x !== s);
      drawStats();
      $("market-stat").focus();
    } });
    remove.setAttribute("aria-label", `${t("remove")}: ${s.label}`);
    return el("li", {}, el("span", { textContent: s.label }), el("label", {}, el("span", { textContent: t("min") }), min), remove);
  }));
}

/** Der Name legt die Art fest, dann ist die Auswahl daneben gegenstandslos. */
function drawCategory() {
  $("market-category").disabled = Boolean($("market-item").value.trim());
}

export function drawMarket(now) {
  const newLang = state?.settings.lang !== now.settings.lang;
  const newLeague = state && state.league !== now.league;
  state = now;
  $("market-item").placeholder = t("marketItemHint");
  $("market-stat").placeholder = t("marketStatHint");
  $("market-wearable-row").hidden = !state.build;
  $("market-sort-row").hidden = !(state.build && offers.length);
  if (newLang) {
    const chosen = $("market-category").value;
    $("market-category").replaceChildren(
      el("option", { value: "", textContent: t("anyCategory") }),
      ...state.categories.map(([value, textContent]) => el("option", { value, textContent })));
    $("market-category").value = chosen;
    drawStats();
  }
  if (newLang || newLeague) clear();
}

/** Texte und Preise der alten Sprache oder Liga wären falsch. */
function clear() {
  run++;
  offers = [];
  ratings = new Map();
  shown = null;
  for (const id of ["market-more", "market-again", "market-site", "market-sort-row"]) $(id).hidden = true;
  $("market-go").disabled = false;
  $("market-list").replaceChildren();
  $("market-status").textContent = t("marketHint");
}

/** Neuer Build: die alten Gewinne gelten nicht mehr. */
export function resetRatings() {
  if (state) clear();
}

function rating(o) {
  const r = ratings.get(o.id);
  if (!r) return el("div", { className: "rating" });
  const good = r.kind === "wear" || r.kind === "careful";
  const title = t({ wear: "rateWear", careful: "rateCareful" }[r.kind] ?? "rateNo");
  const node = el("div", { className: "rating" },
    el("b", { textContent: good && r.slot ? `${title}: ${r.slot}` : title }), good ? reasons(r.reasons) : null);
  node.dataset.kind = r.kind;
  return node;
}

function drawOffers() {
  const byGain = state.build && $("market-sort").value === "gain";
  const good = (o) => ["wear", "careful"].includes(ratings.get(o.id)?.kind);
  const gain = (o) => (good(o) ? ratings.get(o.id).score : -Infinity);
  // Ohne Kurs lässt sich der Preis nicht einordnen: ans Ende.
  const cost = (o) => o.price_ex ?? Number.MAX_VALUE;
  const sorted = [...offers].sort((a, b) => (byGain && gain(a) !== gain(b) ? (gain(b) > gain(a) ? 1 : -1) : cost(a) - cost(b)));
  $("market-list").replaceChildren(...sorted.map((o) => el("li", { className: "offer" },
    el("div", {},
      el("h3", { textContent: o.title }),
      o.title === o.base ? null : el("p", { className: "base", textContent: o.base }),
      el("ul", { className: "mods" }, ...o.lines.map((l) => el("li", { textContent: l })))),
    rating(o),
    el("p", { className: "price", textContent: o.price }))));
}
$("market-sort").onchange = drawOffers;

event.listen("rated", ({ payload }) => {
  ratings.set(payload.id, payload);
  if (offers.some((o) => o.id === payload.id)) drawOffers();
});

async function load(find, from, again) {
  const mine = ++run;
  $("market-go").disabled = $("market-more").disabled = $("market-again").disabled = true;
  $("market-status").textContent = t("checking");
  try {
    const found = await core.invoke("find_offers", { find: find.find, wearable: find.wearable, from, again });
    if (mine !== run) return;
    shown = find;
    next = from + 10;
    offers = from ? [...offers, ...found.offers.filter((o) => !offers.some((x) => x.id === o.id))] : found.offers;
    drawOffers();
    const total = found.total.toLocaleString(state.settings.lang);
    // Bei 10.000 hört die Handelsseite auf zu zählen.
    const parts = [found.total ? t(found.total >= 10000 ? "marketMany" : "marketFound", { total }) : t("marketNone")];
    if (found.total && !offers.length) parts.push(t("marketGone"));
    if (found.age_minutes) parts.push(t("marketAge", { age: found.age_minutes }));
    $("market-status").textContent = parts.join(" ");
    $("market-more").hidden = !found.more;
    $("market-again").hidden = $("market-site").hidden = false;
    $("market-sort-row").hidden = !(state.build && offers.length);
    goes($("market-site"), () => core.invoke("open_trade", { url: found.url }));
  } catch (message) {
    if (mine === run) $("market-status").textContent = message;
  } finally {
    if (mine === run) $("market-go").disabled = $("market-more").disabled = $("market-again").disabled = false;
  }
}

$("market-form").onsubmit = (e) => {
  e.preventDefault();
  if ($("market-item").value.trim() && !item) {
    $("market-status").textContent = t("marketUnknown");
    $("market-item").focus();
    return;
  }
  if ($("market-stat").value.trim()) {
    $("market-status").textContent = t("statUnknown");
    $("market-stat").focus();
    return;
  }
  const find = {
    item: item?.entry ?? null,
    category: item ? null : $("market-category").value || null,
    stats: stats.map((s) => ({ id: s.id, min: s.min === "" ? null : Number(s.min) })),
    max_divine: Number($("market-max").value) || null,
  };
  if (!find.item && !find.category && !find.stats.length) {
    $("market-status").textContent = t("marketEmpty");
    return;
  }
  load({ find, wearable: $("market-wearable").checked }, 0, false);
};
$("market-more").onclick = () => load(shown, next, false);
$("market-again").onclick = () => load(shown, 0, true);
