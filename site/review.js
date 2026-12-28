import { call, pick } from "./api.js";
import { el } from "./words.js";

const form = document.getElementById("login");
const queue = document.getElementById("queue");
const status = document.querySelector(".status");
let key;

const decide = (label, body, sure) => el("button", { type: "button", class: "quiet", onclick: async (event) => {
  if (sure && !confirm(sure)) return;
  event.target.disabled = true;
  try {
    await call("POST", "/api/admin", { key, body });
    await load();
  } catch (error) {
    status.textContent = error.message;
    event.target.disabled = false;
  }
} }, label);
const block = (kind, target) => [
  decide(pick("Sperren", "Block"), { kind, target, state: "blocked" }, pick("Wirklich sperren?", "Really block?")),
  kind === "creator" && decide(pick("Mit allen Builds sperren", "Block with all builds"), { kind, target, state: "blocked", builds: true }, pick("Profil und alle seine Builds sperren?", "Block the profile and all its builds?")),
].filter(Boolean);
// Alles, was jemand schreiben konnte, damit nichts ungesehen freigegeben wird.
const written = (value) => (typeof value === "string" ? [value] : value && typeof value === "object" ? Object.values(value).flatMap(written) : []);
const entry = (title, href, texts, ...buttons) => el("li", {}, el("h3", {}, el("a", { href, target: "_blank", rel: "noopener" }, title)), ...texts.filter(Boolean).map((text) => el("p", {}, text)), el("p", { class: "actions" }, ...buttons));

async function load() {
  const { builds, creators, reports, blocked } = await call("GET", "/api/admin", { key });
  form.hidden = true;
  const part = (title, list) => [el("h2", {}, `${title} (${list.length})`), el("ul", { class: "queue" }, ...list)];
  queue.replaceChildren(
    ...part(pick("Meldungen", "Reports"), reports.map((r) => entry(`${r.kind}: ${r.target}`, `/${r.kind === "build" ? "b" : "c"}/${r.target}`, [r.reason, r.note], ...block(r.kind, r.target), decide(pick("Erledigt", "Done"), { kind: "report", target: String(r.id) })))),
    ...part("Builds", builds.map((b) => entry(b.title, `/b/${b.id}`, [`${b.ascendancy || b.class}, ${b.level}${b.creator ? `, ${b.creator}` : ""}`, b.about, `${pick("Im Build", "In the build")}: ${[...new Set([b.skill, ...JSON.parse(b.names ?? "[]")])].join(" · ")}`, ...written(JSON.parse(b.guide)), ...written(JSON.parse(b.changes))], decide(pick("Freigeben", "Approve"), { kind: "build", target: b.id, state: "public", updated: b.updated }), decide(pick("Nur mit Link", "Link only"), { kind: "build", target: b.id, state: "link" }), ...block("build", b.id)))),
    ...part("Creator", creators.map((c) => entry(c.name, `/c/${c.handle}`, [c.bio, ...JSON.parse(c.links)], decide(pick("Freigeben", "Approve"), { kind: "creator", target: c.handle, state: "public", updated: c.updated }), ...block("creator", c.handle)))),
    ...part(pick("Gesperrt", "Blocked"), blocked.map((b) => entry(`${b.kind}: ${b.name}`, `/${b.kind === "build" ? "b" : "c"}/${b.target}`, [], decide(pick("Entsperren", "Unblock"), { kind: b.kind, target: b.target, state: b.kind === "build" ? "link" : "pending" })))));
}
form.addEventListener("submit", async (event) => {
  event.preventDefault();
  key = form.elements.key.value;
  status.textContent = "";
  try {
    await load();
  } catch (error) {
    status.textContent = error.message;
  }
});
