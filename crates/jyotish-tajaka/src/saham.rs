// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sahams ported directly from `jhora/horoscope/transit/saham.py`.
//!
//! Each saham is `A - B + C` over absolute longitudes, with the
//! Tajaka +30° correction: if `C`'s longitude is not reached when
//! travelling zodiacally from `B` to `A`, add 30°. The current
//! `saham.py` implements `_is_C_between_B_to_A(a, b, c)` as
//! `(c-b) % 360 <= (a-b) % 360`; several late formulas (sastra,
//! karyasiddhi, santapa, laabha) deliberately pass the *lagna*
//! longitude as the correction point `C` even though the additive
//! term differs — preserved per-function below.
//!
//! Day/night: most sahams swap `A`/`B` at night
//! (`saham.py`'s `if night_time_birth:` reassignments); bhratri,
//! mrithyu, paradesa, artha, vyaapaara and laabha are the same day
//! and night, and roga has no correction at all. The night flag is
//! supplied by the caller ([`crate::TajakaChart::night_time_at_pravesh`]
//! for annual charts, matching a direct oracle call
//! `saham.<name>_saham(pravesh_jd_local, place)`, whose night test
//! is taken at that same JD).
//!
//! Sign owners use the default table (`HOUSE_OWNERS`,
//! `use_default_house_owner_for_saham_calculation == True`), as all
//! `saham.py` formulas do by default. Derived sahams follow the
//! oracle recursion: yasas/mitra/bandhana build on punya, preethi
//! on sastra and punya, rajya aliases pithri.

use crate::{ChartPositions, HOUSE_OWNERS};

/// The 36 saham names in `const._saham_list` order (the list the
/// service iterates). `roga` here is `roga_saham` (lagna−Moon+lagna,
/// no correction), not the unused `roga_saham_1`.
pub const SAHAM_NAMES: [&str; 36] = [
    "punya",
    "vidya",
    "yasas",
    "mitra",
    "mahatmaya",
    "asha",
    "samartha",
    "bhratri",
    "gaurava",
    "pithri",
    "rajya",
    "maathri",
    "puthra",
    "jeeva",
    "karma",
    "roga",
    "kali",
    "sastra",
    "bandhu",
    "mrithyu",
    "paradesa",
    "artha",
    "paradara",
    "vanika",
    "karyasiddhi",
    "vivaha",
    "santapa",
    "sraddha",
    "preethi",
    "jadya",
    "vyaapaara",
    "sathru",
    "jalapatna",
    "bandhana",
    "apamrithyu",
    "laabha",
];

fn norm360(x: f64) -> f64 {
    x.rem_euclid(360.0)
}

/// `_is_C_between_B_to_A(a, b, c)`: travelling from B forward to A,
/// is C met on the way (inclusive)?
fn c_between(a: f64, b: f64, c: f64) -> bool {
    let target_a = (a - b).rem_euclid(360.0);
    let target_c = (c - b).rem_euclid(360.0);
    target_c <= target_a
}

/// `a - b + c`, plus 30 when `check_c` is not between B and A.
/// Most sahams pass `check_c = c`; the exceptions noted in the
/// module docs pass the lagna longitude.
fn abc(a: f64, b: f64, c: f64, check_c: f64) -> f64 {
    let mut v = a - b + c;
    if !c_between(a, b, check_c) {
        v += 30.0;
    }
    norm360(v)
}

/// Day formula `abc(a,b,c)` / night formula `abc(b,a,c)` with the
/// correction point following the additive term (the common
/// saham.py pattern). `None` night means "same both" (caller picks
/// day values for both).
fn swapped(night: bool, day: (f64, f64, f64), night_form: Option<(f64, f64, f64)>) -> f64 {
    if night {
        if let Some((a, b, c)) = night_form {
            return abc(a, b, c, c);
        }
    }
    abc(day.0, day.1, day.2, day.2)
}

/// All 36 sahams for one chart's positions, in [`SAHAM_NAMES`]
/// order, as `(name, longitude_degrees)`.
pub fn sahams(pos: &ChartPositions, night_time: bool) -> Vec<(String, f64)> {
    let lagna = pos.lagna_lon;
    let asc_sign = pos.lagna_sign();
    let sun = pos.longitude(0);
    let moon = pos.longitude(1);
    let mars = pos.longitude(2);
    let mercury = pos.longitude(3);
    let jupiter = pos.longitude(4);
    let venus = pos.longitude(5);
    let saturn = pos.longitude(6);
    let owner = |sign: usize| -> f64 { pos.longitude(HOUSE_OWNERS[sign % 12]) };

    // 1 Punya: Moon - Sun + Lagna (night: Sun - Moon + Lagna)
    let punya = swapped(night_time, (moon, sun, lagna), Some((sun, moon, lagna)));
    // 2 Vidya: Sun - Moon + Lagna (night: Moon - Sun + Lagna)
    let vidya = swapped(night_time, (sun, moon, lagna), Some((moon, sun, lagna)));
    // 3 Yasas: Jupiter - Punya + Lagna (night swapped)
    let yasas = swapped(
        night_time,
        (jupiter, punya, lagna),
        Some((punya, jupiter, lagna)),
    );
    // 4 Mitra: Jupiter - Punya + Venus (night swapped)
    let mitra = swapped(
        night_time,
        (jupiter, punya, venus),
        Some((punya, jupiter, venus)),
    );
    // 5 Mahatmya: Punya - Mars + Lagna (night swapped)
    let mahatmaya = swapped(night_time, (punya, mars, lagna), Some((mars, punya, lagna)));
    // 6 Asha: Saturn - Mars + Lagna (night swapped)
    let asha = swapped(
        night_time,
        (saturn, mars, lagna),
        Some((mars, saturn, lagna)),
    );
    // 7 Samartha: Mars - LagnaLord + Lagna; if the lagna lord is
    // Mars, Jupiter is used and day/night flips (saham.py sets
    // `night_time_birth = not night_time_birth`).
    let mut samartha_night = night_time;
    let mut lagna_lord = HOUSE_OWNERS[asc_sign];
    if lagna_lord == 2 {
        lagna_lord = 4;
        samartha_night = !samartha_night;
    }
    let lagna_lord_long = pos.longitude(lagna_lord);
    let samartha = swapped(
        samartha_night,
        (mars, lagna_lord_long, lagna),
        Some((lagna_lord_long, mars, lagna)),
    );
    // 8 Bhratri: Jupiter - Saturn + Lagna (same day/night)
    let bhratri = abc(jupiter, saturn, lagna, lagna);
    // 9 Gaurava: day Sun-Moon+Jupiter, night Moon-Sun+Jupiter
    let gaurava = swapped(night_time, (sun, moon, jupiter), Some((moon, sun, jupiter)));
    // 10 Pithri: Saturn - Sun + Lagna (night swapped)
    let pithri = swapped(night_time, (saturn, sun, lagna), Some((sun, saturn, lagna)));
    // 11 Rajya: alias of pithri in saham.py
    let rajya = pithri;
    // 12 Maathri: Moon - Venus + Lagna (night swapped)
    let maathri = swapped(night_time, (moon, venus, lagna), Some((venus, moon, lagna)));
    // 13 Puthra: Jupiter - Moon + Lagna (night swapped)
    let puthra = swapped(
        night_time,
        (jupiter, moon, lagna),
        Some((moon, jupiter, lagna)),
    );
    // 14 Jeeva: Saturn - Jupiter + Lagna (night swapped)
    let jeeva = swapped(
        night_time,
        (saturn, jupiter, lagna),
        Some((jupiter, saturn, lagna)),
    );
    // 15 Karma: Mars - Mercury + Lagna (night swapped)
    let karma = swapped(
        night_time,
        (mars, mercury, lagna),
        Some((mercury, mars, lagna)),
    );
    // 16 Roga: Lagna - Moon + Lagna, no +30 correction, same both
    let roga = norm360(lagna - moon + lagna);
    // 17 Kali: Jupiter - Mars + Lagna (night swapped)
    let kali = swapped(
        night_time,
        (jupiter, mars, lagna),
        Some((mars, jupiter, lagna)),
    );
    // 18 Sastra: (Jupiter|Saturn) - (Saturn|Jupiter) + Mercury,
    // correction checked against lagna (not Mercury)
    let sastra = if night_time {
        abc(saturn, jupiter, mercury, lagna)
    } else {
        abc(jupiter, saturn, mercury, lagna)
    };
    // 19 Bandhu: Mercury - Moon + Lagna (night swapped)
    let bandhu = swapped(
        night_time,
        (mercury, moon, lagna),
        Some((moon, mercury, lagna)),
    );
    // 20 Mrithyu: 8th house (lagna+210) - Moon + Lagna
    let eighth = lagna + 210.0;
    let mrithyu = abc(eighth, moon, lagna, lagna);
    // 21 Paradesa: 9th house (lagna+240) - 9th lord + Lagna
    let ninth_lord = owner((asc_sign + 8) % 12);
    let paradesa = abc(lagna + 240.0, ninth_lord, lagna, lagna);
    // 22 Artha: 2nd house (lagna+30) - 2nd lord + Lagna
    let second_lord = owner((asc_sign + 1) % 12);
    let artha = abc(lagna + 30.0, second_lord, lagna, lagna);
    // 23 Paradara: Venus - Sun + Lagna (night swapped)
    let paradara = swapped(night_time, (venus, sun, lagna), Some((sun, venus, lagna)));
    // 24 Vanika: Moon - Mercury + Lagna (night swapped)
    let vanika = swapped(
        night_time,
        (moon, mercury, lagna),
        Some((mercury, moon, lagna)),
    );
    // 25 Karyasiddhi: Saturn - Luminary + LordOfLuminarySign,
    // correction checked against lagna. Day luminary Sun, night Moon.
    let (lum, lum_lord) = if night_time {
        (moon, owner(pos.sign(1)))
    } else {
        (sun, owner(pos.sign(0)))
    };
    let karyasiddhi = abc(saturn, lum, lum_lord, lagna);
    // 26 Vivaha: Venus - Saturn + Lagna (night swapped)
    let vivaha = swapped(
        night_time,
        (venus, saturn, lagna),
        Some((saturn, venus, lagna)),
    );
    // 27 Santapa: (Saturn|Moon) - (Moon|Saturn) + 6th house
    // (lagna+150), correction checked against lagna
    let sixth = lagna + 150.0;
    let santapa = if night_time {
        abc(moon, saturn, sixth, lagna)
    } else {
        abc(saturn, moon, sixth, lagna)
    };
    // 28 Sraddha: Venus - Mars + Lagna (night swapped)
    let sraddha = swapped(night_time, (venus, mars, lagna), Some((mars, venus, lagna)));
    // 29 Preethi: Sastra - Punya + Lagna (night swapped)
    let preethi = swapped(
        night_time,
        (sastra, punya, lagna),
        Some((punya, sastra, lagna)),
    );
    // 30 Jadya: Mars - Saturn + Mercury (night swapped; the oracle
    // adds an explicit %360 in the night branch, which norm360
    // subsumes)
    let jadya = swapped(
        night_time,
        (mars, saturn, mercury),
        Some((saturn, mars, mercury)),
    );
    // 31 Vyaapaara: Mars - Saturn + Lagna (same both)
    let vyaapaara = abc(mars, saturn, lagna, lagna);
    // 32 Sathru: Mars - Saturn + Lagna (night swapped)
    let sathru = swapped(
        night_time,
        (mars, saturn, lagna),
        Some((saturn, mars, lagna)),
    );
    // 33 Jalapatna: Cancer 15° (105.0) - Saturn + Lagna (night swapped)
    let jalapatna = swapped(
        night_time,
        (105.0, saturn, lagna),
        Some((saturn, 105.0, lagna)),
    );
    // 34 Bandhana: Punya - Saturn + Lagna (night swapped)
    let bandhana = swapped(
        night_time,
        (punya, saturn, lagna),
        Some((saturn, punya, lagna)),
    );
    // 35 Apamrithyu: 8th house - Mars + Lagna (night swapped)
    let apamrithyu = swapped(
        night_time,
        (eighth, mars, lagna),
        Some((mars, eighth, lagna)),
    );
    // 36 Laabha: 11th house (lagna+300) - 11th lord + Lagna,
    // correction checked against lagna (same both)
    let eleventh_lord = owner((asc_sign + 10) % 12);
    let laabha = abc(lagna + 300.0, eleventh_lord, lagna, lagna);

    let values = [
        punya,
        vidya,
        yasas,
        mitra,
        mahatmaya,
        asha,
        samartha,
        bhratri,
        gaurava,
        pithri,
        rajya,
        maathri,
        puthra,
        jeeva,
        karma,
        roga,
        kali,
        sastra,
        bandhu,
        mrithyu,
        paradesa,
        artha,
        paradara,
        vanika,
        karyasiddhi,
        vivaha,
        santapa,
        sraddha,
        preethi,
        jadya,
        vyaapaara,
        sathru,
        jalapatna,
        bandhana,
        apamrithyu,
        laabha,
    ];
    SAHAM_NAMES
        .iter()
        .copied()
        .zip(values)
        .map(|(n, v)| (n.to_string(), v))
        .collect()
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

    fn get(pos: &ChartPositions, night: bool, name: &str) -> f64 {
        sahams(pos, night)
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
            .expect("saham present")
    }

    #[test]
    fn count_and_punya_karma_present() {
        let pos = delhi_pos();
        let all = sahams(&pos, false);
        assert_eq!(all.len(), 36);
        assert!(all.iter().any(|(n, _)| n == "punya"));
        assert!(all.iter().any(|(n, _)| n == "karma"));
        for (_, v) in &all {
            assert!((0.0..360.0).contains(v), "saham longitude {v} out of range");
        }
    }

    #[test]
    fn punya_day_hand_computed() {
        // Moon-Sun+Lagna = 306.782481-256.889783+355.888558 = 405.781256;
        // lagna not between Sun->Moonarc (98.999 > 49.893) so +30.
        let pos = delhi_pos();
        let v = get(&pos, false, "punya");
        assert!((v - 75.781256).abs() < 1e-6, "punya {v}");
    }

    #[test]
    fn roga_has_no_correction() {
        // Lagna-Moon+Lagna = 2*355.888558-306.782481 = 404.994635 -> 44.994635
        let pos = delhi_pos();
        let v = get(&pos, false, "roga");
        assert!((v - 44.994635).abs() < 1e-6, "roga {v}");
    }

    #[test]
    fn night_swaps_punya() {
        // Night: Sun-Moon+Lagna = 305.995860; between check:
        // a=Sun,b=Moon: (lagna-moon)%360=49.106077 <= (sun-moon)%360=310.107302
        // -> between, no +30.
        let pos = delhi_pos();
        let v = get(&pos, true, "punya");
        assert!((v - 305.995860).abs() < 1e-6, "night punya {v}");
    }
}
