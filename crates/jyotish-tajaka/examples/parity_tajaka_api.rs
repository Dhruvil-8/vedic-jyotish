//! Tajaka endpoint parity harness (stdin protocol, used by
//! `parity/check_tajaka_api.py`).
//!
//! Input lines: `TA <jd_ut> <tz> <lat> <lon> <years_completed>`
//! where `years_completed = target_year - birth_year` (service
//! `years - 1`; 0 = birth year). Output per line:
//!
//! `TA <pravesh_jd_ut:.6> <lagna_lon:.6> <lord_token> <muntha_sign>
//!     <saham_count> <roga:.6|NONE> <yoga_key_count> <keys_csv|->`
//!
//! `lord_token` is the lord-of-year planet id, or `ERR_<message>`
//! with spaces replaced by underscores (e.g. `ERR_KeyError:_8`).
//! On chart-construction error prints `ERR <message>`.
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
        let rendered = if parts[0] != "TA" || parts.len() != 6 {
            format!("ERR bad-input: {}", line.trim())
        } else {
            let parse = |s: &str| s.parse::<f64>().map_err(|e| e.to_string());
            let result = (|| -> Result<String, String> {
                let jd_ut = parse(parts[1])?;
                let tz = parse(parts[2])?;
                let lat = parse(parts[3])?;
                let lon = parse(parts[4])?;
                let years_completed: i64 = parts[5].parse::<i64>().map_err(|e| e.to_string())?;
                let birth_year = jd_ut_to_local_tuple(jd_ut, tz).0;
                let target_year = birth_year + years_completed;
                let annual = jyotish_tajaka::tajaka_annual(&eph, jd_ut, tz, target_year, lat, lon)?;
                let chart = &annual.chart;
                let lord_token = match chart.lord_of_year() {
                    Ok(v) => v.to_string(),
                    Err(e) => format!("ERR_{}", e.replace(' ', "_")),
                };
                let roga = annual
                    .sahams
                    .iter()
                    .find(|(n, _)| n == "roga")
                    .map(|(_, v)| format!("{v:.6}"))
                    .unwrap_or_else(|| "NONE".to_string());
                let keys: Vec<String> = annual
                    .yogas_detected()
                    .into_iter()
                    .map(|(k, _)| k)
                    .collect();
                let keys_csv = if keys.is_empty() {
                    "-".to_string()
                } else {
                    keys.join(",")
                };
                Ok(format!(
                    "TA {:.6} {:.6} {} {} {} {} {} {}",
                    chart.pravesh_jd_ut,
                    chart.lagna_longitude_deg,
                    lord_token,
                    chart.muntha_sign,
                    annual.sahams.len(),
                    roga,
                    keys.len(),
                    keys_csv
                ))
            })();
            match result {
                Ok(s) => s,
                Err(e) => format!("ERR {e}"),
            }
        };
        writeln!(out, "{rendered}").unwrap();
        out.flush().unwrap();
    }
}
