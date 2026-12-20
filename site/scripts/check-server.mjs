// Checks a running server of the site: node scripts/check-server.mjs http://127.0.0.1:8080
import { request } from "node:http";

const base = process.argv[2];
if (!base) throw new Error("usage: check-server.mjs <address>");

const YEAR = "public, max-age=31536000, immutable";
const SECURITY = [
  "content-security-policy",
  "strict-transport-security",
  "x-content-type-options",
  "referrer-policy",
  "permissions-policy",
];

// node:http rather than fetch: it keeps duplicate headers and lets us set Host.
function get(address, headers = {}) {
  return new Promise((resolve, reject) => {
    request(new URL(address, base), { headers }, (response) => {
      let body = "";
      response.on("data", (chunk) => (body += chunk));
      response.on("end", () => resolve({ status: response.statusCode, headers: response.headersDistinct, body }));
    })
      .on("error", reject)
      .end();
  });
}

// Addresses come from the page being served: another build may name its files differently.
const { body: homePage } = await get("/en/");
const linked = (pattern) => {
  const [address] = homePage.match(pattern) ?? [];
  if (!address) throw new Error(`nothing like ${pattern} in /en/`);
  return address;
};

const language = (value) => ({ "accept-language": value });
const home = (to, value) => ["/", { status: 302, location: to, cache: "no-store" }, value ? language(value) : {}];
const gzip = { "accept-encoding": "gzip" };

const CASES = [
  home("/en/"),
  home("/fr/", "fr-FR,fr;q=0.9,en;q=0.8"),
  home("/fr/", "fr"),
  home("/fr/", "de-DE,de;q=0.9,fr;q=0.8,en;q=0.7"),
  home("/en/", "en-US,en;q=0.9,fr;q=0.8"),
  home("/en/", "de-DE,en;q=0.8,fr;q=0.7"),
  home("/en/", "de-DE,de;q=0.9"),
  home("/en/", "frr"),
  ["/fr/", { status: 200, cache: "no-cache", type: "text/html; charset=utf-8", encoding: "gzip" }, gzip],
  ["/en/gemini-key/", { status: 200, cache: "no-cache" }],
  ["/fr", { status: 301, location: "/fr/" }],
  ["/download", { status: 302, location: "https://github.com/Hotman75/anyvox/releases", cache: "no-store" }],
  ["/missing", { status: 404, cache: "no-cache", type: "text/html; charset=utf-8" }],
  ["/_astro/missing.css", { status: 404, cache: "no-cache" }],
  ["/_astro/", { status: 403, cache: "no-cache" }],
  ["/robots.txt", { status: 200, cache: "no-cache" }],
  [linked(/\/_astro\/[^"\s]+\.css/), { status: 200, cache: YEAR, encoding: "gzip" }, gzip],
  [linked(/\/_astro\/[^"\s]+\.woff2/), { status: 200, cache: YEAR, type: "font/woff2" }],
  [linked(/\/waves\/[^"\s]+\.svg/), { status: 200, cache: YEAR, type: "image/svg+xml" }],
  ["/fr/?a=1", { status: 301, location: "https://anyvox.app/fr/?a=1" }, { host: "www.anyvox.app" }],
];

const NAMES = { cache: "cache-control", type: "content-type", encoding: "content-encoding", location: "location" };
const errors = [];
for (const [address, { status, ...expected }, headers] of CASES) {
  const answer = await get(address, headers);
  const label = `${address} ${JSON.stringify(headers ?? {})}`;
  if (answer.status !== status) errors.push(`${label}: status ${answer.status}, expected ${status}`);
  for (const [key, value] of Object.entries(expected)) {
    const found = answer.headers[NAMES[key]]?.join(" | ");
    if (found !== value) errors.push(`${label}: ${NAMES[key]} is ${found}, expected ${value}`);
  }
  for (const name of SECURITY) {
    const count = answer.headers[name]?.length ?? 0;
    if (count !== 1) errors.push(`${label}: ${name} sent ${count} time(s)`);
  }
}
for (const error of errors) console.error(`error: ${error}`);
console.log(`${CASES.length} requests checked, ${errors.length} error(s)`);
process.exitCode = errors.length ? 1 : 0;
