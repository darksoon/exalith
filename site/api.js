import { german } from "./words.js";

const ERRORS = {
  code: ["Das ist kein vollständiger Path-of-Building-Code. Bitte noch einmal kopieren.", "That's not a complete Path of Building code. Please copy it again."],
  poe1: ["Das ist ein Build für Path of Exile 1. Hier geht es nur um Teil 2.", "That's a build for Path of Exile 1. This site is for part 2."],
  empty: ["In diesem Build ist kein Punkt im Passivbaum gesetzt.", "This build has no points on the passive tree."],
  big: ["Dieser Build ist zu groß. Entferne alte Phasen oder Items und versuch es noch einmal.", "This build is too large. Remove old stages or items and try again."],
  link: ["pobb.in hat unter diesem Link keinen Build.", "pobb.in has no build at this link."],
  title: ["Der Titel braucht mindestens 4 Zeichen.", "The title needs at least 4 characters."],
  video: ["Ein Videolink stimmt nicht. Es gehen Videos von YouTube und Kanäle, Videos und Clips von Twitch, immer mit https.", "One video link is not right. You can use YouTube videos and Twitch channels, videos and clips, always with https."],
  videos: ["Höchstens 6 Videos.", "Up to 6 videos."],
  name: ["Der Name braucht mindestens 2 Zeichen.", "The name needs at least 2 characters."],
  handle: ["Diese Adresse geht nicht. Nimm 3 bis 24 Zeichen: a–z, 0–9, - und _.", "This address won't work. Use 3 to 24 characters: a–z, 0–9, - and _."],
  taken: ["Diese Adresse ist schon vergeben.", "This address is already taken."],
  links: ["Höchstens 8 https-Links zu den genannten Seiten, einer pro Zeile.", "Up to 8 https links to the sites listed, one per line."],
  human: ["Die Prüfung, ob du ein Mensch bist, fehlt oder ist abgelaufen. Bitte noch einmal.", "The check that you're human is missing or has expired. Please try again."],
  slow: ["Zu viele Anfragen. Warte eine Minute.", "Too many requests. Wait a minute."],
  key: ["Der geheime Schlüssel stimmt nicht. Nimm den vollständigen Link, den du beim Erstellen bekommen hast.", "The secret key is wrong. Use the complete link you got when you created it."],
  creator: ["Dein Creator-Profil lässt sich nicht verwenden.", "Your creator profile can't be used."],
  blocked: ["Dieser Inhalt ist gesperrt.", "This content is blocked."],
  changed: ["Der Inhalt wurde gerade geändert. Bitte neu laden.", "The content was just changed. Please reload."],
  login: ["Bitte melde dich an.", "Please sign in."],
  fresh: ["Bitte melde dich dafür noch einmal an.", "Please sign in again first."],
  origin: ["Diese Anfrage kam nicht von unserer Seite.", "This request didn't come from our site."],
  many: ["Mehr als 100 Builds passen nicht in ein Konto. Lösche alte oder melde dich ab.", "An account holds up to 100 builds. Delete old ones or sign out."],
  crowded: ["Heute haben schon zu viele Leute ohne Konto hochgeladen. Melde dich an oder versuch es morgen.", "Too many uploads without an account today. Sign in or try again tomorrow."],
  full: ["Mehr als 200 Builds lassen sich nicht merken. Entferne in deinem Konto alte.", "You can save up to 200 builds. Remove old ones in your account."],
  missing: ["Das gibt es nicht mehr.", "This no longer exists."],
  one: ["Zu deinem Konto gehört schon ein Profil.", "Your account already has a profile."],
  broken: ["Das hat nicht geklappt. Bitte versuch es noch einmal.", "That didn't work. Please try again."],
};
export const pick = (de, en) => (german ? de : en);

export async function call(method, path, { body, key } = {}) {
  let answer;
  try {
    answer = await fetch(path, {
      method,
      headers: { ...(body && { "content-type": "application/json" }), ...(key && { authorization: `Bearer ${key}` }) },
      body: body && JSON.stringify(body),
    });
  } catch {
    throw new Error(pick("Keine Verbindung. Bist du online?", "No connection. Are you online?"));
  }
  const value = await answer.json().catch(() => ({ error: "broken" }));
  if (!answer.ok) throw Object.assign(new Error(pick(...(ERRORS[value.error] ?? ERRORS.broken))), { code: value.error });
  return value;
}

// Das Cookie selbst ist für Skripte unsichtbar. Hier steht nur, ob es sich lohnt, nach dem Konto zu fragen.
export const account = {
  remember: () => localStorage.setItem("exalith.account", "1"),
  forget: () => localStorage.removeItem("exalith.account"),
  async get() {
    if (!localStorage.getItem("exalith.account")) return null;
    try {
      return await call("GET", "/api/account");
    } catch (error) {
      if (error.code === "login") account.forget();
      return null;
    }
  },
};

// Geheime Schlüssel bleiben in diesem Browser.
export const keys = {
  all() {
    try {
      return JSON.parse(localStorage.getItem("exalith.keys") ?? "{}");
    } catch {
      return {};
    }
  },
  set(id, key) {
    const all = keys.all();
    if (key) all[id] = key;
    else delete all[id];
    try {
      localStorage.setItem("exalith.keys", JSON.stringify(all));
    } catch {
      // Dann eben nur über den geheimen Link.
    }
  },
};
