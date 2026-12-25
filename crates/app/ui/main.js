import { setLang, t } from "./i18n.js";
import { drawMarket, resetRatings } from "./market.js";
import { character, comparison } from "./advice.js";
import { card, el, reasons } from "./render.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const tabs = ["upgrades", "character", "market", "test", "settings"];
let state;
let planning = false;
let picks = [];
// Gefundene neue Version.
let newer = null;

function draw(next) {
  state = next;
  const s = state.settings;
  setLang(s.lang);
  $("build-chip").textContent = state.build?.who ?? t("noBuild");
  $("build-chip").title = t("changeBuild");
  $("build-chip").setAttribute("aria-label", `${$("build-chip").textContent}. ${t("changeBuild")}`);
  if (!state.build || state.build_error) $("build-form").hidden = false;
  if (state.build_error) $("build-error").textContent = state.build_error;
  $("build-cancel").hidden = !state.build;
  document.querySelector(`[name=goal][value=${s.goal}]`).checked = true;
  document.querySelector(`[name=phase][value=${s.phase}]`).checked = true;
  $("budget").value = s.budget_divine;
  $("plan-go").disabled = !state.build;
  $("compare-form").hidden = !state.build || !!state.build_error;
  $("lang").value = s.lang;
  $("hotkey").value = s.hotkey;
  $("advisor-key").value = s.advisor_key;
  $("advisor-key-error").textContent = state.advisor_key_error ? t("hotkeyError") : "";
  $("hotkey-error").textContent = state.hotkey_error ? t("hotkeyError") : "";
  const leagues = [...new Set([...state.leagues, s.league])].filter(Boolean);
  $("league").replaceChildren(
    el("option", { value: "", textContent: t("leagueNow", { league: s.league ? state.leagues[0] ?? "?" : state.league }) }),
    ...leagues.map((l) => el("option", { value: l, textContent: l })));
  $("league").value = s.league;
  drawMarket(state);
  $("worth").value = s.worth_selling_ex;
  $("in-person").checked = s.in_person;
  $("read-log").checked = s.read_log;
  $("log-path").value = s.log_path;
  $("find-updates").checked = s.find_updates;
  $("log-path-field").hidden = !s.log_path && state.log !== "missing";
  $("log-state").textContent = state.log === "off" ? "" : t(state.log === "missing" ? "logMissing" : "logReading");
  $("log-state").classList.toggle("error", state.log === "missing");
  $("test-hint").textContent = t("testHint", { hotkey: s.hotkey });
  if (!$("update-go").hidden) drawUpdate();
  $("version").textContent = `Exalith ${state.version}`;
  if (!planning && !picks.length) $("plan-status").textContent = state.build ? t("planHint") : "";
}

const save = async (changes) => draw(await core.invoke("save_settings", { settings: { ...state.settings, ...changes } }));

function open(name) {
  document.body.classList.toggle("home", name === "upgrades");
  for (const id of tabs) {
    $(id).hidden = id !== name;
    $(`tab-${id}`).setAttribute("aria-selected", String(id === name));
    $(`tab-${id}`).tabIndex = id === name ? 0 : -1;
  }
}
for (const id of tabs) $(`tab-${id}`).onclick = () => open(id);
document.querySelector("nav").onkeydown = (e) => {
  const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
  if (!step) return;
  const now = tabs.findIndex((id) => !$(id).hidden);
  const next = tabs[(now + step + tabs.length) % tabs.length];
  open(next);
  $(`tab-${next}`).focus();
};

// Build
$("build-chip").onclick = () => {
  $("build-form").hidden = false;
  $("build-source").focus();
};
$("build-cancel").onclick = () => { $("build-form").hidden = true; };
$("build-form").onsubmit = async (e) => {
  e.preventDefault();
  const button = e.submitter ?? $("build-form").querySelector(".primary");
  button.disabled = true;
  button.textContent = t("loading");
  $("build-error").textContent = "";
  try {
    const next = await core.invoke("import_build", { source: $("build-source").value });
    $("build-source").value = "";
    $("build-form").hidden = true;
    stopPlan();
    picks = [];
    $("plan-list").replaceChildren();
    resetRatings();
    $("compare-result").replaceChildren();
    draw(next);
    $("build-chip").focus();
  } catch (message) {
    $("build-error").textContent = message;
  } finally {
    button.disabled = false;
    button.textContent = t("load");
  }
};

// Planer
function setPlanning(on) {
  if (on) document.body.classList.add("compact");
  planning = on;
  $("plan-go").hidden = on;
  $("plan-stop").hidden = !on;
  $("plan-progress").hidden = !on;
}
function stopPlan() {
  if (!planning) return;
  core.invoke("stop_plan");
  setPlanning(false);
  $("plan-go").focus();
  $("plan-status").textContent = t("planStopped");
}
$("plan-stop").onclick = stopPlan;
$("plan-form").onsubmit = async (e) => {
  e.preventDefault();
  const form = new FormData(e.target);
  await save({ goal: form.get("goal"), phase: form.get("phase"), budget_divine: Number($("budget").value) });
  picks = [];
  $("plan-list").replaceChildren();
  $("plan-progress").value = 0;
  $("plan-status").textContent = t("starting");
  setPlanning(true);
  $("plan-stop").focus();
  try {
    await core.invoke("start_plan");
  } catch (message) {
    setPlanning(false);
    $("plan-status").textContent = message;
  }
};
$("plan-form").onchange = async (e) => {
  // Gleich merken: die Taste im Spiel urteilt nach demselben Ziel.
  const form = new FormData(e.currentTarget);
  await save({ goal: form.get("goal"), phase: form.get("phase"), budget_divine: Number($("budget").value) });
  if (picks.length && !planning) $("plan-status").textContent = t("stale");
};

function pick(s) {
  const trade = el("button", { className: "quiet", type: "button", textContent: t("trade"), onclick: () => core.invoke("open_trade", { url: s.url }) });
  return el("li", { className: "pick" },
    el("div", {},
      el("p", { className: "where", textContent: s.slot }),
      s.kind === "careful" ? el("span", { className: "catch", textContent: t("careful") }) : null),
    el("div", {},
      el("p", { className: "best", textContent: t("best") }),
      el("p", { className: "title", textContent: s.title === s.base ? s.title : `${s.title}, ${s.base}` }),
      reasons(s.reasons)),
    el("div", { className: "cost" }, el("strong", { textContent: s.price }), trade),
    el("details", {},
      el("summary", { textContent: t("mods") }),
      el("ul", {}, ...s.lines.map((l) => el("li", { textContent: l })))));
}

event.listen("plan", ({ payload: p }) => {
  if (!planning) return;
  if (p.step === "searching") {
    $("plan-status").textContent = t("planSlot", p);
    $("plan-progress").max = p.total;
    $("plan-progress").value = p.index;
  } else if (p.step === "found") {
    // Einsortieren statt neu zeichnen: aufgeklappte Details bleiben offen.
    const at = picks.findIndex((x) => x.value < p.suggestion.value);
    const index = at < 0 ? picks.length : at;
    const below = [...$("plan-list").children].slice(index);
    const tops = below.map((li) => li.offsetTop);
    $("plan-list").insertBefore(pick(p.suggestion), below[0] ?? null);
    // Was nach unten rückt, gleitet dorthin, damit man es nicht aus den Augen verliert.
    if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
      below.forEach((li, i) => li.animate([{ transform: `translateY(${tops[i] - li.offsetTop}px)` }, { transform: "none" }], { duration: 240, easing: "ease-out" }));
    }
    picks.splice(index, 0, p.suggestion);
  } else {
    const focused = document.activeElement === $("plan-stop");
    setPlanning(false);
    if (focused) $("plan-go").focus();
    const parts = [p.problem ?? t(picks.length ? "planDone" : "planNone")];
    if (picks.length && p.empty.length && !p.problem) parts.push(t("planEmpty", { slots: p.empty.join(", ") }));
    $("plan-status").textContent = parts.join(" ");
  }
});

// Item prüfen
$("test-form").onsubmit = (e) => {
  e.preventDefault();
  $("test-result").replaceChildren(el("p", { className: "status", textContent: t("checking") }));
  core.invoke("check_text", { item: $("test-item").value });
};
event.listen("card", ({ payload }) => $("test-result").replaceChildren(card(payload)));

// Einstellungen
const KEYS = { Control: "", Shift: "", Alt: "", Meta: "", AltGraph: "" };
for (const [id, saved] of [["hotkey", "hotkey"], ["advisor-key", "advisor_key"]]) $(id).onkeydown = (e) => {
  if (e.key === "Tab") return;
  e.preventDefault();
  if (e.key in KEYS) return;
  if (e.key === "Escape") {
    $(id).value = state.settings[saved];
    return;
  }
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
  $(id).value = [...mods, e.code.replace(/^(Key|Digit)/, "")].join("+");
};
$("settings-form").onsubmit = async (e) => {
  e.preventDefault();
  await save({ lang: $("lang").value, hotkey: $("hotkey").value, advisor_key: $("advisor-key").value, league: $("league").value, worth_selling_ex: Number($("worth").value), in_person: $("in-person").checked, read_log: $("read-log").checked, log_path: $("log-path").value, find_updates: $("find-updates").checked });
  $("settings-status").textContent = state.hotkey_error || state.advisor_key_error || state.log === "missing" ? "" : t("saved");
};
$("settings-form").oninput = () => { $("settings-status").textContent = ""; };

$("compare-form").onsubmit = async (e) => {
  e.preventDefault();
  const button = $("compare-form").querySelector(".primary");
  button.disabled = true;
  $("compare-error").textContent = "";
  $("compare-result").replaceChildren();
  try {
    $("compare-result").replaceChildren(...comparison(await core.invoke("compare_build", { source: $("compare-source").value })));
  } catch (message) {
    $("compare-error").textContent = message;
  } finally {
    button.disabled = false;
  }
};
// Neue Version

function drawUpdate(text = "updateFound") {
  $("update").hidden = !newer;
  if (!newer) return;
  $("update-text").textContent = t(text, newer);
  $("update-go").textContent = t(newer.by_hand ? "updateByHand" : "updateGo");
}
async function lookForUpdate() {
  newer = await core.invoke("find_update");
  drawUpdate();
}
$("update-look").onclick = async () => {
  $("update-look").disabled = true;
  $("update-state").textContent = t("updateLooking");
  try {
    await lookForUpdate();
    $("update-state").textContent = newer ? "" : t("updateNone");
    if (newer) $("update").scrollIntoView({ block: "center" });
  } catch {
    $("update-state").textContent = t("updateFailed");
  } finally {
    $("update-look").disabled = false;
  }
};
$("update-news").onclick = () => core.invoke("open_releases");
$("update-go").onclick = async () => {
  if (newer.by_hand) return core.invoke("open_releases");
  const busy = (on) => {
    $("update-go").hidden = on;
    $("update-progress").hidden = !on;
    $("update-look").disabled = on;
  };
  $("update-progress").value = 0;
  busy(true);
  drawUpdate("updateLoading");
  try {
    await core.invoke("install_update");
  } catch {
    busy(false);
    drawUpdate("updateFailed");
  }
};
event.listen("update", ({ payload }) => { $("update-progress").value = payload; });

const drawCharacter = async () => {
  const view = await core.invoke("advisor");
  $("tree-note").textContent = view.tree ?? "";
  $("tree-note").hidden = !view.tree;
  $("character-view").replaceChildren(...character(view));
};
event.listen("advisor", drawCharacter);
event.listen("settings", async () => draw(await core.invoke("overview")));

event.listen("ready", async () => draw(await core.invoke("overview")));
draw(await core.invoke("overview"));
drawCharacter();
open("upgrades");
// Ohne Netz bleibt es still, beim nächsten Start wird wieder gesucht.
if (state.settings.find_updates) lookForUpdate().catch(() => {});
