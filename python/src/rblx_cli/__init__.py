import json
import re
import sys
import urllib.error
import urllib.request

HELP = """Usage: rblx-cli <command> [args]

Commands:
  user <name>              Look up a Roblox user by username
  avatar <name|userId>     Show the avatar image and worn items
  presence <name|userId>   Show online status and current game

Options:
  --json        Print JSON (avatar, presence)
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
HIDDEN_NOTE = "Roblox hides game details, and may hide online status, from signed-out requests."


class RobloxError(Exception):
    pass


class HttpError(RobloxError):
    def __init__(self, status):
        super().__init__(f"Roblox API returned HTTP {status}")
        self.status = status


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
        raise RobloxError(f"Network error: {getattr(err, 'reason', err)}")


def api(url, body=None):
    status, headers, raw = send(url, body, {})
    csrf_token = headers.get("x-csrf-token")
    if status == 403 and csrf_token:
        status, headers, raw = send(url, body, {"x-csrf-token": csrf_token})
    if status == 429:
        raise RobloxError("Rate limited by Roblox API (HTTP 429). Wait a minute and try again.")
    if not 200 <= status < 300:
        raise HttpError(status)
    try:
        return json.loads(raw)
    except ValueError as err:
        raise RobloxError(f"Invalid response from Roblox API: {err}")


def lookup_user(name):
    data = api(
        "https://users.roblox.com/v1/usernames/users",
        {"usernames": [name], "excludeBannedUsers": False},
    ).get("data")
    if not data:
        raise RobloxError(f"User not found: {name}")
    return data[0]


def resolve_user(value):
    if not re.fullmatch(r"[0-9]+", value):
        return lookup_user(value)
    try:
        return api(f"https://users.roblox.com/v1/users/{value}")
    except HttpError as err:
        if err.status == 404:
            raise RobloxError(f"User not found: {value}")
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


def price_text(item):
    if item["priceStatus"] == "for sale":
        return f"{item['price']} R$"
    if item["priceStatus"] == "resale":
        return f"resale {item['price']} R$"
    return item["priceStatus"]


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


def print_avatar(result):
    print(f"userId:      {result['user']['id']}")
    print(f"name:        {result['user']['name']}")
    print(f"displayName: {result['user']['displayName']}")
    print(f"avatarType:  {result['avatarType']}")
    print(f"imageUrl:    {result['imageUrl'] or '(not available)'}")
    if not result["items"]:
        print("\n(no worn items)")
        return
    for group in GROUPS:
        items = [item for item in result["items"] if item["group"] == group]
        if not items:
            continue
        print(f"\n{group}")
        for item in items:
            print(f"  {item['name']} | {item['assetType']} | {price_text(item)} | {item['catalogUrl']}")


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


def print_presence(result):
    print(f"userId:       {result['user']['id']}")
    print(f"name:         {result['user']['name']}")
    print(f"displayName:  {result['user']['displayName']}")
    print(f"status:       {result['status']}")
    if result["lastLocation"]:
        print(f"lastLocation: {result['lastLocation']}")
    if result["placeUrl"]:
        print(f"placeUrl:     {result['placeUrl']}")
    if result["detailsHidden"]:
        print(f"note:         {HIDDEN_NOTE}")


COMMANDS = {"avatar": (avatar, print_avatar), "presence": (presence, print_presence)}


def main():
    argv = sys.argv[1:]
    if not argv or argv[0] in ("-h", "--help"):
        print(HELP)
        sys.exit(0 if argv else 1)
    command, rest = argv[0], argv[1:]
    args = [arg for arg in rest if arg != "--json"]
    as_json = len(args) != len(rest)
    try:
        if command == "user" and not as_json and len(args) == 1:
            user = lookup_user(args[0])
            print(f"userId:      {user['id']}")
            print(f"name:        {user['name']}")
            print(f"displayName: {user['displayName']}")
        elif command in COMMANDS and len(args) == 1:
            run, show = COMMANDS[command]
            result = run(args[0])
            if as_json:
                print(json.dumps(result, indent=2, ensure_ascii=False))
            else:
                show(result)
        else:
            print(HELP, file=sys.stderr)
            sys.exit(1)
    except RobloxError as err:
        print(f"Error: {err}", file=sys.stderr)
        sys.exit(1)
