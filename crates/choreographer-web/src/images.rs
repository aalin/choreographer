//! Images on their way from the page to the planner, and those of the conversation on their way
//! back. The page never names a file of the user: only a token for what it has sent, or the ID of an
//! image. Those that agents opened have names that the daemon gave, and no others are accepted.

use crate::chat;
use crate::devices::{hex, random};
use crate::messages::ToPage;
use choreographer_client::Paths;
use choreographer_client::images::{self, Content, Draft, Drafts, Problem};
use choreographer_core::image::{MAX_BYTES, clean_name};
use choreographer_core::project::ProjectId;
use choreographer_texts::web as texts;
use std::io::{self, Read};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How many images wait at once for their message, and how long. A phone must not fill the disk.
const MAX_WAITING: usize = 40;
const LIFETIME: Duration = Duration::from_secs(60 * 60);
/// The page shows no longer names.
const MAX_NAME: usize = 100;

/// Images that the page has sent, but whose message has not arrived at the daemon.
pub struct Uploads {
    drafts: Drafts,
    /// Oldest first.
    waiting: Mutex<Vec<Waiting>>,
}

struct Waiting {
    /// Nobody can guess it.
    token: String,
    project: ProjectId,
    draft: Draft,
    since: Instant,
}

impl Uploads {
    pub fn new(paths: &Paths) -> Self {
        Self {
            drafts: Drafts::new(paths),
            waiting: Mutex::default(),
        }
    }

    /// Checks an image and keeps it for a message to the planner of this project.
    pub fn add(&self, project: ProjectId, name: &str, bytes: Vec<u8>, now: Instant) -> ToPage {
        let name = clean_name(name);
        let failed = |message| ToPage::Failed { message };
        let content = match images::check(bytes) {
            Ok(content) => content,
            Err(problem) => return failed(format!("{}.", problem.explain(&name))),
        };
        let kept = random::<32>().and_then(|token| {
            let draft = self.drafts.add(&content, &name)?;
            Ok((hex(&token), draft))
        });
        let (token, draft) = match kept {
            Ok(kept) => kept,
            Err(error) => return failed(format!("{name} could not be stored: {error}.")),
        };
        self.forget_old(now);
        let mut waiting = self.waiting.lock().unwrap();
        waiting.push(Waiting {
            token: token.clone(),
            project,
            draft,
            since: now,
        });
        let excess = waiting.len().saturating_sub(MAX_WAITING);
        waiting.drain(..excess);
        let name = shown_name(&name);
        ToPage::Uploaded { token, name }
    }

    /// The images with these tokens, in this order. Fails if one of them is not there, or belongs
    /// to another project. Their files stay at least as long as the result.
    pub fn find(&self, project: ProjectId, tokens: &[String]) -> Result<Vec<Draft>, ToPage> {
        let waiting = self.waiting.lock().unwrap();
        let find = |token: &String| {
            let mut all = waiting.iter();
            let found = all.find(|one| one.token == *token && one.project == project);
            found.map(|one| one.draft.clone())
        };
        let found: Option<Vec<_>> = tokens.iter().map(find).collect();
        found.ok_or_else(|| ToPage::Failed {
            message: texts::images::NOT_ON_COMPUTER.into(),
        })
    }

    /// The daemon has its own copies, or has refused them.
    pub fn remove(&self, tokens: &[String]) {
        let mut waiting = self.waiting.lock().unwrap();
        waiting.retain(|one| !tokens.contains(&one.token));
    }

    pub fn forget_old(&self, now: Instant) {
        let mut waiting = self.waiting.lock().unwrap();
        waiting.retain(|one| now.saturating_duration_since(one.since) < LIFETIME);
    }
}

/// Whether a body of this length is read at all.
pub fn is_too_large(length: usize) -> bool {
    length as u64 > MAX_BYTES
}

/// Reads the body with an image. Fails if the connection ends before all of it has arrived.
pub fn read_body(body: impl Read, length: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    body.take(length as u64).read_to_end(&mut bytes)?;
    if bytes.len() < length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(bytes)
}

/// Undoes `encodeURIComponent`, because a header has no other letters than those of ASCII.
pub fn decode_name(encoded: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = encoded.as_bytes();
    while let [first, others @ ..] = rest {
        let digits = others.get(..2).filter(|_| *first == b'%');
        let digits = digits.and_then(|digits| std::str::from_utf8(digits).ok());
        let byte = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok());
        bytes.push(byte.unwrap_or(*first));
        rest = if byte.is_some() { &others[2..] } else { others };
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The name of an image as the page gets it, always the same for the same image.
pub fn shown_name(name: &str) -> String {
    chat::cut(name, MAX_NAME)
}

/// The type and the content of an image that the daemon has stored. `file` is from the daemon.
pub fn stored(
    paths: &Paths,
    project: ProjectId,
    file: &str,
) -> Result<(&'static str, Vec<u8>), Problem> {
    with_type(images::read(&images::directory(paths, project).join(file))?)
}

/// The same for an image that an agent opened. `file` can be anything.
pub fn seen(
    paths: &Paths,
    project: ProjectId,
    file: &str,
) -> Result<(&'static str, Vec<u8>), Problem> {
    with_type(images::read_seen(paths, project, file)?)
}

fn with_type((bytes, ending): Content) -> Result<(&'static str, Vec<u8>), Problem> {
    let kind = kind_of(ending).ok_or(Problem::NoImage)?;
    Ok((kind, bytes))
}

/// The type of an image, by what `format` in the core calls it.
pub fn kind_of(format: &str) -> Option<&'static str> {
    match format {
        "png" => Some("image/png"),
        "jpg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIF: &[u8] = b"GIF89a...";
    const PROJECT: ProjectId = ProjectId(3);

    fn uploads() -> (tempfile::TempDir, Uploads) {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::in_directory(home.path().to_owned()).unwrap();
        (home, Uploads::new(&paths))
    }

    fn add(uploads: &Uploads, now: Instant) -> String {
        match uploads.add(PROJECT, "a.gif", GIF.into(), now) {
            ToPage::Uploaded { token, .. } => token,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn only_an_image_is_kept_and_only_for_its_project() {
        let (_home, uploads) = uploads();
        let now = Instant::now();
        let text = uploads.add(PROJECT, "a.png", b"a text".into(), now);
        assert!(
            matches!(&text, ToPage::Failed { message } if message.starts_with("a.png is no PNG")),
            "{text:?}"
        );
        let tokens = [add(&uploads, now), add(&uploads, now)];
        assert_ne!(tokens[0], tokens[1]);
        assert!(uploads.find(ProjectId(4), &tokens).is_err());
        let unknown = [tokens[0].clone(), "0".into()];
        assert!(uploads.find(PROJECT, &unknown).is_err());

        let found = uploads.find(PROJECT, &tokens).unwrap();
        let path = found[1].to_send().path;
        uploads.remove(&tokens);
        assert!(uploads.find(PROJECT, &tokens).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), GIF);
        drop(found);
        assert!(!path.exists());
    }

    #[test]
    fn the_oldest_images_go_and_none_stays_for_long() {
        let (_home, uploads) = uploads();
        let now = Instant::now();
        let first = [add(&uploads, now)];
        let second = [add(&uploads, now)];
        for _ in 1..MAX_WAITING {
            add(&uploads, now);
        }
        assert!(uploads.find(PROJECT, &first).is_err());
        assert!(uploads.find(PROJECT, &second).is_ok());
        uploads.forget_old(now + LIFETIME);
        assert!(uploads.find(PROJECT, &second).is_err());
    }

    #[test]
    fn a_body_is_complete_and_a_name_has_all_its_letters() {
        assert!(!is_too_large(10 * 1024 * 1024));
        assert!(is_too_large(10 * 1024 * 1024 + 1));
        assert_eq!(read_body(GIF, GIF.len()).unwrap(), GIF);
        assert!(read_body(GIF, GIF.len() + 1).is_err());
        assert_eq!(decode_name("Gr%C3%BC%20n%2.png%"), "Gr\u{fc} n%2.png%");
    }
}
