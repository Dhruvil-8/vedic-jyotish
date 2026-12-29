// SPDX-License-Identifier: AGPL-3.0-or-later
//! Classical yoga detectors — secondary API, ported from
//! `jhora/horoscope/chart/yoga.py` (`*_from_planet_positions` entry
//! points, which the catalogue driver `get_yoga_details` reaches via
//! the `*_from_jd_place` wrappers over `lang/yoga_msgs_en.json` keys).
//!
//! These detectors are **not** part of the hosted service output:
//! `app/service.py:yogas_block` only returns the Ava-Saha block (see
//! the crate-level docs). They are provided as a separate, clearly
//! labelled surface mirroring the Python checkers that depend only
//! on graha signs + lagna sign. House offsets below use the engine's
//! 0-based convention (`const.HOUSE_1 = 0` .. `HOUSE_12 = 11`), so
//! "2nd from X" is `(sign(X) + 1) % 12`, kendras from lagna are
//! offsets `{0, 3, 6, 9}`, etc.
//!
//! Coverage (see [`CLASSICAL_YOGAS_PORTED`], 278 of 284 catalogue
//! keys in `yoga_msgs_en.json` order): this module ports the first
//! segment (vesi .. parvata) and `yogas_extra` ports the remainder
//! (gaja_kesari .. raja_bhanga_299), including strength-table,
//! graha/raasi-drishti, combustion, navamsa, shashtiamsa and
//! vaiseshikamsa helpers (`helpers` module), the numbered
//! jd-only variants (their `_calculation` bodies take precomputed
//! positions), and the pair-based raja checkers (`raja` module).
//! Two modes share the implementations: planet-positions mode
//! (`detect_classical_yogas`, chart benefic semantics) and
//! catalogue mode (`detect_classical_yogas_catalogue` /
//! `detect_classical_yogas_with_tithi`, `*_from_jd_place` semantics
//! with tithi-derived benefic/malefic sets; see `yogas_extra`).
//!
//! Never emitted (never fabricated): the six keys in
//! [`CLASSICAL_YOGAS_NEVER_EMITTED`] (Mandi/Gulika-sign or
//! day/night inputs; the yukthi_155 jd-wrapper defect), plus
//! [`CLASSICAL_YOGAS_CATALOGUE_EXCLUDED`] in catalogue mode only.
//!
//! Python quirks preserved for parity: vesi/vosi count the lagna
//! token as an occupant of the target house (sunaphaa/anaphaa filter
//! it out); maalaa/sarpa require exactly 3 (not 4) occupied kendras;
//! adhi always demands *all* natural benefics (Jupiter, Venus, plus
//! Mercury when benefic) in 6/7/8 from Moon; the distinct-sign yogas
//! count only Sun..Saturn. Incomplete input (missing grahas) makes
//! the affected checker false instead of raising, as Python's
//! `KeyError` would be swallowed by the catalogue driver. One
//! deliberate divergence: Python's `adhi_yoga`/`maalaa_yoga` mutate
//! the global `const.natural_benefics` list in place (`+= [Mercury]`
//! when Mercury is benefic), so repeated in-process catalogue calls
//! are order-dependent (later vajra/yava/adhi checks then also see
//! Mercury as a benefic). This crate is stateless and mirrors the
//! fresh-call semantics (`natural_benefics = [Jupiter, Venus]`, plus
//! Mercury when benefic for adhi/maalaa/amala/parvata), verified
//! against `*_from_planet_positions` with the global reset per call
//! on the Delhi/Mumbai/Sydney samples plus 64 synthetic charts.
//!
//! `DetectedYoga.planets` is a Rust-side annotation (Python checkers
//! return bare booleans): the principal grahas involved in the
//! detection, e.g. `[Sun]` plus occupants for vesi.

use std::collections::BTreeSet;

use crate::chart::{names_of, Chart, ChartPosition};

/// A detected classical yoga: catalogue key (`yoga_msgs_en.json`
/// function name, e.g. `vesi_yoga`) plus the involved graha names.
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedYoga {
    pub name: String,
    pub planets: Vec<String>,
}

/// Catalogue keys with functional ports in this crate, in
/// `yoga_msgs_en.json` order (283 of 284 keys). The automatic
/// detectors emit all of these except the
/// [`CLASSICAL_YOGAS_EXPLICIT_INPUT_ONLY`] keys, which are
/// exposed as explicit-input variants instead (see
/// [`CLASSICAL_YOGAS_NEVER_EMITTED`] for the one remaining key).
pub const CLASSICAL_YOGAS_PORTED: &[&str] = &[
    "vesi_yoga",
    "vosi_yoga",
    "ubhayachara_yoga",
    "nipuna_yoga",
    "sunaphaa_yoga",
    "anaphaa_yoga",
    "duradhara_yoga",
    "kemadruma_yoga",
    "chandra_mangala_yoga",
    "adhi_yoga",
    "ruchaka_yoga",
    "bhadra_yoga",
    "sasa_yoga",
    "maalavya_yoga",
    "hamsa_yoga",
    "rajju_yoga",
    "musala_yoga",
    "nala_yoga",
    "srik_yoga",
    "maalaa_yoga",
    "sarpa_yoga",
    "gadaa_yoga",
    "sakata_yoga",
    "vihanga_yoga",
    "sringaataka_yoga",
    "hala_yoga",
    "vajra_yoga",
    "yava_yoga",
    "kamala_yoga",
    "vaapi_yoga",
    "yoopa_yoga",
    "sara_yoga",
    "ishu_yoga",
    "sakti_yoga",
    "danda_yoga",
    "nav_yoga",
    "naukaa_yoga",
    "koota_yoga",
    "chatra_yoga",
    "chaapa_yoga",
    "ardha_chandra_yoga",
    "chakra_yoga",
    "samudra_yoga",
    "veenaa_yoga",
    "daama_yoga",
    "paasa_yoga",
    "kedaara_yoga",
    "soola_yoga",
    "subha_yoga",
    "asubha_yoga",
    "gaja_kesari_yoga",
    "guru_mangala_yoga",
    "amala_yoga",
    "parvata_yoga",
    "kaahala_yoga",
    "chaamara_yoga",
    "sankha_yoga",
    "bheri_yoga",
    "mridanga_yoga",
    "sreenaatha_yoga",
    "matsya_yoga",
    "koorma_yoga",
    "khadga_yoga",
    "kusuma_yoga",
    "kalaanidhi_yoga",
    "kalpadruma_yoga",
    "lagnaadhi_yoga",
    "hari_yoga",
    "hara_yoga",
    "brahma_yoga",
    "vishnu_yoga",
    "siva_yoga",
    "trilochana_yoga",
    "gouri_yoga",
    "chandikaa_yoga",
    "lakshmi_yoga",
    "saarada_yoga",
    "bhaarathi_yoga",
    "saraswathi_yoga",
    "amsaavatara_yoga",
    "devendra_yoga",
    "indra_yoga",
    "ravi_yoga",
    "bhaaskara_yoga",
    "kulavardhana_yoga",
    "vasumathi_yoga",
    "gandharva_yoga",
    "go_yoga",
    "vidyut_yoga",
    "chapa_yoga",
    "pushkala_yoga",
    "makuta_yoga",
    "jaya_yoga",
    "harsha_yoga",
    "sarala_yoga",
    "vimala_yoga",
    "chatussagara_yoga",
    "rajalakshana_yoga",
    "vanchana_chora_bheethi_yoga",
    "harihara_brahma_yoga",
    "kahala_yoga",
    "mahabhagya_yoga",
    "sreenatha_yoga",
    "lagna_malika_yoga",
    "dhana_malika_yoga",
    "vikrama_malika_yoga",
    "sukha_malika_yoga",
    "putra_malika_yoga",
    "satru_malika_yoga",
    "kalatra_malika_yoga",
    "randhra_malika_yoga",
    "bhagya_malika_yoga",
    "karma_malika_yoga",
    "laabha_malika_yoga",
    "vyaya_malika_yoga",
    "parijatha_yoga",
    "kalanidhi_yoga",
    "garuda_yoga",
    "vallaki_yoga",
    "dama_yoga",
    "kedara_yoga",
    "sula_yoga",
    "yuga_yoga",
    "gola_yoga",
    "dhur_yoga",
    "dharidhra_yoga",
    "dharidhra_yoga_144",
    "dharidhra_yoga_145",
    "dharidhra_yoga_146",
    "dharidhra_yoga_147",
    "dharidhra_yoga_148",
    "dharidhra_yoga_149",
    "dharidhra_yoga_150",
    "dharidhra_yoga_151",
    "dharidhra_yoga_152",
    "dharidhra_yoga_153",
    "sareera_soukhya_yoga",
    "dehapushti_yoga",
    "rogagrastha_yoga",
    "krisanga_yoga_112",
    "krisanga_yoga_113",
    "dehasthoulya_yoga_114",
    "dehasthoulya_yoga_115",
    "dehasthoulya_yoga_116",
    "sada_sanchara_yoga",
    "dhana_yoga_128",
    "dhana_yoga_127",
    "dhana_yoga_126",
    "dhana_yoga_125",
    "dhana_yoga_124",
    "dhana_yoga_123",
    "dhana_yoga_122",
    "dhana_yoga_121",
    "dhana_yoga_120",
    "dhana_yoga_119",
    "dhana_yoga_118",
    "bahudravyarjana_yoga",
    "swaveeryaddhana_yoga",
    "madhya_vayasi_dhana_yoga",
    "anthya_vayasi_dhana_yoga",
    "balya_dhana_yoga",
    "bhratrumooladdhanaprapti_yoga",
    "matrumooladdhana_yoga",
    "putramooladdhana_yoga",
    "shatrumooladdhana_yoga",
    "kalatramooladdhana_yoga",
    "amaranantha_dhana_yoga",
    "ayatnadhanalabha_yoga",
    "yukthi_samanwithavagmi_yoga_154",
    "parihasaka_yoga",
    "asatyavadi_yoga",
    "jada_yoga",
    "marud_yoga",
    "budha_yoga",
    "mooka_yoga",
    "netranasa_yoga",
    "andha_yoga",
    "sumukha_yoga",
    "durmukha_yoga",
    "bhojana_soukhya_yoga",
    "annadana_yoga",
    "parannabhojana_yoga",
    "sraddhannabhuktha_yoga",
    "sarpaganda_yoga",
    "vakchalana_yoga",
    "vishaprayoga_yoga",
    "bhratruvriddhi_yoga",
    "sodaranasa_yoga",
    "ekabhagini_yoga",
    "dwadasa_sahodara_yoga",
    "sapthasankhya_sahodara_yoga",
    "parakrama_yoga",
    "yuddha_praveena_yoga",
    "yuddhatpoorvadridhachitta_yoga",
    "yuddhatpaschaddrudha_yoga",
    "satkathadisravana_yoga",
    "utthama_graha_yoga",
    "vichitra_saudha_prakara_yoga",
    "ayatna_griha_prapta_yoga_189",
    "ayatna_griha_prapta_yoga_190",
    "grihanasa_yoga_191",
    "grihanasa_yoga_192",
    "bandhu_pujya_yoga_193",
    "bandhu_pujya_yoga_194",
    "bandhubhisthyaktha_yoga",
    "matrudeerghayur_yoga_196",
    "matrudeerghayur_yoga_197",
    "matrunasa_yoga_198",
    "matrunasa_yoga_199",
    "kapata_yoga_202",
    "kapata_yoga_203",
    "kapata_yoga_204",
    "nishkapata_yoga_205",
    "nishkapata_yoga_206",
    "matru_satrutwa_yoga",
    "matru_sneha_yoga",
    "vahana_yoga_209",
    "vahana_yoga_210",
    "anapathya_yoga",
    "sarpasaapa_yoga_212",
    "sarpasaapa_yoga_213",
    "sarpasaapa_yoga_214",
    "sarpasaapa_yoga_215",
    "pithru_saapa_sutakshaya_yoga",
    "maathru_saapa_sutakshaya_yoga",
    "bhraathru_saapa_sutakshaya_yoga",
    "pretha_saapa_yoga",
    "bahu_puthra_yoga_220",
    "bahu_puthra_yoga_221",
    "dattha_puthra_yoga_222",
    "dattha_puthra_yoga_223",
    "aputhra_yoga",
    "eka_puthra_yoga",
    "suputhra_yoga",
    "kaalanirdesat_puthra_yoga_227",
    "kaalanirdesat_puthra_yoga_228",
    "kaalanirdesat_puthranaasa_yoga_229",
    "kaalanirdesat_puthranaasa_yoga_230",
    "buddhimaturya_yoga",
    "theevrabuddhi_yoga",
    "buddhi_jada_yoga",
    "thrikaala_gnana_yoga",
    "jara_yoga",
    "jarajaputra_yoga",
    "bahu_sthree_yoga",
    "satkalatra_yoga",
    "bhaga_chumbana_yoga",
    "bhaagya_yoga",
    "jananatpurvam_pitru_marana_yoga",
    "dhatrutwa_yoga",
    "apakeerthi_yoga",
    "galakarna_yoga",
    "vrana_yoga",
    "sisnavyadhi_yoga",
    "kushtaroga_yoga_268",
    "kushtaroga_yoga_269",
    "kshayaroga_yoga",
    "bhandhana_yoga",
    "karascheda_yoga",
    "sirachcheda_yoga",
    "dhurmarana_yoga",
    "yuddha_marana_yoga",
    "pittharoga_yoga",
    "putrakalatraheena_yoga",
    "bharyasahavyabhichara_yoga",
    "vamsacheda_yoga",
    "guhyaroga_yoga",
    "angaheena_yoga",
    "swetakushta_yoga",
    "pisacha_grastha_yoga",
    "andha_yoga_288",
    "andha_yoga_289",
    "vaatharoga_yoga",
    "mathibhramana_yoga_291",
    "mathibhramana_yoga_292",
    "mathibhramana_yoga_293",
    "mathibhramana_yoga_294",
    "mathibhramana_yoga_variation",
    "khalwata_yoga",
    "nishturabhashi_yoga",
    "rajabhrashta_yoga",
    "raja_bhanga_yoga_298",
    "raja_bhanga_yoga_299",
];

/// Catalogue keys with no functional port — always absent,
/// including in Python jd mode. Sole member:
/// `yukthi_samanwithavagmi_yoga_155` (jd wrapper passes a dict of
/// lists where its calc compares list >= int — a TypeError the
/// catalogue driver swallows; no `*_from_planet_positions`
/// exists). The Python `*_from_jd_place` wrappers CAN emit the
/// Mandi-sign keys and `garuda_yoga` when threaded with jd/place;
/// they are ported here as explicit-input variants (see
/// [`CLASSICAL_YOGAS_EXPLICIT_INPUT_ONLY`]) instead.
pub const CLASSICAL_YOGAS_NEVER_EMITTED: &[&str] = &["yukthi_samanwithavagmi_yoga_155"];

/// Keys ported as explicit-input variants only (see `yogas_extra`):
/// never emitted by the automatic positions-only detectors, which
/// lack the Maandi sign / day-night inputs their Python jd
/// wrappers thread from jd/place.
pub const CLASSICAL_YOGAS_EXPLICIT_INPUT_ONLY: &[&str] = &[
    "galakarna_yoga",
    "garuda_yoga",
    "kapata_yoga_204",
    "kshayaroga_yoga",
    "sarpaganda_yoga",
];

/// Keys excluded in catalogue (`*_from_jd_place`) mode because
/// the jd wrapper needs the Mandi/Gulika sign or day/night birth,
/// which the catalogue API (positions + tithi) cannot supply:
/// mahabhagya (sunrise/sunset), vanchana_chora_bheethi and jada
/// (Mandi sign branches), dhurmarana (Mandi affliction branch),
/// and the explicit-input-only Mandi keys sarpaganda, galakarna,
/// kshayaroga, kapata_204. yuddha_marana's Saturn/Rahu branches
/// are ported in catalogue mode; its Maandi branch is evaluated
/// when Maandi is supplied via [`detect_classical_yogas_catalogue_with_maandi`]
/// / [`detect_classical_yogas_with_tithi_and_maandi`] (the
/// positions-only catalogue APIs pass no Maandi and keep the
/// previous behavior). `garuda_yoga` (daytime/shukla-paksha) is likewise
/// excluded from catalogue mode; it is explicit-input only here.
/// PP-mode behaviour: vanchana/jada run their non-Mandi branches;
/// dhurmarana is always absent (Python precedence bug with
/// maandi=None); mahabhagya uses the PP defaults (male, daytime).
pub const CLASSICAL_YOGAS_CATALOGUE_EXCLUDED: &[&str] = &[
    "garuda_yoga",
    "mahabhagya_yoga",
    "vanchana_chora_bheethi_yoga",
    "jada_yoga",
    "dhurmarana_yoga",
    "sarpaganda_yoga",
    "galakarna_yoga",
    "kshayaroga_yoga",
    "kapata_yoga_204",
];

const SUN: u8 = 0;
const MOON: u8 = 1;
const MARS: u8 = 2;
const MERCURY: u8 = 3;
const JUPITER: u8 = 4;
const VENUS: u8 = 5;
const SATURN: u8 = 6;

/// `const.natural_benefics` / `natural_malefics`.
const NATURAL_BENEFICS: [u8; 2] = [JUPITER, VENUS];
const NATURAL_MALEFICS: [u8; 5] = [SUN, MARS, SATURN, 7, 8];
/// Hardcoded sets in `subha_yoga`/`asubha_yoga` (chart entry points).
const SUBHA_BENEFICS: [u8; 3] = [MERCURY, JUPITER, VENUS];
const SUBHA_MALEFICS: [u8; 5] = [SUN, MARS, SATURN, 7, 8];

struct Ctx {
    chart: Chart,
    lagna: usize,
    catalogue: bool,
    jd_ben: Vec<u8>,
    jd_mal: Vec<u8>,
}

impl Ctx {
    fn new(chart: Chart, lagna: usize, catalogue: bool, tithi: usize) -> Self {
        let view = crate::helpers::View::from_chart(&chart, lagna);
        let (jd_ben, jd_mal) = crate::helpers::benefics_and_malefics(&view, tithi);
        Ctx {
            chart,
            lagna,
            catalogue,
            jd_ben,
            jd_mal,
        }
    }
    /// Benefics with jd override in catalogue mode
    /// (`charts.benefics` recomputed from positions + tithi).
    fn ben_jd(&self) -> Vec<u8> {
        if self.catalogue {
            self.jd_ben.clone()
        } else {
            self.natural_benefics()
        }
    }
    fn mal_jd(&self) -> Vec<u8> {
        if self.catalogue {
            self.jd_mal.clone()
        } else {
            NATURAL_MALEFICS.to_vec()
        }
    }
}

type Found = Option<Vec<u8>>;

impl Ctx {
    fn sign(&self, planet: u8) -> Option<usize> {
        self.chart.sign_of(planet)
    }
    fn in_sign(&self, sign: usize) -> Vec<u8> {
        self.chart.planets_in_sign(sign)
    }
    fn from(base: usize, offset: usize) -> usize {
        (base + offset) % 12
    }
    /// Mercury is benefic if alone in its sign or with Jupiter/Venus
    /// (`yoga._is_mercury_benefic`).
    fn mercury_benefic(&self) -> bool {
        let Some(m) = self.sign(MERCURY) else {
            return false;
        };
        self.sign(JUPITER) == Some(m) || self.sign(VENUS) == Some(m) || self.in_sign(m).len() == 1
    }
    /// `yoga._get_natural_benefics(chart)` with no explicit override.
    fn natural_benefics(&self) -> Vec<u8> {
        let mut v = NATURAL_BENEFICS.to_vec();
        if self.mercury_benefic() {
            v.push(MERCURY);
        }
        v
    }
    fn kendras(&self) -> [usize; 4] {
        [0, 3, 6, 9].map(|o| Self::from(self.lagna, o))
    }
    fn same_sign(&self, a: u8, b: u8) -> bool {
        match (self.sign(a), self.sign(b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }
}

/// vesi/vosi occupancy counts the lagna token (`planets_in_raasi`
/// without `exclude_lagna`, lagna included in `p_to_h`) — quirk preserved.
fn sun_adjacent(ctx: &Ctx, offset: usize) -> Found {
    let sun = ctx.sign(SUN)?;
    let house = Ctx::from(sun, offset);
    let occupants = ctx.in_sign(house);
    let count_with_lagna = occupants.len() + usize::from(ctx.lagna == house);
    if count_with_lagna >= 1 && !occupants.contains(&MOON) {
        let mut ids = vec![SUN];
        ids.extend(occupants.iter().copied().filter(|&p| p != MOON));
        Some(ids)
    } else {
        None
    }
}

fn moon_adjacent(ctx: &Ctx, offset: usize) -> Found {
    let moon = ctx.sign(MOON)?;
    let house = Ctx::from(moon, offset);
    let occupants = ctx.in_sign(house);
    if !occupants.is_empty() && !occupants.contains(&SUN) {
        let mut ids = vec![MOON];
        ids.extend(occupants.iter().copied());
        Some(ids)
    } else {
        None
    }
}

fn kemadruma(ctx: &Ctx) -> Found {
    let moon = ctx.sign(MOON)?;
    let zone: Vec<usize> = [0, 1, 11].iter().map(|&o| Ctx::from(moon, o)).collect();
    let in_zone: Vec<u8> = (0..=8u8)
        .filter(|&p| ctx.sign(p).is_some_and(|s| zone.contains(&s)))
        .collect();
    let ky1 = in_zone.iter().all(|&p| p == MOON || p == SUN);
    let quadrants = ctx.kendras();
    let in_quadrants: Vec<u8> = (0..=8u8)
        .filter(|&p| ctx.sign(p).is_some_and(|s| quadrants.contains(&s)))
        .collect();
    let ky2 = in_quadrants.iter().all(|&p| p == MOON);
    (ky1 && ky2).then(|| vec![MOON])
}

fn adhi(ctx: &Ctx) -> Found {
    let moon = ctx.sign(MOON)?;
    let houses: Vec<usize> = [5, 6, 7].iter().map(|&o| Ctx::from(moon, o)).collect();
    let benefics = ctx.ben_jd();
    let ok = benefics
        .iter()
        .all(|&p| ctx.sign(p).is_some_and(|s| houses.contains(&s)));
    ok.then_some(benefics)
}

fn pancha_mahapurusha(ctx: &Ctx, planet: u8, rasis: &[usize]) -> Found {
    let s = ctx.sign(planet)?;
    let kendras = ctx.kendras();
    (rasis.contains(&s) && kendras.contains(&s)).then(|| vec![planet])
}

fn all_in_signs(ctx: &Ctx, ids: &[u8], signs: &[usize]) -> bool {
    ids.iter()
        .all(|&p| ctx.sign(p).is_some_and(|s| signs.contains(&s)))
}

fn modality(ctx: &Ctx, signs: &[usize]) -> Found {
    let ids: Vec<u8> = (0..=8u8).collect();
    all_in_signs(ctx, &ids, signs).then_some(ids)
}

/// maalaa/sarpa core: count kendras holding at least one of `ids`.
fn kendra_occupancy(ctx: &Ctx, ids: &[u8]) -> (usize, Vec<u8>) {
    let mut count = 0usize;
    let mut involved: Vec<u8> = Vec::new();
    for house in ctx.kendras() {
        let occ: Vec<u8> = ctx
            .in_sign(house)
            .into_iter()
            .filter(|p| ids.contains(p))
            .collect();
        if !occ.is_empty() {
            count += 1;
            for p in occ {
                if !involved.contains(&p) {
                    involved.push(p);
                }
            }
        }
    }
    (count, involved)
}

fn maalaa(ctx: &Ctx) -> Found {
    let benefics = ctx.ben_jd();
    let (count, involved) = kendra_occupancy(ctx, &benefics);
    (count == 3).then_some(involved)
}

fn sarpa(ctx: &Ctx) -> Found {
    let malefics = ctx.mal_jd();
    let (count, involved) = kendra_occupancy(ctx, &malefics);
    (count == 3).then_some(involved)
}

/// Sorted distinct signs of Sun..Saturn (`sph` in the Aakriti yogas);
/// `None` if any of them is missing.
fn seven_signs_set(ctx: &Ctx) -> Option<Vec<usize>> {
    let mut set = BTreeSet::new();
    for p in 0..=6u8 {
        set.insert(ctx.sign(p)?);
    }
    Some(set.into_iter().collect())
}

fn sorted_pair(ctx: &Ctx, a: usize, b: usize) -> Vec<usize> {
    let mut v = vec![Ctx::from(ctx.lagna, a), Ctx::from(ctx.lagna, b)];
    v.sort_unstable();
    v
}

fn sorted_triple(ctx: &Ctx, offsets: [usize; 3]) -> Vec<usize> {
    let mut v: Vec<usize> = offsets.iter().map(|&o| Ctx::from(ctx.lagna, o)).collect();
    v.sort_unstable();
    v
}

fn any_in_house(ctx: &Ctx, ids: &[u8], house: usize) -> bool {
    ids.iter().any(|&p| ctx.sign(p) == Some(house))
}

fn vajra_like(ctx: &Ctx, lagna7: &[u8], quadrants: &[u8]) -> Found {
    let l1 = ctx.lagna;
    let l7 = Ctx::from(l1, 6);
    let l4 = Ctx::from(l1, 3);
    let l10 = Ctx::from(l1, 9);
    let ok = any_in_house(ctx, lagna7, l1)
        && any_in_house(ctx, lagna7, l7)
        && any_in_house(ctx, quadrants, l4)
        && any_in_house(ctx, quadrants, l10);
    ok.then(|| {
        let mut ids: Vec<u8> = Vec::new();
        for p in lagna7.iter().chain(quadrants.iter()) {
            if ctx.sign(*p).is_some() && !ids.contains(p) {
                ids.push(*p);
            }
        }
        ids
    })
}

fn all_seven_in_offsets(ctx: &Ctx, offsets: &[usize]) -> bool {
    let signs: Vec<usize> = offsets.iter().map(|&o| Ctx::from(ctx.lagna, o)).collect();
    all_in_signs(ctx, &(0..=6u8).collect::<Vec<_>>(), &signs)
}

/// Seven consecutive houses from `lagna + base_offset`, all occupied
/// by Sun..Saturn and containing all of them (nauka family).
fn span7(ctx: &Ctx, base_offset: usize) -> Found {
    let base = Ctx::from(ctx.lagna, base_offset);
    let span: Vec<usize> = (0..7).map(|i| Ctx::from(base, i)).collect();
    let ids: Vec<u8> = (0..=6u8).collect();
    if !all_in_signs(ctx, &ids, &span) {
        return None;
    }
    let occupied = span
        .iter()
        .all(|&h| ctx.in_sign(h).iter().any(|p| (0..=6u8).contains(p)));
    occupied.then_some(ids)
}

fn ardha_chandra(ctx: &Ctx) -> Found {
    for offset in [1usize, 4, 7, 10, 2, 5, 8, 11] {
        if let Some(ids) = span7(ctx, offset) {
            return Some(ids);
        }
    }
    None
}

fn houses_family(ctx: &Ctx, offsets: &[usize]) -> Found {
    let signs: Vec<usize> = offsets.iter().map(|&o| Ctx::from(ctx.lagna, o)).collect();
    let ids: Vec<u8> = (0..=6u8).collect();
    if !all_in_signs(ctx, &ids, &signs) {
        return None;
    }
    let occupied = signs
        .iter()
        .all(|&h| ctx.in_sign(h).iter().any(|p| (0..=6u8).contains(p)));
    occupied.then_some(ids)
}

fn distinct_sign_count(ctx: &Ctx, expected: usize) -> Found {
    let ids: Vec<u8> = (0..=6u8).collect();
    let set = seven_signs_set(ctx)?;
    (set.len() == expected).then_some(ids)
}

fn only_planets_house(ctx: &Ctx, house: usize, allowed: &[u8]) -> bool {
    let occ = ctx.in_sign(house);
    !occ.is_empty() && occ.iter().all(|p| allowed.contains(p))
}

fn subha_like(ctx: &Ctx, allowed: &[u8]) -> Found {
    let l = ctx.lagna;
    let h12 = (l + 11) % 12;
    let h2 = (l + 1) % 12;
    let cond1 = only_planets_house(ctx, l, allowed);
    let cond2 = only_planets_house(ctx, h12, allowed) && only_planets_house(ctx, h2, allowed);
    if !(cond1 || cond2) {
        return None;
    }
    let mut ids: Vec<u8> = Vec::new();
    for house in [l, h12, h2] {
        for p in ctx.in_sign(house) {
            if allowed.contains(&p) && !ids.contains(&p) {
                ids.push(p);
            }
        }
    }
    Some(ids)
}

fn guru_mangala(ctx: &Ctx) -> Found {
    let (Some(mars), Some(jupiter)) = (ctx.sign(MARS), ctx.sign(JUPITER)) else {
        return None;
    };
    let ok = mars == jupiter || mars == Ctx::from(jupiter, 6) || jupiter == Ctx::from(mars, 6);
    ok.then(|| vec![JUPITER, MARS])
}

fn amala(ctx: &Ctx) -> Found {
    let benefics = ctx.ben_jd();
    let lagna10 = Ctx::from(ctx.lagna, 9);
    let moon10 = ctx.sign(MOON).map(|m| Ctx::from(m, 9));
    let involved: Vec<u8> = benefics
        .iter()
        .copied()
        .filter(|&p| {
            ctx.sign(p)
                .is_some_and(|s| s == lagna10 || moon10 == Some(s))
        })
        .collect();
    (!involved.is_empty()).then_some(involved)
}

fn parvata(ctx: &Ctx) -> Found {
    // `_get_natural_benefics` reads Mercury/Jupiter/Venus signs
    // (`_is_mercury_benefic`); missing any of them is a Python
    // KeyError (catalogue-skipped), so the checker is absent here
    // rather than vacuously true on an empty chart.
    if [MERCURY, JUPITER, VENUS]
        .iter()
        .any(|&p| ctx.sign(p).is_none())
    {
        return None;
    }
    let benefics = ctx.ben_jd();
    let clean = |house: usize| ctx.in_sign(house).iter().all(|p| benefics.contains(p));
    let quadrants = ctx.kendras();
    let h7 = Ctx::from(ctx.lagna, 6);
    let h8 = Ctx::from(ctx.lagna, 7);
    let ok = quadrants.iter().all(|&h| clean(h)) && clean(h7) && clean(h8);
    ok.then(|| {
        let mut ids: Vec<u8> = Vec::new();
        for h in quadrants.iter().copied().chain([h7, h8]) {
            for p in ctx.in_sign(h) {
                if benefics.contains(&p) && !ids.contains(&p) {
                    ids.push(p);
                }
            }
        }
        ids
    })
}

/// Tithi index 1..30 derived from Sun/Moon longitudes in
/// `positions` (fallback 1 when either is absent). Matches
/// `drik.tithi(jd, place)[0]` on the parity samples.
fn derived_tithi(positions: &[ChartPosition]) -> usize {
    let chart = Chart::from_positions(positions);
    match (chart.longitude_of(SUN), chart.longitude_of(MOON)) {
        (Some(sun), Some(moon)) => crate::helpers::tithi_index(sun, moon),
        _ => 1,
    }
}

fn normalize_tithi(tithi: usize) -> usize {
    if tithi == 0 {
        30
    } else {
        ((tithi - 1) % 30) + 1
    }
}

fn detect_inner(
    positions: &[ChartPosition],
    lagna_sign: usize,
    catalogue: bool,
    tithi: usize,
    maandi_longitude: Option<f64>,
) -> Vec<DetectedYoga> {
    let ctx = Ctx::new(
        Chart::from_positions(positions),
        lagna_sign % 12,
        catalogue,
        tithi,
    );
    let mut out: Vec<DetectedYoga> = Vec::new();
    let mut push = |name: &str, found: Found| {
        if let Some(ids) = found {
            out.push(DetectedYoga {
                name: name.to_string(),
                planets: names_of(&ids),
            });
        }
    };

    let vesi = sun_adjacent(&ctx, 1);
    let vosi = sun_adjacent(&ctx, 11);
    push("vesi_yoga", vesi.clone());
    push("vosi_yoga", vosi.clone());
    push(
        "ubhayachara_yoga",
        match (&vesi, &vosi) {
            (Some(a), Some(b)) => {
                let mut ids = a.clone();
                for p in b {
                    if !ids.contains(p) {
                        ids.push(*p);
                    }
                }
                Some(ids)
            }
            _ => None,
        },
    );
    push(
        "nipuna_yoga",
        ctx.same_sign(SUN, MERCURY).then(|| vec![SUN, MERCURY]),
    );
    let sunaphaa = moon_adjacent(&ctx, 1);
    let anaphaa = moon_adjacent(&ctx, 11);
    push("sunaphaa_yoga", sunaphaa.clone());
    push("anaphaa_yoga", anaphaa.clone());
    push(
        "duradhara_yoga",
        match (&sunaphaa, &anaphaa) {
            (Some(a), Some(b)) => {
                let mut ids = a.clone();
                for p in b {
                    if !ids.contains(p) {
                        ids.push(*p);
                    }
                }
                Some(ids)
            }
            _ => None,
        },
    );
    push("kemadruma_yoga", kemadruma(&ctx));
    push(
        "chandra_mangala_yoga",
        ctx.same_sign(MOON, MARS).then(|| vec![MOON, MARS]),
    );
    push("adhi_yoga", adhi(&ctx));

    // Pancha Mahapurusha yogas.
    push("ruchaka_yoga", pancha_mahapurusha(&ctx, MARS, &[0, 7, 9]));
    push("bhadra_yoga", pancha_mahapurusha(&ctx, MERCURY, &[2, 5]));
    push("sasa_yoga", pancha_mahapurusha(&ctx, SATURN, &[9, 10, 6]));
    push(
        "maalavya_yoga",
        pancha_mahapurusha(&ctx, VENUS, &[1, 11, 6]),
    );
    push("hamsa_yoga", pancha_mahapurusha(&ctx, JUPITER, &[8, 11, 3]));

    push("rajju_yoga", modality(&ctx, &[0, 3, 6, 9]));
    push("musala_yoga", modality(&ctx, &[1, 4, 7, 10]));
    push("nala_yoga", modality(&ctx, &[2, 5, 8, 11]));

    let maalaa = maalaa(&ctx);
    push("srik_yoga", maalaa.clone());
    push("maalaa_yoga", maalaa);
    push("sarpa_yoga", sarpa(&ctx));

    // Aakriti yogas over the Sun..Saturn sign set.
    let seven_ids: Vec<u8> = (0..=6u8).collect();
    if let Some(sph) = seven_signs_set(&ctx) {
        let gadaa_pairs = [
            sorted_pair(&ctx, 0, 3),
            sorted_pair(&ctx, 3, 6),
            sorted_pair(&ctx, 6, 9),
            sorted_pair(&ctx, 9, 0),
        ];
        push(
            "gadaa_yoga",
            gadaa_pairs.contains(&sph).then(|| seven_ids.clone()),
        );
        push(
            "sakata_yoga",
            (sph == sorted_pair(&ctx, 0, 6)).then(|| seven_ids.clone()),
        );
        push(
            "vihanga_yoga",
            (sph == sorted_pair(&ctx, 3, 9)).then(|| seven_ids.clone()),
        );
        push(
            "sringaataka_yoga",
            (sph == sorted_triple(&ctx, [0, 4, 8])).then(|| seven_ids.clone()),
        );
        let hala_triples = [
            sorted_triple(&ctx, [1, 5, 9]),
            sorted_triple(&ctx, [2, 6, 10]),
            sorted_triple(&ctx, [3, 7, 11]),
        ];
        push(
            "hala_yoga",
            hala_triples.contains(&sph).then(|| seven_ids.clone()),
        );
    }

    push(
        "vajra_yoga",
        vajra_like(&ctx, &NATURAL_BENEFICS, &NATURAL_MALEFICS),
    );
    push(
        "yava_yoga",
        vajra_like(&ctx, &NATURAL_MALEFICS, &NATURAL_BENEFICS),
    );
    push(
        "kamala_yoga",
        all_seven_in_offsets(&ctx, &[0, 3, 6, 9]).then(|| seven_ids.clone()),
    );
    push(
        "vaapi_yoga",
        (all_seven_in_offsets(&ctx, &[1, 4, 7, 10]) || all_seven_in_offsets(&ctx, &[2, 5, 8, 11]))
            .then(|| seven_ids.clone()),
    );
    push(
        "yoopa_yoga",
        all_seven_in_offsets(&ctx, &[0, 1, 2, 3]).then(|| seven_ids.clone()),
    );
    // sara/ishu with the engine default `const.sara_yoga_method = 1`
    // (houses 4,5,6,7 from lagna); method 2 (4,5,9,7) is not ported.
    let sara = all_seven_in_offsets(&ctx, &[3, 4, 5, 6]).then(|| seven_ids.clone());
    push("sara_yoga", sara.clone());
    push("ishu_yoga", sara);
    push(
        "sakti_yoga",
        all_seven_in_offsets(&ctx, &[6, 7, 8, 9]).then(|| seven_ids.clone()),
    );
    push(
        "danda_yoga",
        all_seven_in_offsets(&ctx, &[9, 10, 11, 0]).then(|| seven_ids.clone()),
    );

    let naukaa = span7(&ctx, 0);
    push("nav_yoga", naukaa.clone());
    push("naukaa_yoga", naukaa);
    push("koota_yoga", span7(&ctx, 3));
    push("chatra_yoga", span7(&ctx, 6));
    push("chaapa_yoga", span7(&ctx, 9));
    push("ardha_chandra_yoga", ardha_chandra(&ctx));
    push("chakra_yoga", houses_family(&ctx, &[0, 2, 4, 6, 8, 10]));
    push("samudra_yoga", houses_family(&ctx, &[1, 3, 5, 7, 9, 11]));

    push("veenaa_yoga", distinct_sign_count(&ctx, 7));
    push("daama_yoga", distinct_sign_count(&ctx, 6));
    push("paasa_yoga", distinct_sign_count(&ctx, 5));
    push("kedaara_yoga", distinct_sign_count(&ctx, 4));
    push("soola_yoga", distinct_sign_count(&ctx, 3));

    let subha_ben: Vec<u8> = if ctx.catalogue {
        ctx.jd_ben.clone()
    } else {
        SUBHA_BENEFICS.to_vec()
    };
    let subha_mal: Vec<u8> = if ctx.catalogue {
        ctx.jd_mal.clone()
    } else {
        SUBHA_MALEFICS.to_vec()
    };
    push("subha_yoga", subha_like(&ctx, &subha_ben));
    push("asubha_yoga", subha_like(&ctx, &subha_mal));
    push("guru_mangala_yoga", guru_mangala(&ctx));
    push("amala_yoga", amala(&ctx));
    push("parvata_yoga", parvata(&ctx));

    out.extend(crate::yogas_extra::detect_extra(
        positions,
        lagna_sign,
        catalogue,
        tithi,
        maandi_longitude,
    ));
    // Stable catalogue (yoga_msgs_en.json) order.
    let rank = |name: &str| {
        CLASSICAL_YOGAS_PORTED
            .iter()
            .position(|&n| n == name)
            .unwrap_or(usize::MAX)
    };
    out.sort_by_key(|y| rank(&y.name));
    out
}

/// Detect the classical yogas ported in this crate for a chart, in
/// planet-positions (`*_from_planet_positions`) semantics.
///
/// `positions` are graha placements (`planet` 0=Sun .. 8=Ketu);
/// `lagna_sign` is the lagna sign index 0..=11 (taken modulo 12),
/// the `'L'` entry of Python `planet_positions`. A lagna entry
/// (`planet == 9`, degree in sign) may additionally be supplied in
/// `positions` for navamsa-lagna-dependent checkers (kalpadruma,
/// theevrabuddhi, dharidhra_153, mathibhramana_variation,
/// balya_dhana, bhaga_chumbana); without it those checkers are
/// absent. Results are in `yoga_msgs_en.json` catalogue order.
/// Missing grahas make the affected checkers false; empty input
/// yields an empty vec.
pub fn detect_classical_yogas(positions: &[ChartPosition], lagna_sign: usize) -> Vec<DetectedYoga> {
    detect_inner(positions, lagna_sign, false, derived_tithi(positions), None)
}

/// Catalogue semantics (`yoga.get_yoga_details` over the
/// `*_from_jd_place` wrappers) with an explicit tithi index
/// (1..30, normalised modulo 30) for the tithi-dependent
/// benefic/malefic classification (`charts.benefics*`). Wrappers
/// needing un-derivable inputs (Mandi/Gulika sign, day/night
/// birth) are excluded — see [`CLASSICAL_YOGAS_CATALOGUE_EXCLUDED`].
pub fn detect_classical_yogas_with_tithi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    tithi_index: usize,
) -> Vec<DetectedYoga> {
    detect_inner(
        positions,
        lagna_sign,
        true,
        normalize_tithi(tithi_index),
        None,
    )
}

/// Catalogue semantics with explicit tithi index AND optional D1
/// Maandi longitude (`yuddha_marana_yoga`'s Maandi branch; see
/// [`crate::yuddha_marana_yoga_with_maandi`]). `maandi_longitude`
/// is the D1 Maandi longitude 0..360 (`get_chart_element_longitude`
/// `'Md'`); `None` reproduces the previous catalogue behavior
/// (Maandi branch skipped).
pub fn detect_classical_yogas_with_tithi_and_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    tithi_index: usize,
    maandi_longitude: Option<f64>,
) -> Vec<DetectedYoga> {
    detect_inner(
        positions,
        lagna_sign,
        true,
        normalize_tithi(tithi_index),
        maandi_longitude,
    )
}

/// Catalogue semantics with the tithi index derived from the
/// Sun/Moon longitudes in `positions` (equivalent to
/// `drik.tithi(jd, place)[0]` for charts computed at that jd).
pub fn detect_classical_yogas_catalogue(
    positions: &[ChartPosition],
    lagna_sign: usize,
) -> Vec<DetectedYoga> {
    detect_inner(positions, lagna_sign, true, derived_tithi(positions), None)
}

/// Catalogue semantics with an optional D1 Maandi longitude
/// (`get_chart_element_longitude` `'Md'`). Supplying Maandi enables
/// the Maandi branch of `yuddha_marana_yoga` (Python
/// `yoga.py:12172-12202`, `_yuddha_marana_yoga_calculation`); with
/// `None` this is identical to [`detect_classical_yogas_catalogue`].
/// Use [`crate::maandi_longitude`] or
/// `jyotish_sphuta::maandi_longitude_exact` to compute the input
/// from ephemeris + `BirthCtx`.
pub fn detect_classical_yogas_catalogue_with_maandi(
    positions: &[ChartPosition],
    lagna_sign: usize,
    maandi_longitude: Option<f64>,
) -> Vec<DetectedYoga> {
    detect_inner(
        positions,
        lagna_sign,
        true,
        derived_tithi(positions),
        maandi_longitude,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChartPosition;

    fn p(planet: u8, sign_idx: usize) -> ChartPosition {
        ChartPosition {
            planet,
            sign_idx,
            degree: 10.0,
        }
    }

    fn names(positions: &[ChartPosition], lagna: usize) -> Vec<String> {
        detect_classical_yogas(positions, lagna)
            .into_iter()
            .map(|y| y.name)
            .collect()
    }

    #[test]
    fn budha_aaditya_and_chandra_mangala_conjunctions() {
        // Sun+Mercury together (nipuna), Moon+Mars together.
        let chart = vec![
            p(0, 0),
            p(3, 0),
            p(1, 5),
            p(2, 5),
            p(4, 8),
            p(5, 9),
            p(6, 10),
            p(7, 4),
            p(8, 10),
        ];
        let got = names(&chart, 0);
        assert!(got.contains(&"nipuna_yoga".to_string()));
        assert!(got.contains(&"chandra_mangala_yoga".to_string()));
    }

    #[test]
    fn hamsa_requires_own_sign_and_kendra() {
        // Lagna Aries; Jupiter in Sagittarius (9th = trikona, not kendra) -> no.
        let base = vec![
            p(0, 5),
            p(1, 6),
            p(2, 7),
            p(3, 8),
            p(5, 10),
            p(6, 11),
            p(7, 1),
            p(8, 7),
        ];
        let mut chart = base.clone();
        chart.push(p(4, 8));
        assert!(!names(&chart, 0).contains(&"hamsa_yoga".to_string()));
        // Jupiter in Cancer (4th from lagna, kendra + own/tri-kona sign
        // list contains Cancer) -> hamsa.
        let mut chart2 = base;
        chart2.push(p(4, 3));
        assert!(names(&chart2, 0).contains(&"hamsa_yoga".to_string()));
    }

    #[test]
    fn empty_positions_yield_no_detections() {
        assert!(detect_classical_yogas(&[], 5).is_empty());
        // A Sun-only chart must not panic. (Python's asubha_yoga also
        // fires here: lagna holds only the malefic Sun — incomplete
        // charts are a caller error, faithfully not invented away.)
        let _ = detect_classical_yogas(&[p(0, 0)], 0);
    }

    #[test]
    fn ported_list_matches_detection_names() {
        // Every emitted name must be in the documented ported list.
        let chart = vec![
            p(0, 8),
            p(1, 10),
            p(2, 7),
            p(3, 9),
            p(4, 2),
            p(5, 9),
            p(6, 8),
            p(7, 9),
            p(8, 3),
        ];
        for n in names(&chart, 11) {
            assert!(CLASSICAL_YOGAS_PORTED.contains(&n.as_str()), "{n}");
        }
    }
}
