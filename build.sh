#!/bin/bash
# Собирает dist/jarvis-plugin-arm64.zip. Нужен Rust и цель: rustup target add aarch64-unknown-linux-musl
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER="${LINKER:-rust-lld}"
# Без этого в программе остались бы имена папок вашего компьютера.
export RUSTFLAGS="--remap-path-prefix=$PWD=. --remap-path-prefix=$HOME=~"
SCREEN_VERSION="$(python3 -I -c 'import json; print(json.load(open("plugin.json"))["version"])')"; export SCREEN_VERSION
cargo build --release --locked --target aarch64-unknown-linux-musl "$@"
python3 -I pack.py
