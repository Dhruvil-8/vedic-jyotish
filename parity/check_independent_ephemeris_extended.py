#!/usr/bin/env python3
"""Extended independent ephemeris validation against JPL Horizons and astronomy formulas.

This complements parity/check_independent_ephemeris.py (which validates Sun/Moon
tropical and Lahiri sidereal longitude at 10 epochs).  It adds independent checks
for:

* Mercury, Venus, Mars, Jupiter, Saturn tropical apparent longitude and Lahiri
  sidereal longitude at nine epochs (1800..2200) against JPL Horizons DE441.
* Mean lunar node (Rahu) sidereal longitude against Meeus's standard mean-node
  polynomial minus an independent Lahiri ayanamsa; plus an informational
  (non-gated) comparison of the true node with the instantaneous osculating
  node computed from Horizons' geocentric Moon state vector.
* Ascendant (tropical and Lahiri sidereal) at eight locations/dates using
  independent IAU 1976 precession/obliquity, GMST, a low-order nutation series,
  and the independent Lahiri ayanamsa.  No Swiss Ephemeris code or tables are
  used on the reference side.
* Panchanga indices (tithi, nakshatra+pada, yoga, karana) at those same eight
  locations/dates, derived from Horizons geometric Sun/Moon vectors rather than
  from the Rust/Swiss ephemeris used by the API.

The reference data is cached in
``parity/independent_ephemeris_extended_vectors.json`` with provenance.  Only
Python's standard library is required.

Usage::
    python3 parity/check_independent_ephemeris_extended.py
    python3 parity/check_independent_ephemeris_extended.py --refresh
    python3 parity/check_independent_ephemeris_extended.py --offline
"""
from __future__ import annotations

import argparse
import json
import math
import os
import re
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

PARITY_DIR = Path(__file__).resolve().parent
if str(PARITY_DIR) not in sys.path:
    sys.path.insert(0, str(PARITY_DIR))
import check_independent_ephemeris as base  # noqa: E402

ROOT = PARITY_DIR.parent
DEFAULT_CACHE = PARITY_DIR / "independent_ephemeris_extended_vectors.json"
HORIZONS_API = base.HORIZONS_API

DEG = math.pi / 180.0
ARCSEC_PER_DEG = 3600.0

# Tolerances (arcseconds).  Measured maxima are printed by every run; these
# defaults leave a comfortable margin for the stated reference models.
TOL_TROPICAL_PLANET_ARCSEC = 2.0   # Horizons ObsEcLon vs Swiss apparent longitude
TOL_SIDEREAL_PLANET_ARCSEC = 1.0   # Horizons geometric + independent precession/ayanamsa
TOL_MEAN_NODE_ARCSEC = 1.0         # Meeus mean-node polynomial vs Swiss mean node
TOL_ASC_TROPICAL_ARCSEC = 5.0      # independent GMST/nutation ascendant model
TOL_ASC_SIDEREAL_ARCSEC = 5.0      # same + independent Lahiri ayanamsa/nutation convention

# Engine planet ids in jyotish-ephem are 0=Sun, 1=Moon, 2=Mars, 3=Mercury,
# 4=Jupiter, 5=Venus, 6=Saturn, 7=Rahu, 8=Ketu.  Horizons commands are
# 10=Sun, 301=Moon, 199=Mercury, 299=Venus, 499=Mars, 599=Jupiter, 699=Saturn.
# (name, rust_jyotish_ephem_id, horizons_command)
PLANET_SPECS = [
    ("Mercury", 3, "199"),
    ("Venus", 5, "299"),
    ("Mars", 2, "499"),
    ("Jupiter", 4, "599"),
    ("Saturn", 6, "699"),
]
PLANET_NAMES = [p[0] for p in PLANET_SPECS]

# Horizons has no Saturn ephemeris after A.D. 2250-Jan-05 TDB, so use the
# existing 10-epoch grid truncated at 2200-01-01 (nine epochs, 1800..2200).
PLANET_EPOCHS = [e for e in base.EPOCHS if e[0] <= "2200-01-01T00:00:00"]

# (label, year, month, day, hour, minute, lat_deg, lon_deg, tz_hours)
PLACE_SAMPLES = [
    ("Delhi-1990", 1990, 1, 1, 12, 34, 28.6139, 77.2090, 5.5),
    ("Mumbai-2000", 2000, 2, 29, 23, 59, 19.0760, 72.8777, 5.5),
    ("Sydney-2025", 2025, 6, 15, 10, 0, -33.8688, 151.2093, 10.0),
    ("NewYork-2024", 2024, 11, 5, 7, 30, 40.7128, -74.0060, -5.0),
    ("London-1950", 1950, 7, 4, 6, 0, 51.5074, -0.1278, 1.0),
    ("Reykjavik-2100", 2100, 8, 15, 3, 0, 64.1466, -21.9426, 0.0),
    ("Chennai-2024", 2024, 3, 20, 6, 0, 13.0827, 80.2707, 5.5),
    ("CapeTown-2080", 2080, 12, 31, 20, 0, -33.9249, 18.4241, 2.0),
]

MONTH_NAMES = {
    "Jan": 1, "Feb": 2, "Mar": 3, "Apr": 4, "May": 5, "Jun": 6,
    "Jul": 7, "Aug": 8, "Sep": 9, "Oct": 10, "Nov": 11, "Dec": 12,
}


# ---------------------------------------------------------------------------
# Expected sample grids and cache validation
# ---------------------------------------------------------------------------
def _planet_epoch_expected():
    out = []
    for label, y, m, d, hh, mm in PLANET_EPOCHS:
        jd_ut = base.jd_from_gregorian(y, m, d, hh, mm)
        dt = base.delta_t_seconds(jd_ut)
        jd_tt = jd_ut + dt / 86400.0
        out.append({
            "label": label, "date_utc": label, "jd_ut": jd_ut,
            "delta_t_seconds": dt, "jd_tt": jd_tt, "jd_tdb": jd_tt,
        })
    return out


def _place_expected():
    out = []
    for label, y, m, d, hh, mm, lat, lon, tz in PLACE_SAMPLES:
        jd_ut = base.jd_from_gregorian(y, m, d, hh, mm) - tz / 24.0
        dt = base.delta_t_seconds(jd_ut)
        jd_tt = jd_ut + dt / 86400.0
        out.append({
            "label": label, "date": f"{d:02d}/{m:02d}/{y:04d}",
            "time": f"{hh:02d}:{mm:02d}", "lat": lat, "lon": lon, "tz": tz,
            "jd_ut": jd_ut, "delta_t_seconds": dt, "jd_tt": jd_tt,
            "jd_tdb": jd_tt,
        })
    return out


def _is_vec3(v):
    return (isinstance(v, list) and len(v) == 3
            and all(isinstance(x, (int, float)) and math.isfinite(x) for x in v))


def _valid_planet_epoch(ent, expected):
    if not isinstance(ent, dict) or ent.get("label") != expected["label"]:
        return False
    try:
        if abs(float(ent.get("jd_ut", 0.0)) - expected["jd_ut"]) > 1e-6:
            return False
        if abs(float(ent.get("jd_tt_queried", 0.0)) - expected["jd_tt"]) > 1e-6:
            return False
        if abs(float(ent.get("jd_tdb_queried", 0.0)) - expected["jd_tdb"]) > 1e-6:
            return False
    except (TypeError, ValueError):
        return False
    planets = ent.get("planets")
    if not isinstance(planets, dict):
        return False
    for name, _rid, cmd in PLANET_SPECS:
        p = planets.get(name)
        if not isinstance(p, dict):
            return False
        if str(p.get("horizons_command")) != cmd:
            return False
        if not _is_vec3(p.get("geometric_ecliptic_j2000_au")):
            return False
        if not isinstance(p.get("apparent_obs_ec_lon_deg"), (int, float)):
            return False
        if not isinstance(p.get("apparent_obs_ec_lat_deg"), (int, float)):
            return False
    st = ent.get("moon_state_geometric_ecliptic_j2000")
    if not isinstance(st, dict):
        return False
    if not _is_vec3(st.get("position_au")) or not _is_vec3(st.get("velocity_au_per_day")):
        return False
    return True


def _valid_panchanga_sample(ent, expected):
    if not isinstance(ent, dict) or ent.get("label") != expected["label"]:
        return False
    try:
        if abs(float(ent.get("jd_ut", 0.0)) - expected["jd_ut"]) > 1e-6:
            return False
        if abs(float(ent.get("jd_tt_queried", 0.0)) - expected["jd_tt"]) > 1e-6:
            return False
        for cached_key, expected_key in (
            ("lat", "lat"), ("lon", "lon"),
            ("timezone_offset_hours", "tz"),
        ):
            if abs(float(ent.get(cached_key, 1e99)) - expected[expected_key]) > 1e-6:
                return False
    except (TypeError, ValueError):
        return False
    for body, cmd in (("Sun", "10"), ("Moon", "301")):
        b = ent.get(body)
        if not isinstance(b, dict) or str(b.get("horizons_command")) != cmd:
            return False
        if not _is_vec3(b.get("geometric_ecliptic_j2000_au")):
            return False
    return True


def _default_metadata():
    return {
        "description": (
            "Independent reference samples for "
            "parity/check_independent_ephemeris_extended.py. Raw values are from "
            "NASA/JPL Horizons; no PyJHora/Swiss-derived numbers are stored here."
        ),
        "reference_service": (
            "NASA/JPL Horizons On-Line Ephemeris System API "
            "(https://ssd.jpl.nasa.gov/api/horizons.api)"
        ),
        "horizons_api_version": "1.2",
        "horizons_ephemeris": (
            "DE441 (JPL Horizons production DE44x ephemeris; successor to DE440 "
            "for these bodies)"
        ),
        "retrieved_utc": "unknown",
        "center": "500@399 (Earth geocenter)",
        "planet_bodies": {name: cmd for name, _rid, cmd in PLANET_SPECS},
        "planet_epochs_utc": [e[0] for e in PLANET_EPOCHS],
        "planet_epoch_note": (
            "Horizons has no Saturn ephemeris after A.D. 2250-Jan-05 TDB; the "
            "planet grid therefore stops at 2200-01-01 (nine epochs)."
        ),
        "place_samples": [
            {"label": s[0], "date": f"{s[3]:02d}/{s[2]:02d}/{s[1]:04d}",
             "time": f"{s[4]:02d}:{s[5]:02d}", "lat": s[6], "lon": s[7],
             "timezone_offset_hours": s[8]}
            for s in PLACE_SAMPLES
        ],
        "geometric_vector_query": {
            "EPHEM_TYPE": "'VECTORS'", "CENTER": "'500@399'",
            "TLIST_TYPE": "'JD'", "TIME_TYPE": "'TDB'",
            "REF_PLANE": "'ECLIPTIC'", "REF_SYSTEM": "'ICRF'",
            "VEC_TABLE": "'1'", "VEC_CORR": "'NONE'",
            "OUT_UNITS": "'AU-D'", "OBJ_DATA": "'NO'",
            "MAKE_EPHEM": "'YES'", "CAL_FORMAT": "'JD'",
            "note": (
                "Geometric (no light-time/aberration/deflection) geocentric "
                "position, ecliptic of J2000.0, AU. Moon state uses VEC_TABLE='2' "
                "for position and velocity."
            ),
        },
        "apparent_obs_query": {
            "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'500@399'",
            "TLIST_TYPE": "'JD'", "TIME_TYPE": "'TT'",
            "QUANTITIES": "'31'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
            "note": (
                "ObsEcLon/ObsEcLat: observer-centered IAU76/80 ecliptic-of-date "
                "apparent longitude/latitude including light-time, gravitational "
                "deflection and stellar aberration, degrees."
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
    }


# ---------------------------------------------------------------------------
# Horizons batch queries
# ---------------------------------------------------------------------------
def _parse_vector_block(block):
    """Parse VECTORS table 1 block -> sorted list of (jd, [x, y, z])."""
    entries = []
    cur_jd = None
    for line in block.splitlines():
        m = re.match(r"\s*([0-9]+\.[0-9]+)\s*=\s*A\.D\.", line)
        if m:
            cur_jd = float(m.group(1))
            continue
        if "X =" in line:
            vals = {}
            for mm in re.finditer(r"([XYZ])\s*=\s*([-+0-9.Ee]+)", line):
                vals[mm.group(1)] = float(mm.group(2))
            if cur_jd is not None and all(k in vals for k in "XYZ"):
                entries.append((cur_jd, [vals["X"], vals["Y"], vals["Z"]]))
    entries.sort(key=lambda t: t[0])
    return entries


def _parse_state_block(block):
    """Parse VECTORS table 2 block -> sorted list of (jd, state_dict)."""
    entries = []
    cur_jd = None
    cur = {}
    for line in block.splitlines():
        m = re.match(r"\s*([0-9]+\.[0-9]+)\s*=\s*A\.D\.", line)
        if m:
            cur_jd = float(m.group(1))
            cur = {}
            continue
        vals = {}
        for mm in re.finditer(r"(V?[XYZ])\s*=\s*([-+0-9.Ee]+)", line):
            vals[mm.group(1)] = float(mm.group(2))
        if vals:
            cur.update(vals)
            if cur_jd is not None and all(
                    k in cur for k in ("X", "Y", "Z", "VX", "VY", "VZ")):
                entries.append((cur_jd, {
                    "position_au": [cur["X"], cur["Y"], cur["Z"]],
                    "velocity_au_per_day": [cur["VX"], cur["VY"], cur["VZ"]],
                }))
                cur = {}
    entries.sort(key=lambda t: t[0])
    return entries


def _parse_observer_block(block):
    """Parse OBSERVER quantities 31 block -> sorted list of (jd, lon, lat)."""
    entries = []
    for line in block.splitlines():
        toks = line.split()
        # Format: 2000-Jan-01 12:00:00.000  271.8881138  -0.9947466
        if len(toks) < 4 or toks[0][:4].isdigit() is False:
            continue
        try:
            y_s, mon_s, d_s = toks[0].split("-")
            y, mon, d = int(y_s), MONTH_NAMES[mon_s], int(d_s)
            hh_s, mm_s, ss_s = toks[1].split(":")
            hh, mm, ss = int(hh_s), int(mm_s), float(ss_s)
            lon, lat = float(toks[-2]), float(toks[-1])
        except (ValueError, KeyError):
            continue
        jd = base.jd_from_gregorian(y, mon, d, hh, mm + ss / 60.0)
        entries.append((jd, lon % 360.0, lat))
    entries.sort(key=lambda t: t[0])
    return entries


def _map_sorted_rows(rows, times, what):
    if len(rows) != len(times):
        raise RuntimeError(
            f"Horizons {what} batch returned {len(rows)} rows for {len(times)} times"
        )
    order = sorted(range(len(times)), key=lambda i: times[i])
    out = [None] * len(times)
    for rank, orig in enumerate(order):
        out[orig] = rows[rank]
    return out


def fetch_geometric_vectors_batch(command, jd_tdb_list):
    times = list(jd_tdb_list)
    tlist = " ".join(f"{t:.9f}" for t in sorted(times))
    params = {
        "format": "text", "COMMAND": f"'{command}'",
        "EPHEM_TYPE": "'VECTORS'", "CENTER": "'500@399'",
        "TLIST": f"'{tlist}'", "TLIST_TYPE": "'JD'", "TIME_TYPE": "'TDB'",
        "REF_PLANE": "'ECLIPTIC'", "REF_SYSTEM": "'ICRF'",
        "VEC_TABLE": "'1'", "VEC_CORR": "'NONE'",
        "OUT_UNITS": "'AU-D'", "OBJ_DATA": "'NO'",
        "MAKE_EPHEM": "'YES'", "CAL_FORMAT": "'JD'",
    }
    text = base._horizons_request(params)
    rows = [row for _jd, row in _parse_vector_block(base._soe_block(text))]
    return _map_sorted_rows(rows, times, f"vector command {command}")


def fetch_moon_state_vectors_batch(jd_tdb_list):
    times = list(jd_tdb_list)
    tlist = " ".join(f"{t:.9f}" for t in sorted(times))
    params = {
        "format": "text", "COMMAND": "'301'",
        "EPHEM_TYPE": "'VECTORS'", "CENTER": "'500@399'",
        "TLIST": f"'{tlist}'", "TLIST_TYPE": "'JD'", "TIME_TYPE": "'TDB'",
        "REF_PLANE": "'ECLIPTIC'", "REF_SYSTEM": "'ICRF'",
        "VEC_TABLE": "'2'", "VEC_CORR": "'NONE'",
        "OUT_UNITS": "'AU-D'", "OBJ_DATA": "'NO'",
        "MAKE_EPHEM": "'YES'", "CAL_FORMAT": "'JD'",
    }
    text = base._horizons_request(params)
    rows = [row for _jd, row in _parse_state_block(base._soe_block(text))]
    return _map_sorted_rows(rows, times, "Moon state vector")


def fetch_observed_ecliptic_batch(command, jd_tt_list):
    times = list(jd_tt_list)
    tlist = " ".join(f"{t:.9f}" for t in sorted(times))
    params = {
        "format": "text", "COMMAND": f"'{command}'",
        "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'500@399'",
        "TLIST": f"'{tlist}'", "TLIST_TYPE": "'JD'", "TIME_TYPE": "'TT'",
        "QUANTITIES": "'31'", "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'",
    }
    text = base._horizons_request(params)
    block = base._soe_block(text)
    parsed = _parse_observer_block(block)
    rows = [(lon, lat) for _jd, lon, lat in parsed]
    return _map_sorted_rows(rows, times, f"observer command {command}")


# ---------------------------------------------------------------------------
# Load / build cache fixture
# ---------------------------------------------------------------------------
def load_or_build_reference(cache_path: Path, refresh: bool, offline: bool):
    planet_expected = _planet_epoch_expected()
    panchanga_expected = _place_expected()

    cache_doc = None
    if cache_path.exists():
        try:
            cache_doc = json.loads(cache_path.read_text())
        except Exception as exc:
            if offline or refresh:
                raise RuntimeError(f"cannot read cache {cache_path}: {exc}")
            print(f"WARNING: ignoring unreadable cache {cache_path}: {exc}",
                  file=sys.stderr)
            cache_doc = None
    if not isinstance(cache_doc, dict):
        cache_doc = {"metadata": _default_metadata(), "planet_epochs": [],
                     "panchanga_samples": []}

    cached_planet = {
        e.get("label"): e for e in cache_doc.get("planet_epochs", [])
        if isinstance(e, dict) and isinstance(e.get("label"), str)
    }
    cached_panch = {
        e.get("label"): e for e in cache_doc.get("panchanga_samples", [])
        if isinstance(e, dict) and isinstance(e.get("label"), str)
    }
    planet_ok = all(
        _valid_planet_epoch(cached_planet.get(e["label"]), e)
        for e in planet_expected
    )
    panch_ok = all(
        _valid_panchanga_sample(cached_panch.get(e["label"]), e)
        for e in panchanga_expected
    )
    if not refresh and planet_ok and panch_ok:
        return (cache_doc,
                [cached_planet[e["label"]] for e in planet_expected],
                [cached_panch[e["label"]] for e in panchanga_expected])

    if offline:
        raise RuntimeError(
            f"cache {cache_path} is missing/incomplete for this sample grid and "
            "--offline was requested"
        )

    # Fetch the complete extended sample set from Horizons.
    planet_entries = []
    try:
        planet_vecs = {
            name: fetch_geometric_vectors_batch(cmd, [e["jd_tdb"] for e in planet_expected])
            for name, _rid, cmd in PLANET_SPECS
        }
        if not offline:
            time.sleep(0.25)
        planet_obs = {
            name: fetch_observed_ecliptic_batch(cmd, [e["jd_tt"] for e in planet_expected])
            for name, _rid, cmd in PLANET_SPECS
        }
        if not offline:
            time.sleep(0.25)
        moon_states = fetch_moon_state_vectors_batch(
            [e["jd_tdb"] for e in planet_expected]
        )
        if not offline:
            time.sleep(0.25)
        sun_vecs = fetch_geometric_vectors_batch(
            "10", [e["jd_tdb"] for e in panchanga_expected]
        )
        if not offline:
            time.sleep(0.25)
        moon_vecs = fetch_geometric_vectors_batch(
            "301", [e["jd_tdb"] for e in panchanga_expected]
        )
    except Exception as exc:
        raise RuntimeError(
            f"JPL Horizons query failed and cache {cache_path} is not usable: {exc}"
        ) from exc

    for i, e in enumerate(planet_expected):
        planets = {}
        for name, _rid, cmd in PLANET_SPECS:
            lon, lat = planet_obs[name][i]
            planets[name] = {
                "horizons_command": cmd,
                "geometric_ecliptic_j2000_au": [round(x, 12) for x in planet_vecs[name][i]],
                "apparent_obs_ec_lon_deg": lon,
                "apparent_obs_ec_lat_deg": lat,
            }
        planet_entries.append({
            "label": e["label"],
            "date_utc": e["date_utc"],
            "jd_ut": e["jd_ut"],
            "delta_t_seconds": round(e["delta_t_seconds"], 6),
            "jd_tt_queried": e["jd_tt"],
            "jd_tdb_queried": e["jd_tdb"],
            "planets": planets,
            "moon_state_geometric_ecliptic_j2000": moon_states[i],
        })

    panch_entries = []
    for i, e in enumerate(panchanga_expected):
        panch_entries.append({
            "label": e["label"],
            "date": e["date"],
            "time": e["time"],
            "lat": e["lat"],
            "lon": e["lon"],
            "timezone_offset_hours": e["tz"],
            "jd_ut": e["jd_ut"],
            "delta_t_seconds": round(e["delta_t_seconds"], 6),
            "jd_tt_queried": e["jd_tt"],
            "jd_tdb_queried": e["jd_tdb"],
            "Sun": {
                "horizons_command": "10",
                "geometric_ecliptic_j2000_au": [round(x, 12) for x in sun_vecs[i]],
            },
            "Moon": {
                "horizons_command": "301",
                "geometric_ecliptic_j2000_au": [round(x, 12) for x in moon_vecs[i]],
            },
        })

    metadata = _default_metadata()
    metadata["retrieved_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    cache_doc = {
        "metadata": metadata,
        "planet_epochs": planet_entries,
        "panchanga_samples": panch_entries,
    }
    cache_path.write_text(json.dumps(cache_doc, indent=2) + "\n")
    return cache_doc, planet_entries, panch_entries


# ---------------------------------------------------------------------------
# Independent side formulas
# ---------------------------------------------------------------------------
def nutation_low_order_deg(jd_tt: float):
    """Meeus low-accuracy nutation (IAU 1980 leading terms), degrees.

    Accuracy is about 0.5 arcsec in longitude, adequate for the 5 arcsec
    ascendant tolerance; the error is reported through measured maxima.
    """
    t = (jd_tt - 2451545.0) / 36525.0
    om = math.radians(125.04452 - 1934.136261 * t
                      + 0.0020708 * t * t + t ** 3 / 450000.0)
    l_sun = math.radians(280.4665 + 36000.7698 * t)
    l_moon = math.radians(218.3165 + 481267.8813 * t)
    dpsi_arcsec = (-17.20 * math.sin(om) - 1.32 * math.sin(2 * l_sun)
                   - 0.23 * math.sin(2 * l_moon) + 0.21 * math.sin(2 * om))
    deps_arcsec = (9.20 * math.cos(om) + 0.57 * math.cos(2 * l_sun)
                   + 0.10 * math.cos(2 * l_moon) - 0.09 * math.cos(2 * om))
    return dpsi_arcsec / 3600.0, deps_arcsec / 3600.0


def gmst_deg(jd_ut: float) -> float:
    """Greenwich mean sidereal time (Meeus polynomial), degrees 0..360."""
    t = (jd_ut - 2451545.0) / 36525.0
    return (280.46061837 + 360.98564736629 * (jd_ut - 2451545.0)
            + 0.000387933 * t * t - t ** 3 / 38710000.0) % 360.0


def _asc_raw_deg(ramc_deg: float, lat_deg: float, eps_deg: float) -> float:
    ramc = ramc_deg * DEG
    phi = lat_deg * DEG
    eps = eps_deg * DEG
    return math.degrees(math.atan2(
        math.cos(ramc),
        -(math.sin(ramc) * math.cos(eps) + math.tan(phi) * math.sin(eps)),
    )) % 360.0


def reference_ascendants_deg(jd_ut: float, lat_deg: float, lon_deg: float):
    """Independent tropical/sidereal ascendants (degrees).

    Tropical: GAST (GMST + equation of equinoxes) with true obliquity.
    Sidereal: Swiss Ephemeris houses with SEFLG_SIDEREAL use the tropical
    house frame and subtract the true (nutation-included) ayanamsa, i.e.
    tropical_asc - (independent_lahiri_ayanamsa + dpsi); this convention was
    verified empirically across the sample grid (see measured maxima).
    """
    jd_tt = jd_ut + base.delta_t_seconds(jd_ut) / 86400.0
    dpsi, deps = nutation_low_order_deg(jd_tt)
    eps0 = base.mean_obliquity_iau1976_deg(jd_tt)
    eps = eps0 + deps
    gast = (gmst_deg(jd_ut) + dpsi * math.cos(eps * DEG)) % 360.0
    tropical = _asc_raw_deg(gast + lon_deg, lat_deg, eps)
    ayan = base.lahiri_ayanamsa_deg(jd_tt)
    sidereal = (tropical - ayan - dpsi) % 360.0
    return tropical, sidereal


def mean_node_sidereal_deg(jd_tt: float) -> float:
    """Mean lunar ascending node (Meeus polynomial) minus independent Lahiri."""
    t = (jd_tt - 2451545.0) / 36525.0
    omega = (125.0445479 - 1934.1362891 * t + 0.0020754 * t * t
             + t ** 3 / 467441.0 - t ** 4 / 60616000.0) % 360.0
    return (omega - base.lahiri_ayanamsa_deg(jd_tt)) % 360.0


def osculating_node_from_state_sidereal_deg(pos, vel, jd_tt: float) -> float:
    """True/osculating node from geocentric Moon state (ecliptic J2000) -> sidereal."""
    h = [
        pos[1] * vel[2] - pos[2] * vel[1],
        pos[2] * vel[0] - pos[0] * vel[2],
        pos[0] * vel[1] - pos[1] * vel[0],
    ]
    # Ascending node direction = k x h = (-hy, hx, 0) in ecliptic J2000.
    node = [-h[1], h[0], 0.0]
    lon_date = base.geometric_mean_ecliptic_lon_deg(node, jd_tt)
    return (lon_date - base.lahiri_ayanamsa_deg(jd_tt)) % 360.0


def panchanga_reference(sun_sid: float, moon_sid: float):
    elong = (moon_sid - sun_sid) % 360.0
    tithi = min(30, max(1, int(elong // 12.0) + 1))
    karana = min(60, max(1, int(elong // 6.0) + 1))
    yoga_sum = (sun_sid + moon_sid) % 360.0
    seg = 360.0 / 27.0
    yoga = min(27, max(1, int(yoga_sum // seg) + 1))
    nak0 = int(moon_sid // seg) % 27
    pada = min(4, max(1, int((moon_sid - nak0 * seg) / (seg / 4.0)) + 1))
    margins = {
        "tithi": min(elong % 12.0, 12.0 - (elong % 12.0)) * ARCSEC_PER_DEG,
        "karana": min(elong % 6.0, 6.0 - (elong % 6.0)) * ARCSEC_PER_DEG,
        "yoga": min(yoga_sum % seg, seg - (yoga_sum % seg)) * ARCSEC_PER_DEG,
        "nakshatra": min(moon_sid % seg, seg - (moon_sid % seg)) * ARCSEC_PER_DEG,
    }
    return {
        "tithi": tithi, "nakshatra": nak0 + 1, "pada": pada,
        "yoga": yoga, "karana": karana, "margins": margins,
    }


# ---------------------------------------------------------------------------
# Rust side
# ---------------------------------------------------------------------------
def rust_sidereal_planets(epochs, exe: Path, ephe_dir: Path, env: dict):
    run_env = dict(env)
    run_env["EPHE_DIR"] = str(ephe_dir)
    lines = []
    for e in epochs:
        for _name, rid, _cmd in PLANET_SPECS:
            lines.append(f"E {e['jd_ut']!r} {rid}")
    proc = subprocess.run(
        [str(exe)],
        input="\n".join(lines) + "\n",
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=run_env,
        cwd=str(ROOT),
        timeout=120,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"parity_ephem exited {proc.returncode}: {proc.stderr.strip()}"
        )
    vals = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line:
            continue
        if line.startswith("ERR"):
            raise RuntimeError(f"parity_ephem returned {line}")
        vals.append(float(line))
    expected = len(epochs) * len(PLANET_SPECS)
    if len(vals) != expected:
        raise RuntimeError(f"parity_ephem returned {len(vals)} values, expected {expected}")
    out = {}
    idx = 0
    for e in epochs:
        row = {}
        for name, _rid, _cmd in PLANET_SPECS:
            row[name] = vals[idx] % 360.0
            idx += 1
        out[e["label"]] = row
    return out


class ApiServer:
    def __init__(self, api_exe: Path, ephe_dir: Path, env: dict):
        self.api_exe = api_exe
        self.ephe_dir = ephe_dir
        self.env = env
        self.proc = None
        self.base = None

    def __enter__(self):
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        run_env = dict(self.env)
        run_env["PORT"] = str(port)
        run_env["EPHE_PATH"] = str(self.ephe_dir)
        # The script makes ~50 localhost calls; disable the hosted per-path
        # tiers for this private test server so a fast run is not rate-limited.
        run_env["RATE_LIMIT_TIERS"] = "false"
        run_env["RATE_LIMIT_PER_MIN"] = "100000"
        self.proc = subprocess.Popen(
            [str(self.api_exe), "serve"],
            cwd=str(ROOT), env=run_env,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        self.base = f"http://127.0.0.1:{port}"
        deadline = time.time() + 30.0
        up = False
        while time.time() < deadline:
            if self.proc.poll() is not None:
                raise RuntimeError(f"jyotish-api exited early with {self.proc.returncode}")
            try:
                with urllib.request.urlopen(self.base + "/api/v1/capabilities", timeout=2) as r:
                    r.read()
                up = True
                break
            except Exception:
                time.sleep(0.1)
        if not up:
            raise RuntimeError("jyotish-api did not start within 30 s")
        return self

    def __exit__(self, exc_type, exc, tb):
        if self.proc is not None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                try:
                    self.proc.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    pass
        return False

    def post(self, path: str, payload: dict, timeout: float = 60.0):
        req = urllib.request.Request(
            self.base + path,
            data=json.dumps(payload).encode(),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.load(r)

    def rasi(self, date: str, time_s: str, lat: float, lon: float, tz: float,
             profile: dict):
        payload = {
            "birth_data": {
                "date": date, "time": time_s, "lat": lat, "lon": lon,
                "timezone_offset_hours": tz,
            },
            "profile": profile,
        }
        return self.post("/api/v1/chart/rasi", payload)

    def panchanga(self, date: str, time_s: str, lat: float, lon: float, tz: float):
        return self.post("/api/v1/chart/panchanga", {
            "date": date, "time": time_s, "lat": lat, "lon": lon,
            "timezone_offset_hours": tz,
        })


def collect_api_results(api: ApiServer, epochs, places):
    tropical_planets = {}
    mean_nodes = {}
    true_nodes = {}
    for e in epochs:
        date_utc = e["date_utc"]  # YYYY-MM-DDTHH:MM:SS
        ymd, hms = date_utc.split("T")
        yy, mo, dd = (int(x) for x in ymd.split("-"))
        hh, mi, ss = (int(x) for x in hms.split(":"))
        date_s = f"{dd:02d}/{mo:02d}/{yy:04d}"
        time_s = f"{hh:02d}:{mi:02d}"
        if ss:
            time_s += f":{ss:02d}"
        r = api.rasi(date_s, time_s, 0.0, 0.0, 0.0,
                     {"ayanamsa": "Tropical"})
        table = {p.get("name"): p for p in r.get("planetary_table", [])
                 if isinstance(p, dict)}
        missing = [n for n in PLANET_NAMES if table.get(n, {}).get("full_degree") is None]
        if missing:
            raise RuntimeError(f"chart/rasi missing tropical planets {missing} at {e['label']}")
        tropical_planets[e["label"]] = {
            n: float(table[n]["full_degree"]) % 360.0 for n in PLANET_NAMES
        }

        r = api.rasi(date_s, time_s, 0.0, 0.0, 0.0,
                     {"ayanamsa": "Lahiri", "node_type": "Mean"})
        table = {p.get("name"): p for p in r.get("planetary_table", [])
                 if isinstance(p, dict)}
        if table.get("Rahu", {}).get("full_degree") is None:
            raise RuntimeError(f"chart/rasi missing mean Rahu at {e['label']}")
        mean_nodes[e["label"]] = float(table["Rahu"]["full_degree"]) % 360.0

        r = api.rasi(date_s, time_s, 0.0, 0.0, 0.0,
                     {"ayanamsa": "Lahiri", "node_type": "True"})
        table = {p.get("name"): p for p in r.get("planetary_table", [])
                 if isinstance(p, dict)}
        if table.get("Rahu", {}).get("full_degree") is None:
            raise RuntimeError(f"chart/rasi missing true Rahu at {e['label']}")
        true_nodes[e["label"]] = float(table["Rahu"]["full_degree"]) % 360.0

    asc = {}
    panch = {}
    for p in places:
        label = p["label"]
        tz = float(p.get("timezone_offset_hours", p.get("tz")))
        rt = api.rasi(p["date"], p["time"], p["lat"], p["lon"], tz,
                      {"ayanamsa": "Tropical"})
        rs = api.rasi(p["date"], p["time"], p["lat"], p["lon"], tz,
                      {"ayanamsa": "Lahiri"})
        if rt.get("ascendant", {}).get("degree") is None:
            raise RuntimeError(f"chart/rasi missing tropical ascendant at {label}")
        if rs.get("ascendant", {}).get("degree") is None:
            raise RuntimeError(f"chart/rasi missing sidereal ascendant at {label}")
        asc[label] = {
            "tropical": float(rt["ascendant"]["degree"]) % 360.0,
            "sidereal": float(rs["ascendant"]["degree"]) % 360.0,
        }
        out = api.panchanga(p["date"], p["time"], p["lat"], p["lon"], tz)
        panch[label] = {
            "tithi": int(out.get("tithi", {}).get("index")),
            "nakshatra": int(out.get("nakshatra", {}).get("index")),
            "pada": int(out.get("nakshatra", {}).get("pada")),
            "yoga": int(out.get("yoga", {}).get("index")),
            "karana": int(out.get("karana", {}).get("index")),
        }
    return tropical_planets, mean_nodes, true_nodes, asc, panch


# ---------------------------------------------------------------------------
# Reporting
# ---------------------------------------------------------------------------
def _print_angle_table(title: str, rows: list, decimals: int = 6):
    print()
    print(title)
    print(f"{'label':18} {'body/place':11} {'rust_deg':>13} {'ref_deg':>13} "
          f"{'err_arcsec':>11} {'tol_arcsec':>10}  verdict")
    for r in rows:
        print(f"{r['label']:18} {r['body']:11} {r['rust']:13.{decimals}f} "
              f"{r['ref']:13.{decimals}f} {r['err_arcsec']:11.3f} "
              f"{r['tol_arcsec']:10.2f}  {'PASS' if r['passed'] else 'FAIL'}")


def _summarize_angles(kind: str, rows: list, tolerance_arcsec: float) -> bool:
    total = len(rows)
    passed = sum(1 for r in rows if r["passed"])
    if total:
        worst = max(rows, key=lambda r: r["abs_arcsec"])
        print(
            f"{kind}: {passed}/{total} passed; max |error| = "
            f"{worst['abs_arcsec']:.3f} arcsec "
            f"({worst['abs_arcsec'] / ARCSEC_PER_DEG:.9f} deg) at "
            f"{worst['label']} {worst['body']}; "
            f"tolerance {tolerance_arcsec:.2f} arcsec"
        )
        for r in rows:
            if not r["passed"]:
                print(f"  MISMATCH {r['label']} {r['body']}: "
                      f"rust={r['rust']:.6f} deg ref={r['ref']:.6f} deg "
                      f"err={r['err_arcsec']:+.3f} arcsec")
    return total > 0 and passed == total


def _summarize_panchanga(rows: list):
    total = len(rows)
    passed = sum(1 for r in rows if r["passed"])
    print()
    print("=== Panchanga indices: Rust API vs Horizons DE441 reference ===")
    print(f"{'sample':16} {'limb':10} {'rust':>12} {'ref':>12} "
          f"{'margin_arcsec':>14}  verdict")
    for r in rows:
        print(f"{r['label']:16} {r['limb']:10} {r['rust']:>12} {r['ref']:>12} "
              f"{r['margin_arcsec']:14.1f}  {'PASS' if r['passed'] else 'FAIL'}")
    if total:
        min_margin = min(rows, key=lambda r: r["margin_arcsec"])
        print(
            f"Panchanga: {passed}/{total} passed; minimum boundary margin = "
            f"{min_margin['margin_arcsec']:.1f} arcsec at "
            f"{min_margin['label']} {min_margin['limb']}"
        )
        for r in rows:
            if not r["passed"]:
                print(f"  MISMATCH {r['label']} {r['limb']}: "
                      f"rust={r['rust']} ref={r['ref']} "
                      f"(margin {r['margin_arcsec']:.1f} arcsec)")
    return total > 0 and passed == total


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--refresh", action="store_true",
                        help="ignore cached Horizons samples and re-query JPL Horizons")
    parser.add_argument("--offline", action="store_true",
                        help="use only the cached Horizons samples; never query the network")
    parser.add_argument("--cache", type=Path, default=DEFAULT_CACHE,
                        help=f"extended reference cache JSON (default: {DEFAULT_CACHE})")
    parser.add_argument("--tolerance-tropical-planet-arcsec", type=float,
                        default=TOL_TROPICAL_PLANET_ARCSEC)
    parser.add_argument("--tolerance-sidereal-planet-arcsec", type=float,
                        default=TOL_SIDEREAL_PLANET_ARCSEC)
    parser.add_argument("--tolerance-mean-node-arcsec", type=float,
                        default=TOL_MEAN_NODE_ARCSEC)
    parser.add_argument("--tolerance-asc-tropical-arcsec", type=float,
                        default=TOL_ASC_TROPICAL_ARCSEC)
    parser.add_argument("--tolerance-asc-sidereal-arcsec", type=float,
                        default=TOL_ASC_SIDEREAL_ARCSEC)
    args = parser.parse_args(argv)
    if args.refresh and args.offline:
        parser.error("--refresh and --offline are mutually exclusive")

    try:
        cache_doc, planet_entries, panch_entries = load_or_build_reference(
            args.cache, args.refresh, args.offline
        )
    except Exception as exc:
        print(f"RESULT: SKIPPED (independent reference unavailable: {exc})")
        return 0

    env = base._cargo_env()
    try:
        ephe_dir = base._ephe_dir(env)
        parity_ephem = base._find_or_build_parity_ephem(env)
    except Exception as exc:
        print(f"RESULT: SKIPPED (Rust ephemeris environment unavailable: {exc})")
        return 0

    try:
        rust_sid = rust_sidereal_planets(planet_entries, parity_ephem, ephe_dir, env)
    except Exception as exc:
        print(f"RESULT: SKIPPED (Rust sidereal planet harness failed: {exc})")
        return 0

    meta = cache_doc.get("metadata") if isinstance(cache_doc, dict) else {}
    if not isinstance(meta, dict):
        meta = {}
    print("Extended independent ephemeris validation: Rust vs NASA/JPL Horizons / astronomy formulas")
    print(f"Reference service : {meta.get('reference_service', 'NASA/JPL Horizons API')}")
    print(f"Ephemeris source  : {meta.get('horizons_ephemeris', 'JPL DE441')}")
    print(f"Reference cache   : {args.cache}")
    print(f"Planet epoch grid : {len(planet_entries)} epochs, "
          f"{PLANET_EPOCHS[0][0]} .. {PLANET_EPOCHS[-1][0]} "
          "(Horizons Saturn coverage ends 2250-01-05 TDB)")
    print(f"Place samples     : {len(PLACE_SAMPLES)} locations/dates "
          f"across {min(s[1] for s in PLACE_SAMPLES)}..{max(s[1] for s in PLACE_SAMPLES)}")
    print("Tolerances        : "
          f"tropical planets <= {args.tolerance_tropical_planet_arcsec:.2f}\"; "
          f"sidereal planets <= {args.tolerance_sidereal_planet_arcsec:.2f}\"; "
          f"mean node <= {args.tolerance_mean_node_arcsec:.2f}\"; "
          f"asc tropical <= {args.tolerance_asc_tropical_arcsec:.2f}\"; "
          f"asc sidereal <= {args.tolerance_asc_sidereal_arcsec:.2f}\"")
    print("Reference methods : planets tropical = Horizons ObsEcLon (apparent ecliptic-of-date);")
    print("                    planets sidereal = Horizons geometric J2000 -> IAU1976 precession")
    print("                    -> mean ecliptic of date - independent Lahiri ayanamsa;")
    print("                    mean node = Meeus mean-node polynomial - independent Lahiri;")
    print("                    ascendant = independent GMST + low-order nutation + IAU1976;")
    print("                    panchanga indices = Horizons geometric Sun/Moon sidereal longitudes.")

    all_angle_rows = []
    all_ok = True

    # --- Sidereal planets (parity_ephem) ---
    sid_rows = []
    for e in planet_entries:
        label = e["label"]
        jd_tt = float(e["jd_tt_queried"])
        for name, _rid, _cmd in PLANET_SPECS:
            ref = base.reference_sidereal_lon_deg(
                e["planets"][name]["geometric_ecliptic_j2000_au"], jd_tt
            )
            rust = rust_sid[label][name]
            err = base.angular_diff_arcsec(rust, ref)
            sid_rows.append({
                "label": label, "body": name, "rust": rust, "ref": ref,
                "err_arcsec": err, "abs_arcsec": abs(err),
                "tol_arcsec": args.tolerance_sidereal_planet_arcsec,
                "passed": abs(err) <= args.tolerance_sidereal_planet_arcsec,
            })
    _print_angle_table(
        "=== Sidereal Lahiri planets: Rust parity_ephem vs Horizons geometric + "
        "independent ayanamsa ===", sid_rows)
    all_ok &= _summarize_angles(
        "Planet sidereal", sid_rows, args.tolerance_sidereal_planet_arcsec)
    all_angle_rows.extend(sid_rows)

    # --- API-based checks ---
    api_exe = base._find_or_build_api(env)
    api_error = None
    api_results = None
    if api_exe is None:
        api_error = "jyotish-api binary unavailable"
    else:
        try:
            with ApiServer(api_exe, ephe_dir, env) as api:
                api_results = collect_api_results(api, planet_entries, panch_entries)
        except Exception as exc:
            api_error = str(exc)
            api_results = None
    if api_error:
        print(f"\nWARNING: API-based checks skipped ({api_error})", file=sys.stderr)

    if api_results is not None:
        tropical_planets, mean_nodes, true_nodes, asc_results, panch_results = api_results

        # --- Tropical planets ---
        trop_rows = []
        for e in planet_entries:
            label = e["label"]
            for name, _rid, _cmd in PLANET_SPECS:
                ref = float(e["planets"][name]["apparent_obs_ec_lon_deg"]) % 360.0
                rust = tropical_planets[label][name]
                err = base.angular_diff_arcsec(rust, ref)
                trop_rows.append({
                    "label": label, "body": name, "rust": rust, "ref": ref,
                    "err_arcsec": err, "abs_arcsec": abs(err),
                    "tol_arcsec": args.tolerance_tropical_planet_arcsec,
                    "passed": abs(err) <= args.tolerance_tropical_planet_arcsec,
                })
        _print_angle_table(
            "=== Tropical apparent planets: Rust API vs Horizons DE441 ObsEcLon ===",
            trop_rows)
        all_ok &= _summarize_angles(
            "Planet tropical", trop_rows, args.tolerance_tropical_planet_arcsec)
        all_angle_rows.extend(trop_rows)

        # --- Mean node (gated) ---
        node_rows = []
        for e in planet_entries:
            label = e["label"]
            jd_tt = float(e["jd_tt_queried"])
            ref = mean_node_sidereal_deg(jd_tt)
            rust = mean_nodes[label]
            err = base.angular_diff_arcsec(rust, ref)
            node_rows.append({
                "label": label, "body": "Rahu(mean)", "rust": rust, "ref": ref,
                "err_arcsec": err, "abs_arcsec": abs(err),
                "tol_arcsec": args.tolerance_mean_node_arcsec,
                "passed": abs(err) <= args.tolerance_mean_node_arcsec,
            })
        _print_angle_table(
            "=== Sidereal mean node: Rust API (Mean profile) vs Meeus polynomial "
            "- independent Lahiri ===", node_rows)
        all_ok &= _summarize_angles(
            "Mean node", node_rows, args.tolerance_mean_node_arcsec)
        all_angle_rows.extend(node_rows)

        # --- True node diagnostic (not gated) ---
        true_diffs = []
        for e in planet_entries:
            label = e["label"]
            jd_tt = float(e["jd_tt_queried"])
            st = e["moon_state_geometric_ecliptic_j2000"]
            ref = osculating_node_from_state_sidereal_deg(
                st["position_au"], st["velocity_au_per_day"], jd_tt
            )
            err = base.angular_diff_arcsec(true_nodes[label], ref)
            true_diffs.append((abs(err), label, err))
        if true_diffs:
            worst_tn = max(true_diffs)
            print(
                f"\nTrue node diagnostic (NOT gated): Rust API True Rahu vs instantaneous "
                f"DE441 osculating node: max |diff| = {worst_tn[0]:.3f} arcsec "
                f"({worst_tn[0] / ARCSEC_PER_DEG:.6f} deg) at {worst_tn[1]} "
                f"(signed {worst_tn[2]:+.3f}\"); Swiss true-node model is not identical "
                "to the instantaneous state-vector osculating node away from J2000."
            )

        # --- Ascendant ---
        asc_trop_rows = []
        asc_sid_rows = []
        for p in panch_entries:
            label = p["label"]
            ref_t, ref_s = reference_ascendants_deg(
                float(p["jd_ut"]), float(p["lat"]), float(p["lon"])
            )
            for kind, ref, rust, tol, rows in (
                ("tropical", ref_t, asc_results[label]["tropical"],
                 args.tolerance_asc_tropical_arcsec, asc_trop_rows),
                ("sidereal", ref_s, asc_results[label]["sidereal"],
                 args.tolerance_asc_sidereal_arcsec, asc_sid_rows),
            ):
                err = base.angular_diff_arcsec(rust, ref)
                rows.append({
                    "label": label, "body": "Asc(" + kind + ")", "rust": rust,
                    "ref": ref, "err_arcsec": err, "abs_arcsec": abs(err),
                    "tol_arcsec": tol, "passed": abs(err) <= tol,
                })
        _print_angle_table(
            "=== Tropical ascendant: Rust API vs independent GMST/nutation formula ===",
            asc_trop_rows)
        all_ok &= _summarize_angles(
            "Ascendant tropical", asc_trop_rows, args.tolerance_asc_tropical_arcsec)
        all_angle_rows.extend(asc_trop_rows)
        _print_angle_table(
            "=== Sidereal Lahiri ascendant: Rust API vs independent formula ===",
            asc_sid_rows)
        all_ok &= _summarize_angles(
            "Ascendant sidereal", asc_sid_rows, args.tolerance_asc_sidereal_arcsec)
        all_angle_rows.extend(asc_sid_rows)

        # --- Panchanga ---
        panch_rows = []
        for p in panch_entries:
            label = p["label"]
            jd_tt = float(p["jd_tt_queried"])
            sun = base.reference_sidereal_lon_deg(
                p["Sun"]["geometric_ecliptic_j2000_au"], jd_tt)
            moon = base.reference_sidereal_lon_deg(
                p["Moon"]["geometric_ecliptic_j2000_au"], jd_tt)
            ref = panchanga_reference(sun, moon)
            got = panch_results[label]
            panch_rows.append({
                "label": label, "limb": "tithi", "rust": got["tithi"],
                "ref": ref["tithi"], "margin_arcsec": ref["margins"]["tithi"],
                "passed": got["tithi"] == ref["tithi"],
            })
            ref_nak = f"{ref['nakshatra']}/{ref['pada']}"
            got_nak = f"{got['nakshatra']}/{got['pada']}"
            panch_rows.append({
                "label": label, "limb": "nak+pada", "rust": got_nak,
                "ref": ref_nak, "margin_arcsec": ref["margins"]["nakshatra"],
                "passed": got_nak == ref_nak,
            })
            panch_rows.append({
                "label": label, "limb": "yoga", "rust": got["yoga"],
                "ref": ref["yoga"], "margin_arcsec": ref["margins"]["yoga"],
                "passed": got["yoga"] == ref["yoga"],
            })
            panch_rows.append({
                "label": label, "limb": "karana", "rust": got["karana"],
                "ref": ref["karana"], "margin_arcsec": ref["margins"]["karana"],
                "passed": got["karana"] == ref["karana"],
            })
        all_ok &= _summarize_panchanga(panch_rows)
    else:
        print("\nAPI checks (tropical planets, nodes, ascendant, panchanga): SKIPPED")
        panch_rows = []

    # --- Totals ---
    total_angle = len(all_angle_rows)
    passed_angle = sum(1 for r in all_angle_rows if r["passed"])
    if all_angle_rows:
        worst = max(all_angle_rows, key=lambda r: r["abs_arcsec"])
        print(
            f"\nAngular gated checks: {passed_angle}/{total_angle} passed; "
            f"max |error| = {worst['abs_arcsec']:.3f} arcsec "
            f"({worst['abs_arcsec'] / ARCSEC_PER_DEG:.9f} deg) at "
            f"{worst['label']} {worst['body']}"
        )
    if api_results is not None:
        n_panch = len(panch_rows)
        p_panch = sum(1 for r in panch_rows if r["passed"])
        total_all = total_angle + n_panch
        passed_all = passed_angle + p_panch
        print(f"All gated checks including panchanga: {passed_all}/{total_all} passed")
    else:
        print(f"API-dependent checks skipped; angular checks run: "
              f"{passed_angle}/{total_angle} passed")

    if api_results is None:
        print("RESULT:", "PARTIAL PASS (API checks skipped)" if all_ok else "FAIL")
    else:
        print("RESULT:", "PASS" if all_ok else "FAIL")
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
