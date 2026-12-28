// Der Guide-Teil des Formulars: Textfelder mit Werkzeugen, Videos, Phasen, Akte.
import { pick } from "./api.js";
import { blocks, references } from "./markup.js";
import { everything, local, mark, useTree } from "./refs.js";
import { el, loadGems, loadItems, ready, tree } from "./words.js";

let loading;
const names = () => (loading ??= Promise.all([tree(), loadGems(), ready(), loadItems()]).then(([data]) => {
  useTree(data);
  const all = everything();
  return { all, english: new Map(all.map(([shown, en]) => [shown.toLowerCase(), en]).reverse()) };
}));
// Ohne die Namenslisten bleibt der Text, wie er ist.
const change = (how) => async (text) => {
  if (!text.includes("[[")) return text;
  const list = await names().catch(() => null);
  return list ? references(text, (name) => how(name, list)) : text;
};
const toEnglish = change((name, { english }) => english.get(name.toLowerCase()) ?? name);
const toLocal = change((name) => local(name));

const inline = (parts) => parts.map((one) => (one.bold !== undefined ? el("strong", {}, one.bold) : one.ref !== undefined ? el("span", { class: "ref", "data-ref": one.ref }, one.ref) : one.text));
function preview(text) {
  return blocks(text).map((block) =>
    block.kind === "heading" ? el("h3", {}, ...inline(block.parts))
    : block.kind === "list" ? el("ul", {}, ...block.lines.map((line) => el("li", {}, ...inline(line))))
    : el("p", {}, ...block.lines.flatMap((line, i) => [i ? el("br") : null, ...inline(line)])));
}

function tools(area) {
  const insert = (before, after = "") => {
    const { selectionStart: from, selectionEnd: to, value } = area;
    const text = `${before}${value.slice(from, to)}${after}`;
    if (area.maxLength > 0 && value.length - (to - from) + text.length > area.maxLength) return;
    area.setRangeText(text, from, to, "end");
    if (after && from === to) area.selectionEnd = area.selectionStart = from + before.length;
    area.focus();
    area.dispatchEvent(new Event("input", { bubbles: true }));
  };
  const lines = (sign) => {
    const start = area.value.lastIndexOf("\n", area.selectionStart - 1) + 1;
    const end = Math.max(start, area.selectionEnd);
    area.setSelectionRange(start, end);
    const text = area.value.slice(start, end);
    area.setSelectionRange(start, start);
    if (!text) return insert(sign);
    const marked = text.split("\n").map((line) => (line.startsWith(sign) ? line : sign + line)).join("\n");
    area.setSelectionRange(start, end);
    area.setRangeText("", start, end, "start");
    insert(marked);
  };
  const found = el("ul", { class: "found" });
  const search = el("input", { type: "search", maxlength: "60", placeholder: pick("Gemme, Punkt oder Item suchen", "Search a gem, point or item"), "aria-label": pick("Gemme, Punkt oder Item suchen", "Search a gem, point or item") });
  const box = el("div", { class: "refsearch", hidden: true }, search, found);
  const take = (shown) => {
    box.hidden = true;
    search.value = "";
    found.replaceChildren();
    insert(`[[${shown}]]`);
  };
  search.addEventListener("input", async (event) => {
    event.stopPropagation();
    const text = search.value.trim().toLowerCase();
    const list = await names().catch(() => null);
    if (text !== search.value.trim().toLowerCase()) return;
    const hits = text.length < 2 || !list ? [] : list.all.filter(([shown, en]) => shown.toLowerCase().includes(text) || en.toLowerCase().includes(text))
      .sort(([a], [b]) => b.toLowerCase().startsWith(text) - a.toLowerCase().startsWith(text) || a.length - b.length).slice(0, 8);
    found.replaceChildren(...hits.map(([shown, en]) => el("li", {}, el("button", { type: "button", onclick: () => take(shown) }, shown, shown !== en && el("small", {}, en)))));
  });
  search.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      found.querySelector("button")?.click();
    } else if (event.key === "Escape") {
      box.hidden = true;
      area.focus();
    }
  });
  const view = el("div", { class: "preview words", hidden: true });
  const button = (label, onclick) => el("button", { type: "button", onclick }, label);
  const look = button(pick("Vorschau", "Preview"), async () => {
    const show = view.hidden;
    if (show) {
      view.replaceChildren(...preview(await toEnglish(area.value)));
      if (area.value.includes("[[")) mark(view);
    }
    view.hidden = !show;
    area.hidden = show;
    look.setAttribute("aria-pressed", String(show));
  });
  // Nicht in das <label>, sonst löst ein Klick auf die Beschriftung den ersten Knopf aus.
  const label = area.closest("label");
  label.after(el("div", { class: "write" }, el("div", { class: "toolbar" },
    button(pick("Überschrift", "Heading"), () => lines("## ")), button(pick("Liste", "List"), () => lines("- ")), button(pick("Fett", "Bold"), () => insert("**", "**")),
    button(pick("Gemme oder Item", "Gem or item"), () => {
      box.hidden = !box.hidden;
      if (!box.hidden) search.focus();
    }), look), box, view));
}

const rows = (form, id) => form.querySelector(`#${id} [data-rows]`);
function add(form, id, values = {}) {
  const part = form.querySelector(`#${id}`);
  const row = part.querySelector("template").content.firstElementChild.cloneNode(true);
  for (const [key, value] of Object.entries(values)) row.querySelector(`[data-${key}]`).value = value;
  row.querySelector("[data-away]").addEventListener("click", () => {
    row.remove();
    limit(form);
    form.dispatchEvent(new Event("input"));
  });
  rows(form, id).append(row);
  row.querySelectorAll("[data-rich]").forEach(tools);
  limit(form);
  return row;
}
const MOST = { videos: 6, stages: 10 };
const limit = (form) => {
  for (const [id, most] of Object.entries(MOST)) form.querySelector(`#${id} [data-add]`).disabled = rows(form, id).children.length >= most;
};

export function startGuide(form) {
  form.querySelectorAll("textarea[data-rich]").forEach(tools);
  for (const id of Object.keys(MOST)) form.querySelector(`#${id} [data-add]`).addEventListener("click", () => add(form, id).querySelector("input").focus());
  return { toEnglish, toLocal };
}

const field = (form, key) => form.querySelector(`[data-field="${key}"]`);
const TEXTS = ["play", "gear", "more"];

export async function readGuide(form) {
  const split = (key) => field(form, key).value.split("\n").map((line) => line.trim()).filter(Boolean);
  const guide = { pros: split("pros"), cons: split("cons"), acts: {}, picks: {} };
  for (const key of TEXTS) guide[key] = await toEnglish(field(form, key).value);
  for (let act = 1; act <= 6; act++) guide.acts[act] = await toEnglish(field(form, `act${act}`).value);
  for (const box of form.querySelectorAll("[data-choice]")) {
    const chosen = box.querySelector("input:checked")?.value;
    if (chosen) guide.picks[box.dataset.choice] = { pick: chosen, why: box.querySelector("[data-why]").value };
  }
  guide.videos = [...rows(form, "videos").children].map((row) => ({ url: row.querySelector("[data-url]").value.trim(), title: row.querySelector("[data-title]").value })).filter((one) => one.url);
  guide.stages = await Promise.all([...rows(form, "stages").children].map(async (row) => ({ title: row.querySelector("[data-title]").value, text: await toEnglish(row.querySelector("[data-text]").value) })));
  // Die Version allein macht noch keinen Guide.
  const written = [guide.pros, guide.cons, guide.videos, guide.stages, Object.keys(guide.picks), ...TEXTS.map((key) => guide[key]), ...Object.values(guide.acts)].some((one) => one.length);
  if (written) guide.patch = field(form, "patch").value;
  return guide;
}

export async function fillGuide(form, guide, stages = []) {
  if (guide.patch) field(form, "patch").value = guide.patch;
  for (const key of ["pros", "cons"]) field(form, key).value = (guide[key] ?? []).join("\n");
  for (const key of TEXTS) field(form, key).value = await toLocal(guide[key] ?? "");
  for (const [act, text] of Object.entries(guide.acts ?? {})) field(form, `act${act}`).value = await toLocal(text);
  for (const [id, { pick: chosen, why }] of Object.entries(guide.picks ?? {})) {
    const box = form.querySelector(`[data-choice="${id}"]`);
    if (!box) continue;
    for (const option of box.querySelectorAll("[type=radio]")) option.checked = option.value === chosen;
    box.querySelector("[data-why]").value = why;
  }
  for (const one of guide.videos ?? []) add(form, "videos", one);
  for (const one of guide.stages ?? []) add(form, "stages", { title: one.title, text: await toLocal(one.text) });
  form.querySelector("#guide").open = Object.keys(guide).length > 0;
  const take = form.querySelector("#take");
  take.hidden = stages.length < 2;
  take.addEventListener("click", () => {
    const there = new Set([...rows(form, "stages").querySelectorAll("[data-title]")].map((input) => input.value.toLowerCase()));
    for (const title of stages) if (title && !there.has(title.toLowerCase()) && rows(form, "stages").children.length < MOST.stages) add(form, "stages", { title: title.slice(0, 60) });
  });
}
