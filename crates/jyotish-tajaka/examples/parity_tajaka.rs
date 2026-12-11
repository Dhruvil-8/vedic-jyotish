// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Tajaka module (not library API).
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `T <jd_ut> <tz> <lat> <lon> <target_year>`
//! Builds `SwissEphemeris` (Lahiri, EPHE_DIR env or the PyJHora-HF ephe
//! dir) and calls `tajaka_annual`. Output:
//!   `PRAVESH <iso>`  `LAGNA <sign> <lon:.6>`  `MUNTHA <sign_idx>`
//!   `LORD <raw_or_-> <error_or_->`
//!   `PL <name> <sign> <full:.6> <house> <retro0/1>`  (x9)
//!   `SAHAM <name> <lon:.6>`                          (x36)
//!   `YOGAKEYS <comma-joined non-empty service_view keys | ->`
//!   `END`
//! Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_core::{jd_ut_to_local_tuple, SIGN_CODES};
use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
use jyotish_tajaka::tajaka_annual;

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
        if toks.len() != 6 || toks[0] != "T" {
            eprintln!("parity_tajaka: ignoring malformed input: {:?}", line);
            continue;
        }
        let parsed = (
            toks[1].parse::<f64>(),
            toks[2].parse::<f64>(),
            toks[3].parse::<f64>(),
            toks[4].parse::<f64>(),
            toks[5].parse::<i64>(),
        );
        let mut out: Vec<String> = Vec::new();
        if let (Ok(jd_ut), Ok(tz), Ok(lat), Ok(lon), Ok(target_year)) = parsed {
            match tajaka_annual(&eph, jd_ut, tz, target_year, lat, lon) {
                Ok(annual) => {
                    let c = &annual.chart;
                    out.push(format!(
                        "PRAVESH {}",
                        iso(jd_ut_to_local_tuple(c.pravesh_jd_ut, tz))
                    ));
                    out.push(format!(
                        "LAGNA {} {:.6}",
                        SIGN_CODES[c.lagna_sign], c.lagna_longitude_deg
                    ));
                    out.push(format!("MUNTHA {}", c.muntha_sign));
                    let raw = c
                        .lord_of_year_raw
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "-".to_string());
                    let err = c
                        .lord_of_year_error
                        .clone()
                        .unwrap_or_else(|| "-".to_string());
                    out.push(format!("LORD {} {}", raw, err));
                    for p in &c.planets {
                        out.push(format!(
                            "PL {} {} {:.6} {} {}",
                            p.name,
                            p.sign_code,
                            p.full_degree,
                            p.house_from_annual_lagna,
                            p.retrograde as u8
                        ));
                    }
                    for (name, lon) in &annual.sahams {
                        out.push(format!("SAHAM {} {:.6}", name, lon));
                    }
                    let detected = annual.yogas_detected();
                    let keys: Vec<&str> = detected
                        .iter()
                        .filter(|(_, v)| !v.is_empty())
                        .map(|(k, _)| k.as_str())
                        .collect();
                    out.push(format!(
                        "YOGAKEYS {}",
                        if keys.is_empty() {
                            "-".to_string()
                        } else {
                            keys.join(",")
                        }
                    ));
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
