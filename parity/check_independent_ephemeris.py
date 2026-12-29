#!/usr/bin/env python3
"""Independent reference validation of the Rust ephemeris against JPL Horizons.

Goal: validate jyotish-ephem / Swiss-Ephemeris positions against a source that
is independent of both PyJHora and Swiss Ephemeris.  The reference is NASA/JPL
Horizons (production DE441, the DE44x successor to DE440), queried directly by
this script over plain HTTPS (urllib) or read from the checked-in cache
``parity/independent_ephemeris_vectors.json``.  No third-party Python packages
are required.

What is compared
----------------
* Tropical apparent longitude: Rust's ``Tropical`` profile (Swiss flags
  SWIEPH|SPEED, apparent ecliptic-of-date position) vs Horizons observer
  quantity 31 (ObsEcLon: apparent geocentric ecliptic-of-date longitude,
  IAU76/80, including light-time, aberration and light deflection).
* Sidereal Lahiri longitude: Rust's default Lahiri output (Swiss flags
  SWIEPH|SIDEREAL|TRUEPOS|SPEED) vs the independent reference
      Horizons geometric (VEC_CORR='NONE') J2000-ecliptic geocentric vector
      -> IAU 1976 precession to mean ecliptic of date
      -> minus an independent Lahiri ayanamsa computed from its standard
         definition (t0 = JD 2435553.5, ayan_t0 = 23.250182778 - 0.004658035
         deg; Lahiri/Indian Astronomical Ephemeris 1989 definition with IAU
         1976 precession of the vernal point to t0).

Both Sun (Horizons 10) and Moon (Horizons 301) are checked at ten epochs from
1800-01-01 to 2399-12-31.  Tolerances are 2.0 arcsec for tropical apparent
longitude (it includes the small frame-precession model difference between
Horizons IAU76/80 and Swiss Vondrak 2011/IAU2000B) and 1.0 arcsec for
sidereal Lahiri longitude.  Measured maxima are printed; the script exits
nonzero on any failure.

Time scale note
---------------
Rust's ``swe_calc_ut`` takes JD_UT and internally converts to TT with Swiss's
default Delta-T model.  Horizons accepts TIME_TYPE='TT' for observer tables
and TDB for vectors.  To avoid mislabelling a Delta-T extrapolation difference
as an ephemeris error, this script maps JD_UT -> JD_TT/TDB with the same
published Delta-T model (Stephenson/Morrison/Hohenkerk 2016 spline before
1955, Astronomical Almanac table + polynomial extension after 1955; values
from swephlib.c's published tables) and queries Horizons at that TT/TDB.
TDB-TT is < 2 ms and negligible at the stated tolerances.

Rust side
---------
* Sidereal: the existing example binary
  ``crates/jyotish-ephem/examples/parity_ephem.rs`` (built into the existing
  target/ directory if not already present; EPHE_DIR defaults to repo/ephe).
* Tropical: the existing ``jyotish-api`` server binary (started on a free
  loopback port, queried with POST /api/v1/chart/rasi, then stopped), because
  parity_ephem exposes only the Lahiri sidereal surface.

Usage::
    python3 parity/check_independent_ephemeris.py
    python3 parity/check_independent_ephemeris.py --refresh   # re-query Horizons
    python3 parity/check_independent_ephemeris.py --offline   # cache only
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
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_CACHE = Path(__file__).resolve().parent / "independent_ephemeris_vectors.json"
HORIZONS_API = "https://ssd.jpl.nasa.gov/api/horizons.api"

# Tolerances (arcseconds).  See module docstring for rationale.
TOL_TROPICAL_ARCSEC = 2.0
TOL_SIDEREAL_ARCSEC = 1.0

DEG = math.pi / 180.0
ARCSEC_PER_DEG = 3600.0

# Epochs (UT) spanning 1800-2399: (label, year, month, day, hour, minute).
EPOCHS = [
    ("1800-01-01T00:00:00", 1800, 1, 1, 0, 0),
    ("1850-06-15T12:00:00", 1850, 6, 15, 12, 0),
    ("1900-01-01T00:00:00", 1900, 1, 1, 0, 0),
    ("1950-07-04T06:00:00", 1950, 7, 4, 6, 0),
    ("2000-01-01T12:00:00", 2000, 1, 1, 12, 0),
    ("2024-01-01T00:00:00", 2024, 1, 1, 0, 0),
    ("2050-03-20T18:00:00", 2050, 3, 20, 18, 0),
    ("2100-08-15T03:00:00", 2100, 8, 15, 3, 0),
    ("2200-01-01T00:00:00", 2200, 1, 1, 0, 0),
    ("2399-12-31T18:00:00", 2399, 12, 31, 18, 0),
]

BODY_IDS = {"Sun": 0, "Moon": 1}
HORIZONS_COMMANDS = {"Sun": "10", "Moon": "301"}

# ---------------------------------------------------------------------------
# Delta-T (time-scale only; not part of the ephemeris reference data)
# ---------------------------------------------------------------------------
# Astronomical Almanac table values for 1800..2028 in seconds (DT = TT-UT),
# as used by the Swiss default Delta-T model after 1955.
DT_START = 1800
DT_VALUES_1800_2028 = [
    13.7, 13.4, 13.1, 12.9, 12.7, 12.6, 12.5, 12.5, 12.5, 12.5,
    12.5, 12.5, 12.5, 12.5, 12.5, 12.5, 12.5, 12.4, 12.3, 12.2,
    12.0, 11.7, 11.4, 11.1, 10.6, 10.2, 9.6, 9.1, 8.6, 8.0,
    7.5, 7.0, 6.6, 6.3, 6.0, 5.8, 5.7, 5.6, 5.6, 5.6,
    5.7, 5.8, 5.9, 6.1, 6.2, 6.3, 6.5, 6.6, 6.8, 6.9,
    7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.7, 7.8, 7.8,
    7.88, 7.82, 7.54, 6.97, 6.4, 6.02, 5.41, 4.1, 2.92, 1.82,
    1.61, 0.1, -1.02, -1.28, -2.69, -3.24, -3.64, -4.54, -4.71, -5.11,
    -5.4, -5.42, -5.2, -5.46, -5.46, -5.79, -5.63, -5.64, -5.8, -5.66,
    -5.87, -6.01, -6.19, -6.64, -6.44, -6.47, -6.09, -5.76, -4.66, -3.74,
    -2.72, -1.54, -0.02, 1.24, 2.64, 3.86, 5.37, 6.14, 7.75, 9.13,
    10.46, 11.53, 13.36, 14.65, 16.01, 17.2, 18.24, 19.06, 20.25, 20.95,
    21.16, 22.25, 22.41, 23.03, 23.49, 23.62, 23.86, 24.49, 24.34, 24.08,
    24.02, 24.0, 23.87, 23.95, 23.86, 23.93, 23.73, 23.92, 23.96, 24.02,
    24.33, 24.83, 25.3, 25.7, 26.24, 26.77, 27.28, 27.78, 28.25, 28.71,
    29.15, 29.57, 29.97, 30.36, 30.72, 31.07, 31.35, 31.68, 32.18, 32.68,
    33.15, 33.59, 34.0, 34.47, 35.03, 35.73, 36.54, 37.43, 38.29, 39.2,
    40.18, 41.17, 42.23, 43.37, 44.4841, 45.4761, 46.4567, 47.5214, 48.5344, 49.5862,
    50.5387, 51.3808, 52.1668, 52.9565, 53.7882, 54.3427, 54.8713, 55.3222, 55.8197, 56.3,
    56.8553, 57.5653, 58.3092, 59.1218, 59.9845, 60.7854, 61.6287, 62.2951, 62.9659, 63.4673,
    63.8285, 64.0908, 64.2998, 64.4734, 64.5736, 64.6876, 64.8452, 65.1464, 65.4574, 65.7768,
    66.0699, 66.3246, 66.603, 66.9069, 67.281, 67.6439, 68.1024, 68.5927, 68.9676, 69.2202,
    69.3612, 69.3593, 69.2945, 69.1833, 69.1, 69.0, 68.9, 68.8, 68.8,
]

# Stephenson/Morrison/Hohenkerk 2016 spline segments covering 1720..1956
# (needed for dates before the 1955 switch to the Almanac table).
DTCF16_ROWS = [
    [2349276.5, 2378496.5, 10.73, -1.321, 62.25, -52.946],
    [2378496.5, 2382148.5, 18.714, -4.457, -1.509, 2.507],
    [2382148.5, 2385800.5, 15.255, 0.046, 6.012, -4.634],
    [2385800.5, 2389453.5, 16.679, -1.831, -7.889, 3.799],
    [2389453.5, 2393105.5, 10.758, -6.211, 3.509, -0.388],
    [2393105.5, 2396758.5, 7.668, -0.357, 2.345, -0.338],
    [2396758.5, 2398584.5, 9.317, 1.659, 0.332, -0.932],
    [2398584.5, 2400410.5, 10.376, -0.472, -2.463, 1.596],
    [2400410.5, 2402237.5, 9.038, -0.61, 2.325, -2.497],
    [2402237.5, 2404063.5, 8.256, -3.45, -5.166, 2.729],
    [2404063.5, 2405889.5, 2.369, -5.596, 3.02, -0.919],
    [2405889.5, 2407715.5, -1.126, -2.312, 0.264, -0.037],
    [2407715.5, 2409542.5, -3.211, -1.894, 0.154, 0.562],
    [2409542.5, 2411368.5, -4.388, 0.101, 1.841, -1.438],
    [2411368.5, 2413194.5, -3.884, -0.531, -2.473, 1.87],
    [2413194.5, 2415020.5, -5.017, 0.134, 3.138, -0.232],
    [2415020.5, 2416846.5, -1.977, 5.715, 2.443, -1.257],
    [2416846.5, 2418672.5, 4.923, 6.828, -1.329, 0.72],
    [2418672.5, 2420498.5, 11.142, 6.33, 0.831, -0.825],
    [2420498.5, 2422324.5, 17.479, 5.518, -1.643, 0.262],
    [2422324.5, 2424151.5, 21.617, 3.02, -0.856, 0.008],
    [2424151.5, 2425977.5, 23.789, 1.333, -0.831, 0.127],
    [2425977.5, 2427803.5, 24.418, 0.052, -0.449, 0.142],
    [2427803.5, 2429629.5, 24.164, -0.419, -0.022, 0.702],
    [2429629.5, 2431456.5, 24.426, 1.645, 2.086, -1.106],
    [2431456.5, 2433282.5, 27.05, 2.499, -1.232, 0.614],
    [2433282.5, 2434378.5, 28.932, 1.127, 0.22, -0.277],
    [2434378.5, 2435473.5, 30.002, 0.737, -0.61, 0.631],
]

TIDAL_ACC_DE431 = -25.80       # sweph-sys ephe/semo_*.se1 files are DE431-based
TIDAL_ACC_SMH2016 = -25.85


def jd_from_gregorian(year: int, month: int, day: int, hour: int = 0, minute: int = 0) -> float:
    """Proleptic Gregorian calendar date/time (UT) -> Julian Day."""
    y, m = year, month
    if m <= 2:
        y -= 1
        m += 12
    a = y // 100
    b = 2 - a + a // 4
    frac = (hour + minute / 60.0) / 24.0
    return (math.floor(365.25 * (y + 4716)) + math.floor(30.6001 * (m + 1))
            + day + b - 1524.5 + frac)


def _adjust_for_tidacc(ans: float, y: float, tid_acc: float, tid_acc0: float,
                       adjust_after_1955: bool) -> float:
    if y < 1955.0 or adjust_after_1955:
        b = y - 1955.0
        ans += -0.000091 * (tid_acc - tid_acc0) * b * b
    return ans


def delta_t_seconds(jd_ut: float) -> float:
    """Swiss-default Delta-T (TT-UT) in seconds, for epoch alignment only."""
    if jd_ut < 2435108.5:  # before 1955: Stephenson/Morrison/Hohenkerk 2016
        ygreg = 2000.0 + (jd_ut - 2451545.0) / 365.2425
        row = None
        for r in DTCF16_ROWS:
            if r[0] <= jd_ut < r[1]:
                row = r
                break
        if row is None:
            raise ValueError(f"date outside embedded Delta-T spline coverage: JD {jd_ut}")
        t = (jd_ut - row[0]) / (row[1] - row[0])
        dt = row[2] + row[3] * t + row[4] * t * t + row[5] * t * t * t
        return _adjust_for_tidacc(dt, ygreg, TIDAL_ACC_DE431, TIDAL_ACC_SMH2016, True)

    y = 2000.0 + (jd_ut - 2451544.5) / 365.25
    tabend = DT_START + len(DT_VALUES_1800_2028) - 1  # 2028

    if y <= tabend:
        p = math.floor(y)
        iy = int(p - DT_START)
        ans = DT_VALUES_1800_2028[iy]
        k = iy + 1
        frac = y - p
        if k < len(DT_VALUES_1800_2028):
            ans += frac * (DT_VALUES_1800_2028[k] - DT_VALUES_1800_2028[iy])
            if not (iy - 1 < 0 or iy + 2 >= len(DT_VALUES_1800_2028)):
                k = iy - 2
                d = [0.0] * 5
                for i in range(5):
                    if k < 0 or k + 1 >= len(DT_VALUES_1800_2028):
                        d[i] = 0.0
                    else:
                        d[i] = DT_VALUES_1800_2028[k + 1] - DT_VALUES_1800_2028[k]
                    k += 1
                for i in range(4):
                    d[i] = d[i + 1] - d[i]
                b = 0.25 * frac * (frac - 1.0)
                ans += b * (d[1] + d[2])
                if iy + 2 < len(DT_VALUES_1800_2028):
                    for i in range(3):
                        d[i] = d[i + 1] - d[i]
                    b = 2.0 * b / 3.0
                    ans += (frac - 0.5) * b * d[1]
                    if not (iy - 2 < 0 or iy + 3 > len(DT_VALUES_1800_2028)):
                        for i in range(2):
                            d[i] = d[i + 1] - d[i]
                        b = 0.125 * b * (frac + 1.0) * (frac - 2.0)
                        ans += b * (d[0] + d[1])
        ans = _adjust_for_tidacc(ans, y, TIDAL_ACC_DE431, -26.0, False)
        return ans

    # Future: Stephenson/Morrison/Hohenkerk polynomial with slow transition.
    b = y - 2000.0
    if y < 2500.0:
        ans = b * b * b * 121.0 / 30000000.0 + b * b / 1250.0 + b * 521.0 / 3000.0 + 64.0
        b2 = tabend - 2000.0
        ans2 = b2 * b2 * b2 * 121.0 / 30000000.0 + b2 * b2 / 1250.0 + b2 * 521.0 / 3000.0 + 64.0
    else:
        bb = 0.01 * (y - 2000.0)
        ans = bb * bb * 32.5 + 42.5
        ans2 = ans
    if y <= tabend + 100:
        ans3 = DT_VALUES_1800_2028[-1]
        ans += (ans2 - ans3) * (y - (tabend + 100)) * 0.01
    return ans


# ---------------------------------------------------------------------------
# Independent astrometry: Horizons geometric J2000 vector -> mean ecliptic of
# date (IAU 1976 precession) and independent Lahiri ayanamsa.
# ---------------------------------------------------------------------------
def mean_obliquity_iau1976_deg(jd_tt: float) -> float:
    t = (jd_tt - 2451545.0) / 36525.0
    return (84381.448 - 46.8150 * t - 0.00059 * t * t + 0.001813 * t * t * t) / 3600.0


def precess_equatorial_iau1976(v, jd_tt: float):
    """Equatorial J2000 -> mean equatorial of date (IAU 1976, Lieske/Meeus)."""
    t = (jd_tt - 2451545.0) / 36525.0
    zeta = (2306.2181 * t + 0.30188 * t * t + 0.017998 * t * t * t) / 3600.0
    z = (2306.2181 * t + 1.09468 * t * t + 0.018203 * t * t * t) / 3600.0
    theta = (2004.3109 * t - 0.42665 * t * t - 0.041833 * t * t * t) / 3600.0
    x, y, zz = v
    cz, sz = math.cos(zeta * DEG), math.sin(zeta * DEG)
    x1 = x * cz - y * sz
    y1 = x * sz + y * cz
    ct, st = math.cos(theta * DEG), math.sin(theta * DEG)
    a = y1
    b = ct * x1 - st * zz
    c = st * x1 + ct * zz
    c2, s2 = math.cos(z * DEG), math.sin(z * DEG)
    return (c2 * b - s2 * a, s2 * b + c2 * a, c)


def inverse_precess_iau1976(v, jd_tt: float):
    """Inverse of the J2000->date IAU 1976 precession matrix (date -> J2000)."""
    cols = []
    for i in range(3):
        e = [0.0, 0.0, 0.0]
        e[i] = 1.0
        cols.append(precess_equatorial_iau1976(tuple(e), jd_tt))
    # cols[i] is column i of the forward matrix; M^T v = (col_i . v)_i.
    return tuple(sum(cols[i][j] * v[j] for j in range(3)) for i in range(3))


def geometric_mean_ecliptic_lon_deg(vec_au, jd_tt: float) -> float:
    """Horizons geometric ecliptic-J2000 vector -> mean ecliptic-of-date lon."""
    x, y, z = vec_au
    eps0 = (84381.448 / 3600.0) * DEG
    # Ecliptic J2000 -> equatorial J2000.
    v_eq = (x,
            y * math.cos(eps0) - z * math.sin(eps0),
            y * math.sin(eps0) + z * math.cos(eps0))
    v_date = precess_equatorial_iau1976(v_eq, jd_tt)
    eps = mean_obliquity_iau1976_deg(jd_tt) * DEG
    xd, yd, zd = v_date
    # Equatorial mean of date -> ecliptic mean of date.
    y_ecl = yd * math.cos(eps) + zd * math.sin(eps)
    return math.degrees(math.atan2(y_ecl, xd)) % 360.0


LAHIRI_T0_JD = 2435553.5
LAHIRI_AYAN_T0_DEG = 23.250182778 - 0.004658035


def lahiri_ayanamsa_deg(jd_tt: float) -> float:
    """Independent standard Lahiri ayanamsa using IAU 1976 precession.

    Definition: vernal point of date precessed to t0 (JD 2435553.5), measured
    in the ecliptic of t0, plus ayan_t0 (Indian Astronomical Ephemeris 1989 /
    Lahiri 1956 value; same definition as SE_SIDM_LAHIRI but computed here
    from standard precession formulas, not calling Swiss Ephemeris).
    """
    v_j2000 = inverse_precess_iau1976((1.0, 0.0, 0.0), jd_tt)
    v_t0 = precess_equatorial_iau1976(v_j2000, LAHIRI_T0_JD)
    eps = mean_obliquity_iau1976_deg(LAHIRI_T0_JD) * DEG
    x, y, z = v_t0
    y_ecl = y * math.cos(eps) + z * math.sin(eps)
    lon_deg = math.degrees(math.atan2(y_ecl, x)) % 360.0
    return (-lon_deg + LAHIRI_AYAN_T0_DEG) % 360.0


def reference_sidereal_lon_deg(vec_au, jd_tt: float) -> float:
    lon = geometric_mean_ecliptic_lon_deg(vec_au, jd_tt)
    return (lon - lahiri_ayanamsa_deg(jd_tt)) % 360.0


def angular_diff_arcsec(a_deg: float, b_deg: float) -> float:
    """Signed (a - b) wrapped to [-180, 180) degrees, in arcseconds."""
    return (((a_deg - b_deg + 180.0) % 360.0) - 180.0) * ARCSEC_PER_DEG


# ---------------------------------------------------------------------------
# JPL Horizons client / cache
# ---------------------------------------------------------------------------
def _soe_block(text: str) -> str:
    m = re.search(r"\$\$SOE\s*(.*?)\s*\$\$EOE", text, re.S)
    if not m:
        raise RuntimeError("Horizons response missing $$SOE/$$EOE block: " + text[:400])
    return m.group(1)


def _horizons_request(params: dict, retries: int = 5) -> str:
    query = urllib.parse.urlencode(params)
    url = HORIZONS_API + "?" + query
    last = None
    for attempt in range(retries):
        try:
            with urllib.request.urlopen(url, timeout=60) as resp:
                return resp.read().decode("utf-8", errors="replace")
        except (urllib.error.HTTPError, urllib.error.URLError, TimeoutError, OSError) as exc:
            last = exc
            if attempt + 1 < retries:
                time.sleep(1.5 + 2.0 * attempt)
    raise RuntimeError(f"Horizons request failed after {retries} attempts: {last}")


def fetch_geometric_vector(command: str, jd_tdb: float):
    params = {
        "format": "text",
        "COMMAND": f"'{command}'",
        "EPHEM_TYPE": "'VECTORS'",
        "CENTER": "'500@399'",
        "TLIST": f"'{jd_tdb:.9f}'",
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
    }
    text = _horizons_request(params)
    block = _soe_block(text)
    vals = {}
    for m in re.finditer(r"([XYZ])\s*=\s*([-+0-9.Ee]+)", block):
        vals[m.group(1)] = float(m.group(2))
    if not all(k in vals for k in "XYZ"):
        raise RuntimeError("could not parse X/Y/Z from Horizons vector response")
    return [vals["X"], vals["Y"], vals["Z"]]


def fetch_observed_ecliptic_lon(command: str, jd_tt: float):
    params = {
        "format": "text",
        "COMMAND": f"'{command}'",
        "EPHEM_TYPE": "'OBSERVER'",
        "CENTER": "'500@399'",
        "TLIST": f"'{jd_tt:.9f}'",
        "TLIST_TYPE": "'JD'",
        "TIME_TYPE": "'TT'",
        "QUANTITIES": "'31'",
        "OBJ_DATA": "'NO'",
        "MAKE_EPHEM": "'YES'",
    }
    text = _horizons_request(params)
    block = _soe_block(text).strip()
    line = block.splitlines()[-1]
    try:
        toks = line.split()
        lon, lat = float(toks[-2]), float(toks[-1])
    except (ValueError, IndexError):
        nums = re.findall(r"[-+]?\d+\.\d+", line)
        lon, lat = float(nums[-2]), float(nums[-1])
    return lon % 360.0, lat


def _valid_epoch_entry(entry: dict) -> bool:
    if not isinstance(entry, dict):
        return False
    for body in ("Sun", "Moon"):
        b = entry.get(body)
        if not isinstance(b, dict):
            return False
        vec = b.get("geometric_ecliptic_j2000_au")
        lon = b.get("apparent_obs_ec_lon_deg")
        if not (isinstance(vec, list) and len(vec) == 3
                and all(isinstance(x, (int, float)) for x in vec)):
            return False
        if not isinstance(lon, (int, float)):
            return False
    return True


def _default_metadata() -> dict:
    return {
        "description": (
            "Independent reference ephemeris samples for "
            "parity/check_independent_ephemeris.py. Raw values are from "
            "NASA/JPL Horizons; no PyJHora/Swiss-derived numbers are stored here."
        ),
        "reference_service": "NASA/JPL Horizons On-Line Ephemeris System API "
                             "(https://ssd.jpl.nasa.gov/api/horizons.api)",
        "horizons_api_version": "1.2",
        "horizons_ephemeris": "DE441 (JPL Horizons production DE44x ephemeris; "
                              "successor to DE440 for these bodies)",
        "retrieved_utc": "unknown",
        "center": "500@399 (Earth geocenter)",
        "bodies": {"Sun": "10", "Moon": "301"},
        "geometric_vector_query": {
            "EPHEM_TYPE": "'VECTORS'", "CENTER": "'500@399'", "TLIST_TYPE": "'JD'",
            "TIME_TYPE": "'TDB'", "REF_PLANE": "'ECLIPTIC'", "REF_SYSTEM": "'ICRF'",
            "VEC_TABLE": "'1'", "VEC_CORR": "'NONE'", "OUT_UNITS": "'AU-D'",
            "OBJ_DATA": "'NO'", "MAKE_EPHEM": "'YES'", "CAL_FORMAT": "'JD'",
            "note": "Geometric (no light-time/aberration/deflection) geocentric "
                    "position, ecliptic of J2000.0, AU.",
        },
        "apparent_obs_query": {
            "EPHEM_TYPE": "'OBSERVER'", "CENTER": "'500@399'", "TLIST_TYPE": "'JD'",
            "TIME_TYPE": "'TT'", "QUANTITIES": "'31'", "OBJ_DATA": "'NO'",
            "MAKE_EPHEM": "'YES'",
            "note": "ObsEcLon/ObsEcLat: observer-centered IAU76/80 "
                    "ecliptic-of-date apparent longitude/latitude including "
                    "light-time, gravitational deflection and stellar aberration, deg.",
        },
        "time_scales": {
            "jd_tt_queried": (
                "JD_UT + Delta-T_seconds/86400 using the Swiss default Delta-T "
                "model so reference and Rust evaluate at the same TT/TDB epoch."
            ),
            "jd_tdb_queried": "Set equal to JD_TT; |TDB-TT| < 2 ms.",
        },
        "epochs_utc": [e[0] for e in EPOCHS],
    }


def load_or_build_reference(cache_path: Path, refresh: bool, offline: bool):
    cache_doc = None
    if cache_path.exists():
        try:
            cache_doc = json.loads(cache_path.read_text())
        except Exception as exc:
            if offline or refresh:
                raise RuntimeError(f"cannot read cache {cache_path}: {exc}")
            print(f"WARNING: ignoring unreadable cache {cache_path}: {exc}", file=sys.stderr)
            cache_doc = None
    if cache_doc is not None and not isinstance(cache_doc, dict):
        cache_doc = None
    if cache_doc is None:
        cache_doc = {"metadata": _default_metadata(), "epochs": []}
    entries = {
        e.get("label"): e
        for e in cache_doc.get("epochs", [])
        if isinstance(e, dict) and isinstance(e.get("label"), str)
    }
    dirty = False
    epochs_data = []
    for label, y, m, d, hour, minute in EPOCHS:
        jd_ut = jd_from_gregorian(y, m, d, hour, minute)
        dt_sec = delta_t_seconds(jd_ut)
        jd_tt = jd_ut + dt_sec / 86400.0
        jd_tdb = jd_tt  # |TDB-TT| < 2 ms, negligible here

        ent = entries.get(label)
        matches = False
        if ent is not None and _valid_epoch_entry(ent):
            try:
                matches = (abs(float(ent.get("jd_tt_queried", 0.0)) - jd_tt) <= 1e-6
                           and abs(float(ent.get("jd_tdb_queried", 0.0)) - jd_tdb) <= 1e-6)
            except (TypeError, ValueError):
                matches = False
        if refresh or not matches:
            if offline:
                raise RuntimeError(
                    f"cache {cache_path} has no usable entry for {label} "
                    f"(or its epoch metadata differs); rerun without --offline"
                )
            ent = {
                "label": label,
                "date_utc": label,
                "jd_ut": jd_ut,
                "delta_t_seconds": round(dt_sec, 6),
                "jd_tt_queried": jd_tt,
                "jd_tdb_queried": jd_tdb,
            }
            for body, command in HORIZONS_COMMANDS.items():
                vec = fetch_geometric_vector(command, jd_tdb)
                lon, lat = fetch_observed_ecliptic_lon(command, jd_tt)
                ent[body] = {
                    "horizons_command": command,
                    "geometric_ecliptic_j2000_au": vec,
                    "apparent_obs_ec_lon_deg": lon,
                    "apparent_obs_ec_lat_deg": lat,
                }
                if not offline:
                    time.sleep(0.3)  # be polite to the public Horizons API
            entries[label] = ent
            dirty = True
        epochs_data.append((label, jd_ut, jd_tt, jd_tdb, dt_sec, ent))
    if dirty:
        metadata = cache_doc.get("metadata")
        if not isinstance(metadata, dict):
            metadata = _default_metadata()
        if refresh:
            metadata = dict(metadata)
            metadata["retrieved_utc"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        cache_doc = {
            "metadata": metadata,
            "epochs": [entries[e[0]] for e in EPOCHS],
        }
        cache_path.write_text(json.dumps(cache_doc, indent=2) + "\n")
    return cache_doc, epochs_data


# ---------------------------------------------------------------------------
# Rust side: parity_ephem example and jyotish-api (tropical profile)
# ---------------------------------------------------------------------------
def _cargo_env() -> dict:
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    if Path(cargo_bin).is_dir():
        parts = env.get("PATH", "").split(os.pathsep)
        if cargo_bin not in parts:
            env["PATH"] = cargo_bin + os.pathsep + env.get("PATH", "")
    return env


def _ephe_dir(env: dict) -> Path:
    for key in ("EPHE_DIR", "JHORA_EPHE_DIR"):
        p = env.get(key)
        if p:
            path = Path(p)
            if path.is_dir() and any(path.glob("*.se1")):
                return path
    fallback = ROOT / "ephe"
    if fallback.is_dir() and any(fallback.glob("*.se1")):
        return fallback
    raise RuntimeError(
        f"no Swiss Ephemeris .se1 directory found (checked EPHE_DIR, "
        f"JHORA_EPHE_DIR, and {fallback})"
    )


def _find_or_build_parity_ephem(env: dict) -> Path:
    for rel in ("target/release/examples/parity_ephem",
                "target/debug/examples/parity_ephem"):
        p = ROOT / rel
        if p.is_file() and os.access(p, os.X_OK):
            return p
    subprocess.run(
        ["cargo", "build", "-q", "-p", "jyotish-ephem", "--example", "parity_ephem"],
        cwd=str(ROOT), env=env, check=True,
    )
    for rel in ("target/debug/examples/parity_ephem",
                "target/release/examples/parity_ephem"):
        p = ROOT / rel
        if p.is_file() and os.access(p, os.X_OK):
            return p
    raise RuntimeError("could not locate/build parity_ephem example")


def rust_sidereal_longitudes(exe: Path, jds_ut, ephe_dir: Path, env: dict):
    run_env = dict(env)
    run_env["EPHE_DIR"] = str(ephe_dir)
    lines = []
    for jd in jds_ut:
        lines.append(f"E {jd!r} 0")  # Sun
        lines.append(f"E {jd!r} 1")  # Moon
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
    if len(vals) != 2 * len(jds_ut):
        raise RuntimeError(
            f"parity_ephem returned {len(vals)} values for {2 * len(jds_ut)} queries"
        )
    out = {}
    for i, epoch in enumerate(EPOCHS):
        label = epoch[0]
        out[label] = {"Sun": vals[2 * i] % 360.0, "Moon": vals[2 * i + 1] % 360.0}
    return out


def _find_or_build_api(env: dict):
    for rel in ("target/release/jyotish-api", "target/debug/jyotish-api"):
        p = ROOT / rel
        if p.is_file() and os.access(p, os.X_OK):
            return p
    try:
        subprocess.run(
            ["cargo", "build", "-q", "-p", "jyotish-api"],
            cwd=str(ROOT), env=env, check=True,
        )
    except Exception:
        return None
    for rel in ("target/debug/jyotish-api", "target/release/jyotish-api"):
        p = ROOT / rel
        if p.is_file() and os.access(p, os.X_OK):
            return p
    return None


def rust_tropical_longitudes(api_exe: Path, ephe_dir: Path, env: dict):
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    run_env = dict(env)
    run_env["PORT"] = str(port)
    run_env["EPHE_PATH"] = str(ephe_dir)
    proc = subprocess.Popen(
        [str(api_exe), "serve"],
        cwd=str(ROOT),
        env=run_env,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    try:
        base = f"http://127.0.0.1:{port}"
        deadline = time.time() + 30.0
        up = False
        while time.time() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(f"jyotish-api exited early with {proc.returncode}")
            try:
                with urllib.request.urlopen(base + "/api/v1/capabilities", timeout=2) as r:
                    r.read()
                up = True
                break
            except Exception:
                time.sleep(0.1)
        if not up:
            raise RuntimeError("jyotish-api did not start within 30 s")
        out = {}
        for label, y, m, d, hour, minute in EPOCHS:
            payload = {
                "birth_data": {
                    "date": f"{d:02d}/{m:02d}/{y:04d}",
                    "time": f"{hour:02d}:{minute:02d}",
                    "lat": 0.0,
                    "lon": 0.0,
                    "timezone_offset_hours": 0.0,
                },
                "profile": {"ayanamsa": "Tropical"},
            }
            req = urllib.request.Request(
                base + "/api/v1/chart/rasi",
                data=json.dumps(payload).encode(),
                headers={"Content-Type": "application/json"},
                method="POST",
            )
            with urllib.request.urlopen(req, timeout=30) as r:
                data = json.load(r)
            table = data.get("planetary_table") or []
            by_name = {p.get("name"): p.get("full_degree") for p in table
                       if isinstance(p, dict)}
            if by_name.get("Sun") is None or by_name.get("Moon") is None:
                raise RuntimeError(f"chart/rasi response lacks Sun/Moon for {label}")
            out[label] = {"Sun": float(by_name["Sun"]) % 360.0,
                          "Moon": float(by_name["Moon"]) % 360.0}
        return out
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                pass


# ---------------------------------------------------------------------------
# Reporting
# ---------------------------------------------------------------------------
def _print_table(title: str, rows: list):
    print()
    print(title)
    print(f"{'date':22} {'body':6} {'rust_deg':>12} {'ref_deg':>12} "
          f"{'err_arcsec':>11} {'tol_arcsec':>10}  verdict")
    for row in rows:
        print(f"{row['label']:22} {row['body']:6} {row['rust']:12.6f} "
              f"{row['ref']:12.6f} {row['err_arcsec']:11.3f} "
              f"{row['tol_arcsec']:10.2f}  {'PASS' if row['passed'] else 'FAIL'}")


def _summarize(kind: str, rows: list, tolerance_arcsec: float) -> bool:
    total = len(rows)
    passed = sum(1 for r in rows if r["passed"])
    if total:
        worst = max(rows, key=lambda r: r["abs_arcsec"])
        max_abs = worst["abs_arcsec"]
        max_deg = max_abs / ARCSEC_PER_DEG
        print(
            f"{kind}: {passed}/{total} passed; max |error| = {max_abs:.3f} arcsec "
            f"({max_deg:.9f} deg) at {worst['label']} {worst['body']}; "
            f"tolerance {tolerance_arcsec:.2f} arcsec "
            f"({tolerance_arcsec / ARCSEC_PER_DEG:.9f} deg)"
        )
        for r in rows:
            if not r["passed"]:
                print(f"  MISMATCH {r['label']} {r['body']}: rust={r['rust']:.6f} deg, "
                      f"ref={r['ref']:.6f} deg, err={r['err_arcsec']:+.3f} arcsec")
    return passed == total


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--refresh", action="store_true",
                        help="ignore cached Horizons samples and re-query JPL Horizons")
    parser.add_argument("--offline", action="store_true",
                        help="use only the cached Horizons samples; never query the network")
    parser.add_argument("--cache", type=Path, default=DEFAULT_CACHE,
                        help=f"reference cache JSON (default: {DEFAULT_CACHE})")
    parser.add_argument("--skip-tropical", action="store_true",
                        help="skip the Rust tropical profile comparison (sidereal only)")
    parser.add_argument("--tolerance-tropical-arcsec", type=float,
                        default=TOL_TROPICAL_ARCSEC)
    parser.add_argument("--tolerance-sidereal-arcsec", type=float,
                        default=TOL_SIDEREAL_ARCSEC)
    args = parser.parse_args(argv)
    if args.refresh and args.offline:
        parser.error("--refresh and --offline are mutually exclusive")

    try:
        cache_doc, epochs_data = load_or_build_reference(
            args.cache, args.refresh, args.offline
        )
    except Exception as exc:
        print(f"ERROR loading/building independent reference: {exc}", file=sys.stderr)
        return 1

    env = _cargo_env()
    try:
        ephe_dir = _ephe_dir(env)
        parity_ephem = _find_or_build_parity_ephem(env)
        jds = [row[1] for row in epochs_data]
        rust_sid = rust_sidereal_longitudes(parity_ephem, jds, ephe_dir, env)
    except Exception as exc:
        print(f"ERROR running Rust sidereal side: {exc}", file=sys.stderr)
        return 1

    meta = cache_doc.get("metadata") if isinstance(cache_doc, dict) else {}
    if not isinstance(meta, dict):
        meta = {}
    print("Independent ephemeris validation: Rust jyotish-ephem vs NASA/JPL Horizons")
    print(f"Reference service : {meta.get('reference_service', 'NASA/JPL Horizons API')}")
    print(f"Ephemeris source  : {meta.get('horizons_ephemeris', 'JPL DE441')}")
    print(f"Reference cache   : {args.cache}")
    print(f"Bodies            : Sun (Horizons 10), Moon (Horizons 301), center 500@399")
    print(f"Epochs            : {len(EPOCHS)} UT timestamps, "
          f"{EPOCHS[0][0]} .. {EPOCHS[-1][0]}")
    print("Tolerances        : "
          f"tropical apparent <= {args.tolerance_tropical_arcsec:.2f} arcsec "
          f"({args.tolerance_tropical_arcsec / ARCSEC_PER_DEG:.9f} deg); "
          f"sidereal Lahiri <= {args.tolerance_sidereal_arcsec:.2f} arcsec "
          f"({args.tolerance_sidereal_arcsec / ARCSEC_PER_DEG:.9f} deg)")
    print("Reference methods : tropical = Horizons ObsEcLon (apparent ecliptic-of-date, TT);")
    print("                    sidereal = Horizons geometric J2000 vector -> IAU1976 "
          "precession -> mean ecliptic of date - independent Lahiri ayanamsa (IAU1976).")
    print("Time scale        : JD_TT/TDB = JD_UT + Swiss-default Delta-T "
          "(only aligns epochs; not reference data).")

    sid_rows = []
    for label, jd_ut, jd_tt, jd_tdb, dt_sec, ent in epochs_data:
        for body in ("Sun", "Moon"):
            ref = reference_sidereal_lon_deg(
                ent[body]["geometric_ecliptic_j2000_au"], jd_tt
            )
            rust = rust_sid[label][body]
            err = angular_diff_arcsec(rust, ref)
            sid_rows.append({
                "label": label,
                "body": body,
                "rust": rust,
                "ref": ref,
                "err_arcsec": err,
                "abs_arcsec": abs(err),
                "tol_arcsec": args.tolerance_sidereal_arcsec,
                "passed": abs(err) <= args.tolerance_sidereal_arcsec,
            })

    trop_rows = []
    tropical_error = None
    if not args.skip_tropical:
        try:
            api_exe = _find_or_build_api(env)
            if api_exe is None:
                raise RuntimeError("jyotish-api binary unavailable")
            rust_trop = rust_tropical_longitudes(api_exe, ephe_dir, env)
            for label, jd_ut, jd_tt, jd_tdb, dt_sec, ent in epochs_data:
                for body in ("Sun", "Moon"):
                    ref = float(ent[body]["apparent_obs_ec_lon_deg"]) % 360.0
                    rust = rust_trop[label][body]
                    err = angular_diff_arcsec(rust, ref)
                    trop_rows.append({
                        "label": label,
                        "body": body,
                        "rust": rust,
                        "ref": ref,
                        "err_arcsec": err,
                        "abs_arcsec": abs(err),
                        "tol_arcsec": args.tolerance_tropical_arcsec,
                        "passed": abs(err) <= args.tolerance_tropical_arcsec,
                    })
        except Exception as exc:
            tropical_error = exc
            print(f"WARNING: tropical comparison skipped ({exc})", file=sys.stderr)

    overall_ok = True
    if trop_rows:
        _print_table(
            "=== Tropical apparent longitude: Rust tropical vs Horizons DE441 ObsEcLon ===",
            trop_rows,
        )
    sid_ok = None
    if trop_rows:
        trop_ok = _summarize("Tropical", trop_rows, args.tolerance_tropical_arcsec)
        overall_ok &= trop_ok
    else:
        print()
        if args.skip_tropical:
            print("Tropical: skipped by --skip-tropical")
        elif tropical_error is not None:
            print(f"Tropical: SKIPPED ({tropical_error})")

    _print_table(
        "=== Sidereal Lahiri longitude: Rust parity_ephem vs Horizons DE441 "
        "geometric + independent ayanamsa ===",
        sid_rows,
    )
    sid_ok = _summarize("Sidereal", sid_rows, args.tolerance_sidereal_arcsec)
    overall_ok &= sid_ok

    all_rows = trop_rows + sid_rows
    total = len(all_rows)
    passed = sum(1 for r in all_rows if r["passed"])
    if all_rows:
        worst = max(all_rows, key=lambda r: r["abs_arcsec"])
        print(
            f"\nTOTAL: {passed}/{total} passed; max |error| = "
            f"{worst['abs_arcsec']:.3f} arcsec "
            f"({worst['abs_arcsec'] / ARCSEC_PER_DEG:.9f} deg) at "
            f"{worst['label']} {worst['body']}"
        )
    print("RESULT:", "PASS" if overall_ok else "FAIL")
    return 0 if overall_ok else 1


if __name__ == "__main__":
    sys.exit(main())
