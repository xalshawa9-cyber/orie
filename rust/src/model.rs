//! Tabs and the address field: the part of Oriel's `src/main/model` the
//! interface needs to open, switch, close and navigate tabs. No Windows types.

use crate::address::resolve_address;
use serde_json::{json, Value};

pub struct Tab {
    pub id: String,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

impl Tab {
    pub fn empty(&self) -> bool {
        self.url.is_empty()
    }
}

/// Where a page goes, in the interface's CSS pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What the window has to do after a command.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Navigate(String, String),
    Back(String),
    Forward(String),
    Reload(String),
    Stop(String),
    ClosePage(String),
    Minimize,
    ToggleMaximize,
    Close,
    Drag,
    Resize(String),
    FocusInterface,
    FocusPage,
}

pub struct Model {
    pub tabs: Vec<Tab>,
    pub active: String,
    pub slots: Vec<Slot>,
    pub maximized: bool,
    pub dark: bool,
    /// The field opened over a page. The page is put away while it is up.
    field_open: bool,
    /// Bumped to make the field rewrite its words and take the keys.
    field_turn: u64,
    sidebar_width: f64,
    folded: bool,
    next: u64,
    rev: u64,
}

impl Model {
    pub fn new() -> Self {
        let mut model = Model {
            tabs: Vec::new(),
            active: String::new(),
            slots: Vec::new(),
            maximized: false,
            dark: true,
            field_open: false,
            field_turn: 0,
            sidebar_width: 232.0,
            folded: false,
            next: 0,
            rev: 0,
        };
        model.add(String::new(), false, &mut Vec::new());
        model
    }

    pub fn tab(&self, id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tab_mut(&mut self, id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tab(&self.active)
    }

    pub fn field_over_page(&self) -> bool {
        self.field_open
    }

    /// The pages that should be on screen.
    pub fn shown(&self) -> Vec<Slot> {
        if self.field_open {
            return Vec::new();
        }
        self.slots
            .iter()
            .filter(|s| s.id == self.active && self.tab(&s.id).is_some_and(|t| !t.empty()))
            .cloned()
            .collect()
    }

    /// Open a tab. An empty `url` is a blank tab with the field in it.
    pub fn add(&mut self, url: String, background: bool, effects: &mut Vec<Effect>) -> String {
        self.next += 1;
        let id = format!("t{}", self.next);
        self.tabs.push(Tab {
            id: id.clone(),
            title: if url.is_empty() {
                "New Tab".into()
            } else {
                url.clone()
            },
            url: url.clone(),
            loading: !url.is_empty(),
            can_go_back: false,
            can_go_forward: false,
        });
        if !background {
            self.select(&id, effects);
        }
        if !url.is_empty() {
            effects.push(Effect::Navigate(id.clone(), url));
        }
        id
    }

    fn select(&mut self, id: &str, effects: &mut Vec<Effect>) {
        let Some(tab) = self.tab(id) else { return };
        let empty = tab.empty();
        self.active = id.to_owned();
        self.field_open = false;
        self.field_turn += 1;
        effects.push(if empty {
            Effect::FocusInterface
        } else {
            Effect::FocusPage
        });
    }

    fn close(&mut self, id: &str, effects: &mut Vec<Effect>) {
        let Some(at) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        self.tabs.remove(at);
        effects.push(Effect::ClosePage(id.to_owned()));
        if self.tabs.is_empty() {
            self.add(String::new(), false, effects);
        } else if self.active == id {
            let next = self.tabs[at.min(self.tabs.len() - 1)].id.clone();
            self.select(&next, effects);
        }
    }

    fn open_field(&mut self, effects: &mut Vec<Effect>) {
        self.field_open = self.active_tab().is_some_and(|t| !t.empty());
        self.field_turn += 1;
        effects.push(Effect::FocusInterface);
    }

    /// Send the tab in front, or a new one, where `text` says.
    fn go(&mut self, id: Option<&str>, text: &str, new_tab: bool, effects: &mut Vec<Effect>) {
        let Some(url) = resolve_address(text) else {
            return;
        };
        if new_tab {
            self.add(url, false, effects);
            return;
        }
        let id = id.unwrap_or(&self.active).to_owned();
        let Some(tab) = self.tab_mut(&id) else { return };
        tab.url = url.clone();
        tab.title = url.clone();
        tab.loading = true;
        self.field_open = false;
        effects.push(Effect::Navigate(id, url));
        effects.push(Effect::FocusPage);
    }

    /// One command from the interface: its reply, or why not.
    pub fn command(&mut self, c: &Value, effects: &mut Vec<Effect>) -> Result<Value, String> {
        let name = c["do"].as_str().unwrap_or("?");
        let id = c["id"].as_str().map(str::to_owned);
        let target = id.clone().unwrap_or_else(|| self.active.clone());
        let text = c["text"]
            .as_str()
            .or_else(|| c["input"].as_str())
            .unwrap_or("");
        match name {
            "tab.new" => {
                let url = c["url"]
                    .as_str()
                    .and_then(resolve_address)
                    .unwrap_or_default();
                self.add(url, c["background"].as_bool().unwrap_or(false), effects);
            }
            "tab.blank" => {
                self.add(String::new(), false, effects);
            }
            "tab.select" => self.select(&target, effects),
            "tab.close" | "tab.closeFront" => self.close(&target, effects),
            "tab.closeMany" => {
                for id in c["ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    self.close(id, effects);
                }
            }
            "tab.go" => self.go(id.as_deref(), text, false, effects),
            "tab.back" => effects.push(Effect::Back(target)),
            "tab.forward" => effects.push(Effect::Forward(target)),
            "tab.reload" => effects.push(Effect::Reload(target)),
            "tab.stop" => effects.push(Effect::Stop(target)),
            "field.open" | "field.editTab" => self.open_field(effects),
            "field.close" | "field.escape" => {
                if std::mem::take(&mut self.field_open) {
                    effects.push(Effect::FocusPage);
                }
            }
            "field.submit" | "field.shiftSubmit" => {
                self.go(None, text, c["newTab"].as_bool().unwrap_or(false), effects)
            }
            // No suggestions yet: hand the words back with no ending.
            "field.type" => return Ok(json!({ "text": text, "ending": null })),
            "layout.slots" => {
                self.slots = c["slots"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| {
                        Some(Slot {
                            id: s["id"].as_str()?.to_owned(),
                            x: s["rect"]["x"].as_f64()?,
                            y: s["rect"]["y"].as_f64()?,
                            width: s["rect"]["width"].as_f64()?,
                            height: s["rect"]["height"].as_f64()?,
                        })
                    })
                    .collect();
            }
            "sidebar.resize" => {
                if let Some(width) = c["width"].as_f64() {
                    self.sidebar_width = width.clamp(160.0, 420.0);
                }
            }
            "sidebar.toggle" => self.folded = !self.folded,
            "sidebar.fold" => self.folded = c["folded"].as_bool().unwrap_or(self.folded),
            "window.minimize" => effects.push(Effect::Minimize),
            "window.maximize" => effects.push(Effect::ToggleMaximize),
            "window.close" => effects.push(Effect::Close),
            "window.startDrag" => effects.push(Effect::Drag),
            "window.startResize" => {
                effects.push(Effect::Resize(c["edge"].as_str().unwrap_or("").to_owned()))
            }
            "window.focusPage" => effects.push(Effect::FocusPage),
            "field.focused" | "window.hollow" | "data.icon" => {}
            _ => return Err(format!("not implemented: {name}")),
        }
        Ok(Value::Null)
    }

    /// The window as `WindowState` (src/shared/state.ts) has it.
    fn view(&self) -> Value {
        let tabs: Vec<Value> = self
            .tabs
            .iter()
            .map(|t| {
                json!({
                    "id": t.id, "url": t.url, "title": t.title, "loading": t.loading,
                    "audible": false, "muted": false, "asleep": false,
                    // The interface draws the field only on an empty tab.
                    "empty": t.empty() || (self.field_open && t.id == self.active),
                    "canGoBack": t.can_go_back, "canGoForward": t.can_go_forward,
                })
            })
            .collect();
        let url = self.active_tab().map(|t| t.url.as_str()).unwrap_or("");
        json!({
            "windowID": "w1",
            "chrome": "windows",
            "look": if self.dark { "dark" } else { "light" },
            "focused": true,
            "maximized": self.maximized,
            "fullScreen": false,
            "controlsWidth": 138,
            "frame": {
                "kind": "drawn",
                "margin": { "top": 0, "right": 0, "bottom": 0, "left": 0 },
                // "snapped" draws square corners; Windows rounds the window.
                "state": if self.maximized { "maximized" } else { "snapped" },
                "hollow": false, "manual": false, "manualResize": false,
                "grip": { "outside": 0, "inside": 4, "corner": 16 }
            },
            "space": "s1",
            "spaces": [{ "id": "s1", "name": "Personal", "colour": 0 }],
            "tabs": tabs,
            "pins": [], "pinFolders": [], "groups": [], "splits": [],
            "activeID": self.active,
            "sidebar": {
                "layout": "side", "width": self.sidebar_width, "folded": self.folded,
                "side": "left", "icons": false
            },
            "field": {
                "open": self.field_open, "target": "here", "text": url,
                "selectFrom": null, "sync": self.field_turn, "focus": self.field_turn,
                "suggestions": [], "selected": -1, "refused": 0
            },
            "extensions": [], "downloads": [], "prefs": {}
        })
    }

    /// The next patch for the interface. It carries every key.
    pub fn patch(&mut self) -> Value {
        self.rev += 1;
        json!({ "rev": self.rev, "set": self.view() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(m: &mut Model, command: Value) -> Vec<Effect> {
        let mut effects = Vec::new();
        m.command(&command, &mut effects).unwrap();
        effects
    }

    #[test]
    fn submitting_an_address_navigates_the_blank_tab() {
        let mut m = Model::new();
        let e = run(
            &mut m,
            json!({ "do": "field.submit", "text": "example.com" }),
        );
        assert_eq!(
            e[0],
            Effect::Navigate("t1".into(), "https://example.com".into())
        );
        assert!(!m.active_tab().unwrap().empty());
    }

    #[test]
    fn closing_the_last_tab_leaves_a_blank_one() {
        let mut m = Model::new();
        let e = run(&mut m, json!({ "do": "tab.close", "id": "t1" }));
        assert!(e.contains(&Effect::ClosePage("t1".into())));
        assert_eq!((m.tabs.len(), m.active.as_str()), (1, "t2"));
    }

    #[test]
    fn closing_the_front_tab_selects_its_neighbour() {
        let mut m = Model::new();
        run(&mut m, json!({ "do": "tab.new" }));
        run(&mut m, json!({ "do": "tab.new" }));
        run(&mut m, json!({ "do": "tab.select", "id": "t2" }));
        run(&mut m, json!({ "do": "tab.close", "id": "t2" }));
        assert_eq!(m.active, "t3");
    }

    #[test]
    fn the_field_over_a_page_puts_the_page_away() {
        let mut m = Model::new();
        run(
            &mut m,
            json!({ "do": "field.submit", "text": "example.com" }),
        );
        run(
            &mut m,
            json!({ "do": "layout.slots", "slots": [
            { "id": "t1", "rect": { "x": 1, "y": 2, "width": 3, "height": 4 } }] }),
        );
        assert_eq!(m.shown().len(), 1);
        run(&mut m, json!({ "do": "field.open" }));
        assert!(m.shown().is_empty());
        assert_eq!(m.patch()["set"]["tabs"][0]["empty"], true);
        run(&mut m, json!({ "do": "field.close" }));
        assert_eq!(m.shown().len(), 1);
    }

    #[test]
    fn unknown_commands_are_refused() {
        let mut m = Model::new();
        assert!(m
            .command(&json!({ "do": "pin.open" }), &mut Vec::new())
            .is_err());
    }
}
