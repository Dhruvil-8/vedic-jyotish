// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extension endpoints: capabilities the PyJHora hosted service does
//! not expose. Mounted under `/api/v1/ext/...` and documented as
//! "beyond hosted parity" (see `docs/API.md`).
//!
//! Every handler returns structured crate output; field names follow
//! the Rust structs' semantics (converted to snake_case JSON). Shapes
//! are intentionally additive: no hosted-parity endpoint is changed by
//! this module except the documented options (longevity `mode`, match
//! `classical_south`, strength `vimshopaka_shodhasavarga`).
//!
//! Time conventions: UT Julian days are rendered as local ISO
//! datetimes (`YYYY-MM-DDTHH:MM:SS`) at the request's
//! `timezone_offset_hours`; `*_jd_ut` numeric fields are included
//! where the crate's own output is JD-based so callers can verify.

use serde_json::{json, Map, Value};

use jyotish_core::{nakshatra_pada, sign_of_longitude, NAKSHATRA_NAMES, SIGN_CODES};
use jyotish_ephem::{Ephemeris, SwissEphemeris};

use crate::config::{ephemeris_for_profile, ephemeris_lahiri, Config};
use crate::error::{internal_err, ApiError};
use crate::service;

fn r6(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

fn iso(jd_ut: f64, tz: f64) -> String {
    service::iso_local_datetime(jd_ut, tz)
}

fn opt_iso(jd: Option<f64>, tz: f64) -> Value {
    match jd {
        Some(j) => json!(iso(j, tz)),
        None => Value::Null,
    }
}

fn date_json(d: (i64, u32, u32)) -> Value {
    json!([d.0, d.1, d.2])
}

fn parse_date_triplet(req: &Value, key: &str) -> Result<(i64, u32, u32), ApiError> {
    let s = req
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::validation(format!("{key} is required (DD/MM/YYYY)")))?;
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() != 3 {
        return Err(ApiError::validation(format!(
            "{key} must be DD/MM/YYYY: {s}"
        )));
    }
    let nums: Vec<i64> = parts
        .iter()
        .map(|p| p.trim().parse::<i64>())
        .collect::<Result<_, _>>()
        .map_err(|_| ApiError::validation(format!("{key} must be numeric: {s}")))?;
    Ok((nums[2], nums[1] as u32, nums[0] as u32))
}

fn profile_eph(cfg: &Config, req: &Value) -> Result<SwissEphemeris, ApiError> {
    let profile = service::parse_profile(req.get("profile"))?;
    ephemeris_for_profile(cfg, &profile)
}

/// Position entries for the chart-extension endpoints, from the same
/// chart pipeline the core endpoints use.
fn chart_context(
    eph: &SwissEphemeris,
    req: &Value,
) -> Result<(f64, [f64; 9], Vec<jyotish_chart::PosEntry>), ApiError> {
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let lagna = service::lagna_for(eph, &birth)?;
    let mut lons = [0.0f64; 9];
    for (i, slot) in lons.iter_mut().enumerate() {
        *slot = eph
            .planet_longitude(birth.jd_ut, i as u8)
            .map_err(|e| internal_err("EphemerisError", &e))?
            .rem_euclid(360.0);
    }
    let mut entries = vec![jyotish_chart::PosEntry {
        planet: 9,
        sign_idx: sign_of_longitude(lagna).0,
        degree: sign_of_longitude(lagna).1,
    }];
    for (p, lon) in lons.iter().enumerate() {
        let (s, d) = sign_of_longitude(*lon);
        entries.push(jyotish_chart::PosEntry {
            planet: p as u8,
            sign_idx: s,
            degree: d,
        });
    }
    Ok((lagna, lons, entries))
}

fn planets_with_lagna(lagna: f64, lons: &[f64; 9]) -> Vec<(u8, f64)> {
    let mut v = vec![(9u8, lagna)];
    v.extend((0..9u8).map(|p| (p, lons[p as usize])));
    v
}

// ---------------------------------------------------------------------------
// Panchanga
// ---------------------------------------------------------------------------

/// `POST /api/v1/ext/panchanga/exact-rise-set` — Swiss `rise_trans`
/// exact sunrise/sunset/moonrise/moonset (`Option` when circumpolar).
pub fn exact_rise_set(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let elevation = req
        .get("elevation_m")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let eph = ephemeris_lahiri(cfg);
    let rs = jyotish_panchanga::rise_set_exact(
        &eph,
        moment.jd_ut,
        moment.tz,
        moment.lat,
        moment.lon,
        elevation,
    )
    .map_err(|e| internal_err("RiseSetError", &e))?;
    Ok(json!({
        "date": moment.date,
        "time": moment.time,
        "elevation_m": elevation,
        "sunrise": opt_iso(rs.sunrise_jd_ut, moment.tz),
        "sunset": opt_iso(rs.sunset_jd_ut, moment.tz),
        "moonrise": opt_iso(rs.moonrise_jd_ut, moment.tz),
        "moonset": opt_iso(rs.moonset_jd_ut, moment.tz),
        "sunrise_jd_ut": rs.sunrise_jd_ut,
        "sunset_jd_ut": rs.sunset_jd_ut,
        "moonrise_jd_ut": rs.moonrise_jd_ut,
        "moonset_jd_ut": rs.moonset_jd_ut,
        "note": "Exact Swiss swe_rise_trans (Hindu-rising flags, disc centre, no refraction); null = no event (polar day/night).",
    }))
}

/// `POST /api/v1/ext/panchanga/sign-entries` — next/previous sidereal
/// Sun and Moon sign entries plus the Mesha (solar-year) boundaries.
pub fn sign_entries(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let eph = ephemeris_lahiri(cfg);
    let e = |f: Result<(u32, f64), String>| -> Result<Value, ApiError> {
        let (sign, jd) = f.map_err(|err| internal_err("SignEntryError", &err))?;
        Ok(json!({
            "sign": SIGN_CODES[(sign % 12) as usize],
            "sign_index": sign,
            "jd_ut": jd,
            "local": iso(jd, moment.tz),
        }))
    };
    let next_sun = e(jyotish_panchanga::next_sun_sign_entry_jd_ut(
        &eph,
        moment.jd_ut,
    ))?;
    let prev_sun = e(jyotish_panchanga::previous_sun_sign_entry_jd_ut(
        &eph,
        moment.jd_ut,
    ))?;
    let next_moon = e(jyotish_panchanga::next_moon_sign_entry_jd_ut(
        &eph,
        moment.jd_ut,
    ))?;
    let prev_moon = e(jyotish_panchanga::previous_moon_sign_entry_jd_ut(
        &eph,
        moment.jd_ut,
    ))?;
    let next_mesha = jyotish_panchanga::next_solar_year_jd_ut(&eph, moment.jd_ut)
        .map_err(|err| internal_err("SignEntryError", &err))?;
    let prev_mesha = jyotish_panchanga::previous_solar_year_jd_ut(&eph, moment.jd_ut)
        .map_err(|err| internal_err("SignEntryError", &err))?;
    Ok(json!({
        "next_sun_sign_entry": next_sun,
        "previous_sun_sign_entry": prev_sun,
        "next_moon_sign_entry": next_moon,
        "previous_moon_sign_entry": prev_moon,
        "next_mesha_solar_year": {"jd_ut": next_mesha, "local": iso(next_mesha, moment.tz)},
        "previous_mesha_solar_year": {"jd_ut": prev_mesha, "local": iso(prev_mesha, moment.tz)},
        "note": "Sidereal sign-entry instants from jyotish-panchanga planet_sign_entry (scan + bisection; see crate docs for boundary semantics).",
    }))
}

/// `POST /api/v1/ext/panchanga/windows` — tithi/karana spans, Gauri +
/// North Choghadiya windows, and the next Mesha solar date.
pub fn panchanga_windows(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let rise_mode = service::parse_rise_set_mode(req)?;
    let eph = ephemeris_lahiri(cfg);
    let basics = jyotish_panchanga::panchanga_at_with_mode(
        &eph,
        moment.jd_ut,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    )
    .map_err(|e| internal_err("PanchangaError", &e))?;

    // Partial-report semantics mirror `panchanga_extended_at_with_mode`:
    // at polar dates the tithi/karana and Choghadiya windows need sunrise
    // and next sunrise, which do not exist. Surface explicit *_error keys
    // instead of failing the whole endpoint with HTTP 500.
    let tithi_result = jyotish_panchanga::tithi_window_at_with_mode(
        &eph,
        moment.jd_ut,
        moment.lat,
        moment.lon,
        moment.tz,
        rise_mode,
    );
    let karana_result = tithi_result
        .as_ref()
        .ok()
        .map(|t| jyotish_panchanga::karana_window_from_tithi(t, moment.jd_ut));

    let day_ok = basics.sunrise_jd_ut.is_finite() && basics.sunset_jd_ut.is_finite();
    let next_sunrise = if day_ok {
        jyotish_panchanga::sunrise_jd_ut_with_mode(
            &eph,
            moment.jd_ut + 1.0,
            moment.lat,
            moment.lon,
            moment.tz,
            rise_mode,
        )
        .ok()
    } else {
        None
    };
    let windows_ok = day_ok && next_sunrise.is_some();
    let gauri = next_sunrise.map(|next| {
        jyotish_panchanga::gauri_choghadiya_windows(
            basics.sunrise_jd_ut,
            basics.sunset_jd_ut,
            next,
            basics.vaara,
        )
    });
    let north = next_sunrise.map(|next| {
        jyotish_panchanga::north_choghadiya_windows(
            basics.sunrise_jd_ut,
            basics.sunset_jd_ut,
            next,
            basics.vaara,
        )
    });
    let gauri_json = |s: &jyotish_panchanga::GauriSegment| {
        json!({
            "type_index": s.type_index,
            "name": s.type_name(),
            "quality": s.type_quality(),
            "start": iso(s.start_jd_ut, moment.tz),
            "end": iso(s.end_jd_ut, moment.tz),
        })
    };
    let north_json = |s: &jyotish_panchanga::NorthChoghadiyaSegment| {
        json!({
            "name": s.name,
            "start": iso(s.start_jd_ut, moment.tz),
            "end": iso(s.end_jd_ut, moment.tz),
        })
    };
    let next_mesha = jyotish_panchanga::next_solar_year_jd_ut(&eph, moment.jd_ut)
        .map_err(|e| internal_err("PanchangaError", &e))?;
    let mut out = json!({
        "next_mesha_solar_date": {"jd_ut": next_mesha, "local": iso(next_mesha, moment.tz)},
        "note": "Tithi/karana windows are exact crossing searches; Choghadiya windows are the engine tables (see jyotish-panchanga docs).",
    });
    if let Some(e) = &basics.sunrise_error {
        out["sunrise_error"] = json!(e);
    }
    if let Some(e) = &basics.sunset_error {
        out["sunset_error"] = json!(e);
    }
    match tithi_result {
        Ok(tithi) => {
            out["tithi_window"] = json!({
                "index": tithi.index,
                "name": jyotish_panchanga::tithi_name(tithi.index),
                "start": iso(tithi.start_jd_ut, moment.tz),
                "end": iso(tithi.end_jd_ut, moment.tz),
                "start_jd_ut": tithi.start_jd_ut,
                "end_jd_ut": tithi.end_jd_ut,
            });
            if let Some(karana) = karana_result {
                out["karana_window"] = json!({
                    "index": karana.index,
                    "name": jyotish_panchanga::karana_name(karana.index),
                    "start": iso(karana.start_jd_ut, moment.tz),
                    "end": iso(karana.end_jd_ut, moment.tz),
                    "start_jd_ut": karana.start_jd_ut,
                    "end_jd_ut": karana.end_jd_ut,
                });
            }
        }
        Err(e) => {
            out["tithi_window"] = Value::Null;
            out["tithi_window_error"] = json!(e);
            out["karana_window"] = Value::Null;
            out["karana_window_error"] =
                json!(format!("karana window unavailable: tithi window unavailable ({e})"));
        }
    }
    if windows_ok {
        let gauri = gauri.expect("checked above");
        out["gauri_choghadiya"] = json!({
            "convention": "Gauri Choghadiya (engine gauri tables)",
            "day": gauri[..8.min(gauri.len())].iter().map(gauri_json).collect::<Vec<_>>(),
            "night": gauri[8.min(gauri.len())..].iter().map(gauri_json).collect::<Vec<_>>(),
        });
        let north = north.expect("checked above");
        out["choghadiya"] = json!({
            "convention": "North Indian Choghadiya (Amrit-Kaal-Shubh-Rog-Char-Udveg-Labh)",
            "day": north.day.iter().map(north_json).collect::<Vec<_>>(),
            "night": north.night.iter().map(north_json).collect::<Vec<_>>(),
        });
    } else {
        out["gauri_choghadiya_error"] = json!(
            "gauri choghadiya unavailable: no sunrise/sunset/next sunrise on the local dates (polar day/night)"
        );
        out["choghadiya_error"] = json!(
            "north choghadiya unavailable: no sunrise/sunset/next sunrise on the local dates (polar day/night)"
        );
    }
    if req.get("rise_set_mode").is_some_and(|v| !v.is_null()) {
        out["rise_set_mode"] = json!(match rise_mode {
            jyotish_panchanga::RiseSetMode::Hindu => "hindu",
            jyotish_panchanga::RiseSetMode::Apparent => "apparent",
        });
    }
    Ok(out)
}

/// `POST /api/v1/ext/panchanga/nakshatra-pada` — pure longitude ->
/// nakshatra/pada/sign partition (no ephemeris).
pub fn nakshatra_pada_ext(req: &Value) -> Result<Value, ApiError> {
    let lon = req
        .get("longitude_deg")
        .and_then(|v| v.as_f64())
        .filter(|x| x.is_finite())
        .ok_or_else(|| ApiError::validation("longitude_deg is required (finite number)"))?;
    let lon = lon.rem_euclid(360.0);
    let (nak, pada) = nakshatra_pada(lon);
    let (sign, deg) = sign_of_longitude(lon);
    Ok(json!({
        "longitude_deg": r6(lon),
        "sign": SIGN_CODES[sign],
        "sign_degree": r6(deg),
        "nakshatra_index": nak + 1,
        "nakshatra": NAKSHATRA_NAMES[nak],
        "nakshatra_pada": pada,
        "note": "Pure partition of the 360-degree circle (jyotish-core::nakshatra_pada); no ephemeris involved.",
    }))
}

// ---------------------------------------------------------------------------
// Vratha
// ---------------------------------------------------------------------------

fn vratha_observance_json(v: &jyotish_vratha::VrathaObservance) -> Value {
    json!({
        "name": v.name,
        "tag": v.tag,
        "date": date_json(v.date),
        "tithi_index": v.tithi_index,
        "paksha": v.paksha,
        "vaara": v.vaara,
        "yoga_index": v.yoga_index,
        "tamil_month": v.tamil_month,
        "start_local_hours": v.start_local_hours,
        "end_local_hours": v.end_local_hours,
    })
}

/// `POST /api/v1/ext/vratha/observances`.
pub fn vratha_observances(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let eph = ephemeris_lahiri(cfg);
    // Default matches PyJHora `special_vratha_dates` day-search semantics
    // (tithi rules sampled at sunrise+0.5h incl. the next same-day tithi,
    // srartha yoga at local midnight). `mode: "instant"` keeps the
    // single-instant evaluation at the request time as an extension.
    let mode = req
        .get("mode")
        .and_then(|v| v.as_str())
        .unwrap_or("day")
        .to_ascii_lowercase();
    let rows = match mode.as_str() {
        "day" | "date" => jyotish_vratha::vrathas_for_day(
            &eph,
            (moment.year, moment.month as u32, moment.day as u32),
            moment.tz,
            moment.lat,
            moment.lon,
        )
        .map_err(|e| internal_err("VrathaError", &e))?,
        "instant" => {
            jyotish_vratha::vrathas_for_date(&eph, moment.jd_ut, moment.tz, moment.lat, moment.lon)
                .map_err(|e| internal_err("VrathaError", &e))?
        }
        other => {
            return Err(ApiError::validation(format!(
                "unsupported vratha observances mode: {other} (day, instant)"
            )))
        }
    };
    Ok(json!({
        "mode": mode,
        "date": moment.date,
        "observances": rows.iter().map(vratha_observance_json).collect::<Vec<_>>(),
        "note": "Engine vratha rules for the local date (jyotish-vratha; Python vratha.py day-search parity by default).",
    }))
}

/// `POST /api/v1/ext/vratha/festivals` — festivals for one date, or a
/// date range when `start_date`/`end_date` are supplied.
pub fn vratha_festivals(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let eph = ephemeris_lahiri(cfg);
    if req.get("start_date").is_some() || req.get("end_date").is_some() {
        let start = parse_date_triplet(req, "start_date")?;
        let end = parse_date_triplet(req, "end_date")?;
        let days = jyotish_vratha::festivals_between_dates(
            &eph, start, end, moment.tz, moment.lat, moment.lon,
        )
        .map_err(|e| internal_err("VrathaError", &e))?;
        let out: Vec<Value> = days
            .iter()
            .map(|(d, names)| json!({"date": date_json(*d), "festivals": names}))
            .collect();
        return Ok(json!({
            "start_date": date_json(start),
            "end_date": date_json(end),
            "days": out,
            "note": "Festival CSV matcher sampled at local noon per date (jyotish-vratha).",
        }));
    }
    let names =
        jyotish_vratha::festivals_for_date(&eph, moment.jd_ut, moment.tz, moment.lat, moment.lon)
            .map_err(|e| internal_err("VrathaError", &e))?;
    Ok(json!({
        "date": moment.date,
        "festivals": names,
        "note": "Festival CSV matcher for the local date (jyotish-vratha).",
    }))
}

/// `POST /api/v1/ext/vratha/tithi-pravesha`.
pub fn vratha_tithi_pravesha(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let birth = parse_date_triplet(req, "birth_date")?;
    let tz = req
        .get("timezone_offset_hours")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("timezone_offset_hours is required"))?;
    let lat = req
        .get("lat")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("lat is required"))?;
    let lon = req
        .get("lon")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("lon is required"))?;
    let time_hours = req
        .get("birth_time")
        .and_then(|v| v.as_str())
        .map(|s| {
            let parts: Vec<&str> = s.split(':').collect();
            let h: f64 = parts.first().and_then(|x| x.parse().ok()).unwrap_or(0.0);
            let m: f64 = parts.get(1).and_then(|x| x.parse().ok()).unwrap_or(0.0);
            let sec: f64 = parts.get(2).and_then(|x| x.parse().ok()).unwrap_or(0.0);
            h + m / 60.0 + sec / 3600.0
        })
        .unwrap_or(0.0);
    let year_number = req.get("year_number").and_then(|v| v.as_i64());
    let window_days = req
        .get("window_days")
        .and_then(|v| v.as_i64())
        .unwrap_or(30);
    let eph = ephemeris_lahiri(cfg);
    let rows = jyotish_vratha::tithi_pravesha(
        &eph,
        birth,
        time_hours,
        tz,
        lat,
        lon,
        year_number,
        window_days,
    )
    .map_err(|e| internal_err("VrathaError", &e))?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "date": date_json(r.date),
                "pravesha_local_hours": r.pravesha_local_hours,
                "tithi_end_local_hours": r.tithi_end_local_hours,
                "description": r.description,
            })
        })
        .collect();
    Ok(json!({
        "birth_date": date_json(birth),
        "year_number": year_number,
        "window_days": window_days,
        "praveshas": out,
        "note": "Tithi-pravesha search over the window (jyotish-vratha; float local hours may exceed 24 by design).",
    }))
}

/// `POST /api/v1/ext/vratha/nakshatra-dates`.
pub fn vratha_nakshatra_dates(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let start = parse_date_triplet(req, "start_date")?;
    let end = req
        .get("end_date")
        .and_then(|v| v.as_str())
        .map(|_| parse_date_triplet(req, "end_date"))
        .transpose()?;
    let tz = req
        .get("timezone_offset_hours")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("timezone_offset_hours is required"))?;
    let lat = req
        .get("lat")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("lat is required"))?;
    let lon = req
        .get("lon")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("lon is required"))?;
    let mut indices: Vec<u32> = Vec::new();
    if let Some(arr) = req.get("nakshatra_indices").and_then(|v| v.as_array()) {
        for x in arr {
            let n = x
                .as_u64()
                .ok_or_else(|| ApiError::validation("nakshatra_indices entries must be integers"))?;
            let n = u32::try_from(n)
                .map_err(|_| ApiError::validation("nakshatra_indices out of range"))?;
            if !(1..=27).contains(&n) {
                return Err(ApiError::validation("nakshatra_indices must be in 1..=27"));
            }
            indices.push(n);
        }
    }
    let eph = ephemeris_lahiri(cfg);
    let rows = jyotish_vratha::nakshatra_dates(&eph, start, end, tz, lat, lon, &indices)
        .map_err(|e| internal_err("VrathaError", &e))?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "date": date_json(r.date),
                "nakshatra_index": r.nakshatra_index,
                "name": r.name,
                "start_local_hours": r.start_local_hours,
                "end_local_hours": r.end_local_hours,
            })
        })
        .collect();
    Ok(json!({
        "start_date": date_json(start),
        "nakshatra_indices": indices,
        "dates": out,
        "note": "Nakshatra-segment dates (jyotish-vratha nakshathra_dates); indices empty = no dates (PyJHora parity), pass [1..27] for all.",
    }))
}

/// `POST /api/v1/ext/vratha/sankalpa-mantra`.
pub fn vratha_sankalpa(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let ritu_per_solar = req
        .get("ritu_per_solar_tamil_month")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let eph = ephemeris_lahiri(cfg);
    let m = jyotish_vratha::sankalpa_mantra(
        &eph,
        moment.jd_ut,
        moment.tz,
        moment.lat,
        moment.lon,
        ritu_per_solar,
    )
    .map_err(|e| internal_err("VrathaError", &e))?;
    Ok(json!({
        "samvatsara": m.samvatsara,
        "solistice": m.solistice,
        "ritu": m.ritu,
        "lunar_month": m.lunar_month,
        "paksha": m.paksha,
        "tithi": m.tithi,
        "vasara": m.vasara,
        "nakshatra": m.nakshatra,
        "mantra": m.mantra,
        "note": "Sankalpa fields preserve Python vratha.py quirks (samvatsara -1 indexing, tithi-16 paksha) — see jyotish-vratha docs.",
    }))
}

/// `POST /api/v1/ext/vratha/conjunctions`.
pub fn vratha_conjunctions(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let start = parse_date_triplet(req, "start_date")?;
    let end = parse_date_triplet(req, "end_date")?;
    let tz = req
        .get("timezone_offset_hours")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| ApiError::validation("timezone_offset_hours is required"))?;
    let lat = req.get("lat").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let lon = req.get("lon").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let min_sep = req
        .get("minimum_separation_deg")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);
    let same_house = req
        .get("planets_in_same_house")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let eph = ephemeris_lahiri(cfg);
    let hits = jyotish_vratha::conjunctions(&eph, start, end, tz, lat, lon, min_sep, same_house)
        .map_err(|e| internal_err("VrathaError", &e))?;
    let out: Vec<Value> = hits
        .iter()
        .map(|h| {
            let pairs: Vec<Value> = h
                .pairs
                .iter()
                .map(|p| match p {
                    jyotish_vratha::ConjunctionPair::Pair(a, b) => {
                        json!({"kind": "pair", "planets": [service::PLANET_NAMES[*a as usize], service::PLANET_NAMES[*b as usize]]})
                    }
                    jyotish_vratha::ConjunctionPair::SameHouse { sign, pair } => json!({
                        "kind": "same_house",
                        "sign": SIGN_CODES[(*sign % 12) as usize],
                        "sign_index": sign,
                        "planets": [service::PLANET_NAMES[pair.0 as usize], service::PLANET_NAMES[pair.1 as usize]],
                    }),
                })
                .collect();
            json!({"date": date_json(h.date), "pairs": pairs})
        })
        .collect();
    Ok(json!({
        "start_date": date_json(start),
        "end_date": date_json(end),
        "minimum_separation_deg": min_sep,
        "planets_in_same_house": same_house,
        "hits": out,
        "note": "Longitude conjunctions sampled at local midnights (jyotish-vratha; date+pair grouping is a documented shape adaptation).",
    }))
}

// ---------------------------------------------------------------------------
// Pancha Pakshi
// ---------------------------------------------------------------------------

fn pakshi_bird(name: &str) -> Option<jyotish_pancha_paksha::PakshiBird> {
    use jyotish_pancha_paksha::PakshiBird;
    // Names (case-insensitive) or PyJHora's 1-based bird indices
    // (1=vulture, 2=owl, 3=crow, 4=cock, 5=peacock).
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "vulture" | "1" => PakshiBird::Vulture,
        "owl" | "2" => PakshiBird::Owl,
        "crow" | "3" => PakshiBird::Crow,
        "cock" | "4" => PakshiBird::Cock,
        "peacock" | "5" => PakshiBird::Peacock,
        _ => return None,
    })
}

/// `POST /api/v1/ext/pancha-pakshi` — periods for the vedic date;
/// `birth_bird` optional (derived from nakshatra + paksha when absent).
pub fn pancha_pakshi(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let eph = ephemeris_lahiri(cfg);
    let bird = match req.get("birth_bird").and_then(|v| v.as_str()) {
        Some(name) => pakshi_bird(name)
            .ok_or_else(|| ApiError::validation(format!("unknown birth_bird: {name}")))?,
        None => jyotish_pancha_paksha::birth_bird_at(&eph, moment.jd_ut)
            .map_err(|e| internal_err("PanchaPakshiError", &e))?,
    };
    let info = jyotish_pancha_paksha::construct_pancha_pakshi_information(
        &eph,
        moment.jd_ut,
        moment.tz,
        moment.lat,
        moment.lon,
        bird,
    )
    .map_err(|e| internal_err("PanchaPakshiError", &e))?;
    let paksha = match info.paksha {
        jyotish_pancha_paksha::Paksha::Sukla => "Sukla",
        jyotish_pancha_paksha::Paksha::Krishna => "Krishna",
    };
    let periods: Vec<Value> = info
        .periods
        .iter()
        .map(|p| {
            json!({
                "start": iso(p.start_jd_ut, moment.tz),
                "end": iso(p.end_jd_ut, moment.tz),
                "day_night": if p.day_night == 0 { "day" } else { "night" },
                "main_bird": p.main_bird.name(),
                "main_activity": p.main_activity.name(),
                "padu_pakshi": p.padu_pakshi.name(),
                "bharana_pakshi": p.bharana_pakshi.name(),
                "sub_periods": p.sub_periods.iter().map(|s| json!({
                    "start": iso(s.start_jd_ut, moment.tz),
                    "end": iso(s.end_jd_ut, moment.tz),
                    "sub_bird": s.sub_bird.name(),
                    "sub_activity": s.sub_activity.name(),
                    "duration_factor": s.duration_factor,
                    "relation": s.relation.name(),
                    "power_factor": s.power_factor,
                    "effect": s.effect.name(),
                    "rating": s.rating,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({
        "date": moment.date,
        "birth_bird": info.birth_bird.name(),
        "bird_derived": req.get("birth_bird").and_then(Value::as_str).is_none(),
        "paksha": paksha,
        "weekday_index": info.weekday_index,
        "sunrise": iso(info.sunrise_jd_ut, moment.tz),
        "sunset": iso(info.sunset_jd_ut, moment.tz),
        "day_length_hours": info.day_length_hours,
        "night_length_hours": info.night_length_hours,
        "periods": periods,
        "note": "5 day + 5 night main periods with 5 sub-periods each (jyotish-pancha-paksha).",
    }))
}

// ---------------------------------------------------------------------------
// Surya Siddhanta
// ---------------------------------------------------------------------------

/// `POST /api/v1/ext/surya-siddhanta/positions`.
pub fn surya_positions(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let jd_local = moment.jd_ut + moment.tz / 24.0;
    let eph = ephemeris_lahiri(cfg);
    let rows = jyotish_surya_siddhanta::planet_positions(
        &eph, jd_local, moment.lat, moment.lon, moment.tz,
    )
    .map_err(|e| internal_err("SuryaSiddhantaError", &e))?;
    let out: Vec<Value> = rows
        .iter()
        .map(|p| {
            let name = match p.planet {
                Some(id) => service::PLANET_NAMES[id],
                None => "Ascendant",
            };
            json!({
                "name": name,
                "planet_id": p.planet,
                "sign": SIGN_CODES[(p.sign % 12) as usize],
                "sign_index": p.sign,
                "degree_in_sign": r6(p.degree_in_sign),
                "longitude_deg": r6(p.longitude_deg()),
            })
        })
        .collect();
    Ok(json!({
        "date": moment.date,
        "time": moment.time,
        "positions": out,
        "note": "Classical Surya Siddhanta true longitudes (jyotish-surya-siddhanta; not Swiss-ephemeris values).",
    }))
}

/// `POST /api/v1/ext/surya-siddhanta/panchanga`.
pub fn surya_panchanga(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let jd_local = moment.jd_ut + moment.tz / 24.0;
    let eph = ephemeris_lahiri(cfg);
    let tithi = jyotish_surya_siddhanta::tithi(&eph, jd_local, moment.lat, moment.lon, moment.tz)
        .map_err(|e| internal_err("SuryaSiddhantaError", &e))?;
    let nak = jyotish_surya_siddhanta::nakshatra(&eph, jd_local, moment.lat, moment.lon, moment.tz)
        .map_err(|e| internal_err("SuryaSiddhantaError", &e))?;
    let (month, day) = jyotish_surya_siddhanta::solar_month_and_date(
        (moment.year, moment.month as u32, moment.day as u32),
        moment.lon,
    )
    .map_err(|e| internal_err("SuryaSiddhantaError", &e))?;
    Ok(json!({
        "tithi": {
            "tithi_no": tithi.tithi_no,
            "degrees_left": tithi.degrees_left,
            "hours_left": tithi.hours_left,
            "end_fraction_value": tithi.end_fraction_value,
        },
        "nakshatra": {
            "nakshatra_no": nak.nakshatra_no,
            "pada": nak.pada,
            "degrees_left": nak.degrees_left,
            "hours_left": nak.hours_left,
            "end_fraction_value": nak.end_fraction_value,
        },
        "solar_month": {"index": month, "day": day},
        "note": "Classical Surya Siddhanta panchanga limbs (jyotish-surya-siddhanta); boundary/end-time quirks documented in the crate.",
    }))
}

// ---------------------------------------------------------------------------
// Chart extensions
// ---------------------------------------------------------------------------

fn bhava_span_json(s: &jyotish_chart::BhavaSpan) -> Value {
    let point = |p: &jyotish_chart::BhavaPoint| {
        json!({
            "sign": SIGN_CODES[p.sign_idx % 12],
            "sign_degree": r6(p.sign_degree),
            "longitude_deg": r6(p.longitude_deg),
        })
    };
    json!({
        "house": s.house,
        "rasi_idx": s.rasi_idx,
        "begin": point(&s.begin),
        "madhya": point(&s.madhya),
        "end": point(&s.end),
        "planets": s.planets.iter().map(|&p| if p == 9 { "Ascendant".to_string() } else { service::PLANET_NAMES[p as usize].to_string() }).collect::<Vec<_>>(),
    })
}

/// `POST /api/v1/ext/chart/bhava-spans` — method-selectable spans.
pub fn chart_bhava_spans(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let (lagna, lons, entries) = chart_context(&eph, req)?;
    let planets = planets_with_lagna(lagna, &lons);
    let method = req
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("1")
        .to_ascii_lowercase();
    let asc_middle = req
        .get("ascendant_is_middle")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);
    let spans = match method.as_str() {
        "1" | "kn_rao" | "knrao" => {
            if asc_middle {
                jyotish_chart::bhava_madhya_kn_rao(lagna, &planets)
            } else {
                jyotish_chart::bhava_spans_kn_rao_start_at_ascendant(lagna, &planets)
            }
        }
        "1_start" | "kn_rao_start" | "knrao_start" => {
            jyotish_chart::bhava_spans_kn_rao_start_at_ascendant(lagna, &planets)
        }
        "2" | "whole_sign" | "wholesign" => jyotish_chart::bhava_spans_whole_sign(lagna, &planets),
        "3" => jyotish_chart::bhava_spans_kp_at(
            &eph,
            birth.jd_ut,
            birth.lat,
            birth.lon,
            &entries,
            asc_middle,
        )
        .map_err(|e| internal_err("BhavaError", &e))?,
        "4" => jyotish_chart::bhava_spans_from_houses_system(
            &eph,
            birth.jd_ut,
            birth.lat,
            birth.lon,
            b'S',
            &entries,
            asc_middle,
        )
        .map_err(|e| internal_err("BhavaError", &e))?,
        "5" | "nakshatra_pada" | "nakshatrapada" => {
            jyotish_chart::bhava_spans_nakshatra_pada(lagna, &planets, asc_middle)
        }
        "vehlow" => jyotish_chart::bhava_spans_vehlow(lagna, &planets, asc_middle),
        "kp" => jyotish_chart::bhava_spans_kp_at(
            &eph,
            birth.jd_ut,
            birth.lat,
            birth.lon,
            &entries,
            asc_middle,
        )
        .map_err(|e| internal_err("BhavaError", &e))?,
        "sripathi" => jyotish_chart::bhava_spans_from_houses_system(
            &eph,
            birth.jd_ut,
            birth.lat,
            birth.lon,
            b'O',
            &entries,
            asc_middle,
        )
        .map_err(|e| internal_err("BhavaError", &e))?,
        "from_mids" | "from-mids" => {
            let mids: [f64; 12] = std::array::from_fn(|i| lagna + 30.0 * i as f64);
            jyotish_chart::bhava_spans_from_mids(mids, &planets, asc_middle)
        }
        "equal" | "equal_cusps" => {
            let cusps: [f64; 12] = std::array::from_fn(|i| lagna + 30.0 * i as f64);
            jyotish_chart::bhava_spans_from_equal_cusps(cusps, &planets, asc_middle)
        }
        other => {
            // Single-letter PyJHora western/special house codes
            // (P,K,A,E,O,S,W,V,B,C,R,M,H,T,X) go through the shared
            // houses-system conversion; numeric aliases above cover the
            // Indian methods.
            let code = other.to_ascii_uppercase();
            let mut chars = code.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if "PEAKOSWVBCRMHTX".contains(c) => {
                    jyotish_chart::bhava_spans_from_houses_system(
                        &eph,
                        birth.jd_ut,
                        birth.lat,
                        birth.lon,
                        c as u8,
                        &entries,
                        asc_middle,
                    )
                    .map_err(|e| internal_err("BhavaError", &e))?
                }
                _ => {
                    return Err(ApiError::validation(format!(
                        "unsupported bhava-span method: {other} (Indian 1..5, kp, sripathi, vehlow, from_mids, equal, or PyJHora western codes P,K,A,E,O,S,W,V,B,C,R,M,H,T,X)"
                    )))
                }
            }
        }
    };
    Ok(json!({
        "method": method,
        "ascendant_is_middle": asc_middle,
        "ascendant_deg": r6(lagna),
        "spans": spans.iter().map(bhava_span_json).collect::<Vec<_>>(),
        "note": "Method-selectable bhava spans (jyotish-chart); hosted chart/full uses whole-sign only.",
    }))
}

/// `POST /api/v1/ext/chart/graha-arudhas`.
pub fn chart_graha_arudhas(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let (_, _, entries) = chart_context(&eph, req)?;
    let rows = jyotish_chart::graha_arudhas(&entries);
    let out: Vec<Value> = rows
        .iter()
        .map(|g| {
            json!({
                "planet": if g.planet == 9 { "Lagna" } else { service::PLANET_NAMES[g.planet as usize] },
                "planet_id": g.planet,
                "sign": SIGN_CODES[g.sign_idx % 12],
                "sign_index": g.sign_idx,
                "degree": r6(g.degree),
            })
        })
        .collect();
    Ok(json!({
        "graha_arudhas": out,
        "note": "Pada (arudha) of each graha plus the Lagna entry (jyotish-chart graha_arudhas).",
    }))
}

/// `POST /api/v1/ext/chart/stronger-rasi`.
pub fn chart_stronger_rasi(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let (_, _, entries) = chart_context(&eph, req)?;
    let r1 = req
        .get("rasi1")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| ApiError::validation("rasi1 is required (0..=11)"))? as usize;
    let r2 = req
        .get("rasi2")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| ApiError::validation("rasi2 is required (0..=11)"))? as usize;
    if r1 > 11 || r2 > 11 {
        return Err(ApiError::validation("rasi1/rasi2 must be 0..=11"));
    }
    let stronger = jyotish_chart::stronger_rasi_rules(&entries, r1, r2);
    Ok(json!({
        "rasi1": SIGN_CODES[r1],
        "rasi2": SIGN_CODES[r2],
        "stronger": stronger.map(|s| SIGN_CODES[s % 12]),
        "stronger_index": stronger,
        "note": "Rules 1-5 of stronger_rasi (jyotish-chart); null when rules tie (longitude Rule 6 needs both lords' degrees, available via positions).",
    }))
}

/// `POST /api/v1/ext/chart/arudha-varga`.
pub fn chart_arudha_varga(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let (lagna, _, entries) = chart_context(&eph, req)?;
    let factor_raw = req
        .get("factor")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| ApiError::validation("factor is required (e.g. 9)"))?;
    let factor = u32::try_from(factor_raw)
        .map_err(|_| ApiError::validation("factor out of range"))?;
    if factor == 0 || factor > 300 {
        return Err(ApiError::validation("factor must be between 1 and 300"));
    }
    let method = match req.get("method").and_then(|v| v.as_i64()) {
        Some(m) => Some(i32::try_from(m).map_err(|_| ApiError::validation("method out of range"))?),
        None => None,
    };
    if factor == 2 && method == Some(5) {
        return Err(ApiError::validation(
            "D2 chart_method 5 (Kashinatha) requires the full planetary chart and is not available for arudha pseudo-positions; use /api/v1/chart/varga?division=D2&method=5",
        ));
    }
    let rows = jyotish_chart::arudha_lagna_longitudes_varga(lagna, &entries, factor, method);
    let out: Vec<Value> = rows
        .iter()
        .map(|a| {
            json!({
                "index": a.index,
                "sign": SIGN_CODES[a.sign_idx % 12],
                "sign_index": a.sign_idx,
                "degree": r6(a.degree),
                "longitude_deg": r6(a.longitude_deg),
            })
        })
        .collect();
    Ok(json!({
        "factor": factor,
        "method": method,
        "arudhas": out,
        "note": "Bhava arudhas projected into a divisional chart (jyotish-chart arudha_lagna_longitudes_varga).",
    }))
}

/// `POST /api/v1/ext/chart/ashtakavarga-options`.
pub fn chart_ashtakavarga_options(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let (lagna, lons, _) = chart_context(&eph, req)?;
    let flag =
        |name: &str, default: bool| req.get(name).and_then(|v| v.as_bool()).unwrap_or(default);
    let options = jyotish_chart::AshtakavargaOptions {
        reverse_ashtakavarga: flag("reverse_ashtakavarga", false),
        consolidate_houses: flag("consolidate_houses", false),
        include_lagna_as_planet: flag("include_lagna_as_planet", false),
        moon_benefic_9_from_moon: flag("moon_benefic_9_from_moon", true),
        moon_malefic_9_from_mars: flag("moon_malefic_9_from_mars", true),
        moon_benefic_2_from_jupiter: flag("moon_benefic_2_from_jupiter", true),
        moon_malefic_12_from_jupiter: flag("moon_malefic_12_from_jupiter", true),
        venus_benefic_4_from_mars: flag("venus_benefic_4_from_mars", true),
        venus_malefic_5_from_mars: flag("venus_malefic_5_from_mars", true),
    };
    let mut pairs: Vec<(u8, usize)> = (0..9)
        .map(|p| (p as u8, sign_of_longitude(lons[p]).0))
        .collect();
    pairs.push((9, sign_of_longitude(lagna).0));
    let ash = jyotish_chart::ashtakavarga_from_positions_with_options(&pairs, &options);
    let grid = |rows: &[Vec<i64>]| -> Value {
        let mut out = Map::new();
        for (i, row) in rows.iter().take(7).enumerate() {
            let mut sign_map = Map::new();
            for (s, v) in row.iter().take(12).enumerate() {
                sign_map.insert(SIGN_CODES[s].to_string(), json!(v));
            }
            out.insert(
                service::PLANET_NAMES[i].to_string(),
                Value::Object(sign_map),
            );
        }
        Value::Object(out)
    };
    Ok(json!({
        "options": {
            "reverse_ashtakavarga": options.reverse_ashtakavarga,
            "consolidate_houses": options.consolidate_houses,
            "include_lagna_as_planet": options.include_lagna_as_planet,
            "rules": {
                "A_moon_benefic_9_from_moon": options.moon_benefic_9_from_moon,
                "B_moon_malefic_9_from_mars": options.moon_malefic_9_from_mars,
                "C_moon_benefic_2_from_jupiter": options.moon_benefic_2_from_jupiter,
                "D_moon_malefic_12_from_jupiter": options.moon_malefic_12_from_jupiter,
                "E_venus_benefic_4_from_mars": options.venus_benefic_4_from_mars,
                "F_venus_malefic_5_from_mars": options.venus_malefic_5_from_mars,
            },
        },
        "bav": grid(&ash.bav),
        "sav": ash.sav,
        "sav_total": ash.sav.iter().sum::<i64>(),
        "note": "Ashtakavarga with the full option set (reverse/consolidate/include-lagna + rules A-F), beyond the hosted defaults.",
    }))
}

// ---------------------------------------------------------------------------
// Dasha extensions
// ---------------------------------------------------------------------------

/// `POST /api/v1/ext/dasha/applicability`.
pub fn dasha_applicability(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let lagna = service::lagna_for(&eph, &birth)?;
    let rows = jyotish_dashas::applicable_systems(&eph, birth.jd_ut, birth.tz, lagna)
        .map_err(|e| internal_err("DashaError", &e))?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "system": r.system,
                "applicable": r.applicable,
                "condition": r.condition,
            })
        })
        .collect();
    Ok(json!({
        "systems": out,
        "note": "Conditional graha-dasha applicability (jyotish-dashas applicable_systems); advisory only, never gates emission.",
    }))
}

/// `POST /api/v1/ext/dasha/sudarsana` — Sudarsana rows at the crate's
/// fixed depth 2 (the crate exposes no depth parameter; documented gap).
pub fn dasha_sudarsana(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let rows =
        jyotish_annual::sudarsana_rows_at_place(&eph, birth.jd_ut, birth.tz, birth.lat, birth.lon)
            .map_err(|e| internal_err("DashaError", &e))?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({
                "triples": r.triples.iter().map(|t| json!([
                    SIGN_CODES[t[0] as usize % 12],
                    SIGN_CODES[t[1] as usize % 12],
                    SIGN_CODES[t[2] as usize % 12],
                ])).collect::<Vec<_>>(),
                "start": service::tuple_iso(r.start),
                "start_tuple": [r.start.0, r.start.1, r.start.2, r.start.3],
                "duration_years": r.duration_years,
            })
        })
        .collect();
    Ok(json!({
        "rows": out,
        "depth": 2,
        "note": "Sudarsana Chakra rows (level-major lagna/moon/sun sign triples). The crate exposes no depth parameter yet, so depth is fixed at the service default 2 (documented crate gap).",
    }))
}

// ---------------------------------------------------------------------------
// Sphuta exact extensions
// ---------------------------------------------------------------------------

fn sphuta_value_json(v: &jyotish_sphuta::SphutaValue, source: &str) -> Value {
    json!({
        "sign": v.sign,
        "sign_degree": r6(v.sign_degree),
        "longitude_deg": r6(v.longitude_deg),
        "source": source,
    })
}

/// `POST /api/v1/ext/sphuta/exact` — exact Swiss Gulika tier.
pub fn sphuta_exact(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let lagna = service::lagna_for(&eph, &birth)?;
    let ctx = jyotish_sphuta::BirthCtx::new(birth.jd_ut, birth.tz, birth.lat, birth.lon, lagna);
    let (values, skipped, source) = jyotish_sphuta::sphutas_report_exact(&eph, &ctx)
        .map_err(|e| internal_err("SphutaError", &e))?;
    let label = service::gulika_source_label(source);
    let mut out = Map::new();
    for (name, v) in &values {
        out.insert(name.clone(), sphuta_value_json(v, label));
    }
    Ok(json!({
        "sphutas": Value::Object(out),
        "skipped": skipped,
        "source": label,
        "note": "Exact-tier sphutas (Swiss rise_trans Gulika; <=4.5e-4 deg vs oracle). Errors instead of degrading (circumpolar).",
    }))
}

/// `POST /api/v1/ext/sphuta/upagrahas-exact`.
pub fn upagrahas_exact(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let lagna = service::lagna_for(&eph, &birth)?;
    let ctx = jyotish_sphuta::BirthCtx::new(birth.jd_ut, birth.tz, birth.lat, birth.lon, lagna);
    let up_json = |u: &jyotish_sphuta::UpagrahaValue| {
        json!({
            "name": u.name,
            "sign": u.sign,
            "sign_degree": r6(u.sign_degree),
            "longitude_deg": r6(u.longitude_deg),
            "nakshatra": u.nakshatra,
            "nakshatra_pada": u.nakshatra_pada,
            "house": u.house,
            "source": service::gulika_source_label(u.source),
        })
    };
    let rows =
        jyotish_sphuta::upagrahas_exact(&eph, &ctx).map_err(|e| internal_err("SphutaError", &e))?;
    let out: Vec<Value> = rows.iter().map(up_json).collect();
    // Additive extension: all six drik upagrahas (Kaala / Mrityu /
    // Artha Praharaka / Yama Ghantaka / Gulika / Maandi) and the five
    // Sun-derived upagrahas, mirroring PyJHora's direct drik APIs.
    let all_drik = jyotish_sphuta::drik_upagrahas_exact(&eph, &ctx)
        .map_err(|e| internal_err("SphutaError", &e))?;
    let vyatipada_raw = req
        .get("vyatipada_method")
        .and_then(|v| v.as_u64())
        .unwrap_or(1);
    let vyatipada_method = u8::try_from(vyatipada_raw)
        .map_err(|_| ApiError::validation("vyatipada_method must be 1 or 2"))?;
    if !(1..=2).contains(&vyatipada_method) {
        return Err(ApiError::validation("vyatipada_method must be 1 or 2"));
    }
    let sun_lon = jyotish_ephem::Ephemeris::planet_longitude(&eph, birth.jd_ut, 0)
        .map_err(|e| internal_err("EphemerisError", &e))?;
    let lagna_sign_idx = sign_of_longitude(lagna).0 as usize;
    let solar: Vec<Value> = jyotish_sphuta::solar_upagraha_longitudes(sun_lon, vyatipada_method)
        .into_iter()
        .map(|(name, lon)| {
            let lon = lon.rem_euclid(360.0);
            let (s_idx, deg) = sign_of_longitude(lon);
            let (nak, pada) = nakshatra_pada(lon);
            json!({
                "name": name,
                "sign": SIGN_CODES[s_idx],
                "sign_degree": r6(deg),
                "longitude_deg": r6(lon),
                "nakshatra": NAKSHATRA_NAMES[nak],
                "nakshatra_pada": pada,
                "house": ((s_idx + 12 - (lagna_sign_idx % 12)) % 12 + 1) as u8,
                "source": "SolarFormula",
            })
        })
        .collect();
    Ok(json!({
        "upagrahas": out,
        "drik_upagrahas": all_drik.iter().map(up_json).collect::<Vec<_>>(),
        "solar_upagrahas": solar,
        "vyatipada_method": vyatipada_method,
        "note": "Exact-tier Maandi/Gulika (Swiss rise_trans; source ExactSwiss), plus additive all-six drik upagrahas and five solar upagrahas matching PyJHora drik APIs.",
    }))
}

/// `POST /api/v1/ext/sphuta/gulika-exact`.
pub fn gulika_exact(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let lagna = service::lagna_for(&eph, &birth)?;
    let ctx = jyotish_sphuta::BirthCtx::new(birth.jd_ut, birth.tz, birth.lat, birth.lon, lagna);
    let gulika = jyotish_sphuta::gulika_longitude_exact(&eph, &ctx)
        .map_err(|e| internal_err("SphutaError", &e))?;
    let (sign, deg) = sign_of_longitude(gulika);
    let (nak, pada) = nakshatra_pada(gulika);
    Ok(json!({
        "gulika": {
            "sign": SIGN_CODES[sign],
            "sign_degree": r6(deg),
            "longitude_deg": r6(gulika.rem_euclid(360.0)),
            "nakshatra": NAKSHATRA_NAMES[nak],
            "nakshatra_pada": pada,
            "source": "ExactSwiss",
        },
        "note": "Exact Gulika longitude (start of Saturn's part via Swiss rise_trans).",
    }))
}

// ---------------------------------------------------------------------------
// Yogas extensions
// ---------------------------------------------------------------------------

fn yoga_positions(
    eph: &SwissEphemeris,
    req: &Value,
) -> Result<(usize, f64, Vec<jyotish_yogas::ChartPosition>), ApiError> {
    let birth = service::parse_birth(service::birth_data_of(req)?)?;
    let lagna = service::lagna_for(eph, &birth)?;
    let mut positions = Vec::with_capacity(9);
    for p in 0..9u8 {
        let lon = eph
            .planet_longitude(birth.jd_ut, p)
            .map_err(|e| internal_err("EphemerisError", &e))?;
        positions.push(jyotish_yogas::ChartPosition::from_longitude(p, lon));
    }
    Ok((sign_of_longitude(lagna).0, lagna, positions))
}

/// `POST /api/v1/ext/yogas/classical` — full classical catalogue.
pub fn yogas_classical(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let (lagna, lagna_long, positions) = yoga_positions(&eph, req)?;
    let maandi_lon = {
        let birth = service::parse_birth(service::birth_data_of(req)?)?;
        let ctx = jyotish_sphuta::BirthCtx::new(
            birth.jd_ut,
            birth.tz,
            birth.lat,
            birth.lon,
            lagna_long,
        );
        jyotish_sphuta::maandi_longitude_exact(&eph, &ctx)
            .ok()
            .or_else(|| jyotish_yogas::maandi_longitude(&eph, &ctx))
    };
    let detected = jyotish_yogas::detect_classical_yogas_catalogue_with_maandi(
        &positions,
        lagna,
        maandi_lon,
    );
    let out: Vec<Value> = detected
        .iter()
        .map(|y| json!({"name": y.name, "planets": y.planets}))
        .collect();
    Ok(json!({
        "yogas": out,
        "count": out.len(),
        "catalogue_keys_ported": jyotish_yogas::CLASSICAL_YOGAS_PORTED,
        "note": "Full classical yoga catalogue (283/284 keys; jyotish-yogas detect_classical_yogas_catalogue), beyond the hosted service's Ava-Saha-only block.",
    }))
}

/// `POST /api/v1/ext/yogas/raja` — pair-based raja yogas.
pub fn yogas_raja(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let eph = profile_eph(cfg, req)?;
    let (lagna, _lagna_long, positions) = yoga_positions(&eph, req)?;
    let detected = jyotish_yogas::detect_raja_yogas(&positions, lagna);
    let pairs = jyotish_yogas::raja_yoga_pairs(&positions, lagna);
    let (y245, y245_planets) = jyotish_yogas::raja_yoga_245(&positions, lagna);
    Ok(json!({
        "raja_yogas": detected.iter().map(|y| json!({"name": y.name, "planets": y.planets})).collect::<Vec<_>>(),
        "pairs": pairs.iter().map(|&(a, b)| json!([service::PLANET_NAMES[a as usize], service::PLANET_NAMES[b as usize]])).collect::<Vec<_>>(),
        "raja_yoga_245": {"present": y245, "planets": y245_planets},
        "note": "Pair-based raja yogas (jyotish-yogas raja module; oracle lagna-sign bug preserved — see crate docs).",
    }))
}

// ---------------------------------------------------------------------------
// Eclipse magnitude extension
// ---------------------------------------------------------------------------

/// `POST /api/v1/ext/eclipse/magnitude` — local solar eclipse magnitude
/// (IMCCE/NASA/raw attr), a hosted-service omission.
pub fn eclipse_magnitude(cfg: &Config, req: &Value) -> Result<Value, ApiError> {
    let moment = service::parse_place_moment(req)?;
    let elevation = req
        .get("elevation_m")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let eph = ephemeris_lahiri(cfg);
    let found = eph
        .solar_eclipse_when_local_with_attr(moment.jd_ut, moment.lat, moment.lon, elevation)
        .map_err(|e| internal_err("EclipseError", &e))?;
    match found {
        Some((times, mag)) => {
            let event = jyotish_eclipse::next_eclipse_after(
                &eph,
                moment.jd_ut,
                jyotish_eclipse::EclipseKind::Solar,
                Some(
                    jyotish_eclipse::Place::new(moment.lat, moment.lon, moment.tz)
                        .map_err(ApiError::validation)?,
                ),
                false,
            )
            .map_err(|e| internal_err("EclipseError", &e))?;
            Ok(json!({
                "found": true,
                "kind": "solar",
                "imcce": mag.imcce,
                "nasa": mag.nasa,
                "raw_attr": mag.raw_attr,
                "peak_jd_ut": times.times_jd_ut.get(1).copied().unwrap_or(times.times_jd_ut[0]),
                "event": event.as_ref().map(|e| json!({
                    "eclipse_type": e.eclipse_type,
                    "start": opt_iso(e.start_jd_ut, moment.tz),
                    "maximum": iso(e.jd_ut_peak, moment.tz),
                    "end": opt_iso(e.end_jd_ut, moment.tz),
                })),
                "note": "Solar local eclipse magnitude from swe_sol_eclipse_when_loc attr[20] (imcce=attr[0], nasa=attr[8]; IMCCE can exceed 1.0 for total/annular). Hosted service exposes no magnitude.",
            }))
        }
        None => Ok(json!({"found": false, "kind": "solar"})),
    }
}

// ---------------------------------------------------------------------------
// Khanda ahargana extension
// ---------------------------------------------------------------------------

/// `POST /api/v1/ext/khanda/ahargana` — the two epoch-offset aharganas.
pub fn khanda_ahargana(req: &Value) -> Result<Value, ApiError> {
    let jd = match req.get("jd_ut") {
        Some(v) => v
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| ApiError::validation("jd_ut must be a finite number"))?,
        None => {
            let moment = service::parse_place_moment(req)?;
            moment.jd_ut
        }
    };
    Ok(json!({
        "jd_ut": jd,
        "khanda_khaadyaka": {
            "epoch_jd": jyotish_khanda::KHANDA_KHAADYAKA_EPOCH_JD,
            "ahargana": jyotish_khanda::ahargana_khanda_khaadyaka(jd),
        },
        "graha_laghavam": {
            "epoch_jd": jyotish_khanda::GRAHA_LAGHAVAM_EPOCH_JD,
            "ahargana": jyotish_khanda::ahargana_graha_laghavam(jd),
        },
        "note": "Days since each text's epoch (jyotish-khanda).",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cfg() -> Config {
        Config::for_tests()
    }

    fn delhi() -> Value {
        json!({"date":"01/01/1990","time":"12:34","lat":28.6139,"lon":77.209,"timezone_offset_hours":5.5})
    }

    fn birth_req() -> Value {
        json!({
            "birth_data": {"date":"01/01/1990","time":"12:34","city":"Delhi","lat":28.6139,"lon":77.209,"timezone_offset_hours":5.5},
            "profile": {"ayanamsa":"Lahiri","node_type":"Mean","house_system":"WholeSign","dasha_year":"Sidereal365.256363004"}
        })
    }

    #[test]
    fn nakshatra_pada_and_khanda_are_pure() {
        let out = nakshatra_pada_ext(&json!({"longitude_deg": 306.782481})).unwrap();
        assert_eq!(out["nakshatra"], "Shatabhisha");
        assert_eq!(out["nakshatra_pada"], 1);
        assert_eq!(out["sign"], "Aq");
        let k = khanda_ahargana(&json!({"jd_ut": 2447892.794444})).unwrap();
        assert!(k["khanda_khaadyaka"]["ahargana"].as_f64().is_some());
        assert!(k["graha_laghavam"]["ahargana"].as_f64().is_some());
    }

    #[test]
    fn exact_rise_set_delhi_structure() {
        let out = exact_rise_set(&cfg(), &delhi()).unwrap();
        assert!(out["sunrise"].as_str().unwrap().contains('T'));
        assert!(out["sunset"].as_str().unwrap().contains('T'));
    }

    #[test]
    fn panchanga_windows_delhi() {
        let out = panchanga_windows(&cfg(), &delhi()).unwrap();
        assert!(out["tithi_window"]["index"].is_number());
        assert!(out["tithi_window"]["start"].as_str().unwrap().contains('T'));
        assert_eq!(out["gauri_choghadiya"]["day"].as_array().unwrap().len(), 8);
        assert_eq!(out["choghadiya"]["day"].as_array().unwrap().len(), 8);
        assert!(out["next_mesha_solar_date"]["jd_ut"].is_number());

        // BUG-47: rise_set_mode propagates to windows and is echoed.
        let mut req = delhi();
        req["rise_set_mode"] = json!("apparent");
        let app = panchanga_windows(&cfg(), &req).unwrap();
        assert_eq!(app["rise_set_mode"], "apparent");
        assert_eq!(app["tithi_window"]["index"], out["tithi_window"]["index"]);
        req["rise_set_mode"] = json!("bogus");
        assert_eq!(
            panchanga_windows(&cfg(), &req).unwrap_err().status_code(),
            axum::http::StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[test]
    fn panchanga_windows_polar_is_partial_report_not_error() {
        for (date, tz) in [("21/06/2024", 2.0), ("21/12/2024", 1.0)] {
            let req = json!({
                "date": date,
                "time": "12:00",
                "lat": 69.6492,
                "lon": 18.9553,
                "timezone_offset_hours": tz,
            });
            let out = panchanga_windows(&cfg(), &req)
                .expect("polar panchanga windows must return a partial report");
            assert!(out["tithi_window"].is_null());
            assert!(out["tithi_window_error"].as_str().is_some());
            assert!(out["karana_window"].is_null());
            assert!(out["karana_window_error"].as_str().is_some());
            assert!(out["sunrise_error"].as_str().is_some());
            assert!(out["sunset_error"].as_str().is_some());
            assert!(out["gauri_choghadiya_error"].as_str().is_some());
            assert!(out["choghadiya_error"].as_str().is_some());
            assert!(out.get("gauri_choghadiya").is_none());
            assert!(out.get("choghadiya").is_none());
            assert!(out["next_mesha_solar_date"]["jd_ut"].is_number());
        }
    }

    #[test]
    fn vratha_festivals_new_year_and_observances() {
        let out = vratha_festivals(&cfg(), &delhi()).unwrap();
        let names = out["festivals"].as_array().unwrap();
        let joined = names
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join("|");
        assert!(
            joined.to_lowercase().contains("new year"),
            "festivals: {joined}"
        );
        let obs = vratha_observances(&cfg(), &delhi()).unwrap();
        assert!(obs["observances"].is_array());
    }

    #[test]
    fn pancha_pakshi_delhi_peacock() {
        let out = pancha_pakshi(&cfg(), &delhi()).unwrap();
        assert_eq!(out["birth_bird"], "peacock");
        assert_eq!(out["bird_derived"], true);
        // Explicit JSON null is still derived, not a caller-supplied bird.
        let mut null_req = delhi();
        null_req["birth_bird"] = Value::Null;
        let null_out = pancha_pakshi(&cfg(), &null_req).unwrap();
        assert_eq!(null_out["bird_derived"], true);
        assert_eq!(null_out["birth_bird"], "peacock");
        assert_eq!(out["periods"].as_array().unwrap().len(), 10);
        assert_eq!(
            out["periods"][0]["sub_periods"].as_array().unwrap().len(),
            5
        );
    }

    #[test]
    fn surya_siddhanta_positions_structure() {
        let out = surya_positions(&cfg(), &delhi()).unwrap();
        let rows = out["positions"].as_array().unwrap();
        assert_eq!(rows.len(), 10);
        assert_eq!(rows[0]["name"], "Ascendant");
        assert!(rows[1]["longitude_deg"].as_f64().is_some());
    }

    #[test]
    fn chart_extensions_structure() {
        let mut req = birth_req();
        req["method"] = json!("2");
        let spans = chart_bhava_spans(&cfg(), &req).unwrap();
        assert_eq!(spans["spans"].as_array().unwrap().len(), 12);
        let arudhas = chart_graha_arudhas(&cfg(), &birth_req()).unwrap();
        assert_eq!(arudhas["graha_arudhas"].as_array().unwrap().len(), 10);
        let mut sr = birth_req();
        sr["rasi1"] = json!(0);
        sr["rasi2"] = json!(6);
        let stronger = chart_stronger_rasi(&cfg(), &sr).unwrap();
        assert!(stronger["stronger"].is_string());
        let mut av = birth_req();
        av["factor"] = json!(9);
        let varga = chart_arudha_varga(&cfg(), &av).unwrap();
        assert_eq!(varga["arudhas"].as_array().unwrap().len(), 12);
        let ash = chart_ashtakavarga_options(&cfg(), &birth_req()).unwrap();
        assert_eq!(ash["sav_total"], 337);
    }

    #[test]
    fn dasha_applicability_and_sudarsana() {
        let app = dasha_applicability(&cfg(), &birth_req()).unwrap();
        assert_eq!(app["systems"].as_array().unwrap().len(), 9);
        let sud = dasha_sudarsana(&cfg(), &birth_req()).unwrap();
        assert_eq!(sud["rows"].as_array().unwrap().len(), 1296);
        // BUG-20: row start is the ISO local datetime derived from the
        // start tuple, not a Julian-day-in-year garbage timestamp.
        let first = &sud["rows"][0];
        let tup = first["start_tuple"].as_array().unwrap();
        let expected = service::tuple_iso((
            tup[0].as_i64().unwrap(),
            tup[1].as_i64().unwrap(),
            tup[2].as_i64().unwrap(),
            tup[3].as_f64().unwrap(),
        ));
        assert_eq!(first["start"], expected);
        assert!(
            first["start"].as_str().unwrap().starts_with("1990-"),
            "sudarsana start: {}",
            first["start"]
        );
    }

    #[test]
    fn exact_sphuta_and_upagraha_tiers() {
        let s = sphuta_exact(&cfg(), &birth_req()).unwrap();
        assert_eq!(s["source"], "ExactSwiss");
        let u = upagrahas_exact(&cfg(), &birth_req()).unwrap();
        let rows = u["upagrahas"].as_array().unwrap();
        assert!(!rows.is_empty());
        assert_eq!(rows[0]["source"], "ExactSwiss");
        let g = gulika_exact(&cfg(), &birth_req()).unwrap();
        assert!(g["gulika"]["longitude_deg"].as_f64().is_some());
    }

    #[test]
    fn classical_and_raja_yogas() {
        let c = yogas_classical(&cfg(), &birth_req()).unwrap();
        assert!(c["count"].as_u64().unwrap() > 0);
        let r = yogas_raja(&cfg(), &birth_req()).unwrap();
        assert!(r["raja_yogas"].is_array());
        assert!(r["pairs"].is_array());
    }

    #[test]
    fn eclipse_magnitude_reykjavik_total() {
        // 2026-08-12 total solar eclipse; Reykjavik sees a deep partial.
        let req = json!({"date":"01/08/2026","time":"12:00","lat":64.15,"lon":-21.94,"timezone_offset_hours":0.0});
        let out = eclipse_magnitude(&cfg(), &req).unwrap();
        assert_eq!(out["found"], true);
        let imcce = out["imcce"].as_f64().unwrap();
        assert!(imcce.is_finite() && imcce > 0.5, "imcce: {imcce}");
        assert!(out["raw_attr"].as_array().unwrap().len() == 20);
    }
    #[test]
    fn ext_user_input_ranges_are_validated() {
        let mut req = birth_req();
        req["factor"] = json!(301);
        let err = chart_arudha_varga(&cfg(), &req).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        req["factor"] = json!(9);
        req["method"] = json!(1i64 << 40);
        let err = chart_arudha_varga(&cfg(), &req).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);

        let mut req = birth_req();
        req["vyatipada_method"] = json!(3);
        let err = upagrahas_exact(&cfg(), &req).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);

        let mut req = delhi();
        req["nakshatra_indices"] = json!([1, 28]);
        let err = vratha_nakshatra_dates(&cfg(), &req).unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    }
}
