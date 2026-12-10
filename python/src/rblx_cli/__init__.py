import json
import os
import re
import sys
import urllib.error
import urllib.request
from datetime import datetime, timedelta, timezone
from importlib.metadata import version

HELP = """Usage: rblx <command> [args]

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
badges for more."""

GROUPS = ["clothing", "accessories", "face", "body", "animations", "other"]
GROUP_BY_TYPE = {
    "clothing": ["TShirt", "Shirt", "Pants", "TShirtAccessory", "ShirtAccessory", "PantsAccessory", "JacketAccessory", "SweaterAccessory", "ShortsAccessory", "LeftShoeAccessory", "RightShoeAccessory", "DressSkirtAccessory"],
    "accessories": ["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory"],
    "face": ["Face", "EyebrowAccessory", "EyelashAccessory"],
    "body": ["Head", "DynamicHead", "Torso", "RightArm", "LeftArm", "LeftLeg", "RightLeg"],
}
RESALE_RESTRICTIONS = {"Limited", "LimitedUnique", "Collectible"}
PRESENCE_STATUS = ["offline", "online", "in-game", "in-studio", "invisible"]
PRICED_TOTALS = {"for sale": "forSale", "resale": "resale"}
UNPRICED_TOTALS = {"free": "free", "off sale": "offSale", "unknown": "unknown"}

MAX_ID = 9007199254740991
MAX_RANKED = 10
DEFAULT_CATALOG_LIMIT = 10
MAX_CATALOG_LIMIT = 30
CATALOG_LISTS = {
    "trending": {"sort": "SortType=1&SortAggregation=3", "pages": 5, "recentDays": 60, "title": "Trending this week", "heading": "Trending"},
    "new": {"sort": "SortType=3", "pages": 1, "recentDays": None, "title": "New in the catalog", "heading": "New"},
}
CATALOG_CATEGORIES = {"clothing": 3, "accessories": 11, "animations": 12}
CATALOG_PATHS = {"Asset": "catalog", "Bundle": "bundles"}
FLAG_OPTIONS = ["json", "all"]
VALUE_OPTIONS = ["by", "creator", "category", "limit"]
FATAL_KINDS = ["rate-limit", "network"]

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
SALE_MARK = "*3"
FOOTNOTES = [
    ("*1", "Limited item, sold only by resellers. The price is the lowest resale price."),
    ("*2", "Roblox returned no price for this item."),
    (SALE_MARK, "On sale now. The price shown is the base price."),
]
STATUS_PAGE_FIX = "Check whether Roblox is down: https://status.roblox.com"
RETRY_FIXES = ["Try again in a few minutes.", STATUS_PAGE_FIX]
ERROR_LOOK = {
    "not-found": ("(? ?)", "Not found", []),
    "hidden": ("(- -)", "Hidden", []),
    "rate-limit": ("(x x)", "Slow down", ["Wait about a minute, then run the same command again."]),
    "network": ("(x x)", "No connection", ["Check your internet connection.", STATUS_PAGE_FIX]),
    "http": ("(x x)", "Roblox error", RETRY_FIXES),
    "invalid": ("(x x)", "Roblox error", RETRY_FIXES),
    "usage": ("(? ?)", "Check the command", []),
}
OUTFIT_LIST_FIX = "List a user's outfit IDs with: rblx outfits <user>"
PLACE_FIX = "Use the number after /games/ in the game's web address, for example\n920587237 in https://www.roblox.com/games/920587237/Adopt-Me"
GAMES_PATH = "roblox.com/games/"
UNRESERVED = frozenset(b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.~")
ASCII_LOWER = str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz")


class CliError(Exception):
    def __init__(self, kind, message, fixes=None):
        super().__init__(message)
        self.kind = kind
        self.message = message
        self.fixes = fixes


def usage(message, fix):
    return CliError("usage", message, [fix])


def user_not_found(value):
    return CliError("not-found", f'No Roblox user matches "{value}".', [
        "Check the spelling of the username or user ID.",
        "Use the username (after the @), not the display name.",
        f"Search on the website:\nhttps://www.roblox.com/search/users?keyword={percent_encode(value)}",
    ])


def game_not_found(place_id):
    return CliError("not-found", f"No Roblox game has the place ID {place_id}.", [
        "Copy the number after /games/ in the game's web address.",
        f"Check that the game page opens:\nhttps://www.roblox.com/games/{place_id}",
    ])


def game_hidden(place_id):
    return CliError("hidden", f"Roblox hides the game with the place ID {place_id} from signed-out requests.", [
        f"Open the game page in a browser:\nhttps://www.roblox.com/games/{place_id}",
    ])


def outfit_not_found(outfit_id):
    return CliError("not-found", f"No saved outfit has the ID {outfit_id}.", [OUTFIT_LIST_FIX])


def creator_not_found(name):
    return CliError("not-found", f'No Roblox user or group is named "{name}".', [
        "Check the spelling of the creator name.",
        "Use the user or group name, not the display name.",
    ])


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
        raise CliError("network", f"Network error: {getattr(err, 'reason', err)}")


def js_number(text):
    number = float(text)
    return int(number) if number.is_integer() and abs(number) < 2**53 else number


def api(url, body=None, missing=None):
    status, headers, raw = send(url, body, {})
    csrf_token = headers.get("x-csrf-token")
    if status == 403 and csrf_token:
        status, headers, raw = send(url, body, {"x-csrf-token": csrf_token})
    if status == 429:
        raise CliError("rate-limit", "Roblox is getting too many requests (HTTP 429).")
    if status == 404 and missing is not None:
        raise missing
    if not 200 <= status < 300:
        raise CliError("http", f"Roblox API returned HTTP {status}.")
    try:
        return json.loads(raw, parse_float=js_number)
    except ValueError as err:
        raise CliError("invalid", f"Invalid response from Roblox API: {err}")


def collect(url, list_key, cursor_key, cursor_param):
    page = api(url)
    found = list(page[list_key])
    while isinstance(page.get(cursor_key), str) and page[cursor_key] != "":
        page = api(f"{url}&{cursor_param}={percent_encode(page[cursor_key])}")
        found.extend(page[list_key])
    return found


def is_digits(text):
    return re.fullmatch(r"[0-9]+", text) is not None


def is_number(value):
    return isinstance(value, (int, float)) and not isinstance(value, bool)


def is_safe_integer(value):
    return isinstance(value, int) and not isinstance(value, bool) and abs(value) <= MAX_ID


def digit_value(text):
    digits = text.lstrip("0") or "0"
    # Python refuses int() on more than 4300 digits; past 16 digits the value already exceeds MAX_ID.
    return int(digits) if len(digits) <= len(str(MAX_ID)) else MAX_ID + 1


def parse_id(text):
    if not is_digits(text):
        return None
    value = digit_value(text)
    return str(value) if 1 <= value <= MAX_ID else None


def strip_prefix(text, prefixes):
    for prefix in prefixes:
        if text.startswith(prefix):
            return text[len(prefix):]
    return text


def place_digits(value):
    if is_digits(value):
        return value
    rest = strip_prefix(strip_prefix(value, ["https://", "http://"]), ["www.", "web."])
    if not rest.startswith(GAMES_PATH):
        return ""
    tail = rest[len(GAMES_PATH):]
    end = 0
    while end < len(tail) and "0" <= tail[end] <= "9":
        end += 1
    return tail[:end] if end == len(tail) or tail[end] in "/?#" else ""


def parse_place(value):
    place_id = parse_id(place_digits(value))
    if not place_id:
        raise usage(f'"{value}" is not a place ID or a game URL.', PLACE_FIX)
    return place_id


def parse_outfit_id(value):
    outfit_id = parse_id(value)
    if not outfit_id:
        raise usage(f'"{value}" is not an outfit ID.', OUTFIT_LIST_FIX)
    return outfit_id


def parse_rank(inputs, options):
    by = options["by"]
    if by not in RANK_BY:
        raise usage(f'--by must be value, friends, or followers, not "{by}".', "Example: rblx rank --by value builderman Roblox")
    if len(inputs) > MAX_RANKED:
        raise usage(f"rank takes at most {MAX_RANKED} users, but got {len(inputs)}.", f"Split the users into groups of {MAX_RANKED} or fewer.")
    return {"by": by, "inputs": inputs}


def parse_catalog(inputs, options):
    list_name = inputs[0]
    if list_name not in CATALOG_LISTS:
        raise usage(f'catalog takes trending or new, not "{list_name}".', "Example: rblx catalog trending")
    category = options.get("category")
    if category is not None and category not in CATALOG_CATEGORIES:
        raise usage(f'--category must be clothing, accessories, or animations, not "{category}".', "Leave out --category to list every category.")
    limit = DEFAULT_CATALOG_LIMIT
    if "limit" in options:
        limit = digit_value(options["limit"]) if is_digits(options["limit"]) else 0
        if limit < 1 or limit > MAX_CATALOG_LIMIT:
            raise usage(f'--limit must be a whole number from 1 to {MAX_CATALOG_LIMIT}, not "{options["limit"]}".', f"Example: rblx catalog new --limit {MAX_CATALOG_LIMIT}")
    return {"list": list_name, "creator": options.get("creator"), "category": category, "limit": limit}


def find_user(name):
    data = api(
        "https://users.roblox.com/v1/usernames/users",
        {"usernames": [name], "excludeBannedUsers": False},
    ).get("data")
    return data[0] if data else None


def lookup_user(name):
    user = find_user(name)
    if user is None:
        raise user_not_found(name)
    return user


def resolve_user(value):
    if is_digits(value):
        user = api(f"https://users.roblox.com/v1/users/{value}", missing=user_not_found(value))
    else:
        user = lookup_user(value)
    return {"id": user["id"], "name": user["name"], "displayName": user["displayName"]}


def resolve_game(place_id):
    universe_id = api(f"https://apis.roblox.com/universes/v1/places/{place_id}/universe").get("universeId")
    if universe_id is None:
        raise game_not_found(place_id)
    data = api(f"https://games.roblox.com/v1/games?universeIds={universe_id}")["data"]
    found = next((g for g in data if g.get("id") == universe_id), None)
    if found is None:
        raise game_hidden(place_id)
    return found


def game_ref(found):
    return {
        "universeId": found["id"],
        "placeId": found["rootPlaceId"],
        "name": found["name"],
        "url": f"https://www.roblox.com{found['canonicalUrlPath']}",
    }


def avatar_of(user_id):
    return api(f"https://avatar.roblox.com/v1/users/{user_id}/avatar")


def friend_count(user_id, list_name):
    return api(f"https://friends.roblox.com/v1/users/{user_id}/{list_name}/count")["count"]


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
    if is_number(price):
        return {"priceStatus": "free", "price": None} if price == 0 else {"priceStatus": "for sale", "price": price}
    return {"priceStatus": "unknown", "price": None}


def pass_price(game_pass):
    base = game_pass.get("userBasePriceInRobux")
    if not game_pass.get("isForSale"):
        return {"priceStatus": "off sale", "price": None, "salePrice": None}
    if not is_number(base):
        return {"priceStatus": "unknown", "price": None, "salePrice": None}
    if base == 0:
        return {"priceStatus": "free", "price": None, "salePrice": None}
    price = game_pass.get("price")
    sale_price = price if is_number(price) and price < base else None
    return {"priceStatus": "for sale", "price": base, "salePrice": sale_price}


def price_details(asset_ids):
    if not asset_ids:
        return {}
    data = api(
        "https://catalog.roblox.com/v1/catalog/items/details",
        {"items": [{"itemType": "Asset", "id": asset_id} for asset_id in asset_ids]},
    )["data"]
    return {item["id"]: item for item in data}


def worn_items(assets, details):
    items = [
        {
            "group": group_of(a["assetType"]["name"]),
            "assetId": a["id"],
            "name": a["name"],
            "assetType": a["assetType"]["name"],
            **price_of(details.get(a["id"])),
            "catalogUrl": f"https://www.roblox.com/catalog/{a['id']}",
        }
        for a in assets
    ]
    return sorted(items, key=lambda item: GROUPS.index(item["group"]))


def totals_of(items):
    totals = {"robux": 0, "forSale": {"robux": 0, "count": 0}, "resale": {"robux": 0, "count": 0}, "free": 0, "offSale": 0, "unknown": 0}
    for item in items:
        priced = PRICED_TOTALS.get(item["priceStatus"])
        if priced:
            totals[priced]["robux"] += item["price"]
            totals[priced]["count"] += 1
        else:
            totals[UNPRICED_TOTALS[item["priceStatus"]]] += 1
    totals["robux"] = totals["forSale"]["robux"] + totals["resale"]["robux"]
    return totals


def uncounted(totals):
    return totals["offSale"] + totals["unknown"]


def avatar(value):
    user = resolve_user(value)
    av = avatar_of(user["id"])
    thumb = api(f"https://thumbnails.roblox.com/v1/users/avatar?userIds={user['id']}&size=420x420&format=Png")
    items = worn_items(av["assets"], price_details([a["id"] for a in av["assets"]]))
    image = (thumb.get("data") or [None])[0]
    image_ready = image is not None and image.get("state") == "Completed" and image.get("imageUrl")
    return {
        "user": user,
        "avatarType": av["playerAvatarType"],
        "imageUrl": image["imageUrl"] if image_ready else None,
        "scales": av["scales"],
        "bodyColors": av["bodyColors"],
        "items": items,
        "totals": totals_of(items),
    }


def presence(value):
    user = resolve_user(value)
    p = api("https://presence.roblox.com/v1/presence/users", {"userIds": [user["id"]]})["userPresences"][0]
    status_index = p.get("userPresenceType")
    place_id = p.get("placeId")
    return {
        "user": user,
        "status": PRESENCE_STATUS[status_index] if status_index in range(len(PRESENCE_STATUS)) else "unknown",
        "lastLocation": p.get("lastLocation") or None,
        "placeId": place_id,
        "universeId": p.get("universeId"),
        "gameId": p.get("gameId"),
        "placeUrl": f"https://www.roblox.com/games/{place_id}" if place_id else None,
        "detailsHidden": not place_id,
    }


def social(value):
    user = resolve_user(value)
    friends = friend_count(user["id"], "friends")
    followers = friend_count(user["id"], "followers")
    following = friend_count(user["id"], "followings")
    return {"user": user, "friends": friends, "followers": followers, "following": following}


def outfits(query):
    user = resolve_user(query["input"])
    saved = collect(f"https://avatar.roblox.com/v2/avatar/users/{user['id']}/outfits?page=1&itemsPerPage=1000", "data", "paginationToken", "paginationToken")
    kept = saved if query["all"] else [o for o in saved if o.get("outfitType") == "Avatar"]
    if not all(is_safe_integer(o.get("id")) for o in kept):
        raise CliError("invalid", f"Roblox returned an outfit ID above {MAX_ID}, which rblx cannot handle.")
    return {"user": user, "outfits": [{"id": o["id"], "name": o["name"], "outfitType": o["outfitType"]} for o in kept]}


def outfit(outfit_id):
    detail = api(f"https://avatar.roblox.com/v1/outfits/{outfit_id}/details", missing=outfit_not_found(outfit_id))
    items = worn_items(detail["assets"], price_details([a["id"] for a in detail["assets"]]))
    return {
        "id": detail["id"],
        "name": detail["name"],
        "outfitType": detail["outfitType"],
        "avatarType": detail["playerAvatarType"],
        "scales": detail["scale"],
        "bodyColors": detail["bodyColors"],
        "items": items,
        "totals": totals_of(items),
    }


def compare(inputs):
    first_input, second_input = inputs
    first = resolve_user(first_input)
    first_avatar = avatar_of(first["id"])
    second = resolve_user(second_input)
    second_avatar = avatar_of(second["id"])
    ids = [a["id"] for a in first_avatar["assets"]]
    for asset in second_avatar["assets"]:
        if asset["id"] not in ids:
            ids.append(asset["id"])
    details = price_details(ids)
    first_items = worn_items(first_avatar["assets"], details)
    second_items = worn_items(second_avatar["assets"], details)
    first_ids = {item["assetId"] for item in first_items}
    second_ids = {item["assetId"] for item in second_items}
    only_first = [item for item in first_items if item["assetId"] not in second_ids]
    return {
        "users": [
            {"user": first, "worn": len(first_items), "totals": totals_of(first_items)},
            {"user": second, "worn": len(second_items), "totals": totals_of(second_items)},
        ],
        "both": [item for item in first_items if item["assetId"] in second_ids],
        "onlyFirst": only_first,
        "onlySecond": [item for item in second_items if item["assetId"] not in first_ids],
        "toDressLikeFirst": totals_of(only_first),
    }


def worn_value(user):
    av = avatar_of(user["id"])
    totals = totals_of(worn_items(av["assets"], price_details([a["id"] for a in av["assets"]])))
    return {"value": totals["robux"], "totals": totals}


RANK_BY = {
    "value": {"title": "worn item value", "measure": worn_value, "label": lambda n: f"R$ {thousands(n)}"},
    "friends": {"title": "friends", "measure": lambda user: {"value": friend_count(user["id"], "friends")}, "label": lambda n: thousands(n)},
    "followers": {"title": "followers", "measure": lambda user: {"value": friend_count(user["id"], "followers")}, "label": lambda n: thousands(n)},
}


def rank(query):
    scored = []
    failed = []
    for value in query["inputs"]:
        try:
            user = resolve_user(value)
            scored.append({"user": user, **RANK_BY[query["by"]]["measure"](user)})
        except CliError as err:
            if err.kind in FATAL_KINDS:
                raise
            failed.append({"input": value, "error": err.kind, "message": err.message})
    scored.sort(key=lambda row: row["value"], reverse=True)
    ranked = []
    for i, row in enumerate(scored):
        place = ranked[i - 1]["rank"] if i > 0 and row["value"] == scored[i - 1]["value"] else i + 1
        ranked.append({"rank": place, **row})
    return {"by": query["by"], "ranked": ranked, "failed": failed}


def utc_date(moment):
    return moment.date().isoformat()


def check_creator(name):
    if find_user(name) is not None:
        return
    data = api(f"https://groups.roblox.com/v1/groups/search/lookup?groupName={percent_encode(name)}").get("data")
    wanted = ascii_lower(name)
    if not any(ascii_lower(group["name"]) == wanted for group in data or []):
        raise creator_not_found(name)


def catalog_item(item):
    return {
        "itemType": item["itemType"],
        "id": item["id"],
        "name": item["name"],
        "creator": {"name": item["creatorName"], "type": item["creatorType"]},
        "favorites": item["favoriteCount"],
        "created": item["itemCreatedUtc"],
        **price_of(item),
        "url": f"https://www.roblox.com/{CATALOG_PATHS[item['itemType']]}/{item['id']}",
    }


def catalog(query):
    kind = CATALOG_LISTS[query["list"]]
    creator = query["creator"]
    params = []
    if query["category"] is not None:
        params.append(f"Category={CATALOG_CATEGORIES[query['category']]}")
    if creator is not None:
        params.append(f"CreatorName={percent_encode(creator)}")
    params += [kind["sort"], "Limit=30"]
    url = f"https://catalog.roblox.com/v1/search/items/details?{'&'.join(params)}"
    since = None if kind["recentDays"] is None else utc_date(datetime.now(timezone.utc) - timedelta(days=kind["recentDays"]))
    items = []
    scanned = 0
    pages = 0
    cursor = None
    while True:
        page = api(url if cursor is None else f"{url}&Cursor={percent_encode(cursor)}")
        data = page.get("data")
        if data is None:
            data = []
        pages += 1
        if pages == 1 and creator is not None and not data:
            check_creator(creator)
        scanned += len(data)
        for item in data:
            if since is None or item["itemCreatedUtc"][:10] >= since:
                items.append(catalog_item(item))
        cursor = page.get("nextPageCursor")
        if not (len(items) < query["limit"] and cursor is not None and pages < kind["pages"]):
            break
    return {"list": query["list"], "creator": creator, "category": query["category"], "since": since, "scanned": scanned, "items": items[:query["limit"]]}


def game(place_id):
    found = resolve_game(place_id)
    data = api(f"https://games.roblox.com/v1/games/votes?universeIds={found['id']}")["data"]
    votes = next((v for v in data if v.get("id") == found["id"]), None)
    return {
        "universeId": found["id"],
        "placeId": found["rootPlaceId"],
        "name": found["name"],
        "creator": {"id": found["creator"]["id"], "name": found["creator"]["name"], "type": found["creator"]["type"]},
        "genre": found.get("genre_l1") or None,
        "subgenre": found.get("genre_l2") or None,
        "playing": found["playing"],
        "visits": found["visits"],
        "favorites": found["favoritedCount"],
        "upVotes": votes["upVotes"] if votes is not None else None,
        "downVotes": votes["downVotes"] if votes is not None else None,
        "maxPlayers": found["maxPlayers"],
        "created": found["created"],
        "updated": found["updated"],
        "url": f"https://www.roblox.com{found['canonicalUrlPath']}",
    }


def passes(place_id):
    found = resolve_game(place_id)
    found_passes = collect(f"https://apis.roblox.com/game-passes/v1/universes/{found['id']}/game-passes?passView=Full&pageSize=100", "gamePasses", "nextPageToken", "pageToken")
    return {**game_ref(found), "passes": [{"id": p["id"], "name": p["name"], **pass_price(p)} for p in found_passes]}


def badges(place_id):
    found = resolve_game(place_id)
    found_badges = collect(f"https://badges.roblox.com/v1/universes/{found['id']}/badges?limit=100&sortOrder=Asc", "data", "nextPageCursor", "cursor")
    return {
        **game_ref(found),
        "badges": [
            {
                "id": badge["id"],
                "name": badge["name"],
                "description": badge["displayDescription"],
                "enabled": badge["enabled"],
                "awarded": badge["statistics"]["awardedCount"],
                "awardedPastDay": badge["statistics"]["pastDayAwardedCount"],
                "created": badge["created"],
                "url": f"https://www.roblox.com/badges/{badge['id']}",
            }
            for badge in found_badges
        ],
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


def thousands(n):
    return re.sub(r"\B(?=(\d{3})+(?!\d))", ",", str(n), flags=re.ASCII)


def percent_encode(text):
    return "".join(chr(byte) if byte in UNRESERVED else f"%{byte:02X}" for byte in text.encode())


def ascii_lower(text):
    return text.translate(ASCII_LOWER)


def count_of(n):
    return "1 item" if n == 1 else f"{n} items"


def user_title(user):
    return f"{user['displayName']} (@{user['name']})"


def title_rule(term, title):
    fill = "━" * max(0, WIDTH - 4 - width(title))
    return f"{paint(term, '━━', 'd')} {paint(term, title, 'b')} {paint(term, fill, 'd')}"


def kv(term, label, value):
    return paint(term, pad_end(label, max(KV_LABEL, width(label) + 2)), "d") + value


def heading(term, label, count):
    return f"{paint(term, label, 'b')} {paint(term, f'({count})', 'd')}"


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


def entry_rows(term, branch, stem, entry):
    first, *rest = wrap(entry["name"], PRICE_END - 7 - width(entry["value"]))
    dots = "." * (PRICE_END - 5 - width(first) - width(entry["value"]))
    mark = f" {paint(term, entry['mark'], 'd')}" if entry.get("mark") else ""
    rows = [f"{branch}{first} {paint(term, dots, 'd')} {paint(term, entry['value'], entry['style'])}{mark}"]
    rows += [stem + line for line in rest]
    for line in entry.get("lines") or []:
        rows += [stem + part for part in wrap(line, WIDTH - 3)]
    if entry.get("url"):
        rows.append(stem + paint(term, entry["url"], "d"))
    return rows


def tree_rows(term, entries):
    tee, bar, elbow, blank = (paint(term, glyph, "d") for glyph in ("├─ ", "│  ", "└─ ", "   "))
    rows = []
    for i, entry in enumerate(entries):
        rows += entry_rows(term, elbow, blank, entry) if i == len(entries) - 1 else entry_rows(term, tee, bar, entry)
    return rows


def list_rows(term, label, entries, empty):
    return [heading(term, label, len(entries)), *tree_rows(term, entries)] if entries else [empty]


def section_rows(term, sections):
    lines = []
    for label, entries in sections:
        if lines:
            lines.append("")
        lines += [heading(term, label, len(entries)), *tree_rows(term, entries)]
    return lines


def footnote_lines(term, entries):
    notes = [(mark, note) for mark, note in FOOTNOTES if any(entry.get("mark") == mark for entry in entries)]
    if not notes:
        return []
    return [paint(term, "─" * WIDTH, "d"), *(paint(term, f"{mark} {note}", "d") for mark, note in notes)]


def price_label(item):
    if item["priceStatus"] in ("for sale", "resale"):
        return f"R$ {thousands(item['price'])}"
    if item["priceStatus"] == "free":
        return "Free"
    if item["priceStatus"] == "off sale":
        return "Off sale"
    return "Unknown"


def price_entry(item):
    return {"name": item["name"], "value": price_label(item), "style": PRICE_STYLE[item["priceStatus"]], "mark": PRICE_MARK.get(item["priceStatus"])}


def worn_entry(item):
    return {**price_entry(item), "url": item["catalogUrl"]}


def total_lines(term, totals):
    breakdown = f"  (for sale R$ {thousands(totals['forSale']['robux'])} + resale R$ {thousands(totals['resale']['robux'])})" if totals["resale"]["count"] else ""
    lines = [kv(term, "Total value", f"R$ {thousands(totals['robux'])}{breakdown}")]
    parts = [f"{label} {n}" for label, n in (("Off sale", totals["offSale"]), ("Unknown", totals["unknown"])) if n > 0]
    if parts:
        lines.append(kv(term, "Not counted", f"{count_of(uncounted(totals))}  ({', '.join(parts)})"))
    return lines


def render_user(term, user, _query):
    rows = [
        kv(term, "User ID", str(user["id"])),
        kv(term, "Username", user["name"]),
        kv(term, "Display name", user["displayName"]),
        kv(term, "Verified", "Yes" if user.get("hasVerifiedBadge") else "No"),
        kv(term, "Profile", paint(term, f"https://www.roblox.com/users/{user['id']}/profile", "cyan")),
    ]
    return [title_rule(term, user_title(user)), *(with_face(term, "(o o)", "cyan", rows, False) if term.art else rows)]


def slot_of(asset_type):
    for index, (_, _, types) in enumerate(SLOTS):
        if asset_type in types:
            return index
    return MOVES_SLOT if asset_type.endswith("Animation") else OTHER_SLOT


def tree_pane(term, slots):
    pane = []
    for index, (name, color, entries) in enumerate(slots):
        if not entries:
            continue
        if pane:
            pane.append("")
        pane += [f"{paint(term, f'{index + 1} {name}', f'b {color}')} {paint(term, f'({len(entries)})', 'd')}", *tree_rows(term, entries)]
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


def doll_lines(term, items):
    slots = [(name, color, []) for name, color, _ in SLOTS]
    for item in items:
        slots[slot_of(item["assetType"])][2].append(worn_entry(item))
    pane = tree_pane(term, slots)
    body = beside_doll(term, slots, pane) if term.art else pane
    return [*body, *footnote_lines(term, [entry for _, _, entries in slots for entry in entries])]


def render_avatar(term, result, _query):
    lines = [
        title_rule(term, user_title(result["user"])),
        kv(term, "User ID", str(result["user"]["id"])),
        kv(term, "Avatar type", result["avatarType"]),
        kv(term, "Worn items", str(len(result["items"]))),
        *total_lines(term, result["totals"]),
    ]
    if result["imageUrl"]:
        lines += [paint(term, "Avatar image", "d"), paint(term, result["imageUrl"], "cyan")]
    else:
        lines.append(kv(term, "Avatar image", "(not available)"))
    return [*lines, "", *doll_lines(term, result["items"])]


def render_presence(term, result, _query):
    label, face, color = STATUS_LOOK[result["status"]]
    location = None if result["status"] == "offline" else result["lastLocation"]
    lines = [title_rule(term, user_title(result["user"]))]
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


def render_social(term, result, _query):
    rows = [
        kv(term, "User ID", str(result["user"]["id"])),
        kv(term, "Username", result["user"]["name"]),
        kv(term, "Friends", thousands(result["friends"])),
        kv(term, "Followers", thousands(result["followers"])),
        kv(term, "Following", thousands(result["following"])),
    ]
    return [title_rule(term, user_title(result["user"])), *(with_face(term, "(o o)", "cyan", rows, False) if term.art else rows)]


def render_outfits(term, result, _query):
    entries = [{"name": o["name"], "value": o["outfitType"], "style": "d", "lines": [f"Outfit ID {o['id']}"]} for o in result["outfits"]]
    return [title_rule(term, user_title(result["user"])), *list_rows(term, "Saved outfits", entries, "No saved outfits.")]


def render_outfit(term, result, _query):
    return [
        title_rule(term, result["name"]),
        kv(term, "Outfit ID", str(result["id"])),
        kv(term, "Avatar type", result["avatarType"]),
        kv(term, "Worn items", str(len(result["items"]))),
        *total_lines(term, result["totals"]),
        "",
        *doll_lines(term, result["items"]),
    ]


def render_compare(term, result, _query):
    first, second = (side["user"]["name"] for side in result["users"])
    sections = [
        (label, [worn_entry(item) for item in items])
        for label, items in (("Both", result["both"]), (f"Only {first}", result["onlyFirst"]), (f"Only {second}", result["onlySecond"]))
    ]
    dress = result["toDressLikeFirst"]
    missing = uncounted(dress)
    unpriced = f"  ({missing} without a price)" if missing > 0 else ""
    return [
        title_rule(term, f"{first} vs {second}"),
        *(kv(term, side["user"]["name"], f"R$ {thousands(side['totals']['robux'])}  ({side['worn']} worn)") for side in result["users"]),
        "",
        *section_rows(term, sections),
        "",
        f"To dress like {first}: R$ {thousands(dress['robux'])}{unpriced}",
        *footnote_lines(term, [entry for _, entries in sections for entry in entries]),
    ]


def render_rank(term, result, _query):
    metric = RANK_BY[result["by"]]
    lines = [title_rule(term, f"Ranked by {metric['title']}")]
    for row in result["ranked"]:
        missing = uncounted(row["totals"]) if "totals" in row else 0
        entry = {"name": row["user"]["name"], "value": metric["label"](row["value"]), "style": "b", "lines": [f"{count_of(missing)} not counted"] if missing > 0 else []}
        lines += entry_rows(term, pad_end(str(row["rank"]), 3), "   ", entry)
    for fail in result["failed"]:
        lines += entry_rows(term, "-  ", "   ", {"name": fail["input"], "value": ERROR_LOOK[fail["error"]][1], "style": "d"})
    return lines


def render_catalog(term, result, query):
    kind = CATALOG_LISTS[result["list"]]
    lines = [title_rule(term, kind["title"])]
    if result["creator"] is not None:
        lines.append(kv(term, "Creator", result["creator"]))
    if result["category"] is not None:
        lines.append(kv(term, "Category", result["category"]))
    if len(lines) > 1:
        lines.append("")
    entries = []
    for item in result["items"]:
        favorites = f"{thousands(item['favorites'])} {'favorite' if item['favorites'] == 1 else 'favorites'}"
        entries.append({**price_entry(item), "lines": [f"by {item['creator']['name']} · {favorites} · {item['created'][:10]}"], "url": item["url"]})
    lines += [*list_rows(term, kind["heading"], entries, "No catalog items."), *footnote_lines(term, entries)]
    if kind["recentDays"] is not None and len(result["items"]) < query["limit"] and result["scanned"] > 0:
        lines.append(paint(term, f"Note: {len(result['items'])} of the top {count_of(result['scanned'])} this week were made in the last {kind['recentDays']} days.", "d"))
    return lines


def render_game(term, result, _query):
    if result["genre"] is None:
        genre = "(not set)"
    elif result["subgenre"] is None:
        genre = result["genre"]
    else:
        genre = f"{result['genre']} / {result['subgenre']}"
    votes = "(not available)" if result["upVotes"] is None else f"{thousands(result['upVotes'])} up / {thousands(result['downVotes'])} down"
    return [
        title_rule(term, result["name"]),
        kv(term, "Universe ID", str(result["universeId"])),
        kv(term, "Place ID", str(result["placeId"])),
        kv(term, "Creator", f"{result['creator']['name']} ({result['creator']['type']})"),
        kv(term, "Genre", genre),
        kv(term, "Playing", thousands(result["playing"])),
        kv(term, "Visits", thousands(result["visits"])),
        kv(term, "Favorites", thousands(result["favorites"])),
        kv(term, "Votes", votes),
        kv(term, "Max players", str(result["maxPlayers"])),
        kv(term, "Created", result["created"][:10]),
        kv(term, "Updated", result["updated"][:10]),
        kv(term, "Page", paint(term, result["url"], "cyan")),
    ]


def pass_entry(game_pass):
    entry = price_entry(game_pass)
    if game_pass["salePrice"] is None:
        return entry
    return {**entry, "mark": SALE_MARK, "lines": [f"Sale price R$ {thousands(game_pass['salePrice'])}"]}


def render_passes(term, result, _query):
    for_sale = [pass_entry(p) for p in result["passes"] if p["priceStatus"] != "off sale"]
    off_sale = [pass_entry(p) for p in result["passes"] if p["priceStatus"] == "off sale"]
    body = section_rows(term, [("For sale", for_sale), ("Off sale", off_sale)]) if result["passes"] else ["No game passes."]
    return [title_rule(term, result["name"]), kv(term, "Page", paint(term, result["url"], "cyan")), "", *body, *footnote_lines(term, [*for_sale, *off_sale])]


def badge_entry(badge):
    past_day = f"{thousands(badge['awardedPastDay'])} in the past day"
    return {
        "name": badge["name"],
        "value": f"{thousands(badge['awarded'])} awarded",
        "style": "b",
        "lines": [past_day if badge["enabled"] else f"Disabled · {past_day}"],
        "url": badge["url"],
    }


def render_badges(term, result, _query):
    return [title_rule(term, result["name"]), *list_rows(term, "Badges", [badge_entry(badge) for badge in result["badges"]], "No badges.")]


def render_error(term, err):
    face, label, default_fixes = ERROR_LOOK[err.kind]
    if term.art:
        head = with_face(term, face, "red", bubble(term, label, "b red", err.message), True)
    else:
        head = wrap(f"Error: {err.message}", WIDTH)
    fixes = []
    for i, fix in enumerate(default_fixes if err.fixes is None else err.fixes):
        for j, part in enumerate(fix.split("\n")):
            fixes.append(f"  {i + 1}. {part}" if j == 0 else f"     {part}")
    return [*head, "What you can try:", *fixes]


def single(inputs, _options):
    return inputs[0]


def place(inputs, _options):
    return parse_place(inputs[0])


COMMANDS = {
    "user": {"args": (1, 1), "options": [], "parse": single, "run": lookup_user, "render": render_user},
    "avatar": {"args": (1, 1), "options": ["json"], "parse": single, "run": avatar, "render": render_avatar},
    "presence": {"args": (1, 1), "options": ["json"], "parse": single, "run": presence, "render": render_presence},
    "social": {"args": (1, 1), "options": ["json"], "parse": single, "run": social, "render": render_social},
    "outfits": {"args": (1, 1), "options": ["json", "all"], "parse": lambda inputs, options: {"input": inputs[0], "all": options.get("all") is True}, "run": outfits, "render": render_outfits},
    "outfit": {"args": (1, 1), "options": ["json"], "parse": lambda inputs, _options: parse_outfit_id(inputs[0]), "run": outfit, "render": render_outfit},
    "compare": {"args": (2, 2), "options": ["json"], "parse": lambda inputs, _options: inputs, "run": compare, "render": render_compare},
    "rank": {"args": (1, float("inf")), "options": ["json", "by"], "required": ["by"], "parse": parse_rank, "run": rank, "render": render_rank, "failed": lambda result: len(result["failed"]) > 0},
    "catalog": {"args": (1, 1), "options": ["json", "creator", "category", "limit"], "parse": parse_catalog, "run": catalog, "render": render_catalog},
    "game": {"args": (1, 1), "options": ["json"], "parse": place, "run": game, "render": render_game},
    "passes": {"args": (1, 1), "options": ["json"], "parse": place, "run": passes, "render": render_passes},
    "badges": {"args": (1, 1), "options": ["json"], "parse": place, "run": badges, "render": render_badges},
}


def parse_call(spec, tokens):
    positionals = []
    options = {}
    rest = iter(tokens)
    for token in rest:
        if not token.startswith("--"):
            positionals.append(token)
            continue
        name = token[2:]
        if name in FLAG_OPTIONS:
            options[name] = True
            continue
        value = next(rest, None) if name in VALUE_OPTIONS else None
        if value is None:
            return None
        options[name] = value
    low, high = spec["args"]
    fits = (
        low <= len(positionals) <= high
        and all(name in spec["options"] for name in options)
        and all(name in options for name in spec.get("required", []))
    )
    return (positionals, options) if fits else None


def main():
    for stream in (sys.stdout, sys.stderr):
        stream.reconfigure(encoding="utf-8")
    # Node decodes argv as UTF-8 with U+FFFD for invalid bytes; Python keeps them as lone surrogates.
    argv = [os.fsencode(arg).decode("utf-8", "replace") for arg in sys.argv[1:]]
    command, *tokens = argv or [None]
    if not command or command in ("-h", "--help"):
        print(HELP)
        sys.exit(0 if command else 1)
    if command == "--version":
        print(version("rblx-cli"))
        return
    spec = COMMANDS.get(command)
    call = spec and parse_call(spec, tokens)
    if not call:
        print(HELP, file=sys.stderr)
        sys.exit(1)
    positionals, options = call
    try:
        query = spec["parse"](positionals, options)
        result = spec["run"](query)
        print(json.dumps(result, indent=2, ensure_ascii=False) if options.get("json") else "\n".join(spec["render"](Terminal(sys.stdout), result, query)))
        if spec.get("failed") and spec["failed"](result):
            sys.exit(1)
    except CliError as err:
        print("\n".join(render_error(Terminal(sys.stderr), err)), file=sys.stderr)
        sys.exit(1)
