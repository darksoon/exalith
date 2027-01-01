import { setLang, t } from "./i18n.js";
import { drawMarket, resetRatings } from "./market.js";
import { character, comparison, offerButton } from "./advice.js";
import { atlasPanel, onAtlas } from "./atlas.js";
import { drawFilter } from "./filter.js";
import { drawGuide } from "./guide.js";
import { card, el, goes, reasons } from "./render.js";
import { drawStash } from "./stash.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const tabs = ["upgrades", "character", "guide", "atlas", "filter", "test", "market", "settings"];
let state;
let planning = false;
let picks = [];
// Gefundene neue Version.
let newer = null;
// Geänderte, noch nicht gespeicherte Einstellungen bleiben stehen, auch wenn sich sonst etwas tut.
let unsaved = false;
// Meldung zum geladenen Build, solange sie zu sehen ist.
let unusable = "";

function draw(next) {
  state = next;
  const s = state.settings;
  setLang(s.lang);
  $("build-chip").textContent = state.build?.who ?? t("noBuild");
  const follows = s.build_file?.split(/[\\/]/).at(-1).replace(/\.xml$/, "");
  $("build-chip").title = follows ? `${t("buildFollows", { name: follows })} ${t("changeBuild")}` : t("changeBuild");
  $("build-chip").setAttribute("aria-label", `${$("build-chip").textContent}. ${t("changeBuild")}`);
  if ((!state.build || state.build_error) && $("build-form").hidden) openBuild();
  if (state.build_error) $("build-error").textContent = state.build_error;
  else if (unusable && $("build-error").textContent === unusable) {
    $("build-error").textContent = "";
    // Wer gerade etwas einfügt, soll sein Formular behalten.
    $("build-form").hidden = !!state.build && !$("build-source").value;
  }
  unusable = state.build_error ?? "";
  $("build-cancel").hidden = !state.build;
  document.querySelector(`[name=goal][value=${s.goal}]`).checked = true;
  document.querySelector(`[name=phase][value=${s.phase}]`).checked = true;
  // Wer gerade tippt, verliert nichts.
  if (document.activeElement !== $("budget")) {
    $("budget").value = s.budget_exalted ?? s.budget_divine;
    $("budget-unit").value = s.budget_exalted ? "exalted" : "divine";
  }
  $("plan-form").hidden = !state.build;
  $("plan-go").disabled = !state.build;
  $("compare-form").hidden = !state.build || !!state.build_error;
  for (const [id, error] of [["hotkey", state.hotkey_error], ["advisor-key", state.advisor_key_error], ["keep-key", state.keep_key_error]]) {
    $(`${id}-error`).textContent = error ? t(error === "taken" ? "hotkeyTaken" : "hotkeyError") : "";
  }
  const keys = [["hotkey", "keyItem", state.hotkey_error], ["advisor_key", "keyAdvisor", state.advisor_key_error], ["keep_key", "keyKeep", state.keep_key_error]];
  const dead = keys.filter(([, , error]) => error).map(([key]) => s[key]);
  $("key-problem").hidden = !dead.length;
  $("key-problem").replaceChildren(el("span", { textContent: t("keyDead", { keys: dead.join(", ") }) }), " ",
    el("button", { className: "quiet", type: "button", textContent: t("keyChange"), onclick: () => open("settings") }));
  $("keys").replaceChildren(...keys.map(([key, does]) => el("div", {}, el("dt", {}, el("kbd", { textContent: s[key] })), el("dd", { textContent: t(does) }))));
  const league = $("league").value;
  const leagues = [...new Set([...state.leagues, s.league])].filter(Boolean);
  $("league").replaceChildren(
    el("option", { value: "", textContent: t("leagueNow", { league: s.league ? state.leagues[0] ?? "?" : state.league }) }),
    ...leagues.map((l) => el("option", { value: l, textContent: l })));
  $("league").value = unsaved ? league : s.league;
  if (!unsaved) fillSettings(s);
  drawMarket(state);
  drawAtlas();
  $("log-path-field").hidden = !s.log_path && state.log !== "missing";
  $("log-state").textContent = state.log === "off" ? "" : t(state.log === "missing" ? "logMissing" : "logReading");
  $("log-state").classList.toggle("error", state.log === "missing");
  $("test-hint").textContent = t("testHint", { hotkey: s.hotkey });
  drawFilter(state, save);
  drawStash(state);
  if (!$("update-go").hidden) drawUpdate();
  $("version").textContent = `Exalith ${state.version}`;
  if (!planning && !picks.length) $("plan-status").textContent = state.build ? t("planHint") : t("noBuildYet", { hotkey: s.hotkey });
}

function fillSettings(s) {
  $("lang").value = s.lang;
  $("hotkey").value = s.hotkey;
  $("advisor-key").value = s.advisor_key;
  $("keep-key").value = s.keep_key;
  $("read-tab").checked = s.read_tab;
  $("worth").value = s.worth_selling_ex;
  $("in-person").checked = s.in_person;
  $("read-log").checked = s.read_log;
  $("log-path").value = s.log_path;
  $("find-updates").checked = s.find_updates;
}

/** `false`, wenn sich nicht speichern ließ. Der Grund steht dann in `status`. */
// Eins nach dem anderen: jedes Speichern schickt alle Einstellungen und nähme sonst ein gleichzeitiges zurück.
let saving = Promise.resolve();
const save = (changes, status) => (saving = saving.then(() => store(changes, status)));
async function store(changes, status) {
  try {
    draw(await core.invoke("save_settings", { settings: { ...state.settings, ...changes } }));
    return true;
  } catch (message) {
    status.textContent = `${t("notSaved")} ${message}`;
    return false;
  }
}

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
async function openBuild() {
  $("build-form").hidden = false;
  const saved = await core.invoke("pob_builds");
  $("pob").hidden = !saved.length;
  $("pob-list").replaceChildren(...saved.map((b) => el("li", {}, el("button", {
    className: "quiet", type: "button", onclick: (e) => loadBuild(e.currentTarget, "follow_build", { path: b.path }),
  }, el("b", { textContent: b.name }), el("small", { textContent: b.who })))));
}
$("build-chip").onclick = async () => {
  await openBuild();
  ($("pob-list").querySelector("button") ?? $("build-source")).focus();
};
$("build-cancel").onclick = () => { $("build-form").hidden = true; };
/** Der alte Build gilt nicht mehr, und mit ihm alles, was für ihn gerechnet wurde. */
function forget() {
  stopPlan();
  picks = [];
  $("plan-list").replaceChildren();
  resetRatings();
  $("compare-result").replaceChildren();
}
async function loadBuild(button, command, values) {
  button.disabled = true;
  $("build-error").textContent = "";
  try {
    const next = await core.invoke(command, values);
    $("build-source").value = "";
    $("build-form").hidden = true;
    forget();
    draw(next);
    $("build-chip").focus();
  } catch (message) {
    $("build-error").textContent = message;
  } finally {
    button.disabled = false;
  }
}
$("build-form").onsubmit = async (e) => {
  e.preventDefault();
  const button = e.submitter ?? $("build-form").querySelector(".primary");
  button.textContent = t("loading");
  await loadBuild(button, "import_build", { source: $("build-source").value });
  button.textContent = t("load");
};
event.listen("reloaded", async () => {
  forget();
  draw(await core.invoke("overview"));
});

// Planer
function setPlanning(on) {
  if (on) document.body.classList.add("compact");
  planning = on;
  $("plan-go").hidden = on;
  $("plan-stop").hidden = !on;
  $("plan-progress").hidden = !on;
}
const budget = () => ($("budget-unit").value === "exalted"
  ? { budget_exalted: Number($("budget").value) } : { budget_exalted: null, budget_divine: Number($("budget").value) });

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
  if (!(await save({ goal: form.get("goal"), phase: form.get("phase"), ...budget() }, $("plan-status")))) return;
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
  const saved = await save({ goal: form.get("goal"), phase: form.get("phase"), ...budget() }, $("plan-status"));
  if (saved && picks.length && !planning) $("plan-status").textContent = t("stale");
};

function pick(s) {
  const trade = offerButton(t("trade"), "quiet", () => core.invoke("open_offer", { offer: s.offer }));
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
  testing = true;
  core.invoke("check_text", { item: $("test-item").value });
};
let testing = false;
event.listen("checked", ({ payload }) => {
  testing = payload.pending;
  $("test-result").replaceChildren(card(payload, undefined, { searching: () => { testing = true; } }));
});
// Etwa nach einem Ligawechsel: laufende Suchen sind abgebrochen, es kommt nichts mehr nach.
event.listen("stopped", () => {
  if (planning) {
    setPlanning(false);
    $("plan-status").textContent = t("planStopped");
  }
  if (testing) $("test-result").replaceChildren(el("p", { className: "status", textContent: t("planStopped") }));
  testing = false;
});

// Einstellungen
const KEYS = { Control: "", Shift: "", Alt: "", Meta: "", AltGraph: "" };
for (const [id, saved] of [["hotkey", "hotkey"], ["advisor-key", "advisor_key"], ["keep-key", "keep_key"]]) $(id).onkeydown = (e) => {
  if (e.key === "Tab") return;
  e.preventDefault();
  if (e.key in KEYS) return;
  if (e.key === "Escape") {
    $(id).value = state.settings[saved];
    return;
  }
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
  $(id).value = [...mods, e.code.replace(/^(Key|Digit)/, "")].join("+");
  unsaved = true;
  $("settings-status").textContent = t("unsaved");
};
for (const id of ["hotkey", "advisor-key", "keep-key"]) {
  $(id).addEventListener("focus", () => core.invoke("pause_keys", { on: true }));
  $(id).addEventListener("blur", () => core.invoke("pause_keys", { on: false }));
}
$("settings-form").onsubmit = async (e) => {
  e.preventDefault();
  const saved = await save({ lang: $("lang").value, hotkey: $("hotkey").value, advisor_key: $("advisor-key").value, keep_key: $("keep-key").value, read_tab: $("read-tab").checked, league: $("league").value, worth_selling_ex: Number($("worth").value), in_person: $("in-person").checked, read_log: $("read-log").checked, log_path: $("log-path").value, find_updates: $("find-updates").checked }, $("settings-status"));
  if (!saved) return;
  unsaved = false;
  fillSettings(state.settings);
  $("league").value = state.settings.league;
  $("settings-status").textContent = state.hotkey_error || state.advisor_key_error || state.keep_key_error || state.log === "missing" ? "" : t("saved");
};
$("settings-form").oninput = () => { unsaved = true; $("settings-status").textContent = t("unsaved"); };
// Die Sprache gilt sofort: wer sie sucht, versteht den Rest der Seite noch nicht.
$("lang").onchange = () => save({ lang: $("lang").value }, $("settings-status")).then((saved) => { if (saved && unsaved) $("settings-status").textContent = t("unsaved"); });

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
goes($("update-news"), () => core.invoke("open_releases"));
goes($("get-pob"), () => core.invoke("open_pob"));
$("update-go").onclick = async () => {
  if (newer.by_hand) return core.invoke("open_releases").catch(() => { $("update-text").textContent = t("openFailed"); });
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
  await drawGuide();
};
async function drawAtlas() {
  $("atlas").replaceChildren(...await atlasPanel(drawAtlas, true).catch(() => [el("p", { textContent: t("atlasFailed") })]));
}
onAtlas(drawAtlas);
event.listen("build", () => $("build-chip").click());
event.listen("advisor", drawCharacter);
event.listen("settings", async () => draw(await core.invoke("overview")));

event.listen("ready", async () => draw(await core.invoke("overview")));
draw(await core.invoke("overview"));
drawCharacter();
open("upgrades");
// Ohne Netz bleibt es still, beim nächsten Start wird wieder gesucht.
if (state.settings.find_updates) lookForUpdate().catch(() => {});
