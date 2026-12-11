// SPDX-License-Identifier: AGPL-3.0-or-later
//! Conversions between decimal degrees and degrees/minutes/seconds.

/// Convert degrees, minutes and seconds to decimal degrees.
///
/// The result is the plain signed sum `d + m / 60 + s / 3600`, which pairs
/// with [`degrees_to_dms`]: components produced there share the sign of the
/// original value (truncation toward zero), so the two functions round-trip.
///
/// This is a plain signed sum without range normalization: minutes and
/// seconds may exceed 59 and are not carried into the next component.
pub fn dms_to_degrees(d: f64, m: f64, s: f64) -> f64 {
    d + m / 60.0 + s / 3600.0
}

/// Split decimal degrees into `(degrees, minutes, seconds)` by truncation
/// toward zero. Minutes and seconds carry the sign of the input, and a
/// seconds value that rounding pushes to a full minute is carried over.
///
/// Truncation toward zero means negative inputs yield signed components
/// (for example −10.5° gives (−10, −30, 0.0)); callers needing human
/// notation must apply the sign themselves.
pub fn degrees_to_dms(deg: f64) -> (i64, i64, f64) {
    let mut degrees = deg.trunc() as i64;
    let remainder_minutes = (deg - degrees as f64) * 60.0;
    let mut minutes = remainder_minutes.trunc() as i64;
    let mut seconds = (remainder_minutes - minutes as f64) * 60.0;

    if seconds >= 60.0 {
        seconds -= 60.0;
        minutes += 1;
    } else if seconds <= -60.0 {
        seconds += 60.0;
        minutes -= 1;
    }
    if minutes >= 60 {
        minutes -= 60;
        degrees += 1;
    } else if minutes <= -60 {
        minutes += 60;
        degrees -= 1;
    }

    (degrees, minutes, seconds)
}
