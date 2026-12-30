//! What the page and its server say to each other. The TypeScript types follow from these.

use choreographer_core::assignment::AssignmentId;
use choreographer_core::graph::{ProposalId, TaskId};
use choreographer_core::idea::IdeaId;
use choreographer_core::project::{Project, ProjectId};
use choreographer_core::question::QuestionId;
use serde::{Deserialize, Serialize};

/// Everything that the page may ask for. A list of its own instead of the commands of the daemon,
/// because those are also for agents and take any path. Refer to projects by their ID here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum FromPage {
    ListProjects {},
    /// Open a project and keep it open. A stopped one stays stopped.
    OpenProject {
        project: ProjectId,
    },
    PauseProject {
        project: ProjectId,
    },
    /// Let a paused or stopped project go on, and open it.
    ResumeProject {
        project: ProjectId,
    },
}

/// What the live connection is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Live {
    /// A project that was opened before, or none for the list of all.
    pub project: Option<ProjectId>,
}

/// What the page gets, as the answer to a request or through the live connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToPage {
    Projects {
        projects: Vec<Project>,
    },
    /// A project with the small part that changes often.
    Project {
        project: Box<Project>,
        /// Nothing for a stopped project, and until the server has opened it.
        overview: Option<Overview>,
    },
    /// The large part of an open project, which changes rarely.
    Tasks {
        sections: Vec<Section>,
    },
    /// The daemon did what was asked. What follows from it comes through the live connection.
    Done {},
    NoDaemon {
        reason: NoDaemon,
    },
    /// The daemon could not do what was asked.
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Overview {
    /// The most important first.
    pub needs: Vec<Need>,
    /// Those that run now.
    pub agents: Vec<Agent>,
}

/// Something that waits for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Need {
    pub symbol: String,
    pub words: String,
    pub title: String,
    /// What the user decides about. A note about the project has none.
    pub about: Option<About>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum About {
    Proposal {
        id: ProposalId,
    },
    /// Of the planner.
    Question {
        id: QuestionId,
    },
    Idea {
        id: IdeaId,
    },
    Work {
        id: AssignmentId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Agent {
    pub symbol: String,
    /// Its task and its role.
    pub name: String,
    /// Its step, or else the words of its state.
    pub does: String,
    /// The planner has none.
    pub work: Option<AssignmentId>,
}

/// The tasks of a milestone, those without one, or other work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Section {
    /// Stays the same while its content changes.
    pub key: String,
    pub title: String,
    pub open: Vec<Item>,
    pub finished: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Item {
    /// Its number. Work outside of the plan has none.
    pub task: Option<TaskId>,
    /// Nothing until the work on the task has started.
    pub work: Option<AssignmentId>,
    pub title: String,
    pub symbol: String,
    /// What its state is called.
    pub words: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum NoDaemon {
    NotRunning,
    /// It speaks another version of the protocol, so one of the programs has to be restarted.
    Incompatible,
}

/// The code from the terminal, which a device sends once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(deny_unknown_fields)]
pub struct Pair {
    pub code: String,
}

/// The secret that a device sends with every request from now on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Paired {
    pub secret: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::Path;
    use ts_rs::{Config, TS, TypeVisitor};

    struct Declarations(Config, BTreeMap<String, String>);

    impl TypeVisitor for Declarations {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            // Types such as `string` have no declaration of their own.
            if T::output_path().is_none() {
                return;
            }
            let declaration = format!("export {}\n", T::decl(&self.0));
            if self.1.insert(T::ident(&self.0), declaration).is_none() {
                T::visit_dependencies(self);
            }
        }
    }

    #[test]
    fn the_types_of_the_page_are_up_to_date() {
        // All our numbers are far below 2^53, and JSON has no `bigint`.
        let config = Config::new().with_large_int("number");
        let mut found = Declarations(config, BTreeMap::new());
        found.visit::<FromPage>();
        found.visit::<Live>();
        found.visit::<ToPage>();
        found.visit::<Pair>();
        found.visit::<Paired>();
        let mut types = String::from("// Made from the Rust types by `bin/build-web`.\n\n");
        for line in found.1.values().flat_map(|declaration| declaration.lines()) {
            types += line.trim_end();
            types.push('\n');
        }

        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("page/src/types.ts");
        if std::env::var_os("CHOREOGRAPHER_WRITE_TYPES").is_some() {
            std::fs::write(&file, &types).unwrap();
        }
        let written = std::fs::read_to_string(&file).unwrap_or_default();
        assert!(written == types, "run bin/build-web");
    }
}
