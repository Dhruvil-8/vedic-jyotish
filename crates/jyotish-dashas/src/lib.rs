// SPDX-License-Identifier: AGPL-3.0-or-later
//! Vimshottari dasha: mahadasha / antardasha / pratyantardasha (and deeper,
//! to depth 6) rows plus the service-style pivoted nesting.
//!
//! Parity port of PyJHora `jhora/horoscope/dhasa/graha/vimsottari.py`
//! (`get_dhasa_bhukthi`, `vimsottari_dasha_start_date`,
//! `vimsottari_mahadasa`, `_vimsottari_bhukti`, `_vimsottari_antara`), the
//! constants in `jhora/const.py` (`vimsottari_adhipati_list`,
//! `vimsottari_dict`, `human_life_span_for_vimsottari_dhasa`,
//! `sidereal_year`, `savana_year`) and the row/pivot semantics of
//! `app/service.py` (`vimshottari_dasha`, `_pivot_periods`), rewired onto
//! the [`jyotish_ephem::Ephemeris`] trait: the Moon is planet 1 and the
//! trait returns sidereal longitudes. Seed nakshatra/pada comes from
//! `jyotish_core::nakshatra_pada`.
//!
//! # Python function/constant mapping
//!
//! | Python | Rust |
//! |---|---|
//! | `vimsottari.one_star = 360/27` | [`ONE_STAR_DEG`] |
//! | `const.sidereal_year = 365.256364` | [`SIDEREAL_YEAR_DAYS`] |
//! | `const.savana_year = 360` | [`SAVANA_YEAR_DAYS`] (documented, unused) |
//! | `const.vimsottari_adhipati_list = [8,5,0,1,2,7,4,6,3]` | [`VIMSOTTARI_ADHIPATI_IDS`] |
//! | `const.vimsottari_dict` (years by planet id) | [`VIMSOTTARI_YEARS_BY_PLANET_ID`] |
//! | `const.human_life_span_for_vimsottari_dhasa = 120` | [`HUMAN_LIFE_SPAN_YEARS`] |
//! | `vimsottari_adhipati(nak, seed_star=3)` | seed lord in [`vimshottari_rows`] |
//! | `vimsottari_dasha_start_date` (seed + elapsed fraction) | internal seed step |
//! | `drik._get_dhasa_start_jd` true-sidereal fallthrough (`drik.py:5028`) | `dasa_start_jd_ut` |
//! | `drik._get_dhasa_end_jd` true-sidereal fallthrough (`drik.py:5186`) | `dasa_end_jd_ut` |
//! | `swe.solcross_ut(target_lon, seed_jd, flags)` | [`sun_crossing_jd`] |
//! | `drik.dhasa_year_duration` -> `true_sidereal_year` (`drik.py:4917,4592`) | `true_sidereal_year_days` |
//! | `const.average_gregorian_year = 365.2425` (`const.py:279`) | [`AVERAGE_GREGORIAN_YEAR_DAYS`] (seed placement only) |
//! | `vimsottari_mahadasa` (9 successive MD starts) | internal MD list |
//! | `_vimsottari_bhukti` / `_vimsottari_antara` / `_children_planetary` | depth 2 / 3 / 4-6 emission paths in [`vimshottari_rows`] |
//! | `get_dhasa_bhukthi(jd_local, place, ..., dhasa_level_index, use_tribhagi_variation)` | [`vimshottari_rows`] / [`get_dhasa_bhukthi`] |
//! | `utils.panchanga_date_diff` (balance) | `VimshottariBalance::balance_ymd` |
//! | `service._pivot_periods(rows, depth)` | [`pivot_periods`] |
//!
//! Python planet ids are 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu, identical to
//! the `Ephemeris` trait convention and to `service.PLANETS`
//! (`["Sun","Moon","Mars","Mercury","Jupiter","Venus","Saturn","Rahu","Ketu"]`).
//! Python rows carry lords as those integer ids; Rust rows carry the name
//! strings directly (the normalised form `service.vimshottari_dasha`
//! produces after mapping ids through `PLANETS`).
//!
//! # Year length: TRUE sidereal Sun-arc tracking (oracle default)
//!
//! PyJHora's default (`const.dhasa_year_duration_default =
//! DHASA_YEAR_DURATION.JHORA_DEFAULT`, `const.py:1696-1706`, an
//! `IntEnum` alias of `TRUE_SIDEREAL_YEAR`) routes every period boundary
//! through the fallthrough branches of `drik._get_dhasa_start_jd`
//! (`drik.py:5028-5102`) and `drik._get_dhasa_end_jd` (`drik.py:5186-5260`),
//! which locate boundaries with `swe.solcross_ut` — the exact JD at which
//! the true sidereal Sun reaches a target longitude. This crate mirrors
//! those branches literally, with [`sun_crossing_jd`] as the trait-based
//! `solcross_ut` (the trait has no solcross; tests' linear-Sun stub makes
//! it coincide with mean-year arithmetic, the real Swiss backend
//! reproduces the oracle's seasonal Sun-speed variation):
//!
//! * Period end (`_get_dhasa_end_jd`, `drik.py:5218-5260`): query the Sun
//!   at the period start (UT), target `(start_lon + (years mod 1)·360)`
//!   — the fractional-year arc, whole years being whole revolutions to
//!   the same longitude — place a search seed at
//!   `start + years·365.2425 − min(30, years·365.2425/4)` days (or
//!   `start + years·365.2425 − 0.001` for sub-day periods,
//!   `drik.py:5242-5249`; 365.2425 is `const.average_gregorian_year`,
//!   used *only* to place the seed safely before the crossing), then
//!   take the first forward Sun crossing of the target at/after the seed
//!   (`swe.solcross_ut(target, seed, flag)`, `drik.py:5252-5256`).
//! * Seed start (`_get_dhasa_start_jd`, `drik.py:5060-5102`; the
//!   `DASHA_SESHAM_METHOD.STANDARD` default at `const.py:2015-2019`
//!   leaves `fraction_elapsed` unchanged): split elapsed years into
//!   whole + fractional; step backward one year at a time from birth
//!   with seeds `anchor − 365.2425 − 1` and forward crossings of the
//!   birth Sun longitude (`drik.py:5077-5080`); then seed at
//!   `anchor − (fraction·365.2425 + 15)` for target
//!   `birth_lon − fraction·360` (`drik.py:5086-5097`).
//! * Emitted durations: `get_dhasa_bhukthi` (`vimsottari.py:235-240`)
//!   resolves `year_duration = drik.dhasa_year_duration(...)` which for
//!   the default returns one *true* sidereal year bracketing birth
//!   (`drik.py:4917-4925` -> `true_sidereal_year`, `drik.py:4592-4599`:
//!   next minus previous sidereal Aries entry around birth; ~365.2585 d
//!   for Ujjain). Depth 1 emits `md_years = (md_end−md_start)/year_duration`
//!   (`vimsottari.py:324`), depths 2-3 emit
//!   `(child_end−child_start)/year_duration` via
//!   `_emit_children_from_starts` (`vimsottari.py:305-309`), but depths
//!   4-6 emit the *nominal* product `parent_years·(lord_years/H)`
//!   chained from `md_years` (`_children_planetary`/
//!   `_recurse_to_depth`, `vimsottari.py:287-300,363-376`) — verified
//!   numerically against the oracle (e.g. tribhagi depth-1 Jupiter
//!   5.326169 = days/365.258524…, not the nominal 5.333333, the deficit
//!   being the seasonal Sun-speed effect on the fractional arc).
//! * [`SIDEREAL_YEAR_DAYS`] (365.256364) is *not* used for period
//!   boundaries; it survives only where Python still uses
//!   `const.sidereal_year`: the `panchanga_date_diff` balance divmod
//!   and this crate's documented pivot-duration denominator.
//!   [`SAVANA_YEAR_DAYS`] (= 360, the `_savana` drik branches) is
//!   exported for reference but is not the default path.
//!
//! # Profile `dasha_year` modes
//!
//! [`DashaYearMode`] exposes the PyJHora year-length choices this crate
//! can reproduce from the `Ephemeris` trait. Old entry points delegate
//! with [`DashaYearMode::Sidereal`], so their output is bit-identical to
//! the pre-mode implementation.
//!
//! * [`DashaYearMode::Sidereal`] is the Python default
//!   `TRUE_SIDEREAL_YEAR` path described above. The hosted profile
//!   spelling `Sidereal365.256363004` maps to it, because
//!   `app/service.py:91,110` only echoes `dasha_year` and never changes
//!   `const.dhasa_year_duration_default`; applying the default profile
//!   must therefore not change the current true-sidereal output.
//! * [`DashaYearMode::Savana360`] mirrors the `SAVANA_YEAR` early
//!   returns: seed start `jd - fraction*years*360` and end
//!   `start + years*360` (`drik.py:4946-4950,5046-5056,
//!   5104-5114,5204-5209`). Emitted durations divide by the mode year
//!   (`vimsottari.py:235-240,308,324`); Python's
//!   `dhasa_year_duration(SAVANA_YEAR)` is sunrise(jd+360) minus
//!   sunrise(jd) (359.998796 at Ujjain-1990), not exactly 360. The
//!   `Ephemeris` trait has no sunrise query, so Rust uses
//!   `const.savana_year = 360`; starts are exact and duration fields
//!   differ by ~6.7e-5 years on the Ujjain oracle sample.
//! * [`DashaYearMode::Tropical`] mirrors `MEAN_TROPICAL_YEAR`
//!   (`const.tropical_year = 365.242190`, `drik.py:4923,5047-5050,
//!   5198-5199`), and [`DashaYearMode::MeanSidereal`] /
//!   [`DashaYearMode::Lunar`] mirror the mean-sidereal / mean-lunar
//!   early returns (`drik.py:4922,4930-4931,5043-5054,5195-5202`).
//! * `TRUE_TROPICAL_YEAR`, `TRUE_LUNAR_YEAR` and `GREGORIAN_YEAR` are
//!   not exposed: the trait has no tropical/ayanamsa flagging, the
//!   true-lunar tithi search is outside this crate's surface, and
//!   Python's `GREGORIAN_YEAR` boundaries fall through the sidereal
//!   solcross path while only the duration resolver returns 365.2425.
//!
//! The hosted service profile also covers rasi dashas
//! (`jyotish-rasi-dashas`) and annual dashas (`jyotish-annual`); Python
//! applies the same mode in those families (`drik.dhasa_year_duration`
//! in every `raasi/*.py` entry point and in `annual/mudda.py:157`,
//! `annual/patyayini.py:54,288,414`). Those crates are outside this
//! package, so they still need the enum threaded through separately.
//!
//! # First mahadasha start and balance (oracle semantics)
//!
//! `vimsottari_dasha_start_date` back-calculates the seed mahadasha start
//! *before* birth: `start = jd - fraction_elapsed * period`. The first
//! emitted row therefore starts before birth and carries the *full*
//! mahadasha duration (`md_years = (md_end - md_start) / year_duration`
//! in `get_dhasa_bhukthi`), not the remaining balance — verified against
//! `parity/vimshottari_vectors.json` (Ujjain first MD starts 1989-11-06,
//! before the 1990-01-01 birth) and by running the oracle directly. The
//! remaining balance is reported separately in [`VimshottariBalance`]
//! (`balance_years = period * (1 - fraction_elapsed)`,
//! `balance_date` = moment the balance runs out = second mahadasha
//! start). An earlier porting-brief test bullet expecting the first row
//! to start exactly at the birth tuple `(1990,1,1,12.566667)` does not
//! match the oracle; that tuple is the *birth* tuple, exposed here as
//! `VimshottariBalance::birth`. (Truncating the first period at birth is
//! a display choice some front-ends make; it is not what
//! `get_dhasa_bhukthi` returns.)
//!
//! # Balance return shape
//!
//! Python `get_dhasa_bhukthi` returns `(vim_bal, rows)` where
//! `vim_bal = utils.panchanga_date_diff(birth_date, second_md_start_date)`
//! is an `(int years, int months, int days)` triple computed from the
//! *calendar dates only* (times discarded) with
//! `const.sidereal_year` division (`utils.py:813`). [`VimshottariBalance`]
//! preserves that exactly as `balance_ymd`, and additionally exposes the
//! prescribed `(lord, balance_date, balance_years)` approximation:
//! `lord` = seed lord, `balance_date` = balance-end tuple (= start of
//! the next mahadasha), `balance_years` = exact fractional remaining
//! years. Extra fields (`birth`, `seed_start`, `nakshatra_idx_0based`,
//! `fraction_elapsed`) disambiguate the tuple fields' meanings.
//!
//! # Tribhagi variation
//!
//! Mirrors `get_dhasa_bhukthi(use_tribhagi_variation=True)` exactly:
//! `factor = 1/3`, human span `H = 120 * factor = 40`, every lord's years
//! replaced by `round(years * factor, 6)`, and `_dhasa_cycles = 3` — the
//! outer emission loop then repeats the *same* nine scaled mahadasha
//! rows three times (verified against the oracle: depth-1 tribhagi
//! returns 27 rows, the 9-row cycle duplicated verbatim; emitted
//! durations sum to ~40 years per cycle — 119.9993 over all three
//! duplicated cycles for Ujjain, the small deficit being the true-Sun
//! arc effect on the resolved-year ratios). This
//! duplication is an oracle quirk preserved for parity; consumers
//! wanting one clean tribhagi cycle should take the first 9 rows (or
//! first 81 at depth 2). [`pivot_periods`] groups the duplicates by lord
//! as Python's `_pivot_periods` does (dict keyed by lord), so pivoted
//! tribhagi nodes span a single cycle.
//!
//! # JD <-> (Y, M, D, fractional_hour) conversion
//!
//! Python passes a *local* JD into `get_dhasa_bhukthi`
//! (`jd_local = swe.julday(local date/time components)`, i.e.
//! `jd_ut + tz/24` numerically) and emits rows via
//! `utils.jd_to_gregorian(start_jd_local)` = `swe.revjul(jd, GREG_CAL)`.
//! This crate takes `jd_ut` (the trait's time argument) plus an explicit
//! `tz_hours: f64` in place of a Place object, keeps all boundary JDs in
//! UT space (Python's local↔UT conversions inside the drik helpers cancel
//! under constant tz), and converts emitted starts via
//! `jd_local = jd_ut + tz_hours/24` with a revjul-equivalent proleptic
//! Gregorian conversion ([`jd_local_to_tuple`] / [`tuple_to_jd_local`]).
//! This equals `utils.jd_to_local(jd_ut, place)` except that
//! `jd_to_local` (`utils.py:742`) keeps the UT calendar date and merely
//! adds `tz` to the fractional hour (it can return hour >= 24 or < 0
//! without rolling the date), whereas `revjul(local_jd)` — what the
//! dasha rows actually use — rolls the date correctly. For modern dates
//! the proleptic Gregorian conversion matches `revjul(..., GREG_CAL)`;
//! the pre-1582 Julian/Gregorian switch of Swiss Ephemeris is not
//! modelled.
//!
//! # Depth
//!
//! `depth` follows `const.MAHA_DHASA_DEPTH`: 1 = mahadasha only,
//! 2 = + antardasha, 3 = + pratyantardasha, 4 = + sookshma, 5 = + prana,
//! 6 = + deha. Rows are flat, exactly at the requested depth
//! (`lords.len() == depth`), in Python emission order: for each
//! mahadasha (in adhipati order starting at the seed lord), its
//! antardasha sub-periods in forward adhipati order starting at the
//! mahadasha lord (`antardhasa_option = 1`, the Python default), and so
//! on recursively. `antardhasa_option` 1..=6 is honored at every level:
//! depths 2-3 use Python's `_vimsottari_bhukti` / option-independent
//! `_vimsottari_antara`; depths 4-6 use `_children_planetary`'s
//! `_start_and_dir` at every recursive level (options 3/4 shift the
//! start lord +1, 5/6 shift -1; options 2/4/6 reverse direction).
//! Depths outside `1..=6` are errors, mirroring Python's `ValueError`.
//! The rasi-bhukthi variation is not ported (Python default is off).

use jyotish_ephem::Ephemeris;

/// Solar helpers shared with sibling crates (moved to
/// `jyotish-core` at the Module-4b restructure; implementations
/// verbatim from the former `dashas` module).
pub use jyotish_core::solar::{
    jd_local_to_tuple, jd_ut_to_local_tuple, sun_crossing_jd, tuple_to_jd_local, MOON_ID, SUN_ID,
};

/// Module 4b: the remaining graha dasha families (see [`graha`] module docs).
pub mod graha;

pub use graha::{
    applicable_systems, ashtakavarga_dasha_rows, ashtakavarga_dasha_rows_with_year,
    dasha_rows_for_system, dasha_rows_for_system_with_year, graha_dasha_rows, graha_dasha_rows_at,
    graha_dasha_rows_at_with_lagna, graha_dasha_rows_at_with_lagna_and_year,
    graha_dasha_rows_at_with_year, graha_dasha_rows_with_lagna,
    graha_dasha_rows_with_lagna_and_year, graha_dasha_rows_with_year, kaala_rows_at,
    kaala_rows_at_with_year, DashaApplicability,
};

/// Planet names by engine id 0..=8 (`service.PLANETS` verbatim).
pub const PLANET_NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

/// Degrees per nakshatra: `vimsottari.one_star = 360 / 27.0`.
pub const ONE_STAR_DEG: f64 = 360.0 / 27.0;

/// Mean sidereal year in days: `const.sidereal_year = 365.256364`.
/// Retained only where Python still uses `const.sidereal_year` (the
/// `panchanga_date_diff` balance divmod) and as the pivot-duration
/// denominator; period boundaries use true Sun-arc crossings, not this.
pub const SIDEREAL_YEAR_DAYS: f64 = 365.256364;

/// Alias of [`SIDEREAL_YEAR_DAYS`] under the Python constant's name.
pub const SIDEREAL_YEAR: f64 = SIDEREAL_YEAR_DAYS;

/// Average Gregorian year in days: `const.average_gregorian_year =
/// 365.2425` (`const.py:279`). Used by `drik._get_dhasa_start_jd` /
/// `_get_dhasa_end_jd` only to place solcross search seeds.
pub const AVERAGE_GREGORIAN_YEAR_DAYS: f64 = 365.2425;

/// Savana year in days: `const.savana_year = 360`.
pub const SAVANA_YEAR_DAYS: f64 = 360.0;

/// Mean tropical year in days: `const.tropical_year = 365.242190`
/// (`const.py:280`), used by the `MEAN_TROPICAL_YEAR` branch
/// (`drik.py:4923,5047-5050,5198-5199`).
pub const TROPICAL_YEAR_DAYS: f64 = 365.242190;

/// Mean lunar year in days: `const.lunar_year = 354.36707`
/// (`const.py:276`), used by the `MEAN_LUNAR_YEAR` branch
/// (`drik.py:4930-4931,5051-5054,5201-5202`).
pub const LUNAR_YEAR_DAYS: f64 = 354.36707;

/// Nominal sidereal year carried by the hosted profile spelling
/// `Sidereal365.256363004`. PyJHora's own mean-sidereal constant is
/// `const.sidereal_year = 365.256364` (`const.py:275`); the hosted
/// string carries more digits but the engine never applies it
/// (`app/service.py:91,110` only reads and echoes `dasha_year`).
pub const PROFILE_SIDEREAL_YEAR_DAYS: f64 = 365.256363004;

/// Dasha year-length mode, mirroring the PyJHora
/// `const.DHASA_YEAR_DURATION` choices (`jhora/const.py:1696-1706`)
/// that this crate can reproduce from the `Ephemeris` trait.
///
/// PyJHora's `app/service.py` accepts a `dasha_year` profile string,
/// but `setup_profile` only echoes it (`app/service.py:91,110`); every
/// dasha call therefore runs under the engine default
/// `const.dhasa_year_duration_default = DHASA_YEAR_DURATION.JHORA_DEFAULT
/// = TRUE_SIDEREAL_YEAR` (`const.py:1705-1706`). Rust keeps that
/// default bit-identical: [`Self::Sidereal`] is the default and old
/// entry points delegate to it.
///
/// Python applies the mode in two places:
///
/// * Period boundaries: `_get_dhasa_start_jd` (`drik.py:5028-5102`)
///   and `_get_dhasa_end_jd` (`drik.py:5186-5260`) short-circuit the
///   mean modes to `years * const.<mode>_year`
///   (`MEAN_SIDEREAL` 5043-5046/5195-5196, `MEAN_TROPICAL`
///   5047-5050/5198-5199, `MEAN_LUNAR` 5051-5054/5201-5202,
///   `SAVANA` 5055-5056/5204-5209 -> `_savana` helpers at
///   4946-4950/5104-5114, both using `const.savana_year = 360`).
/// * Emitted durations: `year_duration = drik.dhasa_year_duration(...)`
///   (`vimsottari.py:235-240`) divides day spans
///   (`vimsottari.py:308,324`). That resolver returns the mean
///   constants (`drik.py:4922-4936`).
///
/// [`Self::Sidereal`] is the Python default *true* sidereal branch:
/// boundaries are true Sun-arc `solcross` crossings and emitted
/// durations use the true sidereal year at birth (`drik.py:4924-4925`,
/// `5060-5102`, `5218-5260`). Its [`Self::days`] value is only the
/// nominal hosted-profile value, not the dynamic denominator.
///
/// `TRUE_TROPICAL_YEAR` and `TRUE_LUNAR_YEAR` are intentionally not
/// exposed: the trait carries sidereal longitudes only, so a faithful
/// true-tropical path (and its ayanamsa flag) cannot be reproduced
/// here, and Python's true-lunar mode uses a separate tithi-year
/// elongation solver with no hosted profile spelling.
/// `GREGORIAN_YEAR` is omitted because Python routes it through the
/// solcross fallthrough rather than mean arithmetic while only
/// `dhasa_year_duration` returns 365.2425, an inconsistent path not
/// used by the service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DashaYearMode {
    /// Engine default `TRUE_SIDEREAL_YEAR`: true Sun-arc boundaries and
    /// dynamic true-sidereal duration denominator. Also the hosted
    /// profile spelling `Sidereal365.256363004` (the service echoes
    /// but never applies that string).
    #[default]
    Sidereal,
    /// `SAVANA_YEAR`: 360-day periods (`const.savana_year = 360`).
    Savana360,
    /// `MEAN_TROPICAL_YEAR`: `const.tropical_year = 365.242190`.
    Tropical,
    /// `MEAN_SIDEREAL_YEAR`: `const.sidereal_year = 365.256364`.
    MeanSidereal,
    /// `MEAN_LUNAR_YEAR`: `const.lunar_year = 354.36707`.
    Lunar,
}

#[allow(non_upper_case_globals)]
impl DashaYearMode {
    /// Hosted profile spelling alias for the default mode.
    pub const Sidereal365_256363004: Self = Self::Sidereal;
    /// Hosted profile spelling alias for the mean tropical mode.
    pub const Tropical365_2422: Self = Self::Tropical;
    /// Explicit mean-sidereal spelling (Python `const.sidereal_year`).
    pub const MeanSidereal365_256364: Self = Self::MeanSidereal;
    /// Explicit mean-lunar spelling (Python `const.lunar_year`).
    pub const Lunar354_36707: Self = Self::Lunar;

    /// Nominal days per dasha year for this mode.
    ///
    /// For every mode except [`Self::Sidereal`] this is exactly the
    /// constant Python multiplies by in the mean/savana branches. For
    /// [`Self::Sidereal`] the value is the hosted profile's nominal
    /// sidereal year; the actual boundary and denominator path uses
    /// `true_sidereal_year_days` at birth, as Python's default does.
    pub const fn days(self) -> f64 {
        match self {
            Self::Sidereal => PROFILE_SIDEREAL_YEAR_DAYS,
            Self::Savana360 => SAVANA_YEAR_DAYS,
            Self::Tropical => TROPICAL_YEAR_DAYS,
            Self::MeanSidereal => SIDEREAL_YEAR_DAYS,
            Self::Lunar => LUNAR_YEAR_DAYS,
        }
    }

    /// Parse the hosted profile `dasha_year` spelling. Separators
    /// (spaces, `_`, `-`) are ignored and matching is case-insensitive.
    /// Returns `None` for modes this crate does not implement.
    ///
    /// `"Sidereal365.256363004"` (the service default) maps to
    /// [`Self::Sidereal`] so applying the default profile keeps the
    /// current true-sidereal behaviour; use an explicit
    /// `MeanSidereal365.256364` string for Python's mean branch.
    pub fn from_service_str(value: &str) -> Option<Self> {
        let key: String = value
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
            .collect::<String>()
            .to_ascii_lowercase();
        match key.as_str() {
            "sidereal" | "truesidereal" | "sidereal365.256363004" | "truesidereal365.256363004" => {
                Some(Self::Sidereal)
            }
            "savana" | "savanayear" | "savana360" => Some(Self::Savana360),
            "tropical"
            | "meantropical"
            | "tropical365.2422"
            | "tropical365.242190"
            | "meantropical365.242190" => Some(Self::Tropical),
            "meansidereal" | "meansidereal365.256364" | "sidereal365.256364" => {
                Some(Self::MeanSidereal)
            }
            "lunar" | "meanlunar" | "lunar354.36707" | "meanlunar354.36707" => Some(Self::Lunar),
            _ => None,
        }
    }
}

/// Total Vimshottari cycle: `const.human_life_span_for_vimsottari_dhasa`.
pub const HUMAN_LIFE_SPAN_YEARS: f64 = 120.0;

/// Tribhagi human span: `120 * (1/3) = 40` (`get_dhasa_bhukthi`).
pub const TRIBHAGI_HUMAN_LIFE_SPAN_YEARS: f64 = 40.0;

/// Seed star of `vimsottari_adhipati(nak, seed_star=3)`: nakshatra 3
/// (Krittika) seeds the list walk, so for the default the lord index is
/// `(nak - 3 + 3) mod 9 = nak mod 9`.
pub const DEFAULT_SEED_STAR: usize = 3;

/// Nakshatra lords in dasha order, planet ids:
/// `const.vimsottari_adhipati_list = [8, 5, 0, 1, 2, 7, 4, 6, 3]`
/// (Ketu, Venus, Sun, Moon, Mars, Rahu, Jupiter, Saturn, Mercury).
pub const VIMSOTTARI_ADHIPATI_IDS: [u8; 9] = [8, 5, 0, 1, 2, 7, 4, 6, 3];

/// Mahadasha years by planet id 0..=8:
/// `const.vimsottari_dict = {8:7, 5:20, 0:6, 1:10, 2:7, 7:18, 4:16, 6:19, 3:17}`.
pub const VIMSOTTARI_YEARS_BY_PLANET_ID: [f64; 9] =
    [6.0, 10.0, 7.0, 17.0, 16.0, 20.0, 19.0, 18.0, 7.0];

/// Index of a planet id within the Vimshottari adhipati order, derived
/// from the verified integer mapping in [`jyotish_core::exact_dasha`].
fn adhipati_pos_of_planet_id(planet_id: u8) -> usize {
    (0..9)
        .find(|&pos| jyotish_core::exact_dasha::lord_id_of_pos(pos as u64) as u8 == planet_id)
        .unwrap_or_else(|| panic!("planet id {planet_id} is not a Vimshottari lord"))
}

/// Vimshottari adhipati ids from the verified integer core.
pub(crate) fn vimshottari_adhipati_ids() -> [u8; 9] {
    let mut ids = [0u8; 9];
    for (pos, slot) in ids.iter_mut().enumerate() {
        *slot = jyotish_core::exact_dasha::lord_id_of_pos(pos as u64) as u8;
    }
    ids
}

/// Vimshottari years (whole years as `f64`) by planet id, derived from
/// the verified milliyears table in [`jyotish_core::exact_dasha`].
pub(crate) fn vimshottari_years_by_planet_id() -> [f64; 9] {
    let mut years = [0.0f64; 9];
    for pos in 0..9u64 {
        let id = jyotish_core::exact_dasha::lord_id_of_pos(pos) as usize;
        years[id] = jyotish_core::exact_dasha::md_years_milli(pos) as f64 / 1000.0;
    }
    years
}

/// One flat dasha row at the requested depth, mirroring a Python
/// `[lords_tuple, (Y, M, D, fractional_hour), duration_years]` row with
/// lords already mapped to names (`service.PLANETS`).
#[derive(Debug, Clone, PartialEq)]
pub struct DashaRow {
    /// Lords from mahadasha lord down to the lord at `depth`
    /// (`lords.len() == depth`), e.g. `["Rahu", "Jupiter"]` at depth 2.
    pub lords: Vec<String>,
    /// Start as `(year, month, day, fractional_hour)` local tuple
    /// (`utils.jd_to_gregorian` of the local JD).
    pub start: (i64, i64, i64, f64),
    /// Duration in years, mirroring Python's per-depth emission exactly:
    /// depths 1-3 carry `(end_start_jd_diff) / resolved_true_sidereal_year`,
    /// depths 4-6 carry the nominal `parent_years · (lord_years/H)`
    /// product chained from the depth-1 `md_years` (see module docs).
    /// Always `Some` for rows produced by [`vimshottari_rows`]; `None` is
    /// reserved for caller-built rows.
    pub duration_years: Option<f64>,
}

/// Seed/balance information returned alongside the rows.
///
/// Python's first return value is only the `(years, months, days)`
/// triple `balance_ymd` (see module docs); the remaining fields are the
/// exact fractional quantities behind it.
#[derive(Debug, Clone, PartialEq)]
pub struct VimshottariBalance {
    /// Seed mahadasha lord name (lord of the birth nakshatra).
    pub lord: String,
    /// Instant the balance runs out (start of the next mahadasha) as a
    /// local `(Y, M, D, fractional_hour)` tuple.
    pub balance_date: (i64, i64, i64, f64),
    /// Remaining years of the seed mahadasha at birth:
    /// `period * (1 - fraction_elapsed)` (tribhagi-scaled period when
    /// tribhagi is on).
    pub balance_years: f64,
    /// Python `vim_bal`: `(years, months, days)` int triple from
    /// `utils.panchanga_date_diff(birth_date, second_md_start_date)`
    /// (calendar dates only, `const.sidereal_year` division).
    pub balance_ymd: (i64, i64, i64),
    /// Birth instant as a local `(Y, M, D, fractional_hour)` tuple.
    pub birth: (i64, i64, i64, f64),
    /// Back-calculated seed mahadasha start (before birth), local tuple.
    /// Equal to the first row's `start`.
    pub seed_start: (i64, i64, i64, f64),
    /// Birth nakshatra index, 0-based (0 = Ashwini), as returned by
    /// `jyotish_core::nakshatra_pada`.
    pub nakshatra_idx_0based: usize,
    /// Fraction of the seed nakshatra (and hence of the seed period)
    /// already elapsed at birth: `(moon_lon - nak * ONE_STAR) / ONE_STAR`.
    pub fraction_elapsed: f64,
}

/// Alias matching the porting brief's `BalanceRaw` return name.
pub type BalanceRaw = VimshottariBalance;

/// One node of the pivoted (nested) period tree, mirroring a
/// `service._pivot_periods` dict node.
#[derive(Debug, Clone, PartialEq)]
pub struct DashaNode {
    /// Lord name of this period.
    pub lord: String,
    /// Start tuple `(Y, M, D, fractional_hour)` — first row start of
    /// this node's group.
    pub start: (i64, i64, i64, f64),
    /// End tuple, or `None` for the last sibling — mirroring
    /// `service._pivot_periods`, which sets `node["end"]` only when a
    /// next sibling exists (`service.py:435-438`) and omits it otherwise.
    pub end: Option<(i64, i64, i64, f64)>,
    /// `(end - start) / SIDEREAL_YEAR_DAYS` when `end` is `Some`
    /// (Python pivot nodes carry no duration field at all; this derived
    /// field is `None` exactly when `end` is `None`).
    pub duration_years: Option<f64>,
    /// Child antardashas for a mahadasha node (level 1); empty otherwise.
    pub antardashas: Vec<DashaNode>,
    /// Child pratyantardashas for an antardasha node (level 2); empty
    /// otherwise. Children below this level (sookshma/prana/deha, which
    /// Python's pivot dicts place under `"level3s"` etc.) are not
    /// represented in this struct and are dropped by [`pivot_periods`];
    /// use flat [`DashaRow`]s for depths 4..=6.
    pub pratyantardashas: Vec<DashaNode>,
}

// JD <-> Gregorian tuple conversion helpers retained for
// `panchanga_date_diff` (full conversions now live in
// `jyotish_core::solar`).

/// Days from civil 1970-01-01 (Hinnant's `days_from_civil`).
///
/// Valid proleptic-Gregorian dates in 1..=9999 route through
/// [`jyotish_core::exact::civil_day_number`]; the fallback preserves the
/// signed formula for out-of-range inputs.
fn days_from_civil(y_in: i64, m: i64, d: i64) -> i64 {
    if (1..=9999).contains(&y_in) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return jyotish_core::exact::civil_day_number(y_in as u64, m as u64, d as u64) as i64
            - 719_468;
    }
    let y = if m <= 2 { y_in - 1 } else { y_in };
    let era = y.div_euclid(400);
    let yoe = y - era * 400; // [0, 399]
    let mp = if m > 2 { m - 3 } else { m + 9 }; // [0, 11]
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// `utils.panchanga_date_diff(date1, date2)` for calendar dates:
/// whole days between the dates, then `divmod` by `const.sidereal_year`
/// and by `sidereal_year / 12`, days rounded (Python `round`, half to
/// even via `f64::round_ties_even` to match banker's rounding on the
/// exact `.5` cases the oracle could hit).
///
/// Valid ordered proleptic-Gregorian dates in 1..=9999 use the verified
/// rational implementation [`jyotish_core::exact::balance_ymd_exact`].
/// Reverse-ordered or out-of-range dates keep the historical `f64`
/// path (the exact function operates on unsigned Nat dates).
pub(crate) fn panchanga_date_diff(
    date1: (i64, i64, i64),
    date2: (i64, i64, i64),
) -> (i64, i64, i64) {
    let valid = |d: (i64, i64, i64)| -> Option<(u64, u64, u64)> {
        if (1..=9999).contains(&d.0)
            && (1..=12).contains(&d.1)
            && (1..=31).contains(&d.2)
        {
            Some((d.0 as u64, d.1 as u64, d.2 as u64))
        } else {
            None
        }
    };
    if let (Some(d1), Some(d2)) = (valid(date1), valid(date2)) {
        if jyotish_core::exact::civil_day_number(d2.0, d2.1, d2.2)
            >= jyotish_core::exact::civil_day_number(d1.0, d1.1, d1.2)
        {
            let (y, m, d) =
                jyotish_core::exact::balance_ymd_exact(d1.0, d1.1, d1.2, d2.0, d2.1, d2.2);
            return (y as i64, m as i64, d as i64);
        }
    }
    let days1 = days_from_civil(date1.0, date1.1, date1.2);
    let days2 = days_from_civil(date2.0, date2.1, date2.2);
    let mut rem = (days2 - days1) as f64;
    let years = rem.div_euclid(SIDEREAL_YEAR_DAYS) as i64;
    rem -= years as f64 * SIDEREAL_YEAR_DAYS;
    let months = rem.div_euclid(SIDEREAL_YEAR_DAYS / 12.0) as i64;
    rem -= months as f64 * (SIDEREAL_YEAR_DAYS / 12.0);
    (years, months, rem.round_ties_even() as i64)
}

// Sun crossings now live in `jyotish_core::solar`
// (`sun_crossing_jd` re-exported below); only the
// Sun-longitude normaliser used by the dasha boundary
// helpers is retained here.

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

/// One true sidereal year in days bracketing `jd_ut`: next minus
/// previous sidereal Aries (longitude 0) entry. Mirrors
/// `drik.true_sidereal_year` (`drik.py:4592-4599`) via
/// `previous/next_planet_entry_date(SUN, jd, place, raasi=1)`
/// (`drik.py:2917,3107`), whose local-JD return values differ by the
/// same amount as their UT counterparts (constant tz). The ±1e-7 day
/// seed offsets make the "previous/next" strict even if birth falls
/// exactly on an Aries entry. This is the `year_duration` denominator
/// Python resolves at `vimsottari.py:235-240` / `drik.py:4924-4925`.
pub(crate) fn true_sidereal_year_days<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    let prev = sun_crossing_jd(eph, 0.0, jd_ut - 1e-7, -1)?;
    let next = sun_crossing_jd(eph, 0.0, jd_ut + 1e-7, 1)?;
    let span = next - prev;
    if !span.is_finite() || span <= 0.0 {
        return Err(format!(
            "true_sidereal_year_days: non-positive sidereal year span {span} around JD(UT) {jd_ut}"
        ));
    }
    Ok(span)
}

/// Resolve the dasha-year length for a mode at `jd_ut`. Mirrors
/// `drik.dhasa_year_duration` (`drik.py:4917-4936`): the true-sidereal
/// mode computes the dynamic year from the Sun's previous/next Aries
/// entries; every other Rust mode returns the constant Python uses in
/// its mean/savana branches.
pub(crate) fn year_days_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    mode: DashaYearMode,
) -> Result<f64, String> {
    match mode {
        DashaYearMode::Sidereal => true_sidereal_year_days(eph, jd_ut),
        other => Ok(other.days()),
    }
}

/// Sunrise local clock seconds for the local calendar date containing
/// `jd_ut_day`, rounded to whole seconds as Python's
/// `utils.to_dms(..., as_string=False)` does before rebuilding the
/// local JD in `drik.sunrise`. `None` when the backend has no
/// `rise_set_hindu` capability (stub/FFI-free backends); `Some(Ok(None))`
/// is a polar no-sunrise date.
fn sunrise_local_seconds_rounded<E: Ephemeris>(
    eph: &E,
    jd_ut_day: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Option<Result<Option<f64>, String>> {
    let jd_local = jd_ut_day + tz_hours / 24.0;
    let local_midnight = (jd_local + 0.5).floor() - 0.5;
    let seed_ut = local_midnight - tz_hours / 24.0;
    let res = eph.rise_set_hindu(seed_ut, 0, true, lat_deg, lon_deg, 0.0)?;
    Some(res.map(|maybe| {
        maybe.map(|rise_ut| {
            let rise_local = rise_ut + tz_hours / 24.0;
            let seconds = ((rise_local + 0.5).rem_euclid(1.0)) * 86400.0;
            // `utils.to_dms` uses Python `round(ss)` (ties to even).
            seconds.round_ties_even()
        })
    }))
}

/// Dynamic Savana year in days, mirroring `drik.savana_year`
/// (`drik.py:4612-4625`): `sunrise(jd+360) - sunrise(jd)` with the
/// default `PROSPECTIVE_0_to_360_JHORA` method. Python rebuilds each
/// sunrise local JD from a whole-second DMS tuple, so the rounded local
/// rise seconds are differenced (the date part cancels to 360 days).
/// Returns `360.0` when the backend lacks exact rise/set support, which
/// preserves the constant fallback used by stub tests.
pub(crate) fn savana_year_days_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<f64, String> {
    let Some(r1) = sunrise_local_seconds_rounded(eph, jd_ut, tz_hours, lat_deg, lon_deg) else {
        return Ok(SAVANA_YEAR_DAYS);
    };
    let Some(r2) = sunrise_local_seconds_rounded(eph, jd_ut + 360.0, tz_hours, lat_deg, lon_deg)
    else {
        return Ok(SAVANA_YEAR_DAYS);
    };
    let s1 = r1?;
    let s2 = r2?;
    match (s1, s2) {
        (Some(a), Some(b)) => Ok(SAVANA_YEAR_DAYS + (b - a) / 86400.0),
        _ => Err("savana_year_days_at: no sunrise on birth or birth+360 local date (polar)".to_string()),
    }
}

/// [`year_days_at`] with an optional birth place. Only
/// [`DashaYearMode::Savana360`] uses the place: with coordinates it
/// computes the dynamic `drik.savana_year` duration; without a place
/// it keeps the 360-day constant.
pub(crate) fn year_days_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    mode: DashaYearMode,
) -> Result<f64, String> {
    match (mode, place) {
        (DashaYearMode::Savana360, Some((lat, lon))) => {
            savana_year_days_at(eph, jd_ut, tz_hours, lat, lon)
        }
        _ => year_days_at(eph, jd_ut, mode),
    }
}

/// Period-end JD (UT) for a mode. [`DashaYearMode::Sidereal`] is the
/// literal true-sidereal fallthrough; the mean/savana modes are the
/// early `years * days` returns.
pub(crate) fn dasa_end_jd_ut_with_mode<E: Ephemeris>(
    eph: &E,
    start_jd_ut: f64,
    years: f64,
    mode: DashaYearMode,
) -> Result<f64, String> {
    match mode {
        // `drik.py:5218-5260` true-sidereal fallthrough.
        DashaYearMode::Sidereal => dasa_end_jd_ut(eph, start_jd_ut, years),
        // `drik.py:5195-5209` early mean/savana returns:
        // MEAN_SIDEREAL 5195-5196, MEAN_TROPICAL 5198-5199,
        // MEAN_LUNAR 5201-5202, SAVANA 5204-5209.
        _ => Ok(start_jd_ut + years * mode.days()),
    }
}

/// Period-end JD (UT) from a start JD (UT) and a duration in dasha
/// years: literal port of the true-sidereal fallthrough in
/// `drik._get_dhasa_end_jd` (`drik.py:5186-5260`). Python works in
/// local JD and converts to UT for the Sun query / solcross
/// (`drik.py:5218,5228,5258`); with constant tz that is identical to
/// working in UT throughout, as here. The Sun is re-anchored at every
/// boundary (one trait query per boundary, `drik.py:5228-5229`), the
/// target is the fractional-year arc only (`drik.py:5235-5237`), and
/// the seed placement follows `drik.py:5239-5249` verbatim
/// (average-Gregorian-year approximation, 30-day / quarter-period
/// margin, sub-day micro-period seed). Zero years return the start
/// (`drik.py:5231-5232`).
pub(crate) fn dasa_end_jd_ut<E: Ephemeris>(
    eph: &E,
    start_jd_ut: f64,
    years: f64,
) -> Result<f64, String> {
    if years == 0.0 {
        return Ok(start_jd_ut);
    }
    let start_sun_long = sun_lon_norm(eph, start_jd_ut)?;
    let fractional_year = years % 1.0;
    let target_longitude = (start_sun_long + fractional_year * 360.0).rem_euclid(360.0);
    let approx_total_days = years * AVERAGE_GREGORIAN_YEAR_DAYS;
    let final_search_seed = if approx_total_days < 1.0 {
        start_jd_ut + approx_total_days - 0.001
    } else {
        let margin = (approx_total_days / 4.0).min(30.0);
        start_jd_ut + approx_total_days - margin
    };
    sun_crossing_jd(eph, target_longitude, final_search_seed, 1)
}

/// Seed-period start JD (UT): literal port of the true-sidereal
/// fallthrough in `drik._get_dhasa_start_jd` (`drik.py:5028-5102`)
/// under the `DASHA_SESHAM_METHOD.STANDARD` default (fraction
/// unchanged, `drik.py:5034-5038` — neither REVERSE nor NONE branch
/// taken). Whole elapsed years are stepped back one at a time from
/// birth (`drik.py:5077-5080`: seed `anchor − year_length − 1`,
/// forward crossing of the birth Sun longitude), then the fractional
/// arc is stepped back with seed
/// `anchor − (fraction·year_length + 15)` and target
/// `birth_lon − fraction·360` (`drik.py:5086-5097`), where
/// `year_length = const.average_gregorian_year` (`drik.py:5067`).
pub(crate) fn dasa_start_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_birth_ut: f64,
    fraction_elapsed: f64,
    total_dasa_years: f64,
) -> Result<f64, String> {
    let dasa_elapsed_years = fraction_elapsed * total_dasa_years;
    let whole_years = dasa_elapsed_years.trunc() as i64;
    let fractional_year = dasa_elapsed_years - whole_years as f64;
    let birth_sun_long = sun_lon_norm(eph, jd_birth_ut)?;
    let mut current_jd_anchor = jd_birth_ut;
    for _ in 0..whole_years {
        let search_seed = current_jd_anchor - AVERAGE_GREGORIAN_YEAR_DAYS - 1.0;
        current_jd_anchor = sun_crossing_jd(eph, birth_sun_long, search_seed, 1)?;
    }
    let target_longitude = (birth_sun_long - fractional_year * 360.0).rem_euclid(360.0);
    let approx_days_for_fraction = fractional_year * AVERAGE_GREGORIAN_YEAR_DAYS;
    let final_search_seed = current_jd_anchor - (approx_days_for_fraction + 15.0);
    sun_crossing_jd(eph, target_longitude, final_search_seed, 1)
}

/// Seed-period start JD (UT) for a mode. [`DashaYearMode::Sidereal`]
/// is the true-sidereal back-step; mean/savana modes subtract
/// `fraction_elapsed * total_years * days` from birth
/// (`drik.py:5043-5056`).
pub(crate) fn dasa_start_jd_ut_with_mode<E: Ephemeris>(
    eph: &E,
    jd_birth_ut: f64,
    fraction_elapsed: f64,
    total_dasa_years: f64,
    mode: DashaYearMode,
) -> Result<f64, String> {
    match mode {
        // `drik.py:5060-5102` true-sidereal fallthrough.
        DashaYearMode::Sidereal => {
            dasa_start_jd_ut(eph, jd_birth_ut, fraction_elapsed, total_dasa_years)
        }
        // `drik.py:5043-5056` early mean/savana returns.
        _ => Ok(jd_birth_ut - fraction_elapsed * total_dasa_years * mode.days()),
    }
}

// ---------------------------------------------------------------------------
// Seed
// ---------------------------------------------------------------------------

/// Working (possibly tribhagi-scaled) lord years by planet id, and the
/// human span `H` to divide by. Mirrors the global swap in
/// `get_dhasa_bhukthi`: tribhagi uses `round(years / 3, 6)` per lord and
/// `H = 40`; otherwise the plain dict and `H = 120`.
fn working_years(tribhagi: bool) -> ([f64; 9], f64) {
    let base = vimshottari_years_by_planet_id();
    if tribhagi {
        let mut w = [0.0_f64; 9];
        for (i, &y) in base.iter().enumerate() {
            // Python: round(v * (1.0/3.0), 6)
            w[i] = (y * (1.0 / 3.0) * 1.0e6).round() / 1.0e6;
        }
        (w, TRIBHAGI_HUMAN_LIFE_SPAN_YEARS)
    } else {
        (base, HUMAN_LIFE_SPAN_YEARS)
    }
}

/// Seed lord (planet id) for a 0-based nakshatra index, mirroring
/// `vimsottari_adhipati(nak, seed_star=3)`:
/// `adhipati_list[(nak - 3 + 3) % 9]`.
pub fn vimshottari_lord_id_for_nakshatra(nak_idx_0based: usize) -> u8 {
    if nak_idx_0based <= i64::MAX as usize {
        jyotish_core::exact_dasha::lord_id_of_nak(nak_idx_0based as u64) as u8
    } else {
        // Preserve the historical signed rem_euclid for out-of-domain
        // indexes above i64::MAX.
        let idx = (nak_idx_0based as i64).rem_euclid(9) as u64;
        jyotish_core::exact_dasha::lord_id_of_pos(idx) as u8
    }
}

/// Seed lord for a 0-based nakshatra index and 1-based `seed_star`
/// (PyJHora `vimsottari_adhipati(nak, seed_star)`).
pub fn vimshottari_lord_id_for_nakshatra_seed(nak_idx_0based: usize, seed_star: usize) -> u8 {
    if seed_star == DEFAULT_SEED_STAR {
        return vimshottari_lord_id_for_nakshatra(nak_idx_0based);
    }
    let nak = nak_idx_0based as i64;
    let seed = seed_star as i64;
    let idx = (nak - seed + 3).rem_euclid(9) as u64;
    jyotish_core::exact_dasha::lord_id_of_pos(idx) as u8
}

// ---------------------------------------------------------------------------
// Rows
// ---------------------------------------------------------------------------

/// Push one row; `start_jd_ut` is converted to a local tuple via tz.
fn push_row(
    out: &mut Vec<DashaRow>,
    prefix_ids: &[u8],
    start_jd_ut: f64,
    duration_years: f64,
    tz_hours: f64,
) {
    out.push(DashaRow {
        lords: prefix_ids
            .iter()
            .map(|&id| PLANET_NAMES[id as usize].to_string())
            .collect(),
        start: jd_ut_to_local_tuple(start_jd_ut, tz_hours),
        duration_years: Some(duration_years),
    });
}

/// Depth-2 child starts for one mahadasha: literal port of
/// `_vimsottari_bhukti` (`vimsottari.py:135-165`) at
/// `antardhasa_option=1` — children start at the mahadasha lord, step
/// forward, cursor advanced by `drik._get_dhasa_end_jd` with nominal
/// `factor = years[child]·years[maha]/H` (`vimsottari.py:151-161`).
/// (Python also computes a cursor after the last child; it is not
/// returned by the dict and does not affect starts, so it is skipped.)
fn bhukti_starts_ut<E: Ephemeris>(
    eph: &E,
    md_lord_id: u8,
    md_start_jd_ut: f64,
    working: &[f64; 9],
    span_years: f64,
    mode: DashaYearMode,
    antardhasa_option: u8,
) -> Result<Vec<(u8, f64)>, String> {
    let base_idx = adhipati_pos_of_planet_id(md_lord_id) as u64;
    let mut starts = Vec::with_capacity(9);
    let mut cursor = md_start_jd_ut;
    for i in 0..9_usize {
        let pos = jyotish_core::exact_dasha::antardhasa_pos(
            antardhasa_option as u64,
            base_idx,
            i as u64,
        );
        let child_id = jyotish_core::exact_dasha::lord_id_of_pos(pos) as u8;
        starts.push((child_id, cursor));
        if i < 8 {
            let factor = working[child_id as usize] * working[md_lord_id as usize] / span_years;
            cursor = dasa_end_jd_ut_with_mode(eph, cursor, factor, mode)?;
        }
    }
    Ok(starts)
}

/// Depth-3 child starts for one bhukti: literal port of
/// `_vimsottari_antara` (`vimsottari.py:169-192`) — children start at
/// the bhukti lord, cursor advanced with nominal
/// `factor = years[lord]·(years[maha]/H)·(years[bhukti]/H)`
/// (`vimsottari.py:177-188`).
fn antara_starts_ut<E: Ephemeris>(
    eph: &E,
    md_lord_id: u8,
    bhukti_lord_id: u8,
    bhukti_start_jd_ut: f64,
    working: &[f64; 9],
    span_years: f64,
    mode: DashaYearMode,
) -> Result<Vec<(u8, f64)>, String> {
    let start_idx = adhipati_pos_of_planet_id(bhukti_lord_id) as u64;
    let mut starts = Vec::with_capacity(9);
    let mut cursor = bhukti_start_jd_ut;
    for i in 0..9_usize {
        let pos = jyotish_core::exact_dasha::antardhasa_pos(1, start_idx, i as u64);
        let child_id = jyotish_core::exact_dasha::lord_id_of_pos(pos) as u8;
        starts.push((child_id, cursor));
        if i < 8 {
            let factor = working[child_id as usize]
                * (working[md_lord_id as usize] / span_years)
                * (working[bhukti_lord_id as usize] / span_years);
            cursor = dasa_end_jd_ut_with_mode(eph, cursor, factor, mode)?;
        }
    }
    Ok(starts)
}

/// Emit children from their starts exactly as Python's
/// `_emit_children_from_starts` (`vimsottari.py:305-309`): each child's
/// end is the next child's start (last child: the parent end) and the
/// emitted duration is `(end − start) / year_duration` with
/// `year_duration` the resolved true sidereal year.
fn emit_children_from_starts(
    prefix_ids: &[u8],
    starts: &[(u8, f64)],
    parent_end_jd_ut: f64,
    year_duration_days: f64,
    tz_hours: f64,
    out: &mut Vec<DashaRow>,
) {
    for (idx, &(child_id, child_start)) in starts.iter().enumerate() {
        let child_end = if idx == starts.len() - 1 {
            parent_end_jd_ut
        } else {
            starts[idx + 1].1
        };
        let mut lords = prefix_ids.to_vec();
        lords.push(child_id);
        push_row(
            out,
            &lords,
            child_start,
            (child_end - child_start) / year_duration_days,
            tz_hours,
        );
    }
}

/// Depths 4-6 recursion: literal port of `_recurse_to_depth` +
/// `_children_planetary` (`vimsottari.py:287-300,363-376`). Each parent
/// resolves its first child and direction through `_start_and_dir`
/// (the same `antardhasa_option` shift/direction rules as
/// `bhukti_starts_ut`: 3/4 shift the starting lord +1, 5/6 shift -1;
/// 2/4/6 reverse direction), applied at every recursive level. Emitted
/// durations are the *nominal* products
/// `parent_years·(years[child]/H)` chained from the depth-1 `md_years`
/// (NOT day-differences — verified against the oracle), while starts
/// still advance by true Sun-arc period ends
/// (`drik._get_dhasa_end_jd(cursor, dur_yrs)`, `vimsottari.py:295-299`;
/// the cursor after the last child is likewise skipped as unobservable).
#[allow(clippy::too_many_arguments)]
fn emit_recursive_nominal<E: Ephemeris>(
    eph: &E,
    level: u32,
    depth: u32,
    prefix_ids: &mut Vec<u8>,
    start_jd_ut: f64,
    parent_years: f64,
    working: &[f64; 9],
    span_years: f64,
    mode: DashaYearMode,
    tz_hours: f64,
    antardhasa_option: u8,
    out: &mut Vec<DashaRow>,
) -> Result<(), String> {
    if level == depth {
        push_row(out, prefix_ids, start_jd_ut, parent_years, tz_hours);
        return Ok(());
    }
    let parent_id = *prefix_ids.last().expect("prefix non-empty");
    let base_idx = adhipati_pos_of_planet_id(parent_id) as u64;
    let mut cursor = start_jd_ut;
    for i in 0..9_u64 {
        let pos = jyotish_core::exact_dasha::antardhasa_pos(
            antardhasa_option as u64,
            base_idx,
            i,
        );
        let child_id = jyotish_core::exact_dasha::lord_id_of_pos(pos) as u8;
        let child_years = parent_years * (working[child_id as usize] / span_years);
        prefix_ids.push(child_id);
        emit_recursive_nominal(
            eph,
            level + 1,
            depth,
            prefix_ids,
            cursor,
            child_years,
            working,
            span_years,
            mode,
            tz_hours,
            antardhasa_option,
            out,
        )?;
        prefix_ids.pop();
        if i < 8 {
            cursor = dasa_end_jd_ut_with_mode(eph, cursor, child_years, mode)?;
        }
    }
    Ok(())
}

/// [`vimshottari_rows`] with an explicit [`DashaYearMode`].
///
/// Vimshottari rows at `depth` (1 = mahadasha only .. 6 = deha),
/// mirroring `vimsottari.get_dhasa_bhukthi(jd_local, place,
/// dhasa_level_index=depth, use_tribhagi_variation=tribhagi,
/// dhasa_duration_type=mode)` with Python defaults (`seed_star=3`,
/// `antardhasa_option=1`, Moon-seeded).
///
/// The Moon's sidereal longitude is taken from `eph` at `jd_ut`
/// (planet 1) for the seed; every period boundary is then a true Sun
/// crossing found through `eph`'s Sun (planet 0) via
/// [`sun_crossing_jd`] (see module docs) when `mode` is
/// [`DashaYearMode::Sidereal`]. Mean/savana modes use the exact
/// `years * days` branches of `drik._get_dhasa_start_jd` /
/// `drik._get_dhasa_end_jd` instead (`drik.py:5043-5056,5195-5209`).
/// `tz_hours` replaces Python's `Place.timezone`: internal boundary JDs
/// are UT, row tuples are the UT JD shifted by `tz_hours/24` and
/// converted — Python's local-JD convention
/// (`jd_local = jd_ut + tz/24`, `drik.py:5039,5100,5218,5258`
/// conversions cancel identically under constant tz). Returns the seed
/// [`VimshottariBalance`] and the flat rows at the requested depth.
/// Errors for depth outside `1..=6` (Python `ValueError`), non-finite
/// arguments, or ephemeris failure.
pub fn vimshottari_rows_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    depth: u32,
    tribhagi: bool,
    year_mode: DashaYearMode,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    vimshottari_rows_with_year_place(eph, jd_ut, tz_hours, None, depth, tribhagi, year_mode)
}

/// [`vimshottari_rows_with_year`] with birth place coordinates so the
/// `Savana360` duration denominator uses dynamic `drik.savana_year`
/// (360 when `place` is `None`).
pub fn vimshottari_rows_with_year_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    depth: u32,
    tribhagi: bool,
    year_mode: DashaYearMode,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    vimshottari_rows_with_options(
        eph,
        jd_ut,
        tz_hours,
        place,
        depth,
        tribhagi,
        year_mode,
        DEFAULT_SEED_STAR,
        1,
    )
}

/// Vimshottari rows with the optional PyJHora `seed_star` (1..=27)
/// and `antardhasa_option` (1..=6) method selectors in addition to the
/// depth/tribhagi/year-mode/place options.
#[allow(clippy::too_many_arguments)]
pub fn vimshottari_rows_with_options<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    depth: u32,
    tribhagi: bool,
    year_mode: DashaYearMode,
    seed_star: usize,
    antardhasa_option: u8,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    if !(1..=27).contains(&seed_star) {
        return Err(format!("seed_star must be in 1..=27, got {seed_star}"));
    }
    if !(1..=6).contains(&antardhasa_option) {
        return Err(format!(
            "antardhasa_option must be in 1..=6, got {antardhasa_option}"
        ));
    }
    if !(1..=6).contains(&depth) {
        return Err(format!(
            "dhasa_level_index must be in 1..=6 (1=Maha .. 6=Deha), got {depth}"
        ));
    }
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "vimshottari_rows: non-finite jd_ut ({jd_ut}) or tz_hours ({tz_hours})"
        ));
    }
    let moon_lon_raw = eph.planet_longitude(jd_ut, MOON_ID)?;
    if !moon_lon_raw.is_finite() {
        return Err(format!(
            "vimshottari_rows: ephemeris returned non-finite Moon longitude {moon_lon_raw}"
        ));
    }
    let jd_local = jd_ut + tz_hours / 24.0;
    let moon_lon = moon_lon_raw.rem_euclid(360.0);

    // Seed: Python `vimsottari_dasha_start_date` with the Moon.
    // `nak = int(planet_long / one_star)`, `rem = lon - nak * one_star`,
    // `fraction_elapsed = rem / one_star` (nak via jyotish-core).
    let (nak_idx, _pada) = jyotish_core::nakshatra_pada(moon_lon);
    let rem = moon_lon - nak_idx as f64 * ONE_STAR_DEG;
    let fraction_elapsed = rem / ONE_STAR_DEG;
    let seed_lord_id = vimshottari_lord_id_for_nakshatra_seed(nak_idx, seed_star);

    let (working, span_years) = working_years(tribhagi);
    let seed_period_years = working[seed_lord_id as usize];

    // `year_duration` for emitted durations at depths 1-3 (`vimsottari.py:235-240`
    // -> `drik.dhasa_year_duration`, `drik.py:4917-4936`).
    let year_duration_days = year_days_at_place(eph, jd_ut, tz_hours, place, year_mode)?;

    // Seed start: `vimsottari_dasha_start_date` -> `drik._get_dhasa_start_jd`
    // (UT here; Python converts local<->UT).
    let seed_start_jd_ut =
        dasa_start_jd_ut_with_mode(eph, jd_ut, fraction_elapsed, seed_period_years, year_mode)?;

    // `vimsottari_mahadasa`: 9 successive starts, each step a period end
    // (`drik._get_dhasa_end_jd`, `vimsottari.py:107-114`).
    // md_end: next MD start, last MD's computed end (`vimsottari.py:316-323`).
    let seed_adhipati_idx = adhipati_pos_of_planet_id(seed_lord_id) as u64;
    let mut md_items: Vec<(u8, f64, f64, f64)> = Vec::with_capacity(9); // (lord id, start UT, end UT, working years)
    let mut cursor = seed_start_jd_ut;
    for i in 0..9_usize {
        let pos = (seed_adhipati_idx + i as u64) % 9;
        let lord_id = jyotish_core::exact_dasha::lord_id_of_pos(pos) as u8;
        let years = working[lord_id as usize];
        let next = dasa_end_jd_ut_with_mode(eph, cursor, years, year_mode)?;
        md_items.push((lord_id, cursor, next, years));
        cursor = next;
    }

    let balance_end_jd_ut = md_items[1].1; // Python: `de = dl[1]` (second MD start)
    let birth_tuple = jd_local_to_tuple(jd_local);
    let balance_end_tuple = jd_ut_to_local_tuple(balance_end_jd_ut, tz_hours);
    let balance = VimshottariBalance {
        lord: PLANET_NAMES[seed_lord_id as usize].to_string(),
        balance_date: balance_end_tuple,
        balance_years: seed_period_years * (1.0 - fraction_elapsed),
        balance_ymd: panchanga_date_diff(
            (birth_tuple.0, birth_tuple.1, birth_tuple.2),
            (
                balance_end_tuple.0,
                balance_end_tuple.1,
                balance_end_tuple.2,
            ),
        ),
        birth: birth_tuple,
        seed_start: jd_ut_to_local_tuple(seed_start_jd_ut, tz_hours),
        nakshatra_idx_0based: nak_idx,
        fraction_elapsed,
    };

    // Emission, mirroring `get_dhasa_bhukthi`'s per-depth paths
    // (`vimsottari.py:313-376`). Tribhagi repeats the same MD items
    // `_dhasa_cycles = 3` times (Python outer loop), duplicating rows.
    let cycles: usize = if tribhagi { 3 } else { 1 }; // int(1 / (1/3))
    let mut rows: Vec<DashaRow> = Vec::new();
    for _ in 0..cycles {
        for &(md_lord_id, md_start_ut, md_end_ut, _md_working_years) in &md_items {
            // `md_years = (md_end - md_start) / year_duration` (`vimsottari.py:324`).
            let md_years = (md_end_ut - md_start_ut) / year_duration_days;
            match depth {
                1 => {
                    push_row(&mut rows, &[md_lord_id], md_start_ut, md_years, tz_hours);
                }
                2 => {
                    let bhuktis = bhukti_starts_ut(
                        eph,
                        md_lord_id,
                        md_start_ut,
                        &working,
                        span_years,
                        year_mode,
                        antardhasa_option,
                    )?;
                    emit_children_from_starts(
                        &[md_lord_id],
                        &bhuktis,
                        md_end_ut,
                        year_duration_days,
                        tz_hours,
                        &mut rows,
                    );
                }
                3 => {
                    let bhuktis = bhukti_starts_ut(
                        eph,
                        md_lord_id,
                        md_start_ut,
                        &working,
                        span_years,
                        year_mode,
                        antardhasa_option,
                    )?;
                    for (b_idx, &(bhukti_id, bhukti_start)) in bhuktis.iter().enumerate() {
                        let bhukti_end = if b_idx == bhuktis.len() - 1 {
                            md_end_ut
                        } else {
                            bhuktis[b_idx + 1].1
                        };
                        let antaras = antara_starts_ut(
                            eph,
                            md_lord_id,
                            bhukti_id,
                            bhukti_start,
                            &working,
                            span_years,
                            year_mode,
                        )?;
                        emit_children_from_starts(
                            &[md_lord_id, bhukti_id],
                            &antaras,
                            bhukti_end,
                            year_duration_days,
                            tz_hours,
                            &mut rows,
                        );
                    }
                }
                _ => {
                    // Depths 4-6: nominal-product recursion seeded with md_years.
                    let mut prefix = vec![md_lord_id];
                    emit_recursive_nominal(
                        eph,
                        1,
                        depth,
                        &mut prefix,
                        md_start_ut,
                        md_years,
                        &working,
                        span_years,
                        year_mode,
                        tz_hours,
                        antardhasa_option,
                        &mut rows,
                    )?;
                }
            }
        }
    }

    Ok((balance, rows))
}

/// Vimshottari rows with the historical signature and the engine
/// default [`DashaYearMode::Sidereal`] (bit-identical to the pre-mode
/// implementation). Use [`vimshottari_rows_with_year`] to apply a
/// profile `dasha_year`.
pub fn vimshottari_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    depth: u32,
    tribhagi: bool,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    vimshottari_rows_with_year(
        eph,
        jd_ut,
        tz_hours,
        depth,
        tribhagi,
        DashaYearMode::Sidereal,
    )
}

/// [`vimshottari_rows_with_year`] taking the *local* JD directly, as
/// Python's `get_dhasa_bhukthi(jd_local, place, ...)` does
/// (`jd_ut = jd_local - tz_hours / 24`). Provided for callers holding a
/// local JD; prefer [`vimshottari_rows`] with the UT JD the ephemeris
/// trait expects.
pub fn vimshottari_rows_local_jd_with_year<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    tz_hours: f64,
    depth: u32,
    tribhagi: bool,
    year_mode: DashaYearMode,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    if !jd_local.is_finite() {
        return Err(format!(
            "vimshottari_rows_local_jd: non-finite jd_local ({jd_local})"
        ));
    }
    vimshottari_rows_with_year(
        eph,
        jd_local - tz_hours / 24.0,
        tz_hours,
        depth,
        tribhagi,
        year_mode,
    )
}

/// [`vimshottari_rows_local_jd_with_year`] with the engine default
/// [`DashaYearMode::Sidereal`].
pub fn vimshottari_rows_local_jd<E: Ephemeris>(
    eph: &E,
    jd_local: f64,
    tz_hours: f64,
    depth: u32,
    tribhagi: bool,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    vimshottari_rows_local_jd_with_year(
        eph,
        jd_local,
        tz_hours,
        depth,
        tribhagi,
        DashaYearMode::Sidereal,
    )
}

/// Alias under the Python entry-point name, with the Rust
/// `(jd_ut, tz_hours)` argument convention of [`vimshottari_rows`].
pub fn get_dhasa_bhukthi<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    depth: u32,
    tribhagi: bool,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    vimshottari_rows(eph, jd_ut, tz_hours, depth, tribhagi)
}

/// [`get_dhasa_bhukthi`] with an explicit [`DashaYearMode`].
pub fn get_dhasa_bhukthi_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    depth: u32,
    tribhagi: bool,
    year_mode: DashaYearMode,
) -> Result<(VimshottariBalance, Vec<DashaRow>), String> {
    vimshottari_rows_with_year(eph, jd_ut, tz_hours, depth, tribhagi, year_mode)
}

// ---------------------------------------------------------------------------
// Pivot (service._pivot_periods)
// ---------------------------------------------------------------------------

/// Pivot flat rows into nested periods, mirroring
/// `service._pivot_periods(rows, depth)`:
///
/// * Rows are grouped (in first-encounter order) by the lord at the
///   current prefix position; a group's node starts at its first row's
///   start, and its `end` is `Some(next sibling group's first start)`
///   — or `None` for the last sibling, exactly mirroring Python, which
///   sets `node["end"]` only when a next sibling exists
///   (`service.py:435-438`). No end is ever fabricated from children
///   or durations.
/// * Children of a mahadasha node go to `antardashas`, children of an
///   antardasha node to `pratyantardashas`; deeper children (depth
///   &gt;= 4 rows) are dropped by this struct (Python would label them
///   `level3s` etc.).
/// * `duration_years` is `(end - start) / SIDEREAL_YEAR_DAYS` when
///   `end` is `Some`, and `None` when `end` is `None` (Python pivot
///   nodes carry no duration field at all; this derived field follows
///   the end's presence).
///
/// The `depth` argument is kept for parity with the service signature
/// but, as in Python, grouping is driven by the rows' lord tuples, so
/// any depth value pivots the rows as given. Rows with empty `lords`
/// are skipped (Python would raise; skipping is the Rust-safe
/// analogue for a pure pivot helper).
pub fn pivot_periods(rows: &[DashaRow], depth: u32) -> Vec<DashaNode> {
    let _ = depth; // see docs: grouping is driven by row lords, as in Python
    let refs: Vec<&DashaRow> = rows.iter().collect();
    pivot_level(&refs, 0, 1)
}

/// Recursive pivot; `end` is the next sibling's start JD (local tuple
/// space, as rows carry local tuples) or `None` for the last sibling.
///
/// Only the three levels represented by [`DashaNode`] (mahadasha ->
/// antardasha -> pratyantardasha) are materialised. At level 3 the
/// deeper subtrees are not built at all (only first-encounter order and
/// first row starts are collected), so pivoting deep flat rows costs
/// O(rows) instead of allocating discarded level-4+ nodes.
fn pivot_level(rows: &[&DashaRow], prefix_len: usize, level: u32) -> Vec<DashaNode> {
    // Group by lords[prefix_len], preserving first-encounter order,
    // skipping terminal rows (lords.len() == prefix_len) as Python does.
    // A hash index keeps first-encounter grouping linear; `groups` is
    // only needed while there are deeper representable levels.
    use std::collections::HashMap;
    let recurse_children = level < 3;
    let mut order: Vec<&str> = Vec::new();
    let mut first_starts: Vec<(i64, i64, i64, f64)> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut groups: Vec<Vec<&DashaRow>> = Vec::new();
    for &row in rows {
        if row.lords.len() <= prefix_len {
            continue;
        }
        let key = row.lords[prefix_len].as_str();
        if let Some(&idx) = index.get(key) {
            if recurse_children {
                groups[idx].push(row);
            }
        } else {
            let idx = order.len();
            index.insert(key, idx);
            order.push(key);
            first_starts.push(row.start);
            if recurse_children {
                groups.push(vec![row]);
            }
        }
    }

    let mut out: Vec<DashaNode> = Vec::with_capacity(order.len());
    for idx in 0..order.len() {
        let start_tuple = first_starts[idx];
        let start_jd = tuple_to_jd_local(start_tuple);

        let child_nodes = if recurse_children {
            pivot_level(&groups[idx], prefix_len + 1, level + 1)
        } else {
            Vec::new()
        };

        // Python: `nxt = next sibling start or None`; end set only if nxt.
        let end_tuple = first_starts.get(idx + 1).copied();
        let mut node = DashaNode {
            lord: order[idx].to_string(),
            start: start_tuple,
            end: end_tuple,
            duration_years: end_tuple
                .map(|e| (tuple_to_jd_local(e) - start_jd) / SIDEREAL_YEAR_DAYS),
            antardashas: Vec::new(),
            pratyantardashas: Vec::new(),
        };
        match level {
            1 => node.antardashas = child_nodes,
            2 => node.pratyantardashas = child_nodes,
            _ => {} // level >= 3 children: not built, see DashaNode docs
        }
        out.push(node);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stub ephemeris: fixed Moon longitude; Sun moves *linearly* from
    /// an anchor at the mean sidereal rate
    /// `sun_lon(jd) = anchor_lon + 360·(jd − anchor_jd)/365.256364`.
    /// Under this stub every Sun crossing coincides with mean-sidereal
    /// JD arithmetic (`start + years·365.256364`) and the resolved true
    /// year equals 365.256364, so the nominal duration/balance
    /// assertions from the mean-branch port remain valid — while the
    /// *code paths* exercised are the real solcross paths. The stub is
    /// NOT the oracle's true Sun: with the real ephemeris the same code
    /// yields seasonal-arc dates (e.g. Ujjain balance `(17,10,5)`, first
    /// MD 1989-11-06T23:42) that no linear stub can reproduce; here the
    /// linear-stub balance triple is `(17,10,4)` (see Ujjain test).
    struct StubEphemeris {
        moon_lon: f64,
        sun_anchor_lon: f64,
        sun_anchor_jd: f64,
    }
    impl StubEphemeris {
        /// Moon fixed; Sun anchored at the real Ujjain-1990 sidereal Sun
        /// longitude 256.889783 at `JD_UT`.
        fn new(moon_lon: f64) -> Self {
            StubEphemeris {
                moon_lon,
                sun_anchor_lon: 256.889783,
                sun_anchor_jd: JD_UT,
            }
        }
    }
    impl Ephemeris for StubEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                MOON_ID => Ok(self.moon_lon),
                SUN_ID => Ok((self.sun_anchor_lon
                    + 360.0 * (jd_ut - self.sun_anchor_jd) / SIDEREAL_YEAR_DAYS)
                    .rem_euclid(360.0)),
                other => Err(format!("stub: unexpected planet id {other}")),
            }
        }
    }

    struct FailingEphemeris;
    impl Ephemeris for FailingEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, _planet: u8) -> Result<f64, String> {
            Err("stub failure".to_string())
        }
    }

    /// Ujjain-1990: 01/01/1990 12:34 +5:30.
    const JD_UT: f64 = 2447892.794444; // == 2447892.7944444446 truncated
    const TZ: f64 = 5.5;
    const MOON_LON: f64 = 306.782481;

    fn ujjain(depth: u32, tribhagi: bool) -> (VimshottariBalance, Vec<DashaRow>) {
        vimshottari_rows(&StubEphemeris::new(MOON_LON), JD_UT, TZ, depth, tribhagi).unwrap()
    }

    fn assert_close(actual: f64, expected: f64, tol: f64, what: &str) {
        assert!(
            (actual - expected).abs() < tol,
            "{what}: expected {expected} +/- {tol}, got {actual}"
        );
    }

    fn assert_tuple_close(
        actual: (i64, i64, i64, f64),
        expected_ymd: (i64, i64, i64),
        expected_fh: f64,
        tol_h: f64,
        what: &str,
    ) {
        assert_eq!(
            (actual.0, actual.1, actual.2),
            expected_ymd,
            "{what} date: expected {expected_ymd:?}, got {actual:?}"
        );
        assert_close(actual.3, expected_fh, tol_h, what);
    }

    #[test]
    fn jd_tuple_conversion_known_answers() {
        // JD 2451545.0 = 2000-01-01 12:00 (local == UT here);
        // 2451544.5 = 2000-01-01 00:00.
        assert_eq!(jd_local_to_tuple(2451545.0), (2000, 1, 1, 12.0));
        assert_eq!(jd_local_to_tuple(2451544.5), (2000, 1, 1, 0.0));
        assert_close(
            tuple_to_jd_local((2000, 1, 1, 12.0)),
            2451545.0,
            1e-9,
            "tuple->jd noon",
        );
        assert_close(
            tuple_to_jd_local((2000, 1, 1, 0.0)),
            2451544.5,
            1e-9,
            "tuple->jd midnight",
        );
        // Ujjain birth: jd_local 2447893.023611111 -> (1990,1,1,12.566667)
        let t = jd_local_to_tuple(2447893.023611111);
        assert_tuple_close(t, (1990, 1, 1), 12.566667, 1e-4, "ujjain jd_local");
        // Same via jd_ut + tz helper, and via jd_ut_to_local_tuple on the
        // truncated JD_UT used in the stub tests (fh off by ~1.1e-5 h).
        let t2 = jd_ut_to_local_tuple(JD_UT, TZ);
        assert_tuple_close(t2, (1990, 1, 1), 12.566667, 1e-4, "ujjain jd_ut+tz");
        // Round-trip through both converters.
        for jd in [2447835.9160155714, 2451604.270139, 2461040.822917] {
            let back = tuple_to_jd_local(jd_local_to_tuple(jd));
            assert_close(back, jd, 1e-7, "jd round-trip");
        }
    }

    #[test]
    fn ujjain_seed_balance_and_first_mahadasha() {
        // Moon 306.782481 -> nakshatra 23 Shatabhisha, lord Rahu (18 y).
        assert_eq!(jyotish_core::nakshatra_pada(MOON_LON), (23, 1));
        let (balance, rows) = ujjain(1, false);

        assert_eq!(balance.lord, "Rahu");
        assert_eq!(balance.nakshatra_idx_0based, 23);
        // balance = 18 * (1 - (306.782481 - 306.666667)/13.333333)
        //         = 17.84365065 with the exact one_star; the brief's
        // truncated form gives 17.843653. Both within 1e-4.
        let one_star = 360.0 / 27.0;
        let expected = 18.0 * (1.0 - (MOON_LON - 23.0 * one_star) / one_star);
        assert_close(balance.balance_years, expected, 1e-9, "balance formula");
        assert_close(
            balance.balance_years,
            17.843653,
            1e-4,
            "balance vs brief value",
        );
        assert_close(
            balance.fraction_elapsed,
            (MOON_LON - 23.0 * one_star) / one_star,
            1e-12,
            "fraction_elapsed",
        );

        // Birth tuple (this is where (1990,1,1,12.566667) belongs).
        assert_tuple_close(balance.birth, (1990, 1, 1), 12.566667, 1e-4, "birth tuple");
        // Balance triple under the LINEAR stub Sun: (17, 10, 4) — the
        // stub's uniform Sun makes solcross coincide with mean-year
        // arithmetic, whose 2nd-MD-start date is 2007-11-06.
        // (Oracle true Sun: (17, 10, 5) with 2nd MD start 2007-11-07;
        // stub ≠ oracle true sun — see the ignored real-ephemeris test.)
        assert_eq!(balance.balance_ymd, (17, 10, 4));

        // Depth-1 rows: 9 lords in adhipati order from Rahu.
        assert_eq!(rows.len(), 9);
        let lords: Vec<&str> = rows.iter().map(|r| r.lords[0].as_str()).collect();
        assert_eq!(
            lords,
            ["Rahu", "Jupiter", "Saturn", "Mercury", "Ketu", "Venus", "Sun", "Moon", "Mars"]
        );
        assert!(rows.iter().all(|r| r.lords.len() == 1));

        // ORACLE SEMANTICS (parity/vimshottari_vectors.json + direct
        // oracle run): the first MD start is back-calculated BEFORE
        // birth, with the FULL 18-year duration -- not the birth tuple
        // with the balance duration. Under the linear stub Sun the
        // solcross seed start coincides with mean arithmetic:
        // (1989,11,5,9.984374) for the stub's truncated inputs
        // (full-precision Python mean-branch run: (1989,11,5,9.979431)).
        // With the REAL Sun the same code path gives the oracle
        // vector 1989-11-06T23:42 — stub tests cannot show that; see
        // the ignored real-ephemeris test.
        assert_tuple_close(
            rows[0].start,
            (1989, 11, 5),
            9.984374,
            1e-4,
            "first MD start (linear stub)",
        );
        assert_tuple_close(
            rows[0].start,
            (1989, 11, 5),
            9.979431,
            0.01,
            "first MD start vs python mean-branch",
        );
        assert_eq!(rows[0].start, balance.seed_start);
        assert_ne!(
            (rows[0].start.0, rows[0].start.1, rows[0].start.2),
            (balance.birth.0, balance.birth.1, balance.birth.2),
            "first MD start must precede birth (oracle semantics)"
        );
        assert_close(
            rows[0].duration_years.unwrap(),
            18.0,
            1e-6,
            "first MD duration is the full period",
        );
        let total: f64 = rows.iter().map(|r| r.duration_years.unwrap()).sum();
        assert_close(total, 120.0, 1e-6, "depth1 durations sum");

        // Balance end == second MD start (linear stub: 2007-11-06 00:44;
        // stub-truncated inputs: 0.733622 h; oracle true Sun: 2007-11-07).
        assert_tuple_close(
            balance.balance_date,
            (2007, 11, 6),
            0.733622,
            1e-4,
            "balance_date (stub inputs)",
        );
        assert_eq!(balance.balance_date, rows[1].start);
    }

    #[test]
    fn seed_lords_match_all_parity_vector_first_mahadashas() {
        // (moon_lon, 0-based nakshatra, first MD lord) for the 8 samples
        // in parity/panchanga_vectors.json, cross-checked against the
        // first-MD lords in parity/vimshottari_vectors.json
        // (Ujjain Rahu, Mumbai Venus, NewYork Jupiter, London Saturn,
        // Sydney Sun, Jaipur Venus, Reykjavik Saturn, Tokyo Moon).
        let samples: [(f64, usize, &str); 8] = [
            (306.782481, 23, "Rahu"),
            (254.876156, 19, "Venus"),
            (206.865613, 15, "Jupiter"),
            (334.192714, 25, "Saturn"),
            (32.387909, 2, "Sun"),
            (143.719529, 10, "Venus"),
            (335.959523, 25, "Saturn"),
            (290.687576, 21, "Moon"),
        ];
        for (moon_lon, nak_expected, lord_expected) in samples {
            assert_eq!(
                jyotish_core::nakshatra_pada(moon_lon).0,
                nak_expected,
                "nakshatra of {moon_lon}"
            );
            let (balance, rows) =
                vimshottari_rows(&StubEphemeris::new(moon_lon), JD_UT, TZ, 1, false).unwrap();
            assert_eq!(balance.lord, lord_expected, "seed lord for moon {moon_lon}");
            assert_eq!(rows[0].lords[0], lord_expected);
            // Adhipati order wraps consistently from the seed lord.
            let seed_id = PLANET_NAMES
                .iter()
                .position(|&n| n == lord_expected)
                .unwrap() as u8;
            let seed_idx = adhipati_pos_of_planet_id(seed_id) as u64;
            let adhipati = vimshottari_adhipati_ids();
            for (i, row) in rows.iter().enumerate() {
                let expect_id = adhipati[(seed_idx as usize + i) % 9];
                assert_eq!(row.lords[0], PLANET_NAMES[expect_id as usize]);
            }
        }
    }

    #[test]
    fn depth2_antardashas_nine_per_mahadasha() {
        let (_balance, rows) = ujjain(2, false);
        assert_eq!(rows.len(), 81);
        assert!(rows.iter().all(|r| r.lords.len() == 2));
        // First MD's antardashas: Rahu,Rahu then forward adhipati order.
        let first_md: Vec<&str> = rows[..9]
            .iter()
            .map(|r| r.lords[1].as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            first_md,
            ["Rahu", "Jupiter", "Saturn", "Mercury", "Ketu", "Venus", "Sun", "Moon", "Mars"]
        );
        assert!(rows[..9].iter().all(|r| r.lords[0] == "Rahu"));
        // Durations: parent_years * lord_years / 120.
        assert_close(
            rows[0].duration_years.unwrap(),
            18.0 * 18.0 / 120.0,
            1e-6,
            "Rahu/Rahu AD",
        );
        assert_close(
            rows[1].duration_years.unwrap(),
            18.0 * 16.0 / 120.0,
            1e-6,
            "Rahu/Jupiter AD",
        );
        // First AD starts at the (pre-birth) MD start; second AD starts
        // at its end (linear stub: 1992-07-18 ~14.6 h; oracle true Sun
        // 1992-07-19T00:01 — stub cannot reproduce the seasonal arc).
        assert_tuple_close(
            rows[1].start,
            (1992, 7, 18),
            14.596,
            0.05,
            "Rahu/Jupiter AD start",
        );
        let total: f64 = rows.iter().map(|r| r.duration_years.unwrap()).sum();
        assert_close(total, 120.0, 1e-6, "depth2 durations sum");
    }

    #[test]
    fn tribhagi_scales_and_repeats_cycle_verbatim() {
        // Python tribhagi: years/3 rounded to 6dp, H=40, and the outer
        // loop repeats the same 9 MD items 3 times (`_dhasa_cycles=3`).
        let (balance, rows) = ujjain(1, true);
        assert_eq!(rows.len(), 27);
        assert_eq!(balance.lord, "Rahu");
        // Balance uses the scaled period: 6 * (1 - fraction).
        let one_star = 360.0 / 27.0;
        let frac = (MOON_LON - 23.0 * one_star) / one_star;
        assert_close(
            balance.balance_years,
            6.0 * (1.0 - frac),
            1e-9,
            "tribhagi balance",
        );
        assert_close(
            balance.balance_years,
            5.947884,
            1e-4,
            "tribhagi balance value",
        );

        // Per-cycle sum <= 40 + eps (39.999999 with the rounded years);
        // all 27 returned rows sum to ~120 (3 duplicated cycles) --
        // the faithful oracle behaviour, documented in the module docs.
        let cycle_sum: f64 = rows[..9].iter().map(|r| r.duration_years.unwrap()).sum();
        assert!(cycle_sum <= 40.0 + 1e-6, "per-cycle sum {cycle_sum} > 40");
        assert_close(cycle_sum, 40.0, 1e-5, "per-cycle sum");
        let total: f64 = rows.iter().map(|r| r.duration_years.unwrap()).sum();
        assert_close(total, 120.0, 1e-5, "tribhagi total over duplicated cycles");
        // Duplication quirk: rows 9..18 and 18..27 repeat rows 0..9.
        for i in 0..9 {
            assert_eq!(rows[9 + i].lords, rows[i].lords);
            assert_eq!(rows[9 + i].start, rows[i].start);
            assert_eq!(rows[18 + i].duration_years, rows[i].duration_years);
        }
        assert_close(
            rows[0].duration_years.unwrap(),
            6.0,
            1e-6,
            "tribhagi Rahu MD = 18/3 (linear stub; oracle true-Sun value 5.999969)",
        );

        // Depth 2 tribhagi: 3 cycles x 81 rows.
        let (_b2, rows2) = ujjain(2, true);
        assert_eq!(rows2.len(), 243);
        assert_eq!(rows2[0].lords, ["Rahu", "Rahu"]);
        assert_close(
            rows2[0].duration_years.unwrap(),
            6.0 * 18.0 / 120.0,
            1e-6,
            "tribhagi Rahu/Rahu AD = 6*(18/3)/40",
        );
    }

    #[test]
    fn pivot_depth3_nesting_and_ends() {
        let (_balance, rows) = ujjain(3, false);
        assert_eq!(rows.len(), 729);
        let pivot = pivot_periods(&rows, 3);
        assert_eq!(pivot.len(), 9);
        assert_eq!(pivot[0].lord, "Rahu");
        assert_eq!(pivot[0].antardashas.len(), 9);
        assert_eq!(pivot[0].antardashas[0].lord, "Rahu");
        assert_eq!(pivot[0].antardashas[0].pratyantardashas.len(), 9);
        assert_eq!(pivot[0].antardashas[0].pratyantardashas[0].lord, "Rahu");

        // Starts follow the flat rows; non-last ends are the next
        // sibling's start (Python _pivot_periods, service.py:435-438).
        assert_eq!(pivot[0].start, rows[0].start);
        assert_eq!(pivot[0].end, Some(rows[81].start)); // second MD's first PD row
        assert_close(
            pivot[0].duration_years.unwrap(),
            18.0,
            1e-6,
            "Rahu MD pivot duration",
        );
        assert_close(
            pivot[0].antardashas[0].duration_years.unwrap(),
            2.7,
            1e-6,
            "Rahu/Rahu AD pivot duration",
        );
        assert_close(
            pivot[0].antardashas[0].pratyantardashas[0]
                .duration_years
                .unwrap(),
            18.0_f64.powi(3) / 120.0_f64.powi(2),
            1e-6,
            "Rahu/Rahu/Rahu PD pivot duration",
        );

        // Last sibling at every level: Python omits `end` (no next
        // sibling) — here end is None and duration is None, never
        // fabricated from children or row durations.
        let last = pivot.last().unwrap();
        assert_eq!(last.lord, "Mars");
        assert_eq!(last.end, None);
        assert_eq!(last.duration_years, None);
        assert_eq!(pivot[0].antardashas.last().unwrap().end, None);
        assert_eq!(
            pivot[0].antardashas[0]
                .pratyantardashas
                .last()
                .unwrap()
                .duration_years,
            None
        );

        // Depth-1 pivot: 9 leaf MD nodes, no children.
        let (_b1, rows1) = ujjain(1, false);
        let pivot1 = pivot_periods(&rows1, 1);
        assert_eq!(pivot1.len(), 9);
        assert!(pivot1
            .iter()
            .all(|n| n.antardashas.is_empty() && n.pratyantardashas.is_empty()));
        assert_eq!(pivot1[0].end, Some(rows1[1].start));
        assert_close(
            pivot1[0].duration_years.unwrap(),
            18.0,
            1e-6,
            "depth1 pivot Rahu duration",
        );
        assert_eq!(pivot1[8].end, None);
        assert_eq!(pivot1[8].duration_years, None);
    }

    #[test]
    fn pivot_last_sibling_end_is_none() {
        // Caller-built rows: first node gets end = next sibling start
        // (duration from the span); last node — single or last of many —
        // gets end None / duration None exactly as Python omits `end`,
        // regardless of any row duration present.
        let rows = vec![
            DashaRow {
                lords: vec!["Rahu".to_string()],
                start: (2000, 1, 1, 0.0),
                duration_years: Some(18.0),
            },
            DashaRow {
                lords: vec!["Jupiter".to_string()],
                start: (2018, 1, 1, 0.0),
                duration_years: None,
            },
        ];
        let pivot = pivot_periods(&rows, 1);
        assert_eq!(pivot.len(), 2);
        assert_eq!(pivot[0].end, Some((2018, 1, 1, 0.0)));
        assert!(pivot[0].duration_years.unwrap() > 17.9);
        assert_eq!(pivot[1].end, None);
        assert_eq!(pivot[1].duration_years, None);

        let single = pivot_periods(&rows[..1], 1);
        assert_eq!(single[0].end, None);
        assert_eq!(single[0].duration_years, None);
    }

    #[test]
    fn errors_for_bad_depth_jd_and_ephemeris() {
        let eph = StubEphemeris::new(MOON_LON);
        assert!(vimshottari_rows(&eph, JD_UT, TZ, 0, false).is_err());
        assert!(vimshottari_rows(&eph, JD_UT, TZ, 7, false).is_err());
        assert!(vimshottari_rows(&eph, f64::NAN, TZ, 1, false).is_err());
        assert!(vimshottari_rows(&eph, JD_UT, f64::INFINITY, 1, false).is_err());
        assert!(vimshottari_rows(&FailingEphemeris, JD_UT, TZ, 1, false).is_err());
        // Non-finite Moon longitude from a misbehaving ephemeris.
        let nan_eph = StubEphemeris::new(f64::NAN);
        assert!(vimshottari_rows(&nan_eph, JD_UT, TZ, 1, false).is_err());
    }

    #[test]
    fn local_jd_wrapper_matches_ut_entry_point() {
        let eph = StubEphemeris::new(MOON_LON);
        let jd_local = JD_UT + TZ / 24.0;
        let (b1, r1) = vimshottari_rows(&eph, JD_UT, TZ, 2, false).unwrap();
        let (b2, r2) = vimshottari_rows_local_jd(&eph, jd_local, TZ, 2, false).unwrap();
        assert_eq!(b1, b2);
        assert_eq!(r1, r2);
        let (b3, r3) = get_dhasa_bhukthi(&eph, JD_UT, TZ, 2, false).unwrap();
        assert_eq!(b1, b3);
        assert_eq!(r1, r3);
    }

    #[test]
    fn dasha_year_mode_days_and_service_spellings() {
        // Python constants: const.py:275-280 and const.py:1696-1706.
        assert_eq!(DashaYearMode::Savana360.days(), 360.0);
        assert_eq!(DashaYearMode::Tropical.days(), 365.242190);
        assert_eq!(DashaYearMode::MeanSidereal.days(), 365.256364);
        assert_eq!(DashaYearMode::Lunar.days(), 354.36707);
        assert_eq!(DashaYearMode::Sidereal.days(), 365.256363004);
        assert_eq!(DashaYearMode::default(), DashaYearMode::Sidereal);
        // Service-spelling aliases are usable as values.
        assert_eq!(
            DashaYearMode::Sidereal365_256363004,
            DashaYearMode::Sidereal
        );
        assert_eq!(DashaYearMode::Tropical365_2422, DashaYearMode::Tropical);
        assert_eq!(
            DashaYearMode::MeanSidereal365_256364,
            DashaYearMode::MeanSidereal
        );
        assert_eq!(DashaYearMode::Lunar354_36707, DashaYearMode::Lunar);

        // Hosted spellings (dots/underscores/case ignored).
        assert_eq!(
            DashaYearMode::from_service_str("Sidereal365.256363004"),
            Some(DashaYearMode::Sidereal)
        );
        assert_eq!(
            DashaYearMode::from_service_str("savana360"),
            Some(DashaYearMode::Savana360)
        );
        assert_eq!(
            DashaYearMode::from_service_str("Tropical365.2422"),
            Some(DashaYearMode::Tropical)
        );
        assert_eq!(
            DashaYearMode::from_service_str("MeanSidereal365.256364"),
            Some(DashaYearMode::MeanSidereal)
        );
        assert_eq!(DashaYearMode::from_service_str("bogus"), None);
    }

    #[test]
    fn default_year_mode_is_bit_identical_to_old_vimshottari() {
        for depth in 1..=4 {
            for tribhagi in [false, true] {
                let eph = StubEphemeris::new(MOON_LON);
                let old = vimshottari_rows(&eph, JD_UT, TZ, depth, tribhagi).unwrap();
                let new = vimshottari_rows_with_year(
                    &eph,
                    JD_UT,
                    TZ,
                    depth,
                    tribhagi,
                    DashaYearMode::default(),
                )
                .unwrap();
                assert_eq!(old, new, "depth {depth} tribhagi {tribhagi}");
            }
        }
        // Local-JD and Python-named aliases delegate identically.
        let eph = StubEphemeris::new(MOON_LON);
        let jd_local = JD_UT + TZ / 24.0;
        assert_eq!(
            vimshottari_rows_local_jd(&eph, jd_local, TZ, 3, false).unwrap(),
            vimshottari_rows_local_jd_with_year(
                &eph,
                jd_local,
                TZ,
                3,
                false,
                DashaYearMode::Sidereal
            )
            .unwrap()
        );
        assert_eq!(
            get_dhasa_bhukthi(&eph, JD_UT, TZ, 2, false).unwrap(),
            get_dhasa_bhukthi_with_year(&eph, JD_UT, TZ, 2, false, DashaYearMode::Sidereal)
                .unwrap()
        );
    }

    #[test]
    fn vimshottari_savana_and_tropical_use_year_day_counts() {
        let eph = StubEphemeris::new(MOON_LON);
        // First two depth-1 starts bracket the seed mahadasha. Python
        // advances the seed start and each end by
        // `fraction * years * days` / `years * days`
        // (drik.py:5043-5056,5195-5209), so the span is exact.
        let run = |mode| {
            let (b, r) = vimshottari_rows_with_year(&eph, JD_UT, TZ, 1, false, mode).unwrap();
            let span = tuple_to_jd_local(r[1].start) - tuple_to_jd_local(r[0].start);
            (b, r, span)
        };
        let (sid_b, sid_r, sid_span) = run(DashaYearMode::Sidereal);
        let (sav_b, sav_r, sav_span) = run(DashaYearMode::Savana360);
        let (trop_b, trop_r, trop_span) = run(DashaYearMode::Tropical);
        let (_mean_b, mean_r, mean_span) = run(DashaYearMode::MeanSidereal);
        let (_lunar_b, lunar_r, lunar_span) = run(DashaYearMode::Lunar);

        assert_close(sav_span, 18.0 * 360.0, 1e-6, "Savana seed MD span");
        assert_close(trop_span, 18.0 * 365.242190, 1e-6, "Tropical seed MD span");
        assert_close(
            mean_span,
            18.0 * 365.256364,
            1e-6,
            "MeanSidereal seed MD span",
        );
        assert_close(lunar_span, 18.0 * 354.36707, 1e-6, "Lunar seed MD span");
        // The linear stub's true sidereal year is exactly 365.256364.
        assert_close(
            sid_span,
            18.0 * SIDEREAL_YEAR_DAYS,
            1e-6,
            "Sidereal seed MD span (linear stub)",
        );
        assert_close(
            sid_span - sav_span,
            18.0 * (SIDEREAL_YEAR_DAYS - 360.0),
            1e-6,
            "Savana shortens the 18-year span by 18*(365.256364-360)",
        );

        // Durations are day-span / resolved year: exact nominal for the
        // mean/savana branches (Python `vimsottari.py:324`).
        for (rows, name) in [
            (&sid_r, "sidereal"),
            (&sav_r, "savana"),
            (&trop_r, "tropical"),
            (&mean_r, "mean sidereal"),
            (&lunar_r, "lunar"),
        ] {
            assert_close(
                rows[0].duration_years.unwrap(),
                18.0,
                1e-9,
                &format!("{name} first MD duration"),
            );
        }
        // Starts move, balance dates move with them; the balance_years
        // fraction itself is year-mode independent.
        assert_ne!(sid_r[0].start, sav_r[0].start);
        assert_ne!(sid_r[0].start, trop_r[0].start);
        assert_ne!(sid_b.balance_date, sav_b.balance_date);
        assert_ne!(sid_b.balance_date, trop_b.balance_date);
        assert_close(
            sid_b.balance_years,
            sav_b.balance_years,
            1e-12,
            "balance fraction",
        );
        assert_close(
            sid_b.balance_years,
            trop_b.balance_years,
            1e-12,
            "balance fraction",
        );
        // Depths 2-3 still sum to the full cycles because each child
        // span divides by the same mode year.
        let (_b2, sav_rows) =
            vimshottari_rows_with_year(&eph, JD_UT, TZ, 3, false, DashaYearMode::Savana360)
                .unwrap();
        let total: f64 = sav_rows.iter().map(|r| r.duration_years.unwrap()).sum();
        assert_close(total, 120.0, 1e-6, "Savana depth-3 duration sum");
    }

    #[test]
    fn sun_crossing_linear_stub_forward_backward_wrap() {
        // Linear stub: sun = 256.889783 at JD_UT, rate 360/365.256364 per day.
        let stub = StubEphemeris::new(MOON_LON);
        let rate = 360.0 / SIDEREAL_YEAR_DAYS;
        // Forward: target 10 days of arc ahead, seeded 5 days ahead.
        let target10 = 256.889783 + 10.0 * rate;
        let got = sun_crossing_jd(&stub, target10, JD_UT + 5.0, 1).unwrap();
        assert_close(got, JD_UT + 10.0, 1e-6, "forward crossing +10d");
        // Backward: last crossing at/before +20d is the same +10d crossing.
        let got_back = sun_crossing_jd(&stub, target10, JD_UT + 20.0, -1).unwrap();
        assert_close(got_back, JD_UT + 10.0, 1e-6, "backward crossing +10d");
        // Forward from after that crossing: next cycle, one linear year later.
        let got_next = sun_crossing_jd(&stub, target10, JD_UT + 11.0, 1).unwrap();
        assert_close(
            got_next,
            JD_UT + 10.0 + SIDEREAL_YEAR_DAYS,
            1e-6,
            "forward crossing next cycle",
        );
        // Wrap through 360/0: anchor Sun at 350 deg, target 10 deg is
        // 20 deg of arc ahead (~20.3 days).
        let wrap_stub = StubEphemeris {
            moon_lon: MOON_LON,
            sun_anchor_lon: 350.0,
            sun_anchor_jd: JD_UT,
        };
        let expected_wrap = JD_UT + 20.0 / rate;
        let got_wrap = sun_crossing_jd(&wrap_stub, 10.0, JD_UT, 1).unwrap();
        assert_close(got_wrap, expected_wrap, 1e-6, "wrap crossing through 0");
        // Errors: bad direction, non-finite input, failing ephemeris.
        assert!(sun_crossing_jd(&stub, target10, JD_UT, 2).is_err());
        assert!(sun_crossing_jd(&stub, f64::NAN, JD_UT, 1).is_err());
        assert!(sun_crossing_jd(&stub, target10, f64::INFINITY, 1).is_err());
        assert!(sun_crossing_jd(&FailingEphemeris, target10, JD_UT, 1).is_err());
    }

    /// Real-ephemeris sanity (opt-in): with the Swiss backend the same
    /// solcross code path must reproduce the oracle's Ujjain vectors —
    /// first MD start 1989-11-06T23:42 (NOT the linear-stub/mean-branch
    /// 1989-11-05), balance triple (17,10,5). Requires the PyJHora .se1
    /// directory via env var, e.g.
    /// `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    /// Run with: `cargo test -p jyotish-core -- --ignored --nocapture`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_ujjain_matches_oracle_vectors() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let (balance, rows) = vimshottari_rows(&eph, 2447892.7944444446, 5.5, 1, false).unwrap();
        eprintln!(
            "Ujjain first MD {} start {:?} duration {:?}; balance {:?} years, balance_ymd {:?}, balance_date {:?}",
            rows[0].lords[0],
            rows[0].start,
            rows[0].duration_years,
            balance.balance_years,
            balance.balance_ymd,
            balance.balance_date
        );
        assert_eq!(balance.lord, "Rahu");
        assert_eq!(rows[0].lords, ["Rahu"]);
        // Oracle (parity/vimshottari_vectors.json): 1989-11-06T23:42:00,
        // fractional hour 23.698072 (Python true-sidereal run).
        assert_tuple_close(
            rows[0].start,
            (1989, 11, 6),
            23.698072,
            0.01,
            "real-ephemeris first MD start vs oracle",
        );
        assert_eq!(balance.balance_ymd, (17, 10, 5));
        assert_close(balance.balance_years, 17.843653, 1e-4, "real balance_years");
        // Second MD start = oracle 2007-11-07T14:32 (fh 14.535157).
        assert_tuple_close(
            balance.balance_date,
            (2007, 11, 7),
            14.535157,
            0.01,
            "real balance_date vs oracle",
        );
    }

    /// Real-ephemeris opt-in parity check for the profile `dasha_year`
    /// modes: runs the live PyJHora oracle (`py -3.11`, `app.service`
    /// setup + raw module calls) with `const.dhasa_year_duration_default`
    /// set to the Python enum matching each Rust mode, then compares
    /// Vimshottari and Ashtottari (one graha family) depth-1 starts and
    /// durations.
    ///
    /// PyJHora's `setup_profile` only echoes `dasha_year`
    /// (`app/service.py:91,110`), so the oracle script sets
    /// `const.dhasa_year_duration_default` explicitly; this is the
    /// behaviour the Rust profile mode mirrors.
    ///
    /// Run with:
    /// `$env:JHORA_EPHE_DIR = "D:\Astrology\PyJHora-HF-Space\jhora\data\ephe"; cargo test -p jyotish-dashas -- --ignored --nocapture`
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR and py -3.11 with PyJHora + pyswisseph"]
    fn real_ephemeris_year_modes_match_live_python_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        // Ujjain-1990 01/01 12:34 +5:30, the standard parity sample.
        let jd_ut = 2447892.7944444446_f64;
        let tz = 5.5_f64;

        for (mode, py_mode) in [
            (DashaYearMode::Savana360, "SAVANA_YEAR"),
            (DashaYearMode::Tropical, "MEAN_TROPICAL_YEAR"),
        ] {
            let Some(oracle) = run_python_year_oracle(py_mode) else {
                eprintln!("skipping: live Python oracle unavailable");
                return;
            };

            let (_, vim_rows) =
                vimshottari_rows_with_year(&eph, jd_ut, tz, 1, false, mode).unwrap();
            let (vh, vd) = compare_live_rows(&vim_rows, &oracle.vim, "{py_mode} vimshottari", 2e-4);
            eprintln!("{py_mode} vimshottari: max |start hour| diff = {vh:.6} h, max |duration| diff = {vd:.9} y");

            let (_, asht_rows) =
                graha_dasha_rows_with_year(&eph, jd_ut, tz, "ashtottari", 1, mode).unwrap();
            let (ah, ad) =
                compare_live_rows(&asht_rows, &oracle.ashtottari, "{py_mode} ashtottari", 1e-6);
            eprintln!("{py_mode} ashtottari: max |start hour| diff = {ah:.6} h, max |duration| diff = {ad:.9} y");
        }
    }

    /// One oracle row parsed from the live Python output.
    struct OracleRow {
        lord_id: usize,
        start: (i64, i64, i64, f64),
        duration: f64,
    }

    struct OracleRows {
        vim: Vec<OracleRow>,
        ashtottari: Vec<OracleRow>,
    }

    fn run_python_year_oracle(mode: &str) -> Option<OracleRows> {
        const SCRIPT: &str = r#"
import contextlib, io, os, sys
sys.path.insert(0, os.environ.get("PYJHORA_DIR", r"D:\Astrology\PyJHora-HF-Space"))
import app.service as service
from jhora import const

birth = {"date": "01/01/1990", "time": "12:34:00", "lat": 28.6139,
         "lon": 77.209, "timezone_offset_hours": 5.5, "city": "Ujjain"}
profile = {"ayanamsa": "Lahiri", "node_type": "Mean",
           "house_system": "WholeSign", "dasha_year": "Sidereal365.256363004"}
mode = sys.argv[1]
with contextlib.redirect_stdout(io.StringIO()):
    service.setup_profile(profile)
    const.dhasa_year_duration_default = getattr(const.DHASA_YEAR_DURATION, mode)
    dob, tob, place, jd_local, jd_ut, tz = service._birth_context(birth)
    from jhora.horoscope.dhasa.graha import ashtottari, vimsottari
    _, vrows = vimsottari.get_dhasa_bhukthi(jd_local, place, dhasa_level_index=1)
    arows = ashtottari.get_dhasa_bhukthi(jd_local, place, dhasa_level_index=1)
print("===ORACLE===")
for tag, rows in (("VIM", vrows), ("ASHT", arows)):
    for r in rows:
        lord = r[0][0] if isinstance(r[0], (list, tuple)) else r[0]
        y, m, d, fh = r[1]
        print(f"{tag}|{int(lord)}|{y}|{m}|{d}|{fh}|{r[2]}")
"#;

        let python = std::env::var("PYTHON").unwrap_or_else(|_| "py".to_string());
        let mut cmd = std::process::Command::new(&python);
        if python.eq_ignore_ascii_case("py") {
            cmd.arg("-3.11");
        }
        let output = match cmd.arg("-c").arg(SCRIPT).arg(mode).output() {
            Ok(o) => o,
            Err(e) => {
                eprintln!("skip: cannot run Python oracle ({python}): {e}");
                return None;
            }
        };
        if !output.status.success() {
            eprintln!(
                "skip: Python oracle failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let payload = stdout
            .split("===ORACLE===")
            .nth(1)
            .unwrap_or_else(|| panic!("oracle marker missing; stdout:\n{stdout}"));
        let mut vim = Vec::new();
        let mut ashtottari = Vec::new();
        for line in payload.lines() {
            let parts: Vec<&str> = line.trim().split('|').collect();
            if parts.len() != 7 || (parts[0] != "VIM" && parts[0] != "ASHT") {
                continue;
            }
            let row = OracleRow {
                lord_id: parts[1].parse().unwrap(),
                start: (
                    parts[2].parse().unwrap(),
                    parts[3].parse().unwrap(),
                    parts[4].parse().unwrap(),
                    parts[5].parse().unwrap(),
                ),
                duration: parts[6].parse().unwrap(),
            };
            if parts[0] == "VIM" {
                vim.push(row);
            } else {
                ashtottari.push(row);
            }
        }
        assert!(!vim.is_empty(), "oracle returned no Vimshottari rows");
        assert!(!ashtottari.is_empty(), "oracle returned no Ashtottari rows");
        Some(OracleRows { vim, ashtottari })
    }

    fn compare_live_rows(
        actual: &[DashaRow],
        oracle: &[OracleRow],
        what: &str,
        dur_tol: f64,
    ) -> (f64, f64) {
        assert_eq!(actual.len(), oracle.len(), "{what}: row count");
        let mut max_hour_diff: f64 = 0.0;
        let mut max_dur_diff: f64 = 0.0;
        for (idx, (row, exp)) in actual.iter().zip(oracle.iter()).enumerate() {
            assert_eq!(
                row.lords[0], PLANET_NAMES[exp.lord_id],
                "{what}: row {idx} lord"
            );
            assert_eq!(
                (row.start.0, row.start.1, row.start.2),
                (exp.start.0, exp.start.1, exp.start.2),
                "{what}: row {idx} start date"
            );
            let hour_diff = (row.start.3 - exp.start.3).abs();
            max_hour_diff = max_hour_diff.max(hour_diff);
            assert!(
                hour_diff <= 0.02,
                "{what}: row {idx} start hour diff {} h",
                row.start.3 - exp.start.3
            );
            let dur = row.duration_years.unwrap();
            let dur_diff = (dur - exp.duration).abs();
            max_dur_diff = max_dur_diff.max(dur_diff);
            assert!(
                dur_diff <= dur_tol,
                "{what}: row {idx} duration diff {} y",
                dur - exp.duration
            );
        }
        (max_hour_diff, max_dur_diff)
    }

    #[test]
    fn depth6_row_counts_and_lord_chain() {
        let (_b, rows) = ujjain(6, false);
        assert_eq!(rows.len(), 9_usize.pow(6));
        assert_eq!(rows[0].lords.len(), 6);
        assert!(rows[0].lords.iter().all(|l| l == "Rahu"));
        // Last row chains forward from Mars (last MD lord).
        assert_eq!(rows.last().unwrap().lords[0], "Mars");
        let total: f64 = rows.iter().map(|r| r.duration_years.unwrap()).sum();
        assert_close(
            total,
            120.0,
            1e-3,
            "depth6 total duration (fp accumulation)",
        );
    }

    #[test]
    fn depth4_option6_applies_start_shift_and_reverse_at_every_level() {
        // Independent pure-Python helper logic over the same linear-Sun
        // model as StubEphemeris (Sun +360/365.256364 deg/day, fixed Moon
        // 306.782481 -> Rahu seed): first 12 rows for option 6.
        // Option 6: _start_and_dir shifts start lord -1 and reverses
        // direction at each parent, e.g. Rahu -> Mars -> Moon -> Sun.
        let expected: [([u8; 4], (i64, i64, i64, f64), f64); 12] = [
            ([7, 2, 1, 0], (1989, 11, 5, 9.984373714774847), 0.004375000000000047),
            ([7, 2, 1, 5], (1989, 11, 7, 0.33629193529486656), 0.01458333333333349),
            ([7, 2, 1, 8], (1989, 11, 12, 8.176019333302975), 0.005104166666666721),
            ([7, 2, 1, 3], (1989, 11, 14, 4.9199239276349545), 0.012395833333333465),
            ([7, 2, 1, 6], (1989, 11, 18, 17.583692215383053), 0.013854166666666815),
            ([7, 2, 1, 4], (1989, 11, 23, 19.03143325075507), 0.011666666666666792),
            ([7, 2, 1, 7], (1989, 11, 28, 1.3032151758670807), 0.01312500000000014),
            ([7, 2, 1, 2], (1989, 12, 2, 20.35896983742714), 0.005104166666666721),
            ([7, 2, 1, 1], (1989, 12, 4, 17.10287443175912), 0.007291666666666745),
            ([7, 2, 0, 5], (1989, 12, 7, 9.022738113999367), 0.008750000000000095),
            ([7, 2, 0, 8], (1989, 12, 10, 13.726574555039406), 0.0030625000000000335),
            ([7, 2, 0, 3], (1989, 12, 11, 16.57291730493307), 0.007437500000000081),
        ];
        let eph = StubEphemeris::new(MOON_LON);
        let (_bal, rows) = vimshottari_rows_with_options(
            &eph,
            JD_UT,
            TZ,
            None,
            4,
            false,
            DashaYearMode::Sidereal,
            DEFAULT_SEED_STAR,
            6,
        )
        .unwrap();
        assert_eq!(rows.len(), 9_usize.pow(4));
        for (i, &(ids, start, dur)) in expected.iter().enumerate() {
            let row = &rows[i];
            let got_ids: Vec<u8> = row
                .lords
                .iter()
                .map(|name| {
                    PLANET_NAMES
                        .iter()
                        .position(|&n| n == name)
                        .unwrap() as u8
                })
                .collect();
            assert_eq!(got_ids, ids, "row {i} lords");
            assert_eq!(
                (row.start.0, row.start.1, row.start.2),
                (start.0, start.1, start.2),
                "row {i} date"
            );
            assert_close(row.start.3, start.3, 1e-3, "row {i} start hour");
            assert_close(
                row.duration_years.unwrap(),
                dur,
                1e-6,
                "row {i} duration",
            );
        }
        let last = rows.last().unwrap();
        assert_eq!(last.lords, ["Mars", "Mars", "Mars", "Mars"]);
        assert_tuple_close(last.start, (2109, 11, 6), 16.13240857422352, 0.05, "option6 last row");

        // Option 1 remains forward from the parent at every level.
        let (_b1, rows1) = vimshottari_rows(&eph, JD_UT, TZ, 4, false).unwrap();
        assert_eq!(rows1[0].lords, ["Rahu", "Rahu", "Rahu", "Rahu"]);
        assert_eq!(rows1[9].lords, ["Rahu", "Rahu", "Jupiter", "Jupiter"]);
        assert_eq!(rows1[81].lords, ["Rahu", "Jupiter", "Jupiter", "Jupiter"]);

        // Pivot of depth-4 rows materialises only the 3 represented levels
        // and never builds level-4 children.
        let pivot = pivot_periods(&rows, 4);
        assert_eq!(pivot.len(), 9);
        let pd_count: usize = pivot
            .iter()
            .map(|md| {
                md.antardashas
                    .iter()
                    .map(|ad| ad.pratyantardashas.len())
                    .sum::<usize>()
            })
            .sum();
        assert_eq!(pd_count, 9 * 9 * 9);
        assert!(pivot.iter().all(|md| {
            md.antardashas.iter().all(|ad| {
                ad.pratyantardashas.iter().all(|pd| {
                    pd.antardashas.is_empty() && pd.pratyantardashas.is_empty()
                })
            })
        }));
    }

    #[test]
    fn exact_seed_tables_and_constants_match_authoritative_maps() {
        let adhipati = vimshottari_adhipati_ids();
        assert_eq!(adhipati, VIMSOTTARI_ADHIPATI_IDS);
        let years = vimshottari_years_by_planet_id();
        assert_eq!(years, VIMSOTTARI_YEARS_BY_PLANET_ID);
        for pos in 0..9u64 {
            let id = jyotish_core::exact_dasha::lord_id_of_pos(pos);
            assert_eq!(adhipati[pos as usize], id as u8);
            assert_eq!(
                years[id as usize],
                jyotish_core::exact_dasha::md_years_milli(pos) as f64 / 1000.0
            );
            assert_eq!(adhipati_pos_of_planet_id(id as u8) as u64, pos);
        }
        for nak in 0..27usize {
            let expected = jyotish_core::exact_dasha::lord_id_of_nak(nak as u64) as u8;
            assert_eq!(vimshottari_lord_id_for_nakshatra(nak), expected);
            assert_eq!(
                vimshottari_lord_id_for_nakshatra_seed(nak, DEFAULT_SEED_STAR),
                expected
            );
            assert_eq!(
                expected,
                VIMSOTTARI_ADHIPATI_IDS
                    [jyotish_core::exact_dasha::lord_pos_of_nak(nak as u64) as usize]
            );
        }
        for seed_star in 1..=27usize {
            for nak in 0..27usize {
                let idx = (nak as i64 - seed_star as i64 + 3).rem_euclid(9) as u64;
                let expected = jyotish_core::exact_dasha::lord_id_of_pos(idx) as u8;
                assert_eq!(
                    vimshottari_lord_id_for_nakshatra_seed(nak, seed_star),
                    expected,
                    "nak={nak} seed_star={seed_star}"
                );
            }
        }
    }

    #[test]
    fn antardhasa_option_orderings_match_exact_positions() {
        let eph = StubEphemeris::new(MOON_LON);
        for opt in 1..=6u8 {
            let (balance, rows) = vimshottari_rows_with_options(
                &eph,
                JD_UT,
                TZ,
                None,
                2,
                false,
                DashaYearMode::Sidereal,
                DEFAULT_SEED_STAR,
                opt,
            )
            .unwrap();
            let seed_id = vimshottari_lord_id_for_nakshatra(balance.nakshatra_idx_0based);
            let seed_pos = adhipati_pos_of_planet_id(seed_id) as u64;
            assert_eq!(rows.len(), 81);
            for i in 0..9u64 {
                let pos = jyotish_core::exact_dasha::antardhasa_pos(opt as u64, seed_pos, i);
                let expected_id = jyotish_core::exact_dasha::lord_id_of_pos(pos) as usize;
                assert_eq!(
                    rows[i as usize].lords[1], PLANET_NAMES[expected_id],
                    "opt={opt} child {i}"
                );
            }
        }
    }

    #[test]
    fn balance_ymd_matches_exact_dates_and_historical_reference() {
        fn reference(days: i64) -> (i64, i64, i64) {
            let mut rem = days as f64;
            let years = rem.div_euclid(SIDEREAL_YEAR_DAYS) as i64;
            rem -= years as f64 * SIDEREAL_YEAR_DAYS;
            let months = rem.div_euclid(SIDEREAL_YEAR_DAYS / 12.0) as i64;
            rem -= months as f64 * (SIDEREAL_YEAR_DAYS / 12.0);
            (years, months, rem.round_ties_even() as i64)
        }
        // Sample the first 100k days (~274 years) after 1990-01-01,
        // including leap/century boundaries.
        for offset in (0..=100_000i64).step_by(7) {
            let (y, m, d, _) = jd_local_to_tuple(2_447_892.5 + offset as f64);
            let got = panchanga_date_diff((1990, 1, 1), (y, m, d));
            let exact = jyotish_core::exact::balance_ymd_exact(
                1990, 1, 1, y as u64, m as u64, d as u64,
            );
            assert_eq!(
                got,
                (exact.0 as i64, exact.1 as i64, exact.2 as i64),
                "offset={offset} date={y}-{m}-{d}"
            );
            assert_eq!(got, reference(offset), "offset={offset} reference");
        }
        // Reverse-ordered dates keep the historical signed f64 path.
        assert_eq!(
            panchanga_date_diff((1990, 1, 2), (1990, 1, 1)),
            reference(-1)
        );
    }

    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_depth4_option6_delhi_ujjain_matches_pyjhora() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        // Delhi-1990 and Ujjain-1990 share 01/01/1990 12:34 +5:30, hence
        // the same birth JD and local Vimshottari rows (place does not
        // enter the true-sidereal Vimshottari path).
        let jd_ut = 2447892.7944444446_f64;
        let tz = 5.5_f64;
        let expected: [(usize, [u8; 4], (i64, i64, i64, f64), f64); 16] = [
            (0, [7, 2, 1, 0], (1989, 11, 6, 23.698071889579), 0.004374976560943135),
            (1, [7, 2, 1, 5], (1989, 11, 8, 13.361665718257), 0.014583255203143783),
            (2, [7, 2, 1, 8], (1989, 11, 13, 18.731257081032), 0.005104139321100324),
            (3, [7, 2, 1, 3], (1989, 11, 15, 14.541845094413), 0.012395766922672215),
            (4, [7, 2, 1, 6], (1989, 11, 20, 0.774878259748), 0.013854092442986594),
            (5, [7, 2, 1, 4], (1989, 11, 24, 23.236336894333), 0.011666604162515026),
            (6, [7, 2, 1, 7], (1989, 11, 29, 2.800659488887), 0.013124929682829405),
            (7, [7, 2, 1, 2], (1989, 12, 3, 18.646493140608), 0.005104139321100324),
            (8, [7, 2, 1, 1], (1989, 12, 5, 14.106175124645), 0.0072916276015718914),
            (9, [7, 2, 0, 5], (1989, 12, 8, 4.163771890104), 0.00874995312188627),
            (10, [7, 2, 0, 8], (1989, 12, 11, 6.593527358025), 0.0030624835926601948),
            (11, [7, 2, 0, 3], (1989, 12, 12, 8.63336994499), 0.0074374601536033305),
            (80, [7, 2, 2, 2], (1990, 11, 23, 20.059115801007), 0.003572897524770227),
            (81, [7, 1, 0, 5], (1990, 11, 25, 2.592813782394), 0.0124999330312661),
            (728, [7, 7, 7, 7], (2007, 10, 16, 15.478636611253), 0.06074967453195325),
            (6560, [2, 2, 2, 2], (2112, 11, 8, 0.188157644123), 0.0013894571172968948),
        ];
        for (label, place) in [
            ("Delhi-1990", (28.6139, 77.209)),
            ("Ujjain-1990", (23.1765, 75.7885)),
        ] {
            let (bal, rows) = vimshottari_rows_with_options(
                &eph,
                jd_ut,
                tz,
                Some(place),
                4,
                false,
                DashaYearMode::Sidereal,
                DEFAULT_SEED_STAR,
                6,
            )
            .unwrap();
            assert_eq!(bal.balance_ymd, (17, 10, 5), "{label} balance");
            assert_eq!(rows.len(), 6561, "{label} row count");
            for &(idx, ids, start, dur) in &expected {
                let row = &rows[idx];
                assert_eq!(
                    row.lords,
                    ids.iter()
                        .map(|&id| PLANET_NAMES[id as usize].to_string())
                        .collect::<Vec<_>>(),
                    "{label} row {idx} lords"
                );
                assert_eq!(
                    (row.start.0, row.start.1, row.start.2),
                    (start.0, start.1, start.2),
                    "{label} row {idx} date"
                );
                assert!(
                    (row.start.3 - start.3).abs() <= 0.02,
                    "{label} row {idx} start hour {} vs {}",
                    row.start.3,
                    start.3
                );
                let got_dur = row.duration_years.unwrap();
                assert!(
                    (got_dur - dur).abs() <= 1e-6,
                    "{label} row {idx} duration {got_dur} vs {dur}"
                );
            }
        }
    }
}
