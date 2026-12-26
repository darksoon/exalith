import { setLang } from "./i18n.js";
import { card } from "./render.js";

const { core, event } = window.__TAURI__;
const root = document.getElementById("card");
const VISIBLE_MS = 12000;
const TICK_MS = 2500;
let visible = VISIBLE_MS;
let timer;
let open = false;

const hide = () => {
  clearTimeout(timer);
  open = false;
  core.invoke("hide_card");
};
const wait = () => {
  clearTimeout(timer);
  timer = setTimeout(hide, visible);
};
root.addEventListener("mouseenter", () => clearTimeout(timer));
root.addEventListener("mouseleave", wait);

event.listen("card", async ({ payload }) => {
  setLang((await core.invoke("overview")).settings.lang);
  const node = card(payload, hide);
  // Nur beim Öffnen: kommt der Preis nach, bleibt die Karte ruhig stehen.
  if (!open) node.classList.add("enter");
  open = true;
  root.replaceChildren(node);
  const box = root.getBoundingClientRect();
  try {
    await core.invoke("show_card", { width: Math.ceil(box.width), height: Math.ceil(box.height) });
  } finally {
    node.classList.add("shown");
  }
  visible = payload.kept ? TICK_MS : VISIBLE_MS;
  // Solange der Preis noch gesucht wird, bleibt die Karte stehen.
  if (payload.pending) clearTimeout(timer);
  else wait();
});
