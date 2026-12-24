import assert from "node:assert/strict";
import { test } from "node:test";
import { ACTS, CHOICES } from "../../site/acts.js";
import { blocks, references } from "../../site/markup.js";
import { video } from "../../site/video.js";
import { guide } from "../guide.js";
import { build } from "../pages.js";

const EVIL = `<img src=x onerror=alert(1)></script><script>alert(1)</script>"'`;

test("Videos: nur bekannte Kennungen, eingebettet wird eine eigene Adresse", () => {
  const good = {
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1m30s": "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?autoplay=1&rel=0&start=90",
    "https://youtu.be/dQw4w9WgXcQ?si=abc": "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?autoplay=1&rel=0",
    "https://www.youtube.com/live/dQw4w9WgXcQ": "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?autoplay=1&rel=0",
    "https://www.twitch.tv/Some_One": "https://player.twitch.tv/?channel=some_one&parent=h&autoplay=true",
    "https://www.twitch.tv/videos/123456": "https://player.twitch.tv/?video=v123456&parent=h&autoplay=true",
    "https://clips.twitch.tv/Good-Slug_1": "https://clips.twitch.tv/embed?clip=Good-Slug_1&parent=h&autoplay=true",
    "https://www.twitch.tv/someone/clip/Good-Slug_1": "https://clips.twitch.tv/embed?clip=Good-Slug_1&parent=h&autoplay=true",
  };
  for (const [url, embed] of Object.entries(good)) assert.equal(video(url)?.embed("h"), embed, url);
  for (const url of ["javascript:alert(1)", "http://youtu.be/dQw4w9WgXcQ", "https://youtube.com.evil.de/watch?v=dQw4w9WgXcQ", "https://evil.youtube.com/watch?v=dQw4w9WgXcQ", "https://user@youtu.be/dQw4w9WgXcQ", "https://youtu.be:444/dQw4w9WgXcQ", "https://www.youtube.com/watch?v=dQw4w9WgXc%22", "https://www.youtube.com/@channel", "https://www.twitch.tv/directory", "https://www.twitch.tv/videos/12a", "https://www.twitch.tv/a&parent=evil.de", "https://clips.twitch.tv/a%26b", "", null, {}]) assert.equal(video(url), null, String(url));
});

test("Auszeichnung wird zu Daten, und kaputte Eingaben bleiben Text", () => {
  assert.deepEqual(blocks("## Boss\nErst [[Fireball]], dann **weg**\n- a\n- b\n\nEnde"), [
    { kind: "heading", parts: [{ text: "Boss" }] },
    { kind: "text", lines: [[{ text: "Erst " }, { ref: "Fireball" }, { text: ", dann " }, { bold: "weg" }]] },
    { kind: "list", lines: [[{ text: "a" }], [{ text: "b" }]] },
    { kind: "text", lines: [[{ text: "Ende" }]] },
  ]);
  assert.deepEqual(blocks("**offen [[auch"), [{ kind: "text", lines: [[{ text: "**offen [[auch" }]] }]);
  assert.equal(references("a [[Feuerball]] b", () => "Fireball"), "a [[Fireball]] b");
  const start = performance.now();
  blocks("**[[".repeat(20_000));
  blocks("*".repeat(80_000));
  assert.ok(performance.now() - start < 1000);
});

test("Guide nimmt nur Bekanntes an", () => {
  const made = guide({ patch: "1.0.1", pros: ["gut", "", 5], play: "x".repeat(9000), stages: [{ title: "Akt 1", text: "los" }, { title: "leer" }, null, "x"], acts: { 1: "hier", 9: "nein", __proto__: "x" }, picks: { "a2-clan-relics": { pick: "sun", why: "Dauer" }, "a3-venom-draught": { pick: "nope" }, __proto__: { pick: "x" }, constructor: { pick: "x" } }, videos: [{ url: "https://youtu.be/dQw4w9WgXcQ", title: "Teil 1" }], evil: 1 });
  assert.deepEqual(Object.keys(made).sort(), ["acts", "patch", "picks", "play", "pros", "stages", "videos"]);
  assert.equal(made.play.length, 8000);
  assert.deepEqual([made.pros, made.stages, made.acts, made.picks], [["gut", "5"], [{ title: "Akt 1", text: "los" }], { 1: "hier" }, { "a2-clan-relics": { pick: "sun", why: "Dauer" } }]);
  for (const nothing of [undefined, null, 7, "x", [], { pros: {}, stages: 5, acts: [], picks: "", videos: "x", patch: "<b>" }]) assert.deepEqual(guide(nothing), {});
  assert.throws(() => guide({ videos: [{ url: "https://evil.de/x" }] }), /video/);
  assert.throws(() => guide({ videos: Array(7).fill({ url: "https://youtu.be/dQw4w9WgXcQ" }) }), /videos/);
});

test("Alles vom Autor kommt maskiert auf die Seite", () => {
  const made = guide({ patch: "0.9", pros: [EVIL], cons: [EVIL], play: `## ${EVIL}\n- ${EVIL}\n[[${EVIL.slice(0, 40)}]] **${EVIL}**`, gear: EVIL, more: EVIL, stages: [{ title: EVIL, text: EVIL }], acts: { 1: EVIL }, picks: { "a2-clan-relics": { pick: "sun", why: EVIL } }, videos: [{ url: "https://youtu.be/dQw4w9WgXcQ", title: EVIL }] });
  const row = { id: "abcdefghjk", title: EVIL, about: EVIL, lang: "de", video: "", class: "Witch", ascendancy: "Lich", level: 90, skill: EVIL, changes: "[]", state: "link", updated: 0, guide: JSON.stringify(made) };
  for (const lang of ["de", "en"]) {
    const page = build({ lang, row, data: { stats: {}, specs: [{ title: EVIL }] } });
    assert.doesNotMatch(page, /<img src=x|<script>alert/);
    assert.match(page, lang === "de" ? /30% verlängerte Phiolen-Wirkdauer/ : /30% increased Charm Effect Duration/);
  }
});

test("Akt-Daten sind vollständig in beiden Sprachen", () => {
  assert.equal(CHOICES.length, 7);
  assert.equal(ACTS.filter((one) => one.kind === "points").length, 12);
  for (const one of ACTS) for (const pair of [one.area, one.source, one.reward, ...(one.choices ?? []).map((choice) => choice.text)]) assert.ok(pair.length === 2 && pair.every(Boolean), one.id);
});
