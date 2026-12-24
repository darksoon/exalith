import { german, name, ready } from "./words.js";

if (german) {
  await ready();
  for (const node of document.querySelectorAll("[data-name]")) node.textContent = name(node.dataset.name);
}
