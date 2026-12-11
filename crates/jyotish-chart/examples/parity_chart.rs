// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for the Chart-remainder module.
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `C <lagna_deg> <hora_lagna_deg> <id,sign_idx,deg> x9`
//! (9 planet entries for ids 0..8, in order; lagna entry is prepended
//! internally from `lagna_deg`.)
//! Output:
//!   `AR <A#> <sign_idx> <lord_name> <source_house> <house_from_lagna>` x12
//!   `BH <house> <begin_lon:.6> <madhya_lon:.6> <end_lon:.6> <planet names csv>` x12
//!   `VD <Vn> <sign_idx> <deg:.6>` x12
//!   `END`
//! Exits on EOF. Uses only jyotish-chart's public API + std.

use std::io::{self, BufRead, Write};

use jyotish_chart::chart_ext::{
    bhava_arudhas, bhava_madhya_kn_rao, planet_name, varnada_lagnas, PosEntry,
};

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
        if toks.len() != 12 || toks[0] != "C" {
            eprintln!("parity_chart: ignoring malformed input: {:?}", line);
            continue;
        }
        let lagna_deg: f64 = toks[1].parse().unwrap_or(f64::NAN);
        let hora_deg: f64 = toks[2].parse().unwrap_or(f64::NAN);
        let mut planets: Vec<PosEntry> = Vec::new();
        let mut ok = lagna_deg.is_finite() && hora_deg.is_finite();
        for tok in &toks[3..] {
            let parts: Vec<&str> = tok.split(',').collect();
            if parts.len() != 3 {
                ok = false;
                break;
            }
            match (
                parts[0].parse::<u8>(),
                parts[1].parse::<usize>(),
                parts[2].parse::<f64>(),
            ) {
                (Ok(id), Ok(si), Ok(deg)) => planets.push(PosEntry {
                    planet: id,
                    sign_idx: si,
                    degree: deg,
                }),
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        let mut out: Vec<String> = Vec::new();
        if !ok {
            out.push("ERR malformed arguments".to_string());
        } else {
            // Lagna-first position list, mirroring Python planet_positions.
            let (lagna_sign, lagna_in_sign) = {
                let lon = lagna_deg.rem_euclid(360.0);
                let s = ((lon / 30.0).floor() as usize) % 12;
                (s, lon - s as f64 * 30.0)
            };
            let mut positions: Vec<PosEntry> = vec![PosEntry {
                planet: 9,
                sign_idx: lagna_sign,
                degree: lagna_in_sign,
            }];
            positions.extend(planets.iter().copied());

            for a in bhava_arudhas(&positions) {
                out.push(format!(
                    "AR A{} {} {} {} {}",
                    a.index, a.sign_idx, a.lord_name, a.source_house, a.house_from_lagna
                ));
            }
            let planet_lons: Vec<(u8, f64)> = std::iter::once((9u8, lagna_deg))
                .chain(
                    planets
                        .iter()
                        .map(|p| (p.planet, p.sign_idx as f64 * 30.0 + p.degree)),
                )
                .collect();
            for span in bhava_madhya_kn_rao(lagna_deg, &planet_lons) {
                let names: Vec<&str> = span.planets.iter().map(|&id| planet_name(id)).collect();
                out.push(format!(
                    "BH {} {:.6} {:.6} {:.6} {}",
                    span.house,
                    span.begin.longitude_deg,
                    span.madhya.longitude_deg,
                    span.end.longitude_deg,
                    names.join(",")
                ));
            }
            for v in varnada_lagnas(lagna_deg, hora_deg) {
                out.push(format!("VD {} {} {:.6}", v.name, v.sign_idx, v.sign_degree));
            }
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
