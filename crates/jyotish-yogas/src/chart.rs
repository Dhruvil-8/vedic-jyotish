// SPDX-License-Identifier: AGPL-3.0-or-later
//! Chart-position input model.
//!
//! This mirrors the Python `planet_positions` entries
//! `[idx, [rasi, deg]]` consumed by `jhora/horoscope/chart/yoga.py`
//! (`*_from_planet_positions` functions) and by
//! `jhora/horoscope/chart/sphuta.py`: `idx` is the planet id
//! (0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu), `rasi` is the sign index
//! 0..=11 (0=Aries), and `deg` is the degree *within* the sign.
//! Python additionally carries a leading `['L', [rasi, deg]]` lagna
//! entry; here lagna is passed separately to the public functions
//! (`lagna_sign`), per the porting spec. A `planet == 9` entry (`'L'`
//! in the sister `jyotish-sphuta` crate's convention) is tolerated
//! and ignored for planet lookups.

use jyotish_core::sign_of_longitude;

/// Canonical planet names by id, engine order (`service.PLANETS` /
/// `house.planet_list` without glyphs).
pub const PLANET_NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

/// Planet names as rendered by the oracle text block
/// (`utils.PLANET_NAMES` without the trailing glyphs); note the
/// oracle spelling `Kethu` for Ketu and `Raagu` for Rahu.
pub const PLANET_NAMES_ORACLE: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Raagu", "Kethu",
];

/// Sign names in zodiacal order (oracle `utils.RAASI_LIST` without glyphs).
pub const SIGN_NAMES: [&str; 12] = [
    "Aries",
    "Taurus",
    "Gemini",
    "Cancer",
    "Leo",
    "Virgo",
    "Libra",
    "Scorpio",
    "Sagittarius",
    "Capricorn",
    "Aquarius",
    "Pisces",
];

/// Nakshatra names as rendered by the oracle (`utils.NAKSHATRA_LIST`,
/// English/Tamil spellings, without the leading space on Abhijith).
pub const NAKSHATRA_NAMES_ORACLE: [&str; 27] = [
    "Aswini",
    "Bharani",
    "Karthigai",
    "Rohini",
    "Mrigasheesham",
    "Thiruvaathirai",
    "Punarpoosam",
    "Poosam",
    "Aayilyam",
    "Makam",
    "Pooram",
    "Uthiram",
    "Hastham",
    "Chithirai",
    "Swaathi",
    "Visaakam",
    "Anusham",
    "Kaettai",
    "Moolam",
    "Pooraadam",
    "Uthiraadam",
    "Thiruvonam",
    "Avittam",
    "Sadhayam",
    "Poorattathi",
    "Uthirattathi",
    "Revathi",
];

/// One graha placement in a rasi chart.
///
/// `degree` is the degree within the sign (0..30), exactly like
/// `planet_positions[i][1][1]` in Python — not an absolute longitude.
/// Inputs are canonicalised through the absolute longitude
/// (`sign_idx * 30 + degree`, mod 360) when used, so a stray
/// out-of-range degree wraps instead of poisoning sign lookups.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartPosition {
    /// 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu (9 = lagna `'L'`, tolerated).
    pub planet: u8,
    /// Sign index 0..=11 (0=Aries), taken modulo 12 when used.
    pub sign_idx: usize,
    /// Degree within the sign, 0..30.
    pub degree: f64,
}

impl ChartPosition {
    /// Build from an absolute longitude in degrees (any range; wrapped).
    pub fn from_longitude(planet: u8, longitude_deg: f64) -> Self {
        let (sign_idx, degree) = sign_of_longitude(longitude_deg);
        ChartPosition {
            planet,
            sign_idx,
            degree,
        }
    }

    /// Canonical absolute longitude, 0..360.
    pub fn longitude_deg(&self) -> f64 {
        ((self.sign_idx % 12) as f64 * 30.0 + self.degree).rem_euclid(360.0)
    }

    /// Canonical (sign, degree-in-sign) derived from the absolute longitude.
    pub fn canonical_sign_degree(&self) -> (usize, f64) {
        sign_of_longitude(self.longitude_deg())
    }
}

/// Canonicalised lookup built from `&[ChartPosition]`.
///
/// Duplicate entries for one planet keep the last occurrence (Python
/// `planet_positions` has exactly one entry per body). Non-finite
/// degrees and ids > 8 are dropped. Missing bodies stay missing and
/// every consumer treats them as absent (no panics, no invented signs);
/// Python would raise `KeyError` for those checkers, so the Rust
/// divergence for incomplete charts is "checker false / info None"
/// instead of an exception.
#[derive(Debug, Clone)]
pub(crate) struct Chart {
    pub(crate) sign: [Option<usize>; 9],
    pub(crate) longitude: [Option<f64>; 9],
    /// Degree within sign of a `planet == 9` ('L') entry, if supplied.
    /// Needed only for navamsa-lagna computations (e.g. kalpadruma);
    /// `lagna_sign` parameters remain authoritative for the lagna sign.
    pub(crate) lagna_degree: Option<f64>,
}

impl Chart {
    pub(crate) fn from_positions(positions: &[ChartPosition]) -> Self {
        let mut chart = Chart {
            sign: [None; 9],
            longitude: [None; 9],
            lagna_degree: None,
        };
        for pos in positions {
            if pos.planet == 9 {
                if pos.degree.is_finite() && pos.longitude_deg().is_finite() {
                    chart.lagna_degree = Some(pos.canonical_sign_degree().1);
                }
                continue;
            }
            let idx = pos.planet as usize;
            if idx >= 9 || !pos.degree.is_finite() || !pos.longitude_deg().is_finite() {
                continue;
            }
            let lon = pos.longitude_deg();
            let (sign_idx, _) = sign_of_longitude(lon);
            chart.sign[idx] = Some(sign_idx);
            chart.longitude[idx] = Some(lon);
        }
        chart
    }

    pub(crate) fn sign_of(&self, planet: u8) -> Option<usize> {
        self.sign.get(planet as usize).copied().flatten()
    }

    pub(crate) fn longitude_of(&self, planet: u8) -> Option<f64> {
        self.longitude.get(planet as usize).copied().flatten()
    }

    /// Planets 0..=8 present in `sign`, ascending by planet id.
    pub(crate) fn planets_in_sign(&self, sign: usize) -> Vec<u8> {
        (0..=8u8)
            .filter(|&p| self.sign_of(p) == Some(sign % 12))
            .collect()
    }
}

/// Planet names for the given ids, in the order supplied.
pub(crate) fn names_of(ids: &[u8]) -> Vec<String> {
    ids.iter()
        .filter_map(|&p| PLANET_NAMES.get(p as usize))
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_longitude_round_trips_delhi() {
        let p = ChartPosition::from_longitude(0, 256.889783);
        assert_eq!(p.sign_idx, 8);
        assert!((p.degree - 16.889783).abs() < 1e-9);
        assert!((p.longitude_deg() - 256.889783).abs() < 1e-9);
    }

    #[test]
    fn out_of_range_degree_wraps_via_longitude() {
        let p = ChartPosition {
            planet: 0,
            sign_idx: 8,
            degree: 46.889783,
        };
        let (sign, deg) = p.canonical_sign_degree();
        assert_eq!(sign, 9);
        assert!((deg - 16.889783).abs() < 1e-9);
    }
}
