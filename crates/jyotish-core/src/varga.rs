// SPDX-License-Identifier: AGPL-3.0-or-later
//! Divisional (varga) sign computation.

/// Sign index and scaled degree-in-part for `(sign_idx, deg)` under
/// divisional factor `factor`.
///
/// `sign_idx` is 0..12 (Aries..Pisces) and `deg` is the degree inside that
/// sign (0..30). Taking the sign and degree separately avoids the 1-ulp
/// loss of reconstructing `sign_idx * 30.0 + deg` for callers that already
/// hold a parsed sign/degree pair.
pub fn varga_in_sign(sign_idx: usize, deg: f64, factor: u32) -> (usize, f64) {
    debug_assert!(deg.is_finite());
    let sign_idx = sign_idx % 12;

    if factor == 0 {
        return (sign_idx, deg);
    }

    let width = 30.0 / factor as f64;
    // Match PyJHora's `int(long // f1)` and `(long * dvf) % 30.0`.
    // Python's float `//` uses the same fmod-style remainder semantics as
    // Rust's `%`; using `round` after removing the remainder avoids the
    // quotient rounding up to the next segment at exact boundaries.
    let rem = deg % width;
    let seg_raw = ((deg - rem) / width).round();
    let seg = if seg_raw >= factor as f64 {
        (factor - 1) as usize
    } else if seg_raw <= 0.0 {
        0
    } else {
        seg_raw as usize
    };
    let deg_in_part = (deg * factor as f64) % 30.0;

    let odd = sign_idx.is_multiple_of(2);
    let movable = sign_idx.is_multiple_of(3);
    let fixed = sign_idx % 3 == 1;
    let element = sign_idx % 4;

    if factor == 2 {
        // JHora / PyJHora default: Uma Shambhu variation
        // (`__parivritti_even_reverse`, dvf=2). Odd signs count forward in
        // pairs; even signs count the two horas in reverse. This is the
        // `D-2 (US)` chart shown by Jagannatha Hora.
        let sign = if odd {
            ((2 * sign_idx) + seg) % 12
        } else if seg == 0 {
            (2 * sign_idx + 1) % 12
        } else {
            (2 * sign_idx) % 12
        };
        // PyJHora reckons the even-sign hora longitude backward from the end
        // of the sign (`__parivritti_even_reverse`).
        let d = if odd {
            deg_in_part
        } else {
            let mut v = 30.0 - deg_in_part;
            if v >= 30.0 {
                v -= 30.0;
            }
            v
        };
        return (sign, d);
    }

    if factor == 81 {
        // Default method 1: parivritti-cyclic D81 (`__parivritti_cyclic`).
        return ((sign_idx * 81 + seg) % 12, deg_in_part);
    }
    if factor == 108 {
        // Default method 1: D9 (method 1) composed with D12 (method 1).
        let (s9, d9) = varga_in_sign(sign_idx, deg, 9);
        return varga_in_sign(s9, d9, 12);
    }
    if factor == 144 {
        // Default method 1: D12 (method 1) composed with D12 (method 1).
        let (s12, d12) = varga_in_sign(sign_idx, deg, 12);
        return varga_in_sign(s12, d12, 12);
    }

    let start = match factor {
        3 | 4 | 12 | 60 => sign_idx,
        5 => {
            let sequence: [usize; 5] = if odd {
                [0, 10, 8, 2, 6]
            } else {
                [1, 5, 11, 9, 7]
            };
            return (sequence[seg], deg_in_part);
        }
        6 | 40 => {
            if odd {
                0
            } else {
                6
            }
        }
        7 => {
            if odd {
                sign_idx
            } else {
                (sign_idx + 6) % 12
            }
        }
        8 => {
            if movable {
                0
            } else if fixed {
                8
            } else {
                4
            }
        }
        9 => match element {
            0 => 0,
            1 => 9,
            2 => 6,
            _ => 3,
        },
        10 => {
            if odd {
                sign_idx
            } else {
                (sign_idx + 8) % 12
            }
        }
        11 => (12 - sign_idx) % 12,
        16 => {
            if movable {
                0
            } else if fixed {
                4
            } else {
                8
            }
        }
        20 => {
            if movable {
                0
            } else if fixed {
                8
            } else {
                4
            }
        }
        24 => {
            if odd {
                4
            } else {
                3
            }
        }
        27 => match element {
            0 => 0,
            1 => 3,
            2 => 6,
            _ => 9,
        },
        30 => {
            // Classical Trimsamsa bands are half-open [lo, hi):
            // matches PyJHora `_d30_ruler_index` (`longitude < bound`).
            // `trimsamsa_chart` itself uses inclusive `<=` with first
            // match, which puts exact boundary degrees in the previous
            // band; Rust uses the intended half-open partition
            // (documented correctness divergence at exact boundaries).
            let bounds: [(f64, f64, usize); 5] = if odd {
                [
                    (0.0, 5.0, 0),
                    (5.0, 10.0, 10),
                    (10.0, 18.0, 8),
                    (18.0, 25.0, 2),
                    (25.0, 30.0, 6),
                ]
            } else {
                [
                    (0.0, 5.0, 1),
                    (5.0, 12.0, 5),
                    (12.0, 20.0, 11),
                    (20.0, 25.0, 9),
                    (25.0, 30.0, 7),
                ]
            };
            let mut chosen = bounds[4].2;
            for (lo, hi, sign) in bounds {
                if deg >= lo && deg < hi {
                    chosen = sign;
                    break;
                }
            }
            return (chosen, deg_in_part);
        }
        45 => {
            if movable {
                0
            } else if fixed {
                4
            } else {
                8
            }
        }
        _ => sign_idx,
    };

    let final_sign = if factor == 3 {
        (start + [0, 4, 8][seg]) % 12
    } else if factor == 4 {
        (start + [0, 3, 6, 9][seg]) % 12
    } else {
        (start + seg) % 12
    };
    (final_sign, deg_in_part)
}

/// Sign index and scaled degree-in-part for `lon` under divisional factor
/// `factor` (for example 9 for the navamsa).
///
/// The degree is the position inside the divisional part scaled back to a
/// `0..30` range. Starting-sign rules follow the classical scheme for each
/// factor; an unrecognised factor counts parts from the sign itself. A
/// factor of zero likewise returns the sign itself, avoiding a degenerate
/// part width.
///
/// Unknown factors (including 0) count from the sign itself — validate
/// factor at call sites; a typo produces a plausible-but-wrong sign.
pub fn varga_sign(lon: f64, factor: u32) -> (usize, f64) {
    debug_assert!(lon.is_finite());
    let lon_norm = lon.rem_euclid(360.0);
    let sign_idx = ((lon_norm / 30.0).floor() as usize) % 12;
    let deg = lon_norm.rem_euclid(30.0);
    varga_in_sign(sign_idx, deg, factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f64_varga_signs_match_exact_integer_rules_on_interior_milli_points() {
        let factors = [
            2u32, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144,
            150,
        ];
        let deg_milli = [1u64, 1000, 5001, 14999, 22828, 29999];
        for &factor in &factors {
            for sign in 0..12usize {
                for &milli in &deg_milli {
                    // The f64 oracle path intentionally keeps its own
                    // floating-point boundary convention (e.g. D9 at
                    // exactly 10.0 deg gives segment 2, while the
                    // integer floor formula gives segment 3). Compare
                    // only interior points where both semantics agree.
                    if (milli * factor as u64) % 30_000 == 0 {
                        continue;
                    }
                    let (got, _) = varga_in_sign(sign, milli as f64 / 1000.0, factor);
                    let exact =
                        crate::exact::varga_sign_in_sign_milli(sign as u64, milli, factor as u64);
                    assert_eq!(
                        got as u64, exact,
                        "factor D{factor} sign={sign} deg_milli={milli}"
                    );
                }
            }
        }
    }
}
