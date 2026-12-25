// Legt die Oberfläche der App nach site/app, damit man sie auf der Website durchklicken kann.
// Statt Tauri antwortet dort demo.js mit aufgezeichneten Ergebnissen. wrangler ruft das vor jedem Start auf.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const to = new URL("site/app/", root);
rmSync(to, { recursive: true, force: true });
mkdirSync(to, { recursive: true });
cpSync(new URL("crates/app/ui/", root), to, { recursive: true });
cpSync(new URL("web/demo/", root), to, { recursive: true });
for (const name of ["index", "card", "advisor"]) {
  const file = new URL(`${name}.html`, to);
  const page = readFileSync(file, "utf8");
  const script = '<script type="module" src="';
  if (page.split(script).length !== 2) throw new Error(`${name}.html: ein Skript erwartet`);
  writeFileSync(file, page.replace(script, `<script src="demo.js"></script>\n${script}`).replace("</head>", '<meta name="viewport" content="width=device-width, initial-scale=1">\n<meta name="robots" content="noindex">\n<link rel="stylesheet" href="demo.css">\n</head>'));
}
