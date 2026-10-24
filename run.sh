#!/bin/sh
set -eu
PROJECT_ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
cd "$PROJECT_ROOT"
. "$PROJECT_ROOT/scripts/toolchain.sh"
exec cargo run --locked --release "$@"
