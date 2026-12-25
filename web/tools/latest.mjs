// Schreibt latest.json für den Updater der App: welche Version es gibt, wo sie liegt und ihre Signatur.
// Aufruf: node latest.mjs ORDNER TAG
import { readFileSync, readdirSync } from "node:fs";
import { pathToFileURL } from "node:url";

const KINDS = { "linux-x86_64-appimage": ".AppImage", "linux-x86_64-deb": ".deb", "windows-x86_64-nsis": "-setup.exe" };

export function latest(files, read, tag) {
  const platforms = {};
  for (const [platform, ending] of Object.entries(KINDS)) {
    const [file, ...more] = files.filter((name) => name.endsWith(ending));
    if (!file || more.length || !files.includes(`${file}.sig`)) throw new Error(`${platform}: genau eine Datei mit Signatur erwartet`);
    platforms[platform] = { signature: read(`${file}.sig`).trim(), url: `https://github.com/darksoon/exalith/releases/download/${tag}/${file}` };
  }
  return { version: tag.replace(/^v/, ""), platforms };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [dir, tag] = process.argv.slice(2);
  console.log(JSON.stringify(latest(readdirSync(dir), (name) => readFileSync(`${dir}/${name}`, "utf8"), tag), null, 2));
}
