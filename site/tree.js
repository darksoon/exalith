// Der Passivbaum auf einer Zeichenfläche: ziehen, zoomen, Punkte ansehen.
import { el, german, line, name } from "./words.js";

const [ID, X, Y, KIND, TEXT, ASCENDANCY] = [0, 1, 2, 3, 4, 5];
const SIZE = [30, 52, 78, 52, 0, 0, 26];
const say = german
  ? { in: "Näher", out: "Weiter weg", fit: "Ganzer Build", big: "Groß", small: "Kleiner", label: "Passivbaum. Mit Pfeiltasten verschieben, mit Plus und Minus zoomen. Alle Punkte stehen als Liste darunter.", set1: "Nur Waffensatz 1", set2: "Nur Waffensatz 2", attributes: ["Stärke", "Geschick", "Intelligenz"], jewel: "Juwel" }
  : { in: "Closer", out: "Further out", fit: "Whole build", big: "Large", small: "Smaller", label: "Passive tree. Move with the arrow keys, zoom with plus and minus. All points are listed below.", set1: "Weapon set 1 only", set2: "Weapon set 2 only", attributes: ["Strength", "Dexterity", "Intelligence"], jewel: "Jewel" };

export function createTree(host, data) {
  const canvas = el("canvas", { tabindex: "0", role: "img", "aria-label": say.label });
  const tip = el("div", { class: "tip", hidden: true });
  const big = el("button", { type: "button", onclick: () => enlarge() }, say.big);
  const tools = el("div", { class: "tools" },
    el("button", { type: "button", "aria-label": say.in, title: say.in, onclick: () => zoom(1.4) }, "+"),
    el("button", { type: "button", "aria-label": say.out, title: say.out, onclick: () => zoom(1 / 1.4) }, "−"),
    el("button", { type: "button", onclick: () => fit() }, say.fit), big);
  const legend = el("p", { class: "legend", hidden: true }, el("span", { class: "one" }, say.set1), el("span", { class: "two" }, say.set2));
  host.append(canvas, tip, tools, legend);
  const ctx = canvas.getContext("2d");
  const index = new Map(data.nodes.map((node, i) => [node[ID], i]));
  // Punkte ohne Verbindung gibt es nur durch Salbung. Sie erscheinen, wenn der Build sie hat.
  const linked = new Set(data.edges.flatMap(([a, b]) => [a, b]));
  const view = { x: 0, y: 0, scale: 0.03 };
  let width = 0;
  let height = 0;
  let spec, places, paths, hovered, frame, items;

  // Die Aszendenz liegt in den Daten weit außen. Wie im Spiel kommt sie in die Mitte.
  function place(ascendancy) {
    const own = ascendancy ? data.nodes.filter((node) => node[ASCENDANCY] === ascendancy) : [];
    const xs = own.map((node) => node[X]);
    const ys = own.map((node) => node[Y]);
    const mid = [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2];
    const reach = Math.max(1, ...own.map((node) => Math.hypot(node[X] - mid[0], node[Y] - mid[1])));
    const shrink = Math.min(1, 1180 / reach);
    const move = (x, y) => [(x - mid[0]) * shrink, (y - mid[1]) * shrink];
    return {
      shrink, move,
      at: data.nodes.map((node) => (!node[ASCENDANCY] ? [node[X], node[Y], 1] : node[ASCENDANCY] === ascendancy ? [...move(node[X], node[Y]), shrink] : null)),
    };
  }

  function prepare() {
    const taken = new Set(spec.nodes.map((id) => index.get(id)).filter((i) => i !== undefined));
    const sets = spec.sets.map((ids) => new Set(ids.map((id) => index.get(id))));
    const color = (i) => (sets[0].has(i) && !sets[1].has(i) ? 1 : sets[1].has(i) && !sets[0].has(i) ? 2 : 0);
    const make = () => new Path2D();
    paths = { quiet: make(), edges: [make(), make(), make()], nodes: make(), taken: [make(), make(), make()], ring: make(), color, set: taken };
    for (const [a, b, cx, cy] of data.edges) {
      const from = places.at[a];
      const to = places.at[b];
      if (!from || !to || Boolean(data.nodes[a][ASCENDANCY]) !== Boolean(data.nodes[b][ASCENDANCY])) continue;
      const start = (i) => data.nodes[i][KIND] === 4 || data.nodes[i][KIND] === 5;
      const active = (taken.has(a) || start(a)) && (taken.has(b) || start(b)) && (taken.has(a) || taken.has(b));
      const path = active ? paths.edges[color(a) || color(b)] : paths.quiet;
      path.moveTo(from[0], from[1]);
      if (cx === undefined) path.lineTo(to[0], to[1]);
      else {
        const [x, y] = data.nodes[a][ASCENDANCY] ? places.move(cx, cy) : [cx, cy];
        const one = Math.atan2(from[1] - y, from[0] - x);
        const two = Math.atan2(to[1] - y, to[0] - x);
        const turn = ((two - one) % (2 * Math.PI) + 3 * Math.PI) % (2 * Math.PI) - Math.PI;
        path.arc(x, y, Math.hypot(from[0] - x, from[1] - y), one, one + turn, turn < 0);
      }
    }
    places.at.forEach((at, i) => {
      const size = at && SIZE[data.nodes[i][KIND]] * at[2];
      if (!size || (!linked.has(i) && !taken.has(i))) return;
      const path = taken.has(i) ? paths.taken[color(i)] : paths.nodes;
      path.moveTo(at[0] + size, at[1]);
      path.arc(at[0], at[1], size, 0, 7);
      if (data.nodes[i][KIND] === 1 || data.nodes[i][KIND] === 2) {
        paths.ring.moveTo(at[0] + size + 16, at[1]);
        paths.ring.arc(at[0], at[1], size + 16, 0, 7);
      }
    });
    legend.hidden = !paths.set.size || ![...taken].some(color);
    return taken.size;
  }

  const COLORS = ["#f58a3a", "#62b6e8", "#8fd06f"];
  function draw() {
    frame = undefined;
    const dpr = Math.min(devicePixelRatio || 1, 2);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.setTransform(dpr * view.scale, 0, 0, dpr * view.scale, dpr * (width / 2 - view.x * view.scale), dpr * (height / 2 - view.y * view.scale));
    const px = 1 / view.scale;
    const glow = ctx.createRadialGradient(0, 0, 0, 0, 0, 1900);
    glow.addColorStop(0, "#f58a3a30");
    glow.addColorStop(1, "#f58a3a00");
    ctx.fillStyle = glow;
    ctx.fillRect(-1900, -1900, 3800, 3800);
    ctx.lineWidth = Math.max(9, 0.8 * px);
    ctx.strokeStyle = "#49362a";
    ctx.stroke(paths.quiet);
    ctx.fillStyle = "#6e5646";
    ctx.fill(paths.nodes);
    ctx.lineWidth = Math.max(5, 0.6 * px);
    ctx.strokeStyle = "#5c4637";
    ctx.stroke(paths.ring);
    paths.edges.forEach((path, i) => {
      ctx.strokeStyle = `${COLORS[i]}38`;
      ctx.lineWidth = Math.max(70, 7 * px);
      ctx.stroke(path);
      ctx.strokeStyle = COLORS[i];
      ctx.lineWidth = Math.max(18, 2 * px);
      ctx.stroke(path);
    });
    paths.taken.forEach((path, i) => {
      ctx.fillStyle = COLORS[i];
      ctx.fill(path);
      ctx.strokeStyle = "#fff0dd";
      ctx.lineWidth = Math.max(6, 0.8 * px);
      ctx.stroke(path);
    });
    if (hovered !== undefined) {
      const at = places.at[hovered];
      ctx.beginPath();
      ctx.arc(at[0], at[1], SIZE[data.nodes[hovered][KIND]] * at[2] + 5 * px, 0, 7);
      ctx.strokeStyle = "#fff0dd";
      ctx.lineWidth = 2 * px;
      ctx.stroke();
    }
  }
  const redraw = () => (frame ??= requestAnimationFrame(draw));

  function fit() {
    const own = [...paths.set].map((i) => places.at[i]).filter(Boolean);
    const xs = [0, ...own.map((at) => at[0])];
    const ys = [0, ...own.map((at) => at[1])];
    const [left, right, top, bottom] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    view.x = (left + right) / 2;
    view.y = (top + bottom) / 2;
    view.scale = limit(Math.min((width - 70) / (right - left + 900), (height - 90) / (bottom - top + 900)));
    redraw();
  }
  const limit = (scale) => Math.min(0.6, Math.max(0.008, scale));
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

  function describe(i) {
    const node = data.nodes[i];
    const [title, ...stats] = data.texts[node[TEXT]];
    const attribute = spec.attributes.findIndex((ids) => ids.includes(node[ID]));
    const jewel = spec.jewels.find(([id]) => id === node[ID]);
    const lines = attribute >= 0 ? [`+5 ${say.attributes[attribute]}`] : jewel ? [`${say.jewel}: ${items[jewel[1]]?.name ?? ""}`, ...(items[jewel[1]]?.mods ?? []).map(line)] : stats.map(line);
    return { title: name(title), lines, kind: node[KIND] };
  }

  function point(x, y) {
    const wx = (x - width / 2) / view.scale + view.x;
    const wy = (y - height / 2) / view.scale + view.y;
    let best;
    let near = 12 / view.scale;
    places.at.forEach((at, i) => {
      const size = at && SIZE[data.nodes[i][KIND]];
      if (!size || (!linked.has(i) && !paths.set.has(i))) return;
      const far = Math.hypot(at[0] - wx, at[1] - wy) - size * at[2];
      if (far < near) [near, best] = [far, i];
    });
    if (best !== hovered) {
      hovered = best;
      redraw();
    }
    tip.hidden = best === undefined;
    if (best === undefined) return;
    const { title, lines } = describe(best);
    tip.replaceChildren(el("b", {}, title), ...lines.map((text) => el("span", {}, text)));
    tip.style.left = `${Math.max(8, Math.min(width - tip.offsetWidth - 8, x + 16))}px`;
    tip.style.top = `${y + 20 + tip.offsetHeight > height ? Math.max(8, y - tip.offsetHeight - 14) : y + 20}px`;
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
    if (pointers.delete(event.pointerId) && moved < 6 && event.type === "pointerup") point(...at(event));
  };
  canvas.addEventListener("pointerup", release);
  canvas.addEventListener("pointercancel", release);
  canvas.addEventListener("pointerleave", () => {
    hovered = undefined;
    tip.hidden = true;
    redraw();
  });
  // Das Mausrad scrollt die Seite, bis jemand in den Baum geklickt hat.
  canvas.addEventListener("wheel", (event) => {
    if (document.activeElement !== canvas && !event.ctrlKey) return;
    event.preventDefault();
    zoom(Math.exp(-Math.max(-120, Math.min(120, event.deltaY)) / 400), ...at(event));
  }, { passive: false });
  canvas.addEventListener("keydown", (event) => {
    const step = 60 / view.scale;
    const act = {
      ArrowLeft: () => (view.x -= step), ArrowRight: () => (view.x += step), ArrowUp: () => (view.y -= step), ArrowDown: () => (view.y += step),
      "+": () => zoom(1.4), "-": () => zoom(1 / 1.4), 0: fit,
    }[event.key];
    if (!act) return;
    event.preventDefault();
    act();
    redraw();
  });
  addEventListener("keydown", (event) => event.key === "Escape" && host.classList.contains("full") && enlarge(false));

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
    show(next, allItems) {
      spec = next;
      items = allItems;
      hovered = undefined;
      places = place(1 + data.ascendancies.indexOf(data.classes[spec.ascendancy]));
      const count = prepare();
      if (width) fit();
      return count;
    },
    // Alle wichtigen Punkte in Worten, für Tastatur, Vorleser und zum Nachlesen.
    points: () => [...paths.set].map(describe).filter(({ kind }) => kind === 1 || kind === 2).sort((a, b) => b.kind - a.kind || a.title.localeCompare(b.title)),
    names: () => new Map(spec.nodes.map((id) => [id, data.nodes[index.get(id)]?.[6]]).filter(([, text]) => text)),
  };
}
