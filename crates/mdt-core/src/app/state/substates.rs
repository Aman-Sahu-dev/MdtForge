//! Small state structs: search, editor, link picker, cursor.

use std::time::Instant;

use mdt_markdown::markdown::RenderedBlock;
use ratatui::text::Line;
use ratatui_textarea::TextArea;

use super::types::SplitOrientation;

/// Search-related state (both file search and in-document search).
#[derive(Default)]
pub struct SearchState {
    pub active: bool,
    pub query: String,
    pub matches: Vec<usize>,
    pub current: usize,
}

/// Editor (TextArea) state.
#[derive(Default)]
pub struct EditorState {
    pub textarea: Option<TextArea<'static>>,
    pub is_dirty: bool,
    pub external_change_detected: bool,
}

/// Link picker overlay state.
#[derive(Default)]
pub struct LinkPickerState {
    pub selected: usize,
    pub search_query: String,
    pub cached_indices: Vec<usize>,
    pub cached_query: String,
    pub cached_count: usize,
}

/// File finder overlay state.
#[derive(Default)]
pub struct FileFinderState {
    pub query: String,
    pub selected: usize,
    pub results: Vec<(String, std::path::PathBuf)>,
}

/// Cursor blink state for overlays with text input.
pub struct CursorState {
    pub visible: bool,
    pub last_toggle: Instant,
}

/// Live preview state for split-pane editing.
#[derive(Default)]
pub struct LivePreviewState {
    pub enabled: bool,
    pub orientation: SplitOrientation,
    pub debounce: Option<Instant>,
    pub rendered_lines: Vec<Line<'static>>,
    pub rendered_blocks: Vec<RenderedBlock>,
    pub scroll_offset: usize,
    pub viewport_width: usize,
    /// Per-block starting rendered line (from `rewrap_blocks`).
    pub block_line_starts: Vec<usize>,
    /// Per-block starting source line (0-based, from offset tracking).
    pub block_source_lines: Vec<usize>,
    /// Editor inner height (lines visible without scrolling). Set during draw.
    pub editor_inner_height: usize,
    /// Estimated editor viewport scroll top (tracks when editor actually scrolls).
    pub estimated_scroll_top: usize,
}
