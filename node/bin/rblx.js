#!/usr/bin/env node
import { readFileSync } from "node:fs";

const HELP = `Usage: rblx <command> [args]

Commands:
  user <name>                 Look up a Roblox user by username
  avatar <name|userId>        Show the avatar, worn items, and their total value
  presence <name|userId>      Show online status and current game
  social <name|userId>        Show friend, follower, and following counts
  outfits <name|userId>       List saved outfits (--all for every outfit type)
  outfit <outfitId>           Show the items and total value of a saved outfit
  compare <user> <user>       Compare what two users are wearing
  rank --by <value|friends|followers> <user>...
                              Rank up to 10 users
  catalog <trending|new>      List trending or new catalog items
  game <placeId|gameUrl>      Show a game's players, visits, and votes
  passes <placeId|gameUrl>    List a game's passes and prices
  badges <placeId|gameUrl>    List badges and how many players earned them

Catalog options:
  --creator <name>    Only items by this user or group
  --category <name>   clothing, accessories, or animations
  --limit <n>         Number of items, 1 to 30 (default 10)

Options:
  --json        Print JSON (every command except user)
  --version     Show the version
  -h, --help    Show this help

presence shows the place ID of a public game. Pass it to game, passes, or
badges for more.`;

const GROUPS = ["clothing", "accessories", "face", "body", "animations", "other"];
const GROUP_BY_TYPE = {
  clothing: ["TShirt", "Shirt", "Pants", "TShirtAccessory", "ShirtAccessory", "PantsAccessory", "JacketAccessory", "SweaterAccessory", "ShortsAccessory", "LeftShoeAccessory", "RightShoeAccessory", "DressSkirtAccessory"],
  accessories: ["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory"],
  face: ["Face", "EyebrowAccessory", "EyelashAccessory"],
  body: ["Head", "DynamicHead", "Torso", "RightArm", "LeftArm", "LeftLeg", "RightLeg"],
};
const RESALE_RESTRICTIONS = ["Limited", "LimitedUnique", "Collectible"];
const PRESENCE_STATUS = ["offline", "online", "in-game", "in-studio", "invisible"];
const PRICED_TOTALS = { "for sale": "forSale", resale: "resale" };
const UNPRICED_TOTALS = { free: "free", "off sale": "offSale", unknown: "unknown" };

const MAX_ID = 9007199254740991n;
const MAX_RANKED = 10;
const DEFAULT_CATALOG_LIMIT = 10;
const MAX_CATALOG_LIMIT = 30;
const CATALOG_LISTS = {
  trending: { sort: "SortType=1&SortAggregation=3", pages: 5, recentDays: 60, title: "Trending this week", heading: "Trending" },
  new: { sort: "SortType=3", pages: 1, recentDays: null, title: "New in the catalog", heading: "New" },
};
const CATALOG_CATEGORIES = { clothing: 3, accessories: 11, animations: 12 };
const CATALOG_PATHS = { Asset: "catalog", Bundle: "bundles" };
const FLAG_OPTIONS = ["json", "all"];
const VALUE_OPTIONS = ["by", "creator", "category", "limit"];
const FATAL_KINDS = ["rate-limit", "network"];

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
const SALE_MARK = "*3";
const FOOTNOTES = [
  ["*1", "Limited item, sold only by resellers. The price is the lowest resale price."],
  ["*2", "Roblox returned no price for this item."],
  [SALE_MARK, "On sale now. The price shown is the base price."],
];
const STATUS_PAGE_FIX = "Check whether Roblox is down: https://status.roblox.com";
const RETRY_FIXES = ["Try again in a few minutes.", STATUS_PAGE_FIX];
const ERROR_LOOK = {
  "not-found": ["(? ?)", "Not found", []],
  hidden: ["(- -)", "Hidden", []],
  "rate-limit": ["(x x)", "Slow down", ["Wait about a minute, then run the same command again."]],
  network: ["(x x)", "No connection", ["Check your internet connection.", STATUS_PAGE_FIX]],
  http: ["(x x)", "Roblox error", RETRY_FIXES],
  invalid: ["(x x)", "Roblox error", RETRY_FIXES],
  usage: ["(? ?)", "Check the command", []],
};
const OUTFIT_LIST_FIX = "List a user's outfit IDs with: rblx outfits <user>";
const PLACE_FIX = "Use the number after /games/ in the game's web address, for example\n920587237 in https://www.roblox.com/games/920587237/Adopt-Me";
const GAMES_PATH = "roblox.com/games/";

class CliError extends Error {
  constructor(kind, message, fixes) {
    super(message);
    this.kind = kind;
    this.fixes = fixes;
  }
}

const usage = (message, fix) => new CliError("usage", message, [fix]);

const userNotFound = (input) =>
  new CliError("not-found", `No Roblox user matches "${input}".`, [
    "Check the spelling of the username or user ID.",
    "Use the username (after the @), not the display name.",
    `Search on the website:\nhttps://www.roblox.com/search/users?keyword=${percentEncode(input)}`,
  ]);

const gameNotFound = (placeId) =>
  new CliError("not-found", `No Roblox game has the place ID ${placeId}.`, [
    "Copy the number after /games/ in the game's web address.",
    `Check that the game page opens:\nhttps://www.roblox.com/games/${placeId}`,
  ]);

const gameHidden = (placeId) =>
  new CliError("hidden", `Roblox hides the game with the place ID ${placeId} from signed-out requests.`, [
    `Open the game page in a browser:\nhttps://www.roblox.com/games/${placeId}`,
  ]);

const outfitNotFound = (id) => new CliError("not-found", `No saved outfit has the ID ${id}.`, [OUTFIT_LIST_FIX]);

const creatorNotFound = (name) =>
  new CliError("not-found", `No Roblox user or group is named "${name}".`, [
    "Check the spelling of the creator name.",
    "Use the user or group name, not the display name.",
  ]);

async function send(url, init) {
  try {
    return await fetch(url, init);
  } catch (err) {
    throw new CliError("network", `Network error: ${err.cause?.message ?? err.message}`);
  }
}

async function api(url, { body, missing } = {}) {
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
  if (res.status === 404 && missing) throw missing;
  if (!res.ok) throw new CliError("http", `Roblox API returned HTTP ${res.status}.`);
  try {
    return await res.json();
  } catch (err) {
    throw new CliError("invalid", `Invalid response from Roblox API: ${err.message}`);
  }
}

async function collect(url, listKey, cursorKey, cursorParam) {
  let page = await api(url);
  const all = [...page[listKey]];
  while (typeof page[cursorKey] === "string" && page[cursorKey] !== "") {
    page = await api(`${url}&${cursorParam}=${percentEncode(page[cursorKey])}`);
    all.push(...page[listKey]);
  }
  return all;
}

const isDigits = (text) => /^[0-9]+$/.test(text);

function parseId(text) {
  if (!isDigits(text)) return null;
  const value = BigInt(text);
  return value >= 1n && value <= MAX_ID ? value.toString() : null;
}

function stripPrefix(text, prefixes) {
  const prefix = prefixes.find((p) => text.startsWith(p));
  return prefix ? text.slice(prefix.length) : text;
}

function placeDigits(input) {
  if (isDigits(input)) return input;
  const rest = stripPrefix(stripPrefix(input, ["https://", "http://"]), ["www.", "web."]);
  if (!rest.startsWith(GAMES_PATH)) return "";
  const tail = rest.slice(GAMES_PATH.length);
  let end = 0;
  while (end < tail.length && tail[end] >= "0" && tail[end] <= "9") end++;
  return end === tail.length || "/?#".includes(tail[end]) ? tail.slice(0, end) : "";
}

function parsePlace(input) {
  const placeId = parseId(placeDigits(input));
  if (!placeId) throw usage(`"${input}" is not a place ID or a game URL.`, PLACE_FIX);
  return placeId;
}

function parseOutfitId(input) {
  const id = parseId(input);
  if (!id) throw usage(`"${input}" is not an outfit ID.`, OUTFIT_LIST_FIX);
  return id;
}

function parseRank(inputs, { by }) {
  if (!Object.hasOwn(RANK_BY, by)) {
    throw usage(`--by must be value, friends, or followers, not "${by}".`, "Example: rblx rank --by value builderman Roblox");
  }
  if (inputs.length > MAX_RANKED) {
    throw usage(`rank takes at most ${MAX_RANKED} users, but got ${inputs.length}.`, `Split the users into groups of ${MAX_RANKED} or fewer.`);
  }
  return { by, inputs };
}

function parseCatalog([list], options) {
  if (!Object.hasOwn(CATALOG_LISTS, list)) throw usage(`catalog takes trending or new, not "${list}".`, "Example: rblx catalog trending");
  const category = options.category ?? null;
  if (category !== null && !Object.hasOwn(CATALOG_CATEGORIES, category)) {
    throw usage(`--category must be clothing, accessories, or animations, not "${category}".`, "Leave out --category to list every category.");
  }
  let limit = DEFAULT_CATALOG_LIMIT;
  if (options.limit !== undefined) {
    limit = isDigits(options.limit) ? Number(options.limit) : 0;
    if (limit < 1 || limit > MAX_CATALOG_LIMIT) {
      throw usage(`--limit must be a whole number from 1 to ${MAX_CATALOG_LIMIT}, not "${options.limit}".`, `Example: rblx catalog new --limit ${MAX_CATALOG_LIMIT}`);
    }
  }
  return { list, creator: options.creator ?? null, category, limit };
}

async function findUser(name) {
  const { data } = await api("https://users.roblox.com/v1/usernames/users", {
    body: { usernames: [name], excludeBannedUsers: false },
  });
  return data?.[0];
}

async function lookupUser(name) {
  const user = await findUser(name);
  if (!user) throw userNotFound(name);
  return user;
}

async function resolveUser(input) {
  const user = isDigits(input)
    ? await api(`https://users.roblox.com/v1/users/${input}`, { missing: userNotFound(input) })
    : await lookupUser(input);
  return { id: user.id, name: user.name, displayName: user.displayName };
}

async function resolveGame(placeId) {
  const { universeId } = await api(`https://apis.roblox.com/universes/v1/places/${placeId}/universe`);
  if (universeId === null) throw gameNotFound(placeId);
  const { data } = await api(`https://games.roblox.com/v1/games?universeIds=${universeId}`);
  const game = data.find((g) => g.id === universeId);
  if (!game) throw gameHidden(placeId);
  return game;
}

const gameRef = (game) => ({
  universeId: game.id,
  placeId: game.rootPlaceId,
  name: game.name,
  url: `https://www.roblox.com${game.canonicalUrlPath}`,
});

const avatarOf = (userId) => api(`https://avatar.roblox.com/v1/users/${userId}/avatar`);

const friendCount = async (userId, list) => (await api(`https://friends.roblox.com/v1/users/${userId}/${list}/count`)).count;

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

function passPrice(pass) {
  const base = pass.userBasePriceInRobux;
  if (!pass.isForSale) return { priceStatus: "off sale", price: null, salePrice: null };
  if (typeof base !== "number") return { priceStatus: "unknown", price: null, salePrice: null };
  if (base === 0) return { priceStatus: "free", price: null, salePrice: null };
  const salePrice = typeof pass.price === "number" && pass.price < base ? pass.price : null;
  return { priceStatus: "for sale", price: base, salePrice };
}

async function priceDetails(assetIds) {
  const details = new Map();
  if (!assetIds.length) return details;
  const { data } = await api("https://catalog.roblox.com/v1/catalog/items/details", {
    body: { items: assetIds.map((id) => ({ itemType: "Asset", id })) },
  });
  for (const item of data) details.set(item.id, item);
  return details;
}

function wornItems(assets, details) {
  return assets
    .map((a) => ({
      group: groupOf(a.assetType.name),
      assetId: a.id,
      name: a.name,
      assetType: a.assetType.name,
      ...priceOf(details.get(a.id)),
      catalogUrl: `https://www.roblox.com/catalog/${a.id}`,
    }))
    .sort((a, b) => GROUPS.indexOf(a.group) - GROUPS.indexOf(b.group));
}

function totalsOf(items) {
  const totals = { robux: 0, forSale: { robux: 0, count: 0 }, resale: { robux: 0, count: 0 }, free: 0, offSale: 0, unknown: 0 };
  for (const item of items) {
    const priced = PRICED_TOTALS[item.priceStatus];
    if (priced) {
      totals[priced].robux += item.price;
      totals[priced].count += 1;
    } else totals[UNPRICED_TOTALS[item.priceStatus]] += 1;
  }
  totals.robux = totals.forSale.robux + totals.resale.robux;
  return totals;
}

const uncounted = (totals) => totals.offSale + totals.unknown;

async function avatar(input) {
  const user = await resolveUser(input);
  const av = await avatarOf(user.id);
  const thumb = await api(`https://thumbnails.roblox.com/v1/users/avatar?userIds=${user.id}&size=420x420&format=Png`);
  const items = wornItems(av.assets, await priceDetails(av.assets.map((a) => a.id)));
  const image = thumb.data?.[0];
  return {
    user,
    avatarType: av.playerAvatarType,
    imageUrl: image?.state === "Completed" && image.imageUrl ? image.imageUrl : null,
    scales: av.scales,
    bodyColors: av.bodyColors,
    items,
    totals: totalsOf(items),
  };
}

async function presence(input) {
  const user = await resolveUser(input);
  const { userPresences } = await api("https://presence.roblox.com/v1/presence/users", { body: { userIds: [user.id] } });
  const p = userPresences[0];
  return {
    user,
    status: PRESENCE_STATUS[p.userPresenceType] ?? "unknown",
    lastLocation: p.lastLocation || null,
    placeId: p.placeId,
    universeId: p.universeId,
    gameId: p.gameId,
    placeUrl: p.placeId ? `https://www.roblox.com/games/${p.placeId}` : null,
    detailsHidden: !p.placeId,
  };
}

async function social(input) {
  const user = await resolveUser(input);
  const friends = await friendCount(user.id, "friends");
  const followers = await friendCount(user.id, "followers");
  const following = await friendCount(user.id, "followings");
  return { user, friends, followers, following };
}

async function outfits({ input, all }) {
  const user = await resolveUser(input);
  const saved = await collect(`https://avatar.roblox.com/v2/avatar/users/${user.id}/outfits?page=1&itemsPerPage=1000`, "data", "paginationToken", "paginationToken");
  const kept = all ? saved : saved.filter((o) => o.outfitType === "Avatar");
  if (!kept.every((o) => Number.isSafeInteger(o.id))) {
    throw new CliError("invalid", `Roblox returned an outfit ID above ${MAX_ID}, which rblx cannot handle.`);
  }
  return { user, outfits: kept.map((o) => ({ id: o.id, name: o.name, outfitType: o.outfitType })) };
}

async function outfit(id) {
  const detail = await api(`https://avatar.roblox.com/v1/outfits/${id}/details`, { missing: outfitNotFound(id) });
  const items = wornItems(detail.assets, await priceDetails(detail.assets.map((a) => a.id)));
  return {
    id: detail.id,
    name: detail.name,
    outfitType: detail.outfitType,
    avatarType: detail.playerAvatarType,
    scales: detail.scale,
    bodyColors: detail.bodyColors,
    items,
    totals: totalsOf(items),
  };
}

async function compare([firstInput, secondInput]) {
  const first = await resolveUser(firstInput);
  const firstAvatar = await avatarOf(first.id);
  const second = await resolveUser(secondInput);
  const secondAvatar = await avatarOf(second.id);
  const ids = firstAvatar.assets.map((a) => a.id);
  for (const asset of secondAvatar.assets) if (!ids.includes(asset.id)) ids.push(asset.id);
  const details = await priceDetails(ids);
  const firstItems = wornItems(firstAvatar.assets, details);
  const secondItems = wornItems(secondAvatar.assets, details);
  const firstIds = new Set(firstItems.map((item) => item.assetId));
  const secondIds = new Set(secondItems.map((item) => item.assetId));
  const onlyFirst = firstItems.filter((item) => !secondIds.has(item.assetId));
  return {
    users: [
      { user: first, worn: firstItems.length, totals: totalsOf(firstItems) },
      { user: second, worn: secondItems.length, totals: totalsOf(secondItems) },
    ],
    both: firstItems.filter((item) => secondIds.has(item.assetId)),
    onlyFirst,
    onlySecond: secondItems.filter((item) => !firstIds.has(item.assetId)),
    toDressLikeFirst: totalsOf(onlyFirst),
  };
}

async function wornValue(user) {
  const av = await avatarOf(user.id);
  const totals = totalsOf(wornItems(av.assets, await priceDetails(av.assets.map((a) => a.id))));
  return { value: totals.robux, totals };
}

const RANK_BY = {
  value: { title: "worn item value", measure: wornValue, label: (n) => `R$ ${thousands(n)}` },
  friends: { title: "friends", measure: async (user) => ({ value: await friendCount(user.id, "friends") }), label: (n) => thousands(n) },
  followers: { title: "followers", measure: async (user) => ({ value: await friendCount(user.id, "followers") }), label: (n) => thousands(n) },
};

async function rank({ by, inputs }) {
  const scored = [];
  const failed = [];
  for (const input of inputs) {
    try {
      const user = await resolveUser(input);
      scored.push({ user, ...(await RANK_BY[by].measure(user)) });
    } catch (err) {
      if (!(err instanceof CliError) || FATAL_KINDS.includes(err.kind)) throw err;
      failed.push({ input, error: err.kind, message: err.message });
    }
  }
  scored.sort((a, b) => b.value - a.value);
  const ranked = [];
  scored.forEach((row, i) => {
    const place = i > 0 && row.value === scored[i - 1].value ? ranked[i - 1].rank : i + 1;
    ranked.push({ rank: place, ...row });
  });
  return { by, ranked, failed };
}

const utcDate = (ms) => new Date(ms).toISOString().slice(0, 10);

async function checkCreator(name) {
  if (await findUser(name)) return;
  const { data } = await api(`https://groups.roblox.com/v1/groups/search/lookup?groupName=${percentEncode(name)}`);
  const wanted = asciiLower(name);
  if (!(data ?? []).some((group) => asciiLower(group.name) === wanted)) throw creatorNotFound(name);
}

const catalogItem = (item) => ({
  itemType: item.itemType,
  id: item.id,
  name: item.name,
  creator: { name: item.creatorName, type: item.creatorType },
  favorites: item.favoriteCount,
  created: item.itemCreatedUtc,
  ...priceOf(item),
  url: `https://www.roblox.com/${CATALOG_PATHS[item.itemType]}/${item.id}`,
});

async function catalog({ list, creator, category, limit }) {
  const kind = CATALOG_LISTS[list];
  const params = [];
  if (category !== null) params.push(`Category=${CATALOG_CATEGORIES[category]}`);
  if (creator !== null) params.push(`CreatorName=${percentEncode(creator)}`);
  params.push(kind.sort, "Limit=30");
  const url = `https://catalog.roblox.com/v1/search/items/details?${params.join("&")}`;
  const since = kind.recentDays === null ? null : utcDate(Date.now() - kind.recentDays * 86400 * 1000);
  const items = [];
  let scanned = 0;
  let pages = 0;
  let cursor = null;
  do {
    const page = await api(cursor === null ? url : `${url}&Cursor=${percentEncode(cursor)}`);
    const data = page.data ?? [];
    pages += 1;
    if (pages === 1 && creator !== null && !data.length) await checkCreator(creator);
    scanned += data.length;
    for (const item of data) {
      if (since === null || item.itemCreatedUtc.slice(0, 10) >= since) items.push(catalogItem(item));
    }
    cursor = page.nextPageCursor ?? null;
  } while (items.length < limit && cursor !== null && pages < kind.pages);
  return { list, creator, category, since, scanned, items: items.slice(0, limit) };
}

async function game(placeId) {
  const found = await resolveGame(placeId);
  const { data } = await api(`https://games.roblox.com/v1/games/votes?universeIds=${found.id}`);
  const votes = data.find((v) => v.id === found.id);
  return {
    universeId: found.id,
    placeId: found.rootPlaceId,
    name: found.name,
    creator: { id: found.creator.id, name: found.creator.name, type: found.creator.type },
    genre: found.genre_l1 || null,
    subgenre: found.genre_l2 || null,
    playing: found.playing,
    visits: found.visits,
    favorites: found.favoritedCount,
    upVotes: votes ? votes.upVotes : null,
    downVotes: votes ? votes.downVotes : null,
    maxPlayers: found.maxPlayers,
    created: found.created,
    updated: found.updated,
    url: `https://www.roblox.com${found.canonicalUrlPath}`,
  };
}

async function passes(placeId) {
  const found = await resolveGame(placeId);
  const list = await collect(`https://apis.roblox.com/game-passes/v1/universes/${found.id}/game-passes?passView=Full&pageSize=100`, "gamePasses", "nextPageToken", "pageToken");
  return { ...gameRef(found), passes: list.map((pass) => ({ id: pass.id, name: pass.name, ...passPrice(pass) })) };
}

async function badges(placeId) {
  const found = await resolveGame(placeId);
  const list = await collect(`https://badges.roblox.com/v1/universes/${found.id}/badges?limit=100&sortOrder=Asc`, "data", "nextPageCursor", "cursor");
  return {
    ...gameRef(found),
    badges: list.map((badge) => ({
      id: badge.id,
      name: badge.name,
      description: badge.displayDescription,
      enabled: badge.enabled,
      awarded: badge.statistics.awardedCount,
      awardedPastDay: badge.statistics.pastDayAwardedCount,
      created: badge.created,
      url: `https://www.roblox.com/badges/${badge.id}`,
    })),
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

const asciiLower = (text) => text.replace(/[A-Z]/g, (ch) => ch.toLowerCase());

const countOf = (n) => (n === 1 ? "1 item" : `${n} items`);

const userTitle = (user) => `${user.displayName} (@${user.name})`;

function titleRule(term, title) {
  const fill = "━".repeat(Math.max(0, WIDTH - 4 - width(title)));
  return `${paint(term, "━━", "d")} ${paint(term, title, "b")} ${paint(term, fill, "d")}`;
}

const kv = (term, label, value) => paint(term, padEnd(label, Math.max(KV_LABEL, width(label) + 2)), "d") + value;

const heading = (term, label, count) => `${paint(term, label, "b")} ${paint(term, `(${count})`, "d")}`;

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

function entryRows(term, branch, stem, entry) {
  const [first, ...rest] = wrap(entry.name, PRICE_END - 7 - width(entry.value));
  const dots = ".".repeat(PRICE_END - 5 - width(first) - width(entry.value));
  const mark = entry.mark ? ` ${paint(term, entry.mark, "d")}` : "";
  const rows = [`${branch}${first} ${paint(term, dots, "d")} ${paint(term, entry.value, entry.style)}${mark}`];
  for (const line of rest) rows.push(stem + line);
  for (const line of entry.lines ?? []) for (const part of wrap(line, WIDTH - 3)) rows.push(stem + part);
  if (entry.url) rows.push(stem + paint(term, entry.url, "d"));
  return rows;
}

function treeRows(term, entries) {
  const [tee, bar, elbow, blank] = ["├─ ", "│  ", "└─ ", "   "].map((glyph) => paint(term, glyph, "d"));
  return entries.flatMap((entry, i) => (i === entries.length - 1 ? entryRows(term, elbow, blank, entry) : entryRows(term, tee, bar, entry)));
}

const listRows = (term, label, entries, empty) => (entries.length ? [heading(term, label, entries.length), ...treeRows(term, entries)] : [empty]);

function sectionRows(term, sections) {
  const lines = [];
  for (const [label, entries] of sections) {
    if (lines.length) lines.push("");
    lines.push(heading(term, label, entries.length), ...treeRows(term, entries));
  }
  return lines;
}

function footnoteLines(term, entries) {
  const notes = FOOTNOTES.filter(([mark]) => entries.some((entry) => entry.mark === mark));
  if (!notes.length) return [];
  return [paint(term, "─".repeat(WIDTH), "d"), ...notes.map(([mark, note]) => paint(term, `${mark} ${note}`, "d"))];
}

function priceLabel(item) {
  if (item.priceStatus === "for sale" || item.priceStatus === "resale") return `R$ ${thousands(item.price)}`;
  if (item.priceStatus === "free") return "Free";
  if (item.priceStatus === "off sale") return "Off sale";
  return "Unknown";
}

const priceEntry = (item) => ({ name: item.name, value: priceLabel(item), style: PRICE_STYLE[item.priceStatus], mark: PRICE_MARK[item.priceStatus] });

const wornEntry = (item) => ({ ...priceEntry(item), url: item.catalogUrl });

function totalLines(term, totals) {
  const breakdown = totals.resale.count ? `  (for sale R$ ${thousands(totals.forSale.robux)} + resale R$ ${thousands(totals.resale.robux)})` : "";
  const lines = [kv(term, "Total value", `R$ ${thousands(totals.robux)}${breakdown}`)];
  const parts = [["Off sale", totals.offSale], ["Unknown", totals.unknown]].filter(([, n]) => n > 0).map(([label, n]) => `${label} ${n}`);
  if (parts.length) lines.push(kv(term, "Not counted", `${countOf(uncounted(totals))}  (${parts.join(", ")})`));
  return lines;
}

function renderUser(term, user) {
  const rows = [
    kv(term, "User ID", String(user.id)),
    kv(term, "Username", user.name),
    kv(term, "Display name", user.displayName),
    kv(term, "Verified", user.hasVerifiedBadge ? "Yes" : "No"),
    kv(term, "Profile", paint(term, `https://www.roblox.com/users/${user.id}/profile`, "cyan")),
  ];
  return [titleRule(term, userTitle(user)), ...(term.art ? withFace(term, "(o o)", "cyan", rows, false) : rows)];
}

function slotOf(assetType) {
  const index = SLOTS.findIndex(([, , types]) => types.includes(assetType));
  if (index >= 0) return index;
  return assetType.endsWith("Animation") ? MOVES_SLOT : OTHER_SLOT;
}

function treePane(term, slots) {
  const pane = [];
  slots.forEach(([name, color, entries], index) => {
    if (!entries.length) return;
    if (pane.length) pane.push("");
    pane.push(`${paint(term, `${index + 1} ${name}`, `b ${color}`)} ${paint(term, `(${entries.length})`, "d")}`, ...treeRows(term, entries));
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

function dollLines(term, items) {
  const slots = SLOTS.map(([name, color]) => [name, color, []]);
  for (const item of items) slots[slotOf(item.assetType)][2].push(wornEntry(item));
  const pane = treePane(term, slots);
  return [...(term.art ? besideDoll(term, slots, pane) : pane), ...footnoteLines(term, slots.flatMap(([, , entries]) => entries))];
}

function renderAvatar(term, result) {
  const lines = [
    titleRule(term, userTitle(result.user)),
    kv(term, "User ID", String(result.user.id)),
    kv(term, "Avatar type", result.avatarType),
    kv(term, "Worn items", String(result.items.length)),
    ...totalLines(term, result.totals),
  ];
  if (result.imageUrl) lines.push(paint(term, "Avatar image", "d"), paint(term, result.imageUrl, "cyan"));
  else lines.push(kv(term, "Avatar image", "(not available)"));
  return [...lines, "", ...dollLines(term, result.items)];
}

function renderPresence(term, result) {
  const [label, face, color] = STATUS_LOOK[result.status];
  const location = result.status === "offline" ? null : result.lastLocation;
  const lines = [titleRule(term, userTitle(result.user))];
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

function renderSocial(term, result) {
  const rows = [
    kv(term, "User ID", String(result.user.id)),
    kv(term, "Username", result.user.name),
    kv(term, "Friends", thousands(result.friends)),
    kv(term, "Followers", thousands(result.followers)),
    kv(term, "Following", thousands(result.following)),
  ];
  return [titleRule(term, userTitle(result.user)), ...(term.art ? withFace(term, "(o o)", "cyan", rows, false) : rows)];
}

function renderOutfits(term, result) {
  const entries = result.outfits.map((o) => ({ name: o.name, value: o.outfitType, style: "d", lines: [`Outfit ID ${o.id}`] }));
  return [titleRule(term, userTitle(result.user)), ...listRows(term, "Saved outfits", entries, "No saved outfits.")];
}

function renderOutfit(term, result) {
  return [
    titleRule(term, result.name),
    kv(term, "Outfit ID", String(result.id)),
    kv(term, "Avatar type", result.avatarType),
    kv(term, "Worn items", String(result.items.length)),
    ...totalLines(term, result.totals),
    "",
    ...dollLines(term, result.items),
  ];
}

function renderCompare(term, result) {
  const [first, second] = result.users.map((side) => side.user.name);
  const sections = [
    ["Both", result.both],
    [`Only ${first}`, result.onlyFirst],
    [`Only ${second}`, result.onlySecond],
  ].map(([label, items]) => [label, items.map(wornEntry)]);
  const dress = result.toDressLikeFirst;
  const missing = uncounted(dress);
  const unpriced = missing > 0 ? `  (${missing} without a price)` : "";
  return [
    titleRule(term, `${first} vs ${second}`),
    ...result.users.map((side) => kv(term, side.user.name, `R$ ${thousands(side.totals.robux)}  (${side.worn} worn)`)),
    "",
    ...sectionRows(term, sections),
    "",
    `To dress like ${first}: R$ ${thousands(dress.robux)}${unpriced}`,
    ...footnoteLines(term, sections.flatMap(([, entries]) => entries)),
  ];
}

function renderRank(term, result) {
  const metric = RANK_BY[result.by];
  const lines = [titleRule(term, `Ranked by ${metric.title}`)];
  for (const row of result.ranked) {
    const missing = row.totals ? uncounted(row.totals) : 0;
    const entry = { name: row.user.name, value: metric.label(row.value), style: "b", lines: missing > 0 ? [`${countOf(missing)} not counted`] : [] };
    lines.push(...entryRows(term, padEnd(String(row.rank), 3), "   ", entry));
  }
  for (const fail of result.failed) {
    lines.push(...entryRows(term, "-  ", "   ", { name: fail.input, value: ERROR_LOOK[fail.error][1], style: "d" }));
  }
  return lines;
}

function renderCatalog(term, result, query) {
  const kind = CATALOG_LISTS[result.list];
  const lines = [titleRule(term, kind.title)];
  if (result.creator !== null) lines.push(kv(term, "Creator", result.creator));
  if (result.category !== null) lines.push(kv(term, "Category", result.category));
  if (lines.length > 1) lines.push("");
  const entries = result.items.map((item) => {
    const favorites = `${thousands(item.favorites)} ${item.favorites === 1 ? "favorite" : "favorites"}`;
    return { ...priceEntry(item), lines: [`by ${item.creator.name} · ${favorites} · ${item.created.slice(0, 10)}`], url: item.url };
  });
  lines.push(...listRows(term, kind.heading, entries, "No catalog items."), ...footnoteLines(term, entries));
  if (kind.recentDays !== null && result.items.length < query.limit && result.scanned > 0) {
    lines.push(paint(term, `Note: ${result.items.length} of the top ${countOf(result.scanned)} this week were made in the last ${kind.recentDays} days.`, "d"));
  }
  return lines;
}

function renderGame(term, result) {
  const genre = result.genre === null ? "(not set)" : result.subgenre === null ? result.genre : `${result.genre} / ${result.subgenre}`;
  const votes = result.upVotes === null ? "(not available)" : `${thousands(result.upVotes)} up / ${thousands(result.downVotes)} down`;
  return [
    titleRule(term, result.name),
    kv(term, "Universe ID", String(result.universeId)),
    kv(term, "Place ID", String(result.placeId)),
    kv(term, "Creator", `${result.creator.name} (${result.creator.type})`),
    kv(term, "Genre", genre),
    kv(term, "Playing", thousands(result.playing)),
    kv(term, "Visits", thousands(result.visits)),
    kv(term, "Favorites", thousands(result.favorites)),
    kv(term, "Votes", votes),
    kv(term, "Max players", String(result.maxPlayers)),
    kv(term, "Created", result.created.slice(0, 10)),
    kv(term, "Updated", result.updated.slice(0, 10)),
    kv(term, "Page", paint(term, result.url, "cyan")),
  ];
}

function passEntry(pass) {
  const entry = priceEntry(pass);
  if (pass.salePrice === null) return entry;
  return { ...entry, mark: SALE_MARK, lines: [`Sale price R$ ${thousands(pass.salePrice)}`] };
}

function renderPasses(term, result) {
  const forSale = result.passes.filter((pass) => pass.priceStatus !== "off sale").map(passEntry);
  const offSale = result.passes.filter((pass) => pass.priceStatus === "off sale").map(passEntry);
  const body = result.passes.length ? sectionRows(term, [["For sale", forSale], ["Off sale", offSale]]) : ["No game passes."];
  return [titleRule(term, result.name), kv(term, "Page", paint(term, result.url, "cyan")), "", ...body, ...footnoteLines(term, [...forSale, ...offSale])];
}

function badgeEntry(badge) {
  const pastDay = `${thousands(badge.awardedPastDay)} in the past day`;
  return {
    name: badge.name,
    value: `${thousands(badge.awarded)} awarded`,
    style: "b",
    lines: [badge.enabled ? pastDay : `Disabled · ${pastDay}`],
    url: badge.url,
  };
}

function renderBadges(term, result) {
  return [titleRule(term, result.name), ...listRows(term, "Badges", result.badges.map(badgeEntry), "No badges.")];
}

function renderError(term, err) {
  const [face, label, defaultFixes] = ERROR_LOOK[err.kind];
  const head = term.art
    ? withFace(term, face, "red", bubble(term, label, "b red", err.message), true)
    : wrap(`Error: ${err.message}`, WIDTH);
  const fixes = (err.fixes ?? defaultFixes).flatMap((fix, i) =>
    fix.split("\n").map((part, j) => (j === 0 ? `  ${i + 1}. ${part}` : `     ${part}`)),
  );
  return [...head, "What you can try:", ...fixes];
}

const single = ([input]) => input;
const place = ([input]) => parsePlace(input);

const COMMANDS = {
  user: { args: [1, 1], options: [], parse: single, run: lookupUser, render: renderUser },
  avatar: { args: [1, 1], options: ["json"], parse: single, run: avatar, render: renderAvatar },
  presence: { args: [1, 1], options: ["json"], parse: single, run: presence, render: renderPresence },
  social: { args: [1, 1], options: ["json"], parse: single, run: social, render: renderSocial },
  outfits: { args: [1, 1], options: ["json", "all"], parse: ([input], { all }) => ({ input, all: all === true }), run: outfits, render: renderOutfits },
  outfit: { args: [1, 1], options: ["json"], parse: ([input]) => parseOutfitId(input), run: outfit, render: renderOutfit },
  compare: { args: [2, 2], options: ["json"], parse: (inputs) => inputs, run: compare, render: renderCompare },
  rank: { args: [1, Infinity], options: ["json", "by"], required: ["by"], parse: parseRank, run: rank, render: renderRank, failed: (result) => result.failed.length > 0 },
  catalog: { args: [1, 1], options: ["json", "creator", "category", "limit"], parse: parseCatalog, run: catalog, render: renderCatalog },
  game: { args: [1, 1], options: ["json"], parse: place, run: game, render: renderGame },
  passes: { args: [1, 1], options: ["json"], parse: place, run: passes, render: renderPasses },
  badges: { args: [1, 1], options: ["json"], parse: place, run: badges, render: renderBadges },
};

function parseCall(spec, tokens) {
  const positionals = [];
  const options = {};
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i];
    if (!token.startsWith("--")) {
      positionals.push(token);
      continue;
    }
    const name = token.slice(2);
    if (FLAG_OPTIONS.includes(name)) options[name] = true;
    else if (VALUE_OPTIONS.includes(name) && i + 1 < tokens.length) options[name] = tokens[++i];
    else return null;
  }
  const [min, max] = spec.args;
  const fits =
    positionals.length >= min &&
    positionals.length <= max &&
    Object.keys(options).every((name) => spec.options.includes(name)) &&
    (spec.required ?? []).every((name) => Object.hasOwn(options, name));
  return fits ? { positionals, options } : null;
}

const [command, ...tokens] = process.argv.slice(2);

if (!command || command === "-h" || command === "--help") {
  console.log(HELP);
  process.exit(command ? 0 : 1);
}

if (command === "--version") {
  console.log(JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).version);
  process.exit(0);
}

const spec = Object.hasOwn(COMMANDS, command) ? COMMANDS[command] : null;
const call = spec && parseCall(spec, tokens);
if (!call) {
  console.error(HELP);
  process.exit(1);
}

try {
  const query = spec.parse(call.positionals, call.options);
  const result = await spec.run(query);
  console.log(call.options.json ? JSON.stringify(result, null, 2) : spec.render(terminal(process.stdout), result, query).join("\n"));
  if (spec.failed?.(result)) process.exitCode = 1;
} catch (err) {
  if (!(err instanceof CliError)) throw err;
  console.error(renderError(terminal(process.stderr), err).join("\n"));
  process.exit(1);
}
