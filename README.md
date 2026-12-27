# PingPong

A minimal native HTTP client built with Rust, egui, and reqwest. Dark theme, Geomini UI, and Space Mono code.

## Features

- HTTP requests with editable params, headers, JSON/text bodies, and authorization.
- Collections, request reordering, search, history, and JSON import/export (PingPong or Postman v2).
- Workspace and collection variables with `{{name}}` autocomplete, highlighting, and value tooltips; collection values override workspace values.
- cURL preview/copying; paste a cURL command into the URL field to populate an editable request.
- JSON validation, formatting, folding, syntax highlighting, and wrapping.
- Collapsible sidebar, resizable response pane and table columns, and saved drafts.

## Run

Requires Rust 1.88 or newer.

```sh
./run.sh
# Or: cargo run --release --locked
```

Shortcuts: **⌘/Ctrl + Enter** sends, **⌘/Ctrl + S** saves, **⌘/Ctrl + N** creates a request, **⌘/Ctrl + L** focuses the URL, and **⌘/Ctrl + B** toggles the sidebar.

Use the import button beside **New request** to choose a file or paste JSON. Right-click a collection (including Unfiled) to export it. Imports create a new collection with fresh IDs and preserve the current draft; duplicate names get a numeric suffix. Files include collection variables and credentials, but exclude workspace variables. Postman folders become request-name prefixes; raw bodies and supported auth types are imported, while scripts are never executed.

cURL paste supports inline URLs, methods, headers, cookies, Basic/Bearer auth, and text/JSON bodies, including common browser quoting. It never executes the command or sends automatically. Unsupported options and file-backed bodies produce an error without changing the draft.

## Build for macOS

Requires Apple's Command Line Tools and Python 3.

```sh
./scripts/build-macos.sh
open dist/PingPong.app
```

Creates an ad-hoc signed app and ZIP in `dist/`. macOS is the verified platform.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
# Headless UI suite only:
cargo test --locked --bin pingpong app::ui_tests::
```

If Rust is installed locally in this project, first run `PROJECT_ROOT="$PWD"` and `. ./scripts/toolchain.sh`. See [AGENTS.md](AGENTS.md) for architecture and contribution guidelines.

[UI tests, formatting, Clippy, and unit/HTTP tests](.github/workflows/ui-tests.yml) run on every pull request targeting `main`. To block merging on failures, require the **UI tests (macOS)** status check in GitHub's branch protection or ruleset for `main`.

## Local data

Workspace data, including credentials and variables, is saved as plain text in the app data directory (`~/Library/Application Support/PingPong/` on macOS). No account, telemetry, or cloud sync. Requests verify TLS, time out after 30 seconds, and retain up to 2 MB per response.

MIT licensed. Bundled font licenses are included in `assets/fonts/`.
