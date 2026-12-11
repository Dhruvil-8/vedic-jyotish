// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for Ashtakavarga dasha (not library API).
//!
//! Line protocol: `AV <jd_ut> <tz> <lagna_deg> <depth>`
//!   -> `ROW <lord> <start_iso> <duration:.6>` per flat row, then `END`.
//! Builds SwissEphemeris (Lahiri) and calls `ashtakavarga_dasha_rows`.
//! ISO: YYYY-MM-DDTHH:MM:SS local. Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_core::jd_ut_to_local_tuple;
use jyotish_dashas::graha::ashtakavarga_dasha_rows;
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
        if toks.len() != 5 || toks[0] != "AV" {
            eprintln!(
                "parity_ashtakavarga_dasha: ignoring malformed input: {:?}",
                line
            );
            continue;
        }
        let mut out: Vec<String> = Vec::new();
        if let (Ok(jd_ut), Ok(tz), Ok(lagna_deg), Ok(depth)) = (
            toks[1].parse::<f64>(),
            toks[2].parse::<f64>(),
            toks[3].parse::<f64>(),
            toks[4].parse::<u32>(),
        ) {
            match ashtakavarga_dasha_rows(&eph, jd_ut, tz, lagna_deg, depth) {
                Ok(rows) => {
                    for row in &rows {
                        out.push(format!(
                            "ROW {} {} {:.6}",
                            row.lords.join(","),
                            iso(row.start),
                            row.duration_years.unwrap_or(f64::NAN)
                        ));
                    }
                }
                Err(e) => out.push(format!("ERR {}", e)),
            }
        } else {
            out.push("ERR malformed arguments".to_string());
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
