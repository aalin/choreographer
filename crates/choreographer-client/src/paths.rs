//! Where Choreographer keeps its files.

use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

/// Overrides the directory for all files. Used for tests and for separate installations.
pub const HOME_VARIABLE: &str = "CHOREOGRAPHER_HOME";

/// The size of `sun_path` on macOS, including the closing zero. Linux allows 108.
const SOCKET_PATH_LIMIT: usize = 104;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    home: PathBuf,
    config: PathBuf,
}

impl Paths {
    pub fn from_environment() -> io::Result<Self> {
        if let Some(home) = std::env::var_os(HOME_VARIABLE).filter(|home| !home.is_empty()) {
            return Self::in_directory(PathBuf::from(home));
        }
        let user = std::env::home_dir()
            .ok_or_else(|| io::Error::other("could not find your home directory"))?;
        // Not `~/Library/Application Support`: worktrees live here too, and some build tools
        // cannot handle a space in the path.
        let mut paths = Self::in_directory(user.join(".local/share/choreographer"))?;
        paths.config = user.join(".config/choreographer/config.toml");
        Ok(paths)
    }

    pub fn in_directory(home: PathBuf) -> io::Result<Self> {
        let home = std::path::absolute(home)?;
        let paths = Self {
            config: home.join("config.toml"),
            home,
        };
        let socket = paths.socket();
        if socket.as_os_str().len() >= SOCKET_PATH_LIMIT {
            return Err(io::Error::other(format!(
                "{} is too long for a socket. Set {HOME_VARIABLE} to a shorter directory.",
                socket.display()
            )));
        }
        Ok(paths)
    }

    /// The variable that makes a child process use the same files, if they are not in the
    /// default place.
    pub fn override_variable(&self) -> Option<(&'static str, &Path)> {
        let custom = self.config.starts_with(&self.home);
        custom.then_some((HOME_VARIABLE, self.home.as_path()))
    }

    /// Creates the data directory, readable only by the user.
    pub fn create(&self) -> io::Result<()> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.home)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn config(&self) -> &Path {
        &self.config
    }

    pub fn socket(&self) -> PathBuf {
        self.home.join("daemon.sock")
    }

    pub fn lock(&self) -> PathBuf {
        self.home.join("daemon.lock")
    }

    pub fn log(&self) -> PathBuf {
        self.home.join("daemon.log")
    }

    /// The daemon's copy of its own program, which it starts for agents.
    pub fn program(&self) -> PathBuf {
        self.home.join("program/choreographer")
    }

    pub fn worktrees(&self) -> PathBuf {
        self.home.join("worktrees")
    }

    /// Raw agent output and settings, with one directory per run.
    pub fn runs(&self) -> PathBuf {
        self.home.join("runs")
    }

    /// What the daemon needs to compare the files of a worker, with one directory per run. They
    /// are removed when the run ends.
    pub fn snapshots(&self) -> PathBuf {
        self.home.join("snapshots")
    }

    /// How the user has arranged the panes of the TUI, with one file per project.
    pub fn layouts(&self) -> PathBuf {
        self.home.join("layouts")
    }

    /// Where older versions kept the color theme. It is a setting now.
    pub fn theme(&self) -> PathBuf {
        self.home.join("theme.json")
    }

    /// Which devices may use the web page, and who the user is at Tailscale.
    pub fn web(&self) -> PathBuf {
        self.home.join("web.json")
    }

    /// Which of these devices want notifications, and our key for sending them.
    pub fn push(&self) -> PathBuf {
        self.home.join("push.json")
    }

    /// The color themes that the user has defined, next to the settings.
    pub fn themes(&self) -> PathBuf {
        self.config.with_file_name("themes.toml")
    }

    /// What the user attached to messages and tasks, with one directory per project.
    pub fn images(&self) -> PathBuf {
        self.home.join("images")
    }

    /// What agents opened, with one directory per project. Old ones are removed.
    pub fn seen_images(&self) -> PathBuf {
        self.home.join("seen-images")
    }

    /// Copies of images that are not sent yet, with one directory per client.
    pub fn drafts(&self) -> PathBuf {
        self.home.join("image-drafts")
    }

    pub fn database(&self) -> PathBuf {
        self.home.join("choreographer.db")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_that_is_too_long_for_a_socket_is_refused() {
        assert!(Paths::in_directory("/tmp/short".into()).is_ok());
        let error = Paths::in_directory(format!("/tmp/{}", "x".repeat(100)).into()).unwrap_err();
        assert!(error.to_string().contains(HOME_VARIABLE));
    }
}
