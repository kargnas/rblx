#!/usr/bin/env node
const HELP = `Usage: rblx-cli <command> [args]

Commands:
  user <name>              Look up a Roblox user by username
  avatar <name|userId>     Show the avatar image and worn items
  presence <name|userId>   Show online status and current game

Options:
  --json        Print JSON (avatar, presence)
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
const HIDDEN_NOTE = "Roblox hides game details, and may hide online status, from signed-out requests.";

class HttpError extends Error {
  constructor(status) {
    super(`Roblox API returned HTTP ${status}`);
    this.status = status;
  }
}

async function send(url, init) {
  try {
    return await fetch(url, init);
  } catch (err) {
    throw new Error(`Network error: ${err.cause?.message ?? err.message}`);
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
  if (res.status === 429) throw new Error("Rate limited by Roblox API (HTTP 429). Wait a minute and try again.");
  if (!res.ok) throw new HttpError(res.status);
  return res.json();
}

async function lookupUser(name) {
  const { data } = await api("https://users.roblox.com/v1/usernames/users", {
    usernames: [name],
    excludeBannedUsers: false,
  });
  if (!data?.length) throw new Error(`User not found: ${name}`);
  return data[0];
}

async function resolveUser(input) {
  if (!/^\d+$/.test(input)) return lookupUser(input);
  try {
    return await api(`https://users.roblox.com/v1/users/${input}`);
  } catch (err) {
    if (err.status === 404) throw new Error(`User not found: ${input}`);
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

function priceText({ priceStatus, price }) {
  if (priceStatus === "for sale") return `${price} R$`;
  if (priceStatus === "resale") return `resale ${price} R$`;
  return priceStatus;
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

function printAvatar(result) {
  console.log(`userId:      ${result.user.id}`);
  console.log(`name:        ${result.user.name}`);
  console.log(`displayName: ${result.user.displayName}`);
  console.log(`avatarType:  ${result.avatarType}`);
  console.log(`imageUrl:    ${result.imageUrl ?? "(not available)"}`);
  if (!result.items.length) {
    console.log("\n(no worn items)");
    return;
  }
  for (const group of GROUPS) {
    const items = result.items.filter((item) => item.group === group);
    if (!items.length) continue;
    console.log(`\n${group}`);
    for (const item of items) {
      console.log(`  ${item.name} | ${item.assetType} | ${priceText(item)} | ${item.catalogUrl}`);
    }
  }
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

function printPresence(result) {
  console.log(`userId:       ${result.user.id}`);
  console.log(`name:         ${result.user.name}`);
  console.log(`displayName:  ${result.user.displayName}`);
  console.log(`status:       ${result.status}`);
  if (result.lastLocation) console.log(`lastLocation: ${result.lastLocation}`);
  if (result.placeUrl) console.log(`placeUrl:     ${result.placeUrl}`);
  if (result.detailsHidden) console.log(`note:         ${HIDDEN_NOTE}`);
}

const [command, ...rest] = process.argv.slice(2);
const args = rest.filter((arg) => arg !== "--json");
const json = args.length !== rest.length;

if (!command || command === "-h" || command === "--help") {
  console.log(HELP);
  process.exit(command ? 0 : 1);
}

const commands = {
  avatar: [avatar, printAvatar],
  presence: [presence, printPresence],
};

try {
  if (command === "user" && !json && args.length === 1) {
    const user = await lookupUser(args[0]);
    console.log(`userId:      ${user.id}`);
    console.log(`name:        ${user.name}`);
    console.log(`displayName: ${user.displayName}`);
  } else if (Object.hasOwn(commands, command) && args.length === 1) {
    const [run, print] = commands[command];
    const result = await run(args[0]);
    if (json) console.log(JSON.stringify(result, null, 2));
    else print(result);
  } else {
    console.error(HELP);
    process.exit(1);
  }
} catch (err) {
  console.error(`Error: ${err.message}`);
  process.exit(1);
}
