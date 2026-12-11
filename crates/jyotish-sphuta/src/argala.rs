// SPDX-License-Identifier: AGPL-3.0-or-later
//! Argala / virodhargala port (`house.get_argala`, surfaced by
//! `app/service.py:argala_block`).
//!
//! Engine logic (`house.get_argala(house_to_planet_list)`):
//! ```text
//! asc = sign of 'L'
//! argala[h][s]       = planets in sign (h_sign + argala_houses[s] - 1) % 12
//! virodhargala[h][s] = planets in sign (h_sign + virodhargala_houses[s] - 1) % 12
//! ```
//! for `h` in 0..12 counting houses from lagna (`h_sign = (asc + h) % 12`),
//! with `const.argala_houses = [2,4,5,11]` and
//! `const.virodhargala_houses = [12,10,9,3]`, and lagna itself stripped
//! from the planet tokens in each slot sign.
//!
//! Service mapping (`argala_block`): per house `h+1` from lagna it emits
//! `{"house", "sign", "argala": {"2nd": [...], "4th": [...], "5th": [...],
//! "11th": [...]}, "virodhargala": {"12th": [...], "10th": [...],
//! "9th": [...], "3rd": [...]}}` with planet *names*. [`ArgalaHouse`]
//! mirrors that shape (slot-label keys, planet names).
//!
//! Documented deviation from the service's *rendered* output (not from
//! the engine): `service.argala_block` builds its input with
//! `_house_list_strings`, which joins co-sign planets without `'/'`
//! (e.g. Delhi Capricorn `"357"`, Aquarius `"06"`), then its `tok_names`
//! helper splits on `'/'` and keeps only tokens `< 9` — dropping `"357"`
//! entirely and reading `"06"` as just Saturn (6). The engine's own
//! `get_argala` tokens on the slash-joined list are `"3/5/7"` and
//! `"0/6"`. This crate works from numeric positions, so it returns the
//! engine-correct names (Mercury/Venus/Rahu, Sun/Saturn); for Delhi
//! house 1 the service would show `"11th": []` where this crate (and
//! `house.get_argala` on the utils list) gives
//! `["Mercury", "Venus", "Rahu"]`.
//!
//! [`argala_service_compat`] optionally reproduces that rendered
//! pipeline bug-for-bug for hosted-API byte compatibility only (see its
//! docs); engine-direct [`argala`] remains the parity truth.

use std::collections::BTreeMap;

use jyotish_core::SIGN_CODES;

use crate::chart::{Chart, LAGNA_ID, PLANET_NAMES};

/// `const.argala_houses` (1-based houses from the reference house).
pub const ARGALA_HOUSES: [usize; 4] = [2, 4, 5, 11];
/// `const.virodhargala_houses`.
pub const VIRODHARGALA_HOUSES: [usize; 4] = [12, 10, 9, 3];
/// `const.argala_houses_str`.
pub const ARGALA_LABELS: [&str; 4] = ["2nd", "4th", "5th", "11th"];
/// `const.virodhargala_houses_str`.
pub const VIRODHARGALA_LABELS: [&str; 4] = ["12th", "10th", "9th", "3rd"];

/// Argala/virodhargala for one whole-sign house counted from lagna,
/// mirroring one `service.argala_block` house entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArgalaHouse {
    /// House number from lagna, 1..=12.
    pub house: u8,
    /// Sign index 0..=11 of this house.
    pub sign_idx: usize,
    /// Two-letter sign code (`SIGN_CODES[sign_idx]`).
    pub sign: String,
    /// Argala slot planets by label: keys `"2nd"`, `"4th"`, `"5th"`,
    /// `"11th"` (houses counted from this house); planet names, empty
    /// vec for an empty sign. Lagna is never listed (engine strips 'L').
    /// Note: this is a [`BTreeMap`], so iteration is in lexical label
    /// order (`"11th"`, `"2nd"`, `"4th"`, `"5th"`), *not* the
    /// [`ARGALA_LABELS`] slot order — look slots up by key.
    pub argala: BTreeMap<String, Vec<String>>,
    /// Virodhargala slot planets by label: keys `"12th"`, `"10th"`,
    /// `"9th"`, `"3rd"`. Lexical iteration order as for `argala`
    /// (`"10th"`, `"12th"`, `"3rd"`, `"9th"`), not
    /// [`VIRODHARGALA_LABELS`] order — look slots up by key.
    pub virodhargala: BTreeMap<String, Vec<String>>,
}

/// Compute argala/virodhargala for all 12 houses from lagna.
///
/// Requires a lagna position (`planet == 9`); without one there is no
/// anchor house and an empty vec is returned.
pub fn argala(positions: &[crate::ChartPosition]) -> Vec<ArgalaHouse> {
    let chart = Chart::from_positions(positions);
    argala_chart(&chart)
}

pub(crate) fn argala_chart(chart: &Chart) -> Vec<ArgalaHouse> {
    let Some(lagna_sign) = chart.lagna_sign() else {
        return Vec::new();
    };
    let slot = |ref_sign: usize,
                houses: &[usize; 4],
                labels: &[&str; 4]|
     -> BTreeMap<String, Vec<String>> {
        let mut map = BTreeMap::new();
        for (slot_house, label) in houses.iter().zip(labels.iter()) {
            let sign = (ref_sign + slot_house - 1) % 12;
            let names = chart
                .planets_in_sign(sign)
                .iter()
                .map(|&p| PLANET_NAMES[p as usize].to_string())
                .collect();
            map.insert(label.to_string(), names);
        }
        map
    };
    (0..12usize)
        .map(|h| {
            let sign_idx = (lagna_sign + h) % 12;
            ArgalaHouse {
                house: (h + 1) as u8,
                sign_idx,
                sign: SIGN_CODES[sign_idx].to_string(),
                argala: slot(sign_idx, &ARGALA_HOUSES, &ARGALA_LABELS),
                virodhargala: slot(sign_idx, &VIRODHARGALA_HOUSES, &VIRODHARGALA_LABELS),
            }
        })
        .collect()
}

/// **COMPAT SHAPE ONLY — hosted-service byte-compatibility projection.**
///
/// Engine-direct [`argala`] remains the parity truth. This projection
/// exists solely so a hosted API can reproduce, byte-for-byte, the
/// *rendered* output of `app/service.py:argala_block` — including its
/// token-join bug. Do not use it for astrology logic.
///
/// Pipeline mirrored bug-for-bug:
/// 1. `service._house_list_strings` (`service.py:1315-1322`): per sign,
///    planet-id digit tokens (`"0"`..`"8"`) plus `"L"` for lagna,
///    sorted by `(token == "L", token)` (digits ascending, `"L"` last)
///    and joined with `""` — e.g. Mercury+Venus+Rahu in one sign
///    becomes `"357"`, Sun+Saturn becomes `"06"`.
/// 2. `house.get_argala` slot transform (`house.py:384-385`): strip
///    `'L'` from the joined string (its `replace('\n', '/')` /
///    `replace('//', '/')` steps are no-ops on service strings, which
///    contain neither `'\n'` nor `'/'`).
/// 3. `service.tok_names` (`service.py:1484-1490`): split on `'/'`,
///    strip, and keep a part only when it is all digits and parses as
///    an integer `< 9`, mapping it through `PLANETS[int(part)]`.
///    The whole joined string is therefore read as *one* integer:
///    `"357"` (357 ≥ 9) drops every co-sign planet, `"06"` reads as
///    Saturn (6) only, `"08"` would read as Ketu (8) only. Slots whose
///    sign holds at most one planet render identically to [`argala`].
///
/// Return shape is the same `Vec<ArgalaHouse>` as [`argala`] (the
/// service's per-house `houses[]` entries). Without a lagna position
/// an empty vec is returned, as for [`argala`].
pub fn argala_service_compat(positions: &[crate::ChartPosition]) -> Vec<ArgalaHouse> {
    let chart = Chart::from_positions(positions);
    argala_service_compat_chart(&chart)
}

fn argala_service_compat_chart(chart: &Chart) -> Vec<ArgalaHouse> {
    let Some(lagna_sign) = chart.lagna_sign() else {
        return Vec::new();
    };
    let house_list = service_house_list_strings(chart);
    let slot = |ref_sign: usize,
                houses: &[usize; 4],
                labels: &[&str; 4]|
     -> BTreeMap<String, Vec<String>> {
        let mut map = BTreeMap::new();
        for (slot_house, label) in houses.iter().zip(labels.iter()) {
            let sign = (ref_sign + slot_house - 1) % 12;
            // house.get_argala: strip 'L' (other replaces are no-ops here).
            let token = house_list[sign].replace('L', "");
            map.insert(label.to_string(), service_tok_names(&token));
        }
        map
    };
    (0..12usize)
        .map(|h| {
            let sign_idx = (lagna_sign + h) % 12;
            ArgalaHouse {
                house: (h + 1) as u8,
                sign_idx,
                sign: SIGN_CODES[sign_idx].to_string(),
                argala: slot(sign_idx, &ARGALA_HOUSES, &ARGALA_LABELS),
                virodhargala: slot(sign_idx, &VIRODHARGALA_HOUSES, &VIRODHARGALA_LABELS),
            }
        })
        .collect()
}

/// `service._house_list_strings` (`service.py:1315-1322`) on the
/// numeric chart: per-sign digit tokens sorted by `(token == "L",
/// token)`, joined with `""`.
fn service_house_list_strings(chart: &Chart) -> [String; 12] {
    let mut per_sign: [String; 12] = Default::default();
    for (sign, slot) in per_sign.iter_mut().enumerate() {
        let mut toks: Vec<String> = chart
            .planets_in_sign(sign)
            .iter()
            .map(|&p| p.to_string())
            .collect();
        if chart.sign_of(LAGNA_ID) == Some(sign) {
            toks.push("L".to_string());
        }
        toks.sort_by(|a, b| (a == "L").cmp(&(b == "L")).then_with(|| a.cmp(b)));
        *slot = toks.join("");
    }
    per_sign
}

/// `service.py:1484-1490` `tok_names`, verbatim semantics: split on
/// `'/'`, strip each part, keep parts that are all digits and parse
/// to an integer `< 9`, mapped via `PLANETS` (= [`PLANET_NAMES`]).
fn service_tok_names(token: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in token.split('/') {
        let part = part.trim();
        if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) {
            if let Ok(v) = part.parse::<u32>() {
                if v < 9 {
                    out.push(PLANET_NAMES[v as usize].to_string());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::ChartPosition;

    fn delhi() -> Vec<ChartPosition> {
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
        lons.iter()
            .map(|&(p, lon)| ChartPosition::from_longitude(p, lon))
            .collect()
    }

    #[test]
    fn argala_twelve_houses_with_slot_keys() {
        let houses = argala(&delhi());
        assert_eq!(houses.len(), 12);
        for (i, h) in houses.iter().enumerate() {
            assert_eq!(h.house, (i + 1) as u8);
            assert_eq!(h.sign_idx, (11 + i) % 12, "lagna Pisces + {i}");
            assert_eq!(h.sign, SIGN_CODES[h.sign_idx]);
            for label in ARGALA_LABELS {
                assert!(
                    h.argala.contains_key(label),
                    "house {} missing argala {label}",
                    h.house
                );
            }
            for label in VIRODHARGALA_LABELS {
                assert!(
                    h.virodhargala.contains_key(label),
                    "house {} missing virodha {label}",
                    h.house
                );
            }
        }
    }

    #[test]
    fn argala_house1_matches_engine_tokens() {
        // Engine (utils slash list) Delhi house 1 (Pisces):
        //   argala      ['', '4', '8', '3/5/7']  -> 2nd:[], 4th:Jupiter,
        //                5th:Ketu, 11th:Mercury/Venus/Rahu
        //   virodhargala ['1', '0/6', '2', '']   -> 12th:Moon,
        //                10th:Sun/Saturn, 9th:Mars, 3rd:[]
        // (Service renders the 11th/10th slots wrongly from its
        // ''-joined tokens; see module docs.)
        let houses = argala(&delhi());
        let h1 = &houses[0];
        assert_eq!(h1.sign, "Pi");
        assert_eq!(h1.argala["2nd"], Vec::<String>::new());
        assert_eq!(h1.argala["4th"], vec!["Jupiter".to_string()]);
        assert_eq!(h1.argala["5th"], vec!["Ketu".to_string()]);
        assert_eq!(
            h1.argala["11th"],
            vec![
                "Mercury".to_string(),
                "Venus".to_string(),
                "Rahu".to_string()
            ]
        );
        assert_eq!(h1.virodhargala["12th"], vec!["Moon".to_string()]);
        assert_eq!(
            h1.virodhargala["10th"],
            vec!["Sun".to_string(), "Saturn".to_string()]
        );
        assert_eq!(h1.virodhargala["9th"], vec!["Mars".to_string()]);
        assert_eq!(h1.virodhargala["3rd"], Vec::<String>::new());
        // House 12 (Aquarius) argala 11th slot = Sagittarius Sun/Saturn:
        // engine row 12 argala ['', '', '4', '0/6'].
        let h12 = &houses[11];
        assert_eq!(h12.sign, "Aq");
        assert_eq!(
            h12.argala["11th"],
            vec!["Sun".to_string(), "Saturn".to_string()]
        );
    }

    #[test]
    fn argala_without_lagna_is_empty() {
        let pos: Vec<ChartPosition> = (0..=8u8)
            .map(|p| ChartPosition::from_longitude(p, 10.0))
            .collect();
        assert!(argala(&pos).is_empty());
    }

    // --- argala_service_compat (COMPAT SHAPE ONLY) ---------------------
    //
    // Oracle (read-only, py -3.11): live `app.service.argala_block` for
    // Delhi (== parity/chart_extra_vectors.json Delhi `argala` exactly),
    // and the service pipeline helpers (`_house_list_strings` +
    // `house.get_argala` + the `tok_names` closure from
    // service.py:1484-1490) run on the crafted positions below.
    // Compact rows: `h{n} {sign} A[2nd,4th,5th,11th] V[12th,10th,9th,3rd]`,
    // slot names '+'-joined, '-' = empty.

    fn compact_houses(houses: &[ArgalaHouse]) -> Vec<String> {
        let fmt_slots = |labels: &[&str; 4], map: &BTreeMap<String, Vec<String>>| {
            labels
                .iter()
                .map(|l| {
                    let v = &map[*l];
                    if v.is_empty() {
                        "-".to_string()
                    } else {
                        v.join("+")
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        houses
            .iter()
            .map(|h| {
                format!(
                    "h{} {} A[{}] V[{}]",
                    h.house,
                    h.sign,
                    fmt_slots(&ARGALA_LABELS, &h.argala),
                    fmt_slots(&VIRODHARGALA_LABELS, &h.virodhargala)
                )
            })
            .collect()
    }

    fn count_differing_slots(engine: &[ArgalaHouse], compat: &[ArgalaHouse]) -> usize {
        let mut diffs = 0;
        for (e, c) in engine.iter().zip(compat.iter()) {
            for label in ARGALA_LABELS {
                if e.argala[label] != c.argala[label] {
                    diffs += 1;
                }
            }
            for label in VIRODHARGALA_LABELS {
                if e.virodhargala[label] != c.virodhargala[label] {
                    diffs += 1;
                }
            }
        }
        diffs
    }

    #[test]
    fn service_pipeline_helpers_match_oracle_strings() {
        // Delhi per-sign strings from the recorded positions signs in
        // parity/chart_extra_vectors.json (planet ids sorted, 'L' last,
        // joined with "").
        let chart = Chart::from_positions(&delhi());
        assert_eq!(
            service_house_list_strings(&chart),
            ["", "", "4", "8", "", "", "", "2", "06", "357", "1", "L"]
        );
        // tok_names (service.py:1484-1490): the whole joined token is
        // parsed as ONE integer < 9.
        assert_eq!(service_tok_names("357"), Vec::<String>::new());
        assert_eq!(service_tok_names("35"), Vec::<String>::new());
        assert_eq!(service_tok_names("06"), vec!["Saturn".to_string()]);
        assert_eq!(service_tok_names("08"), vec!["Ketu".to_string()]);
        assert_eq!(service_tok_names("4"), vec!["Jupiter".to_string()]);
        assert_eq!(service_tok_names(""), Vec::<String>::new());
    }

    #[test]
    fn argala_service_compat_delhi_matches_service_rendered_oracle() {
        let pos = delhi();
        let compat = argala_service_compat(&pos);
        let expected: [&str; 12] = [
            "h1 Pi A[-,Jupiter,Ketu,-] V[Moon,Saturn,Mars,-]",
            "h2 Ar A[-,Ketu,-,Moon] V[-,-,Saturn,Jupiter]",
            "h3 Ta A[Jupiter,-,-,-] V[-,Moon,-,Ketu]",
            "h4 Ge A[Ketu,-,-,-] V[-,-,Moon,-]",
            "h5 Cn A[-,-,Mars,-] V[Jupiter,-,-,-]",
            "h6 Le A[-,Mars,Saturn,Jupiter] V[Ketu,-,-,-]",
            "h7 Vi A[-,Saturn,-,Ketu] V[-,Jupiter,-,Mars]",
            "h8 Li A[Mars,-,Moon,-] V[-,Ketu,Jupiter,Saturn]",
            "h9 Sc A[Saturn,Moon,-,-] V[-,-,Ketu,-]",
            "h10 Sg A[-,-,-,-] V[Mars,-,-,Moon]",
            "h11 Cp A[Moon,-,-,Mars] V[Saturn,-,-,-]",
            "h12 Aq A[-,-,Jupiter,Saturn] V[-,Mars,-,-]",
        ];
        assert_eq!(compact_houses(&compat), expected);
        // Engine-direct contrast (unchanged): full names, not drops.
        let engine = argala(&pos);
        assert_eq!(
            engine[0].argala["11th"],
            vec![
                "Mercury".to_string(),
                "Venus".to_string(),
                "Rahu".to_string()
            ]
        );
        assert_eq!(
            engine[0].virodhargala["10th"],
            vec!["Sun".to_string(), "Saturn".to_string()]
        );
        assert_eq!(compat[0].argala["11th"], Vec::<String>::new()); // "357" dropped
        assert_eq!(compat[0].virodhargala["10th"], vec!["Saturn".to_string()]); // "06" -> 6
                                                                                // Single-planet slots are identical between engine and compat.
        assert_eq!(compat[0].argala["4th"], engine[0].argala["4th"]);
        assert_eq!(compat[0].argala["5th"], engine[0].argala["5th"]);
        // Delhi has two multi-planet signs (Sg "06", Cp "357"); each sign
        // feeds 8 slots (4 argala + 4 virodhargala) => 16 differing slots.
        let diffs = count_differing_slots(&engine, &compat);
        eprintln!("Delhi engine-vs-service-rendered differing slots: {diffs}/96");
        assert_eq!(diffs, 16);
    }

    fn crafted() -> Vec<ChartPosition> {
        // Lagna Pisces; Sun+Saturn Sagittarius ("06"); Mercury+Venus+Rahu
        // Capricorn ("357"); Jupiter Gemini single. Signs/degrees match
        // the oracle positions used to generate the expected rows below.
        let lons: [(u8, f64); 7] = [
            (9, 355.89), // lagna Pi 25.89
            (0, 250.0),  // Sun Sg 10
            (6, 255.0),  // Saturn Sg 15
            (3, 280.0),  // Mercury Cp 10
            (5, 282.0),  // Venus Cp 12
            (7, 285.0),  // Rahu Cp 15
            (4, 70.0),   // Jupiter Ge 10
        ];
        lons.iter()
            .map(|&(p, lon)| ChartPosition::from_longitude(p, lon))
            .collect()
    }

    #[test]
    fn argala_service_compat_crafted_cosign_matches_service_pipeline_oracle() {
        let pos = crafted();
        // Service-side strings for this chart (oracle-printed).
        let chart = Chart::from_positions(&pos);
        assert_eq!(
            service_house_list_strings(&chart),
            ["", "", "4", "", "", "", "", "", "06", "357", "", "L"]
        );
        let engine = argala(&pos);
        let compat = argala_service_compat(&pos);
        let expected: [&str; 12] = [
            "h1 Pi A[-,Jupiter,-,-] V[-,Saturn,-,-]",
            "h2 Ar A[-,-,-,-] V[-,-,Saturn,Jupiter]",
            "h3 Ta A[Jupiter,-,-,-] V[-,-,-,-]",
            "h4 Ge A[-,-,-,-] V[-,-,-,-]",
            "h5 Cn A[-,-,-,-] V[Jupiter,-,-,-]",
            "h6 Le A[-,-,Saturn,Jupiter] V[-,-,-,-]",
            "h7 Vi A[-,Saturn,-,-] V[-,Jupiter,-,-]",
            "h8 Li A[-,-,-,-] V[-,-,Jupiter,Saturn]",
            "h9 Sc A[Saturn,-,-,-] V[-,-,-,-]",
            "h10 Sg A[-,-,-,-] V[-,-,-,-]",
            "h11 Cp A[-,-,-,-] V[Saturn,-,-,-]",
            "h12 Aq A[-,-,Jupiter,Saturn] V[-,-,-,-]",
        ];
        assert_eq!(compact_houses(&compat), expected);
        // Engine-direct: all co-sign names present ("357" / "06" intact).
        assert_eq!(
            engine[0].argala["11th"],
            vec![
                "Mercury".to_string(),
                "Venus".to_string(),
                "Rahu".to_string()
            ]
        );
        assert_eq!(
            engine[0].virodhargala["10th"],
            vec!["Sun".to_string(), "Saturn".to_string()]
        );
        // Compat: "357" dropped entirely, "06" misread as Saturn only.
        assert_eq!(compat[0].argala["11th"], Vec::<String>::new());
        assert_eq!(compat[0].virodhargala["10th"], vec!["Saturn".to_string()]);
        // Single-planet slots identical between both projections:
        // every slot whose engine value has at most one planet matches.
        for (e, c) in engine.iter().zip(compat.iter()) {
            for label in ARGALA_LABELS {
                if e.argala[label].len() <= 1 {
                    assert_eq!(
                        e.argala[label], c.argala[label],
                        "argala h{} {label}",
                        e.house
                    );
                }
            }
            for label in VIRODHARGALA_LABELS {
                if e.virodhargala[label].len() <= 1 {
                    assert_eq!(
                        e.virodhargala[label], c.virodhargala[label],
                        "virodhargala h{} {label}",
                        e.house
                    );
                }
            }
        }
        // Two multi-planet signs x 8 slots each.
        let diffs = count_differing_slots(&engine, &compat);
        eprintln!("crafted engine-vs-compat differing slots: {diffs}/96");
        assert_eq!(diffs, 16);
    }

    #[test]
    fn argala_service_compat_without_lagna_is_empty() {
        let pos: Vec<ChartPosition> = (0..=8u8)
            .map(|p| ChartPosition::from_longitude(p, 10.0))
            .collect();
        assert!(argala_service_compat(&pos).is_empty());
    }
}
