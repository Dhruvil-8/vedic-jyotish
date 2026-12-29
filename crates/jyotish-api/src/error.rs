// SPDX-License-Identifier: AGPL-3.0-or-later
//! API error type mirroring the hosted service's error conventions
//! (`app/main.py:_run_sync`):
//!
//! * validation failures -> **422** `{detail: <message>}`
//! * not-yet-integrated Rust crates / unsupported profile features ->
//!   **501** `{detail: <message>}`
//! * anything else -> **500** `{detail: "Internal error (<Type>)"}` —
//!   sanitised, never leaking a bare message/traceback to clients
//!   (the underlying message is logged to stderr instead).
//!
//! The type is transport-neutral: `status_u16()` and `detail()` are
//! available in the FFI-free build, while the axum `IntoResponse` impl
//! is behind the `server` feature.

#[cfg(feature = "server")]
use axum::http::StatusCode;
#[cfg(feature = "server")]
use axum::response::{IntoResponse, Response};
#[cfg(feature = "server")]
use axum::Json;
#[cfg(feature = "server")]
use serde_json::json;

/// Service-layer error. The `Internal` variant stores only a type label
/// (e.g. `"EphemerisError"`), matching the hosted
/// `f"Internal error ({type(e).__name__})"` rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// Caller/input problem (HTTP 422).
    Validation(String),
    /// Request body exceeded the 1 MB cap (HTTP 413).
    PayloadTooLarge(String),
    /// Named resource not found (HTTP 404), rendered as `{detail}`.
    NotFound(String),
    /// Feature exists in the hosted service but its Rust crate is not
    /// integrated into this release yet (HTTP 501).
    NotIntegrated(String),
    /// Upstream dependency failure (HTTP 502), e.g. the Photon geocoder
    /// is unreachable. The detail is a short, sanitized reason.
    Upstream(String),
    /// Internal failure; carries the sanitised type label only (HTTP 500).
    Internal(String),
}

/// Build a sanitised 500 from an underlying message: logs the message to
/// stderr (server log) and keeps only `type_label` for the response.
pub fn internal_err(type_label: &str, underlying: &str) -> ApiError {
    eprintln!("jyotish-api internal error ({type_label}): {underlying}");
    ApiError::Internal(type_label.to_string())
}

impl ApiError {
    pub fn validation(msg: impl Into<String>) -> Self {
        ApiError::Validation(msg.into())
    }

    pub fn payload_too_large(msg: impl Into<String>) -> Self {
        ApiError::PayloadTooLarge(msg.into())
    }

    pub fn not_integrated(msg: impl Into<String>) -> Self {
        ApiError::NotIntegrated(msg.into())
    }

    pub fn upstream(msg: impl Into<String>) -> Self {
        ApiError::Upstream(msg.into())
    }

    /// Transport-neutral status code, usable from WASM/FFI adapters
    /// that do not link axum.
    pub fn status_u16(&self) -> u16 {
        match self {
            ApiError::Validation(_) => 422,
            ApiError::PayloadTooLarge(_) => 413,
            ApiError::NotFound(_) => 404,
            ApiError::NotIntegrated(_) => 501,
            ApiError::Upstream(_) => 502,
            ApiError::Internal(_) => 500,
        }
    }

    #[cfg(feature = "server")]
    pub fn status_code(&self) -> StatusCode {
        match self {
            ApiError::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::PayloadTooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
            ApiError::NotFound(_) => StatusCode::NOT_FOUND,
            ApiError::NotIntegrated(_) => StatusCode::NOT_IMPLEMENTED,
            ApiError::Upstream(_) => StatusCode::BAD_GATEWAY,
            ApiError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Response `detail` string (sanitised for internal errors).
    pub fn detail(&self) -> String {
        match self {
            ApiError::Validation(m)
            | ApiError::PayloadTooLarge(m)
            | ApiError::NotFound(m)
            | ApiError::NotIntegrated(m)
            | ApiError::Upstream(m) => m.clone(),
            ApiError::Internal(type_label) => format!("Internal error ({type_label})"),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.detail())
    }
}

impl std::error::Error for ApiError {}

#[cfg(feature = "server")]
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let body = json!({ "detail": self.detail() });
        (status, Json(body)).into_response()
    }
}
