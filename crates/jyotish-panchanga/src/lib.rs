// SPDX-License-Identifier: AGPL-3.0-or-later
//! Panchanga elements: tithi, yoga (nitya-yoga), karana, nakshatra,
//! sunrise/sunset, vaara and ascendant (Lagna), plus the extended limbs of
//! [`panchanga_extended_at`] (moonrise/moonset, lunar month, samvatsara,
//! rahu/yama/gulika kaala windows, durmuhurtam, abhijit, shubha hora and
//! amrit kaalam).
//!
//! Parity port of PyJHora `jhora/panchanga/drik.py` (`tithi`, `yogam`,
//! `karana`, `nakshatra`, `sunrise`, `sunset`, `vaara`) and the name tables /
//! index conventions in `app/service.py` (`panchanga_at`, `TITHI_NAMES`,
//! `YOGA_NAMES`), rewired onto the [`jyotish_ephem::Ephemeris`] trait
//! (planet IDs: 0 = Sun, 1 = Moon; longitudes sidereal degrees, per the
//! trait documentation).
//!
//! # Index conventions (deliberately mixed, mirroring the oracle)
//!
//! * Pure helpers and [`Panchanga`] fields `tithi_index` (1..=30),
//!   `yoga_index` (1..=27), `karana_index` (1..=60) and
//!   `Panchanga::nakshatra_index` (1..=27) are 1-based, as in drik/service.
//! * [`nakshatra_of`] re-exports `jyotish_core::nakshatra_pada` verbatim and
//!   is therefore 0-based (0..=26) with pada 1..=4. Use
//!   `Panchanga::nakshatra_index_0based` to convert back.
//! * `vaara` is 0 = Sunday .. 6 = Saturday (`drik.vaara` /
//!   `drik.civil_weekday`).
//!
//! # Boundary semantics: floor+1 here, ceil in drik
//!
//! drik's planet-speed paths compute e.g. `ceil(elongation / 12)` for tithi.
//! For every non-boundary elongation that equals `floor(elongation / 12) + 1`,
//! which is the formula specified for this crate. They differ *only* when
//! the elongation (resp. sun+moon sum, elongation/6 for karana) is an exact
//! multiple of the span: drik then yields the previous index (and 0 at exact
//! new moon), this crate yields the next index (1 at exact new moon). All
//! eight `parity/panchanga_vectors.json` samples are strictly interior and
//! agree under both conventions.
//!
//! # Instant vs sunrise evaluation
//!
//! In the oracle the default is `const.use_planet_speed_for_panchangam_end_timings
//! = True`, under which `drik.tithi` / `drik.yogam` evaluate the Sun/Moon at
//! the instant `jd` itself. (The legacy Lagrange paths evaluate at sunrise;
//! they are not the default and do not match the generated vectors for
//! evening events.) This crate therefore evaluates tithi/yoga/karana/
//! nakshatra at the supplied instant, and uses sunrise only for the
//! sunrise->sunrise vaara. `drik.karana`'s "second half of the tithi" test
//! compares the local time against the tithi's temporal midpoint; with
//! locally constant relative speed that is the elongation midpoint (6° into
//! the tithi), i.e. `floor(elongation / 6) + 1`. This reproduces
//! `karana_raw[0]` for all eight parity samples; near a half-tithi boundary
//! a strongly accelerating relative motion could in principle make the
//! oracle's time-midpoint test differ by one karana.
//!
//! # Sunrise/sunset criterion (oracle evidence, not -0.583°)
//!
//! `drik.sunrise`/`sunset` call Swiss Ephemeris `swe.rise_trans` with flags
//! built in `jhora/utils.py:set_flags_for_rise_set` from the defaults
//! `RISE_SET_USE_DISC_CENTER_FOR_RISING = True`,
//! `RISE_SET_USE_REFRACTION = False`, `RISE_SET_HINDU_RISING = True`
//! (`jhora/const.py`). Swiss Ephemeris defines `SE_BIT_HINDU_RISING` as
//! `SE_BIT_DISC_CENTER | SE_BIT_NO_REFRACTION | SE_BIT_GEOCTR_NO_ECL_LAT`:
//! the *centre* of the disc at the *geometric* (unrefracted, geocentric)
//! horizon, i.e. altitude 0.0°.
//!
//! This is empirically decisive on `parity/panchanga_vectors.json`: at all
//! 16 vector sunrise/sunset JDs, the sun's geometric altitude computed with
//! tropical longitude = (vector sidereal longitude extrapolated to the
//! event) + Lahiri ayanamsa is 0.000° ± 0.012° (a few seconds of time),
//! whereas -0.583° would put every event 176-323 s away (date/latitude
//! dependent) and break a ±180 s parity check at equatorial/high-latitude
//! sites. [`SUNRISE_ALTITUDE_DEG`] is therefore 0.0. (The -0.583° figure in
//! the porting brief matches e.g. a disc-bottom-plus-refraction style
//! convention, not this oracle's configured flags.)
//!
//! # Sidereal trait longitudes vs tropical RA/declination
//!
//! Declination/right ascension need a *tropical* ecliptic longitude, while
//! the ephemeris trait returns sidereal longitudes and the oracle vectors
//! are Lahiri sidereal (`service.setup_profile({"ayanamsa": "Lahiri", ...})`).
//! [`panchanga_at`]/[`sunrise_jd_ut`] therefore add the Lahiri ayanamsa
//! ([`lahiri_ayanamsa_deg`], a linear formula validated against the vectors
//! to ~0.01°, i.e. a few seconds of sunrise time) before computing RA/dec.
//! Getting this wrong shifts sunrise by ~23.8° of RA (~95 minutes). Callers
//! whose ephemeris already returns tropical longitudes, or who need another
//! ayanamsa or altitude, should use [`panchanga_at_with_ayanamsa`] /
//! [`sunrise_jd_ut_with_ayanamsa`] with an explicit constant offset
//! (0.0 for tropical input). The offset affects only the sunrise/sunset
//! conversion; tithi/yoga/karana/nakshatra always use the ephemeris
//! longitudes as returned (tithi/karana are differences, so the frame
//! cancels; yoga/nakshatra are sidereal in the oracle).
//!
//! Remaining sunrise approximations vs Swiss Ephemeris: mean (not apparent,
//! i.e. no nutation) sidereal time, constant J2000 obliquity, geocentric
//! position, no refraction, no elevation/parallax. Each is worth at most a
//! few seconds for the Sun; the search itself bisects to <0.5 s.
//!
//! # Exact Swiss rise/set path (parity-preferred)
//!
//! [`rise_set_exact`] and the [`sunrise_jd_ut_exact`] family use the
//! backend's optional `Ephemeris::rise_set_hindu` capability. The
//! Swiss backend maps it to `swe_rise_trans` with PyJHora drik's exact
//! flag composition ([`jyotish_ephem::RiseSetOptions::hindu`]), seeded at local
//! midnight ([`exact_rise_set_seed_jd_ut`]). This reproduces
//! `drik.sunrise`/`sunset`/`moonrise`/`moonset`'s underlying C call
//! bit-for-bit (env-guarded test: 0.0 day diff at Delhi 1990) and is
//! the preferred path for parity work. The geometric bisection
//! helpers (`sunrise_jd_ut` etc.) remain the generic-[`Ephemeris`]
//! path for backends without `rise_trans` and for callers wanting the
//! physical elevation dip; the measured residual between the two is
//! under ~1.3 s at Delhi. Note the oracle is elevation-invariant under
//! the Hindu-rising bits (measured 0..8848 m identical), so the exact
//! path passes elevation through but it has no effect there.
//!
//! # Elevation, polar days and partial reports
//!
//! *Elevation.* Observer elevation defaults to 0 m (oracle parity). The
//! additive `*_at_elevation` / `*_with_elevation` variants lower the
//! crossing altitude by the horizon dip
//! `dip = acos(R / (R + h))` degrees ([`horizon_dip_deg`],
//! R = 6 371 000 m): ~0.45° at 200 m (~2 minutes of time) and ~1.44° at
//! 2000 m (~6–7 minutes at mid-latitudes) — not a sub-second effect.
//! Measured against the live oracle, however, `drik.sunrise` is
//! *elevation-invariant*: at Delhi 1990-01-01 the sunrise float-hours are
//! identical at elevation 0, 200, 1000, 2000 and even 8848 m, because the
//! Hindu-rising flags make `swe.rise_trans` geocentric
//! (`SE_BIT_GEOCTR_NO_ECL_LAT`), so the `geopos` elevation is ignored.
//! The elevation variants therefore implement the physical
//! observer-elevation correction on request and differ from the oracle
//! by the dip shift; elevation 0 (all default entry points) matches the
//! oracle.
//!
//! *Local-date contract.* [`sunrise_jd_ut`]/[`sunset_jd_ut`] return the
//! event *on the local calendar date* containing `jd_ut` (searched
//! `[local_midnight, local_midnight + 1d)`), and `Err` when there is
//! none (polar day/night, or a transition date whose sunrise falls on
//! an adjacent date). There is deliberately no adjacent-day fallback:
//! an event from a neighbouring date would silently corrupt vaara and
//! day-length consumers. (The Moon helpers differ: they mirror
//! `rise_trans`'s first-event-at/after-local-midnight anchoring.)
//!
//! *Partial reports at the poles.* [`panchanga_at`] and
//! [`panchanga_extended_at`] do not hard-fail when sunrise/sunset do not
//! occur: mirroring the service's per-limb best-effort behaviour, they
//! return `Ok` with the limbs that need no sunrise (tithi/yoga/karana/
//! nakshatra, evaluated at the instant), `sunrise_jd_ut`/`sunset_jd_ut`
//! set to the `f64::NAN` sentinel, and `sunrise_error`/`sunset_error`
//! recording why (service keys of the same names). `vaara` is the vedic
//! sunrise-to-sunrise weekday when sunrise exists, and falls back to
//! the civil weekday of the local date when it does not — the same
//! derivation `service.panchanga_at` uses for its `vara` field.
//! Sun-dependent extended windows are then empty (`durmuhurtam`,
//! `shubha_hora`, `amrit_kaalam`) or `(NaN, NaN)` pairs (`kaala_windows`
//! entries, `abhijit_muhurta`), and `lunar_month` carries the documented
//! sentinel with `lunar_month_error` set; moonrise/moonset failures
//! report via `moonrise_error`/`moonset_error` with NaN times. (The
//! oracle itself returns a garbage sentinel string at the poles —
//! `swe.rise_trans` yields a nonsense JD that drik formats as e.g.
//! `"06:30:00 (-2448247)"` — which we deliberately do not reproduce.)
//! Standalone [`sunrise_jd_ut`]/[`lunar_month_at`] still `Err`; callers
//! that already hold a sunrise (or need a polar instant-anchor fallback)
//! can use [`lunar_month_from_anchor`] instead.
//!
//! # Sign-entry (sankranti) searches
//!
//! [`previous_sun_sign_entry_jd_ut`]/[`next_sun_sign_entry_jd_ut`],
//! [`previous_sun_entry_into_sign_jd_ut`]/[`next_sun_entry_into_sign_jd_ut`],
//! [`previous_solar_year_jd_ut`]/[`next_solar_year_jd_ut`] (Mesha
//! sankranti) and the Moon counterparts port `drik.next_planet_entry_date`
//! (`jhora/panchanga/drik.py:3107`) and its sankranti wrappers
//! (:2418, :4210) onto the ephemeris trait, in UT JD (Python returns
//! local JDs). No service endpoint calls these helpers today (the
//! service's only sankranti-adjacent limb is samvatsara, whose internal
//! previous-Mesha search now shares this engine); the Moon variants
//! mirror drik-internal uses (e.g. panchaka, drik.py:3904). Deliberately
//! not ported: ascendant sign entry (`next_ascendant_entry_date`,
//! houses-based — the trait has no houses call), the `*_old` variants,
//! `next_planet_entry_date_general`'s nakshatra-target form (no service
//! caller; the service's nakshatra output is index/pada only), and
//! Python's Rahu boundary inversion.
//!
//! # drik.py coverage (remainder sweep)
//!
//! Ported here: the panchanga basics (tithi/yoga/karana/nakshatra
//! indices, sunrise/sunset, vaara), ascendant, extended limbs
//! (moonrise/set, lunar month, samvatsara, trikalam, durmuhurtam,
//! abhijit, shubha hora, full Gauri Choghadiya, North Indian
//! Choghadiya (standard Gauri day/night tables), amrit kaalam),
//! tithi/karana windows (planet-speed end times), sign-entry/
//! sankranti searches, and `next_solar_date` (Varsha solar return,
//! used by the service's Patyayini annual-dasha block).
//!
//! Deliberately not ported to this crate: nakshatra/yoga end-time
//! windows and weekday/lunar-year display derivations (only the
//! desktop-GUI horoscope calendar display consumes their end times;
//! the service exposes indices, plus karana window floats via
//! `karana_raw`, which [`karana_window_at`] covers); chart-layer
//! computations (planetary positions/speeds, bhava madhyas beyond
//! the ascendant, declinations, special lagnas/upagrahas,
//! varga charts — owned by the chart/core crates); dasha-layer
//! year-length/start helpers (owned by the dashas crate); the
//! traditional muhurta-extension family beyond the service's
//! panchanga/muhurta limbs (not reachable from those blocks);
//! eclipse searches (the service uses the dedicated eclipse module,
//! not drik's); profile-state setters (ayanamsa/node/list globals —
//! owned by the ephemeris backend, whose sidereal modes the trait
//! already applies; this crate's Lahiri conversion stays the
//! documented linear model); and legacy `*_old`/`*_new` Lagrange
//! duplicates superseded by the speed/bisection ports.
//!
//! # Ascendant (Lagna) ([`ascendant_deg`], [`ascendant_deg_sidereal_lahiri`])
//!
//! Ports `drik.ascendant(jd_local, place)` (`jhora/panchanga/drik.py`,
//! lines 1718-1735) as used by `app/service.py:chart_core` after
//! `setup_profile`: the oracle takes Swiss Ephemeris
//! `swe.houses_ex(jd_utc, lat, lon, flags = FLG_SWIEPH | FLG_SIDEREAL |
//! _rise_flags)[1][0]` — the ascendant cusp — with
//! `jd_utc = jd_local - tz/24`, and `setup_profile({"ayanamsa": "Lahiri"})`
//! having set the Swiss sidereal mode to `SE_SIDM_LAHIRI`. (Tropical
//! profiles take the `FLG_SWIEPH`-only branch; [`ascendant_deg`] with
//! `ayanamsa_deg = 0.0` covers that frame.) The ascendant is a pure
//! function of JD + latitude/longitude — no planet position is involved —
//! so, unlike the sunrise limbs, it needs no [`Ephemeris`] parameter (the
//! trait exposes only `planet_longitude`); see
//! [`ascendant_deg_sidereal_lahiri`].
//!
//! Formula orientation was verified against the oracle, not taken from
//! memory. The ascendant is the ecliptic longitude `lambda` whose unit
//! vector is orthogonal to the zenith direction (declination = latitude,
//! right ascension = local sidereal time `theta`):
//! `cos(theta)cos(lambda) + (sin(theta)cos(eps) + tan(lat)sin(eps))sin(lambda) = 0`.
//! Its eastern (rising) root is
//! `lambda_trop = atan2(cos(theta), -(sin(theta)cos(eps) + tan(lat)sin(eps)))`,
//! normalised to 0..360, and the sidereal ascendant subtracts the
//! ayanamsa. At the equator this gives LST 0 -> 90 deg, 90 -> 180 deg
//! (the point a quarter-turn east of the meridian is rising), as it
//! should. The rotated variant
//! `atan2(sin(theta)cos(eps) - tan(lat)sin(eps), cos(theta))` — which
//! would give 0 deg at LST 0, lat 0 — was run against
//! `drik.ascendant` and is wrong for the ascendant (off by 60-97 deg on
//! the test cases below); do not use it here.
//!
//! Frame/approximations mirror the rest of the crate: *mean* GMST ([`gmst_deg`],
//! no nutation/apparent sidereal time), constant J2000 obliquity
//! ([`OBLIQUITY_DEG`], not the obliquity of date), geometric horizon (no
//! refraction/elevation), and — for the Lahiri convenience function — the
//! linear [`lahiri_ayanamsa_deg`] model, as in the sunrise code. Measured
//! against the oracle `drik.ascendant` with Lahiri sidereal mode (signed
//! Rust-minus-oracle): Delhi 1990 +0.0027 deg, Sydney 2025 +0.0064 deg,
//! equator at J2000 +0.0055 deg. Substituting the exact Swiss ayanamsa
//! shrinks these to at most 0.0022 deg, so the residual is dominated by
//! the linear-vs-Swiss ayanamsa difference (0.005-0.007 deg),
//! secondarily by mean-vs-apparent sidereal time and the constant
//! obliquity. Latitude +-90 deg is degenerate (the horizon point is not
//! defined by this formula) and is not special-cased.
//!
//! The additive apparent-sidereal variant
//! [`ascendant_deg_sidereal_lahiri_apparent`] (published Meeus
//! 4-term nutation series + mean-obliquity polynomial + probe-fitted
//! Lahiri quadratic in longitude; see its docs for provenance and the
//! 1900–2050 validity span) measures ≤0.0009° against the same oracle
//! on a 1920–2045 grid, versus +0.0027°…+0.0064° for the mean form.
//! The mean form above is unchanged.
//!
//! # Extended limbs ([`panchanga_extended_at`])
//!
//! Mirrors the best-effort limbs of `service.panchanga_at` /
//! `service.muhurta_at` (ported from `drik.moonrise`/`moonset`,
//! `drik.lunar_month`, `drik.samvatsara`, `drik.trikalam`,
//! `drik.durmuhurtam`, `drik.abhijit_muhurta`, `drik.shubha_hora` and
//! `drik.amrit_kaalam`). All windows are returned as `(start, end)` UT JD
//! pairs (convert with `+ tz/24` for local JD); the oracle returns local
//! time strings, which are recoverable from the JDs.
//!
//! * Moonrise/moonset use the same altitude-0 Hindu-rising criterion as the
//!   Sun and the same local-midnight anchoring (first event at/after local
//!   midnight, so the event may fall on the next local date — drik prints
//!   such times with a `(+1)` suffix). The trait gives only the Moon's
//!   longitude, so declination is computed at ecliptic latitude 0; the
//!   oracle's rise/set flags (`SE_BIT_HINDU_RISING` =
//!   `SE_BIT_GEOCTR_NO_ECL_LAT | ...`) also ignore ecliptic latitude, so
//!   this approximation is smaller than the Moon's ±5° latitude suggests.
//!   Measured against the oracle at Delhi 1990-01-01 (real-ephemeris
//!   test below): moonrise off by 0.9 s, moonset by 1.3 s — the residual
//!   is dominated by mean-vs-apparent sidereal time and the linear
//!   Lahiri model, not by the missing ecliptic latitude.
//! * Lunar month index replicates `drik.lunar_month` exactly, including
//!   its `(solar_raasi + 1) % 12` quirk: when the Sun is in Aquarius at
//!   new moon the index is 0 (Phalguna) rather than 12. The oracle returns
//!   0 for e.g. Delhi 1990-03-01; [`LunarMonth::name`] maps 0 to
//!   "Phalguna", matching the Horoscope display path's `MONTH_LIST[-1]`.
//! * Samvatsara: the service calls `drik.samvatsara(jd, place)` with a JD
//!   float where a Date struct is expected, which raises in the oracle
//!   (`samvatsara_error: ValueError: Could not convert object to NumPy
//!   datetime` — verified against the live service), and even the proper
//!   Date call fails in this environment inside the Tamil-date conversion
//!   (hence the `(year - 1987) % 60` fallback patch in
//!   `horoscope/main.py`). This crate therefore ports the *intended*
//!   `drik.samvatsara` algorithm (previous Mesha sankranti year ->
//!   `(year - 1 - 1926) mod 60`) directly. The fallback agrees with it
//!   only on/after Mesha sankranti; before it (Jan–Apr) the fallback is
//!   one higher. The `samvatsara` String field mirrors the service's
//!   intended `str(drik.samvatsara(...))` (decimal index); the name is
//!   available from [`samvatsara_name`].

use jyotish_ephem::Ephemeris;

/// Proleptic-Gregorian civil day number re-exported from the verified
/// integer core (`jyotish_core::exact::civil_day_number`) for downstream
/// calendar helpers that already depend on this crate.
pub use jyotish_core::exact::civil_day_number;

/// Planet ID for the Sun in [`Ephemeris::planet_longitude`].
pub const SUN_ID: u8 = 0;
/// Planet ID for the Moon in [`Ephemeris::planet_longitude`].
pub const MOON_ID: u8 = 1;

/// Mean obliquity of the ecliptic (deg), J2000 value used for the
/// ecliptic-longitude -> RA/declination conversion.
pub const OBLIQUITY_DEG: f64 = 23.4392811;

/// Geometric altitude of the solar disc centre at sunrise/sunset, deg.
/// See the module documentation: 0.0 (disc centre, no refraction) is the
/// oracle criterion, *not* -0.583.
pub const SUNRISE_ALTITUDE_DEG: f64 = 0.0;

/// Solar centre altitude at apparent (civil) sunrise/sunset: upper limb
/// on the horizon with standard refraction, i.e. about -50 arcminutes.
pub const APPARENT_SUN_ALTITUDE_DEG: f64 = -0.833_333_333_333_333_4;

/// Solar rise/set convention.
///
/// * [`RiseSetMode::Hindu`] - PyJHora/Jagannatha Hora criterion: solar
///   disc centre, geometric horizon, no refraction (altitude 0.0).
/// * [`RiseSetMode::Apparent`] - civil/observational criterion: upper
///   limb with standard refraction (centre altitude about -0.8333 deg).
///
/// The crate-level functions default to `Hindu` (PyJHora parity), and the
/// current REST/engine request default is also `Hindu` (the service passes
/// `Hindu` unless the caller selects another mode). Callers can select
/// either mode explicitly via the `*_with_mode` variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiseSetMode {
    Hindu,
    Apparent,
}

impl RiseSetMode {
    /// Solar-centre altitude target for [`find_sun_event`].
    pub fn sun_altitude_deg(self) -> f64 {
        match self {
            RiseSetMode::Hindu => SUNRISE_ALTITUDE_DEG,
            RiseSetMode::Apparent => APPARENT_SUN_ALTITUDE_DEG,
        }
    }

    /// Parse `hindu` / `apparent` (case-insensitive).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "hindu" => Some(RiseSetMode::Hindu),
            "apparent" => Some(RiseSetMode::Apparent),
            _ => None,
        }
    }
}

/// Traditional Vedic clock values derived from sunrise/sunset.
///
/// This is the same derivation the hosted service exposes as
/// `vedic_time`: `ishta_ghati` is the time since the applicable sunrise
/// in ghatis (1 ghati = 24 minutes), split into ghati/vighati/vipal;
/// the day is split into 4 prahars and 15 muhurtas, the night into the
/// next 4 prahars and 15 muhurtas. It is a pure function of the three
/// event instants, so it is computed once in the engine and rendered by
/// every client.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VedicTime {
    /// Time since the applicable sunrise in ghatis, rounded to 4 dp.
    pub ishta_ghati: f64,
    pub ghati: u32,
    pub vighati: u32,
    pub vipal: u32,
    /// 1..=8 (day 1-4, night 5-8).
    pub prahar_num: u8,
    pub prahar_name: &'static str,
    /// Devanagari prahar name (the hosted service's field; emitted as
    /// proper Unicode here rather than the service's mojibake).
    pub prahar_sanskrit: &'static str,
    /// 1..=30 (day 1-15, night 16-30).
    pub muhurta_num: u8,
    pub muhurta_name: &'static str,
}

/// Eight prahar names, in day/night order. The English labels follow
/// the live hosted service; the Devanagari labels follow the classical
/// names.
pub const PRAHAR_NAMES: [(&str, &str); 8] = [
    ("purvaanha", "पूर्वाह्न"),
    ("madhyannha", "मध्याह्न"),
    ("aparanha", "अपराह्न"),
    ("saayankaala", "सायाह्न"),
    ("pradosha", "प्रदोष"),
    ("nishitha", "निशीथ"),
    ("triyaama", "त्रियामा"),
    ("ushaa", "उषा"),
];

/// Thirty muhurta names (15 day + 15 night), using the exact PyJHora
/// `const.muhurthas_of_the_day` keys in order.
pub const MUHURTA_NAMES: [&str; 30] = [
    "rudra",
    "aahi",
    "mithra",
    "pithra",
    "vasu",
    "varaaha",
    "vishvedeva",
    "vidhi",
    "sathamukhi",
    "puruhootha",
    "vaahini",
    "nakthanakaara",
    "varuna",
    "aaryaman",
    "bhaga",
    "girisha",
    "ajapaadha",
    "aahirbhudhnya",
    "pushya",
    "ashvini",
    "yama",
    "agni",
    "vidharth",
    "kanda",
    "adhithi",
    "jeeva",
    "vishnu",
    "dhyumadadhyuthi",
    "brahma",
    "samudhra",
];

fn round4(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

/// Compute the Vedic clock for `jd_ut` given the local date's sunrise,
/// sunset and the next sunrise, in the timezone `tz_hours` (offset
/// east of UT). Mirrors PyJHora `drik.vedic_time` default
/// (`force_equal_day_night_ghati=True`, 30 ghatis day + 30 night):
/// `ghati`/`vighati`/`vipal` correspond to Python `(ghati, phala,
/// vighati)`; `ishta_ghati` is the total ghatis since the day/night
/// boundary. Prahar/muhurta are engine extensions using the local day
/// and night divisions with PyJHora's `const.periods_of_the_day` /
/// `const.muhurthas_of_the_day` keys.
pub fn vedic_time_at_with_tz(
    jd_ut: f64,
    tz_hours: f64,
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
) -> Option<VedicTime> {
    if !jd_ut.is_finite()
        || !tz_hours.is_finite()
        || !sunrise_jd_ut.is_finite()
        || !sunset_jd_ut.is_finite()
        || !next_sunrise_jd_ut.is_finite()
    {
        return None;
    }
    let jd_local = jd_ut + tz_hours / 24.0;
    let local_midnight_local = (jd_local + 0.5).floor() - 0.5;
    let local_hour = |jd_ut_arg: f64| -> f64 {
        ((jd_ut_arg + tz_hours / 24.0) - local_midnight_local) * 24.0
    };
    let h = local_hour(jd_ut);
    let sr = local_hour(sunrise_jd_ut);
    let ss = local_hour(sunset_jd_ut);
    let nsr = local_hour(next_sunrise_jd_ut);
    let day_len = ss - sr;
    let night_len = nsr - ss;
    if day_len <= 0.0 || night_len <= 0.0 {
        return None;
    }
    let day_ghati_per_hour = 30.0 / day_len;
    let night_ghati_per_hour = 30.0 / night_len;
    let mut total_ghati = if h >= sr && h <= ss {
        (h - sr) * day_ghati_per_hour
    } else if h >= ss {
        30.0 + (h - ss) * night_ghati_per_hour
    } else {
        60.0 - (sr - h) * night_ghati_per_hour
    };
    total_ghati = total_ghati.rem_euclid(60.0);
    let ghati = total_ghati.floor() as u32;
    let phala_f = (total_ghati - ghati as f64) * 60.0;
    let phala = phala_f.floor() as u32;
    let vighati = ((phala_f - phala as f64) * 60.0).floor() as u32;

    let (prahar_num, muhurta_num) = if h >= sr && h < ss {
        let p = (((h - sr) / (day_len / 4.0)).floor() as usize).min(3);
        let m = (((h - sr) / (day_len / 15.0)).floor() as usize).min(14);
        ((p + 1) as u8, (m + 1) as u8)
    } else if h >= ss {
        let p = 4 + (((h - ss) / (night_len / 4.0)).floor() as usize).min(3);
        let m = 15 + (((h - ss) / (night_len / 15.0)).floor() as usize).min(14);
        ((p + 1) as u8, (m + 1) as u8)
    } else {
        let prev_ss = ss - 24.0;
        let prev_night = (sr - prev_ss).max(1e-9);
        let p = 4 + (((h - prev_ss) / (prev_night / 4.0)).floor() as usize).min(3);
        let m = 15 + (((h - prev_ss) / (prev_night / 15.0)).floor() as usize).min(14);
        ((p + 1) as u8, (m + 1) as u8)
    };

    let (prahar_name, prahar_sanskrit) = PRAHAR_NAMES[(prahar_num - 1) as usize];
    Some(VedicTime {
        ishta_ghati: round4(total_ghati),
        ghati,
        vighati: phala,
        vipal: vighati,
        prahar_num,
        prahar_name,
        prahar_sanskrit,
        muhurta_num,
        muhurta_name: MUHURTA_NAMES[(muhurta_num - 1) as usize],
    })
}

/// Backwards-compatible wrapper assuming UT-local time (tz = 0).
pub fn vedic_time_at(
    jd_ut: f64,
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
) -> Option<VedicTime> {
    vedic_time_at_with_tz(jd_ut, 0.0, sunrise_jd_ut, sunset_jd_ut, next_sunrise_jd_ut)
}

/// Geometric altitude of the lunar disc centre at moonrise/moonset, deg.
/// Same `SE_BIT_HINDU_RISING` criterion as the Sun (disc centre, geometric
/// horizon, geocentric, no refraction; see [`SUNRISE_ALTITUDE_DEG`]).
pub const MOONRISE_ALTITUDE_DEG: f64 = 0.0;

/// Mean Earth radius (m) used for the horizon-dip calculation.
pub const EARTH_RADIUS_M: f64 = 6_371_000.0;

/// Horizon dip (deg) for an observer at `elevation_m` metres:
/// `degrees(acos(R / (R + h)))` with R = [`EARTH_RADIUS_M`]. The visible
/// horizon lies this far below the geometric horizon, so the effective
/// rise/set altitude criterion is lowered by the dip (sunrise earlier,
/// sunset later). ~0.45° at 200 m, ~1.44° at 2000 m. Non-positive or
/// non-finite elevations give 0.0 (entry points that accept an elevation
/// validate it separately and `Err` — see [`sunrise_jd_ut_at_elevation`]).
pub fn horizon_dip_deg(elevation_m: f64) -> f64 {
    if elevation_m.is_finite() && elevation_m > 0.0 {
        (EARTH_RADIUS_M / (EARTH_RADIUS_M + elevation_m))
            .acos()
            .to_degrees()
    } else {
        0.0
    }
}

/// Validate an observer elevation argument (metres).
fn validate_elevation(elevation_m: f64) -> Result<(), String> {
    if elevation_m.is_finite() && elevation_m >= 0.0 {
        Ok(())
    } else {
        Err(format!(
            "elevation_m must be finite and >= 0, got {elevation_m}"
        ))
    }
}

/// Tithi names, index 1..=30 (Shukla Pratipada .. Krishna Amavasya).
///
/// Entries 1..=15 are exactly `app/service.py:TITHI_NAMES`; entries 16..=29
/// repeat them for Krishna paksha and entry 30 is "Amavasya". Note
/// `service.py` indexes its 15-entry list with `(idx - 1) % 15`, which would
/// (mis)label tithi 30 "Purnima"; the 15-entry list itself is preserved as
/// [`TITHI_NAMES_WITHIN_PAKSHA`].
pub const TITHI_NAMES: [&str; 30] = [
    "Pratipada",
    "Dwitiya",
    "Tritiya",
    "Chaturthi",
    "Panchami",
    "Shashthi",
    "Saptami",
    "Ashtami",
    "Navami",
    "Dashami",
    "Ekadashi",
    "Dwadashi",
    "Trayodashi",
    "Chaturdashi",
    "Purnima",
    "Pratipada",
    "Dwitiya",
    "Tritiya",
    "Chaturthi",
    "Panchami",
    "Shashthi",
    "Saptami",
    "Ashtami",
    "Navami",
    "Dashami",
    "Ekadashi",
    "Dwadashi",
    "Trayodashi",
    "Chaturdashi",
    "Amavasya",
];

/// Tithi names within a paksha (index 1..=15), copied verbatim from
/// `app/service.py:TITHI_NAMES`.
pub const TITHI_NAMES_WITHIN_PAKSHA: [&str; 15] = [
    "Pratipada",
    "Dwitiya",
    "Tritiya",
    "Chaturthi",
    "Panchami",
    "Shashthi",
    "Saptami",
    "Ashtami",
    "Navami",
    "Dashami",
    "Ekadashi",
    "Dwadashi",
    "Trayodashi",
    "Chaturdashi",
    "Purnima",
];

/// The 27 nitya-yoga names (index 1..=27), copied verbatim from
/// `app/service.py:YOGA_NAMES` (index 16 = Siddhi).
pub const YOGA_NAMES: [&str; 27] = [
    "Vishkumbha",
    "Priti",
    "Ayushman",
    "Saubhagya",
    "Shobhana",
    "Atiganda",
    "Sukarma",
    "Dhriti",
    "Shoola",
    "Ganda",
    "Vriddhi",
    "Dhruva",
    "Vyaghata",
    "Harshana",
    "Vajra",
    "Siddhi",
    "Vyatipata",
    "Variyan",
    "Parigha",
    "Shiva",
    "Siddha",
    "Sadhya",
    "Shubha",
    "Shukla",
    "Brahma",
    "Mahendra",
    "Vaidhriti",
];

/// The 60 karana names (index 1..=60), copied verbatim from
/// `jhora/lang/list_values_en.txt:KARANA_LIST` (the runtime
/// `utils.KARANA_LIST` in English). Source spelling quirks are preserved
/// ("Baalava", lower-case "kaulava", "Vishti(Bhadra)" at index 15).
///
/// Structure: index 1 Kimstugna (fixed), indices 2..=57 the seven movable
/// karanas Bava..Vishti cycling 8 times, indices 58..=60 Sakuna,
/// Chatushpada, Naga (fixed).
pub const KARANA_NAMES: [&str; 60] = [
    "Kimstugna",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti(Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Bava",
    "Baalava",
    "kaulava",
    "Taitila",
    "Gara",
    "Vanija",
    "Vishti (Bhadra)",
    "Sakuna",
    "Chatushpada",
    "Naga",
];

/// Wrap a supposedly 1-based index into `0..n` for table lookup.
/// Index 0 maps to the last entry, index n+1 to the first, etc.;
/// canonical in-range indices are unaffected.
fn wrap1(index: u32, n: u32) -> usize {
    (index as i64 - 1).rem_euclid(n as i64) as usize
}

/// Elongation `(moon - sun) mod 360`, in `0..360`.
fn elongation_deg(sun_lon: f64, moon_lon: f64) -> f64 {
    (moon_lon - sun_lon).rem_euclid(360.0)
}

/// Tithi index 1..=30 for the given Sun/Moon longitudes (deg, any frame —
/// only the difference matters): `floor(elongation / 12) + 1`, elongation
/// `(moon - sun) mod 360`. See the module docs for the exact-boundary
/// difference vs drik's `ceil`.
pub fn tithi_index(sun_lon: f64, moon_lon: f64) -> u32 {
    let idx = (elongation_deg(sun_lon, moon_lon) / 12.0).floor() as i64 + 1;
    u32::try_from(idx.clamp(1, 30)).unwrap_or(30)
}

/// Paksha ("lunar fortnight") of a 1-based tithi index: `"Shukla"` for
/// 1..=15, `"Krishna"` for 16..=30. Out-of-range indices are first wrapped
/// into 1..=30 (see [`wrap1`]).
pub fn tithi_paksha(index: u32) -> &'static str {
    if wrap1(index, 30) < 15 {
        "Shukla"
    } else {
        "Krishna"
    }
}

/// Name of a 1-based tithi index (1..=30), from [`TITHI_NAMES`]
/// (e.g. 15 -> "Purnima", 30 -> "Amavasya"). Out-of-range indices wrap.
pub fn tithi_name(index: u32) -> &'static str {
    TITHI_NAMES[wrap1(index, 30)]
}

/// Nitya-yoga index 1..=27: `floor(((sun + moon) mod 360) / (360/27)) + 1`.
/// Uses the longitudes as given (sidereal in the oracle); the frame does
/// *not* cancel in a sum. See the module docs for the exact-boundary
/// difference vs drik's `ceil`.
pub fn yoga_index(sun_lon: f64, moon_lon: f64) -> u32 {
    let sum = (sun_lon + moon_lon).rem_euclid(360.0);
    let idx = (sum / (360.0 / 27.0)).floor() as i64 + 1;
    u32::try_from(idx.clamp(1, 27)).unwrap_or(27)
}

/// Name of a 1-based yoga index (1..=27), from [`YOGA_NAMES`].
/// Out-of-range indices wrap.
pub fn yoga_name(index: u32) -> &'static str {
    YOGA_NAMES[wrap1(index, 27)]
}

/// Karana index 1..=60: `floor(elongation / 6) + 1`, i.e. two karanas per
/// tithi. This is the pure-longitude form of `drik.karana`, which returns
/// `2*tithi - 1` for the first half of a tithi and `2*tithi` for the second
/// (see the module docs). The movable/fixed assignment is only in the name
/// table ([`KARANA_NAMES`]): index 1 and 58..=60 are the fixed karanas.
pub fn karana_index(sun_lon: f64, moon_lon: f64) -> u32 {
    let idx = (elongation_deg(sun_lon, moon_lon) / 6.0).floor() as i64 + 1;
    u32::try_from(idx.clamp(1, 60)).unwrap_or(60)
}

/// Name of a 1-based karana index (1..=60), from [`KARANA_NAMES`].
/// Out-of-range indices wrap.
pub fn karana_name(index: u32) -> &'static str {
    KARANA_NAMES[wrap1(index, 60)]
}

/// Nakshatra (0-based, 0..=26) and pada (1..=4) of the Moon, re-exporting
/// `jyotish_core::nakshatra_pada` unchanged.
pub fn nakshatra_of(moon_lon: f64) -> (usize, u8) {
    jyotish_core::nakshatra_pada(moon_lon)
}

/// Greenwich mean sidereal time at `jd_ut`, degrees in `0..360`
/// (Meeus polynomial; mean, not apparent — no nutation term).
///
/// Known answer: `gmst_deg(2451545.0) = 280.46061837`.
pub fn gmst_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let g = 280.46061837 + 360.98564736629 * (jd_ut - 2451545.0) + 0.000387933 * t * t
        - t * t * t / 38_710_000.0;
    g.rem_euclid(360.0)
}

/// Lahiri ayanamsa (deg) at `jd_ut`, linear formula
/// `22.460372 + 1.39133327 * centuries since 1900-01-01 (JD 2415020.5)`,
/// i.e. 23.8517° at J2000. This is the constant-rate Lahiri model used by
/// Swiss Ephemeris' Lahiri mode; validated against
/// `parity/panchanga_vectors.json` (see module docs): with it, the sun's
/// altitude at every vector sunrise/sunset is 0.000° ± 0.012°.
pub fn lahiri_ayanamsa_deg(jd_ut: f64) -> f64 {
    22.460372 + 1.39133327 * (jd_ut - 2415020.5) / 36525.0
}

/// Sidereal ascendant (Lagna) longitude in `0..360`, for an observer at
/// latitude `lat_deg` (north positive) and geographic longitude
/// `lon_deg` (east positive) at `jd_ut`, subtracting the supplied
/// `ayanamsa_deg` from the tropical ascendant (pass 0.0 for the tropical
/// ascendant; the ayanamsa should be evaluated at `jd_ut` for modes other
/// than this crate's Lahiri model).
///
/// With local sidereal time `theta = gmst_deg(jd_ut) + lon_deg` (mean
/// sidereal time), the tropical ascendant is the eastern horizon root
/// `atan2(cos(theta), -(sin(theta)cos(eps) + tan(lat)sin(eps)))`
/// normalised to `0..360`, using [`OBLIQUITY_DEG`]; see the module docs
/// for the derivation and oracle verification. Pure JD + place math:
/// no ephemeris is needed.
pub fn ascendant_deg(jd_ut: f64, lat_deg: f64, lon_deg: f64, ayanamsa_deg: f64) -> f64 {
    let theta = (gmst_deg(jd_ut) + lon_deg).to_radians();
    let eps = OBLIQUITY_DEG.to_radians();
    let phi = lat_deg.to_radians();
    let asc_trop_deg = theta
        .cos()
        .atan2(-(theta.sin() * eps.cos() + phi.tan() * eps.sin()))
        .to_degrees()
        .rem_euclid(360.0);
    (asc_trop_deg - ayanamsa_deg).rem_euclid(360.0)
}

/// Sidereal ascendant (Lagna) longitude in `0..360` in this crate's
/// Lahiri frame: [`ascendant_deg`] with
/// [`lahiri_ayanamsa_deg`]`(jd_ut)` subtracted (mean GMST, constant J2000
/// obliquity; see the module docs for approximations and measured
/// agreement with `drik.ascendant`).
///
/// Deliberately *not* generic over [`Ephemeris`]: the ascendant depends
/// only on the JD and the observer's latitude/longitude, and the trait
/// exposes only `planet_longitude`, so an ephemeris parameter would be
/// dead weight. This mirrors the other pure helpers ([`gmst_deg`],
/// [`lahiri_ayanamsa_deg`]).
pub fn ascendant_deg_sidereal_lahiri(jd_ut: f64, lat_deg: f64, lon_deg: f64) -> f64 {
    ascendant_deg(jd_ut, lat_deg, lon_deg, lahiri_ayanamsa_deg(jd_ut))
}

/// Lunisolar nutation (`Δψ`, `Δε`) in degrees at `jd_ut` (UT ≈ TT for
/// the fundamental arguments), using the Meeus low-precision
/// 4-term abbreviated series (Astronomical Algorithms, ch. 22):
/// Δψ = −17.20″·sinΩ −1.32″·sin(2F−2D+2Ω) −0.23″·sin(2F+2Ω)
///      +0.21″·sin2Ω;
/// Δε = +9.20″·cosΩ +0.57″·cos(2F−2D+2Ω) +0.10″·cos(2F+2Ω)
///      −0.09″·cos2Ω,
/// with Meeus' low-precision polynomials for the fundamental
/// arguments D, F, Ω in Julian centuries from J2000.0 (M and M′
/// enter the series only beyond these 4 terms).
/// Published-series accuracy is ~0.5″ class; the apparent ascendant
/// tests below measure the end-to-end effect (≤0.001° on samples).
fn nutation_deg(jd_ut: f64) -> (f64, f64) {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let d = (297.85036 + 445267.111480 * t - 0.0019142 * t * t + t.powi(3) / 189474.0).to_radians();
    let f = (93.27191 + 483202.017538 * t - 0.0036825 * t * t + t.powi(3) / 3272700.0).to_radians();
    let om = (125.04452 - 1934.136261 * t + 0.0020708 * t * t + t.powi(3) / 450000.0).to_radians();
    // (M and M' enter the nutation series only beyond these 4 terms.)
    let dpsi_as = -17.20 * om.sin()
        - 1.32 * (2.0 * f - 2.0 * d + 2.0 * om).sin()
        - 0.23 * (2.0 * f + 2.0 * om).sin()
        + 0.21 * (2.0 * om).sin();
    let deps_as = 9.20 * om.cos()
        + 0.57 * (2.0 * f - 2.0 * d + 2.0 * om).cos()
        + 0.10 * (2.0 * f + 2.0 * om).cos()
        - 0.09 * (2.0 * om).cos();
    (dpsi_as / 3600.0, deps_as / 3600.0)
}

/// Mean obliquity of the ecliptic (deg), Meeus polynomial in Julian
/// centuries from J2000.0: ε = 84381.448″ − 46.8150″T − 0.00059″T²
/// + 0.001813″T³.
fn mean_obliquity_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    (84381.448 - 46.8150 * t - 0.00059 * t * t + 0.001813 * t.powi(3)) / 3600.0
}

/// Apparent obliquity (deg): mean obliquity + nutation Δε.
fn apparent_obliquity_deg(jd_ut: f64) -> f64 {
    mean_obliquity_deg(jd_ut) + nutation_deg(jd_ut).1
}

/// Greenwich apparent sidereal time (deg, 0..360):
/// GAST = GMST + Δψ·cos ε_apparent (equation of equinoxes).
fn gast_deg(jd_ut: f64) -> f64 {
    let (dpsi, _) = nutation_deg(jd_ut);
    let eps_app = apparent_obliquity_deg(jd_ut);
    (gmst_deg(jd_ut) + dpsi * eps_app.to_radians().cos()).rem_euclid(360.0)
}

/// Apparent Lahiri ayanamsa (deg) at `jd_ut`: the crate's linear
/// Lahiri formula ([`lahiri_ayanamsa_deg`]) plus nutation in
/// longitude Δψ plus a quadratic correction in Julian centuries
/// from J2000.0, `-0.00096009·T² + 0.00460531·T + 0.00529592`.
/// Provenance: the quadratic was fitted by least squares (probe,
/// py3.11, explicit Lahiri profile) to the residual
/// `swe.get_ayanamsa_ut(jd) − (linear + Δψ₄-term)` sampled every
/// 2 years over 1900–2050; it is a probe fit for that span, not a
/// literature constant, and should not be extrapolated far outside
/// 1900–2050. Residual vs exact Swiss Lahiri ayanamsa after the
/// correction: ≤0.0053° max over the probe span (the Swiss Lahiri
/// value itself wiggles ±0.005° around linear+Δψ+quadratic — not
/// nutation-series truncation: a full 19-term Δψ probe gave the
/// identical residual). In the sidereal ascendant this residual
/// largely cancels against the Δψ term in GAST; measured ascendant
/// agreement is ≤0.001° (see [`ascendant_deg_sidereal_lahiri_apparent`]
/// tests), which is the bound that matters here.
fn lahiri_ayanamsa_apparent_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    lahiri_ayanamsa_deg(jd_ut) + nutation_deg(jd_ut).0 - 0.00096009 * t * t
        + 0.00460531 * t
        + 0.00529592
}

/// Sidereal ascendant (Lagna) longitude in `0..360` using *apparent*
/// sidereal time (GAST + longitude) and apparent obliquity, minus
/// the supplied `ayanamsa_deg` (pass 0.0 for the tropical ascendant).
/// Apparent-frame counterpart of [`ascendant_deg`]; see
/// [`ascendant_deg_sidereal_lahiri_apparent`] for the Lahiri form and
/// accuracy.
pub fn ascendant_deg_apparent(jd_ut: f64, lat_deg: f64, lon_deg: f64, ayanamsa_deg: f64) -> f64 {
    let theta = (gast_deg(jd_ut) + lon_deg).to_radians();
    let eps = apparent_obliquity_deg(jd_ut).to_radians();
    let phi = lat_deg.to_radians();
    let asc_trop_deg = theta
        .cos()
        .atan2(-(theta.sin() * eps.cos() + phi.tan() * eps.sin()))
        .to_degrees()
        .rem_euclid(360.0);
    (asc_trop_deg - ayanamsa_deg).rem_euclid(360.0)
}

/// Sidereal (Lahiri) ascendant using apparent sidereal time,
/// apparent obliquity, and the apparent Lahiri ayanamsa
/// ([`ascendant_deg_apparent`] with
/// [`lahiri_ayanamsa_apparent_deg`]). Additive variant of
/// [`ascendant_deg_sidereal_lahiri`] (mean-GMST version, unchanged):
/// measured against `drik.ascendant` (Lahiri profile) the apparent
/// form agrees to ≤0.0009° over a 1920–2045 × ±51° probe grid
/// (Delhi/Sydney/Equator samples: ≤0.0005°), versus +0.0027° /
/// +0.0064° / +0.0055° signed diffs for the mean version. The
/// ayanamsa-only residual bound is ±0.0053° (1900–2050); see
/// [`lahiri_ayanamsa_apparent_deg`] provenance.
pub fn ascendant_deg_sidereal_lahiri_apparent(jd_ut: f64, lat_deg: f64, lon_deg: f64) -> f64 {
    ascendant_deg_apparent(jd_ut, lat_deg, lon_deg, lahiri_ayanamsa_apparent_deg(jd_ut))
}

/// Split an ascendant longitude into `(lagna_sign, degree_in_sign)`:
/// sign index `0..=11` (0 = Aries) and degree within the sign `0..30`,
/// via `jyotish_core::sign_of_longitude` (the input is normalised mod
/// 360 there, so negative and >=360 longitudes wrap).
pub fn lagna_sign_degree(asc_deg: f64) -> (usize, f64) {
    jyotish_core::sign_of_longitude(asc_deg)
}

/// Right ascension (deg, 0..360) and declination (deg) of a point at
/// *tropical* ecliptic longitude `lon_trop_deg` (ecliptic latitude 0,
/// which is the `SE_BIT_GEOCTR_NO_ECL_LAT` part of the Hindu-rising flags),
/// using [`OBLIQUITY_DEG`].
pub fn sun_ra_dec_deg(lon_trop_deg: f64) -> (f64, f64) {
    let eps = OBLIQUITY_DEG.to_radians();
    let lon = lon_trop_deg.to_radians();
    let ra = (eps.cos() * lon.sin())
        .atan2(lon.cos())
        .to_degrees()
        .rem_euclid(360.0);
    let dec = (eps.sin() * lon.sin()).asin().to_degrees();
    (ra, dec)
}

/// Declination (deg) of the Sun at *tropical* ecliptic longitude
/// `lon_trop_deg`: `asin(sin(obliquity) * sin(lon))`.
pub fn sun_declination_deg(lon_trop_deg: f64) -> f64 {
    sun_ra_dec_deg(lon_trop_deg).1
}

/// Right ascension (deg, 0..360) and declination (deg) of the Moon at
/// *tropical* ecliptic longitude `lon_trop_deg`, taking the Moon's
/// ecliptic latitude as 0 (the trait exposes longitude only; the oracle's
/// Hindu-rising flags also ignore ecliptic latitude — see module docs).
/// Numerically identical to [`sun_ra_dec_deg`].
pub fn moon_ra_dec_deg(lon_trop_deg: f64) -> (f64, f64) {
    sun_ra_dec_deg(lon_trop_deg)
}

/// Geometric altitude (deg) of the Moon at *tropical* ecliptic longitude
/// `moon_lon_trop_deg` (ecliptic latitude 0), for an observer at latitude
/// `lat_deg` and geographic longitude `lon_geo_deg` at `jd_ut`. Same
/// formula as [`sun_altitude_deg`].
pub fn moon_altitude_deg(
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    moon_lon_trop_deg: f64,
) -> f64 {
    sun_altitude_deg(jd_ut, lat_deg, lon_geo_deg, moon_lon_trop_deg)
}

/// Geometric altitude (deg) of the Sun at *tropical* ecliptic longitude
/// `sun_lon_trop_deg`, for an observer at latitude `lat_deg` and geographic
/// longitude `lon_geo_deg` (east positive) at `jd_ut`:
/// `sin(alt) = sin(lat)sin(dec) + cos(lat)cos(dec)cos(H)`,
/// `H = GMST + lon_geo - RA`.
pub fn sun_altitude_deg(jd_ut: f64, lat_deg: f64, lon_geo_deg: f64, sun_lon_trop_deg: f64) -> f64 {
    let (ra, dec) = sun_ra_dec_deg(sun_lon_trop_deg);
    let lat = lat_deg.to_radians();
    let dec_r = dec.to_radians();
    let h = (gmst_deg(jd_ut) + lon_geo_deg - ra).to_radians();
    let sin_alt = lat.sin() * dec_r.sin() + lat.cos() * dec_r.cos() * h.cos();
    sin_alt.clamp(-1.0, 1.0).asin().to_degrees()
}

/// Civil weekday (0 = Sunday .. 6 = Saturday) of a *local* Julian day
/// (`jd_local = jd_ut + tz_hours/24`): `floor(jd_local + 1.5) mod 7`,
/// mirroring `drik.civil_weekday`.
pub fn civil_weekday(jd_local: f64) -> u32 {
    ((jd_local + 1.5).floor() as i64).rem_euclid(7) as u32
}

/// Vedic (sunrise-to-sunrise) weekday: the civil weekday of the local date
/// at `jd_ut`, minus one if `jd_ut` is before that local date's sunrise
/// `sunrise_jd_ut`. Mirrors `drik.vedic_weekday` (which compares local
/// hours; comparing absolute JDs on the same local date is equivalent).
pub fn vedic_weekday(jd_ut: f64, tz_hours: f64, sunrise_jd_ut: f64) -> u32 {
    let cw = civil_weekday(jd_ut + tz_hours / 24.0);
    if jd_ut < sunrise_jd_ut {
        (cw + 6) % 7 // cw - 1 (mod 7), Sunday-based
    } else {
        cw
    }
}

/// Display name of a planet ID for error messages (Sun/Moon named;
/// other IDs fall back to the numeric ID).
fn body_name(planet: u8) -> String {
    match planet {
        SUN_ID => "Sun".to_string(),
        MOON_ID => "Moon".to_string(),
        other => format!("planet {other}"),
    }
}

/// Sun and Moon longitudes (deg, normalised to 0..360) at `jd_ut` from the
/// ephemeris, as `(sun, moon)`. Errors if the ephemeris returns a
/// non-finite longitude, naming the offending body.
pub fn sun_moon_longitudes<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<(f64, f64), String> {
    let sun = eph.planet_longitude(jd_ut, SUN_ID)?;
    if !sun.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite Sun longitude {sun} at JD(UT) {jd_ut}"
        ));
    }
    let moon = eph.planet_longitude(jd_ut, MOON_ID)?;
    if !moon.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite Moon longitude {moon} at JD(UT) {jd_ut}"
        ));
    }
    Ok((sun.rem_euclid(360.0), moon.rem_euclid(360.0)))
}

/// Sun/Moon longitudes and exact daily motions in one backend call per
/// body, via [`Ephemeris::planet_longitude_and_speed`]. Returns
/// `(sun_lon, moon_lon, sun_speed, moon_speed)` with longitudes normalized
/// to `0..360`. Used by the tithi/karana windows and new-moon Newton solver
/// to avoid separate longitude and speed ephemeris calls.
fn sun_moon_longitudes_and_speeds<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
) -> Result<(f64, f64, f64, f64), String> {
    let (sun, sun_speed) = eph.planet_longitude_and_speed(jd_ut, SUN_ID)?;
    if !sun.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite Sun longitude {sun} at JD(UT) {jd_ut}"
        ));
    }
    if !sun_speed.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite Sun longitude speed {sun_speed} at JD(UT) {jd_ut}"
        ));
    }
    let (moon, moon_speed) = eph.planet_longitude_and_speed(jd_ut, MOON_ID)?;
    if !moon.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite Moon longitude {moon} at JD(UT) {jd_ut}"
        ));
    }
    if !moon_speed.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite Moon longitude speed {moon_speed} at JD(UT) {jd_ut}"
        ));
    }
    Ok((
        sun.rem_euclid(360.0),
        moon.rem_euclid(360.0),
        sun_speed,
        moon_speed,
    ))
}

/// How an ephemeris (sidereal) sun longitude is converted to the tropical
/// longitude needed for RA/declination.
#[derive(Debug, Clone, Copy)]
enum AyanamsaMode {
    /// Add a caller-supplied constant (e.g. 0.0 when the ephemeris already
    /// returns tropical longitudes).
    Constant(f64),
    /// Ask the backend for its configured mode's ayanamsa at each instant
    /// (`Ephemeris::ayanamsa_deg`), falling back to linear Lahiri for
    /// backends that do not expose one. This keeps sunrise/sunset and
    /// other tropical conversions in the backend's own frame.
    Backend,
}

/// Altitude (deg, ecliptic latitude taken as 0) of body `planet` at
/// `jd_ut` from an ephemeris, converting its sidereal longitude to
/// tropical per `mode`. Used for both the Sun and the Moon.
fn body_altitude_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    mode: AyanamsaMode,
    planet: u8,
) -> Result<f64, String> {
    let lon_sid = eph.planet_longitude(jd_ut, planet)?;
    if !lon_sid.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite {} longitude {lon_sid} at JD(UT) {jd_ut}",
            body_name(planet)
        ));
    }
    let ayanamsa = match mode {
        AyanamsaMode::Constant(a) => a,
        AyanamsaMode::Backend => eph
            .ayanamsa_deg(jd_ut)
            .unwrap_or_else(|| lahiri_ayanamsa_deg(jd_ut)),
    };
    Ok(sun_altitude_deg(
        jd_ut,
        lat_deg,
        lon_geo_deg,
        lon_sid + ayanamsa,
    ))
}

/// Sun altitude (deg) at `jd_ut` from an ephemeris; see [`body_altitude_at`].
fn sun_altitude_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    mode: AyanamsaMode,
) -> Result<f64, String> {
    body_altitude_at(eph, jd_ut, lat_deg, lon_geo_deg, mode, SUN_ID)
}

/// Find the first crossing of `alt_fn(jd) - target` through zero in the
/// rising direction (`rising = true`: negative to non-negative) or the
/// setting direction (positive to non-positive) within `[start, end]`, by
/// a coarse 5-minute scan followed by bisection to <0.5 s. Returns `None`
/// if there is no such crossing in the window.
fn find_crossing_in_window<F>(
    alt_fn: &F,
    start: f64,
    end: f64,
    rising: bool,
    target: f64,
) -> Result<Option<f64>, String>
where
    F: Fn(f64) -> Result<f64, String>,
{
    const STEP_DAYS: f64 = 5.0 / 1440.0;
    const TOL_DAYS: f64 = 0.5 / 86400.0;

    let mut prev_jd = start;
    let mut prev_f = alt_fn(start)? - target;
    let steps = ((end - start) / STEP_DAYS).ceil() as i64;
    for i in 1..=steps.max(1) {
        let jd = (start + i as f64 * STEP_DAYS).min(end);
        let f = alt_fn(jd)? - target;
        let crossed = if rising {
            prev_f < 0.0 && f >= 0.0
        } else {
            prev_f > 0.0 && f <= 0.0
        };
        if crossed {
            // Bisection, keeping (lo, hi) bracketed by the sign change.
            let (mut lo, mut hi) = (prev_jd, jd);
            let mut flo = prev_f;
            for _ in 0..100 {
                if hi - lo < TOL_DAYS {
                    break;
                }
                let mid = 0.5 * (lo + hi);
                let fm = alt_fn(mid)? - target;
                let mid_is_prev_side = if rising { fm < 0.0 } else { fm > 0.0 };
                if mid_is_prev_side {
                    lo = mid;
                    flo = fm;
                } else {
                    hi = mid;
                }
            }
            let _ = flo;
            return Ok(Some(0.5 * (lo + hi)));
        }
        prev_jd = jd;
        prev_f = f;
        if jd >= end {
            break;
        }
    }
    Ok(None)
}

/// Local-midnight JD (in local-JD reckoning) of the local calendar date
/// containing `jd_local`: local days start at JD fraction .5.
fn local_day_start_jd_local(jd_local: f64) -> f64 {
    (jd_local + 0.5).floor() - 0.5
}

/// Sunrise (`rising = true`) or sunset *on the local calendar date*
/// containing `jd_ut` (the same anchoring as `drik.sunrise(jd_local,
/// place)`), as a UT Julian day. The search window is exactly that
/// local day `[local_midnight, local_midnight + 1)` in UT; there is
/// deliberately no adjacent-day fallback (a neighbouring date's event
/// would silently corrupt vaara/day-length consumers). Errors when the
/// local date has no such event (polar day/night or a transition date
/// whose event falls on an adjacent date) or the ephemeris fails. The
/// crossing altitude is `altitude_deg - dip(elevation_m)`.
#[allow(clippy::too_many_arguments)] // mirrors PyJHora's multi-parameter event helper
fn find_sun_event<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rising: bool,
    altitude_deg: f64,
    mode: AyanamsaMode,
    elevation_m: f64,
    rise_mode: RiseSetMode,
) -> Result<f64, String> {
    let jd_local = jd_ut + tz_hours / 24.0;
    let day_start_ut = local_day_start_jd_local(jd_local) - tz_hours / 24.0;
    if rise_mode == RiseSetMode::Hindu
        && matches!(mode, AyanamsaMode::Backend)
        && elevation_m == 0.0
    {
        if let Some(result) = eph.rise_set_hindu(
            day_start_ut,
            0,
            rising,
            lat_deg,
            lon_geo_deg,
            elevation_m,
        ) {
            return match result {
                Ok(Some(jd)) => Ok(jd),
                Ok(None) => Err(format!(
                    "no {} on local calendar date containing JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} (circumpolar)",
                    if rising { "sunrise" } else { "sunset" }
                )),
                Err(e) => Err(e),
            };
        }
    }
    if rise_mode == RiseSetMode::Apparent {
        if let Some(result) =
            eph.rise_set_apparent(day_start_ut, rising, lat_deg, lon_geo_deg, elevation_m)
        {
            return match result {
                Ok(Some(jd)) => Ok(jd),
                Ok(None) => Err(format!(
                    "no {} on local calendar date containing JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} \
                     (circumpolar)",
                    if rising { "sunrise" } else { "sunset" }
                )),
                Err(e) => Err(e),
            };
        }
    }
    let alt_fn = |jd: f64| sun_altitude_at(eph, jd, lat_deg, lon_geo_deg, mode);
    let target = altitude_deg - horizon_dip_deg(elevation_m);

    if let Some(jd) =
        find_crossing_in_window(&alt_fn, day_start_ut, day_start_ut + 1.0, rising, target)?
    {
        return Ok(jd);
    }
    Err(format!(
        "no {} on local calendar date containing JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} \
         (polar day/night, transition date, or ephemeris failure)",
        if rising { "sunrise" } else { "sunset" }
    ))
}

/// Moonrise (`rising = true`) or moonset of the local calendar date
/// containing `jd_ut`, mirroring `drik.moonrise`/`moonset`: Swiss
/// Ephemeris `rise_trans` is started at local midnight (`jd_utc - tz/24`)
/// and returns the *first* event at/after it, which may fall on the next
/// local date (moon events are ~24.8 h apart), hence the 2-day search
/// window. Errors when no event occurs in that window (e.g. circumpolar
/// Moon at extreme latitudes) or the ephemeris fails.
#[allow(clippy::too_many_arguments)] // mirrors PyJHora's multi-parameter event helper
fn find_moon_event<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rising: bool,
    altitude_deg: f64,
    mode: AyanamsaMode,
    elevation_m: f64,
    rise_mode: RiseSetMode,
) -> Result<f64, String> {
    let jd_local = jd_ut + tz_hours / 24.0;
    let day_start_ut = local_day_start_jd_local(jd_local) - tz_hours / 24.0;
    if rise_mode == RiseSetMode::Hindu
        && matches!(mode, AyanamsaMode::Backend)
        && elevation_m == 0.0
    {
        if let Some(result) = eph.rise_set_hindu(
            day_start_ut,
            1,
            rising,
            lat_deg,
            lon_geo_deg,
            elevation_m,
        ) {
            return match result {
                Ok(Some(jd)) => Ok(jd),
                Ok(None) => Err(format!(
                    "no {} found within 2 days after local midnight of JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} (circumpolar Moon)",
                    if rising { "moonrise" } else { "moonset" }
                )),
                Err(e) => Err(e),
            };
        }
    } else if rise_mode == RiseSetMode::Apparent {
        if let Some(result) = eph.rise_set_apparent_body(
            day_start_ut,
            1,
            rising,
            lat_deg,
            lon_geo_deg,
            elevation_m,
        ) {
            return match result {
                Ok(Some(jd)) => Ok(jd),
                Ok(None) => Err(format!(
                    "no {} found within 2 days after local midnight of JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} (circumpolar Moon)",
                    if rising { "moonrise" } else { "moonset" }
                )),
                Err(e) => Err(e),
            };
        }
    }
    let alt_fn = |jd: f64| body_altitude_at(eph, jd, lat_deg, lon_geo_deg, mode, MOON_ID);
    let target = altitude_deg - horizon_dip_deg(elevation_m);
    if let Some(jd) =
        find_crossing_in_window(&alt_fn, day_start_ut, day_start_ut + 2.0, rising, target)?
    {
        return Ok(jd);
    }
    Err(format!(
        "no {} found within 2 days after local midnight of JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} \
         (circumpolar Moon or ephemeris failure)",
        if rising { "moonrise" } else { "moonset" }
    ))
}

/// Sunrise (UT JD) of the local calendar date containing `jd_ut`, for an
/// ephemeris returning *sidereal* Sun longitudes (Lahiri ayanamsa added;
/// altitude [`SUNRISE_ALTITUDE_DEG`] = 0.0). Mirrors `drik.sunrise`.
pub fn sunrise_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<f64, String> {
    sunrise_jd_ut_with_mode(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        RiseSetMode::Hindu,
    )
}

/// Like [`sunrise_jd_ut`] with an explicit solar rise/set convention.
pub fn sunrise_jd_ut_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<f64, String> {
    find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        rise_mode.sun_altitude_deg(),
        AyanamsaMode::Backend,
        0.0,
        rise_mode,
    )
}

/// Sunset (UT JD) of the local calendar date containing `jd_ut`; see
/// [`sunrise_jd_ut`]. Mirrors `drik.sunset`.
pub fn sunset_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<f64, String> {
    sunset_jd_ut_with_mode(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        RiseSetMode::Hindu,
    )
}

/// Like [`sunset_jd_ut`] with an explicit solar rise/set convention.
pub fn sunset_jd_ut_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<f64, String> {
    find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        rise_mode.sun_altitude_deg(),
        AyanamsaMode::Backend,
        0.0,
        rise_mode,
    )
}

/// Like [`sunrise_jd_ut`] but adding a caller-supplied constant
/// `ayanamsa_deg` to the ephemeris Sun longitude (use 0.0 if the ephemeris
/// already returns tropical longitudes) and using `altitude_deg` as the
/// crossing altitude (use [`SUNRISE_ALTITUDE_DEG`] for oracle parity).
pub fn sunrise_jd_ut_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
    altitude_deg: f64,
) -> Result<f64, String> {
    find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        altitude_deg,
        AyanamsaMode::Constant(ayanamsa_deg),
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Sunset counterpart of [`sunrise_jd_ut_with_ayanamsa`].
pub fn sunset_jd_ut_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
    altitude_deg: f64,
) -> Result<f64, String> {
    find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        altitude_deg,
        AyanamsaMode::Constant(ayanamsa_deg),
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Like [`sunrise_jd_ut`] but for an observer at `elevation_m` metres:
/// the crossing altitude is lowered by the horizon dip
/// ([`horizon_dip_deg`]), so sunrise is earlier (and, for
/// [`sunset_jd_ut_at_elevation`], sunset later) — by ~2 minutes at
/// 200 m and ~6–7 minutes at 2000 m. Note the oracle is
/// elevation-invariant (geocentric flags; see module docs), so these
/// variants intentionally diverge from `drik.sunrise` by the dip shift;
/// pass 0.0 for oracle parity. Errors on non-finite/negative elevation.
pub fn sunrise_jd_ut_at_elevation<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    elevation_m: f64,
) -> Result<f64, String> {
    validate_elevation(elevation_m)?;
    find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        SUNRISE_ALTITUDE_DEG,
        AyanamsaMode::Backend,
        elevation_m,
        RiseSetMode::Hindu,
    )
}

/// Sunset counterpart of [`sunrise_jd_ut_at_elevation`].
pub fn sunset_jd_ut_at_elevation<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    elevation_m: f64,
) -> Result<f64, String> {
    validate_elevation(elevation_m)?;
    find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        SUNRISE_ALTITUDE_DEG,
        AyanamsaMode::Backend,
        elevation_m,
        RiseSetMode::Hindu,
    )
}

/// Moonrise (UT JD) of the local calendar date containing `jd_ut`: the
/// first Moon rising at/after local midnight (see module docs for the
/// anchoring and the longitude-only approximation). Mirrors
/// `drik.moonrise`. Altitude [`MOONRISE_ALTITUDE_DEG`] = 0.0.
pub fn moonrise_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<f64, String> {
    find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        MOONRISE_ALTITUDE_DEG,
        AyanamsaMode::Backend,
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Moonset (UT JD) of the local calendar date containing `jd_ut`; see
/// [`moonrise_jd_ut`]. Mirrors `drik.moonset`.
pub fn moonset_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<f64, String> {
    find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        MOONRISE_ALTITUDE_DEG,
        AyanamsaMode::Backend,
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Like [`moonrise_jd_ut`] but adding a caller-supplied constant
/// `ayanamsa_deg` to the ephemeris Moon longitude (use 0.0 if the
/// ephemeris already returns tropical longitudes) and using
/// `altitude_deg` as the crossing altitude (use
/// [`MOONRISE_ALTITUDE_DEG`] for oracle parity).
pub fn moonrise_jd_ut_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
    altitude_deg: f64,
) -> Result<f64, String> {
    find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        altitude_deg,
        AyanamsaMode::Constant(ayanamsa_deg),
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Moonset counterpart of [`moonrise_jd_ut_with_ayanamsa`].
pub fn moonset_jd_ut_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
    altitude_deg: f64,
) -> Result<f64, String> {
    find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        altitude_deg,
        AyanamsaMode::Constant(ayanamsa_deg),
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Like [`moonrise_jd_ut`] but for an observer at `elevation_m` metres
/// (crossing altitude lowered by [`horizon_dip_deg`]); see
/// [`sunrise_jd_ut_at_elevation`] for the oracle-elevation invariance
/// note. Errors on non-finite/negative elevation.
pub fn moonrise_jd_ut_at_elevation<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    elevation_m: f64,
) -> Result<f64, String> {
    validate_elevation(elevation_m)?;
    find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        MOONRISE_ALTITUDE_DEG,
        AyanamsaMode::Backend,
        elevation_m,
        RiseSetMode::Hindu,
    )
}

/// Moonset counterpart of [`moonrise_jd_ut_at_elevation`].
pub fn moonset_jd_ut_at_elevation<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    elevation_m: f64,
) -> Result<f64, String> {
    validate_elevation(elevation_m)?;
    find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        MOONRISE_ALTITUDE_DEG,
        AyanamsaMode::Backend,
        elevation_m,
        RiseSetMode::Hindu,
    )
}

/// Exact Swiss `swe_rise_trans` seed for the local calendar date
/// containing `jd_ut`: the UT JD of local midnight, i.e.
/// `floor(jd_ut + tz/24 + 0.5) - 0.5 - tz/24`. This is the convention
/// of `drik.sunrise`/`sunset`/`moonrise`/`moonset` (drik.py:517-520,
/// 577-597, 598-632: `gregorian_to_jd(Date(y, m, d)) - tz/24`).
/// Passing this value to the backend's `rise_set_hindu` call makes
/// the C search return the first event at/after local midnight - the
/// local date's event, or (for the Moon, whose events are ~24.8 h
/// apart) the next one, matching drik's `(+1)` display convention.
pub fn exact_rise_set_seed_jd_ut(jd_ut: f64, tz_hours: f64) -> f64 {
    let jd_local = jd_ut + tz_hours / 24.0;
    let local_midnight = (jd_local + 0.5).floor() - 0.5;
    local_midnight - tz_hours / 24.0
}

/// The four exact rise/set instants for one local date, as UT Julian
/// days. `None` means the C search reported the body circumpolar for
/// that date (no rise/set occurs, e.g. polar day/night). Mirrors the
/// best-effort shape of `drik`'s per-limb rise/set calls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactRiseSet {
    pub sunrise_jd_ut: Option<f64>,
    pub sunset_jd_ut: Option<f64>,
    pub moonrise_jd_ut: Option<f64>,
    pub moonset_jd_ut: Option<f64>,
}

/// Exact sunrise (UT JD) at/after `jd_ut_seed`, using the Swiss
/// Ephemeris `swe_rise_trans` engine with PyJHora drik's exact flag
/// composition (`SE_CALC_RISE | SE_BIT_HINDU_RISING`, i.e.
/// [`jyotish_ephem::RiseSetOptions::hindu`]). Returns `Ok(None)` when
/// the Sun does not rise after the seed (polar night). This is the
/// parity-preferred path: it is bit-identical to `drik.sunrise`'s
/// underlying C call, unlike the geometric bisection
/// [`sunrise_jd_ut`] (kept for generic [`Ephemeris`] backends without
/// `rise_trans`).
///
/// `jd_ut_seed` should be [`exact_rise_set_seed_jd_ut`]`(jd_ut,
/// tz_hours)` for the target local date. The oracle is
/// elevation-invariant under the Hindu-rising bits (`SE_BIT_GEOCTR_NO_ECL_LAT`):
/// measured pyswisseph sunrise is identical for 0..8848 m elevation at
/// Delhi. `elevation_m` is passed through to `geopos` for fidelity
/// with drik, but it is inert under these flags; use the geometric
/// [`sunrise_jd_ut_at_elevation`] when a physical horizon dip is
/// wanted instead.
pub fn sunrise_jd_ut_exact<E: Ephemeris>(
    eph: &E,
    jd_ut_seed: f64,
    lat_deg: f64,
    lon_deg: f64,
    elevation_m: f64,
) -> Result<Option<f64>, String> {
    eph.rise_set_hindu(jd_ut_seed, 0, true, lat_deg, lon_deg, elevation_m)
        .ok_or_else(|| "ephemeris backend does not provide exact rise/set".to_string())?
}

/// Exact sunset counterpart of [`sunrise_jd_ut_exact`]
/// (`SE_CALC_SET | SE_BIT_HINDU_RISING`).
pub fn sunset_jd_ut_exact<E: Ephemeris>(
    eph: &E,
    jd_ut_seed: f64,
    lat_deg: f64,
    lon_deg: f64,
    elevation_m: f64,
) -> Result<Option<f64>, String> {
    eph.rise_set_hindu(jd_ut_seed, 0, false, lat_deg, lon_deg, elevation_m)
        .ok_or_else(|| "ephemeris backend does not provide exact rise/set".to_string())?
}

/// Exact moonrise counterpart of [`sunrise_jd_ut_exact`] (Moon body,
/// drik.py:598-614).
pub fn moonrise_jd_ut_exact<E: Ephemeris>(
    eph: &E,
    jd_ut_seed: f64,
    lat_deg: f64,
    lon_deg: f64,
    elevation_m: f64,
) -> Result<Option<f64>, String> {
    eph.rise_set_hindu(jd_ut_seed, 1, true, lat_deg, lon_deg, elevation_m)
        .ok_or_else(|| "ephemeris backend does not provide exact rise/set".to_string())?
}

/// Exact moonset counterpart of [`sunrise_jd_ut_exact`]
/// (drik.py:616-632).
pub fn moonset_jd_ut_exact<E: Ephemeris>(
    eph: &E,
    jd_ut_seed: f64,
    lat_deg: f64,
    lon_deg: f64,
    elevation_m: f64,
) -> Result<Option<f64>, String> {
    eph.rise_set_hindu(jd_ut_seed, 1, false, lat_deg, lon_deg, elevation_m)
        .ok_or_else(|| "ephemeris backend does not provide exact rise/set".to_string())?
}

/// All four exact rise/set instants for the local calendar date
/// containing `jd_ut` (Sun rise/set and Moon rise/set), using
/// [`exact_rise_set_seed_jd_ut`] and the exact Swiss engine with
/// drik's Hindu-rising flags. Validates finite `jd_ut`, `tz_hours`,
/// `lat_deg` (|lat| <= 90), `lon_deg` and `elevation_m`. See
/// [`sunrise_jd_ut_exact`] for the elevation note and the
/// parity-preferred rationale.
#[allow(clippy::too_many_arguments)] // flat JD/place mirror per crate style
pub fn rise_set_exact<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    elevation_m: f64,
) -> Result<ExactRiseSet, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err("rise_set_exact: non-finite jd_ut/tz_hours argument".to_string());
    }
    if !lat_deg.is_finite() || lat_deg.abs() > 90.0 {
        return Err(format!(
            "rise_set_exact: lat_deg must be finite with |lat| <= 90, got {lat_deg}"
        ));
    }
    if !lon_deg.is_finite() {
        return Err(format!(
            "rise_set_exact: lon_deg must be finite, got {lon_deg}"
        ));
    }
    if !elevation_m.is_finite() {
        return Err(format!(
            "rise_set_exact: elevation_m must be finite, got {elevation_m}"
        ));
    }
    let seed = exact_rise_set_seed_jd_ut(jd_ut, tz_hours);
    Ok(ExactRiseSet {
        sunrise_jd_ut: sunrise_jd_ut_exact(eph, seed, lat_deg, lon_deg, elevation_m)?,
        sunset_jd_ut: sunset_jd_ut_exact(eph, seed, lat_deg, lon_deg, elevation_m)?,
        moonrise_jd_ut: moonrise_jd_ut_exact(eph, seed, lat_deg, lon_deg, elevation_m)?,
        moonset_jd_ut: moonset_jd_ut_exact(eph, seed, lat_deg, lon_deg, elevation_m)?,
    })
}

/// Full panchanga at one instant. See the module docs for the index bases:
/// `tithi_index` 1..=30, `yoga_index` 1..=27, `karana_index` 1..=60 are
/// 1-based, and `nakshatra_index` is 1..=27 (oracle/service convention),
/// unlike [`nakshatra_of`]'s 0-based core index. `vaara` is
/// 0 = Sunday .. 6 = Saturday, sunrise-to-sunrise when sunrise exists,
/// else the civil weekday of the local date (see module docs).
/// `sunrise_jd_ut` / `sunset_jd_ut` are UT Julian days of the local
/// calendar date containing the instant (absolute JDs; note
/// `drik.sunrise(...)[2]` is a *local* JD, so convert with `- tz/24`
/// when comparing to oracle raw vectors). At polar latitudes/dates with
/// no sunrise/sunset on that local date the corresponding field is the
/// `f64::NAN` sentinel and `sunrise_error`/`sunset_error` explain why —
/// the rest of the panchanga is still reported (partial report,
/// mirroring the service's per-limb handling).
#[derive(Debug, Clone, PartialEq)]
pub struct Panchanga {
    pub tithi_index: u32,
    pub tithi_name: &'static str,
    pub paksha: &'static str,
    pub yoga_index: u32,
    pub yoga_name: &'static str,
    pub karana_index: u32,
    /// 1..=27 (1 = Ashwini), oracle/service convention.
    pub nakshatra_index: usize,
    pub nakshatra_pada: u8,
    /// UT JD of sunrise on the local date, or `f64::NAN` when there is
    /// none (see `sunrise_error`).
    pub sunrise_jd_ut: f64,
    /// UT JD of sunset on the local date, or `f64::NAN` when there is
    /// none (see `sunset_error`).
    pub sunset_jd_ut: f64,
    /// Why `sunrise_jd_ut` is missing (service: `sunrise_error`); `None`
    /// when sunrise was found.
    pub sunrise_error: Option<String>,
    /// Why `sunset_jd_ut` is missing (service: `sunset_error`); `None`
    /// when sunset was found.
    pub sunset_error: Option<String>,
    pub vaara: u32,
}

impl Panchanga {
    /// Nakshatra index 0..=26, as returned by [`nakshatra_of`].
    /// Saturating: a caller-constructed index of 0 yields 0 rather than
    /// wrapping/panicking.
    pub fn nakshatra_index_0based(&self) -> usize {
        self.nakshatra_index.saturating_sub(1)
    }

    /// Name of this panchanga's karana, from [`KARANA_NAMES`].
    pub fn karana_name(&self) -> &'static str {
        karana_name(self.karana_index)
    }
}

#[allow(clippy::too_many_arguments)] // flat JD/place/mode mirror per crate style
fn panchanga_inner<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    mode: AyanamsaMode,
    rise_mode: RiseSetMode,
    elevation_m: f64,
) -> Result<Panchanga, String> {
    if !jd_ut.is_finite()
        || !lat_deg.is_finite()
        || !lon_geo_deg.is_finite()
        || !tz_hours.is_finite()
    {
        return Err("panchanga_at: non-finite jd/lat/lon/tz argument".to_string());
    }
    validate_elevation(elevation_m)?;
    let (sun_lon, moon_lon) = sun_moon_longitudes(eph, jd_ut)?;
    let tithi_idx = tithi_index(sun_lon, moon_lon);
    let yoga_idx = yoga_index(sun_lon, moon_lon);
    let karana_idx = karana_index(sun_lon, moon_lon);
    let (nak0, pada) = nakshatra_of(moon_lon);

    // Partial-report semantics (module docs): a missing sunrise/sunset
    // on the local date (polar day/night) is recorded, not fatal —
    // tithi/yoga/karana/nakshatra above need no sunrise.
    let (sunrise, sunrise_error) = match find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        rise_mode.sun_altitude_deg(),
        mode,
        elevation_m,
        rise_mode,
    ) {
        Ok(jd) => (jd, None),
        Err(e) => (f64::NAN, Some(e)),
    };
    let (sunset, sunset_error) = match find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        rise_mode.sun_altitude_deg(),
        mode,
        elevation_m,
        rise_mode,
    ) {
        Ok(jd) => (jd, None),
        Err(e) => (f64::NAN, Some(e)),
    };

    // Vedic (sunrise-to-sunrise) vaara when sunrise exists; otherwise
    // the civil weekday of the local date — the derivation
    // service.panchanga_at uses for its `vara` field.
    let vaara = if sunrise.is_finite() {
        vedic_weekday(jd_ut, tz_hours, sunrise)
    } else {
        civil_weekday(jd_ut + tz_hours / 24.0)
    };

    Ok(Panchanga {
        tithi_index: tithi_idx,
        tithi_name: tithi_name(tithi_idx),
        paksha: tithi_paksha(tithi_idx),
        yoga_index: yoga_idx,
        yoga_name: yoga_name(yoga_idx),
        karana_index: karana_idx,
        nakshatra_index: nak0 + 1,
        nakshatra_pada: pada,
        sunrise_jd_ut: sunrise,
        sunset_jd_ut: sunset,
        sunrise_error,
        sunset_error,
        vaara,
    })
}

/// Panchanga at `jd_ut` for latitude `lat_deg`, geographic longitude
/// `lon_geo_deg` (east positive) and timezone offset `tz_hours`, using an
/// ephemeris returning sidereal longitudes (Lahiri ayanamsa applied for
/// sunrise/sunset; see module docs).
pub fn panchanga_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<Panchanga, String> {
    panchanga_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        RiseSetMode::Hindu,
        0.0,
    )
}

/// Like [`panchanga_at`] but with a selectable solar rise/set convention
/// (`Hindu` default for PyJHora parity, `Apparent` for civil almanac
/// times). All morning/evening limbs and windows derive from the same
/// chosen sunrise/sunset.
pub fn panchanga_at_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<Panchanga, String> {
    panchanga_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        rise_mode,
        0.0,
    )
}

/// Like [`panchanga_at`] but adding a caller-supplied constant
/// `ayanamsa_deg` instead of the Lahiri ayanamsa when converting the Sun's
/// longitude to tropical for sunrise/sunset (0.0 = ephemeris already
/// returns tropical longitudes). Tithi/yoga/karana/nakshatra are unaffected
/// and always use the ephemeris longitudes as returned.
pub fn panchanga_at_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
) -> Result<Panchanga, String> {
    panchanga_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Constant(ayanamsa_deg),
        RiseSetMode::Hindu,
        0.0,
    )
}

/// Like [`panchanga_at`] but for an observer at `elevation_m` metres
/// (sunrise/sunset crossing altitude lowered by [`horizon_dip_deg`];
/// see [`sunrise_jd_ut_at_elevation`] for the oracle-elevation
/// invariance note). Errors on non-finite/negative elevation; polar
/// partial-report semantics identical to [`panchanga_at`].
pub fn panchanga_at_with_elevation<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    elevation_m: f64,
) -> Result<Panchanga, String> {
    panchanga_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        RiseSetMode::Hindu,
        elevation_m,
    )
}

/// One tithi's span: 1-based index (1..=30) plus start/end UT JDs
/// containing the queried instant (`start <= jd < end` except at the
/// exact-boundary convention documented in [`tithi_window_at`]).
/// Mirrors the `[tithi_no, start_fh, end_fh]` triple of
/// `drik.tithi` (drik.py:719) converted to absolute JDs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TithiWindow {
    pub index: u32,
    pub start_jd_ut: f64,
    pub end_jd_ut: f64,
}

/// One karana's span (half a tithi): 1-based index (1..=60) plus
/// start/end UT JDs. Mirrors the `[karana, k_start_fh, k_end_fh]`
/// triple of `drik.karana` (drik.py:1036) — the service exposes these
/// as `karana_raw` floats.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KaranaWindow {
    pub index: u32,
    pub start_jd_ut: f64,
    pub end_jd_ut: f64,
}

/// Shared implementation of [`tithi_window_at`] /
/// [`tithi_window_at_with_mode`]. Fetches Sun/Moon longitude and speed in
/// one `planet_longitude_and_speed` call per body, and derives both
/// sunrise endpoints from the requested rise/set convention.
fn tithi_window_inner<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    mode: AyanamsaMode,
    elevation_m: f64,
    rise_mode: RiseSetMode,
) -> Result<TithiWindow, String> {
    if !jd_ut.is_finite()
        || !lat_deg.is_finite()
        || !lon_geo_deg.is_finite()
        || !tz_hours.is_finite()
    {
        return Err("tithi_window_at: non-finite jd/lat/lon/tz argument".to_string());
    }
    let (sun_lon, moon_lon, sun_daily, moon_daily) =
        sun_moon_longitudes_and_speeds(eph, jd_ut)?;
    let index = tithi_index(sun_lon, moon_lon);
    let elongation = elongation_deg(sun_lon, moon_lon);
    let degrees_left = index as f64 * 12.0 - elongation;
    let rel = moon_daily - sun_daily;
    if rel <= 0.0 {
        return Err(format!(
            "tithi_window_at: non-positive Moon-Sun relative daily motion {rel} deg/day at JD(UT) {jd_ut}"
        ));
    }
    let sunrise = find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        rise_mode.sun_altitude_deg(),
        mode,
        elevation_m,
        rise_mode,
    )?;
    let next_sunrise = find_sun_event(
        eph,
        jd_ut + 1.0,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        rise_mode.sun_altitude_deg(),
        mode,
        elevation_m,
        rise_mode,
    )?;
    let one_day_hours = (next_sunrise - sunrise) * 24.0;
    let end_delta_h = degrees_left / rel * one_day_hours;
    let frac_left = degrees_left / 12.0;
    let start_delta_h = end_delta_h - end_delta_h / frac_left;
    Ok(TithiWindow {
        index,
        start_jd_ut: jd_ut + start_delta_h / 24.0,
        end_jd_ut: jd_ut + end_delta_h / 24.0,
    })
}

/// Tithi window containing `jd_ut`, porting the default planet-speed
/// path of `drik.tithi` (`tithi_using_planet_speed`, drik.py:684;
/// `const.use_planet_speed_for_panchangam_end_timings = True`):
/// constant-speed extrapolation from the instant using instantaneous
/// Sun/Moon motions and the day's sunrise-to-next-sunrise length
/// (`day_length + night_length`), exactly as Python computes
/// `end_time`/`start_time` float hours — returned here as absolute
/// UT JDs. Index uses this crate's `floor(elongation/12)+1`
/// convention (Python's `ceil` differs only at exact multiples).
/// Uses the crate-default `Hindu` rise/set convention; use
/// [`tithi_window_at_with_mode`] to select `Apparent`.
/// Errors when the relative daily motion is non-positive, the
/// ephemeris fails, or sunrise/sunset/the next sunrise do not occur
/// on their local dates (polar) — [`panchanga_at`]'s index-only
/// partial report remains available in that case.
pub fn tithi_window_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<TithiWindow, String> {
    tithi_window_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Like [`tithi_window_at`] with an explicit solar rise/set convention
/// (used for both the queried date's sunrise and the next day's sunrise
/// in the day-length extrapolation).
pub fn tithi_window_at_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<TithiWindow, String> {
    tithi_window_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        0.0,
        rise_mode,
    )
}

/// Karana window containing `jd_ut`, porting `drik.karana`
/// (drik.py:1036): the tithi window (see [`tithi_window_at`]) split
/// at its time midpoint; the first half is karana `2*tithi-1`, the
/// second `2*tithi` (instant strictly after the midpoint takes the
/// second half, as Python's `birth_time_hrs > _t_mid`). Uses the
/// crate-default `Hindu` rise/set convention.
pub fn karana_window_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<KaranaWindow, String> {
    karana_window_at_with_mode(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        RiseSetMode::Hindu,
    )
}

/// Like [`karana_window_at`] with an explicit solar rise/set convention.
/// Computes the underlying tithi window once via the shared inner helper.
pub fn karana_window_at_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<KaranaWindow, String> {
    let tw = tithi_window_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        0.0,
        rise_mode,
    )?;
    Ok(karana_window_from_tithi(&tw, jd_ut))
}

/// Split an already-computed [`TithiWindow`] into the half-tithi karana
/// containing `jd_ut`, avoiding a second tithi-window solve when callers
/// need both windows (e.g. `/api/v1/ext/panchanga/windows`).
pub fn karana_window_from_tithi(tw: &TithiWindow, jd_ut: f64) -> KaranaWindow {
    let mid = 0.5 * (tw.start_jd_ut + tw.end_jd_ut);
    if jd_ut > mid {
        KaranaWindow {
            index: 2 * tw.index,
            start_jd_ut: mid,
            end_jd_ut: tw.end_jd_ut,
        }
    } else {
        KaranaWindow {
            index: 2 * tw.index - 1,
            start_jd_ut: tw.start_jd_ut,
            end_jd_ut: mid,
        }
    }
}

/// Lunar (amanta) month names, index 1..=12 (1 = Chaitra .. 12 =
/// Phalguna), per `drik.lunar_month`'s documented convention. Index 0 —
/// which `drik.lunar_month` returns for Phalguna (see module docs) —
/// wraps to "Phalguna" via [`wrap1`].
pub const LUNAR_MONTH_NAMES: [&str; 12] = [
    "Chaitra",
    "Vaishakha",
    "Jyaishtha",
    "Ashadha",
    "Shravana",
    "Bhadrapada",
    "Ashwina",
    "Kartika",
    "Margashirsha",
    "Pausha",
    "Magha",
    "Phalguna",
];

/// The 60 samvatsara (Jupiter-cycle year) names, index 0..=59
/// (0 = Prabhava .. 59 = Akshaya), copied verbatim from
/// `jhora/lang/list_values_en.txt:YEAR_LIST` (the runtime
/// `utils.YEAR_LIST` in English).
pub const SAMVATSARA_NAMES: [&str; 60] = [
    "Prabhava",
    "Vibhava",
    "Shukla",
    "Pramoda",
    "Prajapatti",
    "Angirasa",
    "Shri Mukha",
    "Bhava",
    "Yuva",
    "Dhatri",
    "Ishvara",
    "Bahudhanya",
    "Pramathi",
    "Vikrama",
    "Vrisha",
    "Chitrabhanu",
    "Svabhanu",
    "Tarana",
    "Parthiva",
    "Vyaya",
    "Sarvajeeth",
    "Sarvadhari",
    "Virodhi",
    "Vikriti",
    "Khara",
    "Nandana",
    "Vijaya",
    "Jaya",
    "Manmatha",
    "Durmukhi",
    "Hevilambi",
    "Vilambi",
    "Vikari",
    "Sharvari",
    "Plava",
    "Shubhakruti",
    "Shobhakruti",
    "Krodhi",
    "Vishvavasu",
    "Parabhava",
    "Plavanga",
    "Kilaka",
    "Saumya",
    "Sadharana",
    "Virodhikruthi",
    "Paridhavi",
    "Pramadicha",
    "Ananda",
    "Rakshasa",
    "Anala",
    "Pingala",
    "Kalayukti",
    "Siddharthi",
    "Raudra",
    "Durmathi",
    "Dundubhi",
    "Rudhirodgari",
    "Raktakshi",
    "Krodhana",
    "Akshaya",
];

/// Planet names for shubha-hora entries, index 0..=6 (0 = Sun .. 6 =
/// Saturn), i.e. `app/service.py:PLANETS[0..7]`; the hora planet indices
/// in the const tables are 0..=6 in this order (also the trait's planet
/// IDs).
pub const HORA_PLANET_NAMES: [&str; 7] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
];

/// Gauri Choghadiya daytime table, verbatim from `jhora/const.py`:
/// rows = vaara (0 = Sunday .. 6 = Saturday), columns = the 8 day
/// segments; values are choghadiya type indices (0 = Udveg, 1 = Chara,
/// 2 = Laabha, 3 = Amrit, 4 = Kaala, 5 = Shubha, 6 = Rog).
pub const GAURI_CHOGHADIYA_DAY_TABLE: [[u8; 8]; 7] = [
    [0, 1, 2, 3, 4, 5, 6, 0],
    [3, 4, 5, 6, 0, 1, 2, 3],
    [6, 0, 1, 2, 3, 4, 5, 6],
    [2, 3, 4, 5, 6, 0, 1, 2],
    [5, 6, 0, 1, 2, 3, 4, 5],
    [1, 2, 3, 4, 5, 6, 0, 1],
    [4, 5, 6, 0, 1, 2, 3, 4],
];

/// Gauri Choghadiya nighttime table, verbatim from `jhora/const.py`
/// (same indexing as [`GAURI_CHOGHADIYA_DAY_TABLE`]).
pub const GAURI_CHOGHADIYA_NIGHT_TABLE: [[u8; 8]; 7] = [
    [5, 3, 1, 6, 4, 2, 0, 5],
    [1, 6, 4, 2, 0, 5, 3, 1],
    [4, 2, 0, 5, 3, 1, 6, 4],
    [0, 5, 3, 1, 6, 4, 2, 0],
    [3, 1, 6, 4, 2, 0, 5, 3],
    [6, 4, 2, 0, 5, 3, 1, 6],
    [2, 0, 5, 3, 1, 6, 4, 2],
];

/// Shubha hora daytime table, verbatim from `jhora/const.py`: rows = the
/// 12 day hora segments, columns = vaara (0 = Sunday .. 6 = Saturday);
/// values are hora planet indices 0..=6 (see [`HORA_PLANET_NAMES`]).
/// (Oracle indexing: `shubha_hora_day_table[i-1][vaara]`.)
pub const SHUBHA_HORA_DAY_TABLE: [[u8; 7]; 12] = [
    [0, 1, 2, 3, 4, 5, 6],
    [5, 6, 0, 1, 2, 3, 4],
    [3, 4, 5, 6, 0, 1, 2],
    [1, 2, 3, 4, 5, 6, 0],
    [6, 0, 1, 2, 3, 4, 5],
    [4, 5, 6, 0, 1, 2, 3],
    [2, 3, 4, 5, 6, 0, 1],
    [0, 1, 2, 3, 4, 5, 6],
    [5, 6, 0, 1, 2, 3, 4],
    [3, 4, 5, 6, 0, 1, 2],
    [1, 2, 3, 4, 5, 6, 0],
    [6, 0, 1, 2, 3, 4, 5],
];

/// Shubha hora nighttime table, verbatim from `jhora/const.py` (same
/// indexing as [`SHUBHA_HORA_DAY_TABLE`]).
pub const SHUBHA_HORA_NIGHT_TABLE: [[u8; 7]; 12] = [
    [4, 5, 6, 0, 1, 2, 3],
    [2, 3, 4, 5, 6, 0, 1],
    [0, 1, 2, 3, 4, 5, 6],
    [5, 6, 0, 1, 2, 3, 4],
    [3, 4, 5, 6, 0, 1, 2],
    [1, 2, 3, 4, 5, 6, 0],
    [6, 0, 1, 2, 3, 4, 5],
    [4, 5, 6, 0, 1, 2, 3],
    [2, 3, 4, 5, 6, 0, 1],
    [0, 1, 2, 3, 4, 5, 6],
    [5, 6, 0, 1, 2, 3, 4],
    [3, 4, 5, 6, 0, 1, 2],
];

/// Trikalam start offsets as fractions of the day length, verbatim from
/// `drik.trikalam` (index 0 = Sunday .. 6 = Saturday); each window is
/// 1/8 of the day length.
const RAHU_KAALAM_OFFSETS: [f64; 7] = [0.875, 0.125, 0.75, 0.5, 0.625, 0.375, 0.25];
const GULIKAI_OFFSETS: [f64; 7] = [0.75, 0.625, 0.5, 0.375, 0.25, 0.125, 0.0];
const YAMAGANDAM_OFFSETS: [f64; 7] = [0.5, 0.375, 0.25, 0.125, 0.0, 0.75, 0.625];

/// Durmuhurtam offsets (1/12-day units from sunrise; 0.0 = no window),
/// verbatim from `drik.durmuhurtam` (index 0 = Sunday .. 6 = Saturday).
/// Tuesday's second entry is measured from sunset in night-length units.
const DURMUHURTA_OFFSETS: [[f64; 2]; 7] = [
    [10.4, 0.0],
    [6.4, 8.8],
    [2.4, 4.8],
    [5.6, 0.0],
    [4.0, 8.8],
    [2.4, 6.4],
    [1.6, 0.0],
];

/// Amanta lunar month at an instant, mirroring `drik.lunar_month` /
/// `service.panchanga_at`'s `lunar_month` object. `index` is the oracle
/// value: 1 = Chaitra .. 12 = Phalguna, except that Phalguna is returned
/// as 0 by the oracle's `(solar_raasi + 1) % 12` formula (kept verbatim;
/// see module docs and [`LunarMonth::name`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarMonth {
    pub index: u32,
    pub adhika_maasa: bool,
    pub nija_maasa: bool,
}

impl LunarMonth {
    /// Conventional Sanskrit month name for this index. Index 0 (the
    /// oracle's Phalguna quirk) maps to "Phalguna"; 1..=12 map to
    /// [`LUNAR_MONTH_NAMES`].
    pub fn name(&self) -> &'static str {
        LUNAR_MONTH_NAMES[wrap1(self.index, 12)]
    }
}

/// The three trikalam windows of a day (rahu kaalam, yamagandam,
/// gulikai), each a `(start, end)` UT JD pair. Mirrors
/// `service.panchanga_at`'s `kaala_windows`, whose values are the
/// oracle's local-time string pairs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KaalaWindows {
    pub rahu_kaalam: (f64, f64),
    pub yamagandam: (f64, f64),
    pub gulikai: (f64, f64),
}

/// One shubha-hora segment: ruling planet plus `(start, end)` UT JD pair.
/// Mirrors `service.panchanga_at`'s `shubha_hora` entries
/// (`{"planet", "start", "end"}`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoraWindow {
    /// Hora planet index 0..=6 (0 = Sun .. 6 = Saturn, trait IDs).
    pub planet_index: u8,
    pub planet_name: &'static str,
    pub start_jd_ut: f64,
    pub end_jd_ut: f64,
}

/// Full extended panchanga: the basic [`Panchanga`] plus moonrise/
/// moonset, lunar month, samvatsara, and the day's kaala / durmuhurtam /
/// abhijit / shubha-hora / amrit-kaalam / Gauri Choghadiya /
/// North Choghadiya windows. All windows are
/// `(start, end)` UT JD pairs (add `tz_hours / 24` for local JD). See the
/// module docs for the oracle quirks preserved here (lunar-month index
/// 0, samvatsara).
#[derive(Debug, Clone, PartialEq)]
pub struct PanchangaExtended {
    pub basics: Panchanga,
    /// UT JD of moonrise (first at/after local midnight), or `f64::NAN`
    /// when none was found (see `moonrise_error`).
    pub moonrise_jd_ut: f64,
    /// UT JD of moonset, or `f64::NAN` when none was found (see
    /// `moonset_error`).
    pub moonset_jd_ut: f64,
    /// Why `moonrise_jd_ut` is missing; `None` when found.
    pub moonrise_error: Option<String>,
    /// Why `moonset_jd_ut` is missing; `None` when found.
    pub moonset_error: Option<String>,
    /// Amanta lunar month. Sentinel `{index: 0, adhika: false,
    /// nija: false}` when unavailable — check `lunar_month_error`
    /// (index 0 alone is ambiguous with the Phalguna quirk).
    pub lunar_month: LunarMonth,
    /// Why `lunar_month` is the sentinel (e.g. no sunrise on the local
    /// date at polar latitudes); `None` when computed.
    pub lunar_month_error: Option<String>,
    /// Decimal samvatsara index as a string, mirroring the service's
    /// intended `str(drik.samvatsara(jd, place))` output. The service
    /// currently always errors on this limb (see module docs); the
    /// numeric value is also in `samvatsara_index`.
    pub samvatsara: String,
    /// Samvatsara index 0..=59 as returned by `drik.samvatsara`
    /// (0 = Prabhava).
    pub samvatsara_index: i64,
    /// Trikaalam windows; each pair is `(NaN, NaN)` at polar
    /// latitudes/dates without sunrise+sunset (see `basics` errors).
    pub kaala_windows: KaalaWindows,
    /// Durmuhurtam windows: 1 on Sun/Wed/Sat, 2 otherwise. (The oracle
    /// returns a flat `[start, end, ...]` string list; this returns the
    /// equivalent pairs.) Empty when sunrise/sunset/next-sunrise is
    /// unavailable (polar partial report).
    pub durmuhurtam: Vec<(f64, f64)>,
    /// 24 shubha-hora windows: 12 day segments (sunrise->sunset) then
    /// 12 night segments (sunset->next sunrise). Empty in a polar
    /// partial report.
    pub shubha_hora: Vec<HoraWindow>,
    /// Abhijit muhurta: the 8th of the 15 day muhurtas. `(NaN, NaN)` in
    /// a polar partial report.
    pub abhijit_muhurta: (f64, f64),
    /// Amrit kaalam windows: the Gauri Choghadiya segments of type 3
    /// (Amrit) across day and night, as in `drik.amrit_kaalam`
    /// (exposed by `service.muhurta_at`).
    pub amrit_kaalam: Vec<(f64, f64)>,
    /// Full Gauri Choghadiya: 16 segments (8 day + 8 night), as in
    /// `service.panchanga_at`'s `gauri_choghadiya` block. Empty in a
    /// polar partial report (see `gauri_choghadiya_error`).
    pub gauri_choghadiya: Vec<GauriSegment>,
    /// Why `gauri_choghadiya` is empty (service key:
    /// `gauri_choghadiya_error`); `None` when computed.
    pub gauri_choghadiya_error: Option<String>,
    /// North Indian Choghadiya day/night windows (8 + 8 segments),
    /// as in `service.panchanga_at`'s `choghadiya` block. Empty
    /// day/night lists in a polar partial report (see
    /// `choghadiya_error`).
    pub north_choghadiya: NorthChoghadiya,
    /// Current North Choghadiya segment at the queried instant
    /// (service `choghadiya.current`); `None` in a polar partial
    /// report or when the previous sunset needed for the
    /// before-sunrise branch is unavailable (see `choghadiya_error`).
    pub north_choghadiya_current: Option<NorthChoghadiyaCurrent>,
    /// Why the North Choghadiya limbs are empty/`None` (service key:
    /// `choghadiya_error`); `None` when computed.
    pub choghadiya_error: Option<String>,
}

impl PanchangaExtended {
    /// Name of this panchanga's samvatsara, from [`SAMVATSARA_NAMES`].
    pub fn samvatsara_name(&self) -> &'static str {
        samvatsara_name(self.samvatsara_index)
    }
}

/// Name of a samvatsara index (0 = Prabhava .. 59 = Akshaya), from
/// [`SAMVATSARA_NAMES`]. Out-of-range indices wrap modulo 60.
pub fn samvatsara_name(index: i64) -> &'static str {
    SAMVATSARA_NAMES[index.rem_euclid(60) as usize]
}

/// Proleptic-Gregorian `(year, month, day)` of a local JD (local days
/// start at JD fraction .5), via the civil-from-days algorithm.
/// Exposed only through [`samvatsara_index_at`]'s year extraction.
fn gregorian_ymd_from_jd_local(jd_local: f64) -> (i64, u32, u32) {
    // Days since 1970-01-01 (JD 2440587.5 = 1970-01-01 00:00).
    let days = (jd_local + 0.5).floor() as i64 - 2_440_588;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Moon–Sun elongation `(moon - sun) mod 360` at `jd_ut` from the
/// ephemeris, in `0..360`.
fn elongation_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    let (sun, moon) = sun_moon_longitudes(eph, jd_ut)?;
    Ok(elongation_deg(sun, moon))
}

/// Mean synodic month length (days) used as the mean-motion jump seed.
const MEAN_SYNODIC_MONTH_DAYS: f64 = 29.530588853;

/// Find the previous (`direction < 0`) or next (`direction > 0`) new moon
/// (Moon-Sun elongation crossing 360° -> 0°) relative to `anchor_jd_ut`.
///
/// The search seed comes from the actual elongation at the anchor (not a
/// sunrise/tithi combination), then a safeguarded Newton iteration on the
/// signed elongation uses `planet_longitude_and_speed` for the exact
/// relative speed, with bisection fallback. The bracket begins at the
/// anchor-phase-seeded root and expands symmetrically up to 32 days in
/// the search direction, so ordinary non-uniform lunar motion cannot push
/// the 360°->0° crossing outside the window.
fn new_moon_crossing<E: Ephemeris>(
    eph: &E,
    anchor_jd_ut: f64,
    direction: i32,
) -> Result<f64, String> {
    if !anchor_jd_ut.is_finite() {
        return Err(format!("new-moon search: non-finite anchor JD {anchor_jd_ut}"));
    }
    if direction != 1 && direction != -1 {
        return Err(format!(
            "new-moon search: direction must be +1 or -1, got {direction}"
        ));
    }
    let (sun, moon) = sun_moon_longitudes(eph, anchor_jd_ut)?;
    let elongation = elongation_deg(sun, moon);
    if direction < 0 && elongation == 0.0 {
        // The anchor is itself a new moon: it bounds the lunation
        // containing the anchor on the previous side.
        return Ok(anchor_jd_ut);
    }
    let phase_ahead = if direction > 0 {
        if elongation == 0.0 {
            360.0
        } else {
            360.0 - elongation
        }
    } else {
        elongation
    };
    // Mean-motion jump seed (days) from the actual elongation.
    let mean_rel = 360.0 / MEAN_SYNODIC_MONTH_DAYS;
    let dt_guess = (phase_ahead / mean_rel).min(32.0);

    // Signed phase from the nearest new moon in (-180, 180], oriented so
    // the target root crosses from negative to positive as search distance
    // s = direction * (jd - anchor_jd_ut) increases.
    let residual_g = |jd: f64| -> Result<f64, String> {
        let e = elongation_at(eph, jd)?;
        let signed = if e > 180.0 { e - 360.0 } else { e };
        Ok(direction as f64 * signed)
    };

    const MAX_OFFSET_DAYS: f64 = 32.0;
    let mut half = 1.0_f64;
    let (mut lo_s, mut hi_s);
    loop {
        lo_s = (dt_guess - half).max(0.0);
        hi_s = (dt_guess + half).min(MAX_OFFSET_DAYS);
        let g_lo = residual_g(anchor_jd_ut + direction as f64 * lo_s)?;
        let g_hi = residual_g(anchor_jd_ut + direction as f64 * hi_s)?;
        if g_lo < 0.0 && g_hi > 0.0 {
            break;
        }
        if g_lo < 0.0 && g_hi == 0.0 {
            return Ok(anchor_jd_ut + direction as f64 * hi_s);
        }
        if g_lo == 0.0 && g_hi > 0.0 && lo_s > 0.0 {
            return Ok(anchor_jd_ut + direction as f64 * lo_s);
        }
        if lo_s <= 0.0 && hi_s >= MAX_OFFSET_DAYS {
            return Err(format!(
                "no new moon within {MAX_OFFSET_DAYS} days of JD {anchor_jd_ut} \
                 (ephemeris failure?)"
            ));
        }
        let next_half = half * 2.0;
        if next_half <= half {
            return Err(format!(
                "no new moon within {MAX_OFFSET_DAYS} days of JD {anchor_jd_ut} \
                 (ephemeris failure?)"
            ));
        }
        half = next_half;
    }

    let mut s = if dt_guess > lo_s && dt_guess < hi_s {
        dt_guess
    } else {
        0.5 * (lo_s + hi_s)
    };
    for _ in 0..50 {
        let jd = anchor_jd_ut + direction as f64 * s;
        let (sun, moon, sun_speed, moon_speed) = sun_moon_longitudes_and_speeds(eph, jd)?;
        let e = elongation_deg(sun, moon);
        let signed = if e > 180.0 { e - 360.0 } else { e };
        let g = direction as f64 * signed;
        if g == 0.0 || g.abs() <= 1e-9 {
            return Ok(jd);
        }
        if g < 0.0 {
            lo_s = s;
        } else {
            hi_s = s;
        }
        if hi_s - lo_s <= 1e-9 {
            return Ok(anchor_jd_ut + direction as f64 * (0.5 * (lo_s + hi_s)));
        }
        let rel_speed = moon_speed - sun_speed;
        let newton = if rel_speed.is_finite() && rel_speed > 0.0 {
            s - g / rel_speed
        } else {
            f64::NAN
        };
        s = if newton.is_finite() && newton > lo_s && newton < hi_s {
            newton
        } else {
            0.5 * (lo_s + hi_s)
        };
    }
    Ok(anchor_jd_ut + direction as f64 * s)
}

/// `(lunar_month_index, adhika)` per `drik.lunar_month`'s core: take the
/// phase anchor `anchor_jd_ut` (the local-date sunrise for the public
/// lunar-month functions, or an explicit instant anchor fallback), find the
/// bounding new moons from the actual elongation at that anchor, and
/// compare the solar raasi (Sun's sign, 1..=12) at those new moons. At a
/// new moon the Moon and Sun share a sign, so the Sun's sign stands in
/// for drik's `raasi(new_moon)` Moon-sign lookup (its skipped-raasi
/// correction is unreachable at the Moon's <= ~15°/day motion). The index
/// formula `(solar_raasi + 1) % 12` is kept verbatim, quirk included.
fn lunar_month_core<E: Ephemeris>(
    eph: &E,
    anchor_jd_ut: f64,
) -> Result<(u32, bool), String> {
    let last_nm = new_moon_crossing(eph, anchor_jd_ut, -1)?;
    let next_nm = new_moon_crossing(eph, anchor_jd_ut, 1)?;
    let solar_raasi = |jd_nm: f64| -> Result<u32, String> {
        let (sun, _) = sun_moon_longitudes(eph, jd_nm)?;
        Ok((sun.rem_euclid(360.0) / 30.0).floor() as u32 + 1)
    };
    let (index, adhika) = lunar_month_from_signs(solar_raasi(last_nm)?, solar_raasi(next_nm)?);
    Ok((index, adhika))
}

/// Pure core of `drik.lunar_month`: given the solar raasi numbers
/// (1..=12) at the last and next new moons, return `(index, adhika)`
/// with the oracle's `(this + 1) % 12` formula (so solar raasi 11 —
/// Aquarius — yields index 0, the Phalguna quirk).
fn lunar_month_from_signs(this_solar_raasi: u32, next_solar_raasi: u32) -> (u32, bool) {
    let adhika = this_solar_raasi == next_solar_raasi;
    ((this_solar_raasi + 1) % 12, adhika)
}

/// Shared lunar-month implementation anchored at a known phase anchor
/// (`anchor_jd_ut`, normally the date's sunrise; callers with no sunrise
/// may pass the query instant). Nija-maasa needs the previous month: its
/// sunrise anchor 30 days earlier is looked up with the same rise/set
/// mode and falls back to the instant anchor when no sunrise exists, and
/// any failure of that previous-month lookup degrades to `nija = false`
/// rather than failing the current month.
#[allow(clippy::too_many_arguments)] // mirrors PyJHora's lunar-month helper
fn lunar_month_from_anchor_inner<E: Ephemeris>(
    eph: &E,
    anchor_jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    mode: AyanamsaMode,
    elevation_m: f64,
    rise_mode: RiseSetMode,
) -> Result<LunarMonth, String> {
    let (index, adhika) = lunar_month_core(eph, anchor_jd_ut)?;
    let nija_maasa = if adhika {
        false
    } else {
        let prev_probe = anchor_jd_ut - 30.0;
        let prev_anchor = find_sun_event(
            eph,
            prev_probe,
            lat_deg,
            lon_geo_deg,
            tz_hours,
            true,
            rise_mode.sun_altitude_deg(),
            mode,
            elevation_m,
            rise_mode,
        )
        .unwrap_or(prev_probe);
        match lunar_month_core(eph, prev_anchor) {
            Ok((pidx, padhika)) => pidx == index && padhika,
            Err(_) => false,
        }
    };
    Ok(LunarMonth {
        index,
        adhika_maasa: adhika,
        nija_maasa,
    })
}

#[allow(clippy::too_many_arguments)] // flat JD/place/mode mirror per crate style
fn lunar_month_at_inner<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    mode: AyanamsaMode,
    elevation_m: f64,
    rise_mode: RiseSetMode,
) -> Result<LunarMonth, String> {
    if !jd_ut.is_finite()
        || !lat_deg.is_finite()
        || !lon_geo_deg.is_finite()
        || !tz_hours.is_finite()
    {
        return Err("lunar_month_at: non-finite jd/lat/lon/tz argument".to_string());
    }
    let sunrise = find_sun_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        rise_mode.sun_altitude_deg(),
        mode,
        elevation_m,
        rise_mode,
    )?;
    lunar_month_from_anchor_inner(
        eph,
        sunrise,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        mode,
        elevation_m,
        rise_mode,
    )
}

/// Amanta lunar month at `jd_ut` (index per [`LunarMonth`], including
/// the oracle's Phalguna-as-0 quirk), using an ephemeris returning
/// sidereal longitudes. Mirrors `drik.lunar_month` with the crate-default
/// `Hindu` rise/set convention for the sunrise anchor.
pub fn lunar_month_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<LunarMonth, String> {
    lunar_month_at_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Like [`lunar_month_at`] with an explicit solar rise/set convention for
/// the sunrise anchor (and the previous-month sunrise anchor used by the
/// nija-maasa check).
pub fn lunar_month_at_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<LunarMonth, String> {
    lunar_month_at_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        0.0,
        rise_mode,
    )
}

/// Like [`lunar_month_at`] but with a caller-supplied constant ayanamsa
/// for the sunrise anchoring (0.0 = ephemeris already tropical). The
/// lunar-month arithmetic itself uses the ephemeris longitudes as
/// returned.
pub fn lunar_month_at_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
) -> Result<LunarMonth, String> {
    lunar_month_at_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Constant(ayanamsa_deg),
        0.0,
        RiseSetMode::Hindu,
    )
}

/// Amanta lunar month computed from an explicit phase anchor
/// `anchor_jd_ut` (UT JD), without requiring a sunrise lookup on the
/// anchor date. Pass the already-computed sunrise when available; at
/// polar dates where no sunrise exists pass the query instant as the
/// anchor (best-effort degradation). Nija-maasa looks for a sunrise 30
/// days earlier with the same convention, falls back to the instant
/// anchor when unavailable, and degrades to `nija_maasa = false` if the
/// previous month cannot be computed.
pub fn lunar_month_from_anchor<E: Ephemeris>(
    eph: &E,
    anchor_jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<LunarMonth, String> {
    lunar_month_from_anchor_with_mode(
        eph,
        anchor_jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        RiseSetMode::Hindu,
    )
}

/// Like [`lunar_month_from_anchor`] with an explicit solar rise/set
/// convention for the previous-month (nija) sunrise probe.
pub fn lunar_month_from_anchor_with_mode<E: Ephemeris>(
    eph: &E,
    anchor_jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<LunarMonth, String> {
    if !anchor_jd_ut.is_finite()
        || !lat_deg.is_finite()
        || !lon_geo_deg.is_finite()
        || !tz_hours.is_finite()
    {
        return Err("lunar_month_from_anchor: non-finite jd/lat/lon/tz argument".to_string());
    }
    lunar_month_from_anchor_inner(
        eph,
        anchor_jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        0.0,
        rise_mode,
    )
}

/// Angular difference `(lon - target)` wrapped to (-180, 180] degrees.
fn angular_diff_deg(lon: f64, target: f64) -> f64 {
    (lon - target + 180.0).rem_euclid(360.0) - 180.0
}

/// Validated ephemeris longitude (deg, normalised 0..360) of `planet`
/// at `jd_ut`; errors naming the body on non-finite output.
fn planet_longitude_at<E: Ephemeris>(eph: &E, jd_ut: f64, planet: u8) -> Result<f64, String> {
    let lon = eph.planet_longitude(jd_ut, planet)?;
    if !lon.is_finite() {
        return Err(format!(
            "ephemeris returned non-finite {} longitude {lon} at JD(UT) {jd_ut}",
            body_name(planet)
        ));
    }
    Ok(lon.rem_euclid(360.0))
}

/// Sign-entry search engine porting `drik.next_planet_entry_date`
/// (`jhora/panchanga/drik.py:3107-3241`, direction ±1 via
/// `previous_planet_entry_date` :2917): find the instant `planet`'s
/// sidereal longitude crosses a sign boundary in the search direction.
/// `target_sign = None` selects the next boundary ahead (`direction >
/// 0`: entry into the following sign; `direction < 0`: entry into the
/// current sign); `Some(s)` targets the boundary at `s * 30°` (Python's
/// `raasi = s + 1` parameter, :3141). Returns `(entered_sign_idx,
/// jd_ut)` where the sign is the one entered in forward time at that
/// boundary (for `direction < 0`, the last entry into `entered_sign`).
///
/// Python semantics mirrored: an instant already within 1e-4° of the
/// target boundary is nudged 0.01 d in the search direction first
/// (:3180-3182), so exact-boundary inputs resolve to the neighbouring
/// crossing in the search direction, not `jd_ut` itself. A mean-motion
/// jump seed locates the expected crossing, then a safeguarded
/// Newton/bisection step on the sign-boundary residual using
/// `planet_longitude_and_speed` refines it (no fixed-step scan). Return
/// is a UT JD (Python returns a local JD), per crate convention.
///
/// Direct-motion bodies (Sun, Moon) are the supported pub-API cases;
/// for other planets the nearest crossing in the search direction is
/// returned for direct motion (retrograde stations near a boundary can
/// defeat the direct-motion assumption).
/// Python's Rahu boundary inversion (:3136-3139) and ascendant entry
/// (`next_ascendant_entry_date`, houses-based) are not ported.
fn planet_sign_entry<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    planet: u8,
    direction: i32,
    target_sign: Option<u32>,
) -> Result<(u32, f64), String> {
    if !jd_ut.is_finite() {
        return Err(format!("sign-entry search: non-finite jd_ut {jd_ut}"));
    }
    if direction != 1 && direction != -1 {
        return Err(format!(
            "sign-entry search: direction must be +1 or -1, got {direction}"
        ));
    }
    if let Some(s) = target_sign {
        if s >= 12 {
            return Err(format!("sign-entry search: sign_idx must be < 12, got {s}"));
        }
    }
    let lon0 = planet_longitude_at(eph, jd_ut, planet)?;
    let sign0 = (lon0 / 30.0).floor() as u32;
    let entered_sign = target_sign.unwrap_or(if direction > 0 {
        (sign0 + 1) % 12
    } else {
        sign0
    });
    let target = entered_sign as f64 * 30.0;

    // Search cap by body (Python max_speeds table, :3152-3174, rounded
    // conservatively): a full sign for the Sun is <= ~32 d (min speed
    // ~0.95°/d), a targeted Sun sign <= one sidereal year; the Moon
    // crosses a sign in <= ~3 d, any sign within one sidereal month
    // (27.3 d).
    let cap: f64 = match planet {
        SUN_ID => {
            if target_sign.is_some() {
                400.0
            } else {
                45.0
            }
        }
        MOON_ID => {
            if target_sign.is_some() {
                40.0
            } else {
                6.0
            }
        }
        _ => 400.0,
    };

    // Nudge off an exact-boundary start, as Python (:3180-3182).
    let (start_jd, start_lon) = if angular_diff_deg(lon0, target).abs() < 1e-4 {
        let t = jd_ut + 0.01 * direction as f64;
        (t, planet_longitude_at(eph, t, planet)?)
    } else {
        (jd_ut, lon0)
    };

    // Mean-motion jump seed in the search direction. The angular travel
    // is the positive distance to the target boundary in the chosen
    // direction (full cycle when the start sits on the boundary after
    // the exact-boundary nudge).
    let mean_rate = match planet {
        SUN_ID => 360.0 / SIDEREAL_YEAR_DAYS,
        MOON_ID => 360.0 / 27.321661,
        _ => {
            let (_, speed) = eph.planet_longitude_and_speed(start_jd, planet)?;
            if speed.is_finite() && speed > 0.0 {
                speed
            } else {
                360.0 / SIDEREAL_YEAR_DAYS
            }
        }
    };
    let travel_deg = if direction > 0 {
        if target > start_lon {
            target - start_lon
        } else {
            target + 360.0 - start_lon
        }
    } else if target < start_lon {
        start_lon - target
    } else {
        start_lon + 360.0 - target
    };
    let s_seed = if mean_rate.is_finite() && mean_rate > 0.0 {
        (travel_deg / mean_rate).clamp(0.0, cap)
    } else {
        0.0
    };

    // Residual oriented so the target crossing goes negative -> positive
    // as search distance s increases (direct motion, forward or backward).
    let residual_g = |jd: f64| -> Result<f64, String> {
        Ok(direction as f64
            * angular_diff_deg(planet_longitude_at(eph, jd, planet)?, target))
    };

    // Bracket around the jump seed, expanding symmetrically up to cap.
    let mut half = 2.0_f64.min(cap);
    let (mut lo_s, mut hi_s);
    loop {
        lo_s = (s_seed - half).max(0.0);
        hi_s = (s_seed + half).min(cap);
        let g_lo = residual_g(start_jd + direction as f64 * lo_s)?;
        let g_hi = residual_g(start_jd + direction as f64 * hi_s)?;
        if g_lo < 0.0 && g_hi > 0.0 {
            break;
        }
        if g_lo < 0.0 && g_hi == 0.0 {
            return Ok((entered_sign, start_jd + direction as f64 * hi_s));
        }
        if g_lo == 0.0 && g_hi > 0.0 && lo_s > 0.0 {
            return Ok((entered_sign, start_jd + direction as f64 * lo_s));
        }
        if lo_s <= 0.0 && hi_s >= cap {
            return Err(format!(
                "no {} entry into sign {entered_sign} within {cap} days {} JD(UT) {jd_ut}",
                body_name(planet),
                if direction > 0 { "after" } else { "before" }
            ));
        }
        let next_half = half * 2.0;
        if next_half <= half {
            return Err(format!(
                "no {} entry into sign {entered_sign} within {cap} days {} JD(UT) {jd_ut}",
                body_name(planet),
                if direction > 0 { "after" } else { "before" }
            ));
        }
        half = next_half;
    }

    // Safeguarded Newton on the oriented residual; bisection whenever the
    // Newton step leaves the bracket or speed is non-positive.
    let mut s = if s_seed > lo_s && s_seed < hi_s {
        s_seed
    } else {
        0.5 * (lo_s + hi_s)
    };
    for _ in 0..50 {
        let jd = start_jd + direction as f64 * s;
        let (lon, speed) = eph.planet_longitude_and_speed(jd, planet)?;
        if !lon.is_finite() {
            return Err(format!(
                "ephemeris returned non-finite {} longitude {lon} at JD(UT) {jd}",
                body_name(planet)
            ));
        }
        if !speed.is_finite() {
            return Err(format!(
                "ephemeris returned non-finite {} longitude speed {speed} at JD(UT) {jd}",
                body_name(planet)
            ));
        }
        let g = direction as f64 * angular_diff_deg(lon.rem_euclid(360.0), target);
        if g == 0.0 || g.abs() <= 1e-9 {
            return Ok((entered_sign, jd));
        }
        if g < 0.0 {
            lo_s = s;
        } else {
            hi_s = s;
        }
        if hi_s - lo_s <= 1e-9 {
            return Ok((
                entered_sign,
                start_jd + direction as f64 * (0.5 * (lo_s + hi_s)),
            ));
        }
        // dg/ds = signed longitude speed for direct motion.
        let newton = if speed > 0.0 {
            s - g / speed
        } else {
            f64::NAN
        };
        s = if newton.is_finite() && newton > lo_s && newton < hi_s {
            newton
        } else {
            0.5 * (lo_s + hi_s)
        };
    }
    Ok((entered_sign, start_jd + direction as f64 * s))
}

/// Next Sun sign entry (sankranti) at/after `jd_ut`: the instant the
/// sidereal Sun next crosses a sign boundary, and the sign entered
/// (0 = Aries .. 11 = Pisces). Ports `drik.next_sankranti_date_from_jd`
/// (`jhora/panchanga/drik.py:2418-2422`) → `next_planet_entry_date`
/// (Sun, direction +1, :3107), returned as a UT JD (Python returns the
/// local date tuple + a zodiac index taken from the exact longitude's
/// floor, which reads one sign low when the longitude lands an
/// epsilon below the boundary; here the entered sign is exact).
pub fn next_sun_sign_entry_jd_ut<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<(u32, f64), String> {
    planet_sign_entry(eph, jd_ut, SUN_ID, 1, None)
}

/// Previous Sun sign entry (sankranti) at/before `jd_ut`: the most
/// recent sign-boundary crossing, and the sign entered in forward
/// time. Ports `drik.previous_sankranti_date_from_jd` (drik.py:2423).
pub fn previous_sun_sign_entry_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
) -> Result<(u32, f64), String> {
    planet_sign_entry(eph, jd_ut, SUN_ID, -1, None)
}

/// Next entry of the sidereal Sun into sign `sign_idx` (0 = Aries ..
/// 11 = Pisces) at/after `jd_ut`. Ports the `raasi` parameter of
/// `drik.next_planet_entry_date` (drik.py:3141, `raasi = sign_idx + 1`);
/// with `sign_idx = 0` this is `drik.next_solar_year` (drik.py:4210,
/// next Mesha sankranti).
pub fn next_sun_entry_into_sign_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    sign_idx: u32,
) -> Result<f64, String> {
    Ok(planet_sign_entry(eph, jd_ut, SUN_ID, 1, Some(sign_idx))?.1)
}

/// Previous entry of the sidereal Sun into sign `sign_idx` at/before
/// `jd_ut` (the last forward-time entry into that sign). Ports
/// `previous_planet_entry_date` (drik.py:2917) with `raasi`; with
/// `sign_idx = 0` this is `drik.previous_solar_year` (drik.py:4215,
/// previous Mesha sankranti — the search behind samvatsara).
pub fn previous_sun_entry_into_sign_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    sign_idx: u32,
) -> Result<f64, String> {
    Ok(planet_sign_entry(eph, jd_ut, SUN_ID, -1, Some(sign_idx))?.1)
}

/// Next Mesha (sidereal Aries) sankranti at/after `jd_ut` (UT JD).
/// Ports `drik.next_solar_year` (drik.py:4210).
pub fn next_solar_year_jd_ut<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    next_sun_entry_into_sign_jd_ut(eph, jd_ut, 0)
}

/// Previous Mesha (sidereal Aries) sankranti at/before `jd_ut`
/// (UT JD). Ports `drik.previous_solar_year` (drik.py:4215).
pub fn previous_solar_year_jd_ut<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    previous_sun_entry_into_sign_jd_ut(eph, jd_ut, 0)
}

/// Next Moon sign entry at/after `jd_ut`, and the sign entered.
/// Ports `drik.next_planet_entry_date(const._MOON, ...)` (drik.py:3107;
/// used internally e.g. for panchaka timings, drik.py:3904). Note the
/// service exposes no nakshatra-end/entry limb (its nakshatra output is
/// index/pada only), so this is the sign-entry analogue of the Python
/// search, not a nakshatra-end calculator.
pub fn next_moon_sign_entry_jd_ut<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<(u32, f64), String> {
    planet_sign_entry(eph, jd_ut, MOON_ID, 1, None)
}

/// Previous Moon sign entry at/before `jd_ut`, and the sign entered
/// in forward time. Ports `drik.previous_planet_entry_date` (Moon).
pub fn previous_moon_sign_entry_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
) -> Result<(u32, f64), String> {
    planet_sign_entry(eph, jd_ut, MOON_ID, -1, None)
}

/// Tropical year length (days), `jhora/const.py:tropical_year`.
pub const TROPICAL_YEAR_DAYS: f64 = 365.242190;

/// Sidereal year length (days), `jhora/const.py:sidereal_year`.
pub const SIDEREAL_YEAR_DAYS: f64 = 365.256364;

/// Varsha (annual-progress) subdivision indices for
/// [`next_solar_date_jd_ut`], mirroring `drik.next_solar_date`'s
/// positional parameters (drik.py:2486). All indices are 1-based;
/// all-ones is the birth instant itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VarshaSubdivisions {
    pub years: u32,
    pub months: u32,
    pub sixty_hours: u32,
    pub sookshma: u32,
    pub prana: u32,
    pub dehantar: u32,
}

impl Default for VarshaSubdivisions {
    fn default() -> Self {
        VarshaSubdivisions {
            years: 1,
            months: 1,
            sixty_hours: 1,
            sookshma: 1,
            prana: 1,
            dehantar: 1,
        }
    }
}

/// Solar-return JD (UT) for a Varsha subdivision of the year starting
/// at `dob_jd_ut`, porting `drik.next_solar_date` (drik.py:2486) via
/// `__next_solar_jd` (:2458) *including its framing behaviour*: Python
/// forms the guess in local-JD numbers (`jd_at_dob + year_len*frac`)
/// but evaluates Sun longitudes treating those numbers as UT, then
/// steps whole days forward until the longitude falls in the 1°
/// window `(target, target+1)`, steps back a day, and interpolates
/// the crossing (returned as a local JD). The result is therefore
/// the target-longitude crossing at-or-after that walk — which,
/// when the guess overshoots the 1° window (daily Sun motion
/// ~1.02° > window), rounds a full year forward (measured: Delhi
/// months=2 returns the +30° crossing one year later than the true
/// subdivision instant). This port reproduces that walk in the same
/// mixed frame (`tz_hours` supplies the offset; the returned UT JD
/// equals Python's local-JD return minus `tz/24`, verified against
/// the oracle), with bisection finishing the crossing Python
/// Lagrange-interpolates. One deviation: the window test is
/// wrap-safe (`angular_diff in (0,1)`) where Python compares raw
/// longitudes (its window is unreachable when target ∈ (359°,360°)).
/// `frac` is Python's cumulative 12-fold fraction
/// (`(years-1)/1 + (months-1)/12 + (sixty_hours-1)/144 + …`,
/// :2532-2544); `use_sidereal` selects the guess year-length
/// constant (const.py:275/280). All-ones subdivisions return
/// `dob_jd_ut` unchanged. Errors on non-finite JD/tz, any index < 1,
/// no window entry within 400 day-steps, or ephemeris failure.
/// Service caller: `annual_dasha` Patyayini (app/service.py:1568).
pub fn next_solar_date_jd_ut<E: Ephemeris>(
    eph: &E,
    dob_jd_ut: f64,
    tz_hours: f64,
    subdiv: VarshaSubdivisions,
    use_sidereal: bool,
) -> Result<f64, String> {
    if !dob_jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err(format!(
            "next_solar_date_jd_ut: non-finite dob_jd_ut {dob_jd_ut} or tz_hours {tz_hours}"
        ));
    }
    let fields = [
        ("years", subdiv.years, 1.0),
        ("months", subdiv.months, 12.0),
        ("sixty_hours", subdiv.sixty_hours, 144.0),
        ("sookshma", subdiv.sookshma, 1728.0),
        ("prana", subdiv.prana, 20736.0),
        ("dehantar", subdiv.dehantar, 248832.0),
    ];
    let mut frac_of_year = 0.0;
    for (name, idx, denom) in fields {
        if idx < 1 {
            return Err(format!(
                "next_solar_date_jd_ut: {name} index must be >= 1, got {idx}"
            ));
        }
        frac_of_year += (idx - 1) as f64 / denom;
    }
    if frac_of_year == 0.0 {
        return Ok(dob_jd_ut);
    }
    let natal_lon = planet_longitude_at(eph, dob_jd_ut, SUN_ID)?;
    let target = (natal_lon + 360.0 * frac_of_year).rem_euclid(360.0);
    let year_len = if use_sidereal {
        SIDEREAL_YEAR_DAYS
    } else {
        TROPICAL_YEAR_DAYS
    };
    // Python frame behaviour (see doc): guess formed in local-JD
    // numbers, longitude queries treat numbers as UT. Walk whole
    // days from the guess until lon-target (wrapped) is in (0,1) deg.
    let guess_num = dob_jd_ut + tz_hours / 24.0 + year_len * frac_of_year;
    let lon_at = |t: f64| -> Result<f64, String> { planet_longitude_at(eph, t, SUN_ID) };
    let mut found_day: Option<f64> = None;
    let mut n = guess_num;
    for _ in 0..=400 {
        let d = (lon_at(n)? - target).rem_euclid(360.0);
        if d > 0.0 && d < 1.0 {
            found_day = Some(n);
            break;
        }
        n += 1.0;
    }
    let found_day = found_day.ok_or_else(|| {
        format!(
            "no Sun longitude in 1-degree window after target {target} deg within 400 days of guess {guess_num}"
        )
    })?;
    // Bisect the upward crossing in (found_day - 1, found_day]:
    // diff(lo) < 0 <= diff(hi) in wrapped terms (lo is one day
    // before the window-entry sample, where diff > -1.1 deg).
    let diff_at = |t: f64| -> Result<f64, String> { Ok(angular_diff_deg(lon_at(t)?, target)) };
    let (mut lo, mut hi) = (found_day - 1.0, found_day);
    let mut dlo = diff_at(lo)?;
    for _ in 0..80 {
        if hi - lo < 1e-9 {
            break;
        }
        let mid = 0.5 * (lo + hi);
        let dm = diff_at(mid)?;
        if dm == 0.0 {
            return Ok(mid);
        }
        if (dm < 0.0) == (dlo < 0.0) {
            lo = mid;
            dlo = dm;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}

/// Samvatsara index 0..=59 at `jd_ut`: ports `drik.samvatsara`'s
/// algorithm — find the most recent Mesha sankranti (sidereal Sun entry
/// into Aries, longitude crossing 0°) at/before `jd_ut`, take its local
/// Gregorian year `Y`, and return `((Y - 1) - 1926) mod 60` (the `-1`
/// is drik's year>0 adjustment removing year 0). drik finds the
/// sankranti by stepping sunsets back day by day from the previous
/// panchanga day until the Sun is within the first degree of Aries at
/// sunset; for an April event the year agrees with the crossing-time
/// method used here. See the module docs for why the live service's
/// samvatsara limb currently errors instead of returning this value.
pub fn samvatsara_index_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
) -> Result<i64, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() {
        return Err("samvatsara_index_at: non-finite jd/tz argument".to_string());
    }
    // Previous Mesha sankranti via the shared sign-entry search
    // (ports drik.previous_solar_year / _previous_sankranti_date_new).
    let crossing = previous_sun_entry_into_sign_jd_ut(eph, jd_ut, 0)?;
    let (year, _, _) = gregorian_ymd_from_jd_local(crossing + tz_hours / 24.0);
    let y = if year > 0 { year - 1 } else { year };
    Ok((y - 1926).rem_euclid(60))
}

/// One of `n` equal segments of `[start, start + total]`.
fn segment_window(start: f64, total: f64, idx: usize, n: usize) -> (f64, f64) {
    let step = total / n as f64;
    (start + idx as f64 * step, start + (idx + 1) as f64 * step)
}

/// Rahu kaalam, yamagandam and gulikai windows (UT JD pairs) for a day
/// with the given sunrise/sunset (UT JDs) and vaara (0 = Sunday),
/// porting `drik.trikalam`: each window starts at
/// `sunrise + offset[vaara] * day_length` and lasts 1/8 of the day
/// length. (drik computes in local float hours; the instants agree.)
pub fn kaala_windows(sunrise_jd_ut: f64, sunset_jd_ut: f64, vaara: u32) -> KaalaWindows {
    let day = sunset_jd_ut - sunrise_jd_ut;
    let v = (vaara % 7) as usize;
    let window = |offset: f64| {
        let s = sunrise_jd_ut + offset * day;
        (s, s + 0.125 * day)
    };
    KaalaWindows {
        rahu_kaalam: window(RAHU_KAALAM_OFFSETS[v]),
        yamagandam: window(YAMAGANDAM_OFFSETS[v]),
        gulikai: window(GULIKAI_OFFSETS[v]),
    }
}

/// Durmuhurtam windows (UT JD pairs) for a day, porting
/// `drik.durmuhurtam`: weekday offsets in 1/12-day units from sunrise
/// (Tuesday's second window from sunset in night-length units), each
/// window lasting `0.8/12` of the day length; zero-offset entries are
/// skipped (1 window on Sun/Wed/Sat, 2 otherwise). `next_sunrise_jd_ut`
/// is the following local date's sunrise.
pub fn durmuhurtam_windows(
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
    vaara: u32,
) -> Vec<(f64, f64)> {
    let day = sunset_jd_ut - sunrise_jd_ut;
    let night = next_sunrise_jd_ut - sunset_jd_ut;
    let v = (vaara % 7) as usize;
    let mut out = Vec::new();
    for (i, &offset) in DURMUHURTA_OFFSETS[v].iter().enumerate() {
        if offset != 0.0 {
            let (base, dur) = if v == 2 && i == 1 {
                (sunset_jd_ut, night)
            } else {
                (sunrise_jd_ut, day)
            };
            let s = base + dur * offset / 12.0;
            out.push((s, s + day * 0.8 / 12.0));
        }
    }
    out
}

/// Abhijit muhurta window (UT JD pair): the 8th of the 15 day muhurtas,
/// `sunrise + 7/15 .. 8/15` of the day length. Ports
/// `drik.abhijit_muhurta`.
pub fn abhijit_muhurta_window(sunrise_jd_ut: f64, sunset_jd_ut: f64) -> (f64, f64) {
    let day = sunset_jd_ut - sunrise_jd_ut;
    (
        sunrise_jd_ut + 7.0 / 15.0 * day,
        sunrise_jd_ut + 8.0 / 15.0 * day,
    )
}

/// Gauri Choghadiya type names (index 0..=6), from
/// `jhora/const.py:gauri_choghadiya_types` (0 = Udveg .. 6 = Rog).
pub const GAURI_CHOGHADIYA_TYPE_NAMES: [&str; 7] = [
    "Udveg", "Chara", "Laabha", "Amrit", "Kaala", "Shubha", "Rog",
];

/// Gauri Choghadiya type qualities (index 0..=6), from
/// `jhora/const.py:gauri_choghadiya_types` parentheticals.
pub const GAURI_CHOGHADIYA_TYPE_QUALITY: [&str; 7] =
    ["Bad", "Good", "Good", "Good", "Bad", "Good", "Bad"];

/// One Gauri Choghadiya segment: type index (0..=6, see
/// [`GAURI_CHOGHADIYA_TYPE_NAMES`]) plus its `(start, end)` UT JD span.
/// Mirrors `service.panchanga_at`'s `gauri_choghadiya` entries
/// (`{type_index, name, quality, start, end}` with local-time strings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GauriSegment {
    pub type_index: u8,
    pub start_jd_ut: f64,
    pub end_jd_ut: f64,
}

impl GauriSegment {
    /// Type name (0 = Udveg .. 6 = Rog).
    pub fn type_name(&self) -> &'static str {
        GAURI_CHOGHADIYA_TYPE_NAMES[self.type_index as usize % 7]
    }
    /// Type quality ("Good"/"Bad").
    pub fn type_quality(&self) -> &'static str {
        GAURI_CHOGHADIYA_TYPE_QUALITY[self.type_index as usize % 7]
    }
}

/// All 16 Gauri Choghadiya segments for a day: 8 day segments
/// (sunrise->sunset in eighths) then 8 night segments
/// (sunset->next sunrise). Ports `drik.gauri_choghadiya`
/// (drik.py:1384), called by `service.panchanga_at`.
pub fn gauri_choghadiya_windows(
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
    vaara: u32,
) -> Vec<GauriSegment> {
    let day = sunset_jd_ut - sunrise_jd_ut;
    let night = next_sunrise_jd_ut - sunset_jd_ut;
    let v = (vaara % 7) as usize;
    let mut out = Vec::with_capacity(16);
    for (i, &t) in GAURI_CHOGHADIYA_DAY_TABLE[v].iter().enumerate() {
        let (s, e) = segment_window(sunrise_jd_ut, day, i, 8);
        out.push(GauriSegment {
            type_index: t,
            start_jd_ut: s,
            end_jd_ut: e,
        });
    }
    for (i, &t) in GAURI_CHOGHADIYA_NIGHT_TABLE[v].iter().enumerate() {
        let (s, e) = segment_window(sunset_jd_ut, night, i, 8);
        out.push(GauriSegment {
            type_index: t,
            start_jd_ut: s,
            end_jd_ut: e,
        });
    }
    out
}

/// Amrit kaalam windows (UT JD pairs): the Gauri Choghadiya segments of
/// type 3 (Amrit) across day and night, porting `drik.amrit_kaalam`
/// (exposed by `service.muhurta_at`).
pub fn amrit_kaalam_windows(
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
    vaara: u32,
) -> Vec<(f64, f64)> {
    gauri_choghadiya_windows(sunrise_jd_ut, sunset_jd_ut, next_sunrise_jd_ut, vaara)
        .into_iter()
        .filter(|seg| seg.type_index == 3)
        .map(|seg| (seg.start_jd_ut, seg.end_jd_ut))
        .collect()
}

/// North Indian Choghadiya cycle names, in hosted `_north_choghadiya`
/// sequence order (`seq = ["Amrit", "Kaal", "Shubh", "Rog", "Char",
/// "Udveg", "Labh"]`).
pub const NORTH_CHOGHADIYA_NAMES: [&str; 7] = [
    "Amrit", "Kaal", "Shubh", "Rog", "Char", "Udveg", "Labh",
];

/// Hosted `_north_choghadiya` weekday start offsets, Sunday..Saturday
/// (`day_start = {0:4, 1:0, 2:1, 3:2, 4:3, 5:4, 6:5}`).
const NORTH_CHOGHADIYA_DAY_START: [usize; 7] = [4, 0, 1, 2, 3, 4, 5];

/// Hosted `_north_choghadiya` night start offsets, Sunday..Saturday
/// (`night_start = {0:0, 1:1, 2:2, 3:3, 4:4, 5:5, 6:6}`).
const NORTH_CHOGHADIYA_NIGHT_START: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];

/// One North Indian Choghadiya segment: cycle name plus `(start, end)`
/// UT JD span. Field shape mirrors the service's `choghadiya` day/night
/// entries (`{name, start, end}`; no quality field in the North
/// convention).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NorthChoghadiyaSegment {
    pub name: &'static str,
    pub start_jd_ut: f64,
    pub end_jd_ut: f64,
}

/// North Indian Choghadiya for one day: 8 day segments
/// (sunrise->sunset) and 8 night segments (sunset->next sunrise).
/// The `{"day": ..., "night": ...}` shape mirrors
/// `service.panchanga_at`'s `choghadiya` block.
#[derive(Debug, Clone, PartialEq)]
pub struct NorthChoghadiya {
    pub day: Vec<NorthChoghadiyaSegment>,
    pub night: Vec<NorthChoghadiyaSegment>,
}

/// North Indian Choghadiya windows for the day with the given
/// sunrise/sunset/next-sunrise (UT JDs) and vaara (0 = Sunday).
/// Mirrors hosted `app.service._north_choghadiya` exactly: 8 segments
/// per half cycling `NORTH_CHOGHADIYA_NAMES` from the weekday start
/// offset.
pub fn north_choghadiya_windows(
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
    vaara: u32,
) -> NorthChoghadiya {
    let day_dur = sunset_jd_ut - sunrise_jd_ut;
    let night_dur = next_sunrise_jd_ut - sunset_jd_ut;
    let v = (vaara % 7) as usize;
    let day_start = NORTH_CHOGHADIYA_DAY_START[v];
    let night_start = NORTH_CHOGHADIYA_NIGHT_START[v];
    NorthChoghadiya {
        day: (0..8)
            .map(|i| {
                let (s, e) = segment_window(sunrise_jd_ut, day_dur, i, 8);
                NorthChoghadiyaSegment {
                    name: NORTH_CHOGHADIYA_NAMES[(day_start + i) % 7],
                    start_jd_ut: s,
                    end_jd_ut: e,
                }
            })
            .collect(),
        night: (0..8)
            .map(|i| {
                let (s, e) = segment_window(sunset_jd_ut, night_dur, i, 8);
                NorthChoghadiyaSegment {
                    name: NORTH_CHOGHADIYA_NAMES[(night_start + i) % 7],
                    start_jd_ut: s,
                    end_jd_ut: e,
                }
            })
            .collect(),
    }
}

/// Current North Choghadiya segment at `jd_ut`, mirroring the
/// `current` computation in `service.py:_north_choghadiya`
/// (service.py:1135-1148): daytime and nighttime segments carry
/// start/end; before today's sunrise the previous night's segment
/// is reported with name only (`start/end = None`, as the service
/// returns only `{period, name}` there). `prev_sunset_jd_ut` is the
/// previous local date's sunset and `prev_vaara` its vaara (both
/// only consulted in the before-sunrise branch).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NorthChoghadiyaCurrent {
    /// True for a day segment, false for a night segment.
    pub is_day: bool,
    pub name: &'static str,
    pub start_jd_ut: Option<f64>,
    pub end_jd_ut: Option<f64>,
}

/// Current North Choghadiya segment at `jd_ut`, using the same hosted
/// day/night start offsets as [`north_choghadiya_windows`].
pub fn north_choghadiya_current_at(
    jd_ut: f64,
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
    prev_sunset_jd_ut: f64,
    vaara: u32,
    prev_vaara: u32,
) -> NorthChoghadiyaCurrent {
    let day_step = (sunset_jd_ut - sunrise_jd_ut) / 8.0;
    let night_step = (next_sunrise_jd_ut - sunset_jd_ut) / 8.0;
    let v = (vaara % 7) as usize;
    if jd_ut >= sunrise_jd_ut && jd_ut < sunset_jd_ut {
        let idx = if day_step > 0.0 {
            ((jd_ut - sunrise_jd_ut) / day_step) as i64
        } else {
            0
        }
        .clamp(0, 7) as usize;
        let name = NORTH_CHOGHADIYA_NAMES[(NORTH_CHOGHADIYA_DAY_START[v] + idx) % 7];
        return NorthChoghadiyaCurrent {
            is_day: true,
            name,
            start_jd_ut: Some(sunrise_jd_ut + idx as f64 * day_step),
            end_jd_ut: Some(sunrise_jd_ut + (idx as f64 + 1.0) * day_step),
        };
    }
    if jd_ut >= sunset_jd_ut {
        let idx = if night_step > 0.0 {
            ((jd_ut - sunset_jd_ut) / night_step) as i64
        } else {
            0
        }
        .clamp(0, 7) as usize;
        let name = NORTH_CHOGHADIYA_NAMES[(NORTH_CHOGHADIYA_NIGHT_START[v] + idx) % 7];
        return NorthChoghadiyaCurrent {
            is_day: false,
            name,
            start_jd_ut: Some(sunset_jd_ut + idx as f64 * night_step),
            end_jd_ut: Some(sunset_jd_ut + (idx as f64 + 1.0) * night_step),
        };
    }
    // Before today's sunrise: previous night's segment (name only).
    let p_step = (sunrise_jd_ut - prev_sunset_jd_ut) / 8.0;
    let idx = if p_step > 0.0 {
        ((jd_ut - prev_sunset_jd_ut) / p_step) as i64
    } else {
        7
    }
    .clamp(0, 7) as usize;
    let pv = (prev_vaara % 7) as usize;
    NorthChoghadiyaCurrent {
        is_day: false,
        name: NORTH_CHOGHADIYA_NAMES[(NORTH_CHOGHADIYA_NIGHT_START[pv] + idx) % 7],
        start_jd_ut: None,
        end_jd_ut: None,
    }
}

/// Shubha hora windows: 12 day segments (sunrise->sunset in twelfths)
/// then 12 night segments (sunset->next sunrise), with ruling planet
/// names from the const tables. Ports `drik.shubha_hora`.
pub fn shubha_hora_windows(
    sunrise_jd_ut: f64,
    sunset_jd_ut: f64,
    next_sunrise_jd_ut: f64,
    vaara: u32,
) -> Vec<HoraWindow> {
    let day = sunset_jd_ut - sunrise_jd_ut;
    let night = next_sunrise_jd_ut - sunset_jd_ut;
    let v = (vaara % 7) as usize;
    let mut out = Vec::with_capacity(24);
    for (i, row) in SHUBHA_HORA_DAY_TABLE.iter().enumerate() {
        let p = row[v];
        let (s, e) = segment_window(sunrise_jd_ut, day, i, 12);
        out.push(HoraWindow {
            planet_index: p,
            planet_name: HORA_PLANET_NAMES[p as usize],
            start_jd_ut: s,
            end_jd_ut: e,
        });
    }
    for (i, row) in SHUBHA_HORA_NIGHT_TABLE.iter().enumerate() {
        let p = row[v];
        let (s, e) = segment_window(sunset_jd_ut, night, i, 12);
        out.push(HoraWindow {
            planet_index: p,
            planet_name: HORA_PLANET_NAMES[p as usize],
            start_jd_ut: s,
            end_jd_ut: e,
        });
    }
    out
}

#[allow(clippy::too_many_arguments)] // flat JD/place/mode mirror per crate style
fn panchanga_extended_inner<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    mode: AyanamsaMode,
    rise_mode: RiseSetMode,
    elevation_m: f64,
) -> Result<PanchangaExtended, String> {
    let basics = panchanga_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        mode,
        rise_mode,
        elevation_m,
    )?;
    // Partial-report semantics (module docs): sunrise/sunset presence
    // gates the sun-dependent limbs; each failure is recorded in its
    // own *_error field instead of failing the whole report.
    let sunrise_jd = basics.sunrise_jd_ut;
    let sunset_jd = basics.sunset_jd_ut;
    let vaara = basics.vaara;
    let day_ok = sunrise_jd.is_finite() && sunset_jd.is_finite();
    let next_sunrise = if day_ok {
        find_sun_event(
            eph,
            jd_ut + 1.0,
            lat_deg,
            lon_geo_deg,
            tz_hours,
            true,
            rise_mode.sun_altitude_deg(),
            mode,
            elevation_m,
            rise_mode,
        )
        .ok()
    } else {
        None
    };
    let windows_ok = day_ok && next_sunrise.is_some();

    let (moonrise, moonrise_error) = match find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        true,
        MOONRISE_ALTITUDE_DEG,
        mode,
        elevation_m,
        rise_mode,
    ) {
        Ok(jd) => (jd, None),
        Err(e) => (f64::NAN, Some(e)),
    };
    let (moonset, moonset_error) = match find_moon_event(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        false,
        MOONRISE_ALTITUDE_DEG,
        mode,
        elevation_m,
        rise_mode,
    ) {
        Ok(jd) => (jd, None),
        Err(e) => (f64::NAN, Some(e)),
    };

    let (lunar_month, lunar_month_error) = if sunrise_jd.is_finite() {
        // Reuse the already-computed sunrise (same rise/set mode as
        // basics) as the lunar-month phase anchor.
        match lunar_month_from_anchor_inner(
            eph,
            sunrise_jd,
            lat_deg,
            lon_geo_deg,
            tz_hours,
            mode,
            elevation_m,
            rise_mode,
        ) {
            Ok(lm) => (lm, None),
            Err(e) => (
                LunarMonth {
                    index: 0,
                    adhika_maasa: false,
                    nija_maasa: false,
                },
                Some(e),
            ),
        }
    } else {
        (
            LunarMonth {
                index: 0,
                adhika_maasa: false,
                nija_maasa: false,
            },
            Some(
                "lunar month unavailable: no sunrise on the local calendar date \
                 (polar day/night)"
                    .to_string(),
            ),
        )
    };

    let samvatsara_index = samvatsara_index_at(eph, jd_ut, tz_hours)?;

    // Gauri + North Choghadiya (service.panchanga_at limbs; per-limb
    // errors mirror its gauri_choghadiya_error / choghadiya_error
    // keys). Amrit kaalam derives from the Gauri segments.
    let (gauri_choghadiya, gauri_choghadiya_error) = if windows_ok {
        (
            gauri_choghadiya_windows(sunrise_jd, sunset_jd, next_sunrise.unwrap(), vaara),
            None,
        )
    } else {
        (
            Vec::new(),
            Some(
                "gauri choghadiya unavailable: no sunrise/sunset/next sunrise on the \
                 local dates (polar day/night)"
                    .to_string(),
            ),
        )
    };
    let amrit_kaalam: Vec<(f64, f64)> = gauri_choghadiya
        .iter()
        .filter(|s| s.type_index == 3)
        .map(|s| (s.start_jd_ut, s.end_jd_ut))
        .collect();
    let (north_choghadiya, north_choghadiya_current, choghadiya_error) = if windows_ok {
        let north = north_choghadiya_windows(sunrise_jd, sunset_jd, next_sunrise.unwrap(), vaara);
        // Previous sunset + previous vaara are only consulted by the
        // before-sunrise branch of the current-segment computation
        // (service: sunset(jd - 1), vaara(jd - 1)).
        let (current, error) = if jd_ut < sunrise_jd {
            match find_sun_event(
                eph,
                jd_ut - 1.0,
                lat_deg,
                lon_geo_deg,
                tz_hours,
                false,
                rise_mode.sun_altitude_deg(),
                mode,
                elevation_m,
                rise_mode,
            ) {
                Ok(prev_sunset) => {
                    let prev_vaara = match find_sun_event(
                        eph,
                        jd_ut - 1.0,
                        lat_deg,
                        lon_geo_deg,
                        tz_hours,
                        true,
                        rise_mode.sun_altitude_deg(),
                        mode,
                        elevation_m,
                        rise_mode,
                    ) {
                        Ok(sr_prev) => vedic_weekday(jd_ut - 1.0, tz_hours, sr_prev),
                        Err(_) => civil_weekday(jd_ut - 1.0 + tz_hours / 24.0),
                    };
                    (
                        Some(north_choghadiya_current_at(
                            jd_ut,
                            sunrise_jd,
                            sunset_jd,
                            next_sunrise.unwrap(),
                            prev_sunset,
                            vaara,
                            prev_vaara,
                        )),
                        None,
                    )
                }
                Err(_) => (
                    None,
                    Some(
                        "north choghadiya current unavailable: no previous sunset \
                         (polar day/night)"
                            .to_string(),
                    ),
                ),
            }
        } else {
            (
                Some(north_choghadiya_current_at(
                    jd_ut,
                    sunrise_jd,
                    sunset_jd,
                    next_sunrise.unwrap(),
                    sunrise_jd,
                    vaara,
                    vaara,
                )),
                None,
            )
        };
        (north, current, error)
    } else {
        (
            NorthChoghadiya {
                day: Vec::new(),
                night: Vec::new(),
            },
            None,
            Some(
                "north choghadiya unavailable: no sunrise/sunset/next sunrise on the \
                 local dates (polar day/night)"
                    .to_string(),
            ),
        )
    };

    let nan_pair = (f64::NAN, f64::NAN);
    Ok(PanchangaExtended {
        basics,
        moonrise_jd_ut: moonrise,
        moonset_jd_ut: moonset,
        moonrise_error,
        moonset_error,
        lunar_month,
        lunar_month_error,
        samvatsara: samvatsara_index.to_string(),
        samvatsara_index,
        kaala_windows: if day_ok {
            kaala_windows(sunrise_jd, sunset_jd, vaara)
        } else {
            KaalaWindows {
                rahu_kaalam: nan_pair,
                yamagandam: nan_pair,
                gulikai: nan_pair,
            }
        },
        durmuhurtam: if windows_ok {
            durmuhurtam_windows(sunrise_jd, sunset_jd, next_sunrise.unwrap(), vaara)
        } else {
            Vec::new()
        },
        shubha_hora: if windows_ok {
            shubha_hora_windows(sunrise_jd, sunset_jd, next_sunrise.unwrap(), vaara)
        } else {
            Vec::new()
        },
        abhijit_muhurta: if day_ok {
            abhijit_muhurta_window(sunrise_jd, sunset_jd)
        } else {
            nan_pair
        },
        amrit_kaalam,
        gauri_choghadiya,
        gauri_choghadiya_error,
        north_choghadiya,
        north_choghadiya_current,
        choghadiya_error,
    })
}

/// Extended panchanga at `jd_ut`: [`panchanga_at`] plus moonrise/
/// moonset, lunar month, samvatsara, kaala windows, durmuhurtam,
/// shubha hora, abhijit and amrit kaalam (see [`PanchangaExtended`] and
/// the module docs). Mirrors the combined limbs of
/// `service.panchanga_at` / `service.muhurta_at`.
pub fn panchanga_extended_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
) -> Result<PanchangaExtended, String> {
    panchanga_extended_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        RiseSetMode::Hindu,
        0.0,
    )
}

/// Like [`panchanga_extended_at`] with a selectable solar rise/set
/// convention. The chosen sunrise/sunset drives every sun-derived limb,
/// including the sunrise phase anchor for the lunar month (which uses
/// the same rise/set mode for its nija-maasa previous-month lookup),
/// shubha hora and both Choghadiya tables; moonrise/moonset use the same
/// mode where the backend supports it (otherwise the generic altitude
/// solver applies its documented crossing altitude).
pub fn panchanga_extended_at_with_mode<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rise_mode: RiseSetMode,
) -> Result<PanchangaExtended, String> {
    panchanga_extended_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        rise_mode,
        0.0,
    )
}

/// Like [`panchanga_extended_at`] but adding a caller-supplied constant
/// `ayanamsa_deg` instead of the Lahiri ayanamsa when converting Sun/
/// Moon longitudes to tropical for sunrise/sunset/moonrise/moonset
/// (0.0 = ephemeris already returns tropical longitudes). The samvatsara
/// limb always uses the ephemeris longitudes as returned (sidereal per
/// the trait contract), as in the oracle.
pub fn panchanga_extended_at_with_ayanamsa<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    ayanamsa_deg: f64,
) -> Result<PanchangaExtended, String> {
    panchanga_extended_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Constant(ayanamsa_deg),
        RiseSetMode::Hindu,
        0.0,
    )
}

/// Like [`panchanga_extended_at`] but for an observer at `elevation_m`
/// metres (crossing altitudes lowered by [`horizon_dip_deg`]; see
/// [`sunrise_jd_ut_at_elevation`] for the oracle-elevation invariance
/// note). Errors on non-finite/negative elevation; polar
/// partial-report semantics identical to [`panchanga_extended_at`].
pub fn panchanga_extended_at_with_elevation<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    elevation_m: f64,
) -> Result<PanchangaExtended, String> {
    panchanga_extended_inner(
        eph,
        jd_ut,
        lat_deg,
        lon_geo_deg,
        tz_hours,
        AyanamsaMode::Backend,
        RiseSetMode::Hindu,
        elevation_m,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stub ephemeris returning fixed Sun/Moon longitudes.
    struct FixedEphemeris {
        sun: f64,
        moon: f64,
    }

    impl Ephemeris for FixedEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                SUN_ID => Ok(self.sun),
                MOON_ID => Ok(self.moon),
                other => Err(format!("unexpected planet id {other}")),
            }
        }
    }

    struct FailingEphemeris;

    impl Ephemeris for FailingEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, _planet: u8) -> Result<f64, String> {
            Err("stub failure".to_string())
        }
    }

    fn assert_close(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() < tol,
            "expected {expected} +/- {tol}, got {actual}"
        );
    }

    /// Local time-of-day in hours (0..24) of a UT JD at a tz offset.
    fn local_hour(jd_ut: f64, tz_hours: f64) -> f64 {
        ((jd_ut + tz_hours / 24.0 + 0.5).rem_euclid(1.0)) * 24.0
    }

    #[test]
    fn delhi_longitudes_give_oracle_panchanga_limbs() {
        // parity/panchanga_vectors.json "Delhi-1990"; karana_raw[0] = 9.
        let (sun, moon) = (256.889783, 306.782481);
        assert_eq!(tithi_index(sun, moon), 5);
        assert_eq!(tithi_name(tithi_index(sun, moon)), "Panchami");
        assert_eq!(tithi_paksha(tithi_index(sun, moon)), "Shukla");
        assert_eq!(yoga_index(sun, moon), 16);
        assert_eq!(yoga_name(yoga_index(sun, moon)), "Siddhi");
        assert_eq!(karana_index(sun, moon), 9);
        assert_eq!(nakshatra_of(moon), (23, 1));
    }

    #[test]
    #[allow(clippy::type_complexity)] // compact oracle-vector table
    fn pure_indices_match_all_parity_vector_samples() {
        // (label, sun_lon, moon_lon, tithi, yoga, karana, nak0, pada) from
        // parity/panchanga_vectors.json: tithi_raw[0], yoga_raw[0],
        // karana_raw[0], nakshatra_raw[0]-1, nakshatra_raw[1].
        let samples: [(&str, f64, f64, u32, u32, u32, usize, u8); 8] = [
            ("Delhi-1990", 256.889783, 306.782481, 5, 16, 9, 23, 1),
            ("Mumbai-2000", 316.627291, 254.876156, 25, 16, 50, 19, 1),
            ("NewYork-2010", 172.848633, 206.865613, 3, 2, 6, 15, 3),
            ("London-1985", 336.928751, 334.192714, 30, 24, 60, 25, 1),
            ("Sydney-2025", 255.662760, 32.387909, 12, 22, 23, 2, 2),
            ("Jaipur-1967", 111.866293, 143.719529, 3, 20, 6, 10, 4),
            ("Reykjavik-2018", 0.039768, 335.959523, 28, 26, 56, 25, 1),
            ("Tokyo-1980", 209.175146, 290.687576, 7, 11, 14, 21, 4),
        ];
        for (label, sun, moon, tithi, yoga, karana, nak0, pada) in samples {
            assert_eq!(tithi_index(sun, moon), tithi, "{label} tithi");
            assert_eq!(yoga_index(sun, moon), yoga, "{label} yoga");
            assert_eq!(karana_index(sun, moon), karana, "{label} karana");
            assert_eq!(nakshatra_of(moon), (nak0, pada), "{label} nakshatra");
        }
    }

    #[test]
    fn tithi_edge_cases() {
        assert_eq!(tithi_index(100.0, 100.0), 1); // elongation 0
        assert_eq!(tithi_index(0.0, 359.9), 30); // elongation 359.9
        assert_eq!(tithi_index(0.0, 180.0), 16); // elongation 180
        assert_eq!(tithi_index(350.0, 10.0), 2); // wraps through 360: elong 20
        assert_eq!(tithi_index(0.0, 11.999999), 1);
        assert_eq!(tithi_index(0.0, 12.0), 2);
        // Karana edges: two per tithi.
        assert_eq!(karana_index(0.0, 0.0), 1);
        assert_eq!(karana_index(0.0, 5.999999), 1);
        assert_eq!(karana_index(0.0, 6.0), 2);
        assert_eq!(karana_index(0.0, 359.9), 60);
        // Yoga edges.
        assert_eq!(yoga_index(0.0, 0.0), 1);
        assert_eq!(yoga_index(180.0, 180.0), 1); // sum wraps to 0
    }

    #[test]
    fn name_tables_and_lookup() {
        assert_eq!(TITHI_NAMES.len(), 30);
        assert_eq!(TITHI_NAMES_WITHIN_PAKSHA.len(), 15);
        assert_eq!(TITHI_NAMES[0], "Pratipada");
        assert_eq!(TITHI_NAMES[14], "Purnima");
        assert_eq!(TITHI_NAMES[29], "Amavasya");
        assert_eq!(tithi_name(5), "Panchami");
        assert_eq!(tithi_name(15), "Purnima");
        assert_eq!(tithi_name(16), "Pratipada");
        assert_eq!(tithi_name(30), "Amavasya");
        assert_eq!(tithi_paksha(1), "Shukla");
        assert_eq!(tithi_paksha(15), "Shukla");
        assert_eq!(tithi_paksha(16), "Krishna");
        assert_eq!(tithi_paksha(30), "Krishna");

        assert_eq!(YOGA_NAMES.len(), 27);
        assert_eq!(yoga_name(1), "Vishkumbha");
        assert_eq!(yoga_name(16), "Siddhi");
        assert_eq!(yoga_name(27), "Vaidhriti");

        assert_eq!(KARANA_NAMES.len(), 60);
        assert_eq!(karana_name(1), "Kimstugna");
        assert_eq!(karana_name(2), "Bava");
        assert_eq!(karana_name(8), "Vishti (Bhadra)");
        assert_eq!(karana_name(9), "Bava");
        assert_eq!(karana_name(58), "Sakuna");
        assert_eq!(karana_name(59), "Chatushpada");
        assert_eq!(karana_name(60), "Naga");
    }

    #[test]
    fn gmst_known_answer() {
        assert_close(gmst_deg(2451545.0), 280.46061837, 0.001);
        assert_close(gmst_deg(2451545.0), 280.46061837, 1e-8);
        // One sidereal day later GMST repeats.
        assert_close(
            gmst_deg(2451545.0 + 360.0 / 360.98564736629),
            280.46061837,
            0.01,
        );
    }

    #[test]
    fn ra_dec_known_answers() {
        assert_eq!(sun_ra_dec_deg(0.0), (0.0, 0.0));
        let (ra, dec) = sun_ra_dec_deg(90.0);
        assert_close(ra, 90.0, 1e-9);
        assert_close(dec, OBLIQUITY_DEG, 1e-9);
        let (ra, dec) = sun_ra_dec_deg(180.0);
        assert_close(ra, 180.0, 1e-9);
        assert_close(dec, 0.0, 1e-9);
        let (ra, dec) = sun_ra_dec_deg(270.0);
        assert_close(ra, 270.0, 1e-9);
        assert_close(dec, -OBLIQUITY_DEG, 1e-9);
        assert_close(sun_declination_deg(90.0), OBLIQUITY_DEG, 1e-12);
    }

    #[test]
    fn altitude_helper_known_cases() {
        // Sun at tropical longitude 0 (RA 0, dec 0) overhead at the equator
        // when GMST + lon_geo == 360 exactly at J2000 noon UT.
        let lon_geo = 360.0 - gmst_deg(2451545.0);
        assert_close(sun_altitude_deg(2451545.0, 0.0, lon_geo, 0.0), 90.0, 1e-6);
        // At the north pole altitude equals declination at all times.
        assert_close(
            sun_altitude_deg(2451545.0, 90.0, 0.0, 90.0),
            OBLIQUITY_DEG,
            1e-9,
        );
        assert_close(
            sun_altitude_deg(2451545.0, 90.0, 123.0, 270.0),
            -OBLIQUITY_DEG,
            1e-9,
        );
    }

    #[test]
    fn bisection_recovers_synthetic_crossing() {
        // Rising crossing of (jd - 0.37) * 100 through 0 at jd = 0.37.
        let alt = |jd: f64| Ok((jd - 0.37) * 100.0);
        let rising = find_crossing_in_window(&alt, 0.0, 1.0, true, 0.0)
            .unwrap()
            .unwrap();
        // Solver tolerance is <0.5 s = 5.8e-6 d.
        assert_close(rising, 0.37, 1e-5);
    }

    #[test]
    fn bisection_no_crossing_returns_none() {
        let alt = |jd: f64| Ok((jd - 0.37) * 100.0);
        assert_eq!(
            find_crossing_in_window(&alt, 0.0, 1.0, false, 0.0).unwrap(),
            None
        );
        let alt_down = |jd: f64| Ok((0.37 - jd) * 100.0);
        let setting = find_crossing_in_window(&alt_down, 0.0, 1.0, false, 0.0)
            .unwrap()
            .unwrap();
        assert_close(setting, 0.37, 1e-5);
    }

    #[test]
    fn sunrise_synthetic_tropical_stub_known_answer() {
        // Fictional equinox Sun fixed at tropical longitude 0 (RA 0, dec 0),
        // observer at lat 0, lon 0, tz 0, ayanamsa offset 0. Sunrise is
        // H = -90 deg, i.e. GMST = 270; sunset is GMST = 90. From the
        // J2000 GMST known answer 280.46061837 at JD 2451545.0 and the
        // standard rate 360.98564736629 deg/day:
        //   sunrise JD = 2451545 - 10.46061837/360.98564736629
        //   sunset  JD = 2451545 + 169.53938163/360.98564736629
        let eph = FixedEphemeris {
            sun: 0.0,
            moon: 0.0,
        };
        let jd_ref = 2451545.0; // 2000-01-01 12:00 UT, a Saturday
        let rise = sunrise_jd_ut_with_ayanamsa(&eph, jd_ref, 0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        let set = sunset_jd_ut_with_ayanamsa(&eph, jd_ref, 0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        assert_close(rise, 2451544.9710220657, 5.0 / 86400.0);
        assert_close(set, 2451545.469656849, 5.0 / 86400.0);
        // Altitude at the returned instants is the target altitude
        // (within the <0.5 s bisection tolerance at ~15 deg/h: <0.002 deg).
        assert_close(sun_altitude_deg(rise, 0.0, 0.0, 0.0), 0.0, 2e-3);
        assert_close(sun_altitude_deg(set, 0.0, 0.0, 0.0), 0.0, 2e-3);

        // Full panchanga through the constant-ayanamsa variant: at jd_ref
        // (after fictional sunrise, Saturday) vaara is Saturday (6);
        // before sunrise on the same civil date it is Friday (5).
        let p = panchanga_at_with_ayanamsa(&eph, jd_ref, 0.0, 0.0, 0.0, 0.0).unwrap();
        assert_close(p.sunrise_jd_ut, 2451544.9710220657, 5.0 / 86400.0);
        assert_close(p.sunset_jd_ut, 2451545.469656849, 5.0 / 86400.0);
        assert_eq!(p.vaara, 6);
        let p_early = panchanga_at_with_ayanamsa(&eph, 2451544.8, 0.0, 0.0, 0.0, 0.0).unwrap();
        assert_eq!(p_early.vaara, 5);
    }

    #[test]
    fn panchanga_at_delhi_stub() {
        // Stub returns the vector's sidereal longitudes for every instant;
        // limb indices must match the vector, sunrise/sunset must be
        // plausible local times (constant-longitude stub, so no tight
        // comparison to sunrise_raw: the true sun moves ~0.22 deg of RA
        // between sunrise and the 12:34 birth instant, ~1 minute).
        let eph = FixedEphemeris {
            sun: 256.889783,
            moon: 306.782481,
        };
        let jd_ut = 2447892.794444; // vector jd_ut, 1990-01-01 12:34 IST
        let p = panchanga_at(&eph, jd_ut, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(p.tithi_index, 5);
        assert_eq!(p.tithi_name, "Panchami");
        assert_eq!(p.paksha, "Shukla");
        assert_eq!(p.yoga_index, 16);
        assert_eq!(p.yoga_name, "Siddhi");
        assert_eq!(p.karana_index, 9);
        assert_eq!(p.karana_name(), "Bava");
        assert_eq!(p.nakshatra_index, 24); // 1-based, oracle convention
        assert_eq!(p.nakshatra_index_0based(), 23);
        assert_eq!(p.nakshatra_pada, 1);
        assert_eq!(p.vaara, 1); // Monday, after sunrise
        let rise_h = local_hour(p.sunrise_jd_ut, 5.5);
        let set_h = local_hour(p.sunset_jd_ut, 5.5);
        assert!(
            (6.0..8.5).contains(&rise_h),
            "sunrise local hour {rise_h} outside 06:00-08:30"
        );
        assert!(
            (16.5..18.5).contains(&set_h),
            "sunset local hour {set_h} outside 16:30-18:30"
        );
        assert!(p.sunrise_jd_ut < p.sunset_jd_ut);

        let (sun, moon) = sun_moon_longitudes(&eph, jd_ut).unwrap();
        assert_eq!((sun, moon), (256.889783, 306.782481));
    }

    #[test]
    fn civil_and_vedic_weekday_known_dates() {
        // JD 2451545.0 is 2000-01-01 12:00 (local, tz 0): Saturday.
        assert_eq!(civil_weekday(2451545.0), 6);
        // 1990-01-01 was a Monday; vector jd_local for Delhi:
        assert_eq!(civil_weekday(2447893.023611), 1);
        // Vedic: before that date's sunrise -> previous weekday.
        assert_eq!(vedic_weekday(2451544.8, 0.0, 2451544.9710220657), 5);
        assert_eq!(vedic_weekday(2451545.0, 0.0, 2451544.9710220657), 6);
        // Exactly at sunrise -> new weekday (drik uses strict <).
        assert_eq!(
            vedic_weekday(2451544.9710220657, 0.0, 2451544.9710220657),
            6
        );
    }

    #[test]
    fn ephemeris_errors_propagate() {
        assert!(sun_moon_longitudes(&FailingEphemeris, 2451545.0).is_err());
        assert!(panchanga_at(&FailingEphemeris, 2451545.0, 0.0, 0.0, 0.0).is_err());
        assert!(sunrise_jd_ut(&FailingEphemeris, 2451545.0, 0.0, 0.0, 0.0).is_err());
    }

    #[test]
    #[allow(clippy::type_complexity)] // compact oracle-vector table
    fn sunrise_sunset_match_vectors_with_linear_sun_stub() {
        // End-to-end parity check against parity/panchanga_vectors.json.
        // The stub Sun moves at the mean rate 0.98564736 deg/day from the
        // vector's sidereal longitude at the birth instant (true motion
        // deviates from linear by at most ~0.02 deg over these <1 day
        // extrapolations, i.e. a few seconds); the Moon is irrelevant here.
        // Expected events are sunrise_raw[2]/sunset_raw[2] (local JDs in the
        // oracle) converted to UT by -tz/24. Tolerance 30 s is far above
        // the stub approximation error (all 16 events agree to <=4 s) and
        // far below the ~95 minute error a missing ayanamsa or a wrong
        // altitude criterion would cause.
        struct LinearSunEphemeris {
            jd0: f64,
            sun0: f64,
        }
        impl Ephemeris for LinearSunEphemeris {
            fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
                match planet {
                    SUN_ID => Ok(self.sun0 + 0.98564736 * (jd_ut - self.jd0)),
                    MOON_ID => Ok(0.0),
                    other => Err(format!("unexpected planet id {other}")),
                }
            }
        }

        // (label, jd_ut_birth, sun_sid_birth, lat, lon, tz, sunrise_jd_local, sunset_jd_local)
        let samples: [(&str, f64, f64, f64, f64, f64, f64, f64); 8] = [
            (
                "Delhi-1990",
                2447892.794444,
                256.889783,
                28.6139,
                77.209,
                5.5,
                2447892.804271,
                2447893.229954,
            ),
            (
                "Mumbai-2000",
                2451604.270139,
                316.627291,
                19.076,
                72.8777,
                5.5,
                2451603.79309,
                2451604.277917,
            ),
            (
                "NewYork-2010",
                2455479.770833,
                172.848633,
                40.7128,
                -74.006,
                -4.0,
                2455479.796007,
                2455480.263287,
            ),
            (
                "London-1985",
                2446145.75,
                336.928751,
                51.5074,
                -0.1278,
                0.0,
                2446145.754618,
                2446146.256806,
            ),
            (
                "Sydney-2025",
                2461040.822917,
                255.66276,
                -33.8688,
                151.2093,
                11.0,
                2461040.743993,
                2461041.336551,
            ),
            (
                "Jaipur-1967",
                2439711.006944,
                111.866293,
                26.3,
                73.0667,
                5.5,
                2439710.756944,
                2439711.303125,
            ),
            (
                "Reykjavik-2018",
                2458222.647917,
                0.039768,
                64.15,
                -21.94,
                0.0,
                2458222.755671,
                2458223.367963,
            ),
            (
                "Tokyo-1980",
                2444558.472222,
                209.175146,
                35.6762,
                139.6503,
                9.0,
                2444558.76485,
                2444559.187708,
            ),
        ];
        for (label, jd0, sun0, lat, lon, tz, rise_local, set_local) in samples {
            let eph = LinearSunEphemeris { jd0, sun0 };
            let rise = sunrise_jd_ut(&eph, jd0, lat, lon, tz).unwrap();
            let set = sunset_jd_ut(&eph, jd0, lat, lon, tz).unwrap();
            let rise_expected_ut = rise_local - tz / 24.0;
            let set_expected_ut = set_local - tz / 24.0;
            let rise_err_s = (rise - rise_expected_ut).abs() * 86400.0;
            let set_err_s = (set - set_expected_ut).abs() * 86400.0;
            assert!(
                rise_err_s < 30.0,
                "{label} sunrise off by {rise_err_s:.1} s"
            );
            assert!(set_err_s < 30.0, "{label} sunset off by {set_err_s:.1} s");
        }
    }

    #[test]
    fn lahiri_ayanamsa_sanity() {
        // 23.8517 deg at J2000 by construction; ~23.71 in 1990 and
        // ~24.21 in 2025 (matches the ayanamsa implied by the vectors).
        assert_close(lahiri_ayanamsa_deg(2451545.0), 23.851686, 1e-5);
        assert_close(lahiri_ayanamsa_deg(2447892.794444), 23.713, 0.005);
        assert_close(lahiri_ayanamsa_deg(2461040.822917), 24.213, 0.005);
    }

    /// Smallest absolute angular difference in `0..=180`.
    fn angular_diff(a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    }

    #[test]
    fn ascendant_equator_orientation() {
        // At JD 2451545.0 GMST is exactly 280.46061837, so the longitude
        // 79.53938163 puts local sidereal time at 0. At the equator the
        // rising ecliptic point is a quarter-turn east of the meridian:
        // LST 0 -> asc 90, 90 -> 180, 180 -> 270, 270 -> 0 (tropical,
        // ayanamsa 0). This pins the atan2 orientation: the rotated
        // variant atan2(sin*LST*cos(eps) - tan(lat)*sin(eps), cos(LST))
        // would give LST 0 -> 0 and fails the oracle cases below.
        let jd = 2451545.0;
        let lon_for_lst0 = 79.53938163;
        for (lst, expected) in [(0.0, 90.0), (90.0, 180.0), (180.0, 270.0), (270.0, 0.0)] {
            let got = ascendant_deg(jd, 0.0, lon_for_lst0 + lst, 0.0);
            let d = angular_diff(got, expected);
            assert!(
                d < 1e-6,
                "LST {lst}: asc {got}, expected {expected} (diff {d})"
            );
        }
        // The ayanamsa is subtracted and the result wraps into 0..360.
        assert_close(ascendant_deg(jd, 0.0, lon_for_lst0, 10.0), 80.0, 1e-6);
        assert_close(ascendant_deg(jd, 0.0, lon_for_lst0, 100.0), 350.0, 1e-6);
    }

    #[test]
    fn ascendant_matches_oracle_drik() {
        // Oracle `drik.ascendant(jd_local, place)` with Lahiri sidereal
        // mode (setup_profile equivalent), run read-only under
        // `py -3.11`: it returns [sign, degree_in_sign, nak, pada], so
        // longitude = sign*30 + degree_in_sign. Expected values:
        //   Delhi  jd_ut 2447892.794444 (1990-01-01 12:34 +5:30):
        //     [11, 25.888336242316655, 27, 3] -> 355.88833624231665
        //   Sydney jd_ut 2461040.822917 (2025-12-31 18:45 +11):
        //     [1, 27.292350534679386, 5, 2] -> 57.292350534679386
        //   Equator lat 0 lon 0 at J2000 JD 2451545.0:
        //     [11, 17.52067711857586, 27, 1] -> 347.52067711857586
        // Measured signed diffs (Rust - oracle) are +0.0027, +0.0064 and
        // +0.0055 deg respectively; the 0.1 deg assert is the required
        // bound (goal 0.05 deg is met with an order of magnitude spare).
        let cases: [(&str, f64, f64, f64, f64); 3] = [
            ("Delhi", 2447892.794444, 28.6139, 77.209, 355.88833624231665),
            (
                "Sydney",
                2461040.822917,
                -33.8688,
                151.2093,
                57.292350534679386,
            ),
            ("EquatorJ2000", 2451545.0, 0.0, 0.0, 347.52067711857586),
        ];
        for (label, jd_ut, lat, lon, expected) in cases {
            let got = ascendant_deg_sidereal_lahiri(jd_ut, lat, lon);
            let d = angular_diff(got, expected);
            eprintln!("ascendant {label}: rust={got:.6} oracle={expected:.6} diff={d:.6} deg");
            assert!(d < 0.1, "{label} asc {got} vs oracle {expected}: diff {d}");
            // The Lahiri convenience equals the explicit-ayanamsa form.
            assert_eq!(
                got,
                ascendant_deg(jd_ut, lat, lon, lahiri_ayanamsa_deg(jd_ut))
            );
            assert!(
                (0.0..360.0).contains(&got),
                "{label} asc {got} out of range"
            );
        }
        // Delhi lagna: Pisces (sign 11) at ~25.89 deg.
        let (sign, deg) = lagna_sign_degree(ascendant_deg_sidereal_lahiri(
            2447892.794444,
            28.6139,
            77.209,
        ));
        assert_eq!(sign, 11);
        assert_close(deg, 25.888336242316655, 0.1);
    }

    #[test]
    fn ascendant_apparent_matches_oracle_drik() {
        // Oracle drik.ascendant (Lahiri profile, py3.11 probe with
        // setup_profile set explicitly). Delhi at BOTH JD precisions
        // (full 2447892.7944444446 -> 355.888558122; truncated
        // 2447892.794444 -> 355.888336242), Sydney, Equator J2000.
        // Goal <= 0.002 deg; the mean-GMST version measured
        // +0.0027/+0.0064/+0.0055 on these cases.
        let cases: [(&str, f64, f64, f64, f64); 4] = [
            (
                "DelhiFull",
                2447892.7944444446,
                28.6139,
                77.209,
                355.888558122,
            ),
            ("DelhiTrunc", 2447892.794444, 28.6139, 77.209, 355.888336242),
            ("Sydney", 2461040.822917, -33.8688, 151.2093, 57.292350535),
            ("EquatorJ2000", 2451545.0, 0.0, 0.0, 347.520677119),
        ];
        for (label, jd_ut, lat, lon, expected) in cases {
            let got = ascendant_deg_sidereal_lahiri_apparent(jd_ut, lat, lon);
            let d = angular_diff(got, expected);
            eprintln!(
                "ascendant-apparent {label}: rust={got:.6} oracle={expected:.6} diff={d:.6} deg"
            );
            assert!(
                d <= 0.002,
                "{label} asc {got} vs oracle {expected}: diff {d}"
            );
        }
        // Equator orientation preserved under apparent sidereal time:
        // choosing lon so GAST = 0 gives tropical ascendant 90.
        let jd = 2451545.0;
        let lon_for_gast0 = (360.0 - gast_deg(jd)) % 360.0;
        let got = ascendant_deg_apparent(jd, 0.0, lon_for_gast0, 0.0);
        assert!(angular_diff(got, 90.0) < 1e-9, "GAST 0 equator asc {got}");
        // Ayanamsa-apparent residual bound at probe epochs (exact
        // swe.get_ayanamsa_ut Lahiri values from the probe; documented
        // bound 0.0053 deg over 1900-2050). Sample JDs were
        // gregorian_to_jd(Date(y,1,1)) + 0.25.
        for (jd, exact) in [
            (2415020.75, 22.460540), // 1900 sample
            (2447892.75, 23.717416), // 1990 sample
            (2460676.75, 24.206353), // 2025 sample
        ] {
            let got = lahiri_ayanamsa_apparent_deg(jd);
            let d = (got - exact).abs();
            eprintln!("ayanamsa-apparent jd={jd}: got={got:.6} exact={exact} diff={d:.6}");
            assert!(d <= 0.006, "ayanamsa at {jd}: diff {d} > 0.006 bound");
        }
    }

    #[test]
    fn lagna_sign_degree_splits_and_wraps() {
        assert_eq!(lagna_sign_degree(0.0), (0, 0.0));
        assert_eq!(lagna_sign_degree(30.0), (1, 0.0));
        assert_eq!(lagna_sign_degree(360.0), (0, 0.0));
        assert_eq!(lagna_sign_degree(405.0), (1, 15.0));
        assert_eq!(lagna_sign_degree(-10.0), (11, 20.0));
        let (sign, deg) = lagna_sign_degree(355.88833624231665);
        assert_eq!(sign, 11); // Pisces
        assert_close(deg, 25.888336242316655, 1e-9);
        let (sign, deg) = lagna_sign_degree(57.292350534679386);
        assert_eq!(sign, 1); // Taurus
        assert_close(deg, 27.292350534679386, 1e-9);
    }

    /// Linear-motion stub anchored at the Delhi-1990 vector instant:
    /// Sun at the mean rate, Moon at its mean rate (360/27.321661).
    /// Lunation 29.5307 d; elongation rate 12.1907°/d.
    struct LinearEphemeris {
        jd0: f64,
        sun0: f64,
        moon0: f64,
    }
    impl Ephemeris for LinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                SUN_ID => Ok(self.sun0 + 0.98564736 * (jd_ut - self.jd0)),
                MOON_ID => Ok(self.moon0 + 13.176358 * (jd_ut - self.jd0)),
                other => Err(format!("unexpected planet id {other}")),
            }
        }
    }
    const DELHI_JD0: f64 = 2447892.794444;
    fn delhi_linear() -> LinearEphemeris {
        LinearEphemeris {
            jd0: DELHI_JD0,
            sun0: 256.889783,
            moon0: 306.782481,
        }
    }

    /// Real Swiss Ephemeris for regression tests: prefers the workspace
    /// `ephe` directory (same .se1 files as the parity oracle) and falls
    /// back to `SwissEphemeris::new` (Moshier) if run outside the repo.
    fn swiss_test_ephemeris() -> jyotish_ephem::SwissEphemeris {
        let ephe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ephe");
        if ephe.is_dir() {
            jyotish_ephem::SwissEphemeris::with_ephe_path(
                jyotish_ephem::AyanamsaMode::Lahiri,
                ephe,
            )
        } else {
            jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri)
        }
    }

    /// Linear ephemeris with a new moon at `jd_new_moon` and a stub
    /// rise/set backend that returns deliberately different Hindu
    /// (06:00 local) and Apparent (18:00 local) sunrises. Used to pin
    /// rise-mode propagation through the lunar-month path.
    struct ModeSunriseEphemeris {
        jd_new_moon: f64,
        sun0: f64,
        sun_rate: f64,
        rel_rate: f64,
    }

    impl Ephemeris for ModeSunriseEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            let dt = jd_ut - self.jd_new_moon;
            let sun = (self.sun0 + self.sun_rate * dt).rem_euclid(360.0);
            match planet {
                SUN_ID => Ok(sun),
                MOON_ID => Ok((sun + self.rel_rate * dt).rem_euclid(360.0)),
                other => Err(format!("unexpected planet id {other}")),
            }
        }

        fn rise_set_hindu(
            &self,
            jd_ut_seed: f64,
            _body: u8,
            _rising: bool,
            _lat_deg: f64,
            _lon_deg: f64,
            _elevation_m: f64,
        ) -> Option<Result<Option<f64>, String>> {
            Some(Ok(Some(jd_ut_seed + 0.25)))
        }

        fn rise_set_apparent(
            &self,
            jd_ut_seed: f64,
            _rising: bool,
            _lat_deg: f64,
            _lon_deg: f64,
            _elevation_m: f64,
        ) -> Option<Result<Option<f64>, String>> {
            Some(Ok(Some(jd_ut_seed + 0.75)))
        }
    }

    /// Local time-of-day in seconds (0..86400).
    fn local_seconds(jd_ut: f64, tz_hours: f64) -> f64 {
        local_hour(jd_ut, tz_hours) * 3600.0
    }
    fn hms(h: f64, m: f64, s: f64) -> f64 {
        h * 3600.0 + m * 60.0 + s
    }
    fn seconds_diff(a: f64, b: f64) -> f64 {
        let d = (a - b).abs();
        d.min(86400.0 - d)
    }

    #[test]
    fn gregorian_ymd_known_dates() {
        assert_eq!(gregorian_ymd_from_jd_local(2447892.5), (1990, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2451545.0), (2000, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2440587.5), (1970, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2461040.5), (2025, 12, 31));
    }

    #[test]
    fn lunar_month_signs_pure_core_including_phalguna_quirk() {
        // Chaitra: Sun in Pisces (raasi 12) at last new moon.
        assert_eq!(lunar_month_from_signs(12, 1), (1, false));
        // Pausha: Sun in Sagittarius (raasi 9).
        assert_eq!(lunar_month_from_signs(9, 10), (10, false));
        // Phalguna quirk: Sun in Aquarius (raasi 11) -> index 0, as the
        // oracle returns (verified: Delhi 1990-03-01 -> index 0).
        assert_eq!(lunar_month_from_signs(11, 12), (0, false));
        // Adhika: same solar raasi at both bounding new moons.
        assert_eq!(lunar_month_from_signs(9, 9), (10, true));
        assert_eq!(
            LunarMonth {
                index: 0,
                adhika_maasa: false,
                nija_maasa: false
            }
            .name(),
            "Phalguna"
        );
        assert_eq!(
            LunarMonth {
                index: 10,
                adhika_maasa: false,
                nija_maasa: false
            }
            .name(),
            "Pausha"
        );
    }

    #[test]
    fn kaala_windows_match_trikalam_offsets() {
        // Day of exactly 10 h starting at JD 1000.0.
        let sr = 1000.0;
        let ss = 1000.0 + 10.0 / 24.0;
        let day = 10.0 / 24.0;
        // Monday (vaara 1): rahu offset 1/8, yama 3/8, gulikai 5/8.
        let kw = kaala_windows(sr, ss, 1);
        assert_close(kw.rahu_kaalam.0, sr + 0.125 * day, 1e-12);
        assert_close(kw.rahu_kaalam.1, sr + 0.25 * day, 1e-12);
        assert_close(kw.yamagandam.0, sr + 0.375 * day, 1e-12);
        assert_close(kw.gulikai.0, sr + 0.625 * day, 1e-12);
        assert_close(kw.gulikai.1, sr + 0.75 * day, 1e-12);
        // Sunday (vaara 0): rahu 7/8, yama 1/2, gulikai 3/4.
        let kw0 = kaala_windows(sr, ss, 0);
        assert_close(kw0.rahu_kaalam.0, sr + 0.875 * day, 1e-12);
        assert_close(kw0.yamagandam.0, sr + 0.5 * day, 1e-12);
        assert_close(kw0.gulikai.0, sr + 0.75 * day, 1e-12);
        // Saturday (vaara 6): gulikai starts at sunrise.
        assert_close(kaala_windows(sr, ss, 6).gulikai.0, sr, 1e-12);
        // Thursday (vaara 4): yamagandam starts at sunrise.
        assert_close(kaala_windows(sr, ss, 4).yamagandam.0, sr, 1e-12);
    }

    #[test]
    fn abhijit_and_durmuhurtam_windows() {
        let sr = 1000.0;
        let ss = sr + 12.0 / 24.0;
        let nsr = ss + 12.0 / 24.0;
        let day = 12.0 / 24.0;
        let ab = abhijit_muhurta_window(sr, ss);
        assert_close(ab.0, sr + 7.0 / 15.0 * day, 1e-12);
        assert_close(ab.1, sr + 8.0 / 15.0 * day, 1e-12);
        // Monday: two windows, offsets 6.4 and 8.8 (1/12-day units),
        // length 0.8/12 day.
        let dm = durmuhurtam_windows(sr, ss, nsr, 1);
        assert_eq!(dm.len(), 2);
        assert_close(dm[0].0, sr + day * 6.4 / 12.0, 1e-12);
        assert_close(dm[0].1, dm[0].0 + day * 0.8 / 12.0, 1e-12);
        assert_close(dm[1].0, sr + day * 8.8 / 12.0, 1e-12);
        // Sunday: single window at offset 10.4.
        let dm0 = durmuhurtam_windows(sr, ss, nsr, 0);
        assert_eq!(dm0.len(), 1);
        assert_close(dm0[0].0, sr + day * 10.4 / 12.0, 1e-12);
        // Tuesday: second window measured from sunset in night units.
        let dm2 = durmuhurtam_windows(sr, ss, nsr, 2);
        assert_eq!(dm2.len(), 2);
        assert_close(dm2[1].0, ss + day * 4.8 / 12.0, 1e-12); // night == day here
                                                              // Wednesday/Saturday: single windows.
        assert_eq!(durmuhurtam_windows(sr, ss, nsr, 3).len(), 1);
        assert_eq!(durmuhurtam_windows(sr, ss, nsr, 6).len(), 1);
    }

    #[test]
    fn shubha_hora_and_amrit_structure() {
        let sr = 1000.0;
        let ss = sr + 10.0 / 24.0;
        let nsr = ss + 14.0 / 24.0;
        // Monday (vaara 1): day planets = column 1 of the day table,
        // matching the oracle's Delhi 1990-01-01 sequence.
        let hora = shubha_hora_windows(sr, ss, nsr, 1);
        assert_eq!(hora.len(), 24);
        let names: Vec<&str> = hora.iter().map(|h| h.planet_name).collect();
        assert_eq!(
            &names[..12],
            &[
                "Moon", "Saturn", "Jupiter", "Mars", "Sun", "Venus", "Mercury", "Moon", "Saturn",
                "Jupiter", "Mars", "Sun"
            ]
        );
        assert_eq!(names[12], "Venus"); // first night hora, Monday
        assert_close(hora[0].start_jd_ut, sr, 1e-12);
        assert_close(hora[11].end_jd_ut, ss, 1e-12);
        assert_close(hora[12].start_jd_ut, ss, 1e-12);
        assert_close(hora[23].end_jd_ut, nsr, 1e-12);
        for w in hora.windows(2) {
            assert_close(w[0].end_jd_ut, w[1].start_jd_ut, 1e-9);
        }
        // Monday amrit: Gauri day segments 0 and 7, night segment 6.
        let amrit = amrit_kaalam_windows(sr, ss, nsr, 1);
        assert_eq!(amrit.len(), 3);
        let day = ss - sr;
        let night = nsr - ss;
        assert_close(amrit[0].0, sr, 1e-12);
        assert_close(amrit[0].1, sr + day / 8.0, 1e-12);
        assert_close(amrit[1].0, sr + 7.0 * day / 8.0, 1e-12);
        assert_close(amrit[1].1, ss, 1e-12);
        assert_close(amrit[2].0, ss + 6.0 * night / 8.0, 1e-12);
        assert_close(amrit[2].1, ss + 7.0 * night / 8.0, 1e-12);
    }

    #[test]
    fn samvatsara_names_and_stub_indices() {
        assert_eq!(SAMVATSARA_NAMES.len(), 60);
        assert_eq!(samvatsara_name(0), "Prabhava");
        assert_eq!(samvatsara_name(59), "Akshaya");
        assert_eq!(samvatsara_name(-1), "Akshaya");
        assert_eq!(samvatsara_name(60), "Prabhava");
        // Linear Delhi stub: previous Mesha entry ~1989-04-14 ->
        // (1989-1-1926) mod 60 = 2 (Shukla); the next entry falls
        // ~104.6 d after jd0, so +120 d gives 3 (Pramoda).
        let eph = delhi_linear();
        assert_eq!(samvatsara_index_at(&eph, DELHI_JD0, 5.5).unwrap(), 2);
        assert_eq!(
            samvatsara_index_at(&eph, DELHI_JD0 + 120.0, 5.5).unwrap(),
            3
        );
        assert_eq!(samvatsara_name(2), "Shukla");
    }

    #[test]
    fn lunar_month_stub_pausha_adhika_nija() {
        let eph = delhi_linear();
        // At jd0 the bounding new moons have the Sun in Sagittarius
        // (raasi 9) and Capricorn (raasi 10): Pausha (10), not adhika.
        let lm = lunar_month_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(lm.index, 10);
        assert!(!lm.adhika_maasa);
        assert!(!lm.nija_maasa);
        // Mean-motion scan (see LinearEphemeris): adhika lunation spans
        // day-offsets ~408..436 after jd0 (index 0, the Phalguna quirk
        // zone); +30 d later the same index recurs as nija.
        let adhika_jd = DELHI_JD0 + 422.0;
        let lm2 = lunar_month_at(&eph, adhika_jd, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(lm2.index, 0);
        assert!(lm2.adhika_maasa);
        assert!(!lm2.nija_maasa);
        let nija_jd = DELHI_JD0 + 452.0;
        let lm3 = lunar_month_at(&eph, nija_jd, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(lm3.index, 0);
        assert!(!lm3.adhika_maasa);
        assert!(lm3.nija_maasa);
    }

    #[test]
    fn regression_bug30_new_moon_lunar_month_dates() {
        // Verified failing dates from docs/AUDIT-FIXES.md (BUG-30), on the
        // real Swiss ephemeris: the old ±2-day scan seeded from
        // sunrise - tithi-at-query failed lunar_month_at / returned the
        // sentinel lunar_month in panchanga_extended_at.
        let eph = swiss_test_ephemeris();
        let (lat, lon, tz) = (28.6139, 77.209, 5.5);
        let cases: [(&str, f64, Option<u32>); 3] = [
            ("Delhi 1990-01-11 12:00 IST", 2447902.7708333335, Some(16)),
            ("Delhi 2000-01-01 18:30 IST", 2451545.041666667, Some(26)),
            ("Delhi sunrise-anchored sample", 2452009.5244412455, None),
        ];
        for (label, jd_ut, expected_tithi) in cases {
            let (sun, moon) = sun_moon_longitudes(&eph, jd_ut).unwrap();
            let tithi = tithi_index(sun, moon);
            if let Some(expected) = expected_tithi {
                assert_eq!(tithi, expected, "{label}: tithi");
            }
            let lm = lunar_month_at(&eph, jd_ut, lat, lon, tz)
                .unwrap_or_else(|e| panic!("{label}: lunar_month_at failed: {e}"));
            assert!(lm.index <= 11, "{label}: impossible lunar index {}", lm.index);
            let ext = panchanga_extended_at(&eph, jd_ut, lat, lon, tz)
                .unwrap_or_else(|e| panic!("{label}: panchanga_extended_at failed: {e}"));
            assert!(
                ext.lunar_month_error.is_none(),
                "{label}: lunar_month_error = {:?}",
                ext.lunar_month_error
            );
            assert_eq!(ext.lunar_month, lm, "{label}: extended vs direct month");
            eprintln!(
                "{label}: jd={jd_ut} tithi={tithi} lunar_month={lm:?} adhika={} nija={}",
                lm.adhika_maasa, lm.nija_maasa
            );
            if label.contains("2000-01-01") {
                assert_ne!(lm.index, 0, "{label}: expected non-sentinel month index");
            }
        }
    }

    #[test]
    fn tithi_and_karana_windows_propagate_rise_mode() {
        let eph = delhi_linear();
        let elongation = 49.892698;
        let degrees_left = 12.0 * 5.0 - elongation;
        let rel = 13.176358 - 0.98564736;
        for mode in [RiseSetMode::Hindu, RiseSetMode::Apparent] {
            let sunrise =
                sunrise_jd_ut_with_mode(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, mode).unwrap();
            let next_sunrise =
                sunrise_jd_ut_with_mode(&eph, DELHI_JD0 + 1.0, 28.6139, 77.209, 5.5, mode)
                    .unwrap();
            let one_day_hours = (next_sunrise - sunrise) * 24.0;
            let end_delta_h = degrees_left / rel * one_day_hours;
            let frac_left = degrees_left / 12.0;
            let start_delta_h = end_delta_h - end_delta_h / frac_left;
            let tw =
                tithi_window_at_with_mode(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, mode).unwrap();
            assert_eq!(tw.index, 5);
            assert_close(tw.end_jd_ut, DELHI_JD0 + end_delta_h / 24.0, 1e-9);
            assert_close(tw.start_jd_ut, DELHI_JD0 + start_delta_h / 24.0, 1e-9);
            let kw =
                karana_window_at_with_mode(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, mode).unwrap();
            assert_eq!(kw.index, 9);
            assert_close(kw.start_jd_ut, tw.start_jd_ut, 1e-12);
            assert_close(kw.end_jd_ut, 0.5 * (tw.start_jd_ut + tw.end_jd_ut), 1e-12);
        }
        let tw_h = tithi_window_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        let tw_a = tithi_window_at_with_mode(
            &eph,
            DELHI_JD0,
            28.6139,
            77.209,
            5.5,
            RiseSetMode::Apparent,
        )
        .unwrap();
        assert_ne!(
            tw_h.end_jd_ut, tw_a.end_jd_ut,
            "Apparent mode must use the apparent sunrise-to-sunrise length"
        );
        let kw_h = karana_window_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        let kw_a = karana_window_at_with_mode(
            &eph,
            DELHI_JD0,
            28.6139,
            77.209,
            5.5,
            RiseSetMode::Apparent,
        )
        .unwrap();
        assert_eq!(kw_h.end_jd_ut, 0.5 * (tw_h.start_jd_ut + tw_h.end_jd_ut));
        assert_eq!(kw_a.end_jd_ut, 0.5 * (tw_a.start_jd_ut + tw_a.end_jd_ut));
    }

    #[test]
    fn lunar_month_and_extended_propagate_rise_mode() {
        // New moon at 2000-01-01 12:00 UT; the stub returns 06:00 as the
        // Hindu sunrise (before the new moon) and 18:00 as the Apparent
        // sunrise (after it). The lunar month must therefore switch to
        // the next month under Apparent, and the extended report must use
        // the same mode as its basics.
        let eph = ModeSunriseEphemeris {
            jd_new_moon: 2451545.0,
            sun0: 15.0,
            sun_rate: 0.98564736,
            rel_rate: 12.19071064,
        };
        let jd_ut = 2451545.0;
        let hindu = lunar_month_at(&eph, jd_ut, 0.0, 0.0, 0.0).unwrap();
        assert_eq!(hindu.index, 1);
        assert!(!hindu.adhika_maasa);
        let apparent =
            lunar_month_at_with_mode(&eph, jd_ut, 0.0, 0.0, 0.0, RiseSetMode::Apparent).unwrap();
        assert_eq!(apparent.index, 2);
        assert!(!apparent.adhika_maasa);
        let ext_hindu = panchanga_extended_at(&eph, jd_ut, 0.0, 0.0, 0.0).unwrap();
        assert!(ext_hindu.lunar_month_error.is_none());
        assert_eq!(ext_hindu.lunar_month, hindu);
        let ext_apparent = panchanga_extended_at_with_mode(
            &eph,
            jd_ut,
            0.0,
            0.0,
            0.0,
            RiseSetMode::Apparent,
        )
        .unwrap();
        assert!(ext_apparent.lunar_month_error.is_none());
        assert_eq!(ext_apparent.lunar_month, apparent);
    }

    #[test]
    fn moonrise_synthetic_tropical_stub_known_answers() {
        // Fictional Moon fixed at tropical longitude 0 (same geometry
        // as the sunrise stub test). Moonrise is the first rising
        // crossing at/after local midnight (JD 2451544.5): GMST = 270
        // at 2451544.9710220657. Moonset is the first setting at/after
        // local midnight: GMST = 90 at 2451545.469656849 (the previous
        // setting, 2451544.4725, precedes local midnight).
        let eph = FixedEphemeris {
            sun: 0.0,
            moon: 0.0,
        };
        let jd_ref = 2451545.0;
        let rise = moonrise_jd_ut_with_ayanamsa(&eph, jd_ref, 0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        let set = moonset_jd_ut_with_ayanamsa(&eph, jd_ref, 0.0, 0.0, 0.0, 0.0, 0.0).unwrap();
        assert_close(rise, 2451544.9710220657, 5.0 / 86400.0);
        assert_close(set, 2451545.469656849, 5.0 / 86400.0);
        assert_close(moon_altitude_deg(rise, 0.0, 0.0, 0.0), 0.0, 2e-3);
        assert_close(moon_altitude_deg(set, 0.0, 0.0, 0.0), 0.0, 2e-3);
    }

    #[test]
    fn panchanga_extended_delhi_linear_stub() {
        // Structural + oracle-anchored checks with the linear Delhi
        // stub. Oracle (service.panchanga_at/muhurta_at, Delhi
        // 01/01/1990 12:34 +5.5): moonrise 10:10:06, moonset 21:46:00,
        // lunar_month {10, false, false}, rahu 08:34:46-09:51:23,
        // abhijit 12:04:12-12:45:04, durmuhurtam starts 12:45:04 /
        // 14:47:40, first shubha hora Moon, 3 amrit windows.
        // The linear Moon deviates from the true Moon over <1.5 d by
        // up to a few minutes of rise time, hence the loose moon
        // tolerances here; the ignored real-ephemeris test carries
        // the ±10 min goal.
        let eph = delhi_linear();
        let ext = panchanga_extended_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(ext.basics.tithi_index, 5);
        assert_eq!(ext.basics.vaara, 1);
        assert_eq!(ext.lunar_month.index, 10);
        assert!(!ext.lunar_month.adhika_maasa);
        assert!(!ext.lunar_month.nija_maasa);
        assert_eq!(ext.samvatsara, "2");
        assert_eq!(ext.samvatsara_index, 2);
        assert_eq!(ext.samvatsara_name(), "Shukla");
        let d_moonrise = seconds_diff(local_seconds(ext.moonrise_jd_ut, 5.5), hms(10.0, 10.0, 6.0));
        assert!(
            d_moonrise < 20.0 * 60.0,
            "moonrise off by {d_moonrise:.0} s (linear stub)"
        );
        let d_moonset = seconds_diff(local_seconds(ext.moonset_jd_ut, 5.5), hms(21.0, 46.0, 0.0));
        assert!(
            d_moonset < 20.0 * 60.0,
            "moonset off by {d_moonset:.0} s (linear stub)"
        );
        let d_rahu = seconds_diff(
            local_seconds(ext.kaala_windows.rahu_kaalam.0, 5.5),
            hms(8.0, 34.0, 46.0),
        );
        assert!(d_rahu < 120.0, "rahu start off by {d_rahu:.0} s");
        let d_ab = seconds_diff(
            local_seconds(ext.abhijit_muhurta.0, 5.5),
            hms(12.0, 4.0, 12.0),
        );
        assert!(d_ab < 120.0, "abhijit start off by {d_ab:.0} s");
        assert_eq!(ext.durmuhurtam.len(), 2);
        let d_dm = seconds_diff(
            local_seconds(ext.durmuhurtam[0].0, 5.5),
            hms(12.0, 45.0, 4.0),
        );
        assert!(d_dm < 120.0, "durmuhurtam start off by {d_dm:.0} s");
        assert_eq!(ext.shubha_hora.len(), 24);
        assert_eq!(ext.shubha_hora[0].planet_name, "Moon");
        assert_eq!(ext.shubha_hora[12].planet_name, "Venus");
        assert_eq!(ext.amrit_kaalam.len(), 3);
        // Gauri (16) + North (8+8) wired into extended, with current.
        assert_eq!(ext.gauri_choghadiya.len(), 16);
        assert_eq!(ext.gauri_choghadiya[0].type_index, 3);
        assert_eq!(ext.gauri_choghadiya[0].type_name(), "Amrit");
        assert!(ext.gauri_choghadiya_error.is_none());
        assert_eq!(ext.north_choghadiya.day.len(), 8);
        assert_eq!(ext.north_choghadiya.night.len(), 8);
        assert_eq!(ext.north_choghadiya.day[0].name, "Amrit");
        assert_eq!(ext.north_choghadiya.night[0].name, "Kaal");
        assert!(ext.choghadiya_error.is_none());
        let cur = ext.north_choghadiya_current.expect("current segment");
        assert!(cur.is_day);
        assert_eq!(cur.name, "Char");
        assert_close(
            cur.start_jd_ut.unwrap(),
            ext.north_choghadiya.day[4].start_jd_ut,
            1e-12,
        );
        // All windows ordered.
        for &(s, e) in ext.durmuhurtam.iter().chain(ext.amrit_kaalam.iter()) {
            assert!(s < e);
        }
        assert!(ext.kaala_windows.rahu_kaalam.0 < ext.kaala_windows.rahu_kaalam.1);
    }

    #[test]
    fn horizon_dip_known_values() {
        assert_eq!(horizon_dip_deg(0.0), 0.0);
        assert_eq!(horizon_dip_deg(-100.0), 0.0);
        // acos(6371000/6373000) = 1.436 deg at 2000 m; 0.45 deg at 200 m.
        assert_close(horizon_dip_deg(2000.0), 1.436, 0.01);
        assert_close(horizon_dip_deg(200.0), 0.453, 0.01);
        assert!(horizon_dip_deg(500.0) < horizon_dip_deg(2000.0));
    }

    #[test]
    fn elevation_shifts_sunrise_earlier_sunset_later() {
        // Delhi linear stub, 2000 m: dip 1.44 deg at a vertical sun
        // rate of ~11.8 deg/h in January -> ~7 min shift.
        let eph = delhi_linear();
        let rise0 = sunrise_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        let rise_e =
            sunrise_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, 2000.0).unwrap();
        let shift_rise_min = (rise0 - rise_e) * 1440.0;
        assert!(
            (5.0..10.0).contains(&shift_rise_min),
            "2000m sunrise shift {shift_rise_min:.2} min outside 5..10"
        );
        let set0 = sunset_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        let set_e =
            sunset_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, 2000.0).unwrap();
        let shift_set_min = (set_e - set0) * 1440.0;
        assert!(
            (5.0..10.0).contains(&shift_set_min),
            "2000m sunset shift {shift_set_min:.2} min outside 5..10"
        );
        // 200 m prompt magnitude: ~0.45 deg -> ~2 min.
        let rise_200 =
            sunrise_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, 200.0).unwrap();
        let shift_200_min = (rise0 - rise_200) * 1440.0;
        assert!(
            (1.0..3.5).contains(&shift_200_min),
            "200m sunrise shift {shift_200_min:.2} min outside 1..3.5"
        );
        // Elevation 0 via the variant equals the default exactly.
        assert_eq!(
            sunrise_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, 0.0).unwrap(),
            rise0
        );
        // panchanga_at_with_elevation thread-through.
        let p = panchanga_at_with_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, 2000.0).unwrap();
        assert_close(p.sunrise_jd_ut, rise_e, 1e-9);
        assert!(p.sunrise_error.is_none() && p.sunset_error.is_none());
        // Validation.
        assert!(sunrise_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, -1.0).is_err());
        assert!(
            sunrise_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, f64::NAN).is_err()
        );
        assert!(panchanga_at_with_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, -5.0).is_err());
    }

    #[test]
    fn polar_partial_report_and_local_date_contract() {
        let eph = delhi_linear();
        // Lat 80, 20 days before Delhi jd0 (local date 1989-12-12):
        // polar night — no sunrise/sunset on that local date.
        let jd_polar = DELHI_JD0 - 20.0;
        assert!(sunrise_jd_ut(&eph, jd_polar, 80.0, 77.209, 5.5).is_err());
        assert!(sunset_jd_ut(&eph, jd_polar, 80.0, 77.209, 5.5).is_err());
        // panchanga_at still reports the instant limbs (partial Ok).
        let p = panchanga_at(&eph, jd_polar, 80.0, 77.209, 5.5).unwrap();
        assert!(p.sunrise_jd_ut.is_nan() && p.sunset_jd_ut.is_nan());
        assert!(p.sunrise_error.is_some() && p.sunset_error.is_some());
        assert!((1..=30).contains(&p.tithi_index));
        // Vaara falls back to the civil weekday: 1989-12-12 was a
        // Tuesday (2), the service's `vara` derivation.
        assert_eq!(p.vaara, 2);
        assert_eq!(p.vaara, civil_weekday(jd_polar + 5.5 / 24.0));
        // Extended: partial, with per-limb errors/sentinels.
        let ext = panchanga_extended_at(&eph, jd_polar, 80.0, 77.209, 5.5).unwrap();
        assert!(ext.lunar_month_error.is_some());
        assert!(ext.kaala_windows.rahu_kaalam.0.is_nan());
        assert!(ext.abhijit_muhurta.0.is_nan());
        assert!(ext.durmuhurtam.is_empty());
        assert!(ext.shubha_hora.is_empty());
        assert!(ext.amrit_kaalam.is_empty());
        assert!(ext.gauri_choghadiya.is_empty());
        assert!(ext.gauri_choghadiya_error.is_some());
        assert!(ext.north_choghadiya.day.is_empty());
        assert!(ext.north_choghadiya.night.is_empty());
        assert!(ext.north_choghadiya_current.is_none());
        assert!(ext.choghadiya_error.is_some());
        // Samvatsara needs no sunrise: still computed (Dec 1989 -> the
        // Apr-1989 Mesha year, index 2).
        assert_eq!(ext.samvatsara_index, 2);
        assert!(ext.basics.tithi_index == p.tithi_index);
    }

    #[test]
    fn sunrise_local_date_no_adjacent_day_fallback() {
        // Guard-window regression: with the linear Delhi stub at
        // lat 80 the first sunrise of the season falls on the local
        // date at day-offset +55 (mean-motion scan). On offset +54
        // there is no sunrise on that local date, but one exists the
        // next day — the old [jd-1, jd+1] guard would have returned
        // it; the strict local-date contract must Err instead.
        let eph = delhi_linear();
        assert!(
            sunrise_jd_ut(&eph, DELHI_JD0 + 54.0, 80.0, 77.209, 5.5).is_err(),
            "offset +54 (day before first sunrise) must Err, not borrow next day"
        );
        assert!(
            sunrise_jd_ut(&eph, DELHI_JD0 + 55.0, 80.0, 77.209, 5.5).is_ok(),
            "offset +55 (first sunrise date) must succeed"
        );
    }

    #[test]
    fn nan_ephemeris_longitudes_error_naming_body() {
        struct NanEphemeris {
            sun_nan: bool,
            moon_nan: bool,
        }
        impl Ephemeris for NanEphemeris {
            fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
                match planet {
                    SUN_ID => Ok(if self.sun_nan { f64::NAN } else { 100.0 }),
                    MOON_ID => Ok(if self.moon_nan { f64::NAN } else { 150.0 }),
                    other => Err(format!("unexpected planet id {other}")),
                }
            }
        }
        let bad_sun = NanEphemeris {
            sun_nan: true,
            moon_nan: false,
        };
        let e = panchanga_at(&bad_sun, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap_err();
        assert!(e.contains("Sun"), "error must name the Sun: {e}");
        let e2 = sunrise_jd_ut(&bad_sun, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap_err();
        assert!(e2.contains("Sun"), "error must name the Sun: {e2}");
        let bad_moon = NanEphemeris {
            sun_nan: false,
            moon_nan: true,
        };
        let e3 = panchanga_at(&bad_moon, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap_err();
        assert!(e3.contains("Moon"), "error must name the Moon: {e3}");
        let e4 = moonrise_jd_ut(&bad_moon, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap_err();
        assert!(e4.contains("Moon"), "error must name the Moon: {e4}");
        // Infinity is also non-finite.
        struct InfEphemeris;
        impl Ephemeris for InfEphemeris {
            fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
                match planet {
                    SUN_ID => Ok(f64::INFINITY),
                    _ => Ok(0.0),
                }
            }
        }
        assert!(sun_moon_longitudes(&InfEphemeris, DELHI_JD0)
            .unwrap_err()
            .contains("Sun"));
    }

    #[test]
    fn nakshatra_index_0based_saturates_at_zero() {
        let eph = delhi_linear();
        let mut p = panchanga_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(p.nakshatra_index_0based(), 23);
        p.nakshatra_index = 0; // caller-constructed degenerate value
        assert_eq!(p.nakshatra_index_0based(), 0); // saturates, no wrap
    }

    #[test]
    fn sun_sign_entry_linear_stub_known_answers() {
        // Linear Delhi stub (sun0 = 256.889783 at jd0, rate
        // 0.98564736°/d): entry offsets are exact arithmetic.
        let eph = delhi_linear();
        let rate = 0.98564736;
        // Sun in Sagittarius (sign 8) at jd0; next boundary 270.
        let (sign, jd) = next_sun_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap();
        assert_eq!(sign, 9);
        assert_close(jd, DELHI_JD0 + 13.301123233364088, 1e-6);
        // Previous entry: into Sagittarius at boundary 240.
        let (sign, jd) = previous_sun_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap();
        assert_eq!(sign, 8);
        assert_close(jd, DELHI_JD0 - 17.135725905053935, 1e-6);
        // Mesha sankranti (next/previous solar year).
        assert_close(
            next_solar_year_jd_ut(&eph, DELHI_JD0).unwrap(),
            DELHI_JD0 + 104.61167064861816,
            1e-6,
        );
        assert_close(
            previous_solar_year_jd_ut(&eph, DELHI_JD0).unwrap(),
            DELHI_JD0 - 260.6305190123981,
            1e-6,
        );
        // Targeted sign entry: next into Taurus (boundary 390° wrap).
        assert_close(
            next_sun_entry_into_sign_jd_ut(&eph, DELHI_JD0, 1).unwrap(),
            DELHI_JD0 + 135.04851978703618,
            1e-6,
        );
        // Previous into Taurus: boundary 30° one cycle back.
        assert_close(
            previous_sun_entry_into_sign_jd_ut(&eph, DELHI_JD0, 1).unwrap(),
            DELHI_JD0 - (256.889783 - 30.0) / rate,
            1e-6,
        );
        // Validation.
        assert!(next_sun_entry_into_sign_jd_ut(&eph, DELHI_JD0, 12).is_err());
        assert!(next_sun_sign_entry_jd_ut(&eph, f64::NAN).is_err());
        let nan_eph = FixedEphemeris {
            sun: f64::NAN,
            moon: 0.0,
        };
        assert!(next_sun_sign_entry_jd_ut(&nan_eph, DELHI_JD0)
            .unwrap_err()
            .contains("Sun"));
    }

    #[test]
    fn moon_sign_entry_linear_stub_known_answers() {
        // Moon0 = 306.782481 (Capricorn, sign 10) at jd0, rate
        // 13.176358°/d.
        let eph = delhi_linear();
        let (sign, jd) = next_moon_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap();
        assert_eq!(sign, 11); // Pisces at boundary 330
        assert_close(jd, DELHI_JD0 + 1.7620589088426393, 1e-6);
        let (sign, jd) = previous_moon_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap();
        assert_eq!(sign, 10); // Capricorn at boundary 300
        assert_close(jd, DELHI_JD0 - 0.5147462599300974, 1e-6);
    }

    #[test]
    fn sign_entry_exact_boundary_nudge() {
        // At the exact Mesha instant (constructed from stub
        // arithmetic): Python nudges the start 0.01 d in the search
        // direction (drik.py:3180), so next resolves to the FOLLOWING
        // year's Mesha and previous to the PRIOR year's — strict
        // directional semantics, not the instant itself.
        let eph = delhi_linear();
        let jd_mes = DELHI_JD0 + (360.0 - 256.889783) / 0.98564736;
        let period = 360.0 / 0.98564736;
        let next = next_solar_year_jd_ut(&eph, jd_mes).unwrap();
        assert_close(next, jd_mes + period, 0.01);
        let prev = previous_solar_year_jd_ut(&eph, jd_mes).unwrap();
        assert_close(prev, jd_mes - period, 0.01);
    }

    #[test]
    fn gauri_choghadiya_full_windows_monday() {
        let sr = 1000.0;
        let ss = sr + 10.0 / 24.0;
        let nsr = ss + 14.0 / 24.0;
        let segs = gauri_choghadiya_windows(sr, ss, nsr, 1);
        assert_eq!(segs.len(), 16);
        let day_types: Vec<u8> = segs[..8].iter().map(|s| s.type_index).collect();
        let night_types: Vec<u8> = segs[8..].iter().map(|s| s.type_index).collect();
        assert_eq!(day_types, [3, 4, 5, 6, 0, 1, 2, 3]);
        assert_eq!(night_types, [1, 6, 4, 2, 0, 5, 3, 1]);
        assert_close(segs[0].start_jd_ut, sr, 1e-12);
        assert_close(segs[7].end_jd_ut, ss, 1e-12);
        assert_close(segs[15].end_jd_ut, nsr, 1e-12);
        assert_eq!(segs[0].type_name(), "Amrit");
        assert_eq!(segs[0].type_quality(), "Good");
        assert_eq!(segs[4].type_name(), "Udveg");
        assert_eq!(segs[4].type_quality(), "Bad");
        // Amrit filter consistency (existing behaviour preserved).
        assert_eq!(amrit_kaalam_windows(sr, ss, nsr, 1).len(), 3);
    }

    #[test]
    fn tithi_and_karana_windows_linear_stub() {
        // Linear Delhi stub: elongation at jd0 = 49.892698°, tithi 5,
        // degrees_left = 10.107302; rel. daily motion =
        // 13.176358 - 0.98564736 = 12.19071064 (forward diffs exact
        // for a linear stub). Expected window follows Python's
        // planet-speed algebra (drik.py:700-702) with the stub's
        // sunrise-to-next-sunrise length.
        let eph = delhi_linear();
        let sunrise = sunrise_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        let next_sunrise = sunrise_jd_ut(&eph, DELHI_JD0 + 1.0, 28.6139, 77.209, 5.5).unwrap();
        let one_day_hours = (next_sunrise - sunrise) * 24.0;
        let degrees_left = 10.107302;
        let end_delta_h = degrees_left / 12.19071064 * one_day_hours;
        let frac_left = degrees_left / 12.0;
        let start_delta_h = end_delta_h - end_delta_h / frac_left;
        let tw = tithi_window_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(tw.index, 5);
        assert_close(tw.end_jd_ut, DELHI_JD0 + end_delta_h / 24.0, 1e-9);
        assert_close(tw.start_jd_ut, DELHI_JD0 + start_delta_h / 24.0, 1e-9);
        assert!(tw.start_jd_ut < DELHI_JD0 && DELHI_JD0 < tw.end_jd_ut);
        // Karana: first half (jd0 before the time midpoint) -> 2*5-1.
        let kw = karana_window_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(kw.index, 9);
        assert_close(kw.start_jd_ut, tw.start_jd_ut, 1e-12);
        assert_close(kw.end_jd_ut, 0.5 * (tw.start_jd_ut + tw.end_jd_ut), 1e-12);
        assert_eq!(kw.index, karana_index(256.889783, 306.782481));
    }

    #[test]
    fn next_solar_date_linear_stub() {
        let eph = delhi_linear();
        let rate = 0.98564736;
        let d = VarshaSubdivisions::default();
        // Fast path: all ones -> dob unchanged.
        assert_eq!(
            next_solar_date_jd_ut(&eph, DELHI_JD0, 5.5, d, false).unwrap(),
            DELHI_JD0
        );
        // years=2: frac=1 -> same longitude one sidereal return later
        // in the linear stub (360/rate days).
        let v2 = VarshaSubdivisions { years: 2, ..d };
        assert_close(
            next_solar_date_jd_ut(&eph, DELHI_JD0, 5.5, v2, false).unwrap(),
            DELHI_JD0 + 360.0 / rate,
            0.01,
        );
        // months=2: frac=1/12 -> +30 degrees.
        let m2 = VarshaSubdivisions { months: 2, ..d };
        assert_close(
            next_solar_date_jd_ut(&eph, DELHI_JD0, 5.5, m2, false).unwrap(),
            DELHI_JD0 + 30.0 / rate,
            0.01,
        );
        // sixty_hours=2: frac=1/144 -> +2.5 degrees.
        let s2 = VarshaSubdivisions {
            sixty_hours: 2,
            ..d
        };
        assert_close(
            next_solar_date_jd_ut(&eph, DELHI_JD0, 5.5, s2, false).unwrap(),
            DELHI_JD0 + 2.5 / rate,
            0.01,
        );
        // Validation: zero indices rejected.
        assert!(next_solar_date_jd_ut(
            &eph,
            DELHI_JD0,
            5.5,
            VarshaSubdivisions { years: 0, ..d },
            false,
        )
        .is_err());
    }

    #[test]
    fn north_choghadiya_monday_sequences_and_current() {
        let sr = 1000.0;
        let ss = sr + 10.0 / 24.0;
        let nsr = ss + 14.0 / 24.0;
        // Monday (vaara 1): hosted `_north_choghadiya` day starts Amrit
        // and night starts Kaal (day_start=0, night_start=1).
        let nc = north_choghadiya_windows(sr, ss, nsr, 1);
        let day_names: Vec<&str> = nc.day.iter().map(|s| s.name).collect();
        let night_names: Vec<&str> = nc.night.iter().map(|s| s.name).collect();
        assert_eq!(
            day_names,
            ["Amrit", "Kaal", "Shubh", "Rog", "Char", "Udveg", "Labh", "Amrit"]
        );
        assert_eq!(
            night_names,
            ["Kaal", "Shubh", "Rog", "Char", "Udveg", "Labh", "Amrit", "Kaal"]
        );
        assert_close(nc.day[0].start_jd_ut, sr, 1e-12);
        assert_close(nc.day[7].end_jd_ut, ss, 1e-12);
        assert_close(nc.night[0].start_jd_ut, ss, 1e-12);
        assert_close(nc.night[7].end_jd_ut, nsr, 1e-12);
        // Sunday (vaara 0): hosted day_start=4 -> Char; night_start=0 -> Amrit.
        let nc0 = north_choghadiya_windows(sr, ss, nsr, 0);
        assert_eq!(nc0.day[0].name, "Char");
        assert_eq!(nc0.day[1].name, "Udveg");
        assert_eq!(nc0.day[2].name, "Labh");
        assert_eq!(nc0.day[3].name, "Amrit");
        assert_eq!(nc0.night[0].name, "Amrit");
        // Current, midday segment 4 (Char on Monday).
        let jd_mid = sr + (ss - sr) * 4.5 / 8.0;
        let cur = north_choghadiya_current_at(jd_mid, sr, ss, nsr, sr - 12.0 / 24.0, 1, 0);
        assert!(cur.is_day);
        assert_eq!(cur.name, "Char");
        assert_close(cur.start_jd_ut.unwrap(), sr + (ss - sr) * 4.0 / 8.0, 1e-12);
        assert_close(cur.end_jd_ut.unwrap(), sr + (ss - sr) * 5.0 / 8.0, 1e-12);
        // Current, night segment 0 (Kaal on Monday).
        let jd_night = ss + (nsr - ss) * 0.5 / 8.0;
        let cur = north_choghadiya_current_at(jd_night, sr, ss, nsr, sr - 12.0 / 24.0, 1, 0);
        assert!(!cur.is_day);
        assert_eq!(cur.name, "Kaal");
        assert!(cur.start_jd_ut.is_some());
        // Current, before sunrise: previous night (Sunday night table,
        // last segment -> Amrit), name only.
        let cur = north_choghadiya_current_at(sr - 1.0 / 24.0, sr, ss, nsr, sr - 12.0 / 24.0, 1, 0);
        assert!(!cur.is_day);
        assert_eq!(cur.name, "Amrit");
        assert_eq!(cur.start_jd_ut, None);
        assert_eq!(cur.end_jd_ut, None);
    }

    /// Real-ephemeris oracle comparison (opt-in): Delhi 01/01/1990
    /// 12:34 +5:30 against `service.panchanga_at`/`muhurta_at` values
    /// recorded in comments. Requires the PyJHora .se1 directory via
    /// env var, e.g. `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    /// Run with: `cargo test -p jyotish-panchanga -- --ignored --nocapture`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    #[allow(clippy::excessive_precision)] // oracle JDs are quoted verbatim
    fn real_ephemeris_delhi_extended_matches_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let ext = panchanga_extended_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        let check = |label: &str, jd_ut: f64, expected_s: f64, tol_s: f64| {
            let got = local_seconds(jd_ut, 5.5);
            let d = seconds_diff(got, expected_s);
            eprintln!(
                "{label}: got {:.0}s-of-day diff={d:.1}s (tol {tol_s}s)",
                got
            );
            assert!(d < tol_s, "{label} off by {d:.1} s > {tol_s} s");
        };
        // Oracle strings: sunrise 07:18:09, sunset 17:31:08,
        // moonrise 10:10:06, moonset 21:46:00, rahu 08:34:46-09:51:23,
        // yama 11:08:01-12:24:38, gulika 13:41:16-14:57:53,
        // abhijit 12:04:12-12:45:04, durmuhurta 12:45:04-13:25:56 and
        // 14:47:40-15:28:32.
        check(
            "sunrise",
            ext.basics.sunrise_jd_ut,
            hms(7.0, 18.0, 9.0),
            20.0,
        );
        check(
            "sunset",
            ext.basics.sunset_jd_ut,
            hms(17.0, 31.0, 8.0),
            20.0,
        );
        check("moonrise", ext.moonrise_jd_ut, hms(10.0, 10.0, 6.0), 600.0);
        check("moonset", ext.moonset_jd_ut, hms(21.0, 46.0, 0.0), 600.0);
        check(
            "rahu_start",
            ext.kaala_windows.rahu_kaalam.0,
            hms(8.0, 34.0, 46.0),
            120.0,
        );
        check(
            "rahu_end",
            ext.kaala_windows.rahu_kaalam.1,
            hms(9.0, 51.0, 23.0),
            120.0,
        );
        check(
            "yama_start",
            ext.kaala_windows.yamagandam.0,
            hms(11.0, 8.0, 1.0),
            120.0,
        );
        check(
            "gulika_start",
            ext.kaala_windows.gulikai.0,
            hms(13.0, 41.0, 16.0),
            120.0,
        );
        check(
            "abhijit_start",
            ext.abhijit_muhurta.0,
            hms(12.0, 4.0, 12.0),
            120.0,
        );
        check(
            "abhijit_end",
            ext.abhijit_muhurta.1,
            hms(12.0, 45.0, 4.0),
            120.0,
        );
        assert_eq!(ext.durmuhurtam.len(), 2);
        check(
            "durmuhurta1_start",
            ext.durmuhurtam[0].0,
            hms(12.0, 45.0, 4.0),
            120.0,
        );
        check(
            "durmuhurta2_start",
            ext.durmuhurtam[1].0,
            hms(14.0, 47.0, 40.0),
            120.0,
        );
        assert_eq!(
            ext.lunar_month,
            LunarMonth {
                index: 10,
                adhika_maasa: false,
                nija_maasa: false
            }
        );
        assert_eq!(ext.samvatsara_index, 2);
        assert_eq!(ext.shubha_hora[0].planet_name, "Moon");
        assert_eq!(ext.amrit_kaalam.len(), 3);
        // Elevation: the oracle (drik.Place elevation=2000) returns the
        // SAME sunrise 07:18:09 as at 0 m (geocentric Hindu-rising flags
        // ignore elevation — verified 0..8848 m identical). Our opt-in
        // *_at_elevation variant therefore diverges from the oracle by
        // the dip shift (~7 min at 2000 m, Delhi January) by design.
        let rise_elev =
            sunrise_jd_ut_at_elevation(&eph, DELHI_JD0, 28.6139, 77.209, 5.5, 2000.0).unwrap();
        let shift_min = (ext.basics.sunrise_jd_ut - rise_elev) * 1440.0;
        eprintln!("elevation 2000m sunrise shift vs oracle: {shift_min:.2} min");
        assert!(
            (5.0..10.0).contains(&shift_min),
            "2000m dip shift {shift_min:.2} min outside 5..10"
        );
        // Polar standalone: lat 80 in December has no sunrise/sunset
        // on the local date -> Err (the oracle formats a garbage
        // sentinel instead; panchanga_at partial semantics cover the
        // report-level behaviour, tested with the linear stub above).
        assert!(sunrise_jd_ut(&eph, DELHI_JD0 - 20.0, 80.0, 77.209, 5.5).is_err());
        // Sign-entry (sankranti) searches vs drik oracle at the same
        // instant (jd_local 2447893.023611; oracle UT = local - 5.5/24;
        // recorded with service.setup_profile Lahiri explicitly set —
        // without it the oracle runs in the C-library default sidereal
        // mode and every Sun entry shifts by ~1.1 d). Sources:
        // drik.previous/next_planet_entry_date, previous/next_solar_year,
        // next_planet_entry_date(Sun, raasi=2), Moon entry dates.
        // Entered-sign expectations are forward-time signs; the Python
        // wrappers' zodiac index (floor of the epsilon-below-boundary
        // exact longitude) can read one less (prev sun wrapper: 7).
        let entry_check = |label: &str, got: (u32, f64), want_sign: u32, want_ut: f64| {
            let d_s = (got.1 - want_ut).abs() * 86400.0;
            eprintln!(
                "{label}: sign={} jd_ut={:.6} diff={d_s:.0}s (tol 864s)",
                got.0, got.1
            );
            assert_eq!(got.0, want_sign, "{label} entered sign");
            assert!(d_s <= 0.01 * 86400.0, "{label} off by {d_s:.0} s > 0.01 d");
        };
        entry_check(
            "prev_sun_entry",
            previous_sun_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap(),
            8,
            2447876.214728629,
        );
        entry_check(
            "next_sun_entry",
            next_sun_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap(),
            9,
            2447905.661850025,
        );
        entry_check(
            "prev_mesham",
            (0, previous_solar_year_jd_ut(&eph, DELHI_JD0).unwrap()),
            0,
            2447630.171031555,
        );
        entry_check(
            "next_mesham",
            (0, next_solar_year_jd_ut(&eph, DELHI_JD0).unwrap()),
            0,
            2447995.429555754,
        );
        entry_check(
            "next_into_taurus",
            (
                1,
                next_sun_entry_into_sign_jd_ut(&eph, DELHI_JD0, 1).unwrap(),
            ),
            1,
            2448026.299033864,
        );
        entry_check(
            "next_moon_entry",
            next_moon_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap(),
            11,
            2447894.501484530,
        );
        entry_check(
            "prev_moon_entry",
            previous_moon_sign_entry_jd_ut(&eph, DELHI_JD0).unwrap(),
            10,
            2447892.287512414,
        );
        // Tithi/karana windows vs drik oracle float-hours (Lahiri
        // setup; fh basis = local midnight of jd_local's date =
        // local JD 2447892.5; UT = fh/24 + 2447892.5 - 5.5/24):
        // tithi [5, 8.905652743061843, 32.117050055456076],
        // karana (9, 8.905652743061843, 20.51135139925896).
        let tw = tithi_window_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(tw.index, 5);
        let d = (tw.start_jd_ut - 2447892.6419021976).abs() * 86400.0;
        eprintln!("tithi_start diff={d:.1}s (tol 120s)");
        assert!(d <= 120.0, "tithi start off by {d:.1} s");
        let d = (tw.end_jd_ut - 2447893.6090437523).abs() * 86400.0;
        eprintln!("tithi_end diff={d:.1}s (tol 120s)");
        assert!(d <= 120.0, "tithi end off by {d:.1} s");
        let kw = karana_window_at(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert_eq!(kw.index, 9);
        let d = (kw.end_jd_ut - 2447893.1254729749).abs() * 86400.0;
        eprintln!("karana_end diff={d:.1}s (tol 120s)");
        assert!(d <= 120.0, "karana end off by {d:.1} s");
        assert_close(kw.start_jd_ut, tw.start_jd_ut, 1e-9);
        // Gauri Choghadiya (Monday): types + oracle string corners
        // (seg0 07:18:09-08:34:46 Amrit; seg7 ends 17:31:08).
        let next_sr = sunrise_jd_ut(&eph, DELHI_JD0 + 1.0, 28.6139, 77.209, 5.5).unwrap();
        let segs = gauri_choghadiya_windows(
            ext.basics.sunrise_jd_ut,
            ext.basics.sunset_jd_ut,
            next_sr,
            1,
        );
        assert_eq!(segs[0].type_index, 3);
        assert_eq!(segs[0].type_name(), "Amrit");
        check(
            "gauri_seg0_end",
            segs[0].end_jd_ut,
            hms(8.0, 34.0, 46.0),
            120.0,
        );
        check(
            "gauri_seg7_end",
            segs[7].end_jd_ut,
            hms(17.0, 31.0, 8.0),
            120.0,
        );
        // next_solar_date vs drik oracle (local JD -> UT = -5.5/24;
        // oracle sun longitude at the returned instant equals the
        // natal/target longitude exactly): years=2 ->
        // UT 2448258.054014878; months=2 -> UT 2448287.522770866.
        let v2 = VarshaSubdivisions {
            years: 2,
            ..VarshaSubdivisions::default()
        };
        let got = next_solar_date_jd_ut(&eph, DELHI_JD0, 5.5, v2, false).unwrap();
        let d = (got - 2448258.054014878).abs() * 86400.0;
        eprintln!("next_solar_date(years=2) diff={d:.1}s (tol 120s)");
        assert!(d <= 120.0, "next_solar_date y2 off by {d:.1} s");
        let m2 = VarshaSubdivisions {
            months: 2,
            ..VarshaSubdivisions::default()
        };
        let got = next_solar_date_jd_ut(&eph, DELHI_JD0, 5.5, m2, false).unwrap();
        let d = (got - 2448287.522770866).abs() * 86400.0;
        eprintln!("next_solar_date(months=2) diff={d:.1}s (tol 120s)");
        assert!(d <= 120.0, "next_solar_date m2 off by {d:.1} s");
        // North Indian Choghadiya (service _north_choghadiya, Monday
        // vaara 1): day Amrit..Amrit from 07:18:09, Char segment
        // 12:24:39-13:41:16; night Kaal..Kaal from 17:31:08, last
        // segment ending next sunrise 07:18:24 (oracle strings).
        let nc = north_choghadiya_windows(
            ext.basics.sunrise_jd_ut,
            ext.basics.sunset_jd_ut,
            next_sr,
            1,
        );
        let day_names: Vec<&str> = nc.day.iter().map(|s| s.name).collect();
        let night_names: Vec<&str> = nc.night.iter().map(|s| s.name).collect();
        assert_eq!(
            day_names,
            ["Amrit", "Kaal", "Shubh", "Rog", "Char", "Udveg", "Labh", "Amrit"]
        );
        assert_eq!(
            night_names,
            ["Kaal", "Shubh", "Rog", "Char", "Udveg", "Labh", "Amrit", "Kaal"]
        );
        check(
            "north_day_char_start",
            nc.day[4].start_jd_ut,
            hms(12.0, 24.0, 39.0),
            120.0,
        );
        check(
            "north_day_char_end",
            nc.day[4].end_jd_ut,
            hms(13.0, 41.0, 16.0),
            120.0,
        );
        check(
            "north_night_last_end",
            nc.night[7].end_jd_ut,
            hms(7.0, 18.0, 24.0),
            120.0,
        );
        // Current at DELHI_JD0 (12:34 local) is day Char.
        let prev_ss = sunset_jd_ut(&eph, DELHI_JD0 - 1.0, 28.6139, 77.209, 5.5).unwrap();
        let cur = north_choghadiya_current_at(
            DELHI_JD0,
            ext.basics.sunrise_jd_ut,
            ext.basics.sunset_jd_ut,
            next_sr,
            prev_ss,
            1,
            0,
        );
        assert!(cur.is_day);
        assert_eq!(cur.name, "Char");
        assert_close(cur.start_jd_ut.unwrap(), nc.day[4].start_jd_ut, 1e-12);
        // Extended-struct wiring: same windows, errors clear.
        assert_eq!(ext.gauri_choghadiya.len(), 16);
        assert_eq!(ext.gauri_choghadiya[0].type_index, 3);
        assert!(ext.gauri_choghadiya_error.is_none());
        assert_eq!(ext.north_choghadiya.day.len(), 8);
        assert_eq!(ext.north_choghadiya.night.len(), 8);
        assert_close(
            ext.north_choghadiya.day[4].start_jd_ut,
            nc.day[4].start_jd_ut,
            1e-12,
        );
        assert!(ext.choghadiya_error.is_none());
        let ext_cur = ext.north_choghadiya_current.expect("extended current");
        assert!(ext_cur.is_day);
        assert_eq!(ext_cur.name, "Char");
        assert_close(ext_cur.start_jd_ut.unwrap(), nc.day[4].start_jd_ut, 1e-12);
    }

    #[test]
    fn exact_rise_set_seed_is_local_midnight() {
        // drik convention: UTC JD of local midnight =
        // gregorian_to_jd(local date) - tz/24.
        // Delhi 1990-01-01 12:34 local (UT 2447892.794444): local
        // midnight UT JD = 2447892.5 - 5.5/24.
        assert_close(
            exact_rise_set_seed_jd_ut(2447892.794444, 5.5),
            2447892.5 - 5.5 / 24.0,
            1e-12,
        );
        // Same local date in the evening (UT 20:00 = local 01:30 next
        // day; UT 2447892.9 = local ~15:06 Jan 1) -> same seed.
        assert_close(
            exact_rise_set_seed_jd_ut(2447892.9, 5.5),
            exact_rise_set_seed_jd_ut(2447892.794444, 5.5),
            1e-12,
        );
        // UTC: JD 2451545.0 is 2000-01-01 12:00 UT -> local midnight
        // JD 2451544.5.
        assert_close(exact_rise_set_seed_jd_ut(2451545.0, 0.0), 2451544.5, 1e-12);
        // Negative offsets: local midnight is after UT midnight.
        assert_close(
            exact_rise_set_seed_jd_ut(2451545.0, -5.0),
            2451544.5 + 5.0 / 24.0,
            1e-12,
        );
    }

    /// Exact Swiss rise/set path vs recorded pyswisseph oracle (opt-in).
    /// Oracle probe (pyswisseph 2.10.03, drik flags 65810 / rsmi
    /// 897/898, seed = gregorian_to_jd(1990-01-01) - 5.5/24 =
    /// 2447892.2708333335, geopos = (77.209, 28.6139, 0.0)):
    ///   sunrise  2447892.5750987516
    ///   sunset   2447893.0007843
    ///   moonrise 2447892.694517851
    ///   moonset  2447893.1777797523
    /// Requires JHORA_EPHE_DIR; run with
    /// `cargo test -p jyotish-panchanga -- --ignored --nocapture`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_exact_rise_set_matches_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let ext = rise_set_exact(&eph, DELHI_JD0, 5.5, 28.6139, 77.209, 0.0).unwrap();
        let cases = [
            ("sunrise", ext.sunrise_jd_ut, 2447892.5750987516),
            ("sunset", ext.sunset_jd_ut, 2447893.0007843),
            ("moonrise", ext.moonrise_jd_ut, 2447892.694517851),
            ("moonset", ext.moonset_jd_ut, 2447893.1777797523),
        ];
        for (label, got, want) in cases {
            let got = got.unwrap_or_else(|| panic!("{label}: exact search returned None"));
            let d_days = (got - want).abs();
            eprintln!("exact {label}: diff {:.1e} day (tol 1e-6)", d_days);
            assert!(d_days <= 1e-6, "{label} off by {d_days} day");
        }
        // Geometric solver deltas at the same instant, for the
        // improvement record (geometric is the stub/generic path).
        let geometric = [
            (
                "sunrise",
                sunrise_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap(),
                ext.sunrise_jd_ut.unwrap(),
            ),
            (
                "sunset",
                sunset_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap(),
                ext.sunset_jd_ut.unwrap(),
            ),
            (
                "moonrise",
                moonrise_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap(),
                ext.moonrise_jd_ut.unwrap(),
            ),
            (
                "moonset",
                moonset_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap(),
                ext.moonset_jd_ut.unwrap(),
            ),
        ];
        for (label, geo, exact) in geometric {
            eprintln!(
                "geometric-vs-exact {label}: {:.2} s",
                (geo - exact).abs() * 86400.0
            );
        }
        // Polar: lat 80 on 1990-12-21 local date -> all four None.
        let polar = rise_set_exact(&eph, DELHI_JD0 + 354.0, 5.5, 80.0, 77.209, 0.0).unwrap();
        assert_eq!(
            polar,
            ExactRiseSet {
                sunrise_jd_ut: None,
                sunset_jd_ut: None,
                moonrise_jd_ut: None,
                moonset_jd_ut: None,
            }
        );
    }

    #[test]
    fn vedic_clock_splits_day_and_night_like_the_hosted_service() {
        // Synthetic local date with midnight 999.5, sunrise 07:00, sunset
        // 19:00 (12h day), next sunrise 07:00 (12h night): equal-day/night
        // ghatis are 2.5 ghatis per hour (PyJHora default vedic_time).
        let midnight = 999.5;
        let sunrise = midnight + 7.0 / 24.0;
        let sunset = midnight + 19.0 / 24.0;
        let next_sunrise = sunrise + 1.0;

        // sunrise + 6h = 13:00: 15 ghatis; day prahar 3, muhurta 8.
        let day = vedic_time_at(sunrise + 0.25, sunrise, sunset, next_sunrise).unwrap();
        assert_eq!((day.ghati, day.vighati, day.vipal), (15, 0, 0));
        assert_eq!(day.prahar_num, 3);
        assert_eq!(day.muhurta_num, 8);
        assert_eq!(day.prahar_name, "aparanha");
        assert_eq!(day.muhurta_name, "vidhi");

        // 2.376h before sunrise: night elapsed from previous sunset
        // (19:00 yesterday -> 7:00 = 12h): 54 ghatis, prahar 8, muhurta 28.
        let pre = vedic_time_at(sunrise - 0.099, sunrise, sunset, next_sunrise).unwrap();
        assert_eq!(pre.ghati, 54);
        assert_eq!(pre.prahar_num, 8);
        assert_eq!(pre.muhurta_num, 28);
        assert_eq!(pre.prahar_name, "ushaa");
        assert_eq!(pre.muhurta_name, "dhyumadadhyuthi");

        // 0.96h after sunset: 32.4 ghatis, night prahar 5, muhurta 17.
        let night = vedic_time_at(sunset + 0.04, sunrise, sunset, next_sunrise).unwrap();
        assert_eq!(night.ghati, 32);
        assert_eq!(night.prahar_num, 5);
        assert_eq!(night.muhurta_num, 17);
        assert_eq!(night.muhurta_name, "ajapaadha");

        assert!(vedic_time_at(sunrise, sunrise, sunset, f64::NAN).is_none());
    }
}
