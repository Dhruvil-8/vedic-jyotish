// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tajaka yogas ported from `jhora/horoscope/transit/tajaka_yoga.py`
//! and the deeptamsa/approaching helpers of
//! `jhora/horoscope/transit/tajaka.py`.
//!
//! The typed getters mirror the oracle pair/triple getters over
//! sign positions. [`TajakaYogas::service_view`] additionally renders
//! the detections exactly as `app/service.py` builds its
//! `yogas_detected` dict, mapping quirks included:
//!
//! * ithasala's type int passes through `PLANETS` (type 1 renders as
//!   `"Moon"`, type 3 as `"Mercury"`);
//! * manahoo's third element is a *sign index* mapped the same way
//!   (sign 9 renders as `"9"`, sign 7 as `"Ketu"`);
//! * kamboola's oracle return `(bool, pairs, pairs)` is always
//!   truthy, so the group is present even as `["False", [], []]`,
//!   with pair tuples stringified (`"(1, 4)"`);
//! * nakta/yamaya triples pass through `utils.flatten_list`
//!   (one-level flatten: `[planet, (p1, p2)]` becomes the flat
//!   sequence `planet, (p1, p2)`, rendering as `["1", ["Jupiter",
//!   "Venus"]]`);
//! * `get_duhphali_kutta_yoga_planet_pairs` is omitted: the service
//!   calls it with positions although its signature is `(jd, place)`,
//!   swallows the resulting `TypeError`, and never records the group
//!   (the typed field is still computed faithfully). The same
//!   applies to `get_radda_yoga_planet_pairs`: it references
//!   `charts.` inside `tajaka_yoga.py`, which never imports `charts`,
//!   so it always raises `NameError` in the oracle and is swallowed
//!   (typed field still computed faithfully);
//! * `ishkavala_yoga`/`induvara_yoga` are omitted: the service's
//!   planet→house dict lacks the `'L'` key both functions index, so
//!   they always raise there and are swallowed (typed fields carry
//!   the literal-oracle results);
//! * `get_gairi_kamboola...` / `get_khallasara...` return `None` in
//!   the oracle (TODO stubs) and are therefore absent.
//!
//! Oracle bugs preserved in the typed getters (documented at each
//! site): manahoo reads Mercury's sign where Mars is meant, kamboola
//! filters `x == 1 or x == 1`, and ishkavala/induvara compare
//! relative house offsets against absolute sign indexes.

use crate::{
    deeptaamsa_range, pancha_vargeeya_bala, planets_have_aspects, speed_rank, ChartPositions,
    HOUSE_STRENGTHS, PLANETS,
};

/// One rendered `yogas_detected` value in [`TajakaYogas::service_view`]:
/// either a bare string (service `str(pair)` fallthrough) or a list
/// of planet names.
#[derive(Debug, Clone, PartialEq)]
pub enum YogaValue {
    Text(String),
    Names(Vec<String>),
}

/// Typed yoga detections over one chart's positions. Planet ids are
/// engine ids 0..=6 (Sun..Saturn) except where noted; sign indexes
/// are absolute 0..=11.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TajakaYogas {
    /// Ithasala pairs `(p1, p2, ithasala_type)` with type
    /// 1 = varthamaana, 2 = poorna, 3 = bhavishya (oracle numbering).
    pub ithasala: Vec<(u8, u8, i64)>,
    /// Eesarpha pairs.
    pub eesarpha: Vec<(u8, u8)>,
    /// Manahoo triples `(p1, p2, sign_index)` — third element is the
    /// Mars/Saturn sign value from the oracle's (buggy) house list.
    pub manahoo: Vec<(u8, u8, usize)>,
    /// Kamboola `(present, moon_pairs, related_pairs)`.
    pub kamboola: (bool, Vec<(u8, u8)>, Vec<(u8, u8)>),
    /// Gairi-kamboola: oracle stub returns `None`; always empty.
    pub gairi_kamboola: Vec<(u8, u8)>,
    /// Khallasara: oracle stub returns `None`; always empty.
    pub khallasara: Vec<(u8, u8)>,
    /// Radda pairs (ithasala pair with a combust/retrograde/weak
    /// member, by the positions-only heuristics).
    pub radda: Vec<(u8, u8)>,
    /// Duhphali-kutta pairs (computed with PVB; the service view
    /// omits this group — see module docs).
    pub duhphali_kutta: Vec<(u8, u8)>,
    /// Nakta triples `(planet, p1, p2)`.
    pub nakta: Vec<(u8, u8, u8)>,
    /// Yamaya triples `(planet, p1, p2)`.
    pub yamaya: Vec<(u8, u8, u8)>,
    /// Ishkavala (literal oracle port; service view omits it).
    pub ishkavala: bool,
    /// Induvara (literal oracle port; service view omits it).
    pub induvara: bool,
}

impl TajakaYogas {
    /// Render detections as the service's `yogas_detected` dict:
    /// `(getter_name, values)` in the service's iteration order,
    /// including only truthy groups (kamboola's tuple is always
    /// truthy). See module docs for the reproduced mapping quirks
    /// and the duhphali/ishkavala/induvara omissions.
    pub fn service_view(&self) -> Vec<(String, Vec<YogaValue>)> {
        fn pn(x: i64) -> String {
            if (0..9).contains(&x) {
                PLANETS[x as usize].to_string()
            } else {
                x.to_string()
            }
        }
        let mut out: Vec<(String, Vec<YogaValue>)> = Vec::new();

        if !self.ithasala.is_empty() {
            out.push((
                "get_ithasala_yoga_planet_pairs".to_string(),
                self.ithasala
                    .iter()
                    .map(|&(a, b, t)| YogaValue::Names(vec![pn(a as i64), pn(b as i64), pn(t)]))
                    .collect(),
            ));
        }
        if !self.eesarpha.is_empty() {
            out.push((
                "get_eesarpha_yoga_planet_pairs".to_string(),
                self.eesarpha
                    .iter()
                    .map(|&(a, b)| YogaValue::Names(vec![pn(a as i64), pn(b as i64)]))
                    .collect(),
            ));
        }
        if !self.manahoo.is_empty() {
            out.push((
                "get_manahoo_yoga_planet_pairs".to_string(),
                self.manahoo
                    .iter()
                    .map(|&(a, b, h)| {
                        YogaValue::Names(vec![pn(a as i64), pn(b as i64), pn(h as i64)])
                    })
                    .collect(),
            ));
        }
        // Kamboola: the oracle tuple is always truthy in the
        // service's `if pairs:` test, so the group is always
        // recorded, False/empty included. Pair tuples render via
        // `str(pair)` because `_pn` only maps ints.
        {
            let (present, moon_pairs, related) = &self.kamboola;
            let fmt_pair = |(a, b): &(u8, u8)| format!("({a}, {b})");
            out.push((
                "get_kamboola_yoga_planet_pairs".to_string(),
                vec![
                    YogaValue::Text(if *present { "True" } else { "False" }.to_string()),
                    YogaValue::Names(moon_pairs.iter().map(fmt_pair).collect()),
                    YogaValue::Names(related.iter().map(fmt_pair).collect()),
                ],
            ));
        }
        // gairi_kamboola / khallasara: oracle returns None -> absent.
        // duhphali_kutta: service arity mismatch swallowed -> absent.
        // radda: oracle references unimported `charts` -> NameError
        // swallowed by the service -> absent (typed field kept).
        let flatten_triples = |triples: &[(u8, u8, u8)]| -> Vec<YogaValue> {
            // utils.flatten_list([[planet,(p1,p2)], ...]) ->
            // [planet, (p1,p2), ...]; service renders ints bare and
            // tuples as name lists.
            let mut v = Vec::new();
            for &(p, a, b) in triples {
                v.push(YogaValue::Text(p.to_string()));
                v.push(YogaValue::Names(vec![pn(a as i64), pn(b as i64)]));
            }
            v
        };
        if !self.nakta.is_empty() {
            out.push((
                "get_nakta_yoga_planet_triples".to_string(),
                flatten_triples(&self.nakta),
            ));
        }
        if !self.yamaya.is_empty() {
            out.push((
                "get_yamaya_yoga_planet_triples".to_string(),
                flatten_triples(&self.yamaya),
            ));
        }
        // ishkavala_yoga / induvara_yoga: the service's dict lacks
        // 'L', both raise KeyError there and are swallowed -> absent.
        out
    }
}

/// `tajaka.both_planets_within_their_deeptamsa`: returns
/// `(within, ithasala_type)` with type 1 varthamaana, 3 bhavishya
/// (within ±1° of a deeptamsa edge), overridden to 2 poorna when
/// the degrees-in-sign are within 1° of each other. Rahu/Ketu
/// excluded (`(false, 0)`).
pub fn both_planets_within_their_deeptamsa(pos: &ChartPositions, p1: u8, p2: u8) -> (bool, i64) {
    if p1 >= 7 || p2 >= 7 {
        return (false, 0);
    }
    let d1 = pos.sign_degree(p1);
    let d2 = pos.sign_degree(p2);
    let (s1, e1) = deeptaamsa_range(p1, d1);
    let (s2, e2) = deeptaamsa_range(p2, d2);
    let chk1 = d1 >= s2 && d1 <= e2;
    let chk1_1 = !chk1 && ((d1 - s2).abs() <= 1.0 || (d1 - e2).abs() <= 1.0);
    let chk2 = d2 >= s1 && d2 <= e1;
    let chk2_1 = !chk2 && ((d2 - s1).abs() <= 1.0 || (d2 - e1).abs() <= 1.0);
    let mut within = chk1 && chk2;
    let mut typ: i64 = 0;
    if within {
        typ = 1;
    } else if (chk1 && chk2_1) || (chk2 && chk1_1) {
        typ = 3;
        within = true;
    }
    if (d1 - d2).abs() <= 1.0 {
        typ = 2;
    }
    (within, typ)
}

/// `tajaka.both_planets_approaching`: the faster planet (by
/// `order_of_planets_by_speed`) is less advanced in its sign than
/// the slower one.
pub fn both_planets_approaching(pos: &ChartPositions, p1: u8, p2: u8) -> bool {
    let faster = if speed_rank(p1) < speed_rank(p2) {
        p2
    } else {
        p1
    };
    let advanced = if pos.sign_degree(p1) < pos.sign_degree(p2) {
        p2
    } else {
        p1
    };
    (advanced == p2 && faster == p1) || (advanced == p1 && faster == p2)
}

/// `tajaka_yoga.ithasala_yoga`: aspect + deeptamsa + approaching.
pub fn ithasala_yoga(pos: &ChartPositions, p1: u8, p2: u8) -> (bool, i64) {
    let chk1 = planets_have_aspects(pos, p1, p2);
    let (chk2, typ) = both_planets_within_their_deeptamsa(pos, p1, p2);
    let chk3 = both_planets_approaching(pos, p1, p2);
    (chk1 && chk2 && chk3, typ)
}

/// `tajaka_yoga.eesarpha_yoga`: aspect + deeptamsa + not approaching.
pub fn eesarpha_yoga(pos: &ChartPositions, p1: u8, p2: u8) -> bool {
    let chk1 = planets_have_aspects(pos, p1, p2);
    let (chk2, _) = both_planets_within_their_deeptamsa(pos, p1, p2);
    let chk3 = both_planets_approaching(pos, p1, p2);
    chk1 && chk2 && !chk3
}

/// Sun..Saturn pairs in `itertools.combinations` order.
fn sun_to_saturn_pairs() -> Vec<(u8, u8)> {
    let mut v = Vec::new();
    for a in 0..7u8 {
        for b in a + 1..7u8 {
            v.push((a, b));
        }
    }
    v
}

/// `get_ithasala_yoga_planet_pairs` -> `(p1, p2, type)` triples.
pub fn get_ithasala_yoga_planet_pairs(pos: &ChartPositions) -> Vec<(u8, u8, i64)> {
    sun_to_saturn_pairs()
        .into_iter()
        .filter_map(|(a, b)| {
            let (ok, typ) = ithasala_yoga(pos, a, b);
            if ok {
                Some((a, b, typ))
            } else {
                None
            }
        })
        .collect()
}

/// `get_eesarpha_yoga_planet_pairs`.
pub fn get_eesarpha_yoga_planet_pairs(pos: &ChartPositions) -> Vec<(u8, u8)> {
    sun_to_saturn_pairs()
        .into_iter()
        .filter(|&(a, b)| eesarpha_yoga(pos, a, b))
        .collect()
}

/// `get_manahoo_yoga_planet_pairs` -> `(p1, p2, sign_index)`.
/// Preserves the oracle indexing: the "mars or saturn houses" list
/// is `[sign(planet 3), sign(planet 6)]` because the oracle reads
/// `planet_positions[3+1]` (Mercury, despite the variable name),
/// and the comparison longitude is `planet_positions[idx+1]`
/// (Sun for idx 0, Moon for idx 1).
pub fn get_manahoo_yoga_planet_pairs(pos: &ChartPositions) -> Vec<(u8, u8, usize)> {
    let iy_pairs = get_ithasala_yoga_planet_pairs(pos);
    let ms_houses = [pos.sign(3), pos.sign(6)];
    let mut out = Vec::new();
    for (p1, p2, _) in iy_pairs {
        let (faster_planet, faster_long) = if pos.sign_degree(p2) < pos.sign_degree(p1) {
            (p2, pos.sign_degree(p2))
        } else {
            (p1, pos.sign_degree(p1))
        };
        let faster_house = pos.sign(faster_planet);
        let (ds, de) = deeptaamsa_range(faster_planet, faster_long);
        if let Some(idx) = ms_houses.iter().position(|&h| h == faster_house) {
            let ms_long = pos.sign_degree(idx as u8); // planet_positions[idx+1]
            if ms_long > ds && ms_long < de {
                out.push((p1, p2, ms_houses[idx]));
            }
        }
    }
    out
}

/// `get_kamboola_yoga_planet_pairs` -> `(present, moon_pairs,
/// related_pairs)`. Preserves the oracle filter bug
/// `x == 1 or x == 1` (moon_pairs only pairs *starting* with the
/// Moon), and the related-pairs construction order
/// (for each kamboola planet, scan all ithasala pairs).
pub fn get_kamboola_yoga_planet_pairs(
    pos: &ChartPositions,
) -> (bool, Vec<(u8, u8)>, Vec<(u8, u8)>) {
    let iy_pairs: Vec<(u8, u8)> = get_ithasala_yoga_planet_pairs(pos)
        .into_iter()
        .map(|(a, b, _)| (a, b))
        .collect();
    let ky_pairs: Vec<(u8, u8)> = iy_pairs.iter().copied().filter(|&(x, _)| x == 1).collect();
    let mut ky_planets: Vec<u8> = iy_pairs
        .iter()
        .filter(|&&(x, _)| x == 1)
        .map(|&(_, y)| y)
        .collect();
    ky_planets.extend(iy_pairs.iter().filter(|&&(_, y)| y == 1).map(|&(x, _)| x));
    let mut iy_ky_pairs = Vec::new();
    for &kyp in &ky_planets {
        for pair in &iy_pairs {
            if kyp == pair.0 || kyp == pair.1 {
                iy_ky_pairs.push(*pair);
            }
        }
    }
    let present = iy_pairs
        .iter()
        .any(|pair| ky_planets.iter().any(|&k| k == pair.0 || k == pair.1));
    (present, ky_pairs, iy_ky_pairs)
}

/// `get_gairi_kamboola_yoga_planet_pairs`: oracle TODO stub
/// returning `None`; always empty.
pub fn get_gairi_kamboola_yoga_planet_pairs(_pos: &ChartPositions) -> Vec<(u8, u8)> {
    Vec::new()
}

/// `get_khallasara_yoga_planet_pairs`: oracle TODO stub returning
/// `None`; always empty.
pub fn get_khallasara_yoga_planet_pairs(_pos: &ChartPositions) -> Vec<(u8, u8)> {
    Vec::new()
}

/// `get_radda_yoga_planet_pairs`: ithasala pairs with a combust or
/// (positions-heuristic) retrograde or strength-weak member.
pub fn get_radda_yoga_planet_pairs(pos: &ChartPositions) -> Vec<(u8, u8)> {
    let iy_pairs: Vec<(u8, u8)> = get_ithasala_yoga_planet_pairs(pos)
        .into_iter()
        .map(|(a, b, _)| (a, b))
        .collect();
    let combust = crate::planets_in_combustion_positions(pos);
    let retro = crate::planets_in_retrograde_positions(pos);
    iy_pairs
        .into_iter()
        .filter(|&(x, y)| {
            combust.contains(&x)
                || combust.contains(&y)
                || retro.contains(&x)
                || retro.contains(&y)
                || HOUSE_STRENGTHS[x as usize][pos.sign(x)] < crate::STRENGTH_NEUTRAL
                || HOUSE_STRENGTHS[y as usize][pos.sign(y)] < 2
        })
        .collect()
}

/// `get_duhphali_kutta_yoga_planet_pairs` ported over positions
/// (the oracle takes `(jd, place)` and recomputes the same chart):
/// faster planet (by speed order) strong by strength and PVB,
/// slower planet weak on both. Note the service never surfaces
/// this group (wrong-arity call swallowed) — see
/// [`TajakaYogas::service_view`].
pub fn get_duhphali_kutta_yoga_planet_pairs(pos: &ChartPositions) -> Vec<(u8, u8)> {
    let iy_pairs: Vec<(u8, u8)> = get_ithasala_yoga_planet_pairs(pos)
        .into_iter()
        .map(|(a, b, _)| (a, b))
        .collect();
    let pvb = pancha_vargeeya_bala(pos);
    let mut out = Vec::new();
    for (x, y) in iy_pairs {
        let (faster, slower) = if speed_rank(x) < speed_rank(y) {
            (y, x)
        } else {
            (x, y)
        };
        if HOUSE_STRENGTHS[faster as usize][pos.sign(faster)] <= crate::STRENGTH_FRIEND {
            continue;
        }
        if pvb[faster as usize] <= 10.0 {
            continue;
        }
        if HOUSE_STRENGTHS[slower as usize][pos.sign(slower)] >= crate::STRENGTH_EXALTED {
            continue;
        }
        if pvb[slower as usize] >= 10.0 {
            continue;
        }
        out.push((x, y));
    }
    out
}

/// Shared nakta/yamaya candidate grouping
/// (`_get_nakta_triples`): group ithasala pairs by first element,
/// then by second, keeping groups of size > 1 (insertion order,
/// duplicates kept), emitting 2-combinations of each group's list.
fn nakta_groups(iy_pairs: &[(u8, u8, i64)]) -> Vec<(u8, Vec<(u8, u8)>)> {
    fn groups(
        pairs: &[(u8, u8)],
        key: fn(&(u8, u8)) -> u8,
        val: fn(&(u8, u8)) -> u8,
    ) -> Vec<(u8, Vec<(u8, u8)>)> {
        let mut order: Vec<u8> = Vec::new();
        let mut lists: Vec<Vec<u8>> = Vec::new();
        for &p in pairs {
            let k = key(&p);
            match order.iter().position(|&x| x == k) {
                Some(i) => lists[i].push(val(&p)),
                None => {
                    order.push(k);
                    lists.push(vec![val(&p)]);
                }
            }
        }
        let mut out = Vec::new();
        for (k, lst) in order.into_iter().zip(lists) {
            if lst.len() > 1 {
                let mut combos = Vec::new();
                for i in 0..lst.len() {
                    for j in i + 1..lst.len() {
                        combos.push((lst[i], lst[j]));
                    }
                }
                out.push((k, combos));
            }
        }
        out
    }
    let simple: Vec<(u8, u8)> = iy_pairs.iter().map(|&(a, b, _)| (a, b)).collect();
    let mut out = groups(&simple, |p| p.0, |p| p.1);
    out.extend(groups(&simple, |p| p.1, |p| p.0));
    out
}

/// `get_nakta_yoga_planet_triples` (typed): the grouped planet is
/// less advanced in its sign than both partners, and the partners
/// have no Tajaka aspect between them.
pub fn get_nakta_yoga_planet_triples(pos: &ChartPositions) -> Vec<(u8, u8, u8)> {
    let iy_pairs = get_ithasala_yoga_planet_pairs(pos);
    let mut out = Vec::new();
    for (planet, plist) in nakta_groups(&iy_pairs) {
        let p_long = pos.sign_degree(planet);
        for (p1, p2) in plist {
            if !planets_have_aspects(pos, p1, p2)
                && p_long < pos.sign_degree(p1)
                && p_long < pos.sign_degree(p2)
            {
                out.push((planet, p1, p2));
            }
        }
    }
    out
}

/// `get_yamaya_yoga_planet_triples` (typed): like nakta, but the
/// grouped planet is *more* advanced than both partners.
pub fn get_yamaya_yoga_planet_triples(pos: &ChartPositions) -> Vec<(u8, u8, u8)> {
    let iy_pairs = get_ithasala_yoga_planet_pairs(pos);
    let mut out = Vec::new();
    for (planet, plist) in nakta_groups(&iy_pairs) {
        let p_long = pos.sign_degree(planet);
        for (p1, p2) in plist {
            if !planets_have_aspects(pos, p1, p2)
                && p_long > pos.sign_degree(p1)
                && p_long > pos.sign_degree(p2)
            {
                out.push((planet, p1, p2));
            }
        }
    }
    out
}

/// `ishkavala_yoga` literal port: every planet (except the last
/// p_to_h value, mirroring the oracle's `values()[:-1]`) sits in a
/// kendra/panaphara *relative* house — as written in the oracle,
/// relative offsets are compared against absolute sign indexes
/// derived from the ascendant sign (marked "TODO Not Working"
/// there; preserved).
pub fn ishkavala_yoga(pos: &ChartPositions) -> bool {
    let asc = pos.lagna_sign();
    let slq: Vec<usize> = [1usize, 2, 4, 5, 7, 8, 10, 11]
        .iter()
        .map(|&h| (asc + h - 1) % 12)
        .collect();
    // p_to_h values in planet order 0..=8 (lagna excluded, as in
    // the planet->house dict the service builds), last dropped.
    let sph: Vec<usize> = pos
        .signs()
        .iter()
        .take(8)
        .map(|&h| (h + 12 - asc) % 12)
        .collect();
    sph.iter().all(|el| slq.contains(el))
}

/// `induvara_yoga` literal port (apoklima counterpart of
/// [`ishkavala_yoga`], same preserved quirks).
pub fn induvara_yoga(pos: &ChartPositions) -> bool {
    let asc = pos.lagna_sign();
    let slq: Vec<usize> = [3usize, 6, 9, 12]
        .iter()
        .map(|&h| (asc + h - 1) % 12)
        .collect();
    let sph: Vec<usize> = pos
        .signs()
        .iter()
        .take(8)
        .map(|&h| (h + 12 - asc) % 12)
        .collect();
    sph.iter().all(|el| slq.contains(el))
}

/// All Tajaka yoga detections over one chart's positions.
pub fn tajaka_yogas(pos: &ChartPositions) -> TajakaYogas {
    TajakaYogas {
        ithasala: get_ithasala_yoga_planet_pairs(pos),
        eesarpha: get_eesarpha_yoga_planet_pairs(pos),
        manahoo: get_manahoo_yoga_planet_pairs(pos),
        kamboola: get_kamboola_yoga_planet_pairs(pos),
        gairi_kamboola: get_gairi_kamboola_yoga_planet_pairs(pos),
        khallasara: get_khallasara_yoga_planet_pairs(pos),
        radda: get_radda_yoga_planet_pairs(pos),
        duhphali_kutta: get_duhphali_kutta_yoga_planet_pairs(pos),
        nakta: get_nakta_yoga_planet_triples(pos),
        yamaya: get_yamaya_yoga_planet_triples(pos),
        ishkavala: ishkavala_yoga(pos),
        induvara: induvara_yoga(pos),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChartPositions;

    fn delhi_pos() -> ChartPositions {
        ChartPositions {
            lons: [
                256.889783, 306.782481, 226.144113, 272.007354, 71.452499, 282.526930, 261.919973,
                294.725163, 114.725163,
            ],
            lagna_lon: 355.888558,
        }
    }

    #[test]
    fn delhi_1990_ithasala_matches_service_vector() {
        // parity/tajaka_vectors.json Delhi-1990 target 1990:
        // all seven pairs carry type 1 (rendered "Moon" by the
        // service's PLANETS-through mapping).
        let pos = delhi_pos();
        let got = get_ithasala_yoga_planet_pairs(&pos);
        assert_eq!(
            got,
            vec![
                (0, 1, 1),
                (0, 5, 1),
                (0, 6, 1),
                (1, 4, 1),
                (1, 5, 1),
                (2, 5, 1),
                (2, 6, 1)
            ]
        );
        assert_eq!(
            get_eesarpha_yoga_planet_pairs(&pos),
            vec![(0, 2), (0, 4), (1, 3)]
        );
    }

    #[test]
    fn delhi_1990_service_view_matches_vector() {
        let pos = delhi_pos();
        let yogas = tajaka_yogas(&pos);
        let view = yogas.service_view();
        let by_name: std::collections::HashMap<&str, &Vec<YogaValue>> =
            view.iter().map(|(k, v)| (k.as_str(), v)).collect();

        // Manahoo: [Sun,Venus,"9"], [Sun,Saturn,"Ketu"], [Mars,Venus,"9"]
        assert_eq!(
            by_name["get_manahoo_yoga_planet_pairs"],
            &vec![
                YogaValue::Names(vec!["Sun".into(), "Venus".into(), "9".into()]),
                YogaValue::Names(vec!["Sun".into(), "Saturn".into(), "Ketu".into()]),
                YogaValue::Names(vec!["Mars".into(), "Venus".into(), "9".into()]),
            ]
        );
        // Kamboola: ["True", ["(1, 4)","(1, 5)"], [7 related pairs]]
        let kam = by_name["get_kamboola_yoga_planet_pairs"].clone();
        assert_eq!(kam[0], YogaValue::Text("True".into()));
        assert_eq!(
            kam[1],
            YogaValue::Names(vec!["(1, 4)".into(), "(1, 5)".into()])
        );
        // Nakta flattened: ["1", ["Jupiter","Venus"]]
        assert!(by_name.contains_key("get_nakta_yoga_planet_triples"));
        assert_eq!(
            by_name["get_nakta_yoga_planet_triples"],
            &vec![
                YogaValue::Text("1".into()),
                YogaValue::Names(vec!["Jupiter".into(), "Venus".into()]),
            ]
        );
        // Duhphali/radda/gairi/khallasara/ishkavala/induvara absent
        // in view (service swallow paths; see module docs).
        for absent in [
            "get_gairi_kamboola_yoga_planet_pairs",
            "get_khallasara_yoga_planet_pairs",
            "get_duhphali_kutta_yoga_planet_pairs",
            "get_radda_yoga_planet_pairs",
            "ishkavala_yoga",
            "induvara_yoga",
        ] {
            assert!(!by_name.contains_key(absent), "{absent} leaked into view");
        }
    }

    #[test]
    fn aspect_kinds_symmetric() {
        // Benefic {2,4,8,10}, malefic {0,3,6,9}, neutral {1,11}.
        use crate::{aspect_kind, AspectKind};
        assert_eq!(aspect_kind(0, 4), AspectKind::Benefic);
        assert_eq!(aspect_kind(0, 0), AspectKind::Malefic);
        assert_eq!(aspect_kind(0, 11), AspectKind::Neutral);
        assert_eq!(aspect_kind(0, 5), AspectKind::None);
    }

    #[test]
    fn synthetic_chart_getters_do_not_panic() {
        // The oracle's own __main__ smoke chart.
        let pos = ChartPositions {
            lons: [25.0, 20.0, 225.0, 23.0, 106.0, 73.0, 0.0, 0.0, 180.0],
            lagna_lon: 35.0,
        };
        let yogas = tajaka_yogas(&pos);
        let _ = yogas.service_view();
        let _ = ishkavala_yoga(&pos);
        let _ = induvara_yoga(&pos);
        let _ = get_duhphali_kutta_yoga_planet_pairs(&pos);
        let _ = get_radda_yoga_planet_pairs(&pos);
        let _ = get_kamboola_yoga_planet_pairs(&pos);
    }
}
