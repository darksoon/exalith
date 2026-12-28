// Wiki: Suche auf der Startseite, Menü auf schmalen Bildschirmen zu.
const german = document.documentElement.lang === "de";
const field = document.getElementById("find");
if (field) {
  const rows = [...document.querySelectorAll("[data-words]")];
  const state = document.getElementById("found");
  const apply = () => {
    const words = field.value.toLowerCase().split(/\s+/).filter(Boolean);
    let hits = 0;
    for (const row of rows) {
      row.hidden = !words.every((word) => row.dataset.words.includes(word));
      hits += !row.hidden;
    }
    for (const topic of document.querySelectorAll(".topic")) topic.hidden = !topic.querySelector("[data-words]:not([hidden])");
    state.textContent = !words.length ? "" : hits ? (german ? `${hits} Artikel` : `${hits} article${hits === 1 ? "" : "s"}`) : german ? "Nichts gefunden. Versuch ein anderes Wort." : "Nothing found. Try another word.";
  };
  field.addEventListener("input", apply);
  apply();
}
const menu = document.querySelector(".menu details");
if (menu) {
  menu.open = matchMedia("(min-width: 901px)").matches;
  const box = menu.parentElement;
  const here = menu.open && box.querySelector("[aria-current]");
  if (here) box.scrollTop = here.getBoundingClientRect().top - box.getBoundingClientRect().top - box.clientHeight / 2;
}
