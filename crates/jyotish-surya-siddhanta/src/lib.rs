// SPDX-License-Identifier: AGPL-3.0-or-later
//! Alternate Surya Siddhanta panchanga — port of PyJHora
//! `jhora/panchanga/surya_sidhantha.py`: Kali-epoch mean-motion
//! longitudes with manda (equation of centre) and sighra corrections,
//! plus its sunrise/declination/lagna/tithi helpers.
//!
//! Detached crate (empty `[workspace]` in its `Cargo.toml`): the parent
//! workspace integrates it later. Dependencies are path-only:
//! `jyotish-ephem` ([`Ephemeris`], only the sunrise search in
//! [`ascendant_new`]/[`ascendant`] via the panchanga crate) and
//! `jyotish-panchanga` ([`jyotish_panchanga::sunrise_jd_ut`]). The core
//! longitude model is pure arithmetic on the ported `const.py` tables
//! and needs no ephemeris at all.
//!
//! # Python semantics (and its breakage in this checkout)
//!
//! The module header (surya_sidhantha.py:21-25) calls itself
//! "WORK STILL IN PROGRESS - NOT WORKING FOR SOME PLANETS YET", and in
//! the current checkout most entry points raise before computing
//! anything (verified by read-only oracle runs, `py -3.11`):
//!
//! * [`kali_ahargana`] -> `TypeError: vaara() missing 1 required
//!   positional argument: 'place'` (`drik.vaara(jd)` at :43 —
//!   `drik.vaara` requires a place). Every mean-longitude function
//!   goes through it, so they all raise. The place-aware public
//!   `planet_positions`/`tithi`/`nakshatra` paths now compute the
//!   sunrise-based vedic weekday (`vedic_vaara_at`) and pass it via
//!   [`kali_ahargana_with_vaara`]; the place-less pure helpers keep the
//!   civil-day default documented below.
//! * [`planet_mean_longitude`] -> `AttributeError: 'dict' object has no
//!   attribute 'index'` (`drik.planet_list.index(planet)` at :74 —
//!   `planet_list` is a dict in current drik.py:118).
//! * [`true_daily_motion_planet`] -> `NameError: name 'place' is not
//!   defined` (`place` is a free variable at :185; an
//!   `UnboundLocalError` on `tab_sine_diff` at :229 would follow for
//!   outer planets even then).
//! * [`tithi`]/[`nakshatra`] -> AttributeError via `planet_positions`,
//!   then NameError via `true_daily_motion_planet`.
//! * [`ascendant`] -> `TypeError` (`utils.udhayadhi_nazhikai((10,34,0), srt)`
//!   at :170 does not match the current `udhayadhi_nazhikai(jd, place)`
//!   signature, utils.py:870).
//! * `planet_positions` additionally dies at Rahu with `KeyError: 10`
//!   in the shimmed run: `drik.planet_list` keys Rahu as Swiss
//!   `MEAN_NODE` (10) while `const.py`'s revolution tables are keyed by
//!   `_RAHU` as imported `(11)` under true-node settings — a
//!   state-dependent key mismatch.
//!
//! This port implements the intended formulae for those entries
//! (adaptations called out per function) and mirrors the working
//! entries exactly. Oracle values recorded with minimal shims
//! (civil-weekday `vaara`, list-shaped `planet_list`, module-global
//! `place`, aligned Rahu key) are pinned in the tests; the unpatched
//! failures above are recorded in the test comments.
//!
//! # Frame (honest): NOT Lahiri, NOT Swiss SURYASIDDHANTA
//!
//! Longitudes are Surya Siddhanta mean/true longitudes counted from
//! the Kali epoch: at ahargana 0 the mean Sun/Moon longitudes are 0°
//! (surya_sidhantha.py:48-57 — there is no epoch offset term), mandocca
//! positions start at the `manodcca_positions_at_kali` table
//! (const.py:218-219), and the only place correction is desantara
//! (longitude relative to Ujjain, :93-100). `planet_positions`
//! subtracts **no ayanamsa** (`planet_corrections` are all zero at
//! :378; the `SURYASIDDHANTA` ayanamsa lines at :375-377 are commented
//! out). The hosted service's profile key `"suryasiddhanta"`
//! (app/service.py:43) instead selects the *Swiss Ephemeris*
//! SURYASIDDHANTA ayanamsa mode for `drik` — a different thing that
//! this crate does not provide (the Rust API layer currently 501s
//! that ayanamsa; wiring this crate in as an ayanamsa mode would be
//! wrong).
//!
//! `jd` parameters are PyJHora *local* Julian days (the
//! `utils.julian_day_number(date, local_tob)` convention, i.e.
//! `swe.julday` fed with local wall-clock hours), exactly as the
//! Python entries consume them. Convert from UT JD with
//! `jd_local = jd_ut + tz_hours / 24`. Sunrise searches convert back
//! (`jd_ut = jd_local - tz_hours / 24`) for the panchanga crate.
//!
//! # Reachability
//!
//! Alternate-system/GUI only. Upstream callers: `calculation_type == 'ss'`
//! in `horoscope/chart/charts.py:118-120` and `horoscope/main.py:688-689`
//! (`planet_positions`), experimental `_cheshta_bala` in
//! `horoscope/chart/strength.py:703,707` (mean longitudes only), and
//! `khanda_khaadyaka.py:29` (imports the module). The hosted service
//! (`app/service.py`) never imports it; the porting inventory marks
//! `surya_sidhantha.py` as late.
//!
//! # Omitted
//!
//! * `_mandaphala_planet_new` (:181-183) and `_lunar_evection`
//!   (:393-394): `pass` stubs returning `None` in Python.
//! * `_balachandra_rao_basic_program` (:471-504): interactive
//!   `input()` BASIC conversion, incomplete (computes unused values,
//!   returns nothing).
//! * Python's mutable globals (`const.planet_mean_longitudes`,
//!   module-global `mandaphala_of_sun` :38,352-353): replaced by
//!   explicit parameters (see [`planet_true_longitude`]); the
//!   sequential Sun-first processing in [`planet_positions`]
//!   reproduces their observable sequencing.
//! * DMS string returns (`utils.to_dms(...)` second tuple elements):
//!   presentation only; numeric values are returned.

use jyotish_ephem::Ephemeris;

// ---------------------------------------------------------------------
// Planet IDs (repo convention) and const.py tables (verbatim)
// ---------------------------------------------------------------------

/// Planet index 0 = Sun (repo convention, as in `jyotish-ephem`).
pub const SUN: usize = 0;
/// Planet index 1 = Moon.
pub const MOON: usize = 1;
/// Planet index 2 = Mars.
pub const MARS: usize = 2;
/// Planet index 3 = Mercury.
pub const MERCURY: usize = 3;
/// Planet index 4 = Jupiter.
pub const JUPITER: usize = 4;
/// Planet index 5 = Venus.
pub const VENUS: usize = 5;
/// Planet index 6 = Saturn.
pub const SATURN: usize = 6;
/// Planet index 7 = Rahu.
pub const RAHU: usize = 7;
/// Planet index 8 = Ketu.
pub const KETU: usize = 8;

/// Ascendant marker symbol (`const._ascendant_symbol`, const.py:130).
pub const ASCENDANT_SYMBOL: &str = "L";
/// `const.mahabharatha_tithi_julian_day` (const.py:753) — ahargana epoch.
/// (The stale comment `(jd - 588466)` at surya_sidhantha.py:41 does not
/// match the constant actually used.)
pub const MAHABHARATHA_TITHI_JULIAN_DAY: f64 = 588465.0;
/// `const.civil_days_in_mahayuga` (const.py:200).
pub const CIVIL_DAYS_IN_MAHAYUGA: f64 = 1577917828.0;
/// `const.mean_revolutions_sun_kali` (const.py:177).
pub const MEAN_REVOLUTIONS_SUN_KALI: f64 = 4320000.0;
/// `const.mean_revolutions_moon_kali` (const.py:178).
pub const MEAN_REVOLUTIONS_MOON_KALI: f64 = 57753336.0;
/// `const.mean_revolutions_rahu_kali` (const.py:179).
pub const MEAN_REVOLUTIONS_RAHU_KALI: f64 = 232238.0;
/// `const.mandakendrajya_indian_sine_radius` = 3438/60 (const.py:182).
pub const MANDAKENDRAJYA_INDIAN_SINE_RADIUS: f64 = 3438.0 / 60.0;
/// `const.moon_apogee_mean_motion` = 6.684/60 (const.py:215).
pub const MOON_APOGEE_MEAN_MOTION: f64 = 6.684 / 60.0;
/// Ujjain longitude, desantara reference (const.py:216 `ujjain_lat_long`).
pub const UJJAIN_LONGITUDE: f64 = 75.7885;
/// Ujjain latitude (const.py:216).
pub const UJJAIN_LATITUDE: f64 = 23.1765;

/// `const.planet_mean_revolutions_at_kali` (const.py:174-176),
/// Sun..Ketu order.
pub const PLANET_MEAN_REVOLUTIONS_AT_KALI: [f64; 9] = [
    4320000.0, 57753336.0, 2296832.0, 17937060.0, 364220.0, 7022376.0, 146568.0, 232238.0, 232238.0,
];
/// `const.daily_mean_motions` (const.py:211-213), Sun..Ketu order.
/// (Rahu/Ketu negative: retrograde mean motion.)
pub const DAILY_MEAN_MOTIONS: [f64; 9] = [
    0.9855609323563241,
    13.176135332820786,
    0.5240193,
    4.0923181,
    0.0830963,
    1.6021464,
    0.0334393,
    -0.05280146039251785,
    -0.05280146039251785,
];
/// `const.madocca_revolutions` (const.py:220), Sun..Saturn (Rahu/Ketu
/// have no entry — mandaphala returns 0 for them before lookup;
/// slots 7/8 are the unused 0.0 padding).
pub const MADOC_REVOLUTIONS: [f64; 9] =
    [0.387, 488203.0, 204.0, 0.368, 0.900, 0.535, 0.039, 0.0, 0.0];
/// `const.manodcca_positions_at_kali` (const.py:218-219), Sun..Ketu.
pub const MANODCCA_POSITIONS_AT_KALI: [f64; 9] = [
    77.13, 90.0, 129.96, 220.32, 171.0, 79.65, 236.61, 180.0, 180.0,
];
/// `const.planet_mandaphala_periphery_modern` (const.py:198), `(Po, Pe)`
/// pairs Sun..Saturn (node slots unused padding).
pub const PLANET_MANDAPHALA_PERIPHERY_MODERN: [(f64, f64); 9] = [
    (11.78, 12.29),
    (36.98, 42.43),
    (60.27, 76.20),
    (117.72, 198.19),
    (32.77, 36.97),
    (4.8, 4.88),
    (36.28, 41.52),
    (0.0, 0.0),
    (0.0, 0.0),
];
/// `const.planet_sighra_peripheries` (const.py:199), `(Po, Pe)` pairs;
/// only Mars..Saturn have entries (Sun/Moon/nodes return 0 before
/// lookup; padding slots unused).
pub const PLANET_SIGHRA_PERIPHERIES: [(f64, f64); 9] = [
    (0.0, 0.0),
    (0.0, 0.0),
    (232.0, 235.0),
    (132.0, 133.0),
    (72.0, 70.0),
    (260.0, 262.0),
    (40.0, 39.0),
    (0.0, 0.0),
    (0.0, 0.0),
];

fn sind(x: f64) -> f64 {
    x.to_radians().sin()
}
fn cosd(x: f64) -> f64 {
    x.to_radians().cos()
}

fn check_planet(planet: usize) -> Result<(), String> {
    if planet > KETU {
        return Err(format!("planet index {planet} out of range 0..=8"));
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Ahargana and mean longitudes
// ---------------------------------------------------------------------

/// `kali_ahargana(jd)` (surya_sidhantha.py:39-47), adapted: Python
/// raises `TypeError` here (`drik.vaara(jd)` without a place). The
/// intended weekday is taken as the *civil* weekday of the local JD
/// (`drik.civil_weekday`, drik.py:1055-1062: `floor(jd + 1.5) % 7`,
/// 0 = Sunday) instead of the vedic (sunrise) weekday `vaara`
/// defaults to — the signature carries no place/sunrise to compute
/// the latter. The correction algebra is verbatim, including the
/// un-normalised `winc` (which can be < -6; the mod-7 assert at :46
/// is vacuous for in-range weekdays).
pub fn kali_ahargana(jd_local: f64) -> Result<i64, String> {
    kali_ahargana_inner(jd_local, None)
}

/// `kali_ahargana` with an explicit sunrise-based vedic `vaara`
/// (0 = Sunday .. 6 = Saturday, as [`jyotish_panchanga::vedic_weekday`]).
/// The civil-day formula is preserved for all days; the weekday
/// difference is applied as a signed shortest-7 remainder so a
/// pre-sunrise Sunday (vaara Saturday=6 vs civil Sunday=0) shifts the
/// ahargana back one day rather than forward six days.
pub fn kali_ahargana_with_vaara(jd_local: f64, vaara: u32) -> Result<i64, String> {
    kali_ahargana_inner(jd_local, Some(vaara))
}

fn kali_ahargana_inner(jd_local: f64, vaara: Option<u32>) -> Result<i64, String> {
    if !jd_local.is_finite() {
        return Err(format!("kali_ahargana: non-finite jd {jd_local}"));
    }
    // Python int(): truncation toward zero.
    let kad = (jd_local - MAHABHARATHA_TITHI_JULIAN_DAY) as i64;
    let wday = kad.rem_euclid(7);
    let civil = ((jd_local + 1.5).floor() as i64).rem_euclid(7);
    let wdayjd = match vaara {
        None => civil,
        Some(v) => {
            let delta = ((v as i64 % 7) - civil + 3).rem_euclid(7) - 3;
            civil + delta
        }
    };
    let winc = wdayjd - 5 - wday;
    let wdayc = (wday + winc + 5).rem_euclid(7);
    debug_assert_eq!(wdayc, wdayjd.rem_euclid(7));
    Ok(kad + winc)
}

/// `ahargana_khanda_khaadyaka` (surya_sidhantha.py:36): `jd - 1964031`.
pub fn ahargana_khanda_khaadyaka(jd_local: f64) -> f64 {
    jd_local - 1964031.0
}

/// Mean daily motion (deg/day), unrounded path of the `_mean_*`
/// functions (:49, :54, :59, :64).
fn mean_daily_motion(revolutions_per_mahayuga: f64) -> f64 {
    revolutions_per_mahayuga / CIVIL_DAYS_IN_MAHAYUGA * 360.0
}

/// `_mean_solar_longitude(jd)` (:48-52): `(kan * rate) % 360` with the
/// unrounded rate. (Python also returns a DMS string; dropped.)
pub fn mean_solar_longitude(jd_local: f64) -> Result<f64, String> {
    mean_solar_longitude_inner(jd_local, None)
}

fn mean_solar_longitude_inner(jd_local: f64, vaara: Option<u32>) -> Result<f64, String> {
    let kan = kali_ahargana_inner(jd_local, vaara)?;
    Ok(((kan as f64) * mean_daily_motion(MEAN_REVOLUTIONS_SUN_KALI)).rem_euclid(360.0))
}

/// `_mean_lunar_longitude(jd)` (:53-57).
pub fn mean_lunar_longitude(jd_local: f64) -> Result<f64, String> {
    mean_lunar_longitude_inner(jd_local, None)
}

fn mean_lunar_longitude_inner(jd_local: f64, vaara: Option<u32>) -> Result<f64, String> {
    let kan = kali_ahargana_inner(jd_local, vaara)?;
    Ok(((kan as f64) * mean_daily_motion(MEAN_REVOLUTIONS_MOON_KALI)).rem_euclid(360.0))
}

/// `_mean_lunar_apogee_longitude(jd)` (:58-62). Quirk preserved: the
/// kali-epoch position is added *after* the mod, so the result can
/// exceed 360.
pub fn mean_lunar_apogee_longitude(jd_local: f64) -> Result<f64, String> {
    mean_lunar_apogee_longitude_inner(jd_local, None)
}

fn mean_lunar_apogee_longitude_inner(jd_local: f64, vaara: Option<u32>) -> Result<f64, String> {
    let kan = kali_ahargana_inner(jd_local, vaara)?;
    let rate = mean_daily_motion(MADOC_REVOLUTIONS[MOON]);
    Ok(((kan as f64) * rate).rem_euclid(360.0) + MANODCCA_POSITIONS_AT_KALI[MOON])
}

/// `_mean_rahu_longitude(jd)` (:63-67): `180 - (kan * rate) % 360`
/// (can be negative; quirk preserved).
pub fn mean_rahu_longitude(jd_local: f64) -> Result<f64, String> {
    mean_rahu_longitude_inner(jd_local, None)
}

fn mean_rahu_longitude_inner(jd_local: f64, vaara: Option<u32>) -> Result<f64, String> {
    let kan = kali_ahargana_inner(jd_local, vaara)?;
    Ok(180.0 - ((kan as f64) * mean_daily_motion(MEAN_REVOLUTIONS_RAHU_KALI)).rem_euclid(360.0))
}

/// `_mean_ketu_longitude(jd)` (:68-70): `(180 + rahu) % 360`.
pub fn mean_ketu_longitude(jd_local: f64) -> Result<f64, String> {
    Ok((180.0 + mean_rahu_longitude(jd_local)?).rem_euclid(360.0))
}

/// `_desantara_correction(place, planet)` (:93-100): only the place
/// longitude is used in Python. `(Ujjain_lon - lon) / 360 * daily`.
pub fn desantara_correction(place_lon_deg: f64, planet: usize) -> Result<f64, String> {
    check_planet(planet)?;
    if !place_lon_deg.is_finite() {
        return Err(format!(
            "desantara_correction: non-finite lon {place_lon_deg}"
        ));
    }
    Ok((UJJAIN_LONGITUDE - place_lon_deg) / 360.0 * DAILY_MEAN_MOTIONS[planet])
}

/// `bhujantara_correction(planet, mandaphala_of_sun)` (:101-106):
/// `daily_mean_motions[planet] * mandaphala_of_sun / 360`.
pub fn bhujantara_correction(planet: usize, mandaphala_of_sun: f64) -> Result<f64, String> {
    check_planet(planet)?;
    Ok(DAILY_MEAN_MOTIONS[planet] * mandaphala_of_sun / 360.0)
}

/// `_planet_mean_longitude(jd, place, planet)` (:71-92), adapted:
/// Python raises `AttributeError` at `drik.planet_list.index(...)`
/// (:74, the result was only used for debug prints). Differences from
/// the `_mean_*` path, verbatim: the daily motion is rounded to 7
/// decimals (:77), Rahu maps `180 - mean` and Ketu `(180 + that) % 360`
/// (:82-85), and the desantara correction is applied (:88-89). The
/// `const.planet_mean_longitudes[planet]` store (:75, :91) is a debug
/// global with no effect on the return value and is not reproduced.
pub fn planet_mean_longitude(
    jd_local: f64,
    place_lon_deg: f64,
    planet: usize,
) -> Result<f64, String> {
    planet_mean_longitude_inner(jd_local, place_lon_deg, planet, None)
}

fn planet_mean_longitude_inner(
    jd_local: f64,
    place_lon_deg: f64,
    planet: usize,
    vaara: Option<u32>,
) -> Result<f64, String> {
    check_planet(planet)?;
    let kan = kali_ahargana_inner(jd_local, vaara)?;
    let revolutions = PLANET_MEAN_REVOLUTIONS_AT_KALI[planet];
    // Python round(x, 7) (round-half-even on the exact binary value;
    // no rate here sits on a 7-decimal tie, so f64::round agrees).
    let daily_motion = (mean_daily_motion(revolutions) * 1e7).round() / 1e7;
    let mut mean_longitude = (((kan as f64) * daily_motion) + 360.0).rem_euclid(360.0);
    if planet == RAHU || planet == KETU {
        mean_longitude = 180.0 - mean_longitude;
    }
    if planet == KETU {
        mean_longitude = (180.0 + mean_longitude).rem_euclid(360.0);
    }
    let dc = desantara_correction(place_lon_deg, planet)?;
    Ok((mean_longitude + dc + 360.0).rem_euclid(360.0))
}

// ---------------------------------------------------------------------
// Mandaphala (equation of centre) and true motions
// ---------------------------------------------------------------------

/// Mandocca (apogee) mean longitude at Kali epoch + motion, unmodded
/// total as in :242/:194, and mandakendra `(mandocca - mean + 360) % 360`.
fn mandakendra(
    jd_local: f64,
    planet: usize,
    planet_mean_long: f64,
    vaara: Option<u32>,
) -> Result<f64, String> {
    let kan = kali_ahargana_inner(jd_local, vaara)?;
    let mandocca_motion =
        (((kan as f64) / CIVIL_DAYS_IN_MAHAYUGA) * MADOC_REVOLUTIONS[planet] * 360.0)
            .rem_euclid(360.0);
    let planet_mandocca = MANODCCA_POSITIONS_AT_KALI[planet] + mandocca_motion;
    Ok((planet_mandocca - planet_mean_long + 360.0).rem_euclid(360.0))
}

/// `_mandaphala_planet(jd, planet, planet_mean_long)` (:233-282).
/// Rahu/Ketu return 0.0 first (:235-236). Sun/Moon branch (:255-273)
/// multiplies by `mandakendra_sign` (-1 past 180°) *and* `sind(kendra)`
/// — for kendra > 180° the sine is negative, so the sign flip makes
/// the correction positive where the plain signed-sine form (outer
/// planets, :278) would be negative. Bug-for-bug preserved (oracle:
/// Sun mandaphala at Delhi 1990-01-01 is +0.268° at kendra ≈ 187.9°).
pub fn mandaphala_planet(
    jd_local: f64,
    planet: usize,
    planet_mean_long: f64,
) -> Result<f64, String> {
    mandaphala_planet_inner(jd_local, planet, planet_mean_long, None)
}

fn mandaphala_planet_inner(
    jd_local: f64,
    planet: usize,
    planet_mean_long: f64,
    vaara: Option<u32>,
) -> Result<f64, String> {
    check_planet(planet)?;
    if planet == RAHU || planet == KETU {
        return Ok(0.0);
    }
    let kendra = mandakendra(jd_local, planet, planet_mean_long, vaara)?;
    let (po, pe) = PLANET_MANDAPHALA_PERIPHERY_MODERN[planet];
    let corrected_periphery = pe - (pe - po) * sind(kendra).abs();
    if planet == SUN || planet == MOON {
        // Moon's mean-motion adjustment (:260-263) feeds only the
        // unused-in-this-fn local; rectified periphery is as below.
        let rectified = (MANDAKENDRAJYA_INDIAN_SINE_RADIUS / 360.0) * corrected_periphery;
        let kendra_sign = if kendra > 180.0 { -1.0 } else { 1.0 };
        Ok(kendra_sign * rectified * sind(kendra))
    } else {
        Ok((MANDAKENDRAJYA_INDIAN_SINE_RADIUS / 360.0) * corrected_periphery * sind(kendra))
    }
}

/// `_true_daily_motion_planet(jd, planet)` (:184-231), adapted/fixed:
/// Python raises `NameError` (`place` free variable, :185) for every
/// planet, and would then raise `UnboundLocalError` (`tab_sine_diff`
/// only defined in the Sun/Moon branch, used at :229) for outer
/// planets. This port takes the place longitude explicitly (the
/// intended argument) and computes `tab_sine_diff` in both branches,
/// otherwise mirroring the formulae — including the Moon's
/// apogee-motion subtraction (:214) and the outer planets' dead
/// `mandaphala_correction` (:228, computed but unused there).
pub fn true_daily_motion_planet(
    jd_local: f64,
    place_lon_deg: f64,
    planet: usize,
) -> Result<f64, String> {
    true_daily_motion_planet_inner(jd_local, place_lon_deg, planet, None)
}

fn true_daily_motion_planet_inner(
    jd_local: f64,
    place_lon_deg: f64,
    planet: usize,
    vaara: Option<u32>,
) -> Result<f64, String> {
    check_planet(planet)?;
    let planet_mean_long = planet_mean_longitude_inner(jd_local, place_lon_deg, planet, vaara)?;
    if planet == RAHU || planet == KETU {
        return Ok(0.0);
    }
    let kendra = mandakendra(jd_local, planet, planet_mean_long, vaara)?;
    let kendra_sign = if kendra > 180.0 { -1.0 } else { 1.0 };
    let (po, pe) = PLANET_MANDAPHALA_PERIPHERY_MODERN[planet];
    let corrected_periphery = pe - (pe - po) * sind(kendra).abs();
    let mut planet_mean_motion = DAILY_MEAN_MOTIONS[planet];
    if planet == MOON {
        planet_mean_motion -= MOON_APOGEE_MEAN_MOTION;
    }
    let tab_sine_diff = (225.0 * 0.991335735 * cosd(1.024764846 * (180.0 - kendra - 3.75))).abs();
    let correction = corrected_periphery * planet_mean_motion * tab_sine_diff / (360.0 * 225.0);
    Ok(planet_mean_motion + kendra_sign * correction)
}

/// Sighra correction for anomaly `m` (deg), :317-330.
fn sighra_correction(planet: usize, m: f64) -> f64 {
    let (po, pe) = PLANET_SIGHRA_PERIPHERIES[planet];
    let p = pe - (pe - po) * sind(m).abs();
    let r = p / 360.0;
    let big_r = MANDAKENDRAJYA_INDIAN_SINE_RADIUS * 60.0;
    let dohphala = r * big_r * sind(m);
    let kotiphala = r * big_r * cosd(m);
    let sphutakoti = big_r + kotiphala;
    let sighrakarna = (sphutakoti * sphutakoti + dohphala * dohphala).sqrt();
    let rsinsighraphala = dohphala * big_r / sighrakarna;
    // Python math.asin would raise on a >1 roundoff excursion; clamp.
    (rsinsighraphala / big_r).clamp(-1.0, 1.0).asin() * 180.0 / std::f64::consts::PI
}

/// `_true_longitude_after_sighra_correction(jd, place, planet,
/// planet_mean_long, mandaphala_correction)` (:283-344), adapted:
/// Sun/Moon/Rahu/Ketu return 0.0 (:286-287, caller never invokes it
/// for them). The sighra anomaly in Python reads the mutable global
/// `const.planet_mean_longitudes[_SUN]` (:290-297) — the desantara-
/// corrected Sun mean stored by the Sun's own
/// `_planet_mean_longitude` call when planets are processed
/// sequentially, else the uncorrected `_mean_solar_longitude` — here
/// it is the explicit `sun_mean_longitude` parameter. Python also
/// recomputes the anomaly from the *outer* `planet_mean_long` on
/// every `_get_sighra_correction` call (the `p_m_l` argument is
/// ignored outside commented code, :299-311), so the second sighra
/// correction SE2 exactly equals SE1; preserved by computing the
/// anomaly once. Returns the unmodded P4 (caller mods, :364).
pub fn true_longitude_after_sighra_correction(
    jd_local: f64,
    planet: usize,
    planet_mean_long: f64,
    mandaphala_correction: f64,
    sun_mean_longitude: f64,
) -> Result<f64, String> {
    true_longitude_after_sighra_correction_inner(
        jd_local,
        planet,
        planet_mean_long,
        mandaphala_correction,
        sun_mean_longitude,
        None,
    )
}

fn true_longitude_after_sighra_correction_inner(
    jd_local: f64,
    planet: usize,
    planet_mean_long: f64,
    mandaphala_correction: f64,
    sun_mean_longitude: f64,
    vaara: Option<u32>,
) -> Result<f64, String> {
    check_planet(planet)?;
    if planet == SUN || planet == MOON || planet == RAHU || planet == KETU {
        return Ok(0.0);
    }
    let m = if planet == MERCURY || planet == VENUS {
        (planet_mean_long - sun_mean_longitude + 360.0).rem_euclid(360.0)
    } else {
        (sun_mean_longitude - planet_mean_long + 360.0).rem_euclid(360.0)
    };
    let se1 = sighra_correction(planet, m);
    let p1 = planet_mean_long + 0.5 * se1;
    let p2 = p1 + 0.5 * mandaphala_correction;
    let me2 = mandaphala_planet_inner(jd_local, planet, p2, vaara)?;
    let p3 = planet_mean_long + me2;
    let se2 = sighra_correction(planet, m); // == se1 in Python (see docs)
    Ok(p3 + se2)
}

/// `_planet_true_longitude(jd, place, planet, planet_mean_long)`
/// (:345-371), adapted: the module-global `mandaphala_of_sun`
/// (:38, set for the Sun at :352-353 and read for every planet's
/// bhujantara at :357) and the planet-mean-longitudes global used
/// for the sighra Sun become the explicit `mandaphala_of_sun` /
/// `sun_mean_longitude` parameters — pass the values computed for
/// the Sun (as [`planet_positions`] does sequentially). Quirks
/// preserved: Rahu/Ketu return `planet_mean_long` as-is (:347-348);
/// for outer planets the sighra result *replaces* the
/// mandaphala+bhujantara-corrected longitude (:364 discards :355-359).
pub fn planet_true_longitude(
    jd_local: f64,
    // Python passes `place` through to the sighra helper, which never
    // reads it (:283-344); kept for signature parity, unused.
    _place_lon_deg: f64,
    planet: usize,
    planet_mean_long: f64,
    mandaphala_of_sun: f64,
    sun_mean_longitude: f64,
) -> Result<f64, String> {
    planet_true_longitude_inner(
        jd_local,
        planet,
        planet_mean_long,
        mandaphala_of_sun,
        sun_mean_longitude,
        None,
    )
}

fn planet_true_longitude_inner(
    jd_local: f64,
    planet: usize,
    planet_mean_long: f64,
    mandaphala_of_sun: f64,
    sun_mean_longitude: f64,
    vaara: Option<u32>,
) -> Result<f64, String> {
    check_planet(planet)?;
    if planet == RAHU || planet == KETU {
        return Ok(planet_mean_long);
    }
    let mandaphala = mandaphala_planet_inner(jd_local, planet, planet_mean_long, vaara)?;
    let mut corrected = planet_mean_long + mandaphala;
    let bcs = bhujantara_correction(planet, mandaphala_of_sun)?;
    corrected += bcs;
    let true_longitude = (corrected + 360.0).rem_euclid(360.0);
    if planet == SUN || planet == MOON {
        return Ok(true_longitude);
    }
    let after = true_longitude_after_sighra_correction_inner(
        jd_local,
        planet,
        planet_mean_long,
        mandaphala,
        sun_mean_longitude,
        vaara,
    )?;
    Ok((after + 360.0).rem_euclid(360.0))
}

// ---------------------------------------------------------------------
// Date helpers (JD local frame)
// ---------------------------------------------------------------------

/// JDN (integer Julian day number, JD at noon) of a Gregorian date
/// (Fliegel–Van Flandern).
///
/// Valid dates in 1..=9999 route through the verified integer civil day
/// number re-exported by `jyotish_panchanga`.
fn jdn_from_civil(year: i64, month: u32, day: u32) -> i64 {
    if (1..=9999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day) {
        return jyotish_panchanga::civil_day_number(year as u64, month as u64, day as u64) as i64
            + 1_721_120;
    }
    let a = (14 - month as i64).div_euclid(12);
    let y = year + 4800 - a;
    let m = month as i64 + 12 * a - 3;
    day as i64 + ((153 * m + 2) / 5) + 365 * y + y.div_euclid(4) - y.div_euclid(100)
        + y.div_euclid(400)
        - 32045
}

/// PyJHora `utils.julian_day_number(date, tob)`: `swe.julday` with
/// wall-clock hours, i.e. JD = JDN - 0.5 + hour/24.
fn jd_from_civil(year: i64, month: u32, day: u32, hour: f64) -> f64 {
    (jdn_from_civil(year, month, day) as f64) - 0.5 + hour / 24.0
}

/// Gregorian `(y, m, d)` of a local JD (civil-from-days; local days
/// start at JD fraction .5).
fn gregorian_ymd_from_jd_local(jd_local: f64) -> (i64, u32, u32) {
    let days = (jd_local + 0.5).floor() as i64 - 2_440_588;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Fractional-hour of a JD in 0..24 (`jd_to_gregorian(jd)[3]`, JD
/// fraction .5 = midnight).
fn jd_fraction_hours(jd: f64) -> f64 {
    (jd + 0.5).rem_euclid(1.0) * 24.0
}

// ---------------------------------------------------------------------
// Ascendant (rising-time method, "TODO NOT WORKING" in Python)
// ---------------------------------------------------------------------

/// Declination-correction table `td` of `ascendant_new` (:112-122),
/// built by the same list operations as Python. Lat in degrees.
fn ascendant_td_table(lat_deg: f64) -> [f64; 12] {
    let big_r = 3438.0;
    let lat = lat_deg.to_radians();
    let declinations: [f64; 3] = [11.733998794908114, 20.624646006223887, 24.0];
    let t: Vec<f64> = declinations
        .iter()
        .map(|&d| big_r / 6.0 * lat.tan() * d.to_radians().tan())
        .collect();
    let mut td: Vec<f64> = vec![-t[0], -(t[1] - t[0]), -(t[2] - t[1])];
    let mut td1 = td.clone();
    td1.reverse();
    td.extend(td1.iter().map(|x| -x));
    let mut td2 = td.clone();
    td2.reverse();
    td.extend(td2.iter().copied());
    let mut out = [0.0; 12];
    out.copy_from_slice(&td[..12]);
    out
}

/// Lanka rising durations (vinadi) (:124).
const LANKA_RISING_DURATIONS: [f64; 12] = [
    278.0, 299.0, 323.0, 323.0, 299.0, 278.0, 278.0, 299.0, 323.0, 323.0, 299.0, 278.0,
];

fn place_rising_durations(lat_deg: f64) -> [f64; 12] {
    let td = ascendant_td_table(lat_deg);
    let mut out = [0.0; 12];
    for (i, d) in out.iter_mut().enumerate() {
        *d = LANKA_RISING_DURATIONS[i] + td[i];
    }
    out
}

/// `ascendant_new(jd, place, sun_long)` (:107-142), adapted: Python
/// marks it "TODO NOT WORKING STILL UNDER TESTING" but it does run
/// (sunrise via Swiss `drik.sunrise`); here sunrise comes from the
/// panchanga crate's UT solver (`jd_ut = jd_local - tz/24`; the
/// JD difference is frame-invariant). Quirks preserved: the residue
/// is converted with the *next* sign's rising duration (:140), and
/// the sign is returned truncated toward zero with degree
/// `asc_long % 30` (floor-mod). Returns `(sign_index, degree_in_sign)`;
/// the Sun sign index is truncated then wrapped mod 12 for lookup
/// (Python indexes the list directly).
pub fn ascendant_new<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
    sun_long: f64,
) -> Result<(i64, f64), String> {
    let durations = place_rising_durations(lat_deg);
    let jd_sunrise_ut = jyotish_panchanga::sunrise_jd_ut(
        eph,
        jd_local - tz_hours / 24.0,
        lat_deg,
        lon_deg,
        tz_hours,
    )?;
    let jd_sunrise_local = jd_sunrise_ut + tz_hours / 24.0;
    let time_from_sunrise_vinadi = (jd_local - jd_sunrise_local) * 24.0 / 2.5 * 60.0;
    let sun_long_raasi = (sun_long / 30.0) as i64;
    let sun_long_rem_vinadi = (sun_long % 30.0) * 60.0;
    let idx = sun_long_raasi.rem_euclid(12) as usize;
    let place_rising = durations[idx] * sun_long_rem_vinadi / (30.0 * 60.0);
    let residue = time_from_sunrise_vinadi - place_rising;
    let asc_long = residue / durations[(idx + 1) % 12] * 30.0;
    Ok(((asc_long / 30.0) as i64, asc_long.rem_euclid(30.0)))
}

/// `ascendant(jd, place, sun_long)` (:143-180), adapted/intended:
/// Python raises `TypeError` here (`udhayadhi_nazhikai((10,34,0), srt)`
/// at :170 vs the current `(jd, place)` signature). The intended
/// computation is mirrored with the hardcoded birth time (10,34,0)
/// verbatim (:170): elapsed vinadi since sunrise at 10:34 local,
/// previous-day sunrise if before sunrise (utils.py:875-880), then
/// the same rising-duration conversion (this variant uses the
/// *current* sign's duration, :171). The Swiss `houses_ex` flags /
/// set-ayanamsa side effects (:174-178) and the unused nakshatra
/// computation (:179) are dropped. Returns `(sign_index, degree)`.
pub fn ascendant<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
    sun_long: f64,
) -> Result<(i64, f64), String> {
    let durations = place_rising_durations(lat_deg);
    let jd_ut = jd_local - tz_hours / 24.0;
    let sunrise_ut = jyotish_panchanga::sunrise_jd_ut(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let midnight_ut = (jd_local + 0.5).floor() - 0.5 - tz_hours / 24.0;
    let mut srt = (sunrise_ut - midnight_ut) * 24.0;
    let birth_h = 10.0 + 34.0 / 60.0;
    // utils.py:877-880: before today's sunrise, measure from the
    // previous day's sunrise (as 24 + birth - prev_sunrise).
    let mut time_diff = birth_h - srt;
    if birth_h < srt {
        let prev_ut =
            jyotish_panchanga::sunrise_jd_ut(eph, jd_ut - 1.0, lat_deg, lon_deg, tz_hours)?;
        let prev_midnight = midnight_ut - 1.0;
        srt = (prev_ut - prev_midnight) * 24.0;
        time_diff = 24.0 + birth_h - srt;
    }
    // utils.udhayadhi_nazhikai tharparai decomposition (:881-886):
    // (h, m, s) truncated, tharparai1 = h*9000 + m*150 + int(s),
    // ud = tharparai1 / 3600.
    let h = time_diff.floor();
    let rem_min = (time_diff - h) * 60.0;
    let mnt = rem_min.floor();
    let sec = ((rem_min - mnt) * 60.0).floor();
    let tharparai1 = h * 9000.0 + mnt * 150.0 + sec;
    let ud = tharparai1 / 3600.0;
    let sun_long_raasi = (sun_long / 30.0) as i64;
    let idx = sun_long_raasi.rem_euclid(12) as usize;
    let sun_long_rem_vinadi = (sun_long % 30.0) * 60.0;
    let asc_long = (ud * 60.0 - sun_long_rem_vinadi) / durations[idx] * 30.0;
    Ok(((asc_long / 30.0) as i64, asc_long.rem_euclid(30.0)))
}

// ---------------------------------------------------------------------
// Planet positions (the `calculation_type == 'ss'` entry)
// ---------------------------------------------------------------------

/// One entry of [`planet_positions`], mirroring Python's
/// `[p_id, [sign, degree_in_sign]]` (with `'L'` replaced by `None`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SSPlanetPosition {
    /// Repo planet index 0..=8 (Sun..Ketu), or `None` for the
    /// ascendant entry (Python's `const._ascendant_symbol` = `'L'`).
    pub planet: Option<usize>,
    /// Sign index 0..=11.
    pub sign: u32,
    /// Degree in sign 0..30.
    pub degree_in_sign: f64,
}

impl SSPlanetPosition {
    /// Full longitude `sign * 30 + degree` (the reconstruction Python
    /// callers use, e.g. surya_sidhantha.py:422-423).
    pub fn longitude_deg(&self) -> f64 {
        self.sign as f64 * 30.0 + self.degree_in_sign
    }
}

/// `planet_positions(jd, place)` (:372-392), adapted: planets are
/// processed sequentially Sun..Ketu (Python's `planet_list` order),
/// threading the Sun's mandaphala and desantara-corrected mean
/// longitude through the explicit parameters of
/// [`planet_true_longitude`] instead of the mutable globals, and the
/// ascendant (first entry) comes from [`ascendant_new`] fed with the
/// reconstructed SS Sun longitude (:388-390). Rahu/Ketu use the
/// Kali tables directly (Python dies there on a node-key mismatch;
/// see module docs).
/// Sunrise-based vedic weekday for the local date containing `jd_local`
/// (0 = Sunday .. 6 = Saturday), falling back to the civil weekday at
/// polar dates with no sunrise.
fn vedic_vaara_at<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
) -> u32 {
    let jd_ut = jd_local - tz_hours / 24.0;
    match jyotish_panchanga::sunrise_jd_ut(eph, jd_ut, lat_deg, lon_deg, tz_hours) {
        Ok(sr) => jyotish_panchanga::vedic_weekday(jd_ut, tz_hours, sr),
        Err(_) => jyotish_panchanga::civil_weekday(jd_local),
    }
}

pub fn planet_positions<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
) -> Result<Vec<SSPlanetPosition>, String> {
    let vaara = Some(vedic_vaara_at(eph, jd_local, lat_deg, lon_deg, tz_hours));
    planet_positions_inner(eph, jd_local, lat_deg, lon_deg, tz_hours, vaara)
}

fn planet_positions_inner<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
    vaara: Option<u32>,
) -> Result<Vec<SSPlanetPosition>, String> {
    let mut out: Vec<SSPlanetPosition> = Vec::with_capacity(10);
    let mut sun_mean_longitude = 0.0;
    let mut mandaphala_of_sun = 0.0;
    let mut planet_entries: Vec<SSPlanetPosition> = Vec::with_capacity(9);
    for planet in SUN..=KETU {
        let mean_long = planet_mean_longitude_inner(jd_local, lon_deg, planet, vaara)?;
        if planet == SUN {
            sun_mean_longitude = mean_long;
            mandaphala_of_sun = mandaphala_planet_inner(jd_local, SUN, mean_long, vaara)?;
        }
        let true_long = planet_true_longitude_inner(
            jd_local,
            planet,
            mean_long,
            mandaphala_of_sun,
            sun_mean_longitude,
            vaara,
        )?;
        let corrected = true_long.rem_euclid(360.0);
        planet_entries.push(SSPlanetPosition {
            planet: Some(planet),
            sign: (corrected / 30.0).floor() as u32 % 12,
            degree_in_sign: corrected % 30.0,
        });
    }
    let sun_long = planet_entries[0].longitude_deg();
    let (asc_sign, asc_deg) = ascendant_new(eph, jd_local, lat_deg, lon_deg, tz_hours, sun_long)?;
    out.push(SSPlanetPosition {
        planet: None,
        sign: asc_sign.rem_euclid(12) as u32,
        degree_in_sign: asc_deg,
    });
    out.extend(planet_entries);
    Ok(out)
}

// ---------------------------------------------------------------------
// Declination / sunrise-set
// ---------------------------------------------------------------------

/// `_declination_of_sun_1(jd)` (:395-403): modern mean-sun based
/// declination. `jd` is used raw against J2000 (2451545.0) exactly as
/// in Python (callers pass the PyJHora local JD).
pub fn declination_of_sun_1(jd: f64) -> f64 {
    let d = jd - 2451545.0;
    let mean_anomaly_sun = (357.529 * 0.98560028 * d).rem_euclid(360.0);
    let mean_long_sun = (280.459 + 0.98564736 * d).rem_euclid(360.0);
    let sun_ecliptic_long =
        mean_long_sun + 1.915 * sind(mean_anomaly_sun) + 0.020 * sind(2.0 * mean_anomaly_sun);
    let obliquity_sun = 23.439 - 0.00000036 * d;
    (sind(obliquity_sun) * sind(sun_ecliptic_long))
        .clamp(-1.0, 1.0)
        .asin()
        * 180.0
        / std::f64::consts::PI
}

/// `_declination_of_sun(jd)` (:404-410): equinox-anchored sine,
/// `23°27' * sin(360 * days_since_Mar21_noon / 365.25)`. The year is
/// taken from `jd_to_gregorian(jd)` (the local date components).
pub fn declination_of_sun(jd_local: f64) -> f64 {
    let (y, _, _) = gregorian_ymd_from_jd_local(jd_local);
    let jd_eq = jd_from_civil(y, 3, 21, 12.0);
    let days = jd_local - jd_eq;
    (23.0 + 27.0 / 60.0) * sind(360.0 * days / 365.25)
}

/// `sunrise_set(jd, place)` (:411-419), adapted: Python also calls
/// `drik.declination_of_planets(jd, place)` and discards the result
/// (:412) — dropped here (it needs the Swiss ephemeris and cannot
/// affect the return). Only latitude is used (`place.timezone`
/// never enters :416-418). Returns `(sunrise_hours, sunset_hours)`
/// as local float hours; the DMS strings are dropped. Errors where
/// Python's `math.acos` raises `ValueError` (polar day/night).
pub fn sunrise_set(jd_local: f64, lat_deg: f64) -> Result<(f64, f64), String> {
    let decl_sun = declination_of_sun(jd_local);
    let prad = std::f64::consts::PI / 180.0;
    let lat = lat_deg.to_radians();
    let x = -(lat.tan()) * (decl_sun.to_radians().tan());
    if !(-1.0..=1.0).contains(&x) {
        return Err(format!(
            "sunrise_set: acos argument {x} out of domain (polar day/night) for lat {lat_deg}, decl {decl_sun}"
        ));
    }
    let sr_hrs = x.acos() / prad / 15.0;
    Ok((12.0 - sr_hrs, 12.0 + sr_hrs))
}

// ---------------------------------------------------------------------
// Tithi / nakshatra (intended formulae; Python raises — see docs)
// ---------------------------------------------------------------------

/// Result of [`tithi`]: Python returns `[tithi_no, to_dms(fh)]`
/// (:434); the DMS string is decomposed here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SSTithi {
    /// `math.ceil((l_diff / 12) % 30)` (:425-426) — 0 at exact
    /// multiples of 12° (boundary quirk preserved), else 1..=30.
    pub tithi_no: i64,
    /// `tithi_no * 12 - l_diff` degrees left in the tithi (:427;
    /// negative at exact boundaries).
    pub degrees_left: f64,
    /// Hours to tithi end at true daily motions (:430).
    pub hours_left: f64,
    /// Python's `fh` value before `to_dms` formatting (:431-434):
    /// `fract_hours(jd + hours_left) + fract_hours(jd)` — note Python
    /// adds the *hours* value as *days* to the JD (:432); preserved
    /// verbatim, documented here rather than silently fixed.
    pub end_fraction_value: f64,
}

/// `tithi(jd, place)` (:420-434), adapted: Python raises
/// (AttributeError via `planet_positions`, then NameError via
/// `_true_daily_motion_planet`'s undefined `place`). This computes
/// the intended SS tithi from [`planet_positions`] longitudes and
/// [`true_daily_motion_planet`] (fixed) motions. Errors when the
/// true daily motions are equal (Python: ZeroDivisionError at :430).
pub fn tithi<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
) -> Result<SSTithi, String> {
    let vaara = Some(vedic_vaara_at(eph, jd_local, lat_deg, lon_deg, tz_hours));
    let pp = planet_positions_inner(eph, jd_local, lat_deg, lon_deg, tz_hours, vaara)?;
    let sun_long = pp[1].longitude_deg();
    let moon_long = pp[2].longitude_deg();
    let l_diff = (moon_long + 360.0 - sun_long).rem_euclid(360.0);
    let tithi_float = (l_diff / 12.0) % 30.0;
    let tithi_no = tithi_float.ceil() as i64;
    let td_left = tithi_no as f64 * 12.0 - l_diff;
    let sun_dm = true_daily_motion_planet_inner(jd_local, lon_deg, SUN, vaara)?;
    let moon_dm = true_daily_motion_planet_inner(jd_local, lon_deg, MOON, vaara)?;
    let diff = moon_dm - sun_dm;
    if diff == 0.0 {
        return Err("tithi: equal true daily motions (Python ZeroDivisionError)".to_string());
    }
    let th_left = td_left / diff * 24.0;
    let h = jd_fraction_hours(jd_local);
    let fh = jd_fraction_hours(jd_local + th_left);
    Ok(SSTithi {
        tithi_no,
        degrees_left: td_left,
        hours_left: th_left,
        end_fraction_value: fh + h,
    })
}

/// Result of [`nakshatra`]: Python returns `[nak_no, padham_no, to_dms(fh)]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SSNakshatra {
    /// Nakshatra number 1..=27 (`drik.nakshatra_pada`, drik.py:278-296).
    pub nakshatra_no: u32,
    /// Pada 1..=4.
    pub pada: u32,
    /// Degrees to nakshatra end: `(nak_no / 27 * 360) - moon_long` (:439).
    pub degrees_left: f64,
    /// Hours to end at the true daily Moon motion (:441).
    pub hours_left: f64,
    /// Python's `fh` value (same added-as-days quirk as [`SSTithi`]).
    pub end_fraction_value: f64,
}

/// `nakshatra(jd, place)` (:435-445), adapted like [`tithi`]
/// (Python raises via the same broken helpers).
pub fn nakshatra<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
) -> Result<SSNakshatra, String> {
    let vaara = Some(vedic_vaara_at(eph, jd_local, lat_deg, lon_deg, tz_hours));
    let pp = planet_positions_inner(eph, jd_local, lat_deg, lon_deg, tz_hours, vaara)?;
    let moon_long = pp[2].longitude_deg();
    let one_star = 360.0 / 27.0;
    let quotient = (moon_long / one_star) as i64;
    let reminder = moon_long % one_star;
    let pada = (reminder / (360.0 / 108.0)) as i64 + 1;
    let nak_no = quotient + 1;
    let rem = (nak_no as f64 / 27.0 * 360.0) - moon_long;
    let moon_dm = true_daily_motion_planet_inner(jd_local, lon_deg, MOON, vaara)?;
    if moon_dm == 0.0 {
        return Err("nakshatra: zero true daily Moon motion".to_string());
    }
    let nak_left = rem / moon_dm * 24.0;
    let h = jd_fraction_hours(jd_local);
    let fh = jd_fraction_hours(jd_local + nak_left);
    Ok(SSNakshatra {
        nakshatra_no: nak_no as u32,
        pada: pada as u32,
        degrees_left: rem,
        hours_left: nak_left,
        end_fraction_value: fh + h,
    })
}

// ---------------------------------------------------------------------
// Solar month and date
// ---------------------------------------------------------------------

/// `solar_month_and_date(panchanga_date, place)` (:446-470), adapted:
/// `base_time`/`use_utc` are ignored in Python (the sunset/sunrise
/// jd_base code is commented out, :453-455/:464-466), so they are not
/// parameters here. jd starts at wall-clock 10:00 on the date
/// (:451), the month is `int(true_sun_long / 30)` (0-based, of the
/// *start* date — the loop variable is not updated), and daycount
/// walks back day by day until the true Sun longitude's degree-in-sign
/// lies in (0, 1) (:460-469). Python's loop is unbounded; this port
/// caps at 64 steps (the ~0.986°/day step cannot skip a 1° window
/// for long) and errors beyond it.
pub fn solar_month_and_date(
    date: (i64, u32, u32),
    place_lon_deg: f64,
) -> Result<(u32, u32), String> {
    let (y, m, d) = date;
    let mut jd = jd_from_civil(y, m, d, 10.0);
    let sun_true = |jd: f64| -> Result<f64, String> {
        let mean = planet_mean_longitude(jd, place_lon_deg, SUN)?;
        let mand = mandaphala_planet(jd, SUN, mean)?;
        planet_true_longitude(jd, place_lon_deg, SUN, mean, mand, mean)
    };
    let mut sr = sun_true(jd)?;
    let tamil_month = (sr / 30.0) as i64;
    let tamil_month = tamil_month.rem_euclid(12) as u32;
    let mut daycount: u32 = 1;
    while !(sr.rem_euclid(30.0) < 1.0 && sr.rem_euclid(30.0) > 0.0) {
        jd -= 1.0;
        sr = sun_true(jd)?;
        daycount += 1;
        if daycount > 64 {
            return Err("solar_month_and_date: no in-sign day found within 64 days".to_string());
        }
    }
    Ok((tamil_month, daycount))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::Ephemeris;

    const SUN_ID: u8 = 0;
    const MOON_ID: u8 = 1;

    /// Linear-motion stub anchored at Delhi-1990 (same anchor as the
    /// panchanga crate tests) — only used so the sunrise search in
    /// `planet_positions`/`ascendant_new` succeeds; SS longitudes
    /// themselves never consult the ephemeris.
    struct LinearEphemeris {
        jd0_ut: f64,
    }
    impl Ephemeris for LinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                SUN_ID => Ok(256.889783 + 0.98564736 * (jd_ut - self.jd0_ut)),
                MOON_ID => Ok(306.782481 + 13.176358 * (jd_ut - self.jd0_ut)),
                other => Err(format!("unexpected planet id {other}")),
            }
        }
    }

    /// Delhi 1990-01-01 12:34 IST as a PyJHora local JD
    /// (`utils.julian_day_number((1990,1,1),(12,34,0))` oracle value).
    const JD1: f64 = 2447893.023611111;
    /// Delhi 1981-09-13 01:30 local (module __main__ example, :516).
    const JD2: f64 = 2444860.5625;
    const DELHI_LON: f64 = 77.209;

    fn assert_close(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() < tol,
            "expected {expected} +/- {tol}, got {actual}"
        );
    }

    #[test]
    fn epoch_ahargana_and_mean_longitudes() {
        // Oracle epoch scan (shimmed vaara): kan(588465.5)=0,
        // kan(588466.5)=1, kan(588465.0)=-1 (weekday correction).
        assert_eq!(kali_ahargana(588465.5).unwrap(), 0);
        assert_eq!(kali_ahargana(588466.5).unwrap(), 1);
        assert_eq!(kali_ahargana(588465.0).unwrap(), -1);
        assert_close(mean_solar_longitude(588465.5).unwrap(), 0.0, 1e-12);
        assert_close(
            mean_solar_longitude(588466.5).unwrap(),
            0.9856026545889308,
            1e-12,
        );
        assert_close(mean_rahu_longitude(588465.5).unwrap(), 180.0, 1e-12);
        assert_close(
            mean_rahu_longitude(588466.5).unwrap(),
            179.94701518766286,
            1e-12,
        );
        assert_close(mean_lunar_longitude(588465.5).unwrap(), 0.0, 1e-12);
        assert_close(mean_lunar_apogee_longitude(588465.5).unwrap(), 90.0, 1e-12);
        assert_close(mean_ketu_longitude(588465.5).unwrap(), 0.0, 1e-12);
    }

    #[test]
    fn oracle_mean_longitudes_delhi_jd1() {
        // Shimmed-oracle values (civil vaara) at JD1; unpatched Python
        // raises TypeError in kali_ahargana (see module docs).
        assert_eq!(kali_ahargana(JD1).unwrap(), 1859420);
        assert_eq!(kali_ahargana(JD2).unwrap(), 1856388);
        assert_close(mean_solar_longitude(JD1).unwrap(), 249.2879957498517, 1e-9);
        assert_close(mean_lunar_longitude(JD1).unwrap(), 212.70828224346042, 1e-9);
        assert_close(
            mean_lunar_apogee_longitude(JD1).unwrap(),
            197.61119152524043,
            1e-9,
        );
        assert_close(mean_rahu_longitude(JD1).unwrap(), -61.01975591595692, 1e-9);
        assert_close(mean_ketu_longitude(JD1).unwrap(), 118.98024408404308, 1e-9);
    }

    #[test]
    fn oracle_planet_mean_and_corrections_delhi_jd1() {
        // Per-planet _planet_mean_longitude (rounded rate + desantara),
        // fresh-globals sequential oracle values.
        let expected = [
            249.36854514084007,
            212.56979116710716,
            212.1506803071719,
            17.919412394028143,
            70.92181811584675,
            63.052766197426365,
            257.7030740540938,
            299.00339234576353,
            119.00339234576353,
        ];
        for (p, &exp) in expected.iter().enumerate() {
            assert_close(planet_mean_longitude(JD1, DELHI_LON, p).unwrap(), exp, 1e-9);
        }
        assert_close(
            desantara_correction(DELHI_LON, SUN).unwrap(),
            -0.0038888591789226733,
            1e-12,
        );
        assert_close(
            desantara_correction(DELHI_LON, MOON).unwrap(),
            -0.0519908340007555,
            1e-12,
        );
        assert_close(
            bhujantara_correction(SUN, 0.26818661657299264).unwrap(),
            0.0007342062552087963,
            1e-12,
        );
        // Sun mandaphala (sign-flip quirk; oracle global after Sun).
        let sun_mean = planet_mean_longitude(JD1, DELHI_LON, SUN).unwrap();
        assert_close(
            mandaphala_planet(JD1, SUN, sun_mean).unwrap(),
            0.26818661657299264,
            1e-9,
        );
        assert_eq!(mandaphala_planet(JD1, RAHU, 123.0).unwrap(), 0.0);
        assert_eq!(mandaphala_planet(JD1, KETU, 123.0).unwrap(), 0.0);
    }

    #[test]
    fn oracle_true_daily_motions_delhi_jd1() {
        // Shimmed (module-global place) oracle values; unpatched
        // Python raises NameError/UnboundLocalError (see docs).
        assert_close(
            true_daily_motion_planet(JD1, DELHI_LON, SUN).unwrap(),
            0.9531178178334495,
            1e-9,
        );
        assert_close(
            true_daily_motion_planet(JD1, DELHI_LON, MOON).unwrap(),
            11.59995343718217,
            1e-9,
        );
        assert_eq!(true_daily_motion_planet(JD1, DELHI_LON, RAHU).unwrap(), 0.0);
    }

    #[test]
    fn pre_sunrise_uses_sunrise_vedic_vaara_shift() {
        // JD2 = 1981-09-13 01:30 local Delhi (Sunday civil, before
        // sunrise). Sunrise-based vedic weekday is Saturday; shifting
        // the ahargana back one day from the civil formula must move
        // every SS longitude by one day's mean motion, without the
        // Python Sunday +6-day wrap quirk.
        let eph = LinearEphemeris {
            jd0_ut: 2447892.794444,
        };
        let vaara = vedic_vaara_at(&eph, JD2, 28.6139, DELHI_LON, 5.5);
        assert_eq!(vaara, 6, "JD2 pre-sunrise Saturday");
        assert_eq!(
            kali_ahargana_with_vaara(JD2, vaara).unwrap(),
            kali_ahargana(JD2).unwrap() - 1
        );
        let civil_pp = planet_positions_inner(&eph, JD2, 28.6139, DELHI_LON, 5.5, None).unwrap();
        let vedic_pp = planet_positions(&eph, JD2, 28.6139, DELHI_LON, 5.5).unwrap();
        // The tests' linear ephemeris only provides Sun/Moon but SS
        // longitudes never consult it besides the sunrise helper; the
        // Sun entry moves ~0.9856 deg/day.
        let sun_civil = civil_pp[1].longitude_deg();
        let sun_vedic = vedic_pp[1].longitude_deg();
        let diff = (sun_vedic - sun_civil + 540.0).rem_euclid(360.0) - 180.0;
        // One ahargana day back means ~-0.986 deg mean Sun motion plus
        // small mandaphala/desantara variation (not Python's +6 day wrap).
        assert!(
            (-1.2..=-0.8).contains(&diff),
            "Sun shift {diff} should be about one day (~-1 deg), not +6 days"
        );
    }

    #[test]
    fn oracle_planet_positions_delhi_jd1() {
        // Shimmed-oracle planet_positions (Sun..Ketu true longitudes);
        // the ascendant entry depends on the sunrise solver, so with
        // the linear stub only its presence/sign shape is asserted
        // (oracle Swiss value was [0, 1.5584919961346717]).
        let eph = LinearEphemeris {
            jd0_ut: 2447892.794444,
        };
        let pp = planet_positions(&eph, JD1, 28.6139, DELHI_LON, 5.5).unwrap();
        assert_eq!(pp.len(), 10);
        assert_eq!(pp[0].planet, None);
        let expected_true = [
            (8, 9.637465963668319),   // Sun 249.63746596366832
            (7, 4.26501650927878),    // Moon
            (7, 15.942776271881144),  // Mars
            (1, 0.04117316915119318), // Mercury
            (2, 16.471831690815918),  // Jupiter
            (2, 19.26396711221787),   // Venus
            (8, 14.771279808172267),  // Saturn
            (9, 29.00339234576353),   // Rahu
            (3, 29.00339234576353),   // Ketu
        ];
        for (i, &(sign, deg)) in expected_true.iter().enumerate() {
            let e = &pp[i + 1];
            assert_eq!(e.planet, Some(i));
            assert_eq!(e.sign, sign, "planet {i}");
            assert_close(e.degree_in_sign, deg, 1e-9);
        }
        assert!(pp[0].sign < 12 && pp[0].degree_in_sign >= 0.0 && pp[0].degree_in_sign < 30.0);
    }

    #[test]
    fn oracle_tithi_nakshatra_delhi() {
        let eph = LinearEphemeris {
            jd0_ut: 2447892.794444,
        };
        // Oracle (shimmed): tithi [28, "16:23:22"], nakshatra [17, 1, ...]
        let t = tithi(&eph, JD1, 28.6139, DELHI_LON, 5.5).unwrap();
        assert_eq!(t.tithi_no, 28);
        // degrees_left from recorded true longs: 336 - 324.62755054561046
        assert_close(t.degrees_left, 11.372449454389538, 1e-9);
        let sun_dm = 0.9531178178334495;
        let moon_dm = 11.59995343718217;
        assert_close(
            t.hours_left,
            11.372449454389538 / (moon_dm - sun_dm) * 24.0,
            1e-6,
        );
        let n = nakshatra(&eph, JD1, 28.6139, DELHI_LON, 5.5).unwrap();
        assert_eq!(n.nakshatra_no, 17);
        assert_eq!(n.pada, 1);
        assert_close(
            n.degrees_left,
            17.0 / 27.0 * 360.0 - 214.26501650927878,
            1e-9,
        );
    }

    #[test]
    fn oracle_declinations_and_sunrise_set() {
        // Unpatched-working pure entries.
        assert_close(declination_of_sun_1(JD1), -22.840384688736364, 1e-9);
        assert_close(declination_of_sun_1(JD2), 3.0111460925785254, 1e-9);
        assert_close(declination_of_sun(JD1), -22.923960623393363, 1e-9);
        assert_close(declination_of_sun(JD2), 2.8419866714887663, 1e-9);
        let (rise, set) = sunrise_set(JD1, 28.6139).unwrap();
        assert_close(rise, 6.889261638722872, 1e-9);
        assert_close(set, 17.11073836127713, 1e-9);
        let (rise2, set2) = sunrise_set(JD2, 28.6139).unwrap();
        assert_close(rise2, 5.896542768582132, 1e-9);
        assert_close(set2, 18.103457231417867, 1e-9);
        // Polar domain error instead of Python's ValueError.
        assert!(sunrise_set(JD1, 89.0).is_err());
    }

    #[test]
    fn oracle_solar_month_and_date() {
        // Shimmed-oracle integers (month 0-based, daycount).
        assert_eq!(
            solar_month_and_date((1990, 1, 14), DELHI_LON).unwrap(),
            (8, 31)
        );
        assert_eq!(
            solar_month_and_date((1990, 1, 1), DELHI_LON).unwrap(),
            (8, 18)
        );
        assert_eq!(
            solar_month_and_date((1990, 2, 14), DELHI_LON).unwrap(),
            (9, 24)
        );
    }

    #[test]
    fn ascendant_new_smoke_with_stub_sunrise() {
        // Oracle (Swiss sunrise, sun_long=256.889783): Delhi [0, 23.2705],
        // Ujjain [0, 23.8639]. The linear stub sunrise agrees to
        // seconds, so the degree agrees to well under a degree.
        let eph = LinearEphemeris {
            jd0_ut: 2447892.794444,
        };
        let (sign, deg) = ascendant_new(&eph, JD1, 28.6139, DELHI_LON, 5.5, 256.889783).unwrap();
        assert_eq!(sign, 0);
        assert_close(deg, 23.27052309497228, 0.25);
        // Legacy ascendant() runs (intended formula); at this instant
        // its asc_long is negative (elapsed vinadi since sunrise at
        // the hardcoded 10:34 is far below the Sun-sign remainder
        // term), so Python's truncated sign is -1 with degree % 30.
        let (sign2, deg2) = ascendant(&eph, JD1, 28.6139, DELHI_LON, 5.5, 256.889783).unwrap();
        assert_eq!(sign2, -1);
        assert!((0.0..30.0).contains(&deg2));
        // td table at equator is identically zero (tan(0)=0).
        assert!(ascendant_td_table(0.0).iter().all(|&x| x == 0.0));
    }

    #[test]
    fn jd_helpers_known_answers() {
        assert_close(jd_from_civil(1990, 1, 1, 12.0 + 34.0 / 60.0), JD1, 1e-9);
        assert_eq!(gregorian_ymd_from_jd_local(2447892.5), (1990, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2451545.0), (2000, 1, 1));
        assert_close(ahargana_khanda_khaadyaka(JD1), 483862.0236111111, 1e-9);
        let cases: &[(i64, u32, u32)] = &[
            (1800, 1, 1),
            (1900, 3, 1),
            (1990, 1, 1),
            (2000, 2, 29),
            (2100, 3, 1),
            (2399, 12, 31),
        ];
        for &(y, m, d) in cases {
            let exact = jyotish_panchanga::civil_day_number(y as u64, m as u64, d as u64);
            assert_eq!(jdn_from_civil(y, m, d), exact as i64 + 1_721_120);
        }
    }
}
