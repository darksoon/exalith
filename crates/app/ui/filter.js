// Lootfilter: Preisgrenze wählen und ins Spiel legen.
import { language, t } from "./i18n.js";
import { combo } from "./market.js";
import { el } from "./render.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
let save;
let busy = false;
let written = null;
// Antwort auf den letzten Klick, solange sie gilt.
let answer = null;
// Wer gerade etwas ändert, soll es nicht durch ein Neuzeichnen verlieren.
let touched = false;
// Deine Liste: { name, label, never }
let list = [];
let sounds = [];
let known = "";

function status() {
  $("filter-go").textContent = t(busy ? "filterBusy" : written ? "filterAgain" : "filterGo");
  $("filter-go").disabled = busy;
  const when = written && new Date(written * 1000).toLocaleString(language(), { dateStyle: "short", timeStyle: "short" });
  $("filter-status").textContent = answer?.text ?? (when ? t("filterWritten", { time: when }) : "");
  $("filter-status").classList.toggle("error", !!answer?.bad);
  $("filter-how").hidden = !written;
}

function drawList() {
  $("filter-list").replaceChildren(...list.map((one) => {
    const change = el("button", { type: "button", className: one.never ? "never" : "", textContent: t(one.never ? "filterNever" : "filterAlways"), title: t("filterSwitch"), onclick: () => { one.never = !one.never; edited(); } });
    change.setAttribute("aria-label", `${one.label}: ${change.textContent}. ${t("filterSwitch")}`);
    const remove = el("button", { type: "button", className: "close", textContent: "×", onclick: () => { list = list.filter((other) => other !== one); edited(); $("filter-name").focus(); } });
    remove.setAttribute("aria-label", `${t("remove")}: ${one.label}`);
    return el("li", {}, el("span", { textContent: one.label }), change, remove);
  }));
}

function drawSounds(chosen) {
  // Eine gelöschte Datei bleibt wählbar stehen, sonst sähe es aus, als gälte etwas anderes.
  const files = [...new Set([...sounds, ...(/^\d+$/.test(chosen) ? [] : [chosen])])];
  $("filter-sound").replaceChildren(
    ...Array.from({ length: 16 }, (_, i) => el("option", { value: String(i + 1), textContent: t("filterSoundGame", { n: i + 1 }) })),
    ...files.map((name) => el("option", { value: name, textContent: name })));
  $("filter-sound").value = chosen;
}

function edited() {
  touched = true;
  answer = null;
  drawList();
  $("look-salvage").hidden = !$("filter-salvage").checked;
  status();
}

/** Namen in der Sprache des Spielers und die Töne aus dem Spielordner. */
async function choices() {
  const found = await core.invoke("filter_choices");
  sounds = found.sounds;
  if (!touched) list = [...found.always, ...found.never.map((one) => ({ ...one, never: true }))];
  drawSounds($("filter-sound").value || known);
  drawList();
}

async function look() {
  written = await core.invoke("filter_written");
  status();
}

export function drawFilter({ settings, build }, saveSettings) {
  save = saveSettings;
  if (!touched) {
    $("filter-least").value = settings.filter_least;
    $("filter-gear").value = settings.filter_gear;
    $("filter-fresh").checked = settings.filter_fresh;
    $("filter-salvage").checked = settings.filter_salvage;
    $("filter-small").checked = settings.filter_small;
    $("filter-volume").value = settings.filter_volume;
  }
  known = settings.filter_sound;
  drawSounds(touched ? $("filter-sound").value : known);
  $("look-salvage").hidden = !$("filter-salvage").checked;
  $("filter-name").placeholder = t("filterOwnHint");
  drawList();
  choices();
  $("filter-build").textContent = build ? t("filterBuild", { build: build.who }) : t("filterNoBuild");
  status();
}

$("filter-form").oninput = (e) => { if (e.target !== $("filter-name")) edited(); };
combo($("filter-name"), "suggest_filter", (one) => {
  $("filter-name").value = "";
  if (!list.some((other) => other.name === one.name)) list.push({ ...one, never: false });
  edited();
});
$("filter-form").onsubmit = async (e) => {
  e.preventDefault();
  if (busy) return;
  busy = true;
  answer = null;
  status();
  try {
    const wanted = { filter_least: Number($("filter-least").value), filter_gear: $("filter-gear").value, filter_fresh: $("filter-fresh").checked, filter_salvage: $("filter-salvage").checked, filter_small: $("filter-small").checked,
      filter_always: list.filter((one) => !one.never).map((one) => one.name), filter_never: list.filter((one) => one.never).map((one) => one.name),
      filter_sound: $("filter-sound").value, filter_volume: Number($("filter-volume").value) };
    // Tippt jemand nur und wählt nichts aus, soll der Rest nicht liegen bleiben.
    $("filter-name").value = "";
    if (await save(wanted, $("filter-status"))) {
      touched = false;
      answer = { text: await core.invoke("make_filter") };
      written = await core.invoke("filter_written");
    } else {
      answer = { text: $("filter-status").textContent, bad: true };
    }
  } catch (message) {
    answer = { text: message, bad: true };
  }
  busy = false;
  status();
};
// Ohne neuen Filter gemerkt: ein- und ausschalten soll keinen Klick auf den Knopf brauchen.
$("filter-fresh").onchange = () => save({ filter_fresh: $("filter-fresh").checked }, $("filter-status"));

event.listen("filter", () => { answer = null; look(); });
look();
