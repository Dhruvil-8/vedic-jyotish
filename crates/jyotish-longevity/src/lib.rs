// SPDX-License-Identifier: AGPL-3.0-or-later
//! Longevity classification — parity port of PyJHora
//! `jhora/horoscope/prediction/longevity.py`, reshaped to mirror the
//! hosted service's `app/service.py:longevity_block` output (service.py
//! 984-1016: `life_span_classification {code, name}`, `baladrishta_checks`,
//! `alpayu_checks`, `madhyayu_checks`).
//!
//! Detached crate (empty `[workspace]` in its `Cargo.toml`): the parent
//! workspace integrates it later. Dependencies are path-only:
//! `jyotish-core` ([`jyotish_core::sign_of_longitude`],
//! [`jyotish_core::house_from`]), `jyotish-ephem` ([`Ephemeris`], planet
//! IDs 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu) and `jyotish-panchanga`
//! (sunrise solver, only for the optional Hora Lagna helper).
//!
//! # Source map (Python -> Rust)
//!
//! * `longevity._baladrishta_checks` (32-70) -> [`baladrishta_checks`] (6 bools).
//! * `longevity._alpayu_checks` (71-129) -> [`alpayu_checks`] (10 bools).
//! * `longevity._madhyayu_checks` (130-155) -> [`madhyayu_checks`] (3 bools).
//! * `longevity.life_span_range` (156-199) -> [`life_span_classification`]
//!   (0 = Alpayu, 1 = Madhyayu, 2 = Poornayu; names at service.py:993).
//! * `longevity._jaimini_dhasa_corrections` (200-445): **excluded**. Its
//!   header (201-204) says "DO NOT USE. NOT YET IMPLEMENTED" (see also
//!   porting inventory: Jaimini corrections excluded). No Rust counterpart is provided.
//! * Helpers ported locally as needed: `house.get_relative_house_of_planet`
//!   (house.py:32), `house.quadrants_of_the_raasi` /
//!   `kendra_aspects_of_the_raasi` (house.py:89-90),
//!   `house.aspected_planets_of_the_planet` (graha drishti only,
//!   house.py:206-232, 325-333), `house.aspected_planets_of_the_raasi`
//!   (raasi drishti, house.py:255-288, 291-322, 350-356),
//!   `house.house_owner_from_planet_positions` (house.py:940-953) with
//!   `stronger_planet_from_planet_positions` / `_stronger_planet_new`
//!   (house.py:387-454, 455-577), `charts.benefics_and_malefics`
//!   (method 2, charts.py:2195-2250), and the `const.py` tables cited at
//!   each constant below.
//!
//! # API design decisions
//!
//! * **Positions replace `divisional_chart(jd, place, 1)`.** The Python
//!   checks each recompute a chart internally; this crate instead takes a
//!   [`ChartInput`] of D1 (rasi) sign/degree pairs. The Python parameter
//!   `divisional_chart_factor` is therefore fixed at 1 everywhere — note
//!   the Python code itself calls `charts.malefics(jd, place)` /
//!   `charts.benefics(jd, place)` *without* forwarding that factor
//!   (longevity.py:51, 86, 120, 126), so those helpers already default to
//!   D1 even if a caller passes another factor for the main chart.
//! * **Hora Lagna is an explicit input to the core API**
//!   (`hora_lagna_deg`, full sidereal longitude 0..360; only its sign is
//!   used, mirroring `life_span_range`'s `drik.hora_lagna(jd, place)[0]`
//!   at longevity.py:183). The [`Ephemeris`] trait has no ascendant and
//!   Hora Lagna also needs sunrise, so the core stays a pure function of
//!   positions. For convenience [`hora_lagna_deg`] computes it from
//!   `(jd_ut, tz, lat, lon)` the way Python does (see its docs), and
//!   [`longevity_report_from_ephemeris`] combines both routes.
//! * **Missing planets (`None` slots).** Python always has all nine
//!   grahas; the `Option` in [`ChartInput`] only tolerates sparse input.
//!   A check conjunct that needs an absent planet's sign is unsatisfied
//!   (`false`); quantifiers over absent planets likewise fail that
//!   conjunct. With all nine present (the parity case) behaviour is
//!   exactly Python's.
//!
//! # Python quirks preserved bug-for-bug
//!
//! * Baladrishta check 4 (longevity.py:56) tests the malefic *planet id*
//!   (`m` in `natural_malefics`) for membership in the Moon's kendra
//!   *sign indices* — it never looks up where those planets are. Ported
//!   literally; see the test `baladrishta_check4_planet_id_vs_sign_bug`.
//! * Baladrishta check 2 and Alpayu check 10 say "without benefic
//!   aspect" in comments but the code asserts the positive
//!   benefic-aspect `any(...)` test (longevity.py:46-48, 124-127).
//!   Code wins.
//! * `charts.benefics_and_malefics`: the `mars_*` counts actually compare
//!   against `planet_positions[4]` — Mercury's sign (charts.py:2228-2231).
//! * `_stronger_planet_new` Rule 2 compares the dispositor's *planet id*
//!   against a house/sign index in its conjunction count (house.py:506,
//!   517), and Rule 3's second branch compares a strength against itself
//!   so it can never fire (house.py:546-547). Both mirrored.
//! * Madhyayu: the Mercury/Venus/Jupiter check (longevity.py:150-151) is
//!   computed into `mc` and then **overwritten** (152-153) by the
//!   all-planets-in-middle-four test before appending. Only the appended
//!   list (3 bools) is mirrored; the dead computation is documented at
//!   [`madhyayu_checks`] and is not returned.
//!
//! # One deliberate divergence: Alpayu check 3
//!
//! longevity.py:89-91 is missing an `and` between the second and third
//! conjuncts, so Python parses `(Sun == Moon) (rel(Mars) == 7)` as a
//! *call* of a bool. When Moon and Mars share a sign the first conjunct
//! is true, so Python evaluates that call and raises
//! `TypeError: 'bool' object is not callable` (the service then reports
//! `alpayu_checks_error` instead of a list, service.py:1009-1010).
//! This crate's `-> Vec<bool>` signature cannot represent that
//! exception, so check 3 implements the documented intended conjunction
//! (all four conjuncts). For every chart with Moon-sign != Mars-sign
//! (all parity vectors) the result is identical to Python's; only the
//! Moon==Mars-sign case differs (Rust: intended bool; Python: error).
//! [`longevity_report_mode`] with [`AlpayuMode::OracleError`]
//! reproduces the Python/service error for exactly that case
//! (`alpayu_checks_error`, service.py:1009-1010); with
//! [`AlpayuMode::Intended`] it is bit-identical to
//! [`longevity_report`].
//!
//! # Dynamic benefics/malefics from positions alone
//!
//! `charts.malefics/benefics` (method 2) classify the Moon by tithi and
//! Mercury by association. From positions alone the tithi is rebuilt as
//! `ceil((moon - sun mod 360) / 12)` — exactly
//! `drik.tithi_using_planet_speed`'s index (drik.py:691-694, the default
//! path at drik.py:734-735 with const.py:1312). This differs from
//! `jyotish-panchanga::tithi_index` (floor+1) only at exact 12-degree
//! elongation boundaries, where Python's `ceil` is mirrored here. The
//! pre-Mahabharatha tithi increment (drik.py:707-709, dates before
//! JD 588465) cannot be applied — positions carry no JD — and is the
//! only known tithi-source divergence, irrelevant for modern charts.
//!
//! Calculation data only: never present the classification as a
//! lifespan or death-timing prediction (service.py:1012-1015).

use jyotish_core::{house_from, sign_of_longitude};
use jyotish_ephem::Ephemeris;

/// Planet IDs (engine convention): 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu.
const SUN: usize = 0;
const MOON: usize = 1;
const MARS: usize = 2;
const MERCURY: usize = 3;
const JUPITER: usize = 4;
const VENUS: usize = 5;
const SATURN: usize = 6;
const RAHU: usize = 7;
const KETU: usize = 8;

/// Life-span classification codes (`longevity.life_span_range` docstring,
/// longevity.py:157-158; names at service.py:993).
pub const LIFE_SPAN_NAMES: [(i64, &str); 3] = [(0, "Alpayu"), (1, "Madhyayu"), (2, "Poornayu")];

/// `const.natural_benefics` (const.py:368).
const NATURAL_BENEFICS: [usize; 2] = [JUPITER, VENUS];
/// `const.natural_malefics` (const.py:369).
const NATURAL_MALEFICS: [usize; 5] = [SUN, MARS, SATURN, RAHU, KETU];
/// `const.SUN_TO_SATURN` (const.py:161).
const SUN_TO_SATURN: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];

/// `const._FRIEND` (const.py:400) and `_EXALTED_UCCHAM` (399).
const FRIEND: i32 = 3;
const EXALTED: i32 = 4;

/// `const.house_strengths_of_planets` (const.py:405-419), rows Sun..Ketu,
/// columns Ar..Pi. Only the `< _FRIEND` / `> _FRIEND` thresholds and the
/// exalted code are consulted by longevity.
const HOUSE_STRENGTHS: [[i32; 12]; 9] = [
    [4, 1, 2, 2, 5, 2, 0, 3, 3, 1, 1, 3], // Sun
    [2, 4, 3, 5, 3, 3, 2, 0, 2, 2, 2, 2], // Moon
    [5, 2, 1, 0, 3, 1, 2, 5, 3, 4, 2, 3], // Mars
    [2, 3, 5, 1, 3, 5, 3, 2, 2, 2, 2, 0], // Mercury
    [3, 1, 1, 4, 3, 1, 1, 3, 5, 0, 2, 5], // Jupiter
    [2, 5, 3, 1, 1, 0, 5, 2, 3, 3, 3, 4], // Venus
    [0, 3, 3, 1, 1, 3, 4, 1, 2, 5, 5, 2], // Saturn
    [1, 4, 4, 1, 1, 3, 3, 0, 0, 3, 1, 3], // Rahu
    [1, 0, 0, 1, 1, 3, 3, 4, 4, 3, 1, 3], // Ketu
];

/// Static sign lords: `const.house_owners` derived at const.py:526
/// (transpose == `_OWNER_RULER`), spelled out at const.py:527.
/// Scorpio (7) / Aquarius (10) are overridden dynamically by
/// [`house_owner`] (house.py:940-953); the dispositor in
/// `_stronger_planet_new` Rule 2 deliberately uses this static table.
const HOUSE_OWNERS: [usize; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// `const.houses_of_rahu_kethu` (const.py:393), indexed by planet id.
const HOUSES_OF_RAHU_KETHU: [usize; 9] = [0, 0, 0, 0, 0, 0, 0, 10, 7];

/// `const.movable_signs / fixed_signs / dual_signs` (const.py:533-538).
const MOVABLE_SIGNS: [usize; 4] = [0, 3, 6, 9];
const FIXED_SIGNS: [usize; 4] = [1, 4, 7, 10];
const DUAL_SIGNS: [usize; 4] = [2, 5, 8, 11];

/// `const.graha_drishti` house offsets (1-based), Sun..Ketu (const.py:532).
const GRAHA_DRISHTI: [&[usize]; 9] = [
    &[7],
    &[7],
    &[4, 7, 8],
    &[7],
    &[5, 7, 9],
    &[7],
    &[3, 7, 10],
    &[7],
    &[7],
];

/// D1 chart input replacing Python's internal
/// `charts.divisional_chart(jd, place, divisional_chart_factor=1)` calls
/// (longevity.py:33, 72, 131; `life_span_range` uses `rasi_chart`,
/// longevity.py:176 — also D1).
///
/// `planets[p]` is `(sign index 0..=11, degree in sign)`, Sun..Ketu.
/// `lagna_sign`/`lagna_deg` follow the same convention: `lagna_deg` is
/// the degree *in the lagna sign*, not the full longitude (use
/// [`ChartInput::from_longitudes`] to split full longitudes). Signs are
/// normalised mod 12 and degrees mod 30 defensively.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartInput {
    pub planets: [Option<(usize, f64)>; 9],
    pub lagna_sign: usize,
    pub lagna_deg: f64,
}

impl Default for ChartInput {
    /// All planets absent, Aries lagna (see module docs on `None`).
    fn default() -> Self {
        ChartInput {
            planets: [None; 9],
            lagna_sign: 0,
            lagna_deg: 0.0,
        }
    }
}

impl ChartInput {
    /// Build from full sidereal longitudes `[Sun..Ketu]` (deg 0..360)
    /// and the full lagna longitude. Non-finite planet longitudes become
    /// `None`; a non-finite lagna falls back to Aries 0.
    pub fn from_longitudes(longitudes: [f64; 9], lagna_deg_longitude: f64) -> Self {
        let mut planets = [None; 9];
        for (slot, lon) in planets.iter_mut().zip(longitudes.iter()) {
            if lon.is_finite() {
                let (sign, deg) = sign_of_longitude(*lon);
                *slot = Some((sign, deg));
            }
        }
        let (lagna_sign, lagna_deg) = if lagna_deg_longitude.is_finite() {
            sign_of_longitude(lagna_deg_longitude)
        } else {
            (0, 0.0)
        };
        ChartInput {
            planets,
            lagna_sign,
            lagna_deg,
        }
    }

    /// Normalised lagna sign index.
    fn asc(&self) -> usize {
        self.lagna_sign % 12
    }

    /// Lagna degree in sign (normalised to 0..30; 0 if non-finite).
    fn lagna_deg_in_sign(&self) -> f64 {
        if self.lagna_deg.is_finite() {
            self.lagna_deg.rem_euclid(30.0)
        } else {
            0.0
        }
    }

    /// Sign index of a planet, if present.
    fn sign(&self, planet: usize) -> Option<usize> {
        self.planets[planet].map(|(s, _)| s % 12)
    }

    /// Degree in sign of a planet, if present and finite (0..30).
    fn deg(&self, planet: usize) -> Option<f64> {
        self.planets[planet].and_then(|(_, d)| {
            if d.is_finite() {
                Some(d.rem_euclid(30.0))
            } else {
                None
            }
        })
    }

    /// Full longitude (sign*30 + deg) of a planet, if usable.
    fn longitude(&self, planet: usize) -> Option<f64> {
        match (self.sign(planet), self.deg(planet)) {
            (Some(s), Some(d)) => Some(s as f64 * 30.0 + d),
            _ => None,
        }
    }

    /// House (1..=12) of a planet counted from lagna:
    /// `house.get_relative_house_of_planet` (house.py:32), via
    /// `jyotish_core::house_from`.
    fn relative_house(&self, planet: usize) -> Option<u8> {
        self.sign(planet).map(|s| house_from(s, self.asc()))
    }
}

// ---------------------------------------------------------------------
// Small sign/house helpers (house.py / const.py)
// ---------------------------------------------------------------------

/// Kendra (quadrant) signs of a raasi: `house.quadrants_of_the_raasi` ==
/// `kendra_aspects_of_the_raasi` (house.py:89-90) with HOUSE_1/4/7/10 =
/// 0/3/6/9 (const.py:164-165).
fn kendra_signs(raasi: usize) -> [usize; 4] {
    let r = raasi % 12;
    [r, (r + 3) % 12, (r + 6) % 12, (r + 9) % 12]
}

fn sign_is(pos: &ChartInput, planet: usize, sign: usize) -> bool {
    pos.sign(planet) == Some(sign % 12)
}

fn same_sign(pos: &ChartInput, a: usize, b: usize) -> bool {
    match (pos.sign(a), pos.sign(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

fn rel_is(pos: &ChartInput, planet: usize, house: u8) -> bool {
    pos.relative_house(planet) == Some(house)
}

fn rel_in(pos: &ChartInput, planet: usize, houses: &[u8]) -> bool {
    pos.relative_house(planet)
        .is_some_and(|h| houses.contains(&h))
}

fn sign_in_kendra_of(pos: &ChartInput, planet: usize, raasi: usize) -> bool {
    pos.sign(planet)
        .is_some_and(|s| kendra_signs(raasi).contains(&s))
}

/// `const.house_strengths_of_planets[planet][sign_of_planet]`, if present.
fn strength(pos: &ChartInput, planet: usize) -> Option<i32> {
    pos.sign(planet).map(|s| HOUSE_STRENGTHS[planet][s])
}

/// Graha-drishti target signs of a planet in its own sign:
/// `[(h + house - 1) % 12 for h in const.graha_drishti[p]]`
/// (house.py:228).
fn graha_aspected_signs(pos: &ChartInput, planet: usize) -> Vec<usize> {
    match pos.sign(planet) {
        Some(h) => GRAHA_DRISHTI[planet]
            .iter()
            .map(|&off| (off + h - 1) % 12)
            .collect(),
        None => Vec::new(),
    }
}

/// Planets aspected by `planet` via graha drishti only:
/// `house.aspected_planets_of_the_planet` (house.py:325-333), which uses
/// `graha_drishti_from_chart` (206-232) — raasi drishti is *not* included
/// here (contrast `graha_drishti_of_the_planet`, house.py:233-254).
/// Lagna tokens are stripped by the oracle (house.py:230); this port
/// only ever returns planet IDs 0..=8, in Sun..Ketu order.
fn aspected_planets_of_planet(pos: &ChartInput, planet: usize) -> Vec<usize> {
    let targets = graha_aspected_signs(pos, planet);
    (0..9)
        .filter(|&p| pos.sign(p).is_some_and(|s| targets.contains(&s)))
        .collect()
}

/// Raasi-drishti target signs of a sign: `_get_raasi_drishti()` merged
/// map (house.py:255-288). Mirrors the oracle's non-modular adjacency
/// tests (`fs != ms+1 and fs != ms-1` with no wraparound).
fn raasi_drishti_of_sign(sign: usize) -> Vec<usize> {
    let s = sign % 12;
    if MOVABLE_SIGNS.contains(&s) {
        FIXED_SIGNS
            .iter()
            .copied()
            .filter(|&fs| fs as i64 != s as i64 + 1 && fs as i64 != s as i64 - 1)
            .collect()
    } else if FIXED_SIGNS.contains(&s) {
        MOVABLE_SIGNS
            .iter()
            .copied()
            .filter(|&ms| ms as i64 != s as i64 + 1 && ms as i64 != s as i64 - 1)
            .collect()
    } else {
        DUAL_SIGNS.iter().copied().filter(|&ds| ds != s).collect()
    }
}

/// Planets whose *sign's* raasi drishti falls on `raasi`:
/// `house.aspected_planets_of_the_raasi` (house.py:350-356).
fn aspected_planets_of_raasi(pos: &ChartInput, raasi: usize) -> Vec<usize> {
    (0..9)
        .filter(|&p| {
            pos.sign(p)
                .is_some_and(|s| raasi_drishti_of_sign(s).contains(&raasi))
        })
        .collect()
}

// ---------------------------------------------------------------------
// Stronger planet / house owner (house.py:387-577, 940-953)
// ---------------------------------------------------------------------

fn modality_rank(sign: usize) -> i32 {
    if DUAL_SIGNS.contains(&sign) {
        3
    } else if FIXED_SIGNS.contains(&sign) {
        2
    } else {
        1
    }
}

/// `house._stronger_planet_new` (house.py:455-577); `None` when its
/// Rule 4 ties (the caller then applies Rule 5b). Both planet signs must
/// be present, otherwise `None`.
#[allow(clippy::all)] // Rule 3's second branch is a deliberate tautology.
fn stronger_planet_new(pos: &ChartInput, p1: usize, p2: usize) -> Option<usize> {
    if p1 == p2 {
        return Some(p1);
    }
    let h1 = pos.sign(p1)?;
    let h2 = pos.sign(p2)?;
    let nodes = [RAHU, KETU];
    let lord_house = if nodes.contains(&p1) {
        Some(HOUSES_OF_RAHU_KETHU[p1])
    } else if nodes.contains(&p2) {
        Some(HOUSES_OF_RAHU_KETHU[p2])
    } else {
        None
    };
    let either_node = nodes.contains(&p1) || nodes.contains(&p2);
    // Basic rule (house.py:482-487).
    if let Some(lh) = lord_house {
        if either_node && h1 == lh && h2 != lh {
            return Some(p2);
        }
        if either_node && h2 == lh && h1 != lh {
            return Some(p1);
        }
    }
    // Rule 1: more co-occupants wins; lagna counts (p_to_h includes 'L'),
    // self excluded (house.py:490-500).
    let occupants = |h: usize| -> usize {
        let lagna = usize::from(pos.asc() == h);
        let planets = (0..9).filter(|&p| pos.sign(p) == Some(h)).count();
        lagna + planets
    };
    let c1 = occupants(h1).saturating_sub(1);
    let c2 = occupants(h2).saturating_sub(1);
    if c1 > c2 {
        return Some(p1);
    }
    if c2 > c1 {
        return Some(p2);
    }
    // Rule 2: conjunction/aspect with Mercury, Jupiter, dispositor
    // (house.py:501-538). Oracle bug mirrored: in the conjunction count
    // the dispositor's *planet id* is compared against the house/sign
    // index (`[p_to_h[3], p_to_h[4], dispositor].count(house)`, :506).
    // The dispositor is the *static* `const.house_owners[house]` here.
    let rule2_count = |ph: usize| -> usize {
        let dispositor = HOUSE_OWNERS[ph % 12];
        let conj = [pos.sign(MERCURY), pos.sign(JUPITER), Some(dispositor)]
            .iter()
            .filter(|&&v| v == Some(ph))
            .count();
        let aspects = aspected_planets_of_raasi(pos, ph);
        let asp = [MERCURY, JUPITER, dispositor]
            .iter()
            .filter(|mp| aspects.contains(mp))
            .count();
        conj + asp
    };
    let r1 = rule2_count(h1);
    let r2 = rule2_count(h2);
    if r1 > r2 {
        return Some(p1);
    }
    if r2 > r1 {
        return Some(p2);
    }
    // Rule 3 (house.py:542-549): exalted wins — but the oracle's second
    // branch compares `strength[p2]` against itself, so it can never
    // fire. Mirrored literally.
    if HOUSE_STRENGTHS[p1][h1] == EXALTED && HOUSE_STRENGTHS[p1][h1] > HOUSE_STRENGTHS[p2][h2] {
        return Some(p1);
    }
    if HOUSE_STRENGTHS[p2][h2] == EXALTED && HOUSE_STRENGTHS[p2][h2] > HOUSE_STRENGTHS[p2][h2] {
        return Some(p2);
    }
    // Rule 4: dual > fixed > movable (house.py:557-576).
    let (m1, m2) = (modality_rank(h1), modality_rank(h2));
    if m1 > m2 {
        return Some(p1);
    }
    if m2 > m1 {
        return Some(p2);
    }
    None
}

/// `house.stronger_planet_from_planet_positions(..., check_during_dhasa=False)`
/// (house.py:387-454) for the only pairs longevity needs (Mars/Ketu,
/// Saturn/Rahu): `_stronger_planet_new`, else Rule 5b — the planet more
/// advanced (higher degree-in-sign) wins, ties go to the second planet
/// (house.py:448-454). The forced-owner config overrides
/// (`const.scorpio/aquarius_owner_for_dhasa_calculations`, const.py:
/// 1397-1398) default to `None` and are not modelled; a missing planet
/// yields the other one (or `None` if both are absent).
fn stronger_planet(pos: &ChartInput, p1: usize, p2: usize) -> Option<usize> {
    match (pos.sign(p1), pos.sign(p2)) {
        (None, Some(_)) => return Some(p2),
        (Some(_), None) => return Some(p1),
        (None, None) => return None,
        _ => {}
    }
    if p1 == p2 {
        return Some(p1);
    }
    if let Some(s) = stronger_planet_new(pos, p1, p2) {
        return Some(s);
    }
    match (pos.deg(p1), pos.deg(p2)) {
        (Some(d1), Some(d2)) if d1 > d2 => Some(p1),
        _ => Some(p2),
    }
}

/// `house.house_owner_from_planet_positions` (house.py:940-953) with the
/// oracle's default (unforced) co-lords: Scorpio -> stronger of
/// Mars/Ketu, Aquarius -> stronger of Saturn/Rahu; every other sign ->
/// static `const.house_owners[sign]`. Falls back to the static lord
/// (Mars/Saturn) when the co-lord planets are absent.
fn house_owner(pos: &ChartInput, sign: usize) -> usize {
    match sign % 12 {
        7 => stronger_planet(pos, MARS, KETU).unwrap_or(HOUSE_OWNERS[7]),
        10 => stronger_planet(pos, SATURN, RAHU).unwrap_or(HOUSE_OWNERS[10]),
        s => HOUSE_OWNERS[s],
    }
}

// ---------------------------------------------------------------------
// Dynamic benefics / malefics (charts.py:2195-2250, method 2)
// ---------------------------------------------------------------------

/// Tithi index from Sun/Moon longitudes alone:
/// `ceil(elongation/12)` with elongation `(moon - sun) mod 360`, as in
/// `drik.tithi_using_planet_speed` (drik.py:691-694; elongation 0 -> 0).
fn tithi_index_from_longitudes(pos: &ChartInput) -> Option<i64> {
    let elong = (pos.longitude(MOON)? - pos.longitude(SUN)?).rem_euclid(360.0);
    Some((elong / 12.0).ceil() as i64)
}

/// `charts.benefics_and_malefics(jd, place, method=2)` rebuilt from
/// positions (charts.py:2195-2250; `benefics` :2251, `malefics` :2272):
/// naturals first (const.py:368-369), Moon joins the malefics iff
/// tithi > 15 (charts.py:2217-2221), Mercury joins by co-sign counts
/// against **Mercury's** sign — `planet_positions[4]` despite the
/// `mars_*` names (charts.py:2228-2248) — with the closest-occupant
/// tie-break (lagna, if co-sign, is the first candidate in oracle
/// order and decides for the malefic side). Returns both lists sorted
/// and deduplicated, as the oracle does (charts.py:2249).
///
/// Moon is added only when Sun+Moon longitudes are present (tithi
/// computable); Mercury only when present.
pub fn benefics_and_malefics(positions: &ChartInput) -> (Vec<usize>, Vec<usize>) {
    let mut benefics: Vec<usize> = NATURAL_BENEFICS.to_vec();
    let mut malefics: Vec<usize> = NATURAL_MALEFICS.to_vec();
    match tithi_index_from_longitudes(positions) {
        Some(tithi) if tithi > 15 => malefics.push(MOON),
        Some(_) => benefics.push(MOON),
        None => {}
    }
    if let Some(merc_sign) = positions.sign(MERCURY) {
        let merc_deg = positions.deg(MERCURY).unwrap_or(0.0);
        let ben_count = benefics
            .iter()
            .filter(|&&p| same_sign(positions, p, MERCURY))
            .count();
        let mal_count = malefics
            .iter()
            .filter(|&&p| same_sign(positions, p, MERCURY))
            .count();
        if (ben_count == 0 && mal_count == 0) || ben_count > mal_count {
            benefics.push(MERCURY);
        } else if mal_count > ben_count {
            malefics.push(MERCURY);
        } else {
            // Tie (charts.py:2238-2248): occupant of Mercury's sign
            // closest in degree-in-sign; first candidate wins ties
            // (Python `min`). `None` here encodes the lagna 'L'.
            let mut candidates: Vec<Option<usize>> = Vec::new();
            let mut cand_degs: Vec<f64> = Vec::new();
            if positions.asc() == merc_sign {
                candidates.push(None);
                cand_degs.push(positions.lagna_deg_in_sign());
            }
            for p in 0..9 {
                if p == MERCURY {
                    continue;
                }
                if positions.sign(p) == Some(merc_sign) {
                    if let Some(d) = positions.deg(p) {
                        candidates.push(Some(p));
                        cand_degs.push(d);
                    }
                }
            }
            let mut closest: Option<usize> = None;
            let mut best = f64::INFINITY;
            for (cand, deg) in candidates.iter().zip(cand_degs.iter()) {
                let diff = (deg - merc_deg).abs();
                if diff < best {
                    best = diff;
                    closest = *cand;
                }
            }
            match closest {
                Some(p) if benefics.contains(&p) => benefics.push(MERCURY),
                _ => malefics.push(MERCURY),
            }
        }
    }
    benefics.sort_unstable();
    benefics.dedup();
    malefics.sort_unstable();
    malefics.dedup();
    (benefics, malefics)
}

// ---------------------------------------------------------------------
// The three check groups (longevity.py:32-155)
// ---------------------------------------------------------------------

/// `_baladrishta_checks` (longevity.py:32-70): 6 bools, in oracle order.
///
/// 1. Moon in a kendra of any natural malefic (:43).
/// 2. Moon in 7/8/12, conjoined a natural malefic, and aspected
///    (graha drishti) by a natural benefic (:46-48; positive, despite
///    the "without benefic aspects" comment).
/// 3. All dynamic malefics in 2/6/8/12 from lagna (:51).
/// 4. Weak Moon (strength < friend) in lagna or 8th, and — bug-for-bug —
///    some natural-malefic *planet id* is a kendra sign index of the
///    Moon's sign (:54-56).
/// 5. Moon in lagna, Sun in 9th, Mars in 8th, Saturn in 12th (:60-62).
/// 6. Moon in 8th, Mars in 7th, Rahu in 9th, Jupiter in 3rd (:65-68).
pub fn baladrishta_checks(positions: &ChartInput) -> Vec<bool> {
    let asc = positions.asc();
    let (_benefics, malefics) = benefics_and_malefics(positions);
    // 1 (:43)
    let c1 = positions.sign(MOON).is_some_and(|moon_sign| {
        NATURAL_MALEFICS.iter().any(|&m| {
            positions
                .sign(m)
                .is_some_and(|ms| kendra_signs(ms).contains(&moon_sign))
        })
    });
    // 2 (:46-48)
    let c2 = rel_in(positions, MOON, &[7, 8, 12])
        && NATURAL_MALEFICS
            .iter()
            .any(|&m| same_sign(positions, MOON, m))
        && NATURAL_BENEFICS
            .iter()
            .any(|&b| aspected_planets_of_planet(positions, b).contains(&MOON));
    // 3 (:51) — malefics() defaults to D1/method 2 regardless of factor.
    let c3 = malefics
        .iter()
        .all(|&m| rel_in(positions, m, &[2, 6, 8, 12]));
    // 4 (:54-56) — literal bug: `m` (planet id) tested against the
    // Moon's kendra *sign indices*, not `p_to_h[m]`.
    let c4 = strength(positions, MOON).is_some_and(|s| s < FRIEND)
        && (sign_is(positions, MOON, asc) || rel_is(positions, MOON, 8))
        && positions.sign(MOON).is_some_and(|moon_sign| {
            let kendra = kendra_signs(moon_sign);
            NATURAL_MALEFICS.iter().any(|&m| kendra.contains(&m))
        });
    // 5 (:60-62)
    let c5 = sign_is(positions, MOON, asc)
        && rel_is(positions, SUN, 9)
        && rel_is(positions, MARS, 8)
        && rel_is(positions, SATURN, 12);
    // 6 (:65-68)
    let c6 = rel_is(positions, MOON, 8)
        && rel_is(positions, MARS, 7)
        && rel_is(positions, RAHU, 9)
        && rel_is(positions, JUPITER, 3);
    vec![c1, c2, c3, c4, c5, c6]
}

/// `_alpayu_checks` (longevity.py:71-129): 10 bools, in oracle order.
///
/// Check 3 divergence: see the module docs — longevity.py:89-91 lacks
/// an `and`, so Python raises `TypeError` when Moon-sign == Mars-sign;
/// the intended four-way conjunction is implemented here.
pub fn alpayu_checks(positions: &ChartInput) -> Vec<bool> {
    let asc = positions.asc();
    let eighth_sign = (asc + 7) % 12; // `(asc_house+7)%12` throughout
    let eighth_lord = house_owner(positions, eighth_sign);
    let lagna_lord = house_owner(positions, asc);
    let (benefics, malefics) = benefics_and_malefics(positions);

    // 1 (:82-84): Saturn/8th, Mars/5th, Ketu in lagna sign.
    let a1 =
        rel_is(positions, SATURN, 8) && rel_is(positions, MARS, 5) && sign_is(positions, KETU, asc);
    // 2 (:86): all dynamic malefics in 6/8/12.
    let a2 = malefics.iter().all(|&m| rel_in(positions, m, &[6, 8, 12]));
    // 3 (:89-91, intended conjunction; see module-doc divergence note):
    // Moon==Mars sign, Sun==Moon sign, Mars in 7th, Saturn in lagna.
    let a3 = same_sign(positions, MOON, MARS)
        && same_sign(positions, SUN, MOON)
        && rel_is(positions, MARS, 7)
        && sign_is(positions, SATURN, asc);
    // 4 (:94-95): 8th lord in lagna with Ketu.
    let a4 = sign_is(positions, eighth_lord, asc) && sign_is(positions, KETU, asc);
    // 5 (:99): a natural malefic with Moon in the lagna sign.
    let a5 = NATURAL_MALEFICS
        .iter()
        .any(|&m| same_sign(positions, MOON, m) && sign_is(positions, m, asc));
    // 6 (:102-105): 8th lord in lagna and lagna lord weaker than friend.
    let a6 = sign_is(positions, eighth_lord, asc)
        && strength(positions, lagna_lord).is_some_and(|s| s < FRIEND);
    // 7 (:108-110): lagna-Scorpio (sign 7) with Sun and Jupiter there,
    // and 8th lord in a kendra of lagna. (`any([...])` of one bool.)
    let a7 = sign_is(positions, SUN, asc)
        && sign_is(positions, JUPITER, asc)
        && asc == 7
        && sign_in_kendra_of(positions, eighth_lord, asc);
    // 8 (:114-116): Rahu/7th, Moon/8th, Jupiter in lagna.
    let a8 = rel_is(positions, RAHU, 7)
        && rel_is(positions, MOON, 8)
        && sign_is(positions, JUPITER, asc);
    // 9 (:119-121): Saturn in lagna, lagna lord is a dynamic malefic,
    // all dynamic benefics in 3/6/9/12. (`lagna_lord` from :103.)
    let a9 = sign_is(positions, SATURN, asc)
        && malefics.contains(&lagna_lord)
        && benefics
            .iter()
            .all(|&b| rel_in(positions, b, &[3, 6, 9, 12]));
    // 10 (:124-127): lagna lord == 8th lord's sign == 8th sign, a dynamic
    // malefic there, and a natural benefic aspects the lagna lord
    // (positive `any`, despite the "without beneficial aspect" comment).
    let a10 = same_sign(positions, lagna_lord, eighth_lord)
        && sign_is(positions, lagna_lord, eighth_sign)
        && malefics
            .iter()
            .any(|&m| same_sign(positions, m, lagna_lord))
        && NATURAL_BENEFICS
            .iter()
            .any(|&b| aspected_planets_of_planet(positions, b).contains(&lagna_lord));
    vec![a1, a2, a3, a4, a5, a6, a7, a8, a9, a10]
}

/// `_madhyayu_checks` (longevity.py:130-155): exactly the 3 bools the
/// oracle *appends*, in order:
///
/// 1. Lord of the 3rd or 6th from lagna sits in a kendra of lagna
///    (:141-142).
/// 2. At least two of (8th, 10th, 11th lords) are stronger than friend
///    (`house_strengths > _FRIEND`, :145-148).
/// 3. **Appended** test (:152-154): all of Sun..Saturn in houses
///    5/6/7/8 from lagna.
///
/// Dead computation (documented, not returned): longevity.py:150-151
/// first computes `mc = all(Mercury/Venus/Jupiter in houses 2/3/11)`,
/// then *overwrites* `mc` with the middle-four test above before
/// appending. The 2/3/11 test therefore never reaches the output list
/// (service.py exposes the appended 3 bools only); see the test
/// `madhyayu_dead_check_is_not_appended` for a chart where the dead
/// test is `true` but the appended third bool is `false`.
pub fn madhyayu_checks(positions: &ChartInput) -> Vec<bool> {
    let asc = positions.asc();
    let lord_of = |offset: usize| house_owner(positions, (asc + offset) % 12);
    // 1 (:141-142): 3rd lord (offset +2) or 6th lord (offset +5) in kendra.
    let m1 = sign_in_kendra_of(positions, lord_of(2), asc)
        || sign_in_kendra_of(positions, lord_of(5), asc);
    // 2 (:145-148): powerful = strength > _FRIEND (3).
    let powerful = [lord_of(7), lord_of(9), lord_of(10)]
        .iter()
        .filter(|&&p| strength(positions, p).is_some_and(|s| s > FRIEND))
        .count();
    let m2 = powerful >= 2;
    // Dead (:150-151): Mercury/Venus/Jupiter in 2/3/11 — computed by the
    // oracle into `mc`, overwritten at :153, never appended. Not part of
    // the returned list; kept only as this note (see fn docs).
    // 3 appended (:152-154): Sun..Saturn all in middle four (5-8).
    let m3 = SUN_TO_SATURN
        .iter()
        .all(|&p| rel_in(positions, p, &[5, 6, 7, 8]));
    vec![m1, m2, m3]
}

// ---------------------------------------------------------------------
// Life-span classification (longevity.py:156-199)
// ---------------------------------------------------------------------

/// `_get_aayu(sign1, sign2)` (longevity.py:160-175): pair modality ->
/// 0/1/2, following the oracle's branch order. Sign sets are
/// `const.fixed_signs / movable_signs / dual_signs` (const.py:533-538).
// Parity: dual/dual (:165-166) and fixed/movable (:167-169) are
// separate oracle branches that both return 1 — kept separate, not
// merged, so the branch order stays 1:1 with longevity.py.
#[allow(clippy::if_same_then_else)]
fn aayu(sign1: usize, sign2: usize) -> i64 {
    let s1 = sign1 % 12;
    let s2 = sign2 % 12;
    let in_set = |set: &[usize], s: usize| set.contains(&s);
    if in_set(&FIXED_SIGNS, s1) && in_set(&FIXED_SIGNS, s2) {
        0
    } else if in_set(&MOVABLE_SIGNS, s1) && in_set(&MOVABLE_SIGNS, s2) {
        2
    } else if in_set(&DUAL_SIGNS, s1) && in_set(&DUAL_SIGNS, s2) {
        1
    } else if (in_set(&FIXED_SIGNS, s1) && in_set(&MOVABLE_SIGNS, s2))
        || (in_set(&MOVABLE_SIGNS, s1) && in_set(&FIXED_SIGNS, s2))
    {
        1
    } else if (in_set(&DUAL_SIGNS, s1) && in_set(&MOVABLE_SIGNS, s2))
        || (in_set(&MOVABLE_SIGNS, s1) && in_set(&DUAL_SIGNS, s2))
    {
        0
    } else {
        // fixed/dual in either order (the only remaining combination)
        2
    }
}

/// Name for a life-span code (service.py:993).
///
/// Legacy behaviour kept unchanged: codes `0` -> `"Alpayu"` and
/// `1` -> `"Madhyayu"`, and *every* other code (including the valid
/// `2` and any invalid code) -> `"Poornayu"`. Prefer
/// [`life_span_name_checked`] when the code is untrusted, since it
/// returns `None` for invalid codes instead of silently reporting
/// `"Poornayu"`.
pub fn life_span_name(code: i64) -> &'static str {
    match code {
        0 => "Alpayu",
        1 => "Madhyayu",
        _ => "Poornayu",
    }
}

/// Checked name for a life-span code (service.py:993):
/// `0` -> `Some("Alpayu")`, `1` -> `Some("Madhyayu")`,
/// `2` -> `Some("Poornayu")`, any other code -> `None`.
///
/// Unlike [`life_span_name`], invalid codes are not silently mapped
/// to `"Poornayu"`.
pub fn life_span_name_checked(code: u8) -> Option<&'static str> {
    match code {
        0 => Some("Alpayu"),
        1 => Some("Madhyayu"),
        2 => Some("Poornayu"),
        _ => None,
    }
}

/// `life_span_range(jd, place)` (longevity.py:156-199) over positions:
///
/// * group[0] = aayu(lagna-lord's sign, 8th-lord's sign) (:185),
/// * group[1] = aayu(lagna sign, Moon's sign) (:186),
/// * group[2] = aayu(lagna sign, Hora Lagna sign) (:187) — `hora_lagna_deg`
///   supplies the Hora Lagna (full longitude; only its sign is used,
///   [:0] at :183; non-finite input falls back to the lagna sign).
///
/// Resolution mirrors the Counter logic (:188-199): all equal -> that
/// value; exactly two distinct -> the majority (`max` by count); all
/// three different -> group[2], unless the Moon is in the lagna sign or
/// opposite it, in which case group[1] (:196-198).
///
/// With sparse input an uncomputable group element is omitted (the
/// Hora-Lagna element is always computable); the same Counter rules
/// then apply to the remaining elements.
pub fn life_span_classification(
    positions: &ChartInput,
    hora_lagna_deg: f64,
) -> (i64, &'static str) {
    let asc = positions.asc();
    let eighth_sign = (asc + 7) % 12;
    let lagna_lord = house_owner(positions, asc);
    let eighth_lord = house_owner(positions, eighth_sign);
    let hora_sign = if hora_lagna_deg.is_finite() {
        sign_of_longitude(hora_lagna_deg).0
    } else {
        asc
    };
    let g0 = match (positions.sign(lagna_lord), positions.sign(eighth_lord)) {
        (Some(a), Some(b)) => Some(aayu(a, b)),
        _ => None,
    };
    let g1 = positions.sign(MOON).map(|m| aayu(asc, m));
    let g2 = aayu(asc, hora_sign);
    let group: Vec<i64> = [g0, g1, Some(g2)].into_iter().flatten().collect();

    // Distinct values in first-occurrence order (Counter order).
    let mut distinct: Vec<i64> = Vec::new();
    for &v in &group {
        if !distinct.contains(&v) {
            distinct.push(v);
        }
    }
    let code = if distinct.len() == 1 {
        distinct[0]
    } else if distinct.len() == 2 {
        // Majority; ties (only possible with sparse input) go to the
        // first-encountered value, as Python's `max(counter, key=get)`.
        let mut best = distinct[0];
        let mut best_count = 0usize;
        for &v in &distinct {
            let c = group.iter().filter(|&&x| x == v).count();
            if c > best_count {
                best_count = c;
                best = v;
            }
        }
        best
    } else {
        // All different (:195-198): group[2] unless Moon == asc or
        // opposite asc, then group[1].
        let moon = positions.sign(MOON);
        if moon == Some(asc) || moon == Some((asc + 6) % 12) {
            g1.unwrap_or(g2)
        } else {
            g2
        }
    };
    (code, life_span_name(code))
}

/// Aggregate report mirroring `app/service.py:longevity_block`'s engine
/// payload (service.py:998-1008): classification code/name plus the
/// three check lists. The service's `profile`/`note` keys are
/// service-layer concerns and are not part of this engine type; its
/// per-section `<key>_error` fallbacks (service.py:1000-1010) have no
/// counterpart in this total function — opt in to the Alpayu
/// one via [`longevity_report_mode`] with [`AlpayuMode::OracleError`]
/// (see module docs on the Alpayu-check-3 divergence).
#[derive(Debug, Clone, PartialEq)]
pub struct LongevityReport {
    pub life_span_classification_code: i64,
    pub life_span_classification_name: &'static str,
    pub baladrishta_checks: Vec<bool>,
    pub alpayu_checks: Vec<bool>,
    pub madhyayu_checks: Vec<bool>,
}

impl LongevityReport {
    /// `(code, name)` pair, as in the service's nested object.
    pub fn classification(&self) -> (i64, &'static str) {
        (
            self.life_span_classification_code,
            self.life_span_classification_name,
        )
    }
}

/// Full longevity report from D1 positions (the crate's primary API):
/// [`life_span_classification`] + the three check groups.
pub fn longevity_report(positions: &ChartInput, hora_lagna_deg: f64) -> LongevityReport {
    let (code, name) = life_span_classification(positions, hora_lagna_deg);
    LongevityReport {
        life_span_classification_code: code,
        life_span_classification_name: name,
        baladrishta_checks: baladrishta_checks(positions),
        alpayu_checks: alpayu_checks(positions),
        madhyayu_checks: madhyayu_checks(positions),
    }
}

/// Selects how [`longevity_report_mode`] handles the Alpayu check 3
/// missing-`and` divergence (longevity.py:89-91; see the module docs).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlpayuMode {
    /// Intended four-way conjunction (the current behaviour of
    /// [`longevity_report`]/[`alpayu_checks`]): bit-identical to
    /// [`longevity_report`] for every input.
    Intended,
    /// Mirror the Python oracle: when the Moon sign equals the Mars
    /// sign (degree-agnostic sign equality — the first conjunct at
    /// longevity.py:89), Python evaluates the juxtaposed bool call,
    /// raises `TypeError: 'bool' object is not callable`, and the
    /// hosted service reports `alpayu_checks_error` instead of the
    /// check list (service.py:1009-1010). [`longevity_report_mode`]
    /// returns `Err` in exactly that case; otherwise it behaves
    /// identically to [`AlpayuMode::Intended`].
    OracleError,
}

/// [`longevity_report`] with an explicit [`AlpayuMode`].
///
/// * [`AlpayuMode::Intended`] — identical to [`longevity_report`]
///   (bit-identical, including the intended Alpayu check 3
///   conjunction when Moon-sign == Mars-sign).
/// * [`AlpayuMode::OracleError`] — returns `Err` with an
///   `alpayu_checks_error: TypeError ...` message iff Moon and Mars
///   share a sign (`same_sign(MOON, MARS)`, degrees ignored), mirroring
///   longevity.py:89-91 + service.py:1009-1010; if either planet is
///   absent (`None`) the signs cannot be equal and no error is
///   raised, matching the "first conjunct false" short-circuit.
///
/// `hora_lagna_deg` is the full Hora Lagna longitude, as in
/// [`longevity_report`]/[`life_span_classification`].
pub fn longevity_report_mode(
    positions: &ChartInput,
    hora_lagna_deg: f64,
    mode: AlpayuMode,
) -> Result<LongevityReport, String> {
    if mode == AlpayuMode::OracleError && same_sign(positions, MOON, MARS) {
        return Err(
            "alpayu_checks_error: TypeError: 'bool' object is not callable \
             (longevity.py:89-91 missing-and parity: Moon-sign == Mars-sign)"
                .to_string(),
        );
    }
    Ok(longevity_report(positions, hora_lagna_deg))
}

// ---------------------------------------------------------------------
// Ephemeris convenience (trait has no ascendant: lagna is a parameter)
// ---------------------------------------------------------------------

/// Build a [`ChartInput`] from an ephemeris at `jd_ut` plus an explicit
/// sidereal lagna longitude `lagna_deg` (0..360). The trait exposes only
/// planet longitudes, so the lagna cannot be derived here — Python gets
/// it from `drik.ascendant` inside `charts.rasi_chart`.
pub fn chart_input_from_ephemeris<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<ChartInput, String> {
    if !jd_ut.is_finite() || !lagna_deg.is_finite() {
        return Err(format!(
            "chart_input_from_ephemeris: jd_ut and lagna_deg must be finite, got jd_ut={jd_ut}, lagna_deg={lagna_deg}"
        ));
    }
    let mut longitudes = [0.0; 9];
    for (p, slot) in longitudes.iter_mut().enumerate() {
        let lon = eph.planet_longitude(jd_ut, p as u8)?;
        if !lon.is_finite() {
            return Err(format!(
                "chart_input_from_ephemeris: non-finite longitude for planet {p}: {lon}"
            ));
        }
        *slot = lon;
    }
    Ok(ChartInput::from_longitudes(longitudes, lagna_deg))
}

/// Pure Hora Lagna formula: `norm360(sun_long + elapsed_minutes * 0.5)`
/// (drik.py:2121 with `lagna_rate_factor=0.5`, drik.py:2063-2068).
pub fn hora_lagna_deg_from_elapsed(sun_longitude_deg: f64, elapsed_minutes: f64) -> f64 {
    (sun_longitude_deg + elapsed_minutes * 0.5).rem_euclid(360.0)
}

/// Hora Lagna longitude (deg 0..360) computed the Python way:
/// `drik.hora_lagna` = `special_ascendant(lagna_rate_factor=0.5)`
/// (drik.py:2063-2068, 2081-2123). With the oracle's default
/// `special_lagna_continuity = True` (const.py:1813) the Sun term is the
/// Sun's longitude **at the birth instant** (drik.py:2118-2120), plus
/// 0.5 deg per minute elapsed since that local date's sunrise
/// (drik.py:2109-2111, 2121). Sunrise comes from the panchanga crate's
/// geometric sunrise solver (a few seconds from Swiss
/// `swe.rise_trans`); pre-sunrise births get a negative elapsed term
/// exactly as in Python (sunrise of the same civil date).
///
/// The `special_lagna_continuity = False` branch (drik.py:2118, Sun at
/// sunrise) is not modelled; use [`hora_lagna_deg_from_elapsed`] with
/// the Sun longitude at sunrise if needed. The sunrise conversion
/// assumes a Lahiri sidereal ephemeris (the panchanga crate's default,
/// matching the service's longevity profile).
pub fn hora_lagna_deg<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<f64, String> {
    for (name, v) in [
        ("jd_ut", jd_ut),
        ("tz_hours", tz_hours),
        ("lat_deg", lat_deg),
        ("lon_deg", lon_deg),
    ] {
        if !v.is_finite() {
            return Err(format!("hora_lagna_deg: {name} must be finite, got {v}"));
        }
    }
    if !(-90.0..=90.0).contains(&lat_deg) {
        return Err(format!(
            "hora_lagna_deg: lat_deg must be in -90..=90, got {lat_deg}"
        ));
    }
    let sunrise_ut = jyotish_panchanga::sunrise_jd_ut(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let sun_lon = eph.planet_longitude(jd_ut, SUN as u8)?;
    if !sun_lon.is_finite() {
        return Err(format!(
            "hora_lagna_deg: non-finite Sun longitude {sun_lon}"
        ));
    }
    let elapsed_minutes = (jd_ut - sunrise_ut) * 1440.0;
    Ok(hora_lagna_deg_from_elapsed(sun_lon, elapsed_minutes))
}

/// End-to-end convenience: positions from the ephemeris at `jd_ut`,
/// lagna from `lagna_deg`, Hora Lagna via [`hora_lagna_deg`], then
/// [`longevity_report`].
pub fn longevity_report_from_ephemeris<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
) -> Result<LongevityReport, String> {
    let positions = chart_input_from_ephemeris(eph, jd_ut, lagna_deg)?;
    let hora = hora_lagna_deg(eph, jd_ut, tz_hours, lat_deg, lon_deg)?;
    Ok(longevity_report(&positions, hora))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
    use std::path::Path;

    /// Delhi birth 01/01/1990 12:34 +5:30 (28.6139, 77.209), oracle
    /// positions recomputed read-only from the Python service
    /// (Lahiri/Mean profile): Sun Sg16.889783, Moon Aq6.782481,
    /// Mars Sc16.144113, Mercury Cp2.007354, Jupiter Ge11.452499,
    /// Venus Cp12.526930, Saturn **Sg21.919973** (longitude 261.919973;
    /// the brief's "Sg1.919973" drops the leading 2 — the oracle
    /// `rasi_chart` gives (8, 21.919973)), Rahu Cp24.725163,
    /// Ketu Cn24.725163, Lagna Pi25.888558623.
    /// Oracle outputs: life_span_range = 2 (Poornayu),
    /// baladrishta [true,false,false,false,false,false],
    /// alpayu 10 x false, madhyayu [true,false,false],
    /// hora_lagna (1, 24.818682) -> 54.818682 deg,
    /// benefics [1,3,4,5], malefics [0,2,6,7,8],
    /// house owners Sc=8 (Ketu), Aq=7 (Rahu), Pi=4, Cp=6.
    fn delhi_input() -> ChartInput {
        ChartInput::from_longitudes(
            [
                256.889783, 306.782481, 226.144113, 272.007354, 71.452499, 282.526930, 261.919973,
                294.725163, 114.725163,
            ],
            355.888558,
        )
    }

    const DELHI_HORA_LAGNA_DEG: f64 = 54.818682; // 1*30 + 24.818682

    fn assert_close(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() < tol,
            "expected {expected} +/- {tol}, got {actual}"
        );
    }

    #[test]
    fn delhi_oracle_classification_and_checks() {
        let pos = delhi_input();
        assert_eq!(
            life_span_classification(&pos, DELHI_HORA_LAGNA_DEG),
            (2, "Poornayu")
        );
        assert_eq!(
            baladrishta_checks(&pos),
            vec![true, false, false, false, false, false]
        );
        assert_eq!(alpayu_checks(&pos), vec![false; 10]);
        assert_eq!(madhyayu_checks(&pos), vec![true, false, false]);
        let report = longevity_report(&pos, DELHI_HORA_LAGNA_DEG);
        assert_eq!(report.classification(), (2, "Poornayu"));
        assert_eq!(report.baladrishta_checks.len(), 6);
        assert_eq!(report.alpayu_checks.len(), 10);
        assert_eq!(report.madhyayu_checks.len(), 3);
    }

    #[test]
    fn delhi_oracle_helpers() {
        let pos = delhi_input();
        // charts.benefics/malefics at Delhi (method 2): tithi 5 (Moon
        // benefic); Mercury benefic via the equal-counts tie-break —
        // Venus (benefic, Cp12.527) is closer to Mercury (Cp2.007) than
        // Rahu (malefic, Cp24.725) in Mercury's sign (charts.py:2228-2248).
        assert_eq!(
            benefics_and_malefics(&pos),
            (vec![1, 3, 4, 5], vec![0, 2, 6, 7, 8])
        );
        // Dynamic house owners (house.house_owner_from_planet_positions):
        // Scorpio -> Ketu (basic rule: Mars in Sc, lord-house of Ketu),
        // Aquarius -> Rahu (Rule 1: two co-occupants in Cp vs one in Sg).
        assert_eq!(house_owner(&pos, 7), KETU);
        assert_eq!(house_owner(&pos, 10), RAHU);
        assert_eq!(house_owner(&pos, 11), JUPITER);
        assert_eq!(house_owner(&pos, 9), SATURN);
    }

    /// Build an input from (sign, deg-in-sign) planets + full lagna lon.
    fn input_from_sign_degs(planets: [(usize, f64); 9], lagna_longitude: f64) -> ChartInput {
        let mut lons = [0.0; 9];
        for (i, (s, d)) in planets.iter().enumerate() {
            lons[i] = *s as f64 * 30.0 + d;
        }
        ChartInput::from_longitudes(lons, lagna_longitude)
    }

    #[test]
    fn parity_samples_mumbai_sydney_london() {
        // Remaining samples from parity/longevity_vectors.json
        // (gen_longevity_vectors.py, Lahiri/Mean), hardcoded so the test
        // is self-contained. Positions are full longitudes Sun..Ketu.
        struct Sample {
            label: &'static str,
            longitudes: [f64; 9],
            lagna_deg: f64,
            hora_lagna_deg: f64, // sign*30 + deg from hora_lagna_raw
            code: i64,
            baladrishta: [bool; 6],
            alpayu: [bool; 10],
            madhyayu: [bool; 3],
        }
        let samples = [
            Sample {
                label: "Mumbai-2000",
                longitudes: [
                    316.627291, 254.876156, 349.578535, 318.373663, 8.778791, 290.4453, 18.536862,
                    98.04658, 278.04658,
                ],
                lagna_deg: 210.706787,
                hora_lagna_deg: 3.0 * 30.0 + 15.104723,
                code: 1,
                baladrishta: [true, false, false, false, false, false],
                alpayu: [false; 10],
                madhyayu: [false, false, false],
            },
            Sample {
                label: "Sydney-2025",
                longitudes: [
                    255.66276, 32.387909, 257.958305, 243.410451, 87.220843, 254.145192,
                    331.909565, 317.984787, 137.984787,
                ],
                lagna_deg: 57.292245,
                hora_lagna_deg: 9.0 * 30.0 + 12.49192,
                code: 1,
                baladrishta: [true, false, false, false, false, false],
                alpayu: [false; 10],
                madhyayu: [true, false, false],
            },
            Sample {
                label: "London-1985",
                longitudes: [
                    336.928751, 334.192714, 10.738599, 354.188401, 285.382696, 357.498137,
                    214.319791, 27.304584, 207.304584,
                ],
                lagna_deg: 332.934435,
                hora_lagna_deg: 11.0 * 30.0 + 3.604397,
                code: 1,
                baladrishta: [true, false, false, true, false, false],
                alpayu: [
                    false, false, false, false, true, true, false, false, false, false,
                ],
                madhyayu: [true, false, false],
            },
        ];
        for s in &samples {
            let pos = ChartInput::from_longitudes(s.longitudes, s.lagna_deg);
            let report = longevity_report(&pos, s.hora_lagna_deg);
            assert_eq!(
                report.life_span_classification_code, s.code,
                "{} classification",
                s.label
            );
            assert_eq!(
                report.baladrishta_checks,
                s.baladrishta.to_vec(),
                "{} baladrishta",
                s.label
            );
            assert_eq!(
                report.alpayu_checks,
                s.alpayu.to_vec(),
                "{} alpayu",
                s.label
            );
            assert_eq!(
                report.madhyayu_checks,
                s.madhyayu.to_vec(),
                "{} madhyayu",
                s.label
            );
        }
    }

    #[test]
    fn madhyayu_dead_check_is_not_appended() {
        // Synthetic chart (Aries lagna) where the dead test at
        // longevity.py:151 is true — Mercury/Venus in Taurus (2nd),
        // Jupiter in Gemini (3rd) — but the appended middle-four test
        // (:153) is false because the Sun is in the 1st, not 5-8. The
        // returned third bool must be the appended one (false), and the
        // list length stays 3. (For Delhi both happen to be false:
        // Jupiter is 4th from Pisces lagna, outside [2,3,11].)
        let pos = input_from_sign_degs(
            [
                (0, 10.0), // Sun Aries (1st) -> appended test fails
                (0, 0.0),  // Moon Aries
                (0, 0.0),  // Mars Aries
                (1, 5.0),  // Mercury Taurus (2nd)
                (2, 5.0),  // Jupiter Gemini (3rd)
                (1, 5.0),  // Venus Taurus (2nd)
                (0, 0.0),  // Saturn Aries
                (0, 0.0),  // Rahu Aries
                (0, 0.0),  // Ketu Aries
            ],
            5.0,
        );
        assert!(rel_in(&pos, MERCURY, &[2, 3, 11]));
        assert!(rel_in(&pos, VENUS, &[2, 3, 11]));
        assert!(rel_in(&pos, JUPITER, &[2, 3, 11]));
        let checks = madhyayu_checks(&pos);
        assert_eq!(checks.len(), 3);
        assert!(!checks[2]);
        // Delhi regression for the same slot: Sun Sg is 10th from Pi,
        // outside 5..8, so appended third bool is false there too.
        assert!(!madhyayu_checks(&delhi_input())[2]);
    }

    #[test]
    fn alpayu_check3_intended_conjunction_when_moon_equals_mars_sign() {
        // Python raises TypeError here (missing `and`, longevity.py:89-91:
        // `(Sun==Moon)(rel(Mars)==7)` is a bool call once Moon==Mars).
        // The Rust API returns the intended conjunction instead (see
        // module docs): Moon/Mars/Sun in Libra (6) = 7th from Aries,
        // Saturn in lagna Aries -> check 3 true.
        let pos = input_from_sign_degs(
            [
                (6, 10.0), // Sun Libra
                (6, 10.0), // Moon Libra
                (6, 10.0), // Mars Libra
                (0, 0.0),  // Mercury Aries
                (0, 0.0),  // Jupiter Aries
                (0, 0.0),  // Venus Aries
                (0, 0.0),  // Saturn Aries (lagna)
                (0, 0.0),  // Rahu Aries
                (0, 0.0),  // Ketu Aries
            ],
            5.0, // Aries lagna
        );
        assert!(alpayu_checks(&pos)[2]);
    }

    #[test]
    fn oracle_error_mode_triggers_when_moon_sign_equals_mars_sign() {
        // longevity.py:89 first conjunct is `p_to_h[1] == p_to_h[2]`
        // (Moon sign == Mars sign). When true Python evaluates the
        // juxtaposed bool call and raises TypeError, which the service
        // surfaces as `alpayu_checks_error` (service.py:1009-1010).
        // Moon/Mars degrees differ here (3 vs 27) to pin the trigger
        // as degree-agnostic sign equality. The 4 parity vectors do
        // not trigger (their Moon/Mars signs differ), hence this stub.
        let pos = input_from_sign_degs(
            [
                (6, 10.0), // Sun Libra
                (6, 3.0),  // Moon Libra
                (6, 27.0), // Mars Libra (same sign, different degree)
                (0, 0.0),  // Mercury Aries
                (0, 0.0),  // Jupiter Aries
                (0, 0.0),  // Venus Aries
                (0, 0.0),  // Saturn Aries (lagna)
                (0, 0.0),  // Rahu Aries
                (0, 0.0),  // Ketu Aries
            ],
            5.0, // Aries lagna
        );
        let err = longevity_report_mode(&pos, DELHI_HORA_LAGNA_DEG, AlpayuMode::OracleError)
            .expect_err("OracleError mode must Err when Moon-sign == Mars-sign");
        assert!(
            err.contains("alpayu_checks_error"),
            "error must mirror service key, got: {err}"
        );
        assert!(
            err.contains("TypeError"),
            "error must mirror Python TypeError, got: {err}"
        );
        // Intended mode remains the (total) current behaviour.
        let intended =
            longevity_report_mode(&pos, DELHI_HORA_LAGNA_DEG, AlpayuMode::Intended).unwrap();
        assert_eq!(intended, longevity_report(&pos, DELHI_HORA_LAGNA_DEG));
        assert!(intended.alpayu_checks[2]);
    }

    #[test]
    fn oracle_error_mode_matches_intended_when_moon_sign_differs_from_mars() {
        // Delhi parity chart: Moon Aquarius (10), Mars Scorpio (7) —
        // first conjunct false, Python short-circuits with no error.
        let pos = delhi_input();
        let intended =
            longevity_report_mode(&pos, DELHI_HORA_LAGNA_DEG, AlpayuMode::Intended).unwrap();
        let oracle =
            longevity_report_mode(&pos, DELHI_HORA_LAGNA_DEG, AlpayuMode::OracleError).unwrap();
        assert_eq!(oracle, intended);
        assert_eq!(intended, longevity_report(&pos, DELHI_HORA_LAGNA_DEG));
    }

    #[test]
    fn life_span_name_checked_valid_and_invalid_codes() {
        assert_eq!(life_span_name_checked(0), Some("Alpayu"));
        assert_eq!(life_span_name_checked(1), Some("Madhyayu"));
        assert_eq!(life_span_name_checked(2), Some("Poornayu"));
        assert_eq!(life_span_name_checked(99), None);
        // Legacy `life_span_name` is unchanged: invalid codes still
        // fall through to "Poornayu".
        assert_eq!(life_span_name(0), "Alpayu");
        assert_eq!(life_span_name(1), "Madhyayu");
        assert_eq!(life_span_name(2), "Poornayu");
        assert_eq!(life_span_name(99), "Poornayu");
        assert_eq!(life_span_name(-1), "Poornayu");
    }

    #[test]
    fn baladrishta_check4_planet_id_vs_sign_bug() {
        // Bug-for-bug (longevity.py:56): with Moon in Aries lagna
        // (strength 2 < friend), kendra signs of Aries are [0,3,6,9] and
        // natural-malefic *ids* [0,2,6,7,8] intersect it at 0 and 6, so
        // check 4 is true even though every natural malefic sits in
        // Taurus (sign 1), outside Moon's kendras. The intended
        // `p_to_h[m] in quadrants` reading would give false.
        let pos = input_from_sign_degs(
            [
                (1, 5.0),  // Sun Taurus
                (0, 10.0), // Moon Aries (lagna, weak)
                (1, 5.0),  // Mars Taurus
                (0, 0.0),  // Mercury Aries
                (0, 0.0),  // Jupiter Aries
                (0, 0.0),  // Venus Aries
                (1, 5.0),  // Saturn Taurus
                (1, 5.0),  // Rahu Taurus
                (1, 5.0),  // Ketu Taurus
            ],
            5.0,
        );
        assert!(baladrishta_checks(&pos)[3]);
    }

    #[test]
    fn life_span_all_different_branch() {
        // Groups engineered as [0, 2, 1] (all different):
        //  g0: lagna lord Mars in Gemini (dual), 8th lord Ketu in Aries
        //      (movable; Ketu wins Scorpio co-lordship by Rule 1) -> 0.
        //  g1: Aries lagna (movable) vs Moon sign.
        //  g2: Aries vs Hora Lagna Taurus (fixed) -> 1.
        // Hora Lagna Taurus 15 -> 45.0 deg.
        let fillers = [(1usize, 0.0f64); 9];
        let mut planets = fillers;
        planets[MARS] = (2, 10.0); // Gemini
        planets[KETU] = (0, 5.0); // Aries
                                  // Moon == lagna -> group[1] (movable/movable = 2) wins (:197).
        let mut a = planets;
        a[MOON] = (0, 20.0);
        let pos_a = input_from_sign_degs(a, 5.0);
        assert_eq!(house_owner(&pos_a, 7), KETU);
        assert_eq!(life_span_classification(&pos_a, 45.0), (2, "Poornayu"));
        // Moon in Cancer (neither lagna nor opposite): group[1] is still
        // movable/movable = 2, but the ret = group[2] = 1 branch (:196)
        // applies. Venus in Aries keeps Ketu the Scorpio co-lord (Rule 1).
        let mut b = planets;
        b[MOON] = (3, 10.0);
        b[VENUS] = (0, 1.0);
        let pos_b = input_from_sign_degs(b, 5.0);
        assert_eq!(house_owner(&pos_b, 7), KETU);
        assert_eq!(life_span_classification(&pos_b, 45.0), (1, "Madhyayu"));
    }

    #[test]
    fn hora_lagna_elapsed_formula() {
        // Delhi: Sun 256.889783 at birth; sunrise-to-birth elapsed that
        // day ~315.85 min (panchanga vector sunrise JD local
        // 2447892.804271 vs jd_local 2447893.023611).
        // 256.889783 + 315.85*0.5 = 414.815 -> 54.815 (oracle 54.818682).
        assert_close(
            hora_lagna_deg_from_elapsed(256.889783, 315.85),
            54.818682,
            0.01,
        );
        // Negative elapsed (pre-sunrise birth) wraps mod 360.
        assert_close(hora_lagna_deg_from_elapsed(10.0, -60.0), 340.0, 1e-9);
    }

    #[test]
    fn hora_lagna_and_report_from_ephemeris_delhi() {
        const JD_UT: f64 = 2447892.794444; // Delhi 1990-01-01 12:34 IST
        const EPHE_DIR: &str = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";
        let (eph, tol) = if Path::new(EPHE_DIR).exists() {
            (
                SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, EPHE_DIR),
                0.1,
            )
        } else {
            // Silent Moshier fallback: sign-level agreement is the claim.
            (SwissEphemeris::new(AyanamsaMode::Lahiri), 1.0)
        };
        let hora = hora_lagna_deg(&eph, JD_UT, 5.5, 28.6139, 77.209).unwrap();
        assert_eq!(
            sign_of_longitude(hora).0,
            1,
            "Hora Lagna sign should be Taurus (1), got {hora}"
        );
        assert_close(hora, DELHI_HORA_LAGNA_DEG, tol);
        let report =
            longevity_report_from_ephemeris(&eph, JD_UT, 5.5, 28.6139, 77.209, 355.888558).unwrap();
        assert_eq!(report.classification(), (2, "Poornayu"));
        assert_eq!(
            report.baladrishta_checks,
            vec![true, false, false, false, false, false]
        );
        assert_eq!(report.alpayu_checks, vec![false; 10]);
        assert_eq!(report.madhyayu_checks, vec![true, false, false]);
    }

    #[test]
    fn sparse_input_is_total() {
        // All-None input: check lists keep oracle lengths, all false;
        // classification falls back to the Hora-Lagna pair alone
        // (Aries movable vs Taurus fixed -> 1).
        let pos = ChartInput::default();
        assert_eq!(baladrishta_checks(&pos), vec![false; 6]);
        assert_eq!(alpayu_checks(&pos), vec![false; 10]);
        assert_eq!(madhyayu_checks(&pos), vec![false; 3]);
        assert_eq!(life_span_classification(&pos, 45.0), (1, "Madhyayu"));
    }
}
