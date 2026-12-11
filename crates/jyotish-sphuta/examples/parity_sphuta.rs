// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Sphuta/Dosha/Argala module.
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `S <jd_ut> <tz> <lat> <lon> <lagna_deg> <gulika_deg_or_-1>`
//! Builds `SwissEphemeris::with_ephe_path(Lahiri, EPHE_DIR)` (env or the
//! PyJHora-HF ephe dir); `BirthCtx::with_gulika` when gulika >= 0 else
//! `BirthCtx::new` (internal route). Calls `sphutas()`, `doshas()` and
//! `argala()` over positions built in-harness from trait longitudes
//! (planets 0..=8) plus a lagna entry (planet 9) from `lagna_deg`.
//! Output:
//!   `SPH <name> <longitude_deg:.6>`   (present sphutas, SPHUTA_LIST order)
//!   `SKIP <comma names | ->`
//!   `DOSHA kala_sarpa=<0/1> manglik=<p>,<has_exc>,[<idx,...>] pitru=<p>,[<idx,...>] guru_chandala=<p>,<jup_strong> kalathra=<0/1> ghata=<0/1> shrapit=<0/1> ganda_moola=<0/1> moon=<nak_name>:<pada>`
//!   `ARG <house> <sign> A:<2nd csv>|<4th>|<5th>|<11th> V:<12th>|<10th>|<9th>|<3rd>`
//!   `END`
//! Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_ephem::{AyanamsaMode, Ephemeris, SwissEphemeris};
use jyotish_sphuta::{
    argala, doshas, sphutas, BirthCtx, ChartPosition, ARGALA_HOUSES, ARGALA_LABELS, SPHUTA_LIST,
    VIRODHARGALA_HOUSES, VIRODHARGALA_LABELS,
};

fn b01(b: bool) -> u8 {
    b as u8
}

fn fmt_idx_list(v: &[u8]) -> String {
    format!(
        "[{}]",
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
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
        if toks.len() != 7 || toks[0] != "S" {
            eprintln!("parity_sphuta: ignoring malformed input: {:?}", line);
            continue;
        }
        let parsed = (
            toks[1].parse::<f64>(),
            toks[2].parse::<f64>(),
            toks[3].parse::<f64>(),
            toks[4].parse::<f64>(),
            toks[5].parse::<f64>(),
            toks[6].parse::<f64>(),
        );
        let (jd_ut, tz, lat, lon, lagna_deg, gulika_deg) = match parsed {
            (Ok(a), Ok(b), Ok(c), Ok(d), Ok(e), Ok(f)) => (a, b, c, d, e, f),
            _ => {
                eprintln!("parity_sphuta: ignoring malformed numbers: {:?}", line);
                continue;
            }
        };

        let ctx = if gulika_deg >= 0.0 {
            BirthCtx::with_gulika(jd_ut, tz, lat, lon, lagna_deg, gulika_deg)
        } else {
            BirthCtx::new(jd_ut, tz, lat, lon, lagna_deg)
        };

        let mut out: Vec<String> = Vec::new();
        let (values, skipped) = sphutas(&eph, &ctx);
        for name in SPHUTA_LIST {
            if let Some(v) = values.get(name) {
                out.push(format!("SPH {} {:.6}", name, v.longitude_deg));
            }
        }
        out.push(format!(
            "SKIP {}",
            if skipped.is_empty() {
                "-".to_string()
            } else {
                skipped.join(",")
            }
        ));

        // Positions for doshas/argala: lagna entry first (Python order),
        // then planets 0..=8 from the trait; failed/non-finite skipped.
        let mut positions: Vec<ChartPosition> = vec![ChartPosition::from_longitude(9, lagna_deg)];
        for p in 0..=8u8 {
            if let Ok(lon) = eph.planet_longitude(jd_ut, p) {
                if lon.is_finite() {
                    positions.push(ChartPosition::from_longitude(p, lon));
                }
            }
        }
        let d = doshas(&positions);
        let moon_str = match (d.moon_nakshatra_name, d.moon_nakshatra_pada) {
            // Nakshatra names may contain spaces ("Purva Ashadha"); encode
            // with '_' so the DOSHA line stays whitespace-tokenisable.
            (Some(n), Some(pada)) => format!("{}:{}", n.replace(' ', "_"), pada),
            _ => "-".to_string(),
        };
        let pitru_str = format!(
            "{},{}",
            b01(d.pitru_dosha.present),
            fmt_idx_list(&d.pitru_dosha.condition_indices)
        );
        out.push(format!(
            "DOSHA kala_sarpa={} manglik={},{},{} pitru={} guru_chandala={},{},{} kalathra={} ghata={} shrapit={} ganda_moola={} moon={}",
            b01(d.kala_sarpa),
            b01(d.manglik.present),
            b01(d.manglik.has_exceptions),
            fmt_idx_list(&d.manglik.exception_indices),
            pitru_str,
            b01(d.guru_chandala.present),
            b01(d.guru_chandala.jupiter_stronger),
            d.guru_chandala
                .conjunct_planet
                .map(|c| c.to_string())
                .unwrap_or_else(|| "-".to_string()),
            b01(d.kalathra),
            b01(d.ghata),
            b01(d.shrapit),
            b01(d.ganda_moola),
            moon_str
        ));

        for h in argala(&positions) {
            let a_slots: Vec<String> = ARGALA_LABELS
                .iter()
                .map(|lbl| h.argala.get(*lbl).map(|v| v.join(",")).unwrap_or_default())
                .collect();
            let v_slots: Vec<String> = VIRODHARGALA_LABELS
                .iter()
                .map(|lbl| {
                    h.virodhargala
                        .get(*lbl)
                        .map(|v| v.join(","))
                        .unwrap_or_default()
                })
                .collect();
            let _ = (ARGALA_HOUSES, VIRODHARGALA_HOUSES);
            out.push(format!(
                "ARG {} {} A:{} V:{}",
                h.house,
                h.sign,
                a_slots.join("|"),
                v_slots.join("|")
            ));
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
