// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bespoke chart-dependent graha dashas (Module 4b): moola, kaala,
//! karaka, buddhi_gathi, naisargika, aayu and rashmi. Each ports its
//! Python module's `get_dhasa_antardhasa` / `get_dhasa_bhukthi`
//! algorithm (see per-function docs). These modules seed/order from
//! the birth chart (planet signs, lagna sign, combustions, ...)
//! rather than from a nakshatra table, and — unlike the solcross
//! clones — advance period starts by fixed
//! `duration_years * year_duration` steps where `year_duration` is
//! `drik.dhasa_year_duration(...)` under the default
//! `DHASA_YEAR_DURATION.JHORA_DEFAULT = TRUE_SIDEREAL_YEAR`
//! (true sidereal year in days at birth), exactly as the Python
//! modules do.

use super::chart::{
    apoklima_signs, kendra_signs, panaphara_signs, Chart, DEBILITATED, ENEMY, EXALTED,
    HOUSE_OWNERS, HOUSE_STRENGTHS,
};
use super::{push_row_str, py_round, Ctx};
use crate::DashaRow;
use jyotish_ephem::Ephemeris;

type Rows = Vec<DashaRow>;

// ---------------------------------------------------------------------------
// Moola (Lagna Kendradi Graha Dasa) — graha/moola.py
// ---------------------------------------------------------------------------

/// Mūlatrikoṇa signs with the module's node overrides
/// (Rahu→Aquarius 10, Ketu→Scorpio 7):
/// `const.moola_trikona_of_planets = [4,1,0,5,8,6,10,5,11]`.
const MOOLA_MT: [usize; 9] = [4, 1, 0, 5, 8, 6, 10, 10, 7];
/// `moolatrikona_correction=12` (the Python default).
const MOOLA_MT_CORRECTION: f64 = 12.0;

/// Moola dasha rows. Port of `moola.get_dhasa_antardhasa` with the
/// Python defaults (`use_lagna/sun/moon_for_seed=True`,
/// `moolatrikona_correction=12`): MD order is kendra→panaphara→
/// apoklima planets from the lagna (each group ranked by repeated
/// stronger-planet selection), rotated to start at the strongest
/// planet among the kendra planets of lagna/Moon/Sun; two cycles of
/// years (cycle-1 = Vimshottari − cw-distance-to-MT ± exalt/debil,
/// clamped ≥ 1; cycle-2 = Vimshottari − cycle-1); children are the
/// global rotation of the MD order from the parent, split
/// proportionally to cycle-1 years. Starts advance by
/// `years * year_duration` from birth; durations rounded to
/// `depth + 1` decimals.
pub(crate) fn moola_rows<E: Ephemeris>(ctx: &Ctx<E>) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    let chart = ctx.chart_with_lagna(ctx.lagna_lon_required("moola")?)?;
    moola_rows_for_chart(ctx, &chart)
}

pub(crate) fn moola_rows_for_chart<E: Ephemeris>(
    ctx: &Ctx<E>,
    chart: &Chart,
) -> Result<(Option<String>, Rows), String> {
    let year_days = ctx.year_days()?;
    let asc = chart.lagna_sign();
    let gset: [u8; 9] = [0, 1, 2, 3, 4, 5, 6, 7, 8];

    let rank_in_houses = |houses: &[usize]| -> Vec<u8> {
        let mut cands: Vec<u8> = gset
            .iter()
            .copied()
            .filter(|&g| houses.contains(&chart.sign_of(g)))
            .collect();
        let mut ranked = Vec::new();
        while !cands.is_empty() {
            let sp = chart.stronger_from_list(&cands);
            ranked.push(sp);
            cands.retain(|&c| c != sp);
        }
        ranked
    };

    let (k_signs, p_signs, a_signs) =
        (kendra_signs(asc), panaphara_signs(asc), apoklima_signs(asc));
    let mut order: Vec<u8> = Vec::new();
    order.extend(rank_in_houses(&k_signs));
    order.extend(rank_in_houses(&p_signs));
    order.extend(rank_in_houses(&a_signs));
    if order.is_empty() {
        order.extend(rank_in_houses(&p_signs));
        order.extend(rank_in_houses(&a_signs));
        if order.is_empty() {
            return Ok((None, Vec::new()));
        }
    }

    // Seed: strongest planet among kendra planets of lagna/Moon/Sun.
    let mut seed_planets: Vec<u8> = Vec::new();
    for r in [asc, chart.sign_of(1), chart.sign_of(0)] {
        let kc = kendra_signs(r);
        for &g in &gset {
            if kc.contains(&chart.sign_of(g)) && !seed_planets.contains(&g) {
                seed_planets.push(g);
            }
        }
    }
    if !seed_planets.is_empty() {
        let seed = chart.stronger_from_list(&seed_planets);
        if let Some(j) = order.iter().position(|&g| g == seed) {
            order.rotate_left(j);
        }
    }

    let vim_years = crate::vimshottari_years_by_planet_id();
    let cycle1_years = |g: u8| -> f64 {
        let vim = vim_years[g as usize];
        let cur = chart.sign_of(g);
        let mt = MOOLA_MT[g as usize];
        let mut yrs = if cur == mt {
            vim - MOOLA_MT_CORRECTION
        } else {
            vim - ((mt + 12 - cur) % 12) as f64
        };
        let strength = HOUSE_STRENGTHS[g as usize][cur];
        if strength == EXALTED {
            yrs += 1.0;
        } else if strength == DEBILITATED {
            yrs -= 1.0;
        }
        if yrs <= 0.0 {
            yrs = 1.0;
        }
        yrs
    };
    let md1_map: Vec<f64> = order.iter().map(|&g| cycle1_years(g)).collect();
    let md_planets: Vec<u8> = order.iter().chain(order.iter()).copied().collect();
    let md_years: Vec<f64> = md1_map
        .iter()
        .copied()
        .chain(
            order
                .iter()
                .map(|&g| vim_years[g as usize] - cycle1_years(g)),
        )
        .collect();

    // Child order and weight ratios depend only on the fixed `order` /
    // `md1_map`, so precompute them once per parent instead of rebuilding
    // two Vecs and re-summing at every recursion node.
    let mut child_order = [[0u8; 9]; 9];
    let mut child_ratio = [[0.0f64; 9]; 9];
    let mut child_count = [0usize; 9];
    for parent in 0..=8u8 {
        let Some(j) = order.iter().position(|&g| g == parent) else {
            continue;
        };
        let mut cq = [0u8; 9];
        let mut len = 0usize;
        for &g in order[j..].iter().chain(order[..j].iter()) {
            if len < cq.len() {
                cq[len] = g;
                len += 1;
            }
        }
        let mut raw = [0.0f64; 9];
        let mut sum = 0.0f64;
        for k in 0..len {
            let idx = order.iter().position(|&x| x == cq[k]).unwrap();
            raw[k] = md1_map[idx];
            sum += raw[k];
        }
        if sum <= 0.0 {
            for k in 0..len {
                child_ratio[parent as usize][k] = 1.0 / len as f64;
            }
        } else {
            for k in 0..len {
                child_ratio[parent as usize][k] = raw[k] / sum;
            }
        }
        child_order[parent as usize] = cq;
        child_count[parent as usize] = len;
    }
    let planet_name = |g: u8| super::PLANET_NAMES[g as usize].to_string();

    let mut rows: Rows = Vec::new();
    let depth = ctx.depth;
    let mut jd_cursor = ctx.jd_ut;

    #[allow(clippy::too_many_arguments)]
    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        child_order: &[[u8; 9]; 9],
        child_ratio: &[[f64; 9]; 9],
        child_count: &[usize; 9],
        level: u32,
        parent: u8,
        parent_start: f64,
        parent_years: f64,
        prefix: &mut Vec<u8>,
        year_days: f64,
        out: &mut Rows,
    ) -> f64 {
        let pidx = parent as usize;
        let len = child_count[pidx];
        if len == 0 {
            return parent_start + parent_years * year_days;
        }
        let mut here = parent_start;
        for k in 0..len {
            let g = child_order[pidx][k];
            let child_years = parent_years * child_ratio[pidx][k];
            prefix.push(g);
            if level < ctx.depth {
                here = recurse(
                    ctx,
                    child_order,
                    child_ratio,
                    child_count,
                    level + 1,
                    g,
                    here,
                    child_years,
                    prefix,
                    year_days,
                    out,
                );
            } else {
                let lords: Vec<String> = prefix
                    .iter()
                    .map(|&x| super::PLANET_NAMES[x as usize].to_string())
                    .collect();
                let durn = py_round(child_years, (ctx.depth + 1) as i32);
                push_row_str(out, &lords, here, durn, ctx.tz);
                here += child_years * year_days;
            }
            prefix.pop();
        }
        here
    }

    if depth == 1 {
        for (y_md, &g) in md_years.iter().zip(md_planets.iter()) {
            push_row_str(
                &mut rows,
                &[planet_name(g)],
                jd_cursor,
                py_round(*y_md, 2),
                ctx.tz,
            );
            jd_cursor += y_md * year_days;
        }
        return Ok((None, rows));
    }
    if depth == 2 {
        for (y_md, &md_g) in md_years.iter().zip(md_planets.iter()) {
            let pidx = md_g as usize;
            let len = child_count[pidx];
            let mut jd_b = jd_cursor;
            for k in 0..len {
                let g = child_order[pidx][k];
                let y_ad = y_md * child_ratio[pidx][k];
                push_row_str(
                    &mut rows,
                    &[planet_name(md_g), planet_name(g)],
                    jd_b,
                    py_round(y_ad, 3),
                    ctx.tz,
                );
                jd_b += y_ad * year_days;
            }
            jd_cursor = jd_b;
        }
        return Ok((None, rows));
    }
    for (y_md, &md_g) in md_years.iter().zip(md_planets.iter()) {
        let mut prefix = vec![md_g];
        // Python L3..L6 driver: _recurse(ANTARA=2, md_g, jd_cursor, y_md, (md_g,), rows).
        jd_cursor = recurse(
            ctx,
            &child_order,
            &child_ratio,
            &child_count,
            2,
            md_g,
            jd_cursor,
            *y_md,
            &mut prefix,
            year_days,
            &mut rows,
        );
    }
    Ok((None, rows))
}

// ---------------------------------------------------------------------------
// Kaala — graha/kaala.py
// ---------------------------------------------------------------------------

/// `const.KAALA_TYPE`: DAWN=0, DAY=1, DUSK=2, NIGHT=3.
pub(crate) const KAALA_DAWN: i64 = 0;
pub(crate) const KAALA_DAY: i64 = 1;
pub(crate) const KAALA_DUSK: i64 = 2;
pub(crate) const KAALA_NIGHT: i64 = 3;

/// Kaala type + birth-fraction within the day-part, mirroring
/// `_dhasa_progression_and_periods` (`kaala.py:29-91`) over the
/// four local clock inputs Python reads from `drik.sunrise` /
/// `drik.sunset` (`kaala.py:30-33`): previous-day sunset, today's
/// sunrise, today's sunset, and tomorrow's sunrise + 24. With a
/// place these come from [`super::sun_event_jd_ut`]; without one
/// the equinox approximation (06:00/18:00, prev sunset −6,
/// tomorrow sunrise 30) is used (documented deviation, see graha
/// module docs).
fn kaala_type_and_frac(
    prev_sunset: f64,
    sunrise: f64,
    sunset: f64,
    tomorrow_sunrise: f64,
    birth_local_hour: f64,
) -> (i64, f64) {
    let nf1 = (sunrise - prev_sunset).abs() / 6.0;
    let nf2 = (tomorrow_sunrise - sunset).abs() / 6.0;
    let dawn_start = sunrise - nf1;
    let dawn_end = sunrise + nf1;
    let day_start = dawn_end;
    let day_end = sunset - nf1;
    let dusk_start = day_end;
    let dusk_end = sunset + nf2;
    let yday_night_start = -(prev_sunset + nf1);
    let yday_night_end = sunrise - nf1;
    let tonight_start = sunset + nf2;
    let tonight_end = tomorrow_sunrise - nf2;
    let bt = birth_local_hour;
    if bt > dawn_start && bt < dawn_end {
        (KAALA_DAWN, (bt - dawn_start) / (dawn_end - dawn_start))
    } else if bt > dusk_start && bt < dusk_end {
        (KAALA_DUSK, (bt - dusk_start) / (dusk_end - dusk_start))
    } else if bt > day_start && bt < day_end {
        (KAALA_DAY, (bt - day_start) / (day_end - day_start))
    } else if bt > yday_night_start && bt < yday_night_end {
        (
            KAALA_NIGHT,
            (bt - yday_night_start) / (yday_night_end - yday_night_start),
        )
    } else if bt > tonight_start && bt < tonight_end {
        (
            KAALA_NIGHT,
            (bt - tonight_start) / (tonight_end - tonight_start),
        )
    } else {
        (KAALA_DAY, 0.0)
    }
}

/// Kaala type/frac for this call: place-aware solver clocks when
/// the context carries a place, equinox fallback otherwise.
fn kaala_type_frac_for_ctx<E: Ephemeris>(
    ctx: &Ctx<E>,
    birth_local_hour: f64,
) -> Result<(i64, f64), String> {
    match ctx.place() {
        Some(_) => {
            let prev_sunset = ctx.sun_clock_hour_at(ctx.jd_ut - 1.0, false)?;
            let sunrise = ctx.sun_clock_hour_at(ctx.jd_ut, true)?;
            let sunset = ctx.sun_clock_hour_at(ctx.jd_ut, false)?;
            let tomorrow_sunrise = 24.0 + ctx.sun_clock_hour_at(ctx.jd_ut + 1.0, true)?;
            Ok(kaala_type_and_frac(
                prev_sunset,
                sunrise,
                sunset,
                tomorrow_sunrise,
                birth_local_hour,
            ))
        }
        None => Ok(kaala_type_and_frac(-6.0, 6.0, 18.0, 30.0, birth_local_hour)),
    }
}

/// Kaala dasha rows. Port of `kaala.get_dhasa_antardhasa` (returns
/// `(kaala_type, rows)` in Python — the type is the dispatcher
/// balance repr): first cycle durations `(p+1)·120·frac/45` and
/// second cycle `(p+1)·120·(1−frac)/45`, lords Sun..Ketu in order,
/// start at birth; children use the two-phase rule (phase A
/// `frac·parent`, phase B `(1−frac)·parent`, each split by weights
/// 1..9 over lords 0..8) at every level. Starts advance by
/// `years * year_duration`; durations rounded to `depth + 1`.
/// `frac`/type come from [`kaala_type_frac_for_ctx`]: the
/// place-aware solver clocks when the context carries a place,
/// the documented equinox approximation otherwise.
pub(crate) fn kaala_rows<E: Ephemeris>(ctx: &Ctx<E>) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    let year_days = ctx.year_days()?;
    let birth_tuple = ctx.birth_tuple_local();
    let (kaala_type, kaala_frac) = kaala_type_frac_for_ctx(ctx, birth_tuple.3)?;
    let depth = ctx.depth;
    let life_span = 120.0_f64;

    let first: Vec<f64> = (0..9)
        .map(|p| (p as f64 + 1.0) * life_span * kaala_frac / 45.0)
        .collect();
    let second: Vec<f64> = (0..9)
        .map(|p| (p as f64 + 1.0) * life_span * (1.0 - kaala_frac) / 45.0)
        .collect();

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        level: u32,
        parent_start: f64,
        parent_years: f64,
        prefix: &mut Vec<u8>,
        kaala_frac: f64,
        year_days: f64,
        out: &mut Rows,
    ) {
        // Two-phase children: phase A then phase B, lords 0..8 each.
        let mut cursor = parent_start;
        for phase_frac in [kaala_frac, 1.0 - kaala_frac] {
            let phase = phase_frac * parent_years;
            for blord in 0..9u8 {
                let child_start = cursor;
                let child_dur = phase * ((blord as f64 + 1.0) / 45.0);
                cursor += child_dur * year_days;
                prefix.push(blord);
                if level < ctx.depth {
                    recurse(
                        ctx,
                        level + 1,
                        child_start,
                        child_dur,
                        prefix,
                        kaala_frac,
                        year_days,
                        out,
                    );
                } else {
                    let lords: Vec<String> = prefix
                        .iter()
                        .map(|&x| super::PLANET_NAMES[x as usize].to_string())
                        .collect();
                    push_row_str(
                        out,
                        &lords,
                        child_start,
                        py_round(child_dur, (ctx.depth + 1) as i32),
                        ctx.tz,
                    );
                }
                prefix.pop();
            }
        }
    }

    let mut rows: Rows = Vec::new();
    let mut start_jd = ctx.jd_ut;
    for cycle in [&first, &second] {
        for (lord, &maha_dur) in cycle.iter().enumerate() {
            if depth == 1 {
                push_row_str(
                    &mut rows,
                    &[super::PLANET_NAMES[lord].to_string()],
                    start_jd,
                    py_round(maha_dur, 2),
                    ctx.tz,
                );
            } else {
                let mut prefix = vec![lord as u8];
                recurse(
                    ctx,
                    2,
                    start_jd,
                    maha_dur,
                    &mut prefix,
                    kaala_frac,
                    year_days,
                    &mut rows,
                );
            }
            start_jd += maha_dur * year_days;
        }
    }
    Ok((Some(kaala_type.to_string()), rows))
}

// ---------------------------------------------------------------------------
// Karaka — graha/karaka.py (+ charts.chara_karakas, method 1 default)
// ---------------------------------------------------------------------------

/// `const.chara_karaka_names` (eight-karaka Parashari order).
pub(crate) const CHARA_KARAKA_NAMES: [&str; 8] = [
    "atma_karaka",
    "amatya_karaka",
    "bhratri_karaka",
    "maitri_karaka",
    "pitri_karaka",
    "putra_karaka",
    "jnaati_karaka",
    "data_karaka",
];

/// Chara-karaka planet ids in karaka order (method
/// `EIGHT_KARAKA_PARASHARI`, the `chara_karaka_default_method`):
/// Sun..Saturn ranked by degree-in-sign descending, Rahu entering
/// with `30 − degree-in-sign`; Python's `sorted(..., reverse=True)`
/// is stable, ties keep Sun..Saturn,Rahu insertion order. All eight
/// slots are filled (Rahu is always present), matching the module's
/// `karakas` list when Rahu is in the chart.
fn chara_karakas(chart: &Chart) -> [u8; 8] {
    let mut scored: Vec<(u8, f64)> = (0..=6u8).map(|p| (p, chart.deg_in_sign(p))).collect();
    scored.push((7, 30.0 - chart.deg_in_sign(7)));
    // Stable descending sort by score (Rust sort_by is stable).
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = [0u8; 8];
    for (i, &(p, _)) in scored.iter().take(8).enumerate() {
        out[i] = p;
    }
    out
}

/// Karaka dasha rows. Port of `karaka.get_dhasa_antardhasa`
/// (`show_karaka_as_pair=2`, eight-karaka default): MD order is the
/// chara-karaka order; MD years are `_dd(planet) = (sign − lagna
/// sign + 12) % 12` (planets in the lagna sign grant 0 and are
/// skipped at MD level — the Sydney 7-period case); children rotate
/// the karaka list starting *after* the parent and split
/// proportionally to `_dd(child) / Σ_dd`. Lord strings are
/// `"{karaka_name}:{planet_name}"` (e.g. `"atma_karaka:Saturn"`),
/// the clean structured equivalent of Python's stringified pair
/// tuples `"('atma_karaka', 6)"` produced under
/// `show_karaka_as_pair=2`. Starts advance by
/// `years * year_duration` from birth; durations rounded to
/// `depth + 1`.
pub(crate) fn karaka_rows<E: Ephemeris>(ctx: &Ctx<E>) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    let chart = ctx.chart_with_lagna(ctx.lagna_lon_required("karaka")?)?;
    let year_days = ctx.year_days()?;
    let karakas = chara_karakas(&chart);
    let asc = chart.lagna_sign();
    let dd = |p: u8| -> f64 { ((chart.sign_of(p) + 12 - asc) % 12) as f64 };
    let human_span: f64 = karakas.iter().map(|&k| dd(k)).sum();
    let human_span = if human_span == 0.0 { 1.0 } else { human_span };
    let lord_string = |p: u8| -> String {
        let idx = karakas.iter().position(|&k| k == p).unwrap_or(0);
        format!(
            "{}:{}",
            CHARA_KARAKA_NAMES[idx],
            super::PLANET_NAMES[p as usize]
        )
    };
    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        chart: &Chart,
        karakas: &[u8; 8],
        asc: usize,
        human_span: f64,
        level: u32,
        parent: u8,
        parent_start: f64,
        parent_years: f64,
        prefix: &mut Vec<u8>,
        year_days: f64,
        out: &mut Rows,
    ) {
        let ki = karakas.iter().position(|&k| k == parent).unwrap_or(0);
        let mut children: Vec<u8> = karakas[ki + 1..].to_vec();
        children.extend_from_slice(&karakas[..=ki]);
        let _ = asc;
        let mut cursor = parent_start;
        for blord in children {
            let dd_child = ((chart.sign_of(blord) + 12 - chart.lagna_sign()) % 12) as f64;
            let child_years = parent_years * (dd_child / human_span);
            prefix.push(blord);
            if level < ctx.depth {
                recurse(
                    ctx,
                    chart,
                    karakas,
                    asc,
                    human_span,
                    level + 1,
                    blord,
                    cursor,
                    child_years,
                    prefix,
                    year_days,
                    out,
                );
            } else {
                let lords: Vec<String> = prefix
                    .iter()
                    .map(|&x| {
                        let idx = karakas.iter().position(|&k| k == x).unwrap_or(0);
                        format!(
                            "{}:{}",
                            CHARA_KARAKA_NAMES[idx],
                            super::PLANET_NAMES[x as usize]
                        )
                    })
                    .collect();
                push_row_str(
                    out,
                    &lords,
                    cursor,
                    py_round(child_years, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
            }
            cursor += child_years * year_days;
            prefix.pop();
        }
    }

    let mut rows: Rows = Vec::new();
    let mut start_jd = ctx.jd_ut;
    for &k in &karakas {
        let maha_years = dd(k);
        if maha_years == 0.0 {
            continue;
        }
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[lord_string(k)],
                start_jd,
                py_round(maha_years, 2),
                ctx.tz,
            );
        } else {
            let mut prefix = vec![k];
            recurse(
                ctx,
                &chart,
                &karakas,
                asc,
                human_span,
                2,
                k,
                start_jd,
                maha_years,
                &mut prefix,
                year_days,
                &mut rows,
            );
        }
        start_jd += maha_years * year_days;
    }
    Ok((None, rows))
}

// ---------------------------------------------------------------------------
// Buddhi Gathi — graha/buddhi_gathi.py
// ---------------------------------------------------------------------------

/// Buddhi Gathi rows. Port of `buddhi_gathi.get_dhasa_bhukthi`
/// (`max_cycles=2`): the base progression walks signs from the 4th
/// house from lagna, planets within a sign sorted by
/// degree-in-sign descending, each granted
/// `((lagna_sign + emitted_count + 12) − planet_sign) % 12` years
/// (+1 exalted / −1 debilitated by `house_strengths`); progression
/// repeats while cycles remain and the 144-year
/// (`human_life_span_for_narayana_dhasa`) cap is unreached (the
/// overrun MD still advances the cursor before breaking, as in
/// Python). Children: equal split over the 9-planet progression
/// rotated from the parent. Fixed `years * year_duration`
/// advancement from birth; durations rounded to `depth + 1`.
pub(crate) fn buddhigathi_rows<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    let chart = ctx.chart_with_lagna(ctx.lagna_lon_required("buddhi_gathi")?)?;
    let year_days = ctx.year_days()?;
    let asc = chart.lagna_sign();

    // Base progression (planet, years).
    let mut progression: Vec<(u8, f64)> = Vec::new();
    let mut h1: i64 = 0;
    for h in 0..12usize {
        let hs = (asc + 3 + h) % 12;
        let mut planets: Vec<u8> = (0..=8u8).filter(|&p| chart.sign_of(p) == hs).collect();
        if planets.is_empty() {
            continue;
        }
        // Python: sorted(d1.items(), key=long, reverse=True) — stable.
        planets.sort_by(|&a, &b| {
            chart
                .deg_in_sign(b)
                .partial_cmp(&chart.deg_in_sign(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for pl in planets {
            let mut durn =
                ((asc as i64 + h1 + 12) - chart.sign_of(pl) as i64).rem_euclid(12) as f64;
            let strength = HOUSE_STRENGTHS[pl as usize][chart.sign_of(pl)];
            if strength == EXALTED {
                durn += 1.0;
            }
            if strength == DEBILITATED {
                durn -= 1.0;
            }
            progression.push((pl, durn));
            h1 += 1;
        }
    }
    if progression.is_empty() {
        return Ok((None, Vec::new()));
    }
    let base_order: Vec<u8> = progression.iter().map(|&(p, _)| p).collect();
    let d_len = base_order.len();
    let lifespan_years = 144.0_f64;

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        base_order: &[u8],
        level: u32,
        start_index: usize,
        start_jd: f64,
        duration_years: f64,
        prefix: &mut Vec<u8>,
        year_days: f64,
        out: &mut Rows,
    ) {
        let sub_len = base_order.len();
        let sub_duration = duration_years / sub_len as f64;
        let mut cursor = start_jd;
        if level < ctx.depth {
            for k in 0..sub_len {
                let lord = base_order[(start_index + k) % sub_len];
                let next_idx = base_order.iter().position(|&x| x == lord).unwrap_or(0);
                prefix.push(lord);
                recurse(
                    ctx,
                    base_order,
                    level + 1,
                    next_idx,
                    cursor,
                    sub_duration,
                    prefix,
                    year_days,
                    out,
                );
                prefix.pop();
                cursor += sub_duration * year_days;
            }
        } else {
            for k in 0..sub_len {
                let lord = base_order[(start_index + k) % sub_len];
                let mut lords: Vec<String> = prefix
                    .iter()
                    .map(|&x| super::PLANET_NAMES[x as usize].to_string())
                    .collect();
                lords.push(super::PLANET_NAMES[lord as usize].to_string());
                push_row_str(
                    out,
                    &lords,
                    cursor,
                    py_round(sub_duration, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
                cursor += sub_duration * year_days;
            }
        }
    }

    let mut rows: Rows = Vec::new();
    let mut start_jd = ctx.jd_ut;
    let mut total = 0.0_f64;
    let mut cycles_done = 0;
    'outer: while cycles_done < 2 {
        for &(lord, dur) in &progression {
            if dur <= 0.0 {
                continue;
            }
            if ctx.depth == 1 {
                push_row_str(
                    &mut rows,
                    &[super::PLANET_NAMES[lord as usize].to_string()],
                    start_jd,
                    py_round(dur, 2),
                    ctx.tz,
                );
            } else {
                let start_index = base_order.iter().position(|&x| x == lord).unwrap_or(0);
                let mut prefix = vec![lord];
                recurse(
                    ctx,
                    &base_order,
                    2,
                    start_index,
                    start_jd,
                    dur,
                    &mut prefix,
                    year_days,
                    &mut rows,
                );
            }
            start_jd += dur * year_days;
            total += dur;
            if total >= lifespan_years {
                break 'outer;
            }
        }
        cycles_done += 1;
    }
    let _ = d_len;
    Ok((None, rows))
}

// ---------------------------------------------------------------------------
// Naisargika — graha/naisargika.py
// ---------------------------------------------------------------------------

/// Naisargika MD cycle (lord token, years) in dict order:
/// `{1:1, 2:2, 3:9, 5:20, 4:18, 0:20, 6:50, 'L':12}`. Token 9 = lagna
/// here (rendered `"L"`, as in the oracle pivot).
const NAISARGIKA_CYCLE: [(u8, f64); 8] = [
    (1, 1.0),
    (2, 2.0),
    (3, 9.0),
    (5, 20.0),
    (4, 18.0),
    (0, 20.0),
    (6, 50.0),
    (9, 12.0),
];
/// House offsets (relative) whose occupants become antardashas:
/// `_bhukthi_house_list = [0,3,6,9,1,4,7,10,2,5,8,11]`.
const NAISARGIKA_BHUKTHI_HOUSES: [usize; 12] = [0, 3, 6, 9, 1, 4, 7, 10, 2, 5, 8, 11];

fn naisargika_lord_name(token: u8) -> String {
    if token == 9 {
        "L".to_string()
    } else {
        super::PLANET_NAMES[token as usize].to_string()
    }
}

/// Naisargika rows. Port of `naisargika.get_dhasa_bhukthi` with the
/// Python defaults (`mahadhasa_lord_has_no_antardhasa=True`, both
/// antardhasa options off): MDs follow the fixed dict cycle above
/// from birth; children are the occupants (Sun..Saturn only, lagna
/// and nodes removed, the parent itself removed) of the houses
/// `[0,3,6,9,1,4,7,10,2,5,8,11]` relative to the parent's sign,
/// in that house order and in chart order within each house
/// (Python's house-string flattening), equal-split. Python's
/// duplicate-removal is `list.remove` (first occurrence only) for
/// 'L'/'7'/'8' and for the parent token — preserved when a planet
/// appears in two targeted house lists it can only be listed once
/// per sign anyway. Fixed `years * year_duration` advancement;
/// durations rounded to `depth + 1`.
pub(crate) fn naisargika_rows<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    let chart = ctx.chart_with_lagna(ctx.lagna_lon_required("naisargika")?)?;
    let year_days = ctx.year_days()?;

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        chart: &Chart,
        level: u32,
        parent_start: f64,
        parent_years: f64,
        prefix: &mut Vec<u8>,
        year_days: f64,
        out: &mut Rows,
    ) {
        // Children recomputed from parent token via the same rule.
        let parent = *prefix.last().unwrap();
        let lord_house = if parent == 9 {
            chart.lagna_sign()
        } else {
            chart.sign_of(parent)
        };
        let mut children: Vec<u8> = Vec::new();
        for &h in &NAISARGIKA_BHUKTHI_HOUSES {
            let sign = (h + lord_house) % 12;
            if chart.lagna_sign() == sign {
                children.push(9);
            }
            for p in 0..=6u8 {
                if chart.sign_of(p) == sign {
                    children.push(p);
                }
            }
        }
        for x in [9u8, 7, 8] {
            if let Some(pos) = children.iter().position(|&v| v == x) {
                children.remove(pos);
            }
        }
        if parent != 9 {
            if let Some(pos) = children.iter().position(|&v| v == parent) {
                children.remove(pos);
            }
        }
        children.retain(|&v| v <= 6);
        if children.is_empty() {
            return;
        }
        let child_dur = parent_years / children.len() as f64;
        let mut cursor = parent_start;
        for blord in children {
            prefix.push(blord);
            if level < ctx.depth {
                recurse(
                    ctx,
                    chart,
                    level + 1,
                    cursor,
                    child_dur,
                    prefix,
                    year_days,
                    out,
                );
            } else {
                let lords: Vec<String> = prefix.iter().map(|&x| naisargika_lord_name(x)).collect();
                push_row_str(
                    out,
                    &lords,
                    cursor,
                    py_round(child_dur, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
            }
            cursor += child_dur * year_days;
            prefix.pop();
        }
    }

    let mut rows: Rows = Vec::new();
    let mut start_jd = ctx.jd_ut;
    for &(lord, dur) in &NAISARGIKA_CYCLE {
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[naisargika_lord_name(lord)],
                start_jd,
                py_round(dur, 2),
                ctx.tz,
            );
        } else {
            let mut prefix = vec![lord];
            recurse(
                ctx,
                &chart,
                2,
                start_jd,
                dur,
                &mut prefix,
                year_days,
                &mut rows,
            );
        }
        start_jd += dur * year_days;
    }
    Ok((None, rows))
}

// ---------------------------------------------------------------------------
// Aayu (Pindayu default) — graha/aayu.py
// ---------------------------------------------------------------------------

/// `const.pindayu_full_longevity_of_planets` (Sun..Saturn).
const PINDAYU_FULL: [f64; 7] = [19.0, 25.0, 15.0, 12.0, 15.0, 21.0, 20.0];
/// `const.nisargayu_full_longevity_of_planets`.
const NISARGAYU_FULL: [f64; 7] = [20.0, 1.0, 2.0, 9.0, 18.0, 20.0, 50.0];
/// `const.planet_deep_exaltation_longitudes` (Sun..Saturn).
const DEEP_EXALT_LON: [f64; 7] = [10.0, 33.0, 298.0, 165.0, 95.0, 357.0, 200.0];
/// Classical combustion orbs (Moon..Saturn by p-2; Jupiter 11°, Venus 10°).
const COMBUSTION_RANGE: [f64; 6] = [12.0, 17.0, 14.0, 11.0, 10.0, 15.0];
/// `const.combustion_range_of_planets_from_sun_while_in_retrogade`.
const COMBUSTION_RANGE_RETRO: [f64; 6] = [12.0, 8.0, 12.0, 11.0, 8.0, 16.0];
/// `const.planets_retrograde_limits_from_sun` by planet (Mars..Saturn).
const RETRO_LIMITS: [(usize, (f64, f64)); 5] = [
    (2, (164.0, 196.0)),
    (3, (144.0, 216.0)),
    (4, (130.0, 230.0)),
    (5, (163.0, 197.0)),
    (6, (115.0, 245.0)),
];
/// `const.natural_benefics` / `natural_malefics`.
const NATURAL_BENEFICS: [u8; 2] = [4, 5];
const NATURAL_MALEFICS: [u8; 5] = [0, 2, 6, 7, 8];
/// `const.subha_asubha_factors_dict[rel_house] = (subha, asubha)`,
/// keys 7..=12 mapped to indices 0..=5 here.
const SUBHA_ASUBHA_FACTORS: [(f64, f64); 6] = [
    (0.8333333333333334, 0.9166666666666666), // 7
    (0.8, 0.9),                               // 8
    (0.75, 0.875),                            // 9
    (0.6666666666666666, 0.8333333333333334), // 10
    (0.5, 0.75),                              // 11
    (0.0, 0.5),                               // 12
];

/// Position-based retrograde list (`charts.planets_in_retrograde`):
/// Mars..Saturn whose absolute longitude lies between the
/// sun-relative limits for that planet.
fn retrograde_position_based(chart: &Chart) -> Vec<u8> {
    let sun_long = chart.lons[0];
    let mut out = Vec::new();
    for &(p, (lo, hi)) in &RETRO_LIMITS {
        let mut p1 = (sun_long + 360.0 + lo) % 360.0;
        let mut p2 = (sun_long + 360.0 + hi) % 360.0;
        if p2 < p1 {
            p2 += 360.0;
        }
        let plong = chart.lons[p as usize];
        let _ = &mut p1;
        if plong > p1 && plong < p2 {
            out.push(p as u8);
        }
    }
    out
}

/// Combustion list (`charts.planets_in_combustion`, absolute
/// longitudes, no wraparound — as in Python).
fn combusted_position_based(chart: &Chart, retro: &[u8]) -> Vec<u8> {
    let sun_long = chart.lons[0];
    let mut out = Vec::new();
    for p in 1..=6u8 {
        // Moon..Saturn (planet_positions[MOON+1 .. upto_saturn]).
        // Python indexes combustion_range[p-2]; for the Moon (p=1)
        // that is index -1 -> the last element (15). Mirrored here.
        let idx = if p >= 2 { (p - 2) as usize } else { 5 };
        let range = if retro.contains(&p) {
            COMBUSTION_RANGE_RETRO[idx]
        } else {
            COMBUSTION_RANGE[idx]
        };
        let plong = chart.lons[p as usize];
        if plong >= sun_long - range && plong <= sun_long + range {
            out.push(p);
        }
    }
    out
}

/// (subha, asubha) grahas by `charts.benefics_and_malefics(method=1)`
/// (BV Raman): natural lists, Moon by tithi (8..15 benefic,
/// 23..30 malefic), Mercury by the malefic/benefics sharing
/// Mercury's sign (the Python code reads `planet_positions[4]` —
/// Mercury's own house row — so companions are counted in Mercury's
/// sign; tie broken by the planet closest in degree to Mercury).
///
/// Classical correction: the tie-break considers actual grahas only
/// (ids 0..=8), not the ascending-degree pseudo-entry `'L'`. PyJHora's
/// `planet_positions` list also contains `'L'`; if the Lagna degree is
/// closest to Mercury, its `min(...)` picks `'L'`, which is not in the
/// benefic list and therefore classifies Mercury as malefic. The
/// Lagna is not a graha for Mercury's association rule, so the engine
/// ignores it (documented divergence, docs/ACCURACY.md item 49).
fn benefics_malefics(chart: &Chart, tithi_index: usize) -> (Vec<u8>, Vec<u8>) {
    let mut benefics: Vec<u8> = NATURAL_BENEFICS.to_vec();
    let mut malefics: Vec<u8> = NATURAL_MALEFICS.to_vec();
    if (8..=15).contains(&tithi_index) {
        benefics.push(1);
    }
    if (23..=30).contains(&tithi_index) {
        malefics.push(1);
    }
    let mercury_sign = chart.sign_of(3);
    let in_mercury_sign = |list: &[u8]| -> usize {
        list.iter()
            .filter(|&&p| chart.sign_of(p) == mercury_sign)
            .count()
    };
    let (mb, mm) = (in_mercury_sign(&benefics), in_mercury_sign(&malefics));
    if (mb == 0 && mm == 0) || mb > mm {
        benefics.push(3);
    } else if mm > mb {
        malefics.push(3);
    } else {
        // Tie: planet closest to Mercury (by degree-in-sign) among
        // the sign's occupants other than Mercury decides.
        let merc_deg = chart.deg_in_sign(3);
        let mut closest: Option<u8> = None;
        let mut best = f64::INFINITY;
        for p in 0..=8u8 {
            if p == 3 || chart.sign_of(p) != mercury_sign {
                continue;
            }
            let d = (chart.deg_in_sign(p) - merc_deg).abs();
            if d < best {
                best = d;
                closest = Some(p);
            }
        }
        match closest {
            Some(cp) if benefics.contains(&cp) => benefics.push(3),
            _ => malefics.push(3),
        }
    }
    benefics.sort_unstable();
    benefics.dedup();
    malefics.sort_unstable();
    malefics.dedup();
    (benefics, malefics)
}

/// Harana factors per planet token (9 = lagna; keys default 1.0),
/// `_apply_harana` with `method=2` (Varahamihira chakrapata).
/// Returns factors indexed by token 0..=6 plus lagna at index 9
/// via a small map-like array of (token, factor) — implemented as
/// `[f64; 10]` indexed by token (lagna = 9).
fn aayu_harana_factors(chart: &Chart, tithi_index: usize) -> [f64; 10] {
    let retro = retrograde_position_based(chart);
    let combusted = combusted_position_based(chart, &retro);
    let (subha, asubha) = benefics_malefics(chart, tithi_index);
    let asc = chart.lagna_sign();

    let mut factor = [1.0f64; 10];
    // _astangata_harana: combustion or retrograde -> 0.5, Venus/Saturn exempt.
    let mut ah = [1.0f64; 10];
    for &p in combusted.iter().chain(retro.iter()) {
        if p != 5 && p != 6 {
            ah[p as usize] = 0.5;
        }
    }
    // _shatru_kshetra_harana (method=2): enemy-sign planets -> 2/3,
    // Mars exempt, retrograde planets exempt.
    let mut skh = [1.0f64; 10];
    for p in 0..=6u8 {
        if HOUSE_STRENGTHS[p as usize][chart.sign_of(p)] == ENEMY && p != 2 && !retro.contains(&p) {
            skh[p as usize] = 2.0 / 3.0;
        }
    }
    for t in 0..10usize {
        factor[t] = factor[t].min(ah[t]).min(skh[t]);
    }
    // _chakrapata_harana (method=2): planets above the horizon
    // (relative houses 7..12) reduced per subha/asubha table.
    let mut ch = [1.0f64; 10];
    for p in 0..=8u8 {
        let rel = super::chart::relative_house(asc, chart.sign_of(p));
        if rel > 6 {
            if subha.contains(&p) {
                ch[p as usize] = SUBHA_ASUBHA_FACTORS[rel - 7].0;
            } else if asubha.contains(&p) {
                ch[p as usize] = SUBHA_ASUBHA_FACTORS[rel - 7].1;
            }
        }
    }
    for t in 0..10usize {
        factor[t] = factor[t].min(ch[t]);
    }
    factor
}

/// `_krurodaya_harana` (method=2) factors, applied on top of `factor`
/// by the caller when the aayu type is not Amsayu.
fn krurodaya_factors(chart: &Chart, subha: &[u8], asubha: &[u8]) -> [f64; 10] {
    let mut kh = [1.0f64; 10];
    let asc = chart.lagna_sign();
    let kh_fraction = 1.0 - chart.lagna_lon.rem_euclid(360.0) / 360.0;
    let in_lagna: Vec<u8> = asubha
        .iter()
        .copied()
        .filter(|&p| chart.sign_of(p) == asc)
        .collect();
    if in_lagna.is_empty() {
        return kh;
    }
    let lagna_deg = chart.deg_in_sign(9);
    // Closest malefic to the lagna degree (Python sorts by
    // planet_deg - lagna_deg ascending — preserved literally).
    let mut sorted = in_lagna.clone();
    sorted.sort_by(|&a, &b| {
        (chart.deg_in_sign(a) - lagna_deg)
            .partial_cmp(&(chart.deg_in_sign(b) - lagna_deg))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mp = sorted[0];
    // A benefic in the same sign closer to the lagna degree than mp
    // cancels the harana entirely.
    let mp_deg = chart.deg_in_sign(mp);
    let cancelled = subha
        .iter()
        .any(|&sp| chart.sign_of(sp) == chart.sign_of(mp) && chart.deg_in_sign(sp) < mp_deg);
    if cancelled {
        return kh;
    }
    for &p in &in_lagna {
        kh[p as usize] = kh_fraction;
    }
    let aspected = chart.graha_aspected_by(mp);
    if aspected.iter().any(|p| subha.contains(p)) {
        kh[mp as usize] = 0.5 * kh_fraction;
    }
    kh
}

/// `_lagna_longevity` (D9 by default): lagna longitude/30, or its
/// navamsa longitude/30 when the navamsa lord's strength code in the
/// navamsa sign strictly exceeds the lagna lord's in the lagna sign.
///
/// The navamsa lord is resolved from the **D9 chart** (all grahas and
/// the lagna transformed with the navamsa varga rules), matching
/// `aayu._lagna_longevity` -> `house_owner_from_planet_positions(
/// pp_navamsa, asc_nava)`. This matters for Scorpio/Aquarius navamsa
/// signs, whose co-lords (Mars/Ketu, Saturn/Rahu) are decided by the
/// stronger-planet rules on D9 positions, not D1 positions.
fn lagna_longevity(chart: &Chart) -> f64 {
    let asc_sign = chart.lagna_sign();
    let asc_lord = chart.house_owner(asc_sign);
    let asc_long = chart.lagna_lon.rem_euclid(360.0);
    let (nava_sign, nava_deg) = jyotish_core::varga_sign(asc_long, 9);
    let nava_long = nava_sign as f64 * 30.0 + nava_deg;
    let mut d9_lons = [0.0f64; 9];
    for (p, slot) in d9_lons.iter_mut().enumerate() {
        let (sign, deg) = jyotish_core::varga_sign(chart.lons[p], 9);
        *slot = sign as f64 * 30.0 + deg;
    }
    let d9_chart = Chart::new(d9_lons, nava_long);
    let nava_lord = d9_chart.house_owner(nava_sign);
    if HOUSE_STRENGTHS[nava_lord as usize][nava_sign]
        > HOUSE_STRENGTHS[asc_lord as usize][asc_sign]
    {
        nava_long / 30.0
    } else {
        asc_long / 30.0
    }
}

/// Half-open tithi index (`floor(elongation / 12) + 1`) wrapped to
/// `1..=30`. The wrap keeps the 360-degree endpoint (a full 30 tithi
/// spans) in the first tithi instead of producing index 31.
fn tithi_index_half_open(elongation_deg: f64) -> usize {
    let idx = (elongation_deg / 12.0).floor() as i64;
    (idx.rem_euclid(30) as usize) + 1
}

/// Aayu dasha rows. Port of `aayu.get_dhasa_antardhasa` with the
/// Python defaults (`aayur_type=None` → `AAYU_TYPE_DEFAULT=None` →
/// auto by stronger-of lagna/Sun/Moon; `method=2`; haranas applied):
/// seed sign is the stronger-of's sign, MD order is
/// `order_planets_from_kendras_of_raasi` (kendra-group houses from
/// the seed sign, planets by degree descending, lagna included)
/// with the seed planet moved to the front; MD years are the
/// Santhanam longevity arcs (pindayu/nisargayu) or amsayu bases
/// reduced by the harana cascade (astangata, shatru-kshetra,
/// chakrapata, krurodaya); the lagna's years come from
/// `_lagna_longevity`. Children: fixed order, equal split.
/// Returns the Python `(dhasa_type, rows)` first element (0 =
/// Pindayu, 1 = Nisargayu, 2 = Amsayu) as the balance repr.
/// Starts at birth, advancing by `years * year_duration`; durations
/// rounded to `depth + 1`.
pub(crate) fn aayu_rows<E: Ephemeris>(ctx: &Ctx<E>) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    let chart = ctx.chart_with_lagna(ctx.lagna_lon_required("aayu")?)?;
    let year_days = ctx.year_days()?;
    let (elong, _sum) = ctx.elongation_and_sum()?;
    let tithi_index = tithi_index_half_open(elong);

    // sp = stronger of lagna/Sun/Moon (token 9 = lagna).
    let stronger_sm = chart.stronger_planet(0, 1);
    let sr = chart.stronger_rasi(chart.lagna_sign(), chart.sign_of(stronger_sm));
    let sp: u8 = if sr == chart.lagna_sign() {
        9
    } else {
        stronger_sm
    };
    let (dhasa_type, seed_sign): (i64, usize) = match sp {
        0 => (0, chart.sign_of(0)),
        1 => (1, chart.sign_of(1)),
        _ => (2, chart.lagna_sign()),
    };

    // order_planets_from_kendras_of_raasi(seed_sign, include_lagna=True):
    // house offsets from kendras()[:3] flattened = [1,4,7,10, 2,5,8,11, 3,6,9,12]
    // mapped via (base + h - 1) % 12.
    let kendra_offsets = [1usize, 4, 7, 10, 2, 5, 8, 11, 3, 6, 9, 12];
    let mut progression: Vec<u8> = Vec::new();
    for &off in &kendra_offsets {
        let sign = (seed_sign + off - 1) % 12;
        // Occupants among lagna + Sun..Saturn sorted by degree desc
        // (stable; chart order lagna, Sun..Saturn for ties).
        let mut occ: Vec<u8> = Vec::new();
        if chart.lagna_sign() == sign {
            occ.push(9);
        }
        for p in 0..=6u8 {
            if chart.sign_of(p) == sign {
                occ.push(p);
            }
        }
        occ.sort_by(|&a, &b| {
            chart
                .deg_in_sign(b)
                .partial_cmp(&chart.deg_in_sign(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        progression.extend(occ);
    }
    if [0u8, 1, 9].contains(&sp) {
        progression.retain(|&p| p != sp);
        let mut front = vec![sp];
        front.extend(progression);
        progression = front;
    }

    // Base longevity per token (Sun..Saturn), then haranas.
    let mut base: [f64; 7] = [0.0; 7];
    if sp == 9 {
        // Amsayu (method=2): (lon * 60/200) % 12.
        for p in 0..=6u8 {
            base[p as usize] = (chart.lons[p as usize] * 60.0 / 200.0) % 12.0;
        }
    } else {
        let full = if sp == 0 {
            &PINDAYU_FULL
        } else {
            &NISARGAYU_FULL
        };
        for p in 0..=6u8 {
            let arc =
                (360.0 + chart.lons[p as usize] - DEEP_EXALT_LON[p as usize]).rem_euclid(360.0);
            base[p as usize] = if arc > 180.0 {
                full[p as usize] * arc / 360.0
            } else {
                full[p as usize] - full[p as usize] * arc / 360.0
            };
        }
    }
    let mut factors = aayu_harana_factors(&chart, tithi_index);
    if sp != 9 {
        let (subha, asubha) = benefics_malefics(&chart, tithi_index);
        let kh = krurodaya_factors(&chart, &subha, &asubha);
        for t in 0..10usize {
            factors[t] = factors[t].min(kh[t]);
        }
    }
    let mut durations: std::collections::HashMap<u8, f64> = std::collections::HashMap::new();
    for p in 0..=6u8 {
        let mut d = base[p as usize] * factors[p as usize];
        if sp == 9 {
            // Bharana (amsayu only), as in _amsayu/_bharana.
            let retro = retrograde_position_based(&chart);
            let strength = HOUSE_STRENGTHS[p as usize][chart.sign_of(p)];
            let chk1 = retro.contains(&p) || strength == EXALTED || strength == super::chart::OWNER;
            let d9_sign = jyotish_core::varga_sign(chart.lons[p as usize], 9).0 as usize;
            let d3_sign = jyotish_core::varga_sign(chart.lons[p as usize], 3).0 as usize;
            let chk21 = HOUSE_STRENGTHS[p as usize][d9_sign] == super::chart::OWNER;
            let chk22 = HOUSE_STRENGTHS[p as usize][d3_sign] == super::chart::OWNER;
            let chk23 = chart.sign_of(p) == d9_sign;
            // Python: ph (x3) applied first, then ph1 (x2) overwrites
            // when chk21 or chk22 or (chk23 and factor != 2.0).
            let mut bh = 1.0f64;
            if chk1 {
                bh = 3.0;
            }
            if chk21 || chk22 || chk23 {
                bh = 2.0;
            }
            d *= bh;
        }
        durations.insert(p, d);
    }
    durations.insert(9, lagna_longevity(&chart));

    let token_name = |t: u8| -> String {
        if t == 9 {
            "L".to_string()
        } else {
            super::PLANET_NAMES[t as usize].to_string()
        }
    };
    let n = progression.len();
    if n == 0 {
        return Ok((Some(dhasa_type.to_string()), Vec::new()));
    }

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        progression: &[u8],
        level: u32,
        parent_start: f64,
        duration_years: f64,
        prefix: &mut Vec<u8>,
        year_days: f64,
        out: &mut Rows,
    ) {
        let sub_duration = duration_years / progression.len() as f64;
        let mut cursor = parent_start;
        if level < ctx.depth {
            for &lord in progression {
                prefix.push(lord);
                recurse(
                    ctx,
                    progression,
                    level + 1,
                    cursor,
                    sub_duration,
                    prefix,
                    year_days,
                    out,
                );
                prefix.pop();
                cursor += sub_duration * year_days;
            }
        } else {
            for &lord in progression {
                let mut lords: Vec<String> = prefix
                    .iter()
                    .map(|&x| {
                        if x == 9 {
                            "L".to_string()
                        } else {
                            super::PLANET_NAMES[x as usize].to_string()
                        }
                    })
                    .collect();
                lords.push(if lord == 9 {
                    "L".to_string()
                } else {
                    super::PLANET_NAMES[lord as usize].to_string()
                });
                push_row_str(
                    out,
                    &lords,
                    cursor,
                    py_round(sub_duration, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
                cursor += sub_duration * year_days;
            }
        }
    }

    let mut rows: Rows = Vec::new();
    let mut start_jd = ctx.jd_ut;
    for &lord in &progression {
        let dd = durations[&lord];
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[token_name(lord)],
                start_jd,
                py_round(dd, 2),
                ctx.tz,
            );
        } else {
            let mut prefix = vec![lord];
            recurse(
                ctx,
                &progression,
                2,
                start_jd,
                dd,
                &mut prefix,
                year_days,
                &mut rows,
            );
        }
        start_jd += dd * year_days;
    }
    Ok((Some(dhasa_type.to_string()), rows))
}

// ---------------------------------------------------------------------------
// Rashmi — graha/rashmi.py (get_rashmi_dhasa_bhukthi)
// ---------------------------------------------------------------------------

/// `MAX_RAYS = {0:10, 1:9, 2:5, 3:5, 4:7, 5:16, 6:4}` (Sun..Saturn).
const RASHMI_MAX_RAYS: [f64; 7] = [10.0, 9.0, 5.0, 5.0, 7.0, 16.0, 4.0];
/// Deep exaltation longitudes (module-local table, same values as
/// `planet_deep_exaltation_longitudes`).
const RASHMI_DEEP_EXALT: [f64; 7] = [10.0, 33.0, 298.0, 165.0, 95.0, 357.0, 200.0];
/// `EXALT_SIGNS = {0:0, 1:1, 2:9, 3:5, 4:3, 5:11, 6:6}`.
const RASHMI_EXALT_SIGNS: [usize; 7] = [0, 1, 9, 5, 3, 11, 6];

/// Speed-sign retrograde test via the trait speed (exact Swiss
/// FLG_SPEED sign on the Swiss backend, mirroring
/// `drik.planets_in_retrograde`'s xx[3] < 0 test,
/// `drik.py:339-364`; trait default central difference otherwise).
/// Ephemeris errors and non-finite speeds read as not-retrograde,
/// matching the previous finite-difference fallback behavior.
fn retrograde_by_speed<E: Ephemeris>(ctx: &Ctx<E>, p: u8) -> bool {
    match ctx.eph.planet_longitude_speed_deg_day(ctx.jd_ut, p) {
        Ok(speed) => speed.is_finite() && speed < 0.0,
        Err(_) => false,
    }
}

/// Rashmi dasha rows. Port of
/// `rashmi.get_rashmi_dhasa_bhukthi` (the entry point the hosted
/// service's generic adapter now tries by name) with defaults
/// (`dhasa_method=BPHS_HIGHEST_RAY`, `max_cycles=8`): per-planet
/// rays from the distance to the debilitation longitude scaled by
/// max rays, doubled in exaltation sign or own-navamsa sign,
/// ×4/3 in own sign, halved when combust (retrograde-aware limits
/// `const.combustion_range_of_planets_from_sun*`, unwrapped
/// absolute-difference test); MD order is ray-descending; MD years
/// are the ray counts themselves, cycling until the 120-year
/// (`human_life_span_for_vimsottari_dhasa`) span is covered (the
/// cycle stops mid-way once covered); children split
/// proportionally to rays. `jd_start` is the birth JD
/// (`drik.next_solar_date` fast-path at years=months=sixty_hours=1).
/// Starts advance by `years * year_duration`; durations rounded to
/// `depth + 1` decimals.
pub(crate) fn rashmi_rows<E: Ephemeris>(ctx: &Ctx<E>) -> Result<(Option<String>, Rows), String> {
    ctx.check_depth()?;
    // Rashmi does not use the lagna (rays/order come from graha
    // longitudes and navamsa signs only); the chart's lagna field
    // is filled with the Moon longitude and never read.
    let chart = ctx.chart_with_lagna(ctx.moon_lon()?)?;
    let year_days = ctx.year_days()?;
    let sun_lon = chart.lons[0];

    let mut planet_rays = [0.0f64; 7];
    for p in 0..=6u8 {
        let idx = p as usize;
        let abs_lon = chart.lons[idx];
        let deb_lon = (RASHMI_DEEP_EXALT[idx] + 180.0) % 360.0;
        let mut dist = (abs_lon - deb_lon).abs();
        if dist > 180.0 {
            dist = 360.0 - dist;
        }
        let mut rays = (dist / 180.0) * RASHMI_MAX_RAYS[idx];
        let zod = chart.sign_of(p);
        let d9_zod = jyotish_core::varga_sign(abs_lon, 9).0 as usize;
        if zod == RASHMI_EXALT_SIGNS[idx] {
            rays *= 2.0;
        }
        if zod == d9_zod {
            rays *= 2.0;
        } else if zod == HOUSE_OWNERS[zod] as usize {
            rays *= 4.0 / 3.0;
        }
        if p != 0 {
            // Python indexes the combustion tables by p_id - 1
            // (Moon -> 0). Negative-index quirk for the Sun is
            // unreachable here (p != 0 guard).
            let retro = retrograde_by_speed(ctx, p);
            let limit = if retro {
                &COMBUSTION_RANGE_RETRO
            } else {
                &COMBUSTION_RANGE
            }[(p - 1) as usize];
            if (abs_lon - sun_lon).abs() < limit {
                rays *= 0.5;
            }
        }
        planet_rays[idx] = py_round(rays, 8);
    }
    let total_rays: f64 = planet_rays.iter().sum();
    if total_rays <= 0.0 {
        return Ok((None, Vec::new()));
    }
    // BPHS order: descending rays, stable (Sun..Saturn insertion).
    let mut order: Vec<u8> = (0..=6u8).collect();
    order.sort_by(|&a, &b| {
        planet_rays[b as usize]
            .partial_cmp(&planet_rays[a as usize])
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let target_span = 120.0_f64;
    let mut rows: Rows = Vec::new();
    let mut jd_tracker = ctx.jd_ut;
    let mut total_duration = 0.0_f64;

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        order: &[u8],
        planet_rays: &[f64; 7],
        total_rays: f64,
        current_depth: u32,
        parent_duration: f64,
        prefix: &mut Vec<u8>,
        is_first_maha: bool,
        year_days: f64,
        jd_tracker: &mut f64,
        total_duration: &mut f64,
        target_span: f64,
        out: &mut Rows,
    ) {
        for (i, &p_id) in order.iter().enumerate() {
            if *total_duration >= target_span {
                return;
            }
            let duration = if current_depth == 1 {
                let mut d = planet_rays[p_id as usize];
                if is_first_maha && i == 0 {
                    d *= 1.0; // BPHS balance_factor is 1.0
                }
                d
            } else {
                parent_duration * (planet_rays[p_id as usize] / total_rays)
            };
            if duration <= 0.0 {
                continue;
            }
            prefix.push(p_id);
            if current_depth == ctx.depth {
                let lords: Vec<String> = prefix
                    .iter()
                    .map(|&x| super::PLANET_NAMES[x as usize].to_string())
                    .collect();
                push_row_str(
                    out,
                    &lords,
                    *jd_tracker,
                    py_round(duration, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
                *jd_tracker += duration * year_days;
                *total_duration += duration;
            } else {
                recurse(
                    ctx,
                    order,
                    planet_rays,
                    total_rays,
                    current_depth + 1,
                    duration,
                    prefix,
                    false,
                    year_days,
                    jd_tracker,
                    total_duration,
                    target_span,
                    out,
                );
            }
            prefix.pop();
        }
    }

    let mut cycles = 0;
    while total_duration < target_span && cycles < 8 {
        let mut prefix: Vec<u8> = Vec::new();
        recurse(
            ctx,
            &order,
            &planet_rays,
            total_rays,
            1,
            0.0,
            &mut prefix,
            cycles == 0,
            year_days,
            &mut jd_tracker,
            &mut total_duration,
            target_span,
            &mut rows,
        );
        cycles += 1;
        if total_rays <= 0.0 {
            break;
        }
    }
    Ok((None, rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart_with_mars_ketu(mars_lon: f64, ketu_lon: f64, lagna_lon: f64) -> Chart {
        let lons = [
            10.0,  // Sun
            40.0,  // Moon
            mars_lon,
            70.0,  // Mercury
            100.0, // Jupiter
            130.0, // Venus
            160.0, // Saturn
            190.0, // Rahu
            ketu_lon,
        ];
        Chart::new(lons, lagna_lon)
    }

    #[test]
    fn lagna_longevity_scorpio_resolves_d9_co_lord() {
        // Lagna Scorpio 14 deg -> navamsa (D9) sign Scorpio (water sign
        // starts at Cancer; segment 4). Mars 1 deg Scorpio -> D9 Cancer;
        // Ketu 15 deg Cancer -> D9 Scorpio.
        // D1 Scorpio owner: Mars in Scorpio / Ketu elsewhere -> Ketu.
        // D9 Scorpio owner: Ketu in Scorpio / Mars elsewhere -> Mars.
        let chart = chart_with_mars_ketu(211.0, 105.0, 224.0);
        let d9_mars = jyotish_core::varga_sign(211.0, 9).0;
        let d9_ketu = jyotish_core::varga_sign(105.0, 9).0;
        let (nava_sign, nava_deg) = jyotish_core::varga_sign(224.0, 9);
        assert_eq!((nava_sign, nava_deg), (7, 6.0));
        assert_eq!(chart.house_owner(7), 8, "D1 Scorpio owner Ketu");
        let mut d9_lons = [0.0f64; 9];
        for (p, slot) in d9_lons.iter_mut().enumerate() {
            let (s, d) = jyotish_core::varga_sign(chart.lons[p], 9);
            *slot = s as f64 * 30.0 + d;
        }
        let d9 = Chart::new(d9_lons, nava_sign as f64 * 30.0 + nava_deg);
        assert_eq!((d9_mars, d9_ketu), (3, 7));
        assert_eq!(d9.house_owner(7), 2, "D9 Scorpio owner Mars");
        assert_ne!(chart.house_owner(7), d9.house_owner(7));

        // Mars in Scorpio (strength 5) beats Ketu in Scorpio (strength 3):
        // the navamsa-longitude branch is taken. Using D1 for the D9 owner
        // would compare Ketu 3 vs Ketu 3 and wrongly return the D1 longitude.
        let old_d1_result = 224.0 / 30.0;
        let expected_navamsa = (7.0 * 30.0 + 6.0) / 30.0;
        let got = lagna_longevity(&chart);
        assert!((got - expected_navamsa).abs() < 1e-12, "got {got}");
        assert!((got - old_d1_result).abs() > 0.1, "result must switch");
    }

    #[test]
    fn lagna_longevity_scorpio_uses_d9_weaker_lord_gate() {
        // Opposite layout: D1 owner Mars (5), D9 owner Ketu (3) -> gate
        // false, keeps D1 lagna longitude.
        let chart = chart_with_mars_ketu(105.0, 211.0, 224.0);
        assert_eq!(chart.house_owner(7), 2, "D1 Scorpio owner Mars");
        let mut d9_lons = [0.0f64; 9];
        for (p, slot) in d9_lons.iter_mut().enumerate() {
            let (s, d) = jyotish_core::varga_sign(chart.lons[p], 9);
            *slot = s as f64 * 30.0 + d;
        }
        let d9 = Chart::new(d9_lons, 224.0);
        assert_eq!(d9.house_owner(7), 8, "D9 Scorpio owner Ketu");
        let got = lagna_longevity(&chart);
        assert!((got - 224.0 / 30.0).abs() < 1e-12, "got {got}");
    }

    #[test]
    fn benefics_malefics_tie_ignores_lagna_pseudo_entry() {
        // Mercury 15° Aries; Jupiter 16° Aries (benefic, 1° away),
        // Saturn 25° Aries (malefic, 10° away); Lagna 14.9° Aries is
        // closest (0.1°) but must not decide Mercury's association.
        // All other grahas sit in Taurus so the counts tie 1:1.
        let lons = [
            45.0, // Sun (malefic, Taurus)
            45.0, // Moon (tithi 5 -> neither)
            45.0, // Mars (malefic, Taurus)
            15.0, // Mercury (Aries)
            16.0, // Jupiter (benefic, Aries)
            45.0, // Venus (benefic, Taurus)
            25.0, // Saturn (malefic, Aries)
            45.0, // Rahu (malefic, Taurus)
            45.0, // Ketu (malefic, Taurus)
        ];
        let chart = Chart::new(lons, 14.9);
        let (benefics, malefics) = benefics_malefics(&chart, 5);
        assert!(benefics.contains(&3), "Mercury should be benefic: {benefics:?}");
        assert!(!malefics.contains(&3), "Mercury should not be malefic: {malefics:?}");
    }

    #[test]
    fn tithi_index_half_open_wraps_to_one_through_thirty() {
        assert_eq!(tithi_index_half_open(0.0), 1);
        assert_eq!(tithi_index_half_open(11.999), 1);
        assert_eq!(tithi_index_half_open(12.0), 2); // floor+1 half-open
        assert_eq!(tithi_index_half_open(180.0), 16);
        assert_eq!(tithi_index_half_open(348.0), 30);
        assert_eq!(tithi_index_half_open(359.999), 30);
        assert_eq!(tithi_index_half_open(360.0), 1);
        assert_eq!(tithi_index_half_open(372.0), 2);
        assert_eq!(tithi_index_half_open(720.0), 1);
        for k in 0..=3600 {
            let idx = tithi_index_half_open(k as f64 / 10.0);
            assert!((1..=30).contains(&idx), "elong {} -> {idx}", k as f64 / 10.0);
        }
    }
}
