//! The previews of images: how large they are, which of them the terminal has, and loading them.
//!
//! Drawing asks for the size of a preview and for its cells, and says which previews are near.
//! After each drawing, [`Previews::settle`] loads what is missing and removes what is far away.
//! An image is only drawn when the terminal has it, and until then its place is free.

use crate::graphics::{self, Pixels, Used};
use choreographer_client::images::Draft;
use choreographer_core::image::{Image, MAX_BYTES};
use image::{DynamicImage, ImageDecoder, ImageReader, Limits, metadata::Orientation};
use ratatui::backend::WindowSize;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Cursor, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

/// The largest preview, in columns and rows.
pub const LARGEST: (u16, u16) = (30, 8);
/// The largest one in the message box, where the text needs the space.
pub const LARGEST_DRAFT: (u16, u16) = (16, 4);
/// The largest one of an image that an agent opened, where other things matter more.
pub const LARGEST_SEEN: (u16, u16) = (20, 5);
/// In a pane that is narrower, there are only names.
const NARROWEST: usize = 4;
/// Larger images show only their name. Photos of phones have up to 48 million pixels.
const MAX_PIXELS: u64 = 50_000_000;
/// The most memory for decoding one image.
const MAX_MEMORY: u64 = 256 * 1024 * 1024;
/// How much of a JPEG is read for its size, which comes after what the camera says about it.
const JPEG_START: u64 = 1024 * 1024;
/// So many images that are not near stay in memory, so that they are back at once after the help.
const KEPT: usize = 20;
/// The usual size of a cell, for terminals that do not tell it.
const CELL: (u16, u16) = (8, 16);

/// The name of the threads that read images. If one of them panics, the TUI goes on.
pub const LOADER: &str = "previews";

/// Whose file a preview shows. They never share anything, also if the files have the same name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Source {
    /// The name of a file in the directory for the images of the project. It comes from the daemon.
    Project(String),
    /// The path of an image that is not sent yet. This client has made it.
    Draft(PathBuf),
    /// The name of a file in the directory for the images that agents opened. It also comes from
    /// the daemon, which removes the file after some time.
    Seen(String),
}

impl Source {
    fn largest(&self) -> (u16, u16) {
        match self {
            Self::Project(_) | Self::Seen(_) => LARGEST,
            Self::Draft(_) => LARGEST_DRAFT,
        }
    }
}

impl From<&Image> for Source {
    fn from(image: &Image) -> Self {
        Self::Project(image.file.clone())
    }
}

impl From<&Draft> for Source {
    fn from(draft: &Draft) -> Self {
        Self::Draft(draft.path().into())
    }
}

/// How large a preview is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fit {
    pub columns: u16,
    pub rows: u16,
    /// In pixels.
    width: u32,
    height: u32,
}

impl Fit {
    /// Makes an image so small that it fits, but never larger than it is.
    fn new(
        (width, height): (u32, u32),
        cell: (u16, u16),
        largest: (u16, u16),
        room: usize,
    ) -> Option<Self> {
        if width == 0 || height == 0 || room < NARROWEST {
            return None;
        }
        let columns = room.min(largest.0.into()) as u16;
        let most = |cells: u16, pixels: u16| f64::from(u32::from(cells) * u32::from(pixels));
        let (right, bottom) = (most(columns, cell.0), most(largest.1, cell.1));
        let scale = (right / f64::from(width)).min(bottom / f64::from(height));
        let scaled = |length: u32| (f64::from(length) * scale.min(1.0)).round().max(1.0) as u32;
        let (width, height) = (scaled(width), scaled(height));
        Some(Self {
            columns: (width.div_ceil(cell.0.into()) as u16).min(columns),
            rows: (height.div_ceil(cell.1.into()) as u16).min(largest.1),
            width,
            height,
        })
    }
}

/// A preview of a file in one size.
type Key = (Source, Fit);

/// Something for the thread that decodes.
#[derive(Debug)]
pub struct Load {
    key: Key,
    path: PathBuf,
    /// Nobody needs it any more when this is gone.
    needed: Weak<()>,
}

/// What the thread has made of it.
#[derive(Debug)]
pub struct Loaded {
    key: Key,
    /// Nothing if the file is damaged or missing.
    pixels: Option<Pixels>,
}

#[derive(Debug)]
enum State {
    /// The other end is in the [`Load`].
    Loading(#[expect(dead_code, reason = "it only has to exist")] Arc<()>),
    Ready(Pixels),
}

#[derive(Debug)]
struct Preview {
    state: State,
    /// Its number in the terminal, if it is there.
    number: Option<u8>,
    /// The last drawing that it was near to.
    seen: u64,
}

#[derive(Debug, Default)]
pub struct Previews {
    is_supported: Cell<bool>,
    /// Where the images of the project are.
    directory: RefCell<Option<PathBuf>>,
    /// Where the images that agents opened in it are.
    seen_directory: RefCell<Option<PathBuf>>,
    /// Whether the file of such an image was missing when it was first needed.
    gone: RefCell<HashMap<String, bool>>,
    cell: Cell<Option<(u16, u16)>>,
    /// The sizes of the images in pixels. Nothing for those that only show their name. A file
    /// never gets another content, so this never changes.
    sizes: RefCell<HashMap<Source, Option<(u32, u32)>>>,
    previews: RefCell<HashMap<Key, Preview>>,
    /// What the current drawing is near to.
    near: RefCell<Vec<Key>>,
    /// Counts the drawings.
    drawing: Cell<u64>,
    used: Used,
}

impl Previews {
    /// The terminal can show images.
    pub fn support(&self) {
        self.is_supported.set(true);
    }

    pub fn open(&self, directory: PathBuf) {
        let is_same = self.directory.borrow().as_ref() == Some(&directory);
        if !is_same {
            self.directory.replace(Some(directory));
            self.sizes.borrow_mut().clear();
        }
    }

    pub fn open_seen(&self, directory: PathBuf) {
        let is_same = self.seen_directory.borrow().as_ref() == Some(&directory);
        if !is_same {
            self.seen_directory.replace(Some(directory));
            self.sizes.borrow_mut().clear();
            self.gone.borrow_mut().clear();
        }
    }

    /// Whether an image that an agent opened is not kept any more.
    pub fn is_gone(&self, file: &str) -> bool {
        if let Some(is_gone) = self.gone.borrow().get(file) {
            return *is_gone;
        }
        let is_gone = path_in(&self.seen_directory, file).is_none();
        self.gone.borrow_mut().insert(file.into(), is_gone);
        is_gone
    }

    /// The file of an image is not there any more.
    pub fn is_missing(&self, source: &Source) {
        self.sizes.borrow_mut().insert(source.clone(), None);
        if let Source::Seen(file) = source {
            self.gone.borrow_mut().insert(file.clone(), true);
        }
    }

    /// For the end, also after a crash.
    pub fn used(&self) -> Used {
        self.used.clone()
    }

    /// Learns the size of a cell, which changes with the size of the font.
    pub fn set_window(&self, window: WindowSize) {
        let (cells, pixels) = (window.columns_rows, window.pixels);
        let width = pixels.width.checked_div(cells.width);
        let height = pixels.height.checked_div(cells.height);
        let cell = width.zip(height).filter(|(x, y)| *x > 0 && *y > 0);
        self.cell.set(cell);
    }

    /// The size of a cell in pixels.
    pub fn cell(&self) -> (u16, u16) {
        self.cell.get().unwrap_or(CELL)
    }

    /// The path of an image of the project.
    pub fn path(&self, file: &str) -> Option<PathBuf> {
        path_in(&self.directory, file)
    }

    pub fn path_of(&self, source: &Source) -> Option<PathBuf> {
        match source {
            Source::Project(file) => self.path(file),
            Source::Seen(file) => path_in(&self.seen_directory, file),
            Source::Draft(path) => path.is_file().then(|| path.clone()),
        }
    }

    /// How large the preview of an image is in a text with this width. Nothing if there is only a
    /// name. This is known before the image is loaded, so that the text does not move. Only the
    /// start of the file is read for it, and only once.
    pub fn fit(&self, source: &Source, room: usize) -> Option<Fit> {
        self.fit_in(source, source.largest(), room)
    }

    /// The same for a preview that is at most so large.
    pub fn fit_in(&self, source: &Source, largest: (u16, u16), room: usize) -> Option<Fit> {
        if !self.is_supported.get() {
            return None;
        }
        let known = self.sizes.borrow().get(source).copied();
        let size = known.unwrap_or_else(|| {
            // A mistake in a decoder ends only this thread, and not the TUI.
            let read = |path: PathBuf| {
                let thread = thread::Builder::new().name(LOADER.into());
                thread.spawn(move || size(&path)).ok()?.join().ok()?
            };
            let size = self.path_of(source).and_then(read);
            self.sizes.borrow_mut().insert(source.clone(), size);
            size
        });
        Fit::new(size?, self.cell(), largest, room)
    }

    pub fn start_frame(&self) {
        self.near.borrow_mut().clear();
    }

    /// The number of a preview that the terminal has.
    pub fn number(&self, source: &Source, fit: Fit) -> Option<u8> {
        let previews = self.previews.borrow();
        previews.get(&(source.clone(), fit))?.number
    }

    /// The preview is visible, or could soon be.
    pub fn is_near(&self, source: &Source, fit: Fit) {
        self.near.borrow_mut().push((source.clone(), fit));
    }

    /// Ends a drawing. Returns what removes the images that are far away now from the terminal, and
    /// what has to be loaded.
    pub fn settle(&self) -> (String, Vec<Load>) {
        let drawing = self.drawing.get() + 1;
        self.drawing.set(drawing);
        let mut previews = self.previews.borrow_mut();
        let mut loads = Vec::new();
        for key in self.near.take() {
            if let Some(preview) = previews.get_mut(&key) {
                preview.seen = drawing;
                continue;
            }
            let Some(path) = self.path_of(&key.0) else {
                // It was there when its size was read.
                self.is_missing(&key.0);
                continue;
            };
            let needed = Arc::new(());
            loads.push(Load {
                key: key.clone(),
                path,
                needed: Arc::downgrade(&needed),
            });
            let preview = Preview {
                state: State::Loading(needed),
                number: None,
                seen: drawing,
            };
            previews.insert(key, preview);
        }
        let mut removed = String::new();
        let far = previews.values_mut().filter(|one| one.seen != drawing);
        for number in far.filter_map(|one| one.number.take()) {
            removed.push_str(&graphics::remove(number));
        }
        let ready = previews.values();
        let ready = ready.filter(|one| one.seen != drawing && matches!(one.state, State::Ready(_)));
        let mut seen: Vec<_> = ready.map(|one| one.seen).collect();
        seen.sort_unstable_by(|a, b| b.cmp(a));
        let oldest = seen.get(KEPT).copied().unwrap_or(0);
        previews.retain(|_, one| {
            one.seen == drawing || (matches!(one.state, State::Ready(_)) && one.seen > oldest)
        });
        (removed, loads)
    }

    pub fn loaded(&self, loaded: Loaded) {
        let mut previews = self.previews.borrow_mut();
        let Some(pixels) = loaded.pixels else {
            previews.remove(&loaded.key);
            self.sizes.borrow_mut().insert(loaded.key.0, None);
            return;
        };
        // It can be far away by now.
        if let Some(preview) = previews.get_mut(&loaded.key) {
            preview.state = State::Ready(pixels);
        }
    }

    /// The next image that is near and that the terminal does not have yet, and a number for it.
    fn waiting(&self) -> Option<(Key, u8)> {
        let previews = self.previews.borrow();
        let drawing = self.drawing.get();
        let mut all = previews.iter();
        let (key, _) = all.find(|(_, one)| {
            one.seen == drawing && one.number.is_none() && matches!(one.state, State::Ready(_))
        })?;
        let mut numbers = graphics::FIRST_PREVIEW..=u8::MAX;
        let is_free = |number: &u8| previews.values().all(|one| one.number != Some(*number));
        Some((key.clone(), numbers.find(is_free)?))
    }

    /// Sends one image to the terminal, because a key should not wait for many of them.
    pub fn send(&self) -> String {
        let Some((key, number)) = self.waiting() else {
            return String::new();
        };
        let mut previews = self.previews.borrow_mut();
        let Some(preview) = previews.get_mut(&key) else {
            return String::new();
        };
        let State::Ready(pixels) = &preview.state else {
            return String::new();
        };
        self.used.add(number);
        preview.number = Some(number);
        graphics::send(number, pixels, key.1.columns, key.1.rows)
    }

    /// The terminal has lost all images, so those that are visible are sent again.
    pub fn lost(&self) {
        for preview in self.previews.borrow_mut().values_mut() {
            preview.number = None;
        }
    }

    /// How long nothing has to be drawn.
    pub fn idle(&self) -> Option<Duration> {
        self.waiting().map(|_| Duration::ZERO)
    }
}

/// The path of an image. Nothing if it is not a file in the directory for images, whatever its name
/// says.
fn path_in(directory: &RefCell<Option<PathBuf>>, file: &str) -> Option<PathBuf> {
    let mut parts = Path::new(file).components();
    let (Some(Component::Normal(name)), None) = (parts.next(), parts.next()) else {
        return None;
    };
    let directory = fs::canonicalize(directory.borrow().as_ref()?).ok()?;
    let path = fs::canonicalize(directory.join(name)).ok()?;
    (path.parent() == Some(&directory) && path.is_file()).then_some(path)
}

/// Starts the thread that decodes one image after the other. It ends with the sender.
pub fn start_loader(report: impl Fn(Loaded) + Send + 'static) -> Sender<Load> {
    let (sender, loads) = channel::<Load>();
    let work = move || {
        for load in loads {
            if load.needed.upgrade().is_some() {
                report(load.run());
            }
        }
    };
    // Without the thread, the places of the previews stay free.
    let _ = thread::Builder::new().name(LOADER.into()).spawn(work);
    sender
}

impl Load {
    fn run(self) -> Loaded {
        let fit = self.key.1;
        // The file can be anything, and a mistake in a decoder must not end the thread.
        let decoded = catch_unwind(AssertUnwindSafe(|| decode(&self.path, fit)));
        Loaded {
            key: self.key,
            pixels: decoded.ok().flatten(),
        }
    }
}

fn is_turned(orientation: Orientation) -> bool {
    use Orientation::{Rotate90, Rotate90FlipH, Rotate270, Rotate270FlipH};
    matches!(
        orientation,
        Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH
    )
}

/// The size of an image as it is shown. Nothing if it is damaged or has too many pixels.
fn size(path: &Path) -> Option<(u32, u32)> {
    let file = File::open(path).ok()?;
    let is_jpeg = path.extension().is_some_and(|ending| ending == "jpg");
    if !is_jpeg {
        return size_of(ImageReader::new(BufReader::new(file)));
    }
    // This decoder reads everything that there is.
    let mut start = Vec::new();
    file.take(JPEG_START).read_to_end(&mut start).ok()?;
    size_of(ImageReader::new(Cursor::new(start)))
}

fn size_of<R: std::io::BufRead + std::io::Seek>(reader: ImageReader<R>) -> Option<(u32, u32)> {
    let mut decoder = reader.with_guessed_format().ok()?.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let orientation = decoder.orientation().ok()?;
    match is_turned(orientation) {
        true => Some((height, width)),
        false => Some((width, height)),
    }
}

/// Decodes and scales an image. Of an animation, this is the first picture.
fn decode(path: &Path, fit: Fit) -> Option<Pixels> {
    if fs::metadata(path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let mut reader = ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return None;
    }
    let orientation = decoder.orientation().ok()?;
    let image = DynamicImage::from_decoder(decoder).ok()?;
    // Turning a small image is less work.
    let (width, height) = match is_turned(orientation) {
        true => (fit.height, fit.width),
        false => (fit.width, fit.height),
    };
    let mut image = match (image.width(), image.height()) == (width, height) {
        true => image,
        false => image.thumbnail_exact(width, height),
    };
    image.apply_orientation(orientation);
    Some(Pixels {
        width: image.width(),
        height: image.height(),
        rgba: image.into_rgba8().into_raw(),
    })
}

#[cfg(test)]
pub mod tests;
