# Optimization verification

These measurements describe optimization commit `59acb34`; later features may change artifact size.

Baseline: `2fd62fe` on `main`. Measured on Apple Silicon macOS with Rust 1.99.1,
using the same lockfile, embedded fonts, renderer, and dependency features.

## Release size

| Artifact | Before (bytes) | After (bytes) | Reduction |
| --- | ---: | ---: | ---: |
| Cargo release executable | 9,448,688 | 8,051,168 | 14.79% |
| Signed app executable | 9,393,904 | 8,004,480 | 14.79% |
| macOS ZIP | 4,335,165 | 3,678,294 | 15.15% |

Release builds use `opt-level = "s"` and one codegen unit, retaining thin LTO and
symbol stripping. Accessibility, fallback fonts, TLS verification, gzip, and panic
unwinding remain enabled. These settings prioritize distributable size; they do
not imply faster compilation. See [Cargo's profile reference](https://doc.rust-lang.org/cargo/reference/profiles.html).

Removed 14 unused font assets/documents totaling 1,411,968 bytes from the checkout.
They were not embedded, so that cleanup is separate from the binary savings.
The three embedded fonts and their licenses remain intact. Removed an unused
`Clone` implementation and obsolete cargo-bundle metadata; the packaging script
continues to use `assets/Info.plist` as before.

## Code and runtime work

- Split the 2,671-line application module into a 740-line shell and focused request,
  response, sidebar, and dialog modules. Existing widget IDs and persistence keys
  are unchanged.
- Prepare each outgoing request once and transfer it into the worker, avoiding a
  second validation/build and an extra request/body clone.
- Reuse the HTTP body buffer for valid UTF-8 text, releasing spare buffer capacity.
- Borrow ordinary response lines and share UTF-8-safe preview clipping logic.
- Move the wrapped-layout cache out of egui storage during rendering instead of
  cloning its vectors every frame; invalidate it on display-scale changes too.
- Paint indentation guides only for visible rows and columns.
- Determine redirects from the actual prepared request, eliminating per-frame
  variable resolution and false redirect notices caused by later draft edits.

No startup-time or frame-rate improvement is claimed without timing measurements.

## Regression checks

- Debug and release suites: 54 passing tests each; one internet-dependent HTTPS test
  remains explicitly ignored. Loopback HTTP and actual cURL execution are covered.
- Added coverage for redirect tracking, invalid UTF-8/NUL responses, preview clipping,
  bounded indentation-guide painting, and wrapped layout width/source/DPI changes.
- Rustfmt and Clippy with warnings denied pass; workflow YAML parses successfully.
- Compared all 31 rendered UI previews: 29 are identical. The two reviewed differences
  remove a false redirect notice when a draft contains unresolved variables; the
  rest of those views is preserved.
- macOS app rebuilt and its ad-hoc signature verified.

Baseline binaries and previews are local verification artifacts under ignored
`dist/optimization-baseline/`; comparison previews are under `dist/optimization-after/`.
CI has been extended with formatting, Clippy, and unit/loopback HTTP checks, while
keeping the existing `UI tests (macOS)` status-check name. GitHub-hosted execution
will be verified when this branch is pushed and a PR runs.
