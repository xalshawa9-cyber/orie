//! For rendering the interface outside Windows: one request a line in,
//! the messages back as one JSON array a line out.
#![allow(dead_code)]
#[path = "../src/address.rs"]
mod address;
#[path = "../src/bridge.rs"]
mod bridge;
#[path = "../src/model.rs"]
mod model;

fn main() {
    let mut m = model::Model::new();
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let mut out = Vec::new();
        if let Some(answer) = bridge::respond(&mut m, bridge::INTERFACE, &line) {
            out.push(answer.reply);
            if answer.changed {
                out.push(bridge::state_message(&mut m));
            }
        }
        println!("[{}]", out.join(","));
    }
}
