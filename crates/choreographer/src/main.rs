mod mcp;
mod reading_tools;
mod recommend_tool;
mod waits;

use choreographer_client::{Client, ConnectError, Paths, terminate_daemon};
use choreographer_core::drawn::{Drawing, Options};
use choreographer_core::graph::Progress;
use choreographer_core::project::Project;
use choreographer_core::protocol::{Command, Reply};
use choreographer_daemon::config::GlobalConfig;
use clap::{Parser, Subcommand, ValueEnum};
use std::error::Error;
use std::io::{IsTerminal, Write, stderr, stdin, stdout};
use std::path::PathBuf;
use std::process::ExitCode;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Run coding agents in parallel on the project in the current directory.
#[derive(Parser)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    action: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Give a worker a task
    Add {
        title: String,
        /// What has to be done, in as much detail as the worker needs
        #[arg(default_value = "")]
        description: String,
    },
    /// Show the state of all projects
    Status,
    /// Start no new work in this project, but let current work finish
    Pause,
    /// Allow new work in this project again
    Resume,
    /// Stop all work in this project
    Stop,
    /// Allow the commands in choreographer.toml to run
    Trust,
    /// Continue here with the data of a project that was moved
    Move {
        /// Where the project was before
        from: PathBuf,
    },
    /// Write a first choreographer.toml in this project
    Init,
    /// Bring all merged work into the main branch
    Promote,
    /// Show the plan of this project as Markdown
    Plan,
    /// Print the open tasks of this project as the text of a graph, for D2 or Graphviz
    Graph {
        #[arg(long, value_enum, default_value_t = GraphFormat::D2)]
        format: GraphFormat,
        /// Without boxes for the milestones
        #[arg(long)]
        flat: bool,
        /// Also show the finished tasks
        #[arg(long)]
        all: bool,
    },
    /// Ask the planner to turn a document into a plan
    Import { file: PathBuf },
    /// Let an agent read and change plans over standard input and output (MCP)
    Mcp {
        /// Given by the daemon to the agents that it runs
        #[arg(hide = true, default_value = "user")]
        role: mcp::Role,
    },
    /// Serve a page for your phone, through Tailscale
    Web {
        /// The port on this computer. Your phone does not see it, see --tailscale-port
        #[arg(long, default_value_t = 7433)]
        port: u16,
        /// Let your phone connect: find your login and the name of this computer in Tailscale, and
        /// run `tailscale serve` until this ends
        #[arg(long)]
        tailscale: bool,
        /// The port in the address on your phone, if 443 is taken. Remembered for the next time
        #[arg(
            long,
            value_name = "PORT",
            requires = "tailscale",
            conflicts_with = "tailscale_host",
            value_parser = clap::value_parser!(u16).range(1..)
        )]
        tailscale_port: Option<u16>,
        /// Your login at Tailscale, the only one that gets in, if --tailscale does not find the
        /// right one. Remembered, too
        #[arg(long, value_name = "LOGIN")]
        tailscale_user: Option<String>,
        /// The name of this computer in Tailscale, such as mac.tail1234.ts.net, if --tailscale does
        /// not find the right one. Remembered, too
        #[arg(long, value_name = "NAME")]
        tailscale_host: Option<String>,
        /// Remove all devices that can use the page, and end
        #[arg(long, exclusive = true)]
        forget_devices: bool,
    },
    /// Control the background process
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum GraphFormat {
    /// For `d2`
    D2,
    /// For `dot` of Graphviz
    Dot,
}

#[derive(Subcommand)]
enum DaemonAction {
    /// Stop all work in all projects and end the daemon
    Stop,
    /// Run the daemon in the foreground
    #[command(hide = true)]
    Run,
}

fn main() -> ExitCode {
    // Workers start this program under the names of heavy commands.
    if let Some(code) = choreographer_daemon::turns::command::intercept() {
        return code;
    }
    let cli = Cli::parse();
    // Only `choreographer web` colors its errors.
    let web = matches!(cli.action, Some(Action::Web { .. }));
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let style = if web {
                choreographer_web::style::Style::for_stderr()
            } else {
                choreographer_web::style::Style::plain()
            };
            eprintln!("{} {error}", style.error("choreographer:"));
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    let paths = Paths::from_environment()?;
    let path = || std::env::current_dir();
    match cli.action {
        None => {
            if !stdin().is_terminal() || !stdout().is_terminal() {
                return Err("the TUI needs a terminal. See `choreographer --help`.".into());
            }
            let client = connect(&paths).map_err(|error| {
                // A mistake in this file is the likely reason why the daemon did not start.
                match GlobalConfig::load(paths.config()) {
                    Err(mistake) => mistake.into(),
                    Ok(_) => error,
                }
            })?;
            Ok(choreographer_tui::run(&paths, client, path()?)?)
        }
        Some(Action::Add { title, description }) => {
            let path = path()?;
            command(
                &paths,
                Command::AddTask {
                    path,
                    title,
                    description,
                },
            )
        }
        Some(Action::Init) => {
            let created = choreographer_daemon::init::init(&path()?)?;
            println!("Created {}", created.path.display());
            if created.checks.is_empty() {
                println!("No checks were recognised. Add yours under [checks].");
            } else {
                println!("Checks: {}", created.checks.join(", "));
                println!("Run them once by hand to see that they pass on the current code.");
            }
            println!("Choreographer asks before it runs new commands from this file.");
            Ok(())
        }
        Some(Action::Promote) => {
            println!("{}", choreographer_daemon::promote::promote_all(&path()?)?);
            Ok(())
        }
        Some(Action::Plan) => plan(&paths, path()?),
        Some(Action::Graph { format, flat, all }) => {
            let options = Options {
                is_flat: flat,
                has_finished: all,
            };
            graph(&paths, path()?, format, options)
        }
        Some(Action::Import { file }) => {
            let document = std::fs::read_to_string(&file)
                .map_err(|error| format!("could not read {}: {error}", file.display()))?;
            let text = format!(
                "Propose a plan for this document, {}. Leave out what is already done, and ask me \
                 about anything that is unclear.\n\n{document}",
                file.display()
            );
            let path = path()?;
            command(
                &paths,
                Command::Tell {
                    path,
                    text,
                    images: Vec::new(),
                },
            )?;
            println!("The planner reads it while the project is open in the TUI or the web app.");
            Ok(())
        }
        Some(Action::Mcp { role }) => mcp::serve(&paths, role),
        Some(Action::Status) => status(&paths),
        Some(Action::Pause) => command(&paths, Command::Pause { path: path()? }),
        Some(Action::Resume) => command(&paths, Command::Resume { path: path()? }),
        Some(Action::Stop) => command(&paths, Command::Stop { path: path()? }),
        Some(Action::Trust) => trust(&paths, path()?),
        Some(Action::Move { from }) => {
            let from = std::path::absolute(from)?;
            command(&paths, Command::Move { from, to: path()? })
        }
        Some(Action::Web {
            port,
            tailscale,
            tailscale_port,
            tailscale_user,
            tailscale_host,
            forget_devices,
        }) => {
            choreographer_web::check_caller()?;
            if forget_devices {
                return choreographer_web::forget_devices(&paths);
            }
            // Starts the daemon if necessary. The server itself never does.
            drop(connect(&paths)?);
            let options = choreographer_web::Options {
                port,
                tailscale,
                tailscale_port,
                tailscale_user,
                tailscale_host,
            };
            choreographer_web::run(&paths, options)
        }
        Some(Action::Daemon { action }) => match action {
            DaemonAction::Run => run_daemon(&paths),
            DaemonAction::Stop => stop_daemon(&paths),
        },
    }
}

fn command(paths: &Paths, command: Command) -> Result<()> {
    match connect(paths)?.request(command)? {
        Reply::Error { message } => Err(message.into()),
        _ => Ok(()),
    }
}

fn plan(paths: &Paths, path: PathBuf) -> Result<()> {
    let plan = match connect(paths)?.request(Command::ReadPlan { path })? {
        Reply::Plan(plan) => plan,
        Reply::Error { message } => return Err(message.into()),
        other => return Err(format!("unexpected reply: {other:?}").into()),
    };
    let progress = |id| {
        let state = plan.states.iter().find(|state| state.task == id);
        state.map_or(Progress::Open, |state| state.progress)
    };
    print!("{}", plan.graph.to_markdown(&progress));
    Ok(())
}

fn graph(paths: &Paths, path: PathBuf, format: GraphFormat, options: Options) -> Result<()> {
    let standing = match connect(paths)?.request(Command::ReadStanding { path })? {
        Reply::Standing(standing) => standing,
        Reply::Error { message } => return Err(message.into()),
        other => return Err(format!("unexpected reply: {other:?}").into()),
    };
    let drawing = Drawing::new(standing.known(), options);
    let text = match format {
        GraphFormat::D2 => drawing.d2(),
        GraphFormat::Dot => drawing.dot(),
    };
    print!("{text}");
    Ok(())
}

/// Shows the commands in `choreographer.toml` and asks before allowing them.
fn trust(paths: &Paths, path: PathBuf) -> Result<()> {
    let status = Command::Status {
        path: Some(path.clone()),
    };
    let commands = match connect(paths)?.request(status)? {
        Reply::Projects { mut projects, .. } => projects.remove(0).untrusted,
        Reply::Error { message } => return Err(message.into()),
        other => return Err(format!("unexpected reply: {other:?}").into()),
    };
    if commands.is_empty() {
        println!("Nothing needs your trust.");
        return Ok(());
    }
    commands.iter().for_each(|command| println!("{command}"));
    if !stdin().is_terminal() || !confirm("Allow Choreographer to run these?")? {
        return Err("the commands were not trusted".into());
    }
    command(paths, Command::Trust { path, commands })
}

/// Connects to the daemon. If it does not match this program, offers to restart it. Asks on the
/// standard error, because the output of some commands goes into a file or another program.
fn connect(paths: &Paths) -> Result<Client> {
    match Client::connect_or_start(paths) {
        Err(ConnectError::Incompatible(daemon)) => {
            eprintln!("The running daemon is version {}.", daemon.version);
            eprintln!("It does not match this program. A restart interrupts current work.");
            if !stdin().is_terminal() || !confirm("Restart it?")? {
                return Err(ConnectError::Incompatible(daemon).into());
            }
            terminate_daemon(paths, &daemon)?;
            Ok(Client::connect_or_start(paths)?)
        }
        other => Ok(other?),
    }
}

fn confirm(question: &str) -> Result<bool> {
    eprint!("{question} [y/N] ");
    stderr().flush()?;
    let mut answer = String::new();
    stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim(), "y" | "Y" | "yes"))
}

fn status(paths: &Paths) -> Result<()> {
    let mut client = match Client::connect(paths) {
        Err(ConnectError::NotRunning) => {
            println!("The daemon is not running.");
            return Ok(());
        }
        other => other?,
    };
    match client.request(Command::Status { path: None })? {
        Reply::Projects { projects, .. } if projects.is_empty() => println!("No projects yet."),
        Reply::Projects { projects, .. } => projects.iter().for_each(print_project),
        Reply::Error { message } => return Err(message.into()),
        other => return Err(format!("unexpected reply: {other:?}").into()),
    }
    Ok(())
}

fn print_project(project: &Project) {
    let path = project.path.display();
    let (state, runs, max) = (project.state, project.runs, project.max_workers);
    let usage = &project.usage;
    let mut line = format!("{path}: {state}, {runs} of {max} workers");
    if !usage.total.is_empty() {
        line += &format!(", usage {}", usage.total);
    }
    if !usage.planner.is_empty() {
        line += &format!(" (planner {})", usage.planner);
    }
    println!("{line}");
    if let Some(problem) = &project.problem {
        println!("  {problem}");
    }
    for held in &project.held_by_limits {
        println!("  {}", held.text);
    }
    for mistake in &project.mistakes {
        println!("  {mistake}");
    }
    if !project.untrusted.is_empty() {
        println!("  choreographer.toml has new commands. Run `choreographer trust` there.");
    }
}

fn stop_daemon(paths: &Paths) -> Result<()> {
    match Client::connect(paths) {
        Err(ConnectError::NotRunning) => println!("The daemon is not running."),
        Err(ConnectError::Incompatible(daemon)) => terminate_daemon(paths, &daemon)?,
        other => {
            let mut client = other?;
            client.request(Command::Shutdown)?;
            // The daemon closes the connection when all work has ended.
            while client.next_event().is_ok() {}
        }
    }
    Ok(())
}

fn run_daemon(paths: &Paths) -> Result<()> {
    // Standard error goes to the log file when a client starts the daemon.
    tracing_subscriber::fmt()
        .json()
        .with_writer(std::io::stderr)
        .init();
    Ok(choreographer_daemon::server::run(paths)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn command_line_definition_is_valid() {
        Cli::command().debug_assert();
    }
}
