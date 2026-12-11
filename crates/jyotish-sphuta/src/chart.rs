// SPDX-License-Identifier: AGPL-3.0-or-later
//! Chart-position input shared by the dosha and argala ports.
//!
//! Python/service input shapes this replaces:
//! * `charts.rasi_chart(jd, place)` returns
//!   `[['L', (rasi, deg_in_sign)], [0, (rasi, deg)], ..., [8, (rasi, deg)]]`
//!   (`planet_positions`), used by `dosha.manglik/pitru_dosha/...` and reduced
//!   by `utils.get_house_planet_list_from_planet_positions` to a 12-entry
//!   house-to-planets string list such as `['', '', '4', '8', ... '3/5/7', '1', 'L']`.
//! * `app/service.py:_house_list_strings` builds the same list but joins
//!   tokens *without* `'/'` (`'357'`, `'06'`); see the argala module docs for
//!   the consequences in `service.argala_block`.
//!
//! [`ChartPosition`] is the numeric equivalent of one `planet_positions`
//! entry, plus lagna as `planet == 9` (Python `'L'`, always entry 0).

use jyotish_core::sign_of_longitude;

/// Planet names by ID 0..=8, in the engine/service order
/// (`house.planet_list` / `service.PLANETS`).
pub const PLANET_NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

/// Planet ID used for lagna in [`ChartPosition::planet`]
/// (Python's `'L'` / `const._ascendant_symbol`).
pub const LAGNA_ID: u8 = 9;

/// One body (planet 0..=8, or lagna 9) in a rasi chart.
///
/// `degree` is the degree *within the sign* (`0..30`), exactly like
/// `planet_positions[i][1][1]` in Python — not an absolute longitude.
/// Use [`ChartPosition::from_longitude`] to build one from an absolute
/// longitude. Inputs outside `0..30` are canonicalised internally via the
/// absolute longitude (`sign_idx * 30 + degree`, mod 360), so a stray
/// out-of-range degree wraps instead of poisoning sign lookups.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartPosition {
    /// 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu, 9=lagna (`'L'`).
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

    /// Canonical absolute longitude, `0..360`:
    /// `(sign_idx % 12) * 30 + degree`, wrapped.
    pub fn longitude_deg(&self) -> f64 {
        ((self.sign_idx % 12) as f64 * 30.0 + self.degree).rem_euclid(360.0)
    }
}

/// Canonicalised chart lookup built from `&[ChartPosition]`.
///
/// Duplicate entries for one planet keep the last occurrence (Python
/// `planet_positions` has exactly one entry per body; callers should too).
/// Non-finite degrees are dropped. Missing bodies stay missing and every
/// consumer below treats them as "absent" (no panics, no invented signs).
#[derive(Debug, Clone)]
pub(crate) struct Chart {
    pub(crate) sign: [Option<usize>; 10],
    pub(crate) deg_in_sign: [Option<f64>; 10],
}

impl Chart {
    pub(crate) fn from_positions(positions: &[ChartPosition]) -> Self {
        let mut chart = Chart {
            sign: [None; 10],
            deg_in_sign: [None; 10],
        };
        for pos in positions {
            let idx = pos.planet as usize;
            if idx >= 10 || !pos.degree.is_finite() {
                continue;
            }
            let (sign_idx, degree) = sign_of_longitude(pos.longitude_deg());
            chart.sign[idx] = Some(sign_idx);
            chart.deg_in_sign[idx] = Some(degree);
        }
        chart
    }

    pub(crate) fn sign_of(&self, planet: u8) -> Option<usize> {
        self.sign.get(planet as usize).copied().flatten()
    }

    pub(crate) fn degree_of(&self, planet: u8) -> Option<f64> {
        self.deg_in_sign.get(planet as usize).copied().flatten()
    }

    pub(crate) fn longitude_of(&self, planet: u8) -> Option<f64> {
        match (self.sign_of(planet), self.degree_of(planet)) {
            (Some(s), Some(d)) => Some(s as f64 * 30.0 + d),
            _ => None,
        }
    }

    pub(crate) fn lagna_sign(&self) -> Option<usize> {
        self.sign_of(LAGNA_ID)
    }

    /// Planets 0..=8 (lagna excluded) in `sign`, ascending by planet ID.
    /// Python `utils.get_house_planet_list_from_planet_positions` preserves
    /// `planet_positions` order (lagna first, then 0..8); ascending planet
    /// order is the same planet sequence with lagna removed.
    pub(crate) fn planets_in_sign(&self, sign: usize) -> Vec<u8> {
        (0..=8u8)
            .filter(|&p| self.sign_of(p) == Some(sign % 12))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_longitude_round_trips_delhi() {
        let p = ChartPosition::from_longitude(0, 256.89);
        assert_eq!(p.sign_idx, 8);
        assert!((p.degree - 16.89).abs() < 1e-9);
        assert!((p.longitude_deg() - 256.89).abs() < 1e-9);
        let l = ChartPosition::from_longitude(LAGNA_ID, 355.89);
        assert_eq!((l.sign_idx, l.planet), (11, 9));
    }

    #[test]
    fn lagna_id_reexported_at_crate_root() {
        assert_eq!(crate::LAGNA_ID, LAGNA_ID);
        assert_eq!(crate::LAGNA_ID, 9);
    }
}
