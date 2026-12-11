// SPDX-License-Identifier: AGPL-3.0-or-later
//! Temporary verification harness for Module 4b (not part of the library API).
//!
//! Line protocol on stdin/stdout, flushed per query, `END`-terminated:
//!   `G <jd_ut> <tz> <lagna_deg> <system...>`  (depth = 1)
//!   `D <jd_ut> <tz> <lagna_deg> <system...>`  (depth = 2)
//!   `P <jd_ut> <tz> <lat> <lon> <lagna_deg> <system...>` (depth = 1, place-aware)
//! `<system...>` is the rest of the line (display names may contain spaces).
//! Output:
//!   `BAL <repr_or_->`
//!   `MD <lord> <start_iso> <end_iso_or_->`            (pivoted mahadashas)
//!   `AD <md_lord> <ad_lord> <start_iso> <end_iso_or_->` (all antardashas)
//!   `END`
//! Uses the real Swiss backend (Lahiri) and
//! `jyotish_dashas::graha_dasha_rows_with_lagna` + `pivot_periods`.
//! ISO: YYYY-MM-DDTHH:MM:SS (fractional hour rounded to seconds). EOF exits.

use std::io::{self, BufRead, Write};

use jyotish_ephem::{AyanamsaMode, SwissEphemeris};

fn iso(t: (i64, i64, i64, f64)) -> String {
    let (y, m, d, fh) = t;
    let mut secs = (fh * 3600.0).round() as i64;
    let mut date = (y, m, d);
    if secs >= 86_400 || secs < 0 {
        let jd = jyotish_core::tuple_to_jd_local((y, m, d, 0.0)) + secs as f64 / 86_400.0;
        let t2 = jyotish_core::jd_local_to_tuple(jd);
        date = (t2.0, t2.1, t2.2);
        secs = (t2.3 * 3600.0).round() as i64;
    }
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        date.0,
        date.1,
        date.2,
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

fn end_str(end: &Option<(i64, i64, i64, f64)>) -> String {
    match end {
        Some(t) => iso(*t),
        None => "-".to_string(),
    }
}

fn main() {
    let ephe_dir = std::env::var("EPHE_DIR")
        .unwrap_or_else(|_| r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe".to_string());
    let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);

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
        let depth: Option<u32> = match toks.first().copied() {
            Some("G") => Some(1),
            Some("D") => Some(2),
            Some("P") => Some(1),
            _ => None,
        };
        let is_place = toks.first().copied() == Some("P");
        let mut out: Vec<String> = Vec::new();
        if let Some(depth) = depth {
            let sys_from = if is_place { 6 } else { 4 };
            if toks.len() >= sys_from + 1 {
                let system = toks[sys_from..].join(" ");
                let parsed3 = (
                    toks[1].parse::<f64>(),
                    toks[2].parse::<f64>(),
                    toks[3].parse::<f64>(),
                );
                let tor_arg = toks[4].parse::<f64>();
                let parsed = if is_place {
                    match (parsed3.2, tor_arg) {
                        (Ok(lat), Ok(lon)) => (
                            parsed3.0,
                            parsed3.1,
                            toks[5].parse::<f64>(),
                            Some((lat, lon)),
                        ),
                        (Err(e), _) => (Err(e), parsed3.1, toks[5].parse::<f64>(), None),
                        (_, Err(e)) => (parsed3.0, parsed3.1, Err(e), None),
                    }
                } else {
                    (parsed3.0, parsed3.1, parsed3.2, None)
                };
                if let (Ok(jd_ut), Ok(tz), Ok(lagna_deg), place) = parsed {
                    match jyotish_dashas::graha_dasha_rows_at_with_lagna(
                        &eph,
                        jd_ut,
                        tz,
                        place,
                        &system,
                        depth,
                        Some(lagna_deg),
                    ) {
                        Ok((balance_repr, rows)) => {
                            out.push(format!("BAL {}", balance_repr.as_deref().unwrap_or("-")));
                            let pivot = jyotish_dashas::pivot_periods(&rows, depth);
                            for md in &pivot {
                                out.push(format!(
                                    "MD {} {} {}",
                                    md.lord,
                                    iso(md.start),
                                    end_str(&md.end)
                                ));
                            }
                            for md in &pivot {
                                for ad in &md.antardashas {
                                    out.push(format!(
                                        "AD {} {} {} {}",
                                        md.lord,
                                        ad.lord,
                                        iso(ad.start),
                                        end_str(&ad.end)
                                    ));
                                }
                            }
                        }
                        Err(e) => out.push(format!("ERR {}", e)),
                    }
                } else {
                    out.push("ERR malformed arguments".to_string());
                }
            } else {
                eprintln!("parity_graha: ignoring malformed input: {:?}", line);
                continue;
            }
        } else {
            eprintln!("parity_graha: ignoring malformed input: {:?}", line);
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
