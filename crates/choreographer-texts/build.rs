//! Makes constants from `texts.json`, so that a misspelled or missing entry does not compile.

#[path = "src/entries.rs"]
mod entries;

use std::path::Path;

fn main() {
    println!("cargo::rerun-if-changed=texts.json");
    let file = std::fs::read_to_string("texts.json").expect("texts.json can be read");
    let entries = match entries::read(&file) {
        Ok(entries) => entries,
        Err(problem) => {
            println!("cargo::error=texts.json: {problem}");
            return;
        }
    };
    let directory = std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR");
    let made = Path::new(&directory).join("texts.rs");
    std::fs::write(made, entries::rust(&entries)).expect("the constants can be written");
}
