use super::*;
use crate::devices::Memory;
use crate::{Options, remember};
use choreographer_client::Paths;
use serde_json::{Value, json};

fn status() -> Value {
    json!({
        "BackendState": "Running",
        "Self": { "DNSName": "Mac.tail1234.ts.net.", "UserID": 42 },
        "User": {
            "7": { "LoginName": "other@example.com" },
            "42": { "LoginName": "you@example.com" },
        },
    })
}

fn read(status: &Value) -> std::result::Result<Found, String> {
    read_status(status.to_string().as_bytes())
}

#[test]
fn name_and_login_come_from_this_computer() {
    let found = read(&status()).unwrap();
    assert_eq!(found.host.unwrap(), "mac.tail1234.ts.net");
    assert_eq!(found.user.unwrap(), "you@example.com");

    let mut tagged = status();
    tagged["Self"]["Tags"] = json!(["tag:server"]);
    let found = read(&tagged).unwrap();
    assert!(found.host.is_ok());
    assert!(found.user.unwrap_err().contains("--tailscale-user"));

    let mut nameless = status();
    nameless["Self"]["DNSName"] = json!("");
    let found = read(&nameless).unwrap();
    assert!(found.host.unwrap_err().contains("--tailscale-host"));
}

#[test]
fn a_tailscale_that_is_not_connected_is_an_error() {
    for (state, expected) in [("Stopped", "stopped"), ("NeedsLogin", "not logged in")] {
        let status = json!({ "BackendState": state, "Self": null, "User": null });
        let error = read(&status).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    assert!(
        read_status(b"Hello")
            .unwrap_err()
            .contains("cannot be read")
    );
}

#[test]
fn given_values_win_over_found_and_found_over_remembered_ones() {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::in_directory(home.path().to_owned()).unwrap();
    let memory = Memory::new(&paths);
    let host = |options: Options| {
        let found = read(&status()).unwrap();
        let now = remember(&memory, options, Some(found)).unwrap();
        assert_eq!(memory.read().unwrap(), now);
        (now.tailscale_user.unwrap(), now.tailscale_host.unwrap())
    };
    let port = |tailscale_port| Options {
        tailscale_port,
        ..Options::default()
    };
    let you = |host: &str| ("you@example.com".to_owned(), host.to_owned());

    let given = Options {
        tailscale_user: Some("me@example.com".into()),
        tailscale_host: Some("https://old.tail1234.ts.net:8443/".into()),
        ..Options::default()
    };
    let expected = ("me@example.com".into(), "old.tail1234.ts.net:8443".into());
    assert_eq!(host(given), expected);
    // The computer has another name now, and the port stays.
    assert_eq!(host(port(None)), you("mac.tail1234.ts.net:8443"));
    assert_eq!(host(port(Some(9000))), you("mac.tail1234.ts.net:9000"));
    assert_eq!(host(port(Some(443))), you("mac.tail1234.ts.net"));
    assert_eq!(host(port(None)), you("mac.tail1234.ts.net"));
}

#[test]
fn a_port_that_is_taken_is_refused() {
    let site = |port: u16, target: &str| {
        json!({
            "TCP": { port.to_string(): { "HTTPS": true } },
            "Web": { format!("mac.tail1234.ts.net:{port}"): { "Handlers": { "/": { "Proxy": target } } } },
        })
    };
    let page = "http://127.0.0.1:7433";
    let check = |served: Value| read_served(served.to_string().as_bytes(), 443, 7433);
    assert_eq!(check(Value::Null), Ok(()));
    assert_eq!(check(site(8443, page)), Ok(()));

    let error = check(site(443, "http://127.0.0.1:3000")).unwrap_err();
    assert!(error.contains("--tailscale-port 8443"), "{error}");
    let error = check(site(443, page)).unwrap_err();
    assert!(error.contains("--https=443 off"), "{error}");
    let error = check(json!({ "Foreground": { "1": site(443, page) } })).unwrap_err();
    assert!(error.contains("ctrl+c"), "{error}");
    let other = site(443, "http://127.0.0.1:3000");
    let error = check(json!({ "Foreground": { "1": other } })).unwrap_err();
    assert!(error.contains("--tailscale-port 8443"), "{error}");
}

#[test]
fn another_port_than_443_is_an_argument() {
    assert_eq!(arguments(443, 7433), ["serve", "7433"]);
    assert_eq!(arguments(8443, 7433), ["serve", "--https=8443", "7433"]);
}

/// Starts a script instead of Tailscale. Returns what it says, and why it ended.
fn serve(directory: &Path, script: &str) -> (Serving, Receiver<News>, Receiver<String>) {
    let program = directory.join("tailscale");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o700)).unwrap();
    let ((tell, news), (end, ended)) = (mpsc::channel(), mpsc::channel());
    let tell = move |new| drop(tell.send(new));
    let on_end = move |reason| drop(end.send(reason));
    let serving = Serving::start(&program, 443, 7433, tell, on_end).unwrap();
    (serving, news, ended)
}

#[test]
fn it_ends_with_the_page_together_with_the_program_behind_a_script() {
    let home = tempfile::tempdir().unwrap();
    // Like the command on macOS, this is a script that waits for another program.
    let script = "printf 'Visit:\\n\\n  \\033https://example.com/allow\\n'
echo 'Available within your tailnet:'
echo 'https://mac.tail1234.ts.net/'
sleep 1000";
    let (serving, news, ended) = serve(home.path(), script);
    let said: Vec<_> = news.iter().take(3).collect();
    let message = |text: &str| News::Message(text.into());
    let link = message("https://example.com/allow");
    assert_eq!(said, [message("Visit:"), link, News::Ready]);
    drop(serving);
    // Its outputs are closed, so both have ended.
    ended.recv().unwrap();
    assert_eq!(news.iter().count(), 0, "the address is not repeated");
}

#[test]
fn an_early_end_is_reported() {
    let home = tempfile::tempdir().unwrap();
    let (_serving, news, ended) = serve(home.path(), "echo 'error: no' >&2; exit 1");
    assert!(ended.recv().unwrap().contains("message is above"));
    assert_eq!(news.recv().unwrap(), News::Message("error: no".into()));

    let (_serving, _news, ended) = serve(home.path(), "echo Available within your tailnet:");
    assert!(ended.recv().unwrap().contains("did not say why"));
}
