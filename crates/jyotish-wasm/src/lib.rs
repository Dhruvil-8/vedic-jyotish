// SPDX-License-Identifier: AGPL-3.0-or-later
//! Browser WASM adapter for the vedic-jyotish engine.
//!
//! The Rust engine is compiled to `wasm32-unknown-unknown`; the
//! ephemeris is supplied by JavaScript through a small provider object.
//! This keeps one engine codebase and lets the browser use a proven
//! Swiss Ephemeris JS/WASM package (or a test/static provider) without
//! porting the C library into this crate.
//!
//! ```js
//! import init, { WasmEngine } from './pkg/jyotish_wasm.js';
//! await init();
//! const engine = new WasmEngine(provider);
//! const chart = engine.chartFull(JSON.stringify(request));
//! ```
//!
//! Provider contract (all synchronous):
//!
//! ```ts
//! interface EphemerisProvider {
//!   planetLongitude(jdUt: number, planet: number): number; // required, 0=Sun..8=Ketu
//!   planetLongitudeSpeed?(jdUt: number, planet: number): number;
//!   planetLongitudeAndSpeed?(jdUt: number, planet: number): [number, number];
//!   houses?(jdUt: number, lat: number, lon: number, hsys: number):
//!     { ascendant: number, mc: number, cusps: number[] /* 12 */ };
//!   riseSetHindu?(jdUt: number, body: number, rising: boolean,
//!                 lat: number, lon: number, elevation: number): number | null;
//!   riseSetApparent?(jdUt: number, rising: boolean,
//!                    lat: number, lon: number, elevation: number): number | null;
//!   // Optional advertised profile (defaults Lahiri/Mean). A request
//!   // asking for a different ayanamsa/node is rejected (never silently
//!   // computed with the wrong mode).
//!   ayanamsa?: string;
//!   nodeType?: "Mean" | "True";
//! }
//! ```
//!
//! Missing optional methods degrade to the engine's documented
//! approximations; missing `planetLongitude` is a hard error.

#![cfg(target_arch = "wasm32")]

use js_sys::{Array, Function, Reflect};
use serde_json::Value;
use wasm_bindgen::prelude::*;

use jyotish_engine::{Engine, HousesResult};
use jyotish_ephem::Ephemeris;

/// JavaScript-backed [`Ephemeris`] implementation.
#[derive(Clone)]
pub struct JsEphemeris {
    provider: JsValue,
}

impl JsEphemeris {
    pub fn new(provider: JsValue) -> Result<Self, String> {
        if !provider.is_object() {
            return Err("ephemeris provider must be a JavaScript object".to_string());
        }
        Ok(Self { provider })
    }

    fn method(&self, name: &str) -> Result<Option<Function>, String> {
        let value = Reflect::get(&self.provider, &JsValue::from_str(name))
            .map_err(|e| format!("cannot read provider.{name}: {e:?}"))?;
        if value.is_function() {
            Ok(Some(value.unchecked_into()))
        } else if value.is_undefined() || value.is_null() {
            Ok(None)
        } else {
            Err(format!("provider.{name} must be a function"))
        }
    }

    fn call(&self, name: &str, args: &[JsValue]) -> Result<Option<JsValue>, String> {
        let Some(f) = self.method(name)? else {
            return Ok(None);
        };
        let array = Array::new();
        for arg in args {
            array.push(arg);
        }
        let result = f
            .apply(&self.provider, &array)
            .map_err(|e| format!("provider.{name} threw: {e:?}"))?;
        Ok(Some(result))
    }

    /// Provider-advertised profile (optional JS properties
    /// `ayanamsa` / `nodeType` or nested `profile`), defaulting to
    /// Lahiri/Mean like the example provider. Used only to reject a
    /// request asking for a different ayanamsa/node than the provider
    /// actually computes (the WASM provider has no per-request mode
    /// setter).
    fn provider_profile(&self) -> (String, String) {
        let canonical_ayan = |s: String| {
            let n: String = s
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            match n.as_str() {
                "faganbradley" => "fagan".to_string(),
                "krishnamurti" => "kp".to_string(),
                "truelahiri" => "truechitra".to_string(),
                "pushyapaksha" => "truepushya".to_string(),
                "krishnamurtivp291" => "kpsenthil".to_string(),
                _ => n,
            }
        };
        let canonical_node = |s: String| {
            let n: String = s
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            n
        };
        let mut ayan = "lahiri".to_string();
        let mut node = "mean".to_string();
        let read = |name: &str| -> Option<String> {
            Reflect::get(&self.provider, &JsValue::from_str(name))
                .ok()
                .and_then(|v| v.as_str().map(|s| canonical_ayan(s.to_string())))
        };
        if let Some(a) = read("ayanamsa") {
            ayan = a;
        }
        if let Some(n) = Reflect::get(&self.provider, &JsValue::from_str("nodeType"))
            .or_else(|_| Reflect::get(&self.provider, &JsValue::from_str("node_type")))
            .ok()
            .and_then(|v| v.as_str().map(|s| canonical_node(s.to_string())))
        {
            node = n;
        }
        if let Ok(prof) = Reflect::get(&self.provider, &JsValue::from_str("profile")) {
            if prof.is_object() {
                if let Ok(v) = Reflect::get(&prof, &JsValue::from_str("ayanamsa")) {
                    if let Some(a) = v.as_str() {
                        ayan = canonical_ayan(a.to_string());
                    }
                }
                if let Ok(v) = Reflect::get(&prof, &JsValue::from_str("node_type"))
                    .or_else(|_| Reflect::get(&prof, &JsValue::from_str("nodeType")))
                {
                    if let Some(n) = v.as_str() {
                        node = canonical_node(n.to_string());
                    }
                }
            }
        }
        (ayan, node)
    }

    fn number(value: &JsValue, what: &str) -> Result<f64, String> {
        value
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("{what} must return a finite number, got {value:?}"))
    }

    fn optional_number(value: &JsValue, what: &str) -> Result<Option<f64>, String> {
        if value.is_null() || value.is_undefined() {
            Ok(None)
        } else {
            Self::number(value, what).map(Some)
        }
    }

    fn object_field(object: &JsValue, names: &[&str]) -> Result<f64, String> {
        for name in names {
            if let Ok(v) = Reflect::get(object, &JsValue::from_str(name)) {
                if let Some(n) = v.as_f64().filter(|n| n.is_finite()) {
                    return Ok(n);
                }
            }
        }
        Err(format!(
            "houses() result must contain a finite {} field",
            names.join(" or ")
        ))
    }

    fn parse_houses(value: &JsValue) -> Result<HousesResult, String> {
        if !value.is_object() {
            return Err("houses() must return an object".to_string());
        }
        let ascendant_deg = Self::object_field(value, &["ascendant", "ascendant_deg", "asc"])?;
        let mc_deg = Self::object_field(value, &["mc", "mc_deg", "midheaven"])?;
        let cusps_value = Reflect::get(value, &JsValue::from_str("cusps"))
            .map_err(|e| format!("houses().cusps read failed: {e:?}"))?;
        let cusps_array: Array = cusps_value
            .dyn_into()
            .map_err(|_| "houses().cusps must be an array of 12 numbers".to_string())?;
        if cusps_array.length() != 12 {
            return Err(format!(
                "houses().cusps must have 12 entries, got {}",
                cusps_array.length()
            ));
        }
        let mut cusps_deg = [0.0_f64; 12];
        for (i, slot) in cusps_deg.iter_mut().enumerate() {
            *slot = Self::number(&cusps_array.get(i as u32), "houses().cusps entry")?;
        }
        Ok(HousesResult {
            ascendant_deg,
            mc_deg,
            cusps_deg,
        })
    }

    fn rise_set(
        &self,
        method: &str,
        jd_ut_seed: f64,
        body: Option<u8>,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        let mut args = vec![JsValue::from_f64(jd_ut_seed)];
        if let Some(body) = body {
            args.push(JsValue::from_f64(body as f64));
        }
        args.push(JsValue::from_bool(rising));
        args.push(JsValue::from_f64(lat_deg));
        args.push(JsValue::from_f64(lon_deg));
        args.push(JsValue::from_f64(elevation_m));

        match self.call(method, &args) {
            Ok(None) => None,
            Ok(Some(value)) => Some(Self::optional_number(&value, method)),
            Err(e) => Some(Err(e)),
        }
    }
}

impl Ephemeris for JsEphemeris {
    fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        let value = self
            .call(
                "planetLongitude",
                &[JsValue::from_f64(jd_ut), JsValue::from_f64(planet as f64)],
            )?
            .ok_or_else(|| "provider is missing planetLongitude(jdUt, planet)".to_string())?;
        Self::number(&value, "planetLongitude()")
    }

    fn planet_longitude_speed_deg_day(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        if let Some(value) = self.call(
            "planetLongitudeSpeed",
            &[JsValue::from_f64(jd_ut), JsValue::from_f64(planet as f64)],
        )? {
            return Self::number(&value, "planetLongitudeSpeed()");
        }
        // Match the trait's documented central-difference fallback
        // without recursing through this override.
        let before = self.planet_longitude(jd_ut - 0.5, planet)?;
        let after = self.planet_longitude(jd_ut + 0.5, planet)?;
        if !before.is_finite() || !after.is_finite() {
            return Err(format!(
                "provider returned non-finite longitude for planet {planet} near JD {jd_ut}"
            ));
        }
        Ok((after - before + 180.0).rem_euclid(360.0) - 180.0)
    }

    fn planet_longitude_and_speed(&self, jd_ut: f64, planet: u8) -> Result<(f64, f64), String> {
        if let Some(value) = self.call(
            "planetLongitudeAndSpeed",
            &[JsValue::from_f64(jd_ut), JsValue::from_f64(planet as f64)],
        )? {
            let pair: Array = value
                .dyn_into()
                .map_err(|_| "planetLongitudeAndSpeed() must return [lon, speed]".to_string())?;
            if pair.length() != 2 {
                return Err("planetLongitudeAndSpeed() must return [lon, speed]".to_string());
            }
            return Ok((
                Self::number(&pair.get(0), "planetLongitudeAndSpeed()[0]")?,
                Self::number(&pair.get(1), "planetLongitudeAndSpeed()[1]")?,
            ));
        }
        Ok((
            self.planet_longitude(jd_ut, planet)?,
            self.planet_longitude_speed_deg_day(jd_ut, planet)?,
        ))
    }

    fn houses(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        hsys: u8,
    ) -> Option<Result<HousesResult, String>> {
        match self.call(
            "houses",
            &[
                JsValue::from_f64(jd_ut),
                JsValue::from_f64(lat_deg),
                JsValue::from_f64(lon_deg),
                JsValue::from_f64(hsys as f64),
            ],
        ) {
            Ok(None) => None,
            Ok(Some(value)) => Some(Self::parse_houses(&value)),
            Err(e) => Some(Err(e)),
        }
    }

    fn rise_set_apparent(
        &self,
        jd_ut_seed: f64,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        self.rise_set(
            "riseSetApparent",
            jd_ut_seed,
            None,
            rising,
            lat_deg,
            lon_deg,
            elevation_m,
        )
    }

    fn rise_set_hindu(
        &self,
        jd_ut_seed: f64,
        body: u8,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        self.rise_set(
            "riseSetHindu",
            jd_ut_seed,
            Some(body),
            rising,
            lat_deg,
            lon_deg,
            elevation_m,
        )
    }
}

fn js_err(error: impl std::fmt::Display) -> JsValue {
    js_sys::Error::new(&error.to_string()).into()
}

/// Browser-facing engine. All methods take/return the same JSON
/// contract as the REST API.
#[wasm_bindgen]
pub struct WasmEngine {
    inner: Engine<JsEphemeris>,
}

#[wasm_bindgen]
impl WasmEngine {
    /// `provider` is the JS object described in the crate docs.
    #[wasm_bindgen(constructor)]
    pub fn new(provider: JsValue) -> Result<WasmEngine, JsValue> {
        console_error_panic_hook::set_once();
        let eph = JsEphemeris::new(provider).map_err(js_err)?;
        Ok(WasmEngine {
            inner: Engine::new(eph),
        })
    }

    fn validate_profile(&self, request: &Value) -> Result<(), String> {
        let canonical_ayan = |s: &str| {
            let n: String = s
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            match n.as_str() {
                "faganbradley" => "fagan".to_string(),
                "krishnamurti" => "kp".to_string(),
                "truelahiri" => "truechitra".to_string(),
                "pushyapaksha" => "truepushya".to_string(),
                "krishnamurtivp291" => "kpsenthil".to_string(),
                _ => n,
            }
        };
        let canonical_node = |s: &str| {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase()
        };
        // Absent profile fields take the service defaults (Lahiri/Mean),
        // so compare the *effective* request profile even when `profile`
        // is omitted entirely; otherwise a provider configured for a
        // non-default mode would compute one thing while the response
        // echoed another.
        let prof = request.get("profile").and_then(Value::as_object);
        let req_ayan = prof
            .and_then(|p| p.get("ayanamsa"))
            .and_then(Value::as_str)
            .map(canonical_ayan)
            .unwrap_or_else(|| "lahiri".to_string());
        let req_node = prof
            .and_then(|p| p.get("node_type"))
            .and_then(Value::as_str)
            .map(canonical_node)
            .unwrap_or_else(|| "mean".to_string());
        let (prov_ayan, prov_node) = self.inner.ephemeris().provider_profile();
        if req_ayan != prov_ayan || req_node != prov_node {
            return Err(format!(
                "WASM ephemeris provider is configured for ayanamsa='{prov_ayan}', node_type='{prov_node}'; request asks for ayanamsa='{req_ayan}', node_type='{req_node}'. Recreate WasmEngine with a provider matching the request profile (provider may advertise ayanamsa/nodeType properties)."
            ));
        }
        Ok(())
    }

    /// Engine crate version (for cache-busting / diagnostics).
    #[wasm_bindgen]
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// Stable endpoint list accepted by [`WasmEngine::dispatch`].
    #[wasm_bindgen]
    pub fn endpoints(&self) -> Array {
        let out = Array::new();
        for endpoint in jyotish_engine::ENDPOINTS {
            out.push(&JsValue::from_str(endpoint));
        }
        out
    }

    /// Dispatch one endpoint with a JSON request string and return the
    /// JSON response string.
    #[wasm_bindgen]
    pub fn dispatch(&self, endpoint: &str, request_json: &str) -> Result<String, JsValue> {
        let request: Value = serde_json::from_str(request_json).map_err(js_err)?;
        self.validate_profile(&request).map_err(js_err)?;
        let out = self.inner.dispatch(endpoint, &request).map_err(js_err)?;
        serde_json::to_string(&out).map_err(js_err)
    }

    /// JS-value variant: returns a plain object instead of a string.
    #[wasm_bindgen(js_name = dispatchValue)]
    pub fn dispatch_value(&self, endpoint: &str, request: JsValue) -> Result<JsValue, JsValue> {
        let request: serde_json::Value = serde_wasm_bindgen::from_value(request).map_err(js_err)?;
        self.validate_profile(&request).map_err(js_err)?;
        let out = self.inner.dispatch(endpoint, &request).map_err(js_err)?;
        serde_wasm_bindgen::to_value(&out).map_err(js_err)
    }

    #[wasm_bindgen(js_name = chartFull)]
    pub fn chart_full(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/full", request_json)
    }

    /// Canonical web aggregate: core chart + rich panchanga + strength +
    /// doshas + yogas + sphutas + bhava-chalit + Chara dasha + Moon.
    #[wasm_bindgen(js_name = chartComplete)]
    pub fn chart_complete(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/complete", request_json)
    }

    /// Electional verdict: score, quality, Tarabala, Chandrabala,
    /// Disha Shoola and recommendation.
    #[wasm_bindgen(js_name = muhurthaEvaluate)]
    pub fn muhurtha_evaluate(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("muhurta/evaluate", request_json)
    }

    #[wasm_bindgen(js_name = chartRasi)]
    pub fn chart_rasi(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/rasi", request_json)
    }

    #[wasm_bindgen(js_name = chartVarga)]
    pub fn chart_varga(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/varga", request_json)
    }

    pub fn panchanga(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/panchanga", request_json)
    }

    pub fn calendar(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/calendar", request_json)
    }

    pub fn muhurta(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/muhurta", request_json)
    }

    pub fn dasha(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("chart/dasha", request_json)
    }

    pub fn transits(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("calculate_transits", request_json)
    }

    pub fn compatibility(&self, request_json: &str) -> Result<String, JsValue> {
        self.dispatch("match/compatibility", request_json)
    }

    /// `true` when the provider supplies houses (exact lagna/bhava).
    #[wasm_bindgen(js_name = hasHouses)]
    pub fn has_houses(&self) -> bool {
        self.inner
            .ephemeris()
            .method("houses")
            .ok()
            .flatten()
            .is_some()
    }

    /// `true` when the provider supplies drik Hindu rise/set.
    #[wasm_bindgen(js_name = hasRiseSet)]
    pub fn has_rise_set(&self) -> bool {
        self.inner
            .ephemeris()
            .method("riseSetHindu")
            .ok()
            .flatten()
            .is_some()
    }
}
