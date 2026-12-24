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

test("Notizen an Punkten, Plätzen und Gemmen verschwinden", async () => {
  const secret = xml
    .replace(/<Spec ([^>]*)>/, '<Spec $1><Notes><Note nodeId="1200">GEHEIM1</Note></Notes>')
    .replace("<Slot ", '<Slot note="GEHEIM2" ')
    .replace("<Gem ", '<Gem note="GEHEIM3" ');
  assert.equal(secret.match(/GEHEIM/g).length, 3);
  const { pob, data } = await read(await pack(secret));
  assert.doesNotMatch((await unpack(pob)) + JSON.stringify(data), /GEHEIM/);
});

test("Hauptfertigkeit zählt leere und abgeschaltete Gruppen mit", async () => {
  const gem = (name, more = "") => `<Skill enabled="true"${more}><Gem nameSpec="${name}" level="1" enabled="true"/></Skill>`;
  const made = await read(await pack(xml.replace(/<Skills[\s\S]*<\/Skills>/, `<Skills activeSkillSet="1"><SkillSet id="1" title="Karten {2,3}"><Skill enabled="true"/>${gem("Weg", ' removed="true"')}${gem("Erste")}${gem("Zweite")}</SkillSet></Skills>`).replace(/mainSocketGroup="\d+"/, 'mainSocketGroup="3"')));
  const [set] = made.data.skills;
  assert.deepEqual([set.title, set.links, set.groups.length], ["Karten", ["2", "3"], 2]);
  assert.equal(set.groups[set.main][0].name, "Zweite");
});

test("Itemtext: mehrere Varianten, Radius, doppelt verderbt", () => {
  const made = item("Rarity: UNIQUE\nHerz\nDiamond\nSelected Variant: 1\nSelected Alt Variant: 3\nRadius: Large\nImplicits: 0\n{variant:1}eins\n{variant:2}zwei\n{variant:3}drei\n{disabled}aus\nTwice Corrupted");
  assert.deepEqual(made.mods, ["eins", "drei"]);
  assert.equal(made.radius, 1092);
  assert.equal(made.corrupted, true);
});

// Angriffe: Was klein ankommt, darf weder lange rechnen noch riesig werden.
test("Bomben kosten keine Zeit", () => {
  const n = 40_000;
  for (const attack of ["<!--".repeat(n), "<?".repeat(n), `<a${" ".repeat(n)}`, `<a${' b="1"'.repeat(n)}`, "<a>".repeat(n), "&".repeat(n)]) {
    const start = performance.now();
    assert.throws(() => parse(attack), BadBuild);
    assert.ok(performance.now() - start < 1000, attack.slice(0, 8));
  }
  const start = performance.now();
  item(`Rarity: RARE\nA\nB\nImplicits: 0\n${"(1".repeat(n)}`);
  item(`Rarity: RARE\nA\nB\nImplicits: 0\n(${"1".repeat(n)}`);
  assert.ok(performance.now() - start < 1000);
});

test("kleiner Code, riesige Seite wird abgelehnt", async () => {
  const items = Array.from({ length: 300 }, (_, i) => `<Item id="${i + 1}">Rarity: RARE\nN${i}\nB\nImplicits: 0\n${Array.from({ length: 24 }, (_, k) => "x".repeat(196) + k).join("\n")}</Item>`).join("");
  const sets = Array.from({ length: 20 }, (_, s) => `<ItemSet id="${s + 1}">${Array.from({ length: 40 }, (_, i) => `<Slot name="S${i}" itemId="${((s * 40 + i) % 300) + 1}"/>`).join("")}</ItemSet>`).join("");
  await fails(await pack(`<PathOfBuilding2><Build level="1" className="Witch"/><Tree><Spec nodes="1"/></Tree><Items>${items}${sets}</Items></PathOfBuilding2>`), "big");
});
