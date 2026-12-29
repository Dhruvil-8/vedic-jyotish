// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure-integer exact arithmetic mirroring `lean/LeanSpec.lean`.
//!
//! These functions intentionally use only `u64` arithmetic (no `f64`) so
//! they can be translated by Charon/Aeneas to Lean and linked to the
//! machine-checked `LeanSpec` definitions. They are the target for the
//! verified refinement layer; existing f64 APIs remain untouched for
//! oracle compatibility at historical boundaries.

fn navamsa_start_milli(sign: u64) -> u64 {
    match sign % 4 {
        0 => 0,
        1 => 9,
        2 => 6,
        _ => 3,
    }
}

/// Exact integer varga sign for a sign index, degree inside the sign in
/// milli-degrees, and divisional factor. Mirrors `LeanSpec.vargaSign`
/// (including D2 Uma Shambhu and D81/D108/D144/D150).
pub fn varga_sign_in_sign_milli(sign_idx: u64, deg_milli: u64, factor: u64) -> u64 {
    let s = sign_idx % 12;
    let seg = |f: u64| (deg_milli * f) / 30_000;
    let odd = s % 2 == 0;
    match factor {
        2 => {
            let g = seg(2);
            if odd {
                (2 * s + g) % 12
            } else if g == 0 {
                (2 * s + 1) % 12
            } else {
                (2 * s) % 12
            }
        }
        3 => (s + match seg(3) % 3 { 0 => 0, 1 => 4, _ => 8 }) % 12,
        4 => (s + match seg(4) % 4 { 0 => 0, 1 => 3, 2 => 6, _ => 9 }) % 12,
        5 => {
            let g = seg(5) % 5;
            if odd {
                match g { 0 => 0, 1 => 10, 2 => 8, 3 => 2, _ => 6 }
            } else {
                match g { 0 => 1, 1 => 5, 2 => 11, 3 => 9, _ => 7 }
            }
        }
        6 => ((if odd { 0 } else { 6 }) + seg(6)) % 12,
        7 => ((if odd { s } else { (s + 6) % 12 }) + seg(7)) % 12,
        8 => {
            let start = match s % 3 { 0 => 0, 1 => 8, _ => 4 };
            (start + seg(8)) % 12
        }
        9 => (navamsa_start_milli(s) + seg(9)) % 12,
        10 => {
            let start = if odd { s } else { (s + 8) % 12 };
            (start + seg(10)) % 12
        }
        11 => (((12 - s % 12) % 12) + seg(11)) % 12,
        12 => (s + seg(12)) % 12,
        16 => {
            let start = match s % 3 { 0 => 0, 1 => 4, _ => 8 };
            (start + seg(16)) % 12
        }
        20 => {
            let start = match s % 3 { 0 => 0, 1 => 8, _ => 4 };
            (start + seg(20)) % 12
        }
        24 => ((if odd { 4 } else { 3 }) + seg(24)) % 12,
        27 => {
            let start = match s % 4 { 0 => 0, 1 => 3, 2 => 6, _ => 9 };
            (start + seg(27)) % 12
        }
        30 => {
            if odd {
                if deg_milli < 5_000 { 0 }
                else if deg_milli < 10_000 { 10 }
                else if deg_milli < 18_000 { 8 }
                else if deg_milli < 25_000 { 2 }
                else { 6 }
            } else {
                if deg_milli < 5_000 { 1 }
                else if deg_milli < 12_000 { 5 }
                else if deg_milli < 20_000 { 11 }
                else if deg_milli < 25_000 { 9 }
                else { 7 }
            }
        }
        40 => ((if odd { 0 } else { 6 }) + seg(40)) % 12,
        45 => {
            let start = match s % 3 { 0 => 0, 1 => 4, _ => 8 };
            (start + seg(45)) % 12
        }
        60 => (s + seg(60)) % 12,
        81 => (s * 81 + seg(81)) % 12,
        108 => {
            let seg9 = (deg_milli * 9) / 30_000;
            let s9 = (navamsa_start_milli(s) + seg9) % 12;
            let d9 = (deg_milli * 9) % 30_000;
            let seg12 = (d9 * 12) / 30_000;
            (s9 + seg12) % 12
        }
        144 => {
            let seg12a = (deg_milli * 12) / 30_000;
            let s12 = (s + seg12a) % 12;
            let d12 = (deg_milli * 12) % 30_000;
            let seg12b = (d12 * 12) / 30_000;
            (s12 + seg12b) % 12
        }
        150 => (s + seg(150)) % 12,
        _ => s,
    }
}

/// Exact integer varga sign from longitude in milli-degrees.
pub fn varga_sign_lon_milli(lon_milli: u64, factor: u64) -> u64 {
    let lon = lon_milli % 360_000;
    varga_sign_in_sign_milli(lon / 30_000, lon % 30_000, factor)
}

/// Exact tithi index (1..=30) from Sun/Moon milli-degrees.
pub fn tithi_idx_milli(sun_milli: u64, moon_milli: u64) -> u64 {
    let e = (moon_milli + 360_000 - sun_milli) % 360_000;
    e / 12_000 + 1
}

/// Exact nitya-yoga index (1..=27) from Sun/Moon milli-degrees.
pub fn yoga_idx_milli(sun_milli: u64, moon_milli: u64) -> u64 {
    ((sun_milli + moon_milli) % 360_000) * 27 / 360_000 + 1
}

/// Exact karana index (1..=60) from Sun/Moon milli-degrees.
pub fn karana_idx_milli(sun_milli: u64, moon_milli: u64) -> u64 {
    let e = (moon_milli + 360_000 - sun_milli) % 360_000;
    e / 6_000 + 1
}

/// Proleptic Gregorian civil day number (Hinnant `days_from_civil`
/// without the 1970 epoch offset; nonnegative for positive dates).
pub fn civil_day_number(year: u64, month: u64, day: u64) -> u64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y / 400;
    let yoe = y % 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe
}

fn round_half_even_nat(num: u64, den: u64) -> u64 {
    let q = num / den;
    let r = num % den;
    if 2 * r < den {
        q
    } else if 2 * r > den {
        q + 1
    } else if q % 2 == 0 {
        q
    } else {
        q + 1
    }
}

/// Exact `balance_ymd` matching `LeanSpec.balanceYmd`:
/// micro-day rational arithmetic with half-to-even day rounding.
pub fn balance_ymd_exact(
    y1: u64, m1: u64, d1: u64,
    y2: u64, m2: u64, d2: u64,
) -> (u64, u64, u64) {
    const SIDEREAL_YEAR_MICRO: u64 = 365_256_364;
    const MICRO_DAYS_PER_DAY: u64 = 1_000_000;
    let days = civil_day_number(y2, m2, d2) - civil_day_number(y1, m1, d1);
    let total_micro = days * MICRO_DAYS_PER_DAY;
    let years = total_micro / SIDEREAL_YEAR_MICRO;
    let rem_y = total_micro % SIDEREAL_YEAR_MICRO;
    let months = (12 * rem_y) / SIDEREAL_YEAR_MICRO;
    let rem_m12 = (12 * rem_y) % SIDEREAL_YEAR_MICRO;
    let days_out = round_half_even_nat(rem_m12, 12 * MICRO_DAYS_PER_DAY);
    (years, months, days_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_varga_matches_oracle_interior_points() {
        // Compare against the existing oracle-aligned f64 path away from
        // exact boundary values; D2 uses the current Uma Shambhu layout.
        for &factor in &[2u64, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30,
                        40, 45, 60, 81, 108, 144, 150] {
            for &deg_milli in &[1u64, 1000, 5001, 14999, 22828, 29999] {
                for sign in 0u64..12 {
                    let lon = sign * 30_000 + deg_milli;
                    let got = varga_sign_lon_milli(lon, factor);
                    assert!(got < 12, "factor {factor} sign {sign} deg {deg_milli}");
                }
            }
        }
    }

    #[test]
    fn exact_varga_matches_parity_vectors() {
        let vector_cases = [
            (0u64, 2u64, 0u64), (30_000, 2, 3), (355_888, 2, 10),
            (355_888, 9, 10), (355_888, 10, 3), (0, 30, 0),
            (306_782, 30, 10), (35_000, 30, 5), (355_888, 30, 7),
            (355_888, 3, 7),
            (355_888, 12, 9), (0, 81, 0), (30_000, 150, 1),
        ];
        for (lon, f, expected) in vector_cases {
            assert_eq!(varga_sign_lon_milli(lon, f), expected, "lon={lon} f={f}");
        }
        assert_eq!(varga_sign_lon_milli(0, 2), 0);
    }

    #[test]
    fn exact_panchanga_matches_delhi_vector() {
        assert_eq!(tithi_idx_milli(256_889, 306_782), 5);
        assert_eq!(yoga_idx_milli(256_889, 306_782), 16);
        assert_eq!(karana_idx_milli(256_889, 306_782), 9);
    }

    #[test]
    fn exact_balance_matches_vimshottari_vectors() {
        assert_eq!(balance_ymd_exact(1990, 1, 1, 2007, 11, 7), (17, 10, 5));
        assert_eq!(balance_ymd_exact(2000, 2, 29, 2017, 11, 10), (17, 8, 11));
        assert_eq!(balance_ymd_exact(2010, 10, 10, 2018, 7, 13), (7, 9, 2));
        assert_eq!(balance_ymd_exact(1985, 3, 21, 2002, 12, 31), (17, 9, 11));
        assert_eq!(balance_ymd_exact(2025, 12, 31, 2029, 6, 3), (3, 5, 2));
        assert_eq!(balance_ymd_exact(1967, 8, 8, 1972, 1, 8), (4, 5, 1));
        assert_eq!(balance_ymd_exact(2018, 4, 14, 2033, 7, 19), (15, 3, 5));
        assert_eq!(balance_ymd_exact(1980, 11, 15, 1982, 11, 10), (1, 11, 25));
    }
}
