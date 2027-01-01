// SPDX-License-Identifier: AGPL-3.0-or-later
//! Festival / vratha observance listings — port of PyJHora
//! `jhora/panchanga/vratha.py`, reshaped around the panchanga crate's
//! instant-based API.
//!
//! Detached crate (empty `[workspace]` in its `Cargo.toml`): the parent
//! workspace integrates it later. Dependencies are path-only:
//! `jyotish-ephem` ([`Ephemeris`]) and `jyotish-panchanga`
//! ([`jyotish_panchanga::panchanga_at`] basics — tithi / yoga / vaara /
//! sunrise / sunset at an instant — plus
//! [`jyotish_panchanga::moonset_jd_ut`] and the Sun sign-entry searches
//! [`jyotish_panchanga::previous_sun_sign_entry_jd_ut`] /
//! [`jyotish_panchanga::next_sun_sign_entry_jd_ut`]). No astronomy is
//! duplicated here beyond Sun/Moon phase-boundary bisection for the
//! tithi/yoga window endpoints Python computes.
//!
//! # Service reachability (Python)
//!
//! `vratha` is **not reachable from the hosted service**: `app/service.py`
//! contains no `vratha` reference at all (its `panchanga_at`,
//! service.py:1153-1272+, calls `drik` limbs directly and has no
//! festival/vratha limb), `app/main.py` has no vratha endpoint, and
//! neither does `jhora/horoscope/main.py` / `horoscope/info.py`. The
//! only upstream consumer is the GUI resource aggregator
//! `jhora/panchanga/info.py:159` (`vratha.get_festivals_of_the_day` ->
//! "today's festivals"), which the internal porting inventory excludes (line 30: GUI
//! aggregator; `vratha.py` itself is TODO "port late, low priority",
//! line 32). This crate therefore ports the core calculation entry
//! points as data, unreachable from the hosted API.
//!
//! # Source map (Python -> Rust)
//!
//! * Rule tables `vratha.py:34-107` (tithi sets, `_manvaadhi_tithis`,
//!   `_ashtaka_tithis`, `_yugadhi_tithis`, `_vinayaka_chathurthi_tithis`,
//!   `_srartha_yogas`, `pradosham_sunset_offset`,
//!   `_mahalaya_paksha_days`, `_ekadhashi_list`) -> the `pub const`
//!   tables below, verbatim with line citations.
//! * `tithi_dates` (171-215) tag construction (`Paksha / Tithi [/ suffix]`,
//!   :196-198) -> [`base_tag`]; the tithi-index rules behind
//!   `amavasya_dates`/`pournami_dates`/`sashti_dates`/
//!   `sankatahara_chathurthi_dates`/`shivarathri_dates`/
//!   `ekadhashi_dates` (63-68), `sathyanarayana_puja_dates` (496-498,
//!   tithi 15 + description), `durgashtami_dates` (499-501, tithi 8),
//!   `kaalashtami_dates` (502-504, tithi 23) -> the simple-tithi rules
//!   in [`vrathas_for_date`].
//! * `pradosham_dates` (154-170: tithis 13/28, sunset ∓1.5 h at :164-165,
//!   weekday-name tag at :166) -> the pradosham rule.
//! * `chandra_dharshan_dates` (547-559, tithi 1, sunset/moonset) and
//!   `moondraam_pirai_dates` (560-572, tithi 3) -> the crescent rules.
//! * `_ashtaka_manvaadhi_dates` (109-134) + `search` tithi/Tamil-month
//!   filtering (368-474, esp. :449-466) -> the Tamil-month-combined
//!   rules (vinayaka / manvaadhi / ashtaka / yugadhi).
//! * `yoga_dates` (248-274) with `_srartha_yogas = [17, 27]` (61) ->
//!   the `srartha` yoga rule (`yoga_dates(..., tag_y='srartha')` via
//!   `srartha_dates`, :532).
//! * `mahalaya_paksha_dates` (505-521: Purattasi amavasya, then walk
//!   back ≤16 days, stopping at the pournami day) -> the mahalaya rule.
//! * `sankranti_dates` (475-495: `drik.next_sankranti_date`, tag
//!   `RAASI_LIST[sign] + ' Sankranti'` at :490) -> the sankranti rule,
//!   via the panchanga crate's sign-entry searches (ports of
//!   `drik.next/previous_sankranti_date_from_jd`).
//! * CSV festival listings `get_festivals_of_the_day` (688-717) +
//!   `_get_criteria_for_the_day` (655-675) + `get_festivals_between_the_dates`
//!   (676-687) over `drik.vedic_date` (drik.py:1119-1183) and
//!   `drik.solar_month_date` (drik.py:4844-4916) -> [`festivals_for_date`]
//!   / [`festivals_between_dates`] / [`festivals_for_context`], over the
//!   embedded copy `data/hindu_festivals.csv` (all 15 source columns
//!   preserved verbatim; 337 rows, 100,735 bytes; generator
//!   `data/gen_festival_data.py`,
//!   provenance there). The 18 `calendar_type=3` Hijri/Umm-al-Qura
//!   rows are intentionally not embedded: PyJHora's converter depends on
//!   the external `hijridate`/`pyIslam` packages, which this Rust engine
//!   deliberately does not bundle. See the CSV section below for the
//!   oracle failure diagnosis.
//! * `get_festival` (719-747, single-value variant) is subsumed by
//!   [`festivals_for_context`] matching with a fabricated context.
//! * `special_vratha_map` (70-89) is the dispatch table over the above;
//!   [`vrathas_for_date`] evaluates all of its rule families for one
//!   instant instead. `srartha_dates` (522-546) is the union of
//!   amavasya + sankranti + mahalaya + yoga[17,27] + manvaadhi +
//!   ashtaka + yugadhi entries (returned un-renamed), so no separate
//!   composite rule is emitted — its components appear under their own
//!   names, except the yoga entries which carry the `Srartha` tag.
//!
//! # Semantics adaptation (instant vs Python range searches)
//!
//! Python's `*_dates` entries are *range searches*: `tithi_dates`
//! samples the tithi once per day at a fixed time of day derived from
//! the start date's sunrise (vratha.py:173-183) and assigns each hit
//! that sample's calendar date. [`vrathas_for_date`] instead takes one
//! instant `jd_ut` and returns the observances whose criteria hold
//! **at that instant** (tithi/yoga/vaara from
//! [`jyotish_panchanga::panchanga_at`]). Sampling it densely over a
//! range recovers the same name set as the Python range searches;
//! assigning a *single calendar date* can differ by a day when a tithi
//! starts/ends between samples (Delhi Jan-1990 pournami: Python
//! `pournami_dates` reports Jan 10, the tithi first holds at local noon
//! on Jan 11). Tamil month follows the oracle's default
//! `FLEXIBLE_METHOD` (`const.py:1332`): the sidereal Sun sign at the
//! local date's sunset, 1-based (`drik.py:2324-2328`), falling back to
//! the sign at `jd_ut` when there is no sunset that date.
//!
//! Window endpoints: Python's tithi start/end are `drik`'s
//! inverse-Lagrange local hours relative to the sample day's sunrise
//! (they can cumulate past 24/48 h, e.g. the Jan-1990 ekadhashi ends
//! 43.9/46.9). Here they are the exact elongation/yoga-sum segment
//! crossings (bisection on ephemeris longitudes) expressed as local
//! hours relative to local midnight of `jd_ut`'s local date (may be
//! < 0 or > 24). Indices, names and tags are the parity target;
//! endpoint values differ from the oracle's Lagrange arithmetic. The
//! pradosham start/end instead mirror vratha.py:164-165 verbatim,
//! including its timezone double-add (Python's `sunset(...)[2]` is a
//! wall-clock-as-UT JD, drik.py:594-596, to which `+ tz` is then
//! added); [`VrathaObservance::sunset_local_hours`] carries the
//! corrected local sunset hour for pradosham/chandra consumers.
//!
//! # Omitted (documented)
//!
//! * **CSV festival listings are ported** ([`festivals_for_date`]),
//!   with this oracle-failure diagnosis (verified read-only): the
//!   ephemeris path was already correct. `vedic_date(calendar_type=0)`
//!   calls `samvatsara()` for a year value the matcher never uses
//!   (drik.py:1147); `samvatsara` -> `_previous_sankranti_date_new`
//!   -> `utils._convert_to_tamil_date_and_time`, whose line 783
//!   assigns `sunset_jd = sunset(jd, place)[0] - tz/24` — float
//!   *hours* (~17.3) used as a JD — so the nested `sunset()` call
//!   lands at JD ≈ 17 (year −4713) and Swiss Ephemeris requests the
//!   absent `seplm48.se1`. That kills the whole
//!   `get_festivals_of_the_day` call (criteria are built for all
//!   calendar types first, vratha.py:692). This port skips the
//!   unused samvatsara year and computes solar dates via
//!   `solar_month_date`'s intended algorithm. Oracle values were
//!   recorded with an in-process shim for that call site only.
//!   `search`'s all-`None` CSV branch (:383-392) routes through the
//!   same listings.
//! * `nakshathra_dates` (216-247) **is ported** ([`nakshatra_dates`]):
//!   dead through `special_vratha_dates` dispatch (no `nakshathra`
//!   key in `special_vratha_map` :70-89; the :150-151 branch is
//!   unreachable) but live via `search(nakshathra_index=...)`
//!   (vratha.py:404).
//! * `conjunctions` (302-323) **is ported** ([`conjunctions`], planets
//!   Mars..Saturn pairs / same-sign pairs); only caller is the module
//!   `__main__` demo (:843). `_get_conjunction_time*` (324-367) are
//!   debug timing probes (print + Lagrange offset, no caller) — not
//!   ported.
//! * `_sankalpa_mantra` (573-601) **is ported** ([`sankalpa_mantra`],
//!   structured substitutions + verbatim template): Python raises
//!   `NameError` at :586 (undefined `place`) and would then raise
//!   `TypeError` (samvatsara duplicate `zodiac`); the port computes
//!   the intended fields. Only caller is the `__main__` demo (:801).
//! * `tithi_pravesha` (602-641) **is ported** ([`tithi_pravesha`]):
//!   reachable upstream via `charts` annual-progression
//!   (pravesha_type 2, charts.py:113/:1718), not exposed by the
//!   hosted service.
//! * `vratha.sankranti_dates`' 28-day stepping (`_sankranthi_increment_days`,
//!   :62, :484-494) and its `next_sankranti_date` (sunset-loop) path:
//!   superseded here by the panchanga crate's exact sign-entry search;
//!   note the Python range fn currently *errors* in the oracle
//!   environment (`seplm48.se1`), while `next_sankranti_date_from_jd`
//!   works (Delhi: 1990-01-14, Capricorn).
//!
//! Calculation data only: observance listings, not ritual authority.

use jyotish_ephem::Ephemeris;
use jyotish_panchanga::Panchanga;

// ---------------------------------------------------------------------
// Rule tables (vratha.py:34-107), verbatim
// ---------------------------------------------------------------------

/// Sukla (Shukla) Ashtami tithi index (vratha.py:34). Used by
/// `durgashtami_dates` via `search(tithi_index=_sukla_ashtami)` (:500).
pub const SUKLA_ASHTAMI_TITHI: u32 = 8;
/// Krishna Ashtami tithi index (vratha.py:35). Used by
/// `kaalashtami_dates` (:503).
pub const KRISHNA_ASHTAMI_TITHI: u32 = 23;
/// Purattasi (Tamil month 6) index (vratha.py:36), used by
/// `mahalaya_paksha_dates` (:507).
pub const PURATTASI_TAMIL_MONTH: u32 = 6;
/// Chandra darshan tithis (vratha.py:37).
pub const CHANDRA_DARSHAN_TITHIS: [u32; 1] = [1];
/// Third-crescent (moondraam pirai) tithis (vratha.py:38).
pub const THIRD_CRESCENT_TITHIS: [u32; 1] = [3];
/// Amavasya tithis (vratha.py:39).
pub const AMAVASYA_TITHIS: [u32; 1] = [30];
/// Pournami tithis (vratha.py:40); also Sathyanarayana Puja (:497).
pub const POURNAMI_TITHIS: [u32; 1] = [15];
/// Sashti tithis (vratha.py:41).
pub const SASHTI_TITHIS: [u32; 1] = [6];
/// Sankatahara Chathurthi tithis (vratha.py:42).
pub const SANKATAHARA_CHATHURTHI_TITHIS: [u32; 1] = [19];
/// Shivarathri tithis (vratha.py:46).
pub const SHIVARATHRI_TITHIS: [u32; 1] = [29];
/// Pradosham tithis (vratha.py:48).
pub const PRADOSHAM_TITHIS: [u32; 2] = [13, 28];
/// Ekadhashi tithis (vratha.py:53; Python spelling `thithi` kept in
/// the citation).
pub const EKADHASHI_TITHIS: [u32; 2] = [11, 26];
/// Ekadhashi name list (vratha.py:54-56). Dead in Python: defined but
/// never referenced again in the module (`ekadhashi_dates` tags come
/// from the `ekadhashi_str` resource instead). Ported verbatim.
pub const EKADHASHI_NAMES: [&str; 23] = [
    "varuthini",
    "mohini",
    "apara",
    "nirjala",
    "yogini",
    "devshayani",
    "kamika",
    "shravan_puthraada",
    "parivarthini",
    "aja",
    "indhra",
    "paapankusha",
    "raama",
    "devathuna",
    "uthapanna",
    "mokshadha",
    "saphala",
    "pausha_puthraada",
    "sathilla",
    "jaya",
    "vijaya",
    "kaamadha",
    "paapamochani",
];
/// Mahalaya Paksha length in days (vratha.py:59; the start pair
/// `_mahalaya_paksha_start = (15, 6)` at :57 is likewise unused —
/// `mahalaya_paksha_dates` searches amavasya + month 6 directly).
pub const MAHALAYA_PAKSHA_DAYS: usize = 17;
/// Pradosham window offsets from sunset, hours (vratha.py:60).
pub const PRADOSHAM_SUNSET_OFFSET: (f64, f64) = (-1.5, 1.5);
/// Srartha yoga indices (vratha.py:61): Vyatipata (17), Vaidhrithi (27).
pub const SRARTHA_YOGAS: [u32; 2] = [17, 27];
/// Sankranti search stepping, days (vratha.py:62; see module docs on
/// why the range fn's stepping is not reproduced).
pub const SANKRANTI_INCREMENT_DAYS: f64 = 28.0;
/// Vinayaka Chathurthi (tithi, Tamil month) pairs (vratha.py:90).
pub const VINAYAKA_CHATHURTHI_TITHIS: [(&str, (u32, u32)); 1] = [("vinayaka_chathurthi", (4, 5))];
/// Manvaadhi (tithi, Tamil month) pairs (vratha.py:92-97), keys verbatim.
pub const MANVAADHI_TITHIS: [(&str, (u32, u32)); 14] = [
    ("swayambhuva_manvadhi", (3, 1)),
    ("swarochisha_manvadhi", (15, 1)),
    ("uttama_manvadhi", (15, 8)),
    ("tamasa_manvadhi", (12, 8)),
    ("raivata_manvadhi", (10, 4)),
    ("chakshusha_manvadhi", (15, 4)),
    ("vaivaswata_manvadhi", (15, 3)),
    ("savarni_manvadhi", (15, 12)),
    ("daksha_savarni_manvadhi", (9, 7)),
    ("brahma_savarni_manvadhi", (7, 11)),
    ("dharma_savarni_manvadhi", (11, 10)),
    ("rudra_savarni_manvadhi", (3, 6)),
    ("daiva_savarni_manvadhi", (30, 5)),
    ("indra_savarni_manvadhi", (23, 5)),
];
/// Ashtaka-family (tithi, Tamil month) pairs (vratha.py:99-101), keys
/// verbatim.
pub const ASHTAKA_TITHIS: [(&str, &[(u32, u32)]); 3] = [
    (
        "purvedyu",
        &[(22, 6), (22, 9), (22, 10), (22, 11), (22, 12)],
    ),
    ("ashtaka", &[(23, 6), (23, 9), (23, 10), (23, 11), (23, 12)]),
    (
        "anuvashtaka",
        &[(24, 6), (24, 9), (24, 10), (24, 11), (24, 12)],
    ),
];
/// Yugaadhi (tithi, Tamil month) pairs (vratha.py:103), keys verbatim.
pub const YUGADHI_TITHIS: [(&str, (u32, u32)); 4] = [
    ("dwapara_yuga", (30, 11)),
    ("tretha_yuga", (3, 2)),
    ("kali_yuga", (28, 6)),
    ("sathya_yuga", (9, 8)),
];

// ---------------------------------------------------------------------
// English resource strings (runtime lists, language 'en')
// ---------------------------------------------------------------------

/// `utils.TITHI_LIST` (en: `jhora/lang/list_values_en.txt:10`),
/// index 0 = tithi 1. Note the runtime list differs from
/// `msg_strings_en.txt:358` at index 4 (`Chathurthi`, not `Sathurthi`);
/// the values here are the runtime ones recorded from the oracle run.
pub const TITHI_LIST_EN: [&str; 30] = [
    "Prathamai",
    "Thuthiyai",
    "Thiruthiyai",
    "Chathurthi",
    "Panchami",
    "Shasti",
    "Sapthami",
    "Astami",
    "Navami",
    "Dhasami",
    "Egadhasi",
    "Dhuvadhasi",
    "Thirayodasi",
    "Sathuradasi",
    "Pournami",
    "Pirathamai",
    "Thuthiyai",
    "Thiruthiyai",
    "Chathurthi",
    "Panchami",
    "Shasti",
    "Sapthami",
    "Ashtami",
    "Navami",
    "Dhasami",
    "Egadhasi",
    "Dhuvadhasi",
    "Thirayodasi",
    "Sathuradasi",
    "Amavasai",
];
/// `utils.PAKSHA_LIST` (en: `list_values_en.txt:16`). The `Sukla`
/// spelling is the oracle's (the panchanga crate's service spelling
/// is `Shukla`); vratha tags use this form.
pub const PAKSHA_LIST_EN: [&str; 2] = ["Sukla Paksha", "Krishna Paksha"];
/// Tamil solar month names (en: `list_values_en.txt:20`, `MONTH_LIST`),
/// index 0 = month 1 (Chithirai).
pub const TAMIL_MONTH_NAMES_EN: [&str; 12] = [
    "Chithirai",
    "Vaikaasi",
    "Aani",
    "Aadi",
    "Aavani",
    "Purattaasi",
    "Aippasi",
    "Kaarthigai",
    "Maargazhi",
    "Thai",
    "Maasi",
    "Panguni",
];
/// `PRADOSHA_LIST` (en: `jhora/lang/msg_strings_en.txt:435`), index
/// 0 = Sunday .. 6 = Saturday (Python `vaara` order).
pub const PRADOSHA_LIST_EN: [&str; 7] =
    ["Ravi", "Soma", "Bhauma", "Budha", "Guru", "Shukra", "Shani"];
/// `utils.YOGAM_LIST` (en: `list_values_en.txt:18`).
pub const YOGAM_LIST_EN: [&str; 27] = [
    "Vishkambha",
    "Priti",
    "Ayushman",
    "Soubhagya",
    "Sobhana",
    "Atiganda",
    "Sukarma",
    "Dhrithi",
    "Soola",
    "Ganda",
    "Vriddhi",
    "Dhruva",
    "Vyaghata",
    "Harshana",
    "Vajra",
    "Siddhi",
    "Vyatipata",
    "Vriyana",
    "Parigha",
    "Siva",
    "Siddha",
    "Sadhya",
    "Subha",
    "Sukla",
    "Brahma",
    "Indra",
    "Vaidhrithi",
];
/// Raasi names for the sankranti tag (en: `list_values_en.txt:4`
/// `RAASI_LIST` names). Python's tag also carries the sign glyph
/// prefix from `utils.RAASI_LIST`, reproduced by [`RAASI_GLYPHS_EN`].
pub const RAASI_NAMES_EN: [&str; 12] = [
    "Aries",
    "Taurus",
    "Gemini",
    "Cancer",
    "Leo",
    "Virgo",
    "Libra",
    "Scorpio",
    "Sagittarius",
    "Capricorn",
    "Aquarius",
    "Pisces",
];

/// Sign glyph prefixes in PyJHora `utils.RAASI_LIST` order
/// (`const.py`/`list_values_en.txt`), including U+FE0E text variation
/// selectors on signs 1..11 but not Aries (matching the oracle list
/// byte-for-byte).
pub const RAASI_GLYPHS_EN: [&str; 12] = [
    "\u{2648}",
    "\u{2649}\u{fe0e}",
    "\u{264a}\u{fe0e}",
    "\u{264b}\u{fe0e}",
    "\u{264c}\u{fe0e}",
    "\u{264d}\u{fe0e}",
    "\u{264e}\u{fe0e}",
    "\u{264f}\u{fe0e}",
    "\u{2650}\u{fe0e}",
    "\u{2651}\u{fe0e}",
    "\u{2652}\u{fe0e}",
    "\u{2653}\u{fe0e}",
];

/// English `*_str` resource for a Tamil-combined rule key
/// (`msg_strings_en.txt:427,1083-1103`): the `search` description.
/// Unknown keys fall back to the key itself.
fn rule_description(key: &'static str) -> &'static str {
    match key {
        "vinayaka_chathurthi" => "Vinayaka Chathurthi",
        "swayambhuva_manvadhi" => "Swayambhuva Manvadhi",
        "swarochisha_manvadhi" => "Swarochisha Manvadhi",
        "uttama_manvadhi" => "Uttama Manvadhi",
        "tamasa_manvadhi" => "Tamasa Manvadhi",
        "raivata_manvadhi" => "Raivata Manvadhi",
        "chakshusha_manvadhi" => "Chakshusha Manvadhi",
        "vaivaswata_manvadhi" => "Vaivaswata Manvadhi",
        "savarni_manvadhi" => "Savarni Manvadhi",
        "daksha_savarni_manvadhi" => "Daksha Savarni Manvadhi",
        "brahma_savarni_manvadhi" => "Brahma Savarni Manvadhi",
        "dharma_savarni_manvadhi" => "Dharma Savarni Manvadhi",
        "rudra_savarni_manvadhi" => "Rudra Savarni Manvadhi",
        "daiva_savarni_manvadhi" => "Daiva Savarni Manvadhi",
        "indra_savarni_manvadhi" => "Indra Savarni Manvadhi",
        "purvedyu" => "Purvedyu",
        "ashtaka" => "Ashtaka",
        "anuvashtaka" => "Anuvashtaka",
        "dwapara_yuga" => "Dwapara Yuga",
        "tretha_yuga" => "Tretha Yuga",
        "kali_yuga" => "Kali Yuga",
        "sathya_yuga" => "Sathya Yuga",
        other => other,
    }
}

// ---------------------------------------------------------------------
// Observance record
// ---------------------------------------------------------------------

/// One vratha observance holding at the queried instant, mirroring a
/// Python `(date, start, end, tag)` tuple from the `*_dates` entries
/// (some Python tuples omit start, yoga/sankranti, hence `Option`s).
#[derive(Debug, Clone, PartialEq)]
pub struct VrathaObservance {
    /// Machine key: a `special_vratha_map` key (`vratha.py:70-89`) for
    /// the simple/pradosham/crescent rules, or the sub-key of the
    /// Tamil-combined tables (`purvedyu`, `swayambhuva_manvadhi`,
    /// `kali_yuga`, ...). The yoga rule that `srartha_dates` sources
    /// from `yoga_dates(..., _srartha_yogas)` is named `srartha`.
    pub name: &'static str,
    /// Python-computed tag (English resources; see [`base_tag`] and
    /// the per-rule constructions in [`vrathas_for_date`]).
    pub tag: String,
    /// Local Gregorian `(year, month, day)` of the queried instant.
    pub date: (i64, u32, u32),
    /// Tithi index 1..=30 at the instant, for tithi-based rules.
    pub tithi_index: Option<u32>,
    /// `"Sukla Paksha"` / `"Krishna Paksha"` (Python spelling) for
    /// tithi-based rules.
    pub paksha: Option<&'static str>,
    /// Vedic weekday 0 = Sunday .. 6 = Saturday at the instant
    /// (from [`jyotish_panchanga::panchanga_at`]); always populated.
    pub vaara: u32,
    /// Yoga index 1..=27, for the `srartha` yoga rule.
    pub yoga_index: Option<u32>,
    /// Tamil solar month 1..=12 (sunset-based; see module docs), for
    /// Tamil-combined rules and mahalaya.
    pub tamil_month: Option<u32>,
    /// Window start as local float hours relative to local midnight
    /// of [`VrathaObservance::date`] (may be < 0 or > 24). For
    /// pradosham this is Python's vratha.py:164 arithmetic verbatim
    /// (see module docs), not the corrected local time.
    pub start_local_hours: Option<f64>,
    /// Window end, same convention as `start_local_hours`. For
    /// chandra-darshan/moondraam-pirai this is the local moonset hour.
    pub end_local_hours: Option<f64>,
    /// Corrected local sunset hour relative to local midnight
    /// (pradosham and crescent rules; `None` when no sunset exists
    /// that date / the ephemeris search fails).
    pub sunset_local_hours: Option<f64>,
}

// ---------------------------------------------------------------------
// Small date / phase helpers
// ---------------------------------------------------------------------

/// Proleptic-Gregorian `(year, month, day)` of a local JD (local days
/// start at JD fraction .5), via the civil-from-days algorithm.
/// (Same algorithm as the panchanga crate's private helper.)
fn gregorian_ymd_from_jd_local(jd_local: f64) -> (i64, u32, u32) {
    let days = (jd_local + 0.5).floor() as i64 - 2_440_588;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Local JD (fraction .5 at local midnight) of a civil date.
fn jd_local_from_ymd(y: i64, m: u32, d: u32) -> f64 {
    if (1..=9999).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return jyotish_panchanga::civil_day_number(y as u64, m as u64, d as u64) as f64
            + 1_721_120.0
            - 0.5;
    }
    let y_in = y;
    let y = if m <= 2 { y_in - 1 } else { y_in };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m as i64 - 3 } else { m as i64 + 9 };
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    days as f64 + 2440588.0 - 0.5
}

/// UT JD of local midnight of the local date containing `jd_ut`.
fn local_midnight_jd_ut(jd_ut: f64, tz_hours: f64) -> f64 {
    let jd_local = jd_ut + tz_hours / 24.0;
    (jd_local + 0.5).floor() - 0.5 - tz_hours / 24.0
}

/// Local float hours of `jd_ut` relative to that local midnight
/// (may be < 0 or > 24 for instants on adjacent dates).
fn local_hours(jd_ut: f64, midnight_ut: f64) -> f64 {
    (jd_ut - midnight_ut) * 24.0
}

/// `vratha.py:196-198` tag core: `Paksha / TithiName`, plus
/// ` / <suffix>` when `<suffix>` is not already in the tag. A `None`
/// suffix is the no-`tag_t` form (`pradosham_dates` :158).
fn base_tag(tithi_index: u32, suffix: Option<&str>) -> String {
    let paksha = if tithi_index <= 15 {
        PAKSHA_LIST_EN[0]
    } else {
        PAKSHA_LIST_EN[1]
    };
    let name = TITHI_LIST_EN[((tithi_index.max(1) - 1) % 30) as usize];
    let mut tag = format!("{paksha} / {name}");
    if let Some(s) = suffix {
        let with_sep = format!(" / {s}");
        if !tag.contains(&with_sep) {
            tag.push_str(&with_sep);
        }
    }
    tag
}

/// Bring a 0..360 phase to the equivalent value nearest `reference`.
fn unwrap_near(value: f64, reference: f64) -> f64 {
    value
        + 360.0 * ((reference - value) / 360.0).floor()
        + if (value + 360.0 * ((reference - value) / 360.0).floor() - reference).abs() > 180.0 {
            360.0
        } else {
            0.0
        }
}

/// First crossing of `boundary` (a 0..360 phase value) when scanning
/// from `jd0` in `direction` (+1/-1), sampling every 0.25 d and
/// bisecting the bracket. `None` when no crossing is bracketed within
/// `max_days` or the ephemeris fails mid-scan (window endpoints are
/// best-effort reason fields, never fatal).
fn phase_crossing<F: Fn(f64) -> Result<f64, String>>(
    phase: &F,
    jd0: f64,
    direction: f64,
    boundary: f64,
    max_days: f64,
) -> Option<f64> {
    let step = 0.25;
    let mut prev_jd = jd0;
    let mut prev = phase(jd0).ok()?;
    let steps = (max_days / step).ceil() as usize;
    for i in 1..=steps {
        let jd = jd0 + direction * (i as f64) * step;
        let raw = phase(jd).ok()?;
        let cur = unwrap_near(raw, prev);
        // Boundary (mod 360) strictly ahead of prev in travel direction.
        let mut target = boundary + 360.0 * ((prev - boundary) / 360.0).round();
        if direction > 0.0 {
            while target <= prev {
                target += 360.0;
            }
        } else {
            while target >= prev {
                target -= 360.0;
            }
        }
        let crossed = if direction > 0.0 {
            prev < target && target <= cur
        } else {
            cur <= target && target < prev
        };
        if crossed {
            // Bisect between prev_jd (phase `prev`) and jd.
            let (mut lo, mut hi) = (prev_jd, jd);
            let mut lo_phase = phase(lo).ok()?;
            lo_phase = unwrap_near(lo_phase, prev);
            for _ in 0..80 {
                if (hi - lo).abs() < 1e-9 {
                    break;
                }
                let mid = 0.5 * (lo + hi);
                let mid_phase = unwrap_near(phase(mid).ok()?, lo_phase);
                let mid_before = if direction > 0.0 {
                    mid_phase < target
                } else {
                    mid_phase > target
                };
                if mid_before {
                    lo = mid;
                    lo_phase = mid_phase;
                } else {
                    hi = mid;
                }
            }
            return Some(0.5 * (lo + hi));
        }
        prev_jd = jd;
        prev = cur;
    }
    None
}

/// Elongation `(moon - sun) mod 360` at `jd_ut`.
fn elongation_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    let (sun, moon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
    Ok((moon - sun).rem_euclid(360.0))
}

/// Sun+Moon sum `(sun + moon) mod 360` at `jd_ut` (yoga phase).
fn yoga_phase_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<f64, String> {
    let (sun, moon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
    Ok((sun + moon).rem_euclid(360.0))
}

/// Tithi segment window (start, end UT JDs) around `jd_ut` for the
/// given 1..=30 tithi index, by elongation crossing. Each end is
/// `None` when unbracketed (e.g. a fixed-longitude stub ephemeris).
fn tithi_window<E: Ephemeris>(eph: &E, jd_ut: f64, tithi_index: u32) -> (Option<f64>, Option<f64>) {
    let elong = |jd: f64| elongation_at(eph, jd);
    let seg_start = (((tithi_index.max(1) - 1) * 12) % 360) as f64;
    let seg_end = ((tithi_index.max(1) * 12) % 360) as f64;
    (
        phase_crossing(&elong, jd_ut, -1.0, seg_start, 2.5),
        phase_crossing(&elong, jd_ut, 1.0, seg_end, 2.5),
    )
}

/// End of the current yoga segment (UT JD) around `jd_ut`.
fn yoga_end<E: Ephemeris>(eph: &E, jd_ut: f64, yoga_index: u32) -> Option<f64> {
    let sum = |jd: f64| yoga_phase_at(eph, jd);
    let seg_end = (yoga_index.max(1) as f64 * (360.0 / 27.0)) % 360.0;
    phase_crossing(&sum, jd_ut, 1.0, seg_end, 2.5)
}

/// Tamil solar month (1..=12) for the local date containing the
/// instant whose basics are `basics`: sidereal Sun sign at that
/// date's sunset (the oracle's default FLEXIBLE_METHOD,
/// drik.py:2324-2328), else the Sun sign at the instant
/// (`sun_lon_at_jd`).
fn tamil_month_at<E: Ephemeris>(eph: &E, basics: &Panchanga, sun_lon_at_jd: f64) -> u32 {
    let sun_lon = if basics.sunset_jd_ut.is_finite() {
        jyotish_panchanga::sun_moon_longitudes(eph, basics.sunset_jd_ut)
            .map(|(s, _)| s)
            .unwrap_or(sun_lon_at_jd)
    } else {
        sun_lon_at_jd
    };
    ((sun_lon.rem_euclid(360.0) / 30.0).floor() as u32 % 12) + 1
}

/// Mahalaya Paksha membership (vratha.py:505-521), adapted to instant
/// sampling: some day `A` within the next 16 days (same time of day as
/// `jd_ut`) is a Purattasi amavasya (tithi 30, Tamil month 6), and no
/// pournami day lies strictly between `jd_ut`'s day and `A` (Python
/// walks back from `A` and stops, inclusively, at the pournami day).
/// Gated to Sun signs Leo/Virgo, outside which `A` is unreachable
/// within 16 days.
fn in_mahalaya_paksha<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    sun_sign_at_jd: u32,
) -> bool {
    if sun_sign_at_jd != 4 && sun_sign_at_jd != 5 {
        return false;
    }
    // Sample tithi from direct Sun/Moon longitudes and the Tamil month
    // from the sunset Sun sign (falling back to the instant Sun sign when
    // no sunset exists), avoiding repeated full panchanga reports.
    let sample = |offset: f64| -> Option<(u32, u32, bool)> {
        let jd = jd_ut + offset;
        let (sun, moon) = jyotish_panchanga::sun_moon_longitudes(eph, jd).ok()?;
        let tithi = jyotish_panchanga::tithi_index(sun, moon);
        // Python `cur_tithi[3] == Purnima` stops the Paksha walk if the
        // next tithi (reached before the next local midnight) is 15.
        let next_is_purnima = {
            let next_tithi = tithi % 30 + 1;
            let (_, end) = tithi_window(eph, jd, tithi);
            let next_midnight = local_midnight_jd_ut(jd, tz_hours) + 1.0;
            next_tithi == POURNAMI_TITHIS[0]
                && end.is_some_and(|e| e > jd && e < next_midnight)
        };
        let sun_lon_month = match jyotish_panchanga::sunset_jd_ut(
            eph, jd, lat_deg, lon_deg, tz_hours,
        ) {
            Ok(sunset) => jyotish_panchanga::sun_moon_longitudes(eph, sunset)
                .map(|(s, _)| s)
                .unwrap_or(sun),
            Err(_) => sun,
        };
        let tamil_month = ((sun_lon_month.rem_euclid(360.0) / 30.0).floor() as u32 % 12) + 1;
        Some((tithi, tamil_month, next_is_purnima))
    };
    let mut samples: Vec<Option<(u32, u32, bool)>> = Vec::with_capacity(MAHALAYA_PAKSHA_DAYS);
    for o in 0..MAHALAYA_PAKSHA_DAYS {
        let s = sample(o as f64);
        samples.push(s);
        let Some((tithi_o, tamil_o, _)) = s else {
            continue;
        };
        if tithi_o == AMAVASYA_TITHIS[0] && tamil_o == PURATTASI_TAMIL_MONTH {
            for cand in samples.iter().take(o).skip(1).flatten() {
                if cand.0 == POURNAMI_TITHIS[0] || cand.2 {
                    return false;
                }
            }
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------
// Main entry
// ---------------------------------------------------------------------

/// Vratha observances holding at instant `jd_ut` (UT JD) for an
/// observer at `lat_deg`/`lon_deg` (east positive) with timezone
/// offset `tz_hours`, using an ephemeris returning sidereal
/// longitudes (Sun/Moon only are consulted, via the panchanga crate).
///
/// Adapts the Python range-search entries (`*_dates`, `search`,
/// `special_vratha_dates`) to a single instant — see the module docs
/// for the sampling adaptation and endpoint conventions. Emission
/// order is rule-table order: simple tithi rules, pradosham,
/// crescents, Tamil-combined rules, mahalaya, srartha yoga,
/// sankranti. Errors only when the underlying panchanga basics fail
/// (non-finite arguments / ephemeris failure); per-rule reason fields
/// degrade to `None` when their searches find nothing (polar dates,
/// fixed-longitude stub ephemerides).
pub fn vrathas_for_date<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<Vec<VrathaObservance>, String> {
    let basics = jyotish_panchanga::panchanga_at(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let (sun_lon, _moon_lon) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
    let tithi = basics.tithi_index;
    let vaara = basics.vaara;
    let date = gregorian_ymd_from_jd_local(jd_ut + tz_hours / 24.0);
    let midnight_ut = local_midnight_jd_ut(jd_ut, tz_hours);
    let paksha: &'static str = if tithi <= 15 {
        PAKSHA_LIST_EN[0]
    } else {
        PAKSHA_LIST_EN[1]
    };
    let sun_sign = ((sun_lon.rem_euclid(360.0) / 30.0).floor() as u32) % 12;
    let tamil_month = tamil_month_at(eph, &basics, sun_lon);

    let sunset_local_hours = if basics.sunset_jd_ut.is_finite() {
        Some(local_hours(basics.sunset_jd_ut, midnight_ut))
    } else {
        None
    };

    // Tithi window (local hours) computed lazily once, shared by all
    // tithi-based rules at this instant.
    let mut tithi_win: Option<(Option<f64>, Option<f64>)> = None;
    let mut get_tithi_window = |eph: &E| {
        if tithi_win.is_none() {
            let (s, e) = tithi_window(eph, jd_ut, tithi);
            tithi_win = Some((
                s.map(|jd| local_hours(jd, midnight_ut)),
                e.map(|jd| local_hours(jd, midnight_ut)),
            ));
        }
        tithi_win.unwrap()
    };

    let mut out: Vec<VrathaObservance> = Vec::new();
    let mut push_tithi = |name: &'static str,
                          tag: String,
                          start: Option<f64>,
                          end: Option<f64>,
                          sunset: Option<f64>,
                          tamil: Option<u32>,
                          yoga: Option<u32>| {
        out.push(VrathaObservance {
            name,
            tag,
            date,
            tithi_index: Some(tithi),
            paksha: Some(paksha),
            vaara,
            yoga_index: yoga,
            tamil_month: tamil,
            start_local_hours: start,
            end_local_hours: end,
            sunset_local_hours: sunset,
        });
    };

    // Simple tithi rules (suffix = the `tag_t` resource string).
    let simple: [(&'static str, u32, &str); 9] = [
        ("amavasya", AMAVASYA_TITHIS[0], "New Moon"),
        ("pournami", POURNAMI_TITHIS[0], "Full Moon"),
        ("sashti", SASHTI_TITHIS[0], "Sashti"),
        (
            "sankatahara_chathurthi",
            SANKATAHARA_CHATHURTHI_TITHIS[0],
            "Sankatahara Chathurthi",
        ),
        ("shivarathri", SHIVARATHRI_TITHIS[0], "Shivarathri"),
        ("ekadhashi", EKADHASHI_TITHIS[0], "Ekadhashi"),
        ("durgashtami", SUKLA_ASHTAMI_TITHI, "Durgashtami"),
        ("kaalashtami", KRISHNA_ASHTAMI_TITHI, "Kaalashtami"),
        (
            "sathyanarayana_puja",
            POURNAMI_TITHIS[0],
            "Sathyanarayana Puja",
        ),
    ];
    for (name, t, suffix) in simple {
        let hit = if name == "ekadhashi" {
            EKADHASHI_TITHIS.contains(&tithi)
        } else {
            tithi == t
        };
        if hit {
            let (s, e) = get_tithi_window(eph);
            push_tithi(name, base_tag(tithi, Some(suffix)), s, e, None, None, None);
        }
    }

    // Pradosham (tithi 13/28): Python start/end mirror vratha.py:164-165
    // — local sunset hour + tz ∓1.5 (see module docs on the quirk).
    if PRADOSHAM_TITHIS.contains(&tithi) {
        let day_name = PRADOSHA_LIST_EN[(vaara % 7) as usize];
        let tag = format!("{day_name} Pradosham / {}", base_tag(tithi, None));
        let (s, e) = match sunset_local_hours {
            Some(sh) => (
                Some(sh + tz_hours + PRADOSHAM_SUNSET_OFFSET.0),
                Some(sh + tz_hours + PRADOSHAM_SUNSET_OFFSET.1),
            ),
            None => (None, None),
        };
        push_tithi("pradosham", tag, s, e, sunset_local_hours, None, None);
    }

    // Chandra darshan (tithi 1) / moondraam pirai (tithi 3):
    // (date, sunset hour, moonset hour, tag) — vratha.py:547-572.
    let crescent: [(&'static str, u32, &str); 2] = [
        (
            "chandra_dharshan",
            CHANDRA_DARSHAN_TITHIS[0],
            "Chandra Dharshan",
        ),
        (
            "moondraam_pirai",
            THIRD_CRESCENT_TITHIS[0],
            "Moon Third Phase",
        ),
    ];
    for (name, t, prefix) in crescent {
        if tithi == t {
            let moonset = jyotish_panchanga::moonset_jd_ut(eph, jd_ut, lat_deg, lon_deg, tz_hours)
                .ok()
                .filter(|jd| jd.is_finite())
                .map(|jd| local_hours(jd, midnight_ut));
            let tag = format!("{prefix} / {}", base_tag(tithi, None));
            push_tithi(
                name,
                tag,
                sunset_local_hours,
                moonset,
                sunset_local_hours,
                None,
                None,
            );
        }
    }

    // Tamil-month-combined rules: base tag + " / TamilMonth" (search
    // :461-462) + " / <description>" (search :471) + " / <family>"
    // (_ashtaka_manvaadhi_dates :122).
    let tamil_tag = |family_desc: &str, family_suffix: &str| {
        format!(
            "{} / {} / {} / {}",
            base_tag(tithi, None),
            TAMIL_MONTH_NAMES_EN[((tamil_month.max(1) - 1) % 12) as usize],
            family_desc,
            family_suffix
        )
    };
    for (key, (t, m)) in VINAYAKA_CHATHURTHI_TITHIS {
        if tithi == t && tamil_month == m {
            let (s, e) = get_tithi_window(eph);
            push_tithi(
                key,
                tamil_tag(rule_description(key), "Vinayaka Chathurthi"),
                s,
                e,
                None,
                Some(tamil_month),
                None,
            );
        }
    }
    for (key, (t, m)) in MANVAADHI_TITHIS {
        if tithi == t && tamil_month == m {
            let (s, e) = get_tithi_window(eph);
            push_tithi(
                key,
                tamil_tag(rule_description(key), "Manvaadhi"),
                s,
                e,
                None,
                Some(tamil_month),
                None,
            );
        }
    }
    for (key, pairs) in ASHTAKA_TITHIS {
        if pairs.contains(&(tithi, tamil_month)) {
            let (s, e) = get_tithi_window(eph);
            push_tithi(
                key,
                tamil_tag(rule_description(key), "Ashtaka"),
                s,
                e,
                None,
                Some(tamil_month),
                None,
            );
        }
    }
    for (key, (t, m)) in YUGADHI_TITHIS {
        if tithi == t && tamil_month == m {
            let (s, e) = get_tithi_window(eph);
            push_tithi(
                key,
                tamil_tag(rule_description(key), "Yugadhi"),
                s,
                e,
                None,
                Some(tamil_month),
                None,
            );
        }
    }

    // Mahalaya Paksha (window rule; tag has no paksha prefix, :516).
    if in_mahalaya_paksha(eph, jd_ut, tz_hours, lat_deg, lon_deg, sun_sign) {
        let (s, e) = get_tithi_window(eph);
        out.push(VrathaObservance {
            name: "mahalaya_paksha",
            tag: format!(
                "Mahalaya Paksha / {}",
                TITHI_LIST_EN[((tithi.max(1) - 1) % 30) as usize]
            ),
            date,
            tithi_index: Some(tithi),
            paksha: Some(paksha),
            vaara,
            yoga_index: None,
            tamil_month: Some(tamil_month),
            start_local_hours: s,
            end_local_hours: e,
            sunset_local_hours: None,
        });
    }

    // Srartha yoga (yoga_dates with _srartha_yogas, tag_y='srartha'):
    // (date, yoga_end, "Yoga / Srartha") — no start in Python.
    if SRARTHA_YOGAS.contains(&basics.yoga_index) {
        let yoga_name = YOGAM_LIST_EN[((basics.yoga_index.max(1) - 1) % 27) as usize];
        let end = yoga_end(eph, jd_ut, basics.yoga_index).map(|jd| local_hours(jd, midnight_ut));
        out.push(VrathaObservance {
            name: "srartha",
            tag: format!("{yoga_name} Yoga / Srartha"),
            date,
            tithi_index: None,
            paksha: None,
            vaara,
            yoga_index: Some(basics.yoga_index),
            tamil_month: None,
            start_local_hours: None,
            end_local_hours: end,
            sunset_local_hours: None,
        });
    }

    // Sankranti: a Sun sign entry falls on this local date (previous
    // or next entry, so an instant before today's crossing counts).
    let mut sankranti: Option<(u32, f64)> = None;
    for (sign, cross_jd) in [
        jyotish_panchanga::previous_sun_sign_entry_jd_ut(eph, jd_ut),
        jyotish_panchanga::next_sun_sign_entry_jd_ut(eph, jd_ut),
    ]
    .into_iter()
    .flatten()
    {
        if gregorian_ymd_from_jd_local(cross_jd + tz_hours / 24.0) == date {
            sankranti = Some((sign, cross_jd));
            break;
        }
    }
    if let Some((sign, cross_jd)) = sankranti {
        out.push(VrathaObservance {
            name: "sankranti",
            tag: format!(
                "{}{} Sankranti",
                RAASI_GLYPHS_EN[(sign % 12) as usize],
                RAASI_NAMES_EN[(sign % 12) as usize]
            ),
            date,
            tithi_index: None,
            paksha: None,
            vaara,
            yoga_index: None,
            tamil_month: Some(tamil_month),
            start_local_hours: None,
            end_local_hours: Some(local_hours(cross_jd, midnight_ut)),
            sunset_local_hours: None,
        });
    }

    Ok(out)
}

/// Date-search observance list for one local civil date, matching
/// PyJHora's `*_dates` / `special_vratha_dates` day-sampling semantics
/// (the ext API's default observances mode). Unlike
/// [`vrathas_for_date`] (a single-instant evaluation), this mirrors:
///
/// * tithi rules (`tithi_dates`): sampled at `sunrise + 0.5 h` of the
///   date, including the next tithi when the current tithi ends before
///   local midnight;
/// * pradosham day-name tag: uses the classical weekday of the day
///   (post-sunrise instant vaara); PyJHora's `pradosham_dates` samples
///   at local midnight (previous civil weekday) — intentional correction;
/// * srartha yoga (`yoga_dates`): sampled at local midnight;
/// * sankranti: Sun sign entry whose local date is this date.
pub fn vrathas_for_day<E: Ephemeris>(
    eph: &E,
    date: (i64, u32, u32),
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<Vec<VrathaObservance>, String> {
    let (y, m, d) = date;
    let local_midnight_local = jd_local_from_ymd(y, m, d);
    let midnight_ut = local_midnight_local - tz_hours / 24.0;
    let next_midnight_ut = midnight_ut + 1.0;

    // Python tithi_dates:
    //   jd = julian_day_number(start_date, (6.5, 0, 0))
    //   sunrise_hours = sunrise(jd, place)[0] + 0.5
    //   cur_jd = swe.julday(y, m, d, sunrise_hours)
    let midday_basics = jyotish_panchanga::panchanga_at(
        eph,
        midnight_ut + 0.5,
        lat_deg,
        lon_deg,
        tz_hours,
    )?;
    let sunrise_hour = if midday_basics.sunrise_jd_ut.is_finite() {
        local_hours(midday_basics.sunrise_jd_ut, midnight_ut)
    } else {
        6.5
    };
    let sample1_ut = midnight_ut + (sunrise_hour + 0.5) / 24.0;
    let basics1 = jyotish_panchanga::panchanga_at(eph, sample1_ut, lat_deg, lon_deg, tz_hours)?;
    let tithi1 = basics1.tithi_index;

    let mut out = vrathas_for_date(eph, sample1_ut, tz_hours, lat_deg, lon_deg)?;

    // If the current tithi ends before local midnight, Python's drik.tithi
    // returns the next tithi too and tithi_dates records it (tithi 13/3/8
    // rules starting later the same day are the common case).
    let (_, tithi1_end) = tithi_window(eph, sample1_ut, tithi1);
    let next_tithi = tithi1 % 30 + 1;
    if let Some(end_ut) = tithi1_end {
        if end_ut < next_midnight_ut {
            let (_, next_end) = tithi_window(eph, end_ut + 0.01, next_tithi);
            let mut span_to_midnight = (next_midnight_ut - end_ut).max(0.0);
            if let Some(ne) = next_end {
                if ne > end_ut && ne < next_midnight_ut {
                    span_to_midnight = span_to_midnight.min(ne - end_ut);
                }
            }
            let sample2_ut = end_ut + 0.5 * span_to_midnight;
            if sample2_ut > end_ut && sample2_ut < next_midnight_ut {
                let extra = vrathas_for_date(eph, sample2_ut, tz_hours, lat_deg, lon_deg)?;
                for o in extra {
                    // Only tithi-derived rules belong to the next-tithi
                    // branch; non-tithi families (srartha/sankranti/
                    // mahalaya) are handled separately below.
                    if matches!(o.name, "srartha" | "sankranti" | "mahalaya_paksha") {
                        continue;
                    }
                    if !out.iter().any(|x| x.name == o.name) {
                        out.push(o);
                    }
                }
            }
        }
    }

    // Pradosham tag uses the classical weekday at the post-sunrise
    // sample instant (PyJHora evaluates at local midnight and lands on
    // the previous weekday; intentional truth-side correction).

    // Srartha yoga: Python `yoga_dates` samples at local midnight of the
    // date (`cur_jd = swe.julday(y, m, d, 0.4)`? no: 0.0 local JD), not
    // at the tithi sample instant. Drop any sample-instant srartha and
    // add the midnight evaluation.
    out.retain(|o| o.name != "srartha");
    let midnight_obs = vrathas_for_date(eph, midnight_ut, tz_hours, lat_deg, lon_deg)?;
    for o in midnight_obs {
        if o.name == "srartha" && !out.iter().any(|x| x.name == "srartha") {
            out.push(o);
        }
    }

    // Keep deterministic rule-table order: simple tithi rules first,
    // pradosham/crescents/tamil, mahalaya, srartha, sankranti.
    let order = |name: &str| -> usize {
        match name {
            "amavasya" => 0,
            "pournami" => 1,
            "sashti" => 2,
            "sankatahara_chathurthi" => 3,
            "shivarathri" => 4,
            "ekadhashi" => 5,
            "durgashtami" => 6,
            "kaalashtami" => 7,
            "sathyanarayana_puja" => 8,
            "pradosham" => 9,
            "chandra_dharshan" => 10,
            "moondraam_pirai" => 11,
            "mahalaya_paksha" => 100,
            "srartha" => 101,
            "sankranti" => 102,
            _ => 50,
        }
    };
    out.sort_by_key(|o| order(o.name));
    Ok(out)
}

// ---------------------------------------------------------------------
// CSV festival listings (vratha.py:643-747)
// ---------------------------------------------------------------------

/// Month/day/adhik criteria of one calendar system for one date,
/// mirroring a `vedic_date(..., calendar_type)` return's used fields
/// (`tm, td, adhik_maasa` at vratha.py:663; the year element is
/// unused by the festival matcher and not computed here — that is
/// also what makes the Rust port immune to Python's solar-branch
/// `samvatsara` crash, see module docs).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FestivalCalendarDate {
    /// Calendar month number (1-based per the vedic_date branches;
    /// solar month is `solar_month_date` 0-based index + 1).
    pub month: u32,
    /// Day of month.
    pub day: u32,
    /// Adhika (leap lunar month) flag. The solar branch is always
    /// `False` in Python (:1148); the Gregorian branch falls
    /// through to the lunar computation (:1153-1155), so its adhik
    /// is the amanta leap flag (quirk preserved).
    pub adhik_maasa: bool,
}

/// Everything the CSV matcher compares against, mirroring
/// `_get_criteria_for_the_day` (vratha.py:655-675) per calendar type.
/// Constructed by [`festivals_for_date`] from the panchanga crate;
/// also constructible directly for pure matching via
/// [`festivals_for_context`].
#[derive(Debug, Clone, PartialEq)]
pub struct FestivalContext {
    /// Tithi indices (1..=30) at the instant plus the next tithi if
    /// it starts today (Python `tithi(jd)` first/second elements).
    pub tithis: Vec<u32>,
    /// Nakshatra indices (1..=27) likewise.
    pub nakshatras: Vec<u32>,
    /// `vaara(jd, place) + 1` (1 = Sunday .. 7 = Saturday, :671).
    pub weekday: u32,
    /// `vedic_date(calendar_type=SOLAR)` month/day (drik.py:1143-1148
    /// via `solar_month_date` :4844-4916, Tamil-Nadu sunset rule).
    pub solar: FestivalCalendarDate,
    /// `LUNAR_AMANTHA` month/day (drik.py:1156-1183, sunrise-anchored).
    pub lunar_amanta: FestivalCalendarDate,
    /// `LUNAR_PURNIMANTHA` month/day (:1175-1177 transforms).
    pub lunar_purnimantha: FestivalCalendarDate,
    /// Gregorian month/day of the local date (vratha.py:664-665
    /// override), adhik carried from the amanta branch.
    pub gregorian: FestivalCalendarDate,
}

/// One embedded CSV row (see `data/gen_festival_data.py`).
#[derive(Debug, Clone)]
struct FestivalRow {
    name: String,
    tithi: Option<f64>,
    nakshatra: Option<f64>,
    month: Option<f64>,
    day: Option<f64>,
    weekday: Option<f64>,
    adhik_maasa: Option<f64>,
    calendar_type: i32,
}

const FESTIVAL_CSV: &str = include_str!("../data/hindu_festivals.csv");

static FESTIVAL_ROWS: std::sync::OnceLock<Vec<FestivalRow>> = std::sync::OnceLock::new();

fn festival_rows() -> &'static [FestivalRow] {
    FESTIVAL_ROWS.get_or_init(|| parse_festival_csv(FESTIVAL_CSV))
}

/// Minimal quote-aware CSV record splitter (the embedded data currently
/// contains no quoted fields; this stays correct if regeneration
/// ever produces them).
fn parse_csv_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut in_quotes = false;
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == ',' {
            record.push(std::mem::take(&mut field));
        } else if c == '\n' || c == '\r' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            if !field.is_empty() || !record.is_empty() {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
        } else {
            field.push(c);
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}

fn parse_festival_csv(text: &str) -> Vec<FestivalRow> {
    let num = |s: &str| -> Option<f64> {
        let t = s.trim();
        if t.is_empty() {
            None
        } else {
            t.parse::<f64>().ok()
        }
    };
    let mut records = parse_csv_records(text);
    if records.is_empty() {
        return Vec::new();
    }
    // Columns are located by header name (the embedded file carries
    // the full source column set, in source order). The first header
    // field may carry the source BOM.
    let header = records.remove(0);
    let col = |name: &str| -> Option<usize> {
        header
            .iter()
            .position(|h| h.trim().trim_start_matches('\u{feff}') == name)
    };
    let cols = (|| {
        Some((
            col("Festival_en")?,
            col("Tithi")?,
            col("Nakshatra")?,
            col("month")?,
            col("day")?,
            col("weekday")?,
            col("adhik_maasa")?,
            col("calendar_type")?,
        ))
    })();
    let Some((c_name, c_tithi, c_nak, c_month, c_day, c_weekday, c_adhik, c_cal)) = cols else {
        return Vec::new();
    };
    let max_idx = c_name
        .max(c_tithi)
        .max(c_nak)
        .max(c_month)
        .max(c_day)
        .max(c_weekday)
        .max(c_adhik)
        .max(c_cal);
    records
        .into_iter()
        .filter(|r| r.len() > max_idx)
        .map(|r| FestivalRow {
            name: r[c_name].clone(),
            tithi: num(&r[c_tithi]),
            nakshatra: num(&r[c_nak]),
            month: num(&r[c_month]),
            day: num(&r[c_day]),
            weekday: num(&r[c_weekday]),
            adhik_maasa: num(&r[c_adhik]),
            calendar_type: r[c_cal].trim().parse::<i32>().unwrap_or(-1),
        })
        .collect()
}

/// Pure CSV matching core: `get_festivals_of_the_day`'s row loop
/// (vratha.py:696-717) over an explicitly supplied context. For each
/// row, the criteria of the row's `calendar_type` system are used;
/// every non-empty row field must match (`float` equality; list
/// fields match on any element). `name_contains` mirrors
/// `festival_name_contains` (case-insensitive substring of
/// `Festival_en`, :694-695/:709-710; Python rechecks it per field
/// but `calendar_type` is present on every row, so a pre-filter is
/// equivalent). Rows with an unknown `calendar_type` never match
/// here (Python would `IndexError` the whole call).
pub fn festivals_for_context(ctx: &FestivalContext, name_contains: Option<&str>) -> Vec<String> {
    let needle = name_contains.map(|s| s.to_lowercase());
    let mut out = Vec::new();
    for row in festival_rows() {
        if let Some(n) = &needle {
            if !row.name.to_lowercase().contains(n.as_str()) {
                continue;
            }
        }
        let cal = match row.calendar_type {
            0 => &ctx.solar,
            1 => &ctx.lunar_amanta,
            2 => &ctx.lunar_purnimantha,
            4 => &ctx.gregorian,
            _ => continue,
        };
        let field_ok =
            |row_val: Option<f64>, ctx_val: f64| -> bool { row_val.is_none_or(|v| v == ctx_val) };
        let tithi_ok = row
            .tithi
            .is_none_or(|v| ctx.tithis.iter().any(|&t| t as f64 == v));
        let nak_ok = row
            .nakshatra
            .is_none_or(|v| ctx.nakshatras.iter().any(|&t| t as f64 == v));
        if tithi_ok
            && nak_ok
            && field_ok(row.month, cal.month as f64)
            && field_ok(row.day, cal.day as f64)
            && field_ok(row.weekday, ctx.weekday as f64)
            && field_ok(row.adhik_maasa, cal.adhik_maasa as u32 as f64)
        {
            out.push(row.name.clone());
        }
    }
    out
}

/// `drik.solar_month_date(jd, place)` (drik.py:4844-4916) adapted to
/// UT-JD anchors: sunrise-anchored astronomical month, most-recent
/// Sun sign entry, Tamil-Nadu civil-start rule (transit before that
/// date's sunset -> month starts at that date's sunrise, else the
/// next sunrise), and the two edge cases around civil month start.
/// Returns `(month_0_based, day_number)` as Python does.
fn solar_month_date_rs<E: Ephemeris>(
    eph: &E,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    current_sunrise_ut: f64,
) -> Result<(u32, u32), String> {
    let (sun_at_sunrise, _) = jyotish_panchanga::sun_moon_longitudes(eph, current_sunrise_ut)?;
    let astro_idx = ((sun_at_sunrise.rem_euclid(360.0) / 30.0).floor() as u32) % 12;
    // Civil-start sunrise (local JD) for a sign-entry instant.
    let civil_start_local = |transit_ut: f64| -> Result<f64, String> {
        let sr_trans_ut =
            jyotish_panchanga::sunrise_jd_ut(eph, transit_ut, lat_deg, lon_deg, tz_hours)?;
        let ss_trans_ut =
            jyotish_panchanga::sunset_jd_ut(eph, transit_ut, lat_deg, lon_deg, tz_hours)?;
        let start_ut = if transit_ut < ss_trans_ut {
            sr_trans_ut
        } else {
            // Python: sunrise(sr_trans_jd + 1.1) — next local date's sunrise
            // measured from the transit date's sunrise, not the transit instant.
            jyotish_panchanga::sunrise_jd_ut(eph, sr_trans_ut + 1.1, lat_deg, lon_deg, tz_hours)?
        };
        Ok(start_ut + tz_hours / 24.0)
    };
    let current_sunrise_local = current_sunrise_ut + tz_hours / 24.0;
    let round_local = |x: f64| x.round();
    let (_, prev_transit) =
        jyotish_panchanga::previous_sun_sign_entry_jd_ut(eph, current_sunrise_ut)?;
    let start_current_local = civil_start_local(prev_transit)?;
    let (final_start_local, final_month) = if round_local(current_sunrise_local)
        < round_local(start_current_local)
    {
        // Edge A: civil month has not started yet; previous transit.
        let (_, prev2) = jyotish_panchanga::previous_sun_sign_entry_jd_ut(eph, prev_transit - 1.0)?;
        (civil_start_local(prev2)?, (astro_idx + 11) % 12)
    } else {
        let (_, next_transit) =
            jyotish_panchanga::next_sun_sign_entry_jd_ut(eph, current_sunrise_ut)?;
        let start_next_local = civil_start_local(next_transit)?;
        if round_local(current_sunrise_local) >= round_local(start_next_local) {
            // Edge B: next month starts today civilly.
            (start_next_local, (astro_idx + 1) % 12)
        } else {
            (start_current_local, astro_idx)
        }
    };
    let day_number = round_local(current_sunrise_local) - round_local(final_start_local) + 1.0;
    Ok((
        final_month,
        if day_number < 1.0 {
            0
        } else {
            day_number as u32
        },
    ))
}

/// Polar/no-sunrise fallback for [`solar_month_date_rs`]: sidereal solar
/// month from the Sun's sign at `anchor_ut`, and day number counted from
/// the local calendar date of the most recent sign entry.
fn solar_month_date_anchor_fallback<E: Ephemeris>(
    eph: &E,
    tz_hours: f64,
    anchor_ut: f64,
) -> Result<(u32, u32), String> {
    let (sun, _) = jyotish_panchanga::sun_moon_longitudes(eph, anchor_ut)?;
    let solar_month0 = ((sun.rem_euclid(360.0) / 30.0).floor() as u32) % 12;
    let (_, entry_jd) = jyotish_panchanga::previous_sun_sign_entry_jd_ut(eph, anchor_ut)?;
    let anchor_local_day = (anchor_ut + tz_hours / 24.0 + 0.5).floor();
    let entry_local_day = (entry_jd + tz_hours / 24.0 + 0.5).floor();
    let day = (anchor_local_day - entry_local_day + 1.0).max(1.0) as u32;
    Ok((solar_month0, day))
}

/// Build the [`FestivalContext`] at `jd_ut` (see module docs for the
/// sunrise-anchored lunar/solar adaptations). Errors propagate from
/// the panchanga basics and ephemeris failures; when no sunrise exists
/// on the local date (polar day/night), the lunar month uses the
/// instant as its phase anchor and the solar month/day uses the
/// instant-anchor sidereal fallback instead of failing.
fn festival_context<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<FestivalContext, String> {
    let basics = jyotish_panchanga::panchanga_at(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let jd_local = jd_ut + tz_hours / 24.0;
    let date = gregorian_ymd_from_jd_local(jd_local);
    let midnight_ut = local_midnight_jd_ut(jd_ut, tz_hours);
    let next_midnight_ut = midnight_ut + 1.0;

    // Tithis: current + next if the current tithi ends today
    // (tithi_window end before next local midnight).
    let mut tithis = vec![basics.tithi_index];
    if let (_, Some(end)) = tithi_window(eph, jd_ut, basics.tithi_index) {
        if end < next_midnight_ut {
            let nxt = basics.tithi_index % 30 + 1;
            if !tithis.contains(&nxt) {
                tithis.push(nxt);
            }
        }
    }
    // Nakshatras: PyJHora `drik.nakshatra` always exposes current + next
    // (`_naks[4]` exists unconditionally); rows like Arudra Darshan depend
    // on the next nakshatra regardless of whether its boundary is today.
    let mut nakshatras = vec![basics.nakshatra_index as u32];
    {
        let nxt = basics.nakshatra_index as u32 % 27 + 1;
        if !nakshatras.contains(&nxt) {
            nakshatras.push(nxt);
        }
    }

    // Sunrise anchor for the lunar-date and solar-date computations
    // (Python: lunar_month_date anchors at sunrise(jd)[2], :1166;
    // solar_month_date at the requested day's sunrise, :4879).
    let anchor_ut = if basics.sunrise_jd_ut.is_finite() {
        basics.sunrise_jd_ut
    } else {
        jd_ut
    };
    let anchor_tithi = if basics.sunrise_jd_ut.is_finite() {
        let (sun, moon) = jyotish_panchanga::sun_moon_longitudes(eph, anchor_ut)?;
        jyotish_panchanga::tithi_index(sun, moon)
    } else {
        basics.tithi_index
    };
    let lm =
        jyotish_panchanga::lunar_month_from_anchor(eph, anchor_ut, lat_deg, lon_deg, tz_hours)?;
    // drik.lunar_month index (Phalguna = 0) -> lunar_month_date month
    // (1..=12): derived in module docs (0 -> 12, else identity).
    let amanta_month = match lm.index {
        0 => 12,
        1..=12 => lm.index,
        other => {
            let r = other.rem_euclid(12);
            if r == 0 {
                12
            } else {
                r
            }
        }
    };
    let ti = anchor_tithi;
    let lunar_amanta = FestivalCalendarDate {
        month: amanta_month,
        day: ti,
        adhik_maasa: lm.adhika_maasa,
    };
    let purn_day = ((ti as i64 - 16).rem_euclid(30) + 1) as u32;
    let purn_month = if ti > 15 {
        if amanta_month >= 12 {
            1
        } else {
            amanta_month + 1
        }
    } else {
        amanta_month
    };
    let lunar_purnimantha = FestivalCalendarDate {
        month: purn_month,
        day: purn_day,
        adhik_maasa: lm.adhika_maasa,
    };

    let (solar_month0, solar_day) =
        match solar_month_date_rs(eph, tz_hours, lat_deg, lon_deg, anchor_ut) {
            Ok(v) => v,
            Err(_) if !basics.sunrise_jd_ut.is_finite() => {
                solar_month_date_anchor_fallback(eph, tz_hours, anchor_ut)?
            }
            Err(e) => return Err(e),
        };
    let solar = FestivalCalendarDate {
        month: solar_month0 + 1,
        day: solar_day,
        adhik_maasa: false,
    };

    Ok(FestivalContext {
        tithis,
        nakshatras,
        weekday: basics.vaara + 1,
        solar,
        lunar_amanta,
        lunar_purnimantha,
        gregorian: FestivalCalendarDate {
            month: date.1,
            day: date.2,
            adhik_maasa: lm.adhika_maasa,
        },
    })
}

/// CSV festival observances at instant `jd_ut` (UT JD) — port of
/// `vratha.get_festivals_of_the_day(jd, place)` (vratha.py:688-717),
/// returning the `Festival_en` names Python's row dicts would carry.
/// `jd_ut` semantics match [`vrathas_for_date`]: criteria are
/// evaluated at the instant (tithi/nakshatra lists include the next
/// segment when it starts today, as in Python), with lunar/solar
/// month-day sunrise-anchored exactly as `vedic_date` does. Python's
/// entry currently raises in this environment (solar `samvatsara`
/// sunset-loop bug); this port computes the intended matches
/// (see module docs).
pub fn festivals_for_date<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<Vec<String>, String> {
    festivals_for_date_filtered(eph, jd_ut, tz_hours, lat_deg, lon_deg, None)
}

/// [`festivals_for_date`] with Python's `festival_name_contains`
/// filter (case-insensitive substring of `Festival_en`).
pub fn festivals_for_date_filtered<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    name_contains: Option<&str>,
) -> Result<Vec<String>, String> {
    let ctx = festival_context(eph, jd_ut, tz_hours, lat_deg, lon_deg)?;
    Ok(festivals_for_context(&ctx, name_contains))
}

/// JDN (JD at noon) of a Gregorian date (Fliegel–Van Flandern), for
/// local-noon sampling in [`festivals_between_dates`].
///
/// Valid dates in 1..=9999 route through the verified integer civil day
/// number re-exported by `jyotish_panchanga`.
fn jdn_from_civil(year: i64, month: u32, day: u32) -> i64 {
    if (1..=9999).contains(&year) && (1..=12).contains(&month) && (1..=31).contains(&day) {
        return jyotish_panchanga::civil_day_number(year as u64, month as u64, day as u64) as i64
            + 1_721_120;
    }
    let a = (14 - month as i64).div_euclid(12);
    let y = year + 4800 - a;
    let m = month as i64 + 12 * a - 3;
    day as i64 + ((153 * m + 2) / 5) + 365 * y + y.div_euclid(4) - y.div_euclid(100)
        + y.div_euclid(400)
        - 32045
}

/// One day's festival listing: local Gregorian date + names.
pub type FestivalDay = ((i64, u32, u32), Vec<String>);

/// `get_festivals_between_the_dates(start, end, place)` (vratha.py:
/// 676-687): one entry per local date, sampled at local noon
/// (`julian_day_number(date, (12,0,0))`, converted here to UT JD).
pub fn festivals_between_dates<E: Ephemeris>(
    eph: &E,
    start_date: (i64, u32, u32),
    end_date: (i64, u32, u32),
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<Vec<FestivalDay>, String> {
    let mut out = Vec::new();
    let mut jdn = jdn_from_civil(start_date.0, start_date.1, start_date.2);
    let end_jdn = jdn_from_civil(end_date.0, end_date.1, end_date.2);
    while jdn <= end_jdn {
        // Local JD at wall-clock noon = JDN + 0.0 (JD noon reference).
        let jd_local_noon = jdn as f64;
        let jd_ut = jd_local_noon - tz_hours / 24.0;
        let date = gregorian_ymd_from_jd_local(jd_local_noon);
        let names = festivals_for_date(eph, jd_ut, tz_hours, lat_deg, lon_deg)?;
        out.push((date, names));
        jdn += 1;
    }
    Ok(out)
}

/// Convenience: rule-based [`vrathas_for_date`] plus CSV
/// [`festivals_for_date`] at the same instant.
pub fn vrathas_for_date_with_festivals<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<(Vec<VrathaObservance>, Vec<String>), String> {
    Ok((
        vrathas_for_date(eph, jd_ut, tz_hours, lat_deg, lon_deg)?,
        festivals_for_date(eph, jd_ut, tz_hours, lat_deg, lon_deg)?,
    ))
}

// ---------------------------------------------------------------------
// Remaining vratha.py entries: nakshathra_dates, conjunctions,
// _sankalpa_mantra, tithi_pravesha
// ---------------------------------------------------------------------

/// `utils.NAKSHATRA_LIST` (en: `jhora/lang/list_values_en.txt:6`),
/// index 0 = nakshatra 1. (The source list carries a 28th token,
/// ` Abhijith`, never indexed by 1..=27 lookups.)
pub const NAKSHATRA_LIST_EN: [&str; 27] = [
    "Aswini",
    "Bharani",
    "Karthigai",
    "Rohini",
    "Mrigasheesham",
    "Thiruvaathirai",
    "Punarpoosam",
    "Poosam",
    "Aayilyam",
    "Makam",
    "Pooram",
    "Uthiram",
    "Hastham",
    "Chithirai",
    "Swaathi",
    "Visaakam",
    "Anusham",
    "Kaettai",
    "Moolam",
    "Pooraadam",
    "Uthiraadam",
    "Thiruvonam",
    "Avittam",
    "Sadhayam",
    "Poorattathi",
    "Uthirattathi",
    "Revathi",
];

/// One hit of [`nakshatra_dates`], mirroring Python's
/// `(cur_date, starts_at, ends_at, tag)` (vratha.py:237).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NakshatraVratha {
    /// Local date of the midnight sample that hit.
    pub date: (i64, u32, u32),
    /// Nakshatra index 1..=27 at the sample.
    pub nakshatra_index: u32,
    /// `utils.NAKSHATRA_LIST[index - 1]` (vratha.py:236).
    pub name: &'static str,
    /// Segment start as local float hours relative to local midnight
    /// of `date` (exact Moon-segment crossing; may be < 0).
    pub start_local_hours: f64,
    /// Segment end, same convention (may exceed 24).
    pub end_local_hours: f64,
}

/// `nakshathra_dates(place, start, end, indices)` (vratha.py:216-247),
/// adapted: samples at local midnight per date (Python:
/// `swe.julday(y,m,d,0.0)` wall-as-UT midnights, :224), stepping +1 day
/// normally and skip+1 after a hit (skip = 26 for a single index,
/// else 1; :227-245). `end_date = None` searches 365 days and
/// returns after the first hit, as Python does (:243-244, :219-220).
/// Python's negative-`ends_at` date adjustment (:238-242) is not
/// reproduced: `nakshathra_dates` reads index `[2]` of
/// `drik.nakshatra`, which is that function's segment *start*
/// (`[no, padha, start, end, ...]`, drik.py:886-898), not its end,
/// so Python re-dates hits to the segment's start day. Segment
/// endpoints here are exact crossings and `date` is always the sample
/// date (oracle Delhi Jan-1990 [23]: Python reports 1989-12-31 +
/// 1990-01-27 via that adjustment; this port reports the sample dates
/// 1990-01-01 + 1990-01-28).
/// Reachability: dead through `special_vratha_dates` (no
/// `nakshathra` key in `special_vratha_map`, :70-89, so dispatch
/// returns `None` at :145-147 before the :150 branch), but live via
/// `search(nakshathra_index=...)` (vratha.py:404).
pub fn nakshatra_dates<E: Ephemeris>(
    eph: &E,
    start_date: (i64, u32, u32),
    end_date: Option<(i64, u32, u32)>,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    nakshatra_indices: &[u32],
) -> Result<Vec<NakshatraVratha>, String> {
    let start_jdn = jdn_from_civil(start_date.0, start_date.1, start_date.2);
    let end_jdn = match end_date {
        Some(e) => jdn_from_civil(e.0, e.1, e.2),
        None => start_jdn + 365,
    };
    let skip_days: i64 = if nakshatra_indices.len() > 1 { 1 } else { 26 };
    let moon_phase =
        |jd: f64| -> Result<f64, String> { Ok(jyotish_panchanga::sun_moon_longitudes(eph, jd)?.1) };
    let mut out = Vec::new();
    let mut jdn = start_jdn;
    while jdn < end_jdn {
        // Local midnight: wall-as-UT JD (JDN - 0.5) converted to UT.
        let jd_local_midnight = jdn as f64 - 0.5;
        let jd_ut = jd_local_midnight - tz_hours / 24.0;
        let basics = jyotish_panchanga::panchanga_at(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
        let nak = basics.nakshatra_index as u32;
        let mut advance = 1;
        if nakshatra_indices.contains(&nak) {
            let width = 360.0 / 27.0;
            let seg_start = ((nak.saturating_sub(1) as f64) * width) % 360.0;
            let seg_end = (nak as f64 * width) % 360.0;
            let midnight_ut = local_midnight_jd_ut(jd_ut, tz_hours);
            let start_h = phase_crossing(&moon_phase, jd_ut, -1.0, seg_start, 2.5)
                .map(|jd| local_hours(jd, midnight_ut))
                .unwrap_or(f64::NAN);
            let end_h = phase_crossing(&moon_phase, jd_ut, 1.0, seg_end, 2.5)
                .map(|jd| local_hours(jd, midnight_ut))
                .unwrap_or(f64::NAN);
            out.push(NakshatraVratha {
                date: gregorian_ymd_from_jd_local(jd_local_midnight),
                nakshatra_index: nak,
                name: NAKSHATRA_LIST_EN[((nak.max(1) - 1) % 27) as usize],
                start_local_hours: start_h,
                end_local_hours: end_h,
            });
            if end_date.is_none() {
                return Ok(out);
            }
            advance += skip_days;
        }
        jdn += advance;
    }
    Ok(out)
}

/// One conjunction pair: either a plain planet pair (ids in repo
/// convention, Mars..Saturn in the non-same-house form) or a
/// same-sign pair with its sign index (Python `(h, [p1, p2])`,
/// vratha.py:300; `h` is the sign index from the house list).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConjunctionPair {
    /// `(p1, p2)` planet indices with |lon1 - lon2| < separation
    /// (direct absolute difference, no wrap — vratha.py:282).
    Pair(u8, u8),
    /// Same-sign `(p1, p2)` within `sign` (0 = Aries).
    SameHouse { sign: u8, pair: (u8, u8) },
}

/// One sampled date's conjunction hits (Python appends
/// `(cur_date, result_local)` per hit day, then flattens the whole
/// list at :323 — dates and pair-lists alternate; this struct keeps
/// them together, a documented shape adaptation).
#[derive(Debug, Clone, PartialEq)]
pub struct ConjunctionHit {
    /// Local date of the midnight sample.
    pub date: (i64, u32, u32),
    pub pairs: Vec<ConjunctionPair>,
}

/// `conjunctions(place, start, end, min_sep, same_house)`
/// (vratha.py:302-323) over ephemeris longitudes directly (Python
/// goes via `charts.divisional_chart` at wall-as-UT midnights,
/// :310-315 — the same local-midnight instants sampled here).
/// Non-same-house: combinations of Mars..Saturn (planet-list indices
/// 2..=6, :278) with `|lon1 - lon2| < min_sep` (:282). Same-house:
/// Sun..Saturn grouped by sign (`planet_positions[SUN+1 .. upto_saturn]`,
/// :289), pairs within a sign under the same test (:298). The
/// helpers' `print` diagnostics (:283, :299) are dropped.
/// `_get_conjunction_time*` (:324-367) are debug timing probes that
/// print and return a Lagrange offset — not ported (no caller).
/// No service/UI caller exists for `conjunctions` itself (only the
/// module `__main__` demo at :843).
// Python arity (place, start, end, separation, same_house) plus the
// ephemeris and the split place fields.
#[allow(clippy::too_many_arguments)]
pub fn conjunctions<E: Ephemeris>(
    eph: &E,
    start_date: (i64, u32, u32),
    end_date: (i64, u32, u32),
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    minimum_separation_deg: f64,
    planets_in_same_house: bool,
) -> Result<Vec<ConjunctionHit>, String> {
    let _ = (lat_deg, lon_deg); // place enters Python only via the chart; longitudes need none.
    let start_jdn = jdn_from_civil(start_date.0, start_date.1, start_date.2);
    let end_jdn = jdn_from_civil(end_date.0, end_date.1, end_date.2);
    let mut out = Vec::new();
    let mut jdn = start_jdn;
    while jdn < end_jdn {
        let jd_local_midnight = jdn as f64 - 0.5;
        let jd_ut = jd_local_midnight - tz_hours / 24.0;
        let mut longs = [0.0f64; 7];
        for (id, slot) in longs.iter_mut().enumerate() {
            *slot = eph.planet_longitude(jd_ut, id as u8)?.rem_euclid(360.0);
        }
        let mut pairs: Vec<ConjunctionPair> = Vec::new();
        if planets_in_same_house {
            for sign in 0..12usize {
                let in_sign: Vec<usize> = (0..7)
                    .filter(|&p| (longs[p] / 30.0).floor() as usize % 12 == sign)
                    .collect();
                for a in 0..in_sign.len() {
                    for b in (a + 1)..in_sign.len() {
                        let (p1, p2) = (in_sign[a], in_sign[b]);
                        if (longs[p1] - longs[p2]).abs() < minimum_separation_deg {
                            pairs.push(ConjunctionPair::SameHouse {
                                sign: sign as u8,
                                pair: (p1 as u8, p2 as u8),
                            });
                        }
                    }
                }
            }
        } else {
            for p1 in 2..=6usize {
                for p2 in (p1 + 1)..=6usize {
                    if (longs[p1] - longs[p2]).abs() < minimum_separation_deg {
                        pairs.push(ConjunctionPair::Pair(p1 as u8, p2 as u8));
                    }
                }
            }
        }
        if !pairs.is_empty() {
            out.push(ConjunctionHit {
                date: gregorian_ymd_from_jd_local(jd_local_midnight),
                pairs,
            });
        }
        jdn += 1;
    }
    Ok(out)
}

/// Structured substitutions of [`sankalpa_mantra`] (Python returns
/// only the formatted string, built from exactly these fields at
/// vratha.py:580-601).
#[derive(Debug, Clone, PartialEq)]
pub struct SankalpaMantra {
    /// `utils.YEAR_LIST[samvatsara - 1]` (:586) — the `-1` off-by-one
    /// (with wrap) is preserved; see [`sankalpa_mantra`].
    pub samvatsara: &'static str,
    /// `"dakshiNAyanE "` / `"uttharAyanE "` (trailing space kept, :595-597).
    pub solistice: &'static str,
    pub ritu: &'static str,
    /// Transliterated raasi name from the fn-local list (:577),
    /// indexed by `lunar_month_index - 1` (Phalguna 0 -> -1 -> last) (:581).
    pub lunar_month: &'static str,
    /// `"Sukla"` / `"Krishna"` (first word of `PAKSHA_LIST`, :588-590;
    /// tithi 16 still reads Sukla — quirk preserved).
    pub paksha: &'static str,
    pub tithi: &'static str,
    /// From the fn-local vasara list (:576) by vedic weekday.
    pub vasara: &'static str,
    pub nakshatra: &'static str,
    /// The verbatim template (:598-600) formatted with the fields.
    pub mantra: String,
}

const SANKALPA_VASARA_LIST: [&str; 7] = [
    "bAnu", "indhu", "bhaumya", "saumya", "guru", "bhrigu", "sthira",
];
const SANKALPA_RAASI_LIST: [&str; 12] = [
    "mEsha",
    "rishaba",
    "mithuna",
    "kataka",
    "simha",
    "kanyA",
    "thulA",
    "viruchiga",
    "dhanur",
    "makara",
    "kumbha",
    "meena",
];
const SANKALPA_RITU_LIST: [&str; 6] = [
    "vasantha", "greeshma", "varsha", "sharad", "hEmantha", "sisira",
];

/// `drik.ritu(maasa_index)` (drik.py:1377-1382): `(maasa_index - 1) // 2`
/// with Python floor division.
fn ritu_index(maasa_index: i64) -> i64 {
    (maasa_index - 1).div_euclid(2)
}

/// `_sankalpa_mantra(date, place, ritu_per_solar_tamil_month)`
/// (vratha.py:573-601), adapted: Python raises `NameError` at :586
/// (`place` is not its parameter name — `panchanga_place` is), would
/// then raise `TypeError` (samvatsara called with a duplicate
/// `zodiac`, :586 vs drik.py signature `(date, place, zodiac=0)`),
/// and `samvatsara` itself hits the sunset-loop bug in this env.
/// This port takes an instant `jd_ut` (pass local midnight to mirror
/// Python's `swe.julday(date, 0.0)` at :579 exactly) and computes the
/// intended fields via the panchanga crate (`lunar_month_at`,
/// `samvatsara_index_at`, sunset-based Tamil month). The
/// `YEAR_LIST[samvatsara - 1]` indexing (:586) is preserved with
/// wrap, as are the Phalguna (-1) lunar-month and ritu(-1) wraps and
/// the tithi-16 paksha quirk. `ritu_per_solar_tamil_month=None` in
/// Python defaults to `const.ritu_per_solar_tamil_month = True`
/// (const.py:637); here it is an explicit bool.
pub fn sankalpa_mantra<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    ritu_per_solar_tamil_month: bool,
) -> Result<SankalpaMantra, String> {
    let basics = jyotish_panchanga::panchanga_at(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let lm = jyotish_panchanga::lunar_month_at(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let maasa_index = lm.index as i64 - 1;
    let lunar_month = SANKALPA_RAASI_LIST[maasa_index.rem_euclid(12) as usize];
    let ritu_idx = if ritu_per_solar_tamil_month {
        let (sun_lon, _) = jyotish_panchanga::sun_moon_longitudes(eph, jd_ut)?;
        let tamil_1based = tamil_month_at(eph, &basics, sun_lon);
        ritu_index(tamil_1based as i64)
    } else {
        ritu_index(maasa_index + 1)
    };
    let ritu = SANKALPA_RITU_LIST[ritu_idx.rem_euclid(6) as usize];
    let sam_idx = jyotish_panchanga::samvatsara_index_at(eph, jd_ut, tz_hours)?;
    let samvatsara = jyotish_panchanga::SAMVATSARA_NAMES[(sam_idx - 1).rem_euclid(60) as usize];
    let tithi0 = basics.tithi_index as i64 - 1;
    let paksha: &'static str = if tithi0 > 15 { "Krishna" } else { "Sukla" };
    let tithi = TITHI_LIST_EN[tithi0.rem_euclid(30) as usize];
    let vasara = SANKALPA_VASARA_LIST[(basics.vaara % 7) as usize];
    let nakshatra = NAKSHATRA_LIST_EN[((basics.nakshatra_index.max(1) - 1) % 27) as usize];
    let solistice: &'static str = if !(3..=8).contains(&maasa_index) {
        "uttharAyanE "
    } else {
        "dakshiNAyanE "
    };
    let mantra = format!(
        "{samvatsara} nAma samvathsarE, {solistice} {ritu} rithou, {lunar_month} mAsE, {paksha} pakshE, {tithi} puNyathithou, {vasara} vAsara, {nakshatra} nakshatra yukthAyAm, asyAm amAvAsyAyAm  puNyakAlE darsa srardham thila tharppaNa roopENa adhya karishyE"
    );
    Ok(SankalpaMantra {
        samvatsara,
        solistice,
        ritu,
        lunar_month,
        paksha,
        tithi,
        vasara,
        nakshatra,
        mantra,
    })
}

/// One `tithi_pravesha` hit (Python `(date, t_time, end, tag)`, :640).
#[derive(Debug, Clone, PartialEq)]
pub struct TithiPravesha {
    pub date: (i64, u32, u32),
    /// Pravesha time as float local hours (may exceed 24 — Python
    /// returns the raw float hours, :639; its docstring example
    /// shows the GUI-formatted variant).
    pub pravesha_local_hours: f64,
    /// Tithi end local hours (same raw convention, :640).
    pub tithi_end_local_hours: f64,
    /// `search` tag for the hit (base tithi tag + ` / TamilMonth` +
    /// ` / ` empty-description suffix, vratha.py:462/:471 — the
    /// trailing separator is preserved).
    pub description: String,
}

/// Fractional hour of a JD in 0..24 (`jd_to_gregorian(jd)[3]`).
fn jd_fraction_hours(jd: f64) -> f64 {
    (jd + 0.5).rem_euclid(1.0) * 24.0
}

/// `utils.get_fraction` (utils.py:888-895) replica.
fn get_fraction(start_h: f64, end_h: f64, birth_h: f64) -> f64 {
    let mut tl = end_h - start_h;
    if start_h < 0.0 {
        tl = ((start_h.abs() / 24.0) as i64 + 1) as f64 * 24.0 + end_h - start_h;
    }
    ((end_h - birth_h) / tl).min(1.0)
}

/// Days advanced after a `tithi_dates` tithi hit when a single tithi
/// index is requested: `skip_days = 14` (vratha.py:186-188) plus the
/// loop's unconditional `+1` (:202, :214).
const TITHI_PRAVESHA_SKIP_DAYS: i64 = 15;

/// Fixed local clock hour of the `tithi_dates` daily sample: 30
/// minutes after the search start date's sunrise
/// (`sunrise(...)[0] + 0.5`, vratha.py:173-174) reused for every
/// sampled date (`swe.julday(y, m, d, sunrise_hours)`, :183-184).
/// `drik.tithi` subtracts the timezone from that wall-clock-as-UT JD
/// (drik.py:688), so the effective sampling instant is sunrise + 0.5
/// local hours. The start date is anchored at local noon so the
/// returned sunrise belongs to that nominal date, as Python's
/// `sunrise(jd, place)` does by extracting the date from `jd`.
fn tithi_pravesha_sample_hour<E: Ephemeris>(
    eph: &E,
    start_jdn: i64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<f64, String> {
    let local_noon_ut = start_jdn as f64 - tz_hours / 24.0;
    let midnight_ut = local_midnight_jd_ut(local_noon_ut, tz_hours);
    let sunrise_ut =
        jyotish_panchanga::sunrise_jd_ut(eph, local_noon_ut, lat_deg, lon_deg, tz_hours)?;
    Ok(local_hours(sunrise_ut, midnight_ut) + 0.5)
}

/// Tamil solar month (1..=12) of a local calendar date, mirroring
/// `tamil_solar_month_and_date(date, place)`'s default
/// `FLEXIBLE_METHOD`: sidereal Sun sign at that date's sunset
/// (const.py:1331-1332, drik.py:2310, :2324-2328). Anchored at local
/// noon so the date's sunrise/sunset are the nominal date's.
fn tamil_month_for_date<E: Ephemeris>(
    eph: &E,
    jdn: i64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<u32, String> {
    let local_noon_ut = jdn as f64 - tz_hours / 24.0;
    let basics = jyotish_panchanga::panchanga_at(eph, local_noon_ut, lat_deg, lon_deg, tz_hours)?;
    let (sun_lon, _) = jyotish_panchanga::sun_moon_longitudes(eph, local_noon_ut)?;
    Ok(tamil_month_at(eph, &basics, sun_lon))
}

/// `tithi_pravesha(birth_date, birth_time, birth_place, year_number,
/// ±30d)` (vratha.py:602-641), adapted from the `search`-based
/// original to direct daily sampling: window is
/// `[Date(year, birth_m, birth_d) - window, +2*window)` (:623-625).
///
/// Sampling mirrors `tithi_dates` (:171-215) exactly: the start
/// date's `sunrise(...)[0] + 0.5` local hours is used as a fixed clock
/// hour for every sample (:173-174, :183-184). `drik.tithi` subtracts
/// the timezone from that wall-clock-as-UT JD (drik.py:688), so the
/// effective instant is **sunrise + 0.5 h local** on each sampled
/// date. Each sample checks the current tithi, then — when the
/// current tithi ends before 24:00 — the next tithi of the same
/// sample date (`tithi()` appends it when `ret[2] < 24`,
/// drik.py:713-718; `tithi_dates` reads it at vratha.py:203-213).
/// After a tithi hit the loop skips `skip_days = 14` (single tithi
/// index, :186-188) plus the unconditional one day (:202/:214). The
/// Tamil (solar) month filter is applied afterwards, as in `search`
/// (:449-466), so a tithi hit in the wrong month still consumes its
/// skip.
///
/// Endpoints use [`jyotish_panchanga::tithi_window_at`], the port of
/// `drik.tithi`'s default planet-speed path
/// (`const.use_planet_speed_for_panchangam_end_timings = True`,
/// const.py:1312; drik.py:684-718), because `tithi_pravesha`'s
/// interpolation is defined on those Python float-hour endpoints.
/// Pravesha time interpolates the birth fraction within the tithi
/// exactly as :629/:636-639 (with the
/// `start > 23.99 -> len += 24` adjustment, :637-638).
/// `year_number` of `None` or `<= birth year` falls back to the
/// current local year (:620-621).
// Python arity (birth_date, birth_time, birth_place, year_number,
// window) plus the ephemeris and the split place fields.
#[allow(clippy::too_many_arguments)]
pub fn tithi_pravesha<E: Ephemeris>(
    eph: &E,
    birth_date: (i64, u32, u32),
    birth_time_hours: f64,
    tz_hours: f64,
    lat_deg: f64,
    lon_deg: f64,
    year_number: Option<i64>,
    window_days: i64,
) -> Result<Vec<TithiPravesha>, String> {
    let current_year = {
        #[cfg(not(target_arch = "wasm32"))]
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        #[cfg(target_arch = "wasm32")]
        let secs = js_sys::Date::now() / 1000.0;
        let jd_ut = secs / 86400.0 + 2440587.5;
        gregorian_ymd_from_jd_local(jd_ut + tz_hours / 24.0).0
    };
    let year = match year_number {
        Some(y) if y > birth_date.0 => y,
        _ => current_year,
    };
    let start_jdn = jdn_from_civil(year, birth_date.1, birth_date.2) - window_days;
    let end_jdn = start_jdn + 2 * window_days;
    // Birth tithi + fraction within it (vratha.py:627-629).
    let birth_jdn = jdn_from_civil(birth_date.0, birth_date.1, birth_date.2);
    let jd_local_birth = birth_jdn as f64 - 0.5 + birth_time_hours / 24.0;
    let jd_ut_birth = jd_local_birth - tz_hours / 24.0;
    let birth_midnight_ut = birth_jdn as f64 - 0.5 - tz_hours / 24.0;
    let birth_window =
        jyotish_panchanga::tithi_window_at(eph, jd_ut_birth, lat_deg, lon_deg, tz_hours)?;
    let birth_tithi = birth_window.index;
    let t_frac = get_fraction(
        local_hours(birth_window.start_jd_ut, birth_midnight_ut),
        local_hours(birth_window.end_jd_ut, birth_midnight_ut),
        jd_fraction_hours(jd_local_birth),
    );
    let birth_tamil = tamil_month_for_date(eph, birth_jdn, tz_hours, lat_deg, lon_deg)?;

    // Fixed `tithi_dates` sample hour (vratha.py:173-174, :183-184).
    let sample_hour = tithi_pravesha_sample_hour(eph, start_jdn, tz_hours, lat_deg, lon_deg)?;

    let mut out = Vec::new();
    let mut jdn = start_jdn;
    while jdn < end_jdn {
        let midnight_ut = jdn as f64 - 0.5 - tz_hours / 24.0;
        let sample_ut = midnight_ut + sample_hour / 24.0;
        let window =
            jyotish_panchanga::tithi_window_at(eph, sample_ut, lat_deg, lon_deg, tz_hours)?;
        let start_h = local_hours(window.start_jd_ut, midnight_ut);
        let end_h = local_hours(window.end_jd_ut, midnight_ut);
        // Current tithi first; then the next tithi appended by
        // `tithi()` when the current one ends before 24:00
        // (drik.py:713-718, vratha.py:203-213).
        let hit = if window.index == birth_tithi {
            Some((start_h, end_h))
        } else if end_h < 24.0 && (window.index % 30) + 1 == birth_tithi {
            let next_start_ut = sample_ut + end_h / 24.0;
            let next_window =
                jyotish_panchanga::tithi_window_at(eph, next_start_ut, lat_deg, lon_deg, tz_hours)?;
            (next_window.index == birth_tithi)
                .then(|| (end_h, local_hours(next_window.end_jd_ut, midnight_ut)))
        } else {
            None
        };
        if let Some((s_h, e_h)) = hit {
            // search's Tamil-month filter runs after tithi_dates, so
            // the skip applies even when the month does not match
            // (vratha.py:449-466, :202/:214).
            if tamil_month_for_date(eph, jdn, tz_hours, lat_deg, lon_deg)? == birth_tamil {
                let mut t_len = e_h - s_h;
                if s_h > 23.99 {
                    t_len += 24.0;
                }
                let description = format!(
                    "{} / {} / ",
                    base_tag(birth_tithi, None),
                    TAMIL_MONTH_NAMES_EN[((birth_tamil.max(1) - 1) % 12) as usize]
                );
                out.push(TithiPravesha {
                    date: gregorian_ymd_from_jd_local(jdn as f64),
                    pravesha_local_hours: e_h - t_frac * t_len,
                    tithi_end_local_hours: e_h,
                    description,
                });
            }
            jdn += TITHI_PRAVESHA_SKIP_DAYS;
        } else {
            jdn += 1;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jyotish_ephem::Ephemeris;
    use std::collections::BTreeSet;

    const SUN_ID: u8 = 0;
    const MOON_ID: u8 = 1;

    /// Linear-motion stub anchored at the Delhi-1990 vector instant
    /// (same anchor as jyotish-panchanga's tests): Sun at the mean
    /// rate, Moon at its mean rate. Elongation rate 12.1907°/d.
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

    const DELHI_JD0: f64 = 2447892.794444; // 1990-01-01 12:34 IST
    fn delhi_linear() -> LinearEphemeris {
        LinearEphemeris {
            jd0: DELHI_JD0,
            sun0: 256.889783,
            moon0: 306.782481,
        }
    }

    fn names_at(eph: &LinearEphemeris, jd_ut: f64) -> Vec<VrathaObservance> {
        vrathas_for_date(eph, jd_ut, 5.5, 28.6139, 77.209).unwrap()
    }

    fn name_set(obs: &[VrathaObservance]) -> BTreeSet<&'static str> {
        obs.iter().map(|o| o.name).collect()
    }

    #[test]
    fn gregorian_ymd_known_dates() {
        assert_eq!(gregorian_ymd_from_jd_local(2447892.5), (1990, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2451545.0), (2000, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2440587.5), (1970, 1, 1));
        assert_eq!(gregorian_ymd_from_jd_local(2461040.5), (2025, 12, 31));
        let cases: &[(i64, u32, u32)] = &[
            (1800, 1, 1),
            (1900, 3, 1),
            (1990, 1, 1),
            (2000, 2, 29),
            (2100, 3, 1),
            (2399, 12, 31),
        ];
        for &(y, m, d) in cases {
            let exact = jyotish_panchanga::civil_day_number(y as u64, m as u64, d as u64);
            assert_eq!(jdn_from_civil(y, m, d), exact as i64 + 1_721_120);
            assert_eq!(
                jd_local_from_ymd(y, m, d),
                exact as f64 + 1_721_120.0 - 0.5
            );
            assert_eq!(gregorian_ymd_from_jd_local(jd_local_from_ymd(y, m, d)), (y, m, d));
        }
    }

    #[test]
    fn stub_no_observance_at_anchor_instant() {
        // At DELHI_JD0 the linear stub has elongation 49.89° (tithi 5),
        // yoga 16, Sun in Sagittarius (Tamil month 9): no rule fires.
        let obs = names_at(&delhi_linear(), DELHI_JD0);
        assert!(obs.is_empty(), "expected no observances, got {obs:?}");
    }

    #[test]
    fn stub_sashti_then_pradosham_tags_and_windows() {
        let eph = delhi_linear();
        // +1.0 d: elongation 62.08° -> tithi 6 (Shasti segments
        // [60,72)); Python tag: "Sukla Paksha / Shasti / Sashti".
        let obs = names_at(&eph, DELHI_JD0 + 1.0);
        let sashti = obs
            .iter()
            .find(|o| o.name == "sashti")
            .expect("sashti must fire at tithi 6");
        assert_eq!(sashti.tag, "Sukla Paksha / Shasti / Sashti");
        assert_eq!(sashti.tithi_index, Some(6));
        // Window brackets the instant (relative to local midnight).
        let (s, e) = (
            sashti.start_local_hours.unwrap(),
            sashti.end_local_hours.unwrap(),
        );
        assert!(s < 24.0 && e > s, "window {s}..{e}");

        // +8.0 d: elongation 147.4° -> tithi 13 (Thirayodasi segment
        // [144,156)); local date 1990-01-09 (Tuesday, vaara 2) with
        // the linear stub. Pradosham fires; oracle-style tag mirrors
        // `pradosham_dates` (weekday name from PRADOSHA_LIST).
        let jd = DELHI_JD0 + 8.0;
        let obs = names_at(&eph, jd);
        let pra = obs
            .iter()
            .find(|o| o.name == "pradosham")
            .expect("pradosham must fire at tithi 13");
        assert_eq!(pra.date, (1990, 1, 9));
        assert_eq!(pra.vaara, 2); // Tuesday
        assert_eq!(pra.tag, "Bhauma Pradosham / Sukla Paksha / Thirayodasi");
        assert_eq!(pra.tithi_index, Some(13));
        // Python-formula mirror (vratha.py:164-165): start/end are the
        // corrected local sunset hour + tz ∓1.5.
        let sunset = pra.sunset_local_hours.expect("stub sunset exists");
        let start = pra.start_local_hours.unwrap();
        let end = pra.end_local_hours.unwrap();
        assert!((start - (sunset + 5.5 - 1.5)).abs() < 1e-9);
        assert!((end - (sunset + 5.5 + 1.5)).abs() < 1e-9);
        assert!((17.0..19.0).contains(&sunset), "sunset hour {sunset}");
    }

    #[test]
    fn stub_purvedyu_tamil_rule() {
        // +17.0 d: elongation 257.13° -> tithi 22 (Krishna Sapthami);
        // Sun 273.65° in Capricorn -> Tamil month 10 (Thai). The
        // ashtaka table's (22, 10) pair fires purvedyu — mirroring
        // Delhi Jan-1990 oracle tag "Krishna Paksha / Sapthami / Thai
        // / Purvedyu / Ashtaka" (1990-01-17 in Python's sampling).
        let obs = names_at(&delhi_linear(), DELHI_JD0 + 17.0);
        assert_eq!(name_set(&obs), BTreeSet::from(["purvedyu"]));
        let o = &obs[0];
        assert_eq!(
            o.tag,
            "Krishna Paksha / Sapthami / Thai / Purvedyu / Ashtaka"
        );
        assert_eq!(o.tithi_index, Some(22));
        assert_eq!(o.tamil_month, Some(10));
    }

    #[test]
    fn stub_sankranti_on_capricorn_entry_date() {
        // Linear Sun reaches 270° (Capricorn entry) at DELHI_JD0+13.302d
        // (local 1990-01-14 evening IST). At +13.35d the crossing is
        // earlier the same local date -> sankranti fires (and nothing
        // else: tithi 18, yoga 3, Tamil month 10).
        let obs = names_at(&delhi_linear(), DELHI_JD0 + 13.35);
        assert_eq!(name_set(&obs), BTreeSet::from(["sankranti"]));
        assert_eq!(obs[0].tag, "\u{2651}\u{fe0e}Capricorn Sankranti");
        assert_eq!(obs[0].date, (1990, 1, 14));
    }

    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_day_search_matches_jan1990_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let mut got: Vec<(i64, u32, u32, String, String)> = Vec::new();
        for day in 1..=31u32 {
            for o in vrathas_for_day(&eph, (1990, 1, day), 5.5, 28.6139, 77.209).unwrap() {
                got.push((o.date.0, o.date.1, o.date.2, o.name.to_string(), o.tag));
            }
        }
        // Oracle `special_vratha_dates` single-key runs for Delhi Jan-1990
        // (keys with admissible data; sankranti tag from vratha.py's
        // RAASI_LIST + next_sankranti_date = Jan 14 Capricorn).
        let expected: &[(&str, u32, &str)] = &[
            ("sashti", 2, "Sukla Paksha / Shasti / Sashti"),
            ("durgashtami", 4, "Sukla Paksha / Astami / Durgashtami"),
            ("ekadhashi", 6, "Sukla Paksha / Egadhasi / Ekadhashi"),
            ("pradosham", 8, "Soma Pradosham / Sukla Paksha / Thirayodasi"),
            ("pournami", 10, "Sukla Paksha / Pournami / Full Moon"),
            ("sathyanarayana_puja", 10, "Sukla Paksha / Pournami / Sathyanarayana Puja"),
            ("sankatahara_chathurthi", 14, "Krishna Paksha / Chathurthi / Sankatahara Chathurthi"),
            ("purvedyu", 17, "Krishna Paksha / Sapthami / Thai / Purvedyu / Ashtaka"),
            ("ashtaka", 18, "Krishna Paksha / Ashtami / Thai / Ashtaka / Ashtaka"),
            ("kaalashtami", 18, "Krishna Paksha / Ashtami / Kaalashtami"),
            ("anuvashtaka", 19, "Krishna Paksha / Navami / Thai / Anuvashtaka / Ashtaka"),
            ("ekadhashi", 21, "Krishna Paksha / Egadhasi / Ekhadhashi"),
            ("pradosham", 24, "Budha Pradosham / Krishna Paksha / Thirayodasi"),
            ("shivarathri", 25, "Krishna Paksha / Sathuradasi / Shivarathri"),
            ("amavasya", 26, "Krishna Paksha / Amavasai / New Moon"),
            ("chandra_dharshan", 27, "Chandra Dharshan / Sukla Paksha / Prathamai"),
            ("moondraam_pirai", 28, "Moon Third Phase / Sukla Paksha / Thiruthiyai"),
        ];
        let mut problems = Vec::new();
        for (name, day, tag) in expected {
            // ekadhashi tag in oracle uses 'Ekadhashi' suffix; the
            // Krishna instance observed 1990-01-21 uses same suffix
            // (asserted below via normalized check).
            let found = got
                .iter()
                .any(|(y, m, d, n, t)| *y == 1990 && *m == 1 && d == day && n == name && (t == tag || (name == &"ekadhashi" && t.ends_with("/ Ekadhashi"))));
            if !found {
                problems.push(format!("missing {name} on 1990-01-{day:02}: expected tag {tag}"));
            }
        }
        if !problems.is_empty() {
            eprintln!("got total {}", got.len());
            for row in &got {
                eprintln!("  {row:?}");
            }
            panic!("vratha day-search mismatches: {problems:#?}");
        }
        // Bogus Jan-2 srartha from instant sampling must be gone; Jan-3
        // srartha (midnight sample) is expected (yoga 17/27 held then).
        assert!(!got
            .iter()
            .any(|(_, _, d, n, _)| *d == 2 && n == "srartha"));
    }

    /// Real-ephemeris oracle comparison (opt-in): Delhi Jan-1990
    /// observance name-set vs the Python oracle read-only run    /// Real-ephemeris oracle comparison (opt-in): Delhi Jan-1990
    /// observance name-set vs the Python oracle read-only run
    /// (`vratha.special_vratha_dates(place, 1990-01-01, 1990-01-31, key)`
    /// per key, Lahiri/Mean, language 'en'):
    ///   pradosham Jan 8 ("Ravi Pradosham / Sukla Paksha / Thirayodasi")
    ///     & Jan 24 (Bhauma, Krishna Thirayodasi);
    ///   ekadhashi Jan 6 & Jan 21; amavasya Jan 26; pournami Jan 10;
    ///   sashti Jan 2; sankatahara_chathurthi Jan 14; shivarathri
    ///   Jan 25; chandra_dharshan Jan 27; moondraam_pirai Jan 28;
    ///   ashtaka entries Jan 17 (purvedyu), Jan 18 (ashtaka),
    ///   Jan 19 (anuvashtaka); sathyanarayana_puja Jan 10;
    ///   durgashtami Jan 4; kaalashtami Jan 18;
    ///   srartha yogas (yoga_dates [17,27]) Jan 3, Jan 11, Jan 28.
    ///   vinayaka/manvaadhi/yugadhi: no entries; mahalaya_paksha: [].
    /// `sankranti` is expected from `drik.next_sankranti_date_from_jd`
    /// (1990-01-14 09:23 UT, Capricorn): vratha's own `sankranti_dates`
    /// and the CSV `get_festivals_of_the_day` path error in the oracle
    /// environment (`seplm48.se1` not found).
    /// Requires the PyJHora .se1 directory via env var, e.g.
    /// `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    /// Run with: `cargo test --manifest-path crates/jyotish-vratha/Cargo.toml -- --ignored --nocapture`
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_delhi_jan1990_name_set_matches_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        // Sample every 6 h across local January 1990 (dense sampling
        // recovers the Python range-search name set; see module docs).
        let jan1_local_midnight_ut = 2447892.5 - 5.5 / 24.0;
        let mut names: BTreeSet<&'static str> = BTreeSet::new();
        for i in 0..(31 * 4 + 4) {
            let jd = jan1_local_midnight_ut + 0.5 + (i as f64) * 0.25;
            for o in vrathas_for_date(&eph, jd, 5.5, 28.6139, 77.209).unwrap() {
                names.insert(o.name);
            }
        }
        let expected: BTreeSet<&str> = [
            "pradosham",
            "sankranti",
            "amavasya",
            "pournami",
            "ekadhashi",
            "sashti",
            "sankatahara_chathurthi",
            "shivarathri",
            "chandra_dharshan",
            "moondraam_pirai",
            "srartha",
            "purvedyu",
            "ashtaka",
            "anuvashtaka",
            "sathyanarayana_puja",
            "durgashtami",
            "kaalashtami",
        ]
        .into_iter()
        .collect();
        assert_eq!(names, expected);
    }

    #[test]
    fn festival_rows_parsed() {
        // Embedded copy integrity: 337 data rows, per-type counts
        // exact, full source header set present.
        let rows = festival_rows();
        assert_eq!(rows.len(), 337);
        let count_t = |t: i32| rows.iter().filter(|r| r.calendar_type == t).count();
        assert_eq!(count_t(0), 107);
        assert_eq!(count_t(1), 24);
        assert_eq!(count_t(2), 134);
        assert_eq!(count_t(4), 72);
        assert!(rows.iter().any(|r| r.name == "English New Year"));
        let header = &parse_csv_records(FESTIVAL_CSV)[0];
        let header_set: BTreeSet<&str> = header
            .iter()
            .map(|h| h.trim().trim_start_matches('\u{feff}'))
            .collect();
        let expected: BTreeSet<&str> = [
            "Festival_name",
            "Tithi",
            "Nakshatra",
            "month",
            "day",
            "weekday",
            "adhik_maasa",
            "calendar_type",
            "icon_file",
            "Festival_en",
            "Festival_ta",
            "Festival_te",
            "Festival_ka",
            "Festival_hi",
            "Festival_ml",
        ]
        .into_iter()
        .collect();
        assert_eq!(header_set, expected);
    }

    #[test]
    fn festival_matching_fabricated_jan1_context() {
        // Oracle criteria for Delhi 1990-01-01 local noon (recorded):
        // Tithi [5], Nakshatra [23,24], weekday 2 (Monday+1);
        // solar (9,17), amanta (10,4), purnimantha (10,19),
        // gregorian (1,1); adhik false.
        let ctx = FestivalContext {
            tithis: vec![5],
            nakshatras: vec![23, 24],
            weekday: 2,
            solar: FestivalCalendarDate {
                month: 9,
                day: 17,
                adhik_maasa: false,
            },
            lunar_amanta: FestivalCalendarDate {
                month: 10,
                day: 4,
                adhik_maasa: false,
            },
            lunar_purnimantha: FestivalCalendarDate {
                month: 10,
                day: 19,
                adhik_maasa: false,
            },
            gregorian: FestivalCalendarDate {
                month: 1,
                day: 1,
                adhik_maasa: false,
            },
        };
        assert_eq!(
            festivals_for_context(&ctx, None),
            vec![
                "English New Year",
                "Margazhi Bhajans/Thiruvempavai",
                "Parva Tithi",
                "Shoonya Tithi"
            ]
        );
        // festival_name_contains filter (case-insensitive).
        assert_eq!(
            festivals_for_context(&ctx, Some("parva")),
            vec!["Parva Tithi"]
        );
        assert!(festivals_for_context(&ctx, Some("no such festival")).is_empty());
    }

    #[test]
    fn stub_festivals_smoke_english_new_year() {
        // Linear stub at local noon 1990-01-01 (jd_ut = local JD
        // 2447893.0 - 5.5/24). The Gregorian row matches on local
        // date alone, robust to stub sunrise/tithi drift.
        let eph = delhi_linear();
        let jd_ut = 2447893.0 - 5.5 / 24.0;
        let names = festivals_for_date(&eph, jd_ut, 5.5, 28.6139, 77.209).unwrap();
        assert!(
            names.contains(&"English New Year".to_string()),
            "expected English New Year in {names:?}"
        );
        let (obs, fest) =
            vrathas_for_date_with_festivals(&eph, jd_ut, 5.5, 28.6139, 77.209).unwrap();
        assert!(fest.contains(&"English New Year".to_string()));
        let _ = obs;
    }

    #[test]
    fn polar_festivals_degrade_without_sunrise() {
        // BUG-48: at lat 80 in late December there is no sunrise, but
        // festivals_for_date promises a lunar-month instant-anchor
        // fallback rather than propagating the sunrise error. Christmas
        // is a Gregorian-date row, so it must still be found.
        let eph = delhi_linear();
        let jd_ut = DELHI_JD0 - 7.0; // 1989-12-25 12:34 IST
        assert!(
            jyotish_panchanga::sunrise_jd_ut(&eph, jd_ut, 80.0, 77.209, 5.5).is_err(),
            "test date must be a polar no-sunrise date"
        );
        let lm = jyotish_panchanga::lunar_month_from_anchor(
            &eph, jd_ut, 80.0, 77.209, 5.5,
        )
        .unwrap();
        assert!(lm.index <= 11, "unexpected lunar month {lm:?}");
        let ctx = festival_context(&eph, jd_ut, 5.5, 80.0, 77.209).unwrap();
        assert_eq!(ctx.gregorian.month, 12);
        assert_eq!(ctx.gregorian.day, 25);
        assert!((1..=12).contains(&ctx.lunar_amanta.month));
        assert!((1..=12).contains(&ctx.solar.month));
        assert!(ctx.solar.day >= 1);
        let names = festivals_for_date(&eph, jd_ut, 5.5, 80.0, 77.209).unwrap();
        assert!(
            names.contains(&"Christmas".to_string()),
            "polar festivals_for_date missing Christmas: {names:?}"
        );
        let between = festivals_between_dates(
            &eph,
            (1989, 12, 24),
            (1989, 12, 26),
            5.5,
            80.0,
            77.209,
        )
        .unwrap();
        assert!(between
            .iter()
            .any(|(date, names)| *date == (1989, 12, 25)
                && names.contains(&"Christmas".to_string())));
    }

    /// Real-ephemeris CSV festival comparison (opt-in): Delhi
    /// Jan-1990 per-day lists at local noon vs the shimmed-oracle run
    /// (`vratha.get_festivals_of_the_day` with an in-process shim for
    /// the `_convert_to_tamil_date_and_time` JD/hours bug —
    /// unpatched Python raises; see module docs). Recorded oracle
    /// (local noon, Festival_en order):
    ///   Jan 1: English New Year, Margazhi Bhajans/Thiruvempavai,
    ///     Parva Tithi, Shoonya Tithi
    ///   Jan 4: Baanadha Ashtami, Durga Ashtami,
    ///     Margazhi Bhajans/Thiruvempavai, Parva Tithi
    ///   Jan 6: Epiphany, Margazhi Bhajans/Thiruvempavai,
    ///     Pausha Putrada Ekadashi, Vaikunta Ekadasi
    ///   Jan 8: Margazhi Bhajans/Thiruvempavai, Pradosham, Sompad Tithi
    ///   Jan 9: Arudra Darshan, Margazhi Bhajans/Thiruvempavai,
    ///     Parva Tithi, Pradosham
    ///   Jan 10: Arudra Darshan, Margazhi Bhajans/Thiruvempavai,
    ///     Parva Tithi, Pausha Purnima, Shakambari Purnima
    ///   Jan 14: Lambodara Sankashti/Sankatahara Chathurthi,
    ///     Makara  Sankranthi, Makara  ViLakku, Pongal
    ///   Jan 15: Indian Army Day, Maattu Pongal; Jan 16: Kaanum Pongal
    ///   Jan 17: Purvedyu Sratha tithi Sratha tithi, Shoonya Tithi
    ///   Jan 18: Ashtaka Sratha tithi Sratha tithi, Kaalashtami,
    ///     Parva Tithi, Purvedyu Sratha tithi Sratha tithi, Shoonya Tithi
    ///   Jan 21: Shattila Ekadashi; Jan 23: Netaji ... Jayanti / ...
    ///   Jan 24: Pradosham
    ///   Jan 25: India Tourism Day, Parva Tithi, Poush Sankranti
    ///   Jan 26: Poush Sankranti, Republic Day; Jan 27: (none)
    ///   Jan 28/29: Third Crescent
    ///   Jan 30: Martyrs' Day (Shaheed Diwas), Parva Tithi,
    ///     Saraswati Puja, Shoonya Tithi, Vasant Panchami
    ///   Jan 31: Parva Tithi, Saraswati Puja, Shoonya Tithi,
    ///     Vasant Panchami
    ///   (Jan 2,3,5,11: Margazhi Bhajans/Thiruvempavai only;
    ///    Jan 7 adds Pausha Putrada Ekadashi/Sompad/Vaikunta;
    ///    Jan 12 adds National Youth Day; Jan 13 adds Bogi Pandigai;
    ///    Jan 19/20/22/29/31 partials as recorded in the oracle run.)
    /// Requires JHORA_EPHE_DIR pointing at PyJHora .se1 files.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_delhi_jan1990_festivals_match_oracle() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let got = festivals_between_dates(&eph, (1990, 1, 1), (1990, 1, 31), 5.5, 28.6139, 77.209)
            .unwrap();
        assert_eq!(got.len(), 31);
        let day = |d: u32| -> &Vec<String> {
            assert_eq!(got[(d - 1) as usize].0, (1990, 1, d));
            &got[(d - 1) as usize].1
        };
        assert_eq!(
            day(1).iter().map(String::as_str).collect::<Vec<_>>(),
            vec![
                "English New Year",
                "Margazhi Bhajans/Thiruvempavai",
                "Parva Tithi",
                "Shoonya Tithi"
            ]
        );
        assert_eq!(
            day(14).iter().map(String::as_str).collect::<Vec<_>>(),
            vec![
                "Lambodara Sankashti/Sankatahara Chathurthi",
                "Makara  Sankranthi",
                "Makara  ViLakku",
                "Pongal"
            ]
        );
        assert!(day(9).iter().any(|x| x == "Arudra Darshan"), "Jan 9: {:?}", day(9));
        assert!(day(13).iter().any(|x| x == "Bogi Pandigai"), "Jan 13: {:?}", day(13));
        assert!(day(27).is_empty(), "Jan 27 oracle empty, got {:?}", day(27));
        assert_eq!(
            day(30).iter().map(String::as_str).collect::<Vec<_>>(),
            vec![
                "Martyrs' Day (Shaheed Diwas)",
                "Parva Tithi",
                "Saraswati Puja",
                "Shoonya Tithi",
                "Vasant Panchami"
            ]
        );
        // Spot dates beyond January (same oracle run).
        let apr14 =
            festivals_between_dates(&eph, (1990, 4, 14), (1990, 4, 14), 5.5, 28.6139, 77.209)
                .unwrap();
        assert!(
            apr14[0].1.contains(&"Tamil New Year".to_string()),
            "{:?}",
            apr14[0].1
        );
        assert!(apr14[0].1.contains(&"Mesha  Sankranthi".to_string()));
    }

    /// All-planet linear stub for conjunction tests (Delhi-1990
    /// anchored longitudes, mean rates).
    struct AllLinearEphemeris {
        jd0: f64,
        lons: [f64; 7],
        rates: [f64; 7],
    }

    impl Ephemeris for AllLinearEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            let p = planet as usize;
            if p < 7 {
                Ok(self.lons[p] + self.rates[p] * (jd_ut - self.jd0))
            } else {
                Err(format!("unexpected planet id {planet}"))
            }
        }
    }

    fn delhi_all_linear() -> AllLinearEphemeris {
        AllLinearEphemeris {
            jd0: DELHI_JD0,
            lons: [
                256.889783, 306.782481, 226.144113, 272.007354, 71.452499, 282.526930, 261.919973,
            ],
            rates: [
                0.98564736, 13.176358, 0.52402, 4.09232, 0.08310, 1.60215, 0.03344,
            ],
        }
    }

    #[test]
    fn stub_nakshathra_dates_jan1() {
        // Linear Moon at local midnight 1990-01-01: lon ~299.9 ->
        // nakshatra 23 (Avittam, segment [296.67, 310)); segment
        // started before midnight (start < 0) and ends after.
        let eph = delhi_linear();
        let hits = nakshatra_dates(
            &eph,
            (1990, 1, 1),
            Some((1990, 1, 31)),
            5.5,
            28.6139,
            77.209,
            &[23],
        )
        .unwrap();
        assert!(!hits.is_empty());
        assert_eq!(hits[0].date, (1990, 1, 1));
        assert_eq!(hits[0].nakshatra_index, 23);
        assert_eq!(hits[0].name, "Avittam");
        assert!(hits[0].start_local_hours < 0.0, "{:?}", hits[0]);
        assert!(hits[0].end_local_hours > 0.0 && hits[0].end_local_hours < 30.0);
    }

    #[test]
    fn stub_conjunctions_mercury_venus() {
        // Mercury (272.01, +4.092/d) catches Venus (282.53, +1.602/d):
        // separation < 5 deg around local 1990-01-06 (diff ~0.6 deg
        // at that local midnight). Mars..Saturn pairs only.
        let eph = delhi_all_linear();
        let hits = conjunctions(
            &eph,
            (1990, 1, 1),
            (1990, 1, 31),
            5.5,
            28.6139,
            77.209,
            5.0,
            false,
        )
        .unwrap();
        let jan6 = hits
            .iter()
            .find(|h| h.date == (1990, 1, 6))
            .expect("Mercury-Venus conjunction on Jan 6");
        assert_eq!(jan6.pairs, vec![ConjunctionPair::Pair(3, 5)]);
        // Same-house at local midnight Jan 1 (stub): Sun, Mercury
        // (269.9 deg, just inside Sagittarius) and Saturn share
        // sign 8; Venus is alone in Capricorn.
        let same = conjunctions(
            &eph,
            (1990, 1, 1),
            (1990, 1, 2),
            5.5,
            28.6139,
            77.209,
            30.0,
            true,
        )
        .unwrap();
        assert_eq!(same.len(), 1);
        assert!(same[0].pairs.contains(&ConjunctionPair::SameHouse {
            sign: 8,
            pair: (0, 6)
        }));
        assert!(same[0].pairs.contains(&ConjunctionPair::SameHouse {
            sign: 8,
            pair: (3, 6)
        }));
    }

    #[test]
    fn stub_sankalpa_mantra_matches_oracle_string() {
        // Oracle (shimmed) mantra for Delhi 1990-01-01 at local
        // midnight; linear stub tracks the real Sun/Moon there.
        let eph = delhi_linear();
        let jd_ut_midnight = 2447892.5 - 5.5 / 24.0;
        let m = sankalpa_mantra(&eph, jd_ut_midnight, 5.5, 28.6139, 77.209, true).unwrap();
        assert_eq!(m.samvatsara, "Vibhava");
        assert_eq!(m.lunar_month, "makara");
        assert_eq!(m.ritu, "hEmantha");
        assert_eq!(m.paksha, "Sukla");
        assert_eq!(m.tithi, "Chathurthi");
        assert_eq!(m.vasara, "bAnu");
        assert_eq!(m.nakshatra, "Avittam");
        assert_eq!(
            m.mantra,
            "Vibhava nAma samvathsarE, uttharAyanE  hEmantha rithou, makara mAsE, Sukla pakshE, Chathurthi puNyathithou, bAnu vAsara, Avittam nakshatra yukthAyAm, asyAm amAvAsyAyAm  puNyakAlE darsa srardham thila tharppaNa roopENa adhya karishyE"
        );
    }

    #[test]
    fn stub_tithi_pravesha_properties() {
        // Birth at the Delhi anchor (tithi 5, Tamil month 9 at
        // sunset). Window for year 1991: [1990-12-02, 1991-01-31).
        // Linear-stub elongation repeats every ~29.53 d, so tithi-5 +
        // month-9 hits occur inside the window; descriptions carry
        // the search tag shape.
        let eph = delhi_linear();
        let hits = tithi_pravesha(
            &eph,
            (1990, 1, 1),
            12.0 + 34.0 / 60.0,
            5.5,
            28.6139,
            77.209,
            Some(1991),
            30,
        )
        .unwrap();
        assert!(!hits.is_empty(), "expected pravesha hits in window");
        for h in &hits {
            assert!(h.date >= (1990, 12, 2) && h.date < (1991, 1, 31), "{h:?}");
            assert!(h.description.ends_with("Maargazhi / "), "{h:?}");
            assert!(h.pravesha_local_hours.is_finite());
        }
    }

    /// Real-ephemeris spot checks vs recorded oracle values:
    /// tithi_pravesha Delhi birth 1990-01-01 12:34 year 1991 ->
    /// ((1990,12,21), 22.979579181379414, 44.395927455757594,
    /// "Sukla Paksha / Panchami / Maargazhi / ") (unshimmed Python);
    /// conjunctions sep<5 Jan-1990 include (3,6) on Jan 8;
    /// nakshathra_dates [23] includes the (1990,1,28) sample-date
    /// Avittam (Python reports 1990-01-27 via its negative-`ends_at`
    /// adjustment at vratha.py:238-242, which this port documents as
    /// not reproduced; the Jan-1 sample is likewise 1990-01-01 here
    /// vs Python's 1989-12-31);
    /// sankalpa mantra at local midnight 1990-01-01 equals the
    /// shimmed oracle string (see stub test for the text).
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_remaining_entries_spot_checks() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let tp = tithi_pravesha(
            &eph,
            (1990, 1, 1),
            12.0 + 34.0 / 60.0,
            5.5,
            28.6139,
            77.209,
            Some(1991),
            30,
        )
        .unwrap();
        assert_eq!(tp.len(), 1, "{tp:?}");
        assert_eq!(tp[0].date, (1990, 12, 21));
        assert!(
            (tp[0].pravesha_local_hours - 22.979579181379414).abs() < 0.01,
            "{tp:?}"
        );
        assert!(
            (tp[0].tithi_end_local_hours - 44.395927455757594).abs() < 0.01,
            "{tp:?}"
        );
        let hits = conjunctions(
            &eph,
            (1990, 1, 1),
            (1990, 1, 31),
            5.5,
            28.6139,
            77.209,
            5.0,
            false,
        )
        .unwrap();
        let jan8 = hits
            .iter()
            .find(|h| h.date == (1990, 1, 8))
            .expect("Jan 8 hit");
        assert!(
            jan8.pairs.contains(&ConjunctionPair::Pair(3, 6)),
            "{jan8:?}"
        );
        let naks = nakshatra_dates(
            &eph,
            (1990, 1, 1),
            Some((1990, 1, 31)),
            5.5,
            28.6139,
            77.209,
            &[23],
        )
        .unwrap();
        assert!(
            naks.iter()
                .any(|h| h.date == (1990, 1, 28) && h.name == "Avittam"),
            "{naks:?}"
        );
        let m = sankalpa_mantra(&eph, 2447892.5 - 5.5 / 24.0, 5.5, 28.6139, 77.209, true).unwrap();
        assert!(
            m.mantra
                .starts_with("Vibhava nAma samvathsarE, uttharAyanE "),
            "{}",
            m.mantra
        );
    }
}
