// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parity harness for the place-aware varnada/chakra rasi dashas
//! (verification only; not library API).
//!
//! stdin protocol (one query per line, answer flushed per query, blocks
//! terminated by `END`):
//!   `VC <jd_ut> <tz_hours> <lat_deg> <lon_deg> <lagna_deg> <system> [depth]`
//!       -> `rasi_dasha_rows_at_place` (depth defaults to 1)
//!   `VN <jd_ut> <tz_hours> <lagna_deg> <system> [depth]`
//!       -> plain `rasi_dasha_rows` (depth defaults to 1); varnada/chakra
//!          are expected to Err mentioning `at_place`
//! stdout per successful query:
//!   `ROW <lords csv> <start_iso> <dur:.6|- >`  (dur token is `-` when None)
//! On error: `ERR <msg>`, then `END`.

use std::io::{self, BufRead, Write};

use jyotish_dashas::DashaRow;
use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
use jyotish_rasi_dashas::{rasi_dasha_rows, rasi_dasha_rows_at_place};

const EPHE_PATH: &str = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";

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

fn p_f64(tok: &str) -> Option<f64> {
    tok.parse().ok()
}

fn handle(eph: &SwissEphemeris, toks: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let result = match toks.first().copied() {
        Some("VC") if toks.len() == 7 || toks.len() == 8 => {
            let depth = if toks.len() == 8 {
                toks[7].parse::<u32>().unwrap_or(1)
            } else {
                1
            };
            match (
                p_f64(toks[1]),
                p_f64(toks[2]),
                p_f64(toks[3]),
                p_f64(toks[4]),
                p_f64(toks[5]),
            ) {
                (Some(jd), Some(tz), Some(lat), Some(lon), Some(lagna)) => {
                    rasi_dasha_rows_at_place(eph, jd, tz, lat, lon, lagna, toks[6], depth)
                }
                _ => Err(format!("malformed VC numbers: {}", toks.join(" "))),
            }
        }
        Some("VN") if toks.len() == 5 || toks.len() == 6 => {
            let depth = if toks.len() == 6 {
                toks[5].parse::<u32>().unwrap_or(1)
            } else {
                1
            };
            match (p_f64(toks[1]), p_f64(toks[2]), p_f64(toks[3])) {
                (Some(jd), Some(tz), Some(lagna)) => {
                    rasi_dasha_rows(eph, jd, tz, lagna, toks[4], depth)
                }
                _ => Err(format!("malformed VN numbers: {}", toks.join(" "))),
            }
        }
        _ => Err(format!("malformed input: {}", toks.join(" "))),
    };
    match result {
        Ok(rows) => out.extend(rows_to_lines(&rows)),
        Err(e) => out.push(format!("ERR {e}")),
    }
    out.push("END".to_string());
    out
}

fn main() {
    let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, EPHE_PATH);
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
        for l in handle(&eph, &toks) {
            if writeln!(stdout, "{l}").is_err() {
                return;
            }
        }
        let _ = stdout.flush();
    }
}
