import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
from importlib.metadata import version

HELP = """Usage: rblx <command> [args]

Commands:
  user <name>              Look up a Roblox user by username
  avatar <name|userId>     Show the avatar image and worn items
  presence <name|userId>   Show online status and current game

Options:
  --json        Print JSON (avatar, presence)
  --version     Show the version
  -h, --help    Show this help"""

GROUPS = ["clothing", "accessories", "face", "body", "animations", "other"]
GROUP_BY_TYPE = {
    "clothing": ["TShirt", "Shirt", "Pants", "TShirtAccessory", "ShirtAccessory", "PantsAccessory", "JacketAccessory", "SweaterAccessory", "ShortsAccessory", "LeftShoeAccessory", "RightShoeAccessory", "DressSkirtAccessory"],
    "accessories": ["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory"],
    "face": ["Face", "EyebrowAccessory", "EyelashAccessory"],
    "body": ["Head", "DynamicHead", "Torso", "RightArm", "LeftArm", "LeftLeg", "RightLeg"],
}
RESALE_RESTRICTIONS = {"Limited", "LimitedUnique", "Collectible"}
PRESENCE_STATUS = ["offline", "online", "in-game", "in-studio", "invisible"]

WIDTH = 80
KV_LABEL = 14
PRICE_END = 61
DOLL_COLUMN = 16
FACE_COLUMN = 9
PALETTE = {
    "blue": ((0, 162, 255), 94),
    "green": ((2, 183, 87), 32),
    "orange": ((246, 136, 2), 33),
    "gray": ((138, 141, 145), 90),
    "red": ((229, 72, 77), 31),
    "magenta": ((168, 85, 247), 35),
    "cyan": ((34, 184, 207), 36),
}
STATUS_LOOK = {
    "offline": ("Offline", "(- -)", "gray"),
    "online": ("Online", "(o o)", "blue"),
    "in-game": ("In game", "(^ ^)", "green"),
    "in-studio": ("In Studio", "(> <)", "orange"),
    "invisible": ("Invisible", "(- -)", "gray"),
    "unknown": ("Unknown", "(? ?)", "gray"),
}
OFFLINE_NOTE = "Without signing in, Roblox reports most players as offline."
HIDDEN_NOTE = "Roblox hides the game from signed-out requests."
SLOTS = [
    ("Head", "cyan", ["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "EyebrowAccessory", "EyelashAccessory", "Face", "Head", "DynamicHead"]),
    ("Torso", "green", ["TShirt", "Shirt", "TShirtAccessory", "ShirtAccessory", "JacketAccessory", "SweaterAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory", "Torso", "LeftArm", "RightArm"]),
    ("Hands", "orange", ["Gear"]),
    ("Legs", "blue", ["Pants", "PantsAccessory", "ShortsAccessory", "DressSkirtAccessory", "LeftShoeAccessory", "RightShoeAccessory", "LeftLeg", "RightLeg"]),
    ("Moves", "magenta", []),
    ("Other", "gray", []),
]
MOVES_SLOT = 4
OTHER_SLOT = 5
DOLL = [
    ("    .--.    ", 0, ""),
    ("   ( oo )   ", 0, "1"),
    ("    `--`    ", 0, ""),
    ("  .-|  |-.  ", 1, ""),
    (" /  |  |  \\ ", 1, "2"),
    ("/   |__|   \\", 1, ""),
    ("o   |  |   o", 2, "3"),
    ("    |  |    ", 3, ""),
    ("    |  |    ", 3, "4"),
    ("   _|  |_   ", 3, ""),
    ("  ~ moves ~ ", 4, "5"),
]
PRICE_STYLE = {"for sale": "b", "resale": "b magenta", "free": "green", "off sale": "gray", "unknown": "d"}
PRICE_MARK = {"resale": "*1", "unknown": "*2"}
FOOTNOTES = [
    ("resale", "*1 Limited item, sold only by resellers. The price is the lowest resale price."),
    ("unknown", "*2 Roblox returned no price for this item."),
]
ERROR_LOOK = {
    "not-found": ("(? ?)", "Not found"),
    "rate-limit": ("(x x)", "Slow down"),
    "network": ("(x x)", "No connection"),
    "http": ("(x x)", "Roblox error"),
    "invalid": ("(x x)", "Roblox error"),
}
STATUS_PAGE_FIX = "Check whether Roblox is down: https://status.roblox.com"


class RobloxError(Exception):
    def __init__(self, kind, message, status=None, user_input=None):
        super().__init__(message)
        self.kind = kind
        self.status = status
        self.user_input = user_input


def send(url, body, headers):
    request = urllib.request.Request(
        url,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json", **headers},
        method="GET" if body is None else "POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, response.headers, response.read()
    except urllib.error.HTTPError as err:
        return err.code, err.headers, b""
    except (urllib.error.URLError, OSError) as err:
        raise RobloxError("network", f"Network error: {getattr(err, 'reason', err)}")


def js_number(text):
    number = float(text)
    return int(number) if number.is_integer() and abs(number) < 2**53 else number


def api(url, body=None):
    status, headers, raw = send(url, body, {})
    csrf_token = headers.get("x-csrf-token")
    if status == 403 and csrf_token:
        status, headers, raw = send(url, body, {"x-csrf-token": csrf_token})
    if status == 429:
        raise RobloxError("rate-limit", "Roblox is getting too many requests (HTTP 429).")
    if not 200 <= status < 300:
        raise RobloxError("http", f"Roblox API returned HTTP {status}.", status=status)
    try:
        return json.loads(raw, parse_float=js_number)
    except ValueError as err:
        raise RobloxError("invalid", f"Invalid response from Roblox API: {err}")


def not_found(value):
    return RobloxError("not-found", f'No Roblox user matches "{value}".', user_input=value)


def lookup_user(name):
    data = api(
        "https://users.roblox.com/v1/usernames/users",
        {"usernames": [name], "excludeBannedUsers": False},
    ).get("data")
    if not data:
        raise not_found(name)
    return data[0]


def resolve_user(value):
    if not re.fullmatch(r"[0-9]+", value):
        return lookup_user(value)
    try:
        return api(f"https://users.roblox.com/v1/users/{value}")
    except RobloxError as err:
        if err.status == 404:
            raise not_found(value)
        raise


def group_of(asset_type):
    for group, types in GROUP_BY_TYPE.items():
        if asset_type in types:
            return group
    return "animations" if asset_type.endswith("Animation") else "other"


def price_of(detail):
    if detail is None:
        return {"priceStatus": "unknown", "price": None}
    if detail.get("priceStatus") == "Free":
        return {"priceStatus": "free", "price": None}
    if detail.get("isOffSale") or detail.get("priceStatus") == "Off Sale":
        resellable = RESALE_RESTRICTIONS.intersection(detail.get("itemRestrictions") or [])
        if resellable and (detail.get("lowestResalePrice") or 0) > 0:
            return {"priceStatus": "resale", "price": detail["lowestResalePrice"]}
        return {"priceStatus": "off sale", "price": None}
    price = detail.get("price")
    if isinstance(price, int) and not isinstance(price, bool):
        if price == 0:
            return {"priceStatus": "free", "price": None}
        return {"priceStatus": "for sale", "price": price}
    return {"priceStatus": "unknown", "price": None}


def public_user(user):
    return {"id": user["id"], "name": user["name"], "displayName": user["displayName"]}


def avatar(value):
    user = resolve_user(value)
    av = api(f"https://avatar.roblox.com/v1/users/{user['id']}/avatar")
    thumb = api(f"https://thumbnails.roblox.com/v1/users/avatar?userIds={user['id']}&size=420x420&format=Png")
    details = {}
    if av["assets"]:
        catalog = api(
            "https://catalog.roblox.com/v1/catalog/items/details",
            {"items": [{"itemType": "Asset", "id": a["id"]} for a in av["assets"]]},
        )
        details = {item["id"]: item for item in catalog["data"]}
    items = [
        {
            "group": group_of(a["assetType"]["name"]),
            "assetId": a["id"],
            "name": a["name"],
            "assetType": a["assetType"]["name"],
            **price_of(details.get(a["id"])),
            "catalogUrl": f"https://www.roblox.com/catalog/{a['id']}",
        }
        for a in av["assets"]
    ]
    items.sort(key=lambda item: GROUPS.index(item["group"]))
    image = (thumb.get("data") or [None])[0]
    image_ready = image is not None and image.get("state") == "Completed" and image.get("imageUrl")
    return {
        "user": public_user(user),
        "avatarType": av["playerAvatarType"],
        "imageUrl": image["imageUrl"] if image_ready else None,
        "scales": av["scales"],
        "bodyColors": av["bodyColors"],
        "items": items,
    }


def presence(value):
    user = resolve_user(value)
    p = api("https://presence.roblox.com/v1/presence/users", {"userIds": [user["id"]]})["userPresences"][0]
    status_index = p.get("userPresenceType")
    place_id = p.get("placeId")
    return {
        "user": public_user(user),
        "status": PRESENCE_STATUS[status_index] if status_index in range(len(PRESENCE_STATUS)) else "unknown",
        "lastLocation": p.get("lastLocation") or None,
        "placeId": place_id,
        "universeId": p.get("universeId"),
        "gameId": p.get("gameId"),
        "placeUrl": f"https://www.roblox.com/games/{place_id}" if place_id else None,
        "detailsHidden": not place_id,
    }


class Terminal:
    def __init__(self, stream):
        tty = stream.isatty()
        self.art = tty
        self.color = tty and not os.environ.get("NO_COLOR")
        self.truecolor = os.environ.get("COLORTERM") in ("truecolor", "24bit")


def paint(term, text, style):
    if not term.color or not text:
        return text
    codes = []
    for token in style.split(" "):
        if token == "b":
            codes.append("1")
        elif token == "d":
            codes.append("2")
        else:
            rgb, basic = PALETTE[token]
            codes.append("38;2;" + ";".join(map(str, rgb)) if term.truecolor else str(basic))
    return f"\x1b[{';'.join(codes)}m{text}\x1b[0m"


def char_width(cp):
    if 0x300 <= cp <= 0x36F or 0x200B <= cp <= 0x200F or 0xFE00 <= cp <= 0xFE0F:
        return 0
    wide = (
        0x1100 <= cp <= 0x115F or 0x2E80 <= cp <= 0xA4CF or 0xAC00 <= cp <= 0xD7A3
        or 0xF900 <= cp <= 0xFAFF or 0xFE30 <= cp <= 0xFE4F or 0xFF00 <= cp <= 0xFF60
        or 0xFFE0 <= cp <= 0xFFE6 or 0x1F300 <= cp <= 0x1F64F or 0x1F680 <= cp <= 0x1F6FF
        or 0x1F900 <= cp <= 0x1FAFF or 0x20000 <= cp <= 0x3FFFD
    )
    return 2 if wide else 1


def width(text):
    return sum(char_width(ord(ch)) for ch in text)


def pad_end(text, size):
    return text + " " * max(0, size - width(text))


def wrap(text, limit):
    lines = []
    current = ""
    for word in text.split(" "):
        while width(word) > limit:
            if current:
                lines.append(current)
            current = ""
            head = ""
            for ch in word:
                if head and width(head + ch) > limit:
                    break
                head += ch
            lines.append(head)
            word = word[len(head):]
        if not current:
            current = word
        elif width(current) + 1 + width(word) <= limit:
            current += " " + word
        else:
            lines.append(current)
            current = word
    lines.append(current)
    return lines


def title_rule(term, user):
    title = f"{user['displayName']} (@{user['name']})"
    fill = "━" * max(0, WIDTH - 4 - width(title))
    return f"{paint(term, '━━', 'd')} {paint(term, title, 'b')} {paint(term, fill, 'd')}"


def kv(term, label, value):
    return paint(term, pad_end(label, KV_LABEL), "d") + value


def with_face(term, face, style, lines, pointer):
    figure = [" .---. ", f" {face} ", " '---' "]
    out = []
    for i in range(max(len(figure), len(lines))):
        line = lines[i] if i < len(lines) else ""
        if i >= len(figure):
            out.append(" " * FACE_COLUMN + line if line else "")
        elif line:
            out.append(paint(term, figure[i], style) + (" -" if pointer and i == 1 else "  ") + line)
        else:
            out.append(paint(term, figure[i].rstrip(), style))
    return out


def bubble(term, label, label_style, rest):
    lines = wrap(f"{label}  {rest}" if rest else label, WIDTH - FACE_COLUMN - 4)
    inner = max(width(line) for line in lines)
    edge = "-" * (inner + 2)
    bar = paint(term, "|", "d")
    rows = [paint(term, f".{edge}.", "d")]
    for i, line in enumerate(lines):
        body = paint(term, label, label_style) + line[len(label):] if i == 0 else line
        rows.append(f"{bar} {body}{' ' * (inner - width(line))} {bar}")
    rows.append(paint(term, f"'{edge}'", "d"))
    return rows


def render_user(term, user):
    rows = [
        kv(term, "User ID", str(user["id"])),
        kv(term, "Username", user["name"]),
        kv(term, "Display name", user["displayName"]),
        kv(term, "Verified", "Yes" if user["hasVerifiedBadge"] else "No"),
        kv(term, "Profile", paint(term, f"https://www.roblox.com/users/{user['id']}/profile", "cyan")),
    ]
    return [title_rule(term, user), *(with_face(term, "(o o)", "cyan", rows, False) if term.art else rows)]


def slot_of(asset_type):
    for index, (_, _, types) in enumerate(SLOTS):
        if asset_type in types:
            return index
    return MOVES_SLOT if asset_type.endswith("Animation") else OTHER_SLOT


def price_label(item):
    if item["priceStatus"] in ("for sale", "resale"):
        return f"R$ {item['price']:,}"
    if item["priceStatus"] == "free":
        return "Free"
    if item["priceStatus"] == "off sale":
        return "Off sale"
    return "Unknown"


def item_rows(term, item, last):
    branch, stem = (paint(term, glyph, "d") for glyph in (("└─ ", "   ") if last else ("├─ ", "│  ")))
    price = price_label(item)
    mark = PRICE_MARK.get(item["priceStatus"])
    first, *rest = wrap(item["name"], PRICE_END - 7 - width(price))
    dots = "." * (PRICE_END - 5 - width(first) - width(price))
    marker = f" {paint(term, mark, 'd')}" if mark else ""
    return [
        f"{branch}{first} {paint(term, dots, 'd')} {paint(term, price, PRICE_STYLE.get(item['priceStatus'], 'd'))}{marker}",
        *(stem + line for line in rest),
        stem + paint(term, item["catalogUrl"], "d"),
    ]


def tree_pane(term, slots):
    pane = []
    for index, (name, color, items) in enumerate(slots):
        if not items:
            continue
        if pane:
            pane.append("")
        pane.append(f"{paint(term, f'{index + 1} {name}', f'b {color}')} {paint(term, f'({len(items)})', 'd')}")
        for i, item in enumerate(items):
            pane.extend(item_rows(term, item, i == len(items) - 1))
    return pane or ["No worn items."]


def beside_doll(term, slots, pane):
    out = []
    for i in range(max(len(DOLL), len(pane))):
        line = pane[i] if i < len(pane) else ""
        if i >= len(DOLL):
            out.append(" " * DOLL_COLUMN + line if line else "")
            continue
        figure, slot, mark = DOLL[i]
        style = slots[slot][1] if slots[slot][2] else "d"
        marker = f" {paint(term, mark, f'b {style}')}" if mark else ""
        if line:
            out.append(paint(term, figure, style) + (marker or "  ") + "  " + line)
        elif marker:
            out.append(paint(term, figure, style) + marker)
        else:
            out.append(paint(term, figure.rstrip(), style))
    return out


def render_avatar(term, result):
    lines = [
        title_rule(term, result["user"]),
        kv(term, "User ID", str(result["user"]["id"])),
        kv(term, "Avatar type", result["avatarType"]),
        kv(term, "Worn items", str(len(result["items"]))),
    ]
    if result["imageUrl"]:
        lines += [paint(term, "Avatar image", "d"), paint(term, result["imageUrl"], "cyan")]
    else:
        lines.append(kv(term, "Avatar image", "(not available)"))
    lines.append("")
    slots = [(name, color, []) for name, color, _ in SLOTS]
    for item in result["items"]:
        slots[slot_of(item["assetType"])][2].append(item)
    pane = tree_pane(term, slots)
    lines += beside_doll(term, slots, pane) if term.art else pane
    notes = [note for status, note in FOOTNOTES if any(item["priceStatus"] == status for item in result["items"])]
    if notes:
        lines += [paint(term, "─" * WIDTH, "d"), *(paint(term, note, "d") for note in notes)]
    return lines


def render_presence(term, result):
    label, face, color = STATUS_LOOK[result["status"]]
    location = None if result["status"] == "offline" else result["lastLocation"]
    lines = [title_rule(term, result["user"])]
    if term.art:
        art_label = f"z z z  {label}" if result["status"] == "offline" else label
        lines += with_face(term, face, color, bubble(term, art_label, f"b {color}", location), True)
        if result["placeUrl"]:
            lines.append(" " * FACE_COLUMN + paint(term, result["placeUrl"], "cyan"))
    else:
        lines.append(kv(term, "Status", label))
        if location:
            lines.append(kv(term, "Location", location))
        if result["placeUrl"]:
            lines.append(kv(term, "Place", result["placeUrl"]))
    note = OFFLINE_NOTE if result["status"] == "offline" else HIDDEN_NOTE if result["detailsHidden"] else None
    if note:
        lines.append(paint(term, f"Note: {note}", "d"))
    return lines


def fixes_for(err):
    if err.kind == "not-found":
        keyword = urllib.parse.quote(err.user_input, safe="")
        return [
            "Check the spelling of the username or user ID.",
            "Use the username (after the @), not the display name.",
            f"Search on the website:\nhttps://www.roblox.com/search/users?keyword={keyword}",
        ]
    if err.kind == "rate-limit":
        return ["Wait about a minute, then run the same command again."]
    if err.kind == "network":
        return ["Check your internet connection.", STATUS_PAGE_FIX]
    return ["Try again in a few minutes.", STATUS_PAGE_FIX]


def render_error(term, err):
    face, label = ERROR_LOOK[err.kind]
    if term.art:
        head = with_face(term, face, "red", bubble(term, label, "b red", str(err)), True)
    else:
        head = wrap(f"Error: {err}", WIDTH)
    fixes = []
    for i, fix in enumerate(fixes_for(err)):
        for j, part in enumerate(fix.split("\n")):
            fixes.append(f"  {i + 1}. {part}" if j == 0 else f"     {part}")
    return [*head, "What you can try:", *fixes]


COMMANDS = {"avatar": (avatar, render_avatar), "presence": (presence, render_presence)}


def main():
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    argv = sys.argv[1:]
    if not argv or argv[0] in ("-h", "--help"):
        print(HELP)
        sys.exit(0 if argv else 1)
    if argv[0] == "--version":
        print(version("rblx-cli"))
        return
    command, rest = argv[0], argv[1:]
    args = [arg for arg in rest if arg != "--json"]
    as_json = len(args) != len(rest)
    out = Terminal(sys.stdout)
    try:
        if command == "user" and not as_json and len(args) == 1:
            print("\n".join(render_user(out, lookup_user(args[0]))))
        elif command in COMMANDS and len(args) == 1:
            run, render = COMMANDS[command]
            result = run(args[0])
            print(json.dumps(result, indent=2, ensure_ascii=False) if as_json else "\n".join(render(out, result)))
        else:
            print(HELP, file=sys.stderr)
            sys.exit(1)
    except RobloxError as err:
        print("\n".join(render_error(Terminal(sys.stderr), err)), file=sys.stderr)
        sys.exit(1)
