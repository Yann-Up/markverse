# Changelog

## Unreleased

- Rename the project from MarkGo to **MarkVerse** (*Write like poetry. Save as plain text.* / *落笔如诗，存稿如初。*) with read-only fallback migration for legacy `MarkGo` preferences and recovery drafts.
- Introduce a pure-Rust ProseMirror-style `rich_editor` engine with live visual editing, inline-editable Markdown tables, Callouts, syntax-highlighted code cards (`syntect`), selection bubble menu, block drag handles, Focus/Typewriter modes, command palette and themed HTML export.
- Decouple appearance mode (`Light` / `Dark` / `System`) from 8 paired Light + Dark editorial theme families (16 WCAG-verified palettes) with miniature workbench split-preview cards and backward-compatible legacy theme migration.
- Add independent searchable system font pickers for Interface, Editor Prose and Code fonts with industry-standard typography defaults and unified font settings.
- Build MarkVerse's native GPUI UI component kit (`src/desktop/ui/`: `UiButton`, `UiSwitch`, `UiSegmented`, `UiStepper`, `UiTextField`, floating `UiSelectPopover` with auto-flip, scroll isolation and keyboard navigation) and fix sidebar section alignment.
- Add smooth quartic ease-out TOC scroll glide with soft heading arrival glow, seamless titlebar/sidebar alignment and conditional multi-tab strip.
- Polish native cross-platform shell integration: centralized macOS/Windows/Linux titlebar geometry and `⌘`/`Ctrl+` shortcut formatting, macOS traffic-light centering, fullscreen clearance collapse, `set_window_edited`/`AXDocument` and Dock reopen; Windows embedded app + Markdown document icons (`markverse.rc`), localized Jump List (`crates/win-jumplist`) and verbatim/case-insensitive recent-file deduplication.
- Restore tab selection hierarchy, compact aligned command/document popovers, native UI font choice on Windows and restrained hover/press/popup motion with reduced-motion support.
- Retain canonical file identities through recovery to avoid plain/verbatim Windows path duplicates; keep distinct unsaved buffers and display readable paths.
- Separate document-tab/action hit targets from native titlebar dragging; reduce dialog construction stack usage and set a Windows executable stack reserve.
- Keep incomplete heading markers visible until a separating space; Backspace at a heading's start removes its heading format in one undoable edit.
- Embed window-control vectors alongside the other control icons; add painted-icon checks and cross-platform UI event regressions.
- Rust/GPUI Kit is the sole root application/build package.
- Source-preserving native headings, inline formats/links, lists/tasks, quotes and fenced code, including composition and paired delimiter repair.
- Independent tabs, overflow/context actions, folder filter/collapse/refresh, outline and recent files.
- Guarded asynchronous files, undoable reload, bounded ordered recovery and explicit exit decisions.
- Slash insertion, regex/case/word/scope search, source view and native reading.
- Twelve themes, system appearance, prose preferences and original vectors under DESIGN.md.
- Unified Cargo checks, dependency automation, native-host packaging and actual GPU interaction verification.

Release and platform limits remain explicit in [beta gates](docs/development/beta-delivery.md).
