// Checks a running server of the site: node scripts/check-server.mjs http://127.0.0.1:8080
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { request } from "node:http";
import path from "node:path";

const base = process.argv[2];
if (!base) throw new Error("usage: check-server.mjs <address>");

const release = JSON.parse(readFileSync(path.join(import.meta.dirname, "..", "release.json"), "utf8"));
const INSTALLER = `/dl/${release.file}`;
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
      const chunks = [];
      response.on("data", (chunk) => chunks.push(chunk));
      response.on("end", () => {
        const { statusCode: status, headersDistinct } = response;
        resolve({ status, headers: headersDistinct, body: Buffer.concat(chunks) });
      });
    })
      .on("error", reject)
      .end();
  });
}

// Addresses come from the page being served: another build may name its files differently.
const homePage = (await get("/en/")).body.toString();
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
  ["/download", { status: 302, location: INSTALLER, cache: "no-store" }],
  [INSTALLER, { status: 200, cache: YEAR, type: "application/octet-stream", sha256: release.sha256 }],
  ["/dl/missing.exe", { status: 404, cache: "no-cache" }],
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
for (const [address, { status, sha256, ...expected }, headers] of CASES) {
  const answer = await get(address, headers);
  const label = `${address} ${JSON.stringify(headers ?? {})}`;
  if (answer.status !== status) errors.push(`${label}: status ${answer.status}, expected ${status}`);
  if (sha256 && createHash("sha256").update(answer.body).digest("hex") !== sha256) {
    errors.push(`${label}: not the file of release.json`);
  }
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
