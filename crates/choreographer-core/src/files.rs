//! The files of a project as they are on the integration branch.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    File,
    /// A symbolic link. It is never followed.
    Link,
    Submodule,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedFile {
    /// From the root of the repository. Bytes that are no UTF-8 are replaced.
    pub path: String,
    pub kind: FileKind,
}

/// All files of the branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum FileList {
    /// The branch does not exist before the first work.
    NoBranch,
    /// The commit that the client has is still the newest.
    Unchanged,
    Files {
        commit: String,
        /// In the order of git. Folders follow from the paths.
        files: Vec<ListedFile>,
        /// How many more there are.
        left_out: usize,
    },
}

/// One file in the newest commit of the branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileRead {
    /// As the client asked for it.
    pub path: String,
    /// Nothing if there is no branch yet, and then there is no file either.
    pub commit: Option<String>,
    /// In bytes. Only files and links have one.
    pub size: Option<u64>,
    pub content: FileContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FileContent {
    Text {
        text: String,
    },
    Image {
        /// As [`format`](crate::image::format) names it.
        format: String,
        /// In base64.
        data: String,
    },
    /// The content cannot be shown.
    NotShown {
        reason: NotShown,
    },
    Link {
        target: String,
    },
    Submodule {
        commit: String,
    },
    /// The commit has no such file. A folder is none.
    Missing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotShown {
    TooLarge,
    /// Neither a text nor a known image.
    Binary,
}
