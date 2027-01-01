#!/usr/bin/env python3
"""Deep independent ephemeris validation: houses/MC, rise/set, crossings.

This complements parity/check_independent_ephemeris.py (Sun/Moon longitudes)
and parity/check_independent_ephemeris_extended.py (planets, mean node,
ascendant, panchanga indices).  It advances the remaining independent
validation items using only Python's standard library and the checked-in
Horizons fixture ``parity/independent_ephemeris_deep_vectors.json``:

1. MC and house cusps (exposed via ``POST /api/v1/ext/chart/bhava-spans``).
   The REST/OpenAPI surface has no standalone MC or house-cusp fields:
   ``chart/rasi`` exposes only the ascendant (and whole-sign houses), and
   even ``bhava-spans`` returns ``ascendant_deg`` plus 12 ``begin/madhya/end``
   span records rather than a named ``mc`` field.  For methods P (Placidus),
   O (Porphyry) and equal, ``bhava-spans`` is called with its default
   ``ascendant_is_middle=true``; the server's span conversion then places
   the raw house-system cusp longitudes in ``spans[h-1].madhya`` (and for
   P/O, house 10 ``madhya`` is the MC).  Note that the tithi/karana window
   times returned by ``ext/panchanga/windows`` are constant-speed
   extrapolations in the Rust crate (PyJHora-compatible), not exact crossing
   instants; crossing checks therefore gate the instantaneous panchanga
   indices around the independent crossing rather than comparing the window
   JD to the true crossing.  We independently compute GMST,
   nutation, true obliquity, MC, ascendant, Placidus (iterative semi-arc)
   and Porphyry cusps, both tropical and Lahiri sidereal, at the eight
   sample places used by the extended check.  Note: Porphyry and equal are
   checked as cusp systems; MC is checked for P and O, where cusp 10 = MC.

2. Sunrise/sunset: an independent Meeus solar-position + altitude formula
   solves the horizon crossing (altitude 0 deg for the Hindu/PyJHora
   centre-no-refraction convention; -0.8333 deg for the textbook apparent
   upper-limb+refraction convention) and compares it with both
   ``/api/v1/ext/panchanga/exact-rise-set`` (numeric JD_UT) and
   ``/api/v1/chart/panchanga`` (rounded HH:MM:SS) in both rise_set_modes.
   Polar-day and polar-night samples (Tromso) are checked independently for
   absence and against the API's null + ``*_error`` semantics.  The apparent
   mode uses a textbook -0.8333 deg target while Swiss ``swe_rise_trans``
   uses its own refraction/upper-limb model (equivalent to roughly -0.875
   deg centre altitude), so a wider tolerance is used there; the Hindu
   convention matches closely.

3. Crossing/boundary index checks: the fixture stores raw Horizons DE441
   geometric Sun/Moon J2000 ecliptic vectors on a 30-minute grid spanning
   1990-01-01T12:00Z..1990-01-02T12:00Z, and raw Sun vectors around two
   sidereal solar ingresses (Capricorn 1990-01-14, Aries 2024-04-13).  The
   script interpolates independent sidereal longitudes (ICRF J2000 ->
   IAU1976 precession -> mean ecliptic of date - independent Lahiri
   ayanamsa), locates a tithi/karana/yoga/nakshatra boundary and each solar
   ingress by bisection, then queries the Rust API at +/-120 s around each
   derived crossing.  Panchanga indices must match the independently derived
   indices on both sides; solar ingress checks compare ``sign-entries``
   crossing time to the independent time and verify the sidereal Sun sign
   index / boundary side in ``chart/rasi`` before and after.

Tolerances (proposed; measured maxima are always printed):
* house cusps <= 10 arcsec (0.00278 deg)
* ascendant and MC <= 5 arcsec (0.00139 deg)
* Hindu sunrise/sunset <= 60 s; apparent <= 90 s (convention mismatch noted)
* solar ingress crossing time <= 10 s; panchanga indices exact

The fixture contains only raw JPL Horizons vectors and metadata (no
PyJHora/Swiss-derived numbers) and is regenerated with ``--refresh``.
The script uses the existing compiled examples/binaries when present and
falls back to ``cargo build``; if the fixture, ephemeris files, or API binary
are unavailable it prints a clear ``RESULT: SKIPPED (...)`` and exits 0.

Usage::
    python3 parity/check_independent_ephemeris_deep.py
    python3 parity/check_independent_ephemeris_deep.py --offline
    python3 parity/check_independent_ephemeris_deep.py --refresh
"""
from __future__ import annotations

import argparse
import json
import math
import sys
import time
from pathlib import Path

PARITY_DIR = Path(__file__).resolve().parent
if str(PARITY_DIR) not in sys.path:
    sys.path.insert(0, str(PARITY_DIR))
import check_independent_ephemeris as base  # noqa: E402
import check_independent_ephemeris_extended as ext  # noqa: E402

ROOT = PARITY_DIR.parent
DEFAULT_CACHE = PARITY_DIR / "independent_ephemeris_deep_vectors.json"

DEG = math.pi / 180.0
ARCSEC_PER_DEG = 3600.0

# Proposed tolerances (see module docstring).
TOL_CUSP_ARCSEC = 10.0
TOL_MC_ARCSEC = 5.0
TOL_ASC_ARCSEC = 5.0
TOL_RISE_HINDU_SEC = 60.0
TOL_RISE_APPARENT_SEC = 90.0
TOL_RISE_API_CONSISTENCY_SEC = 2.0
TOL_PANCHANGA_OFFSET_SEC = 120
TOL_INGRESS_SEC = 10.0

# ---------------------------------------------------------------------------
# Sample grids
# ---------------------------------------------------------------------------
PANCHANGA_GRID = {
    "label": "panchanga-1990-01-01T12Z..1990-01-02T12Z",
    "jd_start_ut": base.jd_from_gregorian(1990, 1, 1, 12, 0),
    "step_days": 0.5 / 24.0,
    "count": 49,
    "bodies": ["Sun", "Moon"],
}

INGRESS_GRIDS = [
    {
        "label": "Sun-Capricorn-1990",
        "jd_start_ut": base.jd_from_gregorian(1990, 1, 13, 4, 0),
        "step_days": 2.0 / 24.0,
        "count": 25,
        "boundary_deg": 270.0,
        "expected_sign_index": 9,
        "sign_code": "Cp",
    },
    {
        "label": "Sun-Aries-2024",
        "jd_start_ut": base.jd_from_gregorian(2024, 4, 12, 15, 0),
        "step_days": 2.0 / 24.0,
        "count": 25,
        "boundary_deg": 0.0,
        "expected_sign_index": 0,
        "sign_code": "Ar",
    },
]

# (label, year, month, day, hour, minute, lat, lon, tz_hours)
HOUSE_SAMPLES = [
    ("Delhi-1990", 1990, 1, 1, 12, 34, 28.6139, 77.2090, 5.5),
    ("Mumbai-2000", 2000, 2, 29, 23, 59, 19.0760, 72.8777, 5.5),
    ("Sydney-2025", 2025, 6, 15, 10, 0, -33.8688, 151.2093, 10.0),
    ("NewYork-2024", 2024, 11, 5, 7, 30, 40.7128, -74.0060, -5.0),
    ("London-1950", 1950, 7, 4, 6, 0, 51.5074, -0.1278, 1.0),
    ("Reykjavik-2100", 2100, 8, 15, 3, 0, 64.1466, -21.9426, 0.0),
    ("Chennai-2024", 2024, 3, 20, 6, 0, 13.0827, 80.2707, 5.5),
    ("CapeTown-2080", 2080, 12, 31, 20, 0, -33.9249, 18.4241, 2.0),
]

# Non-polar rise/set samples (all have both sunrise and sunset in both modes).
RISE_SET_SAMPLES = [
    ("Delhi-1990", 1990, 1, 1, 28.6139, 77.2090, 5.5),
    ("Sydney-2025", 2025, 6, 15, -33.8688, 151.2093, 10.0),
    ("NewYork-2024", 2024, 11, 5, 40.7128, -74.0060, -5.0),
    ("London-1950", 1950, 7, 4, 51.5074, -0.1278, 1.0),
    ("Chennai-2024", 2024, 3, 20, 13.0827, 80.2707, 5.5),
    ("Reykjavik-2024", 2024, 6, 21, 64.1466, -21.9426, 0.0),
]

# (label, year, month, day, lat, lon, tz_hours, description)
POLAR_SAMPLES = [
    ("Tromso-summer-2024", 2024, 6, 21, 69.6492, 18.9553, 2.0,
     "polar day (Sun centre never reaches geometric horizon)"),
    ("Tromso-winter-2024", 2024, 12, 21, 69.6492, 18.9553, 1.0,
     "polar night (Sun centre never reaches geometric horizon)"),
]

PANCHANGA_LIMBS = ("tithi", "karana", "yoga", "nakshatra", "pada")


# ---------------------------------------------------------------------------
# Check recording
# ---------------------------------------------------------------------------
RECORDS = []


def record(category: str, name: str, passed: bool, detail: str, value=None):
    RECORDS.append({
        "category": category,
        "name": name,
        "passed": bool(passed),
        "detail": detail,
        "value": value,
    })


def category_summary(category: str):
    rows = [r for r in RECORDS if r["category"] == category]
    if not rows:
        return None
    passed = sum(1 for r in rows if r["passed"])
    return passed, len(rows)


# ---------------------------------------------------------------------------
# Fixture load / refresh
# ---------------------------------------------------------------------------
def _expected_times(spec):
    return [spec["jd_start_ut"] + i * spec["step_days"]
            for i in range(spec["count"])]


def _expected_jd_tt(jd_ut):
    return jd_ut + base.delta_t_seconds(jd_ut) / 86400.0


def _is_vec3(v):
    return (isinstance(v, list) and len(v) == 3
            and all(isinstance(x, (int, float)) and math.isfinite(x) for x in v))


def _valid_nodes(nodes, spec, bodies):
    if not isinstance(nodes, list) or len(nodes) != spec["count"]:
        return False
    expected = _expected_times(spec)
    for node, t in zip(nodes, expected):
        if not isinstance(node, dict):
            return False
        try:
            if abs(float(node.get("jd_ut", 1e99)) - t) > 1e-6:
                return False
            if abs(float(node.get("jd_tt_queried", 1e99)) - _expected_jd_tt(t)) > 1e-6:
                return False
        except (TypeError, ValueError):
            return False
        for body, cmd in bodies.items():
            ent = node.get(body)
            if not isinstance(ent, dict):
                return False
            if str(ent.get("horizons_command")) != cmd:
                return False
            if not _is_vec3(ent.get("geometric_ecliptic_j2000_au")):
                return False
    return True


def _valid_cache(doc):
    if not isinstance(doc, dict):
        return False
    pgrid = doc.get("panchanga_grid")
    if not isinstance(pgrid, dict):
        return False
    if not _valid_nodes(pgrid.get("nodes"), PANCHANGA_GRID,
                        {"Sun": "10", "Moon": "301"}):
        return False
    igrids = doc.get("ingress_grids")
    if not isinstance(igrids, dict):
        return False
    for spec in INGRESS_GRIDS:
        ig = igrids.get(spec["label"])
        if not isinstance(ig, dict):
            return False
        if not _valid_nodes(ig.get("nodes"), spec, {"Sun": "10"}):
            return False
    return True


def _default_metadata():
    return {
        "description": (
            "Independent Horizons reference vectors for "
            "parity/check_independent_ephemeris_deep.py. Raw values are from "
            "NASA/JPL Horizons (DE441); no PyJHora/Swiss-derived numbers are "
            "stored here."
        ),
        "reference_service": (
            "NASA/JPL Horizons On-Line Ephemeris System API "
            "(https://ssd.jpl.nasa.gov/api/horizons.api)"
        ),
        "horizons_api_version": "1.2",
        "horizons_ephemeris": (
            "DE441 (JPL Horizons production DE44x ephemeris; successor to "
            "DE440 for these bodies)"
        ),
        "retrieved_utc": "unknown",
        "center": "500@399 (Earth geocenter)",
        "geometric_vector_query": {
            "EPHEM_TYPE": "'VECTORS'",
            "CENTER": "'500@399'",
            "TLIST_TYPE": "'JD'",
            "TIME_TYPE": "'TDB'",
            "REF_PLANE": "'ECLIPTIC'",
            "REF_SYSTEM": "'ICRF'",
            "VEC_TABLE": "'1'",
            "VEC_CORR": "'NONE'",
            "OUT_UNITS": "'AU-D'",
            "OBJ_DATA": "'NO'",
            "MAKE_EPHEM": "'YES'",
            "CAL_FORMAT": "'JD'",
            "note": (
                "Geometric (no light-time/aberration/deflection) geocentric "
                "position, ecliptic of J2000.0, AU."
            ),
        },
        "time_scales": {
            "jd_tt_queried": (
                "JD_UT + Delta-T_seconds/86400 using the same Swiss-default "
                "Delta-T model as check_independent_ephemeris.py so reference "
                "and Rust evaluate at the same TT/TDB physical epoch."
            ),
            "jd_tdb_queried": "Set equal to JD_TT; |TDB-TT| < 2 ms.",
        },
        "grids": {
            "panchanga": {
                "label": PANCHANGA_GRID["label"],
                "jd_start_ut": PANCHANGA_GRID["jd_start_ut"],
                "step_days": PANCHANGA_GRID["step_days"],
                "count": PANCHANGA_GRID["count"],
                "bodies": PANCHANGA_GRID["bodies"],
            },
            "ingress": [
                {
                    "label": s["label"],
                    "jd_start_ut": s["jd_start_ut"],
                    "step_days": s["step_days"],
                    "count": s["count"],
                    "boundary_deg": s["boundary_deg"],
                    "expected_sign_index": s["expected_sign_index"],
                }
                for s in INGRESS_GRIDS
            ],
        },
    }


def _make_nodes(times, vectors_by_body):
    nodes = []
    for i, t in enumerate(times):
        node = {
            "jd_ut": t,
            "delta_t_seconds": round(base.delta_t_seconds(t), 6),
            "jd_tt_queried": _expected_jd_tt(t),
            "jd_tdb_queried": _expected_jd_tt(t),
        }
        for body, (cmd, vecs) in vectors_by_body.items():
            node[body] = {
                "horizons_command": cmd,
                "geometric_ecliptic_j2000_au": [round(x, 12) for x in vecs[i]],
            }
        nodes.append(node)
    return nodes


def _fetch_fixture(cache_path: Path):
    ptimes = _expected_times(PANCHANGA_GRID)
    pjds_tdb = [_expected_jd_tt(t) for t in ptimes]
    sun_pan = ext.fetch_geometric_vectors_batch("10", pjds_tdb)
    time.sleep(0.25)
    moon_pan = ext.fetch_geometric_vectors_batch("301", pjds_tdb)
    pan_nodes = _make_nodes(ptimes, {
        "Sun": ("10", sun_pan),
        "Moon": ("301", moon_pan),
    })
    ingress = {}
    for spec in INGRESS_GRIDS:
        time.sleep(0.25)
        times = _expected_times(spec)
        vecs = ext.fetch_geometric_vectors_batch(
            "10", [_expected_jd_tt(t) for t in times]
        )
        ingress[spec["label"]] = {
            "boundary_deg": spec["boundary_deg"],
            "expected_sign_index": spec["expected_sign_index"],
            "nodes": _make_nodes(times, {"Sun": ("10", vecs)}),
        }
    metadata = _default_metadata()
    metadata["retrieved_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    doc = {
        "metadata": metadata,
        "panchanga_grid": {
            "label": PANCHANGA_GRID["label"],
            "nodes": pan_nodes,
        },
        "ingress_grids": ingress,
    }
    cache_path.write_text(json.dumps(doc, indent=2) + "\n")
    return doc


def load_or_build_reference(cache_path: Path, refresh: bool, offline: bool):
    doc = None
    if not refresh and cache_path.exists():
        try:
            doc = json.loads(cache_path.read_text())
        except Exception as exc:
            if offline:
                raise RuntimeError(f"cannot read cache {cache_path}: {exc}") from exc
            doc = None
    if not refresh and _valid_cache(doc):
        return doc
    if offline:
        raise RuntimeError(
            f"cache {cache_path} is missing or incomplete for the deep "
            "validation grids and --offline was requested"
        )
    try:
        return _fetch_fixture(cache_path)
    except Exception as exc:
        raise RuntimeError(
            f"JPL Horizons query failed and cache {cache_path} is not usable: {exc}"
        ) from exc


# ---------------------------------------------------------------------------
# Independent house-system formulas
# ---------------------------------------------------------------------------
def _house_frame(jd_ut: float, lat_deg: float, lon_deg: float):
    jd_tt = jd_ut + base.delta_t_seconds(jd_ut) / 86400.0
    dpsi, deps = ext.nutation_low_order_deg(jd_tt)
    eps = base.mean_obliquity_iau1976_deg(jd_tt) + deps
    gast = (ext.gmst_deg(jd_ut) + dpsi * math.cos(eps * DEG)) % 360.0
    ramc = (gast + lon_deg) % 360.0
    return jd_tt, dpsi, deps, eps, ramc


def _asc_mc_trop(ramc_deg: float, lat_deg: float, eps_deg: float):
    ramc = ramc_deg * DEG
    phi = lat_deg * DEG
    eps = eps_deg * DEG
    asc = math.degrees(math.atan2(
        math.cos(ramc),
        -(math.sin(ramc) * math.cos(eps) + math.tan(phi) * math.sin(eps)),
    )) % 360.0
    mc = math.degrees(math.atan2(
        math.sin(ramc), math.cos(ramc) * math.cos(eps)
    )) % 360.0
    return asc, mc


def _ecl_from_ra_trop(ra_deg: float, eps_deg: float) -> float:
    ra = ra_deg * DEG
    eps = eps_deg * DEG
    return math.degrees(math.atan2(
        math.sin(ra), math.cos(ra) * math.cos(eps)
    )) % 360.0


def _placidus_cusps_trop(ramc_deg: float, lat_deg: float, eps_deg: float):
    asc, mc = _asc_mc_trop(ramc_deg, lat_deg, eps_deg)
    cusps = [0.0] * 12
    cusps[0] = asc
    cusps[3] = (mc + 180.0) % 360.0
    cusps[6] = (asc + 180.0) % 360.0
    cusps[9] = mc
    eps = eps_deg * DEG
    phi = lat_deg * DEG
    # (index, fraction of semi-arc, use nocturnal arc, initial RA offset)
    specs = [
        (10, 1.0 / 3.0, False, 30.0),  # cusp 11
        (11, 2.0 / 3.0, False, 60.0),  # cusp 12
        (1, 1.0 / 3.0, True, 120.0),   # cusp 2
        (2, 2.0 / 3.0, True, 150.0),   # cusp 3
    ]
    for idx, frac, nocturnal, off in specs:
        for _ in range(200):
            ra = (ramc_deg + off) % 360.0
            lam = _ecl_from_ra_trop(ra, eps_deg)
            dec = math.asin(math.sin(eps) * math.sin(lam * DEG))
            arg = -math.tan(phi) * math.tan(dec)
            if abs(arg) > 1.0:
                raise ValueError(
                    f"Placidus circumpolar cusp at lat={lat_deg}, dec={math.degrees(dec):.3f}"
                )
            h0 = math.degrees(math.acos(arg))
            new_off = (h0 * frac) if not nocturnal else (h0 + (180.0 - h0) * frac)
            if abs(new_off - off) < 1e-12:
                off = new_off
                break
            off = new_off
        else:
            raise ValueError("Placidus cusp iteration did not converge")
        cusps[idx] = _ecl_from_ra_trop((ramc_deg + off) % 360.0, eps_deg)
    cusps[4] = (cusps[10] + 180.0) % 360.0   # cusp 5 opposite cusp 11
    cusps[5] = (cusps[11] + 180.0) % 360.0   # cusp 6 opposite cusp 12
    cusps[7] = (cusps[1] + 180.0) % 360.0    # cusp 8 opposite cusp 2
    cusps[8] = (cusps[2] + 180.0) % 360.0    # cusp 9 opposite cusp 3
    return cusps, mc, asc


def _porphyry_cusps_trop(ramc_deg: float, lat_deg: float, eps_deg: float):
    asc, mc = _asc_mc_trop(ramc_deg, lat_deg, eps_deg)
    ic = (mc + 180.0) % 360.0
    desc = (asc + 180.0) % 360.0

    def fwd(a, b):
        return (b - a) % 360.0

    a1 = fwd(mc, asc)
    a2 = fwd(asc, ic)
    a3 = fwd(ic, desc)
    a4 = fwd(desc, mc)
    c11 = (mc + a1 / 3.0) % 360.0
    c12 = (mc + 2.0 * a1 / 3.0) % 360.0
    c2 = (asc + a2 / 3.0) % 360.0
    c3 = (asc + 2.0 * a2 / 3.0) % 360.0
    c5 = (ic + a3 / 3.0) % 360.0
    c6 = (ic + 2.0 * a3 / 3.0) % 360.0
    c8 = (desc + a4 / 3.0) % 360.0
    c9 = (desc + 2.0 * a4 / 3.0) % 360.0
    return [asc, c2, c3, ic, c5, c6, desc, c8, c9, mc, c11, c12], mc, asc


def independent_house_cusps(method: str, jd_ut: float, lat_deg: float, lon_deg: float,
                            sidereal: bool):
    jd_tt, dpsi, _deps, eps, ramc = _house_frame(jd_ut, lat_deg, lon_deg)
    if method == "P":
        cusps, mc, asc = _placidus_cusps_trop(ramc, lat_deg, eps)
    elif method == "O":
        cusps, mc, asc = _porphyry_cusps_trop(ramc, lat_deg, eps)
    elif method == "equal":
        asc, mc = _asc_mc_trop(ramc, lat_deg, eps)
        cusps = [(asc + 30.0 * h) % 360.0 for h in range(12)]
    else:
        raise ValueError(f"unknown house method {method}")
    if sidereal:
        # Swiss sidereal houses subtract the true (nutation-included)
        # Lahiri ayanamsa from the tropical house frame.
        shift = base.lahiri_ayanamsa_deg(jd_tt) + dpsi
        cusps = [(c - shift) % 360.0 for c in cusps]
        mc = (mc - shift) % 360.0
        asc = (asc - shift) % 360.0
    return cusps, mc, asc


# ---------------------------------------------------------------------------
# Independent solar position / rise-set formulas
# ---------------------------------------------------------------------------
def _sun_apparent_tropical_and_eps(jd_ut: float):
    """Meeus low-precision apparent solar longitude (deg) and true obliquity."""
    jd_tt = jd_ut + base.delta_t_seconds(jd_ut) / 86400.0
    t = (jd_tt - 2451545.0) / 36525.0
    l0 = 280.46646 + 36000.76983 * t + 0.0003032 * t * t
    m = 357.52911 + 35999.05029 * t - 0.0001537 * t * t
    mr = m * DEG
    c = ((1.914602 - 0.004817 * t - 0.000014 * t * t) * math.sin(mr)
         + (0.019993 - 0.000101 * t) * math.sin(2.0 * mr)
         + 0.000289 * math.sin(3.0 * mr))
    true_lon = l0 + c
    omega = 125.04 - 1934.136 * t
    app_lon = true_lon - 0.00569 - 0.00478 * math.sin(omega * DEG)
    eps = (base.mean_obliquity_iau1976_deg(jd_tt)
           + 0.00256 * math.cos(omega * DEG))
    return app_lon % 360.0, eps, jd_tt


def _sun_altitude_independent(jd_ut: float, lat_deg: float, lon_deg: float) -> float:
    app_lon, eps, jd_tt = _sun_apparent_tropical_and_eps(jd_ut)
    eps_r = eps * DEG
    lam = app_lon * DEG
    ra = math.degrees(math.atan2(
        math.cos(eps_r) * math.sin(lam), math.cos(lam)
    )) % 360.0
    dec = math.asin(math.sin(eps_r) * math.sin(lam))
    dpsi, deps = ext.nutation_low_order_deg(jd_tt)
    true_eps = base.mean_obliquity_iau1976_deg(jd_tt) + deps
    gast = (ext.gmst_deg(jd_ut) + dpsi * math.cos(true_eps * DEG)) % 360.0
    hour_angle = (gast + lon_deg - ra) * DEG
    phi = lat_deg * DEG
    sin_alt = (math.sin(phi) * math.sin(dec)
               + math.cos(phi) * math.cos(dec) * math.cos(hour_angle))
    sin_alt = max(-1.0, min(1.0, sin_alt))
    return math.degrees(math.asin(sin_alt))


def _find_sun_event_independent(jd_seed_ut: float, lat_deg: float, lon_deg: float,
                                rising: bool, target_alt_deg: float):
    """First rising/setting of the local date (search starts at seed UT)."""
    def residual(jd):
        return _sun_altitude_independent(jd, lat_deg, lon_deg) - target_alt_deg

    step = 5.0 / 1440.0
    prev_jd = jd_seed_ut
    prev = residual(prev_jd)
    for i in range(1, 289):  # 24 h in 5-min steps
        jd = jd_seed_ut + i * step
        cur = residual(jd)
        crossed = (prev < 0.0 <= cur) if rising else (prev > 0.0 >= cur)
        if crossed:
            lo, hi = prev_jd, jd
            for _ in range(60):
                mid = 0.5 * (lo + hi)
                fm = residual(mid)
                if (rising and fm < 0.0) or ((not rising) and fm > 0.0):
                    lo = mid
                else:
                    hi = mid
            return 0.5 * (lo + hi)
        prev_jd = jd
        prev = cur
    return None


# ---------------------------------------------------------------------------
# Independent crossing reference interpolation
# ---------------------------------------------------------------------------
def _unwrap_series(vals):
    out = [vals[0]]
    for v in vals[1:]:
        prev = out[-1]
        out.append(v + 360.0 * round((prev - v) / 360.0))
    return out


def _lagrange4(times, vals, t):
    n = len(times)
    if t < times[0] - 1e-12 or t > times[-1] + 1e-12:
        raise ValueError(f"interpolation time {t} outside [{times[0]}, {times[-1]}]")
    if t <= times[0]:
        i = 0
    elif t >= times[-1]:
        i = n - 2
    else:
        i = 0
        while i < n - 2 and times[i + 1] < t:
            i += 1
    idx = [j for j in range(i - 1, i + 3) if 0 <= j < n]
    result = 0.0
    for a in idx:
        term = vals[a]
        for b in idx:
            if b != a:
                term *= (t - times[b]) / (times[a] - times[b])
        result += term
    return result


class ReferenceSeries:
    def __init__(self, nodes, need_moon: bool):
        self.times = [float(n["jd_ut"]) for n in nodes]
        sun_raw = [
            base.reference_sidereal_lon_deg(
                n["Sun"]["geometric_ecliptic_j2000_au"], float(n["jd_tt_queried"])
            )
            for n in nodes
        ]
        self.sun = _unwrap_series(sun_raw)
        self.moon = None
        if need_moon:
            moon_raw = [
                base.reference_sidereal_lon_deg(
                    n["Moon"]["geometric_ecliptic_j2000_au"], float(n["jd_tt_queried"])
                )
                for n in nodes
            ]
            self.moon = _unwrap_series(moon_raw)

    def sun_lon(self, jd_ut: float) -> float:
        return _lagrange4(self.times, self.sun, jd_ut) % 360.0

    def moon_lon(self, jd_ut: float) -> float:
        if self.moon is None:
            raise RuntimeError("Moon series not loaded")
        return _lagrange4(self.times, self.moon, jd_ut) % 360.0

    def indices(self, jd_ut: float):
        return panchanga_indices(self.sun_lon(jd_ut), self.moon_lon(jd_ut))


def panchanga_indices(sun_sid: float, moon_sid: float):
    elong = (moon_sid - sun_sid) % 360.0
    tithi = min(30, max(1, int(math.floor(elong / 12.0)) + 1))
    karana = min(60, max(1, int(math.floor(elong / 6.0)) + 1))
    seg = 360.0 / 27.0
    sum_ = (sun_sid + moon_sid) % 360.0
    yoga = min(27, max(1, int(math.floor(sum_ / seg)) + 1))
    nak0 = int(math.floor(moon_sid / seg)) % 27
    pada = min(4, max(1, int(math.floor((moon_sid - nak0 * seg) / (seg / 4.0))) + 1))
    return {
        "tithi": int(tithi),
        "karana": int(karana),
        "yoga": int(yoga),
        "nakshatra": nak0 + 1,
        "pada": int(pada),
    }


def _signed_wrap(deg: float) -> float:
    return ((deg + 180.0) % 360.0) - 180.0


# ---------------------------------------------------------------------------
# Time conversion helpers
# ---------------------------------------------------------------------------
def jd_to_gregorian(jd: float):
    """JD (UT) -> (year, month, day, hour, minute, second_rounded)."""
    jd2 = jd + 0.5
    z = math.floor(jd2)
    f = jd2 - z
    if z < 2299161:
        a = z
    else:
        alpha = math.floor((z - 1867216.25) / 36524.25)
        a = z + 1 + alpha - math.floor(alpha / 4)
    b = a + 1524
    c = math.floor((b - 122.1) / 365.25)
    d = math.floor(365.25 * c)
    e = math.floor((b - d) / 30.6001)
    day = b - d - math.floor(30.6001 * e) + f
    month = e - 1 if e < 14 else e - 13
    year = c - 4716 if month > 2 else c - 4715
    day_int = int(math.floor(day))
    frac = day - day_int
    total_sec = int(round(frac * 86400.0))
    if total_sec >= 86400:
        # Rare rounding carry: re-normalize through JD.
        return jd_to_gregorian(
            base.jd_from_gregorian(year, month, day_int, 0, 0) + 1.0
        )
    hour = total_sec // 3600
    minute = (total_sec % 3600) // 60
    second = total_sec % 60
    return int(year), int(month), int(day_int), int(hour), int(minute), int(second)


def _date_time_strings(y, m, d, hh, mi, ss):
    return f"{d:02d}/{m:02d}/{y:04d}", f"{hh:02d}:{mi:02d}:{ss:02d}"


def _parse_hms(time_s: str):
    """Parse HH:MM[:SS] plus an optional drik/to_dms ` (+N)` day offset."""
    s = time_s.strip()
    day_offset = 0
    if s.endswith(")") and "(" in s:
        clock, suffix = s.rsplit("(", 1)
        suffix = suffix[:-1].strip()
        if len(suffix) >= 2 and suffix[0] in "+-":
            day_offset = int(suffix[1:]) * (1 if suffix[0] == "+" else -1)
            s = clock.strip()
    parts = s.split(":")
    if len(parts) == 2:
        h, mi, ss = int(parts[0]), int(parts[1]), 0
    elif len(parts) == 3:
        h, mi, ss = int(parts[0]), int(parts[1]), int(parts[2])
    else:
        raise ValueError(f"bad time string {time_s!r}")
    return h, mi, ss, day_offset


# ---------------------------------------------------------------------------
# Checks: houses / MC / ascendant
# ---------------------------------------------------------------------------
def check_houses(api):
    print("\n=== MC / house cusps: API bhava-spans vs independent GMST/nutation/Placidus/Porphyry ===")
    methods = [("P", "Placidus", True), ("O", "Porphyry", True),
               ("equal", "Equal", False)]
    cusp_maxima = {"Placidus": 0.0, "Porphyry": 0.0, "Equal": 0.0}
    mc_maxima = 0.0
    asc_maxima = 0.0
    worst = {}
    for label, y, m, d, hh, mm, lat, lon, tz in HOUSE_SAMPLES:
        date_s = f"{d:02d}/{m:02d}/{y:04d}"
        time_s = f"{hh:02d}:{mm:02d}"
        jd_ut = base.jd_from_gregorian(y, m, d, hh, mm) - tz / 24.0
        birth = {
            "date": date_s, "time": time_s, "lat": lat, "lon": lon,
            "timezone_offset_hours": tz,
        }
        for frame, sidereal in (("tropical", False), ("sidereal", True)):
            profile = {"ayanamsa": "Tropical"} if not sidereal else {
                "ayanamsa": "Lahiri", "node_type": "Mean"
            }
            for method_code, method_name, has_mc in methods:
                payload = {
                    "birth_data": birth,
                    "profile": profile,
                    "method": method_code,
                }
                try:
                    out = api.post("/api/v1/ext/chart/bhava-spans", payload)
                    spans = out.get("spans")
                    if not isinstance(spans, list) or len(spans) != 12:
                        raise RuntimeError(f"expected 12 spans, got {type(spans).__name__}")
                    api_cusps = [
                        float(s["madhya"]["longitude_deg"]) % 360.0 for s in spans
                    ]
                    api_asc = float(out["ascendant_deg"]) % 360.0
                except Exception as exc:
                    record("Cusps", f"{label} {frame} {method_name}", False,
                           f"API call/schema error: {exc}")
                    record("Ascendant", f"{label} {frame} {method_name}", False,
                           f"API call/schema error: {exc}")
                    if has_mc:
                        record("MC", f"{label} {frame} {method_name}", False,
                               f"API call/schema error: {exc}")
                    continue
                ref_cusps, ref_mc, ref_asc = independent_house_cusps(
                    method_code, jd_ut, lat, lon, sidereal
                )
                # Individual cusp gated checks; track maxima.
                for h in range(12):
                    err = base.angular_diff_arcsec(api_cusps[h], ref_cusps[h])
                    cusp_maxima[method_name] = max(cusp_maxima[method_name], abs(err))
                    worst_cusp = worst.get("cusp")
                    if worst_cusp is None or abs(err) > worst_cusp[0]:
                        worst["cusp"] = (abs(err), err, label, frame, method_name, h + 1)
                    record(
                        "Cusps",
                        f"{label} {frame} {method_name} cusp {h + 1}",
                        abs(err) <= TOL_CUSP_ARCSEC,
                        f"api={api_cusps[h]:.6f} ref={ref_cusps[h]:.6f} "
                        f"err={err:+.3f}\" tol={TOL_CUSP_ARCSEC:.1f}\"",
                        abs(err),
                    )
                asc_err = base.angular_diff_arcsec(api_asc, ref_asc)
                asc_maxima = max(asc_maxima, abs(asc_err))
                if worst.get("asc") is None or abs(asc_err) > worst["asc"][0]:
                    worst["asc"] = (abs(asc_err), asc_err, label, frame, method_name)
                record(
                    "Ascendant",
                    f"{label} {frame} {method_name}",
                    abs(asc_err) <= TOL_ASC_ARCSEC,
                    f"api={api_asc:.6f} ref={ref_asc:.6f} "
                    f"err={asc_err:+.3f}\" tol={TOL_ASC_ARCSEC:.1f}\"",
                    abs(asc_err),
                )
                if has_mc:
                    # For P/O with ascendant_is_middle=true, spans[9].madhya
                    # is cusp 10 == MC.
                    api_mc = api_cusps[9]
                    mc_err = base.angular_diff_arcsec(api_mc, ref_mc)
                    mc_maxima = max(mc_maxima, abs(mc_err))
                    if worst.get("mc") is None or abs(mc_err) > worst["mc"][0]:
                        worst["mc"] = (abs(mc_err), mc_err, label, frame, method_name)
                    record(
                        "MC",
                        f"{label} {frame} {method_name}",
                        abs(mc_err) <= TOL_MC_ARCSEC,
                        f"api={api_mc:.6f} ref={ref_mc:.6f} "
                        f"err={mc_err:+.3f}\" tol={TOL_MC_ARCSEC:.1f}\"",
                        abs(mc_err),
                    )
    for cat in ("Cusps", "Ascendant", "MC"):
        summary = category_summary(cat)
        if summary:
            passed, total = summary
            print(f"  {cat}: {passed}/{total} passed")
    for name, val in sorted(cusp_maxima.items()):
        print(f"  max cusp |error| {name}: {val:.3f}\"")
    print(f"  max asc  |error|: {asc_maxima:.3f}\" "
          f"(tol {TOL_ASC_ARCSEC:.1f}\")")
    print(f"  max MC   |error|: {mc_maxima:.3f}\" "
          f"(tol {TOL_MC_ARCSEC:.1f}\")")
    if worst:
        print("  worst angular rows:")
        for key in ("cusp", "asc", "mc"):
            if key in worst:
                abs_err, err, label, frame, method = worst[key][:5]
                extra = (f" cusp {worst[key][5]}" if key == "cusp" else "")
                print(f"    {key}: {label} {frame} {method}{extra} "
                      f"err={err:+.3f}\" (|err|={abs_err:.3f}\")")


# ---------------------------------------------------------------------------
# Checks: rise/set and polar absence
# ---------------------------------------------------------------------------
def check_rise_set(api):
    print("\n=== Sunrise/sunset: independent Meeus altitude formula vs API ===")
    max_errors = {
        "exact_hindu": 0.0,
        "panchanga_hindu": 0.0,
        "panchanga_apparent": 0.0,
        "consistency": 0.0,
    }
    for label, y, m, d, lat, lon, tz in RISE_SET_SAMPLES:
        date_s = f"{d:02d}/{m:02d}/{y:04d}"
        place = {
            "date": date_s, "time": "12:00", "lat": lat, "lon": lon,
            "timezone_offset_hours": tz,
        }
        jd_midnight_ut = base.jd_from_gregorian(y, m, d, 0, 0) - tz / 24.0
        try:
            exact = api.post("/api/v1/ext/panchanga/exact-rise-set", place)
        except Exception as exc:
            exact = {}
            record("Rise/set exact", f"{label}", False, f"API error: {exc}")

        exact_jds = {}
        for rising, event in ((True, "sunrise"), (False, "sunset")):
            ref_h = _find_sun_event_independent(
                jd_midnight_ut, lat, lon, rising, 0.0
            )
            api_jd = exact.get(event + "_jd_ut")
            exact_jds[event] = api_jd
            if ref_h is None or not isinstance(api_jd, (int, float)):
                record(
                    "Rise/set exact", f"{label} {event} Hindu", False,
                    f"reference={ref_h} api_jd={api_jd}",
                )
                continue
            err = (float(api_jd) - ref_h) * 86400.0
            max_errors["exact_hindu"] = max(max_errors["exact_hindu"], abs(err))
            record(
                "Rise/set exact", f"{label} {event} Hindu",
                abs(err) <= TOL_RISE_HINDU_SEC,
                f"api={api_jd:.6f} ref={ref_h:.6f} err={err:+.2f}s "
                f"tol={TOL_RISE_HINDU_SEC:.0f}s",
                abs(err),
            )

        for mode, target, tol, key in (
            ("hindu", 0.0, TOL_RISE_HINDU_SEC, "panchanga_hindu"),
            ("apparent", -0.8333333333333334, TOL_RISE_APPARENT_SEC,
             "panchanga_apparent"),
        ):
            try:
                pan = api.post("/api/v1/chart/panchanga",
                               dict(place, rise_set_mode=mode))
            except Exception as exc:
                record("Rise/set panchanga", f"{label} {mode}", False,
                       f"API error: {exc}")
                continue
            ref_rise = _find_sun_event_independent(
                jd_midnight_ut, lat, lon, True, target
            )
            # A day's sunset follows that day's sunrise. At high latitudes the
            # sunset of the civil date can fall just after the next local
            # midnight (PyJHora/drik emits e.g. "00:05:07 (+1)"); searching the
            # day's sunset from midnight would instead pick the previous
            # daylight's sunset when it occurs just after midnight.
            ref_set = _find_sun_event_independent(
                ref_rise if ref_rise is not None else jd_midnight_ut,
                lat, lon, False, target
            )
            for rising, event in ((True, "sunrise"), (False, "sunset")):
                ref_t = ref_rise if rising else ref_set
                api_str = pan.get(event)
                if ref_t is None or not isinstance(api_str, str):
                    record(
                        "Rise/set panchanga", f"{label} {mode} {event}", False,
                        f"reference={ref_t} api={api_str!r}",
                    )
                    continue
                try:
                    h, mi, sec, day_offset = _parse_hms(api_str)
                    jd_api_str = (
                        base.jd_from_gregorian(
                            y, m, d, h + 24 * day_offset, mi + sec / 60.0
                        )
                        - tz / 24.0
                    )
                except Exception as exc:
                    record(
                        "Rise/set panchanga", f"{label} {mode} {event}", False,
                        f"cannot parse time {api_str!r}: {exc}",
                    )
                    continue
                err = (jd_api_str - ref_t) * 86400.0
                max_errors[key] = max(max_errors[key], abs(err))
                record(
                    "Rise/set panchanga", f"{label} {mode} {event}",
                    abs(err) <= tol,
                    f"api={api_str} jd={jd_api_str:.6f} ref={ref_t:.6f} "
                    f"err={err:+.2f}s tol={tol:.0f}s",
                    abs(err),
                )
                if mode == "hindu":
                    api_jd = exact_jds.get(event)
                    if isinstance(api_jd, (int, float)):
                        cons = (jd_api_str - float(api_jd)) * 86400.0
                        max_errors["consistency"] = max(
                            max_errors["consistency"], abs(cons)
                        )
                        record(
                            "Rise/set API consistency",
                            f"{label} {event} exact-vs-panchanga",
                            abs(cons) <= TOL_RISE_API_CONSISTENCY_SEC,
                            f"exact_jd={api_jd:.6f} pan_string_jd="
                            f"{jd_api_str:.6f} diff={cons:+.2f}s "
                            f"tol={TOL_RISE_API_CONSISTENCY_SEC:.1f}s",
                            abs(cons),
                        )

    for cat in ("Rise/set exact", "Rise/set panchanga", "Rise/set API consistency"):
        summary = category_summary(cat)
        if summary:
            passed, total = summary
            print(f"  {cat}: {passed}/{total} passed")
    print(f"  max Hindu exact |error|: {max_errors['exact_hindu']:.2f}s "
          f"(tol {TOL_RISE_HINDU_SEC:.0f}s)")
    print(f"  max panchanga hindu |error|: {max_errors['panchanga_hindu']:.2f}s "
          f"(tol {TOL_RISE_HINDU_SEC:.0f}s)")
    print(f"  max panchanga apparent |error|: "
          f"{max_errors['panchanga_apparent']:.2f}s "
          f"(tol {TOL_RISE_APPARENT_SEC:.0f}s; textbook -0.8333 vs Swiss model)")
    print(f"  max exact-vs-panchanga string diff: "
          f"{max_errors['consistency']:.2f}s "
          f"(tol {TOL_RISE_API_CONSISTENCY_SEC:.1f}s)")

    print("\n=== Polar rise/set absence semantics (Tromso) ===")
    for label, y, m, d, lat, lon, tz, desc in POLAR_SAMPLES:
        date_s = f"{d:02d}/{m:02d}/{y:04d}"
        place = {
            "date": date_s, "time": "12:00", "lat": lat, "lon": lon,
            "timezone_offset_hours": tz,
        }
        jd_midnight_ut = base.jd_from_gregorian(y, m, d, 0, 0) - tz / 24.0
        # Independent absence: no crossing of altitude 0 in the local date.
        for rising, event in ((True, "sunrise"), (False, "sunset")):
            ref_h = _find_sun_event_independent(
                jd_midnight_ut, lat, lon, rising, 0.0
            )
            record(
                "Polar independent absence", f"{label} {event}",
                ref_h is None,
                f"{desc}; independent crossing={ref_h}",
            )
        try:
            exact = api.post("/api/v1/ext/panchanga/exact-rise-set", place)
            exact_ok = (
                exact.get("sunrise") is None
                and exact.get("sunset") is None
                and exact.get("sunrise_jd_ut") is None
                and exact.get("sunset_jd_ut") is None
            )
            record(
                "Polar exact null", label, exact_ok,
                "all sunrise/sunset ISO and JD fields null "
                f"(got { {k: exact.get(k) for k in ('sunrise','sunset','sunrise_jd_ut','sunset_jd_ut')} })",
            )
        except Exception as exc:
            record("Polar exact null", label, False, f"API error: {exc}")

        try:
            pan = api.post("/api/v1/chart/panchanga", place)
            for event in ("sunrise", "sunset"):
                err_key = event + "_error"
                val = pan.get(event)
                err_s = pan.get(err_key)
                ok = (
                    val is None
                    and isinstance(err_s, str) and bool(err_s.strip())
                    and "circumpolar" in err_s.lower()
                )
                record(
                    "Polar panchanga null+error", f"{label} {event}", ok,
                    f"{event}={val!r} {err_key}={err_s!r}",
                )
            # Dependent limbs must degrade cleanly instead of inventing times.
            for field, err_field in (
                ("abhijit_muhurta", "abhijit_error"),
                ("vedic_time", "vedic_time_error"),
            ):
                val = pan.get(field)
                err_s = pan.get(err_field)
                ok = (val is None and isinstance(err_s, str) and bool(err_s.strip()))
                record(
                    "Polar dependent limbs", f"{label} {field}", ok,
                    f"{field}={val!r} {err_field}={err_s!r}",
                )
        except Exception as exc:
            record("Polar panchanga null+error", label, False, f"API error: {exc}")

    for cat in ("Polar independent absence", "Polar exact null",
                "Polar panchanga null+error", "Polar dependent limbs"):
        summary = category_summary(cat)
        if summary:
            passed, total = summary
            print(f"  {cat}: {passed}/{total} passed")


# ---------------------------------------------------------------------------
# Checks: crossing / panchanga boundaries
# ---------------------------------------------------------------------------
def _limb_target(limb: str, new_index: int) -> float:
    if limb == "tithi":
        return ((new_index - 1) * 12.0) % 360.0
    if limb == "karana":
        return ((new_index - 1) * 6.0) % 360.0
    if limb == "yoga":
        seg = 360.0 / 27.0
        return ((new_index - 1) * seg) % 360.0
    if limb == "nakshatra":
        seg = 360.0 / 27.0
        return ((new_index - 1) * seg) % 360.0
    raise ValueError(limb)


def _limb_residual(ref: ReferenceSeries, limb: str, target_deg: float, jd_ut: float):
    sun = ref.sun_lon(jd_ut)
    moon = ref.moon_lon(jd_ut)
    if limb in ("tithi", "karana"):
        val = (moon - sun) % 360.0
    elif limb == "yoga":
        val = (sun + moon) % 360.0
    elif limb == "nakshatra":
        val = moon
    else:
        raise ValueError(limb)
    return _signed_wrap(val - target_deg)


def _find_boundaries(ref: ReferenceSeries):
    times = ref.times
    idx = [panchanga_indices(ref.sun_lon(t), ref.moon_lon(t)) for t in times]
    found = []
    for i in range(len(times) - 1):
        t0, t1 = times[i], times[i + 1]
        before, after = idx[i], idx[i + 1]
        for limb in ("tithi", "karana", "yoga", "nakshatra"):
            if before[limb] == after[limb]:
                continue
            target = _limb_target(limb, after[limb])
            f0 = _limb_residual(ref, limb, target, t0)
            f1 = _limb_residual(ref, limb, target, t1)
            if not (f0 < 0.0 <= f1) and not (f0 > 0.0 >= f1):
                # Wrapped/bracket oddity; retry with tiny inset.
                f0 = _limb_residual(ref, limb, target, t0 + 1e-9)
                f1 = _limb_residual(ref, limb, target, t1 - 1e-9)
            if f0 == 0.0:
                root = t0
            elif f1 == 0.0:
                root = t1
            else:
                lo, hi = t0, t1
                flo = _limb_residual(ref, limb, target, lo)
                for _ in range(70):
                    mid = 0.5 * (lo + hi)
                    fm = _limb_residual(ref, limb, target, mid)
                    if (flo < 0.0 and fm < 0.0) or (flo > 0.0 and fm > 0.0):
                        lo = mid
                        flo = fm
                    else:
                        hi = mid
                root = 0.5 * (lo + hi)
            found.append({
                "limb": limb,
                "target_deg": target,
                "jd_ut": root,
                "bracket": (t0, t1),
                "from_index": before[limb],
                "to_index": after[limb],
            })
    # Group crossings that occur at essentially the same instant
    # (e.g. a tithi boundary is also a karana boundary).
    found.sort(key=lambda r: r["jd_ut"])
    groups = []
    for ent in found:
        if groups and abs(ent["jd_ut"] - groups[-1]["jd_ut"]) * 86400.0 < 2.0:
            groups[-1]["limbs"].append(ent)
        else:
            groups.append({"jd_ut": ent["jd_ut"], "limbs": [ent]})
    return groups


def check_panchanga_boundaries(api, fixture):
    print("\n=== Panchanga boundary crossings: independent Horizons-derived roots vs API at +/- offsets ===")
    ref = ReferenceSeries(fixture["panchanga_grid"]["nodes"], need_moon=True)
    groups = _find_boundaries(ref)
    for group in groups:
        limb_desc = ", ".join(
            f"{e['limb']} {e['from_index']}->{e['to_index']}"
            for e in group["limbs"]
        )
        y0, m0, d0, h0, mi0, s0 = jd_to_gregorian(group["jd_ut"])
        print(f"  root {group['jd_ut']:.9f} "
              f"({y0:04d}-{m0:02d}-{d0:02d} {h0:02d}:{mi0:02d}:{s0:02d} UT): "
              f"{limb_desc}")
    for group in groups:
        root = group["jd_ut"]
        limbs_desc = "+".join(e["limb"] for e in group["limbs"])
        for sign in (-1, 1):
            target_jd = root + sign * TOL_PANCHANGA_OFFSET_SEC / 86400.0
            y, m, d, hh, mi, ss = jd_to_gregorian(target_jd)
            date_s, time_s = _date_time_strings(y, m, d, hh, mi, ss)
            # Actual JD represented by the rounded API clock string.
            actual_jd = base.jd_from_gregorian(y, m, d, hh, mi + ss / 60.0)
            payload = {
                "date": date_s, "time": time_s,
                "lat": 28.6139, "lon": 77.2090,
                "timezone_offset_hours": 0.0,
            }
            side = "before" if sign < 0 else "after"
            try:
                out = api.post("/api/v1/chart/panchanga", payload)
                got = {
                    "tithi": int(out["tithi"]["index"]),
                    "karana": int(out["karana"]["index"]),
                    "yoga": int(out["yoga"]["index"]),
                    "nakshatra": int(out["nakshatra"]["index"]),
                    "pada": int(out["nakshatra"]["pada"]),
                }
            except Exception as exc:
                record(
                    "Panchanga boundary", f"{limbs_desc} {side}", False,
                    f"API/schema error at {date_s} {time_s}: {exc}",
                )
                continue
            expected = ref.indices(actual_jd)
            for limb in PANCHANGA_LIMBS:
                ok = got[limb] == expected[limb]
                record(
                    "Panchanga boundary",
                    f"{limbs_desc} {side} @ {date_s} {time_s} {limb}",
                    ok,
                    f"api={got[limb]} ref={expected[limb]} "
                    f"(offset {sign * TOL_PANCHANGA_OFFSET_SEC:+d}s from root)",
                )
    # Explicitly assert the boundary limbs changed across the group.
    for group in groups:
        before = ref.indices(group["jd_ut"] - TOL_PANCHANGA_OFFSET_SEC / 86400.0)
        after = ref.indices(group["jd_ut"] + TOL_PANCHANGA_OFFSET_SEC / 86400.0)
        for e in group["limbs"]:
            limb = e["limb"]
            ok = before[limb] != after[limb]
            record(
                "Panchanga boundary transition",
                f"{limb} at {group['jd_ut']:.6f}",
                ok,
                f"before={before[limb]} after={after[limb]} "
                f"({e['from_index']}->{e['to_index']})",
            )
    summary = category_summary("Panchanga boundary")
    if summary:
        passed, total = summary
        print(f"  Panchanga boundary index checks: {passed}/{total} passed")
    summary = category_summary("Panchanga boundary transition")
    if summary:
        passed, total = summary
        print(f"  Panchanga boundary transitions: {passed}/{total} passed "
              f"({len(groups)} crossing groups)")


def check_solar_ingresses(api, fixture):
    print("\n=== Solar sidereal sign ingresses: independent Horizons crossing vs API ===")
    ingress_time_errors = {}
    for spec in INGRESS_GRIDS:
        label = spec["label"]
        ig = fixture["ingress_grids"][label]
        ref = ReferenceSeries(ig["nodes"], need_moon=False)
        bnd = float(spec["boundary_deg"])
        exp_sign = int(spec["expected_sign_index"])
        # Locate the forward crossing of the boundary in the grid.
        root = None
        for i in range(len(ref.times) - 1):
            t0, t1 = ref.times[i], ref.times[i + 1]
            d0 = _signed_wrap(ref.sun_lon(t0) - bnd)
            d1 = _signed_wrap(ref.sun_lon(t1) - bnd)
            if d0 < 0.0 <= d1:
                lo, hi = t0, t1
                flo = d0
                for _ in range(70):
                    mid = 0.5 * (lo + hi)
                    fm = _signed_wrap(ref.sun_lon(mid) - bnd)
                    if (flo < 0.0 and fm < 0.0) or (flo > 0.0 and fm > 0.0):
                        lo = mid
                        flo = fm
                    else:
                        hi = mid
                root = 0.5 * (lo + hi)
                break
        if root is None:
            record("Solar ingress", f"{label} independent crossing found", False,
                   "no crossing of boundary in fixture grid")
            continue
        y0, m0, d0, h0, mi0, s0 = jd_to_gregorian(root)
        print(f"  {label}: reference crossing {root:.9f} "
              f"({y0:04d}-{m0:02d}-{d0:02d} {h0:02d}:{mi0:02d}:{s0:02d} UT), "
              f"boundary {bnd:.1f} deg, enters sign index {exp_sign}")

        # Ask sign-entries one day before the crossing for the next Sun entry.
        probe_jd = root - 1.0
        y, m, d, hh, mi, ss = jd_to_gregorian(probe_jd)
        date_s, time_s = _date_time_strings(y, m, d, hh, mi, ss)
        payload = {
            "date": date_s, "time": time_s,
            "lat": 28.6139, "lon": 77.2090,
            "timezone_offset_hours": 0.0,
        }
        try:
            se = api.post("/api/v1/ext/panchanga/sign-entries", payload)
            nxt = se.get("next_sun_sign_entry")
            api_jd = float(nxt["jd_ut"])
            api_sign = int(nxt["sign_index"])
            err = (api_jd - root) * 86400.0
            ingress_time_errors[label] = abs(err)
            record(
                "Solar ingress", f"{label} sign-entries time",
                abs(err) <= TOL_INGRESS_SEC,
                f"api_jd={api_jd:.9f} ref_jd={root:.9f} err={err:+.2f}s "
                f"tol={TOL_INGRESS_SEC:.0f}s",
                abs(err),
            )
            record(
                "Solar ingress", f"{label} sign-entries sign",
                api_sign == exp_sign,
                f"api_sign_index={api_sign} ({nxt.get('sign')}) "
                f"expected={exp_sign} ({spec['sign_code']})",
            )
        except Exception as exc:
            record("Solar ingress", f"{label} sign-entries", False,
                   f"API/schema error: {exc}")

        for sign in (-1, 1):
            target_jd = root + sign * TOL_PANCHANGA_OFFSET_SEC / 86400.0
            y, m, d, hh, mi, ss = jd_to_gregorian(target_jd)
            date_s, time_s = _date_time_strings(y, m, d, hh, mi, ss)
            actual_jd = base.jd_from_gregorian(y, m, d, hh, mi + ss / 60.0)
            birth = {
                "date": date_s, "time": time_s,
                "lat": 28.6139, "lon": 77.2090,
                "timezone_offset_hours": 0.0,
            }
            side = "before" if sign < 0 else "after"
            try:
                rasi = api.post("/api/v1/chart/rasi", {
                    "birth_data": birth,
                    "profile": {"ayanamsa": "Lahiri", "node_type": "Mean"},
                })
                table = {
                    p.get("name"): p for p in rasi.get("planetary_table", [])
                    if isinstance(p, dict)
                }
                sun = table.get("Sun")
                if not isinstance(sun, dict) or sun.get("full_degree") is None:
                    raise RuntimeError("Sun full_degree missing")
                lon_api = float(sun["full_degree"]) % 360.0
                sign_idx = int(math.floor(lon_api / 30.0)) % 12
                expected_side_sign = (
                    (exp_sign - 1) % 12 if sign < 0 else exp_sign
                )
                delta = _signed_wrap(lon_api - bnd)
                side_ok = delta < 0.0 if sign < 0 else delta > 0.0
                ok = (sign_idx == expected_side_sign) and side_ok
                record(
                    "Solar ingress",
                    f"{label} {side} @ {date_s} {time_s}",
                    ok,
                    f"Sun full_degree={lon_api:.6f} sign_idx={sign_idx} "
                    f"expected_sign_idx={expected_side_sign} "
                    f"side_delta={delta:+.6f} deg",
                )
            except Exception as exc:
                record("Solar ingress", f"{label} {side}", False,
                       f"API/schema error: {exc}")
        # Diagnostic: API Sun longitude vs independent reference at +/- offset.
        # (Gated sign-side logic above already catches crossing errors; this
        # line reports the independent interpolation agreement for context.)
        for sign in (-1, 1):
            target_jd = root + sign * TOL_PANCHANGA_OFFSET_SEC / 86400.0
            y, m, d, hh, mi, ss = jd_to_gregorian(target_jd)
            actual_jd = base.jd_from_gregorian(y, m, d, hh, mi + ss / 60.0)
            date_s, time_s = _date_time_strings(y, m, d, hh, mi, ss)
            try:
                rasi = api.post("/api/v1/chart/rasi", {
                    "birth_data": {
                        "date": date_s, "time": time_s,
                        "lat": 28.6139, "lon": 77.2090,
                        "timezone_offset_hours": 0.0,
                    },
                    "profile": {"ayanamsa": "Lahiri", "node_type": "Mean"},
                })
                table = {p.get("name"): p for p in rasi.get("planetary_table", [])
                         if isinstance(p, dict)}
                lon_api = float(table["Sun"]["full_degree"]) % 360.0
                lon_ref = ref.sun_lon(actual_jd)
                err_as = base.angular_diff_arcsec(lon_api, lon_ref)
                record(
                    "Solar ingress longitude diagnostic",
                    f"{label} {'before' if sign < 0 else 'after'}",
                    abs(err_as) <= 2.0,
                    f"api={lon_api:.6f} ref={lon_ref:.6f} "
                    f"err={err_as:+.3f}\" (diagnostic tol 2\")",
                    abs(err_as),
                )
            except Exception as exc:
                record(
                    "Solar ingress longitude diagnostic",
                    f"{label} {'before' if sign < 0 else 'after'}", False,
                    f"API/schema error: {exc}",
                )

    for cat in ("Solar ingress", "Solar ingress longitude diagnostic"):
        summary = category_summary(cat)
        if summary:
            passed, total = summary
            print(f"  {cat}: {passed}/{total} passed")
    for label, val in ingress_time_errors.items():
        print(f"  {label} sign-entries crossing time |error|: {val:.2f}s "
              f"(tol {TOL_INGRESS_SEC:.0f}s)")
    if ingress_time_errors:
        print(f"  max ingress crossing time |error|: "
              f"{max(ingress_time_errors.values()):.2f}s "
              f"(tol {TOL_INGRESS_SEC:.0f}s)")
    diag_rows = [r for r in RECORDS
                 if r["category"] == "Solar ingress longitude diagnostic"]
    if diag_rows:
        worst = max(diag_rows, key=lambda r: r["value"] or 0.0)
        print(f"  max ingress Sun longitude |err| (diagnostic): "
              f"{worst['value']:.3f}\" at {worst['name']}")


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------
def main(argv=None) -> int:
    global TOL_CUSP_ARCSEC, TOL_MC_ARCSEC, TOL_ASC_ARCSEC
    global TOL_RISE_HINDU_SEC, TOL_RISE_APPARENT_SEC, TOL_INGRESS_SEC
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--refresh", action="store_true",
                        help="re-query JPL Horizons and rewrite the fixture")
    parser.add_argument("--offline", action="store_true",
                        help="use only the cached Horizons fixture; never query network")
    parser.add_argument("--cache", type=Path, default=DEFAULT_CACHE,
                        help=f"deep reference cache JSON (default: {DEFAULT_CACHE})")
    parser.add_argument("--tolerance-cusp-arcsec", type=float,
                        default=TOL_CUSP_ARCSEC)
    parser.add_argument("--tolerance-mc-arcsec", type=float,
                        default=TOL_MC_ARCSEC)
    parser.add_argument("--tolerance-asc-arcsec", type=float,
                        default=TOL_ASC_ARCSEC)
    parser.add_argument("--tolerance-rise-hindu-sec", type=float,
                        default=TOL_RISE_HINDU_SEC)
    parser.add_argument("--tolerance-rise-apparent-sec", type=float,
                        default=TOL_RISE_APPARENT_SEC)
    parser.add_argument("--tolerance-ingress-sec", type=float,
                        default=TOL_INGRESS_SEC)
    args = parser.parse_args(argv)
    if args.refresh and args.offline:
        parser.error("--refresh and --offline are mutually exclusive")

    # Override module tolerances with CLI values.
    TOL_CUSP_ARCSEC = args.tolerance_cusp_arcsec
    TOL_MC_ARCSEC = args.tolerance_mc_arcsec
    TOL_ASC_ARCSEC = args.tolerance_asc_arcsec
    TOL_RISE_HINDU_SEC = args.tolerance_rise_hindu_sec
    TOL_RISE_APPARENT_SEC = args.tolerance_rise_apparent_sec
    TOL_INGRESS_SEC = args.tolerance_ingress_sec

    try:
        fixture = load_or_build_reference(args.cache, args.refresh, args.offline)
    except Exception as exc:
        print(f"RESULT: SKIPPED (independent reference unavailable: {exc})")
        return 0

    env = base._cargo_env()
    try:
        ephe_dir = base._ephe_dir(env)
        api_exe = base._find_or_build_api(env)
        if api_exe is None:
            raise RuntimeError("jyotish-api binary unavailable and cargo build failed")
    except Exception as exc:
        print(f"RESULT: SKIPPED (Rust API environment unavailable: {exc})")
        return 0

    meta = fixture.get("metadata") if isinstance(fixture, dict) else {}
    if not isinstance(meta, dict):
        meta = {}
    print("Deep independent ephemeris validation: Rust API vs JPL Horizons / astronomy formulas")
    print(f"Reference service : {meta.get('reference_service', 'NASA/JPL Horizons API')}")
    print(f"Ephemeris source  : {meta.get('horizons_ephemeris', 'JPL DE441')}")
    print(f"Reference cache   : {args.cache}")
    print(f"House samples     : {len(HOUSE_SAMPLES)} locations/dates x 2 frames "
          f"(tropical, Lahiri) x Placidus/Porphyry/equal")
    print(f"Rise/set samples  : {len(RISE_SET_SAMPLES)} non-polar places + "
          f"{len(POLAR_SAMPLES)} polar (Tromso)")
    print(f"Boundary grid     : {PANCHANGA_GRID['label']} "
          f"({PANCHANGA_GRID['count']} nodes, {PANCHANGA_GRID['step_days'] * 1440:.0f}-min)")
    print(f"Ingress grids     : {', '.join(s['label'] for s in INGRESS_GRIDS)}")
    print("Tolerances        : "
          f"cusps <= {TOL_CUSP_ARCSEC:.1f}\"; MC/asc <= {TOL_MC_ARCSEC:.1f}\"/"
          f"{TOL_ASC_ARCSEC:.1f}\"; rise/set Hindu <= {TOL_RISE_HINDU_SEC:.0f}s, "
          f"apparent <= {TOL_RISE_APPARENT_SEC:.0f}s; ingress JD <= "
          f"{TOL_INGRESS_SEC:.0f}s; panchanga indices exact at "
          f"+/-{TOL_PANCHANGA_OFFSET_SEC}s")
    print("Notes             : no standalone MC/cusp field in REST/OpenAPI; "
          "bhava-spans spans[*].madhya exposes house-system cusps/MC as described in docstring.")

    try:
        with ext.ApiServer(api_exe, ephe_dir, env) as api:
            check_houses(api)
            check_rise_set(api)
            check_panchanga_boundaries(api, fixture)
            check_solar_ingresses(api, fixture)
    except Exception as exc:
        print(f"RESULT: SKIPPED (Rust API server/harness unavailable: {exc})")
        return 0

    total = len(RECORDS)
    passed = sum(1 for r in RECORDS if r["passed"])
    failed = [r for r in RECORDS if not r["passed"]]
    print(f"\nTotal gated checks: {passed}/{total} passed")
    if failed:
        print(f"Failures ({len(failed)}):")
        for r in failed[:40]:
            print(f"  [{r['category']}] {r['name']}: {r['detail']}")
        if len(failed) > 40:
            print(f"  ... and {len(failed) - 40} more")
    print("RESULT:", "PASS" if not failed else "FAIL")
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
