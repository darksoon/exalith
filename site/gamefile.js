// GGGs eigenes .build-Format: Punkte und Gemmen für den Build-Planer im Spiel.
import { el, german } from "./words.js";

// Welches Attribut an einem Punkt gewählt ist, kennt das Format nur als Hinweistext.
const WISH = german ? ["Stärke wählen", "Geschick wählen", "Intelligenz wählen"] : ["Choose Strength", "Choose Dexterity", "Choose Intelligence"];

// Der Knappe trägt Fertigkeiten in sich, die sonst als eigene daneben stünden.
const SQUIRE = /SquireCompanion$/;

export function gameFile({ name, author, link, description }, spec, names, groups = []) {
  const set = (id) => (spec.sets[0].includes(id) === spec.sets[1].includes(id) ? undefined : spec.sets[0].includes(id) ? 1 : 2);
  return {
    name, author: author || undefined, link, description: description || undefined, ascendancy: spec.ascendancy || undefined,
    passives: [...names].map(([id, text]) => ({ id: text, weapon_set: set(id), additional_text: WISH[spec.attributes?.findIndex((ids) => ids.includes(id))] })),
    skills: groups.flatMap((group) => {
      const squire = group.find((gem) => SQUIRE.test(gem.id) && !gem.off);
      if (squire) return [{ id: squire.id, support_skills: group.filter((gem) => gem !== squire && gem.id && !gem.off).map((gem) => ({ id: gem.id })) }];
      const support = group.filter((gem) => gem.support && gem.id && !gem.off).map((gem) => ({ id: gem.id }));
      return group.filter((gem) => !gem.support && gem.id && !gem.off).map((gem) => ({ id: gem.id, support_skills: support.length ? support : undefined }));
    }),
  };
}

export function saveFile(value) {
  const url = URL.createObjectURL(new Blob([JSON.stringify(value, null, 2)], { type: "application/json" }));
  el("a", { href: url, download: `${value.name.replace(/[^\p{L}\p{N} -]+/gu, "").trim().slice(0, 60) || "build"}.build` }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
