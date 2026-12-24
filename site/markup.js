// Schlichte Auszeichnung für Guide-Texte: "## Überschrift", "- Punkt", "**fett**", "[[Verweis]]". Kein HTML, keine Links.
// Liefert nur Daten. Server und Browser bauen daraus ihre Elemente und maskieren dabei alles.
const INLINE = /\*\*([^*\n]{1,300})\*\*|\[\[([^[\]\n]{1,60})\]\]/g;

export function inline(text) {
  const out = [];
  let at = 0;
  for (const found of text.matchAll(INLINE)) {
    if (found.index > at) out.push({ text: text.slice(at, found.index) });
    out.push(found[1] !== undefined ? { bold: found[1] } : { ref: found[2].trim() });
    at = found.index + found[0].length;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}

export function blocks(text) {
  const out = [];
  let open;
  for (const line of String(text).split("\n")) {
    const heading = /^#{1,3} +(.+)$/.exec(line);
    const item = /^ *[-*•] +(.+)$/.exec(line);
    if (!line.trim()) open = undefined;
    else if (heading) {
      out.push({ kind: "heading", parts: inline(heading[1]) });
      open = undefined;
    } else {
      const kind = item ? "list" : "text";
      if (open?.kind !== kind) out.push((open = { kind, lines: [] }));
      open.lines.push(inline(item ? item[1] : line));
    }
  }
  return out;
}

// Alle Verweise durch `change` schicken, zum Beispiel vom Deutschen ins Englische.
export const references = (text, change) => String(text).replace(/\[\[([^[\]\n]{1,60})\]\]/g, (_, name) => `[[${change(name.trim())}]]`);
// Ohne Zeichen, für Vorschauen und Suchmaschinen.
export const bare = (text) => String(text).replace(/^#{1,3} +/gm, "").replace(/\*\*([^*\n]+)\*\*/g, "$1").replace(/\[\[([^[\]\n]+)\]\]/g, "$1");
