// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary exhaustive verification dump for the Match module (not library API).
//!
//! Iterates boy_nak 1..=27, boy_pada 1..=4, girl_nak 1..=27, girl_pada 1..=4
//! (nested in that order) and prints one line per pair (11,664 lines):
//!   `<bn>,<bp>,<gn>,<gp>|N:<8 koota scores>,<total>|<4 flags 0/1>|S:<8 poruthams 0/1>|<4 flags 0/1>`
//! Scores use Rust default `Display` for f64. Calls the `compatibility`
//! dispatcher with "North" and "South". No stdin.

use std::io::{self, Write};

use jyotish_match::{compatibility, CompatibilityReport};

fn fmt_flags(f: &jyotish_match::PoruthamFlags) -> String {
    format!(
        "{},{},{},{}",
        f.mahendra as u8, f.vedha as u8, f.rajju as u8, f.sthree_dheerga as u8
    )
}

fn main() {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for bn in 1..=27u32 {
        for bp in 1..=4u32 {
            for gn in 1..=27u32 {
                for gp in 1..=4u32 {
                    let north = match compatibility(bn, bp, gn, gp, "North") {
                        Ok(CompatibilityReport::North(r)) => r,
                        other => panic!("unexpected North result: {:?}", other),
                    };
                    let south = match compatibility(bn, bp, gn, gp, "South") {
                        Ok(CompatibilityReport::South(r)) => r,
                        other => panic!("unexpected South result: {:?}", other),
                    };
                    let scores: Vec<String> = north
                        .kootas()
                        .iter()
                        .map(|(_, k)| format!("{}", k.score))
                        .collect();
                    let poruthams: Vec<String> = south
                        .poruthams()
                        .iter()
                        .map(|(_, p)| format!("{}", p.matched as u8))
                        .collect();
                    writeln!(
                        out,
                        "{},{},{},{}|N:{},{}|{}|S:{}|{}",
                        bn,
                        bp,
                        gn,
                        gp,
                        scores.join(","),
                        north.total_score,
                        fmt_flags(&north.flags),
                        poruthams.join(","),
                        fmt_flags(&south.flags)
                    )
                    .expect("write parity_match line");
                }
            }
        }
    }
    out.flush().expect("flush parity_match output");
}
