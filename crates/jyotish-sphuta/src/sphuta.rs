// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sphuta port (`jhora/horoscope/chart/sphuta.py`, iterated by
//! `app/service.py:sphutas_block` over `const.sphuta_list`).
//!
//! Every Python `*_sphuta(dob, tob, place)` recomputes the rasi-chart
//! positions internally, then takes a sum/difference of absolute
//! longitudes modulo 360 (the `_raw` helpers), and finally packs the
//! result with `drik.dasavarga_from_long` into `(sign_idx, deg_in_sign)`.
//! This module mirrors that split: raw longitude arithmetic here, and
//! [`SphutaValue`] packing (`sign` code + `sign_degree` +
//! `longitude_deg = sign*30 + deg`) exactly as `sphutas_block` serialises
//! it (`S.SIGN_CODES[v[0]]`, `v[1] % 30`, `S.longitude_of(...)`).
//!
//! Formulas (raw, mod 360; `G` = Gulika longitude from
//! `drik.gulika_raw`, `L` = lagna, planet IDs as in `jyotish_ephem`):
//!
//! | name         | formula                                   | Python source |
//! |--------------|-------------------------------------------|---------------|
//! | tri          | Moon + L + G                              | `_tri_sphuta_raw` |
//! | chatur       | Sun + tri                                 | `_chatur_sphuta_raw` |
//! | pancha       | Rahu + chatur                             | `_pancha_sphuta_raw` |
//! | prana        | 5*L + G                                   | `_prana_sphuta_raw` |
//! | deha         | 8*Moon + G                                | `_deha_sphuta_raw` |
//! | mrityu       | 7*G + Sun                                 | `_mrityu_sphuta_raw` |
//! | sookshma_tri | prana + deha + mrityu (raw values)        | `sookshma_tri_sphuta` |
//! | beeja        | Sun + Jupiter + Venus                     | `_beeja_sphuta_raw` |
//! | kshetra      | Moon + Jupiter + Mars                     | `_kshetra_sphuta_raw` |
//! | tithi        | Moon - Sun                                | `_tithi_sphuta_raw` |
//! | yoga         | Moon + Sun                                | `_yoga_sphuta_raw(add_yogi_longitude=False)` |
//! | rahu_tithi   | Rahu - Sun                                | `_rahu_tithi_sphuta_raw` |
//! | yogi         | Moon + Sun + 93.33333333333333            | `yogi_sphuta` -> `yoga_sphuta(add_yogi_longitude=True)` |
//! | avayogi      | yogi_raw + 186.66666666666666             | `avayogi_sphuta` |
//!
//! # Gulika (`drik.gulika_raw`)
//!
//! Seven sphutas (tri, chatur, pancha, prana, deha, mrityu, sookshma_tri)
//! need Gulika, which is *not* a planet longitude the ephemeris trait can
//! answer: it is the lagna rising at the start of Saturn's eighth-of-the-
//! day (or night) part (`drik._upagraha_longitude_full`, planet Saturn,
//! part `'begin'`). Routes, in order:
//!
//! 1. `BirthCtx::gulika_deg` — caller-supplied Gulika longitude (the exact
//!    route once the parent workspace integrates a panchanga/drik port).
//! 2. Internal computation from `jd_ut/tz_hours/lat/lon` — a self-contained
//!    sunrise/sunset search (mean GMST, linear Lahiri ayanamsa to convert
//!    the trait's sidereal Sun to tropical RA/declination, geometric
//!    altitude 0° crossings) plus the `jyotish-panchanga` apparent-frame
//!    Lahiri ascendant helper at the part-start instant. Daytime births
//!    (`sunrise <= jd_ut < sunset` on the local date) follow
//!    `_upagraha_longitude_full`'s day-ruler logic in absolute
//!    instants: vaara = civil weekday of the local date (vedic ==
//!    civil after sunrise), part = index of Saturn in
//!    `const.day_rulers[vaara]`, gulika instant = sunrise + part *
//!    (sunset - sunrise)/8.
//!
//!    Night births follow Python's night branches
//!    (`drik.py:1998-2003`) translated to absolute instants: the
//!    part index comes from `const.night_rulers[vedic vaara]`, the
//!    duration is the absolute difference of the adjacent-day
//!    reference float hours (previous sunset hour for pre-dawn
//!    births, next sunrise hour for post-sunset births), and the
//!    evaluated instant is that float hour on the birth calendar
//!    date. This is deliberately *not* the clean sunset-to-next-
//!    sunrise interval: Python's hour-float arithmetic reuses the
//!    birth date and adjacent-day hours (see the internal resolver
//!    docs), and the port mirrors it so night values match the
//!    oracle. Night-internal values carry the same `Approx` tier
//!    as daytime-internal values. `Missing` now means only that
//!    the internal route failed (polar/no-crossing, non-finite
//!    context, or ephemeris failure).
//!
//!    The internal route also assumes the trait's sidereal frame is the
//!    service-default Lahiri (the only frame `BirthCtx` can convert with
//!    the information given); with a different ayanamsa in the ephemeris,
//!    supply `gulika_deg`. The ascendant at the part-start instant uses
//!    `jyotish-panchanga`'s apparent-frame Lahiri helper (measured
//!    <=0.0005 deg vs `drik.ascendant`), so the remaining approximation
//!    is the self-contained sunrise/sunset search: mean-GMST Sun
//!    altitude geometry with a bisection floor of <0.5 s. That residual
//!    is the dominant error (tens of an arcsecond of time-to-ascendant
//!    conversion; measured Gulika/Maandi diffs vs `drik` are <=0.0017
//!    deg on the reference day samples and <=0.0007 deg on night
//!    samples -- see the ignored real-ephemeris tests). This is the
//!    [`GulikaSource::Approx`] tier.
//!
//! 3. Exact-tier APIs on the concrete `SwissEphemeris` backend
//!    ([`gulika_longitude_exact`], [`maandi_longitude_exact`],
//!    [`upagrahas_exact`], [`sphutas_report_exact`]): the same part
//!    arithmetic and apparent ascendant, but the four reference
//!    events come from `swe_rise_trans` (drik's exact flags, via
//!    `jyotish_panchanga::rise_set_exact`) instead of the geometric
//!    search. Measured diffs vs `drik.gulika_raw`/`maandi_raw` are
//!    <=0.0005 deg on the reference samples (max 4.514e-4, Sydney
//!    day; Delhi day 2.0e-5, Mumbai night 1.05e-4, Delhi pre-dawn
//!    8.7e-6). Labeled [`GulikaSource::ExactSwiss`]. The generic
//!    resolver is unchanged and never returns this tier.
//!
//! If neither generic route yields a Gulika, the seven Gulika-dependent
//! sphutas are omitted and named in the returned `skipped` list — never
//! guessed. Likewise a sphuta whose required planet query fails
//! (ephemeris error / non-finite longitude) is skipped by name. The
//! exact APIs instead return `Err` on exact-event failure.
//!
//! The legacy [`sphutas`] does not say which Gulika route was taken; use
//! [`sphutas_report`] for the [`GulikaSource`] label: `Exact` (finite
//! caller-supplied Gulika), `Approx` (internal route, day or night), or
//! `Missing` (neither — the seven sphutas in [`GULIKA_DEPENDENT`]: tri,
//! chatur, pancha, prana, deha, mrityu, sookshma_tri are skipped).
//! Strict-parity callers can either supply a finite `gulika_deg` and
//! check for [`GulikaSource::Exact`], or use the exact APIs and check
//! for [`GulikaSource::ExactSwiss`].
//!
//! [`upagrahas`] exports the two upagrahas the hosted service emits
//! (Gulika and Maandi, in service order Maandi then Gulika) on the
//! same resolver: Gulika is Exact when supplied, Maandi is the
//! ascendant at the middle of Saturn's part from the same internal
//! route (day or night) and is therefore Approx whenever present.
//!
//! # Completeness inventory for `sphuta.py` (186 lines, no classes)
//!
//! Every function in `horoscope/chart/sphuta.py` is accounted for:
//!
//! * Public sphuta functions (service-reachable via
//!   `service.sphutas_block`, service.py:1420-1425, which dispatches
//!   `sphuta.{name}_sphuta` over `const.sphuta_list`,
//!   const.py:763-764): `tri_sphuta` (:43), `chatur_sphuta` (:55),
//!   `pancha_sphuta` (:67), `prana_sphuta` (:79), `deha_sphuta` (:91),
//!   `mrityu_sphuta` (:103), `sookshma_tri_sphuta` (:106),
//!   `beeja_sphuta` (:122), `kshetra_sphuta` (:135),
//!   `tithi_sphuta` (:147), `yoga_sphuta` (:160), `yogi_sphuta`
//!   (:163), `avayogi_sphuta` (:166), `rahu_tithi_sphuta` (:180).
//!   All fourteen are ported as entries of [`sphutas`] /
//!   [`sphutas_report`] keyed by the same names ([`SPHUTA_LIST`]),
//!   packed by [`SphutaValue::from_longitude`] exactly as
//!   `dasavarga_from_long` + `sphutas_block` pack them.
//! * Private `_raw` helpers (`_tri_sphuta_raw` :33,
//!   `_chatur_sphuta_raw` :46, `_pancha_sphuta_raw` :58,
//!   `_prana_sphuta_raw` :70, `_deha_sphuta_raw` :82,
//!   `_mrityu_sphuta_raw` :94, `_beeja_sphuta_raw` :112,
//!   `_kshetra_sphuta_raw` :125, `_tithi_sphuta_raw` :138,
//!   `_yoga_sphuta_raw` :150, `_rahu_tithi_sphuta_raw` :171):
//!   internal helpers, ported as the inline `sum2`/`sum3`/`diff`/
//!   `mul_add` arithmetic inside [`sphutas_report`], including the
//!   `yoga_sphuta(add_yogi_longitude)` offset (93.33333333333333,
//!   exercised via the `yogi` entry) and avayogi's further
//!   186.66666666666666. `sookshma_tri_sphuta` has no `_raw`
//!   sibling in Python; it sums the prana/deha/mrityu raws, as here.
//! * `__main__` demo (:183-213): GUI-text-only (formatted yogi/
//!   avayogi strings plus nakshatra-lord and sahayogi house-owner
//!   lines). The sahayogi calculation is owned by jyotish-yogas
//!   (`ava_saha_yoga_info`); no structured sphuta calculation is
//!   unique to the demo.
//!
//! Adjacent code that is *not* in sphuta.py and not ported here:
//! `charts.sphuta_longitudes` / `sphuta_longitudes_mixed_chart`
//! (charts.py:2399,2418) only re-project these same fourteen rasi
//! sphutas into vargas; its sole caller is the GUI info aggregator
//! (horoscope/info.py:750) and it is not service-reachable (the
//! service sphuta block is rasi-only). `horoscope/main.py`
//! `_get_sphuta` (:990) / `get_sphutas_for_chart` (:1621) are GUI
//! text menus (and pass divisional kwargs this sphuta.py does not
//! accept). Drik special lagnas (bhava/hora/ghati/vighati,
//! drik.py:2057+) and the Kaala/Mrityu/Artha/Yama Ghantaka upagraha
//! lambdas (drik.py:1905-1969) live in drik.py, not sphuta.py; the
//! service emits only Gulika/Maandi from that family (ported via
//! [`upagrahas`]). Tajaka sahams (horoscope/transit/saham.py) do
//! not reference sphuta at all. Finally, every sphuta.py function
//! accepts `dhasa_progression_correction` (default 0.0); the hosted
//! service never sets it (`sphutas_block` calls `fn(dob, tob,
//! place)`), so the port covers the correction=0 behaviour only
//! and nonzero dasha-progression corrections (a GUI threading
//! feature in info.py/charts.py) are a documented omission.

use std::collections::BTreeMap;

use jyotish_core::{nakshatra_pada, sign_of_longitude, NAKSHATRA_NAMES, SIGN_CODES};
use jyotish_ephem::Ephemeris;

/// `const.sphuta_list` verbatim (including the continuation line):
/// `["tri","chatur","pancha","prana","deha","mrityu","sookshma_tri",
///   "beeja","kshetra","tithi","yoga","rahu_tithi","yogi","avayogi"]`.
pub const SPHUTA_LIST: [&str; 14] = [
    "tri",
    "chatur",
    "pancha",
    "prana",
    "deha",
    "mrityu",
    "sookshma_tri",
    "beeja",
    "kshetra",
    "tithi",
    "yoga",
    "rahu_tithi",
    "yogi",
    "avayogi",
];

/// Sphutas that need the Gulika longitude (see module docs): `tri`,
/// `chatur`, `pancha`, `prana`, `deha`, `mrityu`, `sookshma_tri`.
/// When [`sphutas_report`] returns [`GulikaSource::Missing`], exactly
/// these seven are absent from the values and named in `skipped` for
/// Gulika reasons (they may additionally be absent for other reasons,
/// e.g. a failed planet query, under any source).
pub const GULIKA_DEPENDENT: [&str; 7] = [
    "tri",
    "chatur",
    "pancha",
    "prana",
    "deha",
    "mrityu",
    "sookshma_tri",
];

/// One packed sphuta value, mirroring `service.sphutas_block` output:
/// `{"sign": sc, "sign_degree": deg % 30, "longitude_deg": sign*30+deg}`.
#[derive(Debug, Clone, PartialEq)]
pub struct SphutaValue {
    /// Two-letter sign code from `jyotish_core::SIGN_CODES` ("Ar".."Pi").
    pub sign: String,
    /// Degree within `sign`, 0..30.
    pub sign_degree: f64,
    /// Absolute longitude, 0..360 (`sign_idx * 30 + sign_degree`).
    pub longitude_deg: f64,
}

impl SphutaValue {
    /// Pack an absolute longitude the way `dasavarga_from_long` +
    /// `sphutas_block` do.
    pub fn from_longitude(longitude_deg: f64) -> Self {
        let longitude_deg = longitude_deg.rem_euclid(360.0);
        let (sign_idx, sign_degree) = sign_of_longitude(longitude_deg);
        SphutaValue {
            sign: SIGN_CODES[sign_idx].to_string(),
            sign_degree,
            longitude_deg: sign_idx as f64 * 30.0 + sign_degree,
        }
    }
}

/// Birth instant + place + lagna: the `(dob, tob, place)` equivalents the
/// Python sphuta functions take, plus what the trait cannot answer.
///
/// * `jd_ut` — birth instant as a UT Julian day (`jd_local - tz/24` in
///   service terms). Planet longitudes are queried at this instant only
///   (no speeds are needed by any sphuta formula; Gulika's sunrise search
///   additionally queries the Sun around this day).
/// * `tz_hours` / `lat` / `lon` — place (`drik.Place`): timezone offset in
///   hours, latitude and geographic longitude (east positive), used only
///   for the internal Gulika route (local date, sunrise/sunset, vaara,
///   ascendant).
/// * `lagna_deg` — sidereal lagna longitude, 0..360, in the same frame as
///   the ephemeris (the trait has no ascendant query).
/// * `gulika_deg` — optional caller-supplied Gulika longitude
///   (`drik.gulika_raw` equivalent), 0..360. When `Some(finite)`, it is
///   used verbatim (wrapped mod 360) and the internal sunrise route is
///   not taken ([`GulikaSource::Exact`]). `None` _and_ `Some(non-finite)`
///   (NaN/infinity) are treated identically as "not supplied": Gulika is
///   computed internally (day or night route; see module docs), and
///   the Gulika-dependent sphutas are skipped only if that internal
///   route fails ([`GulikaSource::Missing`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BirthCtx {
    pub jd_ut: f64,
    pub tz_hours: f64,
    pub lat: f64,
    pub lon: f64,
    pub lagna_deg: f64,
    pub gulika_deg: Option<f64>,
}

impl BirthCtx {
    /// Context without a supplied Gulika (internal day/night computation).
    pub fn new(jd_ut: f64, tz_hours: f64, lat: f64, lon: f64, lagna_deg: f64) -> Self {
        BirthCtx {
            jd_ut,
            tz_hours,
            lat,
            lon,
            lagna_deg,
            gulika_deg: None,
        }
    }

    /// Context with a caller-supplied Gulika longitude.
    ///
    /// The value is stored as `Some(gulika_deg)` without validation,
    /// wrapping, or panicking. At computation time a *finite* value is
    /// used verbatim (wrapped) with [`GulikaSource::Exact`], whereas a
    /// *non-finite* value (NaN/infinity) is treated as absent and falls
    /// back to the internal route -- [`GulikaSource::Approx`] when it
    /// succeeds (day or night), [`GulikaSource::Missing`] only when it
    /// fails (see [`sphutas_report`]).
    /// Callers needing strict parity must pass a finite `gulika_deg`.
    pub fn with_gulika(
        jd_ut: f64,
        tz_hours: f64,
        lat: f64,
        lon: f64,
        lagna_deg: f64,
        gulika_deg: f64,
    ) -> Self {
        BirthCtx {
            jd_ut,
            tz_hours,
            lat,
            lon,
            lagna_deg,
            gulika_deg: Some(gulika_deg),
        }
    }
}

/// Provenance of the Gulika longitude behind a [`sphutas_report`] result.
///
/// The seven Gulika-dependent sphutas ([`GULIKA_DEPENDENT`]: `tri`,
/// `chatur`, `pancha`, `prana`, `deha`, `mrityu`, `sookshma_tri`) are
/// only as exact as this source. The legacy [`sphutas`] keeps its
/// historical signature and discards this label; callers that need to
/// distinguish the routes should use [`sphutas_report`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GulikaSource {
    /// A finite caller-supplied `BirthCtx::gulika_deg` was used
    /// verbatim (wrapped mod 360); the internal route was not taken.
    /// Provenance is the caller's (assumed oracle-grade), so this
    /// variant makes no accuracy claim of its own.
    Exact,
    /// No finite Gulika was supplied; the crate computed one through
    /// its exact-tier Swiss route ([`gulika_longitude_exact`],
    /// [`upagrahas_exact`], [`sphutas_report_exact`]):
    /// `swe_rise_trans` reference events (drik's Hindu-rising flags)
    /// plus the apparent-frame Lahiri ascendant. Parity-grade:
    /// measured diffs vs `drik.gulika_raw` / `drik.maandi_raw` on the
    /// reference samples are <=0.0005 deg (max 4.514e-4, Sydney
    /// day; Delhi day 2.0e-5, Mumbai night 1.05e-4, Delhi pre-dawn
    /// 8.7e-6) -- see the ignored real-ephemeris exact test.
    /// Distinct from [`Exact`] (caller-supplied, provenance outside
    /// this crate) and from [`Approx`] (generic geometric sunrise
    /// solver).
    ExactSwiss,
    /// No finite Gulika was supplied, and the crate's internal route
    /// (daytime or night; apparent-frame Lahiri ascendant at the
    /// part-start instant plus the self-contained geometric
    /// sunrise/sunset search -- see module docs) produced one. The
    /// Gulika-dependent sphutas are present, but their values carry
    /// that approximation: measured Gulika diffs vs `drik.gulika_raw`
    /// are <=0.0017 deg on the reference day samples and <=0.0007 deg
    /// on night samples (see `gulika_longitude` docs).
    Approx,
    /// No finite Gulika was supplied and the internal route failed
    /// (polar/no-crossing case, non-finite context fields, or an
    /// ephemeris failure in the sunrise/sunset search). The seven
    /// Gulika-dependent sphutas are absent from the values and named
    /// in `skipped`; the other seven are unaffected. Night births
    /// alone no longer land here: the internal night route mirrors
    /// Python's night_rulers hour-float logic (see module docs).
    Missing,
}

/// Return shape of [`sphutas_report`] and [`sphutas_report_exact`]:
/// `(values keyed by sphuta name, skipped names in [`SPHUTA_LIST`]
/// order, provenance of the Gulika used)`.
pub type SphutaReport = (BTreeMap<String, SphutaValue>, Vec<String>, GulikaSource);

/// Compute every sphuta in [`SPHUTA_LIST`] that its inputs allow.
///
/// Returns `(values, skipped)`: `values` keyed by sphuta name (the
/// `const.sphuta_list` names, e.g. `"tri"`, `"beeja"`), and `skipped`
/// naming, in list order, the sphutas that could not be computed
/// correctly (missing/failed planet longitude, or no Gulika while a
/// Gulika-dependent sphuta needs one). Skipped sphutas are absent from
/// `values` — never approximated.
///
/// Iteration order: `values` is a [`BTreeMap`], so it iterates in
/// lexical (byte) order of the sphuta names — *not* [`SPHUTA_LIST`]
/// order. `skipped`, by contrast, is in [`SPHUTA_LIST`] order. Look
/// values up by key rather than by position.
///
/// This legacy entry point discards the [`GulikaSource`] label; it is
/// exactly [`sphutas_report`] without the source. Prefer
/// [`sphutas_report`] when the caller must distinguish an exact
/// supplied Gulika from the internal approximation (day or night
/// route; or its absence when the internal route fails).
pub fn sphutas<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
) -> (BTreeMap<String, SphutaValue>, Vec<String>) {
    let (values, skipped, _source) = sphutas_report(eph, ctx);
    (values, skipped)
}

/// [`sphutas`] plus the [`GulikaSource`] of the Gulika it used.
///
/// Returns `(values, skipped, source)` with the same value/skipped
/// semantics and iteration-order notes as [`sphutas`]. `source` is:
///
/// * [`GulikaSource::Exact`] — a finite caller-supplied
///   `BirthCtx::gulika_deg` was used; callers needing strict parity
///   must supply one and check for this variant.
/// * [`GulikaSource::Approx`] -- the internal Gulika route was used
///   (daytime or night; see module docs for its approximations); the seven
///   Gulika-dependent sphutas ([`GULIKA_DEPENDENT`]) are present but
///   approximate.
/// * [`GulikaSource::Missing`] — no Gulika was available; the seven
///   Gulika-dependent sphutas are absent from `values` and named in
///   `skipped`.
///
/// `sphutas_report` itself never returns [`GulikaSource::ExactSwiss`];
/// [`sphutas_report_exact`] does.
pub fn sphutas_report<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> SphutaReport {
    let (gulika, source) = resolve_gulika(eph, ctx);
    sphutas_report_with_gulika(eph, ctx, gulika, source)
}

/// Exact-tier [`sphutas_report`] on the concrete Swiss backend:
/// computes Gulika through the exact `swe_rise_trans` event path
/// (`swe_rise_trans` with drik's Hindu-rising flags via
/// [`jyotish_panchanga::rise_set_exact`] and the adjacent-day
/// previous-sunset / next-sunrise calls) plus the apparent-frame
/// Lahiri ascendant, then runs the identical sphuta arithmetic.
/// Returns the same `(values, skipped, source)` shape with
/// `source == GulikaSource::ExactSwiss`; dependent sphuta accuracy is
/// the exact Gulika error amplified by each formula's Gulika
/// coefficient (9x for `sookshma_tri`; measured max 4.063e-3 deg on
/// the reference samples, non-dependent sphutas unchanged at the
/// vector precision).
///
/// Errors when the exact reference events are unavailable (polar
/// circumpolar cases) or the backend rise/set search fails; unlike
/// the generic [`sphutas_report`] there is no `Missing` fallback,
/// because the caller explicitly opted into the exact tier. Use the
/// generic entry point when graceful degradation is preferred.
pub fn sphutas_report_exact<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Result<SphutaReport, String> {
    let gulika = gulika_longitude_exact(eph, ctx)?;
    Ok(sphutas_report_with_gulika(
        eph,
        ctx,
        Some(gulika),
        GulikaSource::ExactSwiss,
    ))
}

/// Shared sphuta assembly given an already-resolved Gulika value and
/// its source label (used by the generic and exact entry points).
fn sphutas_report_with_gulika<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
    gulika: Option<f64>,
    gulika_source: GulikaSource,
) -> (BTreeMap<String, SphutaValue>, Vec<String>, GulikaSource) {
    let gulika = gulika.map(|g| g.rem_euclid(360.0));
    // Planet IDs: 0=Sun, 1=Moon, 2=Mars, 4=Jupiter, 5=Venus, 7=Rahu.
    let sun = planet_lon(eph, ctx.jd_ut, 0);
    let moon = planet_lon(eph, ctx.jd_ut, 1);
    let mars = planet_lon(eph, ctx.jd_ut, 2);
    let jupiter = planet_lon(eph, ctx.jd_ut, 4);
    let venus = planet_lon(eph, ctx.jd_ut, 5);
    let rahu = planet_lon(eph, ctx.jd_ut, 7);
    let lagna = if ctx.lagna_deg.is_finite() {
        Some(ctx.lagna_deg.rem_euclid(360.0))
    } else {
        None
    };

    // Raw longitudes (mod 360), mirroring sphuta.py's `_raw` helpers.
    let tri = sum3(moon, lagna, gulika);
    let chatur = sum2(sun, tri);
    let pancha = sum2(rahu, chatur);
    let prana = mul_add(lagna, 5.0, gulika);
    let deha = mul_add(moon, 8.0, gulika);
    let mrityu = mul_add(gulika, 7.0, sun);
    let sookshma_tri = sum3(prana, deha, mrityu);
    let beeja = sum3(sun, jupiter, venus);
    let kshetra = sum3(moon, jupiter, mars);
    let tithi = diff(moon, sun);
    let yoga = sum2(moon, sun);
    let rahu_tithi = diff(rahu, sun);
    // `yoga_sphuta(add_yogi_longitude=True)` adds 93.333...; `avayogi`
    // then adds a further 186.666... to that raw yogi value.
    let yogi = yoga.map(|y| (y + 93.33333333333333).rem_euclid(360.0));
    let avayogi = yogi.map(|y| (y + 186.66666666666666).rem_euclid(360.0));

    let raw: [(&str, Option<f64>); 14] = [
        ("tri", tri),
        ("chatur", chatur),
        ("pancha", pancha),
        ("prana", prana),
        ("deha", deha),
        ("mrityu", mrityu),
        ("sookshma_tri", sookshma_tri),
        ("beeja", beeja),
        ("kshetra", kshetra),
        ("tithi", tithi),
        ("yoga", yoga),
        ("rahu_tithi", rahu_tithi),
        ("yogi", yogi),
        ("avayogi", avayogi),
    ];

    let mut values = BTreeMap::new();
    let mut skipped = Vec::new();
    for (name, lon) in SPHUTA_LIST.iter().zip(raw.iter()) {
        debug_assert_eq!(*name, lon.0);
        match lon.1 {
            Some(l) if l.is_finite() => {
                values.insert(name.to_string(), SphutaValue::from_longitude(l));
            }
            _ => skipped.push(name.to_string()),
        }
    }
    (values, skipped, gulika_source)
}

/// Resolve the Gulika longitude and its [`GulikaSource`]: a finite
/// supplied value wins (`Exact`); otherwise the internal route
/// (`Approx` when it yields a value, `Missing` when it declines/fails).
/// A non-finite supplied value counts as absent (see
/// [`BirthCtx::with_gulika`]).
fn resolve_gulika<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> (Option<f64>, GulikaSource) {
    if let Some(g) = ctx.gulika_deg.filter(|g| g.is_finite()) {
        (Some(g.rem_euclid(360.0)), GulikaSource::Exact)
    } else if let Some(g) = gulika_internal(eph, ctx) {
        (Some(g.rem_euclid(360.0)), GulikaSource::Approx)
    } else {
        (None, GulikaSource::Missing)
    }
}

/// Gulika longitude (0..360) from this crate's internal route,
/// mirroring `drik.gulika_longitude` / `drik.gulika_raw` semantics:
/// the ascendant at the beginning of Saturn's eighth-part of the
/// day (day rulers) or night (night rulers with Python's
/// adjacent-day float-hour branches; see `internal_upagraha_info`
/// and the module docs). Only `ctx.jd_ut`, `ctx.tz_hours`,
/// `ctx.lat`, and `ctx.lon` are consulted (plus trait Sun queries
/// for the sunrise/sunset search); `ctx.lagna_deg` and any supplied
/// `ctx.gulika_deg` are ignored.
///
/// Tier -- read this before using the value as "exact": this is
/// internal-route accuracy (the same tier as
/// `GulikaSource::Approx`), NOT Swiss-oracle exactness. Measured
/// against `drik.gulika_raw` (py -3.11, Swiss rise_trans) after the
/// apparent-frame ascendant upgrade the diffs are: Delhi daytime
/// 0.0015 deg, Mumbai night 0.00018 deg, Sydney daytime 0.0012 deg,
/// Delhi pre-dawn 0.00062 deg (see the ignored real-ephemeris
/// test) -- within 0.002 deg (night samples within 0.0007 deg) but
/// still outside the 0.001 deg gate met by the supplied-oracle
/// Gulika path. The residual is dominated by the sunrise/sunset
/// search's time error (mean-GMST altitude geometry, ~0.3-0.4 s),
/// not by the ascendant formula. The `gulika_longitude` name
/// mirrors the drik function for API discoverability;
/// [`gulika_longitude_internal`] is the identical computation
/// under an explicitly internal-tier name. Prefer the internal
/// name when tier clarity matters more than drik-mirror naming.
///
/// Caveat for `BirthCtx::with_gulika` callers: sphutas_report
/// labels any finite supplied Gulika `GulikaSource::Exact`
/// (supplied-route semantics cannot distinguish provenance), so
/// feeding this function's result through `with_gulika` upgrades
/// the label without upgrading the accuracy. Strict-parity
/// callers should supply a Swiss-oracle Gulika for Exact claims
/// and treat this function's output as Approx-grade.
///
/// Errors when the internal route fails (polar/no-crossing,
/// non-finite context fields, or ephemeris failure).
pub fn gulika_longitude<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Result<f64, String> {
    gulika_longitude_internal(eph, ctx)
}

/// Internal-tier Gulika longitude: identical computation and
/// accuracy tier as [`gulika_longitude`] (see its docs), named to
/// make the Approx-grade provenance explicit at the call site.
pub fn gulika_longitude_internal<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Result<f64, String> {
    gulika_internal(eph, ctx).ok_or_else(|| {
        format!(
            "internal Gulika route failed for jd_ut {}, lat {}, lon {}, tz {} \
             (no sunrise/sunset crossing, polar case, non-finite field, or ephemeris failure)",
            ctx.jd_ut, ctx.lat, ctx.lon, ctx.tz_hours
        )
    })
}

/// Exact-tier Gulika longitude on the concrete Swiss backend:
/// ascendant at the beginning of Saturn's part, with the four
/// reference events taken from `swe_rise_trans` (drik's Hindu-rising
/// flags) instead of the generic geometric sunrise solver. Uses the
/// same part arithmetic (identical hour-float day/night branches) and
/// the apparent-frame Lahiri ascendant. This is the parity-grade
/// entry point: measured against `drik.gulika_raw` the diffs are
/// Delhi day 2.0e-5, Mumbai night 1.05e-4, Sydney day 4.51e-4,
/// Delhi pre-dawn 8.7e-6 deg (max <=0.0005; see the ignored
/// real-ephemeris exact test), unlike the generic
/// [`gulika_longitude`] Approx tier.
///
/// `ctx.gulika_deg` is ignored (this function always computes).
/// Errors when the exact events are unavailable (polar) or the
/// backend rise/set search fails.
pub fn gulika_longitude_exact<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Result<f64, String> {
    let info = exact_upagraha_info(eph, ctx)?;
    Ok(ascendant_apparent_deg(
        eph,
        info.part_start_jd_ut,
        ctx.lat,
        ctx.lon,
    ))
}

/// Exact-tier Maandi longitude on the concrete Swiss backend: the
/// ascendant at the middle of Saturn's part
/// (`part_start + 0.5 * part_duration`, `drik.maandi_longitude`).
/// Same events/accuracy tier as [`gulika_longitude_exact`]; the
/// generic [`upagrahas`] equivalent is the Approx-tier internal
/// route. Errors when the exact events are unavailable (polar) or
/// the backend rise/set search fails.
pub fn maandi_longitude_exact<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Result<f64, String> {
    let info = exact_upagraha_info(eph, ctx)?;
    Ok(ascendant_apparent_deg(
        eph,
        info.part_start_jd_ut + 0.5 * info.part_duration_days,
        ctx.lat,
        ctx.lon,
    ))
}

/// One upagraha value, mirroring one entry of the hosted service
/// `chart_core` upagrahas dict (`app/service.py:242-250`): sign code,
/// degree within the sign, absolute longitude, nakshatra name and
/// pada, and whole-sign house from lagna. The extra `source` field
/// is this crate's GulikaSource label (see [`upagrahas`]).
#[derive(Debug, Clone, PartialEq)]
pub struct UpagrahaValue {
    /// Service key: `"Maandi"` or `"Gulika"`.
    pub name: &'static str,
    /// Two-letter sign code from `jyotish_core::SIGN_CODES`.
    pub sign: String,
    /// Degree within `sign`, 0..30.
    pub sign_degree: f64,
    /// Absolute longitude, 0..360.
    pub longitude_deg: f64,
    /// Nakshatra name (`jyotish_core::NAKSHATRA_NAMES`).
    pub nakshatra: &'static str,
    /// Nakshatra pada, 1..=4.
    pub nakshatra_pada: u8,
    /// Whole-sign house from lagna, 1..=12; `None` when
    /// `BirthCtx::lagna_deg` is non-finite.
    pub house: Option<u8>,
    /// Provenance of this entry's longitude: `Approx` from the
    /// generic [`upagrahas`] route (Gulika may be `Exact` there when
    /// caller-supplied; Maandi is always `Approx` on that route), and
    /// `ExactSwiss` from the exact-tier [`upagrahas_exact`] route.
    pub source: GulikaSource,
}

impl UpagrahaValue {
    /// Pack an absolute longitude as the service does
    /// (`sign`, `sign_degree`, `longitude_deg`, nakshatra/pada,
    /// house from lagna).
    pub fn from_longitude(
        name: &'static str,
        longitude_deg: f64,
        lagna_sign_idx: Option<usize>,
        source: GulikaSource,
    ) -> Self {
        let longitude_deg = longitude_deg.rem_euclid(360.0);
        let (sign_idx, sign_degree) = sign_of_longitude(longitude_deg);
        let (nak_idx, pada) = nakshatra_pada(longitude_deg);
        let house = lagna_sign_idx.map(|lagna| ((sign_idx + 12 - (lagna % 12)) % 12 + 1) as u8);
        UpagrahaValue {
            name,
            sign: SIGN_CODES[sign_idx].to_string(),
            sign_degree,
            longitude_deg: sign_idx as f64 * 30.0 + sign_degree,
            nakshatra: NAKSHATRA_NAMES[nak_idx],
            nakshatra_pada: pada,
            house,
            source,
        }
    }
}

/// Upagraha positions for the hosted service's chart output: exactly
/// Maandi and Gulika, in service insertion order (Maandi first,
/// `app/service.py:242`), each omitted independently when it cannot
/// be computed -- mirroring the service, which swallows per-upagraha
/// errors and simply leaves the key out (`service.py:251-252`).
/// An empty vec is returned when neither is available; this
/// function does not currently return `Err` (all failure modes
/// degrade to omission, as in the service). The `Result` signature
/// is kept for parity with the service-facing API shape.
///
/// Provenance (source labeling, inherited Approx where noted):
/// * Gulika is the *beginning* of Saturn's eighth-of-the-day part
///   (`drik.gulika_longitude`, part `'begin'`). It reuses the exact
///   same resolver as [`sphutas_report`]: a finite supplied
///   `BirthCtx::gulika_deg` gives `GulikaSource::Exact`; otherwise
///   the internal route (day or night) gives `Approx`; otherwise
///   the entry is omitted.
/// * Maandi is the *middle* of Saturn's part
///   (`drik.maandi_longitude`, part `'middle'`,
///   `drik.py:1941-1945`): ascendant at
///   `part_start + 0.5 * part_duration`. `BirthCtx` carries no
///   supplied Maandi longitude, so Maandi comes only from the same
///   internal route and is labeled `Approx` whenever present --
///   including when Gulika itself is `Exact`.
///
/// Night births: the internal route mirrors Python's night
/// branches (`drik.py:1998-2003`) in absolute instants --
/// `night_rulers[vedic vaara]` part index, adjacent-day reference
/// float hours (previous sunset for pre-dawn, next sunrise for
/// post-sunset), evaluated as a float hour on the birth calendar
/// date. See the module docs and the internal resolver docs for
/// the exact branch formulas. Maandi is therefore present at
/// night (Approx) whenever the sunrise/sunset searches succeed;
/// entries are omitted only on solver failure (polar/no-crossing,
/// non-finite context, ephemeris failure).
/// The other drik upagrahas (Kaala, Mrityu, Artha Praharaka,
/// Yama Ghantaka; `drik.py:1905-1969`) are not emitted by the
/// service chart output and are not included here.
///
/// Inputs mirror the service chart core honestly: the birth
/// instant/place/lagna come from `ctx` (`jd_ut`, `tz_hours`, `lat`,
/// `lon`, `lagna_deg`; lagna only sets the house field), and planet
/// longitudes are queried only through the ephemeris trait (Sun, for
/// the internal sunrise search). No sunrise is fabricated beyond
/// the existing internal Gulika route.
pub fn upagrahas<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Result<Vec<UpagrahaValue>, String> {
    let lagna_sign_idx = if ctx.lagna_deg.is_finite() {
        Some(sign_of_longitude(ctx.lagna_deg).0)
    } else {
        None
    };
    let mut out = Vec::with_capacity(2);
    if let Some(maandi) = maandi_internal(eph, ctx) {
        out.push(UpagrahaValue::from_longitude(
            "Maandi",
            maandi,
            lagna_sign_idx,
            GulikaSource::Approx,
        ));
    }
    let (gulika, source) = resolve_gulika(eph, ctx);
    if let Some(gulika) = gulika {
        out.push(UpagrahaValue::from_longitude(
            "Gulika",
            gulika,
            lagna_sign_idx,
            source,
        ));
    }
    Ok(out)
}

/// Exact-tier [`upagrahas`] on the concrete Swiss backend: Maandi and
/// Gulika in service order, both computed from the `swe_rise_trans`
/// reference events (drik's Hindu-rising flags; elevation 0.0, inert
/// under those flags) via the shared hour-float part arithmetic and
/// the apparent-frame Lahiri ascendant. Both entries carry
/// [`GulikaSource::ExactSwiss`]; measured diffs vs
/// `drik.gulika_raw` / `drik.maandi_raw` are Delhi day 2.0e-5,
/// Mumbai night 1.05e-4, Sydney day 4.51e-4, Delhi pre-dawn 8.7e-6
/// deg (max <=0.0005; see the ignored real-ephemeris exact test).
///
/// Unlike [`upagrahas`] (generic geometric route, per-entry omission,
/// never errors), this entry point errors when the exact reference
/// events are unavailable (polar circumpolar cases) or the backend
/// rise/set search fails: the caller explicitly opted into the exact
/// tier.
///
/// `BirthCtx::gulika_deg` is ignored here -- this function always
/// computes; use [`upagrahas`] or [`sphutas_report`] when a
/// caller-supplied Gulika should win.
pub fn upagrahas_exact<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
) -> Result<Vec<UpagrahaValue>, String> {
    let lagna_sign_idx = if ctx.lagna_deg.is_finite() {
        Some(sign_of_longitude(ctx.lagna_deg).0)
    } else {
        None
    };
    let info = exact_upagraha_info(eph, ctx)?;
    let maandi = ascendant_apparent_deg(
        eph,
        info.part_start_jd_ut + 0.5 * info.part_duration_days,
        ctx.lat,
        ctx.lon,
    );
    let gulika = ascendant_apparent_deg(eph, info.part_start_jd_ut, ctx.lat, ctx.lon);
    Ok(vec![
        UpagrahaValue::from_longitude("Maandi", maandi, lagna_sign_idx, GulikaSource::ExactSwiss),
        UpagrahaValue::from_longitude("Gulika", gulika, lagna_sign_idx, GulikaSource::ExactSwiss),
    ])
}

/// Which instant inside a day/night ruler's eighth-part is used for
/// the upagraha ascendant: `Begin` (Gulika) or `Middle` (Kaala,
/// Mrityu, Artha Praharaka, Yama Ghantaka, Maandi).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpagrahaPart {
    Begin,
    Middle,
}

/// Exact-tier longitude of one day/night-ruler upagraha, mirroring
/// `drik._upagraha_longitude_full(dob, tob, place, planet_index,
/// upagraha_part)` in the backend's own ayanamsa frame. `planet_id`
/// follows the engine convention (0=Sun, 2=Mars, 3=Mercury,
/// 4=Jupiter, 6=Saturn); the ruler's part on the birth day/night
/// selects the instant whose sidereal ascendant is the upagraha.
pub fn upagraha_longitude_exact<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
    planet_id: u8,
    part: UpagrahaPart,
) -> Result<f64, String> {
    let pid = i32::from(planet_id);
    if !(0..=6).contains(&pid) {
        return Err(format!(
            "upagraha_longitude_exact: planet_id must be 0..=6, got {planet_id}"
        ));
    }
    let info = exact_upagraha_info_for(eph, ctx, pid)?;
    let jd = match part {
        UpagrahaPart::Begin => info.part_start_jd_ut,
        UpagrahaPart::Middle => info.part_start_jd_ut + 0.5 * info.part_duration_days,
    };
    Ok(ascendant_apparent_deg(eph, jd, ctx.lat, ctx.lon))
}

/// All six drik upagrahas in Python `const._other_upagraha_list`
/// order (`kaala`, `mrityu`, `artha_prabhakara`, `yama`, `gulika`,
/// `maandi`) at the exact Swiss tier, with the Python display names
/// and their ruling planet ids in [`UpagrahaValue::name`] order:
/// `Kaala` (Sun middle), `Mrityu` (Mars middle), `Artha Praharaka`
/// (Mercury middle), `Yama Ghantaka` (Jupiter middle), `Gulika`
/// (Saturn begin), `Maandi` (Saturn middle).
pub fn drik_upagrahas_exact<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
) -> Result<Vec<UpagrahaValue>, String> {
    let lagna_sign_idx = if ctx.lagna_deg.is_finite() {
        Some(sign_of_longitude(ctx.lagna_deg).0)
    } else {
        None
    };
    let specs: [(&'static str, u8, UpagrahaPart); 6] = [
        ("Kaala", 0, UpagrahaPart::Middle),
        ("Mrityu", 2, UpagrahaPart::Middle),
        ("Artha Praharaka", 3, UpagrahaPart::Middle),
        ("Yama Ghantaka", 4, UpagrahaPart::Middle),
        ("Gulika", 6, UpagrahaPart::Begin),
        ("Maandi", 6, UpagrahaPart::Middle),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (name, planet, part) in specs {
        let lon = upagraha_longitude_exact(eph, ctx, planet, part)?;
        out.push(UpagrahaValue::from_longitude(
            name,
            lon,
            lagna_sign_idx,
            GulikaSource::ExactSwiss,
        ));
    }
    Ok(out)
}

/// Solar (Sun-derived) upagraha longitudes, mirroring
/// `drik.solar_upagraha_longitudes` with the default
/// `const.vyatipada_calculation_method == 1`:
/// `dhuma = sun + 133?20'`, `vyatipaata = 360 - dhuma`,
/// `parivesha = vyatipaata + 180?`, `indrachaapa = 360 - parivesha`,
/// `upaketu = sun - 30?`. `method = 2` gives the alternate
/// `vyatipaata = dhuma + 53?40'` branch. Returns `(name, longitude)`
/// pairs in Python `const._solar_upagraha_list` order.
pub fn solar_upagraha_longitudes(
    sun_longitude_deg: f64,
    vyatipada_method: u8,
) -> Vec<(&'static str, f64)> {
    let sun = sun_longitude_deg.rem_euclid(360.0);
    let dhuma = (sun + 133.0 + 20.0 / 60.0).rem_euclid(360.0);
    let vyatipaata = if vyatipada_method == 1 {
        (360.0 - dhuma).rem_euclid(360.0)
    } else {
        (dhuma + 53.0 + 2.0 / 3.0).rem_euclid(360.0)
    };
    let parivesha = (vyatipaata + 180.0).rem_euclid(360.0);
    let indrachaapa = (360.0 - parivesha).rem_euclid(360.0);
    let upaketu = (sun - 30.0).rem_euclid(360.0);
    vec![
        ("Dhuma", dhuma),
        ("Vyatipaata", vyatipaata),
        ("Parivesha", parivesha),
        ("Indrachaapa", indrachaapa),
        ("Upaketu", upaketu),
    ]
}

fn planet_lon<E: Ephemeris>(eph: &E, jd_ut: f64, planet: u8) -> Option<f64> {
    eph.planet_longitude(jd_ut, planet)
        .ok()
        .filter(|l| l.is_finite())
        .map(|l| l.rem_euclid(360.0))
}

fn sum2(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a + b).rem_euclid(360.0)),
        _ => None,
    }
}

fn sum3(a: Option<f64>, b: Option<f64>, c: Option<f64>) -> Option<f64> {
    match (a, b, c) {
        (Some(a), Some(b), Some(c)) => Some((a + b + c).rem_euclid(360.0)),
        _ => None,
    }
}

fn diff(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a - b).rem_euclid(360.0)),
        _ => None,
    }
}

fn mul_add(a: Option<f64>, k: f64, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a * k + b).rem_euclid(360.0)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Internal Gulika route (daytime and night births; Lahiri frame).
// Self-contained sunrise/sunset search with the same documented
// approximations as the sibling `jyotish-panchanga` crate: mean GMST,
// linear Lahiri ayanamsa, Sun RA/declination from ecliptic longitude at
// constant J2000 obliquity, geometric (disc-centre, unrefracted)
// horizon = altitude 0. The ascendant at the part-start instant is NOT
// computed here: it uses `jyotish-panchanga`'s apparent-frame helper
// (`ascendant_deg_sidereal_lahiri_apparent`), which measured <=0.0005
// deg vs `drik.ascendant` at the reference places where the previous
// mean-GMST/linear-ayanamsa formula was ~0.003 deg off. The sunrise
// search remains local (and remains the dominant residual; see the
// real-ephemeris tests for measured bounds).
// ---------------------------------------------------------------------------

const SUN_ID: u8 = 0;
const SATURN_ID: i32 = 6;
const OBLIQUITY_DEG: f64 = 23.4392811;

/// `const.day_rulers[vaara]` (vaara 0=Sunday..6=Saturday); -1 is the
/// Rahu/Ketu placeholder slot, Saturn (6) is present in every row.
const DAY_RULERS: [[i32; 8]; 7] = [
    [0, 1, 2, 3, 4, 5, 6, -1],
    [1, 2, 3, 4, 5, 6, -1, 0],
    [2, 3, 4, 5, 6, -1, 0, 1],
    [3, 4, 5, 6, -1, 0, 1, 2],
    [4, 5, 6, -1, 0, 1, 2, 3],
    [5, 6, -1, 0, 1, 2, 3, 4],
    [6, -1, 0, 1, 2, 3, 4, 5],
];

/// `const.night_rulers[vaara]` (const.py:238), verbatim; used for
/// night births (pre-dawn and post-sunset) exactly as Python's
/// `_upagraha_longitude_full` selects it (drik.py:2000,2003).
const NIGHT_RULERS: [[i32; 8]; 7] = [
    [4, 5, 6, -1, 0, 1, 2, 3],
    [5, 6, -1, 0, 1, 2, 3, 4],
    [6, -1, 0, 1, 2, 3, 4, 5],
    [0, 1, 2, 3, 4, 5, 6, -1],
    [1, 2, 3, 4, 5, 6, -1, 0],
    [2, 3, 4, 5, 6, -1, 0, 1],
    [3, 4, 5, 6, -1, 0, 1, 2],
];

fn gmst_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let g = 280.46061837 + 360.98564736629 * (jd_ut - 2451545.0) + 0.000387933 * t * t
        - t * t * t / 38_710_000.0;
    g.rem_euclid(360.0)
}

fn lahiri_ayanamsa_deg(jd_ut: f64) -> f64 {
    22.460372 + 1.39133327 * (jd_ut - 2415020.5) / 36525.0
}

fn sun_altitude_deg(jd_ut: f64, lat_deg: f64, lon_deg: f64, sun_lon_trop_deg: f64) -> f64 {
    let eps = OBLIQUITY_DEG.to_radians();
    let lon = sun_lon_trop_deg.to_radians();
    let ra = (eps.cos() * lon.sin())
        .atan2(lon.cos())
        .to_degrees()
        .rem_euclid(360.0);
    let dec = (eps.sin() * lon.sin()).asin().to_degrees();
    let lat = lat_deg.to_radians();
    let dec_r = dec.to_radians();
    let h = (gmst_deg(jd_ut) + lon_deg - ra).to_radians();
    (lat.sin() * dec_r.sin() + lat.cos() * dec_r.cos() * h.cos())
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees()
}

fn sun_altitude_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<f64, String> {
    let sun_sid = eph.planet_longitude(jd_ut, SUN_ID)?;
    Ok(sun_altitude_deg(
        jd_ut,
        lat_deg,
        lon_deg,
        sun_sid + lahiri_ayanamsa_deg(jd_ut),
    ))
}

/// First rising (negative -> >=0) or setting (positive -> <=0) crossing of
/// altitude 0 in `[start, end]`: coarse 5-minute scan, bisection to <0.5 s.
fn find_crossing<E: Ephemeris>(
    eph: &E,
    lat_deg: f64,
    lon_deg: f64,
    start: f64,
    end: f64,
    rising: bool,
) -> Result<Option<f64>, String> {
    const STEP_DAYS: f64 = 5.0 / 1440.0;
    const TOL_DAYS: f64 = 0.5 / 86400.0;
    let mut prev_jd = start;
    let mut prev_f = sun_altitude_at(eph, start, lat_deg, lon_deg)?;
    let steps = ((end - start) / STEP_DAYS).ceil() as i64;
    for i in 1..=steps.max(1) {
        let jd = (start + i as f64 * STEP_DAYS).min(end);
        let f = sun_altitude_at(eph, jd, lat_deg, lon_deg)?;
        let crossed = if rising {
            prev_f < 0.0 && f >= 0.0
        } else {
            prev_f > 0.0 && f <= 0.0
        };
        if crossed {
            let (mut lo, mut hi) = (prev_jd, jd);
            for _ in 0..100 {
                if hi - lo < TOL_DAYS {
                    break;
                }
                let mid = 0.5 * (lo + hi);
                let fm = sun_altitude_at(eph, mid, lat_deg, lon_deg)?;
                if (rising && fm < 0.0) || (!rising && fm > 0.0) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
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

/// Sunrise (`rising`) or sunset (UT JD) of the local calendar date
/// containing `ctx.jd_ut`; guard window `jd_ut +- 1 day` on failure
/// (mirrors the panchanga crate's local-day anchoring).
fn find_sun_event<E: Ephemeris>(eph: &E, ctx: &BirthCtx, rising: bool) -> Result<f64, String> {
    let jd_local = ctx.jd_ut + ctx.tz_hours / 24.0;
    let day_start_ut = ((jd_local + 0.5).floor() - 0.5) - ctx.tz_hours / 24.0;
    if let Some(jd) = find_crossing(
        eph,
        ctx.lat,
        ctx.lon,
        day_start_ut,
        day_start_ut + 1.0,
        rising,
    )? {
        return Ok(jd);
    }
    if let Some(jd) = find_crossing(
        eph,
        ctx.lat,
        ctx.lon,
        ctx.jd_ut - 1.0,
        ctx.jd_ut + 1.0,
        rising,
    )? {
        return Ok(jd);
    }
    Err("no sunrise/sunset crossing found".to_string())
}

/// Saturn-part timing from the internal route shared by Gulika and
/// Maandi (no duplicated sunrise logic): the absolute instant at
/// which Saturn's part begins, and one part's duration in days.
/// Gulika is the ascendant at `part_start_jd_ut`; Maandi is the
/// ascendant at `part_start_jd_ut + 0.5 * part_duration_days`.
struct InternalUpagrahaInfo {
    part_start_jd_ut: f64,
    part_duration_days: f64,
}

/// Civil weekday (0 = Sunday) of a local JD: the existing daytime
/// formula `floor(jd_local + 1.5) mod 7`.
fn civil_vaara(jd_local: f64) -> usize {
    ((jd_local + 1.5).floor() as i64).rem_euclid(7) as usize
}

/// Internal upagraha timing for daytime and night births, mirroring
/// `_upagraha_longitude_full` (drik.py:1983-2017) in absolute
/// instants. Python works with float local hours on the birth
/// calendar date; each branch below reproduces exactly the instant
/// Python evaluates, translated through this crate's UT solver:
///
/// * Daytime (`sunrise <= jd < sunset`): day_rulers part from the
///   civil weekday of the local date (vedic == civil after sunrise),
///   start = sunrise + part * (sunset - sunrise) / 8 in absolute
///   instants -- unchanged from the previous daytime-only route.
/// * Pre-dawn (`jd < sunrise`): Python replaces the sunset hour
///   with the *previous* date's sunset float hour and uses
///   night_rulers[vedic vaara of the birth instant], with
///   dur = abs(prev_sunset_hour - sunrise_hour) and
///   start_hour = sunrise_hour + part * dur / 8 as a float hour on
///   the birth date (drik.py:1998-2000, 2005-2013). Note dur is
///   approximately the previous *day* length, not the night
///   length, and the resulting instant is a morning hour of the
///   birth date -- both quirks are mirrored, not corrected.
/// * Post-sunset (`jd >= sunset`): Python replaces the sunrise
///   hour with the *next* date's sunrise float hour and uses
///   night_rulers[vedic vaara], with dur =
///   abs(sunset_hour - next_sunrise_hour) and
///   start_hour = next_sunrise_hour + part * dur / 8 on the birth
///   date (drik.py:2001-2003). Again the instant is a morning hour
///   of the birth date; mirrored as-is.
///
/// Vedic vaara at the birth instant: civil weekday of the local
/// date, stepped back one day for pre-dawn births (whose vedic day
/// began at the previous sunrise).
///
/// Returns `None` for polar/no-crossing cases, non-finite context
/// fields, any ephemeris failure in the sunrise/sunset searches, or
/// a non-increasing sunrise/sunset interval. The interval check
/// uses `partial_cmp`, which declines on NaN exactly as the
/// previous daytime guard did (never falls through on NaN).
fn internal_upagraha_info_for<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
    planet_id: i32,
) -> Option<InternalUpagrahaInfo> {
    validate_upagraha_ctx(ctx)?;
    let sunrise = find_sun_event(eph, ctx, true).ok()?;
    let sunset = find_sun_event(eph, ctx, false).ok()?;
    // Interval guard (see partial_cmp note in git history of the
    // daytime guard): NaN or inverted sunrise/sunset declines.
    if sunset.partial_cmp(&sunrise) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let prev_sunset = if ctx.jd_ut < sunrise {
        let mut prev_ctx = *ctx;
        prev_ctx.jd_ut -= 1.0;
        Some(find_sun_event(eph, &prev_ctx, false).ok()?)
    } else {
        None
    };
    let next_sunrise = if ctx.jd_ut >= sunset {
        let mut next_ctx = *ctx;
        next_ctx.jd_ut += 1.0;
        Some(find_sun_event(eph, &next_ctx, true).ok()?)
    } else {
        None
    };
    part_info_from_events(
        ctx.jd_ut,
        ctx.tz_hours,
        sunrise,
        sunset,
        prev_sunset,
        next_sunrise,
        planet_id,
    )
}

fn internal_upagraha_info<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
) -> Option<InternalUpagrahaInfo> {
    internal_upagraha_info_for(eph, ctx, SATURN_ID)
}

/// Shared context validation for the internal upagraha routes.
fn validate_upagraha_ctx(ctx: &BirthCtx) -> Option<()> {
    if !ctx.jd_ut.is_finite()
        || !ctx.tz_hours.is_finite()
        || !ctx.lat.is_finite()
        || !ctx.lon.is_finite()
        || !(-90.0..=90.0).contains(&ctx.lat)
    {
        return None;
    }
    Some(())
}

/// Part timing from supplied reference events: the single shared
/// implementation of the Python hour-float day/night branches (used
/// by both the generic geometric route and the exact Swiss route, so
/// the branch arithmetic exists once).
///
/// `sunrise`/`sunset` are the birth local date's events; `prev_sunset`
/// is the previous local date's sunset (pre-dawn branch only) and
/// `next_sunrise` the next local date's sunrise (post-sunset branch
/// only). See [`internal_upagraha_info`] for the semantics.
fn part_info_from_events(
    jd_ut: f64,
    tz_hours: f64,
    sunrise: f64,
    sunset: f64,
    prev_sunset: Option<f64>,
    next_sunrise: Option<f64>,
    planet_id: i32,
) -> Option<InternalUpagrahaInfo> {
    // Interval guard: NaN or inverted sunrise/sunset declines.
    if sunset.partial_cmp(&sunrise) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let jd_local = jd_ut + tz_hours / 24.0;
    let midnight_ut = ((jd_local + 0.5).floor() - 0.5) - tz_hours / 24.0;
    if jd_ut < sunrise {
        // Pre-dawn branch (Python: tob_hrs < srise).
        let sunset_prev = prev_sunset?;
        if sunset_prev.partial_cmp(&sunrise) != Some(std::cmp::Ordering::Less) {
            return None;
        }
        let srise_h = (sunrise - midnight_ut) * 24.0;
        let sset_prev_h = (sunset_prev - (midnight_ut - 1.0)) * 24.0;
        let dur_h = (sset_prev_h - srise_h).abs();
        if !dur_h.is_finite() || dur_h <= 0.0 {
            return None;
        }
        let part = NIGHT_RULERS[civil_vaara(jd_local - 1.0)]
            .iter()
            .position(|&ruler| ruler == planet_id)? as f64;
        let start_h = srise_h + part * dur_h / 8.0;
        return Some(InternalUpagrahaInfo {
            part_start_jd_ut: midnight_ut + start_h / 24.0,
            part_duration_days: dur_h / 8.0 / 24.0,
        });
    }
    if jd_ut >= sunset {
        // Post-sunset branch (Python: tob_hrs > sset; equality at
        // sunset itself is treated as post-sunset here, a
        // measure-zero boundary difference).
        let sunrise_next = next_sunrise?;
        if sunset.partial_cmp(&sunrise_next) != Some(std::cmp::Ordering::Less) {
            return None;
        }
        let sset_h = (sunset - midnight_ut) * 24.0;
        let srise_next_h = (sunrise_next - (midnight_ut + 1.0)) * 24.0;
        let dur_h = (sset_h - srise_next_h).abs();
        if !dur_h.is_finite() || dur_h <= 0.0 {
            return None;
        }
        let part = NIGHT_RULERS[civil_vaara(jd_local)]
            .iter()
            .position(|&ruler| ruler == planet_id)? as f64;
        let start_h = srise_next_h + part * dur_h / 8.0;
        return Some(InternalUpagrahaInfo {
            part_start_jd_ut: midnight_ut + start_h / 24.0,
            part_duration_days: dur_h / 8.0 / 24.0,
        });
    }
    // Daytime branch (unchanged absolute-instant formula).
    let part = DAY_RULERS[civil_vaara(jd_local)]
        .iter()
        .position(|&ruler| ruler == planet_id)? as f64;
    Some(InternalUpagrahaInfo {
        part_start_jd_ut: sunrise + part * (sunset - sunrise) / 8.0,
        part_duration_days: (sunset - sunrise) / 8.0,
    })
}

/// Exact-tier part timing: gathers the same four reference events
/// from the Swiss `swe_rise_trans` engine (drik's Hindu-rising flags,
/// elevation 0.0 -- inert under those flags) and delegates to the
/// shared [`part_info_from_events`] arithmetic (identical hour-float
/// night branches, no duplicated logic).
fn exact_upagraha_info_for<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
    planet_id: i32,
) -> Result<InternalUpagrahaInfo, String> {
    validate_upagraha_ctx(ctx).ok_or_else(|| {
        "internal upagraha route: non-finite context field or |lat| > 90".to_string()
    })?;
    let events =
        jyotish_panchanga::rise_set_exact(eph, ctx.jd_ut, ctx.tz_hours, ctx.lat, ctx.lon, 0.0)?;
    let sunrise = events.sunrise_jd_ut.ok_or_else(|| {
        "exact upagraha route: no sunrise on the local date (circumpolar)".to_string()
    })?;
    let sunset = events.sunset_jd_ut.ok_or_else(|| {
        "exact upagraha route: no sunset on the local date (circumpolar)".to_string()
    })?;
    let prev_sunset = if ctx.jd_ut < sunrise {
        let seed = jyotish_panchanga::exact_rise_set_seed_jd_ut(ctx.jd_ut - 1.0, ctx.tz_hours);
        Some(
            jyotish_panchanga::sunset_jd_ut_exact(eph, seed, ctx.lat, ctx.lon, 0.0)?.ok_or_else(
                || "exact upagraha route: no previous-day sunset (circumpolar)".to_string(),
            )?,
        )
    } else {
        None
    };
    let next_sunrise = if ctx.jd_ut >= sunset {
        let seed = jyotish_panchanga::exact_rise_set_seed_jd_ut(ctx.jd_ut + 1.0, ctx.tz_hours);
        Some(
            jyotish_panchanga::sunrise_jd_ut_exact(eph, seed, ctx.lat, ctx.lon, 0.0)?.ok_or_else(
                || "exact upagraha route: no next-day sunrise (circumpolar)".to_string(),
            )?,
        )
    } else {
        None
    };
    part_info_from_events(
        ctx.jd_ut,
        ctx.tz_hours,
        sunrise,
        sunset,
        prev_sunset,
        next_sunrise,
        planet_id,
    )
    .ok_or_else(|| {
        "exact upagraha route: inconsistent reference events (non-increasing sunrise/sunset)"
            .to_string()
    })
}

fn exact_upagraha_info<E: Ephemeris>(
    eph: &E,
    ctx: &BirthCtx,
) -> Result<InternalUpagrahaInfo, String> {
    exact_upagraha_info_for(eph, ctx, SATURN_ID)
}

/// Sidereal ascendant at a UT instant in the backend's own ayanamsa
/// frame. Uses the backend's exact Swiss `swe_houses_ex` (`hsys='P'`,
/// matching `drik.ascendant`) when available; falls back to the
/// panchanga crate's apparent-frame Lahiri helper for FFI-free/test
/// backends that cannot compute houses.
fn ascendant_apparent_deg<E: Ephemeris>(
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
    jyotish_panchanga::ascendant_deg_sidereal_lahiri_apparent(jd_ut, lat_deg, lon_deg)
}

/// Internal Gulika: ascendant at the beginning of Saturn's part
/// (daytime and night routes; see [`internal_upagraha_info`]).
fn gulika_internal<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Option<f64> {
    let info = internal_upagraha_info(eph, ctx)?;
    Some(ascendant_apparent_deg(
        eph,
        info.part_start_jd_ut,
        ctx.lat,
        ctx.lon,
    ))
}

/// Internal Maandi: ascendant at the middle of Saturn's part
/// (`part_start + 0.5 * part_duration`), mirroring
/// `drik.maandi_longitude` (part `'middle'`).
fn maandi_internal<E: Ephemeris>(eph: &E, ctx: &BirthCtx) -> Option<f64> {
    let info = internal_upagraha_info(eph, ctx)?;
    Some(ascendant_apparent_deg(
        eph,
        info.part_start_jd_ut + 0.5 * info.part_duration_days,
        ctx.lat,
        ctx.lon,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::Ephemeris;

    // Delhi birth 1990-01-01 12:34 IST (+5:30), 28.6139 N, 77.209 E.
    // Stub longitudes are the task's hand-built Delhi values (2 dp);
    // oracle (Python, Lahiri profile as in service.setup_profile) values
    // at full precision are recorded in comments/README of the report:
    // tri=320.7664375895, beeja=250.8692124094, kshetra=244.3790930255,
    // prana=357.5381886600, gulika_raw=18.0953980487.
    const JD_UT: f64 = 2447892.7944444446;
    const TZ: f64 = 5.5;
    const LAT: f64 = 28.6139;
    const LON: f64 = 77.209;
    const LAGNA: f64 = 355.89;
    const GULIKA_ORACLE: f64 = 18.09539804871192;

    const DELHI: [f64; 9] = [
        256.89, // Sun
        306.78, // Moon
        226.14, // Mars
        272.01, // Mercury
        71.45,  // Jupiter
        282.53, // Venus
        261.92, // Saturn
        294.73, // Rahu
        114.73, // Ketu
    ];

    struct StubEphemeris;
    impl Ephemeris for StubEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            match DELHI.get(planet as usize) {
                Some(&lon) => Ok(lon),
                None => Err(format!("unknown planet {planet}")),
            }
        }
    }

    /// Stub whose Sun longitude is NaN: the sunrise/sunset search can
    /// find no altitude crossing, so the internal route must decline
    /// (`Missing`) day or night.
    struct NaNSunEphemeris;
    impl Ephemeris for NaNSunEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            if planet == 0 {
                Ok(f64::NAN)
            } else {
                StubEphemeris.planet_longitude(_jd_ut, planet)
            }
        }
    }

    /// Stub whose Sun queries fail: sunrise search and every Sun-dependent
    /// sphuta must be skipped, Sun-independent ones still computed.
    struct NoSunEphemeris;
    impl Ephemeris for NoSunEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            if planet == 0 {
                Err("stub: no sun".to_string())
            } else {
                StubEphemeris.planet_longitude(_jd_ut, planet)
            }
        }
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d) < tol
    }

    #[test]
    fn sphuta_list_matches_python_const() {
        assert_eq!(
            SPHUTA_LIST,
            [
                "tri",
                "chatur",
                "pancha",
                "prana",
                "deha",
                "mrityu",
                "sookshma_tri",
                "beeja",
                "kshetra",
                "tithi",
                "yoga",
                "rahu_tithi",
                "yogi",
                "avayogi"
            ]
        );
        // Gulika-dependent names are exactly the first seven.
        assert_eq!(&SPHUTA_LIST[..7], &GULIKA_DEPENDENT[..]);
    }

    #[test]
    fn sphutas_with_supplied_gulika_are_stub_exact() {
        let ctx = BirthCtx::with_gulika(JD_UT, TZ, LAT, LON, LAGNA, GULIKA_ORACLE);
        let (values, skipped) = sphutas(&StubEphemeris, &ctx);
        assert!(skipped.is_empty(), "skipped: {skipped:?}");
        assert_eq!(values.len(), 14);
        for (name, v) in &values {
            assert!(
                (0.0..360.0).contains(&v.longitude_deg),
                "{name} out of range: {}",
                v.longitude_deg
            );
            assert_eq!(
                v.sign,
                SIGN_CODES[(v.longitude_deg / 30.0) as usize % 12],
                "{name}"
            );
            assert!(
                (v.sign_degree - (v.longitude_deg % 30.0)).abs() < 1e-9,
                "{name}"
            );
        }
        // Keys required by the brief:
        for key in ["tri", "beeja", "kshetra", "prana"] {
            assert!(values.contains_key(key), "missing {key}");
        }
        // Stub-consistent expected values (2dp stub inputs + oracle Gulika):
        // tri     = 306.78 + 355.89 + 18.0953980487 = 320.7653980487 (oracle 320.7664375895, diff ~0.00104)
        // beeja   = 256.89 + 71.45 + 282.53         = 250.87        (oracle 250.8692124094, diff ~0.00079)
        // kshetra = 306.78 + 71.45 + 226.14         = 244.37        (oracle 244.3790930255, diff ~0.00909)
        // prana   = 5*355.89 + 18.0953980487 mod360 = 357.5453980487 (oracle 357.5381886600, diff ~0.00721)
        assert!(close(values["tri"].longitude_deg, 320.7653980487119, 1e-9));
        assert!(close(values["beeja"].longitude_deg, 250.87, 1e-9));
        assert!(close(values["kshetra"].longitude_deg, 244.37, 1e-9));
        assert!(close(
            values["prana"].longitude_deg,
            357.5453980487119,
            1e-9
        ));
        // A few more stub-exact spot formulas:
        // tithi = 306.78 - 256.89 = 49.89; yoga = 563.67 mod 360 = 203.67
        // rahu_tithi = 294.73 - 256.89 = 37.84; yogi = yoga + 93.333... = 297.003333...
        assert!(close(values["tithi"].longitude_deg, 49.89, 1e-9));
        assert!(close(values["yoga"].longitude_deg, 203.67, 1e-9));
        assert!(close(values["rahu_tithi"].longitude_deg, 37.84, 1e-9));
        assert!(close(
            values["yogi"].longitude_deg,
            203.67 + 93.33333333333333,
            1e-9
        ));
        assert!(close(
            values["avayogi"].longitude_deg,
            203.67 + 93.33333333333333 + 186.66666666666666 - 360.0,
            1e-9
        ));
    }

    #[test]
    fn sphutas_all_fourteen_stub_exact_formulas() {
        // Completeness pin: every public sphuta.py function (the 14
        // in SPHUTA_LIST) checked against its formula on the Delhi
        // stub (Sun 256.89, Moon 306.78, Mars 226.14, Jupiter 71.45,
        // Venus 282.53, Rahu 294.73, lagna 355.89, supplied oracle
        // Gulika). Expected values computed directly from the
        // sphuta.py formulas (module table above).
        let ctx = BirthCtx::with_gulika(JD_UT, TZ, LAT, LON, LAGNA, GULIKA_ORACLE);
        let (values, skipped) = sphutas(&StubEphemeris, &ctx);
        assert!(skipped.is_empty(), "skipped: {skipped:?}");
        let expected: [(&str, f64); 14] = [
            ("tri", 320.76539804871186),
            ("chatur", 217.65539804871185),
            ("pancha", 152.38539804871186),
            ("prana", 357.54539804871183),
            ("deha", 312.3353980487118),
            ("mrityu", 23.557786340983398),
            ("sookshma_tri", 333.438582438407),
            ("beeja", 250.8699999999999),
            ("kshetra", 244.3699999999999),
            ("tithi", 49.889999999999986),
            ("yoga", 203.66999999999996),
            ("rahu_tithi", 37.84000000000003),
            ("yogi", 297.0033333333333),
            ("avayogi", 123.66999999999996),
        ];
        assert_eq!(expected.len(), SPHUTA_LIST.len());
        for ((name, want), list_name) in expected.iter().zip(SPHUTA_LIST.iter()) {
            assert_eq!(name, list_name);
            let got = values[*name].longitude_deg;
            assert!(close(got, *want, 1e-9), "{name}: got {got} want {want}");
        }
    }

    #[test]
    fn sphutas_internal_gulika_daytime_present_and_close() {
        // No supplied Gulika: internal Lahiri daytime route. With the
        // fixed-longitude stub the sunrise is the constant-Sun estimate
        // (~1 min class error), so assert presence/range and a generous
        // closeness to the supplied-Gulika tri/prana values only.
        let ctx = BirthCtx::new(JD_UT, TZ, LAT, LON, LAGNA);
        let (values, skipped) = sphutas(&StubEphemeris, &ctx);
        for key in ["tri", "beeja", "kshetra", "prana"] {
            assert!(
                values.contains_key(key),
                "missing {key}; skipped={skipped:?}"
            );
        }
        assert!(
            close(values["tri"].longitude_deg, 320.7653980487119, 1.0),
            "internal tri={} vs supplied-gulika tri=320.765398",
            values["tri"].longitude_deg
        );
        assert!(
            close(values["prana"].longitude_deg, 357.5453980487119, 1.0),
            "internal prana={}",
            values["prana"].longitude_deg
        );
    }

    #[test]
    fn sphutas_skip_when_sun_unavailable() {
        let ctx = BirthCtx::with_gulika(JD_UT, TZ, LAT, LON, LAGNA, GULIKA_ORACLE);
        let (values, skipped) = sphutas(&NoSunEphemeris, &ctx);
        // Sun-dependent: chatur, pancha, mrityu, sookshma_tri, beeja,
        // tithi, yoga, rahu_tithi, yogi, avayogi. tri/prana/deha/kshetra
        // do not need the Sun and survive.
        for key in ["tri", "prana", "deha", "kshetra"] {
            assert!(
                values.contains_key(key),
                "should keep {key}; skipped={skipped:?}"
            );
        }
        for key in ["chatur", "beeja", "tithi", "yoga", "yogi"] {
            assert!(
                skipped.iter().any(|s| s == key),
                "should skip {key}: {skipped:?}"
            );
            assert!(!values.contains_key(key));
        }
    }

    #[test]
    fn sphutas_present_gulika_dependents_without_gulika_at_night() {
        // 1990-01-01 02:00 IST is before sunrise: the internal night
        // route (Python night_rulers hour-float logic) now yields a
        // Gulika, so all seven Gulika sphutas are present. Expected
        // tri uses the Python oracle night Gulika for this birth
        // (drik.gulika_raw = 299.28717541810425, py -3.11):
        // tri = (306.78 + 355.89 + 299.28717541810425) % 360.
        let jd_local_night = 2447892.5 + 2.0 / 24.0; // JD day starts at noon UT; local date anchoring handled inside
        let jd_ut_night = jd_local_night - TZ / 24.0;
        let ctx = BirthCtx::new(jd_ut_night, TZ, LAT, LON, LAGNA);
        let (values, skipped) = sphutas(&StubEphemeris, &ctx);
        for key in GULIKA_DEPENDENT {
            assert!(
                !skipped.iter().any(|s| s == key),
                "night should present {key}: skipped={skipped:?} values={:?}",
                values.keys().collect::<Vec<_>>()
            );
            assert!(values.contains_key(key));
        }
        assert!(
            close(values["tri"].longitude_deg, 241.95717541810425, 1.0),
            "night stub tri={} vs oracle-derived 241.95717541810425",
            values["tri"].longitude_deg
        );
        for key in [
            "beeja",
            "kshetra",
            "tithi",
            "yoga",
            "rahu_tithi",
            "yogi",
            "avayogi",
        ] {
            assert!(values.contains_key(key), "night should keep {key}");
        }
    }

    #[test]
    fn sphutas_report_supplied_gulika_is_exact_and_matches_sphutas() {
        let ctx = BirthCtx::with_gulika(JD_UT, TZ, LAT, LON, LAGNA, GULIKA_ORACLE);
        let (values, skipped, source) = sphutas_report(&StubEphemeris, &ctx);
        assert_eq!(source, GulikaSource::Exact);
        let legacy = sphutas(&StubEphemeris, &ctx);
        assert_eq!(values, legacy.0);
        assert_eq!(skipped, legacy.1);
        assert!(close(values["tri"].longitude_deg, 320.7653980487119, 1e-9));
    }

    #[test]
    fn sphutas_report_internal_daytime_gulika_is_approx_and_matches_sphutas() {
        // Delhi daytime stub without a supplied Gulika takes the
        // internal route (existing test above proves the values are
        // present and close); the report must label it Approx, not Exact.
        let ctx = BirthCtx::new(JD_UT, TZ, LAT, LON, LAGNA);
        let (values, skipped, source) = sphutas_report(&StubEphemeris, &ctx);
        assert_eq!(source, GulikaSource::Approx);
        let legacy = sphutas(&StubEphemeris, &ctx);
        assert_eq!(values, legacy.0);
        assert_eq!(skipped, legacy.1);
        for key in GULIKA_DEPENDENT {
            assert!(values.contains_key(key), "approx should keep {key}");
        }
    }

    #[test]
    fn sphutas_report_night_without_gulika_is_approx_and_presents_dependents() {
        // Night internal route: Approx (not Missing), all 14 present.
        // Missing is now reserved for solver failure (see the NaN-Sun
        // test). Tri expectation as in the test above.
        let jd_local_night = 2447892.5 + 2.0 / 24.0;
        let jd_ut_night = jd_local_night - TZ / 24.0;
        let ctx = BirthCtx::new(jd_ut_night, TZ, LAT, LON, LAGNA);
        let (values, skipped, source) = sphutas_report(&StubEphemeris, &ctx);
        assert_eq!(source, GulikaSource::Approx);
        let legacy = sphutas(&StubEphemeris, &ctx);
        assert_eq!(values, legacy.0);
        assert_eq!(skipped, legacy.1);
        assert!(
            skipped.is_empty(),
            "night approx should skip nothing: {skipped:?}"
        );
        for key in GULIKA_DEPENDENT {
            assert!(values.contains_key(key), "night approx must keep {key}");
        }
        assert_eq!(values.len(), 14);
        assert!(
            close(values["tri"].longitude_deg, 241.95717541810425, 1.0),
            "night stub tri={}",
            values["tri"].longitude_deg
        );
    }

    #[test]
    fn sphutas_report_non_finite_supplied_gulika_falls_back_to_approx() {
        // Pins BirthCtx::with_gulika docs: a non-finite supplied Gulika
        // is treated as absent (no panic, no Exact), so the Delhi
        // daytime birth takes the internal route exactly as with no
        // Gulika supplied (`BirthCtx::new`).
        let ctx_nan = BirthCtx::with_gulika(JD_UT, TZ, LAT, LON, LAGNA, f64::NAN);
        let (values_nan, skipped_nan, source_nan) = sphutas_report(&StubEphemeris, &ctx_nan);
        assert_eq!(source_nan, GulikaSource::Approx);
        let ctx_none = BirthCtx::new(JD_UT, TZ, LAT, LON, LAGNA);
        let (values_none, skipped_none, source_none) = sphutas_report(&StubEphemeris, &ctx_none);
        assert_eq!(source_none, GulikaSource::Approx);
        assert_eq!(values_nan, values_none);
        assert_eq!(skipped_nan, skipped_none);
    }

    #[test]
    fn sphutas_report_nan_sun_ephemeris_is_missing() {
        // Pins the `partial_cmp` interval guards in the internal
        // route: NaN sunrise/sunset declines (returns None) instead
        // of falling through and mislabeling the source Approx. With
        // a NaN-Sun ephemeris the sunrise search finds no crossing --
        // by day or by night -- so the report must be Missing (never
        // Approx) and the Gulika-dependent sphutas must be skipped.
        // This is now the only Missing path besides polar/non-finite
        // context failures.
        let ctx = BirthCtx::new(JD_UT, TZ, LAT, LON, LAGNA);
        let (values, skipped, source) = sphutas_report(&NaNSunEphemeris, &ctx);
        assert_eq!(source, GulikaSource::Missing);
        for key in GULIKA_DEPENDENT {
            assert!(
                skipped.iter().any(|s| s == key),
                "NaN sun should skip {key}: {skipped:?}"
            );
            assert!(!values.contains_key(key));
        }
        // Sun-independent sphutas do not need the Sun or Gulika:
        // kshetra = Moon + Jupiter + Mars survives.
        assert!(values.contains_key("kshetra"));
        // Same at night: the night route also needs the Sun search,
        // so NaN Sun is Missing there too (not Approx).
        let jd_ut_night = 2447892.5 + 2.0 / 24.0 - TZ / 24.0;
        let ctx_night = BirthCtx::new(jd_ut_night, TZ, LAT, LON, LAGNA);
        let (_, _, source_night) = sphutas_report(&NaNSunEphemeris, &ctx_night);
        assert_eq!(source_night, GulikaSource::Missing);
    }

    // -----------------------------------------------------------------
    // Real-ephemeris golden vectors (opt-in, #[ignore]).
    //
    // Oracle values: `parity/chart_extra_vectors.json` (Delhi-1990 /
    // Mumbai-2000 / Sydney-2025; `app.service.sphutas_block`, Lahiri /
    // Mean node profile, longitudes rounded to 6dp there). That file
    // records no `gulika_deg`, so the full-precision values below were
    // recomputed read-only with `py -3.11` against the same oracle:
    // `service.setup_profile` + `_birth_context`, `drik.gulika_raw`
    // for the Gulika longitude, and `sphuta.{name}_sphuta` (sign*30+deg)
    // for each sphuta. Full-precision results agree with the 6dp
    // vector file to <= 4.6e-07 deg on every sphuta. Lagna inputs are
    // the vector file's 6dp `lagna_deg` (error <= 5e-07 deg; largest
    // downstream coefficient is 5x in prana, still << tolerance).
    // -----------------------------------------------------------------

    /// Swiss backend for the ignored vector tests, following the
    /// dashas pattern: skip explicitly when `JHORA_EPHE_DIR` is unset,
    /// but FAIL when it is set to a missing directory (checked
    /// constructor) or when calculations fall back to Moshier
    /// (strict-mode probe) instead of silently testing the wrong
    /// ephemeris. E.g. `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    fn real_ephemeris_or_skip() -> Option<jyotish_ephem::SwissEphemeris> {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return None;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path_checked(
            jyotish_ephem::AyanamsaMode::Lahiri,
            &ephe_dir,
        )
        .expect("JHORA_EPHE_DIR is set but is not an existing ephemeris directory");
        eph.planet_longitude_strict(JD_UT, 0)
            .expect("strict Sun query must use Swiss .se1 files (Moshier fallback?)");
        Some(eph)
    }

    fn angular_diff_deg(a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    }

    /// One oracle birth sample: expected sphuta longitudes are in
    /// SPHUTA_LIST order. See the provenance comment above
    /// `real_ephemeris_or_skip`.
    #[derive(Clone, Copy)]
    struct OracleSample {
        label: &'static str,
        jd_ut: f64,
        tz_hours: f64,
        lat: f64,
        lon: f64,
        lagna_deg: f64,
        gulika_deg: f64,
        expected: [f64; 14],
    }

    fn oracle_samples() -> [OracleSample; 3] {
        [
            // Delhi 1990-01-01 12:34 IST (daytime).
            OracleSample {
                label: "Delhi-1990",
                jd_ut: 2447892.7944444446,
                tz_hours: 5.5,
                lat: 28.6139,
                lon: 77.209,
                lagna_deg: 355.888558,
                gulika_deg: 18.09539804871192,
                expected: [
                    320.7664375895,
                    217.6562209301,
                    152.3813835678,
                    357.53818866,
                    312.3552493971,
                    23.5575696816,
                    333.4510077386,
                    250.8692124094,
                    244.3790930255,
                    49.892698078,
                    203.6722647591,
                    37.8353792971,
                    297.0055980925,
                    123.6722647591,
                ],
            },
            // Mumbai 2000-02-29 23:59 IST (night; supplied Gulika path).
            OracleSample {
                label: "Mumbai-2000",
                jd_ut: 2451604.270138889,
                tz_hours: 5.5,
                lat: 19.076,
                lon: 72.8777,
                lagna_deg: 210.706787,
                gulika_deg: 315.6860729623107,
                expected: [
                    61.2690161625,
                    17.8963072405,
                    115.9428869315,
                    289.2200075445,
                    194.6953232324,
                    6.4298018141,
                    130.3451325911,
                    255.8513828756,
                    253.2334825889,
                    298.2488652058,
                    211.5034473617,
                    141.419288613,
                    304.8367806951,
                    131.5034473617,
                ],
            },
            // Sydney 2025-12-31 18:45 (+11:00).
            OracleSample {
                label: "Sydney-2025",
                jd_ut: 2461040.8229166665,
                tz_hours: 11.0,
                lat: -33.8688,
                lon: 151.2093,
                lagna_deg: 57.292245,
                gulika_deg: 322.05584649727905,
                expected: [
                    51.7359999807,
                    307.3987602006,
                    265.3835470326,
                    248.5170705513,
                    221.1591158785,
                    350.0536857008,
                    99.7298721306,
                    237.0287953622,
                    17.5670559715,
                    136.7251484528,
                    288.0506688925,
                    62.3220266122,
                    21.3840022258,
                    208.0506688925,
                ],
            },
        ]
    }

    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_supplied_gulika_matches_oracle_vectors() {
        let Some(eph) = real_ephemeris_or_skip() else {
            return;
        };
        for sample in oracle_samples() {
            let OracleSample {
                label,
                jd_ut,
                tz_hours: tz,
                lat,
                lon,
                lagna_deg: lagna,
                gulika_deg: gulika,
                expected,
            } = sample;
            let ctx = BirthCtx::with_gulika(jd_ut, tz, lat, lon, lagna, gulika);
            let (values, skipped, source) = sphutas_report(&eph, &ctx);
            assert_eq!(source, GulikaSource::Exact, "{label} source");
            assert!(skipped.is_empty(), "{label} skipped: {skipped:?}");
            assert_eq!(values.len(), 14, "{label}");
            let mut max_diff = 0.0_f64;
            for (name, want) in SPHUTA_LIST.iter().zip(expected.iter()) {
                let got = values[*name].longitude_deg;
                let diff = angular_diff_deg(got, *want);
                max_diff = max_diff.max(diff);
                eprintln!("{label} {name}: got {got:.6} want {want:.6} diff {diff:.3e}");
                assert!(
                    diff <= 0.001,
                    "{label} {name}: diff {diff} deg exceeds 0.001 deg (got {got}, want {want})"
                );
            }
            eprintln!("{label}: max sphuta diff {max_diff:.3e} deg");
        }
    }

    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_internal_gulika_delhi_daytime_is_approx() {
        let Some(eph) = real_ephemeris_or_skip() else {
            return;
        };
        let sample = oracle_samples()[0];
        let label = sample.label;
        assert_eq!(label, "Delhi-1990");
        let expected = sample.expected;
        let ctx = BirthCtx::new(
            sample.jd_ut,
            sample.tz_hours,
            sample.lat,
            sample.lon,
            sample.lagna_deg,
        );
        let (values, skipped, source) = sphutas_report(&eph, &ctx);
        assert_eq!(source, GulikaSource::Approx, "{label} source");
        assert!(skipped.is_empty(), "{label} skipped: {skipped:?}");
        assert_eq!(values.len(), 14, "{label}");
        // Gate: internal-route Gulika-dependent sphutas within 0.02
        // deg of oracle (sookshma_tri amplifies the Gulika error 9x;
        // measured max here 1.376e-2 deg, below the 0.0017 deg
        // upagraha bound x 9). Non-dependent sphutas do not use Gulika
        // and must stay at exact-path precision (0.001 deg).
        let mut max_dep_diff = 0.0_f64;
        let mut max_other_diff = 0.0_f64;
        for (name, want) in SPHUTA_LIST.iter().zip(expected.iter()) {
            let got = values[*name].longitude_deg;
            let diff = angular_diff_deg(got, *want);
            eprintln!("{label} internal {name}: got {got:.6} want {want:.6} diff {diff:.3e}");
            if GULIKA_DEPENDENT.contains(name) {
                max_dep_diff = max_dep_diff.max(diff);
                assert!(
                    diff <= 0.02,
                    "{label} internal {name}: diff {diff} deg exceeds 0.02 deg gate"
                );
            } else {
                max_other_diff = max_other_diff.max(diff);
                assert!(
                    diff <= 0.001,
                    "{label} internal {name}: diff {diff} deg exceeds 0.001 deg"
                );
            }
        }
        eprintln!(
            "{label} internal: max Gulika-dependent diff {max_dep_diff:.3e} deg, \
             max other diff {max_other_diff:.3e} deg"
        );
    }

    // Oracle Maandi longitudes (full precision, drik.maandi_raw via
    // py -3.11 service chart_core samples; see the ignored test below):
    // Delhi 29.604467081216427, Mumbai 329.5322980345461,
    // Sydney 333.3247824100109.
    const MAANDI_ORACLE_DELHI: f64 = 29.604467081216427;

    #[test]
    fn upagrahas_supplied_daytime_stub_exact_gulika_approx_maandi() {
        let ctx = BirthCtx::with_gulika(JD_UT, TZ, LAT, LON, LAGNA, GULIKA_ORACLE);
        let out = upagrahas(&StubEphemeris, &ctx).unwrap();
        // Service order: Maandi first, then Gulika.
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "Maandi");
        assert_eq!(out[1].name, "Gulika");
        let gulika = &out[1];
        assert_eq!(gulika.source, GulikaSource::Exact);
        assert!(
            close(gulika.longitude_deg, GULIKA_ORACLE, 1e-9),
            "gulika {} vs supplied {GULIKA_ORACLE}",
            gulika.longitude_deg
        );
        assert_eq!(gulika.sign, "Ar");
        assert!((gulika.sign_degree - 18.09539804871192).abs() < 1e-9);
        assert_eq!(gulika.nakshatra, "Bharani");
        assert_eq!(gulika.nakshatra_pada, 2);
        assert_eq!(gulika.house, Some(2)); // lagna Pi -> Ar is house 2
        let maandi = &out[0];
        assert_eq!(maandi.source, GulikaSource::Approx);
        let diff = angular_diff_deg(maandi.longitude_deg, MAANDI_ORACLE_DELHI);
        eprintln!(
            "stub Maandi diff vs oracle: {diff:.3e} deg (got {})",
            maandi.longitude_deg
        );
        assert!(diff <= 1.0, "stub Maandi diff {diff} deg exceeds 1.0 deg");
    }

    #[test]
    fn upagrahas_daytime_unsupplied_both_approx_stub() {
        let ctx = BirthCtx::new(JD_UT, TZ, LAT, LON, LAGNA);
        let out = upagrahas(&StubEphemeris, &ctx).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "Maandi");
        assert_eq!(out[0].source, GulikaSource::Approx);
        assert_eq!(out[1].name, "Gulika");
        assert_eq!(out[1].source, GulikaSource::Approx);
        assert!(
            close(out[1].longitude_deg, GULIKA_ORACLE, 1.0),
            "internal gulika {} vs oracle {GULIKA_ORACLE}",
            out[1].longitude_deg
        );
    }

    #[test]
    fn upagrahas_night_both_present_supplied_and_unsupplied() {
        // Delhi 1990-01-01 02:00 IST (pre-dawn). Python oracle night
        // values (drik.gulika_raw / maandi_raw, py -3.11):
        // Gulika 299.28717541810425, Maandi 311.95197189874045.
        const GULIKA_NIGHT_ORACLE: f64 = 299.28717541810425;
        const MAANDI_NIGHT_ORACLE: f64 = 311.95197189874045;
        let jd_local_night = 2447892.5 + 2.0 / 24.0;
        let jd_ut_night = jd_local_night - TZ / 24.0;
        // Supplied Gulika (daytime oracle value, deliberately not the
        // night one): Gulika entry stays Exact with the supplied
        // longitude; Maandi now also present via the night route.
        let ctx = BirthCtx::with_gulika(jd_ut_night, TZ, LAT, LON, LAGNA, GULIKA_ORACLE);
        let out = upagrahas(&StubEphemeris, &ctx).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "Maandi");
        assert_eq!(out[0].source, GulikaSource::Approx);
        assert!(
            close(out[0].longitude_deg, MAANDI_NIGHT_ORACLE, 1.0),
            "night stub maandi {} vs oracle {MAANDI_NIGHT_ORACLE}",
            out[0].longitude_deg
        );
        assert_eq!(out[1].name, "Gulika");
        assert_eq!(out[1].source, GulikaSource::Exact);
        assert!(close(out[1].longitude_deg, GULIKA_ORACLE, 1e-9));
        // Unsupplied at night: both entries Approx from the night
        // route, close to the Python night oracle values (stub Sun
        // is constant, so allow 1.0 deg like the daytime stub test).
        let ctx = BirthCtx::new(jd_ut_night, TZ, LAT, LON, LAGNA);
        let out = upagrahas(&StubEphemeris, &ctx).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].source, GulikaSource::Approx);
        assert_eq!(out[1].source, GulikaSource::Approx);
        assert!(
            close(out[1].longitude_deg, GULIKA_NIGHT_ORACLE, 1.0),
            "night stub gulika {} vs oracle {GULIKA_NIGHT_ORACLE}",
            out[1].longitude_deg
        );
        assert!(
            close(out[0].longitude_deg, MAANDI_NIGHT_ORACLE, 1.0),
            "night stub maandi {} vs oracle {MAANDI_NIGHT_ORACLE}",
            out[0].longitude_deg
        );
    }

    /// Real-ephemeris upagraha parity (opt-in): service chart_core
    /// upagrahas for Delhi/Mumbai/Sydney vs py -3.11 oracle
    /// (drik.gulika_raw / maandi_raw full precision; service fields
    /// sign/nakshatra/pada/house from chart_core):
    ///   Delhi: Gulika Ar 18.095398 Bharani/2 house2;
    ///          Maandi Ar 29.604467 Krittika/1 house2.
    ///   Mumbai (night 23:59, post-sunset): Gulika Aq 315.686073
    ///          Shatabhisha/3 house4; Maandi Aq 329.532298 Purva
    ///          Bhadrapada/3 house4 (Python night_rulers route; the
    ///          internal night route now mirrors it -- see below).
    ///   Sydney: Gulika Aq 322.055846 Purva Bhadrapada/1 house10;
    ///          Maandi Pi 333.324782 Purva Bhadrapada/4 house11.
    ///   Delhi synthetic night (1990-01-01 02:00 IST, pre-dawn;
    ///          lagna 186.8713637597008 Libra): Gulika-raw
    ///          299.28717541810425, Maandi-raw 311.95197189874045
    ///          (py -3.11 drik.gulika_raw/maandi_raw).
    /// Supplied Gulika must match within 0.001 deg (expected about
    /// 1e-9: the supplied value is the oracle raw longitude itself).
    /// Internal Maandi (daytime Delhi/Sydney and night Mumbai) must
    /// stay within the 0.002 deg internal-route gate (measured max
    /// 1.707e-3 deg at Delhi daytime); actual diffs are printed.
    /// Mumbai unsupplied (night-internal) Gulika is gated at 0.002
    /// deg and its seven dependent sphutas at 0.02 deg (sookshma_tri
    /// amplifies the Gulika error 9x).
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_upagrahas_match_oracle() {
        let Some(eph) = real_ephemeris_or_skip() else {
            return;
        };
        // Parallel to oracle_samples() order (Delhi, Mumbai, Sydney).
        struct UpagrahaExpect {
            maandi_lon: f64,
            maandi_present: bool,
            maandi_sign: &'static str,
            maandi_nakshatra: &'static str,
            maandi_pada: u8,
            maandi_house: u8,
            gulika_sign: &'static str,
            gulika_nakshatra: &'static str,
            gulika_pada: u8,
            gulika_house: u8,
        }
        let expected: [UpagrahaExpect; 3] = [
            UpagrahaExpect {
                maandi_lon: 29.604467081216427,
                maandi_present: true,
                maandi_sign: "Ar",
                maandi_nakshatra: "Krittika",
                maandi_pada: 1,
                maandi_house: 2,
                gulika_sign: "Ar",
                gulika_nakshatra: "Bharani",
                gulika_pada: 2,
                gulika_house: 2,
            },
            UpagrahaExpect {
                maandi_lon: 329.5322980345461,
                maandi_present: true,
                maandi_sign: "Aq",
                maandi_nakshatra: "Purva Bhadrapada",
                maandi_pada: 3,
                maandi_house: 4,
                gulika_sign: "Aq",
                gulika_nakshatra: "Shatabhisha",
                gulika_pada: 3,
                gulika_house: 4,
            },
            UpagrahaExpect {
                maandi_lon: 333.3247824100109,
                maandi_present: true,
                maandi_sign: "Pi",
                maandi_nakshatra: "Purva Bhadrapada",
                maandi_pada: 4,
                maandi_house: 11,
                gulika_sign: "Aq",
                gulika_nakshatra: "Purva Bhadrapada",
                gulika_pada: 1,
                gulika_house: 10,
            },
        ];
        for (sample, exp) in oracle_samples().into_iter().zip(expected.iter()) {
            let label = sample.label;
            let ctx = BirthCtx::with_gulika(
                sample.jd_ut,
                sample.tz_hours,
                sample.lat,
                sample.lon,
                sample.lagna_deg,
                sample.gulika_deg,
            );
            let out = upagrahas(&eph, &ctx).unwrap();
            let by_name = |n: &str| out.iter().find(|u| u.name == n);
            let gulika = by_name("Gulika").expect("Gulika must be present when supplied");
            assert_eq!(gulika.source, GulikaSource::Exact, "{label} gulika source");
            let gdiff = angular_diff_deg(gulika.longitude_deg, sample.gulika_deg);
            eprintln!("{label} Gulika diff {gdiff:.3e} deg");
            assert!(
                gdiff <= 0.001,
                "{label} Gulika diff {gdiff} deg exceeds 0.001 deg"
            );
            assert_eq!(gulika.sign, exp.gulika_sign, "{label} gulika sign");
            assert!((gulika.sign_degree - sample.gulika_deg % 30.0).abs() <= 0.001);
            assert_eq!(
                gulika.nakshatra, exp.gulika_nakshatra,
                "{label} gulika nakshatra"
            );
            assert_eq!(
                gulika.nakshatra_pada, exp.gulika_pada,
                "{label} gulika pada"
            );
            assert_eq!(gulika.house, Some(exp.gulika_house), "{label} gulika house");

            let maandi = by_name("Maandi");
            if exp.maandi_present {
                let maandi = maandi.expect("Maandi must be present");
                assert_eq!(out[0].name, "Maandi", "{label} service order");
                assert_eq!(maandi.source, GulikaSource::Approx, "{label} maandi source");
                let mdiff = angular_diff_deg(maandi.longitude_deg, exp.maandi_lon);
                eprintln!("{label} Maandi diff {mdiff:.3e} deg");
                assert!(
                    mdiff <= 0.002,
                    "{label} Maandi diff {mdiff} deg exceeds 0.002 deg internal gate"
                );
                assert_eq!(maandi.sign, exp.maandi_sign, "{label} maandi sign");
                assert_eq!(
                    maandi.nakshatra, exp.maandi_nakshatra,
                    "{label} maandi nakshatra"
                );
                assert_eq!(
                    maandi.nakshatra_pada, exp.maandi_pada,
                    "{label} maandi pada"
                );
                assert_eq!(maandi.house, Some(exp.maandi_house), "{label} maandi house");
            } else {
                assert!(maandi.is_none(), "{label} Maandi must be omitted");
                eprintln!("{label}: Maandi omitted");
            }
        }

        // Mumbai night, unsupplied: internal night Gulika (Approx)
        // and all dependent sphutas vs oracle; gate 0.02 deg
        // (sookshma_tri amplifies the 0.002-class Gulika error 9x).
        let mumbai = oracle_samples()[1];
        let ctx_night = BirthCtx::new(
            mumbai.jd_ut,
            mumbai.tz_hours,
            mumbai.lat,
            mumbai.lon,
            mumbai.lagna_deg,
        );
        let (values, skipped, source) = sphutas_report(&eph, &ctx_night);
        assert_eq!(source, GulikaSource::Approx, "Mumbai night source");
        assert!(skipped.is_empty(), "Mumbai night skipped: {skipped:?}");
        assert_eq!(values.len(), 14);
        let mut max_dep_diff = 0.0_f64;
        for name in GULIKA_DEPENDENT {
            let want = mumbai.expected[SPHUTA_LIST.iter().position(|n| *n == name).unwrap()];
            let diff = angular_diff_deg(values[name].longitude_deg, want);
            max_dep_diff = max_dep_diff.max(diff);
            assert!(
                diff <= 0.02,
                "Mumbai night internal {name}: diff {diff} deg exceeds 0.02 deg gate"
            );
        }
        eprintln!("Mumbai night internal: max dependent sphuta diff {max_dep_diff:.3e} deg");
        let night_out = upagrahas(&eph, &ctx_night).unwrap();
        let night_gulika = night_out
            .iter()
            .find(|u| u.name == "Gulika")
            .expect("Mumbai night Gulika must be present");
        assert_eq!(night_gulika.source, GulikaSource::Approx);
        let ngdiff = angular_diff_deg(night_gulika.longitude_deg, mumbai.gulika_deg);
        eprintln!("Mumbai night internal Gulika diff {ngdiff:.3e} deg");
        assert!(
            ngdiff <= 0.002,
            "Mumbai night internal Gulika diff {ngdiff} deg exceeds 0.002 deg gate"
        );

        // Delhi synthetic pre-dawn night (1990-01-01 02:00 IST),
        // unsupplied: both upagrahas from the night route.
        let ctx_delhi_night =
            BirthCtx::new(2447892.3541666667, 5.5, 28.6139, 77.209, 186.8713637597008);
        let out = upagrahas(&eph, &ctx_delhi_night).unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "Maandi");
        assert_eq!(out[0].source, GulikaSource::Approx);
        let mdiff = angular_diff_deg(out[0].longitude_deg, 311.95197189874045);
        eprintln!("Delhi pre-dawn Maandi diff {mdiff:.3e} deg");
        assert!(
            mdiff <= 0.002,
            "Delhi pre-dawn Maandi diff {mdiff} deg exceeds 0.002 deg gate"
        );
        assert_eq!(out[0].sign, "Aq");
        assert_eq!(out[0].nakshatra, "Shatabhisha");
        assert_eq!(out[0].nakshatra_pada, 2);
        assert_eq!(out[0].house, Some(5));
        assert_eq!(out[1].name, "Gulika");
        assert_eq!(out[1].source, GulikaSource::Approx);
        let gdiff = angular_diff_deg(out[1].longitude_deg, 299.28717541810425);
        eprintln!("Delhi pre-dawn Gulika diff {gdiff:.3e} deg");
        assert!(
            gdiff <= 0.002,
            "Delhi pre-dawn Gulika diff {gdiff} deg exceeds 0.002 deg gate"
        );
        assert_eq!(out[1].sign, "Cp");
        assert_eq!(out[1].nakshatra, "Dhanishta");
        assert_eq!(out[1].nakshatra_pada, 2);
        assert_eq!(out[1].house, Some(4));
        let (_, skipped_dn, source_dn) = sphutas_report(&eph, &ctx_delhi_night);
        assert_eq!(source_dn, GulikaSource::Approx);
        assert!(
            skipped_dn.is_empty(),
            "Delhi pre-dawn skipped: {skipped_dn:?}"
        );
    }

    #[test]
    fn gulika_longitude_stub_day_night_alias_and_failure() {
        // Daytime Delhi stub (constant Sun): within 1.0 deg of the
        // oracle Gulika, like the other internal-route stub tests.
        let ctx = BirthCtx::new(JD_UT, TZ, LAT, LON, LAGNA);
        let g = gulika_longitude(&StubEphemeris, &ctx).unwrap();
        assert!(
            close(g, GULIKA_ORACLE, 1.0),
            "stub day gulika {g} vs oracle {GULIKA_ORACLE}"
        );
        // Internal-tier alias is the identical computation.
        assert_eq!(g, gulika_longitude_internal(&StubEphemeris, &ctx).unwrap());
        // Consistency: the unsupplied upagrahas Gulika entry is the
        // same internal value (resolve_gulika shares this route).
        let out = upagrahas(&StubEphemeris, &ctx).unwrap();
        let gu = out.iter().find(|u| u.name == "Gulika").unwrap();
        assert_eq!(gu.longitude_deg, g.rem_euclid(360.0));
        assert_eq!(gu.source, GulikaSource::Approx);
        // Pre-dawn night stub (Delhi 02:00): within 1.0 deg of the
        // Python night oracle Gulika (299.28717541810425).
        let jd_ut_night = 2447892.5 + 2.0 / 24.0 - TZ / 24.0;
        let ctx_night = BirthCtx::new(jd_ut_night, TZ, LAT, LON, LAGNA);
        let g_night = gulika_longitude(&StubEphemeris, &ctx_night).unwrap();
        assert!(
            close(g_night, 299.28717541810425, 1.0),
            "stub night gulika {g_night} vs oracle 299.28717541810425"
        );
        // Solver failure (NaN Sun) is an Err under both names.
        assert!(gulika_longitude(&NaNSunEphemeris, &ctx).is_err());
        assert!(gulika_longitude_internal(&NaNSunEphemeris, &ctx_night).is_err());
    }

    /// Real-ephemeris Gulika parity for the exported internal-tier
    /// functions (opt-in): gulika_longitude vs drik.gulika_raw
    /// (py -3.11, Swiss rise_trans) for Delhi day / Mumbai night /
    /// Sydney day (oracle_samples gulika_deg) plus the Delhi
    /// pre-dawn synthetic (299.28717541810425). Gate: 0.002 deg --
    /// the measured internal-route bound after the apparent-frame
    /// ascendant upgrade (max measured 1.529e-3 deg at Delhi
    /// daytime; night samples <=6.2e-4), still NOT the 0.001 deg
    /// supplied-exact gate. Actual diffs are printed.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_gulika_longitude_matches_drik_raw() {
        let Some(eph) = real_ephemeris_or_skip() else {
            return;
        };
        let check = |label: &str, ctx: &BirthCtx, want: f64| {
            let got = gulika_longitude(&eph, ctx).unwrap();
            let diff = angular_diff_deg(got, want);
            eprintln!("{label}: internal gulika {got:.6} vs drik {want:.6} diff {diff:.3e} deg");
            assert!(
                diff <= 0.002,
                "{label}: internal Gulika diff {diff} deg exceeds 0.002 deg measured gate"
            );
            assert_eq!(got, gulika_longitude_internal(&eph, ctx).unwrap());
        };
        for sample in oracle_samples() {
            let ctx = BirthCtx::new(
                sample.jd_ut,
                sample.tz_hours,
                sample.lat,
                sample.lon,
                sample.lagna_deg,
            );
            check(sample.label, &ctx, sample.gulika_deg);
        }
        // Delhi pre-dawn synthetic night (1990-01-01 02:00 IST).
        let ctx_delhi_night =
            BirthCtx::new(2447892.3541666667, 5.5, 28.6139, 77.209, 186.8713637597008);
        check("Delhi-pre-dawn", &ctx_delhi_night, 299.28717541810425);
    }

    /// Real-ephemeris exact-tier parity (opt-in): the exact APIs on
    /// the concrete Swiss backend vs `drik.gulika_raw` /
    /// `drik.maandi_raw` and the recorded service sphuta vectors, for
    /// Delhi day, Mumbai night, Sydney day, and the Delhi pre-dawn
    /// synthetic. Measured: upagraha max 4.514e-4 deg (Sydney),
    /// dependent sphuta max 4.063e-3 deg (9x sookshma_tri).
    /// Gates: exact upagrahas 0.001 deg, non-dependent sphutas
    /// 0.001 deg, dependent sphutas 0.006 deg. Exact sources must be
    /// `GulikaSource::ExactSwiss`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_upagrahas_exact_match_drik_raw() {
        let Some(eph) = real_ephemeris_or_skip() else {
            return;
        };
        // Maandi oracle longitudes parallel to oracle_samples() order.
        let maandi_lon = [29.604467081216427, 329.5322980345461, 333.3247824100109];
        let check = |label: &str,
                     ctx: &BirthCtx,
                     want_gulika: f64,
                     want_maandi: f64,
                     expected: Option<[f64; 14]>| {
            let g = gulika_longitude_exact(&eph, ctx).unwrap();
            let m = maandi_longitude_exact(&eph, ctx).unwrap();
            let gdiff = angular_diff_deg(g, want_gulika);
            let mdiff = angular_diff_deg(m, want_maandi);
            eprintln!("{label} exact Gulika diff {gdiff:.3e} deg, Maandi diff {mdiff:.3e} deg");
            assert!(
                gdiff <= 0.001,
                "{label} exact Gulika diff {gdiff} deg exceeds 0.001 deg"
            );
            assert!(
                mdiff <= 0.001,
                "{label} exact Maandi diff {mdiff} deg exceeds 0.001 deg"
            );
            let out = upagrahas_exact(&eph, ctx).unwrap();
            assert_eq!(out.len(), 2, "{label}");
            assert_eq!(out[0].name, "Maandi", "{label} service order");
            assert_eq!(
                out[0].source,
                GulikaSource::ExactSwiss,
                "{label} maandi source"
            );
            assert_eq!(out[1].name, "Gulika");
            assert_eq!(
                out[1].source,
                GulikaSource::ExactSwiss,
                "{label} gulika source"
            );
            assert!(angular_diff_deg(out[1].longitude_deg, g) <= 1e-9);
            assert!(angular_diff_deg(out[0].longitude_deg, m) <= 1e-9);
            if let Some(expected) = expected {
                let (values, skipped, source) = sphutas_report_exact(&eph, ctx).unwrap();
                assert_eq!(source, GulikaSource::ExactSwiss, "{label} sphutas source");
                assert!(skipped.is_empty(), "{label} skipped: {skipped:?}");
                assert_eq!(values.len(), 14);
                let mut max_dep = 0.0_f64;
                for (name, want) in SPHUTA_LIST.iter().zip(expected.iter()) {
                    let diff = angular_diff_deg(values[*name].longitude_deg, *want);
                    if GULIKA_DEPENDENT.contains(name) {
                        max_dep = max_dep.max(diff);
                        assert!(
                            diff <= 0.006,
                            "{label} exact {name}: diff {diff} deg exceeds 0.006 deg gate"
                        );
                    } else {
                        assert!(
                            diff <= 0.001,
                            "{label} exact {name}: diff {diff} deg exceeds 0.001 deg"
                        );
                    }
                }
                eprintln!("{label} exact: max dependent sphuta diff {max_dep:.3e} deg");
            }
        };
        for (sample, want_maandi) in oracle_samples().into_iter().zip(maandi_lon) {
            let ctx = BirthCtx::new(
                sample.jd_ut,
                sample.tz_hours,
                sample.lat,
                sample.lon,
                sample.lagna_deg,
            );
            check(
                sample.label,
                &ctx,
                sample.gulika_deg,
                want_maandi,
                Some(sample.expected),
            );
        }
        // Delhi pre-dawn synthetic night (1990-01-01 02:00 IST).
        let ctx_delhi_night =
            BirthCtx::new(2447892.3541666667, 5.5, 28.6139, 77.209, 186.8713637597008);
        check(
            "Delhi-pre-dawn",
            &ctx_delhi_night,
            299.28717541810425,
            311.95197189874045,
            None,
        );
    }
}
