// Die Vorschau in der App zeigt dieselben Farben, die der Lootfilter ins Spiel schreibt.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8");

test("the preview uses the colours of the filter", () => {
  const css = read("crates/app/ui/main.css");
  const looks = [...read("crates/core/src/filter.rs").matchAll(/Self::(\w+) => &\[([^\]]+)\]/g)].filter(([, , style]) => style.trim());
  assert.equal(looks.length, 11);
  for (const [, name, style] of looks) {
    const colour = (key) => style.match(new RegExp(`Set${key}Color (\\d+ \\d+ \\d+) 255`))[1];
    const rule = `.drop-${name.toLowerCase()} { color: rgb(${colour("Text")}); border-color: rgb(${colour("Border")}); background: rgb(${colour("Background")});`;
    assert.ok(css.includes(rule), rule);
  }
});
