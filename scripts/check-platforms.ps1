# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Local "is the shared core still shared?" check:
#   * FFI-free ephemeris and API builds
#   * wasm32 build + Node contract smoke test
#   * native UniFFI crate check
#
# Android cross-compilation additionally needs the NDK/cargo-ndk; CI
# covers that path.

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $Root

Write-Host "== FFI-free ephemeris"
cargo check -p jyotish-ephem --no-default-features
if ($LASTEXITCODE -ne 0) { throw "ephemeris check failed" }

Write-Host "== FFI-free API/engine"
cargo check -p jyotish-api --no-default-features
if ($LASTEXITCODE -ne 0) { throw "API check failed" }
cargo test -p jyotish-engine
if ($LASTEXITCODE -ne 0) { throw "engine tests failed" }

Write-Host "== wasm32 build"
cargo build -p jyotish-wasm --target wasm32-unknown-unknown --release
if ($LASTEXITCODE -ne 0) { throw "wasm build failed" }

Write-Host "== wasm-bindgen + Node smoke"
wasm-bindgen --target nodejs --out-dir crates/jyotish-wasm/pkg-node `
    target/wasm32-unknown-unknown/release/jyotish_wasm.wasm
if ($LASTEXITCODE -ne 0) { throw "wasm-bindgen failed" }
node crates/jyotish-wasm/js/smoke.mjs
if ($LASTEXITCODE -ne 0) { throw "WASM smoke test failed" }

Write-Host "== UniFFI native check"
cargo check -p jyotish-ffi
if ($LASTEXITCODE -ne 0) { throw "FFI check failed" }

Write-Host "All platform checks passed."
