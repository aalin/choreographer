//! Which model works on a task. The user's settings offer models under short names, and the planner
//! or the user chooses one of them for a task.

use crate::graph::Author;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Whose program and models an agent runs with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    Claude,
    Codex,
}

impl Provider {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    /// The name in texts.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
        }
    }

    /// What its option `--effort` knows. With Codex, a single model can support less.
    pub fn efforts(self) -> &'static [Effort] {
        use Effort::*;
        match self {
            Self::Claude => &[Low, Medium, High, Xhigh, Max],
            Self::Codex => &[Low, Medium, High, Xhigh, Max, Ultra, Persistent],
        }
    }
}

/// How much an agent thinks. [`Provider::efforts`] says who knows which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
    Ultra,
    Persistent,
}

impl Effort {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
            Self::Ultra => "ultra",
            Self::Persistent => "persistent",
        }
    }
}

/// A model that can be chosen for a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offered {
    pub name: String,
    pub provider: Provider,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    /// One sentence for the planner and the user.
    pub good_for: String,
}

/// What an agent names in a specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Named {
    pub name: String,
    pub reason: String,
}

/// The choice for a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// The name of an offered model. Nothing is the setting for workers, if the user wants that.
    pub name: Option<String>,
    pub by: Author,
    /// Empty if the user chose it.
    pub reason: String,
}

impl Choice {
    /// Whether it stays when the specification changes or is removed.
    pub fn is_of_user(&self) -> bool {
        self.by == Author::User
    }

    /// Who chose it and why.
    pub fn origin(&self) -> String {
        let who = match self.by {
            Author::User => "you",
            Author::Planner => "the planner",
            Author::Mcp => "a connected agent",
        };
        match self.reason.as_str() {
            "" => format!("chosen by {who}"),
            reason => format!("chosen by {who}: {reason}"),
        }
    }
}

impl fmt::Display for Choice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.name.as_deref().unwrap_or("default");
        write!(f, "{name}, {}", self.origin())
    }
}
