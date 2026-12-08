#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="$PWD/target"
cargo build --release
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DMSL_RUST_PROFILE=release
cmake --build build -j 4
