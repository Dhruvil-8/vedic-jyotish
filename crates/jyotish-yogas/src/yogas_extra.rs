// SPDX-License-Identifier: AGPL-3.0-or-later
//! Extended classical checkers — the remainder of the
//! `jhora/horoscope/chart/yoga.py` catalogue (from `gaja_kesari_yoga`
//! onward in `lang/yoga_msgs_en.json` order), ported from the
//! `*_from_planet_positions` entry points and their
//! `_calculation` helpers. See `classical.rs` for the first segment
//! and for the shared conventions (0-based houses, fresh-call
//! benefic semantics, Python quirks replicated literally).
//!
//! Two evaluation modes share these implementations:
//! * planet-positions mode (`catalogue = false`, used by
//!   `detect_classical_yogas`): mirrors `*_from_planet_positions`,
//!   where benefic/malefic sets come from the chart
//!   (`_get_natural_benefics`: Jupiter+Venus, plus Mercury when
//!   benefic; malefics = `const.natural_malefics`).
//! * catalogue mode (`catalogue = true`, used by
//!   `detect_classical_yogas_catalogue` /
//!   `detect_classical_yogas_with_tithi`): mirrors the
//!   `*_from_jd_place` wrappers iterated by
//!   `yoga.get_yoga_details`. Wrappers that recompute benefics via
//!   `charts.benefics*` (tithi-dependent, see `helpers`) override
//!   the chart sets for the checkers flagged `jd` at the call site;
//!   all other aspects (positions, navamsa via `charts.navamsa_chart`
//!   equivalence) are identical. Checkers whose jd wrapper needs
//!   Maandi/Gulika-sign or day/night inputs are excluded from the
//!   automatic catalogue mode and documented in `classical.rs`;
//!   their pure cores are exposed as explicit-input variants
//!   (`*_with_maandi`, `*_with_gulika`, `*_with_inputs`) plus
//!   [`maandi_longitude`]/[`maandi_sign`]/[`gulika_sign`] helpers
//!   over a sphuta `BirthCtx`. `yuddha_marana_yoga`'s Maandi branch
//!   is evaluated when a Maandi longitude is passed to the
//!   `*_with_maandi` catalogue entry points / explicit variant.
//!
//! Navamsa views are computed from rasi positions with the
//! traditional Parasara rule (the engine default,
//! `const.d9_chart_method_default = 1`), verified identical to
//! `charts.divisional_chart(..., 9)` and `charts.navamsa_chart`
//! on the parity samples. Navamsa-lagna-dependent checkers
//! (kalpadruma) require a lagna-position entry (`planet == 9`) in
//! the input; without it they are absent rather than fabricated.

use crate::chart::{names_of, Chart, ChartPosition};
use crate::classical::DetectedYoga;
use crate::helpers::*;

pub(crate) type Found = Option<Vec<u8>>;

pub(crate) struct XCtx {
    pub view: View,
    pub nav: View,
    pub lagna: usize,
    pub lagna_deg: Option<f64>,
    pub tithi: usize,
    pub catalogue: bool,
    pub jd_ben: Vec<u8>,
    pub jd_mal: Vec<u8>,
    /// D9 (navamsa) benefics/malefics (`charts.benefics_and_malefics`
    /// with `divisional_chart_factor=9`; the tithi is still D1).
    #[allow(dead_code)]
    pub d9_ben: Vec<u8>,
    pub d9_mal: Vec<u8>,
    /// Optional Maandi D1 (sign, degree-in-sign), derived from a
    /// supplied D1 Maandi longitude. `None` when the caller did not
    /// supply Maandi (automatic positions-only detectors).
    pub maandi: Option<(usize, f64)>,
}

impl XCtx {
    pub fn new(
        positions: &[ChartPosition],
        lagna_sign: usize,
        catalogue: bool,
        tithi: usize,
    ) -> Self {
        let chart = Chart::from_positions(positions);
        let lagna = lagna_sign % 12;
        let view = View::from_chart(&chart, lagna);
        let nav = navamsa_view(&view, lagna, chart.lagna_degree);
        let (jd_ben, jd_mal) = benefics_and_malefics(&view, tithi);
        let (d9_ben, d9_mal) = benefics_and_malefics(&nav, tithi);
        XCtx {
            view,
            nav,
            lagna,
            lagna_deg: chart.lagna_degree,
            tithi,
            catalogue,
            jd_ben,
            jd_mal,
            d9_ben,
            d9_mal,
            maandi: None,
        }
    }

    /// Attach an optional D1 Maandi longitude (0..360) to the
    /// context, converting it with Python `drik.dasavarga_from_long`
    /// D1 convention (sign + degree-in-sign with the one-arcsecond
    /// end-of-sign carry).
    pub fn with_maandi(mut self, maandi_longitude_deg: Option<f64>) -> Self {
        self.maandi = maandi_longitude_deg.and_then(maandi_sign_degree);
        self
    }

    pub fn s(&self, planet: u8) -> Option<usize> {
        self.view.sign_of(planet)
    }
    /// Natural benefics: jd (tithi) set when `jd_override` and in
    /// catalogue mode, else chart set (`_get_natural_benefics`).
    pub fn ben(&self, jd_override: bool) -> Vec<u8> {
        if self.catalogue && jd_override {
            self.jd_ben.clone()
        } else {
            benefics_chart(&self.view)
        }
    }
    /// Natural malefics likewise (`const.natural_malefics` chart mode).
    pub fn mal(&self, jd_override: bool) -> Vec<u8> {
        if self.catalogue && jd_override {
            self.jd_mal.clone()
        } else {
            NATURAL_MALEFICS.to_vec()
        }
    }
    /// D9 (navamsa) benefics: `charts.benefics_and_malefics` with
    /// `divisional_chart_factor=9`. Kept separate from [`Self::ben`]
    /// so D1-based checkers keep their D1 sets.
    #[allow(dead_code)]
    pub fn ben_d9(&self) -> &[u8] {
        &self.d9_ben
    }
    /// D9 (navamsa) malefics: `charts.benefics_and_malefics` with
    /// `divisional_chart_factor=9`.
    pub fn mal_d9(&self) -> &[u8] {
        &self.d9_mal
    }
    pub fn owner(&self, sign: usize) -> Option<u8> {
        owner_pp(&self.view, sign)
    }
    pub fn owner_nav(&self, sign: usize) -> Option<u8> {
        owner_pp(&self.nav, sign)
    }
    pub fn has(&self, ids: &[u8]) -> Vec<u8> {
        ids.iter()
            .copied()
            .filter(|&p| self.s(p).is_some())
            .collect()
    }
    pub fn in_sign(&self, sign: usize) -> Vec<u8> {
        self.view.planets_in_sign(sign)
    }
}

fn hit(ctx: &XCtx, cond: bool, ids: &[u8]) -> Found {
    cond.then(|| ctx.has(ids))
}

// ---------------------------------------------------------------- gaja_kesari
fn gaja_kesari(ctx: &XCtx) -> Found {
    let (Some(jup), Some(moon)) = (ctx.s(JUPITER), ctx.s(MOON)) else {
        return None;
    };
    // BPHS 36.3-4: Jupiter in a kendra from Lagna or Moon.
    if !(quadrants(moon).contains(&jup) || quadrants(ctx.lagna).contains(&jup)) {
        return None;
    }
    let benefics = ctx.ben(true);
    // Condition 2 requires *another* benefic conjoining or aspecting
    // Jupiter — Jupiter itself must not satisfy its own support test.
    let aspected_by = planets_aspecting_planet(&ctx.view, JUPITER);
    let chk21 = benefics
        .iter()
        .any(|&p| p != JUPITER && ctx.s(p) == Some(jup));
    let chk22: Vec<u8> = benefics
        .iter()
        .copied()
        .filter(|&p| p != JUPITER && aspected_by.contains(&p))
        .collect();
    if !chk21 && chk22.is_empty() {
        return None;
    }
    if !is_strong(JUPITER, jup, true) {
        return None;
    }
    // PP path: combustion = Jupiter conjoined Sun (same sign).
    // Catalogue (jd) path: charts.planets_in_combustion(pp).
    let combust = if ctx.catalogue {
        combustion_pp(&ctx.view).contains(&JUPITER)
    } else {
        ctx.s(SUN) == Some(jup)
    };
    if combust {
        return None;
    }
    let mut ids = vec![JUPITER, MOON, SUN];
    ids.extend(benefics.iter().copied());
    hit(ctx, true, &ids)
}

// ---------------------------------------------------------------- kaahala
fn kaahala(ctx: &XCtx) -> Found {
    let fourth_lord = ctx.owner(from(ctx.lagna, 3))?;
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let (Some(fl), Some(jup)) = (ctx.s(fourth_lord), ctx.s(JUPITER)) else {
        return None;
    };
    let ky1 = quadrants(jup).contains(&fl) || quadrants(fl).contains(&jup);
    // Python passes the lagna sign as the strength "house" argument.
    let ky2 = is_strong(lagna_lord, ctx.lagna, true);
    hit(ctx, ky1 && ky2, &[fourth_lord, lagna_lord, JUPITER])
}

// ---------------------------------------------------------------- chaamara
fn chaamara(ctx: &XCtx) -> Found {
    let benefics = ctx.ben(true);
    let targets = [from(ctx.lagna, 6), from(ctx.lagna, 8), from(ctx.lagna, 9)];
    let two_join = targets.iter().any(|&t| {
        ctx.in_sign(t)
            .iter()
            .filter(|p| benefics.contains(p))
            .count()
            >= 2
    });
    if two_join {
        let present: Vec<u8> = benefics
            .iter()
            .copied()
            .filter(|&p| ctx.s(p).is_some_and(|s| targets.contains(&s)))
            .collect();
        return Some(ctx.has(&present));
    }
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ll_sign = ctx.s(lagna_lord)?;
    let in_kendra = quadrants(ctx.lagna).contains(&ll_sign);
    let exalted = in_exaltation(
        lagna_lord,
        ll_sign,
        ctx.view.longitude_of(lagna_lord),
        true,
        true,
    );
    // Python: ahp[Jupiter] (relative houses) vs absolute lord sign.
    let ahp: Vec<usize> = graha_aspected_signs(&ctx.view, JUPITER)
        .iter()
        .map(|&h| (h + 12 - ctx.lagna) % 12)
        .collect();
    let aspects = ahp.contains(&ll_sign);
    hit(ctx, in_kendra && aspects && exalted, &[lagna_lord, JUPITER])
}

// ---------------------------------------------------------------- sankha
fn sankha(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let fifth_lord = ctx.owner(from(ctx.lagna, 4))?;
    let sixth_lord = ctx.owner(from(ctx.lagna, 5))?;
    let ninth_lord = ctx.owner(from(ctx.lagna, 8))?;
    let tenth_lord = ctx.owner(from(ctx.lagna, 9))?;
    let llh = ctx.s(lagna_lord)?;
    let ky3 = is_strong(lagna_lord, llh, false);
    let fh = ctx.s(fifth_lord)?;
    let sh = ctx.s(sixth_lord)?;
    let ky1 = quadrants(sh).contains(&fh);
    let ky2 = quadrants(fh).contains(&sh);
    let nh = ctx.s(ninth_lord)?;
    let ky4 = is_strong(ninth_lord, nh, false);
    let th = ctx.s(tenth_lord)?;
    // Python quirk: conj_sign = (asc + lagna_lord_house) % 12.
    let conj_sign = from(ctx.lagna, llh);
    let ky5 = llh == th && MOVABLE.contains(&conj_sign);
    hit(
        ctx,
        (ky1 && ky2 && ky3) || (ky4 && ky5),
        &[lagna_lord, fifth_lord, sixth_lord, ninth_lord, tenth_lord],
    )
}

// ---------------------------------------------------------------- bheri
fn bheri(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ninth_lord = ctx.owner(from(ctx.lagna, 8))?;
    let nh = ctx.s(ninth_lord)?;
    let ninth_strong = is_strong(ninth_lord, nh, true);
    let required: Vec<usize> = [0, 1, 6, 11].iter().map(|&o| from(ctx.lagna, o)).collect();
    let occupied = required.iter().all(|&h| !ctx.in_sign(h).is_empty());
    let (Some(jup), Some(ven), Some(llh)) = (ctx.s(JUPITER), ctx.s(VENUS), ctx.s(lagna_lord))
    else {
        return None;
    };
    let mutual = |a: usize, b: usize| quadrants(b).contains(&a) && quadrants(a).contains(&b);
    let by_mutual = mutual(jup, ven) && mutual(jup, llh) && mutual(ven, llh);
    hit(
        ctx,
        ninth_strong && (occupied || by_mutual),
        &[ninth_lord, JUPITER, VENUS, lagna_lord],
    )
}

// ---------------------------------------------------------------- mridanga
fn mridanga(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let strong_any = |houses: &[usize]| {
        houses
            .iter()
            .any(|&h| (0..=8u8).any(|p| ctx.s(p) == Some(h) && strength(p, h) > FRIEND))
    };
    let q = quadrants(ctx.lagna);
    let t = trines(ctx.lagna);
    let llh = ctx.s(lagna_lord)?;
    let ll_strong = strength(lagna_lord, llh) > FRIEND;
    hit(
        ctx,
        strong_any(&q) && strong_any(&t) && ll_strong,
        &[lagna_lord, JUPITER, VENUS, MOON, SUN, MARS, MERCURY, SATURN],
    )
}

// ---------------------------------------------------------------- sreenaatha
fn sreenaatha(ctx: &XCtx) -> Found {
    let seventh_lord = ctx.owner(from(ctx.lagna, 6))?;
    let ninth_lord = ctx.owner(from(ctx.lagna, 8))?;
    let tenth_lord = ctx.owner(from(ctx.lagna, 9))?;
    let h10 = from(ctx.lagna, 9);
    let in_tenth = ctx.s(seventh_lord) == Some(h10);
    let exalted = in_exaltation(
        seventh_lord,
        h10,
        ctx.view.longitude_of(seventh_lord),
        true,
        true,
    );
    let with_tenth = ctx.s(ninth_lord) == ctx.s(tenth_lord) && ctx.s(ninth_lord).is_some();
    hit(
        ctx,
        in_tenth && exalted && with_tenth,
        &[seventh_lord, ninth_lord, tenth_lord],
    )
}

// ---------------------------------------------------------------- matsya (method 1)
fn matsya(ctx: &XCtx) -> Found {
    let benefics: std::collections::BTreeSet<u8> = ctx.ben(true).into_iter().collect();
    let malefics: std::collections::BTreeSet<u8> = ctx.mal(true).into_iter().collect();
    let occ =
        |sign: usize| -> std::collections::BTreeSet<u8> { ctx.in_sign(sign).into_iter().collect() };
    let occ_l = occ(ctx.lagna);
    let occ_5 = occ(from(ctx.lagna, 4));
    let occ_9 = occ(from(ctx.lagna, 8));
    let occ_4 = occ(from(ctx.lagna, 3));
    let occ_8 = occ(from(ctx.lagna, 7));
    let intact = |set: &std::collections::BTreeSet<u8>,
                  allowed: &std::collections::BTreeSet<u8>| {
        !set.is_empty() && set.intersection(allowed).count() > 0 && set.is_subset(allowed)
    };
    let lagna_ok = intact(&occ_l, &malefics);
    let ninth_ok = intact(&occ_9, &malefics);
    let cond2 = occ_5.intersection(&benefics).next().is_some()
        && occ_5.intersection(&malefics).next().is_some();
    let cond3 = !occ_4.is_empty()
        && occ_4.is_subset(&malefics)
        && !occ_8.is_empty()
        && occ_8.is_subset(&malefics);
    hit(
        ctx,
        lagna_ok && ninth_ok && cond2 && cond3,
        &[SUN, MOON, MARS, MERCURY, JUPITER, VENUS, SATURN, RAHU, KETU],
    )
}

// ---------------------------------------------------------------- koorma (method 1)
fn koorma(ctx: &XCtx) -> Found {
    let benefics: std::collections::BTreeSet<u8> = ctx.ben(true).into_iter().collect();
    let benefics_in = |h: usize| -> Vec<u8> {
        ctx.in_sign(h)
            .into_iter()
            .filter(|p| benefics.contains(p))
            .collect()
    };
    let house_ok = |h: usize, navamsa_strength: bool| -> bool {
        let bs = benefics_in(h);
        !bs.is_empty()
            && bs.iter().all(|&p| {
                if navamsa_strength {
                    ctx.nav
                        .sign_of(p)
                        .is_some_and(|s| strength(p, s) >= NEUTRAL)
                } else {
                    ctx.s(p).is_some_and(|s| strength(p, s) >= NEUTRAL)
                }
            })
    };
    let cond1 = [4usize, 5, 6]
        .iter()
        .all(|&o| house_ok(from(ctx.lagna, o), true));
    let cond2 = [0usize, 2, 10]
        .iter()
        .all(|&o| house_ok(from(ctx.lagna, o), false));
    hit(ctx, cond1 || cond2, &[JUPITER, VENUS, MERCURY, MOON])
}

// ---------------------------------------------------------------- khadga
fn khadga(ctx: &XCtx) -> Found {
    let second_lord = ctx.owner(from(ctx.lagna, 1))?;
    let ninth_lord = ctx.owner(from(ctx.lagna, 8))?;
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let h2 = from(ctx.lagna, 1);
    let h9 = from(ctx.lagna, 8);
    let cond = ctx.s(second_lord) == Some(h9)
        && ctx.s(ninth_lord) == Some(h2)
        && ctx
            .s(lagna_lord)
            .is_some_and(|s| quadrants(ctx.lagna).contains(&s) || trines(ctx.lagna).contains(&s));
    hit(ctx, cond, &[second_lord, ninth_lord, lagna_lord])
}

// ---------------------------------------------------------------- kusuma
fn kusuma(ctx: &XCtx) -> Found {
    if !FIXED.contains(&ctx.lagna) {
        return None;
    }
    let ven = ctx.s(VENUS)?;
    if !quadrants(ctx.lagna).contains(&ven) {
        return None;
    }
    if ctx.s(SATURN) != Some(from(ctx.lagna, 9)) {
        return None;
    }
    let benefics = ctx.ben(true);
    let moon = ctx.s(MOON)?;
    let moon_in_trine = benefics
        .iter()
        .any(|&b| ctx.s(b).is_some_and(|s| trines(s).contains(&moon)));
    hit(ctx, moon_in_trine, &[MOON, VENUS, SATURN])
}

// ---------------------------------------------------------------- kalaanidhi / kalanidhi
fn kalanidhi(ctx: &XCtx) -> Found {
    let jup = ctx.s(JUPITER)?;
    let targets = [from(ctx.lagna, 1), from(ctx.lagna, 4)];
    if !targets.contains(&jup) {
        return None;
    }
    let merc_joined = ctx.s(MERCURY) == Some(jup);
    // Python bug: is_venus_joined compares Jupiter's sign to itself
    // (always true when Jupiter is present).
    let venus_joined = true;
    let merc_asp = graha_aspected_planets(&ctx.view, MERCURY);
    let has_merc = merc_joined || merc_asp.contains(&JUPITER);
    let has_ven = venus_joined || graha_aspected_planets(&ctx.view, VENUS).contains(&JUPITER);
    let owner = ctx.owner(jup)?;
    let owner_ok = owner == MERCURY || owner == JUPITER;
    hit(
        ctx,
        has_merc && has_ven && (owner_ok || (merc_joined && venus_joined)),
        &[JUPITER, MERCURY, VENUS],
    )
}

// ---------------------------------------------------------------- kalpadruma
fn kalpadruma(ctx: &XCtx) -> Found {
    let nav_lagna = ctx.nav.lagna?;
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ll_sign = ctx.s(lagna_lord)?;
    let dispositor1 = ctx.owner(ll_sign)?;
    let d1_sign = ctx.s(dispositor1)?;
    let dispositor2 = ctx.owner(d1_sign)?;
    let d1_nav_sign = ctx.nav.sign_of(dispositor1)?;
    let dispositor3 = ctx.owner_nav(d1_nav_sign)?;
    let four = [lagna_lord, dispositor1, dispositor2, dispositor3];
    let fav_rasi: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    let fav_nav: Vec<usize> = quadrants(nav_lagna)
        .iter()
        .chain(trines(nav_lagna).iter())
        .copied()
        .collect();
    let well = |p: u8, view: &View, fav: &[usize]| -> bool {
        view.sign_of(p)
            .is_some_and(|s| strength(p, s) >= EXALTED || fav.contains(&s))
    };
    let cond = four.iter().all(|&p| well(p, &ctx.view, &fav_rasi))
        && four.iter().all(|&p| well(p, &ctx.nav, &fav_nav));
    hit(ctx, cond, &four)
}

// ---------------------------------------------------------------- lagnaadhi
fn lagnaadhi(ctx: &XCtx) -> Found {
    let targets: Vec<usize> = [5usize, 6, 7].iter().map(|&o| from(ctx.lagna, o)).collect();
    let benefics = ctx.ben(true);
    if !benefics
        .iter()
        .all(|&p| ctx.s(p).is_some_and(|s| targets.contains(&s)))
    {
        return None;
    }
    let malefics = ctx.mal(true);
    if malefics
        .iter()
        .any(|&p| ctx.s(p).is_some_and(|s| targets.contains(&s)))
    {
        return None;
    }
    for &pid in &benefics {
        let asp = graha_aspected_planets(&ctx.view, pid);
        if malefics.iter().any(|m| asp.contains(m)) {
            return None;
        }
    }
    hit(ctx, true, &benefics)
}

// ---------------------------------------------------------------- hari
fn hari(ctx: &XCtx) -> Found {
    let second_lord = ctx.owner(from(ctx.lagna, 1))?;
    let lord_pos = ctx.s(second_lord)?;
    let targets: Vec<usize> = [1usize, 7, 11].iter().map(|&o| from(lord_pos, o)).collect();
    let benefics = ctx.ben(true);
    let ok = benefics
        .iter()
        .all(|&p| ctx.s(p).is_some_and(|s| targets.contains(&s)));
    hit(ctx, ok, &benefics)
}

// ---------------------------------------------------------------- hara
fn hara(ctx: &XCtx) -> Found {
    let seventh_lord = ctx.owner(from(ctx.lagna, 6))?;
    let lord_pos = ctx.s(seventh_lord)?;
    let targets: Vec<usize> = [3usize, 8, 7].iter().map(|&o| from(lord_pos, o)).collect();
    let benefics = ctx.ben(true);
    let ok = benefics
        .iter()
        .filter(|&&p| p != seventh_lord)
        .all(|&p| ctx.s(p).is_some_and(|s| targets.contains(&s)));
    hit(ctx, ok, &benefics)
}

// ---------------------------------------------------------------- brahma (method 1)
fn brahma(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ll_pos = ctx.s(lagna_lord)?;
    let targets: Vec<usize> = [3usize, 9, 10].iter().map(|&o| from(ll_pos, o)).collect();
    let benefics = ctx.ben(true);
    let ok = benefics
        .iter()
        .filter(|&&p| p != lagna_lord)
        .all(|&p| ctx.s(p).is_some_and(|s| targets.contains(&s)));
    hit(ctx, ok, &benefics)
}

// ---------------------------------------------------------------- vishnu
fn vishnu(ctx: &XCtx) -> Found {
    let l9 = ctx.owner(from(ctx.lagna, 8))?;
    let nav_sign = ctx.nav.sign_of(l9)?;
    let nav_dispositor = ctx.owner(nav_sign)?;
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let second = from(ctx.lagna, 1);
    let cond = ctx.s(l9) == Some(second)
        && ctx.s(l10) == Some(second)
        && ctx.s(nav_dispositor) == Some(second);
    hit(ctx, cond, &[l9, l10, nav_dispositor])
}

// ---------------------------------------------------------------- siva
fn siva(ctx: &XCtx) -> Found {
    let fifth_lord = ctx.owner(from(ctx.lagna, 4))?;
    let ninth_lord = ctx.owner(from(ctx.lagna, 8))?;
    let tenth_lord = ctx.owner(from(ctx.lagna, 9))?;
    let cond = ctx.s(fifth_lord) == Some(from(ctx.lagna, 8))
        && ctx.s(ninth_lord) == Some(from(ctx.lagna, 9))
        && ctx.s(tenth_lord) == Some(from(ctx.lagna, 4));
    hit(ctx, cond, &[fifth_lord, ninth_lord, tenth_lord])
}

// ---------------------------------------------------------------- trilochana
fn trilochana(ctx: &XCtx) -> Found {
    let sun = ctx.s(SUN)?;
    let sun_trines = trines(sun);
    let cond = ctx.s(MOON).is_some_and(|s| sun_trines.contains(&s))
        && ctx.s(MARS).is_some_and(|s| sun_trines.contains(&s));
    hit(ctx, cond, &[SUN, MOON, MARS])
}

// ---------------------------------------------------------------- gouri
fn gouri(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let nav_sign_l10 = ctx.nav.sign_of(l10)?;
    let nav_lord = ctx.owner(nav_sign_l10)?;
    let h10 = from(ctx.lagna, 9);
    let cond = ctx.s(nav_lord).is_some()
        && strength(nav_lord, h10) >= EXALTED
        && ctx.s(nav_lord) == Some(h10)
        && ctx.s(l1) == Some(h10);
    hit(ctx, cond, &[l1, l10, nav_lord])
}

// ---------------------------------------------------------------- chandikaa
fn chandikaa(ctx: &XCtx) -> Found {
    if !FIXED.contains(&ctx.lagna) {
        return None;
    }
    let l6 = ctx.owner(from(ctx.lagna, 5))?;
    let l9 = ctx.owner(from(ctx.lagna, 8))?;
    let nav6 = ctx.nav.sign_of(l6)?;
    let nav9 = ctx.nav.sign_of(l9)?;
    let d6 = ctx.owner(nav6)?;
    let d9 = ctx.owner(nav9)?;
    let aspects = graha_aspected_signs(&ctx.view, l6);
    let aspected = aspects.contains(&ctx.lagna);
    let same = ctx.s(SUN).is_some() && ctx.s(SUN) == ctx.s(d6) && ctx.s(SUN) == ctx.s(d9);
    hit(ctx, aspected && same, &[l6, l9, d6, d9, SUN])
}

// ---------------------------------------------------------------- lakshmi (method 1)
fn lakshmi(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l9 = ctx.owner(from(ctx.lagna, 8))?;
    let (Some(l1p), Some(l9p)) = (ctx.s(l1), ctx.s(l9)) else {
        return None;
    };
    let strong_l9 = strength(l9, l9p) >= EXALTED;
    let is_kendra = quadrants(ctx.lagna).contains(&l9p);
    let powerful = strength(l1, l1p) >= EXALTED
        || quadrants(ctx.lagna).contains(&l1p)
        || trines(ctx.lagna).contains(&l1p);
    hit(ctx, strong_l9 && is_kendra && powerful, &[l1, l9])
}

// ---------------------------------------------------------------- saarada
fn saarada(ctx: &XCtx) -> Found {
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let tenth_in_fifth = ctx.s(l10) == Some(from(ctx.lagna, 4));
    let mercury_quad = ctx
        .s(MERCURY)
        .is_some_and(|s| quadrants(ctx.lagna).contains(&s));
    let sun_leo_strong = ctx.s(SUN) == Some(4) && strength(SUN, 4) >= EXALTED;
    let moon_trines = ctx.s(MOON).map(trines);
    let merc_or_jup_trine = moon_trines.is_some_and(|t| {
        ctx.s(MERCURY).is_some_and(|s| t.contains(&s))
            || ctx.s(JUPITER).is_some_and(|s| t.contains(&s))
    });
    let mars_11 = ctx.s(MARS) == Some(from(ctx.lagna, 10));
    hit(
        ctx,
        tenth_in_fifth && mercury_quad && sun_leo_strong && merc_or_jup_trine && mars_11,
        &[l10, MERCURY, SUN, MOON, JUPITER, MARS],
    )
}

// ---------------------------------------------------------------- bhaarathi
fn bhaarathi(ctx: &XCtx) -> Found {
    let offsets = [1usize, 4, 10]; // HOUSE_2, HOUSE_5, HOUSE_11
    let mut navamsa_lords = Vec::new();
    for &off in &offsets {
        let lord = ctx.owner(from(ctx.lagna, off))?;
        let nav_sign = ctx.nav.sign_of(lord)?;
        navamsa_lords.push(ctx.owner_nav(nav_sign)?);
    }
    let ninth_lord = ctx.owner(from(ctx.lagna, 8))?;
    let l9_pos = ctx.s(ninth_lord)?;
    let cond = navamsa_lords
        .iter()
        .any(|&nl| ctx.s(nl) == Some(l9_pos) && strength(nl, l9_pos) >= EXALTED);
    let mut ids = vec![ninth_lord];
    ids.extend(navamsa_lords.iter().copied());
    hit(ctx, cond, &ids)
}

// ---------------------------------------------------------------- saraswathi
fn saraswathi(ctx: &XCtx) -> Found {
    let valid: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .chain([from(ctx.lagna, 1)])
        .collect();
    let placed = [MERCURY, JUPITER, VENUS]
        .iter()
        .all(|&p| ctx.s(p).is_some_and(|s| valid.contains(&s)));
    let jup_strong = ctx
        .s(JUPITER)
        .is_some_and(|s| strength(JUPITER, s) >= FRIEND);
    hit(ctx, placed && jup_strong, &[MERCURY, JUPITER, VENUS])
}

// ---------------------------------------------------------------- amsaavatara (method 1)
fn amsaavatara(ctx: &XCtx) -> Found {
    let q = quadrants(ctx.lagna);
    let in_q = [JUPITER, VENUS, SATURN]
        .iter()
        .all(|&p| ctx.s(p).is_some_and(|s| q.contains(&s)));
    let sat_exalted = ctx
        .s(SATURN)
        .is_some_and(|s| strength(SATURN, s) == EXALTED);
    hit(ctx, in_q && sat_exalted, &[JUPITER, VENUS, SATURN])
}

// ---------------------------------------------------------------- devendra
fn devendra(ctx: &XCtx) -> Found {
    if !FIXED.contains(&ctx.lagna) {
        return None;
    }
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let l11 = ctx.owner(from(ctx.lagna, 10))?;
    let h2 = from(ctx.lagna, 1);
    let h10 = from(ctx.lagna, 9);
    let h11 = from(ctx.lagna, 10);
    let cond = ctx.s(l2) == Some(h10)
        && ctx.s(l10) == Some(h2)
        && ctx.s(l1) == Some(h11)
        && ctx.s(l11) == Some(ctx.lagna);
    hit(ctx, cond, &[l1, l2, l10, l11])
}

// ---------------------------------------------------------------- indra
fn indra(ctx: &XCtx) -> Found {
    let l5 = ctx.owner(from(ctx.lagna, 4))?;
    let l11 = ctx.owner(from(ctx.lagna, 10))?;
    let h5 = from(ctx.lagna, 4);
    let h11 = from(ctx.lagna, 10);
    let cond = ctx.s(l5) == Some(h11) && ctx.s(l11) == Some(h5) && ctx.s(MOON) == Some(h5);
    hit(ctx, cond, &[l5, l11, MOON])
}

// ---------------------------------------------------------------- ravi
fn ravi(ctx: &XCtx) -> Found {
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let cond = ctx.s(SUN) == Some(from(ctx.lagna, 9))
        && ctx.s(l10) == Some(from(ctx.lagna, 2))
        && ctx.s(SATURN) == Some(from(ctx.lagna, 2));
    hit(ctx, cond, &[SUN, l10, SATURN])
}

// ---------------------------------------------------------------- bhaaskara (method 1)
fn bhaaskara(ctx: &XCtx) -> Found {
    let (Some(sun), Some(moon), Some(merc), Some(jup)) =
        (ctx.s(SUN), ctx.s(MOON), ctx.s(MERCURY), ctx.s(JUPITER))
    else {
        return None;
    };
    let cond = moon == from(sun, 11)
        && merc == from(sun, 1)
        && (jup == from(moon, 4) || jup == from(moon, 8));
    hit(ctx, cond, &[SUN, MOON, MERCURY, JUPITER])
}

// ---------------------------------------------------------------- kulavardhana
fn kulavardhana(ctx: &XCtx) -> Found {
    let valid = [
        from(ctx.lagna, 4),
        from(ctx.s(MOON)?, 4),
        from(ctx.s(SUN)?, 4),
    ];
    let ok = (0..=6u8).all(|p| ctx.s(p).is_some_and(|s| valid.contains(&s)));
    hit(ctx, ok, &[SUN, MOON, MARS, MERCURY, JUPITER, VENUS, SATURN])
}

// ---------------------------------------------------------------- vasumathi
fn vasumathi(ctx: &XCtx) -> Found {
    let up_lagna = upachayas(ctx.lagna);
    let moon = ctx.s(MOON)?;
    let up_moon = upachayas(moon);
    let benefics = ctx.ben(true);
    let ok = benefics.iter().all(|&p| {
        ctx.s(p)
            .is_some_and(|s| up_lagna.contains(&s) || up_moon.contains(&s))
    });
    hit(ctx, ok, &benefics)
}

// ---------------------------------------------------------------- gandharva (method 1)
fn gandharva(ctx: &XCtx) -> Found {
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    ctx.s(JUPITER)?;
    let cond1 = ctx
        .s(l10)
        .is_some_and(|s| trines(from(ctx.lagna, 6)).contains(&s));
    let cond2 = graha_aspected_signs(&ctx.view, JUPITER).contains(&ctx.lagna);
    let cond3 = ctx.s(SUN).is_some_and(|s| strength(SUN, s) >= EXALTED);
    let cond4 = ctx.s(MOON) == Some(from(ctx.lagna, 8));
    hit(
        ctx,
        cond1 && cond2 && cond3 && cond4,
        &[l10, JUPITER, SUN, MOON],
    )
}

// ---------------------------------------------------------------- go (enforce_trikona_degrees=false)
fn go(ctx: &XCtx) -> Found {
    let jup = ctx.s(JUPITER)?;
    if !in_moolatrikona(JUPITER, Some(jup), ctx.view.deg_of(JUPITER), false) {
        return None;
    }
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    if ctx.s(l2) != Some(jup) {
        return None;
    }
    let l1_strong = ctx.s(l1).is_some_and(|s| strength(l1, s) >= EXALTED);
    hit(ctx, l1_strong, &[JUPITER, l1, l2])
}

// ---------------------------------------------------------------- vidyut (deep exaltation)
fn vidyut(ctx: &XCtx) -> Found {
    let l11 = ctx.owner(from(ctx.lagna, 10))?;
    let l11_pos = ctx.s(l11)?;
    if !in_exaltation(l11, l11_pos, ctx.view.longitude_of(l11), true, true) {
        return None;
    }
    if ctx.s(VENUS) != Some(l11_pos) {
        return None;
    }
    let l1 = ctx.owner(ctx.lagna)?;
    let l1_pos = ctx.s(l1)?;
    let cond = quadrants(l1_pos).contains(&l11_pos);
    hit(ctx, cond, &[l11, VENUS, l1])
}

// ---------------------------------------------------------------- chapa
fn chapa(ctx: &XCtx) -> Found {
    let h4 = from(ctx.lagna, 3);
    let h10 = from(ctx.lagna, 9);
    let l4 = ctx.owner(h4)?;
    let l10 = ctx.owner(h10)?;
    if !(ctx.s(l4) == Some(h10) && ctx.s(l10) == Some(h4)) {
        return None;
    }
    let l1 = ctx.owner(ctx.lagna)?;
    let l1_pos = ctx.s(l1)?;
    let exalted = in_exaltation(l1, l1_pos, ctx.view.longitude_of(l1), true, true);
    hit(ctx, exalted, &[l1, l4, l10])
}

// ---------------------------------------------------------------- pushkala
fn pushkala(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let moon_pos = ctx.s(MOON)?;
    if ctx.s(l1) != Some(moon_pos) {
        return None;
    }
    let l_moon = ctx.owner(moon_pos)?;
    let l_moon_pos = ctx.s(l_moon)?;
    let in_quad = quadrants(ctx.lagna).contains(&l_moon_pos);
    let sign_owner = ctx.owner(l_moon_pos)?;
    let adhimitra = COMPOUND_RELATIONS[l_moon as usize][sign_owner as usize] == ADHIMITRA;
    if !(in_quad || adhimitra) {
        return None;
    }
    let aspects = graha_aspected_signs(&ctx.view, l_moon);
    hit(ctx, aspects.contains(&ctx.lagna), &[l1, MOON, l_moon])
}

// ---------------------------------------------------------------- makuta
fn makuta(ctx: &XCtx) -> Found {
    let h10 = from(ctx.lagna, 9);
    if ctx.s(SATURN) != Some(h10) {
        return None;
    }
    let l9 = ctx.owner(from(ctx.lagna, 8))?;
    let l9_pos = ctx.s(l9)?;
    if ctx.s(JUPITER) != Some(from(l9_pos, 8)) {
        return None;
    }
    let jup = ctx.s(JUPITER)?;
    let benefics = ctx.ben(true);
    let occ = ctx.in_sign(from(jup, 8));
    let cond = occ.iter().any(|p| benefics.contains(p));
    hit(ctx, cond, &[SATURN, l9, JUPITER])
}

// ---------------------------------------------------------------- jaya (deep exaltation)
fn jaya(ctx: &XCtx) -> Found {
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let l10_pos = ctx.s(l10)?;
    if !in_exaltation(l10, l10_pos, ctx.view.longitude_of(l10), true, true) {
        return None;
    }
    let l6 = ctx.owner(from(ctx.lagna, 5))?;
    let cond = ctx.s(l6).is_some_and(|s| strength(l6, s) == DEBILITATED);
    hit(ctx, cond, &[l10, l6])
}

// ---------------------------------------------------------------- vipareeta family
fn vipareeta(ctx: &XCtx, target_house_1based: usize) -> Found {
    let target = from(ctx.lagna, target_house_1based - 1);
    let lord = ctx.owner(target)?;
    hit(ctx, ctx.s(lord) == Some(target), &[lord])
}

// ---------------------------------------------------------------- chatussagara
fn chatussagara(ctx: &XCtx) -> Found {
    let kendras = quadrants(ctx.lagna);
    let locations: Vec<usize> = (0..=8u8).filter_map(|p| ctx.s(p)).collect();
    let ok = kendras.iter().all(|h| locations.contains(h));
    hit(ctx, ok, &[JUPITER, VENUS, MOON, SUN, MARS, MERCURY, SATURN])
}

// ---------------------------------------------------------------- rajalakshana
fn rajalakshana(ctx: &XCtx) -> Found {
    let kendras = quadrants(ctx.lagna);
    let ok = [JUPITER, VENUS, MERCURY, MOON]
        .iter()
        .all(|&p| ctx.s(p).is_some_and(|s| kendras.contains(&s)));
    hit(ctx, ok, &[JUPITER, VENUS, MERCURY, MOON])
}

// ---------------------------------------------------------------- vanchana (PP: gulika None)
fn vanchana(ctx: &XCtx) -> Found {
    if ctx.catalogue {
        return None; // jd wrapper needs the Gulika sign (Mandi longitude)
    }
    let l1 = ctx.owner(ctx.lagna)?;
    let l1_house = ctx.s(l1)?;
    let content = ctx.in_sign(l1_house);
    let cond = [RAHU, SATURN, KETU]
        .iter()
        .any(|&m| m != l1 && content.contains(&m));
    hit(ctx, cond, &[l1, RAHU, SATURN, KETU])
}

// ---------------------------------------------------------------- harihara_brahma = hari|hara|brahma
fn harihara_brahma(ctx: &XCtx) -> Found {
    let mut found = hari(ctx).or_else(|| hara(ctx)).or_else(|| brahma(ctx));
    if found.is_some() {
        return found.take();
    }
    None
}

// ---------------------------------------------------------------- kahala
fn kahala(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l4 = ctx.owner(from(ctx.lagna, 3))?;
    let l9 = ctx.owner(from(ctx.lagna, 8))?;
    let strong_houses: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    if !ctx.s(l1).is_some_and(|s| strong_houses.contains(&s)) {
        return None;
    }
    let rel = (ctx.s(l9)? + 12 - ctx.s(l4)?) % 12;
    hit(ctx, [0, 3, 6, 9].contains(&rel), &[l1, l4, l9])
}

// ---------------------------------------------------------------- mahabhagya (PP defaults)
fn mahabhagya(ctx: &XCtx) -> Found {
    if ctx.catalogue {
        return None; // jd wrapper needs day/night birth (sunrise/sunset)
    }
    // gender=0 (male), day_time_birth=True (PP defaults).
    let cond = [SUN, MOON]
        .iter()
        .all(|&p| ctx.s(p).is_some_and(|s| ODD_SIGNS.contains(&s)))
        && ODD_SIGNS.contains(&ctx.lagna);
    hit(ctx, cond, &[SUN, MOON])
}

// ---------------------------------------------------------------- sreenatha
fn sreenatha(ctx: &XCtx) -> Found {
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let lord9 = ctx.owner(from(ctx.lagna, 8))?;
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    let h10 = from(ctx.lagna, 9);
    let cond = strength(lord7, h10) >= EXALTED
        && ctx.s(lord7) == Some(h10)
        && ctx.s(lord10).is_some()
        && ctx.s(lord10) == ctx.s(lord9);
    hit(ctx, cond, &[lord7, lord9, lord10])
}

// ---------------------------------------------------------------- malika family
fn malika(ctx: &XCtx, start_offset: usize) -> Found {
    let start = from(ctx.lagna, start_offset);
    let targets: Vec<usize> = (0..7).map(|i| from(start, i)).collect();
    let mut occupied = std::collections::BTreeSet::new();
    for p in 0..=6u8 {
        match ctx.s(p) {
            Some(s) if targets.contains(&s) => {
                occupied.insert(s);
            }
            _ => return None,
        }
    }
    hit(
        ctx,
        occupied.len() == 7,
        &[SUN, MOON, MARS, MERCURY, JUPITER, VENUS, SATURN],
    )
}

// ---------------------------------------------------------------- parijatha
fn parijatha(ctx: &XCtx) -> Found {
    // Catalogue jd wrapper calls _vyaya_malika_yoga_calc (engine
    // copy-paste bug): catalogue parijatha_yoga == vyaya malika.
    if ctx.catalogue {
        return malika(ctx, 11);
    }
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ll_house = ctx.s(lagna_lord)?;
    let dispositor = ctx.owner(ll_house)?;
    let disp_house = ctx.s(dispositor)?;
    let target = ctx.owner(disp_house)?;
    let target_house = ctx.s(target)?;
    let good: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    let cond = good.contains(&target_house) || strength(target, target_house) >= EXALTED;
    hit(ctx, cond, &[lagna_lord, dispositor, target])
}

// ---------------------------------------------------------------- garuda (explicit inputs only)
/// Garuda yoga with explicit paksha/daytime inputs (the Python
/// `garuda_yoga_from_planet_positions` signature). Not part of the
/// automatic detectors: daytime birth cannot be derived from
/// positions alone.
pub fn garuda_yoga_with_inputs(
    positions: &[ChartPosition],
    lagna_sign: usize,
    lagna_degree: Option<f64>,
    is_shukla_paksha: bool,
    is_daytime_birth: bool,
) -> bool {
    if !(is_shukla_paksha && is_daytime_birth) {
        return false;
    }
    let chart = Chart::from_positions(positions);
    let view = View::from_chart(&chart, lagna_sign);
    let nav = navamsa_view(&view, lagna_sign % 12, lagna_degree.or(chart.lagna_degree));
    let Some(moon_nav) = nav.sign_of(MOON) else {
        return false;
    };
    let Some(nav_lord) = owner_pp(&nav, moon_nav) else {
        return false;
    };
    view.sign_of(nav_lord)
        .is_some_and(|s| strength(nav_lord, s) >= EXALTED)
}

// ---------------------------------------------------------------- explicit-input Mandi/Gulika/daytime variants
//
// The Python `*_from_jd_place` wrappers for these keys thread a
// Maandi sign (charts.get_chart_element_longitude(...,
// dhasa_starting_planet='Md') -> dasavarga_from_long sign) and, for
// mahabhagya/garuda, a day/night flag (sunrise/sunset at jd). The
// positions-only automatic detectors cannot supply those inputs,
// so the pure checker cores are exposed here with explicit sign /
// flag parameters mirroring each Python `_calculation` signature.
// `maandi_sign`/`gulika_sign` helpers below derive the signs from
// a sphuta BirthCtx via jyotish-sphuta's upagrahas (Maandi is
// Approx-grade there; see jyotish-sphuta docs).

/// D1 Maandi longitude from a sphuta birth context. Mirrors the
/// Python jd wrappers' `get_chart_element_longitude('Md')` input.
/// Provenance: `jyotish_sphuta::upagrahas` Maandi entry (internal
/// route, `GulikaSource::Approx`). Returns `None` when Maandi cannot
/// be computed for the context. Callers wanting the exact Swiss tier
/// can pass `jyotish_sphuta::maandi_longitude_exact` to the
/// `*_with_maandi` catalogue functions instead.
pub fn maandi_longitude<E: jyotish_ephem::Ephemeris>(
    eph: &E,
    ctx: &jyotish_sphuta::BirthCtx,
) -> Option<f64> {
    let ups = jyotish_sphuta::upagrahas(eph, ctx).ok()?;
    let v = ups.iter().find(|u| u.name == "Maandi")?;
    Some(v.longitude_deg.rem_euclid(360.0))
}

/// Sign of the Maandi (upagraha) longitude from a sphuta birth
/// context. Mirrors the Python jd wrappers' `maandi_house`
/// (`get_chart_element_longitude('Md')` -> sign). Provenance:
/// `jyotish_sphuta::upagrahas` Maandi entry (internal route,
/// `GulikaSource::Approx`). Returns `None` when Maandi cannot be
/// computed for the context.
pub fn maandi_sign<E: jyotish_ephem::Ephemeris>(
    eph: &E,
    ctx: &jyotish_sphuta::BirthCtx,
) -> Option<usize> {
    maandi_longitude(eph, ctx).map(|lon| ((lon / 30.0).floor() as usize) % 12)
}

/// Python `drik.dasavarga_from_long(longitude)` for D1
/// (`divisional_chart_factor=1`): returns `(sign, degree_in_sign)`,
/// including the one-arcsecond end-of-sign carry.
pub(crate) fn maandi_sign_degree(longitude_deg: f64) -> Option<(usize, f64)> {
    if !longitude_deg.is_finite() {
        return None;
    }
    const ONE_ARC_SECOND: f64 = 1.0 / 3600.0;
    let lon = longitude_deg.rem_euclid(360.0);
    // dasavarga_from_long(..., 1): one_sign = 360, constellation =
    // int((lon / 360 % 1) * 12), long_in_raasi = (lon - sign*30) % 30.
    let fraction_left = (lon / 360.0) % 1.0;
    let mut constellation = (fraction_left * 12.0).floor() as usize;
    let mut long_in_raasi = (lon - constellation as f64 * 30.0) % 30.0;
    if (long_in_raasi + ONE_ARC_SECOND) as i64 == 30 {
        long_in_raasi = 0.0;
        constellation = (constellation + 1) % 12;
    }
    Some((constellation % 12, long_in_raasi))
}

/// Sign of the Gulika (upagraha) longitude from a sphuta birth
/// context (see [`maandi_sign`] for provenance notes).
pub fn gulika_sign<E: jyotish_ephem::Ephemeris>(
    eph: &E,
    ctx: &jyotish_sphuta::BirthCtx,
) -> Option<usize> {
    let ups = jyotish_sphuta::upagrahas(eph, ctx).ok()?;
    let v = ups.iter().find(|u| u.name == "Gulika")?;
    Some(((v.longitude_deg.rem_euclid(360.0) / 30.0).floor() as usize) % 12)
}

/// Sarpaganda yoga with explicit Maandi sign
/// (`_sarpaganda_yoga_calculation`): Rahu in the 2nd house joined
/// by Maandi. Python quirk replicated: `maandi_house` 0 (Aries) is
/// falsy in the calc's guard and yields absent.
pub fn sarpaganda_yoga_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_sign: Option<usize>,
) -> bool {
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let Some(maandi) = maandi_sign.filter(|&s| s != 0) else {
        return false;
    };
    let second = from(ctx.lagna, 1);
    ctx.s(RAHU) == Some(second) && maandi % 12 == second
}

/// Galakarna yoga with explicit Maandi sign
/// (`_galakarna_yoga_calculation`, planet-positions path): absent
/// when Maandi is `None`; otherwise Mars in the 3rd house with a
/// cruel (kroora) shashtiamsa ruler. (The Rahu+Maandi-in-3rd
/// branch is only returned on the chart-only path in Python.)
pub fn galakarna_yoga_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_sign: Option<usize>,
) -> bool {
    if maandi_sign.is_none() {
        return false;
    }
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let third = from(ctx.lagna, 2);
    match (ctx.s(MARS), ctx.view.deg_of(MARS)) {
        (Some(s), Some(d)) => s == third && SHASHTI_KROORA.contains(&amsa_ruler(d, s)),
        _ => false,
    }
}

/// Kshayaroga yoga with explicit Maandi sign
/// (`_kshayaroga_yoga_calculation`): with
/// `skip_other_variations = true` (the jd wrapper and PP default)
/// Rahu in the 6th, Maandi in a kendra from lagna, lagna lord in
/// the 8th; otherwise the variation (Rahu in 8th variant).
pub fn kshayaroga_yoga_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_sign: Option<usize>,
    skip_other_variations: bool,
) -> bool {
    if maandi_sign.is_none() && !skip_other_variations {
        return false;
    }
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let Some(lagna_lord) = ctx.owner(ctx.lagna) else {
        return false;
    };
    let ll_house = ctx.s(lagna_lord);
    let kendras = quadrants(ctx.lagna);
    let maandi_in_kendra = maandi_sign.is_some_and(|m| kendras.contains(&(m % 12)));
    if skip_other_variations {
        return ctx.s(RAHU) == Some(from(ctx.lagna, 5))
            && maandi_in_kendra
            && ll_house == Some(from(ctx.lagna, 7));
    }
    ctx.s(RAHU) == Some(from(ctx.lagna, 7))
        && maandi_in_kendra
        && ll_house == Some(from(ctx.lagna, 7))
}

/// Kapata yoga 204 with explicit Maandi sign
/// (`_kapata_yoga_204_calculation`): 4th lord joins Saturn, Maandi
/// and Rahu (all in one sign) and is aspected by a malefic from
/// `malefics` (pass the const natural malefics for PP semantics;
/// the jd wrapper passes the tithi-derived malefic set).
/// Python quirk replicated: the calc uses
/// `natural_malefics if natural_malefics else const.natural_malefics`,
/// so an EMPTY slice falls back to the natural malefics.
pub fn kapata_yoga_204_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_sign: Option<usize>,
    malefics: &[u8],
) -> bool {
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let (Some(maandi), Some(lord4)) = (maandi_sign, ctx.owner(from(ctx.lagna, 3))) else {
        return false;
    };
    let lord4_sign = ctx.s(lord4);
    let joins = ctx.s(SATURN) == Some(maandi % 12)
        && ctx.s(RAHU) == Some(maandi % 12)
        && lord4_sign == Some(maandi % 12);
    if !joins {
        return false;
    }
    let effective: &[u8] = if malefics.is_empty() {
        &NATURAL_MALEFICS
    } else {
        malefics
    };
    let asp = graha_aspected_planets(&ctx.view, lord4);
    effective.iter().any(|m| asp.contains(m))
}

/// Vanchana Chora Bheethi with explicit Gulika/Maandi sign
/// (`_vanchana_chora_bheethi_yoga_calculation` full calc; the jd
/// wrapper passes the Maandi ('Md') sign as `gulika_h_idx` and
/// the tithi-derived malefic set as `malefics`).
pub fn vanchana_chora_bheethi_yoga_with_gulika(
    positions: &[ChartPosition],
    lagna_sign: usize,
    gulika_sign: usize,
    malefics: &[u8],
) -> bool {
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let Some(l1) = ctx.owner(ctx.lagna) else {
        return false;
    };
    let Some(l1_house) = ctx.s(l1) else {
        return false;
    };
    let content = ctx.in_sign(l1_house);
    if [RAHU, SATURN, KETU]
        .iter()
        .any(|&m| m != l1 && content.contains(&m))
    {
        return true;
    }
    let gulika = gulika_sign % 12;
    let lagna_content = ctx.in_sign(ctx.lagna);
    let has_malefic_in_lagna = lagna_content.iter().any(|p| malefics.contains(p));
    if has_malefic_in_lagna && trines(ctx.lagna).contains(&gulika) {
        return true;
    }
    let mut kt_lords: Vec<u8> = Vec::new();
    for off in [0usize, 3, 6, 9, 4, 8] {
        if let Some(l) = ctx.owner(from(ctx.lagna, off)) {
            if !kt_lords.contains(&l) {
                kt_lords.push(l);
            }
        }
    }
    let gulika_content = ctx.in_sign(gulika);
    kt_lords.iter().any(|l| gulika_content.contains(l))
}

/// Jada yoga with explicit Maandi sign
/// (`_jada_yoga_calculation` full calc; the jd wrapper passes the
/// Maandi sign and the tithi-derived malefic set).
pub fn jada_yoga_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_sign: Option<usize>,
    malefics: &[u8],
) -> bool {
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let second = from(ctx.lagna, 1);
    let tenth = from(ctx.lagna, 9);
    let cond_a = ctx
        .owner(second)
        .is_some_and(|lord2| ctx.s(lord2) == Some(tenth))
        && ctx.owner(second).is_some_and(|lord2| {
            malefics
                .iter()
                .any(|&m| m != lord2 && ctx.s(m) == Some(tenth))
        });
    if cond_a {
        return true;
    }
    ctx.s(SUN) == Some(second) && maandi_sign == Some(second)
}

/// Dhurmarana yoga with explicit Maandi sign
/// (`_dhurmarana_yoga_calculation`, main branch as called by both
/// wrappers with `check_other_variations=False`): Moon aspected
/// by lagna lord, in a dusthana, joined by Saturn/Rahu/Maandi.
/// Python precedence quirk replicated: the calc writes
/// `a or b or (moon == maandi) if maandi is not None else False`,
/// so a `None` Maandi makes the WHOLE afflicted-house test False
/// even when Saturn or Rahu joins the Moon (verified against
/// Python: joined-Saturn chart returns False with maandi=None).
pub fn dhurmarana_yoga_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_sign: Option<usize>,
) -> bool {
    let Some(maandi) = maandi_sign else {
        return false;
    };
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let (Some(lord_lagna), Some(moon)) = (ctx.owner(ctx.lagna), ctx.s(MOON)) else {
        return false;
    };
    if !planets_aspecting_planet(&ctx.view, MOON).contains(&lord_lagna) {
        return false;
    }
    if !dushthanas(ctx.lagna).contains(&moon) {
        return false;
    }
    ctx.s(SATURN) == Some(moon) || ctx.s(RAHU) == Some(moon) || maandi == moon
}

/// Yuddha marana yoga with explicit Maandi D1 longitude
/// (`yuddha_marana_yoga_from_jd_place` / `_yuddha_marana_yoga_calculation`
/// with the jd wrapper's Saturn/Rahu shashtiamsa rulers derived from
/// `positions`). The Maandi branch fires when the supplied longitude
/// falls in Mars's sign and Maandi's shashtiamsa ruler is cruel; with
/// `None`, only the Saturn/Rahu and drekkana-variation branches run
/// (same as the positions-only catalogue without Maandi).
pub fn yuddha_marana_yoga_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_longitude: Option<f64>,
) -> bool {
    let ctx = XCtx::new(positions, lagna_sign, true, 1).with_maandi(maandi_longitude);
    yuddha_marana(&ctx).is_some()
}

/// Mahabhagya yoga with explicit gender/daytime inputs
/// (`_mahabhagya_yoga_calculation` exactly): gender 0 (male) needs
/// daytime birth with Sun, Moon, Lagna in odd signs; otherwise
/// (female) night birth with all three in even signs. The jd
/// wrapper derives `day_time_birth` from sunrise/sunset at jd;
/// this positions-only crate takes it as a parameter.
pub fn mahabhagya_yoga_with_inputs(
    positions: &[ChartPosition],
    lagna_sign: usize,
    gender: i32,
    day_time_birth: bool,
) -> bool {
    let ctx = XCtx::new(positions, lagna_sign, false, 1);
    let odd = |p: u8| ctx.s(p).is_some_and(|s| ODD_SIGNS.contains(&s));
    let even = |p: u8| ctx.s(p).is_some_and(|s| EVEN_SIGNS.contains(&s));
    if gender == 0 {
        day_time_birth && odd(SUN) && odd(MOON) && ODD_SIGNS.contains(&ctx.lagna)
    } else {
        !day_time_birth && even(SUN) && even(MOON) && EVEN_SIGNS.contains(&ctx.lagna)
    }
}

// ---------------------------------------------------------------- sankhya family (distinct signs)
fn sankhya(ctx: &XCtx, required: usize) -> Found {
    let mut set = std::collections::BTreeSet::new();
    for p in 0..=6u8 {
        match ctx.s(p) {
            Some(s) => {
                set.insert(s);
            }
            None => return None,
        }
    }
    hit(
        ctx,
        set.len() == required,
        &[SUN, MOON, MARS, MERCURY, JUPITER, VENUS, SATURN],
    )
}

// ---------------------------------------------------------------- dhur
fn dhur(ctx: &XCtx) -> Found {
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    let shelf = ctx.s(lord10);
    let cond = [5usize, 7, 11]
        .iter()
        .any(|&o| shelf == Some(from(ctx.lagna, o)));
    hit(ctx, cond, &[lord10])
}

// ---------------------------------------------------------------- dharidhra numbered (144-153)
fn dharidhra_144(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l12 = ctx.owner(from(ctx.lagna, 11))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    let h12 = from(ctx.lagna, 11);
    if !(ctx.s(l1) == Some(h12) && ctx.s(l12) == Some(ctx.lagna)) {
        return None;
    }
    let l7h = ctx.s(l7)?;
    let conj = ctx.s(l7) == ctx.s(l1) || ctx.s(l7) == ctx.s(l12);
    let ga = graha_aspected_planets(&ctx.view, l7);
    let ra = planets_aspecting_raasi_sane(&ctx.view, l7h);
    let asp = ga.contains(&l1) || ga.contains(&l12) || ra.contains(&l1) || ra.contains(&l12);
    hit(ctx, conj || asp, &[l1, l12, l7])
}

fn dharidhra_145(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l6 = ctx.owner(from(ctx.lagna, 5))?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    if !(ctx.s(l1) == Some(from(ctx.lagna, 5)) && ctx.s(l6) == Some(ctx.lagna)) {
        return None;
    }
    let asp = |lord: u8| {
        let ga = graha_aspected_planets(&ctx.view, lord);
        let ra = ctx
            .s(lord)
            .map(|s| planets_aspecting_raasi_sane(&ctx.view, s))
            .unwrap_or_default();
        ga.contains(&MOON) || ra.contains(&MOON)
    };
    hit(ctx, asp(l2) || asp(l7), &[l1, l6, l2, l7, MOON])
}

fn dharidhra_147(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    let h8 = from(ctx.lagna, 7);
    if ctx.s(l1) != Some(h8) {
        return None;
    }
    let cond = [l2, l7].iter().any(|&m| {
        ctx.s(m) == Some(h8)
            || graha_aspected_planets(&ctx.view, m).contains(&l1)
            || ctx
                .s(m)
                .is_some_and(|s| planets_aspecting_raasi_sane(&ctx.view, s).contains(&l1))
    });
    hit(ctx, cond, &[l1, l2, l7])
}

fn dharidhra_148(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    let l1h = ctx.s(l1)?;
    let trik: Vec<usize> = [5usize, 7, 11]
        .iter()
        .map(|&o| from(ctx.lagna, o))
        .collect();
    if !trik.contains(&l1h) {
        return None;
    }
    // Python: any(m for m in malefics ...) yields planet ids, and
    // Sun's id 0 is falsy — a lone Sun does not count.
    let with_malefic = malefics
        .iter()
        .any(|&m| m != l1 && m != SUN && ctx.s(m) == Some(l1h));
    if !with_malefic {
        return None;
    }
    let cond = [l2, l7].iter().any(|&m| {
        ctx.s(m) == Some(l1h)
            || graha_aspected_planets(&ctx.view, m).contains(&l1)
            || ctx
                .s(m)
                .is_some_and(|s| planets_aspecting_raasi_sane(&ctx.view, s).contains(&l1))
    });
    hit(ctx, cond, &[l1, l2, l7])
}

fn dharidhra_149(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let l1 = ctx.owner(ctx.lagna)?;
    let mut trik_lords = Vec::new();
    for off in [5usize, 7, 11] {
        trik_lords.push(ctx.owner(from(ctx.lagna, off))?);
    }
    let l1h = ctx.s(l1)?;
    let associated = trik_lords
        .iter()
        .any(|&tl| ctx.s(tl) == Some(l1h) || graha_aspected_planets(&ctx.view, tl).contains(&l1));
    if !associated {
        return None;
    }
    let asp = malefics
        .iter()
        .any(|&m| m != l1 && graha_aspected_planets(&ctx.view, m).contains(&l1));
    hit(ctx, asp, &[l1])
}

fn dharidhra_150(ctx: &XCtx) -> Found {
    let benefics = ctx.ben(true);
    let l5 = ctx.owner(from(ctx.lagna, 4))?;
    let mut trik_lords = Vec::new();
    for off in [5usize, 7, 11] {
        trik_lords.push(ctx.owner(from(ctx.lagna, off))?);
    }
    let l5h = ctx.s(l5)?;
    if !trik_lords.iter().any(|&tl| ctx.s(tl) == Some(l5h)) {
        return None;
    }
    let benefic_influence = benefics
        .iter()
        .any(|&b| ctx.s(b) == Some(l5h) || graha_aspected_planets(&ctx.view, b).contains(&l5));
    hit(ctx, !benefic_influence, &[l5])
}

fn dharidhra_151(ctx: &XCtx) -> Found {
    let l5 = ctx.owner(from(ctx.lagna, 4))?;
    let mut targets = Vec::new();
    for off in [1usize, 5, 6, 7, 11] {
        targets.push(ctx.owner(from(ctx.lagna, off))?);
    }
    let l5h = ctx.s(l5)?;
    if l5h != from(ctx.lagna, 5) && l5h != from(ctx.lagna, 9) {
        return None;
    }
    let cond = targets.iter().any(|&tl| {
        graha_aspected_planets(&ctx.view, tl).contains(&l5)
            || ctx
                .s(tl)
                .is_some_and(|s| planets_aspecting_raasi_sane(&ctx.view, s).contains(&l5))
    });
    hit(ctx, cond, &[l5])
}

fn dharidhra_152(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let l9 = ctx.owner(from(ctx.lagna, 8))?;
    let l10 = ctx.owner(from(ctx.lagna, 9))?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    let valid: Vec<u8> = malefics
        .iter()
        .copied()
        .filter(|&m| ctx.s(m) == Some(ctx.lagna) && m != l9 && m != l10)
        .collect();
    if valid.is_empty() {
        return None;
    }
    let cond = valid.iter().any(|&m| {
        [l2, l7].iter().any(|&maraka| {
            ctx.s(m) == ctx.s(maraka)
                || graha_aspected_planets(&ctx.view, maraka).contains(&m)
                || ctx
                    .s(maraka)
                    .is_some_and(|s| planets_aspecting_raasi_sane(&ctx.view, s).contains(&m))
        })
    });
    hit(ctx, cond, &[l9, l10, l2, l7])
}

fn dharidhra_153(ctx: &XCtx) -> Found {
    let nav_lagna = ctx.nav.lagna?;
    let dusthanas_lagna: Vec<usize> = [5usize, 7, 11]
        .iter()
        .map(|&o| from(ctx.lagna, o))
        .collect();
    let l_lagna = ctx.owner(ctx.lagna)?;
    let l_nav_lagna = ctx.owner_nav(nav_lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    if !ctx.s(l_lagna).is_some_and(|s| dusthanas_lagna.contains(&s)) {
        return None;
    }
    if !ctx
        .s(l_nav_lagna)
        .is_some_and(|s| dusthanas_lagna.contains(&s))
    {
        return None;
    }
    let both_aspected = |lord: u8| {
        let asp = planets_aspecting_planet(&ctx.view, lord);
        asp.contains(&l2) && asp.contains(&l7)
    };
    let both_conj = |lord: u8| ctx.s(l2) == ctx.s(lord) && ctx.s(l7) == ctx.s(lord);
    let cond = (both_aspected(l_lagna) || both_conj(l_lagna))
        && (both_aspected(l_nav_lagna) || both_conj(l_nav_lagna));
    hit(ctx, cond, &[l_lagna, l_nav_lagna, l2, l7])
}

fn dharidhra(ctx: &XCtx) -> Found {
    // Method 2 (engine default): BV Raman union of 144-153.
    dharidhra_144(ctx)
        .or_else(|| dharidhra_145(ctx))
        .or_else(|| {
            // 146: Ketu and Moon in lagna
            hit(
                ctx,
                ctx.s(KETU) == Some(ctx.lagna) && ctx.s(MOON) == Some(ctx.lagna),
                &[KETU, MOON],
            )
        })
        .or_else(|| dharidhra_147(ctx))
        .or_else(|| dharidhra_148(ctx))
        .or_else(|| dharidhra_149(ctx))
        .or_else(|| dharidhra_150(ctx))
        .or_else(|| dharidhra_151(ctx))
        .or_else(|| dharidhra_152(ctx))
        .or_else(|| dharidhra_153(ctx))
}

// ---------------------------------------------------------------- sareera_soukhya
fn sareera_soukhya(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let kendras = quadrants(ctx.lagna);
    let cond = [lagna_lord, JUPITER, VENUS]
        .iter()
        .any(|&p| ctx.s(p).is_some_and(|s| kendras.contains(&s)));
    hit(ctx, cond, &[lagna_lord, JUPITER, VENUS])
}

// ---------------------------------------------------------------- dehapushti
fn dehapushti(ctx: &XCtx) -> Found {
    let ll = ctx.owner(ctx.lagna)?;
    let llh = ctx.s(ll)?;
    if !MOVABLE.contains(&llh) {
        return None;
    }
    // jd wrapper passes natural_benefics=None -> chart mode always.
    let benefics = ctx.ben(false);
    let aspecting = planets_aspecting_planet(&ctx.view, ll);
    let cond = aspecting.iter().any(|p| benefics.contains(p));
    hit(ctx, cond, &[ll, JUPITER, VENUS])
}

// ---------------------------------------------------------------- rogagrastha
fn rogagrastha(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let dusthanas: Vec<usize> = dushthanas(ctx.lagna).to_vec();
    let mut quad_trine: Vec<usize> = quadrants(ctx.lagna).to_vec();
    quad_trine.extend(trines(ctx.lagna).iter().copied());
    let mut dusthana_lords = Vec::new();
    for dh in &dusthanas {
        dusthana_lords.push(ctx.owner(*dh)?);
    }
    let mut qt_lords = Vec::new();
    for dh in &quad_trine {
        qt_lords.push(ctx.owner(*dh)?);
    }
    let llh = ctx.s(lagna_lord)?;
    let cond_a = llh == ctx.lagna && dusthana_lords.iter().any(|&dl| ctx.s(dl) == Some(llh));
    let cond_b =
        qt_lords.iter().any(|&q| ctx.s(q) == Some(llh)) && strength(lagna_lord, llh) <= NEUTRAL;
    hit(ctx, cond_a || cond_b, &[lagna_lord])
}

// ---------------------------------------------------------------- krisanga 112 / 113
fn krisanga_112(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ll_house = ctx.s(lagna_lord)?;
    let ll_owner = ctx.owner(ll_house)?;
    let cond = DRY_SIGNS.contains(&ll_house) || DRY_PLANETS.contains(&ll_owner);
    hit(ctx, cond, &[lagna_lord])
}

fn krisanga_113(ctx: &XCtx) -> Found {
    // jd-only key; the calc computes navamsa positions internally
    // when not supplied, so both modes use the computed D9 view.
    let nav_lagna = ctx.nav.lagna?;
    let nav_lagna_owner = ctx.owner_nav(nav_lagna)?;
    let malefics = ctx.mal(true);
    let malefic_in_lagna = malefics.iter().any(|&m| ctx.s(m) == Some(ctx.lagna));
    hit(
        ctx,
        DRY_PLANETS.contains(&nav_lagna_owner) && malefic_in_lagna,
        &[nav_lagna_owner],
    )
}

// ---------------------------------------------------------------- dehasthoulya 114-116
fn dehasthoulya_114(ctx: &XCtx) -> Found {
    let ll = ctx.owner(ctx.lagna)?;
    let ll_nav_house = ctx.nav.sign_of(ll)?;
    let ll_nav_lord = ctx.owner_nav(ll_nav_house)?;
    let cond = ctx.s(ll).is_some_and(|s| WATER_SIGNS.contains(&s))
        && ctx.s(ll_nav_lord).is_some_and(|s| WATER_SIGNS.contains(&s));
    hit(ctx, cond, &[ll, ll_nav_lord])
}

fn dehasthoulya_115(ctx: &XCtx) -> Found {
    let jup = ctx.s(JUPITER)?;
    let cond = if jup == ctx.lagna {
        true
    } else if WATER_SIGNS.contains(&jup) {
        [from(jup, 4), from(jup, 6), from(jup, 8)].contains(&ctx.lagna)
    } else {
        false
    };
    hit(ctx, cond, &[JUPITER])
}

fn dehasthoulya_116(ctx: &XCtx) -> Found {
    let ll = ctx.owner(ctx.lagna)?;
    let benefics = ctx.ben(true);
    let ben_in_lagna = benefics.iter().any(|&b| ctx.s(b) == Some(ctx.lagna));
    let cond_a = WATER_SIGNS.contains(&ctx.lagna) && ben_in_lagna;
    let cond_b = WATERY_PLANETS.contains(&ll);
    hit(ctx, cond_a || cond_b, &[ll])
}

#[allow(dead_code)]
fn dehasthoulya(ctx: &XCtx) -> Found {
    dehasthoulya_114(ctx)
        .or_else(|| dehasthoulya_115(ctx))
        .or_else(|| dehasthoulya_116(ctx))
}

// ---------------------------------------------------------------- sada_sanchara
fn sada_sanchara(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let ll_house = ctx.s(lagna_lord)?;
    let dispositor = ctx.owner(ll_house)?;
    let disp_house = ctx.s(dispositor)?;
    let cond = MOVABLE.contains(&ll_house) || MOVABLE.contains(&disp_house);
    hit(ctx, cond, &[lagna_lord, dispositor])
}

// ---------------------------------------------------------------- dhana numbered 118-128
fn influenced(ctx: &XCtx, target: u8, influencers: &[u8]) -> bool {
    let aspecting = planets_aspecting_planet(&ctx.view, target);
    influencers
        .iter()
        .all(|&inf| ctx.s(target) == ctx.s(inf) || aspecting.contains(&inf))
}

fn dhana_influenced(ctx: &XCtx, lagna_houses: &[usize], planet: u8, influencers: &[u8]) -> Found {
    let cond = lagna_houses.contains(&ctx.lagna)
        && ctx.s(planet) == Some(ctx.lagna)
        && influenced(ctx, planet, influencers);
    hit(ctx, cond, &[planet])
}

fn dhana_5_11(ctx: &XCtx, h5_signs: &[usize], p5: u8, p11a: u8, p11b: u8) -> Found {
    let h5 = from(ctx.lagna, 4);
    let h11 = from(ctx.lagna, 10);
    let cond = h5_signs.contains(&h5)
        && ctx.s(p5) == Some(h5)
        && ctx.s(p11a) == Some(h11)
        && ctx.s(p11b) == Some(h11);
    hit(ctx, cond, &[p5, p11a, p11b])
}

// ---------------------------------------------------------------- bahudravyarjana
fn bahudravyarjana(ctx: &XCtx) -> Found {
    let l_lagna = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l11 = ctx.owner(from(ctx.lagna, 10))?;
    let cond = ctx.s(l_lagna) == Some(from(ctx.lagna, 1))
        && ctx.s(l2) == Some(from(ctx.lagna, 10))
        && ctx.s(l11) == Some(ctx.lagna);
    hit(ctx, cond, &[l_lagna, l2, l11])
}

// ---------------------------------------------------------------- shodhasa / dhasavarga scores
fn shodhasa_count(ctx: &XCtx, planet: u8) -> usize {
    const FACTORS: [u32; 16] = [1, 2, 3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60];
    ctx.view
        .longitude_of(planet)
        .map(|lon| vaiseshikamsa_count(lon, planet, &FACTORS))
        .unwrap_or(0)
}

fn dhasavarga_count(ctx: &XCtx, planet: u8) -> usize {
    const FACTORS: [u32; 10] = [1, 2, 3, 7, 9, 10, 12, 16, 30, 60];
    ctx.view
        .longitude_of(planet)
        .map(|lon| vaiseshikamsa_count(lon, planet, &FACTORS))
        .unwrap_or(0)
}

fn shadvarga_count(ctx: &XCtx, planet: u8) -> usize {
    const FACTORS: [u32; 6] = [1, 2, 3, 9, 12, 30];
    ctx.view
        .longitude_of(planet)
        .map(|lon| vaiseshikamsa_count(lon, planet, &FACTORS))
        .unwrap_or(0)
}

// ---------------------------------------------------------------- swaveeryaddhana
fn swaveeryaddhana(ctx: &XCtx) -> Found {
    // Python PP path always raises TypeError
    // (_get_natural_benefics(None, None) before chart conversion
    // in the calc), so it is absent in planet-positions mode; the
    // jd wrapper passes natural_benefics and works.
    if !ctx.catalogue {
        return None;
    }
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let llh = ctx.s(lagna_lord)?;
    let l2h = ctx.s(lord2)?;
    let benefics = ctx.ben(true);
    let has13 = ctx.catalogue && shodhasa_count(ctx, lord2) >= 13;
    if strength(lagna_lord, llh) >= EXALTED
        && quadrants(ctx.lagna).contains(&llh)
        && ctx.s(JUPITER) == Some(llh)
        && has13
    {
        return hit(ctx, true, &[lagna_lord, lord2, JUPITER]);
    }
    let rel: Vec<usize> = quadrants(llh)
        .iter()
        .chain(trines(llh).iter())
        .copied()
        .collect();
    if rel.contains(&l2h) {
        return hit(ctx, true, &[lagna_lord, lord2]);
    }
    let in_2nd = ctx.in_sign(l2h);
    let with_exalted = in_2nd
        .iter()
        .any(|&p| p != lord2 && strength(p, l2h) == EXALTED);
    if benefics.contains(&lord2) && (strength(lord2, l2h) == 4 || with_exalted) {
        return hit(ctx, true, &[lagna_lord, lord2]);
    }
    // Navamsa dispositor branch (nav chart always computed here;
    // Python PP path computes it, jd path supplies it).
    let nav_sign_ll = ctx.nav.sign_of(lagna_lord)?;
    let nav_lord = ctx.owner_nav(nav_sign_ll)?;
    let rasi_sign_nav_lord = ctx.s(nav_lord)?;
    let dispositor = ctx.owner(rasi_sign_nav_lord)?;
    let disp_house = ctx.s(dispositor)?;
    let rel2: Vec<usize> = quadrants(l2h)
        .iter()
        .chain(trines(l2h).iter())
        .copied()
        .collect();
    let cond = strength(dispositor, disp_house) >= FRIEND
        && (rel2.contains(&disp_house) || strength(dispositor, disp_house) >= EXALTED);
    hit(ctx, cond, &[lagna_lord, lord2, dispositor])
}

// ---------------------------------------------------------------- madhya / anthya vayasi dhana
fn madhya_vayasi_dhana(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let llh = ctx.s(lagna_lord)?;
    let benefics = ctx.ben(true);
    let in2 = ctx.in_sign(from(llh, 1));
    let in3 = ctx.in_sign(from(llh, 2));
    let cond = in2.iter().any(|p| benefics.contains(p)) && in3.iter().any(|p| benefics.contains(p));
    hit(ctx, cond, &[lagna_lord])
}

fn anthya_vayasi_dhana(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let llh = ctx.s(lagna_lord)?;
    let valid: Vec<usize> = quadrants(llh)
        .iter()
        .chain(trines(llh).iter())
        .copied()
        .collect();
    let cond = ctx.s(lord2).is_some_and(|s| valid.contains(&s));
    hit(ctx, cond, &[lagna_lord, lord2])
}

// ---------------------------------------------------------------- balya_dhana
fn balya_dhana(ctx: &XCtx) -> Found {
    // PP wrapper always raises TypeError (passes natural_benefics
    // to a calc that does not accept it) -> absent in PP mode.
    // Catalogue jd wrapper passes the D9 positions directly.
    if !ctx.catalogue {
        return None;
    }
    let nn = &ctx.nav;
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    if ctx.s(lord2) != ctx.s(lord10) || ctx.s(lord2).is_none() {
        return None;
    }
    if !ctx
        .s(lord2)
        .is_some_and(|s| quadrants(ctx.lagna).contains(&s))
    {
        return None;
    }
    let ll_nav_house = nn.sign_of(lord_lagna)?;
    let lord_of_ll_house_nav = owner_pp(nn, ll_nav_house)?;
    let asp2 = planets_aspecting_planet(&ctx.view, lord2);
    if !asp2.contains(&lord_of_ll_house_nav) {
        return None;
    }
    let asp10 = planets_aspecting_planet(&ctx.view, lord10);
    hit(ctx, asp10.contains(&lord_of_ll_house_nav), &[lord2, lord10])
}

// ---------------------------------------------------------------- bhratrumooladdhanaprapti
fn bhratrumoola(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l3 = ctx.owner(from(ctx.lagna, 2))?;
    let benefics = ctx.ben(true);
    let h3 = from(ctx.lagna, 2);
    let h2 = from(ctx.lagna, 1);
    let aspected_h3 = benefics
        .iter()
        .any(|&b| graha_aspected_signs(&ctx.view, b).contains(&h3));
    if ctx.s(l1) == Some(h3) && ctx.s(l2) == Some(h3) && aspected_h3 {
        return hit(ctx, true, &[l1, l2, l3]);
    }
    let with_jup = ctx.in_sign(h2).contains(&JUPITER);
    let l1_asp_l3 = graha_aspected_planets(&ctx.view, l1).contains(&l3);
    let vaisesh = ctx.catalogue && shodhasa_count(ctx, l1) >= 13;
    let cond =
        ctx.s(l3) == Some(h2) && with_jup && (l1_asp_l3 || ctx.s(l1) == ctx.s(l3)) && vaisesh;
    hit(ctx, cond, &[l1, l2, l3, JUPITER])
}

// ---------------------------------------------------------------- matrumooladdhana
fn matrumoola(ctx: &XCtx) -> Found {
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l4 = ctx.owner(from(ctx.lagna, 3))?;
    let cond = ctx.s(l2) == ctx.s(l4) || graha_aspected_planets(&ctx.view, l4).contains(&l2);
    hit(ctx, cond, &[l2, l4])
}

// ---------------------------------------------------------------- putramooladdhana / shatrumooladdhana
fn putramoola(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l5 = ctx.owner(from(ctx.lagna, 4))?;
    let l2h = ctx.s(l2)?;
    let cond = strength(l2, l2h) >= 4
        && ctx.catalogue
        && shodhasa_count(ctx, l1) >= 13
        && (ctx.s(l2) == ctx.s(l5) || ctx.in_sign(l2h).contains(&JUPITER));
    hit(ctx, cond, &[l1, l2, l5, JUPITER])
}

fn shatrumoola(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l6 = ctx.owner(from(ctx.lagna, 5))?;
    let l2h = ctx.s(l2)?;
    let cond = strength(l2, l2h) >= 4
        && ctx.catalogue
        && shodhasa_count(ctx, l1) >= 13
        && (ctx.s(l2) == ctx.s(l6) || ctx.in_sign(l2h).contains(&MARS));
    hit(ctx, cond, &[l1, l2, l6, MARS])
}

// ---------------------------------------------------------------- kalatramooladdhana
fn kalatramoola(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l7 = ctx.owner(from(ctx.lagna, 6))?;
    let l1h = ctx.s(l1)?;
    let l2h = ctx.s(l2)?;
    let conjoined = ctx.s(l2) == ctx.s(l7) && ctx.in_sign(l2h).contains(&VENUS);
    let aspected = graha_aspected_planets(&ctx.view, l7).contains(&l2)
        && graha_aspected_planets(&ctx.view, VENUS).contains(&l2);
    let cond = strength(l1, l1h) >= 4 && strength(l2, l2h) >= 4 && (conjoined || aspected);
    hit(ctx, cond, &[l1, l2, l7, VENUS])
}

// ---------------------------------------------------------------- amaranantha_dhana
fn amaranantha(ctx: &XCtx) -> Found {
    let h2 = from(ctx.lagna, 1);
    let in2 = ctx.in_sign(h2);
    if in2.len() < 3 {
        return None;
    }
    let l2 = ctx.owner(h2)?;
    let l11 = ctx.owner(from(ctx.lagna, 10))?;
    let cond = [l2, l11, JUPITER]
        .iter()
        .any(|&p| in2.contains(&p) && strength(p, h2) >= 4);
    hit(ctx, cond, &[l2, l11, JUPITER])
}

// ---------------------------------------------------------------- ayatnadhanalabha
fn ayatnadhanalabha(ctx: &XCtx) -> Found {
    let l1 = ctx.owner(ctx.lagna)?;
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let cond = ctx.s(l2) == Some(ctx.lagna) && ctx.s(l1) == Some(from(ctx.lagna, 1));
    hit(ctx, cond, &[l1, l2])
}

// ---------------------------------------------------------------- yukthi 154 / 155
fn yukthi_154(ctx: &XCtx) -> Found {
    let l2 = ctx.owner(from(ctx.lagna, 1))?;
    let l2h = ctx.s(l2)?;
    let benefics = ctx.ben(true);
    let auspicious: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    let cond_a =
        auspicious.contains(&l2h) && benefics.iter().any(|&b| b != l2 && ctx.s(b) == Some(l2h));
    let exalted = in_exaltation(l2, l2h, ctx.view.longitude_of(l2), true, false);
    let cond_b = exalted && ctx.s(JUPITER) == Some(l2h);
    hit(ctx, cond_a || cond_b, &[l2, JUPITER])
}

fn yukthi_155(ctx: &XCtx) -> Found {
    // Catalogue jd wrapper passes a dict of lists where the calc
    // compares list >= int (TypeError, swallowed by
    // get_yoga_details); no *_from_planet_positions exists.
    // Always absent — replicated, never fabricated.
    let _ = ctx;
    None
}

// ---------------------------------------------------------------- parihasaka (jd-only)
fn parihasaka(ctx: &XCtx) -> Found {
    if !ctx.catalogue {
        return None; // no *_from_planet_positions in Python
    }
    let sun_nav = ctx.nav.sign_of(SUN)?;
    let lord = ctx.owner_nav(sun_nav)?;
    if shodhasa_count(ctx, lord) < 13 {
        return None;
    }
    hit(ctx, ctx.s(lord) == Some(from(ctx.lagna, 1)), &[lord, SUN])
}

// ---------------------------------------------------------------- asatyavadi
fn asatyavadi(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord2_pos = ctx.s(lord2)?;
    let dispositor = ctx.owner(lord2_pos)?;
    if dispositor != SATURN && dispositor != MARS {
        return None;
    }
    // jd wrapper passes charts.benefics(...) as natural_malefics
    // (engine bug, replicated in catalogue mode).
    let malefics = if ctx.catalogue {
        ctx.jd_ben.clone()
    } else {
        ctx.mal(true)
    };
    let targets: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    let cond = malefics
        .iter()
        .any(|&m| ctx.s(m).is_some_and(|s| targets.contains(&s)));
    hit(ctx, cond, &[lord2, dispositor])
}

// ---------------------------------------------------------------- jada (PP: mandi None)
fn jada(ctx: &XCtx) -> Found {
    if ctx.catalogue {
        return None; // jd wrapper needs the Mandi sign
    }
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let tenth = from(ctx.lagna, 9);
    if ctx.s(lord2) != Some(tenth) {
        return None;
    }
    let malefics = ctx.mal(true);
    let cond_a = malefics
        .iter()
        .any(|&m| m != lord2 && ctx.s(m) == Some(tenth));
    hit(ctx, cond_a, &[lord2])
}

// ---------------------------------------------------------------- marud
fn marud(ctx: &XCtx) -> Found {
    let (Some(ven), Some(jup), Some(moon), Some(sun)) =
        (ctx.s(VENUS), ctx.s(JUPITER), ctx.s(MOON), ctx.s(SUN))
    else {
        return None;
    };
    let cond1 = [5usize, 9].contains(&relative_house(ven, jup));
    let cond2 = relative_house(jup, moon) == 5;
    let cond3 = quadrants(moon).contains(&sun);
    hit(ctx, cond1 && cond2 && cond3, &[VENUS, JUPITER, MOON, SUN])
}

// ---------------------------------------------------------------- budha
fn budha(ctx: &XCtx) -> Found {
    let cond = ctx.s(JUPITER) == Some(ctx.lagna)
        && ctx
            .s(MOON)
            .is_some_and(|s| quadrants(ctx.lagna).contains(&s))
        && ctx
            .s(MOON)
            .zip(ctx.s(RAHU))
            .is_some_and(|(m, r)| relative_house(m, r) == 2)
        && ctx.s(RAHU).is_some_and(|r| {
            ctx.s(SUN).is_some_and(|s| relative_house(r, s) == 3)
                && ctx.s(MARS).is_some_and(|s| relative_house(r, s) == 3)
        });
    hit(ctx, cond, &[JUPITER, MOON, RAHU, SUN, MARS])
}

// ---------------------------------------------------------------- mooka
fn mooka(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let h8 = from(ctx.lagna, 7);
    let cond = ctx.s(lord2) == Some(h8)
        && ctx.s(JUPITER) == Some(h8)
        && !in_exaltation(JUPITER, h8, ctx.view.longitude_of(JUPITER), false, false);
    hit(ctx, cond, &[lord2, JUPITER])
}

// ---------------------------------------------------------------- netranasa
fn netranasa(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    let cond_a = ctx.s(lord10) == Some(ctx.lagna)
        && ctx.s(lord6) == Some(ctx.lagna)
        && ctx.s(lord2) == Some(ctx.lagna);
    let deb = |lord: u8| {
        ctx.s(lord)
            .is_some_and(|s| in_debilitation(lord, s, ctx.view.longitude_of(lord), true, false))
    };
    hit(
        ctx,
        cond_a || (deb(lord2) && deb(lord6) && deb(lord10)),
        &[lord2, lord6, lord10],
    )
}

// ---------------------------------------------------------------- andha
fn andha(ctx: &XCtx) -> Found {
    let h2 = from(ctx.lagna, 1);
    let cond1 = ctx.s(MERCURY) == Some(h2) && ctx.s(MOON) == Some(h2);
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord2 = ctx.owner(h2)?;
    let cond2 = ctx.s(lord_lagna) == Some(h2) && ctx.s(lord2) == Some(h2) && ctx.s(SUN) == Some(h2);
    hit(
        ctx,
        cond1 || cond2,
        &[MERCURY, MOON, SUN, lord_lagna, lord2],
    )
}

// ---------------------------------------------------------------- sumukha (method 1)
fn sumukha(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let benefics = ctx.ben(true);
    let kendras = quadrants(ctx.lagna);
    let mut cond_a = false;
    if ctx.s(lord2).is_some_and(|s| kendras.contains(&s)) {
        let aspects = ctx
            .s(lord2)
            .map(|s| planets_aspecting_raasi_sane(&ctx.view, s))
            .unwrap_or_default();
        cond_a = benefics.iter().any(|b| aspects.contains(b));
    }
    let in2 = ctx.in_sign(from(ctx.lagna, 1));
    let cond_b = in2.iter().any(|p| benefics.contains(p));
    hit(ctx, cond_a || cond_b, &[lord2, JUPITER, VENUS])
}

// ---------------------------------------------------------------- durmukha
fn durmukha(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord_house = ctx.s(lord2)?;
    let malefics = ctx.mal(true);
    let in2 = ctx.in_sign(from(ctx.lagna, 1));
    let has_malefic_in_2 = in2.iter().any(|p| malefics.contains(p));
    let with_lord = ctx.in_sign(lord_house);
    let joins_evil = with_lord
        .iter()
        .any(|&p| malefics.contains(&p) && p != lord2);
    let debilitated = in_debilitation(lord2, lord_house, ctx.view.longitude_of(lord2), true, false);
    if has_malefic_in_2 && (joins_evil || debilitated) {
        return hit(ctx, true, &[lord2]);
    }
    if !malefics.contains(&lord2) {
        return None;
    }
    if !ctx.catalogue {
        return None; // PP: gulika None, navamsa_chart None
    }
    // Catalogue: navamsa branch (gulika_house is None in the jd wrapper).
    let nav_house = ctx.nav.sign_of(lord2)?;
    let bad_strength = matches!(strength(lord2, nav_house), 1 | 0);
    let with_malefics_nav = malefics
        .iter()
        .any(|&mp| mp != lord2 && ctx.nav.sign_of(mp) == Some(nav_house));
    hit(ctx, bad_strength && with_malefics_nav, &[lord2])
}

// ---------------------------------------------------------------- bhojana_soukhya
fn bhojana_soukhya(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    if !(ctx.catalogue && shodhasa_count(ctx, lord2) >= 13) {
        return None; // PP: v_score None -> always false
    }
    let asp = graha_aspected_planets(&ctx.view, lord2);
    hit(
        ctx,
        asp.contains(&JUPITER) || asp.contains(&VENUS),
        &[lord2, JUPITER, VENUS],
    )
}

// ---------------------------------------------------------------- annadana
fn annadana(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord_house = ctx.s(lord2)?;
    let vaisesh =
        (ctx.catalogue && shodhasa_count(ctx, lord2) >= 13) || is_strong(lord2, lord_house, true);
    let in_house = ctx.in_sign(lord_house);
    let asp = graha_aspected_planets(&ctx.view, lord2);
    let jup_link = in_house.contains(&JUPITER) || asp.contains(&JUPITER);
    let merc_link = in_house.contains(&MERCURY) || asp.contains(&MERCURY);
    hit(
        ctx,
        vaisesh && jup_link && merc_link,
        &[lord2, JUPITER, MERCURY],
    )
}

// ---------------------------------------------------------------- parannabhojana
fn parannabhojana(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord_house = ctx.s(lord2)?;
    let deb_rasi = in_debilitation(lord2, lord_house, ctx.view.longitude_of(lord2), true, false);
    let unfriendly_nav = if ctx.catalogue {
        ctx.nav
            .sign_of(lord2)
            .is_some_and(|s| strength(lord2, s) == 1)
    } else {
        false
    };
    if !(deb_rasi || unfriendly_nav) {
        return None;
    }
    let asp = graha_aspected_planets(&ctx.view, lord2);
    let has_deb_asp = asp.iter().any(|&p| {
        ctx.s(p)
            .is_some_and(|s| in_debilitation(p, s, ctx.view.longitude_of(p), true, false))
    });
    hit(ctx, has_deb_asp, &[lord2])
}

// ---------------------------------------------------------------- sraddhannabhuktha
fn sraddhannabhuktha(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let cond1 = lord2 == SATURN;
    let cond2 = ctx.s(lord2) == ctx.s(SATURN) && ctx.s(lord2).is_some();
    let mut cond3 = false;
    if let Some(ss) = ctx.s(SATURN) {
        if in_debilitation(SATURN, ss, ctx.view.longitude_of(SATURN), true, false) {
            let relatives: Vec<usize> = graha_aspected_signs(&ctx.view, SATURN)
                .iter()
                .map(|&h| (h + 12 - ctx.lagna) % 12)
                .collect();
            cond3 = relatives.contains(&from(ctx.lagna, 1));
        }
    }
    hit(ctx, cond1 || cond2 || cond3, &[lord2, SATURN])
}

// ---------------------------------------------------------------- vakchalana
fn vakchalana(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let malefics = ctx.mal(true);
    let benefics = ctx.ben(true);
    let nav_house = ctx.nav.sign_of(lord2)?;
    let nav_lord = ctx.owner_nav(nav_house)?;
    let cruel = [SUN, MARS, SATURN].contains(&nav_lord);
    let in2 = ctx.in_sign(from(ctx.lagna, 1));
    let assoc = in2.iter().any(|p| benefics.contains(p));
    let asp2 = planets_aspecting_raasi_sane(&ctx.view, from(ctx.lagna, 1));
    let aspect = benefics.iter().any(|b| asp2.contains(b));
    let cond = malefics.contains(&lord2) && cruel && !(assoc || aspect);
    hit(ctx, cond, &[lord2, nav_lord])
}

// ---------------------------------------------------------------- vishaprayoga
fn vishaprayoga(ctx: &XCtx) -> Found {
    // Always absent: calc returns False when navamsa_chart is None,
    // which holds for both the PP wrapper (passes pp_navamsa only)
    // and the jd wrapper (same).
    let _ = ctx;
    None
}

// ---------------------------------------------------------------- bhratruvriddhi
fn bhratruvriddhi(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let benefics = ctx.ben(true);
    let check = |pid: u8| -> bool {
        let Some(ph) = ctx.s(pid) else {
            return false;
        };
        let joined = ctx
            .in_sign(ph)
            .iter()
            .any(|&b| benefics.contains(&b) && b != pid);
        let aspected = graha_aspected_planets(&ctx.view, pid)
            .iter()
            .any(|b| benefics.contains(b));
        is_strong(pid, ph, false) && (joined || aspected)
    };
    let h3 = from(ctx.lagna, 2);
    let house_joined = ctx.in_sign(h3).iter().any(|p| benefics.contains(p));
    let house_asp = planets_aspecting_raasi_sane(&ctx.view, h3)
        .iter()
        .any(|p| benefics.contains(p));
    hit(
        ctx,
        check(lord3) || check(MARS) || house_joined || house_asp,
        &[lord3, MARS],
    )
}

// ---------------------------------------------------------------- sodaranasa
fn sodaranasa(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let malefics = ctx.mal(true);
    let targets = [
        from(ctx.lagna, 7),
        from(ctx.lagna, 2),
        from(ctx.lagna, 4),
        from(ctx.lagna, 6),
    ];
    let (Some(mh), Some(th)) = (ctx.s(MARS), ctx.s(lord3)) else {
        return None;
    };
    if !targets.contains(&mh) || !targets.contains(&th) {
        return None;
    }
    let asp = planets_aspecting_planet(&ctx.view, MARS);
    let asp_lord = planets_aspecting_planet(&ctx.view, lord3);
    let cond = malefics
        .iter()
        .any(|m| asp.contains(m) || asp_lord.contains(m));
    hit(ctx, cond, &[MARS, lord3])
}

// ---------------------------------------------------------------- ekabhagini
fn ekabhagini(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let cond = ctx.s(MERCURY) == Some(from(ctx.lagna, 2))
        && ctx.s(MOON) == ctx.s(lord3)
        && ctx.s(MOON).is_some()
        && ctx.s(MARS) == ctx.s(SATURN)
        && ctx.s(MARS).is_some();
    hit(ctx, cond, &[MERCURY, MOON, lord3, MARS, SATURN])
}

// ---------------------------------------------------------------- dwadasa_sahodara
fn dwadasa_sahodara(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let lord3_sign = ctx.s(lord3)?;
    let kendras = quadrants(ctx.lagna);
    let cond = kendras.contains(&lord3_sign)
        && in_exaltation(
            MARS,
            ctx.s(MARS)?,
            ctx.view.longitude_of(MARS),
            false,
            false,
        )
        && ctx.s(MARS) == ctx.s(JUPITER)
        && ctx.s(MARS).is_some_and(|s| trines(lord3_sign).contains(&s));
    hit(ctx, cond, &[lord3, MARS, JUPITER])
}

// ---------------------------------------------------------------- sapthasankhya (absolute-sign quirks)
fn sapthasankhya(ctx: &XCtx) -> Found {
    // Python: owner of absolute sign HOUSE_12 (=11); Moon/Jupiter at
    // absolute sign HOUSE_3 (=2). Replicated literally.
    let lord12 = ctx.owner(11)?;
    let cond1 = ctx.s(lord12) == ctx.s(MARS) && ctx.s(lord12).is_some();
    let cond2 = ctx.s(MOON) == Some(2) && ctx.s(JUPITER) == Some(2);
    let not_assoc = ctx.s(VENUS) != Some(2);
    let not_aspected = !graha_aspected_planets(&ctx.view, VENUS).contains(&MOON);
    hit(
        ctx,
        cond1 && cond2 && not_assoc && not_aspected,
        &[lord12, MARS, MOON, JUPITER, VENUS],
    )
}

// ---------------------------------------------------------------- parakrama
fn parakrama(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let benefics = ctx.ben(true);
    let nav_house = ctx.nav.sign_of(lord3)?;
    let cond1 = BENEFIC_SIGNS.contains(&nav_house);
    let lord_house = ctx.s(lord3)?;
    let conj = benefics.iter().any(|&b| ctx.s(b) == Some(lord_house));
    let asp = planets_aspecting_planet(&ctx.view, lord3);
    let aspected = benefics.iter().any(|b| asp.contains(b));
    let mars_ben_sign = ctx.s(MARS).is_some_and(|s| BENEFIC_SIGNS.contains(&s));
    hit(
        ctx,
        cond1 && (conj || aspected) && mars_ben_sign,
        &[lord3, MARS],
    )
}

// ---------------------------------------------------------------- yuddha_praveena
fn yuddha_praveena(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let nav_house_lord3 = ctx.nav.sign_of(lord3)?;
    let lord_of_nav_house = ctx.owner_nav(nav_house_lord3)?;
    let house_of_that = ctx.nav.sign_of(lord_of_nav_house)?;
    let final_lord = ctx.owner_nav(house_of_that)?;
    let final_house = ctx.nav.sign_of(final_lord)?;
    let cond = if ctx.catalogue {
        shadvarga_count(ctx, final_lord) >= 2
    } else {
        strength(final_lord, final_house) == OWNER_RULER
    };
    hit(ctx, cond, &[lord3, final_lord])
}

// ---------------------------------------------------------------- yuddhatpoorvadridhachitta
fn yuddhatpoorva(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let rasi_house = ctx.s(lord3)?;
    let nav_house = ctx.nav.sign_of(lord3)?;
    let exalted = in_exaltation(lord3, rasi_house, ctx.view.longitude_of(lord3), true, false);
    let cojoin_rasi = malefics
        .iter()
        .any(|&mp| mp != lord3 && ctx.s(mp) == Some(rasi_house) && MOVABLE.contains(&rasi_house));
    let cojoin_nav = malefics.iter().any(|&mp| {
        mp != lord3 && ctx.nav.sign_of(mp) == Some(nav_house) && MOVABLE.contains(&nav_house)
    });
    hit(ctx, exalted && (cojoin_rasi || cojoin_nav), &[lord3])
}

// ---------------------------------------------------------------- yuddhatpaschaddrudha
fn yuddhatpascha(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let rasi_house = ctx.s(lord3)?;
    let nav_house = ctx.nav.sign_of(lord3)?;
    if !FIXED.contains(&rasi_house) || !FIXED.contains(&nav_house) {
        return None;
    }
    let dispositor = ctx.owner(rasi_house)?;
    let disp_house = ctx.s(dispositor)?;
    if !in_debilitation(
        dispositor,
        disp_house,
        ctx.view.longitude_of(dispositor),
        false,
        false,
    ) {
        return None;
    }
    let deg = ctx.view.deg_of(lord3)?;
    let deity = amsa_ruler(deg, rasi_house);
    hit(ctx, SHASHTI_KROORA.contains(&deity), &[lord3, dispositor])
}

// ---------------------------------------------------------------- satkathadisravana
fn satkathadisravana(ctx: &XCtx) -> Found {
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let benefics = ctx.ben(true);
    let third = from(ctx.lagna, 2);
    let cond1 = benefics.contains(&lord3);
    let asp_raasi = planets_aspecting_raasi_bug(&ctx.view, third);
    let cond2 = asp_raasi.iter().any(|p| benefics.contains(p));
    let cojoin = benefics
        .iter()
        .any(|&bp| bp != lord3 && ctx.s(bp) == ctx.s(lord3));
    let asp_lord = planets_aspecting_planet(&ctx.view, lord3);
    let aspected = benefics.iter().any(|b| asp_lord.contains(b));
    hit(ctx, cond1 && cond2 && (cojoin || aspected), &[lord3])
}

// ---------------------------------------------------------------- utthama_graha
fn utthama_graha(ctx: &XCtx) -> Found {
    // Catalogue jd wrapper calls _satkathadisravana_yoga_calculation
    // (engine copy-paste bug).
    if ctx.catalogue {
        return satkathadisravana(ctx);
    }
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let benefics = ctx.ben(true);
    let house_lord4 = ctx.s(lord4)?;
    let good: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    let cond1 = good.contains(&house_lord4);
    let joins = benefics.iter().any(|&b| ctx.s(b) == Some(house_lord4));
    let asp = planets_aspecting_planet(&ctx.view, lord4);
    let aspected = benefics.iter().any(|b| asp.contains(b));
    hit(ctx, cond1 && joins && aspected, &[lord4])
}

// ---------------------------------------------------------------- vichitra
fn vichitra(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    let cond = ctx.s(lord4).is_some()
        && ctx.s(lord4) == ctx.s(lord10)
        && ctx.s(SATURN) == ctx.s(lord4)
        && ctx.s(MARS) == ctx.s(lord4);
    hit(ctx, cond, &[lord4, lord10, SATURN, MARS])
}

// ---------------------------------------------------------------- ayatna 189 / 190
fn ayatna_189(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let benefics = ctx.ben(true);
    let in_lagna = ctx.s(lord_lagna) == Some(ctx.lagna) && ctx.s(lord7) == Some(ctx.lagna);
    let in_4th =
        ctx.s(lord_lagna) == Some(from(ctx.lagna, 3)) && ctx.s(lord7) == Some(from(ctx.lagna, 3));
    let asp1 = planets_aspecting_planet(&ctx.view, lord_lagna);
    let asp7 = planets_aspecting_planet(&ctx.view, lord7);
    let cond = (in_lagna || in_4th)
        && (asp1.iter().any(|p| benefics.contains(p)) || asp7.iter().any(|p| benefics.contains(p)));
    hit(ctx, cond, &[lord_lagna, lord7])
}

fn ayatna_190(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let lord9 = ctx.owner(from(ctx.lagna, 8))?;
    let in_kendra = ctx
        .s(lord9)
        .is_some_and(|s| quadrants(ctx.lagna).contains(&s));
    let lord4_house = ctx.s(lord4)?;
    let strong = is_strong(lord4, lord4_house, false) || lord4_house == MOOLA_SIGN[lord4 as usize];
    hit(ctx, in_kendra && strong, &[lord4, lord9])
}

// ---------------------------------------------------------------- grihanasa 191 / 192
fn grihanasa_191(ctx: &XCtx) -> Found {
    // jd wrapper: `nb,_ = benefics_and_malefics(...)` then passes
    // natural_malefics=nb — i.e. the BENEFIC set (engine bug).
    let malefics = if ctx.catalogue {
        ctx.jd_ben.clone()
    } else {
        ctx.mal(true)
    };
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let in12 = ctx.s(lord4) == Some(from(ctx.lagna, 11));
    let asp = planets_aspecting_planet(&ctx.view, lord4);
    let aspected = malefics.iter().any(|m| asp.contains(m));
    hit(ctx, in12 && aspected, &[lord4])
}

fn grihanasa_192(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let nav_sign = ctx.nav.sign_of(lord4)?;
    let nav_dispositor = ctx.owner_nav(nav_sign)?;
    let cond = ctx.s(nav_dispositor) == Some(from(ctx.lagna, 11));
    hit(ctx, cond, &[lord4, nav_dispositor])
}

// ---------------------------------------------------------------- bandhu_pujya 193 / 194
fn bandhu_pujya_193(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let benefics = ctx.ben(true);
    let asp = planets_aspecting_planet(&ctx.view, lord4);
    let cond = benefics.contains(&lord4)
        && benefics.iter().any(|&b| b != lord4 && asp.contains(&b))
        && ctx.s(MERCURY) == Some(ctx.lagna);
    hit(ctx, cond, &[lord4, MERCURY])
}

fn bandhu_pujya_194(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let h4 = from(ctx.lagna, 3);
    let asp_raasi = planets_aspecting_raasi_bug(&ctx.view, h4);
    let asp_planet = planets_aspecting_planet(&ctx.view, lord4);
    let cond = ctx.s(JUPITER) == Some(h4)
        || asp_raasi.contains(&JUPITER)
        || ctx.s(JUPITER) == ctx.s(lord4)
        || asp_planet.contains(&JUPITER);
    hit(ctx, cond, &[lord4, JUPITER])
}

// ---------------------------------------------------------------- bandhubhisthyaktha
fn bandhubhisthyaktha(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let malefics = ctx.mal(true);
    let assoc = associations_pp(&ctx.view, lord4);
    let associated_malefic = malefics.iter().any(|m| assoc.contains(m));
    // Python indexing quirk: planet_positions[lord] (lagna-first
    // list) reads the degree of planet (lord-1); lord 0 reads lagna.
    let evil = match ctx.s(lord4) {
        Some(sign) => {
            let deg_src = if lord4 == 0 {
                ctx.lagna_deg
            } else {
                ctx.view.deg_of(lord4 - 1)
            };
            deg_src.is_some_and(|d| SHASHTI_KROORA.contains(&amsa_ruler(d, sign)))
        }
        None => false,
    };
    let weak = ctx.s(lord4).is_some_and(|s| strength(lord4, s) <= 1);
    hit(ctx, evil || associated_malefic || weak, &[lord4])
}

// ---------------------------------------------------------------- matrudeerghayur 196 / 197
fn matrudeerghayur_196(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let benefics = ctx.ben(true);
    let h4 = from(ctx.lagna, 3);
    let has_ben = ctx.in_sign(h4).iter().any(|p| benefics.contains(p));
    let lord4_exalted = ctx.s(lord4).is_some_and(|s| strength(lord4, s) >= EXALTED);
    let moon_strong = ctx.s(MOON).is_some_and(|s| strength(MOON, s) >= EXALTED);
    hit(ctx, has_ben && lord4_exalted && moon_strong, &[lord4, MOON])
}

fn matrudeerghayur_197(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let nav_sign = ctx.nav.sign_of(lord4)?;
    let nav_lord = ctx.owner_nav(nav_sign)?;
    let nav_lord_house = ctx.s(nav_lord)?;
    let strong = strength(nav_lord, nav_lord_house) >= OWNER_RULER;
    let moon = ctx.s(MOON)?;
    let cond = strong
        && quadrants(ctx.lagna).contains(&nav_lord_house)
        && quadrants(moon).contains(&nav_lord_house);
    hit(ctx, cond, &[lord4, nav_lord])
}

// ---------------------------------------------------------------- matrunasa 198 / 199
fn matrunasa_198(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let moon_house = ctx.s(MOON)?;
    let in_moon_house = ctx.in_sign(moon_house);
    let assoc = in_moon_house.iter().any(|p| malefics.contains(p));
    let asp = planets_aspecting_raasi_sane(&ctx.view, moon_house);
    let aspected = malefics.iter().any(|m| asp.contains(m));
    let prev_m = ctx
        .in_sign((moon_house + 11) % 12)
        .iter()
        .any(|p| malefics.contains(p));
    let next_m = ctx
        .in_sign(from(moon_house, 1))
        .iter()
        .any(|p| malefics.contains(p));
    hit(ctx, (prev_m && next_m) || assoc || aspected, &[MOON])
}

fn matrunasa_199(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let nav_house = ctx.nav.sign_of(lord4)?;
    let lord_nav_house = ctx.owner_nav(nav_house)?;
    let nav_house_step_b = ctx.nav.sign_of(lord_nav_house)?;
    let final_planet = ctx.owner_nav(nav_house_step_b)?;
    let dusthanas_lagna: Vec<usize> = [5usize, 7, 11]
        .iter()
        .map(|&o| from(ctx.lagna, o))
        .collect();
    let cond = ctx
        .s(final_planet)
        .is_some_and(|s| dusthanas_lagna.contains(&s));
    hit(ctx, cond, &[lord4, final_planet])
}

// ---------------------------------------------------------------- kapata 202 / 203 (204: mandi-required, absent)
fn kapata_202(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let h4 = from(ctx.lagna, 3);
    let joins4 = malefics.iter().any(|&m| ctx.s(m) == Some(h4));
    let lord_house = ctx.s(lord4)?;
    let asp = graha_aspected_planets(&ctx.view, lord4);
    let asp_mal = malefics.iter().any(|m| asp.contains(m));
    let joined_mal = malefics.iter().any(|&m| ctx.s(m) == Some(lord_house));
    let prev_m = ctx
        .in_sign((lord_house + 11) % 12)
        .iter()
        .any(|p| malefics.contains(p));
    let next_m = ctx
        .in_sign(from(lord_house, 1))
        .iter()
        .any(|p| malefics.contains(p));
    let cond = joins4 && (asp_mal || joined_mal || (prev_m && next_m));
    hit(ctx, cond, &[lord4])
}

fn kapata_203(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let h4 = from(ctx.lagna, 3);
    let occupied = ctx.s(SATURN) == Some(h4) && ctx.s(MARS) == Some(h4) && ctx.s(RAHU) == Some(h4);
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    let asp = graha_aspected_planets(&ctx.view, lord10);
    let cond = occupied && malefics.contains(&lord10) && malefics.iter().any(|m| asp.contains(m));
    hit(ctx, cond, &[lord10, SATURN, MARS, RAHU])
}

// ---------------------------------------------------------------- nishkapata 205 / 206
fn nishkapata_205(ctx: &XCtx) -> Found {
    let benefics = ctx.ben(true);
    let h4 = from(ctx.lagna, 3);
    let in4 = ctx.in_sign(h4);
    let benefic_occ = in4.iter().any(|p| benefics.contains(p));
    let strong = in4.iter().any(|&p| is_strong(p, h4, false));
    let cond = benefic_occ || strong || BENEFIC_SIGNS.contains(&h4);
    hit(ctx, cond, &[JUPITER, VENUS])
}

fn nishkapata_206(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let benefics = ctx.ben(true);
    let llh = ctx.s(lord_lagna)?;
    let in4 = llh == from(ctx.lagna, 3);
    let cojoin = benefics.iter().any(|&b| ctx.s(b) == Some(llh));
    let asp = graha_aspected_planets(&ctx.view, lord_lagna);
    let aspected = benefics.iter().any(|b| asp.contains(b));
    let score = if ctx.catalogue {
        dhasavarga_count(ctx, lord_lagna)
    } else {
        0
    };
    let cond = in4 && (cojoin || aspected || score == 3 || score == 6);
    hit(ctx, cond, &[lord_lagna])
}

// ---------------------------------------------------------------- matru_satrutwa / matru_sneha
fn matru_satrutwa(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let malefics = ctx.mal(true);
    let mercury_lord_both = ctx.s(MERCURY) == Some(ctx.lagna) && ctx.s(lord4) == Some(ctx.lagna);
    let cojoin = malefics.iter().any(|&m| ctx.s(m) == Some(ctx.lagna));
    let asp = graha_aspected_planets(&ctx.view, MERCURY);
    let aspected = malefics.iter().any(|m| asp.contains(m));
    hit(
        ctx,
        mercury_lord_both && (cojoin || aspected),
        &[MERCURY, lord4],
    )
}

fn matru_sneha(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let benefics = ctx.ben(true);
    if lagna_lord == lord4 {
        return hit(ctx, true, &[lagna_lord, lord4]);
    }
    let (Some(llh), Some(l4h)) = (ctx.s(lagna_lord), ctx.s(lord4)) else {
        return None;
    };
    // temp friends: planets in temporary_friend_raasi_positions from lord's sign
    let temp_friends_of = |lord: u8, exclude: u8| -> Vec<u8> {
        let Some(ls) = ctx.s(lord) else {
            return Vec::new();
        };
        (0..=8u8)
            .filter(|&p| {
                p != exclude
                    && ctx
                        .s(p)
                        .is_some_and(|h| TEMP_FRIEND_SIGNS.contains(&((h + 12 - ls) % 12)))
            })
            .collect()
    };
    let tf_ll = temp_friends_of(lagna_lord, lagna_lord);
    let tf_l4 = temp_friends_of(lord4, lord4);
    let var2_1 = tf_l4.contains(&lagna_lord) && tf_ll.contains(&lord4);
    let var2_2 = FRIENDLY_PLANETS[lord4 as usize].contains(&lagna_lord)
        && FRIENDLY_PLANETS[lagna_lord as usize].contains(&lord4);
    let asp_ll = graha_aspected_planets(&ctx.view, lagna_lord);
    let asp_l4 = graha_aspected_planets(&ctx.view, lord4);
    let var3 =
        benefics.iter().any(|b| asp_ll.contains(b)) && benefics.iter().any(|b| asp_l4.contains(b));
    let _ = (llh, l4h);
    hit(ctx, var2_1 || var2_2 || var3, &[lagna_lord, lord4])
}

// ---------------------------------------------------------------- vahana 209 / 210
fn vahana_209(ctx: &XCtx) -> Found {
    let lagna_lord = ctx.owner(ctx.lagna)?;
    let cond = [3usize, 8, 10]
        .iter()
        .any(|&o| ctx.s(lagna_lord) == Some(from(ctx.lagna, o)));
    hit(ctx, cond, &[lagna_lord])
}

fn vahana_210(ctx: &XCtx) -> Found {
    let lord4 = ctx.owner(from(ctx.lagna, 3))?;
    let lord4_house = ctx.s(lord4)?;
    if !in_exaltation(
        lord4,
        lord4_house,
        ctx.view.longitude_of(lord4),
        false,
        false,
    ) {
        return None;
    }
    let exalt_sign_lord = ctx.owner(lord4_house)?;
    let exalt_house = ctx.s(exalt_sign_lord)?;
    let cond =
        quadrants(ctx.lagna).contains(&exalt_house) || trines(ctx.lagna).contains(&exalt_house);
    hit(ctx, cond, &[lord4, exalt_sign_lord])
}

// ---------------------------------------------------------------- anapathya (is_planet_weak)
fn anapathya(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let weak = |p: u8| is_planet_weak_pp(&ctx.view, p, ctx.lagna, &malefics);
    let cond = weak(JUPITER) && weak(lord_lagna) && weak(lord5) && weak(lord7);
    hit(ctx, cond, &[JUPITER, lord_lagna, lord5, lord7])
}

// ---------------------------------------------------------------- sarpasaapa 212-215
fn sarpasaapa_212(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h5 = from(ctx.lagna, 4);
    let rahu_in_5 = ctx.s(RAHU) == Some(h5);
    let mars_asp = graha_aspected_planets(&ctx.view, MARS).contains(&RAHU);
    let cond = rahu_in_5 && (mars_asp || lord5 == MARS);
    hit(ctx, cond, &[RAHU, MARS, lord5])
}

fn sarpasaapa_213(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h5 = from(ctx.lagna, 4);
    let lord5_house = ctx.s(lord5)?;
    let rahu_with_lord = ctx.s(RAHU) == Some(lord5_house);
    let saturn_in_5 = ctx.s(SATURN) == Some(h5);
    let moon_asp = graha_aspected_signs(&ctx.view, MOON)
        .iter()
        .map(|&h| (h + 12 - ctx.lagna) % 12)
        .collect::<Vec<_>>();
    let moon_aspects_5 = moon_asp.contains(&h5);
    let moon_in_5 = ctx.s(MOON) == Some(h5);
    hit(
        ctx,
        rahu_with_lord && saturn_in_5 && (moon_aspects_5 || moon_in_5),
        &[lord5, RAHU, SATURN, MOON],
    )
}

fn sarpasaapa_214(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let lord5_house = ctx.s(lord5)?;
    let cond = ctx.s(JUPITER) == ctx.s(MARS)
        && ctx.s(JUPITER).is_some()
        && ctx.s(RAHU) == Some(ctx.lagna)
        && dushthanas(ctx.lagna).contains(&lord5_house);
    hit(ctx, cond, &[lord5, JUPITER, MARS, RAHU])
}

fn sarpasaapa_215(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h5 = from(ctx.lagna, 4);
    let merc_asp = graha_aspected_signs(&ctx.view, MERCURY)
        .iter()
        .map(|&h| (h + 12 - ctx.lagna) % 12)
        .collect::<Vec<_>>();
    let cond = lord5 == MARS
        && ctx.s(RAHU) == Some(h5)
        && (ctx.s(MERCURY) == Some(h5) || merc_asp.contains(&h5));
    hit(ctx, cond, &[lord5, RAHU, MERCURY])
}

// ---------------------------------------------------------------- pithru / maathru / bhraathru / pretha saapa
fn pithru_saapa(ctx: &XCtx) -> Found {
    // Always absent: the calc guard `if chart_navamsa is None or
    // chart_navamsa is None` fires whenever callers pass
    // planet_positions_navamsa (both PP and jd wrappers do, and
    // neither passes chart_navamsa).
    let _ = ctx;
    None
}

fn maathru_saapa(ctx: &XCtx) -> Found {
    // Python calc returns only in the chart-only branch; both the
    // PP and jd wrappers pass planet_positions, so this is always
    // absent in the engine (returns None). Replicated.
    let _ = ctx;
    None
}

fn bhraathru_saapa(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h8 = from(ctx.lagna, 7);
    let h5 = from(ctx.lagna, 4);
    let cond = ctx.s(lord_lagna) == Some(h8)
        && ctx.s(lord5) == Some(h8)
        && ctx.s(lord3) == Some(h5)
        && ctx.s(MARS) == Some(h5)
        && ctx.s(RAHU) == Some(h5);
    hit(ctx, cond, &[lord_lagna, lord3, lord5, MARS, RAHU])
}

fn pretha_saapa(ctx: &XCtx) -> Found {
    let h5 = from(ctx.lagna, 4);
    let cond = ctx.s(SUN) == Some(h5)
        && ctx.s(SATURN) == Some(h5)
        && ctx.s(MOON) == Some(from(ctx.lagna, 6))
        && ctx.s(RAHU) == Some(ctx.lagna)
        && ctx.s(JUPITER) == Some(from(ctx.lagna, 11));
    hit(ctx, cond, &[SUN, SATURN, MOON, RAHU, JUPITER])
}

// ---------------------------------------------------------------- bahu_puthra 220/221
fn bahu_puthra_220(ctx: &XCtx) -> Found {
    let h5 = from(ctx.lagna, 4);
    let cond = ctx.s(RAHU) == Some(h5) && ctx.nav.sign_of(RAHU).is_some_and(|s| s != 10 && s != 9);
    hit(ctx, cond, &[RAHU])
}

fn bahu_puthra_221(ctx: &XCtx) -> Found {
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let nav_of_lord7 = ctx.nav.sign_of(lord7)?;
    let step2 = ctx.owner_nav(nav_of_lord7)?;
    let step3_sign = ctx.s(step2)?;
    let cond = [ctx.lagna, from(ctx.lagna, 1), from(ctx.lagna, 4)].contains(&step3_sign);
    hit(ctx, cond, &[lord7, step2])
}

// ---------------------------------------------------------------- dattha_puthra 222/223
fn dattha_puthra_222(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let h5 = from(ctx.lagna, 4);
    let mars_saturn_5 = ctx.s(MARS) == Some(h5) && ctx.s(SATURN) == Some(h5);
    let cojoin_merc = ctx.s(lord_lagna) == ctx.s(MERCURY) && ctx.s(lord_lagna).is_some();
    let asp_merc = graha_aspected_planets(&ctx.view, MERCURY).contains(&lord_lagna);
    let in_merc_signs = lord_lagna == 2 || lord_lagna == 5;
    hit(
        ctx,
        mars_saturn_5 && (cojoin_merc || asp_merc || in_merc_signs),
        &[lord_lagna, MARS, SATURN, MERCURY],
    )
}

fn dattha_puthra_223(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    if ctx.s(lord7) != Some(from(ctx.lagna, 10)) {
        return None;
    }
    let benefics = ctx.ben(true);
    let lord5_house = ctx.s(lord5)?;
    if !benefics.iter().any(|&b| ctx.s(b) == Some(lord5_house)) {
        return None;
    }
    let h5 = from(ctx.lagna, 4);
    let cond = ctx.s(MARS) == Some(h5) || ctx.s(SATURN) == Some(h5);
    hit(ctx, cond, &[lord5, lord7, MARS, SATURN])
}

// ---------------------------------------------------------------- aputhra / eka / suputhra
fn aputhra(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let cond = ctx
        .s(lord5)
        .is_some_and(|s| dushthanas(ctx.lagna).contains(&s));
    hit(ctx, cond, &[lord5])
}

fn eka_puthra(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let lord5_house = ctx.s(lord5)?;
    let cond =
        quadrants(ctx.lagna).contains(&lord5_house) || trines(ctx.lagna).contains(&lord5_house);
    hit(ctx, cond, &[lord5])
}

fn suputhra(ctx: &XCtx) -> Found {
    let cond = (ctx.lagna == LEO_IDX || ctx.lagna == SCORPIO_IDX)
        && ctx.s(SUN).is_some_and(|s| is_strong(SUN, s, false));
    hit(ctx, cond, &[SUN])
}

const LEO_IDX: usize = 4;
const SCORPIO_IDX: usize = 7;

// ---------------------------------------------------------------- kaalanirdesat 227-230
fn kaalanirdesat_227(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h5 = from(ctx.lagna, 4);
    let cond = ctx.s(JUPITER) == Some(h5) && ctx.s(lord5) == ctx.s(VENUS);
    hit(ctx, cond, &[JUPITER, lord5, VENUS])
}

fn kaalanirdesat_228(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let jup = ctx.s(JUPITER)?;
    let ven = ctx.s(VENUS)?;
    let cond = jup == from(ctx.lagna, 8) && ven == from(jup, 8) && ctx.s(lord_lagna) == Some(ven);
    hit(ctx, cond, &[JUPITER, VENUS, lord_lagna])
}

fn kaalanirdesat_229(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h5 = from(ctx.lagna, 4);
    let jup_deb = ctx
        .s(JUPITER)
        .is_some_and(|s| in_debilitation(JUPITER, s, ctx.view.longitude_of(JUPITER), true, false));
    let lord5_house = ctx.s(lord5)?;
    let with_malefic = malefics.iter().any(|&mp| ctx.s(mp) == Some(lord5_house));
    let cond = ctx.s(RAHU) == Some(h5) && jup_deb && with_malefic;
    hit(ctx, cond, &[RAHU, JUPITER, lord5])
}

fn kaalanirdesat_230(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let h5 = from(ctx.lagna, 4);
    let jup5_house = from(ctx.s(JUPITER)?, 4);
    let malefic_in = |h: usize| malefics.iter().any(|&mp| ctx.s(mp) == Some(h));
    let malefic_asp = |h: usize| {
        let asp = planets_aspecting_raasi_bug(&ctx.view, h);
        malefics.iter().any(|m| asp.contains(m))
    };
    let cond =
        (malefic_in(h5) || malefic_asp(h5)) && (malefic_in(jup5_house) || malefic_asp(jup5_house));
    hit(ctx, cond, &[JUPITER, RAHU, SATURN])
}

// ---------------------------------------------------------------- buddhi family
fn buddhimaturya(ctx: &XCtx) -> Found {
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let benefics = ctx.ben(true);
    if !benefics.contains(&lord5) {
        return None;
    }
    let asp = planets_aspecting_planet(&ctx.view, lord5);
    let cond = benefics.iter().any(|&b| ctx.s(b) == ctx.s(lord5))
        || benefics.iter().any(|b| asp.contains(b))
        || ctx.s(lord5).is_some_and(|s| BENEFIC_SIGNS.contains(&s));
    hit(ctx, cond, &[lord5])
}

fn theevrabuddhi(ctx: &XCtx) -> Found {
    let nav_lagna = ctx.nav.lagna?;
    let lord5_rasi = ctx.owner(from(ctx.lagna, 4))?;
    let lord_lagna_nav = ctx.owner_nav(nav_lagna)?;
    let ben_rasi = ctx.ben(true);
    let ben_nav: Vec<u8> = if ctx.catalogue {
        ctx.jd_ben.clone()
    } else {
        benefics_chart(&ctx.nav)
    };
    let cond1 = ben_rasi.contains(&lord5_rasi);
    let cond2 = ctx.nav.sign_of(lord5_rasi) == Some(nav_lagna);
    let asp = planets_aspecting_planet(&ctx.view, lord_lagna_nav);
    let cond3 = ben_nav.contains(&lord_lagna_nav) || ben_rasi.iter().any(|b| asp.contains(b));
    hit(ctx, cond1 && cond2 && cond3, &[lord5_rasi, lord_lagna_nav])
}

fn buddhi_jada(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let h5 = from(ctx.lagna, 4);
    let l5_house = ctx.s(lord5)?;
    let asp_ll = planets_aspecting_planet(&ctx.view, lord_lagna);
    let by_malefic = malefics.iter().any(|m| asp_ll.contains(m));
    let saturn_in_5 = ctx.s(SATURN) == Some(h5);
    let saturn_asp_ll = asp_ll.contains(&SATURN);
    let yoga_a = (!asp_ll.is_empty() || by_malefic) && saturn_in_5 && saturn_asp_ll;
    if yoga_a {
        return hit(ctx, true, &[lord_lagna, lord5, SATURN]);
    }
    let conjoins = malefics.iter().any(|&mp| ctx.s(mp) == Some(l5_house));
    let asp_l5 = planets_aspecting_planet(&ctx.view, lord5);
    let cond = conjoins && (asp_l5.contains(&SATURN) || ctx.s(MOON) == Some(h5));
    hit(ctx, cond, &[lord_lagna, lord5, SATURN, MOON])
}

// ---------------------------------------------------------------- thrikaala_gnana
fn thrikaala_gnana(ctx: &XCtx) -> Found {
    let jup_house = ctx.s(JUPITER)?;
    let jup_deg = ctx.view.deg_of(JUPITER)?;
    let total_long = jup_house as f64 * 30.0 + jup_deg;
    let nav_index = ((total_long / (30.0 / 9.0)) as i64) % 12;
    let own_nav = nav_index == 8 || nav_index == 11;
    let shasti_count = (jup_deg * 2.0) as i64 + 1;
    let mridu = if jup_house % 2 == 0 {
        shasti_count == 19
    } else {
        shasti_count == 42
    };
    if mridu && own_nav {
        return hit(ctx, true, &[JUPITER]);
    }
    if ctx.catalogue && dhasavarga_count(ctx, JUPITER) >= 4 {
        let benefics = ctx.ben(true);
        let asp = planets_aspecting_planet(&ctx.view, JUPITER);
        let aspected = benefics.iter().any(|b| asp.contains(b));
        let conjoined = benefics
            .iter()
            .any(|&b| b != JUPITER && ctx.s(b) == Some(jup_house));
        return hit(ctx, aspected || conjoined, &[JUPITER]);
    }
    None
}

// ---------------------------------------------------------------- jara / jarajaputra / bahu_sthree / satkalatra
fn jara(ctx: &XCtx) -> Found {
    let lord2 = ctx.owner(from(ctx.lagna, 1))?;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let lord10 = ctx.owner(from(ctx.lagna, 9))?;
    let h10 = from(ctx.lagna, 9);
    let cond = ctx.s(lord2) == Some(h10) && ctx.s(lord7) == Some(h10) && ctx.s(lord10) == Some(h10);
    hit(ctx, cond, &[lord2, lord7, lord10])
}

fn jarajaputra(ctx: &XCtx) -> Found {
    // PP wrapper passes positions positionally into the calc's
    // chart_1d slot (KeyError downstream) -> absent in PP mode.
    // The jd wrapper calls the calc correctly.
    if !ctx.catalogue {
        return None;
    }
    let lord5 = ctx.owner(from(ctx.lagna, 4))?;
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let benefics = ctx.ben(true);
    let (Some(h5), Some(h6), Some(h7)) = (ctx.s(lord5), ctx.s(lord6), ctx.s(lord7)) else {
        return None;
    };
    if !(is_strong(lord5, h5, false) && is_strong(lord7, h7, false)) {
        return None;
    }
    if !(h5 == h6 && h7 == h6) {
        return None;
    }
    let asp5 = planets_aspecting_planet(&ctx.view, lord5);
    let asp7 = planets_aspecting_planet(&ctx.view, lord7);
    let cond =
        benefics.iter().any(|b| asp5.contains(b)) && benefics.iter().any(|b| asp7.contains(b));
    hit(ctx, cond, &[lord5, lord6, lord7])
}

fn bahu_sthree(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let conj = ctx.s(lord_lagna).is_some() && ctx.s(lord_lagna) == ctx.s(lord7);
    let asp_ll = planets_aspecting_planet(&ctx.view, lord_lagna);
    let asp_l7 = planets_aspecting_planet(&ctx.view, lord7);
    let mutual = asp_ll.contains(&lord7) && asp_l7.contains(&lord_lagna);
    hit(ctx, conj || mutual, &[lord_lagna, lord7])
}

fn satkalatra(ctx: &XCtx) -> Found {
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let l7h = ctx.s(lord7)?;
    let asp_l7 = planets_aspecting_planet(&ctx.view, lord7);
    let asp_ven = planets_aspecting_planet(&ctx.view, VENUS);
    let l7_cond = ctx.s(lord7) == ctx.s(JUPITER)
        || ctx.s(lord7) == ctx.s(MERCURY)
        || asp_l7.contains(&JUPITER)
        || asp_l7.contains(&MERCURY);
    let ven_cond = ctx.s(VENUS) == ctx.s(JUPITER)
        || ctx.s(VENUS) == ctx.s(MERCURY)
        || asp_ven.contains(&JUPITER)
        || asp_ven.contains(&MERCURY);
    let _ = l7h;
    hit(ctx, l7_cond || ven_cond, &[lord7, VENUS, JUPITER, MERCURY])
}

// ---------------------------------------------------------------- bhaga_chumbana (nava-navamsa)
fn bhaga_chumbana(ctx: &XCtx) -> Found {
    // PP wrapper supplies navamsa_chart(pp) (D9), not the D81
    // nava-navamsa chart the calc default would compute.
    let nn = &ctx.nav;
    let lord7 = ctx.owner(from(ctx.lagna, 6))?;
    let lord1 = ctx.owner(ctx.lagna)?;
    let h4 = from(ctx.lagna, 3);
    if ctx.s(lord7) == Some(h4) && ctx.s(VENUS) == Some(h4) {
        return hit(ctx, true, &[lord7, VENUS]);
    }
    let l1_house = ctx.s(lord1)?;
    if in_debilitation(lord1, l1_house, ctx.view.longitude_of(lord1), true, true) {
        return hit(ctx, true, &[lord1]);
    }
    let cond = nn
        .sign_of(lord1)
        .is_some_and(|s| strength(lord1, s) == DEBILITATED);
    let _ = nn;
    hit(ctx, cond, &[lord1])
}

// ---------------------------------------------------------------- bhaagya
fn bhaagya(ctx: &XCtx) -> Found {
    let benefics = ctx.ben(true);
    let houses = [ctx.lagna, from(ctx.lagna, 2), from(ctx.lagna, 4)];
    let in_houses: Vec<u8> = benefics
        .iter()
        .copied()
        .filter(|&b| ctx.s(b).is_some_and(|s| houses.contains(&s)))
        .collect();
    if in_houses.is_empty() {
        return None;
    }
    let strong: Vec<u8> = in_houses
        .iter()
        .copied()
        .filter(|&b| ctx.s(b).is_some_and(|s| is_strong(b, s, false)))
        .collect();
    if strong.is_empty() {
        return None;
    }
    let asp9 = planets_aspecting_raasi_bug(&ctx.view, from(ctx.lagna, 8));
    let cond = strong.iter().any(|b| asp9.contains(b));
    hit(ctx, cond, &strong)
}

// ---------------------------------------------------------------- jananatpurvam / dhatrutwa
fn jananatpurvam(ctx: &XCtx) -> Found {
    let sun = ctx.s(SUN)?;
    if ![5usize, 7, 11].iter().any(|&o| sun == from(ctx.lagna, o)) {
        return None;
    }
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    let lord12 = ctx.owner(from(ctx.lagna, 11))?;
    let cond = ctx.s(lord12) == Some(ctx.lagna) && ctx.s(lord6) == Some(from(ctx.lagna, 4));
    hit(ctx, cond, &[SUN, lord6, lord12])
}

fn dhatrutwa(ctx: &XCtx) -> Found {
    let lord9 = ctx.owner(from(ctx.lagna, 8))?;
    let lord9_house = ctx.s(lord9)?;
    if strength(lord9, lord9_house) < EXALTED {
        return None;
    }
    let benefics = ctx.ben(true);
    let asp = planets_aspecting_planet(&ctx.view, lord9);
    if !benefics.iter().any(|b| asp.contains(b)) {
        return None;
    }
    let h9 = from(ctx.lagna, 8);
    let cond = benefics.iter().any(|&b| ctx.s(b) == Some(h9));
    hit(ctx, cond, &[lord9])
}

// ---------------------------------------------------------------- apakeerthi
fn apakeerthi(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let h10 = from(ctx.lagna, 9);
    if !(ctx.s(SUN) == Some(h10) && ctx.s(SATURN) == Some(h10)) {
        return None;
    }
    let asp_bug = planets_aspecting_raasi_bug(&ctx.view, h10);
    if malefics.iter().any(|m| asp_bug.contains(m)) {
        return hit(ctx, true, &[SUN, SATURN]);
    }
    let sun_nav_lord = ctx.owner_nav(ctx.nav.sign_of(SUN)?)?;
    let sat_nav_lord = ctx.owner_nav(ctx.nav.sign_of(SATURN)?)?;
    if malefics.contains(&sun_nav_lord) && malefics.contains(&sat_nav_lord) {
        return hit(ctx, true, &[SUN, SATURN]);
    }
    let kroora = |p: u8| {
        ctx.view
            .deg_of(p)
            .zip(ctx.s(p))
            .is_some_and(|(d, s)| SHASHTI_KROORA.contains(&amsa_ruler(d, s)))
    };
    hit(ctx, kroora(SUN) && kroora(SATURN), &[SUN, SATURN])
}

// ---------------------------------------------------------------- vrana / sisnavyadhi / kushtaroga
fn vrana(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    if !malefics.contains(&lord6) {
        return None;
    }
    let houses = [ctx.lagna, from(ctx.lagna, 7), from(ctx.lagna, 9)];
    hit(
        ctx,
        ctx.s(lord6).is_some_and(|s| houses.contains(&s)),
        &[lord6],
    )
}

fn sisnavyadhi(ctx: &XCtx) -> Found {
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    let lord8 = ctx.owner(from(ctx.lagna, 7))?;
    let cond = ctx.s(MERCURY) == Some(ctx.lagna)
        && ctx.s(lord6) == Some(ctx.lagna)
        && ctx.s(lord8) == Some(ctx.lagna);
    hit(ctx, cond, &[MERCURY, lord6, lord8])
}

fn kushtaroga_268(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let h4 = from(ctx.lagna, 3);
    let h12 = from(ctx.lagna, 11);
    let in_h = |h: usize| {
        ctx.s(MARS) == Some(h) && ctx.s(MERCURY) == Some(h) && ctx.s(lord_lagna) == Some(h)
    };
    hit(ctx, in_h(h4) || in_h(h12), &[lord_lagna, MARS, MERCURY])
}

fn kushtaroga_269(ctx: &XCtx) -> Found {
    let h6 = from(ctx.lagna, 5);
    let cond = ctx.s(MOON) == Some(h6) && ctx.s(SATURN) == Some(h6) && ctx.s(JUPITER) == Some(h6);
    hit(ctx, cond, &[MOON, SATURN, JUPITER])
}

// ---------------------------------------------------------------- bhandhana / karascheda / sirachcheda
fn bhandhana(ctx: &XCtx) -> Found {
    let lord_lagna = ctx.owner(ctx.lagna)?;
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    let llh = ctx.s(lord_lagna)?;
    if ctx.s(lord6) != Some(llh) {
        return None;
    }
    let favorable: Vec<usize> = quadrants(ctx.lagna)
        .iter()
        .chain(trines(ctx.lagna).iter())
        .copied()
        .collect();
    let cond = [SATURN, RAHU, KETU]
        .iter()
        .any(|&p| ctx.s(p) == Some(llh) && favorable.contains(&llh));
    hit(ctx, cond, &[lord_lagna, lord6, SATURN, RAHU, KETU])
}

fn karascheda(ctx: &XCtx) -> Found {
    let cond =
        ctx.s(SATURN) == Some(from(ctx.lagna, 8)) && ctx.s(JUPITER) == Some(from(ctx.lagna, 2));
    hit(ctx, cond, &[SATURN, JUPITER])
}

fn kroora_ruler(ctx: &XCtx, planet: u8) -> Option<bool> {
    let (s, d) = (ctx.s(planet)?, ctx.view.deg_of(planet)?);
    Some(SHASHTI_KROORA.contains(&amsa_ruler(d, s)))
}

fn sirachcheda(ctx: &XCtx) -> Found {
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    if !(ctx.s(VENUS).is_some() && ctx.s(VENUS) == ctx.s(lord6)) {
        return None;
    }
    let sun_with = ctx.s(SUN) == ctx.s(RAHU) && ctx.s(SUN).is_some();
    let sat_with = ctx.s(SATURN) == ctx.s(RAHU) && ctx.s(SATURN).is_some();
    if !sun_with && !sat_with {
        return None;
    }
    if kroora_ruler(ctx, RAHU) != Some(true) {
        return None;
    }
    let cond = (sun_with && kroora_ruler(ctx, SUN) == Some(true))
        || (sat_with && kroora_ruler(ctx, SATURN) == Some(true));
    // Python requires at least the present conjunction's cruel
    // shashtiamsa when both hold (else-branch); with a single pair
    // it checks that pair. Both-hold case: both must be cruel in
    // the non-shared branch.
    let cond = if sun_with && sat_with {
        kroora_ruler(ctx, SUN) == Some(true) && kroora_ruler(ctx, SATURN) == Some(true)
    } else {
        cond
    };
    hit(ctx, cond, &[VENUS, lord6, SUN, SATURN, RAHU])
}

// ---------------------------------------------------------------- dhurmarana
fn dhurmarana(ctx: &XCtx) -> Found {
    // Always absent in both modes, replicated from Python:
    // PP (maandi_house=None) the calc's conditional-expression
    // precedence makes moon_in_afflicted_houses False; catalogue
    // (jd) mode needs the Mandi sign, which is excluded here.
    let _ = ctx;
    None
}

// ---------------------------------------------------------------- yuddha_marana
fn yuddha_marana(ctx: &XCtx) -> Found {
    let lagna_sign = ctx.lagna;
    if ![0usize, 2, 5, 7].contains(&lagna_sign) {
        // const.MESHAM=0, MITHUNAM=2, KANNI=5, VIRUCHIGAM=7
        return None;
    }
    let lord3 = ctx.owner(from(ctx.lagna, 2))?;
    let mars_house = ctx.s(MARS)?;
    if ctx.s(lord3) != Some(mars_house) {
        return None;
    }
    // Python `_yuddha_marana_yoga_calculation`: Maandi branch first
    // (needs the supplied Maandi D1 longitude -> sign + shashtiamsa
    // ruler), then the derivable Saturn/Rahu shashtiamsa branches
    // (jd-wrapper mode only; the PP wrapper passes None for their
    // rulers), then the drekkana variation.
    if let Some((maandi_sign, maandi_deg)) = ctx.maandi {
        let maandi_cruel = SHASHTI_KROORA.contains(&amsa_ruler(maandi_deg, maandi_sign));
        if maandi_cruel && ctx.s(MARS) == Some(maandi_sign % 12) {
            return hit(ctx, true, &[MARS, lord3, SATURN, RAHU]);
        }
    }
    if ctx.catalogue {
        // Derivable branches (shashtiamsa rulers of Saturn/Rahu
        // from positions).
        let sat_branch =
            kroora_ruler(ctx, SATURN) == Some(true) && ctx.s(SATURN) == Some(mars_house);
        let rahu_branch = kroora_ruler(ctx, RAHU) == Some(true) && ctx.s(RAHU) == Some(mars_house);
        if sat_branch || rahu_branch {
            return hit(ctx, true, &[MARS, lord3, SATURN, RAHU]);
        }
    }
    // Variation (both PP and catalogue fallthrough):
    // drekkana lord of Saturn's drekkana in Mars sign / aspected
    // by Mars / in Mars navamsa.
    let d3 = drekkana_view(&ctx.view, ctx.lagna, ctx.lagna_deg);
    let sat_d3_sign = d3.sign_of(SATURN)?;
    let drek_lord = owner_pp(&d3, sat_d3_sign)?;
    let in_mars_rasi = ctx.s(drek_lord).is_some_and(|s| s == 0 || s == 7);
    let asp_mars = planets_aspecting_planet(&ctx.view, drek_lord).contains(&MARS);
    let in_mars_nav = ctx.nav.sign_of(drek_lord).is_some_and(|s| s == 0 || s == 7);
    hit(
        ctx,
        in_mars_rasi || asp_mars || in_mars_nav,
        &[MARS, lord3, SATURN],
    )
}

// ---------------------------------------------------------------- pittharoga / putrakalatraheena
fn pittharoga(ctx: &XCtx) -> Found {
    let malefics: Vec<u8> = ctx.mal(true).into_iter().filter(|&m| m != SUN).collect();
    let h6 = from(ctx.lagna, 5);
    if ctx.s(SUN) != Some(h6) {
        return None;
    }
    let sun_house = ctx.s(SUN)?;
    let with_sun: Vec<u8> = malefics
        .iter()
        .copied()
        .filter(|&m| ctx.s(m) == Some(sun_house))
        .collect();
    if with_sun.is_empty() {
        return None;
    }
    let asp = planets_aspecting_planet(&ctx.view, SUN);
    let cond = malefics
        .iter()
        .any(|m| asp.contains(m) && !with_sun.contains(m));
    hit(ctx, cond, &[SUN])
}

fn putrakalatraheena(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    if !malefics.contains(&MOON) {
        return None; // PP const malefics never contain Moon; jd may (waning)
    }
    if ctx.s(MOON) != Some(from(ctx.lagna, 4)) {
        return None;
    }
    let has_malefic = |h: usize| malefics.iter().any(|&mp| ctx.s(mp) == Some(h));
    let cond = has_malefic(ctx.lagna)
        && has_malefic(from(ctx.lagna, 6))
        && has_malefic(from(ctx.lagna, 11));
    hit(ctx, cond, &[MOON])
}

// ---------------------------------------------------------------- bharyasahavyabhichara / vamsacheda
fn bharyasahavyabhichara(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let h7 = from(ctx.lagna, 6);
    let base = ctx.s(MOON) == Some(h7)
        && ctx.s(VENUS) == Some(h7)
        && ctx.s(SATURN) == Some(h7)
        && ctx.s(MARS) == Some(h7);
    if base {
        return hit(ctx, true, &[MOON, VENUS, SATURN, MARS]);
    }
    let lord7 = ctx.owner(h7)?;
    let a_conj = ctx.s(lord7) == ctx.s(VENUS) && ctx.s(lord7).is_some();
    let asp_l7 = planets_aspecting_planet(&ctx.view, lord7);
    let b_asp = asp_l7.contains(&SATURN);
    let asp_house_bug = planets_aspecting_raasi_bug(&ctx.view, h7);
    let c_house = asp_house_bug.contains(&SATURN) && asp_house_bug.contains(&MARS);
    let venus_house = ctx.s(VENUS)?;
    let moon_house = ctx.s(MOON)?;
    let venus_affl = malefics.iter().any(|&m| ctx.s(m) == Some(venus_house))
        || planets_aspecting_planet(&ctx.view, VENUS)
            .iter()
            .any(|p| malefics.contains(p));
    let moon_affl = malefics.iter().any(|&m| ctx.s(m) == Some(moon_house))
        || planets_aspecting_planet(&ctx.view, MOON)
            .iter()
            .any(|p| malefics.contains(p));
    let cond = a_conj && (b_asp || c_house) && (venus_affl || moon_affl);
    hit(ctx, cond, &[lord7, VENUS, MOON, SATURN, MARS])
}

fn vamsacheda(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let h10 = from(ctx.lagna, 9);
    let h7 = from(ctx.lagna, 6);
    let h4 = from(ctx.lagna, 3);
    let malefic_in = |h: usize| malefics.iter().any(|&m| ctx.s(m) == Some(h));
    let base = ctx.s(MOON) == Some(h10) && ctx.s(VENUS) == Some(h7) && malefic_in(h4);
    let variation =
        ctx.s(MOON) == Some(h7) && ctx.s(VENUS) == Some(h7) && malefic_in(h4) && malefic_in(h10);
    hit(ctx, base || variation, &[MOON, VENUS])
}

// ---------------------------------------------------------------- guhyaroga / angaheena / swetakushta
fn guhyaroga(ctx: &XCtx) -> Found {
    // Python *_from_planet_positions drops the calc result (no
    // return statement), so it is always absent in PP mode.
    if !ctx.catalogue {
        return None;
    }
    // Python `guhyaroga_yoga_from_jd_place` calls
    // `charts.benefics_and_malefics(..., divisional_chart_factor=9)`:
    // the malefic set is computed on the D9 positions (tithi is
    // still the D1 tithi), NOT the D1 set used by `ctx.mal(true)`.
    let malefics = ctx.mal_d9();
    let moon_nav = ctx.nav.sign_of(MOON)?;
    if moon_nav != 3 && moon_nav != 7 {
        return None;
    }
    let cond = malefics
        .iter()
        .any(|&mp| mp != MOON && ctx.nav.sign_of(mp) == Some(moon_nav));
    hit(ctx, cond, &[MOON])
}

fn angaheena(ctx: &XCtx) -> Found {
    let cond = ctx.s(MOON) == Some(from(ctx.lagna, 9))
        && ctx.s(MARS) == Some(from(ctx.lagna, 6))
        && ctx.s(SATURN) == ctx.s(SUN).map(|s| from(s, 1));
    hit(ctx, cond, &[MOON, MARS, SATURN, SUN])
}

fn swetakushta(ctx: &XCtx) -> Found {
    let cond = ctx.s(MARS) == Some(from(ctx.lagna, 1))
        && ctx.s(SATURN) == Some(from(ctx.lagna, 11))
        && ctx.s(MOON) == Some(ctx.lagna)
        && ctx.s(SUN) == Some(from(ctx.lagna, 6));
    hit(ctx, cond, &[MARS, SATURN, MOON, SUN])
}

// ---------------------------------------------------------------- pisacha / andha288 (trine-id quirk)
fn trine_id_quirk(ctx: &XCtx, malefics: &[u8]) -> bool {
    // Python: any(mp in trines_of_the_raasi(lagna) for mp in malefics)
    // compares planet ids against sign indices — replicated.
    let trines = trines(ctx.lagna);
    malefics.iter().any(|&mp| trines.contains(&(mp as usize)))
}

fn pisacha_grastha(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    if !(ctx.s(RAHU) == Some(ctx.lagna) && ctx.s(MOON) == Some(ctx.lagna)) {
        return None;
    }
    hit(ctx, trine_id_quirk(ctx, &malefics), &[RAHU, MOON])
}

fn andha_288(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    if !(ctx.s(RAHU) == Some(ctx.lagna) && ctx.s(SUN) == Some(ctx.lagna)) {
        return None;
    }
    hit(ctx, trine_id_quirk(ctx, &malefics), &[RAHU, SUN])
}

fn andha_289(ctx: &XCtx) -> Found {
    let cond = ctx.s(MARS) == Some(from(ctx.lagna, 1))
        && ctx.s(MOON) == Some(from(ctx.lagna, 5))
        && ctx.s(SATURN) == Some(from(ctx.lagna, 11))
        && ctx.s(SUN) == Some(from(ctx.lagna, 7));
    hit(ctx, cond, &[MARS, MOON, SATURN, SUN])
}

// ---------------------------------------------------------------- vaatharoga / mathibhramana family
fn vaatharoga(ctx: &XCtx) -> Found {
    let cond = ctx.s(JUPITER) == Some(ctx.lagna) && ctx.s(SATURN) == Some(from(ctx.lagna, 6));
    hit(ctx, cond, &[JUPITER, SATURN])
}

fn mathibhramana_291(ctx: &XCtx) -> Found {
    let cond = ctx.s(JUPITER) == Some(ctx.lagna) && ctx.s(MARS) == Some(from(ctx.lagna, 6));
    hit(ctx, cond, &[JUPITER, MARS])
}

fn mathibhramana_292(ctx: &XCtx) -> Found {
    let targets: Vec<usize> = [5usize, 7, 9].iter().map(|&h| ctx.lagna + h - 1).collect();
    let cond =
        ctx.s(SATURN) == Some(ctx.lagna) && ctx.s(MARS).is_some_and(|s| targets.contains(&s));
    hit(ctx, cond, &[SATURN, MARS])
}

fn mathibhramana_293(ctx: &XCtx) -> Found {
    if !ctx.catalogue {
        return None; // PP default is_waning_moon=False
    }
    let waning = ctx.tithi > 15;
    let cond = waning && ctx.s(SATURN) == Some(from(ctx.lagna, 11));
    hit(ctx, cond, &[SATURN, MOON])
}

fn mathibhramana_294(ctx: &XCtx) -> Found {
    let kendras = quadrants(ctx.lagna);
    let cond = ctx.s(MOON).is_some_and(|s| kendras.contains(&s))
        && ctx.s(MERCURY).is_some_and(|s| kendras.contains(&s))
        && !planets_aspecting_planet(&ctx.view, MOON).is_empty()
        && !planets_aspecting_planet(&ctx.view, MERCURY).is_empty();
    hit(ctx, cond, &[MOON, MERCURY])
}

#[allow(dead_code)]
fn mathibhramana(ctx: &XCtx) -> Found {
    mathibhramana_291(ctx)
        .or_else(|| mathibhramana_292(ctx))
        .or_else(|| mathibhramana_293(ctx))
        .or_else(|| mathibhramana_294(ctx))
}

fn mathibhramana_variation(ctx: &XCtx) -> Found {
    let lord6 = ctx.owner(from(ctx.lagna, 5))?;
    let h6 = from(ctx.lagna, 5);
    let var1 = ctx.s(RAHU) == Some(h6) && planets_aspecting_planet(&ctx.view, RAHU).contains(&KETU);
    if var1 {
        return hit(ctx, true, &[RAHU, KETU]);
    }
    if ctx.s(lord6) == ctx.s(MARS) && ctx.s(lord6).is_some() {
        return hit(ctx, true, &[lord6, MARS]);
    }
    if ctx.s(MERCURY) == ctx.s(MARS) && ctx.s(MERCURY).is_some() && ctx.s(MERCURY) == ctx.s(SUN) {
        return hit(ctx, true, &[MERCURY, MARS, SUN]);
    }
    // Navamsa (nava-navamsa) branch; needs navamsa lagna degree.
    let nn = nava_navamsa_view(&ctx.view, ctx.lagna, ctx.lagna_deg);
    let nav_lagna = nn.lagna?;
    let nav_h6 = from(nav_lagna, 5);
    let lord6_in_nav = owner_pp(&nn, nav_h6)?;
    let cond = nn.sign_of(RAHU) == Some(nav_h6)
        && nn.sign_of(MERCURY) == Some(nav_h6)
        && nn.sign_of(lord6_in_nav) == nn.sign_of(MARS)
        && nn.sign_of(MARS).is_some();
    hit(ctx, cond, &[RAHU, MERCURY, lord6_in_nav, MARS])
}

// ---------------------------------------------------------------- khalwata / nishturabhashi
fn khalwata(ctx: &XCtx) -> Found {
    let malefics = ctx.mal(true);
    let mut favorable: Vec<usize> = MALEFIC_SIGNS.to_vec();
    favorable.push(8); // SAGITTARIUS
    favorable.push(1); // TAURUS
    let asp = planets_aspecting_raasi_bug(&ctx.view, ctx.lagna);
    let cond = favorable.contains(&ctx.lagna) && malefics.iter().any(|m| asp.contains(m));
    hit(ctx, cond, &[RAHU, SATURN])
}

fn nishturabhashi(ctx: &XCtx) -> Found {
    let cond = ctx.s(MOON).is_some()
        && ctx.s(MOON) == ctx.s(SATURN)
        && !planets_aspecting_planet(&ctx.view, MOON).contains(&JUPITER);
    hit(ctx, cond, &[MOON, SATURN])
}

// ---------------------------------------------------------------- rajabhrashta (arudha)
fn rajabhrashta(ctx: &XCtx) -> Found {
    let a1 = bhava_arudha_sign(&ctx.view, ctx.lagna)?;
    let a12 = bhava_arudha_sign(&ctx.view, from(ctx.lagna, 11))?;
    let lord_a1 = ctx.owner(a1)?;
    let lord_a12 = ctx.owner(a12)?;
    let cond = ctx.s(lord_a1).is_some() && ctx.s(lord_a1) == ctx.s(lord_a12);
    hit(ctx, cond, &[lord_a1, lord_a12])
}

// ---------------------------------------------------------------- raja_bhanga 298 / 299
fn raja_bhanga_298(ctx: &XCtx) -> Found {
    if ctx.lagna != LEO_IDX {
        return None;
    }
    let sat_sign = ctx.s(SATURN)?;
    if !in_exaltation(SATURN, sat_sign, ctx.view.longitude_of(SATURN), true, false) {
        return None;
    }
    let deb_nav = ctx.nav.sign_of(SATURN) == Some(0);
    let benefics: Vec<u8> = if ctx.catalogue {
        ctx.jd_ben.clone()
    } else {
        NATURAL_BENEFICS.to_vec()
    };
    let asp = planets_aspecting_planet(&ctx.view, SATURN);
    let ben_asp = benefics.iter().any(|b| asp.contains(b));
    hit(ctx, deb_nav || ben_asp, &[SATURN])
}

fn raja_bhanga_299(ctx: &XCtx) -> Found {
    let sun_sign = ctx.s(SUN)?;
    let cond = in_debilitation(SUN, sun_sign, ctx.view.longitude_of(SUN), true, true);
    hit(ctx, cond, &[SUN])
}

// ---------------------------------------------------------------- driver
/// Detect the extended catalogue segment (msgs order). `catalogue`
/// selects jd-wrapper benefic semantics; `tithi` (1..30) feeds the
/// tithi-dependent benefic sets in catalogue mode. Keys needing
/// Mandi/Gulika/daytime inputs are never emitted by either
/// automatic mode (garuda, mahabhagya catalogue-truth,
/// vanchana/jada/dhurmarana catalogue-truth,
/// sarpaganda/galakarna/kshayaroga/kapata_204) — they are ported
/// as explicit-input variants above; yukthi_155 is always absent
/// (jd wrapper defect — see `yukthi_155`).
pub(crate) fn detect_extra(
    positions: &[ChartPosition],
    lagna_sign: usize,
    catalogue: bool,
    tithi: usize,
    maandi_longitude: Option<f64>,
) -> Vec<DetectedYoga> {
    let ctx = XCtx::new(positions, lagna_sign, catalogue, tithi).with_maandi(maandi_longitude);
    // Incomplete charts: Python calcs dereference p_to_h[planet]
    // and raise (catalogue-skipped). Mirror as absent for the whole
    // extended segment rather than letting sign-equality checks
    // fire vacuously on missing grahas.
    if (0..=8u8).any(|p| ctx.s(p).is_none()) {
        return Vec::new();
    }
    let mut out: Vec<DetectedYoga> = Vec::new();
    macro_rules! push {
        ($name:expr, $found:expr) => {
            if let Some(ids) = $found {
                out.push(DetectedYoga {
                    name: $name.to_string(),
                    planets: names_of(&ids),
                });
            }
        };
    }
    push!("gaja_kesari_yoga", gaja_kesari(&ctx));
    push!("kaahala_yoga", kaahala(&ctx));
    push!("chaamara_yoga", chaamara(&ctx));
    push!("sankha_yoga", sankha(&ctx));
    push!("bheri_yoga", bheri(&ctx));
    push!("mridanga_yoga", mridanga(&ctx));
    push!("sreenaatha_yoga", sreenaatha(&ctx));
    push!("matsya_yoga", matsya(&ctx));
    push!("koorma_yoga", koorma(&ctx));
    push!("khadga_yoga", khadga(&ctx));
    push!("kusuma_yoga", kusuma(&ctx));
    push!("kalaanidhi_yoga", kalanidhi(&ctx));
    push!("kalpadruma_yoga", kalpadruma(&ctx));
    push!("lagnaadhi_yoga", lagnaadhi(&ctx));
    push!("hari_yoga", hari(&ctx));
    push!("hara_yoga", hara(&ctx));
    push!("brahma_yoga", brahma(&ctx));
    push!("vishnu_yoga", vishnu(&ctx));
    push!("siva_yoga", siva(&ctx));
    push!("trilochana_yoga", trilochana(&ctx));
    push!("gouri_yoga", gouri(&ctx));
    push!("chandikaa_yoga", chandikaa(&ctx));
    push!("lakshmi_yoga", lakshmi(&ctx));
    push!("saarada_yoga", saarada(&ctx));
    push!("bhaarathi_yoga", bhaarathi(&ctx));
    push!("saraswathi_yoga", saraswathi(&ctx));
    push!("amsaavatara_yoga", amsaavatara(&ctx));
    push!("devendra_yoga", devendra(&ctx));
    push!("indra_yoga", indra(&ctx));
    push!("ravi_yoga", ravi(&ctx));
    push!("bhaaskara_yoga", bhaaskara(&ctx));
    push!("kulavardhana_yoga", kulavardhana(&ctx));
    push!("vasumathi_yoga", vasumathi(&ctx));
    push!("gandharva_yoga", gandharva(&ctx));
    push!("go_yoga", go(&ctx));
    push!("vidyut_yoga", vidyut(&ctx));
    push!("chapa_yoga", chapa(&ctx));
    push!("pushkala_yoga", pushkala(&ctx));
    push!("makuta_yoga", makuta(&ctx));
    push!("jaya_yoga", jaya(&ctx));
    push!("harsha_yoga", vipareeta(&ctx, 6));
    push!("sarala_yoga", vipareeta(&ctx, 8));
    push!("vimala_yoga", vipareeta(&ctx, 12));
    push!("chatussagara_yoga", chatussagara(&ctx));
    push!("rajalakshana_yoga", rajalakshana(&ctx));
    push!("vanchana_chora_bheethi_yoga", vanchana(&ctx));
    push!("harihara_brahma_yoga", harihara_brahma(&ctx));
    push!("kahala_yoga", kahala(&ctx));
    push!("mahabhagya_yoga", mahabhagya(&ctx));
    push!("sreenatha_yoga", sreenatha(&ctx));
    push!("lagna_malika_yoga", malika(&ctx, 0));
    push!("dhana_malika_yoga", malika(&ctx, 1));
    push!("vikrama_malika_yoga", malika(&ctx, 2));
    push!("sukha_malika_yoga", malika(&ctx, 3));
    push!("putra_malika_yoga", malika(&ctx, 4));
    push!("satru_malika_yoga", malika(&ctx, 5));
    push!("kalatra_malika_yoga", malika(&ctx, 6));
    push!("randhra_malika_yoga", malika(&ctx, 7));
    push!("bhagya_malika_yoga", malika(&ctx, 8));
    push!("karma_malika_yoga", malika(&ctx, 9));
    push!("laabha_malika_yoga", malika(&ctx, 10));
    push!("vyaya_malika_yoga", malika(&ctx, 11));
    push!("parijatha_yoga", parijatha(&ctx));
    push!("kalanidhi_yoga", kalanidhi(&ctx));
    // garuda_yoga: explicit-input API only (garuda_yoga_with_inputs).
    push!("vallaki_yoga", sankhya(&ctx, 7));
    push!("dama_yoga", sankhya(&ctx, 6));
    push!("kedara_yoga", sankhya(&ctx, 4));
    push!("sula_yoga", sankhya(&ctx, 3));
    push!("yuga_yoga", sankhya(&ctx, 2));
    push!("gola_yoga", sankhya(&ctx, 1));
    push!("dhur_yoga", dhur(&ctx));
    push!("dharidhra_yoga", dharidhra(&ctx));
    push!("dharidhra_yoga_144", dharidhra_144(&ctx));
    push!("dharidhra_yoga_145", dharidhra_145(&ctx));
    push!(
        "dharidhra_yoga_146",
        hit(
            &ctx,
            ctx.s(KETU) == Some(ctx.lagna) && ctx.s(MOON) == Some(ctx.lagna),
            &[KETU, MOON]
        )
    );
    push!("dharidhra_yoga_147", dharidhra_147(&ctx));
    push!("dharidhra_yoga_148", dharidhra_148(&ctx));
    push!("dharidhra_yoga_149", dharidhra_149(&ctx));
    push!("dharidhra_yoga_150", dharidhra_150(&ctx));
    push!("dharidhra_yoga_151", dharidhra_151(&ctx));
    push!("dharidhra_yoga_152", dharidhra_152(&ctx));
    push!("dharidhra_yoga_153", dharidhra_153(&ctx));
    push!("sareera_soukhya_yoga", sareera_soukhya(&ctx));
    push!("dehapushti_yoga", dehapushti(&ctx));
    push!("rogagrastha_yoga", rogagrastha(&ctx));
    push!("krisanga_yoga_112", krisanga_112(&ctx));
    push!("krisanga_yoga_113", krisanga_113(&ctx));
    push!("dehasthoulya_yoga_114", dehasthoulya_114(&ctx));
    push!("dehasthoulya_yoga_115", dehasthoulya_115(&ctx));
    push!("dehasthoulya_yoga_116", dehasthoulya_116(&ctx));
    push!("sada_sanchara_yoga", sada_sanchara(&ctx));
    push!(
        "dhana_yoga_128",
        dhana_influenced(&ctx, &[1, 6], VENUS, &[SATURN, MERCURY])
    );
    push!(
        "dhana_yoga_127",
        dhana_influenced(&ctx, &[8, 11], JUPITER, &[MERCURY, MARS])
    );
    push!(
        "dhana_yoga_126",
        dhana_influenced(&ctx, &[2, 5], MERCURY, &[SATURN, VENUS])
    );
    push!(
        "dhana_yoga_125",
        dhana_influenced(&ctx, &[0, 7], MARS, &[MOON, VENUS, SATURN])
    );
    push!(
        "dhana_yoga_124",
        dhana_influenced(&ctx, &[3], MOON, &[JUPITER, MARS])
    );
    push!(
        "dhana_yoga_123",
        dhana_influenced(&ctx, &[4], SUN, &[MARS, JUPITER])
    );
    push!(
        "dhana_yoga_122",
        dhana_5_11(&ctx, &[8, 11], JUPITER, MARS, MOON)
    );
    push!("dhana_yoga_121", dhana_5_11(&ctx, &[4], SUN, JUPITER, MOON));
    push!(
        "dhana_yoga_120",
        dhana_5_11(&ctx, &[9, 10], SATURN, MERCURY, MARS)
    );
    push!(
        "dhana_yoga_119",
        dhana_5_11(&ctx, &[2, 5], MERCURY, MOON, MARS)
    );
    push!("dhana_yoga_118", {
        let h5 = from(ctx.lagna, 4);
        let h11 = from(ctx.lagna, 10);
        let cond =
            [1usize, 6].contains(&h5) && ctx.s(VENUS) == Some(h5) && ctx.s(SATURN) == Some(h11);
        hit(&ctx, cond, &[VENUS, SATURN])
    });
    push!("bahudravyarjana_yoga", bahudravyarjana(&ctx));
    push!("swaveeryaddhana_yoga", swaveeryaddhana(&ctx));
    push!("madhya_vayasi_dhana_yoga", madhya_vayasi_dhana(&ctx));
    push!("anthya_vayasi_dhana_yoga", anthya_vayasi_dhana(&ctx));
    push!("balya_dhana_yoga", balya_dhana(&ctx));
    push!("bhratrumooladdhanaprapti_yoga", bhratrumoola(&ctx));
    push!("matrumooladdhana_yoga", matrumoola(&ctx));
    push!("putramooladdhana_yoga", putramoola(&ctx));
    push!("shatrumooladdhana_yoga", shatrumoola(&ctx));
    push!("kalatramooladdhana_yoga", kalatramoola(&ctx));
    push!("amaranantha_dhana_yoga", amaranantha(&ctx));
    push!("ayatnadhanalabha_yoga", ayatnadhanalabha(&ctx));
    push!("yukthi_samanwithavagmi_yoga_154", yukthi_154(&ctx));
    push!("yukthi_samanwithavagmi_yoga_155", yukthi_155(&ctx));
    push!("parihasaka_yoga", parihasaka(&ctx));
    push!("asatyavadi_yoga", asatyavadi(&ctx));
    push!("jada_yoga", jada(&ctx));
    push!("marud_yoga", marud(&ctx));
    push!("budha_yoga", budha(&ctx));
    push!("mooka_yoga", mooka(&ctx));
    push!("netranasa_yoga", netranasa(&ctx));
    push!("andha_yoga", andha(&ctx));
    push!("sumukha_yoga", sumukha(&ctx));
    push!("durmukha_yoga", durmukha(&ctx));
    push!("bhojana_soukhya_yoga", bhojana_soukhya(&ctx));
    push!("annadana_yoga", annadana(&ctx));
    push!("parannabhojana_yoga", parannabhojana(&ctx));
    push!("sraddhannabhuktha_yoga", sraddhannabhuktha(&ctx));
    // sarpaganda_yoga: explicit-input only (sarpaganda_yoga_with_maandi).
    push!("vakchalana_yoga", vakchalana(&ctx));
    push!("vishaprayoga_yoga", vishaprayoga(&ctx));
    push!("bhratruvriddhi_yoga", bhratruvriddhi(&ctx));
    push!("sodaranasa_yoga", sodaranasa(&ctx));
    push!("ekabhagini_yoga", ekabhagini(&ctx));
    push!("dwadasa_sahodara_yoga", dwadasa_sahodara(&ctx));
    push!("sapthasankhya_sahodara_yoga", sapthasankhya(&ctx));
    push!("parakrama_yoga", parakrama(&ctx));
    push!("yuddha_praveena_yoga", yuddha_praveena(&ctx));
    push!("yuddhatpoorvadridhachitta_yoga", yuddhatpoorva(&ctx));
    push!("yuddhatpaschaddrudha_yoga", yuddhatpascha(&ctx));
    push!("satkathadisravana_yoga", satkathadisravana(&ctx));
    push!("utthama_graha_yoga", utthama_graha(&ctx));
    push!("vichitra_saudha_prakara_yoga", vichitra(&ctx));
    push!("ayatna_griha_prapta_yoga_189", ayatna_189(&ctx));
    push!("ayatna_griha_prapta_yoga_190", ayatna_190(&ctx));
    push!("grihanasa_yoga_191", grihanasa_191(&ctx));
    push!("grihanasa_yoga_192", grihanasa_192(&ctx));
    push!("bandhu_pujya_yoga_193", bandhu_pujya_193(&ctx));
    push!("bandhu_pujya_yoga_194", bandhu_pujya_194(&ctx));
    push!("bandhubhisthyaktha_yoga", bandhubhisthyaktha(&ctx));
    push!("matrudeerghayur_yoga_196", matrudeerghayur_196(&ctx));
    push!("matrudeerghayur_yoga_197", matrudeerghayur_197(&ctx));
    push!("matrunasa_yoga_198", matrunasa_198(&ctx));
    push!("matrunasa_yoga_199", matrunasa_199(&ctx));
    push!("kapata_yoga_202", kapata_202(&ctx));
    push!("kapata_yoga_203", kapata_203(&ctx));
    // kapata_yoga_204: explicit-input only (kapata_yoga_204_with_maandi).
    push!("nishkapata_yoga_205", nishkapata_205(&ctx));
    push!("nishkapata_yoga_206", nishkapata_206(&ctx));
    push!("matru_satrutwa_yoga", matru_satrutwa(&ctx));
    push!("matru_sneha_yoga", matru_sneha(&ctx));
    push!("vahana_yoga_209", vahana_209(&ctx));
    push!("vahana_yoga_210", vahana_210(&ctx));
    push!("anapathya_yoga", anapathya(&ctx));
    push!("sarpasaapa_yoga_212", sarpasaapa_212(&ctx));
    push!("sarpasaapa_yoga_213", sarpasaapa_213(&ctx));
    push!("sarpasaapa_yoga_214", sarpasaapa_214(&ctx));
    push!("sarpasaapa_yoga_215", sarpasaapa_215(&ctx));
    push!("pithru_saapa_sutakshaya_yoga", pithru_saapa(&ctx));
    push!("maathru_saapa_sutakshaya_yoga", maathru_saapa(&ctx));
    push!("bhraathru_saapa_sutakshaya_yoga", bhraathru_saapa(&ctx));
    push!("pretha_saapa_yoga", pretha_saapa(&ctx));
    push!("bahu_puthra_yoga_220", bahu_puthra_220(&ctx));
    push!("bahu_puthra_yoga_221", bahu_puthra_221(&ctx));
    push!("dattha_puthra_yoga_222", dattha_puthra_222(&ctx));
    push!("dattha_puthra_yoga_223", dattha_puthra_223(&ctx));
    push!("aputhra_yoga", aputhra(&ctx));
    push!("eka_puthra_yoga", eka_puthra(&ctx));
    push!("suputhra_yoga", suputhra(&ctx));
    push!("kaalanirdesat_puthra_yoga_227", kaalanirdesat_227(&ctx));
    push!("kaalanirdesat_puthra_yoga_228", kaalanirdesat_228(&ctx));
    push!(
        "kaalanirdesat_puthranaasa_yoga_229",
        kaalanirdesat_229(&ctx)
    );
    push!(
        "kaalanirdesat_puthranaasa_yoga_230",
        kaalanirdesat_230(&ctx)
    );
    push!("buddhimaturya_yoga", buddhimaturya(&ctx));
    push!("theevrabuddhi_yoga", theevrabuddhi(&ctx));
    push!("buddhi_jada_yoga", buddhi_jada(&ctx));
    push!("thrikaala_gnana_yoga", thrikaala_gnana(&ctx));
    push!("jara_yoga", jara(&ctx));
    push!("jarajaputra_yoga", jarajaputra(&ctx));
    push!("bahu_sthree_yoga", bahu_sthree(&ctx));
    push!("satkalatra_yoga", satkalatra(&ctx));
    push!("bhaga_chumbana_yoga", bhaga_chumbana(&ctx));
    push!("bhaagya_yoga", bhaagya(&ctx));
    push!("jananatpurvam_pitru_marana_yoga", jananatpurvam(&ctx));
    push!("dhatrutwa_yoga", dhatrutwa(&ctx));
    push!("apakeerthi_yoga", apakeerthi(&ctx));
    // galakarna_yoga / kshayaroga_yoga: explicit-input only
    // (galakarna_yoga_with_maandi / kshayaroga_yoga_with_maandi).
    push!("vrana_yoga", vrana(&ctx));
    push!("sisnavyadhi_yoga", sisnavyadhi(&ctx));
    push!("kushtaroga_yoga_268", kushtaroga_268(&ctx));
    push!("kushtaroga_yoga_269", kushtaroga_269(&ctx));
    push!("bhandhana_yoga", bhandhana(&ctx));
    push!("karascheda_yoga", karascheda(&ctx));
    push!("sirachcheda_yoga", sirachcheda(&ctx));
    push!("dhurmarana_yoga", dhurmarana(&ctx));
    push!("yuddha_marana_yoga", yuddha_marana(&ctx));
    push!("pittharoga_yoga", pittharoga(&ctx));
    push!("putrakalatraheena_yoga", putrakalatraheena(&ctx));
    push!("bharyasahavyabhichara_yoga", bharyasahavyabhichara(&ctx));
    push!("vamsacheda_yoga", vamsacheda(&ctx));
    push!("guhyaroga_yoga", guhyaroga(&ctx));
    push!("angaheena_yoga", angaheena(&ctx));
    push!("swetakushta_yoga", swetakushta(&ctx));
    push!("pisacha_grastha_yoga", pisacha_grastha(&ctx));
    push!("andha_yoga_288", andha_288(&ctx));
    push!("andha_yoga_289", andha_289(&ctx));
    push!("vaatharoga_yoga", vaatharoga(&ctx));
    push!("mathibhramana_yoga_291", mathibhramana_291(&ctx));
    push!("mathibhramana_yoga_292", mathibhramana_292(&ctx));
    push!("mathibhramana_yoga_293", mathibhramana_293(&ctx));
    push!("mathibhramana_yoga_294", mathibhramana_294(&ctx));
    // No bare `mathibhramana_yoga` catalogue key exists in
    // yoga_msgs_en.json (only _291.._294 + _variation).
    push!(
        "mathibhramana_yoga_variation",
        mathibhramana_variation(&ctx)
    );
    push!("khalwata_yoga", khalwata(&ctx));
    push!("nishturabhashi_yoga", nishturabhashi(&ctx));
    push!("rajabhrashta_yoga", rajabhrashta(&ctx));
    push!("raja_bhanga_yoga_298", raja_bhanga_298(&ctx));
    push!("raja_bhanga_yoga_299", raja_bhanga_299(&ctx));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(planet: u8, sign_idx: usize, degree: f64) -> ChartPosition {
        ChartPosition {
            planet,
            sign_idx,
            degree,
        }
    }

    fn chart(signs: [usize; 9], degs: [f64; 9]) -> Vec<ChartPosition> {
        let mut v: Vec<ChartPosition> = (0..9).map(|i| pos(i as u8, signs[i], degs[i])).collect();
        v.push(pos(9, 0, 10.0));
        v
    }

    #[test]
    fn guhyaroga_uses_cached_d9_benefics_and_malefics() {
        // Chart A: Mercury D1-malefic (Pisces with Saturn), D9-benefic
        // (D9 Cancer with benefic Moon under tithi 5).
        let a = chart(
            [10, 0, 5, 11, 1, 2, 11, 6, 7],
            [19.0, 11.0, 12.0, 1.0, 12.0, 12.0, 5.0, 12.0, 12.0],
        );
        let ctx_a = XCtx::new(&a, 0, true, 5);
        assert!(ctx_a.mal(true).contains(&MERCURY));
        assert!(!ctx_a.mal_d9().contains(&MERCURY));
        assert!(ctx_a.ben_d9().contains(&MERCURY));
        assert!(ctx_a.nav.sign_of(MOON) == Some(3));
        assert!(ctx_a.nav.sign_of(MERCURY) == Some(3));
        assert!(guhyaroga(&ctx_a).is_none());

        // Chart B: Mercury D1-benefic (Pisces with Jupiter), D9-malefic
        // (D9 Cancer with waning malefic Moon under tithi 20).
        let b = chart(
            [4, 0, 5, 11, 11, 2, 10, 6, 7],
            [19.0, 11.0, 12.0, 1.0, 12.0, 12.0, 5.0, 12.0, 12.0],
        );
        let ctx_b = XCtx::new(&b, 0, true, 20);
        assert!(!ctx_b.mal(true).contains(&MERCURY));
        assert!(ctx_b.mal_d9().contains(&MERCURY));
        assert!(!ctx_b.ben_d9().contains(&MERCURY));
        assert!(guhyaroga(&ctx_b).is_some());
    }

    #[test]
    fn maandi_sign_degree_matches_dasavarga_from_long_d1() {
        let (sign, deg) = maandi_sign_degree(120.5).unwrap();
        assert_eq!(sign, 4);
        assert!((deg - 0.5).abs() < 1e-12);
        // End-of-sign one-arcsecond carry (Python):
        assert_eq!(maandi_sign_degree(119.9999), Some((4, 0.0)));
        assert_eq!(maandi_sign_degree(359.9999), Some((0, 0.0)));
        assert_eq!(maandi_sign_degree(f64::NAN), None);
    }

    #[test]
    fn yuddha_marana_maandi_branch_via_xctx() {
        let p = chart(
            [0, 1, 4, 4, 3, 6, 9, 10, 11],
            [10.0, 10.0, 10.0, 20.0, 10.0, 10.0, 0.0, 10.0, 10.0],
        );
        assert!(yuddha_marana(&XCtx::new(&p, 0, true, 5)).is_none());
        assert!(yuddha_marana(&XCtx::new(&p, 0, true, 5).with_maandi(Some(120.5))).is_some());
        assert!(yuddha_marana(&XCtx::new(&p, 0, true, 5).with_maandi(Some(121.0))).is_none());
        assert!(yuddha_marana(&XCtx::new(&p, 0, true, 5).with_maandi(Some(150.5))).is_none());
    }
}
