"""Independent Module-3 numeric parity: jyotish-ephem (Rust/sweph-sys) vs
pyswisseph (Python oracle), both with the PyJHora .se1 ephemeris files.

Oracle side: ephe path set to the PyJHora-HF-Space data dir, Lahiri sidereal
mode, JD 2447892.794444, flags FLG_SWIEPH|FLG_TRUEPOS|FLG_SPEED|FLG_SIDEREAL.
Also computes the Sun with plain FLG_SWIEPH|FLG_SIDEREAL to confirm the
~0.0058 deg light-time delta that FLG_TRUEPOS removes.

Rust side: spawns
  cargo run -q -p jyotish-ephem --example parity_ephem
and queries planet ids 0..8 (0 Sun, 1 Moon, 2 Mars, 3 Mercury, 4 Jupiter,
5 Venus, 6 Saturn, 7 Rahu/mean node, 8 Ketu = Rahu+180), tolerance 0.002 deg.

Exit code 0 iff every planet agrees within tolerance and the harness exits 0.
"""
import os
import subprocess
import sys
from pathlib import Path

try:
    import swisseph as swe
except ImportError:  # alternate module name
    try:
        import pyswisseph as swe
    except ImportError as _e:
        sys.exit(f"oracle import failed (import swisseph/pyswisseph): {_e} — "
                 "run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR "
                 "to the PyJHora checkout (default PyJHora-HF-Space)")

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EPHE_DIR = os.environ.get("EPHE_DIR", os.path.join(os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")), "jhora", "data", "ephe"))
JD = 2447892.794444
TOL = 0.002

# Engine planet id -> (label, swe constant name)
PLANETS = [
    (0, "Sun", "SUN"),
    (1, "Moon", "MOON"),
    (2, "Mars", "MARS"),
    (3, "Mercury", "MERCURY"),
    (4, "Jupiter", "JUPITER"),
    (5, "Venus", "VENUS"),
    (6, "Saturn", "SATURN"),
    (7, "Rahu(mean node)", "MEAN_NODE"),
]


def calc_lon(body, flags):
    """swe.calc_ut -> (longitude_deg, returned_iflag). Handles both
    pyswisseph return conventions ((xx, flag) tuple or flat tuple)."""
    res = swe.calc_ut(JD, body, flags)
    if isinstance(res, tuple) and len(res) == 2 and isinstance(res[0], (list, tuple)):
        return float(res[0][0]) % 360.0, int(res[1])
    return float(res[0]) % 360.0, None


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


def signed_diff(a, b):
    """a - b wrapped to (-180, 180]."""
    return ((a - b + 180.0) % 360.0) - 180.0


def main():
    swe.set_ephe_path(EPHE_DIR)
    swe.set_sid_mode(swe.SIDM_LAHIRI)

    full_flags = swe.FLG_SWIEPH | swe.FLG_TRUEPOS | swe.FLG_SPEED | swe.FLG_SIDEREAL
    plain_flags = swe.FLG_SWIEPH | swe.FLG_SIDEREAL

    expected = {}
    sources = {}
    for pid, label, const_name in PLANETS:
        body = getattr(swe, const_name)
        lon, ret = calc_lon(body, full_flags)
        expected[pid] = lon
        if ret is not None:
            # Ephemeris-source bits are the low 3 bits of the returned
            # iflag: JPL=1, SWIEPH=2, MOSEPH=4 (SEFLG_EPHMASK in the C
            # headers). pyswisseph's FLG_EPHMASK (0xFF) also captures
            # unrelated flag bits, so decode the source bits directly.
            ephmask = ret & 0x7
            if ephmask == swe.FLG_SWIEPH:
                sources[pid] = "SWIEPH(.se1)"
            elif ephmask == getattr(swe, "FLG_MOSEPH", -1):
                sources[pid] = "MOSEPH(Moshier!)"
            else:
                sources[pid] = f"other(ephmask={ephmask}, ret={ret})"
    expected[8] = (expected[7] + 180.0) % 360.0  # Ketu

    sun_full, _ = calc_lon(swe.SUN, full_flags)
    sun_plain, _ = calc_lon(swe.SUN, plain_flags)
    sun_delta = signed_diff(sun_plain, sun_full)
    print(f"oracle Sun full(TRUEPOS) = {sun_full:.6f}")
    print(f"oracle Sun plain         = {sun_plain:.6f}")
    print(f"plain - full Sun delta   = {sun_delta:+.6f} deg (|delta|={abs(sun_delta):.6f})")
    print("oracle sources (returned iflag & FLG_EPHMASK): "
          + ", ".join(f"{PLANETS[p][1]}={sources.get(p, '?')}" for p in range(7)))
    print()

    env = dict(os.environ)
    env["EPHE_DIR"] = EPHE_DIR
    proc = subprocess.Popen(
        ["cargo", "run", "-q", "-p", "jyotish-ephem", "--example", "parity_ephem"],
        cwd=str(ROOT),
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
        bufsize=1,
    )

    labels = {pid: label for pid, label, _ in PLANETS}
    labels[8] = "Ketu(Rahu+180)"
    rows = []
    max_diff = 0.0
    failures = []
    try:
        for pid in range(9):
            try:
                proc.stdin.write(f"E {JD!r} {pid}\n")
                proc.stdin.flush()
                ans = proc.stdout.readline().strip()
            except (BrokenPipeError, OSError) as exc:
                ans = f"COMM-ERROR {exc}"
            exp = expected[pid]
            try:
                got = float(ans)
            except ValueError:
                rows.append((labels[pid], exp, ans, float("nan"), "FAIL"))
                failures.append(f"{labels[pid]}: unparseable/failed answer {ans!r}")
                continue
            diff = ang_diff(got, exp)
            max_diff = max(max_diff, diff)
            ok = diff <= TOL
            rows.append((labels[pid], exp, f"{got:.6f}", diff, "PASS" if ok else "FAIL"))
            if not ok:
                failures.append(
                    f"{labels[pid]}: expected {exp:.6f}, got {got:.6f}, diff {diff:.6f} > {TOL}"
                )
    finally:
        try:
            if proc.stdin and not proc.stdin.closed:
                proc.stdin.close()
        except OSError:
            pass
        try:
            rc = proc.wait(timeout=180)
        except subprocess.TimeoutExpired:
            proc.kill()
            rc = proc.wait(timeout=10)

    print(f"{'planet':<18} {'expected':>12} {'rust':>12} {'|diff| deg':>12}  verdict")
    for label, exp, got, diff, verdict in rows:
        print(f"{label:<18} {exp:12.6f} {str(got):>12} {diff:12.6f}  {verdict}")
    print(f"max |diff|: {max_diff:.6f} deg (tolerance {TOL})")
    print(f"harness exit code: {rc}")
    for f in failures:
        print("  MISMATCH:", f)
    passed = not failures and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
