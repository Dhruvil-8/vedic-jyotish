"""Independent Module-2 parity check: jyotish-panchanga vs panchanga_vectors.json.

Spawns the temporary harness
  cargo run -q -p jyotish-panchanga --example parity_dump
(cwd = workspace root) and drives it over stdin/stdout:

  P <sun_lon> <moon_lon>
    -> <tithi> <yoga> <karana> <nak_idx_1based> <nak_pada> <nak_idx_0based>
       compared EXACTLY against tithi_raw[0], yoga_raw[0], karana_raw[0],
       nakshatra_raw[0], nakshatra_raw[1], and nakshatra_raw[0]-1.

  S <jd0> <sun0> <moon0> <lat> <lon> <tz>
    -> <sunrise_jd_ut> <sunset_jd_ut> from panchanga_at on a linear-motion
       stub ephemeris anchored at the sample instant (sun +0.98560736 deg/day,
       moon +13.176358 deg/day). Compared against sunrise_raw[2]/sunset_raw[2]
       (oracle LOCAL JDs) converted to UT by -tz/24. Diffs are reported in
       seconds; the linear stub vs the real (Swiss) ephemeris accounts for
       a few seconds (writer's internal test reports <= ~4 s). Anything
       > 180 s is flagged OVER-TOLERANCE.

Exit code 0 iff all index checks pass and no sunrise/sunset diff exceeds 180 s.
"""
import os
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "panchanga_vectors.json"
OVERTOL_S = 180.0


def fmt(x):
    return repr(float(x))


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        samples = json.load(fh)["samples"]

    proc = subprocess.Popen(
        ["cargo", "run", "-q", "-p", "jyotish-panchanga", "--example", "parity_dump"],
        cwd=str(ROOT),
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
        bufsize=1,
    )

    def query(q):
        try:
            proc.stdin.write(q + "\n")
            proc.stdin.flush()
            ans = proc.stdout.readline()
        except (BrokenPipeError, OSError) as exc:
            return f"COMM-ERROR {exc}"
        return ans.strip() if ans else "EOF-NO-ANSWER"

    mismatches = []
    rise_diffs = []  # (label, signed_seconds)
    set_diffs = []
    overtol = []

    try:
        for s in samples:
            label = s["label"]
            sun, moon = s["sun_lon_deg"], s["moon_lon_deg"]
            exp = (
                int(s["tithi_raw"][0]),
                int(s["yoga_raw"][0]),
                int(s["karana_raw"][0]),
                int(s["nakshatra_raw"][0]),
                int(s["nakshatra_raw"][1]),
                int(s["nakshatra_raw"][0]) - 1,
            )
            ans = query(f"P {fmt(sun)} {fmt(moon)}")
            tok = ans.split()
            got = None
            if len(tok) == 6:
                try:
                    got = tuple(int(t) for t in tok)
                except ValueError:
                    got = None
            ok = got == exp
            print(f"[{label}] P {'PASS' if ok else 'FAIL'}  "
                  f"expected tithi/yoga/karana/nak1/pada/nak0={exp}  got={ans}")
            if not ok:
                names = ["tithi", "yoga", "karana", "nak_idx_1based", "nak_pada", "nak_idx_0based"]
                if got is None:
                    mismatches.append(f"{label}: unparseable P answer {ans!r} (expected {exp})")
                else:
                    for n, e, g in zip(names, exp, got):
                        if e != g:
                            mismatches.append(f"{label} {n}: expected {e}, got {g}")

            b = s["birth"]
            lat, lon, tz = float(b["lat"]), float(b["lon"]), float(b["timezone_offset_hours"])
            jd0 = float(s["jd_ut"])
            ans = query(f"S {fmt(jd0)} {fmt(sun)} {fmt(moon)} {fmt(lat)} {fmt(lon)} {fmt(tz)}")
            tok = ans.split()
            if len(tok) == 2 and tok[0] != "ERR":
                try:
                    rise_got, set_got = float(tok[0]), float(tok[1])
                except ValueError:
                    mismatches.append(f"{label}: unparseable S answer {ans!r}")
                    continue
                rise_exp = float(s["sunrise_raw"][2]) - tz / 24.0
                set_exp = float(s["sunset_raw"][2]) - tz / 24.0
                rd = (rise_got - rise_exp) * 86400.0
                sd = (set_got - set_exp) * 86400.0
                rise_diffs.append((label, rd))
                set_diffs.append((label, sd))
                for kind, d in (("sunrise", rd), ("sunset", sd)):
                    if abs(d) > OVERTOL_S:
                        overtol.append(f"{label} {kind}: {d:+.1f}s (> {OVERTOL_S:.0f}s)")
            else:
                mismatches.append(f"{label}: S query failed: {ans!r}")
    finally:
        try:
            if proc.stdin and not proc.stdin.closed:
                proc.stdin.close()
        except OSError:
            pass
        try:
            rc = proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            proc.kill()
            rc = proc.wait(timeout=10)

    print()
    print("=== Sunrise/sunset diffs (Rust stub - oracle UT), seconds ===")
    print(f"{'sample':<16} {'sunrise':>10} {'sunset':>10}")
    set_by_label = dict(set_diffs)
    for label, rd in rise_diffs:
        sd = set_by_label.get(label, float("nan"))
        flag = "  <-- OVER 180s" if max(abs(rd), abs(sd)) > OVERTOL_S else ""
        print(f"{label:<16} {rd:+10.2f} {sd:+10.2f}{flag}")
    all_abs = [abs(d) for _, d in rise_diffs] + [abs(d) for _, d in set_diffs]
    max_sun = max(all_abs) if all_abs else float("nan")
    print(f"max |diff|: {max_sun:.2f} s over {len(all_abs)} events "
          f"({len(rise_diffs)} sunrise + {len(set_diffs)} sunset)")
    print(f"harness exit code: {rc}")
    print(f"index mismatches: {len(mismatches)}")
    for m in mismatches:
        print("  MISMATCH:", m)
    if overtol:
        print("over-tolerance (>180s) events:")
        for o in overtol:
            print("  OVER:", o)
    passed = not mismatches and not overtol and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
