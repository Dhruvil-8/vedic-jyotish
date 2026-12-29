// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parity harness for `parity/check_rasi.py` (verification only).
//!
//! stdin protocol (one query per line, block terminated by `END`):
//!   `R <jd_ut> <tz_hours> <lagna_deg> <system> <depth>`
//!       -> `row`: `ROW <lords csv> <start_iso> <dur_or_->`
//!       or `ERR <message>`
//! Line protocol matches the crate's other parity examples. Uses the
//! place-less `rasi_dasha_rows` (varnada/chakra report the documented
//! `not yet implemented` stub error, as the checker expects).

use std::io::{self, BufRead, Write};

use jyotish_dashas::DashaRow;
use jyotish_ephem::{AyanamsaMode, Ephemeris, SwissEphemeris};
use jyotish_rasi_dashas::rasi_dasha_rows;

fn ephe_path() -> String {
    for key in ["EPHE_DIR", "JHORA_EPHE_DIR"] {
        if let Ok(p) = std::env::var(key) {
            if !p.trim().is_empty() {
                return p;
            }
        }
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ephe");
    repo.to_string_lossy().into_owned()
}

fn iso(t: (i64, i64, i64, f64)) -> String {
    let (y, m, d, fh) = t;
    let mut secs = (fh * 3600.0).round() as i64;
    let mut date = (y, m, d);
    if secs >= 86_400 || secs < 0 {
        let jd = jyotish_core::tuple_to_jd_local((y, m, d, 0.0)) + secs as f64 / 86_400.0;
        let t2 = jyotish_core::jd_local_to_tuple(jd);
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

fn rows_to_lines(rows: &[DashaRow]) -> Vec<String> {
    rows.iter()
        .map(|r| {
            let dur = match r.duration_years {
                Some(d) => format!("{d:.6}"),
                None => "-".to_string(),
            };
            format!("ROW {} {} {}", r.lords.join(","), iso(r.start), dur)
        })
        .collect()
}

fn main() {
    let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_path());
    // Run a cheap probe so a missing path is visible on stderr rather than
    // silently falling back for every row.
    if let Err(e) = eph.planet_longitude(2447892.794444, 0) {
        eprintln!("parity_rasi: ephemeris probe failed: {e}");
    }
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
        let result = if toks.len() == 6 && toks[0] == "R" {
            match (
                toks[1].parse::<f64>(),
                toks[2].parse::<f64>(),
                toks[3].parse::<f64>(),
                toks[5].parse::<u32>(),
            ) {
                (Ok(jd), Ok(tz), Ok(lagna), Ok(depth)) => {
                    rasi_dasha_rows(&eph, jd, tz, lagna, toks[4], depth)
                }
                _ => Err(format!("malformed R query: {line}")),
            }
        } else {
            Err(format!("malformed input: {line}"))
        };
        match result {
            Ok(rows) => out.extend(rows_to_lines(&rows)),
            Err(e) => out.push(format!("ERR {e}")),
        }
        out.push("END".to_string());
        for l in out {
            if writeln!(stdout, "{l}").is_err() {
                return;
            }
        }
        let _ = stdout.flush();
    }
}
