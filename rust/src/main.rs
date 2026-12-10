use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::io::IsTerminal;
use std::process::exit;
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};
use ureq::Agent;

const HELP: &str = "Usage: rblx <command> [args]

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
badges for more.";

const GROUPS: [&str; 6] = ["clothing", "accessories", "face", "body", "animations", "other"];
const GROUP_BY_TYPE: [(&str, &[&str]); 4] = [
    ("clothing", &["TShirt", "Shirt", "Pants", "TShirtAccessory", "ShirtAccessory", "PantsAccessory", "JacketAccessory", "SweaterAccessory", "ShortsAccessory", "LeftShoeAccessory", "RightShoeAccessory", "DressSkirtAccessory"]),
    ("accessories", &["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory"]),
    ("face", &["Face", "EyebrowAccessory", "EyelashAccessory"]),
    ("body", &["Head", "DynamicHead", "Torso", "RightArm", "LeftArm", "LeftLeg", "RightLeg"]),
];
const RESALE_RESTRICTIONS: [&str; 3] = ["Limited", "LimitedUnique", "Collectible"];
const PRESENCE_STATUS: [&str; 5] = ["offline", "online", "in-game", "in-studio", "invisible"];

const MAX_ID: u64 = 9_007_199_254_740_991;
const MAX_RANKED: usize = 10;
const DEFAULT_CATALOG_LIMIT: u64 = 10;
const MAX_CATALOG_LIMIT: u64 = 30;

struct CatalogList {
    name: &'static str,
    sort: &'static str,
    pages: usize,
    recent_days: Option<i64>,
    title: &'static str,
    heading: &'static str,
}

static CATALOG_LISTS: [CatalogList; 2] = [
    CatalogList { name: "trending", sort: "SortType=1&SortAggregation=3", pages: 5, recent_days: Some(60), title: "Trending this week", heading: "Trending" },
    CatalogList { name: "new", sort: "SortType=3", pages: 1, recent_days: None, title: "New in the catalog", heading: "New" },
];
const CATALOG_CATEGORIES: [(&str, u8); 3] = [("clothing", 3), ("accessories", 11), ("animations", 12)];
const CATALOG_PATHS: [(&str, &str); 2] = [("Asset", "catalog"), ("Bundle", "bundles")];
const FLAG_OPTIONS: [&str; 2] = ["json", "all"];
const VALUE_OPTIONS: [&str; 4] = ["by", "creator", "category", "limit"];
const FATAL_KINDS: [&str; 2] = ["rate-limit", "network"];

const WIDTH: usize = 80;
const KV_LABEL: usize = 14;
const PRICE_END: usize = 61;
const DOLL_COLUMN: usize = 16;
const FACE_COLUMN: usize = 9;
const PALETTE: [(&str, [u8; 3], u8); 7] = [
    ("blue", [0, 162, 255], 94),
    ("green", [2, 183, 87], 32),
    ("orange", [246, 136, 2], 33),
    ("gray", [138, 141, 145], 90),
    ("red", [229, 72, 77], 31),
    ("magenta", [168, 85, 247], 35),
    ("cyan", [34, 184, 207], 36),
];
const STATUS_LOOK: [(&str, &str, &str, &str); 6] = [
    ("offline", "Offline", "(- -)", "gray"),
    ("online", "Online", "(o o)", "blue"),
    ("in-game", "In game", "(^ ^)", "green"),
    ("in-studio", "In Studio", "(> <)", "orange"),
    ("invisible", "Invisible", "(- -)", "gray"),
    ("unknown", "Unknown", "(? ?)", "gray"),
];
const OFFLINE_NOTE: &str = "Without signing in, Roblox reports most players as offline.";
const HIDDEN_NOTE: &str = "Roblox hides the game from signed-out requests.";
const SLOTS: [(&str, &str, &[&str]); 6] = [
    ("Head", "cyan", &["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "EyebrowAccessory", "EyelashAccessory", "Face", "Head", "DynamicHead"]),
    ("Torso", "green", &["TShirt", "Shirt", "TShirtAccessory", "ShirtAccessory", "JacketAccessory", "SweaterAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory", "Torso", "LeftArm", "RightArm"]),
    ("Hands", "orange", &["Gear"]),
    ("Legs", "blue", &["Pants", "PantsAccessory", "ShortsAccessory", "DressSkirtAccessory", "LeftShoeAccessory", "RightShoeAccessory", "LeftLeg", "RightLeg"]),
    ("Moves", "magenta", &[]),
    ("Other", "gray", &[]),
];
const MOVES_SLOT: usize = 4;
const OTHER_SLOT: usize = 5;
const DOLL: [(&str, usize, &str); 11] = [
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
];
const PRICE_STYLE: [(&str, &str); 5] = [("for sale", "b"), ("resale", "b magenta"), ("free", "green"), ("off sale", "gray"), ("unknown", "d")];
const PRICE_MARK: [(&str, &str); 2] = [("resale", "*1"), ("unknown", "*2")];
const SALE_MARK: &str = "*3";
const FOOTNOTES: [(&str, &str); 3] = [
    ("*1", "Limited item, sold only by resellers. The price is the lowest resale price."),
    ("*2", "Roblox returned no price for this item."),
    (SALE_MARK, "On sale now. The price shown is the base price."),
];
const STATUS_PAGE_FIX: &str = "Check whether Roblox is down: https://status.roblox.com";
const RETRY_FIXES: &[&str] = &["Try again in a few minutes.", STATUS_PAGE_FIX];
const ERROR_LOOK: [(&str, &str, &str, &[&str]); 7] = [
    ("not-found", "(? ?)", "Not found", &[]),
    ("hidden", "(- -)", "Hidden", &[]),
    ("rate-limit", "(x x)", "Slow down", &["Wait about a minute, then run the same command again."]),
    ("network", "(x x)", "No connection", &["Check your internet connection.", STATUS_PAGE_FIX]),
    ("http", "(x x)", "Roblox error", RETRY_FIXES),
    ("invalid", "(x x)", "Roblox error", RETRY_FIXES),
    ("usage", "(? ?)", "Check the command", &[]),
];
const OUTFIT_LIST_FIX: &str = "List a user's outfit IDs with: rblx outfits <user>";
const PLACE_FIX: &str = "Use the number after /games/ in the game's web address, for example\n920587237 in https://www.roblox.com/games/920587237/Adopt-Me";
const GAMES_PATH: &str = "roblox.com/games/";

static AGENT: LazyLock<Agent> =
    LazyLock::new(|| Agent::config_builder().http_status_as_error(false).build().into());

struct CliError {
    kind: &'static str,
    message: String,
    fixes: Vec<String>,
}

impl CliError {
    fn new(kind: &'static str, message: String) -> Self {
        let fixes = look(kind).2.iter().map(|fix| fix.to_string()).collect();
        CliError { kind, message, fixes }
    }

    fn with_fixes(self, fixes: Vec<String>) -> Self {
        CliError { fixes, ..self }
    }
}

fn look(kind: &str) -> (&'static str, &'static str, &'static [&'static str]) {
    ERROR_LOOK
        .iter()
        .find(|(name, ..)| *name == kind)
        .map(|&(_, face, label, fixes)| (face, label, fixes))
        .expect("every error kind has a look")
}

fn lookup<T: Copy>(table: &[(&str, T)], key: &str) -> Option<T> {
    table.iter().find(|(name, _)| *name == key).map(|(_, value)| *value)
}

fn usage(message: String, fix: &str) -> CliError {
    CliError::new("usage", message).with_fixes(vec![fix.into()])
}

fn user_not_found(input: &str) -> CliError {
    CliError::new("not-found", format!("No Roblox user matches \"{input}\".")).with_fixes(vec![
        "Check the spelling of the username or user ID.".into(),
        "Use the username (after the @), not the display name.".into(),
        format!("Search on the website:\nhttps://www.roblox.com/search/users?keyword={}", percent_encode(input)),
    ])
}

fn game_not_found(place_id: &str) -> CliError {
    CliError::new("not-found", format!("No Roblox game has the place ID {place_id}.")).with_fixes(vec![
        "Copy the number after /games/ in the game's web address.".into(),
        format!("Check that the game page opens:\nhttps://www.roblox.com/games/{place_id}"),
    ])
}

fn game_hidden(place_id: &str) -> CliError {
    CliError::new("hidden", format!("Roblox hides the game with the place ID {place_id} from signed-out requests."))
        .with_fixes(vec![format!("Open the game page in a browser:\nhttps://www.roblox.com/games/{place_id}")])
}

fn outfit_not_found(id: &str) -> CliError {
    CliError::new("not-found", format!("No saved outfit has the ID {id}.")).with_fixes(vec![OUTFIT_LIST_FIX.into()])
}

fn creator_not_found(name: &str) -> CliError {
    CliError::new("not-found", format!("No Roblox user or group is named \"{name}\".")).with_fixes(vec![
        "Check the spelling of the creator name.".into(),
        "Use the user or group name, not the display name.".into(),
    ])
}

type Response = ureq::http::Response<ureq::Body>;

fn send(url: &str, body: Option<&Value>, csrf_token: Option<&str>) -> Result<Response, CliError> {
    let result = match body {
        Some(body) => {
            let mut request = AGENT.post(url).header("Content-Type", "application/json");
            if let Some(token) = csrf_token {
                request = request.header("x-csrf-token", token);
            }
            request.send(body.to_string())
        }
        None => AGENT.get(url).call(),
    };
    result.map_err(|err| CliError::new("network", format!("Network error: {err}")))
}

fn api(url: &str, body: Option<Value>, missing: Option<CliError>) -> Result<Value, CliError> {
    let mut res = send(url, body.as_ref(), None)?;
    let csrf_token = res
        .headers()
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if let (403, Some(token)) = (res.status().as_u16(), csrf_token) {
        res = send(url, body.as_ref(), Some(&token))?;
    }
    let status = res.status().as_u16();
    if status == 429 {
        return Err(CliError::new("rate-limit", "Roblox is getting too many requests (HTTP 429).".into()));
    }
    if let (404, Some(missing)) = (status, missing) {
        return Err(missing);
    }
    if !(200..300).contains(&status) {
        return Err(CliError::new("http", format!("Roblox API returned HTTP {status}.")));
    }
    let mut parsed = res
        .body_mut()
        .read_to_string()
        .map_err(|err| err.to_string())
        .and_then(|text| serde_json::from_str(&text).map_err(|err| err.to_string()))
        .map_err(|detail| CliError::new("invalid", format!("Invalid response from Roblox API: {detail}")))?;
    js_numbers(&mut parsed);
    Ok(parsed)
}

fn js_numbers(value: &mut Value) {
    match value {
        Value::Number(n) if n.is_f64() => {
            let number = n.as_f64().expect("f64 number");
            if number.fract() == 0.0 && number.abs() < 9_007_199_254_740_992.0 {
                *value = json!(number as i64);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(js_numbers),
        Value::Object(fields) => fields.values_mut().for_each(js_numbers),
        _ => {}
    }
}

fn collect(url: &str, list_key: &str, cursor_key: &str, cursor_param: &str) -> Result<Vec<Value>, CliError> {
    let mut page = api(url, None, None)?;
    let mut all = Vec::new();
    loop {
        all.extend_from_slice(array(&page[list_key]));
        let Some(cursor) = page[cursor_key].as_str().filter(|cursor| !cursor.is_empty()) else {
            return Ok(all);
        };
        page = api(&format!("{url}&{cursor_param}={}", percent_encode(cursor)), None, None)?;
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn non_empty(value: &Value) -> Value {
    match value.as_str() {
        Some(text) if !text.is_empty() => value.clone(),
        _ => Value::Null,
    }
}

fn head(text: &str, chars: usize) -> &str {
    text.char_indices().nth(chars).map_or(text, |(end, _)| &text[..end])
}

fn find_by_id<'a>(list: &'a Value, id: &Value) -> Option<&'a Value> {
    array(list).iter().find(|entry| entry["id"] == *id)
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn parse_id(text: &str) -> Option<String> {
    if !is_digits(text) {
        return None;
    }
    text.parse::<u64>().ok().filter(|id| (1..=MAX_ID).contains(id)).map(|id| id.to_string())
}

fn strip_prefix<'a>(text: &'a str, prefixes: &[&str]) -> &'a str {
    prefixes.iter().find_map(|prefix| text.strip_prefix(prefix)).unwrap_or(text)
}

fn place_digits(input: &str) -> &str {
    if is_digits(input) {
        return input;
    }
    let rest = strip_prefix(strip_prefix(input, &["https://", "http://"]), &["www.", "web."]);
    let Some(tail) = rest.strip_prefix(GAMES_PATH) else { return "" };
    let end = tail.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(tail.len());
    if end == tail.len() || b"/?#".contains(&tail.as_bytes()[end]) { &tail[..end] } else { "" }
}

fn parse_place(input: &str) -> Result<String, CliError> {
    parse_id(place_digits(input)).ok_or_else(|| usage(format!("\"{input}\" is not a place ID or a game URL."), PLACE_FIX))
}

fn parse_outfit_id(input: &str) -> Result<String, CliError> {
    parse_id(input).ok_or_else(|| usage(format!("\"{input}\" is not an outfit ID."), OUTFIT_LIST_FIX))
}

type Options = Map<String, Value>;

fn option<'a>(options: &'a Options, name: &str) -> Option<&'a str> {
    options.get(name).and_then(Value::as_str)
}

fn parse_rank(inputs: &[String], options: &Options) -> Result<Value, CliError> {
    let by = option(options, "by").unwrap_or_default();
    if !RANK_BY.iter().any(|metric| metric.name == by) {
        return Err(usage(
            format!("--by must be value, friends, or followers, not \"{by}\"."),
            "Example: rblx rank --by value builderman Roblox",
        ));
    }
    if inputs.len() > MAX_RANKED {
        return Err(usage(
            format!("rank takes at most {MAX_RANKED} users, but got {}.", inputs.len()),
            &format!("Split the users into groups of {MAX_RANKED} or fewer."),
        ));
    }
    Ok(json!({ "by": by, "inputs": inputs }))
}

fn parse_catalog(positionals: &[String], options: &Options) -> Result<Value, CliError> {
    let list = &positionals[0];
    if !CATALOG_LISTS.iter().any(|kind| kind.name == list) {
        return Err(usage(format!("catalog takes trending or new, not \"{list}\"."), "Example: rblx catalog trending"));
    }
    let category = option(options, "category");
    if let Some(category) = category
        && lookup(&CATALOG_CATEGORIES, category).is_none()
    {
        return Err(usage(
            format!("--category must be clothing, accessories, or animations, not \"{category}\"."),
            "Leave out --category to list every category.",
        ));
    }
    let limit = match option(options, "limit") {
        None => DEFAULT_CATALOG_LIMIT,
        Some(limit) => Some(limit)
            .filter(|limit| is_digits(limit))
            .and_then(|limit| limit.parse::<u64>().ok())
            .filter(|limit| (1..=MAX_CATALOG_LIMIT).contains(limit))
            .ok_or_else(|| {
                usage(
                    format!("--limit must be a whole number from 1 to {MAX_CATALOG_LIMIT}, not \"{limit}\"."),
                    &format!("Example: rblx catalog new --limit {MAX_CATALOG_LIMIT}"),
                )
            })?,
    };
    Ok(json!({ "list": list, "creator": option(options, "creator"), "category": category, "limit": limit }))
}

fn find_user(name: &str) -> Result<Option<Value>, CliError> {
    let body = json!({ "usernames": [name], "excludeBannedUsers": false });
    Ok(api("https://users.roblox.com/v1/usernames/users", Some(body), None)?["data"].get(0).cloned())
}

fn lookup_user(name: &str) -> Result<Value, CliError> {
    find_user(name)?.ok_or_else(|| user_not_found(name))
}

fn resolve_user(input: &str) -> Result<Value, CliError> {
    let user = if is_digits(input) {
        api(&format!("https://users.roblox.com/v1/users/{input}"), None, Some(user_not_found(input)))?
    } else {
        lookup_user(input)?
    };
    Ok(json!({ "id": user["id"], "name": user["name"], "displayName": user["displayName"] }))
}

fn resolve_game(place_id: &str) -> Result<Value, CliError> {
    let universe = api(&format!("https://apis.roblox.com/universes/v1/places/{place_id}/universe"), None, None)?;
    let universe_id = &universe["universeId"];
    if universe_id.is_null() {
        return Err(game_not_found(place_id));
    }
    let games = api(&format!("https://games.roblox.com/v1/games?universeIds={universe_id}"), None, None)?;
    find_by_id(&games["data"], universe_id).cloned().ok_or_else(|| game_hidden(place_id))
}

fn game_ref(game: &Value) -> Value {
    json!({
        "universeId": game["id"],
        "placeId": game["rootPlaceId"],
        "name": game["name"],
        "url": format!("https://www.roblox.com{}", text(&game["canonicalUrlPath"])),
    })
}

fn avatar_of(user_id: &Value) -> Result<Value, CliError> {
    api(&format!("https://avatar.roblox.com/v1/users/{user_id}/avatar"), None, None)
}

fn friend_count(user_id: &Value, list: &str) -> Result<Value, CliError> {
    Ok(api(&format!("https://friends.roblox.com/v1/users/{user_id}/{list}/count"), None, None)?["count"].clone())
}

fn group_of(asset_type: &str) -> &'static str {
    GROUP_BY_TYPE
        .iter()
        .find(|(_, types)| types.contains(&asset_type))
        .map(|(group, _)| *group)
        .unwrap_or(if asset_type.ends_with("Animation") { "animations" } else { "other" })
}

fn price_of(detail: Option<&Value>) -> (&'static str, Value) {
    let Some(detail) = detail else { return ("unknown", Value::Null) };
    if detail["priceStatus"] == "Free" {
        return ("free", Value::Null);
    }
    if detail["isOffSale"] == true || detail["priceStatus"] == "Off Sale" {
        let resellable = array(&detail["itemRestrictions"])
            .iter()
            .any(|r| r.as_str().is_some_and(|s| RESALE_RESTRICTIONS.contains(&s)));
        let resale = detail["lowestResalePrice"].as_i64().unwrap_or(0);
        if resellable && resale > 0 {
            return ("resale", json!(resale));
        }
        return ("off sale", Value::Null);
    }
    match detail["price"].as_i64() {
        Some(0) => ("free", Value::Null),
        Some(price) => ("for sale", json!(price)),
        None => ("unknown", Value::Null),
    }
}

fn pass_price(pass: &Value) -> (&'static str, Value, Value) {
    let base = &pass["userBasePriceInRobux"];
    if pass["isForSale"] != true {
        return ("off sale", Value::Null, Value::Null);
    }
    let Some(base_price) = base.as_f64() else { return ("unknown", Value::Null, Value::Null) };
    if base_price == 0.0 {
        return ("free", Value::Null, Value::Null);
    }
    let sale_price = match pass["price"].as_f64() {
        Some(price) if price < base_price => pass["price"].clone(),
        _ => Value::Null,
    };
    ("for sale", base.clone(), sale_price)
}

fn ids_of(assets: &[Value]) -> Vec<Value> {
    assets.iter().map(|asset| asset["id"].clone()).collect()
}

fn price_details(asset_ids: &[Value]) -> Result<HashMap<String, Value>, CliError> {
    let mut details = HashMap::new();
    if asset_ids.is_empty() {
        return Ok(details);
    }
    let items: Vec<Value> = asset_ids.iter().map(|id| json!({ "itemType": "Asset", "id": id })).collect();
    let catalog = api("https://catalog.roblox.com/v1/catalog/items/details", Some(json!({ "items": items })), None)?;
    for item in array(&catalog["data"]) {
        details.insert(item["id"].to_string(), item.clone());
    }
    Ok(details)
}

fn worn_items(assets: &[Value], details: &HashMap<String, Value>) -> Vec<Value> {
    let mut items: Vec<Value> = assets
        .iter()
        .map(|a| {
            let asset_type = text(&a["assetType"]["name"]);
            let (price_status, price) = price_of(details.get(&a["id"].to_string()));
            json!({
                "group": group_of(asset_type),
                "assetId": a["id"],
                "name": a["name"],
                "assetType": asset_type,
                "priceStatus": price_status,
                "price": price,
                "catalogUrl": format!("https://www.roblox.com/catalog/{}", a["id"]),
            })
        })
        .collect();
    items.sort_by_key(|item| GROUPS.iter().position(|g| item["group"] == *g));
    items
}

fn totals_of(items: &[Value]) -> Value {
    let [mut for_sale, mut resale] = [(0, 0); 2];
    let [mut free, mut off_sale, mut unknown] = [0; 3];
    for item in items {
        let price = item["price"].as_u64().unwrap_or_default();
        match text(&item["priceStatus"]) {
            "for sale" => for_sale = (for_sale.0 + price, for_sale.1 + 1),
            "resale" => resale = (resale.0 + price, resale.1 + 1),
            "free" => free += 1,
            "off sale" => off_sale += 1,
            _ => unknown += 1,
        }
    }
    json!({
        "robux": for_sale.0 + resale.0,
        "forSale": { "robux": for_sale.0, "count": for_sale.1 },
        "resale": { "robux": resale.0, "count": resale.1 },
        "free": free,
        "offSale": off_sale,
        "unknown": unknown,
    })
}

fn uncounted(totals: &Value) -> u64 {
    totals["offSale"].as_u64().unwrap_or_default() + totals["unknown"].as_u64().unwrap_or_default()
}

fn avatar(query: &Value) -> Result<Value, CliError> {
    let user = resolve_user(text(query))?;
    let av = avatar_of(&user["id"])?;
    let thumb = api(
        &format!("https://thumbnails.roblox.com/v1/users/avatar?userIds={}&size=420x420&format=Png", user["id"]),
        None,
        None,
    )?;
    let assets = array(&av["assets"]);
    let items = worn_items(assets, &price_details(&ids_of(assets))?);
    let image = &thumb["data"][0];
    let image_url = match (text(&image["state"]), text(&image["imageUrl"])) {
        ("Completed", url) if !url.is_empty() => json!(url),
        _ => Value::Null,
    };
    Ok(json!({
        "user": user,
        "avatarType": av["playerAvatarType"],
        "imageUrl": image_url,
        "scales": av["scales"],
        "bodyColors": av["bodyColors"],
        "items": items,
        "totals": totals_of(&items),
    }))
}

fn presence(query: &Value) -> Result<Value, CliError> {
    let user = resolve_user(text(query))?;
    let parsed = api(
        "https://presence.roblox.com/v1/presence/users",
        Some(json!({ "userIds": [user["id"]] })),
        None,
    )?;
    let p = &parsed["userPresences"][0];
    let status = p["userPresenceType"]
        .as_u64()
        .and_then(|i| PRESENCE_STATUS.get(i as usize))
        .copied()
        .unwrap_or("unknown");
    let place_url = match p["placeId"].as_u64().filter(|place_id| *place_id != 0) {
        Some(place_id) => json!(format!("https://www.roblox.com/games/{place_id}")),
        None => Value::Null,
    };
    Ok(json!({
        "user": user,
        "status": status,
        "lastLocation": non_empty(&p["lastLocation"]),
        "placeId": p["placeId"],
        "universeId": p["universeId"],
        "gameId": p["gameId"],
        "placeUrl": place_url,
        "detailsHidden": place_url.is_null(),
    }))
}

fn social(query: &Value) -> Result<Value, CliError> {
    let user = resolve_user(text(query))?;
    let friends = friend_count(&user["id"], "friends")?;
    let followers = friend_count(&user["id"], "followers")?;
    let following = friend_count(&user["id"], "followings")?;
    Ok(json!({ "user": user, "friends": friends, "followers": followers, "following": following }))
}

fn outfits(query: &Value) -> Result<Value, CliError> {
    let user = resolve_user(text(&query["input"]))?;
    let saved = collect(
        &format!("https://avatar.roblox.com/v2/avatar/users/{}/outfits?page=1&itemsPerPage=1000", user["id"]),
        "data",
        "paginationToken",
        "paginationToken",
    )?;
    let kept: Vec<&Value> = saved.iter().filter(|o| query["all"] == true || o["outfitType"] == "Avatar").collect();
    if !kept.iter().all(|o| o["id"].as_i64().is_some_and(|id| id.unsigned_abs() <= MAX_ID)) {
        return Err(CliError::new(
            "invalid",
            format!("Roblox returned an outfit ID above {MAX_ID}, which rblx cannot handle."),
        ));
    }
    let outfits: Vec<Value> = kept
        .iter()
        .map(|o| json!({ "id": o["id"], "name": o["name"], "outfitType": o["outfitType"] }))
        .collect();
    Ok(json!({ "user": user, "outfits": outfits }))
}

fn outfit(query: &Value) -> Result<Value, CliError> {
    let id = text(query);
    let detail = api(&format!("https://avatar.roblox.com/v1/outfits/{id}/details"), None, Some(outfit_not_found(id)))?;
    let assets = array(&detail["assets"]);
    let items = worn_items(assets, &price_details(&ids_of(assets))?);
    Ok(json!({
        "id": detail["id"],
        "name": detail["name"],
        "outfitType": detail["outfitType"],
        "avatarType": detail["playerAvatarType"],
        "scales": detail["scale"],
        "bodyColors": detail["bodyColors"],
        "items": items,
        "totals": totals_of(&items),
    }))
}

fn compare(query: &Value) -> Result<Value, CliError> {
    let first = resolve_user(text(&query[0]))?;
    let first_avatar = avatar_of(&first["id"])?;
    let second = resolve_user(text(&query[1]))?;
    let second_avatar = avatar_of(&second["id"])?;
    let (first_assets, second_assets) = (array(&first_avatar["assets"]), array(&second_avatar["assets"]));
    let mut ids = ids_of(first_assets);
    for id in ids_of(second_assets) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let details = price_details(&ids)?;
    let first_items = worn_items(first_assets, &details);
    let second_items = worn_items(second_assets, &details);
    let wears = |items: &[Value], item: &Value| items.iter().any(|other| other["assetId"] == item["assetId"]);
    let (both, only_first): (Vec<Value>, Vec<Value>) =
        first_items.iter().cloned().partition(|item| wears(&second_items, item));
    let only_second: Vec<&Value> = second_items.iter().filter(|item| !wears(&first_items, item)).collect();
    Ok(json!({
        "users": [
            { "user": first, "worn": first_items.len(), "totals": totals_of(&first_items) },
            { "user": second, "worn": second_items.len(), "totals": totals_of(&second_items) },
        ],
        "both": both,
        "onlyFirst": only_first,
        "onlySecond": only_second,
        "toDressLikeFirst": totals_of(&only_first),
    }))
}

fn worn_value(user: &Value) -> Result<(Value, Option<Value>), CliError> {
    let av = avatar_of(&user["id"])?;
    let assets = array(&av["assets"]);
    let totals = totals_of(&worn_items(assets, &price_details(&ids_of(assets))?));
    Ok((totals["robux"].clone(), Some(totals)))
}

struct RankBy {
    name: &'static str,
    title: &'static str,
    measure: fn(&Value) -> Result<(Value, Option<Value>), CliError>,
    prefix: &'static str,
}

static RANK_BY: [RankBy; 3] = [
    RankBy { name: "value", title: "worn item value", measure: worn_value, prefix: "R$ " },
    RankBy { name: "friends", title: "friends", measure: |user| Ok((friend_count(&user["id"], "friends")?, None)), prefix: "" },
    RankBy { name: "followers", title: "followers", measure: |user| Ok((friend_count(&user["id"], "followers")?, None)), prefix: "" },
];

fn rank_by(name: &str) -> &'static RankBy {
    RANK_BY.iter().find(|metric| metric.name == name).expect("parse_rank checked --by")
}

fn rank(query: &Value) -> Result<Value, CliError> {
    let metric = rank_by(text(&query["by"]));
    let mut scored = Vec::new();
    let mut failed = Vec::new();
    for input in array(&query["inputs"]).iter().map(text) {
        let row = resolve_user(input).and_then(|user| {
            let (value, totals) = (metric.measure)(&user)?;
            Ok((user, value, totals))
        });
        match row {
            Ok(row) => scored.push(row),
            Err(err) if FATAL_KINDS.contains(&err.kind) => return Err(err),
            Err(err) => failed.push(json!({ "input": input, "error": err.kind, "message": err.message })),
        }
    }
    scored.sort_by(|a, b| b.1.as_u64().cmp(&a.1.as_u64()));
    let mut ranked: Vec<Value> = Vec::new();
    for (i, (user, value, totals)) in scored.iter().enumerate() {
        let place = if i > 0 && *value == scored[i - 1].1 { ranked[i - 1]["rank"].clone() } else { json!(i + 1) };
        let mut row = json!({ "rank": place, "user": user, "value": value });
        if let Some(totals) = totals {
            row["totals"] = totals.clone();
        }
        ranked.push(row);
    }
    Ok(json!({ "by": metric.name, "ranked": ranked, "failed": failed }))
}

fn utc_date(unix_seconds: i64) -> String {
    // civil_from_days: https://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let z = unix_seconds.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn check_creator(name: &str) -> Result<(), CliError> {
    if find_user(name)?.is_some() {
        return Ok(());
    }
    let groups = api(
        &format!("https://groups.roblox.com/v1/groups/search/lookup?groupName={}", percent_encode(name)),
        None,
        None,
    )?;
    let wanted = name.to_ascii_lowercase();
    if array(&groups["data"]).iter().any(|group| text(&group["name"]).to_ascii_lowercase() == wanted) {
        Ok(())
    } else {
        Err(creator_not_found(name))
    }
}

fn catalog_item(item: &Value) -> Value {
    let (price_status, price) = price_of(Some(item));
    let path = lookup(&CATALOG_PATHS, text(&item["itemType"])).unwrap_or("undefined");
    json!({
        "itemType": item["itemType"],
        "id": item["id"],
        "name": item["name"],
        "creator": { "name": item["creatorName"], "type": item["creatorType"] },
        "favorites": item["favoriteCount"],
        "created": item["itemCreatedUtc"],
        "priceStatus": price_status,
        "price": price,
        "url": format!("https://www.roblox.com/{path}/{}", item["id"]),
    })
}

fn catalog_list(name: &str) -> &'static CatalogList {
    CATALOG_LISTS.iter().find(|kind| kind.name == name).expect("parse_catalog checked the list name")
}

fn catalog(query: &Value) -> Result<Value, CliError> {
    let kind = catalog_list(text(&query["list"]));
    let creator = query["creator"].as_str();
    let mut params = Vec::new();
    if let Some(category) = query["category"].as_str() {
        params.push(format!("Category={}", lookup(&CATALOG_CATEGORIES, category).expect("parse_catalog checked the category")));
    }
    if let Some(creator) = creator {
        params.push(format!("CreatorName={}", percent_encode(creator)));
    }
    params.extend([kind.sort.to_owned(), "Limit=30".to_owned()]);
    let url = format!("https://catalog.roblox.com/v1/search/items/details?{}", params.join("&"));
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("system clock is after 1970").as_secs() as i64;
    let since = kind.recent_days.map(|days| utc_date(now - days * 86_400));
    let limit = query["limit"].as_u64().expect("parse_catalog sets the limit") as usize;
    let mut items = Vec::new();
    let mut scanned = 0;
    let mut pages = 0;
    let mut cursor: Option<String> = None;
    loop {
        let page = match &cursor {
            None => api(&url, None, None)?,
            Some(cursor) => api(&format!("{url}&Cursor={}", percent_encode(cursor)), None, None)?,
        };
        let data = array(&page["data"]);
        pages += 1;
        if pages == 1
            && let Some(creator) = creator
            && data.is_empty()
        {
            check_creator(creator)?;
        }
        scanned += data.len();
        for item in data {
            if since.as_ref().is_none_or(|since| head(text(&item["itemCreatedUtc"]), 10) >= since.as_str()) {
                items.push(catalog_item(item));
            }
        }
        cursor = page["nextPageCursor"].as_str().map(str::to_owned);
        if !(items.len() < limit && cursor.is_some() && pages < kind.pages) {
            break;
        }
    }
    items.truncate(limit);
    Ok(json!({
        "list": kind.name,
        "creator": creator,
        "category": query["category"],
        "since": since,
        "scanned": scanned,
        "items": items,
    }))
}

fn game(query: &Value) -> Result<Value, CliError> {
    let found = resolve_game(text(query))?;
    let votes_list = api(&format!("https://games.roblox.com/v1/games/votes?universeIds={}", found["id"]), None, None)?;
    let votes = find_by_id(&votes_list["data"], &found["id"]);
    Ok(json!({
        "universeId": found["id"],
        "placeId": found["rootPlaceId"],
        "name": found["name"],
        "creator": { "id": found["creator"]["id"], "name": found["creator"]["name"], "type": found["creator"]["type"] },
        "genre": non_empty(&found["genre_l1"]),
        "subgenre": non_empty(&found["genre_l2"]),
        "playing": found["playing"],
        "visits": found["visits"],
        "favorites": found["favoritedCount"],
        "upVotes": votes.map(|v| &v["upVotes"]),
        "downVotes": votes.map(|v| &v["downVotes"]),
        "maxPlayers": found["maxPlayers"],
        "created": found["created"],
        "updated": found["updated"],
        "url": format!("https://www.roblox.com{}", text(&found["canonicalUrlPath"])),
    }))
}

fn passes(query: &Value) -> Result<Value, CliError> {
    let found = resolve_game(text(query))?;
    let list = collect(
        &format!("https://apis.roblox.com/game-passes/v1/universes/{}/game-passes?passView=Full&pageSize=100", found["id"]),
        "gamePasses",
        "nextPageToken",
        "pageToken",
    )?;
    let passes: Vec<Value> = list
        .iter()
        .map(|pass| {
            let (price_status, price, sale_price) = pass_price(pass);
            json!({ "id": pass["id"], "name": pass["name"], "priceStatus": price_status, "price": price, "salePrice": sale_price })
        })
        .collect();
    let mut result = game_ref(&found);
    result["passes"] = json!(passes);
    Ok(result)
}

fn badges(query: &Value) -> Result<Value, CliError> {
    let found = resolve_game(text(query))?;
    let list = collect(
        &format!("https://badges.roblox.com/v1/universes/{}/badges?limit=100&sortOrder=Asc", found["id"]),
        "data",
        "nextPageCursor",
        "cursor",
    )?;
    let badges: Vec<Value> = list
        .iter()
        .map(|badge| {
            json!({
                "id": badge["id"],
                "name": badge["name"],
                "description": badge["displayDescription"],
                "enabled": badge["enabled"],
                "awarded": badge["statistics"]["awardedCount"],
                "awardedPastDay": badge["statistics"]["pastDayAwardedCount"],
                "created": badge["created"],
                "url": format!("https://www.roblox.com/badges/{}", badge["id"]),
            })
        })
        .collect();
    let mut result = game_ref(&found);
    result["badges"] = json!(badges);
    Ok(result)
}

struct Terminal {
    art: bool,
    color: bool,
    truecolor: bool,
}

impl Terminal {
    fn new(tty: bool) -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
        let colorterm = std::env::var("COLORTERM").unwrap_or_default();
        Terminal { art: tty, color: tty && !no_color, truecolor: colorterm == "truecolor" || colorterm == "24bit" }
    }

    fn paint(&self, text: &str, style: &str) -> String {
        if !self.color || text.is_empty() {
            return text.to_owned();
        }
        let codes: Vec<String> = style
            .split(' ')
            .map(|token| match token {
                "b" => "1".to_owned(),
                "d" => "2".to_owned(),
                name => {
                    let (_, [r, g, b], basic) =
                        PALETTE.iter().find(|(key, _, _)| *key == name).expect("style names a palette color");
                    if self.truecolor { format!("38;2;{r};{g};{b}") } else { basic.to_string() }
                }
            })
            .collect();
        format!("\x1b[{}m{text}\x1b[0m", codes.join(";"))
    }
}

fn char_width(cp: u32) -> usize {
    if (0x300..=0x36f).contains(&cp) || (0x200b..=0x200f).contains(&cp) || (0xfe00..=0xfe0f).contains(&cp) {
        return 0;
    }
    let wide = [
        0x1100..=0x115f, 0x2e80..=0xa4cf, 0xac00..=0xd7a3, 0xf900..=0xfaff, 0xfe30..=0xfe4f, 0xff00..=0xff60,
        0xffe0..=0xffe6, 0x1f300..=0x1f64f, 0x1f680..=0x1f6ff, 0x1f900..=0x1faff, 0x20000..=0x3fffd,
    ];
    if wide.iter().any(|range| range.contains(&cp)) { 2 } else { 1 }
}

fn width(text: &str) -> usize {
    text.chars().map(|ch| char_width(ch as u32)).sum()
}

fn pad_end(text: &str, size: usize) -> String {
    format!("{text}{}", " ".repeat(size.saturating_sub(width(text))))
}

fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let mut word = word.to_owned();
        while width(&word) > max {
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            let mut head = String::new();
            for ch in word.chars() {
                if !head.is_empty() && width(&head) + char_width(ch as u32) > max {
                    break;
                }
                head.push(ch);
            }
            word = word[head.len()..].to_owned();
            lines.push(head);
        }
        if current.is_empty() {
            current = word;
        } else if width(&current) + 1 + width(&word) <= max {
            current.push(' ');
            current.push_str(&word);
        } else {
            lines.push(std::mem::replace(&mut current, word));
        }
    }
    lines.push(current);
    lines
}

fn thousands(n: &Value) -> String {
    let digits = n.to_string();
    if !n.is_u64() {
        return digits;
    }
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn count_of(n: u64) -> String {
    if n == 1 { "1 item".into() } else { format!("{n} items") }
}

fn user_title(user: &Value) -> String {
    format!("{} (@{})", text(&user["displayName"]), text(&user["name"]))
}

fn title_rule(term: &Terminal, title: &str) -> String {
    let fill = "━".repeat(WIDTH.saturating_sub(4 + width(title)));
    format!("{} {} {}", term.paint("━━", "d"), term.paint(title, "b"), term.paint(&fill, "d"))
}

fn kv(term: &Terminal, label: &str, value: &str) -> String {
    format!("{}{value}", term.paint(&pad_end(label, KV_LABEL.max(width(label) + 2)), "d"))
}

fn heading(term: &Terminal, label: &str, count: usize) -> String {
    format!("{} {}", term.paint(label, "b"), term.paint(&format!("({count})"), "d"))
}

fn with_face(term: &Terminal, face: &str, style: &str, lines: &[String], pointer: bool) -> Vec<String> {
    let figure = [" .---. ".to_owned(), format!(" {face} "), " '---' ".to_owned()];
    (0..figure.len().max(lines.len()))
        .map(|i| {
            let line = lines.get(i).map(String::as_str).unwrap_or_default();
            if i >= figure.len() {
                if line.is_empty() { String::new() } else { format!("{}{line}", " ".repeat(FACE_COLUMN)) }
            } else if !line.is_empty() {
                format!("{}{}{line}", term.paint(&figure[i], style), if pointer && i == 1 { " -" } else { "  " })
            } else {
                term.paint(figure[i].trim_end(), style)
            }
        })
        .collect()
}

fn bubble(term: &Terminal, label: &str, label_style: &str, rest: Option<&str>) -> Vec<String> {
    let content = match rest {
        Some(rest) => format!("{label}  {rest}"),
        None => label.to_owned(),
    };
    let lines = wrap(&content, WIDTH - FACE_COLUMN - 4);
    let inner = lines.iter().map(|line| width(line)).max().unwrap_or(0);
    let edge = "-".repeat(inner + 2);
    let bar = term.paint("|", "d");
    let mut rows = vec![term.paint(&format!(".{edge}."), "d")];
    for (i, line) in lines.iter().enumerate() {
        let body = if i == 0 { format!("{}{}", term.paint(label, label_style), &line[label.len()..]) } else { line.clone() };
        rows.push(format!("{bar} {body}{} {bar}", " ".repeat(inner - width(line))));
    }
    rows.push(term.paint(&format!("'{edge}'"), "d"));
    rows
}

struct Entry {
    name: String,
    value: String,
    style: &'static str,
    mark: Option<&'static str>,
    lines: Vec<String>,
    url: Option<String>,
}

impl Entry {
    fn new(name: &str, value: impl Into<String>, style: &'static str) -> Self {
        Entry { name: name.into(), value: value.into(), style, mark: None, lines: Vec::new(), url: None }
    }
}

fn entry_rows(term: &Terminal, branch: &str, stem: &str, entry: &Entry) -> Vec<String> {
    let names = wrap(&entry.name, (PRICE_END - 7).saturating_sub(width(&entry.value)));
    let dots = ".".repeat((PRICE_END - 5).saturating_sub(width(&names[0]) + width(&entry.value)));
    let mark = entry.mark.map(|mark| format!(" {}", term.paint(mark, "d"))).unwrap_or_default();
    let mut rows = vec![format!(
        "{branch}{} {} {}{mark}",
        names[0],
        term.paint(&dots, "d"),
        term.paint(&entry.value, entry.style)
    )];
    rows.extend(names[1..].iter().map(|line| format!("{stem}{line}")));
    for line in &entry.lines {
        rows.extend(wrap(line, WIDTH - 3).iter().map(|part| format!("{stem}{part}")));
    }
    if let Some(url) = &entry.url {
        rows.push(format!("{stem}{}", term.paint(url, "d")));
    }
    rows
}

fn tree_rows(term: &Terminal, entries: &[Entry]) -> Vec<String> {
    let [tee, bar, elbow, blank] = ["├─ ", "│  ", "└─ ", "   "].map(|glyph| term.paint(glyph, "d"));
    entries
        .iter()
        .enumerate()
        .flat_map(|(i, entry)| {
            if i == entries.len() - 1 { entry_rows(term, &elbow, &blank, entry) } else { entry_rows(term, &tee, &bar, entry) }
        })
        .collect()
}

fn list_rows(term: &Terminal, label: &str, entries: &[Entry], empty: &str) -> Vec<String> {
    if entries.is_empty() {
        return vec![empty.into()];
    }
    let mut rows = vec![heading(term, label, entries.len())];
    rows.extend(tree_rows(term, entries));
    rows
}

fn section_rows(term: &Terminal, sections: &[(String, Vec<Entry>)]) -> Vec<String> {
    let mut lines = Vec::new();
    for (label, entries) in sections {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(heading(term, label, entries.len()));
        lines.extend(tree_rows(term, entries));
    }
    lines
}

fn footnote_lines<'a>(term: &Terminal, entries: impl IntoIterator<Item = &'a Entry>) -> Vec<String> {
    let marks: Vec<&str> = entries.into_iter().filter_map(|entry| entry.mark).collect();
    let notes: Vec<String> = FOOTNOTES
        .iter()
        .filter(|(mark, _)| marks.contains(mark))
        .map(|(mark, note)| term.paint(&format!("{mark} {note}"), "d"))
        .collect();
    if notes.is_empty() {
        return notes;
    }
    let mut lines = vec![term.paint(&"─".repeat(WIDTH), "d")];
    lines.extend(notes);
    lines
}

fn price_label(item: &Value) -> String {
    match text(&item["priceStatus"]) {
        "for sale" | "resale" => format!("R$ {}", thousands(&item["price"])),
        "free" => "Free".into(),
        "off sale" => "Off sale".into(),
        _ => "Unknown".into(),
    }
}

fn price_entry(item: &Value) -> Entry {
    let status = text(&item["priceStatus"]);
    let style = lookup(&PRICE_STYLE, status).expect("every price status has a style");
    Entry { mark: lookup(&PRICE_MARK, status), ..Entry::new(text(&item["name"]), price_label(item), style) }
}

fn worn_entry(item: &Value) -> Entry {
    Entry { url: Some(text(&item["catalogUrl"]).into()), ..price_entry(item) }
}

fn total_lines(term: &Terminal, totals: &Value) -> Vec<String> {
    let breakdown = if totals["resale"]["count"] != 0 {
        format!(
            "  (for sale R$ {} + resale R$ {})",
            thousands(&totals["forSale"]["robux"]),
            thousands(&totals["resale"]["robux"])
        )
    } else {
        String::new()
    };
    let mut lines = vec![kv(term, "Total value", &format!("R$ {}{breakdown}", thousands(&totals["robux"])))];
    let parts: Vec<String> = [("Off sale", &totals["offSale"]), ("Unknown", &totals["unknown"])]
        .iter()
        .filter(|(_, n)| **n != 0)
        .map(|(label, n)| format!("{label} {n}"))
        .collect();
    if !parts.is_empty() {
        lines.push(kv(term, "Not counted", &format!("{}  ({})", count_of(uncounted(totals)), parts.join(", "))));
    }
    lines
}

fn render_user(term: &Terminal, user: &Value, _: &Value) -> Vec<String> {
    let rows = vec![
        kv(term, "User ID", &user["id"].to_string()),
        kv(term, "Username", text(&user["name"])),
        kv(term, "Display name", text(&user["displayName"])),
        kv(term, "Verified", if user["hasVerifiedBadge"] == true { "Yes" } else { "No" }),
        kv(term, "Profile", &term.paint(&format!("https://www.roblox.com/users/{}/profile", user["id"]), "cyan")),
    ];
    let mut lines = vec![title_rule(term, &user_title(user))];
    lines.extend(if term.art { with_face(term, "(o o)", "cyan", &rows, false) } else { rows });
    lines
}

fn slot_of(asset_type: &str) -> usize {
    SLOTS
        .iter()
        .position(|(_, _, types)| types.contains(&asset_type))
        .unwrap_or(if asset_type.ends_with("Animation") { MOVES_SLOT } else { OTHER_SLOT })
}

fn tree_pane(term: &Terminal, slots: &[Vec<Entry>]) -> Vec<String> {
    let mut pane = Vec::new();
    for (index, entries) in slots.iter().enumerate() {
        if entries.is_empty() {
            continue;
        }
        if !pane.is_empty() {
            pane.push(String::new());
        }
        let (name, color, _) = SLOTS[index];
        pane.push(format!(
            "{} {}",
            term.paint(&format!("{} {name}", index + 1), &format!("b {color}")),
            term.paint(&format!("({})", entries.len()), "d")
        ));
        pane.extend(tree_rows(term, entries));
    }
    if pane.is_empty() {
        pane.push("No worn items.".into());
    }
    pane
}

fn beside_doll(term: &Terminal, slots: &[Vec<Entry>], pane: &[String]) -> Vec<String> {
    (0..DOLL.len().max(pane.len()))
        .map(|i| {
            let line = pane.get(i).map(String::as_str).unwrap_or_default();
            let Some((figure, slot, mark)) = DOLL.get(i) else {
                return if line.is_empty() { String::new() } else { format!("{}{line}", " ".repeat(DOLL_COLUMN)) };
            };
            let style = if slots[*slot].is_empty() { "d" } else { SLOTS[*slot].1 };
            let marker = if mark.is_empty() { String::new() } else { format!(" {}", term.paint(mark, &format!("b {style}"))) };
            if !line.is_empty() {
                let marker = if marker.is_empty() { "  ".to_owned() } else { marker };
                format!("{}{marker}  {line}", term.paint(figure, style))
            } else if !marker.is_empty() {
                format!("{}{marker}", term.paint(figure, style))
            } else {
                term.paint(figure.trim_end(), style)
            }
        })
        .collect()
}

fn doll_lines(term: &Terminal, items: &[Value]) -> Vec<String> {
    let mut slots = SLOTS.map(|_| Vec::new());
    for item in items {
        slots[slot_of(text(&item["assetType"]))].push(worn_entry(item));
    }
    let pane = tree_pane(term, &slots);
    let mut lines = if term.art { beside_doll(term, &slots, &pane) } else { pane };
    lines.extend(footnote_lines(term, slots.iter().flatten()));
    lines
}

fn render_avatar(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let items = array(&result["items"]);
    let mut lines = vec![
        title_rule(term, &user_title(&result["user"])),
        kv(term, "User ID", &result["user"]["id"].to_string()),
        kv(term, "Avatar type", text(&result["avatarType"])),
        kv(term, "Worn items", &items.len().to_string()),
    ];
    lines.extend(total_lines(term, &result["totals"]));
    match result["imageUrl"].as_str() {
        Some(url) => lines.extend([term.paint("Avatar image", "d"), term.paint(url, "cyan")]),
        None => lines.push(kv(term, "Avatar image", "(not available)")),
    }
    lines.push(String::new());
    lines.extend(doll_lines(term, items));
    lines
}

fn render_presence(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let status = text(&result["status"]);
    let (_, label, face, color) =
        *STATUS_LOOK.iter().find(|(key, ..)| *key == status).expect("status comes from PRESENCE_STATUS or is unknown");
    let location = if status == "offline" { None } else { result["lastLocation"].as_str() };
    let place_url = result["placeUrl"].as_str();
    let mut lines = vec![title_rule(term, &user_title(&result["user"]))];
    if term.art {
        let art_label = if status == "offline" { format!("z z z  {label}") } else { label.to_owned() };
        lines.extend(with_face(term, face, color, &bubble(term, &art_label, &format!("b {color}"), location), true));
        if let Some(url) = place_url {
            lines.push(format!("{}{}", " ".repeat(FACE_COLUMN), term.paint(url, "cyan")));
        }
    } else {
        lines.push(kv(term, "Status", label));
        if let Some(location) = location {
            lines.push(kv(term, "Location", location));
        }
        if let Some(url) = place_url {
            lines.push(kv(term, "Place", url));
        }
    }
    let note = if status == "offline" {
        Some(OFFLINE_NOTE)
    } else if result["detailsHidden"] == true {
        Some(HIDDEN_NOTE)
    } else {
        None
    };
    if let Some(note) = note {
        lines.push(term.paint(&format!("Note: {note}"), "d"));
    }
    lines
}

fn render_social(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let rows = vec![
        kv(term, "User ID", &result["user"]["id"].to_string()),
        kv(term, "Username", text(&result["user"]["name"])),
        kv(term, "Friends", &thousands(&result["friends"])),
        kv(term, "Followers", &thousands(&result["followers"])),
        kv(term, "Following", &thousands(&result["following"])),
    ];
    let mut lines = vec![title_rule(term, &user_title(&result["user"]))];
    lines.extend(if term.art { with_face(term, "(o o)", "cyan", &rows, false) } else { rows });
    lines
}

fn render_outfits(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let entries: Vec<Entry> = array(&result["outfits"])
        .iter()
        .map(|o| Entry { lines: vec![format!("Outfit ID {}", o["id"])], ..Entry::new(text(&o["name"]), text(&o["outfitType"]), "d") })
        .collect();
    let mut lines = vec![title_rule(term, &user_title(&result["user"]))];
    lines.extend(list_rows(term, "Saved outfits", &entries, "No saved outfits."));
    lines
}

fn render_outfit(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let items = array(&result["items"]);
    let mut lines = vec![
        title_rule(term, text(&result["name"])),
        kv(term, "Outfit ID", &result["id"].to_string()),
        kv(term, "Avatar type", text(&result["avatarType"])),
        kv(term, "Worn items", &items.len().to_string()),
    ];
    lines.extend(total_lines(term, &result["totals"]));
    lines.push(String::new());
    lines.extend(doll_lines(term, items));
    lines
}

fn render_compare(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let first = text(&result["users"][0]["user"]["name"]);
    let second = text(&result["users"][1]["user"]["name"]);
    let sections: Vec<(String, Vec<Entry>)> =
        [("Both".to_owned(), "both"), (format!("Only {first}"), "onlyFirst"), (format!("Only {second}"), "onlySecond")]
            .into_iter()
            .map(|(label, key)| (label, array(&result[key]).iter().map(worn_entry).collect()))
            .collect();
    let dress = &result["toDressLikeFirst"];
    let missing = uncounted(dress);
    let unpriced = if missing > 0 { format!("  ({missing} without a price)") } else { String::new() };
    let mut lines = vec![title_rule(term, &format!("{first} vs {second}"))];
    for side in array(&result["users"]) {
        let value = format!("R$ {}  ({} worn)", thousands(&side["totals"]["robux"]), side["worn"]);
        lines.push(kv(term, text(&side["user"]["name"]), &value));
    }
    lines.push(String::new());
    lines.extend(section_rows(term, &sections));
    lines.push(String::new());
    lines.push(format!("To dress like {first}: R$ {}{unpriced}", thousands(&dress["robux"])));
    lines.extend(footnote_lines(term, sections.iter().flat_map(|(_, entries)| entries)));
    lines
}

fn render_rank(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let metric = rank_by(text(&result["by"]));
    let mut lines = vec![title_rule(term, &format!("Ranked by {}", metric.title))];
    for row in array(&result["ranked"]) {
        let missing = row.get("totals").map_or(0, uncounted);
        let value = format!("{}{}", metric.prefix, thousands(&row["value"]));
        let entry = Entry {
            lines: if missing > 0 { vec![format!("{} not counted", count_of(missing))] } else { Vec::new() },
            ..Entry::new(text(&row["user"]["name"]), value, "b")
        };
        lines.extend(entry_rows(term, &pad_end(&row["rank"].to_string(), 3), "   ", &entry));
    }
    for fail in array(&result["failed"]) {
        let entry = Entry::new(text(&fail["input"]), look(text(&fail["error"])).1, "d");
        lines.extend(entry_rows(term, "-  ", "   ", &entry));
    }
    lines
}

fn render_catalog(term: &Terminal, result: &Value, query: &Value) -> Vec<String> {
    let kind = catalog_list(text(&result["list"]));
    let mut lines = vec![title_rule(term, kind.title)];
    if let Some(creator) = result["creator"].as_str() {
        lines.push(kv(term, "Creator", creator));
    }
    if let Some(category) = result["category"].as_str() {
        lines.push(kv(term, "Category", category));
    }
    if lines.len() > 1 {
        lines.push(String::new());
    }
    let entries: Vec<Entry> = array(&result["items"])
        .iter()
        .map(|item| {
            let noun = if item["favorites"] == 1 { "favorite" } else { "favorites" };
            let favorites = format!("{} {noun}", thousands(&item["favorites"]));
            let created = head(text(&item["created"]), 10);
            Entry {
                lines: vec![format!("by {} · {favorites} · {created}", text(&item["creator"]["name"]))],
                url: Some(text(&item["url"]).into()),
                ..price_entry(item)
            }
        })
        .collect();
    lines.extend(list_rows(term, kind.heading, &entries, "No catalog items."));
    lines.extend(footnote_lines(term, &entries));
    let scanned = result["scanned"].as_u64().unwrap_or_default();
    if let Some(days) = kind.recent_days
        && query["limit"].as_u64().is_some_and(|limit| (entries.len() as u64) < limit)
        && scanned > 0
    {
        let note = format!(
            "Note: {} of the top {} this week were made in the last {days} days.",
            entries.len(),
            count_of(scanned)
        );
        lines.push(term.paint(&note, "d"));
    }
    lines
}

fn render_game(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let genre = match (result["genre"].as_str(), result["subgenre"].as_str()) {
        (None, _) => "(not set)".to_owned(),
        (Some(genre), None) => genre.to_owned(),
        (Some(genre), Some(subgenre)) => format!("{genre} / {subgenre}"),
    };
    let votes = if result["upVotes"].is_null() {
        "(not available)".to_owned()
    } else {
        format!("{} up / {} down", thousands(&result["upVotes"]), thousands(&result["downVotes"]))
    };
    let creator = format!("{} ({})", text(&result["creator"]["name"]), text(&result["creator"]["type"]));
    vec![
        title_rule(term, text(&result["name"])),
        kv(term, "Universe ID", &result["universeId"].to_string()),
        kv(term, "Place ID", &result["placeId"].to_string()),
        kv(term, "Creator", &creator),
        kv(term, "Genre", &genre),
        kv(term, "Playing", &thousands(&result["playing"])),
        kv(term, "Visits", &thousands(&result["visits"])),
        kv(term, "Favorites", &thousands(&result["favorites"])),
        kv(term, "Votes", &votes),
        kv(term, "Max players", &result["maxPlayers"].to_string()),
        kv(term, "Created", head(text(&result["created"]), 10)),
        kv(term, "Updated", head(text(&result["updated"]), 10)),
        kv(term, "Page", &term.paint(text(&result["url"]), "cyan")),
    ]
}

fn pass_entry(pass: &Value) -> Entry {
    let entry = price_entry(pass);
    if pass["salePrice"].is_null() {
        return entry;
    }
    Entry { mark: Some(SALE_MARK), lines: vec![format!("Sale price R$ {}", thousands(&pass["salePrice"]))], ..entry }
}

fn render_passes(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let passes = array(&result["passes"]);
    let section = |off_sale: bool| -> Vec<Entry> {
        passes.iter().filter(|pass| (pass["priceStatus"] == "off sale") == off_sale).map(pass_entry).collect()
    };
    let sections = [("For sale".to_owned(), section(false)), ("Off sale".to_owned(), section(true))];
    let mut lines = vec![
        title_rule(term, text(&result["name"])),
        kv(term, "Page", &term.paint(text(&result["url"]), "cyan")),
        String::new(),
    ];
    if passes.is_empty() {
        lines.push("No game passes.".into());
    } else {
        lines.extend(section_rows(term, &sections));
    }
    lines.extend(footnote_lines(term, sections.iter().flat_map(|(_, entries)| entries)));
    lines
}

fn badge_entry(badge: &Value) -> Entry {
    let past_day = format!("{} in the past day", thousands(&badge["awardedPastDay"]));
    Entry {
        lines: vec![if badge["enabled"] == true { past_day } else { format!("Disabled · {past_day}") }],
        url: Some(text(&badge["url"]).into()),
        ..Entry::new(text(&badge["name"]), format!("{} awarded", thousands(&badge["awarded"])), "b")
    }
}

fn render_badges(term: &Terminal, result: &Value, _: &Value) -> Vec<String> {
    let entries: Vec<Entry> = array(&result["badges"]).iter().map(badge_entry).collect();
    let mut lines = vec![title_rule(term, text(&result["name"]))];
    lines.extend(list_rows(term, "Badges", &entries, "No badges."));
    lines
}

fn render_error(term: &Terminal, err: &CliError) -> Vec<String> {
    let (face, label, _) = look(err.kind);
    let mut lines = if term.art {
        with_face(term, face, "red", &bubble(term, label, "b red", Some(&err.message)), true)
    } else {
        wrap(&format!("Error: {}", err.message), WIDTH)
    };
    lines.push("What you can try:".into());
    for (i, fix) in err.fixes.iter().enumerate() {
        for (j, part) in fix.split('\n').enumerate() {
            lines.push(if j == 0 { format!("  {}. {part}", i + 1) } else { format!("     {part}") });
        }
    }
    lines
}

fn single(positionals: &[String], _: &Options) -> Result<Value, CliError> {
    Ok(json!(positionals[0]))
}

fn place(positionals: &[String], _: &Options) -> Result<Value, CliError> {
    parse_place(&positionals[0]).map(Value::from)
}

struct Command {
    name: &'static str,
    args: (usize, usize),
    options: &'static [&'static str],
    required: &'static [&'static str],
    parse: fn(&[String], &Options) -> Result<Value, CliError>,
    run: fn(&Value) -> Result<Value, CliError>,
    render: fn(&Terminal, &Value, &Value) -> Vec<String>,
    failed: Option<fn(&Value) -> bool>,
}

static COMMANDS: [Command; 12] = [
    Command { name: "user", args: (1, 1), options: &[], required: &[], parse: single, run: |query| lookup_user(text(query)), render: render_user, failed: None },
    Command { name: "avatar", args: (1, 1), options: &["json"], required: &[], parse: single, run: avatar, render: render_avatar, failed: None },
    Command { name: "presence", args: (1, 1), options: &["json"], required: &[], parse: single, run: presence, render: render_presence, failed: None },
    Command { name: "social", args: (1, 1), options: &["json"], required: &[], parse: single, run: social, render: render_social, failed: None },
    Command {
        name: "outfits",
        args: (1, 1),
        options: &["json", "all"],
        required: &[],
        parse: |positionals, options| Ok(json!({ "input": positionals[0], "all": options.contains_key("all") })),
        run: outfits,
        render: render_outfits,
        failed: None,
    },
    Command { name: "outfit", args: (1, 1), options: &["json"], required: &[], parse: |positionals, _| parse_outfit_id(&positionals[0]).map(Value::from), run: outfit, render: render_outfit, failed: None },
    Command { name: "compare", args: (2, 2), options: &["json"], required: &[], parse: |positionals, _| Ok(json!(positionals)), run: compare, render: render_compare, failed: None },
    Command {
        name: "rank",
        args: (1, usize::MAX),
        options: &["json", "by"],
        required: &["by"],
        parse: parse_rank,
        run: rank,
        render: render_rank,
        failed: Some(|result| !array(&result["failed"]).is_empty()),
    },
    Command { name: "catalog", args: (1, 1), options: &["json", "creator", "category", "limit"], required: &[], parse: parse_catalog, run: catalog, render: render_catalog, failed: None },
    Command { name: "game", args: (1, 1), options: &["json"], required: &[], parse: place, run: game, render: render_game, failed: None },
    Command { name: "passes", args: (1, 1), options: &["json"], required: &[], parse: place, run: passes, render: render_passes, failed: None },
    Command { name: "badges", args: (1, 1), options: &["json"], required: &[], parse: place, run: badges, render: render_badges, failed: None },
];

struct Call {
    positionals: Vec<String>,
    options: Options,
}

fn parse_call(spec: &Command, tokens: &[String]) -> Option<Call> {
    let mut positionals = Vec::new();
    let mut options = Options::new();
    let mut rest = tokens.iter();
    while let Some(token) = rest.next() {
        let Some(name) = token.strip_prefix("--") else {
            positionals.push(token.clone());
            continue;
        };
        if FLAG_OPTIONS.contains(&name) {
            options.insert(name.into(), Value::Bool(true));
        } else if VALUE_OPTIONS.contains(&name)
            && let Some(value) = rest.next()
        {
            options.insert(name.into(), json!(value));
        } else {
            return None;
        }
    }
    let (min, max) = spec.args;
    let fits = (min..=max).contains(&positionals.len())
        && options.keys().all(|name| spec.options.contains(&name.as_str()))
        && spec.required.iter().all(|name| options.contains_key(*name));
    fits.then_some(Call { positionals, options })
}

fn main() {
    let argv: Vec<String> = std::env::args_os().skip(1).map(|arg| arg.to_string_lossy().into_owned()).collect();
    let command = argv.first().map_or("", String::as_str);
    if matches!(command, "" | "-h" | "--help") {
        println!("{HELP}");
        exit(if command.is_empty() { 1 } else { 0 });
    }
    if command == "--version" {
        println!("{}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let Some((spec, call)) = COMMANDS
        .iter()
        .find(|spec| spec.name == command)
        .and_then(|spec| Some((spec, parse_call(spec, &argv[1..])?)))
    else {
        eprintln!("{HELP}");
        exit(1);
    };
    let outcome = (spec.parse)(&call.positionals, &call.options).and_then(|query| Ok(((spec.run)(&query)?, query)));
    match outcome {
        Ok((result, query)) => {
            if call.options.contains_key("json") {
                println!("{}", serde_json::to_string_pretty(&result).expect("JSON value serializes"));
            } else {
                println!("{}", (spec.render)(&Terminal::new(std::io::stdout().is_terminal()), &result, &query).join("\n"));
            }
            if spec.failed.is_some_and(|failed| failed(&result)) {
                exit(1);
            }
        }
        Err(err) => {
            eprintln!("{}", render_error(&Terminal::new(std::io::stderr().is_terminal()), &err).join("\n"));
            exit(1);
        }
    }
}
