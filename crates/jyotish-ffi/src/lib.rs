// SPDX-License-Identifier: AGPL-3.0-or-later
//! UniFFI adapter for Android (Kotlin) and Apple (Swift) shells.
//!
//! The adapter owns one [`SwissEphemeris`] backend and one
//! [`Engine`], and exposes the same JSON request/response contract as
//! the REST API. Platform shells contain no astrology logic.
//!
//! Build (Android):
//!
//! ```text
//! cargo ndk -t arm64-v8a build --release -p jyotish-ffi
//! cargo run --bin uniffi-bindgen -- generate \
//!   --library target/aarch64-linux-android/release/libjyotish_ffi.so \
//!   --language kotlin --out-dir crates/jyotish-ffi/generated
//! ```
//!
//! The generated Kotlin package is `uniffi.jyotish_ffi`; copy the
//! `.so` into `src/main/jniLibs/arm64-v8a/` and the Kotlin files into
//! the app sources. See `android/README.md`.

use std::path::PathBuf;

use serde_json::Value;

use jyotish_api::config::{ephemeris_for_profile, Config};
use jyotish_api::service::{self, ProfileParsed};
use jyotish_engine::{normalize_endpoint, Engine};
use jyotish_ephem::{AyanamsaMode, NodeMode, SwissEphemeris};

uniffi::setup_scaffolding!();

/// Transport-neutral error surfaced to Kotlin/Swift.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("{message}")]
    Engine { message: String },
}

impl From<jyotish_api::ApiError> for FfiError {
    fn from(error: jyotish_api::ApiError) -> Self {
        FfiError::Engine {
            message: format!("{} (status {})", error.detail(), error.status_u16()),
        }
    }
}

impl From<String> for FfiError {
    fn from(message: String) -> Self {
        FfiError::Engine { message }
    }
}

impl From<serde_json::Error> for FfiError {
    fn from(error: serde_json::Error) -> Self {
        FfiError::Engine {
            message: format!("JSON error: {error}"),
        }
    }
}

fn parse_ayanamsa(value: &str) -> Result<AyanamsaMode, FfiError> {
    match value
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '-', '_'], "")
        .as_str()
    {
        "" | "lahiri" => Ok(AyanamsaMode::Lahiri),
        "raman" => Ok(AyanamsaMode::Raman),
        "kp" | "krishnamurti" => Ok(AyanamsaMode::Kp),
        "yukteshwar" | "yukteshwara" => Ok(AyanamsaMode::Yukteshwar),
        "truechitra" | "truelahiri" => Ok(AyanamsaMode::TrueChitra),
        "truepushya" => Ok(AyanamsaMode::TruePushya),
        "fagan" | "faganbradley" => Ok(AyanamsaMode::FaganBradley),
        "tropical" => Ok(AyanamsaMode::Tropical),
        "suryasiddhanta" => Ok(AyanamsaMode::SuryaSiddhanta),
        "sscitra" => Ok(AyanamsaMode::SsCitra),
        other => Err(FfiError::Engine {
            message: format!("unsupported ayanamsa '{other}'"),
        }),
    }
}

fn parse_node(value: &str) -> NodeMode {
    if value.trim().eq_ignore_ascii_case("true") {
        NodeMode::True
    } else {
        NodeMode::Mean
    }
}

/// One engine instance bound to a Swiss ephemeris directory. The
/// constructor's ayanamsa/node are the defaults for requests that omit
/// `profile`; each dispatch merges any request profile and builds a
/// matching backend (so per-request profile switches are honoured just
/// like the REST/MCP service, never silently computed with stale state).
#[derive(uniffi::Object)]
pub struct JyotishEngine {
    default_profile: ProfileParsed,
    config: Config,
}

fn ayanamsa_name(mode: AyanamsaMode) -> &'static str {
    match mode {
        AyanamsaMode::Lahiri => "Lahiri",
        AyanamsaMode::Raman => "Raman",
        AyanamsaMode::Kp => "KP",
        AyanamsaMode::Yukteshwar => "Yukteshwar",
        AyanamsaMode::TrueChitra => "TrueChitra",
        AyanamsaMode::TruePushya => "TruePushya",
        AyanamsaMode::FaganBradley => "Fagan",
        AyanamsaMode::Tropical => "Tropical",
        AyanamsaMode::SuryaSiddhanta => "SuryaSiddhanta",
        AyanamsaMode::SsCitra => "SsCitra",
        AyanamsaMode::Ushashashi => "Ushashashi",
        AyanamsaMode::SuryaSiddhantaMsun => "SuryaSiddhanta-Msun",
        AyanamsaMode::Aryabhata => "Aryabhata",
        AyanamsaMode::AryabhataMsun => "Aryabhata-Msun",
        AyanamsaMode::SsRevati => "SS-Revati",
        AyanamsaMode::TrueRevati => "TrueRevati",
        AyanamsaMode::TrueMula => "TrueMula",
        AyanamsaMode::KpSenthil => "KP-Senthil",
    }
}

#[uniffi::export]
impl JyotishEngine {
    /// `ephe_path` may be empty to use the C library's default path.
    /// `ayanamsa` accepts the hosted profile spellings; `node_type` is
    /// `"Mean"` (default) or `"True"`.
    #[uniffi::constructor]
    pub fn new(
        ephe_path: String,
        ayanamsa: String,
        node_type: String,
    ) -> Result<std::sync::Arc<Self>, FfiError> {
        let mode = parse_ayanamsa(&ayanamsa)?;
        let node = parse_node(&node_type);
        let path = ephe_path.trim();
        if !path.is_empty() {
            // Validate the ephemeris directory now (same check as the
            // previous constructor); the actual backend is built per
            // dispatch from the merged profile.
            let _ = SwissEphemeris::with_ephe_path_checked(mode, path)?;
        }
        let config = Config {
            port: 0,
            ephe_path: (!path.is_empty()).then(|| PathBuf::from(path)),
            samples_dir: PathBuf::new(),
            rate_limit_per_min: 0,
            rate_limit_tiers: false,
            log_requests: false,
            api_key_gate: false,
            api_keys: Vec::new(),
            trusted_proxy: false,
        };
        let mut default_profile = service::parse_profile(None)?;
        default_profile.ayanamsa = ayanamsa_name(mode).to_string();
        default_profile.node_type = if node == NodeMode::True { "True" } else { "Mean" }.to_string();
        Ok(std::sync::Arc::new(Self {
            default_profile,
            config,
        }))
    }

    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// Pure engine endpoints plus the native-only eclipse/ext names.
    pub fn endpoints(&self) -> Vec<String> {
        let mut out: Vec<String> = jyotish_engine::ENDPOINTS
            .iter()
            .map(|s| s.to_string())
            .collect();
        out.push("chart/eclipse".to_string());
        out.push("chart/eclipses".to_string());
        out.extend(
            EXT_ENDPOINTS
                .iter()
                .map(|endpoint| format!("ext/{endpoint}")),
        );
        out
    }

    /// Dispatch any endpoint with a JSON request, returning JSON.
    pub fn dispatch(&self, endpoint: String, request_json: String) -> Result<String, FfiError> {
        let request: Value = serde_json::from_str(&request_json)?;
        let profile = self.resolve_profile(&request)?;
        let mut request = request;
        if let Some(obj) = request.as_object_mut() {
            // Echo the merged profile so service-level echo/dasha_year
            // and extension helpers all see the same resolved profile.
            obj.insert("profile".to_string(), profile.echo());
        }
        let eph = ephemeris_for_profile(&self.config, &profile)?;
        let engine = Engine::new(eph);
        let name = normalize_endpoint(&endpoint);
        let value =
            match name.as_str() {
                "chart/eclipse" => service::eclipse_handler(engine.ephemeris(), &request)?,
                "chart/eclipses" => {
                    let year = request.get("year").and_then(Value::as_i64).ok_or_else(|| {
                        FfiError::Engine {
                            message: "year is required for chart/eclipses".to_string(),
                        }
                    })?;
                    if !(1800..=2600).contains(&year) {
                        return Err(FfiError::Engine {
                            message: "year must be between 1800 and 2600".to_string(),
                        });
                    }
                    let year = i32::try_from(year).map_err(|_| FfiError::Engine {
                        message: "year out of range".to_string(),
                    })?;
                    let lat = request.get("lat").and_then(Value::as_f64).ok_or_else(|| {
                        FfiError::Engine {
                            message: "lat is required for chart/eclipses".to_string(),
                        }
                    })?;
                    let lon = request.get("lon").and_then(Value::as_f64).ok_or_else(|| {
                        FfiError::Engine {
                            message: "lon is required for chart/eclipses".to_string(),
                        }
                    })?;
                    let tz = request
                        .get("timezone_offset_hours")
                        .and_then(Value::as_f64)
                        .ok_or_else(|| FfiError::Engine {
                            message: "timezone_offset_hours is required for chart/eclipses"
                                .to_string(),
                        })?;
                    service::eclipses_in_year_handler(engine.ephemeris(), year, lat, lon, tz)?
                }
                other if other.starts_with("ext/") => {
                    self.ext_dispatch(other.trim_start_matches("ext/"), &request)?
                }
                _ => engine.dispatch(&name, &request)?,
            };
        Ok(serde_json::to_string(&value)?)
    }

    // Typed convenience wrappers for Kotlin call sites.
    pub fn chart_full(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/full".to_string(), request_json)
    }

    pub fn chart_rasi(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/rasi".to_string(), request_json)
    }

    pub fn chart_varga(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/varga".to_string(), request_json)
    }

    pub fn panchanga(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/panchanga".to_string(), request_json)
    }

    pub fn muhurta(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/muhurta".to_string(), request_json)
    }

    pub fn dasha(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/dasha".to_string(), request_json)
    }

    pub fn transits(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("calculate_transits".to_string(), request_json)
    }

    pub fn compatibility(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("match/compatibility".to_string(), request_json)
    }

    pub fn eclipse(&self, request_json: String) -> Result<String, FfiError> {
        self.dispatch("chart/eclipse".to_string(), request_json)
    }
}

const EXT_ENDPOINTS: &[&str] = &[
    "panchanga/exact-rise-set",
    "panchanga/sign-entries",
    "panchanga/windows",
    "panchanga/nakshatra-pada",
    "vratha/observances",
    "vratha/festivals",
    "vratha/tithi-pravesha",
    "vratha/nakshatra-dates",
    "vratha/sankalpa-mantra",
    "vratha/conjunctions",
    "pancha-pakshi",
    "surya-siddhanta/positions",
    "surya-siddhanta/panchanga",
    "chart/bhava-spans",
    "chart/graha-arudhas",
    "chart/stronger-rasi",
    "chart/arudha-varga",
    "chart/ashtakavarga-options",
    "dasha/applicability",
    "dasha/sudarsana",
    "sphuta/exact",
    "sphuta/upagrahas-exact",
    "sphuta/gulika-exact",
    "yogas/classical",
    "yogas/raja",
    "eclipse/magnitude",
    "khanda/ahargana",
];

impl JyotishEngine {
    fn resolve_profile(&self, request: &Value) -> Result<ProfileParsed, FfiError> {
        let mut merged = self.default_profile.echo();
        if let Some(profile) = request.get("profile") {
            if !profile.is_null() {
                let obj = profile.as_object().ok_or_else(|| FfiError::Engine {
                    message: "profile must be an object".to_string(),
                })?;
                if let Some(m) = merged.as_object_mut() {
                    for (k, v) in obj {
                        m.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        Ok(service::parse_profile(Some(&merged))?)
    }

    fn ext_dispatch(&self, name: &str, request: &Value) -> Result<Value, FfiError> {
        use jyotish_api::ext;
        let cfg = &self.config;
        let value = match name {
            "panchanga/exact-rise-set" => ext::exact_rise_set(cfg, request)?,
            "panchanga/sign-entries" => ext::sign_entries(cfg, request)?,
            "panchanga/windows" => ext::panchanga_windows(cfg, request)?,
            "panchanga/nakshatra-pada" => ext::nakshatra_pada_ext(request)?,
            "vratha/observances" => ext::vratha_observances(cfg, request)?,
            "vratha/festivals" => ext::vratha_festivals(cfg, request)?,
            "vratha/tithi-pravesha" => ext::vratha_tithi_pravesha(cfg, request)?,
            "vratha/nakshatra-dates" => ext::vratha_nakshatra_dates(cfg, request)?,
            "vratha/sankalpa-mantra" => ext::vratha_sankalpa(cfg, request)?,
            "vratha/conjunctions" => ext::vratha_conjunctions(cfg, request)?,
            "pancha-pakshi" => ext::pancha_pakshi(cfg, request)?,
            "surya-siddhanta/positions" => ext::surya_positions(cfg, request)?,
            "surya-siddhanta/panchanga" => ext::surya_panchanga(cfg, request)?,
            "chart/bhava-spans" => ext::chart_bhava_spans(cfg, request)?,
            "chart/graha-arudhas" => ext::chart_graha_arudhas(cfg, request)?,
            "chart/stronger-rasi" => ext::chart_stronger_rasi(cfg, request)?,
            "chart/arudha-varga" => ext::chart_arudha_varga(cfg, request)?,
            "chart/ashtakavarga-options" => ext::chart_ashtakavarga_options(cfg, request)?,
            "dasha/applicability" => ext::dasha_applicability(cfg, request)?,
            "dasha/sudarsana" => ext::dasha_sudarsana(cfg, request)?,
            "sphuta/exact" => ext::sphuta_exact(cfg, request)?,
            "sphuta/upagrahas-exact" => ext::upagrahas_exact(cfg, request)?,
            "sphuta/gulika-exact" => ext::gulika_exact(cfg, request)?,
            "yogas/classical" => ext::yogas_classical(cfg, request)?,
            "yogas/raja" => ext::yogas_raja(cfg, request)?,
            "eclipse/magnitude" => ext::eclipse_magnitude(cfg, request)?,
            "khanda/ahargana" => ext::khanda_ahargana(request)?,
            other => {
                return Err(FfiError::Engine {
                    message: format!("unknown ext endpoint '{other}'"),
                })
            }
        };
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_req(profile: Option<Value>) -> String {
        let mut req = serde_json::json!({
            "birth_data": {
                "date": "01/01/1990", "time": "12:34", "city": "Delhi",
                "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
            },
            "modules": ["core"]
        });
        if let Some(p) = profile {
            req["profile"] = p;
        }
        req.to_string()
    }

    #[test]
    fn per_request_profile_is_honoured_not_just_echoed() {
        // CONC-2: engine constructed Lahiri/Mean, request asks Raman/True.
        let engine = JyotishEngine::new(String::new(), "Lahiri".into(), "Mean".into())
            .expect("construct FFI engine");
        let default_out: Value =
            serde_json::from_str(&engine.dispatch("chart/full".into(), full_req(None)).unwrap())
                .unwrap();
        let switched_json = engine
            .dispatch(
                "chart/full".into(),
                full_req(Some(serde_json::json!({"ayanamsa": "Raman", "node_type": "True"}))),
            )
            .unwrap();
        let switched: Value = serde_json::from_str(&switched_json).unwrap();
        assert_eq!(switched["profile"]["ayanamsa"], "Raman");
        assert_eq!(switched["profile"]["node_type"], "True");
        let asc_default = default_out["ascendant"]["degree"].as_f64().unwrap();
        let asc_raman = switched["ascendant"]["degree"].as_f64().unwrap();
        let diff = ((asc_raman - asc_default + 540.0).rem_euclid(360.0)) - 180.0;
        assert!(
            diff.abs() > 1.0,
            "Raman request returned Lahiri ascendant (diff {diff})"
        );
        // True node differs from mean node at this date.
        let rahu_default = default_out["planetary_table"][7]["full_degree"].as_f64().unwrap();
        let rahu_true = switched["planetary_table"][7]["full_degree"].as_f64().unwrap();
        assert_ne!(rahu_default, rahu_true);

        // Request profile absent uses constructor-bound default and echo.
        assert_eq!(default_out["profile"]["ayanamsa"], "Lahiri");
        assert_eq!(default_out["profile"]["node_type"], "Mean");
    }

    #[test]
    fn eclipse_year_is_validated_not_truncated() {
        let engine = JyotishEngine::new(String::new(), "Lahiri".into(), "Mean".into()).unwrap();
        let req = serde_json::json!({
            "year": 4_294_969_096u64,
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let err = engine
            .dispatch("chart/eclipses".into(), req.to_string())
            .unwrap_err();
        assert!(err.to_string().contains("year"), "{err}");
    }

    #[test]
    fn concurrent_dispatches_with_different_profiles_do_not_mix() {
        let engine = JyotishEngine::new(String::new(), "Lahiri".into(), "Mean".into()).unwrap();
        let profiles = [
            None,
            Some(serde_json::json!({"ayanamsa": "Raman", "node_type": "Mean"})),
            Some(serde_json::json!({"ayanamsa": "KP", "node_type": "True"})),
        ];
        let baseline: Vec<Value> = profiles
            .iter()
            .map(|p| {
                serde_json::from_str(
                    &engine.dispatch("chart/full".into(), full_req(p.clone())).unwrap(),
                )
                .unwrap()
            })
            .collect();
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..3 {
                for i in 0..profiles.len() {
                    let engine = &engine;
                    let req = full_req(profiles[i].clone());
                    let expected = baseline[i].clone();
                    handles.push(scope.spawn(move || {
                        let got: Value = serde_json::from_str(
                            &engine.dispatch("chart/full".into(), req).unwrap(),
                        )
                        .unwrap();
                        assert_eq!(got, expected, "profile {i} mixed in FFI dispatch");
                    }));
                }
            }
            for h in handles {
                h.join().unwrap();
            }
        });
    }
}
