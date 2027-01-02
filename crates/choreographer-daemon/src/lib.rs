//! The background daemon: storage, processes, git and agent adapters.

mod adapted;
pub mod agent;
mod approach;
mod architect;
mod changed;
mod commits;
pub mod config;
mod conflicts;
mod context;
mod deciding;
mod decisions;
mod documentation;
mod files;
mod fresh;
mod generated;
mod handed_over;
mod history;
mod idea;
mod images;
pub mod init;
mod instructions;
mod limited;
mod lines;
mod own;
mod pause;
mod peer;
mod permissions;
mod planner;
pub mod process;
pub mod promote;
mod reading;
mod recommended;
pub mod repository;
mod reuse;
mod reviewing;
mod runs;
mod seen;
pub mod server;
mod settings;
mod settled;
mod since;
mod snapshot;
mod so_far;
mod steer;
pub mod store;
mod supervise;
mod text;
mod tokens;
pub mod turns;
mod versions;
pub mod worktree;
mod writing;

/// An error that is shown to the user as it is.
#[derive(Debug)]
pub struct Error(pub String);

pub type Result<T> = std::result::Result<T, Error>;

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Self {
        Error(format!("database error: {error}"))
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Error(error.to_string())
    }
}
