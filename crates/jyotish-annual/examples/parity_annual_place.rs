// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Annual epoch-lagna fix.
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `AP <jd_ut> <tz> <lat> <lon> <system> <years_completed>`
//!       -> `ROW <lords csv> <start_iso> <dur:.6>` per flat depth-2 row
//!          (annual_dasha_rows_at_place)
//!   `A <jd_ut> <tz> <lagna_deg> <system> <years_completed>`
//!       -> same shape via legacy annual_dasha_rows (natal lagna)
//!   errors as `ERR <msg>`; every answer ends with `END`.
//! Builds `SwissEphemeris` (Lahiri, EPHE_DIR env or PyJHora-HF ephe dir).
//! ISO: YYYY-MM-DDTHH:MM:SS from local tuples. Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_annual::{annual_dasha_rows, annual_dasha_rows_at_place};
use jyotish_core::jd_ut_to_local_tuple;
use jyotish_ephem::{AyanamsaMode, SwissEphemeris};

fn iso(t: (i64, i64, i64, f64)) -> String {
    let (y, m, d, fh) = t;
    let mut secs = (fh * 3600.0).round() as i64;
    let mut date = (y, m, d);
    if secs >= 86_400 || secs < 0 {
        let jd = jyotish_core::tuple_to_jd_local((y, m, d, 0.0)) + secs as f64 / 86_400.0;
        let t2 = jd_ut_to_local_tuple(jd, 0.0);
        date = (t2.0, t2.1, t2.2);
        secs = (t2.3 * 3600.0).round() as i64;
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        date.0,
        date.1,
        date.2,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn main() {
    let ephe_dir = std::env::var("EPHE_DIR")
        .unwrap_or_else(|_| r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe".to_string());
    let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);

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
        let mut out: Vec<String> = Vec::new();
        match toks.first().copied() {
            Some("AP") if toks.len() == 7 => {
                let parsed = (
                    toks[1].parse::<f64>(),
                    toks[2].parse::<f64>(),
                    toks[3].parse::<f64>(),
                    toks[4].parse::<f64>(),
                    toks[6].parse::<i64>(),
                );
                if let (Ok(jd_ut), Ok(tz), Ok(lat), Ok(lon), Ok(yc)) = parsed {
                    match annual_dasha_rows_at_place(&eph, jd_ut, tz, lat, lon, toks[5], yc) {
                        Ok(rows) => {
                            for row in &rows {
                                let dur = row
                                    .duration_years
                                    .map(|d| format!("{:.6}", d))
                                    .unwrap_or_else(|| "-".to_string());
                                out.push(format!(
                                    "ROW {} {} {}",
                                    row.lords.join(","),
                                    iso(row.start),
                                    dur
                                ));
                            }
                        }
                        Err(e) => out.push(format!("ERR {}", e)),
                    }
                } else {
                    out.push("ERR malformed arguments".to_string());
                }
            }
            Some("A") if toks.len() == 6 => {
                let parsed = (
                    toks[1].parse::<f64>(),
                    toks[2].parse::<f64>(),
                    toks[3].parse::<f64>(),
                    toks[5].parse::<i64>(),
                );
                if let (Ok(jd_ut), Ok(tz), Ok(lagna_deg), Ok(yc)) = parsed {
                    match annual_dasha_rows(&eph, jd_ut, tz, lagna_deg, toks[4], yc) {
                        Ok(rows) => {
                            for row in &rows {
                                let dur = row
                                    .duration_years
                                    .map(|d| format!("{:.6}", d))
                                    .unwrap_or_else(|| "-".to_string());
                                out.push(format!(
                                    "ROW {} {} {}",
                                    row.lords.join(","),
                                    iso(row.start),
                                    dur
                                ));
                            }
                        }
                        Err(e) => out.push(format!("ERR {}", e)),
                    }
                } else {
                    out.push("ERR malformed arguments".to_string());
                }
            }
            _ => {
                eprintln!("parity_annual_place: ignoring malformed input: {:?}", line);
                continue;
            }
        }
        out.push("END".to_string());
        let mut failed = false;
        for l in &out {
            if writeln!(stdout, "{}", l).is_err() {
                failed = true;
                break;
            }
        }
        if failed || stdout.flush().is_err() {
            break;
        }
    }
}
