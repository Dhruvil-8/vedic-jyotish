// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sphuta, dosha and argala — parity port of PyJHora
//! `jhora/horoscope/chart/sphuta.py`, `dosha.py` and
//! `house.get_argala`, reshaped to mirror `app/service.py`
//! (`sphutas_block`, `doshas_block`, `argala_block`).
//!
//! Detached crate (empty `[workspace]` in its `Cargo.toml`): the parent
//! workspace integrates it later by adding it to the member list and
//! dropping the empty table. Dependencies are path-only:
//! `jyotish-core` (sign codes, nakshatra) and `jyotish-ephem`
//! ([`jyotish_ephem::Ephemeris`], planet IDs 0=Sun..8=Ketu).
//!
//! * [`sphutas`] — all `const.sphuta_list` sphutas computable from trait
//!   planet longitudes at `BirthCtx::jd_ut` plus lagna (and Gulika,
//!   supplied or internally computed for daytime and nighttime births
//!   using classical sunset-to-sunrise night parts). Returns the value
//!   map plus the names skipped; see the `sphuta` module docs for
//!   formulas and the Gulika routes.
//! * [`sphutas_report`] — same result as [`sphutas`], plus a
//!   [`GulikaSource`] labelling whether the seven Gulika-dependent
//!   sphutas used an exact caller-supplied Gulika, the crate's internal
//!   approximation, or no Gulika at all. Callers needing strict
//!   parity must supply a finite Gulika and check for
//!   [`GulikaSource::Exact`].
//! * [`upagrahas`] — the hosted service's Maandi and Gulika
//!   positions (service order), reusing the same Gulika resolver;
//!   Maandi is internal-route only and labeled `Approx`.
//! * [`gulika_longitude`] / [`gulika_longitude_internal`] — the
//!   internal-route Gulika longitude on its own (Approx-grade
//!   accuracy, a few thousandths of a degree vs the Swiss oracle;
//!   see that function's docs before feeding it to
//!   `BirthCtx::with_gulika`).
//! * [`gulika_longitude_exact`] / [`maandi_longitude_exact`] /
//!   [`upagrahas_exact`] / [`sphutas_report_exact`] — exact-tier
//!   variants on the concrete `SwissEphemeris` backend: reference
//!   events from the Swiss `swe_rise_trans` engine (drik's flags)
//!   instead of the generic geometric solver, with the same part
//!   arithmetic and apparent-frame ascendant. Parity-grade
//!   (`GulikaSource::ExactSwiss`), errors instead of degrading.
//! * [`doshas`] — kala sarpa, manglik (with BV Raman exceptions), pitru,
//!   guru chandala, kalathra, ghata, shrapit, ganda moola on
//!   `&[ChartPosition]`, mirroring `dosha.py` return shapes as documented
//!   in the `dosha` module.
//! * [`argala`] — per-house argala/virodhargala from lagna (slots
//!   2/4/5/11 and 12/10/9/3), mirroring `argala_block`.
//! * [`argala_service_compat`] — COMPAT SHAPE ONLY: optional
//!   bug-for-bug projection of [`argala`] through the hosted
//!   service's rendered token pipeline, for byte-compatible API
//!   output. Engine-direct [`argala`] remains the parity truth.
//!
//! Several Python quirks are ported literally for parity (kalathra's +6
//! offset, manglik exception hardcodes, stronger-planet Rule 2/3 issues,
//! the graha-drishti loop overwrite, combustion's missing wrap). Each is
//! flagged where it lives. The one deliberate divergence from the
//! *service's rendered* argala output is documented in the `argala`
//! module: the service's tokeniser drops co-sign planets from tokens
//! like `"357"`; this crate returns the engine's correct names.

pub mod argala;
pub mod chart;
pub mod dosha;
pub mod sphuta;

pub use argala::{
    argala, argala_service_compat, ArgalaHouse, ARGALA_HOUSES, ARGALA_LABELS, VIRODHARGALA_HOUSES,
    VIRODHARGALA_LABELS,
};
pub use chart::{ChartPosition, LAGNA_ID, PLANET_NAMES};
pub use dosha::{
    doshas, ganda_moola, ghata, guru_chandala_dosha, kala_sarpa, kalathra, kalathra_with_reference,
    manglik, manglik_exceptions, manglik_with_options, pitru_dosha, planets_in_combustion,
    planets_in_retrograde, shrapit, DoshaReport, GuruChandalaResult, ManglikResult, PitruResult,
    DOSHA_MANGLIK_HOUSES, GANDA_MOOLA_STARS_1BASED, KALATHRA_DOSHA_HOUSES,
};
pub use sphuta::{
    drik_upagrahas_exact, gulika_longitude, gulika_longitude_exact, gulika_longitude_internal,
    maandi_longitude_exact, solar_upagraha_longitudes, sphutas, sphutas_report,
    sphutas_report_exact, upagraha_longitude_exact, upagrahas, upagrahas_exact, BirthCtx,
    GulikaSource, SphutaReport, SphutaValue, UpagrahaPart, UpagrahaValue, GULIKA_DEPENDENT,
    SPHUTA_LIST,
};
