// SPDX-License-Identifier: AGPL-3.0-or-later
//! Graha dasha families (Module 4b): the 24 systems dispatched by
//! [`graha::graha_dasha_rows`] / [`graha::dasha_rows_for_system`],
//! ported from `jhora/horoscope/dhasa/graha/*.py` plus
//! `jhora/horoscope/dhasa/panchasvara.py`, mirroring the adapter
//! semantics of `app/service.py` (`_generic_graha_dasha`,
//! `_normalize_rows`, `GRAHA_DASHAS`):
//!
//! * Attempt signatures: Python entry points take either
//!   `(jd_local, place)` or `(dob, tob, place)`; both collapse to
//!   `(jd_ut, tz_hours)` here (`jd_local = jd_ut + tz/24`), with all
//!   boundary arithmetic in UT space and row tuples emitted via the
//!   local conversion of `super::jd_ut_to_local_tuple`, exactly as
//!   the Vimshottari port does. The place-aware variants
//!   ([`graha::graha_dasha_rows_at`] /
//!   [`graha::graha_dasha_rows_at_with_lagna`]) additionally take
//!   `(latitude_deg, longitude_deg)` for the systems that read
//!   sunrise/sunset at the birth place (kaala; tithi one-day-hours).
//! * Return shapes: the Python modules return either bare row lists
//!   (`[[lords, start_tuple, duration], ...]`), `(balance, rows)`
//!   (yoga_vimsottari, aayu type, kaala type) or
//!   `(balance, start, rows)`-style triples for newer modules. The
//!   Rust dispatcher returns
//!   `(Option<String> /*balance raw repr*/, Vec<DashaRow>)`:
//!   `None` for bare-list modules; for tuple-returning modules the
//!   repr of the Python first element (`"(5, 0, 26)"` for
//!   yoga_vimsottari's `panchanga_date_diff` triple, `"0"/"1"/"2"`
//!   for aayu's `AAYU_TYPE`, `"0".."3"` for kaala's `KAALA_TYPE`,
//!   and the Vimshottari balance triple when the dispatcher is
//!   asked for `"vimshottari"`).
//! * Start normalisation: JD-number starts (some modules) and
//!   formatted-string starts (others) in Python are unified here to
//!   `(year, month, day, fractional_hour)` local tuples, lords are
//!   the normalised name strings (`service.PLANETS` mapping, with
//!   the documented exceptions below).
//!
//! # Lord representations that are not planet names
//!
//! * **Saptharishi**: lords are sidereal-nakshatra-derived
//!   period tokens rendered exactly as the service pivot renders
//!   them via `_map_lord_token` (`app/service.py:466-473` mapped
//!   over this system's tokens): numeric tokens 0..=8 become
//!   planet names (`PLANETS`), tokens >= 9 stay numeric strings
//!   (Delhi's lagna nakshatra 26 sequence is therefore all-numeric,
//!   while a sequence crossing 8/7/6 reads `..., "9", "Ketu",
//!   "Rahu", "Saturn", ...`).
//! * **Karaka**: lords are `"{karaka_name}:{planet_name}"` (e.g.
//!   `"atma_karaka:Saturn"`) — the clean structured form of the
//!   Python `show_karaka_as_pair=2` pairs `('atma_karaka', 6)`,
//!   which the service pivot stringifies as
//!   `"('atma_karaka', 6)"`.
//! * **Panchasvara**: element names (`"prithvi"`, `"vaayu"`, ...),
//!   Naisargika/Aayu lagna token: `"L"` (as in the oracle pivot).
//! * **Rashmi** (ported from `rashmi.get_rashmi_dhasa_bhukthi`, the
//!   entry point the service adapter tries by name after the
//!   Module-4b fix): plain planet names in ray-descending order.
//!
//! # Lagna longitude
//!
//! Several systems are lagna-seeded and **require** a lagna
//! longitude: saptharishi (seed nakshatra), tara (kendra
//! occupants), moola, karaka, buddhi_gathi, naisargika ('L'
//! antara), aayu (lagna longevity / stronger-of) and
//! ashtakavarga_dasha (BAV house list). The [`Ephemeris`] trait
//! has no ascendant query, so the lagna is resolved, in order:
//! (1) the explicit argument of
//! [`graha::graha_dasha_rows_with_lagna`]; (2) planet id
//! [`graha::LAGNA_PLANET_ID`] (9) on the ephemeris, for
//! backends/stubs that support it. If neither is available the
//! lagna-seeded systems return `Err` naming the system — the
//! plain dispatcher does **not** substitute the Moon longitude
//! (audit H1: the old silent fallback produced plausible-but-
//! wrong rows, and the Swiss backend always took that path).
//! Non-lagna-seeded systems are unaffected. Callers holding a
//! real ascendant should use the `_with_lagna` entry point.
//!
//! # Year lengths
//!
//! Mirrored per module, not unified: the nakshatra/tithi/yoga/
//! karana/tara clones and ashtottari-family advance boundaries with
//! `drik._get_dhasa_end_jd` (true-sidereal Sun-arc crossings — the
//! `super::dasa_end_jd_ut` solcross port) and seed starts with
//! `drik._get_dhasa_start_jd` (`super::dasa_start_jd_ut`). The
//! newer bespoke modules (moola, kaala, karaka, buddhi_gathi,
//! naisargika, aayu, saptharishi, rashmi, panchasvara) advance by
//! `duration_years * year_duration` with
//! `year_duration = drik.dhasa_year_duration(...)` under the
//! default `TRUE_SIDEREAL_YEAR` resolution (true sidereal year in
//! days at birth — `super::true_sidereal_year_days`), exactly as
//! their Python code does. Durations are rounded the way each
//! module rounds (`round(dur, depth)` or `round(dur, depth+1)`,
//! Python banker's rounding; unrounded for the
//! ashtottari-proportional family).
//!
//! [`DashaYearMode`] is threaded through `Ctx`: `Ctx::year_days`
//! resolves the mode at birth (true sidereal, or the mean/savana
//! constant), and `Ctx::seed_jd` / `Ctx::end_jd` honor the mode's
//! Python branch (`drik.py:5043-5056,5195-5209`). The historical
//! `graha_dasha_rows*` entry points delegate with
//! [`DashaYearMode::Sidereal`]; the `*_with_year` variants apply a
//! profile `dasha_year`. The Vimshottari dispatcher shortcut calls
//! `vimshottari_rows_with_year` with the same mode.
//!
//! # Tithi / karana / yoga seed fractions (clock-time path)
//!
//! `tithi_ashtottari`, `tithi_yogini`,
//! `karana_chathuraaseethi_sama` and `yoga_vimsottari` seed from
//! `fraction_elapsed = 1 - utils.get_fraction(start_h, end_h,
//! birth_h)` over *clock* start/end hours produced by the active
//! planet-speed paths (`const.use_planet_speed_for_panchangam_
//! end_timings == True`): `drik.tithi_using_planet_speed`
//! (`drik.py:684-711`, end clock extrapolated with the relative
//! Moon−Sun speed × `day_length+night_length`), `drik.yogam`
//! (`drik.py:983-1010`, ×24), and `drik.karana` (`drik.py:1036-
//! 1054`, tithi halves split at the clock midpoint). The port
//! mirrors those formulas exactly (`Ctx::tithi_clock`,
//! `Ctx::yoga_clock`, `Ctx::karana_clock`, `get_fraction`),
//! with speeds from the trait's exact FLG_SPEED speeds
//! (`planet_longitude_speed_deg_day`, mirroring
//! `drik.daily_moon_speed`/`daily_sun_speed` xx\[3\] readings;
//! trait-default central difference for stub backends).
//! Note the speeds cancel algebraically when the segment start
//! clock is non-negative (fraction = angle fraction), so the
//! clock path only bites in the negative-start `get_fraction`
//! adjustment — which is precisely where an exact-crossing
//! fraction would diverge by days after the ×years seed step.
//! Post-seed boundaries still advance via the solcross machinery.
//!
//! # Deviations forced by the trait surface (documented)
//!
//! * **Kaala**: without a place (plain dispatcher) Python's
//!   `drik.sunrise/sunset` reads are replaced by the equinox
//!   approximation (sunrise 06:00, sunset 18:00 local) — type and
//!   structure preserved, durations approximate. With a place
//!   (`_at` variants) the local solver `sun_event_jd_ut` mirrors
//!   `swe.rise_trans` Hindu-rising geometry (centre altitude
//!   0.0°, Lahiri ayanamsa, Meeus GMST — constants mirrored from
//!   `jyotish-panchanga` without depending on it).
//! * **Rashmi retrograde**: `drik.planets_in_retrograde` reads the
//!   Swiss speed flag; here retrograde is the sign of the trait
//!   speed (`planet_longitude_speed_deg_day` < 0), exact on the
//!   Swiss backend.
//! * **Aayu `bhava_starts`/Santhanam chakrapata**: the Python
//!   service path uses `method=2` (Varahamihira chakrapata), which
//!   is what is ported; the Santhanam variant's unused-at-runtime
//!   bhava tables are not needed.
//!
//! # Excluded / TODO
//!
//! * `ashtakavarga_dasha` (`graha/ashtaka_varga.py`) is implemented
//!   (BAV_PLANET defaults) via [`ashtakavarga_dasha_rows`] / the
//!   dispatcher, using `jyotish-chart` for BAV.
//! * `graha/applicability.py` applicability conditions are ported
//!   as advisory structured data ([`applicable_systems`]); they
//!   never gate emission (the hosted service does not expose
//!   them at all). The two TODO systems (shattrimsa/shodasottari)
//!   report `applicable == false`, mirroring Python.
//! * Tribhagi variations and non-default antardhasa options
//!   (options 2..6) are not exposed, mirroring the service calls
//!   (which use module defaults); each module's default option
//!   (1, except tithi_ashtottari's 3) is ported.

use jyotish_ephem::Ephemeris;
use std::cell::OnceCell;

use super::{
    dasa_end_jd_ut_with_mode, dasa_start_jd_ut_with_mode, jd_ut_to_local_tuple, year_days_at_place,
    DashaRow, DashaYearMode, MOON_ID, ONE_STAR_DEG, PLANET_NAMES, SUN_ID,
};

pub(crate) mod bespoke;
pub(crate) mod chart;

use chart::Chart;

/// Optional ephemeris planet id carrying the lagna longitude
/// (see module docs). Backends that do not support it return
/// `Err`; lagna-seeded systems then return an `Err` requiring an
/// explicit lagna via `graha_dasha_rows_with_lagna` (audit H1 —
/// there is no Moon-longitude substitution).
pub const LAGNA_PLANET_ID: u8 = 9;

/// Python `round(x, ndigits)` (half-to-even) at `digits` decimal
/// places; negative `digits` unsupported by callers here.
///
/// Exact arithmetic implementation matching Python's decimal
/// round-half-even semantics on the binary value of `x` (and therefore
/// the previous `format!("{x:.*}", nd).parse()` path): decompose
/// `x = m * 2^e`, form `m * 5^nd` in `u128`, round the exact quotient
/// `N / 2^s` to an even integer, then divide by the exact power of ten.
/// Callers use `digits` in 0..=8; the table covers 0..=22 (all powers
/// of ten exactly representable in f64 and `5^nd` fitting `u128`
/// alongside a 53-bit mantissa). Values whose scaled magnitude exceeds
/// `2^53` are already coarser than the decimal grid at that float's
/// ulp, so rounding leaves them unchanged, as Python does.
pub(crate) fn py_round(x: f64, digits: i32) -> f64 {
    if !x.is_finite() {
        return x;
    }
    const POW5: [u128; 23] = [
        1,
        5,
        25,
        125,
        625,
        3_125,
        15_625,
        78_125,
        390_625,
        1_953_125,
        9_765_625,
        48_828_125,
        244_140_625,
        1_220_703_125,
        6_103_515_625,
        30_517_578_125,
        152_587_890_625,
        762_939_453_125,
        3_814_697_265_625,
        19_073_486_328_125,
        95_367_431_640_625,
        476_837_158_203_125,
        2_384_185_791_015_625,
    ];
    const POW10: [f64; 23] = [
        1.0,
        1.0e1,
        1.0e2,
        1.0e3,
        1.0e4,
        1.0e5,
        1.0e6,
        1.0e7,
        1.0e8,
        1.0e9,
        1.0e10,
        1.0e11,
        1.0e12,
        1.0e13,
        1.0e14,
        1.0e15,
        1.0e16,
        1.0e17,
        1.0e18,
        1.0e19,
        1.0e20,
        1.0e21,
        1.0e22,
    ];
    let nd = digits.max(0) as usize;
    if nd > 22 {
        return x;
    }
    if x == 0.0 {
        return x;
    }
    let bits = x.to_bits();
    let negative = (bits >> 63) != 0;
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (mantissa, exp) = if exp_bits == 0 {
        (frac as u128, -1074i32)
    } else {
        ((frac | (1u64 << 52)) as u128, exp_bits - 1023 - 52)
    };
    let Some(n) = mantissa.checked_mul(POW5[nd]) else {
        return x;
    };
    if n == 0 {
        return if negative { -0.0 } else { 0.0 };
    }
    let shift = exp + nd as i32;
    let q: u128 = if shift >= 0 {
        if shift >= 128 {
            return x;
        }
        let Some(prod) = n.checked_shl(shift as u32) else {
            return x;
        };
        if prod > (1u128 << 53) {
            return x;
        }
        prod
    } else {
        let s = (-shift) as u32;
        if s >= 128 {
            // n < 2^105, so n / 2^s < 0.5: rounds to signed zero.
            0
        } else {
            let mut q = n >> s;
            let rem = n & ((1u128 << s) - 1);
            let half = 1u128 << (s - 1);
            if rem > half || (rem == half && (q & 1) == 1) {
                q += 1;
            }
            if q > (1u128 << 53) {
                return x;
            }
            q
        }
    };
    let magnitude = (q as f64) / POW10[nd];
    if negative {
        -magnitude
    } else {
        magnitude
    }
}

/// Push one row with string lords and a UT start JD.
pub(crate) fn push_row_str(
    out: &mut Vec<DashaRow>,
    lords: &[String],
    start_jd_ut: f64,
    duration_years: f64,
    tz_hours: f64,
) {
    out.push(DashaRow {
        lords: lords.to_vec(),
        start: jd_ut_to_local_tuple(start_jd_ut, tz_hours),
        duration_years: Some(duration_years),
    });
}

/// Shared call context for every graha system.
pub(crate) struct Ctx<'a, E: Ephemeris> {
    pub(crate) eph: &'a E,
    pub(crate) jd_ut: f64,
    pub(crate) tz: f64,
    pub(crate) depth: u32,
    /// Optional birth-place `(latitude_deg, longitude_deg)` (east
    /// positive) for the place-aware paths (kaala sunrise/sunset,
    /// tithi `one_day_hours`); `None` outside the `_at` dispatcher.
    place: Option<(f64, f64)>,
    lagna_lon: Option<f64>,
    year_mode: DashaYearMode,
    year_days_cache: OnceCell<Result<f64, String>>,
}

impl<'a, E: Ephemeris> Ctx<'a, E> {
    pub(crate) fn new(
        eph: &'a E,
        jd_ut: f64,
        tz: f64,
        depth: u32,
        lagna_lon: Option<f64>,
        place: Option<(f64, f64)>,
        year_mode: DashaYearMode,
    ) -> Result<Self, String> {
        if !(1..=6).contains(&depth) {
            return Err(format!(
                "dhasa_level_index must be in 1..=6 (1=Maha .. 6=Deha), got {depth}"
            ));
        }
        if !jd_ut.is_finite() || !tz.is_finite() {
            return Err(format!(
                "graha_dasha_rows: non-finite jd_ut ({jd_ut}) or tz_hours ({tz})"
            ));
        }
        if let Some((lat, lon)) = place {
            if !lat.is_finite() || !lon.is_finite() {
                return Err(format!("graha_dasha_rows: non-finite place ({lat}, {lon})"));
            }
        }
        let resolved = match lagna_lon {
            Some(lon) if lon.is_finite() => Some(lon.rem_euclid(360.0)),
            Some(lon) => {
                return Err(format!(
                    "graha_dasha_rows: non-finite lagna longitude ({lon})"
                ))
            }
            None => match eph.planet_longitude(jd_ut, LAGNA_PLANET_ID) {
                Ok(lon) if lon.is_finite() => Some(lon.rem_euclid(360.0)),
                _ => None,
            },
        };
        Ok(Ctx {
            eph,
            jd_ut,
            tz,
            depth,
            place,
            lagna_lon: resolved,
            year_mode,
            year_days_cache: OnceCell::new(),
        })
    }

    pub(crate) fn check_depth(&self) -> Result<(), String> {
        if !(1..=6).contains(&self.depth) {
            return Err(format!(
                "dhasa_level_index must be in 1..=6 (1=Maha .. 6=Deha), got {}",
                self.depth
            ));
        }
        Ok(())
    }

    /// Birth-place coordinates, when supplied via the `_at`
    /// dispatcher variants.
    pub(crate) fn place(&self) -> Option<(f64, f64)> {
        self.place
    }

    /// Normalised finite longitude of planet `id` at `jd_ut`.
    pub(crate) fn planet_lon(&self, id: u8) -> Result<f64, String> {
        let lon = self.eph.planet_longitude(self.jd_ut, id)?;
        if !lon.is_finite() {
            return Err(format!(
                "graha_dasha_rows: non-finite longitude {lon} for planet id {id}"
            ));
        }
        Ok(lon.rem_euclid(360.0))
    }

    pub(crate) fn moon_lon(&self) -> Result<f64, String> {
        self.planet_lon(MOON_ID)
    }

    pub(crate) fn sun_lon(&self) -> Result<f64, String> {
        self.planet_lon(SUN_ID)
    }

    /// All nine graha longitudes (Sun..Ketu) at birth.
    pub(crate) fn all_lons(&self) -> Result<[f64; 9], String> {
        let mut out = [0.0f64; 9];
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = self.planet_lon(i as u8)?;
        }
        Ok(out)
    }

    /// Lagna longitude for a lagna-seeded system: the explicit
    /// argument or planet-9 resolution captured at construction,
    /// else an `Err` naming `system`. There is deliberately **no
    /// Moon-longitude fallback** — substituting the Moon silently
    /// produced plausible-but-wrong rows for lagna-seeded systems
    /// (audit H1); callers must pass the lagna explicitly via
    /// `graha_dasha_rows_with_lagna` (or an ephemeris supporting
    /// planet id [`LAGNA_PLANET_ID`]).
    pub(crate) fn lagna_lon_required(&self, system: &str) -> Result<f64, String> {
        match self.lagna_lon {
            Some(lon) => Ok(lon),
            None => Err(format!(
                "{system}: lagna longitude required but unresolved (no explicit lagna argument and ephemeris planet id {LAGNA_PLANET_ID} unsupported); pass it via graha_dasha_rows_with_lagna — the plain dispatcher does not substitute the Moon longitude"
            )),
        }
    }

    /// Chart built with an explicit lagna longitude (see
    /// [`Self::lagna_lon_required`]).
    pub(crate) fn chart_with_lagna(&self, lagna_lon: f64) -> Result<Chart, String> {
        Ok(Chart::new(self.all_lons()?, lagna_lon))
    }

    /// Dasha year in days for the active [`DashaYearMode`]:
    /// `drik.dhasa_year_duration` (`drik.py:4917-4936`) under the
    /// true-sidereal default, or the mode's mean/savana constant.
    /// Cached across the whole row computation.
    pub(crate) fn year_days(&self) -> Result<f64, String> {
        self.year_days_cache
            .get_or_init(|| {
                year_days_at_place(
                    self.eph,
                    self.jd_ut,
                    self.tz,
                    self.place,
                    self.year_mode,
                )
            })
            .clone()
    }

    /// Period-end JD (UT) for the active mode
    /// (`drik._get_dhasa_end_jd`, `drik.py:5186-5260`).
    pub(crate) fn end_jd(&self, start_jd_ut: f64, years: f64) -> Result<f64, String> {
        dasa_end_jd_ut_with_mode(self.eph, start_jd_ut, years, self.year_mode)
    }

    /// Seed-period start JD (UT) for the active mode
    /// (`drik._get_dhasa_start_jd`, `drik.py:5028-5102`).
    pub(crate) fn seed_jd(&self, fraction_elapsed: f64, total_years: f64) -> Result<f64, String> {
        dasa_start_jd_ut_with_mode(
            self.eph,
            self.jd_ut,
            fraction_elapsed,
            total_years,
            self.year_mode,
        )
    }

    pub(crate) fn birth_tuple_local(&self) -> (i64, i64, i64, f64) {
        jd_ut_to_local_tuple(self.jd_ut, self.tz)
    }

    /// `(moon - sun) % 360` and `(moon + sun) % 360` at birth.
    pub(crate) fn elongation_and_sum(&self) -> Result<(f64, f64), String> {
        let moon = self.moon_lon()?;
        let sun = self.sun_lon()?;
        Ok((
            (moon - sun).rem_euclid(360.0),
            (moon + sun).rem_euclid(360.0),
        ))
    }

    /// Longitude speed (deg/day) of planet `id` at birth via the
    /// trait's `planet_longitude_speed_deg_day`: exact Swiss
    /// FLG_SPEED (xx\[3\]) on the Swiss backend, mirroring
    /// `drik._planet_speed_info` (`drik.py:388-410`) which the
    /// Python tithi/yogam speed paths read their daily motions
    /// from (`daily_moon_speed`/`daily_sun_speed`, `drik.py:409-410`);
    /// the trait default central-differences longitudes for
    /// backends without exact speeds (identical for linear-motion
    /// stubs).
    pub(crate) fn planet_speed_deg_day(&self, id: u8) -> Result<f64, String> {
        let speed = self.eph.planet_longitude_speed_deg_day(self.jd_ut, id)?;
        if !speed.is_finite() {
            return Err(format!(
                "graha_dasha_rows: non-finite speed {speed} for planet id {id}"
            ));
        }
        Ok(speed)
    }

    /// Local clock hour (0..24) of sunrise/sunset on the local
    /// calendar date containing `jd_ut_arg`, via the place-aware
    /// solver ([`sun_event_jd_ut`]). Requires `place`.
    pub(crate) fn sun_clock_hour_at(&self, jd_ut_arg: f64, rising: bool) -> Result<f64, String> {
        let (lat, lon) = self
            .place
            .ok_or_else(|| "graha_dasha_rows: sun clock requires place".to_string())?;
        let ev = sun_event_jd_ut(self.eph, jd_ut_arg, lat, lon, self.tz, rising)?;
        Ok(jd_ut_to_local_tuple(ev, self.tz).3)
    }

    /// `day_length + night_length` in hours at birth
    /// (`drik.py:561-576`): `24 + sunrise(tomorrow) - sunrise(today)`
    /// in local clock hours. Without a place, 24.0 (the two terms
    /// still cancel in the tithi fraction whenever the segment
    /// start clock is non-negative — see module docs).
    pub(crate) fn one_day_hours(&self) -> Result<f64, String> {
        match self.place {
            None => Ok(24.0),
            Some(_) => {
                let sr_today = self.sun_clock_hour_at(self.jd_ut, true)?;
                let sr_tmrw = self.sun_clock_hour_at(self.jd_ut + 1.0, true)?;
                Ok(24.0 + sr_tmrw - sr_today)
            }
        }
    }

    /// Birth tithi by the active planet-speed path
    /// (`drik.tithi_using_planet_speed`, `drik.py:684-711`;
    /// `const.use_planet_speed_for_panchangam_end_timings` is
    /// `True`): returns `(tithi_no, start_clock_h, end_clock_h,
    /// fraction_elapsed)` where the fraction is
    /// `1 - utils.get_fraction(start, end, birth_h)` exactly as
    /// the dasha modules compute it. `tithi_no` is
    /// `ceil(elongation/12)` and may be 0 at the exact boundary.
    pub(crate) fn tithi_clock(&self) -> Result<(i64, f64, f64, f64), String> {
        let (elong, _) = self.elongation_and_sum()?;
        let tit_f = (elong / 12.0).ceil();
        let tit = tit_f as i64;
        let degrees_left = tit_f * 12.0 - elong;
        if degrees_left <= 0.0 {
            return Err(
                "tithi: birth exactly on a tithi boundary (Python raises ZeroDivisionError here)"
                    .to_string(),
            );
        }
        let rel_speed = self.planet_speed_deg_day(MOON_ID)? - self.planet_speed_deg_day(SUN_ID)?;
        if rel_speed <= 0.0 {
            return Err(format!(
                "tithi: non-positive Moon-Sun relative speed {rel_speed}"
            ));
        }
        let birth_h = self.birth_tuple_local().3;
        let end = birth_h + degrees_left / rel_speed * self.one_day_hours()?;
        let frac_left = degrees_left / 12.0;
        let start = end - (end - birth_h) / frac_left;
        let fraction_elapsed = 1.0 - get_fraction(start, end, birth_h);
        Ok((tit, start, end, fraction_elapsed))
    }

    /// Birth yoga by the planet-speed path (`drik.yogam`,
    /// `drik.py:983-1010`): `(yoga_no, fraction_elapsed)` with
    /// `yoga_no = ceil((moon+sun)/one_yoga)` and the end clock
    /// extrapolated at `*24` hours (not one_day_hours).
    pub(crate) fn yoga_clock(&self) -> Result<(i64, f64), String> {
        let (_, sum) = self.elongation_and_sum()?;
        let yog_f = (sum / ONE_STAR_DEG).ceil();
        let yog = yog_f as i64;
        let degrees_left = yog_f * ONE_STAR_DEG - sum;
        if degrees_left <= 0.0 {
            return Err(
                "yogam: birth exactly on a yoga boundary (Python raises ZeroDivisionError here)"
                    .to_string(),
            );
        }
        let rel_speed = self.planet_speed_deg_day(MOON_ID)? + self.planet_speed_deg_day(SUN_ID)?;
        if rel_speed <= 0.0 {
            return Err(format!("yogam: non-positive Moon+Sun speed {rel_speed}"));
        }
        let birth_h = self.birth_tuple_local().3;
        let end = birth_h + degrees_left / rel_speed * 24.0;
        let frac_left = degrees_left / ONE_STAR_DEG;
        let start = end - (end - birth_h) / frac_left;
        Ok((yog, 1.0 - get_fraction(start, end, birth_h)))
    }

    /// Birth karana by `drik.karana` (`drik.py:1036-1054`): the
    /// karana is the tithi half split at the *clock* midpoint of
    /// the tithi's start/end clocks; returns
    /// `(karana_no, fraction_elapsed)`.
    pub(crate) fn karana_clock(&self) -> Result<(i64, f64), String> {
        let (tit, start, end, _) = self.tithi_clock()?;
        let birth_h = self.birth_tuple_local().3;
        let mid = 0.5 * (start + end);
        let (k_no, k_start, k_end) = if birth_h > mid {
            (2 * tit, mid, end)
        } else {
            (2 * tit - 1, start, mid)
        };
        Ok((k_no, 1.0 - get_fraction(k_start, k_end, birth_h)))
    }
}

/// `utils.get_fraction(start, end, birth)` (`utils.py:888-895`)
/// verbatim: the remaining-fraction `(end - birth) / tl` clamped
/// above at 1.0 only (no lower clamp), with the negative-start
/// total-length adjustment
/// `int(abs(start)/24 + 1)*24 + end - abs(start)`.
pub(crate) fn get_fraction(start: f64, end: f64, birth: f64) -> f64 {
    let mut tl = end - start;
    if start < 0.0 {
        tl = (start.abs() / 24.0 + 1.0).trunc() * 24.0 + end - start.abs();
    }
    ((end - birth) / tl).min(1.0)
}

// ---------------------------------------------------------------------------
// Sunrise/sunset solver (self-contained; mirrors jyotish-panchanga's
// constants and search discipline WITHOUT depending on that crate —
// jyotish-core is its dependency, so a back-dependency would cycle).
// Oracle: `drik.sunrise/sunset` via `swe.rise_trans` with Hindu-rising
// flags (geometric centre altitude 0.0 deg; see jyotish-panchanga
// module docs for the vector validation).
// ---------------------------------------------------------------------------

/// Obliquity of the ecliptic (deg) — same constant as
/// `jyotish_panchanga::OBLIQUITY_DEG`.
pub(crate) const SUN_OBLIQUITY_DEG: f64 = 23.4392811;

/// GMST (deg, 0..360), Meeus polynomial — identical constants to
/// `jyotish_panchanga::gmst_deg`.
fn gmst_deg(jd_ut: f64) -> f64 {
    let t = (jd_ut - 2451545.0) / 36525.0;
    let g = 280.46061837 + 360.98564736629 * (jd_ut - 2451545.0) + 0.000387933 * t * t
        - t * t * t / 38_710_000.0;
    g.rem_euclid(360.0)
}

/// Lahiri ayanamsa (deg), linear model — identical formula to
/// `jyotish_panchanga::lahiri_ayanamsa_deg`. The trait returns
/// sidereal longitudes; RA/declination need tropical longitudes.
fn lahiri_ayanamsa_deg(jd_ut: f64) -> f64 {
    22.460372 + 1.39133327 * (jd_ut - 2415020.5) / 36525.0
}

/// `(RA, declination)` in degrees for tropical ecliptic longitude
/// `lon_trop_deg` at ecliptic latitude 0.
fn sun_ra_dec_deg(lon_trop_deg: f64) -> (f64, f64) {
    let eps = SUN_OBLIQUITY_DEG.to_radians();
    let lon = lon_trop_deg.to_radians();
    let ra = (eps.cos() * lon.sin())
        .atan2(lon.cos())
        .to_degrees()
        .rem_euclid(360.0);
    let dec = (eps.sin() * lon.sin()).asin().to_degrees();
    (ra, dec)
}

/// Geometric solar altitude (deg) at `jd_ut` for tropical Sun
/// longitude `sun_lon_trop_deg`, observer `(lat_deg, lon_geo_deg)`.
fn sun_altitude_deg(jd_ut: f64, lat_deg: f64, lon_geo_deg: f64, sun_lon_trop_deg: f64) -> f64 {
    let (ra, dec) = sun_ra_dec_deg(sun_lon_trop_deg);
    let lat = lat_deg.to_radians();
    let dec_r = dec.to_radians();
    let h = (gmst_deg(jd_ut) + lon_geo_deg - ra).to_radians();
    let sin_alt = lat.sin() * dec_r.sin() + lat.cos() * dec_r.cos() * h.cos();
    sin_alt.clamp(-1.0, 1.0).asin().to_degrees()
}

/// First zero-crossing of the solar altitude in `[start, end]` in
/// the rising (neg to pos) or setting (pos to neg) direction:
/// 5-minute scan plus bisection to <0.5 s (mirrors
/// jyotish-panchanga's crossing finder).
fn find_alt_crossing<F: Fn(f64) -> Result<f64, String>>(
    alt_fn: &F,
    start: f64,
    end: f64,
    rising: bool,
) -> Result<Option<f64>, String> {
    const STEP_DAYS: f64 = 5.0 / 1440.0;
    const TOL_DAYS: f64 = 0.5 / 86400.0;
    let mut prev_jd = start;
    let mut prev_f = alt_fn(start)?;
    let steps = ((end - start) / STEP_DAYS).ceil() as i64;
    for i in 1..=steps.max(1) {
        let jd = (start + i as f64 * STEP_DAYS).min(end);
        let f = alt_fn(jd)?;
        let crossed = if rising {
            prev_f < 0.0 && f >= 0.0
        } else {
            prev_f > 0.0 && f <= 0.0
        };
        if crossed {
            let (mut lo, mut hi) = (prev_jd, jd);
            for _ in 0..100 {
                if hi - lo < TOL_DAYS {
                    break;
                }
                let mid = 0.5 * (lo + hi);
                let fm = alt_fn(mid)?;
                let mid_is_prev_side = if rising { fm < 0.0 } else { fm > 0.0 };
                if mid_is_prev_side {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Ok(Some(0.5 * (lo + hi)));
        }
        prev_jd = jd;
        prev_f = f;
        if jd >= end {
            break;
        }
    }
    Ok(None)
}

/// Sunrise (`rising`) / sunset UT JD of the local calendar date
/// containing `jd_ut` at `(lat_deg, lon_geo_deg)` with timezone
/// `tz_hours` — the dashas-local mirror of
/// `jyotish_panchanga::sunrise_jd_ut` / `sunset_jd_ut` (geometric
/// altitude 0.0°, Lahiri ayanamsa added to the trait's sidereal
/// Sun longitude). Search: the local day window first, then a
/// ±1-day guard window.
pub(crate) fn sun_event_jd_ut<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    lat_deg: f64,
    lon_geo_deg: f64,
    tz_hours: f64,
    rising: bool,
) -> Result<f64, String> {
    let alt_fn = |jd: f64| -> Result<f64, String> {
        let sun_sid = eph.planet_longitude(jd, SUN_ID)?;
        if !sun_sid.is_finite() {
            return Err("sun_event_jd_ut: non-finite Sun longitude".to_string());
        }
        let ayanamsa = eph
            .ayanamsa_deg(jd)
            .unwrap_or_else(|| lahiri_ayanamsa_deg(jd));
        Ok(sun_altitude_deg(
            jd,
            lat_deg,
            lon_geo_deg,
            sun_sid + ayanamsa,
        ))
    };
    let jd_local = jd_ut + tz_hours / 24.0;
    let day_start_ut = ((jd_local + 0.5).floor() - 0.5) - tz_hours / 24.0;
    // Exact parity tier: PyJHora `drik.sunrise/sunset` calls
    // `swe_rise_trans` with Hindu-rising flags seeded at local
    // midnight UT. Frame-invariant across ayanamsa modes.
    if let Some(result) = eph.rise_set_hindu(day_start_ut, 0, rising, lat_deg, lon_geo_deg, 0.0) {
        match result {
            Ok(Some(jd)) => return Ok(jd),
            Ok(None) => {
                return Err(format!(
                    "no {} found for local day containing JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} (polar day/night)",
                    if rising { "sunrise" } else { "sunset" }
                ));
            }
            Err(e) => return Err(e),
        }
    }
    if let Some(jd) = find_alt_crossing(&alt_fn, day_start_ut, day_start_ut + 1.0, rising)? {
        return Ok(jd);
    }
    if let Some(jd) = find_alt_crossing(&alt_fn, jd_ut - 1.0, jd_ut + 1.0, rising)? {
        return Ok(jd);
    }
    Err(format!(
        "no {} found for local day containing JD(UT) {jd_ut} at lat {lat_deg}, lon {lon_geo_deg} (polar day/night)",
        if rising { "sunrise" } else { "sunset" }
    ))
}

// ---------------------------------------------------------------------------
// Nakshatra-seeded equal-split clones (yogini template)
// ---------------------------------------------------------------------------

/// Years by planet id for a clone cycle (unused ids 0).
fn years_table(pairs: &[(u8, f64)]) -> [f64; 9] {
    let mut t = [0.0f64; 9];
    for &(id, y) in pairs {
        t[id as usize] = y;
    }
    t
}

/// Emission engine for the equal-split nakshatra/tithi/karana
/// clones: seed back-stepped start, MDs cycle `cycles` times,
/// boundaries by solcross period ends, children equal-split and
/// rotated from the parent in cycle order, durations rounded to
/// `depth + round_extra` (Python `round_duration=True` default).
#[allow(clippy::too_many_arguments)]
fn emit_clone<E: Ephemeris>(
    ctx: &Ctx<E>,
    cycle: &[u8],
    years: &[f64; 9],
    cycles: usize,
    round_extra: i32,
    seed_lord: u8,
    fraction_elapsed: f64,
) -> Result<Vec<DashaRow>, String> {
    let seed_years = years[seed_lord as usize];
    let mut cursor = ctx.seed_jd(fraction_elapsed, seed_years)?;
    let seed_pos = cycle
        .iter()
        .position(|&g| g == seed_lord)
        .ok_or_else(|| format!("emit_clone: seed lord {seed_lord} not in cycle"))?;
    let n = cycle.len();
    let mut rows: Vec<DashaRow> = Vec::new();

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        cycle: &[u8],
        years: &[f64; 9],
        round_extra: i32,
        level: u32,
        parent: u8,
        parent_start: f64,
        parent_years: f64,
        prefix: &mut Vec<String>,
        out: &mut Vec<DashaRow>,
    ) -> Result<(), String> {
        let pos = cycle.iter().position(|&g| g == parent).unwrap();
        let n = cycle.len();
        let child_years = parent_years / n as f64;
        let mut cur = parent_start;
        for i in 0..n {
            let child = cycle[(pos + i) % n];
            prefix.push(PLANET_NAMES[child as usize].to_string());
            if level < ctx.depth {
                recurse(
                    ctx,
                    cycle,
                    years,
                    round_extra,
                    level + 1,
                    child,
                    cur,
                    child_years,
                    prefix,
                    out,
                )?;
            } else {
                let _ = years;
                push_row_str(
                    out,
                    prefix,
                    cur,
                    py_round(child_years, ctx.depth as i32 + round_extra),
                    ctx.tz,
                );
            }
            prefix.pop();
            if i + 1 < n {
                cur = ctx.end_jd(cur, child_years)?;
            }
        }
        Ok(())
    }

    let total_mds = cycles * n;
    for md_index in 0..total_mds {
        let lord = cycle[(seed_pos + md_index) % n];
        let md_years = years[lord as usize];
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[PLANET_NAMES[lord as usize].to_string()],
                cursor,
                py_round(md_years, 1 + round_extra),
                ctx.tz,
            );
        } else {
            let mut prefix = vec![PLANET_NAMES[lord as usize].to_string()];
            recurse(
                ctx,
                cycle,
                years,
                round_extra,
                2,
                lord,
                cursor,
                md_years,
                &mut prefix,
                &mut rows,
            )?;
        }
        if md_index + 1 < total_mds {
            cursor = ctx.end_jd(cursor, md_years)?;
        }
    }
    Ok(rows)
}

/// Generated nak→lord mapping (`_get_dhasa_dict`): star
/// `seed_star` (1-based) goes to `seed_lord`, then stars step by
/// `dir` (+1/-1) through the 27 while lords cycle forward.
fn generated_seed_lord(
    cycle: &[u8],
    seed_star: usize,
    seed_lord: u8,
    dir: i32,
    nak_idx: usize,
) -> u8 {
    let nak1 = nak_idx as i64 + 1;
    let i = if dir >= 0 {
        (nak1 - seed_star as i64).rem_euclid(27)
    } else {
        (seed_star as i64 - nak1).rem_euclid(27)
    } as usize;
    let pos = cycle.iter().position(|&g| g == seed_lord).unwrap_or(0);
    cycle[(pos + i) % cycle.len()]
}

/// Moon nakshatra (0-based) and within-nak fraction at birth.
fn moon_nak<E: Ephemeris>(ctx: &Ctx<E>) -> Result<(usize, f64), String> {
    let moon = ctx.moon_lon()?;
    let (nak_idx, _pada) = jyotish_core::nakshatra_pada(moon);
    let rem = moon - nak_idx as f64 * ONE_STAR_DEG;
    Ok((nak_idx, rem / ONE_STAR_DEG))
}

fn clone_from_generated<E: Ephemeris>(
    ctx: &Ctx<E>,
    cycle: &[u8],
    years: &[f64; 9],
    cycles: usize,
    round_extra: i32,
    seed_star: usize,
    seed_lord: u8,
    dir: i32,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    let (nak_idx, frac) = moon_nak(ctx)?;
    let lord = generated_seed_lord(cycle, seed_star, seed_lord, dir, nak_idx);
    Ok((
        None,
        emit_clone(ctx, cycle, years, cycles, round_extra, lord, frac)?,
    ))
}

// --- Yogini explicit star lists (dhasa_adhipathi_dict) ---
const YOGINI_CYCLE: [u8; 8] = [1, 0, 4, 2, 3, 6, 5, 7];
const YOGINI_STARS: [&[usize]; 8] = [
    &[6, 14, 22],     // Moon
    &[7, 15, 23],     // Sun
    &[8, 16, 24],     // Jupiter
    &[1, 9, 17, 25],  // Mars
    &[2, 10, 18, 26], // Mercury
    &[3, 11, 19, 27], // Saturn
    &[4, 12, 20],     // Venus
    &[5, 13, 21],     // Rahu
];

fn yogini_for_nak(nak1: usize) -> u8 {
    for (i, stars) in YOGINI_STARS.iter().enumerate() {
        if stars.contains(&nak1) {
            return YOGINI_CYCLE[i];
        }
    }
    YOGINI_CYCLE[0]
}

/// Yogini dasha (`graha/yogini.py`): explicit star lists, 36-year
/// cycle (1..8 years), the full cycle emitted 3 times
/// (`dhasa_cycles = 3`), equal-split children, durations rounded
/// to `depth` decimals.
pub(crate) fn yogini_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let years = years_table(&[
        (1, 1.0),
        (0, 2.0),
        (4, 3.0),
        (2, 4.0),
        (3, 5.0),
        (6, 6.0),
        (5, 7.0),
        (7, 8.0),
    ]);
    let (nak_idx, frac) = moon_nak(ctx)?;
    // _maha_dhasa(((nak - 1) % 27) + 1) with seed_star=1 is nak1 itself.
    let lord = yogini_for_nak(nak_idx + 1);
    Ok((
        None,
        emit_clone(ctx, &YOGINI_CYCLE, &years, 3, 0, lord, frac)?,
    ))
}

/// Shodasottari (`graha/shodasottari.py`): cycle
/// [Sun,Mars,Jupiter,Saturn,Ketu,Moon,Mercury,Venus], years
/// 11..18, generated mapping seed_star=8 (Pushya), seed lord Sun.
pub(crate) fn shodasottari_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 2, 4, 6, 8, 1, 3, 5];
    let years = years_table(&[
        (0, 11.0),
        (2, 12.0),
        (4, 13.0),
        (6, 14.0),
        (8, 15.0),
        (1, 16.0),
        (3, 17.0),
        (5, 18.0),
    ]);
    clone_from_generated(ctx, &cycle, &years, 1, 0, 8, 0, 1)
}

/// Dwadasottari (`graha/dwadasottari.py`): cycle
/// [Sun,Jupiter,Ketu,Mercury,Rahu,Mars,Saturn,Moon], odd years
/// 7..21, generated mapping seed_star=27, seed lord Sun,
/// count_direction=−1.
pub(crate) fn dwadasottari_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 4, 8, 3, 7, 2, 6, 1];
    let years = years_table(&[
        (0, 7.0),
        (4, 9.0),
        (8, 11.0),
        (3, 13.0),
        (7, 15.0),
        (2, 17.0),
        (6, 19.0),
        (1, 21.0),
    ]);
    clone_from_generated(ctx, &cycle, &years, 1, 0, 27, 0, -1)
}

/// Panchottari (`graha/panchottari.py`): cycle
/// [Sun,Mercury,Saturn,Mars,Venus,Moon,Jupiter], years 12..18,
/// generated mapping seed_star=17, seed lord Sun.
pub(crate) fn panchottari_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 3, 6, 2, 5, 1, 4];
    let years = years_table(&[
        (0, 12.0),
        (3, 13.0),
        (6, 14.0),
        (2, 15.0),
        (5, 16.0),
        (1, 17.0),
        (4, 18.0),
    ]);
    clone_from_generated(ctx, &cycle, &years, 1, 0, 17, 0, 1)
}

/// Satabdika/Sataatbika (`graha/sataatbika.py`): cycle
/// [Sun,Moon,Venus,Mercury,Jupiter,Mars,Saturn], years
/// 5,5,10,10,20,20,30, generated mapping seed_star=27, Sun.
pub(crate) fn sataatbika_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 1, 5, 3, 4, 2, 6];
    let years = years_table(&[
        (0, 5.0),
        (1, 5.0),
        (5, 10.0),
        (3, 10.0),
        (4, 20.0),
        (2, 20.0),
        (6, 30.0),
    ]);
    clone_from_generated(ctx, &cycle, &years, 1, 0, 27, 0, 1)
}

/// Alias under the registry/service name.
pub(crate) fn satabdika_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    sataatbika_rows_impl(ctx)
}

/// Chathuraaseethi Sama (`graha/chathuraaseethi_sama.py`): seven
/// 12-year lords Sun..Saturn, generated mapping seed_star=15, Sun.
pub(crate) fn chathuraaseethi_sama_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 1, 2, 3, 4, 5, 6];
    let years = years_table(&[
        (0, 12.0),
        (1, 12.0),
        (2, 12.0),
        (3, 12.0),
        (4, 12.0),
        (5, 12.0),
        (6, 12.0),
    ]);
    clone_from_generated(ctx, &cycle, &years, 1, 0, 15, 0, 1)
}

/// Dwisatpathi (`graha/dwisatpathi.py`): eight 9-year lords
/// Sun..Rahu, cycle emitted twice (`dhasa_cycles = 2`), generated
/// mapping seed_star=19, Sun.
pub(crate) fn dwisatpathi_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 1, 2, 3, 4, 5, 6, 7];
    let years = years_table(&[
        (0, 9.0),
        (1, 9.0),
        (2, 9.0),
        (3, 9.0),
        (4, 9.0),
        (5, 9.0),
        (6, 9.0),
        (7, 9.0),
    ]);
    clone_from_generated(ctx, &cycle, &years, 2, 0, 19, 0, 1)
}

/// Shastihayani (`graha/shastihayani.py`): block mapping
/// (star counts 3,4,3,4,3,4,3,4 over cycle
/// [Jupiter,Sun,Mars,Moon,Mercury,Venus,Saturn,Rahu] from star 1),
/// years 10,10,10,6,6,6,6,6, cycle emitted twice
/// (`dhasa_cycles=2` parameter default).
pub(crate) fn shastihayani_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [4u8, 0, 2, 1, 3, 5, 6, 7];
    let years = years_table(&[
        (4, 10.0),
        (0, 10.0),
        (2, 10.0),
        (1, 6.0),
        (3, 6.0),
        (5, 6.0),
        (6, 6.0),
        (7, 6.0),
    ]);
    let (nak_idx, frac) = moon_nak(ctx)?;
    let nak1 = nak_idx + 1;
    const COUNTS: [usize; 8] = [3, 4, 3, 4, 3, 4, 3, 4];
    let mut lord = cycle[7];
    let mut acc = 0usize;
    for (i, &c) in COUNTS.iter().enumerate() {
        acc += c;
        if nak1 <= acc {
            lord = cycle[i];
            break;
        }
    }
    Ok((None, emit_clone(ctx, &cycle, &years, 2, 0, lord, frac)?))
}

/// Shattrimsa Sama (`graha/shattrimsa_sama.py`): yogini order and
/// years (1..8), generated mapping seed_star=22, seed lord Moon,
/// cycle emitted 3 times (`dhasa_cycles = 3`).
pub(crate) fn shattrimsa_sama_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let years = years_table(&[
        (1, 1.0),
        (0, 2.0),
        (4, 3.0),
        (2, 4.0),
        (3, 5.0),
        (6, 6.0),
        (5, 7.0),
        (7, 8.0),
    ]);
    clone_from_generated(ctx, &YOGINI_CYCLE, &years, 3, 0, 22, 1, 1)
}

/// Validate a 1-based event index and map it through the verified
/// integer event-seed dispatcher in `jyotish_core::exact_dasha`
/// (kind 0 = tithi, 1 = karana, 2 = yoga). Out-of-range indexes keep
/// the historical `None` behavior of the Python dict lookups.
fn checked_event_seed_lord(kind: u64, index: i64, max_index: i64) -> Option<u8> {
    if (1..=max_index).contains(&index) {
        Some(jyotish_core::exact_dasha::event_seed_lord(kind, index as u64) as u8)
    } else {
        None
    }
}

fn lord_for_tithi(tithi1: i64) -> Option<u8> {
    checked_event_seed_lord(0, tithi1, 30)
}

fn lord_for_karana(karana1: i64) -> Option<u8> {
    checked_event_seed_lord(1, karana1, 60)
}

fn lord_for_yoga(yoga1: i64) -> Option<u8> {
    checked_event_seed_lord(2, yoga1, 27)
}

/// Tithi Yogini (`graha/tithi_yogini.py`): yogini cycle/years
/// seeded by the birth tithi clock fraction (see module docs),
/// cycle emitted 3 times, durations rounded to `depth + 1`.
pub(crate) fn tithi_yogini_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let years = years_table(&[
        (1, 1.0),
        (0, 2.0),
        (4, 3.0),
        (2, 4.0),
        (3, 5.0),
        (6, 6.0),
        (5, 7.0),
        (7, 8.0),
    ]);
    let (tit, _start, _end, frac) = ctx.tithi_clock()?;
    let lord =
        lord_for_tithi(tit).ok_or_else(|| format!("tithi_yogini: no adhipathi for tithi {tit}"))?;
    Ok((
        None,
        emit_clone(ctx, &YOGINI_CYCLE, &years, 3, 1, lord, frac)?,
    ))
}

/// Karana Chathuraaseethi Sama
/// (`graha/karana_chathuraaseethi_sama.py`): seven 12-year lords
/// seeded by the birth karana clock fraction (see module docs;
/// `const.karana_lords` minus the Rahu/Ketu entries), durations
/// rounded to `depth + 1`. Karana 1 has no lord in the truncated
/// Python dict and errors there; mirrored as `Err` here.
pub(crate) fn karana_chathuraaseethi_sama_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let cycle = [0u8, 1, 2, 3, 4, 5, 6];
    let years = years_table(&[
        (0, 12.0),
        (1, 12.0),
        (2, 12.0),
        (3, 12.0),
        (4, 12.0),
        (5, 12.0),
        (6, 12.0),
    ]);
    let (karana_no, frac) = ctx.karana_clock()?;
    let lord = lord_for_karana(karana_no).ok_or_else(|| {
        format!("karana_chathuraaseethi: no adhipathi found for karana_index={karana_no}")
    })?;
    Ok((None, emit_clone(ctx, &cycle, &years, 1, 1, lord, frac)?))
}

// ---------------------------------------------------------------------------
// Proportional segment systems: ashtottari, tithi_ashtottari,
// yoga_vimsottari, tara
// ---------------------------------------------------------------------------

const ASHTOTTARI_CYCLE: [u8; 8] = [0, 1, 2, 3, 6, 4, 7, 5];
const ASHTOTTARI_YEARS_PAIRS: [(u8, f64); 8] = [
    (0, 6.0),
    (1, 15.0),
    (2, 8.0),
    (3, 17.0),
    (6, 10.0),
    (4, 19.0),
    (7, 12.0),
    (5, 21.0),
];
/// `(start_star, end_star)` 1-based inclusive segments, in cycle order.
const ASHTOTTARI_SEGMENTS: [(usize, usize); 8] = [
    (6, 9),
    (10, 12),
    (13, 16),
    (17, 19),
    (20, 22),
    (23, 25),
    (26, 2),
    (3, 5),
];

/// Emission for the ashtottari family (`_children_of` generator):
/// MD starts by sequential solcross ends; children start at
/// `child_offset` steps from the parent in cycle order (0 for
/// ashtottari/yoga, 1 for tithi_ashtottari's default option 3),
/// years `parent * Y(child) / H`, advanced by solcross ends.
/// Depth-1 years are nominal (ashtottari) or JD-diff/true-year
/// (tithi/yoga, `depth1_jd_diff`); emitted durations unrounded.
/// `break_on_parent_end` mirrors the tithi/yoga generators'
/// early-stop when a solcross child end reaches the parent end;
/// ashtottari's generator always yields the full child cycle.
#[allow(clippy::too_many_arguments)]
fn emit_proportional<E: Ephemeris>(
    ctx: &Ctx<E>,
    cycle: &[u8],
    years: &[f64; 9],
    total_span_h: f64,
    child_offset: usize,
    seed_lord: u8,
    fraction_elapsed: f64,
    depth1_jd_diff: bool,
    break_on_parent_end: bool,
) -> Result<Vec<DashaRow>, String> {
    let seed_years = years[seed_lord as usize];
    let seed_start = ctx.seed_jd(fraction_elapsed, seed_years)?;
    let pos = cycle.iter().position(|&g| g == seed_lord).unwrap();
    let n = cycle.len();

    // MD items: (lord, start, end, nominal_years)
    let mut items: Vec<(u8, f64, f64, f64)> = Vec::with_capacity(n);
    let mut cursor = seed_start;
    for i in 0..n {
        let lord = cycle[(pos + i) % n];
        let yrs = years[lord as usize];
        let end = ctx.end_jd(cursor, yrs)?;
        items.push((lord, cursor, end, yrs));
        cursor = end;
    }
    let cycle_end = cursor;
    let year_days = ctx.year_days()?;

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        cycle: &[u8],
        years: &[f64; 9],
        total_span_h: f64,
        child_offset: usize,
        break_on_parent_end: bool,
        level: u32,
        parent: u8,
        parent_start: f64,
        parent_end: f64,
        parent_years: f64,
        prefix: &mut Vec<String>,
        out: &mut Vec<DashaRow>,
    ) -> Result<(), String> {
        let pos = cycle.iter().position(|&g| g == parent).unwrap();
        let n = cycle.len();
        let mut cur = parent_start;
        for idx in 0..n {
            let child = cycle[(pos + child_offset + idx) % n];
            let dur = parent_years * (years[child as usize] / total_span_h);
            let child_end = if idx == n - 1 {
                parent_end
            } else {
                ctx.end_jd(cur, dur)?
            };
            prefix.push(PLANET_NAMES[child as usize].to_string());
            if level < ctx.depth {
                recurse(
                    ctx,
                    cycle,
                    years,
                    total_span_h,
                    child_offset,
                    break_on_parent_end,
                    level + 1,
                    child,
                    cur,
                    child_end,
                    dur,
                    prefix,
                    out,
                )?;
            } else {
                push_row_str(out, prefix, cur, dur, ctx.tz);
            }
            prefix.pop();
            cur = child_end;
            if break_on_parent_end && cur >= parent_end {
                break;
            }
        }
        Ok(())
    }

    let mut rows: Vec<DashaRow> = Vec::new();
    for (i, &(lord, start, end, nominal)) in items.iter().enumerate() {
        let parent_end = if i + 1 < n { items[i + 1].1 } else { cycle_end };
        let parent_years = if depth1_jd_diff {
            (end - start) / year_days
        } else {
            nominal
        };
        let _ = parent_end;
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[PLANET_NAMES[lord as usize].to_string()],
                start,
                parent_years,
                ctx.tz,
            );
        } else {
            let mut prefix = vec![PLANET_NAMES[lord as usize].to_string()];
            recurse(
                ctx,
                cycle,
                years,
                total_span_h,
                child_offset,
                break_on_parent_end,
                2,
                lord,
                start,
                end,
                parent_years,
                &mut prefix,
                &mut rows,
            )?;
        }
    }
    Ok(rows)
}

/// Ashtottari (`graha/ashtottari.py`): nakshatra-segment seed
/// (segment elapsed-degrees fraction), H=108, nominal depth-1
/// years, proportional children from the parent lord, unrounded
/// durations.
pub(crate) fn ashtottari_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let years = years_table(&ASHTOTTARI_YEARS_PAIRS);
    let moon = ctx.moon_lon()?;
    let (nak_idx, _) = jyotish_core::nakshatra_pada(moon);
    let nak1 = nak_idx + 1;
    let mut seed_lord = ASHTOTTARI_CYCLE[0];
    let mut fraction = 0.0f64;
    for (i, &(sb, se)) in ASHTOTTARI_SEGMENTS.iter().enumerate() {
        let start_deg = (sb as f64 - 1.0) * ONE_STAR_DEG;
        let count = if se < sb {
            (se + 27) - sb + 1
        } else {
            se - sb + 1
        };
        let mut nak = nak1;
        let (s, mut e) = (sb, se);
        if e < s {
            e += 27;
            if nak < s {
                nak += 27;
            }
        }
        if s <= nak && nak <= e {
            seed_lord = ASHTOTTARI_CYCLE[i];
            let mut pl = moon;
            if se < sb && pl < start_deg {
                pl += 360.0;
            }
            fraction = (pl - start_deg) / (count as f64 * ONE_STAR_DEG);
            break;
        }
    }
    Ok((
        None,
        emit_proportional(
            ctx,
            &ASHTOTTARI_CYCLE,
            &years,
            108.0,
            0,
            seed_lord,
            fraction,
            false,
            false,
        )?,
    ))
}

/// Tithi Ashtottari (`graha/tithi_ashtottari.py`): tithi-seeded
/// (clock-time fraction, see module docs), H=108, depth-1 years
/// are JD spans over the true sidereal year, children start at
/// the *next* lord (default `antardhasa_option=3`).
pub(crate) fn tithi_ashtottari_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let years = years_table(&ASHTOTTARI_YEARS_PAIRS);
    let (tit, _start, _end, frac) = ctx.tithi_clock()?;
    let lord = lord_for_tithi(tit)
        .ok_or_else(|| format!("tithi_ashtottari: no adhipathi for tithi {tit}"))?;
    Ok((
        None,
        emit_proportional(
            ctx,
            &ASHTOTTARI_CYCLE,
            &years,
            108.0,
            1,
            lord,
            frac,
            true,
            true,
        )?,
    ))
}

/// Yoga Vimshottari (`graha/yoga_vimsottari.py`): Vimshottari
/// lords/years seeded by the birth yoga clock fraction (see
/// module docs), H=120, JD-diff depth-1 years; returns the
/// Python `(balance, rows)` shape — balance repr is the
/// `panchanga_date_diff` triple `(years, months, days)` from
/// birth to the second MD start, Python-tuple formatted.
pub(crate) fn yoga_vimsottari_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let (yog, frac) = ctx.yoga_clock()?;
    let seed_lord =
        lord_for_yoga(yog).ok_or_else(|| format!("yoga_vimsottari: no adhipathi for yoga {yog}"))?;
    let years = super::vimshottari_years_by_planet_id();
    let adhipati = super::vimshottari_adhipati_ids();
    let rows = emit_proportional(
        ctx,
        &adhipati,
        &years,
        120.0,
        0,
        seed_lord,
        frac,
        true,
        true,
    )?;
    // Balance: panchanga_date_diff(birth_date, second_md_start).
    // rows[1] is the second MD start when depth == 1; for deeper
    // depths the second MD's first child row starts at the MD start.
    let balance_repr = if rows.len() > 1 {
        let birth = ctx.birth_tuple_local();
        // Find the second MD start: at depth d, MD boundaries are
        // the starts of rows whose lord-tuple length is 1, or the
        // start of the first row of the second MD group.
        let second_start = {
            let mut found = rows[0].start;
            let first_md_lord = rows[0].lords[0].clone();
            for r in &rows[1..] {
                if r.lords[0] != first_md_lord {
                    found = r.start;
                    break;
                }
            }
            found
        };
        let ymd = super::panchanga_date_diff(
            (birth.0, birth.1, birth.2),
            (second_start.0, second_start.1, second_start.2),
        );
        Some(format!("({}, {}, {})", ymd.0, ymd.1, ymd.2))
    } else {
        None
    };
    Ok((balance_repr, rows))
}

/// Tara (`graha/tara.py`, default Sanjay Rath method): cycle
/// [Venus,Moon,Ketu,Saturn,Jupiter,Mercury,Rahu,Mars,Sun] with
/// Vimshottari years; seed is the strongest planet among the
/// kendra occupants of the lagna (houses sorted by occupant count
/// descending, lagna token removed, folded with
/// `stronger_planet_from_planet_positions`); Moon-nak fraction
/// seed start; proportional children (`Y/120`) with the last
/// child ending at the parent end; durations rounded to
/// `depth + 1`.
pub(crate) fn tara_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let chart = ctx.chart_with_lagna(ctx.lagna_lon_required("tara")?)?;
    let cycle = [5u8, 1, 8, 6, 4, 3, 7, 2, 0];
    let years = years_table(&[
        (5, 20.0),
        (1, 10.0),
        (8, 7.0),
        (6, 19.0),
        (4, 16.0),
        (3, 17.0),
        (7, 18.0),
        (2, 7.0),
        (0, 6.0),
    ]);
    let total_years: f64 = cycle.iter().map(|&g| years[g as usize]).sum();

    // ds: kendra occupants from lagna, houses with more planets first.
    let asc = chart.lagna_sign();
    let mut house_lists: Vec<Vec<u8>> = Vec::new();
    for &h in &[0usize, 3, 6, 9] {
        let sign = (h + asc) % 12;
        let occ = chart.planets_in_sign(sign, true);
        if !occ.is_empty() {
            house_lists.push(occ);
        }
    }
    // Python: sorted(..., key=len, reverse=True) — stable descending.
    house_lists.sort_by(|a, b| b.len().cmp(&a.len()));
    let mut ds: Vec<u8> = house_lists.into_iter().flatten().collect();
    if let Some(pos) = ds.iter().position(|&p| p == 9) {
        ds.remove(pos);
    }
    if ds.is_empty() {
        return Ok((None, Vec::new()));
    }
    let mut seed_lord = ds[0];
    for &p in &ds[1..] {
        seed_lord = chart.stronger_planet(p, seed_lord);
    }

    let (_nak_idx, frac) = moon_nak(ctx)?;
    let seed_years = years[seed_lord as usize];
    let mut cursor = ctx.seed_jd(frac, seed_years)?;
    let pos = cycle.iter().position(|&g| g == seed_lord).unwrap();
    let n = cycle.len();
    let mut rows: Vec<DashaRow> = Vec::new();

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        chart: &Chart,
        cycle: &[u8],
        years: &[f64; 9],
        total_years: f64,
        level: u32,
        parent_start: f64,
        parent_end: f64,
        parent_years: f64,
        prefix: &mut Vec<String>,
        out: &mut Vec<DashaRow>,
    ) -> Result<(), String> {
        let _ = chart;
        let parent: u8 = PLANET_NAMES
            .iter()
            .position(|&name| name == prefix.last().cloned().unwrap_or_default())
            .unwrap_or(0) as u8;
        let pos = cycle.iter().position(|&g| g == parent).unwrap_or(0);
        let n = cycle.len();
        let mut cur = parent_start;
        for idx in 0..n {
            let child = cycle[(pos + idx) % n];
            let child_years = parent_years * (years[child as usize] / total_years);
            let child_end = if idx == n - 1 {
                parent_end
            } else {
                ctx.end_jd(cur, child_years)?
            };
            prefix.push(PLANET_NAMES[child as usize].to_string());
            if level < ctx.depth {
                recurse(
                    ctx,
                    chart,
                    cycle,
                    years,
                    total_years,
                    level + 1,
                    cur,
                    child_end,
                    child_years,
                    prefix,
                    out,
                )?;
            } else {
                push_row_str(
                    out,
                    prefix,
                    cur,
                    py_round(child_years, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
            }
            prefix.pop();
            cur = child_end;
            if cur >= parent_end {
                break;
            }
        }
        Ok(())
    }

    for i in 0..n {
        let lord = cycle[(pos + i) % n];
        let maha_years = years[lord as usize];
        let maha_end = ctx.end_jd(cursor, maha_years)?;
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[PLANET_NAMES[lord as usize].to_string()],
                cursor,
                py_round(maha_years, (ctx.depth + 1) as i32),
                ctx.tz,
            );
        } else {
            let mut prefix = vec![PLANET_NAMES[lord as usize].to_string()];
            recurse(
                ctx,
                &chart,
                &cycle,
                &years,
                total_years,
                2,
                cursor,
                maha_end,
                maha_years,
                &mut prefix,
                &mut rows,
            )?;
        }
        cursor = maha_end;
    }
    Ok((None, rows))
}

// ---------------------------------------------------------------------------
// Saptharishi & Panchasvara (fixed-advance, non-planet lords)
// ---------------------------------------------------------------------------

/// Saptharishi lord rendering, mirroring the service pivot's
/// `_map_lord_token` (`app/service.py:466-473`) for this system's
/// integer tokens: 0..=8 map through `PLANETS`, >=9 stay numeric.
fn saptharishi_lord_string(token: usize) -> String {
    if token <= 8 {
        PLANET_NAMES[token].to_string()
    } else {
        token.to_string()
    }
}

/// Saptharishi Nakshathra (`graha/saptharishi_nakshathra.py`):
/// 10 nakshatra-token lords descending from the seed nakshatra
/// (lagna required - see module docs), 10 years
/// each, equal-split children descending from each parent,
/// advancing `years * year_duration` from birth; durations
/// rounded to `depth + 1`. Rendering follows the service pivot:
/// tokens 0..=8 as planet names, >=9 numeric (see
/// [`saptharishi_lord_string`]).
pub(crate) fn saptharishi_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let year_days = ctx.year_days()?;
    let seed_lon = ctx.lagna_lon_required("saptharishi_nakshathra")?;
    let (nak_idx, _) = jyotish_core::nakshatra_pada(seed_lon);
    let progression: Vec<usize> = (0..10).map(|i| (nak_idx + 27 - i) % 27).collect();

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        level: u32,
        parent_token: usize,
        parent_start: f64,
        parent_years: f64,
        prefix: &mut Vec<usize>,
        year_days: f64,
        out: &mut Vec<DashaRow>,
    ) {
        let children: Vec<usize> = (0..10).map(|i| (parent_token + 27 - i) % 27).collect();
        let child_dur = parent_years / children.len() as f64;
        let mut cur = parent_start;
        for child in children {
            prefix.push(child);
            if level < ctx.depth {
                recurse(
                    ctx,
                    level + 1,
                    child,
                    cur,
                    child_dur,
                    prefix,
                    year_days,
                    out,
                );
            } else {
                let lords: Vec<String> =
                    prefix.iter().map(|&v| saptharishi_lord_string(v)).collect();
                push_row_str(
                    out,
                    &lords,
                    cur,
                    py_round(child_dur, (ctx.depth + 1) as i32),
                    ctx.tz,
                );
            }
            cur += child_dur * year_days;
            prefix.pop();
        }
    }

    let mut rows: Vec<DashaRow> = Vec::new();
    let mut start_jd = ctx.jd_ut;
    for &lord in &progression {
        let maha_dur = 10.0_f64;
        if ctx.depth == 1 {
            push_row_str(
                &mut rows,
                &[saptharishi_lord_string(lord)],
                start_jd,
                py_round(maha_dur, 2),
                ctx.tz,
            );
        } else {
            let mut prefix = vec![lord];
            recurse(
                ctx,
                2,
                lord,
                start_jd,
                maha_dur,
                &mut prefix,
                year_days,
                &mut rows,
            );
        }
        start_jd += maha_dur * year_days;
    }
    Ok((None, rows))
}

/// Panchasvara element names by svara id 0..4
/// (`SVARAS = {0:('A','aakaasha'), 1:('I','agni'), 2:('U','prithvi'),
/// 3:('E','vaayu'), 4:('O','jala')}`).
const PANCHASVARA_NAMES: [&str; 5] = ["aakaasha", "agni", "prithvi", "vaayu", "jala"];

fn panchasvara_svara_id(idx28: usize) -> usize {
    match idx28 {
        0 | 2 | 4 | 7 | 9 | 11 | 13 | 15 => 0,
        1 | 3 | 5 | 8 | 10 | 12 | 14 | 16 => 1,
        17..=23 => 2,
        24..=27 => 3,
        _ => 4,
    }
}

/// Panchasvara (`dhasa/panchasvara.py`): 28-nakshatra (incl.
/// Abhijit) svara order from the Moon longitude by 360/28,
/// five 12-year svaras starting at birth with the first scaled
/// by the remaining fraction of the 28-nakshatra, two cycles;
/// children follow the same birth order at every level with
/// proportional `12/60` durations; durations rounded to `depth`
/// decimals.
pub(crate) fn panchasvara_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let year_days = ctx.year_days()?;
    let moon = ctx.moon_lon()?;
    let nak_val = moon / (360.0 / 28.0);
    let nak_index = nak_val.floor() as usize;
    let start_svara = panchasvara_svara_id(nak_index);
    let order: Vec<usize> = (0..5).map(|i| (start_svara + i) % 5).collect();
    let balance_factor = 1.0 - (nak_val - nak_index as f64);

    // Recursion (balance_factor applied to the first MD of cycle 1).
    fn rec<E: Ephemeris>(
        ctx: &Ctx<E>,
        order: &[usize],
        balance_factor: f64,
        level: u32,
        parent_duration: f64,
        prefix: &mut Vec<String>,
        is_first_maha: bool,
        year_days: f64,
        tracker: &mut f64,
        out: &mut Vec<DashaRow>,
    ) {
        for (i, &s_id) in order.iter().enumerate() {
            let duration = if level == 1 {
                let mut d = 12.0_f64;
                if is_first_maha && i == 0 {
                    d *= balance_factor;
                }
                d
            } else {
                parent_duration * (12.0 / 60.0)
            };
            prefix.push(PANCHASVARA_NAMES[s_id].to_string());
            if level == ctx.depth {
                push_row_str(
                    out,
                    prefix,
                    *tracker,
                    py_round(duration, ctx.depth as i32),
                    ctx.tz,
                );
                *tracker += duration * year_days;
            } else {
                rec(
                    ctx,
                    order,
                    balance_factor,
                    level + 1,
                    duration,
                    prefix,
                    false,
                    year_days,
                    tracker,
                    out,
                );
            }
            prefix.pop();
        }
    }

    let mut rows: Vec<DashaRow> = Vec::new();
    let mut tracker = ctx.jd_ut;
    for cycle in 0..2 {
        let mut prefix: Vec<String> = Vec::new();
        rec(
            ctx,
            &order,
            balance_factor,
            1,
            0.0,
            &mut prefix,
            cycle == 0,
            year_days,
            &mut tracker,
            &mut rows,
        );
    }
    Ok((None, rows))
}

// ---------------------------------------------------------------------------
// Ashtakavarga dasha (graha/ashtaka_varga.py)
// ---------------------------------------------------------------------------

/// Proportional duration splitter with sum conservation
/// (`_split_durations_by_weights`, `ashtaka_varga.py:272-296`):
/// weights clamped at 0, equal split when the total is
/// non-positive, floating drift folded into the last child.
fn av_split_durations(parent_duration: f64, order: &[u8], weights: &[f64; 7]) -> Vec<f64> {
    let total_w: f64 = order.iter().map(|&c| weights[c as usize].max(0.0)).sum();
    let mut raw: Vec<f64> = if total_w <= 0.0 {
        vec![parent_duration / order.len() as f64; order.len()]
    } else {
        order
            .iter()
            .map(|&c| (weights[c as usize].max(0.0) / total_w) * parent_duration)
            .collect()
    };
    if !raw.is_empty() {
        let drift = parent_duration - raw.iter().sum::<f64>();
        let last = raw.len() - 1;
        raw[last] += drift;
    }
    raw
}

/// Ashtakavarga dasha rows (ctx form). Port of
/// `ashtaka_varga.get_ashtaka_varga_dhasa_bhukthi` with the Python
/// defaults (`dhasa_method=BAV_PLANET`, `start_rule=MAX_STRENGTH`,
/// `sequence_rule=STRENGTH_ORDER`, `round_duration=True`):
/// carriers are Sun..Saturn weighted by their BAV bindu totals
/// (`jyotish_chart::get_ashtaka_varga` over the chart built from
/// trait longitudes Sun..Ketu plus the lagna token), ordered by
/// descending weight (ties: smaller carrier first, Python's
/// `(weight, -carrier)` reverse sort) and rotated to the
/// max-strength carrier. The 120-year lifespan is split
/// proportionally by carrier weights at the top level and
/// recursively (same global order at every level, zero-weight
/// carriers skipped) via [`av_split_durations`]; starts advance
/// from birth by `duration * year_length_days` with
/// `year_length_days = drik.dhasa_year_duration(...)` under the
/// default true-sidereal resolution — **fixed-year advancement,
/// no solcross boundaries and no seed back-stepping**, exactly as
/// the Python module (`ashtaka_varga.py:333-387`). Emitted
/// durations are rounded to `depth` decimals
/// (`round(val, dhasa_level_index)`); tracker advance uses the
/// unrounded durations. The lagna sign comes from the context's
/// resolved lagna longitude (`Ctx::lagna_lon_required`).
pub(crate) fn ashtakavarga_rows_impl<E: Ephemeris>(
    ctx: &Ctx<E>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    ctx.check_depth()?;
    let year_days = ctx.year_days()?;

    // Planet positions (graha_id, sign): Sun..Ketu (0..8) from the
    // trait, lagna token 9 — mirrors the Python divisional chart
    // truncated at Ketu (`ashtaka_varga.py:176-184`).
    let mut positions: Vec<(u8, usize)> = Vec::with_capacity(10);
    for id in 0..=8u8 {
        let lon = ctx.planet_lon(id)?;
        positions.push((id, ((lon / 30.0).floor() as usize) % 12));
    }
    let lagna_lon = ctx.lagna_lon_required("ashtakavarga_dasha")?;
    positions.push((9, ((lagna_lon / 30.0).floor() as usize) % 12));

    let house_list = jyotish_chart::house_list_from_positions(&positions);
    let (bav, _sav) = jyotish_chart::get_ashtaka_varga(&house_list);

    let carriers: [u8; 7] = [0, 1, 2, 3, 4, 5, 6];
    let weights: [f64; 7] = core::array::from_fn(|p| {
        bav.get(p)
            .map(|row| row.iter().sum::<i64>() as f64)
            .unwrap_or(0.0)
    });

    // STRENGTH_ORDER (`ashtaka_varga.py:210-215`): descending
    // weight, ties by ascending carrier id.
    let mut order: Vec<u8> = carriers.to_vec();
    order.sort_by(|&a, &b| {
        weights[b as usize]
            .partial_cmp(&weights[a as usize])
            .unwrap_or(core::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    // MAX_STRENGTH start (`ashtaka_varga.py:233-234,263-267`):
    // rotate so the max-(weight, -carrier) carrier leads (a no-op
    // under strength order, kept faithful to the module).
    let mut start_item = order[0];
    for &c in &order[1..] {
        let (w_best, w_cand) = (weights[start_item as usize], weights[c as usize]);
        if w_cand > w_best || (w_cand == w_best && c < start_item) {
            start_item = c;
        }
    }
    if let Some(idx) = order.iter().position(|&c| c == start_item) {
        order.rotate_left(idx);
    }

    fn recurse<E: Ephemeris>(
        ctx: &Ctx<E>,
        order: &[u8],
        weights: &[f64; 7],
        level: u32,
        parent_duration: f64,
        prefix: &mut Vec<u8>,
        year_days: f64,
        tracker: &mut f64,
        out: &mut Vec<DashaRow>,
    ) {
        let child_durs = av_split_durations(parent_duration, order, weights);
        for (&c, &dur) in order.iter().zip(child_durs.iter()) {
            if dur <= 0.0 {
                continue;
            }
            prefix.push(c);
            if level == ctx.depth {
                let lords: Vec<String> = prefix
                    .iter()
                    .map(|&x| PLANET_NAMES[x as usize].to_string())
                    .collect();
                push_row_str(
                    out,
                    &lords,
                    *tracker,
                    py_round(dur, ctx.depth as i32),
                    ctx.tz,
                );
                *tracker += dur * year_days;
            } else {
                recurse(
                    ctx,
                    order,
                    weights,
                    level + 1,
                    dur,
                    prefix,
                    year_days,
                    tracker,
                    out,
                );
            }
            prefix.pop();
        }
    }

    let mut rows: Vec<DashaRow> = Vec::new();
    let mut tracker = ctx.jd_ut;
    let mut prefix: Vec<u8> = Vec::new();
    recurse(
        ctx,
        &order,
        &weights,
        1,
        120.0,
        &mut prefix,
        year_days,
        &mut tracker,
        &mut rows,
    );
    Ok((None, rows))
}

/// Ashtakavarga dasha rows at `depth` (1=Maha .. 6=Deha), porting
/// `ashtaka_varga.get_ashtaka_varga_dhasa_bhukthi` with its
/// defaults (BAV_PLANET carriers/weights, MAX_STRENGTH start,
/// STRENGTH_ORDER sequence). `lagna_deg` is the sidereal lagna
/// longitude in degrees (the `'L'` token placement for the BAV
/// house list); planet longitudes Sun..Ketu come from the trait.
/// See `ashtakavarga_rows_impl` for the full algorithm.
pub fn ashtakavarga_dasha_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    depth: u32,
) -> Result<Vec<DashaRow>, String> {
    ashtakavarga_dasha_rows_with_year(
        eph,
        jd_ut,
        tz_hours,
        lagna_deg,
        depth,
        DashaYearMode::Sidereal,
    )
}

/// [`ashtakavarga_dasha_rows`] with an explicit [`DashaYearMode`].
pub fn ashtakavarga_dasha_rows_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
    depth: u32,
    year_mode: DashaYearMode,
) -> Result<Vec<DashaRow>, String> {
    let ctx = Ctx::new(
        eph,
        jd_ut,
        tz_hours,
        depth,
        Some(lagna_deg),
        None,
        year_mode,
    )?;
    Ok(ashtakavarga_rows_impl(&ctx)?.1)
}

// ---------------------------------------------------------------------------
// Applicability conditions (graha/applicability.py) — advisory data
// only; never gates dasha computation (see module docs).
// ---------------------------------------------------------------------------

/// One system's applicability verdict, mirroring the Python
/// `applicability_check` append-list semantics
/// (`applicability.py:26-50`): Python returns the *names* of the
/// applicable systems only; this struct keeps each conditional
/// system's verdict and its documented condition so callers can
/// render the same list (`applicable == true` entries, in order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashaApplicability {
    /// System name verbatim from `applicability.py`'s append calls
    /// (`'ashtottari'`, `'chaturaaseeti_sama'`, `'dwadasottari'`,
    /// `'dwisatpathi'`, `'panchottari'`, `'satabdika'`,
    /// `'shashtisama'` — note Python's spellings differ from some
    /// dispatcher aliases) or from `_conditional_dhasas`
    /// (`'shattrimsa_sama'`, `'shodasottari'`).
    pub system: &'static str,
    /// Whether the condition holds for this chart. Always `false`
    /// for the two TODO systems Python never checks
    /// (`applicability.py:47-49`).
    pub applicable: bool,
    /// The condition as documented in the Python module.
    pub condition: &'static str,
}

/// Applicability verdicts for the nine conditional graha dashas
/// (`applicability.py:24-25` `_conditional_dhasas`), in Python's
/// check order. Port of `applicability.applicability_check`
/// (`applicability.py:26-50`) with its defaults:
/// `divisional_chart_factor=1` (D1 positions for ashtottari /
/// chathuraaseethi_sama / dwisatpathi / shastihayani checks),
/// D9 for dwadasottari + satabdika, D12 for panchottari. Each
/// per-system rule mirrors its module's `applicability_check`:
/// ashtottari (`ashtottari.py:118-127`, Rahu in trine/quadrant of
/// the lagna lord's house, not in lagna), chaturaaseeti_sama
/// (`chathuraaseethi_sama.py:48-58`, 10th lord in 10th),
/// dwadasottari (`dwadasottari.py:57-60`, lagna in Taurus/Libra
/// navamsa), dwisatpathi (`dwisatpathi.py:47-60`, lagna lord in
/// 7th or 7th lord in lagna), panchottari (`panchottari.py:51-53`,
/// lagna in Cancer dwadasamsa), satabdika (`sataatbika.py:53-63`,
/// lagna same sign in rasi and navamsa), shashtisama
/// (`shastihayani.py:66-68`, Sun in lagna sign). House-owner
/// resolution (incl. Scorpio/Aquarius stronger-lord rule) reuses
/// `Chart::house_owner`. Shattrimsa Sama and Shodasottari have no
/// Python check (TODO, `applicability.py:47-49`) and always
/// report `applicable == false` with their documented conditions.
///
/// Advisory only: **not** consulted by any dasha computation in
/// this crate (the hosted service likewise never calls it — no
/// `applicability` reference exists in `app/service.py`).
///
/// `lagna_deg` is the sidereal lagna longitude (Python computes
/// it from place internally); `tz_hours` is accepted for
/// signature symmetry with the dispatcher and validated finite
/// (unused: no sunrise computation is involved, so there is no
/// polar-input failure mode — non-finite inputs and ephemeris
/// failure are the `Err` paths). Planet signs come from the
/// trait at `jd_ut` (Sun..Ketu, incl. Rahu for ashtottari).
pub fn applicable_systems<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    lagna_deg: f64,
) -> Result<Vec<DashaApplicability>, String> {
    if !jd_ut.is_finite() || !tz_hours.is_finite() || !lagna_deg.is_finite() {
        return Err(format!(
            "applicable_systems: non-finite jd_ut ({jd_ut}), tz_hours ({tz_hours}) or lagna_deg ({lagna_deg})"
        ));
    }
    let _ = tz_hours; // see docs: validated, otherwise unused
    let mut lons = [0.0f64; 9];
    for (i, slot) in lons.iter_mut().enumerate() {
        let lon = eph.planet_longitude(jd_ut, i as u8)?;
        if !lon.is_finite() {
            return Err(format!(
                "applicable_systems: non-finite longitude {lon} for planet id {i}"
            ));
        }
        *slot = lon.rem_euclid(360.0);
    }
    let lagna_lon = lagna_deg.rem_euclid(360.0);
    let chart = Chart::new(lons, lagna_lon);
    let sign = |p: u8| chart.sign_of(p);
    let asc = chart.lagna_sign();
    let navamsa_lagna = jyotish_core::varga_sign(lagna_lon, 9).0 as usize;
    let dwadasamsa_lagna = jyotish_core::varga_sign(lagna_lon, 12).0 as usize;

    // ashtottari (ashtottari.py:118-127)
    let lagna_lord = chart.house_owner(asc);
    let house_of_lagna_lord = sign(lagna_lord);
    let rahu_house = sign(7);
    let trines = [
        house_of_lagna_lord,
        (house_of_lagna_lord + 4) % 12,
        (house_of_lagna_lord + 8) % 12,
    ];
    let quadrants = chart::kendra_signs(house_of_lagna_lord);
    let ashtottari_ok =
        (trines.contains(&rahu_house) || quadrants.contains(&rahu_house)) && rahu_house != asc;

    // chathuraaseethi_sama (chathuraaseethi_sama.py:48-58)
    let tenth_house = (asc + 9) % 12;
    let tenth_lord = chart.house_owner(tenth_house);
    let chathuraaseethi_ok = sign(tenth_lord) == tenth_house;

    // dwadasottari (dwadasottari.py:57-60)
    let dwadasottari_ok = navamsa_lagna == 1 || navamsa_lagna == 6;

    // dwisatpathi (dwisatpathi.py:47-60)
    let seventh_house = (asc + 6) % 12;
    let seventh_lord = chart.house_owner(seventh_house);
    let dwisatpathi_ok = sign(seventh_lord) == asc || sign(lagna_lord) == seventh_house;

    // panchottari (panchottari.py:51-53)
    let panchottari_ok = dwadasamsa_lagna == 3;

    // sataatbika / satabdika (sataatbika.py:53-63)
    let satabdika_ok = asc == navamsa_lagna;

    // shastihayani / shashtisama (shastihayani.py:66-68)
    let shashtisama_ok = asc == sign(0);

    Ok(vec![
        DashaApplicability {
            system: "ashtottari",
            applicable: ashtottari_ok,
            condition: "Rahu in a trine or quadrant of the lagna lord's house, and not in the lagna",
        },
        DashaApplicability {
            system: "chaturaaseeti_sama",
            applicable: chathuraaseethi_ok,
            condition: "10th lord in the 10th house",
        },
        DashaApplicability {
            system: "dwadasottari",
            applicable: dwadasottari_ok,
            condition: "Lagna in Taurus or Libra navamsa",
        },
        DashaApplicability {
            system: "dwisatpathi",
            applicable: dwisatpathi_ok,
            condition: "Lagna lord in 7th, or 7th lord in lagna",
        },
        DashaApplicability {
            system: "panchottari",
            applicable: panchottari_ok,
            condition: "Lagna in Cancer dwadasamsa",
        },
        DashaApplicability {
            system: "satabdika",
            applicable: satabdika_ok,
            condition: "Lagna in the same sign in rasi and navamsa",
        },
        DashaApplicability {
            system: "shashtisama",
            applicable: shashtisama_ok,
            condition: "Sun in the lagna sign",
        },
        DashaApplicability {
            system: "shattrimsa_sama",
            applicable: false,
            condition: "TODO in Python (applicability.py:47-49): lagna in deva hora with Sun in the visible half from lagna, or lagna in pitri hora in the visible half from Sun (shattrimsa_sama.py:34-40) — no check implemented",
        },
        DashaApplicability {
            system: "shodasottari",
            applicable: false,
            condition: "TODO in Python (applicability.py:47-49): lagna in Sun's hora in Sukla paksha or lagna in Moon's hora in Krishna paksha (shodasottari.py:34) — no check implemented",
        },
    ])
}

// ---------------------------------------------------------------------------
// Dispatcher
// ---------------------------------------------------------------------------

fn normalize_system(system: &str) -> String {
    system
        .to_lowercase()
        .chars()
        .filter(|c| *c != '_' && *c != ' ' && *c != '-')
        .collect()
}

/// Graha dasha rows for `system` (normalised like the service's
/// `_norm_system`: case-folded, `_`/` `/`-` removed). Mirrors
/// `app/service.py`'s `_generic_graha_dasha` + `GRAHA_DASHAS`
/// dispatch over the graha systems, returning
/// `(balance_raw_repr, flat rows at `depth`)`. Unknown systems
/// return `Err`.
///
/// **Lagna requirement:** saptharishi, tara, moola, karaka,
/// buddhi_gathi, naisargika, aayu and ashtakavarga_dasha are
/// lagna-seeded. Via this plain dispatcher they resolve the
/// lagna from planet id [`LAGNA_PLANET_ID`] on the ephemeris if
/// supported; otherwise they return `Err` naming the system —
/// there is no Moon-longitude substitution. Pass the lagna
/// explicitly via [`graha_dasha_rows_with_lagna`] (preferred;
/// for ashtakavarga see also [`ashtakavarga_dasha_rows`]). All
/// other systems work through this dispatcher unchanged.
pub fn graha_dasha_rows<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    depth: u32,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_with_year(eph, jd_ut, tz_hours, system, depth, DashaYearMode::Sidereal)
}

/// [`graha_dasha_rows`] with an explicit [`DashaYearMode`]. This is the
/// profile-aware entry point: pass the mode resolved from the request's
/// `dasha_year` string (see [`DashaYearMode::from_service_str`]).
pub fn graha_dasha_rows_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    depth: u32,
    year_mode: DashaYearMode,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at_with_lagna_and_year(
        eph, jd_ut, tz_hours, None, system, depth, None, year_mode,
    )
}

/// [`graha_dasha_rows`] with an explicit lagna longitude
/// (degrees, sidereal) for the lagna-seeded systems; `None`
/// falls back to planet id [`LAGNA_PLANET_ID`] on the ephemeris,
/// and lagna-seeded systems then return `Err` (no Moon
/// substitution — see module docs).
pub fn graha_dasha_rows_with_lagna<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    depth: u32,
    lagna_lon_deg: Option<f64>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_with_lagna_and_year(
        eph,
        jd_ut,
        tz_hours,
        system,
        depth,
        lagna_lon_deg,
        DashaYearMode::Sidereal,
    )
}

/// [`graha_dasha_rows_with_year`] with an explicit lagna longitude.
pub fn graha_dasha_rows_with_lagna_and_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    depth: u32,
    lagna_lon_deg: Option<f64>,
    year_mode: DashaYearMode,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at_with_lagna_and_year(
        eph,
        jd_ut,
        tz_hours,
        None,
        system,
        depth,
        lagna_lon_deg,
        year_mode,
    )
}

/// [`graha_dasha_rows`] with an optional birth place
/// `(latitude_deg, longitude_deg)` for the place-aware paths
/// (kaala sunrise/sunset fractions; tithi `one_day_hours`).
/// `place = None` keeps the documented equinox/24h fallbacks.
pub fn graha_dasha_rows_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    system: &str,
    depth: u32,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at_with_year(
        eph,
        jd_ut,
        tz_hours,
        place,
        system,
        depth,
        DashaYearMode::Sidereal,
    )
}

/// [`graha_dasha_rows_at`] with an explicit [`DashaYearMode`].
pub fn graha_dasha_rows_at_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    system: &str,
    depth: u32,
    year_mode: DashaYearMode,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at_with_lagna_and_year(
        eph, jd_ut, tz_hours, place, system, depth, None, year_mode,
    )
}

/// Full dispatcher: [`graha_dasha_rows`] plus optional place and
/// optional explicit lagna longitude.
pub fn graha_dasha_rows_at_with_lagna<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    system: &str,
    depth: u32,
    lagna_lon_deg: Option<f64>,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at_with_lagna_and_year(
        eph,
        jd_ut,
        tz_hours,
        place,
        system,
        depth,
        lagna_lon_deg,
        DashaYearMode::Sidereal,
    )
}

/// Full profile-aware dispatcher: place, lagna and dasha-year mode.
#[allow(clippy::too_many_arguments)]
pub fn graha_dasha_rows_at_with_lagna_and_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: Option<(f64, f64)>,
    system: &str,
    depth: u32,
    lagna_lon_deg: Option<f64>,
    year_mode: DashaYearMode,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    let key = normalize_system(system);
    match key.as_str() {
        "vimshottari" | "vimshottarijanma" => {
            let (balance, rows) = super::vimshottari_rows_with_year_place(
                eph, jd_ut, tz_hours, place, depth, false, year_mode,
            )?;
            let ymd = balance.balance_ymd;
            return Ok((Some(format!("({}, {}, {})", ymd.0, ymd.1, ymd.2)), rows));
        }
        _ => {}
    }
    let ctx = Ctx::new(eph, jd_ut, tz_hours, depth, lagna_lon_deg, place, year_mode)?;
    match key.as_str() {
        "ashtottari" => ashtottari_rows_impl(&ctx),
        "yogini" => yogini_rows_impl(&ctx),
        "shodasottari" => shodasottari_rows_impl(&ctx),
        "dwadasottari" => dwadasottari_rows_impl(&ctx),
        "panchottari" => panchottari_rows_impl(&ctx),
        "sataatbika" => sataatbika_rows_impl(&ctx),
        "satabdika" => satabdika_rows_impl(&ctx),
        "tara" => tara_rows_impl(&ctx),
        "tithiashtottari" => tithi_ashtottari_rows_impl(&ctx),
        "tithiyogini" => tithi_yogini_rows_impl(&ctx),
        "chathuraaseethisama" | "chaturaseeti" => chathuraaseethi_sama_rows_impl(&ctx),
        "karanachathuraaseethisama"
        | "karanachathuraaseethi"
        | "karanachathuraseethi"
        | "karanachathuraseethisama" => karana_chathuraaseethi_sama_rows_impl(&ctx),
        "dwisatpathi" | "dwisaptati" => dwisatpathi_rows_impl(&ctx),
        "shastihayani" | "shashtisama" => shastihayani_rows_impl(&ctx),
        "shattrimsasama" | "shattrimsa" => shattrimsa_sama_rows_impl(&ctx),
        "saptharishinakshathra" | "saptharishi" => saptharishi_rows_impl(&ctx),
        "rashmi" => bespoke::rashmi_rows(&ctx),
        "moola" => bespoke::moola_rows(&ctx),
        "kaala" => bespoke::kaala_rows(&ctx),
        "karaka" => bespoke::karaka_rows(&ctx),
        "aayu" => bespoke::aayu_rows(&ctx),
        "buddhigathi" => bespoke::buddhigathi_rows(&ctx),
        "naisargika" => bespoke::naisargika_rows(&ctx),
        "yogavimsottari" => yoga_vimsottari_rows_impl(&ctx),
        "panchasvara" => panchasvara_rows_impl(&ctx),
        "ashtakavargadasha" | "ashtakavarga" | "ashtakavargadhasa" => ashtakavarga_rows_impl(&ctx),
        _ => Err(format!("graha_dasha_rows: unknown dasha system '{system}'")),
    }
}

/// Alias named in the porting brief: rows for a named system via
/// the shared adapter ([`graha_dasha_rows`]).
pub fn dasha_rows_for_system<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    depth: u32,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows(eph, jd_ut, tz_hours, system, depth)
}

/// [`dasha_rows_for_system`] with an explicit [`DashaYearMode`].
pub fn dasha_rows_for_system_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    system: &str,
    depth: u32,
    year_mode: DashaYearMode,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_with_year(eph, jd_ut, tz_hours, system, depth, year_mode)
}

// ---------------------------------------------------------------------------
// Per-system public entry points (each delegates to the shared
// dispatcher under its canonical system name)
// ---------------------------------------------------------------------------

macro_rules! per_system_fn {
    ($name:ident, $sys:literal, $doc:literal) => {
        #[doc = $doc]
        pub fn $name<E: Ephemeris>(
            eph: &E,
            jd_ut: f64,
            tz_hours: f64,
            depth: u32,
        ) -> Result<(Option<String>, Vec<DashaRow>), String> {
            graha_dasha_rows(eph, jd_ut, tz_hours, $sys, depth)
        }
    };
}

per_system_fn!(ashtottari_rows, "ashtottari", "Ashtottari rows.");
per_system_fn!(yogini_rows, "yogini", "Yogini rows.");
per_system_fn!(shodasottari_rows, "shodasottari", "Shodasottari rows.");
per_system_fn!(dwadasottari_rows, "dwadasottari", "Dwadasottari rows.");
per_system_fn!(panchottari_rows, "panchottari", "Panchottari rows.");
per_system_fn!(
    sataatbika_rows,
    "sataatbika",
    "Satabdika (sataatbika) rows."
);
per_system_fn!(tara_rows, "tara", "Tara rows.");
per_system_fn!(
    tithi_ashtottari_rows,
    "tithi_ashtottari",
    "Tithi Ashtottari rows."
);
per_system_fn!(tithi_yogini_rows, "tithi_yogini", "Tithi Yogini rows.");
per_system_fn!(
    chathuraaseethi_sama_rows,
    "chathuraaseethi_sama",
    "Chathuraaseethi Sama rows."
);
per_system_fn!(
    karana_chathuraaseethi_sama_rows,
    "karana_chathuraaseethi_sama",
    "Karana Chathuraaseethi Sama rows."
);
per_system_fn!(dwisatpathi_rows, "dwisatpathi", "Dwisatpathi rows.");
per_system_fn!(shastihayani_rows, "shastihayani", "Shastihayani rows.");
per_system_fn!(
    shattrimsa_sama_rows,
    "shattrimsa_sama",
    "Shattrimsa Sama rows."
);
per_system_fn!(
    saptharishi_nakshathra_rows,
    "saptharishi_nakshathra",
    "Saptharishi Nakshathra rows."
);
per_system_fn!(rashmi_rows, "rashmi", "Rashmi rows.");
per_system_fn!(moola_rows, "moola", "Moola rows.");
per_system_fn!(
    kaala_rows,
    "kaala",
    "Kaala rows (equinox fallback without place)."
);
per_system_fn!(karaka_rows, "karaka", "Karaka rows.");
per_system_fn!(aayu_rows, "aayu", "Aayu rows.");
per_system_fn!(buddhi_gathi_rows, "buddhi_gathi", "Buddhi Gathi rows.");
per_system_fn!(naisargika_rows, "naisargika", "Naisargika rows.");
per_system_fn!(
    yoga_vimsottari_rows,
    "yoga_vimsottari",
    "Yoga Vimshottari rows."
);
per_system_fn!(panchasvara_rows, "panchasvara", "Panchasvara rows.");

/// Kaala rows at a birth place `(lat, lon)` — the place-aware
/// sunrise/sunset path (see module docs).
pub fn kaala_rows_at<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: (f64, f64),
    depth: u32,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at(eph, jd_ut, tz_hours, Some(place), "kaala", depth)
}

/// [`kaala_rows_at`] with an explicit [`DashaYearMode`].
pub fn kaala_rows_at_with_year<E: Ephemeris>(
    eph: &E,
    jd_ut: f64,
    tz_hours: f64,
    place: (f64, f64),
    depth: u32,
    year_mode: DashaYearMode,
) -> Result<(Option<String>, Vec<DashaRow>), String> {
    graha_dasha_rows_at_with_year(eph, jd_ut, tz_hours, Some(place), "kaala", depth, year_mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Delhi-1990 chart stub: Sun and Moon move linearly from their
    /// real Delhi sidereal longitudes at `JD_UT` (mean rates), the
    /// other grahas are fixed at their Delhi longitudes, and planet
    /// id 9 returns the Delhi lagna longitude (355.888558) unless
    /// `lagna` is `None`. Under this stub every solcross coincides
    /// with mean-year arithmetic; first lords, counts and nominal
    /// durations are nonetheless the oracle values (verified
    /// against direct Python-oracle module calls for Delhi-1990:
    /// first lords/durations/counts recorded in the table below).
    struct DelhiStub {
        lagna: Option<f64>,
    }
    impl DelhiStub {
        fn new() -> Self {
            DelhiStub {
                lagna: Some(355.888558),
            }
        }
        fn without_lagna() -> Self {
            DelhiStub { lagna: None }
        }
    }
    const JD_UT: f64 = 2447892.794444;
    const TZ: f64 = 5.5;
    const SUN_LON: f64 = 256.889783;
    const MOON_LON: f64 = 306.782481;
    const FIXED_LONS: [(u8, f64); 7] = [
        (2, 226.144113), // Mars
        (3, 272.007354), // Mercury
        (4, 71.452499),  // Jupiter
        (5, 282.52693),  // Venus
        (6, 261.919973), // Saturn
        (7, 294.725163), // Rahu
        (8, 114.725163), // Ketu
    ];
    impl Ephemeris for DelhiStub {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                SUN_ID => Ok((SUN_LON
                    + 360.0 * (jd_ut - JD_UT) / super::super::SIDEREAL_YEAR_DAYS)
                    .rem_euclid(360.0)),
                MOON_ID => Ok((MOON_LON + 360.0 * (jd_ut - JD_UT) / 27.321661).rem_euclid(360.0)),
                9 => match self.lagna {
                    Some(lon) => Ok(lon),
                    None => Err("stub: no lagna".to_string()),
                },
                other => {
                    for &(id, lon) in &FIXED_LONS {
                        if id == other {
                            return Ok(lon);
                        }
                    }
                    Err(format!("stub: unexpected planet id {other}"))
                }
            }
        }
    }

    fn rows1(system: &str) -> (Option<String>, Vec<DashaRow>) {
        graha_dasha_rows(&DelhiStub::new(), JD_UT, TZ, system, 1).unwrap()
    }

    /// (system, expected first lord, expected depth-1 flat row
    /// count, expected first duration). Counts are the direct
    /// Python module row counts (service pivots collapse repeated
    /// cycles: e.g. yogini 24 flat rows pivot to 8 nodes). Kaala's
    /// 1.52 is the documented place-less equinox fallback; the
    /// place-aware solver value is tested separately.
    const EXPECTED: [(&str, &str, usize, f64); 24] = [
        ("ashtottari", "Jupiter", 8, 19.0),
        ("yogini", "Jupiter", 24, 3.0),
        ("shodasottari", "Sun", 8, 11.0),
        ("dwadasottari", "Mercury", 8, 13.0),
        ("panchottari", "Sun", 7, 12.0),
        ("sataatbika", "Mercury", 7, 10.0),
        ("tara", "Saturn", 9, 19.0),
        ("tithi_ashtottari", "Jupiter", 8, 19.0),
        ("tithi_yogini", "Jupiter", 24, 3.0),
        ("chathuraaseethi_sama", "Mars", 7, 12.0),
        ("karana_chathuraaseethi_sama", "Sun", 7, 12.0),
        ("dwisatpathi", "Venus", 16, 9.0),
        ("shastihayani", "Saturn", 16, 6.0),
        ("shattrimsa_sama", "Jupiter", 24, 3.0),
        ("saptharishi_nakshathra", "26", 10, 10.0),
        ("rashmi", "Venus", 23, 9.38),
        ("moola", "Saturn", 18, 17.0),
        ("kaala", "Sun", 18, 1.52),
        ("karaka", "atma_karaka:Saturn", 8, 9.0),
        ("aayu", "Sun", 8, 10.86),
        ("buddhi_gathi", "Jupiter", 18, 9.0),
        ("naisargika", "Moon", 8, 1.0),
        ("yoga_vimsottari", "Mars", 9, 7.0),
        ("panchasvara", "prithvi", 10, 1.7),
    ];

    #[test]
    fn every_system_depth1_first_lord_count_and_duration() {
        for (system, first_lord, count, first_dur) in EXPECTED {
            let (_bal, rows) = rows1(system);
            assert_eq!(rows.len(), count, "{system}: depth-1 row count");
            assert_eq!(
                rows[0].lords[0], first_lord,
                "{system}: first lord (Delhi oracle)"
            );
            assert_eq!(rows[0].lords.len(), 1, "{system}: depth-1 lord tuple");
            let dur = rows[0].duration_years.unwrap();
            assert!(
                (dur - first_dur).abs() < 0.06,
                "{system}: first duration expected ~{first_dur}, got {dur}"
            );
        }
    }

    #[test]
    fn default_year_mode_is_bit_identical_to_old_graha_dispatcher() {
        let eph = DelhiStub::new();
        for (system, _, _, _) in EXPECTED {
            let old = graha_dasha_rows(&eph, JD_UT, TZ, system, 2).unwrap();
            let new =
                graha_dasha_rows_with_year(&eph, JD_UT, TZ, system, 2, DashaYearMode::Sidereal)
                    .unwrap();
            assert_eq!(old, new, "{system}");
        }
        // The Vimshottari shortcut in the dispatcher must delegate the
        // mode to `vimshottari_rows_with_year`.
        let old_vim = graha_dasha_rows(&eph, JD_UT, TZ, "vimshottari", 1).unwrap();
        let default_vim =
            graha_dasha_rows_with_year(&eph, JD_UT, TZ, "vimshottari", 1, DashaYearMode::Sidereal)
                .unwrap();
        assert_eq!(old_vim, default_vim);
        let expected = super::super::vimshottari_rows_with_year(
            &eph,
            JD_UT,
            TZ,
            1,
            false,
            DashaYearMode::Savana360,
        )
        .unwrap();
        let (bal, rows) =
            graha_dasha_rows_with_year(&eph, JD_UT, TZ, "vimshottari", 1, DashaYearMode::Savana360)
                .unwrap();
        let ymd = expected.0.balance_ymd;
        assert_eq!(bal, Some(format!("({}, {}, {})", ymd.0, ymd.1, ymd.2)));
        assert_eq!(rows, expected.1);
    }

    #[test]
    fn graha_savana_and_tropical_use_year_day_counts() {
        let eph = DelhiStub::new();
        let close = |actual: f64, expected: f64, tol: f64, what: &str| {
            assert!(
                (actual - expected).abs() < tol,
                "{what}: expected {expected} +/- {tol}, got {actual}"
            );
        };
        let span = |mode| {
            let (_bal, rows) =
                graha_dasha_rows_with_year(&eph, JD_UT, TZ, "tara", 1, mode).unwrap();
            crate::tuple_to_jd_local(rows[1].start) - crate::tuple_to_jd_local(rows[0].start)
        };
        let sid = span(DashaYearMode::Sidereal);
        let sav = span(DashaYearMode::Savana360);
        let trop = span(DashaYearMode::Tropical);
        let mean = span(DashaYearMode::MeanSidereal);
        let lunar = span(DashaYearMode::Lunar);
        // Tara's first MD is Saturn (19 years); seed-start and end both
        // use `years * year_days` in the mean/savana branches.
        close(sav, 19.0 * 360.0, 1e-6, "Savana tara seed MD span");
        close(trop, 19.0 * 365.242190, 1e-6, "Tropical tara seed MD span");
        close(
            mean,
            19.0 * 365.256364,
            1e-6,
            "MeanSidereal tara seed MD span",
        );
        close(lunar, 19.0 * 354.36707, 1e-6, "Lunar tara seed MD span");
        close(
            sid - sav,
            19.0 * (crate::SIDEREAL_YEAR_DAYS - 360.0),
            1e-6,
            "Savana shortens the tara span",
        );
    }

    #[test]
    fn balance_reprs_match_python_return_shapes() {
        // Bare-list modules -> None.
        assert_eq!(rows1("yogini").0, None);
        assert_eq!(rows1("ashtottari").0, None);
        assert_eq!(rows1("rashmi").0, None);
        // (balance, rows) modules: aayu type 0 (Pindayu) for Delhi.
        assert_eq!(rows1("aayu").0.as_deref(), Some("0"));
        // kaala type 1 (DAY) for the Delhi daytime birth.
        assert_eq!(rows1("kaala").0.as_deref(), Some("1"));
        // yoga_vimsottari balance triple repr.
        let bal = rows1("yoga_vimsottari").0.unwrap();
        assert!(
            bal.starts_with('(') && bal.ends_with(')'),
            "yoga balance: {bal}"
        );
    }

    #[test]
    fn depth2_smoke_yogini_and_ashtottari() {
        let eph = DelhiStub::new();
        let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, "yogini", 2).unwrap();
        assert_eq!(rows.len(), 24 * 8, "yogini depth2 = 24 MDs x 8 children");
        assert!(rows.len() > 24);
        assert_eq!(rows[0].lords, ["Jupiter", "Jupiter"]);
        let kids: Vec<&str> = rows[..8].iter().map(|r| r.lords[1].as_str()).collect();
        assert_eq!(
            kids,
            ["Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun"]
        );

        let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, "ashtottari", 2).unwrap();
        assert_eq!(rows.len(), 8 * 8, "ashtottari depth2 = 8 MDs x 8 children");
        assert!(rows.len() > 8);
        assert_eq!(rows[0].lords, ["Jupiter", "Jupiter"]);
        let kids: Vec<&str> = rows[..8].iter().map(|r| r.lords[1].as_str()).collect();
        assert_eq!(
            kids,
            ["Jupiter", "Rahu", "Venus", "Sun", "Moon", "Mars", "Mercury", "Saturn"]
        );
        // Proportional child durations: parent 19y, first child
        // 19 * 19/108 (Jupiter's own years over H=108).
        let d0 = rows[0].duration_years.unwrap();
        assert!(
            (d0 - 19.0 * 19.0 / 108.0).abs() < 1e-9,
            "ashtottari child dur {d0}"
        );
    }

    #[test]
    fn unknown_and_excluded_systems_error() {
        let eph = DelhiStub::new();
        assert!(graha_dasha_rows(&eph, JD_UT, TZ, "not_a_system", 1).is_err());
        assert!(graha_dasha_rows(&eph, JD_UT, TZ, "yogini", 0).is_err());
        assert!(graha_dasha_rows(&eph, JD_UT, TZ, "yogini", 7).is_err());
        // Service-style normalised names resolve too.
        let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, "Satabdika", 1).unwrap();
        assert_eq!(rows[0].lords[0], "Mercury");
        let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, "Tithi Yogini", 1).unwrap();
        assert_eq!(rows[0].lords[0], "Jupiter");
    }

    #[test]
    fn ashtakavarga_stub_matches_oracle_sequence() {
        // Delhi oracle (direct module call, defaults): weights
        // {Sun48, Moon49, Mars39, Mercury54, Jupiter56, Venus52,
        // Saturn39}, order [Jupiter, Mercury, Venus, Moon, Sun,
        // Mars, Saturn], durations 19.9/19.2/18.5/17.4/17.1/13.9/13.9.
        let eph = DelhiStub::new();
        let rows = ashtakavarga_dasha_rows(&eph, JD_UT, TZ, 355.888558, 1).unwrap();
        assert_eq!(rows.len(), 7);
        let lords: Vec<&str> = rows.iter().map(|r| r.lords[0].as_str()).collect();
        assert_eq!(
            lords,
            ["Jupiter", "Mercury", "Venus", "Moon", "Sun", "Mars", "Saturn"]
        );
        let expected_durs = [19.9, 19.2, 18.5, 17.4, 17.1, 13.9, 13.9];
        for (row, &exp) in rows.iter().zip(expected_durs.iter()) {
            let dur = row.duration_years.unwrap();
            assert!((dur - exp).abs() < 0.06, "duration {dur} vs oracle {exp}");
        }
        // First MD starts exactly at birth (no seed back-stepping).
        assert_eq!(
            (rows[0].start.0, rows[0].start.1, rows[0].start.2),
            (1990, 1, 1)
        );
        assert!((rows[0].start.3 - 12.566667).abs() < 1e-4);
        // Depth 2: 49 rows, children repeat the global order.
        let rows2 = ashtakavarga_dasha_rows(&eph, JD_UT, TZ, 355.888558, 2).unwrap();
        assert_eq!(rows2.len(), 49);
        let kids: Vec<&str> = rows2[..7].iter().map(|r| r.lords[1].as_str()).collect();
        assert_eq!(
            kids,
            ["Jupiter", "Mercury", "Venus", "Moon", "Sun", "Mars", "Saturn"]
        );
        // Dispatcher aliases (service-normalised) resolve; the stub
        // supplies the lagna via planet id 9.
        for name in ["ashtakavarga_dasha", "Ashtakavarga Dasha", "ashtakavarga"] {
            let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, name, 1).unwrap();
            assert_eq!(rows[0].lords[0], "Jupiter", "{name}");
            assert_eq!(rows.len(), 7, "{name}");
        }
        // Depth validation mirrors the other graha systems.
        assert!(ashtakavarga_dasha_rows(&eph, JD_UT, TZ, 355.888558, 0).is_err());
        assert!(ashtakavarga_dasha_rows(&eph, JD_UT, TZ, f64::NAN, 1).is_err());
    }

    #[test]
    fn saptharishi_lagna_resolution_and_moon_fallback() {
        // Explicit lagna (Delhi 355.888558 -> nakshatra 26).
        let (_b, rows) = graha_dasha_rows_with_lagna(
            &DelhiStub::new(),
            JD_UT,
            TZ,
            "saptharishi",
            1,
            Some(355.888558),
        )
        .unwrap();
        assert_eq!(rows[0].lords[0], "26");
        // H1: no lagna anywhere (explicit absent, planet 9 Err) ->
        // Err naming the system; NO silent Moon substitution.
        let err =
            graha_dasha_rows(&DelhiStub::without_lagna(), JD_UT, TZ, "saptharishi", 1).unwrap_err();
        assert!(err.contains("saptharishi"), "error names system: {err}");
        assert!(err.contains("lagna"), "error mentions lagna: {err}");
    }

    #[test]
    fn plain_dispatcher_errors_for_lagna_systems_without_lagna() {
        // H1: every lagna-seeded system must Err (naming the
        // system) via the plain dispatcher when the lagna is
        // unresolvable; non-lagna systems keep working.
        let eph = DelhiStub::without_lagna();
        let lagna_systems = [
            "saptharishi_nakshathra",
            "tara",
            "moola",
            "karaka",
            "buddhi_gathi",
            "naisargika",
            "aayu",
            "ashtakavarga_dasha",
        ];
        for system in lagna_systems {
            let err = graha_dasha_rows(&eph, JD_UT, TZ, system, 1).unwrap_err();
            assert!(
                err.contains("lagna"),
                "{system}: error must mention lagna: {err}"
            );
            // Explicit-lagna path still works (parity path).
            let (_b, rows) =
                graha_dasha_rows_with_lagna(&eph, JD_UT, TZ, system, 1, Some(355.888558)).unwrap();
            assert!(!rows.is_empty(), "{system}: explicit-lagna rows");
        }
        // Non-lagna-seeded systems unaffected by the missing lagna.
        for system in ["yogini", "ashtottari", "rashmi", "kaala", "panchasvara"] {
            let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, system, 1).unwrap();
            assert!(!rows.is_empty(), "{system}: rows without lagna");
        }
    }

    #[test]
    fn saptharishi_tokens_0_to_8_render_as_planet_names() {
        // Lagna at longitude 121 deg -> nakshatra index 9; the
        // descending token sequence 9,8,...,0 must render through
        // the service _map_lord_token rule: 9 numeric, 8..0 names.
        let (_b, rows) = graha_dasha_rows_with_lagna(
            &DelhiStub::new(),
            JD_UT,
            TZ,
            "saptharishi_nakshathra",
            1,
            Some(121.0),
        )
        .unwrap();
        let lords: Vec<&str> = rows.iter().map(|r| r.lords[0].as_str()).collect();
        assert_eq!(
            lords,
            ["9", "Ketu", "Rahu", "Saturn", "Venus", "Jupiter", "Mercury", "Mars", "Moon", "Sun"]
        );
        // Depth-2 children render identically (parent token 9's
        // first child is token 9 again -> "9").
        let (_b, rows2) = graha_dasha_rows_with_lagna(
            &DelhiStub::new(),
            JD_UT,
            TZ,
            "saptharishi",
            2,
            Some(121.0),
        )
        .unwrap();
        assert_eq!(rows2[0].lords, ["9", "9"]);
        assert_eq!(rows2[1].lords, ["9", "Ketu"]);
    }

    #[test]
    fn get_fraction_mirrors_utils_py() {
        // start >= 0: plain remaining fraction (Delhi tithi clocks:
        // start 8.905653, end 32.117050, birth 12.566667 ->
        // elapsed = 1 - 19.550383/23.211397 = 0.157725).
        let elapsed = 1.0 - get_fraction(8.905652743061843, 32.117050055456076, 12.566667);
        assert!((elapsed - 0.157725).abs() < 1e-5, "elapsed {elapsed}");
        // start < 0: tl = int(15.78/24+1)*24 + 10 - 15.78 = 18.22;
        // tf = (10 - 2.5)/18.22.
        let tf = get_fraction(-15.78, 10.0, 2.5);
        assert!((tf - 7.5 / 18.22).abs() < 1e-12, "tf {tf}");
        // Upper clamp only (Python min(..., 1.0), no lower clamp).
        assert_eq!(get_fraction(0.0, 10.0, -5.0), 1.0);
        assert_eq!(get_fraction(0.0, 10.0, 15.0), -0.5);
    }

    #[test]
    fn kaala_with_place_matches_oracle() {
        // Delhi with place: solver sunrise ~07:18, sunset ~17:31
        // local (oracle drik: 7.302 / 17.519 h) -> DAY fraction
        // ~0.52 -> first MD 120*frac/45 ~= 1.39y (oracle 1.39).
        // Stub Sun is anchored exact at birth, so residual is a
        // few minutes of sunrise/sunset drift.
        let eph = DelhiStub::new();
        let (bal, rows) =
            graha_dasha_rows_at(&eph, JD_UT, TZ, Some((28.6139, 77.209)), "kaala", 1).unwrap();
        assert_eq!(bal.as_deref(), Some("1"));
        assert_eq!(rows[0].lords[0], "Sun");
        let dur = rows[0].duration_years.unwrap();
        assert!(
            (dur - 1.39).abs() < 0.06,
            "Delhi kaala first dur {dur} vs oracle 1.39"
        );

        // Sydney (31/12/2025 18:45 +11:00): oracle type DUSK (2),
        // first MD 0.69y. Stub Sun extrapolated linearly from the
        // 1990 anchor lands within ~1 deg of the real Sun at this
        // season, so allow a wider band.
        let jd_syd_ut = super::super::tuple_to_jd_local((2025, 12, 31, 18.75)) - 11.0 / 24.0;
        let (bal, rows) = graha_dasha_rows_at(
            &eph,
            jd_syd_ut,
            11.0,
            Some((-33.8688, 151.2093)),
            "kaala",
            1,
        )
        .unwrap();
        assert_eq!(bal.as_deref(), Some("2"), "Sydney kaala type");
        let dur = rows[0].duration_years.unwrap();
        assert!(
            (dur - 0.69).abs() < 0.12,
            "Sydney kaala first dur {dur} vs oracle 0.69 (stub residual)"
        );
    }

    #[test]
    fn depth1_full_lord_sequences_match_oracle() {
        // Full Delhi depth-1 lord sequences from direct Python
        // module calls (oracle), mapped ids -> PLANET_NAMES, karaka
        // pairs -> "name:Planet", saptharishi tokens rendered
        // service-style (Delhi tokens 26..17 stay numeric).
        let cases: [(&str, &[&str]); 24] = [
            (
                "ashtottari",
                &[
                    "Jupiter", "Rahu", "Venus", "Sun", "Moon", "Mars", "Mercury", "Saturn",
                ],
            ),
            (
                "yogini",
                &[
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                ],
            ),
            (
                "shodasottari",
                &[
                    "Sun", "Mars", "Jupiter", "Saturn", "Ketu", "Moon", "Mercury", "Venus",
                ],
            ),
            (
                "dwadasottari",
                &[
                    "Mercury", "Rahu", "Mars", "Saturn", "Moon", "Sun", "Jupiter", "Ketu",
                ],
            ),
            (
                "panchottari",
                &[
                    "Sun", "Mercury", "Saturn", "Mars", "Venus", "Moon", "Jupiter",
                ],
            ),
            (
                "sataatbika",
                &[
                    "Mercury", "Jupiter", "Mars", "Saturn", "Sun", "Moon", "Venus",
                ],
            ),
            (
                "tara",
                &[
                    "Saturn", "Jupiter", "Mercury", "Rahu", "Mars", "Sun", "Venus", "Moon", "Ketu",
                ],
            ),
            (
                "tithi_ashtottari",
                &[
                    "Jupiter", "Rahu", "Venus", "Sun", "Moon", "Mars", "Mercury", "Saturn",
                ],
            ),
            (
                "tithi_yogini",
                &[
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                ],
            ),
            (
                "chathuraaseethi_sama",
                &[
                    "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Sun", "Moon",
                ],
            ),
            (
                "karana_chathuraaseethi_sama",
                &[
                    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn",
                ],
            ),
            (
                "dwisatpathi",
                &[
                    "Venus", "Saturn", "Rahu", "Sun", "Moon", "Mars", "Mercury", "Jupiter",
                    "Venus", "Saturn", "Rahu", "Sun", "Moon", "Mars", "Mercury", "Jupiter",
                ],
            ),
            (
                "shastihayani",
                &[
                    "Saturn", "Rahu", "Jupiter", "Sun", "Mars", "Moon", "Mercury", "Venus",
                    "Saturn", "Rahu", "Jupiter", "Sun", "Mars", "Moon", "Mercury", "Venus",
                ],
            ),
            (
                "shattrimsa_sama",
                &[
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                    "Jupiter", "Mars", "Mercury", "Saturn", "Venus", "Rahu", "Moon", "Sun",
                ],
            ),
            (
                "saptharishi_nakshathra",
                &["26", "25", "24", "23", "22", "21", "20", "19", "18", "17"],
            ),
            (
                "rashmi",
                &[
                    "Venus", "Jupiter", "Mars", "Moon", "Mercury", "Sun", "Saturn", "Venus",
                    "Jupiter", "Mars", "Moon", "Mercury", "Sun", "Saturn", "Venus", "Jupiter",
                    "Mars", "Moon", "Mercury", "Sun", "Saturn", "Venus", "Jupiter",
                ],
            ),
            (
                "moola",
                &[
                    "Saturn", "Sun", "Jupiter", "Rahu", "Venus", "Mercury", "Ketu", "Mars", "Moon",
                ],
            ),
            (
                "kaala",
                &[
                    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
                ],
            ),
            (
                "karaka",
                &[
                    "atma_karaka:Saturn",
                    "amatya_karaka:Sun",
                    "bhratri_karaka:Mars",
                    "maitri_karaka:Venus",
                    "pitri_karaka:Jupiter",
                    "putra_karaka:Moon",
                    "jnaati_karaka:Rahu",
                    "data_karaka:Mercury",
                ],
            ),
            (
                "aayu",
                &[
                    "Sun", "Saturn", "L", "Jupiter", "Venus", "Mercury", "Moon", "Mars",
                ],
            ),
            (
                "buddhi_gathi",
                &[
                    "Jupiter", "Ketu", "Mars", "Saturn", "Sun", "Rahu", "Venus", "Mercury", "Moon",
                ],
            ),
            (
                "naisargika",
                &[
                    "Moon", "Mars", "Mercury", "Venus", "Jupiter", "Sun", "Saturn", "L",
                ],
            ),
            (
                "yoga_vimsottari",
                &[
                    "Mars", "Rahu", "Jupiter", "Saturn", "Mercury", "Ketu", "Venus", "Sun", "Moon",
                ],
            ),
            (
                "panchasvara",
                &["prithvi", "vaayu", "jala", "aakaasha", "agni"],
            ),
        ];
        for (system, expect) in cases {
            let (_bal, rows) = rows1(system);
            // Cycles repeat the base sequence verbatim (moola/kaala/
            // buddhi_gathi emit two cycles; clip to the sequence).
            let got: Vec<&str> = rows.iter().map(|r| r.lords[0].as_str()).collect();
            let reps = got.len() / expect.len().max(1);
            assert!(reps >= 1, "{system}: no rows");
            for (i, g) in got.iter().enumerate() {
                assert_eq!(*g, expect[i % expect.len()], "{system} row {i}");
            }
        }
    }

    #[test]
    fn depth2_counts_match_oracle() {
        // Flat depth-2 row counts from direct oracle module calls.
        let cases: [(&str, usize); 24] = [
            ("ashtottari", 64),
            ("yogini", 192),
            ("shodasottari", 64),
            ("dwadasottari", 64),
            ("panchottari", 49),
            ("sataatbika", 49),
            ("tara", 81),
            ("tithi_ashtottari", 64),
            ("tithi_yogini", 192),
            ("chathuraaseethi_sama", 49),
            ("karana_chathuraaseethi_sama", 49),
            ("dwisatpathi", 128),
            ("shastihayani", 128),
            ("shattrimsa_sama", 192),
            ("saptharishi_nakshathra", 100),
            ("rashmi", 159),
            ("moola", 162),
            ("kaala", 324),
            ("karaka", 64),
            ("aayu", 64),
            ("buddhi_gathi", 162),
            ("naisargika", 49),
            ("yoga_vimsottari", 81),
            ("panchasvara", 50),
        ];
        let eph = DelhiStub::new();
        for (system, expect) in cases {
            let (_bal, rows) = graha_dasha_rows(&eph, JD_UT, TZ, system, 2).unwrap();
            assert_eq!(rows.len(), expect, "{system}: depth-2 row count");
            assert!(
                rows.iter().all(|r| r.lords.len() == 2),
                "{system}: depth-2 tuples"
            );
        }
    }

    #[test]
    fn depth2_first_md_child_sequences_match_oracle() {
        // First MD's antardasha lord sequence per system, from
        // direct oracle depth-2 calls for Delhi.
        let cases: [(&str, &[&str]); 8] = [
            (
                "naisargika",
                &["Mars", "Jupiter", "Sun", "Saturn", "Mercury", "Venus"],
            ),
            (
                "karaka",
                &[
                    "amatya_karaka:Sun",
                    "bhratri_karaka:Mars",
                    "maitri_karaka:Venus",
                    "pitri_karaka:Jupiter",
                    "putra_karaka:Moon",
                    "jnaati_karaka:Rahu",
                    "data_karaka:Mercury",
                    "atma_karaka:Saturn",
                ],
            ),
            (
                "aayu",
                &[
                    "Sun", "Saturn", "L", "Jupiter", "Venus", "Mercury", "Moon", "Mars",
                ],
            ),
            (
                "moola",
                &[
                    "Saturn", "Sun", "Jupiter", "Rahu", "Venus", "Mercury", "Ketu", "Mars", "Moon",
                ],
            ),
            (
                "buddhi_gathi",
                &[
                    "Jupiter", "Ketu", "Mars", "Saturn", "Sun", "Rahu", "Venus", "Mercury", "Moon",
                ],
            ),
            (
                "kaala",
                &[
                    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
                    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
                ],
            ),
            (
                "tara",
                &[
                    "Saturn", "Jupiter", "Mercury", "Rahu", "Mars", "Sun", "Venus", "Moon", "Ketu",
                ],
            ),
            (
                "rashmi",
                &[
                    "Venus", "Jupiter", "Mars", "Moon", "Mercury", "Sun", "Saturn",
                ],
            ),
        ];
        let eph = DelhiStub::new();
        for (system, expect_kids) in cases {
            let (_bal, rows) = graha_dasha_rows(&eph, JD_UT, TZ, system, 2).unwrap();
            let first_md = rows[0].lords[0].clone();
            let kids: Vec<&str> = rows
                .iter()
                .filter(|r| r.lords[0] == first_md)
                .take(expect_kids.len())
                .map(|r| r.lords[1].as_str())
                .collect();
            assert_eq!(kids.as_slice(), expect_kids, "{system}: first-MD children");
        }
    }

    #[test]
    fn depth3_smoke_yogini_and_ashtottari() {
        let eph = DelhiStub::new();
        let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, "yogini", 3).unwrap();
        assert_eq!(rows.len(), 24 * 8 * 8);
        assert!(rows.iter().all(|r| r.lords.len() == 3));
        assert_eq!(rows[0].lords, ["Jupiter", "Jupiter", "Jupiter"]);
        let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, "ashtottari", 3).unwrap();
        assert_eq!(rows.len(), 8 * 8 * 8);
        assert_eq!(rows[0].lords, ["Jupiter", "Jupiter", "Jupiter"]);
    }

    #[test]
    fn per_system_wrappers_match_dispatcher() {
        let eph = DelhiStub::new();
        let (_b1, a) = yogini_rows(&eph, JD_UT, TZ, 1).unwrap();
        let (_b2, b) = graha_dasha_rows(&eph, JD_UT, TZ, "yogini", 1).unwrap();
        assert_eq!(a, b);
        let (_b1, a) = rashmi_rows(&eph, JD_UT, TZ, 1).unwrap();
        let (_b2, b) = dasha_rows_for_system(&eph, JD_UT, TZ, "rashmi", 1).unwrap();
        assert_eq!(a, b);
        assert_eq!(a[0].lords[0], "Venus");
        let (_b1, a) = kaala_rows_at(&eph, JD_UT, TZ, (28.6139, 77.209), 1).unwrap();
        let (_b2, b) =
            graha_dasha_rows_at(&eph, JD_UT, TZ, Some((28.6139, 77.209)), "kaala", 1).unwrap();
        assert_eq!(a, b);
    }

    /// Real-ephemeris parity for the fraction-seeded systems and
    /// kaala (opt-in): first MD starts must match
    /// `parity/graha_dasha_vectors.json` Delhi periods within 1h
    /// (clock-fraction path), against the Swiss backend. Requires
    /// `JHORA_EPHE_DIR` pointing at the PyJHora `.se1` files, e.g.
    /// `JHORA_EPHE_DIR=D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`.
    /// Run with: `cargo test -p jyotish-core -- --ignored --nocapture`.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_fraction_and_kaala_delhi() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let jd_ut = 2447892.7944444446;
        let place = Some((28.6139, 77.209));
        let to_jd = |t: (i64, i64, i64, f64)| super::super::tuple_to_jd_local(t);
        let check = |system: &str, expected_first_start: (i64, i64, i64, f64)| {
            let (_b, rows) = graha_dasha_rows_at(&eph, jd_ut, 5.5, place, system, 1).unwrap();
            let got_h = (to_jd(rows[0].start) - to_jd(expected_first_start)) * 24.0;
            eprintln!(
                "{system}: first start {:?} vs oracle {:?} (diff {got_h:.3} h)",
                rows[0].start, expected_first_start
            );
            assert!(
                got_h.abs() <= 1.0,
                "{system}: first-MD start off by {got_h} h (tolerance 1 h)"
            );
            rows
        };
        // parity/graha_dasha_vectors.json Delhi periods (depth 1).
        check("tithi_yogini", (1989, 7, 12, 21.0 + 5.0 / 60.0));
        check("tithi_ashtottari", (1987, 1, 2, 21.0 + 31.0 / 60.0));
        check(
            "karana_chathuraaseethi_sama",
            (1986, 3, 18, 22.0 + 30.0 / 60.0),
        );
        check("yoga_vimsottari", (1988, 1, 27, 11.0 + 39.0 / 60.0));
        let rows = check("kaala", (1990, 1, 1, 12.0 + 34.0 / 60.0));
        let dur = rows[0].duration_years.unwrap();
        eprintln!("kaala: first MD duration {dur} (oracle 1.39)");
        assert!((dur - 1.39).abs() < 0.05, "kaala first dur {dur}");
        let second_h = (to_jd(rows[1].start) - to_jd((1991, 5, 25, 20.0 + 12.0 / 60.0))) * 24.0;
        eprintln!("kaala: second MD start diff {second_h:.3} h");
        assert!(
            second_h.abs() <= 1.0,
            "kaala second MD start off by {second_h} h"
        );

        // London-1985 (21/03/1985 06:00 UTC): tithi/yoga segment
        // start clocks are negative here (Python fractions 0.725 /
        // 0.628 vs angle fractions 0.772 / 0.334), exercising the
        // get_fraction midnight adjustment. Oracle first starts
        // from direct service calls (depth 1).
        let jd_london = to_jd((1985, 3, 21, 6.0));
        let london_place = Some((51.5074, -0.1278));
        let check_london = |system: &str, expected_first_start: (i64, i64, i64, f64)| {
            let (_b, rows) =
                graha_dasha_rows_at(&eph, jd_london, 0.0, london_place, system, 1).unwrap();
            let got_h = (to_jd(rows[0].start) - to_jd(expected_first_start)) * 24.0;
            eprintln!(
                "London {system}: first start {:?} vs oracle {:?} (diff {got_h:.3} h)",
                rows[0].start, expected_first_start
            );
            assert!(
                got_h.abs() <= 1.0,
                "London {system}: first-MD start off by {got_h} h (tolerance 1 h)"
            );
        };
        check_london("yoga_vimsottari", (1978, 12, 12, 3.0 + 7.0 / 60.0));
        check_london("tithi_yogini", (1979, 6, 2, 17.0 + 7.0 / 60.0));
        check_london("tithi_ashtottari", (1976, 7, 9, 4.0 + 5.0 / 60.0));
        check_london(
            "karana_chathuraaseethi_sama",
            (1975, 4, 11, 12.0 + 4.0 / 60.0),
        );
    }

    /// Real-ephemeris oracle parity for Ashtakavarga (opt-in):
    /// lord sequence must match the Python oracle exactly and MD
    /// starts must land within 24h (expected: minutes — fixed
    /// true-sidereal-year advancement from birth, no solcross).
    /// Oracle (direct module call, Delhi-1990, defaults):
    /// [(Jupiter, 1990-01-01T12:34, 19.9), (Mercury, 2009-12-11T00:25,
    /// 19.2), (Venus, 2029-03-04T09:15, 18.5), (Moon,
    /// 2047-09-09T15:07, 17.4), (Sun, 2065-02-19T16:28, 17.1),
    /// (Mars, 2082-03-25T16:20, 13.9), (Saturn, 2096-02-13T02:44, 13.9)].
    /// Requires `JHORA_EPHE_DIR` (see the fraction test above).
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_ashtakavarga_delhi() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let jd_ut = 2447892.7944444446;
        let rows = ashtakavarga_dasha_rows(&eph, jd_ut, 5.5, 355.888558, 1).unwrap();
        let to_jd = |t: (i64, i64, i64, f64)| super::super::tuple_to_jd_local(t);
        let expected: [(&str, (i64, i64, i64, f64), f64); 7] = [
            ("Jupiter", (1990, 1, 1, 12.0 + 34.0 / 60.0), 19.9),
            ("Mercury", (2009, 12, 11, 25.0 / 60.0), 19.2),
            ("Venus", (2029, 3, 4, 9.0 + 15.0 / 60.0), 18.5),
            ("Moon", (2047, 9, 9, 15.0 + 7.0 / 60.0), 17.4),
            ("Sun", (2065, 2, 19, 16.0 + 28.0 / 60.0), 17.1),
            ("Mars", (2082, 3, 25, 16.0 + 20.0 / 60.0), 13.9),
            ("Saturn", (2096, 2, 13, 2.0 + 44.0 / 60.0), 13.9),
        ];
        assert_eq!(rows.len(), expected.len());
        let mut max_diff_h = 0.0_f64;
        for (row, &(lord, start, dur)) in rows.iter().zip(expected.iter()) {
            assert_eq!(row.lords[0], lord, "lord sequence");
            let diff_h = (to_jd(row.start) - to_jd(start)) * 24.0;
            eprintln!(
                "ashtakavarga {lord}: start {:?} vs oracle {:?} (diff {diff_h:.3} h), dur {:?} vs {dur}",
                row.start,
                start,
                row.duration_years
            );
            max_diff_h = max_diff_h.max(diff_h.abs());
            assert!(
                diff_h.abs() <= 24.0,
                "ashtakavarga {lord}: start off by {diff_h} h (tolerance 24 h)"
            );
            assert!(
                (row.duration_years.unwrap() - dur).abs() < 0.06,
                "ashtakavarga {lord}: duration {:?} vs oracle {dur}",
                row.duration_years
            );
        }
        eprintln!("ashtakavarga: max start diff {max_diff_h:.3} h");
    }

    /// H1 with the real Swiss backend: planet id 9 is unsupported,
    /// so the plain dispatcher must Err for lagna-seeded systems
    /// (no silent Moon substitution), while the explicit-lagna
    /// path and non-lagna systems work.
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_plain_dispatcher_requires_lagna() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let jd_ut = 2447892.7944444446;
        for system in [
            "saptharishi",
            "tara",
            "moola",
            "karaka",
            "buddhi_gathi",
            "naisargika",
            "aayu",
            "ashtakavarga_dasha",
        ] {
            let err = graha_dasha_rows(&eph, jd_ut, 5.5, system, 1).unwrap_err();
            assert!(
                err.contains("lagna"),
                "{system}: plain dispatcher must Err on unresolved lagna: {err}"
            );
            let (_b, rows) =
                graha_dasha_rows_with_lagna(&eph, jd_ut, 5.5, system, 1, Some(355.888558)).unwrap();
            assert!(!rows.is_empty(), "{system}: explicit-lagna rows");
        }
        // Non-lagna-seeded system works via the plain dispatcher.
        let (_b, rows) = graha_dasha_rows(&eph, jd_ut, 5.5, "yogini", 1).unwrap();
        assert_eq!(rows[0].lords[0], "Jupiter");
    }

    /// Fixed-longitude stub for applicability checks (signs only
    /// matter; longitudes are frozen at the given chart).
    struct FixedStub {
        lons: [f64; 9],
    }
    impl Ephemeris for FixedStub {
        fn planet_longitude(&self, _jd_ut: f64, planet: u8) -> Result<f64, String> {
            self.lons
                .get(planet as usize)
                .copied()
                .ok_or_else(|| format!("stub: unexpected planet id {planet}"))
        }
    }

    #[test]
    fn applicability_delhi_empty_and_chennai_demo_sets() {
        // Delhi-1990 oracle: applicability_check(...) == []
        // (applicability.py:26-50; run read-only in session).
        let res = applicable_systems(&DelhiStub::new(), JD_UT, TZ, 355.888558).unwrap();
        let names: Vec<&str> = res.iter().map(|r| r.system).collect();
        assert_eq!(
            names,
            [
                "ashtottari",
                "chaturaaseeti_sama",
                "dwadasottari",
                "dwisatpathi",
                "panchottari",
                "satabdika",
                "shashtisama",
                "shattrimsa_sama",
                "shodasottari",
            ]
        );
        assert!(
            res.iter().all(|r| !r.applicable),
            "Delhi oracle applicable set is empty: {res:?}"
        );

        // Chennai demo chart from applicability.py:54 __main__
        // (1996-12-07 10:34, lagna 292.445759 Capricorn): oracle
        // returns ['ashtottari', 'chaturaaseeti_sama'].
        // Hand-check: lagna lord Saturn in Pisces(11); Rahu in
        // Virgo(5) is a quadrant of 11 and != lagna 9 -> ashtottari.
        // 10th house Libra(6) lord Venus sits in Libra -> sama.
        let chennai = FixedStub {
            lons: [
                231.565282, // Sun (Scorpio)
                186.959489, // Moon (Libra)
                145.539747, // Mars (Leo)
                249.936449, // Mercury (Sagittarius)
                265.828052, // Jupiter (Sagittarius)
                203.717133, // Venus (Libra)
                336.807276, // Saturn (Pisces)
                160.553787, // Rahu (Virgo)
                340.553787, // Ketu (Pisces)
            ],
        };
        let jd_ut_chennai = 2450424.9402777776_f64 - 5.5 / 24.0;
        let res = applicable_systems(&chennai, jd_ut_chennai, 5.5, 292.445759).unwrap();
        let applicable: Vec<&str> = res
            .iter()
            .filter(|r| r.applicable)
            .map(|r| r.system)
            .collect();
        assert_eq!(applicable, ["ashtottari", "chaturaaseeti_sama"]);
        // TODO systems never report applicable (Python has no check).
        for r in res
            .iter()
            .filter(|r| r.system == "shattrimsa_sama" || r.system == "shodasottari")
        {
            assert!(!r.applicable, "{} must be false (TODO)", r.system);
            assert!(r.condition.contains("TODO"), "{}", r.condition);
        }
    }

    #[test]
    fn applicability_errors_on_non_finite_inputs() {
        let eph = DelhiStub::new();
        assert!(applicable_systems(&eph, f64::NAN, TZ, 355.888558).is_err());
        assert!(applicable_systems(&eph, JD_UT, f64::INFINITY, 355.888558).is_err());
        assert!(applicable_systems(&eph, JD_UT, TZ, f64::NAN).is_err());
    }

    /// Completeness audit: every graha inventory name
    /// (canonical dispatcher spellings) must resolve through the
    /// plain dispatcher with the Delhi stub (which supplies the
    /// lagna via planet id 9). `applicability` is deliberately
    /// not a dispatcher system (advisory data fn, see
    /// `applicable_systems`); `vimshottari` resolves via its
    /// Module-4a alias arm.
    #[test]
    fn every_inventory_system_resolves_via_dispatcher() {
        let eph = DelhiStub::new();
        let inventory = [
            "ashtottari",
            "buddhi_gathi",
            "chathuraaseethi_sama",
            "dwadasottari",
            "dwisatpathi",
            "kaala",
            "karaka",
            "karana_chathuraaseethi_sama",
            "moola",
            "naisargika",
            "panchottari",
            "rashmi",
            "saptharishi_nakshathra",
            "shattrimsa_sama",
            "shodasottari",
            "sataatbika",
            "tara",
            "tithi_ashtottari",
            "tithi_yogini",
            "vimshottari",
            "yoga_vimsottari",
            "yogini",
            "ashtakavarga_dasha",
            "panchasvara",
        ];
        for system in inventory {
            let (_b, rows) = graha_dasha_rows(&eph, JD_UT, TZ, system, 1)
                .unwrap_or_else(|e| panic!("{system} must resolve via dispatcher: {e}"));
            assert!(!rows.is_empty(), "{system}: non-empty depth-1 rows");
            assert_eq!(rows[0].lords.len(), 1, "{system}: depth-1 tuples");
        }
    }

    /// Real-ephemeris oracle parity for Panchasvara (opt-in;
    /// deep-check from the completeness audit). Oracle (direct
    /// module call, Delhi-1990): first svara prithvi at birth,
    /// durations [1.7, 12 x9], starts advancing by fixed
    /// true-sidereal years. Requires `JHORA_EPHE_DIR` (see the
    /// fraction test above).
    #[test]
    #[ignore = "requires JHORA_EPHE_DIR pointing at PyJHora .se1 files"]
    fn real_ephemeris_panchasvara_delhi() {
        let Ok(ephe_dir) = std::env::var("JHORA_EPHE_DIR") else {
            eprintln!("skipping: JHORA_EPHE_DIR not set");
            return;
        };
        let eph = jyotish_ephem::SwissEphemeris::with_ephe_path(
            jyotish_ephem::AyanamsaMode::Lahiri,
            ephe_dir,
        );
        let jd_ut = 2447892.7944444446;
        let (_bal, rows) = panchasvara_rows(&eph, jd_ut, 5.5, 1).unwrap();
        let to_jd = |t: (i64, i64, i64, f64)| super::super::tuple_to_jd_local(t);
        // Direct-oracle flat rows (depth 1): (lord, start tuple).
        let expected: [(&str, (i64, i64, i64, f64)); 10] = [
            ("prithvi", (1990, 1, 1, 12.566666666418314)),
            ("vaayu", (1991, 9, 3, 9.358277957886457)),
            ("jala", (2003, 9, 3, 11.81324740871787)),
            ("aakaasha", (2015, 9, 3, 14.268216859549284)),
            ("agni", (2027, 9, 3, 16.723186310380697)),
            ("prithvi", (2039, 9, 3, 19.17815576121211)),
            ("vaayu", (2051, 9, 3, 21.633125212043524)),
            ("jala", (2063, 9, 4, 0.08809466287493706)),
            ("aakaasha", (2075, 9, 4, 2.5430641137063503)),
            ("agni", (2087, 9, 4, 4.998033564537764)),
        ];
        assert_eq!(rows.len(), expected.len());
        let mut max_diff_h = 0.0_f64;
        for (row, &(lord, start)) in rows.iter().zip(expected.iter()) {
            assert_eq!(row.lords[0], lord, "panchasvara lord sequence");
            let diff_h = (to_jd(row.start) - to_jd(start)) * 24.0;
            eprintln!(
                "panchasvara {lord}: start {:?} vs oracle {:?} (diff {diff_h:.3} h)",
                row.start, start
            );
            max_diff_h = max_diff_h.max(diff_h.abs());
            assert!(
                diff_h.abs() <= 24.0,
                "panchasvara {lord}: start off by {diff_h} h (tolerance 24 h)"
            );
        }
        assert_eq!(rows[0].duration_years, Some(1.7));
        assert!(rows[1..].iter().all(|r| r.duration_years == Some(12.0)));
        eprintln!("panchasvara: max start diff {max_diff_h:.3} h");
    }

    /// Chart from one placement per sign (planet index 9 = lagna),
    /// degrees are mid-sign so sign_of is unambiguous.
    fn chart_from_signs(signs: [usize; 10]) -> Chart {
        let mut lons = [0.0f64; 9];
        for (planet, &sign) in signs.iter().take(9).enumerate() {
            lons[planet] = sign as f64 * 30.0 + 15.0;
        }
        Chart::new(lons, signs[9] as f64 * 30.0 + 15.0)
    }

    #[test]
    fn stronger_planet_scorpio_mars_ketu_matches_oracle() {
        // Python oracle (read-only direct house.py probe in session,
        // `house._stronger_planet_new` with the constructed chart
        // h = [L, Sun, Moon, Mercury, Jupiter, Venus, Saturn, Ketu,
        // Rahu, -, -, Mars], i.e. Mars in Pisces (dual) vs Ketu in
        // Scorpio (exalted, fixed)):
        //   _stronger_planet_new(h, 2, 8) -> 2  (Mars)
        //   _stronger_planet_new(h, 8, 2) -> 2  (Mars)
        // Both orders pick Mars through the Basic Rahu/Ketu rule
        // (house.py:482-487): Ketu sits in its lord house Scorpio
        // (`houses_of_rahu_kethu[8] = 7`) while Mars is elsewhere.
        // The Rule-3 dead-branch cell proper (exalted planet2 after
        // a Rule-2 tie, no basic-rule shortcut) is covered by
        // `stronger_planet_rule3_dead_branch_exalted_planet2`.
        // signs (planet order Sun, Moon, Mars, Mercury, Jupiter,
        // Venus, Saturn, Rahu, Ketu, then lagna): Sun Taurus(1),
        // Moon Gemini(2), Mars Pisces(11), Mercury Cancer(3),
        // Jupiter Leo(4), Venus Virgo(5), Saturn Libra(6),
        // Rahu Sagittarius(8), Ketu Scorpio(7), Lagna Aries(0).
        let chart = chart_from_signs([1, 2, 11, 3, 4, 5, 6, 8, 7, 0]);
        assert_eq!(chart.stronger_planet(2, 8), 2, "Mars over Ketu");
        assert_eq!(chart.stronger_planet(8, 2), 2, "Mars over Ketu (reversed)");
    }

    #[test]
    fn stronger_planet_rule3_dead_branch_exalted_planet2() {
        // Python oracle (read-only direct house.py probe in session,
        // `house._stronger_planet_new` with h = [Moon, -, Mercury,
        // Jupiter, L, Venus, Saturn, Rahu, Ketu, Mars, -, Sun], i.e.
        // Sun in Pisces (dual, strength 3) vs Jupiter in Cancer
        // (exalted, movable), Rule-1 and Rule-2 tied):
        //   _stronger_planet_new(h, 0, 4) -> 0  (Sun, via Rule-4)
        //   _stronger_planet_new(h, 4, 0) -> 4  (Jupiter, live
        //     Rule-3 first clause s1 > s2)
        // house.py:546-549's second clause compares s2 > s2 and is
        // dead, so the exalted planet2 never wins there; the buggy
        // `s2 > s1` port would have returned Jupiter for (0, 4).
        // signs: Moon Aries(0), Mercury Gemini(2), Jupiter Cancer(3),
        // Venus Virgo(5), Saturn Libra(6), Rahu Scorpio(7), Ketu
        // Sagittarius(8), Mars Capricorn(9), Sun Pisces(11),
        // Lagna Leo(4).
        let chart = chart_from_signs([11, 0, 9, 2, 3, 5, 6, 7, 8, 4]);
        assert_eq!(chart.stronger_planet(0, 4), 0, "Sun via Rule-4");
        assert_eq!(chart.stronger_planet(4, 0), 4, "Jupiter via live Rule-3");
    }

    #[test]
    fn event_seed_lord_tables_match_exact_core() {
        for t in 1..=30i64 {
            assert_eq!(
                lord_for_tithi(t),
                Some(jyotish_core::exact_dasha::tithi_seed_lord(t as u64) as u8),
                "tithi {t}"
            );
            assert_eq!(
                lord_for_tithi(t),
                Some(jyotish_core::exact_dasha::event_seed_lord(0, t as u64) as u8)
            );
        }
        for k in 1..=60i64 {
            assert_eq!(
                lord_for_karana(k),
                Some(jyotish_core::exact_dasha::karana_seed_lord(k as u64) as u8),
                "karana {k}"
            );
        }
        for y in 1..=27i64 {
            assert_eq!(
                lord_for_yoga(y),
                Some(jyotish_core::exact_dasha::yoga_seed_lord(y as u64) as u8),
                "yoga {y}"
            );
        }
        for invalid in [-1i64, 0, 31, 100] {
            assert_eq!(lord_for_tithi(invalid), None, "tithi {invalid}");
        }
        for invalid in [-1i64, 0, 61, 100] {
            assert_eq!(lord_for_karana(invalid), None, "karana {invalid}");
        }
        for invalid in [-1i64, 0, 28, 100] {
            assert_eq!(lord_for_yoga(invalid), None, "yoga {invalid}");
        }
    }

    #[test]
    fn py_round_matches_python_half_even_edge_cases() {
        let cases: &[(f64, i32, f64)] = &[
            (2.5, 0, 2.0),
            (3.5, 0, 4.0),
            (-2.5, 0, -2.0),
            (-1.5, 0, -2.0),
            (-0.5, 0, -0.0),
            (-0.4, 0, -0.0),
            (-0.4, 2, -0.4),
            (1.25, 1, 1.2),
            (1.35, 1, 1.4),
            (1.005, 2, 1.0),
            (2.675, 2, 2.67),
            (2.685, 2, 2.69),
            (123.456789012345, 8, 123.45678901),
            (0.1, 2, 0.1),
            (1e16, 2, 1e16),
            (5.0, 2, 5.0),
            (0.0, 2, 0.0),
            (-0.0, 2, -0.0),
        ];
        for &(x, digits, expected) in cases {
            let got = py_round(x, digits);
            assert_eq!(
                got.to_bits(),
                expected.to_bits(),
                "py_round({x:?}, {digits}) = {got:?}, expected {expected:?}"
            );
        }
        assert_eq!(py_round(f64::NAN, 2).is_nan(), true);
        assert_eq!(py_round(f64::INFINITY, 2), f64::INFINITY);
        assert_eq!(py_round(f64::NEG_INFINITY, 2), f64::NEG_INFINITY);

        // Broad sweep against the exact decimal-formatting path the
        // arithmetic implementation replaces (digits used by callers).
        let mut state: u64 = 0x9e3779b97f4a7c15;
        for i in 0..2000 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let raw = ((state >> 11) as f64 / (1u64 << 53) as f64) * 240.0 - 40.0;
            let x = if i % 17 == 0 { raw * 1e-4 } else { raw };
            let digits = (i % 9) as i32;
            let expected: f64 = format!("{x:.*}", digits as usize).parse().unwrap();
            let got = py_round(x, digits);
            assert_eq!(
                got.to_bits(),
                expected.to_bits(),
                "py_round({x:?}, {digits}) = {got:?}, format expected {expected:?}"
            );
        }
    }
}
