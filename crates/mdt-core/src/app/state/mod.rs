//! Application state structs and domain types.

pub mod document;
pub mod substates;
pub mod types;

pub use document::{DocumentState, TreeViewState};
pub use substates::{
    CursorState, EditorState, FileFinderState, LinkPickerState, LivePreviewState, SearchState,
};
pub use types::{AppMode, FileOp, Focus, Overlay, SplitOrientation};
