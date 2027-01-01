// SPDX-License-Identifier: AGPL-3.0-or-later
//! Annual (Tajaka / varsha) dashas and the Sudarsana Chakra dasha:
//! parity port of PyJHora `jhora/horoscope/dhasa/annual/mudda.py`
//! (Mudda = Varsha Vimshottari), `annual/patyayini.py`,
//! `raasi/narayana.py::varsha_narayana_dhasa_bhukthi` and
//! `dhasa/sudharsana_chakra.py` (note the engine's spelling), under
//! the dispatch/normalisation semantics of `app/service.py`
//! (`ANNUAL_DASHAS` registry, `annual_dasha`, `sudarsana_dasha`,
//! `_norm_system`, `_normalize_rows`, `_pivot_periods`).
//!
//! # Service conventions ported (verified against the Python oracle)
//!
//! `service.annual_dasha(birth, profile, system, years_completed)`
//! always returns depth-2 rows (mahadasha + antardasha/bhukti) — the
//! service layer caps depth at 2 (annual_dasha hard-codes
//! `dhasa_level_index=2`, and `service.sudarsana_dasha` calls the
//! engine at its ANTARA default), so a hosted depth argument does not
//! reach these engines through the service. This crate exposes the
//! engines' own depth range through the `*_depth` entry points; see
//! "# Depth" below. The year-counting convention differs per system
//! (`service.py:1542-1590`):
//!
//! | system (service key) | engine call | `years` semantics |
//! |---|---|
//! | `mudda` | `mudda_dhasa_bhukthi(jd_local, place, yc, level=2)` | `yc` = completed years, passed straight through |
//! | `varsha_vimsottari` | `varsha_vimsottari_dhasa_bhukthi(jd_local, place, years=yc)` | identical engine (Mudda *is* Varsha Vimshottari); identical output |
//! | `patyayini` | `get_dhasa_bhukthi(next_solar_date(jd, place, yc, 1, 1), place)` | epoch = solar return for `yc` (fast path: `yc=1` → birth JD exactly) |
//! | `varsha_narayana` | `varsha_narayana_dhasa_bhukthi(dob, tob, place, years=yc+1)` | **inclusive**: engine years = `yc+1` (`yc=0` → `years=1` → birth JD epoch) |
//!
//! `years_completed` is validated at every public entry to 0..=1000
//! ([`validate_years_completed`]); values outside return `Err` naming
//! the parameter (the hosted API maps this to HTTP 422). The Python
//! engine itself also accepts 0 (birth year — the parity vectors
//! include a `yc=0` sample), but the hosted API contract requires at
//! least 1, so 0 is rejected here; private engine calls in tests
//! still exercise the `yc=0` oracle cases. `years+1` (Varsha
//! Narayana) and `vim_id+years` (Mudda seed index) use checked
//! arithmetic and return `Err` rather than wrapping.
//!
//! Delhi spot checks (birth 01/01/1990 12:34 +5:30, Lahiri/Mean),
//! recorded from live `py -3.11 app.service.annual_dasha` runs:
//!
//! * Mudda / Varsha Vimshottari: first MD lord Ketu (`yc=0`, start
//!   1990-01-01T08:11), Venus (`yc=1`), Jupiter (`yc=33`).
//! * Patyayini: `yc=1` first MD Mercury, MD order
//!   Mercury, Moon, Jupiter, Venus, Mars, Sun, Saturn, L.
//! * Varsha Narayana: `yc=0` first MD Gemini (`Ge`), MD order
//!   Ge, Aq, Li, Vi, Ta, Cp, Sg, Le, Ar, Pi, Sc, Cn.
//! * Sudarsana: 1296 rows; first row triples `[[11,10,8],[11,10,8]]`
//!   at the birth tuple, duration `1/12` yr.
//!
//! # Per-system algorithms
//!
//! * **Mudda / Varsha Vimshottari** (`mudda.py`): seed lord =
//!   Vimshottari lord of the Moon nakshatra
//!   (`vimsottari_adhipati(nak, seed_star=3)`, reused as
//!   `jyotish_core::vimshottari_lord_id_for_nakshatra`), then the
//!   oracle quirk `lord_id = (lord_id + years) % 9` mapped through
//!   `varsha_vimsottari_adhipati_list` = insertion order of
//!   `varsha_vimsottari_days` = `[0,1,2,7,4,6,3,8,5]` with day-weights
//!   Sun 18, Moon 30, Mars 21, Mercury 51, Jupiter 48, Venus 60,
//!   Saturn 57, Rahu 54, Ketu 21 (sum 360). Seed start =
//!   `jd + years*year_duration - fraction_elapsed*period_days`
//!   (literal Python: the elapsed term is subtracted in *days*,
//!   unscaled). 9 MDs cycle the varsha list; MD duration-days =
//!   `days[lord]*year_duration/360`. Depth-2 bhuktis:
//!   `days[child]*days[maha]/360 * year_duration/360` days, children
//!   cycling from the maha lord; depths >= 3 recurse with the same
//!   `parent_days*days[child]/360` product (`_children_planetary`).
//!   `year_duration` is the resolved
//!   `drik.dhasa_year_duration` default (true sidereal year).
//!   Python's emitted third element is **days** (`round(dur_days,2)`
//!   then `round(...,3)`); Rust `duration_years` is that day count
//!   divided by the resolved year length. Starts use unrounded days.
//! * **Patyayini** (`patyayini.py`): chart at the solar-return epoch
//!   `jd_years` (planets Sun..Saturn plus Lagna; Rahu/Ketu excluded),
//!   sorted stably by degree-in-sign; arcs are the first entry's
//!   absolute degree-in-sign then successive degree differences;
//!   weights `w = arc/sum(arcs)`. Compressed annual cycle
//!   (`TOTAL_YEARS=1`): MDs in sorted order from the epoch, JD steps
//!   `dur_years * avg_year_days` (`avg_year_days` = resolved true
//!   sidereal year at the epoch); depth-2 children cycle from the
//!   MD's own index, child years `md_years * w[child]`, unrounded.
//!   Lords are planet names, with the Lagna token `"L"` (service
//!   `_map_lord_token` leaves `'L'` as-is).
//! * **Varsha Narayana** (`narayana.py`): chart = annual (solar-
//!   return) chart, seed sign from `_varsha_naryana_seed`
//!   (owner of the `(annual_lagna + years-1)`-th house, in the annual
//!   chart), progression from the normal/Ketu-exception/
//!   Saturn-exception tables by seed occupancy, MD durations =
//!   `_dhasa_duration(sign, varsha=True)` (Narayana count, exaltation
//!   ±1, ×3), cycle 2 = `12 - cycle1` clamped at 0 (literal oracle
//!   quirk: with the ×3 scaling most cycle-2 MDs are zero), children
//!   equal-twelfths of the MD in `_narayana_antardhasa` order, JD
//!   factor `year_duration(birth)/360` days per varsha unit. Python's
//!   emitted third element is in those varsha units (`round(...,3)`,
//!   360 units = one resolved year); Rust `duration_years` divides
//!   by 360. Lords are **sign codes** (`SIGN_CODES`). 24 MDs × 12
//!   children = 288 rows at depth 2 (service pivot merges the
//!   duplicated cycle-2 lords into 12 MD nodes); deeper levels split
//!   each parent into equal twelfths in `_narayana_antardhasa` order.
//! * **Sudarsana** (`sudharsana_chakra.py`, service defaults:
//!   depth 2, `years_from_dob=1`, `dhasa_cycles=9`,
//!   `use_sidereal=False`): base triple = (lagna sign, Moon sign,
//!   Sun sign) at birth; anchor `jd0` = solar return for year 1 =
//!   birth JD (fast path); year length = `const.tropical_year`
//!   (365.242190 d); leaf step = year/12 d, duration `1/12` yr.
//!   Each row is `[[triple_L1, triple_L2, ...], start, dur]` where
//!   triples roll all three signs by the same offset. 9 cycles ×
//!   12^depth rows (1296 at the service depth 2; 15552 at depth 3).
//!   See [`SudarsanaRow`] for the Rust mapping.
//!
//! # Epoch (annual) lagna — place-aware variants preferred
//!
//! Python reads the lagna of the *annual* chart at `jd_years` for
//! Patyayini's `L` entry (`patyayini.py`: `divisional_chart(jd_years,
//! place)`) and for Varsha Narayana's seed house
//! (`narayana.py::_varsha_naryana_seed`: `rasi_chart(jd_at_years)`,
//! with `jd_at_years = next_solar_date(dob, place, years)` — the same
//! JD this port derives as its epoch). The place-aware entry points
//! ([`annual_dasha_rows_at_place`], [`sudarsana_rows_at_place`])
//! compute that epoch lagna with
//! `jyotish_panchanga::ascendant_deg_sidereal_lahiri_apparent(epoch_jd_ut,
//! lat, lon)` (pure JD+place math, port of `drik.ascendant`;
//! panchanga-crate measured agreement with the oracle ascendant
//! ≤0.0005° on its Delhi/Sydney samples — signed diffs +0.000017° /
//! +0.000443°, ≤0.0009° over its wider probe grid — so ordering
//! flips require two degrees-in-sign within ~0.001°). Prefer them whenever
//! the birth place is known: they reproduce the oracle's Patyayini
//! `L` placement and Varsha Narayana seed sign at every epoch.
//!
//! The legacy [`annual_dasha_rows`] signature (single `lagna_deg`) is
//! kept for compatibility: it reuses the supplied *natal* lagna
//! longitude at every epoch (exact where the epoch chart is the
//! birth chart; an approximation otherwise — planet longitudes are
//! still queried at the epoch JD). Mudda/Varsha-Vimshottari ignore
//! the lagna entirely; Sudarsana needs only the natal lagna sign.
//!
//! # Depth
//!
//! The service caps these systems at depth 2 (see above). The engine
//! modules themselves accept `dhasa_level_index` 1..=6; the
//! signature-preserving entry points keep the service depth via
//! [`DEFAULT_ANNUAL_DEPTH`], and explicit depths are exposed by
//! [`annual_dasha_rows_depth`], [`annual_dasha_rows_at_place_depth`],
//! [`sudarsana_rows_depth`] and [`sudarsana_rows_at_place_depth`]
//! (1..=6, `Err` outside). Row counts and emitted-duration rounding
//! per system at depth `d`:
//!
//! | system | rows | duration rounding |
//! |---|---|---|
//! | Mudda / Varsha Vimshottari | `9^d` | days rounded to 2 (d=1,2) or `d+1` (d>=3), then / year length |
//! | Patyayini | `8^d` | unrounded years |
//! | Varsha Narayana | `24 * 12^(d-1)` | varsha units rounded to `d+1`, then / 360 |
//! | Sudarsana | `9 * 12^d` | `1/12^(d-1)` years |
//!
//! Depth-3 parity is recorded in `parity/annual_depth3_vectors.json`
//! (generated by `parity/gen_annual_depth3_vectors.py`, which calls
//! the engine modules directly at `dhasa_level_index=3` because the
//! service cap above means the service path cannot produce depth 3):
//! Delhi `yc=33` and Mumbai `yc=10`, row counts 729 / 512 / 3456 /
//! 15552, lord sequences exact and starts within an hour of the
//! oracle.
//!
//! # Porting deviations (documented)
//!
//! * **`next_solar_date`.** Ported as: engine-years 1 → birth JD
//!   (Python fast path); otherwise the forward Sun crossing of the
//!   natal Sun longitude seeded 10 d before
//!   `birth + (years-1)*tropical_year`, via the public
//!   [`jyotish_core::sun_crossing_jd`], instead of Python's day-scan
//!   plus sunrise-Lagrange `__next_solar_jd` (sub-day differences);
//!   falls back to the guess if no crossing is found (fixed-Sun
//!   stubs), where Python would not terminate.
//! * **True sidereal year length** is computed with
//!   `sun_crossing_jd` (previous/next Aries entry bracketing the JD)
//!   and falls back to `const.sidereal_year` (365.256364 d) when the
//!   ephemeris yields no bracket (fixed-Sun stubs) — the same
//!   pattern as `jyotish-rasi-dashas`.
//! * Chart helpers for Varsha Narayana (house owner, stronger
//!   rasi/planet, Narayana duration/antardhasa) are ported locally
//!   from `house.py`/`narayana.py` — `jyotish-core` does not export
//!   them — following the `jyotish-rasi-dashas` port of the same
//!   rules, with the documented classical stronger-rasi/planet Rule 2/3
//!   corrections (docs/ACCURACY.md items 18 and 35). The raw depth-3
//!   oracle lord paths therefore use `annual_depth3_classical_corrections.json`
//!   alongside `annual_depth3_vectors.json` in the ignored regression test.

use jyotish_core::{jd_ut_to_local_tuple, sun_crossing_jd};
use jyotish_core::{nakshatra_pada, sign_of_longitude, SIGN_CODES};
use jyotish_dashas::{
    vimshottari_lord_id_for_nakshatra, DashaRow, PLANET_NAMES, SIDEREAL_YEAR_DAYS,
};
use jyotish_ephem::Ephemeris;
use jyotish_panchanga::ascendant_deg_sidereal_lahiri_apparent;

/// `const.tropical_year = 365.242190` days (`const.py:280`): the
/// `next_solar_date` guess year and the Sudarsana year basis
/// (`use_sidereal=False` service default).
pub const TROPICAL_YEAR_DAYS: f64 = 365.242190;

/// Moon planet id (engine convention).
const MOON_ID: u8 = 1;
/// Sun planet id (engine convention).
const SUN_ID: u8 = 0;
/// `vimsottari.one_star = 360/27`.
const ONE_STAR_DEG: f64 = 360.0 / 27.0;

/// Python `round(x, ndigits)` with half-to-even at `digits` places.
fn py_round(x: f64, digits: i32) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let nd = digits.max(0) as usize;
    format!("{x:.*}", nd).parse::<f64>().unwrap_or(x)
}

/// Service-style system normalisation (`service._norm_system`):
/// lowercase, strip spaces / underscores / hyphens.
fn norm_system(system: &str) -> String {
    system
        .to_lowercase()
        .chars()
        .filter(|c| *c != ' ' && *c != '_' && *c != '-')
        .collect()
}

fn check_args(jd_ut: f64, tz_hours: f64, lagna_deg: f64, who: &str) -> Result<f64, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() || !lagna_deg.is_finite() {
        return Err(format!(
            "{who}: non-finite jd_ut ({jd_ut}), tz_hours ({tz_hours}) or lagna_deg ({lagna_deg})"
        ));
    }
    Ok(lagna_deg.rem_euclid(360.0))
}

/// How the lagna longitude feeding an epoch chart is sourced:
/// either a fixed supplied longitude (the legacy `lagna_deg`
/// behaviour) or the real ascendant at the epoch JD for a birth
/// place (`jyotish_panchanga::ascendant_deg_sidereal_lahiri_apparent` —
/// apparent sidereal time/obliquity form, the port of
/// `drik.ascendant(jd_local, place)`; same instant, since the helper
/// takes UT JD and Python converts `jd_local - tz/24`).
#[derive(Debug, Clone, Copy)]
enum LagnaInput {
    NatalDeg(f64),
    Place { lat_deg: f64, lon_deg: f64 },
}

/// Sidereal ascendant at `jd_ut` in the backend's own ayanamsa frame.
/// Uses the backend's exact Swiss `swe_houses_ex` (`hsys='P'`, matching
/// `drik.ascendant`) when available; falls back to the panchanga
/// apparent-frame Lahiri helper for FFI-free/test backends.
fn ascendant_for_eph<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> f64 {
    if let Some(Ok(h)) = eph.houses(jd_ut, lat_deg, lon_deg, b'P') {
        if h.ascendant_deg.is_finite() {
            return h.ascendant_deg.rem_euclid(360.0);
        }
    }
    ascendant_deg_sidereal_lahiri_apparent(jd_ut, lat_deg, lon_deg)
}

impl LagnaInput {
    /// Ascendant longitude (deg, 0..360) of the chart at `jd_ut`.
    fn deg_at<E: Ephemeris>(&self, eph: &E, jd_ut: f64) -> f64 {
        match *self {
            LagnaInput::NatalDeg(deg) => deg,
            LagnaInput::Place { lat_deg, lon_deg } => {
                ascendant_for_eph(eph, jd_ut, lat_deg, lon_deg)
            }
        }
    }
}

/// Validate a birth place for the ascendant helper: finite, and
/// latitude strictly inside (-90, 90) — the horizon point is
/// degenerate at the poles (the helper's `tan(lat)` diverges).
fn check_place(lat_deg: f64, lon_deg: f64, who: &str) -> Result<(f64, f64), String> {
    if !lat_deg.is_finite() || !lon_deg.is_finite() || lat_deg.abs() >= 90.0 {
        return Err(format!(
            "{who}: invalid place latitude {lat_deg} / longitude {lon_deg} (need finite latitude in (-90, 90), finite longitude)"
        ));
    }
    Ok((lat_deg, lon_deg))
}

fn planet_lon_norm<E: Ephemeris>(eph: &E, jd_ut: f64, id: u8, who: &str) -> Result<f64, String> {
    let lon = eph.planet_longitude(jd_ut, id)?;
    if !lon.is_finite() {
        return Err(format!(
            "{who}: ephemeris returned non-finite longitude {lon} for planet id {id} at JD(UT) {jd_ut}"
        ));
    }
    Ok(lon.rem_euclid(360.0))
}

fn no_sun_crossing_error(e: &str) -> bool {
    e.starts_with("sun_crossing_jd: no forward Sun crossing")
        || e.starts_with("sun_crossing_jd: no backward Sun crossing")
}

fn sun_is_stationary<E: Ephemeris>(eph: &E, jd_ut: f64, who: &str) -> Result<bool, String> {
    let a = planet_lon_norm(eph, jd_ut - 1.0, SUN_ID, who)?;
    let b = planet_lon_norm(eph, jd_ut + 1.0, SUN_ID, who)?;
    let moved = (b - a).rem_euclid(360.0);
    Ok(moved < 1e-12 || (360.0 - moved).abs() < 1e-12)
}

/// Resolved `drik.dhasa_year_duration` default (true sidereal year
/// bracketing `jd_ut`) via [`sun_crossing_jd`]. Backend ephemeris
/// errors propagate; only the documented fixed-Sun stub fallback
/// (`const.sidereal_year`) applies when the Sun is stationary / has no
/// Aries bracket.
fn resolved_year_days<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    let prev = sun_crossing_jd(eph, 0.0, jd_ut - 1e-7, -1);
    let next = sun_crossing_jd(eph, 0.0, jd_ut + 1e-7, 1);
    match (prev, next) {
        (Ok(prev), Ok(next)) => {
            let span = next - prev;
            if span.is_finite() && span > 300.0 && span < 430.0 {
                return Ok(span);
            }
        }
        (Err(e), _) if !no_sun_crossing_error(&e) => return Err(e),
        (_, Err(e)) if !no_sun_crossing_error(&e) => return Err(e),
        _ => {}
    }
    if sun_is_stationary(eph, jd_ut, "resolved_year_days")? {
        Ok(SIDEREAL_YEAR_DAYS)
    } else {
        Err(format!(
            "resolved_year_days: invalid/no sidereal-year bracket at JD(UT) {jd_ut}"
        ))
    }
}

/// Port of `drik.next_solar_date(jd, place, years, 1, 1)`
/// (`use_sidereal=False`): `years == 1` returns the birth JD exactly
/// (Python fast path); otherwise the moment the Sun next reaches its
/// natal longitude after `birth + (years-1)*tropical_year` (seeded
/// 10 d early). See the module docs for the deviation note.
fn next_solar_date_ut<E: Ephemeris>(eph: &E, jd_birth_ut: f64, years: i64) -> Result<f64, String> {
    if years == 1 {
        return Ok(jd_birth_ut);
    }
    let sun_lon = planet_lon_norm(eph, jd_birth_ut, SUN_ID, "next_solar_date")?;
    // Float form: avoids `years - 1` integer overflow if the helper is
    // ever called directly with i64::MIN.
    let frac = (years as f64) - 1.0;
    let target = (sun_lon + 360.0 * frac).rem_euclid(360.0);
    let guess = jd_birth_ut + TROPICAL_YEAR_DAYS * frac;
    let seed = guess - 10.0;
    match sun_crossing_jd(eph, target, seed, 1) {
        Ok(jd) => {
            // `sun_crossing_jd` returns the seed when delta0 == 0. For a
            // stationary fixed-Sun stub that is not an actual solar
            // return; return the documented guess fallback explicitly.
            if (jd - seed).abs() < 1e-12 && sun_is_stationary(eph, guess, "next_solar_date")? {
                Ok(guess)
            } else {
                Ok(jd)
            }
        }
        Err(e) if no_sun_crossing_error(&e) => {
            if sun_is_stationary(eph, guess, "next_solar_date")? {
                Ok(guess)
            } else {
                Err(e)
            }
        }
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------------------
// Mudda / Varsha Vimshottari (annual/mudda.py)
// ---------------------------------------------------------------------------

/// `const.varsha_vimsottari_adhipati_list`: insertion order of
/// `const.varsha_vimsottari_days` keys (`const.py:314-315`).
const VAR_LIST: [u8; 9] = [0, 1, 2, 7, 4, 6, 3, 8, 5];
/// `varsha_vimsottari_days` by planet id 0..=8 (sum 360).
const VAR_DAYS: [f64; 9] = [18.0, 30.0, 21.0, 51.0, 48.0, 60.0, 57.0, 54.0, 21.0];
/// `human_life_span_for_varsha_vimsottari_dhasa` = 360.
const VAR_HUMAN_SPAN: f64 = 360.0;

fn var_next_pos(pos: usize) -> usize {
    (pos + 1) % 9
}

/// Mudda / Varsha Vimshottari rows at `depth` (1..=6; 9^depth rows),
/// mirroring `mudda.varsha_vimsottari_dhasa_bhukthi(jd, place, years,
/// dhasa_level_index=depth)` with `jd` the birth JD. `years` is the
/// *completed-years* count passed straight into the engine
/// (`lord_id = (vimsottari_lord + years) % 9`, then mapped through
/// the varsha list; seed start `+ years*year_duration`).
fn mudda_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    years: i64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let moon_lon = planet_lon_norm(eph, jd_ut, MOON_ID, "mudda")?;
    let (nak_idx, _pada) = nakshatra_pada(moon_lon);
    let rem = moon_lon - nak_idx as f64 * ONE_STAR_DEG;
    let fraction_elapsed = rem / ONE_STAR_DEG;

    // varsha_vimsottari_dasha_start_date oracle quirk, preserved:
    // add years to the *planet id*, mod 9, THEN map via VAR_LIST.
    // checked_add: `years` is validated to 1..=1000 at the public
    // entry, but the private engine must never wrap/panic if called
    // directly with a hostile value.
    let vim_id = vimshottari_lord_id_for_nakshatra(nak_idx) as i64;
    let seed_index = vim_id.checked_add(years).ok_or_else(|| {
        format!("mudda: years_completed {years} overflows the varsha lord index (vim_id {vim_id})")
    })?;
    let mapped_idx = seed_index.rem_euclid(9) as usize;
    let seed_lord = VAR_LIST[mapped_idx];
    let seed_pos = VAR_LIST.iter().position(|&g| g == seed_lord).unwrap();

    let year_duration = resolved_year_days(eph, jd_ut)?;
    let period_elapsed_days = fraction_elapsed * VAR_DAYS[seed_lord as usize];
    let seed_start_ut = jd_ut + years as f64 * year_duration - period_elapsed_days;

    // varsha_vimsottari_mahadasa: 9 MDs, unrounded day steps.
    let mut mds: Vec<(u8, f64, f64)> = Vec::with_capacity(9); // (lord, start UT, dur days)
    let mut cursor = seed_start_ut;
    let mut pos = seed_pos;
    for _ in 0..9 {
        let lord = VAR_LIST[pos];
        let dur_days = VAR_DAYS[lord as usize] * year_duration / 360.0;
        mds.push((lord, cursor, dur_days));
        cursor += dur_days;
        pos = var_next_pos(pos);
    }

    let mut rows = Vec::with_capacity(9usize.pow(depth));
    if depth == 1 {
        // L1: round(maha_dur_days, depth+1=2) (mudda.py:206).
        for &(maha_lord, maha_start_ut, dur_days) in &mds {
            rows.push(DashaRow {
                lords: vec![PLANET_NAMES[maha_lord as usize].to_string()],
                start: jd_ut_to_local_tuple(maha_start_ut, tz_hours),
                duration_years: Some(py_round(dur_days, 2) / year_duration),
            });
        }
        return Ok(rows);
    }
    for &(maha_lord, maha_start_ut, dur_days) in &mds {
        // Depth 2 uses varsha_vimsottari_bhukti; depths 3+ use
        // _children_planetary/_recurse. Both compute child duration
        // days = parent_dur_days * days[child]/360 (bhukti factor
        // days[child]*days[maha]/360 * year_duration/360 is the same
        // product) and advance starts by unrounded durations, so one
        // recursion serves all depths >= 2; only the emitted-duration
        // rounding differs (depth 2: round(days,2) from bhukti, then
        // round(...,3) no-op; depth >= 3: round(days, depth+1)).
        let mut prefix = vec![PLANET_NAMES[maha_lord as usize].to_string()];
        mudda_emit_children(
            maha_lord,
            maha_start_ut,
            dur_days,
            &mut prefix,
            2,
            depth,
            year_duration,
            tz_hours,
            &mut rows,
        );
    }
    Ok(rows)
}

/// Recursive child emission for Mudda depths >= 2 (`_children_planetary`
/// / `_recurse`, `mudda.py:174-198`): children cycle the varsha list
/// from the parent lord; child duration-days =
/// `parent_dur_days * days[child] / 360`.
#[allow(clippy::too_many_arguments)]
fn mudda_emit_children(
    parent_lord: u8,
    start_ut: f64,
    parent_dur_days: f64,
    prefix: &mut Vec<String>,
    child_level: u32,
    depth: u32,
    year_duration: f64,
    tz_hours: f64,
    out: &mut Vec<DashaRow>,
) {
    let mut pos = VAR_LIST.iter().position(|&g| g == parent_lord).unwrap();
    let mut cursor = start_ut;
    for _ in 0..9 {
        let child = VAR_LIST[pos];
        let child_dur_days = parent_dur_days * VAR_DAYS[child as usize] / VAR_HUMAN_SPAN;
        prefix.push(PLANET_NAMES[child as usize].to_string());
        if child_level == depth {
            let emitted_days = if depth == 2 {
                py_round(child_dur_days, 2)
            } else {
                py_round(child_dur_days, depth as i32 + 1)
            };
            out.push(DashaRow {
                lords: prefix.clone(),
                start: jd_ut_to_local_tuple(cursor, tz_hours),
                duration_years: Some(emitted_days / year_duration),
            });
        } else {
            mudda_emit_children(
                child,
                cursor,
                child_dur_days,
                prefix,
                child_level + 1,
                depth,
                year_duration,
                tz_hours,
                out,
            );
        }
        prefix.pop();
        cursor += child_dur_days;
        pos = var_next_pos(pos);
    }
}

// ---------------------------------------------------------------------------
// Patyayini (annual/patyayini.py)
// ---------------------------------------------------------------------------

/// One Patyayini chart entry (Lagna token or planet) at the epoch.
#[derive(Clone)]
struct PatyayiniEntry {
    lord: String,
    deg_in_sign: f64,
}

/// Patyayini rows at `depth` (1..=6; 8^depth rows), mirroring
/// `patyayini.get_dhasa_bhukthi(jd_years, place, dhasa_level_index=depth)`
/// compressed-to-annual cycle, where `jd_years` is the solar-return
/// epoch for `years_completed` completed years.
fn patyayini_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna: &LagnaInput,
    years_completed: i64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let epoch_ut = next_solar_date_ut(eph, jd_ut, years_completed)?;
    let avg_year_days = resolved_year_days(eph, epoch_ut)?;

    // Chart at the epoch: 'L' first, then Sun..Saturn (Rahu/Ketu
    // excluded), keyed by degree-in-sign for the arc sort. The 'L'
    // degree-in-sign is the ascendant at the epoch JD (see
    // LagnaInput) — Python's divisional_chart(jd_years) lagna.
    let mut entries: Vec<PatyayiniEntry> = Vec::with_capacity(8);
    entries.push(PatyayiniEntry {
        lord: "L".to_string(),
        deg_in_sign: sign_of_longitude(lagna.deg_at(eph, epoch_ut)).1,
    });
    for id in 0..=6u8 {
        let lon = planet_lon_norm(eph, epoch_ut, id, "patyayini")?;
        entries.push(PatyayiniEntry {
            lord: PLANET_NAMES[id as usize].to_string(),
            deg_in_sign: sign_of_longitude(lon).1,
        });
    }
    // Stable sort by degree-in-sign (Python list.sort is stable).
    entries.sort_by(|a, b| {
        a.deg_in_sign
            .partial_cmp(&b.deg_in_sign)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // Arcs: first = absolute degree; rest = successive differences.
    let mut arcs: Vec<f64> = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        arcs.push(if i == 0 {
            e.deg_in_sign
        } else {
            e.deg_in_sign - entries[i - 1].deg_in_sign
        });
    }
    let sum: f64 = arcs.iter().sum();
    if sum <= 0.0 {
        return Err(format!(
            "patyayini: Invalid Patyayini setup: sum of arcs is non-positive ({sum})"
        ));
    }
    let weights: Vec<f64> = arcs.iter().map(|a| a / sum).collect();
    let n = entries.len();

    // MD blocks from the epoch, TOTAL_YEARS = 1 (compressed).
    let mut maha_blocks: Vec<(usize, f64, f64)> = Vec::with_capacity(n); // (entry idx, start UT, dur years)
    let mut cursor = epoch_ut;
    for (idx, &dur_years) in weights.iter().enumerate() {
        maha_blocks.push((idx, cursor, dur_years));
        cursor += dur_years * avg_year_days;
    }

    let mut rows = Vec::with_capacity(n.pow(depth));
    if depth == 1 {
        for &(md_idx, md_start_ut, md_years) in &maha_blocks {
            rows.push(DashaRow {
                lords: vec![entries[md_idx].lord.clone()],
                start: jd_ut_to_local_tuple(md_start_ut, tz_hours),
                duration_years: Some(md_years),
            });
        }
        return Ok(rows);
    }
    // Depths >= 2: the L2 flat loop and the L3+ _recurse share the same
    // rule (children cycle from the parent index, child years =
    // parent_years * w[child], JD steps unrounded), so one recursion
    // serves all depths (patyayini.py:114-163).
    for (d, &(md_idx, md_start_ut, md_years)) in maha_blocks.iter().enumerate() {
        let mut prefix = vec![entries[md_idx].lord.clone()];
        patyayini_emit_children(
            &entries,
            &weights,
            d,
            md_start_ut,
            md_years,
            &mut prefix,
            2,
            depth,
            avg_year_days,
            tz_hours,
            &mut rows,
        );
    }
    Ok(rows)
}

/// Recursive child emission for Patyayini depths >= 2 (`_recurse`,
/// `patyayini.py:114-130`).
#[allow(clippy::too_many_arguments)]
fn patyayini_emit_children(
    entries: &[PatyayiniEntry],
    weights: &[f64],
    parent_idx: usize,
    start_ut: f64,
    parent_years: f64,
    prefix: &mut Vec<String>,
    child_level: u32,
    depth: u32,
    avg_year_days: f64,
    tz_hours: f64,
    out: &mut Vec<DashaRow>,
) {
    let n = entries.len();
    let mut cursor = start_ut;
    for k in 0..n {
        let bn = (parent_idx + k) % n;
        let cdur_years = parent_years * weights[bn];
        prefix.push(entries[bn].lord.clone());
        if child_level == depth {
            out.push(DashaRow {
                lords: prefix.clone(),
                start: jd_ut_to_local_tuple(cursor, tz_hours),
                duration_years: Some(cdur_years),
            });
        } else {
            patyayini_emit_children(
                entries,
                weights,
                bn,
                cursor,
                cdur_years,
                prefix,
                child_level + 1,
                depth,
                avg_year_days,
                tz_hours,
                out,
            );
        }
        prefix.pop();
        cursor += cdur_years * avg_year_days;
    }
}

// ---------------------------------------------------------------------------
// Chart helpers for Varsha Narayana (house.py / narayana.py subset,
// following the jyotish-rasi-dashas port of the same rules)
// ---------------------------------------------------------------------------

const MARS_ID: usize = 2;
const MERCURY_ID: usize = 3;
const JUPITER_ID: usize = 4;
const SATURN_ID: usize = 6;
const RAHU_ID: usize = 7;
const KETU_ID: usize = 8;

/// `const._house_owners_list` (`const.py:527`).
const FIXED_OWNERS: [i32; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];
/// `const.house_strengths_of_planets` (`const.py:405-415`).
const HOUSE_STRENGTHS: [[i32; 12]; 9] = [
    [4, 1, 2, 2, 5, 2, 0, 3, 3, 1, 1, 3],
    [2, 4, 3, 5, 3, 3, 2, 0, 2, 2, 2, 2],
    [5, 2, 1, 0, 3, 1, 2, 5, 3, 4, 2, 3],
    [2, 3, 5, 1, 3, 5, 3, 2, 2, 2, 2, 0],
    [3, 1, 1, 4, 3, 1, 1, 3, 5, 0, 2, 5],
    [2, 5, 3, 1, 1, 0, 5, 2, 3, 3, 3, 4],
    [0, 3, 3, 1, 1, 3, 4, 1, 2, 5, 5, 2],
    [1, 4, 4, 1, 1, 3, 3, 0, 0, 3, 1, 3],
    [1, 0, 0, 1, 1, 3, 3, 4, 4, 3, 1, 3],
];
const EXALTED: i32 = 4;
const DEBILITATED: i32 = 0;

fn norm12(s: i32) -> i32 {
    s.rem_euclid(12)
}
fn is_odd_sign(s: i32) -> bool {
    norm12(s) % 2 == 0
}
fn is_movable(s: i32) -> bool {
    norm12(s) % 3 == 0
}
fn is_fixed_sign(s: i32) -> bool {
    norm12(s) % 3 == 1
}
fn is_dual(s: i32) -> bool {
    norm12(s) % 3 == 2
}
fn is_even_footed(s: i32) -> bool {
    matches!(norm12(s), 3 | 4 | 5 | 9 | 10 | 11)
}
/// `((12 + (to-from)) % 12) + 1` inclusive count (direction +1).
fn count_rasis(from: i32, to: i32) -> i32 {
    (12 + (to - from)).rem_euclid(12) + 1
}
fn sign_code(sign: i32) -> String {
    SIGN_CODES[norm12(sign) as usize].to_string()
}

/// Positions in one chart: per-planet sign/degree plus ascendant.
#[derive(Debug, Clone)]
struct Chart {
    sign: [i32; 9],
    deg: [f64; 9],
    asc_sign: i32,
}

impl Chart {
    fn at<E: Ephemeris>(eph: &E, jd_ut: f64, lagna_deg: f64, who: &str) -> Result<Chart, String> {
        let mut sign = [0i32; 9];
        let mut deg = [0.0f64; 9];
        for p in 0..9usize {
            let lon = planet_lon_norm(eph, jd_ut, p as u8, who)?;
            let (idx, d) = sign_of_longitude(lon);
            sign[p] = idx as i32;
            deg[p] = d;
        }
        let (aidx, _) = sign_of_longitude(lagna_deg);
        Ok(Chart {
            sign,
            deg,
            asc_sign: aidx as i32,
        })
    }
}

/// `house._get_raasi_drishti`: rasi-drishti targets of a sign.
fn raasi_drishti(sign: i32) -> Vec<i32> {
    let s = norm12(sign);
    if is_movable(s) {
        [1, 4, 7, 10]
            .into_iter()
            .filter(|&fs| fs != s + 1 && fs != s - 1)
            .collect()
    } else if is_fixed_sign(s) {
        [0, 3, 6, 9]
            .into_iter()
            .filter(|&ms| ms != s + 1 && ms != s - 1)
            .collect()
    } else {
        [2, 5, 8, 11].into_iter().filter(|&d| d != s).collect()
    }
}

fn aspected_planets(chart: &Chart, raasi: i32) -> Vec<i32> {
    (0..9i32)
        .filter(|&p| raasi_drishti(chart.sign[p as usize]).contains(&raasi))
        .collect()
}

fn modality_rank(sign: i32) -> i32 {
    if is_dual(sign) {
        3
    } else if is_fixed_sign(sign) {
        2
    } else {
        1
    }
}

/// `house.stronger_rasi` Rules 1-5 (`None` propagates to Rule 6),
/// classically corrected Rule 2 (unique witnesses with their actual
/// occupied signs).
fn stronger_rasi_inner(chart: &Chart, r1: i32, r2: i32) -> Option<i32> {
    let c1 = chart.sign.iter().filter(|&&s| s == r1).count();
    let c2 = chart.sign.iter().filter(|&&s| s == r2).count();
    if c1 > c2 {
        return Some(r1);
    }
    if c2 > c1 {
        return Some(r2);
    }
    let co_count = |r: i32, lord: i32| -> i32 {
        let aspects = aspected_planets(chart, r);
        let witnesses = [MERCURY_ID as i32, JUPITER_ID as i32, lord];
        let mut n = 0i32;
        for (i, &w) in witnesses.iter().enumerate() {
            if witnesses[..i].contains(&w) {
                continue;
            }
            if chart.sign[w as usize] == r {
                n += 1;
            }
            if aspects.contains(&w) {
                n += 1;
            }
        }
        n
    };
    let lord1 = FIXED_OWNERS[r1 as usize];
    let lord2 = FIXED_OWNERS[r2 as usize];
    let n1 = co_count(r1, lord1);
    let n2 = co_count(r2, lord2);
    if n1 > n2 {
        return Some(r1);
    }
    if n2 > n1 {
        return Some(r2);
    }
    let ex_count = |r: i32| -> i32 {
        (0..9)
            .filter(|&p| chart.sign[p] == r && HOUSE_STRENGTHS[p][r as usize] == EXALTED)
            .count() as i32
    };
    let (e1, e2) = (ex_count(r1), ex_count(r2));
    if e1 > 0 && e2 == 0 {
        return Some(r1);
    }
    if e2 > 0 && e1 == 0 {
        return Some(r2);
    }
    let oddity =
        |r: i32, lord: i32| -> bool { is_odd_sign(r) != is_odd_sign(chart.sign[lord as usize]) };
    let (o1, o2) = (oddity(r1, lord1), oddity(r2, lord2));
    if o1 && !o2 {
        return Some(r1);
    }
    if o2 && !o1 {
        return Some(r2);
    }
    let (m1, m2) = (modality_rank(r1), modality_rank(r2));
    match m1.cmp(&m2) {
        std::cmp::Ordering::Greater => Some(r1),
        std::cmp::Ordering::Less => Some(r2),
        std::cmp::Ordering::Equal => None,
    }
}

/// `house.stronger_rasi_from_planet_positions` (Rule 6: higher
/// degree-in-sign of the two lords).
fn stronger_rasi_from(chart: &Chart, r1: i32, r2: i32) -> i32 {
    if let Some(s) = stronger_rasi_inner(chart, r1, r2) {
        return s;
    }
    let lord1 = house_owner_from(chart, r1, false);
    let lord2 = house_owner_from(chart, r2, false);
    if chart.deg[lord1 as usize] > chart.deg[lord2 as usize] {
        r1
    } else {
        r2
    }
}

/// `house._stronger_planet_new` Rules 1-4, classically corrected
/// Rule 2 (unique witnesses with actual dispositor sign) and Rule 3
/// (symmetric exaltation).
fn stronger_planet_new(chart: &Chart, p1: i32, p2: i32) -> Option<i32> {
    let h1 = chart.sign[p1 as usize];
    let h2 = chart.sign[p2 as usize];
    let lord_house: Option<i32> = if p1 == RAHU_ID as i32 || p1 == KETU_ID as i32 {
        Some(if p1 == RAHU_ID as i32 { 10 } else { 7 })
    } else if p2 == RAHU_ID as i32 || p2 == KETU_ID as i32 {
        Some(if p2 == RAHU_ID as i32 { 10 } else { 7 })
    } else {
        None
    };
    if let Some(lh) = lord_house {
        if h1 == lh && h2 != lh {
            return Some(p2);
        }
        if h2 == lh && h1 != lh {
            return Some(p1);
        }
    }
    let co = |h: i32| -> i32 {
        chart.sign.iter().filter(|&&s| s == h).count() as i32
            + if chart.asc_sign == h { 1 } else { 0 }
            - 1
    };
    let (c1, c2) = (co(h1), co(h2));
    if c1 > c2 {
        return Some(p1);
    }
    if c2 > c1 {
        return Some(p2);
    }
    let co2 = |h: i32| -> i32 {
        let disp = FIXED_OWNERS[h as usize];
        let aspects = aspected_planets(chart, h);
        let witnesses = [MERCURY_ID as i32, JUPITER_ID as i32, disp];
        let mut n = 0i32;
        for (i, &w) in witnesses.iter().enumerate() {
            if witnesses[..i].contains(&w) {
                continue;
            }
            if chart.sign[w as usize] == h {
                n += 1;
            }
            if aspects.contains(&w) {
                n += 1;
            }
        }
        n
    };
    let (n1, n2) = (co2(h1), co2(h2));
    if n1 > n2 {
        return Some(p1);
    }
    if n2 > n1 {
        return Some(p2);
    }
    if HOUSE_STRENGTHS[p1 as usize][h1 as usize] == EXALTED
        && HOUSE_STRENGTHS[p1 as usize][h1 as usize] > HOUSE_STRENGTHS[p2 as usize][h2 as usize]
    {
        return Some(p1);
    }
    if HOUSE_STRENGTHS[p2 as usize][h2 as usize] == EXALTED
        && HOUSE_STRENGTHS[p2 as usize][h2 as usize] > HOUSE_STRENGTHS[p1 as usize][h1 as usize]
    {
        return Some(p2);
    }
    let (m1, m2) = (modality_rank(h1), modality_rank(h2));
    match m1.cmp(&m2) {
        std::cmp::Ordering::Greater => Some(p1),
        std::cmp::Ordering::Less => Some(p2),
        std::cmp::Ordering::Equal => None,
    }
}

/// `house.stronger_planet_from_planet_positions`: with
/// `check_during_dhasa`, the Narayana-length tiebreak precedes the
/// degree tiebreak; final ties go to `p2`.
fn stronger_planet_from(chart: &Chart, p1: i32, p2: i32, check_during_dhasa: bool) -> i32 {
    if p1 == p2 {
        return p1;
    }
    if let Some(sp) = stronger_planet_new(chart, p1, p2) {
        return sp;
    }
    if check_during_dhasa {
        let d1 = narayana_duration_base(chart, chart.sign[p1 as usize]);
        let d2 = narayana_duration_base(chart, chart.sign[p2 as usize]);
        if d1 > d2 {
            return p1;
        }
        if d2 > d1 {
            return p2;
        }
    }
    if chart.deg[p1 as usize] > chart.deg[p2 as usize] {
        p1
    } else {
        p2
    }
}

/// `house.house_owner_from_planet_positions`: fixed Parashari lord,
/// except Scorpio = stronger(Mars, Ketu), Aquarius =
/// stronger(Saturn, Rahu). Forced-owner knobs are unset in the
/// oracle defaults and not modelled.
fn house_owner_from(chart: &Chart, sign: i32, check_during_dhasa: bool) -> i32 {
    match norm12(sign) {
        7 => stronger_planet_from(chart, MARS_ID as i32, KETU_ID as i32, check_during_dhasa),
        10 => stronger_planet_from(chart, SATURN_ID as i32, RAHU_ID as i32, check_during_dhasa),
        s => FIXED_OWNERS[s as usize],
    }
}

/// `narayana._dhasa_duration` without the varsha ×3 (can return 0:
/// count-2 with a debilitated lord — preserved).
fn narayana_duration_base(chart: &Chart, sign: i32) -> f64 {
    let sign = norm12(sign);
    let lord = house_owner_from(chart, sign, false);
    let lord_house = chart.sign[lord as usize];
    let mut period: i32 = if is_even_footed(sign) {
        count_rasis(lord_house, sign)
    } else {
        count_rasis(sign, lord_house)
    };
    period -= 1;
    if period <= 0 {
        period = 12;
    }
    let strength = HOUSE_STRENGTHS[lord as usize][lord_house as usize];
    if strength == EXALTED {
        period += 1;
    } else if strength == DEBILITATED {
        period -= 1;
    }
    period as f64
}

/// `narayana._narayana_antardhasa`: seed = stronger of (sign of the
/// MD lord) and (sign of the 7th lord); direction odd-forward with
/// the Saturn-in-seed / Ketu-in-parent exceptions.
fn narayana_antardhasa(chart: &Chart, parent: i32) -> Vec<i32> {
    let parent = norm12(parent);
    let lord = house_owner_from(chart, parent, true);
    let house_of_lord = chart.sign[lord as usize];
    let lord7 = house_owner_from(chart, norm12(parent + 6), true);
    let house_of_lord7 = chart.sign[lord7 as usize];
    let seed = stronger_rasi_from(chart, house_of_lord, house_of_lord7);
    let mut direction: i32 = if is_odd_sign(seed) { 1 } else { -1 };
    if chart.sign[SATURN_ID] == seed {
        direction = 1;
    }
    if chart.sign[KETU_ID] == parent {
        direction *= -1;
    }
    (0..12).map(|i| norm12(seed + direction * i)).collect()
}

/// `const.narayana_dhasa_normal_progression` (`const.py:587-599`).
const NARAYANA_NORMAL: [[i32; 12]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    [1, 8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6],
    [2, 10, 6, 5, 1, 9, 8, 4, 0, 11, 7, 3],
    [3, 2, 1, 0, 11, 10, 9, 8, 7, 6, 5, 4],
    [4, 9, 2, 7, 0, 5, 10, 3, 8, 1, 6, 11],
    [5, 9, 1, 2, 6, 10, 11, 3, 7, 8, 0, 4],
    [6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5],
    [7, 2, 9, 4, 11, 6, 1, 8, 3, 10, 5, 0],
    [8, 4, 0, 11, 7, 3, 2, 10, 6, 5, 1, 9],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 11, 10],
    [10, 3, 8, 1, 6, 11, 4, 9, 2, 7, 0, 5],
    [11, 3, 7, 8, 0, 4, 5, 9, 1, 2, 6, 10],
];
/// `const.narayana_dhasa_saturn_exception_progression` (`const.py:600-612`).
const NARAYANA_SATURN_EXC: [[i32; 12]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0],
    [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1],
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2],
    [4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3],
    [5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4],
    [6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5],
    [7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6],
    [8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7],
    [9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8],
    [10, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [11, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
];
/// `const.narayana_dhasa_ketu_exception_progression` (`const.py:613-625`).
const NARAYANA_KETU_EXC: [[i32; 12]; 12] = [
    [0, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1],
    [1, 6, 11, 4, 9, 2, 7, 0, 5, 10, 3, 8],
    [2, 6, 10, 11, 3, 7, 8, 0, 4, 5, 9, 1],
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2],
    [4, 11, 6, 1, 8, 3, 10, 5, 0, 7, 2, 9],
    [5, 1, 9, 8, 4, 0, 11, 7, 3, 2, 10, 6],
    [6, 5, 4, 3, 2, 1, 0, 11, 10, 9, 8, 7],
    [7, 0, 5, 10, 3, 8, 1, 6, 11, 4, 9, 2],
    [8, 0, 4, 5, 9, 1, 2, 6, 10, 11, 3, 7],
    [9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8],
    [10, 5, 0, 7, 2, 9, 4, 11, 6, 1, 8, 3],
    [11, 7, 3, 2, 10, 6, 5, 1, 9, 8, 4, 0],
];

fn narayana_progression(chart: &Chart, seed: i32) -> Vec<i32> {
    let seed = norm12(seed);
    let table = if chart.sign[KETU_ID] == seed {
        &NARAYANA_KETU_EXC[seed as usize]
    } else if chart.sign[SATURN_ID] == seed {
        &NARAYANA_SATURN_EXC[seed as usize]
    } else {
        &NARAYANA_NORMAL[seed as usize]
    };
    table.to_vec()
}

// ---------------------------------------------------------------------------
// Varsha Narayana (narayana.py::varsha_narayana_dhasa_bhukthi)
// ---------------------------------------------------------------------------

/// Varsha Narayana rows at `depth` (1..=6; 24 × 12^(depth-1) rows:
/// two 12-MD cycles with equal-twelfth children per level), mirroring
/// `varsha_narayana_dhasa_bhukthi(dob, tob, place,
/// years=years_completed+1, dhasa_level_index=depth)`. Lords are sign
/// codes. See the module docs for the varsha-unit duration mapping
/// and epoch-lagna sourcing.
fn varsha_narayana_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna: &LagnaInput,
    years_completed: i64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    // Service passes years_completed + 1 (inclusive counting);
    // checked_add keeps a directly-called engine panic-free.
    let years_engine = years_completed.checked_add(1).ok_or_else(|| {
        format!("varsha_narayana: years_completed {years_completed} overflows years+1")
    })?;
    let epoch_ut = next_solar_date_ut(eph, jd_ut, years_engine)?;
    // Annual chart at the epoch; its ascendant sign (via LagnaInput)
    // is the "natal_lagna" of _varsha_naryana_seed (rasi_chart at
    // jd_at_years, the same next_solar_date epoch).
    let chart = Chart::at(eph, epoch_ut, lagna.deg_at(eph, epoch_ut), "varsha_narayana")?;

    // _varsha_naryana_seed (factor 1): house owner of
    // (lagna_sign_at_epoch + years_engine - 1) in the annual chart,
    // then that owner's sign in the annual chart.
    let annual_house = norm12(chart.asc_sign + (years_engine - 1) as i32);
    let owner = house_owner_from(&chart, annual_house, true);
    let seed = chart.sign[owner as usize];

    let progression = narayana_progression(&chart, seed);
    // Cycle-1 durations with the varsha x3.
    let cycle1: Vec<f64> = progression
        .iter()
        .map(|&s| narayana_duration_base(&chart, s) * 3.0)
        .collect();
    let mut mds: Vec<(i32, f64)> = progression
        .iter()
        .copied()
        .zip(cycle1.iter().copied())
        .collect();
    // Cycle 2 (literal oracle): 12 - cycle1 (varsha-scaled), clamped.
    for (i, &s) in progression.iter().enumerate() {
        mds.push((s, (12.0 - cycle1[i]).max(0.0)));
    }

    let year_days_birth = resolved_year_days(eph, jd_ut)?;
    let dhasa_factor = year_days_birth / 360.0; // days per varsha unit
                                                // Python `prec = dhasa_level_index + 1` for emitted durations.
    let prec = depth as i32 + 1;

    let mut rows = Vec::with_capacity(24 * 12usize.pow(depth - 1));
    let mut cursor = epoch_ut;
    for &(md_sign, md_years) in &mds {
        if depth == 1 {
            // L1: round(md_years, prec=2) varsha units (`narayana.py:183`).
            rows.push(DashaRow {
                lords: vec![sign_code(md_sign)],
                start: jd_ut_to_local_tuple(cursor, tz_hours),
                duration_years: Some(py_round(md_years, prec) / 360.0),
            });
            cursor += md_years * dhasa_factor;
            continue;
        }
        // Depths >= 2: the L2 flat loop and the L3+ `_recurse` share the
        // same equal-twelfth split (`_children`) and antardhasa order per
        // parent sign (`narayana.py:145-174,186-204`), so one recursion
        // serves all depths; only the emitted-duration precision differs
        // (prec = depth + 1 throughout).
        let order = narayana_antardhasa(&chart, md_sign);
        let mut prefix = vec![sign_code(md_sign)];
        let end_cursor = vn_emit_children(
            &chart,
            &order,
            cursor,
            md_years,
            &mut prefix,
            2,
            depth,
            prec,
            dhasa_factor,
            tz_hours,
            &mut rows,
        );
        // Depth 2 sets the next MD start from the accumulated child
        // cursor (`dhasa_start_jd = jd_b`); depths >= 3 advance it by
        // `md_years * dhasa_factor` (`narayana.py:193-204`).
        cursor = if depth == 2 {
            end_cursor
        } else {
            cursor + md_years * dhasa_factor
        };
    }
    Ok(rows)
}

/// Recursive child emission for Varsha Narayana depths >= 2:
/// literal port of `_children` + `_recurse` (`narayana.py:145-174`).
/// Each level splits its parent into 12 equal parts (last child takes
/// the remainder), child rasis come from `narayana_antardhasa` of the
/// immediate parent sign, and emitted durations are
/// `round(child_years, depth+1)` varsha units (360 units = one
/// resolved year). Returns the cursor after the last child (used by
/// the depth-2 MD advance).
#[allow(clippy::too_many_arguments)]
fn vn_emit_children(
    chart: &Chart,
    order: &[i32],
    start_ut: f64,
    parent_years: f64,
    prefix: &mut Vec<String>,
    child_level: u32,
    depth: u32,
    prec: i32,
    dhasa_factor: f64,
    tz_hours: f64,
    out: &mut Vec<DashaRow>,
) -> f64 {
    let base = parent_years / 12.0;
    let mut cursor = start_ut;
    for (idx, &child_sign) in order.iter().enumerate() {
        let child_years = if idx < 11 {
            base
        } else {
            parent_years - base * 11.0
        };
        prefix.push(sign_code(child_sign));
        if child_level == depth {
            out.push(DashaRow {
                lords: prefix.clone(),
                start: jd_ut_to_local_tuple(cursor, tz_hours),
                duration_years: Some(py_round(child_years, prec) / 360.0),
            });
        } else {
            let child_order = narayana_antardhasa(chart, child_sign);
            vn_emit_children(
                chart,
                &child_order,
                cursor,
                child_years,
                prefix,
                child_level + 1,
                depth,
                prec,
                dhasa_factor,
                tz_hours,
                out,
            );
        }
        prefix.pop();
        cursor += child_years * dhasa_factor;
    }
    cursor
}

// ---------------------------------------------------------------------------
// Public dispatch
// ---------------------------------------------------------------------------

/// Annual dasha rows at depth 2 (the service `annual_dasha` depth),
/// dispatching on `system` after service-style normalisation
/// (lowercase, spaces/underscores/hyphens removed):
///
/// * `"mudda"` / `"varsha_vimsottari"` — same engine (`mudda.py`);
///   lords are planet names; `years_completed` passed straight in.
/// * `"patyayini"` (alias `"patyatini"`, the Horoscope-wrapper
///   spelling) — planets Sun..Saturn + `"L"` at the solar-return
///   epoch for `years_completed` completed years.
/// * `"varsha_narayana"` — sign-code lords; engine years =
///   `years_completed + 1` (inclusive counting).
///
/// `jd_ut` is the birth instant (UT JD, the trait's time argument);
/// `tz_hours` replaces Python's `Place.timezone` for emitted local
/// start tuples; `lagna_deg` is the natal ascendant longitude in
/// degrees (0..360, normalised). Unknown systems are `Err` —
/// never silently wrong data.
///
/// **Approximation:** the supplied natal lagna is reused as the
/// epoch-chart lagna at every solar-return epoch (Patyayini `L`
/// entry, Varsha Narayana seed house). Prefer
/// [`annual_dasha_rows_at_place`] when the birth place is known —
/// it computes the real epoch ascendant and matches the oracle at
/// all epochs. This signature is kept for callers that only hold a
/// precomputed lagna (exact at the birth-epoch cases).
pub fn annual_dasha_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    system: &str,
    years_completed: i64,
) -> Result<Vec<DashaRow>, String> {
    let lagna_deg = check_args(jd_ut, tz_hours, lagna_deg, "annual_dasha_rows")?;
    rows_dispatch(
        eph,
        jd_ut,
        tz_hours,
        system,
        years_completed,
        &LagnaInput::NatalDeg(lagna_deg),
        DEFAULT_ANNUAL_DEPTH,
    )
}

/// Place-aware variant of [`annual_dasha_rows`]: no `lagna_deg`
/// argument — the ascendant of every epoch chart is computed at the
/// solar-return epoch JD from the birth place
/// (`ascendant_deg_sidereal_lahiri_apparent(epoch_jd_ut, lat_deg, lon_deg)`,
/// north/east positive), mirroring Python's
/// `charts.divisional_chart(jd_years, place)` /
/// `charts.rasi_chart(jd_at_years, place)` lagna reads:
///
/// * **Patyayini:** the `L` entry's degree-in-sign is the epoch
///   ascendant's (epoch = `next_solar_date(birth, place, yc, 1, 1)`).
/// * **Varsha Narayana:** the seed house comes from the annual
///   chart's lagna sign at `jd_at_years =
///   next_solar_date(dob, place, years_completed+1)` (the same epoch
///   JD the rows start from).
/// * **Mudda / Varsha Vimshottari:** lagna-free; identical to
///   [`annual_dasha_rows`] for any lagna.
pub fn annual_dasha_rows_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    system: &str,
    years_completed: i64,
) -> Result<Vec<DashaRow>, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "annual_dasha_rows_at_place: non-finite jd_ut ({jd_ut}) or tz_hours ({tz_hours})"
        ));
    }
    let (lat_deg, lon_deg) = check_place(lat_deg, lon_deg, "annual_dasha_rows_at_place")?;
    rows_dispatch(
        eph,
        jd_ut,
        tz_hours,
        system,
        years_completed,
        &LagnaInput::Place { lat_deg, lon_deg },
        DEFAULT_ANNUAL_DEPTH,
    )
}

/// Service-equivalent row depth used by the signature-preserving entry
/// points (hosted `annual-dasha` exposes depth 2 periods).
pub const DEFAULT_ANNUAL_DEPTH: u32 = 2;

/// Accepted `years_completed` range, inclusive: 0..=1000. Direct
/// PyJHora modules and `service.annual_dasha` accept 0 (birth-year
/// rows; Patyayini epoch = previous solar return), while the hosted
/// `/chart/dasha` Pydantic model separately requires >= 1. The upper
/// bound keeps `years+1` (Varsha Narayana engine years) and
/// `vim_id+years` (Mudda seed index) far from any overflow and bounds
/// the epoch arithmetic to ~1000 solar returns.
pub const YEARS_COMPLETED_MIN: i64 = 0;
/// See [`YEARS_COMPLETED_MIN`].
pub const YEARS_COMPLETED_MAX: i64 = 1000;

/// Validate `years_completed` against [`YEARS_COMPLETED_MIN`]..=
/// [`YEARS_COMPLETED_MAX`]. Public so the API layer can mirror the
/// same contract (mapping the `Err` to HTTP 422). The error message
/// names `years_completed` and echoes the received value.
pub fn validate_years_completed(years_completed: i64) -> Result<(), String> {
    if !(YEARS_COMPLETED_MIN..=YEARS_COMPLETED_MAX).contains(&years_completed) {
        return Err(format!(
            "years_completed must be in {YEARS_COMPLETED_MIN}..={YEARS_COMPLETED_MAX} \
             (completed years since birth), got {years_completed}"
        ));
    }
    Ok(())
}

/// Natal-lagna annual rows at an explicit depth (1..=6), symmetric
/// with [`annual_dasha_rows_at_place_depth`]. `lagna_deg` is reused
/// as the epoch lagna (see [`annual_dasha_rows`]); prefer the
/// place-aware depth variant when the birth place is known.
pub fn annual_dasha_rows_depth<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    system: &str,
    years_completed: i64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    if !(1..=6).contains(&depth) {
        return Err(format!(
            "annual_dasha_rows_depth: depth must be 1..=6, got {depth}"
        ));
    }
    let lagna_deg = check_args(jd_ut, tz_hours, lagna_deg, "annual_dasha_rows_depth")?;
    rows_dispatch(
        eph,
        jd_ut,
        tz_hours,
        system,
        years_completed,
        &LagnaInput::NatalDeg(lagna_deg),
        depth,
    )
}

/// Place-aware annual rows at an explicit depth (1..=6; row count is
/// `n^depth` for the system's `n` lords per level), mirroring the
/// hosted `dhasa_level_index` parameter. All other entry points keep
/// their historical signature and use [`DEFAULT_ANNUAL_DEPTH`].
#[allow(clippy::too_many_arguments)]
pub fn annual_dasha_rows_at_place_depth<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    system: &str,
    years_completed: i64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    if !(1..=6).contains(&depth) {
        return Err(format!(
            "annual_dasha_rows_at_place_depth: depth must be 1..=6, got {depth}"
        ));
    }
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "annual_dasha_rows_at_place_depth: non-finite jd_ut ({jd_ut}) or tz_hours ({tz_hours})"
        ));
    }
    let (lat_deg, lon_deg) = check_place(lat_deg, lon_deg, "annual_dasha_rows_at_place_depth")?;
    rows_dispatch(
        eph,
        jd_ut,
        tz_hours,
        system,
        years_completed,
        &LagnaInput::Place { lat_deg, lon_deg },
        depth,
    )
}

fn rows_dispatch<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    years_completed: i64,
    lagna: &LagnaInput,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    validate_years_completed(years_completed)?;
    match norm_system(system).as_str() {
        "mudda" | "varshavimsottari" => mudda_rows(eph, jd_ut, tz_hours, years_completed, depth),
        "patyayini" | "patyatini" => {
            patyayini_rows(eph, jd_ut, tz_hours, lagna, years_completed, depth)
        }
        "varshanarayana" => {
            varsha_narayana_rows(eph, jd_ut, tz_hours, lagna, years_completed, depth)
        }
        _ => Err(format!(
            "unsupported annual dasha system: '{system}' (supported: mudda, patyayini, varsha_narayana, varsha_vimsottari)"
        )),
    }
}

/// Alias under the service function name's spelling.
pub fn annual_dasha<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    system: &str,
    years_completed: i64,
) -> Result<Vec<DashaRow>, String> {
    annual_dasha_rows(eph, jd_ut, tz_hours, lagna_deg, system, years_completed)
}

/// Place-aware alias of [`annual_dasha_rows_at_place`] under the
/// service function name's spelling.
pub fn annual_dasha_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    system: &str,
    years_completed: i64,
) -> Result<Vec<DashaRow>, String> {
    annual_dasha_rows_at_place(
        eph,
        jd_ut,
        tz_hours,
        lat_deg,
        lon_deg,
        system,
        years_completed,
    )
}

// ---------------------------------------------------------------------------
// Sudarsana Chakra (sudharsana_chakra.py, service defaults)
// ---------------------------------------------------------------------------

/// One Sudarsana row, mapping the engine row
/// `[[triple_L1, triple_L2], start_tuple, duration_years]` exactly:
///
/// * `triples[k]` is the `(lagna_sign, moon_sign, sun_sign)` sign-index
///   triple (0..11, Aries first) at level `k+1` — the engine's
///   three-chart (Lagna/Moon/Sun) progression state;
/// * `start` is the local `(Y, M, D, fractional_hour)` tuple;
/// * `duration_years` is the engine's `1/12^(depth-1)` (`1/12` at
///   the service depth 2, `1/144` at depth 3).
#[derive(Debug, Clone, PartialEq)]
pub struct SudarsanaRow {
    /// Sign-index triples per level, `[lagna, moon, sun]` each.
    pub triples: Vec<[u8; 3]>,
    /// Start as a local `(year, month, day, fractional_hour)` tuple.
    pub start: (i64, i64, i64, f64),
    /// Duration in years (`1/12^(depth-1)`; `1/12` at the service
    /// depth 2).
    pub duration_years: f64,
}

impl SudarsanaRow {
    /// Lossless flattening to a core [`DashaRow`]: lords are the six
    /// sign codes in level-major order
    /// `[L1_lagna, L1_moon, L1_sun, L2_lagna, L2_moon, L2_sun]`, so
    /// `jyotish_dashas::pivot_periods` can consume the rows.
    pub fn to_dasha_row(&self) -> DashaRow {
        DashaRow {
            lords: self
                .triples
                .iter()
                .flat_map(|t| t.iter().map(|&s| SIGN_CODES[s as usize].to_string()))
                .collect(),
            start: self.start,
            duration_years: Some(self.duration_years),
        }
    }
}

/// Sudarsana Chakra rows at the service defaults (depth 2,
/// `years_from_dob=1`, 9 cycles ⇒ 1296 rows), mirroring
/// `service.sudarsana_dasha` → `sudharsana_chakra.get_dhasa_bhukthi(jd_local,
/// place)` with the engine structure preserved as [`SudarsanaRow`]s
/// (the service returns the engine rows as-is; there is no pivot at
/// this layer). Triple rolls use
/// `_sudharsana_antardhasa_seeds(..., antardhasa_from_lord_of_dhasa_sign=False)`;
/// the anchor is the birth JD (solar-return fast path at year 1) and
/// the year basis is the tropical year. `lagna_deg` is the natal
/// ascendant longitude; Moon/Sun signs come from `eph` at `jd_ut`.
pub fn sudarsana_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
) -> Result<Vec<SudarsanaRow>, String> {
    sudarsana_rows_depth(eph, jd_ut, tz_hours, lagna_deg, DEFAULT_ANNUAL_DEPTH)
}

/// Sudarsana Chakra rows at an explicit depth (1..=6), mirroring
/// `sudharsana_chakra.get_dhasa_bhukthi(..., dhasa_level_index=depth)`
/// with the other service defaults (`years_from_dob=1`, 9 cycles,
/// tropical-year basis). Row count is `9 * 12^depth` (depth 2:
/// 1296; depth 3: 15552); depth 6 is ~26.9M rows, the engine's own
/// documented hazard — callers should stay at the service depth 2 or
/// the hosted API depth 3.
///
/// Every triple is a pure roll of the base `(lagna, moon, sun)` sign
/// triple, so row `flat` within a cycle carries the cumulative
/// roll sums of its base-12 digits (`_sudharsana_antardhasa_seeds`
/// with `antardhasa_from_lord_of_dhasa_sign=False`), and its start
/// is `anchor + (cycle * 12^depth + flat) * year/12^(depth-1)`.
pub fn sudarsana_rows_depth<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    depth: u32,
) -> Result<Vec<SudarsanaRow>, String> {
    if !(1..=6).contains(&depth) {
        return Err(format!(
            "sudarsana_rows_depth: depth must be 1..=6, got {depth}"
        ));
    }
    let lagna_deg = check_args(jd_ut, tz_hours, lagna_deg, "sudarsana_rows_depth")?;
    let lagna_sign = sign_of_longitude(lagna_deg).0 as u8;
    let moon_lon = planet_lon_norm(eph, jd_ut, MOON_ID, "sudarsana")?;
    let sun_lon = planet_lon_norm(eph, jd_ut, SUN_ID, "sudarsana")?;
    let base: [u8; 3] = [
        lagna_sign,
        sign_of_longitude(moon_lon).0 as u8,
        sign_of_longitude(sun_lon).0 as u8,
    ];

    // Anchor = next_solar_date(years=1) = birth JD (fast path).
    let anchor_ut = jd_ut;
    let divisor = 12f64.powi(depth as i32 - 1);
    let step_jd = TROPICAL_YEAR_DAYS / divisor;
    let duration_years = 1.0 / divisor;
    let per_cycle = 12usize.pow(depth);

    let mut rows = Vec::with_capacity(9 * per_cycle);
    for cycle in 0..9usize {
        for flat in 0..per_cycle {
            // Base-12 digits, most significant first (i1..i_depth).
            let mut digits = Vec::with_capacity(depth as usize);
            let mut rem = flat;
            for _ in 0..depth {
                digits.push(rem % 12);
                rem /= 12;
            }
            digits.reverse();
            let mut triples = Vec::with_capacity(depth as usize);
            let mut roll = 0i64;
            for &d in &digits {
                roll += d as i64;
                triples.push(roll_triple(base, roll));
            }
            let k = cycle * per_cycle + flat;
            rows.push(SudarsanaRow {
                triples,
                start: jd_ut_to_local_tuple(anchor_ut + k as f64 * step_jd, tz_hours),
                duration_years,
            });
        }
    }
    Ok(rows)
}

fn roll_triple(tri: [u8; 3], k: i64) -> [u8; 3] {
    let mut out = [0u8; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = (tri[i] as i64 + k).rem_euclid(12) as u8;
    }
    out
}

/// Alias under the engine's spelling.
pub fn sudharsana_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
) -> Result<Vec<SudarsanaRow>, String> {
    sudarsana_rows(eph, jd_ut, tz_hours, lagna_deg)
}

/// Place-aware Sudarsana: the natal lagna sign (the first component
/// of the base triple) is computed from the birth place at the birth
/// JD via `ascendant_deg_sidereal_lahiri_apparent`, then delegated to
/// [`sudarsana_rows`]. Convenience only — Sudarsana has no epoch
/// lagna (the engine reads the natal chart).
pub fn sudarsana_rows_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<Vec<SudarsanaRow>, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "sudarsana_rows_at_place: non-finite jd_ut ({jd_ut}) or tz_hours ({tz_hours})"
        ));
    }
    let (lat_deg, lon_deg) = check_place(lat_deg, lon_deg, "sudarsana_rows_at_place")?;
    let lagna_deg = ascendant_for_eph(eph, jd_ut, lat_deg, lon_deg);
    sudarsana_rows(eph, jd_ut, tz_hours, lagna_deg)
}

/// Place-aware Sudarsana at an explicit depth (1..=6): the natal
/// lagna is computed from the birth place at the birth JD (apparent
/// ascendant), then [`sudarsana_rows_depth`] runs at `depth`.
pub fn sudarsana_rows_at_place_depth<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    depth: u32,
) -> Result<Vec<SudarsanaRow>, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "sudarsana_rows_at_place_depth: non-finite jd_ut ({jd_ut}) or tz_hours ({tz_hours})"
        ));
    }
    let (lat_deg, lon_deg) = check_place(lat_deg, lon_deg, "sudarsana_rows_at_place_depth")?;
    let lagna_deg = ascendant_for_eph(eph, jd_ut, lat_deg, lon_deg);
    sudarsana_rows_depth(eph, jd_ut, tz_hours, lagna_deg, depth)
}

/// Alias under the engine's spelling.
pub fn sudharsana_rows_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<Vec<SudarsanaRow>, String> {
    sudarsana_rows_at_place(eph, jd_ut, tz_hours, lat_deg, lon_deg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_core::tuple_to_jd_local;

    /// Delhi birth longitudes (Lahiri, mean node) — the parity
    /// vectors' known-answer set (01/01/1990 12:34 +5:30):
    /// Moon 306.782481 (Shatabhisha), lagna 355.888558 (Pisces).
    const FIXED_LONS: [f64; 9] = [
        256.889783, // Sun
        306.782481, // Moon
        226.144113, // Mars
        272.007354, // Mercury
        71.452499,  // Jupiter
        282.526930, // Venus
        261.919973, // Saturn
        294.725163, // Rahu
        114.725163, // Ketu
    ];
    const LAGNA_DEG: f64 = 355.888558;
    const TZ: f64 = 5.5;
    /// Delhi birth place (parity vectors).
    const DELHI_LAT: f64 = 28.6139;
    const DELHI_LON: f64 = 77.209;

    fn birth_jd_ut() -> f64 {
        // 1990-01-01 12:34 local (+5:30) as a UT JD.
        tuple_to_jd_local((1990, 1, 1, 12.0 + 34.0 / 60.0)) - TZ / 24.0
    }

    /// Stub ephemeris: fixed longitudes except the Sun, which moves
    /// linearly from its Delhi-birth anchor at the mean sidereal
    /// rate, so Sun-crossing searches (resolved year length, solar
    /// returns) succeed with the sidereal-year value.
    struct Stub {
        anchor_jd: f64,
    }
    impl Ephemeris for Stub {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            if planet > 8 {
                return Err(format!("unknown planet id {planet}"));
            }
            if planet == SUN_ID {
                let lon = FIXED_LONS[0] + 360.0 * (jd_ut - self.anchor_jd) / SIDEREAL_YEAR_DAYS;
                return Ok(lon.rem_euclid(360.0));
            }
            Ok(FIXED_LONS[planet as usize])
        }
    }

    fn stub() -> Stub {
        Stub {
            anchor_jd: birth_jd_ut(),
        }
    }

    fn md_lords(rows: &[DashaRow], stride: usize, count: usize) -> Vec<String> {
        (0..count)
            .map(|i| rows[i * stride].lords[0].clone())
            .collect()
    }

    // Oracle cross-checks below were recorded from live runs of
    // `py -3.11 app.service.annual_dasha/sudarsana_dasha` for the
    // Delhi birth above (see module docs). Under this fixed-
    // longitude stub, systems that read the *annual* chart
    // (patyayini at yc!=1, varsha_narayana at yc!=0) cannot reproduce
    // the real-ephemeris oracle first-lords; those cases assert the
    // ported seed logic instead and say so.

    #[test]
    fn mudda_seed_lords_match_oracle_year_boundaries() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Seed by reading: Moon nak 23 (Shatabhisha) -> Vimshottari
        // lord Rahu(7); yc maps (7+yc)%9 through varsha list
        // [0,1,2,7,4,6,3,8,5]: yc0->idx7=Ketu, yc1->idx8=Venus,
        // yc33->idx4=Jupiter. Oracle: Ketu / Venus / Jupiter.
        for (yc, first) in [(1, "Venus"), (33, "Jupiter")] {
            let rows = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "mudda", yc).unwrap();
            assert_eq!(rows.len(), 81, "yc={yc}");
            assert!(rows.iter().all(|r| r.lords.len() == 2));
            assert_eq!(rows[0].lords[0], first, "yc={yc}");
            assert_eq!(
                rows[0].lords[1], first,
                "bhukti starts at maha lord, yc={yc}"
            );
        }
        // yc=0 (birth year) is engine-valid but the public API rejects
        // it (hosted API contract: years_completed >= 1), so the oracle
        // Ketu case is exercised through the private engine.
        // Full MD order at yc=0 (oracle): Ketu, Venus, Sun, Moon,
        // Mars, Rahu, Jupiter, Saturn, Mercury.
        let rows = mudda_rows(&eph, jd, TZ, 0, 2).unwrap();
        assert_eq!(
            md_lords(&rows, 9, 9),
            ["Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu", "Jupiter", "Saturn", "Mercury"]
        );
        // Seed start: birth - frac*21d. frac = (306.782481 -
        // 23*360/27)/(360/27) = 0.008686... -> 0.1824 d = 4.378 h;
        // oracle first start 1990-01-01T08:11 local.
        let (y, m, d, fh) = rows[0].start;
        assert_eq!((y, m, d), (1990, 1, 1));
        assert!((fh - 8.189).abs() < 0.05, "seed start hour {fh}");
    }

    #[test]
    fn varsha_vimsottari_is_same_engine_as_mudda() {
        let eph = stub();
        let jd = birth_jd_ut();
        for yc in [1, 33] {
            let a = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "mudda", yc).unwrap();
            let b = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "varsha_vimsottari", yc).unwrap();
            assert_eq!(a, b, "yc={yc}");
        }
        // Oracle yc=33 MD order: Jupiter, Saturn, Mercury, Ketu,
        // Venus, Sun, Moon, Mars, Rahu.
        let rows = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "varsha_vimsottari", 33).unwrap();
        assert_eq!(
            md_lords(&rows, 9, 9),
            ["Jupiter", "Saturn", "Mercury", "Ketu", "Venus", "Sun", "Moon", "Mars", "Rahu"]
        );
    }

    #[test]
    fn patyayini_first_lord_and_order_match_oracle_at_yc1() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Oracle yc=1 (epoch = birth JD, fast path): degrees-in-sign
        // Mercury 2.007, Moon 6.782, Jupiter 11.452, Venus 12.527,
        // Mars 16.144, Sun 16.890, Saturn 21.920, L 25.889.
        let rows = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "patyayini", 1).unwrap();
        assert_eq!(rows.len(), 64);
        assert_eq!(
            md_lords(&rows, 8, 8),
            ["Mercury", "Moon", "Jupiter", "Venus", "Mars", "Sun", "Saturn", "L"]
        );
        // Epoch is the birth JD exactly (next_solar_date fast path).
        let (y, m, d, fh) = rows[0].start;
        assert_eq!((y, m, d), (1990, 1, 1));
        assert!((fh - (12.0 + 34.0 / 60.0)).abs() < 1e-6, "epoch hour {fh}");
        // Weights telescope to the lagna degree-in-sign (L last):
        // w_Mercury = 2.007354/25.888558; first child = w^2 years.
        let w = 2.007354 / 25.888558;
        let first_dur = rows[0].duration_years.unwrap();
        assert!(
            (first_dur - w * w).abs() < 1e-9,
            "first dur {first_dur} vs {}",
            w * w
        );
        let total: f64 = rows.iter().map(|r| r.duration_years.unwrap()).sum();
        assert!(
            (total - 1.0).abs() < 1e-9,
            "compressed cycle sums to 1 yr, got {total}"
        );
    }

    #[test]
    fn patyayini_boundaries_run_under_stub() {
        let eph = stub();
        let jd = birth_jd_ut();
        // yc=0 epoch = previous solar return (~1989-01-01 local).
        // Public entry rejects yc=0 (API contract >=1), so the engine
        // is exercised privately. Under fixed stub longitudes the
        // annual chart equals the birth chart, so Mercury still leads
        // (the real-ephemeris oracle yc=0 leads with Jupiter — see
        // module docs).
        let rows0 = patyayini_rows(&eph, jd, TZ, &LagnaInput::NatalDeg(LAGNA_DEG), 0, 2).unwrap();
        assert_eq!(rows0.len(), 64);
        assert_eq!(rows0[0].lords[0], "Mercury");
        assert_eq!(rows0[0].start.0, 1989);
        // yc=33: engine years=33 -> frac 32 solar returns, epoch
        // 2022-01-01 local (oracle: 2022-01-01T17:38, Mercury first).
        let rows33 = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "patyayini", 33).unwrap();
        assert_eq!(rows33.len(), 64);
        assert_eq!(rows33[0].start.0, 2022);
        let total: f64 = rows33.iter().map(|r| r.duration_years.unwrap()).sum();
        assert!((total - 1.0).abs() < 1e-9);
    }

    #[test]
    fn varsha_narayana_first_lord_matches_oracle_at_yc0() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Oracle yc=0 (engine years=1, epoch=birth): annual house =
        // lagna Pi(11); owner Jupiter sits in Ge(2) -> seed Ge;
        // normal progression[2] = Ge Aq Li Vi Ta Cp Sg Le Ar Pi Sc Cn.
        // Public entry rejects yc=0 (API contract >=1); private engine.
        let rows =
            varsha_narayana_rows(&eph, jd, TZ, &LagnaInput::NatalDeg(LAGNA_DEG), 0, 2).unwrap();
        assert_eq!(rows.len(), 288);
        assert!(rows.iter().all(|r| r.lords.len() == 2));
        assert_eq!(
            md_lords(&rows, 12, 12),
            ["Ge", "Aq", "Li", "Vi", "Ta", "Cp", "Sg", "Le", "Ar", "Pi", "Sc", "Cn"]
        );
        // Epoch = birth JD exactly (years_engine=1 fast path).
        let (y, m, d, fh) = rows[0].start;
        assert_eq!((y, m, d), (1990, 1, 1));
        assert!((fh - (12.0 + 34.0 / 60.0)).abs() < 1e-6, "epoch hour {fh}");
        // First MD Ge: duration base 7 (count Ge->Cp = 8, minus 1,
        // Mercury neutral in Cp), varsha x3 = 21 units; first child
        // = 21/12 units = 1.75/360 years.
        let first_dur = rows[0].duration_years.unwrap();
        assert!(
            (first_dur - 1.75 / 360.0).abs() < 1e-12,
            "first dur {first_dur}"
        );
        // Cycle 2 repeats the same MD lords (pivot merges them).
        assert_eq!(rows[144].lords[0], "Ge");
    }

    #[test]
    fn varsha_narayana_boundaries_run_under_stub() {
        let eph = stub();
        let jd = birth_jd_ut();
        // yc=1 (engine years=2): annual house = (11 + 1) % 12 = Ar;
        // fixed owner Mars sits in Sc(7) -> seed Sc(7), normal
        // progression[7][0] = 7 = Sc. (Legacy natal-lagna variant;
        // the real-ephemeris oracle yc=1 starts Sg via the 1991
        // epoch lagna — see annual_dasha_rows_at_place tests.)
        let rows1 = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", 1).unwrap();
        assert_eq!(rows1.len(), 288);
        assert_eq!(rows1[0].lords[0], "Sc");
        assert_eq!(rows1[0].start.0, 1991);
        // yc=33 (engine years=34): epoch in 2023, full row set.
        let rows33 = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", 33).unwrap();
        assert_eq!(rows33.len(), 288);
        assert_eq!(rows33[0].start.0, 2023);
    }

    #[test]
    fn sudarsana_matches_oracle_structure() {
        let eph = stub();
        let jd = birth_jd_ut();
        let rows = sudarsana_rows(&eph, jd, TZ, LAGNA_DEG).unwrap();
        // Oracle: 1296 rows, first [[[11,10,8],[11,10,8]], birth, 1/12].
        assert_eq!(rows.len(), 1296);
        assert_eq!(rows[0].triples, vec![[11, 10, 8], [11, 10, 8]]);
        let (y, m, d, fh) = rows[0].start;
        assert_eq!((y, m, d), (1990, 1, 1));
        assert!((fh - (12.0 + 34.0 / 60.0)).abs() < 1e-6, "anchor hour {fh}");
        assert!((rows[0].duration_years - 1.0 / 12.0).abs() < 1e-15);
        // Second row rolls L2 by 1; row 12 rolls both by 1 (oracle).
        assert_eq!(rows[1].triples, vec![[11, 10, 8], [0, 11, 9]]);
        assert_eq!(rows[12].triples, vec![[0, 11, 9], [0, 11, 9]]);
        // Cycle 2 repeats the base triple; its start is anchor +
        // 144 * (365.242190/12) d = +12 tropical years (2002-01-01).
        assert_eq!(rows[144].triples, vec![[11, 10, 8], [11, 10, 8]]);
        assert_eq!(
            (rows[144].start.0, rows[144].start.1, rows[144].start.2),
            (2002, 1, 1)
        );
        // Last row (oracle): [[[10,9,7],[9,8,6]], 2097-12-01..., 1/12].
        assert_eq!(rows[1295].triples, vec![[10, 9, 7], [9, 8, 6]]);
        assert_eq!(rows[1295].start.0, 2097);
        // Flattening to DashaRow keeps lagna/moon/sun order per level.
        let flat = rows[0].to_dasha_row();
        assert_eq!(flat.lords, ["Pi", "Aq", "Sg", "Pi", "Aq", "Sg"]);
        assert_eq!(flat.start, rows[0].start);
    }

    #[test]
    fn system_name_normalisation_is_service_style() {
        let eph = stub();
        let jd = birth_jd_ut();
        let want = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", 1).unwrap();
        for alias in [
            "Varsha Narayana",
            "VARSHANARAYANA",
            "varsha-narayana",
            "Varsha_Narayana",
        ] {
            let got = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, alias, 1).unwrap();
            assert_eq!(got, want, "alias {alias}");
        }
        let mudda = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "Mudda", 1).unwrap();
        assert_eq!(mudda[0].lords[0], "Venus");
    }

    #[test]
    fn unknown_system_and_bad_args_error() {
        let eph = stub();
        let jd = birth_jd_ut();
        let err = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "kp_dasha", 1).unwrap_err();
        assert!(err.contains("kp_dasha"), "error names the system: {err}");
        assert!(annual_dasha_rows(&eph, f64::NAN, TZ, LAGNA_DEG, "mudda", 1).is_err());
        assert!(sudarsana_rows(&eph, jd, TZ, f64::INFINITY).is_err());
    }

    #[test]
    fn pivot_smoke_mudda_and_varsha_narayana() {
        let eph = stub();
        let jd = birth_jd_ut();
        let rows = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "mudda", 1).unwrap();
        let nodes = jyotish_dashas::pivot_periods(&rows, 2);
        assert_eq!(nodes.len(), 9);
        assert_eq!(nodes[0].lord, "Venus");
        assert_eq!(nodes[0].antardashas.len(), 9);

        let rows = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", 1).unwrap();
        let nodes = jyotish_dashas::pivot_periods(&rows, 2);
        // Service pivot merges cycle-2 duplicate lords -> 12 MD nodes.
        assert_eq!(nodes.len(), 12);
        assert_eq!(nodes[0].lord, "Sc");
    }

    // ------------------------------------------------------------------
    // Place-aware (epoch-lagna) variants
    // ------------------------------------------------------------------

    #[test]
    fn at_place_at_birth_epoch_equals_natal_with_helper_lagna() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Patyayini yc=1: epoch = birth JD, so the epoch lagna is the
        // natal ascendant at Delhi — at_place must equal the legacy
        // call fed the helper's longitude, and L stays last under
        // the stub (helper degree-in-sign ≈ oracle 25.889 > Saturn).
        let helper_lagna = ascendant_deg_sidereal_lahiri_apparent(jd, DELHI_LAT, DELHI_LON);
        assert!(
            (helper_lagna - LAGNA_DEG).abs() < 0.05,
            "helper birth lagna {helper_lagna} vs oracle {LAGNA_DEG}"
        );
        let placed =
            annual_dasha_rows_at_place(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "patyayini", 1).unwrap();
        let natal = annual_dasha_rows(&eph, jd, TZ, helper_lagna, "patyayini", 1).unwrap();
        assert_eq!(placed, natal);
        assert_eq!(
            md_lords(&placed, 8, 8),
            ["Mercury", "Moon", "Jupiter", "Venus", "Mars", "Sun", "Saturn", "L"]
        );
        // Varsha Narayana yc=0: engine years=1 -> epoch = birth JD.
        // Public entries reject yc=0 (API contract >=1), so compare the
        // private engine's place-mode vs natal-deg resolution directly.
        let placed_vn = varsha_narayana_rows(
            &eph,
            jd,
            TZ,
            &LagnaInput::Place {
                lat_deg: DELHI_LAT,
                lon_deg: DELHI_LON,
            },
            0,
            2,
        )
        .unwrap();
        let natal_vn =
            varsha_narayana_rows(&eph, jd, TZ, &LagnaInput::NatalDeg(helper_lagna), 0, 2).unwrap();
        assert_eq!(placed_vn, natal_vn);
        assert_eq!(placed_vn[0].lords[0], "Ge");
    }

    #[test]
    fn at_place_uses_epoch_lagna_not_natal_at_later_epochs() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Patyayini yc=33: engine years=33, epoch = solar return 32
        // tropical years after birth. at_place must equal the legacy
        // call fed the helper ascendant AT THAT EPOCH (recomputed
        // here via the same private epoch derivation), proving the
        // 'L' entry is sourced from the epoch, not the natal lagna.
        let epoch33 = next_solar_date_ut(&eph, jd, 33).unwrap();
        let epoch_lagna = ascendant_deg_sidereal_lahiri_apparent(epoch33, DELHI_LAT, DELHI_LON);
        let placed =
            annual_dasha_rows_at_place(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "patyayini", 33)
                .unwrap();
        let natal_at_epoch = annual_dasha_rows(&eph, jd, TZ, epoch_lagna, "patyayini", 33).unwrap();
        assert_eq!(placed, natal_at_epoch);
        // And it differs from the legacy natal-lagna result (the
        // epoch ascendant has moved far from the natal degree).
        let legacy = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "patyayini", 33).unwrap();
        assert_ne!(placed, legacy);
        // Varsha Narayana yc=1: engine years=2 -> epoch at 1 solar
        // return; seed house must use that epoch's lagna sign.
        let epoch_vn = next_solar_date_ut(&eph, jd, 2).unwrap();
        let vn_epoch_lagna = ascendant_deg_sidereal_lahiri_apparent(epoch_vn, DELHI_LAT, DELHI_LON);
        let placed_vn =
            annual_dasha_rows_at_place(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "varsha_narayana", 1)
                .unwrap();
        let natal_vn =
            annual_dasha_rows(&eph, jd, TZ, vn_epoch_lagna, "varsha_narayana", 1).unwrap();
        assert_eq!(placed_vn, natal_vn);
    }

    #[test]
    fn at_place_mudda_and_sudarsana_semantics() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Mudda is lagna-free: place-aware == legacy for any lagna.
        let placed =
            annual_dasha_rows_at_place(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "mudda", 1).unwrap();
        let natal = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "mudda", 1).unwrap();
        assert_eq!(placed, natal);
        // Sudarsana at_place computes the natal lagna sign from the
        // place (Delhi birth: Pisces 11, matching the oracle triple).
        let rows = sudarsana_rows_at_place(&eph, jd, TZ, DELHI_LAT, DELHI_LON).unwrap();
        assert_eq!(rows.len(), 1296);
        assert_eq!(rows[0].triples, vec![[11, 10, 8], [11, 10, 8]]);
        let helper_lagna = ascendant_deg_sidereal_lahiri_apparent(jd, DELHI_LAT, DELHI_LON);
        let expect = sudarsana_rows(&eph, jd, TZ, helper_lagna).unwrap();
        assert_eq!(rows, expect);
    }

    #[test]
    fn at_place_bad_place_errors() {
        let eph = stub();
        let jd = birth_jd_ut();
        assert!(annual_dasha_rows_at_place(&eph, jd, TZ, 90.0, DELHI_LON, "patyayini", 1).is_err());
        assert!(
            annual_dasha_rows_at_place(&eph, jd, TZ, f64::NAN, DELHI_LON, "patyayini", 1).is_err()
        );
        assert!(
            annual_dasha_rows_at_place(&eph, jd, TZ, DELHI_LAT, f64::INFINITY, "mudda", 1).is_err()
        );
        assert!(sudarsana_rows_at_place(&eph, jd, TZ, -90.0, DELHI_LON).is_err());
        // Unknown system still errors via the place-aware entry.
        assert!(annual_dasha_rows_at_place(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "nope", 1).is_err());
    }

    /// Real-ephemeris parity (opt-in): epoch-lagna sourcing must
    /// reproduce the oracle records in `parity/annual_vectors.json`
    /// — Delhi yc=33 Patyayini `L` 5th and Varsha Narayana seed Sg;
    /// Mumbai yc=10 Patyayini `L` 4th and VN seed Cn. Requires the
    /// PyJHora .se1 directory via env var, e.g.
    /// `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    /// Run with: `cargo test -p jyotish-annual -- --ignored --nocapture`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_epoch_lagna_matches_vectors() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        // Delhi-1990: 01/01/1990 12:34 +5:30, 28.6139/77.209.
        let delhi_jd = tuple_to_jd_local((1990, 1, 1, 12.0 + 34.0 / 60.0)) - TZ / 24.0;
        let pat =
            annual_dasha_rows_at_place(&eph, delhi_jd, TZ, DELHI_LAT, DELHI_LON, "patyayini", 33)
                .unwrap();
        let pat_mds = md_lords(&pat, 8, 8);
        eprintln!(
            "Delhi patyayini yc=33 MDs: {pat_mds:?} first start {:?}",
            pat[0].start
        );
        assert_eq!(
            pat_mds,
            ["Mercury", "Jupiter", "Sun", "Saturn", "L", "Mars", "Venus", "Moon"],
            "Delhi Patyayini yc=33 'L' must be 5th (annual_vectors.json)"
        );
        let vn = annual_dasha_rows_at_place(
            &eph,
            delhi_jd,
            TZ,
            DELHI_LAT,
            DELHI_LON,
            "varsha_narayana",
            33,
        )
        .unwrap();
        eprintln!(
            "Delhi VN yc=33 first MD {} start {:?}",
            vn[0].lords[0], vn[0].start
        );
        assert_eq!(vn[0].lords[0], "Sg", "Delhi VN yc=33 seed must be Sg");
        assert_eq!((vn[0].start.0, vn[0].start.1, vn[0].start.2), (2023, 1, 1));

        // Mumbai-2000: 29/02/2000 23:59 +5:30, 19.076/72.8777, yc=10.
        let mum_jd = tuple_to_jd_local((2000, 2, 29, 23.0 + 59.0 / 60.0)) - TZ / 24.0;
        let pat_m =
            annual_dasha_rows_at_place(&eph, mum_jd, TZ, 19.076, 72.8777, "patyayini", 10).unwrap();
        let pat_m_mds = md_lords(&pat_m, 8, 8);
        eprintln!("Mumbai patyayini yc=10 MDs: {pat_m_mds:?}");
        assert_eq!(
            pat_m_mds,
            ["Moon", "Sun", "Jupiter", "L", "Venus", "Mercury", "Saturn", "Mars"],
            "Mumbai Patyayini yc=10 'L' must be 4th (annual_vectors.json)"
        );
        let vn_m =
            annual_dasha_rows_at_place(&eph, mum_jd, TZ, 19.076, 72.8777, "varsha_narayana", 10)
                .unwrap();
        eprintln!("Mumbai VN yc=10 first MD {}", vn_m[0].lords[0]);
        assert_eq!(vn_m[0].lords[0], "Cn", "Mumbai VN yc=10 seed must be Cn");
    }

    // ------------------------------------------------------------------
    // years_completed validation (API contract: 1..=1000 -> 422)
    // ------------------------------------------------------------------

    #[test]
    fn years_completed_bounds_are_validated() {
        let eph = stub();
        let jd = birth_jd_ut();
        for bad in [-1i64, 1001, i64::MAX, i64::MIN] {
            let err = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "mudda", bad).unwrap_err();
            assert!(err.contains("years_completed"), "names parameter: {err}");
            assert!(err.contains(&bad.to_string()), "echoes value: {err}");
            assert!(annual_dasha_rows_at_place(
                &eph,
                jd,
                TZ,
                DELHI_LAT,
                DELHI_LON,
                "patyayini",
                bad
            )
            .is_err());
            assert!(
                annual_dasha_rows_depth(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", bad, 3)
                    .is_err()
            );
            assert!(annual_dasha_rows_at_place_depth(
                &eph,
                jd,
                TZ,
                DELHI_LAT,
                DELHI_LON,
                "varsha_vimsottari",
                bad,
                3
            )
            .is_err());
        }
        // Bounds accepted (inclusive; 0 is the birth-year case).
        for ok in [0i64, 1, 1000] {
            let rows = annual_dasha_rows(&eph, jd, TZ, LAGNA_DEG, "mudda", ok).unwrap();
            assert_eq!(rows.len(), 81, "years_completed={ok}");
        }
        // Private engines stay panic-free at hostile values (public
        // validation normally rejects these before any arithmetic).
        assert!(mudda_rows(&eph, jd, TZ, i64::MAX, 2).is_err());
        assert!(
            varsha_narayana_rows(&eph, jd, TZ, &LagnaInput::NatalDeg(LAGNA_DEG), i64::MAX, 2)
                .is_err()
        );
    }

    // ------------------------------------------------------------------
    // Depth 3 structure (stub) + real-ephemeris parity
    // ------------------------------------------------------------------

    #[test]
    fn depth_three_structure_under_stub() {
        let eph = stub();
        let jd = birth_jd_ut();
        // Mudda: 9^3 = 729 rows, 81 per MD, children start at parent.
        let rows =
            annual_dasha_rows_at_place_depth(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "mudda", 1, 3)
                .unwrap();
        assert_eq!(rows.len(), 729);
        assert!(rows.iter().all(|r| r.lords.len() == 3));
        assert_eq!(rows[0].lords, ["Venus", "Venus", "Venus"]);
        assert_eq!(rows[81].lords[0], "Sun");
        assert_eq!(
            annual_dasha_rows_at_place_depth(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "mudda", 1, 1)
                .unwrap()
                .len(),
            9
        );
        assert_eq!(
            annual_dasha_rows_at_place_depth(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "mudda", 1, 2)
                .unwrap()
                .len(),
            81
        );

        // Patyayini: 8^3 = 512 rows, 64 per MD (yc=1 epoch = birth).
        let rows =
            annual_dasha_rows_at_place_depth(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "patyayini", 1, 3)
                .unwrap();
        assert_eq!(rows.len(), 512);
        assert!(rows.iter().all(|r| r.lords.len() == 3));
        assert_eq!(rows[0].lords, ["Mercury", "Mercury", "Mercury"]);
        assert_eq!(rows[64].lords[0], "Moon");
        assert_eq!(
            annual_dasha_rows_at_place_depth(&eph, jd, TZ, DELHI_LAT, DELHI_LON, "patyayini", 1, 2)
                .unwrap()
                .len(),
            64
        );

        // Varsha Narayana: 24 * 12^2 = 3456 rows, 144 per MD. Use the
        // natal-lagna depth entry here for deterministic stub
        // expectations (the place-aware epoch lagna moves to Sg at the
        // 1991 solar return and is covered by the real-ephemeris test).
        let rows =
            annual_dasha_rows_depth(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", 1, 3).unwrap();
        assert_eq!(rows.len(), 3456);
        assert!(rows.iter().all(|r| r.lords.len() == 3));
        assert_eq!(rows[0].lords[0], "Sc");
        // progression[7] (natal-lagna stub seed Sc) second MD = Ge.
        assert_eq!(rows[144].lords[0], "Ge");
        assert_eq!(
            annual_dasha_rows_depth(&eph, jd, TZ, LAGNA_DEG, "varsha_narayana", 1, 2)
                .unwrap()
                .len(),
            288
        );

        // Sudarsana: 9 * 12^3 = 15552 rows; cumulative rolls; 1/144 yr.
        let rows = sudarsana_rows_depth(&eph, jd, TZ, LAGNA_DEG, 3).unwrap();
        assert_eq!(rows.len(), 15552);
        assert_eq!(rows[0].triples, vec![[11, 10, 8], [11, 10, 8], [11, 10, 8]]);
        assert_eq!(rows[1].triples, vec![[11, 10, 8], [11, 10, 8], [0, 11, 9]]);
        assert_eq!(rows[12].triples, vec![[11, 10, 8], [0, 11, 9], [0, 11, 9]]);
        assert_eq!(rows[144].triples, vec![[0, 11, 9], [0, 11, 9], [0, 11, 9]]);
        assert!((rows[0].duration_years - 1.0 / 144.0).abs() < 1e-15);
        assert_eq!(sudarsana_rows(&eph, jd, TZ, LAGNA_DEG).unwrap().len(), 1296);

        // Depth bounds.
        for bad in [0u32, 7] {
            assert!(annual_dasha_rows_at_place_depth(
                &eph, jd, TZ, DELHI_LAT, DELHI_LON, "mudda", 1, bad
            )
            .is_err());
            assert!(annual_dasha_rows_depth(&eph, jd, TZ, LAGNA_DEG, "mudda", 1, bad).is_err());
            assert!(sudarsana_rows_depth(&eph, jd, TZ, LAGNA_DEG, bad).is_err());
            assert!(
                sudarsana_rows_at_place_depth(&eph, jd, TZ, DELHI_LAT, DELHI_LON, bad).is_err()
            );
        }
    }

    /// Parse a vector start `"YYYY-MM-DDTHH:MM:SS"` as a local tuple.
    fn parse_iso_local(s: &str) -> (i64, i64, i64, f64) {
        let (date, time) = s.split_once('T').expect("ISO datetime");
        let mut d = date.split('-').map(|x| x.parse::<i64>().unwrap());
        let (y, mo, day) = (d.next().unwrap(), d.next().unwrap(), d.next().unwrap());
        let mut t = time.split(':').map(|x| x.parse::<f64>().unwrap());
        let (hh, mi, ss) = (t.next().unwrap(), t.next().unwrap(), t.next().unwrap());
        (y, mo, day, hh + mi / 60.0 + ss / 3600.0)
    }

    /// Real-ephemeris depth-3 parity (opt-in): every lord sequence must
    /// match `parity/annual_depth3_vectors.json`, with the documented
    /// classical Rule-2 corrections in
    /// `parity/annual_depth3_classical_corrections.json` applied to
    /// Varsha Narayana lord paths (docs/ACCURACY.md item 35); starts
    /// within one hour (actual max reported), row counts `n^3`, and
    /// durations spot-checked. Vectors were generated by calling the
    /// engine modules directly at `dhasa_level_index=3` because the
    /// service caps these systems at depth 2 (see module docs and the
    /// generator's `service_cap_note`).
    /// Run with `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_depth3_matches_vectors() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/annual_depth3_vectors.json");
        let raw = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let doc: serde_json::Value = serde_json::from_str(&raw).expect("parse depth-3 vectors");
        assert_eq!(doc["depth"].as_u64(), Some(3));
        let corr_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/annual_depth3_classical_corrections.json");
        let corr_raw = std::fs::read_to_string(&corr_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", corr_path.display()));
        let corr_doc: serde_json::Value =
            serde_json::from_str(&corr_raw).expect("parse classical corrections");
        let corrections = corr_doc["corrections"].as_object().expect("corrections");
        let expected_correction_rows = corr_doc["total_rows"].as_u64().unwrap() as usize;
        let mut applied_correction_rows = 0usize;

        let mut report: Vec<String> = Vec::new();
        for sample in doc["samples"].as_array().expect("samples") {
            let label = sample["label"].as_str().unwrap();
            let birth = &sample["birth"];
            let date = birth["date"].as_str().unwrap();
            let mut dp = date.split('/');
            let (dd, mo, yy) = (
                dp.next().unwrap().parse::<i64>().unwrap(),
                dp.next().unwrap().parse::<i64>().unwrap(),
                dp.next().unwrap().parse::<i64>().unwrap(),
            );
            let time = birth["time"].as_str().unwrap();
            let mut tp = time.split(':');
            let (hh, mi, ss) = (
                tp.next().unwrap().parse::<f64>().unwrap(),
                tp.next().unwrap().parse::<f64>().unwrap(),
                tp.next().unwrap().parse::<f64>().unwrap(),
            );
            let tz = birth["timezone_offset_hours"].as_f64().unwrap();
            let lat = birth["lat"].as_f64().unwrap();
            let lon = birth["lon"].as_f64().unwrap();
            let yc = sample["years_completed"].as_i64().unwrap();
            let jd = tuple_to_jd_local((yy, mo, dd, hh + mi / 60.0 + ss / 3600.0)) - tz / 24.0;

            for (system, count) in [
                ("mudda", 729usize),
                ("patyayini", 512),
                ("varsha_narayana", 3456),
                ("varsha_vimsottari", 729),
            ] {
                let entry = &sample["systems"][system];
                let expected = entry["rows"].as_array().expect("rows");
                assert_eq!(expected.len(), count, "{label}/{system} vector count");
                let rows = annual_dasha_rows_at_place_depth(&eph, jd, tz, lat, lon, system, yc, 3)
                    .unwrap();
                assert_eq!(rows.len(), count, "{label}/{system} row count");
                let year_days = entry["engine_year_duration_days"].as_f64();
                let block_corrections = corrections
                    .get(label)
                    .and_then(|v| v.get(system))
                    .and_then(|v| v.as_object());
                let mut max_start_secs = 0.0f64;
                for (i, (row, exp)) in rows.iter().zip(expected).enumerate() {
                    let corrected = block_corrections
                        .and_then(|m| m.get(&(i / 12).to_string()))
                        .map(|block| {
                            let entries = block.as_array().expect("correction block rows");
                            assert_eq!(entries.len(), 12, "{label}/{system} correction block {i}");
                            entries[i % 12]
                                .as_str()
                                .expect("correction row string")
                                .split(',')
                                .map(str::to_string)
                                .collect::<Vec<_>>()
                        });
                    let exp_lords: Vec<String> = if let Some(lords) = corrected {
                        applied_correction_rows += 1;
                        lords
                    } else {
                        exp["lords_path"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|v| v.as_str().unwrap().to_string())
                            .collect()
                    };
                    assert_eq!(row.lords, exp_lords, "{label}/{system} row {i} lords");
                    let exp_start = parse_iso_local(exp["start"].as_str().unwrap());
                    let diff = (tuple_to_jd_local(row.start) - tuple_to_jd_local(exp_start)).abs()
                        * 86_400.0;
                    max_start_secs = max_start_secs.max(diff);
                }
                assert!(
                    max_start_secs <= 3600.0,
                    "{label}/{system} max start diff {max_start_secs:.1}s > 1h"
                );
                // Duration spot checks (first + last row). JSON durations
                // are rounded to 6dp; Mudda/VV are days, VN varsha units.
                for idx in [0usize, count - 1] {
                    let exp_dur = expected[idx]["duration_raw_engine"].as_f64().unwrap();
                    let rust = rows[idx].duration_years.unwrap();
                    let got = match system {
                        "mudda" | "varsha_vimsottari" => rust * year_days.unwrap(),
                        "varsha_narayana" => rust * 360.0,
                        _ => rust,
                    };
                    assert!(
                        (got - exp_dur).abs() < 1e-6,
                        "{label}/{system} row {idx} duration {got} vs {exp_dur}"
                    );
                }
                report.push(format!(
                    "{label}/{system}: n={} max_start_diff={max_start_secs:.3}s",
                    rows.len()
                ));
            }

            // Sudarsana depth 3: 9 * 12^3 rows, triples exact.
            let sud = &sample["sudarsana"];
            let expected = sud["rows"].as_array().expect("sudarsana rows");
            assert_eq!(expected.len(), 15552, "{label}/sudarsana vector count");
            let rows = sudarsana_rows_at_place_depth(&eph, jd, tz, lat, lon, 3).unwrap();
            assert_eq!(rows.len(), 15552, "{label}/sudarsana row count");
            let mut max_start_secs = 0.0f64;
            for (i, (row, exp)) in rows.iter().zip(expected).enumerate() {
                let exp_triples: Vec<[u8; 3]> = exp["triples"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|t| {
                        let a = t.as_array().unwrap();
                        [
                            a[0].as_u64().unwrap() as u8,
                            a[1].as_u64().unwrap() as u8,
                            a[2].as_u64().unwrap() as u8,
                        ]
                    })
                    .collect();
                assert_eq!(
                    row.triples, exp_triples,
                    "{label}/sudarsana row {i} triples"
                );
                let exp_start = parse_iso_local(exp["start"].as_str().unwrap());
                let diff =
                    (tuple_to_jd_local(row.start) - tuple_to_jd_local(exp_start)).abs() * 86_400.0;
                max_start_secs = max_start_secs.max(diff);
                let exp_dur = exp["duration_raw_engine"].as_f64().unwrap();
                assert!(
                    (row.duration_years - exp_dur).abs() < 1e-6,
                    "{label}/sudarsana row {i} duration"
                );
            }
            assert!(
                max_start_secs <= 3600.0,
                "{label}/sudarsana max start diff {max_start_secs:.1}s > 1h"
            );
            report.push(format!(
                "{label}/sudarsana: n={} max_start_diff={max_start_secs:.3}s",
                rows.len()
            ));
        }
        assert_eq!(
            applied_correction_rows, expected_correction_rows,
            "classical correction rows applied"
        );
        for line in report {
            eprintln!("{line}");
        }
    }
    struct FixedSun {
        lon: f64,
    }
    impl Ephemeris for FixedSun {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                0 => Ok(self.lon),
                p if p <= 8 => Ok(FIXED_LONS[p as usize]),
                _ => Err(format!("unknown planet id {planet}")),
            }
        }
    }

    struct FailingSun;
    impl Ephemeris for FailingSun {
        fn planet_longitude(&self, _jd_ut: f64, _planet: u8) -> Result<f64, String> {
            Err("backend down".to_string())
        }
    }

    #[test]
    fn fixed_sun_falls_back_to_guess_and_backend_errors_propagate() {
        let jd = birth_jd_ut();
        for lon in [0.0, 123.45] {
            let eph = FixedSun { lon };
            // Integer completed years always target the same normalized
            // longitude; the fixed-Sun stub must return the documented
            // guess (not guess-10 from delta0==0 at the search seed).
            for years in [2i64, 3, 33] {
                let got = next_solar_date_ut(&eph, jd, years).unwrap();
                let expected = jd + TROPICAL_YEAR_DAYS * (years as f64 - 1.0);
                assert!((got - expected).abs() < 1e-9, "lon={lon} years={years}: {got} vs {expected}");
            }
            let yd = resolved_year_days(&eph, jd).unwrap();
            assert_eq!(yd, SIDEREAL_YEAR_DAYS);
        }
        // Backend errors must not be swallowed as fabricated successes.
        assert!(next_solar_date_ut(&FailingSun, jd, 2).unwrap_err().contains("backend down"));
        assert!(resolved_year_days(&FailingSun, jd).unwrap_err().contains("backend down"));
    }
}
