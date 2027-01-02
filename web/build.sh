#!/bin/sh
# Builds a static site in dist/ that runs a Stout program.
set -eu

program=$(realpath "${1:-$(dirname "$0")/../examples/hello_web.stout}")
cd "$(dirname "$0")/.."

cargo build --locked --release --lib --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir dist \
    target/wasm32-unknown-unknown/release/stout.wasm
cp web/index.html web/app.js web/style.css dist/
cp "$program" dist/app.stout
