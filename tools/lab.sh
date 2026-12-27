#!/bin/sh
# Use a private, trusted checkout on Linux. No downloads or external destinations.
set -eu
unset CDPATH
cd "$(dirname "$0")/.."
uid=$(id -u)
if [ "$uid" = 0 ] || [ "$#" -gt 1 ] || { [ "$#" -eq 1 ] && [ "$1" != "--chromium" ] && [ "$1" != "--native" ]; }; then
    echo "Run sh tools/lab.sh [--native|--chromium] as an ordinary user." >&2
    exit 1
fi
triple=x86_64-unknown-linux-gnu
export CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$PWD/target"
python3 -I tools/check.py
python3 -I tools/netwarden.py
cargo fmt --all -- --check
cargo clippy --target "$triple" --offline --locked --all-targets -- -D warnings
cargo test --target "$triple" --locked --offline --all-targets
cargo test --target "$triple" --locked --offline --release --all-targets
cargo build --target "$triple" --offline --locked --bins
python3 -I tools/isolation.py
/usr/bin/timeout --kill-after=2s 15s "target/$triple/debug/render_lab"
python3 -I tools/replay.py
if [ "$#" -eq 1 ]; then
    cargo fmt --manifest-path native/Cargo.toml -- --check
    cargo clippy --manifest-path native/Cargo.toml --target "$triple" --offline --locked --all-targets -- -D warnings
    cargo test --manifest-path native/Cargo.toml --target "$triple" --offline --locked
    cargo test --manifest-path native/Cargo.toml --target "$triple" --offline --locked --release
    cargo build --manifest-path native/Cargo.toml --target "$triple" --offline --locked --release
    python3 -I tools/chromium_lab.py --native
    if [ "$1" = "--chromium" ]; then
        python3 -I tools/chromium_lab.py
    fi
fi
cargo build --target "$triple" --offline --locked --release --bin replay
"target/$triple/release/replay" --measure
