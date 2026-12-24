// Abgehakte Belohnungen bleiben in diesem Browser.
const KEY = "exalith.acts";
const boxes = [...document.querySelectorAll("#road input")];
let done = [];
try {
  done = JSON.parse(localStorage.getItem(KEY)) ?? [];
} catch {
  // Dann beginnt die Liste leer.
}
const show = () => {
  for (const act of document.querySelectorAll("#road > li")) {
    const own = [...act.querySelectorAll("input")];
    act.classList.toggle("done", own.every((box) => box.checked));
    let count = act.querySelector("h2 small");
    if (!count) act.querySelector("h2").append(" ", (count = document.createElement("small")));
    count.textContent = `${own.filter((box) => box.checked).length} / ${own.length}`;
  }
};
const save = () => {
  try {
    localStorage.setItem(KEY, JSON.stringify(boxes.filter((box) => box.checked).map((box) => box.value)));
  } catch {
    // Ohne Speicher gilt es nur bis zum Neuladen.
  }
  show();
};
for (const box of boxes) {
  box.checked = Array.isArray(done) && done.includes(box.value);
  box.addEventListener("change", save);
}
document.getElementById("reset").addEventListener("click", () => {
  for (const box of boxes) box.checked = false;
  save();
});
show();
