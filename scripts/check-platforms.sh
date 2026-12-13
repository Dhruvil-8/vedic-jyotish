#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Local "is the shared core still shared?" check. See
# scripts/check-platforms.ps1 for the Windows equivalent.

set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "== FFI-free ephemeris"
cargo check -p jyotish-ephem --no-default-features

echo "== FFI-free API/engine"
cargo check -p jyotish-api --no-default-features
cargo test -p jyotish-engine

echo "== wasm32 build"
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release

echo "== wasm-bindgen + Node smoke"
wasm-bindgen --target nodejs --out-dir crates/jyotish-wasm/pkg-node \
  target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
node crates/jyotish-wasm/js/smoke.mjs

echo "== UniFFI native check"
cargo check -p jyotish-ffi

echo "All platform checks passed."
