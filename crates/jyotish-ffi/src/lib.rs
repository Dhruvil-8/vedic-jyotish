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

use jyotish_api::config::Config;
use jyotish_api::service;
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

/// One engine instance bound to a Swiss ephemeris directory.
#[derive(uniffi::Object)]
pub struct JyotishEngine {
    inner: Engine<SwissEphemeris>,
    config: Config,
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
        let eph = if path.is_empty() {
            SwissEphemeris::new(mode).with_node_mode(node)
        } else {
            SwissEphemeris::with_ephe_path_checked(mode, path)?.with_node_mode(node)
        };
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
        Ok(std::sync::Arc::new(Self {
            inner: Engine::new(eph),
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
        let name = normalize_endpoint(&endpoint);
        let value =
            match name.as_str() {
                "chart/eclipse" => service::eclipse_handler(self.inner.ephemeris(), &request)?,
                "chart/eclipses" => {
                    let year = request.get("year").and_then(Value::as_i64).ok_or_else(|| {
                        FfiError::Engine {
                            message: "year is required for chart/eclipses".to_string(),
                        }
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
                    service::eclipses_in_year_handler(
                        self.inner.ephemeris(),
                        year as i32,
                        lat,
                        lon,
                        tz,
                    )?
                }
                other if other.starts_with("ext/") => {
                    self.ext_dispatch(other.trim_start_matches("ext/"), &request)?
                }
                _ => self.inner.dispatch(&name, &request)?,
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
