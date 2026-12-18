// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ashtakavarga: Bhinna (BAV), Samudaya (SAV) and Prastara ashtakavarga,
//! Trikona + Ekadhipatya Sodhana, and Shodhya Pindas (Rasi/Graha).
//!
//! Parity port of PyJHora `jhora/horoscope/chart/ashtakavarga.py`
//! (`get_ashtaka_varga`, `_trikona_sodhana`, `_ekadhipatya_sodhana`,
//! `_sodhya_pindas`, `sodhaya_pindas`), the benefic-bindu tables and
//! multiplier constants in `jhora/const.py`, and the house-list token
//! construction in `app/service.py` (`_ashtakavarga_block`,
//! `_house_list_strings`).
//!
//! # Python return-shape mapping
//!
//! Python `get_ashtaka_varga(house_list, ...)` returns a 3-tuple:
//!
//! | # | Python element              | Rust ([`AshResult`]) |
//! |---|-----------------------------|----------------------|
//! | 0 | `binna_ashtaka_varga` (8x12) | [`AshResult::bav`]   |
//! | 1 | `samudhaya_ashtaka_varga` (12) | [`AshResult::sav`]   |
//! | 2 | `prastara_ashtaka_varga` (8x10x12) | [`AshResult::prastara`] |
//!
//! [`get_ashtaka_varga`] returns exactly elements 0 and 1 as a tuple
//! `(bav, sav)` (the shape `app/service.py` consumes);
//! [`get_ashtaka_varga_full`] returns the full [`AshResult`].
//!
//! `bav` rows are indexed 0..7 = Sun, Moon, Mars, Mercury, Jupiter,
//! Venus, Saturn, Lagna; columns 0..12 = Aries..Pisces (absolute signs).
//! Classical row totals for a complete chart are
//! `[48, 49, 39, 54, 56, 52, 39, 49]`, and the SAV (first 7 rows,
//! default options) always totals 337.
//!
//! `prastara[p][op][r]` is 1 when contributor `op` (0..7, 7 = Lagna)
//! gives target `p` a benefic bindu in sign `r` (non-reverse mode).
//! Index 9 of the second axis is the per-element total row
//! (`prastara[p][9] == bav[p]`); index 8 is never written by the
//! Python code and stays zero. This mirrors the Python allocation
//! `[[[0]*12 for _ in range(10)] for _ in range(8)]` (the trimming
//! slice on line 158 of `ashtakavarga.py` slices the outer axis
//! only, despite the docstring claiming `[0..7][0..7][0..11]`).
//!
//! # Deliberate divergences from Python (defensive, value-preserving)
//!
//! * Inputs are never mutated. Python `_trikona_sodhana` shallow-copies
//!   (`binna[:]`) and mutates the caller's rows in place; the Rust
//!   functions deep-clone, so results are equal but the caller's grid
//!   is untouched.
//! * A chart missing a planet (or the Lagna), a `house_list` shorter
//!   than 12 entries, or an empty `house_list` contributes zeros
//!   instead of raising `KeyError`/`IndexError` as Python does. The
//!   empty-chart edge therefore yields zero grids, never a panic.
//! * Short BAV rows passed to the sodhana functions are zero-padded
//!   to 12 columns; missing rows are treated as zero rows. The output
//!   row count matches the input row count (rows beyond 8 are passed
//!   through unchanged), as in Python.
//!
//! # House-list token format (mirrors `app/service.py`)
//!
//! `house_list[sign]` is a string of single-character tokens:
//! `'0'..'6'` = Sun..Saturn, `'7'` = Rahu and `'8'` = Ketu when present
//! in service positions (they occupy a sign for Ekadhipatya occupancy
//! but are never ashtakavarga contributors), `'L'` = Lagna. Tokens may
//! be concatenated (`"365"`, `"15L"`) or slash-separated (`"3/6/5"`,
//! the PVR book chart style); both parse identically. In
//! [`house_list_from_positions`] tokens are sorted exactly as the
//! service sorts them: `sorted(toks, key=lambda x: (x == "L", x))` —
//! digit strings ascending, `'L'` last.

// Bhava arudhas (sign + longitude), bhava-madhya spans and varnada
// lagnas — see the module docs in `chart_ext`.
pub mod chart_ext;

pub use chart_ext::{
    arudha_lagna_longitudes_varga, arudha_lagna_longitudes_varga_from_base,
    arudha_lagna_longitudes_varga_full, arudha_lagna_longitudes_varga_mixed,
    arudha_lagna_longitudes_varga_mixed_from_base, ascendant_at, atmakaraka,
    bhava_arudha_longitudes, bhava_arudha_longitudes_from_base, bhava_arudhas,
    bhava_arudhas_with_base, bhava_lagna_longitude, bhava_madhya, bhava_madhya_kn_rao,
    bhava_shifted_positions, bhava_spans_from_equal_cusps, bhava_spans_from_houses_system,
    bhava_spans_from_kp_cusps, bhava_spans_from_mids, bhava_spans_kn_rao_start_at_ascendant,
    bhava_spans_kp_at, bhava_spans_nakshatra_pada, bhava_spans_vehlow, bhava_spans_whole_sign,
    bhrigu_bindhu_at, bhrigu_bindhu_longitude, chandra_arudhas, chara_karakas, divisional_positions,
    extended_special_lagnas_at, fixed_sign_lord, ghati_lagna_longitude, graha_arudha_signs,
    graha_arudhas, hora_lagna_longitude, house_owner_from_positions, indu_lagna_at,
    indu_lagna_from_longitudes, karakamsa_sign, planet_name, pranapada_longitude,
    special_ascendant_longitude, sree_lagna_at, sree_lagna_from_moon_asc_longitudes,
    sripathi_cusps, stronger_planet, stronger_rasi, stronger_rasi_rules, surya_arudhas,
    varnada_lagna, varnada_lagna_longitudes, varnada_lagna_longitudes_with_method, varnada_lagnas,
    varnada_lagnas_with_method, vighati_lagna_longitude, Arudha, ArudhaVargaPosition, Arudhas,
    BhavaPoint, BhavaSpan, ExtendedSpecialLagnas, GrahaArudha, PosEntry, SpecialAscendantKind,
    SpecialLagna, VarnadaLagna, VarnadaMethod, BHAVA_ARUDHA_PREFIXES, HOUSE_LORDS_DICT,
    SPECIAL_LAGNA_CONTINUITY_DEFAULT, STANDARD_VARGA_FACTORS, VargaPosition,
};

/// Benefic-house tables from PyJHora `jhora/const.py` lines 357-365
/// (`ashtaka_varga_dict`).
///
/// `ASHTAKA_VARGA_HOUSES[target][source]` lists the house numbers
/// (1..12, counted from the source planet/lagna) that are benefic
/// for the target. Target and source are both indexed
/// 0..7 = Sun, Moon, Mars, Mercury, Jupiter, Venus, Saturn, Lagna.
pub const ASHTAKA_VARGA_HOUSES: [[&[u8]; 8]; 8] = [
    // "0" Sun (const.py:358)
    [
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 6, 10, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 5, 6, 9, 10, 11, 12],
        &[5, 6, 9, 11],
        &[6, 7, 12],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[3, 4, 6, 10, 11, 12],
    ],
    // "1" Moon (const.py:359)
    [
        &[3, 6, 7, 8, 10, 11],
        &[1, 3, 6, 7, 9, 10, 11],
        &[2, 3, 5, 6, 10, 11],
        &[1, 3, 4, 5, 7, 8, 10, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 4, 5, 7, 9, 10, 11],
        &[3, 5, 6, 11],
        &[3, 6, 10, 11],
    ],
    // "2" Mars (const.py:360)
    [
        &[3, 5, 6, 10, 11],
        &[3, 6, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 5, 6, 11],
        &[6, 10, 11, 12],
        &[6, 8, 11, 12],
        &[1, 4, 7, 8, 9, 10, 11],
        &[1, 3, 6, 10, 11],
    ],
    // "3" Mercury (const.py:361)
    [
        &[5, 6, 9, 11, 12],
        &[2, 4, 6, 8, 10, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[1, 3, 5, 6, 9, 10, 11, 12],
        &[6, 8, 11, 12],
        &[1, 2, 3, 4, 5, 8, 9, 11],
        &[1, 2, 4, 7, 8, 9, 10, 11],
        &[1, 2, 4, 6, 8, 10, 11],
    ],
    // "4" Jupiter (const.py:362)
    [
        &[1, 2, 3, 4, 7, 8, 9, 10, 11],
        &[2, 5, 7, 9, 11],
        &[1, 2, 4, 7, 8, 10, 11],
        &[1, 2, 4, 5, 6, 9, 10, 11],
        &[1, 2, 3, 4, 7, 8, 10, 11],
        &[2, 5, 6, 9, 10, 11],
        &[3, 5, 6, 12],
        &[1, 2, 4, 5, 6, 7, 9, 10, 11],
    ],
    // "5" Venus (const.py:363)
    [
        &[8, 11, 12],
        &[1, 2, 3, 4, 5, 8, 9, 11, 12],
        &[3, 4, 6, 9, 11, 12],
        &[3, 5, 6, 9, 11],
        &[5, 8, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9, 10, 11],
        &[3, 4, 5, 8, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9, 11],
    ],
    // "6" Saturn (const.py:364)
    [
        &[1, 2, 4, 7, 8, 10, 11],
        &[3, 6, 11],
        &[3, 5, 6, 10, 11, 12],
        &[6, 8, 9, 10, 11, 12],
        &[5, 6, 11, 12],
        &[6, 11, 12],
        &[3, 5, 6, 11],
        &[1, 3, 4, 6, 10, 11],
    ],
    // "7" Lagna (const.py:365)
    [
        &[3, 4, 6, 10, 11, 12],
        &[3, 6, 10, 11, 12],
        &[1, 3, 6, 10, 11],
        &[1, 2, 4, 6, 8, 10, 11],
        &[1, 2, 4, 5, 6, 7, 9, 10, 11],
        &[1, 2, 3, 4, 5, 8, 9],
        &[1, 3, 4, 6, 10, 11],
        &[3, 6, 10, 11],
    ],
];

/// Rasi mana (sign) multipliers, PVR book values.
/// `jhora/const.py` line 1359 (`RASIMANA_MULTIPLIERS[RASIMANA_PVR]`).
pub const RASIMANA_MULTIPLIERS_PVR: [i64; 12] = [7, 10, 8, 4, 10, 6, 7, 8, 9, 5, 11, 12];

/// Rasi mana (sign) multipliers, alternate (Horosoft) values.
/// `jhora/const.py` line 1360 (`RASIMANA_MULTIPLIERS[RASIMANA_ALTERNATE]`);
/// differs from PVR only at Virgo (index 5): 5 instead of 6.
pub const RASIMANA_MULTIPLIERS_ALTERNATE: [i64; 12] = [7, 10, 8, 4, 10, 5, 7, 8, 9, 5, 11, 12];

/// The default rasi mana multipliers selected by PyJHora:
/// `ashtakavarga_rasimana_multiplier_option = RASIMANA_ALTERNATE`
/// (`jhora/const.py` lines 1362-1363).
pub const RASIMANA_MULTIPLIERS_DEFAULT: [i64; 12] = RASIMANA_MULTIPLIERS_ALTERNATE;

/// Graha mana (planet) multipliers for Sun..Saturn.
/// `jhora/const.py` line 1364 (`ashtakavarga_grahamana_multipliers`).
pub const GRAHAMANA_MULTIPLIERS: [i64; 7] = [5, 5, 8, 5, 10, 7, 5];

/// Owner of a sign in `ashtakavarga_rasi_owners`
/// (`jhora/const.py` line 1349): `[4, 3, (0, 7), (2, 5), (8, 11), (1, 6), (9, 10)]`,
/// indexed by owning planet Sun..Saturn. The tuple entries are the
/// co-owned (dual-lordship) sign pairs used by Ekadhipatya Sodhana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RasiOwner {
    /// Single-owned sign index.
    Single(usize),
    /// Co-owned sign pair.
    Dual(usize, usize),
}

/// `ashtakavarga_rasi_owners`, verbatim (`jhora/const.py` line 1349).
pub const ASHTAKAVARGA_RASI_OWNERS: [RasiOwner; 7] = [
    RasiOwner::Single(4),   // Sun = Leo
    RasiOwner::Single(3),   // Moon = Cancer
    RasiOwner::Dual(0, 7),  // Mars = Aries/Scorpio
    RasiOwner::Dual(2, 5),  // Mercury = Gemini/Virgo
    RasiOwner::Dual(8, 11), // Jupiter = Sagittarius/Pisces
    RasiOwner::Dual(1, 6),  // Venus = Taurus/Libra
    RasiOwner::Dual(9, 10), // Saturn = Capricorn/Aquarius
];

/// The co-owned sign pairs filtered from [`ASHTAKAVARGA_RASI_OWNERS`],
/// in source order: Aries/Scorpio, Gemini/Virgo, Sagittarius/Pisces,
/// Taurus/Libra, Capricorn/Aquarius. Used by Ekadhipatya Sodhana.
pub const DUAL_SIGN_PAIRS: [(usize, usize); 5] = [(0, 7), (2, 5), (8, 11), (1, 6), (9, 10)];

/// Rasi mana multiplier selection, mirroring
/// `const.RASIMANA_MULTIPLIER_OPTION` (`jhora/const.py` lines 1355-1357)
/// plus Python's `rasimana_option=None` default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RasimanaOption {
    /// Python `None`: `const.ashtakavarga_rasimana_multipliers`,
    /// i.e. the table selected by
    /// `ashtakavarga_rasimana_multiplier_option` (ALTERNATE).
    #[default]
    Default,
    /// PVR book table (Virgo multiplier 6).
    Pvr,
    /// Alternate (Horosoft/astrobix) table (Virgo multiplier 5).
    Alternate,
}

impl RasimanaOption {
    /// The 12 sign multipliers (Aries..Pisces) for this option.
    pub fn multipliers(self) -> [i64; 12] {
        match self {
            RasimanaOption::Default | RasimanaOption::Alternate => RASIMANA_MULTIPLIERS_ALTERNATE,
            RasimanaOption::Pvr => RASIMANA_MULTIPLIERS_PVR,
        }
    }
}

/// Options for [`get_ashtaka_varga_with_options`], mirroring the optional
/// keyword arguments of Python `get_ashtaka_varga` (`ashtakavarga.py`
/// lines 34-43) and their `const.py` defaults (lines 1800-1811).
///
/// The six `p_v_*` flags resolve the Parasara vs Varahamihira
/// discrepancies (Rules A-F in `get_ashtaka_varga`); with the default
/// all-`True` values they are no-ops against the shipped tables, which
/// already embody the PV choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AshtakavargaOptions {
    /// `ashtakavarga_reverse_ashtakavarga` (default `false`): index BAV
    /// rows by contributor instead of by target planet.
    pub reverse_ashtakavarga: bool,
    /// `ashtakavarga_consolidate_houses` (default `false`): compute SAV
    /// as house offsets from each planet instead of absolute signs.
    pub consolidate_houses: bool,
    /// `ashtakavarga_include_lagna_as_planet` (default `false`): include
    /// the Lagna BAV row in SAV (SAV total becomes 337 + 49 = 386).
    pub include_lagna_as_planet: bool,
    /// Rule A: Moon benefic in the 9th from Moon (default `true`).
    pub moon_benefic_9_from_moon: bool,
    /// Rule B: Moon malefic in the 9th from Mars (default `true`).
    pub moon_malefic_9_from_mars: bool,
    /// Rule C: Moon benefic in the 2nd from Jupiter (default `true`).
    pub moon_benefic_2_from_jupiter: bool,
    /// Rule D: Moon malefic in the 12th from Jupiter (default `true`).
    pub moon_malefic_12_from_jupiter: bool,
    /// Rule E: Venus benefic in the 4th from Mars (default `true`).
    pub venus_benefic_4_from_mars: bool,
    /// Rule F: Venus malefic in the 5th from Mars (default `true`).
    pub venus_malefic_5_from_mars: bool,
}

impl Default for AshtakavargaOptions {
    fn default() -> Self {
        Self {
            reverse_ashtakavarga: false,
            consolidate_houses: false,
            include_lagna_as_planet: false,
            moon_benefic_9_from_moon: true,
            moon_malefic_9_from_mars: true,
            moon_benefic_2_from_jupiter: true,
            moon_malefic_12_from_jupiter: true,
            venus_benefic_4_from_mars: true,
            venus_malefic_5_from_mars: true,
        }
    }
}

/// Full result of the ashtakavarga computation, mirroring the 3-tuple
/// returned by Python `get_ashtaka_varga` (see crate docs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AshResult {
    /// Bhinna ashtakavarga, 8 rows (Sun..Saturn, Lagna) x 12 signs.
    pub bav: Vec<Vec<i64>>,
    /// Samudaya ashtakavarga (SAV), 12 absolute-sign totals.
    pub sav: Vec<i64>,
    /// Prastara ashtakavarga, 8 x 10 x 12; second-axis index 9 holds
    /// the row totals (`== bav[p]`), index 8 is always zero.
    pub prastara: Vec<Vec<Vec<i64>>>,
}

impl AshResult {
    /// Split into the `(bav, sav)` pair returned by
    /// [`get_ashtaka_varga`] (Python tuple elements 0 and 1).
    pub fn into_bav_sav(self) -> (Vec<Vec<i64>>, Vec<i64>) {
        (self.bav, self.sav)
    }

    /// Total of the SAV column (337 for a complete chart under
    /// default options).
    pub fn sav_total(&self) -> i64 {
        self.sav.iter().sum()
    }
}

/// Shodhya pindas for Sun..Saturn, mirroring the 3-tuple returned by
/// Python `sodhaya_pindas`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SodhyaPindas {
    /// Rasi (sign) pindas, planets Sun..Saturn.
    pub rasi_pindas: Vec<i64>,
    /// Graha (planet) pindas, planets Sun..Saturn.
    pub graha_pindas: Vec<i64>,
    /// Shodhya pindas = rasi + graha, planets Sun..Saturn.
    pub sodhya_pindas: Vec<i64>,
}

impl SodhyaPindas {
    /// Split into the `(rasi_pindas, graha_pindas, sodhya_pindas)`
    /// tuple returned by [`sodhaya_pindas`].
    pub fn into_tuple(self) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
        (self.rasi_pindas, self.graha_pindas, self.sodhya_pindas)
    }
}

/// Planet-to-sign map extracted from a house list: indices 0..6 are
/// Sun..Saturn, index 7 is the Lagna sign (`'L'` token). Mirrors
/// `utils.get_planet_to_house_dict_from_chart`
/// (`jhora/utils.py` lines 381-392) restricted to the contributors
/// `get_ashtaka_varga` actually reads: the Python dict is keyed by
/// `str(p) in planets` over `SUN_TO_KETU + ['L']` (planet ids 0..8),
/// of which only 0..6 and `'L'` are ever looked up (Rahu `7` and Ketu
/// `8` tokens occupy signs but contribute nothing). As in Python,
/// if a planet token appears in several signs the last sign wins.
fn planet_to_house(house_list: &[String]) -> [Option<usize>; 8] {
    let mut pos: [Option<usize>; 8] = [None; 8];
    for (sign, cell) in house_list.iter().take(12).enumerate() {
        for ch in cell.chars() {
            match ch {
                '0'..='6' => pos[ch as usize - '0' as usize] = Some(sign),
                'L' => pos[7] = Some(sign),
                _ => {}
            }
        }
    }
    pos
}

/// Whether a sign cell is occupied, mirroring the Ekadhipatya test
/// `chart_1d[r].strip() != ''`: any non-whitespace token — including
/// Rahu `'7'`/Ketu `'8'`-only cells — counts as occupied. Missing
/// signs (short list) count as empty.
fn sign_occupied(house_list: &[String], sign: usize) -> bool {
    house_list
        .get(sign)
        .map(|cell| !cell.trim().is_empty())
        .unwrap_or(false)
}

/// Working copy of the benefic tables with the Parasara/Varahamihira
/// Rules A-F (`ashtakavarga.py` lines 77-134) applied.
fn working_tables(options: &AshtakavargaOptions) -> Vec<Vec<Vec<i64>>> {
    let mut working: Vec<Vec<Vec<i64>>> = ASHTAKA_VARGA_HOUSES
        .iter()
        .map(|target| {
            target
                .iter()
                .map(|houses| houses.iter().map(|&h| h as i64).collect())
                .collect()
        })
        .collect();

    fn ensure(list: &mut Vec<i64>, house: i64) {
        if !list.contains(&house) {
            list.push(house);
            list.sort_unstable();
        }
    }
    fn remove(list: &mut Vec<i64>, house: i64) {
        list.retain(|&h| h != house);
    }

    // Rule A: Moon benefic in the 9th from Moon (target "1", source Moon=1).
    if options.moon_benefic_9_from_moon {
        ensure(&mut working[1][1], 9);
    } else {
        remove(&mut working[1][1], 9);
    }
    // Rule B: Moon malefic in the 9th from Mars (target "1", source Mars=2).
    if options.moon_malefic_9_from_mars {
        remove(&mut working[1][2], 9);
    } else {
        ensure(&mut working[1][2], 9);
    }
    // Rule C: Moon benefic in the 2nd from Jupiter (target "1", source Jupiter=4).
    if options.moon_benefic_2_from_jupiter {
        ensure(&mut working[1][4], 2);
    } else {
        remove(&mut working[1][4], 2);
    }
    // Rule D: Moon malefic in the 12th from Jupiter (target "1", source Jupiter=4).
    if options.moon_malefic_12_from_jupiter {
        remove(&mut working[1][4], 12);
    } else {
        ensure(&mut working[1][4], 12);
    }
    // Rule E: Venus benefic in the 4th from Mars (target "5", source Mars=2).
    if options.venus_benefic_4_from_mars {
        ensure(&mut working[5][2], 4);
    } else {
        remove(&mut working[5][2], 4);
    }
    // Rule F: Venus malefic in the 5th from Mars (target "5", source Mars=2).
    if options.venus_malefic_5_from_mars {
        remove(&mut working[5][2], 5);
    } else {
        ensure(&mut working[5][2], 5);
    }

    working
}

/// Compute the full ashtakavarga (BAV, SAV, Prastara) for a house list,
/// mirroring Python `get_ashtaka_varga` (`ashtakavarga.py` lines 34-175)
/// with explicit `options` in place of the keyword arguments.
pub fn get_ashtaka_varga_with_options(
    house_list: &[String],
    options: &AshtakavargaOptions,
) -> AshResult {
    let p_to_h = planet_to_house(house_list);
    let working = working_tables(options);

    let mut bav = vec![vec![0i64; 12]; 8];
    // [target/contributor][source/target][sign]; axis-1 index 9 = totals.
    let mut prastara = vec![vec![vec![0i64; 12]; 10]; 8];

    for (p, planet_houses) in working.iter().enumerate() {
        for (op, houses) in planet_houses.iter().enumerate() {
            // Source planet sign; op == 7 is the Lagna ('L'), not Rahu.
            let Some(pr) = p_to_h[op] else {
                continue;
            };
            for &raasi in houses {
                let r = ((raasi - 1) as usize + pr) % 12;
                if options.reverse_ashtakavarga {
                    bav[op][r] += 1;
                    prastara[op][p][r] = 1;
                    prastara[op][9][r] += 1;
                } else {
                    bav[p][r] += 1;
                    prastara[p][op][r] = 1;
                    prastara[p][9][r] += 1;
                }
            }
        }
    }

    let limit = if options.include_lagna_as_planet {
        8
    } else {
        7
    };
    let sav = if options.consolidate_houses {
        (0..12)
            .map(|h| {
                (0..limit)
                    .filter_map(|p_idx| p_to_h[p_idx].map(|ph| bav[p_idx][(h + ph) % 12]))
                    .sum()
            })
            .collect()
    } else {
        (0..12)
            .map(|r| (0..limit).map(|p| bav[p][r]).sum())
            .collect()
    };

    AshResult { bav, sav, prastara }
}

/// Full ashtakavarga with default options, mirroring Python
/// `get_ashtaka_varga(house_list)` (all `const.py` defaults:
/// non-reverse, non-consolidated, Lagna excluded from SAV, all
/// Parasara/Varahamihira rules in their default state).
pub fn get_ashtaka_varga_full(house_list: &[String]) -> AshResult {
    get_ashtaka_varga_with_options(house_list, &AshtakavargaOptions::default())
}

/// Bhinna and Samudaya ashtakavarga with default options: the first
/// two elements of Python `get_ashtaka_varga`'s return tuple, which
/// is the shape `app/service.py` (`_ashtakavarga_block`) consumes.
pub fn get_ashtaka_varga(house_list: &[String]) -> (Vec<Vec<i64>>, Vec<i64>) {
    get_ashtaka_varga_full(house_list).into_bav_sav()
}

/// Build the 12 per-sign house-list strings from planet positions,
/// mirroring `app/service.py` `_house_list_strings` (lines 1315-1322)
/// and `_ashtakavarga_block`'s inline equivalent (lines 340-347).
///
/// `positions` entries are `(graha_id, sign_index)`: ids 0..6 are
/// Sun..Saturn, id 9 is the Lagna (`'L'` token). Other ids (e.g. 7 =
/// Rahu, 8 = Ketu in service positions) are preserved as digit
/// tokens — occupying their sign for Ekadhipatya purposes — exactly
/// as the service builds them, though they never contribute bindus.
/// Per sign, tokens are sorted by `(token == "L", token)`: digit
/// strings ascending, then `'L'` last. Entries with `sign_index >= 12`
/// are skipped (Python would raise `IndexError`). Entries with
/// graha id `> 9` are also skipped: only ids `0..=9` are valid
/// (0..=6 planets, 7 = Rahu, 8 = Ketu, 9 = Lagna); a larger id would
/// produce a two-character token that downstream parsing would
/// misread as two separate single-digit tokens.
pub fn house_list_from_positions(positions: &[(u8, usize)]) -> Vec<String> {
    let mut per_sign: Vec<Vec<String>> = vec![Vec::new(); 12];
    for &(graha, sign) in positions {
        if graha > 9 {
            continue;
        }
        let Some(cell) = per_sign.get_mut(sign) else {
            continue;
        };
        if graha == 9 {
            cell.push("L".to_string());
        } else {
            cell.push(graha.to_string());
        }
    }
    per_sign
        .iter()
        .map(|toks| {
            let mut sorted: Vec<&String> = toks.iter().collect();
            // sorted(toks, key=lambda x: (x == "L", x))
            sorted.sort_by(|a, b| {
                (a.as_str() == "L")
                    .cmp(&(b.as_str() == "L"))
                    .then_with(|| a.cmp(b))
            });
            sorted.iter().map(|t| t.as_str()).collect()
        })
        .collect()
}

/// Ashtakavarga from planet positions with explicit options.
/// `positions` are `(graha_id, sign_index)` pairs as documented on
/// [`house_list_from_positions`].
pub fn ashtakavarga_from_positions_with_options(
    positions: &[(u8, usize)],
    options: &AshtakavargaOptions,
) -> AshResult {
    let house_list = house_list_from_positions(positions);
    get_ashtaka_varga_with_options(&house_list, options)
}

/// Ashtakavarga from planet positions with default options.
///
/// `positions` are `(graha_id, sign_index)` pairs: 0..6 = Sun..Saturn,
/// 9 = Lagna (7/8 = Rahu/Ketu occupy their sign but contribute no
/// bindus; ids > 9 are ignored, see [`house_list_from_positions`]),
/// `sign_index` 0..12 = Aries..Pisces.
pub fn ashtakavarga_from_positions(positions: &[(u8, usize)]) -> AshResult {
    ashtakavarga_from_positions_with_options(positions, &AshtakavargaOptions::default())
}

/// Normalize a BAV grid to 8 rows x 12 columns, zero-padding missing
/// rows/columns (see the crate-level divergence notes).
fn to_grid(binna: &[Vec<i64>]) -> [[i64; 12]; 8] {
    let mut grid = [[0i64; 12]; 8];
    for (r, row) in grid.iter_mut().enumerate() {
        if let Some(src) = binna.get(r) {
            for (c, cell) in row.iter_mut().enumerate() {
                if let Some(&v) = src.get(c) {
                    *cell = v;
                }
            }
        }
    }
    grid
}

/// Convert a normalized grid back to rows, preserving the input row
/// count (rows past the 8th are passed through verbatim).
fn from_grid(grid: &[[i64; 12]; 8], binna: &[Vec<i64>]) -> Vec<Vec<i64>> {
    let mut out: Vec<Vec<i64>> = grid.iter().map(|row| row.to_vec()).collect();
    out.truncate(binna.len());
    if binna.len() > 8 {
        out.extend(binna[8..].iter().cloned());
    }
    out
}

/// Trikona Sodhana on a normalized grid, mirroring `_trikona_sodhana`
/// (`ashtakavarga.py` lines 177-197): for each planet Sun..Saturn and
/// each triad of signs (r, r+4, r+8) — if any value is 0, no change;
/// if all three are equal, all become 0; otherwise the minimum is
/// subtracted from all three. The Lagna row (7) is untouched.
fn trikona_grid(grid: &mut [[i64; 12]; 8]) {
    for row in grid.iter_mut().take(7) {
        for r in 0..4 {
            let (a, b, c) = (row[r], row[r + 4], row[r + 8]);
            if a == 0 || b == 0 || c == 0 {
                continue;
            } else if a == b && b == c {
                row[r] = 0;
                row[r + 4] = 0;
                row[r + 8] = 0;
            } else {
                let min = a.min(b).min(c);
                row[r] -= min;
                row[r + 4] -= min;
                row[r + 8] -= min;
            }
        }
    }
}

/// Ekadhipatya Sodhana on a normalized grid, mirroring
/// `_ekadhipatya_sodhana` (`ashtakavarga.py` lines 198-263) including
/// the V4.8.9 equal-value rule 3c (empty sign value equal to the
/// occupied sign's value is reduced to 0). Lagna row untouched.
fn ekadhipatya_grid(grid: &mut [[i64; 12]; 8], house_list: &[String]) {
    for row in grid.iter_mut().take(7) {
        for &(r1, r2) in &DUAL_SIGN_PAIRS {
            let r1_occupied = sign_occupied(house_list, r1);
            let r2_occupied = sign_occupied(house_list, r2);

            // Rule 1: either value zero -> no reduction.
            // Rule 2: both signs occupied -> no reduction.
            if row[r1] == 0 || row[r2] == 0 || (r1_occupied && r2_occupied) {
                continue;
            } else if !r1_occupied && !r2_occupied {
                // Rule 4: both signs empty.
                if row[r1] != row[r2] {
                    // Rule 4(b): replace the higher with the lower.
                    let min = row[r1].min(row[r2]);
                    row[r1] = min;
                    row[r2] = min;
                } else {
                    // Rule 4(a): equal values -> both zero.
                    row[r1] = 0;
                    row[r2] = 0;
                }
            } else if r1_occupied {
                // Rule 3: r2 empty.
                if row[r2] <= row[r1] {
                    row[r2] = 0;
                } else {
                    row[r2] = row[r1];
                }
            } else {
                // Rule 3: r1 empty.
                if row[r1] <= row[r2] {
                    row[r1] = 0;
                } else {
                    row[r1] = row[r2];
                }
            }
        }
    }
}

/// Trikona Sodhana, mirroring Python `_trikona_sodhana`. Unlike the
/// Python original (which shallow-copies and mutates the caller's
/// rows), the input is left unchanged; the output preserves the
/// input's row count.
pub fn trikona_sodhana(binna: &[Vec<i64>]) -> Vec<Vec<i64>> {
    let mut grid = to_grid(binna);
    trikona_grid(&mut grid);
    from_grid(&grid, binna)
}

/// Ekadhipatya Sodhana applied to an (already trikona-sodhana'd) BAV,
/// mirroring Python `_ekadhipatya_sodhana`. The input is not mutated.
pub fn ekadhipatya_sodhana(
    binna_after_trikona: &[Vec<i64>],
    house_list: &[String],
) -> Vec<Vec<i64>> {
    let mut grid = to_grid(binna_after_trikona);
    ekadhipatya_grid(&mut grid, house_list);
    from_grid(&grid, binna_after_trikona)
}

/// Sodhita (reduced) BAV after Trikona + Ekadhipatya Sodhana,
/// mirroring the `sodhita_bav` computation in `app/service.py`
/// (`_ashtakavarga_block`, lines 371-376). The input is not mutated.
pub fn sodhita_bav(binna: &[Vec<i64>], house_list: &[String]) -> Vec<Vec<i64>> {
    let mut grid = to_grid(binna);
    trikona_grid(&mut grid);
    ekadhipatya_grid(&mut grid, house_list);
    from_grid(&grid, binna)
}

/// Shodhya pindas with an explicit rasi mana option, mirroring Python
/// `sodhaya_pindas` (`ashtakavarga.py` lines 306-343) composed with
/// `_sodhya_pindas` (lines 273-304): Trikona Sodhana, Ekadhipatya
/// Sodhana, then per planet Sun..Saturn
/// `rasi_pinda = sum(sodhita_bav[p] * rasimana)`,
/// `graha_pinda = sum(grahamana[rp] * sodhita_bav[p][sign_of(rp)])`,
/// `sodhya_pinda = rasi_pinda + graha_pinda`.
/// Returns `(rasi_pindas, graha_pindas, sodhya_pindas)`, each of
/// length 7 (Sun..Saturn). The input BAV is not mutated (Python
/// mutates it via the shallow copy in `_trikona_sodhana`).
pub fn sodhaya_pindas_with_rasimana(
    binna: &[Vec<i64>],
    house_list: &[String],
    rasimana: RasimanaOption,
) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    let sodhita = sodhita_bav(binna, house_list);
    let grid = to_grid(&sodhita);
    let multipliers = rasimana.multipliers();
    let p_to_h = planet_to_house(house_list);

    let mut rasi_pindas = vec![0i64; 7];
    let mut graha_pindas = vec![0i64; 7];
    let mut sodhya_pindas = vec![0i64; 7];
    for p in 0..7 {
        rasi_pindas[p] = grid[p]
            .iter()
            .zip(multipliers.iter())
            .map(|(&b, &m)| b * m)
            .sum();
        graha_pindas[p] = (0..7)
            .filter_map(|rp| p_to_h[rp].map(|sign| GRAHAMANA_MULTIPLIERS[rp] * grid[p][sign]))
            .sum();
        sodhya_pindas[p] = rasi_pindas[p] + graha_pindas[p];
    }
    (rasi_pindas, graha_pindas, sodhya_pindas)
}

/// Shodhya pindas with the default rasi mana multipliers, mirroring
/// Python `sodhaya_pindas(binna, house_list)` (rasimana option
/// `None`, i.e. the ALTERNATE table). Returns
/// `(rasi_pindas, graha_pindas, sodhya_pindas)`, each `[Sun..Saturn]`.
pub fn sodhaya_pindas(binna: &[Vec<i64>], house_list: &[String]) -> (Vec<i64>, Vec<i64>, Vec<i64>) {
    sodhaya_pindas_with_rasimana(binna, house_list, RasimanaOption::default())
}

/// Structured form of [`sodhaya_pindas_with_rasimana`].
pub fn sodhaya_pindas_detailed(
    binna: &[Vec<i64>],
    house_list: &[String],
    rasimana: RasimanaOption,
) -> SodhyaPindas {
    let (rasi_pindas, graha_pindas, sodhya_pindas) =
        sodhaya_pindas_with_rasimana(binna, house_list, rasimana);
    SodhyaPindas {
        rasi_pindas,
        graha_pindas,
        sodhya_pindas,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|s| s.to_string()).collect()
    }

    /// Delhi-1990 house list + ashtakavarga, from
    /// `parity/ashtakavarga_vectors.json` (oracle:
    /// `app/service.py` `_ashtakavarga_block`, Lahiri/Mean).
    const DELHI_HOUSE_LIST: [&str; 12] = ["", "", "4", "8", "", "", "", "2", "06", "357", "1", "L"];

    fn delhi_bav7() -> Vec<Vec<i64>> {
        vec![
            vec![2, 3, 6, 5, 4, 4, 4, 4, 7, 3, 3, 3], // Sun
            vec![6, 5, 2, 5, 4, 4, 5, 3, 4, 4, 3, 4], // Moon
            vec![3, 5, 4, 2, 4, 3, 2, 4, 5, 1, 2, 4], // Mars
            vec![4, 6, 4, 3, 5, 5, 4, 6, 5, 5, 2, 5], // Mercury
            vec![4, 4, 7, 3, 5, 6, 4, 5, 5, 4, 5, 4], // Jupiter
            vec![6, 4, 3, 4, 2, 5, 7, 4, 1, 5, 5, 6], // Venus
            vec![4, 3, 4, 2, 3, 3, 5, 3, 5, 3, 1, 3], // Saturn
        ]
    }

    #[test]
    fn delhi_bav_sav_match_parity_vectors() {
        let house_list = strings(&DELHI_HOUSE_LIST);
        let (bav, sav) = get_ashtaka_varga(&house_list);
        assert_eq!(bav.len(), 8);
        assert_eq!(&bav[..7], delhi_bav7().as_slice());
        assert_eq!(sav, vec![29, 30, 30, 24, 27, 30, 31, 29, 32, 25, 21, 29]);
        // Classic invariant.
        assert_eq!(sav.iter().sum::<i64>(), 337);
        // Classical BAV row totals, Lagna row included.
        let totals: Vec<i64> = bav.iter().map(|r| r.iter().sum()).collect();
        assert_eq!(totals, vec![48, 49, 39, 54, 56, 52, 39, 49]);
    }

    #[test]
    fn delhi_sodhana_pindas_and_sodhita_match_parity_vectors() {
        let house_list = strings(&DELHI_HOUSE_LIST);
        let (bav, _sav) = get_ashtaka_varga(&house_list);

        let (rasi, graha, sodhya) = sodhaya_pindas(&bav, &house_list);
        assert_eq!(rasi, vec![112, 62, 124, 100, 82, 129, 90]);
        assert_eq!(graha, vec![88, 5, 56, 54, 61, 22, 58]);
        assert_eq!(sodhya, vec![200, 67, 180, 154, 143, 151, 148]);
        for p in 0..7 {
            assert_eq!(sodhya[p], rasi[p] + graha[p], "planet {p}");
        }

        let expected_sodhita = vec![
            vec![0, 0, 3, 2, 2, 0, 1, 1, 5, 0, 0, 0], // Sun
            vec![2, 1, 0, 2, 0, 0, 1, 0, 0, 0, 1, 1], // Moon
            vec![0, 4, 2, 0, 1, 0, 0, 2, 2, 0, 0, 2], // Mars
            vec![0, 1, 2, 0, 1, 0, 1, 3, 1, 0, 0, 2], // Mercury
            vec![0, 0, 3, 0, 1, 0, 0, 2, 1, 0, 1, 1], // Jupiter
            vec![5, 0, 0, 0, 1, 1, 4, 0, 0, 1, 2, 2], // Venus
            vec![0, 0, 3, 0, 0, 0, 4, 1, 2, 0, 0, 1], // Saturn
        ];
        let sodhita = sodhita_bav(&bav, &house_list);
        assert_eq!(sodhita.len(), 8);
        assert_eq!(&sodhita[..7], expected_sodhita.as_slice());
        // The staged composition used by app/service.py agrees, and
        // neither stage mutates the caller's BAV.
        let staged = ekadhipatya_sodhana(&trikona_sodhana(&bav), &house_list);
        assert_eq!(staged, sodhita);
        assert_eq!(&bav[..7], delhi_bav7().as_slice());
    }

    #[test]
    fn delhi_prastara_totals_row_matches_bav_and_index8_is_zero() {
        let house_list = strings(&DELHI_HOUSE_LIST);
        let result = get_ashtaka_varga_full(&house_list);
        assert_eq!(result.prastara.len(), 8);
        for p in 0..8 {
            assert_eq!(result.prastara[p].len(), 10);
            assert_eq!(result.prastara[p][9], result.bav[p]);
            assert!(result.prastara[p][8].iter().all(|&v| v == 0));
            for op in 0..8 {
                assert!(result.prastara[p][op].iter().all(|&v| v == 0 || v == 1));
            }
        }
    }

    /// PVR book Chart 7 (`ashtakavarga.py` __main__, lines 349-360):
    /// proves the module's own worked example; expected BAV/SAV are
    /// the book values, expected pindas are the Python-oracle values
    /// for the default (ALTERNATE) rasimana option — which match the
    /// book's Sodhya Pindas at lines 361-362 — and, for contrast, the
    /// PVR-option oracle values.
    #[test]
    fn pvr_book_chart7_bav_sav_and_pindas() {
        let chart7 = strings(&["6/1/7", "", "", "", "", "", "8/4", "L", "3/2", "0", "5", ""]);
        let (bav, sav) = get_ashtaka_varga(&chart7);
        let expected_bav7 = vec![
            vec![4, 2, 3, 4, 6, 5, 5, 3, 2, 6, 6, 2],
            vec![6, 3, 5, 3, 5, 5, 6, 3, 3, 4, 4, 2],
            vec![3, 2, 3, 4, 2, 5, 4, 3, 3, 4, 3, 3],
            vec![4, 6, 4, 3, 4, 7, 4, 5, 6, 3, 5, 3],
            vec![4, 4, 3, 5, 6, 5, 6, 4, 6, 4, 3, 6],
            vec![3, 5, 5, 4, 6, 2, 3, 6, 5, 2, 7, 4],
            vec![3, 2, 2, 3, 5, 6, 3, 4, 1, 3, 6, 1],
        ];
        assert_eq!(&bav[..7], expected_bav7.as_slice());
        assert_eq!(sav, vec![27, 24, 25, 26, 34, 35, 31, 28, 26, 26, 34, 21]);
        assert_eq!(sav.iter().sum::<i64>(), 337);

        let (rasi, graha, sodhya) = sodhaya_pindas(&bav, &chart7);
        assert_eq!(rasi, vec![152, 85, 52, 95, 68, 154, 162]);
        assert_eq!(graha, vec![81, 55, 43, 33, 56, 54, 63]);
        assert_eq!(sodhya, vec![233, 140, 95, 128, 124, 208, 225]);
        for p in 0..7 {
            assert_eq!(sodhya[p], rasi[p] + graha[p], "planet {p}");
        }

        // PVR rasimana option (Virgo 6 instead of 5): oracle values.
        let (rasi_pvr, graha_pvr, sodhya_pvr) =
            sodhaya_pindas_with_rasimana(&bav, &chart7, RasimanaOption::Pvr);
        assert_eq!(rasi_pvr, vec![155, 86, 55, 99, 69, 154, 166]);
        assert_eq!(graha_pvr, graha);
        assert_eq!(sodhya_pvr, vec![236, 141, 98, 132, 125, 208, 229]);
    }

    #[test]
    fn empty_house_list_yields_zero_grids() {
        let (bav, sav) = get_ashtaka_varga(&[]);
        assert_eq!(bav, vec![vec![0i64; 12]; 8]);
        assert_eq!(sav, vec![0i64; 12]);

        let blank = strings(&[""; 12]);
        let full = get_ashtaka_varga_full(&blank);
        assert_eq!(full.bav, vec![vec![0i64; 12]; 8]);
        assert_eq!(full.sav_total(), 0);
        assert_eq!(full.prastara, vec![vec![vec![0i64; 12]; 10]; 8]);

        let (rasi, graha, sodhya) = sodhaya_pindas(&full.bav, &blank);
        assert_eq!(rasi, vec![0i64; 7]);
        assert_eq!(graha, vec![0i64; 7]);
        assert_eq!(sodhya, vec![0i64; 7]);
        assert_eq!(sodhita_bav(&full.bav, &blank), full.bav);
        assert_eq!(trikona_sodhana(&[]), Vec::<Vec<i64>>::new());
        assert_eq!(sodhita_bav(&[], &[]), Vec::<Vec<i64>>::new());
    }

    #[test]
    fn positions_convenience_matches_service_token_order_and_delhi() {
        // Delhi-1990 positions (graha, sign) reconstructed from the
        // parity-vector house list, incl. Rahu=7 / Ketu=8 tokens.
        let positions: [(u8, usize); 9] = [
            (4, 2),  // Jupiter, Gemini
            (8, 3),  // Ketu, Cancer
            (2, 7),  // Mars, Scorpio
            (0, 8),  // Sun, Sagittarius
            (6, 8),  // Saturn, Sagittarius
            (3, 9),  // Mercury, Capricorn
            (5, 9),  // Venus, Capricorn
            (7, 9),  // Rahu, Capricorn
            (1, 10), // Moon, Aquarius
        ];
        let with_lagna: Vec<(u8, usize)> =
            positions.iter().copied().chain([(9u8, 11usize)]).collect();
        // ("L" sorts last within its sign; digits ascending.)
        assert_eq!(
            house_list_from_positions(&with_lagna),
            strings(&DELHI_HOUSE_LIST)
        );

        let result = ashtakavarga_from_positions(&with_lagna);
        let direct = get_ashtaka_varga_full(&strings(&DELHI_HOUSE_LIST));
        assert_eq!(result.bav, direct.bav);
        assert_eq!(result.sav, direct.sav);
        assert_eq!(result.sav_total(), 337);

        // Token sorting: digits ascending, 'L' last.
        let hl = house_list_from_positions(&[(9, 0), (1, 0), (0, 0), (6, 0)]);
        assert_eq!(hl[0], "016L");
        // Out-of-range sign is skipped instead of panicking.
        assert_eq!(house_list_from_positions(&[(0, 12)]), strings(&[""; 12]));
    }

    #[test]
    fn rasimana_tables_and_defaults() {
        assert_eq!(
            RasimanaOption::Default.multipliers(),
            RASIMANA_MULTIPLIERS_ALTERNATE
        );
        assert_eq!(RASIMANA_MULTIPLIERS_DEFAULT, RASIMANA_MULTIPLIERS_ALTERNATE);
        // Sole difference between the tables: Virgo (index 5).
        for i in 0..12 {
            let diff = RASIMANA_MULTIPLIERS_PVR[i] - RASIMANA_MULTIPLIERS_ALTERNATE[i];
            assert_eq!(diff, if i == 5 { 1 } else { 0 }, "sign {i}");
        }
        assert_eq!(GRAHAMANA_MULTIPLIERS, [5, 5, 8, 5, 10, 7, 5]);
        // Dual pairs are exactly the tuple entries of the owners list.
        let duals: Vec<(usize, usize)> = ASHTAKAVARGA_RASI_OWNERS
            .iter()
            .filter_map(|o| match o {
                RasiOwner::Dual(a, b) => Some((*a, *b)),
                RasiOwner::Single(_) => None,
            })
            .collect();
        assert_eq!(duals, DUAL_SIGN_PAIRS.to_vec());
    }

    #[test]
    fn options_include_lagna_consolidate_reverse_and_pv_toggles() {
        let house_list = strings(&DELHI_HOUSE_LIST);

        // include_lagna_as_planet: SAV gains the Lagna BAV row (49).
        let opts = AshtakavargaOptions {
            include_lagna_as_planet: true,
            ..Default::default()
        };
        let r = get_ashtaka_varga_with_options(&house_list, &opts);
        assert_eq!(r.sav_total(), 337 + 49);

        // consolidate_houses: same grand total, different distribution.
        let opts = AshtakavargaOptions {
            consolidate_houses: true,
            ..Default::default()
        };
        let r = get_ashtaka_varga_with_options(&house_list, &opts);
        assert_eq!(r.sav_total(), 337);
        assert_ne!(r.sav, get_ashtaka_varga(&house_list).1);

        // reverse: indexed by contributor; prastara totals row still
        // equals the (transposed) bav rows.
        let opts = AshtakavargaOptions {
            reverse_ashtakavarga: true,
            ..Default::default()
        };
        let r = get_ashtaka_varga_with_options(&house_list, &opts);
        for p in 0..8 {
            assert_eq!(r.prastara[p][9], r.bav[p]);
        }
        assert_eq!(
            r.bav.iter().map(|row| row.iter().sum::<i64>()).sum::<i64>(),
            337 + 49
        );

        // Rule A off: Moon loses the 9th-from-Moon bindu. Delhi Moon
        // is in Aquarius (10), so sign (9-1+10)%12 = 6 (Libra) drops.
        let opts = AshtakavargaOptions {
            moon_benefic_9_from_moon: false,
            ..Default::default()
        };
        let r = get_ashtaka_varga_with_options(&house_list, &opts);
        assert_eq!(r.bav[1][6], delhi_bav7()[1][6] - 1);
    }

    // ---- Option-branch golden tests -----------------------------------
    // Oracle: `parity/ashtakavarga_options_vectors.json`, generated by
    // `parity/gen_ashtakavarga_options_vectors.py` calling Python
    // `get_ashtaka_varga(house_list, **kwargs)` directly
    // (jhora/horoscope/chart/ashtakavarga.py). Python kwargs are declared
    // at ashtakavarga.py:34-43; `None` defaults resolve from const.py at
    // ashtakavarga.py:53-71 (const.py:1800-1811: reverse/consolidate/
    // include_lagna = False, all six p_v_* rules = True). Mapping to the
    // Rust fields of `AshtakavargaOptions` is 1:1 by name:
    //   reverse_ashtakavarga        -> reverse_ashtakavarga   (py:148-155)
    //   consolidate_houses          -> consolidate_houses     (py:163-171)
    //   include_lagna_as_planet     -> include_lagna_as_planet (py:161,173)
    //   moon_benefic_9_from_moon    -> moon_benefic_9_from_moon     (Rule A, py:82-89)
    //   moon_malefic_9_from_mars    -> moon_malefic_9_from_mars     (Rule B, py:91-98)
    //   moon_benefic_2_from_jupiter -> moon_benefic_2_from_jupiter  (Rule C, py:100-107)
    //   moon_malefic_12_from_jupiter-> moon_malefic_12_from_jupiter (Rule D, py:109-116)
    //   venus_benefic_4_from_mars   -> venus_benefic_4_from_mars    (Rule E, py:118-125)
    //   venus_malefic_5_from_mars   -> venus_malefic_5_from_mars    (Rule F, py:127-134)
    // Each golden branch flips exactly one kwarg from its Python default.

    fn branch_options(branch: &str) -> AshtakavargaOptions {
        let d = AshtakavargaOptions::default();
        match branch {
            "default" => d,
            "reverse_ashtakavarga" => AshtakavargaOptions {
                reverse_ashtakavarga: true,
                ..d
            },
            "consolidate_houses" => AshtakavargaOptions {
                consolidate_houses: true,
                ..d
            },
            "include_lagna_as_planet" => AshtakavargaOptions {
                include_lagna_as_planet: true,
                ..d
            },
            "moon_benefic_9_from_moon_false" => AshtakavargaOptions {
                moon_benefic_9_from_moon: false,
                ..d
            },
            "moon_malefic_9_from_mars_false" => AshtakavargaOptions {
                moon_malefic_9_from_mars: false,
                ..d
            },
            "moon_benefic_2_from_jupiter_false" => AshtakavargaOptions {
                moon_benefic_2_from_jupiter: false,
                ..d
            },
            "moon_malefic_12_from_jupiter_false" => AshtakavargaOptions {
                moon_malefic_12_from_jupiter: false,
                ..d
            },
            "venus_benefic_4_from_mars_false" => AshtakavargaOptions {
                venus_benefic_4_from_mars: false,
                ..d
            },
            "venus_malefic_5_from_mars_false" => AshtakavargaOptions {
                venus_malefic_5_from_mars: false,
                ..d
            },
            other => panic!("unknown branch {other}"),
        }
    }

    /// Delhi default BAV, all 8 rows (rows 0..6 from
    /// `parity/ashtakavarga_vectors.json`; Lagna row from the options
    /// oracle `default` branch).
    fn delhi_default_bav8() -> Vec<Vec<i64>> {
        let mut rows = delhi_bav7();
        rows.push(vec![5, 4, 2, 2, 4, 5, 4, 5, 4, 5, 5, 4]); // Lagna
        rows
    }

    #[test]
    fn options_golden_delhi_reverse_consolidate_include_lagna() {
        let house_list = strings(&DELHI_HOUSE_LIST);
        let default_bav = delhi_default_bav8();

        // reverse_ashtakavarga=True (py:148-155): full transposed grid.
        let r =
            get_ashtaka_varga_with_options(&house_list, &branch_options("reverse_ashtakavarga"));
        assert_eq!(
            r.bav,
            vec![
                vec![2, 4, 4, 5, 3, 6, 8, 3, 3, 3, 4, 4],
                vec![6, 2, 2, 6, 2, 2, 3, 4, 8, 2, 2, 3],
                vec![4, 4, 4, 3, 7, 8, 2, 5, 5, 4, 5, 2],
                vec![3, 6, 7, 1, 3, 5, 6, 8, 3, 4, 2, 5],
                vec![8, 3, 3, 3, 1, 3, 4, 5, 3, 4, 3, 5],
                vec![4, 5, 4, 2, 4, 5, 3, 6, 3, 3, 4, 4],
                vec![4, 4, 3, 4, 4, 5, 7, 1, 4, 2, 5, 5],
                vec![3, 6, 5, 2, 7, 1, 2, 2, 7, 8, 1, 5],
            ]
        );
        assert_eq!(r.sav, vec![31, 28, 27, 24, 24, 34, 33, 32, 29, 22, 25, 28]);

        // consolidate_houses=True (py:163-171): BAV unchanged, only SAV
        // is recomputed as house offsets from each planet.
        let r = get_ashtaka_varga_with_options(&house_list, &branch_options("consolidate_houses"));
        assert_eq!(r.bav, default_bav);
        assert_eq!(r.sav, vec![36, 25, 27, 29, 26, 26, 31, 26, 29, 29, 30, 23]);

        // include_lagna_as_planet=True (py:161): BAV unchanged, SAV sums
        // all 8 rows (total 386 = 337 + Lagna BAV total 49).
        let r =
            get_ashtaka_varga_with_options(&house_list, &branch_options("include_lagna_as_planet"));
        assert_eq!(r.bav, default_bav);
        assert_eq!(r.sav, vec![34, 34, 32, 26, 31, 35, 35, 34, 36, 30, 26, 33]);
        assert_eq!(r.sav_total(), 386);
    }

    #[test]
    fn options_golden_delhi_pv_rule_toggles() {
        let house_list = strings(&DELHI_HOUSE_LIST);
        // (branch, affected row index, golden row, golden SAV).
        // Each toggle changes exactly one BAV cell (one bindu) in the
        // Moon row (Rules A-D) or Venus row (Rules E-F); the expected
        // grid is the default Delhi grid with that row substituted.
        let cases: [(&str, usize, [i64; 12], [i64; 12]); 6] = [
            (
                "moon_benefic_9_from_moon_false", // Rule A (py:82-89)
                1,
                [6, 5, 2, 5, 4, 4, 4, 3, 4, 4, 3, 4],
                [29, 30, 30, 24, 27, 30, 30, 29, 32, 25, 21, 29],
            ),
            (
                "moon_malefic_9_from_mars_false", // Rule B (py:91-98)
                1,
                [6, 5, 2, 6, 4, 4, 5, 3, 4, 4, 3, 4],
                [29, 30, 30, 25, 27, 30, 31, 29, 32, 25, 21, 29],
            ),
            (
                "moon_benefic_2_from_jupiter_false", // Rule C (py:100-107)
                1,
                [6, 5, 2, 4, 4, 4, 5, 3, 4, 4, 3, 4],
                [29, 30, 30, 23, 27, 30, 31, 29, 32, 25, 21, 29],
            ),
            (
                "moon_malefic_12_from_jupiter_false", // Rule D (py:109-116)
                1,
                [6, 6, 2, 5, 4, 4, 5, 3, 4, 4, 3, 4],
                [29, 31, 30, 24, 27, 30, 31, 29, 32, 25, 21, 29],
            ),
            (
                "venus_benefic_4_from_mars_false", // Rule E (py:118-125)
                5,
                [6, 4, 3, 4, 2, 5, 7, 4, 1, 5, 4, 6],
                [29, 30, 30, 24, 27, 30, 31, 29, 32, 25, 20, 29],
            ),
            (
                "venus_malefic_5_from_mars_false", // Rule F (py:127-134)
                5,
                [6, 4, 3, 4, 2, 5, 7, 4, 1, 5, 5, 7],
                [29, 30, 30, 24, 27, 30, 31, 29, 32, 25, 21, 30],
            ),
        ];
        for (branch, row_idx, golden_row, golden_sav) in cases {
            let r = get_ashtaka_varga_with_options(&house_list, &branch_options(branch));
            let mut expected = delhi_default_bav8();
            expected[row_idx] = golden_row.to_vec();
            assert_eq!(r.bav, expected, "{branch} BAV");
            assert_eq!(r.sav, golden_sav.to_vec(), "{branch} SAV");
        }
    }

    fn bav_checksum(bav: &[Vec<i64>]) -> i64 {
        // Flat row-major weighted checksum: sum(v * (flat_index+1)).
        bav.iter()
            .flatten()
            .enumerate()
            .map(|(i, v)| v * (i as i64 + 1))
            .sum()
    }

    fn sav_checksum(sav: &[i64]) -> i64 {
        sav.iter()
            .enumerate()
            .map(|(i, v)| v * (i as i64 + 1))
            .sum()
    }

    #[test]
    fn options_golden_checksums_all_samples_and_branches() {
        // (label, house_list, [(branch, bav_checksum, sav_checksum); 10])
        // transcribed from parity/ashtakavarga_options_vectors.json
        // (branch order fixed below). Full-grid equality for Delhi is
        // asserted by the two tests above; the other samples are pinned
        // by these exact checksums over all 96 BAV + 12 SAV cells.
        let branches = [
            "default",
            "reverse_ashtakavarga",
            "consolidate_houses",
            "include_lagna_as_planet",
            "moon_benefic_9_from_moon_false",
            "moon_malefic_9_from_mars_false",
            "moon_benefic_2_from_jupiter_false",
            "moon_malefic_12_from_jupiter_false",
            "venus_benefic_4_from_mars_false",
            "venus_malefic_5_from_mars_false",
        ];
        let samples: [(&str, [&str; 12], [(i64, i64); 10]); 4] = [
            (
                "Delhi-1990",
                DELHI_HOUSE_LIST,
                [
                    (18690, 2156),
                    (18726, 2167),
                    (18690, 2151),
                    (18690, 2490),
                    (18671, 2149),
                    (18706, 2160),
                    (18674, 2152),
                    (18704, 2158),
                    (18619, 2145),
                    (18762, 2168),
                ],
            ),
            (
                "Mumbai-2000",
                ["46", "", "", "7", "", "", "", "L", "1", "58", "03", "2"],
                [
                    (18755, 2238),
                    (18791, 2236),
                    (18755, 2281),
                    (18755, 2555),
                    (18738, 2233),
                    (18775, 2246),
                    (18741, 2236),
                    (18779, 2250),
                    (18692, 2235),
                    (18819, 2242),
                ],
            ),
            (
                "Sydney-2025",
                ["", "1L", "4", "", "8", "", "", "", "0235", "", "7", "6"],
                [
                    (18771, 2217),
                    (18807, 2222),
                    (18771, 2195),
                    (18771, 2571),
                    (18749, 2207),
                    (18788, 2222),
                    (18755, 2213),
                    (18785, 2219),
                    (18699, 2205),
                    (18832, 2218),
                ],
            ),
            (
                "Tokyo-1980",
                ["", "", "", "7", "", "456", "03", "L", "2", "18", "", ""],
                [
                    (18723, 2185),
                    (18759, 2204),
                    (18723, 2233),
                    (18723, 2523),
                    (18705, 2179),
                    (18740, 2190),
                    (18704, 2178),
                    (18740, 2190),
                    (18651, 2173),
                    (18784, 2186),
                ],
            ),
        ];
        for (label, house_list, expected) in &samples {
            let house_list = strings(house_list);
            for (branch, &(bav_ck, sav_ck)) in branches.iter().zip(expected.iter()) {
                let r = get_ashtaka_varga_with_options(&house_list, &branch_options(branch));
                assert_eq!(bav_checksum(&r.bav), bav_ck, "{label}/{branch} BAV");
                assert_eq!(sav_checksum(&r.sav), sav_ck, "{label}/{branch} SAV");
            }
        }
    }

    #[test]
    fn house_list_from_positions_skips_ids_above_9() {
        // Ids > 9 are invalid (only 0..=6, 7, 8, 9 valid) and must not
        // leak two-character tokens ("10", "42") into the house list.
        let with_invalid =
            house_list_from_positions(&[(10, 0), (0, 0), (42, 1), (9, 1), (8, 2), (7, 3)]);
        assert_eq!(with_invalid[0], "0");
        assert_eq!(with_invalid[1], "L");
        assert_eq!(with_invalid[2], "8");
        assert_eq!(with_invalid[3], "7");
        // Valid tokens are unchanged by the presence of invalid ids.
        let valid_only = house_list_from_positions(&[(0, 0), (9, 1), (8, 2), (7, 3)]);
        assert_eq!(with_invalid, valid_only);
    }

    #[test]
    fn slash_separated_and_concatenated_tokens_parse_identically() {
        // PVR book style ("6/1/7") vs service style ("167"):
        // occupancy strings differ, but planet placement is the same.
        let slashed = strings(&["6/1/7", "", "", "", "", "", "8/4", "L", "3/2", "0", "5", ""]);
        let joined = strings(&["167", "", "", "", "", "", "48", "L", "23", "0", "5", ""]);
        assert_eq!(get_ashtaka_varga(&slashed), get_ashtaka_varga(&joined));
    }
}
