import { call, pick } from "./api.js";

const dialog = document.getElementById("report");
const form = dialog.querySelector("form");
const status = form.querySelector(".status");
document.querySelector("[data-report]").addEventListener("click", () => dialog.showModal());
form.addEventListener("submit", async (event) => {
  if (event.submitter?.value === "cancel") return;
  event.preventDefault();
  event.submitter.disabled = true;
  try {
    await call("POST", "/api/reports", { body: { kind: dialog.dataset.kind, target: dialog.dataset.target, reason: form.elements.reason.value, note: form.elements.note.value } });
    status.textContent = pick("Danke, wir sehen es uns an.", "Thanks, we'll take a look.");
    setTimeout(() => dialog.close(), 1800);
  } catch (error) {
    status.textContent = error.message;
  }
  event.submitter.disabled = false;
});
