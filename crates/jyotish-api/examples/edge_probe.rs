// SPDX-License-Identifier: AGPL-3.0-or-later
//! Probe harness for `parity/check_edge_cases.py` (verification only).
//!
//! Talks a tab-separated line protocol on stdin/stdout so the stdlib-only
//! Python edge-case matrix can exercise the real Rust crates without
//! needing the hosted PyJHora oracle or an HTTP server:
//!
//!   N <lon_milli>                       -> padaIdx nakIdx padaNum (exact ints)
//!   D <jd_ut> <planet>                  -> strict Swiss-source diagnostic
//!   M <jd_ut> <planet>                  -> missing-path Moshier strict gate
//!   T <date> <time> <lat> <lon> <tz|none> -> parse_birth (explicit offset)
//!   P <date> <time> <lat> <lon> <tz>    -> service panchanga_at JSON
//!   C <date> <time> <lat> <lon> <tz>    -> service chart_rasi summary JSON
//!
//! Dates are `DD/MM/YYYY`, times `HH:MM[:SS]`. The ephemeris directory is
//! argv[1] (falling back to JHORA_EPHE_DIR / EPHE_DIR / EPHE_PATH). The
//! example uses only the crate's public API + std.

use std::io::{self, BufRead, Write};

use jyotish_api::service::{chart_rasi, panchanga_at, parse_birth};
use jyotish_core::{nak_idx_milli, pada_idx_milli, pada_num_milli};
use jyotish_ephem::{AyanamsaMode, Ephemeris, EphemerisSource, SwissEphemeris};
use serde_json::{json, Value};

fn source_label(source: Option<EphemerisSource>) -> String {
    match source {
        Some(EphemerisSource::SwissEph) => "swiss".to_string(),
        Some(EphemerisSource::Moshier) => "moshier".to_string(),
        Some(EphemerisSource::Other(bits)) => format!("other:{bits:#06x}"),
        None => "none".to_string(),
    }
}

fn make_request(date: &str, time: &str, lat: f64, lon: f64, tz: Option<f64>) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("date".into(), json!(date));
    obj.insert("time".into(), json!(time));
    obj.insert("lat".into(), json!(lat));
    obj.insert("lon".into(), json!(lon));
    if let Some(tz) = tz {
        obj.insert("timezone_offset_hours".into(), json!(tz));
    }
    Value::Object(obj)
}

fn parse_tz(tok: &str) -> Result<Option<f64>, String> {
    if tok.eq_ignore_ascii_case("none") {
        Ok(None)
    } else {
        tok.parse::<f64>()
            .map(Some)
            .map_err(|e| format!("tz parse error: {e}"))
    }
}

fn handle_line(
    eph: &SwissEphemeris,
    missing: &SwissEphemeris,
    toks: &[&str],
) -> String {
    match toks.first().copied() {
        Some("N") if toks.len() == 2 => match toks[1].parse::<u64>() {
            Ok(lon) => format!(
                "N\t{}\t{}\t{}",
                pada_idx_milli(lon),
                nak_idx_milli(lon),
                pada_num_milli(lon)
            ),
            Err(e) => format!("N\terr\tbad lon_milli: {e}"),
        },
        Some("D") if toks.len() == 3 => {
            let (Ok(jd), Ok(planet)) = (toks[1].parse::<f64>(), toks[2].parse::<u8>()) else {
                return "D\terr\tbad arguments".to_string();
            };
            match eph.planet_longitude_strict(jd, planet) {
                Ok(lon) => format!(
                    "D\tok\t{}\t{lon:.9}\t",
                    source_label(eph.last_source())
                ),
                Err(strict_err) => {
                    let relaxed = eph.planet_longitude(jd, planet);
                    let relaxed_txt = match relaxed {
                        Ok(v) => format!("{v:.9}"),
                        Err(e) => format!("ERR:{e}"),
                    };
                    format!(
                        "D\terr\t{}\t{relaxed_txt}\t{strict_err}",
                        source_label(eph.last_source())
                    )
                }
            }
        }
        Some("M") if toks.len() == 3 => {
            let (Ok(jd), Ok(planet)) = (toks[1].parse::<f64>(), toks[2].parse::<u8>()) else {
                return "M\terr\tbad arguments".to_string();
            };
            match missing.planet_longitude_strict(jd, planet) {
                Ok(lon) => format!(
                    "M\tok\t{}\t{lon:.9}\t",
                    source_label(missing.last_source())
                ),
                Err(strict_err) => {
                    let relaxed_txt = match missing.planet_longitude(jd, planet) {
                        Ok(v) => format!("{v:.9}"),
                        Err(e) => format!("ERR:{e}"),
                    };
                    format!(
                        "M\terr\t{}\t{relaxed_txt}\t{strict_err}",
                        source_label(missing.last_source())
                    )
                }
            }
        }
        Some("T") if toks.len() == 6 => {
            let (Ok(lat), Ok(lon)) = (toks[3].parse::<f64>(), toks[4].parse::<f64>()) else {
                return "T\terr\tbad lat/lon".to_string();
            };
            let tz = match parse_tz(toks[5]) {
                Ok(v) => v,
                Err(e) => return format!("T\terr\t{e}"),
            };
            let req = make_request(toks[1], toks[2], lat, lon, tz);
            match parse_birth(&req) {
                Ok(b) => format!(
                    "T\tok\t{:.12}\t{:.12}\t{}\t{}\t{}\t{:.12}\t{:.12}",
                    b.jd_local, b.jd_ut, b.year, b.month, b.day, b.frac_hour, b.tz
                ),
                Err(e) => format!("T\terr\t{}\t{}", e.status_u16(), e.detail()),
            }
        }
        Some("P") if toks.len() == 6 => {
            let (Ok(lat), Ok(lon)) = (toks[3].parse::<f64>(), toks[4].parse::<f64>()) else {
                return "P\terr\tbad lat/lon".to_string();
            };
            let tz = match parse_tz(toks[5]) {
                Ok(Some(v)) => v,
                Ok(None) => return "P\terr\t422\ttimezone_offset_hours is required".to_string(),
                Err(e) => return format!("P\terr\t{e}"),
            };
            let req = make_request(toks[1], toks[2], lat, lon, Some(tz));
            match panchanga_at(eph, &req) {
                Ok(v) => format!("P\tok\t{}", serde_json::to_string(&v).unwrap_or_default()),
                Err(e) => format!("P\terr\t{}\t{}", e.status_u16(), e.detail()),
            }
        }
        Some("C") if toks.len() == 6 => {
            let (Ok(lat), Ok(lon)) = (toks[3].parse::<f64>(), toks[4].parse::<f64>()) else {
                return "C\terr\tbad lat/lon".to_string();
            };
            let tz = match parse_tz(toks[5]) {
                Ok(Some(v)) => v,
                Ok(None) => return "C\terr\t422\ttimezone_offset_hours is required".to_string(),
                Err(e) => return format!("C\terr\t{e}"),
            };
            let req = json!({
                "birth_data": make_request(toks[1], toks[2], lat, lon, Some(tz))
            });
            match chart_rasi(eph, &req) {
                Ok(v) => {
                    let summary = json!({
                        "birth_date": v.get("birth_date"),
                        "birth_time": v.get("birth_time"),
                        "location": v.get("location"),
                        "profile": v.get("profile"),
                        "ascendant": v.get("ascendant"),
                        "planets": v.get("planetary_table"),
                        "houses": v.get("houses"),
                    });
                    format!("C\tok\t{}", serde_json::to_string(&summary).unwrap_or_default())
                }
                Err(e) => format!("C\terr\t{}\t{}", e.status_u16(), e.detail()),
            }
        }
        _ => "ERR\tmalformed command".to_string(),
    }
}

fn main() {
    let ephe_dir = std::env::args().nth(1).unwrap_or_else(|| {
        ["JHORA_EPHE_DIR", "EPHE_DIR", "EPHE_PATH"]
            .iter()
            .find_map(|k| std::env::var(k).ok())
            .unwrap_or_else(|| "ephe".to_string())
    });
    let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
    let missing_dir = format!("{ephe_dir}/__jyotish_edge_missing_ephe__");
    let missing = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &missing_dir);

    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        let out = handle_line(&eph, &missing, &toks);
        if writeln!(stdout, "{out}").is_err() || stdout.flush().is_err() {
            break;
        }
    }
}
