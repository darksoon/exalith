// Lootfilter: Preisgrenze wählen und ins Spiel legen.
import { language, t } from "./i18n.js";

const { core, event } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
let save;
let busy = false;
let written = null;
// Antwort auf den letzten Klick, solange sie gilt.
let answer = null;
// Wer gerade etwas ändert, soll es nicht durch ein Neuzeichnen verlieren.
let touched = false;

function status() {
  $("filter-go").textContent = t(busy ? "filterBusy" : written ? "filterAgain" : "filterGo");
  $("filter-go").disabled = busy;
  const when = written && new Date(written * 1000).toLocaleString(language(), { dateStyle: "short", timeStyle: "short" });
  $("filter-status").textContent = answer?.text ?? (when ? t("filterWritten", { time: when }) : "");
  $("filter-status").classList.toggle("error", !!answer?.bad);
  $("filter-how").hidden = !written;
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
  }
  $("filter-build").textContent = build ? t("filterBuild", { build: build.who }) : t("filterNoBuild");
  status();
}

$("filter-form").oninput = () => { touched = true; answer = null; status(); };
$("filter-form").onsubmit = async (e) => {
  e.preventDefault();
  if (busy) return;
  busy = true;
  answer = null;
  status();
  try {
    const wanted = { filter_least: Number($("filter-least").value), filter_gear: $("filter-gear").value, filter_fresh: $("filter-fresh").checked };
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
