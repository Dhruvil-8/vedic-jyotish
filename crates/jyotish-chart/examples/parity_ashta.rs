// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Ashtakavarga module (not library API).
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `H <tok0,tok1,...,tok11>`  (comma-separated; empty token written `~`)
//!   `P <tok0,tok1,...,tok11>`  (same, but sodhana pindas use RasimanaOption::Pvr)
//! Output:
//!   `BAV <row0;row1;...;row6>`   each row 12 comma-separated ints Sun..Saturn
//!   `SAV <i0,i1,...,i11>`
//!   `SOD <Planet:r,p,s;...>`     Sun..Saturn sodhana pindas
//!   `SODHITA <row0;...;row6>`    sodhita_bav Sun..Saturn
//!   `END`
//! Exits on EOF. Uses only jyotish-chart's public API + std.

use std::io::{self, BufRead, Write};

use jyotish_chart::{get_ashtaka_varga, sodhaya_pindas_detailed, sodhita_bav, RasimanaOption};

const PLANETS: [&str; 7] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
];

fn fmt_rows(rows: &[Vec<i64>]) -> String {
    rows.iter()
        .take(7)
        .map(|r| {
            r.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect::<Vec<_>>()
        .join(";")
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
        if mode != "H" && mode != "P" {
            eprintln!("parity_ashta: ignoring malformed input: {:?}", line);
            continue;
        }
        let house_list: Vec<String> = rest
            .split(',')
            .map(|t| {
                if t == "~" {
                    String::new()
                } else {
                    t.to_string()
                }
            })
            .collect();

        let (bav, sav) = get_ashtaka_varga(&house_list);
        let sodhita = sodhita_bav(&bav, &house_list);
        let option = if mode == "P" {
            RasimanaOption::Pvr
        } else {
            RasimanaOption::Default
        };
        let pindas = sodhaya_pindas_detailed(&bav, &house_list, option);
        let sod = PLANETS
            .iter()
            .enumerate()
            .map(|(i, name)| {
                format!(
                    "{}:{},{},{}",
                    name, pindas.rasi_pindas[i], pindas.graha_pindas[i], pindas.sodhya_pindas[i]
                )
            })
            .collect::<Vec<_>>()
            .join(";");

        let sav_csv = sav
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let mut failed = false;
        for l in [
            format!("BAV {}", fmt_rows(&bav)),
            format!("SAV {}", sav_csv),
            format!("SOD {}", sod),
            format!("SODHITA {}", fmt_rows(&sodhita)),
            "END".to_string(),
        ] {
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
