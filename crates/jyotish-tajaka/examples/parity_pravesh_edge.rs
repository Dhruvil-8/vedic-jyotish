//! Pravesh edge parity harness (stdin protocol, used by
//! `parity/check_tajaka_edges.py`).
//!
//! Reads lines `PE <jd_ut_birth> <tz> <lat> <lon> <years>` from stdin
//! (one case per line, blank lines ignored) and prints one line per
//! case: the Rust varsha-pravesh JD (UT) formatted to 6 decimal
//! places, computed via the public `annual_chart_at_place` entry
//! point on the real Swiss backend (Lahiri). On error prints
//! `ERR <message>`.
//!
//! Ephemeris directory: `$JHORA_EPHE_DIR`, else the PyJHora default
//! `D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.

use jyotish_core::jd_ut_to_local_tuple;
use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
use std::io::{BufRead, Write};

fn main() {
    let ephe_dir = std::env::var("JHORA_EPHE_DIR")
        .unwrap_or_else(|_| r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe".to_string());
    let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, ephe_dir);
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        if parts[0] != "PE" || parts.len() != 6 {
            writeln!(out, "ERR bad-input: {line}").unwrap();
            continue;
        }
        let parse = |s: &str| s.parse::<f64>().map_err(|e| e.to_string());
        let result = (|| -> Result<f64, String> {
            let birth_ut = parse(parts[1])?;
            let tz = parse(parts[2])?;
            let lat = parse(parts[3])?;
            let lon = parse(parts[4])?;
            let years: i64 = parts[5].parse::<i64>().map_err(|e| e.to_string())?;
            let birth_year = jd_ut_to_local_tuple(birth_ut, tz).0;
            let target_year = birth_year + years - 1;
            let chart =
                jyotish_tajaka::annual_chart_at_place(&eph, birth_ut, tz, target_year, lat, lon)?;
            Ok(chart.pravesh_jd_ut)
        })();
        match result {
            Ok(jd) => writeln!(out, "{jd:.6}").unwrap(),
            Err(e) => writeln!(out, "ERR {e}").unwrap(),
        }
        out.flush().unwrap();
    }
}
