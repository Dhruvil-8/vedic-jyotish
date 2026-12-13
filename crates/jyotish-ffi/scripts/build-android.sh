#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Build jyotish-ffi for Android and generate Kotlin bindings.
#
#   ./crates/jyotish-ffi/scripts/build-android.sh            # arm64 only
#   ./crates/jyotish-ffi/scripts/build-android.sh --all      # all ABIs
#
# Requires: Android NDK, cargo-ndk, rust targets (see android/README.md).

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT"

if [[ "${1:-}" == "--all" ]]; then
  TARGETS=(-t arm64-v8a -t armeabi-v7a -t x86_64)
  LIB_TRIPLE="aarch64-linux-android"
else
  TARGETS=(-t arm64-v8a)
  LIB_TRIPLE="aarch64-linux-android"
fi

cargo ndk "${TARGETS[@]}" build --release -p jyotish-ffi

cargo run -p jyotish-ffi --bin uniffi-bindgen -- generate \
  --library "target/${LIB_TRIPLE}/release/libjyotish_ffi.so" \
  --language kotlin \
  --out-dir crates/jyotish-ffi/generated

echo
echo "Kotlin bindings: crates/jyotish-ffi/generated/uniffi/jyotish_ffi/"
echo "Native libraries:"
for triple in aarch64-linux-android armv7-linux-androideabi x86_64-linux-android; do
  [[ -f "target/${triple}/release/libjyotish_ffi.so" ]] && \
    echo "  target/${triple}/release/libjyotish_ffi.so"
done
