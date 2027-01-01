// SPDX-License-Identifier: AGPL-3.0-or-later
//! Service layer: handler functions taking a parsed JSON request value
//! and returning a `serde_json::Value` shaped like the hosted Python
//! service (`app/service.py` / `app/main.py` contracts).
//!
//! Wiring (real calls): chart core/rasi/varga (`jyotish-ephem` +
//! `jyotish-core` + own ascendant), ashtakavarga + bhava arudhas /
//! bhava-madhya / varnada (`jyotish-chart`), Vimshottari + graha dasha
//! dispatcher (`jyotish-dashas`), panchanga/muhurta (`jyotish-panchanga`),
//! sphutas/doshas/argala (`jyotish-sphuta`), yogas (`jyotish-yogas`),
//! longevity (`jyotish-longevity`), compatibility (`jyotish-match`),
//! strengths (`jyotish-strengths`), rasi dashas
//! (`jyotish-rasi-dashas::rasi_dasha_rows_at_place`), annual dashas +
//! Sudarsana (`jyotish-annual::*_at_place`).
//!
//! Stubbed with `ApiError::NotIntegrated` (501, never fabricated data):
//! search_city. Profile limits: `node_type` `"True"`/`"Mean"` map to
//! `jyotish_ephem::NodeMode` (see [`ProfileParsed::node_mode`]);
//! supported ayanamsa modes are those mapped in
//! [`ProfileParsed::ayanamsa_mode`], including Tropical,
//! SuryaSiddhanta, SsCitra and the PyJHora `True-Lahiri` alias of
//! TrueChitra. The ascendant is computed from the concrete Swiss
//! backend via `jyotish_chart::ascendant_at` (`swe_houses_ex('P')`
//! under the profile's ayanamsa), so lagna and planets share one frame;
//! only stub test backends use the legacy Lahiri approximation (see
//! [`lagna_for`]). `dasha_year` is applied to Vimshottari and graha
//! dasha lengths via `DashaYearMode`; rasi and annual dashas stay on
//! their fixed year model in this release (documented limitation).
//! `upagrahas` (Maandi/Gulika) come from the exact Swiss rise/set tier
//! when available, else `jyotish-sphuta`'s day/night route (classical
//! true-night intervals, so night births also emit both points);
//! `jaimini.chara_karakas` mirrors the hosted service output (`[]` —
//! its `_karakas_block` cannot parse the engine's id list).

use serde_json::{json, Map, Value};

use jyotish_core::{
    house_from, jd_local_to_tuple, nakshatra_pada, sign_of_longitude, tuple_to_jd_local,
    NAKSHATRA_NAMES, SIGN_CODES,
};
use jyotish_dashas::DashaYearMode;
use jyotish_ephem::{AyanamsaMode, Ephemeris};

use crate::error::{internal_err, ApiError};

pub const PLANET_NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

/// Full PyJHora `const.division_chart_factors` set excluding D1.
pub const ALL_VARGAS: [u32; 23] = [
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144, 150,
];

const SIGN_LORD_NAMES: [&str; 12] = [
    "Mars", "Venus", "Mercury", "Moon", "Sun", "Mercury", "Venus", "Mars", "Jupiter", "Saturn",
    "Saturn", "Jupiter",
];
const DEFAULT_MODULES: [&str; 5] = ["core", "vargas", "dasha", "ashtakavarga", "transits"];

fn r6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn eph_err(e: String) -> ApiError {
    internal_err("EphemerisError", &e)
}

// ---------------------------------------------------------------------------
// Request parsing (BirthIn / ProfileIn mirrors)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ParsedBirth {
    pub date: String,
    pub time: String,
    pub city: Option<String>,
    pub place_name: String,
    pub lat: f64,
    pub lon: f64,
    pub tz: f64,
    pub jd_local: f64,
    pub jd_ut: f64,
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub frac_hour: f64,
}

fn req_str(obj: &Map<String, Value>, key: &str) -> Result<String, ApiError> {
    match obj.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(_) => Err(ApiError::validation(format!("{key} must be a string"))),
        None => Err(ApiError::validation(format!("{key} is required"))),
    }
}

fn req_num(obj: &Map<String, Value>, key: &str) -> Result<f64, ApiError> {
    match obj.get(key) {
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| ApiError::validation(format!("{key} must be a finite number"))),
        None => Err(ApiError::validation(format!("{key} is required"))),
    }
}

fn tz_from(obj: &Map<String, Value>) -> Result<f64, ApiError> {
    // Null on the primary field must fall back to the `timezone` alias
    // (hosted Pydantic ``as_dict`` does the same).
    let tz = obj
        .get("timezone_offset_hours")
        .filter(|v| !v.is_null())
        .or_else(|| obj.get("timezone").filter(|v| !v.is_null()))
        .ok_or_else(|| ApiError::validation("timezone_offset_hours (or timezone) is required"))?
        .as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| ApiError::validation("timezone_offset_hours must be a finite number"))?;
    if !(-12.0..=14.0).contains(&tz) {
        return Err(ApiError::validation(
            "timezone_offset_hours must be between -12 and 14",
        ));
    }
    Ok(tz)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parse `DD/MM/YYYY` + `HH:MM[:SS]` into `(y, m, d, frac_hour)`.
fn parse_date_time(date: &str, time: &str) -> Result<(i64, i64, i64, f64), ApiError> {
    let dparts: Vec<&str> = date.split('/').collect();
    if dparts.len() != 3 {
        return Err(ApiError::validation(format!(
            "date must be DD/MM/YYYY: {date}"
        )));
    }
    let nums: Vec<i64> = dparts
        .iter()
        .map(|p| p.trim().parse::<i64>())
        .collect::<Result<_, _>>()
        .map_err(|_| ApiError::validation(format!("date must be numeric: {date}")))?;
    let (day, month, year) = (nums[0], nums[1], nums[2]);
    if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
        return Err(ApiError::validation(format!(
            "invalid calendar date: {date}"
        )));
    }
    let tparts: Vec<&str> = time.split(':').collect();
    if !(2..=3).contains(&tparts.len()) {
        return Err(ApiError::validation(format!(
            "time must be HH:MM or HH:MM:SS: {time}"
        )));
    }
    let h: i64 = tparts[0]
        .trim()
        .parse()
        .map_err(|_| ApiError::validation(format!("invalid time: {time}")))?;
    let mi: i64 = tparts[1]
        .trim()
        .parse()
        .map_err(|_| ApiError::validation(format!("invalid time: {time}")))?;
    let sec: i64 = if tparts.len() == 3 {
        tparts[2]
            .trim()
            .parse()
            .map_err(|_| ApiError::validation(format!("invalid time: {time}")))?
    } else {
        0
    };
    if !(0..=23).contains(&h) || !(0..=59).contains(&mi) || !(0..=59).contains(&sec) {
        return Err(ApiError::validation(format!("invalid time: {time}")));
    }
    Ok((
        year,
        month,
        day,
        h as f64 + mi as f64 / 60.0 + sec as f64 / 3600.0,
    ))
}

fn validate_lat_lon(lat: f64, lon: f64) -> Result<(), ApiError> {
    if !(-90.0..=90.0).contains(&lat) {
        return Err(ApiError::validation("lat must be between -90 and 90"));
    }
    if !(-180.0..=180.0).contains(&lon) {
        return Err(ApiError::validation("lon must be between -180 and 180"));
    }
    Ok(())
}

fn make_birth(
    date: String,
    time: String,
    city: Option<String>,
    place_name: String,
    lat: f64,
    lon: f64,
    tz: f64,
) -> Result<ParsedBirth, ApiError> {
    validate_lat_lon(lat, lon)?;
    let (year, month, day, frac_hour) = parse_date_time(&date, &time)?;
    let jd_local = tuple_to_jd_local((year, month, day, frac_hour));
    Ok(ParsedBirth {
        date,
        time,
        city,
        place_name,
        lat,
        lon,
        tz,
        jd_local,
        jd_ut: jd_local - tz / 24.0,
        year,
        month,
        day,
        frac_hour,
    })
}

/// Parse a hosted `BirthIn` object.
pub fn parse_birth(v: &Value) -> Result<ParsedBirth, ApiError> {
    let obj = v
        .as_object()
        .ok_or_else(|| ApiError::validation("birth_data must be an object"))?;
    let date = req_str(obj, "date")?;
    let time = req_str(obj, "time")?;
    let lat = req_num(obj, "lat")?;
    let lon = req_num(obj, "lon")?;
    let tz = tz_from(obj)?;
    let city = match obj.get("city") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        Some(_) => return Err(ApiError::validation("city must be a string")),
    };
    let place_name = city.clone().unwrap_or_else(|| "Custom".to_string());
    make_birth(date, time, city, place_name, lat, lon, tz)
}

pub(crate) fn birth_data_of(req: &Value) -> Result<&Value, ApiError> {
    req.get("birth_data")
        .ok_or_else(|| ApiError::validation("birth_data is required"))
}

/// Parsed hosted `ProfileIn` (Traditional/Classical defaults:
/// Lahiri/Mean/WholeSign/Sidereal365.256363004, dasha_start=birth).
#[derive(Debug, Clone)]
pub struct ProfileParsed {
    pub ayanamsa: String,
    pub node_type: String,
    pub house_system: String,
    pub dasha_year: String,
    pub dasha_start: String,
}

impl Default for ProfileParsed {
    fn default() -> Self {
        ProfileParsed {
            ayanamsa: "Lahiri".to_string(),
            node_type: "Mean".to_string(),
            house_system: "WholeSign".to_string(),
            dasha_year: "Sidereal365.256363004".to_string(),
            dasha_start: "birth".to_string(),
        }
    }
}

impl ProfileParsed {
    /// Echo object as in hosted chart payloads (plus `dasha_start`).
    pub fn echo(&self) -> Value {
        json!({
            "ayanamsa": self.ayanamsa,
            "node_type": self.node_type,
            "house_system": self.house_system,
            "dasha_year": self.dasha_year,
            "dasha_start": self.dasha_start,
        })
    }

    /// Whether Vimshottari dasha start dates should be clamped to the
    /// birth instant (`"birth"`, default) or retain the pre-birth
    /// theoretical start (`"pre_birth"` / `"pre-birth"`).
    pub fn clamp_dasha_to_birth(&self) -> Result<bool, ApiError> {
        let key: String = self
            .dasha_start
            .to_lowercase()
            .chars()
            .filter(|c| *c != ' ' && *c != '-' && *c != '_')
            .collect();
        match key.as_str() {
            "birth" | "frombirth" => Ok(true),
            "prebirth" | "theoretical" => Ok(false),
            _ => Err(ApiError::validation(format!(
                "Unsupported dasha_start: {} (supported: birth, pre_birth)",
                self.dasha_start
            ))),
        }
    }

    /// Map `node_type` to the ephemeris node mode. Hosted spellings:
    /// `setup_profile` treats `node_type.lower() == "true"` as true
    /// nodes and everything else as mean; here `"True"`/`"true"` (any
    /// case) -> `NodeMode::True`, `"Mean"` (any case, incl. the absent
    /// default) -> `NodeMode::Mean`, anything else is a 422.
    pub fn node_mode(&self) -> Result<jyotish_ephem::NodeMode, ApiError> {
        let v = self.node_type.trim();
        if v.eq_ignore_ascii_case("true") {
            Ok(jyotish_ephem::NodeMode::True)
        } else if v.eq_ignore_ascii_case("mean") {
            Ok(jyotish_ephem::NodeMode::Mean)
        } else {
            Err(ApiError::validation(format!(
                "Unsupported node_type: {} (supported: Mean, True)",
                self.node_type
            )))
        }
    }

    /// Map to the Rust ephemeris ayanamsa mode, validating profile
    /// features the Rust backend cannot honour yet. (Node selection is
    /// separate: see [`ProfileParsed::node_mode`].)
    ///
    /// `True-Lahiri` is an alias of True Chitra because PyJHora maps
    /// `"TRUE_LAHIRI"` to `swe.SIDM_TRUE_CITRA`
    /// (`jhora/const.py`, `AYANAMSA_MAP`); Swiss Ephemeris has no
    /// separate true-Lahiri sidereal mode.
    pub fn ayanamsa_mode(&self) -> Result<AyanamsaMode, ApiError> {
        // `profile.house_system` is accepted and echoed like the hosted
        // service (which does not switch chart_core/bhava_chalit on it).
        // Alternate bhava systems are selected per request through
        // `/ext/chart/bhava-spans` method or PyJHora house codes.
        let key: String = self
            .ayanamsa
            .to_lowercase()
            .chars()
            .filter(|c| *c != ' ' && *c != '-' && *c != '_')
            .collect();
        match key.as_str() {
            "lahiri" => Ok(AyanamsaMode::Lahiri),
            "raman" => Ok(AyanamsaMode::Raman),
            "kp" | "krishnamurti" => Ok(AyanamsaMode::Kp),
            "yukteshwar" => Ok(AyanamsaMode::Yukteshwar),
            "truechitra" => Ok(AyanamsaMode::TrueChitra),
            "truepushya" | "pushyapaksha" => Ok(AyanamsaMode::TruePushya),
            "fagan" | "faganbradley" => Ok(AyanamsaMode::FaganBradley),
            "tropical" => Ok(AyanamsaMode::Tropical),
            "suryasiddhanta" => Ok(AyanamsaMode::SuryaSiddhanta),
            "sscitra" => Ok(AyanamsaMode::SsCitra),
            // PyJHora const.py: "TRUE_LAHIRI": swe.SIDM_TRUE_CITRA.
            "truelahiri" => Ok(AyanamsaMode::TrueChitra),
            // Remaining const.available_ayanamsa_modes Swiss keys.
            "ushashashi" => Ok(AyanamsaMode::Ushashashi),
            "suryasiddhantamsun" => Ok(AyanamsaMode::SuryaSiddhantaMsun),
            "aryabhata" => Ok(AyanamsaMode::Aryabhata),
            "aryabhatamsun" => Ok(AyanamsaMode::AryabhataMsun),
            "ssrevati" => Ok(AyanamsaMode::SsRevati),
            "truerevati" => Ok(AyanamsaMode::TrueRevati),
            "truemula" => Ok(AyanamsaMode::TrueMula),
            "kpsenthil" | "krishnamurtivp291" => Ok(AyanamsaMode::KpSenthil),
            _ => Err(ApiError::validation(format!(
                "Unsupported ayanamsa: {} (supported: Lahiri, Raman, KP, Yukteshwar, TrueChitra, TruePushya, Fagan, Tropical, SuryaSiddhanta, SsCitra, True-Lahiri, Ushashashi, SuryaSiddhanta-Msun, Aryabhata, Aryabhata-Msun, SS-Revati, TrueRevati, TrueMula, KP-Senthil)",
                self.ayanamsa
            ))),
        }
    }

    /// Map the hosted profile `dasha_year` spelling to a
    /// [`DashaYearMode`]. The absent/default profile spelling
    /// `Sidereal365.256363004` maps to [`DashaYearMode::Sidereal`]
    /// (true-sidereal boundaries), so the default output is unchanged.
    pub fn dasha_year_mode(&self) -> Result<DashaYearMode, ApiError> {
        DashaYearMode::from_service_str(&self.dasha_year).ok_or_else(|| {
            ApiError::validation(format!(
                "Unsupported dasha_year: {} (supported: Sidereal365.256363004, Savana360, Tropical365.2422, MeanSidereal365.256364, Lunar354.36707)",
                self.dasha_year
            ))
        })
    }
}

pub fn parse_profile(v: Option<&Value>) -> Result<ProfileParsed, ApiError> {
    let mut p = ProfileParsed::default();
    let Some(v) = v else { return Ok(p) };
    if v.is_null() {
        return Ok(p);
    }
    let obj = v
        .as_object()
        .ok_or_else(|| ApiError::validation("profile must be an object"))?;
    for key in [
        "ayanamsa",
        "node_type",
        "house_system",
        "dasha_year",
        "dasha_start",
    ] {
        if let Some(val) = obj.get(key) {
            let s = val
                .as_str()
                .ok_or_else(|| ApiError::validation(format!("profile.{key} must be a string")))?;
            match key {
                "ayanamsa" => p.ayanamsa = s.to_string(),
                "node_type" => p.node_type = s.to_string(),
                "house_system" => p.house_system = s.to_string(),
                "dasha_year" => p.dasha_year = s.to_string(),
                _ => p.dasha_start = s.to_string(),
            }
        }
    }
    Ok(p)
}

// ---------------------------------------------------------------------------
// Core chart computation
// ---------------------------------------------------------------------------

/// Sidereal ascendant, Lahiri-frame mean-GMST approximation (the
/// historical helper; reproduces the Delhi oracle lagna 355.888558 to
/// ~0.003°). Retained as the documented fallback and for
/// stub-ephemeris tests; production chart code now goes through
/// [`lagna_for`] / `Ephemeris::ascendant_deg`, which uses the exact
/// Swiss houses call under the *profile's* ayanamsa (one frame with
/// the planet longitudes). Using this function under a non-Lahiri
/// profile would mix frames.
pub fn ascendant_sidereal_deg(jd_ut: f64, lat_deg: f64, lon_deg: f64) -> f64 {
    use jyotish_panchanga::{gmst_deg, lahiri_ayanamsa_deg, OBLIQUITY_DEG};
    let ramc = (gmst_deg(jd_ut) + lon_deg).rem_euclid(360.0).to_radians();
    let phi = lat_deg.to_radians();
    let eps = OBLIQUITY_DEG.to_radians();
    let asc_trop = ramc
        .cos()
        .atan2(-(ramc.sin() * eps.cos() + phi.tan() * eps.sin()))
        .to_degrees()
        .rem_euclid(360.0);
    (asc_trop - lahiri_ayanamsa_deg(jd_ut)).rem_euclid(360.0)
}

/// Ascendant for the parsed birth, ayanamsa-aware when the backend
/// exposes the optional `Ephemeris::houses` capability.
///
/// `jyotish_chart::ascendant_at` calls `swe_houses_ex('P')` under the
/// instance's configured [`jyotish_ephem::AyanamsaMode`] on the Swiss
/// backend, and the equivalent houses call on a JS/Android backend.
/// That keeps the lagna in the same frame as the profile-selected
/// planet longitudes (Lahiri, Raman, KP, ...). Backends without a
/// houses call fall back to the legacy mean-GMST **Lahiri-frame**
/// approximation, which is documented as test-only/legacy: it must not
/// be mixed with non-Lahiri planet longitudes.
pub(crate) fn lagna_for<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
) -> Result<f64, ApiError> {
    // Exact houses when the backend exposes them (Swiss native, JS
    // Swiss adapter, Android backend). Stub/legacy backends without a
    // houses call keep the documented Lahiri-frame fallback.
    match jyotish_chart::ascendant_at(eph, birth.jd_ut, birth.lat, birth.lon) {
        Ok(v) => Ok(v),
        Err(_) => Ok(ascendant_sidereal_deg(birth.jd_ut, birth.lat, birth.lon)),
    }
}

#[derive(Debug, Clone)]
struct Core {
    longitudes: [f64; 9],
    /// Exact longitude speed for Sun..Saturn (indices 0..=6), fetched
    /// alongside the longitude in one backend call where supported.
    speeds: [Option<f64>; 7],
    lagna_long: f64,
}

impl Core {
    fn lagna_sign(&self) -> usize {
        sign_of_longitude(self.lagna_long).0
    }
    fn lagna_deg_in_sign(&self) -> f64 {
        sign_of_longitude(self.lagna_long).1
    }
}

fn compute_core<E: Ephemeris + 'static>(eph: &E, birth: &ParsedBirth) -> Result<Core, ApiError> {
    let lagna_long = lagna_for(eph, birth)?;
    let mut longitudes = [0.0f64; 9];
    let mut speeds: [Option<f64>; 7] = [None; 7];
    // Sun..Saturn: one backend call returns both longitude and speed
    // (Swiss swe_calc_ut with FLG_SPEED); fall back to longitude-only
    // for backends that cannot provide a pair.
    for i in 0..7usize {
        match eph.planet_longitude_and_speed(birth.jd_ut, i as u8) {
            Ok((lon, spd)) if lon.is_finite() => {
                longitudes[i] = lon.rem_euclid(360.0);
                if spd.is_finite() {
                    speeds[i] = Some(spd);
                }
            }
            _ => {
                let lon = eph
                    .planet_longitude(birth.jd_ut, i as u8)
                    .map_err(eph_err)?;
                if !lon.is_finite() {
                    return Err(ApiError::Internal("EphemerisError".to_string()));
                }
                longitudes[i] = lon.rem_euclid(360.0);
            }
        }
    }
    for i in 7..9usize {
        let lon = eph
            .planet_longitude(birth.jd_ut, i as u8)
            .map_err(eph_err)?;
        if !lon.is_finite() {
            return Err(ApiError::Internal("EphemerisError".to_string()));
        }
        longitudes[i] = lon.rem_euclid(360.0);
    }
    Ok(Core {
        longitudes,
        speeds,
        lagna_long,
    })
}

/// Exact speed (deg/day) from the backend (Swiss `FLG_SPEED` xx[3],
/// matching hosted `_speed`). `None` when unavailable, mirroring hosted
/// `_speed` returning None -> speed/retrograde keys omitted.
fn planet_speed<E: Ephemeris + 'static>(eph: &E, jd_ut: f64, planet: u8) -> Option<f64> {
    let speed = eph.planet_longitude_speed_deg_day(jd_ut, planet).ok()?;
    speed.is_finite().then_some(speed)
}

/// Serializer dignity (`app/serializers.py:dignity`), planet idx 0..6.
fn dignity(planet: usize, sign_idx: usize, deg_in_sign: f64) -> Option<&'static str> {
    if planet > 6 {
        return None;
    }
    const EXALT: [usize; 7] = [0, 1, 9, 5, 3, 11, 6]; // Ar Ta Cp Vi Cn Pi Li
    const MOOLA: [(usize, f64, f64); 7] = [
        (4, 0.0, 20.0),
        (1, 3.0, 30.0),
        (0, 0.0, 12.0),
        (5, 15.0, 20.0),
        (8, 0.0, 10.0),
        (6, 0.0, 15.0),
        (10, 0.0, 20.0),
    ];
    const OWN: [&[usize]; 7] = [&[4], &[3], &[0, 7], &[2, 5], &[8, 11], &[1, 6], &[9, 10]];
    const FRIEND_LORDS: [&[u8]; 7] = [
        &[1, 2, 4],
        &[0, 3],
        &[0, 1, 4],
        &[0, 5],
        &[0, 1, 2],
        &[3, 6],
        &[3, 5],
    ];
    const ENEMY_LORDS: [&[u8]; 7] = [&[5, 6], &[], &[3], &[1], &[3, 5], &[0, 1], &[0, 1, 2]];
    const SIGN_LORD_IDS: [u8; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];
    if sign_idx == (EXALT[planet] + 6) % 12 {
        return Some("debilitated");
    }
    let (mt_sign, lo, hi) = MOOLA[planet];
    if sign_idx == mt_sign && deg_in_sign >= lo && deg_in_sign < hi {
        return Some("moolatrikona");
    }
    if sign_idx == EXALT[planet] {
        return Some("exalted");
    }
    if OWN[planet].contains(&sign_idx) {
        return Some("own");
    }
    let lord = SIGN_LORD_IDS[sign_idx];
    if FRIEND_LORDS[planet].contains(&lord) {
        return Some("friend");
    }
    if ENEMY_LORDS[planet].contains(&lord) {
        return Some("enemy");
    }
    Some("neutral")
}

/// Classical combustion test for the public planet records. Uses the
/// Surya Siddhanta orbs (Moon 12, Mars 17, Mercury 14/12 retrograde,
/// Jupiter 11, Venus 10/8 retrograde, Saturn 15/16 retrograde) with the
/// shortest angular separation, inclusive boundary. (The hosted serializer
/// mistakenly reused the Tajaka Deeptamsa orbs and ignored retrogradation.)
fn is_combust(
    planet: usize,
    longitude: f64,
    sun_longitude: f64,
    retrograde: bool,
) -> bool {
    const DIRECT: [f64; 7] = [0.0, 12.0, 17.0, 14.0, 11.0, 10.0, 15.0];
    const RETRO: [f64; 7] = [0.0, 12.0, 8.0, 12.0, 11.0, 8.0, 16.0];
    if planet == 0 || planet > 6 {
        return false;
    }
    let orb = if retrograde && planet >= 2 {
        RETRO[planet]
    } else {
        DIRECT[planet]
    };
    let diff = ((longitude - sun_longitude + 180.0).rem_euclid(360.0) - 180.0).abs();
    diff <= orb
}

fn planet_record(
    planet: usize,
    longitude: f64,
    speed: Option<f64>,
    lagna_sign: usize,
    sun_longitude: f64,
) -> Value {
    let (sign_idx, deg) = sign_of_longitude(longitude);
    let (nak_idx, pada) = nakshatra_pada(longitude);
    let mut rec = Map::new();
    rec.insert("name".into(), json!(PLANET_NAMES[planet]));
    rec.insert("sign".into(), json!(SIGN_CODES[sign_idx]));
    rec.insert("sign_degree".into(), json!(r6(deg)));
    rec.insert("full_degree".into(), json!(r6(longitude.rem_euclid(360.0))));
    rec.insert("house".into(), json!(house_from(sign_idx, lagna_sign)));
    rec.insert("nakshatra".into(), json!(NAKSHATRA_NAMES[nak_idx]));
    rec.insert("nakshatra_pada".into(), json!(pada));
    if let Some(dig) = dignity(planet, sign_idx, deg) {
        rec.insert("dignity".into(), json!(dig));
    }
    if planet >= 7 {
        rec.insert("retrograde".into(), json!(true));
    } else if let Some(spd) = speed {
        rec.insert("speed".into(), json!(spd));
        rec.insert("retrograde".into(), json!(spd < 0.0));
    }
    if planet == 0 {
        rec.insert("combust".into(), json!(false));
    } else if planet < 7 {
        let retrograde = matches!(speed, Some(spd) if spd < 0.0);
        rec.insert(
            "combust".into(),
            json!(is_combust(planet, longitude, sun_longitude, retrograde)),
        );
    }
    Value::Object(rec)
}

fn divisional_block(
    core: &Core,
    factor: u32,
    chart_method: Option<i32>,
    base_rasi: Option<usize>,
    count_from_end_of_sign: bool,
) -> Value {
    let effective_method = if factor == 2 && chart_method.is_none() && base_rasi.is_none() {
        Some(2)
    } else {
        chart_method
    };
    let (lagna_pos, planet_positions) = jyotish_chart::divisional_positions(
        core.lagna_long,
        &core.longitudes,
        factor,
        effective_method,
        base_rasi,
        count_from_end_of_sign,
    );
    let l_sign = lagna_pos.sign_idx;
    let planets: Vec<Value> = planet_positions
        .iter()
        .enumerate()
        .map(|(p, pos)| {
            json!({
                "name": PLANET_NAMES[p],
                "sign": SIGN_CODES[pos.sign_idx],
                "sign_degree": r6(pos.degree),
                "full_degree": r6(pos.longitude_deg),
                "deg_in_sign": r6(pos.degree),
                "house": house_from(pos.sign_idx, l_sign),
            })
        })
        .collect();
    json!({
        "lagna": {
            "sign": SIGN_CODES[l_sign],
            "sign_degree": r6(lagna_pos.degree),
            "longitude_deg": r6(lagna_pos.longitude_deg),
        },
        "planets": planets,
    })
}

fn chart_core_value<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
    profile: &ProfileParsed,
    with_vargas: bool,
) -> Result<(Value, Core), ApiError> {
    let core = compute_core(eph, birth)?;
    let lagna_sign = core.lagna_sign();
    let sun_long = core.longitudes[0];
    let planets: Vec<Value> = (0..9)
        .map(|p| {
            planet_record(
                p,
                core.longitudes[p],
                if p < 7 { core.speeds[p] } else { None },
                lagna_sign,
                sun_long,
            )
        })
        .collect();
    let houses: Vec<Value> = (0..12)
        .map(|i| {
            let s_idx = (lagna_sign + i) % 12;
            let occupants: Vec<&str> = (0..9)
                .filter(|&p| sign_of_longitude(core.longitudes[p]).0 == s_idx)
                .map(|p| PLANET_NAMES[p])
                .collect();
            json!({
                "number": i + 1,
                "sign": SIGN_CODES[s_idx],
                "lord": SIGN_LORD_NAMES[s_idx],
                "occupants": occupants,
            })
        })
        .collect();
    let mut divisional = Map::new();
    if with_vargas {
        for factor in ALL_VARGAS {
            divisional.insert(
                format!("D{factor}"),
                divisional_block(&core, factor, None, None, false),
            );
        }
    }
    let (asc_nak_idx, _) = nakshatra_pada(core.lagna_long);
    // Upagrahas (Maandi/Gulika) via jyotish-sphuta, mirroring hosted
    // chart_core's per-entry omission (service.py:240-252). Hosted
    // emits exactly {sign, sign_degree, longitude_deg, nakshatra,
    // nakshatra_pada, house} per entry — the sphuta crate's extra
    // source label is intentionally not serialized here (the ext
    // upagrahas endpoint exposes it).
    let upagraha_ctx =
        jyotish_sphuta::BirthCtx::new(birth.jd_ut, birth.tz, birth.lat, birth.lon, core.lagna_long);
    // Accuracy tier: exact rise/set route when the backend exposes it
    // (<=4.5e-4 deg vs oracle); generic Approx fallback for backends
    // without the capability / exact-route failure (circumpolar).
    let exact_upagrahas = jyotish_sphuta::upagrahas_exact(eph, &upagraha_ctx).ok();
    let upagraha_entries = match exact_upagrahas {
        Some(entries) => entries,
        None => jyotish_sphuta::upagrahas(eph, &upagraha_ctx).unwrap_or_default(),
    };
    let mut upagrahas = Map::new();
    {
        for u in &upagraha_entries {
            upagrahas.insert(
                u.name.to_string(),
                json!({
                    "sign": u.sign,
                    "sign_degree": r6(u.sign_degree),
                    "longitude_deg": r6(u.longitude_deg),
                    "nakshatra": u.nakshatra,
                    "nakshatra_pada": u.nakshatra_pada,
                    "house": u.house,
                }),
            );
        }
    }
    let result = json!({
        "profile": profile.echo(),
        "birth_date": birth.date,
        "birth_time": birth.time,
        "location": {"city": birth.city, "lat": birth.lat, "lon": birth.lon, "tz": birth.tz},
        "ascendant": {
            "sign": SIGN_CODES[lagna_sign],
            "degree": r6(core.lagna_long),
            "sign_degree": r6(core.lagna_deg_in_sign()),
            "nakshatra": NAKSHATRA_NAMES[asc_nak_idx],
        },
        "planetary_table": planets,
        "upagrahas": Value::Object(upagrahas),
        "houses": houses,
        "divisional_charts": Value::Object(divisional),
    });
    Ok((result, core))
}

fn pos_entries_chart(core: &Core) -> Vec<jyotish_chart::PosEntry> {
    let mut v = vec![jyotish_chart::PosEntry {
        planet: 9,
        sign_idx: core.lagna_sign(),
        degree: core.lagna_deg_in_sign(),
    }];
    for p in 0..9 {
        let (s, d) = sign_of_longitude(core.longitudes[p]);
        v.push(jyotish_chart::PosEntry {
            planet: p as u8,
            sign_idx: s,
            degree: d,
        });
    }
    v
}

fn arudhas_value(core: &Core) -> Value {
    let entries = pos_entries_chart(core);
    let arudhas = jyotish_chart::bhava_arudhas(&entries);
    let mut out = Map::new();
    for a in &arudhas {
        out.insert(
            format!("A{}", a.index),
            json!({
                "sign": a.sign_code,
                "lord": a.lord_name,
                "source_house": a.source_house,
                "house_from_lagna": a.house_from_lagna,
            }),
        );
    }
    Value::Object(out)
}

fn point_value(longitude: f64) -> Value {
    let (s_idx, deg) = sign_of_longitude(longitude);
    json!({
        "sign": SIGN_CODES[s_idx],
        "sign_degree": r6(deg),
        "longitude_deg": r6(longitude.rem_euclid(360.0)),
    })
}

fn jaimini_value<E: Ephemeris + 'static>(eph: &E, birth: &ParsedBirth, core: &Core) -> Value {
    let arudhas = arudhas_value(core);
    let mut special = Map::new();
    let mut varnada = Map::new();
    // Extended special lagnas (hosted `_special_lagnas` keys HL/GL/SL/
    // IL/BL/VL/PP/BBL + AL/UL/VaL), computed from the jyotish-chart
    // per-lagna longitude fns on this pipeline's Sun/Moon/Rahu/lagna
    // (the chart crate's combined `extended_special_lagnas_at` takes a
    // concrete `&SwissEphemeris`; the component fns here are generic
    // over the trait and reuse chart_core's longitudes). Rate-family
    // lagnas (HL/GL/BL/VL/PP) need the sunrise instant; hosted omits a
    // key whose drik call fails, mirrored by skipping on solver error.
    // Sun for the rate family follows special-lagna continuity (const
    // default true: birth Sun; false: sunrise Sun), as in the chart fn.
    let sun_birth = core.longitudes[0];
    let sun_for_rate = if jyotish_chart::SPECIAL_LAGNA_CONTINUITY_DEFAULT {
        sun_birth
    } else {
        eph.planet_longitude(
            jyotish_panchanga::sunrise_jd_ut(eph, birth.jd_ut, birth.lat, birth.lon, birth.tz)
                .unwrap_or(birth.jd_ut),
            0,
        )
        .unwrap_or(sun_birth)
    };
    if let Ok(sunrise_ut) =
        jyotish_panchanga::sunrise_jd_ut(eph, birth.jd_ut, birth.lat, birth.lon, birth.tz)
    {
        let birth_hours = jyotish_core::jd_ut_to_local_tuple(birth.jd_ut, birth.tz).3;
        let sunrise_hours = jyotish_core::jd_ut_to_local_tuple(sunrise_ut, birth.tz).3;
        let hora_long =
            jyotish_chart::hora_lagna_longitude(sun_for_rate, birth_hours, sunrise_hours);
        special.insert("HL".into(), point_value(hora_long));
        special.insert(
            "GL".into(),
            point_value(jyotish_chart::ghati_lagna_longitude(
                sun_for_rate,
                birth_hours,
                sunrise_hours,
            )),
        );
        special.insert(
            "BL".into(),
            point_value(jyotish_chart::bhava_lagna_longitude(
                sun_for_rate,
                birth_hours,
                sunrise_hours,
            )),
        );
        let vighati_long =
            jyotish_chart::vighati_lagna_longitude(sun_for_rate, birth_hours, sunrise_hours);
        special.insert("VL".into(), point_value(vighati_long));
        special.insert(
            "PP".into(),
            point_value(jyotish_chart::pranapada_longitude(vighati_long, sun_birth)),
        );
        for (name, s_idx, deg) in
            jyotish_chart::varnada_lagna_longitudes(core.lagna_long, hora_long)
        {
            varnada.insert(
                name,
                json!({
                    "sign": SIGN_CODES[s_idx % 12],
                    "sign_degree": r6(deg),
                    "longitude_deg": r6((s_idx % 12) as f64 * 30.0 + deg),
                }),
            );
        }
        if let Some(v1) = varnada.get("V1").cloned() {
            special.insert("VaL".into(), v1);
        }
    }
    // Sree/Indu/Bhrigu Bindu need no sunrise: pure Moon/lagna/Rahu
    // longitudes (already queried for chart_core).
    // NOTE (BBL node-mode divergence): the chart fn follows the
    // ephemeris instance's node mode (core Rahu here), whereas hosted
    // drik.bhrigu_bindhu_lagna always uses the TRUE node body — under
    // a Mean profile BBL therefore differs from hosted by ~0.6-0.8 deg
    // (Delhi case). Deliberately not special-cased (documented).
    special.insert(
        "SL".into(),
        point_value(jyotish_chart::sree_lagna_from_moon_asc_longitudes(
            core.longitudes[1],
            core.lagna_long,
        )),
    );
    special.insert(
        "IL".into(),
        point_value(
            jyotish_chart::indu_lagna_from_longitudes(core.longitudes[1], core.lagna_long)
                .longitude_deg,
        ),
    );
    special.insert(
        "BBL".into(),
        point_value(jyotish_chart::bhrigu_bindhu_longitude(
            core.longitudes[1],
            core.longitudes[7],
        )),
    );
    if let Some(a1) = arudhas.get("A1") {
        special.insert(
            "AL".into(),
            json!({"sign": a1["sign"], "house_from_lagna": a1["house_from_lagna"]}),
        );
    }
    if let Some(a12) = arudhas.get("A12") {
        special.insert(
            "UL".into(),
            json!({"sign": a12["sign"], "house_from_lagna": a12["house_from_lagna"]}),
        );
    }
    // Extension key: Karakamsa sign (AK's navamsa sign). Hosted never
    // emits it (its AK lookup always comes up empty); included here
    // per the owner's full-support requirement. `chara_karakas` stays
    // [] to mirror the hosted block's shape.
    let karakamsa = jyotish_chart::karakamsa_sign(&pos_entries_chart(core))
        .map(|s| json!({"sign": SIGN_CODES[s % 12], "sign_index": s}));
    json!({
        "arudhas": arudhas,
        "chara_karakas": [],
        "special_lagnas": Value::Object(special),
        "varnada_lagnas": Value::Object(varnada),
        "karakamsa": karakamsa,
        "karakamsa_note": "extension: Karakamsa sign from the AK navamsa (hosted service never emits it)",
    })
}

fn ashtakavarga_value(core: &Core) -> Value {
    let mut pairs: Vec<(u8, usize)> = (0..9)
        .map(|p| (p as u8, sign_of_longitude(core.longitudes[p]).0))
        .collect();
    pairs.push((9, core.lagna_sign()));
    let house_list = jyotish_chart::house_list_from_positions(&pairs);
    let ash = jyotish_chart::ashtakavarga_from_positions(&pairs);
    let grid_json = |rows: &[Vec<i64>]| -> Value {
        let mut out = Map::new();
        for (i, row) in rows.iter().take(7).enumerate() {
            let mut sign_map = Map::new();
            for (s, v) in row.iter().take(12).enumerate() {
                sign_map.insert(SIGN_CODES[s].to_string(), json!(v));
            }
            out.insert(PLANET_NAMES[i].to_string(), Value::Object(sign_map));
        }
        Value::Object(out)
    };
    let (rp, gp, sp) = jyotish_chart::sodhaya_pindas(&ash.bav, &house_list);
    let mut sodhana = Map::new();
    for (i, name) in PLANET_NAMES.iter().take(7).enumerate() {
        sodhana.insert(
            name.to_string(),
            json!({
                "rasi_pinda": rp.get(i).copied().unwrap_or(0),
                "graha_pinda": gp.get(i).copied().unwrap_or(0),
                "sodhya_pinda": sp.get(i).copied().unwrap_or(0),
            }),
        );
    }
    let sodhita = jyotish_chart::sodhita_bav(&ash.bav, &house_list);
    let mut sav_map = Map::new();
    for (s, v) in ash.sav.iter().take(12).enumerate() {
        sav_map.insert(SIGN_CODES[s].to_string(), json!(v));
    }
    json!({
        "bav": grid_json(&ash.bav),
        "sav": Value::Object(sav_map),
        "sav_total": ash.sav.iter().sum::<i64>(),
        "sodhana_pindas": Value::Object(sodhana),
        "sodhita_bav": grid_json(&sodhita),
    })
}

pub(crate) fn tuple_iso(t: (i64, i64, i64, f64)) -> String {
    let (mut y, mut m, mut d, fh) = t;
    let had_fraction = fh != 0.0;
    let mut total_minutes = (fh * 60.0).round() as i64;
    // A value that rounds to 24:00 must carry into the next civil day;
    // emitting `T24:00:00` is not valid ISO-8601 for most consumers.
    if total_minutes >= 1440 {
        total_minutes -= 1440;
        let (ny, nm, nd, _) = jd_local_to_tuple(tuple_to_jd_local((y, m, d, 0.0)) + 1.0);
        y = ny;
        m = nm;
        d = nd;
    }
    if total_minutes != 0 || had_fraction {
        let hh = total_minutes.div_euclid(60);
        let mm = total_minutes.rem_euclid(60);
        format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:00")
    } else {
        format!("{y:04}-{m:02}-{d:02}")
    }
}

fn clamp_dasha_nodes_to_birth(
    nodes: Vec<jyotish_dashas::DashaNode>,
    birth: (i64, i64, i64, f64),
) -> Vec<jyotish_dashas::DashaNode> {
    nodes
        .into_iter()
        .filter(|n| {
            n.end
                .is_none_or(|e| e > birth || n.start >= birth)
        })
        .map(|mut n| {
            if n.start < birth {
                n.start = birth;
            }
            if !n.antardashas.is_empty() {
                n.antardashas = clamp_dasha_nodes_to_birth(n.antardashas, birth);
            }
            if !n.pratyantardashas.is_empty() {
                n.pratyantardashas = clamp_dasha_nodes_to_birth(n.pratyantardashas, birth);
            }
            n
        })
        .collect()
}

fn dasha_node_json(node: &jyotish_dashas::DashaNode) -> Value {
    let mut obj = Map::new();
    obj.insert("lord".into(), json!(node.lord));
    obj.insert("start".into(), json!(tuple_iso(node.start)));
    if let Some(end) = node.end {
        obj.insert("end".into(), json!(tuple_iso(end)));
    }
    if !node.antardashas.is_empty() {
        obj.insert(
            "antardashas".into(),
            Value::Array(node.antardashas.iter().map(dasha_node_json).collect()),
        );
    }
    if !node.pratyantardashas.is_empty() {
        obj.insert(
            "pratyantardashas".into(),
            Value::Array(node.pratyantardashas.iter().map(dasha_node_json).collect()),
        );
    }
    Value::Object(obj)
}

// ---------------------------------------------------------------------------
// Chart endpoints
// ---------------------------------------------------------------------------

fn parse_modules(req: &Value) -> Result<Vec<String>, ApiError> {
    match req.get("modules") {
        None | Some(Value::Null) => Ok(DEFAULT_MODULES.iter().map(|s| s.to_string()).collect()),
        Some(Value::Array(items)) => {
            let mut out = Vec::new();
            for it in items {
                out.push(
                    it.as_str()
                        .ok_or_else(|| ApiError::validation("modules entries must be strings"))?
                        .to_string(),
                );
            }
            Ok(out)
        }
        Some(_) => Err(ApiError::validation("modules must be an array of strings")),
    }
}

fn panchanga_essentials<E: Ephemeris>(eph: &E, core: &Core, jd_ut: f64) -> Value {
    let (nak_idx, _) = nakshatra_pada(core.longitudes[1]);
    let ayanamsa = eph
        .ayanamsa_deg(jd_ut)
        .unwrap_or_else(|| jyotish_panchanga::lahiri_ayanamsa_deg(jd_ut));
    json!({
        "tithi_index": jyotish_panchanga::tithi_index(core.longitudes[0], core.longitudes[1]),
        "nakshatra_index": nak_idx + 1,
        "nakshatra": NAKSHATRA_NAMES[nak_idx],
        "ayanamsha_degrees": r6(ayanamsa),
    })
}

/// `POST /api/v1/chart/full` (`service.chart_full`, cache omitted).
pub fn chart_full<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let profile = parse_profile(req.get("profile"))?;
    let modules = parse_modules(req)?;
    let has = |m: &str| modules.iter().any(|x| x == m);
    let (mut result, core) = chart_core_value(eph, &birth, &profile, true)?;
    let obj = result.as_object_mut().expect("chart object");
    if has("ashtakavarga") {
        obj.insert("ashtakavarga".into(), ashtakavarga_value(&core));
    }
    if has("jaimini") || has("core") {
        obj.insert("jaimini".into(), jaimini_value(eph, &birth, &core));
    }
    if has("dasha") {
        let clamp_to_birth = profile.clamp_dasha_to_birth()?;
        let (balance, rows) = jyotish_dashas::vimshottari_rows_with_year_place(
            eph,
            birth.jd_ut,
            birth.tz,
            Some((birth.lat, birth.lon)),
            3,
            false,
            profile.dasha_year_mode()?,
        )
        .map_err(eph_err)?;
        let pivoted = jyotish_dashas::pivot_periods(&rows, 3);
        let final_nodes = if clamp_to_birth {
            clamp_dasha_nodes_to_birth(pivoted, balance.birth)
        } else {
            pivoted
        };
        let periods: Vec<Value> = final_nodes.iter().map(dasha_node_json).collect();
        obj.insert("vimshottari_timeline".into(), Value::Array(periods));
    }
    obj.insert(
        "panchanga".into(),
        panchanga_essentials(eph, &core, birth.jd_ut),
    );
    if has("transits") {
        obj.insert("transits".into(), live_transits_value(eph, &birth)?);
    }
    Ok(result)
}

/// Canonical web/desktop aggregate: the core chart plus the rich
/// panchanga, strength, doshas, yogas, sphutas, bhava-chalit and Chara
/// dasha blocks in one JSON object.
///
/// This is the contract the new web UI consumes directly. It is
/// deliberately one engine call so every platform gets the same
/// complete payload; no client-side assembly of separate endpoints is
/// required.
pub fn chart_complete<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = birth_data_of(req)?;
    let mut core_req = req.clone();
    core_req["modules"] = json!(["core", "vargas", "dasha", "ashtakavarga"]);
    let mut out = chart_full(eph, &core_req)?;

    let place_req = json!({
        "date": birth.get("date").cloned().unwrap_or(Value::Null),
        "time": birth.get("time").cloned().unwrap_or(Value::Null),
        "lat": birth.get("lat").cloned().unwrap_or(Value::Null),
        "lon": birth.get("lon").cloned().unwrap_or(Value::Null),
        "timezone_offset_hours": birth
            .get("timezone_offset_hours")
            .or_else(|| birth.get("timezone"))
            .cloned()
            .unwrap_or(Value::Null),
        "place_name": birth.get("city").cloned().unwrap_or(Value::Null),
    });
    let panchanga = panchanga_at(eph, &place_req)?;
    let strength = strength_handler(eph, req)?;
    let doshas = doshas_block(eph, req)?;
    let yogas = yogas_block(eph, req)?;
    let sphutas = sphutas_block(eph, req)?;
    let bhava_chalit = bhava_chalit(eph, req)?;

    let mut chara_req = req.clone();
    chara_req["system"] = json!("Chara");
    chara_req["level"] = json!(3);
    let chara_dasha = match dasha_periods(eph, &chara_req) {
        Ok(value) => value,
        Err(error) => json!({"error": error.detail()}),
    };

    let moon = out
        .get("planetary_table")
        .and_then(Value::as_array)
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.get("name") == Some(&json!("Moon")))
        })
        .cloned()
        .unwrap_or(Value::Null);

    let obj = out.as_object_mut().expect("chart object");
    obj.insert("schema".into(), json!("vedic-jyotish/chart-complete/1"));
    obj.insert("panchanga".into(), panchanga);
    obj.insert("strength".into(), strength);
    obj.insert("doshas".into(), doshas);
    obj.insert("yogas".into(), yogas);
    obj.insert("sphutas".into(), sphutas);
    obj.insert("bhava_chalit".into(), bhava_chalit);
    obj.insert("chara_dasha".into(), chara_dasha);
    obj.insert("moon".into(), moon);
    let interpretations = build_interpretations_value(&out);
    out.as_object_mut()
        .expect("chart object")
        .insert("interpretations".into(), interpretations);
    Ok(out)
}

/// Build dynamic, classical Parashari interpretations from a completed chart payload.
pub fn build_interpretations_value(chart: &Value) -> Value {
    // 1. Varga principles (D1..D150)
    let mut varga_principles = Map::new();
    for v in [
        "D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9", "D10", "D11", "D12", "D16", "D20",
        "D24", "D27", "D30", "D40", "D45", "D60", "D81", "D108", "D144", "D150",
    ] {
        varga_principles.insert(v.to_string(), json!(jyotish_interpret::varga_principle(v)));
    }

    // 2. Varga-aware house meanings (houses 1..=12 for every supported varga)
    let mut house_meanings = Map::new();
    for v in [
        "D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8", "D9", "D10", "D11", "D12", "D16", "D20",
        "D24", "D27", "D30", "D40", "D45", "D60", "D81", "D108", "D144", "D150",
    ] {
        let mut hmap = Map::new();
        for h in 1u8..=12 {
            hmap.insert(
                h.to_string(),
                json!(jyotish_interpret::house_meaning_for_varga(v, h)),
            );
        }
        house_meanings.insert(v.to_string(), Value::Object(hmap));
    }

    // Shared D1 chart context helpers (planet rows, house signs/lords, strength).
    let planet_rows: Vec<Value> = chart
        .get("planetary_table")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let planet_row = |name: &str| -> Option<&Value> {
        planet_rows
            .iter()
            .find(|p| p.get("name").and_then(Value::as_str) == Some(name))
    };
    let strength_ratio = |name: &str| -> Option<f64> {
        chart
            .pointer(&format!("/strength/shadbala/{name}/strength_ratio_raw"))
            .or_else(|| chart.pointer(&format!("/strength/shadbala/{name}/strength_ratio")))
            .and_then(Value::as_f64)
    };
    let house_sign_code = |house: u8| -> Option<String> {
        if let Some(houses) = chart.get("houses").and_then(Value::as_array) {
            if let Some(code) = houses
                .iter()
                .find(|h| h.get("number").and_then(Value::as_u64) == Some(house as u64))
                .and_then(|h| h.get("sign"))
                .and_then(Value::as_str)
            {
                return Some(code.to_string());
            }
        }
        let asc_code = chart.pointer("/ascendant/sign").and_then(Value::as_str)?;
        let asc_idx = SIGN_CODES.iter().position(|c| *c == asc_code)?;
        Some(SIGN_CODES[(asc_idx + house as usize - 1) % 12].to_string())
    };
    let house_lord_name = |house: u8| -> Option<String> {
        let code = house_sign_code(house)?;
        let idx = SIGN_CODES.iter().position(|c| *c == code).unwrap_or(0);
        Some(SIGN_LORD_NAMES[idx].to_string())
    };
    let house_of = |name: &str| -> Option<u8> {
        planet_row(name)
            .and_then(|p| p.get("house"))
            .and_then(Value::as_u64)
            .map(|h| h.clamp(1, 12) as u8)
    };
    let conjuncts_of = |name: &str, house: u8| -> Vec<String> {
        planet_rows
            .iter()
            .filter(|p| {
                p.get("name").and_then(Value::as_str) != Some(name)
                    && p.get("house").and_then(Value::as_u64) == Some(house as u64)
            })
            .filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string))
            .collect()
    };

    // 3. Dynamic planet interpretations (D1 planetary_table + chart context)
    let mut planets = Map::new();
    for p in &planet_rows {
        let Some(name) = p.get("name").and_then(Value::as_str) else { continue };
        let sign = p.get("sign").and_then(Value::as_str).unwrap_or("");
        let house = p.get("house").and_then(Value::as_u64).unwrap_or(1).clamp(1, 12) as u8;
        let occupied_lord = house_lord_name(house);
        let occupied_lord_house = occupied_lord.as_deref().and_then(house_of);
        let input = jyotish_interpret::PlanetPlacementInput {
            planet: name.to_string(),
            sign: sign.to_string(),
            house,
            varga: Some("D1".to_string()),
            dignity: p.get("dignity").and_then(Value::as_str).map(str::to_string),
            retrograde: p.get("retrograde").and_then(Value::as_bool).unwrap_or(false),
            combust: p.get("combust").and_then(Value::as_bool).unwrap_or(false),
            nakshatra: p.get("nakshatra").and_then(Value::as_str).map(str::to_string),
            pada: p
                .get("nakshatra_pada")
                .or_else(|| p.get("pada"))
                .and_then(Value::as_u64)
                .map(|n| n as u8),
            strength_ratio: strength_ratio(name),
            conjunct_planets: conjuncts_of(name, house),
            house_lord: occupied_lord,
            house_lord_house: occupied_lord_house,
        };
        if let Ok(v) = serde_json::to_value(jyotish_interpret::interpret_planet(&input)) {
            planets.insert(name.to_string(), v);
        }
    }

    // 4. House-lord placements (D1) with classical reference
    let mut house_lords = Map::new();
    for h in 1u8..=12 {
        let Some(sign_code) = house_sign_code(h) else { continue };
        let Some(lord) = house_lord_name(h) else { continue };
        let lord_row = planet_row(&lord);
        let input = jyotish_interpret::HouseLordInput {
            house: h,
            sign: sign_code,
            lord: lord.clone(),
            lord_house: house_of(&lord),
            lord_sign: lord_row
                .and_then(|r| r.get("sign"))
                .and_then(Value::as_str)
                .map(str::to_string),
            dignity: lord_row
                .and_then(|r| r.get("dignity"))
                .and_then(Value::as_str)
                .map(str::to_string),
            retrograde: lord_row
                .and_then(|r| r.get("retrograde"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            combust: lord_row
                .and_then(|r| r.get("combust"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            strength_ratio: strength_ratio(&lord),
        };
        if let Ok(v) = serde_json::to_value(jyotish_interpret::interpret_house_lord(&input)) {
            house_lords.insert(h.to_string(), v);
        }
    }

    // 4b. Chart-specific house cards (D1)
    let mut houses = Map::new();
    for h in 1u8..=12 {
        let Some(sign_code) = house_sign_code(h) else { continue };
        let Some(lord) = house_lord_name(h) else { continue };
        let lord_row = planet_row(&lord);
        let occupants: Vec<String> = planet_rows
            .iter()
            .filter(|p| p.get("house").and_then(Value::as_u64) == Some(h as u64))
            .filter_map(|p| p.get("name").and_then(Value::as_str).map(str::to_string))
            .collect();
        let input = jyotish_interpret::HouseCardInput {
            house: h,
            sign: sign_code,
            varga: Some("D1".to_string()),
            lord: lord.clone(),
            lord_house: house_of(&lord),
            lord_sign: lord_row
                .and_then(|r| r.get("sign"))
                .and_then(Value::as_str)
                .map(str::to_string),
            lord_dignity: lord_row
                .and_then(|r| r.get("dignity"))
                .and_then(Value::as_str)
                .map(str::to_string),
            lord_retrograde: lord_row
                .and_then(|r| r.get("retrograde"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            lord_combust: lord_row
                .and_then(|r| r.get("combust"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            lord_strength_ratio: strength_ratio(&lord),
            occupants,
        };
        if let Ok(v) = serde_json::to_value(jyotish_interpret::interpret_house_card(&input)) {
            houses.insert(h.to_string(), v);
        }
    }

    // 5. Classical + Raja yoga interpretations (distinct per yoga name + participating planets)
    let mut yogas = Map::new();
    let yoga_briefs: Vec<(String, jyotish_interpret::PlanetBrief)> = PLANET_NAMES
        .iter()
        .filter_map(|&name| {
            let row = planet_row(name)?;
            Some((
                name.to_string(),
                jyotish_interpret::PlanetBrief {
                    house: house_of(name),
                    sign: row.get("sign").and_then(Value::as_str).map(str::to_string),
                    dignity: row
                        .get("dignity")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    strength_ratio: strength_ratio(name),
                    retrograde: row
                        .get("retrograde")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                    combust: row
                        .get("combust")
                        .and_then(Value::as_bool)
                        .unwrap_or(false),
                },
            ))
        })
        .collect();
    let mut yoga_sources: Vec<&Value> = Vec::new();
    if let Some(arr) = chart
        .pointer("/yogas/yogas_engine_raw/classical_yogas")
        .or_else(|| chart.pointer("/yogas/classical"))
        .or_else(|| chart.pointer("/yogas/yogas"))
        .and_then(Value::as_array)
    {
        yoga_sources.extend(arr.iter());
    }
    if let Some(arr) = chart
        .pointer("/yogas/yogas_engine_raw/raja_yogas")
        .and_then(Value::as_array)
    {
        yoga_sources.extend(arr.iter());
    }
    for y in yoga_sources {
        let Some(name) = y.get("name").and_then(Value::as_str) else { continue };
        if yogas.contains_key(name) {
            continue;
        }
        let pls: Vec<String> = y
            .get("planets")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let raw_desc = y.get("description").and_then(Value::as_str);
        let detailed =
            jyotish_interpret::interpret_yoga_with_briefs(name, &pls, raw_desc, &yoga_briefs);
        yogas.insert(
            name.to_string(),
            serde_json::to_value(detailed).unwrap_or(Value::Null),
        );
    }

    // 6. Classical dosha interpretations with chart-specific context
    let mut doshas = Map::new();
    let mut dosha_cards = Map::new();
    let dosha_obj = chart
        .pointer("/doshas/doshas")
        .or_else(|| chart.get("doshas"))
        .and_then(Value::as_object);
    let moon_nakshatra = chart
        .pointer("/doshas/moon_nakshatra")
        .or_else(|| chart.pointer("/moon/nakshatra"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if let Some(obj) = dosha_obj {
        for (k, v) in obj {
            if matches!(k.as_str(), "note" | "moon_nakshatra" | "moon_pada") {
                continue;
            }
            let present = v
                .as_bool()
                .or_else(|| v.as_array().and_then(|a| a.first()).and_then(Value::as_bool))
                .or_else(|| v.get("present").and_then(Value::as_bool))
                .unwrap_or(false);
            let kl = k.to_ascii_lowercase();
            let exceptions = if kl.contains("manglik") {
                v.as_array()
                    .and_then(|a| a.get(1))
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
            } else {
                false
            };
            let context_house = if kl.contains("kala") && kl.contains("sarpa") {
                house_of("Rahu")
            } else if kl.contains("manglik") || kl.contains("ghata") {
                house_of("Mars")
            } else if kl.contains("guru") {
                house_of("Jupiter")
            } else if kl.contains("shrapit") {
                house_of("Saturn")
            } else {
                None
            };
            let conditions: Vec<u8> = if kl.contains("pitru") || kl.contains("pitra") {
                v.as_array()
                    .and_then(|a| a.get(1))
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_u64().map(|n| n as u8))
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let ctx = jyotish_interpret::DoshaContext {
                house: context_house,
                exceptions,
                moon_nakshatra: moon_nakshatra.clone(),
                conditions,
            };
            let card = jyotish_interpret::interpret_dosha_card(k, present, &ctx);
            dosha_cards.insert(
                k.clone(),
                serde_json::to_value(card).unwrap_or(Value::Null),
            );
            doshas.insert(
                k.clone(),
                json!(jyotish_interpret::interpret_dosha_with_context(k, present, &ctx)),
            );
        }
    }

    // 7. Mahadasha plain-language themes with actual planet placement context
    let mut dashas = Map::new();
    let mut dasha_cards = Map::new();
    for pl in PLANET_NAMES {
        let row = planet_row(pl);
        let brief = jyotish_interpret::PlanetBrief {
            house: house_of(pl),
            sign: row
                .and_then(|r| r.get("sign"))
                .and_then(Value::as_str)
                .map(str::to_string),
            dignity: row
                .and_then(|r| r.get("dignity"))
                .and_then(Value::as_str)
                .map(str::to_string),
            strength_ratio: strength_ratio(pl),
            retrograde: row
                .and_then(|r| r.get("retrograde"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
            combust: row
                .and_then(|r| r.get("combust"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };
        let card = jyotish_interpret::interpret_dasha_card(pl, None, Some(&brief), None);
        dasha_cards.insert(
            pl.to_string(),
            serde_json::to_value(card).unwrap_or(Value::Null),
        );
        dashas.insert(
            pl.to_string(),
            json!(jyotish_interpret::interpret_dasha_with_context(
                pl,
                None,
                Some(&brief),
                None
            )),
        );
    }

    // 8. Sign metadata (VedAstro MIT sign properties) and Moon-sign tendencies
    let moon_sign = chart
        .pointer("/moon/sign")
        .or_else(|| {
            planet_row("Moon")
                .and_then(|r| r.get("sign"))
                .map(|v| v)
        })
        .and_then(Value::as_str)
        .and_then(jyotish_interpret::moon_sign_interpretation)
        .unwrap_or(Value::Null);

    json!({
        "varga_principles": Value::Object(varga_principles),
        "house_meanings": Value::Object(house_meanings),
        "planets": Value::Object(planets),
        "houses": Value::Object(houses),
        "house_lords": Value::Object(house_lords),
        "yogas": Value::Object(yogas),
        "doshas": Value::Object(doshas),
        "dosha_cards": Value::Object(dosha_cards),
        "dashas": Value::Object(dashas),
        "dasha_cards": Value::Object(dasha_cards),
        "sign_properties": jyotish_interpret::sign_properties_json(),
        "moon_sign": moon_sign,
        "general_caution": jyotish_interpret::general_caution(),
    })
}

/// `POST /api/v1/chart/interpret` — interpret a planet, house, yoga, dosha, or dasha.
pub fn interpret_handler(req: &Value) -> Result<Value, ApiError> {
    if let Some(obj) = req.get("planet_placement") {
        let input: jyotish_interpret::PlanetPlacementInput = serde_json::from_value(obj.clone())
            .map_err(|e| ApiError::validation(format!("invalid planet_placement: {e}")))?;
        return serde_json::to_value(jyotish_interpret::interpret_planet(&input))
            .map_err(|e| internal_err("InterpretError", &e.to_string()));
    }
    if let Some(obj) = req.get("house_card") {
        let input: jyotish_interpret::HouseCardInput = serde_json::from_value(obj.clone())
            .map_err(|e| ApiError::validation(format!("invalid house_card: {e}")))?;
        return serde_json::to_value(jyotish_interpret::interpret_house_card(&input))
            .map_err(|e| internal_err("InterpretError", &e.to_string()));
    }
    if let Some(varga) = req.get("varga").and_then(Value::as_str) {
        let house = match req.get("house").and_then(Value::as_u64) {
            Some(h) if (1..=12).contains(&h) => Some(h as u8),
            Some(_) => {
                return Err(ApiError::validation("house must be between 1 and 12"));
            }
            None => None,
        };
        return Ok(json!({
            "varga": varga,
            "principle": jyotish_interpret::varga_principle(varga),
            "house": house,
            "house_meaning": house.map(|h| jyotish_interpret::house_meaning_for_varga(varga, h)),
        }));
    }
    if let Some(name) = req.get("yoga").and_then(Value::as_str) {
        let pls: Vec<String> = req
            .get("planets")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let raw_desc = req.get("description").and_then(Value::as_str);
        let briefs: Vec<(String, jyotish_interpret::PlanetBrief)> = req
            .get("planet_briefs")
            .and_then(Value::as_object)
            .map(|obj| {
                obj.iter()
                    .filter_map(|(planet, brief)| {
                        serde_json::from_value::<jyotish_interpret::PlanetBrief>(brief.clone())
                            .ok()
                            .map(|b| (planet.clone(), b))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let detailed =
            jyotish_interpret::interpret_yoga_with_briefs(name, &pls, raw_desc, &briefs);
        return Ok(json!({
            "yoga": name,
            "explanation": detailed.explanation,
            "interpretation": detailed,
        }));
    }
    if let Some(key) = req.get("dosha").and_then(Value::as_str) {
        let present = req.get("present").and_then(Value::as_bool).unwrap_or(true);
        let ctx = jyotish_interpret::DoshaContext {
            house: req.get("house").and_then(Value::as_u64).map(|h| h.clamp(1, 12) as u8),
            exceptions: req.get("exceptions").and_then(Value::as_bool).unwrap_or(false),
            moon_nakshatra: req
                .get("moon_nakshatra")
                .and_then(Value::as_str)
                .map(str::to_string),
            conditions: req
                .get("conditions")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect())
                .unwrap_or_default(),
        };
        let card = jyotish_interpret::interpret_dosha_card(key, present, &ctx);
        let explanation = card
            .classical_reference
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| jyotish_interpret::interpret_dosha_with_context(key, present, &ctx));
        return Ok(json!({
            "dosha": key,
            "explanation": explanation,
            "card": card,
        }));
    }
    if let Some(md) = req.get("md_lord").and_then(Value::as_str) {
        let ad = req.get("ad_lord").and_then(Value::as_str);
        let md_brief = match req.get("md_brief") {
            Some(v) => Some(
                serde_json::from_value::<jyotish_interpret::PlanetBrief>(v.clone())
                    .map_err(|e| ApiError::validation(format!("invalid md_brief: {e}")))?,
            ),
            None => None,
        };
        let ad_brief = match req.get("ad_brief") {
            Some(v) => Some(
                serde_json::from_value::<jyotish_interpret::PlanetBrief>(v.clone())
                    .map_err(|e| ApiError::validation(format!("invalid ad_brief: {e}")))?,
            ),
            None => None,
        };
        let card = jyotish_interpret::interpret_dasha_card(
            md,
            ad,
            md_brief.as_ref(),
            ad_brief.as_ref(),
        );
        let explanation = jyotish_interpret::interpret_dasha_with_context(
            md,
            ad,
            md_brief.as_ref(),
            ad_brief.as_ref(),
        );
        return Ok(json!({
            "md_lord": md,
            "ad_lord": ad,
            "explanation": explanation,
            "card": card,
        }));
    }
    Err(ApiError::validation(
        "Provide one of: planet_placement, house_card, varga, yoga, dosha, or md_lord",
    ))
}

/// `POST /api/v1/chart/rasi` (`service.chart_rasi`).
pub fn chart_rasi<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let profile = parse_profile(req.get("profile"))?;
    let (mut result, core) = chart_core_value(eph, &birth, &profile, false)?;
    result
        .as_object_mut()
        .expect("chart object")
        .insert("jaimini".into(), json!({ "arudhas": arudhas_value(&core) }));
    Ok(result)
}

/// `POST /api/v1/chart/varga?division=D10` (`service.chart_varga`).
/// Optional body/query fields: `chart_method` (or `method`), `base_rasi`,
/// `count_from_end_of_sign`; these select the same PyJHora method/options
/// as `charts.divisional_positions_from_rasi_positions`.
pub fn chart_varga<E: Ephemeris + 'static>(
    eph: &E,
    req: &Value,
    division: &str,
) -> Result<Value, ApiError> {
    let (chart_method, base_rasi, count_from_end_of_sign) = parse_varga_options(req)?;
    let birth = parse_birth(birth_data_of(req)?)?;
    let profile = parse_profile(req.get("profile"))?;
    let factor_str = division.trim_start_matches(['D', 'd']);
    let factor: u32 = factor_str
        .parse()
        .map_err(|_| ApiError::validation(format!("division must be like D10: {division}")))?;
    if factor == 0 {
        return Err(ApiError::validation("division factor must be >= 1"));
    }
    let core = compute_core(eph, &birth)?;
    Ok(json!({
        "division": format!("D{factor}"),
        "chart_method": chart_method,
        "base_rasi": base_rasi,
        "count_from_end_of_sign": count_from_end_of_sign,
        "chart": divisional_block(&core, factor, chart_method, base_rasi, count_from_end_of_sign),
        "profile": profile.echo(),
    }))
}

fn optional_i64_field(req: &Value, key: &str) -> Result<Option<i64>, ApiError> {
    match req.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .ok_or_else(|| ApiError::validation(format!("{key} must be an integer"))),
    }
}

fn parse_varga_options(req: &Value) -> Result<(Option<i32>, Option<usize>, bool), ApiError> {
    let method_value = match req.get("chart_method") {
        Some(v) if !v.is_null() => Some(v),
        _ => req.get("method"),
    };
    let chart_method = match method_value {
        None | Some(Value::Null) => None,
        Some(v) => {
            let n = v
                .as_i64()
                .ok_or_else(|| ApiError::validation("chart_method must be an integer"))?;
            Some(i32::try_from(n).map_err(|_| ApiError::validation("chart_method out of range"))?)
        }
    };
    let base_rasi = optional_i64_field(req, "base_rasi")?
        .map(|n| usize::try_from(n).map_err(|_| ApiError::validation("base_rasi must be >= 0")))
        .transpose()?;
    let count_from_end_of_sign = match req.get("count_from_end_of_sign") {
        None | Some(Value::Null) => false,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| ApiError::validation("count_from_end_of_sign must be a boolean"))?,
    };
    Ok((chart_method, base_rasi, count_from_end_of_sign))
}

// ---------------------------------------------------------------------------
// Dasha endpoints
// ---------------------------------------------------------------------------

fn norm_system(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| *c != ' ' && *c != '_' && *c != '-')
        .collect()
}

/// Hosted `_generic_graha_dasha` reports `module_path.rsplit(".")[-1]`
/// (module basename) in `system`; map normalized dispatcher keys to
/// those hosted module names.
fn hosted_system_name(system: &str) -> String {
    match norm_system(system).as_str() {
        // Graha modules
        "ashtottari" => "ashtottari".into(),
        "yogini" => "yogini".into(),
        "shodasottari" => "shodasottari".into(),
        "dwadasottari" => "dwadasottari".into(),
        "panchottari" => "panchottari".into(),
        "satabdika" => "sataatbika".into(),
        "tara" => "tara".into(),
        "moola" => "moola".into(),
        "kaala" => "kaala".into(),
        "karaka" => "karaka".into(),
        "aayu" => "aayu".into(),
        "buddhigathi" => "buddhi_gathi".into(),
        "naisargika" => "naisargika".into(),
        "tithiashtottari" => "tithi_ashtottari".into(),
        "tithiyogini" => "tithi_yogini".into(),
        "chaturaseeti" => "chathuraaseethi_sama".into(),
        "dwisaptati" => "dwisatpathi".into(),
        "shashtisama" => "shastihayani".into(),
        "shattrimsa" => "shattrimsa_sama".into(),
        "saptharishi" => "saptharishi_nakshathra".into(),
        "rashmi" => "rashmi".into(),
        "panchasvara" => "panchasvara".into(),
        "karanachathuraaseethi" | "karanachathuraseethi" => {
            "karana_chathuraaseethi_sama".into()
        }
        "ashtakavargadasha" => "ashtaka_varga".into(),
        "yogavimsottari" => "yoga_vimsottari".into(),
        // Rasi modules
        "narayana" => "narayana".into(),
        "sudasa" => "sudasa".into(),
        "drig" => "drig".into(),
        "shoola" => "shoola".into(),
        "niryaana" => "niryaana".into(),
        "kalachakra" => "kalachakra".into(),
        "chara" => "chara".into(),
        "lagnakendradi" => "lagna_kendraadhi".into(),
        "kendradirasi" | "kendradiradi" => "kendradhi_rasi".into(),
        "brahma" => "brahma".into(),
        "mandooka" => "mandooka".into(),
        "padhanadhamsa" => "padhanadhamsa".into(),
        "sthira" => "sthira".into(),
        "trikona" => "trikona".into(),
        "varnada" => "varnada".into(),
        "yogardha" => "yogardha".into(),
        "lagnamsaka" => "lagnamsaka".into(),
        "paryaaya" => "paryaaya".into(),
        "taralagna" => "tara_lagna".into(),
        "sandhya" => "sandhya".into(),
        "raashiyanka" => "raashiyanka".into(),
        "chathurvidhautthara" => "chathurvidha_utthara".into(),
        "moolarasi" => "moola".into(),
        "nirayana" => "nirayana".into(),
        "navamsa" => "navamsa".into(),
        "karakakendraadhi" => "karaka_kendraadhi".into(),
        "chakra" => "chakra".into(),
        _ => system.to_string(),
    }
}

const RASI_SYSTEMS_NORM: [&str; 28] = [
    "narayana",
    "sudasa",
    "drig",
    "shoola",
    "niryaana",
    "kalachakra",
    "chara",
    "lagnakendradi",
    "kendradiradi",
    "kendradirasi",
    "brahma",
    "mandooka",
    "padhanadhamsa",
    "sthira",
    "trikona",
    "varnada",
    "yogardha",
    "lagnamsaka",
    "paryaaya",
    "taralagna",
    "sandhya",
    "raashiyanka",
    "chathurvidhautthara",
    "moolarasi",
    "nirayana",
    "navamsa",
    "karakakendraadhi",
    "chakra",
];

const GRAHA_SYSTEMS_NORM: [&str; 26] = [
    "ashtottari",
    "yogini",
    "shodasottari",
    "dwadasottari",
    "panchottari",
    "satabdika",
    "tara",
    "moola",
    "kaala",
    "karaka",
    "aayu",
    "buddhigathi",
    "naisargika",
    "tithiashtottari",
    "tithiyogini",
    "chaturaseeti",
    "dwisaptati",
    "shashtisama",
    "shattrimsa",
    "saptharishi",
    "rashmi",
    "panchasvara",
    "karanachathuraaseethi",
    "karanachathuraseethi",
    "ashtakavargadasha",
    "yogavimsottari",
];

const ANNUAL_SYSTEMS_NORM: [&str; 4] = ["mudda", "patyayini", "varshanarayana", "varshavimsottari"];

/// `POST /api/v1/chart/dasha` (`service.dasha_periods`).
pub fn dasha_periods<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let profile = parse_profile(req.get("profile"))?;
    let year_mode = profile.dasha_year_mode()?;
    // Validate dasha_start before any system-specific early return
    // (annual/Sudarsana previously accepted bogus values).
    let clamp_to_birth = profile.clamp_dasha_to_birth()?;
    let system = match req.get("system") {
        None | Some(Value::Null) => "Vimshottari".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(ApiError::validation("system must be a string")),
    };
    let level: u32 = match req.get("level") {
        // Hosted DashaReq default level is 3 (maha/antar/pratyantar).
        None | Some(Value::Null) => 3,
        Some(v) => {
            // Checked conversion: out-of-range integers (e.g. 2^40)
            // must 422 rather than truncate through `as u32`.
            let raw = v
                .as_u64()
                .ok_or_else(|| ApiError::validation("level must be an integer"))?;
            u32::try_from(raw).map_err(|_| ApiError::validation("level must be between 1 and 3"))?
        }
    };
    if !(1..=3).contains(&level) {
        return Err(ApiError::validation("level must be between 1 and 3"));
    }
    // `depth` is limited to the 3 levels representable in the pivoted
    // DashaNode response. Accepting 4..6 previously generated millions
    // of discarded rows (depth=6 VarshaNarayana ~5.97M rows) and returned
    // the same JSON as depth=3.
    let graha_depth: u32 = match req.get("depth") {
        None | Some(Value::Null) => level,
        Some(v) => {
            let raw = v
                .as_u64()
                .ok_or_else(|| ApiError::validation("depth must be an integer"))?;
            let d = u32::try_from(raw)
                .map_err(|_| ApiError::validation("depth must be between 1 and 3"))?;
            if !(1..=3).contains(&d) {
                return Err(ApiError::validation("depth must be between 1 and 3"));
            }
            d
        }
    };
    // Extension method selectors for Vimshottari (PyJHora
    // `seed_star` 1..=27, `antardhasa_option` 1..=6).
    let seed_star = match req.get("seed_star") {
        None | Some(Value::Null) => 3usize,
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| ApiError::validation("seed_star must be an integer"))?;
            usize::try_from(n).map_err(|_| ApiError::validation("seed_star must be in 1..=27"))?
        }
    };
    if !(1..=27).contains(&seed_star) {
        return Err(ApiError::validation("seed_star must be in 1..=27"));
    }
    let antardhasa_option = match req.get("antardhasa_option") {
        None | Some(Value::Null) => 1u8,
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| ApiError::validation("antardhasa_option must be an integer"))?;
            if !(1..=6).contains(&n) {
                return Err(ApiError::validation("antardhasa_option must be in 1..=6"));
            }
            n as u8
        }
    };
    let key = norm_system(&system);
    if ANNUAL_SYSTEMS_NORM.contains(&key.as_str()) {
        // Hosted dispatch: annual systems route to service.annual_dasha.
        // The annual crate is not wired to profile.dasha_year in this
        // release; its fixed year model applies (documented limitation).
        let years_completed = parse_years_completed_with_min(req, 1)?;
        return annual_dasha_value(eph, &birth, &system, years_completed, graha_depth);
    }
    if key == "sudarsana" || key == "sudharsana" {
        return sudarsana_value(eph, &birth);
    }
    if key == "vimshottari"
        || key == "vimshottarijanma"
        || key == "tribhagivimshottari"
        || key == "tribhagi"
    {
        let tribhagi = key.starts_with("tribhagi");
        let (balance, rows) = jyotish_dashas::vimshottari_rows_with_options(
            eph,
            birth.jd_ut,
            birth.tz,
            Some((birth.lat, birth.lon)),
            graha_depth,
            tribhagi,
            year_mode,
            seed_star,
            antardhasa_option,
        )
        .map_err(eph_err)?;
        let pivoted = jyotish_dashas::pivot_periods(&rows, graha_depth);
        let final_nodes = if clamp_to_birth {
            clamp_dasha_nodes_to_birth(pivoted, balance.birth)
        } else {
            pivoted
        };
        let periods: Vec<Value> = final_nodes.iter().map(dasha_node_json).collect();
        return Ok(json!({
            "system": "Vimshottari",
            "depth": graha_depth,
            "engine_balance_raw": [balance.balance_ymd.0, balance.balance_ymd.1, balance.balance_ymd.2],
            "balance": {
                "lord": balance.lord,
                "balance_date": tuple_iso(balance.balance_date),
                "balance_years": balance.balance_years,
                "balance_ymd": [balance.balance_ymd.0, balance.balance_ymd.1, balance.balance_ymd.2],
                "birth": tuple_iso(balance.birth),
            },
            "periods": periods,
            "profile": profile.echo(),
        }));
    }
    if RASI_SYSTEMS_NORM.contains(&key.as_str()) {
        // The rasi crate has no dasha-year override yet; profile
        // dasha_year is not threaded here in this release.
        return rasi_dasha_value(eph, &birth, &profile, &system, graha_depth);
    }
    if !GRAHA_SYSTEMS_NORM.contains(&key.as_str()) {
        let mut supported: Vec<&str> = vec!["Vimshottari", "TribhagiVimshottari", "Sudarsana"];
        supported.extend(GRAHA_SYSTEMS_NORM.iter().copied());
        supported.extend(RASI_SYSTEMS_NORM.iter().copied());
        supported.extend(ANNUAL_SYSTEMS_NORM.iter().copied());
        return Err(ApiError::validation(format!(
            "Unsupported dasha system in this build: {system}. Supported: {}",
            supported.join(", ")
        )));
    }
    let lagna_long = lagna_for(eph, &birth)?;
    let (balance_repr, rows) = jyotish_dashas::graha_dasha_rows_at_with_lagna_and_year(
        eph,
        birth.jd_ut,
        birth.tz,
        Some((birth.lat, birth.lon)),
        &system,
        graha_depth,
        Some(lagna_long),
        year_mode,
    )
    .map_err(|e| {
        if e.contains("excluded") {
            ApiError::not_integrated(e)
        } else {
            internal_err("DashaError", &e)
        }
    })?;
    let pivoted = jyotish_dashas::pivot_periods(&rows, graha_depth);
    let final_nodes = if clamp_to_birth {
        clamp_dasha_nodes_to_birth(pivoted, (birth.year, birth.month, birth.day, birth.frac_hour))
    } else {
        pivoted
    };
    let periods: Vec<Value> = final_nodes.iter().map(dasha_node_json).collect();
    Ok(json!({
        "system": hosted_system_name(&system),
        "depth": graha_depth,
        "engine_balance_raw": balance_repr_json(balance_repr),
        "periods": periods,
        "note": "Generic graha-dasha adapter over the Rust jyotish-dashas dispatcher (service _generic_graha_dasha analogue).",
        "profile": profile.echo(),
    }))
}

/// Serialize the crate's balance repr string the way the hosted service
/// preserves Python's first tuple element: `(y, m, d)` -> `[y, m, d]`,
/// numeric enum strings -> JSON numbers, otherwise leave as string/null.
fn balance_repr_json(raw: Option<String>) -> Value {
    match raw {
        None => Value::Null,
        Some(s) => {
            let t = s.trim();
            if t.starts_with('(') && t.ends_with(')') {
                let inner = &t[1..t.len().saturating_sub(1)];
                let parts: Result<Vec<i64>, _> = inner
                    .split(',')
                    .map(|p| p.trim().parse::<i64>())
                    .collect();
                if let Ok(nums) = parts {
                    return json!(nums);
                }
            }
            if let Ok(n) = t.parse::<i64>() {
                return json!(n);
            }
            Value::String(s)
        }
    }
}

fn parse_years_completed(req: &Value) -> Result<i64, ApiError> {
    parse_years_completed_with_min(req, 1)
}

/// Parse `years_completed`, enforcing an endpoint-specific minimum.
/// Hosted Pydantic minimum for annual-dasha routes is 1.
fn parse_years_completed_with_min(req: &Value, min: i64) -> Result<i64, ApiError> {
    let years = match req.get("years_completed") {
        None | Some(Value::Null) => 1,
        Some(v) => v
            .as_i64()
            .ok_or_else(|| ApiError::validation("years_completed must be an integer"))?,
    };
    // Pre-validate with the annual crate's own contract (0..=1000) so
    // out-of-range values are a 422 validation detail, never a 500
    // DashaError from deep inside the row builders.
    jyotish_annual::validate_years_completed(years).map_err(ApiError::validation)?;
    if years < min {
        return Err(ApiError::validation(format!(
            "years_completed must be >= {min}, got {years}"
        )));
    }
    Ok(years)
}

/// Rasi dasha branch (`service._dasha_dispatch` rasi_norm ->
/// `_generic_graha_dasha(..., lord_kind="sign", ...)` analogue): rows
/// from `jyotish_rasi_dashas::rasi_dasha_rows_at_place` (place-aware, so
/// varnada/chakra work), lagna from [`lagna_for`] — the exact,
/// ayanamsa-aware ascendant shared with chart_core (legacy mean-GMST
/// fallback only for stub backends).
/// Hosted generic shape: `{system (module basename there; the caller's
/// system string here), depth, engine_balance_raw (null for row-list
/// modules), periods (pivoted sign lords), note, profile}`.
fn rasi_dasha_value<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
    profile: &ProfileParsed,
    system: &str,
    level: u32,
) -> Result<Value, ApiError> {
    let lagna_long = lagna_for(eph, birth)?;
    let (balance_raw, rows) = jyotish_rasi_dashas::rasi_dasha_rows_at_place_with_balance(
        eph,
        birth.jd_ut,
        birth.tz,
        birth.lat,
        birth.lon,
        lagna_long,
        system,
        level,
    )
    .map_err(|e| {
        if e.contains("unsupported rasi dasha system") {
            ApiError::validation(e)
        } else {
            internal_err("DashaError", &e)
        }
    })?;
    let clamp_to_birth = profile.clamp_dasha_to_birth()?;
    let pivoted = jyotish_dashas::pivot_periods(&rows, level);
    let final_nodes = if clamp_to_birth {
        clamp_dasha_nodes_to_birth(pivoted, (birth.year, birth.month, birth.day, birth.frac_hour))
    } else {
        pivoted
    };
    let periods: Vec<Value> = final_nodes.iter().map(dasha_node_json).collect();
    Ok(json!({
        "system": hosted_system_name(system),
        "depth": level,
        "engine_balance_raw": balance_repr_json(balance_raw),
        "periods": periods,
        "note": "Generic rasi-dasha adapter over the Rust jyotish-rasi-dashas dispatcher (service _generic_graha_dasha analogue, lord_kind=sign; place-aware for varnada/chakra).",
        "profile": profile.echo(),
    }))
}

/// Sudarsana branch (`service.sudarsana_dasha`): the hosted service
/// returns the engine rows as-is under `engine_raw` (there is no
/// separate REST route for Sudarsana in `app/main.py`; it is reachable
/// only as a dasha system). Rows are serialized losslessly as
/// `[[[lagna,moon,sun] triples...], start_iso, duration_years]` mirroring
/// the hosted `conv()` output (sign indices, ISO start tuple).
fn sudarsana_value<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
) -> Result<Value, ApiError> {
    let rows =
        jyotish_annual::sudarsana_rows_at_place(eph, birth.jd_ut, birth.tz, birth.lat, birth.lon)
            .map_err(|e| internal_err("DashaError", &e))?;
    let engine_raw: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!([
                r.triples
                    .iter()
                    .map(|t| json!([t[0], t[1], t[2]]))
                    .collect::<Vec<_>>(),
                tuple_iso(r.start),
                r.duration_years,
            ])
        })
        .collect();
    Ok(json!({
        "system": "Sudarsana",
        "engine_raw": engine_raw,
        "note": "PyJHora Sudarsana Chakra dasha engine structure returned as-is (three-chart dasha). Depth/format per engine.",
    }))
}

/// Annual branch shared by `POST /api/v1/chart/annual-dasha`,
/// `POST /api/v1/chart/dasha` (annual systems) and MCP
/// `get_annual_dasha`/`get_dasha_periods` — mirroring hosted
/// `service.annual_dasha` output `{system, years_completed, depth,
/// periods, note}` per system (display names/notes as hosted).
fn annual_dasha_value<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
    system: &str,
    years_completed: i64,
    depth: u32,
) -> Result<Value, ApiError> {
    if !(1..=3).contains(&depth) {
        return Err(ApiError::validation("depth must be between 1 and 3"));
    }
    let (display, note) = match norm_system(system).as_str() {
        "mudda" => (
            "Mudda",
            "Mudda dasha (annual Vimshottari compression) via Rust jyotish-annual (place-aware epoch lagna).",
        ),
        "patyayini" | "patyatini" => (
            "Patyayini",
            "Patyayini dasha via Rust jyotish-annual at the solar-return epoch for the requested year (place-aware).",
        ),
        "varshanarayana" => (
            "VarshaNarayana",
            "Varsha Narayana via Rust jyotish-annual (inclusive year count handled by the crate).",
        ),
        "varshavimsottari" => (
            "VarshaVimsottari",
            "Varsha Vimsottari via Rust jyotish-annual (completed-years count).",
        ),
        _ => {
            return Err(ApiError::validation(format!(
                "Unsupported annual dasha system: {system}. Supported: Mudda, Patyayini, VarshaNarayana, VarshaVimsottari"
            )))
        }
    };
    let rows = jyotish_annual::annual_dasha_rows_at_place_depth(
        eph,
        birth.jd_ut,
        birth.tz,
        birth.lat,
        birth.lon,
        system,
        years_completed,
        depth,
    )
    .map_err(|e| {
        if e.contains("unsupported annual dasha system") || e.contains("years_completed must be in")
        {
            ApiError::validation(e)
        } else {
            internal_err("DashaError", &e)
        }
    })?;
    // Hosted annual_dasha pivots at depth 2; the extension `depth`
    // option (1..=6) is passed through to the annual crate.
    let periods: Vec<Value> = jyotish_dashas::pivot_periods(&rows, depth)
        .iter()
        .map(dasha_node_json)
        .collect();
    Ok(json!({
        "system": display,
        "years_completed": years_completed,
        "depth": depth,
        "periods": periods,
        "note": note,
    }))
}

/// `POST /api/v1/chart/annual-dasha` (`service.annual_dasha`).
pub fn annual_dasha<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let system = match req.get("system") {
        Some(Value::String(s)) => s.clone(),
        _ => {
            return Err(ApiError::validation(
                "system is required for annual dasha (Mudda, Patyayini, VarshaNarayana, VarshaVimsottari)",
            ))
        }
    };
    let years_completed = parse_years_completed(req)?;
    let depth = match req.get("depth") {
        None | Some(Value::Null) => 2,
        Some(v) => {
            let raw = v
                .as_u64()
                .ok_or_else(|| ApiError::validation("depth must be an integer"))?;
            let d = u32::try_from(raw)
                .map_err(|_| ApiError::validation("depth must be between 1 and 3"))?;
            if !(1..=3).contains(&d) {
                return Err(ApiError::validation("depth must be between 1 and 3"));
            }
            d
        }
    };
    annual_dasha_value(eph, &birth, &system, years_completed, depth)
}

// ---------------------------------------------------------------------------
// Transits
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
fn now_jd_ut() -> f64 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    secs / 86400.0 + 2440587.5
}

#[cfg(target_arch = "wasm32")]
fn now_jd_ut() -> f64 {
    let secs = js_sys::Date::now() / 1000.0;
    secs / 86400.0 + 2440587.5
}

fn transits_core_at<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
    jd_t_ut: f64,
) -> Result<Value, ApiError> {
    let lagna_long = lagna_for(eph, birth)?;
    let lagna_sign = sign_of_longitude(lagna_long).0;
    let natal_moon = eph.planet_longitude(birth.jd_ut, 1).map_err(eph_err)?;
    let moon_sign = sign_of_longitude(natal_moon).0;
    let mut planets = Vec::new();
    let mut transit_lons = [0.0f64; 9];
    for p in 0..9 {
        let lon = eph
            .planet_longitude(jd_t_ut, p as u8)
            .map_err(eph_err)?
            .rem_euclid(360.0);
        transit_lons[p] = lon;
        let (s_idx, deg) = sign_of_longitude(lon);
        let mut rec = Map::new();
        rec.insert("name".into(), json!(PLANET_NAMES[p]));
        rec.insert("sign".into(), json!(SIGN_CODES[s_idx]));
        rec.insert("sign_degree".into(), json!(r6(deg)));
        rec.insert("full_degree".into(), json!(r6(lon)));
        rec.insert(
            "house_from_lagna".into(),
            json!(house_from(s_idx, lagna_sign)),
        );
        rec.insert(
            "house_from_moon".into(),
            json!(house_from(s_idx, moon_sign)),
        );
        if p < 7 {
            if let Some(spd) = planet_speed(eph, jd_t_ut, p as u8) {
                rec.insert("retrograde".into(), json!(spd < 0.0));
            }
        }
        planets.push(Value::Object(rec));
    }
    let sat_sign = sign_of_longitude(transit_lons[6]).0;
    let sat_diff = (sat_sign + 12 - moon_sign) % 12;
    let sade_sati = if matches!(sat_diff, 11 | 0 | 1) {
        let phase = match sat_diff {
            11 => "Phase 1: Rising",
            0 => "Phase 2: Peak",
            _ => "Phase 3: Setting",
        };
        json!({
            "is_active": true,
            "phase": phase,
            "saturn_sign": SIGN_CODES[sat_sign],
            "moon_sign": SIGN_CODES[moon_sign],
        })
    } else {
        Value::Null
    };
    Ok(json!({
        "natal_lagna_sign": SIGN_CODES[lagna_sign],
        "natal_moon_sign": SIGN_CODES[moon_sign],
        "transit_planets": planets,
        "sade_sati": sade_sati,
    }))
}

fn live_transits_value<E: Ephemeris + 'static>(
    eph: &E,
    birth: &ParsedBirth,
) -> Result<Value, ApiError> {
    let jd_now = now_jd_ut();
    let mut core = transits_core_at(eph, birth, jd_now)?;
    let (y, m, d, fh) = jyotish_core::jd_ut_to_local_tuple(jd_now, 0.0);
    let total_secs = (fh * 3600.0).floor() as i64;
    let as_of = format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        total_secs / 3600,
        (total_secs % 3600) / 60,
        total_secs % 60
    );
    let obj = core.as_object_mut().expect("transits object");
    obj.insert("live".into(), json!(true));
    obj.insert("as_of_utc".into(), json!(as_of));
    Ok(core)
}

/// `POST /calculate_transits` (`service.transits_at`).
pub fn transits_at<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let obj = req
        .as_object()
        .ok_or_else(|| ApiError::validation("request must be an object"))?;
    let transit_date = req_str(obj, "transit_date")?;
    let transit_time = match obj.get("transit_time") {
        None | Some(Value::Null) => "12:00".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(ApiError::validation("transit_time must be a string")),
    };
    let at_tz = match obj.get("transit_tz_offset_hours") {
        None | Some(Value::Null) => birth.tz,
        Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
            ApiError::validation("transit_tz_offset_hours must be a finite number")
        })?,
    };
    if !(-12.0..=14.0).contains(&at_tz) {
        return Err(ApiError::validation(
            "transit_tz_offset_hours must be between -12 and 14",
        ));
    }
    let (y, m, d, fh) = parse_date_time(&transit_date, &transit_time)?;
    let jd_t_ut = tuple_to_jd_local((y, m, d, fh)) - at_tz / 24.0;
    let mut core = transits_core_at(eph, &birth, jd_t_ut)?;
    let mut out = Map::new();
    out.insert("transit_date".into(), json!(transit_date));
    out.insert("transit_time".into(), json!(transit_time));
    out.extend(core.as_object().expect("transits object").clone());
    core = Value::Object(out);
    Ok(core)
}

// ---------------------------------------------------------------------------
// Panchanga / muhurta
// ---------------------------------------------------------------------------

pub(crate) fn parse_place_moment(req: &Value) -> Result<ParsedBirth, ApiError> {
    let obj = req
        .as_object()
        .ok_or_else(|| ApiError::validation("request must be an object"))?;
    let date = req_str(obj, "date")?;
    let time = match obj.get("time") {
        None | Some(Value::Null) => "12:00".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(ApiError::validation("time must be a string")),
    };
    let lat = req_num(obj, "lat")?;
    let lon = req_num(obj, "lon")?;
    let tz = tz_from(obj)?;
    let place_name = match obj.get("place_name") {
        None | Some(Value::Null) => "Custom".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(ApiError::validation("place_name must be a string")),
    };
    make_birth(date, time, None, place_name, lat, lon, tz)
}

/// `HH:MM` form of a UT JD at a timezone offset (legacy muhurta/calendar
/// fields use minute precision).
pub(crate) fn fmt_local_hm(jd_ut: f64, tz: f64) -> String {
    let s = fmt_local_time(jd_ut, tz);
    s.get(..5).unwrap_or(&s).to_string()
}

pub(crate) fn fmt_local_time(jd_ut: f64, tz: f64) -> String {
    let (_, _, _, fh) = jyotish_core::jd_ut_to_local_tuple(jd_ut, tz);
    let total = (fh * 3600.0).round() as i64;
    let total = total.rem_euclid(86400);
    format!(
        "{:02}:{:02}:{:02}",
        total / 3600,
        (total % 3600) / 60,
        total % 60
    )
}

/// `HH:MM:SS` local time of a rise/set event at `tz`, appending the
/// hosted `drik`/`utils.to_dms` ` (+N)` day-offset suffix when the
/// event falls N local calendar days after `day_start_jd_ut` (the UT
/// JD of local midnight for the queried civil date). PyJHora's
/// `moonrise`/`moonset`/`sunrise`/`sunset` strings carry this suffix
/// because `to_dms` formats hours elapsed since the query date's local
/// midnight rather than clock time modulo 24.
fn fmt_event_time_opt(jd_ut: f64, tz: f64, day_start_jd_ut: f64) -> Value {
    if !jd_ut.is_finite() {
        return Value::Null;
    }
    let mut s = fmt_local_time(jd_ut, tz);
    if day_start_jd_ut.is_finite() {
        let day_offset = (jd_ut - day_start_jd_ut).floor() as i64;
        if day_offset > 0 {
            s.push_str(&format!(" (+{day_offset})"));
        }
    }
    Value::String(s)
}

/// Local ISO datetime (`YYYY-MM-DDTHH:MM:SS`) of a UT JD at `tz` —
/// the hosted eclipse-block style.
#[cfg(feature = "swiss")]
pub(crate) fn iso_local_datetime(jd_ut: f64, tz: f64) -> String {
    let (y, m, d, _) = jyotish_core::jd_ut_to_local_tuple(jd_ut, tz);
    format!("{y:04}-{m:02}-{d:02}T{}", fmt_local_time(jd_ut, tz))
}

const WEEKDAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
/// Full 30-tithi name table (Shukla 1..15 then Krishna 1..15 ending in
/// Amavasya). Index is `tithi_index` 1..=30. (Previously the hosted
/// 15-name list was reused with `% 15`, labelling Amavasya as Purnima.)
const TITHI_NAMES_30: [&str; 30] = [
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

fn tithi_name(tithi_index: i64) -> &'static str {
    if tithi_index <= 0 {
        return "Pratipada";
    }
    TITHI_NAMES_30[((tithi_index - 1) as usize) % 30]
}

pub(crate) fn parse_rise_set_mode(req: &Value) -> Result<jyotish_panchanga::RiseSetMode, ApiError> {
    match req.get("rise_set_mode") {
        // PyJHora/JHora parity default: drik's Hindu-rising convention
        // (disc centre, no refraction; SE_BIT_HINDU_RISING). The civil
        // almanac convention (upper limb + standard refraction) remains
        // available as `"apparent"`.
        None | Some(Value::Null) => Ok(jyotish_panchanga::RiseSetMode::Hindu),
        Some(Value::String(s)) => jyotish_panchanga::RiseSetMode::parse(s)
            .ok_or_else(|| ApiError::validation("rise_set_mode must be 'hindu' or 'apparent'")),
        Some(_) => Err(ApiError::validation(
            "rise_set_mode must be 'hindu' or 'apparent'",
        )),
    }
}

fn fmt_time_opt(jd_ut: f64, tz: f64) -> Value {
    if jd_ut.is_finite() {
        Value::String(fmt_local_time(jd_ut, tz))
    } else {
        Value::Null
    }
}

fn fmt_pair_opt(pair: (f64, f64), tz: f64) -> Value {
    json!([
        fmt_time_opt(pair.0, tz),
        fmt_time_opt(pair.1, tz)
    ])
}

/// Build the panchanga API payload from an already-computed
/// [`jyotish_panchanga::PanchangaExtended`] (shared by `panchanga_value`
/// and `muhurta_at` so the extended panchanga is computed only once per
/// request, and so every limb carries the same rise/set mode).
fn panchanga_value_from_ext<E: Ephemeris + 'static>(
    eph: &E,
    moment: &ParsedBirth,
    rise_mode: jyotish_panchanga::RiseSetMode,
    ext: &jyotish_panchanga::PanchangaExtended,
) -> Value {
    let b = &ext.basics;
    let next_sunrise = jyotish_panchanga::sunrise_jd_ut_with_mode(
        eph,
        moment.jd_ut + 1.0,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .ok();
    let has_sun_events = b.sunrise_jd_ut.is_finite() && b.sunset_jd_ut.is_finite();
    let windows_ok = has_sun_events && next_sunrise.is_some();
    let vedic_time = next_sunrise.and_then(|next| {
        if !has_sun_events {
            return None;
        }
        jyotish_panchanga::vedic_time_at_with_tz(
            moment.jd_ut,
            moment.tz,
            b.sunrise_jd_ut,
            b.sunset_jd_ut,
            next,
        )
    });
    let vedic_time_json = match vedic_time {
        Some(v) => json!({
            "ishta_ghati": v.ishta_ghati,
            "ghati": v.ghati,
            "vighati": v.vighati,
            "vipal": v.vipal,
            "prahar_num": v.prahar_num,
            "prahar_name": v.prahar_name,
            "prahar_sanskrit": v.prahar_sanskrit,
            "muhurta_num": v.muhurta_num,
            "muhurta_name": v.muhurta_name,
        }),
        None => Value::Null,
    };

    // Hosted `karana_raw` is [index, start_hours, end_hours] with local
    // clock hours measured continuously from local midnight (Python's
    // `jd_hours` plus the tithi/karana window; can exceed 24 or be
    // negative near midnight). On polar dates where the tithi/karana
    // window is unavailable emit null + `karana_error` rather than a
    // misleading partial array.
    let local_midnight_jd = tuple_to_jd_local((moment.year, moment.month, moment.day, 0.0));
    let (karana_raw, karana_error) = match jyotish_panchanga::karana_window_at_with_mode(
        eph,
        moment.jd_ut,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    ) {
        Ok(k) => {
            let start_h = (k.start_jd_ut + moment.tz / 24.0 - local_midnight_jd) * 24.0;
            let end_h = (k.end_jd_ut + moment.tz / 24.0 - local_midnight_jd) * 24.0;
            (json!([k.index, start_h, end_h]), None)
        }
        Err(e) => (Value::Null, Some(e)),
    };

    let event_day_start = jyotish_panchanga::exact_rise_set_seed_jd_ut(moment.jd_ut, moment.tz);
    let mut obj = Map::new();
    obj.insert(
        "sunrise".into(),
        fmt_event_time_opt(b.sunrise_jd_ut, moment.tz, event_day_start),
    );
    if let Some(e) = &b.sunrise_error {
        obj.insert("sunrise_error".into(), json!(e));
    }
    obj.insert(
        "sunset".into(),
        fmt_event_time_opt(b.sunset_jd_ut, moment.tz, event_day_start),
    );
    if let Some(e) = &b.sunset_error {
        obj.insert("sunset_error".into(), json!(e));
    }
    obj.insert("vedic_time".into(), vedic_time_json);
    if vedic_time.is_none() {
        let reason = if !b.sunrise_jd_ut.is_finite() {
            b.sunrise_error
                .clone()
                .unwrap_or_else(|| "sunrise unavailable at this date/place".to_string())
        } else if !b.sunset_jd_ut.is_finite() {
            b.sunset_error
                .clone()
                .unwrap_or_else(|| "sunset unavailable at this date/place".to_string())
        } else {
            "next sunrise unavailable at this date/place".to_string()
        };
        obj.insert("vedic_time_error".into(), json!(reason));
    }
    obj.insert(
        "tithi".into(),
        json!({
            "index": b.tithi_index,
            "paksha": b.paksha,
            "name": tithi_name(b.tithi_index as i64),
        }),
    );
    obj.insert(
        "nakshatra".into(),
        json!({
            "index": b.nakshatra_index,
            "name": NAKSHATRA_NAMES[(b.nakshatra_index.saturating_sub(1)) % 27],
            "pada": b.nakshatra_pada,
        }),
    );
    obj.insert(
        "yoga".into(),
        json!({
            "index": b.yoga_index,
            "name": jyotish_panchanga::YOGA_NAMES[((b.yoga_index as usize).saturating_sub(1)) % 27],
        }),
    );
    obj.insert("karana_raw".into(), karana_raw);
    if let Some(e) = karana_error {
        obj.insert("karana_error".into(), json!(e));
    }
    obj.insert("karana".into(), json!({"index": b.karana_index, "name": b.karana_name()}));
    if ext.abhijit_muhurta.0.is_finite() && ext.abhijit_muhurta.1.is_finite() {
        obj.insert(
            "abhijit_muhurta".into(),
            fmt_pair_opt(ext.abhijit_muhurta, moment.tz),
        );
    } else {
        obj.insert("abhijit_muhurta".into(), Value::Null);
        obj.insert(
            "abhijit_error".into(),
            json!("sunrise/sunset unavailable at this date/place (no abhijit muhurta)"),
        );
    }
    // Vedic vara changes at sunrise; before sunrise it is the previous day.
    obj.insert("vara".into(), json!(WEEKDAY_NAMES[(b.vaara as usize) % 7]));
    obj.insert("date".into(), json!(moment.date));
    obj.insert("time".into(), json!(moment.time));
    obj.insert(
        "moonrise".into(),
        fmt_event_time_opt(ext.moonrise_jd_ut, moment.tz, event_day_start),
    );
    if let Some(e) = &ext.moonrise_error {
        obj.insert("moonrise_error".into(), json!(e));
    }
    obj.insert(
        "moonset".into(),
        fmt_event_time_opt(ext.moonset_jd_ut, moment.tz, event_day_start),
    );
    if let Some(e) = &ext.moonset_error {
        obj.insert("moonset_error".into(), json!(e));
    }
    if let Some(e) = &ext.lunar_month_error {
        obj.insert("lunar_month".into(), Value::Null);
        obj.insert("lunar_month_error".into(), json!(e));
    } else {
        obj.insert(
            "lunar_month".into(),
            json!({
                "index": ext.lunar_month.index,
                "adhika_maasa": ext.lunar_month.adhika_maasa,
                "nija_maasa": ext.lunar_month.nija_maasa,
            }),
        );
    }
    obj.insert("samvatsara".into(), json!(ext.samvatsara));
    obj.insert(
        "kaala_windows".into(),
        json!({
            "rahu_kaalam": fmt_pair_opt(ext.kaala_windows.rahu_kaalam, moment.tz),
            "yamagandam": fmt_pair_opt(ext.kaala_windows.yamagandam, moment.tz),
            "gulikai": fmt_pair_opt(ext.kaala_windows.gulikai, moment.tz),
        }),
    );
    if !has_sun_events {
        obj.insert(
            "kaala_windows_error".into(),
            json!("sunrise/sunset unavailable at this date/place (no kaala windows)"),
        );
    }
    obj.insert(
        "durmuhurtam".into(),
        Value::Array(
            ext.durmuhurtam
                .iter()
                .flat_map(|&(s, e)| [fmt_time_opt(s, moment.tz), fmt_time_opt(e, moment.tz)])
                .collect(),
        ),
    );
    if !windows_ok {
        obj.insert(
            "durmuhurtam_error".into(),
            json!("sunrise/sunset/next sunrise unavailable at this date/place (no durmuhurtam)"),
        );
    }
    obj.insert(
        "shubha_hora".into(),
        Value::Array(
            ext.shubha_hora
                .iter()
                .map(|w| {
                    json!({
                        "planet": w.planet_name,
                        "start": fmt_time_opt(w.start_jd_ut, moment.tz),
                        "end": fmt_time_opt(w.end_jd_ut, moment.tz),
                    })
                })
                .collect(),
        ),
    );
    if !windows_ok {
        obj.insert(
            "shubha_hora_error".into(),
            json!("sunrise/sunset/next sunrise unavailable at this date/place (no shubha hora)"),
        );
    }
    // Gauri + North Choghadiya come directly from the extended struct
    // (computed once with the same rise/set mode); per-limb failures
    // surface as gauri_choghadiya_error / choghadiya_error.
    if let Some(e) = &ext.gauri_choghadiya_error {
        obj.insert("gauri_choghadiya_error".into(), json!(e));
    } else if !ext.gauri_choghadiya.is_empty() {
        let conv = |s: &jyotish_panchanga::GauriSegment| {
            json!({
                "type_index": s.type_index,
                "name": s.type_name(),
                "quality": s.type_quality(),
                "start": fmt_time_opt(s.start_jd_ut, moment.tz),
                "end": fmt_time_opt(s.end_jd_ut, moment.tz),
            })
        };
        let (day_segs, night_segs) = ext.gauri_choghadiya.split_at(8.min(ext.gauri_choghadiya.len()));
        obj.insert(
            "gauri_choghadiya".into(),
            json!({
                "convention": "Gauri Choghadiya (engine gauri tables)",
                "day": day_segs.iter().map(conv).collect::<Vec<_>>(),
                "night": night_segs.iter().map(conv).collect::<Vec<_>>(),
            }),
        );
    }
    if let Some(e) = &ext.choghadiya_error {
        obj.insert("choghadiya_error".into(), json!(e));
    } else if !ext.north_choghadiya.day.is_empty() || !ext.north_choghadiya.night.is_empty() {
        let seg_json = |s: &jyotish_panchanga::NorthChoghadiyaSegment| {
            json!({
                "name": s.name,
                "start": fmt_time_opt(s.start_jd_ut, moment.tz),
                "end": fmt_time_opt(s.end_jd_ut, moment.tz),
            })
        };
        let mut chog = json!({
            "convention": "North Indian Choghadiya (8 segments per day/night; standard Gauri day/night tables)",
            "day": ext.north_choghadiya.day.iter().map(seg_json).collect::<Vec<_>>(),
            "night": ext.north_choghadiya.night.iter().map(seg_json).collect::<Vec<_>>(),
        });
        if let Some(cur) = &ext.north_choghadiya_current {
            let mut current = json!({
                "period": if cur.is_day { "day" } else { "night" },
                "name": cur.name,
            });
            if let (Some(start), Some(end)) = (cur.start_jd_ut, cur.end_jd_ut) {
                current["start"] = fmt_time_opt(start, moment.tz);
                current["end"] = fmt_time_opt(end, moment.tz);
            }
            if let Some(o) = chog.as_object_mut() {
                o.insert("current".into(), current);
            }
        }
        obj.insert("choghadiya".into(), chog);
    }
    Value::Object(obj)
}

fn panchanga_value<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let moment = parse_place_moment(req)?;
    let rise_mode = parse_rise_set_mode(req)?;
    let ext = jyotish_panchanga::panchanga_extended_at_with_mode(
        eph,
        moment.jd_ut,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .map_err(|e| internal_err("PanchangaError", &e))?;
    let mut out = panchanga_value_from_ext(eph, &moment, rise_mode, &ext);
    if req.get("rise_set_mode").is_some_and(|v| !v.is_null()) {
        if let Some(obj) = out.as_object_mut() {
            obj.insert(
                "rise_set_mode".into(),
                json!(match rise_mode {
                    jyotish_panchanga::RiseSetMode::Hindu => "hindu",
                    jyotish_panchanga::RiseSetMode::Apparent => "apparent",
                }),
            );
        }
    }
    Ok(out)
}

/// `POST /api/v1/chart/panchanga` (`service.panchanga_at` essentials +
/// extended limbs available in `jyotish-panchanga`).
pub fn panchanga_at<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    panchanga_value(eph, req)
}

/// `POST /api/v1/chart/muhurta` (`service.muhurta_at`).
pub fn muhurta_at<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let moment = parse_place_moment(req)?;
    let rise_mode = parse_rise_set_mode(req)?;
    // Compute the extended panchanga once and derive both the panchanga
    // payload and amrit_kaalam from it (previously computed twice).
    let ext = jyotish_panchanga::panchanga_extended_at_with_mode(
        eph,
        moment.jd_ut,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .map_err(|e| internal_err("PanchangaError", &e))?;
    let mut out = panchanga_value_from_ext(eph, &moment, rise_mode, &ext);
    if req.get("rise_set_mode").is_some_and(|v| !v.is_null()) {
        if let Some(obj) = out.as_object_mut() {
            obj.insert(
                "rise_set_mode".into(),
                json!(match rise_mode {
                    jyotish_panchanga::RiseSetMode::Hindu => "hindu",
                    jyotish_panchanga::RiseSetMode::Apparent => "apparent",
                }),
            );
        }
    }
    let obj = out.as_object_mut().expect("panchanga object");
    obj.insert(
        "amrit_kaalam".into(),
        Value::Array(
            ext.amrit_kaalam
                .iter()
                .map(|&(s, e)| json!([fmt_time_opt(s, moment.tz), fmt_time_opt(e, moment.tz)]))
                .collect(),
        ),
    );
    let next_sunrise_ok = jyotish_panchanga::sunrise_jd_ut_with_mode(
        eph,
        moment.jd_ut + 1.0,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .is_ok();
    if ext.amrit_kaalam.is_empty()
        && (!ext.basics.sunrise_jd_ut.is_finite()
            || !ext.basics.sunset_jd_ut.is_finite()
            || !next_sunrise_ok)
    {
        obj.insert(
            "amrit_kaalam_error".into(),
            json!("sunrise/sunset/next sunrise unavailable at this date/place (no amrit kaalam)"),
        );
    }
    if let Some(task) = req.get("task").and_then(|v| v.as_str()) {
        obj.insert("task".into(), json!(task));
    }
    obj.insert(
        "note".into(),
        json!("Windows are engine panchanga values for the supplied moment/place. Election (finding a future muhurta) must come from the caller's panchanga engine; regional conventions vary - label the convention used."),
    );
    Ok(out)
}

/// `POST /api/v1/chart/muhurtha/evaluate` (and the `muhurta/evaluate`
/// engine endpoint): electional verdict with score, quality,
/// Tarabala/Chandrabala, Disha Shoola and recommendation.
///
/// The panchanga snapshot is computed by the shared engine with the
/// request's `rise_set_mode` (default Hindu/PyJHora), so the
/// verdict and the displayed sunrise/sunset stay consistent.
pub fn muhurtha_evaluate<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let moment = parse_place_moment(req)?;
    let rise_mode = parse_rise_set_mode(req)?;
    let ext = jyotish_panchanga::panchanga_extended_at_with_mode(
        eph,
        moment.jd_ut,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .map_err(|e| internal_err("PanchangaError", &e))?;
    let b = &ext.basics;

    let activity = req
        .get("activity")
        .and_then(Value::as_str)
        .unwrap_or("general")
        .to_string();
    let direction = req
        .get("direction")
        .and_then(Value::as_str)
        .map(str::to_string);
    let birth_moon_nakshatra = req
        .get("birth_moon_nakshatra")
        .and_then(Value::as_str)
        .map(str::to_string);
    let birth_moon_sign = req
        .get("birth_moon_sign")
        .and_then(Value::as_str)
        .map(str::to_string);

    let weekday = WEEKDAY_NAMES[(b.vaara as usize) % 7].to_string();
    let nakshatra_idx = b.nakshatra_index.saturating_sub(1) % 27;
    let nakshatra_lord_id = jyotish_core::exact_dasha::lord_id_of_nak(nakshatra_idx as u64) as usize;
    let nakshatra_lord = PLANET_NAMES[nakshatra_lord_id].to_string();
    // Classical Brahma Muhurta: two muhurtas before sunrise using the
    // actual preceding night length (previous sunset -> today's sunrise).
    // (PyJHora's drik.brahma_muhurtha uses the upcoming night length even
    // for the pre-dawn window; corrected here.)
    let prev_sunset = jyotish_panchanga::sunset_jd_ut_with_mode(
        eph,
        moment.jd_ut - 1.0,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .ok();
    let brahma = prev_sunset.and_then(|ps| {
        if b.sunrise_jd_ut.is_finite() && ps.is_finite() {
            let nm = (b.sunrise_jd_ut - ps) / 15.0;
            (nm.is_finite() && nm > 0.0)
                .then_some((b.sunrise_jd_ut - 2.0 * nm, b.sunrise_jd_ut - nm))
        } else {
            None
        }
    });
    let (brahma_start, brahma_end) = brahma.unwrap_or((
        b.sunrise_jd_ut - 96.0 / 1440.0,
        b.sunrise_jd_ut - 48.0 / 1440.0,
    ));
    let slot = |(start, end): (f64, f64)| {
        format!(
            "{} - {}",
            fmt_local_hm(start, moment.tz),
            fmt_local_hm(end, moment.tz)
        )
    };

    let panchanga = jyotish_muhurta::PanchangaInput {
        tithi_index: b.tithi_index,
        tithi_name: b.tithi_name.to_string(),
        paksha: b.paksha.to_string(),
        nakshatra_name: NAKSHATRA_NAMES[nakshatra_idx].to_string(),
        nakshatra_lord,
        vara: weekday,
        yoga_name: b.yoga_name.to_string(),
        karana_name: b.karana_name().to_string(),
        rahu_kaal: slot(ext.kaala_windows.rahu_kaalam),
        gulika_kaal: slot(ext.kaala_windows.gulikai),
        yama_ganda: slot(ext.kaala_windows.yamagandam),
        abhijit_muhurat: slot(ext.abhijit_muhurta),
        brahma_muhurta: format!(
            "{} - {}",
            fmt_local_hm(brahma_start, moment.tz),
            fmt_local_hm(brahma_end, moment.tz)
        ),
    };

    let transit_moon = eph.planet_longitude(moment.jd_ut, 1).map_err(eph_err)?;
    let transit_sign = SIGN_CODES[sign_of_longitude(transit_moon).0].to_string();

    let request = jyotish_muhurta::MuhurthaRequest {
        date: moment.date.clone(),
        time: moment.time.clone(),
        lat: moment.lat,
        lon: moment.lon,
        timezone: moment.tz,
        activity,
        direction,
        birth_moon_nakshatra,
        birth_moon_sign,
    };
    let verdict = jyotish_muhurta::evaluate_muhurtha(&request, &panchanga, Some(&transit_sign))
        .map_err(|e| internal_err("MuhurthaError", &e))?;
    serde_json::to_value(verdict).map_err(|e| internal_err("SerializationError", &e.to_string()))
}

// ---------------------------------------------------------------------------
// Monthly Hindu Calendar (chart/calendar & POST /calculate_calendar)
// ---------------------------------------------------------------------------

const CALENDAR_MASA_NAMES: [&str; 12] = [
    "Chaitra",
    "Vaishakha",
    "Jyeshtha",
    "Ashadha",
    "Shravana",
    "Bhadrapada",
    "Ashvina",
    "Kartika",
    "Margashirsha",
    "Pausha",
    "Magha",
    "Phalguna",
];

const VARA_SANSKRIT_NAMES: [&str; 7] = [
    "Somavara",
    "Mangalavara",
    "Budhavara",
    "Guruvara",
    "Shukravara",
    "Shanivara",
    "Ravivara",
];

const RITU_NAMES: [&str; 6] = [
    "Vasanta",
    "Grishma",
    "Varsha",
    "Sharad",
    "Hemanta",
    "Shishira",
];

fn calendar_ritu_ayana(sun_lon_sidereal: f64) -> (&'static str, &'static str) {
    let s = sign_of_longitude(sun_lon_sidereal).0;
    let ritu = match s {
        0 | 1 => RITU_NAMES[0],   // Mesha, Vrishabha -> Vasanta
        2 | 3 => RITU_NAMES[1],   // Mithuna, Karka -> Grishma
        4 | 5 => RITU_NAMES[2],   // Simha, Kanya -> Varsha
        6 | 7 => RITU_NAMES[3],   // Tula, Vrishchika -> Sharad
        8 | 9 => RITU_NAMES[4],   // Dhanu, Makara -> Hemanta
        _ => RITU_NAMES[5],       // Kumbha, Meena -> Shishira
    };
    let ayana = if matches!(s, 9 | 10 | 11 | 0 | 1 | 2) {
        "Uttarayana"
    } else {
        "Dakshinayana"
    };
    (ritu, ayana)
}

fn sankranti_label_for_sign(sign_idx: usize) -> String {
    match sign_idx % 12 {
        9 => "Makar Sankranti / Pongal / Uttarayana".to_string(),
        0 => "Mesha Sankranti / Vaisakhi / Solar New Year".to_string(),
        3 => "Karka Sankranti / Dakshinayana".to_string(),
        6 => "Tula Sankranti".to_string(),
        s => format!("{} Sankranti", jyotish_yogas::SIGN_NAMES[s]),
    }
}

/// Build panchanga basics from already-computed rise/set events and one
/// Sun/Moon longitude pair (avoids the duplicate rise/set search that
/// `panchanga_at_with_mode` performs when the calendar loop already has
/// today's events).
#[allow(clippy::too_many_arguments)]
fn panchanga_from_known_rise_set<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz: f64,
    sunrise: Option<f64>,
    sunset: Option<f64>,
    sunrise_error: Option<String>,
    sunset_error: Option<String>,
) -> Result<jyotish_panchanga::Panchanga, ApiError> {
    let (sun, moon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)
        .map_err(|e| internal_err("PanchangaError", &e))?;
    let tithi_index = jyotish_panchanga::tithi_index(sun, moon);
    let yoga_index = jyotish_panchanga::yoga_index(sun, moon);
    let karana_index = jyotish_panchanga::karana_index(sun, moon);
    let (nak0, nakshatra_pada) = jyotish_panchanga::nakshatra_of(moon);
    let sunrise_jd_ut = sunrise.unwrap_or(f64::NAN);
    let sunset_jd_ut = sunset.unwrap_or(f64::NAN);
    let vaara = if sunrise.is_some() {
        jyotish_panchanga::vedic_weekday(jd_ut, tz, sunrise_jd_ut)
    } else {
        jyotish_panchanga::civil_weekday(jd_ut + tz / 24.0)
    };
    Ok(jyotish_panchanga::Panchanga {
        tithi_index,
        tithi_name: jyotish_panchanga::tithi_name(tithi_index),
        paksha: jyotish_panchanga::tithi_paksha(tithi_index),
        yoga_index,
        yoga_name: jyotish_panchanga::yoga_name(yoga_index),
        karana_index,
        nakshatra_index: nak0 + 1,
        nakshatra_pada,
        sunrise_jd_ut,
        sunset_jd_ut,
        sunrise_error,
        sunset_error,
        vaara,
    })
}

/// `POST /api/v1/chart/calendar` & `POST /calculate_calendar`.
///
/// Computes each civil day at exact Sunrise (Udaya Tithi) using
/// `jyotish-panchanga` and `jyotish-vratha`.
pub fn calendar_month<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let obj = req
        .as_object()
        .ok_or_else(|| ApiError::validation("request body must be an object"))?;
    let year = obj
        .get("year")
        .and_then(Value::as_i64)
        .ok_or_else(|| ApiError::validation("year is required"))?;
    let month = obj
        .get("month")
        .and_then(Value::as_u64)
        .ok_or_else(|| ApiError::validation("month is required"))? as u32;
    if !(1..=9999).contains(&year) {
        return Err(ApiError::validation("year must be between 1 and 9999"));
    }
    if !(1..=12).contains(&month) {
        return Err(ApiError::validation("month must be between 1 and 12"));
    }
    let lat = req_num(obj, "lat")?;
    let lon = req_num(obj, "lon")?;
    validate_lat_lon(lat, lon)?;
    let tz = tz_from(obj)?;
    let rise_mode = parse_rise_set_mode(req)?;

    let tradition_raw = obj
        .get("tradition")
        .and_then(Value::as_str)
        .unwrap_or("gujarat")
        .trim()
        .to_lowercase();
    let is_purnimanta = matches!(tradition_raw.as_str(), "purnimanta" | "north");
    let is_gujarat = tradition_raw == "gujarat";
    let view_mode_raw = obj
        .get("view_mode")
        .and_then(Value::as_str)
        .unwrap_or("lunar")
        .trim()
        .to_lowercase();
    let is_lunar_view = view_mode_raw != "gregorian";

    let target_lunar_masa = obj.get("lunar_masa").and_then(Value::as_u64).map(|v| (v as usize) % 12);
    let masa_type_req = obj
        .get("masa_type")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let target_is_adhik = obj
        .get("is_adhik")
        .and_then(Value::as_bool)
        .unwrap_or(masa_type_req == "adhik");

    #[derive(Clone)]
    struct DayScan {
        y: i64,
        m: i64,
        d: i64,
        sunrise_jd: f64,
        sunset_jd: f64,
        amanta_idx: usize,
        purnimanta_idx: usize,
        tradition_idx: usize,
        is_adhik: bool,
        is_nija: bool,
        basics: jyotish_panchanga::Panchanga,
    }

    let scan_day = |y: i64, m: i64, d: i64| -> Result<DayScan, ApiError> {
        let jd_noon_ut = tuple_to_jd_local((y, m, d, 12.0)) - tz / 24.0;
        let (sunrise_opt, sunrise_error) = match jyotish_panchanga::sunrise_jd_ut_with_mode(
            eph, jd_noon_ut, lat, lon, tz, rise_mode,
        ) {
            Ok(v) if v.is_finite() => (Some(v), None),
            Ok(_) => (None, Some("non-finite sunrise".to_string())),
            Err(e) => (None, Some(e)),
        };
        let (sunset_opt, sunset_error) = match jyotish_panchanga::sunset_jd_ut_with_mode(
            eph, jd_noon_ut, lat, lon, tz, rise_mode,
        ) {
            Ok(v) if v.is_finite() => (Some(v), None),
            Ok(_) => (None, Some("non-finite sunset".to_string())),
            Err(e) => (None, Some(e)),
        };
        let sunrise_jd = sunrise_opt.unwrap_or(jd_noon_ut);
        let sunset_jd = sunset_opt.unwrap_or(jd_noon_ut + 0.25);

        let basics = panchanga_from_known_rise_set(
            eph,
            sunrise_jd,
            tz,
            sunrise_opt,
            sunset_opt,
            sunrise_error,
            sunset_error,
        )?;
        // Polar days without sunrise use the actual lunar phase at the
        // instant anchor; with a known sunrise anchor directly there,
        // avoiding a duplicate sunrise search inside lunar_month_at.
        let lm = jyotish_panchanga::lunar_month_from_anchor_with_mode(
            eph, sunrise_jd, lat, lon, tz, rise_mode,
        )
        .map_err(|e| internal_err("PanchangaError", &e))?;
        let amanta_idx = ((lm.index + 11) % 12) as usize;
        let is_krishna = basics.tithi_index >= 16;
        let purnimanta_idx = if is_krishna && !lm.adhika_maasa {
            (amanta_idx + 1) % 12
        } else {
            amanta_idx
        };
        let tradition_idx = if is_purnimanta {
            purnimanta_idx
        } else {
            amanta_idx
        };
        Ok(DayScan {
            y,
            m,
            d,
            sunrise_jd,
            sunset_jd,
            amanta_idx,
            purnimanta_idx,
            tradition_idx,
            is_adhik: lm.adhika_maasa,
            is_nija: lm.nija_maasa,
            basics,
        })
    };

    struct LunarCycle {
        days: Vec<DayScan>,
        masa_idx: usize,
        is_adhik: bool,
        is_nija: bool,
    }

    let mut available_masas: Vec<Value> = Vec::new();
    let mut selected_days: Vec<DayScan> = Vec::new();
    let mut primary_masa_idx: usize = ((month + 7) % 12) as usize;
    let mut month_is_adhik = false;
    let mut month_is_nija = false;

    // Scan ~395 days starting Nov 1 of (year - 1) so lunar cycles and available_masas are exact.
    let start_scan_jd = tuple_to_jd_local((year - 1, 11, 1, 12.0));
    let mut cycles: Vec<LunarCycle> = Vec::new();
    let mut cached_lm: Option<(usize, bool, bool)> = None;
    let mut prev_scan_tithi: Option<u32> = None;
    for offset in 0..425 {
        let (sy, sm, sd, _) = jd_local_to_tuple(start_scan_jd + offset as f64);
        let ds = if let Some((c_amanta, c_adhik, c_nija)) = cached_lm {
            let jd_noon_ut = tuple_to_jd_local((sy, sm, sd, 12.0)) - tz / 24.0;
            let (sunrise_opt, sunrise_error) = match jyotish_panchanga::sunrise_jd_ut_with_mode(
                eph, jd_noon_ut, lat, lon, tz, rise_mode,
            ) {
                Ok(v) if v.is_finite() => (Some(v), None),
                Ok(_) => (None, Some("non-finite sunrise".to_string())),
                Err(e) => (None, Some(e)),
            };
            let (sunset_opt, sunset_error) = match jyotish_panchanga::sunset_jd_ut_with_mode(
                eph, jd_noon_ut, lat, lon, tz, rise_mode,
            ) {
                Ok(v) if v.is_finite() => (Some(v), None),
                Ok(_) => (None, Some("non-finite sunset".to_string())),
                Err(e) => (None, Some(e)),
            };
            let sunrise_jd = sunrise_opt.unwrap_or(jd_noon_ut);
            let sunset_jd = sunset_opt.unwrap_or(jd_noon_ut + 0.25);
            let basics = panchanga_from_known_rise_set(
                eph,
                sunrise_jd,
                tz,
                sunrise_opt,
                sunset_opt,
                sunrise_error,
                sunset_error,
            )?;
            let tithi = basics.tithi_index;
            // Lunar month changes only at the new-moon wrap (amanta)
            // and, for Purnimanta labelling, at the full-moon crossing.
            // Recompute only on those transitions instead of probing
            // every day near tithi boundaries.
            let new_moon_crossing = prev_scan_tithi.is_some_and(|p| tithi < p);
            let (amanta_idx, is_adhik, is_nija) =
                if new_moon_crossing || prev_scan_tithi.is_none() {
                    let lm = jyotish_panchanga::lunar_month_from_anchor_with_mode(
                        eph, sunrise_jd, lat, lon, tz, rise_mode,
                    )
                    .map_err(|e| internal_err("PanchangaError", &e))?;
                    (
                        ((lm.index + 11) % 12) as usize,
                        lm.adhika_maasa,
                        lm.nija_maasa,
                    )
                } else {
                    (c_amanta, c_adhik, c_nija)
                };
            cached_lm = Some((amanta_idx, is_adhik, is_nija));
            prev_scan_tithi = Some(tithi);
            let is_krishna = tithi >= 16;
            let purnimanta_idx = if is_krishna && !is_adhik {
                (amanta_idx + 1) % 12
            } else {
                amanta_idx
            };
            let tradition_idx = if is_purnimanta { purnimanta_idx } else { amanta_idx };
            DayScan {
                y: sy,
                m: sm,
                d: sd,
                sunrise_jd,
                sunset_jd,
                amanta_idx,
                purnimanta_idx,
                tradition_idx,
                is_adhik,
                is_nija,
                basics,
            }
        } else {
            let d = scan_day(sy, sm, sd)?;
            prev_scan_tithi = Some(d.basics.tithi_index);
            cached_lm = Some((d.amanta_idx, d.is_adhik, d.is_nija));
            d
        };
        if let Some(last) = cycles.last_mut() {
            if last.masa_idx == ds.tradition_idx
                && last.is_adhik == ds.is_adhik
                && last.is_nija == ds.is_nija
            {
                last.days.push(ds);
                continue;
            }
        }
        cycles.push(LunarCycle {
            masa_idx: ds.tradition_idx,
            is_adhik: ds.is_adhik,
            is_nija: ds.is_nija,
            days: vec![ds],
        });
    }

    // Build available_masas for the requested year.
    let mut seen_masas = std::collections::HashSet::new();
    let mut year_masa_items: Vec<(usize, bool, bool)> = Vec::new();
    for c in &cycles {
        // A lunar cycle belongs to the requested Gregorian year when any
        // of its days falls in that year (Amanta Pausha can start in
        // December of the previous year and still overlap January).
        let in_year = c.days.iter().any(|d| d.y == year);
        if in_year && seen_masas.insert((c.masa_idx, c.is_adhik)) {
            year_masa_items.push((c.masa_idx, c.is_adhik, c.is_nija));
        }
    }
    year_masa_items.sort_by_key(|&(idx, is_adhik, _)| {
        let ord = if is_gujarat {
            if idx >= 7 { idx - 7 } else { idx + 5 }
        } else {
            idx
        };
        ord * 2 + if is_adhik { 0 } else { 1 }
    });
    for &(idx, is_adhik, is_nija) in &year_masa_items {
        let m_name = CALENDAR_MASA_NAMES[idx];
        let m_type = if is_adhik {
            "adhik"
        } else if is_nija {
            "nija"
        } else {
            "regular"
        };
        available_masas.push(json!({
            "index": idx,
            "name": m_name,
            "is_adhik": is_adhik,
            "masa_type": m_type,
            "masa_id": format!("{}_{}_{}", year, m_name.to_lowercase(), m_type),
        }));
    }

    if is_lunar_view {
        let chosen = if let Some(target_m) = target_lunar_masa {
            cycles
                .iter()
                .find(|c| {
                    c.masa_idx == target_m
                        && c.is_adhik == target_is_adhik
                        && c.days[0].y == year
                })
                .or_else(|| {
                    cycles.iter().find(|c| {
                        c.masa_idx == target_m
                            && c.is_adhik == target_is_adhik
                            && (c.days[0].y == year || c.days[0].y == year + 1)
                    })
                })
                .or_else(|| {
                    cycles
                        .iter()
                        .find(|c| c.masa_idx == target_m && c.is_adhik == target_is_adhik)
                })
                .or_else(|| cycles.iter().find(|c| c.masa_idx == target_m))
        } else {
            cycles.iter().find(|c| {
                c.days
                    .iter()
                    .any(|d| d.y == year && d.m == month as i64 && d.d == 15)
            })
        };
        if let Some(c) = chosen {
            selected_days = c.days.clone();
            primary_masa_idx = c.masa_idx;
            month_is_adhik = c.is_adhik;
            month_is_nija = c.is_nija;
        }
    } else {
        let dim = days_in_month(year, month as i64);
        for d in 1..=dim {
            selected_days.push(scan_day(year, month as i64, d)?);
        }
    }

    let mut days_json: Vec<Value> = Vec::with_capacity(selected_days.len());
    let mut primary_masa = String::new();
    let mut primary_vikram = year + 57;
    let mut primary_shaka = year - 78;
    let mut primary_samvatsara = String::new();
    let mut primary_ritu = String::new();
    let mut primary_ayana = String::new();
    let mut cached_samvatsara: Option<String> = None;

    for (idx, ds) in selected_days.iter().enumerate() {
        let b = &ds.basics;
        let tithi_idx = b.tithi_index;
        let is_ekadashi = tithi_idx == 11 || tithi_idx == 26;
        let is_pradosh = tithi_idx == 13 || tithi_idx == 28;
        let is_purnima = tithi_idx == 15;
        let is_amavasya = tithi_idx == 30;

        let (mut vrats, festivals_error) =
            match jyotish_vratha::festivals_for_date(eph, ds.sunrise_jd, tz, lat, lon) {
                Ok(v) => (v, None),
                Err(e) => (Vec::new(), Some(e)),
            };
        if is_ekadashi && !vrats.iter().any(|v| v.contains("Ekadashi")) {
            vrats.push("Ekadashi Vrat".to_string());
        }
        if is_pradosh && !vrats.iter().any(|v| v.contains("Pradosh")) {
            vrats.push("Pradosh Vrat".to_string());
        }
        if is_purnima && !vrats.iter().any(|v| v.contains("Purnima")) {
            vrats.push("Purnima Vrat / Satyanarayan".to_string());
        }
        if is_amavasya && !vrats.iter().any(|v| v.contains("Amavasya")) {
            vrats.push("Amavasya / Pitru Tarpan".to_string());
        }
        if tithi_idx == 4 && !vrats.iter().any(|v| v.contains("Vinayaka")) {
            vrats.push("Vinayaka Chaturthi".to_string());
        }
        if tithi_idx == 19 && !vrats.iter().any(|v| v.contains("Sankashti")) {
            vrats.push("Sankashti Chaturthi".to_string());
        }

        // Exact Sankranti check between today's sunrise and next day's sunrise.
        let next_sunrise_jd = jyotish_panchanga::sunrise_jd_ut_with_mode(
            eph,
            ds.sunrise_jd + 1.0,
            lat,
            lon,
            tz,
            rise_mode,
        )
        .unwrap_or(ds.sunrise_jd + 1.0);
        let sun_today = eph.planet_longitude(ds.sunrise_jd, 0).unwrap_or(0.0);
        let sun_next = eph.planet_longitude(next_sunrise_jd, 0).unwrap_or(sun_today);
        let s1 = sign_of_longitude(sun_today).0;
        let s2 = sign_of_longitude(sun_next).0;
        let is_sankranti = s1 != s2;
        if is_sankranti && !vrats.iter().any(|v| v.contains("Sankranti")) {
            vrats.push(sankranti_label_for_sign(s2));
        }

        let (ritu, ayana) = calendar_ritu_ayana(sun_today);
        let kaala = jyotish_panchanga::kaala_windows(ds.sunrise_jd, ds.sunset_jd, b.vaara);
        let abhijit = jyotish_panchanga::abhijit_muhurta_window(ds.sunrise_jd, ds.sunset_jd);

        // Samvatsara changes once per year at Mesha sankranti (when
        // the Sun enters Aries, s2==0). Recompute only then instead of
        // doing a ~500-call sankranti search for every day; evaluate at
        // the next sunrise (after the crossing) so the new year is the
        // published one for the crossing day and following days.
        if cached_samvatsara.is_none() || (is_sankranti && s2 == 0) {
            let eval_jd = if is_sankranti && s2 == 0 {
                next_sunrise_jd
            } else {
                ds.sunrise_jd
            };
            cached_samvatsara = Some(
                jyotish_panchanga::samvatsara_index_at(eph, eval_jd, tz)
                    .map(jyotish_panchanga::samvatsara_name)
                    .unwrap_or("")
                    .to_string(),
            );
        }
        let samvatsara: &str = cached_samvatsara.as_deref().unwrap_or("");
        // Chaitra Shukla Pratipada (lunar new year) has occurred in this
        // Gregorian year when we are past Chaitra month; before it (Jan-
        // Mar, or early April while still in Phalguna) the previous
        // year's era applies. Gujarat's Kartika new year falls in
        // Oct/Nov of the current Gregorian year (never Jan-Mar).
        let chaitra_ny = (ds.m >= 4 && ds.amanta_idx != 11)
            || (ds.m == 3 && ds.amanta_idx == 0);
        let gujarat_ny = ds.m >= 10 && ds.amanta_idx >= 7;
        let is_after_ny = if is_gujarat { gujarat_ny } else { chaitra_ny };
        let vikram_samvat = if is_after_ny { ds.y + 57 } else { ds.y + 56 };
        let shaka_samvat = if chaitra_ny { ds.y - 78 } else { ds.y - 79 };

        let m_amanta = CALENDAR_MASA_NAMES[ds.amanta_idx];
        let m_purnimanta = CALENDAR_MASA_NAMES[ds.purnimanta_idx];
        if idx == 14 || primary_masa.is_empty() {
            if !is_lunar_view {
                // Gregorian view: derive the reported masa index from the
                // representative day so primary_masa_index and masa_id
                // agree with primary_masa.
                primary_masa_idx = if is_purnimanta {
                    ds.purnimanta_idx
                } else {
                    ds.amanta_idx
                };
                month_is_adhik = ds.is_adhik;
                month_is_nija = ds.is_nija;
            }
            primary_masa = if month_is_adhik {
                format!("Adhik {}", CALENDAR_MASA_NAMES[primary_masa_idx])
            } else {
                CALENDAR_MASA_NAMES[primary_masa_idx].to_string()
            };
            primary_vikram = vikram_samvat;
            primary_shaka = shaka_samvat;
            primary_samvatsara = samvatsara.to_string();
            primary_ritu = ritu.to_string();
            primary_ayana = ayana.to_string();
        }

        let wd_idx = (b.vaara as usize) % 7;
        let weekday_en = WEEKDAY_NAMES[wd_idx];
        // VARA_SANSKRIT_NAMES is Monday=0..Sunday=6 whereas WEEKDAY_NAMES is Sunday=0..Saturday=6.
        let vara_sanskrit = VARA_SANSKRIT_NAMES[(wd_idx + 6) % 7];
        let nak_idx = b.nakshatra_index_0based() % 27;
        let day_str = format!("{:02}/{:02}/{}", ds.d, ds.m, ds.y);

        days_json.push(json!({
            "date": day_str,
            "day_of_month": ds.d,
            "tithi_day_number": idx + 1,
            "day_of_week": weekday_en,
            "vara_sanskrit": vara_sanskrit,
            "tithi_name": b.tithi_name,
            "tithi_index": tithi_idx,
            "paksha": b.paksha,
            "nakshatra_name": NAKSHATRA_NAMES[nak_idx],
            "yoga_name": b.yoga_name,
            "karana_name": b.karana_name(),
            "masa_amanta": m_amanta,
            "masa_purnimanta": m_purnimanta,
            "is_adhika": ds.is_adhik,
            "ritu": ritu,
            "ayana": ayana,
            "vikram_samvat": vikram_samvat,
            "shaka_samvat": shaka_samvat,
            "sunrise": if b.sunrise_jd_ut.is_finite() { json!(fmt_local_hm(ds.sunrise_jd, tz)) } else { Value::Null },
            "sunset": if b.sunset_jd_ut.is_finite() { json!(fmt_local_hm(ds.sunset_jd, tz)) } else { Value::Null },
            "sunrise_error": b.sunrise_error,
            "sunset_error": b.sunset_error,
            "rahu_kaal": if b.sunrise_jd_ut.is_finite() && b.sunset_jd_ut.is_finite() {
                json!(format!("{} - {}", fmt_local_hm(kaala.rahu_kaalam.0, tz), fmt_local_hm(kaala.rahu_kaalam.1, tz)))
            } else { Value::Null },
            "abhijit_muhurat": if b.sunrise_jd_ut.is_finite() && b.sunset_jd_ut.is_finite() {
                json!(format!("{} - {}", fmt_local_hm(abhijit.0, tz), fmt_local_hm(abhijit.1, tz)))
            } else { Value::Null },
            "vrats": vrats,
            "festivals_error": festivals_error,
            "is_ekadashi": is_ekadashi,
            "is_pradosh": is_pradosh,
            "is_purnima": is_purnima,
            "is_amavasya": is_amavasya,
            "is_sankranti": is_sankranti,
            "festival": vrats.first().cloned(),
        }));
    }

    let masa_type_str = if month_is_adhik {
        "adhik"
    } else if month_is_nija {
        "nija"
    } else {
        "regular"
    };
    let start_date = selected_days
        .first()
        .map(|d| format!("{:02}/{:02}/{}", d.d, d.m, d.y))
        .unwrap_or_default();
    let end_date = selected_days
        .last()
        .map(|d| format!("{:02}/{:02}/{}", d.d, d.m, d.y))
        .unwrap_or_default();

    Ok(json!({
        "requested_year": year,
        "requested_month": month,
        "tradition": if is_purnimanta { "Purnimanta" } else { "Amanta" },
        "view_mode": if is_lunar_view { "lunar" } else { "gregorian" },
        "primary_masa": primary_masa,
        "primary_masa_index": primary_masa_idx,
        "is_adhika": month_is_adhik,
        "masa_type": masa_type_str,
        "masa_id": format!("{}_{}_{}", year, CALENDAR_MASA_NAMES[primary_masa_idx].to_lowercase(), masa_type_str),
        "primary_vikram_samvat": primary_vikram,
        "primary_shaka_samvat": primary_shaka,
        "primary_samvatsara": primary_samvatsara,
        "primary_ritu": primary_ritu,
        "primary_ayana": primary_ayana,
        "start_date": start_date,
        "end_date": end_date,
        "days": days_json,
        "available_masas": available_masas,
    }))
}

// ---------------------------------------------------------------------------
// Sphutas / doshas / argala (jyotish-sphuta)
// ---------------------------------------------------------------------------

fn sphuta_positions(core: &Core) -> Vec<jyotish_sphuta::ChartPosition> {
    let mut v: Vec<jyotish_sphuta::ChartPosition> = (0..9)
        .map(|p| jyotish_sphuta::ChartPosition::from_longitude(p as u8, core.longitudes[p]))
        .collect();
    v.push(jyotish_sphuta::ChartPosition::from_longitude(
        9,
        core.lagna_long,
    ));
    v
}

/// `POST /api/v1/chart/sphutas` (`service.sphutas_block`).
pub fn sphutas_block<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let lagna_long = lagna_for(eph, &birth)?;
    let ctx =
        jyotish_sphuta::BirthCtx::new(birth.jd_ut, birth.tz, birth.lat, birth.lon, lagna_long);
    // Exact Gulika tier when the backend exposes exact rise/set
    // (<=4.5e-4 deg vs oracle); generic resolver (Exact/Approx/Missing)
    // otherwise or on exact-route failure (circumpolar).
    let report = jyotish_sphuta::sphutas_report_exact(eph, &ctx)
        .ok()
        .unwrap_or_else(|| jyotish_sphuta::sphutas_report(eph, &ctx));
    let (values, skipped, source) = report;
    let source_label = gulika_source_label(source);
    let mut out = Map::new();
    for (name, v) in &values {
        out.insert(
            name.clone(),
            json!({
                "sign": v.sign,
                "sign_degree": r6(v.sign_degree),
                "longitude_deg": r6(v.longitude_deg),
                // Extension field: which Gulika tier backs this value
                // (Exact supplied / ExactSwiss / Approx / Missing).
                "source": source_label,
            }),
        );
    }
    Ok(json!({
        "sphutas": Value::Object(out),
        "skipped": skipped,
        "gulika_source": source_label,
        "note": "Sphuta points recomputed per request by the Rust sphuta port (exact Swiss Gulika tier when available; generic Exact/Approx/Missing otherwise, labelled per value).",
    }))
}

/// `GulikaSource` tier label used in API payloads.
pub(crate) fn gulika_source_label(source: jyotish_sphuta::GulikaSource) -> &'static str {
    match source {
        jyotish_sphuta::GulikaSource::Exact => "Exact",
        jyotish_sphuta::GulikaSource::ExactSwiss => "ExactSwiss",
        jyotish_sphuta::GulikaSource::Approx => "Approx",
        jyotish_sphuta::GulikaSource::Missing => "Missing",
    }
}

/// `POST /api/v1/chart/doshas` (`service.doshas_block`).
pub fn doshas_block<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let core = compute_core(eph, &birth)?;
    let report = jyotish_sphuta::doshas(&sphuta_positions(&core));
    let doshas = json!({
        "kala_sarpa": report.kala_sarpa,
        "manglik": [report.manglik.present, report.manglik.has_exceptions, report.manglik.exception_indices],
        "pitru_dosha": [report.pitru_dosha.present, report.pitru_dosha.condition_indices],
        "guru_chandala": [report.guru_chandala.present, report.guru_chandala.jupiter_stronger],
        "kalathra": report.kalathra,
        "ghata": report.ghata,
        "shrapit": report.shrapit,
        "ganda_moola": report.ganda_moola,
    });
    Ok(json!({
        "doshas": doshas,
        "moon_nakshatra": report.moon_nakshatra_name,
        "moon_pada": report.moon_nakshatra_pada,
        "note": "Engine dosha flags only; regional conventions vary. Do not present as verdicts.",
    }))
}

/// `POST /api/v1/chart/argala` (`service.argala_block`).
///
/// Note: planet names here are the engine-correct names (multi-planet
/// signs list every planet); the hosted service's tokenizer drops some
/// co-sign planets from its concatenated tokens — see module docs.
pub fn argala_block<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let core = compute_core(eph, &birth)?;
    let houses = jyotish_sphuta::argala(&sphuta_positions(&core));
    let houses_json: Vec<Value> = houses
        .iter()
        .map(|h| {
            json!({
                "house": h.house,
                "sign": h.sign,
                "argala": h.argala,
                "virodhargala": h.virodhargala,
            })
        })
        .collect();
    Ok(json!({
        "houses": houses_json,
        "note": "Engine argala/virodhargala per house (slots: argala 2/4/5/11, virodha 12/10/9/3 from the reference house).",
    }))
}

// ---------------------------------------------------------------------------
// Yogas / longevity / bhava-chalit
// ---------------------------------------------------------------------------

fn sphuta_point_json(p: &jyotish_yogas::SphutaPoint) -> Value {
    json!({
        "longitude_deg": r6(p.longitude_deg),
        "sign": SIGN_CODES[p.sign_idx % 12],
        "sign_degree": r6(p.degree_in_sign),
        "nakshatra": p.nakshatra_name,
        "nakshatra_pada": p.pada,
        "nakshatra_lord": p.lord_name,
    })
}

/// `POST /api/v1/chart/yogas` (`service.yogas_block` analogue; the
/// hosted block returns the engine's Ava-Saha text block, this port
/// returns the structured `jyotish-yogas` info — see module docs).
pub fn yogas_block<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let core = compute_core(eph, &birth)?;
    let positions: Vec<jyotish_yogas::ChartPosition> = (0..9)
        .map(|p| jyotish_yogas::ChartPosition::from_longitude(p as u8, core.longitudes[p]))
        .collect();
    // Compute Maandi so the classical catalogue's yuddha_marana Maandi
    // branch is included (BUG-12).
    let maandi_lon = {
        let ctx = jyotish_sphuta::BirthCtx::new(
            birth.jd_ut,
            birth.tz,
            birth.lat,
            birth.lon,
            core.lagna_long,
        );
        jyotish_yogas::maandi_longitude(eph, &ctx)
            .or_else(|| jyotish_sphuta::maandi_longitude_exact(eph, &ctx).ok())
    };
    let info = jyotish_yogas::yoga_info(&positions, core.lagna_sign());
    let catalogue = jyotish_yogas::detect_classical_yogas_catalogue_with_maandi(
        &positions,
        core.lagna_sign(),
        maandi_lon,
    );
    let ava_saha = match &info.ava_saha {
        Some(a) => json!({
            "yogi": sphuta_point_json(&a.yogi),
            "sahayogi_planet": PLANET_NAMES[a.sahayogi_planet as usize],
            "sahayogi_planet_id": a.sahayogi_planet,
            "avayogi": sphuta_point_json(&a.avayogi),
        }),
        None => Value::Null,
    };
    let classical: Vec<Value> = catalogue
        .iter()
        .map(|y| json!({"name": y.name, "planets": y.planets}))
        .collect();
    let raja_detected =
        jyotish_yogas::detect_raja_yogas_for_lagna(&positions, core.lagna_sign());
    let raja_yogas: Vec<Value> = raja_detected
        .iter()
        .map(|y| json!({"name": y.name, "planets": y.planets}))
        .collect();
    Ok(json!({
        "yogas_engine_raw": {
            "ava_saha": ava_saha,
            "classical_yogas": classical,
            "raja_yogas": raja_yogas,
        },
        "catalogue_keys_ported": jyotish_yogas::CLASSICAL_YOGAS_PORTED,
        "note": "Engine yoga identifications (PyJHora). Verify against placements before interpreting; engine descriptions are not used as evidence by the skill. Classical detections cover the ported jyotish-yogas catalogue subset; raja_yogas uses the correct natal lagna (the parity wrapper detect_raja_yogas preserves PyJHora's lagna-0 quirk).",
    }))
}

/// `POST /api/v1/chart/longevity` (`service.longevity_block`).
pub fn longevity_block<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let profile = parse_profile(req.get("profile"))?;
    let lagna_long = lagna_for(eph, &birth)?;
    // Extension option `mode`: "Intended" (default, hosted-compatible
    // intended semantics) or "OracleError" (reproduces the Python
    // TypeError class when Moon and Mars share a sign; surfaced as a
    // 422 validation detail rather than a fabricated report).
    let mode_label = req
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("Intended")
        .to_ascii_lowercase();
    let mode = match mode_label.as_str() {
        "intended" => jyotish_longevity::AlpayuMode::Intended,
        "oracleerror" | "oracle_error" => jyotish_longevity::AlpayuMode::OracleError,
        other => {
            return Err(ApiError::validation(format!(
                "unsupported longevity mode: {other} (Intended, OracleError)"
            )))
        }
    };
    let positions = jyotish_longevity::chart_input_from_ephemeris(eph, birth.jd_ut, lagna_long)
        .map_err(|e| internal_err("LongevityError", &e))?;
    let hora = jyotish_longevity::hora_lagna_deg(eph, birth.jd_ut, birth.tz, birth.lat, birth.lon)
        .map_err(|e| internal_err("LongevityError", &e))?;
    let report = jyotish_longevity::longevity_report_mode(&positions, hora, mode).map_err(|e| {
        if e.contains("alpayu_checks_error") {
            ApiError::validation(e)
        } else {
            internal_err("LongevityError", &e)
        }
    })?;
    Ok(json!({
        "life_span_classification": {
            "code": report.life_span_classification_code,
            "name": report.life_span_classification_name,
        },
        "baladrishta_checks": report.baladrishta_checks,
        "alpayu_checks": report.alpayu_checks,
        "madhyayu_checks": report.madhyayu_checks,
        "mode": mode_label,
        "profile": profile.echo(),
        "note": "PyJHora longevity classification supplied as calculation data only. Traditional systems differ (Pindayus, Nisargika, Ashtakavarga-Ayu, Jaimini corrections are not computed here); never present as a lifespan or death-timing prediction.",
    }))
}

/// `POST /api/v1/chart/bhava-chalit` (`service.bhava_chalit_chart`).
pub fn bhava_chalit<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let profile = parse_profile(req.get("profile"))?;
    let core = compute_core(eph, &birth)?;
    // KN Rao method-1 spans ignore sunrise/sunset; fall back to jd_ut.
    let sunrise =
        jyotish_panchanga::sunrise_jd_ut(eph, birth.jd_ut, birth.lat, birth.lon, birth.tz)
            .unwrap_or(birth.jd_ut);
    let sunset = jyotish_panchanga::sunset_jd_ut(eph, birth.jd_ut, birth.lat, birth.lon, birth.tz)
        .unwrap_or(birth.jd_ut);
    let mut planet_lons: Vec<(u8, f64)> = vec![(9, core.lagna_long)];
    planet_lons.extend((0..9u8).map(|p| (p, core.longitudes[p as usize])));
    let spans =
        jyotish_chart::bhava_madhya(core.lagna_long, sunrise, sunset, birth.jd_ut, &planet_lons);
    let houses: Vec<Value> = spans
        .iter()
        .map(|s| {
            let planets: Vec<Value> = s
                .planets
                .iter()
                .map(|&pid| {
                    if pid == 9 {
                        json!("Ascendant")
                    } else {
                        json!(PLANET_NAMES[pid as usize])
                    }
                })
                .collect();
            json!({
                "house": s.house,
                "begin": point_value(s.begin.longitude_deg),
                "madhya": point_value(s.madhya.longitude_deg),
                "end": point_value(s.end.longitude_deg),
                "planets": planets,
            })
        })
        .collect();
    Ok(json!({
        "houses": houses,
        "profile": profile.echo(),
        "note": "Bhava-madhya spans (KN Rao method 1 via jyotish-chart); planet tokens mapped to names, 'L' = Ascendant.",
    }))
}

// ---------------------------------------------------------------------------
// Match compatibility
// ---------------------------------------------------------------------------

fn resolve_side<E: Ephemeris + 'static>(eph: &E, side: &Value) -> Result<(u32, u32), ApiError> {
    let obj = side
        .as_object()
        .ok_or_else(|| ApiError::validation("match side must be an object"))?;
    if let Some(bd) = obj.get("birth_data") {
        let birth = parse_birth(bd)?;
        // Match `app/main.py::_compat_resolve`: each side may carry its
        // own profile (`side.get("profile") or {}`). The compatibility
        // kootas depend only on the Moon nakshatra/pada, so re-base the
        // Moon longitude from the service ephemeris's ayanamsa to the
        // side profile's ayanamsa when they differ.
        let side_profile = parse_profile(obj.get("profile"))?;
        let side_mode = side_profile.ayanamsa_mode()?;
        let base_ayan = eph.ayanamsa_deg(birth.jd_ut).unwrap_or(0.0);
        let side_ayan = eph
            .ayanamsa_deg_for_mode(birth.jd_ut, side_mode)
            .unwrap_or(base_ayan);
        let moon_lon = (eph.planet_longitude(birth.jd_ut, 1).map_err(eph_err)? + base_ayan
            - side_ayan)
            .rem_euclid(360.0);
        let (nak0, pada) = nakshatra_pada(moon_lon);
        return Ok(((nak0 + 1) as u32, pada as u32));
    }
    let nak = obj
        .get("nakshatra_index")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| ApiError::validation("side requires nakshatra_index/pada or birth_data"))?;
    let pada = obj
        .get("pada")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| ApiError::validation("side requires nakshatra_index/pada or birth_data"))?;
    Ok((nak as u32, pada as u32))
}

/// `POST /api/v1/match/compatibility` (`service.compatibility` via
/// `_compat_resolve`). Each side's optional `profile` is honoured for
/// its Moon ayanamsa, matching Python's `side.get("profile") or {}`.
pub fn compatibility_handler<E: Ephemeris + 'static>(
    eph: &E,
    req: &Value,
) -> Result<Value, ApiError> {
    let boy = req
        .get("boy")
        .ok_or_else(|| ApiError::validation("boy is required"))?;
    let girl = req
        .get("girl")
        .ok_or_else(|| ApiError::validation("girl is required"))?;
    let method = match req.get("method") {
        None | Some(Value::Null) => "North".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(ApiError::validation("method must be a string")),
    };
    let (b_nak, b_pada) = resolve_side(eph, boy)?;
    let (g_nak, g_pada) = resolve_side(eph, girl)?;
    // South reports are classical by default (varna/nadi use the actual
    // VarnaArray/NadiArray tests). `classical_south` is accepted as a
    // backward-compatible no-op selector.
    let classical_south = req
        .get("classical_south")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    // Extension option `use_astroyogi_method: true` (North only):
    // select PyJHora's VasiyaArray_AstroYogi vashya table.
    let use_astroyogi_method = req
        .get("use_astroyogi_method")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let is_south = method
        .chars()
        .take(5)
        .collect::<String>()
        .eq_ignore_ascii_case("south");
    let report = if classical_south {
        jyotish_match::CompatibilityReport::South(
            jyotish_match::try_compatibility_south_classical(b_nak, b_pada, g_nak, g_pada)
                .map_err(ApiError::validation)?,
        )
    } else if use_astroyogi_method && !is_south {
        jyotish_match::CompatibilityReport::North(
            jyotish_match::try_compatibility_north_with_options(b_nak, b_pada, g_nak, g_pada, true)
                .map_err(ApiError::validation)?,
        )
    } else {
        jyotish_match::compatibility(b_nak, b_pada, g_nak, g_pada, &method)
            .map_err(ApiError::validation)?
    };
    let flags = |f: &jyotish_match::PoruthamFlags| {
        json!({
            "mahendra": f.mahendra,
            "vedha": f.vedha,
            "rajju": f.rajju,
            "sthree_dheerga": f.sthree_dheerga,
        })
    };
    Ok(match report {
        jyotish_match::CompatibilityReport::North(n) => {
            let mut kootas = Map::new();
            for (name, k) in n.kootas() {
                kootas.insert(name.to_string(), json!({"score": k.score, "max": k.max}));
            }
            json!({
                "method": "North",
                "kootas": Value::Object(kootas),
                "total_score": n.total_score,
                "max_score": n.max_score,
                "flags": flags(&n.flags),
            })
        }
        jyotish_match::CompatibilityReport::South(s) => {
            let mut poruthams = Map::new();
            for (name, p) in s.poruthams() {
                poruthams.insert(name.to_string(), json!({"matched": p.matched}));
            }
            let mut out = json!({
                "method": "South",
                "poruthams": Value::Object(poruthams),
                "flags": flags(&s.flags),
                "matched_count": s.matched_count,
            });
            if classical_south {
                out.as_object_mut().expect("south object").insert(
                    "classical_semantics".into(),
                    json!("classical varna/nadi semantics (default since truth-side correction)"),
                );
            }
            out
        }
    })
}

// ---------------------------------------------------------------------------
// Not-yet-integrated stubs (501) — validated inputs, no fabricated data
// ---------------------------------------------------------------------------

/// `POST /api/v1/chart/tajaka` (`service.tajaka_annual`).
///
/// Shape mirrors the hosted block exactly: `{target_year,
/// varsha_pravesh_local: [[y,m,d],"HH:MM:SS"], annual_lagna, planets,
/// lord_of_the_year_raw | lord_of_the_year_error, sahams,
/// yogas_detected}`, plus one documented addition `muntha`
/// (hosted derives it internally for lord candidates but does not
/// serialize it; the parity harness checks it against
/// `(annual lagna sign + years) % 12`).
///
/// **Sahams decision (harness contract):** the hosted *service*
/// block returns `sahams: {}` — its wrapper calls
/// `saham.<name>_saham(positions)` (service.py:883) while the engine
/// fns take `(jd, place)`, so every call raises and is swallowed.
/// `parity/check_tajaka_api.py` (the harness contract for this
/// wiring) explicitly decides: serve the **direct** saham.py values
/// (36 sahams), not the `{}` artifact, shaped exactly as the service
/// intended (`{longitude_deg, sign, sign_degree}` per saham). The
/// `{}` divergence is a known-shape class in the harness, never an
/// equivalence. Evidence: `parity/tajaka_api_vectors.json`
/// (`oracle_direct_sahams` per sample; harness roga spot-check
/// tolerance ≤0.002°).
///
/// Validation mirrors hosted: `years = target_year - birth_year + 1`;
/// `years < 1` -> 422 `"target_year must be after birth year"`
/// (hosted ValueError mapping). There is no backward mode on this
/// route (hosted `TajakaReq` has no such field).
pub fn tajaka_handler<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let target_year = req
        .get("target_year")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ApiError::validation("target_year is required and must be an integer"))?;
    if target_year < birth.year {
        return Err(ApiError::validation("target_year must be after birth year"));
    }
    let annual = jyotish_tajaka::tajaka_annual(
        eph,
        birth.jd_ut,
        birth.tz,
        target_year,
        birth.lat,
        birth.lon,
    )
    .map_err(|e| {
        if e.contains("target_year must be after birth year") {
            ApiError::validation(e)
        } else {
            internal_err("TajakaError", &e)
        }
    })?;
    let chart = &annual.chart;
    let (pravesh_y, pravesh_m, pravesh_d, _) =
        jyotish_core::jd_ut_to_local_tuple(chart.pravesh_jd_ut, birth.tz);
    let planets: Vec<Value> = chart
        .planets
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "sign": p.sign_code,
                "sign_degree": r6(p.sign_degree),
                "full_degree": r6(p.full_degree),
                "house_from_annual_lagna": p.house_from_annual_lagna,
                "retrograde": p.retrograde,
            })
        })
        .collect();
    // Direct saham.py values (see decision note above), shaped as the
    // hosted service intended per saham.
    let mut sahams = Map::new();
    for (name, lon) in &annual.sahams {
        let (s_idx, deg) = sign_of_longitude(*lon);
        sahams.insert(
            name.clone(),
            json!({
                "longitude_deg": r6(lon.rem_euclid(360.0)),
                "sign": SIGN_CODES[s_idx],
                "sign_degree": r6(deg),
            }),
        );
    }
    let mut yogas_detected = Map::new();
    for (key, values) in annual.yogas_detected() {
        let rendered: Vec<Value> = values
            .iter()
            .map(|v| match v {
                jyotish_tajaka::yoga::YogaValue::Text(s) => json!(s),
                jyotish_tajaka::yoga::YogaValue::Names(names) => json!(names),
            })
            .collect();
        yogas_detected.insert(key, Value::Array(rendered));
    }
    let mut out = json!({
        "target_year": chart.target_year,
        "varsha_pravesh_local": [
            [pravesh_y, pravesh_m, pravesh_d],
            fmt_local_time(chart.pravesh_jd_ut, birth.tz),
        ],
        "annual_lagna": {
            "sign": SIGN_CODES[chart.lagna_sign % 12],
            "sign_degree": r6(chart.lagna_deg),
            "longitude_deg": r6(chart.lagna_longitude_deg),
        },
        "planets": planets,
        "muntha": {
            "sign": SIGN_CODES[chart.muntha_sign % 12],
            "sign_index": chart.muntha_sign,
        },
        "sahams": Value::Object(sahams),
        "yogas_detected": Value::Object(yogas_detected),
    });
    // Lord of the year: hosted emits exactly one of raw/error
    // (raw stringified; the KeyError class e.g. "KeyError: 8" for
    // Mumbai-2026 survives as lord_of_the_year_error).
    let obj = out.as_object_mut().expect("tajaka object");
    match &chart.lord_of_year_error {
        Some(e) => {
            obj.insert("lord_of_the_year_error".into(), json!(e));
        }
        None => {
            let raw = chart
                .lord_of_year_raw
                .map(|v| v.to_string())
                .unwrap_or_default();
            obj.insert("lord_of_the_year_raw".into(), json!(raw));
        }
    }
    Ok(out)
}

fn r4(x: f64) -> f64 {
    (x * 1e4).round() / 1e4
}

/// `POST /api/v1/chart/strength` (`service.strength_block`).
///
/// Field mapping (hosted -> Rust `jyotish-strengths`):
/// * `shadbala` — hosted transposes the engine's 9-row matrix into
///   `{planet: {sthana_bala, kaala_bala, dig_bala, cheshta_bala,
///   naisargika_bala, drik_bala, total_shashtiamsa, total_rupas,
///   strength_ratio_raw}}`; `shadbala()` returns exactly this row shape
///   (values rounded to 4dp here, as hosted).
/// * `bhava_bala` — hosted transposes the engine's 3×12 matrix into
///   `[{house, total_shashtiamsa, rupas, ratio_raw}]`; `bhava_bala()`
///   returns that per-house shape directly.
/// * `panchavargeeya_bala` / `dwadasavargeeya_bala` / `harsha_bala` —
///   hosted `_planet_values` (rounded floats); crate maps keyed by
///   planet name (dwadasa/harsha counts emitted as floats here).
/// * `bhava_drishti_bala` — `[{house, value}]`; crate rows carry the
///   same fields.
/// * `aspect_relationship` — `{planet: {planet: value}}` (9×9);
///   `planet_aspect_relationship_table()` rows already are
///   aspecting-planet × aspected-planet, matching the hosted keying.
/// * `vimshopaka_shadvarga/saptavarga/dasavarga` — hosted reads these
///   from `charts.vimsopaka_*_of_planets` shaping each raw
///   `[count, group, score]` triple into `{amsa_name, group, score}`
///   (service.py:1357-1379; exactly these three keys — the hosted
///   loop has no shodhasavarga entry). `jyotish-strengths` per-set fns
///   return `VimshopakaRow{count,amsa_name,group,score}`; we emit the
///   hosted triple (count folded into amsa_name, score rounded 4dp),
///   one best-effort limb per set.
///
/// Like hosted, each limb is best-effort: a failing limb yields a
/// `<key>_error` entry instead of failing the whole block. Lagna comes
/// from this crate's ascendant helper (same as chart_core).
pub fn strength_handler<E: Ephemeris + 'static>(eph: &E, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_birth(birth_data_of(req)?)?;
    let _profile = parse_profile(req.get("profile"))?;
    let lagna_long = lagna_for(eph, &birth)?;
    let jd = birth.jd_ut;
    let mut out = Map::new();

    match jyotish_strengths::shadbala(eph, jd, birth.tz, birth.lat, birth.lon, lagna_long) {
        Ok(set) => {
            let mut per_planet = Map::new();
            for (planet, row) in &set.per_planet {
                per_planet.insert(
                    planet.clone(),
                    json!({
                        "sthana_bala": r4(row.sthana_bala),
                        "kaala_bala": r4(row.kaala_bala),
                        "dig_bala": r4(row.dig_bala),
                        "cheshta_bala": r4(row.cheshta_bala),
                        "naisargika_bala": r4(row.naisargika_bala),
                        "drik_bala": r4(row.drik_bala),
                        "total_shashtiamsa": r4(row.total_shashtiamsa),
                        "total_rupas": r4(row.total_rupas),
                        "strength_ratio_raw": r4(row.strength_ratio_raw),
                    }),
                );
            }
            out.insert("shadbala".into(), Value::Object(per_planet));
        }
        Err(e) => {
            out.insert("shadbala_error".into(), json!(e));
        }
    }
    match jyotish_strengths::bhava_bala(eph, jd, birth.tz, birth.lat, birth.lon, lagna_long) {
        Ok(set) => {
            let rows: Vec<Value> = set
                .per_house
                .iter()
                .map(|r| {
                    json!({
                        "house": r.house,
                        "total_shashtiamsa": r4(r.total_shashtiamsa),
                        "rupas": r4(r.rupas),
                        "ratio_raw": r4(r.ratio_raw),
                    })
                })
                .collect();
            out.insert("bhava_bala".into(), Value::Array(rows));
        }
        Err(e) => {
            out.insert("bhava_bala_error".into(), json!(e));
        }
    }
    // Vimshopaka blocks (hosted loop order: after bhava_bala, before
    // the additional balas; per-set best-effort like hosted). Hosted
    // emits exactly these three keys (no shodhasavarga).
    {
        fn vimshopaka_block(
            map: &std::collections::BTreeMap<String, jyotish_strengths::VimshopakaRow>,
        ) -> Value {
            let mut block = Map::new();
            for (planet, row) in map {
                block.insert(
                    planet.clone(),
                    json!({
                        "amsa_name": row.amsa_name,
                        "group": row.group,
                        "score": r4(row.score),
                    }),
                );
            }
            Value::Object(block)
        }
        match jyotish_strengths::vimshopaka_shadvarga_bala(eph, jd, lagna_long) {
            Ok(map) => {
                out.insert("vimshopaka_shadvarga".into(), vimshopaka_block(&map));
            }
            Err(e) => {
                out.insert("vimshopaka_shadvarga_error".into(), json!(e));
            }
        }
        match jyotish_strengths::vimshopaka_saptavarga_bala(eph, jd, lagna_long) {
            Ok(map) => {
                out.insert("vimshopaka_saptavarga".into(), vimshopaka_block(&map));
            }
            Err(e) => {
                out.insert("vimshopaka_saptavarga_error".into(), json!(e));
            }
        }
        match jyotish_strengths::vimshopaka_dasavarga_bala(eph, jd, lagna_long) {
            Ok(map) => {
                out.insert("vimshopaka_dasavarga".into(), vimshopaka_block(&map));
            }
            Err(e) => {
                out.insert("vimshopaka_dasavarga_error".into(), json!(e));
            }
        }
        // Extension set: the crate exposes a fourth (shodhasa) set the
        // hosted service never emits; included under the extension
        // note so parity consumers can ignore it.
        match jyotish_strengths::vimshopaka_shodhasavarga_bala(eph, jd, lagna_long) {
            Ok(map) => {
                out.insert("vimshopaka_shodhasavarga".into(), vimshopaka_block(&map));
                out.insert(
                    "vimshopaka_shodhasavarga_note".into(),
                    json!("extension: 16-varga vimshopaka set (hosted service emits only shadvarga/saptavarga/dasavarga)"),
                );
            }
            Err(e) => {
                out.insert("vimshopaka_shodhasavarga_error".into(), json!(e));
            }
        }
    }
    match jyotish_strengths::pancha_vargeeya_bala(eph, jd) {
        Ok(map) => {
            let obj: Map<String, Value> = map
                .iter()
                .map(|(k, v)| (k.clone(), json!(r4(*v))))
                .collect();
            out.insert("panchavargeeya_bala".into(), Value::Object(obj));
        }
        Err(e) => {
            out.insert("panchavargeeya_bala_error".into(), json!(e));
        }
    }
    match jyotish_strengths::dwadhasa_vargeeya_bala(eph, jd) {
        Ok(map) => {
            let obj: Map<String, Value> = map
                .iter()
                .map(|(k, v)| (k.clone(), json!(*v as f64)))
                .collect();
            out.insert("dwadasavargeeya_bala".into(), Value::Object(obj));
        }
        Err(e) => {
            out.insert("dwadasavargeeya_bala_error".into(), json!(e));
        }
    }
    match jyotish_strengths::harsha_bala(eph, jd, birth.tz, birth.lat, birth.lon, lagna_long, 1) {
        Ok(map) => {
            let obj: Map<String, Value> = map
                .iter()
                .map(|(k, v)| (k.clone(), json!(*v as f64)))
                .collect();
            out.insert("harsha_bala".into(), Value::Object(obj));
        }
        Err(e) => {
            out.insert("harsha_bala_error".into(), json!(e));
        }
    }
    match jyotish_strengths::bhava_drishti_bala(eph, jd, birth.lat, lagna_long) {
        Ok(rows) => {
            let rows: Vec<Value> = rows
                .iter()
                .map(|r| json!({"house": r.house, "value": r4(r.value)}))
                .collect();
            out.insert("bhava_drishti_bala".into(), Value::Array(rows));
        }
        Err(e) => {
            out.insert("bhava_drishti_bala_error".into(), json!(e));
        }
    }
    match jyotish_strengths::planet_aspect_relationship_table(eph, jd) {
        Ok(mat) => {
            let mut table = Map::new();
            for (i, row) in mat.iter().enumerate() {
                let mut cols = Map::new();
                for (j, v) in row.iter().enumerate() {
                    cols.insert(PLANET_NAMES[j].to_string(), json!(r4(*v)));
                }
                table.insert(PLANET_NAMES[i].to_string(), Value::Object(cols));
            }
            out.insert("aspect_relationship".into(), Value::Object(table));
        }
        Err(e) => {
            out.insert("aspect_relationship_error".into(), json!(e));
        }
    }
    Ok(Value::Object(out))
}

/// Render one `jyotish-eclipse` event as the hosted `next_eclipse`
/// block. Hosted keys: `found`, `kind`, `eclipse_type`,
/// `start_local`, `maximum_local`, `end_local`, `search_from_local`,
/// `direction`. Documented divergences from hosted:
/// * lunar `maximum_local` is the **true** maximum here; hosted's is
///   null because its engine emits a bogus max tuple that the service
///   filters out (service.py:956-975) — the crate exposes the real
///   peak (see its module table);
/// * `magnitude` starts as the crate's `event.magnitude` (currently
///   `None`) and is filled by [`apply_eclipse_magnitude`] from the
///   ephem attr APIs when computable. Hosted returns no magnitude, so
///   the populated values are an additive extension;
/// * lunar `partial_start_local`/`partial_end_local` are added
///   (hosted exposes no partial-phase fields).
#[cfg(feature = "swiss")]
fn eclipse_event_value(
    event: &jyotish_eclipse::EclipseEvent,
    tz_hours: f64,
    search_from: Option<&str>,
    direction: &str,
) -> Value {
    let local = |jd_ut: f64| iso_local_datetime(jd_ut, tz_hours);
    let mut out = json!({
        "found": true,
        "kind": event.kind.as_str(),
        "eclipse_type": event.eclipse_type,
        "start_local": event.start_jd_ut.map(local),
        "maximum_local": local(event.jd_ut_peak),
        "end_local": event.end_jd_ut.map(local),
        // Hosted exposes only the start/max/end slots; this array is
        // the same three contacts in ISO form (documented extension).
        "raw_valid_times_local": [
            event.start_jd_ut.map(local),
            Some(local(event.jd_ut_peak)),
            event.end_jd_ut.map(local),
        ],
        "magnitude": event.magnitude,
        "direction": direction,
    });
    let obj = out.as_object_mut().expect("eclipse object");
    if let Some(partial_start) = event.partial_start_jd_ut {
        obj.insert("partial_start_local".into(), json!(local(partial_start)));
    }
    if let Some(partial_end) = event.partial_end_jd_ut {
        obj.insert("partial_end_local".into(), json!(local(partial_end)));
    }
    if let Some(from) = search_from {
        obj.insert("search_from_local".into(), json!(from));
    }
    out
}

/// Fill the eclipse block's magnitude fields from the ephem attr APIs
/// (additive extension; the hosted service discards `attr`):
///
/// * solar with a place: re-run `swe_sol_eclipse_when_loc` from just
///   before the event and use `attr[0]` (IMCCE) as `magnitude`; the
///   NASA-style `attr[8]` is preserved as `magnitude_nasa`. The local
///   attr search is forward-only, so the seed is the event's first
///   contact minus one day and the returned peak must match the event
///   peak (otherwise the fields stay null rather than reporting a
///   different eclipse's magnitude);
/// * lunar: `swe_lun_eclipse_how` at the event peak, `attr[0]`
///   (umbral magnitude) as `magnitude`, `attr[1]` as the additive
///   `magnitude_penumbral` field;
/// * global solar (no place): the C global search has no attr array,
///   so `magnitude` stays null (the only C-unavailable case).
#[cfg(feature = "swiss")]
fn apply_eclipse_magnitude(
    eph: &crate::config::SwissEphemeris,
    event: &jyotish_eclipse::EclipseEvent,
    place: Option<jyotish_eclipse::Place>,
    out: &mut Value,
) -> Result<(), ApiError> {
    let obj = out.as_object_mut().expect("eclipse object");
    match event.kind {
        jyotish_eclipse::EclipseKind::Solar => {
            let Some(place) = place else {
                return Ok(());
            };
            let seed = event.start_jd_ut.unwrap_or(event.jd_ut_peak) - 1.0;
            let found = eph
                .solar_eclipse_when_local_with_attr(
                    seed,
                    place.lat_deg,
                    place.lon_deg,
                    place.elevation_m,
                )
                .map_err(|e| internal_err("EclipseError", &e))?;
            if let Some((times, mag)) = found {
                let same_peak = times
                    .times_jd_ut
                    .get(1)
                    .is_some_and(|peak| (peak - event.jd_ut_peak).abs() <= 0.25);
                if same_peak {
                    obj.insert("magnitude".into(), json!(mag.imcce));
                    obj.insert("magnitude_nasa".into(), json!(mag.nasa));
                }
            }
        }
        jyotish_eclipse::EclipseKind::Lunar => {
            let mag = eph
                .lunar_eclipse_how(event.jd_ut_peak)
                .map_err(|e| internal_err("EclipseError", &e))?;
            obj.insert("magnitude".into(), json!(mag.umbral_magnitude));
            obj.insert("magnitude_penumbral".into(), json!(mag.penumbral_magnitude));
        }
    }
    Ok(())
}

/// `POST /api/v1/chart/eclipse` (`service.next_eclipse`).
///
/// Hosted model fields: `kind` ("solar"|"lunar"), `date` (DD/MM/YYYY),
/// `time` (HH:MM, default 12:00), `lat`, `lon`,
/// `timezone_offset_hours`, `place_name`, `backward`. Solar searches
/// are LOCAL to the place; lunar searches are GLOBAL (place only sets
/// the display timezone), mirroring the hosted engine. Magnitude is
/// filled as an additive extension (see [`apply_eclipse_magnitude`]).
#[cfg(feature = "swiss")]
pub fn eclipse_handler(
    eph: &crate::config::SwissEphemeris,
    req: &Value,
) -> Result<Value, ApiError> {
    let obj = req
        .as_object()
        .ok_or_else(|| ApiError::validation("request must be an object"))?;
    let kind_str = match obj.get("kind") {
        None | Some(Value::Null) => "solar".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(ApiError::validation("kind must be a string")),
    };
    let kind = match kind_str.to_ascii_lowercase().as_str() {
        "solar" => jyotish_eclipse::EclipseKind::Solar,
        "lunar" => jyotish_eclipse::EclipseKind::Lunar,
        _ => return Err(ApiError::validation("kind must be \"solar\" or \"lunar\"")),
    };
    let backward = match obj.get("backward") {
        None | Some(Value::Null) => false,
        Some(v) => v
            .as_bool()
            .ok_or_else(|| ApiError::validation("backward must be a boolean"))?,
    };
    let moment = parse_place_moment(req)?;
    let place = jyotish_eclipse::Place::new(moment.lat, moment.lon, moment.tz)
        .map_err(ApiError::validation)?;
    let event = jyotish_eclipse::next_eclipse_after(eph, moment.jd_ut, kind, Some(place), backward)
        .map_err(|e| internal_err("EclipseError", &e))?;
    match event {
        Some(event) => {
            let mut out = eclipse_event_value(
                &event,
                moment.tz,
                Some(&format!("{} {}", moment.date, moment.time)),
                if backward { "previous" } else { "next" },
            );
            apply_eclipse_magnitude(eph, &event, Some(place), &mut out)?;
            Ok(out)
        }
        None => Ok(json!({"found": false, "kind": kind.as_str()})),
    }
}

/// `GET /api/v1/chart/eclipses` (`service.eclipses_in_year`): all
/// solar and lunar eclipses whose hosted selection year equals `year`
/// at the place (solar peak local year; lunar `maximum_local or
/// start_local` rule preserving PyJHora's unshifted-peak/penumbral-
/// begin year classification), `{year, count, eclipses: [...]}` with
/// each entry in the `next_eclipse` block shape above and magnitudes
/// filled when computable.
#[cfg(feature = "swiss")]
pub fn eclipses_in_year_handler(
    eph: &crate::config::SwissEphemeris,
    year: i32,
    lat: f64,
    lon: f64,
    tz: f64,
) -> Result<Value, ApiError> {
    let place = jyotish_eclipse::Place::new(lat, lon, tz).map_err(ApiError::validation)?;
    let events = jyotish_eclipse::eclipses_in_year(eph, year, Some(place)).map_err(|e| {
        if e.contains("year must be in") {
            ApiError::validation(e)
        } else {
            internal_err("EclipseError", &e)
        }
    })?;
    let mut eclipses: Vec<Value> = Vec::with_capacity(events.len());
    for event in &events {
        let mut value = eclipse_event_value(event, tz, None, "next");
        apply_eclipse_magnitude(eph, event, Some(place), &mut value)?;
        eclipses.push(value);
    }
    Ok(json!({
        "year": year,
        "count": eclipses.len(),
        "eclipses": eclipses,
    }))
}

// `GET /search_city` is implemented in `crate::photon` (Photon proxy).

#[cfg(all(test, feature = "server"))]
mod tests {
    use super::*;
    use jyotish_ephem::Ephemeris;

    /// Fixed Delhi longitudes (task values, 2dp) for any instant.
    const DELHI: [f64; 9] = [
        256.89, 306.78, 226.14, 272.01, 71.45, 282.53, 261.92, 294.73, 114.73,
    ];

    struct StubEphemeris;
    impl Ephemeris for StubEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            DELHI
                .get(planet as usize)
                .copied()
                .ok_or_else(|| format!("unknown planet {planet}"))
        }
    }

    fn delhi_req() -> Value {
        json!({
            "birth_data": {
                "date": "01/01/1990", "time": "12:34", "city": "Delhi",
                "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
            },
            "profile": {
                "ayanamsa": "Lahiri", "node_type": "Mean",
                "house_system": "WholeSign", "dasha_year": "Sidereal365.256363004"
            }
        })
    }

    /// Sun moving at the mean rate from the Delhi longitude; Moon and
    /// the other planets fixed. Vimshottari period boundaries locate
    /// true-sidereal Sun crossings, so the dasha module needs a moving
    /// Sun (the fixed stub above cannot satisfy it).
    struct MovingSunStub;
    impl Ephemeris for MovingSunStub {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                0 => Ok(256.89 + 0.98564736 * (jd_ut - 2447892.7944444446)),
                p => StubEphemeris.planet_longitude(jd_ut, p),
            }
        }
    }

    #[test]
    fn chart_full_delhi_stub_known_values() {
        // Core-only modules: the fixed-Sun stub cannot drive the
        // Sun-crossing dasha search (covered separately below).
        let mut req = delhi_req();
        req["modules"] = json!(["core", "vargas", "ashtakavarga"]);
        let out = chart_full(&StubEphemeris, &req).expect("chart_full");
        // Lagna Pisces (ascendant helper is ephemeris-independent).
        assert_eq!(out["ascendant"]["sign"], "Pi");
        let lagna_degree = out["ascendant"]["degree"].as_f64().unwrap();
        assert!(
            (lagna_degree - 355.89).abs() < 0.05,
            "lagna {lagna_degree} vs oracle 355.888558 (stub-independent)"
        );
        let planets = out["planetary_table"].as_array().unwrap();
        assert_eq!(planets.len(), 9);
        let moon = &planets[1];
        assert_eq!(moon["name"], "Moon");
        assert_eq!(moon["sign"], "Aq");
        let moon_deg = moon["sign_degree"].as_f64().unwrap();
        assert!(
            (moon_deg - 6.782481).abs() < 0.01,
            "Moon sign_degree {moon_deg} vs 6.782481 (stub 306.78)"
        );
        assert_eq!(moon["nakshatra"], "Shatabhisha");
        // Divisional charts for the full ALL_VARGAS factor list.
        let vargas = out["divisional_charts"].as_object().unwrap();
        assert_eq!(vargas.len(), ALL_VARGAS.len());
        for f in ALL_VARGAS {
            assert!(vargas.contains_key(&format!("D{f}")), "missing D{f}");
        }
        assert_eq!(out["houses"].as_array().unwrap().len(), 12);
        assert!(out["jaimini"]["arudhas"].is_object());
        assert!(out["ashtakavarga"]["sav_total"].is_number());
        assert!(out["panchanga"]["tithi_index"].is_number());
        assert!(out["vimshottari_timeline"].is_null());
    }

    #[test]
    fn chart_full_dasha_with_moving_sun_stub() {
        let mut req = delhi_req();
        req["modules"] = json!(["core", "dasha"]);
        let out = chart_full(&MovingSunStub, &req).expect("chart_full with dasha");
        let timeline = out["vimshottari_timeline"].as_array().unwrap();
        assert!(!timeline.is_empty());
        // Default clamps the first MD/AD to the birth instant ("1990-01-01");
        // setting dasha_start="pre_birth" preserves the pre-birth start ("1989-").
        assert_eq!(timeline[0]["lord"], "Rahu");
        assert!(timeline[0]["start"]
            .as_str()
            .unwrap()
            .starts_with("1990-01-01"));
        let mut pre_req = req.clone();
        pre_req["profile"]["dasha_start"] = json!("pre_birth");
        let pre_out = chart_full(&MovingSunStub, &pre_req).expect("pre_birth dasha");
        let pre_tl = pre_out["vimshottari_timeline"].as_array().unwrap();
        assert_eq!(pre_tl[0]["lord"], "Rahu");
        assert!(pre_tl[0]["start"].as_str().unwrap().starts_with("1989-"));
    }

    /// Tests that change the process-global Swiss Ephemeris path must
    /// not run concurrently with tests that compute Sun-crossing dasha
    /// boundaries (the path changes the underlying ephemeris).
    static EPHE_GLOBAL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn chart_full_dasha_savana360_first_md_span() {
        let _guard = EPHE_GLOBAL_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        // Savana360 with pre_birth must reach the API dasha handler: the first
        // Vimshottari mahadasha is Rahu (18 years) and therefore
        // exactly 18 * 360 = 6480 days, independent of the true
        // sidereal year.
        let eph = jyotish_ephem::SwissEphemeris::new(AyanamsaMode::Lahiri);
        let mut req = delhi_req();
        req["modules"] = json!(["core", "dasha"]);
        req["profile"]["dasha_year"] = json!("Savana360");
        req["profile"]["dasha_start"] = json!("pre_birth");
        let out = chart_full(&eph, &req).expect("savana chart");
        let timeline = out["vimshottari_timeline"].as_array().unwrap();
        assert_eq!(timeline[0]["lord"], "Rahu");
        let start = iso_tuple_local(timeline[0]["start"].as_str().unwrap());
        let end = iso_tuple_local(timeline[0]["end"].as_str().unwrap());
        let span = tuple_to_jd_local(end) - tuple_to_jd_local(start);
        assert!(
            (span - 18.0 * 360.0).abs() < 1e-6,
            "Savana first MD span {span} != 6480 days"
        );

        // Default and explicit Sidereal365.256363004 produce the same
        // output (true-sidereal year).
        let mut default_req = delhi_req();
        default_req["profile"]
            .as_object_mut()
            .unwrap()
            .remove("dasha_year");
        let default_out = dasha_periods(&eph, &default_req).expect("default dasha");
        let mut explicit_req = default_req.clone();
        explicit_req["profile"]["dasha_year"] = json!("Sidereal365.256363004");
        let explicit_out = dasha_periods(&eph, &explicit_req).expect("explicit dasha");
        assert_eq!(default_out, explicit_out);
        let default_start = iso_tuple_local(default_out["periods"][0]["start"].as_str().unwrap());
        let default_end = iso_tuple_local(default_out["periods"][0]["end"].as_str().unwrap());
        let default_span = tuple_to_jd_local(default_end) - tuple_to_jd_local(default_start);
        assert!(
            (default_span - 18.0 * 360.0).abs() > 1.0,
            "default must stay on the true-sidereal path, span {default_span}"
        );
    }

    /// Parse the ISO local strings emitted by `tuple_iso` back into
    /// `(year, month, day, fractional_hour)`.
    fn iso_tuple_local(s: &str) -> (i64, i64, i64, f64) {
        let (date, time) = match s.split_once('T') {
            Some((d, t)) => (d, t),
            None => (s, "00:00:00"),
        };
        let mut dps = date.split('-');
        let y: i64 = dps.next().unwrap().parse().unwrap();
        let m: i64 = dps.next().unwrap().parse().unwrap();
        let d: i64 = dps.next().unwrap().parse().unwrap();
        let mut tps = time.split(':');
        let hh: f64 = tps.next().unwrap().parse().unwrap();
        let mm: f64 = tps.next().unwrap_or("0").parse().unwrap();
        let ss: f64 = tps.next().unwrap_or("0").parse().unwrap();
        (y, m, d, hh + mm / 60.0 + ss / 3600.0)
    }

    #[test]
    fn chart_full_validation_errors_are_422() {
        let mut req = delhi_req();
        req["birth_data"].as_object_mut().unwrap().remove("lat");
        let err = chart_full(&StubEphemeris, &req).unwrap_err();
        assert_eq!(
            err.status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
        // Bad calendar date.
        let mut req2 = delhi_req();
        req2["birth_data"]["date"] = json!("31/02/1990");
        assert_eq!(
            chart_full(&StubEphemeris, &req2).unwrap_err().status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
        // Missing birth_data entirely.
        assert!(matches!(
            chart_full(&StubEphemeris, &json!({})).unwrap_err(),
            ApiError::Validation(_)
        ));
    }

    #[test]
    fn profile_mode_mapping_and_validation() {
        let lahiri = parse_profile(Some(&json!({"ayanamsa": "Lahiri"}))).unwrap();
        assert_eq!(lahiri.ayanamsa_mode().unwrap(), AyanamsaMode::Lahiri);
        let kp = parse_profile(Some(&json!({"ayanamsa": "KP"}))).unwrap();
        assert_eq!(kp.ayanamsa_mode().unwrap(), AyanamsaMode::Kp);
        // Newly integrated modes (no longer 501).
        for (spelling, mode) in [
            ("Tropical", AyanamsaMode::Tropical),
            ("SuryaSiddhanta", AyanamsaMode::SuryaSiddhanta),
            ("SS-Citra", AyanamsaMode::SsCitra),
            ("SSCitra", AyanamsaMode::SsCitra),
            ("ss_citra", AyanamsaMode::SsCitra),
            // PyJHora maps TRUE_LAHIRI to SIDM_TRUE_CITRA.
            ("True-Lahiri", AyanamsaMode::TrueChitra),
            ("TrueLahiri", AyanamsaMode::TrueChitra),
        ] {
            let profile = parse_profile(Some(&json!({"ayanamsa": spelling}))).unwrap();
            assert_eq!(
                profile.ayanamsa_mode().unwrap(),
                mode,
                "ayanamsa spelling {spelling}"
            );
        }
        // dasha_year spellings (all modes exposed by jyotish-dashas).
        for (spelling, mode) in [
            ("Sidereal365.256363004", DashaYearMode::Sidereal),
            ("savana360", DashaYearMode::Savana360),
            ("Tropical365.2422", DashaYearMode::Tropical),
            ("MeanSidereal365.256364", DashaYearMode::MeanSidereal),
            ("Lunar354.36707", DashaYearMode::Lunar),
        ] {
            let profile = parse_profile(Some(&json!({"dasha_year": spelling}))).unwrap();
            assert_eq!(
                profile.dasha_year_mode().unwrap(),
                mode,
                "dasha_year spelling {spelling}"
            );
        }
        let default_dasha = parse_profile(None).unwrap();
        assert_eq!(
            default_dasha.dasha_year_mode().unwrap(),
            DashaYearMode::Sidereal
        );
        // True nodes are wired (jyotish-ephem NodeMode), not a 501.
        let true_nodes = parse_profile(Some(&json!({"node_type": "True"}))).unwrap();
        assert_eq!(
            true_nodes.node_mode().unwrap(),
            jyotish_ephem::NodeMode::True
        );
        assert_eq!(true_nodes.ayanamsa_mode().unwrap(), AyanamsaMode::Lahiri);
        let mean_nodes = parse_profile(Some(&json!({"node_type": "Mean"}))).unwrap();
        assert_eq!(
            mean_nodes.node_mode().unwrap(),
            jyotish_ephem::NodeMode::Mean
        );
        let bogus_node = parse_profile(Some(&json!({"node_type": "Bogus"}))).unwrap();
        assert_eq!(
            bogus_node.node_mode().unwrap_err().status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
        let bogus = parse_profile(Some(&json!({"ayanamsa": "Bogus"}))).unwrap();
        assert_eq!(
            bogus.ayanamsa_mode().unwrap_err().status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
        let bogus_year = parse_profile(Some(&json!({"dasha_year": "Bogus"}))).unwrap();
        assert_eq!(
            bogus_year.dasha_year_mode().unwrap_err().status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[test]
    fn all_hosted_endpoints_are_implemented() {
        // No endpoint-level stubs remain; search_city is a Photon proxy.
        assert!(crate::photon::search_with_base("http://127.0.0.1:9/", "D", 5).is_ok());
    }

    #[test]
    fn chart_full_ascendant_is_ayanamsa_aware() {
        // Concrete Swiss backend: houses('P') under the instance
        // ayanamsa. Houses need no .se1 files (sidereal time only), so
        // this runs on the Moshier fallback too.
        let mut req = delhi_req();
        req["modules"] = json!(["core"]);
        let lahiri = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri);
        let out = chart_full(&lahiri, &req).expect("lahiri chart");
        let lahiri_asc = out["ascendant"]["degree"].as_f64().unwrap();
        assert!(
            (lahiri_asc - 355.888558).abs() < 0.002,
            "Lahiri asc {lahiri_asc} vs oracle 355.888558"
        );
        req["profile"]["ayanamsa"] = json!("Raman");
        let raman = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Raman);
        let out = chart_full(&raman, &req).expect("raman chart");
        let raman_asc = out["ascendant"]["degree"].as_f64().unwrap();
        // pyswisseph houses_ex Raman oracle: 357.334638 (read-only
        // check); tolerance covers flag-level differences.
        assert!(
            (raman_asc - 357.334638).abs() < 0.01,
            "Raman asc {raman_asc} vs oracle 357.334638"
        );
        // The frame shift matches the ayanamsa difference (Lahiri minus
        // Raman ~1.446 deg), so lagna moved consistently with planets.
        assert!((raman_asc - lahiri_asc - 1.446).abs() < 0.01);
    }

    #[test]
    fn chart_full_new_ayanamsa_modes_oracle() {
        // Concrete Swiss backend on the Moshier fallback (no .se1
        // needed for finite positions). Oracle values (pyswisseph
        // 2.10.03, Delhi 1990-01-01 12:34, lat 28.6139 lon 77.209):
        // Tropical Sun 280.604700, lagna 19.609043;
        // SuryaSiddhanta Sun 259.851816; SsCitra Sun 257.741112.
        let mut req = delhi_req();
        req["modules"] = json!(["core"]);
        let angular = |a: f64, b: f64| ((a - b + 540.0).rem_euclid(360.0)) - 180.0;
        let sun_of = |out: &Value| out["planetary_table"][0]["full_degree"].as_f64().unwrap();

        let lahiri = jyotish_ephem::SwissEphemeris::new(AyanamsaMode::Lahiri);
        let lahiri_out = chart_full(&lahiri, &req).expect("lahiri chart");

        req["profile"]["ayanamsa"] = json!("Tropical");
        let tropical = jyotish_ephem::SwissEphemeris::new(AyanamsaMode::Tropical);
        let tropical_out = chart_full(&tropical, &req).expect("tropical chart");
        let tropical_sun = sun_of(&tropical_out);
        assert!(
            (tropical_sun - 280.604700073).abs() < 0.01,
            "Tropical Sun {tropical_sun} vs oracle 280.6047"
        );
        let tropical_asc = tropical_out["ascendant"]["degree"].as_f64().unwrap();
        assert!(
            (tropical_asc - 19.609043151).abs() < 0.01,
            "Tropical lagna {tropical_asc} vs oracle 19.609043"
        );
        // Every planet shifted from the Lahiri frame by the same
        // ayanamsa amount within the TRUEPOS flag difference between
        // the sidereal and tropical PyJHora branches (~20 arcsec,
        // body-dependent for the Moon); the lagna shift agrees within
        // house rounding.
        let frame_shift = angular(tropical_sun, sun_of(&lahiri_out));
        for p in 0..9 {
            let trop = tropical_out["planetary_table"][p]["full_degree"]
                .as_f64()
                .unwrap();
            let sid = lahiri_out["planetary_table"][p]["full_degree"]
                .as_f64()
                .unwrap();
            assert!(
                (angular(trop, sid) - frame_shift).abs() < 0.02,
                "planet {p} frame shift {} vs Sun {frame_shift}",
                angular(trop, sid)
            );
        }
        let lahiri_asc = lahiri_out["ascendant"]["degree"].as_f64().unwrap();
        assert!(
            (angular(tropical_asc, lahiri_asc) - frame_shift).abs() < 0.01,
            "lagna frame shift {} vs planets {frame_shift}",
            angular(tropical_asc, lahiri_asc)
        );

        // SuryaSiddhanta and SsCitra spot-check against the recorded
        // pyswisseph oracle values for the same Delhi birth.
        req["profile"]["ayanamsa"] = json!("SuryaSiddhanta");
        let surya = jyotish_ephem::SwissEphemeris::new(AyanamsaMode::SuryaSiddhanta);
        let surya_out = chart_full(&surya, &req).expect("surya siddhanta chart");
        let surya_sun = sun_of(&surya_out);
        assert!(
            (surya_sun - 259.851816).abs() < 0.01,
            "SuryaSiddhanta Sun {surya_sun} vs oracle 259.851816"
        );
        assert_eq!(surya_out["planetary_table"][0]["sign"], "Sg");

        req["profile"]["ayanamsa"] = json!("SS-Citra");
        let ss_citra = jyotish_ephem::SwissEphemeris::new(AyanamsaMode::SsCitra);
        let citra_out = chart_full(&ss_citra, &req).expect("ss citra chart");
        let citra_sun = sun_of(&citra_out);
        assert!(
            (citra_sun - 257.741112).abs() < 0.01,
            "SsCitra Sun {citra_sun} vs oracle 257.741112"
        );
        assert_eq!(citra_out["planetary_table"][0]["sign"], "Sg");
    }

    #[test]
    fn tajaka_delhi_birth_year_structure() {
        // Target = birth year -> years = 1 -> pravesh is the birth
        // instant; the moving-Sun stub satisfies the solcross search.
        let mut req = delhi_req();
        req["target_year"] = json!(1990);
        let out = tajaka_handler(&MovingSunStub, &req).expect("tajaka");
        assert_eq!(out["target_year"], 1990);
        assert_eq!(out["annual_lagna"]["sign"], "Pi");
        assert_eq!(out["planets"].as_array().unwrap().len(), 9);
        let pravesh = out["varsha_pravesh_local"].as_array().unwrap();
        assert_eq!(pravesh[0], json!([1990, 1, 1]));
        assert!(pravesh[1].as_str().is_some_and(|s| s.starts_with("12:34")));
        // Direct sahams decision: 36 values, hosted per-saham shape.
        let sahams = out["sahams"].as_object().unwrap();
        assert_eq!(sahams.len(), 36, "direct saham.py set");
        let roga = &sahams["roga"];
        assert!(roga["longitude_deg"]
            .as_f64()
            .is_some_and(|v| v.is_finite()));
        assert!(roga["sign"].as_str().is_some());
        assert!(roga["sign_degree"].as_f64().is_some_and(|v| v.is_finite()));
        // Muntha present; exactly one of lord raw/error present.
        assert!(out["muntha"]["sign"].is_string());
        assert!(
            out.get("lord_of_the_year_raw").is_some() ^ out.get("lord_of_the_year_error").is_some()
        );
        // Yogas service-view is an object (possibly with groups).
        assert!(out["yogas_detected"].is_object());
    }

    #[test]
    fn tajaka_mumbai_2026_keyerror_class() {
        // Parity record: Mumbai-2000 target 2026 -> lord_of_the_year
        // error "KeyError: 8" (PVB dict keys 0..=6). Requires the real
        // ephemeris (birthplace chart at the pravesh/lord epochs).
        let ephe_dir = std::env::var("JHORA_EPHE_DIR")
            .ok()
            .filter(|p| !p.trim().is_empty())
            .or_else(|| {
                let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ephe");
                repo.is_dir().then(|| repo.to_string_lossy().into_owned())
            })
            .or_else(|| {
                std::path::Path::new(crate::config::DEFAULT_EPHE_DIR)
                    .is_dir()
                    .then(|| crate::config::DEFAULT_EPHE_DIR.to_string())
            });
        let Some(ephe_dir) = ephe_dir else {
            eprintln!("skipping Mumbai-2026 KeyError test: no .se1 dir");
            return;
        };
        let _guard = EPHE_GLOBAL_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            &ephe_dir,
        );
        // parity/tajaka_api_vectors.json "Mumbai-2000" sample:
        // 29/02/2000 23:59, target 2026 -> annual lagna Cn 10.342128,
        // lord KeyError: 8.
        let req = json!({
            "birth_data": {
                "date": "29/02/2000", "time": "23:59", "city": "Mumbai",
                "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5
            },
            "target_year": 2026
        });
        let out = tajaka_handler(&eph, &req).expect("tajaka mumbai");
        assert_eq!(out["annual_lagna"]["sign"], "Cn");
        assert_eq!(out["lord_of_the_year_error"], "KeyError: 8");
        assert!(out.get("lord_of_the_year_raw").is_none());
    }

    #[test]
    fn chart_full_jaimini_extended_special_lagnas() {
        let mut req = delhi_req();
        req["modules"] = json!(["core"]);
        let out = chart_full(&LinearDelhiStub, &req).expect("chart_full");
        let special = out["jaimini"]["special_lagnas"].as_object().unwrap();
        for key in [
            "HL", "GL", "SL", "IL", "BL", "VL", "PP", "BBL", "AL", "UL", "VaL",
        ] {
            let entry = special.get(key).unwrap_or_else(|| {
                panic!(
                    "missing special lagna {key}; keys={:?}",
                    special.keys().collect::<Vec<_>>()
                )
            });
            assert!(entry["sign"].as_str().is_some(), "{key}.sign");
        }
        for key in ["HL", "GL", "SL", "IL", "BL", "VL", "PP", "BBL"] {
            assert!(
                special[key]["sign_degree"]
                    .as_f64()
                    .is_some_and(|v| v.is_finite()),
                "{key}.sign_degree"
            );
            assert!(
                special[key]["longitude_deg"]
                    .as_f64()
                    .is_some_and(|v| v.is_finite()),
                "{key}.longitude_deg"
            );
        }
        // Varnada V1..V12 remain wired; Karakamsa stays unemitted
        // (hosted-bug mirror).
        let varnada = out["jaimini"]["varnada_lagnas"].as_object().unwrap();
        for i in 1..=12 {
            assert!(varnada.contains_key(&format!("V{i}")), "missing V{i}");
        }
        assert!(special.get("Karakamsa").is_none());
        assert_eq!(out["jaimini"]["chara_karakas"], json!([]));
    }

    #[test]
    fn annual_dasha_years_1001_is_422() {
        let mut req = delhi_req();
        req["system"] = json!("Mudda");
        req["years_completed"] = json!(1001);
        let err = annual_dasha(&MovingSunStub, &req).unwrap_err();
        assert_eq!(
            err.status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            "detail: {}",
            err.detail()
        );
        assert!(err.detail().contains("years_completed"));
    }

    #[test]
    fn eclipse_times_are_iso_and_have_raw_valid_times() {
        let eph = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri);
        let req = json!({
            "kind": "solar", "date": "01/01/1990", "time": "00:00",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let out = eclipse_handler(&eph, &req).expect("next eclipse");
        let max = out["maximum_local"].as_str().unwrap();
        assert!(max.contains('T') && max.len() >= 19, "ISO datetime: {max}");
        let raw = out["raw_valid_times_local"].as_array().unwrap();
        assert_eq!(raw.len(), 3);
        assert!(raw[1].as_str().unwrap().contains('T'));
    }

    #[test]
    fn chart_full_karakamsa_extension_present() {
        let mut req = delhi_req();
        req["modules"] = json!(["core"]);
        let out = chart_full(&LinearDelhiStub, &req).expect("chart_full");
        let k = &out["jaimini"]["karakamsa"];
        assert!(k["sign"].as_str().is_some(), "karakamsa: {k}");
        assert!(k["sign_index"].is_number());
        assert!(out["jaimini"]["karakamsa_note"].is_string());
    }

    #[test]
    fn sphutas_report_source_field() {
        let req = delhi_req();
        let out = sphutas_block(&LinearDelhiStub, &req).expect("sphutas");
        assert!(out["gulika_source"].is_string());
        let values = out["sphutas"].as_object().unwrap();
        for (_, v) in values {
            assert!(v["source"].is_string(), "missing source: {v}");
        }
    }

    #[test]
    fn level_overflow_is_422_not_truncated() {
        let mut req = delhi_req();
        req["system"] = json!("Vimshottari");
        req["level"] = json!(u64::from(u32::MAX) + 5);
        let err = dasha_periods(&StubEphemeris, &req).unwrap_err();
        assert_eq!(
            err.status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
        assert!(err.detail().contains("between 1 and 3"));
    }

    #[test]
    fn eclipse_next_solar_delhi_structure() {
        let eph = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri);
        let req = json!({
            "kind": "solar", "date": "01/01/1990", "time": "00:00",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let out = eclipse_handler(&eph, &req).expect("next eclipse");
        assert_eq!(out["found"], true);
        assert_eq!(out["kind"], "solar");
        assert!(out["eclipse_type"].as_str().is_some());
        assert!(out["maximum_local"].as_str().is_some());
        assert!(out["start_local"].as_str().is_some());
        assert!(out["end_local"].as_str().is_some());
        assert!(out["magnitude"].as_f64().is_some());
        assert!(out["magnitude_nasa"].as_f64().is_some());
        assert_eq!(out["direction"], "next");
        // Bad kind -> 422.
        let bad = json!({
            "kind": "bogus", "date": "01/01/1990",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        assert_eq!(
            eclipse_handler(&eph, &bad).unwrap_err().status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[test]
    fn eclipse_magnitudes_solar_local_lunar_and_global_null() {
        let eph = jyotish_ephem::SwissEphemeris::new(AyanamsaMode::Lahiri);

        // Local solar: Reykjavik total eclipse 2026-08-12. IMCCE
        // magnitude ~1.00231 (Moshier run; .se1 oracle 1.002313649).
        let solar = json!({
            "kind": "solar", "date": "12/08/2026", "time": "12:00",
            "lat": 64.15, "lon": -21.94, "timezone_offset_hours": 0.0
        });
        let out = eclipse_handler(&eph, &solar).expect("reykjavik solar");
        assert_eq!(out["found"], true);
        let mag = out["magnitude"].as_f64().expect("solar magnitude");
        assert!(
            (mag - 1.002313649).abs() < 1e-3,
            "Reykjavik solar magnitude {mag} vs 1.002313649"
        );
        let nasa = out["magnitude_nasa"].as_f64().expect("nasa magnitude");
        assert!((nasa - 1.039149149).abs() < 1e-3, "nasa {nasa}");

        // Lunar: 2026-03-03 total, umbral magnitude ~1.15065 and
        // penumbral ~2.18389 (global geometry; the place only sets
        // the display timezone).
        let lunar = json!({
            "kind": "lunar", "date": "03/03/2026", "time": "12:00",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let out = eclipse_handler(&eph, &lunar).expect("lunar 2026");
        assert_eq!(out["kind"], "lunar");
        let umbral = out["magnitude"].as_f64().expect("lunar magnitude");
        assert!(
            (umbral - 1.150653272).abs() < 1e-3,
            "umbral {umbral} vs 1.150653272"
        );
        let penumbral = out["magnitude_penumbral"]
            .as_f64()
            .expect("penumbral magnitude");
        assert!(
            (penumbral - 2.183893918).abs() < 1e-3,
            "penumbral {penumbral} vs 2.183893918"
        );

        // GET /eclipses 2026 Delhi: two lunar events, each with a
        // magnitude; no local solar events in 2026.
        let list =
            eclipses_in_year_handler(&eph, 2026, 28.6139, 77.209, 5.5).expect("delhi 2026 list");
        let events = list["eclipses"].as_array().unwrap();
        assert!(!events.is_empty());
        let lunar_events: Vec<&Value> = events.iter().filter(|e| e["kind"] == "lunar").collect();
        assert_eq!(lunar_events.len(), 2);
        for e in &lunar_events {
            assert!(
                e["magnitude"].as_f64().is_some(),
                "lunar magnitude missing: {e}"
            );
            assert!(e["magnitude_penumbral"].as_f64().is_some());
        }

        // Global solar has no C attr array: magnitude stays null.
        let event = jyotish_eclipse::next_eclipse_after(
            &eph,
            2461041.5,
            jyotish_eclipse::EclipseKind::Solar,
            None,
            false,
        )
        .expect("global solar search")
        .expect("global solar event");
        let mut value = eclipse_event_value(&event, 0.0, None, "next");
        apply_eclipse_magnitude(&eph, &event, None, &mut value).expect("global enrich");
        assert!(value["magnitude"].is_null());
        assert!(value.get("magnitude_nasa").is_none());
    }

    /// Real-ephemeris magnitude oracle check (ignored by default).
    /// Run with `JHORA_EPHE_DIR` pointing at the Swiss `.se1` files:
    /// `JHORA_EPHE_DIR=... cargo test -p jyotish-api -- --ignored
    /// eclipse_magnitude_real_ephemeris`.
    #[test]
    #[ignore]
    fn eclipse_magnitude_real_ephemeris() {
        let Ok(dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("JHORA_EPHE_DIR unset; skipping");
            return;
        };
        let _guard = EPHE_GLOBAL_LOCK
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, dir);
        let solar = json!({
            "kind": "solar", "date": "12/08/2026", "time": "12:00",
            "lat": 64.15, "lon": -21.94, "timezone_offset_hours": 0.0
        });
        let out = eclipse_handler(&eph, &solar).expect("reykjavik solar");
        assert!((out["magnitude"].as_f64().unwrap() - 1.002313649).abs() < 1e-6);
        assert!((out["magnitude_nasa"].as_f64().unwrap() - 1.039149149).abs() < 1e-6);

        let lunar = json!({
            "kind": "lunar", "date": "03/03/2026", "time": "12:00",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let out = eclipse_handler(&eph, &lunar).expect("lunar 2026");
        assert!((out["magnitude"].as_f64().unwrap() - 1.150653272).abs() < 1e-6);
        assert!((out["magnitude_penumbral"].as_f64().unwrap() - 2.183893918).abs() < 1e-6);
    }

    /// Linear-motion stub (all planets move at the strengths crate's
    /// parity speeds from the Delhi base longitudes): drives the
    /// speed/sunrise-dependent strength limbs meaningfully.
    struct LinearDelhiStub;
    impl Ephemeris for LinearDelhiStub {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            const LONS: [f64; 9] = [
                256.889783, 306.782481, 226.144113, 272.007354, 71.452499, 282.526930, 261.919973,
                294.725163, 114.725163,
            ];
            const SPEEDS: [f64; 9] = [
                0.9856, 13.176358, 0.524, 1.047, 0.0831, 1.176, 0.0334, -0.0529, 0.0529,
            ];
            match LONS.get(planet as usize) {
                Some(&lon) => Ok(lon + SPEEDS[planet as usize] * (jd_ut - 2447892.794444)),
                None => Err(format!("unknown planet {planet}")),
            }
        }
    }

    #[test]
    fn strength_delhi_structure_and_sun_rupas() {
        let out = strength_handler(&LinearDelhiStub, &delhi_req()).expect("strength");
        // Hosted top-level limb keys (incl. the three vimshopaka sets;
        // hosted emits no shodhasavarga key).
        for key in [
            "shadbala",
            "bhava_bala",
            "vimshopaka_shadvarga",
            "vimshopaka_saptavarga",
            "vimshopaka_dasavarga",
            "panchavargeeya_bala",
            "dwadasavargeeya_bala",
            "harsha_bala",
            "bhava_drishti_bala",
            "aspect_relationship",
        ] {
            assert!(
                out.get(key).is_some(),
                "missing {key}; keys={}",
                out.as_object()
                    .unwrap()
                    .keys()
                    .map(|k| k.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
        let sun = &out["shadbala"]["Sun"];
        for field in [
            "sthana_bala",
            "kaala_bala",
            "dig_bala",
            "cheshta_bala",
            "naisargika_bala",
            "drik_bala",
            "total_shashtiamsa",
            "total_rupas",
            "strength_ratio_raw",
        ] {
            let v = sun[field]
                .as_f64()
                .unwrap_or_else(|| panic!("Sun.{field} not a number: {sun}"));
            assert!(v.is_finite(), "Sun.{field} not finite");
        }
        // Oracle Sun total is 492 shashtiamsa = 8.20 rupas (service
        // strength parity vector); the linear stub approximates the
        // speed-dependent limbs, so allow a generous band.
        let rupas = sun["total_rupas"].as_f64().unwrap();
        assert!(
            (rupas - 8.20).abs() < 0.5,
            "Sun total_rupas {rupas} vs oracle ~8.20 (linear stub)"
        );
        assert_eq!(out["bhava_bala"].as_array().unwrap().len(), 12);
        assert_eq!(out["aspect_relationship"].as_object().unwrap().len(), 9);
        // Vimshopaka sets: 9 planets each, hosted entry shape
        // {amsa_name, group, score}; Sun scores vs the strengths
        // crate's Delhi oracle values (shad 13.85, sapta 13.45,
        // dasa 13.35) — linear stub reproduces the Delhi longitudes
        // at jd_ut, so expect agreement to <=0.05.
        for (key, sun_expected) in [
            ("vimshopaka_shadvarga", 13.85),
            ("vimshopaka_saptavarga", 13.45),
            ("vimshopaka_dasavarga", 13.35),
        ] {
            let block = out[key]
                .as_object()
                .unwrap_or_else(|| panic!("{key} not an object"));
            assert_eq!(block.len(), 9, "{key} planet count");
            for planet in PLANET_NAMES {
                let row = &block[planet];
                assert!(
                    row["amsa_name"].as_str().is_some_and(|s| !s.is_empty()),
                    "{key}.{planet}.amsa_name: {row}"
                );
                assert!(row["group"].is_string(), "{key}.{planet}.group: {row}");
                let score = row["score"]
                    .as_f64()
                    .unwrap_or_else(|| panic!("{key}.{planet}.score not a number: {row}"));
                assert!(score.is_finite(), "{key}.{planet}.score not finite");
            }
            let sun_score = block["Sun"]["score"].as_f64().unwrap();
            assert!(
                (sun_score - sun_expected).abs() < 0.05,
                "{key}.Sun score {sun_score} vs oracle {sun_expected}"
            );
        }
        // Extension: the fourth (shodhasa) set is present under the
        // extension note; the hosted three remain the parity keys.
        let shodhasa = out["vimshopaka_shodhasavarga"].as_object().unwrap();
        assert_eq!(shodhasa.len(), 9);
        assert!(out["vimshopaka_shodhasavarga_note"].is_string());
        for planet in PLANET_NAMES {
            assert!(
                shodhasa[planet]["score"]
                    .as_f64()
                    .is_some_and(|v| v.is_finite()),
                "shodhasa {planet}"
            );
        }
    }

    #[test]
    fn rasi_dasha_narayana_delhi_stub() {
        // Fixed-stub longitudes + computed lagna (Pi ~355.89): Narayana
        // rows are lagna/Moon-seeded; record the stub-consistent first
        // mahadasha lord observed from this stub (see smoke run with the
        // real ephemeris for the oracle comparison).
        let mut req = delhi_req();
        req["system"] = json!("Narayana");
        req["level"] = json!(1);
        let out = dasha_periods(&StubEphemeris, &req).expect("narayana dasha");
        assert_eq!(out["system"], "narayana");
        let periods = out["periods"].as_array().unwrap();
        assert!(!periods.is_empty());
        // Stub-consistent expectation recorded from the fixed Delhi stub.
        assert_eq!(periods[0]["lord"], FIRST_NARAYANA_LORD_STUB);
    }

    #[test]
    fn annual_mudda_delhi_structure() {
        let mut req = delhi_req();
        req["system"] = json!("Mudda");
        req["years_completed"] = json!(1);
        let out = annual_dasha(&MovingSunStub, &req).expect("annual mudda");
        assert_eq!(out["system"], "Mudda");
        assert_eq!(out["years_completed"], 1);
        let periods = out["periods"].as_array().unwrap();
        assert!(!periods.is_empty());
        assert!(periods[0]["lord"].is_string());
        assert!(periods[0]["start"].is_string());
    }

    #[test]
    fn panchanga_rise_set_mode_validation_and_echo() {
        let mut req = json!({
            "date": "01/01/1990", "time": "12:34",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        req["rise_set_mode"] = json!("bogus");
        assert!(parse_rise_set_mode(&req).is_err());
        req["rise_set_mode"] = json!("apparent");
        assert_eq!(
            parse_rise_set_mode(&req).unwrap(),
            jyotish_panchanga::RiseSetMode::Apparent
        );
        let apparent = panchanga_at(&LinearDelhiStub, &req).expect("apparent panchanga");
        assert_eq!(apparent["rise_set_mode"], "apparent");
        req.as_object_mut().unwrap().remove("rise_set_mode");
        let default = panchanga_at(&LinearDelhiStub, &req).expect("default panchanga");
        req["rise_set_mode"] = json!("hindu");
        let hindu = panchanga_at(&LinearDelhiStub, &req).expect("hindu panchanga");
        assert_eq!(
            default["sunrise"], hindu["sunrise"],
            "service default must be hindu (PyJHora/JHora parity)"
        );
        // The apparent (upper-limb + refraction) sunrise is earlier and
        // sunset later than the Hindu (disc-centre, no-refraction) pair.
        let ar = apparent["sunrise"].as_str().unwrap();
        let hr = hindu["sunrise"].as_str().unwrap();
        let aset = apparent["sunset"].as_str().unwrap();
        let hset = hindu["sunset"].as_str().unwrap();
        assert!(ar < hr, "apparent sunrise {ar} should precede hindu {hr}");
        assert!(
            aset > hset,
            "apparent sunset {aset} should follow hindu {hset}"
        );
    }

    #[test]
    fn chart_complete_delhi_stub_has_new_blocks() {
        let out = chart_complete(&LinearDelhiStub, &delhi_req()).expect("complete chart");
        for key in [
            "schema",
            "panchanga",
            "strength",
            "doshas",
            "yogas",
            "sphutas",
            "bhava_chalit",
            "chara_dasha",
            "moon",
        ] {
            assert!(out.get(key).is_some(), "missing {key}");
        }
        assert_eq!(out["schema"], "vedic-jyotish/chart-complete/1");
        assert_eq!(out["moon"]["name"], "Moon");
    }

    #[test]
    fn muhurtha_evaluate_delhi_stub() {
        let req = json!({
            "date": "01/01/1990", "time": "12:34",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5,
            "activity": "travel", "direction": "East",
            "birth_moon_nakshatra": "Ashwini",
            "birth_moon_sign": "Aries"
        });
        let out = muhurtha_evaluate(&LinearDelhiStub, &req).expect("muhurtha");
        assert_eq!(out["activity"], "travel");
        assert!(out["score"].as_u64().is_some());
        assert!(out["quality"].as_str().is_some());
        assert!(out["tarabala"].is_object());
        assert!(out["chandrabala"].is_object());
        assert!(out["recommendation"].as_str().is_some());
        assert_eq!(out["disha_shoola"]["forbidden_direction"], "East");
    }

    #[test]
    fn calendar_month_delhi_stub() {
        let req = json!({
            "year": 2026,
            "month": 12,
            "lat": 28.6139,
            "lon": 77.209,
            "timezone": 5.5,
            "tradition": "gujarat",
            "view_mode": "gregorian"
        });
        let out = calendar_month(&LinearDelhiStub, &req).expect("calendar gregorian");
        let days = out["days"].as_array().expect("days array");
        assert_eq!(days.len(), 31);
        assert!(out["available_masas"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(days[0]["tithi_name"].as_str().is_some());
        assert!(days[0]["sunrise"].as_str().is_some());
        assert!(days[0]["vrats"].is_array());
    }

    #[test]
    fn panchanga_gauri_and_north_choghadiya_delhi_stub() {
        let req = json!({
            "date": "01/01/1990", "time": "12:34",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        // Linear-motion stub: the extended panchanga's sign-entry limbs
        // need moving Sun/Moon (a fixed Sun never crosses a sign).
        let out = panchanga_at(&LinearDelhiStub, &req).expect("panchanga");
        assert!(
            out.get("omitted_limbs").is_none(),
            "omitted_limbs should be gone"
        );
        // Gauri: 8 day + 8 night segments, hosted entry shape.
        let gauri = &out["gauri_choghadiya"];
        assert_eq!(gauri["day"].as_array().unwrap().len(), 8);
        assert_eq!(gauri["night"].as_array().unwrap().len(), 8);
        let first = &gauri["day"][0];
        assert!(first["type_index"].is_number());
        assert!(first["name"].as_str().is_some_and(|s| !s.is_empty()));
        assert!(first["quality"].as_str().is_some());
        assert!(first["start"].is_string() && first["end"].is_string());
        // North: 8+8 standard Gauri-table segments; Monday day starts
        // Amrit, and current 12:34 is segment index 4 = Udveg.
        let north = &out["choghadiya"];
        assert_eq!(north["day"].as_array().unwrap().len(), 8);
        assert_eq!(north["night"].as_array().unwrap().len(), 8);
        assert_eq!(north["day"][0]["name"], "Amrit");
        assert_eq!(north["current"]["period"], "day");
        assert_eq!(north["current"]["name"], "Udveg");
        assert!(north["current"]["start"].is_string());
    }

    #[test]
    fn event_time_keeps_hosted_next_day_suffix() {
        let tz = 5.5;
        let moment_jd_ut =
            jyotish_core::tuple_to_jd_local((2024, 1, 1, 12.0)) - tz / 24.0;
        let day_start = jyotish_panchanga::exact_rise_set_seed_jd_ut(moment_jd_ut, tz);
        // Local midnight UT JD for 2024-01-01 at +05:30.
        assert_eq!(
            fmt_event_time_opt(day_start + 6.5 / 24.0, tz, day_start),
            json!("06:30:00")
        );
        assert_eq!(
            fmt_event_time_opt(day_start + (24.0 + 1.25) / 24.0, tz, day_start),
            json!("01:15:00 (+1)")
        );
        assert_eq!(
            fmt_event_time_opt(f64::NAN, tz, day_start),
            Value::Null
        );
    }

    #[test]
    fn tuple_iso_carries_midnight_to_next_day() {
        // A rounded 24:00 is not valid ISO-8601; carry into the next day.
        assert_eq!(tuple_iso((2083, 11, 21, 24.0)), "2083-11-22T00:00:00");
        assert_eq!(tuple_iso((1990, 1, 1, 12.566667)), "1990-01-01T12:34:00");
        // Exact-zero fractional hour keeps the historical date-only form.
        assert_eq!(tuple_iso((1990, 1, 1, 0.0)), "1990-01-01");
    }

    #[test]
    fn chart_full_upagrahas_present_daytime_stub() {
        let mut req = delhi_req();
        req["modules"] = json!(["core"]);
        let out = chart_full(&StubEphemeris, &req).expect("chart_full");
        let up = out["upagrahas"].as_object().expect("upagrahas object");
        // Daytime Delhi: internal route yields Gulika (Approx tier) in
        // Aries; Maandi may also be present.
        let gulika = up
            .get("Gulika")
            .unwrap_or_else(|| panic!("Gulika missing; keys={:?}", up.keys().collect::<Vec<_>>()));
        assert_eq!(gulika["sign"], "Ar");
        for field in [
            "sign_degree",
            "longitude_deg",
            "nakshatra",
            "nakshatra_pada",
            "house",
        ] {
            assert!(!gulika[field].is_null(), "Gulika.{field} missing");
        }
    }

    // Observed from the fixed Delhi stub (lagna Pi seeds Narayana):
    // first mahadasha lord sign code "Pi".
    const FIRST_NARAYANA_LORD_STUB: &str = "Pi";

    #[test]
    fn dasha_default_level_is_3_and_depth_over_3_is_422() {
        // BUG-16 / BUG-3: omitted level defaults to hosted depth 3.
        let mut req = delhi_req();
        req["system"] = json!("Vimshottari");
        req.as_object_mut().unwrap().remove("level");
        let out = dasha_periods(&MovingSunStub, &req).expect("default dasha");
        assert_eq!(out["depth"], 3);
        let periods = out["periods"].as_array().unwrap();
        let antar = periods[0]["antardashas"].as_array().unwrap();
        assert!(
            antar[0]["pratyantardashas"]
                .as_array()
                .is_some_and(|a| !a.is_empty()),
            "level 3 must include pratyantardashas"
        );

        // Pivoted responses only represent three levels: depth 4..6 is a
        // 422 instead of computing millions of discarded rows.
        for depth in [4u64, 6] {
            let mut req = delhi_req();
            req["system"] = json!("Chara");
            req["level"] = json!(1);
            req["depth"] = json!(depth);
            let err = dasha_periods(&StubEphemeris, &req).unwrap_err();
            assert_eq!(
                err.status_code(),
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                "dasha depth {depth}"
            );
            assert!(err.detail().contains("between 1 and 3"));
        }
        let mut annual = delhi_req();
        annual["system"] = json!("Mudda");
        annual["years_completed"] = json!(1);
        annual["depth"] = json!(4);
        let err = annual_dasha(&StubEphemeris, &annual).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(err.detail().contains("between 1 and 3"));
    }

    #[test]
    fn kaala_api_uses_birth_place_not_equinox_fallback() {
        // BUG-1: /chart/dasha must pass (lat, lon) to the place-aware
        // graha dispatcher. Ujjain 1990-01-01 12:34 gives a first Kaala
        // mahadasha of ~1.36 y with real sunrise/sunset; the old equinox
        // fallback gave ~1.52 y.
        let eph = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri);
        let req = json!({
            "birth_data": {
                "date": "01/01/1990", "time": "12:34", "city": "Ujjain",
                "lat": 23.1793, "lon": 75.7849, "timezone_offset_hours": 5.5
            },
            "profile": {
                "ayanamsa": "Lahiri", "node_type": "Mean",
                "house_system": "WholeSign",
                "dasha_year": "Sidereal365.256363004",
                "dasha_start": "pre_birth"
            },
            "system": "Kaala",
            "level": 1
        });
        let out = dasha_periods(&eph, &req).expect("kaala api");
        assert_eq!(out["system"], "kaala");
        assert!(
            out["engine_balance_raw"].is_number(),
            "kaala balance raw must be a JSON number: {}",
            out["engine_balance_raw"]
        );
        let first = &out["periods"][0];
        let start = iso_tuple_local(first["start"].as_str().unwrap());
        let end = iso_tuple_local(first["end"].as_str().unwrap());
        let span_years =
            (tuple_to_jd_local(end) - tuple_to_jd_local(start)) / 365.256363004;
        assert!(
            (1.30..1.42).contains(&span_years),
            "Ujjain Kaala first MD span {span_years:.4} y (expected ~1.36, old fallback ~1.52)"
        );

        // tithi_ashtottari also runs through the place-aware path.
        let mut tithi_req = req.clone();
        tithi_req["system"] = json!("TithiAshtottari");
        let tithi = dasha_periods(&eph, &tithi_req).expect("tithi ashtottari");
        assert_eq!(tithi["system"], "tithi_ashtottari");
    }

    #[test]
    fn panchanga_karana_raw_window_and_bug30_lunar_month_dates() {
        // Ordinary Delhi sample: karana_raw is hosted's [index, start_h,
        // end_h] with continuous local clock hours and agrees with the
        // Python oracle (~8.906, ~20.511 hours for noon 1990-01-01).
        let req = json!({
            "date": "01/01/1990", "time": "12:34",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let out = panchanga_at(&LinearDelhiStub, &req).expect("panchanga");
        let kr = out["karana_raw"].as_array().expect("karana_raw array");
        assert_eq!(kr.len(), 3, "karana_raw shape: {kr:?}");
        assert_eq!(kr[0], out["karana"]["index"]);
        let kh_start = kr[1].as_f64().unwrap();
        let kh_end = kr[2].as_f64().unwrap();
        assert!(kh_end > kh_start, "karana window {kh_start}..{kh_end}");
        assert!(
            (kh_start - 8.9).abs() < 0.5 && (kh_end - 20.5).abs() < 0.5,
            "karana hours {kh_start}..{kh_end} (oracle ~8.906..20.511)"
        );

        // BUG-30: dates that previously failed with "no new moon within
        // +/-2 days" now return the real lunar month, not the sentinel.
        let eph = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri);
        for (date, time) in [("11/01/1990", "12:00"), ("01/01/2000", "18:30")] {
            let req = json!({
                "date": date, "time": time,
                "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
            });
            let out = panchanga_at(&eph, &req).expect("panchanga bug30 date");
            assert!(
                out.get("lunar_month_error").is_none(),
                "{date}: lunar_month_error={:?}",
                out.get("lunar_month_error")
            );
            assert!(out["lunar_month"].is_object(), "{date}: {}", out["lunar_month"]);
        }
    }

    #[test]
    fn panchanga_polar_reports_explicit_errors_not_midnight() {
        let eph = jyotish_ephem::SwissEphemeris::new(jyotish_ephem::AyanamsaMode::Lahiri);
        let req = json!({
            "date": "01/06/1970", "time": "12:00",
            "lat": 78.2, "lon": 15.6, "timezone_offset_hours": 1.0
        });
        let out = panchanga_at(&eph, &req).expect("polar partial report");
        assert!(out["sunrise"].is_null(), "sunrise: {}", out["sunrise"]);
        assert!(out["sunset"].is_null(), "sunset: {}", out["sunset"]);
        assert!(out["sunrise_error"].as_str().is_some());
        assert!(out["sunset_error"].as_str().is_some());
        assert!(out["moonrise"].is_null());
        assert!(out["moonrise_error"].as_str().is_some());
        assert!(out["moonset"].is_null());
        assert!(out["moonset_error"].as_str().is_some());
        assert!(out["abhijit_muhurta"].is_null());
        assert!(out["abhijit_error"].as_str().is_some());
        assert_eq!(out["kaala_windows"]["rahu_kaalam"], json!([null, null]));
        assert!(out["kaala_windows_error"].as_str().is_some());
        assert!(out["vedic_time"].is_null());
        assert!(out["vedic_time_error"].as_str().is_some());
        assert!(out.get("lunar_month_error").is_some());
        assert!(out["lunar_month"].is_null());
        // No fake "00:00:00" event strings anywhere for absent limbs.
        assert_ne!(out["sunrise"], json!("00:00:00"));
        assert_ne!(out["sunset"], json!("00:00:00"));
    }

    #[test]
    fn clamp_dasha_keeps_zero_duration_at_birth() {
        let birth = (1990i64, 1i64, 1i64, 12.566_f64);
        let before = (1989i64, 12i64, 1i64, 0.0);
        let node = |lord: &str, start, end| jyotish_dashas::DashaNode {
            lord: lord.to_string(),
            start,
            end: Some(end),
            duration_years: Some(0.0),
            antardashas: Vec::new(),
            pratyantardashas: Vec::new(),
        };
        let kept = clamp_dasha_nodes_to_birth(
            vec![
                node("pre", before, (1989, 12, 15, 0.0)),
                // zero-duration node exactly at birth (BUG-55)
                node("zero", birth, birth),
                node("post", birth, (1991, 1, 1, 0.0)),
            ],
            birth,
        );
        let lords: Vec<&str> = kept.iter().map(|n| n.lord.as_str()).collect();
        assert_eq!(lords, vec!["zero", "post"]);
        assert_eq!(kept[0].start, birth);
        assert_eq!(kept[0].end, Some(birth));
    }

    #[test]
    fn profile_dasha_start_validated_for_annual_and_sudarsana() {
        for system in ["Mudda", "Sudarsana"] {
            let mut req = delhi_req();
            req["system"] = json!(system);
            req["profile"]["dasha_start"] = json!("bogus");
            let err = dasha_periods(&LinearDelhiStub, &req).unwrap_err();
            assert_eq!(
                err.status_code(),
                axum::http::StatusCode::UNPROCESSABLE_ENTITY,
                "{system}"
            );
            assert!(err.detail().contains("dasha_start"), "{system}: {}", err.detail());
        }
    }

    #[test]
    fn annual_years_completed_minimum_is_one() {
        let mut req = delhi_req();
        req["system"] = json!("Mudda");
        req["years_completed"] = json!(0);
        let err = annual_dasha(&LinearDelhiStub, &req).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(err.detail().contains("years_completed"));

        let mut req = delhi_req();
        req["system"] = json!("Mudda");
        req["years_completed"] = json!(0);
        let err = dasha_periods(&LinearDelhiStub, &req).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(err.detail().contains("years_completed"));
    }

    #[test]
    fn balance_repr_and_paryaaya_dhasa_type_match_hosted_shape() {
        // BUG-54: tuple -> JSON array, int enum -> JSON number.
        assert_eq!(balance_repr_json(Some("(17, 10, 5)".into())), json!([17, 10, 5]));
        assert_eq!(balance_repr_json(Some("1".into())), json!(1));
        assert_eq!(balance_repr_json(None), Value::Null);

        let mut req = delhi_req();
        req["system"] = json!("Paryaaya");
        req["level"] = json!(1);
        let out = dasha_periods(&LinearDelhiStub, &req).expect("paryaaya");
        assert_eq!(out["system"], "paryaaya");
        let bal = out["engine_balance_raw"].as_i64().expect("paryaaya dhasa_type number");
        assert!((1..=3).contains(&bal), "dhasa_type {bal}");
    }

    #[test]
    fn tz_from_null_primary_falls_back_to_timezone_alias() {
        // BUG-29: {"timezone_offset_hours": null, "timezone": 5.5} accepted.
        let req = json!({
            "date": "01/01/1990", "time": "12:34",
            "lat": 28.6139, "lon": 77.209,
            "timezone_offset_hours": null, "timezone": 5.5
        });
        assert!(panchanga_at(&LinearDelhiStub, &req).is_ok());
    }

    #[test]
    fn interpret_handler_validates_varga_house_and_fixes_mula_dosha() {
        let err = interpret_handler(&json!({"varga": "D9", "house": 257})).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(err.detail().contains("house"));

        // BUG-26: Amaranantha Dhana Yoga is not an affliction.
        let yoga = interpret_handler(&json!({
            "yoga": "amaranantha_dhana_yoga",
            "planets": ["Venus"]
        }))
        .unwrap();
        let cat = yoga["interpretation"]["category"].as_str().unwrap();
        assert_ne!(cat, "Arishta / Affliction", "yoga: {yoga}");

        // BUG-26: Mula selects the Mool Nakshatra passage.
        let dosha = interpret_handler(&json!({
            "dosha": "ganda_moola", "present": true, "moon_nakshatra": "Mula"
        }))
        .unwrap();
        let text = dosha["explanation"].as_str().unwrap_or("");
        assert!(
            text.contains("Mool Nakshatra"),
            "Mula passage not selected: {text}"
        );
    }

    #[test]
    fn calendar_primary_masa_index_and_masa_id_are_consistent() {
        let req = json!({
            "year": 2026, "month": 12,
            "lat": 28.6139, "lon": 77.209, "timezone": 5.5,
            "tradition": "gujarat", "view_mode": "gregorian"
        });
        let out = calendar_month(&LinearDelhiStub, &req).expect("calendar gregorian");
        let idx = out["primary_masa_index"].as_u64().unwrap() as usize;
        let primary = out["primary_masa"].as_str().unwrap();
        let base = primary.strip_prefix("Adhik ").unwrap_or(primary);
        assert_eq!(base, CALENDAR_MASA_NAMES[idx], "primary_masa/idx: {out}");
        let masa_id = out["masa_id"].as_str().unwrap();
        assert!(
            masa_id.contains(&CALENDAR_MASA_NAMES[idx].to_lowercase()),
            "masa_id {masa_id} must contain primary masa name"
        );
        assert_eq!(out["is_adhika"].as_bool().unwrap(), primary.starts_with("Adhik "));
        let masas = out["available_masas"].as_array().unwrap();
        let names: Vec<&str> = masas
            .iter()
            .filter_map(|m| m["name"].as_str())
            .collect();
        assert!(
            names.contains(&"Pausha"),
            "available_masas must include Pausha overlapping January: {names:?}"
        );
        // Every available masa carries a consistent masa_id.
        for m in masas {
            let name = m["name"].as_str().unwrap().to_lowercase();
            let mtype = m["masa_type"].as_str().unwrap();
            assert_eq!(m["masa_id"], json!(format!("2026_{name}_{mtype}")));
        }
    }
}
