import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { BadBuild, item, pack, parse, read, unpack } from "../pob.js";

const xml = readFileSync(new URL("../../vendor/valtrix/tests/fixtures/build/pob-build.xml", import.meta.url), "utf8");
const fails = (code, reason) => assert.rejects(read(code), (error) => error instanceof BadBuild && error.message === reason);

test("liest Klasse, Werte, Baum, Gemmen und Ausrüstung", async () => {
  const { data } = await read(await pack(xml));
  assert.equal(data.class, "Witch");
  assert.equal(data.ascendancy, "Infernalist");
  assert.equal(data.level, 91);
  assert.equal(data.stats.CombinedDPS, 398512.5);
  assert.ok(data.specs[0].nodes.includes(1200));
  assert.ok(data.specs[0].attributes[0].includes(1200));
  assert.equal(data.skills[0].groups[0][0].name, "Fireball");
  assert.equal(data.skills[0].groups[0][1].support, true);
  const [slot, at] = data.gear[0].slots[0];
  assert.equal(slot, "Weapon 1");
  assert.equal(data.items[at].base, "Chiming Staff");
  assert.ok(data.items[at].mods.includes("110% increased Spell Damage"));
});

test("Konto, Charakter und Notizen werden nicht gespeichert", async () => {
  const secret = xml.replace("<Notes>", '<Import lastAccountHash="GEHEIM1" lastCharacterHash="GEHEIM2"/><Party>GEHEIM3</Party><Notes>GEHEIM4');
  assert.notEqual(secret, xml);
  const { pob, data } = await read(await pack(secret));
  assert.doesNotMatch(await unpack(pob), /GEHEIM|<Notes|<Import|<Party/);
  assert.doesNotMatch(JSON.stringify(data), /GEHEIM/);
});

test("der bereinigte Code ergibt denselben Build", async () => {
  const first = await read(await pack(xml));
  const second = await read(first.pob);
  assert.deepEqual(second.data, first.data);
  assert.equal(second.pob, first.pob);
});

test("lehnt Unsinn, PoE 1, Leeres und Riesiges ab", async () => {
  await fails("hallo", "code");
  await fails("A".repeat(300), "code");
  await fails("A".repeat(200_001), "big");
  await fails(await pack(`<PathOfBuilding>${" ".repeat(80)}</PathOfBuilding>`), "poe1");
  await fails(await pack(xml.replace(/nodes="[^"]*"/g, 'nodes=""')), "empty");
  await fails(await pack(xml.replace("<Notes>", "<Kaputt>")), "code");
  // Kleine Datei, die sich riesig entpackt.
  const bomb = new Response(new Blob([new Uint8Array(20_000_000)]).stream().pipeThrough(new CompressionStream("deflate")));
  await fails(Buffer.from(await bomb.arrayBuffer()).toString("base64url"), "big");
});

test("XML ohne DTD und eigene Entitäten", () => {
  assert.throws(() => parse('<!DOCTYPE x [<!ENTITY a "b">]><x/>'), BadBuild);
  assert.equal(parse('<x a="&lt;b&gt;&#10;"/>').attrs.a, "<b>\n");
  assert.equal(parse("<x>&unbekannt;</x>").kids[0], "&unbekannt;");
});

test("Itemtext: Varianten, Runen, verderbt", () => {
  const made = item("Rarity: UNIQUE\nName\nBasis\nSelected Variant: 2\nRune: Eisenrune\nQuality: 20\nImplicits: 1\n{rune}10% mehr\n{variant:1}alt\n{variant:2}neu\n{range:1}+(1.5-2.5) Leben\nCorrupted");
  assert.deepEqual(made, { rarity: "unique", name: "Name", base: "Basis", implicits: ["10% mehr"], mods: ["neu", "+2.5 Leben"], runes: ["Eisenrune"], quality: 20, corrupted: true });
});
