import json
import sys
import urllib.error
import urllib.request

HELP = """Usage: rblx-cli <command> [args]

Commands:
  user <name>   Look up a Roblox user by username

Options:
  -h, --help    Show this help"""


class RobloxError(Exception):
    pass


def lookup_user(name):
    body = json.dumps({"usernames": [name], "excludeBannedUsers": False}).encode()
    request = urllib.request.Request(
        "https://users.roblox.com/v1/usernames/users",
        data=body,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            data = json.load(response).get("data")
    except urllib.error.HTTPError as err:
        raise RobloxError(f"Roblox API returned HTTP {err.code}")
    except (urllib.error.URLError, OSError) as err:
        raise RobloxError(f"Network error: {getattr(err, 'reason', err)}")
    if not data:
        raise RobloxError(f"User not found: {name}")
    return data[0]


def main():
    args = sys.argv[1:]
    if not args or args[0] in ("-h", "--help"):
        print(HELP)
        sys.exit(0 if args else 1)
    if args[0] != "user" or len(args) != 2:
        print(HELP, file=sys.stderr)
        sys.exit(1)
    try:
        user = lookup_user(args[1])
    except RobloxError as err:
        print(f"Error: {err}", file=sys.stderr)
        sys.exit(1)
    print(f"userId:      {user['id']}")
    print(f"name:        {user['name']}")
    print(f"displayName: {user['displayName']}")
