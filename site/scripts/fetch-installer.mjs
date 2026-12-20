// Puts the installer of release.json in the built site, and tells nginx where /download leads:
//   node scripts/fetch-installer.mjs <site folder> <nginx file to write>
// Any difference with release.json stops the build: the previous site stays online.
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const [siteFolder, nginxFile] = process.argv.slice(2);
if (!siteFolder || !nginxFile) throw new Error("usage: fetch-installer.mjs <site folder> <nginx file>");

const { version, file, sha256, size } = JSON.parse(
  await readFile(path.join(import.meta.dirname, "..", "release.json"), "utf8"),
);
// Both end up in an address and in the configuration of the server.
if (!/^\d+\.\d+\.\d+$/.test(version) || file !== `Anyvox_${version}_x64-setup.exe`) {
  throw new Error(`unexpected version or file name in release.json: ${version}, ${file}`);
}

const address = `https://github.com/Hotman75/anyvox/releases/download/v${version}/${file}`;
const answer = await fetch(address, { signal: AbortSignal.timeout(120_000) });
if (!answer.ok) throw new Error(`${address}: status ${answer.status}`);
const installer = Buffer.from(await answer.arrayBuffer());

const found = createHash("sha256").update(installer).digest("hex");
if (installer.length !== size) throw new Error(`${file}: ${installer.length} bytes, expected ${size}`);
if (found !== sha256) throw new Error(`${file}: SHA-256 is ${found}, expected ${sha256}`);

await mkdir(path.join(siteFolder, "dl"), { recursive: true });
await writeFile(path.join(siteFolder, "dl", file), installer);
await writeFile(nginxFile, `return 302 /dl/${file};\n`);
console.log(`${file}: ${size} bytes, SHA-256 as expected`);
