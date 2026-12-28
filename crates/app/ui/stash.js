// „Meine Kiste“: gemerkte Items und ab wann sie in den Build gehören.
import { t } from "./i18n.js";
import { el, goes, prices, reasons } from "./render.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
let build = false;
let pricing = false;

function verdict(k) {
  if (!build) return ["", ""];
  if (k.amount) return ["", k.piece ?? `${k.amount} ×`];
  if (k.no_slot) return ["", t("stashNoSlot")];
  if (!k.kind) return ["", t("stashWait")];
  if (k.kind === "wear") return ["wear", k.when ?? t("stashNow")];
  if (k.kind === "careful") return ["careful", k.when ?? t("stashNowCareful")];
  return ["", t("rateNo")];
}

function row(k) {
  const [kind, text] = verdict(k);
  const remove = el("button", { className: "close", type: "button", textContent: "×", onclick: () => core.invoke("drop_item", { id: k.id }) });
  remove.setAttribute("aria-label", `${t("remove")}: ${k.name}`);
  const rating = el("div", { className: "rating" },
    text ? el("b", { textContent: text }) : null,
    k.slot ? el("p", { textContent: k.slot }) : null,
    kind && k.reasons.length ? reasons(k.reasons) : null);
  rating.dataset.kind = kind;
  const worth = el("div", { className: "worth" },
    k.price ? prices(k.price) : el("p", { textContent: k.no_price ? t("noPrice") : pricing ? t("pricing") : "" }),
    k.sell ? el("p", { className: "sell" }, el("b", { textContent: `${t("sellFor")} ${k.sell.value}` }), ` ${k.sell.rest}`) : null,
    k.trend ? el("p", { className: k.trend.good ? "up" : "down", textContent: k.trend.text }) : null);
  const item = el("li", { className: "kept" },
    el("div", {}, el("h3", { textContent: k.name }), k.base ? el("p", { className: "base", textContent: k.base }) : null,
      k.asking ? el("p", { className: "asking", textContent: k.asking }) : null,
      k.lines.length ? el("details", {}, el("summary", { textContent: t("mods") }), el("ul", {}, ...k.lines.map((l) => el("li", { textContent: l })))) : null),
    rating, worth, remove);
  item.dataset.id = k.id;
  return item;
}

function drawSite(site, filled) {
  for (const id of ["site-key", "site-connect"]) $(id).hidden = site.connected;
  $("site-key").placeholder = $("site-key").ariaLabel = t("siteField");
  $("site-end").hidden = !site.connected;
  $("site-open").textContent = t(site.connected ? "siteShow" : "siteKey");
  $("site-hint").textContent = !site.connected ? t("siteHint")
    : site.sent ? t("siteSent", { time: new Date(site.sent).toLocaleTimeString(document.documentElement.lang, { hour: "2-digit", minute: "2-digit" }) }) : t(filled ? "siteWait" : "siteEmpty");
  if (site.connected) $("site-problem").textContent = site.problem ?? "";
}

async function draw() {
  const view = await core.invoke("stash");
  const list = view.items;
  pricing = view.pricing;
  $("stash-sum").hidden = !list.length;
  $("stash-total").textContent = view.total ?? t("stashNoTotal");
  $("stash-total-note").textContent = `${view.total_note} ${t("stashAsking")}`;
  $("stash-prices").hidden = !view.waiting;
  $("stash-prices").textContent = t(pricing ? "stashStop" : "stashPrices", { n: view.waiting });
  $("stash-problem").textContent = view.problem ?? "";
  drawSite(view.site, list.length > 0);
  const open = new Set([...$("stash-list").querySelectorAll("details[open]")].map((d) => d.closest("li.kept").dataset.id));
  // Auch den Fokus behalten: beim Preiseholen wird nach jedem Preis neu gezeichnet.
  const focused = document.activeElement.closest?.("li.kept");
  const place = focused && [[...$("stash-list").children].indexOf(focused), document.activeElement.tagName];
  $("stash-list").replaceChildren(...list.map(row));
  if (focused) {
    const same = [...$("stash-list").children].find((li) => li.dataset.id === focused.dataset.id);
    const next = same ?? $("stash-list").children[Math.min(place[0], list.length - 1)];
    (next?.querySelector(place[1]) ?? $("test-item")).focus({ preventScroll: true });
  }
  for (const li of $("stash-list").children) if (open.has(li.dataset.id)) li.querySelector("details").open = true;
  $("stash-note").textContent = t(!list.length ? "stashEmpty" : build ? "stashNote" : "stashNoBuild");
}

export function drawStash(state) {
  build = !!state.build && !state.build_error;
  if (document.activeElement !== $("account")) $("account").value = state.settings.account ?? "";
  $("stash-hint").textContent = t("stashHint", { hotkey: state.settings.keep_key });
  draw();
}

$("keep").onclick = async () => {
  if (!$("test-form").reportValidity()) return;
  try {
    await core.invoke("keep_item", { item: $("test-item").value });
    $("test-item").value = "";
    $("test-result").replaceChildren();
  } catch (message) {
    $("test-result").replaceChildren(el("p", { className: "error", textContent: message }));
  }
};
$("stash-prices").onclick = () => core.invoke(pricing ? "stop_prices" : "price_stash");
$("account-form").onsubmit = async (e) => {
  e.preventDefault();
  const [button, result] = [e.target.querySelector("button"), $("account-result")];
  button.disabled = true;
  result.classList.remove("error");
  result.textContent = t("accountLoading");
  try {
    result.textContent = await core.invoke("load_offers", { account: $("account").value });
  } catch (message) {
    result.textContent = message;
    result.classList.add("error");
  } finally {
    button.disabled = false;
  }
};
async function site(command, args) {
  const buttons = $("site-form").querySelectorAll("button");
  for (const b of buttons) b.disabled = true;
  $("site-problem").textContent = "";
  try {
    await core.invoke(command, args);
    $("site-key").value = "";
  } catch (message) {
    $("site-problem").textContent = message;
  } finally {
    for (const b of buttons) b.disabled = false;
  }
}
$("site-form").onsubmit = (e) => {
  e.preventDefault();
  site("connect_site", { key: $("site-key").value });
};
goes($("site-open"), () => core.invoke("open_site"));
$("site-end").onclick = () => site("disconnect_site");
event.listen("stash", draw);
