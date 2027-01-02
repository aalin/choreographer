//! The texts of the TUI and the web page, as constants from `texts.json`.

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

#[cfg(test)]
mod entries;
#[cfg(test)]
mod tests;
