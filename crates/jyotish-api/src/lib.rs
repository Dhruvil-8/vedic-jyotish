// SPDX-License-Identifier: AGPL-3.0-or-later
//! API/MCP service for the vedic-jyotish engine.
//!
//! One binary, two servers (selected by first CLI arg /
//! `src/main.rs`):
//! * REST (`serve`, default) — axum HTTP on `PORT` (default 7860),
//!   mirroring the hosted FastAPI surface in `app/main.py`
//!   (endpoints, payload shapes, 422/501/500 error mapping, 1 MB body
//!   cap, simplified per-IP rate tiers), plus the HTTP MCP transport
//!   at `POST /mcp/` (plain JSON-RPC 2.0; see `rest.rs`/`mcp.rs`).
//! * MCP stdio (`mcp`) — hand-rolled JSON-RPC (`initialize`/`ping`/
//!   `tools/list`/`tools/call`) advertising only the tools backed by
//!   real implementations in this service; same pure core as HTTP.
//!
//! # Feature split
//!
//! `service` (always) is the pure calculation layer: it takes a parsed
//! JSON request and an [`jyotish_ephem::Ephemeris`], and returns the
//! hosted JSON shape. It has no HTTP, async-runtime, filesystem or FFI
//! dependency, so the same code runs in the native server, the
//! browser WASM adapter and the Android UniFFI adapter.
//!
//! `swiss` (default) adds the concrete Swiss backend, profile
//! construction (`config`), eclipse endpoints and the extended
//! endpoints that need a per-profile backend (`ext`).
//!
//! `server` (default) adds the axum/tokio REST and MCP transports.
//! `--no-default-features` is the FFI-free pure build used by
//! `jyotish-engine` and the platform adapters.

pub mod error;
pub mod service;

#[cfg(feature = "swiss")]
pub mod config;
#[cfg(feature = "swiss")]
pub mod ext;

#[cfg(feature = "server")]
pub mod mcp;
#[cfg(feature = "server")]
pub mod photon;
#[cfg(feature = "server")]
pub mod rest;

#[cfg(feature = "swiss")]
pub use config::Config;
pub use error::ApiError;
