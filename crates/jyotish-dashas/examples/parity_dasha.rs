// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for Module 4a re-check (not library API).
//!
//! Line protocol on stdin/stdout:
//!   `V <jd_ut> <tz> <depth> <tribhagi01>`
//!       -> multi-line answer terminated by `END`, flushed per query:
//!          `BAL <y> <m> <d> <balance_years:.6>`
//!          `MD <lord> <start_iso> <end_iso_or_->`  (pivoted mahadashas)
//!          `AD <lord> <start_iso> <end_iso_or_->`  (first MD's antardashas)
//!          `ROW <lord/lord/...> <duration_years:.10>` (flat rows)
//!          `END`
//! Uses the real Swiss backend
//! (`SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, EPHE_DIR)`,
//! `EPHE_DIR` env var or the PyJHora-HF ephemeris dir) and
//! `jyotish_dashas::vimshottari_rows(eph, jd_ut, tz, depth, tribhagi)`
//! (the entry point takes a UT JD plus tz directly) + `pivot_periods`.
//! ISO: YYYY-MM-DDTHH:MM:SS (fractional hour rounded to seconds).
//! Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_dashas::{pivot_periods, vimshottari_rows};
use jyotish_ephem::{AyanamsaMode, SwissEphemeris};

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

fn end_str(end: &Option<(i64, i64, i64, f64)>) -> String {
    match end {
        Some(t) => iso(*t),
        None => "-".to_string(),
    }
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
        if toks.len() == 5 && toks[0] == "V" {
            let parsed = (
                toks[1].parse::<f64>(),
                toks[2].parse::<f64>(),
                toks[3].parse::<u32>(),
                toks[4].parse::<u32>(),
            );
            if let (Ok(jd_ut), Ok(tz), Ok(depth), Ok(trib)) = parsed {
                match vimshottari_rows(&eph, jd_ut, tz, depth, trib == 1) {
                    Ok((balance, rows)) => {
                        let pivot = pivot_periods(&rows, depth);
                        out.push(format!(
                            "BAL {} {} {} {:.6}",
                            balance.balance_ymd.0,
                            balance.balance_ymd.1,
                            balance.balance_ymd.2,
                            balance.balance_years
                        ));
                        for md in &pivot {
                            out.push(format!(
                                "MD {} {} {}",
                                md.lord,
                                iso(md.start),
                                end_str(&md.end)
                            ));
                        }
                        if let Some(first) = pivot.first() {
                            for ad in &first.antardashas {
                                out.push(format!(
                                    "AD {} {} {}",
                                    ad.lord,
                                    iso(ad.start),
                                    end_str(&ad.end)
                                ));
                            }
                        }
                        for row in &rows {
                            let dur = match row.duration_years {
                                Some(d) => format!("{:.10}", d),
                                None => "-".to_string(),
                            };
                            out.push(format!("ROW {} {}", row.lords.join("/"), dur));
                        }
                    }
                    Err(e) => out.push(format!("ERR {}", e)),
                }
            } else {
                out.push("ERR malformed V arguments".to_string());
            }
        } else {
            eprintln!("parity_dasha: ignoring malformed input: {:?}", line);
            continue;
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
