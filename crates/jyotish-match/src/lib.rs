// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ashtakoota (North) and porutham (South) marriage compatibility.
//!
//! Parity port of `jhora/horoscope/match/compatibility.py` (class
//! `Ashtakoota`) as shaped by `app/service.py::compatibility` (the hosted
//! API contract): inputs are 1-based nakshatra indexes (`1..=27`) and
//! padas (`1..=4`) per partner; North returns the eight koota scores with
//! their maxima, a total out of 36, and the mahendra/vedha/rajju/
//! sthree_dheerga flags; South returns eight boolean poruthams, the same
//! four flags (South variants), and a matched count.
//!
//! Deliberate bug-for-bug parity (verified against the Python oracle):
//! - South `varna` and `nadi` matched are *always* `true`. The service
//!   constructs `Ashtakoota(..., method="South")` (a `str`) and then calls
//!   `varna_porutham()` / `naadi_porutham()`, whose South branch only
//!   triggers when `method` equals a `CHART_STYLE` IntEnum (1 or 6), which
//!   a string never does. They therefore return a 2-tuple
//!   `(score, max)`, and the service's `bool(fn())` on a non-empty tuple is
//!   always `True` (service.py lines 1086-1100; compatibility.py lines
//!   207-209 and 437-439). Replicated exactly in all service-parity
//!   paths. The intended (enum-method) branch would instead test the
//!   tuple's first element (`VarnaArray[girl][boy] == 1`,
//!   `NadiArray[boy][girl] == 8`); [`try_compatibility_south_classical`]
//!   exposes that intended semantics as a NON-service-parity opt-in for
//!   classical consumers. Service/API paths must keep using
//!   [`try_compatibility_south`] / [`compatibility`].
//! - South rajju uses `neck_aaroga_rajju = [413, 22]` literally
//!   (compatibility.py line 105), so nakshatras 4 and 13 never count as
//!   neck-aaroga. Replicated exactly.
//! - The unaffected-by-service tables that the Python module defines but
//!   the service paths never use (`NakshathraConst`, the AstroYogi vasiya
//!   table, `_vasiya_porutham_new`, CSV `Match` database) are not ported.
//!
//! Validation is stricter than the Python service (which does not check:
//! `0` wraps via Python negative indexing and `28` raises `IndexError`).
//! [`compatibility`], [`try_compatibility_north`],
//! [`try_compatibility_south`] and [`try_compatibility_south_classical`]
//! return `Err(String)` unless every nakshatra
//! is in `1..=27` and every pada in `1..=4`. The plain
//! [`compatibility_north`] / [`compatibility_south`] functions (the
//! signatures specified for this crate) are the deprecated LEGACY PANIC
//! SURFACE: they panic on invalid input instead. Prefer the `try_*`
//! functions or the [`compatibility`] dispatcher as the primary API.

/// One North koota score with its maximum, e.g. `{"score": 1.0, "max": 1.0}`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KutaScore {
    pub score: f64,
    pub max: f64,
}

/// The four porutham flags present in both North and South service output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoruthamFlags {
    pub mahendra: bool,
    pub vedha: bool,
    pub rajju: bool,
    pub sthree_dheerga: bool,
}

/// North (Ashtakoota) report, mirroring `service.compatibility` North
/// output: `{"method": "North", "kootas": {...}, "total_score": ...,
/// "max_score": 36.0, "flags": {...}}`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NorthReport {
    pub varna: KutaScore,
    pub vashya: KutaScore,
    pub gana: KutaScore,
    pub tara: KutaScore,
    pub yoni: KutaScore,
    pub graha_maitri: KutaScore,
    pub bhakoot: KutaScore,
    pub nadi: KutaScore,
    pub total_score: f64,
    pub max_score: f64,
    pub flags: PoruthamFlags,
}

impl NorthReport {
    /// The service method name for this report.
    pub fn method(&self) -> &'static str {
        "North"
    }

    /// The eight kootas in service order (service.py line 1102:
    /// varna, vashya, gana, tara, yoni, graha_maitri, bhakoot, nadi).
    pub fn kootas(&self) -> [(&'static str, KutaScore); 8] {
        [
            ("varna", self.varna),
            ("vashya", self.vashya),
            ("gana", self.gana),
            ("tara", self.tara),
            ("yoni", self.yoni),
            ("graha_maitri", self.graha_maitri),
            ("bhakoot", self.bhakoot),
            ("nadi", self.nadi),
        ]
    }
}

/// One South porutham result: the service value `{"matched": bool}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchedPorutham {
    pub matched: bool,
}

/// South (porutham) report, mirroring `service.compatibility` South
/// output: `{"method": "South", "poruthams": {...}, "flags": {...},
/// "matched_count": N}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SouthReport {
    pub varna: MatchedPorutham,
    pub vashya: MatchedPorutham,
    pub gana: MatchedPorutham,
    pub tara: MatchedPorutham,
    pub yoni: MatchedPorutham,
    pub graha_maitri: MatchedPorutham,
    pub bhakoot: MatchedPorutham,
    pub nadi: MatchedPorutham,
    pub flags: PoruthamFlags,
    /// Count of the eight poruthams with `matched == true` (service.py
    /// line 1100). This is not the engine's internal South
    /// `compatibility_score` (a 0..=10 sum over a different set).
    pub matched_count: u32,
}

impl SouthReport {
    /// The service method name for this report.
    pub fn method(&self) -> &'static str {
        "South"
    }

    /// The eight poruthams in service order (service.py lines 1087-1089:
    /// varna, vashya, gana, tara, yoni, graha_maitri, bhakoot, nadi).
    pub fn poruthams(&self) -> [(&'static str, MatchedPorutham); 8] {
        [
            ("varna", self.varna),
            ("vashya", self.vashya),
            ("gana", self.gana),
            ("tara", self.tara),
            ("yoni", self.yoni),
            ("graha_maitri", self.graha_maitri),
            ("bhakoot", self.bhakoot),
            ("nadi", self.nadi),
        ]
    }
}

/// Return type of the [`compatibility`] dispatcher.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CompatibilityReport {
    North(NorthReport),
    South(SouthReport),
}

impl CompatibilityReport {
    /// `"North"` or `"South"`, as in the service output.
    pub fn method(&self) -> &'static str {
        match self {
            CompatibilityReport::North(_) => "North",
            CompatibilityReport::South(_) => "South",
        }
    }
}

// ---------------------------------------------------------------------------
// Tables ported from jhora/horoscope/match/compatibility.py (line refs to
// that file) and jhora/const.py thresholds.
// ---------------------------------------------------------------------------

/// `vasiya_raasi_list` (line 72): varna index per raasi (1-based raasi).
const VASIYA_RAASI_LIST: [usize; 12] = [1, 3, 2, 0, 1, 3, 2, 0, 1, 3, 2, 0];

/// `VarnaArray` (line 115), indexed `[girl_varna][boy_varna]`.
const VARNA_ARRAY: [[i32; 4]; 4] = [[1, 0, 0, 0], [1, 1, 0, 0], [1, 1, 1, 0], [1, 1, 1, 1]];

/// `VasiyaArray` (lines 119-124), indexed `[girl_class][boy_class]`.
const VASIYA_ARRAY: [[f64; 5]; 5] = [
    [2.0, 0.5, 1.0, 0.0, 2.0],
    [0.5, 2.0, 0.0, 0.0, 0.0],
    [1.0, 0.0, 2.0, 2.0, 2.0],
    [0.0, 0.0, 2.0, 2.0, 0.0],
    [1.0, 0.0, 1.0, 0.0, 2.0],
];

/// `VasiyaArray_AstroYogi` (compatibility.py lines 125-135): optional
/// North vashya table selected by `use_astroyogi_method=True`.
const VASIYA_ARRAY_ASTROYOGI: [[f64; 5]; 5] = [
    [2.0, 1.0, 1.0, 1.5, 1.0],
    [1.0, 2.0, 1.5, 0.0, 1.0],
    [1.0, 1.5, 2.0, 1.0, 1.0],
    [0.0, 0.0, 0.0, 2.0, 0.0],
    [1.0, 1.0, 1.0, 0.0, 2.0],
];

/// `gana_array` (line 133), indexed `[girl_gana][boy_gana]`.
const GANA_ARRAY: [[i32; 3]; 3] = [[6, 6, 0], [5, 6, 0], [1, 0, 6]];

/// `yoni_mappings` (line 73), indexed by 1-based nakshatra - 1.
const YONI_MAPPINGS: [usize; 27] = [
    0, 1, 2, 3, 3, 4, 5, 2, 5, 6, 6, 7, 8, 9, 8, 9, 10, 10, 4, 11, 12, 11, 13, 0, 13, 7, 1,
];

/// `YoniArray` (lines 77-92), indexed `[girl_yoni][boy_yoni]`.
const YONI_ARRAY: [[i32; 14]; 14] = [
    [4, 2, 2, 3, 2, 2, 2, 1, 0, 1, 1, 3, 2, 1],
    [2, 4, 3, 3, 2, 2, 2, 2, 3, 1, 2, 3, 2, 0],
    [2, 3, 4, 2, 1, 2, 1, 3, 3, 1, 2, 0, 3, 1],
    [3, 3, 2, 4, 2, 1, 1, 1, 1, 2, 2, 2, 0, 2],
    [2, 2, 1, 2, 4, 2, 1, 2, 2, 1, 0, 2, 1, 1],
    [2, 2, 2, 1, 2, 4, 0, 2, 2, 1, 3, 3, 2, 1],
    [2, 2, 1, 1, 1, 0, 4, 2, 2, 2, 2, 2, 1, 2],
    [1, 2, 3, 1, 2, 2, 2, 4, 3, 0, 3, 2, 2, 1],
    [0, 3, 3, 1, 2, 2, 2, 3, 4, 1, 2, 2, 2, 1],
    [1, 1, 1, 2, 1, 1, 2, 0, 1, 4, 1, 1, 2, 1],
    [1, 2, 2, 2, 0, 3, 2, 3, 2, 1, 4, 2, 2, 1],
    [3, 3, 0, 2, 2, 3, 2, 2, 2, 1, 2, 4, 3, 2],
    [2, 2, 3, 0, 1, 2, 1, 2, 2, 2, 2, 3, 4, 2],
    [1, 0, 1, 2, 1, 1, 2, 1, 1, 1, 1, 2, 2, 4],
];

/// `yoni_enemies_south` (line 76): `(girl_yoni, boy_yoni)` enemy pairs.
const YONI_ENEMIES_SOUTH: [(usize, usize); 16] = [
    (0, 8),
    (1, 13),
    (2, 11),
    (3, 12),
    (3, 6),
    (4, 10),
    (5, 6),
    (6, 3),
    (6, 5),
    (7, 9),
    (8, 0),
    (9, 7),
    (10, 4),
    (11, 2),
    (12, 3),
    (13, 1),
];

/// `raasi_adhipathi_mappings` (line 139): lord index per raasi (1-based).
const RAASI_ADHIPATHI_MAPPINGS: [usize; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// `raasi_adhipathi_array` (lines 140-147, North graha-maitri), indexed
/// `[girl_lord][boy_lord]`.
const RAASI_ADHIPATHI_ARRAY: [[f64; 7]; 7] = [
    [5.0, 5.0, 5.0, 4.0, 5.0, 0.0, 0.0],
    [5.0, 5.0, 4.0, 1.0, 4.0, 0.5, 0.5],
    [5.0, 4.0, 5.0, 0.5, 5.0, 3.0, 0.5],
    [4.0, 1.0, 0.5, 5.0, 0.5, 5.0, 4.0],
    [5.0, 4.0, 5.0, 0.5, 5.0, 0.5, 3.0],
    [0.0, 0.5, 3.0, 5.0, 0.5, 5.0, 5.0],
    [0.0, 0.5, 0.5, 4.0, 3.0, 5.0, 5.0],
];

/// `raasi_adhipathi_array_south` (lines 148-155), indexed
/// `[girl_lord][boy_lord]`; a `1` is a match.
const RAASI_ADHIPATHI_ARRAY_SOUTH: [[i32; 7]; 7] = [
    [0, 0, 0, 0, 1, 0, 0],
    [0, 0, 0, 1, 1, 0, 0],
    [0, 0, 0, 1, 0, 1, 0],
    [0, 1, 1, 0, 1, 1, 1],
    [1, 1, 0, 1, 0, 1, 1],
    [0, 0, 1, 1, 1, 0, 1],
    [0, 0, 0, 1, 1, 1, 0],
];

/// `raasi_array` (lines 158-171, North bhakoot), indexed
/// `[girl_raasi - 1][boy_raasi - 1]`.
const RAASI_ARRAY: [[i32; 12]; 12] = [
    [7, 0, 7, 7, 0, 0, 7, 0, 0, 7, 7, 0],
    [0, 7, 0, 7, 7, 0, 0, 7, 0, 0, 7, 7],
    [7, 0, 7, 0, 7, 7, 0, 0, 7, 0, 0, 7],
    [7, 7, 0, 7, 0, 7, 7, 0, 0, 7, 0, 0],
    [0, 7, 7, 0, 7, 0, 7, 7, 0, 0, 7, 0],
    [0, 0, 7, 7, 0, 7, 0, 7, 7, 0, 0, 7],
    [7, 0, 0, 7, 7, 0, 7, 0, 7, 7, 0, 0],
    [0, 7, 0, 0, 7, 7, 0, 7, 0, 7, 7, 0],
    [0, 0, 7, 0, 0, 7, 7, 0, 7, 0, 7, 7],
    [7, 0, 0, 7, 0, 0, 7, 7, 0, 7, 0, 7],
    [7, 7, 0, 7, 7, 0, 0, 7, 7, 0, 7, 0],
    [0, 7, 7, 0, 0, 7, 0, 0, 7, 7, 0, 7],
];

/// `NadiArray` (line 174), indexed `[boy_nadi][girl_nadi]` (line 439).
const NADI_ARRAY: [[i32; 3]; 3] = [[0, 8, 8], [8, 0, 8], [8, 8, 0]];

/// Nadi index per 1-based nakshatra (line 435).
const NADI_INDICES: [usize; 27] = [
    0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2, 2, 1, 0, 0, 1, 2,
];

/// `mahendra_porutham_array` (line 95).
const MAHENDRA_PORUTHAM_ARRAY: [i32; 8] = [4, 7, 10, 13, 16, 19, 22, 25];

/// `vedha_pair_sum` (line 97).
const VEDHA_PAIR_SUM: [u32; 3] = [19, 28, 37];

/// Rajju body-part groups (lines 98-102): head, neck, stomach, waist, foot.
const RAJJU_GROUPS: [&[u32]; 5] = [
    &[5, 14, 23],
    &[4, 6, 13, 15, 22, 24],
    &[3, 7, 12, 16, 21, 25],
    &[2, 8, 11, 17, 20, 26],
    &[1, 9, 10, 18, 19, 27],
];

/// South rajju aaroga union (lines 105-108): neck `[413, 22]` (sic, see
/// crate docs) + foot `[1, 10, 19]` + waist `[2, 11, 20]` + stomach
/// `[3, 12, 21]`, concatenated in that source order.
const RAJJU_AAROGA_SOUTH: [u32; 11] = [413, 22, 1, 10, 19, 2, 11, 20, 3, 12, 21];

/// `gana_south_deva` (line 136).
const GANA_SOUTH_DEVA: [u32; 9] = [1, 5, 7, 8, 13, 15, 17, 22, 27];

/// `gana_south_manushya` (line 137). Note nakshatra 8 also appears in the
/// deva list above; both lists are ported exactly as written.
const GANA_SOUTH_MANUSHYA: [u32; 10] = [2, 4, 6, 8, 11, 12, 20, 21, 25, 26];

/// `gana_south_rakshasa` (line 138).
const GANA_SOUTH_RAKSHASA: [u32; 9] = [3, 9, 10, 14, 16, 18, 19, 23, 24];

/// `vasiya_list` in `vasiya_porutham_south` (line 248), indexed by
/// `girl_raasi - 1`; matched when `boy_raasi - 1` is in the list.
const VASIYA_LIST_SOUTH: [&[u32]; 12] = [
    &[4, 7],
    &[3, 6],
    &[5],
    &[7, 8],
    &[6],
    &[2, 11],
    &[5, 9],
    &[3],
    &[11],
    &[0, 10],
    &[0],
    &[9],
];

/// `const.sthree_dheerga_threshold` (const.py line 716), North.
const STHREE_DHEERGA_THRESHOLD_NORTH: i32 = 13;
/// `const.sthree_dheerga_threshold_south` (const.py line 717).
const STHREE_DHEERGA_THRESHOLD_SOUTH: i32 = 7;
/// `const.raasi_threshold_south` (const.py line 718).
const RAASI_THRESHOLD_SOUTH: i32 = 6;
/// `const.gana_threshold_south` (const.py line 719).
const GANA_THRESHOLD_SOUTH: u32 = 14;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// `utils.count_stars` (utils.py line 905):
/// `((27 + (to - from)) % 27) + 1`, with Python-style positive modulo.
fn count_stars(from_star: i32, to_star: i32) -> i32 {
    (27 + (to_star - from_star)).rem_euclid(27) + 1
}

/// `utils.count_rasis` (utils.py line 906).
fn count_rasis(from_rasi: i32, to_rasi: i32) -> i32 {
    (12 + (to_rasi - from_rasi)).rem_euclid(12) + 1
}

/// `_raasi_from_nakshatra_pada` (compatibility.py lines 580-590): the raasi
/// (1..=12) containing the midpoint of the given nakshatra pada, computed
/// with the same floating-point formula as the source.
fn raasi_from_nakshatra_pada(nakshatra_number: u32, paadha_number: u32) -> u32 {
    let nakshatra_duration = 360.0 / 27.0;
    let raasi_duration = 360.0 / 12.0;
    let paadha_duration = nakshatra_duration / 4.0;
    let total_duration = ((nakshatra_number - 1) as f64) * nakshatra_duration
        + ((paadha_number - 1) as f64) * paadha_duration
        + 0.5 * paadha_duration;
    (total_duration / raasi_duration) as i64 as u32 + 1
}

/// `_find_gana` (lines 380-388): 0 = deva, 1 = manushya, 2 = rakshasa,
/// keyed by 0-based nakshatra index.
fn find_gana(nak_zero_based: u32) -> usize {
    match nak_zero_based {
        0 | 4 | 6 | 7 | 12 | 14 | 16 | 21 | 26 => 0,
        1 | 3 | 5 | 10 | 11 | 19 | 20 | 24 | 25 => 1,
        _ => 2, // ...and [2, 8, 9, 13, 15, 17, 18, 22, 23]; the three lists partition 0..=26
    }
}

/// Vashya class (lines 266-270, reused at 272-291): 0 = chatushpada,
/// 1 = manava, 2 = jalachara, 3 = vanachara, 4 = keeta (else branch).
fn vashya_class(rasi: u32, pada: u32) -> usize {
    let chatushpada = rasi == 1
        || rasi == 2
        || (rasi == 9 && (pada == 3 || pada == 4))
        || (rasi == 10 && (pada == 1 || pada == 2));
    let manava = matches!(rasi, 3 | 6 | 7 | 11) || (rasi == 9 && (pada == 1 || pada == 2));
    let jalachara = rasi == 4 || rasi == 12 || (rasi == 10 && (pada == 3 || pada == 4));
    if chatushpada {
        0
    } else if manava {
        1
    } else if jalachara {
        2
    } else if rasi == 5 {
        3
    } else {
        4
    }
}

/// True when both nakshatras fall in the same rajju body-part group
/// (lines 475-479, also reused by the South variant at lines 487-491).
fn same_rajju_group(boy_nak: u32, girl_nak: u32) -> bool {
    RAJJU_GROUPS
        .iter()
        .any(|group| group.contains(&boy_nak) && group.contains(&girl_nak))
}

/// Mahendra porutham (lines 442-450): boy's star counted from the girl's
/// star is in `MAHENDRA_PORUTHAM_ARRAY`. Same for North and South.
fn mahendra(count_from_girl: i32) -> bool {
    MAHENDRA_PORUTHAM_ARRAY.contains(&count_from_girl)
}

/// Vedha porutham (lines 453-461): good when boy+girl nakshatra sum is not
/// in `VEDHA_PAIR_SUM`. Same for North and South.
fn vedha(boy_nak: u32, girl_nak: u32) -> bool {
    !VEDHA_PAIR_SUM.contains(&(boy_nak + girl_nak))
}

/// Shared, precomputed inputs for one boy/girl pair (valid ranges assumed;
/// see the validating entry points).
struct Ctx {
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
    boy_raasi: u32,
    girl_raasi: u32,
    count_from_girl: i32,
    count_from_boy: i32,
}

impl Ctx {
    fn new(boy_nak: u32, boy_pada: u32, girl_nak: u32, girl_pada: u32) -> Ctx {
        Ctx {
            boy_nak,
            boy_pada,
            girl_nak,
            girl_pada,
            boy_raasi: raasi_from_nakshatra_pada(boy_nak, boy_pada),
            girl_raasi: raasi_from_nakshatra_pada(girl_nak, girl_pada),
            // lines 194-195
            count_from_girl: count_stars(girl_nak as i32, boy_nak as i32),
            count_from_boy: count_stars(boy_nak as i32, girl_nak as i32),
        }
    }
}

fn validate(boy_nak: u32, boy_pada: u32, girl_nak: u32, girl_pada: u32) -> Result<(), String> {
    if !(1..=27).contains(&boy_nak) {
        return Err(format!("boy_nak must be in 1..=27, got {boy_nak}"));
    }
    if !(1..=4).contains(&boy_pada) {
        return Err(format!("boy_pada must be in 1..=4, got {boy_pada}"));
    }
    if !(1..=27).contains(&girl_nak) {
        return Err(format!("girl_nak must be in 1..=27, got {girl_nak}"));
    }
    if !(1..=4).contains(&girl_pada) {
        return Err(format!("girl_pada must be in 1..=4, got {girl_pada}"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// North
// ---------------------------------------------------------------------------

fn north_with_options(ctx: &Ctx, use_astroyogi_method: bool) -> NorthReport {
    // varna_porutham (lines 198-209): VarnaArray[girl_varna][boy_varna].
    let boy_varna = VASIYA_RAASI_LIST[(ctx.boy_raasi - 1) as usize];
    let girl_varna = VASIYA_RAASI_LIST[(ctx.girl_raasi - 1) as usize];
    let varna = KutaScore {
        score: VARNA_ARRAY[girl_varna][boy_varna] as f64,
        max: 1.0,
    };

    // vasiya_porutham (lines 251-295, Saravali table; optional
    // AstroYogi table selected by use_astroyogi_method=True).
    let vashya_table = if use_astroyogi_method {
        &VASIYA_ARRAY_ASTROYOGI
    } else {
        &VASIYA_ARRAY
    };
    let vashya = KutaScore {
        score: vashya_table[vashya_class(ctx.girl_raasi, ctx.girl_pada)]
            [vashya_class(ctx.boy_raasi, ctx.boy_pada)],
        max: 2.0,
    };

    // gana_porutham (lines 368-379).
    let gana = KutaScore {
        score: GANA_ARRAY[find_gana(ctx.girl_nak - 1)][find_gana(ctx.boy_nak - 1)] as f64,
        max: 6.0,
    };

    // nakshathra_porutham / tara (lines 334-359): 1.5 per direction whose
    // count mod 9 is in [3, 5, 7].
    let mut tara_score = 0.0;
    for count in [ctx.count_from_girl, ctx.count_from_boy] {
        let mut count = count;
        if count <= 0 {
            count += 27;
        }
        if matches!(count % 9, 3 | 5 | 7) {
            tara_score += 1.5;
        }
    }
    let tara = KutaScore {
        score: tara_score,
        max: 3.0,
    };

    // yoni_porutham (lines 392-399).
    let yoni = KutaScore {
        score: YONI_ARRAY[YONI_MAPPINGS[(ctx.girl_nak - 1) as usize]]
            [YONI_MAPPINGS[(ctx.boy_nak - 1) as usize]] as f64,
        max: 4.0,
    };

    // raasi_adhipathi_porutham / graha_maitri (lines 409-416).
    let graha_maitri = KutaScore {
        score: RAASI_ADHIPATHI_ARRAY[RAASI_ADHIPATHI_MAPPINGS[(ctx.girl_raasi - 1) as usize]]
            [RAASI_ADHIPATHI_MAPPINGS[(ctx.boy_raasi - 1) as usize]],
        max: 5.0,
    };

    // raasi_porutham / bhakoot (lines 422-429).
    let bhakoot = KutaScore {
        score: RAASI_ARRAY[(ctx.girl_raasi - 1) as usize][(ctx.boy_raasi - 1) as usize] as f64,
        max: 7.0,
    };

    // naadi_porutham (lines 430-439): NadiArray[boy_nadi][girl_nadi].
    let nadi = KutaScore {
        score: NADI_ARRAY[NADI_INDICES[(ctx.boy_nak - 1) as usize]]
            [NADI_INDICES[(ctx.girl_nak - 1) as usize]] as f64,
        max: 8.0,
    };

    // compatibility_score North sum (line 576).
    let total_score = varna.score
        + vashya.score
        + gana.score
        + tara.score
        + yoni.score
        + graha_maitri.score
        + bhakoot.score
        + nadi.score;

    NorthReport {
        varna,
        vashya,
        gana,
        tara,
        yoni,
        graha_maitri,
        bhakoot,
        nadi,
        total_score,
        max_score: 36.0,
        flags: PoruthamFlags {
            mahendra: mahendra(ctx.count_from_girl),
            vedha: vedha(ctx.boy_nak, ctx.girl_nak),
            // rajju_porutham (lines 462-480).
            rajju: !same_rajju_group(ctx.boy_nak, ctx.girl_nak),
            // sthree_dheerga_porutham (lines 501-510): count_from_girl > 13.
            sthree_dheerga: ctx.count_from_girl > STHREE_DHEERGA_THRESHOLD_NORTH,
        },
    }
}

// ---------------------------------------------------------------------------
// South
// ---------------------------------------------------------------------------

fn south(ctx: &Ctx) -> SouthReport {
    let matched = |b: bool| MatchedPorutham { matched: b };

    // varna: service calls varna_porutham() with method="South" (str), which
    // returns the North 2-tuple; bool(tuple) == true. Always true (see crate
    // docs). The intended South test (VarnaArray[girl][boy] == 1, line 208)
    // is unreachable through the service.
    let varna = matched(true);

    // vasiya_porutham_south (lines 247-250).
    let vashya =
        matched(VASIYA_LIST_SOUTH[(ctx.girl_raasi - 1) as usize].contains(&(ctx.boy_raasi - 1)));

    // gana_porutham_south (lines 360-367).
    let gana = matched(
        (GANA_SOUTH_DEVA.contains(&ctx.boy_nak) && GANA_SOUTH_DEVA.contains(&ctx.girl_nak))
            || (GANA_SOUTH_MANUSHYA.contains(&ctx.boy_nak)
                && GANA_SOUTH_MANUSHYA.contains(&ctx.girl_nak))
            || (GANA_SOUTH_DEVA.contains(&ctx.boy_nak)
                && GANA_SOUTH_MANUSHYA.contains(&ctx.girl_nak))
            || (GANA_SOUTH_MANUSHYA.contains(&ctx.boy_nak)
                && GANA_SOUTH_DEVA.contains(&ctx.girl_nak))
            || (GANA_SOUTH_RAKSHASA.contains(&ctx.boy_nak)
                && GANA_SOUTH_RAKSHASA.contains(&ctx.girl_nak)
                && ctx.girl_nak > GANA_THRESHOLD_SOUTH),
    );

    // dina_porutham_south (lines 302-333), exposed as `tara` by the service.
    let tara = matched(dina_porutham_south(ctx));

    // yoni_porutham_south (lines 389-391): (girl_yoni, boy_yoni) enemy check.
    let girl_yoni = YONI_MAPPINGS[(ctx.girl_nak - 1) as usize];
    let boy_yoni = YONI_MAPPINGS[(ctx.boy_nak - 1) as usize];
    let yoni = matched(!YONI_ENEMIES_SOUTH.contains(&(girl_yoni, boy_yoni)));

    // raasi_adhipathi_porutham_south (lines 403-408).
    let graha_maitri = matched(
        RAASI_ADHIPATHI_ARRAY_SOUTH[RAASI_ADHIPATHI_MAPPINGS[(ctx.girl_raasi - 1) as usize]]
            [RAASI_ADHIPATHI_MAPPINGS[(ctx.boy_raasi - 1) as usize]]
            == 1,
    );

    // raasi_porutham_south (lines 420-421): count_rasis(girl, boy) > 6.
    let bhakoot =
        matched(count_rasis(ctx.girl_raasi as i32, ctx.boy_raasi as i32) > RAASI_THRESHOLD_SOUTH);

    // nadi: same service tuple-truthiness quirk as varna. Always true.
    let nadi = matched(true);

    let flags = PoruthamFlags {
        // mahendra_porutham_south -> mahendra_porutham (lines 440-450).
        mahendra: mahendra(ctx.count_from_girl),
        // vedha_porutham_south -> vedha_porutham (lines 451-461).
        vedha: vedha(ctx.boy_nak, ctx.girl_nak),
        // rajju_porutham_south (lines 481-492).
        rajju: rajju_south(ctx),
        // sthree_dheerga_porutham_south (lines 493-500): count_from_girl > 7.
        sthree_dheerga: ctx.count_from_girl > STHREE_DHEERGA_THRESHOLD_SOUTH,
    };

    let report = SouthReport {
        varna,
        vashya,
        gana,
        tara,
        yoni,
        graha_maitri,
        bhakoot,
        nadi,
        flags,
        matched_count: 0,
    };
    let matched_count = report.poruthams().iter().filter(|(_, p)| p.matched).count() as u32;
    SouthReport {
        matched_count,
        ..report
    }
}

/// Classical (NON-service-parity) South report: identical to [`south`]
/// except `varna`/`nadi` (and hence `matched_count`) use the intended
/// semantics the Python South branches would return for an enum
/// `method` (see crate docs). The service-parity [`south`] is left
/// untouched, so parity paths cannot drift from this opt-in.
fn south_classical(ctx: &Ctx) -> SouthReport {
    // Intended varna (compatibility.py:205-208; `VarnaArray` line 115,
    // `vasiya_raasi_list` line 72): VarnaArray[girl_varna][boy_varna] == 1
    // — the first element of the tuple the str-method service path gets.
    let boy_varna = VASIYA_RAASI_LIST[(ctx.boy_raasi - 1) as usize];
    let girl_varna = VASIYA_RAASI_LIST[(ctx.girl_raasi - 1) as usize];
    let varna = MatchedPorutham {
        matched: VARNA_ARRAY[girl_varna][boy_varna] == 1,
    };
    // Intended nadi (compatibility.py:435-438; `NadiArray` line 174,
    // index list line 435): NadiArray[boy_nadi][girl_nadi] == 8.
    let nadi = MatchedPorutham {
        matched: NADI_ARRAY[NADI_INDICES[(ctx.boy_nak - 1) as usize]]
            [NADI_INDICES[(ctx.girl_nak - 1) as usize]]
            == 8,
    };
    let mut report = south(ctx);
    report.varna = varna;
    report.nadi = nadi;
    report.matched_count = report.poruthams().iter().filter(|(_, p)| p.matched).count() as u32;
    report
}

/// `dina_porutham_south` (lines 302-333): `count` is counted from the boy
/// (`count_from_boy`, line 319; the comment notes ProKerala counts from the
/// girl, Tamil Panchangam from the boy).
// Parity: the Python source has separate branches both returning true;
// kept separate (no restructure) to mirror it exactly.
#[allow(clippy::if_same_then_else)]
fn dina_porutham_south(ctx: &Ctx) -> bool {
    if matches!(
        ctx.count_from_boy,
        2 | 4 | 6 | 8 | 9 | 11 | 13 | 15 | 17 | 18 | 20 | 21 | 24 | 25 | 26
    ) {
        return true;
    }
    // exception_dict (lines 321-323): girl nakshatra -> accepted girl padas.
    let exception = match ctx.girl_nak {
        12 => matches!(ctx.girl_pada, 2..=4),
        14 => matches!(ctx.girl_pada, 1..=3),
        16 => matches!(ctx.girl_pada, 1 | 2 | 4),
        _ => false,
    };
    if exception {
        return true;
    }
    if ctx.girl_nak == ctx.boy_nak {
        if matches!(ctx.girl_nak, 1 | 3 | 5 | 10 | 13 | 15 | 20 | 23)
            && (ctx.girl_raasi < ctx.boy_raasi || ctx.girl_pada < ctx.boy_pada)
        {
            return true;
        } else if ctx.girl_raasi != ctx.boy_raasi && ctx.boy_raasi < ctx.girl_raasi {
            return true;
        }
    }
    if ctx.girl_raasi == ctx.boy_raasi && ctx.boy_nak < ctx.girl_nak {
        return true;
    }
    // exception_22_list (lines 331-332): (boy_nak, girl_nak) pairs.
    const EXCEPTION_22: [(u32, u32); 12] = [
        (4, 25),
        (7, 1),
        (8, 2),
        (10, 4),
        (12, 6),
        (13, 7),
        (14, 8),
        (17, 11),
        (21, 15),
        (25, 19),
        (26, 20),
        (27, 21),
    ];
    if EXCEPTION_22.contains(&(ctx.boy_nak, ctx.girl_nak)) {
        return true;
    }
    false
}

/// `rajju_porutham_south` (lines 481-492), including the literal
/// `[413, 22]` neck-aaroga list (line 105).
fn rajju_south(ctx: &Ctx) -> bool {
    let boy_aaroga = RAJJU_AAROGA_SOUTH.contains(&ctx.boy_nak);
    let girl_aaroga = RAJJU_AAROGA_SOUTH.contains(&ctx.girl_nak);
    if (boy_aaroga && !girl_aaroga) || (girl_aaroga && !boy_aaroga) {
        return true;
    }
    !same_rajju_group(ctx.boy_nak, ctx.girl_nak)
}

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

/// North Ashtakoota compatibility.
///
/// LEGACY PANIC SURFACE (deprecated): panics if any nakshatra is outside
/// `1..=27` or any pada outside `1..=4`; use [`try_compatibility_north`]
/// (primary) or the [`compatibility`] dispatcher for the `Result` form.
/// Unlike South, North `varna`/`nadi` are scored kootas, not the
/// always-`matched` South quirk (see crate docs).
#[deprecated(
    since = "0.1.0",
    note = "panics on invalid input; use try_compatibility_* / compatibility dispatcher"
)]
pub fn compatibility_north(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
) -> NorthReport {
    try_compatibility_north(boy_nak, boy_pada, girl_nak, girl_pada)
        .unwrap_or_else(|e| panic!("{e}"))
}

/// South porutham compatibility.
///
/// LEGACY PANIC SURFACE (deprecated): panics if any nakshatra is outside
/// `1..=27` or any pada outside `1..=4`; use [`try_compatibility_south`]
/// (primary) or the [`compatibility`] dispatcher for the `Result` form.
/// South `varna` and `nadi` are always `matched == true` (Python
/// tuple-truthiness quirk; see crate docs).
#[deprecated(
    since = "0.1.0",
    note = "panics on invalid input; use try_compatibility_* / compatibility dispatcher"
)]
pub fn compatibility_south(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
) -> SouthReport {
    try_compatibility_south(boy_nak, boy_pada, girl_nak, girl_pada)
        .unwrap_or_else(|e| panic!("{e}"))
}

/// North Ashtakoota compatibility with validation (primary `Result`
/// form; prefer over deprecated plain [`compatibility_north`]). Unlike
/// South, North `varna`/`nadi` are scored kootas, not the
/// always-`matched` South quirk (see crate docs).
pub fn try_compatibility_north(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
) -> Result<NorthReport, String> {
    try_compatibility_north_with_options(boy_nak, boy_pada, girl_nak, girl_pada, false)
}

/// North Ashtakoota with the optional `use_astroyogi_method` vashya
/// table (`compatibility.py:210-296`). Default `false` is the
/// Saravali table used by the hosted service/parity path.
pub fn try_compatibility_north_with_options(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
    use_astroyogi_method: bool,
) -> Result<NorthReport, String> {
    validate(boy_nak, boy_pada, girl_nak, girl_pada)?;
    Ok(north_with_options(
        &Ctx::new(boy_nak, boy_pada, girl_nak, girl_pada),
        use_astroyogi_method,
    ))
}

/// South porutham compatibility with validation (primary `Result`
/// form; prefer over deprecated plain [`compatibility_south`]). South
/// `varna` and `nadi` are always `matched == true` (Python
/// tuple-truthiness quirk; see crate docs). For the intended
/// classical varna/nadi semantics (NON-service-parity), see
/// [`try_compatibility_south_classical`].
pub fn try_compatibility_south(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
) -> Result<SouthReport, String> {
    validate(boy_nak, boy_pada, girl_nak, girl_pada)?;
    Ok(south(&Ctx::new(boy_nak, boy_pada, girl_nak, girl_pada)))
}

/// South porutham compatibility with validation, CLASSICAL semantics
/// (NON-service-parity opt-in).
///
/// Identical to [`try_compatibility_south`] — same validation, same
/// other six poruthams and flags — except `varna`, `nadi` (and hence
/// `matched_count`) use the intended logic of the Python South
/// branches, i.e. the first element of the tuple returned on the
/// service's str-method path:
///
/// - varna: `VarnaArray[girl_varna][boy_varna] == 1`
///   (`compatibility.py:207-208`; varna indices via
///   `vasiya_raasi_list`, `compatibility.py:72` and `:205-206`;
///   `VarnaArray`, `compatibility.py:115`).
/// - nadi: `NadiArray[boy_nadi][girl_nadi] == 8`
///   (`compatibility.py:437-438`; nadi indices from the inline list at
///   `compatibility.py:435`; `NadiArray`, `compatibility.py:174`).
///
/// This is deliberately NOT the service/API contract: service paths
/// must use [`try_compatibility_south`] / [`compatibility`] (always-
/// `true` varna/nadi quirk). This function exists only for classical
/// consumers who expect the intended varna/nadi semantics.
pub fn try_compatibility_south_classical(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
) -> Result<SouthReport, String> {
    validate(boy_nak, boy_pada, girl_nak, girl_pada)?;
    Ok(south_classical(&Ctx::new(
        boy_nak, boy_pada, girl_nak, girl_pada,
    )))
}

/// Dispatch on `method` exactly as the service does (service.py line 1086):
/// a South report when `method.to_lowercase()` starts with `"south"`
/// (case-insensitive, no trimming), otherwise a North report. Returns
/// `Err(String)` for out-of-range nakshatra/pada inputs. South `varna`
/// and `nadi` are always `matched == true` (see crate docs).
pub fn compatibility(
    boy_nak: u32,
    boy_pada: u32,
    girl_nak: u32,
    girl_pada: u32,
    method: &str,
) -> Result<CompatibilityReport, String> {
    validate(boy_nak, boy_pada, girl_nak, girl_pada)?;
    let is_south: String = method.chars().take(5).collect::<String>().to_lowercase();
    if is_south == "south" {
        Ok(CompatibilityReport::South(south(&Ctx::new(
            boy_nak, boy_pada, girl_nak, girl_pada,
        ))))
    } else {
        Ok(CompatibilityReport::North(north_with_options(
            &Ctx::new(boy_nak, boy_pada, girl_nak, girl_pada),
            false,
        )))
    }
}

#[cfg(test)]
// Panic behavior of the deprecated plain fns is intentionally pinned by
// tests below (e.g. `plain_north_panics_on_invalid_input`).
#[allow(deprecated)]
mod tests {
    use super::*;

    fn kuta(report: &NorthReport, name: &str) -> KutaScore {
        report
            .kootas()
            .into_iter()
            .find(|(n, _)| *n == name)
            .map(|(_, s)| s)
            .unwrap()
    }

    fn assert_north(
        report: &NorthReport,
        expected: [(&str, f64, f64); 8],
        total: f64,
        flags: (bool, bool, bool, bool),
    ) {
        for (name, score, max) in expected {
            let got = kuta(report, name);
            assert_eq!(got.score, score, "{name} score");
            assert_eq!(got.max, max, "{name} max");
        }
        assert_eq!(report.total_score, total, "total_score");
        assert_eq!(report.max_score, 36.0);
        assert_eq!(report.method(), "North");
        assert_eq!(
            (
                report.flags.mahendra,
                report.flags.vedha,
                report.flags.rajju,
                report.flags.sthree_dheerga
            ),
            flags,
            "flags"
        );
    }

    fn assert_south(
        report: &SouthReport,
        expected_matched: [bool; 8],
        flags: (bool, bool, bool, bool),
    ) {
        let names = [
            "varna",
            "vashya",
            "gana",
            "tara",
            "yoni",
            "graha_maitri",
            "bhakoot",
            "nadi",
        ];
        for (i, (name, porutham)) in report.poruthams().into_iter().enumerate() {
            assert_eq!(name, names[i]);
            assert_eq!(porutham.matched, expected_matched[i], "{name} matched");
        }
        assert_eq!(
            (
                report.flags.mahendra,
                report.flags.vedha,
                report.flags.rajju,
                report.flags.sthree_dheerga
            ),
            flags,
            "flags"
        );
        assert_eq!(
            report.matched_count,
            expected_matched.iter().filter(|b| **b).count() as u32
        );
        assert_eq!(report.method(), "South");
    }

    // Oracle values below were recorded read-only from the Python service:
    //   sys.path = D:\Astrology\PyJHora-HF-Space
    //   app.service.compatibility(boy_nak, boy_pada, girl_nak, girl_pada, "North"/"South")

    #[test]
    fn ashwini1_rohini2_oracle() {
        // boy Ashwini pada 1 (nak 1), girl Rohini pada 2 (nak 4).
        // Oracle North: varna 1/1, vashya 2/2, gana 5/6, tara 1.5/3, yoni 3/4,
        // graha_maitri 3/5, bhakoot 0/7, nadi 8/8, total 23.5/36,
        // flags mahendra/vedha/rajju/sthree_dheerga = true/true/true/true.
        let report = compatibility_north(1, 1, 4, 2);
        assert_north(
            &report,
            [
                ("varna", 1.0, 1.0),
                ("vashya", 2.0, 2.0),
                ("gana", 5.0, 6.0),
                ("tara", 1.5, 3.0),
                ("yoni", 3.0, 4.0),
                ("graha_maitri", 3.0, 5.0),
                ("bhakoot", 0.0, 7.0),
                ("nadi", 8.0, 8.0),
            ],
            23.5,
            (true, true, true, true),
        );
        // Oracle South: varna T, vashya F, gana T, tara T, yoni T,
        // graha_maitri T, bhakoot T, nadi T; matched_count 7;
        // flags true/true/true/true.
        let south = compatibility_south(1, 1, 4, 2);
        assert_south(
            &south,
            [true, false, true, true, true, true, true, true],
            (true, true, true, true),
        );
        assert_eq!(south.matched_count, 7);
    }

    #[test]
    fn shatabhisha1_ashwini1_delhi_moon_oracle() {
        // boy Shatabhisha pada 1 (nak 24, the Delhi Moon), girl Ashwini 1.
        // Oracle North: varna 0/1, vashya 0.5/2, gana 0/6, tara 1.5/3,
        // yoni 4/4, graha_maitri 0.5/5, bhakoot 7/7, nadi 0/8, total 13.5/36,
        // flags false/true/true/true.
        let report = compatibility_north(24, 1, 1, 1);
        assert_north(
            &report,
            [
                ("varna", 0.0, 1.0),
                ("vashya", 0.5, 2.0),
                ("gana", 0.0, 6.0),
                ("tara", 1.5, 3.0),
                ("yoni", 4.0, 4.0),
                ("graha_maitri", 0.5, 5.0),
                ("bhakoot", 7.0, 7.0),
                ("nadi", 0.0, 8.0),
            ],
            13.5,
            (false, true, true, true),
        );
        // Oracle South: varna T (always-true quirk, despite North varna 0),
        // vashya F, gana F, tara F, yoni T, graha_maitri F, bhakoot T,
        // nadi T (always-true quirk, despite North nadi 0); matched_count 4;
        // flags false/true/true/true.
        let south = compatibility_south(24, 1, 1, 1);
        assert_south(
            &south,
            [true, false, false, false, true, false, true, true],
            (false, true, true, true),
        );
        assert_eq!(south.matched_count, 4);
    }

    #[test]
    fn mrigashira2_hasta3_oracle() {
        // boy Mrigashira pada 2 (nak 5), girl Hasta pada 3 (nak 13).
        // Oracle North: varna 1/1, vashya 0.5/2, gana 6/6, tara 0/3,
        // yoni 1/4, graha_maitri 5/5, bhakoot 0/7, nadi 8/8, total 21.5/36,
        // flags false/true/true/true.
        let report = compatibility_north(5, 2, 13, 3);
        assert_north(
            &report,
            [
                ("varna", 1.0, 1.0),
                ("vashya", 0.5, 2.0),
                ("gana", 6.0, 6.0),
                ("tara", 0.0, 3.0),
                ("yoni", 1.0, 4.0),
                ("graha_maitri", 5.0, 5.0),
                ("bhakoot", 0.0, 7.0),
                ("nadi", 8.0, 8.0),
            ],
            21.5,
            (false, true, true, true),
        );
        // Oracle South: varna T, vashya F, gana T, tara T, yoni T,
        // graha_maitri T, bhakoot T, nadi T; matched_count 7;
        // flags false/true/true/true.
        let south = compatibility_south(5, 2, 13, 3);
        assert_south(
            &south,
            [true, false, true, true, true, true, true, true],
            (false, true, true, true),
        );
        assert_eq!(south.matched_count, 7);
    }

    #[test]
    fn south_rajju_neck_aaroga_413_typo_oracle() {
        // boy Rohini (nak 4), girl Ardra (nak 6), both neck rajju.
        // Oracle South flags: mahendra F, vedha T, rajju F, sthree_dheerga T.
        // rajju is False only because source neck_aaroga_rajju = [413, 22]
        // (compatibility.py line 105) does not contain 4.
        let south = compatibility_south(4, 1, 6, 1);
        assert_eq!(
            (
                south.flags.mahendra,
                south.flags.vedha,
                south.flags.rajju,
                south.flags.sthree_dheerga
            ),
            (false, true, false, true)
        );
    }

    #[test]
    fn raasi_from_nakshatra_pada_known_mappings() {
        assert_eq!(raasi_from_nakshatra_pada(1, 1), 1); // Ashwini 1 -> Aries
        assert_eq!(raasi_from_nakshatra_pada(4, 2), 2); // Rohini 2 -> Taurus
        assert_eq!(raasi_from_nakshatra_pada(5, 2), 2); // Mrigashira 2 -> Taurus
        assert_eq!(raasi_from_nakshatra_pada(13, 3), 6); // Hasta 3 -> Virgo
        assert_eq!(raasi_from_nakshatra_pada(24, 1), 11); // Shatabhisha 1 -> Aquarius
        assert_eq!(raasi_from_nakshatra_pada(27, 4), 12); // Revati 4 -> Pisces
    }

    #[test]
    fn dispatcher_dispatches_like_service() {
        // service.py line 1086: South iff method.lower().startswith("south").
        for method in ["South", "south", "SOUTH", "SouthIndian", "southern"] {
            let result = compatibility(1, 1, 4, 2, method).unwrap();
            assert_eq!(result.method(), "South", "{method:?}");
            assert!(matches!(result, CompatibilityReport::South(_)));
        }
        for method in ["North", "north", "", "xyz", " North", " South"] {
            let result = compatibility(1, 1, 4, 2, method).unwrap();
            assert_eq!(result.method(), "North", "{method:?}");
            assert!(matches!(result, CompatibilityReport::North(_)));
        }
        // Dispatcher North equals the direct function.
        match compatibility(24, 1, 1, 1, "North").unwrap() {
            CompatibilityReport::North(report) => {
                assert_eq!(report, compatibility_north(24, 1, 1, 1));
            }
            other => panic!("expected North, got {other:?}"),
        }
    }

    #[test]
    fn invalid_inputs_return_err_string() {
        for (boy_nak, boy_pada, girl_nak, girl_pada) in [
            (0, 1, 1, 1),
            (28, 1, 1, 1),
            (1, 0, 1, 1),
            (1, 5, 1, 1),
            (1, 1, 0, 1),
            (1, 1, 28, 1),
            (1, 1, 1, 0),
            (1, 1, 1, 5),
        ] {
            let north_err =
                compatibility(boy_nak, boy_pada, girl_nak, girl_pada, "North").unwrap_err();
            assert!(!north_err.is_empty());
            assert!(compatibility(boy_nak, boy_pada, girl_nak, girl_pada, "South").is_err());
            assert!(try_compatibility_north(boy_nak, boy_pada, girl_nak, girl_pada).is_err());
            assert!(try_compatibility_south(boy_nak, boy_pada, girl_nak, girl_pada).is_err());
        }
        // Boundary values are valid.
        assert!(compatibility(1, 1, 27, 4, "North").is_ok());
        assert!(compatibility(27, 4, 1, 1, "South").is_ok());
    }

    #[test]
    fn golden_sample_pairs_match_oracle() {
        // Golden pairs generated read-only from the Python oracle by
        // parity/gen_match_golden_vectors.py (direct Ashtakoota module,
        // service-shaped; vectors in parity/match_golden_vectors.json).
        // Row: (boy_nak, boy_pada, girl_nak, girl_pada,
        //       north_scores[8] in service order, north_total,
        //       north_flags(mahendra, vedha, rajju, sthree_dheerga),
        //       south_matched[8], south_flags, south_matched_count).
        // North maxima are [1, 2, 6, 3, 4, 5, 7, 8]; South varna/nadi
        // are always true (service tuple-truthiness quirk).
        let golden = [
            (
                1,
                1,
                4,
                2,
                [1.0, 2.0, 5.0, 1.5, 3.0, 3.0, 0.0, 8.0],
                23.5,
                (true, true, true, true),
                [true, false, true, true, true, true, true, true],
                (true, true, true, true),
                7,
            ), // existing_ashwini1_rohini2_oracle
            (
                24,
                1,
                1,
                1,
                [0.0, 0.5, 0.0, 1.5, 4.0, 0.5, 7.0, 0.0],
                13.5,
                (false, true, true, true),
                [true, false, false, false, true, false, true, true],
                (false, true, true, true),
                4,
            ), // existing_shatabhisha1_ashwini1_delhi_moon_oracle
            (
                5,
                2,
                13,
                3,
                [1.0, 0.5, 6.0, 0.0, 1.0, 5.0, 0.0, 8.0],
                21.5,
                (false, true, true, true),
                [true, false, true, true, true, true, true, true],
                (false, true, true, true),
                7,
            ), // existing_mrigashira2_hasta3_oracle
            (
                4,
                1,
                6,
                1,
                [0.0, 0.5, 6.0, 1.5, 2.0, 5.0, 0.0, 8.0],
                23.0,
                (false, true, false, true),
                [true, false, true, false, true, true, true, true],
                (false, true, false, true),
                6,
            ), // existing_south_rajju_neck_aaroga_413_typo_oracle
            (
                27,
                4,
                1,
                1,
                [1.0, 1.0, 6.0, 0.0, 2.0, 5.0, 0.0, 8.0],
                23.0,
                (false, false, false, true),
                [true, false, true, true, true, false, true, true],
                (false, false, true, true),
                6,
            ), // pada_boundary_boy_pada4_revati_to_ashwini_pada1
            (
                1,
                1,
                27,
                4,
                [0.0, 1.0, 6.0, 0.0, 2.0, 5.0, 0.0, 8.0],
                22.0,
                (false, false, false, false),
                [true, false, true, false, true, false, false, true],
                (false, false, true, false),
                4,
            ), // pada_boundary_girl_pada4_revati_from_ashwini_pada1
            (
                3,
                1,
                3,
                2,
                [1.0, 2.0, 6.0, 0.0, 4.0, 3.0, 0.0, 0.0],
                16.0,
                (false, true, false, false),
                [true, false, false, true, true, true, true, true],
                (false, true, false, false),
                6,
            ), // same_nak_raasi_transition_krittika_pada1_to_pada2
            (
                20,
                4,
                20,
                1,
                [1.0, 0.5, 6.0, 0.0, 4.0, 5.0, 7.0, 0.0],
                23.5,
                (false, true, false, false),
                [true, false, true, true, true, false, false, true],
                (false, true, false, false),
                5,
            ), // same_nakshatra_janma_dina_same_star_branch
            (
                13,
                2,
                13,
                2,
                [1.0, 2.0, 6.0, 0.0, 4.0, 5.0, 7.0, 0.0],
                25.0,
                (false, true, false, false),
                [true, false, true, false, true, false, false, true],
                (false, true, false, false),
                4,
            ), // same_nakshatra_identical_janma
            (
                1,
                1,
                14,
                1,
                [1.0, 0.5, 1.0, 1.5, 1.0, 0.5, 0.0, 8.0],
                13.5,
                (false, true, true, true),
                [true, false, false, true, true, true, true, true],
                (false, true, true, true),
                6,
            ), // opposite_nakshatra_plus13_ashwini_hasta
            (
                14,
                1,
                27,
                1,
                [0.0, 0.0, 0.0, 1.5, 1.0, 0.5, 7.0, 8.0],
                18.0,
                (false, true, true, true),
                [true, false, false, false, true, true, true, true],
                (false, true, true, true),
                5,
            ), // opposite_nakshatra_plus13_wrap_chitra_revati
            (
                10,
                1,
                12,
                3,
                [1.0, 0.0, 0.0, 1.5, 2.0, 4.0, 0.0, 8.0],
                16.5,
                (false, true, true, true),
                [true, false, false, true, true, false, true, true],
                (false, true, true, true),
                5,
            ), // dina_south_exception_dict_girl12_pada3
            (
                12,
                1,
                14,
                2,
                [1.0, 0.0, 0.0, 1.5, 0.0, 4.0, 0.0, 8.0],
                14.5,
                (false, true, true, true),
                [true, false, false, true, false, false, true, true],
                (false, true, true, true),
                4,
            ), // dina_south_exception_dict_girl14_pada2
            (
                14,
                1,
                16,
                4,
                [0.0, 0.0, 6.0, 1.5, 4.0, 0.5, 7.0, 8.0],
                27.0,
                (false, true, true, true),
                [true, false, true, true, true, true, true, true],
                (false, true, true, true),
                7,
            ), // dina_south_exception_dict_girl16_pada4
            (
                4,
                1,
                25,
                1,
                [0.0, 0.5, 6.0, 1.5, 2.0, 5.0, 7.0, 8.0],
                30.0,
                (true, true, true, false),
                [true, false, true, true, true, true, false, true],
                (true, true, true, false),
                6,
            ), // dina_south_exception_22_pair_boy4_girl25
            (
                14,
                3,
                16,
                1,
                [1.0, 2.0, 6.0, 1.5, 4.0, 5.0, 7.0, 8.0],
                34.5,
                (false, true, true, true),
                [true, false, true, true, true, false, false, true],
                (false, true, true, true),
                5,
            ), // high_score_exhaustive_max_north_34_5
            (
                6,
                1,
                18,
                1,
                [0.0, 0.0, 0.0, 1.5, 0.0, 0.5, 0.0, 0.0],
                2.0,
                (true, true, true, true),
                [true, false, false, true, false, true, true, true],
                (true, true, true, true),
                5,
            ), // low_score_exhaustive_min_north_2_0
        ];
        const NAMES: [&str; 8] = [
            "varna",
            "vashya",
            "gana",
            "tara",
            "yoni",
            "graha_maitri",
            "bhakoot",
            "nadi",
        ];
        const MAXS: [f64; 8] = [1.0, 2.0, 6.0, 3.0, 4.0, 5.0, 7.0, 8.0];
        for (
            boy_nak,
            boy_pada,
            girl_nak,
            girl_pada,
            nscores,
            ntotal,
            nflags,
            smatched,
            sflags,
            scount,
        ) in golden
        {
            let label = format!("({boy_nak},{boy_pada},{girl_nak},{girl_pada})");
            let north = try_compatibility_north(boy_nak, boy_pada, girl_nak, girl_pada)
                .unwrap_or_else(|e| panic!("{label} north try_ failed: {e}"));
            for (i, (name, got)) in north.kootas().into_iter().enumerate() {
                assert_eq!(name, NAMES[i], "{label} koota order");
                assert_eq!(got.score, nscores[i], "{label} {name} score");
                assert_eq!(got.max, MAXS[i], "{label} {name} max");
            }
            assert_eq!(north.total_score, ntotal, "{label} north total_score");
            assert_eq!(north.max_score, 36.0, "{label} north max_score");
            assert_eq!(
                (
                    north.flags.mahendra,
                    north.flags.vedha,
                    north.flags.rajju,
                    north.flags.sthree_dheerga
                ),
                nflags,
                "{label} north flags"
            );
            let south = try_compatibility_south(boy_nak, boy_pada, girl_nak, girl_pada)
                .unwrap_or_else(|e| panic!("{label} south try_ failed: {e}"));
            for (i, (name, porutham)) in south.poruthams().into_iter().enumerate() {
                assert_eq!(name, NAMES[i], "{label} porutham order");
                assert_eq!(porutham.matched, smatched[i], "{label} {name} matched");
            }
            assert_eq!(
                (
                    south.flags.mahendra,
                    south.flags.vedha,
                    south.flags.rajju,
                    south.flags.sthree_dheerga
                ),
                sflags,
                "{label} south flags"
            );
            assert_eq!(south.matched_count, scount, "{label} south matched_count");
            // Dispatcher (`Result` form) agrees with try_* for both methods.
            assert_eq!(
                compatibility(boy_nak, boy_pada, girl_nak, girl_pada, "North").unwrap(),
                CompatibilityReport::North(north),
                "{label} dispatcher North"
            );
            assert_eq!(
                compatibility(boy_nak, boy_pada, girl_nak, girl_pada, "South").unwrap(),
                CompatibilityReport::South(south),
                "{label} dispatcher South"
            );
        }
    }

    #[test]
    fn south_classical_differs_from_service_quirk() {
        // Intended (enum-method) Python semantics vs service (str-method)
        // shaping: varna_porutham() tests VarnaArray[girl][boy] == 1
        // (compatibility.py:207-208) and naadi_porutham() tests
        // NadiArray[boy][girl] == 8 (compatibility.py:437-438); with
        // method="South" both return 2-tuples, so bool(fn()) is always
        // true in service mode (service.py:1086-1100). Pairs below were
        // probed read-only via direct Ashtakoota calls (enum method =
        // intended bools; str method = tuples shown in comments).
        // Row: (boy_nak, boy_pada, girl_nak, girl_pada,
        //       classical_matched[8], classical_flags)
        let cases = [
            // Both false: enum varna=False (str tuple (0, 1)), nadi=False
            // (str tuple (0, 8)). Service matched_count 4 -> classical 2.
            (
                24,
                1,
                1,
                1,
                [false, false, false, false, true, false, true, false],
                (false, true, true, true),
            ),
            // Varna only false: enum varna=False (str tuple (0, 1)),
            // nadi=True (str tuple (8, 8)). Service count 4 -> classical 3.
            (
                1,
                1,
                27,
                4,
                [false, false, true, false, true, false, false, true],
                (false, false, true, false),
            ),
            // Nadi only false: enum varna=True (str tuple (1, 1)),
            // nadi=False (str tuple (0, 8)). Service count 6 -> classical 5.
            (
                3,
                1,
                3,
                2,
                [true, false, false, true, true, true, true, false],
                (false, true, false, false),
            ),
            // Agreeing pair: enum varna=True (str tuple (1, 1)), nadi=True
            // (str tuple (8, 8)) — classical report equals service report.
            (
                5,
                2,
                13,
                3,
                [true, false, true, true, true, true, true, true],
                (false, true, true, true),
            ),
        ];
        for (boy_nak, boy_pada, girl_nak, girl_pada, expected, flags) in cases {
            let label = format!("({boy_nak},{boy_pada},{girl_nak},{girl_pada})");
            let service = try_compatibility_south(boy_nak, boy_pada, girl_nak, girl_pada).unwrap();
            // Service parity pinned: varna/nadi always true (quirk).
            assert!(service.varna.matched, "{label} service varna always true");
            assert!(service.nadi.matched, "{label} service nadi always true");
            let classical =
                try_compatibility_south_classical(boy_nak, boy_pada, girl_nak, girl_pada).unwrap();
            assert_south(&classical, expected, flags);
            // Identical except varna/nadi (+ derived matched_count):
            // the middle six poruthams and the flags match the service.
            for (i, (_, p)) in classical
                .poruthams()
                .into_iter()
                .enumerate()
                .skip(1)
                .take(6)
            {
                assert_eq!(
                    p.matched,
                    service.poruthams()[i].1.matched,
                    "{label} porutham {i}"
                );
            }
            assert_eq!(classical.flags, service.flags, "{label} flags");
        }
        // The agreeing pair is fully equal, counts included.
        assert_eq!(
            try_compatibility_south_classical(5, 2, 13, 3).unwrap(),
            try_compatibility_south(5, 2, 13, 3).unwrap()
        );
        // Classical fn validates like try_compatibility_south.
        assert!(try_compatibility_south_classical(0, 1, 1, 1).is_err());
        assert!(try_compatibility_south_classical(1, 5, 1, 1).is_err());
        assert!(try_compatibility_south_classical(1, 1, 28, 1).is_err());
    }

    #[test]
    #[should_panic(expected = "boy_nak must be in 1..=27")]
    fn plain_north_panics_on_invalid_input() {
        let _ = compatibility_north(0, 1, 1, 1);
    }

    #[test]
    fn astroyogi_vashya_option_matches_oracle() {
        // Oracle compatibility.py: Ashtakoota(1,1,5,3).vasiya_porutham()
        // default Saravali 0.5; use_astroyogi_method=True -> 1.0.
        let default = try_compatibility_north(1, 1, 5, 3).unwrap();
        let astro = try_compatibility_north_with_options(1, 1, 5, 3, true).unwrap();
        assert_eq!(default.vashya.score, 0.5);
        assert_eq!(astro.vashya.score, 1.0);
        assert_eq!(astro.total_score, default.total_score + 0.5);
    }
}
