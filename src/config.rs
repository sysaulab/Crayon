//! Central configuration — every tunable "knob" lives here.
//!
//! Nothing in this module changes runtime state by itself; other modules read
//! these constants. Keeping them together makes it easy to retune the look
//! (paper, brush, opacity), the defaults (window/canvas size, music volume)
//! and the animation pacing without hunting through the codebase.
//!
//! Some defaults are also printed by `help.rs` and documented in `API.md`;
//! update those strings when a user-visible default changes.

// ─────────────────────────────────────────────────────────────────────────
// Window
// ─────────────────────────────────────────────────────────────────────────

/// Title shown in the window title bar.
pub const WINDOW_TITLE: &str = "Crayon";

/// Smallest logical window size (in points) to keep the window usable when
/// the canvas resolution would otherwise produce a tiny window.
pub const MIN_WINDOW_WIDTH: u32 = 800;
pub const MIN_WINDOW_HEIGHT: u32 = 600;

/// Largest fraction of the monitor's size the window may occupy. The window
/// is shrunk to fit when a high internal resolution would overflow the screen.
pub const MAX_WINDOW_SCREEN_FRACTION: f64 = 0.9;

/// Colour of the letterbox bars around the canvas ([r, g, b], 0.0..=1.0).
pub const LETTERBOX_COLOR: [f64; 3] = [0.0, 0.0, 0.0];

/// Maximum number of frames the surface may queue.
pub const MAX_FRAME_LATENCY: u32 = 2;

// ─────────────────────────────────────────────────────────────────────────
// Canvas
// ─────────────────────────────────────────────────────────────────────────

/// Internal canvas resolution in **physical pixels** (not logical points).
/// The window is sized so this resolution is displayed 1:1 on the current
/// display when it fits, bounded by the window minimum and monitor fraction
/// above. The drawing front keeps this fixed canvas and is scaled to fit the
/// window; the editor on the back is sized to the window's physical pixels.
pub const DEFAULT_CANVAS_WIDTH: u32 = 1600;
pub const DEFAULT_CANVAS_HEIGHT: u32 = 1200;

/// Smallest allowed canvas dimension (`canvas.reset`).
pub const MIN_CANVAS_DIMENSION: u32 = 1;

/// Largest allowed canvas dimension (`canvas.reset`).
///
/// This bounds both the CPU-side canvas/paper buffers and the GPU texture size.
/// It is deliberately below the default wgpu 2D texture limit (8192) so the
/// app never asks the device for an invalid texture, and small enough that a
/// malicious or mistaken script cannot exhaust memory by resizing the canvas.
pub const MAX_CANVAS_DIMENSION: u32 = 4096;

/// Clamp a requested canvas dimension into the supported range.
pub fn clamp_canvas_dimension(value: u32) -> u32 {
    value.clamp(MIN_CANVAS_DIMENSION, MAX_CANVAS_DIMENSION)
}

// ─────────────────────────────────────────────────────────────────────────
// Images
// ─────────────────────────────────────────────────────────────────────────

/// Largest decodable image edge. Keep this aligned with the canvas texture
/// limit; images are composited into the same CPU canvas.
pub const IMAGE_MAX_DIMENSION: u32 = 4096;

/// Largest decoded pixel count (4096 × 4096).
pub const IMAGE_MAX_PIXELS: u64 = 16_777_216;

/// Largest image file read from the project.
pub const IMAGE_MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Upper bound on decoded RGBA data held by one window's image cache.
pub const IMAGE_CACHE_MAX_BYTES: u64 = 256 * 1024 * 1024;

/// Default opacity of a stamped image. A little transparency leaves the
/// crayon work underneath faintly visible.
pub const IMAGE_STAMP_OPACITY: f32 = 0.92;

/// One-pixel alpha feather target for the stamp/bleed edge.
pub const IMAGE_EDGE_FEATHER: f32 = 0.5;

/// Size used for a missing-image placeholder when no target size is known.
pub const IMAGE_PLACEHOLDER_SIZE: u32 = 128;

// ─────────────────────────────────────────────────────────────────────────
// Pen / brush / opacity
// ─────────────────────────────────────────────────────────────────────────

/// Brush radius used by a fresh `Pen`, and the allowed range.
pub const DEFAULT_PEN_RADIUS: i32 = 4;
pub const MIN_PEN_RADIUS: i32 = 1;
pub const MAX_PEN_RADIUS: i32 = 24;

/// Target coverage (0.0..=1.0) a stroke reaches after overlapping stamps.
/// A single stamp is deliberately faint so strokes build up gradually.
pub const PEN_OPACITY: f64 = 0.85;

/// Opacity (0.0..=1.0) of the smooth disc drawn by `dot` / `plot` and of a
/// single `stamp_solid` call.
pub const DOT_OPACITY: f32 = 0.85;

/// Opacity (0.0..=1.0) of filled shapes (`fullrectangle`, `fullcircle`,
/// `fullarc`, `floodfill`). 1.0 means fully opaque.
pub const FILL_OPACITY: f32 = 1.0;

/// Width, in pixels, of the brush's soft edge.
pub const BRUSH_FEATHER: f32 = 1.5;

/// Feather for the solid dot, as a fraction of the radius (capped by
/// [`BRUSH_FEATHER`]).
pub const SOLID_FEATHER_RATIO: f32 = 0.5;

/// Waxy grain range: alpha multiplier = MIN + RANGE * noise (0.0..=1.0).
pub const BRUSH_GRAIN_MIN: f32 = 0.55;
pub const BRUSH_GRAIN_RANGE: f32 = 0.45;

/// Seed for the deterministic brush grain.
pub const BRUSH_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

// ─────────────────────────────────────────────────────────────────────────
// Paper
// ─────────────────────────────────────────────────────────────────────────

/// Seed for the deterministic paper texture.
pub const PAPER_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

/// Parameters describing one paper texture style.
pub struct PaperProfile {
    /// Overall brightness multiplier applied after shading (1.0 = as is).
    pub brightness: f32,
    /// Base brightness and the ranges for highlights / shadows.
    pub base_brightness: f32,
    pub highlight_range: f32,
    pub shadow_range: f32,
    /// Warm tint: how far green and blue sit below red (0..=255).
    pub tint_green: i32,
    pub tint_blue: i32,

    /// One fiber for roughly this many pixels, bounded by min/max fibers.
    pub fiber_density_divisor: u32,
    pub min_fibers: usize,
    pub max_fibers: usize,
    /// Fiber length = MIN + RANGE * rand². Most marks are short; a few are long.
    pub fiber_min_length: f32,
    pub fiber_length_range: f32,
    /// Peak-to-peak brightness swing of a fiber before accumulation.
    pub fiber_strength: f32,
    /// Accumulated fiber value is clamped to ±this.
    pub fiber_clamp: f32,

    /// Mottle noise octaves: `(scale_pixels, amplitude, seed_xor)`.
    pub noise_octaves: [(f32, f32, u64); 4],
}

/// The warm, visibly textured paper (`--paper parchment`).
pub const PARCHMENT_PAPER: PaperProfile = PaperProfile {
    brightness: 1.0,
    base_brightness: 228.0,
    highlight_range: 27.0,
    shadow_range: 58.0,
    tint_green: 2,
    tint_blue: 5,
    fiber_density_divisor: 9,
    min_fibers: 20_000,
    max_fibers: 240_000,
    fiber_min_length: 3.0,
    fiber_length_range: 60.0,
    fiber_strength: 48.0,
    fiber_clamp: 256.0,
    noise_octaves: [
        (60.0, 10.0, 0x0000),
        (20.0, 10.0, 0x009e),
        (7.0, 8.0, 0x00a5),
        (3.0, 5.0, 0x003c),
    ],
};

/// A gentler texture that stays close to white. This is the default when
/// `--paper` is omitted.
pub const SUBTLE_PAPER: PaperProfile = PaperProfile {
    brightness: 1.0,
    base_brightness: 246.0,
    highlight_range: 7.0,
    shadow_range: 12.0,
    tint_green: 1,
    tint_blue: 2,
    fiber_density_divisor: 18,
    min_fibers: 10_000,
    max_fibers: 120_000,
    fiber_min_length: 3.0,
    fiber_length_range: 40.0,
    fiber_strength: 16.0,
    fiber_clamp: 128.0,
    noise_octaves: [
        (60.0, 4.0, 0x0000),
        (20.0, 4.0, 0x009e),
        (7.0, 3.0, 0x00a5),
        (3.0, 2.0, 0x003c),
    ],
};

/// Sky colour used by the ignored `dump_paper_preview` test when compositing
/// the paper the way the shader does.
#[allow(dead_code)] // test-only knob
pub const PAPER_PREVIEW_SKY: [u32; 3] = [135, 206, 235];

// ─────────────────────────────────────────────────────────────────────────
// Text
// ─────────────────────────────────────────────────────────────────────────

/// Default font size and the allowed range, in pixels.
pub const TEXT_DEFAULT_SIZE: f32 = 18.0;
pub const TEXT_MIN_SIZE: f32 = 6.0;
pub const TEXT_MAX_SIZE: f32 = 256.0;

/// Variable-font weight axis (`wght`) and its range.
pub const TEXT_DEFAULT_WEIGHT: f32 = 400.0;
pub const TEXT_MIN_WEIGHT: f32 = 100.0;
pub const TEXT_MAX_WEIGHT: f32 = 900.0;

/// Variable-font width axis (`wdth`) and its range.
pub const TEXT_DEFAULT_WIDTH: f32 = 100.0;
pub const TEXT_MIN_WIDTH: f32 = 62.5;
pub const TEXT_MAX_WIDTH: f32 = 100.0;

/// Line-height multiplier and its range.
pub const TEXT_DEFAULT_LINE_HEIGHT: f32 = 1.25;
pub const TEXT_MIN_LINE_HEIGHT: f32 = 0.5;
pub const TEXT_MAX_LINE_HEIGHT: f32 = 4.0;

/// Extra spacing between glyphs, in pixels.
pub const TEXT_DEFAULT_LETTER_SPACING: f32 = 0.0;
pub const TEXT_MIN_LETTER_SPACING: f32 = -10.0;
pub const TEXT_MAX_LETTER_SPACING: f32 = 50.0;

/// Terminal cursor start position (top-left anchor).
pub const TEXT_MARGIN_X: f32 = 16.0;
pub const TEXT_MARGIN_Y: f32 = 16.0;

/// Synthetic oblique angle for italic text, in degrees.
pub const TEXT_ITALIC_SKEW_DEGREES: f32 = 12.0;

/// Distance below the baseline and thickness for underlined text.
pub const TEXT_UNDERLINE_OFFSET: f32 = 2.0;

/// Maximum number of rasterized primary-font glyphs kept in the cache.
pub const TEXT_GLYPH_CACHE_MAX: usize = 4096;

/// Maximum number of rasterized CJK fallback glyphs kept in the fallback cache.
pub const TEXT_FALLBACK_GLYPH_CACHE_MAX: usize = 4096;

/// Color-emoji caches and rasterization limits.
pub const EMOJI_COLOR_GLYPH_CACHE_MAX: usize = 256;
pub const EMOJI_COLOR_CACHE_MAX_BYTES: usize = 8 * 1024 * 1024;
pub const EMOJI_SHAPED_RUN_CACHE_MAX: usize = 512;
pub const EMOJI_OUTLINE_CACHE_MAX: usize = 1024;
pub const EMOJI_MAX_RASTER_DIMENSION: u32 = 2048;
pub const EMOJI_LAYER_DEPTH_MAX: usize = 16;
pub const EMOJI_RASTER_PADDING: i32 = 1;

/// Maximum number of characters accepted by one text call (`drawtext` and the
/// `text.*` functions). Keeps a single call from blocking the event loop for an
/// unbounded amount of time.
pub const MAX_TEXT_CHARS_PER_CALL: usize = 10_000;

// ─────────────────────────────────────────────────────────────────────────
// Script execution watchdog
// ─────────────────────────────────────────────────────────────────────────

/// Longest time one Lua entry may run before the watchdog aborts it. An entry
/// is one coroutine resume (`flip()` ends it by yielding) or one menu callback.
/// Animated scripts get a fresh budget every frame; a loop that never yields
/// is stopped with an error instead of freezing the app.
pub const SCRIPT_TIMEOUT_MS: u64 = 2_000;

/// VM instructions between watchdog clock checks. One Rust callback per N
/// instructions keeps the overhead negligible while bounding overshoot past
/// the deadline to a few milliseconds. Must be greater than zero.
pub const SCRIPT_WATCHDOG_INSTRUCTIONS: u32 = 100_000;

/// Most `timers.*` callbacks one window may hold at once. Each callback owns a
/// Lua registry value, so this also bounds that memory.
pub const MAX_TIMERS_PER_WINDOW: usize = 256;

/// Longest delay or repeating interval accepted by `timers.*`, in seconds.
pub const MAX_TIMER_SECONDS: f64 = 86_400.0;

/// Longest single `wait()` accepted, in seconds.
pub const MAX_WAIT_SECONDS: f64 = 86_400.0;

// ─────────────────────────────────────────────────────────────────────────
// Pacing / animation speed
// ─────────────────────────────────────────────────────────────────────────

/// Default animation speed (0 = instant, 10 = very slow).
pub const DEFAULT_SPEED: u8 = 6;
pub const MAX_SPEED: u8 = 10;

/// Stamps allowed per frame at speeds 1..=10 (index = speed - 1).
pub const SPEED_BUDGETS: [u32; 10] = [5000, 2000, 800, 300, 120, 50, 20, 8, 3, 1];

/// At speed 0, work is released in slices of this many milliseconds.
pub const INSTANT_FRAME_BUDGET_MS: u64 = 8;

/// Flipbook frame rate.
pub const DEFAULT_FPS: u32 = 24;
pub const MIN_FPS: u32 = 1;
pub const MAX_FPS: u32 = 240;

// ── Editor back page ────────────────────────────────────────────────────

/// Font size of the code on the back of the page, in canvas pixels.
pub const EDITOR_FONT_SIZE: f32 = 26.0;
/// Line-height multiplier for code.
pub const EDITOR_LINE_HEIGHT: f32 = 1.3;
/// Font size of the header strip.
pub const EDITOR_SMALL_FONT_SIZE: f32 = 19.0;
/// Outer margin of the editor page.
pub const EDITOR_MARGIN: f32 = 24.0;
/// Height of the title strip at the top.
pub const EDITOR_HEADER_HEIGHT: f32 = 56.0;
/// Minimum leading comment-block length that is foldable.
pub const EDITOR_HEADER_FOLD_MIN_LINES: usize = 3;
/// Height of the in-editor Find bar under the header.
pub const EDITOR_FIND_BAR_HEIGHT: f32 = 40.0;
/// Height of the two-row Find & Replace bar under the header.
pub const EDITOR_REPLACE_BAR_HEIGHT: f32 = 80.0;
/// Page inset below the code area (or the bottom error panel).
pub const EDITOR_BOTTOM_INSET: f32 = 8.0;
/// Gap between the code area and the bottom error panel.
pub const EDITOR_PANEL_GAP: f32 = 8.0;
/// Largest fraction of the editor height the bottom error panel may use.
pub const EDITOR_GLOBAL_PANEL_MAX_FRACTION: f32 = 0.5;
/// Inset of the error panel's own scrollbar from its right edge.
pub const EDITOR_PANEL_SCROLLBAR_INSET: f32 = 4.0;
/// Caret blink period.
pub const EDITOR_CARET_BLINK_MS: u64 = 530;
/// Vertical padding above and below the error panels.
pub const EDITOR_ERROR_PANEL_PAD_Y: f32 = 6.0;
/// Width of the left accent rule on the error panels.
pub const EDITOR_ERROR_PANEL_ACCENT: f32 = 3.0;
/// Duration the inline error panel tints after its text is copied.
pub const EDITOR_ERROR_PANEL_COPY_FLASH_MS: u64 = 220;
/// Lines scrolled per wheel notch (line-based wheel devices).
pub const EDITOR_WHEEL_LINES_PER_NOTCH: f32 = 3.0;
/// Duration of eased editor scrolling (wheel, pages, caret follow).
pub const EDITOR_SCROLL_ANIM_MS: u64 = 150;
/// Frame interval while an eased scroll is running.
pub const EDITOR_SCROLL_FRAME_MS: u64 = 16;
/// Distances below this settle immediately instead of animating.
pub const EDITOR_SCROLL_SNAP_PX: f32 = 0.5;
/// Jumps larger than this many view heights snap instead of animating.
pub const EDITOR_SCROLL_INSTANT_VIEWS: f32 = 1.5;
/// Width of the editor scrollbar thumb/track.
pub const EDITOR_SCROLLBAR_WIDTH: f32 = 6.0;
/// Extra click tolerance around the scrollbar.
pub const EDITOR_SCROLLBAR_HIT_PAD: f32 = 4.0;
/// Distance from the right edge of the editor to the scrollbar.
pub const EDITOR_SCROLLBAR_INSET: f32 = 10.0;
/// Smallest drawn scrollbar thumb, so short files remain grabbable.
pub const EDITOR_SCROLLBAR_MIN_THUMB: f32 = 24.0;
/// Width reserved on the right of the code area for the scrollbar.
pub const EDITOR_SCROLLBAR_LANE: f32 = 12.0;
/// Duration of the front/back page flip.
pub const FLIP_DURATION_MS: u64 = 450;

// ── Project tree panel ──────────────────────────────────────────────────

/// Default width of the project tree on the editor's left side.
pub const PROJECT_PANEL_WIDTH: f32 = 360.0;
/// Narrowest usable tree panel.
pub const PROJECT_PANEL_MIN_WIDTH: f32 = 240.0;
/// Largest fraction of the window the tree may occupy.
pub const PROJECT_PANEL_MAX_FRACTION: f32 = 0.6;
/// Below this window width the tree auto-collapses.
pub const PROJECT_PANEL_MIN_WINDOW_WIDTH: f32 = 700.0;
/// Height of one tree row.
pub const PROJECT_PANEL_ROW_HEIGHT: f32 = 52.0;
/// Details-form row height and text size.
pub const PROJECT_DETAILS_ROW_HEIGHT: f32 = 54.0;
pub const PROJECT_DETAILS_FONT: f32 = 24.0;
pub const PROJECT_DETAILS_SMALL: f32 = 16.0;
/// Indentation per tree depth level.
pub const PROJECT_PANEL_INDENT: f32 = 20.0;
/// Height of the panel's own header (title, tabs, toolbar).
pub const PROJECT_PANEL_HEADER_HEIGHT: f32 = 92.0;
/// Width of the divider between the tree and the editing surface.
pub const PROJECT_DIVIDER_WIDTH: f32 = 2.0;
/// Hit padding on each side of the panel divider for dragging it.
pub const PROJECT_DIVIDER_HIT_PAD: f32 = 6.0;
/// Context-menu item height and text size.
pub const PROJECT_PANEL_MENU_ITEM_HEIGHT: f32 = 50.0;
pub const PROJECT_PANEL_MENU_FONT: f32 = 22.0;

// ── Output error log ────────────────────────────────────────────────────

/// Maximum number of recent errors retained for the editor's bottom panel.
pub const OUTPUT_MAX_ERRORS: usize = 32;

// ─────────────────────────────────────────────────────────────────────────
// Audio
// ─────────────────────────────────────────────────────────────────────────

/// Synthesis sample rate and render chunk size (in frames).
pub const AUDIO_SAMPLE_RATE: u32 = 44100;
pub const AUDIO_CHUNK_FRAMES: usize = 512;

/// Master volume sliders in the Settings window (multiply script volumes).
pub const DEFAULT_MASTER_VOLUME: f32 = 1.0;
pub const MIN_MASTER_VOLUME: f32 = 0.0;
pub const MAX_MASTER_VOLUME: f32 = 1.0;

/// Defaults for a newly loaded MIDI song.
pub const DEFAULT_MUSIC_VOLUME: f32 = 0.7;
pub const DEFAULT_MUSIC_LOOP: bool = true;
pub const DEFAULT_MUSIC_TEMPO: f32 = 1.0;

/// MIDI renderer master volume. `rustysynth` defaults its synthesizer to 0.5
/// for headroom, which made songs play at half the level of `playnote` and
/// samples even at 100% volume. Crayon applies its own script and master
/// volumes on top of the rendered signal, so the synth renders at unity.
pub const MIDI_MASTER_VOLUME: f32 = 1.0;

/// Tempo multiplier range for MIDI playback.
pub const MIN_TEMPO: f32 = 0.25;
pub const MAX_TEMPO: f32 = 4.0;

/// Default volume / pitch for sample and note playback.
pub const DEFAULT_SOUND_VOLUME: f32 = 1.0;
pub const DEFAULT_SOUND_PITCH: f32 = 1.0;

/// Volume range for samples and MIDI music.
pub const MIN_SOUND_VOLUME: f32 = 0.0;
pub const MAX_SOUND_VOLUME: f32 = 2.0;

/// Pitch (speed) range for samples.
pub const MIN_SOUND_PITCH: f32 = 0.1;
pub const MAX_SOUND_PITCH: f32 = 8.0;

/// Maximum number of bytes read for a sample or a MIDI song. Files larger than
/// this (and non-regular files such as `/dev/zero`) are rejected before any
/// unbounded read can happen.
pub const MAX_SOUND_FILE_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_MUSIC_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// Duration range for `playnote`, and its default.
pub const MIN_NOTE_DURATION: f32 = 0.05;
pub const MAX_NOTE_DURATION: f32 = 5.0;
pub const DEFAULT_NOTE_DURATION: f32 = 0.3;

/// Default attack time, in seconds, for the `playnote` envelope. API version 2
/// scripts can override it (and the release) per note.
pub const NOTE_ATTACK: f32 = 0.01;

/// Maximum `playnote` volume (values above 1.0 would clip).
pub const MAX_NOTE_VOLUME: f32 = 1.0;

/// Concert A (Hz), MIDI note number of A4, and the octave used when a note
/// name has no octave (e.g. `"C"` -> C4).
pub const CONCERT_A: f32 = 440.0;
pub const MIDI_A4: i32 = 69;
pub const DEFAULT_NOTE_OCTAVE: i32 = 4;

// ─────────────────────────────────────────────────────────────────────────
// Drawing geometry
// ─────────────────────────────────────────────────────────────────────────

/// Number of line segments used to approximate a circle: at least
/// `MIN_CIRCLE_SEGMENTS`, else `radius * CIRCLE_SEGMENTS_PER_RADIUS`, capped
/// at `MAX_CIRCLE_SEGMENTS` so a huge radius cannot ask for billions of steps.
pub const CIRCLE_SEGMENTS_PER_RADIUS: f64 = 4.0;
pub const MIN_CIRCLE_SEGMENTS: f64 = 16.0;
pub const MAX_CIRCLE_SEGMENTS: f64 = 4096.0;

/// Same for arcs, using the arc span and clamped to a maximum.
pub const ARC_SEGMENTS_PER_RADIUS: f64 = 4.0;
pub const MIN_ARC_SEGMENTS: f64 = 8.0;
pub const MAX_ARC_SEGMENTS: f64 = 256.0;

/// Colour distance tolerance (per channel sum) for `floodfill`.
pub const FLOOD_FILL_TOLERANCE: i32 = 40;

/// Largest magnitude accepted for drawing coordinates and radii. Anything
/// larger is rejected by the API; the drawing routines also clip segments and
/// filled shapes to the canvas so their work is bounded by the canvas size.
pub const MAX_DRAW_COORD: f64 = 1_000_000_000.0;

/// Maximum bytes loaded from a per-script settings file.
pub const MAX_SETTINGS_FILE_BYTES: u64 = 1024 * 1024;

/// Maximum nesting depth accepted when converting settings to and from TOML.
pub const MAX_SETTINGS_DEPTH: usize = 64;
