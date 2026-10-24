# PingPong

A small, native HTTP client written in Rust. Charcoal surfaces, quiet lime accents, Geomini controls, Space Mono code, and just the essentials.

## Run

```sh
./run.sh
```

With Rust 1.88 or newer installed, you can also use `cargo run --release --locked`. The launcher automatically uses the project-local toolchain, if present. No Node.js, browser, or web server is required.

## The essentials

- GET, POST, PUT, PATCH, DELETE, HEAD, and OPTIONS requests over HTTP or HTTPS.
- Editable query parameters and headers with enable switches and descriptions. Query inputs and the URL stay in sync.
- Dedicated Authorization tab for bearer tokens, basic auth, and API keys in headers or query parameters.
- JSON and plain text bodies, line numbers, and live JSON validation with error locations.
- Response status, round-trip time, retained size, headers, and selectable JSON with syntax colors.
- Pretty/raw response views, foldable JSON sections, and one-click copying.
- Saved requests, duplication, search, and the last 50 sent requests.
- Expandable collections with rename, request moves, and collection variables.
- Workspace and collection variables using `{{name}}` in request fields.
- Copy requests as shell-quoted cURL commands, including resolved authorization and bodies.
- Workspace and unfinished draft restored between launches.

Start with one of the three sample requests, or create a new one. Rename requests by editing the title. Right-click a saved request to duplicate or delete it. Params and Headers tables add a blank row automatically as you type.

Drag the header dividers between **Key**, **Value**, and **Description** to resize the Params and Headers columns. Each table remembers its own layout. Double-click a divider to restore the default widths.

Create a collection with the **+** beside Collections in the sidebar. Right-click a collection to rename it, add a request, edit its variables, or delete it. Right-click a request to move it into a collection, or choose a collection in the request title bar. Deleting a collection moves its requests to Unfiled and removes that collection's variables.

Drag a saved request above or below another request to change its order. Drop it onto a collection header to move it there, or onto **Unfiled** to remove its collection assignment. Empty collections accept drops too. Insertion markers, a drag preview, and edge scrolling help with longer lists. Order and collection membership are saved without discarding unfinished request edits.

Open **Workspace variables** in the top bar for values shared across requests. Right-click a collection and choose **Collection variables** for its overrides, or switch scope in the variables dialog. Use `{{base_url}}`, for example, in a URL, parameter, header, body, or authorization field. Collection values override workspace values; variable values can reference other variables. Disabled variables are ignored, and unresolved or circular references produce an error before sending. Your saved request keeps its template text.

Click **cURL** next to Save to review a selectable, scrollable command preview, then choose **Copy cURL**. A request's context menu also offers **Preview cURL** and **Copy as cURL**. The command uses the current variable values and includes the method, URL, enabled headers, authorization, and body. Quotes, dollar signs, backticks, and newlines are preserved as literal values for a POSIX shell.

Type `{{` in the URL, params, headers, body, or authorization fields to see matching variables. Continue typing to filter, use the arrow keys to navigate, and press Enter or Tab to insert; mouse selection works too. Escape dismisses the dropdown. Suggestions show their scope, respect collection overrides, and omit disabled variables.

Drag the divider upward to give the response all the space beneath the request toolbar, or downward to shrink it to its header. Use the arrow at the right of the response toolbar to collapse or restore it, or drag upward from the collapsed header. Double-click the divider to reset the split. The split position and collapsed state are saved between launches; sending a request opens the response automatically.

Use the sidebar button beside the logo, or **⌘ B / Ctrl B**, to hide or restore the sidebar. This preference is saved too.

JSON formatting preserves field order, duplicate keys, numeric precision, and escape sequences. Request bodies can be formatted with unresolved `{{variables}}`; the resolved body is checked before sending. An empty or whitespace-only JSON editor sends no body; the placeholder is an instruction, not request data. In responses, click a gutter triangle to fold a section or use the toolbar arrows to fold or expand all sections. Copy includes the complete retained body even when sections are folded. Invalid JSON returned with a JSON content type shows an error location and remains readable as raw text.

Use **Wrap** in the request Body or response toolbar to fit long lines to the pane. Continuation rows keep the source indentation plus a hanging indent, with indentation guides and one line number per source line. The two preferences are saved independently, and wrapping does not change the body or copied text. The cURL preview has its own Wrap toggle.

Choose an authentication method in Authorization and enter its credentials. Generated authorization takes precedence over a matching header entered manually. Credentials are masked in the editor until you select Show credentials.

Short hover and selection transitions, sidebar and collection expansion, dialog and dropdown fades, and tab content transitions keep navigation smooth. Editors use a thin caret matched to their font size, independent of padding and code line spacing; the URL field uses a taller caret for visibility.

| Action | macOS | Windows / Linux |
| --- | --- | --- |
| Send | ⌘ Enter | Ctrl Enter |
| Save | ⌘ S | Ctrl S |
| New request | ⌘ N | Ctrl N |
| Focus URL | ⌘ L | Ctrl L |
| Toggle sidebar | ⌘ B | Ctrl B |

## Build a macOS app

```sh
./scripts/build-macos.sh
open dist/PingPong.app
```

This creates an ad-hoc signed `.app` and a ZIP in `dist/`, for the architecture of the machine building it. Packaging requires Apple's Command Line Tools and Python 3. Distribution to other Macs would require your own Developer ID signing and notarization.

The Rust sources support native macOS, Windows, and Linux. Only macOS has been verified here. Linux builds need the standard development packages for OpenGL, X11/Wayland, and a C compiler.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked -- -D warnings
```

On this workspace, where Rust is local to the project:

```sh
PROJECT_ROOT="$PWD"
. ./scripts/toolchain.sh
cargo test --locked
```

The normal launch and build scripts set up the toolchain automatically.

`src/model.rs` contains request construction, HTTP execution, workspace data, and loopback integration tests. `src/app.rs` contains the interface and background worker. `src/theme.rs` defines the visual system and code viewer colors.

## Local data and limits

There is no account, telemetry, or cloud sync. Requests go directly to the target server. Saved requests, draft contents, collections, variables, authorization credentials, headers, and history are stored as plain text in eframe's application data directory (`~/Library/Application Support/PingPong/` on macOS). Avoid saving secrets you do not want stored on disk.

Requests time out after 30 seconds, follow at most five redirects, and verify TLS certificates. Response previews retain up to 2 MB; the size indicator reports retained, decompressed bytes. Binary bodies display a notice. Very long individual lines are clipped visually; copying still includes the retained response. HTTP error statuses remain inspectable responses.

Deliberately small: one active request at a time, no multipart uploads, named environments, scripting, cookie jar, WebSockets, or collection file import/export.

Built with [egui / eframe](https://github.com/emilk/egui) and [reqwest](https://github.com/seanmonstar/reqwest). Bundled Geomini and Space Mono fonts use the SIL Open Font License; licenses are in `assets/fonts/Geomini/OFL.txt` and `assets/fonts/Space_Mono/OFL.txt`.
