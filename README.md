# rblx

`rblx` looks up Roblox users, avatars, outfits, catalog items, and games from the command
line. The same tool is published as `rblx-cli` for three package managers. Every package installs
the command `rblx`, and every version prints the same output.

| Package | Install | Source |
|---|---|---|
| [npm](https://www.npmjs.com/package/rblx-cli) | `npm install -g rblx-cli` | [`node/`](node) |
| [crates.io](https://crates.io/crates/rblx-cli) | `cargo install rblx-cli` | [`rust/`](rust) |
| [PyPI](https://pypi.org/project/rblx-cli/) | `pip install rblx-cli` | [`python/`](python) |

`cargo install rblx` installs the same Rust build from the [`rblx`](https://crates.io/crates/rblx) crate.

## Usage

```sh
rblx user Roblox                         # user ID, username, display name, verified badge
rblx avatar builderman                   # worn items, their prices, and the total value
rblx presence 1                          # offline, online, in-game, or in-studio
rblx social Roblox                       # friend, follower, and following counts
rblx outfits builderman                  # saved outfits and their IDs
rblx outfit 6505210781156933             # items and total value of one saved outfit
rblx compare Linkmon99 builderman        # what two users wear and the cost to dress alike
rblx rank --by value builderman Roblox   # rank up to 10 users by value, friends, or followers
rblx catalog trending                    # popular items made in the last 60 days
rblx catalog new --creator "Uplift Games"
rblx game 920587237                      # players, visits, favorites, and votes of a game
rblx passes 920587237                    # game passes and their prices
rblx badges 920587237                    # badges and how many players earned them
rblx avatar 1 --json                     # machine-readable output
```

- Commands that take a user accept a username or a numeric user ID.
- `game`, `passes`, and `badges` accept a place ID or a game page address, such as
  `https://www.roblox.com/games/920587237/Adopt-Me`. `presence` shows the place ID of a
  public game.
- `catalog trending` and `catalog new` take these options:
  - `--creator <name>`: only items by this user or group.
  - `--category <name>`: `clothing`, `accessories`, or `animations`.
  - `--limit <n>`: the number of items, from 1 to 30. The default is 10.

## Sample output

```
$ rblx avatar builderman
━━ builderman (@builderman) ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
User ID       156
Avatar type   R6
Worn items    2
Total value   R$ 0
Not counted   2 items  (Off sale 1, Unknown 1)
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
$ rblx game 920587237
━━ [DAY 9 🎁] Adopt Me! ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
Universe ID   383310974
Place ID      920587237
Creator       Uplift Games (Group)
Genre         Roleplay & Avatar Sim / Pet Care
Playing       412,040
Visits        45,733,873,434
Favorites     29,985,174
Votes         9,700,734 up / 1,519,082 down
Max players   35
Created       2017-07-14
Updated       2026-12-10
Page          https://www.roblox.com/games/920587237/Adopt-Me
```

```
$ rblx rank --by followers Roblox builderman Linkmon99
━━ Ranked by followers ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━
1  builderman .................................... 69,922,610
2  Roblox ........................................ 17,099,968
3  Linkmon99 ........................................ 532,092
```

## Output

- `avatar` and `outfit` put each worn item on a paper doll by where it is worn:
  1 head, 2 torso, 3 hands (gear), 4 legs, 5 moves (animations), and 6 other.
  Each item shows its name, price, and catalog link.
- Prices are whole Robux amounts, such as `R$ 39,500,000`. Free and off-sale
  items say so in words. A limited item shows its lowest resale price and the
  footnote `*1`; an item that Roblox returns no price for shows `Unknown` and
  the footnote `*2`.
- `Total value` adds up the prices of the worn items. Free items count as
  R$ 0. When the total includes resale prices of limited items, the line shows
  the for-sale part and the resale part separately, because a resale price is
  a market price. Off-sale items and items without a price are left out, and
  the `Not counted` line says how many there are. `compare` and
  `rank --by value` use the same totals.
- A game pass shows its base price. A pass that is on sale also gets the
  footnote `*3` and a line with the sale price. An off-sale pass never shows
  as free.
- `catalog trending` takes this week's most-favorited items and keeps the ones
  made in the last 60 days. It checks up to 150 items. When fewer items than
  `--limit` qualify, a note says how many items it checked.
- `outfits` lists full-body outfits. `--all` also lists face and shoe presets.
- `rank` takes up to 10 users. A user that cannot be looked up is listed at the
  bottom without a rank, and the exit code is 1. A rate limit or a network
  error stops the whole command.
- `presence` shows the game only when Roblox makes it public. For signed-out
  requests Roblox reports most players as offline, and the output says so.
  Roblox also hides some games from signed-out requests; `game`, `passes`, and
  `badges` say so instead of printing empty details.
- Errors go to stderr with a numbered list of things to try, and the exit
  code is 1.
- Colors match the Roblox website when `COLORTERM` is `truecolor` or `24bit`,
  and use the 16 terminal colors otherwise. `NO_COLOR=1` turns colors off.
- When the output is not a terminal (a pipe or a file), the doll and faces are
  left out and no color codes are written. Lines stay within 80 columns except
  for long URLs.
- `--json` works with every command except `user` and prints every field,
  including the item `group` (clothing, accessories, face, body, animations,
  or other) and the `totals` behind each total value.

Run `rblx --help` for all commands.

## Development

The three implementations must print the same bytes. `node scripts/parity.mjs` builds the Rust
and Python versions, runs every case against all three, and compares stdout, stderr, and exit
codes in pipe, `--json`, and terminal modes. It needs Node.js, cargo, and uv. The cases call the
live Roblox API and wait out its rate limits, so a full run takes about 15 minutes.

```sh
node scripts/parity.mjs                      # every case, all three implementations
node scripts/parity.mjs catalog game         # cases whose names start with these words
node scripts/parity.mjs --impls=node,rust    # compare two implementations
node scripts/parity.mjs --skip=outfit        # leave out cases by name
```

A case passes with `DRIFT` when only numbers differ, such as player counts that changed between
the runs. The outputs of failed and drifted cases are saved in a temporary folder that the
summary names.

## Releases

Do not change the version by hand. When a push to `main` changes `node/`, `rust/`, or `python/`,
[`.github/workflows/release.yml`](.github/workflows/release.yml) releases all three packages:

1. It runs the parity cases that need no network (`node scripts/parity.mjs help usage version`).
2. `scripts/bump-version.mjs` reads the commit messages since the last `v*` tag and sets the
   same version in the three manifests. A `type!:` commit or a `BREAKING CHANGE:` line raises
   the major version, a `feat` commit raises the minor version, and any other commit raises the
   patch version.
3. It pushes a `chore: <version> 버전` commit and a `v<version>` tag to `main`.
4. It publishes the tagged commit to npm, crates.io (`rblx-cli` and `rblx`), and PyPI with
   trusted publishing, so the repository stores no registry token.

If one registry fails, re-run only the failed job from the Actions page. A push that changes only
other files, such as this README, does not release.

## License

MIT
