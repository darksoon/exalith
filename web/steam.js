// Anmeldung mit Steam über OpenID 2.0. Wir erfahren nur die SteamID, keinen Namen und kein Passwort.
const STEAM = "https://steamcommunity.com/openid/login";
const NS = "http://specs.openid.net/auth/2.0";
const SIGNED = ["op_endpoint", "claimed_id", "identity", "return_to", "response_nonce", "assoc_handle"];
const back = (origin, state) => `${origin}/auth/steam?state=${state}`;

export function steamUrl(origin, state) {
  const any = `${NS}/identifier_select`;
  return `${STEAM}?${new URLSearchParams({
    "openid.ns": NS, "openid.mode": "checkid_setup", "openid.return_to": back(origin, state), "openid.realm": `${origin}/`, "openid.identity": any, "openid.claimed_id": any,
  })}`;
}

// `state` muss vorher zum Cookie passen und verbraucht sein. Ergebnis: SteamID oder null.
export async function steamId(url, state, { ask = fetch, now = Date.now() } = {}) {
  const all = [...url.searchParams].filter(([name]) => name.startsWith("openid."));
  const f = Object.fromEntries(all);
  // Doppelte Felder: Wir würden das eine prüfen und Steam das andere.
  if (all.length !== Object.keys(f).length) return null;
  const signed = (f["openid.signed"] ?? "").split(",");
  const id = /^https:\/\/steamcommunity\.com\/openid\/id\/(7656119\d{10})$/.exec(f["openid.claimed_id"] ?? "")?.[1];
  const age = now - Date.parse((f["openid.response_nonce"] ?? "").slice(0, 20));
  if (!id || f["openid.ns"] !== NS || f["openid.mode"] !== "id_res" || f["openid.op_endpoint"] !== STEAM || f["openid.identity"] !== f["openid.claimed_id"]
    || f["openid.return_to"] !== back(url.origin, state) || !SIGNED.every((name) => signed.includes(name)) || !(age > -60_000 && age < 300_000)) return null;
  // Immer an die feste Adresse, nie an eine aus der Anfrage. Auch ein "ungültig" kommt mit Status 200.
  const answer = await ask(STEAM, { method: "POST", redirect: "manual", signal: AbortSignal.timeout(8000), body: new URLSearchParams({ ...f, "openid.mode": "check_authentication" }) });
  if (answer.status !== 200) return null;
  const lines = (await answer.text()).split("\n");
  return lines.includes(`ns:${NS}`) && lines.includes("is_valid:true") ? id : null;
}
