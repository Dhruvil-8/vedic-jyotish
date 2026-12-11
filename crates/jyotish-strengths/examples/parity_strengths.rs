// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parity harness for jyotish-strengths (verification only; not library API).
//!
//! stdin protocol (one query per line, flushed per answer):
//!   `S <jd_ut> <tz_hours> <lat_deg> <lon_deg> <lagna_deg>`
//!
//! stdout: one block per query terminated by `END`. Lines:
//!   `SHAD <Planet> <sthana> <kaala> <dig> <cheshta> <naisargika> <drik> <total_shashtiamsa> <total_rupas> <strength_ratio_raw>`
//!   `PANCHA <Planet> <value>`
//!   `DWADSA <Planet> <int>`
//!   `HARSHA <Planet> <int>`
//!   `BHAVA <house> <total_shashtiamsa> <rupas> <ratio_raw>`
//!   `BHAVA_DRISHTI <house> <value>`
//!   `ASPECT <rowPlanet> <colPlanet> <value>`  (all 9x9; comparator gates Sun/Jupiter rows)
//! Floats printed with 6 decimal places. On error: `ERR <msg>` then `END`.

use std::io::{self, BufRead, Write};

use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
use jyotish_strengths::{
    bhava_bala, bhava_drishti_bala, dwadhasa_vargeeya_bala, harsha_bala, pancha_vargeeya_bala,
    planet_aspect_relationship_table, shadbala, PLANET_NAMES,
};

const EPHE_PATH: &str = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";

fn handle(eph: &SwissEphemeris, v: &[f64]) -> Vec<String> {
    let (jd_ut, tz, lat, lon, lagna) = (v[0], v[1], v[2], v[3], v[4]);
    let mut out: Vec<String> = Vec::new();
    let fill = |out: &mut Vec<String>| -> Result<(), String> {
        let shad = shadbala(eph, jd_ut, tz, lat, lon, lagna)?;
        for name in PLANET_NAMES.iter().take(7) {
            let r = &shad.per_planet[*name];
            out.push(format!(
                "SHAD {} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                name,
                r.sthana_bala,
                r.kaala_bala,
                r.dig_bala,
                r.cheshta_bala,
                r.naisargika_bala,
                r.drik_bala,
                r.total_shashtiamsa,
                r.total_rupas,
                r.strength_ratio_raw
            ));
        }
        let pancha = pancha_vargeeya_bala(eph, jd_ut)?;
        for name in PLANET_NAMES.iter().take(7) {
            out.push(format!("PANCHA {} {:.6}", name, pancha[*name]));
        }
        let dwadsa = dwadhasa_vargeeya_bala(eph, jd_ut)?;
        for name in PLANET_NAMES.iter().take(7) {
            out.push(format!("DWADSA {} {}", name, dwadsa[*name]));
        }
        let harsha = harsha_bala(eph, jd_ut, tz, lat, lon, lagna, 1)?;
        for name in PLANET_NAMES.iter().take(7) {
            out.push(format!("HARSHA {} {}", name, harsha[*name]));
        }
        let bhava = bhava_bala(eph, jd_ut, tz, lat, lon, lagna)?;
        for r in &bhava.per_house {
            out.push(format!(
                "BHAVA {} {:.6} {:.6} {:.6}",
                r.house, r.total_shashtiamsa, r.rupas, r.ratio_raw
            ));
        }
        let drishti = bhava_drishti_bala(eph, jd_ut, lat, lagna)?;
        for r in &drishti {
            out.push(format!("BHAVA_DRISHTI {} {:.6}", r.house, r.value));
        }
        let aspect = planet_aspect_relationship_table(eph, jd_ut)?;
        for (i, row) in aspect.iter().enumerate() {
            for (j, val) in row.iter().enumerate() {
                out.push(format!(
                    "ASPECT {} {} {:.6}",
                    PLANET_NAMES[i], PLANET_NAMES[j], val
                ));
            }
        }
        Ok(())
    };
    if let Err(e) = fill(&mut out) {
        out.push(format!("ERR {e}"));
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
        let out: Vec<String> = if toks.first().copied() == Some("S") && toks.len() == 6 {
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
