// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Longevity module (not library API).
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `L <jd_ut> <tz> <lat> <lon> <lagna_deg>`
//! (lagna_deg is an extra field vs the brief's 4-token form:
//! `chart_input_from_ephemeris` requires an explicit lagna because the
//! Ephemeris trait has no ascendant query.)
//! Builds `SwissEphemeris` (Lahiri, EPHE_DIR env or the PyJHora-HF ephe
//! dir) and calls `longevity_report_from_ephemeris` + `hora_lagna_deg`.
//! Output:
//!   `CODE <n> <name>`
//!   `HORA <lon:.6>`
//!   `BALA <0/1,0/1,...>`
//!   `ALP <0/1,...>`
//!   `MADH <0/1,...>`
//!   `END`
//! Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
use jyotish_longevity::{hora_lagna_deg, longevity_report_from_ephemeris};

fn bits(v: &[bool]) -> String {
    v.iter()
        .map(|b| if *b { "1" } else { "0" })
        .collect::<Vec<_>>()
        .join(",")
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
        if toks.len() != 6 || toks[0] != "L" {
            eprintln!("parity_longevity: ignoring malformed input: {:?}", line);
            continue;
        }
        let parsed = (
            toks[1].parse::<f64>(),
            toks[2].parse::<f64>(),
            toks[3].parse::<f64>(),
            toks[4].parse::<f64>(),
            toks[5].parse::<f64>(),
        );
        let mut out: Vec<String> = Vec::new();
        if let (Ok(jd_ut), Ok(tz), Ok(lat), Ok(lon), Ok(lagna_deg)) = parsed {
            let report = longevity_report_from_ephemeris(&eph, jd_ut, tz, lat, lon, lagna_deg);
            let hora = hora_lagna_deg(&eph, jd_ut, tz, lat, lon);
            match (report, hora) {
                (Ok(r), Ok(h)) => {
                    out.push(format!(
                        "CODE {} {}",
                        r.life_span_classification_code, r.life_span_classification_name
                    ));
                    out.push(format!("HORA {:.6}", h));
                    out.push(format!("BALA {}", bits(&r.baladrishta_checks)));
                    out.push(format!("ALP {}", bits(&r.alpayu_checks)));
                    out.push(format!("MADH {}", bits(&r.madhyayu_checks)));
                }
                (Err(e), _) => out.push(format!("ERR {}", e)),
                (_, Err(e)) => out.push(format!("ERR {}", e)),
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
