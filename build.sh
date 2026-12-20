#!/bin/sh
# Builds skadis-pegs/skadis-pegs.wasm and dist/skadis-pegs.zip.
# Needs Rust with the wasm32-unknown-unknown target, and wasm-tools.
set -eu
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown --manifest-path src/Cargo.toml
wasm-tools component new src/target/wasm32-unknown-unknown/release/skadis_pegs.wasm -o skadis-pegs/skadis-pegs.wasm
mkdir -p dist
rm -f dist/skadis-pegs.zip
(cd skadis-pegs && zip -X -q ../dist/skadis-pegs.zip plugin.json skadis-pegs.wasm)
echo "built dist/skadis-pegs.zip"
