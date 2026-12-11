// SPDX-License-Identifier: AGPL-3.0-or-later
//! Khanda Khaadyaka alternate-reckoning ahargana epoch - port of
//! PyJHora `jhora/panchanga/khanda_khaadyaka.py`.
//!
//! # What the Python module actually is
//!
//! `khanda_khaadyaka.py` (37 lines) defines **no functions and no
//! astronomy**: it is a `__main__` demo stub (lines 32-37) that
//! builds a place via the legacy `drik1` module, forms a JD with
//! `swe.julday(1997, 3, 21, 12.00)`, and prints two ahargana
//! (days-since-epoch) values from `surya_sidhantha.py`:
//!
//! * `ss.ahargana_khanda_khaadyaka(jd)` - active lambda at
//!   `surya_sidhantha.py:36`: `jd - 1964031`;
//! * `ss.ahargana_graha_laghavam(jd)` - **commented out** at
//!   `surya_sidhantha.py:37` (`#ahargana_graha_laghavam = lambda
//!   jd: jd - 1687850`), so the demo raises `AttributeError` on
//!   its second print in current Python (verified in-session).
//!
//! The substantive Surya Siddhanta mean/true-longitude model
//! lives in `surya_sidhantha.py` and is ported by the sibling
//! `jyotish-surya-siddhanta` crate (which also exposes its own
//! `ahargana_khanda_khaadyaka`); this crate ports only the
//! `khanda_khaadyaka.py` surface: the two epoch aharganas its
//! demo exercises. No tithi/nakshatra reckoning of its own
//! exists in the Python file to port (its `drik1` import is used
//! only for the demo's unused `Place`/`Date` construction).
//!
//! # Service reachability
//!
//! **Not reachable from the hosted service**: no `khanda`
//! reference exists in `app/service.py`, `app/main.py`, or
//! `jhora/horoscope/main.py` (grep-verified), and the only
//! in-tree caller of `ahargana_khanda_khaadyaka` is the demo
//! itself. The internal porting inventory lists the module as alternate-reckoning
//! "port late, low priority". This crate therefore ports the
//! demo semantics as pure data functions, unreachable from the
//! hosted API.
//!
//! # Frames
//!
//! Both ahargana lambdas are bare JD subtractions with no frame
//! conversion in Python. The demo feeds them a UT Julian day
//! (`swe.julday(1997, 3, 21, 12.00)` = 2450529.0), so the Rust
//! parameters are named `jd_ut`; arithmetic is identical for any
//! JD frame the caller supplies. (The sibling
//! `jyotish-surya-siddhanta` crate adapts its copy to local JDs;
//! the subtraction itself is frame-agnostic.)

/// Khanda Khaadyaka epoch JD: `ahargana_khanda_khaadyaka` is
/// `jd - 1964031` (`surya_sidhantha.py:36`, exercised at
/// `khanda_khaadyaka.py:36`).
pub const KHANDA_KHAADYAKA_EPOCH_JD: f64 = 1964031.0;

/// Graha Laghavam epoch JD from the commented-out lambda
/// (`surya_sidhantha.py:37`): `jd - 1687850`.
pub const GRAHA_LAGHAVAM_EPOCH_JD: f64 = 1687850.0;

/// Demo instant of `khanda_khaadyaka.py:34-35`:
/// `swe.julday(1997, 3, 21, 12.00)` (UT) = 2450529.0.
pub const DEMO_JD_UT: f64 = 2450529.0;

/// Khanda Khaadyaka ahargana (days since the Khanda Khaadyaka
/// epoch) for a Julian day: `jd - 1964031`
/// (`surya_sidhantha.py:36`, called from
/// `khanda_khaadyaka.py:36`). Pure arithmetic on the supplied JD
/// (UT frame in the Python demo; see module docs); negative
/// before the epoch, exactly as Python.
pub fn ahargana_khanda_khaadyaka(jd_ut: f64) -> f64 {
    jd_ut - KHANDA_KHAADYAKA_EPOCH_JD
}

/// Graha Laghavam ahargana: `jd - 1687850`, from the lambda
/// **commented out** at `surya_sidhantha.py:37`. The Python demo
/// (`khanda_khaadyaka.py:37`) crashes with `AttributeError` when
/// calling it; this port supplies the commented formula so the
/// demo's second value is computable, flagged here as
/// commented-out upstream. Pure arithmetic, as above.
pub fn ahargana_graha_laghavam(jd_ut: f64) -> f64 {
    jd_ut - GRAHA_LAGHAVAM_EPOCH_JD
}

#[cfg(test)]
mod tests {
    use super::*;

    // Oracle values recorded by direct read-only Python calls in
    // session (py -3.11, sys.path to PyJHora-HF-Space):
    //   ss.ahargana_khanda_khaadyaka(2450529.0)        == 486498.0
    //   ss.ahargana_khanda_khaadyaka(2451545.0)        == 487514.0
    //   ss.ahargana_khanda_khaadyaka(2447892.7944444446) == 483861.7944444446
    //   ss.ahargana_khanda_khaadyaka(1964031.0)        == 0.0
    //   ss.ahargana_khanda_khaadyaka(2451544.5)        == 487513.5
    //   ss.ahargana_graha_laghavam: AttributeError in Python
    //   (surya_sidhantha.py:37 commented out); values below are
    //   the commented lambda jd - 1687850 evaluated directly.
    #[test]
    fn khanda_ahargana_matches_oracle_values() {
        assert_eq!(ahargana_khanda_khaadyaka(DEMO_JD_UT), 486498.0);
        assert_eq!(ahargana_khanda_khaadyaka(2451545.0), 487514.0);
        assert_eq!(
            ahargana_khanda_khaadyaka(2447892.7944444446),
            483861.7944444446
        );
        assert_eq!(ahargana_khanda_khaadyaka(KHANDA_KHAADYAKA_EPOCH_JD), 0.0);
        assert_eq!(ahargana_khanda_khaadyaka(2451544.5), 487513.5);
        // Pre-epoch values go negative, exactly as Python.
        assert_eq!(ahargana_khanda_khaadyaka(1687850.0), -276181.0);
    }

    #[test]
    fn graha_laghavam_matches_commented_lambda() {
        assert_eq!(ahargana_graha_laghavam(DEMO_JD_UT), 762679.0);
        assert_eq!(ahargana_graha_laghavam(2451545.0), 763695.0);
        assert_eq!(ahargana_graha_laghavam(GRAHA_LAGHAVAM_EPOCH_JD), 0.0);
        assert_eq!(ahargana_graha_laghavam(2451544.5), 763694.5);
    }

    #[test]
    fn demo_constants_match_python_demo_inputs() {
        // khanda_khaadyaka.py:34-35: Date(1997,3,21), swe.julday(...,12.00).
        assert_eq!(DEMO_JD_UT, 2450529.0);
        assert_eq!(KHANDA_KHAADYAKA_EPOCH_JD, 1964031.0);
        assert_eq!(GRAHA_LAGHAVAM_EPOCH_JD, 1687850.0);
    }
}
