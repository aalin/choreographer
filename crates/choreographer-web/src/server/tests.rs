use super::*;
use crate::guard::Tailscale;
use choreographer_core::activity::EntryId;
use choreographer_core::assignment::Review;
use choreographer_core::files::{FileContent, FileRead};
use choreographer_core::idea::Idea;
use choreographer_core::project::{Project, ProjectId, ProjectState};
use choreographer_core::protocol::{Event, Opened, PROTOCOL, Reply, ServerMessage, Welcome};
use choreographer_core::theme::ThemeSetting;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use tempfile::TempDir;

const NAME: &str = "mac.tail1234.ts.net";
const USER: &str = "me@example.com";

struct Server {
    site: Arc<Site>,
    port: u16,
    secret: String,
    _home: TempDir,
}

/// Starts a server on a port that the system chooses, with one device.
fn start() -> Server {
    // Not the usual directory, because the path of a socket has to be short.
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::in_directory(home.path().to_owned()).unwrap();
    let (memory, uploads) = (Memory::new(&paths), Uploads::new(&paths));
    let secret = memory.add_device().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let tailscale = Tailscale {
        host: NAME.into(),
        user: USER.into(),
    };
    let themes = OwnThemes::new(paths.themes());
    let push = Arc::new(Push::new(&paths));
    let site = Arc::new(Site {
        paths,
        guard: Guard::new(port, Some(tailscale)),
        memory,
        pairing: Mutex::default(),
        open: OpenProjects::new(crate::news::follow(push.clone())),
        themes: Mutex::new(themes),
        uploads,
        push,
        tell: |_| {},
    });
    let server = tiny_http::Server::from_listener(listener, None).unwrap();
    let serving = site.clone();
    thread::spawn(move || serve(&server, &serving));
    Server {
        site,
        port,
        secret,
        _home: home,
    }
}

impl Server {
    /// Sends a request and returns the status and the rest of the response.
    fn send(&self, first: &str, headers: &[String], body: &str) -> (u16, BufReader<TcpStream>) {
        let mut stream = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        // Only so that a mistake does not wait forever.
        let patience = Some(Duration::from_secs(20));
        stream.set_read_timeout(patience).unwrap();
        let (headers, length) = (headers.join("\r\n"), body.len());
        write!(
            stream,
            "{first} HTTP/1.1\r\n{headers}\r\nConnection: close\r\nContent-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let mut response = BufReader::new(stream);
        let mut line = String::new();
        response.read_line(&mut line).unwrap();
        (line[9..12].parse().unwrap(), response)
    }

    fn through_tailscale(&self) -> Vec<String> {
        vec![
            format!("Host: {NAME}"),
            format!("Origin: https://{NAME}"),
            format!("Tailscale-User-Login: {USER}"),
            "X-Forwarded-For: 100.64.0.1".into(),
            format!("Authorization: Bearer {}", self.secret),
        ]
    }

    fn on_this_computer(&self) -> Vec<String> {
        vec![
            format!("Host: localhost:{}", self.port),
            format!("Origin: http://localhost:{}", self.port),
            format!("Authorization: Bearer {}", self.secret),
        ]
    }
}

/// Replaces the header with this name, or leaves it out.
fn with(headers: &[String], name: &str, value: Option<&str>) -> Vec<String> {
    let others = headers.iter();
    let others = others.filter(|header| !header.starts_with(&format!("{name}:")));
    let value = value.map(|value| format!("{name}: {value}"));
    others.cloned().chain(value).collect()
}

const LIST: &str = r#"{"type":"list_projects"}"#;
const LIVE: &str = r#"{"project":null}"#;

#[test]
fn only_the_user_gets_in() {
    let server = start();
    let remote = server.through_tailscale();
    let local = server.on_this_computer();
    let foreign = format!("http://localhost:{}", server.port + 1);
    let here = format!("localhost:{}", server.port);
    let cases = [
        ("the user on the phone", remote.clone(), 200),
        ("the user on this computer", local.clone(), 200),
        ("no host", with(&remote, "Host", None), 403),
        (
            "a host of somebody else",
            with(&remote, "Host", Some("evil.example")),
            403,
        ),
        (
            "DNS rebinding",
            with(&local, "Host", Some("evil.example")),
            403,
        ),
        ("no origin", with(&remote, "Origin", None), 403),
        (
            "a foreign origin",
            with(&remote, "Origin", Some("https://evil.example")),
            403,
        ),
        (
            "an unknown origin",
            with(&remote, "Origin", Some("null")),
            403,
        ),
        (
            "another program on this computer",
            with(&local, "Origin", Some(&foreign)),
            403,
        ),
        (
            "a tagged device, or Funnel",
            with(&remote, "Tailscale-User-Login", None),
            403,
        ),
        (
            "another user",
            with(&remote, "Tailscale-User-Login", Some("other@example.com")),
            403,
        ),
        (
            "two users",
            [remote.clone(), vec!["tailscale-user-login: x".into()]].concat(),
            403,
        ),
        (
            "Funnel",
            [remote.clone(), vec!["Tailscale-Funnel-Request: ?1".into()]].concat(),
            403,
        ),
        // Somebody in the tailnet who claims to be on this computer.
        (
            "a local host through Tailscale",
            [local.clone(), vec!["X-Forwarded-For: 100.64.0.2".into()]].concat(),
            403,
        ),
        (
            "a local host with the user's name",
            with(&remote, "Host", Some(&here)),
            403,
        ),
        (
            "no secret on the phone",
            with(&remote, "Authorization", None),
            401,
        ),
        (
            "no secret on this computer",
            with(&local, "Authorization", None),
            401,
        ),
        (
            "a wrong secret",
            with(&local, "Authorization", Some("Bearer 00")),
            401,
        ),
    ];
    for (what, headers, expected) in cases {
        for (path, body) in [("/api/send", LIST), ("/api/live", LIVE)] {
            let (status, mut rest) = server.send(&format!("POST {path}"), &headers, body);
            assert_eq!(status, expected, "{what}, {path}");
            if expected != 200 {
                let mut text = String::new();
                while !text.ends_with("\r\n\r\n") {
                    assert_ne!(rest.read_line(&mut text).unwrap(), 0, "{what}");
                }
                rest.read_line(&mut text).unwrap();
                assert!(text.ends_with("\r\n\r\nRefused.\n"), "{what}: {text}");
            }
        }
    }
    // The page itself has no data, but only its user sees it too.
    let link = with(&remote, "Origin", None);
    assert_eq!(server.send("GET /", &link, "").0, 200);
    let other = with(&link, "Tailscale-User-Login", Some("other@example.com"));
    assert_eq!(server.send("GET /", &other, "").0, 403);
    assert_eq!(server.send("GET /api/live", &remote, "").0, 404);
}

#[test]
fn every_file_has_its_type_and_the_same_protection() {
    let server = start();
    let user = with(&server.through_tailscale(), "Origin", None);
    let other = with(&user, "Tailscale-User-Login", Some("other@example.com"));
    for (path, kind, _) in FILES {
        let (status, mut response) = server.send(&format!("GET {path}"), &user, "");
        assert_eq!(status, 200, "{path}");
        let mut head = String::new();
        while !head.ends_with("\r\n\r\n") {
            assert_ne!(response.read_line(&mut head).unwrap(), 0, "{path}");
        }
        for (name, value) in HEADERS.iter().chain([&("Content-Type", *kind)]) {
            assert!(head.contains(&format!("{name}: {value}\r\n")), "{head}");
        }
        assert_eq!(server.send(&format!("GET {path}"), &other, "").0, 403);
    }
}

/// The version in the head of an answer, and the rest of it.
fn version_in(response: BufReader<TcpStream>) -> (String, String) {
    let text = response.lines().map(Result::unwrap).collect::<Vec<_>>();
    let (head, body) = text.split_at(text.iter().position(String::is_empty).unwrap());
    let version = head
        .iter()
        .find_map(|line| line.strip_prefix("Page-Version: "));
    (version.unwrap().into(), body.join("\n"))
}

#[test]
fn the_page_and_every_answer_name_the_same_version() {
    let server = start();
    let user = server.through_tailscale();
    let (version, page) = version_in(server.send("GET /", &user, "").1);
    assert_eq!(version.len(), 64);
    let line = format!(r#"<meta name="version" content="{version}">"#);
    assert!(page.contains(&line), "{page}");
    // Only so can the copy of the page know what it is, see `worker.ts`.
    for file in [r#""/app.js""#, r#""/app.css""#] {
        assert_eq!(page.matches(file).count(), 1, "{file}");
    }
    let (_, worker) = version_in(server.send(&format!("GET {WORKER}"), &user, "").1);
    assert!(worker.ends_with(&format!("// {version}")));

    let unknown = with(&user, "Authorization", None);
    let foreign = with(&user, "Origin", None);
    for (path, headers, body, status) in [
        ("/api/send", &user, LIST, 200),
        ("/api/send", &user, "{}", 400),
        ("/api/notifications", &user, r#"{"type":"read"}"#, 200),
        ("/api/notifications", &unknown, r#"{"type":"read"}"#, 401),
        ("/api/pair", &user, "{}", 401),
        ("/api/live", &unknown, LIVE, 401),
        ("/api/live", &foreign, LIVE, 403),
    ] {
        let (answered, response) = server.send(&format!("POST {path}"), headers, body);
        assert_eq!(
            (answered, version_in(response).0),
            (status, version.clone())
        );
    }
    let (status, live) = server.send("POST /api/live", &user, LIVE);
    let mut lines = live.lines().map(Result::unwrap);
    assert_eq!(status, 200);
    assert!(lines.any(|line| line == format!("Page-Version: {version}")));
}

#[test]
fn the_colors_around_the_page_are_those_of_its_ground() {
    let styles = include_str!("../../page/src/base.css");
    let ground = styles.split("--ground: light-dark(").nth(1).unwrap();
    let (light, dark) = ground.split_once(')').unwrap().0.split_once(", ").unwrap();
    let page = include_str!("../../page/index.html");
    for (scheme, color) in [("light", light), ("dark", dark)] {
        let line = format!(r#"content="{color}" media="(prefers-color-scheme: {scheme})""#);
        assert!(page.contains(&line), "{line}");
    }
    let manifest = include_str!("../../page/manifest.webmanifest");
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    assert_eq!(manifest["background_color"], dark);
    assert_eq!(manifest["theme_color"], dark);
    for icon in manifest["icons"].as_array().unwrap() {
        assert!(FILES.iter().any(|(path, ..)| icon["src"] == *path));
    }
}

#[test]
fn a_code_lets_a_device_in_until_it_is_removed() {
    let server = start();
    let headers = with(&server.on_this_computer(), "Authorization", None);
    let code = server.site.pairing.lock().unwrap().start(Instant::now());
    let body = json!({ "code": code.unwrap() }).to_string();
    let (status, response) = server.send("POST /api/pair", &headers, &body);
    assert_eq!(status, 200);
    let line = response
        .lines()
        .map(Result::unwrap)
        .find(|l| l.starts_with('{'));
    let paired: Paired = serde_json::from_str(&line.unwrap()).unwrap();
    assert_eq!(server.send("POST /api/pair", &headers, &body).0, 401);

    let secret = format!("Bearer {}", paired.secret);
    let headers = with(&headers, "Authorization", Some(&secret));
    assert_eq!(server.send("POST /api/send", &headers, LIST).0, 200);
    let mut remembered = server.site.memory.read().unwrap();
    remembered.forget_devices();
    server.site.memory.write(&remembered).unwrap();
    assert_eq!(server.send("POST /api/send", &headers, LIST).0, 401);
}

/// Plays the daemon for one connection: answers one request, and then ends.
fn play_daemon(listener: &UnixListener) {
    let (stream, _) = listener.accept().unwrap();
    let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
    let answer = |message: String| writeln!(&stream, "{message}").unwrap();
    lines.next().unwrap().unwrap();
    let welcome = Welcome {
        protocol: PROTOCOL,
        version: "test".into(),
        pid: 1,
    };
    answer(serde_json::to_string(&welcome).unwrap());
    let request: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(request["command"], "status");
    let result = Reply::Projects {
        projects: Vec::new(),
        theme: Some(ThemeSetting::One("nord".into())),
    };
    let id = request["id"].as_u64().unwrap();
    let response = ServerMessage::Response { id, result };
    answer(serde_json::to_string(&response).unwrap());
}

#[test]
fn messages_go_to_the_daemon_and_back() {
    let server = start();
    let listener = UnixListener::bind(server.site.paths.socket()).unwrap();
    let headers = server.through_tailscale();
    let daemon = thread::spawn(move || {
        play_daemon(&listener);
        play_daemon(&listener);
        // The end of the listener is the end of the daemon.
    });
    let (_, response) = server.send("POST /api/send", &headers, LIST);
    let mut lines = response.lines().map(Result::unwrap);
    let projects = r#"{"type":"projects","projects":[]}"#;
    assert!(lines.any(|line| line == projects));

    let (_, response) = server.send("POST /api/live", &headers, LIVE);
    let mut events = response.lines().map(Result::unwrap);
    let mut event = || events.find_map(|line| line.strip_prefix("data: ").map(String::from));
    // First, so that nothing is drawn in the wrong colors.
    assert!(event().unwrap().starts_with(r#"{"type":"theme""#));
    assert_eq!(event().unwrap(), projects);
    let waiting = r#"{"type":"waiting","projects":[]}"#;
    assert_eq!(event().unwrap(), waiting);
    daemon.join().unwrap();
    let ended = r#"{"type":"no_daemon","reason":"not_running"}"#;
    assert_eq!(event().unwrap(), ended);
}

/// Plays a daemon with one project, for any number of connections until it ends.
struct Daemon {
    socket: PathBuf,
    shared: Arc<Shared>,
    accepting: thread::JoinHandle<()>,
}

struct Shared {
    state: Mutex<ProjectState>,
    /// All commands except `status` and those that only read a list, as name and path, or the work instead.
    commands: Mutex<Vec<String>>,
    connections: Mutex<Vec<UnixStream>>,
    /// The connections that have the project open.
    open: Mutex<Vec<UnixStream>>,
    /// Of the work 14. Without them, they cannot be read.
    seen: Mutex<Option<Vec<SeenImage>>>,
    is_over: AtomicBool,
}

impl Daemon {
    fn start(server: &Server, state: ProjectState) -> Self {
        let socket = server.site.paths.socket();
        let listener = UnixListener::bind(&socket).unwrap();
        let shared = Arc::new(Shared {
            state: Mutex::new(state),
            commands: Mutex::default(),
            connections: Mutex::default(),
            open: Mutex::default(),
            seen: Mutex::default(),
            is_over: AtomicBool::new(false),
        });
        let accepted = shared.clone();
        let accepting = thread::spawn(move || {
            for stream in listener.incoming().map(Result::unwrap) {
                if accepted.is_over.load(Ordering::SeqCst) {
                    return;
                }
                let kept = stream.try_clone().unwrap();
                accepted.connections.lock().unwrap().push(kept);
                let shared = accepted.clone();
                // An error only means that the other side has gone.
                thread::spawn(move || shared.answer(&stream));
            }
        });
        Self {
            socket: socket.clone(),
            shared,
            accepting,
        }
    }

    /// Ends the daemon and returns the commands that it got.
    fn end(self) -> Vec<String> {
        self.shared.is_over.store(true, Ordering::SeqCst);
        // Only so that it looks at the variable.
        let _ = UnixStream::connect(&self.socket).unwrap();
        self.accepting.join().unwrap();
        std::fs::remove_file(&self.socket).unwrap();
        for stream in self.shared.connections.lock().unwrap().iter() {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
        self.shared.commands.lock().unwrap().clone()
    }
}

impl Shared {
    fn answer(&self, stream: &UnixStream) -> io::Result<()> {
        let mut lines = BufReader::new(stream.try_clone()?).lines();
        lines.next().unwrap()?;
        let welcome = Welcome {
            protocol: PROTOCOL,
            version: "test".into(),
            pid: 1,
        };
        say(stream, &welcome)?;
        for line in lines {
            let request: Value = serde_json::from_str(&line?)?;
            let name = request["command"].as_str().unwrap();
            if !matches!(name, "status" | "list_seen" | "list_settled") {
                let about = match (&request["path"], &request["proposal"]) {
                    _ if name == "hand_over_question" => request["question"].to_string(),
                    (Value::String(path), _) => path.clone(),
                    (_, Value::Null) => format!("work {}", request["assignment"]),
                    (_, proposal) => format!("proposal {proposal}"),
                };
                self.commands
                    .lock()
                    .unwrap()
                    .push(format!("{name} {about}"));
            }
            let result = match name {
                "status" => Reply::Projects {
                    projects: vec![project(*self.state.lock().unwrap())],
                    theme: None,
                },
                "open" => {
                    self.open.lock().unwrap().push(stream.try_clone()?);
                    self.change(ProjectState::Active)?;
                    Reply::Opened(Box::new(opened(ProjectState::Active)))
                }
                "list_seen" if request["of"]["in"] == "work" => {
                    assert_eq!(request["of"]["assignment"], 14);
                    match self.seen.lock().unwrap().clone() {
                        Some(images) => Reply::Seen { images },
                        None => Reply::Error {
                            message: "the images cannot be read".into(),
                        },
                    }
                }
                "list_seen" => Reply::Seen { images: Vec::new() },
                "read_idea" => match request["idea"].as_i64().unwrap() {
                    6 => Reply::Idea(Box::new(whole_idea(6))),
                    7 => Reply::Error {
                        message: "it is damaged".into(),
                    },
                    other => panic!("{other}"),
                },
                "start_idea" => Reply::Idea(Box::new(whole_idea(8))),
                "tell_idea" => {
                    assert_eq!(request["idea"], 6);
                    Reply::Done
                }
                "answer_idea" => {
                    assert_eq!(
                        (&request["idea"], &request["question"]),
                        (&json!(6), &json!(3))
                    );
                    Reply::Done
                }
                "stop_architect" => {
                    assert!(matches!(request["idea"].as_i64(), None | Some(6)));
                    Reply::Done
                }
                "plan_idea" => {
                    assert_eq!(request["draft"][0]["title"], "Second");
                    Reply::Done
                }
                "list_settled" => {
                    let decision = |id: i64| {
                        json!({
                            "id": id, "by": { "who": "connected", "name": "" }, "at": 5,
                            "subject": { "kind": "planner_question", "question": 5 },
                            "parts": [{ "question": "Go on?" }], "reason": "Why not",
                            "answers": [{ "question": 1, "own": "Yes" }], "is_read": false,
                        })
                    };
                    let page = match request["before"].as_i64() {
                        None => json!({ "entries": [decision(9), decision(8)], "unread": 3,
                            "has_more": true }),
                        Some(8) => json!({ "entries": [decision(7)], "unread": 3,
                            "has_more": false }),
                        other => panic!("{other:?}"),
                    };
                    Reply::Settled(serde_json::from_value(page).unwrap())
                }
                "mark_settled_read" => {
                    // The entry 9 came after the one that the user saw last.
                    assert_eq!(request["read"], json!({ "up_to": 8 }));
                    Reply::Done
                }
                "pause" => {
                    self.change(ProjectState::Paused)?;
                    Reply::Done
                }
                "resume" => {
                    let is_open = !self.open.lock().unwrap().is_empty();
                    self.change(if is_open {
                        ProjectState::Active
                    } else {
                        ProjectState::Idle
                    })?;
                    Reply::Done
                }
                "answer" | "answer_planner" | "dismiss_question" => {
                    assert_eq!(request["question"], 5);
                    Reply::Done
                }
                "tell" => match request["text"].as_str().unwrap().trim() {
                    "" => Reply::Error {
                        message: "the message is empty".into(),
                    },
                    _ => Reply::Done,
                },
                "hand_over" if request["revision"] != 2 => Reply::Error {
                    message: "the graph has changed".into(),
                },
                "hand_over" | "hand_over_question" => Reply::Done,
                "accept" => {
                    assert_eq!(request["revision"], 2);
                    Reply::Done
                }
                "approve_approach" | "comment_approach" => {
                    assert_eq!(request["version"], 1);
                    Reply::Done
                }
                "read_review" => Reply::Review(Box::new(Review {
                    assignment: AssignmentId(14),
                    commit: "abc".into(),
                    checks: Vec::new(),
                    diff: String::new(),
                    was_reviewed: false,
                })),
                "activity" => Reply::Activity {
                    assignment: AssignmentId(14),
                    entries: Vec::new(),
                    since: None,
                },
                "approve" | "request_changes" => {
                    assert_eq!(request["commit"], "abc");
                    Reply::Done
                }
                "read_file" => {
                    let path = request["file"].as_str().unwrap().to_owned();
                    let content = match &*path {
                        "web/a.svg" => FileContent::Text {
                            text: "<svg/>".into(),
                        },
                        _ => FileContent::Missing,
                    };
                    Reply::File(Box::new(FileRead {
                        path,
                        commit: Some("abc".into()),
                        size: None,
                        content,
                    }))
                }
                "reject" | "reject_work" | "retry" | "cancel" => Reply::Done,
                other => panic!("{other}"),
            };
            let id = request["id"].as_u64().unwrap();
            say(stream, &ServerMessage::Response { id, result })?;
        }
        Ok(())
    }

    fn change(&self, state: ProjectState) -> io::Result<()> {
        *self.state.lock().unwrap() = state;
        let project = project(state);
        self.publish(Event::ProjectChanged { project })
    }

    fn publish(&self, event: Event) -> io::Result<()> {
        let message = ServerMessage::Event(Box::new(event));
        let open = self.open.lock().unwrap();
        open.iter().try_for_each(|stream| say(stream, &message))
    }
}

fn say(mut stream: &UnixStream, message: &impl Serialize) -> io::Result<()> {
    stream.write_all(format!("{}\n", serde_json::to_string(message)?).as_bytes())
}

fn project(state: ProjectState) -> Project {
    let usage = json!({ "micro_usd": 0, "is_minimum": false });
    serde_json::from_value(json!({
        "id": 3, "path": "/code/shop", "state": state, "clients": 0, "runs": 0, "max_workers": 4,
        "planning": false, "usage": { "total": usage, "planner": usage }, "problem": null,
        "mistakes": [], "untrusted": [],
    }))
    .unwrap()
}

fn opened(state: ProjectState) -> Opened {
    serde_json::from_value(json!({
        "project": project(state), "assignments": [], "history": [],
        "plan": choreographer_core::protocol::Plan::default(), "chat": [], "planner_read": null,
        "questions": [], "planner_activity": null, "planner_now": null, "limits": {},
        "ideas": [idea(6), idea(7)], "settings": {
            "notifications": false, "animations": false, "models": [], "approach_first": "never",
        },
    }))
    .unwrap()
}

fn idea(id: i64) -> Value {
    json!({
        "id": id, "title": "Discount", "state": "open", "was_planned": false, "created_at": 1,
        "changed_at": 5, "open_questions": 0, "is_working": true,
    })
}

fn whole_idea(id: i64) -> Idea {
    serde_json::from_value(json!({
        "summary": idea(id), "questions": [], "decisions": [], "draft": { "edits": [] },
        "messages": [{ "id": 1, "speaker": "user", "text": "A discount", "at": 1 }],
        "agent_text": "I look",
    }))
    .unwrap()
}

impl Server {
    fn ask(&self, kind: &str, project: i64) -> ToPage {
        self.ask_with(&json!({ "type": kind, "project": project }))
    }

    fn ask_with(&self, message: &Value) -> ToPage {
        let body = message.to_string();
        let (status, response) = self.send("POST /api/send", &self.through_tailscale(), &body);
        assert_eq!(status, 200);
        let mut lines = response.lines().map(Result::unwrap);
        serde_json::from_str(&lines.find(|line| line.starts_with('{')).unwrap()).unwrap()
    }

    fn watch(&self) -> Watching {
        self.watch_with(r#"{"project":3}"#)
    }

    fn watch_with(&self, live: &str) -> Watching {
        let (status, response) = self.send("POST /api/live", &self.through_tailscale(), live);
        assert_eq!(status, 200);
        Watching(response)
    }
}

/// A page with a live connection for the project.
struct Watching(BufReader<TcpStream>);

impl Watching {
    /// Everything until this one, which is the last.
    fn until(&mut self, is_last: impl Fn(&ToPage) -> bool) -> Vec<ToPage> {
        let all = std::cell::RefCell::new(Vec::new());
        self.wait_for(|message| {
            all.borrow_mut().push(message.clone());
            is_last(message)
        });
        all.into_inner()
    }

    fn wait_for(&mut self, is_right: impl Fn(&ToPage) -> bool) {
        loop {
            let mut line = String::new();
            assert_ne!(self.0.read_line(&mut line).unwrap(), 0);
            if let Some(message) = line.strip_prefix("data: ")
                && is_right(&serde_json::from_str(message).unwrap())
            {
                return;
            }
        }
    }

    fn wait_for_state(&mut self, state: ProjectState) {
        self.wait_for(
            |message| matches!(message, ToPage::Project { project, .. } if project.state == state),
        );
    }

    fn wait_for_end(&mut self) {
        self.wait_for(|message| *message == daemon::not_running());
    }
}

#[test]
fn a_stopped_project_starts_only_when_the_user_says_so() {
    let server = start();
    let first = Daemon::start(&server, ProjectState::Stopped);
    let ToPage::Project { project, .. } = server.ask("open_project", 3) else {
        panic!("not opened");
    };
    assert_eq!(project.state, ProjectState::Stopped);
    let mut page = server.watch();
    page.wait_for_state(ProjectState::Stopped);
    assert_eq!(first.end(), [""; 0]);
    page.wait_for_end();

    let second = Daemon::start(&server, ProjectState::Stopped);
    page.wait_for_state(ProjectState::Stopped);
    assert_eq!(*second.shared.commands.lock().unwrap(), [""; 0]);
    assert_eq!(server.ask("resume_project", 3), ToPage::Done {});
    page.wait_for_state(ProjectState::Active);
    assert_eq!(second.end(), ["resume /code/shop", "open /code/shop"]);
}

#[test]
fn a_project_stays_open_without_a_page() {
    let server = start();
    let first = Daemon::start(&server, ProjectState::Idle);
    server.ask("open_project", 3);
    let mut page = server.watch();
    page.wait_for_state(ProjectState::Active);
    drop(page);

    server.ask("open_project", 3);
    let (mut page, mut other) = (server.watch(), server.watch());
    assert_eq!(server.ask("pause_project", 3), ToPage::Done {});
    page.wait_for_state(ProjectState::Paused);
    other.wait_for_state(ProjectState::Paused);
    assert_eq!(server.ask("resume_project", 3), ToPage::Done {});
    page.wait_for_state(ProjectState::Active);
    for kind in ["open_project", "pause_project", "resume_project"] {
        assert!(matches!(server.ask(kind, 4), ToPage::Failed { .. }));
    }
    assert!(server.site.open.get(ProjectId(4)).is_none());
    let commands = ["open /code/shop", "pause /code/shop", "resume /code/shop"];
    assert_eq!(first.end(), commands);
    page.wait_for_end();

    let second = Daemon::start(&server, ProjectState::Idle);
    page.wait_for_state(ProjectState::Active);
    assert_eq!(second.end(), ["open /code/shop"]);
}

#[test]
fn a_page_gets_all_parts_and_what_changes() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Idle);
    server.ask("open_project", 3);
    let has_tasks = |count: usize| {
        move |message: &ToPage| {
            matches!(message, ToPage::Tasks { sections }
                if sections.iter().map(|section| section.open.len()).sum::<usize>() == count)
        }
    };
    let mut page = server.watch();
    page.wait_for(|message| {
        matches!(message, ToPage::Project { overview: Some(now), .. } if now.needs.is_empty())
    });
    page.wait_for(has_tasks(0));

    let plan = serde_json::from_value(json!({
        "revision": 2, "proposals": [],
        "graph": { "milestones": [], "tasks": [{
            "id": 1, "milestone": null, "title": "Pay", "description": "", "specification": null,
            "depends_on": [],
        }] },
        "states": [{
            "task": 1, "progress": "open", "readiness": "ready", "assignment": null,
        }],
    }));
    let plan = plan.unwrap();
    daemon.shared.publish(Event::PlanChanged { plan }).unwrap();
    page.wait_for(has_tasks(1));
    // Another page gets it, too.
    server.watch().wait_for(has_tasks(1));

    let has_theme = |expected: bool| move |message: &ToPage| matches!(message, ToPage::Theme { theme } if theme.dark.is_some() == expected);
    server.watch().wait_for(has_theme(false));
    let mut settings = opened(ProjectState::Active).settings;
    settings.theme = Some(ThemeSetting::One("nord".into()));
    let changed = Event::SettingsChanged {
        settings: settings.clone(),
    };
    daemon.shared.publish(changed).unwrap();
    page.wait_for(has_theme(true));

    // The user can write to an architect as soon as there is one.
    let has_architect = |expected: bool| move |message: &ToPage| matches!(message, ToPage::Architect { is_there, .. } if *is_there == expected);
    server.watch().wait_for(has_architect(false));
    settings.has_architect = true;
    let changed = Event::SettingsChanged { settings };
    daemon.shared.publish(changed).unwrap();
    page.wait_for(has_architect(true));
    // That of the project counts before the settings for all.
    let mut project = opened(ProjectState::Active).project;
    project.has_architect = Some(false);
    let changed = Event::ProjectChanged { project };
    daemon.shared.publish(changed).unwrap();
    page.wait_for(has_architect(false));
    daemon.end();
}

#[test]
fn what_a_connected_agent_decided_is_read_and_marked_in_the_open_project_only() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut page = server.watch();
    let has = |count: usize| move |message: &ToPage| matches!(message, ToPage::Decisions { unread, has_any: true, .. } if *unread == count);
    page.wait_for(has(0));
    let changed = Event::SettledChanged { unread: 3 };
    daemon.shared.publish(changed).unwrap();
    page.wait_for(has(3));

    let read = |project: i64, before: Option<i64>| {
        let message = json!({ "type": "read_settled", "project": project, "before": before });
        server.ask_with(&message)
    };
    let ids = |answer: ToPage| match answer {
        ToPage::Settled { entries, has_more } => {
            assert!(entries.iter().all(|one| one.who == "A connected agent"));
            let ids: Vec<_> = entries.iter().map(|one| one.id).collect();
            (ids, has_more)
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(ids(read(3, None)), (vec![9, 8], true));
    assert_eq!(ids(read(3, Some(8))), (vec![7], false));
    assert!(matches!(read(4, None), ToPage::Failed { .. }));
    let mark = |project: i64| {
        server.ask_with(
            &json!({ "type": "mark_settled_read", "project": project, "decision": 8,
            "and_older": true }),
        )
    };
    assert!(matches!(mark(4), ToPage::Failed { .. }));
    assert_eq!(mark(3), ToPage::Done {});
    let commands = daemon.end();
    assert_eq!(
        commands,
        ["open /code/shop", "mark_settled_read /code/shop"]
    );
}

#[test]
fn decisions_are_only_about_what_is_in_the_project() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut page = server.watch();
    page.wait_for(|message| matches!(message, ToPage::Tasks { .. }));
    let assignment = serde_json::from_value(json!({
        "id": 14, "title": "Pay", "state": "needs_input", "outcome": null, "summary": null,
        "problem": null, "question": null, "usage": { "micro_usd": 0, "is_minimum": false },
        "runs": [], "group": [], "progress": { "steps": [], "done": 0, "notes": [] },
    }));
    let assignment = assignment.unwrap();
    let event = Event::AssignmentChanged { assignment };
    daemon.shared.publish(event).unwrap();
    page.wait_for(|message| matches!(message, ToPage::Tasks { sections } if !sections.is_empty()));

    let plan = serde_json::from_value(json!({
        "revision": 2, "states": [], "graph": { "milestones": [], "tasks": [{
            "id": 5, "milestone": null, "title": "Ship", "description": "", "specification": null,
            "depends_on": [],
        }] },
        "proposals": [{
            "id": 8, "author": "planner", "reason": "Pay", "edits": [], "revision": 2,
            "result": { "Err": "It is old" },
        }],
    }));
    let plan = plan.unwrap();
    daemon.shared.publish(Event::PlanChanged { plan }).unwrap();
    page.wait_for(
        |message| matches!(message, ToPage::Proposals { proposals } if !proposals.is_empty()),
    );

    let answer = |project: i64, work: Option<i64>| {
        server.ask_with(&json!({
            "type": "answer_question", "project": project, "work": work, "question": 5,
            "answers": [{ "question": 1, "options": [2], "own": "", "comment": "" }],
        }))
    };
    assert!(matches!(answer(3, Some(15)), ToPage::Failed { .. }));
    assert!(matches!(answer(4, Some(14)), ToPage::Failed { .. }));
    assert_eq!(answer(3, Some(14)), ToPage::Done {});
    assert_eq!(answer(3, None), ToPage::Done {});
    let dismiss = json!({ "type": "dismiss_question", "project": 3, "question": 5 });
    assert_eq!(server.ask_with(&dismiss), ToPage::Done {});
    let decide = |project: i64, proposal: i64, work: i64| {
        let answers = json!([]);
        [
            json!({ "type": "accept_proposal", "project": project, "proposal": proposal,
                "revision": 2 }),
            json!({ "type": "reject_proposal", "project": project, "proposal": proposal,
                "comment": "" }),
            json!({ "type": "approve_approach", "project": project, "work": work, "version": 1,
                "answers": answers }),
            json!({ "type": "comment_approach", "project": project, "work": work, "version": 1,
                "comment": "Simpler", "answers": answers }),
            json!({ "type": "approve_work", "project": project, "work": work, "commit": "abc" }),
            json!({ "type": "request_changes", "project": project, "work": work, "commit": "abc",
                "comment": "Simpler", "placed": [], "earlier": [] }),
            json!({ "type": "reject_work", "project": project, "work": work, "reason": "" }),
        ]
        .map(|message| server.ask_with(&message))
    };
    for refused in decide(3, 9, 15).into_iter().chain(decide(4, 8, 14)) {
        assert!(matches!(refused, ToPage::Failed { .. }));
    }
    assert_eq!(decide(3, 8, 14), [const { ToPage::Done {} }; 7]);
    // Neither another commit nor a line that does not exist reaches the worker.
    for (commit, placed) in [
        ("abd", json!([])),
        ("abc", json!([{ "file": 0, "line": 0, "text": "Why" }])),
    ] {
        let refused = server.ask_with(
            &json!({ "type": "request_changes", "project": 3, "work": 14,
            "commit": commit, "comment": "Simpler", "placed": placed, "earlier": [] }),
        );
        assert!(matches!(refused, ToPage::Failed { .. }));
    }
    let read = |project: i64, work: i64| {
        server.ask_with(&json!({ "type": "read_review", "project": project, "work": work }))
    };
    for refused in [read(3, 15), read(4, 14)] {
        assert!(matches!(refused, ToPage::Failed { .. }));
    }
    let images = || match read(3, 14) {
        ToPage::Review { commit, images, .. } if commit == "abc" => images,
        other => panic!("{other:?}"),
    };
    // The review opens without them, too.
    assert!(images().is_empty());
    let seen = ["new.png", "old.png"].map(|file| SeenImage {
        file: file.into(),
        entry: EntryId { run: 1, number: 1 },
        at: 0,
        after: None,
    });
    *daemon.shared.seen.lock().unwrap() = Some(seen.into());
    assert_eq!(images(), ["new.png", "old.png"]);
    let output = |project: i64, work: i64| {
        server.ask_with(&json!({ "type": "read_output", "project": project, "work": work }))
    };
    let older = |project: i64, work: i64| {
        server.ask_with(&json!({ "type": "read_older_output", "project": project, "work": work, "before": "1 5" }))
    };
    let entry = |project: i64, work: i64| {
        server.ask_with(
            &json!({ "type": "read_entry", "project": project, "work": work, "entry": "1 5" }),
        )
    };
    for (project, work) in [(3, 15), (4, 14)] {
        for refused in [
            output(project, work),
            older(project, work),
            entry(project, work),
        ] {
            assert!(matches!(refused, ToPage::Failed { .. }));
        }
    }
    assert!(matches!(output(3, 14), ToPage::Output { .. }));
    let task = |project: i64, task: i64| {
        server.ask_with(&json!({ "type": "read_task", "project": project, "task": task }))
    };
    for refused in [task(3, 6), task(4, 5)] {
        assert!(matches!(refused, ToPage::Failed { .. }));
    }
    assert!(matches!(task(3, 5), ToPage::Task { details } if details.task.0 == 5));
    let commands = [
        "open /code/shop",
        "answer work 14",
        "answer_planner /code/shop",
        "dismiss_question /code/shop",
        "accept proposal 8",
        "reject proposal 8",
        "approve_approach work 14",
        "comment_approach work 14",
        "approve work 14",
        "read_review work 14",
        "request_changes work 14",
        "reject_work work 14",
        "read_review work 14",
        "read_review work 14",
        "read_review work 14",
        "read_review work 14",
        "activity work 14",
    ];
    assert_eq!(daemon.end(), commands);
}

/// The daemon also cancels running work, so an old page must not reach it.
#[test]
fn only_failed_work_is_tried_again_or_cancelled() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut page = server.watch();
    page.wait_for(|message| matches!(message, ToPage::Failures { .. }));
    let mut become_state = |state: &str, failed: usize| {
        let assignment = serde_json::from_value(json!({
            "id": 14, "title": "Pay", "state": state, "outcome": null, "summary": "No network",
            "problem": null, "question": null, "usage": { "micro_usd": 0, "is_minimum": false },
            "runs": [], "group": [], "progress": { "steps": [], "done": 0, "notes": [] },
        }));
        let assignment = assignment.unwrap();
        let event = Event::AssignmentChanged { assignment };
        daemon.shared.publish(event).unwrap();
        page.wait_for(
            |message| matches!(message, ToPage::Failures { failures } if failures.len() == failed),
        );
    };
    let decide = |project: i64, work: i64| {
        ["retry_work", "cancel_work"]
            .map(|kind| server.ask_with(&json!({ "type": kind, "project": project, "work": work })))
    };
    become_state("failed", 1);
    for refused in decide(3, 15).into_iter().chain(decide(4, 14)) {
        assert!(matches!(refused, ToPage::Failed { .. }));
    }
    assert_eq!(decide(3, 14), [const { ToPage::Done {} }; 2]);
    become_state("running", 0);
    for refused in decide(3, 14) {
        assert!(matches!(refused, ToPage::Failed { .. }));
    }
    let commands = ["open /code/shop", "retry work 14", "cancel work 14"];
    assert_eq!(daemon.end(), commands);
}

#[test]
fn a_text_for_the_planner_reaches_only_its_project() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    let tell = |project: i64, text: &str| {
        server.ask_with(&json!({ "type": "tell_planner", "project": project, "text": text }))
    };
    assert_eq!(tell(3, "Hello"), ToPage::Done {});
    assert!(matches!(tell(4, "Hello"), ToPage::Failed { .. }));
    let refused = ToPage::Failed {
        message: "the message is empty".into(),
    };
    assert_eq!(tell(3, " "), refused);
    // The page names no path, and the daemon finds the project by it.
    assert_eq!(daemon.end(), ["tell /code/shop"; 2]);
}

#[test]
fn an_idea_reaches_only_the_pages_that_show_it() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut project = server.watch();
    project.wait_for(|message| matches!(message, ToPage::Ideas { ideas } if ideas.len() == 2));
    let mut page = server.watch_with(r#"{"project":3,"idea":6}"#);
    page.wait_for(|message| matches!(message, ToPage::Conversation { is_all: true, .. }));

    let shared = &daemon.shared;
    let publish = |event: Value| {
        let event = serde_json::from_value(event).unwrap();
        shared.publish(event).unwrap();
    };
    let says = |id: i64, more: Value| {
        let mut message = json!({ "id": id, "speaker": "mcp", "text": "Hm", "at": 9 });
        let more = more.as_object().unwrap().clone();
        message.as_object_mut().unwrap().extend(more);
        message
    };
    publish(json!({ "event": "idea_text", "idea": 6, "from": 6, "text": " at it" }));
    let grows = page.until(|message| matches!(message, ToPage::Conversation { .. }));
    let [
        ToPage::Conversation {
            messages, writing, ..
        },
    ] = &grows[..]
    else {
        panic!("{grows:?}");
    };
    assert!(messages.is_empty());
    assert_eq!(writing.blocks, crate::markdown::parse("I look at it"));

    // Another idea has messages with the same numbers.
    let other = says(2, json!({ "text": "Not here", "agent": "" }));
    publish(json!({ "event": "idea_message", "idea": 7, "message": other }));
    let message = says(2, json!({ "agent": "Codex", "revision": 2 }));
    publish(json!({ "event": "idea_message", "idea": 6, "message": message }));
    let new = page.until(|message| matches!(message, ToPage::Conversation { .. }));
    let [ToPage::Conversation { messages, .. }] = &new[..] else {
        panic!("{new:?}");
    };
    let [message] = &messages[..] else {
        panic!("{messages:?}");
    };
    let who = "Codex, a connected agent, on draft revision 2";
    assert_eq!((message.id, message.who.as_deref()), (2, Some(who)));

    // The page of the project only hears that there is something new.
    server.ask("pause_project", 3);
    let heard = project.until(
        |message| matches!(message, ToPage::Project { project, .. } if project.state == ProjectState::Paused),
    );
    let heard = serde_json::to_string(&heard).unwrap();
    assert!(!heard.contains("Hm") && !heard.contains("look at it"));
    assert!(heard.contains(r#""answered_at":9"#), "{heard}");

    // One that cannot be read says so, and one of another project does not exist here.
    let mut damaged = server.watch_with(r#"{"project":3,"idea":7}"#);
    let failed = ToPage::Failed {
        message: "it is damaged".into(),
    };
    damaged.wait_for(|message| *message == failed);
    for refused in [r#"{"project":3,"idea":9}"#, r#"{"project":4,"idea":6}"#] {
        let user = server.through_tailscale();
        assert_eq!(server.send("POST /api/live", &user, refused).0, 404);
    }
    let tell = |idea: i64| {
        server.ask_with(&json!({ "type": "tell_idea", "project": 3, "idea": idea, "text": "a" }))
    };
    assert_eq!(tell(6), ToPage::Done {});
    assert!(matches!(tell(9), ToPage::Failed { .. }));
    let started = server.ask_with(&json!({ "type": "start_idea", "project": 3, "text": "a" }));
    assert_eq!(started, ToPage::IdeaStarted { idea: IdeaId(8) });
    let expected = [
        "open",
        "read_idea",
        "pause",
        "read_idea",
        "tell_idea",
        "start_idea",
    ];
    assert_eq!(
        daemon.end(),
        expected.map(|name| format!("{name} /code/shop"))
    );
}

#[test]
fn only_what_was_shown_of_an_idea_is_answered_and_planned() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut project = server.watch();
    project.wait_for(|message| matches!(message, ToPage::Ideas { .. }));
    let mut page = server.watch_with(r#"{"project":3,"idea":6}"#);
    page.wait_for(|message| matches!(message, ToPage::Conversation { .. }));
    let publish = |event: Value| {
        let event = serde_json::from_value(event).unwrap();
        daemon.shared.publish(event).unwrap();
    };

    let question = json!({ "id": 3, "parts": [{ "question": "Who?" }] });
    publish(json!({ "event": "idea_questions_changed", "idea": 6, "questions": [question] }));
    page.wait_for(
        |message| matches!(message, ToPage::IdeaQuestions { questions } if questions.len() == 1),
    );
    let answer = |idea: i64, question: i64| {
        server.ask_with(&json!({
            "type": "answer_idea", "project": 3, "idea": idea, "question": question,
            "answers": [{ "question": 1, "own": "All" }],
        }))
    };
    assert!(matches!(answer(7, 3), ToPage::Failed { .. }));
    assert!(matches!(answer(6, 5), ToPage::Failed { .. }));
    assert_eq!(answer(6, 3), ToPage::Done {});

    let mut drafts = |title: &str| {
        let task = json!({ "edit": "add_task", "key": "a", "title": title, "description": "" });
        let draft = json!({ "edits": [task] });
        publish(json!({ "event": "idea_draft_changed", "idea": 6, "draft": draft }));
        let is_draft = |message: &ToPage| matches!(message, ToPage::IdeaDraft { .. });
        match page.until(is_draft).pop() {
            Some(ToPage::IdeaDraft { draft, .. }) => draft.unwrap().mark,
            other => panic!("{other:?}"),
        }
    };
    let (first, second) = (drafts("First"), drafts("Second"));
    let plan = |draft: &str| {
        server.ask_with(&json!({ "type": "plan_idea", "project": 3, "idea": 6, "draft": draft }))
    };
    assert!(matches!(plan(&first), ToPage::Failed { .. }));
    assert_eq!(plan(&second), ToPage::Done {});

    let commands = daemon.end();
    let sent = commands.iter().filter(|name| !name.starts_with("read"));
    let expected = ["open", "answer_idea", "plan_idea"];
    assert!(sent.eq(&expected.map(|name| format!("{name} /code/shop"))));
}

/// The body of an answer.
fn body_of(mut response: BufReader<TcpStream>) -> String {
    let mut text = String::new();
    response.read_to_string(&mut text).unwrap();
    text.split_once("\r\n\r\n").unwrap().1.to_owned()
}

#[test]
fn images_go_only_to_and_from_the_conversation_of_their_project() {
    const GIF: &str = "GIF89a...";
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    let named = [
        server.through_tailscale(),
        vec!["Image-Project: 3".into(), "Image-Name: a%20b.gif".into()],
    ];
    let user = named.concat();
    let add = |headers: &[String], body: &str| server.send("POST /api/images/add", headers, body);
    let unknown = with(&user, "Authorization", None);
    assert_eq!(add(&unknown, GIF).0, 401);
    assert_eq!(add(&with(&user, "Origin", None), GIF).0, 403);
    // The answer comes before anything of it has been sent.
    let large = 10 * 1024 * 1024 + 1;
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).unwrap();
    let head = format!("{}\r\nContent-Length: {}", user.join("\r\n"), large);
    write!(stream, "POST /api/images/add HTTP/1.1\r\n{head}\r\n\r\n").unwrap();
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line).unwrap();
    assert!(line.contains("413"), "{line}");
    let (status, response) = add(&user, "a text");
    assert_eq!(status, 200);
    assert!(body_of(response).contains("a b.gif is no PNG"));

    let uploaded: Value = serde_json::from_str(&body_of(add(&user, GIF).1)).unwrap();
    assert_eq!(uploaded["name"], "a b.gif");
    let tell = |project: i64| {
        let images = [&uploaded["token"]];
        server.ask_with(
            &json!({ "type": "tell_planner", "project": project, "text": "a", "images": images }),
        )
    };
    assert!(matches!(tell(4), ToPage::Failed { .. }));
    assert_eq!(tell(3), ToPage::Done {});
    // It is used up now.
    assert!(matches!(tell(3), ToPage::Failed { .. }));

    let paths = &server.site.paths;
    let file = choreographer_client::images::directory(paths, ProjectId(3)).join("abc.gif");
    choreographer_client::images::write(&file, GIF.as_bytes()).unwrap();
    let read = |headers: &[String], project: i64, image: i64| {
        let body = json!({ "type": "sent", "project": project, "image": image }).to_string();
        server.send("POST /api/images/read", headers, &body)
    };
    assert_eq!(read(&user, 3, 7).0, 404);
    server.ask("open_project", 3);
    let mut page = server.watch();
    page.wait_for(|message| matches!(message, ToPage::Conversation { .. }));
    let message = json!({
        "id": 1, "speaker": "user", "text": "", "at": 1,
        "images": [{ "id": 7, "name": "a b.gif", "file": "abc.gif" }],
    });
    let message = serde_json::from_value(message).unwrap();
    daemon.shared.publish(Event::Chat { message }).unwrap();
    page.wait_for(
        |message| matches!(message, ToPage::Conversation { messages, .. } if !messages.is_empty()),
    );
    let (status, response) = read(&user, 3, 7);
    assert_eq!((status, body_of(response).as_str()), (200, GIF));
    assert_eq!(read(&user, 3, 8).0, 404);
    assert_eq!(read(&user, 4, 7).0, 404);
    assert_eq!(read(&unknown, 3, 7).0, 401);
    assert_eq!(daemon.end(), ["tell /code/shop", "open /code/shop"]);
}

#[test]
fn an_image_of_the_repository_needs_the_device_and_a_running_project() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    let user = server.through_tailscale();
    let read = |headers: &[String], path: &str| {
        let body = json!({ "project": 3, "path": path }).to_string();
        server.send("POST /api/files/image", headers, &body)
    };
    let (status, mut response) = read(&user, "web/a.svg");
    let mut answer = String::new();
    response.read_to_string(&mut answer).unwrap();
    assert_eq!(status, 200);
    assert!(answer.contains("image/svg+xml") && answer.ends_with("<svg/>"));
    assert_eq!(read(&user, "missing.svg").0, 404);
    assert_eq!(
        read(&with(&user, "Authorization", None), "web/a.svg").0,
        401
    );
    assert_eq!(read(&with(&user, "Origin", None), "web/a.svg").0, 403);
    // A browser that opens the address gets nothing.
    assert_eq!(server.send("GET /api/files/image", &user, "").0, 404);
    daemon.shared.change(ProjectState::Stopped).unwrap();
    assert_eq!(read(&user, "web/a.svg").0, 404);
    daemon.end();
}

#[test]
fn images_that_agents_opened_are_only_read_from_their_open_project() {
    const GIF: &str = "GIF89a...";
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    let paths = &server.site.paths;
    let write = |project: i64, letter: &str| {
        let file = format!("{}.gif", letter.repeat(64));
        let directory = choreographer_client::images::seen_directory(paths, ProjectId(project));
        choreographer_client::images::write(&directory.join(&file), GIF.as_bytes()).unwrap();
        file
    };
    let (own, other) = (write(3, "a"), write(4, "b"));
    let user = server.through_tailscale();
    let read = |headers: &[String], project: i64, file: &str| {
        let body = json!({ "type": "seen", "project": project, "file": file }).to_string();
        server.send("POST /api/images/read", headers, &body)
    };
    assert_eq!(read(&user, 3, &own).0, 404);
    server.ask("open_project", 3);
    let mut page = server.watch();
    page.wait_for(|message| matches!(message, ToPage::Conversation { .. }));
    let (status, response) = read(&user, 3, &own);
    assert_eq!(status, 200);
    let mut answer = String::new();
    { response }.read_to_string(&mut answer).unwrap();
    assert!(answer.contains("Content-Type: image/gif") && answer.ends_with(GIF));

    let unknown = with(&user, "Authorization", None);
    assert_eq!(read(&unknown, 3, &own).0, 401);
    assert_eq!(read(&user, 4, &other).0, 404);
    let elsewhere = format!("../4/{other}");
    // The page says that these are not kept any more.
    for file in [&other, &elsewhere, "../../devices.json", ""] {
        assert_eq!(read(&user, 3, file).0, 410, "{file}");
    }
    let path = choreographer_client::images::seen_directory(paths, ProjectId(3)).join(&own);
    std::fs::remove_file(path).unwrap();
    assert_eq!(read(&user, 3, &own).0, 410);
    assert_eq!(daemon.end(), ["open /code/shop"]);
}

#[test]
fn only_the_question_that_the_user_saw_is_stopped() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut page = server.watch();
    page.wait_for(|message| matches!(message, ToPage::Ideas { .. }));
    let stop = |project: i64, idea: Option<i64>, since: i64| {
        server.ask_with(&json!({
            "type": "stop_architect", "project": project, "idea": idea, "since": since,
        }))
    };
    let ended = ToPage::Failed {
        message: "The architect has ended already, so nothing was stopped".into(),
    };
    // Nobody has asked it.
    assert_eq!(stop(3, None, 70), ended);

    let mut idea = idea(6);
    idea["architect_since"] = json!(80);
    let idea = serde_json::from_value(idea).unwrap();
    let mut project = project(ProjectState::Active);
    project.architect_since = Some(70);
    let publish = |event| daemon.shared.publish(event).unwrap();
    publish(Event::IdeaChanged { idea });
    publish(Event::ProjectChanged { project });
    page.wait_for(|message| {
        matches!(message, ToPage::Conversation { architect_since, .. } if *architect_since == Some(70))
    });
    // A newer question, an idea whose agent asks nothing, and one that is not in the project.
    assert_eq!(stop(3, None, 60), ended);
    assert_eq!(stop(3, Some(6), 70), ended);
    assert_eq!(stop(3, Some(7), 80), ended);
    let foreign = ToPage::Failed {
        message: "This idea is not in the open project.".into(),
    };
    assert_eq!(stop(3, Some(9), 80), foreign);
    assert_eq!(stop(4, Some(6), 80), foreign);
    assert_eq!(stop(3, None, 70), ToPage::Done {});
    assert_eq!(stop(3, Some(6), 80), ToPage::Done {});
    let expected = ["open", "stop_architect", "stop_architect"];
    assert_eq!(
        daemon.end(),
        expected.map(|name| format!("{name} /code/shop"))
    );
}

#[test]
fn only_what_waits_in_the_project_goes_to_the_architect_and_back() {
    let server = start();
    let daemon = Daemon::start(&server, ProjectState::Active);
    server.ask("open_project", 3);
    let mut project = server.watch();
    project.wait_for(|message| matches!(message, ToPage::Ideas { .. }));
    let mut page = server.watch_with(r#"{"project":3,"idea":6}"#);
    page.wait_for(|message| matches!(message, ToPage::Conversation { .. }));
    let publish = |event: Value| {
        let event = serde_json::from_value(event).unwrap();
        daemon.shared.publish(event).unwrap();
    };
    let question = |id: i64, handed_over: Value| json!({ "id": id, "parts": [{ "question": "Who?" }], "handed_over": handed_over });
    let work = json!({
        "id": 14, "title": "Pay", "state": "needs_input", "outcome": null, "summary": null,
        "problem": null, "question": question(5, Value::Null),
        "usage": { "micro_usd": 0, "is_minimum": false }, "runs": [], "group": [],
        "progress": { "steps": [], "done": 0, "notes": [] },
    });
    publish(json!({ "event": "assignment_changed", "assignment": work }));
    let of_planner = [question(4, Value::Null)];
    publish(json!({ "event": "questions_changed", "questions": of_planner }));
    let deciding = json!({ "deciding": { "since": 70 } });
    let of_idea = [question(3, deciding.clone())];
    publish(json!({ "event": "idea_questions_changed", "idea": 6, "questions": of_idea }));
    page.wait_for(
        |message| matches!(message, ToPage::IdeaQuestions { questions } if questions.len() == 1),
    );
    let plan = json!({
        "revision": 2, "states": [], "graph": { "milestones": [], "tasks": [] },
        "proposals": [{
            "id": 8, "author": "planner", "reason": "Pay", "edits": [], "revision": 2,
            "result": { "Err": "It is old" },
        }],
        "handed_over": [{ "proposal": 8, "state": deciding }],
    });
    publish(json!({ "event": "plan_changed", "plan": plan }));
    project.wait_for(
        |message| matches!(message, ToPage::Proposals { proposals } if !proposals.is_empty()),
    );

    let proposal =
        |id: i64, revision: i64| json!({ "type": "proposal", "id": id, "revision": revision });
    let asked = |work: Option<i64>, id: i64| json!({ "type": "question", "work": work, "id": id });
    let of_idea = |idea: i64, id: i64| json!({ "type": "idea_question", "idea": idea, "id": id });
    let hand_over = |project: i64, what: &Value| {
        server.ask_with(&json!({ "type": "hand_over", "project": project, "what": what }))
    };
    let all = [
        proposal(8, 2),
        asked(None, 4),
        asked(Some(14), 5),
        of_idea(6, 3),
    ];
    for what in &all {
        assert_eq!(hand_over(3, what), ToPage::Done {});
        assert!(matches!(hand_over(4, what), ToPage::Failed { .. }));
    }
    for what in [
        proposal(9, 2),
        asked(None, 5),
        asked(Some(15), 5),
        asked(Some(14), 4),
        of_idea(7, 3),
        of_idea(6, 4),
    ] {
        assert!(matches!(hand_over(3, &what), ToPage::Failed { .. }));
    }
    let outdated = ToPage::Failed {
        message: "the graph has changed".into(),
    };
    assert_eq!(hand_over(3, &proposal(8, 1)), outdated);

    let take_back = |project: i64, what: &Value, since: i64| {
        server.ask_with(
            &json!({ "type": "take_back", "project": project, "what": what, "since": since }),
        )
    };
    // It was handed over again meanwhile, it is not with the architect, or is in another project.
    for (project, what, since) in [(3, &all[0], 60), (3, &all[1], 70), (4, &all[0], 70)] {
        assert!(matches!(
            take_back(project, what, since),
            ToPage::Failed { .. }
        ));
    }
    assert_eq!(take_back(3, &all[0], 70), ToPage::Done {});
    assert_eq!(take_back(3, &all[3], 70), ToPage::Done {});

    let commands = daemon.end();
    let sent = commands.iter().filter(|name| !name.starts_with("read"));
    let expected = [
        "open /code/shop",
        "hand_over proposal 8",
        "hand_over_question \"planner-4\"",
        "hand_over_question \"worker-5\"",
        "hand_over_question \"idea-3\"",
        "hand_over proposal 8",
        "stop_architect /code/shop",
        "stop_architect /code/shop",
    ];
    assert!(sent.eq(&expected), "{commands:?}");
}
