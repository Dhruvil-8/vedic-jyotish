// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parity harness for the jyotish-panchanga extended API (verification only).
//!
//! stdin protocol (one query per line, flushed per answer):
//!   `X <jd_ut> <tz_hours> <lat_deg> <lon_deg>`
//! stdout: one block per query terminated by `END`. Lines:
//!   `MOONRISE <jd_ut:.6>`
//!   `MOONSET <jd_ut:.6>`
//!   `LUNAR <index> <adhika0/1> <nija0/1> <name>`
//!   `SAMV <index> <name>`
//!   `KAALA <rahu_s> <rahu_e> <yama_s> <yama_e> <gulika_s> <gulika_e>` (local HH:MM:SS)
//!   `DURM <s>-<e>;<s>-<e>;...` (local HH:MM:SS pairs)
//!   `SHUBHA <planet,...> <first_s> <first_e>` (24 names, local HH:MM:SS)
//!   `ABHIJIT <s> <e>` (local HH:MM:SS)
//!   `AMRITCOUNT <n>`
//! On error: `ERR <msg>` then `END`.

use std::io::{self, BufRead, Write};

use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
use jyotish_panchanga::panchanga_extended_at;

const EPHE_PATH: &str = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";

/// Local HH:MM:SS of a UT JD at tz (mirrors the crate tests' local_hour).
fn local_hms(jd_ut: f64, tz_hours: f64) -> String {
    let secs = (((jd_ut + tz_hours / 24.0 + 0.5).rem_euclid(1.0)) * 86400.0).round() as i64;
    let secs = secs.rem_euclid(86400);
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn handle(eph: &SwissEphemeris, v: &[f64]) -> Vec<String> {
    let (jd_ut, tz, lat, lon) = (v[0], v[1], v[2], v[3]);
    let mut out: Vec<String> = Vec::new();
    match panchanga_extended_at(eph, jd_ut, lat, lon, tz) {
        Ok(ext) => {
            out.push(format!("MOONRISE {:.6}", ext.moonrise_jd_ut));
            out.push(format!("MOONSET {:.6}", ext.moonset_jd_ut));
            out.push(format!(
                "LUNAR {} {} {} {}",
                ext.lunar_month.index,
                ext.lunar_month.adhika_maasa as u8,
                ext.lunar_month.nija_maasa as u8,
                ext.lunar_month.name()
            ));
            out.push(format!(
                "SAMV {} {}",
                ext.samvatsara_index,
                ext.samvatsara_name()
            ));
            let k = &ext.kaala_windows;
            out.push(format!(
                "KAALA {} {} {} {} {} {}",
                local_hms(k.rahu_kaalam.0, tz),
                local_hms(k.rahu_kaalam.1, tz),
                local_hms(k.yamagandam.0, tz),
                local_hms(k.yamagandam.1, tz),
                local_hms(k.gulikai.0, tz),
                local_hms(k.gulikai.1, tz)
            ));
            let durm: Vec<String> = ext
                .durmuhurtam
                .iter()
                .map(|(s, e)| format!("{}-{}", local_hms(*s, tz), local_hms(*e, tz)))
                .collect();
            out.push(format!("DURM {}", durm.join(";")));
            let names: Vec<&str> = ext.shubha_hora.iter().map(|w| w.planet_name).collect();
            let (fs, fe) = match ext.shubha_hora.first() {
                Some(w) => (local_hms(w.start_jd_ut, tz), local_hms(w.end_jd_ut, tz)),
                None => ("--:--:--".to_string(), "--:--:--".to_string()),
            };
            out.push(format!("SHUBHA {} {} {}", names.join(","), fs, fe));
            out.push(format!(
                "ABHIJIT {} {}",
                local_hms(ext.abhijit_muhurta.0, tz),
                local_hms(ext.abhijit_muhurta.1, tz)
            ));
            out.push(format!("AMRITCOUNT {}", ext.amrit_kaalam.len()));
        }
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
        let out: Vec<String> = if toks.first().copied() == Some("X") && toks.len() == 5 {
            let vals: Option<Vec<f64>> = toks[1..].iter().map(|t| t.parse().ok()).collect();
            match vals {
                Some(v) => handle(&eph, &v),
                None => vec![format!("ERR malformed numbers: {line}"), "END".into()],
            }
        } else {
            vec![format!("ERR malformed input: {line}"), "END".into()]
        };
        for l in &out {
            if writeln!(stdout, "{l}").is_err() {
                return;
            }
        }
        let _ = stdout.flush();
    }
}
