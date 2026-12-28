// Gemeinsames für die Schnittstelle: Antworten, Eingaben, Schlüssel, Bremse.
const MAX_BODY = 300_000;

export class Refused extends Error {
  constructor(code, status = 400) {
    super(code);
    this.status = status;
  }
}

export const json = (value, status = 200) => Response.json(value, { status, headers: { "cache-control": "no-store", "x-content-type-options": "nosniff", "cross-origin-resource-policy": "same-origin" } });

// Höchstens `limit` Bytes lesen, egal was die Gegenseite ankündigt.
export async function text(body, limit) {
  if (!body) return "";
  const reader = body.getReader();
  const decoder = new TextDecoder();
  let out = "";
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return out + decoder.decode();
    size += value.length;
    if (size > limit) {
      await reader.cancel();
      throw new Refused("big", 413);
    }
    out += decoder.decode(value, { stream: true });
  }
}

export async function input(request) {
  if (!request.headers.get("content-type")?.startsWith("application/json")) throw new Refused("input", 415);
  try {
    const value = JSON.parse(await text(request.body, MAX_BODY));
    if (value && typeof value === "object" && !Array.isArray(value)) return value;
  } catch (error) {
    if (error instanceof Refused) throw error;
  }
  throw new Refused("input");
}

export const bearer = (request) => {
  const key = /^Bearer ([\w-]{16,100})$/.exec(request.headers.get("authorization") ?? "")?.[1];
  if (!key) throw new Refused("key", 401);
  return key;
};
// Rechnet mit 30 Sekunden Rechenzeit statt der 10 ms eines Aufrufs. Lokal kennt wrangler keine Rechtsräume, dort ist JURISDICTION leer.
export const reader = (env) => (env.JURISDICTION ? env.READER.jurisdiction(env.JURISDICTION) : env.READER).getByName(`reader-${crypto.getRandomValues(new Uint8Array(1))[0] & 3}`);
export const secret = () => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(24)))).replace(/\+/g, "-").replace(/\//g, "_");
export const hash = async (key) => [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(key)))].map((b) => b.toString(16).padStart(2, "0")).join("");

// Nur Text und Zahlen zählen. Objekte und Listen würden sonst als „[object Object]“ gespeichert.
const written = (value) => (["string", "number"].includes(typeof value) ? String(value) : "");
export const line = (value, max) => written(value).replace(/[\u0000-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069]+/g, " ").trim().slice(0, max);
export const prose = (value, max) => written(value).replace(/\r\n?/g, "\n").replace(/[\u0000-\u0009\u000b-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2066-\u2069]+/g, " ").replace(/\n{3,}/g, "\n\n").trim().slice(0, max);

// Bei IPv6 hat jeder Anschluss Milliarden Adressen, gezählt wird deshalb das /64-Netz. "::" steht für ausgelassene Nullen.
export function network(ip) {
  if (!ip.includes(":")) return ip;
  const [start, end] = ip.split("::").map((part) => (part ? part.split(":") : []));
  const all = end ? [...start, ...Array(Math.max(0, 8 - start.length - end.length)).fill("0"), ...end] : start;
  return all.slice(0, 4).map((part) => part.replace(/^0+(?=.)/, "").toLowerCase()).join(":");
}

export async function slow(request, env) {
  const { success } = await env.WRITES.limit({ key: network(request.headers.get("cf-connecting-ip") ?? "local") });
  if (!success) throw new Refused("slow", 429);
}
