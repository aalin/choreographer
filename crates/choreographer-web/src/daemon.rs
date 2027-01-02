//! Talks to the daemon. Whatever goes wrong becomes the message that the page shows.

use crate::messages::{NoDaemon, ToPage};
use choreographer_client::{Client, ConnectError, Paths};
use choreographer_core::project::{Project, ProjectId};
use choreographer_core::protocol::{Command, Reply};
use choreographer_core::theme::ThemeSetting;
use choreographer_texts::web as texts;

/// Never starts the daemon, because the user may have stopped it.
pub fn connect(paths: &Paths) -> Result<Client, ToPage> {
    Client::connect(paths).map_err(|error| match error {
        ConnectError::Incompatible(_) => ToPage::NoDaemon {
            reason: NoDaemon::Incompatible,
        },
        ConnectError::NotRunning | ConnectError::Io(_) => not_running(),
    })
}

pub fn request(client: &mut Client, command: Command) -> Result<Reply, ToPage> {
    match client.request(command) {
        Ok(Reply::Error { message }) => Err(ToPage::Failed { message }),
        Ok(reply) => Ok(reply),
        Err(_) => Err(not_running()),
    }
}

pub fn projects(client: &mut Client) -> Result<Vec<Project>, ToPage> {
    status(client).map(|(projects, _)| projects)
}

/// All projects, and the color theme for all that name none.
pub fn status(client: &mut Client) -> Result<(Vec<Project>, Option<ThemeSetting>), ToPage> {
    match request(client, Command::Status { path: None })? {
        Reply::Projects { projects, theme } => Ok((projects, theme)),
        _ => Err(unexpected()),
    }
}

/// The page only knows IDs, so this is also how the server learns the path.
pub fn project(client: &mut Client, id: ProjectId) -> Result<Project, ToPage> {
    find(projects(client)?, id)
}

pub fn find(known: Vec<Project>, id: ProjectId) -> Result<Project, ToPage> {
    let found = known.into_iter().find(|project| project.id == id);
    found.ok_or_else(|| ToPage::Failed {
        message: texts::projects::NOT_KNOWN.into(),
    })
}

pub fn not_running() -> ToPage {
    ToPage::NoDaemon {
        reason: NoDaemon::NotRunning,
    }
}

pub fn unexpected() -> ToPage {
    ToPage::Failed {
        message: texts::connection::UNEXPECTED_DAEMON_ANSWER.into(),
    }
}
