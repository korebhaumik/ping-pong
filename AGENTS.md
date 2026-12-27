# Contributing to PingPong

These instructions apply to the whole repository. PingPong is a small native Rust
HTTP client. Preserve its existing behavior and restrained UI while making changes
easy to review. Prefer explicit ownership, small feature modules, and few dependencies.

## Working conventions

- Start from `git status`. Preserve unrelated user changes.
- Work on a descriptive feature branch. Do not push or merge into `main` unless the
  user explicitly requests it. Do not rewrite shared history.
- Read the relevant module and existing tests before editing. Keep changes focused;
  avoid speculative abstractions and unrelated visual redesigns.
- Explain what changed, what was verified, and any remaining limitations. Do not
  claim a GitHub workflow passed based only on a local test run.

## Architecture

- `src/main.rs`: native window setup and application entry point.
- `src/app.rs`: application state, request worker lifecycle, persistence, and shell.
- `src/app/request_editor.rs`: request tabs, authorization, body, and editable tables.
- `src/app/response_view.rs`: response states, metadata, folding, and code rendering.
- `src/app/sidebar.rs`: collections, history, search, and request drag-and-drop.
- `src/app/dialogs.rs`: dialogs and their temporary edits; commit changes on submit.
- `src/app/collection_io.rs`: collection transfer dialogs, bounded file IO, native chooser worker.
- `src/collection.rs`: versioned PingPong collections and Postman JSON conversion; fresh IDs on import.
- `src/curl.rs`: literal cURL parsing; never execute command text or read `@file` inputs.
- `src/model.rs`: saved data, request preparation, HTTP execution, and workspace operations.
- `src/template.rs`: variable validation/resolution and POSIX shell quoting.
- `src/json.rs`: lossless JSON tokenization, validation, formatting, and fold metadata.
- `src/editor.rs`: text layout, soft wrapping, indentation guides, and caret geometry.
- `src/completion.rs`: scoped variable suggestions and editor keyboard handling.
- `src/variable_view.rs`: variable reference highlights and scoped value tooltips, without changing layout.
- `src/theme.rs`: fonts, colors, shared widgets, icons, and motion.
- `src/app/ui_tests.rs`: headless egui interaction tests and optional rendered previews.

Keep domain operations independent of egui. Let the application coordinate them;
keep feature-specific layout in its feature module. Use private items by default
and `pub(super)` for child-module entry points. Add a module when it establishes a
useful responsibility, not just to move a few lines out of a file.

## Rust and ownership

- Use safe Rust, concrete types, exhaustive enums, and standard library facilities.
- Return actionable errors for user input, HTTP failures, and persistence problems.
  Avoid `unwrap`/`expect` on external data; document genuine internal invariants.
- Borrow data for rendering. Clone only when ownership must cross a worker boundary,
  enter a saved draft, or be retained by egui. Avoid copying large response strings
  and entire layout caches every frame.
- Keep expensive parsing/layout out of unchanged frames. Define cache invalidation
  explicitly, including source changes, folding, pane width, and display scale.
- Do not suppress compiler or Clippy warnings to hide dead code. Remove unused code,
  assets, and configuration after checking references. Preserve required font licenses.

## Behavior that must survive refactors

- Saved workspace field names, storage keys, serde defaults, and old-data migration.
- Unsaved drafts, collection membership/order, history, and independent layout preferences.
- Workspace variables, collection overrides, nested references, disabled values,
  cycle/unresolved-variable errors, and autocomplete keyboard/mouse behavior.
- Params/URL synchronization, repeated query/header values, auth precedence, and
  cURL equivalence to the prepared HTTP request. Never mutate templates during resolution.
- JSON key order, duplicate keys, numeric spelling/precision, escape sequences,
  diagnostic locations, and empty-body behavior. Do not round-trip formatting through
  `serde_json::Value`, which can change the document.
- Soft wrapping and folding must not alter source text, cursor offsets, or copied
  contents. Keep UTF-8 boundaries valid when clipping visual previews.
- Network work stays off the UI thread. Preserve TLS verification, gzip support,
  timeouts, redirect limits, response limits, and inspectable HTTP error responses.
- Keep accessibility, fallback glyph coverage, focus behavior, and platform shortcuts.
- Collection imports must validate before mutation, preserve drafts, and avoid replacing
  existing collections. Export templates unchanged; workspace variables are not collection data.
- Parse pasted cURL as data without spawning commands, following shell substitutions,
  reading local body files, or sending automatically. Reject unrepresentable flags clearly.
- Never nest egui context accessors (`input`, `memory`, `data`, etc.) inside another
  accessor: the context lock is not reentrant. Read needed values before entering closures.

## UI conventions

The workspace (`BG`) is an inset panel on the darker window (`SIDE`), and the splitter is
drawn as a table-tennis net. `ACCENT` marks the primary action, focus, active tab, and
success; use `AMBER` and `RED` for other outcomes. On macOS the header doubles as the
title bar, so leave `titlebar_inset` clear for the window buttons.

Use shared theme helpers, Geomini for UI, and Space Mono for code. Match neighboring
controls' font sizes, spacing, padding, and color roles. Preserve stable egui IDs
when moving code: focus, popup state, column resizing, folding, and drag-and-drop
depend on them. Test compact windows and long content. Animate navigation and hover
states subtly; resizing and text editing must remain responsive.

Credentials and variables are currently stored as plain text locally. Do not put
real credentials, response data, or workspace files in logs, fixtures, or commits.

## Validation

Use the installed Rust toolchain. If it is project-local:

```sh
PROJECT_ROOT="$PWD"
. ./scripts/toolchain.sh
```

Before finishing Rust changes:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The full suite includes loopback HTTP tests and needs local socket permission; it
does not require public internet. Live HTTPS tests are explicitly ignored by default.
The PR workflow's headless UI command is:

```sh
cargo test --locked --bin pingpong app::ui_tests::
```

For UI changes, exercise real pointer/keyboard interactions and inspect previews:

```sh
PINGPONG_SNAPSHOTS=dist/previews cargo test --locked app::ui_tests::
```

`PINGPONG_SNAPSHOT_MATCH` optionally filters preview names. Add regression tests for
changed behavior or tricky invariants; avoid tests that merely repeat implementation.

## Build and performance

Use `Cargo.lock` and `--locked`. Keep optional dependency features narrow. Do not
remove accessibility, TLS checks, fallback fonts, or error recovery for a smaller
binary. Measure release optimizations against the same code baseline, architecture,
and toolchain; report executable and packaged sizes separately. Prefer measured
improvements over assumptions about compiler flags.

`./scripts/build-macos.sh` builds, bundles, ad-hoc signs, and zips the app. Validate
packaging changes with `codesign --verify --deep --strict dist/PingPong.app`.
Generated files belong in ignored `target/` or `dist/`; local tooling in `.tools/`.
Update the concise README when user-facing commands or behavior change.
