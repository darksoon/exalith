// Kontoseite: anmelden, eigene und gemerkte Builds, Daten mitnehmen, löschen.
import { account, call, keys, pick } from "./api.js";
import { el, german, name, ready } from "./words.js";

const base = german ? "" : "/en";
const $ = (id) => document.getElementById(id);
const status = $("status");
const STATES = {
  link: ["Nur mit Link", "Link only"], pending: ["Wartet auf Freigabe", "Waiting for approval"], public: ["Öffentlich", "Public"], blocked: ["Gesperrt", "Blocked"],
};
const PROBLEMS = {
  expired: ["Die Anmeldung ist abgelaufen. Bitte noch einmal.", "The sign-in has expired. Please try again."],
  cancelled: ["Anmeldung abgebrochen.", "Sign-in cancelled."],
  slow: ["Zu viele Anfragen. Warte eine Minute und melde dich dann noch einmal an.", "Too many requests. Wait a minute, then sign in again."],
  steam: ["Steam hat die Anmeldung nicht bestätigt. Bitte versuch es noch einmal.", "Steam didn't confirm the sign-in. Please try again."],
};
const say = (text, bad = false) => {
  status.textContent = text;
  status.classList.toggle("bad", bad);
};
const day = (ms) => new Intl.DateTimeFormat(german ? "de-DE" : "en-GB", { dateStyle: "medium" }).format(ms);

async function run(button, work) {
  button.disabled = true;
  say(pick("Einen Moment …", "One moment …"));
  try {
    say((await work()) ?? "");
  } catch (error) {
    if (error.code === "login") signedOut();
    say(error.message, true);
  }
  button.disabled = false;
}
const button = (text, work, kind = "plainlink") => {
  const made = el("button", { type: "button", class: kind, onclick: () => run(made, work) }, text);
  return made;
};

async function signIn() {
  const { url } = await call("POST", "/api/login/steam", { body: { lang: document.documentElement.lang } });
  // Nur dorthin, egal was die Antwort sagt.
  if (!url.startsWith("https://steamcommunity.com/openid/login?")) throw new Error(pick("Die Anmeldung bei Steam geht gerade nicht. Bitte versuch es später noch einmal.", "Signing in with Steam isn't working right now. Please try again later."));
  location.href = url;
}

function signedOut() {
  account.forget();
  document.body.classList.remove("in-account");
  $("mine").hidden = true;
  $("signin").hidden = false;
}

const row = (build, ...actions) => el("li", {},
  el("div", {}, el("h3", {}, el("a", { href: `${base}/b/${build.id}` }, build.title)), el("p", {}, `${build.who}${build.state ? `, ${pick(...STATES[build.state])}` : ""}`)),
  el("div", { class: "rowlinks" }, ...actions));
const listed = (id, rows, empty) => $(id).replaceChildren(rows.length ? el("ol", { class: "rows" }, ...rows) : el("p", { class: "small" }, empty));

const endLink = (id) => button(pick("Alten Link sperren", "Disable old link"), async () => {
  if (!confirm(pick("Der geheime Link zum Bearbeiten gilt danach nicht mehr. Bearbeiten geht dann nur noch über dein Konto.", "The secret editing link will stop working. After that you can only edit through your account."))) return;
  await call("POST", "/api/account/rotate", { body: { id } });
  keys.set(id);
  return pick("Der alte Link gilt nicht mehr.", "The old link no longer works.");
});

function show(me) {
  account.remember();
  // Wer von einem Build zum Anmelden kam, will dorthin zurück. Nur eigene Build-Seiten.
  const back = sessionStorage.getItem("exalith.back");
  sessionStorage.removeItem("exalith.back");
  if (back && /^(\/en)?\/b\/\w{10}$/.test(back)) location.replace(back);
  document.body.classList.add("in-account");
  $("signin").hidden = true;
  $("mine").hidden = false;
  $("who").textContent = pick(`Angemeldet mit Steam, ID endet auf ${me.ends}. Konto seit ${day(me.created)}.`, `Signed in with Steam, ID ends in ${me.ends}. Account since ${day(me.created)}.`);
  listed("builds", me.builds.map((build) => row(build, el("a", { href: `${base}/b/${build.id}/edit` }, pick("Bearbeiten", "Edit")), endLink(build.id))),
    pick("Noch keine Builds. Teil deinen ersten, solange du angemeldet bist.", "No builds yet. Share your first one while signed in."));
  listed("saved", me.saved.map((build) => row(build, button(pick("Entfernen", "Remove"), async () => {
    await call("DELETE", `/api/saved/${build.id}`);
    await load();
  }))), pick("Auf jeder Build-Seite gibt es einen Knopf „Merken“.", "Every build page has a “Save” button."));
  $("profile").replaceChildren(me.creator
    ? el("ol", { class: "rows" }, el("li", {}, el("div", {}, el("h3", {}, el("a", { href: `${base}/c/${me.creator.handle}` }, me.creator.name)), el("p", {}, pick(...STATES[me.creator.state]))),
      el("div", { class: "rowlinks" }, el("a", { href: `${base}/creator/` }, pick("Bearbeiten", "Edit")), endLink("creator"))))
    : el("p", { class: "small" }, pick("Mit einem Profil stehen dein Name und deine Kanäle an deinen Builds. ", "A profile puts your name and channels on your builds. "), el("a", { href: `${base}/creator/` }, pick("Profil anlegen", "Create a profile"))));

  // Schlüssel aus diesem Browser nie ungefragt übernehmen, der Rechner könnte geteilt sein.
  const own = new Set(me.builds.map((build) => build.id));
  const loose = Object.entries(keys.all()).filter(([id]) => (id === "creator" ? !me.creator : !own.has(id)));
  $("claim").replaceChildren(...(loose.length ? [
    el("p", {}, pick(`In diesem Browser liegen Schlüssel zu ${loose.length} weiteren Einträgen. Gehören sie dir?`, `This browser holds keys to ${loose.length} more entries. Are they yours?`)),
    button(pick("Ins Konto übernehmen", "Move to my account"), async () => {
      let moved = 0;
      for (let at = 0; at < loose.length; at += 50) {
        const part = loose.slice(at, at + 50);
        const got = await call("POST", "/api/account/claim", { body: { keys: part.map(([, key]) => key) } });
        moved += got.builds + got.creators;
        for (const [id, key] of part) if (got.dead.includes(key)) keys.set(id);
      }
      await load();
      return moved ? pick(`Übernommen: ${moved}.`, `Moved: ${moved}.`) : pick("Davon ließ sich nichts übernehmen.", "None of these could be moved.");
    }, "quiet"),
  ] : []));
  $("claim").hidden = !loose.length;
  $("delete").onclick = () => run($("delete"), async () => {
    if (!me.fresh) {
      if (confirm(pick("Zum Löschen musst du dich zur Sicherheit noch einmal anmelden. Jetzt zu Steam?", "To delete your account, please sign in again first. Go to Steam now?"))) await signIn();
      return;
    }
    const n = me.builds.length;
    if (!confirm(pick(`Konto, Profil und ${n} Builds endgültig löschen? Das lässt sich nicht rückgängig machen.`, `Delete your account, profile and ${n} builds for good? This can't be undone.`))) return;
    await call("DELETE", "/api/account");
    signedOut();
    return pick("Dein Konto ist gelöscht.", "Your account is deleted.");
  });
}

async function load() {
  const [me] = await Promise.all([call("GET", "/api/account"), ready()]);
  for (const build of [...me.builds, ...me.saved]) build.who = `${name(build.ascendancy || build.class)}, ${pick("Stufe", "level")} ${build.level}`;
  show(me);
}

$("steam").addEventListener("click", () => run($("steam"), signIn));
for (const [id, all] of [["logout", false], ["everywhere", true]]) $(id).addEventListener("click", () => run($(id), async () => {
  await call("POST", "/api/logout", { body: { all } });
  signedOut();
  return pick("Abgemeldet.", "Signed out.");
}));

const problem = new URLSearchParams(location.search).get("error");
if (problem) history.replaceState(null, "", location.pathname);
try {
  await load();
} catch (error) {
  signedOut();
  if (error.code !== "login") say(error.message, true);
}
if (Object.hasOwn(PROBLEMS, problem ?? "")) say(pick(...PROBLEMS[problem]), true);
