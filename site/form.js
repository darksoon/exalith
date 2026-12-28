import { account, call, keys, pick } from "./api.js";
import { el } from "./words.js";
import { fillGuide, readGuide, startGuide } from "./editor.js";

const base = document.documentElement.lang === "en" ? "/en" : "";
const form = document.querySelector("form.form");
const { elements } = form;
const status = form.querySelector(".status");
const main = form.querySelector(".primary");
const remove = form.querySelector("[data-delete]");
const token = () => form.querySelector("[name=cf-turnstile-response]")?.value ?? "";
const fromLink = location.hash.slice(1);
if (fromLink) history.replaceState(null, "", location.pathname);

// Lange Texte nicht versehentlich verlieren.
let dirty = false;
form.addEventListener("input", () => (dirty = true));
addEventListener("beforeunload", (event) => dirty && event.preventDefault());

async function run(work) {
  const unsaved = dirty;
  dirty = false;
  main.disabled = true;
  status.textContent = pick("Einen Moment …", "One moment …");
  status.classList.remove("bad");
  try {
    await work();
  } catch (error) {
    dirty ||= unsaved;
    status.textContent = error.message;
    status.classList.add("bad");
    globalThis.turnstile?.reset();
  }
  main.disabled = false;
}

function secretLink(url) {
  const field = el("input", { readonly: true, value: url, "aria-label": pick("Geheimer Link", "Secret link"), onfocus: (event) => event.target.select() });
  const button = el("button", { type: "button", class: "quiet", onclick: () => navigator.clipboard.writeText(url).then(() => (button.textContent = pick("Kopiert", "Copied"))) }, pick("Kopieren", "Copy"));
  return el("div", { class: "secret" }, field, button);
}

function done(title, share, secret, more) {
  form.hidden = true;
  const box = document.getElementById("done");
  box.replaceChildren(
    el("h2", { tabindex: "-1" }, title), secretLink(share),
    el("h3", {}, pick("Dein geheimer Link zum Bearbeiten", "Your secret link for editing")),
    el("p", {}, pick("Speicher ihn dir. Wer ihn hat, kann alles ändern und löschen, und wir können ihn nicht wiederherstellen.", "Keep it safe. Anyone who has it can change and delete everything, and we can't restore it.")),
    secretLink(secret), el("p", { class: "actions" }, el("a", { class: "primary", href: share }, pick("Ansehen", "View")), more));
  box.hidden = false;
  box.querySelector("h2").focus();
}

if (form.id === "build") {
  const id = form.dataset.id;
  const { toEnglish, toLocal } = startGuide(form);
  const values = async () => ({
    code: elements.code.value, title: elements.title.value, about: await toEnglish(elements.about.value), guide: await readGuide(form), public: elements.public.checked,
    tags: [...form.querySelectorAll("[name=tags]:checked")].map((box) => box.value),
  });
  if (id) {
    // Erst der geheime Link, dann das Konto, dann was in diesem Browser liegt.
    let key = fromLink;
    run(async () => {
      const row = await (async () => {
        if (!fromLink && localStorage.getItem("exalith.account")) {
          try {
            return await call("GET", `/api/builds/${id}`);
          } catch (error) {
            if (error.code !== "key") throw error;
          }
        }
        key ||= keys.all()[id] || keys.all().creator || "none-in-this-browser";
        return call("GET", `/api/builds/${id}`, { key });
      })();
      if (fromLink) keys.set(id, fromLink);
      elements.title.value = row.title;
      elements.about.value = await toLocal(row.about);
      await fillGuide(form, row.guide, row.stages);
      elements.public.checked = row.state !== "link";
      if (row.state === "public") elements.public.closest("label").after(el("p", { class: "notice" }, pick("Dein Build ist gerade öffentlich. Nach dem Speichern ist er nur noch über den Link zu sehen, bis wir die Änderung freigegeben haben.", "Your build is public right now. After you save, only people with the link can see it until we have approved the change.")));
      for (const box of form.querySelectorAll("[name=tags]")) box.checked = row.tags.includes(box.value);
      status.textContent = "";
    });
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      run(async () => {
        await call("PUT", `/api/builds/${id}`, { key, body: { ...(await values()), note: elements.note.value } });
        location.href = `${base}/b/${id}`;
      });
    });
    remove.addEventListener("click", () => {
      if (!confirm(pick("Diesen Build endgültig löschen?", "Delete this build for good?"))) return;
      run(async () => {
        await call("DELETE", `/api/builds/${id}`, { key });
        keys.set(id);
        location.href = `${base}/builds/`;
      });
    });
  } else {
    // Aus dem Planer mitgebracht.
    elements.code.value = sessionStorage.getItem("exalith.code") ?? "";
    sessionStorage.removeItem("exalith.code");
    const creator = (await account.get())?.creator ? true : keys.all().creator;
    if (creator) {
      document.getElementById("as").hidden = false;
      document.getElementById("noone").hidden = true;
    }
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      run(async () => {
        const made = await call("POST", "/api/builds", { body: { ...(await values()), lang: document.documentElement.lang, creator: creator && elements.creator.checked ? creator : undefined, token: token() } });
        keys.set(made.id, made.key);
        done(pick("Dein Link ist fertig", "Your link is ready"), `${location.origin}/b/${made.id}`, `${location.origin}${base}/b/${made.id}/edit#${made.key}`);
      });
    });
  }
} else {
  const mine = !fromLink && (await account.get())?.creator;
  let key = mine ? "" : fromLink || keys.all().creator;
  const values = () => ({ name: elements.name.value, handle: elements.handle.value, bio: elements.bio.value, links: elements.links.value.split("\n") });
  let known = Boolean(mine || key);
  if (known) {
    run(async () => {
      try {
        const row = await call("GET", "/api/creators", { key });
        if (key) keys.set("creator", key);
        elements.name.value = row.name;
        elements.handle.value = row.handle;
        elements.handle.readOnly = true;
        elements.bio.value = row.bio;
        elements.links.value = row.links.join("\n");
        for (const part of form.querySelectorAll("[data-new]")) part.hidden = true;
        remove.hidden = false;
        main.textContent = main.dataset.save;
        status.textContent = "";
      } catch (error) {
        if (error.code === "key" && !fromLink) keys.set("creator");
        known = false;
        throw error;
      }
    });
  }
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    run(async () => {
      if (known) {
        const { handle } = await call("PUT", "/api/creators", { key, body: values() });
        location.href = `${base}/c/${handle}`;
        return;
      }
      const made = await call("POST", "/api/creators", { body: { ...values(), token: token() } });
      keys.set("creator", made.key);
      done(pick("Dein Profil ist fertig", "Your profile is ready"), `${location.origin}/c/${made.handle}`, `${location.origin}${base}/creator/#${made.key}`, el("a", { class: "text", href: `${base}/builds/new/` }, pick("Ersten Build teilen", "Share your first build")));
    });
  });
  remove.addEventListener("click", () => {
    if (!confirm(pick("Profil und alle Builds darin endgültig löschen?", "Delete the profile and all its builds for good?"))) return;
    run(async () => {
      await call("DELETE", "/api/creators", { key });
      keys.set("creator");
      location.href = `${base}/builds/`;
    });
  });
}
