// SPDX-License-Identifier: AGPL-3.0-or-later
//! Parity harness for `parity/check_yogas.py` (verification only).
//!
//! stdin protocol (each query answered by lines then `END`):
//!   `Y <sun_lon> <moon_lon>`
//!       -> `YOGI sign=.. nak=.. pada=.. lord=id:name oraclenak=.. lon=..`
//!          `AVAYOGI ...`
//!          `SAHAYOGI id:name`
//!          `TEXT <format_ava_saha_text>`
//!   `C <lagna_sign>` followed by 9 lines `<planet_id> <sign_idx> <deg>`
//!       -> `YOGA <name> <planets>` per detection
//! Errors print `ERR ...`.

use std::io::{self, BufRead, Write};

use jyotish_yogas::{
    ava_saha_yoga_info, detect_classical_yogas, format_ava_saha_text, ChartPosition, SphutaPoint,
};

fn point_fields(prefix: &str, p: &SphutaPoint) -> String {
    format!(
        "{prefix} sign={} nak={} pada={} lord={}:{} oraclenak={} lon={:.12}",
        p.sign_idx,
        p.nakshatra_index,
        p.pada,
        p.lord_planet,
        p.lord_name,
        p.nakshatra_oracle_name,
        p.longitude_deg
    )
}

fn main() {
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    loop {
        let line = match lines.next() {
            Some(Ok(l)) => l,
            _ => break,
        };
        let line = line.trim().to_string();
        if line.is_empty() {
            continue;
        }
        let toks: Vec<&str> = line.split_whitespace().collect();
        let mut out: Vec<String> = Vec::new();
        match toks.first().copied() {
            Some("Y") if toks.len() == 3 => match (toks[1].parse::<f64>(), toks[2].parse::<f64>()) {
                (Ok(sun), Ok(moon)) => {
                    let positions = [
                        ChartPosition::from_longitude(0, sun),
                        ChartPosition::from_longitude(1, moon),
                    ];
                    match ava_saha_yoga_info(&positions) {
                        Some(info) => {
                            out.push(point_fields("YOGI", &info.yogi));
                            out.push(point_fields("AVAYOGI", &info.avayogi));
                            out.push(format!(
                                "SAHAYOGI {}:{}",
                                info.sahayogi_planet, info.sahayogi_name
                            ));
                            out.push(format!("TEXT {}", format_ava_saha_text(&info)));
                        }
                        None => out.push("ERR ava_saha_yoga_info returned None".to_string()),
                    }
                }
                _ => out.push(format!("ERR malformed Y query: {line}")),
            },
            Some("C") if toks.len() == 2 => {
                let lagna: usize = match toks[1].parse() {
                    Ok(v) => v,
                    Err(_) => {
                        out.push("ERR malformed lagna".to_string());
                        out.push("END".to_string());
                        for l in &out {
                            let _ = writeln!(stdout, "{l}");
                        }
                        let _ = stdout.flush();
                        continue;
                    }
                };
                let mut positions = Vec::new();
                for _ in 0..9 {
                    let Some(Ok(pl)) = lines.next() else {
                        break;
                    };
                    let pt: Vec<&str> = pl.split_whitespace().collect();
                    if pt.len() == 3 {
                        if let (Ok(p), Ok(s), Ok(d)) = (
                            pt[0].parse::<u8>(),
                            pt[1].parse::<usize>(),
                            pt[2].parse::<f64>(),
                        ) {
                            positions.push(ChartPosition {
                                planet: p,
                                sign_idx: s,
                                degree: d,
                            });
                        }
                    }
                }
                if positions.len() == 9 {
                    for y in detect_classical_yogas(&positions, lagna) {
                        out.push(format!("YOGA {} {}", y.name, y.planets.join(",")));
                    }
                } else {
                    out.push(format!("ERR expected 9 planet lines, got {}", positions.len()));
                }
            }
            _ => out.push(format!("ERR malformed input: {line}")),
        }
        out.push("END".to_string());
        for l in out {
            if writeln!(stdout, "{l}").is_err() {
                return;
            }
        }
        let _ = stdout.flush();
    }
}
