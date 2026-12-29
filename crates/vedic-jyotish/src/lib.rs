// SPDX-License-Identifier: AGPL-3.0-or-later
//! Umbrella facade for the vedic-jyotish Vedic astrology engine.
//!
//! The engine stays split into independently tested, independently
//! publishable crates. `vedic-jyotish` puts them behind cargo features so a
//! downstream project can depend on one crate and use one import root.
//!
//! `jyotish-core` is always available as [`core`]. Every other engine crate
//! is optional and re-exported under its own feature.
//!
//! # Example
//!
//! ```
//! use vedic_jyotish::core::nakshatra_pada;
//!
//! let (nak_idx, pada) = nakshatra_pada(306.782481);
//! assert_eq!((nak_idx, pada), (23, 1));
//! ```
//!
//! # Features
//!
//! | Feature | Re-export | Underlying crate |
//! |---|---|---|
//! | `panchanga` (default) | `panchanga` | `jyotish-panchanga` |
//! | `chart` (default) | `chart` | `jyotish-chart` |
//! | `dashas` (default) | `dashas` | `jyotish-dashas` |
//! | `rasi-dashas` | `rasi_dashas` | `jyotish-rasi-dashas` |
//! | `strengths` | `strengths` | `jyotish-strengths` |
//! | `sphuta` | `sphuta` | `jyotish-sphuta` |
//! | `match` | `matching` | `jyotish-match` |
//! | `yogas` | `yogas` | `jyotish-yogas` |
//! | `longevity` | `longevity` | `jyotish-longevity` |
//! | `tajaka` | `tajaka` | `jyotish-tajaka` |
//! | `annual` | `annual` | `jyotish-annual` |
//! | `eclipse` | `eclipse` | `jyotish-eclipse` |
//! | `vratha` | `vratha` | `jyotish-vratha` |
//! | `khanda` | `khanda` | `jyotish-khanda` |
//! | `pancha-paksha` | `pancha_paksha` | `jyotish-pancha-paksha` |
//! | `surya-siddhanta` | `surya_siddhanta` | `jyotish-surya-siddhanta` |
//! | `interpret` | `interpret` | `jyotish-interpret` |
//! | `engine` | `engine` | `jyotish-engine` typed facade |
//! | `swiss` | `ephem` | `jyotish-ephem` (Swiss Ephemeris FFI) |
//! | `full` | - | every domain feature + `engine`, except `swiss` |
//! | `wasm` | - | `panchanga` + `chart` + `dashas` |
//!
//! The `match` feature is re-exported as `matching` because `match` is a
//! Rust keyword. `full` deliberately does not pull in `swiss`: the FFI
//! backend is opt-in.
//!
//! # wasm note
//!
//! `wasm` selects the default domain crates for wasm builds. It is
//! FFI-free: the domain crates depend on `jyotish-ephem` with
//! `default-features = false`, so `sweph-sys` is only linked when the
//! `swiss` feature is enabled. The browser adapter lives in the
//! separate `jyotish-wasm` crate; Android/iOS use `jyotish-ffi`.

pub use jyotish_core as core;

#[cfg(feature = "panchanga")]
pub use jyotish_panchanga as panchanga;

#[cfg(feature = "chart")]
pub use jyotish_chart as chart;

#[cfg(feature = "dashas")]
pub use jyotish_dashas as dashas;

#[cfg(feature = "rasi-dashas")]
pub use jyotish_rasi_dashas as rasi_dashas;

#[cfg(feature = "strengths")]
pub use jyotish_strengths as strengths;

#[cfg(feature = "sphuta")]
pub use jyotish_sphuta as sphuta;

#[cfg(feature = "match")]
pub use jyotish_match as matching;

#[cfg(feature = "yogas")]
pub use jyotish_yogas as yogas;

#[cfg(feature = "longevity")]
pub use jyotish_longevity as longevity;

#[cfg(feature = "tajaka")]
pub use jyotish_tajaka as tajaka;

#[cfg(feature = "annual")]
pub use jyotish_annual as annual;

#[cfg(feature = "eclipse")]
pub use jyotish_eclipse as eclipse;

#[cfg(feature = "vratha")]
pub use jyotish_vratha as vratha;

#[cfg(feature = "khanda")]
pub use jyotish_khanda as khanda;

#[cfg(feature = "pancha-paksha")]
pub use jyotish_pancha_paksha as pancha_paksha;

#[cfg(feature = "surya-siddhanta")]
pub use jyotish_surya_siddhanta as surya_siddhanta;

#[cfg(feature = "interpret")]
pub use jyotish_interpret as interpret;

#[cfg(feature = "engine")]
pub use jyotish_engine as engine;

#[cfg(feature = "swiss")]
pub use jyotish_ephem as ephem;
