// Der Reiter „Guide“: Datei annehmen, Etappe wählen, eigenen Stand daneben zeigen.
import { guide } from "./advice.js";
import { t } from "./i18n.js";
import { el } from "./render.js";

const { core } = window.__TAURI__;
const $ = (id) => document.getElementById(id);
const MOST_BYTES = 4 << 20;
const drop = $("guide-drop");

export async function drawGuide() {
  const view = await core.invoke("guide");
  $("guide-title").textContent = view?.title || t("guideTitle");
  $("guide-by").textContent = !view ? t("guideHint") : view.author ? t("guideBy", view) : "";
  $("guide-stage-row").hidden = !(view?.stages.length > 1);
  $("guide-stage").replaceChildren(...(view?.stages ?? []).map((name, value) => el("option", { value, textContent: name })));
  $("guide-stage").value = view?.stage ?? "";
  for (const id of ["guide-game", "guide-remove"]) $(id).hidden = !view;
  $("guide-view").replaceChildren(...(view ? guide(view) : []));
}

async function run(work) {
  const say = (text, bad) => {
    $("guide-status").textContent = text;
    $("guide-status").classList.toggle("error", bad);
  };
  say("", false);
  try {
    say((await work()) ?? "", false);
  } catch (message) {
    say(message, true);
  }
}

// Gezeichnet wird, wenn der Kern „advisor“ meldet.
const load = (list) => run(async () => {
  const files = [...list];
  if (!files.length) return;
  if (files.reduce((sum, f) => sum + f.size, 0) > MOST_BYTES) throw t("guideBig");
  const bytes = await Promise.all(files.map(async (f) => [...new Uint8Array(await f.arrayBuffer())]));
  await core.invoke("load_guide", { files: bytes });
});

$("guide-file").onchange = async (e) => {
  await load(e.target.files);
  e.target.value = "";
};
$("guide-stage").onchange = (e) => run(() => core.invoke("choose_stage", { stage: Number(e.target.value) }));
$("guide-game").onclick = () => run(() => core.invoke("guide_to_game"));
$("guide-remove").onclick = () => run(() => core.invoke("load_guide", { files: [] }));

// Überall loslassen dürfen: sonst öffnet das Fenster die Datei und die App ist weg.
const hasFiles = (e) => e.dataTransfer?.types.includes("Files");
addEventListener("dragover", (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  if (!drop.closest("section").hidden) drop.classList.add("over");
});
addEventListener("dragleave", (e) => { if (!e.relatedTarget) drop.classList.remove("over"); });
addEventListener("drop", (e) => {
  drop.classList.remove("over");
  if (!hasFiles(e)) return;
  e.preventDefault();
  $("tab-guide").click();
  load(e.dataTransfer.files);
});
