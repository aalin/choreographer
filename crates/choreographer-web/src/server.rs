//! Answers the requests of the page. Every one of them passes the [`Guard`] first.

use crate::daemon;
use crate::devices::{Attempt, Memory, Pairing, hash, hex};
use crate::files;
use crate::guard::{Guard, Origin};
use crate::images::{self, Uploads};
use crate::messages::{
    AskNotifications, FromPage, Handed, Live, Pair, Paired, ReadFileImage, ReadImage, Theme, ToPage,
};
use crate::open::{Now, OpenProject, OpenProjects, may_open};
use crate::output;
use crate::push::Push;
use crate::review;
use crate::settled;
use crate::theme::{OwnThemes, Settings};
use crate::usage;
use choreographer_client::images::{Draft, Problem};
use choreographer_client::{Client, Paths};
use choreographer_core::activity::Entry;
use choreographer_core::asked::AskedId;
use choreographer_core::assignment::{AssignmentId, Since};
use choreographer_core::files::FileRead;
use choreographer_core::graph::ProposalId;
use choreographer_core::idea::{DECIDE_REST, IdeaId};
use choreographer_core::image::NewImage;
use choreographer_core::project::ProjectId;
use choreographer_core::protocol::{Command, Reply};
use choreographer_core::question::QuestionId;
use choreographer_core::seen::{SeenImage, SeenIn};
use choreographer_core::settled::{SettledId, SettledRead};
use jiff::Timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response};

/// How often the list of projects is read while a page shows it, because events only come from
/// open projects. Also how often a live connection checks that its device is still allowed.
const REFRESH: Duration = Duration::from_secs(2);
/// The page takes the connection for lost if it hears nothing for longer, see `live.ts`.
const SIGN_OF_LIFE: Duration = Duration::from_secs(10);
/// The time between two updates of the text that the planner writes. The daemon sends it more often.
const TEXT_PAUSE: Duration = Duration::from_millis(250);
/// The page says so before it sends more, see `page/src/placed.ts`. Only an image can be larger.
const MAX_BODY: u64 = 64 * 1024;
/// Live connections and requests at the same time.
const MAX_REQUESTS: usize = 32;

/// Applies to everything that we send. Nothing comes from other servers, no script can be part of
/// the page itself, and texts cannot become HTML. The one policy for trusted types only accepts the
/// address of the worker, see `page/src/worker.ts`. An image can also be a `blob:`, which only our
/// script makes, from bytes that it has: an address cannot carry the secret of the device.
const HEADERS: &[(&str, &str)] = &[
    (
        "Content-Security-Policy",
        "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; \
         img-src 'self' blob:; font-src 'self'; manifest-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'; \
         require-trusted-types-for 'script'; trusted-types worker",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("Cross-Origin-Resource-Policy", "same-origin"),
    ("Cross-Origin-Opener-Policy", "same-origin"),
    ("Cache-Control", "no-store"),
];

const HTML: &str = "text/html; charset=utf-8";
const SCRIPT: &str = "text/javascript; charset=utf-8";
const STYLE: &str = "text/css; charset=utf-8";
const MANIFEST: &str = "application/manifest+json";
const PNG: &str = "image/png";
const FONT: &str = "font/woff2";

/// Shows a copy of the page if we cannot be reached, see `page/worker/worker.ts`.
const WORKER: &str = "/worker.js";

/// Names the version of the page in each answer, so that an open page of another version loads itself
/// again, see `page/src/latest.ts`.
const VERSION_HEADER: &str = "Page-Version";
/// The place for it in the page itself.
const NO_VERSION: &str = r#"<meta name="version" content="">"#;

/// The files of the page: path, type and content.
const FILES: &[(&str, &str, &[u8])] = &[
    ("/", HTML, include_bytes!("../page/index.html")),
    ("/app.js", SCRIPT, include_bytes!("../page/dist/app.js")),
    ("/app.css", STYLE, include_bytes!("../page/dist/app.css")),
    (WORKER, SCRIPT, include_bytes!("../page/dist/worker.js")),
    (
        "/manifest.webmanifest",
        MANIFEST,
        include_bytes!("../page/manifest.webmanifest"),
    ),
    (
        "/favicon-16.png",
        PNG,
        include_bytes!("../page/icons/favicon-16.png"),
    ),
    (
        "/favicon-32.png",
        PNG,
        include_bytes!("../page/icons/favicon-32.png"),
    ),
    (
        "/icon-192.png",
        PNG,
        include_bytes!("../page/icons/icon-192.png"),
    ),
    (
        "/icon-512.png",
        PNG,
        include_bytes!("../page/icons/icon-512.png"),
    ),
    (
        "/maskable-512.png",
        PNG,
        include_bytes!("../page/icons/maskable-512.png"),
    ),
    (
        "/monochrome-512.png",
        PNG,
        include_bytes!("../page/icons/monochrome-512.png"),
    ),
    (
        "/apple-touch-icon.png",
        PNG,
        include_bytes!("../page/icons/apple-touch-icon.png"),
    ),
    (
        "/inter-latin.woff2",
        FONT,
        include_bytes!("../page/fonts/inter-latin.woff2"),
    ),
    (
        "/inter-latin-ext.woff2",
        FONT,
        include_bytes!("../page/fonts/inter-latin-ext.woff2"),
    ),
    (
        "/jetbrains-mono-latin.woff2",
        FONT,
        include_bytes!("../page/fonts/jetbrains-mono-latin.woff2"),
    ),
    (
        "/jetbrains-mono-latin-ext.woff2",
        FONT,
        include_bytes!("../page/fonts/jetbrains-mono-latin-ext.woff2"),
    ),
];

/// A hash of all files.
static VERSION: LazyLock<String> = LazyLock::new(|| {
    let mut hash = Sha256::new();
    for (.., content) in FILES {
        hash.update(content);
    }
    hex(&hash.finalize())
});

/// The worker with a line that changes with the files. The browser compares it when the page is
/// opened, and only a different one copies the files again.
fn worker(content: &[u8]) -> Vec<u8> {
    [content, format!("// {}\n", *VERSION).as_bytes()].concat()
}

/// The page with its version.
fn page(content: &[u8]) -> Vec<u8> {
    let line = format!(r#"<meta name="version" content="{}">"#, *VERSION);
    String::from_utf8_lossy(content)
        .replace(NO_VERSION, &line)
        .into_bytes()
}

pub struct Site {
    pub paths: Paths,
    pub guard: Guard,
    pub memory: Memory,
    pub pairing: Mutex<Pairing>,
    pub open: OpenProjects,
    /// The color themes that the user has defined.
    pub themes: Mutex<OwnThemes>,
    pub uploads: Uploads,
    pub push: Arc<Push>,
    /// Tells the user in the terminal what happens because of the page.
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
                Some((WORKER, kind, content)) => respond(request, 200, kind, worker(content)),
                Some(("/", kind, content)) => respond(request, 200, kind, page(content)),
                Some((_, kind, content)) => respond(request, 200, kind, *content),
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
        self.uploads.forget_old(Instant::now());
        match path.as_str() {
            "/api/images/add" => {
                let project = origin.only("image-project").and_then(|id| id.parse().ok());
                let name = origin.only("image-name").map(images::decode_name);
                let (Some(project), Some(name)) = (project, name) else {
                    return refuse(request, 400);
                };
                self.add_image(request, ProjectId(project), &name)
            }
            "/api/images/read" => match read::<ReadImage>(&mut request) {
                Some(wanted) => match self.image(&wanted) {
                    Ok((kind, content)) => respond(request, 200, kind, content),
                    Err(status) => refuse(request, status),
                },
                None => refuse(request, 400),
            },
            "/api/files/image" => match read::<ReadFileImage>(&mut request) {
                Some(wanted) => match self.file_image(&wanted) {
                    Some((kind, content)) => respond(request, 200, kind, content),
                    None => refuse(request, 404),
                },
                None => refuse(request, 400),
            },
            "/api/send" => match read::<FromPage>(&mut request) {
                Some(message) => respond_json(request, &self.carry_out(&message)),
                None => refuse(request, 400),
            },
            "/api/notifications" => match read::<AskNotifications>(&mut request) {
                Some(asked) => respond_json(request, &self.notifications(&hash(secret), &asked)),
                None => refuse(request, 400),
            },
            "/api/live" => match read::<Live>(&mut request) {
                Some(Live {
                    project: None,
                    idea: None,
                }) => self.live_list(request, secret),
                Some(Live {
                    project: Some(id),
                    idea,
                }) => match (self.open.get(id), idea) {
                    (Some(project), None) => self.live_project(request, secret, &project),
                    (Some(project), Some(idea)) if project.has_idea(idea) => {
                        self.live_idea(request, secret, &project, idea)
                    }
                    _ => refuse(request, 404),
                },
                _ => refuse(request, 400),
            },
            _ => refuse(request, 404),
        }
    }

    fn add_image(&self, mut request: Request, project: ProjectId, name: &str) -> io::Result<()> {
        // Without a length, the body could go on without end.
        let Some(length) = request.body_length() else {
            return refuse(request, 411);
        };
        if images::is_too_large(length) {
            return refuse(request, 413);
        }
        let bytes = images::read_body(request.as_reader(), length)?;
        let answer = self.uploads.add(project, name, bytes, Instant::now());
        respond_json(request, &answer)
    }

    /// The type and the content of an image of an open project, or the status that refuses it. 410
    /// says that an image which an agent opened is not kept any more.
    fn image(&self, wanted: &ReadImage) -> Result<(&'static str, Vec<u8>), u16> {
        let (ReadImage::Sent { project, .. } | ReadImage::Seen { project, .. }) = *wanted;
        let open = self.open.get(project).ok_or(404_u16)?;
        let content = match wanted {
            ReadImage::Sent { image, .. } => {
                let file = open.image(*image).ok_or(404_u16)?;
                images::stored(&self.paths, project, &file)
            }
            ReadImage::Seen { .. } if !open.is_open() => return Err(404),
            ReadImage::Seen { file, .. } => images::seen(&self.paths, project, file),
        };
        content.map_err(|problem| match problem {
            Problem::Gone => 410,
            _ => 404,
        })
    }

    /// The type and the content of an image on the integration branch.
    fn file_image(&self, wanted: &ReadFileImage) -> Option<(&'static str, Vec<u8>)> {
        let mut client = daemon::connect(&self.paths).ok()?;
        let path = with_files(&mut client, wanted.project).ok()?;
        let file = read_file(&mut client, path, wanted.path.clone()).ok()?;
        files::image(file)
    }

    /// Apart from [`Self::carry_out`], because this is about the device and needs no daemon.
    fn notifications(&self, device: &str, asked: &AskNotifications) -> ToPage {
        let done = match asked {
            AskNotifications::Read {} => Ok(()),
            AskNotifications::TurnOn { subscription } => self.push.turn_on(device, subscription),
            AskNotifications::TurnOff {} => self.push.turn_off(device),
            AskNotifications::Test {} => {
                self.push.test(device);
                Ok(())
            }
            AskNotifications::TestLater {} => {
                self.push.test_later(device);
                Ok(())
            }
        };
        match done.and_then(|()| self.push.state(device)) {
            Ok(state) => ToPage::Notifications { state },
            Err(error) => ToPage::Failed {
                message: error.to_string(),
            },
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
        self.try_to(message).unwrap_or_else(|problem| problem)
    }

    fn try_to(&self, message: &FromPage) -> Result<ToPage, ToPage> {
        let mut client = daemon::connect(&self.paths)?;
        match *message {
            FromPage::ListProjects {} => {
                let projects = daemon::projects(&mut client)?;
                Ok(ToPage::Projects { projects })
            }
            FromPage::OpenProject { project } => {
                let project = daemon::project(&mut client, project)?;
                self.open.keep(project.clone(), &self.paths, self.tell);
                let project = Box::new(project);
                // The live connection has the rest.
                let overview = None;
                Ok(ToPage::Project { project, overview })
            }
            FromPage::PauseProject { project } => {
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::Pause { path })?;
                Ok(ToPage::Done {})
            }
            FromPage::StartFresh { project } => {
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::StartFresh { path })?;
                Ok(ToPage::Done {})
            }
            FromPage::ResumeProject { project } => {
                let project = daemon::project(&mut client, project)?;
                let path = project.path.clone();
                daemon::request(&mut client, Command::Resume { path })?;
                self.open.keep(project, &self.paths, self.tell);
                Ok(ToPage::Done {})
            }
            FromPage::AnswerQuestion {
                project,
                work,
                question,
                ref answers,
            } => {
                let path = daemon::project(&mut client, project)?.path;
                let answers = answers.clone();
                let command = match work {
                    None => Command::AnswerPlanner {
                        path,
                        question,
                        answers,
                    },
                    Some(assignment) => {
                        self.check_work(project, assignment)?;
                        Command::Answer {
                            assignment,
                            question,
                            answers,
                        }
                    }
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::DismissQuestion { project, question } => {
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::DismissQuestion { path, question })?;
                Ok(ToPage::Done {})
            }
            FromPage::AcceptProposal {
                project,
                proposal,
                revision,
            } => {
                self.check_proposal(project, proposal)?;
                daemon::request(&mut client, Command::Accept { proposal, revision })?;
                Ok(ToPage::Done {})
            }
            FromPage::RejectProposal {
                project,
                proposal,
                ref comment,
            } => {
                self.check_proposal(project, proposal)?;
                let comment = comment.clone();
                daemon::request(&mut client, Command::Reject { proposal, comment })?;
                Ok(ToPage::Done {})
            }
            FromPage::ApproveApproach {
                project,
                work: assignment,
                version,
                ref answers,
            } => {
                self.check_work(project, assignment)?;
                let command = Command::ApproveApproach {
                    assignment,
                    version,
                    answers: answers.clone(),
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::CommentApproach {
                project,
                work: assignment,
                version,
                ref comment,
                ref answers,
            } => {
                self.check_work(project, assignment)?;
                let command = Command::CommentApproach {
                    assignment,
                    version,
                    comment: comment.clone(),
                    answers: answers.clone(),
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::ReadReview {
                project,
                work: assignment,
            } => {
                self.check_work(project, assignment)?;
                let read = Command::ReadReview { assignment };
                let Reply::Review(changes) = daemon::request(&mut client, read)? else {
                    return Err(daemon::unexpected());
                };
                // The user can decide without them.
                let images = seen_in_work(&mut client, project, assignment).unwrap_or_default();
                Ok(review::read(*changes, images))
            }
            FromPage::ReadTask { project, task } => {
                let open = self.open.get(project);
                let details = open.and_then(|open| open.task(task));
                let details = details.ok_or_else(|| ToPage::Failed {
                    message: "This task is not in the plan of the open project any more.".into(),
                })?;
                let details = Box::new(details);
                Ok(ToPage::Task { details })
            }
            FromPage::ReadGraph { project, finished } => {
                let open = self.open.get(project);
                let graph = open.and_then(|open| open.graph(finished));
                let graph = graph.ok_or_else(|| ToPage::Failed {
                    message: "This project is not open any more.".into(),
                })?;
                Ok(ToPage::Graph { graph })
            }
            FromPage::ReadUsage { project, ref zone } => {
                let now = usage::now_in(zone, Timestamp::now())
                    .map_err(|message| ToPage::Failed { message })?;
                let path = daemon::project(&mut client, project)?.path;
                let Reply::Usage(spending) =
                    daemon::request(&mut client, Command::ReadUsage { path })?
                else {
                    return Err(daemon::unexpected());
                };
                let open = self.open.get(project);
                let spent = open.and_then(|open| open.spent(*spending, &now));
                let spent = spent.ok_or_else(|| ToPage::Failed {
                    message: "This project is not open any more.".into(),
                })?;
                let spent = Box::new(spent);
                Ok(ToPage::Usage { spent })
            }
            FromPage::ReadSettled { project, before } => {
                let path = self.open_path(&mut client, project)?;
                let page = settled::read(&mut client, path, before.map(SettledId))?;
                Ok(settled::list(&page))
            }
            FromPage::MarkSettledRead {
                project,
                decision,
                and_older,
            } => {
                // The daemon only looks for it in the project with this path.
                let path = self.open_path(&mut client, project)?;
                let read = match and_older {
                    true => SettledRead::UpTo(SettledId(decision)),
                    false => SettledRead::One(SettledId(decision)),
                };
                daemon::request(&mut client, Command::MarkSettledRead { path, read })?;
                Ok(ToPage::Done {})
            }
            FromPage::ListFiles { project, ref known } => {
                let path = with_files(&mut client, project)?;
                let known = known.clone();
                let worktrees = self.paths.worktrees().join(project.0.to_string());
                let roots = files::roots(&path, &worktrees);
                match daemon::request(&mut client, Command::ListFiles { path, known })? {
                    Reply::Files(list) => Ok(files::list(*list, roots)),
                    _ => Err(daemon::unexpected()),
                }
            }
            FromPage::ReadFile {
                project,
                path: ref file,
            } => {
                let path = with_files(&mut client, project)?;
                let file = read_file(&mut client, path.clone(), file.clone())?;
                let mut paths = HashSet::new();
                if files::has_links(&file) {
                    let known = None;
                    let list = Command::ListFiles { path, known };
                    let Reply::Files(list) = daemon::request(&mut client, list)? else {
                        return Err(daemon::unexpected());
                    };
                    paths = files::paths(*list);
                }
                Ok(files::read(file, &paths))
            }
            FromPage::ReadOutput {
                project,
                work,
                ref running,
            } => {
                let (entries, path) = self.read_output(&mut client, project, work)?;
                Ok(output::newest(&entries, running, &path))
            }
            FromPage::ReadOlderOutput {
                project,
                work,
                ref before,
            } => {
                let (entries, path) = self.read_output(&mut client, project, work)?;
                Ok(output::older(&entries, before, &path))
            }
            FromPage::ReadEntry {
                project,
                work,
                ref entry,
            } => {
                let (entries, path) = self.read_output(&mut client, project, work)?;
                Ok(output::whole(&entries, entry, &path))
            }
            FromPage::ReadSince {
                project,
                work: assignment,
                ref commit,
            } => {
                self.check_work(project, assignment)?;
                let since = read_since(&mut client, assignment, commit)?;
                Ok(review::read_since(since))
            }
            FromPage::ApproveWork {
                project,
                work: assignment,
                ref commit,
            } => {
                self.check_work(project, assignment)?;
                let commit = commit.clone();
                daemon::request(&mut client, Command::Approve { assignment, commit })?;
                Ok(ToPage::Done {})
            }
            FromPage::RequestChanges {
                project,
                work: assignment,
                ref commit,
                ref comment,
                ref placed,
                ref earlier,
            } => {
                self.check_work(project, assignment)?;
                let read = Command::ReadReview { assignment };
                let Reply::Review(changes) = daemon::request(&mut client, read)? else {
                    return Err(daemon::unexpected());
                };
                let has_new = placed.iter().any(|comment| comment.is_new);
                let new = match has_new {
                    true => read_since(&mut client, assignment, commit)?.changes,
                    false => None,
                };
                let new = new.as_ref();
                let comment = review::message(&changes, new, commit, comment, placed, earlier)
                    .map_err(|message| ToPage::Failed { message })?;
                let command = Command::RequestChanges {
                    assignment,
                    commit: commit.clone(),
                    comment,
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::RejectWork {
                project,
                work: assignment,
                ref reason,
            } => {
                self.check_work(project, assignment)?;
                let reason = reason.clone();
                daemon::request(&mut client, Command::RejectWork { assignment, reason })?;
                Ok(ToPage::Done {})
            }
            FromPage::RetryWork {
                project,
                work: assignment,
            } => {
                self.check_failed(project, assignment)?;
                daemon::request(&mut client, Command::Retry { assignment })?;
                Ok(ToPage::Done {})
            }
            FromPage::CancelWork {
                project,
                work: assignment,
            } => {
                self.check_failed(project, assignment)?;
                daemon::request(&mut client, Command::Cancel { assignment })?;
                Ok(ToPage::Done {})
            }
            FromPage::TellPlanner {
                project,
                ref text,
                images: ref tokens,
            } => {
                let path = daemon::project(&mut client, project)?.path;
                let text = text.clone();
                let tell = |images| Command::Tell { path, text, images };
                self.send_with_images(&mut client, project, tokens, tell)?;
                Ok(ToPage::Done {})
            }
            FromPage::StopArchitect {
                project,
                idea,
                since,
            } => {
                self.check_architect(project, idea, since)?;
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::StopArchitect { path, idea })?;
                Ok(ToPage::Done {})
            }
            FromPage::HandOver { project, what } => {
                self.check_handed(project, what)?;
                let path = daemon::project(&mut client, project)?.path;
                let ask = |question| Command::HandOverQuestion { path, question };
                let command = match what {
                    Handed::Proposal { id, revision } => Command::HandOver {
                        proposal: id,
                        revision,
                    },
                    Handed::Question { work: None, id } => ask(AskedId::Planner(id)),
                    Handed::Question { work: Some(_), id } => ask(AskedId::Worker(id)),
                    Handed::IdeaQuestion { id, .. } => ask(AskedId::Idea(id)),
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::TakeBack {
                project,
                what,
                since,
            } => {
                let open = self.open.get(project);
                if open.and_then(|open| open.with_architect(what)) != Some(since) {
                    return Err(architect_has_ended());
                }
                let path = daemon::project(&mut client, project)?.path;
                let idea = match what {
                    Handed::IdeaQuestion { idea, .. } => Some(idea),
                    _ => None,
                };
                daemon::request(&mut client, Command::StopArchitect { path, idea })?;
                Ok(ToPage::Done {})
            }
            FromPage::StartIdea {
                project,
                ref text,
                images: ref tokens,
            } => {
                let path = daemon::project(&mut client, project)?.path;
                let text = text.clone();
                let start = |images| Command::StartIdea { path, text, images };
                match self.send_with_images(&mut client, project, tokens, start)? {
                    Reply::Idea(idea) => Ok(ToPage::IdeaStarted {
                        idea: idea.summary.id,
                    }),
                    _ => Err(daemon::unexpected()),
                }
            }
            FromPage::TellIdea {
                project,
                idea,
                ref text,
                images: ref tokens,
            } => {
                self.check_idea(project, idea)?;
                let path = daemon::project(&mut client, project)?.path;
                let text = text.clone();
                let tell = |images| Command::TellIdea {
                    path,
                    idea,
                    text,
                    images,
                };
                self.send_with_images(&mut client, project, tokens, tell)?;
                Ok(ToPage::Done {})
            }
            FromPage::AnswerIdea {
                project,
                idea,
                question,
                ref answers,
            } => {
                self.check_idea_question(project, idea, question)?;
                let path = daemon::project(&mut client, project)?.path;
                let command = Command::AnswerIdea {
                    path,
                    idea,
                    question,
                    answers: answers.clone(),
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::DismissIdeaQuestion {
                project,
                idea,
                question,
            } => {
                self.check_idea_question(project, idea, question)?;
                let path = daemon::project(&mut client, project)?.path;
                let command = Command::DismissIdeaQuestion {
                    path,
                    idea,
                    question,
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::DecideRest { project, idea } => {
                self.check_idea(project, idea)?;
                let path = daemon::project(&mut client, project)?.path;
                let command = Command::TellIdea {
                    path,
                    idea,
                    text: DECIDE_REST.into(),
                    images: Vec::new(),
                };
                daemon::request(&mut client, command)?;
                Ok(ToPage::Done {})
            }
            FromPage::PlanIdea {
                project,
                idea,
                draft: ref mark,
            } => {
                let open = self.check_idea(project, idea)?;
                // Only what the user has seen.
                let draft = open.talks.draft(idea, mark).ok_or_else(|| ToPage::Failed {
                    message:
                        "The draft has changed. Read it again before you put it into the plan."
                            .into(),
                })?;
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::PlanIdea { path, idea, draft })?;
                Ok(ToPage::Done {})
            }
            FromPage::CloseIdea { project, idea } => {
                self.check_idea(project, idea)?;
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::CloseIdea { path, idea })?;
                Ok(ToPage::Done {})
            }
            FromPage::ReopenIdea { project, idea } => {
                self.check_idea(project, idea)?;
                let path = daemon::project(&mut client, project)?.path;
                daemon::request(&mut client, Command::ReopenIdea { path, idea })?;
                Ok(ToPage::Done {})
            }
        }
    }

    /// Sends a message with the images that were uploaded for it.
    fn send_with_images(
        &self,
        client: &mut Client,
        project: ProjectId,
        tokens: &[String],
        command: impl FnOnce(Vec<NewImage>) -> Command,
    ) -> Result<Reply, ToPage> {
        let drafts = self.uploads.find(project, tokens)?;
        let images = drafts.iter().map(Draft::to_send).collect();
        let told = daemon::request(client, command(images));
        // Without an answer, the daemon may still need the files, so they wait until their time is
        // over.
        if !matches!(told, Err(ToPage::NoDaemon { .. })) {
            self.uploads.remove(tokens);
        }
        told
    }

    /// Returns the project of the idea.
    fn check_idea(&self, project: ProjectId, idea: IdeaId) -> Result<Arc<OpenProject>, ToPage> {
        let open = self.open.get(project);
        open.filter(|open| open.has_idea(idea))
            .ok_or_else(|| ToPage::Failed {
                message: "This idea is not in the open project.".into(),
            })
    }

    /// Whether the architect still works on the question that was asked at this time. Otherwise, a
    /// newer one would be stopped.
    fn check_architect(
        &self,
        project: ProjectId,
        idea: Option<IdeaId>,
        since: i64,
    ) -> Result<(), ToPage> {
        if let Some(idea) = idea {
            self.check_idea(project, idea)?;
        }
        let open = self.open.get(project);
        match open.and_then(|open| open.architect_since(idea)) {
            Some(now) if now == since => Ok(()),
            _ => Err(architect_has_ended()),
        }
    }

    fn check_idea_question(
        &self,
        project: ProjectId,
        idea: IdeaId,
        question: QuestionId,
    ) -> Result<(), ToPage> {
        let open = self.check_idea(project, idea)?;
        match open.talks.has_question(idea, question) {
            true => Ok(()),
            false => Err(question_is_over()),
        }
    }

    /// Whether this waits for a decision in this project.
    fn check_handed(&self, project: ProjectId, what: Handed) -> Result<(), ToPage> {
        let (work, question) = match what {
            Handed::Proposal { id, .. } => return self.check_proposal(project, id),
            Handed::IdeaQuestion { idea, id } => {
                return self.check_idea_question(project, idea, id);
            }
            Handed::Question { work, id } => (work, id),
        };
        let open = self.open.get(project);
        match open.is_some_and(|open| open.has_question(work, question)) {
            true => Ok(()),
            false => Err(question_is_over()),
        }
    }

    /// Where an open project is.
    fn open_path(&self, client: &mut Client, project: ProjectId) -> Result<PathBuf, ToPage> {
        let open = self.open.get(project);
        if !open.is_some_and(|open| open.is_open()) {
            return Err(ToPage::Failed {
                message: "This project is not open any more.".into(),
            });
        }
        Ok(daemon::project(client, project)?.path)
    }

    /// Everything that the daemon has of the output, and where the project is.
    fn read_output(
        &self,
        client: &mut Client,
        project: ProjectId,
        assignment: AssignmentId,
    ) -> Result<(Vec<Entry>, PathBuf), ToPage> {
        self.check_work(project, assignment)?;
        let path = daemon::project(client, project)?.path;
        match daemon::request(client, Command::Activity { assignment })? {
            Reply::Activity { entries, .. } => Ok((entries, path)),
            _ => Err(daemon::unexpected()),
        }
    }

    /// The daemon takes the ID of any work, so this makes sure that it is of the right project.
    fn check_work(&self, project: ProjectId, work: AssignmentId) -> Result<(), ToPage> {
        let open = self.open.get(project);
        if open.is_some_and(|open| open.has_work(work)) {
            return Ok(());
        }
        Err(ToPage::Failed {
            message: "This work is not in the open project any more.".into(),
        })
    }

    /// The daemon also cancels work that is running. So a page that has not heard yet that the
    /// work goes on must not reach it.
    fn check_failed(&self, project: ProjectId, work: AssignmentId) -> Result<(), ToPage> {
        self.check_work(project, work)?;
        let open = self.open.get(project);
        if open.is_some_and(|open| open.has_failed(work)) {
            return Ok(());
        }
        Err(ToPage::Failed {
            message: "This work is not failed any more.".into(),
        })
    }

    /// The same for the ID of a proposal.
    fn check_proposal(&self, project: ProjectId, proposal: ProposalId) -> Result<(), ToPage> {
        let open = self.open.get(project);
        if open.is_some_and(|open| open.has_proposal(proposal)) {
            return Ok(());
        }
        Err(ToPage::Failed {
            message: "This proposal does not wait for you any more.".into(),
        })
    }

    /// Sends the list of projects when it changes, until the page is gone or its device was
    /// removed.
    fn live_list(&self, request: Request, secret: &str) -> io::Result<()> {
        let mut page = Feed::start(request)?;
        let mut client = None;
        while self.is_allowed(secret) {
            let connected = client
                .take()
                .map_or_else(|| daemon::connect(&self.paths), Ok);
            let now = connected.and_then(|mut connected| {
                let (projects, global) = daemon::status(&mut connected)?;
                client = Some(connected);
                let project = None;
                let now = Now::from(ToPage::Projects { projects });
                Ok(now.with_theme(Settings { project, global }))
            });
            let now = now.unwrap_or_else(|problem| problem.into());
            page.show_theme(self.theme(&now))?;
            page.show(now)?;
            page.show_limits(self.open.limits())?;
            page.show_waiting(self.open.waiting())?;
            // This notices at once when the daemon ends.
            let waited = client.as_mut().map(|client| client.wait(REFRESH));
            match waited {
                Some(Ok(None)) => {}
                Some(Ok(Some(_))) | None => thread::sleep(REFRESH),
                Some(Err(_)) => client = None,
            }
        }
        page.stream.end()
    }

    /// Like [`Self::live_list`], for one project. The project stays open afterwards.
    fn live_project(
        &self,
        request: Request,
        secret: &str,
        project: &OpenProject,
    ) -> io::Result<()> {
        let mut page = Feed::start(request)?;
        while self.is_allowed(secret) {
            let text_from = page.shown.map(|shown| shown + TEXT_PAUSE);
            let now = project.wait(page.last.as_ref(), REFRESH, text_from);
            page.show_theme(self.theme(&now))?;
            page.show(now)?;
            page.show_waiting(self.open.waiting())?;
        }
        page.stream.end()
    }

    /// Sends the conversation about one idea, and then what is new in it. If it cannot be read, this
    /// says why and ends.
    fn live_idea(
        &self,
        request: Request,
        secret: &str,
        project: &OpenProject,
        idea: IdeaId,
    ) -> io::Result<()> {
        let mut page = Feed::start(request)?;
        project.talks.try_again(idea);
        let mut last = None;
        while self.is_allowed(secret) {
            let text_from = page.shown.map(|shown| shown + TEXT_PAUSE);
            let waited = project.talks.wait(idea, last.as_ref(), REFRESH, text_from);
            match waited {
                Ok(now) if now.is_some() && now != last => {
                    let parts = now.iter().flat_map(|now| now.new_since(last.as_ref()));
                    page.send_all(parts)?;
                    last = now;
                }
                Ok(_) => page.stay()?,
                Err(problem) => {
                    page.send_all([problem].into_iter())?;
                    break;
                }
            }
        }
        page.stream.end()
    }

    fn theme(&self, now: &Now) -> Option<Theme> {
        let settings = now.theme.as_ref()?;
        Some(self.themes.lock().unwrap().theme(settings))
    }
}

fn architect_has_ended() -> ToPage {
    ToPage::Failed {
        message: "The architect has ended already, so nothing was stopped".into(),
    }
}

fn question_is_over() -> ToPage {
    ToPage::Failed {
        message: "This question does not wait for an answer any more.".into(),
    }
}

/// The path of a project whose files the page may read. Those of a stopped one are not shown.
fn with_files(client: &mut Client, id: ProjectId) -> Result<PathBuf, ToPage> {
    let project = daemon::project(client, id)?;
    match may_open(project.state) {
        true => Ok(project.path),
        false => Err(ToPage::Failed {
            message: "This project is stopped. Start it to see its files.".into(),
        }),
    }
}

fn read_file(client: &mut Client, path: PathBuf, file: String) -> Result<FileRead, ToPage> {
    match daemon::request(client, Command::ReadFile { path, file })? {
        Reply::File(file) => Ok(*file),
        _ => Err(daemon::unexpected()),
    }
}

/// The images that agents opened for this work, the newest first.
fn seen_in_work(
    client: &mut Client,
    project: ProjectId,
    assignment: AssignmentId,
) -> Result<Vec<SeenImage>, ToPage> {
    let path = daemon::project(client, project)?.path;
    let of = SeenIn::Work { assignment };
    match daemon::request(client, Command::ListSeen { path, of })? {
        Reply::Seen { images } => Ok(images),
        _ => Err(daemon::unexpected()),
    }
}

fn read_since(
    client: &mut Client,
    assignment: AssignmentId,
    commit: &str,
) -> Result<Since, ToPage> {
    let commit = commit.to_owned();
    match daemon::request(client, Command::ReadSince { assignment, commit })? {
        Reply::Since(since) => Ok(*since),
        _ => Err(daemon::unexpected()),
    }
}

/// The headers of every answer.
fn headers(kind: &str) -> impl Iterator<Item = (&str, &str)> {
    let own = [("Content-Type", kind), (VERSION_HEADER, VERSION.as_str())];
    HEADERS.iter().copied().chain(own)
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
    respond(request, 200, "application/json", content)
}

fn respond(
    request: Request,
    status: u16,
    kind: &str,
    content: impl Into<Vec<u8>>,
) -> io::Result<()> {
    let mut response = Response::from_data(content).with_status_code(status);
    for (name, value) in headers(kind) {
        let header = Header::from_bytes(name, value).expect("our headers are valid");
        response.add_header(header);
    }
    request.respond(response)
}

/// Sends a page what changes, and otherwise a sign of life now and then.
struct Feed {
    stream: Stream,
    last: Option<Now>,
    theme: Option<Theme>,
    /// What waits in the open projects.
    waiting: Option<ToPage>,
    /// Only for the list, because a project has them itself.
    limits: Option<ToPage>,
    /// When the page last got something that is not only a sign of life.
    shown: Option<Instant>,
    sent: Instant,
}

impl Feed {
    fn start(request: Request) -> io::Result<Self> {
        Ok(Self {
            stream: Stream::start(request)?,
            last: None,
            theme: None,
            waiting: None,
            limits: None,
            shown: None,
            sent: Instant::now(),
        })
    }

    /// Nothing if nobody knows it now. Then the page keeps the one that it has.
    fn show_theme(&mut self, theme: Option<Theme>) -> io::Result<()> {
        let Some(theme) = theme.filter(|theme| self.theme.as_ref() != Some(theme)) else {
            return Ok(());
        };
        let message = ToPage::Theme {
            theme: theme.clone(),
        };
        let message = serde_json::to_string(&message)?;
        self.stream.send(&format!("data: {message}\n\n"))?;
        self.theme = Some(theme);
        self.sent = Instant::now();
        Ok(())
    }

    fn show_waiting(&mut self, waiting: ToPage) -> io::Result<()> {
        if self.waiting.as_ref() == Some(&waiting) {
            return Ok(());
        }
        let message = serde_json::to_string(&waiting)?;
        self.stream.send(&format!("data: {message}\n\n"))?;
        self.waiting = Some(waiting);
        self.sent = Instant::now();
        Ok(())
    }

    /// Nothing if nobody knows them now. Then the page keeps those that it has.
    fn show_limits(&mut self, limits: Option<ToPage>) -> io::Result<()> {
        let Some(limits) = limits.filter(|limits| self.limits.as_ref() != Some(limits)) else {
            return Ok(());
        };
        let message = serde_json::to_string(&limits)?;
        self.stream.send(&format!("data: {message}\n\n"))?;
        self.limits = Some(limits);
        self.sent = Instant::now();
        Ok(())
    }

    fn show(&mut self, now: Now) -> io::Result<()> {
        if self.last.as_ref() == Some(&now) {
            return self.stay();
        }
        let last = self.last.take();
        self.send_all(now.new_since(last.as_ref()))?;
        self.last = Some(now);
        Ok(())
    }

    fn send_all(&mut self, parts: impl Iterator<Item = impl Serialize>) -> io::Result<()> {
        for part in parts {
            let message = serde_json::to_string(&part)?;
            self.stream.send(&format!("data: {message}\n\n"))?;
        }
        self.sent = Instant::now();
        self.shown = Some(self.sent);
        Ok(())
    }

    /// There is nothing new, which the page has to hear now and then.
    fn stay(&mut self) -> io::Result<()> {
        if self.sent.elapsed() >= SIGN_OF_LIFE {
            self.stream.send(":\n\n")?;
            self.sent = Instant::now();
        }
        Ok(())
    }
}

/// A response that goes on, in the format of server-sent events. `tiny_http` would keep small
/// parts back, so this writes to the connection itself.
struct Stream(Box<dyn Write + Send>);

impl Stream {
    fn start(request: Request) -> io::Result<Self> {
        let mut head = String::from("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n");
        for (name, value) in headers("text/event-stream") {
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
