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
fn days_from_civil(y_in: i64, m: i64, d: i64) -> i64 {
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
/// `((target − sun_lon + 540) mod 360) − 180`: going forward the Sun's
/// longitude increases, so a genuine crossing is a sign change
/// positive → negative; a jump of ~±360° in the delta is the ±180°
/// wrap discontinuity (Sun opposite the target) and is ignored, as is
/// any sign change spanning such a jump. The bracket is then bisected
/// to < 1e-7 day. Errors on non-finite input, an out-of-range
/// `direction`, ephemeris failure, or no crossing within ±400 days.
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
    if direction >= 0 {
        let mut prev_jd = jd_approx;
        let mut prev_delta = delta0;
        let mut step = STEP_DAYS;
        while step <= MAX_DAYS + 1e-9 {
            let cur_jd = jd_approx + step;
            let cur_delta = signed_delta_deg(target_norm, sun_lon_norm(eph, cur_jd)?);
            if cur_delta == 0.0 {
                return Ok(cur_jd);
            }
            if prev_delta > 0.0 && cur_delta < 0.0 && (cur_delta - prev_delta).abs() < 180.0 {
                return bisect_sun_crossing(eph, target_norm, prev_jd, cur_jd);
            }
            prev_jd = cur_jd;
            prev_delta = cur_delta;
            step += STEP_DAYS;
        }
        Err(format!(
            "sun_crossing_jd: no forward Sun crossing of {target_norm} deg within {MAX_DAYS} days after JD(UT) {jd_approx}"
        ))
    } else {
        let mut prev_jd = jd_approx;
        let mut prev_delta = delta0;
        let mut step = STEP_DAYS;
        while step <= MAX_DAYS + 1e-9 {
            let cur_jd = jd_approx - step;
            let cur_delta = signed_delta_deg(target_norm, sun_lon_norm(eph, cur_jd)?);
            if cur_delta == 0.0 {
                return Ok(cur_jd);
            }
            // Scanning backward: genuine crossing is delta < 0 at the
            // later JD (prev) to delta > 0 at the earlier JD (cur).
            if prev_delta < 0.0 && cur_delta > 0.0 && (cur_delta - prev_delta).abs() < 180.0 {
                return bisect_sun_crossing(eph, target_norm, cur_jd, prev_jd);
            }
            prev_jd = cur_jd;
            prev_delta = cur_delta;
            step += STEP_DAYS;
        }
        Err(format!(
            "sun_crossing_jd: no backward Sun crossing of {target_norm} deg within {MAX_DAYS} days before JD(UT) {jd_approx}"
        ))
    }
}
