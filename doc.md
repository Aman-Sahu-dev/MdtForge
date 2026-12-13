# MdtForge (`mdt`) — Architecture & Codebase Guide

**mdt** (crate package name `mdtui`, binary `mdt`) is a terminal-based Markdown viewer and editor written in Rust using [Ratatui](https://ratatui.rs/). It provides a collapsible file browser, syntax-highlighted Markdown preview with virtual scrolling, a modal Vim-style editor, split-pane live preview with scroll synchronization, fuzzy file finding, interactive link picking, in-document/file search, piped `stdin` viewing, and live filesystem watching.

---

## 1. Workspace Architecture

The repository is structured as a Cargo workspace (`Cargo.toml` at root with `members = ["apps/*", "crates/*"]`) split into four crates with strict unidirectional dependencies:

```mermaid
flowchart TD
    APP["apps/mdt (mdtui binary)"]
    TUI["crates/mdt-tui (UI rendering)"]
    CORE["crates/mdt-core (App state, input, FS, watcher)"]
    MD["crates/mdt-markdown (Markdown pipeline & palette)"]

    APP --> TUI
    APP --> CORE
    APP --> MD
    TUI --> CORE
    TUI --> MD
    CORE --> MD
```

### Crate Responsibilities

| Crate | Package Name | Responsibility |
|---|---|---|
| `apps/mdt` | `mdtui` | Binary entrypoint (`mdt`), CLI parsing, terminal setup/teardown, advisory lock (`.mdt.lock`), and main event loop; end-to-end integration tests. |
| `crates/mdt-core` | `mdt-core` | Core application state (`App`), state/domain types, event & watcher handlers, Vim-style input handlers, filesystem tree/ops/fuzzy finder, and debounced file watcher. |
| `crates/mdt-tui` | `mdt-tui` | Ratatui rendering layer: layout orchestration, virtual-scrolled preview, live-preview split pane, editor widget, file tree, status bar, welcome screen, and modal overlays. |
| `crates/mdt-markdown` | `mdt-markdown` | Two-phase Markdown-to-Ratatui rendering pipeline (`pulldown-cmark` + `syntect`), span word-wrapping, link extraction/deduplication, and shared semantic color palette. |

---

## 2. Directory Structure & File Roles

### Root Configuration

| File | Role |
|---|---|
| `Cargo.toml` | Workspace manifest (`resolver = "3"`, shared package metadata, `[workspace.dependencies]`, and pedantic `[workspace.lints.clippy]` rules). |
| `clippy.toml` | Clippy configuration (MSRV `1.70` and exemptions). |
| `.rustfmt.toml` | Formatter settings (max line width `100` characters). |
| `CLAUDE.md` | Developer notes, architecture overview, and release process reference. |

---

### `apps/mdt/` — Binary Application (`mdtui`)

```text
apps/mdt/
├── Cargo.toml
├── src/
│   └── main.rs
└── tests/
    ├── common/
    │   └── mod.rs
    └── integration_tests.rs
```

| File | Role |
|---|---|
| `apps/mdt/Cargo.toml` | Defines the `mdt` binary (`src/main.rs`) and pulls in `mdt-core`, `mdt-markdown`, `mdt-tui`, `clap`, `crossterm`, `fs2`, `ratatui`, and `terminal-colorsaurus`. |
| `apps/mdt/src/main.rs` | CLI entrypoint (`Cli`), piped `stdin` detection (`-` or non-TTY), background syntax-highlighter warmup, terminal background color detection, `.mdt.lock` exclusive file lock, panic-safe terminal setup/teardown, and the dirty-flag `run_loop()` (50ms poll, draining `FsEvent`s, 150ms live-preview debounce, and 530ms cursor blink). |
| `apps/mdt/tests/integration_tests.rs` | End-to-end tests driving `App::handle_event` and `mdt_tui::ui::draw` against Ratatui's `TestBackend` (help overlay, search flows, file tree rendering, scrolling, quitting). |
| `apps/mdt/tests/common/mod.rs` | Shared `TempTestDir` fixture helper for integration tests. |

---

### `crates/mdt-core/` — Application State, Input, File System & Watcher

```text
crates/mdt-core/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── test_util.rs
    ├── watcher.rs
    ├── app/
    │   ├── mod.rs
    │   ├── tests.rs
    │   ├── state/
    │   │   ├── mod.rs
    │   │   ├── types.rs
    │   │   ├── substates.rs
    │   │   └── document.rs
    │   ├── handlers/
    │   │   ├── mod.rs
    │   │   ├── event.rs
    │   │   └── watcher.rs
    │   ├── tree/
    │   │   └── mod.rs
    │   └── link_picker/
    │       └── mod.rs
    ├── file_system/
    │   ├── mod.rs
    │   ├── file_ops.rs
    │   ├── file_tree.rs
    │   └── file_finder.rs
    └── input/
        ├── mod.rs
        ├── normal.rs
        ├── editor.rs
        ├── command.rs
        ├── search.rs
        ├── file_ops.rs
        └── mouse.rs
```

#### Crate Root & Shared Infrastructure

| File | Role |
|---|---|
| `crates/mdt-core/Cargo.toml` | Manifest for `mdt-core`; depends on `mdt-markdown`, `ratatui`, `ratatui-textarea`, `tui-tree-widget`, `crossterm`, `notify`, `fuzzy-matcher`, `open`, `anyhow`, `unicode-width`, `unicode-segmentation`. |
| `crates/mdt-core/src/lib.rs` | Exposes `pub mod app`, `pub mod file_system`, `pub mod input`, `pub mod watcher`, and re-exports `file_ops` and `file_tree` at crate root. |
| `crates/mdt-core/src/watcher.rs` | Background filesystem watcher (`spawn_watcher`, `WatcherHandle`, `FsEvent`) using `notify`; coalesces raw events over a 300ms debounce window (handling Vim's write-temp-rename pattern) and filters dotfiles/swap files. |
| `crates/mdt-core/src/test_util.rs` | `#[cfg(test)]` `TempTestDir` helper used by unit tests across `mdt-core`. |

#### `app/` — Core Application State & Lifecycle

| File | Role |
|---|---|
| `app/mod.rs` | Defines `pub struct App`, constructors (`App::new`, `App::from_stdin`), `open_file`, `display_file_path`, `tick_cursor`, `toggle_live_preview`, `toggle_split_orientation`, `update_live_preview`, and re-exports `state` types. |
| `app/tests.rs` | Unit tests for `App` initialization, state transitions, scrolling, `open_file` size checks, live preview toggling, and `stdin` read-only mode. |
| `app/state/mod.rs` | State module facade re-exporting `document`, `substates`, and `types`. |
| `app/state/types.rs` | Domain enums: `AppMode` (`Normal`, `Insert`, `Command`, `Search`), `Focus` (`FileList`, `Preview`), `Overlay` (`None`, `Help`, `LinkPicker`, `FileOp`, `FileFinder`), `FileOp` (`CreateFile`, `CreateDir`, `Rename`, `Delete`, `Move`), and `SplitOrientation` (`Horizontal`, `Vertical`). |
| `app/state/substates.rs` | Feature substates: `SearchState`, `EditorState`, `LinkPickerState`, `FileFinderState`, `CursorState`, and `LivePreviewState` (including source-line mapping for scroll sync). |
| `app/state/document.rs` | `TreeViewState` and `DocumentState` (cached rendered blocks/lines, lowercase search cache, heading line offsets, scroll clamping, and heading jump methods). |
| `app/handlers/mod.rs` | Handlers module declarations (`event`, `watcher`). |
| `app/handlers/event.rs` | `App::handle_event` — global `Ctrl+C` quit and top-level key dispatch by `AppMode` and active `Overlay` (including inline `LinkPicker` and `Help` dismissal). |
| `app/handlers/watcher.rs` | `App::handle_fs_event` — reacts to `FsEvent` variants by auto-reloading previews, warning when an open file changes while the editor is active, updating the file tree, or clearing deleted documents. |
| `app/tree/mod.rs` | `App` tree-mutation helpers (`refresh_tree_add`, `refresh_tree_remove`, `refresh_tree_move`, `relative_path_str`) that update `path_map` in-place without re-scanning the disk. |
| `app/link_picker/mod.rs` | `App::filtered_link_indices` (cached case-insensitive link filtering) and `open_selected_link` (opens URLs on a background thread via `open::that`). |

#### `file_system/` — Tree Building, Pure File Ops & Fuzzy Finder

| File | Role |
|---|---|
| `file_system/mod.rs` | Exposes `file_finder`, `file_ops`, and `file_tree`. |
| `file_system/file_tree.rs` | Directory scanner (`build_tree_items`, max depth 5, `.md`/`.markdown` filtering, directories-first sorting) and `rebuild_tree_from_map`. |
| `file_system/file_ops.rs` | Stateless filesystem helpers (`create_file`, `create_dir`, `delete_entry`, `rename_entry`, `move_entry`) with `..` traversal rejection, canonical root-boundary verification, and `.md` auto-extension. |
| `file_system/file_finder.rs` | `App` methods for the fuzzy file finder overlay (`open_file_finder`, `update_file_finder_results`, `handle_file_finder_key`) powered by `SkimMatcherV2`. |

#### `input/` — Modal Input & Mouse Dispatch (`impl App`)

| File | Role |
|---|---|
| `input/mod.rs` | Declares input sub-modules: `command`, `editor`, `file_ops`, `mouse`, `normal`, `search`. |
| `input/normal.rs` | Normal-mode key handling for `FileList` and `Preview` focus: navigation (`j`/`k`, `gg`/`G`, `Ctrl+d`/`Ctrl+u`, `[`/`]` heading jumps), composed leader chords (`Space+e`, `Space+p`, `Space+s`, `ff`), and mode/overlay entry (`i`/`e`, `:`, `/`, `o`, `?`, `a`/`A`/`d`/`r`/`m`). |
| `input/editor.rs` | Embedded Vim-like editor backed by `ratatui-textarea`: Insert-mode forwarding, editor Normal-mode navigation/actions, `enter_editor`, saving (`save_editor`), reloading (`reload_editor`), exiting, and triggering live-preview debounce on edits. |
| `input/command.rs` | Command-mode (`:`) buffer editing and execution (`:q`, `:q!`, `:w`, `:wq`, `:e`, `:preview`, etc.). |
| `input/search.rs` | Search-mode (`/`) key handling, live file-tree filtering (`update_file_search_filter`), and in-document match search + `n`/`N` cycling. |
| `input/file_ops.rs` | Interactive `FileOp` modal key handling (`handle_file_op_key`, `start_*`, `confirm_file_op`, `cancel_file_op`) connecting UI prompts to `file_system::file_ops` and tree updates. |
| `input/mouse.rs` | Mouse click focus switching and scroll-wheel handling (`handle_mouse`) over `preview_area` and `file_list_area`. |

---

### `crates/mdt-tui/` — Terminal UI Rendering (`mdt-tui`)

```text
crates/mdt-tui/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── test_util.rs
    └── ui/
        ├── mod.rs
        ├── theme.rs
        ├── modal.rs
        ├── status_bar.rs
        ├── file_list.rs
        ├── preview.rs
        ├── editor.rs
        ├── welcome.rs
        ├── help.rs
        ├── link_picker.rs
        ├── file_finder.rs
        └── file_op.rs
```

| File | Role |
|---|---|
| `crates/mdt-tui/Cargo.toml` | Manifest for `mdt-tui`; depends on `mdt-core`, `mdt-markdown`, `ratatui`, `ratatui-textarea`, `tui-tree-widget`, `unicode-width`. |
| `crates/mdt-tui/src/lib.rs` | Exposes `pub mod ui` (and `#[cfg(test)] mod test_util`). |
| `crates/mdt-tui/src/test_util.rs` | `#[cfg(test)]` `TempTestDir` fixture for UI rendering tests. |
| `ui/mod.rs` | Top-level `draw(frame, app)` layout: 1-row top status bar, optional 25% file tree pane + 75% content area (editor + optional horizontal/vertical live preview split, preview pane, or welcome screen), and active `Overlay` modal rendering. |
| `ui/theme.rs` | UI style constants (`MODAL_*`, `SEARCH_MATCH_STYLE`, `HELP_KEY_STYLE`, `HELP_DESC_STYLE`) built from `mdt_markdown::palette`. |
| `ui/modal.rs` | Reusable zone-based modal frame (`centered_rect`, `render_modal_frame`) with title bar, optional search input with blinking cursor, content `Rect`, and bottom shortcut hints. |
| `ui/status_bar.rs` | Top status bar displaying active mode (`NORMAL`/`INSERT`/`COMMAND`/`SEARCH`), `:command` or `/search` prompt, dirty/external-change indicators, file path, scroll percentage, and transient status messages. |
| `ui/file_list.rs` | Renders the collapsible `tui-tree-widget` file tree (or filtered search tree) and records `app.file_list_area` for mouse hit-testing. |
| `ui/preview.rs` | Virtual-scrolled Markdown preview (`draw_preview`), search-match highlighting across spans, automatic width re-wrapping, and scroll-synchronized live preview (`draw_live_preview`). |
| `ui/editor.rs` | Thin wrapper rendering `ratatui_textarea::TextArea` (`draw_editor`). |
| `ui/welcome.rs` | Centered ASCII logo and keybinding cheat sheet shown when no file is open (gracefully degrades for small terminals). |
| `ui/help.rs` | `HELP_KEYS` table and Help modal overlay (`draw_help_overlay`). |
| `ui/link_picker.rs` | Searchable link picker modal (`draw_links_overlay`). |
| `ui/file_finder.rs` | Fuzzy file finder modal (`draw_file_finder_overlay`). |
| `ui/file_op.rs` | Modal prompt for create file/dir, rename, delete confirmation, and move operations (`draw_file_op_overlay`). |

---

### `crates/mdt-markdown/` — Markdown Rendering Pipeline & Palette

```text
crates/mdt-markdown/
├── Cargo.toml
└── src/
    ├── lib.rs
    ├── palette.rs
    └── markdown/
        ├── mod.rs
        ├── blocks.rs
        ├── renderer.rs
        ├── syntax.rs
        ├── wrap.rs
        ├── theme.rs
        ├── test_helpers.rs
        └── tests.rs
```

| File | Role |
|---|---|
| `crates/mdt-markdown/Cargo.toml` | Manifest for `mdt-markdown`; depends on `pulldown-cmark`, `syntect`, `ratatui`, `unicode-width`, `unicode-segmentation`. |
| `crates/mdt-markdown/src/lib.rs` | Exposes `pub mod markdown` and `pub mod palette`. |
| `crates/mdt-markdown/src/palette.rs` | Shared semantic color constants (`FG_*`, `ACCENT_*`, `BORDER`, `SELECTION_*`, `HIGHLIGHT_*`) used by both `mdt-markdown` and `mdt-tui`. |
| `markdown/mod.rs` | Entrypoints for the two-phase pipeline (`render_markdown_blocks`, `render_markdown_blocks_with_source_map`) and `NO_COLOR` fallback handling. |
| `markdown/blocks.rs` | Defines width-independent `RenderedBlock` variants (`StyledLine`, `CodeBlock`, `HorizontalRule`, `BlankLine`, `Table`) and phase-2 `rewrap_blocks()` (word wrapping, code truncation, blockquote bars, table column wrapping). |
| `markdown/renderer.rs` | `pulldown-cmark` event stream state machine (`Renderer`) converting Markdown into `RenderedBlock`s, tracking source byte offsets, and extracting/deduplicating `LinkInfo`s. |
| `markdown/syntax.rs` | `OnceLock`-cached `syntect` `SyntaxSet` and scope-to-ANSI style mapping (`highlight_code`, `prewarm_syntaxes`). |
| `markdown/wrap.rs` | Unicode/grapheme-aware `wrap_spans()` engine preserving Ratatui styles across line breaks. |
| `markdown/theme.rs` | Style constants for headings (`H1`–`H4`), inline formatting, links, blockquotes, code fences, rules, and tables. |
| `markdown/test_helpers.rs` & `markdown/tests.rs` | Unit and width-wrapping integration tests for the Markdown pipeline. |

---

## 3. Core Runtime Flows

### Startup & Main Event Loop (`apps/mdt/src/main.rs`)
1. **CLI & Stdin Detection**: Parses optional `[path]` and `--max-file-size`. If `path == "-"` or stdin is not a TTY, reads piped content into `App::from_stdin(...)` (read-only mode).
2. **Pre-warming & Terminal Query**: Spawns `prewarm_syntaxes()` on a background thread and queries terminal background color via `terminal-colorsaurus` before entering raw mode.
3. **Locking & Watcher (File Mode)**: Acquires an exclusive advisory lock on `<root>/.mdt.lock` (`fs2`) and starts `watcher::spawn_watcher(&app.root_path)`.
4. **Dirty-Flag Loop (`run_loop`)**:
   - Draws via `mdt_tui::ui::draw(f, &mut app)` only when `needs_redraw` is true.
   - Polls `crossterm::event::poll(50ms)` for key press, mouse, and resize events.
   - Drains `FsEvent`s from the watcher channel and dispatches `app.handle_fs_event(...)`.
   - Flushes `app.update_live_preview()` once `live_preview.debounce` reaches `150ms`.
   - Toggles `app.cursor.visible` every `530ms` when a text-input overlay is open.

### Two-Phase Markdown Rendering (`mdt-markdown`)
1. **Phase 1 (`render_markdown_blocks` / `render_markdown_blocks_with_source_map`)**: Runs once when opening a file or updating live preview; parses Markdown with `pulldown-cmark` and syntax-highlights fenced code blocks via `syntect` into width-independent `RenderedBlock`s (and optional block source line offsets).
2. **Phase 2 (`rewrap_blocks`)**: Runs cheaply whenever the terminal/pane width changes; wraps `RenderedBlock`s to the current viewport width into `Vec<Line<'static>>` and builds `block_line_starts` for heading jumps and live-preview scroll sync.

### Input & Overlay Dispatch (`mdt-core`)
- `App::handle_event` checks `Ctrl+C` first, then branches on `AppMode`:
  - `Normal`: If an `Overlay` (`FileOp`, `LinkPicker`, `FileFinder`, `Help`) is active, routes keys to that overlay; otherwise calls `handle_normal_key` (which delegates to `handle_editor_normal_key` if the editor is open).
  - `Insert`: Forwards keys to `ratatui_textarea::TextArea` and schedules live-preview debounce.
  - `Command`: Accumulates `:` commands and executes them on `Enter`.
  - `Search`: Accumulates `/` queries, filtering the file tree live in `FileList` focus or executing document search in `Preview` focus.

---

## 4. Development Commands

```bash
cargo check --workspace --all-targets   # Type-check all crates, binaries, and tests
cargo test --workspace                  # Run all unit and integration tests (300 tests)
cargo fmt --check                       # Verify rustfmt formatting (100-char max width)
cargo fmt                               # Auto-format workspace
cargo run -- [path] [--max-file-size N] # Launch mdt TUI (or pipe markdown via `cat README.md | cargo run`)
```
