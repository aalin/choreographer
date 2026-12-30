//! Serves a page with which the user controls Choreographer from their phone, through Tailscale.

mod daemon;
mod devices;
mod guard;
mod markdown;
mod messages;
mod open;
mod overview;
mod server;
pub mod style;

use choreographer_client::{Paths, RUN_VARIABLE};
use devices::{Memory, Pairing, Remembered};
use guard::{Guard, Tailscale};
use open::OpenProjects;
use server::Site;
use std::error::Error;
use std::io::{self, BufRead, ErrorKind};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use style::Style;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// What the user said on the command line.
pub struct Options {
    pub port: u16,
    pub tailscale_user: Option<String>,
    pub tailscale_host: Option<String>,
}

/// Fails for an agent that Choreographer runs. This only prevents mistakes, because an agent could
/// remove the variable.
pub fn check_caller() -> Result<()> {
    if std::env::var_os(RUN_VARIABLE).is_some() {
        return Err("this is not available to agents that Choreographer runs".into());
    }
    Ok(())
}

/// Removes all devices, also from a server that runs now.
pub fn forget_devices(paths: &Paths) -> Result<()> {
    let memory = Memory::new(paths);
    let mut remembered = memory.read()?;
    let count = remembered.count();
    remembered.forget_devices();
    memory.write(&remembered)?;
    println!("Removed {count} {}.", plural(count));
    Ok(())
}

/// Serves the page until the user presses ctrl+c.
pub fn run(paths: &Paths, options: Options) -> Result<()> {
    let port = options.port;
    let memory = Memory::new(paths);
    let remembered = remember(&memory, options)?;
    let tailscale = match (&remembered.tailscale_user, &remembered.tailscale_host) {
        (Some(user), Some(host)) => Some(Tailscale {
            host: host.clone(),
            user: user.clone(),
        }),
        _ => None,
    };
    // Only this computer can connect. Tailscale passes on what comes from the tailnet.
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|error| {
        if error.kind() == ErrorKind::AddrInUse {
            format!("port {port} is already in use. Choose another one with --port.")
        } else {
            format!("could not listen on port {port}: {error}")
        }
    })?;
    // With `--port 0`, the system chooses.
    let port = listener.local_addr()?.port();
    let server = tiny_http::Server::from_listener(listener, None)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let style = Style::for_stdout();
    let errors = Style::for_stderr();
    introduce(style, port, tailscale.as_ref());

    let site = Arc::new(Site {
        paths: paths.clone(),
        guard: Guard::new(port, tailscale),
        memory,
        pairing: Mutex::new(Pairing::default()),
        open: OpenProjects::default(),
        tell: |text| println!("{text}"),
    });
    if remembered.count() == 0 {
        show_code(style, &site)?;
    } else {
        let count = remembered.count();
        println!("{count} {} can use the page.", plural(count));
        println!(
            "{}",
            style.dim("Press enter for a code to add another one, and ctrl+c to end.")
        );
    }
    let asking = site.clone();
    thread::spawn(move || {
        // Ends without a terminal, and the server goes on.
        for _ in io::stdin().lock().lines().map_while(io::Result::ok) {
            if let Err(error) = show_code(style, &asking) {
                eprintln!("{} {error}", errors.error("choreographer:"));
            }
        }
    });

    let (stop, stopped) = std::sync::mpsc::channel();
    let interrupted = stop.clone();
    let mut signals = signal_hook::iterator::Signals::new([
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
        signal_hook::consts::SIGHUP,
    ])?;
    thread::spawn(move || {
        for _ in signals.forever() {
            let _ = interrupted.send(Ok(()));
        }
    });
    thread::spawn(move || stop.send(server::serve(&server, &site)));
    // Connections that are still open end with the process.
    Ok(stopped.recv()??)
}

/// Adds what the user said now to what is known from earlier.
fn remember(memory: &Memory, options: Options) -> Result<Remembered> {
    let before = memory.read()?;
    let mut now = before.clone();
    if let Some(user) = options.tailscale_user {
        now.tailscale_user = Some(user);
    }
    if let Some(host) = options.tailscale_host {
        // Accept it as it is copied from a browser.
        let host = host.strip_prefix("https://").unwrap_or(&host);
        let host = host.trim_end_matches(['/', '.']).to_ascii_lowercase();
        if host.is_empty() || host.contains(['/', ' ']) {
            return Err("--tailscale-host needs a name such as mac.tail1234.ts.net".into());
        }
        now.tailscale_host = Some(host);
    }
    if now.tailscale_user.is_some() != now.tailscale_host.is_some() {
        return Err("give both --tailscale-user and --tailscale-host".into());
    }
    if now != before {
        memory.write(&now)?;
    }
    Ok(now)
}

fn introduce(style: Style, port: u16, tailscale: Option<&Tailscale>) {
    println!(
        "On this computer: {}",
        style.address(&format!("http://localhost:{port}"))
    );
    match tailscale {
        Some(Tailscale { host, user }) => {
            // Tailscale listens on 443 unless told otherwise.
            let https = host
                .split_once(':')
                .map_or(String::new(), |(_, port)| format!(" --https={port}"));
            println!(
                "On your phone:    {}, for {user} only",
                style.address(&format!("https://{host}"))
            );
            println!();
            println!("Leave this running in another terminal, so that your phone can connect:");
            println!(
                "  {}",
                style.command(&format!("tailscale serve{https} {port}"))
            );
        }
        None => {
            println!();
            println!("To open it on your phone, start this once with your login at Tailscale and");
            println!(
                "the name of this computer there, which {} shows:",
                style.command("`tailscale status --json`")
            );
            println!(
                "  {}",
                style.command(
                    "choreographer web --tailscale-user you@example.com \
                     --tailscale-host mac.tail1234.ts.net"
                )
            );
        }
    }
    println!();
}

fn show_code(style: Style, site: &Site) -> io::Result<()> {
    let code = site.pairing.lock().unwrap().start(Instant::now())?;
    println!(
        "Open the page on your device and enter this code: {}",
        style.code(&code)
    );
    println!(
        "{}",
        style
            .dim("It works once, within 10 minutes. Press enter for a new one, and ctrl+c to end.")
    );
    Ok(())
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "device" } else { "devices" }
}
