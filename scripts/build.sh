#!/usr/bin/env sh
set -eu

cd "$(dirname "$0")/.."
mkdir -p dist

cargo build --locked --target-dir target --release --target wasm32v1-none

cp target/wasm32v1-none/release/procedural.wasm dist/
