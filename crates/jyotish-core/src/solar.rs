// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared solar helpers (extracted from the former `dashas` module
//! when dashas became its own crate, Module 4b restructure):
//! trait-based `swe.solcross_ut` analogue ([`sun_crossing_jd`]) and
//! proleptic-Gregorian JD <-> local-tuple conversions. These stay
//! in `jyotish-core` because sibling crates (tajaka, annual, rasi
//! dashas) depend on them via `jyotish_core::` root re-exports;
//! the dashas crate (`jyotish-dashas`) calls them via
//! `jyotish_core::solar::` / root re-exports. Implementations are
//! verbatim from the former `dashas/mod.rs`.

use jyotish_ephem::Ephemeris;

/// Planet ID for the Sun in [`Ephemeris::planet_longitude`].
pub const SUN_ID: u8 = 0;

/// Planet ID for the Moon in [`Ephemeris::planet_longitude`].
pub const MOON_ID: u8 = 1;

// ---------------------------------------------------------------------------
// JD <-> Gregorian tuple conversion (revjul-equivalent, proleptic Gregorian)
// ---------------------------------------------------------------------------

/// Days from civil 1970-01-01 (Hinnant's `days_from_civil`).
///
/// Valid proleptic-Gregorian dates with years `1..=9999` route through
/// [`crate::exact::civil_day_number`] (the verified integer definition, which
/// has no epoch offset); the signed fallback preserves the historical formula
/// for out-of-range or non-positive years.
fn days_from_civil(y_in: i64, m: i64, d: i64) -> i64 {
    if (1..=9999).contains(&y_in) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return crate::exact::civil_day_number(y_in as u64, m as u64, d as u64) as i64 - 719_468;
    }
    let y = if m <= 2 { y_in - 1 } else { y_in };
    let era = y.div_euclid(400);
    let yoe = y - era * 400; // [0, 399]
    let mp = if m > 2 { m - 3 } else { m + 9 }; // [0, 11]
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// `(year, month, day)` from days since civil 1970-01-01
/// (Hinnant's `civil_from_days`).
fn civil_from_days(z_in: i64) -> (i64, i64, i64) {
    let z = z_in + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Convert a *local* Julian day to `(year, month, day, fractional_hour)`
/// local tuple. Equivalent to `swe.revjul(jd_local, swe.GREG_CAL)` for
/// modern dates: the civil date is determined by `floor(jd + 0.5)`
/// (JD days start at noon) and the fractional hour is the time since
/// local midnight.
pub fn jd_local_to_tuple(jd_local: f64) -> (i64, i64, i64, f64) {
    let shifted = jd_local + 0.5;
    let jdn = shifted.floor() as i64;
    let frac_day = shifted - jdn as f64;
    let (y, m, d) = civil_from_days(jdn - 2440588);
    (y, m, d, frac_day * 24.0)
}

/// Convert a local `(year, month, day, fractional_hour)` tuple back to a
/// local Julian day (inverse of [`jd_local_to_tuple`]; mirrors
/// `utils.julian_day_number(Date(y, m, d), (fh, 0, 0))`).
pub fn tuple_to_jd_local(t: (i64, i64, i64, f64)) -> f64 {
    let (y, m, d, fh) = t;
    days_from_civil(y, m, d) as f64 + 2440588.0 - 0.5 + fh / 24.0
}

/// Local tuple for a UT Julian day at timezone offset `tz_hours`
/// (east positive), i.e. `jd_local_to_tuple(jd_ut + tz_hours / 24)`.
/// See the module docs for how this differs from `utils.jd_to_local`
/// at day boundaries.
pub fn jd_ut_to_local_tuple(jd_ut: f64, tz_hours: f64) -> (i64, i64, i64, f64) {
    jd_local_to_tuple(jd_ut + tz_hours / 24.0)
}

// ---------------------------------------------------------------------------
// Sun crossings (trait-based swe.solcross_ut) and true-sidereal boundaries
// ---------------------------------------------------------------------------

/// Normalised sidereal Sun longitude (0..360) from the ephemeris.
fn sun_lon_norm<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    let lon = eph.planet_longitude(jd_ut, SUN_ID)?;
    if !lon.is_finite() {
        return Err(format!(
            "sun_crossing_jd: ephemeris returned non-finite Sun longitude {lon} at JD(UT) {jd_ut}"
        ));
    }
    Ok(lon.rem_euclid(360.0))
}

/// Smallest signed angular difference `target - lon`, in [-180, 180):
/// `((target - lon + 540) mod 360) - 180` (brief/Python `%` form; the
/// `+540` keeps the operand positive for normalised inputs).
fn signed_delta_deg(target_norm: f64, lon_norm: f64) -> f64 {
    (target_norm - lon_norm + 540.0).rem_euclid(360.0) - 180.0
}

/// Bisect a bracket `[lo, hi]` (JD UT) on which the signed delta goes
/// from positive at `lo` to negative at `hi` (Sun longitude increasing
/// through the target) down to width < 1e-7 day (~0.01 s).
fn bisect_sun_crossing<E: Ephemeris>(
    eph: &E,
    target_norm: f64,
    lo: f64,
    hi: f64,
) -> Result<f64, String> {
    let (mut lo, mut hi) = (lo, hi);
    for _ in 0..200 {
        if hi - lo < 1e-7 {
            break;
        }
        let mid = 0.5 * (lo + hi);
        let d = signed_delta_deg(target_norm, sun_lon_norm(eph, mid)?);
        if d > 0.0 {
            lo = mid;
        } else if d < 0.0 {
            hi = mid;
        } else {
            return Ok(mid);
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Solve a bracketed crossing with a safeguarded Newton iteration.
/// Each step uses one backend call returning both longitude and exact
/// speed ([`Ephemeris::planet_longitude_and_speed`]), so a typical
/// crossing converges in 4-6 evaluations instead of the ~24 a pure
/// bisection needs for the same < 1e-7 day accuracy. The bracket is
/// maintained at every step; a non-positive/invalid speed falls back to
/// the bracket midpoint, and an invalid initial bracket falls back to
/// [`bisect_sun_crossing`].
fn solve_sun_crossing<E: Ephemeris>(
    eph: &E,
    target_norm: f64,
    lo: f64,
    hi: f64,
) -> Result<f64, String> {
    let (mut lo, mut hi) = (lo, hi);
    let dlo = signed_delta_deg(target_norm, sun_lon_norm(eph, lo)?);
    let dhi = signed_delta_deg(target_norm, sun_lon_norm(eph, hi)?);
    if !(dlo > 0.0 && dhi < 0.0) {
        return bisect_sun_crossing(eph, target_norm, lo, hi);
    }
    let mut x = 0.5 * (lo + hi);
    for _ in 0..24 {
        let (lon, speed) = eph.planet_longitude_and_speed(x, SUN_ID)?;
        if !lon.is_finite() || !speed.is_finite() {
            return bisect_sun_crossing(eph, target_norm, lo, hi);
        }
        let d = signed_delta_deg(target_norm, lon.rem_euclid(360.0));
        if d.abs() < 1e-10 || hi - lo < 1e-8 {
            return Ok(x);
        }
        if d > 0.0 {
            lo = x;
        } else if d < 0.0 {
            hi = x;
        } else {
            return Ok(x);
        }
        let mut next = if speed > 0.1 {
            x + d / speed
        } else {
            0.5 * (lo + hi)
        };
        // The Newton step may land exactly on a bracket endpoint (that
        // is the root when the derivative is right); only true
        // overshoots fall back to bisection.
        if next < lo || next > hi {
            next = 0.5 * (lo + hi);
        }
        // A step below one ULP means x is already the representable
        // root (the remaining delta is numerical noise, not error).
        if next == x {
            return Ok(x);
        }
        x = next;
    }
    Ok(0.5 * (lo + hi))
}

/// Find the JD (UT) at which the sidereal Sun longitude crosses
/// `target_lon_deg`, the trait-based analogue of
/// `swe.solcross_ut(target_lon, jd_after, flags)` as used by
/// `drik._get_dhasa_start_jd` (`drik.py:5080,5097`) and
/// `drik._get_dhasa_end_jd` (`drik.py:5252-5256`).
///
/// * `direction = 1` (and `0`, treated as forward): first crossing at or
///   after `jd_approx` — `jd_approx` is a lower-bound seed, exactly like
///   `solcross_ut`'s second argument. Scans forward in ~2-day steps up
///   to `jd_approx + 400` days.
/// * `direction = -1`: last crossing at or before `jd_approx`
///   (upper-bound seed), scanning backward up to 400 days. Python has
///   no backward solcross; this mirrors the backward entry searches in
///   `drik.next_planet_entry_date(..., direction=-1)` (`drik.py:3107`)
///   used by `true_sidereal_year`.
///
/// The scan watches the smallest-signed delta
/// `((target − sun_lon + 540) mod 360) − 180`. Going forward the Sun's
/// longitude increases, so a genuine crossing is a sign change
/// positive → negative; the ±180° wrap discontinuity (Sun opposite the
/// target) goes negative → positive and cannot be mistaken for a
/// crossing. Going backward the direction is reversed (genuine crossing
/// negative → positive; wrap positive → negative), so the sign
/// direction alone suffices and an interval spanning a large arc (for
/// example a target near opposition) is never falsely rejected.
///
/// The first probe jumps most of the way to the crossing using mean
/// solar motion (~0.9856°/day), with a 12-day cushion to absorb the
/// ±3% eccentricity variation of the Sun's true speed. If the probe
/// lands on the far side of the crossing the sign change is caught
/// immediately; otherwise a short 2-day scan finishes the bracket. The
/// bracket is narrowed with [`solve_sun_crossing`] (safeguarded Newton)
/// to well below < 1e-7 day (typically 1e-9 day or better). Errors on
/// non-finite input, an out-of-range `direction`, ephemeris failure, or
/// no crossing within ±400 days.
pub fn sun_crossing_jd<E: Ephemeris>(
    eph: &E,
    target_lon_deg: f64,
    jd_approx: f64,
    direction: i32,
) -> Result<f64, String> {
    if !target_lon_deg.is_finite() || !jd_approx.is_finite() {
        return Err(format!(
            "sun_crossing_jd: non-finite target ({target_lon_deg}) or jd_approx ({jd_approx})"
        ));
    }
    if !(-1..=1).contains(&direction) {
        return Err(format!(
            "sun_crossing_jd: direction must be -1, 0 or 1, got {direction}"
        ));
    }
    let target_norm = target_lon_deg.rem_euclid(360.0);
    let delta0 = signed_delta_deg(target_norm, sun_lon_norm(eph, jd_approx)?);
    if delta0 == 0.0 {
        return Ok(jd_approx);
    }
    const STEP_DAYS: f64 = 2.0;
    const MAX_DAYS: f64 = 400.0;
    /// A 12-day cushion is comfortably larger than the accumulated
    /// difference between mean and true solar motion over a season
    /// (up to ~6 days for real solar eccentricity), so the seeded probe
    /// lands before the root in the forward direction and after it in
    /// the backward direction without ever skipping a full crossing.
    const CUSHION_DAYS: f64 = 12.0;
    /// Mean tropical/sidereal solar motion in degrees per day; only
    /// used to place the first probe, never as the answer.
    const MEAN_SUN_DEG_PER_DAY: f64 = 0.98564736;
    if direction >= 0 {
        // Distance forward around the circle to the target: in (0, 360).
        let ahead_deg = delta0.rem_euclid(360.0);
        let jump = (ahead_deg / MEAN_SUN_DEG_PER_DAY).clamp(0.0, MAX_DAYS);
        let probe = jd_approx + (jump - CUSHION_DAYS).max(0.0);
        let mut prev_jd = jd_approx;
        let mut prev_delta = delta0;
        if probe > jd_approx {
            let d = signed_delta_deg(target_norm, sun_lon_norm(eph, probe)?);
            if d == 0.0 {
                return Ok(probe);
            }
            // Forward genuine crossing: positive -> negative. A wrap is
            // negative -> positive, so no |delta| guard is needed.
            if prev_delta > 0.0 && d < 0.0 {
                return solve_sun_crossing(eph, target_norm, prev_jd, probe);
            }
            prev_jd = probe;
            prev_delta = d;
        }
        let mut offset = prev_jd - jd_approx;
        while offset + STEP_DAYS <= MAX_DAYS + 1e-9 {
            let cur_jd = prev_jd + STEP_DAYS;
            let cur_delta = signed_delta_deg(target_norm, sun_lon_norm(eph, cur_jd)?);
            if cur_delta == 0.0 {
                return Ok(cur_jd);
            }
            if prev_delta > 0.0 && cur_delta < 0.0 {
                return solve_sun_crossing(eph, target_norm, prev_jd, cur_jd);
            }
            prev_jd = cur_jd;
            prev_delta = cur_delta;
            offset += STEP_DAYS;
        }
        Err(format!(
            "sun_crossing_jd: no forward Sun crossing of {target_norm} deg within {MAX_DAYS} days after JD(UT) {jd_approx}"
        ))
    } else {
        // Distance backward around the circle to the target: in (0, 360).
        let behind_deg = (-delta0).rem_euclid(360.0);
        let jump = (behind_deg / MEAN_SUN_DEG_PER_DAY).clamp(0.0, MAX_DAYS);
        let probe = jd_approx - (jump - CUSHION_DAYS).max(0.0);
        let mut prev_jd = jd_approx;
        let mut prev_delta = delta0;
        if probe < jd_approx {
            let d = signed_delta_deg(target_norm, sun_lon_norm(eph, probe)?);
            if d == 0.0 {
                return Ok(probe);
            }
            // Scanning backward: genuine crossing is delta < 0 at the
            // later JD (prev) to delta > 0 at the earlier JD (probe).
            // The backward wrap is positive -> negative.
            if prev_delta < 0.0 && d > 0.0 {
                return solve_sun_crossing(eph, target_norm, probe, prev_jd);
            }
            prev_jd = probe;
            prev_delta = d;
        }
        let mut offset = jd_approx - prev_jd;
        while offset + STEP_DAYS <= MAX_DAYS + 1e-9 {
            let cur_jd = prev_jd - STEP_DAYS;
            let cur_delta = signed_delta_deg(target_norm, sun_lon_norm(eph, cur_jd)?);
            if cur_delta == 0.0 {
                return Ok(cur_jd);
            }
            if prev_delta < 0.0 && cur_delta > 0.0 {
                return solve_sun_crossing(eph, target_norm, cur_jd, prev_jd);
            }
            prev_jd = cur_jd;
            prev_delta = cur_delta;
            offset += STEP_DAYS;
        }
        Err(format!(
            "sun_crossing_jd: no backward Sun crossing of {target_norm} deg within {MAX_DAYS} days before JD(UT) {jd_approx}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sun moving at a constant rate: the solver's answer must match the
    /// analytic crossing to floating-point precision, not merely the
    /// historical 1e-7 day bisection tolerance.
    struct LinearEphemeris {
        j0: f64,
        lon0: f64,
        rate_deg_per_day: f64,
    }

    impl Ephemeris for LinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, _planet: u8) -> Result<f64, String> {
            Ok((self.lon0 + self.rate_deg_per_day * (jd_ut - self.j0)).rem_euclid(360.0))
        }
    }

    const RATE: f64 = 0.985_647_36;

    #[test]
    fn linear_crossing_forward_and_backward_are_exact() {
        let eph = LinearEphemeris {
            j0: 2_447_892.0,
            lon0: 10.0,
            rate_deg_per_day: RATE,
        };
        let forward = sun_crossing_jd(&eph, 100.0, eph.j0, 1).unwrap();
        let expected_forward = eph.j0 + (100.0 - 10.0) / RATE;
        assert!(
            (forward - expected_forward).abs() < 1e-9,
            "forward: expected {expected_forward}, got {forward}"
        );

        let backward = sun_crossing_jd(&eph, 100.0, eph.j0 + 200.0, -1).unwrap();
        let expected_backward = eph.j0 + (100.0 - 10.0) / RATE;
        assert!(
            (backward - expected_backward).abs() < 1e-9,
            "backward: expected {expected_backward}, got {backward}"
        );
    }

    #[test]
    fn linear_sidereal_year_span_is_exact() {
        let eph = LinearEphemeris {
            j0: 2_447_892.0,
            lon0: 0.0,
            rate_deg_per_day: RATE,
        };
        let jd = eph.j0 + 17.25;
        let prev = sun_crossing_jd(&eph, 0.0, jd - 1e-7, -1).unwrap();
        let next = sun_crossing_jd(&eph, 0.0, jd + 1e-7, 1).unwrap();
        let expected = 360.0 / RATE;
        assert!(
            ((next - prev) - expected).abs() < 1e-9,
            "year span: expected {expected}, got {}",
            next - prev
        );
    }

    #[test]
    fn near_opposition_target_with_faster_sun_is_found() {
        // Regression: the old |delta diff| < 180 guard rejected this
        // genuine positive->negative sign change because the probe
        // overshot the true crossing by a few days.
        let eph = LinearEphemeris {
            j0: 2_451_545.0,
            lon0: 0.0,
            rate_deg_per_day: 1.02,
        };
        let forward = sun_crossing_jd(&eph, 179.5, eph.j0, 1).unwrap();
        let expected = eph.j0 + 179.5 / 1.02;
        assert!(
            (forward - expected).abs() < 1e-8,
            "expected {expected}, got {forward}"
        );
    }

    #[test]
    fn civil_day_conversion_matches_exact_core_and_roundtrips() {
        // Sweep every day across 1800..=2399 plus leap/century edges
        // against the verified integer civil_day_number.
        let start = days_from_civil(1800, 1, 1);
        let end = days_from_civil(2399, 12, 31);
        for days in start..=end {
            let (y, m, d) = civil_from_days(days);
            assert!(
                (1..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d),
                "out-of-range civil date {y}-{m}-{d} for day {days}"
            );
            let exact = crate::exact::civil_day_number(y as u64, m as u64, d as u64) as i64
                - 719_468;
            assert_eq!(days, exact, "civil day number mismatch for {y}-{m}-{d}");
            assert_eq!(days_from_civil(y, m, d), exact);
        }
        // Pre-epoch positive dates still use the exact branch.
        assert_eq!(days_from_civil(1, 1, 1), -719_162);
        assert_eq!(days_from_civil(1969, 12, 31), -1);
    }

    #[test]
    fn wrap_distance_jumps_cover_both_circle_halves() {
        // Forward when target is just behind Sun (delta0 negative;
        // target 0, Sun 100): next crossing is ~263.8 days ahead.
        let forward_eph = LinearEphemeris {
            j0: 2_451_545.0,
            lon0: 100.0,
            rate_deg_per_day: RATE,
        };
        let forward = sun_crossing_jd(&forward_eph, 0.0, forward_eph.j0, 1).unwrap();
        let expected_forward = forward_eph.j0 + (360.0 - 100.0) / RATE;
        assert!(
            (forward - expected_forward).abs() < 1e-8,
            "forward expected {expected_forward}, got {forward}"
        );

        // Backward when target is ahead of Sun (delta0 positive;
        // target 100, Sun 0): previous crossing is ~263.8 days back.
        let backward_eph = LinearEphemeris {
            j0: 2_451_545.0,
            lon0: 0.0,
            rate_deg_per_day: RATE,
        };
        let backward = sun_crossing_jd(&backward_eph, 100.0, backward_eph.j0, -1).unwrap();
        let expected_backward = backward_eph.j0 + (100.0 - 360.0) / RATE;
        assert!(
            (backward - expected_backward).abs() < 1e-8,
            "backward expected {expected_backward}, got {backward}"
        );
    }
}
