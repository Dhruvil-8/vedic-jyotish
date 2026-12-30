// SPDX-License-Identifier: AGPL-3.0-or-later
//! REST server (`axum`), mirroring the hosted FastAPI surface
//! (`app/main.py`): same paths, same payload field shapes (see
//! `service.rs`), same error mapping (422 validation / 501
//! not-integrated / 500 sanitised internal), 1 MB body cap, and a
//! simplified per-IP rate limiter (hosted tiers; no strike-ban in v1 —
//! the limiter returns 429 with `Retry-After`). Also serves the HTTP
//! MCP transport (`POST /mcp/`, `GET /mcp/` info) sharing the pure
//! JSON-RPC core with stdio — see the MCP section below.
//!
//! `GET /search_city` is a deliberate v1 stub: the assignment defers the
//! Photon decision to the parent, so it returns an explicit 501 (after
//! `q` validation) instead of an HTTP client dependency. Samples are
//! served from `Config::samples_dir` (`SAMPLES_DIR` env or the crate's
//! `samples/`), empty when the directory is absent.

use std::collections::{HashMap, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::cors::CorsLayer;

use crate::config::{ephemeris_lahiri, Config};
use crate::error::ApiError;
use crate::service;

pub const VERSION: &str = "0.1.0";

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub limiter: Arc<RateLimiter>,
    /// Hosted-parity `chart_full` result cache (`service.py:_cache`:
    /// 1 h TTL, 512 entries, FIFO eviction). Only chart-only requests
    /// (no `transits` module) are cached; live transits are always
    /// computed fresh, exactly as hosted.
    pub chart_cache: Arc<Mutex<ChartCache>>,
    /// Sample request payloads loaded once at router startup.
    pub samples: Arc<Map<String, Value>>,
}

// ---------------------------------------------------------------------------
// chart_full result cache (hosted `service.py` parity)
// ---------------------------------------------------------------------------

const CHART_CACHE_TTL: Duration = Duration::from_secs(3600);
const CHART_CACHE_MAX: usize = 512;

struct ChartCacheEntry {
    inserted: Instant,
    /// Serialized JSON response bytes (the wire payload). Storing
    /// `Bytes` instead of a parsed `serde_json::Value` keeps an entry at
    /// ~90 KB for a full chart instead of ~0.9 MB of per-node Value
    /// overhead, and makes a cache hit a zero-copy reference-count
    /// increment rather than a deep clone plus re-serialization.
    value: axum::body::Bytes,
}

pub struct ChartCache {
    entries: HashMap<String, ChartCacheEntry>,
    order: VecDeque<String>,
    ttl: Duration,
    max: usize,
}

impl ChartCache {
    pub fn new() -> Self {
        ChartCache {
            entries: HashMap::new(),
            order: VecDeque::new(),
            ttl: CHART_CACHE_TTL,
            max: CHART_CACHE_MAX,
        }
    }

    fn get(&mut self, key: &str) -> Option<axum::body::Bytes> {
        let now = Instant::now();
        match self.entries.get(key) {
            Some(e) if now.duration_since(e.inserted) < self.ttl => Some(e.value.clone()),
            Some(_) => {
                self.entries.remove(key);
                self.order.retain(|k| k != key);
                None
            }
            None => None,
        }
    }

    fn put(&mut self, key: String, value: axum::body::Bytes) {
        // Refresh-in-place must not append a duplicate order entry, or
        // the FIFO would evict a live entry early.
        if !self.entries.contains_key(&key) {
            if self.entries.len() >= self.max {
                while let Some(old) = self.order.pop_front() {
                    if self.entries.remove(&old).is_some() {
                        break;
                    }
                }
            }
            self.order.push_back(key.clone());
        }
        self.entries.insert(
            key,
            ChartCacheEntry {
                inserted: Instant::now(),
                value,
            },
        );
    }
}

impl Default for ChartCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Recursively sort object keys so semantically identical payloads
/// produce the same cache key regardless of JSON field order (hosted
/// uses `json.dumps(..., sort_keys=True)`).
fn canonical_json(v: &Value) -> Value {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = Map::new();
            for k in keys {
                out.insert(k.clone(), canonical_json(&map[k]));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical_json).collect()),
        other => other.clone(),
    }
}

/// Whether the request asks for live transits (default modules include
/// them, so only explicitly chart-only requests are cacheable).
fn wants_transits(req: &Value) -> bool {
    match req.get("modules") {
        None | Some(Value::Null) => true,
        Some(Value::Array(items)) => items.iter().any(|m| m.as_str() == Some("transits")),
        Some(_) => true, // malformed -> let the service return its 422
    }
}

/// Cache key mirroring hosted `"full:" + json.dumps([birth, profile,
/// cache_modules], sort_keys=True)`.
fn chart_cache_key(req: &Value, modules: &Value) -> String {
    let birth = req.get("birth_data").cloned().unwrap_or(Value::Null);
    let profile = req.get("profile").cloned().unwrap_or_else(|| json!({}));
    let key = json!([birth, profile, modules]);
    format!(
        "full:{}",
        serde_json::to_string(&canonical_json(&key)).unwrap_or_default()
    )
}

// ---------------------------------------------------------------------------
// Rate limiting (simplified hosted tiers)
// ---------------------------------------------------------------------------

struct IpBucket {
    hits: VecDeque<Instant>,
}

pub struct RateLimiter {
    buckets: Mutex<HashMap<String, IpBucket>>,
    /// Over-limit timestamps per IP (hosted `_strikes`): five strikes in
    /// ten minutes trigger a ten-minute block.
    strikes: Mutex<HashMap<String, Vec<Instant>>>,
    /// Active temporary blocks per IP (hosted `_bans`).
    bans: Mutex<HashMap<String, Instant>>,
    default_per_min: usize,
    tiers: bool,
}

/// Outcome of one rate-limit check.
enum RateDecision {
    Allow,
    TooMany { retry_after_secs: u64 },
    Banned { retry_after_secs: u64 },
}

impl RateLimiter {
    pub fn new(default_per_min: usize) -> Self {
        Self::with_tiers(default_per_min, true)
    }

    /// `tiers = false` disables the hosted per-path caps and applies
    /// only `default_per_min` to every route (`RATE_LIMIT_TIERS=false`
    /// for self-hosted deployments; hosted parity stays on by default).
    pub fn with_tiers(default_per_min: usize, tiers: bool) -> Self {
        RateLimiter {
            buckets: Mutex::new(HashMap::new()),
            strikes: Mutex::new(HashMap::new()),
            bans: Mutex::new(HashMap::new()),
            default_per_min,
            tiers,
        }
    }

    /// Hosted tier table (`app/main.py:_TIER_RULES`), path-prefix based.
    /// `/api/v1/chart/dasha` and `/api/v1/match` are 30/min; `/mcp` and
    /// `/api/v1/chart/muhurta` are 60/min.
    fn limit_for(&self, path: &str) -> usize {
        if !self.tiers {
            return self.default_per_min;
        }
        const TIERS: [(&str, usize); 14] = [
            ("/search_city", 60),
            ("/api/v1/chart/full", 20),
            ("/api/v1/chart/complete", 20),
            ("/api/v1/chart/rasi", 20),
            ("/api/v1/chart/varga", 20),
            ("/api/v1/chart/tajaka", 20),
            ("/api/v1/chart/dasha", 30),
            ("/api/v1/match", 30),
            ("/mcp", 60),
            ("/calculate_transits", 60),
            ("/api/v1/chart/eclipse", 60),
            ("/api/v1/chart/panchanga", 60),
            ("/api/v1/chart/muhurta", 60),
            ("/api/v1/chart/muhurtha", 60),
        ];
        for (prefix, limit) in TIERS {
            if path.starts_with(prefix) {
                return limit;
            }
        }
        self.default_per_min
    }

    /// Check/record one request for `ip`/`path` with the hosted strike
    /// policy: five 429 hits within ten minutes produce a 403 block for
    /// ten minutes (`app/main.py:abuse_control`).
    fn check(&self, ip: &str, path: &str) -> RateDecision {
        let now = Instant::now();
        {
            let mut bans = self.bans.lock().unwrap_or_else(|p| p.into_inner());
            if bans.len() > 5000 {
                bans.retain(|_, until| *until > now);
            }
            if let Some(until) = bans.get(ip).copied() {
                if until > now {
                    let retry = until.duration_since(now).as_secs().max(1);
                    return RateDecision::Banned {
                        retry_after_secs: retry,
                    };
                }
                bans.remove(ip);
            }
        }
        let limit = self.limit_for(path);
        let over = {
            let mut buckets = self.buckets.lock().unwrap_or_else(|p| p.into_inner());
            // Opportunistic pruning so the store stays bounded (hosted does
            // the same at >5000 keys; here we prune emptied buckets on access).
            if buckets.len() > 5000 {
                buckets.retain(|_, b| !b.hits.is_empty());
            }
            let bucket = buckets.entry(ip.to_string()).or_insert(IpBucket {
                hits: VecDeque::new(),
            });
            while bucket
                .hits
                .front()
                .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
            {
                bucket.hits.pop_front();
            }
            if bucket.hits.len() >= limit {
                let retry_after = bucket
                    .hits
                    .front()
                    .map(|t| 60u64.saturating_sub(now.duration_since(*t).as_secs()) + 1)
                    .unwrap_or(60);
                Some(retry_after.max(1))
            } else {
                bucket.hits.push_back(now);
                None
            }
        };
        let Some(retry_after_secs) = over else {
            return RateDecision::Allow;
        };
        let mut strikes = self.strikes.lock().unwrap_or_else(|p| p.into_inner());
        if strikes.len() > 5000 {
            strikes.retain(|_, v| !v.is_empty());
        }
        let entry = strikes.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) <= Duration::from_secs(600));
        entry.push(now);
        if entry.len() >= 5 {
            entry.clear();
            let mut bans = self.bans.lock().unwrap_or_else(|p| p.into_inner());
            bans.insert(ip.to_string(), now + Duration::from_secs(600));
            drop(bans);
            return RateDecision::Banned {
                retry_after_secs: 600,
            };
        }
        RateDecision::TooMany {
            retry_after_secs,
        }
    }
}

/// Client identity for rate limiting.
///
/// Primary identity is the **socket peer address** (from axum
/// `ConnectInfo`), which a client cannot spoof. `X-Forwarded-For`
/// (first token) / `X-Real-IP` are consulted **only** when
/// `TRUSTED_PROXY=true` — i.e. when a reverse proxy you control
/// terminates the connection and sanitizes those headers; the first
/// XFF token is then the original client, matching the hosted
/// deployment's proxy convention. With the default (`false`) a
/// spoofed XFF cannot change buckets. Requests with no connect-info
/// (e.g. in-process oneshot tests) share the `"unknown"` bucket.
fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>, trusted_proxy: bool) -> String {
    if trusted_proxy {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next() {
                let first = first.trim();
                if !first.is_empty() {
                    return first.to_string();
                }
            }
        }
        if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            if !xri.trim().is_empty() {
                return xri.trim().to_string();
            }
        }
    }
    peer.map(|s| s.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Hosted exempt paths for both rate limiting and the API-key gate
/// (`app/main.py:_EXEMPT_PATHS` — the hosted set also lists
/// `/docs`, `/openapi.json`, `/redoc`, which have no Rust routes):
/// exact match or `prefix + "/"` (so `/` exempts only itself).
fn is_exempt_path(path: &str) -> bool {
    ["/", "/api/v1/capabilities", "/healthz", "/readyz"]
        .iter()
        .any(|p| path == *p || path.starts_with(&format!("{p}/")))
}

/// Constant-time string equality (no early exit on mismatch/length),
/// mirroring hosted `hmac.compare_digest` for the API-key gate.
fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff: u32 = (a.len() ^ b.len()) as u32;
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = if i < a.len() { a[i] } else { 0 };
        let y = if i < b.len() { b[i] } else { 0 };
        diff |= (x ^ y) as u32;
    }
    diff == 0
}

async fn rate_limit_mw(State(state): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    if is_exempt_path(&path) {
        return next.run(req).await;
    }
    // API-key gate (hosted parity: app/main.py abuse_control places the
    // REQUIRE_API_KEY check after the exempt/ban checks and before rate
    // limiting; /mcp/ is NOT exempt there, so HTTP MCP is gated too).
    // Disabled unless Config::api_key_gate (API_KEYS env, or hosted
    // REQUIRE_API_KEY=true + API_SECRET_KEY). Fail-closed when enabled
    // with no valid keys.
    if state.config.api_key_gate {
        let supplied = req
            .headers()
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let authorized = state.config.api_keys.iter().any(|k| ct_eq(supplied, k));
        if !authorized {
            return (
                StatusCode::UNAUTHORIZED,
                Json(json!({"detail": "Missing or invalid X-API-Key"})),
            )
                .into_response();
        }
    }
    // Peer address from the connect-info extension installed by
    // `into_make_service_with_connect_info` (absent in in-process
    // tests -> shared "unknown" bucket).
    let peer = req
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map(|c| c.0);
    let ip = client_ip(req.headers(), peer, state.config.trusted_proxy);
    match state.limiter.check(&ip, &path) {
        RateDecision::Allow => next.run(req).await,
        RateDecision::TooMany { retry_after_secs } => (
            StatusCode::TOO_MANY_REQUESTS,
            [(axum::http::header::RETRY_AFTER, retry_after_secs.to_string())],
            Json(json!({"detail": "Rate limit exceeded (free-tier fair use); retry shortly"})),
        )
            .into_response(),
        RateDecision::Banned { retry_after_secs } => (
            StatusCode::FORBIDDEN,
            [(axum::http::header::RETRY_AFTER, retry_after_secs.to_string())],
            Json(json!({"detail": "Temporarily blocked due to abusive traffic; retry later"})),
        )
            .into_response(),
    }
}

/// Opt-in access log (`LOG_REQUESTS=true`), one line per request.
async fn access_log_mw(State(state): State<Arc<AppState>>, req: Request, next: Next) -> Response {
    if !state.config.log_requests {
        return next.run(req).await;
    }
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let started = Instant::now();
    let response = next.run(req).await;
    eprintln!(
        "{} {} {} {}ms",
        method,
        path,
        response.status().as_u16(),
        started.elapsed().as_millis()
    );
    response
}

/// Panic isolation: log the panic payload server-side and return the
/// same sanitized 500 shape as the rest of the API instead of dropping
/// the connection. The process keeps serving other requests.
fn panic_response(payload: Box<dyn std::any::Any + Send + 'static>) -> Response {
    let detail = if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    };
    eprintln!("jyotish-api handler panic: {detail}");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"detail": "Internal error (Panic)"})),
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// Shared handler plumbing
// ---------------------------------------------------------------------------

type ApiResult = Result<Json<Value>, ApiError>;

/// Map axum's JSON extractor rejection: body-size cap -> 413 (hosted
/// FastAPI shape), all other malformed JSON -> 422 validation.
fn json_rejection(e: axum::extract::rejection::JsonRejection) -> ApiError {
    if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
        ApiError::payload_too_large("Request body capped at 1MB")
    } else {
        ApiError::validation(format!("invalid JSON body: {e}"))
    }
}

fn query_rejection(e: axum::extract::rejection::QueryRejection) -> ApiError {
    ApiError::validation(format!("invalid query parameters: {e}"))
}

fn profile_and_eph(
    state: &AppState,
    req: &Value,
) -> Result<crate::config::SwissEphemeris, ApiError> {
    let profile = service::parse_profile(req.get("profile"))?;
    crate::config::ephemeris_for_profile(&state.config, &profile)
}

async fn run_blocking<T, F>(f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, ApiError> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| crate::error::internal_err("JoinError", &e.to_string()))?
}

macro_rules! birth_handler {
    ($name:ident, $service_fn:ident, $ephemeris:expr) => {
        async fn $name(
            State(state): State<Arc<AppState>>,
            req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
        ) -> ApiResult {
            // Hosted parity: malformed JSON is a 422 validation detail,
            // not axum's default plain-text 400.
            let Json(req) =
                req.map_err(json_rejection)?;
            let out = run_blocking(move || {
                let eph = ($ephemeris)(&state, &req)?;
                service::$service_fn(&eph, &req)
            })
            .await?;
            Ok(Json(out))
        }
    };
}

// Profile-driven handlers.
// `chart/full` is hand-written (not via `birth_handler!`) so it can use
// the hosted-parity result cache; see `ChartCache`.
fn chart_json_response(payload: axum::body::Bytes) -> Response {
    (
        StatusCode::OK,
        [(
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderValue::from_static("application/json"),
        )],
        axum::body::Body::from(payload),
    )
        .into_response()
}

async fn chart_full_h(
    State(state): State<Arc<AppState>>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(req) = req.map_err(json_rejection)?;
    if wants_transits(&req) {
        let out = run_blocking(move || {
            let eph = profile_and_eph(&state, &req)?;
            service::chart_full(&eph, &req)
        })
        .await?;
        return Ok(Json(out).into_response());
    }
    let modules = req.get("modules").cloned().unwrap_or(Value::Null);
    let key = chart_cache_key(&req, &modules);
    if let Some(hit) = state
        .chart_cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&key)
    {
        return Ok(chart_json_response(hit));
    }
    let state_bg = Arc::clone(&state);
    let bytes = run_blocking(move || {
        let eph = profile_and_eph(&state_bg, &req)?;
        let result = service::chart_full(&eph, &req)?;
        let raw = serde_json::to_vec(&result)
            .map_err(|e| crate::error::internal_err("SerializationError", &e.to_string()))?;
        Ok(axum::body::Bytes::from(raw))
    })
    .await?;
    state
        .chart_cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .put(key, bytes.clone());
    Ok(chart_json_response(bytes))
}

fn parse_ddmmyyyy(date: &str) -> Option<(i32, u32, u32)> {
    let parts: Vec<&str> = date.split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let d: u32 = parts[0].trim().parse().ok()?;
    let m: u32 = parts[1].trim().parse().ok()?;
    let y: i32 = parts[2].trim().parse().ok()?;
    Some((y, m, d))
}

/// Normalize web-compatibility birth payloads (wrap flat birth objects in
/// `birth_data`, move `profile` outward). Timezone auto-lookup is opt-in
/// via `allow_auto_tz`; when used it is date-aware and never silently
/// falls back to IST. Hosted-parity routes pass `false` so a missing
/// timezone produces the hosted 422 validation error.
fn normalize_web_birth_payload(req: &Value, allow_auto_tz: bool) -> Result<Value, ApiError> {
    let wrapped = if req.get("birth_data").is_some() {
        req.clone()
    } else {
        let mut outer = Map::new();
        outer.insert("birth_data".to_string(), req.clone());
        if let Some(p) = req.get("profile") {
            outer.insert("profile".to_string(), p.clone());
        }
        Value::Object(outer)
    };
    let mut wrapped = wrapped;
    if let Some(bd) = wrapped.get_mut("birth_data").and_then(Value::as_object_mut) {
        let has_tz = bd.get("timezone_offset_hours").and_then(Value::as_f64).is_some()
            || bd.get("timezone").and_then(Value::as_f64).is_some();
        if allow_auto_tz && !has_tz {
            if let (Some(lat), Some(lon)) = (
                bd.get("lat").and_then(Value::as_f64),
                bd.get("lon").and_then(Value::as_f64),
            ) {
                if let Some(date) = bd.get("date").and_then(Value::as_str) {
                    if let Some((y, m, d)) = parse_ddmmyyyy(date) {
                        let tz = crate::photon::timezone_offset_hours_for_date(lon, lat, y, m, d)
                            .ok_or_else(|| {
                                ApiError::validation(
                                    "timezone_offset_hours is required (could not resolve timezone from coordinates)",
                                )
                            })?;
                        bd.insert("timezone_offset_hours".to_string(), json!(tz));
                    }
                }
            }
        }
    }
    Ok(wrapped)
}

async fn match_web_h(
    State(state): State<Arc<AppState>>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(mut raw_req) = req.map_err(json_rejection)?;
    if let Some(obj) = raw_req.as_object_mut() {
        for side in ["boy", "girl"] {
            if let Some(val) = obj.get(side).cloned() {
                let is_birth_side = val.as_object().is_some_and(|o| {
                    o.contains_key("birth_data")
                        || o.contains_key("date")
                        || o.contains_key("time")
                });
                if is_birth_side {
                    let norm = normalize_web_birth_payload(&val, false)?;
                    obj.insert(side.to_string(), norm);
                }
            }
        }
    }
    let out = run_blocking(move || {
        let eph = ephemeris_lahiri(&state.config);
        service::compatibility_handler(&eph, &raw_req)
    })
    .await?;
    Ok(Json(out).into_response())
}

async fn interpret_h(
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(raw_req) = req.map_err(json_rejection)?;
    let out = service::interpret_handler(&raw_req)?;
    Ok(Json(out).into_response())
}

/// Build a D1 divisional block from a completed chart payload (the
/// hosted chart payload only stores D2..D150 in `divisional_charts`);
/// used by `/calculate_chart` for its legacy `chart_data` field.
fn synthesize_d1_from_complete(obj: &Map<String, Value>) -> Value {
    let Some(asc) = obj.get("ascendant").and_then(Value::as_object) else {
        return Value::Null;
    };
    let planets: Vec<Value> = obj
        .get("planetary_table")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    let o = r.as_object()?;
                    Some(json!({
                        "name": o.get("name").cloned().unwrap_or(Value::Null),
                        "sign": o.get("sign").cloned().unwrap_or(Value::Null),
                        "sign_degree": o.get("sign_degree").cloned().unwrap_or(Value::Null),
                        "full_degree": o.get("full_degree").cloned().unwrap_or(Value::Null),
                        "deg_in_sign": o.get("sign_degree").cloned().unwrap_or(Value::Null),
                        "house": o.get("house").cloned().unwrap_or(Value::Null),
                    }))
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "lagna": {
            "sign": asc.get("sign").cloned().unwrap_or(Value::Null),
            "sign_degree": asc.get("sign_degree").cloned().unwrap_or(Value::Null),
            "longitude_deg": asc.get("degree").cloned().unwrap_or(Value::Null),
        },
        "planets": planets,
    })
}

async fn calculate_chart_h(
    State(state): State<Arc<AppState>>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(raw_req) = req.map_err(json_rejection)?;
    let req = normalize_web_birth_payload(&raw_req, true)?;
    let out = run_blocking(move || {
        let eph = profile_and_eph(&state, &req)?;
        let mut result = service::chart_complete(&eph, &req)?;
        if let Some(obj) = result.as_object_mut() {
            let d1 = obj
                .get("divisional_charts")
                .and_then(|d| d.get("D1"))
                .cloned()
                .filter(|v| !v.is_null())
                .unwrap_or_else(|| synthesize_d1_from_complete(obj));
            let d9 = obj
                .get("divisional_charts")
                .and_then(|d| d.get("D9"))
                .cloned()
                .unwrap_or(Value::Null);
            let moon = obj.get("moon").cloned().unwrap_or(Value::Null);
            if let Some(loc) = obj.get("location").and_then(Value::as_object).cloned() {
                if let Some(city) = loc.get("city").cloned() {
                    obj.insert("city".into(), city);
                }
                if let Some(lat) = loc.get("lat").cloned() {
                    obj.insert("latitude".into(), lat);
                }
                if let Some(lon) = loc.get("lon").cloned() {
                    obj.insert("longitude".into(), lon);
                }
            }
            obj.insert("chart_data".into(), d1);
            obj.insert("navamsa_chart".into(), d9);
            obj.insert("moon_intelligence".into(), moon);
        }
        Ok(result)
    })
    .await?;
    Ok(Json(out).into_response())
}

birth_handler!(
    chart_complete_h,
    chart_complete,
    |s: &AppState, r: &Value| { profile_and_eph(s, r) }
);
birth_handler!(chart_rasi_h, chart_rasi, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(dasha_h, dasha_periods, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(annual_dasha_h, annual_dasha, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(tajaka_h, tajaka_handler, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(strength_h, strength_handler, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
async fn calendar_h(
    State(state): State<Arc<AppState>>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(mut raw_req) = req.map_err(json_rejection)?;
    if let Some(obj) = raw_req.as_object_mut() {
        let has_tz = obj.get("timezone_offset_hours").and_then(Value::as_f64).is_some()
            || obj.get("timezone").and_then(Value::as_f64).is_some();
        if !has_tz {
            if let (Some(lat), Some(lon)) = (
                obj.get("lat").and_then(Value::as_f64),
                obj.get("lon").and_then(Value::as_f64),
            ) {
                if let (Some(y), Some(m)) = (
                    obj.get("year").and_then(Value::as_i64).and_then(|v| i32::try_from(v).ok()),
                    obj.get("month").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()),
                ) {
                    if let Some(tz) = crate::photon::timezone_offset_hours_for_date(lon, lat, y, m, 15) {
                        obj.insert("timezone_offset_hours".to_string(), json!(tz));
                    }
                }
            }
        }
    }
    let out = run_blocking(move || {
        let eph = ephemeris_lahiri(&state.config);
        service::calendar_month(&eph, &raw_req)
    })
    .await?;
    Ok(Json(out).into_response())
}

async fn transits_h(
    State(state): State<Arc<AppState>>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(raw_req) = req.map_err(json_rejection)?;
    let req = normalize_web_birth_payload(&raw_req, false)?;
    let out = run_blocking(move || {
        let eph = profile_and_eph(&state, &req)?;
        service::transits_at(&eph, &req)
    })
    .await?;
    Ok(Json(out).into_response())
}
birth_handler!(sphutas_h, sphutas_block, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(doshas_h, doshas_block, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(argala_h, argala_block, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(yogas_h, yogas_block, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(longevity_h, longevity_block, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});
birth_handler!(bhava_h, bhava_chalit, |s: &AppState, r: &Value| {
    profile_and_eph(s, r)
});

// No-profile handlers (hosted contracts force Lahiri): panchanga,
// muhurta, eclipse (stub), match.
birth_handler!(panchanga_h, panchanga_at, |s: &AppState,
                                           _r: &Value|
 -> Result<
    crate::config::SwissEphemeris,
    ApiError,
> {
    Ok(ephemeris_lahiri(&s.config))
});
birth_handler!(muhurta_h, muhurta_at, |s: &AppState,
                                       _r: &Value|
 -> Result<
    crate::config::SwissEphemeris,
    ApiError,
> { Ok(ephemeris_lahiri(&s.config)) });
birth_handler!(muhurtha_evaluate_h, muhurtha_evaluate, |s: &AppState,
                                                        _r: &Value|
 -> Result<
    crate::config::SwissEphemeris,
    ApiError,
> {
    Ok(ephemeris_lahiri(&s.config))
});
birth_handler!(eclipse_h, eclipse_handler, |s: &AppState,
                                            _r: &Value|
 -> Result<
    crate::config::SwissEphemeris,
    ApiError,
> {
    Ok(ephemeris_lahiri(&s.config))
});

// Extension endpoints (`/api/v1/ext/...`): beyond hosted parity.
macro_rules! ext_handler {
    ($name:ident, $f:path) => {
        async fn $name(
            State(state): State<Arc<AppState>>,
            req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
        ) -> ApiResult {
            let Json(req) =
                req.map_err(json_rejection)?;
            let out = run_blocking(move || $f(&state.config, &req)).await?;
            Ok(Json(out))
        }
    };
}

macro_rules! ext_pure {
    ($name:ident, $f:path) => {
        async fn $name(
            req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
        ) -> ApiResult {
            let Json(req) =
                req.map_err(json_rejection)?;
            Ok(Json($f(&req)?))
        }
    };
}

ext_handler!(ext_exact_rise_set_h, crate::ext::exact_rise_set);
ext_handler!(ext_sign_entries_h, crate::ext::sign_entries);
ext_handler!(ext_panchanga_windows_h, crate::ext::panchanga_windows);
ext_pure!(ext_nakshatra_pada_h, crate::ext::nakshatra_pada_ext);
ext_handler!(ext_vratha_observances_h, crate::ext::vratha_observances);
ext_handler!(ext_vratha_festivals_h, crate::ext::vratha_festivals);
ext_handler!(
    ext_vratha_tithi_pravesha_h,
    crate::ext::vratha_tithi_pravesha
);
ext_handler!(
    ext_vratha_nakshatra_dates_h,
    crate::ext::vratha_nakshatra_dates
);
ext_handler!(ext_vratha_sankalpa_h, crate::ext::vratha_sankalpa);
ext_handler!(ext_vratha_conjunctions_h, crate::ext::vratha_conjunctions);
ext_handler!(ext_pancha_pakshi_h, crate::ext::pancha_pakshi);
ext_handler!(ext_surya_positions_h, crate::ext::surya_positions);
ext_handler!(ext_surya_panchanga_h, crate::ext::surya_panchanga);
ext_handler!(ext_bhava_spans_h, crate::ext::chart_bhava_spans);
ext_handler!(ext_graha_arudhas_h, crate::ext::chart_graha_arudhas);
ext_handler!(ext_stronger_rasi_h, crate::ext::chart_stronger_rasi);
ext_handler!(ext_arudha_varga_h, crate::ext::chart_arudha_varga);
ext_handler!(
    ext_ashtakavarga_options_h,
    crate::ext::chart_ashtakavarga_options
);
ext_handler!(ext_dasha_applicability_h, crate::ext::dasha_applicability);
ext_handler!(ext_sudarsana_h, crate::ext::dasha_sudarsana);
ext_handler!(ext_sphuta_exact_h, crate::ext::sphuta_exact);
ext_handler!(ext_upagrahas_exact_h, crate::ext::upagrahas_exact);
ext_handler!(ext_gulika_exact_h, crate::ext::gulika_exact);
ext_handler!(ext_yogas_classical_h, crate::ext::yogas_classical);
ext_handler!(ext_yogas_raja_h, crate::ext::yogas_raja);
ext_handler!(ext_eclipse_magnitude_h, crate::ext::eclipse_magnitude);
ext_pure!(ext_khanda_ahargana_h, crate::ext::khanda_ahargana);

#[derive(Debug, Deserialize)]
struct VargaQuery {
    division: Option<String>,
    method: Option<i32>,
    chart_method: Option<i32>,
    base_rasi: Option<usize>,
    count_from_end_of_sign: Option<bool>,
}

async fn chart_varga_h(
    State(state): State<Arc<AppState>>,
    q: Result<Query<VargaQuery>, axum::extract::rejection::QueryRejection>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> ApiResult {
    let Query(q) = q.map_err(query_rejection)?;
    let Json(mut req) = req.map_err(json_rejection)?;
    let VargaQuery {
        division,
        method,
        chart_method,
        base_rasi,
        count_from_end_of_sign,
    } = q;
    if let Some(obj) = req.as_object_mut() {
        if let Some(m) = method {
            obj.insert("method".into(), json!(m));
        }
        if let Some(m) = chart_method {
            obj.insert("chart_method".into(), json!(m));
        }
        if let Some(b) = base_rasi {
            obj.insert("base_rasi".into(), json!(b));
        }
        if let Some(c) = count_from_end_of_sign {
            obj.insert("count_from_end_of_sign".into(), json!(c));
        }
    }
    let division = division.unwrap_or_else(|| "D10".to_string());
    let out = run_blocking(move || {
        let eph = profile_and_eph(&state, &req)?;
        service::chart_varga(&eph, &req, &division)
    })
    .await?;
    Ok(Json(out))
}

// ---------------------------------------------------------------------------
// Info endpoints
// ---------------------------------------------------------------------------

async fn root_h(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "status": "online",
        "engine": "vedic-jyotish (Rust PyJHora-compatible engine)",
        "version": VERSION,
        "rest": "/api/v1/capabilities",
        "health": "/healthz",
        "ready": "/readyz",
        "mcp": "/mcp/ (HTTP plain JSON-RPC; see GET /mcp/) and stdio (binary `mcp` argument)",
        "port": state.config.port,
    }))
}

/// Liveness: the process is up and serving. Never touches the disk or
/// the ephemeris backend.
async fn healthz_h() -> Json<Value> {
    Json(json!({"status": "ok", "version": VERSION}))
}

/// Readiness: an explicitly configured ephemeris directory must exist;
/// an unset path is reported as the Moshier fallback (still ready, but
/// not parity-grade). Avoids a computation on every probe.
async fn readyz_h(State(state): State<Arc<AppState>>) -> (StatusCode, Json<Value>) {
    match &state.config.ephe_path {
        Some(path) if path.is_dir() => (
            StatusCode::OK,
            Json(json!({
                "status": "ready",
                "ephemeris": "files",
                "path": path.display().to_string(),
                "version": VERSION,
            })),
        ),
        Some(path) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "not_ready",
                "reason": "ephemeris directory missing",
                "path": path.display().to_string(),
                "version": VERSION,
            })),
        ),
        None => (
            StatusCode::OK,
            Json(json!({
                "status": "ready",
                "ephemeris": "moshier-fallback",
                "version": VERSION,
            })),
        ),
    }
}

fn implemented_entry(key: &str, api: &str, notes: &str) -> Value {
    json!({"key": key, "status": "implemented", "api": api, "notes": notes})
}

pub fn capabilities_value(config: &Config) -> Value {
    json!({
        "engine": "vedic-jyotish (Rust PyJHora-compatible engine)",
        "version": VERSION,
        "auth": {
            "api_key_gate_enabled": config.api_key_gate,
            "header": "x-api-key",
            "env": ["API_KEYS (comma list)", "REQUIRE_API_KEY + API_SECRET_KEY (hosted parity)"],
            "exempt_paths": ["/", "/api/v1/capabilities"],
            "note": "When the gate is enabled, non-exempt routes (including POST /mcp/) require a valid x-api-key and return 401 {detail} otherwise; unset/empty env = open.",
        },
        "security": [
            "Chart endpoints are the hosted service core re-exported over REST (stdio MCP in `mcp` mode), plus deterministic interpretation and extension endpoints.",
            "Request body capped at 1MB; simplified per-IP tiered rate limits apply with hosted 5-strikes/10-min -> 403 block (expensive chart endpoints capped tighter: chart/full|rashi|varga|tajaka 20/min, chart/dasha|match 30/min, search_city|calculate_transits|chart/eclipse(+s)|chart/panchanga|chart/muhurta|mcp 60/min; all other routes — chart/bhava-chalit, chart/annual-dasha, chart/strength, chart/sphutas, chart/doshas, chart/argala, chart/yogas, chart/longevity, samples — fall in the default tier, 120/min via RATE_LIMIT_PER_MIN).",
            "CORS allows any origin unless FRONTEND_URL is set (single allowed origin, hosted pattern). API-key gate is off by default (open); set API_KEYS (comma list) or hosted REQUIRE_API_KEY=true + API_SECRET_KEY to require the x-api-key header on non-exempt routes (exempt: / and /api/v1/capabilities; /mcp/ is gated, as hosted).",
            "Rate-limit identity is the socket peer address; X-Forwarded-For / X-Real-IP are honored only when TRUSTED_PROXY=true (set it only behind a proxy you control that sanitizes those headers), so client-supplied forwarding headers cannot spoof buckets by default.",
            "Fair use: free public calculation service for personal/educational use; do not present dosha/longevity flags as verdicts.",
        ],
        "extension_endpoints": [
            "/api/v1/ext/panchanga/exact-rise-set",
            "/api/v1/ext/panchanga/sign-entries",
            "/api/v1/ext/panchanga/windows",
            "/api/v1/ext/panchanga/nakshatra-pada",
            "/api/v1/ext/vratha/observances",
            "/api/v1/ext/vratha/festivals",
            "/api/v1/ext/vratha/tithi-pravesha",
            "/api/v1/ext/vratha/nakshatra-dates",
            "/api/v1/ext/vratha/sankalpa-mantra",
            "/api/v1/ext/vratha/conjunctions",
            "/api/v1/ext/pancha-pakshi",
            "/api/v1/ext/surya-siddhanta/positions",
            "/api/v1/ext/surya-siddhanta/panchanga",
            "/api/v1/ext/chart/bhava-spans",
            "/api/v1/ext/chart/graha-arudhas",
            "/api/v1/ext/chart/stronger-rasi",
            "/api/v1/ext/chart/arudha-varga",
            "/api/v1/ext/chart/ashtakavarga-options",
            "/api/v1/ext/dasha/applicability",
            "/api/v1/ext/dasha/sudarsana",
            "/api/v1/ext/sphuta/exact",
            "/api/v1/ext/sphuta/upagrahas-exact",
            "/api/v1/ext/sphuta/gulika-exact",
            "/api/v1/ext/yogas/classical",
            "/api/v1/ext/yogas/raja",
            "/api/v1/ext/eclipse/magnitude",
            "/api/v1/ext/khanda/ahargana"
        ],
        "extension_mcp_tools": {
            "count": 27,
            "names": [
                "get_exact_rise_set", "get_sign_entries", "get_panchanga_windows",
                "get_nakshatra_pada", "get_vratha_observances", "get_vratha_festivals",
                "get_tithi_pravesha", "get_nakshatra_dates", "get_sankalpa_mantra",
                "get_conjunctions", "get_pancha_pakshi", "get_surya_siddhanta_positions",
                "get_surya_siddhanta_panchanga", "get_bhava_spans", "get_graha_arudhas",
                "get_stronger_rasi", "get_arudha_varga", "get_ashtakavarga_options",
                "get_dasha_applicability", "get_sudarsana", "get_exact_sphutas",
                "get_upagrahas_exact", "get_gulika_exact", "get_classical_yogas",
                "get_raja_yogas", "get_eclipse_magnitude", "get_khanda_ahargana"
            ]
        },
        "extension_note": "beyond hosted parity; see docs/API.md",
        "implemented": [
            implemented_entry("birth_chart_core", "/api/v1/chart/full, /api/v1/chart/rasi, /api/v1/chart/varga",
                "Sidereal longitudes via Swiss Ephemeris, whole-sign houses, D1-D60 (ALL_VARGAS) with lagna degrees per varga; ashtakavarga (jyotish-chart); upagrahas Maandi/Gulika via jyotish-sphuta (exact Swiss rise/set tier when the concrete backend is available, else the generic day/night route; entries omitted only when no route yields a value); jaimini arudhas + varnada lagnas (V1-V12) + HL/GL/SL/IL/BL/VL/PP/BBL/AL/UL/VaL special lagnas (BBL follows the instance node mode; hosted drik always uses the true node, so Mean-profile BBL differs by ~0.6-0.8deg). Ascendant is the exact Swiss houses_ex('P') ascendant under the profile's ayanamsa (same frame as the planets). Profile ayanamsas include Lahiri, Raman, KP, Yukteshwar, TrueChitra, TruePushya, Fagan, Tropical, SuryaSiddhanta and SsCitra; True-Lahiri is an alias of TrueChitra (PyJHora TRUE_LAHIRI = SIDM_TRUE_CITRA)."),
            implemented_entry("complete_chart", "/api/v1/chart/complete",
                "Canonical web/desktop/skill aggregate: core chart + rich panchanga + strength + doshas + yogas + sphutas + bhava-chalit + Chara dasha + Moon block in one JSON. Schema marker: vedic-jyotish/chart-complete/1."),
            implemented_entry("muhurtha_verdict", "/api/v1/chart/muhurtha/evaluate, /api/v1/muhurtha/evaluate, /calculate_muhurtha",
                "Electional verdict from the pure jyotish-muhurta engine: score/quality, Tarabala, Chandrabala, Disha Shoola, positive/negative factors and recommendation. Uses the same rise_set_mode as panchanga (default hindu for PyJHora/JHora parity; apparent for civil upper-limb sunrise)."),
            implemented_entry("vimshottari_dasha", "/api/v1/chart/dasha",
                "Vimshottari (+Tribhagi) mahadasha/antardasha/pratyantardasha (level 1-3) and the jyotish-dashas graha dispatcher for the other graha systems. profile.dasha_year is applied to Vimshottari and graha systems via DashaYearMode (Sidereal365.256363004 default, Savana360, Tropical365.2422, MeanSidereal365.256364, Lunar354.36707); omitted level defaults to 3 (maha/antar/pratyantar), and depth>3 is rejected 422. profile.dasha_start=birth (default) clamps starts to birth; pre_birth retains theoretical starts. engine_balance_raw preserves hosted tuple/int shapes; generic system names use hosted module basenames."),
            implemented_entry("panchanga", "/api/v1/chart/panchanga",
                "Tithi, nakshatra, yoga, karana (raw + named), sunrise/sunset, Abhijit, vara, moonrise/moonset, lunar month, samvatsara, kaala windows, durmuhurtam, shubha hora (jyotish-panchanga extended), Gauri Choghadiya (16 segments) and North Indian Choghadiya ({convention,day[8],night[8],current}; per-limb *_error fields when unavailable, e.g. polar)."),
            implemented_entry("muhurta", "/api/v1/chart/muhurta",
                "Panchanga block plus amrit_kaalam windows and task echo (election itself remains the caller's engine)."),
            implemented_entry("transits", "/calculate_transits",
                "Transit signs/degrees with houses from natal Lagna and Moon; Sade Sati phase label. Also embedded in chart/full when the transits module is requested."),
            implemented_entry("compatibility", "/api/v1/match/compatibility",
                "North (Ashtakoota scores) and South (porutham match flags) via jyotish-match. Confirm boy/girl mapping with the user first."),
            implemented_entry("sphutas_doshas_argala", "/api/v1/chart/sphutas, /api/v1/chart/doshas, /api/v1/chart/argala",
                "Sphuta points, dosha flags, Jaimini argala/virodhargala via jyotish-sphuta. Argala returns engine-correct planet names for multi-planet signs (hosted tokenizer drops some)."),
            implemented_entry("yogas", "/api/v1/chart/yogas",
                "Ava-Saha (yogi/avayogi/sahayogi) structured info + jyotish-yogas classical catalogue subset (not the full PyJHora catalogue)."),
            implemented_entry("bhava_chalit", "/api/v1/chart/bhava-chalit",
                "Bhava-madhya spans (KN Rao method 1 via jyotish-chart) with planets per bhava. Natal chart/full remain whole-sign."),
            implemented_entry("longevity_classification", "/api/v1/chart/longevity",
                "PyJHora longevity classification (Alpayu/Madhyayu/Poornayu + Balarishta/Alpayu/Madhyayu checks) via jyotish-longevity, as calculation data only."),
            implemented_entry("strengths", "/api/v1/chart/strength",
                "Shadbala components/totals, Bhava bala, vimshopaka shadvarga/saptavarga/dasavarga ({amsa_name,group,score} per planet, as hosted), pancha/dwadhasa vargeeya bala, harsha bala, bhava drishti bala and planet aspect relationship table via jyotish-strengths (best-effort per limb like hosted)."),
            implemented_entry("advanced_dashas", "/api/v1/chart/dasha, /api/v1/chart/annual-dasha",
                "Rasi dashas (Narayana, Sudasa, Drig, Shoola, Kalachakra, Chara, kendradi family, Varnada, Chakra, ...) via jyotish-rasi-dashas at_place (lagna from the chart ascendant), Sudarsana Chakra as a dasha system (engine_raw rows, as hosted), and annual Mudda/Patyayini/Varsha Narayana/Varsha Vimsottari dashas via jyotish-annual at_place. profile.dasha_year is not threaded into the rasi/annual crates in this release (documented limitation); Vimshottari and graha systems honor it."),
            implemented_entry("tajaka", "/api/v1/chart/tajaka",
                "Tajaka annual (varsha-pravesh) chart via jyotish-tajaka at_place: annual lagna, planets, lord of the year (incl. the KeyError:8-class lord_of_the_year_error case), muntha, pravesh dates and yogas_detected service-view. Sahams computed direct (hosted Python service returns {} due to wrapper arity bug); values match direct saham.py oracle ≤0.002deg — see parity/tajaka_api_vectors.json."),
            implemented_entry("eclipse", "/api/v1/chart/eclipse, /api/v1/chart/eclipses",
                "Exact Swiss eclipse search via jyotish-eclipse: next/previous solar (local to place) or lunar (global) eclipse with subtype and start/maximum/end contacts, plus all eclipses in a year. Lunar maximum is the true peak (hosted's is null due to its bogus-tuple filter). Magnitude is filled as an additive extension from the ephem attr APIs: local solar magnitude = IMCCE attr[0] with magnitude_nasa = attr[8]; lunar magnitude = umbral attr[0] with magnitude_penumbral = attr[1]. Global solar has no C attr array and stays null (hosted returns no magnitude at all)."),
            implemented_entry("samples", "/api/v1/samples, /api/v1/samples/{name}",
                "Ready-to-POST sample request JSON from the configured samples dir (empty when absent)."),
            implemented_entry("place_search", "/search_city",
                "Photon (OpenStreetMap) place search with the hosted response shape (name/city/state/country/label/lat/lon/timezone_offset_hours). PHOTON_URL overrides the endpoint; queries leave the server to Photon. The skill contract still prefers an explicit user-provided UTC offset."),
            implemented_entry("mcp", "POST /mcp/ (HTTP), stdio (binary `mcp` mode)",
                "Hand-rolled JSON-RPC MCP sharing one pure core over both transports, with tools backed by the implemented endpoints (see tools/list). HTTP is plain request/response JSON-RPC 2.0 (no SSE streaming, no session ids; notifications -> 202 empty) — a simplification vs hosted FastMCP streamable HTTP. /mcp/ is rate-limited at 60/min (hosted tier); 5 over-limit strikes in 10 minutes return 403 for 10 minutes."),
        ],
        "planned": [],
        "profiles": {
            "ayanamsa": ["Lahiri", "Raman", "KP", "Yukteshwar", "TrueChitra", "TruePushya", "Fagan", "Tropical", "SuryaSiddhanta", "SsCitra", "True-Lahiri (alias of TrueChitra)", "Ushashashi", "SuryaSiddhanta-Msun", "Aryabhata", "Aryabhata-Msun", "SS-Revati", "TrueRevati", "TrueMula", "KP-Senthil"],
            "node_type": ["Mean", "True"],
            "house_system": ["WholeSign"],
            "dasha_year": ["Sidereal365.256363004", "Savana360", "Tropical365.2422", "MeanSidereal365.256364", "Lunar354.36707"],
            "dasha_start": ["birth", "pre_birth"],
        },
        "ephemeris": {
            "backend": "SwissEphemeris (sweph-sys), sidereal longitudes, mean/true node per profile node_type",
            "ephe_path": config.ephe_path.as_ref().map(|p| p.display().to_string()),
            "note": if config.ephe_path.is_some() {
                "EPHE_PATH/default PyJHora .se1 directory configured."
            } else {
                "No .se1 directory configured; Swiss Ephemeris default path (silent Moshier fallback) applies."
            },
        },
    })
}

async fn capabilities_h(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(capabilities_value(&state.config))
}

// ---------------------------------------------------------------------------
// HTTP MCP transport (`POST /mcp/`, `GET /mcp/` info)
//
// Plain JSON-RPC 2.0 request/response over HTTP, sharing the pure core
// `crate::mcp::handle_mcp_request` with the stdio transport. Documented
// simplifications vs hosted FastMCP streamable HTTP: no SSE streaming,
// no session ids / resumability, no protocol-version negotiation beyond
// echoing ours in `initialize`. Notifications (no `id`) -> 202 empty.
// Protocol errors are JSON-RPC error objects in a 200 body (never HTTP
// 500); a malformed JSON body is the one exception -> 422 `{detail}`,
// consistent with REST. Rate limited in the dasha tier (30/min, see
// `RateLimiter::limit_for`).
// ---------------------------------------------------------------------------

async fn mcp_post_h(
    State(state): State<Arc<AppState>>,
    req: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(req) = req.map_err(json_rejection)?;
    match run_blocking(move || Ok(crate::mcp::handle_mcp_request(&req, &state.config))).await? {
        Some(resp) => Ok((StatusCode::OK, Json(resp)).into_response()),
        None => Ok(StatusCode::ACCEPTED.into_response()),
    }
}

async fn mcp_get_h() -> Json<Value> {
    let tool_count = crate::mcp::tool_defs()
        .as_array()
        .map(|a| a.len())
        .unwrap_or(0);
    Json(json!({
        "status": "online",
        "transport": "http",
        "endpoint": "POST /mcp/",
        "protocol": "JSON-RPC 2.0 request/response (application/json)",
        "tools": tool_count,
        "serverInfo": {"name": "jyotish-api", "version": VERSION},
        "note": "Simplification vs hosted FastMCP streamable HTTP: no SSE streaming and no session ids; notifications return 202 with an empty body. The same core is served over stdio (binary `mcp` mode).",
    }))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    #[serde(alias = "query")]
    q: Option<String>,
    #[allow(dead_code)]
    limit: Option<i64>,
}

async fn search_city_h(
    q: Result<Query<SearchQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    let Query(q) = q.map_err(query_rejection)?;
    let query = q.q.unwrap_or_default();
    if query.trim().chars().count() < 2 {
        // Hosted REST enforces `Query(min_length=2)` -> 422.
        return Err(ApiError::validation("q is required (min_length=2)"));
    }
    let limit = q.limit.unwrap_or(5).clamp(1, 10) as usize;
    match tokio::task::spawn_blocking(move || crate::photon::search(&query, limit)).await {
        Ok(Ok(values)) => Ok(Json(Value::Array(values))),
        Ok(Err(message)) => Err(ApiError::upstream(message)),
        Err(e) => Err(crate::error::internal_err("JoinError", &e.to_string())),
    }
}

#[derive(Debug, Deserialize)]
struct EclipsesQuery {
    year: Option<i64>,
    lat: Option<f64>,
    lon: Option<f64>,
    timezone_offset_hours: Option<f64>,
    #[allow(dead_code)]
    place_name: Option<String>,
}

async fn eclipses_h(
    State(state): State<Arc<AppState>>,
    q: Result<Query<EclipsesQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Json<Value>, ApiError> {
    let Query(q) = q.map_err(query_rejection)?;
    let year = q
        .year
        .ok_or_else(|| ApiError::validation("year is required"))?;
    if !(1800..=2600).contains(&year) {
        return Err(ApiError::validation("year must be between 1800 and 2600"));
    }
    let lat = q
        .lat
        .ok_or_else(|| ApiError::validation("lat is required"))?;
    if !(-90.0..=90.0).contains(&lat) {
        return Err(ApiError::validation("lat must be between -90 and 90"));
    }
    let lon = q
        .lon
        .ok_or_else(|| ApiError::validation("lon is required"))?;
    if !(-180.0..=180.0).contains(&lon) {
        return Err(ApiError::validation("lon must be between -180 and 180"));
    }
    let tz = q
        .timezone_offset_hours
        .ok_or_else(|| ApiError::validation("timezone_offset_hours is required"))?;
    if !(-12.0..=14.0).contains(&tz) {
        return Err(ApiError::validation(
            "timezone_offset_hours must be between -12 and 14",
        ));
    }
    // Eclipse instants are ayanamsa/node invariant; the default
    // Lahiri/Mean backend is sufficient (crate docs).
    let out = run_blocking(move || {
        let eph = ephemeris_lahiri(&state.config);
        service::eclipses_in_year_handler(&eph, year as i32, lat, lon, tz)
    })
    .await?;
    Ok(Json(out))
}

// ---------------------------------------------------------------------------
// Samples
// ---------------------------------------------------------------------------

fn load_samples(dir: &std::path::Path) -> Map<String, Value> {
    let mut out = Map::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut paths: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        paths.sort();
        for path in paths {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(value) = serde_json::from_str::<Value>(&text) {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        out.insert(stem.to_string(), value);
                    }
                }
            }
        }
    }
    out
}

async fn samples_h(State(state): State<Arc<AppState>>) -> Json<Value> {
    Json(json!({
        "samples": Value::Object((*state.samples).clone()),
        "usage": "POST any sample body to its endpoint (see endpoint paths in capabilities). Names are file stems under the configured samples directory.",
    }))
}

async fn sample_one_h(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Result<Json<Value>, ApiError> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(ApiError::validation("invalid sample name"));
    }
    match state.samples.get(&name) {
        Some(v) => Ok(Json(v.clone())),
        None => {
            let mut available: Vec<&str> = state.samples.keys().map(|s| s.as_str()).collect();
            available.sort();
            Err(ApiError::NotFound(format!(
                "Unknown sample: {name}. Available: {available:?}"
            )))
        }
    }
}

// ---------------------------------------------------------------------------
// Router / serve
// ---------------------------------------------------------------------------

async fn not_found_h() -> (StatusCode, Json<Value>) {
    (StatusCode::NOT_FOUND, Json(json!({"detail": "Not Found"})))
}

pub fn build_router(config: Config) -> Router {
    let samples = Arc::new(load_samples(&config.samples_dir));
    let state = Arc::new(AppState {
        limiter: Arc::new(RateLimiter::with_tiers(
            config.rate_limit_per_min,
            config.rate_limit_tiers,
        )),
        chart_cache: Arc::new(Mutex::new(ChartCache::new())),
        samples,
        config,
    });
    let router = Router::new()
        .route("/", get(root_h))
        .route("/health", get(healthz_h))
        .route("/healthz", get(healthz_h))
        .route("/readyz", get(readyz_h))
        .route("/calculate_chart", post(calculate_chart_h))
        .route("/api/v1/capabilities", get(capabilities_h))
        .route("/api/v1/chart/full", post(chart_full_h))
        .route("/api/v1/chart/complete", post(chart_complete_h))
        .route("/api/v1/chart/rasi", post(chart_rasi_h))
        .route("/api/v1/chart/varga", post(chart_varga_h))
        .route("/api/v1/chart/bhava-chalit", post(bhava_h))
        .route("/api/v1/chart/dasha", post(dasha_h))
        .route("/api/v1/chart/annual-dasha", post(annual_dasha_h))
        .route("/api/v1/chart/tajaka", post(tajaka_h))
        .route("/api/v1/chart/eclipse", post(eclipse_h))
        .route("/api/v1/chart/eclipses", get(eclipses_h))
        .route("/api/v1/chart/panchanga", post(panchanga_h))
        .route("/api/v1/chart/calendar", post(calendar_h))
        .route("/calculate_calendar", post(calendar_h))
        .route("/api/v1/chart/muhurta", post(muhurta_h))
        .route("/api/v1/chart/muhurtha/evaluate", post(muhurtha_evaluate_h))
        .route("/api/v1/muhurtha/evaluate", post(muhurtha_evaluate_h))
        .route("/calculate_muhurtha", post(muhurtha_evaluate_h))
        .route("/api/v1/chart/strength", post(strength_h))
        .route("/api/v1/chart/sphutas", post(sphutas_h))
        .route("/api/v1/chart/doshas", post(doshas_h))
        .route("/api/v1/chart/argala", post(argala_h))
        .route("/api/v1/chart/yogas", post(yogas_h))
        .route("/api/v1/chart/longevity", post(longevity_h))
        .route("/api/v1/chart/interpret", post(interpret_h))
        .route("/calculate_transits", post(transits_h))
        .route("/api/v1/match/compatibility", post(match_web_h))
        .route("/search_city", get(search_city_h))
        .route(
            "/api/v1/ext/panchanga/exact-rise-set",
            post(ext_exact_rise_set_h),
        )
        .route(
            "/api/v1/ext/panchanga/sign-entries",
            post(ext_sign_entries_h),
        )
        .route(
            "/api/v1/ext/panchanga/windows",
            post(ext_panchanga_windows_h),
        )
        .route(
            "/api/v1/ext/panchanga/nakshatra-pada",
            post(ext_nakshatra_pada_h),
        )
        .route(
            "/api/v1/ext/vratha/observances",
            post(ext_vratha_observances_h),
        )
        .route("/api/v1/ext/vratha/festivals", post(ext_vratha_festivals_h))
        .route(
            "/api/v1/ext/vratha/tithi-pravesha",
            post(ext_vratha_tithi_pravesha_h),
        )
        .route(
            "/api/v1/ext/vratha/nakshatra-dates",
            post(ext_vratha_nakshatra_dates_h),
        )
        .route(
            "/api/v1/ext/vratha/sankalpa-mantra",
            post(ext_vratha_sankalpa_h),
        )
        .route(
            "/api/v1/ext/vratha/conjunctions",
            post(ext_vratha_conjunctions_h),
        )
        .route("/api/v1/ext/pancha-pakshi", post(ext_pancha_pakshi_h))
        .route(
            "/api/v1/ext/surya-siddhanta/positions",
            post(ext_surya_positions_h),
        )
        .route(
            "/api/v1/ext/surya-siddhanta/panchanga",
            post(ext_surya_panchanga_h),
        )
        .route("/api/v1/ext/chart/bhava-spans", post(ext_bhava_spans_h))
        .route("/api/v1/ext/chart/graha-arudhas", post(ext_graha_arudhas_h))
        .route("/api/v1/ext/chart/stronger-rasi", post(ext_stronger_rasi_h))
        .route("/api/v1/ext/chart/arudha-varga", post(ext_arudha_varga_h))
        .route(
            "/api/v1/ext/chart/ashtakavarga-options",
            post(ext_ashtakavarga_options_h),
        )
        .route(
            "/api/v1/ext/dasha/applicability",
            post(ext_dasha_applicability_h),
        )
        .route("/api/v1/ext/dasha/sudarsana", post(ext_sudarsana_h))
        .route("/api/v1/ext/sphuta/exact", post(ext_sphuta_exact_h))
        .route(
            "/api/v1/ext/sphuta/upagrahas-exact",
            post(ext_upagrahas_exact_h),
        )
        .route("/api/v1/ext/sphuta/gulika-exact", post(ext_gulika_exact_h))
        .route("/api/v1/ext/yogas/classical", post(ext_yogas_classical_h))
        .route("/api/v1/ext/yogas/raja", post(ext_yogas_raja_h))
        .route(
            "/api/v1/ext/eclipse/magnitude",
            post(ext_eclipse_magnitude_h),
        )
        .route("/api/v1/ext/khanda/ahargana", post(ext_khanda_ahargana_h))
        .route("/mcp", post(mcp_post_h))
        .route("/mcp/", get(mcp_get_h).post(mcp_post_h))
        .route("/api/v1/samples", get(samples_h))
        .route("/api/v1/samples/{name}", get(sample_one_h));
    #[cfg(test)]
    let router = router.route("/__panic", get(panic_test_h));
    router
        .fallback(not_found_h)
        .layer(DefaultBodyLimit::max(1_000_000))
        .layer({
            // Optional deployment CORS restriction (`FRONTEND_URL`,
            // hosted parity). Unset/empty keeps the open CORS default of
            // this release.
            let cors = CorsLayer::new()
                .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
                .allow_headers(tower_http::cors::Any);
            match std::env::var("FRONTEND_URL")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .and_then(|s| axum::http::HeaderValue::from_str(&s).ok())
            {
                Some(origin) => cors.allow_origin(origin),
                None => cors.allow_origin(tower_http::cors::Any),
            }
        })
        .layer(middleware::from_fn_with_state(state.clone(), rate_limit_mw))
        // Panic isolation: a handler panic becomes a logged JSON 500
        // instead of a dropped connection; the process keeps serving.
        .layer(CatchPanicLayer::custom(panic_response))
        .layer(middleware::from_fn_with_state(state.clone(), access_log_mw))
        // Outermost layer, like hosted `GZipMiddleware`: compress the
        // final response (including error bodies) when the client
        // advertises gzip and the body is large enough. `Fastest` keeps
        // a full chart response at ~2 ms of CPU instead of ~10 ms at the
        // default level, while still compressing JSON by roughly 10x.
        .layer(
            tower_http::compression::CompressionLayer::new()
                .gzip(true)
                .quality(tower_http::compression::CompressionLevel::Fastest),
        )
        .with_state(state)
}

/// Test-only route used to verify `CatchPanicLayer`; never compiled into
/// a release binary.
#[cfg(test)]
async fn panic_test_h() -> Json<Value> {
    panic!("intentional panic for CatchPanicLayer test")
}

pub async fn serve(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let port = config.port;
    let ephe_note = match &config.ephe_path {
        Some(p) => format!("ephe_path={}", p.display()),
        None => "ephe_path=<unset: C default/Moshier fallback>".to_string(),
    };
    let app = build_router(config);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    eprintln!("jyotish-api REST listening on http://0.0.0.0:{port} ({ephe_note})");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

/// Wait for Ctrl-C or SIGTERM, then stop accepting new connections and
/// drain in-flight requests. Container runtimes send SIGTERM; Ctrl-C is
/// for local runs.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    eprintln!("jyotish-api shutting down (draining in-flight requests)");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request as HttpRequest;
    use tower::ServiceExt;

    fn test_app() -> Router {
        build_router(Config::for_tests())
    }

    #[tokio::test]
    async fn root_health_ok() {
        let resp = test_app()
            .oneshot(HttpRequest::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn health_and_readiness_endpoints() {
        for uri in ["/healthz", "/readyz"] {
            let resp = test_app()
                .oneshot(HttpRequest::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "{uri}");
        }
        let body = axum::body::to_bytes(
            test_app()
                .oneshot(
                    HttpRequest::builder()
                        .uri("/readyz")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
                .into_body(),
            1024,
        )
        .await
        .unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["status"], "ready");
        assert_eq!(v["ephemeris"], "moshier-fallback");
    }

    #[tokio::test]
    async fn handler_panic_is_a_json_500_and_connection_is_not_dropped() {
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .uri("/__panic")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let body = axum::body::to_bytes(resp.into_body(), 1024).await.unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["detail"], "Internal error (Panic)");
    }

    #[test]
    fn health_paths_are_exempt_from_gate_and_rate_limit() {
        assert!(is_exempt_path("/healthz"));
        assert!(is_exempt_path("/readyz"));
        assert!(is_exempt_path("/api/v1/capabilities"));
        assert!(!is_exempt_path("/api/v1/chart/full"));
    }

    #[tokio::test]
    async fn unknown_route_is_404_json() {
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .uri("/nope")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn capabilities_contains_implemented_keys() {
        let value = capabilities_value(&Config::for_tests());
        let implemented = value["implemented"].as_array().unwrap();
        let keys: Vec<&str> = implemented
            .iter()
            .map(|e| e["key"].as_str().unwrap())
            .collect();
        for expected in [
            "birth_chart_core",
            "vimshottari_dasha",
            "panchanga",
            "transits",
            "compatibility",
            "sphutas_doshas_argala",
            "strengths",
            "advanced_dashas",
            "tajaka",
            "eclipse",
            "samples",
            "mcp",
        ] {
            assert!(
                keys.contains(&expected),
                "missing implemented key {expected}"
            );
        }
        // Every advertised feature is implemented; the planned list is empty.
        let planned = value["planned"].as_array().unwrap();
        assert!(
            planned.is_empty(),
            "unexpected planned entries: {planned:?}"
        );
        // True-node profiles are wired (no longer a limitation).
        let node_types = value["profiles"]["node_type"].as_array().unwrap();
        assert!(node_types.iter().any(|v| v == "True"));
        assert!(node_types.iter().any(|v| v == "Mean"));
        let ayanamsas = value["profiles"]["ayanamsa"].as_array().unwrap();
        for expected in ["Tropical", "SuryaSiddhanta", "SsCitra"] {
            assert!(
                ayanamsas.iter().any(|v| v == expected),
                "missing ayanamsa {expected}"
            );
        }
        let dasha_years = value["profiles"]["dasha_year"].as_array().unwrap();
        for expected in [
            "Sidereal365.256363004",
            "Savana360",
            "Tropical365.2422",
            "MeanSidereal365.256364",
            "Lunar354.36707",
        ] {
            assert!(
                dasha_years.iter().any(|v| v == expected),
                "missing dasha_year {expected}"
            );
        }
        let caps_text = value.to_string();
        assert!(
            !caps_text.contains("mean node only"),
            "capabilities still advertises the removed true-node limitation"
        );
        // Wave-3b docs-drift guard: no stale gate/gauri/upagraha text.
        for stale in [
            "no API-key gate",
            "Gauri/North choghadiya omitted",
            "choghadiya (North Indian)\"",
            "Maandi/Gulika not yet wired",
            "upagrahas Maandi/Gulika not yet",
            "Vimshopaka blocks omitted",
            "magnitude is null in this port",
            "dasha_year is echoed but not yet applied",
        ] {
            assert!(
                !caps_text.contains(stale),
                "capabilities still contains stale text: {stale:?}"
            );
        }
        for fresh in [
            "API_KEYS",
            "REQUIRE_API_KEY",
            "Gauri Choghadiya (16 segments)",
            "North Indian Choghadiya",
            "vimshopaka shadvarga/saptavarga/dasavarga",
            "upagrahas Maandi/Gulika via jyotish-sphuta",
            "default tier, 120/min",
            "chart/bhava-chalit",
            "chart/annual-dasha",
            "magnitude_nasa",
            "Savana360",
            "True-Lahiri is an alias of TrueChitra",
        ] {
            assert!(
                caps_text.contains(fresh),
                "capabilities missing current text: {fresh:?}"
            );
        }
    }

    async fn post_mcp(body: Value) -> (StatusCode, Vec<u8>) {
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/mcp/")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, bytes.to_vec())
    }

    #[tokio::test]
    async fn mcp_http_initialize_and_tools_list() {
        let (status, bytes) = post_mcp(json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}
        }))
        .await;
        assert_eq!(status, StatusCode::OK);
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["result"]["serverInfo"]["name"], "jyotish-api");

        let (status, bytes) = post_mcp(json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/list"
        }))
        .await;
        assert_eq!(status, StatusCode::OK);
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        let tools = v["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 49, "tools: {tools:?}");
        assert!(tools.iter().any(|t| t["name"] == "get_panchanga"));
    }

    #[tokio::test]
    async fn mcp_http_tools_call_panchanga_delhi() {
        let (status, bytes) = post_mcp(json!({
            "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": {"name": "get_panchanga", "arguments": {
                "date": "01/01/1990", "time": "12:34",
                "latitude": 28.6139, "longitude": 77.209,
                "timezone_offset_hours": 5.5
            }}
        }))
        .await;
        assert_eq!(status, StatusCode::OK);
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            v["result"]["isError"],
            false,
            "body: {}",
            String::from_utf8_lossy(&bytes)
        );
        let sc = &v["result"]["structuredContent"];
        assert_eq!(sc["tithi"]["index"], 5);
        assert_eq!(sc["nakshatra"]["name"], "Shatabhisha");
        assert!(sc["sunrise"].as_str().is_some_and(|s| !s.is_empty()));
    }

    #[tokio::test]
    async fn mcp_http_notification_202_and_unknown_method() {
        let (status, bytes) = post_mcp(json!({
            "jsonrpc": "2.0", "method": "notifications/initialized"
        }))
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert!(bytes.is_empty());

        let (status, bytes) = post_mcp(json!({
            "jsonrpc": "2.0", "id": 9, "method": "bogus/method"
        }))
        .await;
        assert_eq!(status, StatusCode::OK);
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["error"]["code"], -32601);
    }

    #[tokio::test]
    async fn mcp_http_malformed_json_is_422() {
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/mcp/")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{not json"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(v["detail"]
            .as_str()
            .is_some_and(|s| s.contains("invalid JSON")));
    }

    fn gated_app() -> Router {
        build_router(Config {
            api_key_gate: true,
            api_keys: vec!["testkey".to_string()],
            ..Config::for_tests()
        })
    }

    #[test]
    fn client_ip_identity_rules() {
        use axum::http::HeaderValue;
        use std::net::{IpAddr, Ipv4Addr};
        let peer: SocketAddr = "203.0.113.9:5555".parse().unwrap();
        let mut spoof = HeaderMap::new();
        spoof.insert(
            "x-forwarded-for",
            HeaderValue::from_static("198.51.100.7, 10.0.0.1"),
        );
        // Default: peer wins, spoofed headers ignored.
        assert_eq!(
            client_ip(&spoof, Some(peer), false),
            "203.0.113.9".to_string()
        );
        // Trusted proxy: first XFF token is the client.
        assert_eq!(
            client_ip(&spoof, Some(peer), true),
            "198.51.100.7".to_string()
        );
        // X-Real-IP fallback under trust.
        let mut xri = HeaderMap::new();
        xri.insert("x-real-ip", HeaderValue::from_static("198.51.100.8"));
        assert_eq!(client_ip(&xri, Some(peer), true), "198.51.100.8");
        // No connect-info: shared "unknown" bucket.
        assert_eq!(
            client_ip(&HeaderMap::new(), None, false),
            "unknown".to_string()
        );
        let _ = IpAddr::V4(Ipv4Addr::LOCALHOST); // type anchor
    }

    #[tokio::test]
    async fn rate_limit_ignores_spoofed_xff_unless_trusted() {
        // Default tier limit = 1 for /api/v1/samples (not in the tier
        // table). Same peer bucket -> second request 429 even with a
        // different XFF value.
        let untrusted = build_router(Config {
            rate_limit_per_min: 1,
            ..Config::for_tests()
        });
        let get = |xff: &'static str| {
            HttpRequest::builder()
                .uri("/api/v1/samples")
                .header("x-forwarded-for", xff)
                .body(Body::empty())
                .unwrap()
        };
        let first = untrusted
            .clone()
            .oneshot(get("198.51.100.1"))
            .await
            .unwrap();
        assert_eq!(first.status(), StatusCode::OK);
        let second = untrusted.oneshot(get("198.51.100.2")).await.unwrap();
        assert_eq!(
            second.status(),
            StatusCode::TOO_MANY_REQUESTS,
            "spoofed XFF must not create a fresh bucket when TRUSTED_PROXY is off"
        );

        // Trusted proxy: the XFF token is the identity, so two clients
        // get independent buckets.
        let trusted = build_router(Config {
            rate_limit_per_min: 1,
            trusted_proxy: true,
            ..Config::for_tests()
        });
        let first = trusted.clone().oneshot(get("198.51.100.1")).await.unwrap();
        assert_eq!(first.status(), StatusCode::OK);
        let second = trusted.oneshot(get("198.51.100.2")).await.unwrap();
        assert_eq!(second.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn api_key_gate_matrix() {
        // No key env (default test app): open — chart/full reaches
        // validation (422 for an empty body), not 401.
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/chart/full")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Gated: missing key -> 401 {detail}.
        let resp = gated_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/chart/full")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["detail"], "Missing or invalid X-API-Key");

        // Wrong key -> 401.
        let resp = gated_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/chart/full")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .header("x-api-key", "wrong")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

        // Correct key -> passes the gate (422 validation, not 401).
        let resp = gated_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/chart/full")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .header("x-api-key", "testkey")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Exempt routes need no key even when gated.
        for uri in ["/", "/api/v1/capabilities"] {
            let resp = gated_app()
                .oneshot(HttpRequest::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "{uri} should be exempt");
        }

        // HTTP MCP is gated like hosted MCP (not exempt).
        let resp = gated_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/mcp/")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        let resp = gated_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/mcp/")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .header("x-api-key", "testkey")
                    .body(Body::from(
                        json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn search_city_requires_two_characters() {
        for uri in ["/search_city", "/search_city?q=D"] {
            let resp = test_app()
                .oneshot(HttpRequest::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY, "{uri}");
        }
    }

    #[tokio::test]
    async fn search_city_unreachable_upstream_is_502() {
        // Point at a closed local port so the test is network-free.
        std::env::set_var("PHOTON_URL", "http://127.0.0.1:9/api/");
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .uri("/search_city?q=Delhi")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        std::env::remove_var("PHOTON_URL");
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
    }

    #[test]
    fn chart_cache_key_ignores_object_field_order() {
        let a = json!({
            "birth_data": {"date": "01/01/1990", "time": "12:34", "lat": 28.6139},
            "profile": {"ayanamsa": "Lahiri", "node_type": "Mean"},
            "modules": ["core", "vargas"]
        });
        let b = json!({
            "modules": ["core", "vargas"],
            "profile": {"node_type": "Mean", "ayanamsa": "Lahiri"},
            "birth_data": {"lat": 28.6139, "time": "12:34", "date": "01/01/1990"}
        });
        assert_eq!(
            chart_cache_key(&a, a.get("modules").unwrap()),
            chart_cache_key(&b, b.get("modules").unwrap())
        );
        // Different modules are a different key.
        assert_ne!(
            chart_cache_key(&a, &json!(["core"])),
            chart_cache_key(&a, &json!(["core", "dasha"]))
        );
    }

    #[test]
    fn chart_cache_hits_and_expires() {
        let mut cache = ChartCache {
            entries: HashMap::new(),
            order: VecDeque::new(),
            ttl: Duration::from_secs(60),
            max: 2,
        };
        let v = axum::body::Bytes::from_static(b"{\"x\":1}");
        cache.put("a".into(), v);
        assert_eq!(cache.get("a").as_deref(), Some(&b"{\"x\":1}"[..]));
        // Force expiry deterministically instead of sleeping 30 ms: under
        // loaded CI runners a scheduler delay can exceed a short wall-clock
        // TTL between put and get, making this assertion flaky.
        cache.ttl = Duration::ZERO;
        assert_eq!(cache.get("a"), None, "entry must expire after TTL");
    }

    #[test]
    fn chart_cache_evicts_fifo_at_max() {
        let mut cache = ChartCache {
            entries: HashMap::new(),
            order: VecDeque::new(),
            ttl: Duration::from_secs(60),
            max: 2,
        };
        cache.put("a".into(), axum::body::Bytes::from_static(b"1"));
        cache.put("b".into(), axum::body::Bytes::from_static(b"2"));
        cache.put("c".into(), axum::body::Bytes::from_static(b"3"));
        assert_eq!(cache.get("a"), None);
        assert_eq!(cache.get("b").as_deref(), Some(&b"2"[..]));
        assert_eq!(cache.get("c").as_deref(), Some(&b"3"[..]));
    }

    #[test]
    fn wants_transits_matches_service_module_rules() {
        assert!(wants_transits(&json!({})));
        assert!(wants_transits(&json!({"modules": null})));
        assert!(wants_transits(&json!({"modules": ["core", "transits"]})));
        assert!(!wants_transits(&json!({"modules": ["core", "vargas"]})));
        // Malformed modules are passed through to the service (422),
        // and must not be treated as cacheable.
        assert!(wants_transits(&json!({"modules": "core"})));
    }

    #[test]
    fn rate_limiter_tiers_toggle() {
        let tiered = RateLimiter::new(120);
        assert_eq!(tiered.limit_for("/api/v1/chart/full"), 20);
        assert_eq!(tiered.limit_for("/api/v1/chart/dasha"), 30);
        assert_eq!(tiered.limit_for("/mcp"), 60);
        assert_eq!(tiered.limit_for("/api/v1/chart/muhurta"), 60);
        assert_eq!(tiered.limit_for("/api/v1/chart/muhurtha/evaluate"), 60);
        assert_eq!(tiered.limit_for("/api/v1/other"), 120);
        let flat = RateLimiter::with_tiers(500, false);
        assert_eq!(flat.limit_for("/api/v1/chart/full"), 500);
        assert_eq!(flat.limit_for("/anything"), 500);
    }
    #[tokio::test]
    async fn oversized_body_is_413_and_bad_query_is_422_json() {
        let huge = format!("{{\"x\":\"{}\"}}", "a".repeat(1_000_100));
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/chart/full")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(huge))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
        assert!(
            resp.headers()
                .get(axum::http::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with("application/json"))
        );
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["detail"], "Request body capped at 1MB");

        // Bad query params: hosted FastAPI query validation shape is 422
        // JSON, not axum's 400 text/plain.
        for (method, uri, body) in [
            ("GET", "/search_city?q=Delhi&limit=abc", None),
            (
                "GET",
                "/api/v1/chart/eclipses?year=abc&lat=28&lon=77&timezone_offset_hours=5.5",
                None,
            ),
            ("POST", "/api/v1/chart/varga?base_rasi=abc", Some("{}")),
        ] {
            let mut req = HttpRequest::builder().method(method).uri(uri);
            if body.is_some() {
                req = req.header(axum::http::header::CONTENT_TYPE, "application/json");
            }
            let resp = test_app()
                .oneshot(req.body(Body::from(body.unwrap_or(""))).unwrap())
                .await
                .unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "{method} {uri}"
            );
            assert!(
                resp.headers()
                    .get(axum::http::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| v.starts_with("application/json")),
                "{method} {uri}"
            );
            let bytes = axum::body::to_bytes(resp.into_body(), 4096)
                .await
                .unwrap();
            let v: Value = serde_json::from_slice(&bytes).unwrap();
            assert!(v["detail"].as_str().is_some(), "{method} {uri}: {v}");
        }
    }

    #[tokio::test]
    async fn missing_timezone_is_rejected_on_hosted_parity_routes() {
        let birth_no_tz = json!({
            "date": "01/01/1990", "time": "12:34", "city": "Delhi",
            "lat": 28.6139, "lon": 77.209
        });
        let full = json!({"birth_data": birth_no_tz});
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/chart/full")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(full.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let m = json!({
            "boy": {"date": "01/01/1990", "time": "12:34", "lat": 28.6139, "lon": 77.209},
            "girl": {"date": "01/01/1990", "time": "12:34", "lat": 28.6139, "lon": 77.209},
            "method": "North"
        });
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/api/v1/match/compatibility")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(m.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

        let transits = json!({
            "birth_data": birth_no_tz,
            "transit_date": "01/01/2026"
        });
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/calculate_transits")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(transits.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn rate_limit_blocks_after_five_strikes_in_ten_minutes() {
        let app = build_router(Config {
            rate_limit_per_min: 1,
            rate_limit_tiers: false,
            ..Config::for_tests()
        });
        let get = || {
            HttpRequest::builder()
                .uri("/api/v1/samples")
                .body(Body::empty())
                .unwrap()
        };
        assert_eq!(app.clone().oneshot(get()).await.unwrap().status(), StatusCode::OK);
        for i in 0..4 {
            let resp = app.clone().oneshot(get()).await.unwrap();
            assert_eq!(
                resp.status(),
                StatusCode::TOO_MANY_REQUESTS,
                "strike {}",
                i + 1
            );
        }
        // 5th over-limit hit in 10 minutes -> 403 block.
        let resp = app.clone().oneshot(get()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        assert_eq!(resp.headers().get(axum::http::header::RETRY_AFTER).unwrap(), "600");
        // Block persists for subsequent requests.
        let resp = app.oneshot(get()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    #[test]
    fn chart_cache_expired_reinsert_survives_fifo_eviction() {
        // CONC-3: expiring a key must remove its stale FIFO position so a
        // later reinsert is not evicted by its own old order entry.
        let mut cache = ChartCache {
            entries: HashMap::new(),
            order: VecDeque::new(),
            ttl: Duration::from_millis(20),
            max: 2,
        };
        cache.put("a".into(), axum::body::Bytes::from_static(b"old"));
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(cache.get("a"), None, "a must expire");
        assert!(cache.order.is_empty(), "expired key removed from FIFO order");
        cache.put("a".into(), axum::body::Bytes::from_static(b"new"));
        cache.put("b".into(), axum::body::Bytes::from_static(b"b"));
        cache.put("c".into(), axum::body::Bytes::from_static(b"c"));
        assert_eq!(cache.get("a"), None, "a is the oldest live entry");
        assert_eq!(cache.get("b").as_deref(), Some(&b"b"[..]));
        assert_eq!(cache.get("c").as_deref(), Some(&b"c"[..]));
        // Also: refreshing an existing key must not duplicate its order slot.
        cache.put("b".into(), axum::body::Bytes::from_static(b"b2"));
        assert_eq!(cache.order.iter().filter(|k| k.as_str() == "b").count(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_rest_profiles_never_mix() {
        use std::collections::HashMap;
        let app = build_router(Config {
            rate_limit_per_min: 10000,
            rate_limit_tiers: false,
            ..Config::for_tests()
        });
        let births = [
            ("Delhi", 28.6139, 77.209, 5.5, "01/01/1990", "12:34"),
            ("Sydney", -33.8688, 151.2093, 11.0, "31/12/2025", "18:45"),
            ("London", 51.5074, -0.1278, 0.0, "15/06/1985", "08:15"),
        ];
        let profiles = [
            json!({"ayanamsa": "Lahiri", "node_type": "Mean"}),
            json!({"ayanamsa": "Raman", "node_type": "Mean"}),
            json!({"ayanamsa": "KP", "node_type": "True"}),
            json!({"ayanamsa": "Fagan", "node_type": "True"}),
        ];
        let mut bodies = Vec::new();
        for (_, lat, lon, tz, date, time) in births {
            for profile in &profiles {
                bodies.push(json!({
                    "birth_data": {
                        "date": date, "time": time, "lat": lat, "lon": lon,
                        "timezone_offset_hours": tz
                    },
                    "profile": profile,
                    "modules": ["core", "vargas"]
                }));
            }
        }
        let post = |body: Value| {
            HttpRequest::builder()
                .method("POST")
                .uri("/api/v1/chart/full")
                .header(axum::http::header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap()
        };
        let mut baseline: HashMap<String, Value> = HashMap::new();
        for body in &bodies {
            let resp = app.clone().oneshot(post(body.clone())).await.unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "baseline {body}");
            let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                .await
                .unwrap();
            baseline.insert(
                body.to_string(),
                serde_json::from_slice(&bytes).unwrap(),
            );
        }
        let mut set = tokio::task::JoinSet::new();
        for round in 0..3 {
            for body in &bodies {
                let app = app.clone();
                let body = body.clone();
                set.spawn(async move {
                    let resp = app.oneshot(post(body.clone())).await.unwrap();
                    let status = resp.status();
                    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
                        .await
                        .unwrap();
                    let value: Value = serde_json::from_slice(&bytes).unwrap();
                    (round, body.to_string(), status, value)
                });
            }
        }
        let mut checked = 0;
        while let Some(joined) = set.join_next().await {
            let (_round, key, status, value) = joined.unwrap();
            assert_eq!(status, StatusCode::OK, "{key}");
            assert_eq!(&value, baseline.get(&key).unwrap(), "mixed response for {key}");
            checked += 1;
        }
        assert_eq!(checked, bodies.len() * 3);
    }
    #[tokio::test]
    async fn calculate_chart_synthesizes_d1_chart_data() {
        let body = json!({
            "date": "01/01/1990", "time": "12:34", "city": "Delhi",
            "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
        });
        let resp = test_app()
            .oneshot(
                HttpRequest::builder()
                    .method("POST")
                    .uri("/calculate_chart")
                    .header(axum::http::header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let out: Value = serde_json::from_slice(&bytes).unwrap();
        // BUG-17: chart_data is a synthesized D1 block, never null.
        assert!(!out["chart_data"].is_null(), "chart_data missing: {:?}", out.get("chart_data"));
        assert!(out["chart_data"]["lagna"]["sign"].is_string());
        assert_eq!(out["chart_data"]["planets"].as_array().unwrap().len(), 9);
        assert!(out["chart_data"]["planets"][0]["name"].is_string());
        assert!(out["navamsa_chart"].is_object());
        assert!(out["moon_intelligence"].is_object());
    }
}
