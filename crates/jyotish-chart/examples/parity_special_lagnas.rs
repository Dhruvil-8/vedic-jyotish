// SPDX-License-Identifier: AGPL-3.0-or-later
//! Verification harness for extended special lagnas + Karakamsa
//! (not library API).
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `SL <jd_ut> <tz_hours> <lat_deg> <lon_deg>`
//! The harness builds a Lahiri/Mean `SwissEphemeris` (ephe path from
//! env `JHORA_EPHE_DIR`, default
//! `D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`), calls
//! `extended_special_lagnas_at(..., special_lagna_continuity=true)`,
//! `jyotish_panchanga::sunrise_jd_ut`, and builds `PosEntry` values
//! from trait planet longitudes (Sun..Rahu ids 0..7) + the ascendant
//! for `chara_karakas`/`atmakaraka`/`karakamsa_sign`.
//! Output:
//!   `SUNRISE <jd_ut>`
//!   `LAGNA <KEY> <sign> <sign_degree:.6f> <longitude_deg:.6f>`
//!     for KEY in HL GL BL VL PP SL IL BBL
//!   `KARAKA <id,id,...>`   (AK first)
//!   `AK <id>`
//!   `KARAKAMSA <sign>`
//!   `END`
//! Exits on EOF. Driven by parity/check_special_lagnas.py against
//! parity/special_lagnas_vectors.json (see that checker's header).

use std::io::{self, BufRead, Write};

use jyotish_chart::{
    ascendant_at, atmakaraka, chara_karakas, extended_special_lagnas_at, karakamsa_sign, PosEntry,
    SpecialLagna,
};
use jyotish_ephem::{AyanamsaMode, Ephemeris as _, SwissEphemeris};

fn sign_degree(lon: f64) -> (usize, f64) {
    let l = lon.rem_euclid(360.0);
    let s = ((l / 30.0).floor() as usize) % 12;
    (s, l - s as f64 * 30.0)
}

fn fmt_lagna(out: &mut impl Write, key: &str, lagna: &SpecialLagna) {
    writeln!(
        out,
        "LAGNA {} {} {:.6} {:.6}",
        key, lagna.sign_idx, lagna.sign_degree, lagna.longitude_deg
    )
    .ok();
}

fn main() {
    let ephe_dir = std::env::var("JHORA_EPHE_DIR")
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
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() != 5 || fields[0] != "SL" {
            eprintln!(
                "parity_special_lagnas: ignoring malformed input: {:?}",
                line
            );
            continue;
        }
        let parse = |i: usize| fields[i].parse::<f64>().unwrap_or(0.0);
        let (jd_ut, tz, lat, lon) = (parse(1), parse(2), parse(3), parse(4));

        match jyotish_panchanga::sunrise_jd_ut(&eph, jd_ut, lat, lon, tz) {
            Ok(sunrise) => {
                writeln!(stdout, "SUNRISE {:.9}", sunrise).ok();
            }
            Err(e) => {
                writeln!(stdout, "ERR sunrise {e}").ok();
            }
        }

        match extended_special_lagnas_at(&eph, jd_ut, lat, lon, tz, true) {
            Ok(all) => {
                fmt_lagna(&mut stdout, "HL", &all.hora);
                fmt_lagna(&mut stdout, "GL", &all.ghati);
                fmt_lagna(&mut stdout, "BL", &all.bhava);
                fmt_lagna(&mut stdout, "VL", &all.vighati);
                fmt_lagna(&mut stdout, "PP", &all.pranapada);
                fmt_lagna(&mut stdout, "SL", &all.sree);
                fmt_lagna(&mut stdout, "IL", &all.indu);
                fmt_lagna(&mut stdout, "BBL", &all.bhrigu_bindhu);
            }
            Err(e) => {
                writeln!(stdout, "ERR lagnas {e}").ok();
            }
        }

        // Chara karakas from trait longitudes Sun..Rahu + ascendant.
        let asc = ascendant_at(&eph, jd_ut, lat, lon).unwrap_or(0.0);
        let (asc_sign, asc_deg) = sign_degree(asc);
        let mut positions: Vec<PosEntry> = vec![PosEntry {
            planet: 9,
            sign_idx: asc_sign,
            degree: asc_deg,
        }];
        for id in 0..=7u8 {
            if let Ok(lon_deg) = eph.planet_longitude(jd_ut, id) {
                let (s, d) = sign_degree(lon_deg);
                positions.push(PosEntry {
                    planet: id,
                    sign_idx: s,
                    degree: d,
                });
            }
        }
        let karakas = chara_karakas(&positions);
        writeln!(
            stdout,
            "KARAKA {}",
            karakas
                .iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(",")
        )
        .ok();
        writeln!(stdout, "AK {}", atmakaraka(&positions).unwrap_or(255)).ok();
        writeln!(
            stdout,
            "KARAKAMSA {}",
            karakamsa_sign(&positions)
                .map(|s| s.to_string())
                .unwrap_or_else(|| "-1".into())
        )
        .ok();
        writeln!(stdout, "END").ok();
        stdout.flush().ok();
    }
}
