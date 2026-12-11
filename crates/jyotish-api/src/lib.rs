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
//! Detached crate (empty `[workspace]`); the parent workspace strips
//! that table and adds membership at integration. See `service.rs`
//! module docs for the wiring/stub matrix and profile limits, and
//! `rest.rs` capabilities output for the runtime-advertised version.

pub mod config;
pub mod error;
pub mod ext;
pub mod mcp;
pub mod photon;
pub mod rest;
pub mod service;

pub use config::Config;
pub use error::ApiError;
