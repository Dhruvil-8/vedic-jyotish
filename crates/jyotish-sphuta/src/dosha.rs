// SPDX-License-Identifier: AGPL-3.0-or-later
//! Dosha port (`jhora/horoscope/chart/dosha.py`), mirroring the shapes
//! returned by `app/service.py:doshas_block` (which calls the Python
//! functions below with default arguments on `charts.rasi_chart`
//! positions).
//!
//! Input conversion: Python `planet_positions` is
//! `[['L',(rasi,deg)], [0,...], ..., [8,...]]`; here it is
//! `&[ChartPosition]` with lagna as planet 9 (see [`crate::ChartPosition`]).
//! Python derives house (sign) maps with
//! `utils.get_planet_to_house_dict_from_chart` /
//! `get_house_planet_list_from_planet_positions`; those are rebuilt
//! numerically in `chart.rs` (see module docs there for the service
//! string-token quirk, which does not arise with numeric input).
//!
//! Return-shape mapping (Python -> Rust):
//! * `kala_sarpa(house_list) -> bool`            -> [`DoshaReport::kala_sarpa`]
//! * `manglik(positions) -> [bool, bool, [int]]` -> [`ManglikResult`]
//!   (`present`, `has_exceptions`, 1-based `exception_indices`;
//!   defaults reference='L', include_lagna_house=False,
//!   include_2nd_house=True, apply_exceptions=True — the service call)
//! * `pitru_dosha(positions) -> [bool, [int]]`   -> [`PitruResult`]
//!   (`present`, 1-based `condition_indices` 1..=5)
//! * `guru_chandala_dosha(positions) -> (bool, bool)`
//!   -> [`GuruChandalaResult`] (`present`, `jupiter_stronger`, plus the
//!   extra detail `conjunct_planet`: first Rahu (7) checked, else Ketu
//!   (8), mirroring the if/elif order; `None` when absent)
//! * `kalathra(positions) -> bool` (default reference 'L')
//!   -> [`DoshaReport::kalathra`]
//! * `ghata(positions) -> bool`, `shrapit(positions) -> bool` -> fields
//! * `ganda_moola(moon_star_1based) -> bool`
//!   -> [`DoshaReport::ganda_moola`]; the star is derived here from the
//!   Moon `ChartPosition` (`nakshatra_pada(moon_long) + 1`), equivalent
//!   to the service's `sidereal_longitude(jd_ut, Moon)` reduction when the
//!   Moon position is for the same instant. `moon_nakshatra_*` fields
//!   mirror the service's top-level `moon_nakshatra`/`moon_pada`.
//!
//! Faithfully ported Python quirks (parity, not "fixes"):
//! * `kalathra`: the reference sign is offset by +6 before adding the
//!   `kalathra_dosha_houses` offsets `[0,1,3,6,7,11]`
//!   (`HOUSE_1,H2,H4,H7,H8,H12` are 0-based in `const.py`), so the
//!   effective houses from lagna are 7,8,10,1,2,6 — despite the docstring
//!   listing 1,2,4,7,8,12. Ported literally.
//! * Manglik exceptions c11 and c14 are hardcoded `False` in Python;
//!   c16's docstring says "Jupiter or Moon" but the code tests Jupiter
//!   or *Venus*; c7's docstring scopes to Jupiter/Saturn but the code
//!   tests *any* association of Mars. All ported as coded.
//! * `house.stronger_planet_from_planet_positions` Rule 2 counts the
//!   dispositor *planet id* against sign indices; Rule 3's second branch
//!   compares a strength to itself (never true). Ported literally in
//!   `stronger_planet_new` below.
//! * `house.graha_drishti_of_the_planet` overwrites its `pp` loop
//!   variable, so only the *last* raasi-drishti sign contributes extra
//!   planets. Ported literally in `graha_drishti_of_planet`.
//! * `charts.planets_in_combustion` compares absolute longitudes against
//!   `sun ± range` with no modulo-360 wrap, and indexes the range table
//!   with `p - 2`: for the Moon (`p=1`) Python's negative indexing wraps
//!   to the last entry (Saturn's range), shifting every other planet's
//!   range by one slot. Ported literally (Delhi Mercury is "combust"
//!   only under this shifted table: 17°, not its nominal 14°).
//!
//! Missing bodies: Python would raise `KeyError`; here a dosha whose
//! required body is absent reports `false` (and empty detail lists).
//! Callers should pass all of planets 0..=8 plus lagna (9).

use jyotish_core::{nakshatra_pada, NAKSHATRA_NAMES};

use crate::chart::{Chart, LAGNA_ID};

// Planet IDs (const.py).
const SUN: u8 = 0;
const MOON: u8 = 1;
const MARS: u8 = 2;
const MERCURY: u8 = 3;
const JUPITER: u8 = 4;
const VENUS: u8 = 5;
const SATURN: u8 = 6;
const RAHU: u8 = 7;
const KETU: u8 = 8;

const SUN_TO_SATURN: [u8; 7] = [0, 1, 2, 3, 4, 5, 6];
const NATURAL_MALEFICS: [u8; 5] = [0, 2, 6, 7, 8]; // const.natural_malefics

/// `const.dosha_manglik_houses` (1-based house numbers from the reference).
pub const DOSHA_MANGLIK_HOUSES: [usize; 4] = [4, 7, 8, 12];
/// `const.kalathra_dosha_houses = [HOUSE_1,HOUSE_2,HOUSE_4,HOUSE_7,HOUSE_8,HOUSE_12]`
/// with the 0-based `HOUSE_*` constants.
pub const KALATHRA_DOSHA_HOUSES: [usize; 6] = [0, 1, 3, 6, 7, 11];
/// `const.ganda_moola_stars`: 1-based nakshatra indices
/// (Ashwini, Ashlesha, Magha, Jyeshta, Moola, Revati).
pub const GANDA_MOOLA_STARS_1BASED: [usize; 6] = [1, 9, 10, 18, 19, 27];

const MOVABLE_SIGNS: [usize; 4] = [0, 3, 6, 9];
const FIXED_SIGNS: [usize; 4] = [1, 4, 7, 10];
const DUAL_SIGNS: [usize; 4] = [2, 5, 8, 11];

/// Sign lords by sign 0..=11 (`const._house_owners_list` /
/// `const.house_owners`, derived in Python from `_OWNER_RULER` entries of
/// `house_strengths_of_planets`).
const HOUSE_OWNERS: [u8; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// `const.house_strengths_of_planets` (rows Sun..Ketu, values 5=owner,
/// 4=exalted, 3=friend, 2=neutral, 1=enemy, 0=debilitated).
const HOUSE_STRENGTHS: [[i32; 12]; 9] = [
    [4, 1, 2, 2, 5, 2, 0, 3, 3, 1, 1, 3],
    [2, 4, 3, 5, 3, 3, 2, 0, 2, 2, 2, 2],
    [5, 2, 1, 0, 3, 1, 2, 5, 3, 4, 2, 3],
    [2, 3, 5, 1, 3, 5, 3, 2, 2, 2, 2, 0],
    [3, 1, 1, 4, 3, 1, 1, 3, 5, 0, 2, 5],
    [2, 5, 3, 1, 1, 0, 5, 2, 3, 3, 3, 4],
    [0, 3, 3, 1, 1, 3, 4, 1, 2, 5, 5, 2],
    [1, 4, 4, 1, 1, 3, 3, 0, 0, 3, 1, 3],
    [1, 0, 0, 1, 1, 3, 3, 4, 4, 3, 1, 3],
];

/// `const.graha_drishti`: 1-based house offsets aspected by each planet.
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

/// `const.planets_retrograde_limits_from_sun` (elongation ranges, deg).
fn retrograde_limits_from_sun(planet: u8) -> (f64, f64) {
    match planet {
        MARS => (164.0, 196.0),
        MERCURY => (144.0, 216.0),
        JUPITER => (130.0, 230.0),
        VENUS => (163.0, 197.0),
        SATURN => (115.0, 245.0),
        _ => (0.0, 0.0),
    }
}

/// `const.combustion_range_of_planets_from_sun` for Moon..Saturn.
const COMBUSTION_RANGE: [f64; 6] = [12.0, 17.0, 14.0, 10.0, 11.0, 15.0];
/// `const.combustion_range_of_planets_from_sun_while_in_retrogade`.
const COMBUSTION_RANGE_RETRO: [f64; 6] = [12.0, 8.0, 12.0, 11.0, 8.0, 16.0];

const _FRIEND: i32 = 3;
const _EXALTED_UCCHAM: i32 = 4;
const _RASI_SANDHI_DURATION: f64 = 1.0; // const.rasi_sandhi_duration

/// Manglik outcome: Python `[present, has_exceptions, exception_indices]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ManglikResult {
    pub present: bool,
    pub has_exceptions: bool,
    /// 1-based exception numbers (1..=17) that apply; empty unless
    /// `present` (and exceptions were applied) — as in Python.
    pub exception_indices: Vec<u8>,
}

/// Pitru outcome: Python `[present, condition_indices]`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PitruResult {
    pub present: bool,
    /// 1-based numbers (1..=5) of the `pd1..pd5` conditions that fired.
    pub condition_indices: Vec<u8>,
}

/// Guru chandala outcome: Python `(present, jupiter_is_strong)` plus the
/// detail of which node conjoins Jupiter (Rahu checked before Ketu).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GuruChandalaResult {
    pub present: bool,
    /// Stronger of Jupiter vs the conjunct node is Jupiter.
    /// `false` when `present` is false (Python's `(False, False)`).
    pub jupiter_stronger: bool,
    /// `Some(7)` (Rahu) if Jupiter is with Rahu, else `Some(8)` (Ketu)
    /// if with Ketu, else `None`.
    pub conjunct_planet: Option<u8>,
}

/// All doshas for one chart, mirroring `service.doshas_block` keys
/// (`kala_sarpa`, `manglik`, `pitru_dosha`, `guru_chandala`, `kalathra`,
/// `ghata`, `shrapit`, `ganda_moola`) plus the service's top-level
/// moon nakshatra detail.
#[derive(Debug, Clone, PartialEq)]
pub struct DoshaReport {
    pub kala_sarpa: bool,
    pub manglik: ManglikResult,
    pub pitru_dosha: PitruResult,
    pub guru_chandala: GuruChandalaResult,
    pub kalathra: bool,
    pub ghata: bool,
    pub shrapit: bool,
    pub ganda_moola: bool,
    /// Moon nakshatra, 1-based (1=Ashwini), from the Moon position.
    pub moon_nakshatra_index_1based: Option<usize>,
    pub moon_nakshatra_name: Option<&'static str>,
    pub moon_nakshatra_pada: Option<u8>,
}

/// Relative house number (1..=12) of `sign` counted from `from_sign`:
/// `house.get_relative_house_of_planet(from, planet)`.
fn relative_house(from_sign: usize, sign: usize) -> usize {
    (sign % 12 + 12 - from_sign % 12) % 12 + 1
}

/// Kala Sarpa: all of Sun..Saturn lie within the 7 signs starting at
/// Rahu's sign, or within the 7 starting at Ketu's sign (`dosha.kala_sarpa`).
pub fn kala_sarpa(positions: &[crate::ChartPosition]) -> bool {
    let chart = Chart::from_positions(positions);
    kala_sarpa_chart(&chart)
}

fn kala_sarpa_chart(chart: &Chart) -> bool {
    let within_semicircle = |from_sign: Option<usize>| -> bool {
        let Some(from_sign) = from_sign else {
            return false;
        };
        SUN_TO_SATURN.iter().all(|&ph| {
            chart
                .sign_of(ph)
                .is_some_and(|s| (0..=6usize).any(|off| s == (from_sign + off) % 12))
        })
    };
    within_semicircle(chart.sign_of(RAHU)) || within_semicircle(chart.sign_of(KETU))
}

/// Manglik with the service defaults: reference lagna (`'L'`),
/// 2nd house included, lagna house excluded, BV Raman exceptions applied.
pub fn manglik(positions: &[crate::ChartPosition]) -> ManglikResult {
    manglik_with_options(positions, LAGNA_ID, false, true, true)
}

/// Manglik with explicit options, mirroring
/// `dosha.manglik(planet_positions, manglik_reference_planet='L',
/// include_lagna_house=False, include_2nd_house=True, apply_exceptions=True)`.
/// `reference_planet` is a planet ID 0..=8 or 9 for lagna.
pub fn manglik_with_options(
    positions: &[crate::ChartPosition],
    reference_planet: u8,
    include_lagna_house: bool,
    include_2nd_house: bool,
    apply_exceptions: bool,
) -> ManglikResult {
    let chart = Chart::from_positions(positions);
    manglik_chart(
        &chart,
        reference_planet,
        include_lagna_house,
        include_2nd_house,
        apply_exceptions,
    )
}

fn manglik_chart(
    chart: &Chart,
    reference_planet: u8,
    include_lagna_house: bool,
    include_2nd_house: bool,
    apply_exceptions: bool,
) -> ManglikResult {
    let mut houses: Vec<usize> = Vec::new();
    if include_lagna_house {
        houses.push(1);
    }
    if include_2nd_house {
        houses.push(2);
    }
    houses.extend(DOSHA_MANGLIK_HOUSES.iter().copied());
    let present = match (chart.sign_of(reference_planet), chart.sign_of(MARS)) {
        (Some(from), Some(mars_sign)) => houses.contains(&relative_house(from, mars_sign)),
        _ => false,
    };
    if present && apply_exceptions {
        let (has, indices) = manglik_exceptions_chart(chart);
        ManglikResult {
            present,
            has_exceptions: has,
            exception_indices: indices,
        }
    } else {
        ManglikResult {
            present,
            has_exceptions: false,
            exception_indices: Vec::new(),
        }
    }
}

/// Raw BV Raman exception check (`dosha._manglik_exceptions`), regardless
/// of whether Manglik itself is present. Returns
/// `(any_exception, 1-based exception indices)`.
pub fn manglik_exceptions(positions: &[crate::ChartPosition]) -> (bool, Vec<u8>) {
    let chart = Chart::from_positions(positions);
    manglik_exceptions_chart(&chart)
}

fn manglik_exceptions_chart(chart: &Chart) -> (bool, Vec<u8>) {
    let (Some(mars_house), Some(lagna_house)) = (chart.sign_of(MARS), chart.lagna_sign()) else {
        return (false, Vec::new());
    };
    let mars_from_lagna = relative_house(lagna_house, mars_house);
    let mars_deg = chart.degree_of(MARS).unwrap_or(0.0);
    let retro = planets_in_retrograde_chart(chart);
    let combust = planets_in_combustion_chart(chart);
    let sign_of = |p: u8| chart.sign_of(p);

    // c1..c17 in Python order (see dosha.py._manglik_exceptions).
    let checks: [bool; 17] = [
        matches!(mars_house, 4 | 10),                         // c1 Leo/Aquarius
        mars_from_lagna == 2 && matches!(mars_house, 2 | 5),  // c2 2nd in Ge/Vi
        mars_from_lagna == 4 && matches!(mars_house, 0 | 7),  // c3 4th in Ar/Sc
        mars_from_lagna == 7 && matches!(mars_house, 3 | 9),  // c4 7th in Cn/Cp
        mars_from_lagna == 8 && matches!(mars_house, 8 | 11), // c5 8th in Sg/Pi
        mars_from_lagna == 12 && matches!(mars_house, 1 | 6), // c6 12th in Ta/Li
        !associations_of_planet(chart, MARS).is_empty(),      // c7 any association
        retro.contains(&MARS),                                // c8 retrograde
        combust.contains(&MARS)
            // c9 weak/combust/sandhi. `!contains` is exactly
            // `deg < lo || deg > hi` on the boundaries too (deg == lo/hi
            // is inside, no sandhi), and the `!is_nan` guard keeps the
            // NaN case identical to the comparison form (both false) —
            // `!contains` alone would flip NaN to true. `mars_deg` is in
            // fact always finite here (Chart stores only finite
            // degrees in 0..30; missing Mars defaults to 0.0).
            || (!(_RASI_SANDHI_DURATION..=(30.0 - _RASI_SANDHI_DURATION)).contains(&mars_deg)
                && !mars_deg.is_nan()),
        house_owner_from_chart(chart, lagna_house) == MARS, // c10 Mars lagna lord
        false,                                              // c11 (hardcoded False)
        HOUSE_STRENGTHS[MARS as usize][mars_house] >= _FRIEND, // c12 friend+ sign
        MOVABLE_SIGNS.contains(&mars_house),                // c13 movable sign
        false,                                              // c14 (hardcoded False)
        matches!(lagna_house, 3 | 4),                       // c15 lagna Cn/Le
        sign_of(JUPITER) == Some(mars_house) || sign_of(VENUS) == Some(mars_house), // c16 (code: Venus)
        sign_of(JUPITER) == Some(lagna_house) || sign_of(VENUS) == Some(lagna_house), // c17
    ];
    let indices: Vec<u8> = checks
        .iter()
        .enumerate()
        .filter(|(_, &hit)| hit)
        .map(|(i, _)| (i + 1) as u8)
        .collect();
    (!indices.is_empty(), indices)
}

/// Pitru dosha (`dosha.pitru_dosha`): five conditions pd1..pd5, returned
/// as 1-based indices of those that fired.
pub fn pitru_dosha(positions: &[crate::ChartPosition]) -> PitruResult {
    let chart = Chart::from_positions(positions);
    pitru_chart(&chart)
}

fn pitru_chart(chart: &Chart) -> PitruResult {
    let Some(lagna) = chart.lagna_sign() else {
        return PitruResult::default();
    };
    let ninth = (lagna + 8) % 12;
    let pd1 = [SUN, MOON, RAHU]
        .iter()
        .any(|&p| chart.sign_of(p) == Some(ninth));
    let pd2 = chart.sign_of(RAHU) == Some((lagna + 3) % 12);
    let pd3 = [SUN, MOON, RAHU, KETU].iter().any(|&p1| {
        let assoc = associations_of_planet(chart, p1);
        assoc.contains(&MARS) || assoc.contains(&SATURN)
    });
    // HOUSE_2/5/9/12 are the 0-based offsets 1/4/8/11 in const.py.
    let pd4 = [1usize, 4, 8, 11].iter().any(|&h| {
        let target = (lagna + h) % 12;
        [MERCURY, VENUS, RAHU]
            .iter()
            .filter(|&&p| chart.sign_of(p) == Some(target))
            .count()
            > 1
    });
    let pd5 = [SUN, MOON].iter().any(|&p1| {
        [RAHU, KETU]
            .iter()
            .any(|&p2| chart.sign_of(p1).is_some() && chart.sign_of(p1) == chart.sign_of(p2))
    });
    let checks = [pd1, pd2, pd3, pd4, pd5];
    let indices: Vec<u8> = checks
        .iter()
        .enumerate()
        .filter(|(_, &hit)| hit)
        .map(|(i, _)| (i + 1) as u8)
        .collect();
    PitruResult {
        present: !indices.is_empty(),
        condition_indices: indices,
    }
}

/// Guru chandala (`dosha.guru_chandala_dosha`): Jupiter conjunct Rahu or
/// Ketu (same sign), Rahu checked first.
pub fn guru_chandala_dosha(positions: &[crate::ChartPosition]) -> GuruChandalaResult {
    let chart = Chart::from_positions(positions);
    guru_chandala_chart(&chart)
}

fn guru_chandala_chart(chart: &Chart) -> GuruChandalaResult {
    let Some(jup_sign) = chart.sign_of(JUPITER) else {
        return GuruChandalaResult::default();
    };
    for node in [RAHU, KETU] {
        if chart.sign_of(node) == Some(jup_sign) {
            return GuruChandalaResult {
                present: true,
                jupiter_stronger: stronger_planet_from_chart(chart, JUPITER, node) == JUPITER,
                conjunct_planet: Some(node),
            };
        }
    }
    GuruChandalaResult::default()
}

/// Kalathra with the default (lagna) reference.
pub fn kalathra(positions: &[crate::ChartPosition]) -> bool {
    kalathra_with_reference(positions, LAGNA_ID)
}

/// Kalathra (`dosha.kalathra`): every natural malefic (Sun, Mars, Saturn,
/// Rahu, Ketu) in one of `kalathra_dosha_houses` from the offset
/// reference sign. Reference quirk ported literally: only
/// `reference_planet == MOON_ID (1)` uses the Moon sign; every other
/// value (incl. the default `'L'`/9) uses the lagna sign, and the
/// reference sign is then offset by +6 before the house offsets apply.
pub fn kalathra_with_reference(positions: &[crate::ChartPosition], reference_planet: u8) -> bool {
    let chart = Chart::from_positions(positions);
    kalathra_chart(&chart, reference_planet)
}

fn kalathra_chart(chart: &Chart, reference_planet: u8) -> bool {
    let ref_sign = if reference_planet == MOON {
        chart.sign_of(MOON)
    } else {
        chart.lagna_sign()
    };
    let Some(ref_sign) = ref_sign else {
        return false;
    };
    let reference_house = (ref_sign + 6) % 12;
    NATURAL_MALEFICS.iter().all(|&p| {
        chart.sign_of(p).is_some_and(|s| {
            KALATHRA_DOSHA_HOUSES
                .iter()
                .any(|&h| s == (reference_house + h) % 12)
        })
    })
}

/// Ghata: Mars and Saturn in the same sign.
pub fn ghata(positions: &[crate::ChartPosition]) -> bool {
    let chart = Chart::from_positions(positions);
    chart.sign_of(MARS).is_some() && chart.sign_of(MARS) == chart.sign_of(SATURN)
}

/// Shrapit: Rahu and Saturn in the same sign.
pub fn shrapit(positions: &[crate::ChartPosition]) -> bool {
    let chart = Chart::from_positions(positions);
    chart.sign_of(RAHU).is_some() && chart.sign_of(RAHU) == chart.sign_of(SATURN)
}

/// Ganda moola for a 1-based Moon nakshatra index (`dosha.ganda_moola`).
pub fn ganda_moola(moon_nakshatra_index_1based: usize) -> bool {
    GANDA_MOOLA_STARS_1BASED.contains(&moon_nakshatra_index_1based)
}

/// Full dosha report with service defaults (see module docs).
pub fn doshas(positions: &[crate::ChartPosition]) -> DoshaReport {
    let chart = Chart::from_positions(positions);
    let (moon_idx, moon_name, moon_pada) = match chart.longitude_of(MOON) {
        Some(moon_lon) => {
            let (nak0, pada) = nakshatra_pada(moon_lon);
            (Some(nak0 + 1), Some(NAKSHATRA_NAMES[nak0]), Some(pada))
        }
        None => (None, None, None),
    };
    DoshaReport {
        kala_sarpa: kala_sarpa_chart(&chart),
        manglik: manglik_chart(&chart, LAGNA_ID, false, true, true),
        pitru_dosha: pitru_chart(&chart),
        guru_chandala: guru_chandala_chart(&chart),
        kalathra: kalathra_chart(&chart, LAGNA_ID),
        ghata: chart.sign_of(MARS).is_some() && chart.sign_of(MARS) == chart.sign_of(SATURN),
        shrapit: chart.sign_of(RAHU).is_some() && chart.sign_of(RAHU) == chart.sign_of(SATURN),
        ganda_moola: moon_idx.is_some_and(ganda_moola),
        moon_nakshatra_index_1based: moon_idx,
        moon_nakshatra_name: moon_name,
        moon_nakshatra_pada: moon_pada,
    }
}

// ---------------------------------------------------------------------------
// Retrograde / combustion (charts.planets_in_retrograde / _in_combustion,
// the planet_positions-based variants dosha.py actually calls — not the
// jd-based drik.planets_in_retrograde).
// ---------------------------------------------------------------------------

/// Planets (Mars..Saturn) deemed retrograde by elongation-from-Sun ranges.
pub fn planets_in_retrograde(positions: &[crate::ChartPosition]) -> Vec<u8> {
    planets_in_retrograde_chart(&Chart::from_positions(positions))
}

fn planets_in_retrograde_chart(chart: &Chart) -> Vec<u8> {
    let Some(sun_long) = chart.longitude_of(SUN) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for p in [MARS, MERCURY, JUPITER, VENUS, SATURN] {
        let Some(planet_long) = chart.longitude_of(p) else {
            continue;
        };
        let (lo, hi) = retrograde_limits_from_sun(p);
        let from1 = (sun_long + 360.0 + lo).rem_euclid(360.0);
        let mut from2 = (sun_long + 360.0 + hi).rem_euclid(360.0);
        if from2 < from1 {
            from2 += 360.0;
        }
        if planet_long > from1 && planet_long < from2 {
            out.push(p);
        }
    }
    out
}

/// Planets (Moon..Saturn) within the combustion range of the Sun
/// (no longitude wrap, as in Python).
pub fn planets_in_combustion(positions: &[crate::ChartPosition]) -> Vec<u8> {
    planets_in_combustion_chart(&Chart::from_positions(positions))
}

fn planets_in_combustion_chart(chart: &Chart) -> Vec<u8> {
    let Some(sun_long) = chart.longitude_of(SUN) else {
        return Vec::new();
    };
    let retro = planets_in_retrograde_chart(chart);
    let mut out = Vec::new();
    for p in [MOON, MARS, MERCURY, JUPITER, VENUS, SATURN] {
        let Some(p_long) = chart.longitude_of(p) else {
            continue;
        };
        // Python: `combustion_range[p-2]` — for Moon (p=1) this is
        // index -1, i.e. the last entry (Saturn's range); every other
        // planet uses the preceding planet's nominal range. Ported
        // literally via rem_euclid on the signed index.
        let range_idx = (p as i32 - 2).rem_euclid(6) as usize;
        let range = if retro.contains(&p) {
            COMBUSTION_RANGE_RETRO[range_idx]
        } else {
            COMBUSTION_RANGE[range_idx]
        };
        if p_long >= sun_long - range && p_long <= sun_long + range {
            out.push(p);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Associations and strength (house.associations_of_the_planet,
// house.stronger_planet_from_planet_positions) — needed by pitru (pd3),
// manglik exception c7/c10, and guru chandala's stronger-planet test.
// Ported on the numeric Chart; deterministic sorted output (Python
// returns list(set(...)), whose order is unspecified).
// ---------------------------------------------------------------------------

/// Rasi drishti of a sign (`house._get_raasi_drishti`): movable signs
/// aspect fixed signs except neighbours; fixed aspect movable except
/// neighbours; dual aspect the other dual signs.
fn raasi_drishti_of_sign(sign: usize) -> Vec<usize> {
    let s = sign % 12;
    if MOVABLE_SIGNS.contains(&s) {
        FIXED_SIGNS
            .iter()
            .copied()
            .filter(|&fs| fs as i32 != s as i32 + 1 && fs as i32 != s as i32 - 1)
            .collect()
    } else if FIXED_SIGNS.contains(&s) {
        MOVABLE_SIGNS
            .iter()
            .copied()
            .filter(|&ms| ms as i32 != s as i32 + 1 && ms as i32 != s as i32 - 1)
            .collect()
    } else {
        DUAL_SIGNS.iter().copied().filter(|&ds| ds != s).collect()
    }
}

/// Planets whose sign has rasi drishti on `target_sign`
/// (`house.aspected_planets_of_the_raasi`).
fn aspected_planets_of_sign(chart: &Chart, target_sign: usize) -> Vec<u8> {
    (0..=8u8)
        .filter(|&p| {
            chart
                .sign_of(p)
                .is_some_and(|s| raasi_drishti_of_sign(s).contains(&(target_sign % 12)))
        })
        .collect()
}

/// Planets aspected by `planet` via graha + rasi drishti
/// (`house.graha_drishti_of_the_planet`), including its loop-overwrite
/// quirk: the extra `pp` planets come only from the *last* rasi-drishti
/// sign `h`, at sign `(h + planet_sign - 1) % 12`.
fn graha_drishti_of_planet(chart: &Chart, planet: u8) -> Vec<u8> {
    let Some(planet_sign) = chart.sign_of(planet) else {
        return Vec::new();
    };
    let mut app: Vec<u8> = Vec::new();
    if (planet as usize) < GRAHA_DRISHTI.len() {
        for &offset in GRAHA_DRISHTI[planet as usize] {
            let aspected = (planet_sign + offset - 1) % 12;
            app.extend(chart.planets_in_sign(aspected));
        }
    }
    let hl = raasi_drishti_of_sign(planet_sign);
    for &s in &hl {
        app.extend(chart.planets_in_sign(s));
    }
    // Python loop overwrites `pp` each iteration; only the last survives
    // in addition to `app`.
    let pp: Vec<u8> = match hl.last() {
        Some(&h) => chart.planets_in_sign((h + planet_sign - 1) % 12),
        None => Vec::new(),
    };
    app.extend(pp);
    app.sort_unstable();
    app.dedup();
    app
}

/// Associated planets of `planet` (`house.associations_of_the_planet`):
/// (1) conjunction, (2) mutual graha/rasi drishti, (3) parivartana
/// (mutual house-lord exchange). Sorted ascending.
fn associations_of_planet(chart: &Chart, planet: u8) -> Vec<u8> {
    let Some(planet_sign) = chart.sign_of(planet) else {
        return Vec::new();
    };
    let mut associated: Vec<u8> = Vec::new();
    // (1) Conjoined.
    for p in chart.planets_in_sign(planet_sign) {
        if p != planet {
            associated.push(p);
        }
    }
    // (2) Mutual drishti.
    for gp in graha_drishti_of_planet(chart, planet) {
        if gp != planet && graha_drishti_of_planet(chart, gp).contains(&planet) {
            associated.push(gp);
        }
    }
    // (3) Parivartana.
    let owner_of_planet_sign = house_owner_from_chart(chart, planet_sign);
    for p in 0..=8u8 {
        if p == planet {
            continue;
        }
        if let Some(p_sign) = chart.sign_of(p) {
            if house_owner_from_chart(chart, p_sign) == planet && owner_of_planet_sign == p {
                associated.push(p);
            }
        }
    }
    associated.sort_unstable();
    associated.dedup();
    associated
}

/// Lord of `sign` (`house.house_owner_from_planet_positions` with the
/// default `const.scorpio/aquarius_owner_for_dhasa_calculations = None`):
/// Scorpio/Aquarius use the stronger of their co-lords.
fn house_owner_from_chart(chart: &Chart, sign: usize) -> u8 {
    match sign % 12 {
        7 => stronger_planet_from_chart(chart, MARS, KETU),
        10 => stronger_planet_from_chart(chart, SATURN, RAHU),
        s => HOUSE_OWNERS[s],
    }
}

/// Stronger of two planets (`house.stronger_planet_from_planet_positions`,
/// non-dhasa path): `_stronger_planet_new` rules, else Rule 5(b) — the
/// planet more advanced within its sign (degree-in-sign), ties to planet2.
fn stronger_planet_from_chart(chart: &Chart, planet1: u8, planet2: u8) -> u8 {
    if planet1 == planet2 {
        return planet1;
    }
    if let Some(stronger) = stronger_planet_new(chart, planet1, planet2) {
        return stronger;
    }
    match (chart.degree_of(planet1), chart.degree_of(planet2)) {
        (Some(d1), Some(d2)) if d1 <= d2 => planet2,
        (Some(_), Some(_)) => planet1,
        _ => planet1,
    }
}

/// `house._stronger_planet_new`: basic co-lord rule, then co-planet count,
/// conjoin/aspect count, exaltation, and modality rank. Returns `None`
/// when undecided (same modality), deferring to Rule 5(b) above.
// Deliberate Python parity (`house.py:546-547`): Rule 3's second branch
// compares planet2's strength to itself (`s2 > s2`), so it can never fire.
// Do not "fix" it to `s2 > s1` — that would break parity. The narrow
// `eq_op` allow is for that branch only (mirrors the documented
// deliberate tautology in `jyotish-longevity`, at narrower scope).
#[allow(clippy::eq_op)]
fn stronger_planet_new(chart: &Chart, planet1: u8, planet2: u8) -> Option<u8> {
    if planet1 == planet2 {
        return Some(planet1);
    }
    let house1 = chart.sign_of(planet1)?;
    let house2 = chart.sign_of(planet2)?;
    // const.houses_of_rahu_kethu = {7: 10, 8: 7} (Rahu->Aquarius, Ketu->Scorpio).
    let lord_house: Option<usize> = if planet1 == RAHU || planet1 == KETU {
        Some(if planet1 == RAHU { 10 } else { 7 })
    } else if planet2 == RAHU || planet2 == KETU {
        Some(if planet2 == RAHU { 10 } else { 7 })
    } else {
        None
    };
    let involves_node =
        (planet1 == RAHU || planet1 == KETU) || (planet2 == RAHU || planet2 == KETU);
    if involves_node {
        if let Some(lord) = lord_house {
            if house1 == lord && house2 != lord {
                return Some(planet2);
            }
            if house2 == lord && house1 != lord {
                return Some(planet1);
            }
        }
    }
    // Rule 1: more co-planets (lagna entry included, as in p_to_h) wins.
    // The -1 excludes the planet itself.
    let co_count = |house: usize| -> i64 {
        chart.sign.iter().filter(|&&s| s == Some(house)).count() as i64 - 1
    };
    let (c1, c2) = (co_count(house1), co_count(house2));
    if c1 > c2 {
        return Some(planet1);
    }
    if c2 > c1 {
        return Some(planet2);
    }
    // Rule 2: conjoin/aspect count with Mercury, Jupiter, dispositor.
    // Ported literally: the dispositor *planet id* is counted against
    // the *sign index* in the conjoin list, as coded in Python.
    let conjoin_aspect_count = |planet_house: usize| -> i64 {
        let dispositor = HOUSE_OWNERS[planet_house % 12];
        let mut count: i64 = 0;
        for candidate in [chart.sign_of(MERCURY), chart.sign_of(JUPITER)] {
            if candidate == Some(planet_house) {
                count += 1;
            }
        }
        if dispositor as usize == planet_house {
            count += 1;
        }
        let aspects = aspected_planets_of_sign(chart, planet_house);
        for p in [MERCURY, JUPITER, dispositor] {
            if aspects.contains(&p) {
                count += 1;
            }
        }
        count
    };
    let (a1, a2) = (conjoin_aspect_count(house1), conjoin_aspect_count(house2));
    if a1 > a2 {
        return Some(planet1);
    }
    if a2 > a1 {
        return Some(planet2);
    }
    // Rule 3: exalted wins. Second branch ported literally from Python
    // (`house.py:546-547`), where it compares planet2's strength to
    // itself (`s2 > s2`, never true) — see the `clippy::eq_op` allow on
    // this function.
    let s1 = HOUSE_STRENGTHS[planet1 as usize][house1];
    let s2 = HOUSE_STRENGTHS[planet2 as usize][house2];
    if s1 == _EXALTED_UCCHAM && s1 > s2 {
        return Some(planet1);
    }
    if s2 == _EXALTED_UCCHAM && s2 > s2 {
        return Some(planet2);
    }
    // Rule 4: modality rank Dual(3) > Fixed(2) > Movable(1) of the sign.
    let rank = |sign: usize| -> i32 {
        if DUAL_SIGNS.contains(&(sign % 12)) {
            3
        } else if FIXED_SIGNS.contains(&(sign % 12)) {
            2
        } else {
            1
        }
    };
    let (r1, r2) = (rank(house1), rank(house2));
    if r1 > r2 {
        return Some(planet1);
    }
    if r2 > r1 {
        return Some(planet2);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::ChartPosition;

    // Delhi chart longitudes (task): Sun256.89 Moon306.78 Mars226.14
    // Mercury272.01 Jupiter71.45 Venus282.53 Saturn261.92 Rahu294.73
    // Ketu114.73, Lagna355.89. Signs (identical at full oracle precision):
    // Sun Sg, Moon Aq, Mars Sc, Mercury Cp, Jupiter Ge, Venus Cp,
    // Saturn Sg, Rahu Cp, Ketu Cn, Lagna Pi.
    //
    // Oracle (Python 3.11, service Lahiri/Mean profile, read-only run):
    //   kala_sarpa=False
    //   manglik=[False, False, []]        (_manglik_exceptions raw=[True,[7,12]])
    //   pitru_dosha=[True, [3]]
    //   guru_chandala_dosha=(False, False)
    //   kalathra=False, ghata=False, shrapit=False, ganda_moola(24)=False
    //   associations: 0->[4,6] 1->[8] 2->[3,5,7,8] 3->[2,5,7,8]
    //                 4->[0,6] 5->[2,3,7,8] 6->[0,4] 7->[2,3,5,8] 8->[1,2,3,5,7]
    //   retrograde=[4] (Jupiter), combustion=[3,6] (Mercury, Saturn)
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
    fn doshas_match_oracle_delhi() {
        let pos = delhi();
        let r = doshas(&pos);
        assert!(!r.kala_sarpa, "oracle kala_sarpa=False");
        assert_eq!(
            r.manglik,
            ManglikResult {
                present: false,
                has_exceptions: false,
                exception_indices: vec![]
            },
            "oracle manglik=[False, False, []]"
        );
        assert_eq!(
            r.pitru_dosha,
            PitruResult {
                present: true,
                condition_indices: vec![3]
            },
            "oracle pitru_dosha=[True, [3]]"
        );
        assert_eq!(
            r.guru_chandala,
            GuruChandalaResult {
                present: false,
                jupiter_stronger: false,
                conjunct_planet: None
            },
            "oracle guru_chandala=(False, False)"
        );
        assert!(!r.kalathra, "oracle kalathra=False");
        assert!(!r.ghata, "oracle ghata=False");
        assert!(!r.shrapit, "oracle shrapit=False");
        assert!(!r.ganda_moola, "oracle ganda_moola(24)=False");
        assert_eq!(r.moon_nakshatra_index_1based, Some(24));
        assert_eq!(r.moon_nakshatra_name, Some("Shatabhisha"));
        assert_eq!(r.moon_nakshatra_pada, Some(1));
    }

    #[test]
    fn individual_dosha_fns_match_oracle_delhi() {
        let pos = delhi();
        assert!(!kala_sarpa(&pos));
        assert!(!manglik(&pos).present);
        assert_eq!(pitru_dosha(&pos).condition_indices, vec![3]);
        assert!(!guru_chandala_dosha(&pos).present);
        assert!(!kalathra(&pos));
        assert!(!ghata(&pos));
        assert!(!shrapit(&pos));
        assert!(!ganda_moola(24));
        assert!(ganda_moola(1) && ganda_moola(9) && ganda_moola(27));
        assert!(!ganda_moola(2));
    }

    #[test]
    fn manglik_exceptions_raw_match_oracle() {
        // Oracle _manglik_exceptions(positions) == [True, [7, 12]]
        // (c7 Mars has associations, c12 Mars in Scorpio is owner-strength).
        let pos = delhi();
        assert_eq!(manglik_exceptions(&pos), (true, vec![7, 12]));
    }

    #[test]
    fn associations_match_oracle_delhi() {
        let pos = delhi();
        let chart = Chart::from_positions(&pos);
        let expected: [(u8, &[u8]); 9] = [
            (0, &[4, 6]),
            (1, &[8]),
            (2, &[3, 5, 7, 8]),
            (3, &[2, 5, 7, 8]),
            (4, &[0, 6]),
            (5, &[2, 3, 7, 8]),
            (6, &[0, 4]),
            (7, &[2, 3, 5, 8]),
            (8, &[1, 2, 3, 5, 7]),
        ];
        for (planet, want) in expected {
            assert_eq!(
                associations_of_planet(&chart, planet),
                want,
                "associations of planet {planet}"
            );
        }
    }

    #[test]
    fn retrograde_and_combustion_match_oracle_delhi() {
        let pos = delhi();
        assert_eq!(planets_in_retrograde(&pos), vec![JUPITER]);
        assert_eq!(planets_in_combustion(&pos), vec![MERCURY, SATURN]);
    }

    #[test]
    fn kala_sarpa_and_guru_chandala_positive_controls() {
        // All Sun..Saturn in the same sign as Rahu -> kala sarpa;
        // Jupiter also there -> guru chandala present.
        let mut lons: Vec<(u8, f64)> = (0..=8u8).map(|p| (p, 10.0)).collect();
        lons.push((9, 100.0));
        let pos: Vec<_> = lons
            .iter()
            .map(|&(p, lon)| ChartPosition::from_longitude(p, lon))
            .collect();
        assert!(kala_sarpa(&pos));
        let gc = guru_chandala_dosha(&pos);
        assert!(gc.present);
        assert_eq!(gc.conjunct_planet, Some(RAHU));
    }

    #[test]
    fn stronger_planet_rule3_delhi_pairs_exact() {
        // Regression pin for the clippy `eq_op` site: these Delhi-stub
        // pairs reach Rule 3 in `stronger_planet_new` (pre-fix outputs,
        // unchanged by the #[allow] attribute) and fall through it —
        // Sun/Saturn (s 3 vs 2, modality tie -> Rule 5b Saturn),
        // Mars/Jupiter (5 vs 1 -> Rule 4 dual Jupiter),
        // Mercury/Venus (2 vs 3, tie -> Rule 5b Venus),
        // Mercury/Rahu (2 vs 3, tie -> Rule 5b Rahu),
        // Jupiter/Ketu (1 vs 1 -> Rule 4 dual Jupiter),
        // Venus/Rahu (3 vs 3, tie -> Rule 5b Rahu).
        let pos = delhi();
        let chart = Chart::from_positions(&pos);
        let cases: [(u8, u8, Option<u8>, u8); 6] = [
            (SUN, SATURN, None, SATURN),
            (MARS, JUPITER, Some(JUPITER), JUPITER),
            (MERCURY, VENUS, None, VENUS),
            (MERCURY, RAHU, None, RAHU),
            (JUPITER, KETU, Some(JUPITER), JUPITER),
            (VENUS, RAHU, None, RAHU),
        ];
        for (p1, p2, want_new, want_final) in cases {
            assert_eq!(
                stronger_planet_new(&chart, p1, p2),
                want_new,
                "stronger_planet_new({p1}, {p2})"
            );
            assert_eq!(
                stronger_planet_from_chart(&chart, p1, p2),
                want_final,
                "stronger_planet_from_chart({p1}, {p2})"
            );
        }
    }

    #[test]
    fn stronger_planet_rule3_second_branch_stays_literal_noop() {
        // Distinguishing case for Python `house.py:546-547`
        // (`s2 > s2`, suppressed via #[allow(clippy::eq_op)]): planet2
        // (Moon in Taurus, strength 4/exalted) outranks planet1 (Sun in
        // Gemini, strength 2), so a "fixed" `s2 > s1` branch would
        // return Moon here. The literal tautology never fires, so
        // Rule 4 (dual Gemini > fixed Taurus) returns Sun instead.
        // No Delhi pair has s2 == exalted at Rule 3, hence this stub.
        let pos = [
            ChartPosition::from_longitude(SUN, 85.0),  // Gemini 25°
            ChartPosition::from_longitude(MOON, 40.0), // Taurus 10°
        ];
        let chart = Chart::from_positions(&pos);
        assert_eq!(stronger_planet_new(&chart, SUN, MOON), Some(SUN));
        assert_eq!(stronger_planet_from_chart(&chart, SUN, MOON), SUN);
    }

    #[test]
    fn manglik_c9_sandhi_boundaries_exact() {
        // Pins the `manual_range_contains` rewrite of c9 at its
        // boundaries: sandhi iff Mars degree-in-sign is strictly
        // outside [1°, 29°] (exactly 1°/29° is NOT sandhi). With only
        // lagna+Mars present there is no combustion, so exception
        // index 9 fires iff the sandhi term fires. (NaN degrees never
        // reach `mars_deg` — Chart drops non-finite entries and the
        // missing-Mars default is 0.0 — and the `!is_nan` guard keeps
        // the rewritten expression false for NaN, as the original
        // comparison form was.)
        let c9_cases: [(f64, bool); 5] = [
            (0.5, true),
            (1.0, false),
            (15.0, false),
            (29.0, false),
            (29.5, true),
        ];
        for (mars_lon, want_c9) in c9_cases {
            // Lagna and Mars both in Aries; Mars degree == mars_lon.
            let pos = [
                ChartPosition::from_longitude(LAGNA_ID, 10.0),
                ChartPosition::from_longitude(MARS, mars_lon),
            ];
            let (_has, indices) = manglik_exceptions(&pos);
            assert_eq!(
                indices.contains(&9),
                want_c9,
                "Mars deg {mars_lon}: c9={want_c9}, indices={indices:?}"
            );
        }
    }
}
