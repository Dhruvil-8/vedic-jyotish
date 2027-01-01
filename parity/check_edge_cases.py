#!/usr/bin/env python3
"""Offline edge-case regression matrix for the Vedic Jyotish engine.

Covers the pending "Fuzz/edge-case matrix: polar, DST, 1800-2399
boundaries, exact angular boundaries" item without the external
PyJHora/pyswisseph oracle.  Everything here runs against artifacts in
this repository:

* exact angular boundaries for varga (incl. D30/D2/D11/D150), nakshatra
  and pada, tithi/yoga/karana, plus 1800-2399 date arithmetic, checked
  three ways where available: Rust exact functions, Lean `leanSpecCli`,
  and an independent Python reference formula derived from the
  documented half-open partitions.
* deterministic fixed-seed fuzz around exact partition boundaries and
  for local-date/tz-offset -> UT JD arithmetic.
* bundled Swiss Ephemeris range boundaries 1800-01-01 .. 2399-12-31
  (plus adjacent 1799-12-31 / 2400-01-01, leap/century edges,
  equinox/solstice and eclipse dates), source strictness (must be Swiss
  `.se1`, never silently Moshier), and explicit out-of-range behavior.
* polar/high-latitude panchanga null + `*_error` semantics (Svalbard,
  McMurdo, Tromso) and high-latitude chart success.
* timezone/DST arithmetic with explicit numeric offsets (half-hour,
  quarter-hour, DST gap/overlap, antimeridian date rollovers, invalid
  offsets), plus response echo checks through the API service.
* existing regression vectors in `parity/panchanga_vectors.json` and
  `parity/chart_vectors.json`.

Ephemeris-dependent checks resolve the repo's `ephe/` directory via
`JHORA_EPHE_DIR`, `EPHE_DIR`, `EPHE_PATH`, then `ROOT/ephe`, and SKIP
cleanly with a message if `sepl_18.se1`/`semo_18.se1` are absent.
Lean checks SKIP cleanly if `leanSpecCli` is not built.  No third-party
Python packages are used.

Exit code 0 iff every executed check passes.  Skips are reported
separately and do not count as failures.
"""

from __future__ import annotations

import json
import math
import os
import random
import re
import shutil
import subprocess
import sys
from datetime import date, timedelta
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEAN_EXE = ROOT / "lean" / ".lake" / "build" / "bin" / "leanSpecCli"
EXACT_BIN_CANDIDATES = [
    ROOT / "target" / "debug" / "examples" / "exact_dump",
    ROOT / "target" / "release" / "examples" / "exact_dump",
]
EDGE_BIN_CANDIDATES = [
    ROOT / "target" / "debug" / "examples" / "edge_probe",
    ROOT / "target" / "release" / "examples" / "edge_probe",
]

FUZZ_SEED = 20261229
FUZZ_SEED_PHYSICAL = 20261230
FUZZ_SEED_TZ = 20261231

ALL_FACTORS = [
    2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30,
    40, 45, 60, 81, 108, 144, 150,
]
SIGN_CODES = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
WEEKDAY_NAMES = [
    "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
]
PLANET_NAMES = [
    "Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu",
]
HMS_RE = re.compile(r"^(\d{2}):(\d{2}):(\d{2})(?: \(\+\d+\))?$")


# ---------------------------------------------------------------------------
# Summary bookkeeping
# ---------------------------------------------------------------------------

class Matrix:
    def __init__(self) -> None:
        self.counts: dict[str, list[int]] = {}
        self.failures: list[tuple[str, str, str]] = []
        self.skips: list[tuple[str, str]] = []
        self.notes: list[str] = []

    def check(self, section: str, label: str, ok: bool, detail: str = "") -> bool:
        entry = self.counts.setdefault(section, [0, 0])
        if ok:
            entry[0] += 1
        else:
            entry[1] += 1
            self.failures.append((section, label, detail))
        return ok

    def skip(self, section: str, reason: str) -> None:
        self.skips.append((section, reason))
        print(f"SKIP [{section}] {reason}")

    def note(self, text: str) -> None:
        self.notes.append(text)
        print(f"NOTE: {text}")

    def print_summary(self) -> int:
        shown = 0
        max_shown = 80
        for section, label, detail in self.failures:
            if shown < max_shown:
                print(f"FAIL [{section}] {label}: {detail}")
            shown += 1
        if shown > max_shown:
            print(f"... {shown - max_shown} additional failure(s) suppressed")

        total_ok = sum(v[0] for v in self.counts.values())
        total_fail = sum(v[1] for v in self.counts.values())
        print("\nEdge-case matrix summary:")
        for name, (ok, fail) in self.counts.items():
            print(f"  {name:27s} {ok:6d} passed, {fail} failed")
        print(f"  {'TOTAL':27s} {total_ok:6d} passed, {total_fail} failed")
        if self.skips:
            print(f"  skipped sections/subchecks: {len(self.skips)}")
            for section, reason in self.skips:
                print(f"    - [{section}] {reason}")
        return 0 if total_fail == 0 else 1


# ---------------------------------------------------------------------------
# Process helpers
# ---------------------------------------------------------------------------

def cargo_env() -> dict[str, str]:
    env = dict(os.environ)
    cargo_bin = Path.home() / ".cargo" / "bin"
    if cargo_bin.is_dir():
        parts = env.get("PATH", "").split(os.pathsep)
        if str(cargo_bin) not in parts:
            env["PATH"] = str(cargo_bin) + os.pathsep + env.get("PATH", "")
    return env


def find_cargo() -> str | None:
    env = cargo_env()
    found = shutil.which("cargo", path=env.get("PATH", ""))
    return found


def run_batch(
    cmd: list[str],
    lines: list[str],
    timeout: int = 180,
    cwd: Path | None = None,
) -> list[str]:
    payload = "\n".join(lines) + ("\n" if lines else "")
    proc = subprocess.run(
        cmd,
        input=payload,
        text=True,
        capture_output=True,
        timeout=timeout,
        cwd=str(cwd) if cwd else None,
        env=cargo_env(),
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"command {cmd[0]!r} exited {proc.returncode}: {proc.stderr.strip()[:800]}"
        )
    return proc.stdout.splitlines()


def ensure_example(package: str, name: str, fallback: list[Path],
                   timeout: int = 180) -> tuple[Path | None, str]:
    """Build a workspace example if cargo is available; return binary path."""
    cargo = find_cargo()
    build_err = ""
    if cargo:
        try:
            proc = subprocess.run(
                [cargo, "build", "-q", "-p", package, "--example", name],
                cwd=str(ROOT),
                env=cargo_env(),
                text=True,
                capture_output=True,
                timeout=timeout,
            )
            if proc.returncode == 0:
                for path in fallback:
                    if path.exists():
                        return path, ""
            else:
                build_err = (proc.stderr or proc.stdout).strip()[:600]
        except Exception as exc:  # noqa: BLE001 - report build problem cleanly
            build_err = f"{type(exc).__name__}: {exc}"
    for path in fallback:
        if path.exists():
            return path, build_err
    return None, build_err or "cargo unavailable and prebuilt binary absent"


def resolve_ephe_dir(matrix: Matrix) -> Path | None:
    required = ("sepl_18.se1", "semo_18.se1")
    candidates: list[tuple[str, Path]] = []
    for var in ("JHORA_EPHE_DIR", "EPHE_DIR", "EPHE_PATH"):
        val = os.environ.get(var)
        if val and val.strip():
            candidates.append((var, Path(val.strip()).expanduser()))
    candidates.append(("repo", ROOT / "ephe"))
    for source, path in candidates:
        if path.is_dir() and all((path / f).is_file() for f in required):
            if source != "repo":
                matrix.note(f"using ephemeris dir from {source}: {path}")
            return path
        if source != "repo":
            matrix.note(f"ignoring {source}={path} (directory or sepl_18/semo_18 missing)")
    return None


# ---------------------------------------------------------------------------
# Independent Python reference formulas (mirror documented Lean/Rust specs)
# ---------------------------------------------------------------------------

def varga_ref(lon_milli: int, factor: int) -> int:
    lon = lon_milli % 360_000
    s = lon // 30_000
    deg = lon % 30_000
    odd = (s % 2 == 0)

    def seg(f: int) -> int:
        return (deg * f) // 30_000

    if factor == 2:
        g = seg(2)
        if odd:
            return (2 * s + g) % 12
        return (2 * s + 1) % 12 if g == 0 else (2 * s) % 12
    if factor == 3:
        return (s + [0, 4, 8][seg(3) % 3]) % 12
    if factor == 4:
        return (s + [0, 3, 6, 9][seg(4) % 4]) % 12
    if factor == 5:
        g = seg(5) % 5
        if odd:
            return [0, 10, 8, 2, 6][g]
        return [1, 5, 11, 9, 7][g]
    if factor == 6:
        return ((0 if odd else 6) + seg(6)) % 12
    if factor == 7:
        return ((s if odd else (s + 6) % 12) + seg(7)) % 12
    if factor == 8:
        start = [0, 8, 4][s % 3]
        return (start + seg(8)) % 12
    if factor == 9:
        nav = [0, 9, 6, 3][s % 4]
        return (nav + seg(9)) % 12
    if factor == 10:
        start = s if odd else (s + 8) % 12
        return (start + seg(10)) % 12
    if factor == 11:
        return (((12 - s % 12) % 12) + seg(11)) % 12
    if factor == 12:
        return (s + seg(12)) % 12
    if factor == 16:
        start = [0, 4, 8][s % 3]
        return (start + seg(16)) % 12
    if factor == 20:
        start = [0, 8, 4][s % 3]
        return (start + seg(20)) % 12
    if factor == 24:
        return ((4 if odd else 3) + seg(24)) % 12
    if factor == 27:
        start = [0, 3, 6, 9][s % 4]
        return (start + seg(27)) % 12
    if factor == 30:
        if odd:
            if deg < 5_000:
                return 0
            if deg < 10_000:
                return 10
            if deg < 18_000:
                return 8
            if deg < 25_000:
                return 2
            return 6
        if deg < 5_000:
            return 1
        if deg < 12_000:
            return 5
        if deg < 20_000:
            return 11
        if deg < 25_000:
            return 9
        return 7
    if factor == 40:
        return ((0 if odd else 6) + seg(40)) % 12
    if factor == 45:
        start = [0, 4, 8][s % 3]
        return (start + seg(45)) % 12
    if factor == 60:
        return (s + seg(60)) % 12
    if factor == 81:
        return (s * 81 + seg(81)) % 12
    if factor == 108:
        seg9 = (deg * 9) // 30_000
        s9 = ([0, 9, 6, 3][s % 4] + seg9) % 12
        d9 = (deg * 9) % 30_000
        seg12 = (d9 * 12) // 30_000
        return (s9 + seg12) % 12
    if factor == 144:
        seg12a = (deg * 12) // 30_000
        s12 = (s + seg12a) % 12
        d12 = (deg * 12) % 30_000
        seg12b = (d12 * 12) // 30_000
        return (s12 + seg12b) % 12
    if factor == 150:
        return (s + seg(150)) % 12
    return s % 12


def panchanga_ref(sun: int, moon: int) -> tuple[int, int, int]:
    e = (moon + 360_000 - sun) % 360_000
    tithi = e // 12_000 + 1
    yoga = ((sun + moon) % 360_000) * 27 // 360_000 + 1
    karana = e // 6_000 + 1
    return tithi, yoga, karana


def nakshatra_ref(lon: int) -> tuple[int, int, int]:
    pada_idx = (lon * 108) // 360_000
    return pada_idx, pada_idx // 4, pada_idx % 4 + 1


def utc_jd(y: int, m: int, d: int, hh: int = 0, mm: int = 0, ss: int = 0) -> float:
    return date(y, m, d).toordinal() + 1721425 - 0.5 + (hh + mm / 60.0 + ss / 3600.0) / 24.0


def jdn_ref(y: int, m: int, d: int) -> int:
    return date(y, m, d).toordinal() + 1721425


def balance_ref(y1: int, m1: int, d1: int, y2: int, m2: int, d2: int) -> tuple[int, int, int]:
    days = date(y2, m2, d2).toordinal() - date(y1, m1, d1).toordinal()
    total_micro = days * 1_000_000
    year_micro = 365_256_364
    years = total_micro // year_micro
    rem_y = total_micro % year_micro
    months = (12 * rem_y) // year_micro
    rem_m12 = (12 * rem_y) % year_micro
    den = 12 * 1_000_000
    q, r = divmod(rem_m12, den)
    if 2 * r < den:
        days_out = q
    elif 2 * r > den:
        days_out = q + 1
    else:
        days_out = q if q % 2 == 0 else q + 1
    return years, months, days_out


def jd_local_ref(date_s: str, time_s: str) -> tuple[float, int, int, int, float]:
    day, month, year = (int(x) for x in date_s.split("/"))
    parts = [int(x) for x in time_s.split(":")]
    hh = parts[0]
    mm = parts[1] if len(parts) > 1 else 0
    ss = parts[2] if len(parts) > 2 else 0
    frac_hour = hh + mm / 60.0 + ss / 3600.0
    jd_local = date(year, month, day).toordinal() + 1721425 - 0.5 + frac_hour / 24.0
    return jd_local, year, month, day, frac_hour


# ---------------------------------------------------------------------------
# Exact arithmetic case construction
# ---------------------------------------------------------------------------

def build_exact_cases():
    varga_cases: list[dict] = []
    varga_seen: set[tuple[int, int]] = set()

    def add_v(section: str, label: str, factor: int, lon: int) -> None:
        key = (factor, lon)
        if key in varga_seen:
            return
        varga_seen.add(key)
        varga_cases.append({
            "section": section,
            "label": f"{label} factor={factor} lon_milli={lon}",
            "cmd": f"V {factor} {lon}",
            "expected": str(varga_ref(lon, factor)),
        })

    # Pinned checks from the crate's exact tests and documented boundaries.
    pinned_varga = [
        (0, 2, 0), (30000, 2, 3), (355888, 2, 10), (355888, 9, 10),
        (355888, 10, 3), (0, 30, 0), (306782, 30, 10), (35000, 30, 5),
        (355888, 30, 7), (355888, 3, 7), (355888, 12, 9), (0, 81, 0),
        (30000, 150, 1), (7500, 2, 0), (46000, 2, 2), (10000, 9, 3),
        (20000, 9, 6), (360000, 2, 0), (360000, 30, 0),
        (395000, 30, 5), (0, 13, 0), (355888, 13, 11),
    ]
    for lon, factor, expected in pinned_varga:
        # Verify the Python reference agrees with pinned expectations too.
        assert varga_ref(lon, factor) == expected, (lon, factor, varga_ref(lon, factor), expected)
        add_v("exact_varga_boundaries", "pinned", factor, lon)

    # D30 half-open band boundaries, odd and even signs.
    odd_d30 = [(4999, 0), (5000, 10), (9999, 10), (10000, 8),
               (17999, 8), (18000, 2), (24999, 2), (25000, 6), (29999, 6)]
    even_d30 = [(4999, 1), (5000, 5), (11999, 5), (12000, 11),
                (19999, 11), (20000, 9), (24999, 9), (25000, 7), (29999, 7)]
    for deg, expected in odd_d30:
        assert varga_ref(deg, 30) == expected
        add_v("exact_varga_boundaries", "D30 odd band", 30, deg)
    for deg, expected in even_d30:
        assert varga_ref(30000 + deg, 30) == expected
        add_v("exact_varga_boundaries", "D30 even band", 30, 30000 + deg)

    # All sign starts + wrap/adjacent values for every supported factor.
    for factor in ALL_FACTORS:
        for sign in range(13):
            add_v("exact_varga_boundaries", "sign start", factor, sign * 30_000)
        for lon in (1, 29_999, 35_999, 359_999, 360_001, 720_000 + 12_345):
            add_v("exact_varga_boundaries", "edge/offset", factor, lon)

    # Every integer segment transition +/-1 milli for odd/even signs.
    for factor in ALL_FACTORS:
        for sign in (0, 1):
            base = sign * 30_000
            if factor == 30:
                points = ([5_000, 10_000, 18_000, 25_000] if sign == 0
                          else [5_000, 12_000, 20_000, 25_000])
                for b in points:
                    add_v("exact_varga_boundaries", "D30 boundary-1", factor, base + b - 1)
                    add_v("exact_varga_boundaries", "D30 boundary", factor, base + b)
            else:
                for k in range(1, factor):
                    b = (30_000 * k + factor - 1) // factor  # ceil(30000*k/f)
                    if b >= 30_000:
                        continue
                    add_v("exact_varga_boundaries", "segment boundary-1", factor, base + b - 1)
                    add_v("exact_varga_boundaries", "segment boundary", factor, base + b)

    # Nakshatra / pada cases.
    nak_cases: list[dict] = []
    nak_seen: set[int] = set()

    def add_n(section: str, label: str, lon: int) -> None:
        if lon in nak_seen:
            return
        nak_seen.add(lon)
        p, n, pn = nakshatra_ref(lon)
        nak_cases.append({
            "section": section,
            "label": f"{label} lon_milli={lon}",
            "cmd": f"N {lon}",
            "expected": f"{p} {n} {pn}",
        })

    for lon in (0, 3333, 3334, 13333, 13334, 30000, 306782, 352828, 355888, 359999):
        add_n("exact_nakshatra_boundaries", "pinned", lon)
    for p in range(1, 108):
        b = (p * 360_000 + 107) // 108  # ceil(p*360000/108)
        add_n("exact_nakshatra_boundaries", "pada boundary-1", b - 1)
        if b < 360_000:
            add_n("exact_nakshatra_boundaries", "pada boundary", b)

    # Panchanga cases.
    panch_cases: list[dict] = []
    panch_seen: set[tuple[int, int]] = set()

    def add_p(section: str, label: str, sun: int, moon: int) -> None:
        key = (sun % 360_000, moon % 360_000)
        if key in panch_seen:
            return
        panch_seen.add(key)
        t, y, k = panchanga_ref(sun % 360_000, moon % 360_000)
        panch_cases.append({
            "section": section,
            "label": f"{label} sun={sun % 360_000} moon={moon % 360_000}",
            "cmd": f"P {sun % 360_000} {moon % 360_000}",
            "expected": f"{t} {y} {k}",
        })

    add_p("exact_panchanga_boundaries", "pinned Delhi", 256_889, 306_782)
    add_p("exact_panchanga_boundaries", "exact new moon", 0, 0)
    add_p("exact_panchanga_boundaries", "just before new moon", 0, 359_999)

    sun_offsets = [0, 12_345, 300_000, 359_999]
    for k in range(0, 30):
        for sun in sun_offsets:
            for delta in (-1, 0):
                moon = (sun + k * 12_000 + delta) % 360_000
                add_p("exact_panchanga_boundaries", f"tithi k={k} d={delta}", sun, moon)
    for k in range(0, 60):
        for sun in sun_offsets:
            for delta in (-1, 0):
                moon = (sun + k * 6_000 + delta) % 360_000
                add_p("exact_panchanga_boundaries", f"karana k={k} d={delta}", sun, moon)
    for k in range(0, 28):
        for sun in sun_offsets:
            for delta in (-1, 0):
                # yoga boundary in (sun+moon) modulo 360000
                if k == 0:
                    target = (-1 if delta == -1 else 0) % 360_000
                elif k == 27:
                    target = 0
                else:
                    b = (k * 360_000 + 26) // 27  # ceil(k*360000/27)
                    target = (b + delta) % 360_000
                moon = (target - sun) % 360_000
                add_p("exact_panchanga_boundaries", f"yoga k={k} d={delta}", sun, moon)

    # Date arithmetic cases.
    balance_cases = []
    for (y1, m1, d1, y2, m2, d2) in [
        (1800, 1, 1, 1801, 1, 1),
        (1800, 1, 1, 2399, 12, 31),
        (1900, 2, 28, 1900, 3, 1),
        (2000, 2, 29, 2001, 2, 28),
        (2100, 2, 28, 2100, 3, 1),
        (2399, 12, 31, 2400, 1, 1),
        (1990, 1, 1, 2007, 11, 7),
        (2000, 2, 29, 2017, 11, 10),
    ]:
        exp = " ".join(str(x) for x in balance_ref(y1, m1, d1, y2, m2, d2))
        balance_cases.append({
            "section": "exact_date_boundaries",
            "label": f"balance {y1}-{m1:02d}-{d1:02d}..{y2}-{m2:02d}-{d2:02d}",
            "cmd": f"B {y1} {m1} {d1} {y2} {m2} {d2}",
            "expected": exp,
        })
    jdn_cases = []
    for (y, m, d) in [
        (1800, 1, 1), (1800, 3, 1), (1804, 2, 29),
        (1900, 2, 28), (1900, 3, 1), (2000, 2, 29),
        (2100, 2, 28), (2100, 3, 1), (2399, 12, 31),
        (2400, 1, 1), (2400, 2, 29),
    ]:
        jdn_cases.append({
            "section": "exact_date_boundaries",
            "label": f"jdn {y}-{m:02d}-{d:02d}",
            "cmd": f"J {y} {m} {d}",
            "expected": str(jdn_ref(y, m, d)),
        })

    # Fixed-seed fuzz around exact boundaries.
    rng = random.Random(FUZZ_SEED)
    for _ in range(220):
        factor = rng.choice(ALL_FACTORS)
        sign = rng.randrange(12)
        if factor == 30:
            b = rng.choice([5_000, 10_000, 12_000, 18_000, 20_000, 25_000])
        else:
            k = rng.randrange(1, factor)
            b = (30_000 * k + factor - 1) // factor
        deg = max(0, min(29_999, b + rng.choice([-2, -1, 0, 1, 2])))
        add_v("exact_fuzz_boundaries", "fuzz varga near boundary", factor, sign * 30_000 + deg)
    for _ in range(220):
        sun = rng.randrange(360_000)
        kind = rng.choice(("tithi", "karana", "yoga"))
        delta = rng.choice([-2, -1, 0, 1, 2])
        if kind == "tithi":
            k = rng.randrange(30)
            e = (k * 12_000 + delta) % 360_000
            moon = (sun + e) % 360_000
        elif kind == "karana":
            k = rng.randrange(60)
            e = (k * 6_000 + delta) % 360_000
            moon = (sun + e) % 360_000
        else:
            k = rng.randrange(1, 27)
            b = (k * 360_000 + 26) // 27
            target = (b + delta) % 360_000
            moon = (target - sun) % 360_000
        add_p("exact_fuzz_boundaries", f"fuzz {kind}", sun, moon)
    for _ in range(120):
        p = rng.randrange(1, 108)
        b = (p * 360_000 + 107) // 108
        lon = max(0, min(359_999, b + rng.choice([-2, -1, 0, 1, 2])))
        add_n("exact_fuzz_boundaries", "fuzz pada near boundary", lon)

    return varga_cases, nak_cases, panch_cases, balance_cases, jdn_cases


# ---------------------------------------------------------------------------
# Exact checks: Rust exact_dump + Lean CLI + edge_probe N
# ---------------------------------------------------------------------------

def check_exact_tools(
    matrix: Matrix,
    exact_bin: Path | None,
    edge_bin: Path | None,
    varga_cases: list[dict],
    nak_cases: list[dict],
    panch_cases: list[dict],
    balance_cases: list[dict],
    jdn_cases: list[dict],
) -> None:
    # --- Rust exact_dump: V, P, B ---
    rust_cases = varga_cases + panch_cases + balance_cases
    if exact_bin is None:
        matrix.skip("exact_rust", "exact_dump example binary unavailable")
    else:
        try:
            outputs = run_batch([str(exact_bin)], [c["cmd"] for c in rust_cases], timeout=180)
            if len(outputs) != len(rust_cases):
                matrix.check(
                    "exact_varga_boundaries", "exact_dump line count", False,
                    f"got {len(outputs)} lines for {len(rust_cases)} commands",
                )
            else:
                for case, got in zip(rust_cases, outputs):
                    matrix.check(
                        case["section"], "rust " + case["label"],
                        got.strip() == case["expected"],
                        f"cmd={case['cmd']!r} got={got!r} expected={case['expected']!r}",
                    )
        except Exception as exc:  # noqa: BLE001
            matrix.check("exact_varga_boundaries", "exact_dump run", False, str(exc))

    # --- Lean CLI: V, P, B, J, N ---
    if not LEAN_EXE.exists():
        matrix.skip("exact_lean", f"Lean executable missing: {LEAN_EXE} (run `lake build` in lean/)")
    else:
        lean_cases = varga_cases + panch_cases + balance_cases + jdn_cases + nak_cases
        try:
            cmds = [c["cmd"] for c in lean_cases] + ["Q"]
            outputs = run_batch([str(LEAN_EXE)], cmds, timeout=180)
            if len(outputs) != len(lean_cases):
                matrix.check(
                    "exact_varga_boundaries", "leanSpecCli line count", False,
                    f"got {len(outputs)} lines for {len(lean_cases)} commands",
                )
            else:
                for case, got in zip(lean_cases, outputs):
                    matrix.check(
                        case["section"], "lean " + case["label"],
                        got.strip() == case["expected"],
                        f"cmd={case['cmd']!r} got={got!r} expected={case['expected']!r}",
                    )
        except Exception as exc:  # noqa: BLE001
            matrix.check("exact_varga_boundaries", "leanSpecCli run", False, str(exc))

    # --- Rust N exact funcs through the edge_probe example ---
    if edge_bin is None:
        matrix.skip("exact_nakshatra_rust", "edge_probe example binary unavailable")
    else:
        try:
            outputs = run_batch(
                [str(edge_bin), str(ROOT / "ephe")],
                [c["cmd"] for c in nak_cases],
                timeout=120,
            )
            if len(outputs) != len(nak_cases):
                matrix.check(
                    "exact_nakshatra_boundaries", "edge_probe N line count", False,
                    f"got {len(outputs)} lines for {len(nak_cases)} commands",
                )
            else:
                for case, line in zip(nak_cases, outputs):
                    parts = line.split("\t")
                    if len(parts) == 4 and parts[0] == "N":
                        got = f"{parts[1]} {parts[2]} {parts[3]}"
                    else:
                        got = line
                    matrix.check(
                        case["section"], "rust " + case["label"],
                        got == case["expected"],
                        f"cmd={case['cmd']!r} got={got!r} expected={case['expected']!r}",
                    )
        except Exception as exc:  # noqa: BLE001
            matrix.check("exact_nakshatra_boundaries", "edge_probe N run", False, str(exc))


# ---------------------------------------------------------------------------
# Probe output helpers
# ---------------------------------------------------------------------------

def run_probe(edge_bin: Path, ephe_dir: Path, commands: list[str], timeout: int = 180) -> list[str]:
    outputs = run_batch([str(edge_bin), str(ephe_dir)], commands, timeout=timeout)
    if len(outputs) != len(commands):
        raise RuntimeError(f"edge_probe produced {len(outputs)} lines for {len(commands)} commands")
    return outputs


def parse_p_or_c(line: str) -> tuple[str, str, object]:
    parts = line.split("\t", 2)
    if len(parts) < 2:
        return "?", "malformed", line
    kind, status = parts[0], parts[1]
    rest = parts[2] if len(parts) > 2 else ""
    if status == "ok":
        try:
            return kind, "ok", json.loads(rest)
        except json.JSONDecodeError as exc:
            return kind, "malformed-json", f"{exc}: {rest[:200]}"
    if status == "err":
        bits = rest.split("\t", 1)
        code = int(bits[0]) if bits and bits[0].isdigit() else None
        detail = bits[1] if len(bits) > 1 else rest
        return kind, "err", (code, detail)
    return kind, status, rest


def parse_t(line: str) -> tuple[str, object]:
    parts = line.split("\t")
    if len(parts) < 2 or parts[0] != "T":
        return "malformed", line
    if parts[1] == "ok" and len(parts) == 9:
        try:
            return "ok", {
                "jd_local": float(parts[2]),
                "jd_ut": float(parts[3]),
                "year": int(parts[4]),
                "month": int(parts[5]),
                "day": int(parts[6]),
                "frac_hour": float(parts[7]),
                "tz": float(parts[8]),
            }
        except ValueError as exc:
            return "malformed", f"{exc}: {line[:200]}"
    if parts[1] == "err":
        code = int(parts[2]) if len(parts) > 2 and parts[2].isdigit() else None
        detail = parts[3] if len(parts) > 3 else ""
        return "err", (code, detail)
    return "malformed", line


def is_hms(value: object) -> bool:
    if not isinstance(value, str):
        return False
    match = HMS_RE.match(value)
    if not match:
        return False
    h, m, s = (int(match.group(i)) for i in (1, 2, 3))
    return 0 <= h <= 23 and 0 <= m <= 59 and 0 <= s <= 59


def is_finite_num(value: object) -> bool:
    return (isinstance(value, (int, float)) and not isinstance(value, bool)
            and math.isfinite(float(value)))


def check_basic_panchanga_fields(obj: dict, date_s: str, time_s: str) -> list[str]:
    problems: list[str] = []
    tithi = obj.get("tithi")
    if not isinstance(tithi, dict) or not (isinstance(tithi.get("index"), int)
                                           and 1 <= tithi["index"] <= 30):
        problems.append(f"tithi={tithi!r}")
    yoga = obj.get("yoga")
    if not isinstance(yoga, dict) or not (isinstance(yoga.get("index"), int)
                                          and 1 <= yoga["index"] <= 27):
        problems.append(f"yoga={yoga!r}")
    karana = obj.get("karana")
    if not isinstance(karana, dict) or not (isinstance(karana.get("index"), int)
                                            and 1 <= karana["index"] <= 60):
        problems.append(f"karana={karana!r}")
    nak = obj.get("nakshatra")
    if not isinstance(nak, dict) or not (
        isinstance(nak.get("index"), int) and 1 <= nak["index"] <= 27
        and isinstance(nak.get("pada"), int) and 1 <= nak["pada"] <= 4
    ):
        problems.append(f"nakshatra={nak!r}")
    if obj.get("vara") not in WEEKDAY_NAMES:
        problems.append(f"vara={obj.get('vara')!r}")
    if obj.get("date") != date_s:
        problems.append(f"date echo={obj.get('date')!r} expected={date_s!r}")
    if obj.get("time") != time_s:
        problems.append(f"time echo={obj.get('time')!r} expected={time_s!r}")
    if not isinstance(obj.get("samvatsara"), str) or not str(obj.get("samvatsara")).strip():
        problems.append(f"samvatsara={obj.get('samvatsara')!r}")
    return problems


# ---------------------------------------------------------------------------
# Ephemeris range boundaries + source strictness
# ---------------------------------------------------------------------------

def check_ephem_range(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "ephem_range_boundaries"
    in_range = [
        ("1800-01-01 00:00 UT", utc_jd(1800, 1, 1, 0, 0)),
        ("1800-01-01 12:00 UT", utc_jd(1800, 1, 1, 12, 0)),
        ("1800-03-01 00:00 UT", utc_jd(1800, 3, 1, 0, 0)),
        ("1900-02-28 12:00 UT", utc_jd(1900, 2, 28, 12, 0)),
        ("1900-03-01 00:00 UT", utc_jd(1900, 3, 1, 0, 0)),
        ("2000-02-29 12:00 UT", utc_jd(2000, 2, 29, 12, 0)),
        ("2100-02-28 12:00 UT", utc_jd(2100, 2, 28, 12, 0)),
        ("2100-03-01 00:00 UT", utc_jd(2100, 3, 1, 0, 0)),
        ("2399-12-31 00:00 UT", utc_jd(2399, 12, 31, 0, 0)),
        ("2399-12-31 23:59 UT", utc_jd(2399, 12, 31, 23, 59)),
        ("2024-03-20 equinox", utc_jd(2024, 3, 20, 12, 0)),
        ("2024-06-20 solstice", utc_jd(2024, 6, 20, 12, 0)),
        ("2024-09-22 equinox", utc_jd(2024, 9, 22, 12, 0)),
        ("2024-12-21 solstice", utc_jd(2024, 12, 21, 12, 0)),
        ("2024-04-08 solar eclipse", utc_jd(2024, 4, 8, 18, 0)),
        ("2025-03-14 lunar eclipse", utc_jd(2025, 3, 14, 6, 0)),
        ("1990-01-01 Delhi fixture", utc_jd(1990, 1, 1, 7, 4, 0)),
        ("2000-02-29 Mumbai fixture", utc_jd(2000, 2, 29, 18, 29, 0)),
        ("2025-12-31 Sydney fixture", utc_jd(2025, 12, 31, 7, 45, 0)),
    ]
    out_of_range = [
        ("1799-12-31 00:00 UT", utc_jd(1799, 12, 31, 0, 0)),
        ("1799-12-31 12:00 UT", utc_jd(1799, 12, 31, 12, 0)),
        ("2400-01-01 00:00 UT", utc_jd(2400, 1, 1, 0, 0)),
        ("2400-01-01 12:00 UT", utc_jd(2400, 1, 1, 12, 0)),
    ]
    commands: list[str] = []
    specs: list[tuple[str, str, float, int, bool]] = []
    planets = list(range(9))
    for date_label, jd in in_range:
        for planet in planets:
            cmd = f"D {jd:.9f} {planet}"
            commands.append(cmd)
            specs.append(("in", date_label, jd, planet, False))
    # Determinism duplicates at the nominal range boundaries.
    for date_label, jd in in_range[:2] + in_range[8:10]:
        for planet in (0, 1):
            commands.append(f"D {jd:.9f} {planet}")
            specs.append(("dup", date_label, jd, planet, False))
    for date_label, jd in out_of_range:
        for planet in (0, 1, 7):
            commands.append(f"D {jd:.9f} {planet}")
            specs.append(("out", date_label, jd, planet, False))
            commands.append(f"D {jd:.9f} {planet}")
            specs.append(("outdup", date_label, jd, planet, False))
    try:
        outputs = run_probe(edge_bin, ephe_dir, commands, timeout=180)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe range run", False, str(exc))
        return

    parsed: list[dict] = []
    out_behavior: dict[str, str] = {}
    for (kind, date_label, jd, planet, _), line in zip(specs, outputs):
        parts = line.split("\t")
        rec = {"raw": line, "status": parts[1] if len(parts) > 1 else "",
               "source": parts[2] if len(parts) > 2 else "",
               "value": parts[3] if len(parts) > 3 else "",
               "err": parts[4] if len(parts) > 4 else ""}
        parsed.append(rec)
        label = f"{date_label} planet={planet}"
        if kind in ("in", "dup"):
            ok = rec["status"] == "ok" and rec["source"] == "swiss"
            try:
                lon = float(rec["value"])
                ok = ok and is_finite_num(lon) and 0.0 <= lon < 360.0
            except ValueError:
                ok = False
            matrix.check(section, f"in-range {label}", ok, f"got={line!r}")
        elif kind == "out":
            if rec["status"] == "ok":
                try:
                    lon = float(rec["value"])
                    ok = rec["source"] == "swiss" and is_finite_num(lon) and 0.0 <= lon < 360.0
                except ValueError:
                    ok = False
                out_behavior[date_label] = f"strict_ok source={rec['source']}"
            else:
                ok = rec["source"] != "swiss" and (
                    "Moshier" in rec["err"] or "source" in rec["err"].lower()
                    or "SEFLG" in rec["err"]
                )
                relaxed_ok = False
                try:
                    relaxed = float(rec["value"])
                    relaxed_ok = is_finite_num(relaxed) and 0.0 <= relaxed < 360.0
                except ValueError:
                    pass
                ok = ok and relaxed_ok
                out_behavior[date_label] = f"strict_err source={rec['source']}"
            matrix.check(section, f"out-of-range {label} strictness", ok, f"got={line!r}")

    # Duplicate outputs must be byte-identical.
    by_key: dict[tuple[float, int], list[str]] = {}
    for spec, rec in zip(specs, parsed):
        jd, planet = spec[2], spec[3]
        by_key.setdefault((jd, planet), []).append(rec["raw"])
    for (jd, planet), raws in by_key.items():
        if len(raws) > 1:
            matrix.check(
                section, f"deterministic jd={jd:.6f} planet={planet}",
                all(r == raws[0] for r in raws[1:]),
                f"outputs={raws!r}",
            )
    for label, behavior in sorted(out_behavior.items()):
        matrix.note(f"out-of-range {label}: {behavior}")


def check_ephem_source_strictness(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "ephem_source_strictness"
    jd = 2447892.794444
    # Sun/Moon/Mars are file-backed bodies; the lunar nodes are analytic
    # in Swiss Ephemeris and need no .se1 file, so do not use planet 7
    # here to prove that a missing ephemeris path trips the strict gate.
    planets = (0, 1, 2)
    commands = [f"M {jd:.9f} {planet}" for planet in planets]
    try:
        outputs = run_probe(edge_bin, ephe_dir, commands, timeout=120)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe M run", False, str(exc))
        return
    for planet, line in zip(planets, outputs):
        parts = line.split("\t")
        ok = len(parts) >= 4 and parts[1] == "err" and parts[2] == "moshier"
        relaxed_ok = False
        if len(parts) >= 4:
            try:
                val = float(parts[3])
                relaxed_ok = is_finite_num(val) and 0.0 <= val < 360.0
            except ValueError:
                pass
        strict_msg_ok = len(parts) >= 5 and (
            "Moshier" in parts[4] or "SEFLG" in parts[4] or "source" in parts[4].lower()
        )
        matrix.check(
            section, f"missing-path strict gate planet={planet}",
            ok and relaxed_ok and strict_msg_ok, f"got={line!r}",
        )
        matrix.check(
            section, f"missing-path relaxed fallback planet={planet}",
            relaxed_ok, f"got={line!r}",
        )


# ---------------------------------------------------------------------------
# Polar / high latitude checks
# ---------------------------------------------------------------------------

def check_polar_high_lat(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "polar_high_latitude"
    polar_cases = [
        ("Svalbard summer polar day", "21/06/2024", "12:00", 78.2232, 15.6267, 2.0),
        ("Svalbard winter polar night", "21/12/2024", "12:00", 78.2232, 15.6267, 1.0),
        ("McMurdo winter polar night", "21/06/2024", "12:00", -77.8419, 166.6863, 12.0),
        ("McMurdo summer polar day", "21/12/2024", "12:00", -77.8419, 166.6863, 13.0),
    ]
    high_lat = ("Tromso equinox", "20/03/2024", "12:00", 69.6492, 18.9553, 1.0)
    chart_cases = [
        ("Svalbard summer chart", "21/06/2024", "12:00", 78.2232, 15.6267, 2.0),
        ("McMurdo summer chart", "21/12/2024", "12:00", -77.8419, 166.6863, 13.0),
        ("Tromso equinox chart", "20/03/2024", "12:00", 69.6492, 18.9553, 1.0),
    ]
    p_cmds = [
        f"P {d} {t} {lat} {lon} {tz}"
        for (_label, d, t, lat, lon, tz) in polar_cases + [high_lat]
    ]
    c_cmds = [f"C {d} {t} {lat} {lon} {tz}" for (_label, d, t, lat, lon, tz) in chart_cases]
    try:
        p_outputs = run_probe(edge_bin, ephe_dir, p_cmds, timeout=180)
        c_outputs = run_probe(edge_bin, ephe_dir, c_cmds, timeout=180)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe polar run", False, str(exc))
        return

    for (label, date_s, time_s, _lat, _lon, _tz), line in zip(polar_cases, p_outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(
            section, f"{label}: response ok",
            kind == "P" and status == "ok", f"got={line[:500]!r}",
        )
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        basic = check_basic_panchanga_fields(obj, date_s, time_s)
        matrix.check(section, f"{label}: basic indices/echo", not basic, "; ".join(basic))

        sun_ok = (
            obj.get("sunrise") is None and isinstance(obj.get("sunrise_error"), str)
            and bool(obj["sunrise_error"].strip())
            and obj.get("sunset") is None and isinstance(obj.get("sunset_error"), str)
            and bool(obj["sunset_error"].strip())
        )
        matrix.check(section, f"{label}: sunrise/sunset null + error", sun_ok,
                     f"sunrise={obj.get('sunrise')!r} err={obj.get('sunrise_error')!r} "
                     f"sunset={obj.get('sunset')!r} err={obj.get('sunset_error')!r}")

        moon_ok = True
        details = []
        for key, errkey in (("moonrise", "moonrise_error"), ("moonset", "moonset_error")):
            val, err = obj.get(key), obj.get(errkey)
            if val is None:
                if not (isinstance(err, str) and err.strip()):
                    moon_ok = False
                    details.append(f"{key} null without {errkey}")
            else:
                if not is_hms(val) or val == "00:00:00" or err:
                    moon_ok = False
                    details.append(f"{key}={val!r} err={err!r}")
        matrix.check(section, f"{label}: moon event consistency", moon_ok, "; ".join(details))

        abhijit_ok = (
            obj.get("abhijit_muhurta") is None
            and isinstance(obj.get("abhijit_error"), str) and bool(obj["abhijit_error"].strip())
        )
        matrix.check(section, f"{label}: abhijit null + error", abhijit_ok,
                     f"abhijit={obj.get('abhijit_muhurta')!r} err={obj.get('abhijit_error')!r}")

        kw = obj.get("kaala_windows")
        kw_ok = (
            isinstance(kw, dict)
            and all(kw.get(k) == [None, None]
                    for k in ("rahu_kaalam", "yamagandam", "gulikai"))
            and isinstance(obj.get("kaala_windows_error"), str)
            and bool(obj["kaala_windows_error"].strip())
        )
        matrix.check(section, f"{label}: kaala windows null + error", kw_ok,
                     f"kaala_windows={kw!r} err={obj.get('kaala_windows_error')!r}")

        limbs_ok = (
            obj.get("vedic_time") is None
            and isinstance(obj.get("vedic_time_error"), str) and bool(obj["vedic_time_error"].strip())
            and obj.get("lunar_month") is None
            and isinstance(obj.get("lunar_month_error"), str) and bool(obj["lunar_month_error"].strip())
            and obj.get("karana_raw") is None
            and isinstance(obj.get("karana_error"), str) and bool(obj["karana_error"].strip())
            and obj.get("durmuhurtam") == []
            and isinstance(obj.get("durmuhurtam_error"), str) and bool(obj["durmuhurtam_error"].strip())
            and obj.get("shubha_hora") == []
            and isinstance(obj.get("shubha_hora_error"), str) and bool(obj["shubha_hora_error"].strip())
            and obj.get("gauri_choghadiya") is None
            and isinstance(obj.get("gauri_choghadiya_error"), str)
            and bool(obj["gauri_choghadiya_error"].strip())
            and obj.get("choghadiya") is None
            and isinstance(obj.get("choghadiya_error"), str) and bool(obj["choghadiya_error"].strip())
        )
        matrix.check(
            section, f"{label}: dependent limbs null/empty + errors", limbs_ok,
            "vedic_time/lunar_month/karana/durmuhurtam/shubha_hora/gauri/choghadiya",
        )

        # No fabricated zeros / sentinel times in the absent limb fields.
        sentinel_ok = (
            obj.get("sunrise") != "00:00:00"
            and obj.get("sunset") != "00:00:00"
            and obj.get("moonrise") != "00:00:00"
            and obj.get("moonset") != "00:00:00"
        )
        matrix.check(section, f"{label}: no sentinel 00:00:00", sentinel_ok,
                     f"sunrise={obj.get('sunrise')!r} sunset={obj.get('sunset')!r}")

    # High-latitude non-polar date should retain complete limbs.
    label, date_s, time_s, _lat, _lon, _tz = high_lat
    kind, status, payload = parse_p_or_c(p_outputs[-1])
    ok = matrix.check(section, f"{label}: response ok", kind == "P" and status == "ok",
                      f"got={p_outputs[-1][:500]!r}")
    if ok:
        obj = payload
        assert isinstance(obj, dict)
        basic = check_basic_panchanga_fields(obj, date_s, time_s)
        matrix.check(section, f"{label}: basic indices/echo", not basic, "; ".join(basic))
        full_ok = (
            is_hms(obj.get("sunrise")) and obj.get("sunrise") != "00:00:00"
            and is_hms(obj.get("sunset")) and obj.get("sunset") != "00:00:00"
            and not obj.get("sunrise_error") and not obj.get("sunset_error")
            and is_hms(obj.get("moonrise")) and is_hms(obj.get("moonset"))
            and isinstance(obj.get("abhijit_muhurta"), list)
            and len(obj["abhijit_muhurta"]) == 2
            and all(is_hms(x) for x in obj["abhijit_muhurta"])
            and isinstance(obj.get("kaala_windows"), dict)
            and all(isinstance(v, list) and len(v) == 2 and all(is_hms(x) for x in v)
                    for v in obj["kaala_windows"].values())
            and isinstance(obj.get("vedic_time"), dict)
            and isinstance(obj.get("lunar_month"), dict)
            and isinstance(obj.get("karana_raw"), list) and len(obj["karana_raw"]) == 3
            and obj.get("karana_raw")[0] == obj["karana"]["index"]
            and len(obj.get("durmuhurtam", [])) >= 2
            and len(obj.get("shubha_hora", [])) == 24
        )
        matrix.check(section, f"{label}: full high-latitude limbs", full_ok,
                     f"sunrise={obj.get('sunrise')!r} sunset={obj.get('sunset')!r} "
                     f"shubha={len(obj.get('shubha_hora', []))}")
        gauri = obj.get("gauri_choghadiya")
        chog = obj.get("choghadiya")
        matrix.check(
            section, f"{label}: choghadiya tables complete",
            isinstance(gauri, dict) and len(gauri.get("day", [])) == 8
            and len(gauri.get("night", [])) == 8
            and isinstance(chog, dict) and len(chog.get("day", [])) == 8
            and len(chog.get("night", [])) == 8
            and isinstance(chog.get("current"), dict),
            f"gauri={type(gauri).__name__} chog={type(chog).__name__}",
        )

    for (label, date_s, time_s, lat, lon, tz), line in zip(chart_cases, c_outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: response ok", kind == "C" and status == "ok",
                          f"got={line[:500]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        asc = obj.get("ascendant") or {}
        planets = obj.get("planets") or []
        houses = obj.get("houses") or []
        loc = obj.get("location") or {}
        check_ok = (
            obj.get("birth_date") == date_s
            and obj.get("birth_time") == time_s
            and loc.get("lat") == lat and loc.get("lon") == lon
            and abs(float(loc.get("tz", 1e9)) - tz) < 1e-12
            and is_finite_num(asc.get("degree")) and 0.0 <= float(asc["degree"]) < 360.0
            and asc.get("sign") in SIGN_CODES
            and isinstance(planets, list) and len(planets) == 9
            and all(is_finite_num(p.get("full_degree"))
                    and 0.0 <= float(p["full_degree"]) < 360.0 for p in planets)
            and [p.get("name") for p in planets] == PLANET_NAMES
            and isinstance(houses, list) and len(houses) == 12
            and [h.get("number") for h in houses] == list(range(1, 13))
        )
        matrix.check(section, f"{label}: finite ascendant/planets/houses", check_ok,
                     f"asc={asc!r} loc={loc!r}")


# ---------------------------------------------------------------------------
# Timezone / DST checks
# ---------------------------------------------------------------------------

def check_timezone_dst(
    matrix: Matrix, edge_bin: Path, ephe_dir: Path, ephe_available: bool = True
) -> None:
    section = "timezone_dst"
    valid_cases = [
        ("Delhi vector +5:30", "01/01/1990", "12:34:00", 28.6139, 77.209, 5.5),
        ("Mumbai leap-day vector +5:30", "29/02/2000", "23:59:00", 19.076, 72.8777, 5.5),
        ("Sydney DST vector +11", "31/12/2025", "18:45:00", -33.8688, 151.2093, 11.0),
        ("India midnight rollover +5:30", "15/08/2024", "00:30:00", 28.6139, 77.209, 5.5),
        ("Nepal quarter-hour +5:45", "01/01/2024", "23:50:00", 27.7172, 85.324, 5.75),
        ("Chatham quarter-hour +12:45", "01/01/2024", "00:10:00", -43.95, -176.55, 12.75),
        ("Newfoundland half-hour -3:30", "01/07/2024", "00:05:00", 47.5615, -52.7126, -3.5),
        ("NY spring-forward before (-5)", "10/03/2024", "01:30:00", 40.7128, -74.006, -5.0),
        ("NY spring-forward after (-4)", "10/03/2024", "03:30:00", 40.7128, -74.006, -4.0),
        ("NY fall-overlap EDT (-4)", "03/11/2024", "01:30:00", 40.7128, -74.006, -4.0),
        ("NY fall-overlap EST (-5)", "03/11/2024", "01:30:00", 40.7128, -74.006, -5.0),
        ("Sydney fall-overlap AEDT (+11)", "07/04/2024", "02:30:00", -33.8688, 151.2093, 11.0),
        ("Sydney fall-overlap AEST (+10)", "07/04/2024", "02:30:00", -33.8688, 151.2093, 10.0),
        ("Sydney spring-gap choice +10", "06/10/2024", "02:30:00", -33.8688, 151.2093, 10.0),
        ("Sydney spring-gap choice +11", "06/10/2024", "02:30:00", -33.8688, 151.2093, 11.0),
        ("offset min -12", "01/01/2024", "12:00:00", 0.0, -180.0, -12.0),
        ("offset max +14", "01/01/2024", "12:00:00", 0.0, -180.0, 14.0),
        ("antimeridian 1800 start +14", "01/01/1800", "00:30:00", -16.5, 179.9, 14.0),
        ("antimeridian 2399 end -12", "31/12/2399", "23:30:00", -16.5, 179.9, -12.0),
    ]
    t_cmds = [f"T {d} {t} {lat} {lon} {tz}" for (_l, d, t, lat, lon, tz) in valid_cases]
    # Invalid inputs and missing timezone.
    invalid_cases = [
        ("missing timezone", "T 01/01/2024 12:00 28.6139 77.209 none",
         "timezone_offset_hours"),
        ("tz too high", "T 01/01/2024 12:00 28.6139 77.209 14.5",
         "between -12 and 14"),
        ("tz too low", "T 01/01/2024 12:00 28.6139 77.209 -12.25",
         "between -12 and 14"),
        ("invalid non-leap century date", "T 29/02/1900 12:00 51.5 -0.1 0",
         "invalid calendar date"),
    ]
    try:
        t_outputs = run_probe(edge_bin, ephe_dir, t_cmds + [c[1] for c in invalid_cases], timeout=120)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe T run", False, str(exc))
        return

    for case, line in zip(valid_cases, t_outputs[:len(valid_cases)]):
        label, date_s, time_s, _lat, _lon, tz = case
        status, data = parse_t(line)
        if not matrix.check(section, f"{label}: accepted", status == "ok", f"got={line!r}"):
            continue
        assert isinstance(data, dict)
        jd_local_exp, year_exp, month_exp, day_exp, frac_exp = jd_local_ref(date_s, time_s)
        jd_ut_exp = jd_local_exp - tz / 24.0
        numeric_ok = (
            abs(data["jd_local"] - jd_local_exp) <= 1e-9
            and abs(data["jd_ut"] - jd_ut_exp) <= 1e-9
            and abs(data["frac_hour"] - frac_exp) <= 1e-9
            and abs(data["tz"] - tz) <= 1e-12
        )
        matrix.check(
            section, f"{label}: explicit-offset JD arithmetic",
            numeric_ok,
            f"got={data!r} expected jd_local={jd_local_exp:.12f} jd_ut={jd_ut_exp:.12f} "
            f"frac={frac_exp:.12f} tz={tz}",
        )
        matrix.check(
            section, f"{label}: local date components",
            (data["year"], data["month"], data["day"]) == (year_exp, month_exp, day_exp),
            f"got={(data['year'], data['month'], data['day'])} "
            f"expected={(year_exp, month_exp, day_exp)}",
        )

    for (label, _cmd, needle), line in zip(invalid_cases, t_outputs[len(valid_cases):]):
        status, data = parse_t(line)
        code, detail = data if status == "err" and isinstance(data, tuple) else (None, str(data))
        matrix.check(
            section, f"{label}: 422 validation error",
            status == "err" and code == 422 and needle in str(detail),
            f"got={line!r}",
        )

    if not ephe_available:
        matrix.skip(section, "ephemeris files missing (explicit-offset T checks ran; P/C DST checks skipped)")
        return

    # API panchanga/chart echo and local-date invariants across DST transitions.
    p_cases = [
        ("NY spring before", "10/03/2024", "01:30", 40.7128, -74.006, -5.0),
        ("NY spring after", "10/03/2024", "03:30", 40.7128, -74.006, -4.0),
        ("NY fall EDT", "03/11/2024", "01:30", 40.7128, -74.006, -4.0),
        ("NY fall EST", "03/11/2024", "01:30", 40.7128, -74.006, -5.0),
        ("Sydney fall AEDT", "07/04/2024", "02:30", -33.8688, 151.2093, 11.0),
        ("Sydney fall AEST", "07/04/2024", "02:30", -33.8688, 151.2093, 10.0),
        ("Sydney spring +10", "06/10/2024", "02:30", -33.8688, 151.2093, 10.0),
        ("Sydney spring +11", "06/10/2024", "02:30", -33.8688, 151.2093, 11.0),
        ("Chatham +12:45 echo", "01/01/2024", "00:10", -43.95, -176.55, 12.75),
    ]
    c_cases = [
        ("chart NY spring -5", "10/03/2024", "01:30", 40.7128, -74.006, -5.0),
        ("chart NY fall -5", "03/11/2024", "01:30", 40.7128, -74.006, -5.0),
        ("chart Chatham +12:45", "01/01/2024", "00:10", -43.95, -176.55, 12.75),
    ]
    p_cmds = [f"P {d} {t} {lat} {lon} {tz}" for (_l, d, t, lat, lon, tz) in p_cases]
    c_cmds = [f"C {d} {t} {lat} {lon} {tz}" for (_l, d, t, lat, lon, tz) in c_cases]
    try:
        p_outputs = run_probe(edge_bin, ephe_dir, p_cmds, timeout=180)
        c_outputs = run_probe(edge_bin, ephe_dir, c_cmds, timeout=180)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe DST API run", False, str(exc))
        return
    p_objs: dict[str, dict] = {}
    for (label, date_s, time_s, _lat, _lon, _tz), line in zip(p_cases, p_outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: panchanga ok", kind == "P" and status == "ok",
                          f"got={line[:400]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        p_objs[label] = obj
        basic = check_basic_panchanga_fields(obj, date_s, time_s)
        matrix.check(section, f"{label}: panchanga indices/echo", not basic, "; ".join(basic))
        matrix.check(
            section, f"{label}: sunrise/sunset present",
            is_hms(obj.get("sunrise")) and is_hms(obj.get("sunset"))
            and not obj.get("sunrise_error") and not obj.get("sunset_error"),
            f"sunrise={obj.get('sunrise')!r} sunset={obj.get('sunset')!r}",
        )
    # The API takes a fixed numeric offset (no hidden tzdb). For the same
    # local date/place on either side of a DST overlap/gap, sunrise/sunset
    # must be the same physical UT event, so (local clock - offset) mod 24
    # must agree even though the displayed local clock differs.
    tz_by_label = {case[0]: case[5] for case in p_cases}

    def hms_hours(value: object) -> float | None:
        if not is_hms(value):
            return None
        h, m, s = (int(x) for x in str(value).split(":"))
        return h + m / 60.0 + s / 3600.0

    def circular_hours_diff(a: float, b: float) -> float:
        return abs((a - b + 12.0) % 24.0 - 12.0)

    for left, right, label in [
        ("NY spring before", "NY spring after", "NY spring local day"),
        ("NY fall EDT", "NY fall EST", "NY fall overlap local day"),
        ("Sydney fall AEDT", "Sydney fall AEST", "Sydney fall local day"),
        ("Sydney spring +10", "Sydney spring +11", "Sydney spring local day"),
    ]:
        if left in p_objs and right in p_objs:
            a, b = p_objs[left], p_objs[right]
            ok = True
            detail = []
            for key in ("sunrise", "sunset"):
                ha, hb = hms_hours(a.get(key)), hms_hours(b.get(key))
                if ha is None or hb is None:
                    ok = False
                    detail.append(f"{key} missing")
                    continue
                ut_a = (ha - tz_by_label[left]) % 24.0
                ut_b = (hb - tz_by_label[right]) % 24.0
                # Formatting rounds to whole seconds; allow 1 second of
                # rounding slack after subtracting the offset.
                if circular_hours_diff(ut_a, ut_b) > 1.0 / 3600.0 + 1e-9:
                    ok = False
                detail.append(f"{key} UT {ut_a:.4f}h vs {ut_b:.4f}h")
            matrix.check(
                section, f"{label}: same physical sunrise/sunset across offset choice",
                ok, "; ".join(detail),
            )

    for (label, date_s, time_s, lat, lon, tz), line in zip(c_cases, c_outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: chart ok", kind == "C" and status == "ok",
                          f"got={line[:400]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        loc = obj.get("location") or {}
        matrix.check(
            section, f"{label}: explicit offset echoed exactly",
            abs(float(loc.get("tz", 1e9)) - tz) <= 1e-12
            and loc.get("lat") == lat and loc.get("lon") == lon
            and obj.get("birth_date") == date_s and obj.get("birth_time") == time_s,
            f"location={loc!r} birth={obj.get('birth_date')!r} {obj.get('birth_time')!r}",
        )


def check_fuzz_timezone(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "fuzz_timezone_dst"
    rng = random.Random(FUZZ_SEED_TZ)
    cases = []
    for i in range(200):
        ordinal = rng.randint(date(1800, 1, 1).toordinal(), date(2399, 12, 31).toordinal())
        d = date.fromordinal(ordinal)
        hh = rng.randrange(24)
        mm = rng.choice([0, 15, 30, 45, rng.randrange(60)])
        ss = rng.choice([0, 0, rng.randrange(60)])
        date_s = f"{d.day:02d}/{d.month:02d}/{d.year:04d}"
        time_s = f"{hh:02d}:{mm:02d}:{ss:02d}"
        lat = rng.uniform(-89.0, 89.0)
        lon = rng.uniform(-179.999, 180.0)
        # quarter-hour grid from -12 to +14
        tz = -12.0 + 0.25 * rng.randrange(0, 105)
        cases.append((f"fuzz#{i}", date_s, time_s, lat, lon, tz))
    cmds = [f"T {d} {t} {lat:.6f} {lon:.6f} {tz}" for (_l, d, t, lat, lon, tz) in cases]
    try:
        outputs = run_probe(edge_bin, ephe_dir, cmds, timeout=120)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe fuzz T run", False, str(exc))
        return
    for ((label, date_s, time_s, _lat, _lon, tz), line) in zip(cases, outputs):
        status, data = parse_t(line)
        if not matrix.check(section, f"{label}: accepted", status == "ok", f"got={line!r}"):
            continue
        assert isinstance(data, dict)
        jd_local_exp, year_exp, month_exp, day_exp, frac_exp = jd_local_ref(date_s, time_s)
        jd_ut_exp = jd_local_exp - tz / 24.0
        ok = (
            abs(data["jd_local"] - jd_local_exp) <= 1e-9
            and abs(data["jd_ut"] - jd_ut_exp) <= 1e-9
            and abs(data["frac_hour"] - frac_exp) <= 1e-9
            and (data["year"], data["month"], data["day"]) == (year_exp, month_exp, day_exp)
            and abs(data["tz"] - tz) <= 1e-12
        )
        matrix.check(section, f"{label}: offset arithmetic {date_s} {time_s} tz={tz}",
                     ok, f"got={data!r} expected jd_local={jd_local_exp:.12f} "
                     f"jd_ut={jd_ut_exp:.12f}")


# ---------------------------------------------------------------------------
# Date-boundary panchanga, existing vectors, physical fuzz
# ---------------------------------------------------------------------------

def check_date_boundary_panchanga(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "date_boundary_panchanga"
    cases = [
        ("1800-01-01 Delhi", "01/01/1800", "12:00", 28.6139, 77.209, 5.5, True),
        ("2399-12-31 Delhi", "31/12/2399", "12:00", 28.6139, 77.209, 5.5, True),
        ("1800 local +14 crosses UT start", "01/01/1800", "00:30", -16.5, 179.9, 14.0, False),
        ("2399 local -12 crosses UT end", "31/12/2399", "23:30", -16.5, 179.9, -12.0, False),
        ("1900-02-28 non-leap century", "28/02/1900", "12:00", 51.5074, -0.1278, 0.0, True),
        ("1900-03-01 after non-leap Feb", "01/03/1900", "12:00", 51.5074, -0.1278, 0.0, True),
        ("2100-02-28 non-leap century", "28/02/2100", "12:00", 51.5074, -0.1278, 0.0, True),
        ("2100-03-01 after non-leap Feb", "01/03/2100", "12:00", 51.5074, -0.1278, 0.0, True),
        ("2000-02-29 leap day", "29/02/2000", "23:59", 19.076, 72.8777, 5.5, True),
        ("2000-01-01 Y2K", "01/01/2000", "00:00", 51.5074, -0.1278, 0.0, True),
    ]
    cmds = [f"P {d} {t} {lat} {lon} {tz}" for (_l, d, t, lat, lon, tz, _req) in cases]
    try:
        outputs = run_probe(edge_bin, ephe_dir, cmds, timeout=180)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe boundary P run", False, str(exc))
        return
    for (label, date_s, time_s, _lat, _lon, _tz, require_sun), line in zip(cases, outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: response ok", kind == "P" and status == "ok",
                          f"got={line[:500]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        basic = check_basic_panchanga_fields(obj, date_s, time_s)
        matrix.check(section, f"{label}: basic indices/echo", not basic, "; ".join(basic))
        if require_sun:
            matrix.check(
                section, f"{label}: sunrise/sunset present",
                is_hms(obj.get("sunrise")) and is_hms(obj.get("sunset"))
                and obj.get("sunrise") != "00:00:00" and obj.get("sunset") != "00:00:00"
                and not obj.get("sunrise_error") and not obj.get("sunset_error"),
                f"sunrise={obj.get('sunrise')!r} sunset={obj.get('sunset')!r} "
                f"errs={obj.get('sunrise_error')!r}/{obj.get('sunset_error')!r}",
            )
        else:
            for key, errkey in (("sunrise", "sunrise_error"), ("sunset", "sunset_error")):
                val, err = obj.get(key), obj.get(errkey)
                good = (val is None and bool(err)) or (is_hms(val) and val != "00:00:00")
                matrix.check(section, f"{label}: {key} null-or-valid", good,
                             f"{key}={val!r} {errkey}={err!r}")


def check_vector_regressions(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "vector_regressions"
    with open(ROOT / "parity" / "panchanga_vectors.json", encoding="utf-8") as fh:
        pan_samples = json.load(fh)["samples"]
    with open(ROOT / "parity" / "chart_vectors.json", encoding="utf-8") as fh:
        chart_samples = json.load(fh)["samples"]
    p_cmds = []
    for s in pan_samples:
        b = s["birth"]
        p_cmds.append(
            f"P {b['date']} {b['time']} {b['lat']} {b['lon']} {b['timezone_offset_hours']}"
        )
    c_cmds = []
    for s in chart_samples:
        b = s["birth"]
        c_cmds.append(
            f"C {b['date']} {b['time']} {b['lat']} {b['lon']} {b['timezone_offset_hours']}"
        )
    try:
        p_outputs = run_probe(edge_bin, ephe_dir, p_cmds, timeout=180)
        c_outputs = run_probe(edge_bin, ephe_dir, c_cmds, timeout=180)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe vector run", False, str(exc))
        return
    for s, line in zip(pan_samples, p_outputs):
        label = s["label"]
        b = s["birth"]
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: panchanga ok", kind == "P" and status == "ok",
                          f"got={line[:400]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        expected_tithi = int(s["tithi_raw"][0])
        expected_yoga = int(s["yoga_raw"][0])
        expected_karana = int(s["karana_raw"][0])
        expected_nak = int(s["nakshatra_raw"][0])
        expected_pada = int(s["nakshatra_raw"][1])
        ok_indices = (
            obj.get("tithi", {}).get("index") == expected_tithi
            and obj.get("yoga", {}).get("index") == expected_yoga
            and obj.get("karana", {}).get("index") == expected_karana
            and isinstance(obj.get("karana_raw"), list)
            and obj["karana_raw"][0] == expected_karana
            and obj.get("nakshatra", {}).get("index") == expected_nak
            and obj.get("nakshatra", {}).get("pada") == expected_pada
        )
        matrix.check(section, f"{label}: tithi/yoga/karana/nakshatra match vector",
                     ok_indices, f"got indices={obj.get('tithi')}/{obj.get('yoga')}/"
                     f"{obj.get('karana')}/{obj.get('nakshatra')} expected="
                     f"{expected_tithi}/{expected_yoga}/{expected_karana}/{expected_nak},{expected_pada}")
        ok_sun = (
            obj.get("sunrise") == s["sunrise_raw"][1]
            and obj.get("sunset") == s["sunset_raw"][1]
            and obj.get("date") == b["date"] and obj.get("time") == b["time"]
        )
        matrix.check(section, f"{label}: sunrise/sunset/date/time match vector",
                     ok_sun, f"sunrise={obj.get('sunrise')!r}/{s['sunrise_raw'][1]!r} "
                     f"sunset={obj.get('sunset')!r}/{s['sunset_raw'][1]!r}")

    for s, line in zip(chart_samples, c_outputs):
        label = s["label"]
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: chart ok", kind == "C" and status == "ok",
                          f"got={line[:400]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        asc_deg = float((obj.get("ascendant") or {}).get("degree", float("nan")))
        exp_lagna = float(s["lagna_deg"])
        diff = min((asc_deg - exp_lagna) % 360.0, (exp_lagna - asc_deg) % 360.0)
        matrix.check(section, f"{label}: ascendant matches vector",
                     is_finite_num(asc_deg) and diff <= 1e-6,
                     f"got={asc_deg} expected={exp_lagna} diff={diff}")
        planets = obj.get("planets") or []
        pos = [p for p in s["positions"] if p[0] != "L"]
        pos_by_idx = {int(p[0]): p[1] for p in pos}
        max_diff = 0.0
        ok_planets = len(planets) == 9
        if ok_planets:
            for pid, name in enumerate(PLANET_NAMES):
                p = planets[pid]
                if p.get("name") != name:
                    ok_planets = False
                    break
                sign_idx, deg_in_sign = pos_by_idx[pid]
                exp_lon = (int(sign_idx) * 30.0 + float(deg_in_sign)) % 360.0
                got_lon = float(p.get("full_degree", float("nan")))
                d = min((got_lon - exp_lon) % 360.0, (exp_lon - got_lon) % 360.0)
                max_diff = max(max_diff, d)
                if not is_finite_num(got_lon) or d > 1e-6:
                    ok_planets = False
        matrix.check(section, f"{label}: planet positions match vector",
                     ok_planets and max_diff <= 1e-6,
                     f"ok={ok_planets} max_diff={max_diff}")


def check_fuzz_physical(matrix: Matrix, edge_bin: Path, ephe_dir: Path) -> None:
    section = "fuzz_physical"
    rng = random.Random(FUZZ_SEED_PHYSICAL)
    cases = []
    for i in range(12):
        ordinal = rng.randint(date(1800, 1, 1).toordinal(), date(2399, 12, 31).toordinal())
        d = date.fromordinal(ordinal)
        hh = rng.randrange(24)
        mm = rng.randrange(60)
        date_s = f"{d.day:02d}/{d.month:02d}/{d.year:04d}"
        time_s = f"{hh:02d}:{mm:02d}"
        lat = rng.uniform(-55.0, 55.0)
        lon = rng.uniform(-179.9, 179.9)
        tz = -12.0 + 0.25 * rng.randrange(0, 105)
        cases.append((f"fuzzP#{i}", date_s, time_s, lat, lon, tz))
    p_cmds = [f"P {d} {t} {lat:.6f} {lon:.6f} {tz}" for (_l, d, t, lat, lon, tz) in cases]
    c_cases = []
    for i in range(4):
        ordinal = rng.randint(date(1800, 1, 1).toordinal(), date(2399, 12, 31).toordinal())
        d = date.fromordinal(ordinal)
        hh = rng.randrange(24)
        mm = rng.randrange(60)
        date_s = f"{d.day:02d}/{d.month:02d}/{d.year:04d}"
        time_s = f"{hh:02d}:{mm:02d}"
        lat = rng.uniform(-55.0, 55.0)
        lon = rng.uniform(-179.9, 179.9)
        tz = -12.0 + 0.25 * rng.randrange(0, 105)
        c_cases.append((f"fuzzC#{i}", date_s, time_s, lat, lon, tz))
    c_cmds = [f"C {d} {t} {lat:.6f} {lon:.6f} {tz}" for (_l, d, t, lat, lon, tz) in c_cases]
    try:
        p_outputs = run_probe(edge_bin, ephe_dir, p_cmds, timeout=180)
        c_outputs = run_probe(edge_bin, ephe_dir, c_cmds, timeout=180)
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe physical fuzz run", False, str(exc))
        return

    first_p_obj = None
    for (label, date_s, time_s, _lat, _lon, _tz), line in zip(cases, p_outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: response ok", kind == "P" and status == "ok",
                          f"got={line[:400]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        if first_p_obj is None:
            first_p_obj = obj
        basic = check_basic_panchanga_fields(obj, date_s, time_s)
        matrix.check(section, f"{label}: indices/echo", not basic, "; ".join(basic))
        full_ok = (
            is_hms(obj.get("sunrise")) and obj.get("sunrise") != "00:00:00"
            and is_hms(obj.get("sunset")) and obj.get("sunset") != "00:00:00"
            and is_hms(obj.get("moonrise")) and is_hms(obj.get("moonset"))
            and not obj.get("sunrise_error") and not obj.get("sunset_error")
            and not obj.get("lunar_month_error") and isinstance(obj.get("lunar_month"), dict)
            and isinstance(obj.get("karana_raw"), list) and len(obj["karana_raw"]) == 3
        )
        matrix.check(section, f"{label}: full non-polar limbs", full_ok,
                     f"sunrise={obj.get('sunrise')!r} sunset={obj.get('sunset')!r} "
                     f"moonrise={obj.get('moonrise')!r} moonset={obj.get('moonset')!r}")

    first_c_obj = None
    for (label, date_s, time_s, lat, lon, tz), line in zip(c_cases, c_outputs):
        kind, status, payload = parse_p_or_c(line)
        ok = matrix.check(section, f"{label}: response ok", kind == "C" and status == "ok",
                          f"got={line[:400]!r}")
        if not ok:
            continue
        obj = payload
        assert isinstance(obj, dict)
        if first_c_obj is None:
            first_c_obj = obj
        asc = obj.get("ascendant") or {}
        loc = obj.get("location") or {}
        planets = obj.get("planets") or []
        check_ok = (
            is_finite_num(asc.get("degree")) and 0.0 <= float(asc["degree"]) < 360.0
            and len(planets) == 9
            and all(is_finite_num(p.get("full_degree")) for p in planets)
            and obj.get("birth_date") == date_s and obj.get("birth_time") == time_s
            and abs(float(loc.get("tz", 1e9)) - tz) <= 1e-12
        )
        matrix.check(section, f"{label}: finite chart + echo", check_ok,
                     f"asc={asc!r} loc={loc!r}")

    # Repeat first P/C request through a fresh query to confirm determinism.
    try:
        p_repeat = run_probe(edge_bin, ephe_dir, [p_cmds[0]], timeout=120)
        c_repeat = run_probe(edge_bin, ephe_dir, [c_cmds[0]], timeout=120)
        if first_p_obj is not None:
            _, status, payload = parse_p_or_c(p_repeat[0])
            matrix.check(section, "fuzzP#0 deterministic repeat",
                         status == "ok" and payload == first_p_obj,
                         f"status={status} equal={payload == first_p_obj}")
        if first_c_obj is not None:
            _, status, payload = parse_p_or_c(c_repeat[0])
            matrix.check(section, "fuzzC#0 deterministic repeat",
                         status == "ok" and payload == first_c_obj,
                         f"status={status} equal={payload == first_c_obj}")
    except Exception as exc:  # noqa: BLE001
        matrix.check(section, "edge_probe fuzz repeat", False, str(exc))


# ---------------------------------------------------------------------------
# Main
# ---------------------------------------------------------------------------

def main() -> int:
    matrix = Matrix()
    print(f"Edge-case matrix: fuzz seeds {FUZZ_SEED}, {FUZZ_SEED_PHYSICAL}, {FUZZ_SEED_TZ}")

    # Exact arithmetic tools.
    exact_bin, exact_err = ensure_example(
        "jyotish-core", "exact_dump", EXACT_BIN_CANDIDATES, timeout=180
    )
    edge_bin, edge_err = ensure_example(
        "jyotish-api", "edge_probe", EDGE_BIN_CANDIDATES, timeout=240
    )
    if exact_bin is None:
        matrix.note(f"exact_dump unavailable: {exact_err}")
    if edge_bin is None:
        matrix.note(f"edge_probe unavailable: {edge_err}")
    ephe_dir = resolve_ephe_dir(matrix)
    if ephe_dir is None:
        matrix.skip(
            "ephemeris",
            "sepl_18.se1/semo_18.se1 not found via JHORA_EPHE_DIR/EPHE_DIR/EPHE_PATH or repo ephe/",
        )

    varga_cases, nak_cases, panch_cases, balance_cases, jdn_cases = build_exact_cases()
    check_exact_tools(
        matrix, exact_bin, edge_bin, varga_cases, nak_cases, panch_cases,
        balance_cases, jdn_cases,
    )

    if edge_bin is not None:
        probe_ephe = ephe_dir if ephe_dir is not None else (ROOT / "ephe")
        # tz/offset arithmetic in parse_birth needs no ephemeris files.
        check_timezone_dst(matrix, edge_bin, probe_ephe, ephe_available=ephe_dir is not None)
        check_fuzz_timezone(matrix, edge_bin, probe_ephe)

    if ephe_dir is None:
        for sec in (
            "ephem_range_boundaries", "ephem_source_strictness",
            "polar_high_latitude", "date_boundary_panchanga",
            "vector_regressions", "fuzz_physical",
        ):
            matrix.skip(sec, "ephemeris files missing")
    elif edge_bin is not None:
        check_ephem_range(matrix, edge_bin, ephe_dir)
        check_ephem_source_strictness(matrix, edge_bin, ephe_dir)
        check_polar_high_lat(matrix, edge_bin, ephe_dir)
        check_date_boundary_panchanga(matrix, edge_bin, ephe_dir)
        check_vector_regressions(matrix, edge_bin, ephe_dir)
        check_fuzz_physical(matrix, edge_bin, ephe_dir)

    if edge_bin is None:
        for sec in (
            "ephem_range_boundaries", "ephem_source_strictness",
            "polar_high_latitude", "timezone_dst",
            "date_boundary_panchanga", "vector_regressions",
            "fuzz_physical", "fuzz_timezone_dst",
        ):
            matrix.skip(sec, "edge_probe example binary unavailable")

    return matrix.print_summary()


if __name__ == "__main__":
    sys.exit(main())
