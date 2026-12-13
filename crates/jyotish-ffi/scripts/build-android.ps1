# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Windows helper for the same Android build as build-android.sh.
# Requires Android NDK, cargo-ndk and the rust Android targets.

param(
    [switch]$All
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..\..\..")
Set-Location $Root

$Targets = @("-t", "arm64-v8a")
$LibTriple = "aarch64-linux-android"
if ($All) {
    $Targets = @("-t", "arm64-v8a", "-t", "armeabi-v7a", "-t", "x86_64")
}

& cargo ndk @Targets build --release -p jyotish-ffi
if ($LASTEXITCODE -ne 0) { throw "cargo ndk failed" }

& cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate `
    --library "target/$LibTriple/release/libjyotish_ffi.so" `
    --language kotlin `
    --out-dir "crates/jyotish-ffi/generated"
if ($LASTEXITCODE -ne 0) { throw "uniffi-bindgen failed" }

Write-Host "Kotlin bindings: crates/jyotish-ffi/generated/uniffi/jyotish_ffi/"
