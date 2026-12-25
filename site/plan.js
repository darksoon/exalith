// Regeln des Planers: Punkte setzen, kürzester Weg, Waffensätze, Teilen-Link. Ohne Oberfläche, damit es sich prüfen lässt.
const [ID, KIND, ASCENDANCY, LOOK, NEEDS] = [0, 3, 5, 8, 9];
const [START, ASCENDANCY_START, ATTRIBUTE, MASTERY] = [4, 5, 6, 7];
// 99 Stufen und 24 Belohnungen aus der Kampagne, wie in Path of Building.
export const LIMITS = { points: 123, set: 24, ascendancy: 8 };
export const CLASS_NUMBERS = { Witch: 1, Ranger: 2, Duelist: 3, Shadow: 4, Warrior: 6, Sorceress: 7, Huntress: 8, Mercenary: 9, Monk: 10, Druid: 11 };
const CLASSES = Object.keys(CLASS_NUMBERS);

export class Plan {
  constructor(data) {
    this.data = data;
    this.index = new Map(data.nodes.map((node, i) => [node[ID], i]));
    this.free = new Set(data.free);
    this.near = data.nodes.map(() => []);
    for (const [a, b] of data.edges) {
      this.near[a].push(b);
      this.near[b].push(a);
    }
    this.clear("Witch", "");
  }

  clear(className, ascendancy = "") {
    this.className = Object.hasOwn(CLASS_NUMBERS, className) ? className : "Witch";
    const person = this.data.ascendancies.findIndex((one) => one.id === ascendancy && one.c === this.className);
    this.ascendancy = person < 0 ? "" : ascendancy;
    const base = person < 0 ? "" : this.data.ascendancies[person].base;
    this.home = base ? 1 + this.data.ascendancies.findIndex((one) => one.id === base) : 0;
    this.roots = [this.data.classes[this.className].start];
    if (this.home) this.roots.push(this.data.nodes.findIndex((node) => node[KIND] === ASCENDANCY_START && node[ASCENDANCY] === this.home));
    // Punkt -> 0 gemeinsam, 1 oder 2 nur für diesen Waffensatz.
    this.taken = new Map();
    this.attributes = new Map();
    this.choices = new Map();
  }

  // Neue Aszendenz: Der normale Baum bleibt stehen.
  ascend(ascendancy) {
    const { taken, attributes, choices } = this;
    this.clear(this.className, ascendancy);
    for (const [i, set] of taken) if (!this.data.nodes[i][ASCENDANCY]) this.taken.set(i, set);
    for (const [i, value] of attributes) if (this.taken.has(i)) this.attributes.set(i, value);
    for (const [i, value] of choices) if (this.taken.has(i)) this.choices.set(i, value);
    this.settle();
  }

  // Darf dieser Punkt mit dieser Klasse überhaupt gesetzt werden?
  open(i) {
    const node = this.data.nodes[i];
    if (!node || [START, ASCENDANCY_START, MASTERY].includes(node[KIND])) return false;
    if (node[ASCENDANCY] && node[ASCENDANCY] !== this.home) return false;
    const needs = node[NEEDS] ?? 0;
    return !needs || (needs > 0 && this.taken.has(this.index.get(needs)));
  }

  // Kürzester Weg vom gesetzten Baum bis `target`, als Liste neuer Punkte. null: kein Weg.
  path(target, set = 0) {
    if (!this.open(target) || this.taken.has(target)) return null;
    if (this.data.nodes[target][ASCENDANCY]) set = 0;
    const from = new Map(this.roots.map((i) => [i, -1]));
    for (const [i, own] of this.taken) if (own === 0 || own === set) from.set(i, -1);
    let edge = [...from.keys()];
    while (edge.length) {
      const next = [];
      for (const at of edge) {
        for (const i of this.near[at]) {
          if (from.has(i) || !this.open(i) || (set && this.taken.has(i))) continue;
          from.set(i, at);
          if (i === target) {
            const way = [];
            for (let step = i; step >= 0 && from.get(step) >= 0; step = from.get(step)) way.unshift(step);
            return way;
          }
          next.push(i);
        }
      }
      edge = next;
    }
    return null;
  }

  // Was der Weg kostet. Manche Knoten schenkt das Spiel dazu.
  cost(way) {
    return way.filter((i) => !this.free.has(this.data.nodes[i][ID])).length;
  }

  // Setzt nur, was eine Figur auch bezahlen kann. Sagt sonst, woran es fehlt: "way", "points", "sets" oder "ascendancy".
  add(target, set = 0, attribute = 0) {
    const way = this.path(target, set);
    return way ? this.attempt(() => this.place(way, set, attribute)) : "way";
  }

  // Macht die Änderung rückgängig, wenn danach mehr Punkte fehlen als vorher.
  attempt(change) {
    const kept = [this.taken, this.attributes, this.choices].map((one) => new Map(one));
    const before = this.count().over;
    change();
    const after = this.count().over;
    const short = ["ascendancy", "sets", "points"].find((key) => after[key] > before[key]);
    if (short) [this.taken, this.attributes, this.choices] = kept;
    return short ?? "";
  }

  // Dasselbe, ohne etwas zu ändern.
  check(target, set = 0) {
    const kept = [this.taken, this.attributes, this.choices].map((one) => new Map(one));
    const short = this.add(target, set);
    [this.taken, this.attributes, this.choices] = kept;
    return short;
  }

  place(way, set, attribute) {
    for (const i of way) {
      const node = this.data.nodes[i];
      // Von diesen Punkten geht immer nur einer.
      for (const other of this.rivals(i)) this.taken.delete(other);
      this.taken.set(i, node[ASCENDANCY] ? 0 : set);
      if (node[KIND] === ATTRIBUTE) this.attributes.set(i, attribute);
    }
    this.settle();
  }

  rivals(i) {
    const { nodes } = this.data;
    if (nodes[i][LOOK] !== 2) return [];
    const parent = this.near[i].find((p) => nodes[p][LOOK] === 2 && this.near[p].filter((n) => nodes[n][LOOK] === 2).length > 1);
    return parent === undefined ? [] : this.near[parent].filter((n) => n !== i && nodes[n][LOOK] === 2 && this.taken.has(n));
  }

  reach() {
    const all = new Set();
    for (const set of [1, 2]) {
      const seen = new Set(this.roots);
      const open = [...this.roots];
      while (open.length) {
        for (const i of this.near[open.pop()]) {
          const own = this.taken.get(i);
          if (seen.has(i) || own === undefined || (own && own !== set)) continue;
          seen.add(i);
          open.push(i);
        }
      }
      for (const i of seen) all.add(i);
    }
    return all;
  }

  // Nimmt den Punkt weg und alles, was nur über ihn verbunden war. Was schon vorher frei stand, etwa durch ein Juwel, bleibt.
  // Schenkt der Punkt selbst welche, müssen die zuerst frei sein.
  remove(target) {
    return this.attempt(() => this.drop(target));
  }

  drop(target) {
    const before = this.reach();
    this.taken.delete(target);
    for (;;) {
      const now = this.reach();
      const lost = [...this.taken.keys()].filter((i) => (before.has(i) && !now.has(i)) || !this.open(i));
      if (!lost.length) break;
      for (const i of lost) this.taken.delete(i);
    }
    this.settle();
  }

  settle() {
    for (const i of this.attributes.keys()) if (!this.taken.has(i)) this.attributes.delete(i);
    for (const i of this.choices.keys()) if (!this.taken.has(i)) this.choices.delete(i);
  }

  variants(i) {
    return this.data.variants[this.data.nodes[i][ID]] ?? [];
  }

  count() {
    const sum = { points: 0, sets: [0, 0], ascendancy: 0, limit: LIMITS.points, setLimit: LIMITS.set };
    for (const [i, set] of this.taken) {
      const node = this.data.nodes[i];
      sum.limit += this.data.extra?.[node[ID]] ?? 0;
      sum.setLimit += this.data.extraSet?.[node[ID]] ?? 0;
      if (this.free.has(node[ID])) continue;
      if (node[ASCENDANCY]) sum.ascendancy += 1;
      else if (set) sum.sets[set - 1] += 1;
      else sum.points += 1;
    }
    sum.points += Math.max(...sum.sets);
    sum.over = { points: Math.max(0, sum.points - sum.limit), sets: Math.max(0, Math.max(...sum.sets) - sum.setLimit), ascendancy: Math.max(0, sum.ascendancy - LIMITS.ascendancy) };
    return sum;
  }

  // Dieselbe Form wie im gespeicherten Build.
  spec() {
    const { nodes } = this.data;
    const ids = (keep) => [...this.taken].filter(keep).map(([i]) => nodes[i][ID]).sort((a, b) => a - b);
    return {
      ascendancy: this.ascendancy, nodes: ids(() => true), sets: [ids(([, set]) => set === 1), ids(([, set]) => set === 2)],
      attributes: [0, 1, 2].map((one) => ids(([i]) => this.attributes.get(i) === one)), choices: [...this.choices].map(([i, effect]) => [nodes[i][ID], effect]), jewels: [],
    };
  }

  load({ className, spec }) {
    this.clear(className, spec.ascendancy);
    for (const id of spec.nodes) {
      const i = this.index.get(id);
      const node = this.data.nodes[i];
      if (!node || [START, ASCENDANCY_START, MASTERY].includes(node[KIND]) || (node[ASCENDANCY] && node[ASCENDANCY] !== this.home)) continue;
      const [one, two] = spec.sets.map((set) => set.includes(id));
      this.taken.set(i, one === two ? 0 : one ? 1 : 2);
    }
    for (const i of [...this.taken.keys()]) if (!this.open(i)) this.taken.delete(i);
    spec.attributes.forEach((ids, one) => ids.forEach((id) => this.attributes.set(this.index.get(id), one)));
    for (const [i] of this.taken) if (this.data.nodes[i][KIND] === ATTRIBUTE && !this.attributes.has(i)) this.attributes.set(i, 0);
    for (const [id, effect] of spec.choices ?? []) if (this.data.variants[id]?.includes(effect)) this.choices.set(this.index.get(id), effect);
    this.settle();
  }
}

// ---- Teilen-Link: Klasse, Aszendenz und Punkte als kurze Bytefolge. Steht hinter #, kommt also nie auf den Server. ----
const LONGEST = 6000;
export function encode({ className, spec }) {
  const out = [1, CLASSES.indexOf(className)];
  const put = (n) => {
    for (; n > 127; n = Math.floor(n / 128)) out.push((n % 128) | 128);
    out.push(n);
  };
  const list = (ids) => {
    put(ids.length);
    let last = 0;
    for (const id of [...ids].sort((a, b) => a - b)) {
      put(id - last);
      last = id;
    }
  };
  const letters = [...new TextEncoder().encode(spec.ascendancy ?? "")].slice(0, 20);
  put(letters.length);
  out.push(...letters);
  const [one, two] = spec.sets;
  const both = new Set(one.filter((id) => two.includes(id)));
  list(spec.nodes.filter((id) => both.has(id) || (!one.includes(id) && !two.includes(id))));
  list(one.filter((id) => !both.has(id)));
  list(two.filter((id) => !both.has(id)));
  spec.attributes.forEach(list);
  put(spec.choices?.length ?? 0);
  for (const [id, effect] of spec.choices ?? []) {
    put(id);
    put(effect);
  }
  return btoa(String.fromCharCode(...out)).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

// null, wenn der Link kaputt ist.
export function decode(text) {
  if (!/^[\w-]+$/.test(text) || text.length > LONGEST) return null;
  let bytes;
  try {
    bytes = Uint8Array.from(atob(text.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
  let at = 1;
  const get = () => {
    let n = 0;
    for (let step = 1; step < 2 ** 28; step *= 128) {
      if (at >= bytes.length) throw new RangeError();
      const byte = bytes[at++];
      n += (byte & 127) * step;
      if (byte < 128) return n;
    }
    throw new RangeError();
  };
  const list = () => {
    const size = get();
    if (size > 1000) throw new RangeError();
    let last = 0;
    return Array.from({ length: size }, () => (last += get()));
  };
  try {
    const className = CLASSES[get()];
    if (bytes[0] !== 1 || !className) return null;
    const ascendancy = String.fromCharCode(...bytes.subarray(at + 1, (at += 1 + Math.min(20, bytes[at]))));
    if (!/^\w*$/.test(ascendancy)) return null;
    const [base, one, two] = [list(), list(), list()];
    const attributes = [list(), list(), list()];
    const size = get();
    if (size > 40) return null;
    const choices = Array.from({ length: size }, () => [get(), get()]);
    return { className, spec: { ascendancy, nodes: [...base, ...one, ...two], sets: [one, two], attributes, choices, jewels: [] } };
  } catch {
    return null;
  }
}

// Path-of-Building-Code. Alle Werte sind Zahlen oder feste Namen, es gibt nichts zu maskieren.
export async function pobCode({ className, spec }, level, ascended = "None") {
  const overrides = `<Overrides>${(spec.choices ?? []).map(([id, effect]) => `<VariantOverride nodeId="${Number(id)}" effectId="${Number(effect)}"/>`).join("")}<AttributeOverride strNodes="${spec.attributes[0]}" dexNodes="${spec.attributes[1]}" intNodes="${spec.attributes[2]}"/></Overrides>`;
  const xml = `<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2><Build level="${Number(level)}" targetVersion="0_1" className="${className}" ascendClassName="${ascended}" mainSocketGroup="1" viewMode="TREE"/><Skills activeSkillSet="1"><SkillSet id="1"/></Skills><Items activeItemSet="1"><ItemSet id="1"/></Items><Tree activeSpec="1"><Spec title="Exalith" treeVersion="1_0" classInternalId="${CLASS_NUMBERS[className]}" ascendancyInternalId="${spec.ascendancy}" nodes="${spec.nodes}"><WeaponSet1 nodes="${spec.sets[0]}"/><WeaponSet2 nodes="${spec.sets[1]}"/>${overrides}</Spec></Tree></PathOfBuilding2>`;
  const packed = new Uint8Array(await new Response(new Blob([xml]).stream().pipeThrough(new CompressionStream("deflate"))).arrayBuffer());
  let text = "";
  for (const byte of packed) text += String.fromCharCode(byte);
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_");
}
