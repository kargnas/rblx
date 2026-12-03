use serde_json::{Value, json};
use std::fmt;
use std::process::exit;
use std::sync::LazyLock;
use ureq::Agent;

const HELP: &str = "Usage: rblx-cli <command> [args]

Commands:
  user <name>              Look up a Roblox user by username
  avatar <name|userId>     Show the avatar image and worn items
  presence <name|userId>   Show online status and current game

Options:
  --json        Print JSON (avatar, presence)
  -h, --help    Show this help";

const GROUPS: [&str; 6] = ["clothing", "accessories", "face", "body", "animations", "other"];
const GROUP_BY_TYPE: [(&str, &[&str]); 4] = [
    ("clothing", &["TShirt", "Shirt", "Pants", "TShirtAccessory", "ShirtAccessory", "PantsAccessory", "JacketAccessory", "SweaterAccessory", "ShortsAccessory", "LeftShoeAccessory", "RightShoeAccessory", "DressSkirtAccessory"]),
    ("accessories", &["Hat", "HairAccessory", "FaceAccessory", "NeckAccessory", "ShoulderAccessory", "FrontAccessory", "BackAccessory", "WaistAccessory"]),
    ("face", &["Face", "EyebrowAccessory", "EyelashAccessory"]),
    ("body", &["Head", "DynamicHead", "Torso", "RightArm", "LeftArm", "LeftLeg", "RightLeg"]),
];
const RESALE_RESTRICTIONS: [&str; 3] = ["Limited", "LimitedUnique", "Collectible"];
const PRESENCE_STATUS: [&str; 5] = ["offline", "online", "in-game", "in-studio", "invisible"];
const HIDDEN_NOTE: &str = "Roblox hides game details, and may hide online status, from signed-out requests.";

static AGENT: LazyLock<Agent> =
    LazyLock::new(|| Agent::config_builder().http_status_as_error(false).build().into());

enum Failure {
    Status(u16),
    Message(String),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Failure::Status(code) => write!(f, "Roblox API returned HTTP {code}"),
            Failure::Message(message) => f.write_str(message),
        }
    }
}

type Response = ureq::http::Response<ureq::Body>;

fn send(url: &str, body: Option<&Value>, csrf_token: Option<&str>) -> Result<Response, Failure> {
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
    result.map_err(|err| Failure::Message(format!("Network error: {err}")))
}

fn api(url: &str, body: Option<Value>) -> Result<Value, Failure> {
    let mut res = send(url, body.as_ref(), None)?;
    let csrf_token = res
        .headers()
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    if let (403, Some(token)) = (res.status().as_u16(), csrf_token) {
        res = send(url, body.as_ref(), Some(&token))?;
    }
    match res.status().as_u16() {
        429 => {
            return Err(Failure::Message(
                "Rate limited by Roblox API (HTTP 429). Wait a minute and try again.".into(),
            ));
        }
        200..=299 => {}
        code => return Err(Failure::Status(code)),
    }
    let text = res
        .body_mut()
        .read_to_string()
        .map_err(|err| Failure::Message(format!("Network error: {err}")))?;
    serde_json::from_str(&text)
        .map_err(|err| Failure::Message(format!("Invalid response from Roblox API: {err}")))
}

fn lookup_user(name: &str) -> Result<Value, Failure> {
    let body = json!({ "usernames": [name], "excludeBannedUsers": false });
    let parsed = api("https://users.roblox.com/v1/usernames/users", Some(body))?;
    parsed["data"]
        .as_array()
        .and_then(|users| users.first().cloned())
        .ok_or_else(|| Failure::Message(format!("User not found: {name}")))
}

fn resolve_user(input: &str) -> Result<Value, Failure> {
    if input.is_empty() || !input.bytes().all(|b| b.is_ascii_digit()) {
        return lookup_user(input);
    }
    api(&format!("https://users.roblox.com/v1/users/{input}"), None).map_err(|err| match err {
        Failure::Status(404) => Failure::Message(format!("User not found: {input}")),
        other => other,
    })
}

fn public_user(user: &Value) -> Value {
    json!({ "id": user["id"], "name": user["name"], "displayName": user["displayName"] })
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
        let resellable = detail["itemRestrictions"]
            .as_array()
            .is_some_and(|r| r.iter().any(|v| v.as_str().is_some_and(|s| RESALE_RESTRICTIONS.contains(&s))));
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

fn price_text(item: &Value) -> String {
    match item["priceStatus"].as_str().unwrap_or_default() {
        "for sale" => format!("{} R$", item["price"]),
        "resale" => format!("resale {} R$", item["price"]),
        status => status.to_owned(),
    }
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn avatar(input: &str) -> Result<Value, Failure> {
    let user = resolve_user(input)?;
    let id = &user["id"];
    let av = api(&format!("https://avatar.roblox.com/v1/users/{id}/avatar"), None)?;
    let thumb = api(
        &format!("https://thumbnails.roblox.com/v1/users/avatar?userIds={id}&size=420x420&format=Png"),
        None,
    )?;
    let assets = av["assets"].as_array().cloned().unwrap_or_default();
    let mut details = Vec::new();
    if !assets.is_empty() {
        let ids: Vec<Value> = assets.iter().map(|a| json!({ "itemType": "Asset", "id": a["id"] })).collect();
        let catalog = api(
            "https://catalog.roblox.com/v1/catalog/items/details",
            Some(json!({ "items": ids })),
        )?;
        details = catalog["data"].as_array().cloned().unwrap_or_default();
    }
    let mut items: Vec<Value> = assets
        .iter()
        .map(|a| {
            let asset_type = text(&a["assetType"]["name"]);
            let (price_status, price) = price_of(details.iter().find(|d| d["id"] == a["id"]));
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
    let image = &thumb["data"][0];
    let image_url = match (text(&image["state"]), text(&image["imageUrl"])) {
        ("Completed", url) if !url.is_empty() => json!(url),
        _ => Value::Null,
    };
    Ok(json!({
        "user": public_user(&user),
        "avatarType": av["playerAvatarType"],
        "imageUrl": image_url,
        "scales": av["scales"],
        "bodyColors": av["bodyColors"],
        "items": items,
    }))
}

fn print_user(user: &Value) {
    println!("userId:      {}", user["id"]);
    println!("name:        {}", text(&user["name"]));
    println!("displayName: {}", text(&user["displayName"]));
}

fn print_avatar(result: &Value) {
    println!("userId:      {}", result["user"]["id"]);
    println!("name:        {}", text(&result["user"]["name"]));
    println!("displayName: {}", text(&result["user"]["displayName"]));
    println!("avatarType:  {}", text(&result["avatarType"]));
    println!("imageUrl:    {}", result["imageUrl"].as_str().unwrap_or("(not available)"));
    let items = result["items"].as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        println!("\n(no worn items)");
        return;
    }
    for group in GROUPS {
        let in_group: Vec<&Value> = items.iter().filter(|item| item["group"] == group).collect();
        if in_group.is_empty() {
            continue;
        }
        println!("\n{group}");
        for item in in_group {
            println!(
                "  {} | {} | {} | {}",
                text(&item["name"]),
                text(&item["assetType"]),
                price_text(item),
                text(&item["catalogUrl"])
            );
        }
    }
}

fn presence(input: &str) -> Result<Value, Failure> {
    let user = resolve_user(input)?;
    let parsed = api(
        "https://presence.roblox.com/v1/presence/users",
        Some(json!({ "userIds": [user["id"]] })),
    )?;
    let p = &parsed["userPresences"][0];
    let status = p["userPresenceType"]
        .as_u64()
        .and_then(|i| PRESENCE_STATUS.get(i as usize))
        .copied()
        .unwrap_or("unknown");
    let place_url = match p["placeId"].as_u64() {
        Some(place_id) => json!(format!("https://www.roblox.com/games/{place_id}")),
        None => Value::Null,
    };
    let last_location = match text(&p["lastLocation"]) {
        "" => Value::Null,
        location => json!(location),
    };
    Ok(json!({
        "user": public_user(&user),
        "status": status,
        "lastLocation": last_location,
        "placeId": p["placeId"],
        "universeId": p["universeId"],
        "gameId": p["gameId"],
        "placeUrl": place_url,
        "detailsHidden": place_url.is_null(),
    }))
}

fn print_presence(result: &Value) {
    println!("userId:       {}", result["user"]["id"]);
    println!("name:         {}", text(&result["user"]["name"]));
    println!("displayName:  {}", text(&result["user"]["displayName"]));
    println!("status:       {}", text(&result["status"]));
    if let Some(location) = result["lastLocation"].as_str() {
        println!("lastLocation: {location}");
    }
    if let Some(url) = result["placeUrl"].as_str() {
        println!("placeUrl:     {url}");
    }
    if result["detailsHidden"] == true {
        println!("note:         {HIDDEN_NOTE}");
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let command = match argv.first().map(String::as_str) {
        None => {
            println!("{HELP}");
            exit(1);
        }
        Some("-h" | "--help") => {
            println!("{HELP}");
            return;
        }
        Some(command) => command,
    };
    let rest = &argv[1..];
    let args: Vec<&str> = rest.iter().map(String::as_str).filter(|a| *a != "--json").collect();
    let as_json = args.len() != rest.len();

    type Run = fn(&str) -> Result<Value, Failure>;
    let (run, show): (Run, fn(&Value)) = match (command, args.as_slice()) {
        ("user", [_]) if !as_json => (lookup_user, print_user),
        ("avatar", [_]) => (avatar, print_avatar),
        ("presence", [_]) => (presence, print_presence),
        _ => {
            eprintln!("{HELP}");
            exit(1);
        }
    };

    match run(args[0]) {
        Ok(result) if as_json => println!("{}", serde_json::to_string_pretty(&result).expect("JSON value serializes")),
        Ok(result) => show(&result),
        Err(err) => {
            eprintln!("Error: {err}");
            exit(1);
        }
    }
}
