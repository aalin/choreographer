//! Answers the requests of the page. Every one of them passes the [`Guard`] first.

use crate::devices::{Attempt, Memory, Pairing};
use crate::guard::{Guard, Origin};
use crate::messages::{FromPage, NoDaemon, Pair, Paired, ToPage};
use choreographer_client::{Client, ConnectError, Paths};
use choreographer_core::protocol::{Command, Reply};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response};

/// How often the projects are read while a page is connected. Without opening a project, there
/// are no events.
const REFRESH: Duration = Duration::from_secs(2);
/// The page takes the connection for lost if it hears nothing for longer, see `live.ts`.
const SIGN_OF_LIFE: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 64 * 1024;
/// Live connections and requests at the same time.
const MAX_REQUESTS: usize = 32;

/// Applies to everything that we send. Nothing comes from other servers, no script can be part of
/// the page itself, and texts cannot become HTML.
const HEADERS: &[(&str, &str)] = &[
    (
        "Content-Security-Policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'; \
         require-trusted-types-for 'script'; trusted-types 'none'",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("Cross-Origin-Resource-Policy", "same-origin"),
    ("Cross-Origin-Opener-Policy", "same-origin"),
    ("Cache-Control", "no-store"),
];

/// The files of the page: path, type and content.
const FILES: &[(&str, &str, &str)] = &[
    (
        "/",
        "text/html; charset=utf-8",
        include_str!("../page/index.html"),
    ),
    (
        "/app.js",
        "text/javascript; charset=utf-8",
        include_str!("../page/dist/app.js"),
    ),
    (
        "/style.css",
        "text/css; charset=utf-8",
        include_str!("../page/style.css"),
    ),
];

pub struct Site {
    pub paths: Paths,
    pub guard: Guard,
    pub memory: Memory,
    pub pairing: Mutex<Pairing>,
    /// Tells the user in the terminal what happened to their code.
    pub tell: fn(&str),
}

/// Answers requests until the server is gone. Each has its own thread.
pub fn serve(server: &tiny_http::Server, site: &Arc<Site>) -> io::Result<()> {
    let running = Arc::new(AtomicUsize::new(0));
    loop {
        let request = server.recv()?;
        if running.fetch_add(1, Ordering::SeqCst) >= MAX_REQUESTS {
            running.fetch_sub(1, Ordering::SeqCst);
            // A phone that has gone away is a normal reason for an error here and below.
            let _ = refuse(request, 503);
            continue;
        }
        let (site, running) = (site.clone(), running.clone());
        thread::spawn(move || {
            let _finished = Finished(running);
            let _ = site.answer(request);
        });
    }
}

struct Finished(Arc<AtomicUsize>);

impl Drop for Finished {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Site {
    fn answer(&self, mut request: Request) -> io::Result<()> {
        let headers: Vec<_> = request
            .headers()
            .iter()
            .map(|header| (header.field.to_string(), header.value.to_string()))
            .collect();
        let is_for_data = *request.method() != Method::Get;
        let origin = Origin {
            headers: &headers,
            is_for_data,
        };
        if !self.guard.admits(&origin) {
            return refuse(request, 403);
        }
        let path = request.url().to_owned();
        if !is_for_data {
            let file = FILES.iter().find(|(name, ..)| *name == path);
            return match file {
                Some((_, kind, content)) => respond(request, 200, kind, content),
                None => refuse(request, 404),
            };
        }
        if *request.method() != Method::Post {
            return refuse(request, 405);
        }
        if path == "/api/pair" {
            let paired = match read::<Pair>(&mut request) {
                Some(Pair { code }) => self.pair(&code)?,
                None => None,
            };
            return match paired {
                Some(paired) => respond_json(request, &paired),
                None => refuse(request, 401),
            };
        }
        let secret = origin.only("authorization");
        let secret = secret.and_then(|value| value.strip_prefix("Bearer "));
        let Some(secret) = secret.filter(|secret| self.is_allowed(secret)) else {
            return refuse(request, 401);
        };
        match path.as_str() {
            "/api/send" => match read::<FromPage>(&mut request) {
                Some(message) => respond_json(request, &self.carry_out(&message)),
                None => refuse(request, 400),
            },
            "/api/live" => self.live(request, secret),
            _ => refuse(request, 404),
        }
    }

    fn is_allowed(&self, secret: &str) -> bool {
        self.memory
            .read()
            .is_ok_and(|remembered| remembered.allows(secret))
    }

    fn pair(&self, code: &str) -> io::Result<Option<Paired>> {
        // The lock is held until the device is stored, so that two never write at the same time.
        let mut pairing = self.pairing.lock().unwrap();
        match pairing.attempt(code, Instant::now()) {
            Attempt::Right => {
                let secret = self.memory.add_device()?;
                (self.tell)("A new device is connected.");
                Ok(Some(Paired { secret }))
            }
            Attempt::Wrong => Ok(None),
            Attempt::TooMany => {
                (self.tell)("The code was wrong too often. Press enter for a new one.");
                Ok(None)
            }
        }
    }

    fn carry_out(&self, message: &FromPage) -> ToPage {
        let command = match message {
            FromPage::ListProjects {} => Command::Status { path: None },
        };
        match self.connect() {
            Ok(mut client) => ask(&mut client, command).unwrap_or_else(|_| not_running()),
            Err(message) => message,
        }
    }

    /// Never starts the daemon, because the user may have stopped it.
    fn connect(&self) -> Result<Client, ToPage> {
        Client::connect(&self.paths).map_err(|error| match error {
            ConnectError::Incompatible(_) => ToPage::NoDaemon {
                reason: NoDaemon::Incompatible,
            },
            ConnectError::NotRunning | ConnectError::Io(_) => not_running(),
        })
    }

    /// Sends what changes until the page is gone or its device was removed.
    fn live(&self, request: Request, secret: &str) -> io::Result<()> {
        let mut page = Stream::start(request)?;
        let mut client = None;
        let mut last = None;
        let mut sent = Instant::now();
        while self.is_allowed(secret) {
            let now = match client.take().map_or_else(|| self.connect(), Ok) {
                Ok(mut connected) => match ask(&mut connected, Command::Status { path: None }) {
                    Ok(answer) => {
                        client = Some(connected);
                        answer
                    }
                    Err(_) => not_running(),
                },
                Err(message) => message,
            };
            if last.as_ref() != Some(&now) {
                page.send(&format!("data: {}\n\n", serde_json::to_string(&now)?))?;
                last = Some(now);
                sent = Instant::now();
            } else if sent.elapsed() >= SIGN_OF_LIFE {
                page.send(":\n\n")?;
                sent = Instant::now();
            }
            // This notices at once when the daemon ends.
            let waited = client.as_mut().map(|client| client.wait(REFRESH));
            match waited {
                Some(Ok(None)) => {}
                Some(Ok(Some(_))) | None => thread::sleep(REFRESH),
                Some(Err(_)) => client = None,
            }
        }
        page.end()
    }
}

fn not_running() -> ToPage {
    ToPage::NoDaemon {
        reason: NoDaemon::NotRunning,
    }
}

fn ask(client: &mut Client, command: Command) -> io::Result<ToPage> {
    Ok(match client.request(command)? {
        Reply::Projects { projects } => ToPage::Projects { projects },
        Reply::Error { message } => ToPage::Failed { message },
        _ => ToPage::Failed {
            message: "The daemon gave an unexpected answer.".into(),
        },
    })
}

/// Reads a small message in JSON.
fn read<T: DeserializeOwned>(request: &mut Request) -> Option<T> {
    // Without a length, the body could go on without end.
    let length = request.body_length()?;
    if length as u64 > MAX_BODY {
        return None;
    }
    serde_json::from_reader(request.as_reader().take(MAX_BODY)).ok()
}

/// Says no without a reason, because the answer may go to somebody else than the user.
fn refuse(request: Request, status: u16) -> io::Result<()> {
    respond(request, status, "text/plain; charset=utf-8", "Refused.\n")
}

fn respond_json(request: Request, content: &impl Serialize) -> io::Result<()> {
    let content = serde_json::to_string(content)?;
    respond(request, 200, "application/json", &content)
}

fn respond(request: Request, status: u16, kind: &str, content: &str) -> io::Result<()> {
    let mut response = Response::from_string(content).with_status_code(status);
    for (name, value) in HEADERS.iter().chain([&("Content-Type", kind)]) {
        let header = Header::from_bytes(*name, *value).expect("our headers are valid");
        response.add_header(header);
    }
    request.respond(response)
}

/// A response that goes on, in the format of server-sent events. `tiny_http` would keep small
/// parts back, so this writes to the connection itself.
struct Stream(Box<dyn Write + Send>);

impl Stream {
    fn start(request: Request) -> io::Result<Self> {
        let mut head = String::from("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n");
        for (name, value) in HEADERS
            .iter()
            .chain([&("Content-Type", "text/event-stream")])
        {
            head += &format!("{name}: {value}\r\n");
        }
        let mut writer = request.into_writer();
        writer.write_all(format!("{head}\r\n").as_bytes())?;
        writer.flush()?;
        Ok(Self(writer))
    }

    fn send(&mut self, text: &str) -> io::Result<()> {
        write!(self.0, "{:x}\r\n{text}\r\n", text.len())?;
        self.0.flush()
    }

    fn end(mut self) -> io::Result<()> {
        self.0.write_all(b"0\r\n\r\n")?;
        self.0.flush()
    }
}

#[cfg(test)]
mod tests;
