"""Tajaka lagna-upgrade re-check.

1. Rust lagna_longitude_deg (parity_lagna2 harness, LG lines) vs
   tajaka_vectors.json annual_lagna.longitude_deg at the 6 vector
   pravesh instants (jd_ut = pravesh_jd_local - tz/24 from
   tajaka_saham_vectors.json full-precision pravesh_jd_ut).
2. Live oracle guard: service.tajaka_annual annual_lagna for
   Delhi-2026 + Sydney-2026 recomputed read-only vs vectors.
3. Saham regeneration (Sydney-2026): direct saham.py calls at the
   recorded pravesh JD/place vs recorded JSON values (guards the
   generator; also checks 6dp quantization in the raw JSON text).
4. Night flags: oracle saham.is_night_time_birth vs recorded
   night_time_at_pravesh for one day (Delhi-1990) + one night
   (Sydney-2026) sample.

Exit 0 iff lagna diffs <= 0.002 deg all samples, live-oracle lagnas
match vectors <=0.002 deg, regenerated sahams match recorded <=1e-6 deg,
night flags match.
"""
import contextlib
import io
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
VECTORS = ROOT / "parity" / "tajaka_vectors.json"
SAHAM_VECTORS = ROOT / "parity" / "tajaka_saham_vectors.json"
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}
LAGNA_TOL = 0.002


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


class LagnaHarness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-tajaka/Cargo.toml",
             "--example", "parity_lagna2"],
            cwd=str(ROOT),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def lagna(self, jd_ut, lat, lon):
        self.proc.stdin.write(f"LG {jd_ut!r} {lat!r} {lon!r}\n")
        self.proc.stdin.flush()
        ans = self.proc.stdout.readline().strip()
        end = self.proc.stdout.readline().strip()
        assert end == "END", (ans, end)
        return float(ans)

    def close(self):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return self.proc.wait(timeout=10)


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        taj = json.load(fh)
    with open(SAHAM_VECTORS, encoding="utf-8") as fh:
        sah_data = json.load(fh)
    sah_by_key = {(s["label"], int(s["target_year"])): s for s in sah_data["samples"]}

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    from jhora import const as jconst
    from jhora import utils
    from jhora.horoscope.transit import saham as saham_mod
    from jhora.panchanga import drik

    issues = []
    max_lagna_diff = 0.0

    harness = LagnaHarness()
    try:
        for s in taj["samples"]:
            key = (s["label"], int(s["target_year"]))
            sv = sah_by_key[key]
            b = s["birth"]
            jd_ut = float(sv["pravesh_jd_ut"])
            got = harness.lagna(jd_ut, float(b["lat"]), float(b["lon"]))
            exp = float(s["annual_lagna"]["longitude_deg"])
            d = ang_diff(got, exp)
            max_lagna_diff = max(max_lagna_diff, d)
            ok = d <= LAGNA_TOL
            print(f"[{key[0]}>{key[1]}] lagna rust={got:.6f} oracle={exp:.6f} diff={d:.6f} deg "
                  f"{'PASS' if ok else 'FAIL'}")
            if not ok:
                issues.append(f"{key} lagna diff {d:.6f} > {LAGNA_TOL}")
    finally:
        rc = harness.close()

    # Live oracle guard: Delhi-2026 + Sydney-2026 annual lagna via service
    live_ok = True
    for label, year in (("Delhi-1990", 2026), ("Sydney-2025", 2026)):
        s = next(x for x in taj["samples"] if x["label"] == label and int(x["target_year"]) == year)
        with svc.COMPUTE_LOCK:
            with contextlib.redirect_stdout(io.StringIO()):
                out = svc.tajaka_annual(dict(s["birth"]), PROFILE, year)
        live_lon = float(out["annual_lagna"]["longitude_deg"])
        vec_lon = float(s["annual_lagna"]["longitude_deg"])
        d = ang_diff(live_lon, vec_lon)
        ok = d <= LAGNA_TOL
        live_ok = live_ok and ok
        print(f"[live {label}>{year}] service lagna={live_lon:.6f} vectors={vec_lon:.6f} diff={d:.6f} "
              f"{'PASS' if ok else 'FAIL'}")
        if not ok:
            issues.append(f"live oracle {label}>{year} lagna stale/mismatch diff {d:.6f}")

    # Saham regeneration: Sydney-2026 direct calls vs recorded JSON
    syd = sah_by_key[("Sydney-2025", 2026)]
    with svc.COMPUTE_LOCK:
        svc.setup_profile(PROFILE)
        _dob, _tob, place, _jl, _ju, _tz = svc._birth_context(dict(syd["birth"]))
        pravesh_jd_local = float(syd["pravesh_jd_local"])
        regen = {}
        regen_errs = []
        for name in sah_data["saham_list"]:
            fn = getattr(saham_mod, f"{name}_saham", None)
            if fn is None:
                regen_errs.append(f"{name}: no fn")
                continue
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    regen[name] = float(fn(pravesh_jd_local, place)) % 360.0
            except Exception as e:
                regen_errs.append(f"{name}: {type(e).__name__}: {e}")
        # night flags: one day (Delhi-1990) + one night (Sydney-2026)
        night_checks = []
        for key in (("Delhi-1990", 1990), ("Sydney-2025", 2026)):
            sv = sah_by_key[key]
            _d2, _t2, place2, _jl2, _ju2, _tz2 = svc._birth_context(dict(sv["birth"]))
            oracle_night = bool(saham_mod.is_night_time_birth(float(sv["pravesh_jd_local"]), place2))
            night_checks.append((key, oracle_night, bool(sv["night_time_at_pravesh"])))

    recorded = syd["sahams"]
    regen_max = 0.0
    regen_over = []
    for name, exp_lon in recorded.items():
        if name not in regen:
            issues.append(f"Sydney-2026 saham {name}: not regenerated")
            continue
        d = ang_diff(regen[name], float(exp_lon))
        regen_max = max(regen_max, d)
        if d > 1e-6:
            regen_over.append((name, d, exp_lon, regen[name]))
    print(f"[saham regen Sydney-2026] regenerated={len(regen)}/36 maxdiff={regen_max:.3e} deg "
          f"errors={regen_errs}")
    for name, d, e, g in regen_over[:10]:
        print(f"  OVER {name}: diff {d:.3e} recorded={e} regenerated={g:.6f}")
    if regen_over:
        issues.append(f"saham regen {len(regen_over)} values differ >1e-6 deg from JSON")
    if regen_errs:
        issues.append(f"saham regen oracle errors: {regen_errs[:5]}")

    # 6dp quantization check on raw JSON text for Sydney-2026 saham values
    raw = SAHAM_VECTORS.read_text(encoding="utf-8")
    # extract the Sydney-2026 block crudely: find all numbers in sahams of that sample via json parse of raw numbers is hard;
    # check formatting by re-reading raw tokens near the sample label
    idx = raw.find('"Sydney-2025"')
    # find the 2026 occurrence after first
    idx2 = raw.find('"target_year": 2026', idx)
    block = raw[idx2:idx2 + 6000] if idx2 >= 0 else ""
    nums = re.findall(r'"(?:punya|vidya|yasas|mitra|mahatmaya|asha|samartha|bhratri|gaurava|pithri|rajya|maathri|puthra|jeeva|karma|roga|kali|sastra|bandhu|mrithyu|paradesa|artha|paradara|vanika|karyasiddhi|vivaha|santapa|sraddha|preethi|jadya|vyaapaara|sathru|jalapatna|bandhana|apamrithyu|laabha)":\s*([0-9]+\.[0-9]+)', block)
    bad_fmt = [n for n in nums if len(n.split(".")[1]) != 6]
    print(f"[saham JSON quantization] Sydney-2026 values found={len(nums)} non-6dp={bad_fmt[:5]}")
    if bad_fmt:
        issues.append(f"saham JSON quantization: {len(bad_fmt)} values not 6dp")

    for key, oracle_night, recorded_night in night_checks:
        ok = oracle_night == recorded_night
        print(f"[night flag {key}] oracle={oracle_night} recorded={recorded_night} {'PASS' if ok else 'FAIL'}")
        if not ok:
            issues.append(f"night flag mismatch {key}: oracle {oracle_night} vs recorded {recorded_night}")

    print(f"\nMAX lagna diff: {max_lagna_diff:.6f} deg (tol {LAGNA_TOL})")
    print(f"harness exit code: {rc}")
    print(f"issues: {len(issues)}")
    for i in issues:
        print("  ISSUE:", i)
    passed = not issues and live_ok and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
