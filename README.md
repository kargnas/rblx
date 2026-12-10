# rblx

`rblx-cli` looks up Roblox users, avatars, and online status from the command line. The same tool is
published for three package managers, and every version prints the same output.

| Package | Install | Source |
|---|---|---|
| [npm](https://www.npmjs.com/package/rblx-cli) | `npm install -g rblx-cli` | [`node/`](node) |
| [crates.io](https://crates.io/crates/rblx-cli) | `cargo install rblx-cli` | [`rust/`](rust) |
| [PyPI](https://pypi.org/project/rblx-cli/) | `pip install rblx-cli` | [`python/`](python) |

`cargo install rblx` installs the same Rust build from the [`rblx`](https://crates.io/crates/rblx) crate, with the command name `rblx`.

## Usage

```sh
rblx-cli user Roblox         # user ID, username, display name, verified badge
rblx-cli avatar builderman   # avatar image URL and worn items with prices
rblx-cli presence 1          # offline, online, in-game, or in-studio
rblx-cli avatar 1 --json     # machine-readable output
```

`avatar` and `presence` accept a username or a numeric user ID.

## Sample output

```
$ rblx-cli avatar builderman
━━ builderman (@builderman) ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
User ID       156
Avatar type   R6
Worn items    2
Avatar image
https://tr.rbxcdn.com/30DAY-Avatar-635A2AA0A87D473B6136800B5B86F761-Png/420/420/Avatar/Png/noFilter

    .--.        1 Head (1)
   ( oo )    1  └─ Builders Club Hard Hat .......................... Off sale
    `--`           https://www.roblox.com/catalog/1080951
  .-|  |-.
 /  |  |  \  2  2 Torso (1)
/   |__|   \    └─ bm-mo2.jpg ....................................... Unknown *2
o   |  |   o 3     https://www.roblox.com/catalog/1142116
    |  |
    |  |     4
   _|  |_
  ~ moves ~  5
────────────────────────────────────────────────────────────────────────────────
*2 Roblox returned no price for this item.
```

```
$ rblx-cli presence Roblox
━━ Roblox (@Roblox) ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
 .---.   .----------------.
 (- -)  -| z z z  Offline |
 '---'   '----------------'
Note: Without signing in, Roblox reports most players as offline.
```

## Output

- `avatar` puts each worn item on a paper doll by where it is worn: 1 head,
  2 torso, 3 hands (gear), 4 legs, 5 moves (animations), and 6 other. Each
  item shows its name, price, and catalog link.
- Prices are whole Robux amounts, such as `R$ 39,500,000`. Free and off-sale
  items say so in words. A limited item shows its lowest resale price and the
  footnote `*1`; an item that Roblox returns no price for shows `Unknown` and
  the footnote `*2`.
- `presence` shows the game only when Roblox makes it public. For signed-out
  requests Roblox reports most players as offline, and the output says so.
- Errors go to stderr with a numbered list of things to try, and the exit
  code is 1.
- Colors match the Roblox website when `COLORTERM` is `truecolor` or `24bit`,
  and use the 16 terminal colors otherwise. `NO_COLOR=1` turns colors off.
- When the output is not a terminal (a pipe or a file), the doll and faces are
  left out and no color codes are written. Lines stay within 80 columns except
  for long URLs.
- `--json` prints every field, including the item `group` (clothing,
  accessories, face, body, animations, or other).

Run `rblx-cli --help` for all commands.

## License

MIT
