//! Lazy local image decoding for `.crapp` projects.
//!
//! Decoding runs on a worker thread; the Lua-facing cache only records
//! requests and hands back handles. Completed results are polled on the main
//! thread, where the canvas and localized output are available.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use winit::event_loop::EventLoopProxy;

use crate::config;
use crate::menu::UserEvent;

/// A decoded image, kept in straight RGBA8 plus a one-pixel alpha bleed mask.
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub feather: Vec<u8>,
}

impl DecodedImage {
    pub fn byte_len(&self) -> u64 {
        self.rgba.len() as u64 + self.feather.len() as u64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageStatus {
    Loading,
    Ready,
    Error,
}

impl ImageStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Ready => "ready",
            Self::Error => "error",
        }
    }
}

struct ImageEntry {
    handle: u64,
    state: EntryState,
    wanted: bool,
}

enum EntryState {
    Queued,
    Ready(Arc<DecodedImage>),
    Error,
}

struct DecodeJob {
    epoch: u64,
    path: PathBuf,
}

struct DecodeResult {
    epoch: u64,
    path: PathBuf,
    result: Result<Arc<DecodedImage>, String>,
}

/// One completion worth waking the event loop for.
pub struct ImageEvent {
    pub error: Option<String>,
    pub wanted: bool,
}

/// Per-window image registry and worker.
pub struct ImageCache {
    entries: std::collections::HashMap<PathBuf, ImageEntry>,
    handles: std::collections::HashMap<u64, PathBuf>,
    next_handle: u64,
    epoch: u64,
    jobs: Option<Sender<DecodeJob>>,
    results: Option<Receiver<DecodeResult>>,
    wake: Option<EventLoopProxy<UserEvent>>,
    window_key: u64,
    bytes: u64,
    pending_events: Vec<ImageEvent>,
}

impl ImageCache {
    pub fn new(window_key: u64, wake: Option<EventLoopProxy<UserEvent>>) -> Self {
        Self {
            entries: std::collections::HashMap::new(),
            handles: std::collections::HashMap::new(),
            next_handle: 1,
            epoch: 0,
            jobs: None,
            results: None,
            wake,
            window_key,
            bytes: 0,
            pending_events: Vec::new(),
        }
    }

    /// Drop decoded data and invalidate in-flight work. Called for every run
    /// because the project run cache is rebuilt.
    pub fn begin_run(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.entries.clear();
        self.handles.clear();
        self.bytes = 0;
        self.pending_events.clear();
    }

    /// Resolve a script path and return a stable handle. Missing, unsafe, or
    /// unreadable files become immediately visible Error entries.
    pub fn load(
        &mut self,
        raw: &str,
        script_dir: Option<&Path>,
        project_root: Option<&Path>,
    ) -> u64 {
        let resolved = resolve_image_path(raw, script_dir, project_root);
        let handle = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1).max(1);
        match resolved {
            Ok(path) => {
                if let Some(entry) = self.entries.get(&path) {
                    return entry.handle;
                }
                self.entries.insert(
                    path.clone(),
                    ImageEntry {
                        handle,
                        state: EntryState::Queued,
                        wanted: false,
                    },
                );
                self.handles.insert(handle, path.clone());
                self.ensure_worker();
                if let Some(jobs) = &self.jobs {
                    let _ = jobs.send(DecodeJob {
                        epoch: self.epoch,
                        path,
                    });
                }
            }
            Err(message) => {
                let key = PathBuf::from(raw);
                if let Some(entry) = self.entries.get(&key) {
                    return entry.handle;
                }
                self.entries.insert(
                    key.clone(),
                    ImageEntry {
                        handle,
                        state: EntryState::Error,
                        wanted: false,
                    },
                );
                self.handles.insert(handle, key.clone());
                self.pending_events.push(ImageEvent {
                    error: Some(message),
                    wanted: false,
                });
            }
        }
        handle
    }

    fn ensure_worker(&mut self) {
        if self.jobs.is_some() {
            return;
        }
        let (job_tx, job_rx) = mpsc::channel::<DecodeJob>();
        let (result_tx, result_rx) = mpsc::channel::<DecodeResult>();
        let wake = self.wake.clone();
        let window_key = self.window_key;
        let spawned = std::thread::Builder::new()
            .name("crayon-image-decode".to_string())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let result = decode_file(&job.path);
                    let _ = result_tx.send(DecodeResult {
                        epoch: job.epoch,
                        path: job.path,
                        result,
                    });
                    if let Some(wake) = &wake {
                        let _ = wake.send_event(UserEvent::ImageReady { window_key });
                    }
                }
            });
        if spawned.is_ok() {
            self.jobs = Some(job_tx);
            self.results = Some(result_rx);
        }
    }

    pub fn status(&self, handle: u64) -> Option<ImageStatus> {
        let path = self.handles.get(&handle)?;
        let entry = self.entries.get(path)?;
        Some(match entry.state {
            EntryState::Queued => ImageStatus::Loading,
            EntryState::Ready(_) => ImageStatus::Ready,
            EntryState::Error => ImageStatus::Error,
        })
    }

    pub fn size(&self, handle: u64) -> Option<(u32, u32)> {
        let path = self.handles.get(&handle)?;
        match &self.entries.get(path)?.state {
            EntryState::Ready(image) => Some((image.width, image.height)),
            _ => None,
        }
    }

    pub fn image(&self, handle: u64) -> Option<Arc<DecodedImage>> {
        let path = self.handles.get(&handle)?;
        match &self.entries.get(path)?.state {
            EntryState::Ready(image) => Some(image.clone()),
            _ => None,
        }
    }

    pub fn mark_wanted(&mut self, handle: u64) {
        let Some(path) = self.handles.get(&handle) else {
            return;
        };
        if let Some(entry) = self.entries.get_mut(path) {
            entry.wanted = true;
        }
    }

    pub fn unload(&mut self, handle: u64) -> bool {
        let Some(path) = self.handles.remove(&handle) else {
            return false;
        };
        if let Some(entry) = self.entries.remove(&path) {
            if let EntryState::Ready(image) = entry.state {
                self.bytes = self.bytes.saturating_sub(image.byte_len());
            }
        }
        true
    }

    pub fn clear(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.entries.clear();
        self.handles.clear();
        self.bytes = 0;
        self.pending_events.clear();
    }

    /// Drain completed decodes. Call on the main thread before running Lua.
    pub fn poll(&mut self) -> Vec<ImageEvent> {
        let mut events = std::mem::take(&mut self.pending_events);
        let Some(results) = &self.results else {
            return events;
        };
        while let Ok(result) = results.try_recv() {
            if result.epoch != self.epoch {
                continue;
            }
            let Some(entry) = self.entries.get_mut(&result.path) else {
                continue;
            };
            match result.result {
                Ok(image) => {
                    let bytes = image.byte_len();
                    if self.bytes.saturating_add(bytes) > config::IMAGE_CACHE_MAX_BYTES {
                        entry.state = EntryState::Error;
                        events.push(ImageEvent {
                            error: Some("the image cache is full".to_string()),
                            wanted: entry.wanted,
                        });
                        continue;
                    }
                    self.bytes = self.bytes.saturating_add(bytes);
                    entry.state = EntryState::Ready(image);
                    if entry.wanted {
                        entry.wanted = false;
                        events.push(ImageEvent {
                            error: None,
                            wanted: true,
                        });
                    }
                }
                Err(message) => {
                    entry.state = EntryState::Error;
                    events.push(ImageEvent {
                        error: Some(message),
                        wanted: entry.wanted,
                    });
                }
            }
        }
        events
    }
}

/// Shared handles installed into a window's Lua environment.
#[derive(Clone)]
pub struct ImageApiContext {
    pub cache: Rc<RefCell<ImageCache>>,
    pub project_root: Rc<RefCell<Option<PathBuf>>>,
    /// True only for a hosted `.crapp` project with manifest API version 2.
    pub allowed: Rc<Cell<bool>>,
}

/// Resolve a project-local image path. Relative paths first try the entry
/// file's folder, then the project root. Absolute paths are allowed only when
/// they resolve inside the project.
pub fn resolve_image_path(
    raw: &str,
    script_dir: Option<&Path>,
    project_root: Option<&Path>,
) -> Result<PathBuf, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Err("the image path is empty".to_string());
    }
    if raw.contains("://") {
        return Err(format!("'{raw}' is not a local file path"));
    }
    let written = Path::new(raw);
    let mut candidate = if written.is_absolute() {
        Some(written.to_path_buf())
    } else {
        let from_script = script_dir.map(|dir| dir.join(written));
        match from_script {
            Some(path) if path.is_file() => Some(path),
            _ => project_root.map(|root| root.join(written)).or(from_script),
        }
    };
    let Some(path) = candidate.take() else {
        return Err(format!("cannot read '{raw}'"));
    };
    let canonical = canonical_key(&path);
    if let Some(root) = project_root {
        if !crate::storage::is_within(root, &canonical) {
            return Err(format!("'{raw}' is outside the project"));
        }
    } else if let Some(root) = script_dir {
        if !crate::storage::is_within(root, &canonical) {
            return Err(format!("'{raw}' is outside the script folder"));
        }
    }
    if !canonical.is_file() {
        return Err(format!("cannot read '{raw}'"));
    }
    Ok(canonical)
}

fn canonical_key(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| {
        let parent = path
            .parent()
            .and_then(|p| fs::canonicalize(p).ok())
            .unwrap_or_else(|| path.parent().unwrap_or(Path::new("")).to_path_buf());
        parent.join(path.file_name().unwrap_or_default())
    })
}

fn decode_file(path: &Path) -> Result<Arc<DecodedImage>, String> {
    let metadata =
        fs::metadata(path).map_err(|error| format!("cannot read '{}': {error}", path.display()))?;
    if metadata.len() > config::IMAGE_MAX_FILE_BYTES {
        return Err(format!("'{}' is too large", path.display()));
    }
    let bytes =
        fs::read(path).map_err(|error| format!("cannot read '{}': {error}", path.display()))?;
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| format!("cannot decode '{}': {error}", path.display()))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(config::IMAGE_MAX_DIMENSION);
    limits.max_image_height = Some(config::IMAGE_MAX_DIMENSION);
    limits.max_alloc = Some(config::IMAGE_CACHE_MAX_BYTES);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|error| format!("cannot decode '{}': {error}", path.display()))?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return Err(format!("'{}' has no pixels", path.display()));
    }
    if width > config::IMAGE_MAX_DIMENSION
        || height > config::IMAGE_MAX_DIMENSION
        || (width as u64) * (height as u64) > config::IMAGE_MAX_PIXELS
    {
        return Err(format!("'{}' is too large", path.display()));
    }
    let rgba = rgba.into_raw();
    let feather = feather_alpha(&rgba, width, height);
    Ok(Arc::new(DecodedImage {
        width,
        height,
        rgba,
        feather,
    }))
}

/// A one-pixel alpha bleed: keep the center alpha and add a half-strength
/// halo from opaque neighbours, so hard image edges read as stamped ink.
fn feather_alpha(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    let w = width as i32;
    let h = height as i32;
    let mut out = vec![0u8; (width * height) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            let center = rgba[idx * 4 + 3];
            let mut neighbour = 0u8;
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = x + dx;
                let ny = y + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                neighbour = neighbour.max(rgba[((ny * w + nx) as usize) * 4 + 3]);
            }
            let bleed = (neighbour as f32 * config::IMAGE_EDGE_FEATHER) as u8;
            out[idx] = center.max(bleed);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        out
    }

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "crayon-image-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn wait_ready(cache: &mut ImageCache, handle: u64) -> ImageStatus {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let _ = cache.poll();
            let status = cache.status(handle).unwrap();
            if status != ImageStatus::Loading || Instant::now() > deadline {
                return status;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn decodes_a_local_png_and_deduplicates_by_path() {
        let dir = temp_dir("decode");
        let rgba = [
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
        ];
        fs::write(dir.join("pic.png"), png_bytes(2, 2, &rgba)).unwrap();
        let mut cache = ImageCache::new(0, None);
        let first = cache.load("pic.png", Some(&dir), Some(&dir));
        let second = cache.load("pic.png", Some(&dir), Some(&dir));
        assert_eq!(first, second);
        assert_eq!(cache.status(first), Some(ImageStatus::Loading));
        assert_eq!(wait_ready(&mut cache, first), ImageStatus::Ready);
        assert_eq!(cache.size(first), Some((2, 2)));
        let image = cache.image(first).unwrap();
        assert_eq!(&image.rgba[..4], &[255, 0, 0, 255]);
        assert_eq!(image.feather.len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_and_outside_files_become_errors() {
        let root = temp_dir("outside-root");
        let project = root.join("project");
        fs::create_dir_all(&project).unwrap();
        fs::write(root.join("secret.png"), png_bytes(1, 1, &[0, 0, 0, 255])).unwrap();
        let mut cache = ImageCache::new(0, None);
        let missing = cache.load("missing.png", Some(&project), Some(&project));
        assert_eq!(cache.status(missing), Some(ImageStatus::Error));
        assert!(cache.poll().iter().any(|event| event.error.is_some()));

        let outside = cache.load("../secret.png", Some(&project), Some(&project));
        assert_eq!(cache.status(outside), Some(ImageStatus::Error));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn clearing_invalidates_in_flight_results() {
        let dir = temp_dir("clear");
        fs::write(dir.join("pic.png"), png_bytes(1, 1, &[1, 2, 3, 255])).unwrap();
        let mut cache = ImageCache::new(0, None);
        let handle = cache.load("pic.png", Some(&dir), Some(&dir));
        cache.clear();
        assert!(cache.status(handle).is_none());
        std::thread::sleep(Duration::from_millis(100));
        assert!(cache.poll().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
