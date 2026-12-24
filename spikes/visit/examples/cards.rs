//! Prints every page of the guide as JSON, to look at them in a browser without
//! running the tests: cargo run -p sneck-visit --example cards macos

use sneck_visit::{cards, plan::System};

fn main() {
    let system = match std::env::args().nth(1).as_deref() {
        Some("macos") => System::Macos,
        Some("windows") => System::Windows,
        _ => {
            eprintln!("name macos or windows");
            std::process::exit(64);
        }
    };
    let cards = serde_json::to_string(&cards::all(system)).expect("cards are plain text");
    println!("{cards}");
}
