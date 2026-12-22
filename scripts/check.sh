#!/usr/bin/env bash
# Run all offline checks after preparing libchiaki and fetching the Rust crates.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release
SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy ./target/release/ps4-remote --check --software
