use super::*;
use crate::guard::Tailscale;
use choreographer_core::protocol::{PROTOCOL, ServerMessage, Welcome};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::os::unix::net::UnixListener;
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
    let memory = Memory::new(&paths);
    let secret = memory.add_device().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let tailscale = Tailscale {
        host: NAME.into(),
        user: USER.into(),
    };
    let site = Arc::new(Site {
        paths,
        guard: Guard::new(port, Some(tailscale)),
        memory,
        pairing: Mutex::default(),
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
        for (path, body) in [("/api/send", LIST), ("/api/live", "")] {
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

    let (_, response) = server.send("POST /api/live", &headers, "");
    let mut events = response.lines().map(Result::unwrap);
    let mut event = || events.find_map(|line| line.strip_prefix("data: ").map(String::from));
    assert_eq!(event().unwrap(), projects);
    daemon.join().unwrap();
    let ended = r#"{"type":"no_daemon","reason":"not_running"}"#;
    assert_eq!(event().unwrap(), ended);
}
