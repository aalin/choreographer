//! Asks Tailscale for the name of this computer and the login of the user, and lets it pass on the
//! page with `tailscale serve`.
//!
//! The formats are `ipnstate.Status` and `ipn.ServeConfig` in the source of Tailscale.

use crate::Result;
use choreographer_client::start;
use rustix::process::{Pid, Signal, kill_process_group};
use serde::Deserialize;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader, ErrorKind, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

/// Where Tailscale listens unless told otherwise, and what browsers leave out of an address.
pub const HTTPS: u16 = 443;
/// The app for macOS does not always install the command, but is one itself.
#[cfg(target_os = "macos")]
const APP: Option<&str> = Some("/Applications/Tailscale.app/Contents/MacOS/Tailscale");
#[cfg(not(target_os = "macos"))]
const APP: Option<&str> = None;
/// How long an answer may take. Tailscale has it in memory.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long `tailscale serve` may take to end before it is forced to.
const GRACE: Duration = Duration::from_secs(5);
/// The first line that `tailscale serve` prints once the page can be reached.
const AVAILABLE: &str = "Available within your tailnet";

/// The program `tailscale`.
pub fn find() -> Result<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    find_in(&path, APP.map(Path::new)).ok_or_else(|| {
        "Tailscale is not installed. Get it at https://tailscale.com/download, log in, and start \
         this again."
            .into()
    })
}

fn find_in(path: &OsStr, app: Option<&Path>) -> Option<PathBuf> {
    let can_run = |file: &PathBuf| {
        let file = file.metadata();
        file.is_ok_and(|file| file.is_file() && file.permissions().mode() & 0o111 != 0)
    };
    let in_path = std::env::split_paths(path).map(|directory| directory.join("tailscale"));
    in_path.chain(app.map(Path::to_owned)).find(can_run)
}

/// What Tailscale knows about this computer. Each is an error with what to do if it is missing,
/// which only matters if the user has not given it.
#[derive(Debug)]
pub struct Found {
    pub host: std::result::Result<String, String>,
    pub user: std::result::Result<String, String>,
}

pub fn look_up(program: &Path) -> Result<Found> {
    let answer = ask(program, &["status", "--json"], PATIENCE)?;
    Ok(read_status(&answer)?)
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Status {
    backend_state: String,
    #[serde(rename = "Self")]
    this: Option<Node>,
    user: Option<HashMap<String, Profile>>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(rename = "DNSName", default)]
    name: String,
    #[serde(rename = "UserID", default)]
    user: i64,
    #[serde(rename = "Tags")]
    tags: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct Profile {
    #[serde(rename = "LoginName", default)]
    login: String,
}

fn read_status(answer: &[u8]) -> std::result::Result<Found, String> {
    let status: Status = serde_json::from_slice(answer).map_err(|error| {
        format!(
            "the answer of `tailscale status --json` cannot be read: {}. Update Tailscale, or \
             give both --tailscale-user and --tailscale-host.",
            clean(&error.to_string())
        )
    })?;
    match status.backend_state.as_str() {
        "Running" | "Starting" => {}
        "Stopped" => {
            return Err(
                "Tailscale is stopped. Connect it in its app or with `tailscale up`, and \
                        start this again."
                    .into(),
            );
        }
        "NeedsLogin" => {
            return Err(
                "you are not logged in to Tailscale. Log in with its app or with \
                        `tailscale up`, and start this again."
                    .into(),
            );
        }
        "NeedsMachineAuth" => {
            return Err(
                "this computer is not approved in your tailnet yet. Approve it in the \
                        admin console of Tailscale, and start this again."
                    .into(),
            );
        }
        _ => {
            return Err(
                "Tailscale is not running yet. Start it, wait until it is connected, \
                        and start this again."
                    .into(),
            );
        }
    }
    let node = status.this.unwrap_or(Node {
        name: String::new(),
        user: 0,
        tags: None,
    });
    let name = node.name.trim_end_matches('.').to_ascii_lowercase();
    let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '.');
    let host = if !name.is_empty() && name.chars().all(is_name) {
        Ok(name)
    } else {
        Err(
            "Tailscale has no name for this computer. Turn on MagicDNS in the admin console of \
             Tailscale, or give the name with --tailscale-host."
                .into(),
        )
    };
    let users = status.user.unwrap_or_default();
    let login = users.get(&node.user.to_string());
    let login = login.map(|profile| profile.login.clone());
    let login = login.filter(|login| !login.is_empty() && clean(login) == *login);
    let user = if node.tags.is_some_and(|tags| !tags.is_empty()) {
        // Tailscale has an invented user for all of these.
        Err(
            "this computer has a tag in Tailscale instead of a user. Give the login that you use \
             on your phone with --tailscale-user."
                .into(),
        )
    } else {
        login.ok_or_else(|| {
            "Tailscale does not say who is logged in on this computer. Give your login with \
             --tailscale-user."
                .into()
        })
    };
    Ok(Found { host, user })
}

/// Fails if Tailscale already serves something on this port, so that nothing is replaced.
pub fn check_free(program: &Path, https: u16, local: u16) -> Result<()> {
    let answer = ask(program, &["serve", "status", "--json"], PATIENCE)?;
    Ok(read_served(&answer, https, local)?)
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct Served {
    #[serde(rename = "TCP")]
    tcp: Option<HashMap<String, serde_json::Value>>,
    web: Option<HashMap<String, Site>>,
    /// What each `tailscale serve` without `--bg` serves, while it runs.
    foreground: Option<HashMap<String, Served>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Site {
    handlers: Option<HashMap<String, Handler>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Handler {
    proxy: Option<String>,
}

impl Served {
    fn uses(&self, https: u16) -> bool {
        let uses = |tcp: &HashMap<_, _>| tcp.contains_key(&https.to_string());
        self.tcp.as_ref().is_some_and(uses)
    }

    /// Whether this port leads to the page.
    fn is_page(&self, https: u16, local: u16) -> bool {
        let page = ["127.0.0.1", "localhost"].map(|host| format!("http://{host}:{local}"));
        let sites = self.web.iter().flatten();
        let here = sites.filter(|(host, _)| host.ends_with(&format!(":{https}")));
        let handlers = here.flat_map(|(_, site)| site.handlers.iter().flatten());
        let mut targets = handlers.filter_map(|(_, handler)| handler.proxy.as_deref());
        targets.any(|target| page.iter().any(|page| page == target.trim_end_matches('/')))
    }
}

fn read_served(answer: &[u8], https: u16, local: u16) -> std::result::Result<(), String> {
    // It is `null` if there is nothing.
    let served: Option<Served> = serde_json::from_slice(answer).map_err(|error| {
        format!(
            "the answer of `tailscale serve status --json` cannot be read: {}. Update Tailscale, \
             or start this without --tailscale and run `tailscale serve` yourself.",
            clean(&error.to_string())
        )
    })?;
    let served = served.unwrap_or_default();
    let mut running = served.foreground.iter().flatten().map(|(_, served)| served);
    if let Some(running) = running.find(|served| served.uses(https)) {
        if running.is_page(https, local) {
            return Err(format!(
                "`tailscale serve` already runs for this page. End it with ctrl+c in its \
                 terminal, and start this again, which now does the same. If you find no such \
                 terminal, end it with `pkill -f '[Tt]ailscale serve.* {local}$'`."
            ));
        }
    } else if !served.uses(https) {
        return Ok(());
    } else if served.is_page(https, local) {
        return Err(format!(
            "Tailscale already serves this page in the background. End that with `tailscale serve \
             --https={https} off`, and start this again, which now does the same."
        ));
    }
    let other = if https == 8443 { 8444 } else { 8443 };
    Err(format!(
        "Tailscale already serves something else on port {https}, which stays as it is. Choose \
         another port for your phone with --tailscale-port {other}."
    ))
}

/// Runs `tailscale` for a short answer.
fn ask(program: &Path, arguments: &[&str], patience: Duration) -> Result<Vec<u8>> {
    let name = format!("`tailscale {}`", arguments.join(" "));
    let (child, group) = spawn(program, arguments)?;
    let (answered, answer) = mpsc::channel::<io::Result<Output>>();
    thread::spawn(move || answered.send(child.wait_with_output()));
    let output = match answer.recv_timeout(patience) {
        Ok(output) => output?,
        Err(_) => {
            let _ = kill_process_group(group, Signal::KILL);
            return Err(format!(
                "{name} does not answer. Check that Tailscale runs, and start this again."
            )
            .into());
        }
    };
    if output.status.success() {
        return Ok(output.stdout);
    }
    let said = String::from_utf8_lossy(&output.stderr);
    let said = said.lines().map(clean).find(|line| !line.trim().is_empty());
    let said = said.map_or(String::new(), |said| format!(" It says: {}", said.trim()));
    Err(format!("{name} failed. Start Tailscale, and then this again.{said}").into())
}

/// Starts `tailscale` as the leader of a process group. On macOS the command is often a shell script
/// that waits for the real program, so a signal has to reach both. And `ctrl+c` in the terminal only
/// reaches us, so that we alone decide when it ends.
fn spawn(program: &Path, arguments: &[&str]) -> Result<(Child, Pid)> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        // The app for macOS would otherwise open its window in some environments.
        .env("TAILSCALE_BE_CLI", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let child = start::spawn(&mut command)
        .map_err(|error| format!("could not start {}: {error}", program.display()))?;
    let group = Pid::from_child(&child);
    Ok((child, group))
}

/// What `tailscale serve` says while it runs.
#[derive(Debug, PartialEq)]
pub enum News {
    /// The page can be reached from the tailnet now.
    Ready,
    /// A line for the user, such as the link with which they allow HTTPS.
    Message(String),
}

/// A `tailscale serve` that runs. It ends when this is dropped.
///
/// Without `--bg`, Tailscale keeps the setting only as long as the program is connected to it, and
/// so removes it however the program ends.
pub struct Serving {
    group: Pid,
    /// Hears or loses its sender when the program and its script have ended.
    ended: Receiver<()>,
}

impl Serving {
    /// `on_end` gets the reason when the program ends, also after this was dropped.
    pub fn start(
        program: &Path,
        https: u16,
        local: u16,
        tell: impl Fn(News) + Send + Clone + 'static,
        on_end: impl FnOnce(String) + Send + 'static,
    ) -> Result<Self> {
        let arguments = arguments(https, local);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let (mut child, group) = spawn(program, &arguments)?;
        // Whether there was a message since it was ready, which then says why it ended.
        let has_said = Arc::new(AtomicBool::new(false));
        let outputs: [Option<Box<dyn Read + Send>>; 2] = [
            child.stdout.take().map(|output| Box::new(output) as _),
            child.stderr.take().map(|output| Box::new(output) as _),
        ];
        let readers = outputs.into_iter().flatten().map(|output| {
            let (tell, has_said) = (tell.clone(), has_said.clone());
            thread::spawn(move || pass_on(output, &has_said, tell))
        });
        let readers: Vec<_> = readers.collect();
        let (sender, ended) = mpsc::channel();
        thread::spawn(move || {
            // The outputs end only when the program behind a script has ended, too.
            for reader in readers {
                let _ = reader.join();
            }
            let _ = child.wait();
            let _ = sender.send(());
            let why = if has_said.load(Ordering::Relaxed) {
                "Its message is above."
            } else {
                "It did not say why. Check that Tailscale still runs, and start this again."
            };
            on_end(format!("`tailscale serve` has ended. {why}"));
        });
        Ok(Self { group, ended })
    }
}

impl Drop for Serving {
    fn drop(&mut self) {
        for signal in [Signal::TERM, Signal::KILL] {
            // Once it has ended, another process could get its number.
            match self.ended.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {}
                _ => return,
            }
            let _ = kill_process_group(self.group, signal);
            if self.ended.recv_timeout(GRACE) != Err(RecvTimeoutError::Timeout) {
                return;
            }
        }
    }
}

fn arguments(https: u16, local: u16) -> Vec<String> {
    let mut arguments = vec!["serve".to_owned()];
    if https != HTTPS {
        arguments.push(format!("--https={https}"));
    }
    arguments.push(local.to_string());
    arguments
}

/// Reads one of the outputs of `tailscale serve` to its end. What follows after it is ready only
/// repeats the address.
fn pass_on(output: impl Read, has_said: &AtomicBool, tell: impl Fn(News)) {
    let mut output = BufReader::new(output);
    let (mut line, mut is_ready) = (Vec::new(), false);
    loop {
        line.clear();
        match output.read_until(b'\n', &mut line) {
            Ok(0) => return,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return,
            Ok(_) => {}
        }
        let text = clean(&String::from_utf8_lossy(&line));
        let text = text.trim();
        if is_ready || text.is_empty() {
            continue;
        }
        is_ready = text.starts_with(AVAILABLE);
        has_said.store(!is_ready, Ordering::Relaxed);
        tell(if is_ready {
            News::Ready
        } else {
            News::Message(text.to_owned())
        });
    }
}

/// Removes what could control the terminal, or change the direction of the text around it.
pub fn clean(text: &str) -> String {
    let is_unsafe = |c: char| {
        c.is_control()
            || matches!(
                c,
                '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{feff}'
            )
            || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}')
    };
    text.replace(is_unsafe, "")
}

#[cfg(test)]
mod tests;
