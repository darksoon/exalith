import { advice, el } from "./advice.js";
import { atlasPanel, onAtlas } from "./atlas.js";
import { setLang, t } from "./i18n.js";

const { core, event } = window.__TAURI__;
const root = document.getElementById("advisor");
let open = false;
let tab = localStorage.getItem("exalith.advisor") === "atlas" ? "atlas" : "build";
let drawing = 0;
// Solange die Maustaste unten ist, nicht neu zeichnen: sonst verschwindet der Knopf unter der Maus,
// und der Klick geht verloren.
let pressed = false, dragging = false, waiting = false;
root.addEventListener("pointerdown", () => { pressed = true; });
for (const end of ["pointerup", "pointercancel"]) {
  // Erst nach dem Klick, der auf das Loslassen folgt.
  addEventListener(end, () => setTimeout(() => { pressed = false; resume(); }));
}
function resume() {
  if (waiting) draw();
}

function hide() {
  open = false;
  core.invoke("hide_advisor");
}

const act = {
  search: () => core.invoke("start_plan"),
  stop: () => core.invoke("stop_plan"),
  main: () => { hide(); core.invoke("open_main", { build: true }); },
  offer: (offer) => core.invoke("open_offer", { offer }),
};

/** Mit gedrückter Maus ziehen. Wo die Maus ist, weiß die App selbst: das Fenster wandert ja mit. */
function drag(node, start) {
  let how, busy = false, moved = false;
  const tell = () => core.invoke("move_advisor", { how });
  node.addEventListener("pointerdown", (e) => {
    if (e.button || e.target.closest("button")) return;
    node.setPointerCapture(e.pointerId);
    dragging = true;
    moved = false;
    how = start(e);
  });
  node.addEventListener("pointermove", async () => {
    if (!dragging || busy) return;
    busy = moved = true;
    await tell().finally(() => { busy = false; });
  });
  node.addEventListener("lostpointercapture", async () => {
    // Nur geklickt: dann bleibt alles, wie es war.
    if (moved) {
      await tell();
      await core.invoke("move_advisor", { how: "drop" });
    }
    dragging = false;
    resume();
  });
}

function choose(name) {
  tab = name;
  localStorage.setItem("exalith.advisor", name);
  scrollTo(0, 0);
  draw();
}

function header(view) {
  const close = el("button", { className: "close", type: "button", textContent: "×", onclick: hide });
  close.setAttribute("aria-label", t("close"));
  const tabs = ["build", "atlas"].map((name) => {
    const button = el("button", { type: "button", textContent: t(name === "build" ? "advisorBuild" : "atlas"), onclick: () => choose(name) });
    button.setAttribute("aria-pressed", String(name === tab));
    return button;
  });
  const head = el("header", {},
    el("div", { title: t("advisorMove") }, el("span", { textContent: view.who ?? "Exalith" }), view.loaded ? el("small", { textContent: view.loaded }) : null),
    el("div", { className: "tabs" }, ...tabs), close);
  drag(head, (e) => ({ move: { x: e.clientX, y: e.clientY } }));
  head.addEventListener("dblclick", async (e) => {
    if (e.target.closest("button")) return;
    await core.invoke("move_advisor", { how: "reset" });
    draw();
  });
  return head;
}

async function draw() {
  waiting = pressed || dragging;
  if (waiting) return;
  const nr = ++drawing;
  const [view, { settings }] = await Promise.all([core.invoke("advisor"), core.invoke("overview")]);
  setLang(settings.lang);
  const body = tab === "atlas"
    ? await atlasPanel(draw).catch(() => [el("p", { textContent: t("atlasFailed") })])
    : advice(view, act);
  // Inzwischen neu gezeichnet: das hier wäre schon alt.
  if (nr !== drawing) return;
  waiting = pressed || dragging;
  if (waiting) return;
  const grip = el("div", { className: "grip", title: t("advisorSize") });
  drag(grip, (e) => ({ size: { rest: innerHeight - e.clientY } }));
  root.replaceChildren(header(view), ...body, grip);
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
onAtlas(() => { if (open) draw(); });
