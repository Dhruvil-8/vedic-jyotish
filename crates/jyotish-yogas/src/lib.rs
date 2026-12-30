// SPDX-License-Identifier: AGPL-3.0-or-later
//! Yogas — parity port of PyJHora's yoga surface, reshaped to mirror
//! `app/service.py`.
//!
//! ## What the hosted oracle actually returns (scope note)
//!
//! `service.yogas_block(birth, profile)` returns only
//! `{"yogas_engine_raw": _json_safe(info), "note": ...}` where
//! `info = Horoscope.get_ava_saha_yoga_info_for_chart(jd, place)`
//! (`jhora/horoscope/main.py`). That method does **not** call any
//! `chart/yoga.py` checker: it calls `sphuta.yogi_sphuta` /
//! `sphuta.avayogi_sphuta` (`jhora/horoscope/chart/sphuta.py`),
//! `drik.nakshatra_pada`, and reads `const.nakshathra_lords` /
//! `const._house_owners_list`, then returns a single-entry dict
//! `{yogi_str + ", " + avayogi_str + ", " + sahayogi_str: text_block}`
//! (the text block is what `parity/yoga_vectors.json` records).
//! There is no classical-yoga detection list in the hosted API.
//!
//! ## Primary API: Ava-Saha (exact vs `parity/yoga_vectors.json`)
//!
//! * [`ava_saha_yoga_info`] — structured yogi / sahayogi / avayogi
//!   values computed exactly as the Python method computes them:
//!   `yogi = (Moon + Sun + 93.33333333333333) % 360` would be wrong
//!   only in reading order — the engine sums Moon + Sun (see
//!   `_yoga_sphuta_raw`); `avayogi = (yogi_raw + 186.66666666666666)
//!   % 360`; nakshatra/pada via the 27-fold division of the circle;
//!   nakshatra lord via `const.nakshathra_lords`; sahayogi planet via
//!   `const._house_owners_list[yogi_sign]`. Lagna is not an input to
//!   these formulas.
//! * [`format_ava_saha_text`] — renders the same `<br>`-joined text
//!   block lines as the oracle string (`Yogi Raasi:` /
//!   `Yogi Nakshatram:` / `Yogi planet:` / `Sahayogi planet:` /
//!   `Avayogi Raasi:` / `Avayogi Nakshatram:` / `Avayogi planet:`),
//!   so structured text can be string-compared. Documented deviation:
//!   zodiac/planet glyphs are omitted (the porting
//!   spec makes glyphs optional); wording, DMS rendering (Python
//!   `utils.to_dms(..., is_lat_long='plong')`, including half-even
//!   second rounding), oracle nakshatra spellings and the oracle
//!   `Kethu` spelling are preserved.
//!
//! ## Secondary API: classical detectors (separate, clearly labelled)
//!
//! [`detect_classical_yogas`] ports the checkers of
//! `jhora/horoscope/chart/yoga.py` (the catalogue iterated by
//! `get_yoga_details` over the keys of `lang/yoga_msgs_en.json`)
//! together with [`detect_yogas`] as a compatibility alias. These
//! exceed the current hosted API surface (`yogas_block` never calls
//! them); the default mirrors the `*_from_planet_positions` entry
//! points (graha signs/degrees + lagna sign, plus an optional
//! lagna-position entry `planet == 9` for navamsa-lagna checkers).
//! [`detect_classical_yogas_catalogue`] /
//! [`detect_classical_yogas_with_tithi`] mirror the
//! `*_from_jd_place` catalogue semantics (tithi-dependent
//! benefics), with [`detect_classical_yogas_catalogue_with_maandi`] /
//! [`detect_classical_yogas_with_tithi_and_maandi`] additionally
//! supplying the Maandi longitude for `yuddha_marana_yoga`;
//! [`detect_raja_yogas`] / [`raja_yoga_245`] port the
//! pair-based checkers of `raja_yoga.py` / `raja_yoga_bv_raman.py`
//! as a separate API. Keys needing inputs positions cannot
//! supply (Mandi/Gulika sign, day/night birth) are ported as
//! explicit-input variants (`*_with_maandi`, `*_with_inputs`,
//! plus [`maandi_sign`]/[`gulika_sign`] helpers over a sphuta
//! `BirthCtx`) and listed in
//! [`CLASSICAL_YOGAS_EXPLICIT_INPUT_ONLY`]; the sole
//! never-emitted key is [`CLASSICAL_YOGAS_NEVER_EMITTED`]. No
//! detection is ever fabricated for an omitted checker.

pub mod chart;
pub mod classical;
pub(crate) mod helpers;
pub mod raja;
pub mod yogas_extra;

pub use chart::{ChartPosition, PLANET_NAMES, PLANET_NAMES_ORACLE, SIGN_NAMES};
pub use classical::{
    detect_classical_yogas, detect_classical_yogas_catalogue,
    detect_classical_yogas_catalogue_with_maandi, detect_classical_yogas_with_tithi,
    detect_classical_yogas_with_tithi_and_maandi, DetectedYoga, CLASSICAL_YOGAS_CATALOGUE_EXCLUDED,
    CLASSICAL_YOGAS_EXPLICIT_INPUT_ONLY, CLASSICAL_YOGAS_NEVER_EMITTED, CLASSICAL_YOGAS_PORTED,
};
pub use raja::{detect_raja_yogas, detect_raja_yogas_for_lagna, raja_yoga_245, raja_yoga_pairs};
pub use yogas_extra::{
    dhurmarana_yoga_with_maandi, galakarna_yoga_with_maandi, garuda_yoga_with_inputs, gulika_sign,
    jada_yoga_with_maandi, kapata_yoga_204_with_maandi, kshayaroga_yoga_with_maandi,
    maandi_longitude, maandi_sign, mahabhagya_yoga_with_inputs, sarpaganda_yoga_with_maandi,
    vanchana_chora_bheethi_yoga_with_gulika, yuddha_marana_yoga_with_maandi,
};

use jyotish_core::{nakshatra_pada, sign_of_longitude, NAKSHATRA_NAMES};

use chart::{Chart, NAKSHATRA_NAMES_ORACLE};

/// Offset added to (Sun + Moon) for the yogi sphuta
/// (`sphuta._yoga_sphuta_raw`, `add_yogi_longitude=True`).
pub const YOGI_SPHUTA_OFFSET: f64 = 93.33333333333333;

/// Further offset from the yogi sphuta to the avayogi sphuta
/// (`sphuta.avayogi_sphuta`).
pub const AVAYOGI_SPHUTA_OFFSET: f64 = 186.66666666666666;

/// `const._house_owners_list`: sign lord (planet id) by sign index
/// (0=Aries .. 11=Pisces). The sahayogi planet is the lord of the
/// sign occupied by the yogi sphuta.
pub const SIGN_LORDS: [u8; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// Nakshatra lord (planet id) by nakshatra index 0..=26, from
/// `const.nakshathra_lords = {8:(0,9,18), 5:(1,10,19), 0:(2,11,20),
/// 1:(3,12,21), 2:(4,13,22), 7:(5,14,23), 4:(6,15,24), 6:(7,16,25),
/// 3:(8,17,26)}` (Ketu, Venus, Sun, Moon, Mars, Rahu, Jupiter,
/// Saturn, Mercury repeating) — identical to the engine's flat
/// `nakshatra_lords` list.
pub const NAKSHATRA_LORDS: [u8; 27] = [
    8, 5, 0, 1, 2, 7, 4, 6, 3, 8, 5, 0, 1, 2, 7, 4, 6, 3, 8, 5, 0, 1, 2, 7, 4, 6, 3,
];

/// One sphuta point (yogi or avayogi) with its classifications.
#[derive(Debug, Clone, PartialEq)]
pub struct SphutaPoint {
    /// Absolute longitude, 0..360.
    pub longitude_deg: f64,
    /// Sign index 0..=11 containing the point (`yh` in Python).
    pub sign_idx: usize,
    /// Degree within the sign (`yl` in Python).
    pub degree_in_sign: f64,
    /// Sign name (canonical English, no glyph).
    pub sign_name: &'static str,
    /// Nakshatra index 0..=26 (Python `nakshatra_pada(...)[0] - 1`).
    pub nakshatra_index: usize,
    /// Canonical English nakshatra name (`jyotish_core::NAKSHATRA_NAMES`).
    pub nakshatra_name: &'static str,
    /// Nakshatra name as rendered by the oracle text block
    /// (`utils.NAKSHATRA_LIST`, e.g. `Avittam`, `Makam`, `Visaakam`).
    pub nakshatra_oracle_name: &'static str,
    /// Pada 1..=4.
    pub pada: u8,
    /// Nakshatra lord planet id (0=Sun .. 8=Ketu).
    pub lord_planet: u8,
    /// Canonical name of the nakshatra lord.
    pub lord_name: &'static str,
}

/// Structured equivalent of the single dict `get_ava_saha_yoga_info_for_chart`
/// returns (`{key: text}`); the text rendering is [`format_ava_saha_text`].
#[derive(Debug, Clone, PartialEq)]
pub struct AvaSahaYogaInfo {
    /// Yogi sphuta point (`sphuta.yogi_sphuta`, then nakshatra/lord).
    pub yogi: SphutaPoint,
    /// Sahayogi planet id: lord of the yogi sphuta's sign
    /// (`const._house_owners_list[yogi_sign]`).
    pub sahayogi_planet: u8,
    /// Canonical name of the sahayogi planet.
    pub sahayogi_name: &'static str,
    /// Avayogi sphuta point (`sphuta.avayogi_sphuta`, then nakshatra/lord).
    pub avayogi: SphutaPoint,
}

/// The yogi sphuta longitude: `(Moon + Sun + 93.33333333333333) % 360`.
pub fn yogi_longitude(sun_longitude_deg: f64, moon_longitude_deg: f64) -> f64 {
    (moon_longitude_deg + sun_longitude_deg + YOGI_SPHUTA_OFFSET).rem_euclid(360.0)
}

/// The avayogi sphuta longitude: `(yogi_raw + 186.66666666666666) % 360`,
/// where `yogi_raw` is the (already offset) yogi longitude.
pub fn avayogi_longitude(yogi_longitude_deg: f64) -> f64 {
    (yogi_longitude_deg + AVAYOGI_SPHUTA_OFFSET).rem_euclid(360.0)
}

fn sphuta_point(longitude_deg: f64) -> SphutaPoint {
    let lon = longitude_deg.rem_euclid(360.0);
    let (sign_idx, degree_in_sign) = sign_of_longitude(lon);
    let (nakshatra_index, pada) = nakshatra_pada(lon);
    let lord_planet =
        jyotish_core::exact_dasha::lord_id_of_nak(nakshatra_index as u64) as u8;
    SphutaPoint {
        longitude_deg: lon,
        sign_idx,
        degree_in_sign,
        sign_name: SIGN_NAMES[sign_idx],
        nakshatra_index,
        nakshatra_name: NAKSHATRA_NAMES[nakshatra_index],
        nakshatra_oracle_name: NAKSHATRA_NAMES_ORACLE[nakshatra_index],
        pada,
        lord_planet,
        lord_name: PLANET_NAMES[lord_planet as usize],
    }
}

/// Structured Ava-Saha info from graha positions.
///
/// Mirrors `Horoscope.get_ava_saha_yoga_info_for_chart`'s calculation:
/// only Sun and Moon longitudes enter the formulas, so lagna is not
/// required (the `lagna_sign` parameters of the other entry points
/// exist for the classical detectors). Returns `None` when Sun or
/// Moon is absent (Python would dereference the fixed
/// `planet_positions` indices instead; incomplete inputs are a Rust
/// caller error surfaced as `None`, never a panic).
pub fn ava_saha_yoga_info(positions: &[ChartPosition]) -> Option<AvaSahaYogaInfo> {
    let chart = Chart::from_positions(positions);
    let sun = chart.longitude_of(0)?;
    let moon = chart.longitude_of(1)?;
    let yogi_lon = yogi_longitude(sun, moon);
    let yogi = sphuta_point(yogi_lon);
    let sahayogi_planet = SIGN_LORDS[yogi.sign_idx];
    let avayogi = sphuta_point(avayogi_longitude(yogi_lon));
    Some(AvaSahaYogaInfo {
        yogi,
        sahayogi_planet,
        sahayogi_name: PLANET_NAMES[sahayogi_planet as usize],
        avayogi,
    })
}

/// Python `utils.to_dms(deg, is_lat_long='plong')` string rendering:
/// `D° M’ S"` with seconds rounded half-to-even (Python `round`)
/// and carry into minutes/degrees, as in the oracle.
fn to_dms_plong(degree_in_sign: f64) -> String {
    let d0 = degree_in_sign.trunc();
    let mins = (degree_in_sign - d0) * 60.0;
    let m0 = mins.trunc();
    let ss = (mins - m0) * 60.0;
    let mut d = d0 as i64;
    let mut m = m0 as i64;
    let mut s = ss.round_ties_even() as i64;
    if s == 60 {
        m += 1;
        s = 0;
    }
    if m == 60 {
        d += 1;
        m = 0;
    }
    format!("{d}° {m}’ {s}\"")
}

/// Render the oracle text block (single `<br>`-joined string) for a
/// structured [`AvaSahaYogaInfo`], matching the lines produced by
/// `get_ava_saha_yoga_info_for_chart`:
///
/// `Yogi Raasi:{sign} Longitude:{dms}<br>Yogi Nakshatram:{oracle nak}<br>Yogi planet:{oracle planet}<br>Sahayogi planet:{oracle planet}<br>Avayogi Raasi:{sign} Longitude:{dms}<br>Avayogi Nakshatram:{oracle nak}<br>Avayogi planet:{oracle planet}`
///
/// Documented deviation from the oracle string: zodiac and planet
/// glyphs are omitted (spec: glyphs optional), so oracle
/// glyph-prefixed names render as plain names.
/// Everything else (labels, oracle nakshatra spellings, `Kethu`
/// spelling, DMS incl. `°`/`’` symbols) matches.
pub fn format_ava_saha_text(info: &AvaSahaYogaInfo) -> String {
    format!(
        "Yogi Raasi:{} Longitude:{}<br>Yogi Nakshatram:{}<br>Yogi planet:{}<br>\
         Sahayogi planet:{}<br>Avayogi Raasi:{} Longitude:{}<br>Avayogi Nakshatram:{}<br>\
         Avayogi planet:{}",
        info.yogi.sign_name,
        to_dms_plong(info.yogi.degree_in_sign),
        info.yogi.nakshatra_oracle_name,
        PLANET_NAMES_ORACLE[info.yogi.lord_planet as usize],
        PLANET_NAMES_ORACLE[info.sahayogi_planet as usize],
        info.avayogi.sign_name,
        to_dms_plong(info.avayogi.degree_in_sign),
        info.avayogi.nakshatra_oracle_name,
        PLANET_NAMES_ORACLE[info.avayogi.lord_planet as usize],
    )
}

/// Aggregated yoga output: the Ava-Saha classifications (the hosted
/// API surface) plus the classical detections (secondary surface).
#[derive(Debug, Clone, PartialEq)]
pub struct YogaInfo {
    /// Structured Ava-Saha info (`None` if Sun/Moon absent).
    pub ava_saha: Option<AvaSahaYogaInfo>,
    /// Classical yoga detections ported in this crate (see
    /// [`classical`] module docs for the ported/omitted split).
    pub yogas: Vec<DetectedYoga>,
}

/// Aggregate like the Python method's structured parts: Ava-Saha
/// classifications plus classical detections. `lagna_sign` is the
/// lagna sign index 0..=11 (taken modulo 12); it does not enter the
/// Ava-Saha formulas.
pub fn yoga_info(positions: &[ChartPosition], lagna_sign: usize) -> YogaInfo {
    YogaInfo {
        ava_saha: ava_saha_yoga_info(positions),
        yogas: detect_classical_yogas(positions, lagna_sign),
    }
}

/// Compatibility alias for [`detect_classical_yogas`], keeping the
/// originally specified `detect_yogas(positions, lagna_sign)` entry
/// point. Prefer the explicit name in new code.
pub fn detect_yogas(positions: &[ChartPosition], lagna_sign: usize) -> Vec<DetectedYoga> {
    detect_classical_yogas(positions, lagna_sign)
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

    /// Delhi-1990 sample positions (`parity/yoga_vectors.json`):
    /// Sun Sg 16.889783, Moon Aq 6.782481, Mars Sc 16.144113,
    /// Mercury Cp 2.007354, Jupiter Ge 11.452499, Venus Cp 12.52693,
    /// Saturn Sg 21.919973, Rahu Cp 24.725163, Ketu Cn 24.725163;
    /// lagna Pi 25.888558 (sign 11).
    fn delhi() -> Vec<ChartPosition> {
        vec![
            pos(0, 8, 16.889783),
            pos(1, 10, 6.782481),
            pos(2, 7, 16.144113),
            pos(3, 9, 2.007354),
            pos(4, 2, 11.452499),
            pos(5, 9, 12.52693),
            pos(6, 8, 21.919973),
            pos(7, 9, 24.725163),
            pos(8, 3, 24.725163),
        ]
    }

    /// Mumbai-2000 sample (`parity/yoga_vectors.json`).
    fn mumbai() -> Vec<ChartPosition> {
        vec![
            pos(0, 10, 16.627291),
            pos(1, 8, 14.876156),
            pos(2, 11, 19.578535),
            pos(3, 10, 18.373663),
            pos(4, 0, 8.778791),
            pos(5, 9, 20.4453),
            pos(6, 0, 18.536862),
            pos(7, 3, 8.04658),
            pos(8, 9, 8.04658),
        ]
    }

    /// Sydney-2025 sample (`parity/yoga_vectors.json`).
    fn sydney() -> Vec<ChartPosition> {
        vec![
            pos(0, 8, 15.66276),
            pos(1, 1, 2.387909),
            pos(2, 8, 17.958305),
            pos(3, 8, 3.410451),
            pos(4, 2, 27.220843),
            pos(5, 8, 14.145192),
            pos(6, 11, 1.909565),
            pos(7, 10, 17.984787),
            pos(8, 4, 17.984787),
        ]
    }

    fn assert_point(
        point: &SphutaPoint,
        longitude: f64,
        sign_idx: usize,
        degree_in_sign: f64,
        nakshatra_index: usize,
        lord_planet: u8,
    ) {
        assert!(
            (point.longitude_deg - longitude).abs() < 1e-4,
            "longitude {} vs {longitude}",
            point.longitude_deg
        );
        assert_eq!(point.sign_idx, sign_idx);
        assert!((point.degree_in_sign - degree_in_sign).abs() < 1e-4);
        assert_eq!(point.nakshatra_index, nakshatra_index);
        assert_eq!(point.lord_planet, lord_planet);
    }

    #[test]
    fn nakshatra_lord_table_and_sphuta_match_exact_core() {
        for nak in 0..27usize {
            let exact = jyotish_core::exact_dasha::lord_id_of_nak(nak as u64) as u8;
            assert_eq!(NAKSHATRA_LORDS[nak], exact, "nak {nak}");
            let lon = (nak as f64 + 0.5) * (360.0 / 27.0);
            let point = sphuta_point(lon);
            assert_eq!(point.nakshatra_index, nak);
            assert_eq!(point.lord_planet, exact, "sphuta nak {nak}");
        }
    }

    #[test]
    fn delhi_ava_saha_matches_yoga_vectors() {
        // Oracle (`yogas_block`/`get_ava_saha_yoga_info_for_chart`):
        // Yogi Capricorn 27°0'20" Avittam(Dhanishta) Mars;
        // Sahayogi Saturn; Avayogi Leo 3°40'20" Makam(Magha) Kethu.
        let info = ava_saha_yoga_info(&delhi()).expect("sun+moon present");
        assert_point(&info.yogi, 297.0055973333, 9, 27.0055973333, 22, 2);
        assert_eq!(info.yogi.sign_name, "Capricorn");
        assert_eq!(info.yogi.nakshatra_name, "Dhanishta");
        assert_eq!(info.yogi.nakshatra_oracle_name, "Avittam");
        assert_eq!(info.yogi.lord_name, "Mars");
        assert_eq!(info.sahayogi_planet, 6);
        assert_eq!(info.sahayogi_name, "Saturn");
        assert_point(&info.avayogi, 123.672264, 4, 3.672264, 9, 8);
        assert_eq!(info.avayogi.sign_name, "Leo");
        assert_eq!(info.avayogi.nakshatra_name, "Magha");
        assert_eq!(info.avayogi.nakshatra_oracle_name, "Makam");
        assert_eq!(info.avayogi.lord_name, "Ketu");
    }

    #[test]
    fn mumbai_ava_saha_matches_yoga_vectors() {
        // Oracle: Yogi Aquarius 4°50'12" Avittam Mars;
        // Sahayogi Saturn; Avayogi Leo 11°30'12" Makam Kethu.
        let info = ava_saha_yoga_info(&mumbai()).expect("sun+moon present");
        assert_point(&info.yogi, 304.8367803333, 10, 4.8367803333, 22, 2);
        assert_eq!(info.yogi.sign_name, "Aquarius");
        assert_eq!(info.sahayogi_planet, 6);
        assert_eq!(info.sahayogi_name, "Saturn");
        assert_point(&info.avayogi, 131.503447, 4, 11.503447, 9, 8);
        assert_eq!(info.avayogi.sign_name, "Leo");
        assert_eq!(info.avayogi.lord_name, "Ketu");
    }

    #[test]
    fn sydney_ava_saha_matches_yoga_vectors() {
        // Oracle: Yogi Aries 21°23'2" Bharani Venus;
        // Sahayogi Mars; Avayogi Libra 28°3'2" Visaakam(Vishakha) Jupiter.
        let info = ava_saha_yoga_info(&sydney()).expect("sun+moon present");
        assert_point(&info.yogi, 21.3840023333, 0, 21.3840023333, 1, 5);
        assert_eq!(info.yogi.sign_name, "Aries");
        assert_eq!(info.yogi.nakshatra_name, "Bharani");
        assert_eq!(info.yogi.lord_name, "Venus");
        assert_eq!(info.sahayogi_planet, 2);
        assert_eq!(info.sahayogi_name, "Mars");
        assert_point(&info.avayogi, 208.050669, 6, 28.050669, 15, 4);
        assert_eq!(info.avayogi.sign_name, "Libra");
        assert_eq!(info.avayogi.nakshatra_name, "Vishakha");
        assert_eq!(info.avayogi.nakshatra_oracle_name, "Visaakam");
        assert_eq!(info.avayogi.lord_name, "Jupiter");
    }

    #[test]
    fn formatted_text_matches_oracle_block_without_glyphs() {
        // Oracle Delhi string (glyphs stripped per documented deviation):
        // "Yogi Raasi:Capricorn Longitude:27° 0’ 20\"<br>Yogi Nakshatram:Avittam<br>
        //  Yogi planet:Mars<br>Sahayogi planet:Saturn<br>Avayogi Raasi:Leo
        //  Longitude:3° 40’ 20\"<br>Avayogi Nakshatram:Makam<br>Avayogi planet:Kethu"
        let info = ava_saha_yoga_info(&delhi()).unwrap();
        assert_eq!(
            format_ava_saha_text(&info),
            "Yogi Raasi:Capricorn Longitude:27° 0’ 20\"<br>Yogi Nakshatram:Avittam<br>\
             Yogi planet:Mars<br>Sahayogi planet:Saturn<br>Avayogi Raasi:Leo \
             Longitude:3° 40’ 20\"<br>Avayogi Nakshatram:Makam<br>Avayogi planet:Kethu"
        );
    }

    #[test]
    fn empty_and_partial_positions_do_not_panic() {
        assert!(ava_saha_yoga_info(&[]).is_none());
        assert!(ava_saha_yoga_info(&[pos(0, 8, 16.889783)]).is_none());
        let info = yoga_info(&[], 11);
        assert!(info.ava_saha.is_none());
        assert!(info.yogas.is_empty());
        assert!(detect_yogas(&[], 0).is_empty());
    }

    #[test]
    fn classical_delhi_detects_oracle_subset() {
        // Python oracle (read-only run, `yoga.get_yoga_details` D1 and
        // each `*_from_planet_positions`): among the checkers ported in
        // this crate, Delhi-1990 triggers exactly
        // [vesi_yoga, vosi_yoga, ubhayachara_yoga, anaphaa_yoga, paasa_yoga].
        let names: Vec<String> = detect_classical_yogas(&delhi(), 11)
            .into_iter()
            .map(|y| y.name)
            .collect();
        for expected in [
            "vesi_yoga",
            "vosi_yoga",
            "ubhayachara_yoga",
            "anaphaa_yoga",
            "paasa_yoga",
        ] {
            assert!(
                names.iter().any(|n| n == expected),
                "missing {expected}: {names:?}"
            );
        }
    }

    fn with_lagna(
        mut positions: Vec<ChartPosition>,
        lagna_sign: usize,
        lagna_deg: f64,
    ) -> Vec<ChartPosition> {
        positions.push(ChartPosition {
            planet: 9,
            sign_idx: lagna_sign,
            degree: lagna_deg,
        });
        positions
    }

    fn catalogue_names(positions: &[ChartPosition], lagna: usize) -> Vec<String> {
        let mut v: Vec<String> = detect_classical_yogas_catalogue(positions, lagna)
            .into_iter()
            .map(|y| y.name)
            .collect();
        v.sort();
        v
    }

    #[test]
    fn catalogue_delhi_matches_oracle() {
        // Oracle `yoga.get_yoga_details` D1 hit list for Delhi-1990
        // (26 keys; all catalogue-emittable):
        // anapathya_yoga, anaphaa_yoga, apakeerthi_yoga, aputhra_yoga,
        // bandhu_pujya_yoga_194, bandhubhisthyaktha_yoga,
        // bhaga_chumbana_yoga, bhratruvriddhi_yoga, buddhimaturya_yoga,
        // dharidhra_yoga, dharidhra_yoga_149, kahala_yoga,
        // krisanga_yoga_112, matrunasa_yoga_198, nishkapata_yoga_205,
        // nishkapata_yoga_206, paasa_yoga, rogagrastha_yoga,
        // sada_sanchara_yoga, sareera_soukhya_yoga, satkalatra_yoga,
        // ubhayachara_yoga, vahana_yoga_209, vesi_yoga, vosi_yoga,
        // vrana_yoga.
        let positions = with_lagna(delhi(), 11, 25.888558);
        let got = catalogue_names(&positions, 11);
        let expected: Vec<String> = [
            "anapathya_yoga",
            "anaphaa_yoga",
            "apakeerthi_yoga",
            "aputhra_yoga",
            "bandhu_pujya_yoga_194",
            "bandhubhisthyaktha_yoga",
            "bhaga_chumbana_yoga",
            "bhratruvriddhi_yoga",
            "buddhimaturya_yoga",
            "dharidhra_yoga",
            "dharidhra_yoga_149",
            "kahala_yoga",
            "krisanga_yoga_112",
            "matrunasa_yoga_198",
            "nishkapata_yoga_205",
            "nishkapata_yoga_206",
            "paasa_yoga",
            "rogagrastha_yoga",
            "sada_sanchara_yoga",
            "sareera_soukhya_yoga",
            "satkalatra_yoga",
            "ubhayachara_yoga",
            "vahana_yoga_209",
            "vesi_yoga",
            "vosi_yoga",
            "vrana_yoga",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(got, expected);
    }

    #[test]
    fn catalogue_mumbai_matches_oracle_minus_excluded() {
        // Oracle Mumbai-2000: 40 hits; vanchana_chora_bheethi_yoga is
        // catalogue-excluded here (Gulika sign), leaving 39.
        let positions = with_lagna(mumbai(), 7, 0.706787);
        let got = catalogue_names(&positions, 7);
        for expected in [
            "anapathya_yoga",
            "anthya_vayasi_dhana_yoga",
            "aputhra_yoga",
            "bahu_puthra_yoga_221",
            "bahu_sthree_yoga",
            "bandhu_pujya_yoga_194",
            "bandhubhisthyaktha_yoga",
            "bharyasahavyabhichara_yoga",
            "bheri_yoga",
            "bhratruvriddhi_yoga",
            "buddhimaturya_yoga",
            "dharidhra_yoga",
            "dharidhra_yoga_149",
            "dharidhra_yoga_151",
            "durmukha_yoga",
            "hara_yoga",
            "harihara_brahma_yoga",
            "kaahala_yoga",
            "kaalanirdesat_puthranaasa_yoga_230",
            "kapata_yoga_202",
            "khalwata_yoga",
            "krisanga_yoga_112",
            "mathibhramana_yoga_variation",
            "matru_sneha_yoga",
            "matrumooladdhana_yoga",
            "matrunasa_yoga_198",
            "nipuna_yoga",
            "paasa_yoga",
            "parakrama_yoga",
            "rajabhrashta_yoga",
            "sada_sanchara_yoga",
            "sraddhannabhuktha_yoga",
            "sunaphaa_yoga",
            "swaveeryaddhana_yoga",
            "ubhayachara_yoga",
            "vasumathi_yoga",
            "vesi_yoga",
            "vosi_yoga",
        ] {
            assert!(got.contains(&expected.to_string()), "missing {expected}");
        }
        assert_eq!(got.len(), 39, "unexpected extras: {got:?}");
        assert!(!got.contains(&"vanchana_chora_bheethi_yoga".to_string()));
    }

    #[test]
    fn catalogue_sydney_matches_oracle_minus_excluded() {
        // Oracle Sydney-2025: 39 hits; minus vanchana (excluded) = 38.
        let positions = with_lagna(sydney(), 1, 27.292245);
        let got = catalogue_names(&positions, 1);
        for expected in [
            "anapathya_yoga",
            "annadana_yoga",
            "anthya_vayasi_dhana_yoga",
            "aputhra_yoga",
            "bahu_sthree_yoga",
            "bandhu_pujya_yoga_194",
            "bandhubhisthyaktha_yoga",
            "bharyasahavyabhichara_yoga",
            "bheri_yoga",
            "bhratruvriddhi_yoga",
            "buddhi_jada_yoga",
            "dehasthoulya_yoga_116",
            "dharidhra_yoga",
            "dharidhra_yoga_147",
            "dharidhra_yoga_148",
            "dharidhra_yoga_149",
            "dharidhra_yoga_153",
            "guru_mangala_yoga",
            "kaahala_yoga",
            "kaalanirdesat_puthranaasa_yoga_230",
            "kalaanidhi_yoga",
            "kalanidhi_yoga",
            "kapata_yoga_202",
            "kedaara_yoga",
            "kedara_yoga",
            "krisanga_yoga_112",
            "mathibhramana_yoga_variation",
            "matrunasa_yoga_199",
            "nipuna_yoga",
            "sankha_yoga",
            "satkalatra_yoga",
            "subha_yoga",
            "sumukha_yoga",
            "sunaphaa_yoga",
            "swaveeryaddhana_yoga",
            "yuddha_praveena_yoga",
        ] {
            assert!(got.contains(&expected.to_string()), "missing {expected}");
        }
        assert_eq!(got.len(), 38, "unexpected extras: {got:?}");
    }

    #[test]
    fn with_tithi_matches_derived_catalogue() {
        // Delhi tithi is 5 by both drik.tithi and Sun/Moon derivation.
        let positions = with_lagna(delhi(), 11, 25.888558);
        let a: Vec<String> = detect_classical_yogas_with_tithi(&positions, 11, 5)
            .iter()
            .map(|y| y.name.clone())
            .collect();
        let b: Vec<String> = detect_classical_yogas_catalogue(&positions, 11)
            .iter()
            .map(|y| y.name.clone())
            .collect();
        assert_eq!(a, b);
        // Normalisation: 35 -> 5.
        let c: Vec<String> = detect_classical_yogas_with_tithi(&positions, 11, 35)
            .iter()
            .map(|y| y.name.clone())
            .collect();
        assert_eq!(a, c);
    }

    #[test]
    fn raja_pairs_and_yogas_match_oracle() {
        // Oracle (raja_yoga.get_raja_yoga_details / pairs):
        // Delhi: pairs [], hits [].
        // Mumbai: pairs [(4,6),(5,8)], hits {dharma_karmadhipati,
        // neecha_bhanga}. Sydney: pairs [(0,3),(0,5),(2,3),(2,5),(3,5)],
        // hits [].
        let delhi_p = with_lagna(delhi(), 11, 25.888558);
        assert!(raja_yoga_pairs(&delhi_p, 11).is_empty());
        assert!(detect_raja_yogas(&delhi_p, 11).is_empty());
        assert_eq!(raja_yoga_245(&delhi_p, 11), (false, Vec::<String>::new()));

        let mumbai_p = with_lagna(mumbai(), 7, 0.706787);
        assert_eq!(raja_yoga_pairs(&mumbai_p, 7), vec![(4, 6), (5, 8)]);
        let names: Vec<String> = detect_raja_yogas(&mumbai_p, 7)
            .into_iter()
            .map(|y| y.name)
            .collect();
        assert_eq!(
            names,
            vec![
                "dharma_karmadhipati_raja_yoga".to_string(),
                "neecha_bhanga_raja_yoga".to_string()
            ]
        );
        assert!(!raja_yoga_245(&mumbai_p, 7).0);

        let sydney_p = with_lagna(sydney(), 1, 27.292245);
        assert_eq!(
            raja_yoga_pairs(&sydney_p, 1),
            vec![(0, 3), (0, 5), (2, 3), (2, 5), (3, 5)]
        );
        assert!(detect_raja_yogas(&sydney_p, 1).is_empty());
    }

    /// Chart with lagna 0 and all nine grahas at `(signs[i], degs[i])`.
    fn chart(lagna: usize, signs: [usize; 9], degs: [f64; 9]) -> Vec<ChartPosition> {
        let mut v: Vec<ChartPosition> = (0..9).map(|i| pos(i as u8, signs[i], degs[i])).collect();
        v.push(pos(9, lagna, 10.0));
        v
    }

    #[test]
    fn explicit_input_variants_match_oracle_spots() {
        // Oracle: Python 3.11 direct *(_calculation|_from_planet_positions)
        // calls on these exact fabricated charts (read-only spot run).
        let nat_mal = [0u8, 2, 6, 7, 8];

        // sarpaganda: Rahu in the 2nd joined by Maandi; Maandi sign 0
        // is falsy in Python's guard.
        let sarp = |rahu_sign: usize| {
            let mut s = [0usize; 9];
            s[7] = rahu_sign;
            chart(0, s, [10.0; 9])
        };
        assert!(sarpaganda_yoga_with_maandi(&sarp(1), 0, Some(1)));
        assert!(!sarpaganda_yoga_with_maandi(&sarp(1), 0, Some(2)));
        // Pisces lagna, Rahu in Aries (the 2nd), Maandi sign 0 -> False.
        assert!(!sarpaganda_yoga_with_maandi(&sarp(0), 11, Some(0)));

        // galakarna: Mars in the 3rd with a cruel shashtiamsa; Maandi
        // required (None -> absent).
        let galak = |mars_deg: f64| {
            let mut s = [0usize; 9];
            s[2] = 2;
            let mut d = [10.0; 9];
            d[2] = mars_deg;
            chart(0, s, d)
        };
        assert!(galakarna_yoga_with_maandi(&galak(29.7), 0, Some(5)));
        assert!(!galakarna_yoga_with_maandi(&galak(29.7), 0, None));
        assert!(!galakarna_yoga_with_maandi(&galak(5.0), 0, Some(5)));

        // kshayaroga: Rahu 6th, Maandi kendra, lagna lord 8th; the
        // variation (Rahu 8th) when skip_other_variations = false.
        let kshaya = |rahu_sign: usize| {
            let mut s = [0usize; 9];
            s[7] = rahu_sign;
            s[2] = 7;
            chart(0, s, [10.0; 9])
        };
        assert!(kshayaroga_yoga_with_maandi(&kshaya(5), 0, Some(0), true));
        assert!(!kshayaroga_yoga_with_maandi(&kshaya(5), 0, Some(1), true));
        assert!(kshayaroga_yoga_with_maandi(&kshaya(7), 0, Some(0), false));

        // kapata 204: 4th lord (Moon) joins Saturn + Maandi + Rahu,
        // aspected by malefic Mars.
        let mut k = [0usize; 9];
        k[1] = 1;
        k[6] = 1;
        k[7] = 1;
        k[2] = 7;
        let kap = chart(0, k, [10.0; 9]);
        assert!(kapata_yoga_204_with_maandi(&kap, 0, Some(1), &nat_mal));
        assert!(!kapata_yoga_204_with_maandi(&kap, 0, Some(2), &nat_mal));
        assert!(!kapata_yoga_204_with_maandi(&kap, 0, None, &nat_mal));

        // vanchana: malefic in lagna + Gulika in a trine (clean
        // spread chart); negative has only Mars in the 7th.
        let vanch_pos = chart(0, [0, 4, 5, 9, 11, 6, 2, 8, 2], [10.0; 9]);
        assert!(vanchana_chora_bheethi_yoga_with_gulika(
            &vanch_pos, 0, 0, &nat_mal
        ));
        let mut neg = [0usize; 9];
        neg[2] = 6;
        assert!(!vanchana_chora_bheethi_yoga_with_gulika(
            &chart(0, neg, [10.0; 9]),
            0,
            1,
            &nat_mal
        ));

        // jada: 2nd lord (Venus) in the 10th with malefic Mars, or
        // Sun + Maandi in the 2nd.
        let ja = chart(0, [0, 0, 9, 0, 0, 9, 0, 0, 0], [10.0; 9]);
        assert!(jada_yoga_with_maandi(&ja, 0, Some(3), &nat_mal));
        let mut jb = [0usize; 9];
        jb[0] = 1;
        let jb = chart(0, jb, [10.0; 9]);
        assert!(jada_yoga_with_maandi(&jb, 0, Some(1), &nat_mal));
        assert!(!jada_yoga_with_maandi(&jb, 0, Some(2), &nat_mal));

        // dhurmarana: Moon in a dusthana aspected by lagna lord,
        // joined by Saturn / Maandi.
        let dh = |moon: usize, saturn: usize, mars: usize| {
            chart(0, [0, moon, mars, 0, 0, 0, saturn, 0, 0], [10.0; 9])
        };
        assert!(dhurmarana_yoga_with_maandi(&dh(5, 5, 2), 0, Some(9)));
        assert!(dhurmarana_yoga_with_maandi(&dh(5, 0, 2), 0, Some(5)));
        assert!(!dhurmarana_yoga_with_maandi(&dh(5, 0, 2), 0, Some(9)));

        // mahabhagya: gender + daytime + sign parity combinations.
        let male = chart(0, [2, 4, 0, 0, 0, 0, 0, 0, 0], [10.0; 9]);
        assert!(mahabhagya_yoga_with_inputs(&male, 0, 0, true));
        assert!(!mahabhagya_yoga_with_inputs(&male, 0, 1, false));
        let female = chart(1, [3, 5, 0, 0, 0, 0, 0, 0, 0], [10.0; 9]);
        assert!(mahabhagya_yoga_with_inputs(&female, 1, 1, false));
        assert!(!mahabhagya_yoga_with_inputs(&female, 1, 0, true));
    }

    #[test]
    fn raja_bhanga_298_absolute_gate_matches_python() {
        // Python oracle (direct _raja_bhanga_yoga_298_calculation calls):
        // lagna Leo, Saturn Aquarius, Jupiter Leo (aspecting Saturn)
        // -> present. The exaltation gate reads the ABSOLUTE sign
        // (Saturn in Aquarius, own-sign strength 5 >= 4); a relative-
        // house reading (Libra strength 4) coincides here, so the
        // Saturn-in-Taurus control below discriminates: Jupiter in
        // Virgo aspects Saturn, but absolute Taurus strength is 3
        // (relative Capricorn would be 5) and Python is absent.
        let mk = |sat_sign: usize, jup_sign: usize| {
            vec![
                pos(9, 4, 10.0),
                pos(0, 0, 10.0),
                pos(1, 0, 10.0),
                pos(2, 0, 10.0),
                pos(3, 0, 10.0),
                pos(4, jup_sign, 10.0),
                pos(5, 0, 10.0),
                pos(6, sat_sign, 10.0),
                pos(7, 0, 10.0),
                pos(8, 0, 10.0),
            ]
        };
        let has = |positions: &[ChartPosition]| {
            detect_classical_yogas(positions, 4)
                .iter()
                .any(|y| y.name == "raja_bhanga_yoga_298")
        };
        assert!(has(&mk(10, 4)), "Saturn Aquarius + Jupiter aspect");
        assert!(
            !has(&mk(1, 5)),
            "Saturn Taurus must fail the absolute-sign gate (Python False)"
        );
    }

    #[test]
    fn garuda_explicit_inputs_match_oracle() {
        // Random chart verified True in Python
        // (_garuda_yoga_calculation with shukla+daytime).
        let positions = vec![
            pos(9, 9, 7.6378),
            pos(0, 5, 23.7763),
            pos(1, 11, 19.4957),
            pos(2, 8, 0.8673),
            pos(3, 7, 23.2012),
            pos(4, 3, 19.4043),
            pos(5, 2, 3.3849),
            pos(6, 7, 25.9665),
            pos(7, 6, 16.2584),
            pos(8, 9, 7.455),
        ];
        assert!(garuda_yoga_with_inputs(
            &positions,
            9,
            Some(7.6378),
            true,
            true
        ));
        assert!(!garuda_yoga_with_inputs(
            &positions,
            9,
            Some(7.6378),
            true,
            false
        ));
        assert!(!garuda_yoga_with_inputs(
            &positions,
            9,
            Some(7.6378),
            false,
            true
        ));
        // Delhi is False in Python for shukla+daytime.
        assert!(!garuda_yoga_with_inputs(
            &delhi(),
            11,
            Some(25.888558),
            true,
            true
        ));
    }

    #[test]
    fn guhyaroga_flips_with_d9_vs_d1_mercury_benefic_status() {
        // Chart A (shukla tithi 5, derived from Sun Aquarius 19 /
        // Moon Aries 11): Mercury in Pisces 1 is D1-malefic (with
        // Saturn in Pisces), but D9-Cancer with Moon (D9) where it
        // becomes D9-benefic. Old D1-malefics code emitted
        // guhyaroga via Mercury joining Moon in D9 Cancer; Python
        // D9 benefics/malefics (yoga.py:12499-12506) does not.
        // (Degrees avoid exact 3°20' navamsa boundaries.)
        let chart_a = chart(
            0,
            [10, 0, 5, 11, 1, 2, 11, 6, 7],
            [19.0, 11.0, 12.0, 1.0, 12.0, 12.0, 5.0, 12.0, 12.0],
        );
        let has_a = detect_classical_yogas_with_tithi(&chart_a, 0, 5)
            .iter()
            .any(|y| y.name == "guhyaroga_yoga");
        assert!(!has_a, "D9-benefic Mercury must not trigger guhyaroga");
        assert!(!detect_classical_yogas_catalogue(&chart_a, 0)
            .iter()
            .any(|y| y.name == "guhyaroga_yoga"));

        // Chart B (krishna tithi 20, derived from Sun Leo 19 / Moon
        // Aries 11): Mercury in Pisces 1 is D1-benefic (with Jupiter
        // in Pisces), but D9-Cancer with malefic-waning Moon makes it
        // D9-malefic -> guhyaroga present. Old D1-malefics code missed it.
        let chart_b = chart(
            0,
            [4, 0, 5, 11, 11, 2, 10, 6, 7],
            [19.0, 11.0, 12.0, 1.0, 12.0, 12.0, 5.0, 12.0, 12.0],
        );
        let has_b = detect_classical_yogas_with_tithi(&chart_b, 0, 20)
            .iter()
            .any(|y| y.name == "guhyaroga_yoga");
        assert!(
            has_b,
            "D9-malefic Mercury with Moon in D9 Cancer must trigger"
        );
        assert!(detect_classical_yogas_catalogue(&chart_b, 0)
            .iter()
            .any(|y| y.name == "guhyaroga_yoga"));
    }

    #[test]
    fn yuddha_marana_maandi_branch_and_catalogue_wiring() {
        // Aries lagna; Mars (sign 4 Leo, the 5th) conjoins 3rd lord
        // Mercury (also Leo 20). Saturn is Capricorn 0: its D3 is
        // Capricorn, its drekkana lord is Saturn, not in a Mars
        // rasi/navamsa and not aspected by Mars, so the drekkana
        // variation is false. Neither Saturn nor Rahu is in Mars's
        // sign, so only the Maandi branch can fire.
        let positions = chart(
            0,
            [0, 1, 4, 4, 3, 6, 9, 10, 11],
            [10.0, 10.0, 10.0, 20.0, 10.0, 10.0, 0.0, 10.0, 10.0],
        );
        assert!(!yuddha_marana_yoga_with_maandi(&positions, 0, None));
        assert!(!yuddha_marana_yoga_with_maandi(
            &positions,
            0,
            Some(150.5) // Virgo 0.5: wrong sign (not Mars's Leo)
        ));
        assert!(!yuddha_marana_yoga_with_maandi(
            &positions,
            0,
            Some(121.0) // Leo 1.0: shashtiamsa ruler 57, not cruel
        ));
        assert!(yuddha_marana_yoga_with_maandi(
            &positions,
            0,
            Some(120.5) // Leo 0.5: cruel ruler 58, same sign as Mars
        ));

        let has_yuddha = |ys: Vec<DetectedYoga>| ys.iter().any(|y| y.name == "yuddha_marana_yoga");
        assert!(!has_yuddha(detect_classical_yogas_with_tithi(
            &positions, 0, 5
        )));
        assert!(!has_yuddha(detect_classical_yogas_catalogue(&positions, 0)));
        assert!(!has_yuddha(detect_classical_yogas_catalogue_with_maandi(
            &positions, 0, None
        )));
        assert!(!has_yuddha(detect_classical_yogas_catalogue_with_maandi(
            &positions,
            0,
            Some(121.0)
        )));
        assert!(has_yuddha(detect_classical_yogas_catalogue_with_maandi(
            &positions,
            0,
            Some(120.5)
        )));
        assert!(has_yuddha(detect_classical_yogas_with_tithi_and_maandi(
            &positions,
            0,
            5,
            Some(120.5)
        )));
    }
}
