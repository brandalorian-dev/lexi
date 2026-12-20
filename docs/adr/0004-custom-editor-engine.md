# ADR-0004: Custom editor engine: Rust model in WebAssembly, the webview draws

Status: Accepted, 2026-12-19 (owner)

## Context

The options considered were a web editor framework (ProseMirror/Tiptap), a Markdown source editor with live preview (CodeMirror 6), and a custom engine. Reusing LibreOffice Writer is not practical: it is millions of lines of C++ tied to its own toolkit. The owner chose a custom engine, knowing it is the largest effort and risk in the project.

For the custom engine, three shapes were considered: Rust model with the webview drawing; Rust layout painted on a canvas; and a fully native Rust GUI without Tauri.

## Decision

- `lexi-core` (pure Rust, no I/O) owns the document model, edits as invertible transactions, undo and redo, the Markdown dialect, keyword matching and word counting.
- It is compiled to WebAssembly and runs inside the window, so a keystroke never waits for the backend. The same crate is built natively for export, import, indexing and tests.
- A thin TypeScript editor view draws blocks as page elements. The webview does font shaping, line breaking, input methods and screen-reader support.
- No third-party editor library is used.

## Consequences

- Text input on both webviews is the hardest part. M1 ends with a gate (PROJECT_PLAN section 6) that must pass before the full editor is built.
- There is one implementation of the document model and of Markdown for both the editor and the backend.
- `lexi-core` must build for `wasm32-unknown-unknown`, so it cannot use file, thread or network APIs.
