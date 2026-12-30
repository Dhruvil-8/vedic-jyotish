// SPDX-License-Identifier: AGPL-3.0-or-later
#![allow(clippy::needless_range_loop)]
//! Strengths: shadbala (sixfold strength), pancha/dwadhasa vargeeya bala,
//! harsha bala, bhava bala / bhava drishti bala and the planet-aspect
//! relationship table.
//!
//! Parity port of PyJHora `jhora/horoscope/chart/strength.py` and the
//! output shaping in `app/service.py:strength_block` (actual file line
//! 1325; labels at 1334-1335, bhava transpose at 1346-1352, aspect table
//! at 1401-1409). Vimshopaka bala (`charts._vimsopaka_bala_of_planets`,
//! charts.py:1889; service shaping at service.py:1357-1379) is ported
//! as [`vimshopaka_bala`] and the per-set entry points.
//!
//! # Python -> Rust map (strength.py line numbers)
//!
//! * `shad_bala` (969) -> [`shad_bala`]: `[sthana, kaala, dig, cheshta,
//!   naisargika, drik, totals, rupas, strength]` becomes [`ShadbalaSet`]
//!   (`service.py` transposes this 9x7 matrix into per-planet dicts).
//! * `_sthana_bala` (214) = `_uchcha_bala` (312, Saravali branch because
//!   `const.use_saravali_formula_for_uccha_bala == True`) +
//!   `_sapthavargaja_bala1` (197) + `_ojayugama_bala` (267) +
//!   `_kendra_bala` (283) + `_dreshkon_bala` (294).
//! * `_kaala_bala` (643) = `_nathonnath_bala` (479) + `_paksha_bala` (490)
//!   + `_tribhaga_bala` (504) + `_abdadhipathi` (545) + `_masadhipathi`
//!     (559) + `_vaaradhipathi` (574) + `_hora_bala` (595) +
//!     `_ayana_bala` (607) + `_yuddha_bala` (615). (The simpler
//!     `_abda_bala`/`_masa_bala`/`_vaara_bala` helpers are commented out in
//!     `_kaala_bala` and are not on the shad-bala path.)
//! * `_dig_bala` (419, default `method=1`) -> [`dig_bala`] with
//!   `method=1`; `method=2` is `_dig_bala_another` (430).
//! * `_cheshta_bala_new` (1169, `use_epoch_table=True` as called by
//!   `shad_bala`) with `get_planet_mean_longitude_using_epoch_table`
//!   (1110) and the Ujjain epoch tables (strength.py 40-46, 48-126).
//!   NOTE: contrary to a common assumption the oracle does NOT use
//!   planet speeds here; it uses tabulated mean longitudes. The epoch
//!   table is therefore ported verbatim instead of a finite-difference
//!   speed surrogate (which would not match the oracle).
//! * `_naisargika_bala` (718) -> `const.naisargika_bala[:7]`.
//! * `_drik_bala` (942) with `__drik_bala_calc_1` (720). The PVR variant
//!   `planet_aspect_relationship_table_pvr` / `__drik_bala_calc_1_pvr`
//!   (803/893) is NOT used by `shad_bala` or by `service.strength_block`;
//!   the default (non-PVR) calc is ported.
//! * `charts._vimsopaka_bala_of_planets` (1889) with weights
//!   `const.{shadvarga,sapthavarga,dhasavarga,shodhasa_varga}_amsa_vimsopaka`
//!   and `const.vimsopaka_bala_scores` -> [`vimshopaka_bala`].
//! * `pancha_vargeeya_bala` (361), `dwadhasa_vargeeya_bala` (402),
//!   `harsha_bala` (132), `bhava_bala` (1094) with `_bhava_adhipathi_bala`
//!   (996), `_bhava_dig_bala` (1006), `_bhava_drik_bala` (1050) /
//!   `__bhava_drik_bala_calc_1` (1014), `bhava_drishti_bala` (1047),
//!   `planet_aspect_relationship_table` (776, non-PVR, transposed).
//!
//! # Deliberate adaptations (explicit lagna; optional backend houses)
//!
//! * The ephemeris trait exposes planet longitudes (and optional houses),
//!   but no ascendant. The lagna is therefore an explicit `lagna_deg`
//!   parameter (sidereal degrees) on the functions that need it,
//!   documented per function. Divisional
//!   signs come from `jyotish_core::varga_sign` (the Rust port of the
//!   same PVR/dasavarga rules the oracle's `divisional_chart` uses;
//!   factor 2 there also matches Python's `hora_chart(chart_method=2)`
//!   traditional Parasara Leo/Cancer-only hora used inside
//!   `_sapthavargaja_bala1`).
//! * House cusps (`drik.bhaava_madhya`, method 1 = KP/Placidus via
//!   `swe.houses_ex(..., hsys=b'P')`). When the backend exposes the
//!   optional `Ephemeris::houses` capability (the Swiss backend does),
//!   the cusps come directly from `houses(jd_ut, lat, lon, b'P')` in
//!   the backend's own ayanamsa/profile frame. Functions that do not
//!   take a geographic longitude (`dig_bala`, `bhava_drishti_bala`)
//!   recover an equivalent longitude from the supplied sidereal lagna
//!   so the same Placidus geometry is obtained. Backends without a
//!   houses capability (stub/legacy) fall back to the anchored Placidus
//!   construction using the date-dependent apparent obliquity (Meeus
//!   mean obliquity plus a 4-term nutation series); in polar geometry
//!   where Placidus is undefined it falls back to equal-house cusps
//!   from the lagna (Python/Swiss raises or returns house-system
//!   dependent values there; no oracle vector covers it).
//! * Sunrise/sunset/midnight quantities use
//!   `jyotish_panchanga::sunrise_jd_ut` / `sunset_jd_ut` (geometric
//!   disc-centre altitude 0 deg, mean GMST, Lahiri conversion) in
//!   place of Python's `swe.rise_trans` Hindu-rising flags. The
//!   panchanga crate documents agreement to a few seconds of time;
//!   this can shift a component only when the birth time sits within
//!   seconds of a tribhaga/hora boundary.
//! * `_ayana_bala` declinations are the oracle's classical
//!   bhujamsa/Lagrange interpolation (`drik.declination_of_planets`),
//!   ported arithmetically. The sidereal + ayanamsa longitude is
//!   normalized mod 360 before the north/south sign class and bhujamsa
//!   are taken; PyJHora compares the unnormalised sum against
//!   `[0, 180)`, which flips the sign when the sum crosses 360° (e.g.
//!   Sun in late Pisces) — Rust follows the intended uninterrupted
//!   circle (documented correctness divergence). The ayanamsa added to
//!   sidereal longitudes is the exact backend ayanamsa (linear Lahiri
//!   fallback only for backends that do not expose one).
//! * All Python `round(x, 2)` sites are mirrored with a round-half-even
//!   helper ([`py_round2`]); Python floats would rarely differ.
//! * Classical correctness corrections (intentional divergences from
//!   PyJHora, with matching correction maps in `parity/check_strengths.py`):
//!   `_dig_bala` method 1 uses the shortest arc to the powerless-house
//!   cusp (wrapped to <=180 degrees) so dig bala is always in [0, 60]
//!   shashtiamsas (PyJHora's un-wrapped `abs(cusp - lon)/3` can exceed
//!   60); `_paksha_bala` wraps the Sun/Moon separation to <=180 degrees
//!   before dividing by 3 so paksha bala stays in [0, 60] and malefics
//!   do not become negative (PyJHora can produce >60 and negative
//!   values). `_ayana_bala` also wraps the tropical longitude mod 360
//!   as noted above.
//! * Python quirks are mirrored literally where they affect values,
//!   including: `_sapthavargaja_bala1` actually calls
//!   `_sapthavargaja_bala_2` (dynamic compound relations from the
//!   rasi chart, STATIC sign lords from `_house_owners_list` — the
//!   Scorpio/Aquarius "stronger planet" override of
//!   `house_owner_from_planet_positions` is not on this path, and the
//!   static `compound_planet_relations` matrix is used only by the
//!   dead `_sapthavargaja_bala_1` twin); `pancha_vargeeya_bala` zips
//!   over the drekkana/navamsa DICTS, so it adds their keys (the
//!   planet ids) instead of their values; `divisional_chart` D2 is
//!   the parivritti-even-reverse hora (method 1 default) whereas the
//!   sapthavargaja D2 uses traditional hora (`chart_method=2`) — both
//!   are ported, in their respective call sites; `_bhava_drik_bala`
//!   compares 1-based house numbers against ascendant-relative
//!   0-based aspect offsets, and tests the HOUSE index
//!   (not the planet) against the malefic planet ids; `bhava_bala`
//!   zips its three components (truncating to the shortest, which is
//!   12 in practice because the bhava-dig ranges tile the circle).
//!
//! Planet ids follow the engine convention everywhere: 0=Sun ..
//! 6=Saturn, 7=Rahu, 8=Ketu.

use std::collections::BTreeMap;

use jyotish_core::{sign_of_longitude, varga_sign};
use jyotish_ephem::Ephemeris;
use jyotish_panchanga::{gmst_deg, lahiri_ayanamsa_deg, tithi_index};

/// Planet display names, ids 0..=8 (mirrors `app/service.py:PLANETS`).
pub const PLANET_NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

const SUN: usize = 0;
const MOON: usize = 1;
const MARS: usize = 2;
const MERCURY: usize = 3;
const JUPITER: usize = 4;
const VENUS: usize = 5;
const SATURN: usize = 6;

// ---------------------------------------------------------------------
// Constant tables (jhora/const.py unless noted; values verified
// against the oracle module at port time).
// ---------------------------------------------------------------------

/// `const.house_strengths_of_planets` (9x12, rows Sun..Ketu).
/// Codes: 0 debilitated .. 1 enemy, 2 neutral-ish, 3 friend,
/// 4 exalted, 5 own sign (`_OWNER_RULER`).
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

/// `const._FRIEND` etc. strength codes used by the bala formulas.
const FRIEND: i32 = 3;
const ENEMY: i32 = 1;
const OWNER_RULER: i32 = 5;

/// `const.house_owners` / `const._house_owners_list`: sign -> lord
/// planet id (STATIC lords; the Scorpio/Aquarius stronger-planet
/// override is not used on the sapthavargaja path — see
/// `_sapthavargaja_bala_2`).
const HOUSE_OWNERS: [usize; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// `const.moola_trikona_of_planets` (only ids 0..6 are consulted).
const MOOLA_TRKONA: [usize; 9] = [4, 1, 0, 5, 8, 6, 10, 5, 11];

/// `const.neutral_planets` (natural neutrals, ids 0..8), used by the
/// dynamic compound-relationship computation.
const NEUTRAL_PLANETS: [&[usize]; 9] = [
    &[3, 8],
    &[2, 4, 5, 6, 7, 8],
    &[5, 6, 7, 8],
    &[2, 4, 6, 7],
    &[6, 8],
    &[2, 4, 8],
    &[4],
    &[3, 4, 8],
    &[1, 3, 4, 7],
];

/// `const.sapthavargaja_factors`.
const SAPTHAVARGAJA_FACTORS: [u32; 7] = [1, 2, 3, 7, 9, 12, 30];

/// `const.planet_deep_debilitation_longitudes` (Sun..Saturn).
const DEEP_DEBIL_LONG: [f64; 7] = [190.0, 213.0, 118.0, 345.0, 275.0, 177.0, 20.0];

/// `const.hadda_points` = [own, friend, enemy].
const HADDA_POINTS: [f64; 3] = [15.0, 7.5, 3.75];

/// `const.hadda_lords`: per sign, (planet id, last degree in sign).
/// Index 10 (Aquarius) really ends at 50 in the oracle (only matters
/// for degrees above 30, which cannot occur).
const HADDA_LORDS: [[[usize; 2]; 5]; 12] = [
    [[4, 6], [5, 12], [3, 20], [2, 25], [6, 30]],
    [[5, 8], [3, 14], [5, 22], [6, 27], [2, 30]],
    [[3, 6], [5, 12], [4, 17], [2, 24], [6, 30]],
    [[2, 7], [5, 13], [3, 19], [4, 26], [6, 30]],
    [[4, 6], [5, 11], [6, 18], [3, 24], [2, 30]],
    [[3, 7], [5, 17], [4, 21], [2, 28], [6, 30]],
    [[6, 6], [3, 14], [4, 21], [5, 28], [2, 30]],
    [[2, 7], [5, 11], [3, 19], [4, 24], [6, 30]],
    [[4, 12], [5, 17], [3, 21], [2, 26], [6, 30]],
    [[3, 7], [4, 14], [5, 22], [6, 26], [2, 30]],
    [[3, 7], [5, 13], [4, 20], [2, 25], [6, 50]],
    [[5, 12], [4, 16], [3, 19], [2, 28], [6, 30]],
];

/// `const.friendly_planets` (natural friends, ids 0..8).
const FRIENDLY_PLANETS: [&[usize]; 9] = [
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

/// `const.enemy_planets` (natural enemies, ids 0..8).
const ENEMY_PLANETS: [&[usize]; 9] = [
    &[5, 6, 7],
    &[],
    &[3],
    &[1, 8],
    &[3, 5, 7],
    &[0, 1],
    &[0, 1, 2, 8],
    &[0, 1, 2],
    &[5, 6],
];

/// `const.dreshkon_bala_list`: degree-in-sign decade (0,1,2) -> planets.
const DRESHKON_BALA_LIST: [&[usize]; 3] = [&[0, 2, 4], &[3, 6], &[1, 5]];

const EVEN_SIGNS: [usize; 6] = [1, 3, 5, 7, 9, 11];
const ODD_SIGNS: [usize; 6] = [0, 2, 4, 6, 8, 10];
const MOVABLE_SIGNS: [usize; 4] = [0, 3, 6, 9];
const FIXED_SIGNS: [usize; 4] = [1, 4, 7, 10];
const DUAL_SIGNS: [usize; 4] = [2, 5, 8, 11];

/// `const.dig_bala_powerless_houses_of_planets` (house index 0..11).
const DIG_POWERLESS_HOUSES: [usize; 7] = [3, 9, 3, 6, 6, 9, 0];

/// `const.abdahipathi_weekdays` (starts Tuesday).
const ABDA_WEEKDAYS: [usize; 7] = [2, 3, 4, 5, 6, 0, 1];

/// `const.hora_bala_hora_order`.
const HORA_ORDER: [usize; 7] = [6, 4, 2, 0, 5, 3, 1];

/// `const.planets_disc_diameters` (Sun..Ketu).
const DISC_DIAMETERS: [f64; 9] = [-1.0, -1.0, 9.4, 6.6, 190.4, 16.6, 158.0, -1.0, -1.0];

/// `const.naisargika_bala[:7]`.
const NAISARGIKA: [f64; 7] = [60.0, 51.43, 17.14, 25.71, 34.29, 42.86, 8.57];

/// `const.shad_bala_factors` (required rupas per planet).
const SHAD_BALA_FACTORS: [f64; 7] = [5.0, 6.0, 5.0, 7.0, 6.5, 5.5, 5.0];

/// `const.minimum_bhava_bala_rupa`.
const MIN_BHAVA_RUPA: f64 = 7.0;

const NATURAL_BENEFICS: [usize; 2] = [4, 5];
const NATURAL_MALEFICS_EXCL_RK: [usize; 3] = [0, 2, 6];

/// `const.harsha_bala_houses` (Sun..Saturn, house-from-lagna offsets).
const HARSHA_HOUSES: [usize; 7] = [8, 2, 5, 0, 10, 11, 11];
const HARSHA_FEMININE_HOUSES: [usize; 6] = [0, 1, 2, 6, 7, 8];
const HARSHA_MASCULINE_HOUSES: [usize; 6] = [3, 4, 5, 9, 10, 11];
const FEMININE_PLANETS: [usize; 4] = [1, 3, 5, 6];
const MASCULINE_PLANETS: [usize; 3] = [0, 2, 4];

/// `const.house_lords_dict`: planet -> signs it owns (harsha rule 2).
const HOUSE_LORDS_DICT: [&[usize]; 7] = [&[4], &[3], &[0, 7], &[2, 5], &[8, 11], &[1, 6], &[9, 10]];

/// `const.graha_drishti` house offsets (1-based) per planet id.
const GRAHA_DRISHTI: [&[usize]; 9] = [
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

/// `_bhava_dig_bala` longitude-range categories (strength.py:1008),
/// in the oracle dict's iteration order: (kendra anchor, ranges).
const BHAVA_DIG_CATEGORIES: [(usize, &[(f64, f64)]); 4] = [
    (
        0,
        &[
            (60.0, 90.0),
            (150.0, 180.0),
            (180.0, 210.0),
            (240.0, 255.0),
            (300.0, 330.0),
        ],
    ),
    (3, &[(90.0, 120.0), (285.0, 300.0), (330.0, 360.0)]),
    (
        9,
        &[
            (0.0, 30.0),
            (30.0, 60.0),
            (120.0, 150.0),
            (255.0, 270.0),
            (270.0, 285.0),
        ],
    ),
    (6, &[(210.0, 240.0)]),
];

// Chesta epoch-table constants (strength.py:29-46).

/// JD of 1900-01-01 00:00 (`utils.julian_day_number((1900,1,1),(0,0,0))`).
const JD_EPOCH: f64 = 2415020.5;
const UJJAIN_LON: f64 = 76.0;
const MEAN_POS_AT_EPOCH: [f64; 7] = [257.4568, -1.0, 270.22, 164.0, 220.04, 328.51, 236.74];
const MEAN_SPEED_AT_EPOCH: [f64; 7] = [0.9856, -1.0, 0.524, 4.0923, 0.0831, 1.60215, 0.033439];
/// (sign, per-year, per-year^2 coefficient) per planet.
const CORRECTION_FACTORS: [(f64, f64, f64); 7] = [
    (1.0, 0.0, 0.0),
    (1.0, 0.0, 0.0),
    (1.0, 0.0, 0.0),
    (1.0, 6.67, -0.00133),
    (-1.0, 3.3, 0.0067),
    (-1.0, 5.0, 0.0001),
    (1.0, 5.0, 0.001),
];

/// `ujjain_epoch_table_for_planets` (strength.py:48-126), digits 1..9.
/// Rows for Sun/Moon/Mars have 4 columns; Mercury..Saturn have 5
/// (padded with 0 here; see [`UJAIN_ROW_LEN`]). The Moon row-9 last
/// value 11.1442389 is transcribed verbatim (oracle typo included).
const UJJAIN_TABLE: [[[f64; 5]; 9]; 7] = [
    // Sun
    [
        [0.9856, 98.5602, 265.6026, 136.0265, 0.0],
        [1.9712, 197.1205, 171.2053, 272.0531, 0.0],
        [2.9568, 295.6808, 76.8080, 48.0796, 0.0],
        [3.9424, 34.2411, 342.4106, 184.1062, 0.0],
        [4.9280, 132.8013, 248.0133, 320.1327, 0.0],
        [5.9136, 231.3616, 153.6159, 96.1593, 0.0],
        [6.8992, 329.9218, 59.2186, 232.1868, 0.0],
        [7.8848, 68.4821, 324.8212, 8.2124, 0.0],
        [8.8704, 167.0424, 230.4239, 144.2389, 0.0],
    ],
    // Moon
    [
        [0.9856, 98.5602, 265.6026, 136.0265, 0.0],
        [1.9712, 197.1205, 171.2053, 272.0531, 0.0],
        [2.9568, 295.6808, 76.8080, 48.0796, 0.0],
        [3.9424, 34.2411, 342.4106, 184.1062, 0.0],
        [4.9280, 132.8013, 248.0133, 320.1327, 0.0],
        [5.9136, 231.3616, 153.6159, 96.1593, 0.0],
        [6.8992, 329.9218, 59.2186, 232.1868, 0.0],
        [7.8848, 68.4821, 324.8212, 8.2124, 0.0],
        [8.8704, 167.0424, 230.4239, 11.1442389, 0.0],
    ],
    // Mars
    [
        [0.524, 52.40, 164.02, 200.19, 0.0],
        [1.048, 104.80, 328.04, 40.39, 0.0],
        [1.572, 157.21, 132.06, 240.58, 0.0],
        [2.096, 209.61, 296.08, 80.78, 0.0],
        [2.620, 262.01, 100.10, 280.97, 0.0],
        [3.144, 314.41, 264.12, 121.16, 0.0],
        [3.668, 6.81, 68.14, 321.36, 0.0],
        [4.192, 59.22, 232.15, 161.55, 0.0],
        [4.716, 111.62, 36.17, 1.74, 0.0],
    ],
    // Mercury
    [
        [4.09, 40.92, 49.23, 132.32, 243.18],
        [8.18, 81.84, 98.46, 264.64, 126.36],
        [12.28, 122.77, 147.70, 36.95, 9.54],
        [16.37, 163.69, 196.93, 169.27, 252.72],
        [20.46, 204.62, 246.16, 301.59, 135.90],
        [24.55, 245.54, 295.39, 73.91, 19.08],
        [28.65, 286.46, 344.62, 206.23, 262.26],
        [32.74, 327.38, 33.85, 338.54, 145.44],
        [36.83, 8.31, 83.09, 110.86, 28.63],
    ],
    // Jupiter
    [
        [0.08, 0.83, 8.31, 83.1, 110.96],
        [0.17, 1.66, 16.62, 166.19, 221.93],
        [0.25, 2.49, 24.93, 249.29, 332.89],
        [0.33, 3.32, 33.24, 332.39, 83.85],
        [0.41, 4.15, 41.55, 55.48, 194.82],
        [0.50, 4.99, 49.86, 138.58, 305.78],
        [0.58, 5.82, 58.17, 221.67, 56.74],
        [0.66, 6.65, 66.48, 304.77, 167.71],
        [0.75, 7.48, 74.79, 27.87, 278.67],
    ],
    // Venus
    [
        [1.60, 16.02, 160.21, 162.15, 181.46],
        [3.20, 32.04, 320.43, 324.29, 2.93],
        [4.81, 48.06, 120.64, 126.44, 184.39],
        [6.41, 64.09, 280.86, 288.59, 5.86],
        [8.01, 80.11, 81.07, 90.73, 187.32],
        [9.61, 96.13, 241.29, 252.88, 8.78],
        [11.21, 112.15, 41.50, 55.02, 190.25],
        [12.82, 128.17, 201.72, 217.17, 11.71],
        [14.42, 144.19, 1.93, 19.32, 193.18],
    ],
    // Saturn
    [
        [0.03, 0.33, 3.34, 33.44, 334.39],
        [0.07, 0.67, 6.69, 66.88, 308.79],
        [0.10, 1.00, 10.03, 100.32, 283.18],
        [0.13, 1.34, 13.38, 133.76, 257.57],
        [0.17, 1.67, 16.72, 167.20, 231.97],
        [0.20, 2.01, 20.06, 200.64, 206.36],
        [0.23, 2.34, 23.41, 234.08, 180.75],
        [0.27, 2.68, 26.75, 267.51, 155.14],
        [0.30, 3.01, 30.10, 300.95, 129.54],
    ],
];
const UJJAIN_ROW_LEN: [usize; 7] = [4, 4, 4, 5, 5, 5, 5];

// ---------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------

/// Python-style `round(x, ndigits)`. Rust's fixed-precision decimal
/// formatting uses the same correctly-rounded decimal conversion as
/// Python, avoiding binary scaling mismatches such as `9.945 -> 9.94`
/// or `-4.575000000000001 -> -4.57`.
fn py_round(x: f64, ndigits: i32) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let nd = ndigits.max(0) as usize;
    format!("{:.*}", nd, x).parse::<f64>().unwrap_or(x)
}

fn py_round2(x: f64) -> f64 {
    py_round(x, 2)
}

fn norm360(x: f64) -> f64 {
    x.rem_euclid(360.0)
}

fn validate_finite(name: &str, v: f64) -> Result<(), String> {
    if v.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must be finite, got {v}"))
    }
}

/// Local hour of day (0..24) for a local Julian day (JD fraction .5
/// at local midnight), mirroring `utils.jd_to_gregorian(jd)[3]`.
fn local_hour(jd_local: f64) -> f64 {
    (jd_local + 0.5).rem_euclid(1.0) * 24.0
}

fn local_jd_of_ut(jd_ut: f64, tz_hours: f64) -> f64 {
    jd_ut + tz_hours / 24.0
}

/// Days-from-civil (Howard Hinnant's algorithm); day 0 = 1970-01-01.
///
/// Valid proleptic-Gregorian dates in 1..=9999 route through
/// `jyotish_core::exact::civil_day_number`; out-of-range inputs keep
/// the signed fallback.
fn days_from_civil(y_in: i64, m: u32, d: u32) -> i64 {
    if (1..=9999).contains(&y_in) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return jyotish_core::exact::civil_day_number(y_in as u64, m as u64, d as u64) as i64
            - 719_468;
    }
    let mut y = y_in;
    if m <= 2 {
        y -= 1;
    }
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Civil-from-days (inverse of [`days_from_civil`]).
fn civil_from_days(z_in: i64) -> (i64, u32, u32) {
    let z = z_in + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    if m <= 2 {
        y += 1;
    }
    (y, m, d)
}

/// (year, month, day, local hour) of a local JD, mirroring
/// `utils.jd_to_gregorian` (Swiss `revjul` GREG_CAL) for the modern
/// date range the oracle is used in.
fn gregorian_of_jd_local(jd_local: f64) -> (i64, u32, u32, f64) {
    let days = (jd_local + 0.5).floor() as i64 - 2440588;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, local_hour(jd_local))
}

/// JD (local reckoning, fraction .5 at midnight) of a civil date's
/// midnight, mirroring `swe.julday(y, m, d, 0)`.
fn jd_midnight(y: i64, m: u32, d: u32) -> f64 {
    days_from_civil(y, m, d) as f64 + 2440587.5
}

fn is_leap_year(year: i64) -> bool {
    (year.rem_euclid(4) == 0 && year.rem_euclid(100) != 0) || year.rem_euclid(400) == 0
}

/// `_days_elapsed_since_base` (strength.py:526).
fn days_elapsed_since_base(year: i64, base_year: i64, base_days: i64) -> i64 {
    let total_years = year - base_year;
    let mut leap_years: i64 = 0;
    let mut y = base_year + 1;
    while y <= year {
        if is_leap_year(y) {
            leap_years += 1;
        }
        y += 1;
    }
    let non_leap_years = total_years - leap_years;
    base_days + leap_years * 366 + non_leap_years * 365
}

/// `_py_vaara(jd)` (strength.py via `drik._vaara`, flag
/// `use_aharghana_for_vaara_calcuation == False`):
/// `int(ceil(jd + 1) % 7)` on the local JD.
fn py_vaara(jd_local: f64) -> usize {
    ((jd_local + 1.0).ceil() as i64).rem_euclid(7) as usize
}

// ---------------------------------------------------------------------
// Output types (mirror app/service.py strength_block shapes)
// ---------------------------------------------------------------------

/// One planet's shadbala row. Field order/names mirror the service
/// labels: sthana, kaala, dig, cheshta, naisargika, drik,
/// total_shashtiamsa, total_rupas, strength_ratio_raw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadbalaRow {
    pub sthana_bala: f64,
    pub kaala_bala: f64,
    pub dig_bala: f64,
    pub cheshta_bala: f64,
    pub naisargika_bala: f64,
    pub drik_bala: f64,
    pub total_shashtiamsa: f64,
    pub total_rupas: f64,
    pub strength_ratio_raw: f64,
}

/// Shadbala for Sun..Saturn, keyed by planet name (`service.py`
/// shapes its dict in Sun..Saturn order; Rust uses a BTreeMap).
#[derive(Debug, Clone, PartialEq)]
pub struct ShadbalaSet {
    pub per_planet: BTreeMap<String, ShadbalaRow>,
}

/// One house's bhava-bala row (service transposes the engine's
/// 3x12 matrix into these per-house triples).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BhavaBalaRow {
    pub house: u8,
    pub total_shashtiamsa: f64,
    pub rupas: f64,
    pub ratio_raw: f64,
}

/// Bhava bala per house, houses 1..=12 (fewer only if the oracle's
/// zip-truncation in `bhava_bala` ever produces fewer).
#[derive(Debug, Clone, PartialEq)]
pub struct BhavaBalaSet {
    pub per_house: Vec<BhavaBalaRow>,
}

/// One house's bhava-drishti value (`service.py` shape
/// `[{"house": i+1, "value": v}]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BhavaDrishtiRow {
    pub house: u8,
    pub value: f64,
}

// ---------------------------------------------------------------------
// Chart context
// ---------------------------------------------------------------------

/// Resolved chart inputs: planet longitudes plus the explicit lagna.
struct Ctx {
    jd_ut: f64,
    jd_local: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
    lons: [f64; 9],
    /// Exact backend ayanamsa (degrees) at `jd_ut`, or the documented
    /// linear-Lahiri fallback for backends that do not expose one.
    ayanamsa: f64,
    /// Cached benefic/malefic planet-id lists (resolved once per chart;
    /// depends only on the planet longitudes and lagna).
    benefics: Vec<usize>,
    malefics: Vec<usize>,
    /// Cached KP/Placidus house cusps (houses 1..=12), when a cusp-needing
    /// constructor populated them.
    kp_cusps: Option<[f64; 12]>,
}

impl Ctx {
    fn new<E: Ephemeris>(
        eph: &E,
        jd_ut: f64,
        tz_hours: f64,
        lat_deg: f64,
        lon_deg: f64,
        lagna_deg: f64,
    ) -> Result<Ctx, String> {
        validate_finite("jd_ut", jd_ut)?;
        validate_finite("tz_hours", tz_hours)?;
        validate_finite("lat_deg", lat_deg)?;
        validate_finite("lon_deg", lon_deg)?;
        validate_finite("lagna_deg", lagna_deg)?;
        if !(-90.0..=90.0).contains(&lat_deg) {
            return Err(format!("lat_deg must be in -90..=90, got {lat_deg}"));
        }
        let mut lons = [0.0; 9];
        for (p, slot) in lons.iter_mut().enumerate() {
            let lon = eph.planet_longitude(jd_ut, p as u8)?;
            validate_finite("ephemeris longitude", lon)?;
            *slot = norm360(lon);
        }
        let ayanamsa = eph
            .ayanamsa_deg(jd_ut)
            .unwrap_or_else(|| lahiri_ayanamsa_deg(jd_ut));
        let lagna_deg = norm360(lagna_deg);
        let (benefics, malefics) = compute_benefics_and_malefics(&lons, lagna_deg);
        Ok(Ctx {
            jd_ut,
            jd_local: local_jd_of_ut(jd_ut, tz_hours),
            tz_hours,
            lat_deg,
            lon_deg,
            lagna_deg,
            lons,
            ayanamsa,
            benefics,
            malefics,
            kp_cusps: None,
        })
    }

    /// Context without tz/lat/lon requirements beyond what the caller
    /// supplies (for longitude-only functions).
    fn longitudes_only<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<Ctx, String> {
        Ctx::new(eph, jd_ut, 0.0, 0.0, 0.0, 0.0)
    }

    /// Longitude-only context carrying a real lagna (for `drik_bala`'s
    /// Mercury tie-break; no synthetic Aries lagna).
    fn longitudes_with_lagna<E: Ephemeris>(
        eph: &E,
        jd_ut: f64,
        lagna_deg: f64,
    ) -> Result<Ctx, String> {
        Ctx::new(eph, jd_ut, 0.0, 0.0, 0.0, lagna_deg)
    }

    /// Populate cached KP/Placidus cusps from `eph.houses`, with an
    /// equivalent longitude inferred from the supplied lagna when the
    /// place is known.
    fn with_place_cusps<E: Ephemeris>(mut self, eph: &E) -> Ctx {
        self.kp_cusps = Some(resolve_kp_cusps(
            eph,
            self.jd_ut,
            self.lat_deg,
            Some(self.lon_deg),
            self.lagna_deg,
            self.ayanamsa,
        ));
        self
    }

    /// Populate cached KP/Placidus cusps from `eph.houses`, recovering an
    /// equivalent geographic longitude from the supplied lagna (for
    /// functions whose signature has no longitude parameter).
    fn with_lagna_cusps<E: Ephemeris>(mut self, eph: &E) -> Ctx {
        self.kp_cusps = Some(resolve_kp_cusps(
            eph,
            self.jd_ut,
            self.lat_deg,
            None,
            self.lagna_deg,
            self.ayanamsa,
        ));
        self
    }

    /// Cached KP/Placidus cusps, falling back to the true-obliquity
    /// anchored construction if this context did not resolve them.
    fn kp_cusps(&self) -> [f64; 12] {
        self.kp_cusps.unwrap_or_else(|| {
            bhaava_madhya_kp_anchored(
                self.jd_ut,
                self.lat_deg,
                self.lagna_deg,
                self.ayanamsa,
            )
        })
    }

    fn sign_deg(&self, planet: usize) -> (usize, f64) {
        sign_of_longitude(self.lons[planet])
    }

    fn lagna_sign_deg(&self) -> (usize, f64) {
        sign_of_longitude(self.lagna_deg)
    }

    /// (sign, degree-in-part) of every planet in divisional chart
    /// `factor`, and of the lagna, via `jyotish_core::varga_sign`.
    fn varga_chart(&self, factor: u32) -> ChartPos {
        let mut signs = [0usize; 9];
        for p in 0..9 {
            signs[p] = varga_sign(self.lons[p], factor).0;
        }
        let ls = varga_sign(self.lagna_deg, factor).0;
        ChartPos {
            signs,
            lagna_sign: ls,
        }
    }

    /// Traditional Parasara Le/Cn hora signs (method 2). Used by
    /// `_sapthavargaja_bala` (`hora_chart(chart_method=2)`); core
    /// `varga_sign(lon, 2)` is the JHora/PyJHora default method 1
    /// (`D-2 (US)`, parivritti-even-reverse).
    fn traditional_d2_chart(&self) -> ChartPos {
        let sign_of = |lon: f64| -> usize {
            let (rasi, deg) = sign_of_longitude(lon);
            let odd = rasi.is_multiple_of(2);
            let seg = if deg < 15.0 { 0 } else { 1 };
            let sun_hora = (odd && seg == 0) || (!odd && seg == 1);
            if sun_hora { 4 } else { 3 }
        };
        let mut signs = [0usize; 9];
        for p in 0..9 {
            signs[p] = sign_of(self.lons[p]);
        }
        ChartPos {
            signs,
            lagna_sign: sign_of(self.lagna_deg),
        }
    }

    /// `charts.divisional_chart(factor)` signs/degs. Identical to
    /// [`Ctx::varga_chart`] except factor 2, where the oracle's
    /// default hora method (1) is the parivritti-even-reverse hora
    /// (`utils.parivritti_even_reverse(2)`), NOT the traditional
    /// Leo/Cancer hora that `_sapthavargaja_bala1` uses explicitly
    /// (`hora_chart(chart_method=2)`) and that core `varga_sign(.,2)`
    /// implements.
    fn divisional_chart(&self, factor: u32) -> ChartPos {
        if factor != 2 {
            return self.varga_chart(factor);
        }
        let parivritti_d2 = |lon: f64| -> (usize, f64) {
            let (rasi, deg) = sign_of_longitude(lon);
            let hora = if deg < 15.0 { 0usize } else { 1usize };
            // utils.parivritti_even_reverse(2): walk even signs in
            // pairs, hora ascending for the even sign and descending
            // for the odd sign, varga signs counting up mod 12.
            let mut hs = 0usize;
            let mut found = 0usize;
            let mut r = 0usize;
            while r < 12 {
                for h in 0..2usize {
                    if r == rasi && h == hora {
                        found = hs;
                    }
                    hs = (hs + 1) % 12;
                }
                for h in (0..2usize).rev() {
                    if r + 1 == rasi && h == hora {
                        found = hs;
                    }
                    hs = (hs + 1) % 12;
                }
                r += 2;
            }
            let mut d_long = (deg * 2.0) % 30.0;
            if EVEN_SIGNS.contains(&rasi) {
                // const.even_signs = [1,3,5,7,9,11] (0-based odd idx)
                d_long = 30.0 - d_long;
                if d_long >= 30.0 {
                    d_long -= 30.0;
                }
            }
            (found, d_long)
        };
        let mut signs = [0usize; 9];
        for p in 0..9 {
            signs[p] = parivritti_d2(self.lons[p]).0;
        }
        let ls = parivritti_d2(self.lagna_deg).0;
        ChartPos {
            signs,
            lagna_sign: ls,
        }
    }
}

/// A divisional-chart snapshot: per-planet signs plus the lagna's
/// sign in that chart. (The oracle's degree-in-part values are not
/// needed by any ported formula: every divisional use here is
/// sign-based, and D1 degrees come from `sign_deg`.)
#[derive(Debug, Clone, Copy)]
struct ChartPos {
    signs: [usize; 9],
    lagna_sign: usize,
}

// ---------------------------------------------------------------------
// House cusps (Placidus; backend houses when available, anchored fallback)
// ---------------------------------------------------------------------

fn ecliptic_ra_dec(lam_rad: f64, eps: f64) -> (f64, f64) {
    let dec = (eps.sin() * lam_rad.sin()).asin();
    let ra = (eps.cos() * lam_rad.sin()).atan2(lam_rad.cos());
    (ra, dec)
}

fn lam_from_ra(ra_rad: f64, eps: f64) -> f64 {
    (ra_rad.sin() / eps.cos()).atan2(ra_rad.cos())
}

fn signed_deg_diff(from: f64, to: f64) -> f64 {
    (to - from + 180.0).rem_euclid(360.0) - 180.0
}

/// Lunisolar nutation `(dpsi, deps)` in degrees at `jd_ut` using the
/// Meeus 4-term low-precision series (mirrors the panchanga crate's
/// apparent-frame helper; used only for the no-houses fallback).
fn nutation_deg(jd_ut: f64) -> (f64, f64) {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let d = (297.85036 + 445267.111480 * t - 0.0019142 * t * t + t.powi(3) / 189474.0)
        .to_radians();
    let f = (93.27191 + 483202.017538 * t - 0.0036825 * t * t + t.powi(3) / 3272700.0)
        .to_radians();
    let om = (125.04452 - 1934.136261 * t + 0.0020708 * t * t + t.powi(3) / 450000.0)
        .to_radians();
    let dpsi_as = -17.20 * om.sin()
        - 1.32 * (2.0 * f - 2.0 * d + 2.0 * om).sin()
        - 0.23 * (2.0 * f + 2.0 * om).sin()
        + 0.21 * (2.0 * om).sin();
    let deps_as = 9.20 * om.cos()
        + 0.57 * (2.0 * f - 2.0 * d + 2.0 * om).cos()
        + 0.10 * (2.0 * f + 2.0 * om).cos()
        - 0.09 * (2.0 * om).cos();
    (dpsi_as / 3600.0, deps_as / 3600.0)
}

/// Mean obliquity of the ecliptic (deg), Meeus polynomial in Julian
/// centuries from J2000.0.
fn mean_obliquity_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    (84381.448 - 46.8150 * t - 0.00059 * t * t + 0.001813 * t.powi(3)) / 3600.0
}

/// Apparent obliquity (deg): mean obliquity + nutation in obliquity.
fn apparent_obliquity_deg(jd_ut: f64) -> f64 {
    mean_obliquity_deg(jd_ut) + nutation_deg(jd_ut).1
}

/// Placidus cusps (sidereal longitudes, houses 1..=12) anchored on
/// `lagna_deg`, converting through the profile's exact ayanamsa at
/// `jd_ut`. Fallback for ephemeris backends without a `houses`
/// capability: uses the date-dependent apparent obliquity and bisection
/// on the semi-arc division; falls back to equal-house cusps from the
/// lagna when the Placidus geometry is undefined (polar latitudes).
fn bhaava_madhya_kp_anchored(
    jd_ut: f64,
    lat_deg: f64,
    lagna_deg: f64,
    ayanamsa: f64,
) -> [f64; 12] {
    let lagna = norm360(lagna_deg);
    let equal = |lagna: f64| -> [f64; 12] {
        let mut c = [0.0; 12];
        for (h, slot) in c.iter_mut().enumerate() {
            *slot = norm360(lagna + 30.0 * h as f64);
        }
        c
    };
    let ayan = ayanamsa;
    let eps = apparent_obliquity_deg(jd_ut).to_radians();
    let phi = lat_deg.to_radians();
    let asc_trop = norm360(lagna + ayan);
    let (ra_asc, dec_asc) = ecliptic_ra_dec(asc_trop.to_radians(), eps);
    let arg = -phi.tan() * dec_asc.tan();
    if !arg.is_finite() || !(-1.0..=1.0).contains(&arg) {
        return equal(lagna);
    }
    let dsa_asc = arg.acos();
    let theta = ra_asc - dsa_asc;
    let mc_deg = norm360(lam_from_ra(theta, eps).to_degrees());
    let fwd = |from: f64, to: f64| (to - from).rem_euclid(360.0);
    let d_mc_asc = fwd(mc_deg, asc_trop);
    let ic_deg = norm360(mc_deg + 180.0);
    let d_asc_ic = fwd(asc_trop, ic_deg);
    if d_mc_asc == 0.0 || d_mc_asc >= 180.0 || d_asc_ic == 0.0 || d_asc_ic >= 180.0 {
        return equal(lagna);
    }
    // kind: 0 => DSA/3 (H11), 1 => 2*DSA/3 (H12),
    //       2 => DSA+NSA/3 (H2), 3 => DSA+2*NSA/3 (H3)
    let cusp = |start_deg: f64, delta_deg: f64, kind: u32| -> Option<f64> {
        let lo0 = start_deg.to_radians();
        let hi0 = (start_deg + delta_deg).to_radians();
        let g = |lam: f64| -> f64 {
            let (ra, dec) = ecliptic_ra_dec(lam, eps);
            let mut rel = (ra - theta).rem_euclid(2.0 * std::f64::consts::PI);
            // At the bracket start `ra - theta` can be a hair negative
            // due to rounding; rem_euclid then yields 2*pi - eps and the
            // sign test rejects the valid bracket. Map that wrap to 0.
            if rel > 2.0 * std::f64::consts::PI - 1e-9 {
                rel = 0.0;
            }
            let a = (-phi.tan() * dec.tan()).clamp(-1.0, 1.0);
            let dsa = a.acos();
            let nsa = std::f64::consts::PI - dsa;
            let target = match kind {
                0 => dsa / 3.0,
                1 => 2.0 * dsa / 3.0,
                2 => dsa + nsa / 3.0,
                _ => dsa + 2.0 * nsa / 3.0,
            };
            rel - target
        };
        if g(lo0) > 0.0 || g(hi0) < 0.0 {
            return None;
        }
        let (mut lo, mut hi) = (lo0, hi0);
        for _ in 0..100 {
            let mid = 0.5 * (lo + hi);
            if g(mid) > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
            if hi - lo < 1e-12 {
                break;
            }
        }
        Some(norm360((0.5 * (lo + hi)).to_degrees()))
    };
    let h11 = cusp(mc_deg, d_mc_asc, 0);
    let h12 = cusp(mc_deg, d_mc_asc, 1);
    let h2 = cusp(asc_trop, d_asc_ic, 2);
    let h3 = cusp(asc_trop, d_asc_ic, 3);
    let (h2, h3, h11, h12) = match (h2, h3, h11, h12) {
        (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
        _ => return equal(lagna),
    };
    let trop = [
        asc_trop,
        h2,
        h3,
        ic_deg,
        norm360(h11 + 180.0),
        norm360(h12 + 180.0),
        norm360(asc_trop + 180.0),
        norm360(h2 + 180.0),
        norm360(h3 + 180.0),
        mc_deg,
        h11,
        h12,
    ];
    let mut bm = [0.0; 12];
    for (h, slot) in bm.iter_mut().enumerate() {
        *slot = norm360(trop[h] - ayan);
    }
    bm[0] = lagna;
    bm[6] = norm360(lagna + 180.0);
    bm
}

/// Local sidereal time (deg, 0..360) that puts a given tropical
/// ascendant longitude on the eastern horizon at `lat_deg`: inverse of
/// the Placidus ascendant/MC relation `theta = RA(asc) - DSA(asc)`.
fn sidereal_time_for_asc_deg(
    asc_sidereal_deg: f64,
    ayanamsa: f64,
    lat_deg: f64,
    jd_ut: f64,
) -> Option<f64> {
    let eps = apparent_obliquity_deg(jd_ut).to_radians();
    let phi = lat_deg.to_radians();
    let asc_trop = norm360(asc_sidereal_deg + ayanamsa).to_radians();
    let (ra_asc, dec_asc) = ecliptic_ra_dec(asc_trop, eps);
    let arg = -phi.tan() * dec_asc.tan();
    if !arg.is_finite() || !(-1.0..=1.0).contains(&arg) {
        return None;
    }
    Some(norm360((ra_asc - arg.acos()).to_degrees()))
}

/// Backend `Ephemeris::houses(..., b'P')` cusps for a known place.
/// `None` when the backend has no houses capability / errors or its
/// ascendant disagrees materially with the caller-supplied lagna.
fn kp_cusps_from_backend_place<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
    _ayanamsa: f64,
) -> Option<[f64; 12]> {
    let lagna = norm360(lagna_deg);
    let result = eph.houses(jd_ut, lat_deg, lon_deg, b'P')?.ok()?;
    let mut cusps = result.cusps_deg;
    if signed_deg_diff(cusps[0], lagna).abs() > 0.5 {
        return None;
    }
    // Keep the explicit lagna the single source of truth for the
    // ascendant/descendant axis (tolerance-level differences only).
    cusps[0] = lagna;
    cusps[6] = norm360(lagna + 180.0);
    Some(cusps)
}

/// Backend `Ephemeris::houses(..., b'P')` cusps for functions whose
/// signature supplies only the sidereal lagna, no geographic longitude:
/// infer an equivalent longitude whose Placidus ascendant equals
/// `lagna_deg` (Placidus geometry depends only on local sidereal time,
/// latitude and obliquity, so any longitude yielding the same lagna
/// gives the same cusps).
fn kp_cusps_from_backend_lagna<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lagna_deg: f64,
    ayanamsa: f64,
) -> Option<[f64; 12]> {
    let lagna = norm360(lagna_deg);
    if lat_deg.abs() >= 90.0 {
        return None;
    }
    let theta_target = sidereal_time_for_asc_deg(lagna, ayanamsa, lat_deg, jd_ut)?;
    let dpsi = nutation_deg(jd_ut).0;
    let eps = apparent_obliquity_deg(jd_ut).to_radians();
    let gast = (gmst_deg(jd_ut) + dpsi * eps.cos()).rem_euclid(360.0);
    let mut lon = signed_deg_diff(gast, theta_target);
    for _ in 0..4 {
        let result = eph.houses(jd_ut, lat_deg, lon, b'P')?.ok()?;
        let theta_cur = sidereal_time_for_asc_deg(
            result.cusps_deg[0],
            ayanamsa,
            lat_deg,
            jd_ut,
        )?;
        let delta = signed_deg_diff(theta_cur, theta_target);
        if delta.abs() < 1e-3 {
            let mut cusps = result.cusps_deg;
            cusps[0] = lagna;
            cusps[6] = norm360(lagna + 180.0);
            return Some(cusps);
        }
        lon += delta;
    }
    None
}

/// Resolve KP/Placidus cusps: backend `houses(b'P')` if available,
/// otherwise the true-obliquity anchored fallback.
fn resolve_kp_cusps<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: Option<f64>,
    lagna_deg: f64,
    ayanamsa: f64,
) -> [f64; 12] {
    let resolved = match lon_deg {
        Some(lon) => {
            kp_cusps_from_backend_place(eph, jd_ut, lat_deg, lon, lagna_deg, ayanamsa)
        }
        None => kp_cusps_from_backend_lagna(eph, jd_ut, lat_deg, lagna_deg, ayanamsa),
    };
    resolved.unwrap_or_else(|| {
        bhaava_madhya_kp_anchored(jd_ut, lat_deg, lagna_deg, ayanamsa)
    })
}

/// Sripati cusps from KP cusps (`drik.bhaava_madhya_sripathi`,
/// method 2): trisect each quadrant between kendra cusps.
fn bhaava_madhya_sripathi(bm_in: [f64; 12]) -> [f64; 12] {
    let mut bm = bm_in;
    let bmf = [0usize, 3, 6, 9, 12];
    // Python iterates bmf[1:] = [3, 6, 9, 12] (four quadrants).
    for ib in 1..=4 {
        let bi1 = bmf[ib - 1] % 12;
        let bi2 = bmf[ib] % 12;
        let b1 = bm[bi1];
        let mut b2 = bm[bi2];
        if b2 < b1 {
            b2 += 360.0;
        }
        let bd = (b2 - b1).abs() / 3.0;
        bm[(bi1 + 1) % 12] = norm360(bm[bi1] + bd);
        bm[(bi2 + 11) % 12] = norm360(bm[bi2] - bd);
    }
    bm
}

// ---------------------------------------------------------------------
// Sunrise/sunset events (local hours)
// ---------------------------------------------------------------------

struct SunEvents {
    sunrise_h: f64,
    sunset_h: f64,
    tomorrow_sunrise_h: f64,
    prev_sunset_h: f64,
}

fn sun_events<E: Ephemeris>(eph: &E, ctx: &Ctx) -> Result<SunEvents, String> {
    let tz = ctx.tz_hours;
    let hour_ut = |jd_ut: f64| local_hour(local_jd_of_ut(jd_ut, tz));
    let sunrise = jyotish_panchanga::sunrise_jd_ut(eph, ctx.jd_ut, ctx.lat_deg, ctx.lon_deg, tz)?;
    let sunset = jyotish_panchanga::sunset_jd_ut(eph, ctx.jd_ut, ctx.lat_deg, ctx.lon_deg, tz)?;
    let tomorrow_sunrise =
        jyotish_panchanga::sunrise_jd_ut(eph, ctx.jd_ut + 1.0, ctx.lat_deg, ctx.lon_deg, tz)?;
    let prev_sunset =
        jyotish_panchanga::sunset_jd_ut(eph, ctx.jd_ut - 1.0, ctx.lat_deg, ctx.lon_deg, tz)?;
    Ok(SunEvents {
        sunrise_h: hour_ut(sunrise),
        sunset_h: hour_ut(sunset),
        tomorrow_sunrise_h: hour_ut(tomorrow_sunrise),
        prev_sunset_h: hour_ut(prev_sunset),
    })
}

/// `drik.midnight(jd, place)` local-hour offset (strength.py via
/// `_nathonnath_bala`): midpoint of previous sunset and today's
/// sunrise hours, folded by 12.
fn midnight_hour(ev: &SunEvents) -> f64 {
    let mnhl = 0.5 * (ev.sunrise_h + ev.prev_sunset_h);
    if mnhl < 12.0 {
        12.0 - mnhl
    } else {
        mnhl - 12.0
    }
}

// ---------------------------------------------------------------------
// Benefics / malefics (charts.benefics_and_malefics, method 2,
// exclude_rahu_ketu=True as used by _paksha_bala and _drik_bala)
// ---------------------------------------------------------------------

fn compute_benefics_and_malefics(
    lons: &[f64; 9],
    lagna_deg: f64,
) -> (Vec<usize>, Vec<usize>) {
    let mut benefics: Vec<usize> = NATURAL_BENEFICS.to_vec();
    let mut malefics: Vec<usize> = NATURAL_MALEFICS_EXCL_RK.to_vec();
    let tithi = tithi_index(lons[SUN], lons[MOON]);
    if tithi > 15 {
        malefics.push(MOON);
    } else {
        benefics.push(MOON);
    }
    let sign_deg = |p: usize| sign_of_longitude(lons[p]);
    // Python compares against planet_positions[4] (Mercury's sign),
    // despite the mars_* variable names in the oracle.
    let (merc_sign, merc_deg) = sign_deg(MERCURY);
    let ben_count = benefics
        .iter()
        .filter(|&&p| sign_deg(p).0 == merc_sign)
        .count();
    let mal_count = malefics
        .iter()
        .filter(|&&p| sign_deg(p).0 == merc_sign)
        .count();
    if (ben_count == 0 && mal_count == 0) || ben_count > mal_count {
        benefics.push(MERCURY);
    } else if mal_count > ben_count {
        malefics.push(MERCURY);
    } else {
        // Tie: planet closest (by degree-in-sign) to Mercury among
        // the occupants of Mercury's sign, lagna first in oracle
        // order, decides; `None`/lagna/nodes count as malefic-side.
        let (lagna_sign, lagna_deg_in_sign) = sign_of_longitude(lagna_deg);
        let mut candidates: Vec<Option<usize>> = Vec::new();
        let mut cand_degs: Vec<f64> = Vec::new();
        if lagna_sign == merc_sign {
            candidates.push(None); // 'L'
            cand_degs.push(lagna_deg_in_sign);
        }
        for p in 0..9 {
            if p == MERCURY {
                continue;
            }
            let (s, d) = sign_deg(p);
            if s == merc_sign {
                candidates.push(Some(p));
                cand_degs.push(d);
            }
        }
        let mut closest: Option<usize> = None;
        let mut best = f64::INFINITY;
        for (cand, deg) in candidates.iter().zip(cand_degs.iter()) {
            let diff = (deg - merc_deg).abs();
            if diff < best {
                best = diff;
                closest = *cand;
            }
        }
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

fn benefics_and_malefics(ctx: &Ctx) -> (&[usize], &[usize]) {
    (&ctx.benefics, &ctx.malefics)
}

// ---------------------------------------------------------------------
// Sthana bala components
// ---------------------------------------------------------------------

fn uchcha_bala(ctx: &Ctx) -> [f64; 7] {
    // Saravali formula (const.use_saravali_formula_for_uccha_bala).
    let mut ub = [0.0; 7];
    for p in 0..7 {
        let p_long = ctx.lons[p];
        let mut pd = (p_long + 360.0 - DEEP_DEBIL_LONG[p]) % 360.0;
        if pd > 180.0 {
            pd = 360.0 - pd;
        }
        ub[p] = py_round2(pd / 3.0);
    }
    ub
}

/// Dynamic compound relationships (`house._get_compound_relationships_of_planets`
/// on the rasi chart): codes 0..4 = adhishathru, shathru, sama,
/// mithra, adhimitra. Temporary friends sit in signs at offsets
/// [1,2,3,9,10,11] from the planet's sign, temporary enemies at
/// [0,4,5,6,7,8] (`const.temporary_{friend,enemy}_raasi_positions`);
/// the lagna token and the planet itself are excluded.
fn compound_relationships(ctx: &Ctx) -> [[i32; 9]; 9] {
    const TEMP_FRIEND_OFF: [usize; 6] = [1, 2, 3, 9, 10, 11];
    const TEMP_ENEMY_OFF: [usize; 6] = [0, 4, 5, 6, 7, 8];
    let signs: [usize; 9] = core::array::from_fn(|p| ctx.sign_deg(p).0);
    let mut tf = [[false; 9]; 9];
    let mut te = [[false; 9]; 9];
    for p in 0..9 {
        for q in 0..9 {
            if q == p {
                continue;
            }
            let off = (signs[q] + 12 - signs[p]) % 12;
            if TEMP_FRIEND_OFF.contains(&off) {
                tf[p][q] = true;
            }
            if TEMP_ENEMY_OFF.contains(&off) {
                te[p][q] = true;
            }
        }
    }
    let mut cr = [[0i32; 9]; 9];
    for p in 0..9 {
        for q in 0..9 {
            if p == q {
                continue;
            }
            cr[p][q] = if FRIENDLY_PLANETS[p].contains(&q) && tf[p][q] {
                4
            } else if (FRIENDLY_PLANETS[p].contains(&q) && te[p][q])
                || (ENEMY_PLANETS[p].contains(&q) && tf[p][q])
            {
                2
            } else if NEUTRAL_PLANETS[p].contains(&q) && tf[p][q] {
                3
            } else if NEUTRAL_PLANETS[p].contains(&q) && te[p][q] {
                1
            } else {
                0
            };
        }
    }
    cr
}

fn raasi_drishti(sign: usize) -> Vec<usize> {
    // house._get_raasi_drishti_{movable,fixed,dual} (no modulo in the
    // adjacency tests, exactly as in the oracle).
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

/// `_sapthavargaja_bala1` (strength.py:197) delegating to
/// `_sapthavargaja_bala_2` (233): dynamic compound relations from
/// the rasi chart, STATIC sign lords (`_house_owners_list`), factors
/// [1,2,3,7,9,12,30] (D2 via the traditional hora, = core varga 2),
/// moola-trikona 45 in D1, own-sign 30, else by compound relation
/// code 0..4 -> [1.875, 3.75, 7.5, 15, 22.5].
fn sapthavargaja_bala(ctx: &Ctx) -> [f64; 7] {
    const FAC: [f64; 5] = [1.875, 3.75, 7.5, 15.0, 22.5];
    let cr = compound_relationships(ctx);
    let mut sum = [0.0f64; 7];
    for &dcf in &SAPTHAVARGAJA_FACTORS {
        let chart = if dcf == 2 {
            ctx.traditional_d2_chart()
        } else {
            ctx.varga_chart(dcf)
        };
        for p in 0..7 {
            let h = chart.signs[p];
            let v = if h == MOOLA_TRKONA[p] && dcf == 1 {
                45.0
            } else if HOUSE_STRENGTHS[p][h] == OWNER_RULER {
                30.0
            } else {
                let owner = HOUSE_OWNERS[h];
                FAC[cr[p][owner] as usize]
            };
            sum[p] += v;
        }
    }
    let mut out = [0.0; 7];
    for p in 0..7 {
        out[p] = py_round2(sum[p]);
    }
    out
}

fn ojayugama_bala(ctx: &Ctx) -> [f64; 7] {
    let d1 = ctx.varga_chart(1);
    let d9 = ctx.varga_chart(9);
    let mut sb = [0.0f64; 7];
    for p in 0..7 {
        let rh = d1.signs[p];
        let nh = d9.signs[p];
        if p == MOON || p == VENUS {
            if EVEN_SIGNS.contains(&rh) {
                sb[p] = 15.0;
            }
            if EVEN_SIGNS.contains(&nh) {
                sb[p] += 15.0;
            }
        } else {
            if ODD_SIGNS.contains(&rh) {
                sb[p] = 15.0;
            }
            if ODD_SIGNS.contains(&nh) {
                sb[p] += 15.0;
            }
        }
    }
    sb
}

fn kendra_bala(ctx: &Ctx) -> [f64; 7] {
    let asc = ctx.lagna_sign_deg().0;
    let kendras: [usize; 4] = [asc, (asc + 3) % 12, (asc + 6) % 12, (asc + 9) % 12];
    let panaphara_base = (asc + 1) % 12;
    let panapharas: [usize; 4] = [
        panaphara_base,
        (panaphara_base + 3) % 12,
        (panaphara_base + 6) % 12,
        (panaphara_base + 9) % 12,
    ];
    let apoklima_base = (asc + 2) % 12;
    let apoklimas: [usize; 4] = [
        apoklima_base,
        (apoklima_base + 3) % 12,
        (apoklima_base + 6) % 12,
        (apoklima_base + 9) % 12,
    ];
    let mut kb = [0.0f64; 7];
    for p in 0..7 {
        let h = ctx.sign_deg(p).0;
        if kendras.contains(&h) {
            kb[p] = 60.0;
        } else if panapharas.contains(&h) {
            kb[p] = 30.0;
        } else if apoklimas.contains(&h) {
            kb[p] = 15.0;
        }
    }
    kb
}

fn dreshkon_bala(ctx: &Ctx) -> [f64; 7] {
    let mut kb = [0.0f64; 7];
    for p in 0..7 {
        let (_, deg) = ctx.sign_deg(p);
        let pd = (deg / 10.0) as usize;
        if DRESHKON_BALA_LIST[pd.min(2)].contains(&p) {
            kb[p] = 15.0;
        }
    }
    kb
}

fn sthana_bala_ctx(ctx: &Ctx) -> [f64; 7] {
    let ub = uchcha_bala(ctx);
    let svb = sapthavargaja_bala(ctx);
    let ob = ojayugama_bala(ctx);
    let kb = kendra_bala(ctx);
    let db = dreshkon_bala(ctx);
    let mut out = [0.0; 7];
    for p in 0..7 {
        out[p] = py_round2(ub[p] + svb[p] + ob[p] + kb[p] + db[p]);
    }
    out
}

/// Sthana bala per planet Sun..Saturn (strength.py `_sthana_bala`).
/// `lagna_deg` is the sidereal lagna longitude (the trait has no
/// ascendant); it fixes the kendra houses.
pub fn sthana_bala<E: Ephemeris>(eph: &E, jd_ut: f64, lagna_deg: f64) -> Result<Vec<f64>, String> {
    let ctx = Ctx::new(eph, jd_ut, 0.0, 0.0, 0.0, lagna_deg)?;
    Ok(sthana_bala_ctx(&ctx).to_vec())
}

// ---------------------------------------------------------------------
// Dig bala
// ---------------------------------------------------------------------

fn dig_bala_ctx(ctx: &Ctx, method: u32) -> [f64; 7] {
    let bm = ctx.kp_cusps();
    let mut dbp = [0.0f64; 7];
    if method == 2 {
        // Maximum-strength cusps per planet (strength.py:443-451).
        let max_point = [bm[9], bm[3], bm[9], bm[0], bm[0], bm[3], bm[6]];
        for p in 0..7 {
            let mut diff = (ctx.lons[p] - max_point[p]).abs();
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            dbp[p] = py_round2(60.0 * (1.0 - diff / 180.0));
        }
        dbp
    } else {
        // Method 1 (default; used by shad_bala): shortest arc distance
        // from the powerless-house cusp, wrapped to [0, 180] so Dig Bala
        // is always strictly within [0, 60] shashtiamsas.
        for p in 0..7 {
            let powerless = bm[DIG_POWERLESS_HOUSES[p]];
            let mut diff = (powerless - ctx.lons[p]).abs() % 360.0;
            if diff > 180.0 {
                diff = 360.0 - diff;
            }
            dbp[p] = py_round2(diff / 3.0);
        }
        dbp
    }
}

/// Dig bala per planet Sun..Saturn, mirroring `_dig_bala`:
/// `method == 2` selects `_dig_bala_another`; every other value
/// takes the method-1 path (the oracle default used by `shad_bala`).
/// Cusps are Placidus resolved from the backend's `houses(b'P')`
/// capability (recovering an equivalent longitude from `lagna_deg`)
/// with a true-obliquity anchored fallback (see module docs).
pub fn dig_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lagna_deg: f64,
    method: u32,
) -> Result<Vec<f64>, String> {
    let ctx = Ctx::new(eph, jd_ut, 0.0, lat_deg, 0.0, lagna_deg)?.with_lagna_cusps(eph);
    Ok(dig_bala_ctx(&ctx, method).to_vec())
}

// ---------------------------------------------------------------------
// Kaala bala components
// ---------------------------------------------------------------------

fn nathonnath_bala(ctx: &Ctx, ev: &SunEvents) -> [f64; 7] {
    let tobh = local_hour(ctx.jd_local);
    let mnhl = midnight_hour(ev);
    let t_diff = if tobh < 12.0 {
        (tobh - mnhl) * 60.0 / 12.0
    } else {
        (24.0 + mnhl - tobh) * 60.0 / 12.0
    };
    let mut nbp = [0.0f64; 7];
    for &p in &[SUN, JUPITER, VENUS] {
        nbp[p] = py_round2(t_diff);
    }
    for &p in &[MOON, MARS, SATURN] {
        nbp[p] = py_round2(60.0 - t_diff);
    }
    nbp[MERCURY] = 60.0;
    nbp
}

fn paksha_bala(ctx: &Ctx) -> [f64; 7] {
    let mut diff = (ctx.lons[SUN] - ctx.lons[MOON]).abs() % 360.0;
    if diff > 180.0 {
        diff = 360.0 - diff;
    }
    let pb = py_round2(diff / 3.0);
    let mut pbp = [pb; 7];
    let (benefics, malefics) = benefics_and_malefics(ctx);
    for &p in benefics {
        if p < 7 {
            pbp[p] = pb;
        }
    }
    for &p in malefics {
        if p < 7 {
            pbp[p] = py_round2(60.0 - pb);
        }
    }
    pbp[MOON] *= 2.0;
    pbp
}

fn tribhaga_bala(ctx: &Ctx, ev: &SunEvents) -> [f64; 7] {
    let mut tbp = [0.0f64; 7];
    let tobh = local_hour(ctx.jd_local);
    let srh = ev.sunrise_h;
    let ssh = ev.sunset_h;
    let dl = ssh - srh;
    let nl = 24.0 + ev.tomorrow_sunrise_h - ssh;
    let dlinc = dl / 3.0;
    let nlinc = nl / 3.0;
    tbp[JUPITER] = 60.0;
    if tobh >= srh && tobh < srh + dlinc {
        tbp[MERCURY] = 60.0;
    } else if tobh >= srh + dlinc && tobh < srh + 2.0 * dlinc {
        tbp[SUN] = 60.0;
    } else if tobh >= srh + 2.0 * dlinc && tobh < ssh {
        tbp[SATURN] = 60.0;
    } else if tobh > ssh && tobh < ssh + nlinc {
        tbp[MOON] = 60.0;
    } else if (tobh >= ssh + nlinc && tobh < 24.0) || (tobh >= 0.0 && tobh < srh - nlinc) {
        tbp[VENUS] = 60.0;
    } else if tobh >= srh - nlinc && tobh < srh {
        tbp[MARS] = 60.0;
    }
    tbp
}

/// Ahargana day counts shared by the adhipathi balas
/// (base 1951/174 for abda/masa; base 1827/244 for vaara).
fn ahargana_days(ctx: &Ctx, base_year: i64, base_days: i64) -> i64 {
    let (ay, _, _, _) = gregorian_of_jd_local(ctx.jd_local);
    let elapsed_in_year = (ctx.jd_local - jd_midnight(ay, 1, 1) + 1.0) as i64;
    days_elapsed_since_base(ay - 1, base_year, base_days) + elapsed_in_year
}

fn abdhipathi_bala(ctx: &Ctx) -> [f64; 7] {
    let mut abp = [0.0f64; 7];
    let ahargana = ahargana_days(ctx, 1951, 174);
    let day = ((ahargana.div_euclid(360) * 3 + 1).rem_euclid(7)) as usize;
    abp[ABDA_WEEKDAYS[day]] = 15.0;
    abp
}

fn masadhipathi_bala(ctx: &Ctx) -> [f64; 7] {
    let mut abp = [0.0f64; 7];
    let ahargana = ahargana_days(ctx, 1951, 174);
    let day = ((ahargana.div_euclid(30) * 2 + 1).rem_euclid(7)) as usize;
    abp[ABDA_WEEKDAYS[day]] = 30.0;
    abp
}

fn vaaradhipathi_bala(ctx: &Ctx, ev: &SunEvents) -> [f64; 7] {
    let mut abp = [0.0f64; 7];
    let mut ahargana = ahargana_days(ctx, 1827, 244);
    if local_hour(ctx.jd_local) < ev.sunrise_h {
        ahargana -= 1;
    }
    let day = ahargana.rem_euclid(7) as usize;
    abp[ABDA_WEEKDAYS[day]] = 45.0;
    abp
}

fn hora_bala(ctx: &Ctx, ev: &SunEvents) -> [f64; 7] {
    let mut abp = [0.0f64; 7];
    let mut day = py_vaara(ctx.jd_local) as i64;
    let mut tobh = local_hour(ctx.jd_local);
    let srise = ev.sunrise_h;
    if tobh < srise {
        day = (day - 1).rem_euclid(7);
        tobh += 24.0;
    }
    // Python int() truncates toward zero; the operand is >= 0 here.
    let hora = (((tobh - srise) as i64 + day + 1).rem_euclid(7)) as usize;
    abp[HORA_ORDER[hora]] = 60.0;
    abp
}

fn inverse_lagrange(x: &[f64], y: &[f64], ya: f64) -> f64 {
    let mut total = 0.0;
    for i in 0..x.len() {
        let (mut numer, mut denom) = (1.0f64, 1.0f64);
        for j in 0..x.len() {
            if j != i {
                numer *= ya - y[j];
                denom *= y[i] - y[j];
            }
        }
        total += numer * x[i] / denom;
    }
    total
}

/// Classical (`declination_of_planets`) declinations, Sun..Saturn.
///
/// The tropical longitude is wrapped to `[0, 360)` once before both the
/// north/south sign class and bhujamsa reduction so a sidereal longitude
/// in late Pisces whose ayanamsa addition crosses 360° keeps the correct
/// sign (PyJHora's `declination_of_planets` tests the unnormalised sum
/// and flips the sign; documented correctness divergence).
fn classical_declinations(ctx: &Ctx) -> [f64; 7] {
    let ayanamsa = ctx.ayanamsa;
    let mut bhujas = [0.0f64; 7];
    let mut sign = [1.0f64; 7];
    for p in 0..7 {
        let p_long = (ctx.lons[p] + ayanamsa).rem_euclid(360.0);
        if (0.0..180.0).contains(&p_long) {
            sign[p] = -1.0;
            if [SUN, MARS, JUPITER, VENUS].contains(&p) {
                sign[p] = 1.0;
            }
        } else {
            sign[p] = -1.0;
            if p == MOON || p == SATURN {
                sign[p] = 1.0;
            }
        }
        let mut b = p_long;
        if p_long > 90.0 && p_long < 180.0 {
            b = 180.0 - p_long;
        } else if p_long > 180.0 && p_long < 270.0 {
            b = p_long - 180.0;
        } else if p_long > 270.0 && p_long < 360.0 {
            b = 360.0 - p_long;
        }
        bhujas[p] = py_round2(b);
    }
    sign[MERCURY] = 1.0;
    let bd = [
        0.0,
        362.0 / 60.0,
        703.0 / 60.0,
        1002.0 / 60.0,
        1238.0 / 60.0,
        1388.0 / 60.0,
        1440.0 / 60.0,
    ];
    let bx = [0.0, 15.0, 30.0, 45.0, 60.0, 75.0, 90.0];
    let mut decl = [0.0f64; 7];
    for p in 0..7 {
        decl[p] = sign[p] * inverse_lagrange(&bd, &bx, bhujas[p]);
    }
    decl
}

fn ayana_bala(ctx: &Ctx) -> [f64; 7] {
    let decls = classical_declinations(ctx);
    let mut ab = [0.0f64; 7];
    for p in 0..7 {
        ab[p] = py_round2((24.0 + decls[p]) * 1.25);
    }
    ab[SUN] *= 2.0;
    ab
}

fn yuddha_bala(ctx: &Ctx, ev: &SunEvents, sthana: &[f64; 7], dig: &[f64; 7]) -> [f64; 7] {
    let mut yb = [0.0f64; 7];
    let p_longs: [f64; 7] = ctx.lons[0..7].try_into().unwrap();
    // utils.closest_elements(p_longs, p_longs): closest pair values,
    // then oracle sorts them ascending and takes .index() of each.
    let mut best: Option<(f64, f64, f64)> = None; // (a1, a2, diff)
    for &a1 in &p_longs {
        for &a2 in &p_longs {
            if a1 != a2 {
                let diff = (a1 - a2).abs();
                let replace = match best {
                    None => true,
                    Some((_, _, bd)) => diff < bd,
                };
                if replace {
                    best = Some((a1, a2, diff));
                }
            }
        }
    }
    let Some((c1, c2, _)) = best else {
        return yb;
    };
    let mut ce = [c1, c2];
    ce.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let indices: Vec<usize> = ce
        .iter()
        .map(|v| p_longs.iter().position(|x| x == v).unwrap_or(0))
        .collect();
    if indices.iter().any(|&i| i == SUN || i == MOON) {
        return yb;
    }
    let nb = nathonnath_bala(ctx, ev);
    let pb = paksha_bala(ctx);
    let tb = tribhaga_bala(ctx, ev);
    let hb = hora_bala(ctx, ev);
    let mut totals = [0.0f64; 7];
    for &i in &indices {
        totals[i] += sthana[i];
        totals[i] += dig[i];
        totals[i] += nb[i];
        totals[i] += pb[i];
        totals[i] += tb[i];
        totals[i] += hb[i];
    }
    let b_diff = (totals[indices[0]] - totals[indices[1]]).abs();
    let dia_diff = (DISC_DIAMETERS[indices[0]] - DISC_DIAMETERS[indices[1]]).abs();
    if dia_diff == 0.0 {
        return yb;
    }
    let y_bala = py_round2(b_diff / dia_diff);
    yb[indices[0]] = y_bala;
    yb[indices[1]] = -y_bala;
    yb
}

fn kaala_bala_ctx(ctx: &Ctx, ev: &SunEvents, sthana: &[f64; 7], dig: &[f64; 7]) -> [f64; 7] {
    let nb = nathonnath_bala(ctx, ev);
    let pb = paksha_bala(ctx);
    let tb = tribhaga_bala(ctx, ev);
    let ab = abdhipathi_bala(ctx);
    let mb = masadhipathi_bala(ctx);
    let vb = vaaradhipathi_bala(ctx, ev);
    let hb = hora_bala(ctx, ev);
    let ayb = ayana_bala(ctx);
    let yb = yuddha_bala(ctx, ev, sthana, dig);
    let mut kb = [0.0f64; 7];
    for p in 0..7 {
        kb[p] = py_round2(nb[p] + pb[p] + tb[p] + ab[p] + mb[p] + vb[p] + hb[p] + ayb[p] + yb[p]);
    }
    kb
}

/// Kaala bala per planet Sun..Saturn (strength.py `_kaala_bala`).
/// Needs lat/lon/tz for sunrise/sunset and the lagna for the dig
/// bala used inside yuddha bala.
pub fn kaala_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
) -> Result<Vec<f64>, String> {
    let ctx = Ctx::new(eph, jd_ut, tz_hours, lat_deg, lon_deg, lagna_deg)?
        .with_place_cusps(eph);
    let ev = sun_events(eph, &ctx)?;
    let st = sthana_bala_ctx(&ctx);
    let dg = dig_bala_ctx(&ctx, 1);
    Ok(kaala_bala_ctx(&ctx, &ev, &st, &dg).to_vec())
}

// ---------------------------------------------------------------------
// Chesta bala (epoch-table mean longitudes)
// ---------------------------------------------------------------------

fn planet_longitude_correction(planet_index: usize, years_since_epoch: i64) -> f64 {
    let (sign, per_year, per_year_sq) = CORRECTION_FACTORS[planet_index];
    sign * (per_year + per_year_sq * years_since_epoch as f64)
}

fn days_from_epoch(jd_local: f64, lon_deg: f64) -> f64 {
    jd_local - JD_EPOCH + (UJJAIN_LON - lon_deg) / 15.0 / 24.0
}

/// `get_planet_mean_longitude` (linear-speed version; used for the Sun).
fn planet_mean_longitude_linear(jd_local: f64, lon_deg: f64, planet_index: usize) -> f64 {
    if planet_index == MOON {
        return 0.0;
    }
    let dfe = days_from_epoch(jd_local, lon_deg);
    let (year, _, _, _) = gregorian_of_jd_local(jd_local);
    let correction = planet_longitude_correction(planet_index, year - 1900);
    norm360(MEAN_POS_AT_EPOCH[planet_index] + dfe * MEAN_SPEED_AT_EPOCH[planet_index] + correction)
}

/// `get_planet_mean_longitude_using_epoch_table`.
fn planet_mean_longitude_epoch_table(jd_local: f64, lon_deg: f64, planet_index: usize) -> f64 {
    if planet_index == MOON {
        return 0.0;
    }
    let dfe = days_from_epoch(jd_local, lon_deg);
    let row_len = UJJAIN_ROW_LEN[planet_index];
    let table = UJJAIN_TABLE[planet_index];
    // Helper mirroring `.get(digit, [0,...])` (digits are keys 1..9;
    // digit 0 / absent keys yield the zero row).
    let get = |digit: i64, col_from_end: usize, col_from_start: usize| -> f64 {
        if (1..=9).contains(&digit) {
            let row = table[(digit - 1) as usize];
            if col_from_end != usize::MAX {
                row[row_len - 1 - col_from_end]
            } else {
                row[col_from_start]
            }
        } else {
            0.0
        }
    };
    let whole = dfe.trunc() as i64;
    let decimal_part = (dfe - whole as f64).abs();
    let ten_thousands = whole.div_euclid(10000).rem_euclid(10);
    let thousands = whole.div_euclid(1000).rem_euclid(10);
    let hundreds = whole.div_euclid(100).rem_euclid(10);
    let tens_and_units = whole.rem_euclid(100);
    let tens = whole.div_euclid(10).rem_euclid(10);
    let units = whole.rem_euclid(10);
    let value_ten_thousands = get(ten_thousands, 0, 0);
    let value_thousands = get(thousands, 1, 0);
    let value_hundreds = get(hundreds, 2, 0);
    let combined_units_value = if row_len > 4 {
        get(tens, usize::MAX, 1) + get(units, usize::MAX, 0)
    } else {
        10.0 * get(tens_and_units.div_euclid(10), usize::MAX, 0)
    };
    let value_decimal = decimal_part * get(1, usize::MAX, 0);
    let (year, _, _, _) = gregorian_of_jd_local(jd_local);
    let correction = planet_longitude_correction(planet_index, year - 1900);
    let total = value_ten_thousands
        + value_thousands
        + value_hundreds
        + combined_units_value
        + value_decimal
        + MEAN_POS_AT_EPOCH[planet_index]
        + correction;
    norm360(total)
}

fn cheshta_bala_ctx(ctx: &Ctx) -> [f64; 7] {
    let mut cb = [0.0f64; 7];
    let sun_mean = planet_mean_longitude_linear(ctx.jd_local, ctx.lon_deg, SUN);
    // Oracle iterates the Swiss ids [4,2,5,3,6] (Mars..Saturn) mapped
    // through drik.planet_list to planet ids [2,3,4,5,6].
    for &p_id in &[MARS, MERCURY, JUPITER, VENUS, SATURN] {
        let mut mean_long = planet_mean_longitude_epoch_table(ctx.jd_local, ctx.lon_deg, p_id);
        let mut seegrocha = sun_mean;
        if p_id == MERCURY || p_id == VENUS {
            seegrocha = mean_long;
            mean_long = sun_mean;
        }
        let true_long = ctx.lons[p_id];
        let ave_long = 0.5 * (true_long + mean_long);
        let reduced = (seegrocha - ave_long).abs();
        cb[p_id] = py_round2(reduced / 3.0);
    }
    cb
}

/// Chesta bala per planet Sun..Saturn (strength.py
/// `_cheshta_bala_new(..., use_epoch_table=True)`, the form
/// `shad_bala` calls). Sun and Moon are always 0 in the oracle.
/// `lon_deg` (geographic longitude, east positive) enters the
/// epoch day count exactly as `place.longitude` does.
pub fn cheshta_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lon_deg: f64,
) -> Result<Vec<f64>, String> {
    let ctx = Ctx::new(eph, jd_ut, tz_hours, 0.0, lon_deg, 0.0)?;
    Ok(cheshta_bala_ctx(&ctx).to_vec())
}

/// Naisargika bala constants per planet Sun..Saturn
/// (`const.naisargika_bala[:7]`; strength.py `_naisargika_bala`).
pub fn naisargika_bala() -> [f64; 7] {
    NAISARGIKA
}

// ---------------------------------------------------------------------
// Drik (aspect) bala
// ---------------------------------------------------------------------

/// `__drik_bala_calc_1` (strength.py:720): sphuta-drishti virupas
/// for directed angle `a` (degrees) from the aspecting planet.
/// `aspecting` is the oracle's p1 argument.
fn drik_bala_calc_1(a: f64, aspecting: usize) -> f64 {

    if (0.0..30.0).contains(&a) {
        0.0
    } else if (30.0..60.0).contains(&a) {
        0.5 * (a - 30.0)
    } else if (60.0..90.0).contains(&a) {
        let mut v = (a - 60.0) + 15.0;
        if aspecting == SATURN {
            v += 45.0;
        }
        v
    } else if (90.0..120.0).contains(&a) {
        let mut v = 0.5 * (120.0 - a) + 30.0;
        if aspecting == MARS {
            v += 15.0;
        }
        v
    } else if (120.0..150.0).contains(&a) {
        let mut v = 150.0 - a;
        if aspecting == JUPITER {
            v += 30.0;
        }
        v
    } else if (150.0..180.0).contains(&a) {
        2.0 * (a - 150.0)
    } else if (180.0..300.0).contains(&a) {
        let mut v = 0.5 * (300.0 - a);
        if aspecting == MARS && (210.0..240.0).contains(&a) {
            v += 15.0;
        }
        if aspecting == JUPITER && (240.0..270.0).contains(&a) {
            v += 30.0;
        }
        if aspecting == SATURN && (270.0..300.0).contains(&a) {
            v += 45.0;
        }
        v
    } else {
        0.0
    }
}

fn drik_bala_ctx(ctx: &Ctx) -> [f64; 7] {
    // dk[aspected][aspecting], then transposed (numpy .T in oracle).
    let mut dk = [[0.0f64; 7]; 7];
    for p1 in 0..7 {
        for p2 in 0..7 {
            let angle = py_round2(norm360(ctx.lons[p1] - ctx.lons[p2]));
            dk[p1][p2] = py_round2(drik_bala_calc_1(angle, p2));
        }
    }
    let mut dkt = [[0.0f64; 7]; 7];
    for i in 0..7 {
        for j in 0..7 {
            dkt[j][i] = dk[i][j];
        }
    }
    let (subha, asubha) = benefics_and_malefics(ctx);
    let mut dkp = [0.0f64; 7];
    let mut dkm = [0.0f64; 7];
    let mut out = [0.0f64; 7];
    for row in 0..7 {
        for col in 0..7 {
            if subha.contains(&row) {
                dkp[col] += dkt[row][col];
            }
            if asubha.contains(&row) {
                dkm[col] += dkt[row][col];
            }
            out[col] = py_round2((dkp[col] - dkm[col]) / 4.0);
        }
    }
    out
}

/// Drik bala per planet Sun..Saturn (strength.py `_drik_bala`,
/// the path `shad_bala` uses — not the PVR variant).
///
/// `lagna_deg` is the sidereal lagna longitude: `benefics_and_malefics`
/// uses it in Mercury's in-sign tie-break (the Python oracle always has
/// the real Lagna in `planet_positions`; passing a synthetic Aries 0°
/// lagna can flip Mercury benefic/malefic and corrupt the aspect sums).
pub fn drik_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<Vec<f64>, String> {
    let ctx = Ctx::longitudes_with_lagna(eph, jd_ut, lagna_deg)?;
    Ok(drik_bala_ctx(&ctx).to_vec())
}

// ---------------------------------------------------------------------
// Shadbala
// ---------------------------------------------------------------------

struct ShadComponents {
    sthana: [f64; 7],
    kaala: [f64; 7],
    dig: [f64; 7],
    cheshta: [f64; 7],
    drik: [f64; 7],
    totals: [f64; 7],
}

fn shadbala_components<E: Ephemeris>(eph: &E, ctx: &Ctx) -> Result<ShadComponents, String> {
    let sthana = sthana_bala_ctx(ctx);
    let dig = dig_bala_ctx(ctx, 1);
    let ev = sun_events(eph, ctx)?;
    let kaala = kaala_bala_ctx(ctx, &ev, &sthana, &dig);
    let cheshta = cheshta_bala_ctx(ctx);
    let drik = drik_bala_ctx(ctx);
    let mut totals = [0.0f64; 7];
    for p in 0..7 {
        totals[p] = py_round2(sthana[p] + kaala[p] + dig[p] + cheshta[p] + NAISARGIKA[p] + drik[p]);
    }
    Ok(ShadComponents {
        sthana,
        kaala,
        dig,
        cheshta,
        drik,
        totals,
    })
}

/// Full shadbala (strength.py `shad_bala`), shaped like
/// `service.strength_block`'s `shadbala` dict: per planet Sun..Saturn
/// the six components, total in shashtiamsa/rupas and the raw
/// strength ratio (rupas / `const.shad_bala_factors`).
///
/// `lagna_deg` is the sidereal lagna longitude (explicit because the
/// ephemeris trait has no ascendant). `lat_deg`/`lon_deg`/`tz_hours`
/// drive sunrise/sunset (kaala), the Placidus cusps (dig) and the
/// chesta epoch day count.
pub fn shadbala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
) -> Result<ShadbalaSet, String> {
    let ctx = Ctx::new(eph, jd_ut, tz_hours, lat_deg, lon_deg, lagna_deg)?
        .with_place_cusps(eph);
    let comp = shadbala_components(eph, &ctx)?;
    let mut per_planet = BTreeMap::new();
    for p in 0..7 {
        let total = comp.totals[p];
        let rupas = py_round2(total / 60.0);
        per_planet.insert(
            PLANET_NAMES[p].to_string(),
            ShadbalaRow {
                sthana_bala: comp.sthana[p],
                kaala_bala: comp.kaala[p],
                dig_bala: comp.dig[p],
                cheshta_bala: comp.cheshta[p],
                naisargika_bala: NAISARGIKA[p],
                drik_bala: comp.drik[p],
                total_shashtiamsa: total,
                total_rupas: rupas,
                strength_ratio_raw: py_round2(rupas / SHAD_BALA_FACTORS[p]),
            },
        );
    }
    Ok(ShadbalaSet { per_planet })
}

// ---------------------------------------------------------------------
// Pancha / dwadhasa vargeeya bala
// ---------------------------------------------------------------------

fn kshetra_bala(ctx: &Ctx) -> [f64; 7] {
    let mut kb = [0.0f64; 7];
    for p in 0..7 {
        let s = HOUSE_STRENGTHS[p][ctx.sign_deg(p).0];
        if s > FRIEND {
            kb[p] = 30.0;
        } else if s == FRIEND {
            kb[p] = 15.0;
        } else if s == ENEMY {
            kb[p] = 7.5;
        }
    }
    kb
}

fn hadda_points(ctx: &Ctx) -> [f64; 7] {
    let mut hb = [0.0f64; 7];
    for p in 0..7 {
        let (rasi, deg) = ctx.sign_deg(p);
        let mut hp = SATURN;
        for &[planet, upto] in &HADDA_LORDS[rasi] {
            if deg <= upto as f64 {
                hp = planet;
                break;
            }
        }
        hb[p] = if p == hp {
            HADDA_POINTS[0]
        } else if FRIENDLY_PLANETS[p].contains(&hp) {
            HADDA_POINTS[1]
        } else if ENEMY_PLANETS[p].contains(&hp) {
            HADDA_POINTS[2]
        } else {
            0.0
        };
    }
    hb
}

/// Pancha vargeeya bala per planet Sun..Saturn
/// (`pancha_vargeeya_bala`). Longitudes only.
///
/// Oracle bug mirrored exactly: the oracle builds
/// `pvb = [kb, ub, hb, db, nb]` where `kb` is a dict_values view but
/// `db`/`nb` are DICTS, then does `zip(*pvb)`. Zipping over a dict
/// iterates its KEYS, so position `p` contributes the planet id
/// `p` (twice) instead of the drekkana/navamsa bala values. The
/// effective oracle formula is therefore
/// `round((kshetra + uchcha + hadda + 2*p) / 4, 2)`.
pub fn pancha_vargeeya_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
) -> Result<BTreeMap<String, f64>, String> {
    let ctx = Ctx::longitudes_only(eph, jd_ut)?;
    let kb = kshetra_bala(&ctx);
    let ub = uchcha_bala(&ctx);
    let hb = hadda_points(&ctx);
    // The oracle computes the drekkana/navamsa dicts but zips their
    // keys (planet ids); those discarded charts are not computed here
    // (see the doc comment above).
    let mut out = BTreeMap::new();
    for p in 0..7 {
        out.insert(
            PLANET_NAMES[p].to_string(),
            py_round2((kb[p] + ub[p] + hb[p] + 2.0 * p as f64) / 4.0),
        );
    }
    Ok(out)
}

/// Dwadhasa vargeeya bala per planet Sun..Saturn
/// (`dwadhasa_vargeeya_bala`: count of D1..D12 charts where the
/// planet sits in a friend-or-better sign). Longitudes only.
pub fn dwadhasa_vargeeya_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
) -> Result<BTreeMap<String, i32>, String> {
    let ctx = Ctx::longitudes_only(eph, jd_ut)?;
    let mut dvp = [0i32; 7];
    for factor in 1..=12u32 {
        // Oracle uses divisional_chart (parivritti hora for D2).
        let chart = ctx.divisional_chart(factor);
        for p in 0..7 {
            if HOUSE_STRENGTHS[p][chart.signs[p]] >= FRIEND {
                dvp[p] += 1;
            }
        }
    }
    let mut out = BTreeMap::new();
    for p in 0..7 {
        out.insert(PLANET_NAMES[p].to_string(), dvp[p]);
    }
    Ok(out)
}

// ---------------------------------------------------------------------
// Vimshopaka bala (charts.py `_vimsopaka_bala_of_planets`, 1889)
// ---------------------------------------------------------------------

/// One planet's vimshopaka row, mirroring the Python raw triple
/// `[count, group, score]` and the service shaping
/// (`service.py:1369-1376`). `score` is the raw unweighted-sum
/// (the service rounds it to 4 decimal places for display only).
#[derive(Debug, Clone, PartialEq)]
pub struct VimshopakaRow {
    /// Count of vargas where the planet is in its moola-trikona sign
    /// or a friend-or-better sign (`house_strengths > _FRIEND`).
    pub count: i32,
    /// Amsa name for `count` from the set's `*VARGAMSA_NAMES` table;
    /// out-of-range counts fall back to the count itself as a string,
    /// exactly as the service shaping does.
    pub amsa_name: String,
    /// Qualifying varga tags in weight-table iteration order,
    /// joined by `/`, e.g. `"D1/D9"` (empty when none qualify).
    pub group: String,
    /// Weighted score: sum over vargas of `weight * vv / 20`, where
    /// `vv` is 20 in its own sign else `VIMSOPAKA_SCORES[compound]`.
    pub score: f64,
}

/// Vimshopaka results for all four varga sets. The service exposes
/// the first three (`vimshopaka_shadvarga`, `vimshopaka_saptavarga`,
/// `vimshopaka_dasavarga`); the fourth mirrors Python
/// `charts.vimsopaka_shodhasavarga_of_planets`.
#[derive(Debug, Clone, PartialEq)]
pub struct VimshopakaBala {
    pub shadvarga: BTreeMap<String, VimshopakaRow>,
    pub saptavarga: BTreeMap<String, VimshopakaRow>,
    pub dasavarga: BTreeMap<String, VimshopakaRow>,
    pub shodhasavarga: BTreeMap<String, VimshopakaRow>,
}

/// `const.vimsopaka_bala_scores` (compound-relation code 0..4 ->
/// adhishathru, shathru, sama, mithra, adhimitra).
const VIMSOPAKA_SCORES: [f64; 5] = [5.0, 7.0, 10.0, 15.0, 18.0];

/// `const.shadvarga_amsa_vimsopaka` (factor, weight), in dict order.
const SHADVAGA_WEIGHTS: [(u32, f64); 6] =
    [(1, 6.0), (2, 2.0), (3, 4.0), (9, 5.0), (12, 2.0), (30, 1.0)];
/// `const.sapthavarga_amsa_vimsopaka`.
const SAPTAVAGA_WEIGHTS: [(u32, f64); 7] = [
    (1, 5.0),
    (2, 2.0),
    (3, 3.0),
    (7, 1.0),
    (9, 2.5),
    (12, 4.5),
    (30, 2.0),
];
/// `const.dhasavarga_amsa_vimsopaka`.
const DHASAVAGA_WEIGHTS: [(u32, f64); 10] = [
    (1, 3.0),
    (2, 1.5),
    (3, 1.5),
    (7, 1.5),
    (9, 1.5),
    (10, 1.5),
    (12, 1.5),
    (16, 1.5),
    (30, 1.5),
    (60, 5.0),
];
/// `const.shodhasa_varga_amsa_vimsopaka`.
const SHODHASAVAGA_WEIGHTS: [(u32, f64); 16] = [
    (1, 3.5),
    (2, 1.0),
    (3, 1.0),
    (4, 0.5),
    (7, 0.5),
    (9, 3.0),
    (10, 0.5),
    (12, 0.5),
    (16, 2.0),
    (20, 0.5),
    (24, 0.5),
    (27, 0.5),
    (30, 1.0),
    (40, 0.5),
    (45, 0.5),
    (60, 4.0),
];

/// `utils.SHADVARGAMSA_NAMES` (count-indexed; 0 and 1 both map to
/// "No Amsa").
const SHADVARGAMSA_NAMES: [&str; 7] = [
    "No Amsa",
    "No Amsa",
    "Kimsukaamsa",
    "Vyanjanaamsa",
    "Chaamaraamsa",
    "Chatraamsa",
    "Kundalaamsa",
];
/// `utils.SAPTAVARGAMSA_NAMES`.
const SAPTAVARGAMSA_NAMES: [&str; 8] = [
    "No Amsa",
    "No Amsa",
    "Kimsukaamsa",
    "Vyanjanaamsa",
    "Chaamaraamsa",
    "Chatraamsa",
    "Kundalaamsa",
    "Mukutaamsa",
];
/// `utils.DHASAVARGAMSA_NAMES`.
const DHASAVARGAMSA_NAMES: [&str; 11] = [
    "No Amsa",
    "No Amsa",
    "Paarijaataamsa",
    "Uttamaamsa",
    "Gopuraamsa",
    "Simhaasanaamsa",
    "Paaraavataamsa",
    "Devalokaamsa",
    "Brahmalokamsa",
    "Airaavataamsa",
    "Sreedhaamaamsa",
];
/// `utils.SHODASAVARGAMSA_NAMES`.
const SHODASAVARGAMSA_NAMES: [&str; 17] = [
    "No Amsa",
    "No Amsa",
    "Bhedakaamsa",
    "Kusumaamsa",
    "Nagapurushaamsa",
    "Kandukaamsa",
    "Keralaamsa",
    "Kalpavrikshaamsa",
    "Chandanavanaamsa",
    "Poornachandraamsa",
    "Uchchaisravaamsa",
    "Dhanvantaryamsa",
    "Sooryakaantaamsa",
    "Vidrumaamsa",
    "Indraasanaamsa",
    "Golokaamsa",
    "Sree Vallabhaamsa",
];

/// Degree-in-part (scaled 0..30) of every planet in divisional chart
/// `factor`, matching the degree component of the oracle's
/// `divisional_chart` rows (parivritti-even-reverse hora for
/// factor 2, exactly as [`Ctx::divisional_chart`]). Only the
/// stronger-owner Rule-5(b) tiebreak consumes these.
fn varga_degrees(ctx: &Ctx, factor: u32) -> [f64; 9] {
    let mut degs = [0.0f64; 9];
    for p in 0..9 {
        degs[p] = if factor == 2 {
            let (rasi, deg) = sign_of_longitude(ctx.lons[p]);
            let mut d_long = (deg * 2.0) % 30.0;
            if EVEN_SIGNS.contains(&rasi) {
                d_long = 30.0 - d_long;
                if d_long >= 30.0 {
                    d_long -= 30.0;
                }
            }
            d_long
        } else {
            varga_sign(ctx.lons[p], factor).1
        };
    }
    degs
}

/// Stronger of a co-lord pair (Mars/Ketu for Scorpio, Saturn/Rahu
/// for Aquarius) on one divisional chart: literal port of
/// `house._stronger_planet_new` (house.py:455) plus the Rule-5(b)
/// fallback of `stronger_planet_from_planet_positions` (447; the
/// `check_during_dhasa` Rule-5(a) is off on this path). Mirrored
/// oracle quirks: Rule-2 is the executable aspect-counting form
/// (house.py:502-523 — conjoin counts of Mercury/Jupiter/dispositor
/// in the planet's house plus raasi-drishti aspect counts; the
/// simultaneous-equality variant at 525-531 sits inside a docstring
/// and never runs), and Rule-3's second clause compares a planet's
/// strength to itself so it can never fire.
fn stronger_varga_planet(
    signs: &[usize; 9],
    degs: &[f64; 9],
    lagna_sign: usize,
    p1: usize,
    p2: usize,
) -> usize {
    if p1 == p2 {
        return p1;
    }
    let h1 = signs[p1];
    let h2 = signs[p2];
    // `const.houses_of_rahu_kethu`: Rahu -> Aquarius(10), Ketu -> Scorpio(7).
    let lord_house = if p1 == 7 || (p1 != 8 && p2 == 7) {
        10
    } else {
        7
    };
    if h1 == lord_house && h2 != lord_house {
        return p2;
    }
    if h2 == lord_house && h1 != lord_house {
        return p1;
    }
    // p_to_h values in chart order: lagna first, then planets 0..8.
    let mut values: Vec<usize> = Vec::with_capacity(10);
    values.push(lagna_sign);
    values.extend_from_slice(signs);
    // Rule-1: more co-planets in the planet's sign.
    let c1 = values.iter().filter(|&&v| v == h1).count() as i64 - 1;
    let c2 = values.iter().filter(|&&v| v == h2).count() as i64 - 1;
    if c1 > c2 {
        return p1;
    }
    if c2 > c1 {
        return p2;
    }
    // Rule-2 (executable form, house.py:502-523): conjoin count of
    // Mercury/Jupiter/dispositor sitting in the planet's house, plus
    // how many of those three aspect the house by raasi drishti
    // (`aspected_planets_of_the_raasi`).
    let disp1 = HOUSE_OWNERS[h1];
    let disp2 = HOUSE_OWNERS[h2];
    let aspects_house = |q: usize, house: usize| raasi_drishti(signs[q]).contains(&house);
    // Conjoin count, literally: [Mercury's sign, Jupiter's sign,
    // dispositor ID] entries equal to the planet's house number.
    let mut r1 = [signs[MERCURY], signs[JUPITER], disp1]
        .iter()
        .filter(|&&v| v == h1)
        .count();
    r1 += [MERCURY, JUPITER, disp1]
        .iter()
        .filter(|&&q| aspects_house(q, h1))
        .count();
    let mut r2 = [signs[MERCURY], signs[JUPITER], disp2]
        .iter()
        .filter(|&&v| v == h2)
        .count();
    r2 += [MERCURY, JUPITER, disp2]
        .iter()
        .filter(|&&q| aspects_house(q, h2))
        .count();
    if r1 > r2 {
        return p1;
    }
    if r2 > r1 {
        return p2;
    }
    // Rule-3: exalted wins (first clause only; see doc comment).
    let s1 = HOUSE_STRENGTHS[p1][h1];
    let s2 = HOUSE_STRENGTHS[p2][h2];
    if s1 == 4 && s1 > s2 {
        return p1;
    }
    // Rule-4: modality dual > fixed > movable.
    let rank = |s: usize| -> i32 {
        if s % 3 == 2 {
            3
        } else if s % 3 == 1 {
            2
        } else {
            1
        }
    };
    if rank(h1) > rank(h2) {
        return p1;
    }
    if rank(h2) > rank(h1) {
        return p2;
    }
    // Rule-5(b): more advanced in its sign wins; ties go to p2.
    if degs[p1] > degs[p2] {
        p1
    } else {
        p2
    }
}

/// Sign owner on one divisional chart (`house_owner_from_planet_positions`
/// with default forced-owner configuration `None`): Scorpio ->
/// stronger(Mars, Ketu), Aquarius -> stronger(Saturn, Rahu), else the
/// static lord. May return Rahu/Ketu.
fn house_owner_varga(signs: &[usize; 9], degs: &[f64; 9], lagna_sign: usize, sign: usize) -> usize {
    match sign % 12 {
        7 => stronger_varga_planet(signs, degs, lagna_sign, MARS, 8),
        10 => stronger_varga_planet(signs, degs, lagna_sign, SATURN, 7),
        s => HOUSE_OWNERS[s],
    }
}

/// `_vimsopaka_bala_of_planets` core over an already-built context.
/// Divisional signs come from [`Ctx::divisional_chart`] (parivritti
/// hora for D2, matching the oracle's `divisional_chart` default);
/// compound relations are computed once from the D1 (rasi) chart,
/// exactly where the oracle computes `cr` (its `dcf == 1` step).
fn vimsopaka_bala_ctx(
    ctx: &Ctx,
    weights: &[(u32, f64)],
    amsa_names: &[&str],
) -> BTreeMap<String, VimshopakaRow> {
    let cr = compound_relationships(ctx);
    let mut count = [0i32; 9];
    let mut group: Vec<String> = vec![String::new(); 9];
    let mut score = [0.0f64; 9];
    for &(dcf, w) in weights {
        let chart = ctx.divisional_chart(dcf);
        let degs = varga_degrees(ctx, dcf);
        for p in 0..9 {
            let h = chart.signs[p];
            if h == MOOLA_TRKONA[p] || HOUSE_STRENGTHS[p][h] > FRIEND {
                count[p] += 1;
                group[p].push_str(&format!("D{dcf}/"));
            }
            let vv = if HOUSE_STRENGTHS[p][h] == OWNER_RULER {
                20.0
            } else {
                let d = house_owner_varga(&chart.signs, &degs, chart.lagna_sign, h);
                VIMSOPAKA_SCORES[cr[p][d] as usize]
            };
            score[p] += w * vv / 20.0;
        }
    }
    let mut out = BTreeMap::new();
    for p in 0..9 {
        let mut g = group[p].clone();
        if g.ends_with('/') {
            g.pop();
        }
        let amsa_name = amsa_names
            .get(count[p] as usize)
            .map(|s| s.to_string())
            .unwrap_or_else(|| count[p].to_string());
        out.insert(
            PLANET_NAMES[p].to_string(),
            VimshopakaRow {
                count: count[p],
                amsa_name,
                group: g,
                score: score[p],
            },
        );
    }
    out
}

fn vimshopaka_ctx<E: Ephemeris>(eph: &E, jd_ut: f64, lagna_deg: f64) -> Result<Ctx, String> {
    // tz/lat/lon are unused by vimshopaka; the lagna longitude is
    // required because divisional lagna signs enter the
    // stronger-owner co-planet counts and compound relations.
    Ctx::new(eph, jd_ut, 0.0, 0.0, 0.0, lagna_deg)
}

/// Vimshopaka bala (Shadvarga set) per planet Sun..Ketu.
/// `lagna_deg` is the sidereal lagna longitude in degrees.
pub fn vimshopaka_shadvarga_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<BTreeMap<String, VimshopakaRow>, String> {
    let ctx = vimshopaka_ctx(eph, jd_ut, lagna_deg)?;
    Ok(vimsopaka_bala_ctx(
        &ctx,
        &SHADVAGA_WEIGHTS,
        &SHADVARGAMSA_NAMES,
    ))
}

/// Vimshopaka bala (Saptavarga set) per planet Sun..Ketu.
pub fn vimshopaka_saptavarga_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<BTreeMap<String, VimshopakaRow>, String> {
    let ctx = vimshopaka_ctx(eph, jd_ut, lagna_deg)?;
    Ok(vimsopaka_bala_ctx(
        &ctx,
        &SAPTAVAGA_WEIGHTS,
        &SAPTAVARGAMSA_NAMES,
    ))
}

/// Vimshopaka bala (Dasavarga set) per planet Sun..Ketu.
pub fn vimshopaka_dasavarga_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<BTreeMap<String, VimshopakaRow>, String> {
    let ctx = vimshopaka_ctx(eph, jd_ut, lagna_deg)?;
    Ok(vimsopaka_bala_ctx(
        &ctx,
        &DHASAVAGA_WEIGHTS,
        &DHASAVARGAMSA_NAMES,
    ))
}

/// Vimshopaka bala (Shodhasavarga set) per planet Sun..Ketu.
/// Not exposed by the service block; mirrors Python
/// `charts.vimsopaka_shodhasavarga_of_planets`.
pub fn vimshopaka_shodhasavarga_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<BTreeMap<String, VimshopakaRow>, String> {
    let ctx = vimshopaka_ctx(eph, jd_ut, lagna_deg)?;
    Ok(vimsopaka_bala_ctx(
        &ctx,
        &SHODHASAVAGA_WEIGHTS,
        &SHODASAVARGAMSA_NAMES,
    ))
}

/// All vimshopaka sets at one instant, mirroring the service's
/// `vimshopaka_shadvarga` / `vimshopaka_saptavarga` /
/// `vimshopaka_dasavarga` blocks (plus the Python-only shodhasa set).
pub fn vimshopaka_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<VimshopakaBala, String> {
    let ctx = vimshopaka_ctx(eph, jd_ut, lagna_deg)?;
    Ok(VimshopakaBala {
        shadvarga: vimsopaka_bala_ctx(&ctx, &SHADVAGA_WEIGHTS, &SHADVARGAMSA_NAMES),
        saptavarga: vimsopaka_bala_ctx(&ctx, &SAPTAVAGA_WEIGHTS, &SAPTAVARGAMSA_NAMES),
        dasavarga: vimsopaka_bala_ctx(&ctx, &DHASAVAGA_WEIGHTS, &DHASAVARGAMSA_NAMES),
        shodhasavarga: vimsopaka_bala_ctx(&ctx, &SHODHASAVAGA_WEIGHTS, &SHODASAVARGAMSA_NAMES),
    })
}

/// Python-spelling alias of [`vimshopaka_bala`]
/// (`charts.vimsopaka_*_of_planets`).
pub fn vimsopaka_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lagna_deg: f64,
) -> Result<VimshopakaBala, String> {
    vimshopaka_bala(eph, jd_ut, lagna_deg)
}

// ---------------------------------------------------------------------
// Harsha bala
// ---------------------------------------------------------------------

/// Harsha bala per planet Sun..Saturn (`harsha_bala`).
/// `divisional_factor` defaults to 1 in the oracle/service.
/// `lagna_deg` is the sidereal lagna (its sign in the chosen
/// divisional chart is the reference house).
pub fn harsha_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
    divisional_factor: u32,
) -> Result<BTreeMap<String, i32>, String> {
    let ctx = Ctx::new(eph, jd_ut, tz_hours, lat_deg, lon_deg, lagna_deg)?;
    let ev = sun_events(eph, &ctx)?;
    let fh = local_hour(ctx.jd_local);
    let daytime = !(fh < ev.sunrise_h || fh > ev.sunset_h);
    // Oracle: divisional_chart (parivritti hora when factor == 2).
    let chart = ctx.divisional_chart(divisional_factor);
    let asc_house = chart.lagna_sign;
    let mut out = BTreeMap::new();
    for p in 0..7 {
        let h_p = chart.signs[p];
        let h_f_a = (h_p + 12 - asc_house % 12) % 12;
        let mut score: i32 = 0;
        if HARSHA_HOUSES[p] == h_f_a {
            score += 5;
        }
        if HOUSE_STRENGTHS[p][h_p] > FRIEND || HOUSE_LORDS_DICT[p].contains(&h_p) {
            score += 5;
        }
        if (FEMININE_PLANETS.contains(&p) && HARSHA_FEMININE_HOUSES.contains(&h_f_a))
            || (MASCULINE_PLANETS.contains(&p) && HARSHA_MASCULINE_HOUSES.contains(&h_f_a))
        {
            score += 5;
        }
        if (daytime && MASCULINE_PLANETS.contains(&p))
            || (!daytime && FEMININE_PLANETS.contains(&p))
        {
            score += 5;
        }
        out.insert(PLANET_NAMES[p].to_string(), score);
    }
    Ok(out)
}

// ---------------------------------------------------------------------
// Bhava bala / bhava drishti bala
// ---------------------------------------------------------------------

fn bhava_dig_bala(ctx: &Ctx) -> Vec<f64> {
    let bm = bhaava_madhya_sripathi(ctx.kp_cusps());
    // Oracle builds a list, converts to a dict (last write wins),
    // then returns values sorted by house key.
    let mut chk: BTreeMap<usize, f64> = BTreeMap::new();
    for &(k, ranges) in &BHAVA_DIG_CATEGORIES {
        for h in -7i64..7 {
            let house = (k as i64 + h).rem_euclid(12) as usize;
            let value = cmpr_value(h);
            for &(l1, l2) in ranges {
                if bm[house] >= l1 && bm[house] <= l2 {
                    chk.insert(house, value);
                }
            }
        }
    }
    chk.into_values().collect()
}

fn cmpr_value(h: i64) -> f64 {
    (60 - h.abs() * 10).abs() as f64
}

/// `__bhava_drik_bala_calc_1` (strength.py:1014), boundaries and
/// planet-id tests mirrored literally (including the Saturn branch
/// commented "Mars" in the oracle).
fn bhava_drik_calc_1(a: f64, p1: usize) -> f64 {
    let mut v = if a > 0.0 && a <= 30.0 {
        0.0
    } else if (30.01..=60.0).contains(&a) {
        0.5 * (a - 30.0)
    } else if (60.01..=90.0).contains(&a) {
        let mut v = (a - 60.0) + 15.0;
        if p1 == 6 {
            v += 45.0;
        }
        v
    } else if (90.01..=120.0).contains(&a) {
        let mut v = 0.5 * (120.0 - a) + 30.0;
        if p1 == MARS {
            v += 15.0;
        }
        v
    } else if (120.01..=150.0).contains(&a) {
        let mut v = 150.0 - a;
        if p1 == JUPITER {
            v += 30.0;
        }
        v
    } else if (150.01..=180.0).contains(&a) {
        2.0 * (a - 150.0)
    } else if (180.01..=300.0).contains(&a) {
        let mut v = 0.5 * (300.0 - a);
        if p1 == MARS && a > 210.01 && a < 240.01 {
            v += 15.0;
        }
        if p1 == JUPITER && a > 240.01 && a < 270.01 {
            v += 30.0;
        }
        if p1 == SATURN && a > 270.01 && a < 300.01 {
            v += 45.0;
        }
        v
    } else {
        0.0
    };
    if p1 != MERCURY && p1 != JUPITER {
        v = py_round2(v * 0.25);
    }
    v
}

fn bhava_drik_bala_ctx(ctx: &Ctx) -> [f64; 12] {
    // Planet -> house OFFSETS (0 = lagna house) it aspects, via
    // graha + rasi drishti. The oracle uses the SECOND return value
    // of graha/raasi_drishti_from_chart (ahp: absolute arp signs
    // relativised by `(h - asc_house) % 12`), then tests the
    // 1-based house number `(h+1)` against these 0-based offsets.
    let asc_sign = ctx.lagna_sign_deg().0;
    let mut aspects: Vec<Vec<usize>> = Vec::with_capacity(7);
    for p in 0..7 {
        let sign = ctx.sign_deg(p).0;
        let rel = |abs_sign: usize| (abs_sign + 12 - asc_sign) % 12;
        let mut houses: Vec<usize> = GRAHA_DRISHTI[p]
            .iter()
            .map(|&off| {
                let abs = ((off as i64 + sign as i64 - 1).rem_euclid(12)) as usize;
                rel(abs)
            })
            .collect();
        houses.extend(raasi_drishti(sign).iter().map(|&s| rel(s)));
        houses.sort_unstable();
        houses.dedup();
        // Oracle then filters int(p) not in ['7','8'] (strings) — a
        // no-op on these integer offsets; mirrored as-is.
        aspects.push(houses);
    }
    let bm = ctx.kp_cusps();
    let mut dk = [[0.0f64; 7]; 12];
    for h in 0..12 {
        for p in 0..7 {
            let v = if aspects[p].contains(&(h + 1)) {
                let angle = py_round2(norm360(bm[h] - ctx.lons[p]));
                py_round2(bhava_drik_calc_1(angle, p))
            } else {
                0.0
            };
            dk[h][p] = v;
        }
    }
    let subha = [MOON, MERCURY, JUPITER, VENUS];
    let asubha = [SUN, MARS, SATURN];
    let mut dkp = [0.0f64; 12];
    let mut dkm = [0.0f64; 12];
    let mut out = [0.0f64; 12];
    for row in 0..12 {
        for col in 0..7 {
            if subha.contains(&col) {
                dkp[row] += dk[row][col];
            }
            // Oracle bug mirrored: the HOUSE index is tested
            // against the malefic planet ids.
            if asubha.contains(&row) {
                dkm[row] += dk[row][col];
            }
            out[row] = py_round2((dkp[row] - dkm[row]) / 4.0);
        }
        // Houses whose row never enters the malefic test still get
        // their final value from the loop above; ensure correctness
        // when col loop ran (it always does).
        out[row] = py_round2((dkp[row] - dkm[row]) / 4.0);
    }
    out
}

/// Bhava drishti bala per house (`bhava_drishti_bala`, service
/// shape `[{"house": i+1, "value": v}]`). Needs `lagna_deg` for the
/// Placidus house middles.
pub fn bhava_drishti_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lagna_deg: f64,
) -> Result<Vec<BhavaDrishtiRow>, String> {
    let ctx = Ctx::new(eph, jd_ut, 0.0, lat_deg, 0.0, lagna_deg)?.with_lagna_cusps(eph);
    let vals = bhava_drik_bala_ctx(&ctx);
    Ok(vals
        .iter()
        .enumerate()
        .map(|(i, &v)| BhavaDrishtiRow {
            house: (i + 1) as u8,
            value: v,
        })
        .collect())
}

/// Bhava bala per house (`bhava_bala`), shaped like
/// `service.strength_block`'s transposed `bhava_bala` list:
/// house, total shashtiamsa, rupas and ratio_raw (rupas / 7).
/// `_bhava_adhipathi_bala` uses the bhava-chart lagna sign
/// (lagna sign minus one when the lagna degree-in-sign is < 15).
pub fn bhava_bala<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    lagna_deg: f64,
) -> Result<BhavaBalaSet, String> {
    let ctx = Ctx::new(eph, jd_ut, tz_hours, lat_deg, lon_deg, lagna_deg)?
        .with_place_cusps(eph);
    let comp = shadbala_components(eph, &ctx)?;
    let (lagna_sign, lagna_deg_in_sign) = ctx.lagna_sign_deg();
    let asc_rasi = if lagna_deg_in_sign - 15.0 < 0.0 {
        (lagna_sign + 11) % 12
    } else {
        lagna_sign
    };
    let mut bab = [0.0f64; 12];
    for h in 0..12 {
        let r = (h + asc_rasi) % 12;
        bab[h] = comp.totals[HOUSE_OWNERS[r]];
    }
    let bdb = bhava_dig_bala(&ctx);
    let bdrb = bhava_drik_bala_ctx(&ctx);
    // Oracle zips the three rows (truncates to the shortest).
    let n = bab.len().min(bdb.len()).min(bdrb.len());
    let mut per_house = Vec::with_capacity(n);
    for i in 0..n {
        let bb = py_round2(bab[i] + bdb[i] + bdrb[i]);
        let rupas = py_round2(bb / 60.0);
        per_house.push(BhavaBalaRow {
            house: (i + 1) as u8,
            total_shashtiamsa: bb,
            rupas,
            ratio_raw: py_round2(rupas / MIN_BHAVA_RUPA),
        });
    }
    Ok(BhavaBalaSet { per_house })
}

// ---------------------------------------------------------------------
// Planet aspect relationship table
// ---------------------------------------------------------------------

/// Planet-aspect relationship table (`planet_aspect_relationship_table`,
/// non-PVR): 9x9 matrix over Sun..Ketu, rows = aspecting planet,
/// columns = aspected planet (the oracle builds aspected x aspecting
/// and transposes; `service.py` keys rows/cols by planet name).
pub fn planet_aspect_relationship_table<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
) -> Result<Vec<Vec<f64>>, String> {
    let ctx = Ctx::longitudes_only(eph, jd_ut)?;
    let mut dk = vec![vec![0.0f64; 9]; 9]; // [aspected][aspecting]
    for p1 in 0..9 {
        for p2 in 0..9 {
            let angle = py_round2(norm360(ctx.lons[p1] - ctx.lons[p2]));
            dk[p1][p2] = py_round2(drik_bala_calc_1(angle, p2));
        }
    }
    let mut out = vec![vec![0.0f64; 9]; 9];
    for i in 0..9 {
        for j in 0..9 {
            out[j][i] = dk[i][j];
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Delhi birth 01/01/1990 12:34 +5:30 (shared parity vector).
    const JD_UT: f64 = 2447892.794444;
    const TZ: f64 = 5.5;
    const LAT: f64 = 28.6139;
    const LON: f64 = 77.2090;
    const LAGNA: f64 = 355.888558;

    /// Fixed longitudes at JD_UT (ephem parity constants) and rough
    /// mean daily speeds for the linear stub.
    const BASE_LONS: [f64; 9] = [
        256.889783, 306.782481, 226.144113, 272.007354, 71.452499, 282.526930, 261.919973,
        294.725163, 114.725163,
    ];
    const SPEEDS: [f64; 9] = [
        0.9856, 13.176358, 0.524, 1.047, 0.0831, 1.176, 0.0334, -0.0529, 0.0529,
    ];

    struct LinearEphemeris;
    impl Ephemeris for LinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            let p = planet as usize;
            if p > 8 {
                return Err(format!("unknown planet id {planet}"));
            }
            Ok(norm360(BASE_LONS[p] + SPEEDS[p] * (jd_ut - JD_UT)))
        }
    }

    /// Fixed longitudes for the standalone `drik_bala` lagna-tie
    /// regression (see `drik_bala_uses_real_lagna_in_mercury_tie_break`).
    struct FixedEphemeris {
        lons: [f64; 9],
    }
    impl Ephemeris for FixedEphemeris {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            let p = planet as usize;
            if p > 8 {
                return Err(format!("unknown planet id {planet}"));
            }
            Ok(self.lons[p])
        }
    }

    #[test]
    fn delhi_stub_shadbala_properties() {
        let eph = LinearEphemeris;
        let set = shadbala(&eph, JD_UT, TZ, LAT, LON, LAGNA).unwrap();
        assert_eq!(set.per_planet.len(), 7);
        for p in 0..7 {
            let row = set.per_planet[PLANET_NAMES[p]];
            assert!(
                row.total_shashtiamsa.is_finite() && row.total_shashtiamsa > 0.0,
                "{p}"
            );
            assert!(row.total_rupas > 0.0);
        }
        // Exact naisargika constants (const.naisargika_bala[:7]).
        let expected = [60.0, 51.43, 17.14, 25.71, 34.29, 42.86, 8.57];
        for p in 0..7 {
            assert_eq!(
                set.per_planet[PLANET_NAMES[p]].naisargika_bala, expected[p],
                "naisargika {p}"
            );
        }
        // Component sum consistency (totals are py_round2-rounded).
        for p in 0..7 {
            let r = set.per_planet[PLANET_NAMES[p]];
            let s = r.sthana_bala
                + r.kaala_bala
                + r.dig_bala
                + r.cheshta_bala
                + r.naisargika_bala
                + r.drik_bala;
            assert!(
                (s - r.total_shashtiamsa).abs() < 0.02,
                "{p}: {s} vs {}",
                r.total_shashtiamsa
            );
        }
        eprintln!("stub shadbala: {set:?}");
    }

    #[test]
    fn delhi_stub_vargeeya_and_other_blocks() {
        let eph = LinearEphemeris;
        let pancha = pancha_vargeeya_bala(&eph, JD_UT).unwrap();
        let dwadsa = dwadhasa_vargeeya_bala(&eph, JD_UT).unwrap();
        assert_eq!(pancha.len(), 7);
        assert_eq!(dwadsa.len(), 7);
        for p in 0..7 {
            assert!(pancha[PLANET_NAMES[p]].is_finite());
            assert!((0..=12).contains(&dwadsa[PLANET_NAMES[p]]));
        }
        let harsha = harsha_bala(&eph, JD_UT, TZ, LAT, LON, LAGNA, 1).unwrap();
        assert_eq!(harsha.len(), 7);
        let bb = bhava_bala(&eph, JD_UT, TZ, LAT, LON, LAGNA).unwrap();
        assert_eq!(bb.per_house.len(), 12);
        for (i, row) in bb.per_house.iter().enumerate() {
            assert_eq!(row.house, (i + 1) as u8);
            assert!(row.total_shashtiamsa.is_finite());
        }
        let bd = bhava_drishti_bala(&eph, JD_UT, LAT, LAGNA).unwrap();
        assert_eq!(bd.len(), 12);
        let mat = planet_aspect_relationship_table(&eph, JD_UT).unwrap();
        assert_eq!(mat.len(), 9);
        assert!(mat.iter().all(|r| r.len() == 9));
        eprintln!("stub pancha: {pancha:?}");
        eprintln!("stub dwadsa: {dwadsa:?}");
        eprintln!("stub harsha: {harsha:?}");
        eprintln!("stub bhava_bala: {bb:?}");
        eprintln!("stub bhava_drishti: {bd:?}");
    }

    #[test]
    fn cusps_anchored_match_lagna_and_opposite() {
        let bm = bhaava_madhya_kp_anchored(JD_UT, LAT, LAGNA, lahiri_ayanamsa_deg(JD_UT));
        assert!((bm[0] - LAGNA).abs() < 1e-9);
        assert!((bm[6] - norm360(LAGNA + 180.0)).abs() < 1e-9);
        assert!((bm[9] - 259.0581).abs() < 0.01, "MC sidereal {}", bm[9]);
        assert!((bm[3] - 79.0581).abs() < 0.01, "IC sidereal {}", bm[3]);
        assert!((bm[1] - 29.6122).abs() < 0.01, "H2 {}", bm[1]);
    }

    #[test]
    fn calendar_helpers_match_known_jds() {
        assert_eq!(gregorian_of_jd_local(2447893.023611111).0, 1990);
        let (y, m, d, h) = gregorian_of_jd_local(2447893.023611111);
        assert_eq!((y, m, d), (1990, 1, 1));
        assert!((h - 12.5666667).abs() < 1e-4, "{h}");
        assert!((jd_midnight(1900, 1, 1) - 2415020.5).abs() < 1e-9);
        assert_eq!(civil_from_days(days_from_civil(1990, 1, 1)), (1990, 1, 1));
        assert_eq!(civil_from_days(days_from_civil(2000, 2, 29)), (2000, 2, 29));
        assert_eq!(civil_from_days(days_from_civil(1900, 3, 1)), (1900, 3, 1));
        // Valid proleptic-Gregorian dates use exact::civil_day_number.
        let start = days_from_civil(1800, 1, 1);
        let end = days_from_civil(2399, 12, 31);
        for days in start..=end {
            let (ey, em, ed) = civil_from_days(days);
            let exact = jyotish_core::exact::civil_day_number(ey as u64, em as u64, ed as u64)
                as i64
                - 719_468;
            assert_eq!(days, exact, "civil day mismatch at {ey}-{em}-{ed}");
            assert_eq!(days_from_civil(ey, em, ed), exact);
        }
    }

    #[test]
    fn py_round_half_even() {
        assert_eq!(py_round2(0.125), 0.12);
        assert_eq!(py_round2(0.375), 0.38);
        assert_eq!(py_round2(-0.125), -0.12);
        assert_eq!(py_round2(491.984), 491.98);
    }

    #[test]
    fn invalid_inputs_error() {
        let eph = LinearEphemeris;
        assert!(shadbala(&eph, f64::NAN, TZ, LAT, LON, LAGNA).is_err());
        assert!(shadbala(&eph, JD_UT, TZ, 91.0, LON, LAGNA).is_err());
        assert!(pancha_vargeeya_bala(&eph, f64::INFINITY).is_err());
        assert!(drik_bala(&eph, f64::NAN, LAGNA).is_err());
    }

    #[test]
    fn drik_bala_uses_real_lagna_in_mercury_tie_break() {
        // Audit repro (BUG-36): Sun 16, Moon 30, Mars 65, Mercury 0,
        // Jupiter 6, Venus 95, Saturn 155, Rahu 90, Ketu 270; real
        // Lagna Leo 130 deg. Aries holds Sun (malefic) and Jupiter
        // (benefic) -> Mercury tie. With the real Lagna (not in Aries)
        // Jupiter is closest (benefic); a phantom Aries 0 Lagna is
        // closer to Mercury and would make Mercury malefic.
        let eph = FixedEphemeris {
            lons: [16.0, 30.0, 65.0, 0.0, 6.0, 95.0, 155.0, 90.0, 270.0],
        };
        let real = drik_bala(&eph, 0.0, 130.0).unwrap();
        assert_eq!(real, vec![-7.5, -7.5, -8.12, -8.12, -7.5, 18.12, 2.5]);
        // The old phantom Aries 0 Lagna behavior, for contrast.
        let phantom = drik_bala(&eph, 0.0, 0.0).unwrap();
        assert_eq!(phantom, vec![-7.5, -7.5, -18.12, -8.12, -7.5, -3.12, -2.5]);
    }

    fn angular_diff(a: f64, b: f64) -> f64 {
        ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs()
    }

    #[test]
    fn kp_cusps_prefer_backend_houses_and_high_lat_fallback() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        // High-latitude Placidus chart where the old constant-obliquity
        // anchored approximation erred by ~0.4 deg.
        let lat = 66.0;
        let lon = 15.0;
        let h = eph
            .houses(JD_UT, lat, lon, b'P')
            .expect("Placidus defined at lat 66 for this epoch");
        let lagna = h.ascendant_deg;
        let ayan = eph
            .ayanamsa_deg(JD_UT)
            .unwrap_or_else(|_| lahiri_ayanamsa_deg(JD_UT));

        // Known-place path uses the backend cusps directly.
        let backend = resolve_kp_cusps(&eph, JD_UT, lat, Some(lon), lagna, ayan);
        for i in 0..12 {
            assert!(
                angular_diff(backend[i], h.cusps_deg[i]) < 1e-9,
                "backend cusp {i}: {} vs {}",
                backend[i],
                h.cusps_deg[i]
            );
        }
        assert!((backend[0] - lagna).abs() < 1e-12);
        assert!(angular_diff(backend[6], lagna + 180.0) < 1e-9);

        // Lagna-only path recovers the same geometry via an equivalent
        // longitude from the backend houses capability.
        let lagna_only = resolve_kp_cusps(&eph, JD_UT, lat, None, lagna, ayan);
        for i in 0..12 {
            assert!(
                angular_diff(lagna_only[i], h.cusps_deg[i]) < 0.01,
                "lagna-only cusp {i}: {} vs {}",
                lagna_only[i],
                h.cusps_deg[i]
            );
        }

        // Stub backend (no houses): fallback uses true obliquity of date
        // and stays much closer than the old constant-obliquity ~0.43 deg.
        let stub = LinearEphemeris;
        let fallback = resolve_kp_cusps(&stub, JD_UT, lat, Some(lon), lagna, ayan);
        let mut max_diff = 0.0f64;
        for i in 0..12 {
            max_diff = max_diff.max(angular_diff(fallback[i], h.cusps_deg[i]));
        }
        assert!(
            max_diff < 0.05,
            "true-obliquity fallback max cusp error {max_diff:.4} deg"
        );
        assert!((fallback[0] - lagna).abs() < 1e-12);
    }

    #[test]
    fn ayana_declinations_wrap_tropical_longitude_mod_360() {
        // Sun/Moon near the end of Pisces with Lahiri-like ayanamsa:
        // sidereal 342.23 + 22.67 = 364.90 => tropical 4.90 North.
        // Must agree with evaluating 4.90 deg with zero ayanamsa.
        let wrapped = Ctx {
            jd_ut: 0.0,
            jd_local: 0.0,
            tz_hours: 0.0,
            lat_deg: 0.0,
            lon_deg: 0.0,
            lagna_deg: 0.0,
            lons: [11.0 * 30.0 + 12.23; 9],
            ayanamsa: 22.67,
            benefics: Vec::new(),
            malefics: Vec::new(),
            kp_cusps: None,
        };
        let reference = Ctx {
            jd_ut: 0.0,
            jd_local: 0.0,
            tz_hours: 0.0,
            lat_deg: 0.0,
            lon_deg: 0.0,
            lagna_deg: 0.0,
            lons: [4.90; 9],
            ayanamsa: 0.0,
            benefics: Vec::new(),
            malefics: Vec::new(),
            kp_cusps: None,
        };
        let got = classical_declinations(&wrapped);
        let exp = classical_declinations(&reference);
        for p in 0..7 {
            assert!(
                (got[p] - exp[p]).abs() < 1e-12,
                "planet {p}: wrapped {} vs reference {}",
                got[p],
                exp[p]
            );
        }
        // Sun is in [0,180) -> positive sign; Moon negative sign.
        assert!((got[0] - 1.9810420564140974).abs() < 1e-9, "Sun {}", got[0]);
        assert!((got[1] + 1.9810420564140974).abs() < 1e-9, "Moon {}", got[1]);
    }

    /// Oracle spot values (service.py strength_block / strength.py
    /// shad_bala for Delhi 1990-01-01 12:34 +5:30, Lahiri profile),
    /// checked against the real Swiss backend when the PyJHora .se1
    /// directory is present. Tolerances absorb the documented
    /// cusp/sunrise/ayanamsa approximations.
    #[test]
    fn delhi_oracle_spot_values() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let ephe_dir = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";
        if !std::path::Path::new(ephe_dir).exists() {
            eprintln!("skipping oracle spot test: {ephe_dir} not present");
            return;
        }
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, ephe_dir);
        let set = shadbala(&eph, JD_UT, TZ, LAT, LON, LAGNA).unwrap();
        // [sthana, kaala, dig, cheshta, drik, total] per planet.
        let expected: [[f64; 6]; 7] = [
            [194.80, 163.68, 59.28, 0.0, 14.22, 491.98],
            [136.26, 168.49, 15.91, 0.0, -4.58, 367.51],
            [186.05, 46.11, 49.03, 12.01, 4.93, 315.27],
            [136.83, 133.52, 32.04, 69.65, 10.45, 408.20],
            [181.53, 255.67, 34.81, 62.34, -22.56, 546.08],
            [173.93, 81.88, 7.82, 66.50, 7.82, 380.81],
            [211.86, 103.01, 31.32, 1.63, 12.97, 369.36],
        ];
        for p in 0..7 {
            let r = set.per_planet[PLANET_NAMES[p]];
            let got = [
                r.sthana_bala,
                r.kaala_bala,
                r.dig_bala,
                r.cheshta_bala,
                r.drik_bala,
                r.total_shashtiamsa,
            ];
            for (i, (g, e)) in got.iter().zip(expected[p].iter()).enumerate() {
                assert!(
                    (g - e).abs() < 0.6,
                    "{} comp {i}: got {g}, oracle {e}",
                    PLANET_NAMES[p]
                );
            }
        }
        let pancha = pancha_vargeeya_bala(&eph, JD_UT).unwrap();
        let pancha_exp = [10.26, 10.19, 18.45, 11.33, 17.85, 15.04, 13.78];
        for p in 0..7 {
            assert!(
                (pancha[PLANET_NAMES[p]] - pancha_exp[p]).abs() < 0.05,
                "pancha {p}: {} vs {}",
                pancha[PLANET_NAMES[p]],
                pancha_exp[p]
            );
        }
        let dwadsa = dwadhasa_vargeeya_bala(&eph, JD_UT).unwrap();
        let dwadsa_exp = [5, 2, 8, 3, 3, 6, 6];
        for p in 0..7 {
            assert_eq!(dwadsa[PLANET_NAMES[p]], dwadsa_exp[p], "dwadsa {p}");
        }
        let harsha = harsha_bala(&eph, JD_UT, TZ, LAT, LON, LAGNA, 1).unwrap();
        let harsha_exp = [10, 0, 10, 0, 10, 0, 0];
        for p in 0..7 {
            assert_eq!(harsha[PLANET_NAMES[p]], harsha_exp[p], "harsha {p}");
        }
        let bb = bhava_bala(&eph, JD_UT, TZ, LAT, LON, LAGNA).unwrap();
        let bb_exp = [
            574.82, 345.35, 385.81, 448.65, 435.61, 516.77, 408.20, 391.51, 362.33, 606.08, 390.25,
            419.36,
        ];
        for (i, row) in bb.per_house.iter().enumerate() {
            assert!(
                (row.total_shashtiamsa - bb_exp[i]).abs() < 1.0,
                "bhava {}: {} vs {}",
                i + 1,
                row.total_shashtiamsa,
                bb_exp[i]
            );
        }
        let bd = bhava_drishti_bala(&eph, JD_UT, LAT, LAGNA).unwrap();
        let bd_exp = [
            -1.26, 10.08, -5.0, 10.45, 18.1, 4.79, 0.0, 0.7, 7.06, 0.0, 10.89, 0.0,
        ];
        for (i, row) in bd.iter().enumerate() {
            assert!(
                (row.value - bd_exp[i]).abs() < 0.3,
                "bhava drishti {}: {} vs {}",
                i + 1,
                row.value,
                bd_exp[i]
            );
        }
        let mat = planet_aspect_relationship_table(&eph, JD_UT).unwrap();
        // Sun row (aspecting Sun) and Jupiter row spot checks.
        assert!(
            (mat[0][1] - 9.95).abs() < 0.2,
            "aspect Sun->Moon {}",
            mat[0][1]
        );
        assert!(
            (mat[4][0] - 57.28).abs() < 0.2,
            "aspect Jupiter->Sun {}",
            mat[4][0]
        );
        eprintln!("oracle shadbala: {set:?}");
    }

    /// Delhi vimshopaka oracle values (service strength_block output
    /// for Delhi 1990, recorded in parity/strengths_vectors.json;
    /// verified live against the PyJHora service). Rows are
    /// [Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn, Rahu, Ketu].
    const DELHI_VIMSHOPAKA_SHAD: [f64; 9] = [13.85, 12.2, 16.0, 13.75, 6.75, 15.2, 10.8, 12.2, 8.6];
    const DELHI_VIMSHOPAKA_SAPTA: [f64; 9] =
        [13.45, 12.8, 15.275, 13.25, 7.5, 13.525, 10.375, 12.2, 8.475];
    const DELHI_VIMSHOPAKA_DHASA: [f64; 9] = [
        13.35, 10.6, 15.975, 12.25, 8.275, 15.225, 10.825, 13.35, 8.35,
    ];

    #[test]
    fn delhi_stub_vimshopaka_matches_oracle() {
        // The stub reproduces the Delhi longitudes exactly at
        // JD_UT, so every vimshopaka score must match the oracle
        // service values to <=0.01 (goal; expect ~1e-9).
        let eph = LinearEphemeris;
        let all = vimshopaka_bala(&eph, JD_UT, LAGNA).unwrap();
        let check = |set: &BTreeMap<String, VimshopakaRow>, exp: &[f64; 9], label: &str| {
            let mut max_diff = 0.0f64;
            for p in 0..9 {
                let row = &set[PLANET_NAMES[p]];
                let diff = (row.score - exp[p]).abs();
                max_diff = max_diff.max(diff);
                assert!(
                    diff <= 0.01,
                    "{label} {}: got {}, oracle {}",
                    PLANET_NAMES[p],
                    row.score,
                    exp[p]
                );
            }
            eprintln!("{label} max diff {max_diff:.6}");
        };
        check(&all.shadvarga, &DELHI_VIMSHOPAKA_SHAD, "shadvarga");
        check(&all.saptavarga, &DELHI_VIMSHOPAKA_SAPTA, "saptavarga");
        check(&all.dasavarga, &DELHI_VIMSHOPAKA_DHASA, "dasavarga");
        // Count/group/amsa shaping spot checks (Delhi service values).
        let sun = &all.shadvarga["Sun"];
        assert_eq!(
            (sun.count, sun.group.as_str(), sun.amsa_name.as_str()),
            (1, "D3", "No Amsa")
        );
        let mars = &all.shadvarga["Mars"];
        assert_eq!(
            (mars.count, mars.group.as_str(), mars.amsa_name.as_str()),
            (2, "D1/D9", "Kimsukaamsa")
        );
        let ketu = &all.dasavarga["Ketu"];
        assert_eq!(
            (ketu.count, ketu.group.as_str(), ketu.amsa_name.as_str()),
            (2, "D3/D10", "Paarijaataamsa")
        );
        // Shodhasa set runs and stays in the theoretical [0, 20] band.
        assert_eq!(all.shodhasavarga.len(), 9);
        for p in 0..9 {
            let s = all.shodhasavarga[PLANET_NAMES[p]].score;
            assert!((0.0..=20.0).contains(&s), "shodhasa {p}: {s}");
        }
        // Per-set entry points agree with the combined call.
        let shad = vimshopaka_shadvarga_bala(&eph, JD_UT, LAGNA).unwrap();
        assert_eq!(shad, all.shadvarga);
    }

    /// Real-ephemeris vimshopaka check for all three parity samples
    /// vs the service-recorded values in
    /// parity/strengths_vectors.json (Delhi above; Mumbai/Sydney
    /// vimshopaka blocks transcribed in the test body). Requires
    /// JHORA_EPHE_DIR (PyJHora .se1 files); falls back to the
    /// default PyJHora ephemeris path.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn vimshopaka_oracle_all_samples_real_ephemeris() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let ephe_dir = std::env::var("JHORA_EPHE_DIR")
            .unwrap_or_else(|_| r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe".to_string());
        if !std::path::Path::new(&ephe_dir).exists() {
            eprintln!("skipping vimshopaka oracle test: {ephe_dir} not present");
            return;
        }
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, ephe_dir);
        // (jd_ut, lagna_deg, [shad, sapta, dhava] scores Sun..Ketu)
        let samples: [(f64, f64, [[f64; 9]; 3]); 3] = [
            (
                JD_UT,
                LAGNA,
                [
                    DELHI_VIMSHOPAKA_SHAD,
                    DELHI_VIMSHOPAKA_SAPTA,
                    DELHI_VIMSHOPAKA_DHASA,
                ],
            ),
            (
                2451604.270139, // Mumbai 2000-02-29 23:59 +5:30 (UT)
                210.706787,
                [
                    [10.8, 13.25, 16.6, 16.75, 14.8, 16.2, 13.2, 6.1, 13.1],
                    [
                        12.6, 12.475, 16.075, 17.625, 14.0, 16.65, 12.6, 7.225, 14.125,
                    ],
                    [
                        13.575, 13.425, 14.275, 16.35, 13.0, 16.4, 15.15, 7.525, 12.5,
                    ],
                ],
            ),
            (
                2461040.822917, // Sydney 2025-12-31 18:45 +11 (UT)
                57.292245,
                [
                    [11.9, 10.3, 10.25, 8.85, 5.5, 7.6, 13.9, 13.8, 10.5],
                    [
                        10.275, 9.7, 10.875, 9.475, 6.875, 9.475, 14.825, 14.25, 11.75,
                    ],
                    [
                        10.675, 10.75, 12.65, 12.5, 11.375, 7.525, 15.45, 15.075, 11.4,
                    ],
                ],
            ),
        ];
        for (jd, lagna, sets) in samples {
            let all = vimshopaka_bala(&eph, jd, lagna).unwrap();
            let got_sets = [&all.shadvarga, &all.saptavarga, &all.dasavarga];
            let mut max_diff = 0.0f64;
            for (set, exp) in got_sets.iter().zip(sets.iter()) {
                for p in 0..9 {
                    let diff = (set[PLANET_NAMES[p]].score - exp[p]).abs();
                    max_diff = max_diff.max(diff);
                }
            }
            eprintln!("jd {jd}: max vimshopaka diff {max_diff:.6}");
            assert!(max_diff <= 0.01, "jd {jd}: max diff {max_diff}");
        }
    }
}
