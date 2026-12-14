#!/bin/sh
# Builds the plugin component into gridfinity-generator/gridfinity.wasm.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root/gridfinity-src"
cargo build --release --target wasm32-unknown-unknown
wasm-tools component new target/wasm32-unknown-unknown/release/gridfinity_src.wasm -o "$root/gridfinity-generator/gridfinity.wasm"
