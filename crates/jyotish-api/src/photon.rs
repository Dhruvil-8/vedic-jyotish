// SPDX-License-Identifier: AGPL-3.0-or-later
//! Photon (photon.komoot.io) place-search proxy.
//!
//! Mirrors the hosted `app/photon.py` contract:
//!
//! * `GET /search_city?q=&limit=` returns a **JSON array** of
//!   `{name, city, state, country, label, latitude, longitude,
//!   timezone_offset_hours, source}`.
//! * Queries are sent to Photon with `lang=en`, `limit` clamped to
//!   1..=10, a 10 s timeout and one retry.
//! * Results are cached for 600 s, bounded to 512 entries.
//! * `PHOTON_URL` overrides the endpoint (self-hosted Photon).
//! * A timezone offset is resolved offline from the coordinates with
//!   `tzf-rs` at a 2024-06-01 UTC reference date (the same approach as
//!   the hosted `timezonefinder` usage); `null` when unresolved.
//!
//! Privacy: the query string leaves this server for Photon
//! (OpenStreetMap). The skill contract prefers an explicit UTC offset
//! from the user; this endpoint only assists with coordinates.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

/// Default hosted Photon endpoint.
pub const DEFAULT_PHOTON_URL: &str = "https://photon.komoot.io/api/";
const USER_AGENT: &str = "vedic-jyotish/0.1 (place search)";
const CACHE_TTL: Duration = Duration::from_secs(600);
const CACHE_MAX: usize = 512;
const TIMEOUT: Duration = Duration::from_secs(10);

type Cache = Mutex<HashMap<String, (Instant, Vec<Value>)>>;

fn cache() -> &'static Cache {
    static C: OnceLock<Cache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn finder() -> &'static tzf_rs::EmbeddedFinder {
    static F: OnceLock<tzf_rs::EmbeddedFinder> = OnceLock::new();
    F.get_or_init(tzf_rs::EmbeddedFinder::new)
}

fn http_client() -> Result<&'static reqwest::blocking::Client, String> {
    static CLIENT: OnceLock<Result<reqwest::blocking::Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .timeout(TIMEOUT)
                .user_agent(USER_AGENT)
                .build()
                .map_err(|e| format!("Photon client init failed ({})", classify(&e)))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

fn base_url() -> String {
    std::env::var("PHOTON_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_PHOTON_URL.to_string())
}

fn classify(e: &reqwest::Error) -> &'static str {
    if e.is_timeout() {
        "Timeout"
    } else if e.is_connect() {
        "Connect"
    } else if e.is_status() {
        "HTTPStatus"
    } else if e.is_decode() {
        "Decode"
    } else {
        "Request"
    }
}

/// Search with the configured base URL (`PHOTON_URL` or hosted Photon).
pub fn search(q: &str, limit: usize) -> Result<Vec<Value>, String> {
    search_with_base(&base_url(), q, limit)
}

/// Search against an explicit base URL (used by tests and the REST
/// handler; no environment mutation).
pub fn search_with_base(base: &str, q: &str, limit: usize) -> Result<Vec<Value>, String> {
    let query = q.trim();
    if query.chars().count() < 2 {
        // Hosted `photon.search_city` returns an empty list for short
        // queries; the REST layer rejects them earlier with 422.
        return Ok(Vec::new());
    }
    let limit = limit.clamp(1, 10);
    // Key includes limit: the upstream request itself is limit-bounded,
    // so caching a limit=1 response under a limit-independent key would
    // poison later limit=10 queries for the whole TTL.
    let key = format!("{}|{}", query.to_lowercase(), limit);
    if let Ok(c) = cache().lock() {
        if let Some((at, values)) = c.get(&key) {
            if at.elapsed() < CACHE_TTL {
                return Ok(values.iter().take(limit).cloned().collect());
            }
        }
    }

    let mut url = reqwest::Url::parse(base).map_err(|e| format!("Photon URL invalid: {e}"))?;
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("limit", &limit.to_string())
        .append_pair("lang", "en");

    let client = http_client()?;

    let mut last_error = String::from("Request");
    let mut payload: Option<Value> = None;
    for _attempt in 0..2 {
        match client.get(url.clone()).send() {
            Ok(resp) => {
                if !resp.status().is_success() {
                    last_error = format!("HTTP {}", resp.status().as_u16());
                    continue;
                }
                match resp.json::<Value>() {
                    Ok(v) => {
                        payload = Some(v);
                        break;
                    }
                    Err(e) => last_error = classify(&e).to_string(),
                }
            }
            Err(e) => last_error = classify(&e).to_string(),
        }
    }
    let Some(data) = payload else {
        return Err(format!("Photon lookup failed ({last_error})"));
    };

    let mut results = Vec::new();
    if let Some(features) = data.get("features").and_then(|f| f.as_array()) {
        for feature in features {
            if let Some(item) = normalize_feature(feature) {
                results.push(item);
            }
        }
    }

    if let Ok(mut c) = cache().lock() {
        if c.len() >= CACHE_MAX {
            c.clear();
        }
        c.insert(key, (Instant::now(), results.clone()));
    }
    Ok(results.into_iter().take(limit).collect())
}

/// Normalize one Photon GeoJSON feature into the hosted response shape.
pub fn normalize_feature(feature: &Value) -> Option<Value> {
    let props = feature.get("properties")?;
    let coords = feature.get("geometry")?.get("coordinates")?.as_array()?;
    if coords.len() < 2 {
        return None;
    }
    let lon = coords[0].as_f64()?;
    let lat = coords[1].as_f64()?;

    let name = props
        .get("name")
        .and_then(|v| v.as_str())
        .or_else(|| props.get("city").and_then(|v| v.as_str()))
        .unwrap_or("");
    let city = props
        .get("city")
        .and_then(|v| v.as_str())
        .or_else(|| props.get("town").and_then(|v| v.as_str()))
        .or_else(|| props.get("village").and_then(|v| v.as_str()))
        .unwrap_or("");
    let state = props.get("state").and_then(|v| v.as_str());
    let country = props.get("country").and_then(|v| v.as_str());
    let label = [Some(name), state, country]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");

    Some(json!({
        "name": name,
        "city": city,
        "state": state,
        "country": country,
        "label": label,
        "latitude": lat,
        "longitude": lon,
        "timezone_offset_hours": timezone_offset_hours(lon, lat),
        "source": "photon.komoot.io (OpenStreetMap contributors)",
    }))
}

/// UTC offset in hours for the coordinates at a 2024-06-01 reference
/// date, or `None` when no timezone covers the point. Kept for the
/// search_city response; birth-dependent lookups should use
/// [`timezone_offset_hours_for_date`].
pub fn timezone_offset_hours(lon: f64, lat: f64) -> Option<f64> {
    timezone_offset_hours_for_date(lon, lat, 2024, 6, 1)
}

/// UTC offset in hours for the coordinates on a specific civil date
/// (evaluated at local noon so DST transitions are unambiguous), or
/// `None` when no timezone covers the point.
pub fn timezone_offset_hours_for_date(lon: f64, lat: f64, year: i32, month: u32, day: u32) -> Option<f64> {
    let zone = finder().get_tz_name(lon, lat);
    if zone.is_empty() {
        return None;
    }
    let tz = chrono_tz::Tz::from_str(zone).ok()?;
    let reference = chrono::NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(12, 0, 0)?;
    use chrono::{Offset, TimeZone};
    let seconds = tz
        .offset_from_utc_datetime(&reference)
        .fix()
        .local_minus_utc();
    Some(seconds as f64 / 3600.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_hosted_fields_and_timezone() {
        let feature = json!({
            "properties": {"name": "Delhi", "city": "Delhi", "state": "Delhi", "country": "India"},
            "geometry": {"type": "Point", "coordinates": [77.2090, 28.6139]}
        });
        let item = normalize_feature(&feature).expect("feature");
        assert_eq!(item["name"], "Delhi");
        assert_eq!(item["city"], "Delhi");
        assert_eq!(item["state"], "Delhi");
        assert_eq!(item["country"], "India");
        assert_eq!(item["label"], "Delhi, Delhi, India");
        assert_eq!(item["latitude"], 28.6139);
        assert_eq!(item["longitude"], 77.2090);
        assert_eq!(
            item["source"],
            "photon.komoot.io (OpenStreetMap contributors)"
        );
        let tz = item["timezone_offset_hours"].as_f64().expect("tz");
        assert!((tz - 5.5).abs() < 0.01, "Delhi offset {tz}");
    }

    #[test]
    fn missing_coordinates_are_skipped() {
        let feature = json!({"properties": {"name": "X"}, "geometry": {"coordinates": []}});
        assert!(normalize_feature(&feature).is_none());
    }

    #[test]
    fn short_query_returns_empty_without_network() {
        let out = search_with_base("http://127.0.0.1:9/", "D", 5).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn invalid_base_url_is_reported() {
        let err = search_with_base("not a url", "Delhi", 5).unwrap_err();
        assert!(err.contains("Photon URL invalid"), "{err}");
    }

    #[test]
    fn unreachable_upstream_is_reported_after_retry() {
        let err = search_with_base("http://127.0.0.1:9/api/", "Delhi", 5).unwrap_err();
        assert!(err.contains("Photon lookup failed"), "{err}");
    }
}
