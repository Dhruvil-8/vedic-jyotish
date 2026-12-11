// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for Module 2 (not part of the library API).
//!
//! Line protocol on stdin/stdout, flushed after every answer:
//!   `P <sun_lon> <moon_lon>`
//!       -> `<tithi> <yoga> <karana> <nak_idx_1based> <nak_pada> <nak_idx_0based>`
//!   `S <jd0> <sun_lon0> <moon_lon0> <lat> <lon_geo> <tz_hours>`
//!       -> `<sunrise_jd_ut:.10> <sunset_jd_ut:.10>` (or `ERR ...`)
//!          via `panchanga_at` on a linear-motion stub ephemeris anchored at
//!          (jd0, sun_lon0/moon_lon0): sun +0.98560736 deg/day,
//!          moon +13.176358 deg/day.
//! Exits on EOF. Uses only jyotish-panchanga's public API (plus the
//! jyotish-ephem trait it is defined against, to implement the stub).

use std::io::{self, BufRead, Write};

use jyotish_ephem::Ephemeris;
use jyotish_panchanga::{karana_index, nakshatra_of, tithi_index, yoga_index, MOON_ID, SUN_ID};

struct LinearStub {
    jd0: f64,
    sun0: f64,
    moon0: f64,
}

impl Ephemeris for LinearStub {
    fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        match planet {
            SUN_ID => Ok(self.sun0 + 0.98560736 * (jd_ut - self.jd0)),
            MOON_ID => Ok(self.moon0 + 13.176358 * (jd_ut - self.jd0)),
            other => Err(format!("unexpected planet id {other}")),
        }
    }
}

fn parse_f64s(parts: &[&str]) -> Option<Vec<f64>> {
    let mut out = Vec::with_capacity(parts.len());
    for p in parts {
        out.push(p.parse::<f64>().ok()?);
    }
    Some(out)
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
        let out: Option<String> = match toks.first().copied() {
            Some("P") if toks.len() == 3 => parse_f64s(&toks[1..]).and_then(|v| {
                let (sun_lon, moon_lon) = (v[0], v[1]);
                let tithi = tithi_index(sun_lon, moon_lon);
                let yoga = yoga_index(sun_lon, moon_lon);
                let karana = karana_index(sun_lon, moon_lon);
                let (nak0, pada) = nakshatra_of(moon_lon);
                Some(format!(
                    "{} {} {} {} {} {}",
                    tithi,
                    yoga,
                    karana,
                    nak0 + 1,
                    pada,
                    nak0
                ))
            }),
            Some("S") if toks.len() == 7 => parse_f64s(&toks[1..]).and_then(|v| {
                let stub = LinearStub {
                    jd0: v[0],
                    sun0: v[1],
                    moon0: v[2],
                };
                match jyotish_panchanga::panchanga_at(&stub, v[0], v[3], v[4], v[5]) {
                    Ok(p) => Some(format!("{:.10} {:.10}", p.sunrise_jd_ut, p.sunset_jd_ut)),
                    Err(e) => Some(format!("ERR {}", e)),
                }
            }),
            _ => None,
        };

        match out {
            Some(s) => {
                if writeln!(stdout, "{}", s).is_err() || stdout.flush().is_err() {
                    break;
                }
            }
            None => eprintln!("parity_dump: ignoring malformed input: {:?}", line),
        }
    }
}
