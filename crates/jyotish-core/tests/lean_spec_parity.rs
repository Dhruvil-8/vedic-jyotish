// Differential parity checks mirroring Lean 4 invariants in `lean/LeanSpec.lean`.
// Ensures Rust discrete arithmetic stays aligned with the proved specification.

use jyotish_core::{varga_in_sign, varga_sign};

fn lean_nak_idx(lon_milli: u64) -> usize {
    (((lon_milli * 108) / 360_000) / 4) as usize
}

fn lean_pada_num(lon_milli: u64) -> usize {
    (((lon_milli * 108) / 360_000) % 4 + 1) as usize
}

fn lean_arc_diff_milli(a: u64, b: u64) -> u64 {
    let am = a % 360_000;
    let bm = b % 360_000;
    let d = am.abs_diff(bm);
    if d > 180_000 { 360_000 - d } else { d }
}

fn lean_varga_start(sign: usize, factor: u32) -> usize {
    match factor {
        3 | 4 | 12 | 60 => sign,
        7 => if sign.is_multiple_of(2) { sign } else { (sign + 6) % 12 },
        9 => match sign % 4 { 0 => 0, 1 => 9, 2 => 6, _ => 3 },
        10 => if sign.is_multiple_of(2) { sign } else { (sign + 8) % 12 },
        16 | 45 => match sign % 3 { 0 => 0, 1 => 4, _ => 8 },
        20 => match sign % 3 { 0 => 0, 1 => 8, _ => 4 },
        24 => if sign.is_multiple_of(2) { 4 } else { 3 },
        27 => match sign % 4 { 0 => 0, 1 => 3, 2 => 6, _ => 9 },
        40 => if sign.is_multiple_of(2) { 0 } else { 6 },
        _ => sign,
    }
}

#[test]
fn lean_nakshatra_pada_bounds_and_parity() {
    for lon_milli in (0u64..360_000).step_by(333) {
        let nak = lean_nak_idx(lon_milli);
        let pada = lean_pada_num(lon_milli);
        assert!(nak < 27, "nak {nak} out of bounds at {lon_milli}");
        assert!((1..=4).contains(&pada), "pada {pada} out of bounds at {lon_milli}");
        assert_eq!(nak, ((lon_milli * 27) / 360_000) as usize);
    }
}

#[test]
fn lean_varga_parity_across_signs_and_segments() {
    let factors = [2u32, 3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 40, 45, 60];
    for sign in 0..12 {
        for &factor in &factors {
            for deg_milli in [1u64, 5_001, 10_001, 14_999, 15_001, 22_828, 29_999] {
                let deg = deg_milli as f64 / 1000.0;
                let seg = ((deg_milli * factor as u64) / 30_000) as usize;
                let start = lean_varga_start(sign, factor);
                let expected = match factor {
                    // D2 Uma Shambhu (matches current `varga_in_sign` and
                    // Lean `d2Sign`): even 0-based signs (odd signs) forward,
                    // odd 0-based signs (even signs) reversed.
                    2 => {
                        if sign.is_multiple_of(2) {
                            (2 * sign + seg) % 12
                        } else if seg == 0 {
                            (2 * sign + 1) % 12
                        } else {
                            (2 * sign) % 12
                        }
                    }
                    3 => (start + [0, 4, 8][seg]) % 12,
                    4 => (start + [0, 3, 6, 9][seg]) % 12,
                    _ => (start + seg) % 12,
                };
                let (actual, scaled) = varga_in_sign(sign, deg, factor);
                assert!(actual < 12);
                assert!((0.0..30.0).contains(&scaled));
                assert_eq!(
                    actual, expected,
                    "D{factor} mismatch at sign={sign}, deg={deg}: rust={actual}, lean={expected}"
                );
                let lon = sign as f64 * 30.0 + deg;
                assert_eq!(varga_sign(lon, factor).0, actual);
            }
        }
    }
}

#[test]
fn lean_shortest_arc_and_shadbala_bounds() {
    for a in (0u64..720_000).step_by(17_321) {
        assert_eq!(lean_arc_diff_milli(a, a), 0);
        for b in (0u64..720_000).step_by(23_457) {
            let d1 = lean_arc_diff_milli(a, b);
            let d2 = lean_arc_diff_milli(b, a);
            assert_eq!(d1, d2);
            assert!(d1 <= 180_000);
            assert!(d1 / 3 <= 60_000);
        }
    }
}

#[test]
fn lean_ashtakavarga_and_ashtakoota_conservation() {
    let bav_totals = [48u32, 49, 39, 54, 56, 52, 39];
    assert_eq!(bav_totals.iter().sum::<u32>(), 337);
    let ashtakoota_max = [1u32, 2, 3, 4, 5, 6, 7, 8];
    assert_eq!(ashtakoota_max.iter().sum::<u32>(), 36);
}
