// SPDX-License-Identifier: AGPL-3.0-or-later
//! Delhi 1990-01-01 12:34 IST spot-print: sphutas (supplied vs internal
//! Gulika), doshas, argala house 1. Run with:
//! `cargo run --manifest-path crates/jyotish-sphuta/Cargo.toml --example delhi`

use jyotish_ephem::Ephemeris;
use jyotish_sphuta::{argala, doshas, sphutas, BirthCtx, ChartPosition};

struct Stub;
impl Ephemeris for Stub {
    fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
        const DELHI: [f64; 9] = [
            256.89, 306.78, 226.14, 272.01, 71.45, 282.53, 261.92, 294.73, 114.73,
        ];
        DELHI
            .get(planet as usize)
            .copied()
            .ok_or_else(|| format!("unknown planet {planet}"))
    }
}

fn main() {
    let jd_ut = 2447892.7944444446;
    for (label, ctx) in [
        (
            "supplied gulika (oracle 18.09539804871192)",
            BirthCtx::with_gulika(jd_ut, 5.5, 28.6139, 77.209, 355.89, 18.09539804871192),
        ),
        (
            "internal gulika",
            BirthCtx::new(jd_ut, 5.5, 28.6139, 77.209, 355.89),
        ),
    ] {
        let (values, skipped) = sphutas(&Stub, &ctx);
        println!("== {label}; skipped={skipped:?}");
        for name in jyotish_sphuta::SPHUTA_LIST {
            if let Some(v) = values.get(name) {
                println!(
                    "{name}:{:.6} ({}{:.6})",
                    v.longitude_deg, v.sign, v.sign_degree
                );
            }
        }
    }
    let lons: [(u8, f64); 10] = [
        (0, 256.89),
        (1, 306.78),
        (2, 226.14),
        (3, 272.01),
        (4, 71.45),
        (5, 282.53),
        (6, 261.92),
        (7, 294.73),
        (8, 114.73),
        (9, 355.89),
    ];
    let pos: Vec<ChartPosition> = lons
        .iter()
        .map(|&(p, lon)| ChartPosition::from_longitude(p, lon))
        .collect();
    println!("doshas: {:?}", doshas(&pos));
    println!("argala house1: {:?}", argala(&pos)[0]);
}
