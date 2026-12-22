//! The host's side of `rust/ui/bridge.js`: what the interface asks, and the
//! reply. No Windows types here, so it can be tested anywhere.
//! Not wired into the window yet.

use serde_json::{json, Value};

/// The only origin whose messages are answered.
const INTERFACE: &str = "https://ui.orie.invalid/";

/// The reply to one web message, as JSON. `None` for anything that is not a
/// request from the interface itself.
pub fn respond(source: &str, message: &str) -> Option<String> {
    if !source.starts_with(INTERFACE) {
        return None;
    }
    let message: Value = serde_json::from_str(message).ok()?;
    let id = message.get("id")?.as_u64()?;
    let reply = match message.get("type")?.as_str()? {
        "hello" => json!({ "type": "reply", "id": id, "ok": true, "value": hello() }),
        "overlayNow" => {
            json!({ "type": "reply", "id": id, "ok": true, "value": { "kind": "none" } })
        }
        "command" => {
            let name = message["command"]["do"].as_str().unwrap_or("?");
            json!({ "type": "reply", "id": id, "ok": false, "error": format!("not implemented: {name}") })
        }
        _ => return None,
    };
    Some(reply.to_string())
}

/// The first state of a window: one empty tab. Keys follow `WindowState` in
/// src/shared/state.ts.
fn hello() -> Value {
    json!({
        "rev": 0,
        "set": {
            "windowID": "w1",
            "chrome": "windows",
            "look": "dark",
            "focused": true,
            "maximized": false,
            "fullScreen": false,
            "controlsWidth": 138,
            "space": "s1",
            "spaces": [{ "id": "s1", "name": "Personal", "colour": 0 }],
            "tabs": [{
                "id": "t1", "url": "", "title": "New Tab", "loading": false,
                "audible": false, "muted": false, "asleep": false, "empty": true,
                "canGoBack": false, "canGoForward": false
            }],
            "pins": [],
            "pinFolders": [],
            "groups": [],
            "splits": [],
            "activeID": "t1",
            "sidebar": { "layout": "side", "width": 232, "folded": false, "side": "left", "icons": false },
            "field": { "open": false, "target": "new", "text": "", "suggestions": [], "selected": 0, "refused": 0 },
            "extensions": [],
            "downloads": [],
            "prefs": {}
        }
    })
}

#[cfg(test)]
mod tests {
    use super::respond;
    use serde_json::Value;

    const UI: &str = "https://ui.orie.invalid/index.html?root=chrome";

    fn ask(message: &str) -> Value {
        serde_json::from_str(&respond(UI, message).unwrap()).unwrap()
    }

    #[test]
    fn hello_gives_one_empty_tab() {
        let reply = ask(r#"{"id":1,"type":"hello"}"#);
        assert_eq!(reply["id"], 1);
        assert_eq!(reply["value"]["set"]["tabs"][0]["empty"], true);
    }

    #[test]
    fn unknown_command_is_an_error() {
        let reply = ask(r#"{"id":2,"type":"command","command":{"do":"tab.new"}}"#);
        assert_eq!(reply["ok"], false);
        assert_eq!(reply["error"], "not implemented: tab.new");
    }

    #[test]
    fn web_pages_and_junk_get_nothing() {
        let hello = r#"{"id":1,"type":"hello"}"#;
        assert!(respond("https://example.com/", hello).is_none());
        assert!(respond("https://ui.orie.invalid.example.com/", hello).is_none());
        assert!(respond(UI, "junk").is_none());
    }
}
