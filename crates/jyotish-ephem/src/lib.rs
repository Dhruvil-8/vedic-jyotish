//! Ephemeris backend trait + Swiss Ephemeris implementation.
//!
//! SPDX-License-Identifier: AGPL-3.0-or-later
//!
//! The real backend wraps the Swiss Ephemeris C library (Astrodienst,
//! AGPL-3.0 / commercial dual license; vendored C sources v2.10.03) via
//! the `sweph-sys` raw FFI bindings crate. (The `swiss-ephemeris` crate
//! name does not exist on crates.io; `sweph-sys` 0.3 is the raw FFI
//! layer of the `sweph` crate pair. The safe `sweph` wrapper only
//! exposes five ayanamsa modes and does not make a
//! configure-then-compute sequence atomic. The vendored `swiss-eph`
//! crate — the same Swiss Ephemeris C v2.10.03 sources — was another
//! suitable candidate: its safe layer drops the returned `iflag`
//! (and is currently disabled in that copy), but its raw FFI layer
//! publicly exposes `swe_calc_ut` returning `iflag`, plus the full
//! `SE_SIDM_*` constants, so a wrapper like this one could rely on it
//! too. `sweph-sys` was chosen for minimal surface and direct raw
//! flags control, not because `swiss-eph` cannot expose `iflag`. This
//! crate uses the raw bindings with its own process-wide lock — see
//! "Thread safety" below.)
//!
//! [`SwissEphemeris`] returns *sidereal* longitudes (`FLG_SIDEREAL`
//! with the ayanamsa mode fixed at construction) for every mode except
//! [`AyanamsaMode::Tropical`], matching PyJHora's
//! `drik.sidereal_longitude` calls, which use
//! `FLG_SWIEPH | FLG_SIDEREAL | FLG_TRUEPOS | FLG_SPEED`.
//! [`AyanamsaMode::Tropical`] instead matches the intended PyJHora
//! Tropical flag handling: no `SE_SIDM_*` mode is set, planet calls use
//! `FLG_SWIEPH | FLG_SPEED` (PyJHora deliberately omits `FLG_TRUEPOS`
//! in `drik.sidereal_longitude`'s `const._TROPICAL_MODE` branch), and
//! `swe_houses_ex` is called with `FLG_SWIEPH` only so the ascendant is
//! tropical as well.
//!
//! Node mode defaults to mean node (`SE_MEAN_NODE`) — the historical
//! default of every pre-existing constructor, unchanged. True-node
//! profiles (service `node_type=True`, up to ~1.7° difference) are
//! covered when `NodeMode::True` is selected explicitly (see
//! `SwissEphemeris::with_ephe_path_and_node` /
//! `SwissEphemeris::with_node_mode`); Ketu remains Rahu+180° in both
//! modes.
//!
//! # Thread safety / global state caveat
//!
//! The Swiss Ephemeris C library keeps its sidereal mode
//! (`swe_set_sid_mode`), ephemeris path (`swe_set_ephe_path`), open file
//! handles and caches in *process-global* state; it is not thread-safe.
//! A `SwissEphemeris` instance's ayanamsa/path settings are therefore
//! global state in the C library, whatever the Rust struct suggests.
//!
//! This module serializes every configure-then-compute sequence behind
//! one process-wide `Mutex` (the analogue of the Python service's
//! `COMPUTE_LOCK`), applying the instance's settings when they differ
//! from the C library's current globals (the path and sidereal mode are
//! cached, because re-applying `swe_set_ephe_path` flushes every open
//! ephemeris file), so concurrent `planet_longitude` calls through this
//! crate cannot interleave a settings change with another instance's
//! calculation.
//! Nevertheless callers must serialize *profile switches*: do not run
//! two different ayanamsa profiles from different threads expecting
//! them to coexist, and do not call the C library through any other
//! binding/process copy concurrently — the lock only covers calls made
//! through this crate.
//!
//! # Feature split
//!
//! The default `swiss` feature links `sweph-sys` and provides
//! [`SwissEphemeris`]. `--no-default-features` is the FFI-free build:
//! it carries the [`Ephemeris`] trait, the ayanamsa/node enums, the
//! plain data structs and the optional `houses`/`rise_set_hindu`
//! capabilities, with no C dependency. That is the build used by
//! `wasm32` and by external backends (a JS Swiss provider, a remote
//! service, test stubs).

#[cfg(feature = "swiss")]
use std::ffi::{c_char, CString};
#[cfg(feature = "swiss")]
use std::path::{Path, PathBuf};
#[cfg(feature = "swiss")]
use std::sync::{Arc, Mutex, MutexGuard};

/// Source of planetary longitudes (sidereal, degrees 0..360).
pub trait Ephemeris {
    /// Planet IDs follow the engine convention: 0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu.
    fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String>;

    /// Sidereal longitude speed in degrees/day for `planet` at
    /// `jd_ut` (negative = retrograde). Backends with exact speeds
    /// override this (the Swiss backend returns the C library's
    /// `FLG_SPEED` value, matching PyJHora's `_planet_speed_info`
    /// xx[3], drik.py:388-411). The default implementation estimates
    /// the speed by a central difference of [`Self::planet_longitude`]
    /// over ±0.5 day, unwrapped to [-180, 180) degrees so retrograde
    /// motion keeps its sign; it is exact for linear motion and an
    /// approximation (~1e-3 deg/day for Sun/Moon) otherwise. Existing
    /// implementors therefore compile unchanged and keep working.
    fn planet_longitude_speed_deg_day(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        let before = self.planet_longitude(jd_ut - 0.5, planet)?;
        let after = self.planet_longitude(jd_ut + 0.5, planet)?;
        if !before.is_finite() || !after.is_finite() {
            return Err(format!(
                "ephemeris returned non-finite longitude for planet {planet} near JD(UT) {jd_ut}"
            ));
        }
        // Span is exactly 1 day, so the unwrapped difference is the
        // speed in deg/day.
        Ok((after - before + 180.0).rem_euclid(360.0) - 180.0)
    }

    /// Longitude (degrees 0..360) and speed (degrees/day) for `planet`
    /// at `jd_ut` in one backend call when supported. The default
    /// composes the two methods above; the Swiss backend overrides it
    /// to use the single `swe_calc_ut` result, which already carries
    /// both fields. The solar-crossing solver uses this to halve the
    /// FFI calls behind every Vimshottari boundary.
    fn planet_longitude_and_speed(&self, jd_ut: f64, planet: u8) -> Result<(f64, f64), String> {
        let lon = self.planet_longitude(jd_ut, planet)?;
        let speed = self.planet_longitude_speed_deg_day(jd_ut, planet)?;
        Ok((lon, speed))
    }

    /// Optional exact apparent sunrise/sunset (upper limb + standard
    /// refraction), seeded at a UT Julian day. `None` means the backend
    /// cannot provide an exact apparent event (the panchanga layer then
    /// falls back to its altitude solver); `Some(Ok(None))` means the
    /// event is circumpolar on that date. The Swiss backend delegates to
    /// `swe_rise_trans` with `RiseSetOptions::standard()`.
    fn rise_set_apparent(
        &self,
        _jd_ut_seed: f64,
        _rising: bool,
        _lat_deg: f64,
        _lon_deg: f64,
        _elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        None
    }

    /// Optional sidereal/tropical house calculation. `None` means the
    /// backend cannot compute houses; callers fall back to their
    /// documented approximation. `Some(Ok(..))` carries the same
    /// [`HousesResult`] shape the Swiss backend returns. The Swiss
    /// implementation delegates to `swe_houses_ex` with the instance's
    /// ayanamsa mode, exactly as `SwissEphemeris::houses` does.
    ///
    /// `hsys` is the Swiss house-system byte (`b'P'` Placidus, `b'K'`
    /// Koch, `b'A'` equal, ...). Implementations that do not support a
    /// system should return `Some(Err(..))` rather than silently
    /// substituting Placidus.
    fn houses(
        &self,
        _jd_ut: f64,
        _lat_deg: f64,
        _lon_deg: f64,
        _hsys: u8,
    ) -> Option<Result<HousesResult, String>> {
        None
    }

    /// Optional apparent rise/set for any supported body (0=Sun, 1=Moon,
    /// ...). `None` means the backend cannot provide it; the Sun-only
    /// [`Self::rise_set_apparent`] remains for backward compatibility.
    fn rise_set_apparent_body(
        &self,
        _jd_ut_seed: f64,
        _body: u8,
        _rising: bool,
        _lat_deg: f64,
        _lon_deg: f64,
        _elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        None
    }

    /// Optional ayanamsa value (degrees) for this backend's configured
    /// sidereal mode at `jd_ut`; `None` means callers use their documented
    /// fallback (the linear Lahiri approximation).
    fn ayanamsa_deg(&self, _jd_ut: f64) -> Option<f64> {
        None
    }

    /// Optional ayanamsa (degrees) at `jd_ut` for another sidereal mode,
    /// used when a single request carries per-side profiles (compatibility
    /// birth sides). `None` means the backend cannot evaluate another mode.
    fn ayanamsa_deg_for_mode(&self, _jd_ut: f64, _mode: AyanamsaMode) -> Option<f64> {
        None
    }

    /// Optional exact rise/set with PyJHora drik's Hindu-rising flags
    /// (`SE_BIT_HINDU_RISING`), for any body the backend supports.
    /// `body` follows the engine planet convention (0=Sun, 1=Moon,
    /// 2=Mars, ...). `None` means unsupported; `Some(Ok(None))` means
    /// circumpolar. This is the capability the panchanga/sphuta exact
    /// tiers use, so a JS/Android backend can provide parity-grade
    /// rise/set without exposing Swiss-specific types.
    fn rise_set_hindu(
        &self,
        _jd_ut_seed: f64,
        _body: u8,
        _rising: bool,
        _lat_deg: f64,
        _lon_deg: f64,
        _elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        None
    }
}

/// Placeholder used until the Swiss Ephemeris FFI backend is wired.
pub struct UnimplementedEphemeris;

impl Ephemeris for UnimplementedEphemeris {
    fn planet_longitude(&self, _jd_ut: f64, _planet: u8) -> Result<f64, String> {
        Err("ephemeris backend not yet wired (Swiss Ephemeris FFI pending)".to_string())
    }
}

/// Ayanamsa (sidereal mode) selection. Sidereal variants map to Swiss
/// Ephemeris `SE_SIDM_*` constants (`swe_set_sid_mode`); Tropical has
/// no C sidereal mode.
///
/// True-Lahiri is deliberately **not** a variant: the vendored Swiss
/// Ephemeris v2.10.03 C header (`swephexp.h`) has no
/// `SE_SIDM_TRUE_LAHIRI`; its Lahiri family is `SE_SIDM_LAHIRI` (1),
/// `SE_SIDM_LAHIRI_1940` (43), `SE_SIDM_LAHIRI_VP285` (44) and
/// `SE_SIDM_LAHIRI_ICRC` (46), all non-true Lahiri variants. PyJHora's
/// `TRUE_LAHIRI` config string is an alias for `SIDM_TRUE_CITRA`
/// (`jhora/const.py`: `"TRUE_LAHIRI": swe.SIDM_TRUE_CITRA`), so a
/// caller needing that profile should select [`AyanamsaMode::TrueChitra`]
/// rather than inventing a distinct mode.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AyanamsaMode {
    /// Tropical positions: no `SE_SIDM_*` mode and no `SEFLG_SIDEREAL`
    /// flag, in both planet calculations and `swe_houses_ex`.
    ///
    /// The intended PyJHora Tropical flag handling is mirrored:
    /// planets use `FLG_SWIEPH | FLG_SPEED` (no `FLG_TRUEPOS`, unlike
    /// the sidereal `PLANET_FLAGS`) and houses use `FLG_SWIEPH` only
    /// (`drik.sidereal_longitude` drik.py:328-331; `drik.ascendant`,
    /// drik.py:1727-1731).
    ///
    /// Read-only service note: `app/service.py` `setup_profile`'s
    /// tropical branch calls `drik.set_tropical_planets()` and sets
    /// `const._TROPICAL_MODE = True` only inside the `except` path
    /// (service.py:98-102), while `drik.set_tropical_planets()` itself
    /// only swaps `planet_list` (drik.py:148-150). The hosted Python
    /// service may therefore not actually activate drik's
    /// `_TROPICAL_MODE` branches. This Rust mode implements the
    /// intended no-SIDEREAL semantics rather than reproducing that
    /// orchestration bug.
    Tropical,
    /// Fagan/Bradley (`SE_SIDM_FAGAN_BRADLEY`, the C library default if
    /// no mode is ever set).
    FaganBradley,
    /// Lahiri (`SE_SIDM_LAHIRI`).
    #[default]
    Lahiri,
    /// Raman (`SE_SIDM_RAMAN`).
    Raman,
    /// Krishnamurti / KP (`SE_SIDM_KRISHNAMURTI`).
    Kp,
    /// Yukteshwar (`SE_SIDM_YUKTESHWAR`).
    Yukteshwar,
    /// True Chitra (`SE_SIDM_TRUE_CITRA`). This is also what PyJHora
    /// calls `TRUE_LAHIRI` in its config mapping; Swiss has no separate
    /// true-Lahiri mode.
    TrueChitra,
    /// True Pushya (`SE_SIDM_TRUE_PUSHYA`).
    TruePushya,
    /// Surya Siddhanta (`SE_SIDM_SURYASIDDHANTA`, C value 21).
    ///
    /// Note: Swiss also has `SE_SIDM_SURYASIDDHANTA_MSUN` (22), and
    /// PyJHora's library exposes it as the distinct mode string
    /// `SURYASIDDHANTA_MSUN` (`jhora/const.py`,
    /// `available_ayanamsa_modes`); the hosted `app/service.py`
    /// `AYANAMSA_MAP` does not list it (only `suryasiddhanta` -> 21).
    /// It is a distinct C mode, but this enum does not expose it; add
    /// a separate variant if that profile must be surfaced.
    SuryaSiddhanta,
    /// SS Citra (`SE_SIDM_SS_CITRA`, C value 26).
    SsCitra,
    /// Ushashashi (`SE_SIDM_USHASHASHI`, C value 4).
    Ushashashi,
    /// Surya Siddhanta with mean Sun (`SE_SIDM_SURYASIDDHANTA_MSUN`, 22).
    SuryaSiddhantaMsun,
    /// Aryabhata (`SE_SIDM_ARYABHATA`, C value 23).
    Aryabhata,
    /// Aryabhata with mean Sun (`SE_SIDM_ARYABHATA_MSUN`, C value 24).
    AryabhataMsun,
    /// SS Revati (`SE_SIDM_SS_REVATI`, C value 25).
    SsRevati,
    /// True Revati (`SE_SIDM_TRUE_REVATI`, C value 28).
    TrueRevati,
    /// True Mula (`SE_SIDM_TRUE_MULA`, C value 35).
    TrueMula,
    /// Krishnamurti VP291 / PyJHora ``KP-SENTHIL``
    /// (`SE_SIDM_KRISHNAMURTI_VP291`, C value 45).
    KpSenthil,
}

impl AyanamsaMode {
    /// Raw Swiss Ephemeris sidereal-mode integer for `swe_set_sid_mode`,
    /// or `None` for [`AyanamsaMode::Tropical`], which has no C
    /// sidereal mode (`SEFLG_TROPICAL` is 0; no `swe_set_sid_mode`
    /// call is made for it).
    ///
    /// Values are the `SE_SIDM_*` constants from the vendored
    /// `swephexp.h`. The `sweph-sys` crate exports constants for
    /// FaganBradley, Lahiri, Raman and Kp; the remaining values are the
    /// documented C constants, which the vendored C library accepts
    /// regardless. Confirmed header values: SURYASIDDHANTA 21,
    /// SURYASIDDHANTA_MSUN 22, SS_CITRA 26; there is no TRUE_LAHIRI
    /// define (LAHIRI family: 1, 43, 44, 46).
    pub fn swe_sid_mode(&self) -> Option<i32> {
        match self {
            AyanamsaMode::Tropical => None,
            // SE_SIDM_FAGAN_BRADLEY (0), SE_SIDM_LAHIRI (1),
            // SE_SIDM_RAMAN (3), SE_SIDM_KRISHNAMURTI (5). Kept as
            // literals so this mapping compiles in the FFI-free build;
            // the values are the stable C constants from swephexp.h.
            AyanamsaMode::FaganBradley => Some(0),
            AyanamsaMode::Lahiri => Some(1),
            AyanamsaMode::Raman => Some(3),
            AyanamsaMode::Kp => Some(5),
            // SE_SIDM_YUKTESHWAR
            AyanamsaMode::Yukteshwar => Some(7),
            // SE_SIDM_TRUE_CITRA (also PyJHora's "TRUE_LAHIRI" alias)
            AyanamsaMode::TrueChitra => Some(27),
            // SE_SIDM_TRUE_PUSHYA
            AyanamsaMode::TruePushya => Some(29),
            // SE_SIDM_SURYASIDDHANTA
            AyanamsaMode::SuryaSiddhanta => Some(21),
            // SE_SIDM_SS_CITRA
            AyanamsaMode::SsCitra => Some(26),
            // Remaining PyJHora `const.available_ayanamsa_modes`
            // Swiss constants (pyswisseph 2.10.03 / swephexp.h).
            AyanamsaMode::Ushashashi => Some(4),
            AyanamsaMode::SuryaSiddhantaMsun => Some(22),
            AyanamsaMode::Aryabhata => Some(23),
            AyanamsaMode::AryabhataMsun => Some(24),
            AyanamsaMode::SsRevati => Some(25),
            AyanamsaMode::TrueRevati => Some(28),
            AyanamsaMode::TrueMula => Some(35),
            AyanamsaMode::KpSenthil => Some(45),
        }
    }

    /// True for [`AyanamsaMode::Tropical`]: the planet and house flag
    /// builders omit `SEFLG_SIDEREAL`, and no sidereal mode is set.
    pub fn is_tropical(&self) -> bool {
        matches!(self, AyanamsaMode::Tropical)
    }
}

/// Lunar-node mode for Rahu/Ketu (planet IDs 7/8): which Swiss
/// Ephemeris body the node longitude is taken from. Mirrors the
/// service profile's `node_type` (`app/service.py: setup_profile`).
///
/// Selection is by **body id**, exactly as in PyJHora — there is no
/// true-node flag bit: service `_node_longitude` uses
/// `swe.TRUE_NODE` vs `swe.MEAN_NODE`, and `drik.set_planet_list`
/// builds its planet list with `swe_rahu = swe.TRUE_NODE if
/// set_rahu_ketu_as_true_nodes else swe.MEAN_NODE`. Ketu is always
/// Rahu+180° (mod 360) in both modes (service `longs["Ketu"] =
/// (rahu + 180) % 360`; drik `ketu = lambda rahu: (rahu + 180) % 360`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NodeMode {
    /// Mean node (`SE_MEAN_NODE`, body 10) — the historical default of
    /// every constructor that predates this enum; behaviour for
    /// existing callers is bit-identical.
    #[default]
    Mean,
    /// True node (`SE_TRUE_NODE`, body 11) — service profile
    /// `node_type=True`. Differs from the mean node by up to ~1.8°
    /// over the year (daily scan of 1990: max |true−mean| ≈ 1.82°).
    True,
}

/// Ephemeris source actually used for a calculation, decoded from the
/// `SEFLG_EPHMASK` bits of the `iflag` returned by `swe_calc_ut`.
///
/// Swiss Ephemeris silently substitutes the analytical Moshier
/// ephemeris when the requested `.se1` files cannot be found; this
/// enum (via [`SwissEphemeris::last_source`] /
/// [`SwissEphemeris::planet_longitude_strict`]) makes that substitution
/// observable instead of silent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EphemerisSource {
    /// Swiss Ephemeris data files (`SEFLG_SWIEPH` bit).
    SwissEph,
    /// Built-in Moshier analytical ephemeris (`SEFLG_MOSEPH` bit) —
    /// substituted silently by the C library when no `.se1` files
    /// were found at the configured ephemeris path.
    Moshier,
    /// Any other masked source bits (raw `ret & SEFLG_EPHMASK` value,
    /// e.g. `SEFLG_JPLEPH`), preserved verbatim for diagnosis.
    Other(u16),
}

#[cfg(feature = "swiss")]
impl EphemerisSource {
    /// Decode the returned `iflag` from `swe_calc_ut` into a source,
    /// masking with `SEFLG_EPHMASK` exactly as the tests/callers do.
    fn from_returned_iflag(rc: i32) -> Self {
        let masked = rc & sweph_sys::SEFLG_EPHMASK;
        if masked == sweph_sys::SEFLG_SWIEPH {
            EphemerisSource::SwissEph
        } else if masked == sweph_sys::SEFLG_MOSEPH {
            EphemerisSource::Moshier
        } else {
            EphemerisSource::Other(masked as u16)
        }
    }
}

/// Result of a Swiss Ephemeris house calculation
/// (`swe_houses_ex`): longitudes in degrees `0..360`, sidereal or
/// tropical under this instance's [`AyanamsaMode`] (node mode is
/// irrelevant to houses).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HousesResult {
    /// Ascendant (`ascmc[0]` from the C library) — always the
    /// ascendant proper, even for systems whose cusp 1 differs from
    /// it (e.g. Vehlow `V`, axial `X`, horizon `H`, Morinus `M`).
    pub ascendant_deg: f64,
    /// Midheaven / MC (`ascmc[1]`).
    pub mc_deg: f64,
    /// House cusps 1..=12 in order (`cusps_deg[0]` is cusp 1, i.e.
    /// C `cusp[1]`; for Placidus/Koch/equal systems cusp 1 equals
    /// `ascendant_deg`). This is the `[f64; 12]` shape jyotish-chart's
    /// `bhava_spans_from_kp_cusps`/`bhava_spans_from_mids` consume
    /// from a `houses_ex(..., 'P')` caller (`drik.bhaava_madhya_kp` /
    /// `bhaava_madhya_swe` return exactly this list).
    pub cusps_deg: [f64; 12],
}

/// Planetary phenomenon values from `swe_pheno_ut` (vendored C
/// `swe_pheno`, swecl.c) - only the fields the C `attr[20]` array
/// actually provides, by index:
///
/// - `attr[0]` phase angle (earth-planet-sun), degrees;
/// - `attr[1]` illumination fraction of the disc;
/// - `attr[2]` elongation of the planet, degrees;
/// - `attr[3]` apparent **diameter** of the disc, degrees
///   (diameter, not semi-diameter);
/// - `attr[4]` apparent magnitude;
/// - `attr[5]` geocentric horizontal parallax, degrees
///   (Moon only; 0.0 for other bodies).
///
/// `attr[6..20]` are always zeroed and carry no values. The C
/// function provides no distance or speeds (those are `swe_calc_ut`
/// `xx[2]`/`xx[3..5]`, exposed via `planet_position`/`planet_speed`).
/// C exclusion rules matter when reading zeros: for the Sun,
/// phase/illumination/elongation are not computed (0.0); for the
/// nodes and apogees, phase/illumination/diameter/magnitude are not
/// computed (0.0) but elongation is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Phenomenon {
    /// Phase angle (earth-planet-sun), degrees (`attr[0]`).
    pub phase_angle_deg: f64,
    /// Illuminated fraction of the disc, 0..1 (`attr[1]`).
    pub illumination_fraction: f64,
    /// Elongation from the Sun, degrees (`attr[2]`).
    pub elongation_deg: f64,
    /// Apparent diameter of the disc, degrees (`attr[3]`).
    pub apparent_diameter_deg: f64,
    /// Apparent magnitude (`attr[4]`; 0.0 where the C library
    /// computes none, e.g. nodes).
    pub apparent_magnitude: f64,
    /// Geocentric horizontal parallax, degrees (`attr[5]`;
    /// Moon only, 0.0 otherwise).
    pub horizontal_parallax_deg: f64,
}

/// Eclipse type flags decoded from the `retflag` bitmask returned by
/// the eclipse search functions (`SE_ECL_*` bits; for local solar
/// searches the raw value also carries visibility bits such as
/// `SE_ECL_VISIBLE`, preserved verbatim in `raw_bits`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EclipseType {
    /// `SE_ECL_TOTAL` — total eclipse.
    pub total: bool,
    /// `SE_ECL_ANNULAR` — annular eclipse.
    pub annular: bool,
    /// `SE_ECL_ANNULAR_TOTAL` — hybrid (annular-total) eclipse.
    pub hybrid: bool,
    /// `SE_ECL_PARTIAL` — partial eclipse.
    pub partial: bool,
    /// `SE_ECL_PENUMBRAL` — penumbral (lunar) eclipse.
    pub penumbral: bool,
    /// `SE_ECL_CENTRAL` — central eclipse.
    pub central: bool,
    /// `SE_ECL_NONCENTRAL` — non-central eclipse.
    pub noncentral: bool,
    /// Full raw `retflag` value returned by the C library.
    pub raw_bits: i32,
}

#[cfg(feature = "swiss")]
impl EclipseType {
    fn from_retflag(rc: i32) -> Self {
        EclipseType {
            total: rc & sweph_sys::SE_ECL_TOTAL != 0,
            annular: rc & sweph_sys::SE_ECL_ANNULAR != 0,
            hybrid: rc & sweph_sys::SE_ECL_ANNULAR_TOTAL != 0,
            partial: rc & sweph_sys::SE_ECL_PARTIAL != 0,
            penumbral: rc & sweph_sys::SE_ECL_PENUMBRAL != 0,
            central: rc & sweph_sys::SE_ECL_CENTRAL != 0,
            noncentral: rc & sweph_sys::SE_ECL_NONCENTRAL != 0,
            raw_bits: rc,
        }
    }
}

/// Eclipse times found by a forward search, as Julian days (UT).
///
/// `times_jd_ut` layout depends on the search that produced it:
/// - solar global: `[begin, maximum, end]` =
///   C `tret[2], tret[0], tret[3]` (first/last partial contact);
/// - solar local: `[first_contact, maximum, fourth_contact]` =
///   C `tret[1], tret[0], tret[4]` (the slots `eclipse.py` uses for
///   local solar, eclipse.py:135);
/// - lunar: `[penumbral_begin, partial_begin, maximum, partial_end,
///   penumbral_end]` = C `tret[6], tret[2], tret[0], tret[3], tret[7]`
///   (eclipse.py:190-194,203-207 slot selection; note this API returns
///   the raw UT values - PyJHora's local-calendar conversion and its
///   lunar-maximum timezone quirk noted at service.py:956-958 are
///   deliberately not replicated here).
///
/// Eclipse searches do not update `last_source`: their `retflag`
/// carries eclipse-type bits, not ephemeris-source bits, and any
/// internal Moshier substitution inside the C search (Sun/Moon
/// positions) is not observable through this API — configure the
/// ephemeris path (`with_ephe_path`) when file-backed precision
/// matters.
#[derive(Debug, Clone, PartialEq)]
pub struct EclipseTimes {
    /// Decoded eclipse type flags.
    pub eclipse_type: EclipseType,
    /// Contact/maximum times as Julian days (UT), layout per above.
    pub times_jd_ut: Vec<f64>,
}

/// Solar-eclipse magnitude values from the `attr[20]` out-array of a
/// **local** solar search (`swe_sol_eclipse_when_loc`), which is the
/// only eclipse-when function in C with an `attr` out-parameter (the
/// global solar search has none; lunar magnitudes come from the
/// separate `swe_lun_eclipse_how` binding, see [`LunarEclipseMagnitude`]).
///
/// Indices per the C doc block at vendored `swecl.c:2004-2017`:
/// `attr[0]` = fraction of the solar diameter covered by the Moon
/// (for total/annular eclipses this is the IMCCE-style magnitude, a
/// diameter ratio, so it can exceed 1.0); `attr[8]` = magnitude
/// according to NASA (equal to `attr[0]` for partial eclipses and to
/// the lunar/solar diameter ratio `attr[1]` for annular and total
/// ones). Both are taken verbatim from the C array; `raw_attr`
/// preserves all 20 slots (indices 0..=10 documented by C, 11..=19
/// zeroed).
///
/// Contract note: PyJHora's service does **not** expose eclipse
/// magnitudes at all - `eclipse.py` discards the attr array
/// (`retflag, tret, _ = swe.sol_eclipse_when_loc(...)`,
/// eclipse.py:132) and `next_eclipse` returns only type strings and
/// times (service.py:937-981). These fields are therefore an additive
/// extension beyond hosted parity; `jyotish-eclipse` may adopt them
/// to fill its `magnitude` slot without affecting any existing
/// endpoint contract.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EclipseMagnitude {
    /// IMCCE-style magnitude (`attr[0]`; may exceed 1.0 for
    /// total/annular eclipses because it is a diameter ratio).
    pub imcce: Option<f64>,
    /// NASA-style magnitude (`attr[8]`; equals `attr[0]` for partial
    /// eclipses and the diameter ratio `attr[1]` for annular/total).
    pub nasa: Option<f64>,
    /// Raw `attr[20]` array exactly as returned by the C library.
    pub raw_attr: [f64; 20],
}

#[cfg(feature = "swiss")]
impl EclipseMagnitude {
    /// Build from a validated `attr` array: both magnitude slots are
    /// defined for every successful local solar search, so they are
    /// populated unconditionally (the `Option` shape leaves room for
    /// future sources where a slot may be undefined).
    fn from_attr(raw_attr: [f64; 20]) -> Self {
        EclipseMagnitude {
            imcce: Some(raw_attr[0]),
            nasa: Some(raw_attr[8]),
            raw_attr,
        }
    }
}

/// Lunar-eclipse magnitude/attribute values from the `attr[20]`
/// out-array of `swe_lun_eclipse_how`, evaluated at a supplied peak
/// time (`jd_ut_peak`) with no observer position.
///
/// Index mapping per the vendored C doc block at `swecl.c:3172-3187`
/// and the implementation at `swecl.c:3317-3361`:
/// - `attr[0]` umbral magnitude at the instant (`0.0` outside the
///   umbra or for penumbral-only eclipses);
/// - `attr[1]` penumbral magnitude (can be negative when the Moon is
///   far from the penumbra; only returned to callers on an eclipse);
/// - `attr[4]`, `attr[5]`, `attr[6]` lunar azimuth / true altitude /
///   apparent altitude; these require a non-NULL `geopos` in C and are
///   therefore all `0.0` for this API (which passes NULL, no
///   observer), preserved in `raw_attr`;
/// - `attr[7]` angular distance of the Moon from opposition, degrees;
/// - `attr[8]` duplicate of the umbral magnitude (`attr[0]`), per C;
/// - `attr[9]` saros series number, `attr[10]` saros member number
///   (`-99999999.0` in both when the C saros table has no match);
/// - `attr[2]`, `attr[3]` are not populated by `swe_lun_eclipse_how`
///   and stay `0.0` (the C function zeroes all 20 slots first).
///
/// The C `retflag` is decoded into [`EclipseType`] exactly as for the
/// eclipse searches; with `geopos == NULL` the C function does not
/// clear the type for an observer below the horizon (that clearing at
/// `swecl.c:3225-3226` only applies when a location is supplied).
///
/// Contract note: PyJHora's service does not expose lunar magnitudes
/// either (`eclipse.py` returns only type and times), so this is an
/// additive extension beyond hosted parity, like [`EclipseMagnitude`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LunarEclipseMagnitude {
    /// Decoded eclipse-type flags from the C `retflag` (TOTAL, PARTIAL
    /// or PENUMBRAL; `raw_bits` preserves the exact value).
    pub eclipse_type: EclipseType,
    /// Umbral magnitude (`attr[0]`): fraction of the lunar diameter
    /// immersed in the umbra; `0.0` for penumbral-only eclipses.
    pub umbral_magnitude: f64,
    /// Penumbral magnitude (`attr[1]`): fraction of the lunar diameter
    /// immersed in the penumbra.
    pub penumbral_magnitude: f64,
    /// Angular distance of the Moon from opposition, degrees
    /// (`attr[7]`).
    pub distance_from_opposition_deg: f64,
    /// Saros series number (`attr[9]`; `-99999999.0` when unavailable).
    pub saros_series: f64,
    /// Saros series member number (`attr[10]`; `-99999999.0` when
    /// unavailable).
    pub saros_member: f64,
    /// Raw `attr[20]` array exactly as returned by the C library.
    pub raw_attr: [f64; 20],
}

/// Options for [`SwissEphemeris::rise_set`], composed from the
/// `swe_rise_trans` rise/set bits (`swephexp.h:335-361`).
///
/// PyJHora's drik defaults (`utils.set_flags_for_rise_set`,
/// utils.py:1860-1910, with `RISE_SET_HINDU_RISING = True`,
/// `RISE_SET_USE_REFRACTION = False`,
/// `RISE_SET_USE_DISC_CENTER_FOR_RISING = True` from `jhora/const.py`)
/// compose `SE_CALC_RISE | SE_BIT_HINDU_RISING = 897` for rises and
/// `SE_CALC_SET | SE_BIT_HINDU_RISING = 898` for sets - exactly
/// [`RiseSetOptions::hindu`]. `SE_BIT_HINDU_RISING` bundles
/// disc-centre (256) + no-refraction (512) +
/// geocentric-no-ecliptic-latitude (128) = 896 (`swephexp.h:361`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiseSetOptions {
    /// `SE_BIT_DISC_CENTER` (256): disc centre at the horizon
    /// (otherwise the C default upper limb).
    pub disc_center: bool,
    /// `SE_BIT_NO_REFRACTION` (512): true horizon instead of
    /// apparent/refracted horizon.
    pub no_refraction: bool,
    /// `SE_BIT_GEOCTR_NO_ECL_LAT` (128): geocentric position of the
    /// object, ignoring its ecliptic latitude.
    pub geo_center_no_ecl_latitude: bool,
    /// `SEFLG_TRUEPOS` (16) in the epheflag argument (drik passes its
    /// `PLANET_FLAGS`, which include TRUEPOS).
    pub true_positions: bool,
}

impl RiseSetOptions {
    /// drik.py defaults (see struct docs): all three Hindu-rising
    /// bits set plus true positions. rsmi = 897 for rises, 898 for
    /// sets; epheflag includes `SEFLG_TRUEPOS`.
    pub const fn hindu() -> Self {
        RiseSetOptions {
            disc_center: true,
            no_refraction: true,
            geo_center_no_ecl_latitude: true,
            true_positions: true,
        }
    }

    /// Bare C bits (no optional rise/set bits; C defaults apply:
    /// upper limb, refraction on, apparent position).
    pub const fn standard() -> Self {
        RiseSetOptions {
            disc_center: false,
            no_refraction: false,
            geo_center_no_ecl_latitude: false,
            true_positions: false,
        }
    }

    /// Compose the C `rsmi` value (`SE_CALC_RISE`/`SE_CALC_SET` plus
    /// the optional bits).
    #[cfg(feature = "swiss")]
    fn rsmi(&self, rising: bool) -> i32 {
        // swephexp.h:336-337 (CALC bits), 346/340/349 (optional bits).
        let calc = if rising { 1 } else { 2 };
        calc | if self.disc_center { 256 } else { 0 }
            | if self.no_refraction { 512 } else { 0 }
            | if self.geo_center_no_ecl_latitude {
                128
            } else {
                0
            }
    }

    /// Ephemeris flag argument, mirroring drik's `PLANET_FLAGS`
    /// (`FLG_SWIEPH | FLG_SIDEREAL | FLG_TRUEPOS | FLG_SPEED`).
    #[cfg(feature = "swiss")]
    fn epheflag(&self) -> i32 {
        let mut f = sweph_sys::SEFLG_SWIEPH | sweph_sys::SEFLG_SIDEREAL | sweph_sys::SEFLG_SPEED;
        if self.true_positions {
            f |= sweph_sys::SEFLG_TRUEPOS;
        }
        f
    }
}

// `swe_sol_eclipse_when_loc` is **not** bound by sweph-sys 0.3.0
// (its registry `lib.rs` binds only `swe_sol_eclipse_when_glob` and
// `swe_lun_eclipse_when` of the eclipse-when family, though the
// `SE_ECL_*` constants are exported). The C symbol exists in the
// vendored sources (`swephexp.h:855`, `swecl.c`), so it is declared
// here with the exact C signature; the linker resolves it from the
// same static library sweph-sys builds.
#[cfg(feature = "swiss")]
extern "C" {
    fn swe_sol_eclipse_when_loc(
        tjd_start: f64,
        ifl: i32,
        geopos: *mut f64,
        tret: *mut f64,
        attr: *mut f64,
        backward: i32,
        serr: *mut c_char,
    ) -> i32;

    // Also unbound in sweph-sys 0.3.0. Exact prototype at vendored
    // swephexp.h: `swe_lun_eclipse_how(double tjd_ut, int32 ifl,
    // double *geopos, double *attr, char *serr)`; geopos may be NULL
    // (swecl.c:3200 "attention: geopos[] is not used so far; may be
    // NULL"), in which case attr[4..6] stay zero. attr needs 20 slots.
    fn swe_lun_eclipse_how(
        tjd_ut: f64,
        ifl: i32,
        geopos: *mut f64,
        attr: *mut f64,
        serr: *mut c_char,
    ) -> i32;

    // Likewise unbound in sweph-sys 0.3.0 (no `pheno` export in its
    // registry lib.rs); C symbol in vendored swecl.c/swephexp.h.
    fn swe_pheno_ut(tjd_ut: f64, ipl: i32, iflag: i32, attr: *mut f64, serr: *mut c_char) -> i32;

    // And unbound too (no `rise` export in sweph-sys 0.3.0's registry
    // lib.rs); C prototype at vendored swephexp.h:918-924.
    fn swe_rise_trans(
        tjd_ut: f64,
        ipl: i32,
        starname: *const c_char,
        epheflag: i32,
        rsmi: i32,
        geopos: *mut f64,
        atpress: f64,
        attemp: f64,
        tret: *mut f64,
        serr: *mut c_char,
    ) -> i32;
}

/// Process-wide lock serializing all access to the Swiss Ephemeris C
/// library's global state (see the crate-level thread-safety note).
#[cfg(feature = "swiss")]
static SWISS_GLOBAL_LOCK: Mutex<()> = Mutex::new(());

#[cfg(feature = "swiss")]
fn lock_global() -> MutexGuard<'static, ()> {
    // Recover from poisoning: the guard only ever covers FFI calls
    // that do not panic on the Rust side, and a poisoned lock must not
    // brick every subsequent ephemeris query in the process.
    SWISS_GLOBAL_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Lock a per-instance `last_source` cell, recovering from poisoning
/// for the same reason as [`lock_global`].
#[cfg(feature = "swiss")]
fn lock_source(cell: &Mutex<Option<EphemerisSource>>) -> MutexGuard<'_, Option<EphemerisSource>> {
    cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The C-library global settings this process has already applied.
///
/// `swe_set_ephe_path` is **not** a cheap setter: the C implementation
/// calls `swe_close()`, closing every open ephemeris file and dropping
/// all cached planetary data, then re-opens the lunar file and computes
/// a J2000 Moon position to recover the DE number. Re-applying an
/// unchanged path before every ephemeris call therefore reloads the
/// `.se1` files (and their caches) on every request - measured at
/// roughly 8 s for one `chart/full` on the Delhi sample versus tens of
/// milliseconds when the path is applied once. The sidereal mode is a
/// plain integer assignment, but it is cached the same way so a
/// sequence of identical requests performs no C-global writes at all.
///
/// Invariant: only mutated while [`SWISS_GLOBAL_LOCK`] is held, so the
/// recorded values always match the C library's globals.
#[cfg(feature = "swiss")]
#[derive(Default)]
struct AppliedGlobals {
    ephe_path: Option<PathBuf>,
    sid_mode: Option<i32>,
}

#[cfg(feature = "swiss")]
static APPLIED_GLOBALS: Mutex<AppliedGlobals> = Mutex::new(AppliedGlobals {
    ephe_path: None,
    sid_mode: None,
});

/// Lock [`APPLIED_GLOBALS`], recovering from poisoning like the other
/// Swiss-state locks.
#[cfg(feature = "swiss")]
fn lock_applied() -> MutexGuard<'static, AppliedGlobals> {
    APPLIED_GLOBALS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Build an error string from a failed Swiss call (`rc < 0` plus the
/// C `serr` buffer). Used by the eclipse, phenomenon and rise/set
/// wrappers.
#[cfg(feature = "swiss")]
fn swiss_call_err(what: &str, rc: i32, serr: &[c_char], jd_ut: f64) -> String {
    // SAFETY: caller passes the writable, NUL-terminated-on-error
    // 256-byte serr buffer used for the call.
    let msg = unsafe { std::ffi::CStr::from_ptr(serr.as_ptr()) }
        .to_string_lossy()
        .trim()
        .to_string();
    if msg.is_empty() {
        format!("Swiss Ephemeris {what} failed (rc={rc}) at jd_ut={jd_ut}")
    } else {
        format!("Swiss Ephemeris {what} failed (rc={rc}) at jd_ut={jd_ut}: {msg}")
    }
}

/// Assemble an `EclipseTimes` from a successful search, verifying the
/// exposed time slots are finite.
#[cfg(feature = "swiss")]
fn eclipse_times(rc: i32, times_jd_ut: Vec<f64>) -> Result<EclipseTimes, String> {
    for t in &times_jd_ut {
        if !t.is_finite() {
            return Err(format!(
                "Swiss Ephemeris eclipse search returned non-finite time {t} (retflag={rc})"
            ));
        }
    }
    Ok(EclipseTimes {
        eclipse_type: EclipseType::from_retflag(rc),
        times_jd_ut,
    })
}

/// Swiss Ephemeris backend: sidereal longitudes via the vendored C
/// library (`swe_calc_ut` with
/// `SEFLG_SWIEPH | SEFLG_SIDEREAL | SEFLG_TRUEPOS | SEFLG_SPEED`,
/// mirroring PyJHora's `PLANET_FLAGS`) for sidereal modes, and
/// tropical positions for [`AyanamsaMode::Tropical`] (the intended
/// PyJHora `FLG_SWIEPH | FLG_SPEED` orientation; see [`AyanamsaMode`]).
///
/// The configured ayanamsa mode is applied to the C library's
/// process-global state before every calculation (and once at
/// construction), under a process-wide lock. Tropical applies no
/// sidereal mode. The ephemeris-file path
/// is likewise (re-)applied before every calculation *only when one
/// was configured* (`with_ephe_path`): an instance with
/// `ephe_path == None` (from `new`) does not reset the C-level
/// ephemeris path per call - only its sidereal mode is re-applied -
/// so its effective directory is whatever prior global state left
/// behind (e.g. an earlier `with_ephe_path` instance in this process,
/// the `SE_EPHE_PATH` environment variable, or the C library's
/// compiled-in default), not necessarily the C default.
/// See the crate-level thread-safety documentation.
///
/// Node mode defaults to mean node (`SE_MEAN_NODE`) — unchanged for
/// `new`/`with_ephe_path`/`with_ephe_path_checked`/`Default`. Select
/// [`NodeMode::True`] via [`SwissEphemeris::with_ephe_path_and_node`]
/// or [`SwissEphemeris::with_node_mode`] for true-node profiles
/// (service `node_type=True`, up to ~1.8° difference); Ketu remains
/// Rahu+180° in both modes.
///
/// The source of the most recent successful calculation through this
/// instance is recorded in interior-mutable state and exposed via
/// [`SwissEphemeris::last_source`]; [`SwissEphemeris::planet_longitude_strict`]
/// turns a non-Swiss (e.g. silently substituted Moshier) source into an
/// error for parity-critical callers.
#[cfg(feature = "swiss")]
#[derive(Debug)]
pub struct SwissEphemeris {
    ayanamsa: AyanamsaMode,
    ephe_path: Option<PathBuf>,
    node_mode: NodeMode,
    last_source: Arc<Mutex<Option<EphemerisSource>>>,
}

// Manual `Clone` rather than deriving through the `Arc` (which would
// share the cell): a clone gets its own last-source cell initialised
// from the source instance's current value, and diverges thereafter.
#[cfg(feature = "swiss")]
impl Clone for SwissEphemeris {
    fn clone(&self) -> Self {
        SwissEphemeris {
            ayanamsa: self.ayanamsa,
            ephe_path: self.ephe_path.clone(),
            node_mode: self.node_mode,
            last_source: Arc::new(Mutex::new(*lock_source(&self.last_source))),
        }
    }
}

#[cfg(feature = "swiss")]
impl SwissEphemeris {
    /// Create a backend with the given ayanamsa mode and no explicit
    /// ephemeris path (default [`NodeMode::Mean`]; use
    /// [`SwissEphemeris::with_node_mode`] for the true node). Note the
    /// nuance: such an instance does not
    /// reset the C-level ephemeris path on construction or on any
    /// call — only its sidereal mode is (re-)applied — so the
    /// effective directory is whatever prior global state left behind
    /// (an earlier `with_ephe_path` instance in this process, the
    /// `SE_EPHE_PATH` environment variable, or the C library's
    /// compiled-in default; with silent Moshier fallback when no
    /// `.se1` files are found there). Use `with_ephe_path` when the
    /// directory must be deterministic.
    pub fn new(ayanamsa: AyanamsaMode) -> Self {
        let this = SwissEphemeris {
            ayanamsa,
            ephe_path: None,
            node_mode: NodeMode::Mean,
            last_source: Arc::new(Mutex::new(None)),
        };
        // Best-effort: publish settings to the C global state now.
        // Every calculation re-applies them anyway; an error here
        // (only possible for a path containing a NUL byte, which an
        // `Option<PathBuf>` from `new` cannot contain) surfaces on use.
        let _ = this.apply_settings();
        this
    }

    /// Create a backend with the given ayanamsa mode, pointing the C
    /// library at `path` for its `.se1` ephemeris files (read-only;
    /// e.g. `D:\Astrology\PyJHora-HF-Space\jhora\data\ephe`).
    ///
    /// Construction is infallible and does **not** check that `path`
    /// exists: a missing/invalid directory simply makes the C library
    /// silently fall back to Moshier at calculation time. Use
    /// [`SwissEphemeris::with_ephe_path_checked`] to validate the
    /// directory up front, and/or
    /// [`SwissEphemeris::planet_longitude_strict`] / [`SwissEphemeris::last_source`]
    /// to detect a fallback after the fact.
    pub fn with_ephe_path(ayanamsa: AyanamsaMode, path: impl AsRef<Path>) -> Self {
        let this = SwissEphemeris {
            ayanamsa,
            ephe_path: Some(path.as_ref().to_path_buf()),
            node_mode: NodeMode::Mean,
            last_source: Arc::new(Mutex::new(None)),
        };
        let _ = this.apply_settings();
        this
    }

    /// Like [`SwissEphemeris::with_ephe_path`] (same infallible,
    /// no-existence-check construction), but with an explicit
    /// [`NodeMode`] for Rahu/Ketu instead of the [`NodeMode::Mean`]
    /// default — e.g. `NodeMode::True` for service profiles with
    /// `node_type=True`.
    pub fn with_ephe_path_and_node(
        ayanamsa: AyanamsaMode,
        path: impl AsRef<Path>,
        node_mode: NodeMode,
    ) -> Self {
        let this = SwissEphemeris {
            ayanamsa,
            ephe_path: Some(path.as_ref().to_path_buf()),
            node_mode,
            last_source: Arc::new(Mutex::new(None)),
        };
        let _ = this.apply_settings();
        this
    }

    /// Builder-style: switch this backend's [`NodeMode`] (all other
    /// settings unchanged) and return it. Clears the recorded
    /// `last_source`, which predates the switch. Node mode is
    /// per-instance body selection (`SE_MEAN_NODE`/`SE_TRUE_NODE`),
    /// not C global state, so no C-side setting changes; sidereal
    /// mode/path continue to be re-applied per calculation as usual.
    /// Equivalent to constructing with `New`/`with_ephe_path_and_node`
    /// for the no-path case: `SwissEphemeris::new(a).with_node_mode(m)`.
    pub fn with_node_mode(mut self, mode: NodeMode) -> Self {
        self.node_mode = mode;
        *lock_source(&self.last_source) = None;
        self
    }

    /// Like [`SwissEphemeris::with_ephe_path`] (hence the default
    /// [`NodeMode::Mean`]), but first verifies
    /// that `path` is an existing directory, returning an error
    /// naming the path when it is not. (Existence only — completeness
    /// of the `.se1` files for a given date range is still only
    /// observable per calculation via `last_source`/strict mode.)
    pub fn with_ephe_path_checked(
        ayanamsa: AyanamsaMode,
        path: impl AsRef<Path>,
    ) -> Result<Self, String> {
        let path = path.as_ref();
        if !path.is_dir() {
            return Err(format!(
                "ephemeris directory does not exist or is not a directory: {}",
                path.display()
            ));
        }
        Ok(SwissEphemeris::with_ephe_path(ayanamsa, path))
    }

    /// The ayanamsa mode this backend applies.
    pub fn ayanamsa(&self) -> AyanamsaMode {
        self.ayanamsa
    }

    /// Ayanamsa (degrees) for this instance's configured sidereal mode at
    /// `jd_ut`. Uses `swe_get_ayanamsa_ex_ut` with `SWIEPH | NONUT`, which
    /// matches pyswisseph `swe.get_ayanamsa_ut(jd)` / `drik.get_ayanamsa_value`.
    /// Tropical mode has no ayanamsa offset and returns `0.0`.
    pub fn ayanamsa_deg(&self, jd_ut: f64) -> Result<f64, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        if self.ayanamsa.is_tropical() {
            return Ok(0.0);
        }
        let _guard = lock_global();
        self.apply_locked()?;
        let mut daya = 0.0_f64;
        let mut serr = [0 as c_char; 256];
        let rc = unsafe {
            sweph_sys::swe_get_ayanamsa_ex_ut(
                jd_ut,
                sweph_sys::SEFLG_SWIEPH | sweph_sys::SEFLG_NONUT,
                &mut daya,
                serr.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(swiss_call_err(
                "swe_get_ayanamsa_ex_ut",
                rc,
                &serr,
                jd_ut,
            ));
        }
        if !daya.is_finite() {
            return Err(format!(
                "Swiss Ephemeris swe_get_ayanamsa_ex_ut returned non-finite ayanamsa {daya} at jd_ut={jd_ut}"
            ));
        }
        Ok(daya)
    }

    /// Ayanamsa (degrees) at `jd_ut` for `mode`, temporarily switching the
    /// C library's sidereal mode under the global lock and restoring the
    /// previous mode afterwards. Used for per-side compatibility profiles.
    pub fn ayanamsa_deg_for_mode(&self, jd_ut: f64, mode: AyanamsaMode) -> Result<f64, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        let _guard = lock_global();
        self.apply_locked()?;
        let mut applied = lock_applied();
        let previous = applied.sid_mode;
        let result = (|| -> Result<f64, String> {
            let Some(sid_mode) = mode.swe_sid_mode() else {
                return Ok(0.0);
            };
            if applied.sid_mode != Some(sid_mode) {
                // SAFETY: plain-integer arguments, no pointers.
                unsafe { sweph_sys::swe_set_sid_mode(sid_mode, 0.0, 0.0) };
                applied.sid_mode = Some(sid_mode);
            }
            let mut daya = 0.0_f64;
            let mut serr = [0 as c_char; 256];
            let rc = unsafe {
                sweph_sys::swe_get_ayanamsa_ex_ut(
                    jd_ut,
                    sweph_sys::SEFLG_SWIEPH | sweph_sys::SEFLG_NONUT,
                    &mut daya,
                    serr.as_mut_ptr(),
                )
            };
            if rc < 0 {
                return Err(swiss_call_err(
                    "swe_get_ayanamsa_ex_ut",
                    rc,
                    &serr,
                    jd_ut,
                ));
            }
            if !daya.is_finite() {
                return Err(format!(
                    "Swiss Ephemeris swe_get_ayanamsa_ex_ut returned non-finite ayanamsa {daya} at jd_ut={jd_ut}"
                ));
            }
            Ok(daya)
        })();
        // Restore the prior C-level sidereal mode (and cached applied state).
        if applied.sid_mode != previous {
            if let Some(prev) = previous {
                // SAFETY: plain-integer arguments, no pointers.
                unsafe { sweph_sys::swe_set_sid_mode(prev, 0.0, 0.0) };
            }
            applied.sid_mode = previous;
        }
        result
    }

    /// The lunar-node mode (Rahu/Ketu body selection) this backend
    /// applies. `NodeMode::Mean` unless explicitly changed via
    /// [`SwissEphemeris::with_ephe_path_and_node`] /
    /// [`SwissEphemeris::with_node_mode`].
    pub fn node_mode(&self) -> NodeMode {
        self.node_mode
    }

    /// The ephemeris-file directory, if one was configured.
    pub fn ephe_path(&self) -> Option<&Path> {
        self.ephe_path.as_deref()
    }

    /// Ephemeris source of this instance's most recent successful
    /// calculation, or `None` if no calculation has succeeded yet.
    ///
    /// This is per-instance, interior-mutable last-call state: it is
    /// recorded (under the same process-wide lock that guards the C
    /// library's global state) on every successful `swe_calc_ut`
    /// through this instance, and retained unchanged by failed calls.
    /// A Ketu (8) query records the source of its underlying node
    /// calculation (mean or true, per this instance's [`NodeMode`]).
    /// Concurrent calls on the same instance race on
    /// "most recent" exactly as their calculations interleave under
    /// the global lock; use one instance per thread/profile if that
    /// matters — and note distinct instances still share the C
    /// library's global configuration (see crate thread-safety docs).
    pub fn last_source(&self) -> Option<EphemerisSource> {
        *lock_source(&self.last_source)
    }

    /// Like [`Ephemeris::planet_longitude`], but additionally errors
    /// when the source actually used for this call was not the Swiss
    /// Ephemeris `.se1` files — i.e. when the C library silently fell
    /// back to Moshier (missing `.se1` files at the configured path)
    /// or used any other source. The error names the detected source.
    /// For parity-critical callers that must not silently accept
    /// Moshier-precision positions.
    pub fn planet_longitude_strict(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        // Capture the source atomically with the calculation: reading the
        // shared `last_source` cell after `calc_sidereal` releases the
        // process-wide lock would allow another thread using this same
        // instance to overwrite it between the calculation and this check.
        let (xx, source) = self.calc_body_with_source(jd_ut, planet)?;
        let longitude = xx[0].rem_euclid(360.0);
        match source {
            EphemerisSource::SwissEph => Ok(longitude),
            EphemerisSource::Moshier => Err(format!(
                "Moshier fallback detected for planet {planet} at JD {jd_ut}: \
                 Swiss Ephemeris .se1 files were not used (configured ephe_path={:?}); \
                 refusing to return the Moshier-precision longitude in strict mode",
                self.ephe_path
            )),
            EphemerisSource::Other(bits) => Err(format!(
                "unexpected ephemeris source for planet {planet} at JD {jd_ut}: \
                 source bits {bits:#06x} (SEFLG_EPHMASK) are not SEFLG_SWIEPH; \
                 refusing to return the longitude in strict mode"
            )),
        }
    }

    /// House cusps + ascendant/MC via `swe_houses_ex`, sidereal under
    /// this instance's [`AyanamsaMode`] (node mode does not affect
    /// houses). For [`AyanamsaMode::Tropical`] no sidereal mode is
    /// applied and `SEFLG_SIDEREAL` is omitted, so the ascendant, MC
    /// and cusps are tropical.
    ///
    /// `system` is the Swiss Ephemeris house-system char code as a
    /// byte, e.g. `b'P'` Placidus, `b'K'` Koch, `b'O'` Porphyry,
    /// `b'R'` Regiomontanus, `b'C'` Campanus, `b'A'`/`b'E'` equal,
    /// `b'V'` Vehlow, `b'M'` Morinus, `b'B'` Alcabitius, `b'H'`
    /// horizon, `b'T'` Polich/Page, `b'X'` axial, `b'S'` Sripati
    /// (full `CalcH` set in `swehouse.c`, incl. `D F I J L N Q U W Y`
    /// and lowercase `b'i'` sunshine-Makransky). Notes:
    /// - PyJHora's "KP" bhava method is **Placidus**: `bhaava_madhya_kp`
    ///   calls `houses_ex(..., hsys=b'P', ...)` ("KP is same as Swiss
    ///   ephemeris Placidus method", drik.py:1688-1700). `b'K'` is
    ///   Koch, a different system — pass `b'P'` for KP cusps.
    /// - `b'G'` (Gauquelin sectors) is rejected: the C library writes
    ///   36 sector cusps, which [`HousesResult`] (12 cusps) cannot
    ///   represent.
    /// - Unknown codes (and lowercase other than `b'i'`) are rejected
    ///   here rather than silently defaulted to Placidus by the C
    ///   library (measured: `b'Z'`/`b'1'`/`b' '` all return Placidus
    ///   in pyswisseph) — deliberate surfacing, as with Moshier
    ///   fallback under `planet_longitude_strict`.
    ///
    /// Flag composition mirrors the service ascendant path
    /// (`drik.ascendant`, drik.py:1718-1731, via `service.py:193`):
    /// `SEFLG_SWIEPH | SEFLG_SIDEREAL | SEFLG_TRUEPOS | SEFLG_SPEED`
    /// — the same composition as [`SwissEphemeris::calc_sidereal`],
    /// with this instance's sidereal mode applied first. Tropical mode
    /// is the exception: PyJHora's `const._TROPICAL_MODE` branch calls
    /// `swe.houses_ex` with `FLG_SWIEPH` only (drik.py:1727-1728), so
    /// this API does the same and the resulting ascendant is tropical
    /// (measured 0.000000000 degree difference between `FLG_SWIEPH`
    /// and `FLG_SWIEPH|FLG_TRUEPOS|FLG_SPEED` for houses). The
    /// bhaava-madhya call sites (`bhaava_madhya_swe`/`_kp`,
    /// drik.py:1658-1700) instead pass `FLG_SIDEREAL` alone in
    /// sidereal mode; measured identical output, because houses are
    /// computed from sidereal time/obliquity/nutation, not planet
    /// ephemeris files (the C `swehouse.c` path uses `iflag` only for
    /// `SEFLG_SIDEREAL`/`SEFLG_NONUT`/`SEFLG_RADIANS`/delta-T).
    ///
    /// Hindu-rising verdict (measured, hence no separate variant):
    /// `drik.ascendant` ORs `_rise_flags` (drik.py:135) =
    /// `BIT_HINDU_RISING | FLG_TRUEPOS | FLG_SPEED`, where
    /// `SE_BIT_HINDU_RISING = 128+256+512 = 896` (swephexp.h:361 —
    /// **not** 32; 32 is `SEFLG_J2000`). Passage of that composite
    /// (rise/transit bits `SE_BIT_GEOCTR_NO_ECL_LAT |
    /// SE_BIT_DISC_CENTER | SE_BIT_NO_REFRACTION`, meant for
    /// `swe_rise_trans`) to `swe_houses_ex` is a **no-op**: exact
    /// 0.000000000° difference in ascendant, MC and all 12 cusps vs
    /// the same flags without the bit, at Delhi/Mumbai/Reykjavik and
    /// ±30d variants (pyswisseph 2.10.03), and `swehouse.c` contains
    /// no reference to the bits. This method therefore mirrors the
    /// drik ascendant computation without the inert bits, and the
    /// resulting ascendant matches `drik.ascendant` exactly.
    ///
    /// Unlike `calc_sidereal`, this does **not** update
    /// [`SwissEphemeris::last_source`]: `swe_houses_ex` returns
    /// OK/ERR status, not the `iflag` used (swehouse.c: "Function
    /// returns OK or ERR"), and house computation consumes no `.se1`
    /// planet positions to fall back from (sole exception: sunshine
    /// system `b'I'`, whose internal Sun declination goes to an
    /// `ascmc` slot this API does not expose). There is accordingly
    /// no `houses_strict` variant.
    ///
    /// Validation: `jd_ut`/`lon_deg` must be finite (`lon_deg` may be
    /// any finite value; the C library deg-normalises the armc);
    /// `lat_deg` must be finite with |lat| < 90 (the C library itself
    /// errors at the poles). Errors from the C library (`rc < 0`)
    /// surface as `Err` naming the system and inputs.
    pub fn houses(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        system: u8,
    ) -> Result<HousesResult, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        if !lat_deg.is_finite() || lat_deg.abs() >= 90.0 {
            return Err(format!(
                "lat_deg must be finite with |lat| < 90, got {lat_deg}"
            ));
        }
        if !lon_deg.is_finite() {
            return Err(format!("lon_deg must be finite, got {lon_deg}"));
        }
        match system {
            b'G' => {
                return Err("house system 'G' (Gauquelin sectors) requires 36 cusps; \
                     HousesResult carries 12 — unsupported by this API"
                    .to_string())
            }
            b'A' | b'B' | b'C' | b'D' | b'E' | b'F' | b'H' | b'I' | b'J' | b'K' | b'L' | b'M'
            | b'N' | b'O' | b'P' | b'Q' | b'R' | b'S' | b'T' | b'U' | b'V' | b'W' | b'X' | b'Y'
            | b'i' => {}
            _ => {
                return Err(format!(
                    "unsupported house system byte {system:#04x}; expected a Swiss \
                     hsys code (e.g. b'P' Placidus — PyJHora KP bhava — b'K' Koch, \
                     b'O' Porphyry, b'A' equal); unknown codes are not silently \
                     defaulted to Placidus"
                ))
            }
        }

        let _guard = lock_global();
        self.apply_locked()?;

        // Same flag composition as calc_sidereal / drik.ascendant's
        // base flags (see doc comment: the BIT_HINDU_RISING composite
        // that drik adds here is measured inert in swe_houses_ex).
        // Tropical drops SIDEREAL and matches PyJHora's FLG_SWIEPH-only
        // houses call.
        let iflag = self.houses_iflag();
        // C buffers: cusps[0] unused (cusps are 1..=12; size 13), ascmc
        // needs 11 slots (SE_NASCMC=10 plus the ecl_t0 path writing
        // ascmc[10]). 'G' (36 sectors) was rejected above.
        let mut cusps = [0.0_f64; 13];
        let mut ascmc = [0.0_f64; 11];
        // SAFETY: buffers sized as above; the C library writes only
        // within them for non-'G' systems. hsys passed as its byte value.
        let rc = unsafe {
            sweph_sys::swe_houses_ex(
                jd_ut,
                iflag,
                lat_deg,
                lon_deg,
                i32::from(system),
                cusps.as_mut_ptr(),
                ascmc.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(format!(
                "Swiss Ephemeris swe_houses_ex failed (rc={rc}) for system '{}' \
                 at jd_ut={jd_ut}, lat={lat_deg}, lon={lon_deg}",
                system as char
            ));
        }
        let norm = |x: f64, what: &str| -> Result<f64, String> {
            if x.is_finite() {
                Ok(x.rem_euclid(360.0))
            } else {
                Err(format!(
                    "Swiss Ephemeris swe_houses_ex returned non-finite {what} ({x}) \
                     for system '{}' at jd_ut={jd_ut}",
                    system as char
                ))
            }
        };
        let mut cusps_deg = [0.0_f64; 12];
        for (i, out) in cusps_deg.iter_mut().enumerate() {
            *out = norm(cusps[i + 1], &format!("cusp {}", i + 1))?;
        }
        Ok(HousesResult {
            ascendant_deg: norm(ascmc[0], "ascendant")?,
            mc_deg: norm(ascmc[1], "MC")?,
            cusps_deg,
        })
    }

    /// Next solar eclipse at/after `jd_ut`, globally (any type).
    ///
    /// Flag composition mirrors PyJHora's eclipse path exactly:
    /// `eclipse.py` searches with `DEFAULT_FLAGS = FLG_SWIEPH`
    /// (eclipse.py:73; `next_solar_eclipse` eclipse.py:139, called by
    /// the service at service.py:947-950) — **no** `FLG_SIDEREAL` and
    /// no `FLG_TRUEPOS`. Eclipse instants are ayanamsa-invariant
    /// (Sun and Moon shift together), so this instance's
    /// `AyanamsaMode`/`NodeMode` do not affect the result; the
    /// instance settings are still applied under the global lock
    /// (ephemeris path in particular). Forward search only:
    /// equivalent to `solar_eclipse_when_global_at_direction(jd_ut,
    /// false)`.
    ///
    /// Returns `Err` only on invalid input (`jd_ut` non-finite) or
    /// C-library failure (`rc < 0`, with the C `serr` text).
    pub fn solar_eclipse_when_global(&self, jd_ut: f64) -> Result<EclipseTimes, String> {
        self.solar_eclipse_when_global_at_direction(jd_ut, false)
    }

    /// Like [`SwissEphemeris::solar_eclipse_when_global`], but
    /// searches in the chosen direction: `backward = false` finds
    /// the next eclipse at/after `jd_ut` (the historical forward
    /// behaviour, bit-identical); `backward = true` finds the
    /// previous eclipse before `jd_ut` (the C `backward` argument of
    /// `swe_sol_eclipse_when_glob`; PyJHora service
    /// `next_eclipse(..., backward=True)`, direction `"previous"`,
    /// service.py:948,975). Eclipses are periodic, so the backward
    /// global search finds a previous eclipse for any ordinary
    /// `jd_ut`.
    pub fn solar_eclipse_when_global_at_direction(
        &self,
        jd_ut: f64,
        backward: bool,
    ) -> Result<EclipseTimes, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        let _guard = lock_global();
        self.apply_locked()?;
        // pyjhora eclipse.py DEFAULT_FLAGS equivalent (see doc):
        // SEFLG_SWIEPH only; eclipse-type filter = all solar types
        // (1|2|4|8|16|32 = ECL_ALLTYPES_SOLAR in pyswisseph).
        const ECL_ALLTYPES_SOLAR: i32 = 63;
        let mut tret = [0.0_f64; 10];
        let mut serr = [0 as c_char; 256];
        // SAFETY: tret has the documented 10 slots; serr is a writable
        // 256-byte buffer; backward flag as given (0 = forward).
        let rc = unsafe {
            sweph_sys::swe_sol_eclipse_when_glob(
                jd_ut,
                sweph_sys::SEFLG_SWIEPH,
                ECL_ALLTYPES_SOLAR,
                tret.as_mut_ptr(),
                i32::from(backward),
                serr.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(swiss_call_err(
                "swe_sol_eclipse_when_glob",
                rc,
                &serr,
                jd_ut,
            ));
        }
        // Global layout: [begin=tret[2], max=tret[0], end=tret[3]].
        eclipse_times(rc, vec![tret[2], tret[0], tret[3]])
    }

    /// Next solar eclipse at/after `jd_ut` visible from
    /// (`lat_deg`, `lon_deg`, `elevation_m`), any type.
    ///
    /// Semantics mirror `eclipse.py` local solar search
    /// (eclipse.py:127-136, `swe.sol_eclipse_when_loc` with
    /// `DEFAULT_FLAGS = FLG_SWIEPH`, `geopos = (lon, lat, elevation)`,
    /// `retflag == -1` mapped to None): this returns
    /// `Ok(None)` when the C search returns `rc < 0`. Measured
    /// behaviour: the C search looks **forward years** for the next
    /// visible eclipse rather than failing at the next eclipse that
    /// is not visible locally (e.g. from Delhi it skips both 2026
    /// solar eclipses and finds the next Delhi-visible one), so
    /// `Ok(None)` is rare in practice and is distinguishable from
    /// `Err` for invalid inputs, which are validated before the FFI
    /// call: `jd_ut`/`lon_deg` finite (`lon_deg` any finite value,
    /// deg-normalised by the C library), `lat_deg` finite with
    /// |lat| <= 90, `elevation_m` finite within the C library's
    /// -500..=25000 m bounds (sweodef.h SEI_ECL_GEOALT_MIN/MAX).
    ///
    /// Times layout: `[first_contact, maximum, fourth_contact]` =
    /// C `tret[1], tret[0], tret[4]` (eclipse.py:135 slot selection).
    /// Forward search only: equivalent to
    /// `solar_eclipse_when_local_at_direction(..., false)`. Uses the
    /// locally declared `swe_sol_eclipse_when_loc` extern (sweph-sys
    /// 0.3.0 does not bind it; see its declaration comment).
    pub fn solar_eclipse_when_local(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Result<Option<EclipseTimes>, String> {
        self.solar_eclipse_when_local_at_direction(jd_ut, lat_deg, lon_deg, elevation_m, false)
    }

    /// Like [`SwissEphemeris::solar_eclipse_when_local`], but
    /// searches in the chosen direction: `backward = false` finds
    /// the next visible eclipse at/after `jd_ut` (historical forward
    /// behaviour, bit-identical); `backward = true` finds the
    /// previous visible eclipse before `jd_ut` (the C `backward`
    /// argument; service `next_eclipse(..., backward=True)`,
    /// service.py:948,975). `Ok(None)` semantics mirror the forward
    /// case: `rc < 0` from the C search (no further visible eclipse
    /// found in that direction) maps to `Ok(None)`; invalid inputs
    /// remain `Err` (validated before the FFI call).
    pub fn solar_eclipse_when_local_at_direction(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
        backward: bool,
    ) -> Result<Option<EclipseTimes>, String> {
        Ok(self
            .solar_eclipse_when_local_impl(jd_ut, lat_deg, lon_deg, elevation_m, backward)?
            .map(|(times, _attr)| times))
    }

    /// Like [`SwissEphemeris::solar_eclipse_when_local`] (forward
    /// search, same validation and `Ok(None)` semantics, same
    /// `EclipseTimes` layout), but also returns the solar-eclipse
    /// magnitude values decoded from the C `attr[20]` out-array -
    /// see [`EclipseMagnitude`] for the index mapping and the
    /// hosted-service contract note. This is a pure additive
    /// extension: [`SwissEphemeris::solar_eclipse_when_local`] is
    /// unchanged and returns exactly the same `EclipseTimes`.
    ///
    /// Magnitudes are defined for every successful local solar
    /// search, so both slots are `Some`; the times and magnitude come
    /// from the same single C call. `raw_attr` preserves the full
    /// array for callers that need other documented slots (e.g.
    /// saros numbers at indices 9/10). Forward-only, matching the
    /// task's minimal-API preference; the backward variant remains
    /// available through `solar_eclipse_when_local_at_direction`
    /// without magnitudes.
    pub fn solar_eclipse_when_local_with_attr(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Result<Option<(EclipseTimes, EclipseMagnitude)>, String> {
        Ok(self
            .solar_eclipse_when_local_impl(jd_ut, lat_deg, lon_deg, elevation_m, false)?
            .map(|(times, attr)| (times, EclipseMagnitude::from_attr(attr))))
    }

    /// Shared local-solar core: validates inputs, locks the global
    /// state, applies instance settings, runs `swe_sol_eclipse_when_loc`
    /// and returns the times plus the raw `attr[20]` array (all 20
    /// slots finiteness-checked). Callers project what they need.
    fn solar_eclipse_when_local_impl(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
        backward: bool,
    ) -> Result<Option<(EclipseTimes, [f64; 20])>, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        if !lat_deg.is_finite() || lat_deg.abs() > 90.0 {
            return Err(format!(
                "lat_deg must be finite with |lat| <= 90, got {lat_deg}"
            ));
        }
        if !lon_deg.is_finite() {
            return Err(format!("lon_deg must be finite, got {lon_deg}"));
        }
        if !elevation_m.is_finite() || !(-500.0..=25000.0).contains(&elevation_m) {
            return Err(format!(
                "elevation_m must be finite within -500..=25000 m, got {elevation_m}"
            ));
        }
        let _guard = lock_global();
        self.apply_locked()?;
        // geopos order is (lon, lat, height) per eclipse.py:130 / C API.
        let mut geopos = [lon_deg, lat_deg, elevation_m];
        let mut tret = [0.0_f64; 10];
        let mut attr = [0.0_f64; 20];
        let mut serr = [0 as c_char; 256];
        // SAFETY: buffers sized per C docs (tret[10] for when-family,
        // attr[20] "declare as attr[20] at least"); geopos 3 doubles.
        let rc = unsafe {
            swe_sol_eclipse_when_loc(
                jd_ut,
                sweph_sys::SEFLG_SWIEPH,
                geopos.as_mut_ptr(),
                tret.as_mut_ptr(),
                attr.as_mut_ptr(),
                i32::from(backward),
                serr.as_mut_ptr(),
            )
        };
        if rc < 0 {
            // C search found no (further) visible eclipse: mirror
            // eclipse.py `retflag == -1 -> None` (see doc comment).
            return Ok(None);
        }
        for (i, v) in attr.iter().enumerate() {
            if !v.is_finite() {
                return Err(format!(
                    "Swiss Ephemeris swe_sol_eclipse_when_loc returned non-finite \
                     attr[{i}] ({v}) at jd_ut={jd_ut} (retflag={rc})"
                ));
            }
        }
        Ok(Some((
            eclipse_times(rc, vec![tret[1], tret[0], tret[4]])?,
            attr,
        )))
    }

    /// Next lunar eclipse at/after `jd_ut`, globally (any type:
    /// total, partial or penumbral).
    ///
    /// Flag composition mirrors `eclipse.py` (`DEFAULT_FLAGS =
    /// FLG_SWIEPH`, no sidereal/truepos bits; eclipse.py:198,73) —
    /// eclipse instants are ayanamsa-invariant, so this instance's
    /// `AyanamsaMode`/`NodeMode` do not affect the result; settings
    /// (ephemeris path in particular) are still applied under the
    /// global lock. Forward search only: equivalent to
    /// `lunar_eclipse_when_at_direction(jd_ut, false)`.
    ///
    /// Times layout: `[penumbral_begin, partial_begin, maximum,
    /// partial_end, penumbral_end]` = C `tret[6], tret[2], tret[0],
    /// tret[3], tret[7]` (eclipse.py:199-204 slot selection, raw UT —
    /// PyJHora's local-time conversion is not applied here).
    /// Returns `Err` only on invalid input or C-library failure.
    pub fn lunar_eclipse_when(&self, jd_ut: f64) -> Result<EclipseTimes, String> {
        self.lunar_eclipse_when_at_direction(jd_ut, false)
    }

    /// Like [`SwissEphemeris::lunar_eclipse_when`], but searches in
    /// the chosen direction: `backward = false` finds the next
    /// eclipse at/after `jd_ut` (historical forward behaviour,
    /// bit-identical); `backward = true` finds the previous eclipse
    /// (the C `backward` argument of `swe_lun_eclipse_when`; service
    /// `next_eclipse(..., backward=True)`, service.py:948,975).
    /// Lunar eclipses are periodic, so the backward search finds a
    /// previous eclipse for any ordinary `jd_ut`.
    pub fn lunar_eclipse_when_at_direction(
        &self,
        jd_ut: f64,
        backward: bool,
    ) -> Result<EclipseTimes, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        let _guard = lock_global();
        self.apply_locked()?;
        // ECL_ALLTYPES_LUNAR in pyswisseph = TOTAL|PARTIAL|PENUMBRAL.
        const ECL_ALLTYPES_LUNAR: i32 = 84;
        let mut tret = [0.0_f64; 10];
        let mut serr = [0 as c_char; 256];
        // SAFETY: tret has the documented 10 slots (lunar uses 0..8);
        // serr is a writable 256-byte buffer; backward flag as given.
        let rc = unsafe {
            sweph_sys::swe_lun_eclipse_when(
                jd_ut,
                sweph_sys::SEFLG_SWIEPH,
                ECL_ALLTYPES_LUNAR,
                tret.as_mut_ptr(),
                i32::from(backward),
                serr.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(swiss_call_err("swe_lun_eclipse_when", rc, &serr, jd_ut));
        }
        eclipse_times(rc, vec![tret[6], tret[2], tret[0], tret[3], tret[7]])
    }

    /// Lunar-eclipse attributes at `jd_ut_peak` via the C
    /// `swe_lun_eclipse_how` (locally declared extern; sweph-sys 0.3.0
    /// does not bind it). The caller supplies the peak time, typically
    /// `lunar_eclipse_when(...).times_jd_ut[2]`.
    ///
    /// Flags mirror `eclipse.py`'s `DEFAULT_FLAGS = FLG_SWIEPH`
    /// (no SIDEREAL/TRUEPOS); eclipse geometry and magnitudes are
    /// ayanamsa-invariant. `geopos` is NULL, matching the C function's
    /// documented allowance (swecl.c:3200) and producing pure
    /// geocentric magnitudes: `attr[4..6]` (azimuth/altitudes) remain
    /// zero and the C function does not clear `retflag` for an observer
    /// below the horizon (that clearing at swecl.c:3225-3226 requires a
    /// non-NULL location). See [`LunarEclipseMagnitude`] for the exact
    /// attr index mapping.
    ///
    /// Returns `Err` for non-finite input, `rc < 0` (C error), or
    /// `rc == 0` (the C function's "no lunar eclipse at tjd" outcome;
    /// note it still leaves a negative penumbral magnitude in
    /// `attr[1]`, which is deliberately not returned as a successful
    /// result). `last_source` is not updated: the returned `retflag`
    /// carries eclipse-type bits, not the ephemeris-source bits, exactly
    /// as for the eclipse searches.
    pub fn lunar_eclipse_how(&self, jd_ut_peak: f64) -> Result<LunarEclipseMagnitude, String> {
        if !jd_ut_peak.is_finite() {
            return Err(format!("jd_ut_peak must be finite, got {jd_ut_peak}"));
        }
        let _guard = lock_global();
        self.apply_locked()?;
        let mut attr = [0.0_f64; 20];
        let mut serr = [0 as c_char; 256];
        // SAFETY: attr has the documented 20 slots; geopos is NULL,
        // which the C implementation explicitly permits; serr is a
        // writable 256-byte buffer.
        let rc = unsafe {
            swe_lun_eclipse_how(
                jd_ut_peak,
                sweph_sys::SEFLG_SWIEPH,
                std::ptr::null_mut(),
                attr.as_mut_ptr(),
                serr.as_mut_ptr(),
            )
        };
        if rc < 0 {
            return Err(swiss_call_err("swe_lun_eclipse_how", rc, &serr, jd_ut_peak));
        }
        if rc == 0 {
            let msg = unsafe { std::ffi::CStr::from_ptr(serr.as_ptr()) }
                .to_string_lossy()
                .trim()
                .to_string();
            return Err(if msg.is_empty() {
                format!("no lunar eclipse at jd_ut_peak={jd_ut_peak}")
            } else {
                format!("no lunar eclipse at jd_ut_peak={jd_ut_peak}: {msg}")
            });
        }
        for (i, v) in attr.iter().enumerate() {
            if !v.is_finite() {
                return Err(format!(
                    "Swiss Ephemeris swe_lun_eclipse_how returned non-finite \
                     attr[{i}] ({v}) at jd_ut_peak={jd_ut_peak} (retflag={rc})"
                ));
            }
        }
        Ok(LunarEclipseMagnitude {
            eclipse_type: EclipseType::from_retflag(rc),
            umbral_magnitude: attr[0],
            penumbral_magnitude: attr[1],
            distance_from_opposition_deg: attr[7],
            saros_series: attr[9],
            saros_member: attr[10],
            raw_attr: attr,
        })
    }

    /// Next rise or set of `planet` after `jd_ut_seed` (UT), from the
    /// C `swe_rise_trans` engine - the same function PyJHora's drik
    /// uses for sunrise/sunset/moonrise/moonset (drik.py:507-528,
    /// 577-632). Locally declared extern: sweph-sys 0.3.0 does not
    /// bind the rise/transit family (see declaration comment).
    ///
    /// C semantics: `jd_ut_seed` is a *seed*; the returned Julian day
    /// (UT) is the next event after it. `rising = true` searches
    /// `SE_CALC_RISE` (rsmi 1), `rising = false` `SE_CALC_SET` (2),
    /// plus the optional bits from [`RiseSetOptions`]. PyJHora seeds
    /// with the UTC JD of the local midnight of the requested date
    /// (`jd_utc - tz/24`, drik.py:517-520) and uses
    /// [`RiseSetOptions::hindu`] (rsmi 897/898); the convenience
    /// methods below reproduce exactly that flag composition but are
    /// not timezone-aware, so callers must build the same seed.
    ///
    /// `atpress`/`attemp` are passed as 0.0/0.0, matching
    /// pyswisseph's omitted-argument defaults; they are inert under
    /// `SE_BIT_NO_REFRACTION` (set by the hindu composition).
    ///
    /// Returns `Ok(Some(jd_ut))` on success (C return 0),
    /// `Ok(None)` when the object is circumpolar on that date (C
    /// return -2: no rise/set occurs, e.g. polar day/night), and
    /// `Err` for invalid input or other C failures (with `serr`).
    ///
    /// `last_source` is **not** updated: `swe_rise_trans` returns a
    /// status (0/-2/ERR), not the `iflag` used - same decision as the
    /// eclipse searches and `houses`. Configure `with_ephe_path` when
    /// file-backed precision matters.
    ///
    /// Planet IDs: 0=Sun .. 6=Saturn. Nodes (7 Rahu / 8 Ketu) return
    /// `Err`: rising/setting is undefined for the lunar node points
    /// (PyJHora never requests them).
    #[allow(clippy::too_many_arguments)] // flat C-API mirror per task spec
    pub fn rise_set(
        &self,
        jd_ut_seed: f64,
        planet: u8,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
        options: RiseSetOptions,
    ) -> Result<Option<f64>, String> {
        if !jd_ut_seed.is_finite() {
            return Err(format!("jd_ut_seed must be finite, got {jd_ut_seed}"));
        }
        if !lat_deg.is_finite() || lat_deg.abs() > 90.0 {
            return Err(format!(
                "lat_deg must be finite with |lat| <= 90, got {lat_deg}"
            ));
        }
        if !lon_deg.is_finite() {
            return Err(format!("lon_deg must be finite, got {lon_deg}"));
        }
        if !elevation_m.is_finite() {
            return Err(format!("elevation_m must be finite, got {elevation_m}"));
        }
        let body = match planet {
            0 => sweph_sys::SE_SUN,
            1 => sweph_sys::SE_MOON,
            2 => sweph_sys::SE_MARS,
            3 => sweph_sys::SE_MERCURY,
            4 => sweph_sys::SE_JUPITER,
            5 => sweph_sys::SE_VENUS,
            6 => sweph_sys::SE_SATURN,
            7 | 8 => {
                return Err(format!(
                    "rise/set is undefined for lunar nodes (planet {planet}); use 0=Sun..6=Saturn"
                ))
            }
            _ => return Err(format!("unknown planet id {planet} (expected 0..=8)")),
        };
        let _guard = lock_global();
        self.apply_locked()?;
        // geopos order is (lon, lat, height) per C API / pyswisseph.
        let mut geopos = [lon_deg, lat_deg, elevation_m];
        let mut tret = [0.0_f64; 10];
        let mut serr = [0 as c_char; 256];
        // Rise/set times are frame-invariant, but keep Tropical honest:
        // PyJHora's rise/set flags never carry SIDEREAL, so omit it in
        // Tropical mode (sidereal modes retain the historical
        // composition bit for bit).
        let mut epheflag = options.epheflag();
        if self.ayanamsa.is_tropical() {
            epheflag &= !sweph_sys::SEFLG_SIDEREAL;
        }
        // SAFETY: geopos 3 doubles; tret has the documented 10 slots
        // (only index 0 is used); starname null = no fixed star; serr
        // writable 256-byte buffer. atpress/attemp 0.0 mirror
        // pyswisseph defaults (inert under NO_REFRACTION).
        let rc = unsafe {
            swe_rise_trans(
                jd_ut_seed,
                body,
                std::ptr::null(),
                epheflag,
                options.rsmi(rising),
                geopos.as_mut_ptr(),
                0.0,
                0.0,
                tret.as_mut_ptr(),
                serr.as_mut_ptr(),
            )
        };
        if rc == -2 {
            // Circumpolar: the object does not rise/set on that date.
            return Ok(None);
        }
        if rc < 0 {
            return Err(swiss_call_err("swe_rise_trans", rc, &serr, jd_ut_seed));
        }
        if !tret[0].is_finite() {
            return Err(format!(
                "Swiss Ephemeris swe_rise_trans returned non-finite time {} (rc={rc})",
                tret[0]
            ));
        }
        Ok(Some(tret[0]))
    }

    /// Next sunrise after `jd_ut_seed`, using PyJHora drik's exact
    /// flags (drik.py:507-528: `swe.rise_trans` with `RISE_FLAGS` =
    /// `SE_CALC_RISE | SE_BIT_HINDU_RISING`) and the same convention
    /// as [`SwissEphemeris::rise_set`]. Seed with the UTC JD of the
    /// local midnight of the desired date (drik.py:517-520).
    pub fn sunrise_jd_ut(
        &self,
        jd_ut_seed: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Result<Option<f64>, String> {
        self.rise_set(
            jd_ut_seed,
            0,
            true,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::hindu(),
        )
    }

    /// Next sunset after `jd_ut_seed`, drik flags (drik.py:577-597:
    /// `SET_FLAGS` = `SE_CALC_SET | SE_BIT_HINDU_RISING`).
    pub fn sunset_jd_ut(
        &self,
        jd_ut_seed: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Result<Option<f64>, String> {
        self.rise_set(
            jd_ut_seed,
            0,
            false,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::hindu(),
        )
    }

    /// Next moonrise after `jd_ut_seed`, drik flags (drik.py:598-614).
    pub fn moonrise_jd_ut(
        &self,
        jd_ut_seed: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Result<Option<f64>, String> {
        self.rise_set(
            jd_ut_seed,
            1,
            true,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::hindu(),
        )
    }

    /// Next moonset after `jd_ut_seed`, drik flags (drik.py:616-632).
    pub fn moonset_jd_ut(
        &self,
        jd_ut_seed: f64,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Result<Option<f64>, String> {
        self.rise_set(
            jd_ut_seed,
            1,
            false,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::hindu(),
        )
    }

    /// Full position `(longitude, latitude, distance)` for an engine
    /// planet ID (0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu), from a single
    /// `swe_calc_ut` call shared with `planet_longitude` (same flags
    /// `SWIEPH|SIDEREAL|TRUEPOS|SPEED` for sidereal modes;
    /// `SWIEPH|SPEED` for Tropical, same per-call settings
    /// application, same `last_source` recording).
    ///
    /// Returns `(longitude_deg, latitude_deg, distance_au)`:
    /// sidereal (or tropical, for [`AyanamsaMode::Tropical`]) ecliptic
    /// longitude normalised to 0..360 degrees,
    /// ecliptic latitude in degrees (negative south of the ecliptic;
    /// e.g. the exact Moon latitude downstream eclipse gating needs,
    /// replacing any mean-node latitude approximation), and distance
    /// in AU as returned in `xx[2]`.
    ///
    /// Ketu (8) is derived from Rahu as the antipode: longitude
    /// +180 degrees (mod 360), latitude negated, distance unchanged
    /// — see `calc_body`. Both node bodies have latitude exactly
    /// 0.0 in the oracle, so the negation is exact for nodes.
    ///
    /// Strictness: these position methods record `last_source`
    /// exactly like `planet_longitude` (shared calc path). There are
    /// deliberately no `_strict` variants for latitude/distance;
    /// parity-critical callers gate with `planet_longitude_strict`
    /// (same recorded source) or inspect `last_source()` after a
    /// position call.
    pub fn planet_position(&self, jd_ut: f64, planet: u8) -> Result<(f64, f64, f64), String> {
        let xx = self.calc_body(jd_ut, planet)?;
        Ok((xx[0].rem_euclid(360.0), xx[1], xx[2]))
    }

    /// Sidereal ecliptic latitude in degrees (`xx[1]`) for an engine
    /// planet ID — see [`SwissEphemeris::planet_position`] for the
    /// shared calc path, the Ketu derivation (latitude negated from
    /// Rahu), and the strictness/`last_source` semantics that apply
    /// identically here.
    pub fn planet_latitude_deg(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        Ok(self.planet_position(jd_ut, planet)?.1)
    }

    /// Distance in AU (`xx[2]`) for an engine planet ID — see
    /// [`SwissEphemeris::planet_position`] for the shared calc path,
    /// the Ketu derivation (distance unchanged from Rahu), and the
    /// strictness/`last_source` semantics that apply identically
    /// here.
    pub fn planet_distance_au(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        Ok(self.planet_position(jd_ut, planet)?.2)
    }

    /// Instantaneous speeds `(longitude_speed, latitude_speed,
    /// distance_speed)` in (deg/day, deg/day, AU/day) for an engine
    /// planet ID, from the same single shared calc as
    /// [`SwissEphemeris::planet_position`] (same flags incl.
    /// `SEFLG_SPEED`, same `last_source` recording; no `_strict`
    /// variant, for the reasons documented there — gate with
    /// `planet_longitude_strict`/`last_source()`).
    ///
    /// Semantics are the derivatives of this instance's position
    /// (sidereal, or tropical for [`AyanamsaMode::Tropical`], whose
    /// `SWIEPH|SPEED` flags follow PyJHora's Tropical branch): with
    /// `SEFLG_SIDEREAL` the C library subtracts the
    /// ayanamsa (and its time derivative) from the tropical
    /// longitude, so the longitude speed is the sidereal speed =
    /// tropical speed minus ayanamsa rate. Measured in the oracle
    /// (pyswisseph, Lahiri): sidereal-minus-tropical longitude speed
    /// -3.52e-5 deg/day at the Delhi JD and -4.55e-5 deg/day at the
    /// Mumbai JD. Speeds are of the true (geometric) positions,
    /// matching PyJHora's `_planet_speed_info` (drik.py:388-411),
    /// which reads xx[3] from `swe.calc_ut(..., PLANET_FLAGS)`
    /// directly (exact FLG_SPEED values, not central differences) —
    /// e.g. `tithi_using_planet_speed` consumes Moon/Sun xx[3] via
    /// `daily_moon_speed`/`daily_sun_speed`. Consumers that
    /// historically estimated speeds by finite differences should
    /// switch to these exact values; tropical-frame consumers must
    /// not mix frames.
    ///
    /// Ketu (8): longitude speed equals Rahu's exactly, latitude
    /// speed is negated, distance speed unchanged — the antipode
    /// derivation in `calc_body`, mirroring drik's Ketu branch
    /// (drik.py:401-407: copy Rahu data, lon +180, lat and lat-speed
    /// negated, everything else copied).
    pub fn planet_speed(&self, jd_ut: f64, planet: u8) -> Result<(f64, f64, f64), String> {
        let xx = self.calc_body(jd_ut, planet)?;
        Ok((xx[3], xx[4], xx[5]))
    }

    /// Longitude speed in degrees/day (`xx[3]`) for an engine planet
    /// ID (sidereal, or tropical for [`AyanamsaMode::Tropical`]) - see
    /// [`SwissEphemeris::planet_speed`] for
    /// the full semantics (sidereal derivative incl. ayanamsa rate,
    /// Ketu speed equals Rahu's, shared-calc/source recording).
    /// Negative values are retrograde motion (e.g. Mercury near its
    /// retrograde stations).
    pub fn planet_longitude_speed_deg_day(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        Ok(self.planet_speed(jd_ut, planet)?.0)
    }

    /// Planetary phenomenon for an engine planet ID (0=Sun ..
    /// 6=Saturn, 7=Rahu per this instance's `NodeMode`), from
    /// `swe_pheno_ut` (locally declared extern - sweph-sys 0.3.0
    /// does not bind it; see the declaration comment).
    ///
    /// Flags mirror the shared calc composition (`SWIEPH|SIDEREAL|
    /// TRUEPOS|SPEED` for sidereal modes; `SWIEPH|SPEED` for Tropical,
    /// per [`SwissEphemeris::position_iflag`], applied under the global
    /// lock like every other method). Note the C function masks
    /// `iflag` internally to ephemeris-source/TRUEPOS-family bits
    /// for its internal calcs, and the returned quantities are
    /// geometric angles/magnitudes: measured **identical** with
    /// `FLG_SIDEREAL` set vs unset in pyswisseph at the Delhi JD for
    /// Sun/Moon/Mars/Venus/MeanNode (elongation/phase/diameter are
    /// frame-invariant angles), so the instance ayanamsa does not
    /// affect the result. Node mode does affect planet 7: the body
    /// is `SE_MEAN_NODE` or `SE_TRUE_NODE` exactly as in
    /// `planet_longitude` (elongation differs accordingly).
    ///
    /// Source recording **does** mirror `calc_sidereal` here
    /// (unlike houses/eclipse searches): `swe_pheno` returns its
    /// (ephemeris-source-adjusted) `iflag`, so on success the decoded
    /// source is recorded in `last_source` the same way.
    ///
    /// Ketu (8) returns `Err`: there is no Ketu body in the C
    /// library and no phenomenon convention for the antipode point
    /// in PyJHora (no pheno usage exists in `eclipse.py`/`service.py`
    /// at all; solar-eclipse magnitude is surfaced additively by
    /// [`SwissEphemeris::solar_eclipse_when_local_with_attr`] instead,
    /// not from pheno); use planet 7 (Rahu) and derive any Ketu
    /// quantity explicitly in the caller, as `calc_body` does for
    /// longitude/lat/dist.
    pub fn planet_phenomenon(&self, jd_ut: f64, planet: u8) -> Result<Phenomenon, String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        let body = match planet {
            8 => {
                return Err("Ketu (planet 8) has no Swiss Ephemeris phenomenon body; \
                     use planet 7 (Rahu, per this instance's NodeMode) instead"
                    .to_string())
            }
            0 => sweph_sys::SE_SUN,
            1 => sweph_sys::SE_MOON,
            2 => sweph_sys::SE_MARS,
            3 => sweph_sys::SE_MERCURY,
            4 => sweph_sys::SE_JUPITER,
            5 => sweph_sys::SE_VENUS,
            6 => sweph_sys::SE_SATURN,
            7 => match self.node_mode {
                NodeMode::Mean => sweph_sys::SE_MEAN_NODE,
                NodeMode::True => sweph_sys::SE_TRUE_NODE,
            },
            _ => return Err(format!("unknown planet id {planet} (expected 0..=8)")),
        };
        let _guard = lock_global();
        self.apply_locked()?;
        // Frame/inertness: swe_pheno_ut masks these flags internally,
        // and the returned angles/magnitudes are frame-invariant; using
        // the instance's tropical/sidereal composition keeps the
        // documented "same shared calc composition" contract.
        let iflag = self.position_iflag();
        let mut attr = [0.0_f64; 20];
        let mut serr = [0 as c_char; 256];
        // SAFETY: attr has the documented 20 slots (C zeroes and
        // writes only attr[0..=5] for these bodies); serr is a
        // writable 256-byte buffer.
        let rc = unsafe { swe_pheno_ut(jd_ut, body, iflag, attr.as_mut_ptr(), serr.as_mut_ptr()) };
        if rc < 0 {
            return Err(swiss_call_err("swe_pheno_ut", rc, &serr, jd_ut));
        }
        // swe_pheno returns its ephemeris-source-adjusted iflag, so
        // the source cell records exactly as in calc_sidereal.
        *lock_source(&self.last_source) = Some(EphemerisSource::from_returned_iflag(rc));
        let field = [
            ("phase_angle", attr[0]),
            ("illumination_fraction", attr[1]),
            ("elongation", attr[2]),
            ("apparent_diameter", attr[3]),
            ("apparent_magnitude", attr[4]),
            ("horizontal_parallax", attr[5]),
        ];
        for (name, v) in field {
            if !v.is_finite() {
                return Err(format!(
                    "Swiss Ephemeris swe_pheno_ut returned non-finite {name} ({v}) \
                     for planet {planet} (rc={rc})"
                ));
            }
        }
        Ok(Phenomenon {
            phase_angle_deg: attr[0],
            illumination_fraction: attr[1],
            elongation_deg: attr[2],
            apparent_diameter_deg: attr[3],
            apparent_magnitude: attr[4],
            horizontal_parallax_deg: attr[5],
        })
    }

    /// Apply this instance's settings to the C library's global state,
    /// skipping calls that would be no-ops. Caller must hold
    /// [`lock_global`].
    ///
    /// The sidereal mode is set when it differs from the recorded
    /// global. For [`AyanamsaMode::Tropical`] no `swe_set_sid_mode`
    /// call is made (there is no C tropical sidereal mode;
    /// `SEFLG_TROPICAL` is 0), and the C global sidereal mode is left
    /// untouched - harmless because every tropical calculation omits
    /// `SEFLG_SIDEREAL`. The ephemeris path is set only when
    /// `ephe_path` is `Some`; when it is `None` the C-level path is
    /// left untouched, so it retains whatever value prior global state
    /// established (see `SwissEphemeris::new`). Re-setting the same
    /// path is skipped because `swe_set_ephe_path` closes every open
    /// ephemeris file and discards the C library's caches (see
    /// [`AppliedGlobals`]).
    fn apply_locked(&self) -> Result<(), String> {
        let mut applied = lock_applied();
        if let Some(path) = &self.ephe_path {
            if applied.ephe_path.as_deref() != Some(path.as_path()) {
                let c_path = CString::new(path.display().to_string()).map_err(|_| {
                    format!("ephemeris path contains a NUL byte: {}", path.display())
                })?;
                // SAFETY: `c_path` is a valid NUL-terminated string that
                // outlives the call; the C library copies the path.
                //
                // Only reached when the path actually changed: this C
                // call closes all ephemeris files and drops their
                // cached data (see `AppliedGlobals`).
                unsafe { sweph_sys::swe_set_ephe_path(c_path.as_ptr()) };
                applied.ephe_path = Some(path.clone());
            }
        }
        if let Some(sid_mode) = self.ayanamsa.swe_sid_mode() {
            if applied.sid_mode != Some(sid_mode) {
                // SAFETY: plain-integer arguments, no pointers; t0/ayan_t0
                // are ignored for predefined modes (documented C behaviour).
                unsafe { sweph_sys::swe_set_sid_mode(sid_mode, 0.0, 0.0) };
                applied.sid_mode = Some(sid_mode);
            }
        }
        Ok(())
    }

    /// `swe_calc_ut` flag composition for this instance.
    ///
    /// Sidereal modes keep the historical PyJHora `PLANET_FLAGS`
    /// composition `SWIEPH | SIDEREAL | TRUEPOS | SPEED`, bit for bit.
    /// Tropical mirrors the intended PyJHora Tropical branch, which
    /// uses `FLG_SWIEPH | FLG_SPEED` only (`drik.sidereal_longitude`,
    /// drik.py:328-331): no `SEFLG_SIDEREAL` and no `SEFLG_TRUEPOS`.
    fn position_iflag(&self) -> i32 {
        match self.ayanamsa {
            AyanamsaMode::Tropical => sweph_sys::SEFLG_SWIEPH | sweph_sys::SEFLG_SPEED,
            _ => {
                sweph_sys::SEFLG_SWIEPH
                    | sweph_sys::SEFLG_SIDEREAL
                    | sweph_sys::SEFLG_TRUEPOS
                    | sweph_sys::SEFLG_SPEED
            }
        }
    }

    /// `swe_houses_ex` flag composition for this instance.
    ///
    /// Sidereal modes keep `SWIEPH | SIDEREAL | TRUEPOS | SPEED`
    /// (the drik ascendant base flags). Tropical drops `SEFLG_SIDEREAL`
    /// so the ascendant is tropical too, and uses `FLG_SWIEPH` only,
    /// exactly as `drik.ascendant` does in `const._TROPICAL_MODE`
    /// (drik.py:1727-1731). The C house path only consumes
    /// SIDEREAL/NONUT/RADIANS/delta-T, so the dropped TRUEPOS/SPEED
    /// bits are inert (measured identical output).
    fn houses_iflag(&self) -> i32 {
        match self.ayanamsa {
            AyanamsaMode::Tropical => sweph_sys::SEFLG_SWIEPH,
            _ => {
                sweph_sys::SEFLG_SWIEPH
                    | sweph_sys::SEFLG_SIDEREAL
                    | sweph_sys::SEFLG_TRUEPOS
                    | sweph_sys::SEFLG_SPEED
            }
        }
    }

    /// Lock the global state and apply this instance's settings.
    fn apply_settings(&self) -> Result<(), String> {
        let _guard = lock_global();
        self.apply_locked()
    }

    /// Full `swe_calc_ut` result array `[lon, lat, dist, lon_speed,
    /// lat_speed, dist_speed]` for one C body, plus the `iflag`
    /// actually used by the C library (whose `SEFLG_EPHMASK` bits
    /// reveal the ephemeris source: `SEFLG_SWIEPH` files vs silent
    /// `SEFLG_MOSEPH` fallback). On success the decoded source is
    /// also recorded for [`SwissEphemeris::last_source`].
    ///
    /// Longitude is returned **raw** (un-normalised) here; callers
    /// apply `rem_euclid(360.0)` exactly once, as `planet_longitude`
    /// did when this helper owned the normalisation — the refactor
    /// to full-array return does not change any longitude result.
    /// Despite its historical name, this returns tropical positions
    /// when the instance's mode is [`AyanamsaMode::Tropical`].
    #[cfg(test)]
    fn calc_sidereal(&self, jd_ut: f64, body: i32) -> Result<([f64; 6], i32), String> {
        let (xx, rc, _source) = self.calc_sidereal_with_source(jd_ut, body)?;
        Ok((xx, rc))
    }

    /// Shared C calculation returning the decoded source atomically
    /// alongside the raw result under the same global-lock guard.
    fn calc_sidereal_with_source(
        &self,
        jd_ut: f64,
        body: i32,
    ) -> Result<([f64; 6], i32, EphemerisSource), String> {
        let _guard = lock_global();
        self.apply_locked()?;

        // PyJHora parity: `drik.sidereal_longitude` uses PLANET_FLAGS =
        // FLG_SWIEPH | FLG_SIDEREAL | FLG_TRUEPOS | FLG_SPEED for
        // sidereal profiles (true, geometric positions are the PyJHora
        // default; see jhora/utils.py `set_flags_for_planet_positions`
        // with PLANET_POSITIONS_TRUE=True). TRUEPOS matters at the
        // 0.002 degree level: without it the Sun is off by the ~20
        // arcsec light-time/aberration term. SPEED does not affect
        // longitude but mirrors the oracle call. Tropical profiles use
        // PyJHora's `FLG_SWIEPH | FLG_SPEED` branch instead; see
        // `position_iflag`.
        let iflag = self.position_iflag();
        let mut xx = [0.0_f64; 6];
        let mut serr = [0 as c_char; 256];
        // SAFETY: `xx` has room for the 6 doubles `swe_calc_ut` writes;
        // `serr` is a writable 256-byte buffer (AS_MAXCH) that the call
        // NUL-terminates on error.
        let rc = unsafe {
            sweph_sys::swe_calc_ut(jd_ut, body, iflag, xx.as_mut_ptr(), serr.as_mut_ptr())
        };
        if rc < 0 {
            let msg = unsafe { std::ffi::CStr::from_ptr(serr.as_ptr()) }
                .to_string_lossy()
                .trim()
                .to_string();
            return Err(if msg.is_empty() {
                format!("Swiss Ephemeris swe_calc_ut failed (rc={rc})")
            } else {
                format!("Swiss Ephemeris swe_calc_ut failed (rc={rc}): {msg}")
            });
        }
        // Longitude finiteness was always checked; latitude/distance
        // (and now the speeds xx[3..6], also exposed publicly) are
        // checked too. On any successful C call all are finite, so
        // successful-path behaviour (in particular every longitude)
        // is unchanged.
        for (i, component) in [
            "longitude",
            "latitude",
            "distance",
            "longitude_speed",
            "latitude_speed",
            "distance_speed",
        ]
        .iter()
        .enumerate()
        {
            if !xx[i].is_finite() {
                return Err(format!(
                    "Swiss Ephemeris returned non-finite {component} {} (rc={rc})",
                    xx[i]
                ));
            }
        }
        // Record the source actually used (still under the global
        // lock) so `last_source`/`planet_longitude_strict` can surface
        // a silent Moshier fallback to the caller.
        let source = EphemerisSource::from_returned_iflag(rc);
        *lock_source(&self.last_source) = Some(source);
        Ok((xx, rc, source))
    }

    /// Full position array `[lon, lat, dist, ...]` for an engine
    /// planet ID (0=Sun .. 6=Saturn, 7=Rahu, 8=Ketu), sharing the
    /// exact calc path of `planet_longitude`: same flags, same
    /// per-call settings application, same `last_source` recording.
    ///
    /// Ketu (8) has no C body: it is derived from Rahu as the
    /// antipode — longitude +180 degrees (mod 360), latitude negated,
    /// distance unchanged (speeds likewise: lon/dist speeds unchanged,
    /// lat speed negated). This mirrors the service/drik convention
    /// `ketu = (rahu + 180) % 360` for longitude (service.py:203,788;
    /// drik `ketu` lambda) and extends it geometrically to lat/dist;
    /// in the oracle both node latitudes are exactly 0.0, so the
    /// negation is exact there.
    fn calc_body(&self, jd_ut: f64, planet: u8) -> Result<[f64; 6], String> {
        Ok(self.calc_body_with_source(jd_ut, planet)?.0)
    }

    /// Like [`SwissEphemeris::calc_body`], but also returns the
    /// ephemeris source from the same locked `swe_calc_ut` call so
    /// strict-mode checks are atomic even when one instance is shared
    /// across threads.
    fn calc_body_with_source(
        &self,
        jd_ut: f64,
        planet: u8,
    ) -> Result<([f64; 6], EphemerisSource), String> {
        if !jd_ut.is_finite() {
            return Err(format!("jd_ut must be finite, got {jd_ut}"));
        }
        if planet == 8 {
            let (mut xx, source) = self.calc_body_with_source(jd_ut, 7)?;
            xx[0] = (xx[0].rem_euclid(360.0) + 180.0).rem_euclid(360.0);
            xx[1] = -xx[1];
            xx[4] = -xx[4];
            return Ok((xx, source));
        }
        // Rahu body by node mode, mirroring the service: `_node_longitude`
        // selects `swe.TRUE_NODE` vs `swe.MEAN_NODE` by profile
        // `node_type`, and the drik path (`PLANET_FLAGS`, incl.
        // SEFLG_TRUEPOS|SEFLG_SPEED in `calc_sidereal`) uses the body
        // chosen by `drik.set_planet_list`. Node selection is a body-id
        // choice, not an iflag bit; the flag composition is unchanged.
        let body = match planet {
            0 => sweph_sys::SE_SUN,
            1 => sweph_sys::SE_MOON,
            2 => sweph_sys::SE_MARS,
            3 => sweph_sys::SE_MERCURY,
            4 => sweph_sys::SE_JUPITER,
            5 => sweph_sys::SE_VENUS,
            6 => sweph_sys::SE_SATURN,
            7 => match self.node_mode {
                NodeMode::Mean => sweph_sys::SE_MEAN_NODE,
                NodeMode::True => sweph_sys::SE_TRUE_NODE,
            },
            _ => return Err(format!("unknown planet id {planet} (expected 0..=8)")),
        };
        let (xx, _rc, source) = self.calc_sidereal_with_source(jd_ut, body)?;
        Ok((xx, source))
    }
}

#[cfg(feature = "swiss")]
impl Default for SwissEphemeris {
    /// Lahiri ayanamsa, mean node mode, no explicit ephemeris path.
    fn default() -> Self {
        SwissEphemeris::new(AyanamsaMode::Lahiri)
    }
}

#[cfg(feature = "swiss")]
impl Ephemeris for SwissEphemeris {
    /// Longitude in degrees `0..360` (sidereal, or tropical for
    /// [`AyanamsaMode::Tropical`]).
    ///
    /// Planet IDs: 0=Sun, 1=Moon, 2=Mars, 3=Mercury, 4=Jupiter,
    /// 5=Venus, 6=Saturn, 7=Rahu (`SE_MEAN_NODE` by default;
    /// `SE_TRUE_NODE` when this instance's [`NodeMode`] is `True`),
    /// 8=Ketu (Rahu + 180°, mod 360, in both node modes).
    fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        // Shared calc path (see `calc_body`): this is exactly the
        // pre-refactor computation — same flags, same single
        // rem_euclid(360) normalisation of xx[0], same Ketu derivation
        // — so longitude results are bit-identical.
        Ok(self.calc_body(jd_ut, planet)?[0].rem_euclid(360.0))
    }

    /// Exact `FLG_SPEED` longitude speed via the inherent method
    /// (fully-qualified call, so there is no recursion ambiguity
    /// between the trait override and the inherent implementation).
    fn planet_longitude_speed_deg_day(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
        SwissEphemeris::planet_longitude_speed_deg_day(self, jd_ut, planet)
    }

    /// Longitude and exact speed from a single `swe_calc_ut` call
    /// (`FLG_SPEED` gives xx[3] alongside xx[0]).
    fn planet_longitude_and_speed(&self, jd_ut: f64, planet: u8) -> Result<(f64, f64), String> {
        let xx = self.calc_body(jd_ut, planet)?;
        Ok((xx[0].rem_euclid(360.0), xx[3]))
    }

    /// Exact apparent rise/set via `swe_rise_trans` with the C default
    /// bits (upper limb, refraction, apparent position), matching the
    /// live hosted API's `RiseSetOptions::standard()` composition.
    fn rise_set_apparent(
        &self,
        jd_ut_seed: f64,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        Some(self.rise_set(
            jd_ut_seed,
            0,
            rising,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::standard(),
        ))
    }

    /// Exact ayanamsa via `swe_get_ayanamsa_ex_ut` under this instance's mode.
    fn ayanamsa_deg(&self, jd_ut: f64) -> Option<f64> {
        SwissEphemeris::ayanamsa_deg(self, jd_ut).ok()
    }

    fn ayanamsa_deg_for_mode(&self, jd_ut: f64, mode: AyanamsaMode) -> Option<f64> {
        SwissEphemeris::ayanamsa_deg_for_mode(self, jd_ut, mode).ok()
    }

    /// Apparent rise/set for Sun/Moon/planets using `swe_rise_trans` with
    /// `RiseSetOptions::standard()` (upper limb + refraction).
    fn rise_set_apparent_body(
        &self,
        jd_ut_seed: f64,
        body: u8,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        Some(self.rise_set(
            jd_ut_seed,
            body,
            rising,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::standard(),
        ))
    }

    /// Exact houses via `swe_houses_ex` under this instance's ayanamsa.
    fn houses(
        &self,
        jd_ut: f64,
        lat_deg: f64,
        lon_deg: f64,
        hsys: u8,
    ) -> Option<Result<HousesResult, String>> {
        Some(SwissEphemeris::houses(self, jd_ut, lat_deg, lon_deg, hsys))
    }

    /// Exact drik Hindu-rising rise/set for Sun/Moon/planets.
    fn rise_set_hindu(
        &self,
        jd_ut_seed: f64,
        body: u8,
        rising: bool,
        lat_deg: f64,
        lon_deg: f64,
        elevation_m: f64,
    ) -> Option<Result<Option<f64>, String>> {
        Some(self.rise_set(
            jd_ut_seed,
            body,
            rising,
            lat_deg,
            lon_deg,
            elevation_m,
            RiseSetOptions::hindu(),
        ))
    }
}

#[cfg(all(test, feature = "swiss"))]
mod tests {
    use super::*;

    /// Delhi birth 01/01/1990 12:34 +5:30.
    const JD: f64 = 2447892.794444;
    /// PyJHora century `.se1` files (read-only use).
    const EPHE_DIR: &str = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe";

    /// Expected Lahiri sidereal longitudes, planet IDs 0..=8.
    const EXPECTED: [(&str, f64); 9] = [
        ("Sun", 256.889783),
        ("Moon", 306.782481),
        ("Mars", 226.144113),
        ("Mercury", 272.007354),
        ("Jupiter", 71.452499),
        ("Venus", 282.526930),
        ("Saturn", 261.919973),
        ("Rahu(mean)", 294.725163),
        ("Ketu", 114.725163),
    ];

    /// Fixed tolerance for the .se1 known-answer checks. There is
    /// deliberately no relaxed-tolerance fallback: strict source
    /// assertions (below) guarantee the files are actually in use.
    const TOL_DEG: f64 = 0.002;

    /// Resolve the `.se1` directory for the file-backed tests.
    ///
    /// Hermeticity contract (env-guard pattern as in the panchanga
    /// crate's ignored real-ephemeris test):
    /// - `JHORA_EPHE_DIR` **set**: that directory *must* exist — a
    ///   missing directory fails the test immediately (no skip, no
    ///   relaxed tolerance).
    /// - `JHORA_EPHE_DIR` **unset**: fall back to the historical
    ///   default PyJHora ephe dir when present (preserving the
    ///   signed-off known-answer coverage on the dev host); when it
    ///   is absent too, print an explicit skip message and return
    ///   `None` (callers return early).
    fn resolve_ephe_dir_for_test() -> Option<PathBuf> {
        match std::env::var("JHORA_EPHE_DIR") {
            Ok(dir) => {
                let path = PathBuf::from(dir);
                assert!(
                    path.is_dir(),
                    "JHORA_EPHE_DIR is set to {} but that directory does not exist \
                     (set JHORA_EPHE_DIR to the PyJHora .se1 dir, or unset it)",
                    path.display()
                );
                Some(path)
            }
            Err(_) => {
                let default = PathBuf::from(EPHE_DIR);
                if default.is_dir() {
                    Some(default)
                } else {
                    eprintln!(
                        "skipping: JHORA_EPHE_DIR not set and default ephe dir {} not present \
                         (set JHORA_EPHE_DIR to the PyJHora .se1 dir to run this test)",
                        default.display()
                    );
                    None
                }
            }
        }
    }

    fn angular_diff(a: f64, b: f64) -> f64 {
        (a - b).rem_euclid(360.0).min((b - a).rem_euclid(360.0))
    }

    #[test]
    fn known_answer_lahiri_positions() {
        // Skip-with-message only when no .se1 dir can be resolved at
        // all (env unset + default absent). When JHORA_EPHE_DIR is set
        // the resolver asserts existence (test fails if missing).
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let tol = TOL_DEG;
        eprintln!(
            "known-answer test: ephe dir {}, tolerance {tol} deg, strict (Swiss .se1 only)",
            ephe_dir.display()
        );
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let mut failures: Vec<String> = Vec::new();
        for (planet, (name, expected)) in EXPECTED.iter().enumerate() {
            // Strict API: errors unless the source actually used was
            // the Swiss .se1 files (no silent Moshier substitution).
            let got = match eph.planet_longitude_strict(JD, planet as u8) {
                Ok(v) => v,
                Err(e) => {
                    failures.push(format!("{name} (planet {planet}): strict failed: {e}"));
                    continue;
                }
            };
            // Ketu (8) is derived from Rahu, so its recorded source is
            // the node's; for the C bodies assert Swiss directly.
            let source_note = if planet < 8 {
                format!("source={:?}", eph.last_source())
            } else {
                "source=derived(Rahu+180)".to_string()
            };
            if planet < 8 && eph.last_source() != Some(EphemerisSource::SwissEph) {
                failures.push(format!(
                    "{name} (planet {planet}): last_source={:?}, expected SwissEph",
                    eph.last_source()
                ));
            }
            let diff = angular_diff(got, *expected);
            eprintln!(
                "{name:>10} planet={planet} got={got:.6} expected={expected:.6} diff={diff:.6} deg  {source_note}"
            );
            if diff > tol {
                failures.push(format!(
                    "{name} (planet {planet}): got {got:.6}, expected {expected:.6}, diff {diff:.6} > tolerance {tol}"
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn swiss_files_actually_used_for_sun_and_moon() {
        // Only meaningful when a PyJHora .se1 directory resolves:
        // the C library must report SEFLG_SWIEPH, not a silent
        // SEFLG_MOSEPH substitution, for file-based bodies. (With
        // JHORA_EPHE_DIR set-but-missing the resolver fails the test.)
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        for body in [sweph_sys::SE_SUN, sweph_sys::SE_MOON] {
            let (_lon, flags) = eph.calc_sidereal(JD, body).unwrap();
            assert_eq!(
                flags & sweph_sys::SEFLG_EPHMASK,
                sweph_sys::SEFLG_SWIEPH,
                "body {body}: expected Swiss .se1 source, returned flags {flags}"
            );
        }
        // The public strict API must agree (and record SwissEph).
        for planet in [0_u8, 1_u8] {
            eph.planet_longitude_strict(JD, planet).unwrap();
            assert_eq!(eph.last_source(), Some(EphemerisSource::SwissEph));
        }
    }

    #[test]
    fn ketu_is_rahu_plus_180() {
        // Hermeticity: needs a real .se1-backed ephemeris like the
        // known-answer test; skip-with-message when unresolvable
        // (resolver fails the test if JHORA_EPHE_DIR is set-but-missing).
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let rahu = eph.planet_longitude(JD, 7).unwrap();
        let ketu = eph.planet_longitude(JD, 8).unwrap();
        assert!((angular_diff(ketu, rahu + 180.0)) < 1e-9);
    }

    #[test]
    fn true_node_rahu_matches_pyswisseph_oracle() {
        // Env-guarded like the known-answer test (resolver: set-but-
        // missing JHORA_EPHE_DIR fails; unset+unresolvable skips).
        // Oracle: pyswisseph 2.10.03 (same C version as vendored),
        // set_sid_mode(SIDM_LAHIRI), calc_ut(jd, TRUE_NODE resp.
        // MEAN_NODE, FLG_SWIEPH|FLG_SIDEREAL|FLG_TRUEPOS|FLG_SPEED)
        // — the drik PLANET_FLAGS composition with the body chosen by
        // `set_planet_list`. Dates: Delhi-1990 and Mumbai-2000 sample
        // JDs from parity/panchanga_vectors.json.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph_true = SwissEphemeris::with_ephe_path_and_node(
            AyanamsaMode::Lahiri,
            &ephe_dir,
            NodeMode::True,
        );
        assert_eq!(eph_true.node_mode(), NodeMode::True);
        let eph_mean = SwissEphemeris::with_ephe_path_and_node(
            AyanamsaMode::Lahiri,
            &ephe_dir,
            NodeMode::Mean,
        );
        // (jd_ut, expected mean Rahu, expected true Rahu)
        const CASES: [(f64, f64, f64); 2] = [
            (2447892.794444, 294.725162661, 293.145151747), // Delhi 01/01/1990 12:34 +5:30
            (2451604.270139, 98.046579685, 99.350329322),   // Mumbai 29/02/2000 23:59 +5:30
        ];
        for (jd, mean_exp, true_exp) in CASES {
            let got_true = eph_true.planet_longitude_strict(jd, 7).unwrap();
            assert_eq!(eph_true.last_source(), Some(EphemerisSource::SwissEph));
            let got_mean = eph_mean.planet_longitude_strict(jd, 7).unwrap();
            let d_true = angular_diff(got_true, true_exp);
            let d_mean = angular_diff(got_mean, mean_exp);
            eprintln!(
                "jd={jd} true got={got_true:.6} oracle={true_exp:.6} diff={d_true:.6} deg; \
                 mean got={got_mean:.6} oracle={mean_exp:.6} diff={d_mean:.6} deg"
            );
            assert!(
                d_true <= 1e-4,
                "true Rahu at jd={jd}: diff {d_true} > 1e-4 goal"
            );
            assert!(
                d_mean <= 1e-4,
                "mean Rahu at jd={jd}: diff {d_mean} > 1e-4 goal"
            );
        }
    }

    #[test]
    fn mean_vs_true_node_difference_engages_over_year() {
        // Node longitudes are analytic (no file dependence), but use
        // the resolved .se1 dir when available for determinism.
        let (mean_eph, true_eph) = match resolve_ephe_dir_for_test() {
            Some(dir) => (
                SwissEphemeris::with_ephe_path_and_node(AyanamsaMode::Lahiri, &dir, NodeMode::Mean),
                SwissEphemeris::with_ephe_path_and_node(AyanamsaMode::Lahiri, &dir, NodeMode::True),
            ),
            None => (
                SwissEphemeris::new(AyanamsaMode::Lahiri),
                SwissEphemeris::new(AyanamsaMode::Lahiri).with_node_mode(NodeMode::True),
            ),
        };
        let mut min_signed = f64::INFINITY;
        let mut max_signed = f64::NEG_INFINITY;
        for i in 0..36 {
            let jd = JD + f64::from(i) * 10.0;
            let mean = mean_eph.planet_longitude(jd, 7).unwrap();
            let tru = true_eph.planet_longitude(jd, 7).unwrap();
            let signed = (tru - mean + 180.0).rem_euclid(360.0) - 180.0;
            min_signed = min_signed.min(signed);
            max_signed = max_signed.max(signed);
        }
        let max_abs = min_signed.abs().max(max_signed.abs());
        eprintln!(
            "true-mean Rahu diff over 36 samples (10d step from Delhi JD): \
             [{min_signed:+.6}, {max_signed:+.6}] deg, max|diff|={max_abs:.6} deg"
        );
        assert!(
            max_abs > 0.01,
            "NodeMode::True must actually engage (max|diff|={max_abs})"
        );
        // Sanity bound: daily pyswisseph scan of 1990 peaked at 1.823648°.
        assert!(max_abs < 2.5, "true-mean diff implausibly large: {max_abs}");
    }

    #[test]
    fn ketu_is_rahu_plus_180_in_both_node_modes() {
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        for mode in [NodeMode::Mean, NodeMode::True] {
            let eph =
                SwissEphemeris::with_ephe_path_and_node(AyanamsaMode::Lahiri, &ephe_dir, mode);
            assert_eq!(eph.node_mode(), mode);
            let rahu = eph.planet_longitude(JD, 7).unwrap();
            let ketu = eph.planet_longitude(JD, 8).unwrap();
            assert!(
                angular_diff(ketu, rahu + 180.0) < 1e-9,
                "mode {mode:?}: ketu {ketu} != rahu+180 ({rahu})"
            );
        }
    }

    #[test]
    fn default_node_mode_is_mean_bit_identical() {
        // Defaults: enum, new(), with_ephe_path(), Default — all Mean.
        assert_eq!(NodeMode::default(), NodeMode::Mean);
        assert_eq!(
            SwissEphemeris::new(AyanamsaMode::Lahiri).node_mode(),
            NodeMode::Mean
        );
        assert_eq!(SwissEphemeris::default().node_mode(), NodeMode::Mean);
        let td = std::env::temp_dir();
        assert_eq!(
            SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &td).node_mode(),
            NodeMode::Mean
        );
        // Builder-style switching round-trips the accessor.
        let switched = SwissEphemeris::new(AyanamsaMode::Lahiri).with_node_mode(NodeMode::True);
        assert_eq!(switched.node_mode(), NodeMode::True);
        assert_eq!(
            switched.with_node_mode(NodeMode::Mean).node_mode(),
            NodeMode::Mean
        );
        // Bit-identical Rahu: default (Mean) vs explicit Mean, same dir.
        if let Some(ephe_dir) = resolve_ephe_dir_for_test() {
            let dflt = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
            let explicit = SwissEphemeris::with_ephe_path_and_node(
                AyanamsaMode::Lahiri,
                &ephe_dir,
                NodeMode::Mean,
            );
            assert_eq!(
                dflt.planet_longitude(JD, 7).unwrap(),
                explicit.planet_longitude(JD, 7).unwrap()
            );
            assert_eq!(
                dflt.planet_longitude(JD, 8).unwrap(),
                explicit.planet_longitude(JD, 8).unwrap()
            );
        }
    }

    #[test]
    fn strict_errs_on_moshier_fallback_but_nonstrict_returns_value() {
        // Point at a directory that does not exist: the C library
        // silently substitutes Moshier. Non-strict must still return
        // a longitude (and record Moshier); strict must err naming
        // the Moshier fallback.
        let missing = std::env::temp_dir().join("jyotish-ephem-nonexistent-ephe-dir-m7");
        assert!(
            !missing.exists(),
            "test precondition: {} must not exist",
            missing.display()
        );
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &missing);
        assert_eq!(
            eph.last_source(),
            None,
            "no calculation yet on a fresh instance"
        );

        let value = eph
            .planet_longitude(JD, 0)
            .expect("non-strict planet_longitude returns the Moshier value");
        assert!(value.is_finite() && (0.0..360.0).contains(&value));
        assert_eq!(eph.last_source(), Some(EphemerisSource::Moshier));

        let err = eph
            .planet_longitude_strict(JD, 0)
            .expect_err("strict must reject the Moshier fallback");
        assert!(
            err.contains("Moshier") && err.contains("fallback"),
            "strict error must name the Moshier fallback, got: {err}"
        );
    }

    #[test]
    fn with_ephe_path_checked_validates_directory() {
        let missing = std::env::temp_dir().join("jyotish-ephem-nonexistent-ephe-dir-m7");
        let err = SwissEphemeris::with_ephe_path_checked(AyanamsaMode::Lahiri, &missing)
            .expect_err("missing dir must be rejected");
        assert!(
            err.contains(&missing.display().to_string()),
            "error names path: {err}"
        );
        // An existing directory (temp dir) is accepted and recorded.
        let td = std::env::temp_dir();
        let ok = SwissEphemeris::with_ephe_path_checked(AyanamsaMode::Lahiri, &td).unwrap();
        assert_eq!(ok.ephe_path(), Some(td.as_path()));
    }

    #[test]
    fn ephemeris_source_from_iflag_masks_ephmask() {
        // Masking: unrelated flag bits must not affect the decoded source.
        assert_eq!(
            EphemerisSource::from_returned_iflag(
                sweph_sys::SEFLG_SWIEPH | sweph_sys::SEFLG_SIDEREAL | sweph_sys::SEFLG_SPEED
            ),
            EphemerisSource::SwissEph
        );
        assert_eq!(
            EphemerisSource::from_returned_iflag(sweph_sys::SEFLG_MOSEPH | sweph_sys::SEFLG_SPEED),
            EphemerisSource::Moshier
        );
        assert_eq!(
            EphemerisSource::from_returned_iflag(sweph_sys::SEFLG_JPLEPH),
            EphemerisSource::Other(sweph_sys::SEFLG_JPLEPH as u16)
        );
        assert_eq!(
            EphemerisSource::from_returned_iflag(0),
            EphemerisSource::Other(0)
        );
    }

    #[test]
    fn ayanamsa_mode_values_match_swe_constants() {
        // Existing variants keep their exact historical C values.
        assert_eq!(
            AyanamsaMode::FaganBradley.swe_sid_mode(),
            Some(sweph_sys::SE_SIDM_FAGAN_BRADLEY)
        );
        assert_eq!(
            AyanamsaMode::Lahiri.swe_sid_mode(),
            Some(sweph_sys::SE_SIDM_LAHIRI)
        );
        assert_eq!(AyanamsaMode::Lahiri.swe_sid_mode(), Some(1));
        assert_eq!(
            AyanamsaMode::Raman.swe_sid_mode(),
            Some(sweph_sys::SE_SIDM_RAMAN)
        );
        assert_eq!(
            AyanamsaMode::Kp.swe_sid_mode(),
            Some(sweph_sys::SE_SIDM_KRISHNAMURTI)
        );
        assert_eq!(AyanamsaMode::Yukteshwar.swe_sid_mode(), Some(7));
        assert_eq!(AyanamsaMode::TrueChitra.swe_sid_mode(), Some(27));
        assert_eq!(AyanamsaMode::TruePushya.swe_sid_mode(), Some(29));
        // New modes: exact values from vendored swephexp.h.
        assert_eq!(AyanamsaMode::SuryaSiddhanta.swe_sid_mode(), Some(21));
        assert_eq!(AyanamsaMode::SsCitra.swe_sid_mode(), Some(26));
        assert_eq!(AyanamsaMode::Ushashashi.swe_sid_mode(), Some(4));
        assert_eq!(AyanamsaMode::SuryaSiddhantaMsun.swe_sid_mode(), Some(22));
        assert_eq!(AyanamsaMode::Aryabhata.swe_sid_mode(), Some(23));
        assert_eq!(AyanamsaMode::AryabhataMsun.swe_sid_mode(), Some(24));
        assert_eq!(AyanamsaMode::SsRevati.swe_sid_mode(), Some(25));
        assert_eq!(AyanamsaMode::TrueRevati.swe_sid_mode(), Some(28));
        assert_eq!(AyanamsaMode::TrueMula.swe_sid_mode(), Some(35));
        assert_eq!(AyanamsaMode::KpSenthil.swe_sid_mode(), Some(45));
        // Tropical has no C sidereal mode (SEFLG_TROPICAL is 0); the
        // header has no TRUE_LAHIRI define either, so no such variant.
        assert_eq!(AyanamsaMode::Tropical.swe_sid_mode(), None);
        assert!(AyanamsaMode::Tropical.is_tropical());
        assert!(!AyanamsaMode::Lahiri.is_tropical());
        // Header evidence pins, independent of sweph-sys exports:
        // SURYASIDDHANTA=21, SURYASIDDHANTA_MSUN=22, SS_CITRA=26.
        // (Values are asserted numerically above; MSUN is not exposed
        // as a variant by this API.)
    }

    #[test]
    fn new_ayanamsa_modes_match_pyswisseph_oracle() {
        // Env-guarded via resolve_ephe_dir_for_test.
        //
        // Oracle: pyswisseph 2.10.03 (same C sources as sweph-sys).
        // - SuryaSiddhanta: set_sid_mode(SIDM_SURYASIDDHANTA=21),
        //   calc_ut(MOON/SUN, FLG_SWIEPH|FLG_SIDEREAL|FLG_TRUEPOS|
        //   FLG_SPEED), houses_ex(..., b'P', same flags).
        // - SsCitra: set_sid_mode(SIDM_SS_CITRA=26), same flags.
        // - Tropical: no set_sid_mode; calc_ut with
        //   FLG_SWIEPH|FLG_SPEED (PyJHora Tropical planet branch) and
        //   houses_ex with FLG_SWIEPH only (PyJHora Tropical house
        //   branch). FLG_TROPICAL is 0 in swephexp.h.
        // Expected values below are printed by the Python oracle run;
        // tolerance goal <= 1e-4 degree.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        // (mode, label, jd, lat, lon, sun, moon, ascendant)
        type Case = (AyanamsaMode, &'static str, f64, f64, f64, f64, f64, f64);
        const CASES: [Case; 6] = [
            (
                AyanamsaMode::SuryaSiddhanta,
                "SuryaSiddhanta Delhi",
                2447892.794444,
                28.6139,
                77.209,
                259.851815945,
                309.744508505,
                358.850369300,
            ),
            (
                AyanamsaMode::SuryaSiddhanta,
                "SuryaSiddhanta Mumbai",
                2451604.270139,
                19.076,
                72.8777,
                319.589324686,
                257.838191092,
                213.668856133,
            ),
            (
                AyanamsaMode::SsCitra,
                "SsCitra Delhi",
                2447892.794444,
                28.6139,
                77.209,
                257.741111505,
                307.633804065,
                356.739664860,
            ),
            (
                AyanamsaMode::SsCitra,
                "SsCitra Mumbai",
                2451604.270139,
                19.076,
                72.8777,
                317.478620246,
                255.727486652,
                211.558151693,
            ),
            (
                AyanamsaMode::Tropical,
                "Tropical Delhi",
                2447892.794444,
                28.6139,
                77.209,
                280.604700073,
                330.502985282,
                19.609043151,
            ),
            (
                AyanamsaMode::Tropical,
                "Tropical Mumbai",
                2451604.270139,
                19.076,
                72.8777,
                340.477072599,
                278.731499767,
                234.562349364,
            ),
        ];
        let mut max_diff = 0.0_f64;
        for (mode, label, jd, lat, lon, sun_exp, moon_exp, asc_exp) in CASES {
            let eph = SwissEphemeris::with_ephe_path(mode, &ephe_dir);
            let sun = eph.planet_longitude_strict(jd, 0).unwrap();
            assert_eq!(eph.last_source(), Some(EphemerisSource::SwissEph));
            let moon = eph.planet_longitude_strict(jd, 1).unwrap();
            assert_eq!(eph.last_source(), Some(EphemerisSource::SwissEph));
            let h = eph.houses(jd, lat, lon, b'P').unwrap();
            let ds = angular_diff(sun, sun_exp);
            let dm = angular_diff(moon, moon_exp);
            let da = angular_diff(h.ascendant_deg, asc_exp);
            max_diff = max_diff.max(ds).max(dm).max(da);
            eprintln!(
                "{label}: Sun={sun:.9} (oracle {sun_exp:.9}, diff {ds:.3e}) \
                 Moon={moon:.9} (oracle {moon_exp:.9}, diff {dm:.3e}) \
                 Asc={:.9} (oracle {asc_exp:.9}, diff {da:.3e})",
                h.ascendant_deg
            );
            assert!(
                ds <= 1e-4,
                "{label}: Sun diff {ds} > 1e-4 goal (got {sun}, oracle {sun_exp})"
            );
            assert!(
                dm <= 1e-4,
                "{label}: Moon diff {dm} > 1e-4 goal (got {moon}, oracle {moon_exp})"
            );
            assert!(
                da <= 1e-4,
                "{label}: ascendant diff {da} > 1e-4 goal (got {}, oracle {asc_exp})",
                h.ascendant_deg
            );
        }
        eprintln!("new ayanamsa modes oracle: max diff = {max_diff:.3e} deg");
    }

    #[test]
    fn tropical_flag_handling_matches_pyjhora_profile() {
        // Tropical: no SIDEREAL (and no TRUEPOS, matching PyJHora's
        // FLG_SWIEPH|FLG_SPEED branch); sidereal modes keep the
        // historical SWIEPH|SIDEREAL|TRUEPOS|SPEED composition.
        // Bind both instances to the resolved `.se1` directory: a
        // pathless `SwissEphemeris::new` relies on process-global C
        // state, which other tests in this binary also touch.
        let Some(dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let tropical = SwissEphemeris::with_ephe_path(AyanamsaMode::Tropical, &dir);
        let (_, flags) = tropical.calc_sidereal(JD, sweph_sys::SE_SUN).unwrap();
        assert_eq!(
            flags & sweph_sys::SEFLG_SIDEREAL,
            0,
            "Tropical calc must not carry SEFLG_SIDEREAL"
        );
        assert_eq!(
            flags & sweph_sys::SEFLG_TRUEPOS,
            0,
            "Tropical planet flags mirror PyJHora's FLG_SWIEPH|FLG_SPEED branch"
        );
        assert_ne!(flags & sweph_sys::SEFLG_SPEED, 0);
        assert_ne!(flags & sweph_sys::SEFLG_SWIEPH, 0);

        let lahiri = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &dir);
        let (_, flags) = lahiri.calc_sidereal(JD, sweph_sys::SE_SUN).unwrap();
        assert_ne!(flags & sweph_sys::SEFLG_SIDEREAL, 0);
        assert_ne!(flags & sweph_sys::SEFLG_TRUEPOS, 0);
        assert_ne!(flags & sweph_sys::SEFLG_SPEED, 0);

        // Houses: Tropical ascendant is tropical (roughly the Lahiri
        // ascendant plus the ayanamsa), not sidereal.
        let t = tropical.houses(JD, 28.6139, 77.209, b'P').unwrap();
        let l = lahiri.houses(JD, 28.6139, 77.209, b'P').unwrap();
        let gap = angular_diff(t.ascendant_deg, l.ascendant_deg);
        eprintln!(
            "Delhi asc: Tropical={:.9} Lahiri={:.9} gap={gap:.6} deg",
            t.ascendant_deg, l.ascendant_deg
        );
        assert!(
            (20.0..30.0).contains(&gap),
            "Tropical ascendant must differ from Lahiri by the ayanamsa (~24 deg), got {gap}"
        );
    }

    #[test]
    fn houses_placidus_matches_pyswisseph_oracle() {
        // Env-guarded via resolve_ephe_dir_for_test (set-but-missing
        // JHORA_EPHE_DIR fails; unset+unresolvable skips).
        // Oracle: pyswisseph 2.10.03, SIDM_LAHIRI,
        // houses_ex(jd, lat, lon, b'P',
        // FLG_SWIEPH|FLG_SIDEREAL|FLG_TRUEPOS|FLG_SPEED) — the
        // drik.ascendant flag base (its BIT_HINDU_RISING composite is
        // measured inert in houses_ex; see `houses` docs). Cusps
        // below are the pyswisseph 12-tuple (= C cusp[1..=12]).
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        // (jd, lat, lon, asc, mc, cusp4) — cusp4 = index 3, the
        // Placidus spot-cusp checked at the <=1e-3 goal.
        const CASES: [(f64, f64, f64, f64, f64, f64); 2] = [
            (
                2447892.794444,
                28.6139,
                77.209,
                355.888336242,
                259.058109231,
                79.058109231,
            ),
            (
                2451604.270139,
                19.076,
                72.8777,
                210.706822636,
                122.928332855,
                302.928332855,
            ),
        ];
        for (jd, lat, lon, asc_exp, mc_exp, cusp4_exp) in CASES {
            let r = eph.houses(jd, lat, lon, b'P').unwrap();
            eprintln!(
                "jd={jd} P asc={:.6} (exp {asc_exp:.6}) mc={:.6} (exp {mc_exp:.6}) \
                 cusp4={:.6} (exp {cusp4_exp:.6})",
                r.ascendant_deg, r.mc_deg, r.cusps_deg[3]
            );
            assert!(
                angular_diff(r.ascendant_deg, asc_exp) <= 1e-4,
                "ascendant at jd={jd}: diff {} > 1e-4 goal",
                angular_diff(r.ascendant_deg, asc_exp)
            );
            assert!(angular_diff(r.mc_deg, mc_exp) <= 1e-4, "MC at jd={jd}");
            assert!(
                angular_diff(r.cusps_deg[3], cusp4_exp) <= 1e-3,
                "Placidus cusp 4 spot-check at jd={jd}"
            );
            // Placidus cusp 1 is the ascendant.
            assert!(angular_diff(r.cusps_deg[0], r.ascendant_deg) < 1e-9);
            assert!(r.cusps_deg.iter().all(|c| (0.0..360.0).contains(c)));
        }
        // Full Delhi Placidus cusp list at <=1e-4 (same C library).
        let r = eph.houses(JD, 28.6139, 77.209, b'P').unwrap();
        const DELHI_P_CUSPS: [f64; 12] = [
            355.888336242,
            29.612204167,
            55.568618576,
            79.058109231,
            104.290032147,
            135.633893368,
            175.888336242,
            209.612204167,
            235.568618576,
            259.058109231,
            284.290032147,
            315.633893368,
        ];
        for (i, exp) in DELHI_P_CUSPS.iter().enumerate() {
            assert!(
                angular_diff(r.cusps_deg[i], *exp) <= 1e-4,
                "Delhi Placidus cusp {} diff {}",
                i + 1,
                angular_diff(r.cusps_deg[i], *exp)
            );
        }
    }

    #[test]
    fn houses_koch_k_supported_and_differs_from_placidus() {
        // 'K' is Koch in the C library (distinct cusps), unlike
        // PyJHora's KP bhava method which uses Placidus 'P'
        // (drik.bhaava_madhya_kp). Oracle: pyswisseph houses_ex 'K'.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let koch = eph.houses(JD, 28.6139, 77.209, b'K').unwrap();
        let plac = eph.houses(JD, 28.6139, 77.209, b'P').unwrap();
        assert!(angular_diff(koch.ascendant_deg, 355.888336242) <= 1e-4);
        assert!(angular_diff(koch.cusps_deg[1], 28.573320036) <= 1e-4);
        assert!(
            angular_diff(koch.cusps_deg[1], plac.cusps_deg[1]) > 0.5,
            "Koch cusp 2 must differ from Placidus cusp 2 ({} vs {})",
            koch.cusps_deg[1],
            plac.cusps_deg[1]
        );
    }

    #[test]
    fn houses_input_validation_errors() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        // Latitude: poles (C errors there too) and beyond, non-finite.
        for lat in [90.0, -90.0, 91.0, f64::NAN, f64::INFINITY] {
            assert!(eph.houses(JD, lat, 77.209, b'P').is_err(), "lat={lat}");
        }
        assert!(
            eph.houses(f64::NAN, 28.6139, 77.209, b'P').is_err(),
            "jd NaN"
        );
        assert!(eph.houses(JD, 28.6139, f64::NAN, b'P').is_err(), "lon NaN");
        // 'G' needs 36 cusps — rejected, naming the reason.
        let g_err = eph.houses(JD, 28.6139, 77.209, b'G').unwrap_err();
        assert!(g_err.contains("36"), "G error: {g_err}");
        // Unknown/lowercase codes: rejected, not silently Placidus.
        for sys in [b'Z', b'1', b' ', b'p'] {
            let err = eph.houses(JD, 28.6139, 77.209, sys).unwrap_err();
            assert!(err.contains("unsupported"), "sys={sys:?}: {err}");
        }
    }

    #[test]
    fn houses_does_not_record_last_source_documented_semantics() {
        // swe_houses_ex returns OK/ERR, not the iflag used, and houses
        // consume no .se1 planet positions — so houses() leaves the
        // last_source cell untouched (documented on `houses`).
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        assert_eq!(eph.last_source(), None);
        let r = eph.houses(JD, 28.6139, 77.209, b'P').unwrap();
        assert!(r.ascendant_deg.is_finite());
        assert_eq!(eph.last_source(), None, "houses() must not record a source");
    }

    #[test]
    fn moon_lat_dist_match_pyswisseph_oracle() {
        // Env-guarded via resolve_ephe_dir_for_test (set-but-missing
        // JHORA_EPHE_DIR fails; unset+unresolvable skips).
        // Oracle: pyswisseph 2.10.03, SIDM_LAHIRI,
        // calc_ut(jd, MOON, FLG_SWIEPH|FLG_SIDEREAL|FLG_TRUEPOS|FLG_SPEED)
        // returning (lon, lat, dist_AU, ...). Lat goal <= 1e-4 deg,
        // dist goal <= 1e-5 AU; actuals printed via --nocapture.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        // (jd_ut, lon, lat, dist_au)
        const CASES: [(f64, f64, f64, f64); 2] = [
            (2447892.794444, 306.782475446, 1.228037194, 0.002539016), // Delhi
            (2451604.270139, 254.876157596, 2.162883517, 0.002701323), // Mumbai
        ];
        for (jd, lon_exp, lat_exp, dist_exp) in CASES {
            let (lon, lat, dist) = eph.planet_position(jd, 1).unwrap();
            assert_eq!(
                eph.last_source(),
                Some(EphemerisSource::SwissEph),
                "position call must record source like planet_longitude"
            );
            let d_lat = (lat - lat_exp).abs();
            let d_dist = (dist - dist_exp).abs();
            eprintln!(
                "jd={jd} Moon lon={lon:.9} lat={lat:.9} (diff {d_lat:.3e} deg) \
                 dist={dist:.9} AU (diff {d_dist:.3e} AU)"
            );
            assert!(angular_diff(lon, lon_exp) <= 1e-4, "Moon lon at jd={jd}");
            assert!(
                d_lat <= 1e-4,
                "Moon lat at jd={jd}: diff {d_lat} > 1e-4 goal"
            );
            assert!(
                d_dist <= 1e-5,
                "Moon dist at jd={jd}: diff {d_dist} > 1e-5 goal"
            );
            // Projections are exact components of the same calc.
            assert_eq!(eph.planet_latitude_deg(jd, 1).unwrap(), lat);
            assert_eq!(eph.planet_distance_au(jd, 1).unwrap(), dist);
            assert_eq!(eph.planet_longitude(jd, 1).unwrap(), lon);
        }
    }

    #[test]
    fn rahu_latitude_zero_and_ketu_negation_both_modes() {
        // Oracle evidence: pyswisseph MEAN_NODE and TRUE_NODE both
        // return latitude exactly 0.0 at Delhi and Mumbai JDs (the
        // node lies on the ecliptic by construction in the C calc).
        // Ketu: lat = -lat(Rahu), dist = dist(Rahu), lon = Rahu+180
        // (antipode derivation in calc_body), in BOTH node modes.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        for mode in [NodeMode::Mean, NodeMode::True] {
            let eph =
                SwissEphemeris::with_ephe_path_and_node(AyanamsaMode::Lahiri, &ephe_dir, mode);
            for jd in [JD, 2451604.270139] {
                let (rahu_lon, rahu_lat, rahu_dist) = eph.planet_position(jd, 7).unwrap();
                assert!(
                    rahu_lat.abs() <= 1e-9,
                    "mode {mode:?} jd={jd}: Rahu lat {rahu_lat} (oracle 0.0)"
                );
                let (ketu_lon, ketu_lat, ketu_dist) = eph.planet_position(jd, 8).unwrap();
                assert_eq!(
                    ketu_lat, -rahu_lat,
                    "mode {mode:?} jd={jd}: Ketu lat negation"
                );
                assert_eq!(
                    ketu_dist, rahu_dist,
                    "mode {mode:?} jd={jd}: Ketu dist = Rahu dist"
                );
                assert!(angular_diff(ketu_lon, rahu_lon + 180.0) < 1e-9);
                // Individual projections agree exactly.
                assert_eq!(eph.planet_latitude_deg(jd, 8).unwrap(), ketu_lat);
                assert_eq!(eph.planet_distance_au(jd, 7).unwrap(), rahu_dist);
            }
        }
    }

    #[test]
    fn position_input_validation_errors() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        for jd in [f64::NAN, f64::INFINITY] {
            assert!(eph.planet_position(jd, 1).is_err(), "position jd={jd}");
            assert!(eph.planet_latitude_deg(jd, 1).is_err(), "lat jd={jd}");
            assert!(eph.planet_distance_au(jd, 1).is_err(), "dist jd={jd}");
        }
        assert!(eph.planet_position(JD, 9).is_err());
        assert!(eph.planet_latitude_deg(JD, 9).is_err());
        assert!(eph.planet_distance_au(JD, 200).is_err());
    }

    #[test]
    fn solar_eclipse_global_2026_matches_pyswisseph_oracle() {
        // Env-guarded via resolve_ephe_dir_for_test.
        // Oracle: pyswisseph 2.10.03, SIDM_LAHIRI set (irrelevant: flags
        // carry no SIDEREAL bit, mirroring eclipse.py DEFAULT_FLAGS),
        // sol_eclipse_when_glob(julday(2026,1,1,0)=2461041.5,
        // flags=FLG_SWIEPH, ecltype=ECL_ALLTYPES_SOLAR) ->
        // retflag 9 (ANNULAR|CENTRAL), tret slots [2],[0],[3] below.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let r = eph.solar_eclipse_when_global(2461041.5).unwrap();
        eprintln!(
            "solar global 2026: type={:?} times={:?}",
            r.eclipse_type, r.times_jd_ut
        );
        const EXP: [f64; 3] = [2461088.914433194, 2461089.008255466, 2461089.102540265];
        assert_eq!(r.times_jd_ut.len(), 3);
        for (i, exp) in EXP.iter().enumerate() {
            let d = (r.times_jd_ut[i] - exp).abs();
            assert!(d <= 1e-4, "solar global time[{i}] diff {d} > 1e-4 goal");
        }
        assert!(r.eclipse_type.annular && r.eclipse_type.central);
        assert!(!r.eclipse_type.total && !r.eclipse_type.hybrid && !r.eclipse_type.partial);
        assert_eq!(r.eclipse_type.raw_bits, 9);
    }

    #[test]
    fn solar_eclipse_local_visible_and_delhi_2026_skip_match_oracle() {
        // Oracle: pyswisseph sol_eclipse_when_loc(..., flags=FLG_SWIEPH),
        // slots [tret1, tret0, tret4]. The C search looks forward years
        // for the next *visible* eclipse: from Delhi both 2026 solar
        // eclipses are skipped and the next visible maximum is
        // 2461619.957884 (measured), which is what we assert — a plain
        // Ok(None) "not visible in 2026" outcome does not occur in this
        // API because the C search does not stop at year end.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let jd_2026_08_01 = 2461253.5; // 2026-08-01 00:00 UT
        let cases: [(f64, f64, f64, [f64; 3]); 2] = [
            // Reykjavik 2026-08-12 total (retflag 8068 incl. TOTAL bit)
            (
                64.15,
                -21.94,
                jd_2026_08_01,
                [2461265.1994756, 2461265.242230196, 2461265.283104842],
            ),
            // Madrid 2026-08-12 partial (retflag 914 incl. PARTIAL bit)
            (
                40.42,
                -3.70,
                jd_2026_08_01,
                [2461265.233872796, 2461265.272499394, 2461265.308695229],
            ),
        ];
        for (i, (lat, lon, jd, exp)) in cases.iter().enumerate() {
            let r = eph
                .solar_eclipse_when_local(*jd, *lat, *lon, 0.0)
                .unwrap()
                .expect("visible eclipse must be found");
            for (j, e) in exp.iter().enumerate() {
                let d = (r.times_jd_ut[j] - e).abs();
                assert!(d <= 1e-4, "case {i} time[{j}] diff {d} > 1e-4 goal");
            }
            if i == 0 {
                assert!(
                    r.eclipse_type.total,
                    "Reykjavik 2026-08-12 type: {:?}",
                    r.eclipse_type
                );
            } else {
                assert!(r.eclipse_type.partial && !r.eclipse_type.total);
            }
        }
        // Delhi: from just before the Feb 2026 annular eclipse, the
        // next *visible* eclipse is the 2027 one (both 2026 events
        // skipped) - asserted on exact oracle contact times.
        let delhi = eph
            .solar_eclipse_when_local(2461087.5, 28.6139, 77.209, 0.0)
            .unwrap()
            .expect("a later Delhi-visible eclipse exists");
        const DELHI_EXP: [f64; 3] = [2461619.933150092, 2461619.957883719, 2461619.981232986];
        for (j, e) in DELHI_EXP.iter().enumerate() {
            let d = (delhi.times_jd_ut[j] - e).abs();
            assert!(
                d <= 1e-4,
                "Delhi next-visible time[{j}] diff {d} > 1e-4 goal"
            );
        }
        assert!(
            delhi.times_jd_ut[1] > 2461265.5,
            "both 2026 eclipses skipped for Delhi"
        );
    }

    #[test]
    fn lunar_eclipse_2026_matches_pyswisseph_oracle() {
        // Env-guarded. Oracle: pyswisseph lun_eclipse_when(
        // julday(2026,2,1,0)=2461072.5, flags=FLG_SWIEPH,
        // ecltype=ECL_ALLTYPES_LUNAR) -> retflag 4 (TOTAL), slots
        // [tret6, tret2, tret0, tret3, tret7] (2026-03-03 total lunar).
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let r = eph.lunar_eclipse_when(2461072.5).unwrap();
        eprintln!(
            "lunar 2026: type={:?} times={:?}",
            r.eclipse_type, r.times_jd_ut
        );
        const EXP: [f64; 5] = [
            2461102.864166901,
            2461102.909781199,
            2461102.981727057,
            2461103.053676786,
            2461103.099392476,
        ];
        assert_eq!(r.times_jd_ut.len(), 5);
        for (i, exp) in EXP.iter().enumerate() {
            let d = (r.times_jd_ut[i] - exp).abs();
            assert!(d <= 1e-4, "lunar time[{i}] diff {d} > 1e-4 goal");
        }
        assert!(r.eclipse_type.total && !r.eclipse_type.partial && !r.eclipse_type.penumbral);
        // Chronological order of the five phases.
        assert!(r.times_jd_ut.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn lunar_eclipse_how_matches_pyswisseph_oracle() {
        // Env-guarded. Oracle: pyswisseph 2.10.03
        // lun_eclipse_how(peak_jd, (0,0,0), FLG_SWIEPH) at the peaks
        // returned by lun_eclipse_when(FLG_SWIEPH). Magnitudes are
        // independent of geopos; the API passes NULL geopos so the
        // C retflag is not zeroed by the observer's horizon. attr:
        // [0]=umbral magnitude, [1]=penumbral magnitude,
        // [7]=distance from opposition, [9]=saros series,
        // [10]=saros member. Expected values are the Python oracle's
        // attr slots rounded to 9 decimals.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        // (label, peak jd_ut, retflag, umbral, penumbral, opposition,
        //  saros series, saros member)
        type Case = (&'static str, f64, i32, f64, f64, f64, f64, f64);
        const CASES: [Case; 2] = [
            (
                "2026-03-03 total",
                2461102.981727057,
                4,
                1.150653272,
                2.183893918,
                0.359605385,
                133.0,
                27.0,
            ),
            (
                "2026-08-28 partial",
                2461280.675670991,
                16,
                0.929922945,
                1.964585253,
                0.464662851,
                138.0,
                29.0,
            ),
        ];
        let mut max_diff = 0.0_f64;
        for (label, peak, retflag, umbral_exp, penumbral_exp, opp_exp, saros_exp, member_exp) in
            CASES
        {
            let m = eph.lunar_eclipse_how(peak).unwrap();
            let fields = [
                ("umbral_magnitude", m.umbral_magnitude, umbral_exp),
                ("penumbral_magnitude", m.penumbral_magnitude, penumbral_exp),
                (
                    "distance_from_opposition_deg",
                    m.distance_from_opposition_deg,
                    opp_exp,
                ),
                ("saros_series", m.saros_series, saros_exp),
                ("saros_member", m.saros_member, member_exp),
            ];
            for (name, got, exp) in fields {
                let d = (got - exp).abs();
                max_diff = max_diff.max(d);
                assert!(
                    d <= 1e-6,
                    "{label}: {name} got {got}, oracle {exp}, diff {d} > 1e-6"
                );
            }
            eprintln!(
                "{label}: umbral={:.9} penumbral={:.9} opp={:.9} saros={}/{} \
                 retflag={} raw_attr[0..=10]={:?}",
                m.umbral_magnitude,
                m.penumbral_magnitude,
                m.distance_from_opposition_deg,
                m.saros_series,
                m.saros_member,
                m.eclipse_type.raw_bits,
                &m.raw_attr[..=10]
            );
            assert_eq!(m.eclipse_type.raw_bits, retflag);
            assert_eq!(m.raw_attr[0], m.umbral_magnitude);
            // C duplicates attr[0] in attr[8].
            assert_eq!(m.raw_attr[8], m.raw_attr[0]);
            // No location: azimuth/altitudes are zero in the raw array.
            assert_eq!(m.raw_attr[4], 0.0);
            assert_eq!(m.raw_attr[5], 0.0);
            assert_eq!(m.raw_attr[6], 0.0);
            if retflag == 4 {
                assert!(m.eclipse_type.total);
                assert!(!m.eclipse_type.partial);
            } else {
                assert!(m.eclipse_type.partial);
                assert!(!m.eclipse_type.total);
            }
            assert!(m.penumbral_magnitude > m.umbral_magnitude);
        }
        eprintln!("lunar eclipse how oracle: max diff = {max_diff:.3e}");
        // Last-source semantics: swe_lun_eclipse_how returns retflag,
        // not iflag, so the cell stays untouched.
        assert_eq!(eph.last_source(), None);

        // Validation: non-finite input errors; a no-eclipse instant
        // errors (C rc == 0, not a successful zero-magnitude result).
        assert!(eph.lunar_eclipse_how(f64::NAN).is_err());
        assert!(eph.lunar_eclipse_how(f64::INFINITY).is_err());
        let no_eclipse = eph.lunar_eclipse_how(2461100.5).unwrap_err();
        assert!(
            no_eclipse.contains("no lunar eclipse"),
            "no-eclipse error: {no_eclipse}"
        );
    }

    #[test]
    fn solar_global_backward_matches_pyswisseph_oracle() {
        // Env-guarded. Oracle: pyswisseph sol_eclipse_when_glob(
        // julday(2026,1,1,0)=2461041.5, flags=FLG_SWIEPH,
        // ecltype=ECL_ALLTYPES_SOLAR, backwards=True) -> retflag 18
        // (PARTIAL|NONCENTRAL), the 2025-09-21 partial solar eclipse,
        // slots [tret2, tret0, tret3].
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let r = eph
            .solar_eclipse_when_global_at_direction(2461041.5, true)
            .unwrap();
        eprintln!(
            "solar global backward: type={:?} times={:?}",
            r.eclipse_type, r.times_jd_ut
        );
        const EXP: [f64; 3] = [2460940.229003598, 2460940.320821118, 2460940.412104189];
        assert_eq!(r.times_jd_ut.len(), 3);
        for (i, exp) in EXP.iter().enumerate() {
            let d = (r.times_jd_ut[i] - exp).abs();
            assert!(d <= 1e-4, "solar backward time[{i}] diff {d} > 1e-4 goal");
        }
        assert!(r.eclipse_type.partial && r.eclipse_type.noncentral);
        assert!(!r.eclipse_type.annular && !r.eclipse_type.total);
        assert_eq!(r.eclipse_type.raw_bits, 18);
        assert!(
            r.times_jd_ut[1] < 2461041.5,
            "maximum must precede the seed"
        );
    }

    #[test]
    fn lunar_backward_matches_pyswisseph_oracle() {
        // Oracle: pyswisseph lun_eclipse_when(2461041.5, flags=FLG_SWIEPH,
        // ecltype=ECL_ALLTYPES_LUNAR, backwards=True) -> retflag 4
        // (TOTAL), the 2025-09-07 total lunar eclipse, slots
        // [tret6, tret2, tret0, tret3, tret7].
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let r = eph
            .lunar_eclipse_when_at_direction(2461041.5, true)
            .unwrap();
        eprintln!(
            "lunar backward: type={:?} times={:?}",
            r.eclipse_type, r.times_jd_ut
        );
        const EXP: [f64; 5] = [
            2460926.144729702,
            2460926.185481596,
            2460926.258220985,
            2460926.330960189,
            2460926.371631061,
        ];
        assert_eq!(r.times_jd_ut.len(), 5);
        for (i, exp) in EXP.iter().enumerate() {
            let d = (r.times_jd_ut[i] - exp).abs();
            assert!(d <= 1e-4, "lunar backward time[{i}] diff {d} > 1e-4 goal");
        }
        assert!(r.eclipse_type.total && !r.eclipse_type.partial);
        assert!(r.times_jd_ut.windows(2).all(|w| w[0] <= w[1]));
        assert!(
            r.times_jd_ut[2] < 2461041.5,
            "maximum must precede the seed"
        );
    }

    #[test]
    fn solar_local_backward_delhi_matches_pyswisseph_oracle() {
        // Oracle: pyswisseph sol_eclipse_when_loc(2461041.5,
        // (77.209, 28.6139, 0.0), flags=FLG_SWIEPH, backwards=True)
        // -> retflag 914 (PARTIAL|NONCENTRAL + visibility bits), the
        // previous Delhi-visible solar eclipse, slots [tret1, tret0, tret4].
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let r = eph
            .solar_eclipse_when_local_at_direction(2461041.5, 28.6139, 77.209, 0.0, true)
            .unwrap()
            .expect("a previous Delhi-visible eclipse exists");
        eprintln!(
            "solar local Delhi backward: type={:?} times={:?}",
            r.eclipse_type, r.times_jd_ut
        );
        const EXP: [f64; 3] = [2459877.957761497, 2459878.00036316, 2459878.03892883];
        for (i, exp) in EXP.iter().enumerate() {
            let d = (r.times_jd_ut[i] - exp).abs();
            assert!(
                d <= 1e-4,
                "Delhi local backward time[{i}] diff {d} > 1e-4 goal"
            );
        }
        assert!(r.eclipse_type.partial && !r.eclipse_type.total);
        assert!(
            r.times_jd_ut[1] < 2461041.5,
            "maximum must precede the seed"
        );
    }

    #[test]
    fn eclipse_forward_backward_symmetry_spot() {
        // Seeded one day before/after the 2026-02-17 global maximum,
        // forward and backward searches land on the same event;
        // seeded at 2026-01-01 they straddle the seed (ordering).
        // The pre-existing forward-only wrappers delegate with
        // backward=false and must agree exactly with _at_direction.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let ev_max = 2461089.008255466;
        let fwd = eph.solar_eclipse_when_global(ev_max - 1.0).unwrap();
        let bwd = eph
            .solar_eclipse_when_global_at_direction(ev_max + 1.0, true)
            .unwrap();
        assert!((fwd.times_jd_ut[1] - ev_max).abs() <= 1e-4);
        assert!((bwd.times_jd_ut[1] - ev_max).abs() <= 1e-4);
        assert!((fwd.times_jd_ut[1] - bwd.times_jd_ut[1]).abs() <= 1e-4);
        assert_eq!(
            fwd,
            eph.solar_eclipse_when_global_at_direction(ev_max - 1.0, false)
                .unwrap()
        );
        assert_eq!(
            eph.lunar_eclipse_when(2461072.5).unwrap(),
            eph.lunar_eclipse_when_at_direction(2461072.5, false)
                .unwrap()
        );
        let seed = 2461041.5;
        let next = eph.solar_eclipse_when_global(seed).unwrap();
        let prev = eph
            .solar_eclipse_when_global_at_direction(seed, true)
            .unwrap();
        assert!(prev.times_jd_ut[1] < seed && seed < next.times_jd_ut[1]);
    }

    #[test]
    fn solar_local_magnitude_matches_pyswisseph_oracle() {
        // Env-guarded. Oracle: pyswisseph 2.10.03
        // sol_eclipse_when_loc(jd, (lon, lat, 0.0), flags=FLG_SWIEPH)
        // returning (retflag, tret, attr). attr[0] = IMCCE magnitude
        // (fraction of solar diameter covered; >1 for total/annular),
        // attr[8] = NASA magnitude (swecl.c:2004-2017). Expected arrays
        // are attr[0..=10] at 9dp; indices 11..=19 are zero.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        // (label, jd seed, lat, lon, expected attr[0..=10])
        let cases: [(&str, f64, f64, f64, [f64; 11]); 3] = [
            (
                "Reykjavik total 2026-08-12",
                2461253.5,
                64.15,
                -21.94,
                [
                    1.002313649,
                    1.039149149,
                    1.079830953,
                    -132.340398052,
                    72.745349763,
                    24.494174493,
                    24.529724090,
                    0.009081872,
                    1.039149149,
                    126.0,
                    48.0,
                ],
            ),
            (
                "Madrid partial 2026-08-12",
                2461253.5,
                40.42,
                -3.70,
                [
                    0.999229971,
                    1.033659425,
                    0.999802993,
                    -106.097691322,
                    103.331717446,
                    7.185873258,
                    7.305102952,
                    0.009260075,
                    0.999229971,
                    126.0,
                    48.0,
                ],
            ),
            (
                "Delhi next-visible 2027 (2026 skipped)",
                2461087.5,
                28.6139,
                77.209,
                [
                    0.168841475,
                    1.071564572,
                    0.082594602,
                    -249.690721914,
                    92.960491730,
                    33.922675599,
                    33.946775688,
                    0.455419340,
                    0.168841475,
                    136.0,
                    38.0,
                ],
            ),
        ];
        let mut max_diff = 0.0_f64;
        for (label, jd, lat, lon, exp) in cases {
            let (times, mag) = eph
                .solar_eclipse_when_local_with_attr(jd, lat, lon, 0.0)
                .unwrap()
                .expect("local solar search must find the expected eclipse");
            for (i, e) in exp.iter().enumerate() {
                let d = (mag.raw_attr[i] - e).abs();
                max_diff = max_diff.max(d);
                assert!(
                    d <= 1e-8,
                    "{label}: attr[{i}] got {}, oracle {e}, diff {d} > 1e-8",
                    mag.raw_attr[i]
                );
            }
            for i in 11..20 {
                assert_eq!(mag.raw_attr[i], 0.0, "{label}: attr[{i}] must be zero");
            }
            assert_eq!(mag.imcce, Some(mag.raw_attr[0]));
            assert_eq!(mag.nasa, Some(mag.raw_attr[8]));
            // Wrapper equivalence: the pre-existing method returns the
            // same times (behaviour unchanged by the additive API).
            let plain = eph
                .solar_eclipse_when_local(jd, lat, lon, 0.0)
                .unwrap()
                .expect("same eclipse");
            assert_eq!(times, plain);
            eprintln!(
                "{label}: imcce={:?} nasa={:?} max={:?} times={:?}",
                mag.imcce, mag.nasa, times.times_jd_ut[0], times.times_jd_ut
            );
        }
        eprintln!("solar local magnitude oracle: max attr diff = {max_diff:.3e}");
    }

    #[test]
    fn rise_set_matches_pyswisseph_oracle() {
        // Env-guarded. Oracle: pyswisseph 2.10.03 rise_trans with
        // drik's exact composition - rsmi 897 (RISE_FLAGS:
        // CALC_RISE|HINDU_RISING) / 898 (SET_FLAGS), flags =
        // PLANET_FLAGS (SWIEPH|SIDEREAL|TRUEPOS|SPEED = 65810),
        // geopos (77.209, 28.6139, 0), atpress/attemp defaults, seed
        // = UTC JD of local midnight 1990-01-01 IST
        // (2447892.5 - 5.5/24). Values are UT JD.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let seed = 2447892.5 - 5.5 / 24.0;
        // (label, planet, rising, expected UT JD)
        const CASES: [(&str, u8, bool, f64); 4] = [
            ("sunrise", 0, true, 2447892.5750987516),
            ("sunset", 0, false, 2447893.0007843),
            ("moonrise", 1, true, 2447892.694517851),
            ("moonset", 1, false, 2447893.1777797523),
        ];
        let mut max_diff = 0.0_f64;
        for (label, planet, rising, exp) in CASES {
            let got = eph
                .rise_set(
                    seed,
                    planet,
                    rising,
                    28.6139,
                    77.209,
                    0.0,
                    RiseSetOptions::hindu(),
                )
                .unwrap()
                .unwrap_or_else(|| panic!("{label}: expected an event"));
            let d = (got - exp).abs();
            max_diff = max_diff.max(d);
            assert!(
                d <= 1e-6,
                "{label}: got {got}, oracle {exp}, diff {d} > 1e-6 d"
            );
            eprintln!("{label}: got {got:.10} oracle {exp:.10} diff {d:.3e} d");
            // Convenience methods mirror the same drik composition.
            let conv = match (planet, rising) {
                (0, true) => eph.sunrise_jd_ut(seed, 28.6139, 77.209, 0.0),
                (0, false) => eph.sunset_jd_ut(seed, 28.6139, 77.209, 0.0),
                (1, true) => eph.moonrise_jd_ut(seed, 28.6139, 77.209, 0.0),
                (1, false) => eph.moonset_jd_ut(seed, 28.6139, 77.209, 0.0),
                _ => unreachable!(),
            };
            assert_eq!(conv.unwrap(), Some(got), "{label}: convenience mismatch");
        }
        eprintln!("rise/set oracle: max diff = {max_diff:.3e} d");
        let sunrise = eph
            .sunrise_jd_ut(seed, 28.6139, 77.209, 0.0)
            .unwrap()
            .unwrap();
        let sunset = eph
            .sunset_jd_ut(seed, 28.6139, 77.209, 0.0)
            .unwrap()
            .unwrap();
        assert!(
            sunrise < sunset,
            "sunrise must precede sunset on the same seed"
        );
        // Exact drik flag composition pins (utils.py:1860-1910 +
        // jhora constants; drik.py:520,589,610,628).
        assert_eq!(RiseSetOptions::hindu().rsmi(true), 897);
        assert_eq!(RiseSetOptions::hindu().rsmi(false), 898);
        assert_eq!(RiseSetOptions::hindu().epheflag(), 65810);
        assert_eq!(RiseSetOptions::standard().rsmi(true), 1);
        assert_eq!(RiseSetOptions::standard().rsmi(false), 2);
        assert_eq!(RiseSetOptions::standard().epheflag(), 65794);
    }

    #[test]
    fn rise_set_polar_none_validation_and_no_source_recording() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        // Polar day at lat 80 on 1990-12-21: C returns -2 for all four.
        let polar_seed = 2448246.5;
        for (label, got) in [
            ("sunrise", eph.sunrise_jd_ut(polar_seed, 80.0, 0.0, 0.0)),
            ("sunset", eph.sunset_jd_ut(polar_seed, 80.0, 0.0, 0.0)),
            ("moonrise", eph.moonrise_jd_ut(polar_seed, 80.0, 0.0, 0.0)),
            ("moonset", eph.moonset_jd_ut(polar_seed, 80.0, 0.0, 0.0)),
        ] {
            assert_eq!(got.unwrap(), None, "{label}: polar event must be None");
        }
        // rise_set returns status only (0/-2), no iflag: source cell
        // must stay untouched (documented; same as houses/eclipses).
        assert_eq!(eph.last_source(), None);
        // Validation.
        let seed = 2447892.2708333335;
        assert!(eph
            .rise_set(
                f64::NAN,
                0,
                true,
                28.6139,
                77.209,
                0.0,
                RiseSetOptions::hindu()
            )
            .is_err());
        assert!(eph
            .rise_set(seed, 0, true, 91.0, 77.209, 0.0, RiseSetOptions::hindu())
            .is_err());
        assert!(eph
            .rise_set(
                seed,
                0,
                true,
                28.6139,
                f64::NAN,
                0.0,
                RiseSetOptions::hindu()
            )
            .is_err());
        assert!(eph
            .rise_set(
                seed,
                0,
                true,
                28.6139,
                77.209,
                f64::INFINITY,
                RiseSetOptions::hindu()
            )
            .is_err());
        assert!(eph
            .rise_set(seed, 9, true, 28.6139, 77.209, 0.0, RiseSetOptions::hindu())
            .is_err());
        for node in [7_u8, 8_u8] {
            let err = eph
                .rise_set(
                    seed,
                    node,
                    true,
                    28.6139,
                    77.209,
                    0.0,
                    RiseSetOptions::hindu(),
                )
                .unwrap_err();
            assert!(err.contains("node"), "planet {node}: {err}");
        }
    }

    #[test]
    fn eclipse_input_validation_errors() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        assert!(eph.solar_eclipse_when_global(f64::NAN).is_err());
        assert!(eph.lunar_eclipse_when(f64::INFINITY).is_err());
        assert!(
            eph.solar_eclipse_when_local(JD, 91.0, 77.209, 0.0).is_err(),
            "lat > 90"
        );
        assert!(
            eph.solar_eclipse_when_local(JD, f64::NAN, 77.209, 0.0)
                .is_err(),
            "lat NaN"
        );
        assert!(
            eph.solar_eclipse_when_local(JD, 28.6139, f64::NAN, 0.0)
                .is_err(),
            "lon NaN"
        );
        // Elevation outside the C library bounds is Err (not Ok(None);
        // None is reserved for C search exhaustion with valid inputs).
        let err = eph
            .solar_eclipse_when_local(JD, 28.6139, 77.209, 30000.0)
            .unwrap_err();
        assert!(err.contains("elevation"), "elevation error: {err}");
        assert!(eph
            .solar_eclipse_when_local(JD, 28.6139, 77.209, -1000.0)
            .is_err());
    }

    #[test]
    fn speeds_match_pyswisseph_oracle() {
        // Env-guarded via resolve_ephe_dir_for_test.
        // Oracle: pyswisseph 2.10.03, SIDM_LAHIRI,
        // calc_ut(jd, body, FLG_SWIEPH|FLG_SIDEREAL|FLG_TRUEPOS|FLG_SPEED)
        // speeds xx[3], xx[4], xx[5]. Goal <= 1e-6 (deg/day resp.
        // AU/day) per component; actual max diffs printed.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let mean_eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let true_eph = SwissEphemeris::with_ephe_path_and_node(
            AyanamsaMode::Lahiri,
            &ephe_dir,
            NodeMode::True,
        );
        // (jd, planet, use_true_node, exp_lon_spd, exp_lat_spd, exp_dist_spd)
        const CASES: [(f64, u8, bool, f64, f64, f64); 8] = [
            (
                2447892.794444,
                0,
                false,
                1.019452533,
                0.000038996,
                -0.000015961,
            ), // Sun Delhi
            (
                2447892.794444,
                1,
                false,
                13.429323714,
                1.186020398,
                -0.000020055,
            ), // Moon Delhi
            (2447892.794444, 7, false, -0.052992039, 0.0, 0.0), // Rahu mean Delhi
            (2447892.794444, 7, true, 0.020555091, 0.0, -0.000000472), // Rahu true Delhi
            (
                2451604.270139,
                0,
                false,
                1.003954558,
                -0.000033896,
                0.000247808,
            ), // Sun Mumbai
            (
                2451604.270139,
                1,
                false,
                11.836944135,
                -0.980736626,
                -0.000007306,
            ), // Moon Mumbai
            (2451604.270139, 7, false, -0.052992020, 0.0, 0.0), // Rahu mean Mumbai
            (2451604.270139, 7, true, 0.030079130, 0.0, 0.000016608), // Rahu true Mumbai
        ];
        let mut max_diff = 0.0_f64;
        for &(jd, planet, use_true, exp0, exp1, exp2) in &CASES {
            let eph = if use_true { &true_eph } else { &mean_eph };
            let got = eph.planet_speed(jd, planet).unwrap();
            assert_eq!(
                eph.last_source(),
                Some(EphemerisSource::SwissEph),
                "speed call must record source like planet_longitude"
            );
            for (i, (g, e)) in [got.0, got.1, got.2]
                .iter()
                .zip([exp0, exp1, exp2].iter())
                .enumerate()
            {
                let d = (g - e).abs();
                max_diff = max_diff.max(d);
                assert!(
                    d <= 1e-6,
                    "jd={jd} planet={planet} use_true={use_true} speed[{i}]: got {g}, \
                     oracle {e}, diff {d} > 1e-6 goal"
                );
            }
            // Projection agrees exactly with the tuple component.
            assert_eq!(
                eph.planet_longitude_speed_deg_day(jd, planet).unwrap(),
                got.0
            );
            eprintln!(
                "jd={jd} planet={planet} true_node={use_true} speeds=({:.9}, {:.9}, {:.9})",
                got.0, got.1, got.2
            );
        }
        eprintln!("speeds oracle: max component diff = {max_diff:.3e}");
        // Sanity: Moon sidereal longitude speed is ~13 deg/day at Delhi.
        let moon_spd = mean_eph.planet_longitude_speed_deg_day(JD, 1).unwrap();
        assert!(moon_spd > 13.0 && moon_spd < 14.0, "Moon speed {moon_spd}");
    }

    #[test]
    fn ketu_speed_equals_rahu_speed_both_modes() {
        // Antipode derivation (mirrors drik _planet_speed_info Ketu
        // branch, drik.py:401-407): lon speed copied exactly, lat
        // speed negated exactly, dist speed copied exactly.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        for mode in [NodeMode::Mean, NodeMode::True] {
            let eph =
                SwissEphemeris::with_ephe_path_and_node(AyanamsaMode::Lahiri, &ephe_dir, mode);
            for jd in [JD, 2451604.270139] {
                let rahu = eph.planet_speed(jd, 7).unwrap();
                let ketu = eph.planet_speed(jd, 8).unwrap();
                assert_eq!(
                    ketu.0, rahu.0,
                    "mode {mode:?} jd={jd}: Ketu lon speed == Rahu"
                );
                assert_eq!(
                    ketu.1, -rahu.1,
                    "mode {mode:?} jd={jd}: Ketu lat speed negation"
                );
                assert_eq!(
                    ketu.2, rahu.2,
                    "mode {mode:?} jd={jd}: Ketu dist speed == Rahu"
                );
                assert_eq!(eph.planet_longitude_speed_deg_day(jd, 8).unwrap(), rahu.0);
            }
        }
    }

    #[test]
    fn mercury_retrograde_speed_negative_matches_oracle() {
        // Oracle scan (pyswisseph, daily 2026): Mercury sidereal lon
        // speed goes negative around JD 2461098 and is deeply
        // retrograde mid-interval; Delhi JD itself is retrograde too.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        // (jd, exp_lon_spd, exp_lat_spd, exp_dist_spd)
        const CASES: [(f64, f64, f64, f64); 2] = [
            (2447892.794444, -0.254849769, 0.311258182, -0.022159346), // Delhi, retrograde
            (2461110.5, -0.932152162, -0.164984165, 0.000942870),      // 2026 mid-retrograde
        ];
        for (jd, exp0, exp1, exp2) in CASES {
            let got = eph.planet_speed(jd, 3).unwrap();
            assert!(
                got.0 < 0.0,
                "Mercury must be retrograde at jd={jd}: {}",
                got.0
            );
            for (i, (g, e)) in [got.0, got.1, got.2]
                .iter()
                .zip([exp0, exp1, exp2].iter())
                .enumerate()
            {
                assert!(
                    (g - e).abs() <= 1e-6,
                    "jd={jd} Mercury speed[{i}]: got {g}, oracle {e}"
                );
            }
        }
    }

    #[test]
    fn speed_input_validation_errors() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        assert!(eph.planet_speed(f64::NAN, 1).is_err());
        assert!(eph.planet_speed(f64::INFINITY, 1).is_err());
        assert!(eph.planet_speed(JD, 9).is_err());
        assert!(eph.planet_longitude_speed_deg_day(JD, 9).is_err());
        assert!(eph.planet_longitude_speed_deg_day(f64::NAN, 0).is_err());
    }

    #[test]
    fn pheno_matches_pyswisseph_oracle() {
        // Env-guarded via resolve_ephe_dir_for_test.
        // Oracle: pyswisseph 2.10.03 pheno_ut(jd, body,
        // FLG_SWIEPH|FLG_SIDEREAL|FLG_TRUEPOS|FLG_SPEED) at SIDM_LAHIRI;
        // attr layout [phase_angle, illumination, elongation,
        // apparent_diameter, apparent_magnitude, horizontal_parallax]
        // (swecl.c swe_pheno). Assert each exposed field <= 1e-6.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        // (jd, planet, [phase, illum, elong, diam, mag, parallax])
        const CASES: [(f64, u8, [f64; 6]); 4] = [
            (
                2447892.794444,
                0,
                [0.0, 0.0, 0.0, 0.542173471, -26.896501204, 0.0],
            ), // Sun Delhi
            (
                2447892.794444,
                1,
                [
                    129.982866123,
                    0.178720749,
                    49.903776078,
                    0.524189297,
                    -8.264233623,
                    0.962157245,
                ],
            ), // Moon Delhi
            (
                2447892.794444,
                2,
                [
                    18.955085366,
                    0.972886750,
                    30.745684362,
                    0.001124538,
                    1.547188360,
                    0.0,
                ],
            ), // Mars Delhi
            (
                2451604.270139,
                1,
                [
                    118.089132643,
                    0.264577721,
                    61.773062074,
                    0.492693504,
                    -8.785536789,
                    0.904341661,
                ],
            ), // Moon Mumbai
        ];
        let mut max_diff = 0.0_f64;
        for &(jd, planet, exp) in &CASES {
            let p = eph.planet_phenomenon(jd, planet).unwrap();
            assert_eq!(
                eph.last_source(),
                Some(EphemerisSource::SwissEph),
                "pheno returns adjusted iflag: source must record like calc"
            );
            let got = [
                p.phase_angle_deg,
                p.illumination_fraction,
                p.elongation_deg,
                p.apparent_diameter_deg,
                p.apparent_magnitude,
                p.horizontal_parallax_deg,
            ];
            for (i, (g, e)) in got.iter().zip(exp.iter()).enumerate() {
                let d = (g - e).abs();
                max_diff = max_diff.max(d);
                assert!(
                    d <= 1e-6,
                    "jd={jd} planet={planet} field[{i}]: got {g}, oracle {e}, diff {d} > 1e-6"
                );
            }
            eprintln!("jd={jd} planet={planet} pheno={got:?}");
        }
        eprintln!("pheno oracle: max field diff = {max_diff:.3e}");
    }

    #[test]
    fn rahu_pheno_elongation_both_node_modes() {
        // Nodes: C computes only elongation (phase/diameter/magnitude
        // are 0.0 by the swe_pheno exclusion rules). Oracle Delhi:
        // mean-node elongation 37.835379774, true-node 36.255368860.
        let Some(ephe_dir) = resolve_ephe_dir_for_test() else {
            return;
        };
        let mean_eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &ephe_dir);
        let true_eph = SwissEphemeris::with_ephe_path_and_node(
            AyanamsaMode::Lahiri,
            &ephe_dir,
            NodeMode::True,
        );
        let m = mean_eph.planet_phenomenon(JD, 7).unwrap();
        let t = true_eph.planet_phenomenon(JD, 7).unwrap();
        assert!(
            (m.elongation_deg - 37.835379774).abs() <= 1e-6,
            "mean elong {}",
            m.elongation_deg
        );
        assert!(
            (t.elongation_deg - 36.255368860).abs() <= 1e-6,
            "true elong {}",
            t.elongation_deg
        );
        for p in [m, t] {
            assert_eq!(p.phase_angle_deg, 0.0);
            assert_eq!(p.illumination_fraction, 0.0);
            assert_eq!(p.apparent_diameter_deg, 0.0);
            assert_eq!(p.apparent_magnitude, 0.0);
            assert_eq!(p.horizontal_parallax_deg, 0.0);
        }
    }

    #[test]
    fn pheno_ketu_and_validation_fold() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        let err = eph.planet_phenomenon(JD, 8).unwrap_err();
        assert!(
            err.contains("Ketu"),
            "ketu pheno must Err naming Ketu: {err}"
        );
        assert!(eph.planet_phenomenon(JD, 9).is_err());
        assert!(eph.planet_phenomenon(f64::NAN, 1).is_err());
        assert!(eph.planet_phenomenon(f64::INFINITY, 0).is_err());
    }

    #[test]
    fn invalid_planet_and_jd_error() {
        let eph = SwissEphemeris::new(AyanamsaMode::Lahiri);
        assert!(eph.planet_longitude(JD, 9).is_err());
        assert!(eph.planet_longitude(f64::NAN, 0).is_err());
    }

    #[test]
    fn unimplemented_still_errors() {
        assert!(UnimplementedEphemeris.planet_longitude(JD, 0).is_err());
        // Default trait speed delegates to planet_longitude, so the
        // unimplemented backend errors there too.
        assert!(UnimplementedEphemeris
            .planet_longitude_speed_deg_day(JD, 0)
            .is_err());
    }

    /// Linear-motion stub implementing only `planet_longitude`, to
    /// exercise the trait-default central-difference speed.
    struct LinearStubEphemeris;

    impl Ephemeris for LinearStubEphemeris {
        fn planet_longitude(&self, jd_ut: f64, planet: u8) -> Result<f64, String> {
            match planet {
                0 => Ok(100.0 + 0.98564736 * (jd_ut - JD)), // Sun-like rate
                1 => Ok(359.0 + 13.176358 * (jd_ut - JD)),  // Moon-like, wraps
                3 => Ok(200.0 - 0.4 * (jd_ut - JD)),        // retrograde Mercury-like
                other => Err(format!("unexpected planet id {other}")),
            }
        }
    }

    #[test]
    fn trait_default_speed_central_difference_exact_on_linear_stub() {
        let eph = LinearStubEphemeris;
        // Central difference of a linear function is its exact slope.
        assert!((eph.planet_longitude_speed_deg_day(JD, 0).unwrap() - 0.98564736).abs() < 1e-9);
        // Wrap-safe unwrap: Moon stub crosses 360 between JD-0.5 and
        // JD+0.5 (359.0 - 6.588 -> 359.0 + 6.588 wraps past 360).
        assert!((eph.planet_longitude_speed_deg_day(JD, 1).unwrap() - 13.176358).abs() < 1e-9);
        // Retrograde sign preserved by the (-180, 180] unwrap.
        assert!((eph.planet_longitude_speed_deg_day(JD, 3).unwrap() - (-0.4)).abs() < 1e-9);
        // Validation: non-finite JD and unknown planet error.
        assert!(eph.planet_longitude_speed_deg_day(f64::NAN, 0).is_err());
        assert!(eph.planet_longitude_speed_deg_day(JD, 9).is_err());
    }

    #[test]
    fn swiss_trait_override_matches_inherent_speed() {
        // Trait dispatch must reach the inherent exact FLG_SPEED
        // method (no recursion into the default central difference):
        // values are bit-identical to the inherent call.
        //
        // Pin an explicit ephemeris path: this test binary runs in
        // parallel with Moshier-fallback tests that change the C
        // library's process-global ephemeris path. A pathless
        // `SwissEphemeris::new` inherits whatever global path was last
        // set, so one of the two calls could read `.se1` files and the
        // other fall back to Moshier, making the bit-equality check
        // scheduling-dependent. An explicit instance path is re-applied
        // under the global lock before every call, keeping both dispatch
        // paths deterministic regardless of interleaving.
        let dir = resolve_ephe_dir_for_test().unwrap_or_else(std::env::temp_dir);
        let eph = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &dir);
        for planet in [0u8, 1, 3, 7, 8] {
            let via_trait = Ephemeris::planet_longitude_speed_deg_day(&eph, JD, planet).unwrap();
            let via_inherent = eph.planet_longitude_speed_deg_day(JD, planet).unwrap();
            assert_eq!(via_trait, via_inherent, "planet {planet}");
        }
    }
    #[test]
    fn concurrent_strict_source_is_atomic_on_shared_instance() {
        // CONC-1: a pathless shared instance inherits the process-global
        // ephemeris path, so concurrent calculations through it can hit
        // either the Swiss files or the Moshier fallback depending on
        // which explicit-path instance ran last. `planet_longitude_strict`
        // must decide from the source of its own locked C call, never from
        // a `last_source` cell another thread may have overwritten.
        let Some(dir) = resolve_ephe_dir_for_test().or_else(|| {
            let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ephe");
            p.is_dir().then_some(p)
        }) else {
            return;
        };
        let missing = std::env::temp_dir().join("jyotish-ephem-conc1-missing-dir");
        assert!(!missing.exists());
        let swiss_ref = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &dir);
        let mosh_ref = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &missing);
        let swiss_val = swiss_ref.planet_longitude(JD, 0).unwrap();
        let mosh_val = mosh_ref.planet_longitude(JD, 0).unwrap();
        assert!(
            (swiss_val - mosh_val).abs() > 1e-7,
            "Swiss vs Moshier Sun must differ for this test: {swiss_val} vs {mosh_val}"
        );
        let shared = std::sync::Arc::new(SwissEphemeris::new(AyanamsaMode::Lahiri));
        std::thread::scope(|scope| {
            for _ in 0..2 {
                let (swiss_ref, mosh_ref) = (&swiss_ref, &mosh_ref);
                scope.spawn(move || {
                    for i in 0..120 {
                        if i % 2 == 0 {
                            let _ = swiss_ref.planet_longitude(JD, 0);
                        } else {
                            let _ = mosh_ref.planet_longitude(JD, 0);
                        }
                    }
                });
            }
            for _ in 0..4 {
                let shared = std::sync::Arc::clone(&shared);
                scope.spawn(move || {
                    for _ in 0..120 {
                        match shared.planet_longitude_strict(JD, 0) {
                            Ok(v) => {
                                assert!(
                                    v.to_bits() == swiss_val.to_bits(),
                                    "strict accepted Moshier-call value {v} as Swiss (expected {swiss_val}; mosh {mosh_val})"
                                );
                            }
                            Err(e) => {
                                assert!(
                                    e.contains("Moshier"),
                                    "strict failed for a Swiss call: {e}"
                                );
                            }
                        }
                    }
                });
            }
        });
    }

    #[test]
    fn concurrent_different_ayanamsa_instances_keep_own_frame() {
        let Some(dir) = resolve_ephe_dir_for_test().or_else(|| {
            let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ephe");
            p.is_dir().then_some(p)
        }) else {
            return;
        };
        let lahiri = SwissEphemeris::with_ephe_path(AyanamsaMode::Lahiri, &dir);
        let raman = SwissEphemeris::with_ephe_path(AyanamsaMode::Raman, &dir);
        let base_l = lahiri.planet_longitude(JD, 0).unwrap();
        let base_r = raman.planet_longitude(JD, 0).unwrap();
        let base_l_moon = lahiri.planet_longitude(JD, 1).unwrap();
        let base_r_moon = raman.planet_longitude(JD, 1).unwrap();
        assert!((base_l - base_r).abs() > 0.1, "frames must differ");
        std::thread::scope(|scope| {
            for _ in 0..4 {
                let (l, r) = (&lahiri, &raman);
                scope.spawn(move || {
                    for _ in 0..60 {
                        assert_eq!(l.planet_longitude(JD, 0).unwrap(), base_l);
                        assert_eq!(r.planet_longitude(JD, 0).unwrap(), base_r);
                        assert_eq!(l.last_source(), Some(EphemerisSource::SwissEph));
                    }
                });
            }
            for _ in 0..4 {
                let (l, r) = (&lahiri, &raman);
                scope.spawn(move || {
                    for _ in 0..60 {
                        assert_eq!(r.planet_longitude(JD, 1).unwrap(), base_r_moon);
                        assert_eq!(l.planet_longitude(JD, 1).unwrap(), base_l_moon);
                    }
                });
            }
        });
    }
}
