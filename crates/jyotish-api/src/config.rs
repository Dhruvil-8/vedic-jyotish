// SPDX-License-Identifier: AGPL-3.0-or-later
//! Runtime configuration (env) and Swiss Ephemeris construction.
//!
//! * `PORT` — REST listen port (default 7860, as hosted).
//! * `EPHE_PATH` — Swiss Ephemeris `.se1` directory. When unset, the
//!   PyJHora data dir `D:\Astrology\PyJHora-HF-Space\jhora\data\ephe` is
//!   used if it exists; otherwise the ephemeris runs without an explicit
//!   path (C-library default / silent Moshier fallback, noted in
//!   capabilities).
//! * `SAMPLES_DIR` — directory for `GET /api/v1/samples`
//!   (default: `samples/` next to this crate's manifest, if present).
//! * `RATE_LIMIT_PER_MIN` — default per-IP tier limit (default 120,
//!   mirroring the hosted `RATE_LIMIT_PER_MIN`).
//! * `RATE_LIMIT_TIERS` — apply the hosted per-path caps
//!   (chart/full 20/min, etc.; default `true`). `false`/`0`/`off`
//!   applies only `RATE_LIMIT_PER_MIN` to every route, for
//!   self-hosted deployments and load tests.
//! * `LOG_REQUESTS` — `true` emits one access-log line per request to
//!   stderr (method, path, status, elapsed ms). Off by default.
//! * `API_KEYS` — comma list of accepted `x-api-key` values; when
//!   non-empty the API-key gate is on (non-exempt routes require a
//!   valid header, 401 otherwise; exempt: `/` and
//!   `/api/v1/capabilities`). Unset/empty = open.
//! * `REQUIRE_API_KEY` + `API_SECRET_KEY` — hosted-parity fallback:
//!   `REQUIRE_API_KEY=true` (case-insensitive) enables the gate with
//!   the single `API_SECRET_KEY` (empty secret = fail-closed). See
//!   [`parse_api_keys`] for precedence (`API_KEYS` wins).

use std::path::PathBuf;

pub use jyotish_ephem::SwissEphemeris;
use jyotish_ephem::{AyanamsaMode, NodeMode};

use crate::error::ApiError;
use crate::service::ProfileParsed;

/// Default ephemeris-file directory of the Python deployment.
pub const DEFAULT_EPHE_DIR: &str = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    pub ephe_path: Option<PathBuf>,
    pub samples_dir: PathBuf,
    pub rate_limit_per_min: usize,
    /// Apply the hosted per-path tier caps (chart/full 20/min, etc.).
    /// `true` by default (hosted parity); set `RATE_LIMIT_TIERS=false`
    /// for self-hosted deployments that want only the flat
    /// `RATE_LIMIT_PER_MIN` limit on every route.
    pub rate_limit_tiers: bool,
    /// Emit one access-log line per request to stderr (`LOG_REQUESTS=true`).
    pub log_requests: bool,
    /// API-key gate enabled (see [`parse_api_keys`]).
    pub api_key_gate: bool,
    /// Accepted `x-api-key` values when the gate is enabled (empty +
    /// gate on = fail-closed, mirroring hosted REQUIRE_API_KEY with an
    /// empty API_SECRET_KEY).
    pub api_keys: Vec<String>,
    /// Trust `X-Forwarded-For` / `X-Real-IP` for rate-limit identity
    /// (`TRUSTED_PROXY=true`). Off by default: the socket peer address
    /// is used and client-supplied forwarding headers are ignored, so
    /// header spoofing cannot dodge per-IP limits. Enable only when a
    /// reverse proxy you control terminates connections and sanitizes
    /// these headers (then the first XFF token is the client).
    pub trusted_proxy: bool,
}

/// Resolve the API-key gate from env values (pure, testable).
///
/// Precedence: a non-empty `API_KEYS` (comma list, trimmed, empties
/// dropped) enables the gate with those keys. Otherwise the hosted
/// pair is honored: `REQUIRE_API_KEY=true` (case-insensitive) enables
/// the gate with the single `API_SECRET_KEY` (possibly empty ->
/// fail-closed). Unset/empty everywhere -> gate off (open).
pub fn parse_api_keys(
    api_keys_env: Option<&str>,
    require_env: Option<&str>,
    secret_env: Option<&str>,
) -> (bool, Vec<String>) {
    if let Some(raw) = api_keys_env {
        let keys: Vec<String> = raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !keys.is_empty() {
            return (true, keys);
        }
    }
    if require_env.is_some_and(|v| v.trim().eq_ignore_ascii_case("true")) {
        let secret = secret_env.unwrap_or("").trim().to_string();
        let keys = if secret.is_empty() {
            Vec::new()
        } else {
            vec![secret]
        };
        return (true, keys);
    }
    (false, Vec::new())
}

impl Config {
    pub fn from_env() -> Self {
        let port = std::env::var("PORT")
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
            .unwrap_or(7860);
        let ephe_path = match std::env::var("EPHE_PATH") {
            Ok(v) if !v.trim().is_empty() => Some(PathBuf::from(v.trim())),
            _ => {
                // Out-of-the-box clones carry the Swiss Ephemeris data in
                // `ephe/` at the repository root. Prefer it when the
                // process runs from the repo (or one directory below it),
                // then fall back to the historical development path.
                ["ephe", "../ephe"]
                    .iter()
                    .map(PathBuf::from)
                    .find(|p| p.is_dir())
                    .or_else(|| {
                        let default = PathBuf::from(DEFAULT_EPHE_DIR);
                        default.is_dir().then_some(default)
                    })
            }
        };
        let samples_dir = match std::env::var("SAMPLES_DIR") {
            Ok(v) if !v.trim().is_empty() => PathBuf::from(v.trim()),
            _ => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples"),
        };
        let rate_limit_per_min = std::env::var("RATE_LIMIT_PER_MIN")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(120);
        let rate_limit_tiers = std::env::var("RATE_LIMIT_TIERS")
            .map(|v| {
                let v = v.trim();
                !(v.eq_ignore_ascii_case("false") || v == "0" || v.eq_ignore_ascii_case("off"))
            })
            .unwrap_or(true);
        let (api_key_gate, api_keys) = parse_api_keys(
            std::env::var("API_KEYS").ok().as_deref(),
            std::env::var("REQUIRE_API_KEY").ok().as_deref(),
            std::env::var("API_SECRET_KEY").ok().as_deref(),
        );
        let trusted_proxy = std::env::var("TRUSTED_PROXY")
            .map(|v| v.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let log_requests = std::env::var("LOG_REQUESTS")
            .map(|v| v.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Config {
            port,
            ephe_path,
            samples_dir,
            rate_limit_per_min,
            rate_limit_tiers,
            log_requests,
            api_key_gate,
            api_keys,
            trusted_proxy,
        }
    }

    /// Fixed config for unit tests (no ephemeris files required).
    pub fn for_tests() -> Self {
        Config {
            port: 7860,
            ephe_path: None,
            samples_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples"),
            rate_limit_per_min: 120,
            rate_limit_tiers: true,
            log_requests: false,
            api_key_gate: false,
            api_keys: Vec::new(),
            trusted_proxy: false,
        }
    }

    fn build(&self, mode: AyanamsaMode, node_mode: NodeMode) -> SwissEphemeris {
        build_ephemeris_inner(mode, node_mode, self.ephe_path.as_deref())
    }
}

fn build_ephemeris_inner(
    mode: AyanamsaMode,
    node_mode: NodeMode,
    ephe_path: Option<&std::path::Path>,
) -> SwissEphemeris {
    match ephe_path {
        Some(path) if path.is_dir() => {
            SwissEphemeris::with_ephe_path_and_node(mode, path, node_mode)
        }
        _ => SwissEphemeris::new(mode).with_node_mode(node_mode),
    }
}

/// Testable ephemeris factory: build the backend for a parsed profile
/// and an ephemeris directory (`None`/missing dir -> C-library default
/// path). `node_type: "True"` selects [`NodeMode::True`]; `"Mean"`
/// (and the absent-profile default) selects [`NodeMode::Mean`],
/// bit-identical to the historical default construction.
pub fn build_ephemeris(
    profile: &ProfileParsed,
    ephe_path: Option<&std::path::Path>,
) -> Result<SwissEphemeris, ApiError> {
    let mode = profile.ayanamsa_mode()?;
    let node_mode = profile.node_mode()?;
    Ok(build_ephemeris_inner(mode, node_mode, ephe_path))
}

/// Build the ephemeris for a parsed profile (validates node_type /
/// house_system / ayanamsa support for the Rust backend).
pub fn ephemeris_for_profile(
    cfg: &Config,
    profile: &ProfileParsed,
) -> Result<SwissEphemeris, ApiError> {
    build_ephemeris(profile, cfg.ephe_path.as_deref())
}

/// Default (Lahiri/Mean) ephemeris for endpoints whose hosted contract
/// has no profile field (panchanga, muhurta, match).
pub fn ephemeris_lahiri(cfg: &Config) -> SwissEphemeris {
    cfg.build(AyanamsaMode::Lahiri, NodeMode::Mean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::NodeMode;

    #[test]
    fn build_ephemeris_true_node_profile() {
        let true_profile =
            crate::service::parse_profile(Some(&serde_json::json!({"node_type": "True"}))).unwrap();
        let eph = build_ephemeris(&true_profile, None).unwrap();
        assert_eq!(eph.node_mode(), NodeMode::True);

        let mean_profile =
            crate::service::parse_profile(Some(&serde_json::json!({"node_type": "Mean"}))).unwrap();
        assert_eq!(
            build_ephemeris(&mean_profile, None).unwrap().node_mode(),
            NodeMode::Mean
        );

        // Absent profile -> defaults (Lahiri/Mean).
        let default_profile = crate::service::parse_profile(None).unwrap();
        assert_eq!(
            build_ephemeris(&default_profile, None).unwrap().node_mode(),
            NodeMode::Mean
        );

        // Hosted spellings are case-insensitive on the value.
        let lower =
            crate::service::parse_profile(Some(&serde_json::json!({"node_type": "true"}))).unwrap();
        assert_eq!(
            build_ephemeris(&lower, None).unwrap().node_mode(),
            NodeMode::True
        );
    }

    #[test]
    fn parse_api_keys_precedence() {
        // Unset/empty everywhere -> open.
        assert_eq!(parse_api_keys(None, None, None), (false, vec![]));
        assert_eq!(parse_api_keys(Some(""), None, None), (false, vec![]));
        assert_eq!(
            parse_api_keys(None, Some("false"), Some("secret")),
            (false, vec![])
        );
        // API_KEYS comma list wins.
        assert_eq!(
            parse_api_keys(Some("a, b,,c"), None, None),
            (true, vec!["a".into(), "b".into(), "c".into()])
        );
        assert_eq!(
            parse_api_keys(Some("k1"), Some("true"), Some("k2")),
            (true, vec!["k1".into()])
        );
        // Hosted pair: REQUIRE_API_KEY=true + API_SECRET_KEY.
        assert_eq!(
            parse_api_keys(None, Some("TRUE"), Some(" s3cret ")),
            (true, vec!["s3cret".into()])
        );
        // Hosted fail-closed: gate on, no secret -> no valid keys.
        assert_eq!(parse_api_keys(None, Some("true"), Some("")), (true, vec![]));
        assert_eq!(parse_api_keys(None, Some("true"), None), (true, vec![]));
    }
}
