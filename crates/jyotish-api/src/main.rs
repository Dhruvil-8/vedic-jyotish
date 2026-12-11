// SPDX-License-Identifier: AGPL-3.0-or-later
//! Binary entry point: `jyotish-api [serve|mcp]`.
//!
//! * `serve` (default) — REST HTTP server on `PORT` (default 7860).
//! * `mcp` — MCP stdio server (JSON-RPC on stdin/stdout).
//!
//! Env: `PORT`, `EPHE_PATH` (default: PyJHora data ephe dir if present),
//! `SAMPLES_DIR`, `RATE_LIMIT_PER_MIN` (default 120).
//! API-key gate (off by default = open): set `API_KEYS` (comma list of
//! accepted `x-api-key` values), or the hosted pair
//! `REQUIRE_API_KEY=true` + `API_SECRET_KEY` (fail-closed when enabled
//! with no secret). See `config.rs` (`parse_api_keys`) — the source of
//! truth — and the `auth` object in `/api/v1/capabilities`.

use jyotish_api::config::Config;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let config = Config::from_env();
    let mode = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "serve".to_string());
    match mode.as_str() {
        "serve" => {
            if let Err(e) = jyotish_api::rest::serve(config).await {
                eprintln!("jyotish-api serve failed: {e}");
                std::process::exit(1);
            }
        }
        "mcp" => {
            jyotish_api::mcp::run_stdio(&config);
        }
        other => {
            eprintln!("usage: jyotish-api [serve|mcp]  (got '{other}')");
            std::process::exit(2);
        }
    }
}
