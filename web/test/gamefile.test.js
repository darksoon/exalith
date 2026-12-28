import assert from "node:assert/strict";
import { test } from "node:test";

// Die Wörter der Seite lesen beim Laden die Sprache aus dem Dokument.
globalThis.document ??= { documentElement: { lang: "de" }, querySelector: () => null, getElementById: () => null };
const { gameFile } = await import("../../site/gamefile.js");

test("Datei fürs Spiel: der Knappe behält seine Fertigkeiten bei sich", () => {
  const gem = (id, support = false, off = false) => ({ id, support, off });
  const spec = { sets: [[], []], ascendancy: "Duelist2", attributes: [[1], [], []] };
  const made = gameFile({ name: "x" }, spec, new Map([[1, "strength1"], [2, "strength2"]]), [
    [gem("Gems/SkillGemChargedSlash"), gem("Gems/SupportGemA", true)],
    [gem("Gems/SkillGemAscendancySquireCompanion"), gem("Gems/SkillGemSunder"), gem("Gems/SupportGemB", true), gem("Gems/SupportGemC", true, true)],
  ]);
  assert.deepEqual(made.passives.map((one) => [one.id, one.additional_text]), [["strength1", "Stärke wählen"], ["strength2", undefined]]);
  assert.deepEqual(made.skills, [
    { id: "Gems/SkillGemChargedSlash", support_skills: [{ id: "Gems/SupportGemA" }] },
    { id: "Gems/SkillGemAscendancySquireCompanion", support_skills: [{ id: "Gems/SkillGemSunder" }, { id: "Gems/SupportGemB" }] },
  ]);
});
