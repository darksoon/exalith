const buttons = document.querySelectorAll(".loot button");
const answers = document.querySelectorAll(".answer");
for (const b of buttons) {
  b.addEventListener("click", () => {
    for (const x of buttons) x.setAttribute("aria-pressed", String(x === b));
    for (const a of answers) a.hidden = a.dataset.i !== b.dataset.i;
  });
}
