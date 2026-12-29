// SPDX-License-Identifier: AGPL-3.0-or-later
//! Typed, transport-neutral facade over the vedic-jyotish calculation
//! core.
//!
//! This is the one entry point every platform adapter calls:
//!
//! ```text
//! REST/axum ─┐
//! WASM ──────┼──> jyotish-engine ──> jyotish-api::service ──> domain crates
//! Android ───┘                         (pure, no HTTP/FFI)
//! ```
//!
//! The engine owns an [`Ephemeris`] backend and exposes:
//!
//! * typed requests for the common endpoints ([`ChartRequest`],
//!   [`PlaceRequest`], [`DashaRequest`]);
//! * [`Engine::dispatch`], a stable endpoint-name → JSON dispatcher for
//!   every pure calculation endpoint (the same names the REST server
//!   uses, with or without the `/api/v1/` prefix);
//! * the same JSON response contract as the hosted service, so a
//!   browser, an Android app and the REST API can share fixtures.
//!
//! No platform adapter contains astrology logic. The Swiss backend,
//! a JavaScript Swiss provider and a UniFFI/Kotlin shell all implement
//! [`Ephemeris`] and call this crate.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use jyotish_api::{service, ApiError};
pub use jyotish_ephem::{AyanamsaMode, Ephemeris, HousesResult, NodeMode, RiseSetOptions};

/// One birth record, matching the hosted `BirthIn` JSON shape.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BirthData {
    /// `DD/MM/YYYY` (hosted spelling).
    pub date: String,
    /// `HH:MM` (hosted spelling).
    pub time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub timezone_offset_hours: f64,
}

/// Hosted `ProfileIn` subset. Omitted fields take the engine defaults
/// (Lahiri, Mean node, WholeSign, Sidereal365.256363004).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ProfileInput {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ayanamsa: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub house_system: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dasha_year: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dasha_start: Option<String>,
}

/// Chart request (`POST /api/v1/chart/full|rasi|varga`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChartRequest {
    pub birth_data: BirthData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfileInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modules: Option<Vec<String>>,
}

/// Place-moment request used by panchanga/muhurta/eclipse-style
/// endpoints (top-level date/time/place fields, no `birth_data`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlaceRequest {
    pub date: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub timezone_offset_hours: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place_name: Option<String>,
    /// `hindu` (service/REST default, PyJHora/JHora disc-centre
    /// convention) or `apparent` (civil upper-limb sunrise).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rise_set_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

/// Dasha request (`POST /api/v1/chart/dasha`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DashaRequest {
    pub birth_data: BirthData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<ProfileInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub years_completed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed_star: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antardhasa_option: Option<u32>,
}

/// The pure endpoint names accepted by [`Engine::dispatch`]. Aliases
/// are listed separately so adapters can advertise a stable list.
pub const ENDPOINTS: &[&str] = &[
    "chart/full",
    "chart/complete",
    "chart/rasi",
    "chart/varga",
    "chart/bhava-chalit",
    "chart/dasha",
    "chart/annual-dasha",
    "chart/tajaka",
    "chart/panchanga",
    "chart/calendar",
    "chart/muhurta",
    "muhurta/evaluate",
    "chart/strength",
    "chart/sphutas",
    "chart/doshas",
    "chart/argala",
    "chart/yogas",
    "chart/longevity",
    "chart/interpret",
    "calculate_transits",
    "match/compatibility",
];

/// Engine facade. `E` is the platform's [`Ephemeris`] backend; the
/// facade itself is backend-agnostic and contains no platform code.
pub struct Engine<E: Ephemeris> {
    eph: E,
}

impl<E: Ephemeris> Engine<E> {
    pub fn new(eph: E) -> Self {
        Self { eph }
    }

    pub fn ephemeris(&self) -> &E {
        &self.eph
    }

    pub fn into_inner(self) -> E {
        self.eph
    }
}

impl<E: Ephemeris + 'static> Engine<E> {
    /// Dispatch one endpoint by name. Names are accepted with or
    /// without the `/api/v1/` prefix and with `/` or `_` separators
    /// (`chart/bhava-chalit`, `chart_bhava_chalit`, ...).
    pub fn dispatch(&self, endpoint: &str, request: &Value) -> Result<Value, ApiError> {
        let name = normalize_endpoint(endpoint);
        match name.as_str() {
            "chart/full" => service::chart_full(&self.eph, request),
            "chart/complete" => service::chart_complete(&self.eph, request),
            "chart/rasi" => service::chart_rasi(&self.eph, request),
            "chart/varga" => {
                let division = request
                    .get("division")
                    .and_then(Value::as_str)
                    .unwrap_or("D10");
                service::chart_varga(&self.eph, request, division)
            }
            "chart/bhava-chalit" => service::bhava_chalit(&self.eph, request),
            "chart/dasha" => service::dasha_periods(&self.eph, request),
            "chart/annual-dasha" => service::annual_dasha(&self.eph, request),
            "chart/tajaka" => service::tajaka_handler(&self.eph, request),
            "chart/panchanga" => service::panchanga_at(&self.eph, request),
            "chart/calendar" | "calculate-calendar" | "calendar" => {
                service::calendar_month(&self.eph, request)
            }
            "chart/muhurta" => service::muhurta_at(&self.eph, request),
            "muhurta/evaluate" => service::muhurtha_evaluate(&self.eph, request),
            "chart/strength" => service::strength_handler(&self.eph, request),
            "chart/sphutas" => service::sphutas_block(&self.eph, request),
            "chart/doshas" => service::doshas_block(&self.eph, request),
            "chart/argala" => service::argala_block(&self.eph, request),
            "chart/yogas" => service::yogas_block(&self.eph, request),
            "chart/longevity" => service::longevity_block(&self.eph, request),
            "chart/interpret" => service::interpret_handler(request),
            "calculate-transits" | "transits" => service::transits_at(&self.eph, request),
            "match/compatibility" | "compatibility" => {
                service::compatibility_handler(&self.eph, request)
            }
            "chart/eclipse" | "chart/eclipses" => Err(ApiError::not_integrated(
                "eclipse endpoints require the native Swiss backend; use the REST server or jyotish-ffi",
            )),
            other => Err(ApiError::validation(format!(
                "unknown endpoint '{other}'; known: {}",
                ENDPOINTS.join(", ")
            ))),
        }
    }

    /// Dispatch from a JSON string (the WASM/FFI wire convenience).
    pub fn dispatch_json(&self, endpoint: &str, request_json: &str) -> Result<String, ApiError> {
        let request: Value = serde_json::from_str(request_json)
            .map_err(|e| ApiError::validation(format!("invalid JSON request: {e}")))?;
        let out = self.dispatch(endpoint, &request)?;
        serde_json::to_string(&out)
            .map_err(|e| ApiError::Internal(format!("SerializationError: {e}")))
    }

    /// `POST /api/v1/chart/full` with a typed request.
    pub fn chart_full(&self, request: &ChartRequest) -> Result<Value, ApiError> {
        self.dispatch("chart/full", &to_value(request)?)
    }

    /// `POST /api/v1/chart/rasi` with a typed request.
    pub fn chart_rasi(&self, request: &ChartRequest) -> Result<Value, ApiError> {
        self.dispatch("chart/rasi", &to_value(request)?)
    }

    /// `POST /api/v1/chart/varga?division=D10` with a typed request.
    pub fn chart_varga(&self, request: &ChartRequest, division: &str) -> Result<Value, ApiError> {
        service::chart_varga(&self.eph, &to_value(request)?, division)
    }

    /// `POST /api/v1/chart/panchanga` with a typed place request.
    pub fn panchanga(&self, request: &PlaceRequest) -> Result<Value, ApiError> {
        self.dispatch("chart/panchanga", &to_value(request)?)
    }

    /// Just the `vedic_time` block (ishta ghati, prahar, muhurta) for a
    /// place-moment. Uses the same `rise_set_mode` as the panchanga
    /// request; `Value::Null` when the rise/set events are unavailable
    /// (polar partial report).
    pub fn vedic_clock(&self, request: &PlaceRequest) -> Result<Value, ApiError> {
        let out = self.panchanga(request)?;
        Ok(out.get("vedic_time").cloned().unwrap_or(Value::Null))
    }

    /// `POST /api/v1/chart/dasha` with a typed request.
    pub fn dasha(&self, request: &DashaRequest) -> Result<Value, ApiError> {
        self.dispatch("chart/dasha", &to_value(request)?)
    }
}

fn to_value<T: Serialize>(value: &T) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|e| ApiError::Internal(format!("SerializationError: {e}")))
}

/// Normalize `"/api/v1/chart/full"`, `"chart_full"` and
/// `"CHART/FULL"` to `"chart/full"`.
pub fn normalize_endpoint(endpoint: &str) -> String {
    let mut s = endpoint.trim().trim_matches('/').to_ascii_lowercase();
    for prefix in ["api/v1/", "api/v1"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim_matches('/').to_string();
            break;
        }
    }
    s = s.replace('_', "-");
    // `chart_full` -> `chart-full` -> `chart/full`; the same rule
    // covers every chart sub-endpoint. Other aliases are explicit.
    if let Some(rest) = s.strip_prefix("chart-") {
        s = format!("chart/{rest}");
    }
    match s.as_str() {
        "match-compatibility" => "match/compatibility".to_string(),
        "muhurtha/evaluate"
        | "muhurtha-evaluate"
        | "muhurta-evaluate"
        | "chart/muhurtha/evaluate"
        | "chart/muhurta/evaluate"
        | "calculate-muhurtha"
        | "calculate-muhurtha-evaluate" => "muhurta/evaluate".to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic analytic backend: enough for chart-shape tests
    /// without Swiss files or FFI.
    struct LinearEphemeris;

    impl Ephemeris for LinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            let d = jd_ut - 2_451_545.0;
            let lon = match planet {
                0 => 280.0 + 0.985_647_36 * d,
                1 => 100.0 + 13.176_358 * d,
                2 => 50.0 + 0.524_033 * d,
                3 => 120.0 + 1.383_0 * d,
                4 => 200.0 + 0.083_09 * d,
                5 => 300.0 + 1.2 * d,
                6 => 330.0 + 0.033_44 * d,
                7 => 20.0 - 0.052_95 * d,
                8 => 200.0 - 0.052_95 * d,
                _ => return Err(format!("unknown planet {planet}")),
            };
            Ok(lon.rem_euclid(360.0))
        }
    }

    fn chart_request() -> Value {
        serde_json::json!({
            "birth_data": {
                "date": "01/01/1990",
                "time": "12:34",
                "city": "Delhi",
                "lat": 28.6139,
                "lon": 77.209,
                "timezone_offset_hours": 5.5
            },
            "profile": {"ayanamsa": "Lahiri", "node_type": "Mean"},
            "modules": ["core"]
        })
    }

    #[test]
    fn dispatch_chart_full_returns_hosted_shape() {
        let engine = Engine::new(LinearEphemeris);
        let out = engine
            .dispatch("/api/v1/chart/full", &chart_request())
            .unwrap();
        assert!(out.get("ascendant").is_some());
        assert!(out.get("planetary_table").is_some());
        assert!(out.get("houses").is_some());
        assert_eq!(out["birth_date"], "01/01/1990");
    }

    #[test]
    fn typed_chart_and_dasha_helpers_use_same_contract() {
        let engine = Engine::new(LinearEphemeris);
        let request: ChartRequest = serde_json::from_value(chart_request()).unwrap();
        let out = engine.chart_rasi(&request).unwrap();
        assert!(out.get("ascendant").is_some());

        let dasha = DashaRequest {
            birth_data: request.birth_data,
            profile: request.profile,
            system: Some("Vimshottari".to_string()),
            level: Some(1),
            depth: None,
            years_completed: None,
            seed_star: None,
            antardhasa_option: None,
        };
        let out = engine.dasha(&dasha).unwrap();
        assert!(out.get("dashas").is_some() || out.get("periods").is_some());
    }

    #[test]
    fn vedic_clock_uses_the_same_rise_set_mode() {
        let engine = Engine::new(LinearEphemeris);
        let request = PlaceRequest {
            date: "01/01/1990".to_string(),
            time: Some("12:34".to_string()),
            lat: 23.1885131,
            lon: 75.7716562,
            timezone_offset_hours: 5.5,
            place_name: Some("Ujjain".to_string()),
            rise_set_mode: Some("apparent".to_string()),
            task: None,
        };
        let clock = engine.vedic_clock(&request).unwrap();
        assert!(clock.get("ghati").and_then(Value::as_u64).is_some());
        assert!(clock.get("prahar_name").and_then(Value::as_str).is_some());
        assert!(clock.get("muhurta_name").and_then(Value::as_str).is_some());
    }

    #[test]
    fn endpoint_normalization_and_unknown_errors() {
        assert_eq!(normalize_endpoint("/api/v1/chart/full/"), "chart/full");
        assert_eq!(normalize_endpoint("CHART_FULL"), "chart/full");
        for alias in [
            "muhurtha/evaluate",
            "muhurtha_evaluate",
            "/api/v1/chart/muhurtha/evaluate",
            "/api/v1/chart/muhurta/evaluate",
            "calculate_muhurtha",
            "/calculate_muhurtha",
            "muhurta/evaluate",
        ] {
            assert_eq!(
                normalize_endpoint(alias),
                "muhurta/evaluate",
                "alias {alias}"
            );
        }
        assert_eq!(
            normalize_endpoint("/api/v1/match/compatibility"),
            "match/compatibility"
        );

        let engine = Engine::new(LinearEphemeris);
        let err = engine.dispatch("nope", &Value::Null).unwrap_err();
        assert_eq!(err.status_u16(), 422);
        assert!(err.detail().contains("unknown endpoint"));
    }
}
