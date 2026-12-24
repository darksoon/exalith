import { setLang } from "./i18n.js";
import { card } from "./render.js";

const { core, event } = window.__TAURI__;
const root = document.getElementById("card");
const VISIBLE_MS = 12000;
let timer;

const hide = () => {
  clearTimeout(timer);
  core.invoke("hide_card");
};
const wait = () => {
  clearTimeout(timer);
  timer = setTimeout(hide, VISIBLE_MS);
};
root.addEventListener("mouseenter", () => clearTimeout(timer));
root.addEventListener("mouseleave", wait);

event.listen("card", async ({ payload }) => {
  setLang((await core.invoke("overview")).settings.lang);
  root.replaceChildren(card(payload, hide));
  const box = root.getBoundingClientRect();
  await core.invoke("show_card", { width: Math.ceil(box.width), height: Math.ceil(box.height) });
  // Solange der Preis noch gesucht wird, bleibt die Karte stehen.
  if (payload.pending) clearTimeout(timer);
  else wait();
});
