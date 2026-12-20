// Checks the built site (dist/). `--release` also refuses unfinished pages.
import { readFileSync, readdirSync } from "node:fs";
import path from "node:path";
import { checkBudgets } from "./checks/budgets.mjs";
import { checkInline } from "./checks/inline.mjs";
import { checkLinks } from "./checks/links.mjs";
import { checkPending } from "./checks/pending.mjs";
import { checkResources } from "./checks/resources.mjs";

const root = path.join(import.meta.dirname, "..", "dist");
const address = (file) => `/${path.relative(root, file).replaceAll("\\", "/")}`;
const files = new Map(
  readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.join(entry.parentPath, entry.name))
    .map((file) => [address(file), readFileSync(file)]),
);

const strict = process.argv.includes("--release");
const errors = [
  ...checkInline(files),
  ...checkLinks(files),
  ...checkResources(files),
  ...checkBudgets(files),
  ...checkPending(files, strict),
];
for (const error of errors) console.error(`error: ${error}`);
console.log(`${files.size} files checked, ${errors.length} error(s)`);
process.exitCode = errors.length ? 1 : 0;
