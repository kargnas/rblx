# rblx-cli

Look up Roblox users, avatars, and online status from the command line.

## Install

```sh
npm install -g rblx-cli
```

Requires Node.js 18 or later.

## Usage

```sh
rblx-cli user Roblox
```

```
userId:      1
name:        Roblox
displayName: Roblox
```

`avatar` and `presence` accept a username or a numeric user ID.

```sh
rblx-cli avatar Roblox      # avatar image URL and worn items with prices
rblx-cli presence 1         # offline, online, in-game, or in-studio
rblx-cli avatar 1 --json    # machine-readable output
```

`avatar` groups worn items into clothing, accessories, face, body,
animations, and other. Each item shows its name, asset type, price, and
catalog link. `presence` shows the game only when Roblox makes it public;
for signed-out requests Roblox usually hides it.

Run `rblx-cli --help` for all commands.
