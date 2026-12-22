//! The host's side of `rust/ui/bridge.js`: what the interface asks, the reply
//! and what the window then has to do. No Windows types.

use crate::model::{Effect, Model};
use serde_json::{json, Value};

/// The interface's address. Only messages from it are answered.
pub const INTERFACE: &str = "https://ui.orie.invalid/";

pub struct Answer {
    pub reply: String,
    pub effects: Vec<Effect>,
    /// The state changed and the interface needs a patch.
    pub changed: bool,
}

/// `None` for anything that is not a request from the interface itself.
pub fn respond(model: &mut Model, source: &str, message: &str) -> Option<Answer> {
    if !source.starts_with(INTERFACE) {
        return None;
    }
    let message: Value = serde_json::from_str(message).ok()?;
    let id = message.get("id")?.as_u64()?;
    let mut effects = Vec::new();
    let mut changed = false;
    let result = match message.get("type")?.as_str()? {
        "hello" => Ok(model.patch()),
        "overlayNow" => Ok(json!({ "kind": "none" })),
        "command" => {
            let command = &message["command"];
            let result = model.command(command, &mut effects);
            let name = command["do"].as_str().unwrap_or("");
            // These change nothing the interface draws. A patch after
            // layout.slots would make it measure again, for ever.
            changed = result.is_ok()
                && !matches!(
                    name,
                    "layout.slots" | "field.type" | "field.focused" | "data.icon" | "window.hollow"
                );
            result
        }
        _ => return None,
    };
    let reply = match result {
        Ok(value) => json!({ "type": "reply", "id": id, "ok": true, "value": value }),
        Err(error) => json!({ "type": "reply", "id": id, "ok": false, "error": error }),
    };
    Some(Answer {
        reply: reply.to_string(),
        effects,
        changed,
    })
}

/// A state patch as a message to the interface.
pub fn state_message(model: &mut Model) -> String {
    json!({ "type": "state", "value": model.patch() }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const UI: &str = "https://ui.orie.invalid/index.html?root=chrome";

    fn ask(model: &mut Model, message: &str) -> Value {
        serde_json::from_str(&respond(model, UI, message).unwrap().reply).unwrap()
    }

    #[test]
    fn hello_gives_one_empty_tab() {
        let reply = ask(&mut Model::new(), r#"{"id":1,"type":"hello"}"#);
        assert_eq!(reply["id"], 1);
        assert_eq!(reply["value"]["set"]["tabs"][0]["empty"], true);
    }

    #[test]
    fn unknown_command_is_an_error() {
        let reply = ask(
            &mut Model::new(),
            r#"{"id":2,"type":"command","command":{"do":"pin.open"}}"#,
        );
        assert_eq!(reply["error"], "not implemented: pin.open");
    }

    #[test]
    fn web_pages_and_junk_get_nothing() {
        let mut m = Model::new();
        let hello = r#"{"id":1,"type":"hello"}"#;
        assert!(respond(&mut m, "https://example.com/", hello).is_none());
        assert!(respond(&mut m, "https://ui.orie.invalid.example.com/", hello).is_none());
        assert!(respond(&mut m, UI, "junk").is_none());
    }
}
