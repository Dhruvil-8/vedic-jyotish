// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for Module 3 (not part of the library API).
//!
//! Line protocol on stdin/stdout, flushed after every answer:
//!   `E <jd> <planet_u8>` -> `<longitude:.6>` (or `ERR ...`)
//!
//! Uses `SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, dir)` where
//! `dir` is the `EPHE_DIR` environment variable if set, otherwise the
//! PyJHora-HF-Space ephemeris directory. Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_ephem::{AyanamsaMode, Ephemeris, SwissEphemeris};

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
        let out: Option<String> = if toks.len() == 3 && toks[0] == "E" {
            match (toks[1].parse::<f64>(), toks[2].parse::<u8>()) {
                (Ok(jd), Ok(planet)) => match eph.planet_longitude(jd, planet) {
                    Ok(lon) => Some(format!("{:.6}", lon)),
                    Err(e) => Some(format!("ERR {}", e)),
                },
                _ => None,
            }
        } else {
            None
        };

        match out {
            Some(s) => {
                if writeln!(stdout, "{}", s).is_err() || stdout.flush().is_err() {
                    break;
                }
            }
            None => eprintln!("parity_ephem: ignoring malformed input: {:?}", line),
        }
    }
}
