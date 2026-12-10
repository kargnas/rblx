#!/usr/bin/env node
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");
const PTY_RUN = join(HERE, "pty_run.py");
const IMPLS = {
  node: ["node", [join(REPO, "node/bin/rblx.js")]],
  rust: [join(REPO, "rust/target/debug/rblx"), []],
  python: [join(REPO, "python/.venv/bin/rblx"), []],
};
const MODES = {
  pipe: { tty: false, env: {} },
  json: { tty: false, env: {}, flag: "--json" },
  tty16: { tty: true, env: {} },
  tty24: { tty: true, env: { COLORTERM: "truecolor" } },
  nocolor: { tty: true, env: { NO_COLOR: "1" } },
};
const ALL = Object.keys(MODES);
const TEXT = ["pipe", "tty24"];

const net = (name, args, opts = {}) => ({ name, args, code: 0, expect: [], modes: ["pipe", "json"], bucket: "main", gap: 2, serial: false, live: false, ...opts });
const local = (name, args, expect, code = 1) => net(name, args, { code, expect, modes: TEXT, bucket: "offline", gap: 0 });
const NO_USER = "nosuchuser_zz9qq";
const HELP = ["Usage: rblx"];
const PLACE = ["is not a place ID"];
const OUTFIT_ID = ["is not an outfit ID"];
const LIMIT = ["--limit must be"];
const USER_MISSING = ["No Roblox user matches"];
const GAME_MISSING = ["No Roblox game has"];

const CASES = [
  local("help-none", [], HELP),
  local("help-flag", ["--help"], HELP, 0),
  local("help-short", ["-h"], HELP, 0),
  local("version", ["--version"], [], 0),
  local("help-unknown-command", ["hello", "x"], HELP),
  local("help-avatar-no-arg", ["avatar"], HELP),
  local("help-avatar-two-args", ["avatar", "a", "b"], HELP),
  local("help-compare-one", ["compare", "a"], HELP),
  local("help-rank-no-by", ["rank", "a"], HELP),
  local("help-rank-no-users", ["rank", "--by", "value"], HELP),
  local("help-by-no-value", ["rank", "--by"], HELP),
  local("help-limit-no-value", ["catalog", "new", "--limit"], HELP),
  local("help-catalog-all", ["catalog", "trending", "--all"], HELP),
  local("help-unknown-flag", ["avatar", "x", "--nope"], HELP),
  local("help-user-json", ["user", "Roblox", "--json"], HELP),
  local("help-avatar-creator", ["avatar", "x", "--creator", "y"], HELP),
  local("usage-by", ["rank", "--by", "money", "a"], ["--by must be"]),
  local("usage-rank-11", ["rank", "--by", "value", ..."abcdefghijk"], ["at most 10 users"]),
  local("usage-catalog-list", ["catalog", "hot"], ["takes trending or new"]),
  local("usage-category", ["catalog", "new", "--category", "body"], ["--category must be"]),
  local("usage-limit-0", ["catalog", "new", "--limit", "0"], LIMIT),
  local("usage-limit-31", ["catalog", "new", "--limit", "31"], LIMIT),
  local("usage-limit-fraction", ["catalog", "new", "--limit", "1.5"], LIMIT),
  local("usage-limit-plus", ["catalog", "new", "--limit", "+5"], LIMIT),
  local("usage-limit-fullwidth", ["catalog", "new", "--limit", "５"], LIMIT),
  local("usage-game-word", ["game", "abc"], PLACE),
  local("usage-game-bad-url", ["game", "https://www.roblox.com/games/abc"], PLACE),
  local("usage-game-other-host", ["game", "https://evil.com/roblox.com/games/1"], PLACE),
  local("usage-game-suffix", ["game", "https://www.roblox.com/games/1x"], PLACE),
  local("usage-game-fullwidth", ["game", "１２３"], PLACE),
  local("usage-game-zero", ["game", "0"], PLACE),
  local("usage-game-huge", ["game", "9007199254740992"], PLACE),
  local("usage-passes-negative", ["passes", "-1"], PLACE),
  local("usage-outfit-zero", ["outfit", "0"], OUTFIT_ID),
  local("usage-outfit-huge", ["outfit", "99999999999999999999"], OUTFIT_ID),
  local("usage-outfit-word", ["outfit", "abc"], OUTFIT_ID),

  net("user", ["user", "Roblox"], { modes: ["pipe", "tty24", "nocolor"] }),
  net("presence", ["presence", "Roblox"], { modes: ALL }),
  net("avatar-limited", ["avatar", "Linkmon99"], { modes: ALL, gap: 6 }),
  net("avatar-small", ["avatar", "builderman"], { gap: 6 }),
  net("avatar-empty", ["avatar", "Toolbox"], { gap: 6 }),
  net("avatar-free-and-off-sale", ["avatar", "7000000000"], { modes: ["pipe", "json", "tty24"], gap: 6 }),
  net("avatar-flag-first", ["avatar", "--json", "builderman"], { modes: ["pipe"], gap: 6 }),
  net("avatar-missing", ["avatar", NO_USER], { code: 1, expect: USER_MISSING, modes: TEXT }),
  net("social", ["social", "CLARKY14"], { modes: ALL }),
  net("social-missing", ["social", NO_USER], { code: 1, expect: USER_MISSING, modes: TEXT }),
  net("compare", ["compare", "Linkmon99", "builderman"], { modes: ALL, gap: 10 }),
  net("compare-same", ["compare", "builderman", "builderman"], { gap: 10 }),
  net("compare-empty", ["compare", "Toolbox", "builderman"], { gap: 10 }),
  net("compare-long-name", ["compare", "7000000000", "builderman"], { modes: ["pipe"], expect: ["roblox_user_7000000000  R$"], gap: 10 }),
  net("compare-missing", ["compare", "builderman", NO_USER], { code: 1, expect: USER_MISSING, modes: TEXT, gap: 6 }),
  net("rank-value", ["rank", "--by", "value", "builderman", "Linkmon99", "Toolbox", NO_USER], { code: 1, expect: ["Linkmon99", NO_USER, "not-found"], modes: ["json"], gap: 10 }),
  net("rank-value-text", ["rank", "--by", "value", "builderman", "Linkmon99", "Toolbox", NO_USER], { code: 1, expect: ["Linkmon99", "Not found"], modes: ["pipe", "tty24", "nocolor", "tty16"], gap: 10 }),
  net("rank-followers", ["rank", "--by", "followers", "CLARKY14", "Lolsauce919", "pumpitloud"], { modes: ALL }),
  net("rank-friends-tie", ["rank", "--by", "friends", "Toolbox", "Roblox", "CLARKY14"]),
  net("game-quiet", ["game", "17346518"], { modes: ["pipe", "json", "tty24"] }),
  net("game-url", ["game", "https://www.roblox.com/games/920587237/Adopt-Me"], { modes: ALL, live: true }),
  net("game-missing", ["game", "1"], { code: 1, expect: GAME_MISSING, modes: TEXT }),
  net("game-hidden", ["game", "10497340"], { code: 1, expect: ["Roblox hides the game"], modes: TEXT }),
  net("passes", ["passes", "920587237"], { modes: ALL, live: true }),
  net("passes-none", ["passes", "17346518"], { expect: ["No game passes."], modes: TEXT }),
  net("badges", ["badges", "https://www.roblox.com/games/920587237/Adopt-Me?privateServerLinkCode=1"], { modes: ALL, live: true }),
  net("badges-none", ["badges", "17346518"], { expect: ["No badges."], modes: TEXT }),

  net("catalog-trending", ["catalog", "trending", "--limit", "3"], { modes: ALL, live: true, bucket: "catalog", gap: 16 }),
  net("catalog-new", ["catalog", "new", "--limit", "3"], { live: true, bucket: "catalog", gap: 16 }),
  net("catalog-creator", ["catalog", "new", "--creator", "Uplift Games", "--category", "accessories", "--limit", "5"], { live: true, bucket: "catalog", gap: 16 }),
  net("catalog-creator-empty", ["catalog", "new", "--creator", "uplift games", "--category", "animations"], { modes: ["pipe"], expect: ["No catalog items."], bucket: "catalog", gap: 20 }),
  net("catalog-creator-missing", ["catalog", "new", "--creator", "zzqq_no_such_creator_91"], { code: 1, expect: ["No Roblox user or group"], modes: TEXT, bucket: "catalog", gap: 20 }),
  net("catalog-trending-old", ["catalog", "trending", "--creator", "Roblox", "--category", "animations", "--limit", "30"], { modes: ["pipe"], live: true, bucket: "catalog", serial: true, gap: 31 }),

  net("outfits-all", ["outfits", "builderman", "--all"], { modes: ["pipe"], bucket: "outfits", serial: true, gap: 61 }),
  net("outfits-json", ["outfits", "builderman"], { modes: ["json"], bucket: "outfits", serial: true, gap: 61 }),
  net("outfits-empty", ["outfits", "Toolbox"], { modes: ["pipe"], bucket: "outfits", serial: true, gap: 61 }),
  net("outfit", ["outfit", "6505210781156933"], { bucket: "outfit", serial: true, gap: 61 }),
  net("outfit-missing", ["outfit", "99999999999999"], { code: 1, expect: ["No saved outfit has"], modes: ["pipe"], bucket: "outfit", serial: true, gap: 61 }),
];

const argv = process.argv.slice(2);
const implFlag = argv.find((arg) => arg.startsWith("--impls="));
const impls = implFlag ? implFlag.slice("--impls=".length).split(",") : Object.keys(IMPLS);
const OUT = join(tmpdir(), "rblx-parity", impls.join("-"));
const skipFlag = argv.find((arg) => arg.startsWith("--skip="));
const skips = skipFlag ? skipFlag.slice("--skip=".length).split(",") : [];
const filters = argv.filter((arg) => !arg.startsWith("--"));
const cases = CASES.filter(
  (k) => (!filters.length || filters.some((f) => k.name.startsWith(f))) && !skips.some((s) => k.name.startsWith(s)),
);

const sleep = (seconds) => new Promise((done) => setTimeout(done, seconds * 1000));
const log = (line) => console.log(`${new Date().toISOString().slice(11, 19)} ${line}`);

function charWidth(cp) {
  if ((cp >= 0x300 && cp <= 0x36f) || (cp >= 0x200b && cp <= 0x200f) || (cp >= 0xfe00 && cp <= 0xfe0f)) return 0;
  const wide =
    (cp >= 0x1100 && cp <= 0x115f) || (cp >= 0x2e80 && cp <= 0xa4cf) || (cp >= 0xac00 && cp <= 0xd7a3) ||
    (cp >= 0xf900 && cp <= 0xfaff) || (cp >= 0xfe30 && cp <= 0xfe4f) || (cp >= 0xff00 && cp <= 0xff60) ||
    (cp >= 0xffe0 && cp <= 0xffe6) || (cp >= 0x1f300 && cp <= 0x1f64f) || (cp >= 0x1f680 && cp <= 0x1f6ff) ||
    (cp >= 0x1f900 && cp <= 0x1faff) || (cp >= 0x20000 && cp <= 0x3fffd);
  return wide ? 2 : 1;
}

const width = (text) => [...text].reduce((sum, ch) => sum + charWidth(ch.codePointAt(0)), 0);

function run(impl, args, mode) {
  const [cmd, prefix] = IMPLS[impl];
  const env = { ...process.env };
  delete env.NO_COLOR;
  delete env.COLORTERM;
  Object.assign(env, mode.env);
  const full = [...prefix, ...args, ...(mode.flag ? [mode.flag] : [])];
  const [file, list] = mode.tty ? ["uv", ["run", "--no-project", "--quiet", "python", PTY_RUN, cmd, ...full]] : [cmd, full];
  return new Promise((done) => {
    const child = spawn(file, list, { env, stdio: ["ignore", "pipe", "pipe"] });
    const out = [];
    const err = [];
    child.stdout.on("data", (chunk) => out.push(chunk));
    child.stderr.on("data", (chunk) => err.push(chunk));
    child.on("close", (code) => done({ impl, out: Buffer.concat(out), err: Buffer.concat(err), code }));
  });
}

const text = (r) => r.out.toString() + r.err.toString();
const limited = (r) => /HTTP 429|Slow down/.test(text(r));
const same = (rs) => rs.every((r) => r.code === rs[0].code && r.out.equals(rs[0].out) && r.err.equals(rs[0].err));

async function retrying(impl, k, mode) {
  for (let attempt = 1; ; attempt++) {
    const r = await run(impl, k.args, MODES[mode]);
    if (!limited(r) || attempt === 4) return r;
    log(`wait  ${k.name} ${mode} ${impl}: rate limited`);
    await sleep(61);
  }
}

async function concurrent(k, mode) {
  for (let attempt = 1; ; attempt++) {
    const rs = await Promise.all(impls.map((impl) => run(impl, k.args, MODES[mode])));
    if (rs.some(limited) && attempt < 4) {
      log(`wait  ${k.name} ${mode}: rate limited`);
      await sleep(61);
      continue;
    }
    if (!same(rs) && attempt === 1) {
      await sleep(3);
      continue;
    }
    return rs;
  }
}

async function serial(k, mode) {
  const rs = [];
  for (const [index, impl] of impls.entries()) {
    if (index) await sleep(k.gap);
    rs.push(await retrying(impl, k, mode));
  }
  return rs;
}

function firstDifference(a, b) {
  const left = text(a).split("\n");
  const right = text(b).split("\n");
  for (let i = 0; i < Math.max(left.length, right.length); i++) {
    if (left[i] !== right[i]) return `line ${i + 1}\n      ${a.impl}: ${JSON.stringify(left[i])}\n      ${b.impl}: ${JSON.stringify(right[i])}`;
  }
  return `exit ${a.impl}=${a.code} ${b.impl}=${b.code}`;
}

const failures = [];
const drifts = [];
let passes = 0;
const flat = (s) => s.replace(/\x1b\[[0-9;]*m/g, "").replace(/[^A-Za-z0-9]+/g, " ");
const digitless = (r) => text(r).replace(/[0-9]/g, "0");

function save(k, mode, rs) {
  mkdirSync(OUT, { recursive: true });
  for (const r of rs) {
    const base = join(OUT, `${k.name}.${mode}.${r.impl}`);
    writeFileSync(`${base}.out`, r.out);
    writeFileSync(`${base}.err`, r.err);
    writeFileSync(`${base}.code`, `${r.code}\n`);
  }
}

async function check(k, mode) {
  const rs = await (k.serial ? serial(k, mode) : concurrent(k, mode));
  const problems = [];
  const drifted = !same(rs) && k.live && rs.every((r) => r.code === rs[0].code && digitless(r) === digitless(rs[0]));
  if (!same(rs) && !drifted) {
    const odd = rs.find((r) => r.code !== rs[0].code || !r.out.equals(rs[0].out) || !r.err.equals(rs[0].err));
    problems.push(`outputs differ, ${firstDifference(rs[0], odd)}`);
  }
  if (rs[0].code !== k.code) problems.push(`exit ${rs[0].code}, expected ${k.code}`);
  const missing = k.expect.filter((s) => !flat(text(rs[0])).includes(flat(s)));
  if (missing.length) problems.push(`output lacks ${missing.map((s) => JSON.stringify(s)).join(", ")}`);
  if (mode === "pipe") {
    const wide = text(rs[0]).split("\n").filter((line) => width(line) > 80 && !line.includes("https://"));
    if (wide.length) problems.push(`${wide.length} lines over 80 columns, first: ${JSON.stringify(wide[0])}`);
  }
  if (!problems.length) {
    passes++;
    if (drifted) {
      save(k, mode, rs);
      drifts.push(`${k.name} ${mode}`);
    }
    log(`${drifted ? "DRIFT" : "PASS "} ${k.name} ${mode}`);
    return;
  }
  save(k, mode, rs);
  failures.push(`${k.name} ${mode}`);
  log(`FAIL  ${k.name} ${mode}\n    ${problems.join("\n    ")}`);
}

if (impls.includes("rust")) execFileSync("cargo", ["build", "--quiet", "--manifest-path", join(REPO, "rust/Cargo.toml")], { stdio: "inherit" });
if (impls.includes("python")) {
  execFileSync("uv", ["venv", "--quiet", "--allow-existing", join(REPO, "python/.venv")], { stdio: "inherit" });
  execFileSync("uv", ["pip", "install", "--quiet", "--python", join(REPO, "python/.venv/bin/python"), "-e", join(REPO, "python")], { stdio: "inherit" });
}

const buckets = new Map();
for (const k of cases) buckets.set(k.bucket, [...(buckets.get(k.bucket) ?? []), k]);
await Promise.all(
  [...buckets.values()].map(async (list) => {
    for (const k of list) {
      for (const mode of k.modes) {
        await check(k, mode);
        await sleep(k.gap);
      }
    }
  }),
);

console.log(`\n${passes} passed, ${failures.length} failed (implementations: ${impls.join(", ")})`);
if (drifts.length) console.log(`Passed with only numbers differing (live data), outputs in ${OUT}:\n  ${drifts.join("\n  ")}`);
if (failures.length) {
  console.log(`Outputs of failed checks: ${OUT}`);
  for (const f of failures) console.log(`  ${f}`);
  process.exit(1);
}
