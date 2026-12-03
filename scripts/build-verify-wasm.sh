#!/usr/bin/env bash
# Build the verification engine to WebAssembly for the browser extension.
# Needs: rustup target add wasm32-unknown-unknown
#        cargo install wasm-bindgen-cli --version 0.2.120 --locked
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
cargo build -p daylight-verify-wasm --target wasm32-unknown-unknown --release
wasm-bindgen --target web --no-typescript \
  --out-dir apps/extension/engine \
  target/wasm32-unknown-unknown/release/daylight_verify_wasm.wasm
echo "engine written to apps/extension/engine/"
