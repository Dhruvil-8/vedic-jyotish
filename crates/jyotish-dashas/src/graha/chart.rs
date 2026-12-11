// SPDX-License-Identifier: AGPL-3.0-or-later
//! Chart-level helpers shared by the bespoke graha dasha systems
//! (Module 4b): sign/degree decomposition of the nine graha longitudes,
//! the `house.py` stronger-planet / stronger-rasi rule cascade, raasi
//! drishti, graha drishti, and the const tables those rules consult.
//!
//! Python sources mirrored here:
//! * `jhora/const.py`: `house_owners`, `house_strengths_of_planets`
//!   (with `_EXALTED_UCCHAM = 4`, `_DEBILITATED_NEECHAM = 0`,
//!   `_ENEMY = 1`, `_OWNER_RULER = 5`), `movable_signs`, `fixed_signs`,
//!   `dual_signs`, `odd_signs`, `even_signs`, `houses_of_rahu_kethu`,
//!   `graha_drishti`.
//! * `jhora/horoscope/chart/house.py`: `stronger_planet_from_planet_positions`
//!   (lines 387-454), `_stronger_planet_new` (455-577),
//!   `stronger_rasi` (744-842), `stronger_rasi_from_planet_positions`
//!   (723-742), `house_owner_from_planet_positions` (940-953),
//!   `_get_raasi_drishti*` (255-288), `aspected_planets_of_the_raasi`
//!   (350-356), `graha_drishti_from_chart` (206-232),
//!   `quadrants/panapharas/apoklimas_of_the_raasi` (89-92) and
//!   `get_relative_house_of_planet` (line 32).
//! * `charts.stronger_planet_from_list_of_planets` folds pairs with
//!   `functools.cmp_to_key`; Rust uses a champion fold (see
//!   [`stronger_from_list`]) — identical when the pairwise relation is
//!   transitive, the only sane reading when it is not.

/// `const.house_owners`: lord (planet id) of each sign 0..=11.
pub(crate) const HOUSE_OWNERS: [u8; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// Strength code when a planet is exalted in a sign (`_EXALTED_UCCHAM`).
pub(crate) const EXALTED: i32 = 4;
/// Strength code when a planet is debilitated in a sign (`_DEBILITATED_NEECHAM`).
pub(crate) const DEBILITATED: i32 = 0;
/// Strength code when a planet is in an enemy sign (`_ENEMY`).
pub(crate) const ENEMY: i32 = 1;
/// Strength code when a planet owns a sign (`_OWNER_RULER`).
pub(crate) const OWNER: i32 = 5;

/// `const.house_strengths_of_planets[p][sign]`, p = 0..=8 (Sun..Ketu).
pub(crate) const HOUSE_STRENGTHS: [[i32; 12]; 9] = [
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

/// `const.movable_signs` = [0, 3, 6, 9].
pub(crate) const MOVABLE_SIGNS: [usize; 4] = [0, 3, 6, 9];
/// `const.fixed_signs` = [1, 4, 7, 10].
pub(crate) const FIXED_SIGNS: [usize; 4] = [1, 4, 7, 10];
/// `const.dual_signs` = [2, 5, 8, 11].
pub(crate) const DUAL_SIGNS: [usize; 4] = [2, 5, 8, 11];
/// `const.odd_signs` = [0, 2, 4, 6, 8, 10].
pub(crate) const ODD_SIGNS: [usize; 6] = [0, 2, 4, 6, 8, 10];
/// `const.even_signs` = [1, 3, 5, 7, 9, 11].
pub(crate) const EVEN_SIGNS: [usize; 6] = [1, 3, 5, 7, 9, 11];

/// Pseudo planet id for the Lagna in the stronger-planet helpers
/// (Python `const._ascendant_symbol == 'L'`).
pub(crate) const LAGNA_ID: u8 = 9;

/// Graha drishti house offsets (1-based, inclusive) by planet id:
/// `const.graha_drishti = {0:[7],1:[7],2:[4,7,8],3:[7],4:[5,7,9],5:[7],6:[3,7,10],7:[7],8:[7]}`.
pub(crate) fn graha_drishti_offsets(planet: u8) -> &'static [usize] {
    match planet {
        2 => &[4, 7, 8],
        4 => &[5, 7, 9],
        6 => &[3, 7, 10],
        _ => &[7],
    }
}

/// Signs aspected (graha drishti) by `planet` placed in `sign`:
/// `[(h + sign - 1) % 12 for h in graha_drishti[planet]]`.
pub(crate) fn graha_aspected_signs(planet: u8, sign: usize) -> Vec<usize> {
    graha_drishti_offsets(planet)
        .iter()
        .map(|&h| (h + sign - 1) % 12)
        .collect()
}

/// Raasi drishti of a sign (`house._get_raasi_drishti`):
/// movable signs aspect the fixed signs that are not adjacent to them,
/// fixed signs aspect the movable signs not adjacent, dual signs
/// aspect the other dual signs.
pub(crate) fn raasi_drishti(sign: usize) -> Vec<usize> {
    if MOVABLE_SIGNS.contains(&sign) {
        FIXED_SIGNS
            .iter()
            .copied()
            .filter(|&fs| fs as i64 != sign as i64 + 1 && fs as i64 != sign as i64 - 1)
            .collect()
    } else if FIXED_SIGNS.contains(&sign) {
        MOVABLE_SIGNS
            .iter()
            .copied()
            .filter(|&ms| ms as i64 != sign as i64 + 1 && ms as i64 != sign as i64 - 1)
            .collect()
    } else {
        DUAL_SIGNS
            .iter()
            .copied()
            .filter(|&ms| ms != sign)
            .collect()
    }
}

/// Kendra (quadrant) signs of `raasi`: `[r, r+3, r+6, r+9] % 12`.
pub(crate) fn kendra_signs(raasi: usize) -> [usize; 4] {
    let r = raasi % 12;
    [r, (r + 3) % 12, (r + 6) % 12, (r + 9) % 12]
}

/// Panaphara signs of `raasi`: kendras of `raasi + 1`.
pub(crate) fn panaphara_signs(raasi: usize) -> [usize; 4] {
    kendra_signs((raasi + 1) % 12)
}

/// Apoklima signs of `raasi`: kendras of `raasi + 2`.
pub(crate) fn apoklima_signs(raasi: usize) -> [usize; 4] {
    kendra_signs((raasi + 2) % 12)
}

/// Relative house (1-based) of `planet_sign` from `from_house`:
/// `(planet_house + 12 - from_house) % 12 + 1`.
pub(crate) fn relative_house(from_house: usize, planet_house: usize) -> usize {
    (planet_house + 12 - from_house) % 12 + 1
}

/// A D1 chart: sidereal longitudes (normalised 0..360) of Sun..Ketu plus
/// the lagna longitude. Signs/degrees-in-sign are derived exactly as
/// Python's `divisional_chart(..., 1)` rows `(sign, longitude_in_sign)`.
#[derive(Debug, Clone)]
pub(crate) struct Chart {
    pub(crate) lons: [f64; 9],
    pub(crate) lagna_lon: f64,
}

impl Chart {
    pub(crate) fn new(lons: [f64; 9], lagna_lon: f64) -> Self {
        Chart { lons, lagna_lon }
    }

    /// Sign (0..=11) occupied by planet `p` (0..=8), or the lagna sign
    /// for [`LAGNA_ID`].
    pub(crate) fn sign_of(&self, p: u8) -> usize {
        if p == LAGNA_ID {
            self.lagna_sign()
        } else {
            (self.lons[p as usize].rem_euclid(360.0) / 30.0).floor() as usize % 12
        }
    }

    /// Longitude within its sign (0..30) of planet `p` / the lagna.
    pub(crate) fn deg_in_sign(&self, p: u8) -> f64 {
        if p == LAGNA_ID {
            self.lagna_lon.rem_euclid(360.0) % 30.0
        } else {
            self.lons[p as usize].rem_euclid(360.0) % 30.0
        }
    }

    pub(crate) fn lagna_sign(&self) -> usize {
        (self.lagna_lon.rem_euclid(360.0) / 30.0).floor() as usize % 12
    }

    /// Entries (planet ids 0..=8, plus lagna when `include_lagna`) in a
    /// sign, in Python `planet_positions` order (L first when included,
    /// then Sun..Ketu as in `get_house_planet_list...` construction).
    pub(crate) fn planets_in_sign(&self, sign: usize, include_lagna: bool) -> Vec<u8> {
        let mut out = Vec::new();
        if include_lagna && self.lagna_sign() == sign {
            out.push(LAGNA_ID);
        }
        for p in 0..=8u8 {
            if self.sign_of(p) == sign {
                out.push(p);
            }
        }
        out
    }

    /// Count of entries (planets, and the lagna if `include_lagna`)
    /// whose sign is `sign` — the `p_to_h.values()` count of
    /// `_stronger_planet_new` Rule-1 (Python's map includes 'L').
    fn occupants_count(&self, sign: usize, include_lagna: bool) -> usize {
        let mut n = 0;
        for p in 0..=8u8 {
            if self.sign_of(p) == sign {
                n += 1;
            }
        }
        if include_lagna && self.lagna_sign() == sign {
            n += 1;
        }
        n
    }

    /// Planets (0..=8) whose sign has raasi drishti on `sign`
    /// (`aspected_planets_of_the_raasi`, raasi-drishti flavour):
    /// `[key for key, value in arp.items() if raasi in value]` where
    /// `arp[p] = raasi_drishti(sign_of(p))`.
    pub(crate) fn raasi_aspected_planets(&self, sign: usize) -> Vec<u8> {
        (0..=8u8)
            .filter(|&p| raasi_drishti(self.sign_of(p)).contains(&sign))
            .collect()
    }

    /// Planets (0..=8) aspecting `planet` by graha drishti
    /// (`aspected_planets_of_the_planet`): planets sitting in any sign
    /// in `graha_aspected_signs(planet, sign_of(planet))`.
    pub(crate) fn graha_aspected_by(&self, planet: u8) -> Vec<u8> {
        let targets = graha_aspected_signs(planet, self.sign_of(planet));
        (0..=8u8)
            .filter(|&p| targets.contains(&self.sign_of(p)))
            .collect()
    }

    /// `house.house_owner_from_planet_positions`: Scorpio's lord is the
    /// stronger of Mars/Ketu, Aquarius' the stronger of Saturn/Rahu
    /// (the `*_owner_for_dhasa_calculations` overrides are `None` in
    /// `const.py` defaults); other signs use `HOUSE_OWNERS`.
    pub(crate) fn house_owner(&self, sign: usize) -> u8 {
        match sign {
            7 => self.stronger_planet(2, 8),
            10 => self.stronger_planet(6, 7),
            s => HOUSE_OWNERS[s],
        }
    }

    /// `house.stronger_planet_from_planet_positions(planet1, planet2)`
    /// for planet ids 0..=8 or [`LAGNA_ID`].
    pub(crate) fn stronger_planet(&self, planet1: u8, planet2: u8) -> u8 {
        if planet1 == planet2 {
            return planet1;
        }
        if planet1 == LAGNA_ID || planet2 == LAGNA_ID {
            let (lagna_p, other_p) = if planet1 == LAGNA_ID {
                (planet1, planet2)
            } else {
                (planet2, planet1)
            };
            let sr = self.stronger_rasi(self.lagna_sign(), self.sign_of(other_p));
            return if sr == self.lagna_sign() {
                lagna_p
            } else {
                other_p
            };
        }
        if let Some(w) = self.stronger_planet_new(planet1, planet2) {
            return w;
        }
        // Rule 5(b): greater longitude-in-sign wins (ties -> planet2,
        // matching the Python `else` branch).
        if self.deg_in_sign(planet1) > self.deg_in_sign(planet2) {
            planet1
        } else {
            planet2
        }
    }

    /// `_stronger_planet_new`: basic Rahu/Ketu-lordship rule, then
    /// Rule-1 co-planet count, Rule-2 Mercury/Jupiter/dispositor
    /// conjoin+aspect count, Rule-3 exaltation, Rule-4 sign modality.
    /// `None` when no rule decides (Python falls through to Rule-5).
    fn stronger_planet_new(&self, planet1: u8, planet2: u8) -> Option<u8> {
        if planet1 == planet2 {
            return Some(planet1);
        }
        let h1 = self.sign_of(planet1);
        let h2 = self.sign_of(planet2);
        const RAHU_OR_KETU: [u8; 2] = [7, 8];
        // const.houses_of_rahu_kethu = {7: 10, 8: 7}
        let lord_house = if RAHU_OR_KETU.contains(&planet1) {
            if planet1 == 7 {
                10
            } else {
                7
            }
        } else if RAHU_OR_KETU.contains(&planet2) {
            if planet2 == 7 {
                10
            } else {
                7
            }
        } else {
            usize::MAX
        };
        if (RAHU_OR_KETU.contains(&planet2) || RAHU_OR_KETU.contains(&planet1))
            && h1 == lord_house
            && h2 != lord_house
        {
            return Some(planet2);
        }
        if (RAHU_OR_KETU.contains(&planet2) || RAHU_OR_KETU.contains(&planet1))
            && h2 == lord_house
            && h1 != lord_house
        {
            return Some(planet1);
        }
        // Rule-1: more co-planets (lagna included in Python's p_to_h).
        let c1 = self.occupants_count(h1, true) - 1;
        let c2 = self.occupants_count(h2, true) - 1;
        if c1 > c2 {
            return Some(planet1);
        }
        if c2 > c1 {
            return Some(planet2);
        }
        // Rule-2: Mercury/Jupiter/dispositor conjoining or aspecting.
        let count_for = |p: u8, h: usize| -> usize {
            let dispositor = HOUSE_OWNERS[h];
            let mut n = 0;
            for q in [3u8, 4u8, dispositor] {
                if self.sign_of(q) == h {
                    n += 1;
                }
            }
            let aspects = self.raasi_aspected_planets(h);
            for q in [3u8, 4u8, dispositor] {
                if aspects.contains(&q) {
                    n += 1;
                }
            }
            let _ = p;
            n
        };
        let r1 = count_for(planet1, h1);
        let r2 = count_for(planet2, h2);
        if r1 > r2 {
            return Some(planet1);
        }
        if r2 > r1 {
            return Some(planet2);
        }
        // Rule-3: exalted planet wins. Python `house.py:541-549`:
        // planet1's clause compares `s1 > s2` (live), but planet2's
        // clause compares `s2 > s2` against itself — dead code, so
        // an exalted planet2 never wins here. The dead comparison is
        // preserved verbatim below (annual/rasi/chart crates carry
        // the same branch); substituting `s2 > s1` would flip
        // co-lord ownership and dasha seed folds on the cell where
        // Rule-2 ties and planet2 is exalted.
        let s1 = HOUSE_STRENGTHS[planet1 as usize][h1];
        let s2 = HOUSE_STRENGTHS[planet2 as usize][h2];
        if s1 == EXALTED && s1 > s2 {
            return Some(planet1);
        }
        #[allow(unused_comparisons, clippy::eq_op)]
        {
            if s2 == EXALTED && s2 > s2 {
                return Some(planet2);
            }
        }
        // Rule-4: dual > fixed > movable.
        let m1 = modality_rank(h1);
        let m2 = modality_rank(h2);
        if m1 > m2 {
            return Some(planet1);
        }
        if m2 > m1 {
            return Some(planet2);
        }
        None
    }

    /// `house.stronger_rasi_from_planet_positions` (signs 0..=11).
    pub(crate) fn stronger_rasi(&self, rasi1: usize, rasi2: usize) -> usize {
        if let Some(s) = self.stronger_rasi_rules(rasi1, rasi2) {
            return s;
        }
        // Rule-6: sign whose lord is more advanced in its sign wins.
        let lord1 = self.house_owner(rasi1);
        let lord2 = self.house_owner(rasi2);
        if self.deg_in_sign(lord1) > self.deg_in_sign(lord2) {
            rasi1
        } else {
            rasi2
        }
    }

    /// `house.stronger_rasi` Rules 1-5; `None` when undecided.
    fn stronger_rasi_rules(&self, rasi1: usize, rasi2: usize) -> Option<usize> {
        // Rule-1: more planets (lagna excluded) in the sign.
        let cnt = |sign: usize| -> usize { (0..=8u8).filter(|&p| self.sign_of(p) == sign).count() };
        let (c1, c2) = (cnt(rasi1), cnt(rasi2));
        if c1 > c2 {
            return Some(rasi1);
        }
        if c2 > c1 {
            return Some(rasi2);
        }
        // Rule-2: Mercury/Jupiter/dispositor in or aspecting the sign.
        let count_for = |sign: usize| -> usize {
            let lord = HOUSE_OWNERS[sign];
            let mut n = 0;
            for q in [3u8, 4u8, lord] {
                if self.sign_of(q) == sign {
                    n += 1;
                }
            }
            let aspects = self.raasi_aspected_planets(sign);
            for q in [3u8, 4u8, lord] {
                n += aspects.iter().filter(|&&a| a == q).count();
            }
            n
        };
        let (r1, r2) = (count_for(rasi1), count_for(rasi2));
        if r1 > r2 {
            return Some(rasi1);
        }
        if r2 > r1 {
            return Some(rasi2);
        }
        // Rule-3: sign containing an exalted planet (and other not).
        let exalted_in = |sign: usize| -> usize {
            (0..=8u8)
                .filter(|&p| {
                    self.sign_of(p) == sign && HOUSE_STRENGTHS[p as usize][sign] == EXALTED
                })
                .count()
        };
        let (e1, e2) = (exalted_in(rasi1), exalted_in(rasi2));
        if e1 > 0 && e2 == 0 {
            return Some(rasi1);
        }
        if e2 > 0 && e1 == 0 {
            return Some(rasi2);
        }
        // Rule-4: lord in a sign of opposite oddity wins.
        let lord1 = HOUSE_OWNERS[rasi1];
        let lord2 = HOUSE_OWNERS[rasi2];
        let oddity = |rasi: usize, lord: u8| -> bool {
            let ls = self.sign_of(lord);
            (ODD_SIGNS.contains(&rasi) && EVEN_SIGNS.contains(&ls))
                || (EVEN_SIGNS.contains(&rasi) && ODD_SIGNS.contains(&ls))
        };
        let (o1, o2) = (oddity(rasi1, lord1), oddity(rasi2, lord2));
        if o1 && !o2 {
            return Some(rasi1);
        }
        if o2 && !o1 {
            return Some(rasi2);
        }
        // Rule-5: dual > fixed > movable.
        let (m1, m2) = (modality_rank(rasi1), modality_rank(rasi2));
        if m1 > m2 {
            return Some(rasi1);
        }
        if m2 > m1 {
            return Some(rasi2);
        }
        None
    }

    /// `stronger_planet_from_list_of_planets`: strongest of `list`
    /// (champion fold over [`Chart::stronger_planet`]; Python sorts
    /// with the pairwise comparator — same winner when transitive).
    /// Panics on an empty list like the Python `sorted(...)[0]`.
    pub(crate) fn stronger_from_list(&self, list: &[u8]) -> u8 {
        assert!(!list.is_empty(), "stronger_from_list: empty list");
        let mut winner = list[0];
        for &cand in &list[1..] {
            if cand != winner && self.stronger_planet(cand, winner) == cand {
                winner = cand;
            }
        }
        winner
    }
}

/// Dual (3) > fixed (2) > movable (1) (`_mod_rank`).
pub(crate) fn modality_rank(sign: usize) -> i32 {
    if DUAL_SIGNS.contains(&sign) {
        3
    } else if FIXED_SIGNS.contains(&sign) {
        2
    } else {
        1
    }
}
