// Videos laden erst nach dem Klick, und es läuft immer nur eins.
import { video } from "./video.js";

let open;
for (const link of document.querySelectorAll("[data-film]")) {
  link.addEventListener("click", (event) => {
    const found = video(link.href);
    // Twitch verlangt 400 Pixel Breite. Auf schmalen Handys öffnet der Link stattdessen Twitch.
    if (!found || event.ctrlKey || event.metaKey || event.shiftKey || (found.site === "Twitch" && link.offsetWidth < 400)) return;
    event.preventDefault();
    open?.();
    const frame = document.createElement("iframe");
    frame.src = found.embed(location.hostname);
    frame.title = link.querySelector("b").textContent;
    frame.allow = "autoplay; fullscreen; encrypted-media; picture-in-picture";
    frame.referrerPolicy = "strict-origin-when-cross-origin";
    frame.setAttribute("sandbox", "allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox allow-presentation allow-forms allow-storage-access-by-user-activation");
    link.hidden = true;
    // Auch ein einzelnes Video soll sich wieder schließen lassen.
    const close = document.createElement("button");
    close.type = "button";
    close.className = "quiet";
    close.textContent = document.documentElement.lang === "de" ? "Video schließen" : "Close video";
    close.addEventListener("click", () => {
      open();
      link.focus();
    });
    link.after(frame, close);
    frame.focus();
    open = () => {
      frame.remove();
      close.remove();
      link.hidden = false;
    };
  });
}
