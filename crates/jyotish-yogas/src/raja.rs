// SPDX-License-Identifier: AGPL-3.0-or-later
//! Raja yoga pair checkers — ported from
//! `jhora/horoscope/chart/raja_yoga.py` (`get_raja_yoga_pairs`,
//! `get_raja_yoga_details`, the three catalogue checkers in
//! `lang/raja_yoga_msgs_en.json`) and
//! `raja_yoga_bv_raman._raja_yoga_245_calculation`.
//!
//! Reachability note: `Horoscope.get_ava_saha_yoga_info_for_chart`
//! calls none of these (it only computes yogi/avayogi sphutas).
//! They are exposed as their own clearly-labelled API, mirroring
//! the `*_from_planet_positions` entry points (lords via
//! `house_owner_from_planet_positions`, association via the
//! engine's conjugation / mutual-drishti / exchange rules).

use crate::chart::{names_of, Chart, ChartPosition};
use crate::classical::DetectedYoga;
use crate::helpers::*;

fn association(view: &View, lord1: u8, lord2: u8) -> bool {
    // (1) conjoined
    if view.sign_of(lord1).is_some() && view.sign_of(lord1) == view.sign_of(lord2) {
        return true;
    }
    // NOTE: Python's mutual-drishti branch (2) can never fire:
    // `_check_association_from_planet_positions` tests
    // `str(lord) in graha_drishti_of_the_planet(...)` where the
    // list contains ints — always False. Replicated by omission.
    // (3) parivartana exchange (owners from planet positions)
    let (Some(s1), Some(s2)) = (view.sign_of(lord1), view.sign_of(lord2)) else {
        return false;
    };
    owner_pp(view, s2) == Some(lord1) && owner_pp(view, s1) == Some(lord2)
}

/// Raja yoga planet pairs (`get_raja_yoga_pairs_from_planet_positions`):
/// a kendra lord and a trine lord (lagna lord counts for both) that
/// are associated by conjunction, mutual graha drishti, or exchange.
/// Returns sorted planet-id pairs.
pub fn raja_yoga_pairs(positions: &[ChartPosition], lagna_sign: usize) -> Vec<(u8, u8)> {
    let chart = Chart::from_positions(positions);
    let view = View::from_chart(&chart, lagna_sign % 12);
    let lagna = lagna_sign % 12;
    let mut lords_q: Vec<u8> = Vec::new();
    for h in quadrants(lagna) {
        if let Some(l) = owner_pp(&view, h) {
            if !lords_q.contains(&l) {
                lords_q.push(l);
            }
        }
    }
    let mut lords_t: Vec<u8> = Vec::new();
    for h in trines(lagna) {
        if let Some(l) = owner_pp(&view, h) {
            if !lords_t.contains(&l) {
                lords_t.push(l);
            }
        }
    }
    let mut pairs: Vec<(u8, u8)> = Vec::new();
    for &q in &lords_q {
        for &l in &lords_t {
            if q == l {
                continue;
            }
            let pair = (q.min(l), q.max(l));
            if !pairs.contains(&pair) && association(&view, pair.0, pair.1) {
                pairs.push(pair);
            }
        }
    }
    pairs.sort_unstable();
    pairs
}

fn dharma_karmadhipati(view: &View, lagna: usize, p1: u8, p2: u8) -> bool {
    let lords = [
        owner_pp(view, from(lagna, 8)),
        owner_pp(view, from(lagna, 9)),
    ];
    [p1, p2].iter().all(|&rp| lords.contains(&Some(rp)))
}

fn vipareetha(view: &View, lagna: usize, p1: u8, p2: u8) -> Option<&'static str> {
    let dust = dushthanas(lagna);
    let in_dust = |p: u8| view.sign_of(p).is_some_and(|s| dust.contains(&s));
    if !(in_dust(p1) && in_dust(p2)) {
        return None;
    }
    let s1 = view.sign_of(p1)?;
    let subtype = if s1 == from(lagna, 7) {
        "Saral Raja Yoga"
    } else if s1 == from(lagna, 11) {
        "Vimal Raja Yoga"
    } else {
        "Harsh Raja Yoga"
    };
    Some(subtype)
}

fn neecha_bhanga(view: &View, nav: &View, lagna: usize, p1: u8, p2: u8) -> bool {
    let (Some(r1), Some(r2)) = (view.sign_of(p1), view.sign_of(p2)) else {
        return false;
    };
    let lord1 = owner_pp(view, r1);
    let lord2 = owner_pp(view, r2);
    let (Some(lord1), Some(lord2)) = (lord1, lord2) else {
        return false;
    };
    let moon = view.sign_of(MOON);
    let kendra_moon: Vec<usize> = moon.map(|m| quadrants(m).to_vec()).unwrap_or_default();
    let rule1 = |p: u8, rp_rasi: usize, rp_lord: u8| -> bool {
        if strength(p, rp_rasi) != DEBILITATED {
            return false;
        }
        let Some(lord_sign) = view.sign_of(rp_lord) else {
            return false;
        };
        strength(rp_lord, lord_sign) == EXALTED || kendra_moon.contains(&lord_sign)
    };
    if rule1(p1, r1, lord1) || rule1(p2, r2, lord2) {
        return true;
    }
    // Rule 2: conjoined exalted + debilitated (exaltation is == EXALTED,
    // not >=: own-sign strength 5 is not exaltation).
    let rule2 = |pa: u8, ra: usize, pb: u8, rb: usize| -> bool {
        strength(pa, ra) == EXALTED && strength(pb, rb) == DEBILITATED
    };
    if r1 == r2 && (rule2(p1, r1, p2, r2) || rule2(p2, r2, p1, r1)) {
        return true;
    }
    // Rule 3: debilitated planet aspected (graha drishti) by the
    // lord of the sign it occupies.
    let rule3 = |p: u8, rp_rasi: usize, rp_lord: u8| -> bool {
        strength(p, rp_rasi) == DEBILITATED && graha_drishti_of_planet(view, rp_lord).contains(&p)
    };
    if rule3(p1, r1, lord1) || rule3(p2, r2, lord2) {
        return true;
    }
    // Rule 4: debilitated planet deep-debilitated in navamsa longitude.
    let rule4 = |p: u8| -> bool {
        match (nav.sign_of(p), nav.longitude_of(p)) {
            (Some(_), Some(lon)) if p <= SATURN => {
                (lon - DEEP_DEBILITATION_LON[p as usize]).abs() <= 1.0
            }
            (Some(s), _) => strength(p, s) == DEBILITATED,
            _ => false,
        }
    };
    if rule4(p1) || rule4(p2) {
        return true;
    }
    // Rule 5: planet exaltable in the debilitated planet's sign
    // placed in kendra from lagna or Moon.
    let kendra_lagna: Vec<usize> = quadrants(lagna).to_vec();
    let rule5 = |pa: u8, ra: usize, pb: u8, rb: usize| -> bool {
        if pa > SATURN {
            return false;
        }
        let deep_deb = view
            .longitude_of(pa)
            .is_some_and(|lon| (lon - DEEP_DEBILITATION_LON[pa as usize]).abs() <= 1.0);
        if !deep_deb {
            return false;
        }
        if strength(pb, ra) != EXALTED {
            return false;
        }
        kendra_lagna.contains(&rb) || kendra_moon.contains(&rb)
    };
    rule5(p1, r1, p2, r2) || rule5(p2, r2, p1, r1)
}

/// Detect the three catalogue raja yogas over all raja-yoga pairs,
/// mirroring `get_raja_yoga_details` exactly — including its
/// engine bug: the driver builds its lagna entry via
/// `dasavarga_from_long(ascendant(jd)[1], 1)` where `ascendant()[1]`
/// is the in-sign degree, so the lagna sign used throughout the
/// details computation is always 0 (Aries). Pair generation and
/// all three checks therefore use lagna 0 here; the `lagna_sign`
/// argument is retained for API symmetry (and documented as
/// ignored). [`raja_yoga_pairs`] keeps the direct
/// `get_raja_yoga_pairs_from_planet_positions` semantics with the
/// caller's true lagna. Names are the catalogue keys
/// (`dharma_karmadhipati_raja_yoga`, `vipareetha_raja_yoga`,
/// `neecha_bhanga_raja_yoga`); the vipareetha subtype
/// (Harsh/Saral/Vimal) is appended to `planets` after the pair.
pub fn detect_raja_yogas(positions: &[ChartPosition], lagna_sign: usize) -> Vec<DetectedYoga> {
    let _ = lagna_sign;
    // Preserve the PyJHora driver's lagna-0 quirk for parity callers.
    detect_raja_yogas_for_lagna_inner(positions, 0)
}

/// Correct-lagna variant of [`detect_raja_yogas`] for user-facing API/UI
/// callers (the parity wrapper above intentionally reproduces the
/// PyJHora `get_raja_yoga_details` lagna-0 quirk).
pub fn detect_raja_yogas_for_lagna(
    positions: &[ChartPosition],
    lagna_sign: usize,
) -> Vec<DetectedYoga> {
    detect_raja_yogas_for_lagna_inner(positions, lagna_sign % 12)
}

fn detect_raja_yogas_for_lagna_inner(
    positions: &[ChartPosition],
    lagna: usize,
) -> Vec<DetectedYoga> {
    let chart = Chart::from_positions(positions);
    let view = View::from_chart(&chart, lagna);
    let nav = navamsa_view(&view, lagna, chart.lagna_degree);
    let pairs = raja_yoga_pairs(positions, lagna);
    let mut out = Vec::new();
    let mut dharmakarma: Vec<u8> = Vec::new();
    let mut vipareetha_sub: Option<&'static str> = None;
    let mut vip_planets: Vec<u8> = Vec::new();
    let mut neecha: Vec<u8> = Vec::new();
    for &(p1, p2) in &pairs {
        if dharma_karmadhipati(&view, lagna, p1, p2) {
            for p in [p1, p2] {
                if !dharmakarma.contains(&p) {
                    dharmakarma.push(p);
                }
            }
        }
        if let Some(sub) = vipareetha(&view, lagna, p1, p2) {
            if vipareetha_sub.is_none() {
                vipareetha_sub = Some(sub);
            }
            for p in [p1, p2] {
                if !vip_planets.contains(&p) {
                    vip_planets.push(p);
                }
            }
        }
        if neecha_bhanga(&view, &nav, lagna, p1, p2) {
            for p in [p1, p2] {
                if !neecha.contains(&p) {
                    neecha.push(p);
                }
            }
        }
    }
    if !dharmakarma.is_empty() {
        out.push(DetectedYoga {
            name: "dharma_karmadhipati_raja_yoga".to_string(),
            planets: names_of(&dharmakarma),
        });
    }
    if let Some(sub) = vipareetha_sub {
        let mut planets = names_of(&vip_planets);
        planets.push(sub.to_string());
        out.push(DetectedYoga {
            name: "vipareetha_raja_yoga".to_string(),
            planets,
        });
    }
    if !neecha.is_empty() {
        out.push(DetectedYoga {
            name: "neecha_bhanga_raja_yoga".to_string(),
            planets: names_of(&neecha),
        });
    }
    out
}

/// BV Raman raja yoga 245 (`raja_yoga_bv_raman._raja_yoga_245_calculation`):
/// (a) >=3 planets exalted (strength == EXALTED), else (b) >=3
/// planets in own house (strength == OWNER_RULER) occupying
/// kendras. Returns the condition flag and the qualifying planets
/// (Python returns the first condition's planets when it holds).
pub fn raja_yoga_245(positions: &[ChartPosition], lagna_sign: usize) -> (bool, Vec<String>) {
    let chart = Chart::from_positions(positions);
    let view = View::from_chart(&chart, lagna_sign % 12);
    let exalted: Vec<u8> = (0..=8u8)
        .filter(|&p| view.sign_of(p).is_some_and(|s| strength(p, s) == EXALTED))
        .collect();
    if exalted.len() >= 3 {
        return (true, names_of(&exalted));
    }
    let kendras = quadrants(lagna_sign % 12);
    let own: Vec<u8> = (0..=8u8)
        .filter(|&p| {
            view.sign_of(p)
                .is_some_and(|s| strength(p, s) == OWNER_RULER && kendras.contains(&s))
        })
        .collect();
    (own.len() >= 3, names_of(&own))
}
