// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bhava arudhas, bhava-madhya (bhava-chalit) spans and varnada lagnas.
//!
//! Parity ports of PyJHora `jhora/horoscope/chart/arudhas.py`
//! (`bhava_arudhas_from_planet_positions`, `bhava_arudha_longitudes`),
//! `jhora/horoscope/chart/house.py` (`house_owner_from_planet_positions`,
//! `stronger_planet_from_planet_positions` / `_stronger_planet_new`) and
//! `jhora/horoscope/chart/charts.py` (`_bhaava_madhya_new` default
//! method 1, `varnada_lagna_longitudes`), shaped after the
//! `app/service.py` blocks `_arudhas_block`, `bhava_chalit_chart` and
//! the varnada section of `chart_full`'s jaimini block.
//!
//! # Sign-only bhava arudhas ([`bhava_arudhas`])
//!
//! Python: `arudhas.bhava_arudhas_from_planet_positions(positions)`,
//! consumed by `service._arudhas_block` as
//! `A{i+1} = {sign, lord, source_house, house_from_lagna}`. `lord` in
//! that block is the service's *fixed* sign lord
//! (`serializers.SIGN_LORD`: Scorpio -> Mars, Aquarius -> Saturn),
//! whereas the arudha calculation itself resolves Scorpio/Aquarius
//! source houses through the stronger co-lord (Mars/Ketu,
//! Saturn/Rahu). Both are reproduced: [`Arudha::lord_name`] is the
//! fixed lord of the *arudha* sign, and the calculation internally
//! uses [`house_owner_from_positions`].
//!
//! Exception (arudhas.py lines 56-59): with
//! `signs_from_house = count_rasis(house, arudha) - 1`, an arudha in
//! the 1st or 7th sign from its house (values 0 = Aries, 6 = Libra)
//! is shifted by `HOUSE_10` (9 signs).
//!
//! # Bhava-madhya spans ([`bhava_madhya`])
//!
//! The service calls `charts._bhaava_madhya_new(jd_local, place)` with
//! no method, so `const.bhaava_madhya_method = 1` (KN Rao) applies:
//! madhya_k = ascendant + 30k degrees, span = madhya +/- 15 degrees
//! (`ascendant_is_middle_of_house=True`). There is *no* day/night
//! (sunrise/sunset) division in this method — Python computes the
//! ascendant from jd+place internally and the spans follow from the
//! ascendant longitude alone. Planets are assigned by
//! `drik._assign_planets_to_houses` (half-open `[begin, end)` span,
//! wrapping past 360), in `planet_positions` order.
//!
//! Rust API mapping: Python's `(jd_local, place)` is replaced by the
//! already-computed `ascendant_deg` (plus `planets`). The
//! [`bhava_madhya`] wrapper additionally takes `sunrise_jd_ut`,
//! `sunset_jd_ut` and `jd_ut` explicitly — mirroring the Python
//! inputs — but the default KN Rao spans do not use them; they are
//! accepted (and ignored) so the signature stays compatible with the
//! jd+place methods (KP/Sripathi/western cusps in
//! `_bhaava_madhya_new` methods 3, 4 and alphabetic codes). Those
//! methods' cusp computation from jd+place is wired via
//! `jyotish_ephem::SwissEphemeris::houses` in
//! [`bhava_spans_kp_at`] / [`bhava_spans_from_houses_system`] below.
//! New callers should prefer [`bhava_madhya_kn_rao`], which needs
//! only the ascendant.
//!
//! # Varnada lagnas ([`varnada_lagna_longitudes`])
//!
//! Python: `charts.varnada_lagna_longitudes(dob, tob, place)` ->
//! `[["V1", [sign, deg_in_sign]], ..., ["V12", ...]]`, consumed by the
//! service as `varnada_lagnas = {V1..V12: {sign, sign_degree,
//! longitude_deg}}` with `special_lagnas["VaL"] = varnada_lagnas["V1"]`.
//! Default method is `const.varnada_method_default = 1` (BV Raman).
//! Beyond the Lagna it needs the Hora Lagna *sign* (BV Raman / Sharma
//! use signs only; Sanjay Rath / Jha Pandey also use its degree).
//! Hora Lagna itself is *not* computed here: in Python
//! `drik.hora_lagna = special_ascendant(factor=0.5)` =
//! `norm360(sun_longitude + (tob_hours - sunrise_hours) * 60 * 0.5)`
//! (with `special_lagna_continuity=True`, `sun_longitude` is taken at
//! the birth jd). The caller supplies both full longitudes from the
//! ephemeris/panchanga layer at integration time.
//!
//! # Deliberate divergences (defensive, value-preserving)
//!
//! * This crate stays dependency-free (detached standalone): sign
//!   codes etc. are defined locally and deduplicated against
//!   `jyotish-core` at workspace integration. `PosEntry` likewise
//!   mirrors the sphuta crate's chart positions locally.
//! * Missing planets never panic (Python raises `KeyError`): a missing
//!   Scorpio/Aquarius co-lord falls back to Mars/Saturn, a missing
//!   house lord is treated as sitting in its own house, and an empty
//!   position list yields no arudhas.
//! * Two upstream PyJHora bugs are replicated for parity and marked
//!   at their sites: the self-comparison in `_stronger_planet_new`
//!   Rule 3 (planet2 exaltation can never fire) and the
//!   `lagna_is_odd` check guarding the hora transform in
//!   `_varnada_lagna_jha_pandey`.
//! * Forced co-lord settings (`scorpio_owner_for_dhasa_calculations`,
//!   `aquarius_owner_for_dhasa_calculations`) default to `None` in
//!   PyJHora and are not configurable here; `check_during_dhasa`
//!   (Narayana-duration Rule 5a) is always false, as in every arudha
//!   call site.
//!
//! # Chart-remainder items ([`stronger_rasi`], [`graha_arudhas`], bhava
//! # span builders, [`bhava_shifted_positions`])
//!
//! Python surface inventoried against `arudhas.py`, `charts.py`,
//! `house.py`, `horoscope/main.py` (`get_bhava_chart_information`) and
//! `app/service.py` (which reaches only the KN Rao default method via
//! `bhava_chalit_chart`, service.py:1035, and Lagna arudhas; graha
//! arudhas / stronger-rasi are reached indirectly by the horoscope
//! facade and the rasi-dasha layer):
//!
//! * Ported: `arudhas.graha_arudhas_from_planet_positions`
//!   (arudhas.py:186-213) via `house.stronger_rasi_from_planet_positions`
//!   (house.py:723-742) over `house.stronger_rasi` Rules 1-5
//!   (house.py:744-840) + Rule 6 fallback; Surya/Chandra bhava-arudha
//!   wrappers (arudhas.py:159-162) over the existing base-indexed
//!   [`bhava_arudhas_with_base`]; `arudhas.bhava_arudha_longitudes`
//!   non-Lagna bases (arudhas.py:92-106 anchors the spans at the
//!   reference planet) as [`bhava_arudha_longitudes_from_base`];
//!   charts.py bhava methods 1 (`ascendant_is_middle_of_house=False`),
//!   2 (whole sign), 5 (nakshathra-pada equal), western `V` (Vehlow)
//!   and `A`/`E` (equal, cusp 1 = ascendant) conversions, which are
//!   pure ascendant arithmetic; the cusp/mid *conversion* layers of
//!   method 3 (KP), method 4 (BV Raman) and the western variable
//!   systems, which take the Swiss-Ephemeris cusps/mids as an explicit
//!   caller-supplied `[f64; 12]` (see
//!   [`bhava_spans_from_kp_cusps`], [`bhava_spans_from_mids`],
//!   [`bhava_spans_from_equal_cusps`]); `drik.bhaava_madhya_sripathi`
//!   (drik.py:1701-1717) as pure cusp adjustment
//!   ([`sripathi_cusps`]); and the `_bhaava_madhya_new` planet
//!   assignment (`drik._assign_planets_to_houses`, drik.py:1564-1580)
//!   shared by all builders, including its per-method `rasi_idx`
//!   source (mid for methods 1/5, start otherwise). Also ported: the
//!   bhava-chart planet-shift rule of `charts.bhava_chart_houses`
//!   (charts.py:403-438) as [`bhava_shifted_positions`], corrected to
//!   keep the Lagna sign fixed when the ascendant degree is < 15°
//!   (PyJHora shifts `L` by one sign there and offsets relative houses;
//!   its jd/place progression inputs belong to the ephemeris layer).
//! * Omitted, with reasons: `drik._bhaava_madhya_new`
//!   (drik.py:1581-1642), a superseded duplicate of the charts.py
//!   implementation whose numbering differs (its method 2 = charts
//!   method 1 start-at-ascendant; its method 5 = whole sign — both
//!   ported here under charts.py semantics, its 3/4 = drik's own
//!   Sripathi/KP cusp-to-span forms not used by the service or the
//!   facade); `charts.arudha_lagna_longitudes` varga projection is
//!   ported separately below ([`arudha_lagna_longitudes_varga`]);
//!   `drik.bhava_lagna` (special lagna `BL`, sunrise-based midpoint —
//!   panchanga layer); chart-string variants
//!   (`arudhas.bhava_arudhas_from_chart`, `arudhas.graha_arudhas`,
//!   `house.stronger_rasi` on 1-D chart strings — equivalent through
//!   [`PosEntry`], which is what the service passes);
//!   `charts.bhava_chart_houses` progression *inputs*
//!   (years/months/sixty-hours rasi charts from the ephemeris layer).
//!   GUI-text-only items (Horoscope facade string formatting in
//!   `main.py` `get_bhava_chart_information`) are the presentation
//!   twin of the ported spans and are not reproduced.
//!
//! Two more upstream bugs are replicated for parity and marked at
//! their sites: the dead third term in `stronger_rasi` Rule 2's
//! conjunction count (house.py:772,780 compares the lord's planet
//! *id* against a sign index, so it never fires), and mislabeled
//! entries in `_bhava_arudha_prefix_list` (arudhas.py:30: Mercury is
//! `"Ju"`, Venus is `"ve"`).
//!
//! # Extended special lagnas + Karakamsa (facade audit G3)
//!
//! Python `drik.special_ascendant` family (drik.py:2056-2239): the
//! sunrise-rate lagnas are `sun_longitude + (birth - sunrise hours)
//! × 60 × rate` with rates Bhava 0.25 / Hora 0.5 / Ghati 1.25 /
//! Vighati 5.0 (the lambdas at drik.py:2057-2080; the docstring's
//! "1 for Bhava" at drik.py:2087 is stale). With
//! `special_lagna_continuity` (const default `True`,
//! const.py:1813) the Sun longitude is taken at the birth instant,
//! otherwise at sunrise; the elapsed-time term always reckons from
//! that day's sunrise — including negative when birth precedes
//! sunrise (no previous-sunrise wrap; replicated). Pranapada adds
//! the vighati longitude plus 240° (Sun in fixed sign), 120° (dual)
//! or 0° (movable), with the Sun sign taken at birth
//! (drik.py:2124-2175). Sree Lagna adds 27× the Moon's degrees into
//! its nakshatra (`nakshatra_pada(lon)[2]` is the in-nakshatra
//! remainder in degrees, drik.py:278-296,2232-2239) to the
//! ascendant. Indu Lagna combines the 9th lords from Lagna and Moon
//! through the BV Raman factor table (drik.py:2176-2194). Bhrigu
//! Bindu is the forward midpoint of Moon and Rahu longitudes
//! (drik.py:2206-2218) — note it follows the ephemeris instance's
//! node mode, and Python's drik path effectively uses the TRUE
//! node body there (`const._RAHU` stays `swe.TRUE_NODE` because
//! `const.set_node_mode` ignores its argument, const.py:148-157)
//! even under Mean service profiles whose chart positions carry
//! the mean node (measured 1.58° apart for Delhi) — pass a
//! `NodeMode::True` instance to reproduce `drik.bhrigu_bindhu_lagna`
//! under service profiles.
//! Karakamsa is the navamsa sign of the Atmakaraka: chara karaka
//! ordering is `house.chara_karakas` (house.py:192-205; Sun..Rahu by
//! degree-in-sign descending, Rahu reckoned as 30°−degree, stable
//! sort), equivalent to `charts.chara_karakas` method 1
//! (charts.py:3271-3300). Quirk: the hosted service's
//! `_karakas_block` (service.py:291-332) mis-maps that integer list
//! (it expects label tuples), returns `[]`, and therefore omits
//! Karakamsa from chart/full payloads today (probed live); the
//! `Karakamsa` key itself is emitted as a raw sign *index* when
//! reached (service.py:411-412). Rust mirrors the intended
//! `house.chara_karakas` + D9-lookup semantics
//! (service.py:684-688) and exposes the sign index plus code.
//! Sunrise inputs come from `jyotish-panchanga`'s solver (single
//! sunrise implementation; chart → panchanga → core/ephem is
//! acyclic).
//!
//! # Varga projection of arudha longitudes
//! ([`arudha_lagna_longitudes_varga`])
//!
//! Python `charts.arudha_lagna_longitudes` (charts.py:2476-2495)
//! computes the D1 bhava-arudha longitudes, decomposes each into
//! (sign, degree-in-sign) via `drik.dasavarga_from_long` at factor 1
//! (drik.py:1736-1759, identity with a 30°-rounding edge rule), and
//! projects every element through
//! `charts.divisional_positions_from_rasi_positions`
//! (charts.py:1651-1668): standard per-factor functions
//! (`divisional_chart_functions`, charts.py:41-48) when the factor is
//! standard, `base_rasi` is unset and `chart_method` is unset or
//! \> 0; otherwise `custom_divisional_chart` (charts.py:1575-1617,
//! generic parivritti counting) for factors 1..=300; factors outside
//! 1..=300 (and factor 1) pass through unchanged. The mixed twin
//! (`arudha_lagna_longitudes_mixed_chart`, charts.py:2497-2517)
//! applies two standard projections sequentially
//! (`mixed_chart_from_rasi_positions`, charts.py:1628-1649); note it
//! always labels entries with the base prefix list, while the plain
//! function hardcodes the `"A"` prefix (charts.py:2481).
//!
//! Reachability: the Horoscope facade (`horoscope/info.py:882,908`)
//! calls this for every arudha base and divisional factor to build
//! the arudha menu charts; the hosted service does not reach it (it
//! uses D1 arudha signs/longitudes only). Rust mapping: Python's
//! (dob, tob, place) inputs become the already-computed
//! ascendant/base longitude + planet positions, exactly as in
//! [`bhava_arudha_longitudes_from_base`]; factor/method/base_rasi/
//! count_from_end_of_sign carry over by name. Traditional
//! (method-1) signs reuse `jyotish_core::varga_sign`; the scaled
//! degree uses Python's `(deg * factor) % 30` formula. Method
//! resolution mirrors each Python function's
//! `try: ENUM(method) except: default` pattern — every factor's
//! const default is method 1 (const.py:1830-1974), with intended
//! per-factor enum ranges (the upstream `varga_option_dict` counts for
//! D9/D11/D27/D81 are stale relative to the actual enums). Correctness
//! divergences, documented at their sites: D2 method 5 (Kashinatha
//! hora) falls back to traditional Le/Cn hora here because Python
//! raises `KeyError: 'L'` on arudha pseudo-positions (the full chart
//! path supports Kashinatha); D11 method 5 uses the documented
//! Somanatha Parivritti Alternate (PyJHora's enum aliases 4/4 making
//! method 5 raise and fall back to method 1); D30 traditional uses
//! half-open bands matching `_d30_ruler_index` (PyJHora
//! `trimsamsa_chart` uses inclusive first-match bounds, so only exact
//! boundary degrees differ). Non-standard factors in the mixed twin
//! pass through unchanged here (Python raises `KeyError`).

/// Two-letter sign codes, Aries first (`serializers.SIGN_CODES`).
pub const SIGN_CODES: [&str; 12] = [
    "Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi",
];

/// Graha names by id: 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu.
pub const PLANET_NAMES: [&str; 9] = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
];

/// Fixed sign lords by sign index (`const.house_owners`, derived in
/// PyJHora from `house_strengths_of_planets == _OWNER_RULER`):
/// Ar Mars, Ta Venus, Ge Mercury, Cn Moon, Le Sun, Vi Mercury,
/// Li Venus, Sc Mars, Sg Jupiter, Cp Saturn, Aq Saturn, Pi Jupiter.
pub const FIXED_SIGN_LORDS: [u8; 12] = [2, 5, 3, 1, 0, 3, 5, 2, 4, 6, 6, 4];

/// `const.house_strengths_of_planets` (rows Sun..Ketu, values
/// 5=owner, 4=exalted, 3=friend, 2=neutral, 1=enemy, 0=debilitated),
/// used only by stronger-planet Rule 3.
const HOUSE_STRENGTHS: [[u8; 12]; 9] = [
    [4, 1, 2, 2, 5, 2, 0, 3, 3, 1, 1, 3], // Sun
    [2, 4, 3, 5, 3, 3, 2, 0, 2, 2, 2, 2], // Moon
    [5, 2, 1, 0, 3, 1, 2, 5, 3, 4, 2, 3], // Mars
    [2, 3, 5, 1, 3, 5, 3, 2, 2, 2, 2, 0], // Mercury
    [3, 1, 1, 4, 3, 1, 1, 3, 5, 0, 2, 5], // Jupiter
    [2, 5, 3, 1, 1, 0, 5, 2, 3, 3, 3, 4], // Venus
    [0, 3, 3, 1, 1, 3, 4, 1, 2, 5, 5, 2], // Saturn
    [1, 4, 4, 1, 1, 3, 3, 0, 0, 3, 1, 3], // Rahu
    [1, 0, 0, 1, 1, 3, 3, 4, 4, 3, 1, 3], // Ketu
];

const EXALTED: u8 = 4;

/// One `planet_positions` entry, mirroring Python
/// `[planet, (rasi, degree_in_sign)]`: `planet` 0..8 = Sun..Ketu,
/// 9 = Lagna (`'L'`), `sign_idx` 0..12 = Aries..Pisces, `degree` is
/// the degree *within* the sign (Python's second tuple element).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PosEntry {
    pub planet: u8,
    pub sign_idx: usize,
    pub degree: f64,
}

fn norm360(x: f64) -> f64 {
    if x.is_finite() {
        x.rem_euclid(360.0)
    } else {
        0.0
    }
}

fn sign_and_degree(lon: f64) -> (usize, f64) {
    let l = norm360(lon);
    let s = ((l / 30.0).floor() as usize) % 12;
    (s, l - s as f64 * 30.0)
}

/// Inclusive sign count from `from` to `to` moving forward
/// (`utils.count_rasis(from, to, direction=1)`, 1..=12).
fn count_rasis(from: usize, to: usize) -> usize {
    ((to % 12 + 12 - from % 12) % 12) + 1
}

/// `utils.count_rasis(from, to, direction)` with literal Python
/// arguments (which may be 0, 1, 11 or 12), for the varnada counts.
fn count_rasis_signed(from: i32, to: i32, direction: i32) -> i32 {
    (12 + direction * (to - from)).rem_euclid(12) + 1
}

fn house_from(sign_idx: usize, lagna_idx: usize) -> u8 {
    (((sign_idx % 12) + 12 - (lagna_idx % 12)) % 12 + 1) as u8
}

/// Name of graha `id` (0..8); id 9 (Lagna) gives `"Ascendant"`.
pub fn planet_name(id: u8) -> &'static str {
    match PLANET_NAMES.get(id as usize) {
        Some(name) => name,
        None => "Ascendant",
    }
}

/// Fixed lord (planet id) of `sign_idx`, modulo 12.
pub fn fixed_sign_lord(sign_idx: usize) -> u8 {
    FIXED_SIGN_LORDS[sign_idx % 12]
}

/// Planet-id -> (sign, degree-in-sign) maps built from positions.
/// Index 9 is the Lagna. Planet ids above 9 are ignored; on
/// duplicates the last entry wins.
#[derive(Clone, Copy)]
struct Maps {
    sign: [Option<usize>; 10],
    degree: [Option<f64>; 10],
}

fn maps_from(positions: &[PosEntry]) -> Maps {
    let mut maps = Maps {
        sign: [None; 10],
        degree: [None; 10],
    };
    for e in positions {
        if (e.planet as usize) < 10 {
            maps.sign[e.planet as usize] = Some(e.sign_idx % 12);
            maps.degree[e.planet as usize] =
                Some(if e.degree.is_finite() { e.degree } else { 0.0 });
        }
    }
    maps
}

/// Rasi-drishti targets of a sign (`house._get_raasi_drishti`):
/// movable signs aspect fixed signs except the neighbouring two,
/// fixed signs aspect movable signs likewise, dual signs aspect the
/// other dual signs.
fn raasi_drishti(sign: usize) -> &'static [usize] {
    match sign % 12 {
        0 => &[4, 7, 10],
        3 => &[1, 7, 10],
        6 => &[1, 4, 10],
        9 => &[1, 4, 7],
        1 => &[3, 6, 9],
        4 => &[0, 6, 9],
        7 => &[0, 3, 9],
        10 => &[0, 3, 6],
        2 => &[5, 8, 11],
        5 => &[2, 8, 11],
        8 => &[2, 5, 11],
        _ => &[2, 5, 8],
    }
}

fn modality_rank(sign: usize) -> u8 {
    match sign % 12 {
        2 | 5 | 8 | 11 => 3, // dual
        1 | 4 | 7 | 10 => 2, // fixed
        _ => 1,              // movable
    }
}

/// Rule-2 witness score for `sign_p`: conjunction + rasi aspect from
/// Mercury, Jupiter and `dispositor`, counting each unique planet once
/// (the classical correction; Python's `[MERCURY, JUPITER, dispositor]`
/// list double-counts a Mercury/Jupiter dispositor).
fn stronger_planet_rule2_count(maps: &Maps, sign_p: usize, dispositor: u8) -> usize {
    let witnesses: [u8; 3] = [3, 4, dispositor];
    let mut unique: Vec<u8> = Vec::with_capacity(3);
    for &w in &witnesses {
        if !unique.contains(&w) {
            unique.push(w);
        }
    }
    let mut n = 0usize;
    for &q in &unique {
        if maps.sign[q as usize] == Some(sign_p) {
            n += 1;
        }
        if let Some(sq) = maps.sign[q as usize] {
            if raasi_drishti(sq).contains(&sign_p) {
                n += 1;
            }
        }
    }
    n
}

/// `house._stronger_planet_new`: Rules basic, 1-4 (co-occupancy,
/// Mercury/Jupiter/dispositor conjunction+aspect, exaltation,
/// modality). Returns `None` when no rule decides (Rule 5b decides).
// `clippy::eq_op` allowed for the replicated Python Rule-3
// self-comparison (see below).
#[allow(clippy::eq_op)]
fn stronger_planet_new(maps: &Maps, p1: u8, p2: u8) -> Option<u8> {
    if p1 == p2 {
        return Some(p1);
    }
    if p1 as usize >= 9 || p2 as usize >= 9 {
        return None;
    }
    let s1 = maps.sign[p1 as usize]?;
    let s2 = maps.sign[p2 as usize]?;

    // Basic rule: houses_of_rahu_kethu = {Rahu: Aquarius, Ketu: Scorpio}.
    // If the node is in its own sign and the classic planet is not,
    // the node is stronger (and vice versa).
    // Python picks planet1's node house first, then planet2's.
    let lord_house = if p1 == 7 {
        Some(10usize)
    } else if p1 == 8 {
        Some(7usize)
    } else if p2 == 7 {
        Some(10usize)
    } else if p2 == 8 {
        Some(7usize)
    } else {
        None
    };
    if let Some(lh) = lord_house {
        if s1 == lh && s2 != lh {
            return Some(p2);
        }
        if s2 == lh && s1 != lh {
            return Some(p1);
        }
    }

    // Rule 1: more co-occupants (all entries incl. Lagna, minus self).
    let co1 = maps
        .sign
        .iter()
        .flatten()
        .filter(|&&s| s == s1)
        .count()
        .saturating_sub(1);
    let co2 = maps
        .sign
        .iter()
        .flatten()
        .filter(|&&s| s == s2)
        .count()
        .saturating_sub(1);
    if co1 != co2 {
        return Some(if co1 > co2 { p1 } else { p2 });
    }

    // Rule 2: conjunctions/aspects by Mercury, Jupiter and the
    // dispositor (fixed lord of the sign the planet sits in).
    // Classical rule counts each planet once: if the dispositor is
    // Mercury or Jupiter it must not be counted twice.
    let c1 = stronger_planet_rule2_count(maps, s1, FIXED_SIGN_LORDS[s1]);
    let c2 = stronger_planet_rule2_count(maps, s2, FIXED_SIGN_LORDS[s2]);
    if c1 != c2 {
        return Some(if c1 > c2 { p1 } else { p2 });
    }

    // Rule 3: exalted planet wins. The planet2 branch below compares
    // the planet2 strength against itself in Python
    // (`strength[p2] > strength[p2]`), so it can never fire;
    // replicated for parity.
    let st1 = HOUSE_STRENGTHS[p1 as usize][s1];
    let st2 = HOUSE_STRENGTHS[p2 as usize][s2];
    if st1 == EXALTED && st1 > st2 {
        return Some(p1);
    }
    if st2 == EXALTED && st2 > st2 {
        return Some(p2);
    }

    // Rule 4: modality of the occupied sign (dual > fixed > movable).
    let (m1, m2) = (modality_rank(s1), modality_rank(s2));
    if m1 != m2 {
        return Some(if m1 > m2 { p1 } else { p2 });
    }
    None
}

fn stronger_planet_maps(maps: &Maps, p1: u8, p2: u8) -> u8 {
    if p1 == p2 {
        return p1;
    }
    if let Some(s) = stronger_planet_new(maps, p1, p2) {
        return s;
    }
    // Rule 5b (check_during_dhasa=false, as at every arudha call
    // site): the planet more advanced in its sign wins; a tie also
    // goes to planet2 (Python `else` branch).
    match (
        maps.degree.get(p1 as usize).copied().flatten(),
        maps.degree.get(p2 as usize).copied().flatten(),
    ) {
        (Some(a), Some(b)) => {
            if a > b {
                p1
            } else {
                p2
            }
        }
        _ => p1,
    }
}

/// Stronger of two grahas from planet positions, mirroring
/// `house.stronger_planet_from_planet_positions(...,
/// check_during_dhasa=False)`. Used for the (Mars, Ketu) Scorpio and
/// (Saturn, Rahu) Aquarius co-lord pairs.
pub fn stronger_planet(positions: &[PosEntry], planet1: u8, planet2: u8) -> u8 {
    let maps = maps_from(positions);
    stronger_planet_maps(&maps, planet1, planet2)
}

fn house_owner_maps(maps: &Maps, sign_idx: usize) -> u8 {
    match sign_idx % 12 {
        7 => {
            // Scorpio: stronger of Mars (2) / Ketu (8).
            if maps.sign[2].is_some() && maps.sign[8].is_some() {
                stronger_planet_maps(maps, 2, 8)
            } else {
                2
            }
        }
        10 => {
            // Aquarius: stronger of Saturn (6) / Rahu (7).
            if maps.sign[6].is_some() && maps.sign[7].is_some() {
                stronger_planet_maps(maps, 6, 7)
            } else {
                6
            }
        }
        s => FIXED_SIGN_LORDS[s],
    }
}

/// Lord (planet id, possibly 7=Rahu or 8=Ketu for Aquarius/Scorpio)
/// of `sign_idx`, mirroring
/// `house.house_owner_from_planet_positions(positions, sign,
/// check_during_dhasa=False)` with PyJHora's default (unforced)
/// co-lord settings.
pub fn house_owner_from_positions(positions: &[PosEntry], sign_idx: usize) -> u8 {
    let maps = maps_from(positions);
    house_owner_maps(&maps, sign_idx)
}

/// One bhava arudha (A1..A12), mirroring a `service._arudhas_block`
/// entry `{sign, lord, source_house, house_from_lagna}` plus the
/// numeric sign index. `lord`/`lord_name` are the *fixed* lord of
/// the arudha sign (service `SIGN_LORD` table), not necessarily the
/// stronger co-lord used inside the calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arudha {
    /// 1..12 (A1..A12).
    pub index: u8,
    /// Sign index of the arudha, 0..12 = Aries..Pisces.
    pub sign_idx: usize,
    /// Two-letter sign code of the arudha sign.
    pub sign_code: &'static str,
    /// Fixed lord planet id of the arudha sign.
    pub lord: u8,
    /// Fixed lord name of the arudha sign.
    pub lord_name: &'static str,
    /// House (1..12 from the arudha base) this arudha belongs to;
    /// always equals `index` (service `source_house`).
    pub source_house: u8,
    /// House number of the arudha sign counted from the Lagna.
    pub house_from_lagna: u8,
}

/// Bhava arudhas A1..A12 (base = Lagna).
pub type Arudhas = Vec<Arudha>;

/// Bhava arudhas from planet positions with an explicit base,
/// mirroring `arudhas.bhava_arudhas_from_planet_positions`.
///
/// `arudha_base` follows the Python parameter: 0 = Lagna, 1 =
/// first graha after the Lagna entry, etc. — positionally indexing
/// `positions` (Python indexes `planet_positions[arudha_base]`, so
/// pass the conventional Lagna-first, Sun..Ketu order); base 0
/// resolves through the Lagna entry (planet 9) when present.
/// An empty `positions` yields no arudhas (Python would raise).
pub fn bhava_arudhas_with_base(positions: &[PosEntry], arudha_base: usize) -> Arudhas {
    if positions.is_empty() {
        return Vec::new();
    }
    let maps = maps_from(positions);
    let lagna_sign = maps.sign[9].unwrap_or_else(|| positions[0].sign_idx % 12);
    let base_sign = if arudha_base == 0 {
        lagna_sign
    } else {
        positions
            .get(arudha_base)
            .map(|e| e.sign_idx % 12)
            .unwrap_or(lagna_sign)
    };

    let mut out = Vec::with_capacity(12);
    for i in 0..12usize {
        let h = (base_sign + i) % 12;
        let lord = house_owner_maps(&maps, h);
        // Missing lord (defensive): treat as in its own house.
        let lord_house = maps.sign.get(lord as usize).copied().flatten().unwrap_or(h);
        let between = count_rasis(h, lord_house);
        let mut arudha = (lord_house + between - 1) % 12;
        let signs_from_house = count_rasis(h, arudha) - 1;
        if signs_from_house == 0 || signs_from_house == 6 {
            // 1st (Aries) or 7th (Libra) from the house: shift by HOUSE_10.
            arudha = (arudha + 9) % 12;
        }
        let fixed = fixed_sign_lord(arudha);
        out.push(Arudha {
            index: (i + 1) as u8,
            sign_idx: arudha,
            sign_code: SIGN_CODES[arudha],
            lord: fixed,
            lord_name: PLANET_NAMES[fixed as usize],
            source_house: (i + 1) as u8,
            house_from_lagna: house_from(arudha, lagna_sign),
        });
    }
    out
}

/// Bhava arudhas A1..A12 from planet positions, base = Lagna —
/// the shape `service._arudhas_block` consumes.
pub fn bhava_arudhas(positions: &[PosEntry]) -> Arudhas {
    bhava_arudhas_with_base(positions, 0)
}

/// One endpoint (begin/madhya/end) of a bhava span, mirroring
/// `service.bhava_chalit_chart`'s `_point(lon)` records.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BhavaPoint {
    pub sign_idx: usize,
    pub sign_degree: f64,
    pub longitude_deg: f64,
}

impl BhavaPoint {
    pub fn from_longitude(longitude_deg: f64) -> Self {
        let lon = norm360(longitude_deg);
        let (sign_idx, sign_degree) = sign_and_degree(lon);
        BhavaPoint {
            sign_idx,
            sign_degree,
            longitude_deg: lon,
        }
    }
}

/// One bhava-madhya span (house 1..12 from the ascendant), mirroring
/// a `service.bhava_chalit_chart` house record. `planets` holds
/// graha ids in the caller's planet order (9 = ascendant token
/// `'L'`), exactly as `drik._assign_planets_to_houses` appends them.
#[derive(Debug, Clone, PartialEq)]
pub struct BhavaSpan {
    /// House number 1..12 from the ascendant.
    pub house: u8,
    /// `int(madhya / 30)` — Python row[0] for method 1.
    pub rasi_idx: usize,
    pub begin: BhavaPoint,
    pub madhya: BhavaPoint,
    pub end: BhavaPoint,
    pub planets: Vec<u8>,
}

/// Forward-arc midpoint of two longitudes (`charts._bhaava_madhya_new`
/// `mid_point`, charts.py:199-201).
fn mid_point(a: f64, b: f64) -> f64 {
    norm360(a + norm360(b - a) / 2.0)
}

/// Assign planets to (start, mid, end) triples, porting
/// `drik._assign_planets_to_houses` (drik.py:1564-1580): half-open
/// `[begin, end)` membership with the end unwrapped past 360 when it
/// wraps (also tested via `p + 360`), caller order preserved.
/// `rasi_idx` is `int(mid/30)` for methods 1/5 (`rasi_from_start =
/// false`) and `int(start/30)` for method 2, methods 3/4 and the
/// western systems (`true`). Triple components are normalized to
/// 0..360 (Python stores the wrap-adjusted end, e.g. 385.888558;
/// [`BhavaPoint`] normalizes it, matching the service's `% 360`
/// output).
fn assign_spans(
    triples: &[(f64, f64, f64)],
    planets: &[(u8, f64)],
    rasi_from_start: bool,
) -> Vec<BhavaSpan> {
    triples
        .iter()
        .enumerate()
        .map(|(h, &(start, mid, end))| {
            let begin = norm360(start);
            let end = norm360(end);
            let end_adj = if end < begin { end + 360.0 } else { end };
            let mut in_house = Vec::new();
            for &(id, lon) in planets {
                let p = norm360(lon);
                if (p >= begin && p < end_adj) || (p + 360.0 >= begin && p + 360.0 < end_adj) {
                    in_house.push(id);
                }
            }
            let madhya = BhavaPoint::from_longitude(mid);
            BhavaSpan {
                house: (h + 1) as u8,
                rasi_idx: if rasi_from_start {
                    madhya_sign_of(begin)
                } else {
                    madhya.sign_idx
                },
                begin: BhavaPoint::from_longitude(begin),
                madhya,
                end: BhavaPoint::from_longitude(end),
                planets: in_house,
            }
        })
        .collect()
}

fn madhya_sign_of(lon: f64) -> usize {
    sign_and_degree(lon).0
}

/// KN Rao bhava-madhya spans (method 1, ascendant in the middle):
/// madhya_k = ascendant + 30k, begin = madhya - 15, end = madhya + 15,
/// all normalized to 0..360. `planets` are `(graha_id, longitude_deg)`
/// pairs (id 9 = ascendant); include `(9, ascendant_deg)` (first, as
/// in Python's `planet_positions`) for the ascendant token to appear
/// in house 1. Caller order is preserved within each house.
pub fn bhava_madhya_kn_rao(ascendant_deg: f64, planets: &[(u8, f64)]) -> Vec<BhavaSpan> {
    let asc = norm360(ascendant_deg);
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            let cusp = norm360(asc + 30.0 * h as f64);
            (cusp - 15.0, cusp, cusp + 15.0)
        })
        .collect();
    assign_spans(&triples, planets, false)
}

/// Bhava-madhya spans with the Python service's explicit inputs:
/// `ascendant_deg` is the drik ascendant longitude Python computes
/// from `(jd_local, place)`, and `sunrise_jd_ut` / `sunset_jd_ut` /
/// `jd_ut` mirror the remaining Python inputs. For the default KN
/// Rao method (what `service.bhava_chalit_chart` produces) the spans
/// depend only on the ascendant, so the three time arguments are
/// accepted but unused; see the module docs. Prefer
/// [`bhava_madhya_kn_rao`] for new code.
pub fn bhava_madhya(
    ascendant_deg: f64,
    _sunrise_jd_ut: f64,
    _sunset_jd_ut: f64,
    _jd_ut: f64,
    planets: &[(u8, f64)],
) -> Vec<BhavaSpan> {
    bhava_madhya_kn_rao(ascendant_deg, planets)
}

/// Bhava arudha *longitudes* A1..A12 (base = Lagna), porting
/// `arudhas.bhava_arudha_longitudes` with KN Rao madhyas: reflect the
/// house lord's longitude about each bhava madhya,
/// `A = (2L - B) mod 360`, then apply the PVR correction — if `A`
/// falls in the first 30 degrees of its house span or the 7th-house
/// span `[180, 210)` from the span start, subtract 90 degrees.
/// (Only the Lagna base is ported; other bases anchor the spans at
/// the reference planet in Python.)
pub fn bhava_arudha_longitudes(ascendant_deg: f64, positions: &[PosEntry]) -> Vec<f64> {
    bhava_arudha_longitudes_from_base(ascendant_deg, positions)
}

/// Bhava arudha *longitudes* from a non-Lagna base, porting
/// `arudhas.bhava_arudha_longitudes(..., arudha_base != 0)`
/// (arudhas.py:61-130): Python passes the reference planet as
/// `reference_planet_for_ascendant`, so the KN Rao spans are anchored
/// at that planet's full longitude instead of the ascendant. Pass
/// the base planet's full longitude as `base_longitude_deg` (for the
/// Lagna base this is simply the ascendant, see
/// [`bhava_arudha_longitudes`]). Only the default KN Rao (method 1,
/// ascendant-in-middle) spans are used as anchors, as at the Python
/// default `bhava_madhya_method`.
pub fn bhava_arudha_longitudes_from_base(
    base_longitude_deg: f64,
    positions: &[PosEntry],
) -> Vec<f64> {
    let maps = maps_from(positions);
    let spans = bhava_madhya_kn_rao(base_longitude_deg, &[]);
    let mut out = Vec::with_capacity(12);
    for span in &spans {
        let b = span.madhya.longitude_deg;
        let lord = house_owner_maps(&maps, span.madhya.sign_idx);
        let l = match (
            maps.sign.get(lord as usize).copied().flatten(),
            maps.degree.get(lord as usize).copied().flatten(),
        ) {
            (Some(s), Some(d)) => norm360(s as f64 * 30.0 + d),
            _ => b,
        };
        let mut a = norm360(2.0 * l - b);
        let delta = norm360(a - span.begin.longitude_deg);
        if delta < 30.0 || (180.0..210.0).contains(&delta) {
            a = norm360(a - 90.0);
        }
        out.push(a);
    }
    out
}

/// Varnada method selection (`const.VARNADA_METHOD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VarnadaMethod {
    /// 1 = BV Raman (PyJHora default): odd/even of Lagna and Hora
    /// signs decide both the count combination and the final step.
    #[default]
    BvRaman,
    /// 2 = Sharma/Santhanam: parity of the two counts decides the
    /// combination; parity of the combined count decides the step.
    SharmaSanthanam,
    /// 3 = Sanjay Rath (experimental in PyJHora): sum/diff of the
    /// lagna and hora longitudes.
    SanjayRath,
    /// 4 = Jha/Pandey (experimental): Sharma combination rule over
    /// longitude sum/diff.
    JhaPandey,
}

impl VarnadaMethod {
    /// PyJHora `VARNADA_METHOD` code 1..4.
    pub fn code(self) -> u8 {
        match self {
            VarnadaMethod::BvRaman => 1,
            VarnadaMethod::SharmaSanthanam => 2,
            VarnadaMethod::SanjayRath => 3,
            VarnadaMethod::JhaPandey => 4,
        }
    }

    /// Method from its PyJHora code; unknown codes fall back to
    /// BV Raman (PyJHora would leave the result undefined).
    pub fn from_code(code: u8) -> Self {
        match code {
            2 => VarnadaMethod::SharmaSanthanam,
            3 => VarnadaMethod::SanjayRath,
            4 => VarnadaMethod::JhaPandey,
            _ => VarnadaMethod::BvRaman,
        }
    }
}

/// One varnada lagna (V1..V12), mirroring a service
/// `varnada_lagnas` entry `{sign, sign_degree, longitude_deg}`.
#[derive(Debug, Clone, PartialEq)]
pub struct VarnadaLagna {
    /// `"V1"`..`"V12"`.
    pub name: String,
    /// 1..12 (house index the varnada belongs to).
    pub house_index: u8,
    pub sign_idx: usize,
    pub sign_degree: f64,
    pub longitude_deg: f64,
}

fn is_odd_sign(sign: i32) -> bool {
    // const.odd_signs = [0, 2, 4, 6, 8, 10]
    sign.rem_euclid(12) % 2 == 0
}

fn directional_count(sign: i32, odd: bool) -> i32 {
    if odd {
        count_rasis_signed(0, sign, 1)
    } else {
        count_rasis_signed(11, sign, -1)
    }
}

fn varnada_counts(
    lagna_sign_h: i32,
    hora_sign_h: i32,
    lagna_odd: bool,
    hora_odd: bool,
) -> (i32, i32) {
    (
        directional_count(lagna_sign_h, lagna_odd),
        directional_count(hora_sign_h, hora_odd),
    )
}

fn varnada_bv_raman(lagna_sign: i32, lagna_deg: f64, hora_sign: i32, offset: i32) -> f64 {
    let lagna_h = (lagna_sign + offset).rem_euclid(12);
    let hora_h = (hora_sign + offset).rem_euclid(12);
    let lagna_odd = is_odd_sign(lagna_h);
    let hora_odd = is_odd_sign(hora_h);
    let (count1, count2) = varnada_counts(lagna_h, hora_h, lagna_odd, hora_odd);
    let count = if hora_odd == lagna_odd {
        (count1 + count2) % 12
    } else {
        (count1.max(count2) - count1.min(count2)) % 12
    };
    let v = if lagna_odd {
        count_rasis_signed(1, count, 1)
    } else {
        count_rasis_signed(12, count, -1)
    } - 1;
    norm360(v as f64 * 30.0 + lagna_deg)
}

fn varnada_sharma(lagna_sign: i32, lagna_deg: f64, hora_sign: i32, offset: i32) -> f64 {
    let lagna_h = (lagna_sign + offset).rem_euclid(12);
    let hora_h = (hora_sign + offset).rem_euclid(12);
    let (count1, count2) =
        varnada_counts(lagna_h, hora_h, is_odd_sign(lagna_h), is_odd_sign(hora_h));
    let count = if count1 % 2 == count2 % 2 {
        (count1 + count2) % 12
    } else {
        (count1.max(count2) - count1.min(count2)) % 12
    };
    let count_is_odd = count % 2 != 0;
    let v = if count_is_odd {
        count_rasis_signed(1, count, 1)
    } else {
        count_rasis_signed(12, count, -1)
    } - 1;
    norm360(v as f64 * 30.0 + lagna_deg)
}

fn varnada_sanjay_rath(
    lagna_sign: i32,
    lagna_deg: f64,
    hora_sign: i32,
    hora_deg: f64,
    offset: i32,
) -> f64 {
    let asc_sign = (lagna_sign + offset).rem_euclid(12);
    let mut asc_long = asc_sign as f64 * 30.0 + lagna_deg;
    let hora_sign_h = (hora_sign + offset).rem_euclid(12);
    let mut hora_long = hora_sign_h as f64 * 30.0 + hora_deg;
    let asc_odd = is_odd_sign(asc_sign);
    let hora_odd = is_odd_sign(hora_sign_h);
    if !asc_odd {
        asc_long = 360.0 - asc_long;
    }
    if !hora_odd {
        hora_long = 360.0 - hora_long;
    }
    let mut vl = if hora_odd == asc_odd {
        (asc_long + hora_long) % 360.0
    } else {
        (asc_long.max(hora_long) - asc_long.min(hora_long)) % 360.0
    };
    if !asc_odd {
        vl = 360.0 - vl;
    }
    norm360(vl)
}

fn varnada_jha_pandey(
    lagna_sign: i32,
    lagna_deg: f64,
    hora_sign: i32,
    hora_deg: f64,
    offset: i32,
) -> f64 {
    let lagna_h = (lagna_sign + offset).rem_euclid(12);
    let mut asc_long = lagna_h as f64 * 30.0 + lagna_deg;
    let lagna_odd = is_odd_sign(lagna_h);
    if !lagna_odd {
        asc_long = 360.0 - asc_long;
    }
    let count1 = directional_count(lagna_h, lagna_odd);
    let hora_h = (hora_sign + offset).rem_euclid(12);
    let mut hora_long = hora_h as f64 * 30.0 + hora_deg;
    let hora_odd = is_odd_sign(hora_h);
    // Python checks lagna_is_odd again here (not hora_lagna_is_odd);
    // replicated for parity.
    if !lagna_odd {
        hora_long = 360.0 - hora_long;
    }
    let count2 = directional_count(hora_h, hora_odd);
    let count = if count1 % 2 == count2 % 2 {
        (count1 + count2) % 12
    } else {
        (count1.max(count2) - count1.min(count2)) % 12
    };
    let count_is_odd = count % 2 != 0;
    let vl = if count_is_odd {
        (asc_long + hora_long) % 360.0
    } else {
        (asc_long.max(hora_long) - asc_long.min(hora_long)) % 360.0
    };
    norm360(vl)
}

/// Varnada lagna for one house (`charts.varnada_lagna` with explicit
/// longitudes in place of dob/tob/place). `house_index` is 1..12;
/// values outside wrap modulo 12. `lagna_longitude_deg` and
/// `hora_lagna_longitude_deg` are full longitudes (any finite value;
/// normalized internally).
pub fn varnada_lagna(
    lagna_longitude_deg: f64,
    hora_lagna_longitude_deg: f64,
    house_index: u8,
    method: VarnadaMethod,
) -> VarnadaLagna {
    let (lagna_sign, lagna_deg) = sign_and_degree(lagna_longitude_deg);
    let (hora_sign, hora_deg) = sign_and_degree(hora_lagna_longitude_deg);
    let offset = ((house_index as i32) - 1).rem_euclid(12);
    let lon = match method {
        VarnadaMethod::BvRaman => {
            varnada_bv_raman(lagna_sign as i32, lagna_deg, hora_sign as i32, offset)
        }
        VarnadaMethod::SharmaSanthanam => {
            varnada_sharma(lagna_sign as i32, lagna_deg, hora_sign as i32, offset)
        }
        VarnadaMethod::SanjayRath => varnada_sanjay_rath(
            lagna_sign as i32,
            lagna_deg,
            hora_sign as i32,
            hora_deg,
            offset,
        ),
        VarnadaMethod::JhaPandey => varnada_jha_pandey(
            lagna_sign as i32,
            lagna_deg,
            hora_sign as i32,
            hora_deg,
            offset,
        ),
    };
    let (sign_idx, sign_degree) = sign_and_degree(lon);
    VarnadaLagna {
        name: format!("V{}", offset + 1),
        house_index: (offset + 1) as u8,
        sign_idx,
        sign_degree,
        longitude_deg: norm360(lon),
    }
}

/// All twelve varnada lagnas V1..V12 with an explicit method.
pub fn varnada_lagnas_with_method(
    lagna_longitude_deg: f64,
    hora_lagna_longitude_deg: f64,
    method: VarnadaMethod,
) -> Vec<VarnadaLagna> {
    (1..=12u8)
        .map(|h| varnada_lagna(lagna_longitude_deg, hora_lagna_longitude_deg, h, method))
        .collect()
}

/// All twelve varnada lagnas V1..V12, BV Raman (PyJHora default).
/// The service exposes V1 additionally as `VaL` in special lagnas.
pub fn varnada_lagnas(
    lagna_longitude_deg: f64,
    hora_lagna_longitude_deg: f64,
) -> Vec<VarnadaLagna> {
    varnada_lagnas_with_method(
        lagna_longitude_deg,
        hora_lagna_longitude_deg,
        VarnadaMethod::BvRaman,
    )
}

/// Varnada lagnas as `(name, sign_idx, degree_in_sign)` tuples —
/// the `charts.varnada_lagna_longitudes` return shape
/// (`[["V1", [sign, deg]], ...]`).
pub fn varnada_lagna_longitudes_with_method(
    lagna_longitude_deg: f64,
    hora_lagna_longitude_deg: f64,
    method: VarnadaMethod,
) -> Vec<(String, usize, f64)> {
    varnada_lagnas_with_method(lagna_longitude_deg, hora_lagna_longitude_deg, method)
        .into_iter()
        .map(|v| (v.name, v.sign_idx, v.sign_degree))
        .collect()
}

/// Varnada lagnas V1..V12 as `(name, sign_idx, degree_in_sign)`
/// tuples, BV Raman method (PyJHora/service default).
///
/// Inputs beyond the Lagna: the Hora Lagna longitude (see module
/// docs for how Python derives it from sunrise/Sun; not computed
/// here).
pub fn varnada_lagna_longitudes(
    lagna_longitude_deg: f64,
    hora_lagna_longitude_deg: f64,
) -> Vec<(String, usize, f64)> {
    varnada_lagna_longitudes_with_method(
        lagna_longitude_deg,
        hora_lagna_longitude_deg,
        VarnadaMethod::BvRaman,
    )
}

// ---------------------------------------------------------------------------
// Chart-remainder items: stronger rasi, graha arudhas, bhava span builders
// for the remaining bhava-madhya methods, Sripathi cusp adjustment and the
// bhava-chart planet-shift rule. See the module docs for the inventory and
// the omitted items (with reasons).
// ---------------------------------------------------------------------------

/// Signs owned by each graha (`const.house_lords_dict`, const.py:392),
/// indexed by planet id 0..8 (Sun..Ketu): Sun->[Leo], Moon->[Cancer],
/// Mars->[Aries, Scorpio], Mercury->[Gemini, Virgo],
/// Jupiter->[Sagittarius, Pisces], Venus->[Taurus, Libra],
/// Saturn->[Capricorn, Aquarius], Rahu->[Aquarius], Ketu->[Scorpio].
pub const HOUSE_LORDS_DICT: [&[usize]; 9] = [
    &[4],
    &[3],
    &[0, 7],
    &[2, 5],
    &[8, 11],
    &[1, 6],
    &[9, 10],
    &[10],
    &[7],
];

/// Prefixes of the bhava-arudha labels by base
/// (`arudhas._bhava_arudha_prefix_list`, arudhas.py:30), indexed by
/// `arudha_base` 0..8 (Lagna, Sun, Moon, Mars, Mercury, Jupiter,
/// Venus, Saturn, Rahu; base 9 = Ketu is not in the Python list).
/// Upstream mislabels are replicated verbatim: index 4 (Mercury)
/// reads `"Ju"` and index 5 (Venus) reads `"ve"`.
pub const BHAVA_ARUDHA_PREFIXES: [&str; 9] = ["A", "Su", "Mo", "Ma", "Ju", "ve", "Sa", "Ra", "Ke"];

fn stronger_rasi_rule2(maps: &Maps, rasi: usize) -> usize {
    let lord = FIXED_SIGN_LORDS[rasi % 12];
    let sign_of = |p: u8| maps.sign.get(p as usize).copied().flatten();
    // Python (house.py:772,780):
    //   [p_to_h[MERCURY], p_to_h[JUPITER], lord_of_rasi].count(rasi)
    // The third term compares the lord's planet ID against the sign
    // index — a units bug that never fires for the fixed lords
    // (lord ids 0..6 vs sign index: equal only if id == sign, which
    // no fixed lord satisfies). Replicated verbatim below.
    let mut n = 0usize;
    if sign_of(3) == Some(rasi) {
        n += 1;
    }
    if sign_of(4) == Some(rasi) {
        n += 1;
    }
    if lord as usize == rasi {
        n += 1;
    }
    // Aspects (house.py:774-776,782-784): Mercury, Jupiter and the
    // (fixed) lord aspecting the rasi by raasi drishti count — with
    // multiplicity if the lord is Mercury or Jupiter, as Python's
    // list `[MERCURY_ID, JUPITER_ID, lord]` does.
    for q in [3u8, 4, lord] {
        if let Some(sq) = sign_of(q) {
            if raasi_drishti(sq).contains(&(rasi % 12)) {
                n += 1;
            }
        }
    }
    n
}

/// Rules 1-5 of `house.stronger_rasi` (house.py:744-840): returns the
/// stronger sign, or `None` when no rule decides (Rule 5 leaves a
/// modality tie undecided; see [`stronger_rasi`] for Rule 6).
pub fn stronger_rasi_rules(positions: &[PosEntry], rasi1: usize, rasi2: usize) -> Option<usize> {
    let maps = maps_from(positions);
    let (r1, r2) = (rasi1 % 12, rasi2 % 12);
    if r1 == r2 {
        return Some(r1);
    }
    let planet_count = |r: usize| {
        (0..=8u8)
            .filter(|&p| maps.sign[p as usize] == Some(r))
            .count()
    };
    // Rule 1: more planets in the rasi (Lagna excluded).
    let (c1, c2) = (planet_count(r1), planet_count(r2));
    if c1 != c2 {
        return Some(if c1 > c2 { r1 } else { r2 });
    }
    // Rule 2: Mercury/Jupiter/dispositor conjunction + aspect counts.
    let (s1, s2) = (
        stronger_rasi_rule2(&maps, r1),
        stronger_rasi_rule2(&maps, r2),
    );
    if s1 != s2 {
        return Some(if s1 > s2 { r1 } else { r2 });
    }
    // Rule 3: a rasi containing an exalted planet wins.
    let exalted_count = |r: usize| {
        (0..=8u8)
            .filter(|&p| {
                maps.sign[p as usize] == Some(r) && HOUSE_STRENGTHS[p as usize][r] == EXALTED
            })
            .count()
    };
    let (e1, e2) = (exalted_count(r1), exalted_count(r2));
    if e1 > 0 && e2 == 0 {
        return Some(r1);
    }
    if e2 > 0 && e1 == 0 {
        return Some(r2);
    }
    // Rule 4: lord in a rasi of different oddity wins
    // (odd signs [0,2,4,6,8,10], even [1,3,5,7,9,11], const.py:541-542).
    let has_oddity = |r: usize| -> bool {
        let lord = FIXED_SIGN_LORDS[r];
        match maps.sign.get(lord as usize).copied().flatten() {
            Some(lord_sign) => r.is_multiple_of(2) != lord_sign.is_multiple_of(2),
            None => false,
        }
    };
    let (o1, o2) = (has_oddity(r1), has_oddity(r2));
    if o1 != o2 {
        return Some(if o1 { r1 } else { r2 });
    }
    // Rule 5: modality dual > fixed > movable; a tie defers to Rule 6.
    let (m1, m2) = (modality_rank(r1), modality_rank(r2));
    if m1 != m2 {
        return Some(if m1 > m2 { r1 } else { r2 });
    }
    None
}

/// Stronger of two signs from planet positions, porting
/// `house.stronger_rasi_from_planet_positions` (house.py:723-742):
/// Rules 1-5 of [`stronger_rasi_rules`], then Rule 6 — the rasi whose
/// lord (`house_owner_from_planet_positions`, stronger co-lord for
/// Scorpio/Aquarius) is more advanced in its sign (degree in sign)
/// wins; a tie goes to `rasi2`. Diverges from Python only on missing
/// planets (Python raises `KeyError`; here a missing lord's degree
/// counts as 0.0).
pub fn stronger_rasi(positions: &[PosEntry], rasi1: usize, rasi2: usize) -> usize {
    if let Some(s) = stronger_rasi_rules(positions, rasi1, rasi2) {
        return s;
    }
    let maps = maps_from(positions);
    let lord_degree = |r: usize| -> f64 {
        let lord = house_owner_maps(&maps, r);
        maps.degree
            .get(lord as usize)
            .copied()
            .flatten()
            .unwrap_or(0.0)
    };
    if lord_degree(rasi1) > lord_degree(rasi2) {
        rasi1 % 12
    } else {
        rasi2 % 12
    }
}

/// One graha arudha (pada), mirroring an element of
/// `arudhas.graha_arudhas_from_planet_positions`'s return
/// `(pada_sign, degree_in_sign)`. `planet` 9 is the Lagna entry
/// (first element), 0..8 are Sun..Ketu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrahaArudha {
    pub planet: u8,
    /// Sign index of the pada, 0..12 = Aries..Pisces.
    pub sign_idx: usize,
    /// The planet's own degree within its sign (unchanged by the
    /// pada computation, as in Python).
    pub degree: f64,
}

/// Graha arudhas (pada of each graha) from planet positions,
/// porting `arudhas.graha_arudhas_from_planet_positions`
/// (arudhas.py:186-213): the Lagna entry comes first with the Lagna
/// sign itself (and its in-sign degree), then Sun..Ketu in id order.
/// For dual-owned signs the stronger owned sign is chosen by
/// [`stronger_rasi`] (Python `stronger_rasi_from_planet_positions`).
/// The 1st/7th-from-house exception shifts the pada by 9 signs
/// (`HOUSE_10`). Planets missing from `positions` are omitted
/// (Python raises `KeyError`); an empty slice yields no entries.
pub fn graha_arudhas(positions: &[PosEntry]) -> Vec<GrahaArudha> {
    if positions.is_empty() {
        return Vec::new();
    }
    let maps = maps_from(positions);
    let lagna = positions
        .iter()
        .find(|e| e.planet == 9)
        .unwrap_or(&positions[0]);
    let mut out = Vec::with_capacity(10);
    out.push(GrahaArudha {
        planet: 9,
        sign_idx: lagna.sign_idx % 12,
        degree: if lagna.degree.is_finite() {
            lagna.degree
        } else {
            0.0
        },
    });
    for p in 0..=8u8 {
        let Some(house) = maps.sign[p as usize] else {
            continue;
        };
        let owned = HOUSE_LORDS_DICT[p as usize];
        let owned_sign = if owned.len() > 1 {
            stronger_rasi(positions, owned[0], owned[1])
        } else {
            owned[0]
        };
        // (owned+1+12-house)%12, (house+2*(that-1))%12 — Python takes
        // %12 of a possibly negative intermediate for count_to_strong
        // == 0; rem_euclid matches Python's % on negatives.
        let count_to_strong = (owned_sign as i32 + 1 + 12 - house as i32).rem_euclid(12);
        let mut pada = (house as i32 + 2 * (count_to_strong - 1)).rem_euclid(12) as usize;
        let count_from_house = (house + 12 - pada) % 12;
        if count_from_house == 0 || count_from_house == 6 {
            // 1st (Aries) or 7th (Libra) from the house: shift by HOUSE_10.
            pada = (pada + 9) % 12;
        }
        out.push(GrahaArudha {
            planet: p,
            sign_idx: pada,
            degree: maps.degree[p as usize].unwrap_or(0.0),
        });
    }
    out
}

/// Graha arudha signs only, in Python return order (Lagna sign first,
/// then Sun..Ketu padas) — the shape of `arudhas.graha_arudhas`
/// (arudhas.py:214-238) restricted to present planets.
pub fn graha_arudha_signs(positions: &[PosEntry]) -> Vec<usize> {
    graha_arudhas(positions)
        .into_iter()
        .map(|g| g.sign_idx)
        .collect()
}

/// Surya arudhas (base = Sun, `arudhas.py:159-160` wraps
/// `bhava_arudhas_from_planet_positions(..., arudha_base=1)`).
pub fn surya_arudhas(positions: &[PosEntry]) -> Arudhas {
    bhava_arudhas_with_base(positions, 1)
}

/// Chandra arudhas (base = Moon, `arudhas.py:161-162` wraps
/// `bhava_arudhas_from_planet_positions(..., arudha_base=2)`).
pub fn chandra_arudhas(positions: &[PosEntry]) -> Arudhas {
    bhava_arudhas_with_base(positions, 2)
}

/// KN Rao spans with the ascendant at the *start* of house 1
/// (charts.py method 1 with `ascendant_is_middle_of_house=False`,
/// charts.py:238-242): cusp_k = ascendant + 30k, span =
/// (cusp, cusp+15, cusp+30). `rasi_idx` follows the method-1 rule
/// (from the mid).
pub fn bhava_spans_kn_rao_start_at_ascendant(
    ascendant_deg: f64,
    planets: &[(u8, f64)],
) -> Vec<BhavaSpan> {
    let asc = norm360(ascendant_deg);
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            let cusp = norm360(asc + 30.0 * h as f64);
            (cusp, cusp + 15.0, cusp + 30.0)
        })
        .collect();
    assign_spans(&triples, planets, false)
}

/// Whole-sign bhava spans (charts.py method 2, Parashari,
/// charts.py:248-257): house h is the whole sign `asc_sign + h`,
/// start/end at its sign boundaries, mid = ascendant + 30h.
/// `rasi_idx` is from the start.
pub fn bhava_spans_whole_sign(ascendant_deg: f64, planets: &[(u8, f64)]) -> Vec<BhavaSpan> {
    let asc = norm360(ascendant_deg);
    let asc_sign = (asc / 30.0).floor() as usize % 12;
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            let start = ((asc_sign + h) % 12) as f64 * 30.0;
            (start, asc + 30.0 * h as f64, start + 30.0)
        })
        .collect();
    assign_spans(&triples, planets, true)
}

/// Equal bhava spans aligned to nakshathra-pada centres (charts.py
/// method 5, charts.py:302-319): one pada = 3°20′; house centres are
/// pada centres starting from the pada containing the ascendant.
/// `ascendant_is_middle` selects (centre±15) vs (centre, centre+30)
/// triples. `rasi_idx` is from the mid.
pub fn bhava_spans_nakshatra_pada(
    ascendant_deg: f64,
    planets: &[(u8, f64)],
    ascendant_is_middle: bool,
) -> Vec<BhavaSpan> {
    let asc = norm360(ascendant_deg);
    let one_padha = 3.0 + 20.0 / 60.0;
    let first_center = (asc / one_padha).floor() * one_padha + one_padha / 2.0;
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            let c = norm360(first_center + 30.0 * h as f64);
            if ascendant_is_middle {
                (c - 15.0, c, c + 15.0)
            } else {
                (c, c + 15.0, c + 30.0)
            }
        })
        .collect();
    assign_spans(&triples, planets, false)
}

/// Vehlow equal spans (western `V`, charts.py:327-351): house 1 is
/// centred on the ascendant. With `ascendant_is_middle` the triples
/// match KN Rao's; without it, house 1 starts at ascendant−15° with
/// the ascendant as its geometric mid — the same triples. The two
/// flags therefore yield identical spans (as in Python);
/// `rasi_idx` is from the start (western rule).
pub fn bhava_spans_vehlow(
    ascendant_deg: f64,
    planets: &[(u8, f64)],
    ascendant_is_middle: bool,
) -> Vec<BhavaSpan> {
    let asc = norm360(ascendant_deg);
    let start1 = asc - 15.0;
    let mid1 = if ascendant_is_middle {
        asc
    } else {
        start1 + 15.0
    };
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            let d = 30.0 * h as f64;
            (start1 + d, mid1 + d, start1 + 30.0 + d)
        })
        .collect();
    assign_spans(&triples, planets, true)
}

/// Spans from KP/Placidus house cusps (charts.py method 3,
/// charts.py:258-281). `cusps` are the 12 house cusps (cusp 1 first,
/// conventionally the ascendant) as a Swiss-Ephemeris
/// `houses_ex(..., 'P')` caller computes them
/// (`drik.bhaava_madhya_kp`); computing cusps from jd+place is the
/// ephemeris layer's job, not this crate's. Sandhis are forward-arc
/// midpoints between adjacent cusps. With `ascendant_is_middle`,
/// house h = (sandhi[h], cusp[h], sandhi[h+1]); otherwise house h
/// starts at cusp[h] with the arc midpoint as mid. `rasi_idx` is
/// from the start.
pub fn bhava_spans_from_kp_cusps(
    cusps: [f64; 12],
    planets: &[(u8, f64)],
    ascendant_is_middle: bool,
) -> Vec<BhavaSpan> {
    let c: Vec<f64> = cusps.iter().map(|&x| norm360(x)).collect();
    let sandhi: Vec<f64> = (0..12usize)
        .map(|h| mid_point(c[(h + 11) % 12], c[h]))
        .collect();
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            if ascendant_is_middle {
                (sandhi[h], c[h], sandhi[(h + 1) % 12])
            } else {
                (c[h], mid_point(c[h], c[(h + 1) % 12]), c[(h + 1) % 12])
            }
        })
        .collect();
    assign_spans(&triples, planets, true)
}

/// Spans from house-system mids (charts.py method 4 BV Raman and the
/// western variable-span systems, charts.py:283-301 and 377-397,
/// which share this conversion). `mids` are the 12 values a
/// Swiss-Ephemeris `houses_ex` caller returns for the system
/// (`drik.bhaava_madhya_swe`); computing them from jd+place is the
/// ephemeris layer's job. Boundaries are forward-arc midpoints
/// `c[h] = midpoint(m[h], m[h+1])`. With `ascendant_is_middle`,
/// house h = (c[h−1], m[h], c[h]); otherwise house h = (c[h−1],
/// midpoint(c[h−1], c[h]), c[h]). `rasi_idx` is from the start.
/// Note: with Placidus cusps passed as `mids` and
/// `ascendant_is_middle`, the result equals
/// [`bhava_spans_from_kp_cusps`] (charts.py methods 3 and `P`
/// coincide); the `false` variants differ in the mid only.
pub fn bhava_spans_from_mids(
    mids: [f64; 12],
    planets: &[(u8, f64)],
    ascendant_is_middle: bool,
) -> Vec<BhavaSpan> {
    let m: Vec<f64> = mids.iter().map(|&x| norm360(x)).collect();
    let c: Vec<f64> = (0..12usize)
        .map(|h| mid_point(m[h], m[(h + 1) % 12]))
        .collect();
    let triples: Vec<(f64, f64, f64)> = (0..12usize)
        .map(|h| {
            let start = c[(h + 11) % 12];
            let end = c[h];
            let mid = if ascendant_is_middle {
                m[h]
            } else {
                mid_point(start, end)
            };
            (start, mid, end)
        })
        .collect();
    assign_spans(&triples, planets, true)
}

/// Spans from equal-house cusps with cusp 1 = ascendant (western
/// `A`/`E`, charts.py:358-375). `cusps` are the 12 equal cusps
/// (ascendant + 30k, as `houses_ex` returns for `A`/`E`). With
/// `ascendant_is_middle`, house h = (cusp−15, cusp, cusp+15);
/// otherwise (cusp, cusp+15, cusp+30). `rasi_idx` is from the start
/// (so it differs from KN Rao's mid-based index even when the
/// triples coincide).
pub fn bhava_spans_from_equal_cusps(
    cusps: [f64; 12],
    planets: &[(u8, f64)],
    ascendant_is_middle: bool,
) -> Vec<BhavaSpan> {
    let triples: Vec<(f64, f64, f64)> = cusps
        .iter()
        .map(|&x| {
            let cusp = norm360(x);
            if ascendant_is_middle {
                (cusp - 15.0, cusp, cusp + 15.0)
            } else {
                (cusp, cusp + 15.0, cusp + 30.0)
            }
        })
        .collect();
    assign_spans(&triples, planets, true)
}

/// Sripathi-adjusted cusps from Placidus cusps, porting
/// `drik.bhaava_madhya_sripathi` (drik.py:1701-1717): the cusps at
/// indices 1,2 / 4,5 / 7,8 / 10,11 are moved to one-third / two-third
/// points of the quadrant arcs between cusps 0-3, 3-6, 6-9, 9-0,
/// sequentially (later quadrants read already-adjusted cusps, as in
/// Python). Input/output are 12 longitudes; quadrant cusps
/// (0, 3, 6, 9) are unchanged.
pub fn sripathi_cusps(placidus_cusps: [f64; 12]) -> [f64; 12] {
    let mut bm: [f64; 12] = placidus_cusps.map(norm360);
    let bmf = [0usize, 3, 6, 9, 12];
    for ib in 1..=4usize {
        let bi1 = bmf[ib - 1] % 12;
        let bi2 = bmf[ib] % 12;
        let b1 = bm[bi1];
        let mut b2 = bm[bi2];
        if b2 < b1 {
            b2 += 360.0;
        }
        let bd = (b2 - b1).abs() / 3.0;
        bm[(bi1 + 1) % 12] = norm360(bm[bi1 % 12] + bd);
        // Python: bm[(bi2-1)%12] — bi2 == 0 (ib=4, bmf=12) wraps to 11.
        bm[(bi2 + 11) % 12] = norm360(bm[bi2 % 12] - bd);
    }
    bm
}

/// Bhava-chart shifted positions, porting the pure shift rule of
/// `charts.bhava_chart_houses` (charts.py:403-438): planets are
/// re-signed by the bhava-chalit convention around the ascendant's
/// in-sign degree. With `starts_with_ascendant = false` (Python
/// default) the window is asc_degree ±15°: if asc_degree < 15,
/// planets beyond asc_degree+15 move one sign forward; otherwise
/// planets below asc_degree−15 move one sign back. With `true` the
/// window is [asc_degree, asc_degree+30] and planets below the
/// ascendant degree move one sign back. Degrees within the sign are
/// unchanged; entry order is preserved. The Lagna entry (planet 9,
/// else the first entry) supplies the ascendant sign/degree.
///
/// Correctness divergence: the Lagna sign stays fixed for the whole
/// zodiac, matching the geometry of `_bhaava_madhya_new`/`bhava_chart`.
/// PyJHora's old `bhava_chart_houses` assigns `L` to `asc_house - 1`
/// when `asc_longitude < 15°` (for Aries that even yields raw sign
/// `-1`), which offsets every relative house number in `bhava_houses`
/// by one. Rust follows the intended fixed-Lagna behaviour.
///
/// The progressed rasi chart Python computes from jd+place
/// (years/months/sixty-hours) is the caller's input here.
pub fn bhava_shifted_positions(
    positions: &[PosEntry],
    starts_with_ascendant: bool,
) -> Vec<PosEntry> {
    if positions.is_empty() {
        return Vec::new();
    }
    let lagna_idx = positions.iter().position(|e| e.planet == 9).unwrap_or(0);
    let asc_degree = if positions[lagna_idx].degree.is_finite() {
        positions[lagna_idx].degree
    } else {
        0.0
    };
    let (asc_start, asc_end) = if starts_with_ascendant {
        (asc_degree, asc_degree + 30.0)
    } else {
        (asc_degree - 15.0, asc_degree + 15.0)
    };
    positions
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut shifted = *e;
            if i == lagna_idx {
                // Keep the Lagna in its own sign (see doc comment).
            } else if asc_start < 0.0 {
                if e.degree > asc_end {
                    shifted.sign_idx = (e.sign_idx + 1) % 12;
                }
            } else if e.degree < asc_start {
                shifted.sign_idx = (e.sign_idx + 11) % 12;
            }
            shifted
        })
        .collect()
}

// ---------------------------------------------------------------------------
// jd+place cusp computation via jyotish-ephem (drik.bhaava_madhya_kp /
// bhaava_madhya_swe, drik.py:1658-1700; charts.py:258-397 conversions).
// These helpers are generic over the `Ephemeris` trait and use its
// optional `houses` capability, so the same code runs on the Swiss
// backend and on a browser/Android backend that supplies houses.
// ---------------------------------------------------------------------------

use jyotish_ephem::Ephemeris;

fn planet_longitudes_from_positions(positions: &[PosEntry]) -> Vec<(u8, f64)> {
    positions
        .iter()
        .map(|e| (e.planet, norm360(e.sign_idx as f64 * 30.0 + e.degree)))
        .collect()
}

/// Ascendant longitude (sidereal, under the ephemeris instance's
/// ayanamsa mode) at jd_ut/lat/lon, via
/// `SwissEphemeris::houses(..., b'P').ascendant_deg` (Placidus;
/// the ascendant proper is system-independent — `HousesResult`
/// documents it as always the ascendant even where cusp 1 differs,
/// and `swe_houses_ex` computes it from sidereal time alone).
/// Mirrors `drik.ascendant`'s `swe_houses_ex` result
/// (drik.py:1718-1731; the Hindu-rising flag bits drik adds are
/// measured inert in `swe_houses_ex`, see the ephem crate docs).
/// Errors from `houses()` validation/C library propagate.
pub fn ascendant_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<f64, String> {
    let houses = eph
        .houses(jd_ut, lat_deg, lon_deg, b'P')
        .ok_or_else(|| "ephemeris backend does not provide houses".to_string())??;
    Ok(houses.ascendant_deg)
}

/// KP bhava spans computed from jd+place: Placidus cusps via
/// `SwissEphemeris::houses(..., b'P')` (PyJHora's "KP" method *is*
/// Placidus — `drik.bhaava_madhya_kp` calls
/// `swe.houses_ex(..., hsys=b'P')`, drik.py:1688-1700; `b'K'` is Koch,
/// a different system), then the charts.py method-3 conversion
/// ([`bhava_spans_from_kp_cusps`], charts.py:258-281). `positions`
/// are `PosEntry` values (planet 9 = Lagna entry is carried through
/// as the ascendant token). `ascendant_is_middle` mirrors Python's
/// flag of the same name (default `True` in charts.py).
pub fn bhava_spans_kp_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
    positions: &[PosEntry],
    ascendant_is_middle: bool,
) -> Result<Vec<BhavaSpan>, String> {
    let houses = eph
        .houses(jd_ut, lat_deg, lon_deg, b'P')
        .ok_or_else(|| "ephemeris backend does not provide houses".to_string())??;
    let planets = planet_longitudes_from_positions(positions);
    Ok(bhava_spans_from_kp_cusps(
        houses.cusps_deg,
        &planets,
        ascendant_is_middle,
    ))
}

/// Bhava spans for a Swiss-Ephemeris house system computed from
/// jd+place, mirroring the western/BV-Raman branches of
/// `charts._bhaava_madhya_new` (charts.py:283-397):
///
/// * `b'A'`/`b'E'` (equal, cusp 1 = ascendant): conversion
///   [`bhava_spans_from_equal_cusps`] over `houses().cusps_deg`
///   (charts.py:358-375).
/// * `b'V'` (Vehlow): Python special-cases it from the ascendant
///   alone and never calls `swe_houses_ex` for the spans
///   (charts.py:327-351); wired via [`bhava_spans_vehlow`] on the
///   ascendant proper from `houses()` (the system byte is still
///   validated by `houses()`).
/// * Every other system (incl. BV Raman's `b'S'` mid path,
///   charts.py:283-301, and the western variable systems
///   B/C/H/K/M/O/P/R/T/W/X, charts.py:377-397): Python treats the
///   `swe.houses_ex` output list as *mids* and derives boundaries
///   as forward midpoints — mirrored by
///   [`bhava_spans_from_mids`] over `houses().cusps_deg`.
///   Systems `jyotish-ephem` supports beyond Python's western dict
///   (D/F/I/J/L/N/Q/U/Y/`b'i'`) take the same conversion here;
///   Python's charts dispatch would fall back to method 1 for
///   them with a warning (charts.py:216-219), so those codes are
///   an ephem-level extension, not Python-chart parity.
///
/// Errors from `houses()` (unknown system byte, `b'G'`, |lat| ≥ 90,
/// non-finite inputs) propagate unchanged.
pub fn bhava_spans_from_houses_system<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
    system: u8,
    positions: &[PosEntry],
    ascendant_is_middle: bool,
) -> Result<Vec<BhavaSpan>, String> {
    let houses = eph
        .houses(jd_ut, lat_deg, lon_deg, system)
        .ok_or_else(|| "ephemeris backend does not provide houses".to_string())??;
    let planets = planet_longitudes_from_positions(positions);
    Ok(match system {
        b'A' | b'E' => {
            bhava_spans_from_equal_cusps(houses.cusps_deg, &planets, ascendant_is_middle)
        }
        b'V' => bhava_spans_vehlow(houses.ascendant_deg, &planets, ascendant_is_middle),
        _ => bhava_spans_from_mids(houses.cusps_deg, &planets, ascendant_is_middle),
    })
}

// ---------------------------------------------------------------------------
// Extended special lagnas + Karakamsa (facade audit G3; drik.py
// special_ascendant family 2056-2239, house.py chara_karakas 192-205).
// ---------------------------------------------------------------------------

/// A special lagna position: sign index, degree within the sign and
/// full longitude — the `{sign, sign_degree, longitude_deg}` record
/// `app/service.py` `_special_lagnas` emits (service.py:399-400;
/// its sign is the two-letter code, here exposed via
/// [`SpecialLagna::sign_code`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecialLagna {
    pub sign_idx: usize,
    pub sign_degree: f64,
    pub longitude_deg: f64,
}

impl SpecialLagna {
    pub fn from_longitude(longitude_deg: f64) -> Self {
        let lon = norm360(longitude_deg);
        let (sign_idx, sign_degree) = sign_and_degree(lon);
        SpecialLagna {
            sign_idx,
            sign_degree,
            longitude_deg: lon,
        }
    }

    /// Two-letter sign code (`serializers.SIGN_CODES` order).
    pub fn sign_code(&self) -> &'static str {
        SIGN_CODES[self.sign_idx % 12]
    }
}

/// Sunrise-rate special ascendants (`drik.special_ascendant`
/// lambdas, drik.py:2057-2080).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialAscendantKind {
    /// Bhava Lagna (BL), rate 0.25.
    Bhava,
    /// Hora Lagna (HL), rate 0.5.
    Hora,
    /// Ghati Lagna (GL), rate 1.25.
    Ghati,
    /// Vighati Lagna (VL), rate 5.0.
    Vighati,
}

impl SpecialAscendantKind {
    /// Degrees travelled per elapsed minute from sunrise.
    pub fn lagna_rate_factor(self) -> f64 {
        match self {
            SpecialAscendantKind::Bhava => 0.25,
            SpecialAscendantKind::Hora => 0.5,
            SpecialAscendantKind::Ghati => 1.25,
            SpecialAscendantKind::Vighati => 5.0,
        }
    }
}

/// `special_lagna_continuity` const default (`const.py:1813`):
/// Sun longitude taken at the birth instant.
pub const SPECIAL_LAGNA_CONTINUITY_DEFAULT: bool = true;

/// Sunrise-rate special ascendant longitude, verbatim
/// (`drik.special_ascendant`, drik.py:2121):
/// `norm360(sun_longitude + (birth_hours − sunrise_hours) × 60 × rate)`.
/// Hours are local clock hours; a birth before sunrise yields a
/// negative elapsed term exactly as in Python.
pub fn special_ascendant_longitude(
    sun_longitude_deg: f64,
    birth_time_hours: f64,
    sunrise_hours: f64,
    lagna_rate_factor: f64,
) -> f64 {
    norm360(sun_longitude_deg + (birth_time_hours - sunrise_hours) * 60.0 * lagna_rate_factor)
}

fn special_ascendant_kind_longitude(
    kind: SpecialAscendantKind,
    sun_longitude_deg: f64,
    birth_time_hours: f64,
    sunrise_hours: f64,
) -> f64 {
    special_ascendant_longitude(
        sun_longitude_deg,
        birth_time_hours,
        sunrise_hours,
        kind.lagna_rate_factor(),
    )
}

/// Bhava Lagna longitude (rate 0.25, drik.py:2057-2062).
pub fn bhava_lagna_longitude(sun: f64, birth_hours: f64, sunrise_hours: f64) -> f64 {
    special_ascendant_kind_longitude(SpecialAscendantKind::Bhava, sun, birth_hours, sunrise_hours)
}

/// Hora Lagna longitude (rate 0.5, drik.py:2063-2068).
pub fn hora_lagna_longitude(sun: f64, birth_hours: f64, sunrise_hours: f64) -> f64 {
    special_ascendant_kind_longitude(SpecialAscendantKind::Hora, sun, birth_hours, sunrise_hours)
}

/// Ghati Lagna longitude (rate 1.25, drik.py:2069-2074).
pub fn ghati_lagna_longitude(sun: f64, birth_hours: f64, sunrise_hours: f64) -> f64 {
    special_ascendant_kind_longitude(SpecialAscendantKind::Ghati, sun, birth_hours, sunrise_hours)
}

/// Vighati Lagna longitude (rate 5.0, drik.py:2075-2080).
pub fn vighati_lagna_longitude(sun: f64, birth_hours: f64, sunrise_hours: f64) -> f64 {
    special_ascendant_kind_longitude(
        SpecialAscendantKind::Vighati,
        sun,
        birth_hours,
        sunrise_hours,
    )
}

/// Sree Lagna longitude (drik.py:2232-2239):
/// `ascendant + 27 × (moon_longitude mod 360/27)` — the remainder is
/// the Moon's degrees into its nakshatra (`nakshatra_pada(lon)[2]`,
/// drik.py:278-296), not the pada number.
pub fn sree_lagna_from_moon_asc_longitudes(
    moon_longitude_deg: f64,
    ascendant_longitude_deg: f64,
) -> f64 {
    let one_star = 360.0 / 27.0;
    let reminder = norm360(moon_longitude_deg) % one_star;
    norm360(ascendant_longitude_deg + reminder * 27.0)
}

const INDU_FACTORS: [i64; 7] = [30, 16, 6, 8, 10, 12, 1]; // drik.py:2183, Sun..Saturn

/// Indu Lagna (BV Raman, drik.py:2176-2194): 9th-lord factors from
/// Lagna and Moon summed mod 12 (0 → 12), counted from the Moon
/// sign; the degree is the Moon's own degree in its sign.
pub fn indu_lagna_from_longitudes(
    moon_longitude_deg: f64,
    ascendant_longitude_deg: f64,
) -> SpecialLagna {
    let moon = norm360(moon_longitude_deg);
    let (moon_sign, moon_deg) = sign_and_degree(moon);
    let asc_sign = sign_and_degree(norm360(ascendant_longitude_deg)).0;
    let ninth_from_lagna = FIXED_SIGN_LORDS[(asc_sign + 8) % 12] as usize;
    let ninth_from_moon = FIXED_SIGN_LORDS[(moon_sign + 8) % 12] as usize;
    let mut il1 = (INDU_FACTORS[ninth_from_lagna] + INDU_FACTORS[ninth_from_moon]) % 12;
    if il1 == 0 {
        il1 = 12;
    }
    let sign_idx = (moon_sign as i64 + il1 - 1).rem_euclid(12) as usize;
    SpecialLagna::from_longitude(sign_idx as f64 * 30.0 + moon_deg)
}

/// Bhrigu Bindu longitude (drik.py:2206-2218): forward midpoint of
/// the Moon and Rahu longitudes (the Moon arc wraps past 360 when
/// Moon ≤ Rahu).
pub fn bhrigu_bindhu_longitude(moon_longitude_deg: f64, rahu_longitude_deg: f64) -> f64 {
    let moon = norm360(moon_longitude_deg);
    let rahu = norm360(rahu_longitude_deg);
    let moon_add = if moon > rahu { 0.0 } else { 360.0 };
    norm360(0.5 * (rahu + moon + moon_add))
}

/// Pranapada Lagna longitude (drik.py:2124-2175): the Vighati
/// longitude plus 240° if the birth Sun is in a fixed sign, 120° if
/// dual, 0° if movable (Sun sign at the birth instant).
pub fn pranapada_longitude(vighati_longitude_deg: f64, sun_longitude_at_birth_deg: f64) -> f64 {
    let sun_sign = sign_and_degree(norm360(sun_longitude_at_birth_deg)).0;
    let offset = match sun_sign % 12 {
        1 | 4 | 7 | 10 => 240.0, // fixed signs (const.fixed_signs)
        2 | 5 | 8 | 11 => 120.0, // dual signs (const.dual_signs)
        _ => 0.0,                // movable signs
    };
    norm360(vighati_longitude_deg + offset)
}

/// Chara karakas in rank order (AK first), porting
/// `house.chara_karakas` (house.py:192-205): Sun..Rahu (ids 0..7)
/// sorted by degree-in-sign descending (stable sort, so ties keep
/// Sun→Rahu order), with Rahu reckoned as `30 − degree`. Equivalent
/// to `charts.chara_karakas` method 1 (EIGHT_KARAKA_PARASHARI,
/// charts.py:3295-3300). Missing grahas are omitted (Python
/// indexes the conventional Lagna-first Sun..Rahu slice and would
/// misrank ragged inputs differently).
pub fn chara_karakas(positions: &[PosEntry]) -> Vec<u8> {
    let maps = maps_from(positions);
    let mut pp: Vec<(u8, f64)> = Vec::with_capacity(8);
    for p in 0..=7u8 {
        if let Some(deg) = maps.degree[p as usize] {
            let value = if p == 7 { 30.0 - deg } else { deg };
            pp.push((p, value));
        }
    }
    pp.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    pp.into_iter().map(|(p, _)| p).collect()
}

/// Atmakaraka (highest chara karaka) planet id, if any.
pub fn atmakaraka(positions: &[PosEntry]) -> Option<u8> {
    chara_karakas(positions).into_iter().next()
}

/// Karakamsa sign index: the navamsa (D9, traditional) sign of the
/// Atmakaraka, mirroring the service lookup
/// (service.py:684-688: AK planet's sign in the D9 chart). `None`
/// when no graha positions are present.
pub fn karakamsa_sign(positions: &[PosEntry]) -> Option<usize> {
    let ak = atmakaraka(positions)?;
    let maps = maps_from(positions);
    let sign = maps.sign.get(ak as usize).copied().flatten()?;
    let deg = maps.degree.get(ak as usize).copied().flatten()?;
    Some(jyotish_core::varga_sign(sign as f64 * 30.0 + deg, 9).0)
}

/// The extended special-lagna set `app/service.py` `_special_lagnas`
/// emits (service.py:386-413), minus its AL/UL (arudhas, already in
/// [`bhava_arudhas`]) and VaL (varnada V1, already in
/// [`varnada_lagnas`]) entries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExtendedSpecialLagnas {
    pub hora: SpecialLagna,
    pub ghati: SpecialLagna,
    pub sree: SpecialLagna,
    pub indu: SpecialLagna,
    pub bhava: SpecialLagna,
    pub vighati: SpecialLagna,
    pub pranapada: SpecialLagna,
    pub bhrigu_bindhu: SpecialLagna,
}

fn local_clock_hours(jd_ut_plus_tz: f64) -> f64 {
    // JD fraction .5 is civil midnight; convert to civil local hours
    // (0..24) rather than the raw JD fraction (which is noon-based).
    (jd_ut_plus_tz + 0.5).rem_euclid(1.0) * 24.0
}

/// All extended special lagnas at jd_ut/place, mirroring the
/// `drik.*_lagna` calls in `service._special_lagnas`
/// (service.py:388-400) with `special_lagna_continuity` explicit
/// (Python reads the const when unset; default `True`,
/// const.py:1813 — Sun longitude at birth; `false` takes the Sun
/// at sunrise for the rate-family lagnas, while Pranapada's offset
/// sign always uses the birth Sun, drik.py:2162). Sunrise comes
/// from `jyotish_panchanga::sunrise_jd_ut` (single sunrise
/// implementation; chart → panchanga is acyclic). Rahu follows the
/// ephemeris instance's node mode (Python's global mode switch is
/// the analogue). Errors from the sunrise solver / ephemeris
/// propagate.
pub fn extended_special_lagnas_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
    tz_hours: f64,
    special_lagna_continuity: bool,
) -> Result<ExtendedSpecialLagnas, String> {
    let sunrise_ut = jyotish_panchanga::sunrise_jd_ut(eph, jd_ut, lat_deg, lon_deg, tz_hours)?;
    let birth_hours = local_clock_hours(jd_ut + tz_hours / 24.0);
    let sunrise_hours = local_clock_hours(sunrise_ut + tz_hours / 24.0);
    let sun_birth = eph.planet_longitude(jd_ut, 0)?;
    let sun_for_rate = if special_lagna_continuity {
        sun_birth
    } else {
        eph.planet_longitude(sunrise_ut, 0)?
    };
    let moon = eph.planet_longitude(jd_ut, 1)?;
    let rahu = eph.planet_longitude(jd_ut, 7)?;
    let asc = ascendant_at(eph, jd_ut, lat_deg, lon_deg)?;
    let vighati_lon = vighati_lagna_longitude(sun_for_rate, birth_hours, sunrise_hours);
    Ok(ExtendedSpecialLagnas {
        hora: SpecialLagna::from_longitude(hora_lagna_longitude(
            sun_for_rate,
            birth_hours,
            sunrise_hours,
        )),
        ghati: SpecialLagna::from_longitude(ghati_lagna_longitude(
            sun_for_rate,
            birth_hours,
            sunrise_hours,
        )),
        sree: SpecialLagna::from_longitude(sree_lagna_from_moon_asc_longitudes(moon, asc)),
        indu: indu_lagna_from_longitudes(moon, asc),
        bhava: SpecialLagna::from_longitude(bhava_lagna_longitude(
            sun_for_rate,
            birth_hours,
            sunrise_hours,
        )),
        vighati: SpecialLagna::from_longitude(vighati_lon),
        pranapada: SpecialLagna::from_longitude(pranapada_longitude(vighati_lon, sun_birth)),
        bhrigu_bindhu: SpecialLagna::from_longitude(bhrigu_bindhu_longitude(moon, rahu)),
    })
}

/// Sree Lagna at jd_ut/place (drik.sree_lagna, drik.py:2219-2231):
/// Moon longitude + ascendant from the ephemeris; no sunrise input.
pub fn sree_lagna_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<SpecialLagna, String> {
    let moon = eph.planet_longitude(jd_ut, 1)?;
    let asc = ascendant_at(eph, jd_ut, lat_deg, lon_deg)?;
    Ok(SpecialLagna::from_longitude(
        sree_lagna_from_moon_asc_longitudes(moon, asc),
    ))
}

/// Indu Lagna at jd_ut/place (drik.indu_lagna, drik.py:2176-2194).
pub fn indu_lagna_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_deg: f64,
) -> Result<SpecialLagna, String> {
    let moon = eph.planet_longitude(jd_ut, 1)?;
    let asc = ascendant_at(eph, jd_ut, lat_deg, lon_deg)?;
    Ok(indu_lagna_from_longitudes(moon, asc))
}

/// Bhrigu Bindu Lagna at jd_ut (drik.bhrigu_bindhu_lagna,
/// drik.py:2206-2218): Moon/Rahu (instance node mode) forward
/// midpoint; no sunrise input. Python's drik path uses the TRUE
/// node body via `const._RAHU` even under Mean profiles (see the
/// module docs), so pass a `NodeMode::True` instance to reproduce
/// `drik.bhrigu_bindhu_lagna` under service profiles.
pub fn bhrigu_bindhu_at<E: Ephemeris>(eph: &E, jd_ut: f64) -> Result<SpecialLagna, String> {
    let moon = eph.planet_longitude(jd_ut, 1)?;
    let rahu = eph.planet_longitude(jd_ut, 7)?;
    Ok(SpecialLagna::from_longitude(bhrigu_bindhu_longitude(
        moon, rahu,
    )))
}

// ---------------------------------------------------------------------------
// Varga projection of arudha longitudes (charts.arudha_lagna_longitudes,
// charts.py:2476-2517, over divisional_positions_from_rasi_positions,
// charts.py:1651-1668, and the per-factor chart functions).
// ---------------------------------------------------------------------------

/// One projected arudha position, mirroring a Python
/// `["A1", (sign, degree)]` element after divisional projection.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArudhaVargaPosition {
    /// 1..12 (A1..A12).
    pub index: u8,
    /// Sign index of the projected arudha, 0..12 = Aries..Pisces.
    pub sign_idx: usize,
    /// Degree within the projected sign, scaled to 0..30
    /// (Python's `(deg_in_sign * factor) % 30`).
    pub degree: f64,
    /// `sign_idx * 30 + degree` (Python composes the projected full
    /// longitude this way, charts.py:63).
    pub longitude_deg: f64,
}

/// Standard divisional factors (`divisional_chart_functions`,
/// charts.py:41-48).
pub const STANDARD_VARGA_FACTORS: [u32; 23] = [
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144, 150,
];

const MAX_DHASAVARGA_FACTOR: u32 = 300; // const.py:863

/// Resolve a Python chart_method: valid enum members pass through,
/// anything else (None, out of range) falls back to the factor's
/// const default — every factor's default is method 1
/// (const.py:1830-1974). Valid ranges are the actual per-factor
/// enums, not the stale upstream `const.varga_option_dict` counts:
/// D2:1-6, D3:1-5, D4:1-4, D5:1-4, D6:1-4, D7:1-6, D8:1-4, D9:1-6,
/// D10:1-6, D11:1-5 (intended; PyJHora aliases member values 4/4),
/// D12:1-5, D16:1-4, D20:1-4, D24:1-3, D27:1-3, D30:1-5, D40:1-4,
/// D45:1-4, D60:1-4, D81:1-4, D108:1-4, D144:1-4, D150:1-8.
fn resolve_chart_method(factor: u32, method: Option<i32>) -> i32 {
    let valid: &[i32] = match factor {
        2 | 7 | 9 | 10 => &[1, 2, 3, 4, 5, 6],
        3 | 12 | 30 => &[1, 2, 3, 4, 5],
        11 => &[1, 2, 3, 4, 5],
        16 | 20 | 40 | 45 | 60 | 81 | 108 | 144 => &[1, 2, 3, 4],
        24 | 27 => &[1, 2, 3],
        150 => &[1, 2, 3, 4, 5, 6, 7, 8],
        _ => &[1, 2, 3, 4],
    };
    match method {
        Some(m) if valid.contains(&m) => m,
        _ => 1,
    }
}

fn seg_of(deg: f64, factor: u32) -> usize {
    let f1 = 30.0 / factor as f64;
    // Match PyJHora's `int(deg // f1)` semantics (fmod remainder + round),
    // not a naive `(deg / f1).floor()` which can round up at boundaries.
    let rem = deg % f1;
    let l = ((deg - rem) / f1).round() as i64;
    l.clamp(0, factor as i64 - 1) as usize
}

fn scaled_deg(deg: f64, factor: u32) -> f64 {
    (deg * factor as f64) % 30.0
}

fn is_even_sign(sign: usize) -> bool {
    // const.even_signs = [1,3,5,7,9,11] (2nd, 4th, ... signs).
    sign % 12 % 2 == 1
}

/// Default (method-1) projection via `jyotish_core::varga_in_sign`,
/// using the parsed sign and degree directly to avoid full-longitude
/// round-trip precision loss. Core D30 uses half-open classical bands
/// matching PyJHora's `_d30_ruler_index` (correctness divergence from
/// `trimsamsa_chart`'s inclusive bounds at exact boundaries).
fn project_traditional(sign: usize, deg: f64, factor: u32) -> (usize, f64) {
    jyotish_core::varga_in_sign(sign % 12, deg, factor)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parivritti {
    Cyclic,
    EvenReverse,
    Alternate,
}

fn project_parivritti(kind: Parivritti, sign: usize, deg: f64, factor: u32) -> (usize, f64) {
    let seg = seg_of(deg, factor) as i64;
    let f = factor as i64;
    let s = sign % 12;
    let varga = match kind {
        // utils.parivritti_cyclic (utils.py:934-954): sequential hs.
        Parivritti::Cyclic => ((s as i64 * f + seg) % 12) as usize,
        // utils.parivritti_even_reverse (utils.py:907-933): odd-index
        // signs count their parts downward.
        Parivritti::EvenReverse => {
            let k = (s / 2) as i64;
            let base = k * 2 * f;
            let hs = if s.is_multiple_of(2) {
                base + seg
            } else {
                base + 2 * f - 1 - seg
            };
            hs.rem_euclid(12) as usize
        }
        // utils.parivritti_alternate (utils.py:955-971): even signs
        // ascend from Aries, odd signs descend from Pisces.
        Parivritti::Alternate => {
            if s.is_multiple_of(2) {
                (((s / 2) as i64) * f + seg).rem_euclid(12) as usize
            } else {
                (11 - (((s - 1) / 2) as i64) * f - seg).rem_euclid(12) as usize
            }
        }
    };
    let mut d = scaled_deg(deg, factor);
    // __parivritti_even_reverse (charts.py:449-456): even signs
    // reckon the within-part degree backward from the part end.
    if kind == Parivritti::EvenReverse && is_even_sign(s) {
        d = 30.0 - d;
        if d >= 30.0 {
            d -= 30.0;
        }
    }
    (varga, d)
}

const KALACHAKRA_NAVAMSA: [[usize; 4]; 27] = [
    [0, 1, 2, 3],
    [4, 5, 6, 7],
    [8, 9, 10, 11],
    [7, 6, 5, 3],
    [4, 2, 1, 0],
    [11, 10, 9, 8],
    [0, 1, 2, 3],
    [4, 5, 6, 7],
    [8, 9, 10, 11],
    [7, 6, 5, 3],
    [4, 2, 1, 0],
    [11, 10, 9, 8],
    [0, 1, 2, 3],
    [4, 5, 6, 7],
    [8, 9, 10, 11],
    [7, 6, 5, 3],
    [4, 2, 1, 0],
    [11, 10, 9, 8],
    [0, 1, 2, 3],
    [4, 5, 6, 7],
    [8, 9, 10, 11],
    [7, 6, 5, 3],
    [4, 2, 1, 0],
    [11, 10, 9, 8],
    [0, 1, 2, 3],
    [4, 5, 6, 7],
    [8, 9, 10, 11],
];

fn project_kalachakra(sign: usize, deg: f64) -> (usize, f64) {
    // charts._navamsa_kalachakra (charts.py:817-824): nakshatra/pada
    // of the full longitude, following `drik.nakshatra_pada`:
    // quotient = int(longitude / one_star); remainder = longitude % one_star;
    // pada = int(remainder / one_pada). Use positive remainder, not
    // `lon - nak*nak_span`, which can go a hair negative at boundaries.
    let lon = sign as f64 * 30.0 + deg;
    let one_star = 360.0 / 27.0;
    let one_pada = 360.0 / 108.0;
    let quotient = (lon / one_star).floor() as i64;
    let reminder = lon % one_star;
    let pada_raw = (reminder / one_pada).floor() as i64;
    let nak = quotient.clamp(0, 26) as usize;
    let pada = pada_raw.clamp(0, 3) as usize;
    (KALACHAKRA_NAVAMSA[nak][pada], scaled_deg(deg, 9))
}

const HORA_LIST_RAMAN: [[usize; 2]; 12] = [
    [7, 9],
    [1, 11],
    [5, 0],
    [3, 6],
    [4, 2],
    [2, 3],
    [6, 4],
    [0, 5],
    [11, 1],
    [9, 7],
    [10, 8],
    [8, 10],
];

const DREKKANA_JAGANNATHA: [[usize; 3]; 12] = [
    [0, 4, 8],
    [9, 1, 5],
    [6, 10, 2],
    [3, 7, 11],
    [0, 4, 8],
    [9, 1, 5],
    [6, 10, 2],
    [3, 7, 11],
    [0, 4, 8],
    [9, 1, 5],
    [6, 10, 2],
    [3, 7, 11],
];

/// D150 projection (charts.nadiamsa_chart, charts.py:1443-1573),
/// methods 1-8 (method 4 = generic cyclic).
fn project_d150(sign: usize, deg: f64, method: i32) -> (usize, f64) {
    if method == 4 {
        return project_parivritti(Parivritti::Cyclic, sign, deg, 150);
    }
    let lon = deg % 30.0;
    let (l, mut d_long) = if method == 2 {
        // Non-uniform Chandra Kala Nadi (_chandra_kala_nadi_boundaries,
        // charts.py:1354-1415): boundaries are the union of the
        // shodasa-varga internal boundaries in one sign.
        let points = d150_boundary_points();
        let l = points
            .partition_point(|&p| p <= lon)
            .saturating_sub(1)
            .min(149);
        let (start, end) = (points[l], points[l + 1]);
        (l as i64, ((lon - start) / (end - start)) * 30.0)
    } else {
        let l = seg_of(lon, 150) as i64;
        (l, scaled_deg(lon, 150))
    };
    let movable = (sign % 12).is_multiple_of(3);
    let fixed = sign % 12 % 3 == 1;
    let (base, dirn): (i64, i64) = if method == 1 {
        (sign as i64, 1)
    } else if movable {
        if matches!(method, 2 | 3 | 5 | 6 | 7) {
            (0, 1)
        } else {
            (sign as i64, 1)
        }
    } else if fixed {
        let dirn = if method == 3 { 1 } else { -1 };
        let base = match method {
            2 | 3 | 5 => 1,
            6 => 7,
            7 => 4,
            _ => sign as i64,
        };
        (base, dirn)
    } else {
        // dual
        let base = match method {
            2 | 3 | 5 => 2,
            6 | 7 => 8,
            _ => sign as i64,
        };
        (base, 1)
    };
    if dirn == -1 {
        d_long = 30.0 - d_long;
        if d_long >= 30.0 {
            d_long -= 30.0;
        }
    }
    ((((base + dirn * l) % 12 + 12) % 12) as usize, d_long)
}

fn d150_boundary_points() -> Vec<f64> {
    // Exact rational boundaries 30k/d, deduplicated by reduced
    // fraction, sorted by value (151 points, charts.py:1371-1385).
    fn gcd(mut a: i64, mut b: i64) -> i64 {
        while b != 0 {
            let t = b;
            b = a % b;
            a = t;
        }
        a.max(1)
    }
    let mut fracs: Vec<(i64, i64)> = vec![(0, 1), (30, 1)];
    for d in [2i64, 3, 4, 7, 9, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60] {
        for k in 1..d {
            let (n, den) = (30 * k, d);
            let g = gcd(n, den);
            fracs.push((n / g, den / g));
        }
    }
    fracs.sort_by(|&(n1, d1), &(n2, d2)| (n1 * d2).cmp(&(n2 * d1)));
    fracs.dedup();
    fracs.iter().map(|&(n, d)| n as f64 / d as f64).collect()
}

/// Standard per-factor projection (the `divisional_chart_functions`
/// funcs, charts.py:540-1573) for a resolved method (1..=8).
fn project_standard(sign: usize, deg: f64, factor: u32, method: i32) -> (usize, f64) {
    let s = sign % 12;
    let seg = seg_of(deg, factor) as i64;
    let d = scaled_deg(deg, factor);
    let trad = |sign: usize, deg: f64, factor: u32| project_traditional(sign, deg, factor);
    match factor {
        2 => match method {
            1 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            3 => (HORA_LIST_RAMAN[s][seg as usize], d),
            4 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            6 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            // 2 = traditional Parasara Le/Cn hora. 5 = Kashinatha:
            // documented fallback to traditional Le/Cn — in the arudha
            // context Python crashes with KeyError 'L'
            // (charts.py:484-498 over pseudo-position labels lacking
            // a Lagna entry; probed directly), so no faithful
            // per-element form exists here.
            _ => {
                let odd = s.is_multiple_of(2);
                let sun_hora = (odd && seg == 0) || (!odd && seg == 1);
                (if sun_hora { 4 } else { 3 }, d)
            }
        },
        3 => match method {
            1 => ((((s as i64 + 4 * seg) % 12 + 12) % 12) as usize, d),
            2 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            3 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            4 => (DREKKANA_JAGANNATHA[s][seg as usize], d),
            _ => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
        },
        7 => match method {
            2 => {
                let r = if is_even_sign(s) {
                    (s as i64 - (seg + 6)).rem_euclid(12) as usize
                } else {
                    ((s as i64 + seg) % 12) as usize
                };
                (r, d)
            }
            3 => {
                let r = if is_even_sign(s) {
                    ((s as i64 - (seg + 6)) - 6).rem_euclid(12) as usize
                } else {
                    ((s as i64 + seg) % 12) as usize
                };
                (r, d)
            }
            4 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            5 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            6 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        9 => match method {
            2 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            3 => project_kalachakra(s, deg),
            4 => {
                // Rangacharya (charts.py:856-857): seeds by element
                // (fire 0/+1, water 3/-1, air 6/+1, earth 9/-1).
                let (seed, dirn): (i64, i64) = match s % 4 {
                    0 => (0, 1),
                    1 => (9, -1),
                    2 => (6, 1),
                    _ => (3, -1),
                };
                ((((seed + dirn * seg) % 12 + 12) % 12) as usize, d)
            }
            5 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            6 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        10 => match method {
            2 | 3 => {
                let r = if is_even_sign(s) {
                    let v = (s as i64 - (seg + 8)).rem_euclid(12);
                    if method == 2 {
                        (v - 8).rem_euclid(12) as usize
                    } else {
                        v as usize
                    }
                } else {
                    ((s as i64 + seg) % 12) as usize
                };
                (r, d)
            }
            4 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            5 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            6 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        11 => match method {
            2 => {
                let r = (12 - s as i64 + seg).rem_euclid(12);
                ((((11 - r) % 12 + 12) % 12) as usize, d)
            }
            3 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            4 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            // Intended method 5 (Somanatha Parivritti Alternate).
            // PyJHora's D11 enum aliases method 4 and 5 to the same
            // value, so Python falls back to method 1 for explicit 5;
            // Rust implements the documented method instead.
            5 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        12 => match method {
            2 => {
                let r = if is_even_sign(s) {
                    (s as i64 - seg).rem_euclid(12) as usize
                } else {
                    ((s as i64 + seg) % 12) as usize
                };
                (r, d)
            }
            3 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            4 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            5 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        16 | 20 => match method {
            2 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            3 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            4 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        24 => {
            let odd_base: i64 = 4;
            let (even_base, even_dirn): (i64, i64) = match method {
                2 => (3, -1),
                3 => (4, 1),
                _ => (3, 1),
            };
            let r = if is_even_sign(s) {
                (even_base + even_dirn * seg).rem_euclid(12) as usize
            } else {
                ((odd_base + seg) % 12) as usize
            };
            (r, d)
        }
        27 => match method {
            2 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            3 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        30 => match method {
            2 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            3 => ((((seg + s as i64) % 12 + 12) % 12) as usize, d),
            4 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            5 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
        60 => match method {
            2 => ((seg % 12) as usize, d),
            3 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            4 => {
                let r = if is_even_sign(s) {
                    (s as i64 - seg).rem_euclid(12) as usize
                } else {
                    ((s as i64 + seg) % 12) as usize
                };
                (r, d)
            }
            _ => trad(s, deg, factor),
        },
        81 => match method {
            1 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            2 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            3 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => {
                let (s1, d1) = project_kalachakra(s, deg);
                project_kalachakra(s1, d1)
            }
        },
        108 => match method {
            2 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            3 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            4 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => {
                let (s1, d1) = project_standard(s, deg, 9, 1);
                project_standard(s1, d1, 12, 1)
            }
        },
        144 => match method {
            2 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            3 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            4 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => {
                let (s1, d1) = project_standard(s, deg, 12, 1);
                project_standard(s1, d1, 12, 1)
            }
        },
        150 => project_d150(s, deg, method),
        // 4, 5, 6, 8, 40, 45: 1 traditional, 2 cyclic, 3 even-reverse,
        // 4 alternate (charts.py funcs for these factors).
        _ => match method {
            2 => project_parivritti(Parivritti::Cyclic, s, deg, factor),
            3 => project_parivritti(Parivritti::EvenReverse, s, deg, factor),
            4 => project_parivritti(Parivritti::Alternate, s, deg, factor),
            _ => trad(s, deg, factor),
        },
    }
}

/// Custom (generic) projection (charts.custom_divisional_chart,
/// charts.py:1575-1617, over utils.__varga_non_cyclic,
/// utils.py:973-1021). `base_rasi = None` selects the cyclic
/// parivritti counting; `Some(0)` seeds from Aries, any other
/// `Some(_)` seeds from the sign itself (the Python parameter is
/// documented 0=>Aries, 1=>the sign; other values behave as 1).
fn project_custom(
    sign: usize,
    deg: f64,
    factor: u32,
    chart_method: i32,
    base_rasi: Option<usize>,
    count_from_end_of_sign: bool,
) -> (usize, f64) {
    let s = sign % 12;
    if base_rasi.is_none() {
        return project_parivritti(Parivritti::Cyclic, s, deg, factor);
    }
    let seg = seg_of(deg, factor) as i64;
    let seed: i64 = if base_rasi == Some(0) { 0 } else { s as i64 };
    let mut start = seed;
    let even = is_even_sign(s);
    let fixed = s % 3 == 1;
    let dual = s % 3 == 2;
    let earth = matches!(s, 1 | 5 | 9);
    let air = matches!(s, 2 | 6 | 10);
    let water = matches!(s, 3 | 7 | 11);
    match chart_method {
        1 if even => start += 6,
        2 if even => start += 8,
        3 if even => start += 4,
        4 if even => start += 10,
        5 if even => start += 2,
        6 if fixed => start += 4,
        6 if dual => start += 8,
        7 if fixed => start += 8,
        7 if dual => start += 4,
        8 if earth => start += 3,
        8 if air => start += 6,
        8 if water => start += 9,
        9 if earth => start += 9,
        9 if air => start += 6,
        9 if water => start += 3,
        _ => {}
    }
    let mut dirn: i64 = 1;
    if count_from_end_of_sign && even {
        start -= factor as i64 - 1;
        dirn = -1;
    }
    (
        (start + dirn * seg).rem_euclid(12) as usize,
        scaled_deg(deg, factor),
    )
}

/// Full dispatch mirror of `divisional_positions_from_rasi_positions`
/// (charts.py:1651-1668) for one element. Factor 0 stands for
/// Python's `None` (identity). Factors above 300 pass through
/// unchanged, as do factor 1.
fn project_element(
    sign: usize,
    deg: f64,
    factor: u32,
    chart_method: Option<i32>,
    base_rasi: Option<usize>,
    count_from_end_of_sign: bool,
) -> (usize, f64) {
    let s = sign % 12;
    let d = deg.rem_euclid(30.0);
    if factor <= 1 || factor > MAX_DHASAVARGA_FACTOR {
        return (s, d);
    }
    let standard = STANDARD_VARGA_FACTORS.contains(&factor)
        && base_rasi.is_none()
        && (chart_method.is_none() || chart_method.unwrap() > 0);
    if standard {
        let m = resolve_chart_method(factor, chart_method);
        project_standard(s, d, factor, m)
    } else {
        project_custom(
            s,
            d,
            factor,
            chart_method.unwrap_or(0),
            base_rasi,
            count_from_end_of_sign,
        )
    }
}

/// Decompose a full longitude to (sign, degree-in-sign) exactly as
/// `drik.dasavarga_from_long(lon, 1)` (drik.py:1750-1759), including
/// the 30°-rounding edge rule (one arc second, const.py:1336).
fn decompose_d1(lon: f64) -> (usize, f64) {
    let lon = norm360(lon);
    let mut sign = ((lon / 30.0).floor() as usize) % 12;
    let mut deg = (lon - sign as f64 * 30.0) % 30.0;
    if (deg + 1.0 / 3600.0) as i64 == 30 {
        deg = 0.0;
        sign = (sign + 1) % 12;
    }
    (sign, deg)
}

/// One projected position in a divisional chart (sign index, scaled
/// degree within the varga sign, and composed longitude).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VargaPosition {
    pub sign_idx: usize,
    pub degree: f64,
    pub longitude_deg: f64,
}

/// PyJHora `const.planet_hora_dict_for_odd_even_signs` for planets
/// 0..8 = Sun..Ketu.
const PLANET_HORA_DICT: [(usize, usize); 9] = [
    (4, 4),
    (3, 3),
    (7, 0),
    (5, 2),
    (11, 8),
    (6, 1),
    (10, 9),
    (10, 10),
    (4, 4),
];

/// D2 chart_method 5 (Kashinatha): full-chart projection.
///
/// `_hora_chart_kashinath` (charts.py:484-498) chooses the hora sign
/// from the sign owner, which for Scorpio/Aquarius depends on the whole
/// D1 chart. This is why a pure `(sign, deg)` projector cannot implement
/// method 5; the service-level projection must pass all positions.
/// Every supplied position is projected (no non-planet slicing drop,
/// unlike PyJHora's `[:planet_count]` truncation); the public varga API
/// currently supplies Lagna + the nine grahas.
fn project_d2_kashinatha(
    lagna_longitude_deg: f64,
    planet_longitudes_deg: &[f64],
) -> (VargaPosition, Vec<VargaPosition>) {
    let mut entries = Vec::with_capacity(planet_longitudes_deg.len() + 1);
    let (ls, ld) = decompose_d1(lagna_longitude_deg);
    entries.push(PosEntry {
        planet: 9,
        sign_idx: ls,
        degree: ld,
    });
    for (p, &lon) in planet_longitudes_deg.iter().enumerate() {
        let (s, d) = decompose_d1(lon);
        entries.push(PosEntry {
            planet: p as u8,
            sign_idx: s,
            degree: d,
        });
    }

    let project = |sign_idx: usize, deg: f64| -> VargaPosition {
        let hora = if deg < 15.0 { 0usize } else { 1usize };
        let lord = house_owner_from_positions(&entries, sign_idx) as usize;
        let pair = PLANET_HORA_DICT.get(lord).copied().unwrap_or((4, 4));
        let odd = sign_idx.is_multiple_of(2);
        let sign = if odd {
            if hora == 0 { pair.0 } else { pair.1 }
        } else if hora == 0 {
            pair.1
        } else {
            pair.0
        } % 12;
        let degree = scaled_deg(deg, 2);
        VargaPosition {
            sign_idx: sign,
            degree,
            longitude_deg: sign as f64 * 30.0 + degree,
        }
    };

    let lagna = project(ls, ld);
    let planets = entries[1..]
        .iter()
        .map(|e| project(e.sign_idx, e.degree))
        .collect();
    (lagna, planets)
}

/// Project the Lagna and planets (full sidereal longitudes) into a
/// divisional chart, mirroring PyJHora
/// `charts.divisional_positions_from_rasi_positions` with the same
/// `factor`, `chart_method`, `base_rasi`, and `count_from_end_of_sign`
/// selection. Factors 1 and >300 pass through unchanged. D2 method 5
/// (Kashinatha) is computed from the full D1 chart, as PyJHora does.
pub fn divisional_positions(
    lagna_longitude_deg: f64,
    planet_longitudes_deg: &[f64],
    factor: u32,
    chart_method: Option<i32>,
    base_rasi: Option<usize>,
    count_from_end_of_sign: bool,
) -> (VargaPosition, Vec<VargaPosition>) {
    let standard_d2_method5 = factor == 2
        && base_rasi.is_none()
        && (chart_method.is_none() || chart_method.unwrap() > 0)
        && resolve_chart_method(2, chart_method) == 5;
    if standard_d2_method5 {
        return project_d2_kashinatha(lagna_longitude_deg, planet_longitudes_deg);
    }

    let project = |lon: f64| -> VargaPosition {
        let (sign, deg) = decompose_d1(lon);
        let (sign_idx, degree) = project_element(
            sign,
            deg,
            factor,
            chart_method,
            base_rasi,
            count_from_end_of_sign,
        );
        VargaPosition {
            sign_idx,
            degree,
            longitude_deg: sign_idx as f64 * 30.0 + degree,
        }
    };
    (
        project(lagna_longitude_deg),
        planet_longitudes_deg.iter().map(|&lon| project(lon)).collect(),
    )
}

fn project_arudha_longitudes(
    longs: &[f64],
    factor: u32,
    chart_method: Option<i32>,
    base_rasi: Option<usize>,
    count_from_end_of_sign: bool,
) -> Vec<ArudhaVargaPosition> {
    longs
        .iter()
        .enumerate()
        .map(|(i, &lon)| {
            let (sign, deg) = decompose_d1(lon);
            let (sign_idx, degree) = project_element(
                sign,
                deg,
                factor,
                chart_method,
                base_rasi,
                count_from_end_of_sign,
            );
            ArudhaVargaPosition {
                index: (i + 1) as u8,
                sign_idx,
                degree,
                longitude_deg: sign_idx as f64 * 30.0 + degree,
            }
        })
        .collect()
}

/// Arudha lagna longitudes projected into a divisional (varga)
/// chart, porting `charts.arudha_lagna_longitudes`
/// (charts.py:2476-2495) with the Lagna base: D1 KN Rao arudha
/// longitudes ([`bhava_arudha_longitudes`]) are decomposed and each
/// projected through the divisional dispatch for `factor`
/// (1 = identity; 0 = Python `None`, identity; >300 identity).
/// `chart_method` mirrors the Python per-factor method parameter
/// (`None` → the factor's const default, all of which are method 1);
/// see the module docs for the dispatch and correctness divergences
/// (D2 method 5 Kashinatha arudha fallback, D11 method 5 Alternate,
/// D30 half-open bounds edge).
pub fn arudha_lagna_longitudes_varga(
    ascendant_deg: f64,
    positions: &[PosEntry],
    factor: u32,
    chart_method: Option<i32>,
) -> Vec<ArudhaVargaPosition> {
    arudha_lagna_longitudes_varga_full(ascendant_deg, positions, factor, chart_method, None, false)
}

/// [`arudha_lagna_longitudes_varga`] anchored at a non-Lagna base
/// planet's full longitude (Python `arudha_base != 0`,
/// charts.py:2483-2489 passing the reference planet as the span
/// anchor, arudhas.py:92-106).
pub fn arudha_lagna_longitudes_varga_from_base(
    base_longitude_deg: f64,
    positions: &[PosEntry],
    factor: u32,
    chart_method: Option<i32>,
) -> Vec<ArudhaVargaPosition> {
    arudha_lagna_longitudes_varga_full(
        base_longitude_deg,
        positions,
        factor,
        chart_method,
        None,
        false,
    )
}

/// Full dispatch form: additionally mirrors the `base_rasi` /
/// `count_from_end_of_sign` parameters of the Python fn (their
/// presence routes standard factors to the custom generic
/// projection, charts.py:1656-1666). `base_longitude_deg` is the
/// span anchor (ascendant for the Lagna base).
pub fn arudha_lagna_longitudes_varga_full(
    base_longitude_deg: f64,
    positions: &[PosEntry],
    factor: u32,
    chart_method: Option<i32>,
    base_rasi: Option<usize>,
    count_from_end_of_sign: bool,
) -> Vec<ArudhaVargaPosition> {
    let longs = bhava_arudha_longitudes_from_base(base_longitude_deg, positions);
    project_arudha_longitudes(
        longs.as_slice(),
        factor,
        chart_method,
        base_rasi,
        count_from_end_of_sign,
    )
}

/// Mixed-chart twin (`charts.arudha_lagna_longitudes_mixed_chart`,
/// charts.py:2497-2517): D1 arudha longitudes projected through
/// `factor1`/`method1` and then `factor2`/`method2` sequentially
/// (`mixed_chart_from_rasi_positions`, charts.py:1628-1649). A
/// factor of 1 is the identity. Non-standard factors pass through
/// unchanged (Python raises `KeyError` there; documented
/// divergence).
pub fn arudha_lagna_longitudes_varga_mixed(
    ascendant_deg: f64,
    positions: &[PosEntry],
    factor1: u32,
    method1: Option<i32>,
    factor2: u32,
    method2: Option<i32>,
) -> Vec<ArudhaVargaPosition> {
    arudha_lagna_longitudes_varga_mixed_from_base(
        ascendant_deg,
        positions,
        factor1,
        method1,
        factor2,
        method2,
    )
}

/// [`arudha_lagna_longitudes_varga_mixed`] anchored at a non-Lagna
/// base planet's full longitude. Note the Python mixed fn labels
/// entries with the base prefix (`_bhava_arudha_prefix_list`,
/// charts.py:2501-2512) while the plain fn hardcodes `"A"`
/// (charts.py:2481) — Rust entries carry only the numeric index.
pub fn arudha_lagna_longitudes_varga_mixed_from_base(
    base_longitude_deg: f64,
    positions: &[PosEntry],
    factor1: u32,
    method1: Option<i32>,
    factor2: u32,
    method2: Option<i32>,
) -> Vec<ArudhaVargaPosition> {
    let longs = bhava_arudha_longitudes_from_base(base_longitude_deg, positions);
    let stage = |sign: usize, deg: f64, factor: u32, method: Option<i32>| -> (usize, f64) {
        if factor <= 1 || !STANDARD_VARGA_FACTORS.contains(&factor) {
            (sign, deg)
        } else {
            project_standard(sign, deg, factor, resolve_chart_method(factor, method))
        }
    };
    longs
        .iter()
        .enumerate()
        .map(|(i, &lon)| {
            let (s0, d0) = decompose_d1(lon);
            let (s1, d1) = stage(s0, d0, factor1, method1);
            let (sign_idx, degree) = stage(s1, d1, factor2, method2);
            ArudhaVargaPosition {
                index: (i + 1) as u8,
                sign_idx,
                degree,
                longitude_deg: sign_idx as f64 * 30.0 + degree,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Delhi-1990 sample: positions from parity/chart_extra_vectors.json
    // ("Delhi-1990", Lahiri/Mean) and oracle probes of
    // app/service.py _arudhas_block / bhava_chalit_chart and
    // charts.varnada_lagna_longitudes under the same profile.
    const LAGNA_LON: f64 = 355.888558;
    // drik.hora_lagna probe: (sign 1 Ta, degree 24.818682) -> 54.818682.
    const HORA_LON: f64 = 54.818682;

    fn delhi_positions() -> Vec<PosEntry> {
        vec![
            PosEntry {
                planet: 9,
                sign_idx: 11,
                degree: 25.888558,
            }, // Lagna Pi
            PosEntry {
                planet: 0,
                sign_idx: 8,
                degree: 16.889783,
            }, // Sun Sg
            PosEntry {
                planet: 1,
                sign_idx: 10,
                degree: 6.782481,
            }, // Moon Aq
            PosEntry {
                planet: 2,
                sign_idx: 7,
                degree: 16.144113,
            }, // Mars Sc
            PosEntry {
                planet: 3,
                sign_idx: 9,
                degree: 2.007354,
            }, // Mercury Cp
            PosEntry {
                planet: 4,
                sign_idx: 2,
                degree: 11.452499,
            }, // Jupiter Ge
            PosEntry {
                planet: 5,
                sign_idx: 9,
                degree: 12.526930,
            }, // Venus Cp
            PosEntry {
                planet: 6,
                sign_idx: 8,
                degree: 21.919973,
            }, // Saturn Sg
            PosEntry {
                planet: 7,
                sign_idx: 9,
                degree: 24.725163,
            }, // Rahu Cp
            PosEntry {
                planet: 8,
                sign_idx: 3,
                degree: 24.725163,
            }, // Ketu Cn
        ]
    }

    fn delhi_planet_longitudes() -> Vec<(u8, f64)> {
        // (id, full longitude), Lagna first — Python planet_positions order.
        let mut v = vec![(9u8, LAGNA_LON)];
        for e in delhi_positions().iter().skip(1) {
            v.push((e.planet, e.sign_idx as f64 * 30.0 + e.degree));
        }
        v
    }

    fn close(actual: f64, expected: f64, tol: f64) {
        assert!(
            (actual - expected).abs() < tol,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn delhi_arudhas_match_oracle() {
        // Oracle service._arudhas_block:
        // signs     Ge Ge Vi Le Vi Ar Ta Cp Pi Vi Sc Sg (idx below)
        // house_from_lagna 4 4 7 6 7 2 3 11 1 7 9 10
        let arudhas = bhava_arudhas(&delhi_positions());
        assert_eq!(arudhas.len(), 12);
        let signs: Vec<usize> = arudhas.iter().map(|a| a.sign_idx).collect();
        assert_eq!(signs, vec![2, 2, 5, 4, 5, 0, 1, 9, 11, 5, 7, 8]);
        let codes: Vec<&str> = arudhas.iter().map(|a| a.sign_code).collect();
        assert_eq!(
            codes,
            vec!["Ge", "Ge", "Vi", "Le", "Vi", "Ar", "Ta", "Cp", "Pi", "Vi", "Sc", "Sg"]
        );
        let lords: Vec<&str> = arudhas.iter().map(|a| a.lord_name).collect();
        assert_eq!(
            lords,
            vec![
                "Mercury", "Mercury", "Mercury", "Sun", "Mercury", "Mars", "Venus", "Saturn",
                "Jupiter", "Mercury", "Mars", "Jupiter"
            ]
        );
        let from_lagna: Vec<u8> = arudhas.iter().map(|a| a.house_from_lagna).collect();
        assert_eq!(from_lagna, vec![4, 4, 7, 6, 7, 2, 3, 11, 1, 7, 9, 10]);
        for (i, a) in arudhas.iter().enumerate() {
            assert_eq!(a.index as usize, i + 1);
            assert_eq!(a.source_house as usize, i + 1);
            assert_eq!(a.lord, fixed_sign_lord(a.sign_idx));
        }
    }

    #[test]
    fn delhi_stronger_co_lords_and_arudha_exception() {
        let pos = delhi_positions();
        // Scorpio lord: Basic rule — Mars is in Scorpio, Ketu is not,
        // so Ketu (8) is the stronger co-lord.
        assert_eq!(house_owner_from_positions(&pos, 7), 8);
        // Aquarius lord: Rule 1 — Rahu in Capricorn has 2 co-occupants
        // (Mercury, Venus), Saturn in Sagittarius has 1 (Sun).
        assert_eq!(house_owner_from_positions(&pos, 10), 7);
        // A1 exception: Pisces lord Jupiter in Gemini gives an
        // unexcepted arudha in Virgo, 7th from Pisces, so it shifts
        // by 9 signs to Gemini.
        assert_eq!(bhava_arudhas(&pos)[0].sign_idx, 2);
        // Non-Sc/Aq signs use the fixed lord table.
        assert_eq!(house_owner_from_positions(&pos, 0), 2);
        assert_eq!(house_owner_from_positions(&pos, 11), 4);
    }

    #[test]
    fn delhi_bhava_spans_match_oracle_and_are_contiguous() {
        // Oracle service.bhava_chalit_chart (method 1):
        // house1 340.888558 / 355.888558 / 10.888558 planets [Ascendant]
        // then +30 deg steps; planets per oracle probe in the asserts.
        let planets = delhi_planet_longitudes();
        // Sunrise/sunset/birth JD-UT are accepted but unused by method 1.
        let spans = bhava_madhya(
            LAGNA_LON,
            2447892.575021,
            2447893.000704,
            2447892.794444,
            &planets,
        );
        assert_eq!(spans.len(), 12);
        close(spans[0].begin.longitude_deg, 340.888558, 1e-6);
        close(spans[0].madhya.longitude_deg, LAGNA_LON, 1e-9);
        close(spans[0].end.longitude_deg, 10.888558, 1e-6);
        assert_eq!(spans[0].begin.sign_idx, 11);
        assert_eq!(spans[0].madhya.sign_idx, 11);
        assert_eq!(spans[0].end.sign_idx, 0);
        close(spans[0].begin.sign_degree, 10.888558, 1e-6);

        let expected_planets: [&[u8]; 12] = [
            &[9],
            &[],
            &[],
            &[4],
            &[8],
            &[],
            &[],
            &[],
            &[2],
            &[0, 3, 6],
            &[1, 5, 7],
            &[],
        ];
        for (i, span) in spans.iter().enumerate() {
            assert_eq!(span.house as usize, i + 1);
            assert_eq!(
                span.planets.as_slice(),
                expected_planets[i],
                "house {}",
                i + 1
            );
            // Contiguous: each end is the next house's begin (mod 360).
            let next = &spans[(i + 1) % 12];
            close(span.end.longitude_deg, next.begin.longitude_deg, 1e-9);
            // Madhya is the span midpoint along the forward arc.
            close(
                norm360(span.begin.longitude_deg + 15.0),
                span.madhya.longitude_deg,
                1e-9,
            );
        }
        // Ascendant itself is in house 1 (and is its madhya).
        assert!(spans[0].planets.contains(&9));
        let delta = norm360(LAGNA_LON - spans[0].begin.longitude_deg);
        assert!(delta < 30.0);
    }

    #[test]
    fn delhi_bhava_arudha_longitudes_match_oracle() {
        // Oracle arudhas.bhava_arudha_longitudes (Delhi, Lahiri/Mean).
        let expected = [
            147.016440, 66.399667, 149.165302, 8.126149, 137.676405, 7.891009, 278.126149,
            359.165302, 353.561767, 237.016440, 227.951388, 263.561767,
        ];
        let got = bhava_arudha_longitudes(LAGNA_LON, &delhi_positions());
        assert_eq!(got.len(), 12);
        for (g, e) in got.iter().zip(expected.iter()) {
            close(*g, *e, 1e-3);
        }
    }

    #[test]
    fn delhi_varnada_bv_raman_matches_oracle() {
        // Oracle charts.varnada_lagna_longitudes (method 1):
        // V1 Ar 25.888558, then Cn Le Sc Sg Pi repeating every 6.
        let got = varnada_lagna_longitudes(LAGNA_LON, HORA_LON);
        assert_eq!(got.len(), 12);
        let expected_signs = [0usize, 3, 4, 7, 8, 11, 0, 3, 4, 7, 8, 11];
        for (i, (name, sign, deg)) in got.iter().enumerate() {
            assert_eq!(name, &format!("V{}", i + 1));
            assert_eq!(*sign, expected_signs[i], "V{}", i + 1);
            close(*deg, 25.888558, 1e-9);
        }
        // V1 within the 0.01 spec tolerance, Aries 25.888558.
        assert_eq!(got[0].1, 0);
        close(got[0].2, 25.888558, 0.01);
        // Structured form: VaL (service) is V1; longitude_deg is full.
        let structured = varnada_lagnas(LAGNA_LON, HORA_LON);
        assert_eq!(structured[0].name, "V1");
        close(structured[1].longitude_deg, 115.888558, 1e-9);
        assert_eq!(VarnadaMethod::default(), VarnadaMethod::BvRaman);
        assert_eq!(VarnadaMethod::BvRaman.code(), 1);
    }

    #[test]
    fn delhi_varnada_other_methods_match_oracle() {
        // Oracle charts.varnada_lagna_longitudes, methods 2/3/4.
        let sharma = varnada_lagna_longitudes_with_method(
            LAGNA_LON,
            HORA_LON,
            VarnadaMethod::SharmaSanthanam,
        );
        let sharma_signs: Vec<usize> = sharma.iter().map(|v| v.1).collect();
        assert_eq!(sharma_signs, vec![0, 8, 4, 4, 8, 0, 0, 8, 4, 4, 8, 0]);
        for v in &sharma {
            close(v.2, 25.888558, 1e-9);
        }

        let sanjay =
            varnada_lagna_longitudes_with_method(LAGNA_LON, HORA_LON, VarnadaMethod::SanjayRath);
        let sanjay_signs: Vec<usize> = sanjay.iter().map(|v| v.1).collect();
        assert_eq!(sanjay_signs, vec![1, 3, 5, 7, 9, 11, 1, 3, 5, 7, 9, 11]);
        for v in &sanjay {
            close(v.2, 20.707240, 1e-3);
        }

        let jha =
            varnada_lagna_longitudes_with_method(LAGNA_LON, HORA_LON, VarnadaMethod::JhaPandey);
        assert_eq!(jha[0].1, 10);
        close(jha[0].2, 1.069876, 1e-3);
        assert_eq!(jha[1].1, 1);
        close(jha[1].2, 28.930124, 1e-3);
        assert_eq!(jha[11].1, 10);
        close(jha[11].2, 1.069876, 1e-3);
    }

    #[test]
    fn empty_and_sparse_inputs_are_defensive() {
        assert!(bhava_arudhas(&[]).is_empty());
        assert_eq!(bhava_arudhas_with_base(&[], 0).len(), 0);
        let spans = bhava_madhya_kn_rao(10.0, &[]);
        assert_eq!(spans.len(), 12);
        assert!(spans.iter().all(|s| s.planets.is_empty()));
        close(spans[0].madhya.longitude_deg, 10.0, 1e-12);
        // Single-house varnada wraps house_index modulo 12.
        let v = varnada_lagna(LAGNA_LON, HORA_LON, 13, VarnadaMethod::BvRaman);
        assert_eq!(v.name, "V1");
        assert_eq!(VarnadaMethod::from_code(99), VarnadaMethod::BvRaman);
        // Planet exactly on a begin boundary belongs to that house;
        // exactly on its end belongs to the next.
        let spans = bhava_madhya_kn_rao(15.0, &[(0, 0.0), (1, 30.0)]);
        assert_eq!(spans[0].planets, vec![0]);
        assert_eq!(spans[1].planets, vec![1]);
    }

    // ---- Chart-remainder tests ----------------------------------------
    // Oracle probes (read-only, py -3.11, direct jhora calls under the
    // Lahiri/Mean service profile, Delhi-1990 jd/place):
    //   arudhas.graha_arudhas_from_planet_positions(stub positions)
    //   arudhas.bhava_arudhas_from_planet_positions(stub, base=1/2)
    //   house.stronger_rasi_from_planet_positions(stub, r1, r2)
    //   charts._bhaava_madhya_new(jd, place, method/middle variants)
    //   drik.bhaava_madhya_kp / bhaava_madhya_swe('S'/'P') /
    //        bhaava_madhya_sripathi(jd, place)
    //   arudhas.bhava_arudha_longitudes(jd, place, arudha_base=1)
    //   charts.bhava_chart_houses(jd, place[, starts_with_ascendant=True])
    // Expected values below are transcribed from those probe outputs;
    // Delhi stub longitudes are the 6-dp rounds used throughout this
    // test module, hence the 1e-3 tolerance on converted spans.

    const KP_CUSPS: [f64; 12] = [
        355.888558, 29.612379, 55.568769, 79.058258, 104.290199, 135.634095, 175.888558,
        209.612379, 235.568769, 259.058258, 284.290199, 315.634095,
    ];
    const SRIPATHI_CUSPS: [f64; 12] = [
        355.888558, 23.611791, 51.335025, 79.058258, 111.335025, 143.611791, 175.888558,
        203.611791, 231.335025, 259.058258, 291.335025, 323.611791,
    ];
    // drik.bhaava_madhya_swe(jd, place, 'S') probe output.
    const SWE_S_MIDS: [f64; 12] = [
        339.750175, 9.750175, 37.473408, 65.196641, 95.196641, 127.473408, 159.750175, 189.750175,
        217.473408, 245.196641, 275.196641, 307.473408,
    ];
    // Mids column of the same probe's METHOD 'O' (Porphyrius) output.
    const PORPHYRIUS_MIDS: [f64; 12] = [
        355.888558, 23.611791, 51.335025, 79.058258, 111.335025, 143.611791, 175.888558,
        203.611791, 231.335025, 259.058258, 291.335025, 323.611791,
    ];

    fn ang_close(actual: f64, expected: f64, tol: f64) {
        let d = norm360(actual - expected);
        assert!(
            d < tol || d > 360.0 - tol,
            "expected {expected}, got {actual} (circular diff {d})"
        );
    }

    fn assert_triple(span: &BhavaSpan, begin: f64, mid: f64, end: f64, rasi_idx: usize) {
        ang_close(span.begin.longitude_deg, begin, 1e-3);
        ang_close(span.madhya.longitude_deg, mid, 1e-3);
        ang_close(span.end.longitude_deg, end, 1e-3);
        assert_eq!(span.rasi_idx, rasi_idx, "house {}", span.house);
    }

    #[test]
    fn delhi_graha_arudhas_match_oracle() {
        // Oracle: [(11,25.888558),(0,16.889783),(8,6.782481),(4,16.144113),
        // (7,2.007354),(11,11.452499),(5,12.526930),(10,21.919973),
        // (11,24.725163),(11,24.725163)] — Lagna first, then Sun..Ketu.
        let got = graha_arudhas(&delhi_positions());
        let planets: Vec<u8> = got.iter().map(|g| g.planet).collect();
        assert_eq!(planets, vec![9, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(
            graha_arudha_signs(&delhi_positions()),
            vec![11, 0, 8, 4, 7, 11, 5, 10, 11, 11]
        );
        // Lagna consistency: first entry is the Lagna sign itself.
        assert_eq!(got[0].sign_idx, 11);
        close(got[0].degree, 25.888558, 1e-9);
        // Mercury's pada uses the stronger of Gemini/Virgo (oracle 7);
        // degree is the planet's own in-sign degree.
        close(got[4].degree, 2.007354, 1e-9);
    }

    #[test]
    fn delhi_stronger_rasi_match_oracle() {
        let pos = delhi_positions();
        // Oracle stronger_rasi_from_planet_positions(stub, r1, r2).
        for (r1, r2, expected) in [
            (0usize, 7usize, 7usize),
            (2, 5, 2),
            (8, 11, 8),
            (1, 6, 1),
            (9, 10, 9),
            (11, 5, 11),
        ] {
            assert_eq!(stronger_rasi(&pos, r1, r2), expected, "({r1},{r2})");
        }
    }

    #[test]
    fn delhi_bhava_arudha_bases_surya_chandra_match_oracle() {
        let pos = delhi_positions();
        let signs = |a: &Arudhas| a.iter().map(|x| x.sign_idx).collect::<Vec<_>>();
        // Oracle bhava_arudhas_from_planet_positions(stub, base=1/2).
        assert_eq!(
            signs(&surya_arudhas(&pos)),
            vec![5, 7, 8, 2, 2, 5, 4, 5, 0, 1, 9, 11]
        );
        assert_eq!(
            signs(&chandra_arudhas(&pos)),
            vec![8, 2, 2, 5, 4, 5, 0, 1, 9, 11, 5, 7]
        );
        // Prefix table replicated verbatim incl. upstream mislabels.
        assert_eq!(BHAVA_ARUDHA_PREFIXES[4], "Ju"); // Mercury, sic
        assert_eq!(BHAVA_ARUDHA_PREFIXES[5], "ve"); // Venus, sic
        assert_eq!(HOUSE_LORDS_DICT[3], &[2, 5]);
    }

    #[test]
    fn delhi_bhava_method1_start_at_ascendant_matches_oracle() {
        // Oracle charts._bhaava_madhya_new(method=1, middle=False):
        // house1 (355.888558, 10.888558, 385.888558->25.888558 norm),
        // rasi_idx from mid [0..11].
        let spans = bhava_spans_kn_rao_start_at_ascendant(LAGNA_LON, &delhi_planet_longitudes());
        assert_triple(&spans[0], 355.888558, 10.888558, 25.888558, 0);
        assert_triple(&spans[11], 325.888558, 340.888558, 355.888558, 11);
        let expected_planets: [&[u8]; 12] = [
            &[9],
            &[],
            &[4],
            &[8],
            &[],
            &[],
            &[],
            &[2],
            &[0, 6],
            &[3, 5, 7],
            &[1],
            &[],
        ];
        for (i, s) in spans.iter().enumerate() {
            assert_eq!(s.planets.as_slice(), expected_planets[i], "house {}", i + 1);
            assert_eq!(s.rasi_idx, i);
        }
    }

    #[test]
    fn delhi_bhava_method2_whole_sign_matches_oracle() {
        // Oracle method=2: house1 (330, 355.888558, 360->0 norm),
        // rasi_idx from start [11,0,1,...].
        let spans = bhava_spans_whole_sign(LAGNA_LON, &delhi_planet_longitudes());
        assert_triple(&spans[0], 330.0, 355.888558, 0.0, 11);
        assert_triple(&spans[1], 0.0, 25.888558, 30.0, 0);
        assert_eq!(spans[0].planets, vec![9]);
        assert_eq!(spans[8].planets, vec![2]);
        assert_eq!(spans[9].planets, vec![0, 6]);
        for (i, s) in spans.iter().enumerate() {
            assert_eq!(s.rasi_idx, (11 + i) % 12);
        }
    }

    #[test]
    fn delhi_bhava_method5_nakshatra_pada_matches_oracle() {
        let planets = delhi_planet_longitudes();
        // middle=True oracle: house1 (340, 355, 370->10), rasi from mid.
        let spans = bhava_spans_nakshatra_pada(LAGNA_LON, &planets, true);
        assert_triple(&spans[0], 340.0, 355.0, 10.0, 11);
        assert_eq!(spans[9].planets, vec![0, 3, 6]);
        assert_eq!(spans[10].planets, vec![1, 5, 7]);
        // middle=False oracle: house1 (355, 10, 385->25), rasi from mid.
        let spans = bhava_spans_nakshatra_pada(LAGNA_LON, &planets, false);
        assert_triple(&spans[0], 355.0, 10.0, 25.0, 0);
        assert_eq!(spans[0].planets, vec![9]);
        assert_eq!(spans[2].planets, vec![4]);
    }

    #[test]
    fn delhi_bhava_vehlow_and_equal_match_oracle() {
        let planets = delhi_planet_longitudes();
        // Oracle 'V' (both middle flags identical triples, rasi from
        // start): house1 (340.888558, 355.888558, 10.888558) rasi 11.
        let v_true = bhava_spans_vehlow(LAGNA_LON, &planets, true);
        let v_false = bhava_spans_vehlow(LAGNA_LON, &planets, false);
        assert_eq!(v_true, v_false);
        assert_triple(&v_true[0], 340.888558, 355.888558, 10.888558, 11);
        assert_eq!(v_true[9].planets, vec![0, 3, 6]);

        // Oracle 'A' middle=True: same triples as Vehlow.
        let equal_cusps: [f64; 12] = core::array::from_fn(|h| LAGNA_LON + 30.0 * h as f64);
        let a_true = bhava_spans_from_equal_cusps(equal_cusps, &planets, true);
        assert_triple(&a_true[0], 340.888558, 355.888558, 10.888558, 11);
        // Oracle 'A' middle=False: house1 (355.888558, 10.888558,
        // 25.888558) rasi 11 (from start); house 12 cleanly empty here
        // (Python double-counts the ascendant there via float dust at
        // the shared boundary).
        let a_false = bhava_spans_from_equal_cusps(equal_cusps, &planets, false);
        assert_triple(&a_false[0], 355.888558, 10.888558, 25.888558, 11);
        assert_eq!(a_false[0].planets, vec![9]);
        assert!(a_false[11].planets.is_empty());
    }

    #[test]
    fn delhi_bhava_kp_cusps_conversion_matches_oracle() {
        let planets = delhi_planet_longitudes();
        // Oracle method=3 middle=True (fed with KP_CUSPS above):
        // house1 (335.761327, 355.888558, 12.750469) rasi 11 [L];
        // house6 (119.962147, 135.634095, 155.761327) rasi 3.
        let spans = bhava_spans_from_kp_cusps(KP_CUSPS, &planets, true);
        assert_triple(&spans[0], 335.761327, 355.888558, 12.750469, 11);
        assert_eq!(spans[0].planets, vec![9]);
        assert_triple(&spans[5], 119.962147, 135.634095, 155.761327, 3);
        assert_eq!(spans[9].planets, vec![0, 6]);
        assert_eq!(spans[10].planets, vec![3, 5, 7]);
        // Oracle method=3 middle=False: house1 (355.888558, 12.750469,
        // 29.612379) rasi 11.
        let spans_f = bhava_spans_from_kp_cusps(KP_CUSPS, &planets, false);
        assert_triple(&spans_f[0], 355.888558, 12.750469, 29.612379, 11);
        assert_eq!(spans_f[0].planets, vec![9]);
        // Oracle 'P' middle=True coincides with method 3 (variable
        // conversion over the same placidus values); middle=False
        // differs in the mid (house1 mid 354.255898).
        let p_true = bhava_spans_from_mids(KP_CUSPS, &planets, true);
        assert_eq!(p_true, spans);
        let p_false = bhava_spans_from_mids(KP_CUSPS, &planets, false);
        close(p_false[0].madhya.longitude_deg, 354.255898, 1e-3);
        assert_triple(&p_false[0], 335.761327, 354.255898, 12.750469, 11);
    }

    #[test]
    fn delhi_bhava_from_mids_method4_and_porphyrius_match_oracle() {
        let planets = delhi_planet_longitudes();
        // Oracle method=4/'S' middle=True over SWE_S_MIDS:
        // house1 (323.611791, 339.750175, 354.750175) rasi 10 [];
        // house12 (291.335025, 307.473408, 323.611791) rasi 9 [1,7].
        let spans = bhava_spans_from_mids(SWE_S_MIDS, &planets, true);
        assert_triple(&spans[0], 323.611791, 339.750175, 354.750175, 10);
        assert!(spans[0].planets.is_empty());
        assert_triple(&spans[11], 291.335025, 307.473408, 323.611791, 9);
        assert_eq!(spans[11].planets, vec![1, 7]);
        // middle=False oracle: house1 mid 339.180983.
        let spans_f = bhava_spans_from_mids(SWE_S_MIDS, &planets, false);
        assert_triple(&spans_f[0], 323.611791, 339.180983, 354.750175, 10);
        // Oracle 'O' middle=True over PORPHYRIUS_MIDS:
        // house1 (339.750175, 355.888558, 9.750175) rasi 11 [L];
        // house10 planets [0,3,6].
        let o_spans = bhava_spans_from_mids(PORPHYRIUS_MIDS, &planets, true);
        assert_triple(&o_spans[0], 339.750175, 355.888558, 9.750175, 11);
        assert_eq!(o_spans[0].planets, vec![9]);
        assert_eq!(o_spans[9].planets, vec![0, 3, 6]);
    }

    #[test]
    fn sripathi_cusps_match_oracle() {
        // Oracle drik.bhaava_madhya_sripathi(jd, place) over KP_CUSPS.
        let got = sripathi_cusps(KP_CUSPS);
        for (g, e) in got.iter().zip(SRIPATHI_CUSPS.iter()) {
            ang_close(*g, *e, 1e-3);
        }
        // Quadrant cusps unchanged.
        for &i in &[0usize, 3, 6, 9] {
            close(got[i], KP_CUSPS[i], 1e-9);
        }
    }

    #[test]
    fn delhi_arudha_longitudes_sun_base_matches_oracle() {
        // Oracle arudhas.bhava_arudha_longitudes(jd, place, base=1);
        // Sun full longitude = 8*30 + 16.889783 = 256.889783.
        let expected = [
            156.015214, 236.950163, 272.560542, 66.015214, 75.398442, 158.164077, 107.124924,
            146.675179, 16.889783, 17.124924, 278.164077, 2.560542,
        ];
        let got = bhava_arudha_longitudes_from_base(256.889783, &delhi_positions());
        assert_eq!(got.len(), 12);
        for (g, e) in got.iter().zip(expected.iter()) {
            ang_close(*g, *e, 1e-3);
        }
        // Lagna base still reproduces the signed-off method-1 values.
        assert_eq!(
            bhava_arudha_longitudes(LAGNA_LON, &delhi_positions()),
            bhava_arudha_longitudes_from_base(LAGNA_LON, &delhi_positions())
        );
    }

    #[test]
    fn delhi_bhava_shifted_positions_match_oracle() {
        let pos = delhi_positions();
        // Oracle charts.bhava_chart_houses(jd, place) signs by planet
        // (L, Sun..Ketu): Moon Aq->Cp, Mercury Cp->Sg shifted back.
        let shifted = bhava_shifted_positions(&pos, false);
        let signs: Vec<usize> = shifted.iter().map(|e| e.sign_idx).collect();
        assert_eq!(signs, vec![11, 8, 9, 7, 8, 2, 9, 8, 9, 3]);
        // Oracle with bhava_starts_with_ascendant=True.
        let shifted_start = bhava_shifted_positions(&pos, true);
        let signs_start: Vec<usize> = shifted_start.iter().map(|e| e.sign_idx).collect();
        assert_eq!(signs_start, vec![11, 7, 9, 6, 8, 1, 8, 7, 8, 2]);
        // Degrees unchanged, order preserved.
        for (a, b) in shifted.iter().zip(pos.iter()) {
            assert_eq!(a.planet, b.planet);
            assert_eq!(a.degree, b.degree);
        }
    }

    #[test]
    fn bhava_shifted_positions_low_ascendant_keeps_lagna_sign() {
        // Synthetic low-ascendant chart (Lagna Aries 11.854°). The old
        // PyJHora `bhava_chart_houses` assigns Lagna sign -1 here,
        // offsetting relative houses by +1 (Sun in Scorpio becomes
        // house 9 instead of house 8). Rust keeps the Lagna in Aries;
        // planets beyond asc_degree+15 still shift forward.
        let pos = vec![
            PosEntry {
                planet: 9,
                sign_idx: 0,
                degree: 11.854,
            }, // Lagna Aries
            PosEntry {
                planet: 0,
                sign_idx: 7,
                degree: 10.0,
            }, // Sun Scorpio -> house 8
            PosEntry {
                planet: 1,
                sign_idx: 11,
                degree: 28.0,
            }, // Moon Pisces 28 > 26.854 -> Aries
            PosEntry {
                planet: 2,
                sign_idx: 0,
                degree: 28.0,
            }, // Mars Aries 28 -> Taurus
            PosEntry {
                planet: 3,
                sign_idx: 11,
                degree: 10.0,
            }, // Mercury Pisces 10 -> stays Pisces
        ];
        let shifted = bhava_shifted_positions(&pos, false);
        let signs: Vec<usize> = shifted.iter().map(|e| e.sign_idx).collect();
        assert_eq!(signs, vec![0, 7, 0, 1, 11]);
        let rel = |planet_sign: usize, asc_sign: usize| (planet_sign + 12 - asc_sign) % 12 + 1;
        assert_eq!(rel(signs[1], signs[0]), 8); // Sun in house 8, not 9
        assert_eq!(rel(signs[2], signs[0]), 1);
        assert_eq!(rel(signs[3], signs[0]), 2);
        assert_eq!(rel(signs[4], signs[0]), 12);
        // starts_with_ascendant=true was unaffected by the bug.
        let shifted_start = bhava_shifted_positions(&pos, true);
        assert_eq!(shifted_start[0].sign_idx, 0);
    }

    #[test]
    fn chart_remainder_sparse_inputs_are_defensive() {
        assert!(graha_arudhas(&[]).is_empty());
        assert!(graha_arudha_signs(&[]).is_empty());
        assert!(bhava_shifted_positions(&[], false).is_empty());
        // No planets: Rules 1-4 tie at zero; Rule 5 modality decides
        // (Scorpio fixed > Aries movable). No panic (Python: KeyError).
        assert_eq!(stronger_rasi(&[], 0, 7), 7);
        assert_eq!(stronger_rasi(&[], 7, 0), 7);
        // Single-entry graha list: only the Lagna entry survives.
        let single = graha_arudhas(&[PosEntry {
            planet: 9,
            sign_idx: 4,
            degree: 10.0,
        }]);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].sign_idx, 4);
    }

    // ---- Varga projection of arudha longitudes -------------------------
    // Oracle probes (read-only, py -3.11, Lahiri/Mean, direct calls):
    //   charts.arudha_lagna_longitudes(dob, tob, place, factor, method)
    //   charts.arudha_lagna_longitudes_mixed_chart(..., 9, 12)
    //   arudhas.bhava_arudha_longitudes(jd, place, arudha_base=1)
    // Delhi D1 arudha longitudes (oracle):
    //   [147.016440, 66.399667, 149.165302, 8.126149, 137.676405, 7.891009,
    //    278.126149, 359.165302, 353.561767, 237.016440, 227.951388, 263.561767]
    // Degrees below are compared with a factor-scaled tolerance:
    // stub inputs are 6-dp rounds (ascendant stub differs from the
    // oracle's rasi_chart ascendant by 5.5e-5 deg), and projection
    // multiplies degree-in-sign error by the factor. Signs are exact.

    fn assert_varga(got: &[ArudhaVargaPosition], expected: &[(usize, f64)], tol: f64, label: &str) {
        assert_eq!(got.len(), expected.len(), "{label} len");
        for (i, (g, &(es, ed))) in got.iter().zip(expected.iter()).enumerate() {
            assert_eq!(g.index as usize, i + 1, "{label} index");
            assert_eq!(g.sign_idx, es, "{label} A{} sign", i + 1);
            let d = (g.degree - ed).abs();
            assert!(
                d <= tol,
                "{label} A{} degree: expected {ed}, got {} (diff {d:e} > {tol:e})",
                i + 1,
                g.degree
            );
            ang_close(g.longitude_deg, es as f64 * 30.0 + ed, tol);
        }
    }

    fn assert_varga_signs(got: &[ArudhaVargaPosition], expected: &[usize], label: &str) {
        let signs: Vec<usize> = got.iter().map(|p| p.sign_idx).collect();
        assert_eq!(signs, expected, "{label} signs");
    }

    fn deg_tol(factor: u32) -> f64 {
        0.001 * factor as f64 + 0.002
    }

    #[test]
    fn delhi_arudha_varga_factor1_identity_matches_oracle() {
        let got = arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), 1, None);
        let expected: [(usize, f64); 12] = [
            (4, 27.01644),
            (2, 6.399667),
            (4, 29.165302),
            (0, 8.126149),
            (4, 17.676405),
            (0, 7.891009),
            (9, 8.126149),
            (11, 29.165302),
            (11, 23.561767),
            (7, 27.01644),
            (7, 17.951388),
            (8, 23.561767),
        ];
        assert_varga(&got, &expected, 0.002, "F1");
        // factor 0 (Python None) and >300 pass through unchanged.
        assert_eq!(
            arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), 0, None),
            got
        );
        assert_eq!(
            arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), 301, None),
            got
        );
    }

    #[test]
    fn delhi_arudha_varga_standard_factor_defaults_match_oracle() {
        // Oracle FACTOR*_DEF signs (charts.arudha_lagna_longitudes,
        // divisional_chart_factor=f, chart_method=None -> const
        // defaults, all method 1).
        let cases: [(u32, [usize; 12]); 23] = [
            (2, [9, 4, 9, 0, 9, 0, 7, 10, 10, 2, 2, 5]),
            (3, [0, 2, 0, 0, 8, 0, 9, 7, 7, 3, 11, 4]),
            (4, [1, 2, 1, 3, 10, 3, 0, 8, 8, 4, 1, 5]),
            (5, [6, 10, 6, 10, 8, 10, 5, 7, 9, 7, 11, 2]),
            (6, [5, 1, 5, 1, 3, 1, 7, 11, 10, 11, 9, 4]),
            (7, [10, 3, 10, 1, 8, 1, 4, 11, 10, 7, 5, 1]),
            (8, [3, 5, 3, 2, 0, 2, 2, 11, 10, 3, 0, 10]),
            (9, [8, 7, 8, 2, 5, 2, 11, 11, 10, 11, 8, 7]),
            (10, [1, 4, 1, 2, 9, 2, 7, 4, 2, 0, 8, 3]),
            (11, [5, 0, 6, 2, 2, 2, 5, 11, 9, 2, 11, 0]),
            (12, [2, 4, 3, 3, 11, 3, 0, 10, 8, 5, 2, 5]),
            (16, [6, 11, 7, 4, 1, 4, 4, 11, 8, 6, 1, 8]),
            (20, [2, 8, 3, 5, 7, 5, 5, 11, 7, 2, 7, 7]),
            (24, [1, 9, 3, 10, 6, 10, 9, 2, 9, 0, 5, 10]),
            (27, [0, 11, 2, 7, 3, 7, 10, 11, 6, 9, 1, 9]),
            (30, [6, 10, 6, 10, 8, 10, 5, 7, 9, 7, 11, 2]),
            (40, [0, 8, 2, 10, 11, 10, 4, 8, 1, 6, 5, 7]),
            (45, [8, 5, 11, 0, 6, 11, 0, 3, 7, 8, 6, 7]),
            // A12: one long multi-call oracle probe process returned
            // sign 3 here; isolated fresh-process probes (direct
            // shashtyamsa_chart call and arudha_lagna_longitudes,
            // incl. after each preceding factor) consistently give
            // 7, as derived from charts.py:1256-1262 — treated as an
            // oracle process-state anomaly.
            (60, [10, 2, 2, 4, 3, 3, 1, 9, 10, 1, 6, 7]),
            // A12 = 3 per fresh-process probes (same anomaly as F60).
            (81, [0, 11, 6, 9, 11, 9, 6, 9, 6, 3, 3, 3]),
            (108, [9, 6, 4, 7, 8, 6, 4, 7, 10, 0, 0, 7]),
            (144, [11, 10, 10, 6, 11, 4, 3, 5, 1, 2, 4, 10]),
            (150, [7, 9, 5, 4, 8, 3, 1, 0, 8, 10, 0, 5]),
        ];
        for (factor, signs) in &cases {
            let got = arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), *factor, None);
            assert_varga_signs(&got, signs, &format!("F{factor} default"));
            // Explicit method=1 agrees with the None default.
            let got1 =
                arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), *factor, Some(1));
            assert_eq!(got, got1, "F{factor} default vs method1");
        }
        // Full degree spot-checks (oracle FACTOR9_DEF / FACTOR2_DEF).
        let f9 = arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), 9, None);
        let expected9: [(usize, f64); 12] = [
            (8, 3.147956),
            (7, 27.597007),
            (8, 22.487721),
            (2, 13.13534),
            (5, 9.087642),
            (2, 11.019077),
            (11, 13.13534),
            (11, 22.487721),
            (10, 2.055904),
            (11, 3.147956),
            (8, 11.562494),
            (7, 2.055904),
        ];
        assert_varga(&f9, &expected9, deg_tol(9), "F9");
        let f2 = arudha_lagna_longitudes_varga(LAGNA_LON, &delhi_positions(), 2, None);
        let expected2: [(usize, f64); 12] = [
            (9, 24.032879),
            (4, 12.799335),
            (9, 28.330605),
            (0, 16.252298),
            (9, 5.352809),
            (0, 15.782017),
            (7, 13.747702),
            (10, 1.669395),
            (10, 12.876466),
            (2, 5.967121),
            (2, 24.097224),
            (5, 17.123534),
        ];
        assert_varga(&f2, &expected2, deg_tol(2), "F2");
    }

    #[test]
    fn delhi_arudha_varga_d9_d2_d60_methods_match_oracle() {
        let pos = delhi_positions();
        // Oracle D9 chart_method 2..6 signs.
        let d9_cases: [(i32, [usize; 12]); 5] = [
            (2, [8, 7, 8, 2, 5, 2, 3, 3, 4, 3, 6, 7]),
            (3, [11, 0, 11, 2, 2, 2, 11, 11, 10, 8, 11, 7]),
            (4, [8, 7, 8, 2, 5, 2, 7, 7, 8, 7, 10, 7]),
            (5, [8, 7, 8, 2, 5, 2, 11, 11, 10, 11, 8, 7]),
            (6, [2, 10, 2, 2, 11, 2, 9, 6, 7, 0, 3, 7]),
        ];
        for (m, signs) in &d9_cases {
            let got = arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 9, Some(*m));
            assert_varga_signs(&got, signs, &format!("D9 M{m}"));
        }
        // D9 method 5 (parivritti cyclic) coincides with traditional.
        assert_eq!(
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 9, Some(5)),
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 9, Some(1))
        );
        // Oracle D2 chart_method 2,3,4,6 signs.
        let d2_cases: [(i32, [usize; 12]); 4] = [
            (2, [3, 4, 3, 4, 3, 4, 3, 4, 4, 4, 4, 3]),
            (3, [2, 5, 2, 7, 2, 7, 9, 10, 10, 5, 5, 1]),
            (4, [9, 4, 9, 0, 9, 0, 6, 11, 11, 3, 3, 5]),
            (6, [5, 2, 5, 0, 5, 0, 3, 0, 0, 4, 4, 9]),
        ];
        for (m, signs) in &d2_cases {
            let got = arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 2, Some(*m));
            assert_varga_signs(&got, signs, &format!("D2 M{m}"));
        }
        // D2 method 5 (Kashinatha) is the documented fallback:
        // Python CRASHES in this context (KeyError 'L' from
        // house_owner_from_planet_positions on the arudha pseudo-
        // positions, probed directly); Rust falls back to
        // traditional Le/Cn hora (= method 2 output).
        assert_eq!(
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 2, Some(5)),
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 2, Some(2))
        );
        // Oracle D60 chart_method 2,3,4 signs.
        let d60_cases: [(i32, [usize; 12]); 3] = [
            (2, [6, 0, 10, 4, 11, 3, 4, 10, 11, 6, 11, 11]),
            (3, [6, 0, 10, 4, 11, 3, 7, 1, 0, 5, 0, 11]),
            (4, [10, 2, 2, 4, 3, 3, 5, 1, 0, 1, 8, 7]),
        ];
        for (m, signs) in &d60_cases {
            let got = arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 60, Some(*m));
            assert_varga_signs(&got, signs, &format!("D60 M{m}"));
        }
    }

    #[test]
    fn d11_method5_and_method_ranges_and_d2_kashinatha_full_chart() {
        // Synthetic chart: Lagna Aries 16°, planets 0..8 in
        // Aries..Sagittarius at 16°. Oracle D11 methods 1-4 from
        // charts.rudramsa_chart; method 5 is the documented intended
        // Somanatha Parivritti Alternate (PyJHora enum alias makes
        // explicit 5 fall back to method 1).
        let planet_lons: Vec<f64> = (0..9).map(|s| s as f64 * 30.0 + 16.0).collect();
        let expected: [(i32, [usize; 10]); 5] = [
            (1, [5, 5, 4, 3, 2, 1, 0, 11, 10, 9]),
            (2, [6, 6, 7, 8, 9, 10, 11, 0, 1, 2]),
            (3, [5, 5, 4, 3, 2, 1, 0, 11, 10, 9]),
            (4, [5, 5, 4, 3, 2, 1, 0, 11, 10, 9]),
            (5, [5, 5, 6, 4, 7, 3, 8, 2, 9, 1]),
        ];
        for (m, signs) in expected {
            let (l, ps) = divisional_positions(16.0, &planet_lons, 11, Some(m), None, false);
            let mut got = vec![l.sign_idx];
            got.extend(ps.iter().map(|p| p.sign_idx));
            assert_eq!(got, signs, "D11 method {m}");
            // D11 method 5 scales the within-part degree normally.
            let alt = project_standard(0, 16.0, 11, m);
            assert!((alt.1 - 26.0).abs() < 1e-12);
        }
        // Out-of-range method still falls back to default method 1.
        assert_eq!(resolve_chart_method(11, Some(9)), 1);
        // Actual enum method counts (upstream varga_option_dict is stale
        // for D9/D11/D27/D81): D9=6, D11=5 intended, D27=3, D81=4.
        assert_eq!(resolve_chart_method(9, Some(6)), 6);
        assert_eq!(resolve_chart_method(11, Some(5)), 5);
        assert_eq!(resolve_chart_method(27, Some(3)), 3);
        assert_eq!(resolve_chart_method(27, Some(4)), 1);
        assert_eq!(resolve_chart_method(81, Some(4)), 4);

        // D2 method 5 (Kashinatha) full-chart oracle on the same
        // synthetic positions (Lagna + planets all at 10°): signs and
        // scaled 20° degrees match charts.hora_chart(chart_method=5).
        let planet_lons: Vec<f64> = (0..9).map(|s| s as f64 * 30.0 + 10.0).collect();
        let (l, ps) = divisional_positions(10.0, &planet_lons, 2, Some(5), None, false);
        let mut signs = vec![l.sign_idx];
        signs.extend(ps.iter().map(|p| p.sign_idx));
        assert_eq!(signs, vec![7, 7, 1, 5, 3, 4, 2, 6, 4, 11]);
        assert!((l.degree - 20.0).abs() < 1e-12);
        assert!(ps.iter().all(|p| (p.degree - 20.0).abs() < 1e-12));
    }

    #[test]
    fn delhi_arudha_varga_custom_and_mixed_and_base_match_oracle() {
        let pos = delhi_positions();
        // chart_method=0 routes to the custom path with
        // base_rasi=None -> parivritti cyclic, which coincides with
        // traditional D9 (oracle CUSTOM_F9_M0 == FACTOR9_DEF).
        assert_eq!(
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 9, Some(0)),
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 9, None)
        );
        // Oracle custom F13 base_rasi=0 method=1 (full pairs).
        let got = arudha_lagna_longitudes_varga_full(LAGNA_LON, &pos, 13, Some(1), Some(0), false);
        let expected: [(usize, f64); 12] = [
            (11, 21.213714),
            (2, 23.195677),
            (0, 19.148931),
            (3, 15.639936),
            (7, 19.793261),
            (3, 12.583111),
            (9, 15.639936),
            (6, 19.148931),
            (4, 6.302973),
            (5, 21.213714),
            (1, 23.368046),
            (10, 6.302973),
        ];
        assert_varga(&got, &expected, deg_tol(13), "CUSTOM F13 B0 M1");
        // Oracle custom F13 base_rasi=1 method=2 count_from_end.
        let got = arudha_lagna_longitudes_varga_full(LAGNA_LON, &pos, 13, Some(2), Some(1), true);
        assert_varga_signs(
            &got,
            &[3, 4, 4, 3, 11, 3, 2, 7, 9, 4, 8, 6],
            "CUSTOM F13 B1 M2 END",
        );
        // Mixed D9xD12 == factor-108 traditional output (oracle
        // MIXED_9_12 == FACTOR108_DEF), computed by the same code
        // path, hence exact float equality.
        assert_eq!(
            arudha_lagna_longitudes_varga_mixed(LAGNA_LON, &pos, 9, None, 12, None),
            arudha_lagna_longitudes_varga(LAGNA_LON, &pos, 108, None)
        );
        // Sun base (arudha_base=1), factor 9: oracle BASE1_F9 signs.
        let got = arudha_lagna_longitudes_varga_from_base(256.889783, &pos, 9, None);
        assert_varga_signs(&got, &[10, 11, 9, 7, 10, 11, 8, 8, 5, 5, 11, 0], "BASE1 F9");
    }

    fn positions_from_lons(asc: f64, lons: [f64; 9]) -> Vec<PosEntry> {
        let mut v = Vec::with_capacity(10);
        let (s, d) = sign_and_degree(asc);
        v.push(PosEntry {
            planet: 9,
            sign_idx: s,
            degree: d,
        });
        for (i, &lon) in lons.iter().enumerate() {
            let (s, d) = sign_and_degree(lon);
            v.push(PosEntry {
                planet: i as u8,
                sign_idx: s,
                degree: d,
            });
        }
        v
    }

    #[test]
    fn mumbai_sydney_arudha_varga_f9_f1_match_oracle() {
        // Ascendant/longitudes recorded in
        // parity/chart_remainder_vectors.json (oracle rasi_chart);
        // expected signs from direct charts.arudha_lagna_longitudes
        // probes (F1 = D1 decomposition, F9 = navamsa projection).
        let mumbai = positions_from_lons(
            210.70693,
            [
                316.627292, 254.876162, 349.578535, 318.373662, 8.778791, 290.445301, 18.536862,
                98.04658, 278.04658,
            ],
        );
        let got = arudha_lagna_longitudes_varga(210.70693, &mumbai, 1, None);
        assert_varga_signs(&got, &[11, 4, 4, 3, 1, 11, 6, 7, 1, 5, 4, 1], "Mumbai F1");
        let got = arudha_lagna_longitudes_varga(210.70693, &mumbai, 9, None);
        assert_varga_signs(&got, &[7, 5, 1, 4, 2, 5, 9, 4, 5, 9, 1, 0], "Mumbai F9");

        let sydney = positions_from_lons(
            57.292245,
            [
                255.66276, 32.387909, 257.958305, 243.410451, 87.220843, 254.145192, 331.909565,
                317.984787, 137.984787,
            ],
        );
        let got = arudha_lagna_longitudes_varga(57.292245, &sydney, 1, None);
        assert_varga_signs(&got, &[3, 1, 7, 0, 10, 10, 9, 5, 0, 8, 2, 4], "Sydney F1");
        let got = arudha_lagna_longitudes_varga(57.292245, &sydney, 9, None);
        assert_varga_signs(&got, &[3, 11, 5, 1, 8, 6, 11, 5, 1, 1, 2, 2], "Sydney F9");
    }

    // ---- jd+place cusp wrappers (jyotish-ephem houses) -----------------

    #[test]
    fn houses_wrappers_propagate_validation_errors() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        let jd_ut = 2447892.7944444446;
        let pos = delhi_positions();
        // |lat| >= 90 and non-finite inputs are rejected by houses().
        assert!(ascendant_at(&eph, jd_ut, 95.0, 77.209).is_err());
        assert!(bhava_spans_kp_at(&eph, jd_ut, -90.0, 77.209, &pos, true).is_err());
        assert!(ascendant_at(&eph, f64::NAN, 28.6139, 77.209).is_err());
        assert!(ascendant_at(&eph, jd_ut, 28.6139, f64::INFINITY).is_err());
        // Unknown system byte and Gauquelin 'G' are rejected.
        assert!(
            bhava_spans_from_houses_system(&eph, jd_ut, 28.6139, 77.209, b'Z', &pos, true).is_err()
        );
        assert!(
            bhava_spans_from_houses_system(&eph, jd_ut, 28.6139, 77.209, b'G', &pos, true).is_err()
        );
    }

    /// Live-Swiss-Ephemeris oracle test (ignored by default; run with
    /// `cargo test -- --ignored` and JHORA_EPHE_DIR pointing at the
    /// PyJHora ephe data dir, e.g.
    /// D:\Astrology\PyJHora-HF-Space\jhora\data\ephe).
    ///
    /// Oracle (py -3.11, pyswisseph, Lahiri): drik.bhaava_madhya_kp
    /// cusps [355.888558, 29.612379, 55.568769, 79.058258, 104.290199,
    /// 135.634095, 175.888558, 209.612379, 235.568769, 259.058258,
    /// 284.290199, 315.634095]; swe.houses_ex(b'P') ascendant
    /// 355.888558; charts._bhaava_madhya_new method 3 spans (house1
    /// 335.761327/355.888558/12.750469 etc.) and method 'O' spans
    /// (house1 339.750175/355.888558/9.750175).
    #[test]
    #[ignore = "requires Swiss ephemeris files; set JHORA_EPHE_DIR"]
    fn houses_wrappers_kp_ascendant_and_systems_match_python_oracle() {
        use jyotish_ephem::{AyanamsaMode, SwissEphemeris};
        let Ok(dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &dir);
        let jd_ut = 2447892.7944444446; // Delhi-1990 01/01/1990 12:34 +5.5
        let (lat, lon) = (28.6139, 77.209);
        let pos = delhi_positions();

        let asc = ascendant_at(&eph, jd_ut, lat, lon).unwrap();
        eprintln!("ascendant_at Delhi = {asc:.6} (oracle 355.888558)");
        assert!(
            (asc - 355.888558).abs() < 1e-4,
            "ascendant {asc} vs oracle 355.888558"
        );

        // KP (Placidus) spans, middle=True (charts.py method 3).
        let spans = bhava_spans_kp_at(&eph, jd_ut, lat, lon, &pos, true).unwrap();
        assert_triple(&spans[0], 335.761327, 355.888558, 12.750469, 11);
        assert_triple(&spans[5], 119.962147, 135.634095, 155.761327, 3);
        assert_triple(&spans[11], 299.962147, 315.634095, 335.761327, 9);
        let expected_planets: [&[u8]; 12] = [
            &[9],
            &[],
            &[],
            &[4],
            &[8],
            &[],
            &[],
            &[],
            &[2],
            &[0, 6],
            &[3, 5, 7],
            &[1],
        ];
        for (i, s) in spans.iter().enumerate() {
            assert_eq!(
                s.planets.as_slice(),
                expected_planets[i],
                "KP house {}",
                i + 1
            );
        }

        // Porphyrius 'O' via the generic system wrapper: Python
        // treats swe 'O' output as mids (charts.py:377-397).
        let o_spans =
            bhava_spans_from_houses_system(&eph, jd_ut, lat, lon, b'O', &pos, true).unwrap();
        assert_triple(&o_spans[0], 339.750175, 355.888558, 9.750175, 11);

        // BV Raman 'S' mids via the generic wrapper (charts.py:283-301).
        let s_spans =
            bhava_spans_from_houses_system(&eph, jd_ut, lat, lon, b'S', &pos, true).unwrap();
        assert_triple(&s_spans[0], 323.611791, 339.750175, 354.750175, 10);
        assert_triple(&s_spans[1], 354.750175, 9.750175, 23.611791, 11);
    }

    // ---- Extended special lagnas + Karakamsa (G3) ----------------------
    // Oracle (py -3.11, direct drik calls under Lahiri/Mean; components
    // probed individually): per-sample sun/moon/rahu(mean)/ascendant
    // longitudes and sunrise hours recorded inline below.

    fn assert_special(got: &SpecialLagna, sign: usize, lon: f64, tol: f64, label: &str) {
        assert_eq!(got.sign_idx, sign, "{label} sign");
        assert!(
            (got.longitude_deg - lon).abs() <= tol,
            "{label}: expected lon {lon}, got {}",
            got.longitude_deg
        );
    }

    #[test]
    fn special_lagnas_pure_formulas_match_oracle_delhi() {
        // Probed components: sun 256.889783340572 (solar_longitude),
        // moon 306.7824814185468, rahu via drik._RAHU (TRUE_NODE body
        // under service profiles) 293.14515175633477,
        // ascendant 355.88855812224836, sunrise 7.30237003788352 h,
        // birth 12:34 = 12.5666667 h.
        let (sun, moon, rahu, asc) = (
            256.889783340572,
            306.7824814185468,
            293.14515175633477,
            355.88855812224836,
        );
        let (birth, sunrise) = (12.566666666666667, 7.30237003788352);
        close(hora_lagna_longitude(sun, birth, sunrise), 54.818602, 1e-3);
        close(ghati_lagna_longitude(sun, birth, sunrise), 291.711830, 1e-3);
        close(bhava_lagna_longitude(sun, birth, sunrise), 335.854193, 1e-3);
        let vl = vighati_lagna_longitude(sun, birth, sunrise);
        close(vl, 36.177970, 1e-3);
        // Sun in Sagittarius (dual sign) -> +120 deg (drik.py:2167-2173).
        close(pranapada_longitude(vl, sun), 156.177970, 1e-3);
        close(
            sree_lagna_from_moon_asc_longitudes(moon, asc),
            359.015461,
            1e-3,
        );
        assert_special(
            &indu_lagna_from_longitudes(moon, asc),
            3,
            96.782480,
            1e-3,
            "IL",
        );
        close(bhrigu_bindhu_longitude(moon, rahu), 299.963816, 1e-3);
        assert!(SPECIAL_LAGNA_CONTINUITY_DEFAULT);
        assert_eq!(SpecialAscendantKind::Hora.lagna_rate_factor(), 0.5);
    }

    #[test]
    fn special_lagnas_pure_formulas_match_oracle_mumbai_sydney() {
        // Mumbai components (probed): sun 316.627292, moon 254.876162,
        // rahu(mean) 99.350329, asc 210.706930, sunrise 7.034085613 h,
        // birth 23:59. Sydney: sun 255.662760, moon 32.387909,
        // rahu(mean) 316.830031, asc 57.292245, sunrise 5.855694681 h,
        // birth 18:45. Oracle lagna values from direct drik calls;
        // components are 6-dp, hence the 0.01 tolerance.
        let (sun, birth, sunrise) = (316.627292, 23.983333333333334, 7.034085613);
        close(hora_lagna_longitude(sun, birth, sunrise), 105.105043, 0.01);
        close(ghati_lagna_longitude(sun, birth, sunrise), 147.821670, 0.01);
        close(bhava_lagna_longitude(sun, birth, sunrise), 210.866167, 0.01);
        let vl = vighati_lagna_longitude(sun, birth, sunrise);
        close(vl, 1.404807, 0.01);
        close(pranapada_longitude(vl, sun), 241.404807, 0.01);
        close(
            sree_lagna_from_moon_asc_longitudes(254.876162, 210.706930),
            252.363292,
            0.01,
        );
        assert_special(
            &indu_lagna_from_longitudes(254.876162, 210.706930),
            5,
            164.876162,
            0.01,
            "IL Mumbai",
        );
        close(
            bhrigu_bindhu_longitude(254.876162, 99.350329),
            177.113245,
            0.01,
        );

        let (sun, birth, sunrise) = (255.662760, 18.75, 5.855694681);
        close(hora_lagna_longitude(sun, birth, sunrise), 282.491920, 0.01);
        close(ghati_lagna_longitude(sun, birth, sunrise), 142.735659, 0.01);
        close(bhava_lagna_longitude(sun, birth, sunrise), 89.077340, 0.01);
        let vl = vighati_lagna_longitude(sun, birth, sunrise);
        close(vl, 163.954356, 0.01);
        close(pranapada_longitude(vl, sun), 283.954356, 0.01);
        close(
            sree_lagna_from_moon_asc_longitudes(32.387909, 57.292245),
            211.765779,
            0.01,
        );
        assert_special(
            &indu_lagna_from_longitudes(32.387909, 57.292245),
            2,
            62.387909,
            0.01,
            "IL Sydney",
        );
        close(
            bhrigu_bindhu_longitude(32.387909, 316.830031),
            354.608970,
            0.01,
        );
    }

    #[test]
    fn chara_karakas_and_karakamsa_match_oracle() {
        // Oracle house.chara_karakas(rasi_chart positions):
        // Delhi [6,0,2,5,4,1,7,3] AK=Saturn(6) D9 sign 6;
        // Mumbai [7,5,2,6,3,0,1,4] AK=Rahu(7) D9 sign 5;
        // Sydney [4,2,0,5,7,3,1,6] AK=Jupiter(4) D9 sign 2.
        let delhi = delhi_positions();
        assert_eq!(chara_karakas(&delhi), vec![6, 0, 2, 5, 4, 1, 7, 3]);
        assert_eq!(atmakaraka(&delhi), Some(6));
        assert_eq!(karakamsa_sign(&delhi), Some(6));

        let mumbai = positions_from_lons(
            210.70693,
            [
                316.627292, 254.876162, 349.578535, 318.373662, 8.778791, 290.445301, 18.536862,
                98.04658, 278.04658,
            ],
        );
        assert_eq!(chara_karakas(&mumbai), vec![7, 5, 2, 6, 3, 0, 1, 4]);
        assert_eq!(karakamsa_sign(&mumbai), Some(5));

        let sydney = positions_from_lons(
            57.292245,
            [
                255.66276, 32.387909, 257.958305, 243.410451, 87.220843, 254.145192, 331.909565,
                317.984787, 137.984787,
            ],
        );
        assert_eq!(chara_karakas(&sydney), vec![4, 2, 0, 5, 7, 3, 1, 6]);
        assert_eq!(karakamsa_sign(&sydney), Some(2));

        assert!(chara_karakas(&[]).is_empty());
        assert_eq!(atmakaraka(&[]), None);
        assert_eq!(karakamsa_sign(&[]), None);
    }

    #[test]
    fn local_clock_hours_uses_civil_midnight() {
        // BUG-35: civil local hours, not raw JD fraction (which is noon-based).
        assert!((local_clock_hours(2451545.0) - 12.0).abs() < 1e-9);
        assert!(local_clock_hours(2451544.5).abs() < 1e-9);
        assert!((local_clock_hours(2451544.5 + 6.5 / 24.0) - 6.5).abs() < 1e-7);
    }

    /// Live-ephemeris oracle test (ignored by default; run with
    /// `cargo test -- --ignored` and JHORA_EPHE_DIR set). Compares
    /// `extended_special_lagnas_at` (mean-node instance, matching
    /// the probed Python profile) against direct drik oracle values
    /// for Delhi-1990 recorded in the pure-formula tests above.
    #[test]
    #[ignore = "requires Swiss ephemeris files; set JHORA_EPHE_DIR"]
    fn extended_special_lagnas_at_matches_python_oracle() {
        use jyotish_ephem::{AyanamsaMode, NodeMode, SwissEphemeris};
        let Ok(dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        // NodeMode::True instance: Python's drik BBL path uses the
        // TRUE node body via const._RAHU even under Mean service
        // profiles (const.set_node_mode ignores its argument);
        // the other lagnas are node-independent.
        let eph =
            SwissEphemeris::with_ephe_path_and_node(AyanamsaMode::Lahiri, &dir, NodeMode::True);
        use jyotish_ephem::Ephemeris as _;
        let jd_ut = 2447892.7944444446;
        eprintln!(
            "moon={:.6} rahu={:.6} (Python drik _RAHU components 306.782481 / 293.145152)",
            eph.planet_longitude(jd_ut, 1).unwrap(),
            eph.planet_longitude(jd_ut, 7).unwrap()
        );
        let all = extended_special_lagnas_at(&eph, jd_ut, 28.6139, 77.209, 5.5, true).unwrap();
        let check = |label: &str, got: &SpecialLagna, sign: usize, lon: f64, tol: f64| {
            let diff = (got.longitude_deg - lon).abs();
            eprintln!(
                "{label}: sign {} (oracle {sign}), lon {:.6} vs {lon} (diff {diff:.2e})",
                got.sign_idx, got.longitude_deg
            );
            assert_eq!(got.sign_idx, sign, "{label} sign");
            assert!(diff <= tol, "{label} lon diff {diff:e} > {tol:e}");
        };
        check("HL", &all.hora, 1, 54.818602, 0.01);
        check("GL", &all.ghati, 9, 291.711830, 0.01);
        check("SL", &all.sree, 11, 359.015461, 0.01);
        check("IL", &all.indu, 3, 96.782480, 0.01);
        check("BL", &all.bhava, 11, 335.854193, 0.01);
        check("VL", &all.vighati, 1, 36.177970, 0.05);
        check("PP", &all.pranapada, 5, 156.177970, 0.05);
        check("BBL", &all.bhrigu_bindhu, 9, 299.963816, 0.01);
    }
    #[test]
    fn rule2_witness_list_deduplicates_mercury_and_jupiter_dispositors() {
        // BUG-31 classical rule: when the sign dispositor is Mercury (or
        // Jupiter), it must count once for conjunction and once for aspect,
        // not twice as Python's 3-element witness list does.
        let mut maps = Maps {
            sign: [None; 10],
            degree: [Some(10.0); 10],
        };
        // Mercury (3) in Gemini (2): conjunction with Gemini itself.
        maps.sign[3] = Some(2);
        // Jupiter (4) in Pisces (11): dual sign aspects Gemini (2) and Virgo (5).
        maps.sign[4] = Some(11);
        // Gemini dispositor is Mercury (3): unique witnesses [3,4].
        let gemini = stronger_planet_rule2_count(&maps, 2, FIXED_SIGN_LORDS[2]);
        // Mercury conjunction (+1); Jupiter in Pisces aspects Gemini (+1).
        assert_eq!(gemini, 2, "deduplicated witness count");
        // The old duplicate list [3,4,3] would have returned 3 here.
        let mut old = 0usize;
        for q in [3u8, 4, 3] {
            if maps.sign[q as usize] == Some(2) {
                old += 1;
            }
            if let Some(sq) = maps.sign[q as usize] {
                if raasi_drishti(sq).contains(&2) {
                    old += 1;
                }
            }
        }
        assert_eq!(old, 3, "test premise: duplicate witness would add one more");

        // Virgo (5) dispositor Mercury: Mercury in Gemini aspects Virgo
        // (dual aspects other duals); Jupiter in Pisces also aspects Virgo.
        let virgo = stronger_planet_rule2_count(&maps, 5, FIXED_SIGN_LORDS[5]);
        assert_eq!(virgo, 2);
    }
}
