import { advice, el } from "./advice.js";
import { setLang, t } from "./i18n.js";

const { core, event } = window.__TAURI__;
const root = document.getElementById("advisor");
let open = false;

function hide() {
  open = false;
  core.invoke("hide_advisor");
}

const act = {
  search: () => core.invoke("start_plan"),
  stop: () => core.invoke("stop_plan"),
  main: () => { hide(); core.invoke("open_main"); },
  offer: (offer) => core.invoke("open_offer", { offer }),
};

async function draw() {
  const view = await core.invoke("advisor");
  setLang((await core.invoke("overview")).settings.lang);
  const close = el("button", { className: "close", type: "button", textContent: "×", onclick: hide });
  close.setAttribute("aria-label", t("close"));
  root.replaceChildren(el("header", {}, el("span", { textContent: view.who ?? "Exalith" }), close), ...advice(view, act));
  const box = root.getBoundingClientRect();
  // Zwischenzeitlich geschlossen: nicht wieder aufmachen.
  if (open) await core.invoke("show_advisor", { width: Math.ceil(box.width), height: Math.ceil(box.height) });
}

event.listen("toggle", () => {
  if (open) return hide();
  open = true;
  draw();
});
event.listen("advisor", () => { if (open) draw(); });
