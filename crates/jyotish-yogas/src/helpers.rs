// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shared helpers for the extended classical checkers, ported from
//! `jhora/horoscope/chart/house.py`, `jhora/utils.py`,
//! `jhora/horoscope/chart/charts.py` and `jhora/const.py`.
//!
//! Two owner variants exist in Python and both are ported:
//! `house_owner_from_planet_positions` (positions entry points;
//! Scorpio/Aquarius owners decided by `stronger_planet_from_planet_positions`
//! with a degree tie-break) and `house_owner` (chart entry points;
//! `stronger_planet` without longitudes). Rule 2 and Rule 3 are
//! classically corrected here (unique witnesses with actual occupied
//! signs; symmetric exaltation). Python's dead "basic rule" int/dict
//! comparison and the both-dual modality fall-through are otherwise
//! retained where they affect behaviour.
//!
//! Graha/raasi drishti helpers replicate `house.py` semantics,
//! including the `graha_drishti_of_the_planet` loop-overwrite quirk
//! (only the last raasi-drishti house's occupants survive) where
//! that function is used.

use jyotish_core::sign_of_longitude;

use crate::chart::Chart;
use crate::SIGN_LORDS;

pub(crate) const SUN: u8 = 0;
pub(crate) const MOON: u8 = 1;
pub(crate) const MARS: u8 = 2;
pub(crate) const MERCURY: u8 = 3;
pub(crate) const JUPITER: u8 = 4;
pub(crate) const VENUS: u8 = 5;
pub(crate) const SATURN: u8 = 6;
pub(crate) const RAHU: u8 = 7;
pub(crate) const KETU: u8 = 8;

pub(crate) const MOVABLE: [usize; 4] = [0, 3, 6, 9];
pub(crate) const FIXED: [usize; 4] = [1, 4, 7, 10];
pub(crate) const DUAL: [usize; 4] = [2, 5, 8, 11];
pub(crate) const ODD_SIGNS: [usize; 6] = [0, 2, 4, 6, 8, 10];
#[allow(dead_code)]
pub(crate) const EVEN_SIGNS: [usize; 6] = [1, 3, 5, 7, 9, 11];
pub(crate) const WATER_SIGNS: [usize; 3] = [3, 7, 11];
/// `const.dry_signs`.
pub(crate) const DRY_SIGNS: [usize; 6] = [0, 1, 2, 4, 5, 8];
pub(crate) const BENEFIC_SIGNS: [usize; 7] = [1, 2, 3, 5, 6, 8, 11];
pub(crate) const MALEFIC_SIGNS: [usize; 5] = [0, 4, 7, 9, 10];
pub(crate) const DRY_PLANETS: [u8; 3] = [0, 2, 6];
pub(crate) const WATERY_PLANETS: [u8; 2] = [1, 5];
pub(crate) const TEMP_FRIEND_SIGNS: [usize; 6] = [1, 2, 3, 9, 10, 11];
pub(crate) const FRIENDLY_PLANETS: [&[u8]; 9] = [
    &[1, 2, 4],
    &[0, 3],
    &[0, 1, 4],
    &[0, 5],
    &[0, 1, 2],
    &[3, 6, 7],
    &[3, 5, 7],
    &[5, 6],
    &[0, 2],
];
/// `const.compound_planet_relations` (natural + temporary friendship
/// compound scores by planet pair).
pub(crate) const COMPOUND_RELATIONS: [[i32; 9]; 9] = [
    [-1, 5, 5, 4, 3, 3, 3, 3, 3],
    [5, -1, 2, 5, 2, 2, 4, 1, 1],
    [5, 3, -1, 3, 3, 2, 4, 1, 5],
    [5, 3, 4, -1, 2, 5, 2, 4, 2],
    [3, 3, 3, 1, -1, 1, 2, 3, 4],
    [3, 1, 2, 5, 2, -1, 5, 3, 5],
    [3, 3, 3, 3, 2, 5, -1, 5, 1],
    [3, 1, 1, 4, 2, 3, 5, -1, 1],
    [3, 1, 5, 2, 4, 5, 1, 1, -1],
];
/// `const.shashti_amsa_rulers_kroora` (cruel shashtiamsa deity indices).
pub(crate) const SHASHTI_KROORA: [usize; 23] = [
    0, 1, 7, 8, 9, 10, 11, 14, 15, 29, 30, 31, 32, 33, 34, 39, 41, 42, 43, 47, 50, 51, 58,
];
/// `const.house_strengths_of_planets` (9 rows x 12 signs):
/// 5=adhimitra/owner, 4=exalted, 3=friend, 2=neutral, 1=enemy, 0=debilitated.
pub(crate) const HOUSE_STRENGTHS: [[u8; 12]; 9] = [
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
pub(crate) const EXALTED: u8 = 4;
pub(crate) const DEBILITATED: u8 = 0;
pub(crate) const FRIEND: u8 = 3;
pub(crate) const NEUTRAL: u8 = 2;
pub(crate) const ADHIMITRA: i32 = 5;
pub(crate) const OWNER_RULER: u8 = 5;
/// Moolatrikona signs (`const.moola_trikona_of_planets`).
pub(crate) const MOOLA_SIGN: [usize; 9] = [4, 1, 0, 5, 8, 6, 10, 5, 11];
/// (sign, start_deg, end_deg) per planet 0..6.
pub(crate) const MOOLA_RANGE: [(usize, f64, f64); 7] = [
    (4, 0.0, 20.0),
    (1, 3.0, 30.0),
    (0, 0.0, 12.0),
    (5, 15.0, 20.0),
    (8, 0.0, 10.0),
    (6, 0.0, 15.0),
    (10, 0.0, 20.0),
];
pub(crate) const DEEP_EXALTATION_LON: [f64; 7] = [10.0, 33.0, 298.0, 165.0, 95.0, 357.0, 200.0];
pub(crate) const DEEP_DEBILITATION_LON: [f64; 7] = [190.0, 213.0, 118.0, 345.0, 275.0, 177.0, 20.0];
/// `const.graha_drishti` (1-based house offsets per planet 0..8).
pub(crate) const GRAHA_DRISHTI: [&[usize]; 9] = [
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
pub(crate) const NATURAL_BENEFICS: [u8; 2] = [JUPITER, VENUS];
pub(crate) const NATURAL_MALEFICS: [u8; 5] = [SUN, MARS, SATURN, RAHU, KETU];

/// A sign/degree view of a chart (rasi chart, or a navamsa chart
/// derived from it), with the lagna sign when known.
#[derive(Debug, Clone)]
pub(crate) struct View {
    pub sign: [Option<usize>; 9],
    pub deg: [Option<f64>; 9],
    pub lagna: Option<usize>,
}

impl View {
    pub fn from_chart(chart: &Chart, lagna_sign: usize) -> Self {
        let mut view = View {
            sign: chart.sign,
            deg: [None; 9],
            lagna: Some(lagna_sign % 12),
        };
        for p in 0..9usize {
            if let Some(lon) = chart.longitude[p] {
                view.deg[p] = Some(sign_of_longitude(lon).1);
            }
        }
        view
    }

    pub fn sign_of(&self, planet: u8) -> Option<usize> {
        self.sign.get(planet as usize).copied().flatten()
    }
    pub fn deg_of(&self, planet: u8) -> Option<f64> {
        self.deg.get(planet as usize).copied().flatten()
    }
    pub fn longitude_of(&self, planet: u8) -> Option<f64> {
        match (self.sign_of(planet), self.deg_of(planet)) {
            (Some(s), Some(d)) => Some(s as f64 * 30.0 + d),
            _ => None,
        }
    }
    pub fn planets_in_sign(&self, sign: usize) -> Vec<u8> {
        (0..=8u8)
            .filter(|&p| self.sign_of(p) == Some(sign % 12))
            .collect()
    }
    /// All signs appearing in `p_to_h` (planets + lagna), for Python
    /// co-planet counting.
    fn all_signs(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.sign.iter().flatten().copied().collect();
        if let Some(l) = self.lagna {
            v.push(l % 12);
        }
        v
    }
}

pub(crate) fn from(base: usize, offset: usize) -> usize {
    (base + offset) % 12
}
pub(crate) fn quadrants(sign: usize) -> [usize; 4] {
    [0, 3, 6, 9].map(|o| from(sign, o))
}
pub(crate) fn trines(sign: usize) -> [usize; 3] {
    [0, 4, 8].map(|o| from(sign, o))
}
pub(crate) fn dushthanas(sign: usize) -> [usize; 3] {
    [5, 7, 11].map(|o| from(sign, o))
}
pub(crate) fn upachayas(sign: usize) -> [usize; 4] {
    [2, 5, 9, 10].map(|o| from(sign, o))
}
/// House number (1..12) of `sign` counted from `base`
/// (`house.get_relative_house_of_planet`).
pub(crate) fn relative_house(base: usize, sign: usize) -> usize {
    (sign + 12 - base) % 12 + 1
}

pub(crate) fn strength(planet: u8, sign: usize) -> u8 {
    HOUSE_STRENGTHS[planet as usize][sign % 12]
}
pub(crate) fn is_strong(planet: u8, sign: usize, include_neutral: bool) -> bool {
    let threshold = if include_neutral { NEUTRAL } else { FRIEND };
    strength(planet, sign) >= threshold
}

/// `utils.is_planet_in_exalation` with planet_positions available
/// (`pp = true`) vs chart-only (`pp = false`), deep-enforcement flag
/// as in Python (with pp and deep enforced, only the deep-longitude
/// test counts for Sun..Saturn; Rahu/Ketu fall back to strength).
pub(crate) fn in_exaltation(
    planet: u8,
    sign: usize,
    lon: Option<f64>,
    pp: bool,
    enforce_deep: bool,
) -> bool {
    if pp && enforce_deep && planet <= SATURN {
        return match lon {
            Some(l) => (l - DEEP_EXALTATION_LON[planet as usize]).abs() <= 1.0,
            None => false,
        };
    }
    strength(planet, sign) >= EXALTED
}

/// `utils.is_planet_in_debilitation` (pp vs chart; deep test only
/// for planets other than Rahu/Ketu/lagna when pp+enforced).
pub(crate) fn in_debilitation(
    planet: u8,
    sign: usize,
    lon: Option<f64>,
    pp: bool,
    enforce_deep: bool,
) -> bool {
    if pp && enforce_deep && planet != KETU && planet != RAHU {
        return match lon {
            Some(l) => (l - DEEP_DEBILITATION_LON[planet as usize]).abs() <= 1.0,
            None => false,
        };
    }
    strength(planet, sign) == DEBILITATED
}

/// Sign-only moolatrikona test (`enforce_degrees = false`), or with
/// degree range when enforced and degrees are available.
pub(crate) fn in_moolatrikona(
    planet: u8,
    sign: Option<usize>,
    deg: Option<f64>,
    enforce_degrees: bool,
) -> bool {
    let Some((m_sign, start, end)) = MOOLA_RANGE.get(planet as usize).copied() else {
        return false;
    };
    match sign {
        Some(s) if enforce_degrees => s == m_sign && deg.is_some_and(|d| d >= start && d <= end),
        Some(s) => s == m_sign,
        None => false,
    }
}

/// Mercury benefic test (`yoga._is_mercury_benefic`), chart signs.
pub(crate) fn mercury_benefic(view: &View) -> bool {
    let Some(m) = view.sign_of(MERCURY) else {
        return false;
    };
    view.sign_of(JUPITER) == Some(m)
        || view.sign_of(VENUS) == Some(m)
        || view.planets_in_sign(m).len() == 1
}

/// `yoga._get_natural_benefics` with no explicit override.
pub(crate) fn benefics_chart(view: &View) -> Vec<u8> {
    let mut v = NATURAL_BENEFICS.to_vec();
    if mercury_benefic(view) {
        v.push(MERCURY);
    }
    v
}

/// Tithi index 1..30 from Sun/Moon longitudes (matches
/// `drik.tithi(jd, place)[0]` on the parity samples: the engine's
/// tithi is the elongation/12 partition).
pub(crate) fn tithi_index(sun_long: f64, moon_long: f64) -> usize {
    let elong = (moon_long - sun_long).rem_euclid(360.0);
    ((elong / 12.0).floor() as usize) % 30 + 1
}

/// `charts.benefics_and_malefics(jd, place, method=2)` recomputed
/// from precomputed positions + tithi index. Replicates the engine
/// quirk: the Mercury classification counts benefics/malefics in
/// **Mercury's** sign (`planet_positions[4]` is Mercury, not Mars).
pub(crate) fn benefics_and_malefics(view: &View, tithi: usize) -> (Vec<u8>, Vec<u8>) {
    let mut benefics = NATURAL_BENEFICS.to_vec();
    let mut malefics = NATURAL_MALEFICS.to_vec();
    if tithi > 15 {
        malefics.push(MOON);
    } else {
        benefics.push(MOON);
    }
    let merc_sign = view.sign_of(MERCURY);
    let in_merc_sign = |ids: &[u8]| -> Vec<u8> {
        ids.iter()
            .copied()
            .filter(|&p| view.sign_of(p) == merc_sign && merc_sign.is_some())
            .collect()
    };
    let mars_benefics = in_merc_sign(&benefics);
    let mars_malefics = in_merc_sign(&malefics);
    let (bc, mc) = (mars_benefics.len(), mars_malefics.len());
    if (bc == 0 && mc == 0) || bc > mc {
        benefics.push(MERCURY);
    } else if mc > bc {
        malefics.push(MERCURY);
    } else {
        // Tie: planet closest (by in-sign degree) to Mercury among
        // its sign companions decides; none -> malefic (Python default).
        let merc_deg = view.deg_of(MERCURY).unwrap_or(f64::NAN);
        let closest = (0..=8u8)
            .filter(|&p| p != MERCURY && view.sign_of(p) == merc_sign && merc_sign.is_some())
            .min_by(|&a, &b| {
                let da = (view.deg_of(a).unwrap_or(f64::NAN) - merc_deg).abs();
                let db = (view.deg_of(b).unwrap_or(f64::NAN) - merc_deg).abs();
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            });
        match closest {
            Some(p) if benefics.contains(&p) => benefics.push(MERCURY),
            _ => malefics.push(MERCURY),
        }
    }
    benefics.sort_unstable();
    benefics.dedup();
    malefics.sort_unstable();
    malefics.dedup();
    (benefics, malefics)
}

/// Raasi drishti: absolute signs aspected by a sign
/// (`house._get_raasi_drishti`, ascending order preserved).
pub(crate) fn raasi_drishti(sign: usize) -> Vec<usize> {
    let s = sign % 12;
    if MOVABLE.contains(&s) {
        FIXED
            .iter()
            .copied()
            .filter(|&fs| fs as i32 != s as i32 + 1 && fs as i32 != s as i32 - 1)
            .collect()
    } else if FIXED.contains(&s) {
        MOVABLE
            .iter()
            .copied()
            .filter(|&ms| ms as i32 != s as i32 + 1 && ms as i32 != s as i32 - 1)
            .collect()
    } else {
        DUAL.iter().copied().filter(|&d| d != s).collect()
    }
}

/// Planets whose raasi drishti falls on `house`
/// (`house.aspected_planets_of_the_raasi`).
pub(crate) fn planets_aspecting_raasi_sane(view: &View, house: usize) -> Vec<u8> {
    (0..=8u8)
        .filter(|&p| {
            view.sign_of(p)
                .is_some_and(|s| raasi_drishti(s).contains(&(house % 12)))
        })
        .collect()
}

/// Planets in the signs graha-aspecting `planet`
/// (`graha_drishti_from_chart` app[p]; lagna excluded).
pub(crate) fn graha_aspected_planets(view: &View, planet: u8) -> Vec<u8> {
    let Some(s) = view.sign_of(planet) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &off in GRAHA_DRISHTI[planet as usize] {
        for p in view.planets_in_sign(from(s, off - 1)) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// Signs graha-aspected by `planet` (arp[p], absolute signs).
pub(crate) fn graha_aspected_signs(view: &View, planet: u8) -> Vec<usize> {
    match view.sign_of(planet) {
        Some(s) => GRAHA_DRISHTI[planet as usize]
            .iter()
            .map(|&off| from(s, off - 1))
            .collect(),
        None => Vec::new(),
    }
}

/// Planets graha-aspecting `target` (`house.planets_aspecting_the_planet`).
pub(crate) fn planets_aspecting_planet(view: &View, target: u8) -> Vec<u8> {
    (0..=8u8)
        .filter(|&p| graha_aspected_planets(view, p).contains(&target))
        .collect()
}

/// `house.planets_aspecting_the_raasi` — note the engine bug: it
/// tests membership of the *sign index* in the list of planet ids
/// occupying raasi-aspected signs. Replicated literally.
pub(crate) fn planets_aspecting_raasi_bug(view: &View, raasi: usize) -> Vec<u8> {
    (0..=8u8)
        .filter(|&k| {
            let Some(s) = view.sign_of(k) else {
                return false;
            };
            raasi_drishti(s)
                .iter()
                .flat_map(|&h| view.planets_in_sign(h))
                .any(|p| p as usize == raasi % 12)
        })
        .collect()
}

/// `house.graha_drishti_of_the_planet` with its loop-overwrite bug:
/// planets in the *last* raasi-drishti house (offset by the
/// planet's own sign) union graha+raasi aspected planets.
pub(crate) fn graha_drishti_of_planet(view: &View, planet: u8) -> Vec<u8> {
    let mut set: Vec<u8> = Vec::new();
    let push = |set: &mut Vec<u8>, p: u8| {
        if !set.contains(&p) {
            set.push(p);
        }
    };
    for p in graha_aspected_planets(view, planet) {
        push(&mut set, p);
    }
    if let Some(s) = view.sign_of(planet) {
        // Literal loop: pp overwritten each iteration; only the
        // last house's occupants remain. House = (h + hp - 1) % 12
        // with hp = sign(planet).
        let mut last: Vec<u8> = Vec::new();
        for h in raasi_drishti(s) {
            last = view.planets_in_sign((h + s + 11) % 12);
        }
        for p in last {
            push(&mut set, p);
        }
        // raasi-aspected planets (app1 from raasi_drishti_from_chart)
        for h in raasi_drishti(s) {
            for p in view.planets_in_sign(h) {
                push(&mut set, p);
            }
        }
    }
    set
}

fn modality_rank(sign: usize) -> u8 {
    if DUAL.contains(&(sign % 12)) {
        3
    } else if FIXED.contains(&(sign % 12)) {
        2
    } else {
        1
    }
}

/// `_stronger_planet_new` (positions variant rules 1-4). `None` on tie.
pub(crate) fn stronger_new(view: &View, planet1: u8, planet2: u8) -> Option<u8> {
    if planet1 == planet2 {
        return Some(planet1);
    }
    let h1 = view.sign_of(planet1)?;
    let h2 = view.sign_of(planet2)?;
    // Basic rule: node in its lord house (Aquarius=10 / Scorpio=7)
    // makes the other stronger.
    let nodes: [(u8, usize); 2] = [(RAHU, 10), (KETU, 7)];
    if let Some((_, lord_house)) = nodes.iter().find(|&&(p, _)| p == planet1 || p == planet2) {
        if h1 == *lord_house && h2 != *lord_house {
            return Some(planet2);
        }
        if h2 == *lord_house && h1 != *lord_house {
            return Some(planet1);
        }
    }
    // Rule 1: more co-occupants (lagna included in Python counts).
    let signs = view.all_signs();
    let c1 = signs.iter().filter(|&&s| s == h1).count() - 1;
    let c2 = signs.iter().filter(|&&s| s == h2).count() - 1;
    if c1 > c2 {
        return Some(planet1);
    }
    if c2 > c1 {
        return Some(planet2);
    }
    // Rule 2 (classical): unique witnesses Mercury, Jupiter and the
    // dispositor, using each witness's actual occupied sign for
    // conjunction and raasi-drishti aspect.
    let rule2_count = |planet_house: usize| -> usize {
        let dispositor = SIGN_LORDS[planet_house % 12];
        let witnesses = [MERCURY, JUPITER, dispositor];
        let aspects = planets_aspecting_raasi_sane(view, planet_house);
        let mut n = 0usize;
        for (i, &p) in witnesses.iter().enumerate() {
            if witnesses[..i].contains(&p) {
                continue;
            }
            if view.sign_of(p) == Some(planet_house) {
                n += 1;
            }
            if aspects.contains(&p) {
                n += 1;
            }
        }
        n
    };
    let r1 = rule2_count(h1);
    let r2 = rule2_count(h2);
    if r1 > r2 {
        return Some(planet1);
    }
    if r2 > r1 {
        return Some(planet2);
    }
    // Rule 3: exalted planet wins symmetrically.
    let s1 = strength(planet1, h1);
    let s2 = strength(planet2, h2);
    if s1 == EXALTED && s1 > s2 {
        return Some(planet1);
    }
    if s2 == EXALTED && s2 > s1 {
        return Some(planet2);
    }
    // Rule 4: modality rank; tie -> None (Rule 5b decides for pp).
    let (m1, m2) = (modality_rank(h1), modality_rank(h2));
    if m1 > m2 {
        return Some(planet1);
    }
    if m2 > m1 {
        return Some(planet2);
    }
    None
}

/// `stronger_planet_from_planet_positions`: `_stronger_planet_new`,
/// else Rule 5b (more advanced in sign wins; equal -> planet2).
pub(crate) fn stronger_pp(view: &View, planet1: u8, planet2: u8) -> Option<u8> {
    if planet1 == planet2 {
        return Some(planet1);
    }
    if let Some(w) = stronger_new(view, planet1, planet2) {
        return Some(w);
    }
    let d1 = view.deg_of(planet1)?;
    let d2 = view.deg_of(planet2)?;
    Some(if d1 > d2 { planet1 } else { planet2 })
}

/// `stronger_planet` (chart variant): basic rule dead (dict
/// comparison in Python), rules 1-4, literal rule-4 fall-through
/// (both-dual returns planet2), no longitude tie-break.
/// Ported for completeness; the pp entry points use
/// `stronger_pp`, so this is currently unused internally.
#[allow(dead_code)]
pub(crate) fn stronger_chart(view: &View, planet1: u8, planet2: u8) -> Option<u8> {
    if planet1 == planet2 {
        return Some(planet1);
    }
    let h1 = view.sign_of(planet1)?;
    let h2 = view.sign_of(planet2)?;
    let signs = view.all_signs();
    let c1 = signs.iter().filter(|&&s| s == h1).count() - 1;
    let c2 = signs.iter().filter(|&&s| s == h2).count() - 1;
    if c1 > c2 {
        return Some(planet1);
    }
    if c2 > c1 {
        return Some(planet2);
    }
    let rule2_count = |planet_house: usize| -> usize {
        let dispositor = SIGN_LORDS[planet_house % 12];
        let witnesses = [MERCURY, JUPITER, dispositor];
        let aspects = planets_aspecting_raasi_sane(view, planet_house);
        let mut n = 0usize;
        for (i, &p) in witnesses.iter().enumerate() {
            if witnesses[..i].contains(&p) {
                continue;
            }
            if view.sign_of(p) == Some(planet_house) {
                n += 1;
            }
            if aspects.contains(&p) {
                n += 1;
            }
        }
        n
    };
    let r1 = rule2_count(h1);
    let r2 = rule2_count(h2);
    if r1 > r2 {
        return Some(planet1);
    }
    if r2 > r1 {
        return Some(planet2);
    }
    let s1 = strength(planet1, h1);
    let s2 = strength(planet2, h2);
    if s1 == EXALTED && s1 > s2 {
        return Some(planet1);
    }
    if s2 == EXALTED && s2 > s1 {
        return Some(planet2);
    }
    // Rule 4, literal nested structure of house.stronger_planet.
    let s = h1 % 12;
    let t = h2 % 12;
    if DUAL.contains(&s) && !DUAL.contains(&t) {
        return Some(planet1);
    } else if FIXED.contains(&s) {
        if DUAL.contains(&t) {
            return Some(planet2);
        } else if MOVABLE.contains(&t) {
            return Some(planet1);
        }
    } else if !MOVABLE.contains(&t) {
        return Some(planet2);
    }
    None
}

/// `house.house_owner_from_planet_positions` (dhasa-owner constants
/// are `None` in the engine, so no forcing).
pub(crate) fn owner_pp(view: &View, sign: usize) -> Option<u8> {
    let s = sign % 12;
    match s {
        7 => stronger_pp(view, MARS, KETU).or(Some(SIGN_LORDS[s])),
        10 => stronger_pp(view, SATURN, RAHU).or(Some(SIGN_LORDS[s])),
        _ => Some(SIGN_LORDS[s]),
    }
}

/// `house.house_owner` on a chart (fallback to sign lord on tie).
#[allow(dead_code)]
pub(crate) fn owner_chart(view: &View, sign: usize) -> Option<u8> {
    let s = sign % 12;
    match s {
        7 => Some(stronger_chart(view, MARS, KETU).unwrap_or(SIGN_LORDS[s])),
        10 => Some(stronger_chart(view, SATURN, RAHU).unwrap_or(SIGN_LORDS[s])),
        _ => Some(SIGN_LORDS[s]),
    }
}

/// Mutual association (`house.associations_of_the_planet` with
/// planet_positions): conjunction, mutual graha drishti (buggy
/// `graha_drishti_of_the_planet`), or parivartana exchange.
pub(crate) fn associations_pp(view: &View, planet: u8) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let Some(my_sign) = view.sign_of(planet) else {
        return out;
    };
    let mut push = |p: u8| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    for q in 0..=8u8 {
        if q != planet && view.sign_of(q) == Some(my_sign) {
            push(q);
        }
    }
    for gp in graha_drishti_of_planet(view, planet) {
        if gp != planet && graha_drishti_of_planet(view, gp).contains(&planet) {
            push(gp);
        }
    }
    for q in 0..=8u8 {
        if q == planet {
            continue;
        }
        if let (Some(qs), Some(ms)) = (view.sign_of(q), view.sign_of(planet)) {
            if owner_pp(view, qs) == Some(planet) && owner_pp(view, ms) == Some(q) {
                push(q);
            }
        }
    }
    out
}

/// Traditional Parasara navamsa sign for (sign, degree-in-sign)
/// (`charts.navamsa_chart`, default method 1).
pub(crate) fn navamsa_sign_decl(sign: usize, deg: f64) -> usize {
    let s = sign % 12;
    let seed = match s {
        0 | 4 | 8 => 0,
        3 | 7 | 11 => 3,
        2 | 6 | 10 => 6,
        _ => 9, // 1 | 5 | 9 earth signs
    };
    let l = (deg / (30.0 / 9.0)).floor() as i64;
    ((seed as i64 + l).rem_euclid(12)) as usize
}

/// Navamsa view of a rasi view (signs + in-sign degrees
/// `(deg*9)%30`); lagna navamsa sign only when the lagna degree is
/// known (`lagna_deg`).
pub(crate) fn navamsa_view(view: &View, lagna_sign: usize, lagna_deg: Option<f64>) -> View {
    let mut nav = View {
        sign: [None; 9],
        deg: [None; 9],
        lagna: lagna_deg.map(|d| navamsa_sign_decl(lagna_sign % 12, d)),
    };
    for p in 0..=8u8 {
        if let (Some(s), Some(d)) = (view.sign_of(p), view.deg_of(p)) {
            nav.sign[p as usize] = Some(navamsa_sign_decl(s, d));
            nav.deg[p as usize] = Some((d * 9.0) % 30.0);
        }
    }
    nav
}

/// Nava-navamsa (D9 of D9) sign for a planet.
#[allow(dead_code)]
pub(crate) fn nava_navamsa_sign(view: &View, planet: u8) -> Option<usize> {
    let (s, d) = (view.sign_of(planet)?, view.deg_of(planet)?);
    let nav_s = navamsa_sign_decl(s, d);
    let nav_d = (d * 9.0) % 30.0;
    Some(navamsa_sign_decl(nav_s, nav_d))
}

/// `charts.planets_in_retrograde(planet_positions)` approximation
/// (longitude-from-Sun windows, Mars..Saturn only).
pub(crate) fn retrograde_approx(view: &View) -> Vec<u8> {
    const LIMITS: [(u8, f64, f64); 5] = [
        (MARS, 164.0, 196.0),
        (MERCURY, 144.0, 216.0),
        (JUPITER, 130.0, 230.0),
        (VENUS, 163.0, 197.0),
        (SATURN, 115.0, 245.0),
    ];
    let mut out = Vec::new();
    let Some(sun_long) = view.longitude_of(SUN) else {
        return out;
    };
    for (p, lo, hi) in LIMITS {
        if let Some(pl) = view.longitude_of(p) {
            let mut a = (sun_long + 360.0 + lo).rem_euclid(360.0);
            let mut b = (sun_long + 360.0 + hi).rem_euclid(360.0);
            if b < a {
                b += 360.0;
            }
            if pl > a && pl < b {
                out.push(p);
            }
            let _ = &mut a;
        }
    }
    out
}

/// `charts.planets_in_combustion(planet_positions)` (absolute
/// longitudes, no wrap normalisation — replicated literally).
pub(crate) fn combustion_pp(view: &View) -> Vec<u8> {
    const RANGE: [f64; 6] = [12.0, 17.0, 14.0, 11.0, 10.0, 15.0];
    const RANGE_RETRO: [f64; 6] = [12.0, 8.0, 12.0, 11.0, 8.0, 16.0];
    let mut out = Vec::new();
    let (Some(sun_long),) = (view.longitude_of(SUN),) else {
        return out;
    };
    let retro = retrograde_approx(view);
    for p in MOON..=SATURN {
        let Some(pl) = view.longitude_of(p) else {
            continue;
        };
        // Python indexes combustion_range[p-2]; for Moon (p=1)
        // that is -1, wrapping to the last entry (Saturn's orb).
        let idx = ((p as i64 - 2).rem_euclid(6)) as usize;
        let r = if retro.contains(&p) {
            RANGE_RETRO[idx]
        } else {
            RANGE[idx]
        };
        if pl >= sun_long - r && pl <= sun_long + r {
            out.push(p);
        }
    }
    out
}

/// Shashtiamsa ruler index (`utils.get_amsa_ruler_from_planet_longitude`
/// as called from yoga.py with the in-sign degree).
pub(crate) fn amsa_ruler(deg_in_sign: f64, sign: usize) -> usize {
    let base = ((deg_in_sign * 2.0) % 60.0) as i64;
    if sign.is_multiple_of(2) {
        (59 - base) as usize
    } else {
        base as usize
    }
}

/// `utils.is_planet_weak` with planet positions available
/// (defaults: deep-debilitation check off, malefic affliction,
/// dusthana and combustion on).
pub(crate) fn is_planet_weak_pp(view: &View, planet: u8, asc: usize, malefics: &[u8]) -> bool {
    let Some(sign) = view.sign_of(planet) else {
        return false;
    };
    let deb_sign = strength(planet, sign) == DEBILITATED;
    let aspecters = planets_aspecting_planet(view, planet);
    let afflicted = malefics.iter().any(|m| aspecters.contains(m));
    let dusthana = dushthanas(asc).contains(&sign);
    let combust = combustion_pp(view).contains(&planet);
    deb_sign || afflicted || dusthana || combust
}

/// Bhava arudha sign of a house (`arudhas.bhava_arudhas_from_planet_positions`,
/// arudha_base=0 semantics per house).
pub(crate) fn bhava_arudha_sign(view: &View, house: usize) -> Option<usize> {
    let lord = owner_pp(view, house)?;
    let lord_sign = view.sign_of(lord)?;
    let count = |a: usize, b: usize| (b + 12 - a) % 12 + 1;
    let s = count(house % 12, lord_sign);
    let mut arudha = (lord_sign + s - 1) % 12;
    if count(house % 12, arudha) - 1 == 0 || count(house % 12, arudha) - 1 == 6 {
        arudha = (arudha + 9) % 12;
    }
    Some(arudha)
}

/// Drekkana (D3) view, Parasara method (`charts._drekkana_chart_parasara`,
/// the engine default): sign' = sign + 4*int(deg/10), deg' = (deg*3)%30.
pub(crate) fn drekkana_view(view: &View, lagna_sign: usize, lagna_deg: Option<f64>) -> View {
    let mut d3 = View {
        sign: [None; 9],
        deg: [None; 9],
        lagna: lagna_deg.map(|d| {
            let l = (d / 10.0).floor() as usize;
            (lagna_sign % 12 + l * 4) % 12
        }),
    };
    for p in 0..=8u8 {
        if let (Some(s), Some(d)) = (view.sign_of(p), view.deg_of(p)) {
            let l = (d / 10.0).floor() as usize;
            d3.sign[p as usize] = Some((s + l * 4) % 12);
            d3.deg[p as usize] = Some((d * 3.0) % 30.0);
        }
    }
    d3
}

/// Nava-navamsa (D81) view per `charts.nava_navamsa_chart`
/// default method (Parivritti Cyclic, dvf=81):
/// `sign81 = (sign*81 + int(deg*81/30)) % 12`, deg81 = (deg*81)%30
/// (`utils.parivritti_cyclic` builds per-sign hora lists
/// sequentially, giving hora_sign(s,h) = (s*dcf + h) % 12).
pub(crate) fn nava_navamsa_view(view: &View, lagna_sign: usize, lagna_deg: Option<f64>) -> View {
    let sign81 = |sign: usize, deg: f64| -> usize {
        let h = (deg * 81.0 / 30.0) as i64;
        ((sign as i64 * 81 + h).rem_euclid(12)) as usize
    };
    let mut nn = View {
        sign: [None; 9],
        deg: [None; 9],
        lagna: lagna_deg.map(|d| sign81(lagna_sign % 12, d)),
    };
    for p in 0..=8u8 {
        if let (Some(s), Some(d)) = (view.sign_of(p), view.deg_of(p)) {
            nn.sign[p as usize] = Some(sign81(s, d));
            nn.deg[p as usize] = Some((d * 81.0) % 30.0);
        }
    }
    nn
}

/// Divisional sign under `charts.divisional_chart` semantics:
/// identical to `jyotish_core::varga_sign` for every factor used
/// here except factor 2 (Hora), whose engine default is the
/// Uma Shambu even-reverse parivritti method
/// (`utils.parivritti_even_reverse`): even signs count forward
/// from `sign*2`, odd signs count reversed from `sign*2`.
/// (Verified against `divisional_positions_from_rasi_positions`
/// on a sign/degree grid for all vaiseshikamsa factors.)
pub(crate) fn divisional_sign_charts(longitude: f64, factor: u32) -> usize {
    if factor == 2 {
        let lon = longitude.rem_euclid(360.0);
        let sign = (lon / 30.0).floor() as usize % 12;
        let deg = lon.rem_euclid(30.0);
        let h = ((deg / 15.0).floor() as i64).clamp(0, 1);
        let hs = if sign.is_multiple_of(2) {
            sign as i64 * 2 + h
        } else {
            sign as i64 * 2 + (1 - h)
        };
        return (hs.rem_euclid(12)) as usize;
    }
    jyotish_core::varga_sign(longitude, factor).0
}

/// Vaiseshikamsa count for one planet over divisional factors:
/// divisional sign equals moolatrikona sign or strength > friend.
/// Divisional signs are taken from absolute longitudes (validated
/// against `charts.divisional_chart` on the parity samples).
pub(crate) fn vaiseshikamsa_count(longitude: f64, planet: u8, factors: &[u32]) -> usize {
    factors
        .iter()
        .filter(|&&f| {
            let sign = divisional_sign_charts(longitude, f);
            sign == MOOLA_SIGN[planet as usize] || strength(planet, sign) > FRIEND
        })
        .count()
}
