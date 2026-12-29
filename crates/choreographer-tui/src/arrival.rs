//! How images get into the TUI: as the paths of files, which terminals paste when the user drags a
//! file into them, or from the clipboard. The files are copied at once.

use choreographer_client::images::{Content, Draft, Drafts, Problem, check, read};
use choreographer_client::{Paths, start};
use choreographer_core::image::MAX_IMAGES;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::Command;

/// Nobody drags more than this. It limits what is looked at for a long text.
const LONGEST: usize = 50_000;

/// Files with these endings were probably meant as images.
const ENDINGS: [&str; 14] = [
    "png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "tif", "tiff", "bmp", "svg", "avif",
    "ico", "pdf",
];

/// The images that have arrived, and what is wrong with the others.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Arrived {
    pub images: Vec<Draft>,
    pub problem: Option<String>,
}

/// What a pasted text is.
#[derive(Debug, PartialEq, Eq)]
pub enum Pasted {
    Images(Arrived),
    /// Only a text. The problem says why it is no image, if it looks like the path of one.
    Text(Option<String>),
}

/// Whether a text could consist of paths. This does not look at any file.
pub fn may_be_paths(text: &str) -> bool {
    let text = text.trim_start_matches(['\'', '"', ' ', '\n', '\r']);
    text.len() < LONGEST && (text.starts_with('/') || text.starts_with("file://"))
}

/// Copies the images if the text has only paths of existing image files.
pub fn paste(drafts: &Drafts, text: &str) -> Pasted {
    match paths(text) {
        Some(paths) => copy(drafts, &paths),
        None => Pasted::Text(None),
    }
}

fn copy(drafts: &Drafts, paths: &[PathBuf]) -> Pasted {
    let mut arrived = Arrived::default();
    if paths.len() > MAX_IMAGES {
        arrived.problem = Some(too_many());
    }
    for path in paths.iter().take(MAX_IMAGES) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match read(path) {
            Ok(content) => match drafts.add(&content, &name) {
                Ok(draft) => arrived.images.push(draft),
                Err(error) => arrived.problem = Some(not_copied(&error)),
            },
            Err(problem @ Problem::TooLarge) => arrived.problem = Some(problem.explain(&name)),
            Err(problem) => {
                let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
                let is_meant = ENDINGS.iter().any(|known| ending == *known);
                return Pasted::Text(is_meant.then(|| problem.explain(&name)));
            }
        }
    }
    Pasted::Images(arrived)
}

pub fn too_many() -> String {
    format!("At most {MAX_IMAGES} images can be sent at once, so the others were not added")
}

fn not_copied(error: &std::io::Error) -> String {
    format!("The image could not be copied: {error}")
}

/// The files that a text names, if all of them exist and there is nothing else in it.
fn paths(text: &str) -> Option<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        // Some terminals escape nothing, so a space can also be a part of the name.
        let whole = PathBuf::from(line);
        if line.starts_with('/') && whole.is_file() {
            paths.push(whole);
            continue;
        }
        for word in words(line)? {
            let path = match word.strip_prefix(b"file://") {
                Some(url) => decoded(url.strip_prefix(b"localhost").unwrap_or(url)),
                None => word,
            };
            let path = PathBuf::from(std::ffi::OsString::from_vec(path));
            if !path.is_absolute() || !path.is_file() {
                return None;
            }
            paths.push(path);
        }
    }
    (!paths.is_empty()).then_some(paths)
}

/// Splits a line like a shell, or returns nothing if a quote is not closed.
fn words(line: &str) -> Option<Vec<Vec<u8>>> {
    let mut words = Vec::new();
    let mut word: Option<Vec<u8>> = None;
    let mut quote = None;
    let mut bytes = line.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match (byte, quote) {
            (b'\\', None) => word.get_or_insert_default().push(bytes.next()?),
            (b'\\', Some(b'"')) if matches!(bytes.peek(), Some(b'"' | b'\\' | b'$' | b'`')) => {
                word.get_or_insert_default().push(bytes.next()?);
            }
            (b'\'' | b'"', None) => {
                quote = Some(byte);
                word.get_or_insert_default();
            }
            (_, Some(end)) if byte == end => quote = None,
            (b' ' | b'\t', None) => words.extend(word.take()),
            _ => word.get_or_insert_default().push(byte),
        }
    }
    words.extend(word);
    quote.is_none().then_some(words)
}

/// Replaces codes such as `%20` in an address.
fn decoded(url: &[u8]) -> Vec<u8> {
    let mut path = Vec::new();
    let mut rest = url;
    while let [first, after @ ..] = rest {
        let code = after.get(..2).filter(|_| *first == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        let code = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        path.push(code.unwrap_or(*first));
        rest = if code.is_some() { &after[2..] } else { after };
    }
    path
}

/// Takes an image from the clipboard, or says why there is none. This can take a moment.
pub fn from_clipboard(paths: &Paths, drafts: &Drafts) -> Arrived {
    let found = if cfg!(target_os = "macos") {
        from_macos(paths)
    } else {
        from_linux()
    };
    let problem = |problem| Arrived {
        images: Vec::new(),
        problem: Some(problem),
    };
    match found {
        Ok(Clipboard::Files(files)) => match copy(drafts, &files) {
            Pasted::Images(arrived) => arrived,
            Pasted::Text(reason) => problem(reason.unwrap_or_else(|| NOTHING.into())),
        },
        Ok(Clipboard::Image(content)) => {
            match check(content).map(|content: Content| drafts.add(&content, "clipboard")) {
                Ok(Ok(draft)) => Arrived {
                    images: vec![draft],
                    problem: None,
                },
                Ok(Err(error)) => problem(not_copied(&error)),
                Err(error) => problem(error.explain("The image in the clipboard")),
            }
        }
        Ok(Clipboard::Nothing) => problem(NOTHING.into()),
        Err(error) => problem(error),
    }
}

/// This is no mistake, so it is said more quietly.
pub const NOTHING: &str = "There is no image in the clipboard";

#[derive(Debug, PartialEq, Eq)]
enum Clipboard {
    Image(Vec<u8>),
    /// Copied in a file manager.
    Files(Vec<PathBuf>),
    Nothing,
}

const MACOS: &str = include_str!("clipboard_image.js");

fn from_macos(paths: &Paths) -> Result<Clipboard, String> {
    let failed = |reason: String| format!("The clipboard could not be read: {reason}");
    // Only the user can read what is in our directory.
    let target = paths
        .home()
        .join(format!("clipboard-{}.png", std::process::id()));
    let mut command = Command::new("osascript");
    command.args(["-l", "JavaScript", "-e", MACOS]);
    command.arg(&target);
    let output = start::output(&mut command).map_err(|error| failed(error.to_string()))?;
    let image = fs::read(&target);
    let _ = fs::remove_file(&target);
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        return Err(failed(errors.trim().into()));
    }
    if let Ok(image) = image {
        return Ok(Clipboard::Image(image));
    }
    let files = output.stdout.strip_suffix(b"\n").unwrap_or_default();
    let files = files.split(|byte| *byte == 0).filter(|f| !f.is_empty());
    let files = files.map(|file| PathBuf::from(std::ffi::OsString::from_vec(file.to_vec())));
    let files: Vec<_> = files.collect();
    Ok(match files.is_empty() {
        true => Clipboard::Nothing,
        false => Clipboard::Files(files),
    })
}

fn from_linux() -> Result<Clipboard, String> {
    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let mut programs = [
        ("wl-paste", &["--no-newline", "--type"][..], &[][..]),
        (
            "xclip",
            &["-selection", "clipboard", "-target"][..],
            &["-out"][..],
        ),
    ];
    if !is_wayland {
        programs.reverse();
    }
    let mut has_program = false;
    for (program, before, after) in programs {
        for format in ["image/png", "image/jpeg", "image/webp", "image/gif"] {
            let mut command = Command::new(program);
            command.args(before).arg(format).args(after);
            // It is not there, so neither are its other formats.
            let Ok(output) = start::output(&mut command) else {
                break;
            };
            has_program = true;
            if output.status.success() && !output.stdout.is_empty() {
                return Ok(Clipboard::Image(output.stdout));
            }
        }
    }
    match has_program {
        true => Ok(Clipboard::Nothing),
        false => Err(
            "Install wl-paste or xclip to paste an image, or drag its file into the terminal"
                .into(),
        ),
    }
}

/// A temporary directory with a home for Choreographer.
#[cfg(test)]
pub fn temporary() -> (tempfile::TempDir, Paths, Drafts) {
    let temp = tempfile::tempdir().unwrap();
    let paths = Paths::in_directory(temp.path().join("home")).unwrap();
    paths.create().unwrap();
    let drafts = Drafts::new(&paths);
    (temp, paths, drafts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nred";

    #[test]
    fn only_paths_of_images_are_no_text() {
        let (temp, _, drafts) = temporary();
        // macOS puts a narrow space into the names of screenshots.
        for name in ["a.png", "b c.png", "it's.png", "at 9.41\u{202f}AM.png"] {
            fs::write(temp.path().join(name), PNG).unwrap();
        }
        fs::write(temp.path().join("text.png"), "a text").unwrap();
        fs::write(temp.path().join("text.md"), "a text").unwrap();
        let root = temp.path().to_str().unwrap();
        for (text, expected) in [
            ("ROOT/a.png", &["a.png"][..]),
            ("ROOT/a.png \n", &["a.png"]),
            ("ROOT/b\\ c.png ", &["b c.png"]),
            ("ROOT/b c.png", &["b c.png"]),
            ("'ROOT/b c.png'", &["b c.png"]),
            ("\"ROOT/b c.png\"", &["b c.png"]),
            ("'ROOT/it'\\''s.png'", &["it's.png"]),
            ("ROOT/it\\'s.png", &["it's.png"]),
            ("file://ROOT/b%20c.png", &["b c.png"]),
            ("ROOT/at\\ 9.41\u{202f}AM.png", &["at 9.41 AM.png"]),
            ("ROOT/a.png ROOT/b\\ c.png", &["a.png", "b c.png"]),
            ("ROOT/a.png\n'ROOT/b c.png'", &["a.png", "b c.png"]),
            ("Look at ROOT/a.png", &[]),
            ("ROOT/a.png is wrong", &[]),
            ("ROOT/missing.png", &[]),
            ("ROOT/a.png ROOT/missing.png", &[]),
            ("ROOT/text.png", &[]),
            ("ROOT/a.png ROOT/text.md", &[]),
            ("'ROOT/a.png", &[]),
            ("a.png", &[]),
            ("ROOT", &[]),
        ] {
            let text = text.replace("ROOT", root);
            let names: Vec<_> = match may_be_paths(&text).then(|| paste(&drafts, &text)) {
                Some(Pasted::Images(arrived)) => {
                    let images = arrived.images.iter();
                    images.map(|image| image.name().to_owned()).collect()
                }
                _ => Vec::new(),
            };
            assert_eq!(names, expected, "{text}");
        }
        let explained = paste(&drafts, &format!("{root}/text.png"));
        let Pasted::Text(Some(reason)) = explained else {
            panic!("{explained:?}");
        };
        assert!(reason.starts_with("text.png is no PNG"), "{reason}");
        let explained = paste(&drafts, &format!("{root}/text.md"));
        assert_eq!(explained, Pasted::Text(None));
    }
}
