// SPDX-License-Identifier: AGPL-3.0-or-later
//! `uniffi-bindgen` entry point for generating Kotlin/Swift bindings
//! from the compiled `jyotish-ffi` library.

fn main() {
    uniffi::uniffi_bindgen_main();
}
