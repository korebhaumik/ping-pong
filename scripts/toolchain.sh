#!/bin/sh
# Source from scripts that have already set PROJECT_ROOT.
if ! command -v cargo >/dev/null 2>&1; then
    if [ -x "$PROJECT_ROOT/.tools/cargo/bin/cargo" ]; then
        export CARGO_HOME="$PROJECT_ROOT/.tools/cargo"
        export RUSTUP_HOME="$PROJECT_ROOT/.tools/rustup"
        export PATH="$CARGO_HOME/bin:$PATH"
    else
        printf '%s\n' 'Rust is required. Install it from https://rustup.rs, then try again.' >&2
        exit 1
    fi
fi

# Use Apple's tools on macOS, even when another SDK is earlier on PATH.
if [ "$(uname -s)" = Darwin ]; then
    export CC="${CC:-/usr/bin/clang}"
    export AR="${AR:-/usr/bin/ar}"
    export SDKROOT="${SDKROOT:-$(xcrun --sdk macosx --show-sdk-path)}"
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
fi
