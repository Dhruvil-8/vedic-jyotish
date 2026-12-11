// SPDX-License-Identifier: AGPL-3.0-or-later
//! Verification harness for the chart-remainder items (not library API).
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `R <ascendant_deg> <lon0,...,lon8>`
//!     ascendant_deg: full ascendant longitude (degrees, any finite value)
//!     lon0..lon8:    full longitudes of Sun..Ketu (9 comma-separated)
//! Output (one block per query):
//!   `GRAHA <sign0,...,sign9>`            Lagna sign first, then Sun..Ketu
//!   `STRONG <r1>-<r2>:<result>;...`      pairs (0,7),(2,5),(8,11),(1,6),(9,10)
//!   `SHIFTED <sign0,...,sign9>`          bhava_shifted_positions default
//!   `SHIFTED_START <sign0,...,sign9>`    bhava_shifted_positions(starts=true)
//!   `SPAN <method> <rasi0,...,rasi11>|<triples>|<planets>`
//!     method in kn_rao_start | whole_sign | nakshatra_pada_middle_true |
//!     nakshatra_pada_middle_false | vehlow
//!     triples: `start,mid,end;...` per house, degrees with 6 decimals
//!     planets: ids per house `;`-separated (9 = Lagna), `~` = empty house
//!   `END`
//! Exits on EOF. Uses only jyotish-chart's public API + std.
//! Driven by parity/check_chart_remainder.py against
//! parity/chart_remainder_vectors.json (see that checker's header).

use std::io::{self, BufRead, Write};

use jyotish_chart::{
    bhava_shifted_positions, bhava_spans_kn_rao_start_at_ascendant, bhava_spans_nakshatra_pada,
    bhava_spans_vehlow, bhava_spans_whole_sign, graha_arudha_signs, stronger_rasi, BhavaSpan,
    PosEntry,
};

const STRONG_PAIRS: [(usize, usize); 5] = [(0, 7), (2, 5), (8, 11), (1, 6), (9, 10)];

fn sign_degree(lon: f64) -> (usize, f64) {
    let l = lon.rem_euclid(360.0);
    let s = ((l / 30.0).floor() as usize) % 12;
    (s, l - s as f64 * 30.0)
}

fn fmt_spans(name: &str, spans: &[BhavaSpan]) -> String {
    let rasi: Vec<String> = spans.iter().map(|s| s.rasi_idx.to_string()).collect();
    let triples: Vec<String> = spans
        .iter()
        .map(|s| {
            format!(
                "{:.6},{:.6},{:.6}",
                s.begin.longitude_deg, s.madhya.longitude_deg, s.end.longitude_deg
            )
        })
        .collect();
    let planets: Vec<String> = spans
        .iter()
        .map(|s| {
            if s.planets.is_empty() {
                "~".to_string()
            } else {
                s.planets
                    .iter()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            }
        })
        .collect();
    format!(
        "SPAN {} {}|{}|{}",
        name,
        rasi.join(","),
        triples.join(";"),
        planets.join(";")
    )
}

fn main() {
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
        let mut parts = line.splitn(2, ' ');
        let mode = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("");
        if mode != "R" {
            eprintln!(
                "parity_chart_remainder: ignoring malformed input: {:?}",
                line
            );
            continue;
        }
        let mut nums = rest.splitn(2, ' ');
        let asc: f64 = nums.next().unwrap_or("").parse().unwrap_or(0.0);
        let lons: Vec<f64> = nums
            .next()
            .unwrap_or("")
            .split(',')
            .map(|t| t.trim().parse().unwrap_or(0.0))
            .collect();
        if lons.len() != 9 {
            eprintln!(
                "parity_chart_remainder: expected 9 planet longitudes, got {:?}",
                line
            );
            continue;
        }

        let (asc_sign, asc_deg) = sign_degree(asc);
        let mut positions: Vec<PosEntry> = Vec::with_capacity(10);
        positions.push(PosEntry {
            planet: 9,
            sign_idx: asc_sign,
            degree: asc_deg,
        });
        let mut planets: Vec<(u8, f64)> = vec![(9, asc)];
        for (i, &lon) in lons.iter().enumerate() {
            let (s, d) = sign_degree(lon);
            positions.push(PosEntry {
                planet: i as u8,
                sign_idx: s,
                degree: d,
            });
            planets.push((i as u8, lon));
        }

        let graha = graha_arudha_signs(&positions);
        writeln!(
            stdout,
            "GRAHA {}",
            graha
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(",")
        )
        .ok();
        let strong: Vec<String> = STRONG_PAIRS
            .iter()
            .map(|&(a, b)| format!("{}-{}:{}", a, b, stronger_rasi(&positions, a, b)))
            .collect();
        writeln!(stdout, "STRONG {}", strong.join(";")).ok();
        for (label, starts) in [("SHIFTED", false), ("SHIFTED_START", true)] {
            let shifted = bhava_shifted_positions(&positions, starts);
            writeln!(
                stdout,
                "{} {}",
                label,
                shifted
                    .iter()
                    .map(|e| e.sign_idx.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
            .ok();
        }
        writeln!(
            stdout,
            "{}",
            fmt_spans(
                "kn_rao_start",
                &bhava_spans_kn_rao_start_at_ascendant(asc, &planets)
            )
        )
        .ok();
        writeln!(
            stdout,
            "{}",
            fmt_spans("whole_sign", &bhava_spans_whole_sign(asc, &planets))
        )
        .ok();
        writeln!(
            stdout,
            "{}",
            fmt_spans(
                "nakshatra_pada_middle_true",
                &bhava_spans_nakshatra_pada(asc, &planets, true)
            )
        )
        .ok();
        writeln!(
            stdout,
            "{}",
            fmt_spans(
                "nakshatra_pada_middle_false",
                &bhava_spans_nakshatra_pada(asc, &planets, false)
            )
        )
        .ok();
        writeln!(
            stdout,
            "{}",
            fmt_spans("vehlow", &bhava_spans_vehlow(asc, &planets, true))
        )
        .ok();
        writeln!(stdout, "END").ok();
        stdout.flush().ok();
    }
}
