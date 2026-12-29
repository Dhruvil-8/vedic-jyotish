// SPDX-License-Identifier: AGPL-3.0-or-later
//! Differential-test harness for the pure-integer functions in
//! `jyotish_core::exact`.
//!
//! Line protocol on stdin/stdout (one answer line per query, flushed):
//!   `V <factor> <lon_milli>`                 -> `<sign_index>`
//!   `P <sun_milli> <moon_milli>`             -> `<tithi> <yoga> <karana>`
//!   `B <y1> <m1> <d1> <y2> <m2> <d2>`        -> `<years> <months> <days>`
//!   `E <kind> <index>`                      -> event seed lord id
//!   `D 0 <moon_milli>`                      -> `<lordId> <balanceMilli>`
//!   `A <option> <mdPos>`                    -> nine antardhasa positions
//! Malformed queries print `ERR`. Exits at EOF.

use std::io::{self, BufRead, Write};

use jyotish_core::exact::{
    balance_ymd_exact, karana_idx_milli, tithi_idx_milli, varga_sign_lon_milli, yoga_idx_milli,
};
use jyotish_core::exact_dasha::{
    antardhasa_pos, balance_milli_years, event_seed_lord, lord_id_of_nak,
};

fn parse_u64s(toks: &[&str]) -> Option<Vec<u64>> {
    toks.iter().map(|t| t.parse::<u64>().ok()).collect()
}

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::BufWriter::new(io::stdout().lock());

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        let toks: Vec<&str> = line.split_whitespace().collect();
        if toks.is_empty() {
            continue;
        }

        let out: Option<String> = match toks[0] {
            "V" if toks.len() == 3 => parse_u64s(&toks[1..]).and_then(|v| {
                let (factor, lon_milli) = (v[0], v[1]);
                Some(varga_sign_lon_milli(lon_milli, factor).to_string())
            }),
            "P" if toks.len() == 3 => parse_u64s(&toks[1..]).map(|v| {
                let (sun_milli, moon_milli) = (v[0], v[1]);
                format!(
                    "{} {} {}",
                    tithi_idx_milli(sun_milli, moon_milli),
                    yoga_idx_milli(sun_milli, moon_milli),
                    karana_idx_milli(sun_milli, moon_milli)
                )
            }),
            "B" if toks.len() == 7 => parse_u64s(&toks[1..]).map(|v| {
                let (y, m, d) = balance_ymd_exact(v[0], v[1], v[2], v[3], v[4], v[5]);
                format!("{y} {m} {d}")
            }),
            "E" if toks.len() == 3 => parse_u64s(&toks[1..])
                .map(|v| event_seed_lord(v[0], v[1]).to_string()),
            "D" if toks.len() == 3 => parse_u64s(&toks[1..]).and_then(|v| {
                if v[0] != 0 {
                    return None;
                }
                let moon = v[1];
                let nak = ((moon * 108) / 360_000) / 4;
                Some(format!(
                    "{} {}",
                    lord_id_of_nak(nak),
                    balance_milli_years(moon)
                ))
            }),
            "A" if toks.len() == 3 => parse_u64s(&toks[1..]).map(|v| {
                let (opt, md_pos) = (v[0], v[1]);
                (0..9)
                    .map(|i| antardhasa_pos(opt, md_pos, i).to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            }),
            _ => None,
        };

        let text = out.unwrap_or_else(|| "ERR".to_string());
        if writeln!(stdout, "{text}").is_err() {
            return;
        }
        let _ = stdout.flush();
    }
}
