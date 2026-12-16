#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -s) == Linux ]] || { echo 'Run this preview inside Linux.' >&2; exit 1; }
cargo build --release --locked
export ATONACHT_HOME="${ATONACHT_HOME:-$(mktemp -d "${TMPDIR:-/tmp}/atonacht-linux-preview.XXXXXX")}"
printf 'Preview library: %s\n' "$ATONACHT_HOME"
exec "${CARGO_TARGET_DIR:-target}/release/atonacht"
