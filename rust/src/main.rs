use serde_json::{Value, json};
use std::io::IsTerminal;
use std::process::exit;
use std::sync::LazyLock;
use ureq::Agent;

const HELP: &str = "Usage: rblx <command> [args]

Commands:
  user <name>              Look up a Roblox user by username
  avatar <name|userId>     Show the avatar image and worn items
  presence <name|userId>   Show online status and current game

Options:
  --json        Print JSON (avatar, presence)
  --version     Show the version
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
const FOOTNOTES: [(&str, &str); 2] = [
    ("resale", "*1 Limited item, sold only by resellers. The price is the lowest resale price."),
    ("unknown", "*2 Roblox returned no price for this item."),
];
const STATUS_PAGE_FIX: &str = "Check whether Roblox is down: https://status.roblox.com";

static AGENT: LazyLock<Agent> =
    LazyLock::new(|| Agent::config_builder().http_status_as_error(false).build().into());

enum Failure {
    NotFound(String),
    RateLimit,
    Network(String),
    Status(u16),
    Invalid(String),
}

impl Failure {
    fn message(&self) -> String {
        match self {
            Failure::NotFound(input) => format!("No Roblox user matches \"{input}\"."),
            Failure::RateLimit => "Roblox is getting too many requests (HTTP 429).".into(),
            Failure::Network(detail) => format!("Network error: {detail}"),
            Failure::Status(code) => format!("Roblox API returned HTTP {code}."),
            Failure::Invalid(detail) => format!("Invalid response from Roblox API: {detail}"),
        }
    }

    fn look(&self) -> (&'static str, &'static str) {
        match self {
            Failure::NotFound(_) => ("(? ?)", "Not found"),
            Failure::RateLimit => ("(x x)", "Slow down"),
            Failure::Network(_) => ("(x x)", "No connection"),
            Failure::Status(_) | Failure::Invalid(_) => ("(x x)", "Roblox error"),
        }
    }

    fn fixes(&self) -> Vec<String> {
        match self {
            Failure::NotFound(input) => vec![
                "Check the spelling of the username or user ID.".into(),
                "Use the username (after the @), not the display name.".into(),
                format!("Search on the website:\nhttps://www.roblox.com/search/users?keyword={}", percent_encode(input)),
            ],
            Failure::RateLimit => vec!["Wait about a minute, then run the same command again.".into()],
            Failure::Network(_) => vec!["Check your internet connection.".into(), STATUS_PAGE_FIX.into()],
            Failure::Status(_) | Failure::Invalid(_) => vec!["Try again in a few minutes.".into(), STATUS_PAGE_FIX.into()],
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
    result.map_err(|err| Failure::Network(err.to_string()))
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
        429 => return Err(Failure::RateLimit),
        200..=299 => {}
        code => return Err(Failure::Status(code)),
    }
    let text = res.body_mut().read_to_string().map_err(|err| Failure::Network(err.to_string()))?;
    let mut parsed = serde_json::from_str(&text).map_err(|err| Failure::Invalid(err.to_string()))?;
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

fn lookup_user(name: &str) -> Result<Value, Failure> {
    let body = json!({ "usernames": [name], "excludeBannedUsers": false });
    let parsed = api("https://users.roblox.com/v1/usernames/users", Some(body))?;
    parsed["data"]
        .as_array()
        .and_then(|users| users.first().cloned())
        .ok_or_else(|| Failure::NotFound(name.into()))
}

fn resolve_user(input: &str) -> Result<Value, Failure> {
    if input.is_empty() || !input.bytes().all(|b| b.is_ascii_digit()) {
        return lookup_user(input);
    }
    api(&format!("https://users.roblox.com/v1/users/{input}"), None).map_err(|err| match err {
        Failure::Status(404) => Failure::NotFound(input.into()),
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

fn thousands(n: u64) -> String {
    let digits = n.to_string();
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

fn title_rule(term: &Terminal, user: &Value) -> String {
    let title = format!("{} (@{})", text(&user["displayName"]), text(&user["name"]));
    let fill = "━".repeat(WIDTH.saturating_sub(4 + width(&title)));
    format!("{} {} {}", term.paint("━━", "d"), term.paint(&title, "b"), term.paint(&fill, "d"))
}

fn kv(term: &Terminal, label: &str, value: &str) -> String {
    format!("{}{value}", term.paint(&pad_end(label, KV_LABEL), "d"))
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

fn render_user(term: &Terminal, user: &Value) -> Vec<String> {
    let rows = vec![
        kv(term, "User ID", &user["id"].to_string()),
        kv(term, "Username", text(&user["name"])),
        kv(term, "Display name", text(&user["displayName"])),
        kv(term, "Verified", if user["hasVerifiedBadge"] == true { "Yes" } else { "No" }),
        kv(term, "Profile", &term.paint(&format!("https://www.roblox.com/users/{}/profile", user["id"]), "cyan")),
    ];
    let mut lines = vec![title_rule(term, user)];
    lines.extend(if term.art { with_face(term, "(o o)", "cyan", &rows, false) } else { rows });
    lines
}

fn slot_of(asset_type: &str) -> usize {
    SLOTS
        .iter()
        .position(|(_, _, types)| types.contains(&asset_type))
        .unwrap_or(if asset_type.ends_with("Animation") { MOVES_SLOT } else { OTHER_SLOT })
}

fn price_label(item: &Value) -> String {
    match text(&item["priceStatus"]) {
        "for sale" | "resale" => format!("R$ {}", thousands(item["price"].as_u64().expect("priced item has a positive price"))),
        "free" => "Free".into(),
        "off sale" => "Off sale".into(),
        _ => "Unknown".into(),
    }
}

fn price_style(status: &str) -> &'static str {
    match status {
        "for sale" => "b",
        "resale" => "b magenta",
        "free" => "green",
        "off sale" => "gray",
        _ => "d",
    }
}

fn price_mark(status: &str) -> Option<&'static str> {
    match status {
        "resale" => Some("*1"),
        "unknown" => Some("*2"),
        _ => None,
    }
}

fn item_rows(term: &Terminal, item: &Value, last: bool) -> Vec<String> {
    let (branch, stem) = if last { ("└─ ", "   ") } else { ("├─ ", "│  ") };
    let (branch, stem) = (term.paint(branch, "d"), term.paint(stem, "d"));
    let status = text(&item["priceStatus"]);
    let price = price_label(item);
    let names = wrap(text(&item["name"]), PRICE_END - 7 - width(&price));
    let dots = ".".repeat(PRICE_END - 5 - width(&names[0]) - width(&price));
    let marker = price_mark(status).map(|mark| format!(" {}", term.paint(mark, "d"))).unwrap_or_default();
    let mut rows = vec![format!(
        "{branch}{} {} {}{marker}",
        names[0],
        term.paint(&dots, "d"),
        term.paint(&price, price_style(status))
    )];
    rows.extend(names[1..].iter().map(|line| format!("{stem}{line}")));
    rows.push(format!("{stem}{}", term.paint(text(&item["catalogUrl"]), "d")));
    rows
}

fn tree_pane(term: &Terminal, slots: &[Vec<&Value>]) -> Vec<String> {
    let mut pane = Vec::new();
    for (index, items) in slots.iter().enumerate() {
        if items.is_empty() {
            continue;
        }
        if !pane.is_empty() {
            pane.push(String::new());
        }
        let (name, color, _) = SLOTS[index];
        pane.push(format!(
            "{} {}",
            term.paint(&format!("{} {name}", index + 1), &format!("b {color}")),
            term.paint(&format!("({})", items.len()), "d")
        ));
        for (i, item) in items.iter().enumerate() {
            pane.extend(item_rows(term, item, i == items.len() - 1));
        }
    }
    if pane.is_empty() {
        pane.push("No worn items.".into());
    }
    pane
}

fn beside_doll(term: &Terminal, slots: &[Vec<&Value>], pane: &[String]) -> Vec<String> {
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

fn render_avatar(term: &Terminal, result: &Value) -> Vec<String> {
    let items = result["items"].as_array().cloned().unwrap_or_default();
    let mut lines = vec![
        title_rule(term, &result["user"]),
        kv(term, "User ID", &result["user"]["id"].to_string()),
        kv(term, "Avatar type", text(&result["avatarType"])),
        kv(term, "Worn items", &items.len().to_string()),
    ];
    match result["imageUrl"].as_str() {
        Some(url) => lines.extend([term.paint("Avatar image", "d"), term.paint(url, "cyan")]),
        None => lines.push(kv(term, "Avatar image", "(not available)")),
    }
    lines.push(String::new());
    let mut slots: Vec<Vec<&Value>> = vec![Vec::new(); SLOTS.len()];
    for item in &items {
        slots[slot_of(text(&item["assetType"]))].push(item);
    }
    let pane = tree_pane(term, &slots);
    lines.extend(if term.art { beside_doll(term, &slots, &pane) } else { pane });
    let notes: Vec<&str> = FOOTNOTES
        .iter()
        .filter(|(status, _)| items.iter().any(|item| item["priceStatus"] == *status))
        .map(|(_, note)| *note)
        .collect();
    if !notes.is_empty() {
        lines.push(term.paint(&"─".repeat(WIDTH), "d"));
        lines.extend(notes.iter().map(|note| term.paint(note, "d")));
    }
    lines
}

fn render_presence(term: &Terminal, result: &Value) -> Vec<String> {
    let status = text(&result["status"]);
    let (_, label, face, color) =
        *STATUS_LOOK.iter().find(|(key, ..)| *key == status).expect("status comes from PRESENCE_STATUS or is unknown");
    let location = if status == "offline" { None } else { result["lastLocation"].as_str() };
    let place_url = result["placeUrl"].as_str();
    let mut lines = vec![title_rule(term, &result["user"])];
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

fn render_error(term: &Terminal, err: &Failure) -> Vec<String> {
    let (face, label) = err.look();
    let message = err.message();
    let mut lines = if term.art {
        with_face(term, face, "red", &bubble(term, label, "b red", Some(&message)), true)
    } else {
        wrap(&format!("Error: {message}"), WIDTH)
    };
    lines.push("What you can try:".into());
    for (i, fix) in err.fixes().iter().enumerate() {
        for (j, part) in fix.split('\n').enumerate() {
            lines.push(if j == 0 { format!("  {}. {part}", i + 1) } else { format!("     {part}") });
        }
    }
    lines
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
        Some("--version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some(command) => command,
    };
    let rest = &argv[1..];
    let args: Vec<&str> = rest.iter().map(String::as_str).filter(|a| *a != "--json").collect();
    let as_json = args.len() != rest.len();

    type Run = fn(&str) -> Result<Value, Failure>;
    type Render = fn(&Terminal, &Value) -> Vec<String>;
    let (run, render): (Run, Render) = match (command, args.as_slice()) {
        ("user", [_]) if !as_json => (lookup_user, render_user),
        ("avatar", [_]) => (avatar, render_avatar),
        ("presence", [_]) => (presence, render_presence),
        _ => {
            eprintln!("{HELP}");
            exit(1);
        }
    };

    match run(args[0]) {
        Ok(result) if as_json => println!("{}", serde_json::to_string_pretty(&result).expect("JSON value serializes")),
        Ok(result) => println!("{}", render(&Terminal::new(std::io::stdout().is_terminal()), &result).join("\n")),
        Err(err) => {
            eprintln!("{}", render_error(&Terminal::new(std::io::stderr().is_terminal()), &err).join("\n"));
            exit(1);
        }
    }
}
