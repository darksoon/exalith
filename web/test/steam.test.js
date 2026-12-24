import assert from "node:assert/strict";
import { test } from "node:test";
import { steamId, steamUrl } from "../steam.js";

const origin = "https://exalith.example";
const now = Date.parse("2026-12-24T20:00:00Z");
const good = {
  "openid.ns": "http://specs.openid.net/auth/2.0", "openid.mode": "id_res", "openid.op_endpoint": "https://steamcommunity.com/openid/login",
  "openid.claimed_id": "https://steamcommunity.com/openid/id/76561197960287930", "openid.identity": "https://steamcommunity.com/openid/id/76561197960287930",
  "openid.return_to": `${origin}/auth/steam?state=abc`, "openid.response_nonce": "2026-12-24T19:59:30Zxyz", "openid.assoc_handle": "1",
  "openid.signed": "signed,op_endpoint,claimed_id,identity,return_to,response_nonce,assoc_handle", "openid.sig": "x",
};
const yes = "ns:http://specs.openid.net/auth/2.0\nis_valid:true\n";
function attempt(change = {}, { answer = yes, status = 200, more = "" } = {}) {
  const asked = [];
  const url = new URL(`${origin}/auth/steam?${new URLSearchParams({ state: "abc", ...good, ...change })}${more}`);
  const ask = async (to, init) => (asked.push([to, init.body.get("openid.mode")]), new Response(answer, { status }));
  return steamId(url, "abc", { ask, now }).then((id) => ({ id, asked }));
}

test("echte Antwort: Steam wird an der festen Adresse gefragt", async () => {
  assert.deepEqual(await attempt(), { id: "76561197960287930", asked: [["https://steamcommunity.com/openid/login", "check_authentication"]] });
  assert.equal(new URL(steamUrl(origin, "abc")).searchParams.get("openid.return_to"), good["openid.return_to"]);
});

test("Gefälschtes wird abgelehnt, ohne Steam zu fragen", async () => {
  for (const change of [
    { "openid.op_endpoint": "https://evil.example/openid" }, { "openid.claimed_id": "https://steamcommunity.com.evil.example/openid/id/76561197960287930" },
    { "openid.claimed_id": "https://steamcommunity.com/openid/id/76561197960287931" }, { "openid.return_to": "https://evil.example/auth/steam?state=abc" },
    { "openid.return_to": `${origin}/auth/steam?state=other` }, { "openid.mode": "cancel" }, { "openid.signed": "claimed_id" },
    { "openid.response_nonce": "2026-12-24T19:00:00Zxyz" }, { "openid.response_nonce": "kaputt" }, { "openid.ns": "x" },
  ]) assert.deepEqual(await attempt(change), { id: null, asked: [] }, JSON.stringify(change));
  assert.deepEqual(await attempt({}, { more: "&openid.identity=x" }), { id: null, asked: [] });
});

test("nur ein klares Ja von Steam zählt", async () => {
  for (const answer of [{ answer: yes.replace("true", "false") }, { answer: "is_valid:true-ish" }, { answer: yes, status: 302 }, { answer: "" }]) assert.equal((await attempt({}, answer)).id, null);
});
