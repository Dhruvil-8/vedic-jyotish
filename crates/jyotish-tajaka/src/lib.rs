// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tajaka annual (varsha-pravesh) charts, sahams and Tajaka yogas.
//!
//! Parity port of PyJHora `jhora/horoscope/transit/tajaka.py`,
//! `jhora/horoscope/transit/saham.py` and
//! `jhora/horoscope/transit/tajaka_yoga.py`, rewired onto the
//! [`jyotish_ephem::Ephemeris`] trait (sidereal longitudes, planet ids
//! 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu — the trait's Rahu is the *mean*
//! node and Ketu is Rahu+180, mirroring the service's Mean profile;
//! the service additionally forces `retrograde: true` for both nodes,
//! mirrored here).
//!
//! # Service-parity notes (oracle quirks preserved)
//!
//! * **Inclusive year counting** (`app/service.py` `tajaka_annual`):
//!   `years_from_birth = target_year - birth_year + 1` is passed to both
//!   `tajaka.annual_chart(..., years=years)` and
//!   `tajaka.lord_of_the_year(..., years)`. `target_year == birth_year`
//!   (years = 1) is the birth moment itself; `target_year < birth_year`
//!   is an error (`"target_year must be after birth year"`).
//! * **Pravesh search**: oracle `drik.next_solar_date` fast-paths
//!   years=1 to the birth JD, otherwise guesses
//!   `birth + (years-1) * tropical_year` (365.242190 d) and refines by
//!   day-stepping + Lagrange interpolation (`__next_solar_jd`) to the
//!   instant the sidereal Sun returns to its natal longitude. Per the
//!   porting brief this crate instead uses
//!   [`jyotish_core::sun_crossing_jd`] (the trait analogue of
//!   `swe.solcross_ut`): first forward crossing of the natal Sun
//!   longitude at/after `birth + (years-1)*365.242190 - 20 d` (the 20 d
//!   margin only guards the approximate guess overshooting the true
//!   crossing; the previous crossing is ~365 d earlier). The result is
//!   **not clamped to the target calendar year** — a 31-Dec birth's
//!   next-year pravesh legitimately lands on 1 Jan of the following
//!   year (Sydney-2025 -> 2026 vector spills to 2027-01-01).
//! * **Pravesh edge cases (audited against `drik.py:2458-2552`)**:
//!   (a) *Mesha wrap defect — not replicated*: when the natal Sun
//!   longitude falls in roughly the first 0.8° after 0° and the
//!   day-step phase aligns badly, the oracle's `__next_solar_jd`
//!   Lagrange interpolation over solar longitudes wrapping
//!   360°→0° (`inverse_lagrange` on non-monotonic samples anchored
//!   at the previous day's sunrise) returns a pravesh up to 52.5 h
//!   away from the true crossing (measured 1990-04-14 18:00 Delhi:
//!   oracle −52.49 h vs `solcross_ut` TRUEPOS truth; 12:00: −27.48 h;
//!   06:00: −2.40 h). This crate returns the exact crossing in
//!   those cases (pinned by tests); replicating the interpolation
//!   garbage would also endanger the standard samples' exactness.
//!   (b) *Perihelion window*: the oracle's 1°-wide acceptance window
//!   with 1-day steps could in principle be jumped over when the
//!   Sun moves >1°/day near perihelion, delaying its result by a
//!   year; no skip occurred in a 20-case January sweep, and the
//!   signed-delta bisection used here is structurally immune.
//!   (c) *Backward pravesh*: neither the service (years ≥ 1) nor
//!   this crate supports a previous-year pravesh — requests error.
//!   (d) *Polar latitudes*: the oracle raises from `swe.houses_ex`
//!   (and its `sunrise()` call) near the poles; this crate's
//!   geometric lagna/altitude formulas stay finite (the lagna is
//!   ill-conditioned there by nature) — a documented divergence
//!   in favour of returning a value.
//! * **Lord of the year** (`tajaka.lord_of_the_year`): the oracle
//!   evaluates its candidate chart at `birth + years_from_birth *
//!   sidereal_year` (365.256364 d) — *not* at the pravesh crossing —
//!   because the service passes the same inclusive `years` value to
//!   both calls. This crate mirrors that evaluation JD exactly
//!   ([`TajakaChart::lord_chart_jd_ut`]). Two further oracle behaviours
//!   are preserved literally and flagged at their sites: the
//!   pancha-vargeeya fallback returns `pvbc.index(pvb_max)` (the
//!   *position* in the candidate list, not the candidate planet id),
//!   and a candidate of Rahu(7)/Ketu(8) reaching that fallback raises
//!   the oracle's `KeyError: 8`-class failure (the PVB dict only has
//!   keys 0..=6), surfaced here as `Err("KeyError: N")` and, inside
//!   [`annual_chart_at_place`], captured in
//!   [`TajakaChart::lord_of_year_error`] exactly as the service
//!   captures `lord_of_the_year_error` without failing the chart.
//! * **Sahams are ported from `saham.py` directly**, not from the
//!   service wrapper: `service.tajaka_annual` calls each
//!   `saham.<name>_saham(positions)` although the `saham.py`
//!   functions take `(jd_at_dob, place)`, so every call raises, is
//!   swallowed, and the hosted API returns `sahams = {}` (see
//!   `parity/tajaka_vectors.json`). The verifier targets direct
//!   `saham.py` oracle calls; this crate's [`sahams`] module ports
//!   those formulas over explicit positions + a day/night flag.
//! * **Yogas**: [`yoga::TajakaYogas::service_view`] renders detections
//!   exactly as `service.py` builds its `yogas_detected` dict,
//!   including its mapping quirks (ithasala type through `PLANETS`,
//!   kamboola's always-truthy tuple, nakta/yamaya one-level flatten,
//!   manahoo's third element being a *sign index*). Service artefacts
//!   reproduced in the view only: `duhphali_kutta` is omitted (the
//!   service calls it with the wrong arity and swallows the
//!   `TypeError`), `radda` is omitted (the oracle getter references
//!   the unimported `charts` module and always `NameError`s, likewise
//!   swallowed), and `ishkavala`/`induvara` are omitted (the service's
//!   planet→house dict lacks the `'L'` key they index). The typed
//!   fields still carry the faithfully-ported results.
//!
//! # Lagna longitude (forced deviation, documented)
//!
//! The [`Ephemeris`] trait has no ascendant query and an ascendant is
//! undefined without the birthplace, so the primary entry points
//! ([`annual_chart_at_place`], [`tajaka_annual`],
//! [`lord_of_the_year`]) take `lat_deg`/`lon_deg` explicitly (PyJHora's
//! `annual_chart(jd, place, ...)` likewise takes a Place). The
//! sidereal lagna is computed from *apparent* sidereal time
//! (GMST + equation of equinoxes from a truncated IAU1980 nutation
//! series) and apparent obliquity, reduced by a Swiss-consistent
//! Lahiri ayanamsa (linear + Δψ + quadratic anchor correction;
//! see [`lahiri_ayanamsa_deg`]); this assumes a Lahiri-profile
//! ephemeris backend (the parity default). Measured error vs the
//! oracle annual lagnae is ≤ 0.0003° on the six parity samples,
//! down from ≤ 0.0077° for the previous mean-GMST +
//! linear-ayanamsa model (tests). The brief-signature
//! [`annual_chart`] (the brief signature, without place)
//! resolves the lagna from ephemeris planet 9 when the backend/stub
//! supports it (the `jyotish-core` graha-dasha precedent) and errors
//! otherwise, directing callers to the place-based entry point.
//!
//! # Muntha
//!
//! The exposed [`TajakaChart::muntha_sign`] is the classical Varshaphala
//! Muntha: `(natal_lagna_sign + completed_years) % 12`, where
//! `completed_years = target_year - birth_year`. PyJHora's
//! `_get_lord_candidates` instead calls `muntha_house(annual_asc_sign,
//! inclusive_years)`; that call-site quirk is retained internally only
//! for `lord_of_the_year` parity ([`lord_from_chart`]).

pub mod saham;
pub mod yoga;

use jyotish_core::{house_from, jd_ut_to_local_tuple, sign_of_longitude, sun_crossing_jd};
use jyotish_ephem::Ephemeris;

pub use jyotish_dashas::PLANET_NAMES;
pub use saham::sahams;
pub use yoga::tajaka_yogas;

/// Shortest planet name list alias matching `service.PLANETS`.
pub const PLANETS: [&str; 9] = PLANET_NAMES;

/// `const.tropical_year = 365.242190` — oracle pravesh-guess step
/// (seed placement only; the crossing itself is exact).
pub const TROPICAL_YEAR_DAYS: f64 = 365.242190;

/// `const.sidereal_year = 365.256364` — lord-chart evaluation step
/// (`tajaka.year_value`). Same value as
/// `jyotish_dashas::SIDEREAL_YEAR_DAYS`.
pub const SIDEREAL_YEAR_DAYS: f64 = 365.256364;

/// Fixed J2000 obliquity (deg), mirrored from
/// `jyotish-panchanga` (`OBLIQUITY_DEG`). Retained for API
/// compatibility; lagna/sun-altitude geometry now uses
/// [`apparent_obliquity_deg`] (mean polynomial + Δε, which differs
/// from this constant by up to ~0.004° over 1990–2030).
pub const OBLIQUITY_DEG: f64 = 23.4392811;

/// Default sign owners (`const._house_owners_list`, equal to the
/// owner column of [`HOUSE_STRENGTHS`]): Ar..Pi -> Mars, Venus,
/// Mercury, Moon, Sun, Mercury, Venus, Mars, Jupiter, Saturn, Saturn,
/// Jupiter. Scorpio/Aquarius are resolved through the stronger-planet
/// rules in [`house_owner`] (the `_get_lord_candidates` path), *not*
/// through this default; saham formulas use this table directly
/// (`use_default_house_owner_for_saham_calculation == True`).
pub(crate) const HOUSE_OWNERS: [u8; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// `const.house_strengths_of_planets[p][sign]` (5 owner, 4 exalted,
/// 3 friend, 2 neutral, 1 enemy, 0 debilitated), rows Sun..Ketu.
pub(crate) const HOUSE_STRENGTHS: [[i32; 12]; 9] = [
    [4, 1, 2, 2, 5, 2, 0, 3, 3, 1, 1, 3], // Sun
    [2, 4, 3, 5, 3, 3, 2, 0, 2, 2, 2, 2], // Moon
    [5, 2, 1, 0, 3, 1, 2, 5, 3, 4, 2, 3], // Mars
    [2, 3, 5, 1, 3, 5, 3, 2, 2, 2, 2, 0], // Mercury
    [3, 1, 1, 4, 3, 1, 1, 3, 5, 0, 2, 5], // Jupiter
    [2, 5, 3, 1, 1, 0, 5, 2, 3, 3, 3, 4], // Venus
    [0, 3, 3, 1, 1, 3, 4, 1, 2, 5, 5, 2], // Saturn
    [1, 4, 4, 1, 1, 3, 3, 0, 0, 3, 1, 3], // Rahu
    [1, 0, 0, 1, 1, 3, 3, 4, 4, 3, 1, 3], // Ketu
];

/// Neptune-free relation table `const.planet_relations` (3 friend,
/// 2 neutral, 1 enemy); used only to derive the hadda friendly/enemy
/// sets exactly as `const.py` derives them.
pub(crate) const PLANET_RELATIONS: [[i32; 9]; 9] = [
    [5, 3, 3, 2, 3, 1, 1, 1, 2],
    [3, 5, 2, 3, 2, 2, 2, 2, 2],
    [3, 3, 5, 1, 3, 2, 2, 2, 2],
    [3, 1, 2, 5, 2, 3, 2, 2, 1],
    [3, 3, 3, 1, 5, 1, 2, 1, 2],
    [1, 1, 2, 3, 2, 5, 3, 3, 2],
    [1, 1, 1, 3, 2, 3, 5, 3, 1],
    [1, 1, 1, 2, 2, 3, 3, 5, 2],
    [3, 2, 3, 2, 2, 1, 1, 2, 5],
];

/// `const.order_of_planets_by_speed` (slowest first; larger index =
/// faster). Used by `both_planets_approaching` and duhphali-kutta.
pub(crate) const ORDER_BY_SPEED: [u8; 9] = [6, 7, 8, 4, 2, 0, 5, 3, 1];

/// `const.deeptaamsa_of_planets` for Sun..Saturn.
pub(crate) const DEEPTAAMSA: [f64; 7] = [15.0, 12.0, 8.0, 7.0, 9.0, 7.0, 9.0];

/// `const.tri_rasi_daytime_lords` / `tri_rasi_nighttime_lords`.
pub(crate) const TRI_RASI_DAYTIME_LORDS: [u8; 12] = [0, 5, 6, 5, 4, 1, 3, 2, 6, 2, 4, 1];
pub(crate) const TRI_RASI_NIGHTTIME_LORDS: [u8; 12] = [4, 1, 3, 2, 0, 5, 6, 5, 6, 2, 4, 1];

/// Classical Surya Siddhanta combustion orbs (degrees) for
/// Moon, Mars, Mercury, Jupiter, Venus, Saturn (indexed by
/// `planet - 1`, i.e. engine planet IDs 1..=6). Jupiter is 11° and
/// Venus 10° (PyJHora's constants had these two swapped).
pub(crate) const COMBUSTION_RANGE: [f64; 6] = [12.0, 17.0, 14.0, 11.0, 10.0, 15.0];
/// `const.combustion_range_of_planets_from_sun_while_in_retrogade`
/// for Moon, Mars, Mercury, Jupiter, Venus, Saturn. The Moon entry is
/// unused: the Moon is never retrograde and always uses 12°.
pub(crate) const COMBUSTION_RANGE_RETRO: [f64; 6] = [12.0, 8.0, 12.0, 11.0, 8.0, 16.0];

/// `const.planets_retrograde_limits_from_sun` (absolute-degree window
/// offsets from the Sun) for planets 2..=6.
pub(crate) fn retrograde_limits_from_sun(planet: u8) -> (f64, f64) {
    match planet {
        2 => (164.0, 196.0),
        3 => (144.0, 216.0),
        4 => (130.0, 230.0),
        5 => (163.0, 197.0),
        _ => (115.0, 245.0), // 6 Saturn; callers only pass 2..=6
    }
}

/// `const.planet_deep_exaltation_longitudes` for Sun..Saturn.
pub(crate) const DEEP_EXALTATION_LONS: [f64; 7] = [10.0, 33.0, 298.0, 165.0, 95.0, 357.0, 200.0];

/// `const.hadda_lords[sign]`: (hadda lord planet, max degree-in-sign)
/// segments in order. The Aquarius last segment max is corrected from
/// the oracle typo 50.0 to 30.0 (degrees in sign never exceed 30);
/// it only matters for degrees >50 in-sign, which cannot occur, so
/// behaviour is identical either way.
pub(crate) const HADDA_LORDS: [[(u8, f64); 5]; 12] = [
    [(4, 6.0), (5, 12.0), (3, 20.0), (2, 25.0), (6, 30.0)],
    [(5, 8.0), (3, 14.0), (5, 22.0), (6, 27.0), (2, 30.0)],
    [(3, 6.0), (5, 12.0), (4, 17.0), (2, 24.0), (6, 30.0)],
    [(2, 7.0), (5, 13.0), (3, 19.0), (4, 26.0), (6, 30.0)],
    [(4, 6.0), (5, 11.0), (6, 18.0), (3, 24.0), (2, 30.0)],
    [(3, 7.0), (5, 17.0), (4, 21.0), (2, 28.0), (6, 30.0)],
    [(6, 6.0), (3, 14.0), (4, 21.0), (5, 28.0), (2, 30.0)],
    [(2, 7.0), (5, 11.0), (3, 19.0), (4, 24.0), (6, 30.0)],
    [(4, 12.0), (5, 17.0), (3, 21.0), (2, 26.0), (6, 30.0)],
    [(3, 7.0), (4, 14.0), (5, 22.0), (6, 26.0), (2, 30.0)],
    [(3, 7.0), (5, 13.0), (4, 20.0), (2, 25.0), (6, 30.0)],
    [(5, 12.0), (4, 16.0), (3, 19.0), (2, 28.0), (6, 30.0)],
];

/// `const.hadda_points` (own, friend, enemy).
pub(crate) const HADDA_POINTS: [f64; 3] = [15.0, 7.5, 3.75];

/// `const._FRIEND` / `_EXALTED_UCCHAM` / `_NEUTRAL_SAMAM` strength codes.
pub(crate) const STRENGTH_FRIEND: i32 = 3;
pub(crate) const STRENGTH_EXALTED: i32 = 4;
pub(crate) const STRENGTH_NEUTRAL: i32 = 2;
pub(crate) const STRENGTH_ENEMY: i32 = 1;

/// One planet in an annual chart, mirroring the service's per-planet
/// record (`service.tajaka_annual`, lines building `rec`).
#[derive(Debug, Clone, PartialEq)]
pub struct TajakaPlanet {
    /// Engine planet id 0..=8.
    pub id: u8,
    /// `service.PLANETS[id]`.
    pub name: &'static str,
    /// Sign index 0..=11 (0 = Aries).
    pub sign: usize,
    /// Two-letter sign code (`SIGN_CODES[sign]`).
    pub sign_code: &'static str,
    /// Degree within the sign 0..30 (`sign_degree` in the service).
    pub sign_degree: f64,
    /// Absolute sidereal longitude 0..360 (`full_degree`).
    pub full_degree: f64,
    /// 1..=12 counted inclusively from the annual lagna
    /// (`house_from_annual_lagna`).
    pub house_from_annual_lagna: u8,
    /// Retrograde flag at the pravesh instant from the backend's
    /// exact daily-motion speed (`speed < 0`, the Swiss `FLG_SPEED`
    /// value the service reads); Rahu and Ketu are always `true`, as
    /// in the service.
    pub retrograde: bool,
}

/// Planet longitudes + lagna for one chart moment: the Rust analogue
/// of PyJHora's `planet_positions` list
/// (`[['L',(sign,deg)], [0,(sign,deg)], ...]`), from which
/// [`saham`] and [`yoga`] getters and the lord-of-year steps derive
/// signs/degrees. Planet order is the engine order 0..=8.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartPositions {
    /// Sidereal longitudes 0..360 by planet id 0..=8.
    pub lons: [f64; 9],
    /// Sidereal lagna longitude 0..360.
    pub lagna_lon: f64,
}

impl ChartPositions {
    /// Absolute longitude of planet `p` (0..360).
    pub fn longitude(&self, p: u8) -> f64 {
        self.lons[p as usize]
    }

    /// Sign index 0..=11 of planet `p`.
    pub fn sign(&self, p: u8) -> usize {
        sign_of_longitude(self.lons[p as usize]).0
    }

    /// Degree of planet `p` within its sign, 0..30 (PyJHora's
    /// `planet_positions[p+1][1][1]`).
    pub fn sign_degree(&self, p: u8) -> f64 {
        sign_of_longitude(self.lons[p as usize]).1
    }

    /// Lagna sign index 0..=11.
    pub fn lagna_sign(&self) -> usize {
        sign_of_longitude(self.lagna_lon).0
    }

    /// Lagna degree within its sign, 0..30.
    pub fn lagna_degree(&self) -> f64 {
        sign_of_longitude(self.lagna_lon).1
    }

    /// All nine sign indexes in planet order (the p_to_h values).
    pub(crate) fn signs(&self) -> [usize; 9] {
        let mut s = [0usize; 9];
        for (i, lon) in self.lons.iter().enumerate() {
            s[i] = sign_of_longitude(*lon).0;
        }
        s
    }
}

/// One annual (varsha-pravesh) chart plus its lord-of-year outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct TajakaChart {
    /// Varsha-pravesh JD (UT): natal Sun longitude crossing for the
    /// target year (birth JD itself for the birth year).
    pub pravesh_jd_ut: f64,
    /// Requested calendar year.
    pub target_year: i64,
    /// Birth calendar year (local, at `tz_hours`).
    pub birth_year: i64,
    /// Service-inclusive count `target_year - birth_year + 1`
    /// (the `years` argument of `tajaka.annual_chart` /
    /// `lord_of_the_year`).
    pub years_from_birth: i64,
    /// Annual lagna sign index 0..=11.
    pub lagna_sign: usize,
    /// Annual lagna degree within its sign.
    pub lagna_deg: f64,
    /// Annual lagna absolute sidereal longitude.
    pub lagna_longitude_deg: f64,
    /// Natal lagna absolute sidereal longitude (lord candidates use
    /// its sign).
    pub natal_lagna_longitude_deg: f64,
    /// The nine planets in engine order.
    pub planets: Vec<TajakaPlanet>,
    /// Classical Muntha sign: `(natal_lagna_sign + completed_years) % 12`
    /// where `completed_years = target_year - birth_year = years_from_birth - 1`.
    pub muntha_sign: usize,
    /// Night at the pravesh instant (geometric Sun altitude <= 0 at
    /// the birthplace; feeds the saham day/night variants).
    pub night_time_at_pravesh: bool,
    /// JD (UT) at which the lord-of-year candidate chart is
    /// evaluated: `birth_jd_ut + years_from_birth * 365.256364`
    /// (oracle `lord_of_the_year` step, *not* the pravesh crossing).
    pub lord_chart_jd_ut: f64,
    /// Lord of the year planet id 0..=8 when the oracle computation
    /// succeeds (the service's `lord_of_the_year_raw`, parsed).
    /// `None` exactly when [`TajakaChart::lord_of_year_error`] is set.
    pub lord_of_year_raw: Option<i64>,
    /// Oracle failure text (e.g. `"KeyError: 8"`) when the lord
    /// computation raises, mirroring the service's
    /// `lord_of_the_year_error` capture.
    pub lord_of_year_error: Option<String>,
}

impl TajakaChart {
    /// Chart positions (longitudes + lagna) of this annual chart.
    pub fn positions(&self) -> ChartPositions {
        let mut lons = [0.0_f64; 9];
        for p in &self.planets {
            lons[p.id as usize] = p.full_degree;
        }
        ChartPositions {
            lons,
            lagna_lon: self.lagna_longitude_deg,
        }
    }

    /// Lord of the year as a `Result`, mirroring the oracle's
    /// raise-or-return behaviour.
    pub fn lord_of_year(&self) -> Result<i64, &str> {
        match (self.lord_of_year_raw, &self.lord_of_year_error) {
            (Some(v), _) => Ok(v),
            (None, Some(e)) => Err(e.as_str()),
            (None, None) => Err("lord of the year not computed"),
        }
    }
}

/// Combined annual result: chart + sahams + yogas, mirroring the
/// service's `tajaka_annual` output sections (`planets`/`annual_lagna`
/// in the chart, `sahams`, `yogas_detected` via
/// [`TajakaAnnual::yogas_detected`]).
#[derive(Debug, Clone, PartialEq)]
pub struct TajakaAnnual {
    pub chart: TajakaChart,
    /// 36 sahams in `const._saham_list` order as `(name, longitude)`
    /// (port of `saham.py`; the hosted service returns `{}` here —
    /// see module docs).
    pub sahams: Vec<(String, f64)>,
    /// Typed yoga detections over the annual positions.
    pub yogas: yoga::TajakaYogas,
}

impl TajakaAnnual {
    /// Service-shaped `yogas_detected` rendering (see
    /// [`yoga::TajakaYogas::service_view`]).
    pub fn yogas_detected(&self) -> Vec<(String, Vec<yoga::YogaValue>)> {
        self.yogas.service_view()
    }
}

/// Greenwich mean sidereal time (deg, 0..360); Meeus polynomial,
/// mirrored from `jyotish-panchanga::gmst_deg` (known answer:
/// `gmst_deg(2451545.0) = 280.46061837`).
pub fn gmst_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let g = 280.46061837 + 360.98564736629 * (jd_ut - 2451545.0) + 0.000387933 * t * t
        - t * t * t / 38_710_000.0;
    g.rem_euclid(360.0)
}

/// Lunisolar nutation (`Δψ`, `Δε`) in degrees at `jd_ut` (UT ≈ TT
/// for the fundamental arguments; the ΔT offset is negligible at
/// this precision). Fundamental arguments are the Meeus
/// low-precision polynomials in Julian centuries T from J2000.0
/// (Astronomical Algorithms ch. 22); the 19-term sin/cos series in
/// the IAU 1980 nutation basis (D, M, M′, F, Ω) uses coefficients
/// fitted by least squares to the apparent sidereal time and
/// obliquity recovered from Swiss `swe_houses_ex` (monthly epochs
/// 1989–2031). The dominant coefficients reproduce the published
/// IAU 1980/Table 22.A values (Ω terms −17.204″/+9.204″); measured
/// fit residuals on the monthly grid: Δψ max 0.291″ full /
/// 0.292″ holdout (2011–2031), Δε rms 0.24″ (max 3.5″).
///
/// **Validity window (1989–2031).** The claimed bounds
/// (Δψ ≤ 0.30″, Δε rms ≤ 0.25″, holdout-validated) are reproduced
/// in-repo by
/// `tests::fitted_nutation_ayanamsa_residuals_within_claims`
/// against an embedded 44-point Swiss oracle grid over exactly that
/// span (measured there: Δψ max 0.160″, Δε rms 0.068″).
/// Outside 1989–2031 the series still evaluates smoothly (no
/// discontinuities or fabricated clamping), and the dominant Ω terms
/// remain physically meaningful for decades beyond the window, but
/// the *fitted* residual bounds are not evidenced there: the
/// least-squares coefficients were tuned to Swiss-effective nutation
/// in-window, and truncation error plus parameter drift can exceed
/// the stated bounds for dates far outside it.
pub fn nutation_deg(jd_ut: f64) -> (f64, f64) {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let d = (297.85036 + 445267.111480 * t - 0.0019142 * t * t + t.powi(3) / 189474.0).to_radians();
    let m =
        (357.52772 + 35999.050340 * t - 0.00016028 * t * t - t.powi(3) / 30000000.0).to_radians();
    let mp = (134.96298 + 481267.88123421 * t + 0.0010658 * t * t + t.powi(3) / 587392697.0)
        .to_radians();
    let f = (93.27191 + 483202.017538 * t - 0.0036825 * t * t + t.powi(3) / 3272700.0).to_radians();
    let om = (125.04452 - 1934.136261 * t + 0.0020708 * t * t + t.powi(3) / 450000.0).to_radians();
    // (iD, jM, kM′, lF, mΩ) basis and fitted coefficients in arcsec.
    const COMBOS: [(i32, i32, i32, i32, i32); 19] = [
        (0, 0, 0, 0, 1),
        (-2, 0, 0, 2, 2),
        (0, 0, 0, 2, 2),
        (0, 0, 0, 0, 2),
        (2, 1, 0, -2, 0),
        (2, 0, 0, -2, 0),
        (0, 0, 0, 2, 0),
        (0, 1, 0, 0, 0),
        (0, 0, 1, 0, 0),
        (2, 0, 0, 0, 0),
        (2, 0, 1, -2, 0),
        (1, 0, 0, 0, 0),
        (0, 1, 0, -2, 0),
        (2, -1, 0, 0, 0),
        (0, 0, 2, 0, 0),
        (0, -1, 0, -2, 0),
        (2, 0, 0, 0, 2),
        (0, 0, 0, 2, -2),
        (2, 0, -1, -2, 0),
    ];
    const DPSI_COEF: [f64; 19] = [
        -17.2040034,
        -1.32163742,
        -0.224118761,
        0.208393513,
        -0.000147885318,
        0.00555818573,
        0.00410315702,
        0.128741832,
        0.00437259940,
        0.00584348152,
        0.000935879626,
        0.000488612521,
        -0.00227643431,
        0.000269069722,
        0.00516983345,
        0.00148605335,
        0.000270770353,
        -0.000394485350,
        -0.000823335235,
    ];
    const DEPS_COEF: [f64; 19] = [
        9.20425425,
        0.569293133,
        0.162892396,
        -0.0998735178,
        0.0151943205,
        0.0151119900,
        0.00240353871,
        0.0247443126,
        -0.00709574152,
        0.0229435046,
        -0.0285607485,
        0.00902600788,
        0.00301546931,
        0.0117692805,
        0.0850771931,
        0.00379840396,
        0.0098527094,
        -0.00448020378,
        0.00339181461,
    ];
    let (mut dpsi_as, mut deps_as) = (0.0_f64, 0.0_f64);
    for (i, &(a, b, c, e, g)) in COMBOS.iter().enumerate() {
        let arg = a as f64 * d + b as f64 * m + c as f64 * mp + e as f64 * f + g as f64 * om;
        dpsi_as += DPSI_COEF[i] * arg.sin();
        deps_as += DEPS_COEF[i] * arg.cos();
    }
    (dpsi_as / 3600.0, deps_as / 3600.0)
}

/// Mean obliquity of the ecliptic (deg), Meeus polynomial in
/// Julian centuries from J2000.0:
/// ε = 84381.448″ − 46.8150″T − 0.00059″T² + 0.001813″T³.
pub fn mean_obliquity_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    (84381.448 - 46.8150 * t - 0.00059 * t * t + 0.001813 * t.powi(3)) / 3600.0
}

/// Apparent obliquity (deg): mean obliquity + Δε nutation.
pub fn apparent_obliquity_deg(jd_ut: f64) -> f64 {
    mean_obliquity_deg(jd_ut) + nutation_deg(jd_ut).1
}

/// Greenwich apparent sidereal time (deg, 0..360):
/// GAST = GMST + Δψ·cos ε_apparent (equation of equinoxes).
pub fn gast_deg(jd_ut: f64) -> f64 {
    let (dpsi, _) = nutation_deg(jd_ut);
    let eps_app = apparent_obliquity_deg(jd_ut);
    (gmst_deg(jd_ut) + dpsi * eps_app.to_radians().cos()).rem_euclid(360.0)
}

/// Lahiri ayanamsa (deg) at `jd_ut`, Swiss-Lahiri-consistent:
/// the classic linear formula anchored at 1900
/// (`22.460372 + 1.39133327·centuries since JD 2415020.5`, as in
/// `jyotish-panchanga`) **plus nutation in longitude Δψ plus a
/// small quadratic anchor correction**
/// `0.00540532 + 0.00555505·T + 0.0003232·T²` (T = Julian
/// centuries from J2000.0). Measured motivation: the bare linear
/// formula differs from Swiss `swe_get_ayanamsa_ex_ut` (Lahiri
/// mode) by up to 0.012° over 1989–2031 (an 18.6-year Δψ-periodic
/// term of amplitude ~0.0048° plus a slow trend); with the Δψ and
/// quadratic terms the residual is ≤ 6.5×10⁻⁵° over the same span
/// (holdout-validated). This is the ayanamsa `swe_houses_ex`
/// sidereal ascendant (the oracle's `drik.ascendant`) is reduced
/// by, so annual lagna/saham parity requires it even though the
/// bare linear formula suffices for panchanga sunrise work.
///
/// **Validity window (1989–2031).** The ≤ 6.5×10⁻⁵° residual versus
/// Swiss `swe_get_ayanamsa_ex_ut` (Lahiri mode) is reproduced by
/// `tests::fitted_nutation_ayanamsa_residuals_within_claims` on an
/// embedded 44-point oracle grid covering that span. Outside it the
/// function remains continuous and physically sensible (the linear
/// term dominates), but Swiss-Lahiri consistency is *not* evidenced:
/// both the Δψ series and the quadratic anchor correction are
/// fit-specific over 1989–2031, so their combined residual grows
/// outside the window at an unmeasured rate. Callers needing
/// Swiss-exact ayanamsa far outside 1989–2031 should obtain it from
/// the ephemeris backend instead of this approximation.
pub fn lahiri_ayanamsa_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let linear = 22.460372 + 1.39133327 * (jd_ut - 2415020.5) / 36525.0;
    linear + nutation_deg(jd_ut).0 + 0.00540532 + 0.00555505 * t + 0.0003232 * t * t
}

/// Sidereal lagna (ascendant) longitude 0..360 at `jd_ut` for an
/// observer at latitude `lat_deg`, geographic longitude `lon_deg`
/// (east positive), assuming a Lahiri-profile ephemeris: tropical
/// ascendant from *apparent* local sidereal time and apparent
/// obliquity, `λ = atan2(cos LST, −(sin LST·cos ε + tan φ·sin ε))`,
/// minus the Swiss-consistent Lahiri ayanamsa. This mirrors
/// `swe.houses_ex(..., FLG_SIDEREAL|BIT_HINDU_RISING|…)[1][0]` as
/// called by `drik.ascendant`; measured error vs the oracle
/// annual lagnae in `parity/tajaka_vectors.json` is ≤ 0.0003°
/// on all six samples (tests), down from ≤ 0.0077° with the
/// previous mean-GMST + linear-ayanamsa model.
///
/// **Validity window (1989–2031).** The sub-milli-degree agreement
/// is evidenced over the fitted nutation/ayanamsa window documented
/// at [`nutation_deg`] and [`lahiri_ayanamsa_deg`]; outside it the
/// formula remains continuous but inherits their unvalidated
/// extrapolation. The low-level function also accepts any finite
/// `lon_deg` (wrapped mod 360) and any `lat_deg` (the chart entry
/// points validate |lat| ≤ 90, |lon| ≤ 180); near the poles the
/// ascendant is geometrically ill-conditioned (the formula stays
/// finite, but small input errors move the lagna quickly).
pub fn lagna_longitude_deg(jd_ut: f64, lat_deg: f64, lon_deg: f64) -> f64 {
    let lst = (gast_deg(jd_ut) + lon_deg).rem_euclid(360.0);
    let eps = apparent_obliquity_deg(jd_ut).to_radians();
    let phi = lat_deg.to_radians();
    let lst_r = lst.to_radians();
    let tropical = lst_r
        .cos()
        .atan2(-(lst_r.sin() * eps.cos() + phi.tan() * eps.sin()))
        .to_degrees()
        .rem_euclid(360.0);
    (tropical - lahiri_ayanamsa_deg(jd_ut)).rem_euclid(360.0)
}

/// Geometric Sun altitude (deg) at `jd_ut` for latitude/longitude,
/// from a sidereal (Lahiri-profile) Sun longitude, using apparent
/// sidereal time and apparent obliquity (the tropical Sun is
/// `sun_sidereal + lahiri_ayanamsa` with the Swiss-consistent
/// ayanamsa above).
pub fn sun_altitude_deg(jd_ut: f64, lat_deg: f64, lon_deg: f64, sun_lon_sidereal: f64) -> f64 {
    let lon_trop = (sun_lon_sidereal + lahiri_ayanamsa_deg(jd_ut)).to_radians();
    let eps = apparent_obliquity_deg(jd_ut).to_radians();
    let ra = (eps.cos() * lon_trop.sin())
        .atan2(lon_trop.cos())
        .to_degrees()
        .rem_euclid(360.0);
    let dec = (eps.sin() * lon_trop.sin()).asin().to_degrees();
    let lat = lat_deg.to_radians();
    let dec_r = dec.to_radians();
    let h = (gast_deg(jd_ut) + lon_deg - ra).to_radians();
    let sin_alt = lat.sin() * dec_r.sin() + lat.cos() * dec_r.cos() * h.cos();
    sin_alt.clamp(-1.0, 1.0).asin().to_degrees()
}

/// Sidereal ascendant at `jd_ut` in the backend's own ayanamsa frame.
/// Uses the backend's exact Swiss `swe_houses_ex` (`hsys='P'`, matching
/// `drik.ascendant`) when available; falls back to the analytic
/// Lahiri apparent-frame formula for FFI-free/test backends.
fn lagna_longitude_for_eph<E: Ephemeris>(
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
    lagna_longitude_deg(jd_ut, lat_deg, lon_deg)
}

/// Night test at a known place/timezone, matching PyJHora's
/// `tajaka.lord_of_the_year` / `saham.is_night_time_birth`: local day
/// sunrise/sunset via `drik.sunrise`/`drik.sunset` (Hindu-rising disc
/// centre) with strict `t < sunrise || t > sunset`. Falls back to the
/// geometric Sun-altitude test for backends without `rise_set_hindu`.
pub fn is_night_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<bool, String> {
    if jd_ut.is_finite() && tz_hours.is_finite() && lat_deg.is_finite() && lon_deg.is_finite() {
        let jd_local = jd_ut + tz_hours / 24.0;
        let local_midnight = (jd_local + 0.5).floor() - 0.5;
        let seed_ut = local_midnight - tz_hours / 24.0;
        let sr = eph.rise_set_hindu(seed_ut, 0, true, lat_deg, lon_deg, 0.0);
        let ss = eph.rise_set_hindu(seed_ut, 0, false, lat_deg, lon_deg, 0.0);
        if let (Some(Ok(Some(sunrise))), Some(Ok(Some(sunset)))) = (sr, ss) {
            if sunrise.is_finite() && sunset.is_finite() {
                return Ok(jd_ut < sunrise || jd_ut > sunset);
            }
        }
    }
    let sun = norm_lon(eph.planet_longitude(jd_ut, 0)?, jd_ut, 0)?;
    Ok(sun_altitude_deg(jd_ut, lat_deg, lon_deg, sun) <= 0.0)
}

/// Legacy tz-less night test (uses UT-local midnight, i.e. tz 0).
/// Prefer [`is_night_at_place`], which mirrors PyJHora's local-date
/// sunrise/sunset comparison.
pub fn is_night_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<bool, String> {
    is_night_at_place(eph, jd_ut, 0.0, lat_deg, lon_deg)
}

/// Advance a zodiac sign by `years` signs modulo 12 (the generic
/// `tajaka.muntha_house` arithmetic). For the exposed annual-chart
/// Muntha pass the **natal** lagna sign and **completed** years
/// (`target_year - birth_year`); PyJHora's `_get_lord_candidates` call
/// site separately passes the annual lagna and inclusive year ordinal.
pub fn muntha_sign(start_lagna_sign: usize, years: i64) -> usize {
    (start_lagna_sign as i64 + years).rem_euclid(12) as usize
}

/// Normalise an ephemeris longitude, rejecting non-finite values.
pub(crate) fn norm_lon(lon: f64, jd_ut: f64, planet: u8) -> Result<f64, String> {
    if !lon.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite longitude {lon} for planet {planet} at JD(UT) {jd_ut}"
        ));
    }
    Ok(lon.rem_euclid(360.0))
}

/// Positions of all nine planets at `jd_ut` with the given lagna.
pub(crate) fn positions_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_lon: f64,
) -> Result<ChartPositions, String> {
    let mut lons = [0.0_f64; 9];
    for (p, slot) in lons.iter_mut().enumerate() {
        *slot = norm_lon(eph.planet_longitude(jd_ut, p as u8)?, jd_ut, p as u8)?;
    }
    Ok(ChartPositions {
        lons,
        lagna_lon: lagna_lon.rem_euclid(360.0),
    })
}

/// Positions of all nine planets and exact daily-motion speeds of the
/// seven classical planets (engine IDs 0..=6) at `jd_ut` with the
/// given lagna. Longitude and speed come from a single backend call
/// (`Ephemeris::planet_longitude_and_speed`) for Sun..Saturn. The
/// nodes (7/8) are always forced retrograde by the service, so only
/// their longitudes are fetched.
pub(crate) fn positions_and_speeds_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_lon: f64,
) -> Result<(ChartPositions, [f64; 9]), String> {
    let mut lons = [0.0_f64; 9];
    let mut speeds = [0.0_f64; 9];
    for p in 0..=6u8 {
        let (lon, speed) = eph.planet_longitude_and_speed(jd_ut, p)?;
        lons[p as usize] = norm_lon(lon, jd_ut, p)?;
        if !speed.is_finite() {
            return Err(format!(
                "ephemeris returned non-finite speed {speed} for planet {p} at JD(UT) {jd_ut}"
            ));
        }
        speeds[p as usize] = speed;
    }
    for p in 7..=8u8 {
        lons[p as usize] = norm_lon(eph.planet_longitude(jd_ut, p)?, jd_ut, p)?;
    }
    Ok((
        ChartPositions {
            lons,
            lagna_lon: lagna_lon.rem_euclid(360.0),
        },
        speeds,
    ))
}

/// Whether `planet` is retrograde at `jd_ut`, from the backend's exact
/// longitude speed (`Ephemeris::planet_longitude_speed_deg_day`, the
/// Swiss `FLG_SPEED` value): negative speed is retrograde. The service
/// reads the same speed flag at the pravesh JD.
#[allow(dead_code)]
pub(crate) fn is_retrograde_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    planet: u8,
) -> Result<bool, String> {
    if !jd_ut.is_finite() {
        return Err(format!("jd_ut must be finite, got {jd_ut}"));
    }
    let speed = eph.planet_longitude_speed_deg_day(jd_ut, planet)?;
    if !speed.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite speed {speed} for planet {planet} at JD(UT) {jd_ut}"
        ));
    }
    Ok(speed < 0.0)
}

/// Varsha-pravesh JD (UT) for `years_from_dob` (service-inclusive):
/// birth JD for year 1 (oracle fast-path), otherwise the first
/// forward sidereal Sun crossing of the natal Sun longitude at/after
/// `birth + (years-1) * tropical_year - 20 d`. Not clamped to any
/// calendar year.
pub fn pravesh_jd_ut<E: Ephemeris>(
    eph: &E,
    birth_jd_ut: f64,
    years_from_dob: i64,
) -> Result<f64, String> {
    if !birth_jd_ut.is_finite() {
        return Err(format!("birth_jd_ut must be finite, got {birth_jd_ut}"));
    }
    if years_from_dob < 1 {
        return Err("target_year must be after birth year".to_string());
    }
    if years_from_dob == 1 {
        return Ok(birth_jd_ut);
    }
    let natal_sun = norm_lon(eph.planet_longitude(birth_jd_ut, 0)?, birth_jd_ut, 0)?;
    let guess = birth_jd_ut + (years_from_dob - 1) as f64 * TROPICAL_YEAR_DAYS;
    sun_crossing_jd(eph, natal_sun, guess - 20.0, 1)
}

/// Tajaka sign-aspect kind for a signed sign distance
/// `(sign_to - sign_from) mod 12` (0-based sign offset):
/// benefic (trinal 5th/9th + sextile 3rd/11th) offsets {2,4,8,10},
/// malefic (square 4th/10th, conjunction, opposition) {0,3,6,9},
/// neutral (semi-sextile) {1,11}, none {5,7}. Mirrors the
/// `*_aspects_of_the_raasi` offset tables in `tajaka.py`; the sets
/// are symmetric under `12 - d`, so the oracle's one-directional
/// planet→planet checks coincide with this symmetric form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AspectKind {
    Benefic,
    Malefic,
    Neutral,
    None,
}

pub(crate) fn aspect_kind(from_sign: usize, to_sign: usize) -> AspectKind {
    let d = (to_sign as i64 - from_sign as i64).rem_euclid(12);
    match d {
        2 | 4 | 8 | 10 => AspectKind::Benefic,
        0 | 3 | 6 | 9 => AspectKind::Malefic,
        1 | 11 => AspectKind::Neutral,
        _ => AspectKind::None,
    }
}

/// Do the two planets (by sign only) have any Tajaka aspect,
/// `tajaka.planets_have_aspects` (benefic or malefic or neutral).
pub(crate) fn planets_have_aspects(pos: &ChartPositions, p1: u8, p2: u8) -> bool {
    aspect_kind(pos.sign(p1), pos.sign(p2)) != AspectKind::None
}

/// Index of a planet in [`ORDER_BY_SPEED`] (0 = slowest).
pub(crate) fn speed_rank(planet: u8) -> usize {
    ORDER_BY_SPEED
        .iter()
        .position(|&p| p == planet)
        .expect("planet id 0..=8")
}

/// Deeptamsa window of a planet at degree-in-sign `deg`:
/// `(deg - deeptaamsa[p], deg + deeptaamsa[p])`, unclamped, exactly
/// as `utils.deeptaamsa_range_of_planet`.
pub(crate) fn deeptaamsa_range(planet: u8, deg: f64) -> (f64, f64) {
    let d = DEEPTAAMSA[planet as usize];
    (deg - d, deg + d)
}

/// Planets in retrograde by the positions-only heuristic of
/// `charts.planets_in_retrograde(planet_positions)` (absolute-degree
/// window from the Sun for Mars..Saturn; the wrap branch is kept
/// literally, which makes some windows unreachable — oracle quirk).
pub(crate) fn planets_in_retrograde_positions(pos: &ChartPositions) -> Vec<u8> {
    let sun_long = pos.longitude(0);
    let mut out = Vec::new();
    for p in 2..=6u8 {
        let planet_long = pos.longitude(p);
        let (a, b) = retrograde_limits_from_sun(p);
        let from = (sun_long + 360.0 + a).rem_euclid(360.0);
        let mut to = (sun_long + 360.0 + b).rem_euclid(360.0);
        if to < from {
            to += 360.0;
        }
        if planet_long > from && planet_long < to {
            out.push(p);
        }
    }
    out
}

/// Planets in combustion (Moon..Saturn) within the Sun's combustion
/// orb: Moon 12° (never retrograde), and the per-planet table orbs
/// for Mars..Saturn (`COMBUSTION_RANGE`, indexed by `planet - 1`;
/// retrograde table when [`planets_in_retrograde_positions`] flags
/// the planet). Angular separation is the shortest signed arc modulo
/// 360°, so the check works across the 0°/360° sign boundary.
///
/// Documented intentional divergence from PyJHora: the oracle's
/// `charts.planets_in_combustion` indexes its range table by `p-2`
/// (so Moon reads Python's negative index `[-1]` = 15°/16° and every
/// other planet gets the preceding planet's orb) and does not wrap
/// longitudes. This port uses the table's intended per-planet orbs
/// (Moon's classical 12°) and shortest-arc separation.
pub(crate) fn planets_in_combustion_positions(pos: &ChartPositions) -> Vec<u8> {
    let retro = planets_in_retrograde_positions(pos);
    let sun_long = pos.longitude(0);
    let mut out = Vec::new();
    for p in 1..=6u8 {
        let p_long = pos.longitude(p);
        let range = if p == 1 {
            // Moon is never retrograde; classical Moon orb 12°.
            COMBUSTION_RANGE[0]
        } else if retro.contains(&p) {
            COMBUSTION_RANGE_RETRO[(p - 1) as usize]
        } else {
            COMBUSTION_RANGE[(p - 1) as usize]
        };
        let delta = (p_long - sun_long + 540.0).rem_euclid(360.0) - 180.0;
        if delta.abs() <= range {
            out.push(p);
        }
    }
    out
}

/// Pancha-vargeeya bala (0..=6) of a chart's positions, mirroring
/// `strength.pancha_vargeeya_bala` including its dict-iteration quirk:
/// the oracle builds `pvb = [kb, ub, hb, db, nb]` where `db`/`nb` are
/// dicts and then `zip(*pvb)` iterates their KEYS (planet ids 0..6),
/// so planet `p` effectively scores
/// `round((kshetra + uchcha + hadda + 2*p) / 4, 2)`. The D3/D9 balas
/// are computed by Python but never enter the zip; they are omitted
/// here for the same result (see the strengths crate's identical
/// documented bug-for-bug port).
pub fn pancha_vargeeya_bala(pos: &ChartPositions) -> [f64; 7] {
    let mut out = [0.0_f64; 7];
    for p in 0..7u8 {
        let sign = pos.sign(p);
        let strength = HOUSE_STRENGTHS[p as usize][sign];
        let kshetra = if strength > STRENGTH_FRIEND {
            30.0
        } else if strength == STRENGTH_FRIEND {
            15.0
        } else if strength == STRENGTH_ENEMY {
            7.5
        } else {
            0.0
        };
        // Uchcha bala (Saravali): angular distance from deep
        // debilitation, round(pd/3, 2).
        let deep_deb = (DEEP_EXALTATION_LONS[p as usize] + 180.0).rem_euclid(360.0);
        let mut pd = (pos.longitude(p) + 360.0 - deep_deb).rem_euclid(360.0);
        if pd > 180.0 {
            pd = 360.0 - pd;
        }
        let uchcha = round2(pd / 3.0);
        // Hadda bala.
        let deg = pos.sign_degree(p);
        let hadda_lord = HADDA_LORDS[sign]
            .iter()
            .find(|&&(_, max)| deg <= max)
            .map(|&(lord, _)| lord)
            .unwrap_or(6);
        let hadda = if hadda_lord == p {
            HADDA_POINTS[0]
        } else if PLANET_RELATIONS[p as usize][hadda_lord as usize] == STRENGTH_FRIEND {
            HADDA_POINTS[1]
        } else if PLANET_RELATIONS[p as usize][hadda_lord as usize] == STRENGTH_ENEMY {
            HADDA_POINTS[2]
        } else {
            0.0
        };
        out[p as usize] = round2((kshetra + uchcha + hadda + 2.0 * p as f64) / 4.0);
    }
    out
}

/// Python `round(x, 2)`: rounds the exact binary value to two decimals
/// with ties-to-even. Rust's fixed-decimal formatter uses the same
/// exact-value decimal rounding (unlike `(x * 100.0).round() / 100.0`,
/// which double-rounds values like `16.555`).
pub(crate) fn round2(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{x:.2}").parse::<f64>().unwrap_or(x)
}

/// Raasi (sign) drishti: does a planet in `from_sign` aspect
/// `to_sign`? Port of `house._get_raasi_drishti_*` (house.py:255-281):
/// movable signs aspect fixed signs except the adjacent ones,
/// fixed signs aspect movable signs except adjacent ones, dual
/// signs aspect other dual signs (adjacency tests without modulo,
/// exactly as in the oracle).
fn raasi_aspects(from_sign: usize, to_sign: usize) -> bool {
    let movable = [0usize, 3, 6, 9];
    let fixed = [1usize, 4, 7, 10];
    let dual = [2usize, 5, 8, 11];
    if movable.contains(&from_sign) {
        fixed.contains(&to_sign)
            && to_sign as i64 != from_sign as i64 + 1
            && to_sign as i64 != from_sign as i64 - 1
    } else if fixed.contains(&from_sign) {
        movable.contains(&to_sign)
            && to_sign as i64 != from_sign as i64 + 1
            && to_sign as i64 != from_sign as i64 - 1
    } else {
        dual.contains(&to_sign) && to_sign != from_sign
    }
}

/// Stronger of a co-lord pair (Mars/Ketu for Scorpio, Saturn/Rahu
/// for Aquarius): literal port of
/// `house._stronger_planet_new` + the Rule-5(b) fallback of
/// `stronger_planet_from_planet_positions` (check_during_dhasa is
/// False on the lord-candidate path). Rule-2 is the executable
/// aspect-counting form (house.py:502-523: conjoin counts of
/// Mercury/Jupiter/dispositor conjunction + raasi-drishti aspect counts,
/// classically corrected to count each unique witness once with the
/// dispositor's actual sign, and symmetric Rule-3 exaltation.
/// Forced-owner configuration is `None` in `const.py` defaults, so
/// no override is applied.
pub(crate) fn stronger_planet(pos: &ChartPositions, planet1: u8, planet2: u8) -> u8 {
    if planet1 == planet2 {
        return planet1;
    }
    let signs = pos.signs();
    let h1 = signs[planet1 as usize];
    let h2 = signs[planet2 as usize];
    // Houses of the node co-lords (house.py `houses_of_rahu_kethu`).
    let lord_house = if planet1 == 7 {
        10 // Aquarius
    } else if planet1 == 8 {
        7 // Scorpio
    } else if planet2 == 7 {
        10
    } else {
        7 // planet2 == 8
    };
    // Values of p_to_h, lagna first then planets 0..=8 (chart order).
    let mut values: Vec<usize> = Vec::with_capacity(10);
    values.push(pos.lagna_sign());
    values.extend_from_slice(&signs);
    // Basic rule: node in its own sign while the other is elsewhere.
    if h1 == lord_house && h2 != lord_house {
        return planet2;
    }
    if h2 == lord_house && h1 != lord_house {
        return planet1;
    }
    // Rule-1: more co-planets in the planet's sign.
    let c1 = values.iter().filter(|&&v| v == h1).count() as i64 - 1;
    let c2 = values.iter().filter(|&&v| v == h2).count() as i64 - 1;
    if c1 > c2 {
        return planet1;
    }
    if c2 > c1 {
        return planet2;
    }
    // Rule-2 (classical): unique witnesses Mercury, Jupiter and the
    // sign dispositor; conjunction in the occupied sign plus raasi
    // aspect on the target sign, each witness counted once.
    let rule2 = |house: usize, disp: usize| -> i64 {
        let aspects_house = |q: usize, h: usize| raasi_aspects(signs[q], h);
        let witnesses = [3usize, 4usize, disp];
        let mut n = 0i64;
        for (i, &q) in witnesses.iter().enumerate() {
            if witnesses[..i].contains(&q) {
                continue;
            }
            if signs[q] == house {
                n += 1;
            }
            if aspects_house(q, house) {
                n += 1;
            }
        }
        n
    };
    let r1 = rule2(h1, HOUSE_OWNERS[h1] as usize);
    let r2 = rule2(h2, HOUSE_OWNERS[h2] as usize);
    if r1 > r2 {
        return planet1;
    }
    if r2 > r1 {
        return planet2;
    }
    // Rule-3: exalted planet wins symmetrically (classical correction
    // of the PyJHora self-comparison typo on planet2).
    let s1 = HOUSE_STRENGTHS[planet1 as usize][h1];
    let s2 = HOUSE_STRENGTHS[planet2 as usize][h2];
    if s1 == STRENGTH_EXALTED && s1 > s2 {
        return planet1;
    }
    if s2 == STRENGTH_EXALTED && s2 > s1 {
        return planet2;
    }
    // Rule-4: modality dual > fixed > movable.
    let rank = |sign: usize| -> i32 {
        if sign % 3 == 2 {
            3 // dual
        } else if sign % 3 == 1 {
            2 // fixed
        } else {
            1 // movable
        }
    };
    let (m1, m2) = (rank(h1), rank(h2));
    if m1 > m2 {
        return planet1;
    }
    if m2 > m1 {
        return planet2;
    }
    // Rule-5(b): more advanced in its sign wins (ties go to planet2,
    // per the oracle's else branch).
    if pos.sign_degree(planet1) > pos.sign_degree(planet2) {
        planet1
    } else {
        planet2
    }
}

/// Sign owner on a positions chart, mirroring
/// `house.house_owner_from_planet_positions` with default
/// configuration: Scorpio -> stronger(Mars, Ketu), Aquarius ->
/// stronger(Saturn, Rahu), otherwise the default owner. May return
/// Rahu/Ketu for Scorpio/Aquarius (the source of the lord-of-year
/// `KeyError: 8` class — see module docs).
pub(crate) fn house_owner(pos: &ChartPositions, sign: usize) -> u8 {
    match sign % 12 {
        7 => stronger_planet(pos, 2, 8),
        10 => stronger_planet(pos, 6, 7),
        s => HOUSE_OWNERS[s],
    }
}

/// Steps of `tajaka._get_lord_candidates` + `_get_the_lord_of_tajaka_chart`
/// over an already-evaluated lord chart. Returns the lord planet id,
/// or `Err("KeyError: N")` when a Rahu/Ketu candidate reaches the
/// pancha-vargeeya fallback (the oracle's PVB dict has keys 0..=6).
pub(crate) fn lord_from_chart(
    pos: &ChartPositions,
    natal_lagna_sign: usize,
    years_from_dob: i64,
    night_time: bool,
) -> Result<i64, String> {
    let asc = pos.lagna_sign();
    let m_sign = muntha_sign(asc, years_from_dob);
    let mut candidates: Vec<u8> = Vec::new();
    let push = |candidates: &mut Vec<u8>, v: u8| {
        if !candidates.contains(&v) {
            candidates.push(v);
        }
    };
    if night_time {
        push(&mut candidates, house_owner(pos, pos.sign(1)));
    } else {
        push(&mut candidates, house_owner(pos, pos.sign(0)));
    }
    push(&mut candidates, house_owner(pos, natal_lagna_sign % 12));
    push(&mut candidates, house_owner(pos, m_sign));
    push(&mut candidates, house_owner(pos, asc));
    push(
        &mut candidates,
        if night_time {
            TRI_RASI_NIGHTTIME_LORDS[asc]
        } else {
            TRI_RASI_DAYTIME_LORDS[asc]
        },
    );

    let benefic_houses = |cand: u8| -> [usize; 4] {
        let s = pos.sign(cand);
        [(s + 2) % 12, (s + 4) % 12, (s + 8) % 12, (s + 10) % 12]
    };
    let malefic_houses = |cand: u8| -> [usize; 4] {
        let s = pos.sign(cand);
        [(s + 3) % 12, (s + 9) % 12, s, (s + 6) % 12]
    };
    let benefic_short: Vec<u8> = candidates
        .iter()
        .copied()
        .filter(|&c| benefic_houses(c).contains(&asc))
        .collect();
    if benefic_short.len() == 1 {
        return Ok(benefic_short[0] as i64);
    }
    let mut shortlisted = benefic_short;
    if shortlisted.is_empty() {
        shortlisted = candidates
            .iter()
            .copied()
            .filter(|&c| malefic_houses(c).contains(&asc))
            .collect();
    }
    if shortlisted.len() == 1 {
        return Ok(shortlisted[0] as i64);
    }
    // Pancha-vargeeya fallback. The oracle indexes its PVB dict
    // (keys 0..=6) by candidate id, raising KeyError for Rahu/Ketu
    // candidates; the first such candidate in list order is named.
    for &c in &candidates {
        if c > 6 {
            return Err(format!("KeyError: {c}"));
        }
    }
    let pvb = pancha_vargeeya_bala(pos);
    let pvbc: Vec<f64> = candidates.iter().map(|&c| pvb[c as usize]).collect();
    let pvb_max = pvbc.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if pvb_max > 10.0 {
        // Oracle quirk preserved: `pvbc.index(pvb_max)` is the
        // *position* of the maximum in the candidate list, returned
        // as the lord id (not `candidates[position]`).
        let idx = pvbc
            .iter()
            .position(|&v| v == pvb_max)
            .expect("max is in pvbc");
        return Ok(idx as i64);
    }
    Ok(candidates[0] as i64)
}

/// Shared chart builder. `lagna_night(jd)` returns
/// `(sidereal lagna longitude, is_night)` at a JD.
fn build_chart<E: Ephemeris, F: Fn(&E, f64) -> Result<(f64, bool), String>>(
    eph: &E,
    birth_jd_ut: f64,
    tz_hours: f64,
    target_year: i64,
    lagna_night: F,
) -> Result<TajakaChart, String> {
    if !birth_jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "birth_jd_ut and tz_hours must be finite, got {birth_jd_ut}, {tz_hours}"
        ));
    }
    let birth_year = jd_ut_to_local_tuple(birth_jd_ut, tz_hours).0;
    let years_from_dob = target_year - birth_year + 1;
    if years_from_dob < 1 {
        return Err("target_year must be after birth year".to_string());
    }
    let pravesh = pravesh_jd_ut(eph, birth_jd_ut, years_from_dob)?;
    let (natal_lagna_lon, _) = lagna_night(eph, birth_jd_ut)?;
    let natal_lagna_lon = natal_lagna_lon.rem_euclid(360.0);
    let (lagna_lon, night_at_pravesh) = lagna_night(eph, pravesh)?;
    let lagna_lon = lagna_lon.rem_euclid(360.0);
    let (annual, speeds) = positions_and_speeds_at(eph, pravesh, lagna_lon)?;
    let (lagna_sign, lagna_deg) = sign_of_longitude(lagna_lon);

    let mut planets = Vec::with_capacity(9);
    for p in 0..9u8 {
        planets.push(TajakaPlanet {
            id: p,
            name: PLANET_NAMES[p as usize],
            sign: annual.sign(p),
            sign_code: jyotish_core::SIGN_CODES[annual.sign(p)],
            sign_degree: annual.sign_degree(p),
            full_degree: annual.longitude(p),
            house_from_annual_lagna: house_from(annual.sign(p), lagna_sign),
            retrograde: if p == 7 || p == 8 {
                true // service forces nodes retrograde
            } else {
                speeds[p as usize] < 0.0
            },
        });
    }

    // Lord of the year on the oracle's evaluation chart
    // (birth + years*sidereal_year), errors captured like the
    // service's try/except around `lord_of_the_year`.
    let lord_jd = birth_jd_ut + years_from_dob as f64 * SIDEREAL_YEAR_DAYS;
    let (lord_raw, lord_error) = match (|| -> Result<i64, String> {
        let (lord_lagna, lord_night) = lagna_night(eph, lord_jd)?;
        let lord_pos = positions_at(eph, lord_jd, lord_lagna)?;
        lord_from_chart(
            &lord_pos,
            sign_of_longitude(natal_lagna_lon).0,
            years_from_dob,
            lord_night,
        )
    })() {
        Ok(v) => (Some(v), None),
        Err(e) => (None, Some(e)),
    };

    Ok(TajakaChart {
        pravesh_jd_ut: pravesh,
        target_year,
        birth_year,
        years_from_birth: years_from_dob,
        lagna_sign,
        lagna_deg,
        lagna_longitude_deg: lagna_lon,
        natal_lagna_longitude_deg: natal_lagna_lon,
        planets,
        muntha_sign: muntha_sign(
            sign_of_longitude(natal_lagna_lon).0,
            years_from_dob - 1,
        ),
        night_time_at_pravesh: night_at_pravesh,
        lord_chart_jd_ut: lord_jd,
        lord_of_year_raw: lord_raw,
        lord_of_year_error: lord_error,
    })
}

/// Validate chart-place coordinates before any chart work:
/// finite, `|lat| <= 90`, `|lon| <= 180` (the service place
/// contract). [`lagna_longitude_deg`] itself stays permissive and
/// wraps its longitude argument; the chart entry points enforce the
/// contract.
fn validate_place_coords(lat_deg: f64, lon_deg: f64) -> Result<(), String> {
    if !lat_deg.is_finite() || !lon_deg.is_finite() {
        return Err(format!(
            "lat_deg and lon_deg must be finite, got {lat_deg}, {lon_deg}"
        ));
    }
    if lat_deg.abs() > 90.0 {
        return Err(format!("lat_deg must be in -90..=90, got {lat_deg}"));
    }
    if lon_deg.abs() > 180.0 {
        return Err(format!("lon_deg must be in -180..=180, got {lon_deg}"));
    }
    Ok(())
}

/// Annual chart at a known birthplace (primary entry point;
/// mirrors `tajaka.annual_chart(jd_local, place, years=...)` with
/// the service's inclusive year counting). The lagna and day/night
/// tests use the geometric/Lahiri approximations documented at
/// [`lagna_longitude_deg`] and [`is_night_at`].
///
/// Place ranges are validated up front: `lat_deg` in `-90..=90` and
/// `lon_deg` in `-180..=180`, both finite, else `Err`. Polar
/// latitudes are accepted and the geometric formulas stay finite
/// there (see the edge-case notes in the crate docs), though the
/// lagna is ill-conditioned at `|lat| = 90`.
pub fn annual_chart_at_place<E: Ephemeris>(
    eph: &E,
    birth_jd_ut: f64,
    tz_hours: f64,
    target_year: i64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<TajakaChart, String> {
    validate_place_coords(lat_deg, lon_deg)?;
    build_chart(eph, birth_jd_ut, tz_hours, target_year, |eph, jd| {
        Ok((
            lagna_longitude_for_eph(eph, jd, lat_deg, lon_deg),
            is_night_at_place(eph, jd, tz_hours, lat_deg, lon_deg)?,
        ))
    })
}

/// Brief-signature annual chart without a birthplace: the lagna is
/// resolved from ephemeris planet 9 (lagna-as-planet, the
/// jyotish-core graha precedent) when the backend supports it, with
/// day/night approximated by whole-sign Sun position (houses 1..6
/// from lagna = day). Backends without planet 9 (including the
/// Swiss backend) return an error directing callers to
/// [`annual_chart_at_place`] — an ascendant cannot be fabricated
/// from `tz_hours` alone.
pub fn annual_chart<E: Ephemeris>(
    eph: &E,
    birth_jd_ut: f64,
    tz_hours: f64,
    target_year: i64,
) -> Result<TajakaChart, String> {
    build_chart(eph, birth_jd_ut, tz_hours, target_year, |eph, jd| {
        let lagna = eph.planet_longitude(jd, 9).map_err(|e| {
            format!(
                "annual_chart without birthplace requires ephemeris planet 9 (lagna): {e}; \
                 use annual_chart_at_place with lat/lon instead"
            )
        })?;
        let lagna = norm_lon(lagna, jd, 9)?;
        let sun = norm_lon(eph.planet_longitude(jd, 0)?, jd, 0)?;
        let house = house_from(sign_of_longitude(sun).0, sign_of_longitude(lagna).0);
        Ok((lagna, house >= 7))
    })
}

/// Lord of the year at a known birthplace, mirroring
/// `tajaka.lord_of_the_year(jd_at_dob, place, years_from_dob)`:
/// candidate chart at `birth + years_from_dob * sidereal_year`,
/// night test at that instant. Returns `Err("KeyError: N")` for
/// the Rahu/Ketu-candidate fallback class (see module docs).
pub fn lord_of_the_year<E: Ephemeris>(
    eph: &E,
    birth_jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    years_from_dob: i64,
) -> Result<i64, String> {
    if !birth_jd_ut.is_finite() {
        return Err("birth_jd_ut must be finite".to_string());
    }
    validate_place_coords(lat_deg, lon_deg)?;
    if years_from_dob < 1 {
        return Err("years_from_dob must be >= 1".to_string());
    }
    let natal_lagna = lagna_longitude_for_eph(eph, birth_jd_ut, lat_deg, lon_deg);
    let lord_jd = birth_jd_ut + years_from_dob as f64 * SIDEREAL_YEAR_DAYS;
    let lord_pos = positions_at(
        eph,
        lord_jd,
        lagna_longitude_for_eph(eph, lord_jd, lat_deg, lon_deg),
    )?;
    let night = is_night_at_place(eph, lord_jd, tz_hours, lat_deg, lon_deg)?;
    lord_from_chart(
        &lord_pos,
        sign_of_longitude(natal_lagna).0,
        years_from_dob,
        night,
    )
}

/// Combined annual computation at a known birthplace: chart +
/// sahams (saham.py formulas at pravesh positions, night at
/// pravesh) + yogas. Mirrors `service.tajaka_annual`'s sections,
/// with the saham section ported from `saham.py` directly (the
/// service wrapper's sahams are always `{}` — see module docs).
pub fn tajaka_annual<E: Ephemeris>(
    eph: &E,
    birth_jd_ut: f64,
    tz_hours: f64,
    target_year: i64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<TajakaAnnual, String> {
    let chart = annual_chart_at_place(eph, birth_jd_ut, tz_hours, target_year, lat_deg, lon_deg)?;
    let pos = chart.positions();
    Ok(TajakaAnnual {
        sahams: saham::sahams(&pos, chart.night_time_at_pravesh),
        yogas: yoga::tajaka_yogas(&pos),
        chart,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Delhi birth 01/01/1990 12:34 +5:30 (UT JD).
    pub(crate) const JD: f64 = 2447892.794444;
    pub(crate) const LAT: f64 = 28.6139;
    pub(crate) const LON: f64 = 77.209;

    /// Stub ephemeris: linear Sun/Moon anchored at the Delhi oracle
    /// values, other planets fixed at their Delhi values. Sun rate
    /// is one sidereal revolution per 365.256364 d, Moon one per
    /// 27.321661 d. Fixed planets have zero speed
    /// (retrograde=false) — a stub artefact, documented.
    pub(crate) struct StubEphemeris;

    impl Ephemeris for StubEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            let dt = jd_ut - JD;
            let lon = match planet {
                0 => 256.889783 + dt * 360.0 / 365.256364,
                1 => 306.782481 + dt * 360.0 / 27.321661,
                2 => 226.144113,
                3 => 272.007354,
                4 => 71.452499,
                5 => 282.526930,
                6 => 261.919973,
                7 => 294.725163,
                8 => 114.725163,
                _ => return Err(format!("unknown planet {planet}")),
            };
            Ok(lon.rem_euclid(360.0))
        }
    }

    /// Station stub: Mercury's longitude is
    /// `272.007354 - 0.05·dt + dt³` around [`JD`], so at `JD` its exact
    /// backend speed is -0.05°/day (retrograde) while the old ±0.5-day
    /// central difference gives +0.2°/day (prograde). Other planets
    /// match [`StubEphemeris`].
    pub(crate) struct StationEphemeris;

    impl Ephemeris for StationEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            if planet == 3 {
                let dt = jd_ut - JD;
                return Ok((272.007354 - 0.05 * dt + dt.powi(3)).rem_euclid(360.0));
            }
            StubEphemeris.planet_longitude(jd_ut, planet)
        }

        fn planet_longitude_speed_deg_day(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            if planet == 3 {
                let dt = jd_ut - JD;
                return Ok(-0.05 + 3.0 * dt * dt);
            }
            let before = self.planet_longitude(jd_ut - 0.5, planet)?;
            let after = self.planet_longitude(jd_ut + 0.5, planet)?;
            Ok((after - before + 180.0).rem_euclid(360.0) - 180.0)
        }
    }

    #[test]
    fn lagna_formula_matches_delhi_oracle() {
        // Tightened from 0.01° after the apparent-sidereal-time +
        // Swiss-consistent-ayanamsa upgrade (measured diff at this
        // JD is ~0.0002°; see six-sample test below).
        let got = lagna_longitude_deg(JD, LAT, LON);
        let diff = (got - 355.888558).abs();
        assert!(
            diff <= 0.002,
            "lagna {got} vs oracle 355.888558 (diff {diff})"
        );
    }

    /// Annual lagna formula vs the six recorded oracle values in
    /// `parity/tajaka_vectors.json` (service `tajaka_annual`
    /// `annual_lagna.longitude_deg`, i.e. `swe.houses_ex` sidereal
    /// ascendant at the exact pravesh JDs — pravesh instants are
    /// already exact, so this isolates the lagna model). Goal
    /// ≤ 0.002° on every sample (measured ≤ 0.0003°).
    #[test]
    fn lagna_matches_oracle_on_all_six_samples() {
        // (pravesh JD(UT), lat, lon, oracle lagna longitude deg)
        let samples: [(f64, f64, f64, f64); 6] = [
            (2447892.794444, 28.6139, 77.209, 355.888558), // Delhi >1990 (birth)
            (2461042.027322, 28.6139, 77.209, 85.165001),  // Delhi >2026
            (2451604.270139, 19.076, 72.8777, 210.706787), // Mumbai >2000 (birth)
            (2461100.938594, 19.076, 72.8777, 100.342128), // Mumbai >2026
            (2461040.822917, -33.8688, 151.2093, 57.292245), // Sydney >2025 (birth)
            (2461406.081862, -33.8688, 151.2093, 172.060126), // Sydney >2026
        ];
        for (jd, lat, lon, oracle) in samples {
            let got = lagna_longitude_deg(jd, lat, lon);
            let diff = (got - oracle + 540.0).rem_euclid(360.0) - 180.0;
            assert!(
                diff.abs() <= 0.002,
                "lagna at JD {jd}: got {got:.6}, oracle {oracle:.6}, diff {diff:+.6} deg"
            );
        }
    }

    /// End-to-end real-ephemeris check of the lagna upgrade:
    /// annual lagna ≤ 0.002° vs the recorded oracle values on all
    /// six samples, plus a lagna-coefficient-2 saham spot check
    /// (roga = 2·lagna − Moon: expected value rebuilt from the
    /// oracle lagna and the vector Moon longitude; tolerance
    /// 0.004° = 2× the lagna goal, planet longitudes themselves
    /// being parity-exact). Requires the PyJHora .se1 files:
    /// `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn lagna_and_roga_saham_match_oracle_real_ephemeris() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, ephe_dir);
        // (label, birth local tuple, tz, lat, lon, target,
        //  oracle lagna deg, oracle Moon full_degree deg)
        let samples: [(&str, (i64, i64, i64, f64), f64, f64, f64, i64, f64, f64); 6] = [
            (
                "Delhi>1990",
                (1990, 1, 1, 12.566667),
                5.5,
                28.6139,
                77.209,
                1990,
                355.888558,
                306.782481,
            ),
            (
                "Delhi>2026",
                (1990, 1, 1, 12.566667),
                5.5,
                28.6139,
                77.209,
                2026,
                85.165001,
                50.414670,
            ),
            (
                "Mumbai>2000",
                (2000, 2, 29, 23.983333),
                5.5,
                19.076,
                72.8777,
                2000,
                210.706787,
                254.876156,
            ),
            (
                "Mumbai>2026",
                (2000, 2, 29, 23.983333),
                5.5,
                19.076,
                72.8777,
                2026,
                100.342128,
                110.954352,
            ),
            (
                "Sydney>2025",
                (2025, 12, 31, 18.75),
                11.0,
                -33.8688,
                151.2093,
                2025,
                57.292245,
                32.387909,
            ),
            (
                "Sydney>2026",
                (2025, 12, 31, 18.75),
                11.0,
                -33.8688,
                151.2093,
                2026,
                172.060126,
                175.059737,
            ),
        ];
        let wrap = |d: f64| (d + 540.0).rem_euclid(360.0) - 180.0;
        for (label, tuple, tz, lat, lon, target, oracle_lagna, oracle_moon) in samples {
            let birth_ut = jyotish_core::tuple_to_jd_local(tuple) - tz / 24.0;
            let chart = annual_chart_at_place(&eph, birth_ut, tz, target, lat, lon).unwrap();
            let lagna_diff = wrap(chart.lagna_longitude_deg - oracle_lagna);
            assert!(
                lagna_diff.abs() <= 0.002,
                "{label}: lagna diff {lagna_diff:+.6} deg"
            );
            // Roga spot check from oracle quantities.
            let expected_roga = (2.0 * oracle_lagna - oracle_moon).rem_euclid(360.0);
            let annual = crate::tajaka_annual(&eph, birth_ut, tz, target, lat, lon).unwrap();
            let (_, roga) = annual
                .sahams
                .iter()
                .find(|(n, _)| n == "roga")
                .expect("roga saham");
            let roga_diff = wrap(*roga - expected_roga);
            assert!(
                roga_diff.abs() <= 0.004,
                "{label}: roga {roga:.6} vs oracle-built {expected_roga:.6} (diff {roga_diff:+.6})"
            );
        }
    }

    #[test]
    fn pravesh_birth_year_is_birth_jd() {
        let eph = StubEphemeris;
        let chart = annual_chart_at_place(&eph, JD, 5.5, 1990, LAT, LON).unwrap();
        assert!(
            (chart.pravesh_jd_ut - JD).abs() < 1e-9,
            "birth-year pravesh must be the birth JD"
        );
        assert_eq!(chart.years_from_birth, 1);
        assert_eq!(chart.lagna_sign, 11); // Pisces, as in the vectors
        let sun = &chart.planets[0];
        assert!((sun.full_degree - 256.889783).abs() < 1e-6);
        assert_eq!(sun.house_from_annual_lagna, 10);
        assert!(chart.planets[7].retrograde && chart.planets[8].retrograde);
    }

    #[test]
    fn pravesh_next_year_within_two_days_linear_stub() {
        // Under the stub's linear Sun the exact return is one
        // sidereal year (365.256364 d) after birth; the tolerance
        // is the documented 2-day bound from the brief.
        let eph = StubEphemeris;
        let chart = annual_chart_at_place(&eph, JD, 5.5, 1991, LAT, LON).unwrap();
        let expect = JD + 365.256364;
        assert!(
            (chart.pravesh_jd_ut - expect).abs() < 2.0,
            "pravesh {} vs linear expectation {expect}",
            chart.pravesh_jd_ut
        );
        // Not clamped to the target calendar year is exercised by
        // construction (no clamp exists); the 1991 crossing under
        // linearity lands in Dec 1990/Jan 1991 either way.
        assert_eq!(chart.years_from_birth, 2);
    }

    #[test]
    fn muntha_sign_advances_from_natal_lagna_by_completed_years() {
        let eph = StubEphemeris;
        let c1990 = annual_chart_at_place(&eph, JD, 5.5, 1990, LAT, LON).unwrap();
        // Natal lagna Pisces (11), completed years 0 at birth year -> 11.
        assert_eq!(c1990.muntha_sign, 11);
        let c2026 = annual_chart_at_place(&eph, JD, 5.5, 2026, LAT, LON).unwrap();
        // 11 + 36 completed years = 47 mod 12 = 11 (returns to natal).
        assert_eq!(c2026.muntha_sign, 11);
        assert_eq!(muntha_sign(11, 0), 11);
        assert_eq!(muntha_sign(11, 36), 11);
        assert_eq!(muntha_sign(11, 1), 0);
        assert_eq!(muntha_sign(11, 50), 1); // (11+50)%12 = 1
    }

    #[test]
    fn target_before_birth_errors() {
        let eph = StubEphemeris;
        let err = annual_chart_at_place(&eph, JD, 5.5, 1989, LAT, LON).unwrap_err();
        assert!(
            err.contains("target_year must be after birth year"),
            "{err}"
        );
    }

    #[test]
    fn backward_pravesh_errors() {
        // No backward/previous-year pravesh exists in the Python
        // service (years >= 1 only) or here: pinned Err behaviour.
        let eph = StubEphemeris;
        for years in [0i64, -1, -25] {
            let err = pravesh_jd_ut(&eph, JD, years).unwrap_err();
            assert!(
                err.contains("target_year must be after birth year"),
                "{err}"
            );
        }
    }

    #[test]
    fn pravesh_mesha_sun_near_zero_stub() {
        // Stub Sun placed at 0.334° (the longitude of the measured
        // oracle Mesha-glitch case): the 360°→0° wrap must not
        // disturb the crossing search (signed-delta bisection).
        // The oracle's Lagrange interpolation loses up to 52 h
        // here (see module docs); this crate returns the exact
        // linear-stub crossing.
        let eph = StubEphemeris;
        let dt: f64 = (0.334263_f64 - 256.889783).rem_euclid(360.0) * (365.256364 / 360.0);
        let birth = JD + dt;
        let sun = eph.planet_longitude(birth, 0).unwrap();
        assert!((sun - 0.334263).abs() < 1e-6, "stub sun {sun}");
        let got = pravesh_jd_ut(&eph, birth, 2).unwrap();
        assert!(
            (got - (birth + 365.256364)).abs() < 0.01,
            "mesha pravesh {got} vs linear expectation {}",
            birth + 365.256364
        );
    }

    #[test]
    fn pravesh_dec31_spills_into_january_stub() {
        // 31-Dec 23:59 local birth: next solar return crosses the
        // year boundary (real-ephemeris oracle: 2002-01-01 local).
        // No clamping to the target calendar year.
        let eph = StubEphemeris;
        let birth_ut = jyotish_core::tuple_to_jd_local((2000, 12, 31, 23.983333)) - 5.5 / 24.0;
        let chart = annual_chart_at_place(&eph, birth_ut, 5.5, 2001, LAT, LON).unwrap();
        let (y, m, d, _) = jd_ut_to_local_tuple(chart.pravesh_jd_ut, 5.5);
        let ymd = (y, m, d);
        assert_eq!(ymd, (2002, 1, 1), "pravesh local ymd={ymd:?}");
    }

    #[test]
    fn pravesh_feb29_leap_stub() {
        // Feb-29 birth: solar return falls on Feb 28 in non-leap
        // years and Feb 29 again in the next leap year (linear
        // stub: exactly birth + k*365.256364 d).
        let eph = StubEphemeris;
        let birth_ut = jyotish_core::tuple_to_jd_local((2000, 2, 29, 12.566667)) - 5.5 / 24.0;
        let c2001 = annual_chart_at_place(&eph, birth_ut, 5.5, 2001, LAT, LON).unwrap();
        let (y, m, d, _) = jd_ut_to_local_tuple(c2001.pravesh_jd_ut, 5.5);
        let ymd = (y, m, d);
        assert_eq!(ymd, (2001, 2, 28), "2001 pravesh ymd={ymd:?}");
        let c2004 = annual_chart_at_place(&eph, birth_ut, 5.5, 2004, LAT, LON).unwrap();
        let (y, m, d, _) = jd_ut_to_local_tuple(c2004.pravesh_jd_ut, 5.5);
        let ymd = (y, m, d);
        assert_eq!(ymd, (2004, 2, 29), "2004 pravesh ymd={ymd:?}");
    }

    #[test]
    fn polar_latitude_stays_finite_stub() {
        // Oracle raises swe.houses_ex Error near the poles (and in
        // its sunrise() call); the geometric formulas here stay
        // finite — documented divergence (module docs). Pin it.
        let eph = StubEphemeris;
        let chart = annual_chart_at_place(&eph, JD, 0.0, 1991, 89.9, 0.0).unwrap();
        assert!(chart.lagna_longitude_deg.is_finite());
        assert!(
            (chart.pravesh_jd_ut - (JD + 365.256364)).abs() < 2.0,
            "polar pravesh {}",
            chart.pravesh_jd_ut
        );
        let lagna = lagna_longitude_deg(JD, 90.0, 0.0);
        assert!(
            lagna.is_finite() && (0.0..360.0).contains(&lagna),
            "{lagna}"
        );
    }

    /// Real-ephemeris pravesh edge cases vs independent
    /// `swe.solcross_ut` (TRUEPOS) truth recorded from the Python
    /// oracle at probe time. Goal: within 1 h. Note the two Mesha
    /// cases: Python `tajaka.annual_chart` itself returns
    /// 2448360.109861 / 2448359.317350 for these births (−27.5 h /
    /// −52.5 h from truth — the `__next_solar_jd` Lagrange defect
    /// documented in the module docs, deliberately not replicated).
    /// Requires `JHORA_EPHE_DIR`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn edge_pravesh_matches_solcross_truth_real_ephemeris() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, ephe_dir);
        // (label, birth local tuple, tz, lat, lon, target, truth pravesh JD local)
        let cases: [(&str, (i64, i64, i64, f64), f64, f64, f64, i64, f64); 6] = [
            (
                "mesha0414_1200",
                (1990, 4, 14, 12.0),
                5.5,
                LAT,
                LON,
                1991,
                2448361.254703,
            ),
            (
                "mesha0414_1800",
                (1990, 4, 14, 18.0),
                5.5,
                LAT,
                LON,
                1991,
                2448361.504541,
            ),
            (
                "dec31_2359",
                (2000, 12, 31, 23.983333),
                5.5,
                LAT,
                LON,
                2001,
                2452275.757857,
            ),
            (
                "feb29_y2",
                (2000, 2, 29, 12.566667),
                5.5,
                LAT,
                LON,
                2001,
                2451969.278172,
            ),
            (
                "feb29_y5",
                (2000, 2, 29, 12.566667),
                5.5,
                LAT,
                LON,
                2004,
                2453065.045196,
            ),
            (
                "aphelion",
                (1990, 7, 4, 12.0),
                5.5,
                LAT,
                LON,
                1991,
                2448442.261447,
            ),
        ];
        for (label, tuple, tz, lat, lon, target, truth_local) in cases {
            let birth_ut = jyotish_core::tuple_to_jd_local(tuple) - tz / 24.0;
            let chart = annual_chart_at_place(&eph, birth_ut, tz, target, lat, lon).unwrap();
            let got_local = chart.pravesh_jd_ut + tz / 24.0;
            let diff_h = (got_local - truth_local).abs() * 24.0;
            eprintln!(
                "{label}: rust local JD {got_local:.6} vs truth {truth_local:.6} diff {diff_h:.4}h"
            );
            assert!(
                diff_h <= 1.0,
                "{label}: pravesh diff {diff_h:.3}h > 1h goal"
            );
        }
    }

    #[test]
    fn brief_signature_without_place_errors_for_stub() {
        // The stub has no planet 9 and no place is available, so the
        // ascendant cannot be resolved; the error must say so.
        let eph = StubEphemeris;
        let err = annual_chart(&eph, JD, 5.5, 1990).unwrap_err();
        assert!(err.contains("annual_chart_at_place"), "{err}");
    }

    #[test]
    fn lord_of_year_runs_on_stub() {
        // The lord chart is evaluated one sidereal year after birth
        // per inclusive year; under the stub it must produce either
        // a lord id or the documented KeyError-class error, never
        // panic. (The oracle's Delhi-1990 raw value is "2" on the
        // real ephemeris; the stub's fixed planets make this a
        // smoke test only.)
        let eph = StubEphemeris;
        let chart = annual_chart_at_place(&eph, JD, 5.5, 1990, LAT, LON).unwrap();
        assert!((chart.lord_chart_jd_ut - (JD + SIDEREAL_YEAR_DAYS)).abs() < 1e-9);
        match chart.lord_of_year() {
            Ok(v) => assert!((0..=8).contains(&v), "lord {v}"),
            Err(e) => assert!(e.starts_with("KeyError:"), "{e}"),
        }
    }

    #[test]
    fn combustion_includes_moon_classical_orb_and_wraps_boundary() {
        let base = ChartPositions {
            lons: [10.0, 180.0, 180.0, 180.0, 180.0, 180.0, 180.0, 180.0, 180.0],
            lagna_lon: 0.0,
        };

        // Moon 15° from the Sun: outside the classical 12° Moon orb
        // (PyJHora's negative-index [-1] quirk gave 15°).
        let mut pos = base;
        pos.lons[1] = 25.0;
        assert_eq!(planets_in_combustion_positions(&pos), Vec::<u8>::new());

        // Moon 10° from the Sun: inside the 12° orb.
        pos.lons[1] = 20.0;
        assert_eq!(planets_in_combustion_positions(&pos), vec![1]);

        // Inclusive 12° boundary, just outside is not combust.
        pos.lons[1] = 22.0;
        assert_eq!(planets_in_combustion_positions(&pos), vec![1]);
        pos.lons[1] = 22.001;
        assert_eq!(planets_in_combustion_positions(&pos), Vec::<u8>::new());

        // 0°/360° wrap: Sun 359.5° + Mercury 0.5° -> 1° separation.
        let wrap_pos = ChartPositions {
            lons: [359.5, 180.0, 180.0, 0.5, 180.0, 180.0, 180.0, 180.0, 180.0],
            lagna_lon: 0.0,
        };
        assert_eq!(planets_in_combustion_positions(&wrap_pos), vec![3]);
    }

    #[test]
    fn combustion_uses_per_planet_table_orbs() {
        // COMBUSTION_RANGE indexed by planet - 1: Moon..Saturn =
        // 12, 17, 14, 11, 10, 15 degrees. Sun at 100°, each planet
        // placed exactly on the inside/outside boundary of its orb.
        let cases: [(u8, f64, f64); 6] = [
            (1, 12.0, 12.5), // Moon 12°
            (2, 17.0, 17.5), // Mars 17°
            (3, 14.0, 14.5), // Mercury 14°
            (4, 11.0, 11.5), // Jupiter 11°
            (5, 10.0, 10.5), // Venus 10°
            (6, 15.0, 15.5), // Saturn 15°
        ];
        for (p, inside, outside) in cases {
            let mut lons = [180.0; 9];
            lons[0] = 100.0;
            lons[p as usize] = 100.0 + inside;
            let pos = ChartPositions {
                lons,
                lagna_lon: 0.0,
            };
            assert_eq!(
                planets_in_combustion_positions(&pos),
                vec![p],
                "planet {p} just inside {inside}° orb"
            );
            lons[p as usize] = 100.0 + outside;
            let pos = ChartPositions {
                lons,
                lagna_lon: 0.0,
            };
            assert!(
                planets_in_combustion_positions(&pos).is_empty(),
                "planet {p} just outside {outside}° orb"
            );
        }
    }

    #[test]
    fn retrograde_uses_exact_backend_speed_at_station() {
        let eph = StationEphemeris;
        let exact_speed = eph.planet_longitude_speed_deg_day(JD, 3).unwrap();
        assert!(
            (exact_speed - (-0.05)).abs() < 1e-12,
            "exact speed {exact_speed}"
        );
        let before = eph.planet_longitude(JD - 0.5, 3).unwrap();
        let after = eph.planet_longitude(JD + 0.5, 3).unwrap();
        let fd = (after - before + 540.0).rem_euclid(360.0) - 180.0;
        assert!(
            fd > 0.0,
            "central difference should disagree (prograde), got {fd}"
        );

        assert!(is_retrograde_at(&eph, JD, 3).unwrap());
        assert!(is_retrograde_at(&eph, JD - 0.1, 3).unwrap()); // speed -0.02
        assert!(!is_retrograde_at(&eph, JD - 0.2, 3).unwrap()); // speed +0.07

        // Annual chart positions path consumes the same exact speed
        // (via planet_longitude_and_speed) at the pravesh = birth JD.
        let chart = annual_chart_at_place(&eph, JD, 5.5, 1990, LAT, LON).unwrap();
        assert!(
            chart.planets[3].retrograde,
            "Mercury must be retrograde from exact backend speed"
        );
        assert!(!chart.planets[0].retrograde);
        assert!(!chart.planets[1].retrograde);
        assert!(chart.planets[7].retrograde && chart.planets[8].retrograde);
    }

    #[test]
    fn stronger_owner_uses_executable_rule2_aspects() {
        // Distinguishing case (Delhi D9 snapshot fed as a rasi-style
        // chart): Saturn exalted in Libra vs Rahu in Leo for
        // Aquarius ownership. The dead simultaneous-equality Rule-2
        // variant (house.py:525-531, inside the docstring opened at
        // :524) ties (0,0) and Rule-3 exaltation would pick Saturn
        // (6); the executable aspect-counting Rule-2 (:502-523)
        // counts Mercury+Jupiter aspecting Leo via raasi drishti
        // (2 vs 0) and picks Rahu (7). Python oracle recorded
        // directly: house._stronger_planet_new(h_to_p, 6, 7) == 7,
        // house.house_owner_from_planet_positions(pp, 10) == 7,
        // aspected_planets_of_the_raasi(Libra)=[7,8], (Leo)=[3,4,5,6].
        let pos = ChartPositions {
            lons: [
                5.0 * 30.0 + 2.008050065148211,   // Sun Vi
                8.0 * 30.0 + 1.0423327669212767,  // Moon Sg
                7.0 * 30.0 + 25.297015068214108,  // Mars Sc
                9.0 * 30.0 + 18.066181544425717,  // Mercury Cp
                9.0 * 30.0 + 13.072489394043956,  // Jupiter Cp
                0.0 * 30.0 + 22.742372225607028,  // Venus Ar
                6.0 * 30.0 + 17.279758386257754,  // Saturn Li (exalted)
                4.0 * 30.0 + 12.526463739358917,  // Rahu Le
                10.0 * 30.0 + 12.526463739358917, // Ketu Aq
            ],
            lagna_lon: 10.0 * 30.0 + 22.997023100235197,
        };
        assert_eq!(stronger_planet(&pos, 6, 7), 7);
        assert_eq!(house_owner(&pos, 10), 7);
    }

    #[test]
    fn place_coordinate_ranges_are_validated() {
        let eph = StubEphemeris;
        // Out-of-range latitudes/longitudes are rejected before any
        // chart work (service place contract: |lat| <= 90,
        // |lon| <= 180).
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, 500.0, 0.0).is_err());
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, 91.0, 0.0).is_err());
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, -91.0, 0.0).is_err());
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, 0.0, 400.0).is_err());
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, 0.0, -181.0).is_err());
        // Boundary values are accepted; the poles are allowed and the
        // geometric formulas stay finite (lagna is ill-conditioned
        // there, documented at annual_chart_at_place).
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, 90.0, 180.0).is_ok());
        assert!(annual_chart_at_place(&eph, JD, 5.5, 1990, -90.0, -180.0).is_ok());
        // The lord entry point shares the same guard.
        assert!(lord_of_the_year(&eph, JD, 5.5, 91.0, 0.0, 1).is_err());
        assert!(lord_of_the_year(&eph, JD, 5.5, 0.0, 400.0, 1).is_err());
        assert!(lord_of_the_year(&eph, JD, 5.5, 0.0, -181.0, 1).is_err());
    }

    /// Reproducible check of the documented fitting claims for
    /// [`nutation_deg`] and [`lahiri_ayanamsa_deg`] over their
    /// 1989-2031 validity window.
    ///
    /// Oracle table generated read-only with pyswisseph 2.10.03 +
    /// PyJHora `.se1` files, by the same recovery method the
    /// coefficients were fitted to:
    /// * `swiss_ayan` = `swe.get_ayanamsa_ut(jd)` (Lahiri mode);
    /// * `dpsi_fit` / `deps_fit` = nutation in longitude / obliquity
    ///   implied by the Swiss `swe.houses_ex` tropical ascendant:
    ///   least-squares fit of (local sidereal time, obliquity) to the
    ///   ascendants at latitudes [0, 28.6139, 60] around mean
    ///   GMST / mean obliquity, then `GAST-GMST = dpsi*cos(eps)` and
    ///   `deps = eps - mean_eps` (identical to the fit that produced
    ///   the ported 19-term series).
    /// * Grid: 15 Jan and 15 Jul of every second year, 1989-2031
    ///   (44 points; holdout split at 2011-01-01).
    ///
    /// No ephemeris files are needed at test time (the oracle values
    /// are embedded), so this test is deliberately not ignored; the
    /// provenance above makes it reproducible by re-running the
    /// generator. Asserts the documented bounds and prints actuals.
    #[test]
    fn fitted_nutation_ayanamsa_residuals_within_claims() {
        // (jd_ut, swiss Lahiri ayanamsa deg, dpsi arcsec, deps arcsec)
        const TABLE: [(f64, f64, f64, f64); 44] = [
            (2447541.5, 23.7060426, 7.459, 8.055),
            (2447722.5, 23.7136069, 9.770, 7.195),
            (2448271.5, 23.7363762, 16.151, 3.925),
            (2448452.5, 23.7436182, 17.300, 2.670),
            (2449002.5, 23.7648335, 17.947, -1.935),
            (2449183.5, 23.7714883, 16.986, -3.560),
            (2449732.5, 23.7912654, 12.595, -7.460),
            (2449913.5, 23.7975500, 10.300, -8.310),
            (2450463.5, 23.8162174, 1.777, -9.630),
            (2450644.5, 23.8222150, -1.554, -9.665),
            (2451193.5, 23.8410280, -9.417, -7.940),
            (2451374.5, 23.8474035, -11.387, -6.855),
            (2451924.5, 23.8672783, -15.566, -2.595),
            (2452105.5, 23.8739284, -16.547, -1.170),
            (2452654.5, 23.8954251, -14.753, 3.265),
            (2452835.5, 23.9028371, -12.988, 4.600),
            (2453385.5, 23.9256528, -6.584, 7.825),
            (2453566.5, 23.9331214, -4.622, 8.315),
            (2454115.5, 23.9565136, 3.998, 8.460),
            (2454296.5, 23.9642971, 7.094, 8.030),
            (2454846.5, 23.9872984, 14.165, 5.650),
            (2455027.5, 23.9945132, 15.216, 4.365),
            (2455576.5, 24.0162663, 17.931, -0.130),
            (2455757.5, 24.0232545, 18.167, -1.725),
            (2456307.5, 24.0434534, 15.149, -5.890),
            (2456488.5, 24.0496946, 12.693, -7.080),
            (2457037.5, 24.0685806, 5.089, -9.430),
            (2457218.5, 24.0747495, 2.374, -9.790),
            (2457768.5, 24.0934571, -6.011, -8.825),
            (2457949.5, 24.0995477, -9.009, -8.025),
            (2458498.5, 24.1189458, -14.769, -4.475),
            (2458679.5, 24.1256125, -15.695, -3.185),
            (2459229.5, 24.1467242, -15.428, 1.560),
            (2459410.5, 24.1537723, -14.981, 3.090),
            (2459959.5, 24.1761490, -10.025, 6.755),
            (2460140.5, 24.1837448, -7.604, 7.395),
            (2460690.5, 24.2072003, 1.095, 8.670),
            (2460871.5, 24.2147893, 3.492, 8.675),
            (2461420.5, 24.2379014, 11.096, 6.915),
            (2461601.5, 24.2454140, 13.215, 5.675),
            (2462151.5, 24.2677542, 17.900, 1.745),
            (2462332.5, 24.2747260, 18.076, 0.340),
            (2462881.5, 24.2952966, 16.526, -4.215),
            (2463062.5, 24.3018013, 15.020, -5.755),
        ];
        const AYAN_CLAIM_DEG: f64 = 6.5e-5;
        const DPSI_CLAIM_ARCSEC: f64 = 0.30;
        const DEPS_RMS_CLAIM_ARCSEC: f64 = 0.25;
        const HOLDOUT_START_JD: f64 = 2455562.5; // 2011-01-01

        let mut max_ayan = 0.0_f64;
        let mut max_dpsi = 0.0_f64;
        let mut max_dpsi_holdout = 0.0_f64;
        let mut max_deps = 0.0_f64;
        let mut sum_deps_sq = 0.0_f64;
        for &(jd, swiss_ayan, dpsi_as, deps_as) in TABLE.iter() {
            let ayan_res = (lahiri_ayanamsa_deg(jd) - swiss_ayan).abs();
            max_ayan = max_ayan.max(ayan_res);
            let (dpsi, deps) = nutation_deg(jd);
            let dpsi_res = (dpsi * 3600.0 - dpsi_as).abs();
            max_dpsi = max_dpsi.max(dpsi_res);
            if jd >= HOLDOUT_START_JD {
                max_dpsi_holdout = max_dpsi_holdout.max(dpsi_res);
            }
            let deps_res = deps * 3600.0 - deps_as;
            max_deps = max_deps.max(deps_res.abs());
            sum_deps_sq += deps_res * deps_res;
        }
        let rms_deps = (sum_deps_sq / TABLE.len() as f64).sqrt();
        eprintln!(
            "fitted residuals (n={}): max ayan {max_ayan:.3e} deg (claim {AYAN_CLAIM_DEG:.1e}); \
             max dpsi {max_dpsi:.4} arcsec (claim {DPSI_CLAIM_ARCSEC}), holdout 2011-2031 \
             {max_dpsi_holdout:.4}; deps rms {rms_deps:.4} arcsec (claim {DEPS_RMS_CLAIM_ARCSEC}), \
             max {max_deps:.4}",
            TABLE.len()
        );
        assert!(
            max_ayan <= AYAN_CLAIM_DEG,
            "ayanamsa residual {max_ayan:.3e} deg exceeds documented {AYAN_CLAIM_DEG:.1e}"
        );
        assert!(
            max_dpsi <= DPSI_CLAIM_ARCSEC,
            "dpsi residual {max_dpsi:.4} arcsec exceeds documented {DPSI_CLAIM_ARCSEC}"
        );
        assert!(
            max_dpsi_holdout <= DPSI_CLAIM_ARCSEC,
            "holdout dpsi residual {max_dpsi_holdout:.4} arcsec exceeds documented {DPSI_CLAIM_ARCSEC}"
        );
        assert!(
            rms_deps <= DEPS_RMS_CLAIM_ARCSEC,
            "deps rms {rms_deps:.4} arcsec exceeds documented {DEPS_RMS_CLAIM_ARCSEC}"
        );
    }
}
