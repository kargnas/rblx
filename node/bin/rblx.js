#!/usr/bin/env node
import { readFileSync } from "node:fs";

const HELP = `Usage: rblx <command> [args]

Commands:
  user <name>              Look up a Roblox user by username
  avatar <name|userId>     Show the avatar image and worn items
  presence <name|userId>   Show online status and current game

Options:
  --json        Print JSON (avatar, presence)
  --version     Show the version
  -h, --help    Show this help`;

const GROUPS = ["clothing", "accessories", "face", "body", "animations", "other"];
const GROUP_BY_TYPE = {
  clothing: ["TShirt", "Shirt", "Pants", "TShirtAccessory", "ShirtAccessory", "PantsAccessory", "JacketAccessory", "SweaterAccessory", "ShortsAccessory", "LeftShoeAccessory", "RightShoeAccessory", "DressSkirtAccessory"],
  accessories: ["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory"],
  face: ["Face", "EyebrowAccessory", "EyelashAccessory"],
  body: ["Head", "DynamicHead", "Torso", "RightArm", "LeftArm", "LeftLeg", "RightLeg"],
};
const RESALE_RESTRICTIONS = ["Limited", "LimitedUnique", "Collectible"];
const PRESENCE_STATUS = ["offline", "online", "in-game", "in-studio", "invisible"];

const WIDTH = 80;
const KV_LABEL = 14;
const PRICE_END = 61;
const DOLL_COLUMN = 16;
const FACE_COLUMN = 9;
const PALETTE = {
  blue: [[0, 162, 255], 94],
  green: [[2, 183, 87], 32],
  orange: [[246, 136, 2], 33],
  gray: [[138, 141, 145], 90],
  red: [[229, 72, 77], 31],
  magenta: [[168, 85, 247], 35],
  cyan: [[34, 184, 207], 36],
};
const STATUS_LOOK = {
  offline: ["Offline", "(- -)", "gray"],
  online: ["Online", "(o o)", "blue"],
  "in-game": ["In game", "(^ ^)", "green"],
  "in-studio": ["In Studio", "(> <)", "orange"],
  invisible: ["Invisible", "(- -)", "gray"],
  unknown: ["Unknown", "(? ?)", "gray"],
};
const OFFLINE_NOTE = "Without signing in, Roblox reports most players as offline.";
const HIDDEN_NOTE = "Roblox hides the game from signed-out requests.";
const SLOTS = [
  ["Head", "cyan", ["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "EyebrowAccessory", "EyelashAccessory", "Face", "Head", "DynamicHead"]],
  ["Torso", "green", ["TShirt", "Shirt", "TShirtAccessory", "ShirtAccessory", "JacketAccessory", "SweaterAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory", "Torso", "LeftArm", "RightArm"]],
  ["Hands", "orange", ["Gear"]],
  ["Legs", "blue", ["Pants", "PantsAccessory", "ShortsAccessory", "DressSkirtAccessory", "LeftShoeAccessory", "RightShoeAccessory", "LeftLeg", "RightLeg"]],
  ["Moves", "magenta", []],
  ["Other", "gray", []],
];
const MOVES_SLOT = 4;
const OTHER_SLOT = 5;
const DOLL = [
  ["    .--.    ", 0, ""],
  ["   ( oo )   ", 0, "1"],
  ["    `--`    ", 0, ""],
  ["  .-|  |-.  ", 1, ""],
  [" /  |  |  \\ ", 1, "2"],
  ["/   |__|   \\", 1, ""],
  ["o   |  |   o", 2, "3"],
  ["    |  |    ", 3, ""],
  ["    |  |    ", 3, "4"],
  ["   _|  |_   ", 3, ""],
  ["  ~ moves ~ ", 4, "5"],
];
const PRICE_STYLE = { "for sale": "b", resale: "b magenta", free: "green", "off sale": "gray", unknown: "d" };
const PRICE_MARK = { resale: "*1", unknown: "*2" };
const FOOTNOTES = [
  ["resale", "*1 Limited item, sold only by resellers. The price is the lowest resale price."],
  ["unknown", "*2 Roblox returned no price for this item."],
];
const ERROR_LOOK = {
  "not-found": ["(? ?)", "Not found"],
  "rate-limit": ["(x x)", "Slow down"],
  network: ["(x x)", "No connection"],
  http: ["(x x)", "Roblox error"],
  invalid: ["(x x)", "Roblox error"],
};
const STATUS_PAGE_FIX = "Check whether Roblox is down: https://status.roblox.com";

class CliError extends Error {
  constructor(kind, message, extra = {}) {
    super(message);
    Object.assign(this, { kind }, extra);
  }
}

async function send(url, init) {
  try {
    return await fetch(url, init);
  } catch (err) {
    throw new CliError("network", `Network error: ${err.cause?.message ?? err.message}`);
  }
}

async function api(url, body) {
  const init = {
    method: body ? "POST" : "GET",
    headers: { "Content-Type": "application/json" },
    body: body && JSON.stringify(body),
  };
  let res = await send(url, init);
  const csrfToken = res.headers.get("x-csrf-token");
  if (res.status === 403 && csrfToken) {
    res = await send(url, { ...init, headers: { ...init.headers, "x-csrf-token": csrfToken } });
  }
  if (res.status === 429) throw new CliError("rate-limit", "Roblox is getting too many requests (HTTP 429).");
  if (!res.ok) throw new CliError("http", `Roblox API returned HTTP ${res.status}.`, { status: res.status });
  try {
    return await res.json();
  } catch (err) {
    throw new CliError("invalid", `Invalid response from Roblox API: ${err.message}`);
  }
}

const notFound = (input) => new CliError("not-found", `No Roblox user matches "${input}".`, { input });

async function lookupUser(name) {
  const { data } = await api("https://users.roblox.com/v1/usernames/users", {
    usernames: [name],
    excludeBannedUsers: false,
  });
  if (!data?.length) throw notFound(name);
  return data[0];
}

async function resolveUser(input) {
  if (!/^\d+$/.test(input)) return lookupUser(input);
  try {
    return await api(`https://users.roblox.com/v1/users/${input}`);
  } catch (err) {
    if (err.status === 404) throw notFound(input);
    throw err;
  }
}

function groupOf(assetType) {
  const group = GROUPS.find((g) => GROUP_BY_TYPE[g]?.includes(assetType));
  if (group) return group;
  return assetType.endsWith("Animation") ? "animations" : "other";
}

function priceOf(detail) {
  if (!detail) return { priceStatus: "unknown", price: null };
  if (detail.priceStatus === "Free") return { priceStatus: "free", price: null };
  if (detail.isOffSale || detail.priceStatus === "Off Sale") {
    const resellable = detail.itemRestrictions?.some((r) => RESALE_RESTRICTIONS.includes(r));
    if (resellable && detail.lowestResalePrice > 0) return { priceStatus: "resale", price: detail.lowestResalePrice };
    return { priceStatus: "off sale", price: null };
  }
  if (typeof detail.price === "number") {
    return detail.price === 0 ? { priceStatus: "free", price: null } : { priceStatus: "for sale", price: detail.price };
  }
  return { priceStatus: "unknown", price: null };
}

async function avatar(input) {
  const user = await resolveUser(input);
  const av = await api(`https://avatar.roblox.com/v1/users/${user.id}/avatar`);
  const thumb = await api(`https://thumbnails.roblox.com/v1/users/avatar?userIds=${user.id}&size=420x420&format=Png`);
  const details = new Map();
  if (av.assets.length) {
    const { data } = await api("https://catalog.roblox.com/v1/catalog/items/details", {
      items: av.assets.map((a) => ({ itemType: "Asset", id: a.id })),
    });
    for (const item of data) details.set(item.id, item);
  }
  const items = av.assets
    .map((a) => ({
      group: groupOf(a.assetType.name),
      assetId: a.id,
      name: a.name,
      assetType: a.assetType.name,
      ...priceOf(details.get(a.id)),
      catalogUrl: `https://www.roblox.com/catalog/${a.id}`,
    }))
    .sort((a, b) => GROUPS.indexOf(a.group) - GROUPS.indexOf(b.group));
  const image = thumb.data?.[0];
  return {
    user: { id: user.id, name: user.name, displayName: user.displayName },
    avatarType: av.playerAvatarType,
    imageUrl: image?.state === "Completed" && image.imageUrl ? image.imageUrl : null,
    scales: av.scales,
    bodyColors: av.bodyColors,
    items,
  };
}

async function presence(input) {
  const user = await resolveUser(input);
  const { userPresences } = await api("https://presence.roblox.com/v1/presence/users", { userIds: [user.id] });
  const p = userPresences[0];
  return {
    user: { id: user.id, name: user.name, displayName: user.displayName },
    status: PRESENCE_STATUS[p.userPresenceType] ?? "unknown",
    lastLocation: p.lastLocation || null,
    placeId: p.placeId,
    universeId: p.universeId,
    gameId: p.gameId,
    placeUrl: p.placeId ? `https://www.roblox.com/games/${p.placeId}` : null,
    detailsHidden: !p.placeId,
  };
}

function terminal(stream) {
  const tty = Boolean(stream.isTTY);
  return {
    art: tty,
    color: tty && !process.env.NO_COLOR,
    truecolor: ["truecolor", "24bit"].includes(process.env.COLORTERM),
  };
}

function paint(term, text, style) {
  if (!term.color || !text) return text;
  const codes = style.split(" ").map((token) => {
    if (token === "b") return "1";
    if (token === "d") return "2";
    const [rgb, basic] = PALETTE[token];
    return term.truecolor ? `38;2;${rgb.join(";")}` : String(basic);
  });
  return `\x1b[${codes.join(";")}m${text}\x1b[0m`;
}

function charWidth(cp) {
  if ((cp >= 0x300 && cp <= 0x36f) || (cp >= 0x200b && cp <= 0x200f) || (cp >= 0xfe00 && cp <= 0xfe0f)) return 0;
  const wide =
    (cp >= 0x1100 && cp <= 0x115f) || (cp >= 0x2e80 && cp <= 0xa4cf) || (cp >= 0xac00 && cp <= 0xd7a3) ||
    (cp >= 0xf900 && cp <= 0xfaff) || (cp >= 0xfe30 && cp <= 0xfe4f) || (cp >= 0xff00 && cp <= 0xff60) ||
    (cp >= 0xffe0 && cp <= 0xffe6) || (cp >= 0x1f300 && cp <= 0x1f64f) || (cp >= 0x1f680 && cp <= 0x1f6ff) ||
    (cp >= 0x1f900 && cp <= 0x1faff) || (cp >= 0x20000 && cp <= 0x3fffd);
  return wide ? 2 : 1;
}

function width(text) {
  let total = 0;
  for (const ch of text) total += charWidth(ch.codePointAt(0));
  return total;
}

const padEnd = (text, size) => text + " ".repeat(Math.max(0, size - width(text)));

function wrap(text, max) {
  const lines = [];
  let current = "";
  for (let word of text.split(" ")) {
    while (width(word) > max) {
      if (current) lines.push(current);
      current = "";
      let head = "";
      for (const ch of word) {
        if (head && width(head + ch) > max) break;
        head += ch;
      }
      lines.push(head);
      word = word.slice(head.length);
    }
    if (!current) current = word;
    else if (width(current) + 1 + width(word) <= max) current += ` ${word}`;
    else {
      lines.push(current);
      current = word;
    }
  }
  lines.push(current);
  return lines;
}

const thousands = (n) => String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");

function percentEncode(text) {
  return Array.from(new TextEncoder().encode(text), (byte) => {
    const ch = String.fromCharCode(byte);
    return /[A-Za-z0-9\-_.~]/.test(ch) ? ch : `%${byte.toString(16).toUpperCase().padStart(2, "0")}`;
  }).join("");
}

function titleRule(term, user) {
  const title = `${user.displayName} (@${user.name})`;
  const fill = "━".repeat(Math.max(0, WIDTH - 4 - width(title)));
  return `${paint(term, "━━", "d")} ${paint(term, title, "b")} ${paint(term, fill, "d")}`;
}

const kv = (term, label, value) => paint(term, padEnd(label, KV_LABEL), "d") + value;

function withFace(term, face, style, lines, pointer) {
  const figure = [" .---. ", ` ${face} `, " '---' "];
  const out = [];
  for (let i = 0; i < Math.max(figure.length, lines.length); i++) {
    const line = lines[i] ?? "";
    if (i >= figure.length) out.push(line && " ".repeat(FACE_COLUMN) + line);
    else if (line) out.push(paint(term, figure[i], style) + (pointer && i === 1 ? " -" : "  ") + line);
    else out.push(paint(term, figure[i].trimEnd(), style));
  }
  return out;
}

function bubble(term, label, labelStyle, rest) {
  const lines = wrap(rest ? `${label}  ${rest}` : label, WIDTH - FACE_COLUMN - 4);
  const inner = Math.max(...lines.map(width));
  const edge = "-".repeat(inner + 2);
  const bar = paint(term, "|", "d");
  return [
    paint(term, `.${edge}.`, "d"),
    ...lines.map((line, i) => {
      const body = i === 0 ? paint(term, label, labelStyle) + line.slice(label.length) : line;
      return `${bar} ${body}${" ".repeat(inner - width(line))} ${bar}`;
    }),
    paint(term, `'${edge}'`, "d"),
  ];
}

function renderUser(term, user) {
  const rows = [
    kv(term, "User ID", String(user.id)),
    kv(term, "Username", user.name),
    kv(term, "Display name", user.displayName),
    kv(term, "Verified", user.hasVerifiedBadge ? "Yes" : "No"),
    kv(term, "Profile", paint(term, `https://www.roblox.com/users/${user.id}/profile`, "cyan")),
  ];
  return [titleRule(term, user), ...(term.art ? withFace(term, "(o o)", "cyan", rows, false) : rows)];
}

function slotOf(assetType) {
  const index = SLOTS.findIndex(([, , types]) => types.includes(assetType));
  if (index >= 0) return index;
  return assetType.endsWith("Animation") ? MOVES_SLOT : OTHER_SLOT;
}

function priceLabel(item) {
  if (item.priceStatus === "for sale" || item.priceStatus === "resale") return `R$ ${thousands(item.price)}`;
  if (item.priceStatus === "free") return "Free";
  if (item.priceStatus === "off sale") return "Off sale";
  return "Unknown";
}

function itemRows(term, item, last) {
  const [branch, stem] = (last ? ["└─ ", "   "] : ["├─ ", "│  "]).map((glyph) => paint(term, glyph, "d"));
  const price = priceLabel(item);
  const mark = PRICE_MARK[item.priceStatus];
  const [first, ...rest] = wrap(item.name, PRICE_END - 7 - width(price));
  const dots = ".".repeat(PRICE_END - 5 - width(first) - width(price));
  return [
    `${branch}${first} ${paint(term, dots, "d")} ${paint(term, price, PRICE_STYLE[item.priceStatus] ?? "d")}${mark ? ` ${paint(term, mark, "d")}` : ""}`,
    ...rest.map((line) => stem + line),
    stem + paint(term, item.catalogUrl, "d"),
  ];
}

function treePane(term, slots) {
  const pane = [];
  slots.forEach(([name, color, items], index) => {
    if (!items.length) return;
    if (pane.length) pane.push("");
    pane.push(`${paint(term, `${index + 1} ${name}`, `b ${color}`)} ${paint(term, `(${items.length})`, "d")}`);
    items.forEach((item, i) => pane.push(...itemRows(term, item, i === items.length - 1)));
  });
  if (!pane.length) pane.push("No worn items.");
  return pane;
}

function besideDoll(term, slots, pane) {
  const out = [];
  for (let i = 0; i < Math.max(DOLL.length, pane.length); i++) {
    const line = pane[i] ?? "";
    if (i >= DOLL.length) {
      out.push(line && " ".repeat(DOLL_COLUMN) + line);
      continue;
    }
    const [figure, slot, mark] = DOLL[i];
    const style = slots[slot][2].length ? slots[slot][1] : "d";
    const marker = mark && ` ${paint(term, mark, `b ${style}`)}`;
    if (line) out.push(paint(term, figure, style) + (marker || "  ") + "  " + line);
    else out.push(marker ? paint(term, figure, style) + marker : paint(term, figure.trimEnd(), style));
  }
  return out;
}

function renderAvatar(term, result) {
  const lines = [
    titleRule(term, result.user),
    kv(term, "User ID", String(result.user.id)),
    kv(term, "Avatar type", result.avatarType),
    kv(term, "Worn items", String(result.items.length)),
  ];
  if (result.imageUrl) lines.push(paint(term, "Avatar image", "d"), paint(term, result.imageUrl, "cyan"));
  else lines.push(kv(term, "Avatar image", "(not available)"));
  lines.push("");
  const slots = SLOTS.map(([name, color]) => [name, color, []]);
  for (const item of result.items) slots[slotOf(item.assetType)][2].push(item);
  const pane = treePane(term, slots);
  lines.push(...(term.art ? besideDoll(term, slots, pane) : pane));
  const notes = FOOTNOTES.filter(([status]) => result.items.some((item) => item.priceStatus === status));
  if (notes.length) lines.push(paint(term, "─".repeat(WIDTH), "d"), ...notes.map(([, note]) => paint(term, note, "d")));
  return lines;
}

function renderPresence(term, result) {
  const [label, face, color] = STATUS_LOOK[result.status];
  const location = result.status === "offline" ? null : result.lastLocation;
  const lines = [titleRule(term, result.user)];
  if (term.art) {
    const artLabel = result.status === "offline" ? `z z z  ${label}` : label;
    lines.push(...withFace(term, face, color, bubble(term, artLabel, `b ${color}`, location), true));
    if (result.placeUrl) lines.push(" ".repeat(FACE_COLUMN) + paint(term, result.placeUrl, "cyan"));
  } else {
    lines.push(kv(term, "Status", label));
    if (location) lines.push(kv(term, "Location", location));
    if (result.placeUrl) lines.push(kv(term, "Place", result.placeUrl));
  }
  const note = result.status === "offline" ? OFFLINE_NOTE : result.detailsHidden ? HIDDEN_NOTE : null;
  if (note) lines.push(paint(term, `Note: ${note}`, "d"));
  return lines;
}

function fixesFor(err) {
  if (err.kind === "not-found") {
    return [
      "Check the spelling of the username or user ID.",
      "Use the username (after the @), not the display name.",
      `Search on the website:\nhttps://www.roblox.com/search/users?keyword=${percentEncode(err.input)}`,
    ];
  }
  if (err.kind === "rate-limit") return ["Wait about a minute, then run the same command again."];
  if (err.kind === "network") return ["Check your internet connection.", STATUS_PAGE_FIX];
  return ["Try again in a few minutes.", STATUS_PAGE_FIX];
}

function renderError(term, err) {
  const [face, label] = ERROR_LOOK[err.kind];
  const head = term.art
    ? withFace(term, face, "red", bubble(term, label, "b red", err.message), true)
    : wrap(`Error: ${err.message}`, WIDTH);
  const fixes = fixesFor(err).flatMap((fix, i) =>
    fix.split("\n").map((part, j) => (j === 0 ? `  ${i + 1}. ${part}` : `     ${part}`)),
  );
  return [...head, "What you can try:", ...fixes];
}

const [command, ...rest] = process.argv.slice(2);
const args = rest.filter((arg) => arg !== "--json");
const json = args.length !== rest.length;

if (!command || command === "-h" || command === "--help") {
  console.log(HELP);
  process.exit(command ? 0 : 1);
}

if (command === "--version") {
  console.log(JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).version);
  process.exit(0);
}

const commands = {
  avatar: [avatar, renderAvatar],
  presence: [presence, renderPresence],
};
const out = terminal(process.stdout);

try {
  if (command === "user" && !json && args.length === 1) {
    console.log(renderUser(out, await lookupUser(args[0])).join("\n"));
  } else if (Object.hasOwn(commands, command) && args.length === 1) {
    const [run, render] = commands[command];
    const result = await run(args[0]);
    console.log(json ? JSON.stringify(result, null, 2) : render(out, result).join("\n"));
  } else {
    console.error(HELP);
    process.exit(1);
  }
} catch (err) {
  if (!(err instanceof CliError)) throw err;
  console.error(renderError(terminal(process.stderr), err).join("\n"));
  process.exit(1);
}
