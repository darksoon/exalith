import { setLang } from "./i18n.js";
import { card } from "./render.js";

const { core, event } = window.__TAURI__;
const root = document.getElementById("card");
const VISIBLE_MS = 12000;
const TICK_MS = 2500;
let visible = VISIBLE_MS;
let timer;
let open = false;
// Nummer der gezeigten Prüfung: beim Ausblenden darf nur sie abgebrochen werden.
let nr;
let pending = false;
// Kommt gar keine Antwort mehr, verschwindet die Karte trotzdem.
const PENDING_MS = 90000;

const hide = () => {
  clearTimeout(timer);
  open = false;
  core.invoke("hide_card", { nr });
};
const wait = () => {
  clearTimeout(timer);
  timer = setTimeout(hide, pending ? PENDING_MS : visible);
};
root.addEventListener("mouseenter", () => clearTimeout(timer));
root.addEventListener("mouseleave", wait);

event.listen("card", async ({ payload }) => {
  setLang((await core.invoke("overview")).settings.lang);
  // Zwei Antworten können sich überholen: die fertige bleibt stehen.
  if (payload.nr < nr || (payload.nr === nr && payload.pending && !pending)) return;
  const node = card(payload, hide);
  // Nur beim Öffnen: kommt der Preis nach, bleibt die Karte ruhig stehen.
  if (!open) node.classList.add("enter");
  open = true;
  ({ nr, pending } = payload);
  visible = payload.kept ? TICK_MS : VISIBLE_MS;
  root.replaceChildren(node);
  const box = root.getBoundingClientRect();
  try {
    await core.invoke("show_card", { width: Math.ceil(box.width), height: Math.ceil(box.height) });
  } finally {
    node.classList.add("shown");
  }
  wait();
});
// Abgebrochen, etwa weil die Liga gewechselt hat: es kommt nichts mehr nach.
event.listen("stopped", () => {
  pending = false;
  if (open) wait();
});
