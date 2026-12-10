#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const MANIFESTS = [
  ["node/package.json", /^(  "version": ")[^"]*"/m],
  ["rust/Cargo.toml", /^(version = ")[^"]*"/m],
  ["python/pyproject.toml", /^(version = ")[^"]*"/m],
];

const git = (...args) => execFileSync("git", args, { cwd: REPO, encoding: "utf8" }).trim();

const tag = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*");
const messages = git("log", "--format=%B%x00", `${tag}..HEAD`).split("\0").map((m) => m.trim()).filter(Boolean);
if (!messages.length) process.exit(0);

const [major, minor, patch] = tag.slice(1).split(".").map(Number);
const breaking = messages.some((m) => /^\w+(\(.*\))?!:/.test(m) || /^BREAKING[ -]CHANGE:/m.test(m));
const feature = messages.some((m) => /^feat(\(.*\))?:/.test(m));
const next = breaking ? `${major + 1}.0.0` : feature ? `${major}.${minor + 1}.0` : `${major}.${minor}.${patch + 1}`;

for (const [file, pattern] of MANIFESTS) {
  const path = join(REPO, file);
  const text = readFileSync(path, "utf8");
  if (!pattern.test(text)) throw new Error(`No version field in ${file}`);
  writeFileSync(path, text.replace(pattern, `$1${next}"`));
}
console.log(next);
