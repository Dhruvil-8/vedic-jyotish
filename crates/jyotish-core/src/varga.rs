// SPDX-License-Identifier: AGPL-3.0-or-later
//! Divisional (varga) sign computation.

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

    if factor == 0 {
        return (sign_idx, deg);
    }

    let width = 30.0 / factor as f64;
    let seg_raw = (deg / width).floor();
    let seg = if seg_raw >= factor as f64 {
        (factor - 1) as usize
    } else if seg_raw <= 0.0 {
        0
    } else {
        seg_raw as usize
    };
    let deg_in_part = (deg - seg as f64 * width) * factor as f64;

    let odd = sign_idx.is_multiple_of(2);
    let movable = sign_idx.is_multiple_of(3);
    let fixed = sign_idx % 3 == 1;
    let element = sign_idx % 4;

    if factor == 2 {
        let sun_hora = (odd && seg == 0) || (!odd && seg == 1);
        return (if sun_hora { 4 } else { 3 }, deg_in_part);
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
            let bounds: [(f64, usize); 5] = if odd {
                [(0.0, 0), (5.0, 10), (10.0, 8), (18.0, 2), (25.0, 6)]
            } else {
                [(0.0, 1), (5.0, 5), (12.0, 11), (20.0, 9), (25.0, 7)]
            };
            let mut chosen = bounds[0].1;
            for (lo, sign) in bounds {
                if deg >= lo {
                    chosen = sign;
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
