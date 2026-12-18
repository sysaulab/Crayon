//! The script-settable mouse pointer (`cursor(name)`, API version 2).
//!
//! The Lua function records the requested style in a shared [`CursorState`];
//! the event loop applies it to the window. Only the drawing front uses the
//! script's choice — the editor back always shows its text cursor.

use std::cell::Cell;

use winit::window::CursorIcon;

/// A pointer style a script can request. `Hidden` is the API's `none`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseCursor {
    #[default]
    Default,
    Pointer,
    Text,
    Crosshair,
    Move,
    Wait,
    Progress,
    Help,
    NotAllowed,
    Grab,
    Grabbing,
    EwResize,
    NsResize,
    NeswResize,
    NwseResize,
    ColResize,
    RowResize,
    AllResize,
    Hidden,
}

/// Canonical English names accepted by `cursor(name)`, in documentation order.
pub const CURSOR_NAMES: &[(&str, MouseCursor)] = &[
    ("default", MouseCursor::Default),
    ("pointer", MouseCursor::Pointer),
    ("text", MouseCursor::Text),
    ("crosshair", MouseCursor::Crosshair),
    ("move", MouseCursor::Move),
    ("wait", MouseCursor::Wait),
    ("progress", MouseCursor::Progress),
    ("help", MouseCursor::Help),
    ("notallowed", MouseCursor::NotAllowed),
    ("grab", MouseCursor::Grab),
    ("grabbing", MouseCursor::Grabbing),
    ("ewresize", MouseCursor::EwResize),
    ("nsresize", MouseCursor::NsResize),
    ("neswresize", MouseCursor::NeswResize),
    ("nwseresize", MouseCursor::NwseResize),
    ("colresize", MouseCursor::ColResize),
    ("rowresize", MouseCursor::RowResize),
    ("allresize", MouseCursor::AllResize),
    ("none", MouseCursor::Hidden),
];

impl MouseCursor {
    /// Parse a canonical name (ASCII case-insensitive). Localized scripts keep
    /// canonical value strings, like colors and note names.
    pub fn from_name(name: &str) -> Option<Self> {
        let lower = name.to_ascii_lowercase();
        CURSOR_NAMES
            .iter()
            .find(|(candidate, _)| *candidate == lower)
            .map(|(_, cursor)| *cursor)
    }

    /// The canonical name, for diagnostics and tests.
    #[cfg(test)]
    pub fn name(self) -> &'static str {
        CURSOR_NAMES
            .iter()
            .find(|(_, cursor)| *cursor == self)
            .map(|(name, _)| *name)
            .unwrap_or("default")
    }

    /// The platform cursor to show. `Hidden` still carries a harmless icon; the
    /// caller hides the pointer separately.
    pub fn icon(self) -> CursorIcon {
        match self {
            Self::Default | Self::Hidden => CursorIcon::Default,
            Self::Pointer => CursorIcon::Pointer,
            Self::Text => CursorIcon::Text,
            Self::Crosshair => CursorIcon::Crosshair,
            Self::Move => CursorIcon::Move,
            Self::Wait => CursorIcon::Wait,
            Self::Progress => CursorIcon::Progress,
            Self::Help => CursorIcon::Help,
            Self::NotAllowed => CursorIcon::NotAllowed,
            Self::Grab => CursorIcon::Grab,
            Self::Grabbing => CursorIcon::Grabbing,
            Self::EwResize => CursorIcon::EwResize,
            Self::NsResize => CursorIcon::NsResize,
            Self::NeswResize => CursorIcon::NeswResize,
            Self::NwseResize => CursorIcon::NwseResize,
            Self::ColResize => CursorIcon::ColResize,
            Self::RowResize => CursorIcon::RowResize,
            // macOS renders `AllResize` as the plain arrow; the four-arrow
            // scroll cursor is the closest style it implements.
            Self::AllResize => CursorIcon::AllScroll,
        }
    }

    /// False only for `none`.
    pub fn visible(self) -> bool {
        self != Self::Hidden
    }
}

/// The pointer requested by the running script, shared between the Lua closure
/// and the window state. `dirty` tells the event loop to apply a change.
#[derive(Debug, Default)]
pub struct CursorState {
    want: Cell<MouseCursor>,
    dirty: Cell<bool>,
}

impl CursorState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a new request (and mark it for application).
    pub fn request(&self, cursor: MouseCursor) {
        if self.want.get() != cursor {
            self.want.set(cursor);
            self.dirty.set(true);
        }
    }

    /// Restore the default arrow (a new run starts here).
    pub fn reset(&self) {
        self.request(MouseCursor::Default);
    }

    pub fn want(&self) -> MouseCursor {
        self.want.get()
    }

    /// True once after a change, so the window applies it only then.
    pub fn take_dirty(&self) -> bool {
        self.dirty.replace(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_name_parses_and_round_trips() {
        for (name, cursor) in CURSOR_NAMES {
            assert_eq!(MouseCursor::from_name(name), Some(*cursor), "{name}");
            assert_eq!(cursor.name(), *name);
        }
    }

    #[test]
    fn names_are_case_insensitive_and_unknown_names_fail() {
        assert_eq!(
            MouseCursor::from_name("Pointer"),
            Some(MouseCursor::Pointer)
        );
        assert_eq!(
            MouseCursor::from_name("EWRESIZE"),
            Some(MouseCursor::EwResize)
        );
        assert_eq!(MouseCursor::from_name(""), None);
        assert_eq!(MouseCursor::from_name(" pointer"), None);
        assert_eq!(MouseCursor::from_name("blurple"), None);
    }

    #[test]
    fn none_hides_and_other_icons_are_visible() {
        assert!(!MouseCursor::Hidden.visible());
        assert!(MouseCursor::Default.visible());
        assert_eq!(MouseCursor::Hidden.icon(), CursorIcon::Default);
        assert_eq!(MouseCursor::AllResize.icon(), CursorIcon::AllScroll);
        assert_eq!(MouseCursor::Pointer.icon(), CursorIcon::Pointer);
    }

    #[test]
    fn requests_are_dirty_once_and_reset_restores_default() {
        let state = CursorState::new();
        assert!(!state.take_dirty());
        state.request(MouseCursor::Text);
        assert_eq!(state.want(), MouseCursor::Text);
        assert!(state.take_dirty());
        assert!(!state.take_dirty());
        // Re-requesting the same style is not a change.
        state.request(MouseCursor::Text);
        assert!(!state.take_dirty());
        state.reset();
        assert_eq!(state.want(), MouseCursor::Default);
        assert!(state.take_dirty());
    }
}
