// SPDX-License-Identifier: AGPL-3.0-or-later
//! Verification harness for the ascendant helpers (not library API).
//!
//! stdin: `A <jd_ut> <lat_deg> <lon_deg>`
//! stdout per query (flushed, END-terminated):
//!   `ASC <ascendant_deg_sidereal_lahiri:.6> <sign> <deg_in_sign:.6>`
//!   `END`
//! On malformed input: `ERR <msg>` then `END`.

use std::io::{self, BufRead, Write};

use jyotish_panchanga::{ascendant_deg_sidereal_lahiri, lagna_sign_degree};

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
        let out: Vec<String> = if toks.first().copied() == Some("A") && toks.len() == 4 {
            let vals: Option<Vec<f64>> = toks[1..].iter().map(|t| t.parse().ok()).collect();
            match vals {
                Some(v) => {
                    let asc = ascendant_deg_sidereal_lahiri(v[0], v[1], v[2]);
                    let (sign, deg) = lagna_sign_degree(asc);
                    vec![
                        format!("ASC {:.6} {} {:.6}", asc, sign, deg),
                        "END".to_string(),
                    ]
                }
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
