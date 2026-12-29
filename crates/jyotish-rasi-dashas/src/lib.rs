// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rasi (sign-based) dashas: parity port of PyJHora
//! `jhora/horoscope/dhasa/raasi/*.py` (27 modules) under the row/pivot
//! semantics of `app/service.py` (`RASI_DASHAS` registry, line 601ff;
//! `_generic_graha_dasha` + `_normalize_rows`, lines 466-568).
//!
//! # Adapter design
//!
//! Python's service layer calls each module's entry point with
//! `(dob, tob, place[, dhasa_level_index=depth])` and normalises the
//! module's heterogeneous rows (3-element `((lords), start, dur)`,
//! 4-element `(lord1, lord2, start, dur)` Narayana-style rows, JD-float
//! starts and date-string starts) into `(lords, start_tuple, dur)` with
//! lords mapped through `SIGN_CODES` (`lord_kind="sign"`). This crate
//! mirrors the *normalised* form directly:
//!
//! * [`rasi_dasha_rows`] takes `jd_ut` (the JD the
//!   [`jyotish_ephem::Ephemeris`] trait expects) plus `tz_hours` in place
//!   of Python's `Place` object, exactly like
//!   `jyotish_dashas::vimshottari_rows`. Internal cursor JDs are
//!   UT; emitted starts are local `(Y, M, D, fractional_hour)` tuples via
//!   `jyotish_core::jd_ut_to_local_tuple`.
//! * `lagna_deg` is an explicit parameter (absolute sidereal longitude
//!   of the ascendant, degrees) because the `Ephemeris` trait has no
//!   ascendant query; Python obtains it from `charts.rasi_chart` /
//!   `drik.ascendant`. Planet signs/degrees come from `eph` at `jd_ut`,
//!   mirroring `charts.rasi_chart(jd_local, place)` (constant tz makes
//!   local/UT longitude queries identical).
//! * Lords are sign codes (`"Ar".."Pi"`) from
//!   [`jyotish_core::SIGN_CODES`]; rows are
//!   `jyotish_dashas::DashaRow` with `lords.len() == depth`, so
//!   `jyotish_dashas::pivot_periods` works unchanged (Python's
//!   `_pivot_periods`, `service.py:416`). Note that the Python service
//!   `_normalize_rows` truncates >2-lord flat rows of the 4+-element
//!   families (sudasa/nirayana/moola) to two lords; this crate instead
//!   returns the full lord tuple at the requested depth, which is the
//!   form `jyotish_core::DashaRow` documents and pivot consumes.
//! * Durations are `Some(years)` mirroring each Python module's returned
//!   duration, including its display rounding where the module rounds
//!   (see `RoundMode` per system). JD progression always uses the
//!   unrounded nominal years, as in Python.
//!
//! # Year-length handling (per family, as read — not unified)
//!
//! * Most modules call `_set_year_duration(jd, place, ...)` =
//!   `drik.dhasa_year_duration(...)`, whose default
//!   (`const.dhasa_year_duration_default = DHASA_YEAR_DURATION.JHORA_DEFAULT
//!   = TRUE_SIDEREAL_YEAR`, `const.py:1705`) is one *true* sidereal year
//!   bracketing birth (`drik.true_sidereal_year`, `drik.py:4592`: next
//!   minus previous sidereal Aries entry). This crate computes that
//!   with `jyotish_core::sun_crossing_jd` (the trait-based
//!   `swe.solcross_ut`) and falls back to `const.sidereal_year`
//!   (365.256364 d) when no Sun crossing brackets the JD — e.g. a stub
//!   ephemeris with a fixed Sun longitude, where crossing search is
//!   meaningless. The two differ by ~0.002 d/yr, far inside the
//!   one-day cross-check tolerance for the first periods.
//! * `nirayana` never calls `_set_year_duration`: it multiplies years
//!   by `const.sidereal_year` (365.256364) directly and uses that same
//!   constant for its 144-year lifespan cutoff (`nirayana.py:89,118`).
//!   Ported literally (mean sidereal, no crossing search).
//! * No rasi module uses the 360-day savana year as its arithmetic
//!   basis in the service-default path (the savana name appears only
//!   as the `savana_year_method` knob threaded into
//!   `dhasa_year_duration`, whose default resolution is the true
//!   sidereal branch above), so no 360-day family exists to mirror.
//!
//! # Implemented vs stubbed
//!
//! Implemented (27): narayana, sudasa, drig (PVR-paper default),
//! shoola, niryaana, kalachakra (PVR-book default), chara (KN-Rao
//! default), lagna_kendradi, kendradi_rasi, brahma, mandooka (KN-Rao
//! default), padhanadhamsa (Iranganti-Rangacharya default), sthira,
//! trikona, yogardha, lagnamsaka, paryaaya, tara_lagna, sandhya,
//! raashiyanka, chathurvidha_utthara (method 1 = Lagna Uttara, the
//! Python default), moola_rasi, nirayana, navamsa, karaka_kendraadhi,
//! plus varnada and chakra via [`rasi_dasha_rows_at_place`] (below).
//!
//! Two service-adapter quirks are *not* reproduced, deliberately:
//! `drig`'s service entry (`get_dhasa_antardhasa`) has no level
//! parameter, so the generic adapter silently always runs it at
//! depth 2 — this crate honours the requested `depth` instead. And
//! the `moola`/`nirayana` modules emit date strings via
//! `utils.julian_day_to_date_time_string` (24-hour clock + AM/PM
//! suffix) which `service._normalize_rows`' `%I` patterns reject
//! whenever the hour is 00 or >12, silently dropping those rows in
//! the Python service output (verified against the raw module rows
//! for Delhi: e.g. moola's Sagittarius MD). This crate returns every
//! module row, matching the underlying Python modules exactly.
//!
//! The remaining two systems need a geographic place and are exposed
//! through [`rasi_dasha_rows_at_place`]: `varnada` (seed = stronger of
//! Lagna/Hora Lagna; MD years = sign distance from V1 Varnada Lagna —
//! Hora Lagna via `jyotish_longevity::hora_lagna_deg`, which ports
//! `drik.hora_lagna`/`special_ascendant` on the panchanga sunrise
//! solver, and V1 via `jyotish_chart::varnada_lagna_longitudes`, the
//! BV-Raman port of `charts.varnada_lagna_longitudes`) and `chakra`
//! (seed from the dawn/day/dusk/night branch of `chakra._dhasa_seed`,
//! with same-day sunrise/sunset local times-of-day from
//! `jyotish_panchanga::{sunrise,sunset}_jd_ut`). Calling either
//! through the place-less [`rasi_dasha_rows`] returns
//! `Err("not yet implemented: <system> (use rasi_dasha_rows_at_place)")`
//! rather than inventing a seed.
//!
//! # Shared chart helpers
//!
//! `house.stronger_rasi_from_planet_positions`,
//! `house.stronger_planet_from_planet_positions` (+ `_stronger_planet_new`),
//! `house.house_owner_from_planet_positions`, `house.brahma`,
//! `house.kendras`, `narayana._dhasa_duration` and
//! `narayana._narayana_antardhasa` are ported once here (see the
//! `chart_*` helpers) because a dozen modules share them. Two oracle
//! quirks are preserved literally and flagged in code: the dead
//! second exaltation branch in `_stronger_planet_new` Rule 3, and the
//! dispositor *planet id* being counted against a sign index in
//! Rule 2 of both stronger-rasi / stronger-planet comparisons.

use jyotish_core::{
    jd_ut_to_local_tuple, sign_of_longitude, sun_crossing_jd, varga_sign, SIGN_CODES,
};
use jyotish_dashas::DashaRow;
use jyotish_ephem::Ephemeris;

/// `const.sidereal_year = 365.256364` days.
const SIDEREAL_YEAR_DAYS: f64 = 365.256364;
/// `const.human_life_span_for_narayana_dhasa = 144` (`const.py:586`).
const HUMAN_LIFE_SPAN_NARAYANA: f64 = 144.0;
/// Planet ids (engine convention, `const.*_ID`).
const MOON_ID: usize = 1;
const MARS_ID: usize = 2;
const MERCURY_ID: usize = 3;
const JUPITER_ID: usize = 4;
const SATURN_ID: usize = 6;
const RAHU_ID: usize = 7;
const KETU_ID: usize = 8;
/// `const._house_owners_list` (`const.py:527`): Parashari sign lords.
/// Also `const.house_owners` (strength-table owners, identical).
const FIXED_OWNERS: [i32; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];
/// `const.house_strengths_of_planets` (`const.py:405-415`); 4 = exalted
/// (`_EXALTED_UCCHAM`), 0 = debilitated (`_DEBILITATED_NEECHAM`),
/// 5 = owner/ruler (`_OWNER_RULER`), 3 = friend (`_FRIEND`).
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
const EXALTED: i32 = 4;
const DEBILITATED: i32 = 0;
const FRIEND: i32 = 3;

// ---------------------------------------------------------------------------
// Sign helpers (indices 0..11, Aries first; const.odd_signs = even indices)
// ---------------------------------------------------------------------------

fn norm12(s: i32) -> i32 {
    s.rem_euclid(12)
}
fn is_odd_sign(s: i32) -> bool {
    norm12(s) % 2 == 0 // const.odd_signs = [0,2,4,6,8,10]
}
fn is_even_sign(s: i32) -> bool {
    norm12(s) % 2 == 1 // const.even_signs = [1,3,5,7,9,11]
}
fn is_movable(s: i32) -> bool {
    norm12(s) % 3 == 0 // const.movable_signs / chara_rasis
}
fn is_fixed_sign(s: i32) -> bool {
    norm12(s) % 3 == 1 // const.fixed_signs / sthira_rasis
}
fn is_dual(s: i32) -> bool {
    norm12(s) % 3 == 2 // const.dual_signs / ubhaya_rasis
}
fn is_even_footed(s: i32) -> bool {
    matches!(norm12(s), 3 | 4 | 5 | 9 | 10 | 11) // const.even_footed_signs
}
/// `utils.count_rasis(from, to, direction)` =
/// `((12 + direction*(to-from)) % 12) + 1` (inclusive count).
fn count_rasis(from: i32, to: i32, direction: i32) -> i32 {
    (12 + direction * (to - from)).rem_euclid(12) + 1
}
/// `house.kendras()[:3]` flattened, minus one per element: the offset
/// sequence [0,3,6,9,1,4,7,10,2,5,8,11] used by every kendradi-family
/// progression (`(seed + dir*(k-1)) % 12 for k in ks`).
const KENDRA_OFFSETS: [i32; 12] = [0, 3, 6, 9, 1, 4, 7, 10, 2, 5, 8, 11];
/// Sthira-family duration by modality: movable 7, fixed 8, dual 9
/// (`sthira._dhasa_duration`, also drig-paper / niryaana / nirayana).
fn modality_years(sign: i32) -> f64 {
    if is_movable(sign) {
        7.0
    } else if is_fixed_sign(sign) {
        8.0
    } else {
        9.0
    }
}
fn sign_code(sign: i32) -> String {
    SIGN_CODES[norm12(sign) as usize].to_string()
}

// ---------------------------------------------------------------------------
// Chart (PyJHora planet_positions equivalent)
// ---------------------------------------------------------------------------

/// Natal positions in one chart (D1, or a varga transform of it):
/// per-planet sign index, degree-in-sign and absolute longitude, plus
/// the ascendant. Mirrors the `[[planet, (rasi, deg)], ...]` list with
/// `'L'` first that the Python modules pass around.
#[derive(Debug, Clone)]
struct Chart {
    sign: [i32; 9],
    deg: [f64; 9],
    lon: [f64; 9],
    asc_sign: i32,
    // Kept for parity with the Python planet_positions layout
    // (`['L', (rasi, deg)]`); the stronger-rasi/planet rules below
    // read planet degrees only, but varga transforms carry it along.
    #[allow(dead_code)]
    asc_deg: f64,
    asc_lon: f64,
}

impl Chart {
    fn from_longitudes(lons: [f64; 9], asc_lon: f64) -> Chart {
        let mut sign = [0i32; 9];
        let mut deg = [0.0f64; 9];
        let mut lon = [0.0f64; 9];
        for p in 0..9 {
            let l = lons[p].rem_euclid(360.0);
            let (idx, d) = sign_of_longitude(l);
            sign[p] = idx as i32;
            deg[p] = d;
            lon[p] = l;
        }
        let asc_lon = asc_lon.rem_euclid(360.0);
        let (aidx, adeg) = sign_of_longitude(asc_lon);
        Chart {
            sign,
            deg,
            lon,
            asc_sign: aidx as i32,
            asc_deg: adeg,
            asc_lon,
        }
    }

    /// Traditional (chart_method=1) divisional transform via
    /// `jyotish_core::varga_sign`, as `charts.divisional_chart` does
    /// for the default method used by the rasi modules.
    fn varga(&self, factor: u32) -> Chart {
        let mut sign = [0i32; 9];
        let mut deg = [0.0f64; 9];
        let mut lon = [0.0f64; 9];
        for p in 0..9 {
            let (idx, d) = varga_sign(self.lon[p], factor);
            sign[p] = idx as i32;
            deg[p] = d;
            lon[p] = idx as f64 * 30.0 + d;
        }
        let (aidx, adeg) = varga_sign(self.asc_lon, factor);
        Chart {
            sign,
            deg,
            lon,
            asc_sign: aidx as i32,
            asc_deg: adeg,
            asc_lon: aidx as f64 * 30.0 + adeg,
        }
    }

    /// Krishna-Mishra / Rangacharya (Nadi) navamsa, `chart_method=4`
    /// (`charts.navamsa_chart`, lines 855-863): fire/air seeds count
    /// forward from Ar/Li, water/earth seeds count *backward* from
    /// Cn/Cp. Used only by padhanadhamsa's Iranganti method.
    fn km_navamsa(&self) -> Chart {
        fn transform(lon: f64) -> (i32, f64) {
            let l = lon.rem_euclid(360.0);
            let sign_idx = (l / 30.0).floor() as i32;
            let deg_in = l - sign_idx as f64 * 30.0;
            let seg = (deg_in / (30.0 / 9.0)).floor() as i32;
            let seg = seg.clamp(0, 8);
            let (seed, dirn) = match norm12(sign_idx) {
                0 | 4 | 8 => (0, 1),   // fire_signs
                3 | 7 | 11 => (3, -1), // water_signs (KM branch)
                2 | 6 | 10 => (6, 1),  // air_signs
                _ => (9, -1),          // earth_signs 1,5,9 (KM branch)
            };
            let d_long = (deg_in * 9.0) % 30.0;
            (norm12(seed + dirn * seg), d_long)
        }
        let mut sign = [0i32; 9];
        let mut deg = [0.0f64; 9];
        let mut lon = [0.0f64; 9];
        for p in 0..9 {
            let (s, d) = transform(self.lon[p]);
            sign[p] = s;
            deg[p] = d;
            lon[p] = s as f64 * 30.0 + d;
        }
        let (asign, adeg) = transform(self.asc_lon);
        Chart {
            sign,
            deg,
            lon,
            asc_sign: asign,
            asc_deg: adeg,
            asc_lon: asign as f64 * 30.0 + adeg,
        }
    }
}

/// Rasi-drishti targets of a sign (`house._get_raasi_drishti`):
/// movable aspects the other three fixed signs (excluding neighbours),
/// fixed aspects movable signs likewise, dual aspects the other duals.
fn raasi_drishti(sign: i32) -> Vec<i32> {
    let s = norm12(sign);
    if is_movable(s) {
        [1, 4, 7, 10]
            .into_iter()
            .filter(|&fs| fs != s + 1 && fs != s - 1)
            .collect()
    } else if is_fixed_sign(s) {
        [0, 3, 6, 9]
            .into_iter()
            .filter(|&ms| ms != s + 1 && ms != s - 1)
            .collect()
    } else {
        [2, 5, 8, 11].into_iter().filter(|&d| d != s).collect()
    }
}

/// `house.aspected_planets_of_the_raasi`: planets whose sign's
/// rasi-drishti includes `raasi`.
fn aspected_planets(chart: &Chart, raasi: i32) -> Vec<i32> {
    (0..9i32)
        .filter(|&p| raasi_drishti(chart.sign[p as usize]).contains(&raasi))
        .collect()
}

fn modality_rank(sign: i32) -> i32 {
    if is_dual(sign) {
        3
    } else if is_fixed_sign(sign) {
        2
    } else {
        1
    }
}

/// `house.stronger_rasi` (Rules 1-5; `None` propagates to Rule 6).
fn stronger_rasi_inner(chart: &Chart, r1: i32, r2: i32) -> Option<i32> {
    // Rule 1: more planets in the sign (ascendant excluded).
    let c1 = chart.sign.iter().filter(|&&s| s == r1).count();
    let c2 = chart.sign.iter().filter(|&&s| s == r2).count();
    if c1 > c2 {
        return Some(r1);
    }
    if c2 > c1 {
        return Some(r2);
    }
    // Rule 2: Mercury/Jupiter/dispositor conjoined or aspecting.
    // NOTE (oracle quirk preserved): the third list element compared
    // against the sign is the dispositor's *planet id*, not its sign
    // (house.py:772,780).
    let co_count = |r: i32, lord: i32| -> i32 {
        let aspects = aspected_planets(chart, r);
        let mut n = [chart.sign[MERCURY_ID], chart.sign[JUPITER_ID], lord]
            .iter()
            .filter(|&&x| x == r)
            .count() as i32;
        n += [MERCURY_ID as i32, JUPITER_ID as i32, lord]
            .iter()
            .filter(|&&p| aspects.contains(&p))
            .count() as i32;
        n
    };
    let lord1 = FIXED_OWNERS[r1 as usize];
    let lord2 = FIXED_OWNERS[r2 as usize];
    let n1 = co_count(r1, lord1);
    let n2 = co_count(r2, lord2);
    if n1 > n2 {
        return Some(r1);
    }
    if n2 > n1 {
        return Some(r2);
    }
    // Rule 3: contains an exalted planet (and the other does not).
    let ex_count = |r: i32| -> i32 {
        (0..9)
            .filter(|&p| chart.sign[p] == r && HOUSE_STRENGTHS[p][r as usize] == EXALTED)
            .count() as i32
    };
    let e1 = ex_count(r1);
    let e2 = ex_count(r2);
    if e1 > 0 && e2 == 0 {
        return Some(r1);
    }
    if e2 > 0 && e1 == 0 {
        return Some(r2);
    }
    // Rule 4: lord in a sign of opposite oddity.
    let oddity =
        |r: i32, lord: i32| -> bool { is_odd_sign(r) != is_odd_sign(chart.sign[lord as usize]) };
    let o1 = oddity(r1, lord1);
    let o2 = oddity(r2, lord2);
    if o1 && !o2 {
        return Some(r1);
    }
    if o2 && !o1 {
        return Some(r2);
    }
    // Rule 5: dual > fixed > movable.
    let m1 = modality_rank(r1);
    let m2 = modality_rank(r2);
    if m1 > m2 {
        Some(r1)
    } else if m2 > m1 {
        Some(r2)
    } else {
        None
    }
}

/// `house.stronger_rasi_from_planet_positions` (Rules 1-6; Rule 6 is
/// the higher degree-in-sign of the two sign lords).
fn stronger_rasi_from(chart: &Chart, r1: i32, r2: i32) -> i32 {
    if let Some(s) = stronger_rasi_inner(chart, r1, r2) {
        return s;
    }
    let lord1 = house_owner_from(chart, r1, false);
    let lord2 = house_owner_from(chart, r2, false);
    if chart.deg[lord1 as usize] > chart.deg[lord2 as usize] {
        r1
    } else {
        r2
    }
}

/// `house._stronger_planet_new` (Rules 1-4; longitude Rule 5 lives in
/// the caller). Preserves the oracle's dead Rule-3 second branch
/// (`strength2 > strength2`, house.py:678) literally.
///
/// Parity note: the second Rule-3 branch is a self-comparison in
/// PyJHora, so it can never fire; it is kept bit-identical (rather
/// than deleted) to avoid changing the decision path. That is why
/// `clippy::eq_op` is allowed on this function only
/// (`unused_comparisons` covers rustc's separate view of the same
/// tautology). Any other clippy finding is untouched.
#[allow(unused_comparisons, clippy::eq_op)]
fn stronger_planet_new(chart: &Chart, p1: i32, p2: i32) -> Option<i32> {
    let h1 = chart.sign[p1 as usize];
    let h2 = chart.sign[p2 as usize];
    // Basic rule: node in its own sign (Aq for Rahu pair, Sc for Ketu
    // pair) while the other is elsewhere -> the other is stronger.
    let lord_house: Option<i32> = if p1 == RAHU_ID as i32 || p1 == KETU_ID as i32 {
        Some(if p1 == RAHU_ID as i32 { 10 } else { 7 })
    } else if p2 == RAHU_ID as i32 || p2 == KETU_ID as i32 {
        Some(if p2 == RAHU_ID as i32 { 10 } else { 7 })
    } else {
        None
    };
    if let Some(lh) = lord_house {
        if h1 == lh && h2 != lh {
            return Some(p2);
        }
        if h2 == lh && h1 != lh {
            return Some(p1);
        }
    }
    // Rule 1: more co-planets (ascendant sign counts, both dicta
    // include 'L' in house.py:490-491).
    let co = |h: i32| -> i32 {
        chart.sign.iter().filter(|&&s| s == h).count() as i32
            + if chart.asc_sign == h { 1 } else { 0 }
            - 1
    };
    let (c1, c2) = (co(h1), co(h2));
    if c1 > c2 {
        return Some(p1);
    }
    if c2 > c1 {
        return Some(p2);
    }
    // Rule 2: Mercury/Jupiter/dispositor conjunct or aspecting
    // (same dispositor-id quirk as stronger_rasi_inner).
    let co2 = |h: i32| -> i32 {
        let disp = FIXED_OWNERS[h as usize];
        let aspects = aspected_planets(chart, h);
        let mut n = [chart.sign[MERCURY_ID], chart.sign[JUPITER_ID], disp]
            .iter()
            .filter(|&&x| x == h)
            .count() as i32;
        n += [MERCURY_ID as i32, JUPITER_ID as i32, disp]
            .iter()
            .filter(|&&p| aspects.contains(&p))
            .count() as i32;
        n
    };
    let (n1, n2) = (co2(h1), co2(h2));
    if n1 > n2 {
        return Some(p1);
    }
    if n2 > n1 {
        return Some(p2);
    }
    // Rule 3: exalted planet stronger (second branch dead in oracle).
    if HOUSE_STRENGTHS[p1 as usize][h1 as usize] == EXALTED
        && HOUSE_STRENGTHS[p1 as usize][h1 as usize] > HOUSE_STRENGTHS[p2 as usize][h2 as usize]
    {
        return Some(p1);
    }
    if HOUSE_STRENGTHS[p2 as usize][h2 as usize] == EXALTED
        && HOUSE_STRENGTHS[p2 as usize][h2 as usize] > HOUSE_STRENGTHS[p2 as usize][h2 as usize]
    {
        return Some(p2);
    }
    // Rule 4: modality of the sign containing the planet.
    let (m1, m2) = (modality_rank(h1), modality_rank(h2));
    if m1 > m2 {
        Some(p1)
    } else if m2 > m1 {
        Some(p2)
    } else {
        None
    }
}

/// `house.stronger_planet_from_planet_positions` (with the Rule 5(a)
/// Narayana-length tiebreak when `check_during_dhasa`, else Rule 5(b)
/// higher degree-in-sign; ties go to `p2`).
fn stronger_planet_from(chart: &Chart, p1: i32, p2: i32, check_during_dhasa: bool) -> i32 {
    if p1 == p2 {
        return p1;
    }
    if let Some(sp) = stronger_planet_new(chart, p1, p2) {
        return sp;
    }
    if check_during_dhasa {
        let d1 = narayana_duration(chart, chart.sign[p1 as usize]);
        let d2 = narayana_duration(chart, chart.sign[p2 as usize]);
        if d1 > d2 {
            return p1;
        }
        if d2 > d1 {
            return p2;
        }
    }
    if chart.deg[p1 as usize] > chart.deg[p2 as usize] {
        p1
    } else {
        p2
    }
}

/// `house.house_owner_from_planet_positions`: fixed Parashari lord,
/// except Scorpio = stronger(Mars, Ketu) and Aquarius =
/// stronger(Saturn, Rahu). (`const.scorpio_owner_for_dhasa_calculations`
/// / `aquarius_...` forced-owner knobs are `None` in the oracle
/// defaults and are not modelled.)
fn house_owner_from(chart: &Chart, sign: i32, check_during_dhasa: bool) -> i32 {
    match norm12(sign) {
        7 => stronger_planet_from(chart, MARS_ID as i32, KETU_ID as i32, check_during_dhasa),
        10 => stronger_planet_from(chart, SATURN_ID as i32, RAHU_ID as i32, check_during_dhasa),
        s => FIXED_OWNERS[s as usize],
    }
}

/// `narayana._dhasa_duration`: inclusive count between sign and its
/// lord's sign (direction by even-footed parity), minus one, 0->12,
/// +1 if the lord is exalted there, -1 if debilitated. Can return 0
/// (count 2 with a debilitated lord) — preserved.
fn narayana_duration(chart: &Chart, sign: i32) -> f64 {
    let sign = norm12(sign);
    let lord = house_owner_from(chart, sign, false);
    let lord_house = chart.sign[lord as usize];
    let mut period: i32 = if is_even_footed(sign) {
        count_rasis(lord_house, sign, 1)
    } else {
        count_rasis(sign, lord_house, 1)
    };
    period -= 1;
    if period <= 0 {
        period = 12;
    }
    let strength = HOUSE_STRENGTHS[lord as usize][lord_house as usize];
    if strength == EXALTED {
        period += 1;
    } else if strength == DEBILITATED {
        period -= 1;
    }
    period as f64
}

/// `narayana._narayana_antardhasa`: seed = stronger of (lord of
/// parent's sign's house) and (lord of 7th's house) [owner checks
/// with `check_during_dhasa=True`], direction odd-forward with the
/// Saturn-in-seed / Ketu-in-parent exceptions.
fn narayana_antardhasa(chart: &Chart, parent: i32) -> Vec<i32> {
    let parent = norm12(parent);
    let lord = house_owner_from(chart, parent, true);
    let house_of_lord = chart.sign[lord as usize];
    let lord7 = house_owner_from(chart, norm12(parent + 6), true);
    let house_of_lord7 = chart.sign[lord7 as usize];
    let seed = stronger_rasi_from(chart, house_of_lord, house_of_lord7);
    let mut direction: i32 = if is_odd_sign(seed) { 1 } else { -1 };
    if chart.sign[SATURN_ID] == seed {
        direction = 1;
    }
    if chart.sign[KETU_ID] == parent {
        direction *= -1;
    }
    (0..12).map(|i| norm12(seed + direction * i)).collect()
}

/// Shared kendradi-family antardhasa (`_antardhasa(seed, p_to_h)` in
/// lagna_kendraadhi / kendradhi_rasi / karaka_kendraadhi / moola /
/// nirayana): forward if Saturn is in the seed or the seed is odd,
/// flipped if Ketu is in the seed.
fn kendradi_children(chart: &Chart, parent: i32) -> Vec<i32> {
    let parent = norm12(parent);
    let mut direction: i32 = -1;
    if chart.sign[SATURN_ID] == parent || is_odd_sign(parent) {
        direction = 1;
    }
    if chart.sign[KETU_ID] == parent {
        direction *= -1;
    }
    (0..12).map(|i| norm12(parent + direction * i)).collect()
}

/// `house.chara_karakas`: Sun..Rahu ranked by degree-in-sign
/// descending (Rahu measured as 30 - degree), stable on ties.
fn chara_karakas(chart: &Chart) -> [i32; 8] {
    let mut ranked: Vec<(i32, f64)> = (0..8i32)
        .map(|p| {
            let mut v = chart.deg[p as usize];
            if p == 7 {
                v = 30.0 - v;
            }
            (p, v)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = [0i32; 8];
    for (i, (p, _)) in ranked.iter().enumerate() {
        out[i] = *p;
    }
    out
}

/// `house.brahma`: scoring of the lords of the 6th/8th/12th from the
/// stronger of lagna/7th (nodes excluded; duplicate lords score
/// repeatedly, as in the oracle loop), top two decided by
/// `stronger_planet_from`.
fn brahma_planet(chart: &Chart) -> Result<i32, String> {
    let sp = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    let lords_raw: Vec<i32> = [5, 7, 11]
        .iter()
        .map(|&h| house_owner_from(chart, norm12(sp + h), false))
        .collect();
    let lords: Vec<i32> = lords_raw
        .into_iter()
        .filter(|&l| l != RAHU_ID as i32 && l != KETU_ID as i32)
        .collect();
    if lords.is_empty() {
        return Err("brahma: no non-node candidate lord".to_string());
    }
    // Distinct keys in first-seen order, scored per occurrence.
    let mut scores: Vec<(i32, i32)> = Vec::new();
    for &l in &lords {
        if !scores.iter().any(|&(p, _)| p == l) {
            scores.push((l, 0));
        }
    }
    for &l in &lords {
        let h = chart.sign[l as usize];
        let mut add = 0;
        if HOUSE_STRENGTHS[l as usize][h as usize] >= FRIEND {
            add += 1;
        }
        if is_odd_sign(h) {
            add += 1;
        }
        if (0..=6).any(|j| norm12(sp + j) == h) {
            add += 1;
        }
        for entry in scores.iter_mut() {
            if entry.0 == l {
                entry.1 += add;
            }
        }
    }
    scores.sort_by(|a, b| b.1.cmp(&a.1)); // stable, as Python sorted()
    scores.truncate(2);
    if scores.len() == 1 {
        Ok(scores[0].0)
    } else {
        Ok(stronger_planet_from(chart, scores[0].0, scores[1].0, false))
    }
}

// ---------------------------------------------------------------------------
// Expansion engine
// ---------------------------------------------------------------------------

/// Display rounding of returned durations, per module defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RoundMode {
    /// `round(dur, depth + 1)` (most modules with round_duration=True).
    DepthPlusOne,
    /// `round(dur, 2)` (`DHASA_DURATION_ROUNDING_TO`; drig/moola/nirayana).
    Two,
    /// `round(dur, depth)` (raashiyanka).
    Depth,
    /// Unrounded (round_duration=False modules).
    None,
}

fn rounded_duration(years: f64, depth: u32, mode: RoundMode) -> f64 {
    let ndigits: i32 = match mode {
        RoundMode::DepthPlusOne => (depth + 1) as i32,
        RoundMode::Two => 2,
        RoundMode::Depth => depth as i32,
        RoundMode::None => return years,
    };
    let factor = 10f64.powi(ndigits);
    (years * factor).round_ties_even() / factor
}

/// Lifespan cutoff flavour (moola cumulative-years, nirayana
/// start-age; everything else runs its full cycles).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Cutoff {
    None,
    Cum144,
    StartAge144,
}

#[derive(Default)]
struct ExpandState {
    cum_years: f64,
    stop: bool,
}

struct Frame {
    jd_ut: f64,
    tz_hours: f64,
    year_days: f64,
    depth: u32,
    mode: RoundMode,
    cutoff: Cutoff,
}

impl Frame {
    fn new(
        jd_ut: f64,
        tz_hours: f64,
        year_days: f64,
        depth: u32,
        mode: RoundMode,
        cutoff: Cutoff,
    ) -> Frame {
        Frame {
            jd_ut,
            tz_hours,
            year_days,
            depth,
            mode,
            cutoff,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn expand<F: Fn(&[i32], f64) -> Vec<(i32, f64)>>(
        &self,
        rows: &mut Vec<DashaRow>,
        state: &mut ExpandState,
        cursor_jd: f64,
        stack: &mut Vec<i32>,
        years: f64,
        level: u32,
        children: &F,
    ) -> f64 {
        if level == self.depth {
            rows.push(DashaRow {
                lords: stack.iter().map(|&s| sign_code(s)).collect(),
                start: jd_ut_to_local_tuple(cursor_jd, self.tz_hours),
                duration_years: Some(rounded_duration(years, self.depth, self.mode)),
            });
            match self.cutoff {
                Cutoff::Cum144 => {
                    state.cum_years += years;
                    if state.cum_years >= HUMAN_LIFE_SPAN_NARAYANA {
                        state.stop = true;
                    }
                }
                Cutoff::StartAge144 => {
                    if (cursor_jd - self.jd_ut) / self.year_days >= HUMAN_LIFE_SPAN_NARAYANA {
                        state.stop = true;
                    }
                }
                Cutoff::None => {}
            }
            return cursor_jd + years * self.year_days;
        }
        let childs = children(stack, years);
        let mut cursor = cursor_jd;
        for (sign, child_years) in childs {
            if state.stop {
                break;
            }
            stack.push(sign);
            cursor = self.expand(rows, state, cursor, stack, child_years, level + 1, children);
            stack.pop();
        }
        cursor
    }

    fn run_mds<F: Fn(&[i32], f64) -> Vec<(i32, f64)>>(
        &self,
        mds: &[(i32, f64)],
        children: &F,
    ) -> Vec<DashaRow> {
        let mut rows: Vec<DashaRow> = Vec::new();
        let mut state = ExpandState::default();
        let mut cursor = self.jd_ut;
        for &(sign, years) in mds {
            if state.stop {
                break;
            }
            let mut stack = vec![sign];
            cursor = self.expand(
                &mut rows, &mut state, cursor, &mut stack, years, 1, children,
            );
        }
        rows
    }
}

/// Equal-split children closure helper: order from `order_fn(parent)`,
/// each `parent_years / 12`.
fn equal_children<F: Fn(i32) -> Vec<i32>>(order_fn: F) -> impl Fn(&[i32], f64) -> Vec<(i32, f64)> {
    move |stack: &[i32], years: f64| {
        let parent = *stack.last().unwrap_or(&0);
        order_fn(parent)
            .into_iter()
            .map(|s| (s, years / 12.0))
            .collect()
    }
}

fn forward12(parent: i32) -> Vec<i32> {
    (0..12).map(|i| norm12(parent + i)).collect()
}
fn backward12(parent: i32) -> Vec<i32> {
    (0..12).map(|i| norm12(parent - i)).collect()
}
fn rotate_from(order: &[i32], start: i32) -> Vec<i32> {
    match order.iter().position(|&x| x == start) {
        Some(idx) => order[idx..]
            .iter()
            .chain(order[..idx].iter())
            .copied()
            .collect(),
        None => order.to_vec(),
    }
}

// ---------------------------------------------------------------------------
// Narayana progression tables (const.py:587-625)
// ---------------------------------------------------------------------------

const NARAYANA_NORMAL: [[i32; 12]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    [1, 8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6],
    [2, 10, 6, 5, 1, 9, 8, 4, 0, 11, 7, 3],
    [3, 2, 1, 0, 11, 10, 9, 8, 7, 6, 5, 4],
    [4, 9, 2, 7, 0, 5, 10, 3, 8, 1, 6, 11],
    [5, 9, 1, 2, 6, 10, 11, 3, 7, 8, 0, 4],
    [6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5],
    [7, 2, 9, 4, 11, 6, 1, 8, 3, 10, 5, 0],
    [8, 4, 0, 11, 7, 3, 2, 10, 6, 5, 1, 9],
    [9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 11, 10],
    [10, 3, 8, 1, 6, 11, 4, 9, 2, 7, 0, 5],
    [11, 3, 7, 8, 0, 4, 5, 9, 1, 2, 6, 10],
];
const NARAYANA_SATURN_EXC: [[i32; 12]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0],
    [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1],
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2],
    [4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3],
    [5, 6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4],
    [6, 7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5],
    [7, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6],
    [8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7],
    [9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8],
    [10, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
    [11, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
];
const NARAYANA_KETU_EXC: [[i32; 12]; 12] = [
    [0, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1],
    [1, 6, 11, 4, 9, 2, 7, 0, 5, 10, 3, 8],
    [2, 6, 10, 11, 3, 7, 8, 0, 4, 5, 9, 1],
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 0, 1, 2],
    [4, 11, 6, 1, 8, 3, 10, 5, 0, 7, 2, 9],
    [5, 1, 9, 8, 4, 0, 11, 7, 3, 2, 10, 6],
    [6, 5, 4, 3, 2, 1, 0, 11, 10, 9, 8, 7],
    [7, 0, 5, 10, 3, 8, 1, 6, 11, 4, 9, 2],
    [8, 0, 4, 5, 9, 1, 2, 6, 10, 11, 3, 7],
    [9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7, 8],
    [10, 5, 0, 7, 2, 9, 4, 11, 6, 1, 8, 3],
    [11, 7, 3, 2, 10, 6, 5, 1, 9, 8, 4, 0],
];

fn narayana_progression(chart: &Chart, seed: i32) -> Vec<i32> {
    let seed = norm12(seed);
    let table = if chart.sign[KETU_ID] == seed {
        &NARAYANA_KETU_EXC[seed as usize]
    } else if chart.sign[SATURN_ID] == seed {
        &NARAYANA_SATURN_EXC[seed as usize]
    } else {
        &NARAYANA_NORMAL[seed as usize]
    };
    table.to_vec()
}

/// Narayana two-cycle MD list (cycle 2 = 12 - cycle 1 clamped at 0,
/// zero-duration MDs included), as `_narayana_dhasa_calculation`.
fn two_cycle_mds(chart: &Chart, progression: &[i32]) -> Vec<(i32, f64)> {
    let first: Vec<f64> = progression
        .iter()
        .map(|&s| narayana_duration(chart, s))
        .collect();
    let mut mds: Vec<(i32, f64)> = progression
        .iter()
        .copied()
        .zip(first.iter().copied())
        .collect();
    for (i, &s) in progression.iter().enumerate() {
        mds.push((s, (12.0 - first[i]).max(0.0)));
    }
    mds
}

/// Narayana core shared by narayana (seed = stronger lagna/7th) and
/// lagnamsaka (seed = D9 lagna sign).
fn narayana_core(
    chart: &Chart,
    seed: i32,
    jd_ut: f64,
    tz_hours: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    let prog = narayana_progression(chart, seed);
    let mds = two_cycle_mds(chart, &prog);
    let frame = Frame::new(
        jd_ut,
        tz_hours,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| narayana_antardhasa(chart, parent));
    frame.run_mds(&mds, &children)
}

/// Kendradi-family two-cycle core (lagna_kendradi / kendradi_rasi /
/// karaka_kendraadhi differ only in the seed sign).
fn kendradi_core(
    chart: &Chart,
    seed: i32,
    jd_ut: f64,
    tz_hours: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    let seed = norm12(seed);
    let direction: i32 = if chart.sign[SATURN_ID] == seed {
        1
    } else if chart.sign[KETU_ID] == seed {
        -1
    } else if is_odd_sign(seed) {
        1
    } else {
        -1
    };
    let prog: Vec<i32> = KENDRA_OFFSETS
        .iter()
        .map(|&off| norm12(seed + direction * off))
        .collect();
    let mds = two_cycle_mds(chart, &prog);
    let frame = Frame::new(
        jd_ut,
        tz_hours,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| kendradi_children(chart, parent));
    frame.run_mds(&mds, &children)
}

/// Mandooka KN-Rao duration (`mandooka._dhasa_duration_kn_rao`,
/// mandooka.py:56-71): fixed Parashari lord; own sign 12, lord in
/// 7th 10 (overrides, applied after the count), else inclusive
/// parity count (even signs backward, odd forward) returned
/// *literally* — a count of 0 (lord one sign behind an odd sign /
/// one ahead of an even sign) is a zero-year dasha, so the next MD
/// starts at the same instant. Do not map 0 to 12 here.
fn mandooka_kn_duration(chart: &Chart, sign: i32) -> f64 {
    let sign = norm12(sign);
    let lord = FIXED_OWNERS[sign as usize];
    let lord_sign = chart.sign[lord as usize];
    let mut dur: i32 = if is_even_sign(sign) {
        (sign - lord_sign + 1).rem_euclid(12)
    } else {
        (lord_sign - sign + 1).rem_euclid(12)
    };
    if lord_sign == sign {
        dur = 12;
    }
    if lord_sign == norm12(sign + 6) {
        dur = 10;
    }
    dur as f64
}

/// Raashiyanka method-1 duration (`raashiyanka._dhasa_duration_mandooka_kn_rao`,
/// raashiyanka.py:77-90): same parity count and overrides, but the
/// module maps a 0 count to 12 (`return dhasa_duration or 12`).
/// Kept separate from [`mandooka_kn_duration`], whose Python
/// counterpart returns the literal 0.
fn raashiyanka_duration(chart: &Chart, sign: i32) -> f64 {
    let dur = mandooka_kn_duration(chart, sign);
    if dur == 0.0 {
        12.0
    } else {
        dur
    }
}

// ---------------------------------------------------------------------------
// Per-system ports
// ---------------------------------------------------------------------------

fn sys_narayana(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    let seed = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    narayana_core(chart, seed, jd_ut, tz, year_days, depth)
}

fn sys_lagnamsaka(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // Seed = Navamsa lagna sign (traditional D9 of the ascendant).
    let seed = varga_sign(chart.asc_lon, 9).0 as i32;
    narayana_core(chart, seed, jd_ut, tz, year_days, depth)
}

fn sys_lagna_kendradi(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    let seed = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    kendradi_core(chart, seed, jd_ut, tz, year_days, depth)
}

fn sys_karaka_kendraadhi(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    let ak = chara_karakas(chart)[0];
    let ak_sign = chart.sign[ak as usize];
    let seed = stronger_rasi_from(chart, ak_sign, norm12(ak_sign + 6));
    kendradi_core(chart, seed, jd_ut, tz, year_days, depth)
}

fn sys_sudasa(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // Sree Lagna from Moon + ascendant longitudes
    // (`drik.sree_lagna_from_moon_asc_longitudes`): asc + (moon
    // remainder in its nakshatra) * 27.
    let one_star = 360.0 / 27.0;
    let moon_lon = chart.lon[MOON_ID];
    let remainder = moon_lon % one_star;
    let sree_long = (chart.asc_lon + remainder * 27.0).rem_euclid(360.0);
    let (sl_idx, sl_deg) = sign_of_longitude(sree_long);
    let sl_sign = sl_idx as i32;
    let sl_frac_left = (30.0 - sl_deg) / 30.0;

    let mut direction: i32 = if is_odd_sign(sl_sign) { 1 } else { -1 };
    if chart.sign[SATURN_ID] == sl_sign {
        direction = 1;
    } else if chart.sign[KETU_ID] == sl_sign {
        direction *= -1;
    }
    let prog: Vec<i32> = KENDRA_OFFSETS
        .iter()
        .map(|&off| norm12(sl_sign + direction * off))
        .collect();

    let mut mds: Vec<(i32, f64)> = Vec::new();
    let mut cycle1: Vec<f64> = Vec::new();
    for (idx, &md) in prog.iter().enumerate() {
        let mut years = narayana_duration(chart, md);
        if idx == 0 {
            years *= sl_frac_left;
        }
        cycle1.push(years);
        mds.push((md, years));
    }
    // Second cycle (sudasa.py:198-219): basis by depth, skip <= 0.
    let depth_divisor = 12f64.powi(depth as i32 - 1);
    for (c, &md) in prog.iter().enumerate() {
        let basis = if depth == 1 {
            if c == 0 {
                narayana_duration(chart, md)
            } else {
                cycle1[c]
            }
        } else if c == 0 {
            narayana_duration(chart, md) / depth_divisor
        } else {
            cycle1[c] / depth_divisor
        };
        let md2 = 12.0 - basis;
        if md2 > 0.0 {
            mds.push((md, md2));
        }
    }

    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    // Antardhasa option 2 (get_dhasa_bhukthi default): seed on the
    // stronger of parent/7th; even seed counts forward, odd backward.
    let children = equal_children(|parent| {
        let seed = stronger_rasi_from(chart, parent, norm12(parent + 6));
        let dirn: i32 = if is_even_sign(seed) { 1 } else { -1 };
        (0..12).map(|i| norm12(seed + dirn * i)).collect()
    });
    frame.run_mds(&mds, &children)
}

fn drig_paper_order(chart: &Chart, anchor: i32) -> Vec<i32> {
    // `_paper_order_aspected_three` (drig.py:299-352).
    let anchor = norm12(anchor);
    let mut cand = raasi_drishti(anchor);
    // Dedup preserving order (oracle raises unless exactly 3, which
    // holds for every anchor by construction of the drishti table).
    let mut uniq: Vec<i32> = Vec::new();
    for x in cand.drain(..) {
        let x = norm12(x);
        if !uniq.contains(&x) {
            uniq.push(x);
        }
    }
    let zodiacal = is_fixed_sign(anchor) || (is_dual(anchor) && is_odd_sign(anchor));
    let dist = |t: i32| -> i32 {
        let d = if zodiacal {
            norm12(t - anchor)
        } else {
            norm12(anchor - t)
        };
        if d == 0 {
            12
        } else {
            d
        }
    };
    uniq.sort_by_key(|&t| dist(t)); // stable sort
    let anchor_lord = house_owner_from(chart, anchor, true);
    let mut out: Vec<i32> = Vec::new();
    let mut i = 0usize;
    while i < uniq.len() {
        let d0 = dist(uniq[i]);
        let mut group = vec![uniq[i]];
        let mut j = i + 1;
        while j < uniq.len() && dist(uniq[j]) == d0 {
            group.push(uniq[j]);
            j += 1;
        }
        if group.len() == 1 {
            out.extend(group);
        } else {
            let mut pref: Option<i32> = None;
            if let Some(&last) = out.last() {
                let prev_lord = house_owner_from(chart, last, true);
                pref = group
                    .iter()
                    .copied()
                    .find(|&g| house_owner_from(chart, g, true) == prev_lord);
            }
            if pref.is_none() {
                pref = group
                    .iter()
                    .copied()
                    .find(|&g| house_owner_from(chart, g, true) == anchor_lord);
            }
            match pref {
                Some(p) => {
                    out.push(p);
                    out.extend(group.iter().copied().filter(|&g| g != p));
                }
                None => out.extend(group),
            }
        }
        i = j;
    }
    out
}

fn drig_paper_children(chart: &Chart, parent: i32) -> Vec<i32> {
    // `_paper_antardhasa_order` (drig.py:411-429).
    let parent = norm12(parent);
    let seed = stronger_rasi_from(chart, parent, norm12(parent + 6));
    let direction: i32 = if is_odd_sign(parent) { 1 } else { -1 };
    if is_movable(parent) {
        (0..12).map(|i| norm12(seed + direction * i)).collect()
    } else if is_fixed_sign(parent) {
        (0..12).map(|i| norm12(seed + 5 * direction * i)).collect()
    } else {
        let mut seq = Vec::with_capacity(12);
        for base in [seed, norm12(seed + 4), norm12(seed + 8)] {
            for i in 0..4 {
                seq.push(norm12(base + 3 * direction * i));
            }
        }
        seq
    }
}

fn sys_drig(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // PVR-paper method (DRIG_TYPE_DEFAULT; the service registry tries
    // `get_dhasa_antardhasa` first, which is this method).
    let mut md_seq: Vec<i32> = Vec::with_capacity(12);
    for offset in [8, 9, 10] {
        // const.HOUSE_9 / HOUSE_10 / HOUSE_11
        let anchor = norm12(chart.asc_sign + offset);
        md_seq.push(anchor);
        md_seq.extend(drig_paper_order(chart, anchor));
    }
    let mds: Vec<(i32, f64)> = md_seq.iter().map(|&s| (s, modality_years(s))).collect();
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::Two, Cutoff::None);
    let children = equal_children(|parent| drig_paper_children(chart, parent));
    frame.run_mds(&mds, &children)
}

fn sys_shoola(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // get_dhasa_bhukthi defaults: house_index=1,
    // antardhasa_seed_option=2 (stronger of parent/7th), single
    // 12x9-year cycle, durations unrounded.
    let seed = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    let mds: Vec<(i32, f64)> = (0..12).map(|i| (norm12(seed + i), 9.0)).collect();
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = equal_children(|parent| {
        let s = stronger_rasi_from(chart, parent, norm12(parent + 6));
        forward12(s)
    });
    frame.run_mds(&mds, &children)
}

/// Shared seed/progression/durations for niryaana and nirayana:
/// seed = stronger(2nd, 8th from lagna); forward if seed odd;
/// 7/8/9-year MDs; second-cycle basis rule shared by both modules.
fn shoola79_mds(
    chart: &Chart,
    depth: u32,
    cycle2_round2: bool,
    cycle2_include_zero: bool,
) -> Vec<(i32, f64)> {
    let second = norm12(chart.asc_sign + 1); // (asc + 2 - 1) % 12
    let eighth = norm12(chart.asc_sign + 7); // (asc + 8 - 1) % 12
    let seed = stronger_rasi_from(chart, second, eighth);
    let direction: i32 = if is_even_sign(seed) { -1 } else { 1 };
    let prog: Vec<i32> = (0..12).map(|k| norm12(seed + direction * k)).collect();
    let mut mds: Vec<(i32, f64)> = Vec::new();
    let mut basis: Vec<f64> = Vec::new();
    for &md in &prog {
        let years = modality_years(md);
        basis.push(if depth == 1 { years } else { years / 12.0 });
        mds.push((md, years));
    }
    for (idx, &md) in prog.iter().enumerate() {
        let mut md2 = 12.0 - basis[idx];
        if cycle2_round2 {
            let f = 100.0;
            md2 = (md2 * f).round_ties_even() / f;
        }
        if md2 <= 0.0 {
            if cycle2_include_zero {
                mds.push((md, 0.0));
            }
            continue;
        }
        mds.push((md, md2));
    }
    mds
}

fn sys_niryaana(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // niryaana.py: Narayana antardhasa children, true-sidereal year,
    // durations rounded to depth+1, second cycle rounds md2 to 2
    // digits and includes zero MDs, no lifespan cutoff in code.
    let mds = shoola79_mds(chart, depth, true, true);
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| narayana_antardhasa(chart, parent));
    frame.run_mds(&mds, &children)
}

fn sys_nirayana(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // nirayana.py: same 7/8/9 skeleton, kendradi-style children,
    // mean sidereal year (passed in as SIDEREAL_YEAR_DAYS), durations
    // rounded to 2 digits, second cycle skips md2 <= 0 (after its
    // round-to-2), lifespan stop on first leaf starting at age >= 144.
    let mds = shoola79_mds(chart, depth, true, false);
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::Two,
        Cutoff::StartAge144,
    );
    let children = equal_children(|parent| kendradi_children(chart, parent));
    frame.run_mds(&mds, &children)
}

fn sys_chara(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // CHARA_TYPE_DEFAULT = KN_RAO: seed lagna, reversed when the 9th
    // from lagna is even-footed; Narayana-formula durations (KN-Rao
    // duration == narayana._dhasa_duration); KN-Rao antardhasa order.
    let asc = chart.asc_sign;
    let ninth = norm12(asc + 8);
    let prog: Vec<i32> = if is_even_footed(ninth) {
        (0..12).map(|h| norm12(asc + 12 - h)).collect()
    } else {
        (0..12).map(|h| norm12(asc + h)).collect()
    };
    let mds: Vec<(i32, f64)> = prog
        .iter()
        .map(|&s| (s, narayana_duration(chart, s)))
        .collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| {
        // _antardhasa_order_knrao: forward set starts at parent+1,
        // the rest backward from parent-1 (parent sign lands last).
        if matches!(norm12(parent), 0 | 4 | 5 | 6 | 10 | 11) {
            (0..12).map(|h| norm12(parent + 1 + h)).collect()
        } else {
            (0..12).map(|h| norm12(parent - 1 - h)).collect()
        }
    });
    frame.run_mds(&mds, &children)
}

fn sys_brahma(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let brahma = brahma_planet(chart)?;
    let seed = chart.sign[brahma as usize];
    let prog: Vec<i32> = if is_even_sign(seed) {
        (0..12).map(|h| norm12(seed + 6 - h)).collect()
    } else {
        (0..12).map(|h| norm12(seed + h)).collect()
    };
    // brahma._dhasa_duration: count from sign to lord-of-6th's sign
    // (direction by even parity of the *sign*), minus 1; own-sign 0;
    // debilitated -1, exalted +1 (no <=0 -> 12 rescue; 0 is legal and
    // negative values are preserved as in the oracle).
    let duration = |sign: i32| -> f64 {
        let lord6 = house_owner_from(chart, norm12(sign + 5), false);
        let lord_house = chart.sign[lord6 as usize];
        let mut dd: i32 = if is_even_sign(sign) {
            (sign + 13 - lord_house).rem_euclid(12)
        } else {
            (lord_house + 13 - sign).rem_euclid(12)
        };
        dd -= 1;
        if lord_house == sign {
            dd = 0;
        } else if HOUSE_STRENGTHS[lord6 as usize][lord_house as usize] == DEBILITATED {
            dd -= 1;
        } else if HOUSE_STRENGTHS[lord6 as usize][lord_house as usize] == EXALTED {
            dd += 1;
        }
        dd as f64
    };
    let mds: Vec<(i32, f64)> = prog.iter().map(|&s| (s, duration(s))).collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(forward12);
    Ok(frame.run_mds(&mds, &children))
}

fn sys_sthira(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let brahma = brahma_planet(chart)?;
    let seed = chart.sign[brahma as usize];
    let mds: Vec<(i32, f64)> = (0..12)
        .map(|h| {
            let s = norm12(seed + h);
            (s, modality_years(s))
        })
        .collect();
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = equal_children(forward12);
    Ok(frame.run_mds(&mds, &children))
}

fn sys_trikona(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    let asc = chart.asc_sign;
    let trikonas = [asc, norm12(asc + 4), norm12(asc + 8)];
    let ds1 = stronger_rasi_from(chart, trikonas[0], trikonas[1]);
    let seed = stronger_rasi_from(chart, ds1, trikonas[2]);
    let prog: Vec<i32> = if is_even_sign(seed) {
        backward12(seed)
    } else {
        forward12(seed)
    };
    let mds: Vec<(i32, f64)> = prog
        .iter()
        .map(|&s| (s, narayana_duration(chart, s)))
        .collect();
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = equal_children(|parent| {
        if is_even_sign(parent) {
            backward12(parent)
        } else {
            forward12(parent)
        }
    });
    frame.run_mds(&mds, &children)
}

fn sys_yogardha(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    let seed = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    let l1: Vec<i32> = if is_even_sign(seed) {
        backward12(seed)
    } else {
        forward12(seed)
    };
    // chara._dhasa_duration = KN-Rao duration == narayana_duration;
    // sthira duration = modality years; MD years = their average.
    let mds: Vec<(i32, f64)> = l1
        .iter()
        .map(|&s| (s, 0.5 * (narayana_duration(chart, s) + modality_years(s))))
        .collect();
    // Global per-level sequences: chara._antardhasa(seq) with its
    // PVN_RAO default rotates the sequence left by one (yogardha.py:99-101).
    let mut levels: Vec<Vec<i32>> = Vec::new();
    if depth >= 1 {
        levels.push(l1);
        for _lvl in 2..=depth {
            let prev = levels.last().unwrap().clone();
            let mut rot = prev[1..].to_vec();
            rot.push(prev[0]);
            levels.push(rot);
        }
    }
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = |stack: &[i32], years: f64| -> Vec<(i32, f64)> {
        let child_level = stack.len() + 1; // 1-based level of the children
        match levels.get(child_level - 1) {
            Some(seq) => seq.iter().map(|&s| (s, years / 12.0)).collect(),
            None => Vec::new(),
        }
    };
    frame.run_mds(&mds, &children)
}

/// Global Mandooka order table (`mandooka.dhasa_order`):
/// seed -> [forward-indexed (odd seed), even-seed list].
const MANDOOKA_ORDER: [[[i32; 12]; 2]; 12] = [
    [
        [0, 3, 6, 9, 2, 5, 8, 11, 1, 4, 7, 10],
        [0, 9, 6, 3, 2, 11, 8, 5, 1, 10, 7, 4],
    ],
    [
        [1, 4, 7, 10, 0, 3, 6, 9, 2, 5, 8, 11],
        [1, 10, 7, 4, 0, 9, 6, 3, 2, 11, 8, 5],
    ],
    [
        [2, 5, 8, 11, 1, 4, 7, 10, 0, 3, 6, 9],
        [2, 11, 8, 5, 1, 10, 7, 4, 0, 9, 6, 3],
    ],
    [
        [3, 6, 9, 0, 2, 5, 8, 11, 1, 4, 7, 10],
        [3, 0, 9, 6, 2, 11, 8, 5, 1, 10, 7, 4],
    ],
    [
        [4, 7, 10, 1, 0, 3, 6, 9, 2, 5, 8, 11],
        [4, 1, 10, 7, 0, 9, 6, 3, 2, 11, 8, 5],
    ],
    [
        [5, 8, 11, 2, 1, 4, 7, 10, 0, 3, 6, 9],
        [5, 2, 11, 8, 1, 10, 7, 4, 0, 9, 6, 3],
    ],
    [
        [6, 9, 0, 3, 2, 5, 8, 11, 1, 4, 7, 10],
        [6, 3, 0, 9, 2, 11, 8, 5, 1, 10, 7, 4],
    ],
    [
        [7, 10, 1, 4, 0, 3, 6, 9, 2, 5, 8, 11],
        [7, 4, 1, 10, 0, 9, 6, 3, 2, 11, 8, 5],
    ],
    [
        [8, 11, 2, 5, 1, 4, 7, 10, 0, 3, 6, 9],
        [8, 5, 2, 11, 1, 10, 7, 4, 0, 9, 6, 3],
    ],
    [
        [9, 0, 3, 6, 2, 5, 8, 11, 1, 4, 7, 10],
        [9, 6, 3, 0, 2, 11, 8, 5, 1, 10, 7, 4],
    ],
    [
        [10, 1, 4, 7, 0, 3, 6, 9, 2, 5, 8, 11],
        [10, 7, 4, 1, 0, 9, 6, 3, 2, 11, 8, 5],
    ],
    [
        [11, 2, 5, 8, 1, 4, 7, 10, 0, 3, 6, 9],
        [11, 8, 5, 2, 1, 10, 7, 4, 0, 9, 6, 3],
    ],
];

fn sys_mandooka(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // KN-Rao default (MANDOOKA_TYPE_DEFAULT = KN_RAO = 2). Zero-year
    // MDs are legal here (see mandooka_kn_duration): run_mds walks
    // the fixed lord sequence, so a zero MD emits its rows (all at
    // one instant, children zero-length too) and the cursor simply
    // does not advance — no time-based loop, hence no hang.
    let seed = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    let dir_idx = if is_even_sign(seed) { 1 } else { 0 };
    let prog: Vec<i32> = MANDOOKA_ORDER[seed as usize][dir_idx].to_vec();
    let mds: Vec<(i32, f64)> = prog
        .iter()
        .map(|&s| (s, mandooka_kn_duration(chart, s)))
        .collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| rotate_from(&prog, parent));
    frame.run_mds(&mds, &children)
}

fn sys_sandhya(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    let mds: Vec<(i32, f64)> = (0..12)
        .map(|h| (norm12(chart.asc_sign + h), 10.0))
        .collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(forward12);
    frame.run_mds(&mds, &children)
}

fn sys_tara_lagna(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // Seed = lagna sign + twelfth-of-current-nakshatra of the Moon.
    let one_star = 360.0 / 27.0;
    let moon_lon = chart.lon[MOON_ID];
    let nak_idx = (moon_lon / one_star).floor() as i32;
    let inside = moon_lon - nak_idx as f64 * one_star;
    let which12 = (inside / (one_star / 12.0)).floor() as i32;
    let seed = norm12(chart.asc_sign + which12);
    let prog: Vec<i32> = if is_even_sign(seed) {
        backward12(seed)
    } else {
        forward12(seed)
    };
    let mds: Vec<(i32, f64)> = prog.iter().map(|&s| (s, 9.0)).collect();
    // Children at every level follow the Atma Karaka's sign:
    // forward, reversed (backward from AK) if AK sign in {1,5,7,10}.
    let ak = chara_karakas(chart)[0];
    let akh = chart.sign[ak as usize];
    let ak_seq: Vec<i32> = if matches!(akh, 1 | 5 | 7 | 10) {
        backward12(akh)
    } else {
        forward12(akh)
    };
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = equal_children(move |_parent| ak_seq.clone());
    frame.run_mds(&mds, &children)
}

fn sys_navamsa(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    const ADHIPATI: [i32; 12] = [0, 4, 6, 10, 0, 4, 6, 10, 0, 4, 6, 10];
    const ANTARDHASA_SEED: [i32; 12] = [6, 0, 8, 10, 4, 8, 6, 0, 8, 10, 4, 8];
    let nav_lagna = varga_sign(chart.asc_lon, 9).0 as i32;
    let seed = ADHIPATI[nav_lagna as usize];
    let prog: Vec<i32> = if is_even_sign(seed) {
        (0..12).map(|h| norm12(seed + 6 - h)).collect()
    } else {
        forward12(seed)
    };
    let mds: Vec<(i32, f64)> = prog.iter().map(|&s| (s, 9.0)).collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| forward12(ANTARDHASA_SEED[norm12(parent) as usize]));
    frame.run_mds(&mds, &children)
}

fn sys_raashiyanka(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    // Method 1 (Venkateshvara): seed = D9 sign of the D1 lagna lord
    // (fixed Parashari lord), progression forward.
    let lord_asc = FIXED_OWNERS[chart.asc_sign as usize];
    let seed = varga_sign(chart.lon[lord_asc as usize], 9).0 as i32;
    let prog: Vec<i32> = forward12(seed);
    let mds: Vec<(i32, f64)> = prog
        .iter()
        .map(|&s| (s, raashiyanka_duration(chart, s)))
        .collect();
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::Depth, Cutoff::None);
    let children = equal_children(|parent| rotate_from(&prog, parent));
    frame.run_mds(&mds, &children)
}

fn sys_chathurvidha(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    // Method 1 (Lagna Uttara, the module default): seed = lagna.
    // Top total is 78 years distributed 1..12 by progression
    // position; every deeper level re-derives weights 1..12 from its
    // own parent sign and splits proportionally (weights / 78).
    let seed = chart.asc_sign;
    let mds: Vec<(i32, f64)> = (0..12)
        .map(|h| (norm12(seed + h), (h + 1) as f64))
        .collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = |stack: &[i32], years: f64| -> Vec<(i32, f64)> {
        let parent = *stack.last().unwrap_or(&0);
        (0..12)
            .map(|h| (norm12(parent + h), years * (h + 1) as f64 / 78.0))
            .collect()
    };
    frame.run_mds(&mds, &children)
}

fn sys_moola(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // moola.py (registry "moola_rasi"): lagna-kendradi seed/direction/
    // progression/durations/antardhasa, but durations rounded to 2
    // digits, cycle-2 MDs with md2 <= 0 skipped, and a 144-year
    // cumulative cutoff checked after each emitted leaf.
    let seed = stronger_rasi_from(chart, chart.asc_sign, norm12(chart.asc_sign + 6));
    let direction: i32 = if chart.sign[SATURN_ID] == seed {
        1
    } else if chart.sign[KETU_ID] == seed {
        -1
    } else if is_odd_sign(seed) {
        1
    } else {
        -1
    };
    let prog: Vec<i32> = KENDRA_OFFSETS
        .iter()
        .map(|&off| norm12(seed + direction * off))
        .collect();
    let mut mds: Vec<(i32, f64)> = Vec::new();
    for &s in &prog {
        mds.push((s, narayana_duration(chart, s)));
    }
    for &s in &prog {
        let md2 = 12.0 - narayana_duration(chart, s);
        if md2 > 0.0 {
            mds.push((s, md2));
        }
    }
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::Two, Cutoff::Cum144);
    let children = equal_children(|parent| kendradi_children(chart, parent));
    frame.run_mds(&mds, &children)
}

// --- Varnada & Chakra (place-aware; see rasi_dasha_rows_at_place) -----------

/// Varnada dasha (`varnada.py:get_dhasa_antardhasa`, defaults:
/// `divisional_chart_factor=1`, `varnada_method=None` → BV Raman,
/// `round_duration=False`):
///
/// * seed = stronger of Lagna sign and Hora Lagna sign
///   (`house.stronger_rasi_from_planet_positions`, varnada.py:91);
/// * Hora Lagna = `jyotish_longevity::hora_lagna_deg` — the port of
///   `drik.hora_lagna` = `special_ascendant(lagna_rate_factor=0.5)`
///   (Sun longitude at birth + 0.5° per minute since that local
///   date's sunrise, sunrise from the panchanga geometric solver);
/// * V1 Varnada Lagna sign = `jyotish_chart::varnada_lagna_longitudes`
///   [0] (BV Raman, `charts._varnada_lagna_bv_raman`), fed with the
///   Lagna and Hora Lagna full longitudes exactly as Python feeds
///   `charts.get_chart_element_longitude(..., "V1")`;
/// * MD order forward from the seed, backward when the seed is in
///   `const.even_signs` (odd indices); MD years =
///   `(md_lord - varnada_lagna_sign) % 12` (0..11, zero legal);
/// * children always forward from the parent, equal /12 splits,
///   single cycle, durations unrounded.
fn sys_varnada<E: Ephemeris>(
    eph: &E,
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    lat: f64,
    lon: f64,
    year_days: f64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let hora_lon = jyotish_longevity::hora_lagna_deg(eph, jd_ut, tz, lat, lon)?;
    let hora_sign = sign_of_longitude(hora_lon).0 as i32;
    let varnada_sign = jyotish_chart::varnada_lagna_longitudes(chart.asc_lon, hora_lon)[0].1 as i32;
    let seed = stronger_rasi_from(chart, chart.asc_sign, hora_sign);
    let prog: Vec<i32> = if is_even_sign(seed) {
        backward12(seed)
    } else {
        forward12(seed)
    };
    let mds: Vec<(i32, f64)> = prog
        .iter()
        .map(|&s| (s, norm12(s - varnada_sign) as f64))
        .collect();
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = equal_children(forward12);
    Ok(frame.run_mds(&mds, &children))
}

/// Local time-of-day (fractional hours, 0..24) of a UT JD at `tz`.
fn local_time_of_day(jd_ut_event: f64, tz: f64) -> f64 {
    jd_ut_to_local_tuple(jd_ut_event, tz).3
}

/// Chakra seed (`chakra.py:_dhasa_seed`, lines 34-72), ported branch
/// for branch. Python passes a *local* JD and reads local float-hour
/// times-of-day from `drik.sunrise(...)[0]` / `drik.sunset(...)[0]`
/// for the previous, current and next local dates
/// (`sunset(jd-1)`, `sunset(jd)`, `sunrise(jd)`, `24 + sunrise(jd+1)`)
/// plus the birth local time-of-day. Here the same four events are
/// obtained from `jyotish_panchanga::{sunrise,sunset}_jd_ut` at
/// `jd_ut - 1.0`, `jd_ut`, `jd_ut + 1.0` (a ±1.0 shift on the UT JD
/// is the same one-civil-day shift as Python’s ±1 on the local JD,
/// at constant tz) and converted back to local times-of-day with
/// `jd_ut_to_local_tuple`. The interval arithmetic — including the
/// negative `yday_night_start` and the `24 +` tomorrow-sunrise
/// continuity term — is replicated literally, as is the
/// lagna-sign fallback for exact boundary cases. (Python’s
/// `rise_local_time` is measured from local midnight without
/// clock-wrapping; the panchanga solver returns the event of the
/// local date containing the query JD, so the two agree except in
/// polar/date-line extremes where Python can return hours ≥24 or
/// <0 — here the clock hour 0..24 is used.)
fn chakra_seed<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz: f64,
    lat: f64,
    lon: f64,
    lagna_house: i32,
    lagna_lord_house: i32,
) -> Result<i32, String> {
    let previous_day_sunset_time = local_time_of_day(
        jyotish_panchanga::sunset_jd_ut(eph, jd_ut - 1.0, lat, lon, tz)?,
        tz,
    );
    let today_sunset_time = local_time_of_day(
        jyotish_panchanga::sunset_jd_ut(eph, jd_ut, lat, lon, tz)?,
        tz,
    );
    let today_sunrise_time = local_time_of_day(
        jyotish_panchanga::sunrise_jd_ut(eph, jd_ut, lat, lon, tz)?,
        tz,
    );
    let tomorrow_sunrise_time = 24.0
        + local_time_of_day(
            jyotish_panchanga::sunrise_jd_ut(eph, jd_ut + 1.0, lat, lon, tz)?,
            tz,
        );
    let birth_time = jd_ut_to_local_tuple(jd_ut, tz).3;

    // `df` is computed by the oracle but never used (the day/dusk
    // boundaries below use nf1); kept for parity of the arithmetic.
    let _df = (today_sunset_time - today_sunrise_time).abs() / 6.0;
    let nf1 = (today_sunrise_time - previous_day_sunset_time).abs() / 6.0;
    let nf2 = (tomorrow_sunrise_time - today_sunset_time).abs() / 6.0;
    let dawn_start = today_sunrise_time - nf1;
    let dawn_end = today_sunrise_time + nf1;
    let day_start = dawn_end;
    let day_end = today_sunset_time - nf1;
    let dusk_start = day_end;
    let dusk_end = today_sunset_time + nf2;
    let yday_night_start = -(previous_day_sunset_time + nf1);
    let yday_night_end = today_sunrise_time - nf1;
    let tonight_start = today_sunset_time + nf2;
    let tonight_end = tomorrow_sunrise_time - nf2;

    Ok(if birth_time > dawn_start && birth_time < dawn_end {
        norm12(lagna_house + 1) // Dawn
    } else if birth_time > dusk_start && birth_time < dusk_end {
        norm12(lagna_house + 1) // Dusk
    } else if birth_time > day_start && birth_time < day_end {
        lagna_lord_house // Day
    } else if birth_time > yday_night_start && birth_time < yday_night_end {
        lagna_house // YDay-Night
    } else if birth_time > tonight_start && birth_time < tonight_end {
        lagna_house // ToNight
    } else {
        lagna_house // exact-boundary fallback (oracle)
    })
}

/// Chakra dasha (`chakra.py:get_dhasa_antardhasa`, defaults:
/// `divisional_chart_factor=1`, `years=months=sixty_hours=1` — so
/// `drik.next_solar_date` is the birth JD itself via its fast path —
/// `round_duration=True`):
///
/// * seed = [`chakra_seed`] (Dawn/Dusk → lagna+1; Day → sign of the
///   lagna lord, resolved with `house_owner_from_planet_positions`
///   at `check_during_dhasa=False`; night/fallback → lagna);
/// * MDs forward from the seed, 10 years each (`_dhasa_duration`),
///   single cycle; children forward from the parent, equal /12
///   splits; durations rounded to depth+1 digits.
fn sys_chakra<E: Ephemeris>(
    eph: &E,
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    lat: f64,
    lon: f64,
    year_days: f64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let lagna_lord = house_owner_from(chart, chart.asc_sign, false);
    let lagna_lord_house = chart.sign[lagna_lord as usize];
    let seed = chakra_seed(eph, jd_ut, tz, lat, lon, chart.asc_sign, lagna_lord_house)?;
    let mds: Vec<(i32, f64)> = forward12(seed).into_iter().map(|s| (s, 10.0)).collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(forward12);
    Ok(frame.run_mds(&mds, &children))
}

// --- Kalachakra (PVR-book default) -----------------------------------------

/// `const.kalachakra_rasis`: [kc group][pada][9 signs].
const KC_RASIS: [[[i32; 9]; 4]; 4] = [
    [
        [0, 1, 2, 3, 4, 5, 6, 7, 8],
        [9, 10, 11, 7, 6, 5, 3, 4, 2],
        [1, 0, 11, 10, 9, 8, 0, 1, 2],
        [3, 4, 5, 6, 7, 8, 9, 10, 11],
    ],
    [
        [7, 6, 5, 3, 4, 2, 1, 0, 11],
        [10, 9, 8, 0, 1, 2, 3, 4, 5],
        [6, 7, 8, 9, 10, 11, 7, 6, 5],
        [3, 4, 2, 1, 0, 11, 10, 9, 8],
    ],
    [
        [8, 9, 10, 11, 0, 1, 2, 4, 3],
        [5, 6, 7, 11, 10, 9, 8, 7, 6],
        [5, 4, 3, 2, 1, 0, 8, 9, 10],
        [11, 0, 1, 2, 4, 3, 5, 6, 7],
    ],
    [
        [11, 10, 9, 8, 7, 6, 5, 4, 3],
        [2, 1, 0, 8, 9, 10, 11, 0, 1],
        [2, 4, 3, 5, 6, 7, 11, 10, 9],
        [8, 7, 6, 5, 4, 3, 2, 1, 0],
    ],
];
/// `const.kalachakra_paramayush`.
const KC_PARAMAYUSH: [[f64; 4]; 4] = [
    [100.0, 85.0, 83.0, 86.0],
    [100.0, 85.0, 83.0, 86.0],
    [86.0, 83.0, 85.0, 100.0],
    [86.0, 83.0, 85.0, 100.0],
];
/// `const.kalachakra_dhasa_duration` by sign index.
const KC_DURATIONS: [f64; 12] = [
    7.0, 16.0, 9.0, 21.0, 5.0, 9.0, 16.0, 7.0, 10.0, 4.0, 4.0, 10.0,
];

fn kc_group_for_nak(nak_idx: i32) -> usize {
    match nak_idx {
        0 | 2 | 6 | 8 | 12 | 14 | 18 | 20 | 24 => 0, // savya_stars_1
        1 | 7 | 13 | 19 | 25 | 26 => 1,              // savya_stars_2
        3 | 9 | 15 | 21 => 2,                        // apasavya_stars_1
        _ => 3,                                      // apasavya_stars_2
    }
}

/// `_antardhasa_pvr`: rotate the (kc, pada) 9-sign cycle to the parent
/// sign and scale the sign weights proportionally to the parent years.
fn kc_children(parent: i32, kc: usize, pada: usize, parent_years: f64) -> Vec<(i32, f64)> {
    let cycle = KC_RASIS[kc][pada].to_vec();
    let rotated = rotate_from(&cycle, parent);
    let total: f64 = rotated.iter().map(|&s| KC_DURATIONS[s as usize]).sum();
    let total = if total == 0.0 { 1.0 } else { total };
    rotated
        .iter()
        .map(|&s| (s, parent_years * KC_DURATIONS[s as usize] / total))
        .collect()
}

fn kc_expand(
    frame: &Frame,
    rows: &mut Vec<DashaRow>,
    cursor_jd: f64,
    stack: &mut Vec<i32>,
    years: f64,
    kc: usize,
    pada: usize,
) -> f64 {
    if stack.len() as u32 == frame.depth {
        rows.push(DashaRow {
            lords: stack.iter().map(|&s| sign_code(s)).collect(),
            start: jd_ut_to_local_tuple(cursor_jd, frame.tz_hours),
            duration_years: Some(rounded_duration(years, frame.depth, frame.mode)),
        });
        return cursor_jd + years * frame.year_days;
    }
    let parent = *stack.last().unwrap();
    let mut cursor = cursor_jd;
    for (sign, child_years) in kc_children(parent, kc, pada, years) {
        stack.push(sign);
        cursor = kc_expand(frame, rows, cursor, stack, child_years, kc, pada);
        stack.pop();
    }
    cursor
}

fn sys_kalachakra(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // PVR-book default, seeded from the Moon (dhasa_starting_planet=1,
    // star_position_from_moon=1): balance of the current pada's cycle
    // pro-rated by `paramayush`, then the next pada's cycle rotated
    // in behind it (`_get_dhasa_progression`, kalachakra.py:202-255).
    let moon_lon = chart.lon[MOON_ID];
    let one_star = 360.0 / 27.0;
    let one_pada = 360.0 / 108.0;
    let nak = (moon_lon / one_star).floor() as i32;
    let pada = (((moon_lon - nak as f64 * one_star) / one_pada).floor() as i32).clamp(0, 3);
    let nak = nak.clamp(0, 26);
    let kc = kc_group_for_nak(nak);
    let pada_u = pada as usize;
    let cycle0 = KC_RASIS[kc][pada_u].to_vec();
    let param0 = KC_PARAMAYUSH[kc][pada_u];
    let dur0: Vec<f64> = cycle0.iter().map(|&s| KC_DURATIONS[s as usize]).collect();
    let mut cum: Vec<f64> = Vec::with_capacity(9);
    let mut acc = 0.0;
    for v in &dur0 {
        acc += *v;
        cum.push(acc);
    }
    let nak_start = nak as f64 * one_star + pada as f64 * one_pada;
    let nak_frac = (moon_lon - nak_start) / one_pada;
    let completed = nak_frac * param0;
    let idx_at_birth = cum
        .iter()
        .position(|&s| s > completed)
        .unwrap_or(cum.len() - 1);
    let md_remaining = cum[idx_at_birth] - completed;

    let (kc_next, pa_next) = if pada == 3 {
        let switched = match kc {
            0 => 1,
            1 => 0,
            2 => 3,
            _ => 2,
        };
        (switched, 0usize)
    } else {
        (kc, pada_u + 1)
    };
    let cycle1 = KC_RASIS[kc_next][pa_next].to_vec();
    let mut md_prog: Vec<i32> = Vec::with_capacity(18);
    md_prog.extend_from_slice(&cycle0[idx_at_birth..]);
    md_prog.extend_from_slice(&cycle1[..idx_at_birth]);
    let split_at = cycle0.len() - idx_at_birth;

    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let mut rows: Vec<DashaRow> = Vec::new();
    let mut cursor = jd_ut;
    for (i, &md_sign) in md_prog.iter().enumerate() {
        let md_years = if i == 0 {
            md_remaining
        } else {
            KC_DURATIONS[md_sign as usize]
        };
        let (kc_i, pa_i) = if i < split_at {
            (kc, pada_u)
        } else {
            (kc_next, pa_next)
        };
        if depth == 1 {
            rows.push(DashaRow {
                lords: vec![sign_code(md_sign)],
                start: jd_ut_to_local_tuple(cursor, tz),
                duration_years: Some(rounded_duration(md_years, depth, frame.mode)),
            });
            cursor += md_years * year_days;
            continue;
        }
        // Materialise the L2 payload then expand uniformly (the
        // depth>=3 recursion reuses the MD's kc/pada throughout).
        let payload = kc_children(md_sign, kc_i, pa_i, md_years);
        for (child, child_years) in payload {
            let mut stack = vec![md_sign, child];
            cursor = kc_expand(
                &frame,
                &mut rows,
                cursor,
                &mut stack,
                child_years,
                kc_i,
                pa_i,
            );
        }
    }
    rows
}

// --- Padhanaadhamsa (Iranganti-Rangacharya default) ---------------------------

fn padhana_progression(seed_lord: i32) -> Vec<i32> {
    // `padhanadhamsa._dhasa_progression`: modality-stepped cycle from
    // the seed, direction by seed parity (fixed steps by HOUSE_6=5).
    let seed = norm12(seed_lord);
    let direction: i32 = if is_odd_sign(seed) { 1 } else { -1 };
    if is_fixed_sign(seed) {
        (0..12).map(|h| norm12(seed + direction * h * 5)).collect()
    } else if is_movable(seed) {
        (0..12).map(|h| norm12(seed + direction * h)).collect()
    } else {
        let frame = [1, 4, 7, 10, 5, 8, 11, 2, 9, 12, 3, 6];
        frame
            .iter()
            .map(|&h| norm12(seed + direction * (h - 1)))
            .collect()
    }
}

fn padhana_duration(chart: &Chart, sign: i32) -> f64 {
    // Count inclusive from sign to its lord's sign in this chart,
    // direction by sign parity; own=12, lord-in-7th=10 overrides.
    let sign = norm12(sign);
    let lord = house_owner_from(chart, sign, false);
    let lord_house = chart.sign[lord as usize];
    if lord_house == sign {
        return 12.0;
    }
    if lord_house == norm12(sign + 6) {
        return 10.0;
    }
    let direction: i32 = if is_odd_sign(sign) { 1 } else { -1 };
    count_rasis(sign, lord_house, direction) as f64
}

/// A1 Arudha Lagna sign (`arudhas.bhava_arudhas_from_planet_positions`
/// for the lagna house).
fn arudha_lagna(chart: &Chart) -> i32 {
    let h = chart.asc_sign;
    let lord = house_owner_from(chart, h, false);
    let house_of_lord = chart.sign[lord as usize];
    let between = count_rasis(h, house_of_lord, 1);
    let mut arudha = norm12(house_of_lord + between - 1);
    if count_rasis(h, arudha, 1) - 1 == 0 || count_rasis(h, arudha, 1) - 1 == 6 {
        arudha = norm12(arudha + 9);
    }
    arudha
}

fn sys_padhanadhamsa(
    chart: &Chart,
    jd_ut: f64,
    tz: f64,
    year_days: f64,
    depth: u32,
) -> Vec<DashaRow> {
    // Iranganti-Rangacharya default: engine and seed reckoned in the
    // Krishna-Mishra (chart_method=4) navamsa; AL from D1.
    let d9km = chart.km_navamsa();
    let al = arudha_lagna(chart);
    let al_lord = match al {
        7 => stronger_planet_from(&d9km, MARS_ID as i32, KETU_ID as i32, false),
        10 => stronger_planet_from(&d9km, SATURN_ID as i32, RAHU_ID as i32, false),
        _ => house_owner_from(chart, al, false),
    };
    let lord_sign_d9 = d9km.sign[al_lord as usize];
    let seed = stronger_rasi_from(&d9km, lord_sign_d9, norm12(lord_sign_d9 + 6));
    let prog = padhana_progression(seed);
    let mds: Vec<(i32, f64)> = prog
        .iter()
        .map(|&s| (s, padhana_duration(&d9km, s)))
        .collect();
    let frame = Frame::new(
        jd_ut,
        tz,
        year_days,
        depth,
        RoundMode::DepthPlusOne,
        Cutoff::None,
    );
    let children = equal_children(|parent| padhana_progression(parent));
    frame.run_mds(&mds, &children)
}

// --- Paryaaya (D6 chart, IndiaDivine duration) -------------------------------

fn paryaaya_lords(pp: &Chart, dhasa_seed: i32) -> Vec<i32> {
    // `paryaaya._dhasa_lords` with chara_seed_method=1 (Iranganti /
    // Raghava Bhatta). The reversed-list condition tests the
    // *resolved* seed `sr` against even-footed signs in all branches.
    const CHARA_LIST: [i32; 12] = [1, 5, 9, 2, 6, 10, 3, 7, 11, 4, 8, 12];
    const UBHAYA_LIST: [i32; 12] = [1, 4, 7, 10, 2, 5, 8, 11, 3, 6, 9, 12];
    const STHIRA_LIST: [i32; 12] = [1, 7, 2, 8, 3, 9, 4, 10, 5, 11, 6, 12];
    let seed = norm12(dhasa_seed);
    let (sr, list): (i32, [i32; 12]) = if is_dual(seed) {
        let ts = [seed, norm12(seed + 4), norm12(seed + 8)];
        let s1 = stronger_rasi_from(pp, ts[0], ts[1]);
        (stronger_rasi_from(pp, s1, ts[2]), CHARA_LIST)
    } else if is_movable(seed) {
        let ts = [seed, norm12(seed + 3), norm12(seed + 6), norm12(seed + 9)];
        let s1 = stronger_rasi_from(pp, ts[0], ts[1]);
        let s2 = stronger_rasi_from(pp, s1, ts[2]);
        (stronger_rasi_from(pp, s2, ts[3]), UBHAYA_LIST)
    } else {
        (stronger_rasi_from(pp, seed, norm12(seed + 6)), STHIRA_LIST)
    };
    if is_even_footed(sr) {
        list.iter().map(|&h| norm12(sr - h + 13)).collect()
    } else {
        list.iter().map(|&h| norm12(sr + h - 1)).collect()
    }
}

fn sys_paryaaya(chart: &Chart, jd_ut: f64, tz: f64, year_days: f64, depth: u32) -> Vec<DashaRow> {
    // get_dhasa_antardhasa defaults: divisional_chart_factor=6,
    // chara_seed_method=1, _dhasa_duration_indiadivine, cycles=2,
    // durations unrounded. Seed = D6 lagna + (6-1).
    let pp = chart.varga(6);
    let seed = norm12(pp.asc_sign + 5);
    let md_lords = paryaaya_lords(&pp, seed);
    let duration = |sign: i32| -> f64 {
        let lord = house_owner_from(&pp, sign, false);
        let house_of_lord = pp.sign[lord as usize];
        if is_even_sign(sign) {
            (norm12(sign) + 13 - house_of_lord).rem_euclid(12) as f64
        } else {
            (house_of_lord + 13 - norm12(sign)).rem_euclid(12) as f64
        }
    };
    let mut mds: Vec<(i32, f64)> = Vec::with_capacity(24);
    for _cycle in 0..2 {
        for &md in &md_lords {
            mds.push((md, duration(md)));
        }
    }
    let frame = Frame::new(jd_ut, tz, year_days, depth, RoundMode::None, Cutoff::None);
    let children = equal_children(|parent| paryaaya_lords(&pp, parent));
    frame.run_mds(&mds, &children)
}

// ---------------------------------------------------------------------------
// Dispatcher (service.RASI_DASHAS semantics)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemId {
    Narayana,
    Sudasa,
    Drig,
    Shoola,
    Niryaana,
    Kalachakra,
    Chara,
    LagnaKendradi,
    KendradiRasi,
    Brahma,
    Mandooka,
    Padhanadhamsa,
    Sthira,
    Trikona,
    Varnada,
    Yogardha,
    Lagnamsaka,
    Paryaaya,
    TaraLagna,
    Sandhya,
    Raashiyanka,
    ChathurvidhaUtthara,
    MoolaRasi,
    Nirayana,
    Navamsa,
    KarakaKendraadhi,
    Chakra,
}

impl SystemId {
    fn canonical(self) -> &'static str {
        match self {
            SystemId::Narayana => "narayana",
            SystemId::Sudasa => "sudasa",
            SystemId::Drig => "drig",
            SystemId::Shoola => "shoola",
            SystemId::Niryaana => "niryaana",
            SystemId::Kalachakra => "kalachakra",
            SystemId::Chara => "chara",
            SystemId::LagnaKendradi => "lagna_kendradi",
            SystemId::KendradiRasi => "kendradi_rasi",
            SystemId::Brahma => "brahma",
            SystemId::Mandooka => "mandooka",
            SystemId::Padhanadhamsa => "padhanadhamsa",
            SystemId::Sthira => "sthira",
            SystemId::Trikona => "trikona",
            SystemId::Varnada => "varnada",
            SystemId::Yogardha => "yogardha",
            SystemId::Lagnamsaka => "lagnamsaka",
            SystemId::Paryaaya => "paryaaya",
            SystemId::TaraLagna => "tara_lagna",
            SystemId::Sandhya => "sandhya",
            SystemId::Raashiyanka => "raashiyanka",
            SystemId::ChathurvidhaUtthara => "chathurvidha_utthara",
            SystemId::MoolaRasi => "moola_rasi",
            SystemId::Nirayana => "nirayana",
            SystemId::Navamsa => "navamsa",
            SystemId::KarakaKendraadhi => "karaka_kendraadhi",
            SystemId::Chakra => "chakra",
        }
    }

    /// Normalises like `service._norm_system` (lowercase, spaces and
    /// `_`/`-` removed) and additionally accepts the common
    /// single-a spellings of the kendradi family.
    fn parse(system: &str) -> Option<SystemId> {
        let key: String = system
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '_' && *c != '-')
            .flat_map(|c| c.to_lowercase())
            .collect();
        Some(match key.as_str() {
            "narayana" | "narayan" => SystemId::Narayana,
            "sudasa" | "sudasha" => SystemId::Sudasa,
            "drig" => SystemId::Drig,
            "shoola" => SystemId::Shoola,
            "niryaana" => SystemId::Niryaana,
            "kalachakra" => SystemId::Kalachakra,
            "chara" => SystemId::Chara,
            "lagnakendradi" | "lagnakendraadhi" | "lagnakendradhi" => SystemId::LagnaKendradi,
            "kendradhirasi" | "kendradirasi" | "kendradi" => SystemId::KendradiRasi,
            "brahma" => SystemId::Brahma,
            "mandooka" => SystemId::Mandooka,
            "padhanadhamsa" | "padanadhamsa" | "padhanadham sa" => SystemId::Padhanadhamsa,
            "sthira" => SystemId::Sthira,
            "trikona" => SystemId::Trikona,
            "varnada" => SystemId::Varnada,
            "yogardha" => SystemId::Yogardha,
            "lagnamsaka" => SystemId::Lagnamsaka,
            "paryaaya" => SystemId::Paryaaya,
            "taralagna" => SystemId::TaraLagna,
            "sandhya" => SystemId::Sandhya,
            "raashiyanka" | "rashiyanka" | "rasiyanka" => SystemId::Raashiyanka,
            "chathurvidhautthara" | "chaturvidhautthara" | "chathurvidhauttara" => {
                SystemId::ChathurvidhaUtthara
            }
            "moolarasi" | "moola" => SystemId::MoolaRasi,
            "nirayana" => SystemId::Nirayana,
            "navamsa" | "navamsha" => SystemId::Navamsa,
            "karakakendraadhi" | "karakakendradi" | "karakakendradhi" | "karakakendraadi" => {
                SystemId::KarakaKendraadhi
            }
            "chakra" => SystemId::Chakra,
            _ => return None,
        })
    }
}

/// One true sidereal year bracketing `jd_ut` (next minus previous
/// Sun-at-Aries-entry), mirroring `drik.true_sidereal_year` /
/// `drik.dhasa_year_duration` default. Falls back to
/// `const.sidereal_year` when the ephemeris yields no bracketing
/// crossings (e.g. fixed-Sun stubs).
fn true_sidereal_year_days<E: Ephemeris>(eph: &E, jd_ut: f64) -> f64 {
    let prev = sun_crossing_jd(eph, 0.0, jd_ut - 1e-7, -1);
    let next = sun_crossing_jd(eph, 0.0, jd_ut + 1e-7, 1);
    match (prev, next) {
        (Ok(p), Ok(n)) => {
            let span = n - p;
            if span.is_finite() && (300.0..430.0).contains(&span) {
                span
            } else {
                SIDEREAL_YEAR_DAYS
            }
        }
        _ => SIDEREAL_YEAR_DAYS,
    }
}

/// Rasi-dasha rows for `system` at `depth` (1 = mahadasha .. 6 = deha),
/// mirroring the service adapter (`app/service.py`):
/// `dasha_periods(birth, profile, system, depth)` with
/// `lord_kind="sign"`.
///
/// * `eph` supplies sidereal planet longitudes at `jd_ut` (the trait
///   has no ascendant query, hence the explicit `lagna_deg`: absolute
///   sidereal ascendant longitude in degrees, normalised internally).
/// * `tz_hours` replaces Python's `Place.timezone`; row starts are
///   local `(Y, M, D, fractional_hour)` tuples.
/// * System names are normalised as in `service._norm_system`
///   (case/space/`_`/`-` insensitive) against the `RASI_DASHAS`
///   registry keys (plus the single-a kendradi spellings).
/// * Each system uses its Python module's entry-point defaults
///   (method variants documented on the crate) and its own
///   year-length resolution (see crate docs). The `varnada` and
///   `chakra` systems need sunrise/sunset at a geographic place:
///   through this place-less entry point they return
///   `Err("not yet implemented: <system> (use rasi_dasha_rows_at_place)")`;
///   use [`rasi_dasha_rows_at_place`] with `lat`/`lon` for them.
///   Unknown systems and depths outside `1..=6` are errors. Rows are
///   flat, in Python emission order, with `lords.len() == depth`
///   (sign codes), ready for [`jyotish_dashas::pivot_periods`].
pub fn rasi_dasha_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    system: &str,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let sys = validate_rasi_args(jd_ut, tz_hours, lagna_deg, system, depth)?;
    match sys {
        SystemId::Varnada | SystemId::Chakra => Err(format!(
            "not yet implemented: {} (use rasi_dasha_rows_at_place)",
            sys.canonical()
        )),
        _ => rasi_dasha_rows_inner(eph, jd_ut, tz_hours, lagna_deg, sys, depth, None)
            .map(|(_, rows)| rows),
    }
}

/// Place-aware variant of [`rasi_dasha_rows`]: identical dispatch,
/// except `varnada` and `chakra` — whose seeds need sunrise/sunset
/// instants at the birth place (Python's `Place` latitude/longitude)
/// — are computed from `lat`/`lon` (degrees; latitude must be in
/// −90..=90, validated by the sunrise/Hora-Lagna helpers). For every
/// other system the place parameters are accepted and ignored, so
/// callers can route all 27 systems through this one entry point.
/// JD frames: `jd_ut` is the same UT Julian day as
/// [`rasi_dasha_rows`]; sunrise/sunset queries shift it by whole
/// days in UT (equivalent to Python’s ±1 on the local JD at constant
/// tz — see `chakra_seed`).
pub fn rasi_dasha_rows_at_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat: f64,
    lon: f64,
    lagna_deg: f64,
    system: &str,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    let sys = validate_rasi_args(jd_ut, tz_hours, lagna_deg, system, depth)?;
    rasi_dasha_rows_inner(
        eph,
        jd_ut,
        tz_hours,
        lagna_deg,
        sys,
        depth,
        Some((lat, lon)),
    )
    .map(|(_, rows)| rows)
}

/// Place-aware rows plus the hosted `engine_balance_raw` value for
/// modules that return `(balance, rows)` instead of a bare row list.
/// Only Paryaaya does in the rasi family: its balance is the dhasa
/// type (`1`=Chara, `2`=Ubhaya, `3`=Sthira), as in
/// `paryaaya.get_dhasa_antardhasa` / `app/main.py`.
pub fn rasi_dasha_rows_at_place_with_balance<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat: f64,
    lon: f64,
    lagna_deg: f64,
    system: &str,
    depth: u32,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    let sys = validate_rasi_args(jd_ut, tz_hours, lagna_deg, system, depth)?;
    rasi_dasha_rows_inner(
        eph,
        jd_ut,
        tz_hours,
        lagna_deg,
        sys,
        depth,
        Some((lat, lon)),
    )
}

/// Shared argument validation for both public entry points.
fn validate_rasi_args(
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    system: &str,
    depth: u32,
) -> Result<SystemId, String> {
    if !(1..=6).contains(&depth) {
        return Err(format!(
            "dhasa_level_index must be in 1..=6 (1=Maha .. 6=Deha), got {depth}"
        ));
    }
    if !jd_ut.is_finite() || !tz_hours.is_finite() || !lagna_deg.is_finite() {
        return Err(format!(
            "rasi_dasha_rows: non-finite jd_ut ({jd_ut}), tz_hours ({tz_hours}) or lagna_deg ({lagna_deg})"
        ));
    }
    SystemId::parse(system).ok_or_else(|| format!("unsupported rasi dasha system: {system}"))
}

/// Shared dispatch body. `place` is `Some((lat, lon))` only from
/// [`rasi_dasha_rows_at_place`]; the varnada/chakra arms require it.
#[allow(clippy::too_many_arguments)]
fn rasi_dasha_rows_inner<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    sys: SystemId,
    depth: u32,
    place: Option<(f64, f64)>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    // Natal chart: all planets from the ephemeris at jd_ut, lagna from
    // the explicit parameter (mirrors charts.rasi_chart).
    let mut lons = [0.0f64; 9];
    for p in 0..9 {
        let lon = eph.planet_longitude(jd_ut, p as u8)?;
        if !lon.is_finite() {
            return Err(format!(
                "rasi_dasha_rows: ephemeris returned non-finite longitude {lon} for planet {p}"
            ));
        }
        lons[p] = lon;
    }
    let chart = Chart::from_longitudes(lons, lagna_deg);

    // Year length per family (crate docs): nirayana uses the mean
    // sidereal constant directly; everything else resolves the true
    // sidereal year bracketing birth via _set_year_duration semantics.
    let year_days = if sys == SystemId::Nirayana {
        SIDEREAL_YEAR_DAYS
    } else {
        true_sidereal_year_days(eph, jd_ut)
    };

    let balance = if sys == SystemId::Paryaaya {
        let pp = chart.varga(6);
        let seed = norm12(pp.asc_sign + 5);
        let dhasa_type = if is_dual(seed) {
            1
        } else if is_movable(seed) {
            2
        } else {
            3
        };
        Some(dhasa_type.to_string())
    } else {
        None
    };
    let rows = match sys {
        SystemId::Narayana => sys_narayana(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Sudasa => sys_sudasa(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Drig => sys_drig(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Shoola => sys_shoola(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Niryaana => sys_niryaana(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Kalachakra => sys_kalachakra(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Chara => sys_chara(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::LagnaKendradi => sys_lagna_kendradi(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::KendradiRasi => sys_lagna_kendradi(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Brahma => sys_brahma(&chart, jd_ut, tz_hours, year_days, depth)?,
        SystemId::Mandooka => sys_mandooka(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Padhanadhamsa => sys_padhanadhamsa(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Sthira => sys_sthira(&chart, jd_ut, tz_hours, year_days, depth)?,
        SystemId::Trikona => sys_trikona(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Yogardha => sys_yogardha(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Lagnamsaka => sys_lagnamsaka(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Paryaaya => sys_paryaaya(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::TaraLagna => sys_tara_lagna(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Sandhya => sys_sandhya(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Raashiyanka => sys_raashiyanka(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::ChathurvidhaUtthara => {
            sys_chathurvidha(&chart, jd_ut, tz_hours, year_days, depth)
        }
        SystemId::MoolaRasi => sys_moola(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Nirayana => sys_nirayana(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::Navamsa => sys_navamsa(&chart, jd_ut, tz_hours, year_days, depth),
        SystemId::KarakaKendraadhi => {
            sys_karaka_kendraadhi(&chart, jd_ut, tz_hours, year_days, depth)
        }
        SystemId::Varnada => {
            let (lat, lon) = place.ok_or_else(|| {
                format!(
                    "not yet implemented: {} (use rasi_dasha_rows_at_place)",
                    sys.canonical()
                )
            })?;
            sys_varnada(eph, &chart, jd_ut, tz_hours, lat, lon, year_days, depth)?
        }
        SystemId::Chakra => {
            let (lat, lon) = place.ok_or_else(|| {
                format!(
                    "not yet implemented: {} (use rasi_dasha_rows_at_place)",
                    sys.canonical()
                )
            })?;
            sys_chakra(eph, &chart, jd_ut, tz_hours, lat, lon, year_days, depth)?
        }
    };
    Ok((balance, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_core::tuple_to_jd_local;
    use jyotish_dashas::pivot_periods;

    /// Stub ephemeris: Delhi 1990 planet longitudes fixed, Sun moving
    /// linearly from the Delhi Sun at the mean sidereal rate (so the
    /// resolved true sidereal year is exactly 365.256364 d and Sun
    /// crossings coincide with mean-year arithmetic).
    struct StubEphem {
        fixed: [f64; 9],
        anchor_jd: f64,
        anchor_sun: f64,
    }
    impl Ephemeris for StubEphem {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            if planet == 0 {
                Ok(
                    (self.anchor_sun + 360.0 * (jd_ut - self.anchor_jd) / SIDEREAL_YEAR_DAYS)
                        .rem_euclid(360.0),
                )
            } else {
                Ok(self.fixed[planet as usize].rem_euclid(360.0))
            }
        }
    }

    const JD_UT: f64 = 2447892.794444; // Delhi 01/01/1990 12:34 +5:30 (UT)
    const TZ: f64 = 5.5;
    const LAGNA: f64 = 355.888558; // Pisces 25.888558 (oracle ascendant)
    const DELHI_LONS: [f64; 9] = [
        256.889783, // Sun Sg
        306.782481, // Moon Aq
        226.144113, // Mars Sc
        272.007354, // Mercury Sg
        71.452499,  // Jupiter Ge
        282.526930, // Venus Cp
        261.919973, // Saturn Sg
        294.725163, // Rahu Cp
        114.725163, // Ketu Cn
    ];

    fn stub() -> StubEphem {
        StubEphem {
            fixed: DELHI_LONS,
            anchor_jd: JD_UT,
            anchor_sun: DELHI_LONS[0],
        }
    }

    /// First mahadasha lord per system for the Delhi chart, oracle
    /// (`service.dasha_periods(..., depth=1)`) first pivot lord —
    /// cross-checked live while porting (see crate docs/mapping).
    const FIRST_LORDS: [(&str, &str); 25] = [
        ("narayana", "Pi"),
        ("sudasa", "Pi"),
        ("drig", "Sc"),
        ("shoola", "Pi"),
        ("niryaana", "Ar"),
        ("kalachakra", "Pi"),
        ("chara", "Pi"),
        ("lagna_kendradi", "Pi"),
        ("kendradi_rasi", "Pi"),
        ("brahma", "Cn"),
        ("mandooka", "Pi"),
        ("padhanadhamsa", "Cp"),
        ("sthira", "Cp"),
        ("trikona", "Cn"),
        ("yogardha", "Pi"),
        ("lagnamsaka", "Aq"),
        ("paryaaya", "Aq"),
        ("tara_lagna", "Pi"),
        ("sandhya", "Pi"),
        ("raashiyanka", "Cp"),
        ("chathurvidha_utthara", "Pi"),
        ("moola_rasi", "Pi"),
        ("nirayana", "Ar"),
        ("navamsa", "Li"),
        ("karaka_kendraadhi", "Sg"),
    ];

    #[test]
    fn depth1_smoke_all_implemented_first_lords_match_oracle() {
        let eph = stub();
        for (system, expected_first) in FIRST_LORDS {
            let rows = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, system, 1)
                .unwrap_or_else(|e| panic!("{system}: {e}"));
            assert!(!rows.is_empty(), "{system}: no rows");
            assert!(
                rows.iter().all(|r| r.lords.len() == 1),
                "{system}: depth-1 rows must carry exactly one lord"
            );
            assert_eq!(
                rows[0].lords[0], expected_first,
                "{system}: first lord mismatch (oracle Delhi)"
            );
            // First period always starts at the birth instant.
            let (y, m, d, fh) = rows[0].start;
            assert_eq!((y, m, d), (1990, 1, 1), "{system} first start date");
            assert!(
                (fh - 12.566667).abs() < 0.01,
                "{system} first start hour {fh}"
            );
            assert!(rows[0].duration_years.is_some(), "{system}: duration");
        }
    }

    #[test]
    fn oracle_crosscheck_second_period_within_one_day() {
        // Oracle Delhi depth-1 second MD starts (flat rows):
        // narayana Cn 1999-01-01T20:24 (9.0 y after birth at the
        // ~365.2585 d true year; stub year 365.256364 differs <0.1 d),
        // sandhya Ar 2000-01-02T02:37 (10 y), kalachakra Aq
        // 1997-01-05T17:01 (7.01 y balance).
        let eph = stub();
        let cases: [(&str, &str, (i64, i64, i64, f64)); 3] = [
            ("narayana", "Cn", (1999, 1, 1, 20.4)),
            ("sandhya", "Ar", (2000, 1, 2, 2.616667)),
            ("kalachakra", "Aq", (1997, 1, 5, 17.016667)),
        ];
        for (system, lord2, oracle_start) in cases {
            let rows = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, system, 1).unwrap();
            assert_eq!(rows[1].lords[0], lord2, "{system} second lord");
            let diff_days =
                (tuple_to_jd_local(rows[1].start) - tuple_to_jd_local(oracle_start)).abs();
            assert!(
                diff_days < 1.0,
                "{system} second start off oracle by {diff_days} days (rust {:?} vs oracle {:?})",
                rows[1].start,
                oracle_start
            );
        }
    }

    #[test]
    fn depth2_and_depth3_shapes() {
        let eph = stub();
        for system in [
            "narayana",
            "sudasa",
            "shoola",
            "chara",
            "kalachakra",
            "drig",
        ] {
            // Kalachakra expands into 9-sign cycles, the rest into 12.
            let fanout = if system == "kalachakra" { 9 } else { 12 };
            let rows1 = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, system, 1).unwrap();
            let rows2 = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, system, 2).unwrap();
            assert!(
                rows2.iter().all(|r| r.lords.len() == 2),
                "{system} depth2 lords"
            );
            assert_eq!(
                rows2.len(),
                rows1.len() * fanout,
                "{system}: depth2 should expand each MD into {fanout} antardashas"
            );
            let rows3 = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, system, 3).unwrap();
            assert!(
                rows3.iter().all(|r| r.lords.len() == 3),
                "{system} depth3 lords"
            );
            assert_eq!(rows3.len(), rows2.len() * fanout, "{system} depth3 count");
        }
    }

    #[test]
    fn pivot_reuse_narayana_depth2() {
        let eph = stub();
        let rows = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, "narayana", 2).unwrap();
        let nodes = pivot_periods(&rows, 2);
        // Two cycles of the same 12 lords group into 12 MD nodes.
        assert_eq!(nodes.len(), 12);
        assert_eq!(nodes[0].lord, "Pi");
        assert_eq!(nodes[0].antardashas.len(), 12);
        assert_eq!(nodes[0].antardashas[0].lord, rows[0].lords[1]);
    }

    #[test]
    fn stubbed_systems_err_explicitly() {
        // Place-less entry point: varnada/chakra must fail loudly and
        // point at the place-aware API (never an invented seed).
        let eph = stub();
        for system in ["varnada", "chakra"] {
            let err = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, system, 1).unwrap_err();
            assert_eq!(
                err,
                format!("not yet implemented: {system} (use rasi_dasha_rows_at_place)")
            );
        }
    }

    /// Delhi place (28.6139, 77.209), matching the oracle runs below.
    const DELHI_LAT: f64 = 28.6139;
    const DELHI_LON: f64 = 77.209;

    #[test]
    fn varnada_delhi_stub_matches_oracle_first_lords() {
        // Oracle (live, service.dasha_periods Delhi depth=1/2):
        // first MD Pi 1990-01-01T12:34 +11y (end 2001-01-01T08:49),
        // second Aq +10y; first ADs Pi,Ar,Ta,Ge,... (forward).
        // Seed path: Hora Lagna Ta (oracle 54.818682 deg), V1 Ar,
        // stronger(Pi, Ta) = Pi; MD years (md - Ar) % 12.
        let eph = stub();
        let rows =
            rasi_dasha_rows_at_place(&eph, JD_UT, TZ, DELHI_LAT, DELHI_LON, LAGNA, "varnada", 1)
                .unwrap();
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[0].lords[0], "Pi");
        assert_eq!(rows[0].duration_years, Some(11.0));
        assert_eq!(rows[1].lords[0], "Aq");
        assert_eq!(rows[1].duration_years, Some(10.0));
        assert_eq!(
            (rows[0].start.0, rows[0].start.1, rows[0].start.2),
            (1990, 1, 1)
        );
        assert!((rows[0].start.3 - 12.566667).abs() < 0.01);
        // Full MD duration sequence is sign-driven ((md - varnada)%12
        // with varnada=Ar): exact under the stub.
        let durs: Vec<f64> = rows.iter().map(|r| r.duration_years.unwrap()).collect();
        assert_eq!(
            durs,
            vec![11.0, 10.0, 9.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0]
        );

        let rows2 =
            rasi_dasha_rows_at_place(&eph, JD_UT, TZ, DELHI_LAT, DELHI_LON, LAGNA, "varnada", 2)
                .unwrap();
        assert_eq!(rows2.len(), 144);
        let first_ads: Vec<&str> = rows2[..12].iter().map(|r| r.lords[1].as_str()).collect();
        assert_eq!(
            first_ads,
            vec!["Pi", "Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq"]
        );
    }

    #[test]
    fn chakra_delhi_stub_matches_oracle_first_lords() {
        // Oracle (live, service.dasha_periods Delhi depth=1/2):
        // first MD Ge 1990-01-01T12:34 +10y (end 2000-01-02T02:37),
        // second Cn +10y; first ADs Ge,Cn,Le,Vi,... (forward).
        // Seed path: birth 12:34 local falls in the Day interval, so
        // seed = lagna-lord (Jupiter) sign = Ge.
        let eph = stub();
        let rows =
            rasi_dasha_rows_at_place(&eph, JD_UT, TZ, DELHI_LAT, DELHI_LON, LAGNA, "chakra", 1)
                .unwrap();
        assert_eq!(rows.len(), 12);
        assert_eq!(rows[0].lords[0], "Ge");
        assert_eq!(rows[0].duration_years, Some(10.0));
        assert_eq!(rows[1].lords[0], "Cn");
        assert_eq!(rows[1].duration_years, Some(10.0));
        assert_eq!(
            (rows[0].start.0, rows[0].start.1, rows[0].start.2),
            (1990, 1, 1)
        );
        assert!((rows[0].start.3 - 12.566667).abs() < 0.01);

        let rows2 =
            rasi_dasha_rows_at_place(&eph, JD_UT, TZ, DELHI_LAT, DELHI_LON, LAGNA, "chakra", 2)
                .unwrap();
        assert_eq!(rows2.len(), 144);
        let first_ads: Vec<&str> = rows2[..12].iter().map(|r| r.lords[1].as_str()).collect();
        assert_eq!(
            first_ads,
            vec!["Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi", "Ar", "Ta"]
        );
    }

    #[test]
    fn at_place_delegates_other_systems_ignoring_place() {
        let eph = stub();
        let plain = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, "narayana", 2).unwrap();
        let placed =
            rasi_dasha_rows_at_place(&eph, JD_UT, TZ, 0.0, 0.0, LAGNA, "narayana", 2).unwrap();
        assert_eq!(plain, placed);
        // Bad latitude is rejected for the place-aware systems.
        assert!(rasi_dasha_rows_at_place(
            &eph,
            JD_UT,
            TZ,
            f64::NAN,
            DELHI_LON,
            LAGNA,
            "varnada",
            1
        )
        .is_err());
        assert!(rasi_dasha_rows_at_place(
            &eph, JD_UT, TZ, DELHI_LAT, DELHI_LON, LAGNA, "chakra", 7
        )
        .is_err());
    }

    #[test]
    fn unknown_system_and_bad_depth_err() {
        let eph = stub();
        assert!(rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, "vimshottari", 1).is_err());
        assert!(rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, "narayana", 0).is_err());
        assert!(rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, "narayana", 7).is_err());
        assert!(rasi_dasha_rows(&eph, f64::NAN, TZ, LAGNA, "narayana", 1).is_err());
    }

    #[test]
    fn name_normalisation_aliases() {
        let eph = stub();
        for alias in [
            "Lagna Kendradi",
            "lagna_kendraadhi",
            "KENDRADI-RASI",
            "Moola",
            "Tara Lagna",
        ] {
            let rows = rasi_dasha_rows(&eph, JD_UT, TZ, LAGNA, alias, 1).unwrap();
            assert!(!rows.is_empty(), "{alias}");
        }
    }

    #[test]
    fn fixed_sun_stub_falls_back_to_mean_sidereal_year() {
        // A stub with a constant Sun (no crossings) must still
        // produce rows via the const.sidereal_year fallback.
        struct FixedSun;
        impl Ephemeris for FixedSun {
            fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
                Ok(DELHI_LONS[planet as usize])
            }
        }
        let rows = rasi_dasha_rows(&FixedSun, JD_UT, TZ, LAGNA, "sandhya", 1).unwrap();
        assert_eq!(rows[0].lords[0], "Pi");
        assert_eq!(rows[1].lords[0], "Ar");
        let diff =
            (tuple_to_jd_local(rows[1].start) - tuple_to_jd_local((2000, 1, 2, 2.616667))).abs();
        assert!(
            diff < 1.0,
            "fixed-sun fallback second start off by {diff} d"
        );
    }

    #[test]
    fn mandooka_zero_duration_regression() {
        // Regression (verifier round): mandooka._dhasa_duration_kn_rao
        // returns a literal 0 when the parity count is 0 (and no
        // own-sign/7th override applies). The zero MD and its
        // successor share the same start instant; starts after it
        // must not drift by the invented 12 years. Expected lord
        // sequences, durations and starts below are the live Python
        // oracle's flat mandooka rows (depth=1) for these charts;
        // the stub Sun moves at the mean sidereal rate, so starts
        // are asserted within 1 day (true-year diff is ~0.002 d/yr).
        struct Case {
            label: &'static str,
            jd_ut: f64,
            tz: f64,
            lagna: f64,
            lons: [f64; 9],
            lords: [&'static str; 12],
            durations: [f64; 12],
            zero_idx: usize,
            oracle_zero_start: (i64, i64, i64, f64),
            oracle_last_start: (i64, i64, i64, f64),
        }
        let cases = [
            Case {
                label: "Mumbai-2000",
                jd_ut: 2451604.270138889,
                tz: 5.5,
                lagna: 210.706787,
                lons: [
                    316.627291, 254.876156, 349.578535, 318.373663, 8.778791, 290.4453, 18.536862,
                    98.04658, 278.04658,
                ],
                lords: [
                    "Ta", "Aq", "Sc", "Le", "Ar", "Cp", "Li", "Cn", "Ge", "Pi", "Sg", "Vi",
                ],
                durations: [5.0, 3.0, 9.0, 10.0, 0.0, 10.0, 4.0, 8.0, 9.0, 0.0, 5.0, 8.0],
                zero_idx: 4, // a second zero MD (Pi) sits at index 9
                oracle_zero_start: (2027, 3, 1, 20.554797),
                oracle_last_start: (2063, 3, 1, 23.983416),
            },
            Case {
                label: "Sydney-2025",
                jd_ut: 2461040.8229166665,
                tz: 11.0,
                lagna: 57.292245,
                lons: [
                    255.66276, 32.387909, 257.958305, 243.410451, 87.220843, 254.145192,
                    331.909565, 317.984787, 137.984787,
                ],
                lords: [
                    "Ta", "Aq", "Sc", "Le", "Ar", "Cp", "Li", "Cn", "Ge", "Pi", "Sg", "Vi",
                ],
                durations: [
                    6.0, 2.0, 0.0, 5.0, 9.0, 11.0, 3.0, 3.0, 10.0, 10.0, 10.0, 10.0,
                ],
                zero_idx: 2,
                oracle_zero_start: (2033, 12, 31, 20.246394),
                oracle_last_start: (2095, 1, 1, 13.656399),
            },
        ];
        for case in &cases {
            let eph = StubEphem {
                fixed: case.lons,
                anchor_jd: case.jd_ut,
                anchor_sun: case.lons[0],
            };
            let rows = rasi_dasha_rows(&eph, case.jd_ut, case.tz, case.lagna, "mandooka", 1)
                .unwrap_or_else(|e| panic!("{}: {e}", case.label));
            assert_eq!(rows.len(), 12, "{}", case.label);
            for (i, row) in rows.iter().enumerate() {
                assert_eq!(row.lords[0], case.lords[i], "{} row {i} lord", case.label);
                assert_eq!(
                    row.duration_years,
                    Some(case.durations[i]),
                    "{} row {i} duration",
                    case.label
                );
            }
            // Zero-duration MD present; its successor starts at the
            // identical instant (exact tuple equality, no drift).
            let z = case.zero_idx;
            assert_eq!(rows[z].duration_years, Some(0.0), "{}", case.label);
            assert_eq!(
                rows[z].start,
                rows[z + 1].start,
                "{}: row after zero-duration MD must share its start",
                case.label
            );
            let diff_zero = (tuple_to_jd_local(rows[z].start)
                - tuple_to_jd_local(case.oracle_zero_start))
            .abs();
            assert!(
                diff_zero < 1.0,
                "{}: zero MD start off oracle by {diff_zero} d",
                case.label
            );
            let diff_last = (tuple_to_jd_local(rows[11].start)
                - tuple_to_jd_local(case.oracle_last_start))
            .abs();
            assert!(
                diff_last < 1.0,
                "{}: last MD start off oracle by {diff_last} d (no +12y drift)",
                case.label
            );
        }

        // Mumbai has a second zero MD (Pi, index 9): depth-2 rows
        // under it are zero-length at one instant and the following
        // MD (Sg) starts there too; pivoting tolerates equal starts.
        let mumbai = &cases[0];
        let eph = StubEphem {
            fixed: mumbai.lons,
            anchor_jd: mumbai.jd_ut,
            anchor_sun: mumbai.lons[0],
        };
        let rows2 =
            rasi_dasha_rows(&eph, mumbai.jd_ut, mumbai.tz, mumbai.lagna, "mandooka", 2).unwrap();
        let pi_ad = 9 * 12; // first antardasha of the Pi (zero) MD
        assert_eq!(rows2[pi_ad].lords[0], "Pi");
        assert_eq!(rows2[pi_ad].duration_years, Some(0.0));
        assert_eq!(rows2[pi_ad].start, rows2[pi_ad + 12].start);
        let nodes = pivot_periods(
            &rasi_dasha_rows(&eph, mumbai.jd_ut, mumbai.tz, mumbai.lagna, "mandooka", 1).unwrap(),
            1,
        );
        assert_eq!(nodes.len(), 12);
        assert_eq!(nodes[9].lord, "Pi");
        assert_eq!(nodes[9].end, Some(nodes[10].start));
        assert_eq!(nodes[9].duration_years, Some(0.0));

        // Delhi mandooka has no zero MD: durations unchanged.
        let delhi = rasi_dasha_rows(&stub(), JD_UT, TZ, LAGNA, "mandooka", 1).unwrap();
        let delhi_durs: Vec<f64> = delhi.iter().map(|r| r.duration_years.unwrap()).collect();
        assert_eq!(
            delhi_durs,
            vec![10.0, 10.0, 9.0, 8.0, 5.0, 11.0, 12.0, 5.0, 8.0, 2.0, 4.0, 6.0]
        );
    }
}
