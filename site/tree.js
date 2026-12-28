// Der Passivbaum auf einer Zeichenfläche: ziehen, zoomen, Punkte ansehen, suchen und im Planer setzen.
import { el, gem, gemInfo, german, line, name, plain, rich } from "./words.js";

const [ID, X, Y, KIND, TEXT, ASCENDANCY, KEY, ICON, LOOK, NEEDS] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
const [SMALL, NOTABLE, KEYSTONE, JEWEL, START, ASCENDANCY_START, ATTRIBUTE, MASTERY] = [0, 1, 2, 3, 4, 5, 6, 7];
// Halbe Breite der Symbole. Die Bilder von GGG sind halb so groß wie der Baum.
const SIZE = [34, 49, 68, 60, 0, 40, 34, 0];
const FRAMES = [
  { [SMALL]: ["PSSkillFrame", "PSSkillFrameActive"], [ATTRIBUTE]: ["PSSkillFrame", "PSSkillFrameActive"], [NOTABLE]: ["NotableFrameUnallocated", "NotableFrameAllocated"], [KEYSTONE]: ["KeystoneFrameUnallocated", "KeystoneFrameAllocated"], [JEWEL]: ["JewelFrameUnallocated", "JewelFrameAllocated"] },
  { [NOTABLE]: ["BlightedNotableFrameUnallocated", "BlightedNotableFrameAllocated"] },
  { [SMALL]: ["AscendancyFrameMultichoiceUnallocated", "AscendancyFrameMultichoiceAllocated"], [NOTABLE]: ["AscendancyFrameMultichoiceUnallocated", "AscendancyFrameMultichoiceAllocated"] },
  { [SMALL]: ["OracleFrameUnallocated", "OracleFrameAllocated"], [ATTRIBUTE]: ["OracleFrameUnallocated", "OracleFrameAllocated"], [NOTABLE]: ["OracleFrameNotableUnallocated", "OracleFrameNotableAllocated"] },
];
const ASCENDED = { [SMALL]: ["AscendancyFrameNormalUnallocated", "AscendancyFrameNormalAllocated"], [NOTABLE]: ["AscendancyFrameNotableUnallocated", "AscendancyFrameNotableAllocated"] };
const ATTRIBUTES = [26297, 14927, 57022];
const say = german
  ? { in: "Näher", out: "Weiter weg", fit: "Ganzer Build", big: "Groß", small: "Kleiner", label: "Passivbaum. Mit Pfeiltasten verschieben, mit Plus und Minus zoomen. Punkte findest du über die Suche, Enter wählt den gefundenen. Alle wichtigen Punkte stehen als Liste darunter.", set1: "Nur Waffensatz 1", set2: "Nur Waffensatz 2", jewel: "Juwel", search: "Im Baum suchen", close: "Schließen", anoint: "Salbung", by: "Durch Salbung", hits: (n) => `${n} Treffer`, points: (n) => `Gewährt ${n} Punkte`,
      kinds: { [KEYSTONE]: "Schlüsselfertigkeit", [NOTABLE]: "Bedeutende Fertigkeit", [JEWEL]: "Juwelenfassung" }, either: "Stärke, Geschick oder Intelligenz: du wählst beim Setzen." }
  : { in: "Closer", out: "Further out", fit: "Whole build", big: "Large", small: "Smaller", label: "Passive tree. Move with the arrow keys, zoom with plus and minus. Use the search to find points, Enter picks the one found. All key points are listed below.", set1: "Weapon set 1 only", set2: "Weapon set 2 only", jewel: "Jewel", search: "Search the tree", close: "Close", anoint: "Anoint", by: "From an anoint", hits: (n) => `${n} found`, points: (n) => `Grants ${n} points`,
      kinds: { [KEYSTONE]: "Keystone", [NOTABLE]: "Notable", [JEWEL]: "Jewel socket" }, either: "Strength, Dexterity or Intelligence: you choose when you take it." };

export function createTree(host, data, { pick, act, preview, note, wheel } = {}) {
  const canvas = el("canvas", { tabindex: "0", role: "img", "aria-label": say.label });
  const tip = el("div", { class: "tip", hidden: true });
  const card = el("aside", { class: "nodecard", hidden: true });
  const big = el("button", { type: "button", onclick: () => enlarge() }, say.big);
  const found = el("span", { role: "status" });
  const search = el("input", { type: "search", placeholder: say.search, "aria-label": say.search, maxlength: "60", oninput: () => find(), onkeydown: (event) => event.key === "Enter" && (event.preventDefault(), next()) });
  const tools = el("div", { class: "tools" },
    el("button", { type: "button", "aria-label": say.in, title: say.in, onclick: () => zoom(1.4) }, "+"),
    el("button", { type: "button", "aria-label": say.out, title: say.out, onclick: () => zoom(1 / 1.4) }, "−"),
    el("button", { type: "button", onclick: () => fit() }, say.fit), big);
  const legend = el("p", { class: "legend", hidden: true }, el("span", { class: "one" }, say.set1), el("span", { class: "two" }, say.set2));
  host.append(canvas, tip, el("div", { class: "treesearch" }, search, found), tools, legend, card);
  const ctx = canvas.getContext("2d");
  const index = new Map(data.nodes.map((node, i) => [node[ID], i]));
  const byTitle = new Map();
  data.nodes.forEach((node, i) => node[KIND] === NOTABLE && !node[ASCENDANCY] && byTitle.set(data.english[node[TEXT]][0], i));
  const keystones = new Map(data.nodes.flatMap((node, i) => (node[KIND] === KEYSTONE ? [[data.english[node[TEXT]][0], i]] : [])));
  const masteries = Object.entries(data.lit).map(([i, near]) => [Number(i), near]);
  const view = { x: 0, y: 0, scale: 0.03 };
  let width = 0;
  let height = 0;
  let way = null, wayPath;
  let spec, places, paths, hovered, frame, items, person, swaps, anointed = new Set(), hits = [], hitAt = -1;

  // Bilder kommen nach und nach. Bis dahin zeigen Punkte den Baum.
  const pictures = new Map();
  function picture(file) {
    if (!pictures.has(file)) {
      const image = new Image();
      pictures.set(file, null);
      image.src = `/tree/${file}.webp`;
      image.decode().then(() => {
        pictures.set(file, image);
        redraw();
      }, () => {});
    }
    return pictures.get(file);
  }

  // Manche Klassen haben auf demselben Punkt etwas anderes.
  function shown(i) {
    const node = data.nodes[i];
    const attribute = spec.attributes.findIndex((ids) => ids.includes(node[ID]));
    const swap = data.other[attribute >= 0 ? ATTRIBUTES[attribute] : swaps[node[ID]]];
    const choice = spec.choices?.find(([id]) => id === node[ID])?.[1];
    if (choice && data.choices[choice]) return { text: data.choices[choice][0], icon: data.choices[choice][1] };
    return swap ? { text: swap[0], icon: swap[1] } : { text: node[TEXT], icon: node[ICON] ?? 0 };
  }

  function join(path, from, to, x, y) {
    path.moveTo(from[0], from[1]);
    if (x === undefined) return path.lineTo(to[0], to[1]);
    const one = Math.atan2(from[1] - y, from[0] - x);
    const two = Math.atan2(to[1] - y, to[0] - x);
    const turn = ((two - one) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI;
    path.arc(x, y, Math.hypot(from[0] - x, from[1] - y), one, one + turn, turn < 0);
  }

  // Der Weg, den der Planer nehmen würde.
  function plan(i) {
    way = i === undefined || !preview ? null : preview(i);
    if (!way) return;
    const steps = new Set(way);
    const rooted = (n) => paths.set.has(n) || data.nodes[n][KIND] === START || data.nodes[n][KIND] === ASCENDANCY_START;
    wayPath = new Path2D();
    let first = true;
    for (const [a, b, x, y] of data.edges) {
      if (!places[a] || !places[b]) continue;
      const entry = first && ((a === way[0] && rooted(b)) || (b === way[0] && rooted(a)));
      if (!entry && !(steps.has(a) && steps.has(b))) continue;
      if (entry) first = false;
      join(wayPath, places[a], places[b], x, y);
    }
  }

  function prepare() {
    const make = () => new Path2D();
    const taken = new Set(spec.nodes.map((id) => index.get(id)).filter((i) => i !== undefined));
    const own = 1 + data.ascendancies.findIndex((one) => one.id === person?.base);
    places = data.nodes.map((node, i) => {
      if (node[ASCENDANCY] ? node[ASCENDANCY] !== own : false) return null;
      const needs = node[NEEDS] ?? 0;
      return !needs || taken.has(i) || anointed.has(i) || (needs > 0 && taken.has(index.get(needs))) ? [node[X], node[Y]] : null;
    });
    const sets = spec.sets.map((ids) => new Set(ids.map((id) => index.get(id))));
    const color = (i) => (anointed.has(i) && !taken.has(i) ? 3 : sets[0].has(i) && !sets[1].has(i) ? 1 : sets[1].has(i) && !sets[0].has(i) ? 2 : 0);
    paths = { quiet: make(), edges: [make(), make(), make()], dots: [make(), make(), make()], taken: [make(), make(), make(), make()], color, set: taken, seen: [] };
    for (const [a, b, x, y] of data.edges) {
      const from = places[a];
      const to = places[b];
      if (!from || !to) continue;
      const start = (i) => data.nodes[i][KIND] === START || data.nodes[i][KIND] === ASCENDANCY_START;
      const active = (taken.has(a) || start(a)) && (taken.has(b) || start(b)) && (taken.has(a) || taken.has(b));
      join(active ? paths.edges[color(a) || color(b)] : paths.quiet, from, to, x, y);
    }
    places.forEach((at, i) => {
      const kind = data.nodes[i][KIND];
      if (!at || !SIZE[kind]) return;
      paths.seen.push(i);
      const size = SIZE[kind] - 4;
      const path = taken.has(i) || anointed.has(i) ? paths.taken[color(i)] : paths.dots[kind === KEYSTONE ? 2 : kind === NOTABLE || kind === JEWEL ? 1 : 0];
      path.moveTo(at[0] + size, at[1]);
      path.arc(at[0], at[1], size, 0, 7);
    });
    legend.hidden = ![...taken].some((i) => color(i) === 1 || color(i) === 2);
  }

  const COLORS = ["#f3b45f", "#62b6e8", "#8fd06f", "#b18cff"];
  function sprite(image, [x, y, w, h], at, scale = 1) {
    ctx.drawImage(image, x, y, w, h, at[0] - w * scale, at[1] - h * scale, 2 * w * scale, 2 * h * scale);
  }

  function draw() {
    frame = undefined;
    if (!spec || !width) return;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.setTransform(dpr * view.scale, 0, 0, dpr * view.scale, dpr * (width / 2 - view.x * view.scale), dpr * (height / 2 - view.y * view.scale));
    const px = 1 / view.scale;
    const [halfX, halfY] = [(width / 2) * px, (height / 2) * px];
    const visible = (at, size) => Math.abs(at[0] - view.x) < halfX + size && Math.abs(at[1] - view.y) < halfY + size;

    const face = picture(person?.art ?? `${spec.className.toLowerCase()}-0`);
    if (face) ctx.drawImage(face, -1500, -1500, 3000, 3000);
    const ring = picture("ring");
    if (ring) ctx.drawImage(ring, -2000, -2000, 4000, 4000);

    const patterns = [picture("mastery-effect-active"), picture("mastery-effect-disabled")];
    if (patterns[0] && patterns[1]) {
      for (const [i, near] of masteries) {
        if (!places[i] || !visible(places[i], 260)) continue;
        const box = data.icons[data.nodes[i][ICON]];
        const on = near.some((n) => paths.set.has(n));
        if (box) sprite(patterns[on ? 0 : 1], on ? box.slice(0, 4) : box.slice(4), places[i]);
      }
    }

    ctx.lineWidth = Math.max(10, 0.8 * px);
    ctx.strokeStyle = "#54412f";
    ctx.stroke(paths.quiet);
    paths.edges.forEach((path, i) => {
      ctx.strokeStyle = `${COLORS[i]}40`;
      ctx.lineWidth = Math.max(44, 6 * px);
      ctx.stroke(path);
      ctx.strokeStyle = COLORS[i];
      ctx.lineWidth = Math.max(16, 2 * px);
      ctx.stroke(path);
    });

    if (way) {
      ctx.strokeStyle = "#fff0ddb0";
      ctx.lineWidth = Math.max(14, 2 * px);
      ctx.setLineDash([40, 26]);
      ctx.stroke(wayPath);
      ctx.setLineDash([]);
    }

    const active = picture("skills");
    const quiet = picture("skills-disabled");
    const frames = picture("frame");
    const jewels = picture("jewel");
    const ok = active && quiet && frames && jewels;
    // Ein Symbol unter 5 Pixeln erkennt niemand, dann reicht ein Punkt.
    const detail = [34, 49, 68].map((size) => ok && 2 * size * view.scale >= 5);
    ["#6b5441", "#8d6d50", "#a98256"].forEach((tone, i) => {
      if (detail[i]) return;
      ctx.fillStyle = tone;
      ctx.fill(paths.dots[i]);
    });
    if (!detail[1]) {
      paths.taken.forEach((path, i) => {
        ctx.fillStyle = COLORS[i];
        ctx.fill(path);
        ctx.strokeStyle = "#fff0dd";
        ctx.lineWidth = Math.max(6, 0.8 * px);
        ctx.stroke(path);
      });
    }
    if (ok) {
      for (const i of paths.seen) {
        const node = data.nodes[i];
        const at = places[i];
        const kind = node[KIND];
        const on = paths.set.has(i) || anointed.has(i);
        const level = kind === KEYSTONE ? 2 : kind === NOTABLE || kind === JEWEL ? 1 : 0;
        if (!(on ? detail[1] : detail[level]) || !visible(at, 120)) continue;
        if (kind === ASCENDANCY_START) {
          sprite(frames, data.frames.AscendancyStartNode, at);
          continue;
        }
        const box = data.icons[shown(i).icon];
        if (box && kind !== JEWEL) {
          ctx.save();
          ctx.beginPath();
          ctx.arc(at[0], at[1], box[2] * 0.98, 0, 7);
          ctx.clip();
          sprite(on ? active : quiet, on ? box.slice(0, 4) : box.slice(4), at);
          ctx.restore();
        }
        const set = node[ASCENDANCY] && !node[LOOK] ? ASCENDED : FRAMES[node[LOOK] ?? 0];
        const edge = data.frames[(set[kind] ?? FRAMES[0][kind] ?? FRAMES[0][SMALL])[on ? 1 : 0]];
        sprite(frames, edge, at);
        if (kind === JEWEL && on) {
          const jewel = items[spec.jewels.find(([id]) => id === node[ID])?.[1]];
          if (jewel) sprite(jewels, data.jewels[jewelArt(jewel)], at);
        }
        const tone = on && paths.color(i);
        if (tone) {
          ctx.beginPath();
          ctx.arc(at[0], at[1], edge[2] * 0.98, 0, 7);
          ctx.strokeStyle = COLORS[tone];
          ctx.lineWidth = Math.max(9, 1.5 * px);
          ctx.stroke();
        }
      }
    }
    // Reichweite der Juwelen. "From Nothing" wirkt um seine Schlüsselfertigkeit.
    for (const [id, item] of spec.jewels) {
      const jewel = items[item];
      if (!jewel?.radius) continue;
      const around = jewel.name === "From Nothing" && /radius of (.+?)(?: can be|$)/i.exec(jewel.mods.join(" "))?.[1];
      const at = places[keystones.get(around) ?? index.get(id)];
      if (!at) continue;
      ctx.beginPath();
      ctx.arc(at[0], at[1], jewel.radius, 0, 7);
      ctx.fillStyle = "#8f7bff12";
      ctx.fill();
      ctx.strokeStyle = "#a897ff90";
      ctx.lineWidth = Math.max(10, 1.5 * px);
      ctx.stroke();
    }
    const around = (i, tone, line) => {
      ctx.beginPath();
      ctx.arc(places[i][0], places[i][1], SIZE[data.nodes[i][KIND]] + 22 + 4 * px, 0, 7);
      ctx.strokeStyle = tone;
      ctx.lineWidth = line * px;
      ctx.stroke();
    };
    for (const i of hits) around(i, "#ff5f7e", 2.5);
    if (hovered !== undefined && places[hovered]) around(hovered, "#fff0dd", 2);
  }
  const redraw = () => (frame ??= requestAnimationFrame(draw));

  function jewelArt({ base, rarity, name: title }) {
    if (/Time-Lost/.test(base) || /Time-Lost/.test(title)) return "JewelSocketActiveLegion";
    if (/Timeless/.test(base) || /Timeless/.test(title)) return "JewelSocketActiveLegion";
    const text = `${base} ${rarity === "magic" ? title : ""}`;
    return /Ruby/.test(text) ? "JewelSocketActiveRed" : /Emerald/.test(text) ? "JewelSocketActiveGreen" : /Sapphire/.test(text) ? "JewelSocketActiveBlue" : "JewelSocketActivePrismatic";
  }

  function fit() {
    const own = [...paths.set, ...anointed].map((i) => places[i]).filter(Boolean);
    const xs = [-1500, 1500, ...own.map((at) => at[0])];
    const ys = [-1500, 1500, ...own.map((at) => at[1])];
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    view.x = (left + right) / 2;
    view.y = (top + bottom) / 2;
    view.scale = limit(Math.min((width - 40) / (right - left + 700), (height - 70) / (bottom - top + 700)));
    redraw();
  }
  const limit = (scale) => Math.min(0.8, Math.max(0.008, scale));
  function zoom(factor, x = width / 2, y = height / 2) {
    const next = limit(view.scale * factor);
    view.x += (x - width / 2) * (1 / view.scale - 1 / next);
    view.y += (y - height / 2) * (1 / view.scale - 1 / next);
    view.scale = next;
    redraw();
  }

  function enlarge(on = !host.classList.contains("full")) {
    host.classList.toggle("full", on);
    document.documentElement.classList.toggle("locked", on);
    big.textContent = on ? say.small : say.big;
    canvas.focus({ preventScroll: true });
  }

  function find() {
    const words = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    hitAt = -1;
    hits = words.join("").length < 2 ? [] : paths.seen.filter((i) => {
      const { title, lines } = describe(i);
      const all = `${title} ${lines.map(plain).join(" ")} ${data.english[shown(i).text][0]}`.toLowerCase();
      return words.every((word) => all.includes(word));
    });
    found.textContent = words.length ? say.hits(hits.length) : "";
    redraw();
  }
  function next() {
    if (!hits.length) return;
    hitAt = (hitAt + 1) % hits.length;
    const i = hits[hitAt];
    [view.x, view.y] = places[i];
    view.scale = Math.max(view.scale, 0.22);
    hovered = i;
    plan(i);
    pin(i, act?.(i));
    found.textContent = `${hitAt + 1} / ${hits.length}: ${describe(i).title}`;
    redraw();
  }

  function describe(i) {
    const node = data.nodes[i];
    const { text, key } = shown(i);
    const [title, stats, extra = {}] = data.texts[text];
    const at = spec.jewels.find(([id]) => id === node[ID])?.[1];
    const jewel = items[at];
    const lines = jewel ? [...jewel.implicits, ...jewel.mods].map(line) : node[KIND] === ATTRIBUTE && text === node[TEXT] ? [say.either] : stats;
    return { title: jewel ? name(jewel.rarity === "unique" ? jewel.name : jewel.base || jewel.name) : title, lines, extra, kind: node[KIND], key, id: node[ID], ascended: Boolean(node[ASCENDANCY]), anointed: anointed.has(i) && !paths.set.has(i) };
  }

  // Der volle Text wie im Spiel. In der Karte sind die Begriffe erklärt.
  function words(i, full) {
    const { title, lines, extra, kind, anointed: oil } = describe(i);
    const show = full ? (text) => rich(text) : (text) => [plain(text)];
    const skill = extra.g && gem(extra.g);
    return [
      el(full ? "h3" : "b", {}, title), (say.kinds[kind] || oil) && el("small", {}, [say.kinds[kind], oil && say.by].filter(Boolean).join(" · ")),
      ...lines.flatMap((text) => text.split("\n")).map((text) => el("span", { class: "stat" }, ...show(text))),
      extra.p && el("span", { class: "stat" }, say.points(extra.p)),
      extra.f && el("em", {}, extra.f),
      extra.r && el("small", { class: "oils" }, `${say.anoint}: ${extra.r.join(" + ")}`),
      full && skill && el("div", { class: "granted" }, el("h4", {}, skill.n), ...gemInfo(skill, 20)),
    ].filter(Boolean);
  }

  function pin(i, more) {
    // Der Knopf mit dem Fokus verschwindet gleich, die Tastatur soll im Baum bleiben.
    const inside = card.contains(document.activeElement);
    card.hidden = i === undefined;
    if (inside) canvas.focus({ preventScroll: true });
    if (i === undefined) return;
    card.replaceChildren(el("button", { type: "button", class: "close", "aria-label": say.close, onclick: () => pin() }, "×"), ...words(i, true), ...(more ? [more] : []));
    card.scrollTop = 0;
    tip.hidden = true;
  }

  function nearest(x, y) {
    const wx = (x - width / 2) / view.scale + view.x;
    const wy = (y - height / 2) / view.scale + view.y;
    let best;
    let near = 12 / view.scale;
    for (const i of paths.seen) {
      const far = Math.hypot(places[i][0] - wx, places[i][1] - wy) - SIZE[data.nodes[i][KIND]];
      if (far < near) [near, best] = [far, i];
    }
    return best;
  }

  function point(x, y) {
    const best = nearest(x, y);
    if (best !== hovered) {
      hovered = best;
      plan(best);
      redraw();
    }
    tip.hidden = best === undefined;
    canvas.style.cursor = best === undefined ? "" : "pointer";
    if (best === undefined) return;
    const cost = note?.(best, way);
    tip.replaceChildren(...words(best, false), ...(cost ? [el("small", { class: "cost" }, cost)] : []));
    tip.style.left = `${Math.max(8, Math.min(width - tip.offsetWidth - 8, x + 16))}px`;
    tip.style.top = `${y + 20 + tip.offsetHeight > height ? Math.max(8, y - tip.offsetHeight - 14) : y + 20}px`;
  }
  function press(x, y, event) {
    const i = nearest(x, y);
    if (i !== undefined && pick?.(i, event)) {
      hovered = undefined;
      if (event.pointerType === "mouse" && card.hidden) point(x, y);
      return;
    }
    pin(i);
  }

  const pointers = new Map();
  let moved = 0;
  const at = (event) => {
    const box = canvas.getBoundingClientRect();
    return [event.clientX - box.left, event.clientY - box.top];
  };
  canvas.addEventListener("pointerdown", (event) => {
    pointers.set(event.pointerId, at(event));
    canvas.setPointerCapture(event.pointerId);
    moved = 0;
  });
  canvas.addEventListener("pointermove", (event) => {
    const now = at(event);
    const before = pointers.get(event.pointerId);
    if (!before) return point(...now);
    const others = [...pointers].filter(([id]) => id !== event.pointerId);
    if (others.length) {
      const [ox, oy] = others[0][1];
      const factor = Math.hypot(now[0] - ox, now[1] - oy) / Math.max(1, Math.hypot(before[0] - ox, before[1] - oy));
      zoom(factor, (now[0] + ox) / 2, (now[1] + oy) / 2);
    } else {
      view.x -= (now[0] - before[0]) / view.scale;
      view.y -= (now[1] - before[1]) / view.scale;
    }
    moved += Math.hypot(now[0] - before[0], now[1] - before[1]);
    pointers.set(event.pointerId, now);
    tip.hidden = true;
    redraw();
  });
  const release = (event) => {
    if (pointers.delete(event.pointerId) && moved < 6 && event.type === "pointerup") press(...at(event), event);
  };
  canvas.addEventListener("pointerup", release);
  canvas.addEventListener("pointercancel", release);
  canvas.addEventListener("pointerleave", () => {
    hovered = undefined;
    way = null;
    tip.hidden = true;
    redraw();
  });
  // Das Mausrad scrollt die Seite, bis jemand in den Baum geklickt hat.
  canvas.addEventListener("wheel", (event) => {
    if (!wheel && document.activeElement !== canvas && !event.ctrlKey) return;
    event.preventDefault();
    zoom(Math.exp(-Math.max(-120, Math.min(120, event.deltaY)) / 400), ...at(event));
  }, { passive: false });
  canvas.addEventListener("keydown", (event) => {
    const step = 60 / view.scale;
    const act = {
      ArrowLeft: () => (view.x -= step), ArrowRight: () => (view.x += step), ArrowUp: () => (view.y -= step), ArrowDown: () => (view.y += step),
      "+": () => zoom(1.4), "-": () => zoom(1 / 1.4), 0: fit,
      Enter: () => hovered !== undefined && !pick?.(hovered, event) && pin(hovered),
    }[event.key];
    if (!act) return;
    event.preventDefault();
    act();
    redraw();
  });
  addEventListener("keydown", (event) => event.key === "Escape" && (card.hidden ? host.classList.contains("full") && enlarge(false) : pin()));

  new ResizeObserver(() => {
    const first = !width;
    ({ width, height } = canvas.getBoundingClientRect());
    const dpr = Math.min(devicePixelRatio || 1, 2);
    canvas.width = width * dpr;
    canvas.height = height * dpr;
    if (!spec) return;
    if (first) fit();
    draw();
  }).observe(canvas);

  return {
    // className: Klasse, falls keine Aszendenz gewählt ist. gear: getragene Items, für Salbungen.
    show(nextSpec, allItems, { className, gear = [], keep = false } = {}) {
      spec = { ...nextSpec, className: data.classes[className] ? className : "Witch" };
      items = allItems;
      // Ältere Codes nennen die Aszendenz nicht, ihre Punkte verraten sie.
      const hint = spec.nodes.map((id) => data.nodes[index.get(id)]?.[ASCENDANCY]).find(Boolean);
      person = data.ascendancies.find((one) => one.id === spec.ascendancy) ?? data.ascendancies[hint - 1];
      if (person) spec.className = person.c;
      swaps = { ...data.classes[spec.className].o, ...person?.o };
      const jewels = spec.jewels.map(([, at]) => at);
      anointed = new Set([...gear, ...jewels].filter((at) => items[at]).flatMap((at) => [...items[at].implicits, ...items[at].mods]).map((mod) => byTitle.get(/^Allocates (.+)$/.exec(mod)?.[1])).filter((i) => i !== undefined));
      // Manche Fassungen gewährt ein Item. Was darin steckt, zeigt der Baum trotzdem.
      for (const [id] of spec.jewels) if (index.has(id) && !spec.nodes.includes(id)) anointed.add(index.get(id));
      if (!keep) {
        hovered = undefined;
        pin();
      }
      way = null;
      prepare();
      find();
      redraw();
      if (width && !keep) fit();
      const taken = [...paths.set];
      const own = (i) => ![START, ASCENDANCY_START].includes(data.nodes[i][KIND]) && !data.free?.includes(data.nodes[i][ID]);
      const sets = spec.sets.map((set) => set.filter((id) => index.has(id)).length);
      return {
        // Wie in PoB: alle gemeinsamen Punkte und der größere der beiden Waffensätze.
        points: Math.max(...sets) + taken.filter((i) => own(i) && !data.nodes[i][ASCENDANCY] && !spec.sets.some((set) => set.includes(data.nodes[i][ID]))).length,
        sets,
        ascendancy: taken.filter((i) => own(i) && data.nodes[i][ASCENDANCY]).length,
        lost: spec.nodes.filter((id) => !index.has(id)).length,
      };
    },
    refresh: () => redraw(),
    card: pin,
    className: () => spec.className,
    // Alle wichtigen Punkte in Worten, für Tastatur, Vorleser und zum Nachlesen.
    points: () => [...paths.set, ...anointed].map(describe).filter(({ kind }) => kind === NOTABLE || kind === KEYSTONE).sort((a, b) => b.kind - a.kind || a.title.localeCompare(b.title)),
    // Was alle Punkte zusammen bringen: gleiche Zeilen mit einer Zahl werden addiert.
    totals() {
      const sums = new Map();
      for (const i of [...paths.set, ...anointed]) {
        if (data.nodes[i][KIND] === JEWEL || (data.nodes[i][KIND] === ATTRIBUTE && shown(i).text === data.nodes[i][TEXT])) continue;
        for (const text of describe(i).lines.flatMap((part) => part.split("\n"))) {
          const numbers = text.match(/\d+(?:\.\d+)?/g) ?? [];
          const key = numbers.length === 1 ? text.replace(/\d+(?:\.\d+)?/, "#") : text;
          const one = sums.get(key) ?? { sum: 0, times: 0, single: numbers.length === 1 };
          one.sum += Number(numbers[0] ?? 0);
          one.times += 1;
          sums.set(key, one);
        }
      }
      return [...sums].sort(([, a], [, b]) => b.times - a.times).map(([key, { sum, times, single }]) => ({ text: single ? key.replace("#", String(Math.round(sum * 100) / 100)) : key, times }));
    },
    // Immer der Grundname: Das Spiel sucht den Ort im Baum. Gewähltes Attribut und Klassen-Variante kennt es dort nicht.
    names: () => new Map(spec.nodes.filter((id) => index.has(id)).map((id) => [id, data.nodes[index.get(id)][KEY]]).filter(([, key]) => key)),
  };
}
