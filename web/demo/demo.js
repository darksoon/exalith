// Vertritt den Rust-Kern: dieselben Befehle, aber die Antworten sind aufgezeichnet (crates/app/src/demo.rs).
(() => {
  const listeners = {};
  const emit = (name, payload) => (listeners[name] ?? []).forEach((run) => run({ payload }));
  const wait = (ms) => new Promise((done) => setTimeout(done, ms));
  const recorded = {};
  const load = (lang) => (recorded[lang] ??= fetch(`/demo/${lang}.json`).then((answer) => answer.json()));
  let settings = { lang: new URLSearchParams(location.search).get("l") === "en" ? "en" : "de", find_updates: true };
  const data = () => load(settings.lang);
  const say = (de, en) => (settings.lang === "de" ? de : en);
  let run = 0;
  const shop = { found: [], searching: null, done: false, problem: null };
  const shown = () => ({ ...shop, found: [...shop.found].sort((a, b) => b.value - a.value).slice(0, 3), budget: settings.budget_exalted ? `${settings.budget_exalted} Exalted` : `${settings.budget_divine ?? 1} Divine` });
  // Aufgezeichnet sind Preise in Divine, dafür reicht ein fester Kurs.
  const most = () => (settings.budget_exalted ? settings.budget_exalted / 366 : settings.budget_divine);

  async function overview() {
    const { overview: made } = await data();
    settings = { keep_key: "F7", read_tab: true, filter_least: 2, filter_gear: "few", filter_salvage: false, filter_small: false, filter_always: [], filter_never: [], filter_sound: "6", filter_volume: 100, filter_fresh: true, ...made.settings, ...settings };
    return { ...made, settings, hotkey_error: null, advisor_key_error: null, keep_key_error: null, build_error: null };
  }
  const has = (text, typed) => typed.toLowerCase().split(/\s+/).every((word) => text.toLowerCase().includes(word));
  // Gesucht wird wie in der App in beiden Sprachen.
  async function suggest(typed, get) {
    const [here, de, en] = await Promise.all([data(), load("de"), load("en")]);
    const out = new Map();
    here.finds.forEach((find, i) => {
      const one = get(find);
      if (one && (has(get(de.finds[i]).label, typed) || has(get(en.finds[i]).label, typed))) out.set(one.label, one);
    });
    return [...out.values()];
  }
  async function start() {
    const mine = ++run;
    const { [`plan-${settings.goal}`]: plan } = await data();
    const slots = new Set();
    Object.assign(shop, { found: [], searching: "", done: false });
    for (const [i, slot] of plan.slots.entries()) {
      if (mine !== run) return;
      emit("plan", { step: "searching", slot, index: i + 1, total: plan.slots.length });
      shop.searching = slot;
      emit("advisor");
      await wait(260);
      for (const suggestion of plan.found.filter((one) => one.slot === slot && one.divine <= most())) {
        if (mine !== run) return;
        slots.add(slot);
        shop.found.push(suggestion);
        emit("plan", { step: "found", suggestion });
      }
    }
    if (mine !== run) return;
    Object.assign(shop, { searching: null, done: true });
    emit("advisor");
    emit("plan", { step: "done", problem: null, empty: plan.slots.filter((slot) => !slots.has(slot)) });
  }
  async function find({ find: wanted }) {
    const { finds } = await data();
    const [stat] = wanted.stats;
    const hit = finds.find((one) => (one.item ? one.item.entry.base === wanted.item?.base : one.category === wanted.category) && (!wanted.stats.length || (wanted.stats.length === 1 && stat.id === one.stat.id)));
    await wait(700);
    if (!hit) throw say("In der Probe sind nur ein paar Suchen aufgezeichnet: Rubinring, Amulett, Stiefel oder Stab.", "Only a few searches are recorded for this demo: ruby ring, amulet, boots or staff.");
    // Aufgezeichnet ist genau eine Suche je Item. Etwas anderes vorzugaukeln wäre falsch.
    if (!stat || stat.min !== hit.min) throw say(`Aufgezeichnet ist diese Suche mit „${hit.stat.label}“, mindestens ${hit.min}.`, `This search is recorded with “${hit.stat.label}”, at least ${hit.min}.`);
    hit.rated.forEach((one, i) => setTimeout(() => emit("rated", one), 500 + i * 180));
    return { ...hit.found, more: false };
  }
  const commands = {
    overview,
    async save_settings({ settings: next }) {
      settings = { ...next };
      emit("advisor");
      return overview();
    },
    async import_build() {
      throw say("In der Probe ist ein fester Build geladen. Deinen eigenen lädst du in der App.", "This demo comes with a fixed build. Load your own in the app.");
    },
    async compare_build() {
      throw say("Das geht in der App: Hier ist nur ein fester Build geladen.", "This works in the app: this demo only comes with one fixed build.");
    },
    // Dateien und gemerkte Items gibt es nur auf dem eigenen Rechner.
    pob_builds: async () => [],
    guide: async () => null,
    async load_guide() {
      throw say("Das geht in der App: Hier ist nur ein fester Build geladen.", "This works in the app: this demo only comes with one fixed build.");
    },
    filter_choices: async () => ({ always: [], never: [], sounds: [] }),
    suggest_filter: async () => [],
    filter_written: async () => null,
    async make_filter() {
      throw say("Den Filter schreibt nur die App: Sie legt ihn direkt in dein Spiel.", "Only the app writes the filter: it puts it straight into your game.");
    },
    pause_keys: async () => {},
    stash: async () => ({ items: [], total: null, total_note: "", waiting: 0, pricing: false, problem: null, site: { connected: false, sent: null, problem: null } }),
    async keep_item() {
      throw say("Deine Kiste gibt es in der App.", "Your stash lives in the app.");
    },
    async load_offers() {
      throw say("Deine Angebote holt die App.", "The app gets your listings.");
    },
    async connect_site() {
      throw say("Verbinden geht nur in der App.", "Connecting only works in the app.");
    },
    open_site: async () => void window.open(say("/stash/", "/en/stash/")),
    suggest_items: ({ typed }) => suggest(typed, (one) => one.item),
    suggest_stats: ({ typed }) => suggest(typed, (one) => one.stat),
    find_offers: find,
    async advisor() {
      const made = await data();
      const { settings: now, build } = await overview();
      return { who: build.who, place: null, tree: null, problem: null, pending: false, advice: made[`advice-${now.goal}`], profile: made.profile, shop: shown(), sell: [] };
    },
    async check_text({ item }) {
      const { cards } = await data();
      const hit = cards.find((one) => one.text.trim() === item.trim());
      if (!hit) return emit("checked", { kind: "unknown", headline: "?", item: "", reasons: [], problems: [say("In der Probe kannst du nur die Beispiel-Items prüfen.", "In this demo you can only check the sample items.")] });
      emit("checked", hit.first);
      await wait(900);
      emit("checked", hit.last);
    },
    async price_again() {
      throw say("Neu suchen kann nur die App.", "Only the app can search again.");
    },
    // Derselbe Weg wie in der App: Stunde, Preis, Umsatz. Davon die letzten sieben Tage.
    async price_history({ good }) {
      const answer = await fetch(`/api/prices/${encodeURIComponent(good)}`);
      const all = (answer.ok ? await answer.text() : "").split(";").filter(Boolean).map((point) => point.split(",").slice(0, 2).map(Number));
      return all.filter(([hour]) => hour >= all.at(-1)[0] - 168);
    },
    async start_plan() {
      start();
    },
    async stop_plan() {
      run++;
      shop.searching = null;
      emit("advisor");
    },
    // Auf der Website gibt es nichts zu aktualisieren.
    async find_update() {
      return null;
    },
    async open_trade() {
      parent.postMessage({ demo: "trade" }, location.origin);
    },
    async open_main() {},
    async open_offer() {
      parent.postMessage({ demo: "trade" }, location.origin);
      return true;
    },
  };
  // Karte und Berater sind in der App eigene Fenster, hier eigene Rahmen.
  for (const name of ["card", "advisor"]) {
    commands[`show_${name}`] = async (size) => parent.postMessage({ demo: "show", name, ...size }, location.origin);
    commands[`hide_${name}`] = async () => parent.postMessage({ demo: "hide", name }, location.origin);
  }
  window.demo = { emit, data };
  window.__TAURI__ = {
    core: { invoke: async (name, values = {}) => commands[name](values) },
    event: { listen: async (name, handler) => void (listeners[name] ??= []).push(handler) },
  };
})();
