# rblx

`rblx-cli` looks up Roblox users, avatars, and online status from the command line. The same tool is
published for three package managers, and every version behaves the same way.

| Package | Install | Source |
|---|---|---|
| [npm](https://www.npmjs.com/package/rblx-cli) | `npm install -g rblx-cli` | [`node/`](node) |
| [crates.io](https://crates.io/crates/rblx-cli) | `cargo install rblx-cli` | [`rust/`](rust) |
| [PyPI](https://pypi.org/project/rblx-cli/) | `pip install rblx-cli` | [`python/`](python) |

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

## License

MIT
