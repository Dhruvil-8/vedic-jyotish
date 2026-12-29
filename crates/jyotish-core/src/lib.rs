// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure Jyotish arithmetic: signs, nakshatra/pada, DMS, varga rules,
//! and the shared solar helpers ([`solar`]: `sun_crossing_jd` and
//! JD <-> local-tuple conversions, generic over the
//! `jyotish_ephem::Ephemeris` trait). Dasha systems live in the
//! separate `jyotish-dashas` crate.
//!
//! Divisional-sign rules follow PVR Ch. 6 as implemented in PyJHora (parity port).

pub mod dms;
pub mod exact;
pub mod exact_dasha;
pub mod nakshatra;
pub mod signs;
pub mod solar;
pub mod varga;

pub use dms::{degrees_to_dms, dms_to_degrees};
pub use nakshatra::{
    nak_idx_milli, nakshatra_pada, pada_idx_milli, pada_num_milli, NAKSHATRA_NAMES,
};
pub use signs::{house_from, sign_of_longitude, SIGN_CODES};
pub use solar::{jd_local_to_tuple, jd_ut_to_local_tuple, sun_crossing_jd, tuple_to_jd_local};
pub use varga::{varga_in_sign, varga_sign};

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn sign_codes_and_nakshatra_names_keep_source_order() {
        assert_eq!(
            SIGN_CODES,
            ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
        );
        assert_eq!(NAKSHATRA_NAMES.len(), 27);
        assert_eq!(NAKSHATRA_NAMES[0], "Ashwini");
        assert_eq!(NAKSHATRA_NAMES[23], "Shatabhisha");
        assert_eq!(NAKSHATRA_NAMES[26], "Revati");
    }

    #[test]
    fn sign_of_longitude_normalises_negative_and_full_circle() {
        let (idx, deg) = sign_of_longitude(-10.0);
        assert_eq!(idx, 11);
        assert_close(deg, 20.0);

        assert_eq!(sign_of_longitude(0.0), (0, 0.0));
        assert_eq!(sign_of_longitude(360.0), (0, 0.0));
        assert_eq!(sign_of_longitude(390.0), (1, 0.0));

        let (idx, deg) = sign_of_longitude(355.888558);
        assert_eq!(idx, 11);
        assert_close(deg, 25.888558);
    }

    #[test]
    fn house_from_counts_inclusively_from_lagna() {
        assert_eq!(house_from(0, 11), 2);
        assert_eq!(house_from(11, 11), 1);
        assert_eq!(house_from(10, 11), 12);
        assert_eq!(house_from(4, 4), 1);
    }

    #[test]
    fn moon_delhi_nakshatra_pada_float_and_milli_agree() {
        assert_eq!(nakshatra_pada(306.782481), (23, 1));
        assert_eq!(NAKSHATRA_NAMES[23], "Shatabhisha");
        assert_eq!(nak_idx_milli(306_782), 23);
        assert_eq!(pada_num_milli(306_782), 1);
    }

    #[test]
    fn lagna_delhi_nakshatra_pada_float_and_milli_agree() {
        assert_eq!(nakshatra_pada(355.888558), (26, 3));
        assert_eq!(NAKSHATRA_NAMES[26], "Revati");
        // Milli input is truncation int(355.888558 * 1000) = 355_888,
        // matching parity/gen_vectors.py, not rounding to 355_889.
        assert_eq!(nak_idx_milli(355_888), 26);
        assert_eq!(pada_num_milli(355_888), 3);
    }

    #[test]
    fn nakshatra_pada_wraps_and_milli_hits_last_pada() {
        assert_eq!(nakshatra_pada(0.0), (0, 1));
        assert_eq!(nakshatra_pada(360.0), (0, 1));
        assert_eq!(nakshatra_pada(-10.0), nakshatra_pada(350.0));
        assert_eq!(pada_idx_milli(359_999), 107);
        assert_eq!(nak_idx_milli(359_999), 26);
        assert_eq!(pada_num_milli(359_999), 4);
    }

    #[test]
    fn d9_of_delhi_lagna_is_aquarius() {
        // Pisces degree 25.888558 falls in segment 7; the water element
        // starts the navamsa sequence at Cancer (3), and (3 + 7) % 12 = 10.
        let (idx, deg_in_part) = varga_sign(355.888558, 9);
        assert_eq!(idx, 10);
        assert_close(deg_in_part, (25.888558 - 7.0 * (30.0 / 9.0)) * 9.0);
    }

    #[test]
    fn d10_of_delhi_lagna_is_cancer() {
        // Segment 8; an even sign starts from its 9th, then counts 8 on:
        // (11 + 8) % 12 = 7, and (7 + 8) % 12 = 3.
        let (idx, _) = varga_sign(355.888558, 10);
        assert_eq!(idx, 3);
    }

    #[test]
    fn d2_uses_jhora_uma_shambhu_variation() {
        // Delhi Sun at Sagittarius 16.889783 -> Virgo (5), 3.779566 deg.
        let (idx, deg) = varga_sign(256.889783, 2);
        assert_eq!(idx, 5);
        assert_close(deg, 3.779566);

        // Delhi Lagna at Pisces 25.888558 (even sign) -> Aquarius (10),
        // 8.222884 deg; the even-sign hora degree is reckoned backward.
        let (idx, deg) = varga_sign(355.888558, 2);
        assert_eq!(idx, 10);
        assert_close(deg, 8.222884);

        // Aries 7.5 (odd sign) -> Aries (0), 15.0 deg.
        assert_eq!(varga_sign(7.5, 2).0, 0);
        assert_close(varga_sign(7.5, 2).1, 15.0);

        // Taurus 16.0 (even sign) -> Gemini (2), 28.0 deg.
        let (idx, deg) = varga_sign(46.0, 2);
        assert_eq!(idx, 2);
        assert_close(deg, 28.0);
    }

    #[test]
    fn d9_exact_boundary_matches_python_floor_division() {
        // Aries 10.0 -> segment 2 (Gemini), degree 0.0.
        let (idx, deg) = varga_sign(10.0, 9);
        assert_eq!(idx, 2);
        assert_close(deg, 0.0);
        // Aries 20.0 -> segment 5 (Virgo), degree 0.0.
        let (idx, deg) = varga_sign(20.0, 9);
        assert_eq!(idx, 5);
        assert_close(deg, 0.0);
    }

    #[test]
    fn d3_and_d12_of_delhi_lagna() {
        // Segment 2 of Pisces counts 8 signs from Pisces for D3.
        assert_eq!(varga_sign(355.888558, 3).0, 7);
        // Segment 10 counts from Pisces itself for D12.
        assert_eq!(varga_sign(355.888558, 12).0, 9);
    }

    #[test]
    fn d30_uses_fixed_bounds_for_odd_and_even_signs() {
        // Odd sign, degree 4: first bound (Aries).
        assert_eq!(varga_sign(4.0, 30).0, 0);
        // Odd sign, degree 6: second bound (Aquarius).
        assert_eq!(varga_sign(6.0, 30).0, 10);
        // Even sign (Taurus), degree 6: second bound (Virgo).
        assert_eq!(varga_sign(36.0, 30).0, 5);
        // Even sign (Taurus), degree 26: last bound (Scorpio).
        assert_eq!(varga_sign(56.0, 30).0, 7);
        // Half-open [lo, hi) bands match PyJHora's `_d30_ruler_index`
        // (`longitude < bound`) and classical boundary convention.
        assert_eq!(varga_sign(5.0, 30).0, 10); // Aries 5.0 -> second band
        assert_eq!(varga_sign(10.0, 30).0, 8); // Aries 10.0 -> third band
        assert_eq!(varga_sign(18.0, 30).0, 2); // Aries 18.0 -> fourth band
        assert_eq!(varga_sign(25.0, 30).0, 6); // Aries 25.0 -> fifth band
        assert_eq!(varga_sign(35.0, 30).0, 5); // Taurus 5.0 -> second band
        assert_eq!(varga_sign(42.0, 30).0, 11); // Taurus 12.0 -> third band
        assert_eq!(varga_sign(50.0, 30).0, 9); // Taurus 20.0 -> fourth band
        assert_eq!(varga_sign(55.0, 30).0, 7); // Taurus 25.0 -> fifth band
    }

    #[test]
    fn d9_scales_degree_inside_part_audit_example() {
        // Taurus 2.0 deg (absolute 32 deg) is the first D9 part
        // (Capricorn 9) with scaled 2.0 * 9 = 18.0 deg — not the
        // cyclic/unscaled D9 result from `drik.dasavarga_from_long`.
        assert_eq!(varga_sign(32.0, 9), (9, 18.0));
    }

    #[test]
    fn varga_factor_one_and_unknown_factor_count_from_the_sign() {
        let (idx, deg) = varga_sign(355.888558, 1);
        assert_eq!(idx, 11);
        assert_close(deg, 25.888558);

        // Zero is not a usable factor; it falls back to the sign itself
        // instead of dividing by a zero part width.
        assert_eq!(varga_sign(80.0, 0), (2, 20.0));
    }

    #[test]
    fn dms_conversions_round_trip() {
        assert_close(dms_to_degrees(10.0, 30.0, 0.0), 10.5);
        assert_eq!(degrees_to_dms(10.5), (10, 30, 0.0));
        assert_eq!(degrees_to_dms(0.0), (0, 0, 0.0));

        for deg in [25.888558, 306.782481, 355.888558, -10.5] {
            let (d, m, s) = degrees_to_dms(deg);
            assert_close(dms_to_degrees(d as f64, m as f64, s), deg);
        }
    }
}
