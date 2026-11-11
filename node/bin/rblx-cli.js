#!/usr/bin/env node
const HELP = `Usage: rblx-cli <command> [args]

Commands:
  user <name>   Look up a Roblox user by username

Options:
  -h, --help    Show this help`;

async function lookupUser(name) {
  let res;
  try {
    res = await fetch("https://users.roblox.com/v1/usernames/users", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ usernames: [name], excludeBannedUsers: false }),
    });
  } catch (err) {
    throw new Error(`Network error: ${err.cause?.message ?? err.message}`);
  }
  if (!res.ok) throw new Error(`Roblox API returned HTTP ${res.status}`);
  const { data } = await res.json();
  if (!data?.length) throw new Error(`User not found: ${name}`);
  return data[0];
}

const [command, ...rest] = process.argv.slice(2);

if (!command || command === "-h" || command === "--help") {
  console.log(HELP);
  process.exit(command ? 0 : 1);
}

if (command !== "user" || rest.length !== 1) {
  console.error(HELP);
  process.exit(1);
}

try {
  const user = await lookupUser(rest[0]);
  console.log(`userId:      ${user.id}`);
  console.log(`name:        ${user.name}`);
  console.log(`displayName: ${user.displayName}`);
} catch (err) {
  console.error(`Error: ${err.message}`);
  process.exit(1);
}
