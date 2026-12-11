// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Annual dasha module.
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `A <jd_ut> <tz> <lagna_deg> <system> <years_completed>`
//!       -> `ROW <lords csv> <start_iso> <dur:.6>` per flat depth-2 row
//!   `S <jd_ut> <tz> <lagna_deg>`
//!       -> `COUNT <n>` + `SUDROW <idx> <triples csv a,b,c;d,e,f> <start_iso> <dur>`
//!          for indices 0, 1, 2, 500, 1295 (when present)
//!   errors as `ERR <msg>`; every answer ends with `END`.
//! Builds `SwissEphemeris` (Lahiri, EPHE_DIR env or PyJHora-HF ephe dir).
//! ISO: YYYY-MM-DDTHH:MM:SS from local tuples. Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_annual::{annual_dasha_rows, sudarsana_rows};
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
            Some("A") if toks.len() == 6 => {
                let parsed = (
                    toks[1].parse::<f64>(),
                    toks[2].parse::<f64>(),
                    toks[3].parse::<f64>(),
                    toks[5].parse::<i64>(),
                );
                if let (Ok(jd_ut), Ok(tz), Ok(lagna_deg), Ok(years_completed)) = parsed {
                    match annual_dasha_rows(&eph, jd_ut, tz, lagna_deg, toks[4], years_completed) {
                        Ok(rows) => {
                            for row in &rows {
                                let dur = match row.duration_years {
                                    Some(d) => format!("{:.6}", d),
                                    None => "-".to_string(),
                                };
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
            Some("S") if toks.len() == 4 => {
                let parsed = (
                    toks[1].parse::<f64>(),
                    toks[2].parse::<f64>(),
                    toks[3].parse::<f64>(),
                );
                if let (Ok(jd_ut), Ok(tz), Ok(lagna_deg)) = parsed {
                    match sudarsana_rows(&eph, jd_ut, tz, lagna_deg) {
                        Ok(rows) => {
                            out.push(format!("COUNT {}", rows.len()));
                            for &idx in &[0usize, 1, 2, 500, 1295] {
                                if let Some(r) = rows.get(idx) {
                                    let triples: Vec<String> = r
                                        .triples
                                        .iter()
                                        .map(|t| format!("{},{},{}", t[0], t[1], t[2]))
                                        .collect();
                                    out.push(format!(
                                        "SUDROW {} {} {} {:.6}",
                                        idx,
                                        triples.join(";"),
                                        iso(r.start),
                                        r.duration_years
                                    ));
                                }
                            }
                        }
                        Err(e) => out.push(format!("ERR {}", e)),
                    }
                } else {
                    out.push("ERR malformed arguments".to_string());
                }
            }
            _ => {
                eprintln!("parity_annual: ignoring malformed input: {:?}", line);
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
