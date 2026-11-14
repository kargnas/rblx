use serde_json::{Value, json};
use std::process::exit;

const HELP: &str = "Usage: rblx-cli <command> [args]

Commands:
  user <name>   Look up a Roblox user by username

Options:
  -h, --help    Show this help";

fn lookup_user(name: &str) -> Result<Value, String> {
    let body = json!({ "usernames": [name], "excludeBannedUsers": false }).to_string();
    let mut res = ureq::post("https://users.roblox.com/v1/usernames/users")
        .header("Content-Type", "application/json")
        .send(body)
        .map_err(|err| match err {
            ureq::Error::StatusCode(code) => format!("Roblox API returned HTTP {code}"),
            other => format!("Network error: {other}"),
        })?;
    let text = res
        .body_mut()
        .read_to_string()
        .map_err(|err| format!("Network error: {err}"))?;
    let parsed: Value =
        serde_json::from_str(&text).map_err(|err| format!("Invalid response from Roblox API: {err}"))?;
    parsed["data"]
        .as_array()
        .and_then(|users| users.first().cloned())
        .ok_or_else(|| format!("User not found: {name}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {
            println!("{HELP}");
            exit(1);
        }
        Some("-h" | "--help") => {
            println!("{HELP}");
            return;
        }
        Some("user") if args.len() == 2 => {}
        Some(_) => {
            eprintln!("{HELP}");
            exit(1);
        }
    }

    match lookup_user(&args[1]) {
        Ok(user) => {
            println!("userId:      {}", user["id"]);
            println!("name:        {}", user["name"].as_str().unwrap_or_default());
            println!("displayName: {}", user["displayName"].as_str().unwrap_or_default());
        }
        Err(message) => {
            eprintln!("Error: {message}");
            exit(1);
        }
    }
}
