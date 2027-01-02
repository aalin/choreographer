//! Serves a page with which the user controls Choreographer from their phone, through Tailscale.

mod board;
mod chat;
mod daemon;
mod details;
mod devices;
mod drafted;
mod files;
mod graph;
mod guard;
mod handed_over;
mod ideas;
mod images;
mod map;
mod markdown;
mod messages;
mod news;
mod open;
mod output;
mod overview;
mod push;
mod qr;
mod review;
mod server;
mod settled;
pub mod style;
mod tailscale;
mod theme;
mod usage;

use choreographer_client::{Paths, RUN_VARIABLE};
use devices::{Memory, Pairing, Remembered};
use guard::{Guard, Tailscale};
use images::Uploads;
use open::OpenProjects;
use push::Push;
use server::Site;
use std::error::Error;
use std::io::{self, BufRead, ErrorKind, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;
use style::Style;
use tailscale::{Found, News, Serving};
use theme::OwnThemes;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// What the user said on the command line.
#[derive(Default)]
pub struct Options {
    /// On this computer.
    pub port: u16,
    /// Ask Tailscale for what the user has not given, and run `tailscale serve`.
    pub tailscale: bool,
    /// In the address on the phone.
    pub tailscale_port: Option<u16>,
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

/// Removes all devices and their notifications, also from a server that runs now.
pub fn forget_devices(paths: &Paths) -> Result<()> {
    let memory = Memory::new(paths);
    let mut remembered = memory.read()?;
    let count = remembered.count();
    remembered.forget_devices();
    memory.write(&remembered)?;
    push::forget_removed(paths)?;
    println!("Removed {count} {}.", plural(count));
    Ok(())
}

/// Serves the page until the user presses ctrl+c.
pub fn run(paths: &Paths, options: Options) -> Result<()> {
    let port = options.port;
    let memory = Memory::new(paths);
    let program = options.tailscale.then(tailscale::find).transpose()?;
    let found = match &program {
        Some(program) if options.tailscale_user.is_none() || options.tailscale_host.is_none() => {
            Some(tailscale::look_up(program)?)
        }
        _ => None,
    };
    let remembered = remember(&memory, options, found)?;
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
    // Before anything else is shown, because nothing starts if the port is taken.
    let serve = match (program, &tailscale) {
        (Some(program), Some(Tailscale { host, .. })) => {
            let https = https_port(host)?;
            tailscale::check_free(&program, https, port)?;
            Some((program, https, format!("https://{host}")))
        }
        _ => None,
    };
    let server = tiny_http::Server::from_listener(listener, None)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let style = Style::for_stdout();
    let errors = Style::for_stderr();
    introduce(style, port, tailscale.as_ref(), serve.is_some());

    let push = Arc::new(Push::new(paths));
    let site = Arc::new(Site {
        paths: paths.clone(),
        guard: Guard::new(port, tailscale),
        memory,
        pairing: Mutex::new(Pairing::default()),
        open: OpenProjects::new(news::follow(push.clone())),
        themes: Mutex::new(OwnThemes::new(paths.themes())),
        uploads: Uploads::new(paths),
        push,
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

    let (stop, stopped) = std::sync::mpsc::channel::<std::result::Result<(), String>>();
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
    let unserved = stop.clone();
    thread::spawn(move || {
        let end = server::serve(&server, &site);
        stop.send(end.map_err(|error| error.to_string()))
    });
    // Last, when signals no longer end us at once, and it ends with this function in every case.
    let _serving = serve
        .map(|(program, https, address)| {
            // The code is shown once per start, also when Tailscale reports that it is ready again.
            // Shared, because `tell` must be Clone.
            let shown = Arc::new(AtomicBool::new(false));
            let tell = move |news| tell_news(style, news, &address, &shown);
            let on_end = move |reason| drop(unserved.send(Err(reason)));
            Serving::start(&program, https, port, tell, on_end)
        })
        .transpose()?;
    // Connections that are still open end with the process.
    Ok(stopped.recv()??)
}

/// Shows what `tailscale serve` says. Unlike `println!`, it goes on without a terminal. The code
/// for `address` comes once, after the first `News::Ready`, and is written with the rest at once.
fn tell_news(style: Style, news: News, address: &str, shown: &AtomicBool) {
    let text = match news {
        News::Ready => {
            let mut text = "Your phone can connect now.".to_owned();
            if !shown.swap(true, Ordering::SeqCst) {
                let size = qr::terminal_size();
                if let Some(code) = qr::render(address, style, size) {
                    text = format!("{text}\nScan this to open the page on your phone:\n{code}");
                }
            }
            text
        }
        News::Message(text) => format!("{} {text}", style.dim("tailscale:")),
    };
    let _ = writeln!(io::stdout(), "{text}");
}

/// The port in an address on the phone, such as `mac.tail1234.ts.net:8443`.
fn https_port(host: &str) -> Result<u16> {
    let Some((_, port)) = host.split_once(':') else {
        return Ok(tailscale::HTTPS);
    };
    let port = port.parse().ok().filter(|port| *port != 0);
    port.ok_or_else(|| {
        format!("the port in {host} is not valid. Give the right one with --tailscale-port.").into()
    })
}

/// Adds what the user said now, and what Tailscale says, to what is known from earlier.
fn remember(memory: &Memory, options: Options, found: Option<Found>) -> Result<Remembered> {
    let before = memory.read()?;
    let mut now = before.clone();
    if let Some(user) = options.tailscale_user {
        now.tailscale_user = Some(user);
    } else if let Some(found) = &found {
        now.tailscale_user = Some(found.user.clone()?);
    }
    if let Some(host) = options.tailscale_host {
        // Accept it as it is copied from a browser.
        let host = host.strip_prefix("https://").unwrap_or(&host);
        let host = host.trim_end_matches(['/', '.']).to_ascii_lowercase();
        if host.is_empty() || host.contains(['/', ' ']) {
            return Err("--tailscale-host needs a name such as mac.tail1234.ts.net".into());
        }
        now.tailscale_host = Some(host);
    } else if let Some(found) = found {
        let port = match (options.tailscale_port, &before.tailscale_host) {
            (Some(port), _) => port,
            (None, Some(host)) => https_port(host)?,
            (None, None) => tailscale::HTTPS,
        };
        let host = found.host?;
        now.tailscale_host = Some(match port {
            tailscale::HTTPS => host,
            port => format!("{host}:{port}"),
        });
    }
    if now.tailscale_user.is_some() != now.tailscale_host.is_some() {
        return Err("give both --tailscale-user and --tailscale-host, or only --tailscale".into());
    }
    if now != before {
        memory.write(&now)?;
    }
    Ok(now)
}

/// `serves` says whether we run `tailscale serve` ourselves.
fn introduce(style: Style, port: u16, tailscale: Option<&Tailscale>, serves: bool) {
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
            if serves {
                println!(
                    "{}",
                    style.dim("It can connect as soon as Tailscale is ready, which is shown here.")
                );
            } else {
                println!();
                println!("Leave this running in another terminal, so that your phone can connect:");
                println!(
                    "  {}",
                    style.command(&format!("tailscale serve{https} {port}"))
                );
                println!(
                    "Or end this and start {}, which does both.",
                    style.command("`choreographer web --tailscale`")
                );
            }
        }
        None => {
            println!();
            println!("To open it on your phone, install Tailscale on both and start this instead:");
            println!("  {}", style.command("choreographer web --tailscale"));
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
