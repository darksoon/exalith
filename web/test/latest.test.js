import assert from "node:assert/strict";
import { test } from "node:test";
import { latest } from "../tools/latest.mjs";

const files = ["Exalith_1.2.3_amd64.AppImage", "Exalith_1.2.3_amd64.deb", "Exalith_1.2.3_x64-setup.exe"];
const all = [...files, ...files.map((name) => `${name}.sig`)];

test("latest.json nennt jede Datei mit ihrer Signatur", () => {
  const made = latest(all, (name) => `sig von ${name}\n`, "v1.2.3");
  assert.equal(made.version, "1.2.3");
  assert.deepEqual(made.platforms["windows-x86_64-nsis"], {
    signature: "sig von Exalith_1.2.3_x64-setup.exe.sig",
    url: "https://github.com/darksoon/exalith/releases/download/v1.2.3/Exalith_1.2.3_x64-setup.exe",
  });
  assert.equal(Object.keys(made.platforms).length, 3);
});

test("ohne Signatur gibt es kein Release", () => {
  assert.throws(() => latest(all.slice(0, -1), () => "", "v1.2.3"), /windows/);
});
