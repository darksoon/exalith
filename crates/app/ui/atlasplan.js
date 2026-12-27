// Reihenfolge der Atlas-Punkte: immer auf dem kürzesten Weg zum nächsten Ziel, am Ende der Rest.
export const [SMALL, NOTABLE, CHOICE, ROOT, FREE] = [0, 1, 2, 3, 4];

// Unsere Reihenfolge je Baum, als Kennungen der Punkte. Fehlt im Spiel einmal einer, fällt er einfach weg.
export const GOALS = [
  { id: "maps", tree: "Main", stops: [43159, 23851, 59620, 46509, 26077, 1621, 64838, 21512, 58273, 33009, 33910, 23554] },
  { id: "bosses", tree: "Main", stops: [26077, 47355, 54341, 1621, 21512, 16758, 53343, 32649, 13897, 58273, 56668, 23554] },
  { id: "chests", tree: "Main", stops: [9153, 58856, 8652, 23851, 59620, 10745, 53033, 63810, 46509, 64838, 35292, 26988, 40290, 50672] },
  { id: "breach", tree: "Breach", stops: [4871, 53394, 63540, 63809, 57514, 21252, 29245, 48183, 16962] },
  { id: "ritual", tree: "Ritual", stops: [62548, 50899, 15208, 41045, 57558, 62860, 50796, 64959] },
  { id: "delirium", tree: "Delirium", stops: [58666, 55418, 2311, 25235, 39508, 41113, 55251, 25571] },
  { id: "abyss", tree: "Abyss", stops: [6847, 53609, 46056, 43434, 41515, 35469, 25524, 64878] },
  { id: "expedition", tree: "Expedition", stops: [52933, 12090, 2098, 16035, 182, 11295] },
  { id: "incursion", tree: "Incursion", stops: [50623, 63159, 62606, 14731, 40651, 56804, 9471, 13222] },
];

export class Atlas {
  constructor({ nodes, edges }) {
    this.nodes = nodes;
    this.edges = edges;
    this.near = nodes.map(() => []);
    for (const [a, b] of edges) {
      this.near[a].push(b);
      this.near[b].push(a);
    }
    this.root = nodes.findIndex((node) => node[3] === ROOT);
    this.index = new Map(nodes.map((node, i) => [node[0], i]));
    this.total = nodes.filter((node) => node[3] < ROOT).length;
  }

  // Kostet einen Punkt. Der Anfang und die geschenkten Punkte tun das nicht.
  costs(i) {
    return this.nodes[i][3] < ROOT;
  }

  // Der kürzeste Weg von allem, was man hat, zu `goal`. Leer, wenn man es schon hat.
  path(goal, have) {
    if (goal === this.root || have.has(goal)) return [];
    const from = new Map([[this.root, -1], ...[...have].map((i) => [i, -1])]);
    const queue = [...from.keys()];
    for (const at of queue) {
      for (const next of this.near[at]) {
        if (from.has(next)) continue;
        from.set(next, at);
        if (next === goal) {
          const way = [];
          for (let i = goal; from.get(i) !== -1; i = from.get(i)) way.unshift(i);
          return way;
        }
        queue.push(next);
      }
    }
    return [];
  }

  // Nimmt einen Punkt weg und alles, was danach nicht mehr mit dem Anfang verbunden ist.
  without(gone, have) {
    const kept = new Set();
    const queue = [this.root];
    for (const at of queue) {
      for (const next of this.near[at]) {
        if (next === gone || kept.has(next) || !have.has(next)) continue;
        kept.add(next);
        queue.push(next);
      }
    }
    return kept;
  }

  // Schritte bis zum vollen Baum: jeder führt zu einem Punkt, der mehr kann als ein kleiner.
  steps(stops, have = new Set()) {
    const own = new Set(have);
    const steps = [];
    const go = (goal, advised) => {
      const way = this.path(goal, own);
      if (!way.length) return;
      for (const i of way) own.add(i);
      steps.push({ goal, way, advised });
    };
    for (const stop of stops) if (this.index.has(stop)) go(this.index.get(stop), true);
    for (;;) {
      const open = this.nodes.flatMap((node, i) => ((node[3] === NOTABLE || node[3] === CHOICE) && !own.has(i) ? [[this.path(i, own).length, i]] : [])).filter(([far]) => far);
      if (!open.length) break;
      go(open.sort((a, b) => a[0] - b[0] || a[1] - b[1])[0][1], false);
    }
    this.nodes.forEach((node, i) => node[3] === SMALL && go(i, false));
    return steps;
  }
}
