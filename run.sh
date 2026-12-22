#!/bin/sh
set -eu
cd "$(dirname "$0")"
if [ ! -x target/release/lunette ]; then
    if ! command -v cargo >/dev/null; then
        echo "Install Rust and Cargo first. See README.md." >&2
        exit 1
    fi
    cargo build --release --locked
fi
exec ./target/release/lunette
