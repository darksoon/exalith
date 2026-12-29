// Ein Verlauf als Linie, für die Kiste und die Preise. Lücken bleiben als gerade Strecke stehen, die Punkte sind echte Messungen.
import { el } from "./words.js";

const SVG = "http://www.w3.org/2000/svg";
export function svg(tag, attrs, ...kids) {
  const node = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, value);
  node.append(...kids);
  return node;
}

// Runde Striche: 1, 2 oder 5 mal eine Zehnerpotenz, höchstens `most` Abstände.
export function scale(low, high, most = 4) {
  const span = high - low || Math.abs(high) || 1;
  const unit = 10 ** Math.floor(Math.log10(span / most));
  let step;
  let from;
  let to;
  for (const n of [1, 2, 5, 10, 20]) {
    step = n * unit;
    from = Math.floor(low / step + 1e-9);
    to = Math.max(from + 1, Math.ceil(high / step - 1e-9));
    if (to - from <= most) break;
  }
  return Array.from({ length: to - from + 1 }, (_, i) => Number(((from + i) * step).toPrecision(12)));
}

// points: [[x, Wert], …] aufsteigend. unit: so viele x sind ein Tag. zero: Achse ab null, dann mit Fläche.
export function lineChart(box, points, { zero = false, unit, axis, value, label, when, extra = () => null, summary, height = 240 }) {
  const values = points.map(([, v]) => v);
  const marks = scale(zero ? 0 : Math.min(...values), Math.max(...values));
  const texts = marks.map(axis);
  const [W, H, right, top, bottom] = [Math.max(280, box.clientWidth), height, 16, 14, 28];
  const left = Math.max(44, Math.max(...texts.map((text) => text.length)) * 8 + 14);
  const [first, last] = [points[0][0], points.at(-1)[0]];
  const x = (d) => left + ((d - first) / (last - first)) * (W - left - right);
  const y = (v) => H - bottom - ((v - marks[0]) / (marks.at(-1) - marks[0])) * (H - top - bottom);
  const grid = marks.flatMap((mark, i) => {
    const text = svg("text", { x: left - 9, y: y(mark) + 5, "text-anchor": "end" });
    text.textContent = texts[i];
    return [svg("line", { class: "grid", x1: left, x2: W - right, y1: y(mark), y2: y(mark) }), text];
  });
  // Vom jüngsten Tag zurück, in gleichen Schritten.
  const step = Math.max(1, Math.ceil((last - first) / unit / (W < 500 ? 3 : 6))) * unit;
  for (let at = last; at >= first; at -= step) {
    const near = x(at) - left;
    const text = svg("text", { x: x(at), y: H - 6, "text-anchor": at === last ? "end" : near < 24 ? "start" : "middle" });
    text.textContent = label(at);
    grid.push(text);
  }
  const path = points.map(([d, v], i) => `${i ? "L" : "M"}${x(d).toFixed(1)} ${y(v).toFixed(1)}`).join("");
  const cross = svg("line", { class: "cross", y1: top, y2: H - bottom, x1: 0, x2: 0 });
  const dot = svg("circle", { class: "dot", r: 5 });
  const tip = el("div", { class: "tip", hidden: true });
  const picture = svg("svg", { viewBox: `0 0 ${W} ${H}`, width: W, height: H, role: "img", tabindex: 0, "aria-label": summary },
    ...grid, ...(zero ? [svg("path", { class: "area", d: `${path}L${x(last)} ${y(0)}L${x(first)} ${y(0)}Z` })] : []), svg("path", { class: "line", d: path }), cross, dot);
  let at = points.length - 1;
  const point = (i, active) => {
    at = i;
    const [d, v] = points[i];
    for (const end of ["x1", "x2"]) cross.setAttribute(end, x(d));
    dot.setAttribute("cx", x(d));
    dot.setAttribute("cy", y(v));
    cross.classList.toggle("on", active);
    tip.hidden = !active;
    if (!active) return;
    const more = extra(points[i]);
    tip.replaceChildren(el("b", {}, value(v)), el("span", {}, when(d)), ...(more ? [el("span", {}, more)] : []));
    tip.style.left = `${Math.max(0, Math.min(W - tip.offsetWidth, x(d) - tip.offsetWidth / 2))}px`;
    // Über dem Punkt, sonst darunter: der Punkt selbst bleibt immer zu sehen.
    const above = y(v) - tip.offsetHeight - 14;
    tip.style.top = `${above >= 0 ? above : y(v) + 14}px`;
  };
  const rest = () => point(points.length - 1, false);
  picture.addEventListener("pointermove", (event) => {
    const mouse = event.clientX - picture.getBoundingClientRect().left;
    point(points.reduce((best, [d], i) => (Math.abs(x(d) - mouse) < Math.abs(x(points[best][0]) - mouse) ? i : best), 0), true);
  });
  picture.addEventListener("pointerleave", rest);
  picture.addEventListener("blur", rest);
  picture.addEventListener("keydown", (event) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    point(Math.max(0, Math.min(points.length - 1, at + by)), true);
  });
  box.replaceChildren(picture, tip);
  rest();
}
