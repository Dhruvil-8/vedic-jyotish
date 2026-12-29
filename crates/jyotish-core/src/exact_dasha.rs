// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pure-integer dasha arithmetic mirroring `lean/LeanSpec.lean`
//! (Vimshottari seed, antardhasa option orderings, and event-seeded
//! Tithi/Karana/Yoga lords).
//!
//! All functions use only `u64` arithmetic with no `f64`, closures, or
//! external crates, so they are suitable targets for Aeneas translation.
//! Lean `Nat` subtraction is truncated at zero; the corresponding Rust
//! operations use `saturating_sub` to match.

fn nak_idx_milli(lon_milli: u64) -> u64 {
    ((lon_milli * 108) / 360_000) / 4
}

/// Starting-lord shift for antardhasa option `opt` 1..6.
/// Mirrors `LeanSpec.antardhasaShift`: options 3/4 start one lord after
/// the parent, options 5/6 one lord before (`+8 mod 9`), 1/2 at the parent.
pub fn antardhasa_shift(opt: u64) -> u64 {
    if opt == 3 || opt == 4 {
        1
    } else if opt == 5 || opt == 6 {
        8
    } else {
        0
    }
}

/// Direction step for antardhasa option `opt` 1..6.
/// Mirrors `LeanSpec.antardhasaStep`: 1/3/5 forward, 2/4/6 backward.
pub fn antardhasa_step(opt: u64) -> u64 {
    if opt == 1 || opt == 3 || opt == 5 {
        1
    } else {
        8
    }
}

/// Child lord-cycle position `i` (`0..8`) for a parent at `md_pos`
/// under antardhasa option `opt`. Mirrors `LeanSpec.antardhasaPos`.
pub fn antardhasa_pos(opt: u64, md_pos: u64, i: u64) -> u64 {
    // Reducing `i` modulo 9 first is exact because the step is multiplied
    // modulo 9, and avoids u64 overflow for very large `i`.
    (md_pos % 9 + antardhasa_shift(opt) + antardhasa_step(opt) * (i % 9)) % 9
}

/// Tithi-to-lord table: 1-based tithi 1..30 mapped to planet id 0..7.
/// Invalid tithis fall back to 0. Mirrors `LeanSpec.tithiSeedLord`.
pub fn tithi_seed_lord(t: u64) -> u64 {
    match t {
        1 | 9 | 16 | 24 => 0,
        2 | 10 | 17 | 25 => 1,
        3 | 11 | 18 | 26 => 2,
        4 | 12 | 19 | 27 => 3,
        5 | 13 | 20 | 28 => 4,
        6 | 14 | 21 | 29 => 5,
        7 | 15 | 22 => 6,
        8 | 23 | 30 => 7,
        _ => 0,
    }
}

/// Karana-to-lord table: `(k - 2) mod 7`, except karana 1 -> 3 Mercury.
/// Mirrors `LeanSpec.karanaSeedLord` (truncated `Nat` subtraction).
pub fn karana_seed_lord(k: u64) -> u64 {
    if k == 1 {
        3
    } else {
        k.saturating_sub(2) % 7
    }
}

/// Yoga-to-lord table: cycle of nine lords Saturn, Mercury, Ketu, Venus,
/// Sun, Moon, Mars, Rahu, Jupiter. Mirrors `LeanSpec.yogaSeedLord`
/// (truncated `Nat` subtraction).
pub fn yoga_seed_lord(y: u64) -> u64 {
    match y.saturating_sub(1) % 9 {
        0 => 6,
        1 => 3,
        2 => 8,
        3 => 5,
        4 => 0,
        5 => 1,
        6 => 2,
        7 => 7,
        _ => 4,
    }
}

/// Unified event-seed dispatcher: kind 0 = Tithi, kind 1 = Karana,
/// kind 2 = Yoga; any other kind falls back to 0.
/// Mirrors `LeanSpec.eventSeedLord`.
pub fn event_seed_lord(kind: u64, index: u64) -> u64 {
    if kind == 0 {
        tithi_seed_lord(index)
    } else if kind == 1 {
        karana_seed_lord(index)
    } else if kind == 2 {
        yoga_seed_lord(index)
    } else {
        0
    }
}

/// Vimshottari lord-cycle position of a nakshatra: `nak % 9`.
/// Mirrors `LeanSpec.lordPosOfNak`.
pub fn lord_pos_of_nak(nak: u64) -> u64 {
    nak % 9
}

/// Planet id (0 Sun .. 8 Ketu) by lord-cycle position:
/// `[8, 5, 0, 1, 2, 7, 4, 6, 3]` (Ketu, Venus, Sun, Moon, Mars, Rahu,
/// Jupiter, Saturn, Mercury). Mirrors `LeanSpec.lordIdOfPos`.
pub fn lord_id_of_pos(lord_pos: u64) -> u64 {
    match lord_pos % 9 {
        0 => 8,
        1 => 5,
        2 => 0,
        3 => 1,
        4 => 2,
        5 => 7,
        6 => 4,
        7 => 6,
        _ => 3,
    }
}

/// Planet id of the Vimshottari lord of a nakshatra.
/// Mirrors `LeanSpec.lordIdOfNak`.
pub fn lord_id_of_nak(nak: u64) -> u64 {
    lord_id_of_pos(lord_pos_of_nak(nak))
}

/// Mahadasha period in milli-years by lord-cycle position:
/// Ketu 7, Venus 20, Sun 6, Moon 10, Mars 7, Rahu 18, Jupiter 16,
/// Saturn 19, Mercury 17. Mirrors `LeanSpec.mdYearsMilli`.
pub fn md_years_milli(lord_pos: u64) -> u64 {
    match lord_pos % 9 {
        0 => 7_000,
        1 => 20_000,
        2 => 6_000,
        3 => 10_000,
        4 => 7_000,
        5 => 18_000,
        6 => 16_000,
        7 => 19_000,
        _ => 17_000,
    }
}

/// Start of nakshatra `nak` in milli-degrees (floored span boundary).
/// Mirrors `LeanSpec.nakStartMilli`.
pub fn nak_start_milli(nak: u64) -> u64 {
    (nak * 360_000) / 27
}

/// End of nakshatra `nak` in milli-degrees (floored span boundary).
/// Mirrors `LeanSpec.nakEndMilli`.
pub fn nak_end_milli(nak: u64) -> u64 {
    ((nak + 1) * 360_000) / 27
}

/// Milli-degrees remaining in the Moon's nakshatra after `moon_milli`.
/// Mirrors `LeanSpec.remainingMilli` (truncated `Nat` subtraction).
pub fn remaining_milli(moon_milli: u64) -> u64 {
    nak_end_milli(nak_idx_milli(moon_milli)).saturating_sub(moon_milli)
}

/// Remaining Vimshottari balance in floored milli-years:
/// remaining fraction times the seed lord's period, floored.
/// Mirrors `LeanSpec.balanceMilliYears`.
pub fn balance_milli_years(moon_milli: u64) -> u64 {
    ((remaining_milli(moon_milli) * 27)
        * md_years_milli(lord_pos_of_nak(nak_idx_milli(moon_milli))))
        / 360_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tithi_seeds_match_lean_examples_and_fallback() {
        assert_eq!(tithi_seed_lord(5), 4);
        assert_eq!(tithi_seed_lord(25), 1);
        assert_eq!(tithi_seed_lord(12), 3);
        assert_eq!(tithi_seed_lord(1), 0);
        assert_eq!(tithi_seed_lord(30), 7);
        // Invalid tithis fall back to 0.
        assert_eq!(tithi_seed_lord(0), 0);
        assert_eq!(tithi_seed_lord(31), 0);
    }

    #[test]
    fn karana_seeds_match_lean_examples_and_wraparound() {
        assert_eq!(karana_seed_lord(9), 0);
        assert_eq!(karana_seed_lord(50), 6);
        assert_eq!(karana_seed_lord(1), 3);
        assert_eq!(karana_seed_lord(2), 0);
        assert_eq!(karana_seed_lord(7), 5);
        // Lean Nat subtraction truncates at zero.
        assert_eq!(karana_seed_lord(0), 0);
    }

    #[test]
    fn yoga_seeds_match_lean_examples_and_cycle() {
        assert_eq!(yoga_seed_lord(16), 2);
        assert_eq!(yoga_seed_lord(22), 5);
        assert_eq!(yoga_seed_lord(1), 6);
        assert_eq!(yoga_seed_lord(9), 4);
        assert_eq!(yoga_seed_lord(10), 6);
        // Lean Nat subtraction truncates at zero.
        assert_eq!(yoga_seed_lord(0), 6);
    }

    #[test]
    fn event_seed_dispatches_by_kind() {
        assert_eq!(event_seed_lord(0, 5), 4);
        assert_eq!(event_seed_lord(1, 50), 6);
        assert_eq!(event_seed_lord(2, 22), 5);
        assert_eq!(event_seed_lord(3, 5), 0);
    }

    #[test]
    fn delhi_moon_306782_vimshottari_values() {
        assert_eq!(nak_idx_milli(306_782), 23);
        assert_eq!(lord_pos_of_nak(23), 5);
        assert_eq!(lord_id_of_pos(5), 7);
        assert_eq!(lord_id_of_nak(23), 7);
        assert_eq!(lord_id_of_nak(0), 8);
        assert_eq!(md_years_milli(5), 18_000);
        assert_eq!(md_years_milli(lord_pos_of_nak(0)), 7_000);
        assert_eq!(nak_start_milli(23), 306_666);
        assert_eq!(nak_end_milli(23), 320_000);
        assert_eq!(remaining_milli(306_782), 13_218);
        assert_eq!(balance_milli_years(306_782), 17_844);
    }

    #[test]
    fn vimshottari_tables_and_bounds() {
        assert_eq!(lord_pos_of_nak(0), 0);
        assert_eq!(lord_pos_of_nak(26), 8);
        let ids = [8, 5, 0, 1, 2, 7, 4, 6, 3];
        let periods = [
            7_000, 20_000, 6_000, 10_000, 7_000, 18_000, 16_000, 19_000, 17_000,
        ];
        for pos in 0..9u64 {
            assert_eq!(lord_id_of_pos(pos), ids[pos as usize]);
            assert_eq!(md_years_milli(pos), periods[pos as usize]);
        }
        assert_eq!(md_years_milli(9), md_years_milli(0));

        // Balance bounds for longitudes inside the circle.
        assert_eq!(balance_milli_years(0), 6_999);
        assert_eq!(balance_milli_years(359_999), 1);

        let mut moon = 0u64;
        while moon < 360_000 {
            let nak = nak_idx_milli(moon);
            let pos = lord_pos_of_nak(nak);
            let bal = balance_milli_years(moon);
            assert!(bal <= md_years_milli(pos));
            assert!(bal <= 20_000);
            assert!(remaining_milli(moon) * 27 <= 360_000);
            moon += 257;
        }
        let near_end = 359_999u64;
        let nak = nak_idx_milli(near_end);
        assert!(balance_milli_years(near_end) <= md_years_milli(lord_pos_of_nak(nak)));
    }

    #[test]
    fn antardhasa_shifts_and_steps_match_lean() {
        assert_eq!(antardhasa_shift(1), 0);
        assert_eq!(antardhasa_shift(2), 0);
        assert_eq!(antardhasa_shift(3), 1);
        assert_eq!(antardhasa_shift(4), 1);
        assert_eq!(antardhasa_shift(5), 8);
        assert_eq!(antardhasa_shift(6), 8);

        for opt in [1u64, 3, 5] {
            assert_eq!(antardhasa_step(opt), 1);
        }
        for opt in [2u64, 4, 6] {
            assert_eq!(antardhasa_step(opt), 8);
        }
    }

    fn antardhasa_row(opt: u64, md_pos: u64) -> [u64; 9] {
        let mut row = [0u64; 9];
        let mut i = 0usize;
        while i < 9 {
            row[i] = antardhasa_pos(opt, md_pos, i as u64);
            i += 1;
        }
        row
    }

    #[test]
    fn antardhasa_option_orderings_match_lean() {
        assert_eq!(antardhasa_row(1, 7), [7, 8, 0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(antardhasa_row(2, 7), [7, 6, 5, 4, 3, 2, 1, 0, 8]);
        assert_eq!(antardhasa_row(3, 7), [8, 0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(antardhasa_row(4, 7), [8, 7, 6, 5, 4, 3, 2, 1, 0]);
        assert_eq!(antardhasa_row(5, 7), [6, 7, 8, 0, 1, 2, 3, 4, 5]);
        assert_eq!(antardhasa_row(6, 7), [6, 5, 4, 3, 2, 1, 0, 8, 7]);

        let mut opt = 1u64;
        while opt <= 6 {
            let mut md_pos = 0u64;
            while md_pos < 9 {
                let mut i = 0u64;
                while i < 9 {
                    assert!(antardhasa_pos(opt, md_pos, i) < 9);
                    i += 1;
                }
                md_pos += 1;
            }
            opt += 1;
        }
    }
}
