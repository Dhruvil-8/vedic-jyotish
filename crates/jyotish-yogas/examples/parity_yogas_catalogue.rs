// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for yogas omissions closure (not library API).
//!
//! Protocol (one query per line):
//!   CAT <lagna_sign> <n> <pid>,<sign>,<deg> ...
//!   TIT <tithi> <lagna_sign> <n> <pid>,<sign>,<deg> ...
//!   PP  <lagna_sign> <n> <pid>,<sign>,<deg> ...
//!   RAJA <lagna_sign> <n> <pid>,<sign>,<deg> ...
//!   PAIRS <lagna_sign> <n> <pid>,<sign>,<deg> ...
//! Returns one line per detected yoga `name planet1,planet2` (or
//! `PAIR a b`), then `END`. Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_yogas::{
    detect_classical_yogas, detect_classical_yogas_catalogue, detect_classical_yogas_with_tithi,
    detect_raja_yogas, raja_yoga_pairs, ChartPosition, DetectedYoga,
};

fn fmt_yogas(out: &mut Vec<String>, ys: &[DetectedYoga]) {
    for y in ys {
        out.push(format!("{} {}", y.name, y.planets.join(",")));
    }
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
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mode = toks[0];
        let (lagna, positions, tithi): (usize, Vec<ChartPosition>, usize) = match mode {
            "CAT" | "PP" | "RAJA" | "PAIRS" => {
                let lagna: usize = toks[1].parse().unwrap_or(0);
                let n: usize = toks[2].parse().unwrap_or(0);
                let mut ps = Vec::new();
                for t in &toks[3..3 + n.min(toks.len().saturating_sub(3))] {
                    let f: Vec<&str> = t.split(',').collect();
                    if f.len() == 3 {
                        if let (Ok(p), Ok(s), Ok(d)) = (
                            f[0].parse::<u8>(),
                            f[1].parse::<usize>(),
                            f[2].parse::<f64>(),
                        ) {
                            ps.push(ChartPosition {
                                planet: p,
                                sign_idx: s,
                                degree: d,
                            });
                        }
                    }
                }
                (lagna, ps, 1)
            }
            "TIT" => {
                let tithi: usize = toks[1].parse().unwrap_or(1);
                let lagna: usize = toks[2].parse().unwrap_or(0);
                let n: usize = toks[3].parse().unwrap_or(0);
                let mut ps = Vec::new();
                for t in &toks[4..4 + n.min(toks.len().saturating_sub(4))] {
                    let f: Vec<&str> = t.split(',').collect();
                    if f.len() == 3 {
                        if let (Ok(p), Ok(s), Ok(d)) = (
                            f[0].parse::<u8>(),
                            f[1].parse::<usize>(),
                            f[2].parse::<f64>(),
                        ) {
                            ps.push(ChartPosition {
                                planet: p,
                                sign_idx: s,
                                degree: d,
                            });
                        }
                    }
                }
                (lagna, ps, tithi)
            }
            _ => continue,
        };
        let mut out: Vec<String> = Vec::new();
        match mode {
            "CAT" => fmt_yogas(
                &mut out,
                &detect_classical_yogas_catalogue(&positions, lagna),
            ),
            "TIT" => fmt_yogas(
                &mut out,
                &detect_classical_yogas_with_tithi(&positions, lagna, tithi),
            ),
            "PP" => fmt_yogas(&mut out, &detect_classical_yogas(&positions, lagna)),
            "RAJA" => fmt_yogas(&mut out, &detect_raja_yogas(&positions, lagna)),
            "PAIRS" => {
                for (a, b) in raja_yoga_pairs(&positions, lagna) {
                    out.push(format!("PAIR {} {}", a, b));
                }
            }
            _ => {}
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
