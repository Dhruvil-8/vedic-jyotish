// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sign codes and indexes derived from an absolute longitude.

/// Two-letter sign codes in zodiacal order, starting from Aries.
pub const SIGN_CODES: [&str; 12] = [
    "Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi",
];

/// Split a longitude into its sign index (`0..=11`, Aries first) and the
/// degree within that sign (`0..30`).
///
/// The longitude is first reduced modulo 360 degrees, so negative values
/// and values beyond one full circle wrap into the same range.
pub fn sign_of_longitude(lon: f64) -> (usize, f64) {
    debug_assert!(lon.is_finite());
    let lon_norm = lon.rem_euclid(360.0);
    let raw_index = (lon_norm / 30.0).floor();
    let sign_idx = (raw_index as usize) % 12;
    let degree_in_sign = lon_norm - raw_index * 30.0;
    (sign_idx, degree_in_sign)
}

/// House number (`1..=12`) of `sign_idx` counted inclusively from
/// `lagna_idx`. Both indexes are normalized modulo 12, so values at or
/// above 12 wrap around the zodiac instead of being rejected.
pub fn house_from(sign_idx: usize, lagna_idx: usize) -> u8 {
    ((sign_idx % 12 + 12 - lagna_idx % 12) % 12 + 1) as u8
}
