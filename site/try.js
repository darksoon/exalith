// Beispiele zum Durchklicken. In den Rahmen läuft die echte Oberfläche der App mit aufgezeichneten Ergebnissen.
import { pick } from "./api.js";
import { el, german } from "./words.js";

const $ = (id) => document.getElementById(id);
const stage = $("scene");
const narrow = matchMedia("(max-width: 760px)");
const lang = german ? "de" : "en";
const data = await fetch(`/demo/${lang}.json`).then((answer) => answer.json()).catch((error) => {
  stage.replaceChildren(el("p", { class: "offline", role: "alert" }, pick("Die Beispiele ließen sich nicht laden. Bitte lade die Seite neu.", "The examples could not be loaded. Please reload the page.")));
  throw error;
});
let live = 0;
let tick;

const frame = (name, label) => el("iframe", { src: `/app/${name}.html?l=${lang}`, title: label, class: `frame ${name}` });
const loaded = (node) => new Promise((done) => node.addEventListener("load", () => done(node.contentDocument), { once: true }));
const type = (input, text) => {
  input.focus();
  input.value = text;
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
};
// Wartet, bis etwas da ist, höchstens acht Sekunden.
async function until(get) {
  for (let i = 0; i < 160; i++) {
    const got = get();
    if (got) return got;
    await new Promise((done) => setTimeout(done, 50));
  }
}
const key = (code, label, run) => el("button", { type: "button", class: "key", "data-key": code, onclick: run }, el("kbd", {}, code), label);

// Karte und Berater melden ihre Größe wie in der App und werden dann eingepasst.
const windows = {};
addEventListener("message", ({ origin, data: note, source }) => {
  if (origin !== location.origin || !note?.demo) return;
  if (note.demo === "trade") return toast(pick("In der App öffnet sich hier die Handelsseite.", "In the app, this opens the trade site."));
  const node = windows[note.name];
  if (!node || node.contentWindow !== source) return;
  node.classList.toggle("shown", note.demo === "show");
  if (note.demo !== "show") return;
  node.style.width = `${note.width}px`;
  node.style.height = `${note.height}px`;
  const scale = Math.min(1, (stage.clientHeight - 32) / note.height, (stage.clientWidth - 24) / note.width);
  node.style.transform = `scale(${scale})`;
});
let gone;
function toast(text) {
  $("toast").textContent = text;
  $("toast").hidden = false;
  clearTimeout(gone);
  gone = setTimeout(() => ($("toast").hidden = true), 4000);
}

// Vier Items, möglichst mit verschiedenen Antworten.
const samples = ["wear", "careful", "sell", "leave"].flatMap((kind) => data.cards.filter((one) => one.last.kind === kind).slice(0, 1));
for (const one of data.cards) if (samples.length < 4 && !samples.includes(one)) samples.push(one);

const floor = (samples) => async () => {
  const card = frame("card", pick("Antwortkarte", "Answer card"));
  windows.card = card;
  let chosen;
  let asked = 0;
  const tip = el("div", { class: "groundtip", hidden: true });
  const choose = (i) => {
    // Auf dem Handy liegt die Karte über den Werten des Items: erst wieder Platz machen.
    if (i !== chosen && narrow.matches) {
      delete stage.dataset.checked;
      card.classList.remove("shown");
    }
    chosen = i;
    const one = samples[i];
    tip.replaceChildren(el("b", {}, one.last.item || one.base), ...(one.last.item && one.last.item !== one.base ? [el("small", {}, one.base)] : []), ...one.lines.map((line) => el("span", {}, line)));
    tip.hidden = false;
    tip.dataset.at = i;
    labels.forEach((label, k) => label.setAttribute("aria-pressed", String(k === i)));
  };
  const labels = samples.map((one, i) => el("button", { type: "button", class: `ground g${i}`, "aria-pressed": "false", onpointerenter: () => choose(i), onfocus: () => choose(i), onclick: () => choose(i) }, one.last.item || one.base));
  const check = () => {
    if (chosen === undefined) return toast(pick("Zeig zuerst auf ein Item.", "Point at an item first."));
    const mine = ++asked;
    const { demo } = card.contentWindow;
    const one = samples[chosen];
    stage.dataset.checked = "first";
    demo.emit("card", one.first);
    setTimeout(() => {
      if (mine !== asked || !card.isConnected) return;
      demo.emit("card", one.last);
      stage.dataset.checked = "last";
    }, 1300);
  };
  stage.append(...labels, tip, card, el("div", { class: "keys-row" }, key("F4", pick("Item prüfen", "Check item"), check)));
  await loaded(card);
  return { root: document, keys: { F4: check } };
};

async function advisor() {
  const node = frame("advisor", pick("Berater", "Advisor"));
  windows.advisor = node;
  const toggle = () => node.contentWindow.demo.emit("toggle");
  stage.append(node, el("div", { class: "keys-row" }, key("F6", pick("Berater öffnen und schließen", "Open and close the advisor"), toggle)));
  await loaded(node);
  return { root: document, keys: { F6: toggle } };
}

const app = (tab) => async () => {
  const node = frame("index", "Exalith");
  stage.append(node);
  const root = await loaded(node);
  // Das Fenster zeichnet sich erst, wenn seine Daten da sind.
  await until(() => root.querySelector("#version")?.textContent);
  root.getElementById(`tab-${tab}`).click();
  return { root, keys: {} };
};

const shown = (name) => () => windows[name]?.classList.contains("shown");
const ruby = data.finds[0];
const castSpeed = ruby.stat.label.split(" ").slice(pick(-1, -2)).join(" ");
async function choose(input, root, text) {
  type(input, text);
  const first = await until(() => root.querySelector(`#${input.id}-options li`));
  first?.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true }));
}
const SCENES = {
  item: {
    title: pick("Item gefunden", "Found an item"), ask: pick("Anziehen, verkaufen oder liegen lassen?", "Wear it, sell it or leave it?"), open: floor(samples), dark: true,
    steps: [
      { text: pick("Da liegt etwas am Boden. Zeig mit der Maus auf ein Item oder tipp es an.", "Something is on the ground. Point at an item or tap it."), at: ".ground", act: (node) => node.focus(), done: (root) => root.querySelector(".ground[aria-pressed=true]") },
      { text: pick("Drück F4. Mehr musst du im Spiel nicht tun.", "Press F4. That's all you do in the game."), at: ".key", done: shown("card") },
      { text: pick("Das Urteil für deinen Build kommt sofort. Der Preis folgt, sobald die Handelsseite geantwortet hat.", "The verdict for your build comes at once. The price follows as soon as the trade site has answered."), done: () => stage.dataset.checked === "last" },
    ],
    end: pick("Prüf die anderen Items. Exalith vergleicht jedes mit dem, was du trägst.", "Check the other items. Exalith compares each with what you're wearing."),
  },
  map: {
    title: pick("Karte laufen?", "Run this map?"), ask: pick("Der Wegstein und dein Build", "The waystone and your build"), open: floor(data.stones), dark: true,
    steps: [
      { text: pick("Zwei Wegsteine, beide Stufe 15. Schau dir den ersten an.", "Two waystones, both tier 15. Look at the first one."), at: ".ground", act: (node) => node.focus(), done: (root) => root.querySelector(".ground[aria-pressed=true]") },
      { text: pick("Drück F4, bevor du ihn in die Kartenmaschine legst.", "Press F4 before you put it into the map device."), at: ".key", done: shown("card") },
      { text: pick("Oben steht, was die Karte deinen Build insgesamt kostet. Darunter, welche Zeile schuld ist.", "At the top you see what the map costs your build in total. Below, which line is to blame."), done: () => stage.dataset.checked === "last" },
    ],
    end: pick("Vergleich ihn mit dem zweiten Stein. Was sich nicht in Zahlen fassen lässt, steht extra dabei.", "Compare it with the second stone. Anything that can't be put into numbers is listed separately."),
  },
  advisor: {
    title: pick("Wo hakt es?", "What's holding me back?"), ask: pick("Der Berater im Spiel", "The advisor in the game"), open: advisor, dark: true,
    steps: [
      { text: pick("Du stirbst zu oft oder machst zu wenig Schaden? Drück F6.", "Dying too often or dealing too little damage? Press F6."), at: ".key", done: shown("advisor") },
      { text: pick("Oben steht, was dir fehlt. Darunter die Schritte, die am meisten bringen, mit dem Gewinn in Zahlen.", "At the top you see what you lack. Below are the steps that help most, with their gain in numbers.") },
      { text: pick("Fahr über die Kurve: So wächst dein Schaden mit jeder Gemmenstufe.", "Move over the curve: this is how your damage grows with every gem level.") },
    ],
    end: pick("F6 schließt das Fenster wieder. Gerechnet wird mit Path of Building, auf deinem Rechner.", "F6 closes the window again. Path of Building does the maths, on your own computer."),
  },
  upgrades: {
    title: pick("Upgrade planen", "Plan an upgrade"), ask: pick("Was bringt am meisten fürs Geld?", "What gives the most for the money?"), open: app("upgrades"),
    steps: [
      { text: pick("Sag, was dir fehlt. Wähl zum Beispiel „Mehr Schaden“.", "Say what you're missing. Pick “More damage”, for example."), at: ".goals label:nth-of-type(1)", done: (root) => root.querySelector("[name=goal][value=damage]").checked },
      { text: pick("Stell ein, was ein Teil höchstens kosten darf: 2 Divine.", "Set the most a single item may cost: 2 Divine."), at: "#budget", act: (node) => type(node, "2"), done: (root) => Number(root.getElementById("budget").value) === 2 },
      { text: pick("Such Upgrades. Exalith geht jeden Platz durch.", "Search for upgrades. Exalith goes through every slot."), at: "#plan-go", done: (root) => root.querySelector(".pick, #plan-stop:not([hidden])") },
      { text: pick("Klapp die Eigenschaften eines Vorschlags auf.", "Open the modifiers of a suggestion."), at: ".pick summary", done: (root) => root.querySelector(".pick details[open]") },
    ],
    end: pick("Oben steht, was pro Divine am meisten bringt. Ändere Ziel oder Budget und such noch einmal.", "The top entry gives the most per Divine. Change goal or budget and search again."),
  },
  market: {
    title: pick("Handel durchsuchen", "Search the market"), ask: pick("Der Ring, der wirklich hilft", "The ring that really helps"), open: app("market"),
    steps: [
      { text: pick("Tipp den Anfang eines Namens, etwa „rubin“, und nimm den Vorschlag.", "Type the start of a name, such as “ruby”, and take the suggestion."), at: "#market-item", act: (node, root) => choose(node, root, pick("rubin", "ruby")), done: (root) => root.getElementById("market-item").value === ruby.item.label },
      { text: pick(`Was muss er können? Such „${castSpeed}“ und nimm den Vorschlag.`, `What must it have? Search “${castSpeed}” and take the suggestion.`), at: "#market-stat", act: (node, root) => choose(node, root, castSpeed), done: (root) => root.querySelector("#market-stats li") },
      { text: pick(`Mindestens ${ruby.min}.`, `At least ${ruby.min}.`), at: "#market-stats input", act: (node) => type(node, ruby.min), done: (root) => Number(root.querySelector("#market-stats input")?.value) === ruby.min },
      { text: pick("Such Angebote.", "Find offers."), at: "#market-go", done: (root) => root.querySelector(".offer") },
      { text: pick("Sortier nach „Gewinn für mich“ statt nach Preis.", "Sort by “Gain for me” instead of price."), at: "#market-sort", act: (node) => {
        node.value = "gain";
        node.dispatchEvent(new Event("change", { bubbles: true }));
      }, done: (root) => root.getElementById("market-sort").value === "gain" },
    ],
    end: pick("Neben jedem Angebot steht, was es deinem Build bringt. Auf der Handelsseite siehst du nur den Preis.", "Next to each offer you see what it does for your build. The trade site only shows the price."),
  },
  character: {
    title: pick("Dein Charakter", "Your character"), ask: pick("Alle Werte erklärt", "All your stats explained"), open: app("character"),
    steps: [
      { text: pick("Links: Schwachstellen und die besten Schritte. Dazu, welche Zeile auf deiner Waffe zählt.", "On the left: weak spots and the best steps, plus which line on your weapon counts.") },
      { text: pick("Rechts: Fahr über die Kurven. Du siehst, wie Schaden und Leben mit den Stufen wachsen.", "On the right: move over the curves to see how damage and life grow with levels."), at: ".curve" },
      { text: pick("Die Tabelle vergleicht heute mit dem Start auf Stufe 1.", "The table compares today with the start at level 1."), at: "#character table" },
    ],
    end: pick("Die Zahlen kommen aus dem Build, den du einmal aus Path of Building einfügst.", "The numbers come from the build you paste once from Path of Building."),
  },
};

let now;
function draw() {
  const { scene, step, root } = now;
  const current = scene.steps[step];
  $("steps").replaceChildren(...scene.steps.map((one, i) => el("li", { class: i < step ? "past" : i === step ? "now" : "", "aria-current": i === step && "step" }, one.text)));
  $("end").textContent = current ? "" : scene.end;
  $("next").textContent = current ? (current.at && current.done ? pick("Zeig es mir", "Show me") : pick("Weiter", "Next")) : pick("Nächstes Beispiel", "Next example");
  for (const doc of new Set([document, root])) for (const node of doc.querySelectorAll(".hintring")) node.classList.remove("hintring");
  if (!current?.at) return;
  const target = root.querySelector(current.at);
  target?.classList.add("hintring");
  if (target && root !== document) target.scrollIntoView({ block: "nearest" });
}
function check() {
  if (!now) return;
  const current = now.scene.steps[now.step];
  if (current?.done?.(now.root)) {
    now.step++;
    draw();
  } else if (current?.at && !now.root.querySelector(".hintring") && now.root.querySelector(current.at)) draw();
}

async function open(name) {
  const mine = ++live;
  now = undefined;
  const scene = SCENES[name];
  for (const button of $("scenes").querySelectorAll("button")) button.setAttribute("aria-pressed", String(button.dataset.name === name));
  history.replaceState(null, "", `#${name}`);
  $("heading").textContent = scene.title;
  $("next").disabled = true;
  stage.className = scene.dark ? "dark" : "";
  delete stage.dataset.checked;
  stage.replaceChildren();
  let made;
  try {
    made = await scene.open();
  } catch (error) {
    console.error(error);
    if (mine === live) stage.replaceChildren(el("p", { class: "small", role: "alert" }, document.documentElement.lang === "de" ? "Das Beispiel lädt gerade nicht. Bitte lade die Seite neu." : "This example isn't loading right now. Please reload the page."));
    return;
  }
  if (mine !== live) return;
  now = { name, scene, step: 0, ...made };
  $("next").disabled = false;
  draw();
  clearInterval(tick);
  tick = setInterval(check, 200);
}

$("next").addEventListener("click", async () => {
  const { scene, step, root, name } = now;
  const current = scene.steps[step];
  if (!current) {
    const names = Object.keys(SCENES);
    return open(names[(names.indexOf(name) + 1) % names.length]);
  }
  if (!current.done) {
    now.step++;
    return draw();
  }
  const mine = live;
  $("next").disabled = true;
  const target = current.at && (await until(() => mine !== live || root.querySelector(current.at)));
  if (mine !== live) return;
  if (target) await (current.act ?? ((node) => node.click()))(target, root);
  if (mine !== live) return;
  $("next").disabled = false;
  check();
});
addEventListener("keydown", (event) => {
  const run = now?.keys[event.key];
  if (!run || event.repeat) return;
  event.preventDefault();
  run();
});
$("scenes").replaceChildren(...Object.entries(SCENES).map(([name, scene]) => el("li", {}, el("button", { type: "button", "data-name": name, onclick: () => open(name) }, el("b", {}, scene.title), el("small", {}, scene.ask)))));
open(Object.hasOwn(SCENES, location.hash.slice(1)) ? location.hash.slice(1) : "item");
