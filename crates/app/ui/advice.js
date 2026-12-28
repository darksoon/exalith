// Ratschläge, Waffe und Kurven aus den fertigen Texten von view.rs.
import { t } from "./i18n.js";
import { el } from "./render.js";

export { el };

const SVG = "http://www.w3.org/2000/svg";
function shape(tag, attributes, text) {
  const node = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attributes)) node.setAttribute(k, v);
  if (text != null) node.textContent = text;
  return node;
}

function facts(title, list, { sub, none } = {}) {
  return el("section", { className: "facts" },
    el("h2", { textContent: title }),
    sub ? el("p", { className: "sub", textContent: sub }) : null,
    list.length
      ? el("ul", {}, ...list.map((f) => el("li", {},
        el("span", { textContent: f.label }),
        f.value ? el("b", { textContent: f.value }) : null,
        f.rest ? el("small", { textContent: f.rest }) : null)))
      : el("p", { className: "none", textContent: none }));
}

const W = 368, H = 138, LEFT = 8, RIGHT = 8, TOP = 26, BOTTOM = 112;

/** Eine Linie ab null. Beschriftet ist nur der heutige Stand, der Rest beim Darüberfahren. */
function curve(title, sub, data) {
  const { points, now } = data;
  const first = points[0].x, last = points.at(-1).x;
  const top = Math.max(...points.map((p) => p.y), 1);
  const x = (v) => LEFT + ((v - first) / (last - first || 1)) * (W - LEFT - RIGHT);
  const y = (v) => BOTTOM - (v / top) * (BOTTOM - TOP);
  const path = points.map((p, i) => `${i ? "L" : "M"}${x(p.x).toFixed(1)} ${y(p.y).toFixed(1)}`).join("");

  const svg = shape("svg", { viewBox: `0 0 ${W} ${H}`, role: "img" });
  svg.setAttribute("aria-label", `${sub}: ${points.map((p) => `${p.x}: ${p.label}`).join(", ")}`);
  svg.append(
    shape("line", { class: "grid", x1: LEFT, x2: W - RIGHT, y1: BOTTOM, y2: BOTTOM }),
    shape("path", { class: "area", d: `${path}L${x(last)} ${BOTTOM}L${x(first)} ${BOTTOM}Z` }),
    shape("path", { class: "line", d: path }));
  const cross = shape("line", { class: "cross", y1: TOP, y2: BOTTOM });
  const dot = shape("circle", { class: "dot", r: 5 });
  const value = shape("text", { class: "value", y: 15 });
  const tick = shape("text", { y: 131 });
  const ends = [[first, "start"], [last, "end"]].map(([v, anchor]) => shape("text", { x: x(v), y: 131, "text-anchor": anchor }, v));
  svg.append(cross, dot, value, tick, ...ends);

  const mark = (p) => {
    const at = x(p.x);
    const anchor = at < 90 ? "start" : at > W - 90 ? "end" : "middle";
    for (const k of ["x1", "x2"]) cross.setAttribute(k, at);
    dot.setAttribute("cx", at);
    dot.setAttribute("cy", y(p.y));
    for (const label of [value, tick]) {
      label.setAttribute("x", at);
      label.setAttribute("text-anchor", anchor);
    }
    value.textContent = p.label;
    tick.textContent = p.x === now ? `${p.x}, ${t("nowAt")}` : p.x;
    // Die Randzahl weicht, sonst stünden zwei übereinander.
    ends[0].style.visibility = at < 110 ? "hidden" : "";
    ends[1].style.visibility = at > W - 110 ? "hidden" : "";
  };
  const today = points.find((p) => p.x === now) ?? points.at(-1);
  mark(today);
  svg.addEventListener("pointermove", (e) => {
    const box = svg.getBoundingClientRect();
    const at = ((e.clientX - box.left) / box.width) * W;
    mark(points.reduce((a, b) => (Math.abs(x(b.x) - at) < Math.abs(x(a.x) - at) ? b : a)));
  });
  svg.addEventListener("pointerleave", () => mark(today));
  return el("section", { className: "facts" },
    el("h2", { textContent: title }), el("p", { className: "sub", textContent: sub }), el("div", { className: "curve" }, svg));
}

const weakAndSteps = (a) => [
  facts(t("weak"), a.weak, { none: t("weakNone") }),
  facts(t("steps"), a.steps, { none: t("stepsNone") })];
const damage = (p) => (p.damage ? curve(t("yourDamage"), t("gemLevel", { gem: p.damage.name }), p.damage) : null);
const weapon = (p, most) => (p.scaling.length
  ? facts(t("onWeapon"), p.scaling.slice(0, most), { sub: t("onWeaponHint", { weapon: p.weapon }) }) : null);
const waiting = (key) => el("p", { className: "waiting", textContent: t(key) });

/** Knopf zu genau einem Angebot. Ist es weg, sagt er das. */
export function offerButton(label, className, open) {
  const button = el("button", { className, type: "button", textContent: label });
  button.onclick = async () => {
    button.disabled = true;
    button.textContent = t("offerOpening");
    const there = await open().catch(() => null);
    button.textContent = there ? label : t(there === null ? "offerFailed" : "offerGone");
    button.disabled = there === false;
  };
  return button;
}

/** Drei Käufe mit Knopf zum Angebot. Gesucht wird nur, wenn der Spieler es will. */
function shop(s, act) {
  const busy = s.searching != null;
  const button = busy ? el("button", { className: "act", type: "button", textContent: t("stop"), onclick: act.stop })
    : el("button", { className: "act", type: "button", textContent: t(s.done || s.found.length ? "shopAgain" : "search"), onclick: act.search });
  const buy = (one) => el("li", {},
    el("span", {}, el("em", { textContent: one.slot }), one.title, one.base !== one.title ? el("i", { textContent: one.base }) : null),
    el("b", { textContent: one.price }),
    el("small", { textContent: one.reasons.map((r) => r.text).join(", ") }),
    offerButton(t("toOffer"), "act", () => act.offer(one.offer)));
  const status = busy ? t(s.searching ? "shopSearching" : "starting", { slot: s.searching })
    : s.problem ?? (s.done && !s.found.length ? t("planNone") : t("shopBudget", { budget: s.budget }));
  return el("section", { className: "facts shop" },
    el("div", { className: "again" }, el("h2", { textContent: t("shop") }), button),
    el("p", { className: "sub", role: "status", textContent: status }),
    s.found.length ? el("ul", {}, ...s.found.map(buy)) : null);
}

/** Das Fenster im Spiel: nur, was sofort hilft. */
export function advice(view, act) {
  const place = [view.place, view.tree].filter(Boolean).map((text) => el("p", { className: "place", textContent: text }));
  if (view.stale && !view.problem) {
    place.push(el("div", { className: "place stale" }, el("span", { textContent: t("staleBuild") }),
      el("button", { className: "reload", type: "button", textContent: t("staleLoad"), onclick: act.main })));
  }
  if (view.problem) {
    return [...place, el("p", { textContent: view.problem }),
      view.who ? null : el("button", { className: "act", type: "button", textContent: t("loadNow"), onclick: act.main })].filter(Boolean);
  }
  const trade = [view.shop ? shop(view.shop, act) : null, view.sell?.length ? facts(t("sellNow"), view.sell) : null];
  // Kaufen und Verkaufen warten nicht auf die Rechnung.
  if (!view.advice) return [...place, ...trade, waiting("advising")].filter(Boolean);
  const p = view.profile;
  // Im Spiel ist die Höhe knapp: Waffe und Kurve stehen auch im Reiter „Charakter“.
  const full = view.shop?.found.length || view.sell?.length;
  return [
    ...place,
    ...trade,
    view.stash?.length ? facts(t("stashNext"), view.stash) : null,
    ...weakAndSteps(view.advice),
    view.guide?.length ? facts(t("guideNext"), view.guide) : null,
    ...(full ? [] : p ? [weapon(p, 2), damage(p)] : [view.pending ? waiting("more") : null]),
    el("p", { className: "note", textContent: t("fromBuild") }),
  ].filter(Boolean);
}

const table = (heads, rows) => el("table", {},
  el("thead", {}, el("tr", {}, ...heads.map((k) => el("th", { scope: "col", textContent: t(k) })))),
  el("tbody", {}, ...rows.map((f) => el("tr", {},
    el("th", { scope: "row", textContent: f.label }), el("td", { textContent: f.value }), el("td", { textContent: f.rest || "–" })))));

/** Der eigene Build neben einem fremden. */
export function comparison(view) {
  const notes = [view.same_class ? "" : t("otherClass"), view.more ? t("compareMore", { n: view.more }) : ""].filter(Boolean);
  return [
    el("div", { className: "column" }, facts(t("compareSteps"), view.steps, { sub: view.who, none: t("compareSame") }), ...notes.map((n) => el("p", { className: "note", textContent: n }))),
    el("div", { className: "column" }, el("section", { className: "facts" }, el("h2", { textContent: t("compareNumbers") }), table(["stat", "mine", "theirs"], view.numbers)))];
}

/** Der eigene Stand neben einer Guide-Datei. */
export function guide({ ahead: a }) {
  if (!a) return [el("p", { className: "hint", textContent: t("guideNoBuild") })];
  const column = (...nodes) => el("div", { className: "column" }, ...nodes);
  const tree = a.same_class
    ? facts(t("guideTree"), a.goals, { sub: t("guideTreeSub", a), none: a.have >= a.of ? t("guideTreeDone") : "" })
    : el("p", { className: "note", textContent: t("guideOther", a) });
  return [
    column(tree, facts(t("guideSkills"), a.skills, { none: t("guideSkillsDone") })),
    column(facts(t("guideGear"), a.gear, { none: t("guideGearDone") }))];
}

/** Der Reiter: alles. */
export function character(view) {
  if (view.problem) return [el("p", { className: "hint", textContent: view.problem })];
  if (!view.advice) return [waiting("advising")];
  const p = view.profile;
  const column = (...nodes) => el("div", { className: "column" }, ...nodes);
  if (!p) return [column(...weakAndSteps(view.advice)), column(view.pending ? waiting("more") : null)];
  return [
    column(...weakAndSteps(view.advice), weapon(p), p.skills.length ? facts(t("yourSkills"), p.skills, { sub: t("perSecond") }) : null),
    column(damage(p), p.life ? curve(t("yourLife"), t("lifeLevel"), p.life) : null,
      el("section", { className: "facts" }, el("h2", { textContent: t("yourStats") }), table(["stat", "today", "atStart"], p.sheet))),
    el("p", { className: "note", textContent: t("fromBuild") })];
}
