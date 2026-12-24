// Aus einem Link wird nur Art und Kennung gelesen. Eingebettet wird immer eine selbst gebaute Adresse.
const NOT_CHANNELS = new Set(["videos", "directory", "settings", "downloads", "jobs", "turbo", "subscriptions", "inventory", "wallet", "friends", "search", "popout", "login", "signup", "drops", "store", "prime"]);

const seconds = (text) => {
  const [, h, m, s] = /^(?:(\d{1,3})h)?(?:(\d{1,4})m)?(?:(\d{1,6})s?)?$/.exec(text ?? "") ?? [];
  return (Number(h ?? 0) * 3600 + Number(m ?? 0) * 60 + Number(s ?? 0)) || 0;
};

export function video(text) {
  let url;
  try {
    url = new URL(String(text));
  } catch {
    return null;
  }
  if (url.protocol !== "https:" || url.username || url.password || url.port) return null;
  const host = url.hostname.replace(/^(www|m)\./, "");
  const path = url.pathname.split("/").filter(Boolean);
  if (host === "youtu.be" || host === "youtube.com" || host === "youtube-nocookie.com") {
    const id = host === "youtu.be" ? path[0] : path[0] === "watch" ? url.searchParams.get("v") : ["shorts", "live", "embed"].includes(path[0]) ? path[1] : null;
    if (!/^[\w-]{11}$/.test(id ?? "")) return null;
    const start = seconds(url.searchParams.get("t") ?? url.searchParams.get("start"));
    return { site: "YouTube", kind: "video", url: `https://www.youtube.com/watch?v=${id}${start ? `&t=${start}s` : ""}`, embed: () => `https://www.youtube-nocookie.com/embed/${id}?autoplay=1&rel=0${start ? `&start=${start}` : ""}` };
  }
  if (host === "clips.twitch.tv" || (host === "twitch.tv" && path[1] === "clip")) {
    const id = host === "twitch.tv" ? path[2] : path[0];
    return /^[\w-]{1,100}$/.test(id ?? "") && id !== "embed" ? { site: "Twitch", kind: "clip", url: `https://clips.twitch.tv/${id}`, embed: (parent) => `https://clips.twitch.tv/embed?clip=${id}&parent=${parent}&autoplay=true` } : null;
  }
  if (host !== "twitch.tv") return null;
  if (path[0] === "videos") {
    const start = seconds(url.searchParams.get("t"));
    return /^\d{1,20}$/.test(path[1] ?? "") ? { site: "Twitch", kind: "video", url: `https://www.twitch.tv/videos/${path[1]}${start ? `?t=${start}s` : ""}`, embed: (parent) => `https://player.twitch.tv/?video=v${path[1]}&parent=${parent}&autoplay=true${start ? `&time=${start}s` : ""}` } : null;
  }
  const name = path[0]?.toLowerCase();
  return path.length === 1 && /^[a-z0-9_]{3,25}$/.test(name) && !NOT_CHANNELS.has(name) ? { site: "Twitch", kind: "channel", name, url: `https://www.twitch.tv/${name}`, embed: (parent) => `https://player.twitch.tv/?channel=${name}&parent=${parent}&autoplay=true` } : null;
}
