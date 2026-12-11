// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Tajaka lagna upgrade (not library API).
//!
//! Line protocol: `LG <jd_ut> <lat> <lon>` -> `<lagna_longitude_deg:.6>`
//! (or `ERR <msg>`), flushed per query, `END`-terminated. Exits on EOF.

use std::io::{self, BufRead, Write};

use jyotish_tajaka::lagna_longitude_deg;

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
        let mut out: Vec<String> = Vec::new();
        if toks.len() == 4 && toks[0] == "LG" {
            if let (Ok(jd), Ok(lat), Ok(lon)) = (
                toks[1].parse::<f64>(),
                toks[2].parse::<f64>(),
                toks[3].parse::<f64>(),
            ) {
                out.push(format!("{:.6}", lagna_longitude_deg(jd, lat, lon)));
            } else {
                out.push("ERR malformed arguments".to_string());
            }
        } else {
            eprintln!("parity_lagna2: ignoring malformed input: {:?}", line);
            continue;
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
