// Der Guide zu einem Build. Nur bekannte Felder, jedes mit fester Obergrenze.
import { CHOICES } from "../site/acts.js";
import { video } from "../site/video.js";
import { Refused, line, prose } from "./http.js";

export const MOST = { points: 8, play: 8000, gear: 5000, more: 5000, stages: 10, stage: 3000, act: 1500, why: 200, videos: 6 };
const list = (value) => (Array.isArray(value) ? value : []);
const object = (value) => (value && typeof value === "object" && !Array.isArray(value) ? value : {});

export function guide(value) {
  const from = object(value);
  const out = {};
  const put = (key, made) => {
    if (typeof made === "string" ? made : Object.keys(made).length) out[key] = made;
  };
  const patch = line(from.patch, 12);
  if (/^\d{1,2}\.\d{1,2}(\.\d{1,2}[a-z]?)?$/.test(patch)) out.patch = patch;
  for (const key of ["pros", "cons"]) put(key, list(from[key]).slice(0, 50).map((one) => line(one, 140)).filter(Boolean).slice(0, MOST.points));
  for (const key of ["play", "gear", "more"]) put(key, prose(from[key], MOST[key]));
  put("stages", list(from.stages).slice(0, MOST.stages).map((one) => ({ title: line(object(one).title, 60), text: prose(object(one).text, MOST.stage) })).filter((one) => one.title && one.text));
  const acts = object(from.acts);
  put("acts", Object.fromEntries([1, 2, 3, 4, 5, 6].map((act) => [act, prose(acts[act], MOST.act)]).filter(([, text]) => text)));
  const picks = object(from.picks);
  put("picks", Object.fromEntries(CHOICES.filter((one) => Object.hasOwn(picks, one.id)).flatMap((one) => {
    const { pick, why } = object(picks[one.id]);
    return one.choices.some((choice) => choice.id === pick) ? [[one.id, { pick, why: line(why, MOST.why) }]] : [];
  })));
  // Vor dem Lesen kürzen: eine riesige Liste soll keine Rechenzeit kosten.
  const videos = list(from.videos).slice(0, 100).map((one) => ({ url: line(object(one).url, 300), title: line(object(one).title, 80) })).filter((one) => one.url);
  if (videos.length > MOST.videos) throw new Refused("videos");
  put("videos", videos.map(({ url, title }) => {
    const found = video(url);
    if (!found) throw new Refused("video");
    return { url: found.url, title };
  }));
  return out;
}
