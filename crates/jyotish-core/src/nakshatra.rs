// SPDX-License-Identifier: AGPL-3.0-or-later
//! Nakshatra and pada partitioning of the 360-degree circle.

/// Nakshatra names in zodiacal order, starting from Ashwini.
pub const NAKSHATRA_NAMES: [&str; 27] = [
    "Ashwini",
    "Bharani",
    "Krittika",
    "Rohini",
    "Mrigashira",
    "Ardra",
    "Punarvasu",
    "Pushya",
    "Ashlesha",
    "Magha",
    "Purva Phalguni",
    "Uttara Phalguni",
    "Hasta",
    "Chitra",
    "Swati",
    "Vishakha",
    "Anuradha",
    "Jyeshtha",
    "Mula",
    "Purva Ashadha",
    "Uttara Ashadha",
    "Shravana",
    "Dhanishta",
    "Shatabhisha",
    "Purva Bhadrapada",
    "Uttara Bhadrapada",
    "Revati",
];

/// Nakshatra index (`0..=26`) and pada number (`1..=4`) for a longitude.
///
/// The circle is divided into 27 equal nakshatras, each split into four
/// equal padas. The longitude is normalised modulo 360 degrees first, and
/// the pada is clamped to `1..=4` to absorb floating-point edge effects.
///
/// At exact boundaries (for example 30.0° or 180.0°) this f64 path and the
/// integer-milli path can disagree by one pada through truncation versus
/// float rounding; this mirrors the Python oracle. Callers must pick ONE
/// canonical path per computation.
pub fn nakshatra_pada(lon: f64) -> (usize, u8) {
    debug_assert!(lon.is_finite());
    const NAKSHATRA_SPAN: f64 = 360.0 / 27.0;
    const PADA_SPAN: f64 = 360.0 / 27.0 / 4.0;

    let lon_norm = lon.rem_euclid(360.0);
    let raw_index = (lon_norm / NAKSHATRA_SPAN).floor();
    let nak_idx = (raw_index as usize) % 27;
    let within_nakshatra = lon_norm - raw_index * NAKSHATRA_SPAN;
    let pada_raw = (within_nakshatra / PADA_SPAN).floor() as i64 + 1;
    let pada = pada_raw.clamp(1, 4) as u8;
    (nak_idx, pada)
}

/// Index (`0..=107`) of the pada containing `lon_milli`, a longitude in
/// milli-degrees. `lon_milli` is a longitude in milli-degrees, expected
/// `0..360_000` for one revolution; values outside follow the raw formula.
///
/// This integer formula mirrors the Lean specification exactly and is not
/// normalised, preserving parity with Lean/Python for all inputs. At exact
/// boundaries (for example 30.0° or 180.0°) this integer-milli path and the
/// f64 path can disagree by one pada through truncation versus float
/// rounding; this mirrors the Python oracle. Callers must pick ONE
/// canonical path per computation.
pub fn pada_idx_milli(lon_milli: u64) -> u64 {
    debug_assert!(lon_milli < 360_000);
    let result = (lon_milli as u128 * 108) / 360_000;
    u64::try_from(result).unwrap_or(u64::MAX)
}

/// Nakshatra index (`0..=26`) derived from the milli-degree pada index.
///
/// See [`pada_idx_milli`] for the input precondition and for the boundary
/// divergence between the milli and f64 paths.
pub fn nak_idx_milli(lon_milli: u64) -> u64 {
    pada_idx_milli(lon_milli) / 4
}

/// Pada number (`1..=4`) derived from the milli-degree pada index.
///
/// See [`pada_idx_milli`] for the input precondition and for the boundary
/// divergence between the milli and f64 paths.
pub fn pada_num_milli(lon_milli: u64) -> u64 {
    pada_idx_milli(lon_milli) % 4 + 1
}
