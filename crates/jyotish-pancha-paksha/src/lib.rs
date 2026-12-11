// SPDX-License-Identifier: AGPL-3.0-or-later
//! Pancha Pakshi sastra — port of PyJHora
//! `jhora/panchanga/pancha_paksha.py` (module name is the
//! historical spelling; the content is the five-bird omen system).
//!
//! Detached crate (empty `[workspace]` in its `Cargo.toml`): the parent
//! workspace integrates it later. Dependencies are path-only:
//! `jyotish-ephem` ([`Ephemeris`]) and `jyotish-panchanga`
//! ([`jyotish_panchanga::panchanga_at`] basics — tithi / nakshatra /
//! vaara / sunrise / sunset — plus [`jyotish_panchanga::sunrise_jd_ut`]).
//! No astronomy is duplicated here.
//!
//! # Service reachability (Python)
//!
//! `pancha_paksha` is **not reachable from the hosted service**:
//! `app/service.py` contains no `pancha_paksha` / `pancha_pakshi`
//! reference at all, and the profile `calendar_type` variants
//! (`jhora/const.py:1672-1677`: SOLAR / LUNAR_AMANTHA /
//! LUNAR_PURNIMANTHA / HIJRI_ISLAMIC / GREGORIAN) belong to
//! `drik.vedic_date`, not to this module. The only upstream consumers
//! are the GUI panchanga-info aggregator `jhora/panchanga/info.py`
//! (birth-bird lines at :337-340 and :499-504, via
//! `_get_birth_nakshathra` / `_get_paksha` /
//! `_get_birth_bird_from_nakshathra`) and this module's own
//! `__main__` demo (:198-207). `construct_pancha_pakshi_information`
//! has no other caller in the tree. This crate therefore ports the
//! calculation entry points as data, unreachable from the hosted API.
//!
//! # Semantics
//!
//! A person's birth bird is fixed by birth nakshatra (1..=27) and the
//! paksha (Sukla/Krishna) at birth, via the verbatim table
//! [`PANCHA_PAKSHI_STARS_BIRDS_PAKSHA`] (`pancha_paksha.py:54-56`):
//! five birds (vulture, owl, crow, cock, peacock), each cycling
//! through five activities (ruling, eating, walking, sleeping, dying).
//! For a given weekday (vedic, sunrise-to-sunrise), paksha and birth
//! bird, the CSV database (`data/pancha_pakshi_db.csv`, embedded here
//! as [`PANCHA_PAKSHI_DB`]) gives 50 rows: 5 day + 5 night main
//! periods, each split into 5 sub-periods by `duration_factor`
//! weights (each group of five sums to 1). Main periods partition the
//! day length / night length of the adjusted date into fifths;
//! sub-periods partition each fifth by the row weights. Sub-period
//! rows also carry relation (enemy/same/friend), power factor,
//! effect (very_bad..very_good) and rating.
//!
//! # Frames: Python local JD vs this crate's UT JD
//!
//! Python `construct_pancha_pakshi_information(dob, tob, place, ...)`
//! works in *local* JD (wall-clock-as-JD): `drik.sunrise(jd, place)[-1]`
//! is a local JD (drik.py:507-528), the pre-sunrise adjustment compares
//! local JDs (:124-126), and period times are formatted from local JDs
//! via `jd_to_gregorian` (:142-145, :172-175). [`construct_pancha_pakshi_information`]
//! here takes `jd_ut` (UT JD) and returns period boundaries as UT JDs;
//! the adjustment is the same instant comparison (`jd_ut < sunrise_ut`
//! ⇒ step back one local day), weekday/paksha/day-length are evaluated
//! at the adjusted instant, and `day_length`/`night_length` are the
//! instant differences `(sunset_ut - sunrise_ut) * 24` hours (equal to
//! Python's local-hour differences at a fixed timezone offset,
//! drik.py:561-576). No result depends on wall-clock formatting.
//!
//! Two Python quirks are mirrored deliberately:
//! * The cursor after a main period's five sub-periods is the *last
//!   sub-period end* (pancha_paksha.py:188-189), not
//!   `start + fifth`; with the CSV's truncated duration factors a
//!   group can sum to 0.999999999, so the next period starts a hair
//!   before the nominal fifth boundary. Main-period `end_jd_ut`
//!   here is still `start + fifth` (Python's parent `time_to`,
//!   :141-145), exactly as Python renders it.
//! * The birth bird is an explicit input to the construct entry
//!   point (Python `nakshathra_bird_index`, computed by the *caller*
//!   from the unadjusted birth instant — cf. the `__main__` demo
//!   :202-206 and info.py:499-501), while weekday/paksha/lengths use
//!   the sunrise-adjusted instant. [`birth_bird_at`] composes the
//!   caller-side computation.
//!
//! # Omitted (documented)
//!
//! * GUI rendering: localized `resource_strings` labels (headers and
//!   bird/activity/relation/effect display names in the caller's
//!   language), icon/image filenames and background colours
//!   (`pancha_pakshi_images`, `pp_*_colors`,
//!   `pancha_pakshi_activity_images`, `pancha_paksha.py:46-52`), and
//!   the formatted time/duration strings. This crate returns the
//!   underlying indices/enums and numeric instants; the English
//!   name constants are ported verbatim.
//! * The CSV file itself is embedded as a static table (see `db.rs`);
//!   the Python streaming reader's per-value numeric conversion
//!   (`_to_num`, :79-93) is equivalent on this file (every field is a
//!   clean int or decimal float), so rows are typed directly.
//! * `_pancha_pakshi_duration_list` / `pancha_pakshi_duration_list`
//!   (:57-60) are ported verbatim but are **not used** by
//!   `construct_pancha_pakshi_information` (period lengths there come
//!   from `day_length/5` / `night_length/5`); they appear to be
//!   database-generation constants.
//!
//! Calculation data only: omen-period listings, not ritual authority.

mod db;

use jyotish_ephem::Ephemeris;

pub use db::PANCHA_PAKSHI_DB;

// ---------------------------------------------------------------------
// Verbatim tables/constants (pancha_paksha.py:29-60)
// ---------------------------------------------------------------------

/// CSV column indices (`pancha_paksha.py:31-34`), in file order.
pub const DB_WEEKDAY_INDEX: usize = 0;
/// CSV column index for paksha (0 = Sukla, 1 = Krishna).
pub const DB_PAKSHA_INDEX: usize = 1;
/// CSV column index for day/night (0 = day, 1 = night).
pub const DB_DAYNIGHT_INDEX: usize = 2;
/// CSV column index for the nakshatra bird (0-based bird).
pub const DB_NAK_BIRD_INDEX: usize = 3;
/// CSV column index for the nakshatra (main) activity (0-based).
pub const DB_NAK_ACTIVITY_INDEX: usize = 4;
/// CSV column index for the sub-period bird (0-based).
pub const DB_SUB_BIRD_INDEX: usize = 5;
/// CSV column index for the sub-period activity (0-based).
pub const DB_SUB_ACTIVITY_INDEX: usize = 6;
/// CSV column index for the sub-period duration factor.
pub const DB_DURATION_FACTOR: usize = 7;
/// CSV column index for relation (0..=2).
pub const DB_RELATION: usize = 8;
/// CSV column index for the power factor.
pub const DB_POWER_FACTOR: usize = 9;
/// CSV column index for effect (0..=4).
pub const DB_EFFECT: usize = 10;
/// CSV column index for rating.
pub const DB_RATING: usize = 11;
/// CSV column index for padu pakshi bird (0-based).
pub const DB_PADU_PAKSHI: usize = 12;
/// CSV column index for bharana pakshi bird (0-based).
pub const DB_BHARANA_PAKSHI: usize = 13;
/// Last CSV column read (`_LAST_COL_FOR_READING`, :35).
pub const DB_LAST_COL_FOR_READING: usize = DB_BHARANA_PAKSHI;

/// Bird names (pancha_paksha.py:45), index 0 = vulture .. 4 = peacock.
pub const PANCHA_PAKSHI_BIRDS: [&str; 5] = ["vulture", "owl", "crow", "cock", "peacock"];
/// Activity names (pancha_paksha.py:47), index 0 = ruling .. 4 = dying.
pub const PANCHA_PAKSHI_ACTIVITIES: [&str; 5] =
    ["ruling", "eating", "walking", "sleeping", "dying"];
/// Relation names (`pp_relations`, pancha_paksha.py:49).
pub const PP_RELATIONS: [&str; 3] = ["enemy", "same", "friend"];
/// Effect names (`pp_effect`, pancha_paksha.py:50).
pub const PP_EFFECT: [&str; 5] = ["very_bad", "bad", "average", "good", "very_good"];

/// Birth bird per nakshatra, `(sukla_bird, krishna_bird)` with 1-based
/// bird indices into [`PANCHA_PAKSHI_BIRDS`] + 1 (verbatim
/// `pancha_pakshi_stars_birds_paksha`, pancha_paksha.py:54-56);
/// index 0 = nakshatra 1 (Ashwini).
pub const PANCHA_PAKSHI_STARS_BIRDS_PAKSHA: [(u8, u8); 27] = [
    (1, 5),
    (1, 5),
    (1, 5),
    (1, 5),
    (1, 5),
    (2, 4),
    (2, 4),
    (2, 4),
    (2, 4),
    (2, 4),
    (2, 4),
    (3, 3),
    (3, 3),
    (3, 3),
    (3, 3),
    (3, 3),
    (4, 2),
    (4, 2),
    (4, 2),
    (4, 2),
    (4, 2),
    (5, 1),
    (5, 1),
    (5, 1),
    (5, 1),
    (5, 1),
    (5, 1),
];

/// Raw duration list (`_pancha_pakshi_duration_list`,
/// pancha_paksha.py:59): units of 1/144 day, per activity
/// (rule, eat, walk, sleep, death); row 0 = day, row 1 = night.
/// Not used by `construct_pancha_pakshi_information` (see module docs).
pub const PANCHA_PAKSHI_DURATION_LIST_144THS: [[u32; 5]; 2] =
    [[48, 30, 36, 18, 12], [24, 30, 30, 24, 36]];

/// Duration list as fractions of a day (`pancha_pakshi_duration_list`,
/// pancha_paksha.py:60: each raw value divided by 144).
pub const PANCHA_PAKSHI_DURATION_LIST: [[f64; 5]; 2] = [
    [
        48.0 / 144.0,
        30.0 / 144.0,
        36.0 / 144.0,
        18.0 / 144.0,
        12.0 / 144.0,
    ],
    [
        24.0 / 144.0,
        30.0 / 144.0,
        30.0 / 144.0,
        24.0 / 144.0,
        36.0 / 144.0,
    ],
];

// ---------------------------------------------------------------------
// Enums mirroring the Python index lists
// ---------------------------------------------------------------------

/// One of the five Pancha Pakshi birds (pancha_paksha.py:45).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PakshiBird {
    /// Index 0 (`"vulture"`).
    #[default]
    Vulture,
    /// Index 1 (`"owl"`).
    Owl,
    /// Index 2 (`"crow"`).
    Crow,
    /// Index 3 (`"cock"`).
    Cock,
    /// Index 4 (`"peacock"`).
    Peacock,
}

impl PakshiBird {
    /// Lowercase name from `pancha_pakshi_birds` (:45).
    pub fn name(self) -> &'static str {
        PANCHA_PAKSHI_BIRDS[self.db_index() as usize]
    }

    /// 0-based database/list index (0..=4).
    pub fn db_index(self) -> u8 {
        self as u8
    }

    /// 1-based bird index as used by the Python entry points
    /// (`bird_index-1` indexes the name list).
    pub fn index(self) -> u32 {
        self.db_index() as u32 + 1
    }

    /// Bird from a 1-based Python bird index (1..=5).
    pub fn from_index(index: u32) -> Option<Self> {
        Self::from_db_index(index.checked_sub(1)? as u8)
    }

    /// Bird from a 0-based database index (0..=4).
    pub fn from_db_index(index: u8) -> Option<Self> {
        Some(match index {
            0 => Self::Vulture,
            1 => Self::Owl,
            2 => Self::Crow,
            3 => Self::Cock,
            4 => Self::Peacock,
            _ => return None,
        })
    }
}

/// One of the five cyclic activities (pancha_paksha.py:47).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PakshiActivity {
    /// Index 0 (`"ruling"`).
    #[default]
    Ruling,
    /// Index 1 (`"eating"`).
    Eating,
    /// Index 2 (`"walking"`).
    Walking,
    /// Index 3 (`"sleeping"`).
    Sleeping,
    /// Index 4 (`"dying"`).
    Dying,
}

impl PakshiActivity {
    /// Lowercase name from `pancha_pakshi_activities` (:47).
    pub fn name(self) -> &'static str {
        PANCHA_PAKSHI_ACTIVITIES[self.db_index() as usize]
    }

    /// 0-based database/list index (0..=4).
    pub fn db_index(self) -> u8 {
        self as u8
    }

    /// Activity from a 0-based database index (0..=4).
    pub fn from_db_index(index: u8) -> Option<Self> {
        Some(match index {
            0 => Self::Ruling,
            1 => Self::Eating,
            2 => Self::Walking,
            3 => Self::Sleeping,
            4 => Self::Dying,
            _ => return None,
        })
    }
}

/// Relation between main and sub bird (`pp_relations`, :49).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PakshiRelation {
    /// Index 0 (`"enemy"`).
    #[default]
    Enemy,
    /// Index 1 (`"same"`).
    Same,
    /// Index 2 (`"friend"`).
    Friend,
}

impl PakshiRelation {
    /// Lowercase name from `pp_relations` (:49).
    pub fn name(self) -> &'static str {
        PP_RELATIONS[self.db_index() as usize]
    }

    /// 0-based database/list index (0..=2).
    pub fn db_index(self) -> u8 {
        self as u8
    }

    /// Relation from a 0-based database index (0..=2).
    pub fn from_db_index(index: u8) -> Option<Self> {
        Some(match index {
            0 => Self::Enemy,
            1 => Self::Same,
            2 => Self::Friend,
            _ => return None,
        })
    }
}

/// Effect grade (`pp_effect`, :50).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PakshiEffect {
    /// Index 0 (`"very_bad"`).
    #[default]
    VeryBad,
    /// Index 1 (`"bad"`).
    Bad,
    /// Index 2 (`"average"`).
    Average,
    /// Index 3 (`"good"`).
    Good,
    /// Index 4 (`"very_good"`).
    VeryGood,
}

impl PakshiEffect {
    /// Lowercase name from `pp_effect` (:50).
    pub fn name(self) -> &'static str {
        PP_EFFECT[self.db_index() as usize]
    }

    /// 0-based database/list index (0..=4).
    pub fn db_index(self) -> u8 {
        self as u8
    }

    /// Effect from a 0-based database index (0..=4).
    pub fn from_db_index(index: u8) -> Option<Self> {
        Some(match index {
            0 => Self::VeryBad,
            1 => Self::Bad,
            2 => Self::Average,
            3 => Self::Good,
            4 => Self::VeryGood,
            _ => return None,
        })
    }
}

/// Lunar paksha (fortnight), mirroring Python's 1-based
/// `paksha_index` (`_get_paksha`, pancha_paksha.py:63-65: 1 if
/// tithi ≤ 15 else 2). Spelling follows the oracle's `PAKSHA_LIST`
/// (`"Sukla Paksha"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paksha {
    /// Sukla paksha (tithis 1..=15); Python index 1.
    #[default]
    Sukla,
    /// Krishna paksha (tithis 16..=30); Python index 2.
    Krishna,
}

impl Paksha {
    /// 1-based Python `paksha_index` (1 = Sukla, 2 = Krishna).
    pub fn index(self) -> u32 {
        self.db_index() as u32 + 1
    }

    /// 0-based database index (0 = Sukla, 1 = Krishna).
    pub fn db_index(self) -> u8 {
        self as u8
    }

    /// Paksha from a 1-based Python `paksha_index` (1 or 2).
    pub fn from_index(index: u32) -> Option<Self> {
        Some(match index {
            1 => Self::Sukla,
            2 => Self::Krishna,
            _ => return None,
        })
    }

    /// Paksha of a 1-based tithi index (`_get_paksha` rule, :65:
    /// tithi ≤ 15 → Sukla, else Krishna). Out-of-range tithis are
    /// clamped into 1..=30 first.
    pub fn from_tithi_index(tithi_index: u32) -> Self {
        if tithi_index.clamp(1, 30) <= 15 {
            Self::Sukla
        } else {
            Self::Krishna
        }
    }
}

// ---------------------------------------------------------------------
// Database rows
// ---------------------------------------------------------------------

/// One row of `pancha_pakshi_db.csv` (see `db.rs` for the embedded
/// table). All indices are the CSV's 0-based values; use the
/// `*_bird()`/`*_activity()` accessors for the enum views. In
/// Python these rows are plain lists (`get_matching_...` returns
/// `list[list]`) unpacked positionally at :139/:169.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanchaPakshiRow {
    /// DB column 0: weekday, 0 = Sunday .. 6 = Saturday.
    pub weekday: u8,
    /// DB column 1: paksha, 0 = Sukla, 1 = Krishna.
    pub paksha: u8,
    /// DB column 2: day/night, 0 = day, 1 = night.
    pub day_night: u8,
    /// DB column 3: nakshatra (main) bird, 0-based.
    pub nak_bird: u8,
    /// DB column 4: main activity, 0-based.
    pub nak_activity: u8,
    /// DB column 5: sub-period bird, 0-based.
    pub sub_bird: u8,
    /// DB column 6: sub-period activity, 0-based.
    pub sub_activity: u8,
    /// DB column 7: sub-period duration factor (fraction of the
    /// main period's fifth; each group of five sums to ~1).
    pub duration_factor: f64,
    /// DB column 8: relation, 0-based.
    pub relation: u8,
    /// DB column 9: power factor.
    pub power_factor: f64,
    /// DB column 10: effect, 0-based.
    pub effect: u8,
    /// DB column 11: rating.
    pub rating: u8,
    /// DB column 12: padu pakshi bird, 0-based.
    pub padu_pakshi: u8,
    /// DB column 13: bharana pakshi bird, 0-based.
    pub bharana_pakshi: u8,
}

impl PanchaPakshiRow {
    /// Paksha of this row.
    pub fn paksha_enum(self) -> Paksha {
        if self.paksha == 0 {
            Paksha::Sukla
        } else {
            Paksha::Krishna
        }
    }

    /// Main bird of this row (`None` only for hand-built rows with
    /// out-of-range indices; the embedded table is in range).
    pub fn nak_bird_enum(self) -> Option<PakshiBird> {
        PakshiBird::from_db_index(self.nak_bird)
    }

    /// Main activity of this row.
    pub fn nak_activity_enum(self) -> Option<PakshiActivity> {
        PakshiActivity::from_db_index(self.nak_activity)
    }

    /// Sub-period bird of this row.
    pub fn sub_bird_enum(self) -> Option<PakshiBird> {
        PakshiBird::from_db_index(self.sub_bird)
    }

    /// Sub-period activity of this row.
    pub fn sub_activity_enum(self) -> Option<PakshiActivity> {
        PakshiActivity::from_db_index(self.sub_activity)
    }

    /// Relation of this row.
    pub fn relation_enum(self) -> Option<PakshiRelation> {
        PakshiRelation::from_db_index(self.relation)
    }

    /// Effect of this row.
    pub fn effect_enum(self) -> Option<PakshiEffect> {
        PakshiEffect::from_db_index(self.effect)
    }

    /// Padu pakshi bird of this row.
    pub fn padu_pakshi_enum(self) -> Option<PakshiBird> {
        PakshiBird::from_db_index(self.padu_pakshi)
    }

    /// Bharana pakshi bird of this row.
    pub fn bharana_pakshi_enum(self) -> Option<PakshiBird> {
        PakshiBird::from_db_index(self.bharana_pakshi)
    }
}

/// Rows of [`PANCHA_PAKSHI_DB`] matching a 1-based Python
/// `(bird_index, weekday_index, paksha_index)` triple, in database
/// order — the filtering half of
/// `get_matching_pancha_pakshi_data_from_db` (pancha_paksha.py:68-120;
/// targets are `index - 1` against the 0-based CSV columns, so a
/// zero index matches nothing, exactly as in Python). Every valid
/// key (bird 1..=5, weekday 1..=7, paksha 1..=2) yields 50 rows:
/// 25 day then 25 night.
pub fn get_matching_pancha_pakshi_data_from_db(
    bird_index: u32,
    weekday_index: u32,
    paksha_index: u32,
) -> Vec<PanchaPakshiRow> {
    let (Some(target_bird), Some(target_week), Some(target_paksha)) = (
        bird_index.checked_sub(1),
        weekday_index.checked_sub(1),
        paksha_index.checked_sub(1),
    ) else {
        return Vec::new();
    };
    PANCHA_PAKSHI_DB
        .iter()
        .copied()
        .filter(|r| {
            r.nak_bird as u32 == target_bird
                && r.weekday as u32 == target_week
                && r.paksha as u32 == target_paksha
        })
        .collect()
}

/// Birth bird for a 1-based nakshatra index (1..=27) and paksha —
/// `_get_birth_bird_from_nakshathra` (pancha_paksha.py:66-67).
/// `None` for an out-of-range star (Python raises `IndexError`).
pub fn birth_bird_from_nakshathra(birth_star: u32, paksha: Paksha) -> Option<PakshiBird> {
    let row = PANCHA_PAKSHI_STARS_BIRDS_PAKSHA.get(birth_star.checked_sub(1)? as usize)?;
    let bird_1based = match paksha {
        Paksha::Sukla => row.0,
        Paksha::Krishna => row.1,
    };
    PakshiBird::from_index(bird_1based as u32)
}

// ---------------------------------------------------------------------
// Instant-based birth derivations (Python drik calls at a JD)
// ---------------------------------------------------------------------

/// Paksha at `jd_ut` from the ephemeris Sun/Moon longitudes —
/// `_get_paksha` (pancha_paksha.py:63-65) adapted to a UT instant
/// (tithi needs no place; Python's `drik.tithi(jd, place)` likewise
/// depends only on the instant). Uses the panchanga crate's tithi
/// index, whose semantics coincide with `drik.tithi` except at
/// exact segment boundaries (see its docs).
pub fn paksha_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<Paksha, String> {
    let (sun_lon, moon_lon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
    Ok(Paksha::from_tithi_index(jyotish_panchanga::tithi_index(
        sun_lon, moon_lon,
    )))
}

/// Birth nakshatra index (1..=27) at `jd_ut` — `_get_birth_nakshathra`
/// (pancha_paksha.py:61-62).
pub fn birth_nakshatra_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<u32, String> {
    let (_, moon_lon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
    Ok(jyotish_panchanga::nakshatra_of(moon_lon).0 as u32 + 1)
}

/// Birth bird at `jd_ut`: nakshatra and paksha at the same instant,
/// composed through [`birth_bird_from_nakshathra`] — the caller-side
/// computation of the Python demo (:202-206) and info.py:499-501.
pub fn birth_bird_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<PakshiBird, String> {
    let (sun_lon, moon_lon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
    let tithi = jyotish_panchanga::tithi_index(sun_lon, moon_lon);
    let star = jyotish_panchanga::nakshatra_of(moon_lon).0 as u32 + 1;
    birth_bird_from_nakshathra(star, Paksha::from_tithi_index(tithi))
        .ok_or_else(|| format!("birth star {star} out of range 1..=27"))
}

// ---------------------------------------------------------------------
// Construct (instant adaptation of construct_pancha_pakshi_information)
// ---------------------------------------------------------------------

/// One sub-period inside a main period (a `child_level_list` row,
/// minus the GUI rendering — see module docs).
#[derive(Debug, Clone, PartialEq)]
pub struct PanchaPakshiSubPeriod {
    /// Start instant, UT JD.
    pub start_jd_ut: f64,
    /// End instant, UT JD (`start + duration_factor * fifth`).
    pub end_jd_ut: f64,
    /// Sub-period bird (DB column 5).
    pub sub_bird: PakshiBird,
    /// Sub-period activity (DB column 6).
    pub sub_activity: PakshiActivity,
    /// Duration factor (DB column 7).
    pub duration_factor: f64,
    /// Relation (DB column 8).
    pub relation: PakshiRelation,
    /// Power factor (DB column 9).
    pub power_factor: f64,
    /// Effect (DB column 10).
    pub effect: PakshiEffect,
    /// Rating (DB column 11).
    pub rating: u8,
}

/// One main period (a `top_level_list` row plus its five
/// sub-periods). `end_jd_ut` is `start + fifth` as Python renders
/// the parent row (:141-145); the *next* period starts at the last
/// sub-period's end (see module docs on the cursor quirk).
#[derive(Debug, Clone, PartialEq)]
pub struct PanchaPakshiPeriod {
    /// Start instant, UT JD.
    pub start_jd_ut: f64,
    /// End instant, UT JD (nominal fifth boundary).
    pub end_jd_ut: f64,
    /// 0 = day period, 1 = night period (DB column 2).
    pub day_night: u8,
    /// Main bird (DB column 3 of the group's first row).
    pub main_bird: PakshiBird,
    /// Main activity (DB column 4).
    pub main_activity: PakshiActivity,
    /// Padu pakshi bird (DB column 12).
    pub padu_pakshi: PakshiBird,
    /// Bharana pakshi bird (DB column 13).
    pub bharana_pakshi: PakshiBird,
    /// The five sub-periods partitioning this period.
    pub sub_periods: Vec<PanchaPakshiSubPeriod>,
}

/// Full construct result for one adjusted date: python
/// `construct_pancha_pakshi_information` (pancha_paksha.py:121-197)
/// minus GUI rendering, with UT-JD instants (see module docs).
#[derive(Debug, Clone, PartialEq)]
pub struct PanchaPakshiInfo {
    /// Sunrise UT JD of the adjusted (vedic) date opening the periods.
    pub sunrise_jd_ut: f64,
    /// Sunset UT JD of the adjusted date.
    pub sunset_jd_ut: f64,
    /// 1-based weekday index (`vaara + 1`, 1 = Sunday) of the
    /// adjusted date.
    pub weekday_index: u32,
    /// Paksha at the adjusted instant.
    pub paksha: Paksha,
    /// Birth bird supplied by the caller.
    pub birth_bird: PakshiBird,
    /// Day length of the adjusted date, hours.
    pub day_length_hours: f64,
    /// Night length following the adjusted date, hours.
    pub night_length_hours: f64,
    /// 5 day + 5 night main periods, each with 5 sub-periods.
    pub periods: Vec<PanchaPakshiPeriod>,
}

/// Pancha Pakshi periods for the vedic date containing `jd_ut`
/// (UT JD) at `lat_deg`/`lon_deg` (east positive), `tz_hours`
/// timezone offset, for the explicitly supplied `birth_bird` —
/// the instant adaptation of `construct_pancha_pakshi_information`
/// (pancha_paksha.py:121-197; see module docs for frame mapping and
/// quirks). Errors when the ephemeris/panchanga basics fail, when
/// the adjusted date has no sunrise/sunset (polar), or when the
/// matching row set is not a whole number of 5-row groups (cannot
/// happen for valid bird/weekday/paksha keys in the embedded table;
/// Python would raise `IndexError` on a short final group).
pub fn construct_pancha_pakshi_information<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    birth_bird: PakshiBird,
) -> Result<PanchaPakshiInfo, String> {
    let basics = jyotish_panchanga::panchanga_at(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    if !basics.sunrise_jd_ut.is_finite() {
        return Err(format!(
            "no sunrise on the local date containing JD(UT) {jd_ut}: {}",
            basics
                .sunrise_error
                .as_deref()
                .unwrap_or("polar/no-crossing")
        ));
    }
    // Pre-sunrise instants belong to the previous vedic date
    // (pancha_paksha.py:124-126, in local-JD terms there).
    let (jd_adj, basics_adj) = if jd_ut < basics.sunrise_jd_ut {
        let prev = jyotish_panchanga::panchanga_at(eph, jd_ut - 1.0, lat_deg, lon_deg, tz_hours)?;
        if !prev.sunrise_jd_ut.is_finite() {
            return Err(format!(
                "no sunrise on the previous local date: {}",
                prev.sunrise_error.as_deref().unwrap_or("polar/no-crossing")
            ));
        }
        (jd_ut - 1.0, prev)
    } else {
        (jd_ut, basics)
    };
    let sunrise_jd_ut = basics_adj.sunrise_jd_ut;
    let sunset_jd_ut = basics_adj.sunset_jd_ut;
    if !sunset_jd_ut.is_finite() {
        return Err(format!(
            "no sunset on the adjusted local date: {}",
            basics_adj
                .sunset_error
                .as_deref()
                .unwrap_or("polar/no-crossing")
        ));
    }
    let weekday_index = basics_adj.vaara + 1;
    let paksha = Paksha::from_tithi_index(basics_adj.tithi_index);
    let day_length_hours = (sunset_jd_ut - sunrise_jd_ut) * 24.0;
    let next_sunrise_jd_ut =
        jyotish_panchanga::sunrise_jd_ut(eph, jd_adj + 1.0, lat_deg, lon_deg, tz_hours)?;
    let night_length_hours = (next_sunrise_jd_ut - sunset_jd_ut) * 24.0;

    let rows =
        get_matching_pancha_pakshi_data_from_db(birth_bird.index(), weekday_index, paksha.index());
    if rows.is_empty() || !rows.len().is_multiple_of(5) {
        return Err(format!(
            "no complete Pancha Pakshi row groups for bird {}, weekday {}, paksha {} ({} rows)",
            birth_bird.index(),
            weekday_index,
            paksha.index(),
            rows.len()
        ));
    }

    let day_inc_days = day_length_hours / 5.0 / 24.0;
    let night_inc_days = night_length_hours / 5.0 / 24.0;
    let mut cursor = sunrise_jd_ut;
    let mut periods = Vec::with_capacity(rows.len() / 5);
    for group in rows.chunks(5) {
        let parent = group[0];
        let inc_days = if parent.day_night == 0 {
            day_inc_days
        } else {
            night_inc_days
        };
        let start_jd_ut = cursor;
        let end_jd_ut = start_jd_ut + inc_days;
        let mut sub_cursor = start_jd_ut;
        let mut sub_periods = Vec::with_capacity(5);
        for r in group {
            let sub_end = sub_cursor + inc_days * r.duration_factor;
            sub_periods.push(PanchaPakshiSubPeriod {
                start_jd_ut: sub_cursor,
                end_jd_ut: sub_end,
                // Embedded-table indices are in range (asserted in
                // tests); fall back to the first variant rather than
                // panicking on hand-built rows.
                sub_bird: r.sub_bird_enum().unwrap_or_default(),
                sub_activity: r.sub_activity_enum().unwrap_or_default(),
                duration_factor: r.duration_factor,
                relation: r.relation_enum().unwrap_or_default(),
                power_factor: r.power_factor,
                effect: r.effect_enum().unwrap_or_default(),
                rating: r.rating,
            });
            sub_cursor = sub_end;
        }
        periods.push(PanchaPakshiPeriod {
            start_jd_ut,
            end_jd_ut,
            day_night: parent.day_night,
            main_bird: parent.nak_bird_enum().unwrap_or_default(),
            main_activity: parent.nak_activity_enum().unwrap_or_default(),
            padu_pakshi: parent.padu_pakshi_enum().unwrap_or_default(),
            bharana_pakshi: parent.bharana_pakshi_enum().unwrap_or_default(),
            sub_periods,
        });
        // Python cursor: last sub-period end (:188-189), not the
        // nominal parent end.
        cursor = sub_cursor;
    }

    Ok(PanchaPakshiInfo {
        sunrise_jd_ut,
        sunset_jd_ut,
        weekday_index,
        paksha,
        birth_bird,
        day_length_hours,
        night_length_hours,
        periods,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::Ephemeris;

    const SUN_ID: u8 = 0;
    const MOON_ID: u8 = 1;

    /// Linear-motion stub anchored at the Delhi-1990 vector instant
    /// (same anchor as jyotish-panchanga's and jyotish-vratha's tests).
    struct LinearEphemeris {
        jd0: f64,
        sun0: f64,
        moon0: f64,
    }

    impl Ephemeris for LinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                SUN_ID => Ok(self.sun0 + 0.98564736 * (jd_ut - self.jd0)),
                MOON_ID => Ok(self.moon0 + 13.176358 * (jd_ut - self.jd0)),
                other => Err(format!("unexpected planet id {other}")),
            }
        }
    }

    const DELHI_JD0: f64 = 2447892.7944444446; // 1990-01-01 12:34 IST
    fn delhi_linear() -> LinearEphemeris {
        LinearEphemeris {
            jd0: DELHI_JD0,
            sun0: 256.889783,
            moon0: 306.782481,
        }
    }

    #[test]
    fn star_bird_table_known_answers() {
        // Verbatim table entries (pancha_pakshi_stars_birds_paksha,
        // 1-based bird indices): stars 1-5 (1,5), 6-11 (2,4),
        // 12-16 (3,3), 17-21 (4,2), 22-27 (5,1).
        let cases: [(u32, Paksha, PakshiBird); 10] = [
            (1, Paksha::Sukla, PakshiBird::Vulture),
            (1, Paksha::Krishna, PakshiBird::Peacock),
            (6, Paksha::Sukla, PakshiBird::Owl),
            (6, Paksha::Krishna, PakshiBird::Cock),
            (12, Paksha::Sukla, PakshiBird::Crow),
            (16, Paksha::Krishna, PakshiBird::Crow),
            (17, Paksha::Sukla, PakshiBird::Cock),
            (21, Paksha::Krishna, PakshiBird::Owl),
            (22, Paksha::Sukla, PakshiBird::Peacock),
            (27, Paksha::Krishna, PakshiBird::Vulture),
        ];
        for (star, paksha, want) in cases {
            assert_eq!(
                birth_bird_from_nakshathra(star, paksha),
                Some(want),
                "star {star} {paksha:?}"
            );
        }
        assert_eq!(birth_bird_from_nakshathra(0, Paksha::Sukla), None);
        assert_eq!(birth_bird_from_nakshathra(28, Paksha::Krishna), None);
        // Name lists verbatim (pancha_paksha.py:45-50).
        assert_eq!(
            PANCHA_PAKSHI_BIRDS,
            ["vulture", "owl", "crow", "cock", "peacock"]
        );
        assert_eq!(
            PANCHA_PAKSHI_ACTIVITIES,
            ["ruling", "eating", "walking", "sleeping", "dying"]
        );
        assert_eq!(PP_RELATIONS, ["enemy", "same", "friend"]);
        assert_eq!(
            PP_EFFECT,
            ["very_bad", "bad", "average", "good", "very_good"]
        );
        // Duration constants (pancha_paksha.py:59-60).
        assert_eq!(
            PANCHA_PAKSHI_DURATION_LIST_144THS[0].iter().sum::<u32>(),
            144
        );
        assert_eq!(
            PANCHA_PAKSHI_DURATION_LIST_144THS[1].iter().sum::<u32>(),
            144
        );
        assert!((PANCHA_PAKSHI_DURATION_LIST[0][0] - 48.0 / 144.0).abs() < 1e-15);
    }

    #[test]
    fn paksha_from_tithi_boundary() {
        assert_eq!(Paksha::from_tithi_index(1), Paksha::Sukla);
        assert_eq!(Paksha::from_tithi_index(15), Paksha::Sukla);
        assert_eq!(Paksha::from_tithi_index(16), Paksha::Krishna);
        assert_eq!(Paksha::from_tithi_index(30), Paksha::Krishna);
        assert_eq!(Paksha::Sukla.index(), 1);
        assert_eq!(Paksha::Krishna.index(), 2);
    }

    #[test]
    fn matching_rows_all_keys_50_and_df_groups_sum_to_one() {
        assert_eq!(PANCHA_PAKSHI_DB.len(), 3500);
        for bird in 1..=5u32 {
            for weekday in 1..=7u32 {
                for paksha_idx in 1..=2u32 {
                    let rows = get_matching_pancha_pakshi_data_from_db(bird, weekday, paksha_idx);
                    assert_eq!(
                        rows.len(),
                        50,
                        "bird {bird} weekday {weekday} paksha {paksha_idx}"
                    );
                    assert_eq!(rows.iter().filter(|r| r.day_night == 0).count(), 25);
                    assert_eq!(rows.iter().filter(|r| r.day_night == 1).count(), 25);
                    for group in rows.chunks(5) {
                        let s: f64 = group.iter().map(|r| r.duration_factor).sum();
                        assert!(
                            (s - 1.0).abs() < 2e-6,
                            "df group sum {s} for bird {bird} weekday {weekday} paksha {paksha_idx}"
                        );
                    }
                }
            }
        }
        // Zero (1-based) indices match nothing, as in Python (target -1).
        assert!(get_matching_pancha_pakshi_data_from_db(0, 1, 1).is_empty());
        assert!(get_matching_pancha_pakshi_data_from_db(1, 0, 1).is_empty());
        assert!(get_matching_pancha_pakshi_data_from_db(1, 1, 0).is_empty());
    }

    #[test]
    fn matching_rows_first_row_and_delhi_key_verbatim() {
        // First CSV data row, via key (bird 1, weekday 1, paksha 1).
        let rows = get_matching_pancha_pakshi_data_from_db(1, 1, 1);
        let r = rows[0];
        assert_eq!(
            (
                r.weekday,
                r.paksha,
                r.day_night,
                r.nak_bird,
                r.nak_activity,
                r.sub_bird,
                r.sub_activity,
                r.relation,
                r.effect,
                r.rating,
                r.padu_pakshi,
                r.bharana_pakshi
            ),
            (0, 0, 0, 0, 1, 0, 1, 1, 3, 6, 1, 0)
        );
        assert!((r.duration_factor - 0.208333333).abs() < 1e-12);
        assert!((r.power_factor - 0.64).abs() < 1e-12);
        // Delhi oracle key: peacock(5), weekday 2, paksha 1 — first
        // parent is day, main activity sleeping (db 3), padu crow (db 2),
        // bharana owl (db 1).
        let rows = get_matching_pancha_pakshi_data_from_db(5, 2, 1);
        assert_eq!(rows[0].day_night, 0);
        assert_eq!(rows[0].nak_activity_enum(), Some(PakshiActivity::Sleeping));
        assert_eq!(rows[0].padu_pakshi_enum(), Some(PakshiBird::Crow));
        assert_eq!(rows[0].bharana_pakshi_enum(), Some(PakshiBird::Owl));
    }

    #[test]
    fn construct_stub_delhi_daytime_structure() {
        let eph = delhi_linear();
        let info = construct_pancha_pakshi_information(
            &eph,
            DELHI_JD0,
            5.5,
            28.6139,
            77.209,
            PakshiBird::Peacock,
        )
        .unwrap();
        // 1990-01-01 12:34 IST: Monday (vaara 1 -> weekday_index 2),
        // tithi 5 (Sukla) under the linear stub.
        assert_eq!(info.weekday_index, 2);
        assert_eq!(info.paksha, Paksha::Sukla);
        assert_eq!(info.birth_bird, PakshiBird::Peacock);
        assert_eq!(info.periods.len(), 10);
        assert!(info.periods[..5].iter().all(|p| p.day_night == 0));
        assert!(info.periods[5..].iter().all(|p| p.day_night == 1));
        for p in &info.periods {
            assert_eq!(p.sub_periods.len(), 5);
            assert_eq!(p.main_bird, PakshiBird::Peacock);
            // Contiguity: subs chain exactly; parent start = first sub start.
            assert_eq!(p.start_jd_ut, p.sub_periods[0].start_jd_ut);
            for w in p.sub_periods.windows(2) {
                assert_eq!(w[0].end_jd_ut, w[1].start_jd_ut);
            }
        }
        // First period opens at the adjusted date's sunrise (same
        // panchanga-crate search), and the 5 day periods span the
        // day length up to the CSV df truncation (~1e-9 relative).
        let sunrise =
            jyotish_panchanga::sunrise_jd_ut(&eph, DELHI_JD0, 28.6139, 77.209, 5.5).unwrap();
        assert!((info.periods[0].start_jd_ut - sunrise).abs() < 1e-9);
        assert!((info.sunrise_jd_ut - sunrise).abs() < 1e-9);
        let day_span = info.periods[4].sub_periods[4].end_jd_ut - info.sunrise_jd_ut;
        assert!(
            (day_span * 24.0 - info.day_length_hours).abs() < 1e-4,
            "day span {} h vs day_length {} h",
            day_span * 24.0,
            info.day_length_hours
        );
        // Day + following night is only approximately 24 h (the next
        // sunrise shifts with declination; Python's own lengths sum
        // to 24.0046 h for the Delhi pre-sunrise case below).
        assert!((info.day_length_hours + info.night_length_hours - 24.0).abs() < 0.05);
    }

    #[test]
    fn construct_stub_pre_sunrise_uses_previous_vedic_day() {
        let eph = delhi_linear();
        // 1990-01-01 02:00 IST: before that date's sunrise, so
        // construct steps back one local day (to 1989-12-31 02:00)
        // and opens periods at that date's sunrise. Weekday/paksha
        // are still evaluated at the stepped-back *instant*
        // (pancha_paksha.py:127-128), which is itself pre-sunrise,
        // so its vedic vaara is Saturday (weekday_index 7) — oracle
        // verified: vaara(adjusted)=6 for this birth, while
        // vaara(original)=0 (Sunday).
        let jd_pre = DELHI_JD0 - (10.0 + 34.0 / 60.0) / 24.0;
        let info = construct_pancha_pakshi_information(
            &eph,
            jd_pre,
            5.5,
            28.6139,
            77.209,
            PakshiBird::Peacock,
        )
        .unwrap();
        assert_eq!(info.weekday_index, 7);
        let prev_sunrise =
            jyotish_panchanga::sunrise_jd_ut(&eph, jd_pre - 1.0, 28.6139, 77.209, 5.5).unwrap();
        assert!((info.sunrise_jd_ut - prev_sunrise).abs() < 1e-9);
        assert_eq!(info.periods[0].start_jd_ut, info.sunrise_jd_ut);
    }

    #[test]
    fn birth_derivations_stub_delhi() {
        let eph = delhi_linear();
        // Linear stub at the anchor: Moon 306.782481 -> nakshatra 24
        // (Shatabhisha), tithi 5 -> Sukla -> bird peacock (oracle:
        // Delhi birth_nak=24, paksha 1, bird peacock).
        assert_eq!(birth_nakshatra_at(&eph, DELHI_JD0).unwrap(), 24);
        assert_eq!(paksha_at(&eph, DELHI_JD0).unwrap(), Paksha::Sukla);
        assert_eq!(birth_bird_at(&eph, DELHI_JD0).unwrap(), PakshiBird::Peacock);
    }

    /// Real-ephemeris oracle comparison (opt-in): Delhi-1990 and
    /// Chennai-1996 (the pancha_paksha.py __main__ demo birth, Chennai
    /// 13.0878/80.2785) constructs vs read-only py -3.11 oracle calls
    /// (`pancha_paksha._get_birth_nakshathra/_get_paksha/
    /// _get_birth_bird_from_nakshathra` + the construct arithmetic on
    /// `drik.sunrise/day_length/night_length` + matching DB rows;
    /// profile Lahiri/Mean as in service.setup_profile):
    ///   Delhi: nak 24, paksha Sukla, bird peacock, weekday_index 2,
    ///     sunrise_ut 2447892.5751041668, day 10.216453157365322 h,
    ///     night 13.787751227617264 h.
    ///   Chennai: nak 15, paksha Krishna, bird crow, weekday_index 7,
    ///     sunrise_ut 2450424.5364814815, day 11.261448975652456 h,
    ///     night 12.747806377708912 h.
    /// Python uses Swiss Ephemeris internally (drik swe.rise_trans /
    /// sidereal_longitude), hence this test. Requires the PyJHora
    /// .se1 directory via env var, e.g.
    /// `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    /// Run with: `cargo test --manifest-path crates/jyotish-pancha-paksha/Cargo.toml -- --ignored --nocapture`
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_construct_matches_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path_checked(
            jyotish_ephem::AyanamsaMode::Lahiri,
            &ephe_dir,
        )
        .expect("JHORA_EPHE_DIR is set but is not an existing ephemeris directory");
        eph.planet_longitude_strict(DELHI_JD0, 0)
            .expect("strict Sun query must use Swiss .se1 files (Moshier fallback?)");

        struct RealSample {
            label: &'static str,
            jd_ut: f64,
            tz: f64,
            lat: f64,
            lon: f64,
            want_nak: u32,
            want_paksha: Paksha,
            want_bird: PakshiBird,
            want_wdi: u32,
            want_sunrise: f64,
            want_day_h: f64,
            want_night_h: f64,
            want_parents: [(f64, f64); 10],
        }
        let samples: [RealSample; 2] = [
            RealSample {
                label: "Delhi-1990",
                jd_ut: 2447892.7944444446,
                tz: 5.5,
                lat: 28.6139,
                lon: 77.209,
                want_nak: 24,
                want_paksha: Paksha::Sukla,
                want_bird: PakshiBird::Peacock,
                want_wdi: 2,
                want_sunrise: 2447892.5751041668,
                want_day_h: 10.216453157365322,
                want_night_h: 13.787751227617264,
                want_parents: [
                    (2447892.5751041668, 2447892.6602412765),
                    (2447892.660241277, 2447892.7453783867),
                    (2447892.745378387, 2447892.830515497),
                    (2447892.8305154974, 2447892.915652607),
                    (2447892.9156526076, 2447893.0007897173),
                    (2447893.000789718, 2447893.1156876446),
                    (2447893.1156876446, 2447893.2305855714),
                    (2447893.2305855714, 2447893.345483498),
                    (2447893.345483498, 2447893.460381425),
                    (2447893.460381425, 2447893.575279352),
                ],
            },
            RealSample {
                label: "Chennai-1996",
                jd_ut: 2450424.711111111,
                tz: 5.5,
                lat: 13.0878,
                lon: 80.2785,
                want_nak: 15,
                want_paksha: Paksha::Krishna,
                want_bird: PakshiBird::Crow,
                want_wdi: 7,
                want_sunrise: 2450424.5364814815,
                want_day_h: 11.261448975652456,
                want_night_h: 12.747806377708912,
                want_parents: [
                    (2450424.5364814815, 2450424.6303268895),
                    (2450424.63032689, 2450424.724172298),
                    (2450424.7241722983, 2450424.8180177063),
                    (2450424.8180177067, 2450424.9118631147),
                    (2450424.911863115, 2450425.005708523),
                    (2450425.0057085236, 2450425.1119402433),
                    (2450425.1119402433, 2450425.218171963),
                    (2450425.218171963, 2450425.3244036827),
                    (2450425.3244036827, 2450425.4306354024),
                    (2450425.4306354024, 2450425.536867122),
                ],
            },
        ];

        for sample in samples {
            let RealSample {
                label,
                jd_ut,
                tz,
                lat,
                lon,
                want_nak,
                want_paksha,
                want_bird,
                want_wdi,
                want_sunrise,
                want_day_h,
                want_night_h,
                want_parents,
            } = sample;
            assert_eq!(
                birth_nakshatra_at(&eph, jd_ut).unwrap(),
                want_nak,
                "{label} nak"
            );
            assert_eq!(
                paksha_at(&eph, jd_ut).unwrap(),
                want_paksha,
                "{label} paksha"
            );
            assert_eq!(
                birth_bird_at(&eph, jd_ut).unwrap(),
                want_bird,
                "{label} bird"
            );

            let info =
                construct_pancha_pakshi_information(&eph, jd_ut, tz, lat, lon, want_bird).unwrap();
            assert_eq!(info.weekday_index, want_wdi, "{label} weekday");
            assert_eq!(info.paksha, want_paksha, "{label} adj paksha");
            assert_eq!(info.periods.len(), 10, "{label} periods");
            let sunrise_diff_min = (info.sunrise_jd_ut - want_sunrise).abs() * 1440.0;
            let day_diff_min = (info.day_length_hours - want_day_h).abs() * 60.0;
            let night_diff_min = (info.night_length_hours - want_night_h).abs() * 60.0;
            eprintln!(
                "{label}: sunrise diff {sunrise_diff_min:.3} min, day-length diff {day_diff_min:.3} min, night-length diff {night_diff_min:.3} min"
            );
            assert!(
                (info.sunrise_jd_ut - want_sunrise).abs() <= 0.002,
                "{label} sunrise {} vs oracle {want_sunrise}",
                info.sunrise_jd_ut
            );
            assert!(
                (info.day_length_hours - want_day_h).abs() <= 0.05,
                "{label} day length {} vs oracle {want_day_h}",
                info.day_length_hours
            );
            assert!(
                (info.night_length_hours - want_night_h).abs() <= 0.05,
                "{label} night length {} vs oracle {want_night_h}",
                info.night_length_hours
            );
            let mut max_diff_min = 0.0_f64;
            for (p, (want_start, want_end)) in info.periods.iter().zip(want_parents.iter()) {
                assert_eq!(p.sub_periods.len(), 5, "{label} subs");
                for (got, want) in [(p.start_jd_ut, *want_start), (p.end_jd_ut, *want_end)] {
                    let diff_min = (got - want).abs() * 1440.0;
                    max_diff_min = max_diff_min.max(diff_min);
                    assert!(
                        (got - want).abs() <= 0.002,
                        "{label} boundary got {got} want {want} ({} min)",
                        diff_min
                    );
                }
            }
            eprintln!("{label}: max parent boundary diff {max_diff_min:.3} min");
        }
    }
}
