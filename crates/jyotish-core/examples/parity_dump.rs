// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parity harness for `parity/check_vectors.py` (verification only).
//!
//! Line protocol on stdin/stdout (one answer per line, flushed):
//!   `V <lon> <factor>` -> `<sign_index> <degree_in_part:.6>`
//!   `N <lon>`          -> `<nakshatra_index_0based> <pada>`
//!   `M <lon_milli>`    -> `<pada_idx_milli> <nak_idx_milli> <pada_num_milli>`
//! Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_core::varga_sign;
use jyotish_core::{nak_idx_milli, nakshatra_pada, pada_idx_milli, pada_num_milli};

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
        let out: Option<String> = match toks.first().copied() {
            Some("V") if toks.len() == 3 => {
                match (toks[1].parse::<f64>(), toks[2].parse::<u32>()) {
                    (Ok(lon), Ok(factor)) => {
                        let (sign, deg) = varga_sign(lon, factor);
                        Some(format!("{sign} {deg:.6}"))
                    }
                    _ => None,
                }
            }
            Some("N") if toks.len() == 2 => toks[1].parse::<f64>().ok().map(|lon| {
                let (nak, pada) = nakshatra_pada(lon);
                format!("{nak} {pada}")
            }),
            Some("M") if toks.len() == 2 => toks[1].parse::<u64>().ok().map(|lon| {
                format!(
                    "{} {} {}",
                    pada_idx_milli(lon),
                    nak_idx_milli(lon),
                    pada_num_milli(lon)
                )
            }),
            _ => None,
        };
        if let Some(s) = out {
            if writeln!(stdout, "{s}").is_err() {
                return;
            }
        } else if writeln!(stdout, "ERR").is_err() {
            return;
        }
        let _ = stdout.flush();
    }
}
