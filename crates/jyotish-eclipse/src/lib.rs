// SPDX-License-Identifier: AGPL-3.0-or-later
//! Exact Swiss eclipse search, shaped for the hosted PyJHora
//! `next_eclipse` / `eclipses_in_year` service endpoints.
//!
//! # Design choice: concrete `&SwissEphemeris` (option (b))
//!
//! The exact eclipse entry points (`solar_eclipse_when_global`,
//! `solar_eclipse_when_local`, `lunar_eclipse_when`) are inherent
//! methods on `jyotish_ephem::SwissEphemeris`, not part of the
//! [`Ephemeris`] trait (which exposes only longitudes). This crate
//! therefore takes `&SwissEphemeris` concretely instead of inventing
//! a local trait or petitioning an ephem-crate trait extension:
//! the crate is pre-1.0 with no consumers yet, and the previous
//! generic longitude-only syzygy approximation (mean-node distance
//! limits, no subtypes/contacts) is **removed**, not kept as a
//! fallback — keeping both paths would double the API surface for
//! a result the service never produced. What remains generic is
//! only internal diagnostics (node distance / Moon-latitude
//! approximation / Sun altitude) computed from trait longitudes
//! at the exact Swiss peak instant.
//!
//! # Service-semantics mapping
//!
//! | Behaviour | Python service (`app/service.py`) | This crate |
//! |---|---|---|
//! | Solar search mode | LOCAL from a place (`sol_eclipse_when_loc`, service.py:947-948 via eclipse.py default) | `place = Some(..)` → `solar_eclipse_when_local`; `place = None` → `solar_eclipse_when_global` (service never searches global solar; documented extension) |
//! | Solar local "not visible this year" | C search looks **forward years** for the next visible eclipse (found=true with a later date) | forwarded verbatim: the returned event may fall in a later year; `Ok(None)` only if the C search itself returns none (rare) |
//! | Lunar search mode | GLOBAL (`lun_eclipse_when`), place supplies only the timezone | `lunar_eclipse_when` always; place (if any) supplies tz for local fields |
//! | Subtype string | eclipse.py:75-94 ordering (solar: hybrid > total > annular > partial; lunar: total > partial > penumbral) | [`solar_type_str`] / [`lunar_type_str`], same ordering on ephem `EclipseType` flags |
//! | Start/end | solar local `[first, max, fourth]`; solar global `[begin, max, end]`; lunar `[penumbral begin, …, penumbral end]` (service filters invalid tuples, year 1800..=2600) | `start_jd_ut`/`end_jd_ut` = first/last of those slots; lunar partial begin/end exposed separately as `partial_*_jd_ut` |
//! | Lunar maximum | service drops the bogus lunar max tuple (eclipse.py:199 omits the tz shift; service.py:956-975 filters implausible years, leaving `maximum_local = null`) | true maximum from the ephem slot mapping — deliberate divergence, documented in `jyotish_ephem::EclipseTimes`; `jd_ut_peak` is always the true maximum |
//! | `eclipses_in_year` filter | iterate from Jan 1 00:00 local, keep events whose local stamp year == year, advance cursor to end+1day, break past year end (service.py:1052-1078) | same iteration; filter on the **peak's** local year (service effectively filters lunar by penumbral-begin local year because its maximum is null — boundary-straddling lunar eclipses can therefore differ by one event; no vector sample straddles) |
//! | Backward search | service supports `backward=true` (`direction: "previous"`, service.py:948,975) | routed via ephem `*_at_direction(..., true)`; `eclipses_in_year` stays forward iteration (service semantics) |
//! | Magnitude | **not in the service contract**: the search wrappers unpack `retflag, tret, _` and discard the Swiss `attr` array (eclipse.py:132,139,189,198), so `next_eclipse` returns only type + contact times (service.py:959-981) | `magnitude` stays `None` (mirrors Python; not a porting omission — see "Magnitude" below) |
//!
//! Eclipse instants are ayanamsa-invariant, so the backend's
//! ayanamsa/node configuration does not affect results; the
//! instance's ephemeris path is applied by the ephem layer.
//!
//! # Magnitude (absent by contract; attr-based extension documented)
//!
//! PyJHora computes no eclipse magnitude: `jhora/panchanga/eclipse.py`
//! and `app/service.py` contain no magnitude or `swe_pheno` usage (the
//! search wrappers discard the C `attr` array via
//! `retflag, tret, _ = swe.sol_eclipse_when_loc(...)` /
//! `swe.sol_eclipse_when_glob(...)` / `swe.lun_eclipse_when(...)`,
//! eclipse.py:132,139,189,198). [`EclipseEvent::magnitude`] being
//! `None` is therefore the faithful service contract, not a porting
//! gap, and `swe_pheno` is deliberately not used (it is the wrong
//! source for eclipse magnitude).
//!
//! Swiss Ephemeris defines the authoritative values in the `attr`
//! array of the eclipse search calls (swecl.c doc blocks around
//! `swe_sol_eclipse_where` / `swe_sol_eclipse_when_loc`):
//! `attr[0]` fraction of solar diameter covered by the Moon
//! (magnitude, IMCCE), `attr[1]` ratio of lunar to solar diameter,
//! `attr[2]` obscuration (fraction of the solar disc covered),
//! `attr[7]` Moon-Sun angular separation, `attr[8]` NASA magnitude
//! (`= attr[0]` for partial, `= attr[1]` for annular/total). The
//! formula is `attr[0] = (r_sun + r_moon - separation) / (2 * r_sun)`
//! in apparent radii (swecl.c:1068-1077). Lunar eclipses use
//! `swe_lun_eclipse_how` attr: `attr[0]` umbral magnitude,
//! `attr[1]` penumbral magnitude, from the shadow-cone geometry
//! (swecl.c:3323-3345, including the 1/50 atmospheric enlargement and
//! the 0.99405/0.98813 NASA-agreement factors).
//!
//! Enabling magnitude is an additive extension that needs the ephem
//! layer to surface those attr slots: `jyotish_ephem::EclipseTimes`
//! currently carries only times + type flags (the local solar FFI
//! path already allocates a writable `attr[20]` buffer and discards
//! it). When that lands, map `attr` into
//! [`EclipseEvent::magnitude`] (`attr[0]` for local solar; `attr[0]`
//! umbral for lunar) and expose `attr[1]`/`attr[8]` as separate
//! extension fields rather than overloading one slot. Global solar
//! searches return no attr in this API (`swe_sol_eclipse_when_glob`
//! has none; only `swe_sol_eclipse_where` / `_when_loc` do), so
//! global-solar magnitude additionally needs a `where` call.

use jyotish_ephem::{EclipseTimes, EclipseType, Ephemeris, SwissEphemeris};

/// Sun planet id in [`Ephemeris::planet_longitude`] (diagnostics).
pub const SUN_ID: u8 = 0;
/// Moon planet id in [`Ephemeris::planet_longitude`] (diagnostics).
pub const MOON_ID: u8 = 1;
/// Rahu (mean node) planet id in [`Ephemeris::planet_longitude`].
pub const RAHU_ID: u8 = 7;

/// Mean Moon orbital inclination used for the latitude-approximation
/// diagnostic (degrees). Retained from the previous longitude-only
/// model; the peak instant itself is now exact Swiss.
pub const MOON_INCLINATION_DEG: f64 = 5.145396;

const MEAN_OBLIQUITY_DEG: f64 = 23.4392811;

/// Solar or lunar eclipse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EclipseKind {
    Solar,
    Lunar,
}

impl EclipseKind {
    /// Service spelling (`"solar"` / `"lunar"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            EclipseKind::Solar => "solar",
            EclipseKind::Lunar => "lunar",
        }
    }
}

/// Observer place, mirroring the place fields the service uses.
///
/// `lat_deg` is north-positive, `lon_deg` east-positive and
/// `tz_hours` is the fixed UTC offset used by the service profile.
/// `elevation_m` defaults to 0 (the `drik.Place` default the
/// service passes through).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub tz_hours: f64,
    pub elevation_m: f64,
}

impl Place {
    /// Validate and construct a place (elevation 0 m).
    ///
    /// Ranges match the REST query contract (`app/main.py:598-601`):
    /// latitude `-90..=90`, longitude `-180..=180`, timezone
    /// `-12..=14` hours.
    pub fn new(lat_deg: f64, lon_deg: f64, tz_hours: f64) -> Result<Self, String> {
        Self::new_with_elevation(lat_deg, lon_deg, tz_hours, 0.0)
    }

    /// Validate and construct a place with an elevation in metres
    /// (ephem local-solar search accepts -500..=25000 m).
    pub fn new_with_elevation(
        lat_deg: f64,
        lon_deg: f64,
        tz_hours: f64,
        elevation_m: f64,
    ) -> Result<Self, String> {
        let place = Self {
            lat_deg,
            lon_deg,
            tz_hours,
            elevation_m,
        };
        validate_place(place)?;
        Ok(place)
    }
}

fn validate_place(place: Place) -> Result<(), String> {
    if !place.lat_deg.is_finite()
        || !place.lon_deg.is_finite()
        || !place.tz_hours.is_finite()
        || !place.elevation_m.is_finite()
    {
        return Err("place latitude/longitude/timezone/elevation must be finite".to_string());
    }
    if !(-90.0..=90.0).contains(&place.lat_deg) {
        return Err(format!(
            "place latitude must be in -90..=90, got {}",
            place.lat_deg
        ));
    }
    if !(-180.0..=180.0).contains(&place.lon_deg) {
        return Err(format!(
            "place longitude must be in -180..=180, got {}",
            place.lon_deg
        ));
    }
    if !(-12.0..=14.0).contains(&place.tz_hours) {
        return Err(format!(
            "place timezone must be in -12..=14 hours, got {}",
            place.tz_hours
        ));
    }
    if !(-500.0..=25000.0).contains(&place.elevation_m) {
        return Err(format!(
            "place elevation must be in -500..=25000 m, got {}",
            place.elevation_m
        ));
    }
    Ok(())
}

/// Solar subtype string from ephem type flags, mirroring
/// `eclipse.py:_solar_type_str_from_retflag` (hybrid first, then
/// total, annular, partial; `"any"` when no subtype bit is set).
pub fn solar_type_str(t: &EclipseType) -> &'static str {
    if t.hybrid {
        "hybrid"
    } else if t.total {
        "total"
    } else if t.annular {
        "annular"
    } else if t.partial {
        "partial"
    } else {
        "any"
    }
}

/// Lunar subtype string from ephem type flags, mirroring
/// `eclipse.py:_lunar_type_str_from_retflag` (total > partial >
/// penumbral; `"any"` when no subtype bit is set).
pub fn lunar_type_str(t: &EclipseType) -> &'static str {
    if t.total {
        "total"
    } else if t.partial {
        "partial"
    } else if t.penumbral {
        "penumbral"
    } else {
        "any"
    }
}

/// One exact Swiss eclipse event.
///
/// The canonical instant is [`EclipseEvent::jd_ut_peak`] (the true
/// maximum, slot `tret[0]` in all three ephem layouts). Local
/// calendar fields are derived with the supplied place timezone
/// (UT when no place is supplied).
#[derive(Debug, Clone, PartialEq)]
pub struct EclipseEvent {
    /// Solar or lunar.
    pub kind: EclipseKind,
    /// Maximum-eclipse instant in UT Julian days.
    pub jd_ut_peak: f64,
    /// `jd_ut_peak + tz_hours/24`.
    pub jd_local_peak: f64,
    /// Local calendar year of the peak.
    pub local_year: i32,
    /// Local calendar date `(year, month, day)` of the peak.
    pub local_date: (i32, u32, u32),
    /// Local fractional hour (`0..24`) of the peak.
    pub local_hour: f64,
    /// Eclipse subtype string (`"hybrid"`/`"total"`/`"annular"`/
    /// `"partial"` for solar; `"total"`/`"partial"`/`"penumbral"`
    /// for lunar; `"any"` if no subtype bit is set).
    pub eclipse_type: Option<&'static str>,
    /// Eclipse magnitude.
    ///
    /// Always `None` here, faithfully mirroring the service contract:
    /// PyJHora's eclipse wrappers discard the Swiss `attr` array
    /// (`retflag, tret, _ = ...`, eclipse.py:132,139,189,198) and the
    /// service exposes only type + contact times
    /// (service.py:959-981). Not a porting omission, and deliberately
    /// not derived from `swe_pheno` (the wrong source). The
    /// authoritative values live in `attr[0]` (solar magnitude /
    /// lunar umbral magnitude), `attr[1]` and `attr[8]` (NASA); the
    /// ephem-layer attr surfacing follow-up described in the crate
    /// docs is the prerequisite for populating this field.
    pub magnitude: Option<f64>,
    /// Eclipse start: solar = first contact (local) / begin
    /// (global); lunar = penumbral begin. UT Julian day.
    pub start_jd_ut: Option<f64>,
    /// Eclipse end: solar = fourth contact (local) / end
    /// (global); lunar = penumbral end. UT Julian day.
    pub end_jd_ut: Option<f64>,
    /// Lunar partial-phase begin (UT). `None` for solar events.
    pub partial_start_jd_ut: Option<f64>,
    /// Lunar partial-phase end (UT). `None` for solar events.
    pub partial_end_jd_ut: Option<f64>,
    /// Moon's angular distance from the nearer node at the peak, in
    /// degrees (diagnostic from trait longitudes at the exact peak).
    pub node_distance_deg: f64,
    /// Moon ecliptic latitude approximation from the mean node and
    /// mean inclination at the peak, in degrees (diagnostic only;
    /// the event itself is exact Swiss).
    pub moon_latitude_deg_approx: f64,
    /// Geometric Sun altitude at the peak, for solar events with a
    /// supplied place (diagnostic; local solar visibility is
    /// already enforced by the Swiss local search).
    pub local_sun_altitude_deg: Option<f64>,
    /// `Some(altitude > 0)` for solar events with a place.
    pub local_sun_above_horizon: Option<bool>,
}

impl EclipseEvent {
    /// Local calendar year, convenience for service sorting.
    pub fn year_local(&self) -> i32 {
        self.local_year
    }
}

/// Build an [`EclipseEvent`] from exact ephem times plus diagnostics.
///
/// Pure slot mapping (unit-testable without an ephemeris):
/// solar `[start, peak, end]`, lunar `[penumbral_begin,
/// partial_begin, peak, partial_end, penumbral_end]`.
fn event_from_times(
    kind: EclipseKind,
    times: &EclipseTimes,
    place: Option<Place>,
    node_distance_deg: f64,
    moon_latitude_deg_approx: f64,
    local_sun_altitude_deg: Option<f64>,
) -> Result<EclipseEvent, String> {
    let t = &times.times_jd_ut;
    let (peak, start, end, partial_start, partial_end, eclipse_type) = match kind {
        EclipseKind::Solar => {
            if t.len() != 3 {
                return Err(format!(
                    "solar eclipse times must have 3 slots [start, peak, end], got {}",
                    t.len()
                ));
            }
            (
                t[1],
                t[0],
                t[2],
                None,
                None,
                solar_type_str(&times.eclipse_type),
            )
        }
        EclipseKind::Lunar => {
            if t.len() != 5 {
                return Err(format!(
                    "lunar eclipse times must have 5 slots [pen begin, partial begin, peak, partial end, pen end], got {}",
                    t.len()
                ));
            }
            // Penumbral lunar eclipses have no umbral partial phase;
            // pyswisseph leaves the partial slots as 0. Do not expose
            // those sentinel zeros as valid Julian days.
            (
                t[2],
                t[0],
                t[4],
                (t[1].is_finite() && t[1] > 0.0).then_some(t[1]),
                (t[3].is_finite() && t[3] > 0.0).then_some(t[3]),
                lunar_type_str(&times.eclipse_type),
            )
        }
    };
    let tz_hours = place.map(|p| p.tz_hours).unwrap_or(0.0);
    let jd_local_peak = peak + tz_hours / 24.0;
    let (year, month, day, hour) = local_parts(jd_local_peak);
    Ok(EclipseEvent {
        kind,
        jd_ut_peak: peak,
        jd_local_peak,
        local_year: year,
        local_date: (year, month, day),
        local_hour: hour,
        eclipse_type: Some(eclipse_type),
        magnitude: None,
        start_jd_ut: Some(start),
        end_jd_ut: Some(end),
        partial_start_jd_ut: partial_start,
        partial_end_jd_ut: partial_end,
        node_distance_deg,
        moon_latitude_deg_approx,
        local_sun_altitude_deg,
        local_sun_above_horizon: local_sun_altitude_deg.map(|a| a > 0.0),
    })
}

/// Node distance / latitude diagnostic at the exact peak instant,
/// from trait longitudes (mean node, mean inclination).
fn node_state<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<(f64, f64), String> {
    let moon = normalise(eph.planet_longitude(jd_ut, MOON_ID)?)?;
    let rahu = normalise(eph.planet_longitude(jd_ut, RAHU_ID)?)?;
    let ketu = (rahu + 180.0).rem_euclid(360.0);
    let distance = angular_distance_deg(moon, rahu).min(angular_distance_deg(moon, ketu));
    let inclination = MOON_INCLINATION_DEG.to_radians();
    let argument = (moon - rahu).to_radians();
    let latitude = (inclination.sin() * argument.sin())
        .asin()
        .to_degrees()
        .abs();
    Ok((distance, latitude))
}

fn build_event(
    eph: &SwissEphemeris,
    kind: EclipseKind,
    times: &EclipseTimes,
    place: Option<Place>,
) -> Result<EclipseEvent, String> {
    let peak = match kind {
        EclipseKind::Solar => times.times_jd_ut.get(1).copied(),
        EclipseKind::Lunar => times.times_jd_ut.get(2).copied(),
    }
    .ok_or_else(|| format!("eclipse times missing peak slot for kind {kind:?}"))?;
    let (node_distance, moon_latitude) = node_state(eph, peak)?;
    let altitude = match (kind, place) {
        (EclipseKind::Solar, Some(place)) => Some(sun_altitude_deg(eph, peak, place)?),
        _ => None,
    };
    event_from_times(kind, times, place, node_distance, moon_latitude, altitude)
}

/// Next/previous eclipse of `kind` relative to `jd_ut` (UT), exact
/// Swiss search in the requested direction.
///
/// * Solar with `place = Some(..)`: next/previous **visible from the
///   place** (the C search may skip years ahead/behind to the next
///   visible event; `Ok(None)` only if the C search finds nothing
///   further in that direction).
/// * Solar with `place = None`: next/previous global solar eclipse.
/// * Lunar: next/previous global lunar eclipse (`place` supplies
///   only the local-calendar fields).
///
/// Direction semantics mirror the service's `next_eclipse(...,
/// backward=...)` (`direction: "next"` / `"previous"`,
/// service.py:948,975), routed through the ephem
/// `*_at_direction` functions.
pub fn next_eclipse_after(
    eph: &SwissEphemeris,
    jd_ut: f64,
    kind: EclipseKind,
    place: Option<Place>,
    backward: bool,
) -> Result<Option<EclipseEvent>, String> {
    if !jd_ut.is_finite() {
        return Err(format!("jd_ut must be finite, got {jd_ut}"));
    }
    if let Some(place) = place {
        validate_place(place)?;
    }
    match kind {
        EclipseKind::Solar => match place {
            Some(place) => {
                let found = eph.solar_eclipse_when_local_at_direction(
                    jd_ut,
                    place.lat_deg,
                    place.lon_deg,
                    place.elevation_m,
                    backward,
                )?;
                match found {
                    Some(times) => Ok(Some(build_event(eph, kind, &times, Some(place))?)),
                    None => Ok(None),
                }
            }
            None => {
                let times = eph.solar_eclipse_when_global_at_direction(jd_ut, backward)?;
                Ok(Some(build_event(eph, kind, &times, None)?))
            }
        },
        EclipseKind::Lunar => {
            let times = eph.lunar_eclipse_when_at_direction(jd_ut, backward)?;
            Ok(Some(build_event(eph, kind, &times, place)?))
        }
    }
}

/// Hosted-service selection year for one eclipse event.
///
/// Mirrors `service.py::next_eclipse` + `eclipses_in_year` exactly:
/// * solar: times are already `(start, peak, end)` local tuples, so
///   `maximum_local` exists and the event's year is the local peak year.
/// * lunar: PyJHora's `eclipse.next_lunar_eclipse` adds `tz/24` to the
///   penumbral/partial contacts but **not** to `eclipse_max`; the service
///   wrapper sorts the valid (>1800) Gregorian tuples and exposes
///   `maximum_local = convs[1]` only when exactly three slots are valid
///   (penumbral: two sentinel partial slots are dropped). For partial/total
///   lunar eclipses all five are valid, `maximum_local` is `None`, and
///   `start_local` is `convs[0]` (the chronologically first tuple, often
///   the unshifted peak). `eclipses_in_year` filters on
///   `maximum_local or start_local`, reproduced here.
fn hosted_selection_year(event: &EclipseEvent, tz_hours: f64) -> i32 {
    match event.kind {
        EclipseKind::Solar => event.local_year,
        EclipseKind::Lunar => {
            let mut valid: Vec<f64> = Vec::with_capacity(5);
            let mut push = |jd: f64| {
                let (y, _, _, _) = local_parts(jd);
                if (1800..=2600).contains(&y) {
                    valid.push(jd);
                }
            };
            // penumbral begin and end carry tz/24.
            if let Some(v) = event.start_jd_ut {
                push(v + tz_hours / 24.0);
            }
            // partial contacts: pyswisseph sentinel 0 is filtered (<1800).
            if let Some(v) = event.partial_start_jd_ut {
                push(v + tz_hours / 24.0);
            } else {
                push(tz_hours / 24.0);
            }
            // eclipse_max is intentionally unshifted in PyJHora.
            push(event.jd_ut_peak);
            if let Some(v) = event.partial_end_jd_ut {
                push(v + tz_hours / 24.0);
            } else {
                push(tz_hours / 24.0);
            }
            if let Some(v) = event.end_jd_ut {
                push(v + tz_hours / 24.0);
            }
            valid.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let stamp = if valid.len() == 3 {
                valid[1]
            } else if valid.is_empty() {
                event.jd_ut_peak + tz_hours / 24.0
            } else {
                valid[0]
            };
            local_parts(stamp).0
        }
    }
}

/// All eclipses whose hosted-service selection year equals `year`,
/// mirroring `service.py::eclipses_in_year` (iterate from 1 January
/// local, advance to end + 1 day, stop past year end). The selection
/// year matches the hosted `maximum_local or start_local` rule; see
/// [`hosted_selection_year`] for the lunar timezone quirk preserved.
///
/// With `place = Some(..)`: solar events are place-visible ones
/// (e.g. Delhi 2026 -> no solar events), lunar events are the global
/// ones dated by the place timezone. With `place = None`: global
/// solar + global lunar, UT-dated (2026 -> 4 events).
///
/// Years outside `1800..=2600` are rejected to match the REST query
/// contract (`app/main.py:598`).
pub fn eclipses_in_year(
    eph: &SwissEphemeris,
    year: i32,
    place: Option<Place>,
) -> Result<Vec<EclipseEvent>, String> {
    if !(1800..=2600).contains(&year) {
        return Err(format!(
            "year must be in 1800..=2600 (service contract), got {year}"
        ));
    }
    if let Some(place) = place {
        validate_place(place)?;
    }
    let tz_hours = place.map(|p| p.tz_hours).unwrap_or(0.0);

    let mut events = Vec::new();
    for kind in [EclipseKind::Solar, EclipseKind::Lunar] {
        let mut cursor = jd_local_from_ymd(year, 1, 1) - tz_hours / 24.0;
        for _ in 0..10 {
            let Some(event) = next_eclipse_after(eph, cursor, kind, place, false)? else {
                break;
            };
            if hosted_selection_year(&event, tz_hours) == year {
                events.push(event.clone());
            }
            let end = event.end_jd_ut.unwrap_or(event.jd_ut_peak);
            cursor = end + 1.0; // service advances to end + 1 day
            if local_parts(cursor + tz_hours / 24.0).0 > year {
                break;
            }
        }
    }

    events.sort_by(|a, b| {
        a.jd_ut_peak
            .partial_cmp(&b.jd_ut_peak)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(events)
}

fn normalise(degrees: f64) -> Result<f64, String> {
    if !degrees.is_finite() {
        return Err(format!(
            "ephemeris returned a non-finite longitude ({degrees}); cannot build eclipse diagnostics"
        ));
    }
    Ok(degrees.rem_euclid(360.0))
}

fn angular_distance_deg(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

// ---------------------------------------------------------------------------
// Local calendar / solar-altitude diagnostics
// ---------------------------------------------------------------------------

fn days_from_civil(y_in: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y_in - 1 } else { y_in };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z_in: i64) -> (i64, i64, i64) {
    let z = z_in + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let d = doy - (153 * mp + 2) / 5 + 1;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn jd_local_from_ymd(year: i32, month: u32, day: u32) -> f64 {
    days_from_civil(year as i64, month as i64, day as i64) as f64 + 2440588.0 - 0.5
}

fn local_parts(jd_local: f64) -> (i32, u32, u32, f64) {
    let shifted = jd_local + 0.5;
    let jdn = shifted.floor() as i64;
    let fraction = shifted - jdn as f64;
    let (y, m, d) = civil_from_days(jdn - 2440588);
    (y as i32, m as u32, d as u32, fraction * 24.0)
}

/// Greenwich mean sidereal time, Meeus polynomial (mean, no nutation).
fn gmst_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let g = 280.46061837 + 360.98564736629 * (jd_ut - 2451545.0) + 0.000387933 * t * t
        - t * t * t / 38_710_000.0;
    g.rem_euclid(360.0)
}

/// Linear Lahiri ayanamsa approximation (same model used by the
/// panchanga crate for its sunrise diagnostics).
fn lahiri_ayanamsa_deg(jd_ut: f64) -> f64 {
    22.460372 + 1.39133327 * (jd_ut - 2415020.5) / 36525.0
}

/// Geometric Sun altitude at `jd_ut`, using the sidereal Sun
/// longitude plus a linear Lahiri ayanamsa for the tropical
/// longitude. Diagnostic only (visibility for local solar events
/// is already enforced by the Swiss local search).
fn sun_altitude_deg<E: Ephemeris>(eph: &E, jd_ut: f64, place: Place) -> Result<f64, String> {
    let sun_sidereal = normalise(eph.planet_longitude(jd_ut, SUN_ID)?)?;
    let lon = (sun_sidereal + lahiri_ayanamsa_deg(jd_ut)).to_radians();
    let eps = MEAN_OBLIQUITY_DEG.to_radians();
    let ra = (eps.cos() * lon.sin())
        .atan2(lon.cos())
        .to_degrees()
        .rem_euclid(360.0);
    let dec = (eps.sin() * lon.sin()).asin().to_degrees();
    let lat = place.lat_deg.to_radians();
    let dec = dec.to_radians();
    let hour_angle = (gmst_deg(jd_ut) + place.lon_deg - ra).to_radians();
    Ok(
        (lat.sin() * dec.sin() + lat.cos() * dec.cos() * hour_angle.cos())
            .clamp(-1.0, 1.0)
            .asin()
            .to_degrees(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::AyanamsaMode;

    fn etype(
        total: bool,
        annular: bool,
        hybrid: bool,
        partial: bool,
        penumbral: bool,
    ) -> EclipseType {
        EclipseType {
            total,
            annular,
            hybrid,
            partial,
            penumbral,
            central: false,
            noncentral: false,
            raw_bits: 0,
        }
    }

    #[test]
    fn subtype_string_ordering_matches_eclipse_py() {
        // Solar: hybrid > total > annular > partial > "any".
        assert_eq!(
            solar_type_str(&etype(true, true, true, true, false)),
            "hybrid"
        );
        assert_eq!(
            solar_type_str(&etype(true, true, false, false, false)),
            "total"
        );
        assert_eq!(
            solar_type_str(&etype(false, true, false, true, false)),
            "annular"
        );
        assert_eq!(
            solar_type_str(&etype(false, false, false, true, false)),
            "partial"
        );
        assert_eq!(
            solar_type_str(&etype(false, false, false, false, true)),
            "any"
        );
        // Lunar: total > partial > penumbral > "any".
        assert_eq!(
            lunar_type_str(&etype(true, true, false, true, true)),
            "total"
        );
        assert_eq!(
            lunar_type_str(&etype(false, false, false, true, true)),
            "partial"
        );
        assert_eq!(
            lunar_type_str(&etype(false, false, false, false, true)),
            "penumbral"
        );
        assert_eq!(
            lunar_type_str(&etype(false, true, false, false, false)),
            "any"
        );
    }

    #[test]
    fn fabricated_solar_times_build_event_fields() {
        // 2026-02-17 annular (global slots from the ephem oracle test).
        let times = EclipseTimes {
            eclipse_type: EclipseType {
                annular: true,
                central: true,
                raw_bits: 9,
                ..Default::default()
            },
            times_jd_ut: vec![2461088.914433194, 2461089.008255466, 2461089.102540265],
        };
        let ev = event_from_times(EclipseKind::Solar, &times, None, 3.0, 0.5, None).unwrap();
        assert_eq!(ev.kind, EclipseKind::Solar);
        assert_eq!(ev.eclipse_type, Some("annular"));
        assert_eq!(ev.jd_ut_peak, 2461089.008255466);
        assert_eq!(ev.start_jd_ut, Some(2461088.914433194));
        assert_eq!(ev.end_jd_ut, Some(2461089.102540265));
        assert_eq!(ev.partial_start_jd_ut, None);
        assert_eq!(ev.partial_end_jd_ut, None);
        assert_eq!(ev.magnitude, None);
        assert_eq!(ev.local_year, 2026);
        assert_eq!(ev.local_date, (2026, 2, 17));
    }

    #[test]
    fn fabricated_lunar_times_build_event_fields() {
        // 2026-03-03 total lunar (ephem oracle slots).
        let times = EclipseTimes {
            eclipse_type: EclipseType {
                total: true,
                raw_bits: 4,
                ..Default::default()
            },
            times_jd_ut: vec![
                2461102.864166901,
                2461102.909781199,
                2461102.981727057,
                2461103.053676786,
                2461103.099392476,
            ],
        };
        let place = Place::new(28.6139, 77.209, 5.5).unwrap();
        let ev = event_from_times(EclipseKind::Lunar, &times, Some(place), 1.0, 0.2, None).unwrap();
        assert_eq!(ev.eclipse_type, Some("total"));
        assert_eq!(ev.jd_ut_peak, 2461102.981727057);
        assert_eq!(ev.start_jd_ut, Some(2461102.864166901));
        assert_eq!(ev.partial_start_jd_ut, Some(2461102.909781199));
        assert_eq!(ev.partial_end_jd_ut, Some(2461103.053676786));
        assert_eq!(ev.end_jd_ut, Some(2461103.099392476));
        assert_eq!(ev.local_year, 2026);
        assert_eq!(ev.local_date, (2026, 3, 3));
        // Wrong slot counts are errors, not panics.
        let bad = EclipseTimes {
            eclipse_type: EclipseType::default(),
            times_jd_ut: vec![2461102.0],
        };
        assert!(event_from_times(EclipseKind::Lunar, &bad, None, 0.0, 0.0, None).is_err());
        assert!(event_from_times(EclipseKind::Solar, &bad, None, 0.0, 0.0, None).is_err());
    }

    #[test]
    fn hosted_selection_year_uses_unshifted_lunar_peak_and_start_rules() {
        // Lunar partial eclipse straddling local year boundary:
        // penumbral begin 2009-12-31 19:23 IST (13:53 UT), unshifted
        // peak 2009-12-31 19:23 "UT-as-local" (also 2009), penumbral end
        // 2010-01-01 02:58 IST. valid[0] is the earlier of
        // (peak_ut-as-local, begin local) -> year 2009.
        let place = Place::new(28.6139, 77.209, 5.5).unwrap();
        let tz = 5.5;
        let pen_begin = jd_local_from_ymd(2009, 12, 31) + (19.0 + 23.0 / 60.0) / 24.0 - tz / 24.0;
        let pen_end = jd_local_from_ymd(2010, 1, 1) + (2.0 + 58.0 / 60.0) / 24.0 - tz / 24.0;
        // unshifted peak (UT clock) local year 2009
        let peak = jd_local_from_ymd(2009, 12, 31) + (19.0 + 22.0 / 60.0) / 24.0;
        let times = EclipseTimes {
            eclipse_type: EclipseType {
                partial: true,
                penumbral: true,
                raw_bits: 0,
                ..Default::default()
            },
            times_jd_ut: vec![
                pen_begin,
                pen_begin + 0.02,
                peak,
                pen_end - 0.02,
                pen_end,
            ],
        };
        let ev = event_from_times(EclipseKind::Lunar, &times, Some(place), 0.0, 0.0, None).unwrap();
        assert_eq!(ev.local_year, 2010, "true local peak year");
        assert_eq!(hosted_selection_year(&ev, tz), 2009);

        // Penumbral event: only 3 valid slots (partial sentinels zero);
        // wrapper stamp = sorted valid[1]. With all slots in one year
        // this exercises the len==3 branch without year ambiguity.
        let times = EclipseTimes {
            eclipse_type: EclipseType {
                penumbral: true,
                raw_bits: 0,
                ..Default::default()
            },
            times_jd_ut: vec![
                jd_local_from_ymd(2009, 2, 9) + 0.6,
                0.0,
                jd_local_from_ymd(2009, 2, 9) + 0.61,
                0.0,
                jd_local_from_ymd(2009, 2, 9) + 0.92,
            ],
        };
        let ev = event_from_times(EclipseKind::Lunar, &times, Some(place), 0.0, 0.0, None).unwrap();
        assert_eq!(hosted_selection_year(&ev, tz), 2009);
    }

    #[test]
    fn invalid_inputs_are_errors() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        // Backward search is supported (direction routing); invalid
        // inputs still error before any FFI call.
        let err = next_eclipse_after(&eph, f64::NAN, EclipseKind::Solar, None, true).unwrap_err();
        assert!(err.contains("finite"), "{err}");
        assert!(next_eclipse_after(&eph, f64::NAN, EclipseKind::Solar, None, false).is_err());
        assert!(next_eclipse_after(&eph, f64::INFINITY, EclipseKind::Lunar, None, false).is_err());
        assert!(eclipses_in_year(&eph, 1700, None).is_err());
        assert!(eclipses_in_year(&eph, 2700, None).is_err());
        assert!(Place::new(91.0, 0.0, 0.0).is_err());
        assert!(Place::new(0.0, 181.0, 0.0).is_err());
        assert!(Place::new(0.0, 0.0, 15.0).is_err());
        assert!(Place::new_with_elevation(0.0, 0.0, 0.0, 30000.0).is_err());
    }

    /// Real-ephemeris oracle cross-check (exact Swiss functions).
    /// Enable with:
    /// `$env:JHORA_EPHE_DIR='D:\Astrology\PyJHora-HF-Space\jhora\data\ephe'`
    /// `cargo test --manifest-path crates/jyotish-eclipse/Cargo.toml -- --ignored --nocapture`
    ///
    /// Expected (pyswisseph oracle, recorded in jyotish-ephem tests):
    /// global 2026: 4 events; first solar 2026-02-17 annular peak
    /// JD 2461089.008255466; lunar 2026-03-03 total peak
    /// JD 2461102.981727057. Delhi-local 2026: solar [] (both 2026
    /// solars skipped by the local forward search), lunar 2.
    /// Next Delhi-visible solar from 2026-01-01 UT: peak
    /// JD 2461619.957884 (2027).
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_exact_eclipse_search() {
        let ephe_dir = std::env::var("JHORA_EPHE_DIR")
            .unwrap_or_else(|_| r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe".to_string());
        if !std::path::Path::new(&ephe_dir).exists() {
            eprintln!("skipping eclipse oracle test: {ephe_dir} not present");
            return;
        }
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let delhi = Place::new(28.6139, 77.209, 5.5).unwrap();

        // Global 2026: 4 events, exact peaks/types.
        let global2026 = eclipses_in_year(&eph, 2026, None).unwrap();
        eprintln!("2026 global: {global2026:?}");
        assert_eq!(global2026.len(), 4, "global 2026 count");
        assert_eq!(global2026[0].kind, EclipseKind::Solar);
        assert_eq!(global2026[0].eclipse_type, Some("annular"));
        assert!(
            (global2026[0].jd_ut_peak - 2461089.008255466).abs() <= 1e-4,
            "first solar peak {}",
            global2026[0].jd_ut_peak
        );
        assert_eq!(global2026[1].kind, EclipseKind::Lunar);
        assert_eq!(global2026[1].eclipse_type, Some("total"));
        assert!(
            (global2026[1].jd_ut_peak - 2461102.981727057).abs() <= 1e-4,
            "first lunar peak {}",
            global2026[1].jd_ut_peak
        );
        assert!(global2026[1].partial_start_jd_ut.is_some());
        assert!(global2026.iter().all(|e| e.magnitude.is_none()));

        // Delhi-local 2026: solar [] (local forward search skips to
        // 2027), lunar == 2.
        let delhi2026 = eclipses_in_year(&eph, 2026, Some(delhi)).unwrap();
        eprintln!("2026 Delhi-local: {delhi2026:?}");
        assert_eq!(
            delhi2026
                .iter()
                .filter(|e| e.kind == EclipseKind::Solar)
                .count(),
            0,
            "Delhi 2026 solar must be empty"
        );
        assert_eq!(
            delhi2026
                .iter()
                .filter(|e| e.kind == EclipseKind::Lunar)
                .count(),
            2,
            "Delhi 2026 lunar count"
        );

        // Next Delhi-visible solar from 2026-01-01 UT -> 2027 event.
        let next = next_eclipse_after(&eph, 2461041.5, EclipseKind::Solar, Some(delhi), false)
            .unwrap()
            .expect("later Delhi-visible solar exists");
        assert!(
            (next.jd_ut_peak - 2461619.957884).abs() <= 1e-4,
            "Delhi next solar peak {} vs 2461619.957884",
            next.jd_ut_peak
        );
        assert_eq!(next.local_year, 2027);

        // Backward: previous Delhi-visible solar from 2026-01-01 UT
        // (ephem-verified peak JD 2459878.0003631604, partial) and
        // previous lunar (2025-09-07 total, peak JD 2460926.258220985).
        let prev_solar = next_eclipse_after(&eph, 2461041.5, EclipseKind::Solar, Some(delhi), true)
            .unwrap()
            .expect("previous Delhi-visible solar exists");
        assert!(
            (prev_solar.jd_ut_peak - 2459878.0003631604).abs() <= 1e-4,
            "backward Delhi solar peak {}",
            prev_solar.jd_ut_peak
        );
        assert_eq!(prev_solar.eclipse_type, Some("partial"));
        assert!(prev_solar.jd_ut_peak < 2461041.5);
        let prev_lunar = next_eclipse_after(&eph, 2461041.5, EclipseKind::Lunar, None, true)
            .unwrap()
            .expect("previous lunar exists");
        assert!(
            (prev_lunar.jd_ut_peak - 2460926.258220985).abs() <= 1e-4,
            "backward lunar peak {}",
            prev_lunar.jd_ut_peak
        );
        assert_eq!(prev_lunar.eclipse_type, Some("total"));

        // Hosted `maximum_local or start_local` selection-year rule on
        // year-straddling lunar eclipses (service.py::eclipses_in_year):
        // Delhi 2009 includes the 2009-12-31 partial lunar eclipse whose
        // peak is 2010-01-01 local -> 5 events; Delhi 2010 excludes it
        // -> 3 events (oracle service output verified 2009/2010).
        let delhi2009 = eclipses_in_year(&eph, 2009, Some(delhi)).unwrap();
        let delhi2010 = eclipses_in_year(&eph, 2010, Some(delhi)).unwrap();
        assert_eq!(delhi2009.len(), 5, "Delhi 2009 hosted count");
        assert_eq!(delhi2010.len(), 3, "Delhi 2010 hosted count");

        // 1990 global first solar (regression vs previous syzygy test).
        let g1990 = eclipses_in_year(&eph, 1990, None).unwrap();
        assert_eq!(g1990.len(), 4, "global 1990 count");
        assert_eq!(g1990[0].kind, EclipseKind::Solar);
        assert!(
            (g1990[0].jd_ut_peak - 2447918.312773891).abs() <= 1e-3,
            "1990 first solar peak {}",
            g1990[0].jd_ut_peak
        );
    }
}
